//! Update files on the device's storage: the `update-files` worker and what
//! it publishes. A one-shot thread runs `verso_update::files::scan` over
//! `Paths::drops` and publishes the result into `Inner::file` under the
//! lock, never holding it during disk work. It has its own running flag, so
//! it never drops a check or a download, and a scan asked for meanwhile runs
//! once more after it. A scan whose files (names, sizes, times) and install
//! are the same as the last one's reuses its result, so opening Settings
//! doesn't open the zips again. Nothing is saved: file offers live in memory.

use super::*;
use verso_update::files::{self as scanning, Found};

/// The update files the last scan found. Published only when it found
/// something to say (an update, a quiet file or a refusal).
// Phase 5 (installing) and Phase 7 (the screens) read the fields.
#[allow(dead_code)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileOffer {
    pub found: Found,
}

impl FileOffer {
    /// The release zip on offer, if any.
    pub fn offer(&self) -> Option<&Offer> {
        self.found.update.as_ref().map(|c| &c.offer)
    }

    /// A changed, installed part has no file: the update waits for it.
    pub fn blocked(&self) -> bool {
        !self.found.missing.is_empty()
    }

    /// Which file "Later" was chosen for.
    pub(super) fn stamp(&self) -> Option<Stamp> {
        self.found.update.as_ref().map(|c| (c.file.path.clone(), c.file.size, c.file.mtime))
    }

    /// Whether `stamp` is this offer's file, without cloning its path.
    pub(super) fn is(&self, stamp: &Stamp) -> bool {
        self.found
            .update
            .as_ref()
            .is_some_and(|c| (&c.file.path, c.file.size, c.file.mtime) == (&stamp.0, stamp.1, stamp.2))
    }
}

/// A file as it was seen: path, size, modification time.
pub(super) type Stamp = (PathBuf, u64, u64);

/// Where an offer comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OfferSource {
    Online,
    File,
}

#[derive(Default)]
pub(super) struct Worker {
    running: bool,
    /// A scan was asked for while one ran.
    again: bool,
    cache: Option<Cached>,
}

/// A scan's result, valid while its input is.
struct Cached {
    listing: Vec<Stamp>,
    installed: Option<Installed>,
    found: Found,
}

/// Every `.zip` and `.tar.gz` regular file in `drops`, sorted: what a scan
/// would read, cheaply.
fn listing(drops: &[(&'static str, PathBuf)]) -> Vec<Stamp> {
    let mut files = Vec::new();
    for (_, dir) in drops {
        let Ok(entries) = std::fs::read_dir(dir) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default().to_ascii_lowercase();
            if !name.ends_with(".zip") && !name.ends_with(".tar.gz") {
                continue;
            }
            let Ok(meta) = std::fs::symlink_metadata(&path) else { continue };
            let mtime = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
            files.push((path, meta.len(), mtime));
        }
    }
    files.sort();
    files
}

impl Updates {
    /// Looks for update files in the background (at start, and when Settings'
    /// Updates & downloads or Downloads opens). Wakes the loop when what's
    /// found changed.
    pub fn scan_files(self: &Arc<Self>, waker: &Waker) {
        {
            let mut worker = self.files.lock_unpoisoned();
            if std::mem::replace(&mut worker.running, true) {
                worker.again = true;
                return;
            }
        }
        let (this, waker) = (self.clone(), waker.clone());
        let spawned = std::thread::Builder::new().name("update-files".into()).spawn(move || {
            loop {
                if this.scan_once() {
                    waker.wake();
                }
                let mut worker = this.files.lock_unpoisoned();
                if !std::mem::take(&mut worker.again) {
                    worker.running = false;
                    return;
                }
            }
        });
        if let Err(e) = spawned {
            log::error!("starting the update files scan: {e}");
            self.files.lock_unpoisoned().running = false;
        }
    }

    /// One scan, on this thread. Returns whether what's published changed.
    pub(super) fn scan_once(&self) -> bool {
        let installed = {
            let inner = self.lock();
            match &inner.installed {
                Some(installed) => installed.clone(),
                None => {
                    log::info!("update files: skipped, installed.json couldn't be read");
                    return false;
                }
            }
        };
        let listing = listing(&self.paths.drops);
        let cached = {
            let worker = self.files.lock_unpoisoned();
            worker.cache.as_ref().filter(|c| c.listing == listing && c.installed == installed).map(|c| c.found.clone())
        };
        let found = cached.unwrap_or_else(|| {
            let started = Instant::now();
            let folders: Vec<(&str, &Path)> = self.paths.drops.iter().map(|(k, p)| (*k, p.as_path())).collect();
            let keys: Vec<&str> = self.source.keys.iter().map(String::as_str).collect();
            let found = scanning::scan(&folders, self.paths.platform, &keys, installed.as_ref(), &self.app);
            log::info!(
                "update files: scanned in {:?}: update {:?}, {} parts, {} missing, {} quiet, refused {:?}",
                started.elapsed(),
                found.update.as_ref().map(|c| (&c.offer.version, &c.file.path)),
                found.parts.len(),
                found.missing.len(),
                found.quiet.len(),
                found.refused,
            );
            self.files.lock_unpoisoned().cache =
                Some(Cached { listing, installed: installed.clone(), found: found.clone() });
            found
        });
        let offer = (found != Found::default()).then(|| Arc::new(FileOffer { found }));
        let mut inner = self.inner.lock_unpoisoned();
        if inner.file.as_deref() == offer.as_deref() {
            return false;
        }
        inner.file = offer;
        self.bump();
        true
    }
}
