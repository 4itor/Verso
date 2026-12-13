//! Builds and checks Verso releases. scripts/package.sh and scripts/deploy.sh
//! run it.
//!
//! ```text
//! verso-release pack --components dist/components.json --stage DIR --out DIR --version 0.3.0 --released 2026-12-01 --notes FILE [--kpm DIR | --kobo [--root-file FILE]...]
//! verso-release installed --components dist/components.json --stage DIR --version 0.3.0 [--dev] --out FILE
//! verso-release trusted-comment --manifest latest.json [--kobo]
//! verso-release embed-signature --release DIR [--kobo] [--key FILE]...
//! verso-release verify --release DIR [--kobo] [--key FILE]...
//! verso-release catalog --entries DIR --generated 2026-12-01 --out FILE
//! verso-release trusted-comment --catalog catalog.json
//! verso-release verify-catalog --catalog FILE --archives DIR [--key FILE]...
//! ```
//!
//! `pack` writes one archive per component, `latest.json`, the first-install
//! zip (which also holds `latest.json`, unsigned), and (with `--kpm`)
//! `verso-<version>.kpkg` and `kpm.json`. With `--kobo` the zip is the
//! Kobo's, `verso-<version>-kobo.zip`, with each `--root-file` at its root. `installed` writes an
//! `installed.json` for the staged files and prints `id hash` lines.
//! `trusted-comment` prints what the signature must carry. `embed-signature`
//! appends `latest.json.minisig` to the platform's zip, beside its
//! `latest.json`, once the folder is signed: it checks that the zip's manifest
//! is the folder's and that the signature verifies, and does nothing if this
//! signature is already there. `verify` checks a signed release folder with
//! the keys built into this binary, or with `--key` files, and that its zip
//! carries the manifest and signature. These take `--kobo` for a Kobo release,
//! whose signature names the platform.
//!
//! `catalog` gathers the `<id>.json` entries `vdict-build` wrote into the
//! dictionary catalog, and `verify-catalog` checks a signed catalog
//! (`FILE.minisig`) with the built-in catalog key and every archive it names
//! in `--archives`. The dictionaries workflow runs them.
use anyhow::{Context, Result, bail, ensure};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
};
use verso_update::{
    CATALOG_FORMAT, Catalog, MAX_CATALOG_BYTES, Manifest, Pack, Platform, Version, catalog_keys,
    catalog_trusted_comment,
    release::{self, PackOptions, ZipLayout},
    release_key_names, release_keys, trusted_comment, verify_catalog,
};

const USAGE: &str =
    "usage: verso-release pack --components FILE --stage DIR --out DIR --version V --released DATE --notes FILE [--kpm DIR | --kobo [--root-file FILE]...]
       verso-release installed --components FILE --stage DIR --version V [--dev] --out FILE
       verso-release trusted-comment --manifest FILE [--kobo]
       verso-release embed-signature --release DIR [--kobo] [--key FILE]...
       verso-release verify --release DIR [--kobo] [--key FILE]...
       verso-release catalog --entries DIR --generated DATE --out FILE
       verso-release trusted-comment --catalog FILE
       verso-release verify-catalog --catalog FILE --archives DIR [--key FILE]...";

fn main() {
    if let Err(e) = run() {
        eprintln!("verso-release: {e:#}");
        std::process::exit(1);
    }
}

#[derive(Default)]
struct Args {
    components: Option<PathBuf>,
    stage: Option<PathBuf>,
    out: Option<PathBuf>,
    version: Option<Version>,
    released: Option<String>,
    notes: Option<PathBuf>,
    kpm: Option<PathBuf>,
    kobo: bool,
    root_files: Vec<PathBuf>,
    manifest: Option<PathBuf>,
    release: Option<PathBuf>,
    keys: Vec<PathBuf>,
    dev: bool,
    entries: Option<PathBuf>,
    generated: Option<String>,
    catalog: Option<PathBuf>,
    archives: Option<PathBuf>,
}

fn run() -> Result<()> {
    let mut argv = std::env::args().skip(1);
    let command = argv.next().context(USAGE)?;
    let mut args = Args::default();
    while let Some(arg) = argv.next() {
        let mut value = || argv.next().with_context(|| format!("{arg} needs a value\n{USAGE}"));
        match arg.as_str() {
            "--components" => args.components = Some(value()?.into()),
            "--stage" => args.stage = Some(value()?.into()),
            "--out" => args.out = Some(value()?.into()),
            "--version" => args.version = Some(value()?.parse()?),
            "--released" => args.released = Some(value()?),
            "--notes" => args.notes = Some(value()?.into()),
            "--kpm" => args.kpm = Some(value()?.into()),
            "--kobo" => args.kobo = true,
            "--root-file" => args.root_files.push(value()?.into()),
            "--manifest" => args.manifest = Some(value()?.into()),
            "--release" => args.release = Some(value()?.into()),
            "--key" => args.keys.push(value()?.into()),
            "--dev" => args.dev = true,
            "--entries" => args.entries = Some(value()?.into()),
            "--generated" => args.generated = Some(value()?),
            "--catalog" => args.catalog = Some(value()?.into()),
            "--archives" => args.archives = Some(value()?.into()),
            other => bail!("unknown argument {other:?}\n{USAGE}"),
        }
    }
    let platform = if args.kobo { Platform::Kobo } else { Platform::Kindle };
    let need = |v: Option<PathBuf>, name: &str| v.with_context(|| format!("{command} needs --{name}\n{USAGE}"));
    match command.as_str() {
        "pack" => {
            let specs = release::read_specs(&need(args.components, "components")?)?;
            let notes_path = need(args.notes, "notes")?;
            let notes = fs::read_to_string(&notes_path).with_context(|| format!("reading {}", notes_path.display()))?;
            let stage = need(args.stage, "stage")?;
            let out = need(args.out, "out")?;
            ensure!(args.kobo || args.root_files.is_empty(), "--root-file is for the Kobo's zip (--kobo)");
            let zip = if args.kobo { ZipLayout::Kobo { root_files: &args.root_files } } else { ZipLayout::Kindle };
            let manifest = release::pack(&PackOptions {
                specs: &specs,
                stage: &stage,
                out: &out,
                version: args.version.context("pack needs --version")?,
                released: args.released.context("pack needs --released")?,
                notes,
                kpm: args.kpm.as_deref(),
                zip,
            })?;
            for c in &manifest.components {
                println!("{:<14} {:>9} bytes  {}", c.id, c.archive.size, &c.hash[..16]);
            }
        }
        "installed" => {
            let specs = release::read_specs(&need(args.components, "components")?)?;
            let version = args.version.context("installed needs --version")?;
            let installed = release::installed(&specs, &need(args.stage, "stage")?, version, args.dev)?;
            let mut json = serde_json::to_vec_pretty(&installed)?;
            json.push(b'\n');
            fs::write(need(args.out, "out")?, json)?;
            for c in &installed.components {
                println!("{} {}", c.id, c.hash);
            }
        }
        "trusted-comment" => {
            // Validated, so a malformed manifest or catalog is never signed.
            if let Some(path) = args.catalog {
                println!("{}", catalog_trusted_comment(&Catalog::parse(&fs::read(path)?)?));
            } else {
                let manifest = Manifest::parse(&fs::read(need(args.manifest, "manifest")?)?)?;
                println!("{}", trusted_comment(&manifest.version, platform));
            }
        }
        "catalog" => {
            let generated = args.generated.context("catalog needs --generated")?;
            let catalog = gather_catalog(&need(args.entries, "entries")?, generated)?;
            let mut json = serde_json::to_vec_pretty(&catalog)?;
            json.push(b'\n');
            ensure!(json.len() <= MAX_CATALOG_BYTES, "the catalog is {} bytes, over the app's limit", json.len());
            let out = need(args.out, "out")?;
            fs::write(&out, json).with_context(|| out.display().to_string())?;
            for p in &catalog.packs {
                println!("{:<24} {:>11} bytes  {}", p.id, p.download, p.version);
            }
        }
        "verify-catalog" => {
            let path = need(args.catalog, "catalog")?;
            let archives = need(args.archives, "archives")?;
            let files = read_keys(&args.keys)?;
            let keys: Vec<&str> = if files.is_empty() {
                let keys = catalog_keys();
                ensure!(!keys.is_empty(), "no catalog key is built in: add crates/verso-update/keys/catalog.pub");
                keys
            } else {
                files.iter().map(String::as_str).collect()
            };
            let bytes = fs::read(&path).with_context(|| path.display().to_string())?;
            let signature = fs::read_to_string(format!("{}.minisig", path.display()))
                .with_context(|| format!("{}.minisig", path.display()))?;
            let catalog = verify_catalog(&bytes, &signature, &keys)?;
            for p in &catalog.packs {
                check_archive(&archives.join(&p.archive), p)?;
            }
            println!("{}: signature and {} archives verified", path.display(), catalog.packs.len());
        }
        "embed-signature" => {
            let dir = need(args.release, "release")?;
            let files = read_keys(&args.keys)?;
            let (keys, _) = release_keys_or(&files)?;
            let appended = release::embed_signature(&dir, &keys, platform)?;
            println!(
                "{}: {}",
                dir.display(),
                if appended { "signature embedded in the zip" } else { "zip already holds it" }
            );
        }
        "verify" => {
            let dir = need(args.release, "release")?;
            let files = read_keys(&args.keys)?;
            let (keys, from) = release_keys_or(&files)?;
            let manifest = release::verify_release(&dir, &keys, platform)?;
            println!(
                "{} {}: signature and {} archives verified with {from}",
                dir.display(),
                manifest.version,
                manifest.components.len()
            );
        }
        "-h" | "--help" => println!("{USAGE}"),
        other => bail!("unknown command {other:?}\n{USAGE}"),
    }
    Ok(())
}

/// The keys from `--key` files, else the built-in ones, and what to call them.
fn release_keys_or(files: &[String]) -> Result<(Vec<&str>, String)> {
    if files.is_empty() {
        let names = release_key_names();
        ensure!(!names.is_empty(), "no release keys are built in: add crates/verso-update/keys/main.pub");
        Ok((release_keys(), format!("built-in keys ({})", names.join(", "))))
    } else {
        Ok((files.iter().map(String::as_str).collect(), "the given keys".into()))
    }
}

fn read_keys(paths: &[PathBuf]) -> Result<Vec<String>> {
    paths.iter().map(|k| fs::read_to_string(k).with_context(|| k.display().to_string())).collect()
}

/// The catalog of every `<id>.json` directly in `dir`, sorted by id and
/// validated as the app will.
fn gather_catalog(dir: &Path, generated: String) -> Result<Catalog> {
    let mut packs = Vec::new();
    for item in fs::read_dir(dir).with_context(|| dir.display().to_string())? {
        let path = item?.path();
        if path.is_file() && path.extension().is_some_and(|e| e == "json") {
            let text = fs::read(&path).with_context(|| path.display().to_string())?;
            let pack: Pack = serde_json::from_slice(&text).with_context(|| path.display().to_string())?;
            ensure!(path.file_stem().is_some_and(|s| *s == *pack.id), "{} holds pack {:?}", path.display(), pack.id);
            packs.push(pack);
        }
    }
    ensure!(!packs.is_empty(), "no pack entries in {}", dir.display());
    packs.sort_by(|a, b| a.id.cmp(&b.id));
    let catalog = Catalog { format: CATALOG_FORMAT, generated, packs };
    catalog.validate()?;
    Ok(catalog)
}

fn check_archive(path: &Path, pack: &Pack) -> Result<()> {
    let mut file = fs::File::open(path).with_context(|| format!("pack {:?}: {}", pack.id, path.display()))?;
    let mut hash = Sha256::new();
    let size = std::io::copy(&mut file, &mut hash)?;
    ensure!(size == pack.download, "{}: {size} bytes, the catalog says {}", path.display(), pack.download);
    let sha = format!("{:x}", hash.finalize());
    ensure!(sha == pack.sha256, "{}: its hash differs from the catalog's", path.display());
    Ok(())
}
