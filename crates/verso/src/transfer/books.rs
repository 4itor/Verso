//! The Books tab API: list, search, upload,
//! download, delete and New folder. Uploads accept `.epub`, `.pdf`, `.cbz`, `.cbt`,
//! `.fb2`, `.fbz`, `.fb2.zip`, `.txt`, `.md` and `.markdown`, and check early: the
//! zip header (EPUB, CBZ, zipped FB2), `%PDF-` (PDF), `ustar` at offset 257
//! (CBT), `<?xml` or `<FictionBook` (FB2), NUL bytes (TXT), NUL/UTF-8/size
//! (Markdown), and that a TXT would show under the Text files rule. They
//! stream into a `.part` file while hashing SHA-256 in 64 KB chunks, validate
//! with the library's metadata readers, resolve name clashes as
//! `Name (2).<ext>` (keeping `.fb2.zip` whole), and insert into the library
//! worker via `PathChange::Add` without a scan pass. Store books are read-only:
//! the folder is never a destination, they carry `read_only`, deleting one is
//! refused, and downloading one names it `.epub`.

use std::collections::{HashMap, HashSet};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{Value, json};

use super::Activity;
use super::http::{BUFFER, Body, Request, Response, ScratchPath, Stop};
use super::upload::{
    ActivitySink, UploadGuard, err, intake_error, read_error, read_json, receive, restart_first, write_error,
};
use crate::annotations::{self, Collection, Manifest, export};
use crate::i18n::L10n;
use crate::library::collections::{self, Collections};
use crate::library::format::{self, BookFormat};
use crate::library::intake::{self, Reservation};
use crate::library::{self, Book, LibraryIndex, PathChange, files, search};
#[cfg(test)]
use crate::library::{Cover, epub};
use crate::store::{BookState, Store};

/// Everything the Books API handlers need.
pub struct Books {
    store: Store,
    library: library::worker::Worker,
    activity: Arc<dyn ActivitySink>,
}

impl Books {
    pub fn new(store: Store, library: library::worker::Worker, activity: Arc<dyn ActivitySink>) -> Self {
        Self { store, library, activity }
    }

    /// `GET /api/books[?q=…]`
    pub fn list(&self, request: &Request) -> Response {
        let roots = self.store.library_folders();
        let index = self.library.current();
        let query = request.param("q").map(|q| search::fold(q.trim())).unwrap_or_default();
        let l10n = self.store.l10n();

        let (default_folder, folders) = destination_folders(&index, &roots);
        // One listing each of the saved states and annotations, then only
        // the books shown are read.
        let saved = self.store.book_state_ids();
        let annotated = annotations::manifest_ids(&self.store).unwrap_or_default();

        let books = title_order(&index.books);

        let mut out = Vec::with_capacity(books.len());
        for book in books {
            let folder = book.path.parent().unwrap_or_else(|| Path::new(""));
            let (group, loose) = group_label(folder, &roots, l10n);
            let filename = book.path.file_name().unwrap_or_default().to_string_lossy();
            if !query.is_empty() && !matches_query(book, &filename, &group, &query) {
                continue;
            }
            let state = saved.as_ref().is_none_or(|ids| ids.contains(&book.id)).then(|| self.store.book(&book.id));
            let ann_id = annotation_id_of(book);
            let highlight_count = if annotated.contains(ann_id) { highlight_count(&self.store, ann_id) } else { 0 };
            out.push(book_json(book, folder, (&group, loose), &filename, state.as_ref(), highlight_count));
        }

        let folder_list: Vec<Value> = folders
            .into_iter()
            .map(|(path, label)| json!({ "path": path.to_string_lossy(), "label": label }))
            .collect();

        Response::json(
            200,
            &json!({
                "default_folder": default_folder.map(|p| p.to_string_lossy().into_owned()),
                "folders": folder_list,
                "books": out,
            }),
        )
    }

    /// Books tab changes save the library index and reading state at once,
    /// so after a developer edited Verso's live data they wait for Restart
    /// to apply: they would overwrite the edits. `409`, with `restart`.
    fn locked(&self) -> Option<Response> {
        self.store.live_data_edited().then(|| {
            Response::json(
                409,
                &json!({
                    "error": restart_first(&self.store),
                    "restart": true,
                }),
            )
        })
    }

    /// Checks a book upload before any of its body is read: lock state,
    /// destination folder, filename and free space for `size` bytes. Shared
    /// with `GET /api/books/check`, which the page asks first so a refusal
    /// before a large body is read doesn't surface as a reset connection.
    fn plan_upload(
        &self,
        folder_param: Option<String>,
        name_param: Option<String>,
        size: u64,
    ) -> Result<(Vec<PathBuf>, PathBuf, String, BookFormat, Reservation), Response> {
        if let Some(locked) = self.locked() {
            return Err(locked);
        }
        let Some(folder_param) = folder_param else {
            return Err(err(400, "Choose a destination folder."));
        };
        let Some(name_param) = name_param else {
            return Err(err(400, "Missing file name."));
        };
        let roots = self.store.library_folders();
        let dest_dir = match intake::validate_destination(&folder_param, &roots, intake::list_names) {
            Ok(dir) => dir,
            Err(e) => return Err(intake_error(e)),
        };
        let name = match intake::sanitize_book_name(&name_param) {
            Ok(name) => name,
            Err(e) => return Err(intake_error(e)),
        };
        let format = BookFormat::from_path(Path::new(&name)).expect("validated by sanitize_book_name");
        intake::size_limit(format, &name, size).map_err(|msg| err(413, msg))?;
        if format == BookFormat::Text {
            intake::text_shown(&self.store.settings().text_files(), &name, size).map_err(|msg| err(400, &msg))?;
        }
        let reserved = self.store.space().reserve(&dest_dir, size).map_err(intake_error)?;
        Ok((roots, dest_dir, name, format, reserved))
    }

    /// `GET /api/books/check?folder=…&name=…&size=…`: `200` if a `PUT` with
    /// these would be taken, or the refusal it would get.
    pub fn check_upload(&self, request: &Request) -> Response {
        let Some(size) = request.param("size").and_then(|s| s.parse::<u64>().ok()) else {
            return err(400, "Missing size.");
        };
        match self.plan_upload(request.param("folder"), request.param("name"), size) {
            Ok(_) => Response::json(200, &json!({ "ok": true })),
            Err(response) => response,
        }
    }

    /// `PUT /api/books?folder=…&name=…`
    pub fn upload(&self, request: &Request, body: &mut Body<'_>) -> Response {
        let (roots, dest_dir, name, format, mut reserved) =
            match self.plan_upload(request.param("folder"), request.param("name"), request.content_length) {
                Ok(plan) => plan,
                Err(response) => return response,
            };

        // Check format-specific headers before touching storage or showing a Receiving row.
        let mut buf = vec![0u8; BUFFER];
        let first_len = match read_first_chunk(body, &mut buf, format, &name) {
            Ok(n) => n,
            Err(e) => return read_error(e),
        };
        if let Err(e) = intake::sniff(format, &name, &buf[..first_len]) {
            return intake_error(e);
        }

        let display_stem = crate::library::format::split_name(&name).0.to_owned();
        let guard = UploadGuard::start(&*self.activity, display_stem);
        let (target, metadata, fingerprint) =
            match receive_book(body, &mut buf, first_len, &mut reserved, &dest_dir, &name, format) {
                Ok(received) => received,
                Err(response) => return response,
            };
        // Live data can be edited (another browser's Files tab) while the
        // body streams in; adding the book would save over that edit. The
        // file stays, and the scan after Restart finds it.
        if let Some(locked) = self.locked() {
            return locked;
        }
        let book = match intake::library_book(&target, metadata, fingerprint) {
            Ok(book) => book,
            Err(e) => return intake_error(e),
        };
        let book = match intake::add_book(&self.store, book) {
            Ok(book) => book,
            Err(e) => return intake_error(e),
        };

        let activity_folder = activity_folder_label(&dest_dir, &roots);
        guard.finish(Activity::Received { name: book.metadata.title.clone(), folder: activity_folder });

        let (group, loose) = group_label(&dest_dir, &roots, self.store.l10n());
        let filename = book.path.file_name().unwrap_or_default().to_string_lossy();
        log::info!("web app: received {} (id {})", book.path.display(), book.id);
        Response::json(201, &book_json(&book, &dest_dir, (&group, loose), &filename, None, 0))
    }

    /// `POST /api/books/mkdir`
    pub fn mkdir(&self, body: &mut Body<'_>) -> Response {
        if let Some(locked) = self.locked() {
            return locked;
        }
        #[derive(serde::Deserialize)]
        struct Input {
            parent: String,
            name: String,
        }
        let input: Input = match read_json(body, 4096, "Expected {\"parent\": \"…\", \"name\": \"…\"}.") {
            Ok(input) => input,
            Err(response) => return response,
        };
        let roots = self.store.library_folders();
        let parent = match intake::validate_destination(&input.parent, &roots, intake::list_names) {
            Ok(dir) => dir,
            Err(e) => return intake_error(e),
        };
        let created = match files::create_folder(&parent, &input.name) {
            Ok(path) => collections::normalize(&path),
            Err(e) => {
                let msg = format!("{e:#}");
                let status = if msg.contains("already taken") { 409 } else { 400 };
                return err(status, &msg);
            }
        };
        self.library.apply_sync(vec![PathChange::AddEmpty(created.clone())]);
        Response::json(
            201,
            &json!({
                "path": created.to_string_lossy(),
                "label": folder_label(&created, &roots),
            }),
        )
    }

    /// `GET /api/books/<id>`
    pub fn download(&self, id: &str) -> Response {
        let index = self.library.current();
        let Some(book) = index.books.iter().find(|b| b.available && b.id == id) else {
            return err(404, "Book not found.");
        };
        let (file, len) = match super::files::open_regular(&book.path, true) {
            Ok(Some(opened)) => opened,
            Ok(None) => return err(400, "Only regular files can be downloaded."),
            Err(e) if e.kind() == io::ErrorKind::NotFound => return err(404, "Book file no longer exists."),
            Err(e) => {
                log::warn!("web app: opening {} for download: {e}", book.path.display());
                return err(500, "Couldn't open the book.");
            }
        };
        let name = match book.path.file_name().map(|n| n.to_string_lossy().into_owned()) {
            // A store book's file has no extension: name the download as the
            // EPUB it is.
            Some(name) if format::is_store_book(&book.path) => format!("{name}.epub"),
            Some(name) => name,
            None => {
                let ext = BookFormat::from_path(&book.path).map_or("epub", BookFormat::extension);
                format!("{id}.{ext}")
            }
        };
        Response::file(file, len, &name)
    }

    /// `DELETE /api/books/<id>`
    pub fn delete(&self, id: &str) -> Response {
        if let Some(locked) = self.locked() {
            return locked;
        }
        let index = self.library.current();
        let Some(book) = index.books.iter().find(|b| b.available && b.id == id).cloned() else {
            return err(404, "Book not found.");
        };
        if files::in_store_books(&book.path) {
            return err(403, "Store books are read-only.");
        }
        let deletion = match files::delete_book(&book.id, &book.path, &self.store) {
            Ok(deletion) => deletion,
            Err(e) => {
                log::warn!("web app: deleting {}: {e:#}", book.path.display());
                return err(500, &format!("Couldn't delete the book: {e:#}"));
            }
        };
        self.library.apply_sync(deletion.changes);
        self.activity.push(Activity::Deleted { name: book.metadata.title.clone() });
        let warning = deletion
            .sidecar_error
            .map(|e| format!("Deleted “{}”, but couldn't remove its KOReader data: {e:#}", book.metadata.title));
        Response::json(200, &json!({ "ok": true, "warning": warning }))
    }

    /// A library book's title, author, annotation identity and records in
    /// saved order, or the error response: 404 for an unknown book or one
    /// without highlights. Only the library index is looked in, which keeps
    /// the user guide's highlights (`crate::guide`) out of the web app.
    fn book_highlights(&self, id: &str) -> Result<(String, String, String, Collection), Response> {
        let index = self.library.current();
        let Some(book) = index.books.iter().find(|b| b.available && b.id == id) else {
            return Err(err(404, "Book not found."));
        };
        let ann_id = annotation_id_of(book);
        let collection = Collection::load(&self.store, ann_id).map_err(|e| {
            log::warn!("web app: reading highlights for {}: {e:#}", book.id);
            err(500, "Couldn't read this book's highlights.")
        })?;
        if collection.records.is_empty() {
            return Err(err(404, "This book has no highlights."));
        }
        Ok((book.metadata.title.clone(), book.metadata.authors.clone(), ann_id.to_owned(), collection))
    }

    /// `GET /api/highlights/<id>/preview`: the records the Markdown download
    /// holds, as JSON for the web app's preview, in saved order. Dates are
    /// local time like the download's; there are no pages (no layout here).
    pub fn highlights_preview(&self, id: &str) -> Response {
        let (title, author, _, collection) = match self.book_highlights(id) {
            Ok(found) => found,
            Err(response) => return response,
        };
        Response::json(200, &json!({ "title": title, "author": author, "records": preview_records(&collection) }))
    }

    /// `GET /api/highlights`: every available library book's highlights, in
    /// title order, built in a scratch file so a large library keeps RSS flat.
    /// `id` is the library id (links go to `#/highlights/<id>`), even where
    /// the annotation id differs.
    pub fn highlights_all(&self, stop: &Stop) -> Response {
        let dir = self.store.root();
        if let Err(response) = self.store.space().check(&dir, 0).map_err(intake_error) {
            return response;
        }
        // Declared before the writer, which owns the file: on an early
        // return the file closes first, then this removes it.
        let (file, scratch) = match scratch_file(&dir) {
            Ok(made) => made,
            Err(e) => return write_error("Couldn't build the highlights list", e),
        };
        let mut writer = io::BufWriter::new(file);
        if let Err(e) = writer.write_all(b"{\"books\":[") {
            return write_error("Couldn't build the highlights list", e);
        }
        let mut count = 0usize;
        let walk = self.for_each_highlighted_book(stop, |book, _, collection| {
            if count > 0 {
                writer.write_all(b",").map_err(|e| write_error("Couldn't build the highlights list", e))?;
            }
            let filename = book.path.file_name().unwrap_or_default().to_string_lossy();
            let entry = json!({
                "id": book.id,
                "title": book.metadata.title,
                "author": book.metadata.authors,
                "filename": filename,
                "records": preview_records(&collection),
            });
            serde_json::to_writer(&mut writer, &entry)
                .map_err(|e| write_error("Couldn't build the highlights list", e.into()))?;
            count += 1;
            Ok(())
        });
        if let Err(response) = walk {
            return response;
        }
        if let Err(e) = writer.write_all(b"]}") {
            return write_error("Couldn't build the highlights list", e);
        }
        let finished = writer.into_inner().map_err(io::IntoInnerError::into_error).and_then(|mut file| {
            let len = file.seek(SeekFrom::End(0))?;
            file.rewind()?;
            Ok((file, len))
        });
        match finished {
            Ok((file, len)) => Response::scratch_json(file, len, scratch),
            Err(e) => write_error("Couldn't build the highlights list", e),
        }
    }

    /// Visits every available library book that has highlights, in title order,
    /// checking `stop` per book. Only books with a manifest in
    /// `data/annotations/` are loaded; unreadable collections are skipped.
    fn for_each_highlighted_book(
        &self,
        stop: &Stop,
        mut visit: impl FnMut(&Book, &str, Collection) -> Result<(), Response>,
    ) -> Result<(), Response> {
        if stop.check().is_err() {
            return Err(err(503, "Wi-Fi transfer is stopping."));
        }
        let index = self.library.current();
        let books = title_order(&index.books);
        let annotated = annotations::manifest_ids(&self.store).unwrap_or_default();
        for book in books {
            if stop.check().is_err() {
                return Err(err(503, "Wi-Fi transfer is stopping."));
            }
            let ann_id = annotation_id_of(book);
            if !annotated.contains(ann_id) {
                continue;
            }
            let collection = match Collection::load(&self.store, ann_id) {
                Ok(c) => c,
                Err(e) => {
                    log::warn!("web app: skipping unreadable highlights for {}: {e:#}", book.id);
                    continue;
                }
            };
            if collection.records.is_empty() {
                continue;
            }
            visit(book, ann_id, collection)?;
        }
        Ok(())
    }

    /// `GET /api/highlights/<id>`: one book's highlights, bookmarks and notes as UTF-8
    /// Markdown, in saved order (looked up by `annotation_id`).
    pub fn highlights(&self, id: &str) -> Response {
        let (title, author, ann_id, collection) = match self.book_highlights(id) {
            Ok(found) => found,
            Err(response) => return response,
        };
        let ann_id = ann_id.as_str();
        let exp = export::Export {
            title,
            author,
            records: collection.records,
            // No layout here: entries are listed without a page.
            pages: vec![],
            book_pages: vec![],
            total: 0,
        };
        let md = export::markdown(&exp, &annotations::exported_now());
        let name = export::file_name(&exp.title, ann_id);
        Response::download(md.into_bytes(), &name)
    }

    /// `GET /api/highlights.zip`: a zip of every library book's highlights as
    /// Markdown, in saved order. Highlights of deleted books are omitted.
    /// Checks `stop` per book, so Done doesn't wait for a large library.
    pub fn highlights_zip(&self, stop: &Stop) -> Response {
        let exported = annotations::exported_now();
        // Built in a file rather than memory: a large library's highlights
        // can take megabytes. Markdown compresses well, so the reserve covers
        // the archive; running out mid-way answers 507.
        let dir = self.store.root();
        if let Err(response) = self.store.space().check(&dir, 0).map_err(intake_error) {
            return response;
        }
        // Declared before the writer, which owns the file: on an early
        // return the file closes first, then this removes it.
        let (file, scratch) = match scratch_file(&dir) {
            Ok(made) => made,
            Err(e) => return write_error("Couldn't build the highlights archive", e),
        };
        let mut writer = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        let mut used_names = HashSet::new();
        let mut count = 0usize;

        let walk = self.for_each_highlighted_book(stop, |book, ann_id, collection| {
            let exp = export::Export {
                title: book.metadata.title.clone(),
                author: book.metadata.authors.clone(),
                records: collection.records,
                // No layout here: entries are listed without a page.
                pages: vec![],
                book_pages: vec![],
                total: 0,
            };
            let md = export::markdown(&exp, &exported);
            let mut entry_name = export::file_name(&exp.title, ann_id);
            if !used_names.insert(entry_name.clone()) {
                let stem = entry_name.strip_suffix(".md").unwrap_or(&entry_name).to_owned();
                let mut n = 2u32;
                loop {
                    let candidate = format!("{stem} ({n}).md");
                    if used_names.insert(candidate.clone()) {
                        entry_name = candidate;
                        break;
                    }
                    n += 1;
                }
            }
            if let Err(e) = writer
                .start_file(&entry_name, options)
                .and_then(|()| writer.write_all(md.as_bytes()).map_err(Into::into))
            {
                log::warn!("web app: adding the highlights of {} to the zip: {e}", book.id);
                return Err(err(500, "Couldn't build the highlights archive."));
            }
            count += 1;
            Ok(())
        });
        if let Err(response) = walk {
            return response;
        }
        if count == 0 {
            return err(404, "No highlights to download.");
        }
        let finished = writer.finish().map_err(io::Error::other).and_then(|mut file| {
            let len = file.seek(SeekFrom::End(0))?;
            file.rewind()?;
            Ok((file, len))
        });
        match finished {
            Ok((file, len)) => Response::scratch_file(file, len, Some(scratch), "verso-highlights.zip"),
            Err(e) => write_error("Couldn't build the highlights archive", e),
        }
    }
}

const SCRATCH_PREFIX: &str = ".verso-scratch-";
const SCRATCH_SUFFIX: &str = ".tmp";

/// A file for scratch work in `dir` and the guard that removes it. Kept
/// until the file is closed: Kindle FUSE storage doesn't tolerate unlinking
/// an open file. One left by a crash goes in `sweep_scratch`.
pub(super) fn scratch_file(dir: &Path) -> io::Result<(std::fs::File, ScratchPath)> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let path = dir.join(format!("{SCRATCH_PREFIX}{}-{n}{SCRATCH_SUFFIX}", std::process::id()));
    let file = std::fs::File::options().read(true).write(true).create_new(true).open(&path)?;
    Ok((file, ScratchPath(path)))
}

/// Removes scratch files a crash left in `dir` (Verso's data folder). Run
/// as the server starts, before any download can make one.
pub(super) fn sweep_scratch(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with(SCRATCH_PREFIX)
            && name.ends_with(SCRATCH_SUFFIX)
            && let Err(e) = std::fs::remove_file(entry.path())
        {
            log::warn!("web app: removing {}: {e}", entry.path().display());
        }
    }
}

/// Available books in Title order: the web listing doesn't follow the library's sort.
fn title_order(books: &[Book]) -> Vec<&Book> {
    let mut shown: Vec<usize> = (0..books.len()).filter(|&i| books[i].available).collect();
    library::sort::order(books, &mut shown, library::sort::Sort::Title, &Default::default());
    shown.into_iter().map(|i| &books[i]).collect()
}

fn annotation_id_of(book: &Book) -> &str {
    if book.annotation_id.is_empty() { &book.id } else { &book.annotation_id }
}

/// Maps a book's annotation records to the JSON shape shared by
/// `/api/highlights/<id>/preview` and `/api/highlights`.
fn preview_records(collection: &Collection) -> Vec<Value> {
    collection
        .records
        .iter()
        .map(|a| {
            json!({
                "kind": a.kind,
                "style": a.style,
                "color": a.color,
                "quotation": a.quotation,
                "chapter": a.chapter,
                "note": a.note.as_deref().map(str::trim).filter(|n| !n.is_empty()),
                "created": annotations::created_local(&a.created),
            })
        })
        .collect()
}

/// Saves a book's body (`buf` holds its first `first_len` bytes) under a
/// free name in `dir`, once it reads as a book the way the library scanner
/// reads it. Its path, metadata and SHA-256 fingerprint.
fn receive_book(
    body: &mut Body<'_>,
    buf: &mut [u8],
    first_len: usize,
    reserved: &mut Reservation,
    dir: &Path,
    name: &str,
    format: BookFormat,
) -> Result<(PathBuf, library::Metadata, String), Response> {
    // A hidden `.verso-upload*.part` name, so a part file left by a crash
    // or power loss is recognized and swept like the Files tab's.
    intake::sweep_stale_parts(dir);
    let mut part =
        intake::create_part(dir, intake::UPLOAD_PART).map_err(|e| write_error("Couldn't start saving the book", e))?;
    let mut hasher = intake::Hasher::new();
    hasher.update(&buf[..first_len]);
    part.write_all(&buf[..first_len]).map_err(|e| write_error("Couldn't write the book", e))?;
    reserved.wrote(first_len as u64);
    receive(body, &mut part, buf, "the book", reserved, |chunk| hasher.update(chunk))?;
    part.sync().map_err(|e| write_error("Couldn't finish writing the book", e))?;

    let metadata = intake::read_book_metadata(part.path(), format).map_err(intake_error)?;
    // Pick a free name (Name (2).<ext> on clash) and rename without overwriting.
    let target =
        intake::finish_book_part(&mut part, dir, name).map_err(|e| write_error("Couldn't save the book", e))?;
    Ok((target, metadata, hasher.finish()))
}

/// Reads the first chunk from `body`. For EPUBs, PDFs, comics and FB2s, loops until their
/// header's bytes arrive or EOF so a split TCP write can't fail the header check.
fn read_first_chunk(body: &mut Body<'_>, buf: &mut [u8], format: BookFormat, name: &str) -> io::Result<usize> {
    let min_bytes = intake::header_bytes(format, name);
    let mut filled = 0;
    while filled < min_bytes {
        let n = body.read(&mut buf[filled..])?;
        if n == 0 {
            break;
        }
        filled += n;
    }
    Ok(filled)
}

fn root_labels(roots: &[PathBuf]) -> HashMap<PathBuf, String> {
    let mut counts: HashMap<String, usize> = HashMap::new();
    for root in roots {
        *counts.entry(collections::name(root)).or_insert(0) += 1;
    }
    roots
        .iter()
        .map(|root| {
            let base = collections::name(root);
            let label = if counts.get(&base).copied().unwrap_or(0) > 1 {
                root.parent()
                    .map(collections::name)
                    .filter(|p| !p.is_empty() && p != "/")
                    .map_or_else(|| base.clone(), |p| format!("{p} / {base}"))
            } else {
                base
            };
            (root.clone(), label)
        })
        .collect()
}

fn rel_joined(rel: &Path) -> String {
    rel.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join(" / ")
}

fn folder_label(folder: &Path, roots: &[PathBuf]) -> String {
    let roots = collections::distinct_roots(roots);
    let labels = root_labels(&roots);
    for root in &roots {
        if let Ok(rel) = folder.strip_prefix(root) {
            let root_label = labels.get(root).cloned().unwrap_or_else(|| collections::name(root));
            if rel.as_os_str().is_empty() {
                return root_label;
            }
            let tail = rel_joined(rel);
            return if roots.len() == 1 { tail } else { format!("{root_label} / {tail}") };
        }
    }
    collections::name(folder)
}

/// The heading a folder's books are listed under, and whether they are
/// loose at the top of a library folder (the page lists those last).
fn group_label(folder: &Path, roots: &[PathBuf], l10n: L10n) -> (String, bool) {
    // Store books belong to the device's store: the page names their section
    // after them rather than by the hidden path they live at.
    if files::is_store_books_folder(folder) {
        return (l10n.t("web-books-group-store-books").into_owned(), false);
    }
    let roots = collections::distinct_roots(roots);
    let labels = root_labels(&roots);
    for root in &roots {
        if let Ok(rel) = folder.strip_prefix(root) {
            if rel.as_os_str().is_empty() {
                let label = if roots.len() == 1 {
                    l10n.t("web-books-group-loose").into_owned()
                } else {
                    let root = labels.get(root).cloned().unwrap_or_else(|| collections::name(root));
                    l10n.fmt("web-books-group-root-loose", &[("root", root.into())])
                };
                return (label, true);
            }
            let tail = rel_joined(rel);
            let label = if roots.len() == 1 {
                tail
            } else {
                format!("{} / {tail}", labels.get(root).cloned().unwrap_or_else(|| collections::name(root)))
            };
            return (label, false);
        }
    }
    (collections::name(folder), false)
}

fn activity_folder_label(folder: &Path, roots: &[PathBuf]) -> String {
    let roots = collections::distinct_roots(roots);
    if roots.iter().any(|r| r == folder) {
        let labels = root_labels(&roots);
        return labels.get(folder).cloned().unwrap_or_else(|| collections::name(folder));
    }
    collections::name(folder)
}

fn destination_folders(index: &LibraryIndex, roots: &[PathBuf]) -> (Option<PathBuf>, Vec<(PathBuf, String)>) {
    let roots = collections::distinct_roots(roots);
    let tree = Collections::from_index(index, &roots);
    let mut existing: Vec<PathBuf> = Vec::new();
    let mut seen: HashSet<PathBuf> = HashSet::new();
    for root in &roots {
        if root.is_dir() && !files::is_store_books_folder(root) && seen.insert(root.clone()) {
            existing.push(root.clone());
        }
    }
    let default_folder = intake::default_folder(index, &roots).filter(|p| !files::is_store_books_folder(p));
    let mut subs: Vec<PathBuf> = tree
        .folders
        .keys()
        .filter(|p| !seen.contains(*p) && p.is_dir() && !files::is_store_books_folder(p))
        .cloned()
        .collect();
    subs.sort_by_cached_key(|p| {
        let root_pos = roots.iter().position(|r| p.starts_with(r)).unwrap_or(usize::MAX);
        (root_pos, folder_label(p, &roots).to_lowercase(), p.clone())
    });
    let mut folders = Vec::new();
    for root in &existing {
        folders.push((root.clone(), folder_label(root, &roots)));
        for sub in subs.iter().filter(|p| p.starts_with(root)) {
            folders.push((sub.clone(), folder_label(sub, &roots)));
        }
    }
    (default_folder, folders)
}

/// How many highlights and notes a book's manifest lists (0 if it can't be read).
fn highlight_count(store: &Store, annotation_id: &str) -> usize {
    let path = store.annotation_dir().join(format!("book-{annotation_id}.json"));
    let Ok(bytes) = std::fs::read(path) else { return 0 };
    match serde_json::from_slice::<Manifest>(&bytes) {
        Ok(manifest) if manifest.version == 1 => manifest.records.len(),
        _ => 0,
    }
}

fn matches_query(book: &Book, filename: &str, group: &str, folded_query: &str) -> bool {
    let m = &book.metadata;
    [m.title.as_str(), m.authors.as_str(), m.series.as_str(), filename, group]
        .iter()
        .any(|field| search::fold(field).contains(folded_query))
}

fn book_json(
    book: &Book,
    folder: &Path,
    (group, loose): (&str, bool),
    filename: &str,
    state: Option<&BookState>,
    highlight_count: usize,
) -> Value {
    let finished = state.is_some_and(|s| s.finished);
    let progress = state.and_then(|s| {
        (s.finished || s.progress > 0 || s.last_opened > 0 || !s.position.0.is_empty())
            .then_some(s.progress.min(10000) / 100)
    });
    json!({
        "id": book.id,
        "title": book.metadata.title,
        "author": book.metadata.authors,
        "series": book.metadata.series,
        "filename": filename,
        "folder": folder.to_string_lossy(),
        "group": group,
        "loose": loose,
        "read_only": format::is_store_book(&book.path),
        "size": book.stamp.size,
        "progress": progress,
        "finished": finished,
        "rereading": finished && state.is_some_and(|s| s.rereading),
        "did_not_finish": !finished && state.is_some_and(|s| s.did_not_finish),
        "finished_at": state.filter(|s| s.finished && s.status_at > 0).map(|s| s.status_at),
        "has_highlights": highlight_count > 0,
        "highlight_count": highlight_count,
    })
}

#[cfg(test)]
mod tests;
