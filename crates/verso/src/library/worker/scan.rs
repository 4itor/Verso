//! The scan of the library folders: `scan_roots` lists book files with
//! `enumerate` (and the device store's books with `enumerate_store`, shown
//! only once read and readable), reuses entries whose `stamp` is unchanged
//! and returns a `Scan`; `fingerprint` hashes a file for its identity. The
//! test-only `scan` and `fingerprint_for_test` call them directly.
use super::types::{push_error, working_time};
use super::*;
use crate::library::{epub, format};

pub struct Scan {
    pub index: LibraryIndex,
    pub errors: Vec<String>,
    /// Library folders that don't exist (renamed, moved or deleted). Their
    /// books stay listed like those of any unreadable folder.
    pub missing: Vec<PathBuf>,
    pub metadata_reads: usize,
}
/// The device store's book folder ([`crate::platform::storage::store_books`])
/// and whether the library lists its books (`Settings::show_store_books`).
/// The scan takes it from the worker rather than reading the folder itself,
/// so the scan and its tests don't depend on where they run.
#[derive(Clone, Copy, Debug)]
pub struct StoreBooks<'a> {
    pub dir: &'a Path,
    pub shown: bool,
}
impl StoreBooks<'_> {
    pub fn holds(&self, path: &Path) -> bool {
        format::is_store_book_in(path, self.dir)
    }
}

/// The store books `index` hides because they're DRM-protected, for
/// Settings → Library's note: none while store books aren't shown. Missing
/// ones aren't kept (see `scan_roots`), so these are the ones on the device.
pub(super) fn hidden_store_books(index: &LibraryIndex, store_books: Option<StoreBooks<'_>>) -> usize {
    let Some(store) = store_books.filter(|s| s.shown) else { return 0 };
    index.books.iter().filter(|b| b.drm_protected && store.holds(&b.path)).count()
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

/// The store's books: regular files directly in `dir` named like store books
/// (`format::is_store_book_in`). The folder belongs to the device's store,
/// so subfolders, dotfiles and symlinks are never followed or listed. A store
/// folder that isn't there is a store with no downloads yet, not an error.
fn enumerate_store(
    dir: &Path,
    cancelled: &impl Fn() -> bool,
    files: &mut Vec<PathBuf>,
    uncertain: &mut Vec<PathBuf>,
    errors: &mut Vec<String>,
) {
    let read = match std::fs::read_dir(dir) {
        Ok(read) => read,
        Err(e) if matches!(e.kind(), std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory) => {
            // With its parent (`.kobo`) gone too, the storage itself may be
            // away: keep what was known rather than drop the hidden entries.
            if dir.parent().is_some_and(|parent| !parent.exists()) {
                uncertain.push(dir.to_owned());
            }
            return;
        }
        Err(e) => {
            uncertain.push(dir.to_owned());
            errors.push(format!("Couldn't read {}: {e}", dir.display()));
            return;
        }
    };
    for item in read {
        if cancelled() {
            return;
        }
        let item = match item {
            Ok(item) => item,
            Err(e) => {
                uncertain.push(dir.to_owned());
                errors.push(format!("Couldn't enumerate {}: {e}", dir.display()));
                continue;
            }
        };
        let path = item.path();
        if !format::is_store_book_in(&path, dir) {
            continue;
        }
        match item.file_type() {
            Ok(kind) if kind.is_file() => files.push(path),
            Ok(_) => {}
            Err(e) => {
                errors.push(format!("Couldn't inspect {}: {e}", path.display()));
                uncertain.push(path);
            }
        }
    }
}

/// Lists and reads the books of `roots` and of `store_books` when shown.
/// Store books show only once read and readable: one that is DRM-protected
/// or fails to read stays in the index, hidden (`available` false), so later
/// scans don't read it again; one protected and gone is dropped, since it
/// has no reading state to keep.
#[allow(clippy::too_many_arguments)]
pub fn scan_roots(
    roots: &[PathBuf],
    storage_root: Option<&Path>,
    text_files: &TextFiles,
    store_books: Option<StoreBooks<'_>>,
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
    let shown_store = store_books.filter(|s| s.shown);
    if let Some(store) = shown_store {
        enumerate_store(store.dir, cancelled, &mut paths, &mut uncertain, &mut errors);
    }
    let is_store = |path: &Path| store_books.is_some_and(|s| s.holds(path));
    if shown_store.is_none() {
        // A library folder holding the store folder lists its books too.
        paths.retain(|path| !is_store(path));
    }
    // Store books are EPUBs by their place alone; read them as such rather
    // than ask `BookFormat` for the folder again.
    let read = |path: &Path| if is_store(path) { epub::read(path) } else { read_metadata(path) };
    // Readable store books show; the others stay hidden in the index.
    let shows = |book: &Book| !is_store(&book.path) || (!book.drm_protected && book.error.is_none());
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
        if !is_store(&path) && !BookFormat::listed(&path, text_files, || Some(file_stamp.size)) {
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
            b.available = shows(&b);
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
        let mut drm_protected = false;
        if let Some(cached) = cached.filter(|_| changed) {
            reads += 1;
            match read(&path) {
                Ok(parsed) => {
                    drm_protected = parsed.drm_protected;
                    metadata = parsed;
                }
                // Keeps what was shown, like the dirty loop below: a read that
                // failed in passing would otherwise leave a filename title
                // that later scans reuse. The error retries on a manual rescan.
                Err(e) => {
                    metadata = cached.metadata.clone();
                    drm_protected = cached.drm_protected;
                    error = Some(format!("{e:#}"));
                }
            }
            metadata_pending = false;
        } else {
            dirty.insert(path.clone());
        }
        let mut book = Book {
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
            drm_protected,
        };
        // New books stay available until identities are assigned below.
        book.available = metadata_pending || shows(&book);
        books.push(book);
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
        let in_uncertain = || uncertain.iter().any(|p| cached.path.starts_with(p));
        if !found.contains(&cached.path) || in_uncertain() {
            let store_book = is_store(&cached.path);
            // Hidden for protection or a failed read, it has no reading state.
            let hidden = cached.drm_protected || cached.error.is_some();
            if store_book && hidden && shown_store.is_some() && !in_uncertain() {
                continue;
            }
            let mut b = cached.clone();
            b.available = in_uncertain()
                && if store_book {
                    shown_store.is_some() && shows(&b)
                } else {
                    roots.iter().any(|root| cached.path.starts_with(root))
                };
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
    // New store books went through identity assignment like any book, but
    // show only once read: a protected or partly downloaded one must never
    // flash in, nor its UUID filename stand in for a title.
    for book in books.iter_mut().filter(|b| b.metadata_pending && is_store(&b.path)) {
        book.available = false;
    }
    let mut index = LibraryIndex { books, empty_folders, ..LibraryIndex::default() };
    // New books appear with filename titles before their metadata is read. An
    // unchanged, edit-only, or version-only scan has nothing to show early.
    if index.books.iter().any(|b| b.metadata_pending && b.available) {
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
        match read(&book.path) {
            Ok(metadata) => {
                book.drm_protected = metadata.drm_protected;
                book.metadata = metadata;
            }
            Err(e) => book.error = Some(format!("{e:#}")),
        }
        book.metadata_pending = false;
        if is_store(&book.path) {
            book.available = shows(book);
        }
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
    scan_roots(&[root.to_owned()], None, &TextFiles::default(), None, previous, retry, cancelled, checkpoint)
}
