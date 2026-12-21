//! The scan of the library folders: `scan_roots` lists book files with
//! `enumerate`, reuses entries whose `stamp` is unchanged and returns a `Scan`;
//! `fingerprint` hashes a file for its identity. The test-only `scan` and
//! `fingerprint_for_test` call them directly.
use super::types::{push_error, working_time};
use super::*;
use crate::library::format;

pub struct Scan {
    pub index: LibraryIndex,
    pub errors: Vec<String>,
    /// Library folders that don't exist (renamed, moved or deleted). Their
    /// books stay listed like those of any unreadable folder.
    pub missing: Vec<PathBuf>,
    pub metadata_reads: usize,
}
pub(crate) fn stamp(meta: &std::fs::Metadata) -> Result<Stamp> {
    let modified = meta.modified()?.duration_since(UNIX_EPOCH).unwrap_or_default();
    Ok(Stamp { size: meta.len(), modified_secs: modified.as_secs(), modified_nanos: modified.subsec_nanos() })
}
/// A fingerprint read stopped by shutdown or a queued edit, not by the file.
#[derive(Debug)]
pub(super) struct Cancelled;
impl std::fmt::Display for Cancelled {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("scan cancelled")
    }
}
impl std::error::Error for Cancelled {}

#[cfg(test)]
pub(crate) fn fingerprint_for_test(path: &Path) -> Result<String> {
    fingerprint(path, &|| false)
}

pub(super) fn fingerprint(path: &Path, cancelled: &impl Fn() -> bool) -> Result<String> {
    let mut file = std::fs::File::open(path)?;
    let mut hash = Sha256::new();
    let mut buffer = [0; 64 * 1024];
    loop {
        if cancelled() {
            return Err(Cancelled.into());
        }
        let n = file.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        hash.update(&buffer[..n]);
    }
    Ok(format!("{:x}", hash.finalize()))
}
pub(super) fn fingerprint_status(path: &Path, result: Result<String>, errors: &mut Vec<String>) -> (String, bool) {
    match result {
        Ok(fingerprint) => (fingerprint, true),
        Err(e) => {
            if !e.is::<Cancelled>() {
                push_error(errors, format!("Couldn't fingerprint {}: {e}", path.display()));
            }
            // A transient read failure must be retried on the next scan.
            (String::new(), false)
        }
    }
}
/// Book files below `root`. Text files are checked by name here; their size
/// is checked once `scan_roots` has read it, so listing stats nothing. When
/// the library folder is the storage root itself (`storage_root`), the
/// device's and the apps' own folders in it are skipped as setup's discovery
/// skips them, so Verso's reports and KOReader's files never become books.
/// Anywhere else they are the user's folders: `documents/KOReader` holds
/// books.
#[allow(clippy::too_many_arguments)]
fn enumerate(
    root: &Path,
    storage_root: bool,
    text_files: &TextFiles,
    cancelled: &impl Fn() -> bool,
    files: &mut Vec<PathBuf>,
    uncertain: &mut Vec<PathBuf>,
    empty_folders: &mut Vec<PathBuf>,
    errors: &mut Vec<String>,
) {
    if cancelled() {
        return;
    }
    let read = match std::fs::read_dir(root) {
        Ok(read) => read,
        Err(e) => {
            uncertain.push(root.to_owned());
            errors.push(format!("Couldn't read {}: {e}", root.display()));
            return;
        }
    };
    let mut empty = true;
    for item in read {
        if cancelled() {
            return;
        }
        let item = match item {
            Ok(item) => item,
            Err(e) => {
                empty = false;
                uncertain.push(root.to_owned());
                errors.push(format!("Couldn't enumerate {}: {e}", root.display()));
                continue;
            }
        };
        let name = item.file_name();
        if name.to_string_lossy().starts_with('.') {
            continue;
        }
        empty = false;
        match item.file_type() {
            Ok(kind) if kind.is_dir() && !name.to_string_lossy().ends_with(".sdr") => {
                if !(storage_root && discovery::is_app_folder(&name.to_string_lossy())) {
                    enumerate(&item.path(), false, text_files, cancelled, files, uncertain, empty_folders, errors)
                }
            }
            Ok(kind) if kind.is_file() && BookFormat::listed(&item.path(), text_files, || None) => {
                files.push(item.path())
            }
            // Symlinks too: the library never follows them (see `discovery`).
            Ok(_) => {}
            Err(e) => {
                uncertain.push(item.path());
                errors.push(format!("Couldn't inspect {}: {e}", item.path().display()));
            }
        }
    }
    if empty {
        empty_folders.push(root.to_owned());
    }
}

pub fn scan_roots(
    roots: &[PathBuf],
    storage_root: Option<&Path>,
    text_files: &TextFiles,
    previous: &LibraryIndex,
    retry: bool,
    cancelled: &impl Fn() -> bool,
    mut checkpoint: impl FnMut(&LibraryIndex),
) -> Option<Scan> {
    let started = Instant::now();
    // `cancelled` also waits while a book is open.
    let paused = std::cell::Cell::new(Duration::ZERO);
    let cancelled = &|| {
        let asked = Instant::now();
        let cancelled = cancelled();
        paused.set(paused.get() + asked.elapsed());
        cancelled
    };
    let mut paths = Vec::new();
    let mut uncertain = Vec::new();
    let mut empty_folders = Vec::new();
    let mut errors = Vec::new();
    let mut missing = Vec::new();
    for root in roots {
        let found = match std::fs::metadata(root) {
            Ok(meta) => meta.is_dir(),
            Err(e) => !matches!(e.kind(), std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory),
        };
        if !found {
            uncertain.push(root.to_owned());
            errors.push(format!("Can't find the library folder {}", root.display()));
            missing.push(root.to_owned());
            continue;
        }
        let at_storage_root = storage_root == Some(root.as_path());
        let before = (paths.len(), empty_folders.len());
        enumerate(
            root,
            at_storage_root,
            text_files,
            cancelled,
            &mut paths,
            &mut uncertain,
            &mut empty_folders,
            &mut errors,
        );
        // A library folder with no books beneath it still shows, even when it
        // holds other files (Kindle books, notes), so two library folders
        // never look like one. Below it, such folders stay hidden.
        if (paths.len(), empty_folders.len()) == before && !cancelled() {
            empty_folders.push(root.to_owned());
        }
    }
    paths.sort();
    paths.dedup();
    log::info!(
        "startup stage: filesystem enumeration paths={} elapsed_us={}",
        paths.len(),
        started.elapsed().saturating_sub(paused.get()).as_micros()
    );
    let old: HashMap<_, _> = previous.books.iter().map(|b| (&b.path, b)).collect();
    let mut found: HashSet<_> = paths.iter().cloned().collect();
    let mut books = Vec::new();
    let mut dirty = HashSet::new();
    let mut reads = 0;
    // A new file can take over a missing book's identity only with the same
    // content, so only one of a missing book's sizes is hashed before identity
    // assignment. Missing includes old tombstones: re-adding a deleted book
    // elsewhere keeps its reading state.
    let missing_sizes: HashSet<u64> = previous
        .books
        .iter()
        .filter(|b| !b.fingerprint.is_empty() && !found.contains(&b.path))
        .map(|b| b.stamp.size)
        .collect();
    for path in paths {
        if cancelled() {
            return None;
        }
        let file_stamp = match std::fs::metadata(&path).map_err(anyhow::Error::from).and_then(|m| stamp(&m)) {
            Ok(stamp) => stamp,
            Err(e) => {
                uncertain.push(path.clone());
                errors.push(format!("Couldn't inspect {}: {e}", path.display()));
                continue;
            }
        };
        // Too small to be a text book: like a missing file, it keeps its
        // entry as a tombstone, and its state, for when it shows again.
        if !BookFormat::listed(&path, text_files, || Some(file_stamp.size)) {
            found.remove(&path);
            continue;
        }
        let cached = old.get(&path);
        let changed = cached.is_none_or(|old| old.stamp != file_stamp);
        if let Some(cached) = cached
            && !changed
            && !(retry && cached.error.is_some())
            && !cached.metadata_pending
        {
            let mut b = (*cached).clone();
            b.available = true;
            // Read by an older `read_metadata`: read it again in the
            // background, keeping the record shown meanwhile.
            if b.metadata.version < Metadata::VERSION && b.error.is_none() {
                dirty.insert(path.clone());
            }
            books.push(b);
            continue;
        }
        let legacy_id = book_id_with_size(&path, file_stamp.size).unwrap_or_default();
        let (fingerprint, fingerprint_attempted) =
            if changed && (cached.is_some() || missing_sizes.contains(&file_stamp.size)) {
                fingerprint_status(&path, fingerprint(&path, cancelled), &mut errors)
            } else if changed {
                (String::new(), false)
            } else {
                cached.map_or_else(|| (String::new(), false), |b| (b.fingerprint.clone(), b.fingerprint_attempted))
            };
        let mut metadata = Metadata {
            title: format::split_name(&path.file_name().unwrap_or_default().to_string_lossy()).0.to_owned(),
            ..Metadata::default()
        };
        let mut metadata_pending = true;
        let mut error = None;
        if let Some(cached) = cached.filter(|_| changed) {
            reads += 1;
            match read_metadata(&path) {
                Ok(parsed) => metadata = parsed,
                // Keeps what was shown, like the dirty loop below: a read that
                // failed in passing would otherwise leave a filename title
                // that later scans reuse. The error retries on a manual rescan.
                Err(e) => {
                    metadata = cached.metadata.clone();
                    error = Some(format!("{e:#}"));
                }
            }
            metadata_pending = false;
        } else {
            dirty.insert(path.clone());
        }
        books.push(Book {
            metadata,
            path,
            id: String::new(),
            annotation_id: String::new(),
            legacy_id,
            fingerprint,
            fingerprint_attempted,
            stamp: file_stamp,
            error,
            cover: Cover::Pending,
            available: true,
            metadata_pending,
            drm_protected: false,
        });
    }
    if cancelled() {
        return None;
    }
    // Retain tombstones, and leave inaccessible subtrees visible. Path lookups
    // must stay linear overall for large cached collections, including on exit.
    let mut present: HashSet<_> = books.iter().map(|b| b.path.clone()).collect();
    for cached in &previous.books {
        if cancelled() {
            return None;
        }
        if !found.contains(&cached.path) || uncertain.iter().any(|p| cached.path.starts_with(p)) {
            let mut b = cached.clone();
            b.available = roots.iter().any(|root| cached.path.starts_with(root))
                && uncertain.iter().any(|p| cached.path.starts_with(p));
            if present.insert(b.path.clone()) {
                books.push(b);
            }
        }
    }
    assign_ids(&mut books, &previous.books);
    // A moved entry supersedes its unavailable old path. Identity assignment
    // keeps every current ID unique, so compare the tombstone's previous ID:
    // its freshly assigned ID no longer identifies the transferred state.
    let available_ids: HashSet<_> = books.iter().filter(|b| b.available).map(|b| b.id.clone()).collect();
    books.retain(|b| b.available || old.get(&b.path).is_none_or(|cached| !available_ids.contains(&cached.id)));
    empty_folders.extend(
        previous
            .empty_folders
            .iter()
            .filter(|p| roots.iter().any(|r| p.starts_with(r)) && uncertain.iter().any(|r| p.starts_with(r)))
            .cloned(),
    );
    empty_folders.sort();
    empty_folders.dedup();
    let mut index = LibraryIndex { books, empty_folders, ..LibraryIndex::default() };
    // New books appear with filename titles before their metadata is read. An
    // unchanged, edit-only, or version-only scan has nothing to show early.
    if index.books.iter().any(|b| b.metadata_pending) {
        checkpoint(&index);
    }
    for i in 0..index.books.len() {
        if cancelled() {
            return None;
        }
        let book = &mut index.books[i];
        if !dirty.contains(&book.path) {
            continue;
        }
        reads += 1;
        match read_metadata(&book.path) {
            Ok(metadata) => book.metadata = metadata,
            Err(e) => book.error = Some(format!("{e:#}")),
        }
        book.metadata_pending = false;
        if reads % 64 == 0 {
            checkpoint(&index);
        }
    }
    log::info!(
        "library scan: {} available, {reads} metadata reads, {}",
        index.books.iter().filter(|b| b.available).count(),
        working_time(started, paused.get())
    );
    Some(Scan { index, errors, missing, metadata_reads: reads })
}

#[cfg(test)]
pub fn scan(
    root: &Path,
    previous: &LibraryIndex,
    retry: bool,
    cancelled: &impl Fn() -> bool,
    checkpoint: impl FnMut(&LibraryIndex),
) -> Option<Scan> {
    scan_roots(&[root.to_owned()], None, &TextFiles::default(), previous, retry, cancelled, checkpoint)
}
