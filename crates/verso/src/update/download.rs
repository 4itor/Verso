//! Downloading and staging an update or a module: the staged components'
//! archives are downloaded into `update/download/`, checked against the
//! verified manifest, unpacked into `update/staged/` and recorded in
//! `staged.json`, written last. A module removal stages only the record.
//! Nothing outside `update/` is touched; installing is the launcher's job.
use std::fs;
use std::io::{self, BufReader};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, UNIX_EPOCH};

use verso_update::check::ModuleRefusal;
use verso_update::files::{FileInfo, Part};
use verso_update::stage::{self, DOWNLOAD_DIR, STAGED_DIR, StageError, Staged};
use verso_update::{Component, Manifest, Version};

use super::CheckError;
use crate::net::{Client, FetchError, SaveError};

/// Updating needs this much battery, or a charger.
pub const MIN_BATTERY: u8 = 20;
/// Free space kept on top of the archives and their unpacked files.
pub const SPACE_MARGIN: u64 = 20_000_000;

/// [`SPACE_MARGIN`], or `VERSO_UPDATE_MARGIN` bytes: raised to test "not
/// enough space" without filling the storage. Screenshots keep it free too.
pub(crate) fn space_margin() -> u64 {
    std::env::var("VERSO_UPDATE_MARGIN").ok().and_then(|m| m.trim().parse().ok()).unwrap_or(SPACE_MARGIN)
}

/// Where a download is, for the progress screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    /// Checking the battery, Wi-Fi, the release and free space.
    Preparing,
    /// Bytes of all archives, including parts kept from an earlier try.
    Downloading { done: u64, total: u64 },
    /// Components unpacked so far.
    Unpacking { done: usize, total: usize },
    /// Writing `staged.json`.
    Finishing,
}

/// Paces download progress for e-ink. A progress line redrawn per percent
/// changes faster than a partial refresh finishes on a fast connection: the
/// digits blur, and on i.MX overlapping refreshes leave old digits showing
/// through. So a download publishes its first and last bytes, and otherwise
/// at most once per [`Pacer::INTERVAL`].
#[derive(Debug, Default)]
pub struct Pacer {
    last: Option<Instant>,
}

impl Pacer {
    pub const INTERVAL: Duration = Duration::from_secs(1);

    /// Whether to publish now: `Some((done, total))` for download progress,
    /// `None` for any other step (always published; the next download
    /// starts afresh).
    pub fn due(&mut self, progress: Option<(u64, u64)>, now: Instant) -> bool {
        let due = match progress {
            None => {
                self.last = None;
                return true;
            }
            Some((done, total)) => {
                done >= total || self.last.is_none_or(|last| now.duration_since(last) >= Self::INTERVAL)
            }
        };
        if due {
            self.last = Some(now);
        }
        due
    }
}

/// Why an update couldn't be downloaded and staged. The installed version
/// is unchanged in every case.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DownloadError {
    /// Wi-Fi, or fetching and verifying the release, as for a check.
    Check(CheckError),
    /// Below [`MIN_BATTERY`] percent and not charging.
    LowBattery(u8),
    /// Found before downloading: bytes needed in all, and free.
    NotEnoughSpace {
        needed: u64,
        free: u64,
    },
    /// The storage filled up while writing.
    DiskFull,
    /// The release is no longer newer than what's installed.
    UpToDate,
    /// The server now offers another version than the one asked for.
    ReleaseChanged(Version),
    /// The module can't be installed from the release (or removed: `Unknown`).
    Module(ModuleRefusal),
    /// The module to remove isn't installed.
    NotInstalled,
    /// An archive's download failed; what arrived is kept for a retry.
    Network(FetchError),
    /// An archive doesn't match the signed release.
    Damaged(String),
    /// A part file on the device doesn't match the signed release; it is
    /// kept. The file's name.
    PartDamaged(String),
    /// The update's files changed or are gone since they were found.
    FilesChanged,
    /// The update waits for these part files (names) to be copied beside it.
    Blocked(Vec<String>),
    /// Reading or writing the storage failed.
    Storage(String),
    Cancelled,
}

impl DownloadError {
    /// Whether Try again could end differently.
    pub fn retry_helps(&self) -> bool {
        !matches!(
            self,
            DownloadError::UpToDate
                | DownloadError::Module(_)
                | DownloadError::NotInstalled
                | DownloadError::PartDamaged(_)
                | DownloadError::FilesChanged
                | DownloadError::Blocked(_)
        )
    }
}

fn storage(e: io::Error) -> DownloadError {
    if e.kind() == io::ErrorKind::StorageFull { DownloadError::DiskFull } else { DownloadError::Storage(e.to_string()) }
}

/// Bytes free on the filesystem holding a path ([`free_space`] outside tests).
pub type FreeSpace = dyn Fn(&Path) -> io::Result<u64> + Send + Sync;

/// One download: a verified manifest and the record to stage from it,
/// whose components are downloaded or unpacked from files.
pub(crate) struct Job<'a> {
    /// The storage root (`/mnt/us`).
    pub root: &'a Path,
    pub manifest: &'a Manifest,
    pub record: &'a Staged,
    pub free_space: &'a FreeSpace,
    pub source: Source<'a>,
}

/// Where the components come from.
pub(crate) enum Source<'a> {
    Network {
        /// The address the manifest was requested from: archive addresses are
        /// relative to it.
        manifest_url: &'a str,
        client: &'a Client,
    },
    Files(Files<'a>),
}

/// An update found on the device: the release zip (none for a module alone),
/// and a part file for each optional component in the record.
pub(crate) struct Files<'a> {
    pub zip: Option<&'a FileInfo>,
    /// The zip's entry prefix on this platform.
    pub prefix: &'a str,
    pub parts: &'a [Part],
}

/// Downloads, verifies and stages `job`. `report` hears each step (often,
/// while downloading) and returns false to cancel. On failure the staging
/// folder is removed; downloaded archives are kept for a retry unless they
/// were damaged or the storage filled up.
pub(crate) fn run(job: &Job, report: &mut dyn FnMut(Step) -> bool) -> Result<(), DownloadError> {
    let download = job.root.join(DOWNLOAD_DIR);
    let staged = job.root.join(STAGED_DIR);
    let result = match &job.source {
        Source::Network { manifest_url, client } => stage(job, manifest_url, client, &download, &staged, report),
        Source::Files(files) => stage_files(job, files, &staged, report),
    };
    let remove = |dir: &Path| {
        if let Err(e) = fs::remove_dir_all(dir)
            && e.kind() != io::ErrorKind::NotFound
        {
            log::error!("removing {}: {e}", dir.display());
        }
    };
    match &result {
        Ok(_) => remove(&download),
        Err(e) => {
            log::warn!("update download failed: {e:?}");
            // Files fail before touching a staged update, or clean up after themselves.
            if matches!(job.source, Source::Network { .. }) {
                remove(&staged);
            }
            if *e == DownloadError::DiskFull {
                remove(&download);
            }
        }
    }
    result
}

/// The manifest's components that `job` stages.
fn components<'a>(job: &'a Job) -> Result<Vec<&'a Component>, DownloadError> {
    job.record
        .components
        .iter()
        .map(|c| {
            job.manifest.component(&c.id).ok_or_else(|| DownloadError::Damaged(format!("no component {:?}", c.id)))
        })
        .collect()
}

fn stage(
    job: &Job,
    manifest_url: &str,
    client: &Client,
    download: &Path,
    staged: &Path,
    report: &mut dyn FnMut(Step) -> bool,
) -> Result<(), DownloadError> {
    step(report, Step::Preparing)?;
    let components = components(job)?;
    // A staged update from before is replaced, even if it was complete.
    // `from-files.json` stays: the settle sorts it out by the hashes.
    match fs::remove_dir_all(staged) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(storage(e)),
        _ => {}
    }
    fs::create_dir_all(download).map_err(storage)?;
    let archives: Vec<PathBuf> = components.iter().map(|c| download.join(archive_file(c))).collect();
    forget_other_downloads(download, &archives);

    // Space for the rest of the archives, all unpacked files and a margin.
    let have: Vec<u64> = archives
        .iter()
        .zip(&components)
        .map(|(path, c)| fs::metadata(path).map_or(0, |m| m.len()).min(c.archive.size))
        .collect();
    let total: u64 = components.iter().map(|c| c.archive.size).sum();
    let unpacked: u64 = components.iter().flat_map(|c| &c.files).map(|f| f.size).sum();
    let needed = total - have.iter().sum::<u64>() + unpacked + space_margin();
    let free = (job.free_space)(job.root).map_err(storage)?;
    if free < needed {
        return Err(DownloadError::NotEnoughSpace { needed, free });
    }

    let mut before = 0;
    for (c, path) in components.iter().zip(&archives) {
        let url = archive_url(manifest_url, &c.archive.url);
        let saved = client
            .save(&url, path, c.archive.size, &mut |length| report(Step::Downloading { done: before + length, total }));
        match saved {
            Ok(()) => {}
            Err(SaveError::Cancelled) => return Err(DownloadError::Cancelled),
            // `save` never stalls (only `save_chunked` asks before writing).
            Err(SaveError::Stalled) => return Err(DownloadError::Cancelled),
            Err(SaveError::Fetch(e)) => return Err(DownloadError::Network(e)),
            Err(SaveError::Io(e)) => return Err(storage(e)),
        }
        step(report, Step::Downloading { done: before + c.archive.size, total })?;
        if let Err(why) = check_archive(path, c) {
            let _ = fs::remove_file(path);
            return Err(why);
        }
        before += c.archive.size;
    }

    fs::create_dir_all(staged).map_err(storage)?;
    for (i, (c, path)) in components.iter().zip(&archives).enumerate() {
        step(report, Step::Unpacking { done: i, total: components.len() })?;
        let file = fs::File::open(path).map_err(storage)?;
        let mut cancelled = || !report(Step::Unpacking { done: i, total: components.len() });
        match stage::unpack(BufReader::new(file), c, &staged.join(&c.id), &mut cancelled) {
            Ok(()) => {}
            Err(StageError::Cancelled) => return Err(DownloadError::Cancelled),
            Err(StageError::Damaged(why)) => {
                // Signed and matching its hash, yet not what the manifest
                // lists: a broken release. Don't keep it.
                let _ = fs::remove_file(path);
                return Err(DownloadError::Damaged(why));
            }
            Err(StageError::Io(e)) => return Err(storage(e)),
        }
    }
    step(report, Step::Unpacking { done: components.len(), total: components.len() })?;

    step(report, Step::Finishing)?;
    job.record.write(staged).map_err(storage)
}

/// Stages from the files of an update on the device: required components
/// from the release zip, parts from their files. The files are only read,
/// and never trusted more than a scan did: the zip opens within the same
/// limits, each file is hashed against the signed manifest, and a part's
/// archive against its hash. Nothing is downloaded.
fn stage_files(
    job: &Job,
    files: &Files,
    staged: &Path,
    report: &mut dyn FnMut(Step) -> bool,
) -> Result<(), DownloadError> {
    step(report, Step::Preparing)?;
    let components = components(job)?;
    // The files must be the ones that were found.
    let unchanged = |file: &FileInfo| {
        let seen = fs::symlink_metadata(&file.path).ok().filter(|m| m.is_file());
        let mtime = seen.as_ref().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(UNIX_EPOCH).ok());
        seen.is_some_and(|m| m.len() == file.size) && mtime.map_or(0, |d| d.as_secs()) == file.mtime
    };
    let name = |file: &FileInfo| file.path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    // Read-only checks first: a staged update that was waiting survives
    // files that changed, went or are damaged, and too little space.
    let mut zip = match files.zip {
        Some(file) if unchanged(file) => {
            Some(verso_update::files::open_zip(&file.path).map_err(|_| DownloadError::FilesChanged)?)
        }
        Some(_) => return Err(DownloadError::FilesChanged),
        None => None,
    };
    for c in components.iter().filter(|c| !c.required) {
        match files.parts.iter().find(|p| p.id == c.id) {
            Some(part) if unchanged(&part.file) => {
                step(report, Step::Preparing)?;
                // A part that can't be read any more went or changed.
                check_archive(&part.file.path, c).map_err(|e| match e {
                    DownloadError::Damaged(_) => DownloadError::PartDamaged(name(&part.file)),
                    DownloadError::Storage(_) => DownloadError::FilesChanged,
                    other => other,
                })?;
            }
            _ => return Err(DownloadError::FilesChanged),
        }
    }
    // Nothing is copied before unpacking, so the archives' sizes don't count.
    let needed = components.iter().flat_map(|c| &c.files).map(|f| f.size).sum::<u64>() + space_margin();
    let free = (job.free_space)(job.root).map_err(storage)?;
    if free < needed {
        return Err(DownloadError::NotEnoughSpace { needed, free });
    }
    // From here the staging folder is ours: removed again on failure.
    let mut wrote = false;
    let mut replace = || -> Result<(), DownloadError> {
        // A staged update from before is replaced, even if it was complete.
        match fs::remove_dir_all(staged) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(storage(e)),
            _ => {}
        }
        fs::create_dir_all(staged).map_err(storage)?;
        for (i, c) in components.iter().enumerate() {
            step(report, Step::Unpacking { done: i, total: components.len() })?;
            let mut cancelled = || !report(Step::Unpacking { done: i, total: components.len() });
            let result = if c.required {
                let zip = zip.as_mut().ok_or(DownloadError::FilesChanged)?;
                stage::unpack_zip(zip, files.prefix, c, &staged.join(&c.id), &mut cancelled)
            } else {
                let part = files.parts.iter().find(|p| p.id == c.id).ok_or(DownloadError::FilesChanged)?;
                let file = fs::File::open(&part.file.path).map_err(|_| DownloadError::FilesChanged)?;
                // Hash and size matched above: a part that doesn't unpack is a broken release.
                match stage::unpack(BufReader::new(file), c, &staged.join(&c.id), &mut cancelled) {
                    Err(StageError::Damaged(why)) => return Err(DownloadError::Damaged(why)),
                    other => other,
                }
            };
            match result {
                Ok(()) => {}
                Err(StageError::Cancelled) => return Err(DownloadError::Cancelled),
                // A required file the signed manifest lists is missing from the
                // zip or doesn't match: the zip is what the reader can fix.
                Err(StageError::Damaged(why)) => {
                    let zip = files.zip.map(name).unwrap_or_default();
                    log::warn!("{zip}: {why}");
                    return Err(DownloadError::PartDamaged(zip));
                }
                Err(StageError::Io(e)) => return Err(storage(e)),
            }
        }
        step(report, Step::Unpacking { done: components.len(), total: components.len() })?;

        step(report, Step::Finishing)?;
        // Before staged.json: a record without a staged update is harmless
        // (nothing installs, so it is dropped), the other way round isn't.
        let used = files.zip.into_iter().chain(
            job.record.components.iter().filter_map(|c| files.parts.iter().find(|p| p.id == c.id).map(|p| &p.file)),
        );
        wrote = true;
        super::files::write_record(job.root, job.record, used).map_err(|e| DownloadError::Storage(format!("{e:#}")))?;
        job.record.write(staged).map_err(storage)
    };
    let result = replace();
    if result.is_err() {
        let _ = fs::remove_dir_all(staged);
        // Only a record this job began: an earlier update's stays for its settling.
        if wrote {
            super::files::forget_record(job.root);
        }
    }
    result
}

/// Stages a record with nothing to download (a module removal), replacing
/// any staged update.
pub(crate) fn stage_plan(root: &Path, record: &Staged) -> Result<(), DownloadError> {
    let staged = root.join(STAGED_DIR);
    match fs::remove_dir_all(&staged) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(storage(e)),
        _ => {}
    }
    fs::create_dir_all(&staged).map_err(storage)?;
    record.write(&staged).map_err(|e| {
        let _ = fs::remove_dir_all(&staged);
        storage(e)
    })
}

/// Reports a step; an error when the person cancelled.
fn step(report: &mut dyn FnMut(Step) -> bool, s: Step) -> Result<(), DownloadError> {
    if report(s) { Ok(()) } else { Err(DownloadError::Cancelled) }
}

/// The local name of a component's archive: its hash, so a part left from
/// another release is never continued.
fn archive_file(c: &Component) -> String {
    format!("{}.tar.gz", c.archive.sha256)
}

/// Removes everything in the download folder except `keep`.
pub(crate) fn forget_other_downloads(dir: &Path, keep: &[PathBuf]) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if !keep.contains(&path) {
            let removed = if path.is_dir() { fs::remove_dir_all(&path) } else { fs::remove_file(&path) };
            if let Err(e) = removed {
                log::warn!("removing {}: {e}", path.display());
            }
        }
    }
}

/// Checks a downloaded archive's size and hash against the manifest.
fn check_archive(path: &Path, c: &Component) -> Result<(), DownloadError> {
    use sha2::{Digest, Sha256};
    // 64 KiB reads: `io::copy` alone reads 8 KiB at a time.
    let mut file = io::BufReader::with_capacity(64 * 1024, fs::File::open(path).map_err(storage)?);
    let mut hasher = Sha256::new();
    let size = io::copy(&mut file, &mut hasher).map_err(storage)?;
    let hash: String = hasher.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if size != c.archive.size || hash != c.archive.sha256 {
        return Err(DownloadError::Damaged(format!("{}: the archive doesn't match the release", c.id)));
    }
    Ok(())
}

/// An archive's address: relative to the folder the manifest was requested
/// from (not where a redirect led), unless it is a full address.
pub fn archive_url(manifest_url: &str, archive: &str) -> String {
    if archive.contains("://") {
        return archive.to_owned();
    }
    let base = manifest_url.rfind('/').map_or(manifest_url, |i| &manifest_url[..=i]);
    format!("{base}{archive}")
}

/// Bytes an unprivileged writer can use on the filesystem holding `path`.
pub fn free_space(path: &Path) -> io::Result<u64> {
    use std::os::unix::ffi::OsStrExt;
    let path = std::ffi::CString::new(path.as_os_str().as_bytes()).map_err(io::Error::other)?;
    let mut stat: libc::statvfs = unsafe { std::mem::zeroed() };
    // SAFETY: `path` is a valid C string and `stat` a writable statvfs.
    if unsafe { libc::statvfs(path.as_ptr(), &mut stat) } != 0 {
        return Err(io::Error::last_os_error());
    }
    // The field types differ between targets (u32 on 32-bit ARM).
    #[allow(clippy::unnecessary_cast)]
    Ok(stat.f_bavail as u64 * stat.f_frsize as u64)
}

/// Free and total bytes on the filesystem holding `path`, for the About
/// page. `free` matches [`free_space`]: what an unprivileged writer can use,
/// which is less than the unused total because of the reserved blocks.
/// Walks up to the nearest existing ancestor, so a folder Verso has not
/// created yet still reports its filesystem rather than failing.
pub fn storage_space(path: &Path) -> io::Result<(u64, u64)> {
    use std::os::unix::ffi::OsStrExt;
    let mut probe = path;
    let target = loop {
        if probe.exists() {
            break probe;
        }
        match probe.parent() {
            Some(parent) => probe = parent,
            None => return Err(io::Error::new(io::ErrorKind::NotFound, "no existing ancestor")),
        }
    };
    let target = std::ffi::CString::new(target.as_os_str().as_bytes()).map_err(io::Error::other)?;
    let mut stat: libc::statvfs = unsafe { std::mem::zeroed() };
    // SAFETY: `target` is a valid C string and `stat` a writable statvfs.
    if unsafe { libc::statvfs(target.as_ptr(), &mut stat) } != 0 {
        return Err(io::Error::last_os_error());
    }
    // Cast each field before multiplying: they are u32 on 32-bit ARM, where
    // blocks * frsize overflows a Kindle-sized card otherwise.
    #[allow(clippy::unnecessary_cast)]
    let (free, total) = (stat.f_bavail as u64 * stat.f_frsize as u64, stat.f_blocks as u64 * stat.f_frsize as u64);
    Ok((free, total))
}

#[cfg(test)]
mod tests;
