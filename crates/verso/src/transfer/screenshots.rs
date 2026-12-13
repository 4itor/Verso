//! The screenshots API: what the Top Drawer's Screenshot tile saved in
//! `Store::screenshot_dir()`, for the page's Screenshots tab. Listing,
//! viewing, downloading and deleting one, and one zip of them all. Every one
//! of them resolves a name against `Store::screenshot_dir()` here, not
//! through the Files tab's root: the two folders are the same on a device but
//! not in the simulator, where `VERSO_DATA` moves the store. The Files tab
//! still pins and lists the folder (a shortcut), as user content.
//!
//! **A deliberate exception to "every file is an attachment"**
//! (`Response::download`, `Files::download`): `GET /api/screenshots/file` is
//! shown inline, because the page's thumbnails are `<img>`s (`&download=1`
//! sends the same bytes as an attachment). What makes inline safe is the
//! response, not the file: a fixed `image/png` with `nosniff` and
//! `Content-Security-Policy: sandbox` can't run whatever the bytes hold, and
//! the folder is web-writable user content, so a file named `.png` is not
//! guaranteed to be one. The page's own CSP allows `img-src 'self'` for it.
//!
//! A name is one plain `.png` file name (at most 255 bytes) in the folder,
//! given in the query (the router doesn't decode path segments): no
//! separators, and the *file* is never a link: it is opened with
//! `O_NOFOLLOW`, so there's no gap between checking and opening. That guards
//! only the last component, so the folder itself must be a real directory,
//! not a link. Temp files (`<name>.png.tmp`, from `atomic_bytes`) and names
//! that aren't UTF-8 aren't screenshots.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::sync::Arc;
use std::time::UNIX_EPOCH;

use serde_json::json;

use super::Activity;
use super::books::scratch_file;
use super::files::open_regular;
use super::http::{Request, Response, Stop};
use super::upload::{ActivitySink, err, intake_error, write_error};
use crate::store::Store;

/// The longest file name the storage takes.
const NAME_MAX: usize = 255;

pub struct Screenshots {
    store: Store,
    activity: Arc<dyn ActivitySink>,
}

/// One screenshot: its name, size and modified time (seconds).
struct Shot {
    name: String,
    size: u64,
    modified: u64,
}

impl Screenshots {
    pub fn new(store: Store, activity: Arc<dyn ActivitySink>) -> Self {
        Self { store, activity }
    }

    /// `GET /api/screenshots`: newest first,
    /// `{"screenshots": [{name, size, modified}]}`.
    /// A folder that doesn't exist yet lists as empty.
    pub fn list(&self) -> Response {
        match shots(&self.store.screenshot_dir()) {
            Ok(shots) => Response::json(
                200,
                &json!({
                    "screenshots": shots
                        .iter()
                        .map(|s| json!({ "name": s.name, "size": s.size, "modified": s.modified }))
                        .collect::<Vec<_>>(),
                }),
            ),
            Err(e) => write_error("Couldn't list the screenshots", e),
        }
    }

    /// `GET /api/screenshots/file?name=…[&download=1]`: the PNG, shown
    /// inline, or as an attachment with `download=1`.
    pub fn file(&self, request: &Request) -> Response {
        let Some(name) = request.param("name").filter(|n| plain_png_name(n)) else {
            return err(400, "That isn't a screenshot's name.");
        };
        match open_png(&self.store.screenshot_dir(), &name) {
            Ok(Some((file, len))) if request.param("download").as_deref() == Some("1") => {
                Response::file(file, len, &name)
            }
            Ok(Some((file, len))) => Response::inline_png(file, len),
            Ok(None) => err(404, "Screenshot not found."),
            Err(e) => write_error("Couldn't open the screenshot", e),
        }
    }

    /// `DELETE /api/screenshots/file?name=…`: the file, never what a link
    /// points to (a link isn't a screenshot: `404`).
    pub fn delete(&self, request: &Request) -> Response {
        let Some(name) = request.param("name").filter(|n| plain_png_name(n)) else {
            return err(400, "That isn't a screenshot's name.");
        };
        let dir = self.store.screenshot_dir();
        match open_png(&dir, &name) {
            Ok(Some(_)) => {}
            Ok(None) => return err(404, "Screenshot not found."),
            Err(e) => return write_error("Couldn't delete the screenshot", e),
        }
        match fs::remove_file(dir.join(&name)) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => return err(404, "Screenshot not found."),
            Err(e) => return write_error("Couldn't delete the screenshot", e),
        }
        log::info!("web app: deleted screenshot {name}");
        self.activity.push(Activity::Deleted { name });
        Response::json(200, &json!({ "ok": true }))
    }

    /// `GET /api/screenshots.zip`: every screenshot, stored without
    /// compression (PNGs don't compress), `404` when there are none.
    pub fn zip(&self, stop: &Stop) -> Response {
        let dir = self.store.screenshot_dir();
        let shots = match shots(&dir) {
            Ok(shots) => shots,
            Err(e) => return write_error("Couldn't build the screenshots archive", e),
        };
        if shots.is_empty() {
            return err(404, "No screenshots to download.");
        }
        // Outside the folder, so the archive doesn't list itself; on disk,
        // not in memory.
        let root = self.store.root();
        // Reserved, not just checked, so parallel builds can't each see the
        // same free space; held until finished.
        let total =
            shots.iter().fold(ARCHIVE_END, |sum, s| sum.saturating_add(s.size.saturating_add(entry_overhead(&s.name))));
        let mut reserved = match self.store.space().reserve(&root, total).map_err(intake_error) {
            Ok(reserved) => reserved,
            Err(response) => return response,
        };
        // Before the writer, so on an early return the file closes before
        // the scratch is removed.
        let (file, scratch) = match scratch_file(&root) {
            Ok(made) => made,
            Err(e) => return write_error("Couldn't build the screenshots archive", e),
        };
        let mut writer = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        let mut buf = vec![0u8; 64 * 1024];
        // Held beside `reserved` for files that grew since the listing.
        let mut grown = Vec::new();
        let mut count = 0usize;
        for shot in &shots {
            if stop.check().is_err() {
                return err(503, "Wi-Fi transfer is stopping.");
            }
            let (mut source, len) = match open_png(&dir, &shot.name) {
                Ok(Some(opened)) => opened,
                // Deleted or replaced since the listing: left out.
                Ok(None) => continue,
                Err(e) => {
                    log::warn!("web app: skipping screenshot {}: {e}", shot.name);
                    continue;
                }
            };
            if len > shot.size {
                match self.store.space().reserve(&root, len - shot.size).map_err(intake_error) {
                    Ok(more) => grown.push(more),
                    Err(response) => return response,
                }
            }
            // Exactly the `len` that was opened (and reserved), even if it grows meanwhile.
            let added = writer
                .start_file(&shot.name, options)
                .map_err(zip_io)
                .and_then(|()| copy(&mut source, &mut writer, len, &mut buf, stop));
            if let Err(e) = added {
                return build_error(&shot.name, e);
            }
            reserved.wrote(len.saturating_add(entry_overhead(&shot.name)));
            count += 1;
        }
        if count == 0 {
            return err(404, "No screenshots to download.");
        }
        let finished = writer.finish().map_err(zip_io).and_then(|mut file| {
            let len = file.seek(SeekFrom::End(0))?;
            file.rewind()?;
            file.flush()?;
            Ok((file, len))
        });
        drop((reserved, grown));
        match finished {
            Ok((file, len)) => Response::scratch_file(file, len, Some(scratch), "verso-screenshots.zip"),
            Err(e) => build_error("the archive", e),
        }
    }
}

/// What an archive entry adds to a stored file: its local and central
/// headers (30 and 46 bytes, each with the name), with room for extra fields.
fn entry_overhead(name: &str) -> u64 {
    30 + 46 + 2 * name.len() as u64 + 64
}

/// The archive's end records, with room for the Zip64 ones.
const ARCHIVE_END: u64 = 128;

fn zip_io(e: zip::result::ZipError) -> io::Error {
    match e {
        zip::result::ZipError::Io(e) => e,
        other => io::Error::other(other),
    }
}

/// A failed build: stopping is `503`, a full disk `507`, the rest `500`.
fn build_error(what: &str, e: io::Error) -> Response {
    if e.kind() == io::ErrorKind::Interrupted {
        return err(503, "Wi-Fi transfer is stopping.");
    }
    write_error(&format!("Couldn't add {what} to the screenshots archive"), e)
}

/// Copies exactly `len` bytes of `from` to `to` in chunks, checking `stop`
/// between them.
fn copy(from: &mut File, to: &mut impl Write, len: u64, buf: &mut [u8], stop: &Stop) -> io::Result<()> {
    let mut left = len;
    while left > 0 {
        stop.check()?;
        let want = buf.len().min(usize::try_from(left).unwrap_or(usize::MAX));
        let n = from.read(&mut buf[..want])?;
        if n == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        to.write_all(&buf[..n])?;
        left -= n as u64;
    }
    Ok(())
}

/// Whether `name` is one plain `.png` file name: a stem, at most
/// `NAME_MAX` bytes, and no separator, control or invisible formatting
/// character (one could reorder log or delete text). Not whether it exists.
fn plain_png_name(name: &str) -> bool {
    let bytes = name.as_bytes();
    bytes.len() > 4
        && bytes.len() <= NAME_MAX
        && bytes[bytes.len() - 4..].eq_ignore_ascii_case(b".png")
        && !name.chars().any(|c| matches!(c, '/' | '\\') || c.is_control() || invisible(c))
}

/// Unicode's zero-width and bidirectional formatting characters.
fn invisible(c: char) -> bool {
    matches!(c, '\u{61c}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}')
}

/// Whether `dir` is a real directory, not a link: `O_NOFOLLOW` guards
/// only a file's last component. A missing dir is false, not an error.
fn real_dir(dir: &Path) -> io::Result<bool> {
    match fs::symlink_metadata(dir) {
        Ok(meta) => Ok(meta.is_dir()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}

/// Opens `name` in `dir` as a regular file, following no link and blocking
/// on no FIFO. `Ok(None)` for a missing, linked, non-regular or
/// storage-refused name, so callers answer not-found, not an OS error.
fn open_png(dir: &Path, name: &str) -> io::Result<Option<(File, u64)>> {
    if !plain_png_name(name) || !real_dir(dir)? {
        return Ok(None);
    }
    match open_regular(&dir.join(name), false) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e)
            if [libc::ELOOP, libc::ENAMETOOLONG, libc::ENOTDIR, libc::EACCES, libc::EINVAL, libc::EILSEQ]
                .contains(&e.raw_os_error().unwrap_or(0)) =>
        {
            Ok(None)
        }
        opened => opened,
    }
}

/// The screenshots in `dir`, newest first (by time, then name). Only regular
/// files with a UTF-8 `.png` name; a missing `dir` (or a link) is none.
fn shots(dir: &Path) -> io::Result<Vec<Shot>> {
    if !real_dir(dir)? {
        return Ok(Vec::new());
    }
    // Keyed so equal times fall back to the name, newest name first.
    let mut found = BTreeMap::new();
    for entry in fs::read_dir(dir)?.flatten() {
        let Ok(name) = entry.file_name().into_string() else { continue };
        // `DirEntry::metadata` doesn't follow links: one is not a regular file.
        let Ok(meta) = entry.metadata() else { continue };
        if !plain_png_name(&name) || !meta.is_file() {
            continue;
        }
        let modified = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
        found.insert((modified, name.clone()), Shot { name, size: meta.len(), modified });
    }
    Ok(found.into_values().rev().collect())
}

#[cfg(test)]
mod tests;
