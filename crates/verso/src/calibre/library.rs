//! The library as calibre's device: books arrive through `library::intake`
//! into one folder (`Config::folder`, `Calibre` in the first library folder
//! by default), each under its file name alone, and become library books
//! without a scan. Calibre's `lpath` (`Author/Title - Author.epub`) is cut
//! to its file name; when calibre accepts a new `lpath`, it's the name the
//! file got, otherwise calibre's own is kept in [`Records`].
//!
//! A book calibre sends again under the same `lpath` and `uuid` (it updated
//! its metadata) replaces the file in place, if it's still the one calibre
//! sent, so the library keeps its reading state. Deletes go through
//! `library::files::delete_book`, like the book menu's.
//!
//! Books calibre put in the folder earlier over USB or MTP are adopted from
//! its `metadata.calibre` when a session starts ([`adopt_usb`]), so calibre
//! doesn't send them again as duplicates.

use super::records::{Record, Records};
use super::session::{Device, Event, Incoming, Space};
use crate::library::format::BookFormat;
use crate::library::intake::{self, Hasher, PartFile, Reservation};
use crate::library::{PathChange, collections, files};
use crate::store::Store;
use serde_json::{Value, json};
use std::fs::File;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

pub struct LibraryDevice {
    store: Store,
    folder: PathBuf,
    path: PathBuf,
    records: Records,
    /// Records changed since they were last saved.
    dirty: bool,
    events: Box<dyn FnMut(Event) + Send>,
}

impl LibraryDevice {
    /// Opens the destination folder, making it the first time, and the
    /// records. The error says why books can't be received.
    pub fn new(store: Store, events: Box<dyn FnMut(Event) + Send>) -> Result<Self, String> {
        let roots = store.library_folders();
        let folder = match store.settings().calibre.folder {
            Some(folder) => folder,
            None => roots
                .first()
                .ok_or_else(|| say(&store, "calibre-err-no-library-folder", &[]))?
                .join(super::DEFAULT_FOLDER),
        };
        let folder = destination(&store, &folder, &roots)?;
        let path = Records::path(&store.root());
        let mut records = Records::load(&path).map_err(|e| {
            log::warn!("calibre: reading {}: {e:#}", path.display());
            say(&store, "calibre-err-records-read", &[])
        })?;
        let pruned = records.prune();
        let adopted = adopt_usb(&mut records, &folder);
        let mut device = Self { store, folder, path, records, dirty: pruned || adopted, events };
        if let Err(message) = device.persist() {
            device.dirty = false;
            return Err(message);
        }
        Ok(device)
    }

    /// Saves the records if they changed; why they couldn't be.
    fn persist(&mut self) -> Result<(), String> {
        if !self.dirty {
            return Ok(());
        }
        self.records.save(&self.path).map_err(|e| {
            log::warn!("calibre: saving {}: {e:#}", self.path.display());
            say(&self.store, "calibre-err-records-save", &[("error", e.to_string())])
        })?;
        self.dirty = false;
        Ok(())
    }

    /// [`Self::persist`], telling the screen when it fails.
    fn persist_or_tell(&mut self) {
        if let Err(message) = self.persist() {
            (self.events)(Event::Message(message));
        }
    }

    /// Whether `name` is free for a new book: no file or sidecar takes it
    /// in the folder, and no record (in any folder) is kept under it.
    fn name_free(&self, candidate: &Path) -> anyhow::Result<bool> {
        let name = candidate.file_name().unwrap_or_default().to_string_lossy();
        Ok(!self.records.books.contains_key(name.as_ref()) && files::target_free(candidate, true)?)
    }

    /// `name` in the folder, or `Name (2).<ext>` and so on when it's taken.
    fn free_name(&self, name: &str) -> Result<String, String> {
        let error = |e: anyhow::Error| say(&self.store, "calibre-err-file-name", &[("error", format!("{e:#}"))]);
        if self.name_free(&self.folder.join(name)).map_err(error)? {
            return Ok(name.to_owned());
        }
        let next =
            files::next_free_name_where(&self.folder, name.as_ref(), true, |c| self.name_free(c)).map_err(error)?;
        Ok(next.file_name().unwrap_or_default().to_string_lossy().into_owned())
    }

    /// The record under `lpath`, unless another file took its book's path
    /// since: that record is dropped, so calibre no longer lists the book
    /// and nothing it asks for touches the other file.
    fn record(&mut self, lpath: &str) -> Option<&Record> {
        let record = self.records.books.get(lpath)?;
        if record.replaced() {
            log::info!("calibre: {} was replaced by another file; forgetting its record", record.file.display());
            self.records.books.remove(lpath);
            self.dirty = true;
            return None;
        }
        self.records.books.get(lpath)
    }

    /// The `lpath` and file of a book calibre sends again: recorded under
    /// this `lpath`, with the same `uuid`, and its file still there as sent.
    fn resent(&mut self, lpath: &str, metadata: &Value) -> Option<PathBuf> {
        let record = self.record(lpath)?;
        let uuid = metadata.get("uuid").and_then(Value::as_str)?;
        let same = record.metadata.get("uuid").and_then(Value::as_str) == Some(uuid);
        (same && record.file.is_file()).then(|| record.file.clone())
    }
}

/// Interface text for why a book can't come or go: the screen shows it,
/// and calibre is told it too.
fn say(store: &Store, id: &str, args: &[(&str, String)]) -> String {
    let pairs: Vec<_> = args.iter().map(|(key, value)| (*key, value.as_str().into())).collect();
    store.l10n().fmt(id, &pairs)
}

/// `folder` checked as a library folder, made (and shown in the library)
/// when it's missing.
fn destination(store: &Store, folder: &Path, roots: &[PathBuf]) -> Result<PathBuf, String> {
    let inside = roots.iter().any(|root| folder.starts_with(root));
    let made = inside && !folder.exists();
    if made {
        std::fs::create_dir_all(folder).map_err(|e| {
            log::warn!("calibre: making {}: {e}", folder.display());
            say(store, "calibre-err-make-folder", &[("folder", collections::name(folder).to_string())])
        })?;
    }
    let checked = intake::validate_destination(&folder.to_string_lossy(), roots, intake::list_names).map_err(|e| {
        say(store, "calibre-err-folder", &[("folder", collections::name(folder).to_string()), ("error", e.to_string())])
    })?;
    if made && let Some(worker) = store.running_library_worker() {
        worker.apply_sync(vec![PathChange::AddEmpty(checked.clone())]);
    }
    Ok(checked)
}

/// The file calibre's USB and MTP drivers keep their book list in, at the
/// root of the device's storage, with each book's `lpath` relative to it.
const USB_METADATA: &str = "metadata.calibre";

/// Adopts the books calibre sent to `folder` over USB or MTP, listed in its
/// `metadata.calibre`, so calibre sees them on the device rather than
/// sending them again. Only books directly in `folder` that no record holds
/// yet; the MTP driver lowercases `lpath`s, so they match regardless of
/// case. The file is only read, and again only once it changed. Whether
/// any record changed.
fn adopt_usb(records: &mut Records, folder: &Path) -> bool {
    let Some(root) = folder.ancestors().find(|dir| dir.join(USB_METADATA).is_file()) else {
        return false;
    };
    let path = root.join(USB_METADATA);
    // The folder too: books already there count once it becomes the
    // destination.
    let stamp = std::fs::metadata(&path).ok().map(|m| {
        let modified = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok());
        format!("{}:{}:{}", folder.display(), m.len(), modified.map_or(0, |d| d.as_secs()))
    });
    if stamp.is_none() || records.usb_adopted == stamp {
        return false;
    }
    let held: std::collections::HashSet<_> = records.books.values().map(|r| r.file.clone()).collect();
    let mut wanted = std::collections::HashMap::new();
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let found = entry.path();
        let file = collections::normalize(&found);
        if held.contains(&file) || !file.is_file() || BookFormat::from_path(&file).is_none() {
            continue;
        }
        if let Ok(relative) = found.strip_prefix(root) {
            let lpath = relative.to_string_lossy().replace('\\', "/").to_lowercase();
            wanted.insert(lpath, file);
        }
    }
    let read = std::fs::read(&path).map_err(anyhow::Error::from);
    let listed: Vec<Value> = match read.and_then(|bytes| Ok(serde_json::from_slice(&bytes)?)) {
        Ok(listed) => listed,
        Err(e) => {
            log::warn!("calibre: reading {}: {e:#}", path.display());
            return false;
        }
    };
    let mut adopted = 0;
    for mut metadata in listed {
        let lpath = metadata.get("lpath").and_then(Value::as_str).unwrap_or_default().to_lowercase();
        let has_uuid = metadata.get("uuid").and_then(Value::as_str).is_some_and(|u| !u.is_empty());
        let Some(file) = wanted.remove(&lpath).filter(|_| has_uuid) else { continue };
        let name = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
        if records.books.contains_key(&name) {
            continue;
        }
        if let Some(map) = metadata.as_object_mut() {
            // The driver's own cover path and stale size mean nothing here.
            map.remove("cover");
            if let Ok(m) = file.metadata() {
                map.insert("size".into(), m.len().into());
            }
            map.insert("lpath".into(), name.clone().into());
        }
        records.books.insert(name, Record::new(file, super::session::strip(metadata)));
        adopted += 1;
    }
    log::info!("calibre: adopted {adopted} book(s) from {}", path.display());
    records.usb_adopted = stamp;
    true
}

/// A book being received. A write that fails is remembered rather than
/// returned, so the session still reads the book's bytes off the stream
/// and stays in step; [`Device::finish`] reports it.
pub struct Part {
    file: PartFile,
    name: String,
    format: BookFormat,
    /// The file it replaces.
    replaces: Option<PathBuf>,
    hasher: Hasher,
    reserved: Reservation,
    /// The first bytes, for `intake::sniff`.
    head: Vec<u8>,
    head_len: usize,
    error: Option<io::Error>,
}

impl Write for Part {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.error.is_none() {
            match self.file.write_all(buf) {
                Ok(()) => {
                    self.hasher.update(buf);
                    self.reserved.wrote(buf.len() as u64);
                    let want = self.head_len.saturating_sub(self.head.len()).min(buf.len());
                    self.head.extend_from_slice(&buf[..want]);
                }
                Err(e) => self.error = Some(e),
            }
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Device for LibraryDevice {
    type Part = Part;
    type File = File;

    fn name(&self) -> String {
        crate::platform::device_name().to_owned()
    }

    fn password(&self) -> String {
        self.store.settings().calibre.password
    }

    fn extensions(&self) -> Vec<String> {
        let text = self.store.settings().text_files().show;
        let formats = BookFormat::ALL_EXTENSIONS.iter().filter(|ext| text || **ext != "txt");
        formats.map(|ext| (*ext).to_owned()).collect()
    }

    fn space(&mut self) -> Space {
        match crate::update::download::storage_space(&self.folder) {
            Ok((free, total)) => Space { free: free.saturating_sub(intake::FREE_SPACE_RESERVE), total },
            Err(e) => {
                log::warn!("calibre: reading free space: {e}");
                Space::default()
            }
        }
    }

    fn device_info(&self) -> Value {
        if self.records.device_info.is_object() { self.records.device_info.clone() } else { json!({}) }
    }

    fn set_device_info(&mut self, info: Value) {
        self.records.device_info = info;
        self.dirty = true;
        self.persist_or_tell();
    }

    fn books(&mut self) -> Vec<Value> {
        if self.records.prune() {
            self.dirty = true;
            self.persist_or_tell();
        }
        let books = self.records.books.iter().map(|(lpath, record)| {
            let mut metadata = record.metadata.clone();
            if let Some(map) = metadata.as_object_mut() {
                map.insert("lpath".into(), lpath.clone().into());
            }
            metadata
        });
        books.collect()
    }

    fn begin(&mut self, book: &Incoming) -> Result<(Part, String), String> {
        if self.store.live_data_edited() {
            return Err(say(
                &self.store,
                "calibre-err-restart-first",
                &[("device", crate::platform::device_name().to_owned())],
            ));
        }
        let replaces = self.resent(book.lpath, book.metadata);
        let (name, lpath) = match &replaces {
            Some(file) => (file.file_name().unwrap_or_default().to_string_lossy().into_owned(), book.lpath.to_owned()),
            None => {
                let base = book.lpath.rsplit(['/', '\\']).next().unwrap_or_default();
                let name = intake::sanitize_book_name(base).map_err(|e| e.to_string())?;
                let name = self.free_name(&name)?;
                if !book.may_rename && self.records.books.contains_key(book.lpath) {
                    return Err(say(
                        &self.store,
                        "calibre-err-name-taken",
                        &[("device", crate::platform::device_name().to_owned())],
                    ));
                }
                let lpath = if book.may_rename { name.clone() } else { book.lpath.to_owned() };
                (name, lpath)
            }
        };
        let format =
            BookFormat::from_path(Path::new(&name)).ok_or_else(|| say(&self.store, "calibre-err-format", &[]))?;
        intake::size_limit(format, &name, book.length)?;
        if format == BookFormat::Text {
            intake::text_shown(&self.store.settings().text_files(), &name, book.length)?;
        }
        // A book sent again is written beside its file, which may be in an
        // earlier destination on another volume: a rename can't cross one.
        let folder = replaces.as_deref().and_then(Path::parent).unwrap_or(&self.folder).to_path_buf();
        let reserved = self.store.space().reserve(&folder, book.length).map_err(|e| e.to_string())?;
        intake::sweep_stale_parts(&folder);
        let file = intake::create_part(&folder, intake::UPLOAD_PART).map_err(|e| {
            log::warn!("calibre: starting {}: {e}", folder.join(&name).display());
            say(&self.store, "calibre-err-write", &[("error", e.to_string())])
        })?;
        let head_len = intake::header_bytes(format, &name);
        let part = Part {
            file,
            name,
            format,
            replaces,
            hasher: Hasher::new(),
            reserved,
            head: Vec::with_capacity(head_len),
            head_len,
            error: None,
        };
        Ok((part, lpath))
    }

    fn finish(&mut self, part: Part, lpath: &str, metadata: Value) -> Result<(), String> {
        let Part { mut file, name, format, replaces, hasher, head, error, .. } = part;
        // Logged rooted, so problem reports hide the book's name.
        let shown = replaces.clone().unwrap_or_else(|| self.folder.join(&name));
        if let Some(e) = error {
            log::warn!("calibre: writing {}: {e}", shown.display());
            return Err(say(&self.store, "calibre-err-write", &[("error", e.to_string())]));
        }
        intake::sniff(format, &name, &head).map_err(|e| e.to_string())?;
        file.sync().map_err(|e| say(&self.store, "calibre-err-write", &[("error", e.to_string())]))?;
        let book_metadata = intake::read_book_metadata(file.path(), format).map_err(|e| e.to_string())?;
        // Data edited while the book came in would be saved over by adding
        // it; the scan after a restart finds the file instead.
        if self.store.live_data_edited() {
            return Err(say(
                &self.store,
                "calibre-err-restart-first",
                &[("device", crate::platform::device_name().to_owned())],
            ));
        }
        let placed = match replaces {
            Some(old) => file.finish(&old).map(|()| old),
            None => intake::finish_book_part(&mut file, &self.folder, &name),
        };
        let target = placed.map_err(|e| {
            log::warn!("calibre: saving {}: {e}", shown.display());
            say(&self.store, "calibre-err-save-book", &[("error", e.to_string())])
        })?;
        self.records.books.insert(lpath.to_owned(), Record::new(collections::normalize(&target), metadata));
        self.dirty = true;
        log::info!("calibre: received {}", target.display());
        let book = intake::library_book(&target, book_metadata, hasher.finish()).map_err(|e| e.to_string())?;
        intake::add_book(&self.store, book).map_err(|e| e.to_string())?;
        // Unsaved, calibre wouldn't list the book at the next connection.
        self.persist()
    }

    fn update(&mut self, metadata: Value, last: bool) {
        let lpath = metadata.get("lpath").and_then(Value::as_str).unwrap_or_default();
        if let Some(record) = self.records.books.get_mut(lpath) {
            record.metadata = metadata;
            self.dirty = true;
        }
        if last {
            self.persist_or_tell();
        }
    }

    fn delete(&mut self, lpath: &str) -> Result<String, String> {
        let Some(record) = self.record(lpath) else {
            self.persist_or_tell();
            return Ok(String::new());
        };
        let file = record.file.clone();
        let uuid = record.metadata.get("uuid").and_then(Value::as_str).unwrap_or_default().to_owned();
        // Deleting saves the library over data edited by hand, as adding does.
        if self.store.live_data_edited() {
            return Err(say(
                &self.store,
                "calibre-err-restart-first",
                &[("device", crate::platform::device_name().to_owned())],
            ));
        }
        let failed = |e: String| {
            log::warn!("calibre: deleting {}: {e}", file.display());
            let name = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
            say(&self.store, "calibre-err-delete", &[("name", name), ("error", e)])
        };
        let worker = self.store.running_library_worker();
        let id = worker
            .as_ref()
            .and_then(|worker| worker.current().books.iter().find(|b| b.path == file).map(|b| b.id.clone()));
        match (worker, id) {
            (Some(worker), Some(id)) => {
                let deletion = files::delete_book(&id, &file, &self.store).map_err(|e| failed(format!("{e:#}")))?;
                worker.apply_sync(deletion.changes);
            }
            // Not in the library yet: the file alone, which the next scan
            // would otherwise find.
            _ => match std::fs::remove_file(&file) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(failed(e.to_string())),
                _ => {}
            },
        }
        self.records.books.remove(lpath);
        self.dirty = true;
        self.persist_or_tell();
        Ok(uuid)
    }

    fn open(&mut self, lpath: &str) -> Option<(File, u64)> {
        let file = File::open(&self.record(lpath)?.file).ok()?;
        let len = file.metadata().ok()?.len();
        Some((file, len))
    }

    fn event(&mut self, event: Event) {
        (self.events)(event);
    }
}

impl Drop for LibraryDevice {
    /// Metadata calibre streamed without its last record still gets saved.
    fn drop(&mut self) {
        self.persist_or_tell();
    }
}

#[cfg(test)]
mod tests;
