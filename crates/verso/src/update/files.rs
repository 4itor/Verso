//! Update files on the device's storage: the `update-files` worker and what
//! it publishes. A one-shot thread runs `verso_update::files::scan` over
//! `Paths::drops` and publishes the result into `Inner::file` under the
//! lock, never holding it during disk work. It has its own running flag, so
//! it never drops a check or a download, and a scan asked for meanwhile runs
//! once more after it. A scan whose files (names, sizes, times) and install
//! are the same as the last one's reuses its result, so opening Settings
//! doesn't open the zips again. Nothing is saved: file offers live in memory.
//!
//! Before each scan the worker settles the files an update used. Staging
//! from files writes `from-files.json` (the staged components' hashes and
//! the files used, by folder key, bare name, size and time). Once
//! `installed.json` carries those hashes, after the trial, the files that
//! still look as recorded are deleted, `state.modules` comes from the kept
//! release (`release/<version>/`) and the record goes. Otherwise (a
//! rollback, a hand install of something else) the record goes and the files
//! stay. Only while idle: `Inner::settling` keeps a download from starting
//! while the disk work runs, which never holds `inner`. The same step prunes
//! the kept releases to the installed version and Go back's. A file job
//! settles the earlier record the same way before it stages, except while an
//! update is staged or on trial.

use super::*;
use serde::{Deserialize, Serialize};
use verso_update::files::{self as scanning, FileInfo, Found, RELEASE_DIR};
use verso_update::stage::{STAGED_DIR, STAGED_FILE};

/// What staging from files records, relative to the storage root.
pub(super) const FROM_FILES: &str = "verso/update/from-files.json";
const FROM_FILES_FORMAT: u32 = 1;

/// `from-files.json`. The files sit on storage the reader can change, so
/// nothing in it is trusted: see [`Updates::remove_recorded`].
#[derive(Serialize, Deserialize)]
struct Record {
    format: u32,
    version: Version,
    /// The staged components.
    components: Vec<RecordedComponent>,
    files: Vec<RecordedFile>,
}

#[derive(Serialize, Deserialize)]
struct RecordedComponent {
    id: String,
    hash: String,
}

#[derive(Serialize, Deserialize)]
struct RecordedFile {
    /// A key of `Paths::drops`.
    folder: String,
    /// A bare file name.
    name: String,
    size: u64,
    mtime: u64,
}

/// Writes the record of the update `staged` stages from `files`.
pub(super) fn write_record<'a>(
    root: &Path,
    staged: &verso_update::stage::Staged,
    files: impl Iterator<Item = &'a FileInfo>,
) -> anyhow::Result<()> {
    let record = Record {
        format: FROM_FILES_FORMAT,
        version: staged.version.clone(),
        components: staged
            .components
            .iter()
            .map(|c| RecordedComponent { id: c.id.clone(), hash: c.hash.clone() })
            .collect(),
        files: files
            .map(|f| RecordedFile {
                folder: f.folder.clone(),
                name: f.path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned()),
                size: f.size,
                mtime: f.mtime,
            })
            .collect(),
    };
    crate::store::atomic_bytes(&root.join(FROM_FILES), &serde_json::to_vec_pretty(&record)?)
}

/// Removes the record: a staging from files that failed, or one it can't read.
pub(super) fn forget_record(root: &Path) {
    match std::fs::remove_file(root.join(FROM_FILES)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => log::warn!("removing {FROM_FILES}: {e}"),
        _ => {}
    }
}

/// The update files the last scan found. Published only when it found
/// something to say (an update, a quiet file or a refusal).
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
        let settled = self.settle();
        let installed = {
            let inner = self.lock();
            match &inner.installed {
                Some(installed) => installed.clone(),
                None => {
                    log::info!("update files: skipped, installed.json couldn't be read");
                    return settled;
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
            return settled;
        }
        inner.file = offer;
        self.bump();
        true
    }
}

/// The most a record is read: USB-writable, so bounded like the manifest.
const RECORD_MAX: usize = 64 << 10;

/// Reads a file of at most `max` bytes; a longer one is an error.
fn read_capped(path: &Path, max: usize) -> std::io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    std::io::Read::read_to_end(&mut std::io::Read::take(std::fs::File::open(path)?, max as u64 + 1), &mut bytes)?;
    if bytes.len() > max {
        return Err(std::io::ErrorKind::InvalidData.into());
    }
    Ok(bytes)
}

/// Clears `Inner::settling` however the settle ends, a panic included.
struct Settling<'a>(&'a Updates);

impl Drop for Settling<'_> {
    fn drop(&mut self) {
        self.0.inner.lock_unpoisoned().settling = false;
        self.0.bump();
    }
}

impl Updates {
    /// Settles the files an update used and prunes the kept releases, if
    /// there is something to do and Verso is idle. Returns whether it ran,
    /// so the caller wakes the loop.
    pub(super) fn settle(&self) -> bool {
        let root = &self.paths.root;
        let installed = self.lock().installed.clone().flatten();
        // Nothing to do on most scans: no record, no release to prune.
        if !root.join(FROM_FILES).exists() && self.prunable(installed.as_ref()).is_empty() {
            return false;
        }
        if self.staged_or_on_trial() {
            log::info!("update files: not settled, an update is staged or on trial");
            return false;
        }
        // A check never stages, and `settling` keeps downloads out, so only a
        // download blocks. A check that ends meanwhile has newer modules.
        let (installed, checked) = {
            let mut inner = self.lock();
            let idle =
                !inner.downloading && !matches!(inner.download, Some(DownloadState::Ready(_))) && !inner.unread();
            if !idle {
                return false;
            }
            inner.settling = true;
            (inner.installed.clone().flatten(), inner.state.checked)
        };
        let _settling = Settling(self);
        self.settle_record(installed.as_ref(), checked);
        self.prune_releases(installed.as_ref());
        true
    }

    /// Whether an update is staged or on trial: its files must stay.
    pub(super) fn staged_or_on_trial(&self) -> bool {
        let root = &self.paths.root;
        root.join(STAGED_DIR).join(STAGED_FILE).exists() || root.join(launcher::TRIAL_PATH).exists()
    }

    /// Deals with `from-files.json` once the install is known. `checked` is
    /// the last check's time when settling began.
    pub(super) fn settle_record(&self, installed: Option<&Installed>, checked: Option<u64>) {
        let path = self.paths.root.join(FROM_FILES);
        let bytes = match read_capped(&path, RECORD_MAX) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return,
            Err(e) if e.kind() == std::io::ErrorKind::InvalidData => {
                log::warn!("update files: dropping {FROM_FILES}, it is too big");
                return forget_record(&self.paths.root);
            }
            Err(e) => return log::warn!("update files: reading {FROM_FILES}: {e}"),
        };
        let record = match serde_json::from_slice::<Record>(&bytes) {
            Ok(record) if record.format == FROM_FILES_FORMAT => record,
            _ => {
                log::warn!("update files: dropping {FROM_FILES}, it isn't one this version knows");
                return forget_record(&self.paths.root);
            }
        };
        let carries = installed.is_some_and(|i| {
            !record.components.is_empty()
                && record.components.iter().all(|c| i.component(&c.id).is_some_and(|had| had.hash == c.hash))
        });
        if !carries {
            log::info!("update files: {} isn't what is installed, keeping its files", record.version);
            return forget_record(&self.paths.root);
        }
        if let Some(installed) = installed {
            self.modules_from_release(&installed.version, checked);
        }
        for file in &record.files {
            self.remove_recorded(file);
        }
        forget_record(&self.paths.root);
    }

    /// Deletes one recorded file if it is still the file that was used.
    /// The record is only a hint written to storage the reader can change,
    /// so the folder must be one of ours, the name a bare one the scan would
    /// look at, and the path a regular file (not a link) of the recorded
    /// size and time.
    fn remove_recorded(&self, file: &RecordedFile) {
        let Some((_, dir)) = self.paths.drops.iter().find(|(key, _)| *key == file.folder) else {
            return log::warn!("update files: not deleting {:?}: unknown folder {:?}", file.name, file.folder);
        };
        let mut parts = Path::new(&file.name).components();
        let bare = matches!((parts.next(), parts.next()), (Some(std::path::Component::Normal(_)), None));
        if !bare || !verso_update::files::wanted(self.paths.platform, &file.name) {
            return log::warn!("update files: not deleting {:?}: not a file name an update has", file.name);
        }
        let path = dir.join(&file.name);
        let unchanged = std::fs::symlink_metadata(&path).ok().filter(|m| m.is_file()).is_some_and(|m| {
            let mtime = m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
            m.len() == file.size && mtime == file.mtime
        });
        if !unchanged {
            return log::info!("update files: keeping {}, it changed", path.display());
        }
        match std::fs::remove_file(&path) {
            Ok(()) => log::info!("update files: deleted {}, installed", path.display()),
            Err(e) => log::warn!("update files: deleting {}: {e}", path.display()),
        }
    }

    /// Sets `state.modules` from the kept release of `version`, verified
    /// again: the installed release's parts now come from it, as an online
    /// download's do. Nothing else of `state.json` changes.
    /// A check running meanwhile is no reason to wait: one that ends first
    /// has fresher modules (`checked` changed), one that ends later
    /// overwrites these.
    fn modules_from_release(&self, version: &Version, checked: Option<u64>) {
        let dir = self.paths.root.join(RELEASE_DIR).join(version.to_string());
        let read =
            |name: &str, max: usize| read_capped(&dir.join(name), max).map_err(|e| format!("reading {name}: {e}"));
        let keys: Vec<&str> = self.source.keys.iter().map(String::as_str).collect();
        let manifest = read("latest.json", verso_update::MAX_MANIFEST_BYTES)
            .and_then(|bytes| {
                let signature = String::from_utf8(read("latest.json.minisig", verso_update::MAX_SIGNATURE_BYTES)?)
                    .map_err(|e| e.to_string())?;
                verso_update::verify_manifest(&bytes, &signature, &keys, self.paths.platform).map_err(|e| e.to_string())
            })
            .and_then(|m| if m.version == *version { Ok(m) } else { Err("another version".to_owned()) });
        let manifest = match manifest {
            Ok(manifest) => manifest,
            Err(e) => {
                return log::warn!("update files: no modules from the release {version}: {e}");
            }
        };
        let mut inner = self.lock();
        // A check that ended meanwhile has newer modules of its own.
        if inner.state.checked == checked && !inner.unread() {
            inner.state.set_modules(&manifest);
            self.bump();
            self.save(inner);
        }
    }

    /// Removes the kept releases that neither the installed version nor
    /// Go back needs. Folders that aren't versions are left alone.
    fn prune_releases(&self, installed: Option<&Installed>) {
        for (version, path) in self.prunable(installed) {
            match std::fs::remove_dir_all(&path) {
                Ok(()) => log::info!("update files: removed the kept release {version}"),
                Err(e) => log::warn!("update files: removing {}: {e}", path.display()),
            }
        }
    }

    /// The kept releases `prune_releases` would remove.
    fn prunable(&self, installed: Option<&Installed>) -> Vec<(Version, PathBuf)> {
        let Ok(entries) = std::fs::read_dir(self.paths.root.join(RELEASE_DIR)) else { return Vec::new() };
        let current = installed.map_or(&self.app, |i| &i.version).clone();
        let back = launcher::previous(&self.paths.root).and_then(|p| p.go_back().cloned());
        let mut found = Vec::new();
        for entry in entries.flatten() {
            let Some(version) = entry.file_name().to_str().and_then(|n| n.parse::<Version>().ok()) else { continue };
            let is_dir = entry.file_type().is_ok_and(|t| t.is_dir());
            if !is_dir || version == current || Some(&version) == back.as_ref() {
                continue;
            }
            found.push((version, entry.path()));
        }
        found
    }
}
