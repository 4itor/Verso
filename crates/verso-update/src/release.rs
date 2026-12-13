//! Writing releases: staged component folders → reproducible archives,
//! `latest.json`, `installed.json`, the first-install zip and the KPM `.kpkg`.
//! The zip also carries `latest.json` (at [`manifest_entry`]), and
//! [`embed_signature`] appends its signature after signing, so an update from
//! the zip alone can be verified.
//! Used by `verso-release` (scripts/package.sh and scripts/deploy.sh).
use crate::{
    Archive, Component, FORMAT, FileEntry, INSTALLED_PATH, Installed, InstalledComponent, MODE_EXEC, MODE_FILE,
    Manifest, Platform, Version, component_hash, files::RELEASE_DIR, is_safe_path, sha256_hex, verify_manifest,
};
use anyhow::{Context, Result, bail, ensure};
use flate2::{Compression, GzBuilder, read::GzDecoder};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::{self, BufWriter, Read, Write},
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
};
use zip::write::SimpleFileOptions;

/// Every archived and zipped file gets this time (2026-01-01 00:00 UTC), so
/// rebuilding the same files gives the same bytes.
pub const FIXED_MTIME: u64 = 1_767_225_600;

/// One entry of `dist/components.json`: a component's fixed properties. Its
/// files are whatever scripts/stage.sh put in `<stage>/<id>/`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ComponentSpec {
    pub id: String,
    pub install: String,
    pub required: bool,
    #[serde(default)]
    pub min_app: Option<Version>,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub description: String,
}

pub fn read_specs(path: &Path) -> Result<Vec<ComponentSpec>> {
    let text = fs::read(path).with_context(|| format!("reading {}", path.display()))?;
    let specs: Vec<ComponentSpec> =
        serde_json::from_slice(&text).with_context(|| format!("parsing {}", path.display()))?;
    ensure!(!specs.is_empty(), "{} lists no components", path.display());
    Ok(specs)
}

/// The last line of shortened legacy notes.
pub const LEGACY_MORE: &str = "…and more. See What’s new after updating.";
/// About what fits the update sheet of builds that don't read `details`.
const LEGACY_LINES: usize = 8;
const LEGACY_BYTES: usize = 600;

/// A `## Heading` line of the release notes format. The format: plain text,
/// `## ` starts a section heading, `- ` a bullet, and a blank line separates
/// paragraphs.
fn is_heading(line: &str) -> bool {
    line.starts_with("## ") || line.trim_end() == "##"
}

/// The short `notes` for builds that don't read `details`, from the full
/// notes: headings dropped, whole lines kept while they fit about
/// `LEGACY_LINES` lines and `LEGACY_BYTES` bytes, then [`LEGACY_MORE`]
/// when anything was cut.
pub fn legacy_notes(full: &str) -> String {
    let mut lines: Vec<&str> = Vec::new();
    for line in full.trim().lines().map(str::trim_end) {
        // Blank runs (and blanks a dropped heading leaves) become one.
        if is_heading(line) || (line.is_empty() && lines.last().is_none_or(|l| l.is_empty())) {
            continue;
        }
        lines.push(line);
    }
    let bytes = |lines: &[&str]| lines.iter().map(|l| l.len() + 1).sum::<usize>();
    let trim = |lines: &mut Vec<&str>| {
        while lines.last() == Some(&"") {
            lines.pop();
        }
    };
    trim(&mut lines);
    if lines.len() <= LEGACY_LINES && bytes(&lines) <= LEGACY_BYTES {
        return lines.join("\n");
    }
    let mut kept = 0;
    while kept + 1 < LEGACY_LINES && bytes(&lines[..=kept]) + LEGACY_MORE.len() <= LEGACY_BYTES {
        kept += 1;
    }
    lines.truncate(kept);
    trim(&mut lines);
    lines.push(LEGACY_MORE);
    lines.join("\n")
}

/// The archive name of a component in a release.
pub fn archive_name(id: &str, version: &Version) -> String {
    format!("{id}-{version}.tar.gz")
}

/// The archive name of a component in a Kobo release. The prefix keeps it
/// apart from the Kindle's archive of the same component in the flat asset
/// list of a GitHub Release (`scripts/release-assets.sh`).
pub fn kobo_archive_name(id: &str, version: &Version) -> String {
    format!("kobo-{}", archive_name(id, version))
}

/// The first-install zip's name.
pub fn zip_name(version: &Version) -> String {
    format!("verso-{version}.zip")
}

/// The Kobo's first-install zip's name.
pub fn kobo_zip_name(version: &Version) -> String {
    format!("verso-{version}-kobo.zip")
}

/// The KPM package's name.
pub fn kpkg_name(version: &Version) -> String {
    format!("verso-{version}.kpkg")
}

/// The KPM repository manifest a release carries beside its `.kpkg`. The
/// update mirror serves it at its root, where users add it with
/// `kpm add-repo https://updates.verso-reader.app/kpm.json`; KPM resolves the
/// artifact's relative URL against it, so it names the `.kpkg` beside it.
pub const KPM_REPO_NAME: &str = "kpm.json";

/// Lists the regular files under `dir`, sorted by path, with their sizes and
/// hashes. A file with any execute bit gets [`MODE_EXEC`], others
/// [`MODE_FILE`]. Links and other special files are refused.
pub fn scan(dir: &Path) -> Result<Vec<FileEntry>> {
    let mut files = Vec::new();
    walk(dir, "", &mut files)?;
    ensure!(!files.is_empty(), "{} has no files", dir.display());
    files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(files)
}

fn walk(dir: &Path, prefix: &str, out: &mut Vec<FileEntry>) -> Result<()> {
    for entry in fs::read_dir(dir).with_context(|| format!("reading {}", dir.display()))? {
        let entry = entry?;
        let name = entry.file_name().into_string().map_err(|n| anyhow::anyhow!("{n:?} isn't UTF-8"))?;
        let path = if prefix.is_empty() { name } else { format!("{prefix}/{name}") };
        let meta = fs::symlink_metadata(entry.path())?;
        if meta.is_dir() {
            walk(&entry.path(), &path, out)?;
        } else if meta.is_file() {
            ensure!(is_safe_path(&path), "{path:?} can't be installed on the Kindle");
            let bytes = fs::read(entry.path())?;
            let mode = if meta.permissions().mode() & 0o111 != 0 { MODE_EXEC } else { MODE_FILE };
            out.push(FileEntry { path, size: bytes.len() as u64, sha256: sha256_hex(&bytes), mode });
        } else {
            bail!("{} is a link or special file; components hold only regular files", entry.path().display());
        }
    }
    Ok(())
}

/// Writes `files` (from `dir`) as a reproducible `.tar.gz`: sorted, regular
/// files only, owner 0, a fixed time, no gzip name or time. Returns the
/// archive's size and hash, with `url` set to its file name.
pub fn write_archive(dir: &Path, files: &[FileEntry], out: &Path) -> Result<Archive> {
    let file = BufWriter::new(File::create(out).with_context(|| format!("creating {}", out.display()))?);
    let gz = GzBuilder::new().mtime(0).operating_system(255).write(file, Compression::best());
    let mut tar = tar::Builder::new(gz);
    for f in files {
        let bytes = fs::read(dir.join(&f.path))?;
        ensure!(sha256_hex(&bytes) == f.sha256, "{} changed while packaging", f.path);
        let mut header = tar::Header::new_gnu();
        header.set_entry_type(tar::EntryType::Regular);
        header.set_size(bytes.len() as u64);
        header.set_mode(f.mode);
        header.set_uid(0);
        header.set_gid(0);
        header.set_mtime(FIXED_MTIME);
        tar.append_data(&mut header, &f.path, bytes.as_slice())?;
    }
    tar.into_inner()?.finish()?.into_inner().map_err(|e| e.into_error())?.sync_all()?;
    let bytes = fs::read(out)?;
    let url = out.file_name().unwrap().to_string_lossy().into_owned();
    Ok(Archive { url, size: bytes.len() as u64, sha256: sha256_hex(&bytes) })
}

/// What `scripts/package.sh` asks for.
pub struct PackOptions<'a> {
    pub specs: &'a [ComponentSpec],
    /// Holds `<id>/` for every component.
    pub stage: &'a Path,
    /// Created; must not exist yet or be empty.
    pub out: &'a Path,
    pub version: Version,
    pub released: String,
    /// The full release notes (`dist/release-notes/<version>.txt`): they
    /// become `details`, and the short `notes` are derived from them.
    pub notes: String,
    /// When set, holds the KPM hooks (`install.sh`, `launch.sh`, `uninstall.sh`)
    /// and `pack` also emits `verso-<version>.kpkg` (Kindle only) and, for a
    /// plain version, the KPM repository manifest `kpm.json`.
    pub kpm: Option<&'a Path>,
    pub zip: ZipLayout<'a>,
}

/// Where the first-install zip is unpacked, which decides its layout.
pub enum ZipLayout<'a> {
    /// At the root of the Kindle's storage (`/mnt/us`): `verso-<version>.zip`.
    Kindle,
    /// At the root of the Kobo's storage (`/mnt/onboard`):
    /// `verso-<version>-kobo.zip`, the components under `.adds/` (the Kobo's
    /// install root) and `root_files` (KFMon's icon) at the root, outside
    /// any component, so updates leave them alone.
    Kobo { root_files: &'a [PathBuf] },
}

/// The folder of the Kobo's storage that components install into.
pub const KOBO_INSTALL_DIR: &str = ".adds";

/// Where the zips hold the release manifest, under the install root:
/// `verso/update/release/<version>/latest.json` (and `.minisig` beside it).
/// No component may own anything under [`RELEASE_DIR`]. By version, so a kept
/// manifest never replaces another release's.
pub fn manifest_entry(version: &Version) -> String {
    format!("{RELEASE_DIR}/{version}/latest.json")
}

/// `platform`'s zip name for `version`.
fn platform_zip_name(version: &Version, platform: Platform) -> String {
    match platform {
        Platform::Kindle => zip_name(version),
        Platform::Kobo => kobo_zip_name(version),
    }
}

/// The entry's path within `platform`'s zip.
fn zip_entry_path(version: &Version, platform: Platform) -> String {
    match platform {
        Platform::Kindle => manifest_entry(version),
        Platform::Kobo => format!("{KOBO_INSTALL_DIR}/{}", manifest_entry(version)),
    }
}

/// Builds a release in `out`: one archive per component, `latest.json`, the
/// first-install zip (the required components, `installed.json` and the
/// unsigned manifest), and optionally `verso-<version>.kpkg` with its
/// `kpm.json`. Signing is a separate step.
pub fn pack(opts: &PackOptions) -> Result<Manifest> {
    ensure!(opts.kpm.is_none() || matches!(opts.zip, ZipLayout::Kindle), "KPM packages are for the Kindle");
    check_stage(opts.specs, opts.stage)?;
    fs::create_dir_all(opts.out)?;
    ensure!(fs::read_dir(opts.out)?.next().is_none(), "{} isn't empty", opts.out.display());
    let mut components = Vec::new();
    for spec in opts.specs {
        let dir = opts.stage.join(&spec.id);
        let files = scan(&dir)?;
        let name = match opts.zip {
            ZipLayout::Kindle => archive_name(&spec.id, &opts.version),
            ZipLayout::Kobo { .. } => kobo_archive_name(&spec.id, &opts.version),
        };
        let archive = write_archive(&dir, &files, &opts.out.join(name))?;
        components.push(Component {
            id: spec.id.clone(),
            hash: component_hash(&spec.install, &files),
            required: spec.required,
            min_app: spec.min_app.clone(),
            install: spec.install.clone(),
            name: spec.name.clone(),
            description: spec.description.clone(),
            archive,
            files,
        });
    }
    let manifest = Manifest {
        format: FORMAT,
        version: opts.version.clone(),
        released: opts.released.clone(),
        notes: legacy_notes(&opts.notes),
        details: opts.notes.trim().to_string(),
        components,
    };
    manifest.validate()?;
    for c in &manifest.components {
        for f in &c.files {
            // Folded like Manifest::validate: the Kindle's FAT ignores case.
            let path = format!("{}/{}", c.install, f.path);
            let folded = path.to_lowercase();
            ensure!(
                folded != RELEASE_DIR && !folded.starts_with(&format!("{RELEASE_DIR}/")),
                "component {} owns {path}, under {RELEASE_DIR}/",
                c.id
            );
        }
    }
    let mut json = serde_json::to_vec_pretty(&manifest)?;
    json.push(b'\n');
    fs::write(opts.out.join("latest.json"), &json)?;

    let required: Vec<&str> = manifest.components.iter().filter(|c| c.required).map(|c| c.id.as_str()).collect();
    let installed = Installed::from_manifest(&manifest, &required, false);
    let entries = collect_install_entries(opts.stage, &manifest, &installed)?;
    // The manifest goes in the zip only; the .kpkg shares `entries`.
    let mut zipped = entries.clone();
    zipped.insert(manifest_entry(&opts.version), (json, MODE_FILE));
    match opts.zip {
        ZipLayout::Kindle => write_zip(&zipped, &opts.out.join(zip_name(&opts.version)))?,
        ZipLayout::Kobo { root_files } => {
            let mut onboard: BTreeMap<String, (Vec<u8>, u32)> =
                zipped.iter().map(|(path, file)| (format!("{KOBO_INSTALL_DIR}/{path}"), file.clone())).collect();
            for path in root_files {
                let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default().to_string();
                ensure!(is_safe_path(&name), "{} can't go at the root of the zip", path.display());
                let bytes = fs::read(path).with_context(|| format!("reading {}", path.display()))?;
                ensure!(onboard.insert(name, (bytes, MODE_FILE)).is_none(), "{} is in the zip twice", path.display());
            }
            write_zip(&onboard, &opts.out.join(kobo_zip_name(&opts.version)))?;
        }
    }
    if let Some(kpm_dir) = opts.kpm {
        write_kpkg(kpm_dir, &entries, &opts.version, &opts.out.join(kpkg_name(&opts.version)))?;
        // KPM versions have no pre-release part, so a beta's would claim the
        // release's number; pre-releases never reach the mirror anyway.
        if opts.version.pre.is_empty() {
            write_kpm_repo(&opts.version, &opts.out.join(KPM_REPO_NAME))?;
        }
    }
    Ok(manifest)
}

/// The `installed.json` for the staged components without making archives,
/// for `scripts/deploy.sh`.
pub fn installed(specs: &[ComponentSpec], stage: &Path, version: Version, dev: bool) -> Result<Installed> {
    check_stage(specs, stage)?;
    let mut components = Vec::new();
    for spec in specs {
        let files = scan(&stage.join(&spec.id))?;
        components.push(InstalledComponent {
            id: spec.id.clone(),
            hash: component_hash(&spec.install, &files),
            install: spec.install.clone(),
            files: files.into_iter().map(|f| f.path).collect(),
        });
    }
    Ok(Installed { format: FORMAT, version, dev, components })
}

/// The stage must hold a folder for every component and nothing else, so a
/// component added to scripts/stage.sh but not to dist/components.json (or
/// the other way round) is noticed.
fn check_stage(specs: &[ComponentSpec], stage: &Path) -> Result<()> {
    let mut found = BTreeSet::new();
    for entry in fs::read_dir(stage).with_context(|| format!("reading {}", stage.display()))? {
        found.insert(entry?.file_name().to_string_lossy().into_owned());
    }
    let listed: BTreeSet<String> = specs.iter().map(|s| s.id.clone()).collect();
    ensure!(listed.len() == specs.len(), "a component is listed twice");
    let missing: Vec<&String> = listed.difference(&found).collect();
    let extra: Vec<&String> = found.difference(&listed).collect();
    ensure!(missing.is_empty(), "the stage has no files for {missing:?}");
    ensure!(extra.is_empty(), "the stage has {extra:?}, which no component lists");
    Ok(())
}

/// Collects every file installed on a fresh Kindle install (required components
/// plus `verso/installed.json` and `verso/update/hand-install`), sorted by path.
/// Shared by `write_zip` and `write_kpkg` so both install the exact same files.
fn collect_install_entries(
    stage: &Path,
    manifest: &Manifest,
    installed: &Installed,
) -> Result<BTreeMap<String, (Vec<u8>, u32)>> {
    let mut entries: BTreeMap<String, (Vec<u8>, u32)> = BTreeMap::new();
    for c in manifest.components.iter().filter(|c| installed.component(&c.id).is_some()) {
        for f in &c.files {
            let bytes = fs::read(stage.join(&c.id).join(&f.path))?;
            ensure!(sha256_hex(&bytes) == f.sha256, "{} changed while packaging", f.path);
            entries.insert(format!("{}/{}", c.install, f.path), (bytes, f.mode));
        }
    }
    let mut json = serde_json::to_vec_pretty(installed)?;
    json.push(b'\n');
    ensure!(
        entries.insert(INSTALLED_PATH.to_string(), (json, MODE_FILE)).is_none(),
        "a component owns {INSTALLED_PATH}"
    );
    ensure!(
        entries.insert(crate::launcher::HAND_INSTALL_PATH.to_string(), (Vec::new(), MODE_FILE)).is_none(),
        "a component owns {}",
        crate::launcher::HAND_INSTALL_PATH
    );
    Ok(entries)
}

fn zip_options() -> SimpleFileOptions {
    let time = zip::DateTime::from_date_and_time(2026, 1, 1, 0, 0, 0).unwrap();
    SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .compression_level(Some(9))
        .last_modified_time(time)
}

/// A zip that mirrors the device's storage: unpacked at its root, it installs
/// Verso. Folders, then files, sorted, with fixed times.
fn write_zip(entries: &BTreeMap<String, (Vec<u8>, u32)>, out: &Path) -> Result<()> {
    let mut folders = BTreeSet::new();
    for path in entries.keys() {
        let mut p = path.as_str();
        while let Some((parent, _)) = p.rsplit_once('/') {
            folders.insert(format!("{parent}/"));
            p = parent;
        }
    }
    let options = zip_options();
    let mut zip = zip::ZipWriter::new(BufWriter::new(File::create(out)?));
    for folder in folders {
        zip.add_directory(folder, options.unix_permissions(0o755))?;
    }
    for (path, (bytes, mode)) in entries {
        zip.start_file(path, options.unix_permissions(*mode))?;
        zip.write_all(bytes)?;
    }
    zip.finish()?.into_inner().map_err(|e| e.into_error())?.sync_all()?;
    Ok(())
}

/// KPM v2 package manifest (`manifest.json` at the root of a `.kpkg`).
/// KPM's `version` field is strictly three integers `[major, minor, patch]`
/// (no pre-release suffix); `payload/verso/installed.json` carries the full
/// Verso version string.
#[derive(Serialize)]
struct KpmManifest<'a> {
    manifest_version: u32,
    id: &'a str,
    name: &'a str,
    author: &'a str,
    description: &'a str,
    version: [u64; 3],
    dependencies: [&'a str; 0],
    supported_platforms: [&'a str; 1],
}

const KPM_ID: &str = "verso";
const KPM_NAME: &str = "Verso";
const KPM_AUTHOR: &str = "Verso";
const KPM_DESCRIPTION: &str = "A fast, modern e-reader for jailbroken Kindles";
const KPM_PLATFORMS: [&str; 1] = ["kindlehf"];

/// KPM v2 repository manifest (`kpm.json`): one package with this release's
/// `.kpkg` as its only artifact, so `kpm install verso` and `kpm upgrade`
/// fetch the newest release.
fn write_kpm_repo(version: &Version, out: &Path) -> Result<()> {
    let repo = serde_json::json!({
        "manifest_version": 2,
        "id": KPM_ID,
        "name": KPM_NAME,
        "description": "Verso releases",
        "packages": {
            KPM_ID: {
                "name": KPM_NAME,
                "author": KPM_AUTHOR,
                "description": KPM_DESCRIPTION,
                "artifacts": [{
                    "url": kpkg_name(version),
                    "version": [version.major, version.minor, version.patch],
                    "dependencies": [],
                    "supported_platforms": KPM_PLATFORMS,
                }],
            },
        },
    });
    let mut json = serde_json::to_vec_pretty(&repo)?;
    json.push(b'\n');
    fs::write(out, json).with_context(|| format!("writing {}", out.display()))
}

const KPM_HOOKS: [&str; 3] = ["install.sh", "launch.sh", "uninstall.sh"];

/// Reproducible KPM v2 `.kpkg` (`.tar.gz`) containing `manifest.json`,
/// `files.txt`, the POSIX `sh` hooks (`install.sh`, `launch.sh`, `uninstall.sh`)
/// and `payload/` holding the exact files shipped in the first-install zip.
fn write_kpkg(kpm_dir: &Path, entries: &BTreeMap<String, (Vec<u8>, u32)>, version: &Version, out: &Path) -> Result<()> {
    let mut hooks = Vec::with_capacity(KPM_HOOKS.len());
    for name in KPM_HOOKS {
        let path = kpm_dir.join(name);
        let meta = fs::symlink_metadata(&path).with_context(|| format!("reading {}", path.display()))?;
        ensure!(meta.is_file(), "{} must be a regular file", path.display());
        let bytes = fs::read(&path).with_context(|| format!("reading {}", path.display()))?;
        hooks.push((name, bytes));
    }

    let kpm_manifest = KpmManifest {
        manifest_version: 2,
        id: KPM_ID,
        name: KPM_NAME,
        author: KPM_AUTHOR,
        description: KPM_DESCRIPTION,
        version: [version.major, version.minor, version.patch],
        dependencies: [],
        supported_platforms: KPM_PLATFORMS,
    };
    let mut manifest_json = serde_json::to_vec_pretty(&kpm_manifest)?;
    manifest_json.push(b'\n');

    let mut files_txt = String::new();
    for path in entries.keys() {
        files_txt.push_str(path);
        files_txt.push('\n');
    }

    let mut folders = BTreeSet::new();
    folders.insert("payload/".to_string());
    for path in entries.keys() {
        let full = format!("payload/{path}");
        let mut p = full.as_str();
        while let Some((parent, _)) = p.rsplit_once('/') {
            folders.insert(format!("{parent}/"));
            p = parent;
        }
    }

    let file = BufWriter::new(File::create(out).with_context(|| format!("creating {}", out.display()))?);
    let gz = GzBuilder::new().mtime(0).operating_system(255).write(file, Compression::best());
    let mut tar = tar::Builder::new(gz);
    // Put manifest.json first so KPM's Internal_GetManifest reads it without
    // decompressing the payload binaries.
    append_tar_file(&mut tar, "manifest.json", &manifest_json, MODE_FILE)?;
    append_tar_file(&mut tar, "files.txt", files_txt.as_bytes(), MODE_FILE)?;
    for (name, bytes) in &hooks {
        append_tar_file(&mut tar, name, bytes, MODE_EXEC)?;
    }
    for folder in folders {
        append_tar_dir(&mut tar, &folder)?;
    }
    for (path, (bytes, mode)) in entries {
        append_tar_file(&mut tar, &format!("payload/{path}"), bytes, *mode)?;
    }
    tar.into_inner()?.finish()?.into_inner().map_err(|e| e.into_error())?.sync_all()?;
    Ok(())
}

fn append_tar_file<W: Write>(tar: &mut tar::Builder<W>, path: &str, bytes: &[u8], mode: u32) -> Result<()> {
    let mut header = tar::Header::new_gnu();
    header.set_entry_type(tar::EntryType::Regular);
    header.set_size(bytes.len() as u64);
    header.set_mode(mode);
    header.set_uid(0);
    header.set_gid(0);
    header.set_mtime(FIXED_MTIME);
    tar.append_data(&mut header, path, bytes)?;
    Ok(())
}

fn append_tar_dir<W: Write>(tar: &mut tar::Builder<W>, path: &str) -> Result<()> {
    let mut header = tar::Header::new_gnu();
    header.set_entry_type(tar::EntryType::Directory);
    header.set_size(0);
    header.set_mode(0o755);
    header.set_uid(0);
    header.set_gid(0);
    header.set_mtime(FIXED_MTIME);
    tar.append_data(&mut header, path, io::empty())?;
    Ok(())
}

/// Checks `platform`'s release folder before publishing: the signature with
/// `keys`, then every archive's size and hash, and that each archive holds
/// exactly the component's files with the listed hashes and modes. Last, the
/// first-install zip must carry `latest.json` and its signature
/// ([`embed_signature`]).
pub fn verify_release(dir: &Path, keys: &[&str], platform: Platform) -> Result<Manifest> {
    let manifest_bytes = fs::read(dir.join("latest.json"))?;
    let signature =
        fs::read_to_string(dir.join("latest.json.minisig")).context("reading latest.json.minisig (not signed yet?)")?;
    let manifest = verify_manifest(&manifest_bytes, &signature, keys, platform)?;
    for c in &manifest.components {
        let bytes = fs::read(dir.join(&c.archive.url)).with_context(|| format!("reading {}", c.archive.url))?;
        ensure!(bytes.len() as u64 == c.archive.size, "{}: size differs from the manifest", c.archive.url);
        ensure!(sha256_hex(&bytes) == c.archive.sha256, "{}: hash differs from the manifest", c.archive.url);
        check_archive(&bytes, c).with_context(|| c.archive.url.clone())?;
    }
    let embedded = read_embedded(dir, &manifest.version, platform)?;
    ensure!(
        embedded.is_some_and(|sig| sig == signature.as_bytes()),
        "the zip holds no signature equal to latest.json.minisig (run verso-release embed-signature)"
    );
    Ok(manifest)
}

/// Reads `platform`'s zip in `dir`: its manifest must equal `dir/latest.json`;
/// returns the signature beside it, if any.
fn read_embedded(dir: &Path, version: &Version, platform: Platform) -> Result<Option<Vec<u8>>> {
    let path = dir.join(platform_zip_name(version, platform));
    let mut zip = zip::ZipArchive::new(File::open(&path).with_context(|| format!("reading {}", path.display()))?)
        .with_context(|| path.display().to_string())?;
    let entry = zip_entry_path(version, platform);
    let mut read = |name: &str| -> Result<Option<Vec<u8>>> {
        let file = match zip.by_name(name) {
            Ok(file) => file,
            Err(zip::result::ZipError::FileNotFound) => return Ok(None),
            Err(e) => return Err(e).with_context(|| format!("{} entry {name}", path.display())),
        };
        let mut bytes = Vec::new();
        file.take(MAX_ZIPPED_MANIFEST + 1).read_to_end(&mut bytes)?;
        ensure!(bytes.len() as u64 <= MAX_ZIPPED_MANIFEST, "{name} is too large");
        Ok(Some(bytes))
    };
    let manifest = read(&entry)?.with_context(|| format!("{} holds no {entry}", path.display()))?;
    ensure!(
        manifest == fs::read(dir.join("latest.json"))?,
        "{} holds a {entry} that differs from latest.json",
        path.display()
    );
    read(&format!("{entry}.minisig"))
}

/// More than any real manifest, and a bound on what is read from a zip.
const MAX_ZIPPED_MANIFEST: u64 = 4 << 20;

/// Appends `latest.json.minisig` to `platform`'s zip in `dir`, beside the
/// manifest `pack` put there, so the zip alone proves its release. Checks
/// first that the zip's manifest equals `dir/latest.json` and that the
/// signature verifies with `keys` for `platform`. The zip's existing entries
/// keep their bytes. Returns false, changing nothing, when the zip already
/// holds this signature; a different one is an error (package again).
pub fn embed_signature(dir: &Path, keys: &[&str], platform: Platform) -> Result<bool> {
    let manifest_bytes = fs::read(dir.join("latest.json"))?;
    let signature =
        fs::read_to_string(dir.join("latest.json.minisig")).context("reading latest.json.minisig (not signed yet?)")?;
    let manifest = verify_manifest(&manifest_bytes, &signature, keys, platform)?;
    let embedded = read_embedded(dir, &manifest.version, platform)?;
    if let Some(existing) = embedded {
        ensure!(existing == signature.as_bytes(), "the zip already holds another signature; package the release again");
        return Ok(false);
    }
    let path = dir.join(platform_zip_name(&manifest.version, platform));
    // Appended to a copy, renamed over the zip: appending overwrites the old
    // central directory, so an interruption would leave a zip nothing reads.
    let tmp = path.with_extension("zip.tmp");
    fs::copy(&path, &tmp).with_context(|| format!("copying {}", path.display()))?;
    let append = || -> Result<()> {
        let file = fs::OpenOptions::new().read(true).write(true).open(&tmp)?;
        let mut zip = zip::ZipWriter::new_append(file)?;
        zip.start_file(
            format!("{}.minisig", zip_entry_path(&manifest.version, platform)),
            zip_options().unix_permissions(MODE_FILE),
        )?;
        zip.write_all(signature.as_bytes())?;
        zip.finish()?.sync_all()?;
        fs::rename(&tmp, &path)?;
        Ok(())
    };
    append().with_context(|| format!("appending to {}", path.display())).inspect_err(|_| {
        let _ = fs::remove_file(&tmp);
    })?;
    Ok(true)
}

/// Reads a component archive without unpacking it and checks it holds
/// exactly the component's files.
pub fn check_archive(archive: &[u8], component: &Component) -> Result<()> {
    let expected: BTreeMap<&str, &FileEntry> = component.files.iter().map(|f| (f.path.as_str(), f)).collect();
    let mut seen = BTreeSet::new();
    let mut tar = tar::Archive::new(GzDecoder::new(archive));
    for entry in tar.entries()? {
        let mut entry = entry?;
        ensure!(entry.header().entry_type() == tar::EntryType::Regular, "holds something other than a file");
        let path = entry.path()?.to_str().context("a path isn't UTF-8")?.to_string();
        let file = expected.get(path.as_str()).with_context(|| format!("{path:?} isn't in the manifest"))?;
        ensure!(seen.insert(path.clone()), "{path:?} appears twice");
        ensure!(entry.header().mode()? == file.mode, "{path:?} has the wrong mode");
        let mut hasher = Sha256::new();
        let size = io::copy(&mut entry.by_ref().take(file.size + 1), &mut HashWriter(&mut hasher))?;
        ensure!(size == file.size, "{path:?} has the wrong size");
        ensure!(crate::manifest::hex(&hasher.finalize()) == file.sha256, "{path:?} has the wrong hash");
    }
    ensure!(seen.len() == expected.len(), "files are missing");
    Ok(())
}

struct HashWriter<'a>(&'a mut Sha256);

impl Write for HashWriter<'_> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.update(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::MAX_NOTES;
    use tear_pbt::prelude::*;

    #[test]
    fn legacy_notes_drop_headings_and_cut_long_text_on_a_line() {
        // Short notes pass through, minus headings and their blank lines.
        let short = "Tenth beta.\n\n## Reading\n\n- Faster pages.\n- Fewer flashes.\n";
        assert_eq!(legacy_notes(short), "Tenth beta.\n\n- Faster pages.\n- Fewer flashes.");
        assert_eq!(legacy_notes("Just this."), "Just this.");
        // Too many lines: whole lines, then the pointer to What's new.
        let many: String = (1..=12).map(|i| format!("- Change {i}.\n")).collect();
        let cut = legacy_notes(&many);
        let lines: Vec<_> = cut.lines().collect();
        assert_eq!(lines.len(), LEGACY_LINES);
        assert_eq!(lines[..LEGACY_LINES - 1], (1..LEGACY_LINES).map(|i| format!("- Change {i}.")).collect::<Vec<_>>());
        assert_eq!(lines.last(), Some(&LEGACY_MORE));
        // Too many bytes: cut before the line that doesn't fit, and never
        // past the limit old builds check, however long the text.
        let long = format!("## New\n{}\n\n{}", "word ".repeat(80), "- An item. ".repeat(40));
        let cut = legacy_notes(&long);
        assert_eq!(cut, format!("{}\n{LEGACY_MORE}", "word ".repeat(80).trim_end()));
        for text in [&long, &"x".repeat(20_000), &"- a\n".repeat(5000)] {
            let cut = legacy_notes(text);
            assert!(cut.len() <= LEGACY_BYTES && cut.len() <= MAX_NOTES && cut.ends_with(LEGACY_MORE), "{cut:?}");
        }
    }

    // --- Tear PBT: legacy_notes bounds ---

    /// Independent re-derivation of the processed lines: trimmed input,
    /// trailing whitespace off each line, headings dropped, blank runs
    /// collapsed to one, trailing blanks removed.
    fn processed_lines(full: &str) -> Vec<&str> {
        let mut lines: Vec<&str> = Vec::new();
        for line in full.trim().lines().map(str::trim_end) {
            if is_heading(line) || (line.is_empty() && lines.last().is_none_or(|l| l.is_empty())) {
                continue;
            }
            lines.push(line);
        }
        while lines.last() == Some(&"") {
            lines.pop();
        }
        lines
    }

    fn is_subsequence(needle: &[&str], haystack: &[&str]) -> bool {
        let mut it = haystack.iter();
        needle.iter().all(|n| it.by_ref().any(|h| h == n))
    }

    #[tear_pbt::test]
    fn legacy_notes_respects_bounds() {
        let line_pool = r#gen::constant_from([
            "".to_string(),
            "## Head".to_string(),
            "##".to_string(),
            "- Faster pages.".to_string(),
            "Plain text.".to_string(),
            "trailing spaces   ".to_string(),
            "x".repeat(700),
            "é".repeat(400),
            "word ".repeat(30),
        ]);
        let notes_gen = r#gen::vec(line_pool, 0..=12).map(|lines| lines.join("\n"));
        property(notes_gen, |_cx, full| {
            let out = legacy_notes(&full);
            let processed = processed_lines(&full);
            let processed_text = processed.join("\n");
            let cut = out.ends_with(LEGACY_MORE);
            // Bounds: at most LEGACY_BYTES bytes and LEGACY_LINES lines.
            prop_assert!(out.len() <= LEGACY_BYTES, "output is {} bytes", out.len());
            prop_assert!(out.len() <= MAX_NOTES);
            if !out.is_empty() {
                prop_assert!(out.lines().count() <= LEGACY_LINES, "output has {} lines", out.lines().count());
            }
            // No heading lines survive.
            prop_assert!(out.lines().all(|l| !is_heading(l)), "heading leaked into output");
            // Non-MORE output lines are a subsequence of the processed lines.
            let mut out_lines: Vec<&str> = out.lines().collect();
            if cut {
                prop_assert_eq!(out_lines.last(), Some(&LEGACY_MORE));
                out_lines.pop();
            }
            prop_assert!(
                is_subsequence(&out_lines, &processed),
                "output lines {:?} are not a subsequence of processed {:?}",
                out_lines,
                processed
            );
            // Uncut output equals the processed input; cut output ends with
            // LEGACY_MORE and is a strict prefix-truncation of the lines.
            if cut {
                prop_assert!(processed_text.len() > LEGACY_BYTES || processed.len() > LEGACY_LINES);
                prop_assert_ne!(out, processed_text);
                // Whole lines only: every kept line is an original processed
                // line (subsequence check above), and at most LEGACY_LINES-1
                // content lines are kept.
                prop_assert!(out_lines.len() < LEGACY_LINES);
            } else {
                prop_assert_eq!(out, processed_text);
            }
        })
        .check();
    }
}
