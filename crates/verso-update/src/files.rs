//! Update files the reader copied to the device: a release zip, and the
//! `.tar.gz` part files of optional components. Pure reading, no threads and
//! no writes: [`scan`] looks in the given folders, opens each candidate zip
//! within a byte budget, reads the signed manifest embedded in it
//! (`<prefix>verso/update/release/<version>/latest.json` with its `.minisig`),
//! verifies it with [`verify_manifest`], decides with [`evaluate`] and picks
//! the newest release newer than the installed one. Nothing read from a zip
//! that failed verification is ever returned except as a [`Reason`].
//!
//! The platform only picks the zip names and the entry prefix; the signed
//! manifest decides the version and the platform. Refusals are codes, not
//! English: the app words them.
use crate::check::{self, Offer, Outcome, Refusal};
use crate::{
    Component, Error, Installed, MAX_MANIFEST_BYTES, MAX_SIGNATURE_BYTES, Manifest, Platform, Version, verify_manifest,
};
use std::cell::Cell;
use std::fs;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::UNIX_EPOCH;

/// Where a release's signed manifest lives, relative to the zip's prefix
/// (and, once unpacked, to the storage root): `<RELEASE_DIR>/<version>/latest.json`.
pub const RELEASE_DIR: &str = "verso/update/release";
/// At most this many candidate zips are opened, newest first.
pub const MAX_ZIPS: usize = 8;
/// At most this many part files are considered, newest first.
pub const MAX_PART_FILES: usize = 32;
/// A zip larger than this isn't a Verso release (they are about 13 MB).
pub const MAX_ZIP_BYTES: u64 = 256 << 20;
/// Looking for a zip64 record reads this much of the end of the file.
const TAIL_BYTES: u64 = (64 << 10) + 42;
/// Reading the two embedded entries may read this much more: stored data is
/// at most their limits, and padded deflate streams are cut off.
const ENTRY_BUDGET: u64 = (MAX_MANIFEST_BYTES + MAX_SIGNATURE_BYTES) as u64 + (64 << 10);
/// Opening a zip may read this much: it bounds the central directory,
/// however the archive is built.
pub const OPEN_BUDGET: u64 = 4 << 20;

/// A file on the drive.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileInfo {
    /// The key of the folder it was found in (`top`, `documents`).
    pub folder: String,
    pub path: PathBuf,
    pub size: u64,
    /// Modification time, Unix seconds (0 if unknown).
    pub mtime: u64,
}

/// A verified release zip newer than the installed version.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub file: FileInfo,
    pub manifest: Manifest,
    /// The embedded `latest.json` and `latest.json.minisig`, as verified.
    pub manifest_bytes: Vec<u8>,
    pub signature: String,
    pub offer: Offer,
}

/// A part file that matches an optional component of the offered release.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    pub id: String,
    pub file: FileInfo,
}

/// A changed, installed optional component whose file isn't there: the
/// offer is blocked until it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MissingPart {
    pub id: String,
    /// The file name the manifest's archive has (`fonts-serif-0.6.1.tar.gz`).
    pub name: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    /// A verified release older than the installed one, or than the offered one.
    OlderVersion,
    /// No embedded manifest, several, or not a Verso zip at all.
    NotReleaseZip,
    /// Needs a newer Verso: a changed component's `min_app`, or a newer format.
    NeedsNewer,
    /// No signature, or not one by a key this build trusts for this device.
    NotSigned,
    /// Unreadable, over a limit (including a file over the size cap), or contradicting itself.
    Damaged,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused {
    pub file: FileInfo,
    pub reason: Reason,
}

/// What [`scan`] found.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Found {
    pub update: Option<Candidate>,
    /// Files for the update's optional components that are to be installed.
    pub parts: Vec<Part>,
    pub missing: Vec<MissingPart>,
    /// Files for optional components of the installed version's own kept
    /// release that aren't installed (Downloads installs them without Wi-Fi).
    pub module_parts: Vec<Part>,
    /// Verified zips with nothing to install: the installed version, or a
    /// further copy of the offered release.
    pub quiet: Vec<FileInfo>,
    pub refused: Vec<Refused>,
}

/// The zip name filter and the entry prefix of `platform`.
fn zip_wanted(platform: Platform, name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    let Some(rest) = name.strip_prefix("verso-") else { return false };
    let kobo = name.contains("-kobo");
    rest.starts_with(|c: char| c.is_ascii_digit()) && name.ends_with(".zip") && kobo == (platform == Platform::Kobo)
}

/// Whether a scan looks at a file called `name` on `platform`: a release zip
/// of the platform or a `.tar.gz` part file, and not a `._` copy that
/// macOS leaves beside files.
pub fn wanted(platform: Platform, name: &str) -> bool {
    !name.starts_with("._") && (zip_wanted(platform, name) || name.to_ascii_lowercase().ends_with(".tar.gz"))
}

/// The zip's entry prefix on `platform`: the install root's place in it.
pub fn prefix(platform: Platform) -> &'static str {
    match platform {
        Platform::Kindle => "",
        Platform::Kobo => ".adds/",
    }
}

/// Looks in `folders` (key, path) for update files, for a device of
/// `platform` trusting `keys`, with `installed` (`installed.json`) and the
/// running `app` version. `kept` is the installed version's own verified
/// release manifest, if there is one: its parts that aren't installed are
/// matched to files too (`Found::module_parts`).
pub fn scan(
    folders: &[(&str, &Path)],
    platform: Platform,
    keys: &[&str],
    installed: Option<&Installed>,
    app: &Version,
    kept: Option<&Manifest>,
) -> Found {
    let (mut zips, mut tars) = (Vec::new(), Vec::new());
    for (key, dir) in folders {
        list(key, dir, platform, &mut zips, &mut tars);
    }
    newest_first(&mut zips);
    newest_first(&mut tars);
    zips.truncate(MAX_ZIPS);
    tars.truncate(MAX_PART_FILES);

    let current = installed.map_or(app, |i| &i.version);
    let mut found = Found::default();
    for c in kept.iter().flat_map(|m| &m.components).filter(|c| !c.required) {
        if installed.is_some_and(|i| i.component(&c.id).is_none())
            && let (_, Some(file)) = find_part(c, &tars)
        {
            found.module_parts.push(Part { id: c.id.clone(), file: file.clone() });
        }
    }
    // Offers, newest release first, ties newest file first (zips are sorted).
    let mut offers: Vec<Candidate> = Vec::new();
    for file in zips {
        match read_zip(&file, platform, keys, installed, app) {
            Ok(Checked::Offer(c)) => offers.push(*c),
            Ok(Checked::Quiet(version)) if version < *current => {
                found.refused.push(Refused { file, reason: Reason::OlderVersion })
            }
            Ok(Checked::Quiet(_)) => found.quiet.push(file),
            Err(reason) => found.refused.push(Refused { file, reason }),
        }
    }
    // A stable sort keeps the newest file first among equal versions.
    offers.sort_by(|a, b| b.manifest.version.cmp(&a.manifest.version));
    let mut offers = offers.into_iter();
    if let Some(best) = offers.next() {
        for other in offers {
            if other.manifest.version == best.manifest.version {
                found.quiet.push(other.file);
            } else {
                found.refused.push(Refused { file: other.file, reason: Reason::OlderVersion });
            }
        }
        match_parts(&best, installed, &tars, &mut found);
        found.update = Some(best);
    }
    found
}

fn newest_first(files: &mut [FileInfo]) {
    files.sort_by(|a, b| b.mtime.cmp(&a.mtime).then_with(|| a.path.cmp(&b.path)));
}

/// Regular, UTF-8 named, non-`._` files of `dir` that look like release
/// zips of `platform` or like `.tar.gz` part files. Not recursive.
fn list(key: &str, dir: &Path, platform: Platform, zips: &mut Vec<FileInfo>, tars: &mut Vec<FileInfo>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else { continue };
        if !wanted(platform, name) {
            continue;
        }
        let is_zip = zip_wanted(platform, name);
        let Ok(meta) = fs::symlink_metadata(&path) else { continue };
        if !meta.is_file() {
            continue;
        }
        let mtime = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
        let info = FileInfo { folder: key.to_owned(), path, size: meta.len(), mtime };
        if is_zip { zips.push(info) } else { tars.push(info) }
    }
}

enum Checked {
    Offer(Box<Candidate>),
    /// Verified, nothing to install: this is its version.
    Quiet(Version),
}

fn read_zip(
    file: &FileInfo,
    platform: Platform,
    keys: &[&str],
    installed: Option<&Installed>,
    app: &Version,
) -> Result<Checked, Reason> {
    if file.size > MAX_ZIP_BYTES {
        return Err(Reason::Damaged);
    }
    let (path_version, manifest_bytes, signature) = embedded(&file.path, platform, OPEN_BUDGET)?;
    let manifest = verify_manifest(&manifest_bytes, &signature, keys, platform).map_err(|e| match e {
        Error::UnsupportedFormat(_) => Reason::NeedsNewer,
        Error::Manifest(_) | Error::Catalog(_) => Reason::Damaged,
        _ => Reason::NotSigned,
    })?;
    // A signed manifest in another version's slot would survive unpacking by hand.
    if manifest.version != path_version {
        return Err(Reason::Damaged);
    }
    match check::evaluate(&manifest, installed, app, None) {
        Err(Refusal::NeedsNewerApp { .. }) => Err(Reason::NeedsNewer),
        // Can't happen without `newest_seen`; a zip that says so is odd.
        Err(Refusal::Stale { .. }) => Err(Reason::Damaged),
        Ok(Outcome::UpToDate) => Ok(Checked::Quiet(manifest.version)),
        Ok(Outcome::Available(offer)) => {
            Ok(Checked::Offer(Box::new(Candidate { file: file.clone(), manifest, manifest_bytes, signature, offer })))
        }
    }
}

/// A reader that fails once `left` bytes have been read through it.
pub struct Budget<R> {
    inner: R,
    left: Rc<Cell<u64>>,
}

impl<R: Read> io::Read for Budget<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.inner.read(buf)?;
        let left = self.left.get().checked_sub(n as u64);
        self.left.set(left.unwrap_or(0));
        left.map(|_| n).ok_or_else(|| io::Error::other("over the read budget"))
    }
}

impl<R: Seek> Seek for Budget<R> {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        self.inner.seek(pos)
    }
}

/// Opens the zip at `path` for reading, within the limits a scan keeps:
/// the size cap, no zip64 record, and `left` bytes to read the directory.
fn open(path: &Path, left: &Rc<Cell<u64>>) -> Result<zip::ZipArchive<Budget<fs::File>>, Reason> {
    let mut file = fs::File::open(path).map_err(|_| Reason::Damaged)?;
    // The handle, not the listing, says what is being read.
    let len = file.metadata().map_err(|_| Reason::Damaged)?.len();
    if len > MAX_ZIP_BYTES {
        return Err(Reason::Damaged);
    }
    // Release zips never need zip64, and a zip64 record can declare millions
    // of entries, which `ZipArchive::new` allocates for before reading any.
    // The whole tail is scanned: the crate falls back to earlier end records.
    let mut tail = Vec::new();
    file.seek(SeekFrom::Start(len.saturating_sub(TAIL_BYTES))).map_err(|_| Reason::Damaged)?;
    (&mut file).take(TAIL_BYTES).read_to_end(&mut tail).map_err(|_| Reason::Damaged)?;
    // Only a locator right before an end record counts, as for the crate:
    // the bytes alone can occur by chance in compressed data.
    if tail.windows(24).any(|w| w[..4] == *b"PK\x06\x07" && w[20..] == *b"PK\x05\x06") {
        return Err(Reason::Damaged);
    }
    file.seek(SeekFrom::Start(0)).map_err(|_| Reason::Damaged)?;
    zip::ZipArchive::new(Budget { inner: file, left: left.clone() }).map_err(|_| Reason::Damaged)
}

/// A zip opened as a scan opens it, for unpacking: the same limits apply
/// while opening. Reading its entries afterwards is bounded by the caller
/// (their listed sizes) and the size cap.
pub fn open_zip(path: &Path) -> Result<zip::ZipArchive<Budget<fs::File>>, Reason> {
    let left = Rc::new(Cell::new(OPEN_BUDGET));
    let zip = open(path, &left)?;
    left.set(MAX_ZIP_BYTES);
    Ok(zip)
}

/// The version in the path of the zip's one embedded manifest, and its bytes
/// and signature. Opening reads at most `budget` bytes.
fn embedded(path: &Path, platform: Platform, budget: u64) -> Result<(Version, Vec<u8>, String), Reason> {
    let left = Rc::new(Cell::new(budget));
    let mut zip = open(path, &left)?;
    // Reading the entries gets a finite budget too: a deflate stream of empty
    // blocks yields nothing while consuming the whole file.
    left.set(ENTRY_BUDGET);

    let head = format!("{}{RELEASE_DIR}/", prefix(platform));
    let mut found: Vec<(Version, String)> = Vec::new();
    for i in 0..zip.len() {
        let Some(Ok(name)) = zip.name_for_index(i) else { continue };
        if let Some(version) = name.strip_prefix(&head).and_then(|r| r.strip_suffix("/latest.json"))
            && let Ok(version) = version.parse::<Version>()
        {
            found.push((version, name.into_owned()));
        }
    }
    let [(version, name)] = found.as_slice() else { return Err(Reason::NotReleaseZip) };
    let manifest = read_entry(&mut zip, name, MAX_MANIFEST_BYTES)?.ok_or(Reason::Damaged)?;
    let signature = read_entry(&mut zip, &format!("{name}.minisig"), MAX_SIGNATURE_BYTES)?.ok_or(Reason::NotSigned)?;
    let signature = String::from_utf8(signature).map_err(|_| Reason::NotSigned)?;
    Ok((version.clone(), manifest, signature))
}

/// An entry's bytes, at most `max` of them: `None` if it isn't there, an
/// error if it is longer or unreadable.
fn read_entry<R: Read + Seek>(zip: &mut zip::ZipArchive<R>, name: &str, max: usize) -> Result<Option<Vec<u8>>, Reason> {
    let entry = match zip.by_name(name) {
        Ok(entry) => entry,
        Err(zip::result::ZipError::FileNotFound) => return Ok(None),
        Err(_) => return Err(Reason::Damaged),
    };
    let mut bytes = Vec::new();
    entry.take(max as u64 + 1).read_to_end(&mut bytes).map_err(|_| Reason::Damaged)?;
    if bytes.len() > max {
        return Err(Reason::Damaged);
    }
    Ok(Some(bytes))
}

/// The file name of an archive URL: its last path segment, which may be a
/// full address.
fn archive_name(url: &str) -> &str {
    let url = url.split(['?', '#']).next().unwrap_or(url);
    url.rsplit('/').next().unwrap_or(url)
}

/// What follows an archive's name stem in a file name: the end, or a
/// character that isn't part of a longer version (`fonts-0.6.1` isn't `fonts-0.6.10`).
fn rest_ok(rest: &str) -> bool {
    rest == ".tar.gz" || rest.chars().next().is_some_and(|c| !c.is_ascii_digit() && c != '.')
}

/// The file for the optional component `c` among `tars`, and the archive's
/// file name: by the start of the archive's name (a browser's renamed copy
/// still matches) and its exact size. No file for a name nothing can be
/// matched by.
fn find_part<'a>(c: &Component, tars: &'a [FileInfo]) -> (String, Option<&'a FileInfo>) {
    let name = archive_name(&c.archive.url);
    let stem = name.strip_suffix(".tar.gz").unwrap_or(name).to_ascii_lowercase();
    if stem.is_empty() || stem.len() == name.len() {
        return (name.to_owned(), None);
    }
    let file = tars.iter().find(|f| {
        f.size == c.archive.size
            && f.path
                .file_name()
                .and_then(|n| n.to_str())
                .and_then(|n| n.to_ascii_lowercase().strip_prefix(&stem).map(rest_ok))
                == Some(true)
    });
    (name.to_owned(), file)
}

/// Matches `tars` to the optional components the update changes or adds
/// ([`find_part`]). A changed, installed component without a file goes to
/// `missing`.
fn match_parts(best: &Candidate, installed: Option<&Installed>, tars: &[FileInfo], found: &mut Found) {
    for c in best.manifest.components.iter().filter(|c| !c.required) {
        let had = installed.and_then(|i| i.component(&c.id));
        if had.is_some_and(|h| h.hash == c.hash) {
            continue;
        }
        let (name, file) = find_part(c, tars);
        match (file, had) {
            (Some(f), _) => found.parts.push(Part { id: c.id.clone(), file: f.clone() }),
            (None, Some(_)) => found.missing.push(MissingPart { id: c.id.clone(), name }),
            (None, None) => {}
        }
    }
}

#[cfg(test)]
mod tests;
