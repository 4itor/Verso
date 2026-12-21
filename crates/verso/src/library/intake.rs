//! Shared book intake: how a received file becomes a library book, for the
//! Wi-Fi transfer Books tab and catalogue downloads alike.
//!
//! A book file arrives under a hidden part name, is checked the way the
//! library scanner reads it (header `sniff`, then the format's metadata
//! reader), and is renamed to a free name without overwriting. Nothing here
//! knows HTTP: failures are the plain [`Error`], and the caller (transfer)
//! maps them to its responses. [`Space`] is the one free-space reservation
//! shared through `Store`, so an upload and a download can't both spend
//! [`FREE_SPACE_RESERVE`].

use std::ffi::OsStr;
use std::fs::File;
use std::io::{self, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use sha2::{Digest, Sha256};

use super::collections::{self, Collections};
use super::format::{BookFormat, TextFiles};
use super::worker;
use super::{Book, Cover, LibraryIndex, Metadata};
use crate::lock::MutexExt;
use crate::store::{Store, book_id_with_size};

/// Test-only free-space probe, shaped like updates' real one.
#[cfg(test)]
pub(crate) type FreeSpace = Arc<dyn Fn(&Path) -> io::Result<u64> + Send + Sync>;

/// Free space kept in reserve before writing an upload or download (50 MiB).
pub const FREE_SPACE_RESERVE: u64 = 50 * 1024 * 1024;

/// The part file books are received under: `.verso-upload.part`, or
/// `.verso-upload.2.part` and so on while several go to one folder.
pub const UPLOAD_PART: &str = ".verso-upload";

/// A part file older than this was left by a receive that never finished
/// (a crash or power loss). A running receive writes far more often.
const STALE_PART: Duration = Duration::from_secs(10 * 60);

pub(crate) const ZIP_HEADER: &[u8; 4] = b"PK\x03\x04";
pub(crate) const PDF_HEADER: &[u8; 5] = b"%PDF-";

/// PDF readers accept `%PDF-` anywhere in this many leading bytes (after a
/// BOM or a mail gateway's junk), so the check does too.
pub(crate) const PDF_HEADER_WITHIN: usize = 1024;

/// A TAR (`.cbt`) has "ustar" at this offset of its first header.
const TAR_MAGIC: (usize, &[u8; 5]) = (257, b"ustar");

/// An FB2 starts with `<?xml` or `<FictionBook` within this many bytes
/// (after a BOM and blank lines).
const FB2_HEADER_WITHIN: usize = 64;

/// The refusal for a file that isn't a book; the transfer page says the same.
const UNSUPPORTED_BOOK: &str = "Only EPUB, PDF, FB2, comic (CBZ, CBT), Markdown and text (TXT) books can be added here. Use the Files tab for other files.";
const WINDOWS_UNSAFE: [char; 7] = [':', '*', '?', '"', '<', '>', '|'];
const MAX_FILENAME_BYTES: usize = 235;

/// Why receiving a book failed, before either caller dresses it up (transfer
/// answers `Response`s; downloads record a status). Plain and semantic: no
/// HTTP status and no caller-specific wording lives here.
#[derive(Debug)]
pub enum Error {
    /// No destination was given.
    DestinationMissing,
    /// The folder is not inside a configured library root (relative, `..`,
    /// or outside every root).
    DestinationOutside,
    /// The folder is under a root but hidden or a `.sdr` sidecar.
    DestinationHidden,
    /// The path exists but is not a folder.
    DestinationNotFolder,
    /// The folder does not exist.
    DestinationNotFound,
    /// The folder could not be opened.
    DestinationUnreadable,
    /// The folder is spelled differently from how its parent lists it
    /// (a FAT short name or trailing dots).
    DestinationAlias,
    /// The file name isn't a usable book name (with why).
    Name(&'static str),
    /// The storage has no room beside what receives have reserved.
    SpaceFull,
    /// Free space could not be read.
    SpaceUnreadable(io::Error),
    /// The first bytes say it isn't the book its name claims.
    Invalid(&'static str),
    /// The format's metadata reader refused the file.
    Metadata(anyhow::Error),
    /// Writing, renaming or statting the file failed.
    Io { context: &'static str, error: io::Error },
    /// The shared library worker isn't running: the file stays on disk for
    /// the next scan.
    WorkerStopped,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::DestinationMissing => write!(f, "no destination folder"),
            Self::DestinationOutside => write!(f, "destination outside the library"),
            Self::DestinationHidden => write!(f, "destination hidden or a sidecar folder"),
            Self::DestinationNotFolder => write!(f, "destination is not a folder"),
            Self::DestinationNotFound => write!(f, "destination folder does not exist"),
            Self::DestinationUnreadable => write!(f, "destination folder could not be opened"),
            Self::DestinationAlias => write!(f, "destination not spelled as listed"),
            Self::Name(msg) | Self::Invalid(msg) => write!(f, "{msg}"),
            Self::SpaceFull => write!(f, "not enough free space"),
            Self::SpaceUnreadable(e) => write!(f, "could not check free space: {e}"),
            Self::Metadata(e) => write!(f, "{e:#}"),
            Self::Io { context, error } => write!(f, "{context}: {error}"),
            Self::WorkerStopped => write!(f, "the library worker stopped"),
        }
    }
}

impl std::error::Error for Error {}

/// Free space on the storage, less what running receives have reserved but
/// not written yet. One per `Store` ([`Store::space`]), shared by uploads
/// and downloads: each receive reserves its size until its bytes are
/// written, so two receives side by side can't each see the same free
/// space and together eat into [`FREE_SPACE_RESERVE`].
#[derive(Clone)]
pub struct Space {
    pending: Arc<Mutex<u64>>,
    /// Test-only free-space probe; production reads the real filesystem.
    #[cfg(test)]
    free: Arc<Mutex<Option<FreeSpace>>>,
}

impl Space {
    pub(crate) fn new() -> Self {
        Self {
            pending: Arc::new(Mutex::new(0)),
            #[cfg(test)]
            free: Arc::new(Mutex::new(None)),
        }
    }

    /// Test-only: report free space through `free` instead of the device.
    #[cfg(test)]
    pub(crate) fn with_free(free: FreeSpace) -> Self {
        let space = Self::new();
        *space.free.lock_unpoisoned() = Some(free);
        space
    }

    fn free_space(&self, dir: &Path) -> io::Result<u64> {
        #[cfg(test)]
        if let Some(free) = self.free.lock_unpoisoned().as_ref() {
            return free(dir);
        }
        crate::update::download::free_space(dir)
    }

    /// `Ok` if `dir`'s storage has room for `size` more bytes and the
    /// reserve, beside what's reserved.
    pub fn check(&self, dir: &Path, size: u64) -> Result<(), Error> {
        let pending = self.pending.lock_unpoisoned();
        self.fits(dir, size, *pending)
    }

    /// Like `check`, and holds `size` bytes for the caller until it has
    /// written them (`Reservation::wrote`) or drops the reservation.
    pub fn reserve(&self, dir: &Path, size: u64) -> Result<Reservation, Error> {
        // Held across the reading, so two receives can't both pass on it.
        let mut pending = self.pending.lock_unpoisoned();
        self.fits(dir, size, *pending)?;
        *pending = pending.saturating_add(size);
        Ok(Reservation { pending: self.pending.clone(), left: size })
    }

    fn fits(&self, dir: &Path, size: u64, pending: u64) -> Result<(), Error> {
        match self.free_space(dir) {
            Ok(free) if free.saturating_sub(pending) < size.saturating_add(FREE_SPACE_RESERVE) => Err(Error::SpaceFull),
            Ok(_) => Ok(()),
            Err(e) => {
                log::warn!("intake: reading free space for {}: {e}", dir.display());
                Err(Error::SpaceUnreadable(e))
            }
        }
    }
}

/// Bytes a receive will still write; released as they reach storage (where
/// free space shows them) or when dropped.
pub struct Reservation {
    pending: Arc<Mutex<u64>>,
    left: u64,
}

impl Reservation {
    /// Bytes still held for this receive.
    pub fn pending(&self) -> u64 {
        self.left
    }

    /// `n` more bytes reached storage.
    pub fn wrote(&mut self, n: u64) {
        let n = n.min(self.left);
        if n > 0 {
            self.left -= n;
            let mut pending = self.pending.lock_unpoisoned();
            *pending = pending.saturating_sub(n);
        }
    }
}

impl Drop for Reservation {
    fn drop(&mut self) {
        let left = self.left;
        self.wrote(left);
    }
}

/// A file being received: written under a temporary name, and deleted
/// unless it's finished, however its handler ends (an error, a broken
/// connection, the process stopping).
pub struct PartFile {
    path: PathBuf,
    file: Option<File>,
    /// Its real path, while it's in `PARTS`.
    live: Option<PathBuf>,
}

/// The real paths of the part files being written, which a sweep of
/// stale ones must leave alone whatever their dates say: the clock can
/// jump forward while Wi-Fi brings the time.
static PARTS: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

fn parts() -> std::sync::MutexGuard<'static, Vec<PathBuf>> {
    PARTS.lock_unpoisoned()
}

/// Removes `path`, a part file nothing has written to for a long time,
/// unless one of this process's receives is writing it.
pub fn remove_stale_part(path: &Path) -> io::Result<bool> {
    let parts = parts();
    if std::fs::canonicalize(path).is_ok_and(|real| parts.contains(&real)) {
        return Ok(false);
    }
    std::fs::remove_file(path)?;
    Ok(true)
}

/// Renames without replacing what's at `to`. Where the storage can't
/// refuse that itself (the Kindle's), `rename_free` checks first; the lock
/// keeps two of this process's receivers from passing that check together.
pub fn rename_noreplace(from: &Path, to: &Path) -> io::Result<()> {
    static RENAMES: Mutex<()> = Mutex::new(());
    let _one_at_a_time = RENAMES.lock_unpoisoned();
    super::files::rename_free(from, to)
}

/// Creates a part file for `name` in `dir`: `<name>.part`, or
/// `<name>.<n>.part` while several receives share the folder.
pub fn create_part(dir: &Path, name: &str) -> io::Result<PartFile> {
    let first = dir.join(format!("{name}.part"));
    match PartFile::create(first) {
        Ok(part) => return Ok(part),
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
        Err(e) => return Err(e),
    }
    for n in 2u32..=64 {
        let candidate = dir.join(format!("{name}.{n}.part"));
        match PartFile::create(candidate) {
            Ok(part) => return Ok(part),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
    Err(io::Error::new(io::ErrorKind::AlreadyExists, "too many simultaneous receives with the same name"))
}

/// Removes the stale part files (see `STALE_PART`) a crashed receive left
/// in `dir`.
pub fn sweep_stale_parts(dir: &Path) {
    let Ok(read) = std::fs::read_dir(dir) else { return };
    for entry in read.flatten() {
        let Ok(name) = entry.file_name().into_string() else { continue };
        if !is_upload_part(&name) {
            continue;
        }
        if let Ok(meta) = entry.metadata()
            && meta.is_file()
        {
            remove_stale_part_file(&entry.path(), &meta);
        }
    }
}

/// An upload's part file: `.verso-upload.part` or `.verso-upload.<n>.part`.
pub(crate) fn is_upload_part(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower
        .strip_prefix(UPLOAD_PART)
        .and_then(|rest| rest.strip_suffix(".part"))
        .is_some_and(|n| n.is_empty() || n.strip_prefix('.').is_some_and(|n| n.parse::<u32>().is_ok()))
}

/// Removes a part file that no receive has written to for `STALE_PART`: it was
/// left by a crash or power loss, and it's hidden, so nobody would see it
/// taking space. One this process is writing stays, whatever its date.
fn remove_stale_part_file(path: &Path, meta: &std::fs::Metadata) {
    let age = meta.modified().ok().and_then(|t| SystemTime::now().duration_since(t).ok());
    if age.is_none_or(|age| age < STALE_PART) {
        return;
    }
    match remove_stale_part(path) {
        Ok(true) => log::info!("intake: removed an unfinished receive, {}", path.display()),
        Ok(false) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => log::warn!("intake: removing {}: {e}", path.display()),
    }
}

impl PartFile {
    /// Creates `path`, which must not exist yet.
    pub fn create(path: PathBuf) -> io::Result<Self> {
        let mut parts = parts();
        let file = File::options().write(true).create_new(true).open(&path)?;
        let live = std::fs::canonicalize(&path).ok();
        parts.extend(live.clone());
        Ok(Self { path, file: Some(file), live })
    }

    /// No longer protected from a sweep: renamed or about to be deleted.
    fn retire(&mut self) {
        if let Some(live) = self.live.take() {
            parts().retain(|p| *p != live);
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Flushes the data to storage. The handle stays open for the sync after
    /// the rename, and the part file stays guarded for cleanup until then.
    pub fn sync(&mut self) -> io::Result<()> {
        if let Some(file) = self.file.as_mut() {
            file.flush()?;
            file.sync_all()?;
        }
        Ok(())
    }

    /// Whether this part is still this file (not yet renamed away): a
    /// cancelled download checks it before the rename, so a cancel that
    /// landed while its metadata was read is reported as cancelled, and
    /// the part is deleted by this guard's drop.
    pub fn cancelled_before_rename(&self) -> bool {
        !self.path.as_os_str().is_empty() && self.path.exists()
    }

    /// Syncs the renamed file through the handle kept open across the rename.
    /// On Linux VFAT (Kobo's /mnt/onboard), rename only marks the inode dirty,
    /// so without this a power cut soon after can leave a 0-byte book (see
    /// `store::atomic_bytes`).
    fn renamed(&mut self) -> io::Result<()> {
        self.path = PathBuf::new();
        self.retire();
        match self.file.take() {
            Some(file) => file.sync_all(),
            None => Ok(()),
        }
    }

    /// Flushes the file to storage and renames it to `to`.
    pub fn finish(mut self, to: &Path) -> io::Result<()> {
        self.sync()?;
        std::fs::rename(&self.path, to)?;
        self.renamed()
    }

    /// Renames to `to` without overwriting an existing file. On error, keeps
    /// the part file path so a caller can retry on `AlreadyExists` or let Drop
    /// delete it.
    pub fn try_finish_noreplace(&mut self, to: &Path) -> io::Result<()> {
        self.sync()?;
        rename_noreplace(&self.path, to)?;
        self.renamed()
    }
}

impl Write for PartFile {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        self.file.as_mut().ok_or(io::ErrorKind::NotConnected)?.write(data)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.as_mut().map_or(Ok(()), |f| f.flush())
    }
}

impl Drop for PartFile {
    fn drop(&mut self) {
        drop(self.file.take());
        self.retire();
        if !self.path.as_os_str().is_empty()
            && let Err(e) = std::fs::remove_file(&self.path)
            && e.kind() != io::ErrorKind::NotFound
        {
            log::warn!("intake: deleting {}: {e}", self.path.display());
        }
    }
}

/// Checks that a received book name is a safe filename of any [`BookFormat`]
/// (no path separators, dotfiles or control chars; Windows-reserved
/// punctuation is replaced so the Kindle stays readable over USB).
pub fn sanitize_book_name(raw: &str) -> Result<String, Error> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed == "."
        || trimmed == ".."
        || trimmed.starts_with('.')
        || trimmed.contains(['/', '\\'])
        || trimmed.chars().any(char::is_control)
    {
        return Err(Error::Name("Invalid file name."));
    }
    if !BookFormat::is_book(Path::new(trimmed)) {
        return Err(Error::Name(UNSUPPORTED_BOOK));
    }
    let cleaned: String = trimmed.chars().map(|c| if WINDOWS_UNSAFE.contains(&c) { '_' } else { c }).collect();
    let stem = super::format::split_name(&cleaned).0.trim();
    if stem.is_empty() || stem.starts_with('.') || stem.to_ascii_lowercase().ends_with(".sdr") {
        return Err(Error::Name("Invalid file name."));
    }
    if cleaned.len() > MAX_FILENAME_BYTES {
        return Err(Error::Name("That file name is too long."));
    }
    Ok(cleaned)
}

/// Validates that `folder` is an existing directory inside one of the
/// configured library roots, with no `..`, symlink escapes, dotfiles or `.sdr`
/// segments. Returns the normalized path under the configured root.
///
/// The hidden check goes by name, so every folder under the root must be
/// spelled as its parent lists it (`list`): on FAT, `ADDS~1` reaches `.adds`
/// and `canonicalize` keeps the short name.
pub fn validate_destination(
    folder: &str,
    roots: &[PathBuf],
    list: fn(&Path) -> io::Result<Vec<String>>,
) -> Result<PathBuf, Error> {
    let folder = folder.trim();
    if folder.is_empty() || folder.contains('\0') {
        return Err(Error::DestinationMissing);
    }
    let raw = Path::new(folder);
    if !raw.is_absolute() || raw.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err(Error::DestinationOutside);
    }
    let canon = match std::fs::canonicalize(raw) {
        Ok(c) => c,
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            return Err(Error::DestinationNotFound);
        }
        Err(_) => return Err(Error::DestinationUnreadable),
    };
    if !canon.is_dir() {
        return Err(Error::DestinationNotFolder);
    }
    let roots = collections::distinct_roots(roots);
    for root in &roots {
        let Ok(canon_root) = std::fs::canonicalize(root) else { continue };
        let Ok(rel) = canon.strip_prefix(&canon_root) else { continue };
        if has_hidden_or_sidecar(rel) {
            return Err(Error::DestinationHidden);
        }
        // Also check the lexical components under the root so a hidden symlink
        // pointing at a visible folder is refused too.
        let raw_rel = collections::normalize(raw).strip_prefix(root).ok().map(Path::to_path_buf);
        if raw_rel.as_deref().is_some_and(has_hidden_or_sidecar) {
            return Err(Error::DestinationHidden);
        }
        let unlisted = |base: &Path, rel: &Path| -> io::Result<bool> {
            let mut dir = base.to_path_buf();
            for c in rel.components() {
                let name = c.as_os_str().to_string_lossy();
                if unlisted_alias(list, &dir, &name)? {
                    return Ok(true);
                }
                dir.push(c);
            }
            Ok(false)
        };
        let spelled = unlisted(&canon_root, rel).and_then(|canon_alias| match &raw_rel {
            Some(raw_rel) if !canon_alias => unlisted(root, raw_rel),
            _ => Ok(canon_alias),
        });
        match spelled {
            Ok(false) => {}
            Ok(true) => {
                log::info!("intake: refusing a destination not spelled as listed: {}", raw.display());
                return Err(Error::DestinationAlias);
            }
            Err(_) => return Err(Error::DestinationUnreadable),
        }
        return Ok(collections::normalize(&root.join(rel)));
    }
    Err(Error::DestinationOutside)
}

fn has_hidden_or_sidecar(rel: &Path) -> bool {
    rel.components().any(|c| {
        let name = c.as_os_str().to_string_lossy();
        // FAT drops trailing dots and spaces: `Book.sdr.` is `Book.sdr`.
        name.starts_with('.') || name.trim_end_matches(['.', ' ']).to_ascii_lowercase().ends_with(".sdr")
    })
}

/// Whether `name` in `dir` reaches an entry that `dir` (as `list` reads
/// it) doesn't list under that spelling, ASCII case aside: a FAT short name
/// or a name with trailing dots.
pub fn unlisted_alias(list: fn(&Path) -> io::Result<Vec<String>>, dir: &Path, name: &str) -> io::Result<bool> {
    if list(dir)?.iter().any(|n| n.eq_ignore_ascii_case(name)) {
        return Ok(false);
    }
    match std::fs::symlink_metadata(dir.join(name)) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        _ => Ok(true),
    }
}

/// The names a folder lists.
pub fn list_names(dir: &Path) -> io::Result<Vec<String>> {
    std::fs::read_dir(dir)?.map(|entry| Ok(entry?.file_name().to_string_lossy().into_owned())).collect()
}

/// The default folder for a received book among `roots`: the existing root
/// holding the most books in `index` (the first on a tie), or the first
/// root while none exists or the library is empty. Transfer's folder list
/// and catalogue downloads both pick by this rule.
pub fn default_folder(index: &LibraryIndex, roots: &[PathBuf]) -> Option<PathBuf> {
    let roots = collections::distinct_roots(roots);
    let tree = Collections::from_index(index, &roots);
    // Where the books are; the first folder on a tie, as in an empty library.
    let mut best: Option<(usize, PathBuf)> = None;
    for root in roots.iter().filter(|root| root.is_dir()) {
        let count = tree.folders.get(root).map_or(0, |f| f.count);
        if best.as_ref().is_none_or(|(b, _)| count > *b) {
            best = Some((count, root.clone()));
        }
    }
    best.map(|(_, root)| root).or_else(|| roots.first().cloned())
}

/// [`sniff`]'s refusal of a text file, also given to a catalogue
/// download that turns out to be an HTML page.
pub const NOT_TEXT: &str = "This file isn't a text file. Use the Files tab for other files.";
/// [`sniff`]'s refusal of a Markdown file (see [`NOT_TEXT`]).
pub const NOT_MARKDOWN: &str = "This file isn't valid UTF-8 Markdown. Use the Files tab for other files.";

/// Refuses a book whose first bytes show it isn't one: an EPUB starts with
/// a zip header; Markdown is UTF-8 without NUL bytes.
pub fn sniff(format: BookFormat, name: &str, first: &[u8]) -> Result<(), Error> {
    match format {
        BookFormat::Epub => {
            if first.len() < ZIP_HEADER.len() || &first[..ZIP_HEADER.len()] != ZIP_HEADER {
                return Err(Error::Invalid("This file isn't a valid EPUB. Use the Files tab for other files."));
            }
        }
        BookFormat::Pdf => {
            let window = &first[..first.len().min(PDF_HEADER_WITHIN)];
            if !window.windows(PDF_HEADER.len()).any(|w| w == PDF_HEADER) {
                return Err(Error::Invalid("This file isn't a valid PDF. Use the Files tab for other files."));
            }
        }
        BookFormat::Comic => {
            let valid = if is_cbt(name) {
                first.get(TAR_MAGIC.0..TAR_MAGIC.0 + TAR_MAGIC.1.len()) == Some(TAR_MAGIC.1)
            } else {
                first.starts_with(ZIP_HEADER)
            };
            if !valid {
                return Err(Error::Invalid("This file isn't a valid comic. Use the Files tab for other files."));
            }
        }
        BookFormat::Fb2 => {
            let valid = if is_zipped_fb2(name) {
                first.starts_with(ZIP_HEADER)
            } else {
                let window = &first[..first.len().min(FB2_HEADER_WITHIN)];
                let start = window.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(window).trim_ascii_start();
                start.starts_with(b"<?xml") || start.starts_with(b"<FictionBook")
            };
            if !valid {
                return Err(Error::Invalid("This file isn't a valid FB2 book. Use the Files tab for other files."));
            }
        }
        BookFormat::Text => {
            // UTF-16 holds NUL bytes; anything else with one isn't text.
            let utf16 = first.starts_with(&[0xFF, 0xFE]) || first.starts_with(&[0xFE, 0xFF]);
            if !utf16 && first.contains(&0) {
                return Err(Error::Invalid(NOT_TEXT));
            }
        }
        BookFormat::Markdown => {
            let invalid_utf8 = std::str::from_utf8(first).err().is_some_and(|e| e.error_len().is_some());
            if first.contains(&0) || invalid_utf8 {
                return Err(Error::Invalid(NOT_MARKDOWN));
            }
        }
    }
    Ok(())
}

/// Refuses a book of `size` bytes too big for its format's reader: Markdown
/// over 16 MB, plain FB2 and text over [`super::fb2::XML_LIMIT`].
pub fn size_limit(format: BookFormat, name: &str, size: u64) -> Result<(), &'static str> {
    if format == BookFormat::Markdown && size > crate::markdown::MAX_BYTES as u64 {
        return Err("Markdown files can be at most 16 MB.");
    }
    let plain_xml = format == BookFormat::Fb2 && !is_zipped_fb2(name);
    if (plain_xml || format == BookFormat::Text) && size > super::fb2::XML_LIMIT {
        return Err("FB2 and text files can be at most 256 MB.");
    }
    Ok(())
}

/// Whether an FB2 is zipped (`.fbz`, `.fb2.zip`) rather than plain XML.
pub fn is_zipped_fb2(name: &str) -> bool {
    !super::format::split_name(name).1.is_some_and(|e| e.eq_ignore_ascii_case("fb2"))
}

/// `Err` when the library would hide a text file named `name` of `size`
/// bytes, with why; `Ok` when it would list it.
pub fn text_shown(rule: &TextFiles, name: &str, size: u64) -> Result<(), String> {
    const CHANGE: &str = "Change this in Settings → Library → Text files.";
    if !rule.show {
        Err(format!("Text files are hidden. {CHANGE}"))
    } else if !rule.names(name) {
        Err("Text files named README, LICENSE and similar are always hidden.".into())
    } else if !rule.size(size) {
        Err(format!("Text files under {} KB are hidden. {CHANGE}", rule.min_kb))
    } else {
        Ok(())
    }
}

/// Whether a comic is a TAR (`.cbt`) rather than a ZIP (`.cbz`).
pub fn is_cbt(name: &str) -> bool {
    Path::new(name).extension().is_some_and(|e| e.eq_ignore_ascii_case("cbt"))
}

/// How many leading bytes the header check needs for this format and name.
pub fn header_bytes(format: BookFormat, name: &str) -> usize {
    match format {
        BookFormat::Epub => ZIP_HEADER.len(),
        BookFormat::Pdf => PDF_HEADER_WITHIN,
        BookFormat::Comic if is_cbt(name) => TAR_MAGIC.0 + TAR_MAGIC.1.len(),
        BookFormat::Comic => ZIP_HEADER.len(),
        BookFormat::Fb2 if is_zipped_fb2(name) => ZIP_HEADER.len(),
        BookFormat::Fb2 => FB2_HEADER_WITHIN,
        BookFormat::Markdown | BookFormat::Text => 1,
    }
}

/// Reads a saved book file the way the library scanner reads it: the
/// format's metadata reader for `format` (the part file's own name carries
/// no book extension). The error carries the reader's failure with the
/// same wording the transfer page has always shown ("Not a valid EPUB: …").
pub fn read_book_metadata(path: &Path, format: BookFormat) -> Result<Metadata, Error> {
    let (read, invalid) = match format {
        BookFormat::Epub => (super::epub::read_metadata(path), "Not a valid EPUB"),
        BookFormat::Pdf => (super::pdf::read_metadata(path), "Not a valid PDF"),
        BookFormat::Comic => (super::comic::read_metadata(path), "Not a valid comic"),
        BookFormat::Fb2 => (super::fb2::read_metadata(path), "Not a valid FB2 book"),
        BookFormat::Text => (super::text::read_metadata(path), "Not a valid text file"),
        BookFormat::Markdown => (crate::markdown::read_metadata(path), "Not a valid Markdown file"),
    };
    read.map_err(|e| Error::Metadata(e.context(invalid.to_owned())))
}

/// Renames `part` to `name` in `dir`, or `Name (2).<ext>`, `Name (3).<ext>`, …
/// on a clash (including an orphan `.sdr` sidecar), never overwriting.
/// Returns the final path.
pub fn finish_book_part(part: &mut PartFile, dir: &Path, name: &str) -> io::Result<PathBuf> {
    let plain = dir.join(name);
    for _ in 0..32 {
        let candidate = if super::files::target_free(&plain, true).map_err(io::Error::other)? {
            plain.clone()
        } else {
            super::files::next_free_name(dir, OsStr::new(name), true).map_err(io::Error::other)?
        };
        match part.try_finish_noreplace(&candidate) {
            Ok(()) => return Ok(candidate),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(io::Error::new(io::ErrorKind::AlreadyExists, "couldn't pick a free file name"))
}

/// The library's entry for a book just saved at `target`.
pub fn library_book(target: &Path, mut metadata: Metadata, fingerprint: String) -> Result<Book, Error> {
    if metadata.title.is_empty() {
        // The whole extension goes: `Book.fb2.zip` is "Book".
        let name = target.file_name().unwrap_or_default().to_string_lossy();
        metadata.title = super::format::split_name(&name).0.to_owned();
    }
    let stamp = std::fs::metadata(target)
        .map_err(|e| Error::Io { context: "Couldn't read the saved book.", error: e })
        .and_then(|m| {
            worker::stamp(&m)
                .map_err(|e| Error::Io { context: "Couldn't read the saved book.", error: io::Error::other(e) })
        })?;
    let drm_protected = metadata.drm_protected;
    Ok(Book {
        path: collections::normalize(target),
        id: String::new(),
        annotation_id: String::new(),
        legacy_id: book_id_with_size(target, stamp.size).unwrap_or_default(),
        fingerprint,
        fingerprint_attempted: true,
        stamp,
        metadata,
        error: None,
        cover: Cover::Pending,
        available: true,
        metadata_pending: false,
        drm_protected,
    })
}

/// Adds a finished book file to the library through the shared worker,
/// without a scan pass, returning the entry with its assigned ids. With no
/// worker running the file stays on disk for the next scan
/// (`WorkerStopped`); `store`'s worker is the running one, as uploads find.
pub fn add_book(store: &Store, book: Book) -> Result<Book, Error> {
    let Some(worker) = store.running_library_worker() else {
        return Err(Error::WorkerStopped);
    };
    worker.add_book(book).ok_or(Error::WorkerStopped)
}

/// Hashes the bytes of a receive so far (`receive_book`'s first chunk).
pub struct Hasher {
    inner: Sha256,
}

impl Hasher {
    pub fn new() -> Self {
        Self { inner: Sha256::new() }
    }

    pub fn update(&mut self, bytes: &[u8]) {
        self.inner.update(bytes);
    }

    pub fn finish(self) -> String {
        format!("{:x}", self.inner.finalize())
    }
}

impl Default for Hasher {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn concurrent_reservations_keep_the_reserve() {
        let space = Space::with_free(Arc::new(|_| Ok(FREE_SPACE_RESERVE + 100)));
        let dir = Path::new("/");
        let mut first = space.reserve(dir, 60).unwrap();
        // Alone it would fit; beside the first receive's 60 bytes it doesn't.
        assert!(matches!(space.reserve(dir, 60), Err(Error::SpaceFull)));
        assert!(matches!(space.check(dir, 60), Err(Error::SpaceFull)));
        assert!(space.reserve(dir, 40).is_ok());
        // Written bytes show in free space (a fixed fake here), so they leave
        // the reservation; the rest goes when the receive ends.
        first.wrote(30);
        assert!(space.check(dir, 70).is_ok());
        drop(first);
        assert!(space.reserve(dir, 100).is_ok());
    }

    /// On FAT storage `HIDDEN~1` is another spelling of `.hidden`, and
    /// `canonicalize` keeps it. The test storage can't make them one folder, so
    /// the listing leaves out names holding `~`, as FAT's listing would.
    #[test]
    fn destinations_must_be_spelled_as_their_folder_lists_them() {
        fn fat_listing(dir: &Path) -> io::Result<Vec<String>> {
            Ok(list_names(dir)?.into_iter().filter(|n| !n.contains('~')).collect())
        }
        let dir = tempfile::tempdir().unwrap();
        let library_dir = dir.path().join("library");
        std::fs::create_dir_all(&library_dir).unwrap();
        let roots = [library_dir.clone()];
        std::fs::create_dir_all(library_dir.join("HIDDEN~1/data")).unwrap();
        std::fs::create_dir_all(library_dir.join("Novels/Old~1")).unwrap();
        for folder in ["HIDDEN~1", "HIDDEN~1/data", "Novels/Old~1"] {
            let path = library_dir.join(folder);
            let refused = validate_destination(path.to_str().unwrap(), &roots, fat_listing);
            assert!(matches!(refused, Err(Error::DestinationAlias)), "{folder}");
        }
        // A link spelled as listed still leads to the unlisted spelling.
        std::os::unix::fs::symlink(library_dir.join("HIDDEN~1"), library_dir.join("Shelf")).unwrap();
        let shelf = library_dir.join("Shelf");
        assert!(matches!(
            validate_destination(shelf.to_str().unwrap(), &roots, fat_listing),
            Err(Error::DestinationAlias)
        ));
        let novels = library_dir.join("Novels");
        assert_eq!(validate_destination(novels.to_str().unwrap(), &roots, fat_listing).unwrap(), novels);
    }

    #[test]
    fn validates_book_names() {
        for bad in [
            "",
            " ",
            ".",
            "..",
            ".hidden.epub",
            ".hidden.md",
            "a/b.epub",
            "a\\b.md",
            "a\x01b.markdown",
            "book.docx",
            "archive.zip",
            ".fb2.zip",
            "x.sdr.fb2.zip",
            ".hidden.pdf",
            ".epub",
            ".md",
            ".markdown",
            "x.sdr.epub",
            "x.sdr.md",
            "x.sdr.pdf",
        ] {
            assert!(sanitize_book_name(bad).is_err(), "{bad:?}");
        }
        assert_eq!(sanitize_book_name("Dune: Messiah?.epub").unwrap(), "Dune_ Messiah_.epub");
        assert_eq!(sanitize_book_name("Граф Монте-Кристо.EPUB").unwrap(), "Граф Монте-Кристо.EPUB");
        assert_eq!(sanitize_book_name("Notes: Draft?.md").unwrap(), "Notes_ Draft_.md");
        assert_eq!(sanitize_book_name("Заметки.MARKDOWN").unwrap(), "Заметки.MARKDOWN");
        assert_eq!(sanitize_book_name("Paper: v2.PDF").unwrap(), "Paper_ v2.PDF");
        assert_eq!(sanitize_book_name("Saga: 1?.CBZ").unwrap(), "Saga_ 1_.CBZ");
        assert_eq!(sanitize_book_name("Tale: 2?.fb2.zip").unwrap(), "Tale_ 2_.fb2.zip");
        assert!(sanitize_book_name("Saga.cbr").is_err(), "RAR comics aren't supported");
    }
}
