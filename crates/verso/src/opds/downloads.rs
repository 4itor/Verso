//! Catalogue book downloads: the `verso-opds-download` thread and
//! `catalog-downloads.json`.
//!
//! One job runs at a time from a queue, as dictionary downloads do; the
//! UI only queues [`Download`]s and reads [`Status`] (with its
//! `revision` and the catalogue-entry → library-book map). A download
//! streams into [`intake`]'s part file through the catalogue client
//! (following redirects and answering the login challenge), is checked
//! the way the library scanner reads it (header sniff, then the
//! format's metadata reader) and renamed to its final name without
//! overwriting, then enters the library through the shared worker —
//! or stays on disk for the next scan when no worker is running, or
//! when live data was edited while it streamed. Any failure deletes
//! the part; there is no resume.
//!
//! This service is the sole owner of `catalog-downloads.json`: it maps
//! `{ catalog id: { entry id: book id } }` for the most recent
//! [`RECORDS_LIMIT`] downloads, and [`Downloads::prune_catalog`] drops a
//! removed catalogue's entries. Downloads take no awake guard and hold
//! Wi-Fi only through `reach` for the transfer itself.
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, Weak, mpsc};
use std::time::Instant;

use super::client::{CatalogueClient, ClientError, content_disposition_filename, log_host, save_url_chunked};
use super::feed::{Acquisition, Entry};
use crate::library::format::BookFormat;
use crate::library::{LibraryIndex, intake};
use crate::lock::MutexExt;
use crate::net::{FetchError, SaveError};
use crate::platform::Waker;
use crate::platform::wifi::Hold;
use crate::store::{Store, atomic_bytes, set_aside};
use crate::update::CheckError;
use crate::update::download::Pacer;

/// The most entry → book records kept (and pruned to, oldest first).
pub(crate) const RECORDS_LIMIT: usize = 2000;
/// `catalog-downloads.json` is at most this large when read; a larger
/// file was not written by this service's limits and is set aside.
const RECORDS_MAX_BYTES: u64 = 4 * 1024 * 1024;
/// No download is saved past this, whatever its format allows.
const HARD_CAP: u64 = 2 * 1024 * 1024 * 1024;
/// The file name: `<Title> - <Author>.<ext>`, shortened to this many
/// bytes (intake's own limit, mirrored here so the fit happens before
/// `sanitize_book_name`, which refuses rather than fixes).
const MAX_NAME_BYTES: usize = 235;
const FILE: &str = "catalog-downloads.json";

/// One catalogue entry's file: what the sheet hands the service (the
/// catalogue it came from, the entry's id for the record, and the
/// acquisition chosen). The acquisition's href is absolute; its format
/// comes from the feed's MIME type, or the href's extension.
#[derive(Clone, PartialEq, Eq)]
pub struct Download {
    pub catalog: String,
    pub entry: String,
    pub title: String,
    pub authors: Vec<String>,
    pub acquisition: Acquisition,
}

impl Download {
    /// The job for one file of `entry` in catalogue `catalog_id`.
    #[allow(dead_code)] // the book sheet (Phase 10)
    pub fn from_entry(catalog_id: &str, entry: &Entry, acquisition: &Acquisition) -> Self {
        Self {
            catalog: catalog_id.to_owned(),
            entry: entry.id.clone(),
            title: entry.title.clone(),
            authors: entry.authors.clone(),
            acquisition: acquisition.clone(),
        }
    }

    pub fn key(&self) -> Key {
        Key { catalog: self.catalog.clone(), entry: self.entry.clone() }
    }
}

/// A catalogue entry's identity: its catalogue and its entry id there.
/// The key of the entry → book map and of failures.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Key {
    pub catalog: String,
    pub entry: String,
}

/// One queued download's identity, unique per [`Downloads::download`]
/// call. A cancel removes the queued job itself, so a retry queued
/// afterwards — same entry, another format — can never be stolen by the
/// old job still sitting in the thread's channel. Equality is the id
/// only: two jobs for one entry are never equal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct JobId(u64);

/// A job waiting its turn: its identity and what to download.
#[derive(Clone)]
struct QueuedJob {
    id: JobId,
    job: Download,
}

/// Why a download didn't finish. `Debug` and [`kind`](Self::kind) name
/// the kind only, never a wrapped error's text: a fetch error can carry
/// a catalogue URL (with a Kavita key or a search query in it).
#[derive(Clone, PartialEq, Eq)]
pub enum DownloadError {
    /// Getting on the network failed (Wi-Fi off and manual, not yet
    /// connected, or no connection in Automatic mode).
    Network(CheckError),
    /// A second `401`: the username or password is wrong.
    Login,
    /// The server refused (`403`).
    Forbidden,
    /// The address has no such book (`404`).
    NotFound,
    /// Any other HTTP status.
    Status(u16),
    /// The transfer itself failed (the server went away mid-book, …).
    Fetch(FetchError),
    /// The book is over its format's cap, or the 2 GiB hard cap —
    /// stated up front when the server says the length, mid-stream
    /// otherwise.
    TooLarge,
    /// The storage has no room beside the shared reserve, which an
    /// upload may be holding.
    SpaceFull,
    /// The bytes aren't the book the acquisition claims (intake's
    /// sniff or metadata reader, with the reader's wording).
    Invalid(String),
    /// Reading or writing the storage failed.
    Io(String),
    /// Live data was edited through the web app; the download refuses
    /// before starting (saving over the edit is what Restart avoids).
    LiveDataEdited,
    /// A text file the Text files rule would hide, with why.
    HiddenText(String),
    /// Neither the feed nor the href names a format Verso reads.
    UnsupportedFormat,
    /// The catalogue is no longer saved (removed since the feed was
    /// browsed).
    UnknownCatalog,
    Cancelled,
}

impl std::fmt::Debug for DownloadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.kind())
    }
}

impl DownloadError {
    /// For the log: the kind only, never a URL (see the enum's comment).
    /// `Invalid` and `HiddenText` carry intake's and the Text files
    /// rule's own fixed wording, which is safe to quote.
    pub fn kind(&self) -> String {
        match self {
            DownloadError::Network(CheckError::WifiOff) => "wifi off".into(),
            DownloadError::Network(CheckError::NotConnected) => "not connected".into(),
            DownloadError::Network(CheckError::NoConnection) => "no connection".into(),
            DownloadError::Network(_) => "unreachable".into(),
            DownloadError::Login => "login refused".into(),
            DownloadError::Forbidden => "403".into(),
            DownloadError::NotFound => "404".into(),
            DownloadError::Status(code) => code.to_string(),
            DownloadError::Fetch(e) => ClientError::Fetch(e.clone()).kind(),
            DownloadError::TooLarge => "too large".into(),
            DownloadError::SpaceFull => "not enough space".into(),
            DownloadError::Invalid(msg) | DownloadError::HiddenText(msg) => msg.clone(),
            DownloadError::Io(_) => "disk error".into(),
            DownloadError::LiveDataEdited => "live data edited".into(),
            DownloadError::UnsupportedFormat => "unsupported format".into(),
            DownloadError::UnknownCatalog => "catalogue gone".into(),
            DownloadError::Cancelled => "cancelled".into(),
        }
    }
}

fn from_intake(e: intake::Error) -> DownloadError {
    match e {
        intake::Error::SpaceFull => DownloadError::SpaceFull,
        intake::Error::SpaceUnreadable(e) => DownloadError::Io(format!("could not check free space: {e}")),
        intake::Error::Invalid(msg) | intake::Error::Name(msg) => DownloadError::Invalid(msg.to_owned()),
        intake::Error::Metadata(e) => DownloadError::Invalid(format!("{e:#}")),
        intake::Error::Io { context, error } => DownloadError::Io(format!("{context}: {error}")),
        other => DownloadError::Io(other.to_string()),
    }
}

fn from_client(e: ClientError) -> DownloadError {
    match e {
        ClientError::Login => DownloadError::Login,
        ClientError::Forbidden => DownloadError::Forbidden,
        ClientError::NotFound => DownloadError::NotFound,
        ClientError::Status(code) => DownloadError::Status(code),
        ClientError::Fetch(e) => DownloadError::Fetch(e),
        ClientError::Save(SaveError::Cancelled) => DownloadError::Cancelled,
        // The chunk check stopped the save: no room beside the reserve
        // (its `stalled` flag distinguishes a cancel from a full storage).
        ClientError::Save(SaveError::Stalled) => DownloadError::SpaceFull,
        ClientError::Save(SaveError::Fetch(FetchError::TooLarge(_))) => DownloadError::TooLarge,
        ClientError::Save(SaveError::Fetch(e)) => DownloadError::Fetch(e),
        ClientError::Save(SaveError::Io(e)) => DownloadError::Io(e.to_string()),
    }
}

fn io_string(e: io::Error) -> DownloadError {
    DownloadError::Io(e.to_string())
}

/// What the download thread is doing for a job.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    /// Folder, checks and Wi-Fi.
    Preparing,
    /// Bytes saved so far, of the stated length (or the cap).
    Downloading { done: u64, total: u64 },
    /// Sniff, metadata and adding to the library.
    Finishing,
}

/// What the catalogue page and book sheet show.
#[derive(Clone, Debug, Default)]
pub struct Status {
    /// The job running now, and how far it got.
    pub working: Option<(Key, Step)>,
    /// Jobs waiting their turn, in order.
    pub queued: Vec<Key>,
    /// The last failure of each entry, until it's tried again.
    pub failed: Vec<(Key, DownloadError)>,
    /// Catalogue entry → library book id, for finished downloads.
    pub books: HashMap<Key, String>,
    /// Changes whenever anything above does.
    pub revision: u64,
}

impl Status {
    /// The library book `entry` of `catalog` downloaded to, if recorded.
    pub fn book(&self, catalog: &str, entry: &str) -> Option<&str> {
        self.books.get(&Key { catalog: catalog.to_owned(), entry: entry.to_owned() }).map(String::as_str)
    }
}

/// Gets on the network, unless cancelled: `Device::reach`, as dictionary
/// downloads do (in Automatic Wi-Fi mode it holds Wi-Fi on for the
/// transfer; the hold drops with the job).
pub(crate) type Reach = dyn Fn(&dyn Fn() -> bool) -> Result<Option<Hold>, CheckError> + Send + Sync;

/// What downloads ask of the device; tests replace it.
pub(crate) struct Device {
    pub reach: Box<Reach>,
}

/// `catalog-downloads.json` as kept in memory: the records newest last,
/// so the cap drops from the front.
#[derive(Default)]
struct Records {
    order: Vec<Key>,
    books: HashMap<Key, String>,
}

impl Records {
    fn record(&mut self, key: &Key, book: &str) {
        self.order.retain(|k| k != key);
        self.order.push(key.clone());
        self.books.insert(key.clone(), book.to_owned());
        while self.order.len() > RECORDS_LIMIT {
            let oldest = self.order.remove(0);
            self.books.remove(&oldest);
        }
    }

    /// Drops a catalogue's records; whether any went.
    fn prune(&mut self, catalog: &str) -> bool {
        let before = self.order.len();
        self.order.retain(|k| k.catalog != catalog);
        if self.order.len() == before {
            return false;
        }
        self.books.retain(|k, _| k.catalog == catalog || true);
        self.books.retain(|k, _| self.order.contains(k));
        true
    }

    /// The records as the file holds them: catalog → entry → book.
    fn snapshot(&self) -> BTreeMap<String, BTreeMap<String, String>> {
        let mut out: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
        for key in &self.order {
            if let Some(book) = self.books.get(key) {
                out.entry(key.catalog.clone()).or_default().insert(key.entry.clone(), book.clone());
            }
        }
        out
    }
}

struct State {
    status: Status,
    records: Records,
    /// The records file was read.
    loaded: bool,
    waker: Option<Waker>,
    /// Paces the running job's progress.
    pacer: Pacer,
    /// Jobs waiting their turn, in order. The queue itself (not the
    /// thread's channel) is what cancel removes from.
    queue: VecDeque<QueuedJob>,
    /// The next [`JobId`]; hands out identities monotonic per queueing.
    next_job: u64,
}

/// Book downloads from catalogues, shared by the catalogue page and the
/// book sheet. One job runs at a time on `verso-opds-download`; the
/// others wait in order.
pub struct Downloads {
    store: Store,
    device: Device,
    /// Set by Cancel for the running job.
    cancel: AtomicBool,
    state: Mutex<State>,
    #[allow(dead_code)] // written by `queue`; held to keep the thread's channel open
    jobs: Mutex<Option<mpsc::Sender<QueuedJob>>>,
    /// Serializes `catalog-downloads.json` snapshots and writes, so a
    /// prune racing a finished download never writes a stale file over
    /// a newer one.
    records_write: Mutex<()>,
}

impl Downloads {
    #[allow(dead_code)] // reached through `Store::catalog_downloads` (Phase 10)
    pub fn new(store: &Store) -> Arc<Self> {
        let updates = store.updates();
        let device =
            Device { reach: Box::new(move |cancelled| updates.reach_network("a catalogue download", cancelled)) };
        Arc::new(Self::with(store.clone(), device))
    }

    pub(crate) fn with(store: Store, device: Device) -> Self {
        Self {
            store,
            device,
            cancel: AtomicBool::new(false),
            state: Mutex::new(State {
                status: Status::default(),
                records: Records::default(),
                loaded: false,
                waker: None,
                pacer: Pacer::default(),
                queue: VecDeque::new(),
                next_job: 1,
            }),
            jobs: Mutex::new(None),
            records_write: Mutex::new(()),
        }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock_unpoisoned()
    }

    pub fn status(&self) -> Status {
        self.lock().status.clone()
    }

    #[allow(dead_code)] // the catalogue page and sheet (Phase 10)
    pub fn revision(&self) -> u64 {
        self.lock().status.revision
    }

    /// Downloads `job`'s book in the background, unless it's already
    /// queued or running.
    #[allow(dead_code)] // the book sheet (Phase 10)
    pub fn download(self: &Arc<Self>, job: Download, waker: &Waker) {
        if let Some(queued) = self.enqueue(job) {
            self.queue(queued, waker);
        }
    }

    /// Stops `key`'s job: a queued one is removed from the queue itself
    /// and never starts, a running one stops at its next chunk (its part
    /// file is deleted). Its failure entry goes with it.
    pub fn cancel(&self, key: &Key) {
        let mut state = self.lock();
        state.queue.retain(|q| q.job.key() != *key);
        state.status.queued.retain(|q| q != key);
        state.status.failed.retain(|(f, _)| f != key);
        if state.status.working.as_ref().is_some_and(|(working, _)| working == key) {
            self.cancel.store(true, Ordering::Relaxed);
        }
        state.status.revision += 1;
    }

    /// Adds `job` to the queue unless its entry is already queued or
    /// running, clearing its last failure, and hands back the queued job
    /// (with its identity) to send to the thread.
    fn enqueue(&self, job: Download) -> Option<QueuedJob> {
        let key = job.key();
        let mut state = self.lock();
        if state.queue.iter().any(|q| q.job.key() == key)
            || state.status.working.as_ref().is_some_and(|(w, _)| w == &key)
        {
            return None;
        }
        let id = JobId(state.next_job);
        state.next_job = state.next_job.saturating_add(1).max(1);
        let queued = QueuedJob { id, job };
        state.queue.push_back(queued.clone());
        state.status.queued.push(key.clone());
        state.status.failed.retain(|(f, _)| f != &key);
        state.status.revision += 1;
        Some(queued)
    }

    /// Sends a job to the thread, starting it on first use. It holds only
    /// a weak reference, and ends when `Downloads` is dropped.
    #[allow(dead_code)] // reached through `download` (Phase 10)
    fn queue(self: &Arc<Self>, queued: QueuedJob, waker: &Waker) {
        self.lock().waker = Some(waker.clone());
        let mut jobs = self.jobs.lock_unpoisoned();
        if jobs.is_none() {
            let (tx, rx) = mpsc::channel::<QueuedJob>();
            let this = Arc::downgrade(self);
            let spawned = std::thread::Builder::new().name("verso-opds-download".into()).spawn(move || {
                for queued in rx {
                    let Some(this) = Weak::upgrade(&this) else { break };
                    this.run(&queued);
                }
            });
            match spawned {
                Ok(_) => *jobs = Some(tx),
                Err(e) => {
                    log::error!("starting catalogue downloads: {e}");
                    // Undo what asking for the job set, or it would block
                    // every later try this session.
                    drop(jobs);
                    let key = queued.job.key();
                    let mut state = self.lock();
                    state.queue.retain(|q| q.id != queued.id);
                    state.status.queued.retain(|q| q != &key);
                    state.status.failed.push((key, DownloadError::Io("could not start the download thread".into())));
                    state.status.revision += 1;
                    return self.wake(state);
                }
            }
        }
        if let Some(tx) = jobs.as_ref() {
            let _ = tx.send(queued);
        }
    }

    fn wake(&self, state: MutexGuard<'_, State>) {
        let waker = state.waker.clone();
        drop(state);
        if let Some(waker) = waker {
            waker.wake();
        }
    }

    /// Runs one job on this thread and publishes how it ended. A job
    /// cancelled while queued was removed from the queue, so the copy
    /// still sitting in the channel is skipped here by identity — a
    /// retry queued since (same entry, another format) is never stolen.
    fn run(&self, queued: &QueuedJob) {
        self.load();
        let job = &queued.job;
        let key = job.key();
        {
            let mut state = self.lock();
            let Some(at) = state.queue.iter().position(|q| q.id == queued.id) else { return };
            state.queue.remove(at);
            state.status.queued.retain(|q| q != &key);
            state.status.working = Some((key.clone(), Step::Preparing));
            state.status.revision += 1;
            self.cancel.store(false, Ordering::Relaxed);
            self.wake(state);
        }
        let started = Instant::now();
        let result = self.download_one(job);
        match &result {
            Ok(()) => log::info!("catalogue download: done in {:?}", started.elapsed()),
            Err(e) => log::info!("catalogue download: stopped after {:?}: {}", started.elapsed(), e.kind()),
        }
        let mut state = self.lock();
        state.status.working = None;
        if let Err(e) = result
            && e != DownloadError::Cancelled
        {
            state.status.failed.retain(|(f, _)| f != &key);
            state.status.failed.push((key, e));
        }
        state.status.revision += 1;
        self.cancel.store(false, Ordering::Relaxed);
        self.wake(state);
    }

    /// One download, on this thread: the checks, the transfer into
    /// intake's part file, the intake finish, and the record.
    fn download_one(&self, job: &Download) -> Result<(), DownloadError> {
        let key = job.key();
        if self.cancel.load(Ordering::Relaxed) {
            return Err(DownloadError::Cancelled);
        }
        // Refused before anything starts: adding the book would save the
        // library index over the web app's edit (uploads refuse too).
        if self.store.live_data_edited() {
            return Err(DownloadError::LiveDataEdited);
        }
        let catalog =
            self.store.catalogs().into_iter().find(|c| c.id == job.catalog).ok_or(DownloadError::UnknownCatalog)?;
        let format = resolve_format(job).ok_or(DownloadError::UnsupportedFormat)?;
        let planned = build_name(job, format, href_server_name(&job.acquisition.href))?;
        let cap = format_cap(format, &planned);
        if let Some(len) = job.acquisition.length
            && len > cap
        {
            return Err(DownloadError::TooLarge);
        }
        // A TXT the Text files rule would hide is refused now, with the
        // upload's wording. With no stated length the size check waits
        // for the finished file (below); the name check stands either way.
        if format == BookFormat::Text {
            let size = job.acquisition.length.unwrap_or(u64::MAX);
            intake::text_shown(&self.store.settings().text_files(), &planned, size)
                .map_err(DownloadError::HiddenText)?;
        }
        let dir = self.destination()?;
        let cancelled = || self.cancel.load(Ordering::Relaxed);
        let _hold = (self.device.reach)(&cancelled).map_err(DownloadError::Network)?;
        log::info!("catalogue download at {}", log_host(&catalog.url));

        // The shared reservation: with a stated length it holds the whole
        // book against uploads. Each chunk then reserves the rest of its
        // room before it is written (below) — a server that underreports
        // the length, or an unknown one, spends only what the shared
        // reserve allows, never past it.
        let reserved = std::rc::Rc::new(std::cell::RefCell::new(
            self.store.space().reserve(&dir, job.acquisition.length.unwrap_or(0)).map_err(from_intake)?,
        ));
        intake::sweep_stale_parts(&dir);
        let mut part = intake::create_part(&dir, intake::UPLOAD_PART).map_err(|e| DownloadError::Io(e.to_string()))?;
        // The catalogue's shared login, learned by fetches and downloads
        // alike (the plan's one `Auth` per catalogue).
        let client = CatalogueClient::for_downloads(&catalog.url, self.store.catalog_auth(&catalog));
        // Progress never exceeds the stated total, so the pacer (which
        // wakes at `done >= total`) cannot storm when a server sends more
        // than it declared; past it the shown total is the cap.
        let total = job.acquisition.length.unwrap_or(cap).min(cap);
        let space = self.store.space();
        // One tracker behind a pointer: the chunk check reads it (how
        // much is written, how much is held) and the progress callback
        // advances it, in that order, for every chunk.
        let seen = std::cell::Cell::new(0u64);
        let mut hasher = intake::Hasher::new();
        let mut stalled = false;
        let mut refused_cancel = false;
        let saved = save_url_chunked(
            &client,
            &job.acquisition.href,
            part.path(),
            cap,
            &mut |bytes, done| {
                if self.cancel.load(Ordering::Relaxed) {
                    refused_cancel = true;
                    return false;
                }
                // Reserve this chunk's room before it reaches storage:
                // past the stated length `reserved` holds nothing, so the
                // shared reserve alone decides.
                let ahead = (done - seen.get()).saturating_sub(reserved.borrow().pending());
                if ahead > 0 && space.reserve(&dir, ahead).is_err() {
                    stalled = true;
                    return false;
                }
                hasher.update(bytes);
                true
            },
            &mut |done| {
                if done > seen.get() {
                    reserved.borrow_mut().wrote(done - seen.get());
                    seen.set(done);
                }
                self.step(&key, Step::Downloading { done: done.min(total), total }).is_ok()
            },
        );
        if stalled && !refused_cancel && !self.cancel.load(Ordering::Relaxed) {
            return Err(DownloadError::SpaceFull);
        }
        if refused_cancel {
            return Err(DownloadError::Cancelled);
        }
        let answer = saved.map_err(from_client)?;
        if self.cancel.load(Ordering::Relaxed) || !part.cancelled_before_rename() {
            return Err(DownloadError::Cancelled);
        }
        self.step(&key, Step::Finishing)?;
        part.sync().map_err(|e| DownloadError::Io(format!("Couldn't finish writing the book: {e}")))?;

        let name = build_name(job, format, server_name(&answer, &job.acquisition.href))?;
        if format == BookFormat::Text {
            intake::text_shown(&self.store.settings().text_files(), &name, seen.get())
                .map_err(DownloadError::HiddenText)?;
        }
        if self.cancel.load(Ordering::Relaxed) || !part.cancelled_before_rename() {
            return Err(DownloadError::Cancelled);
        }
        // Intake's sniff has the last word on the bytes, then its
        // metadata reader — the same checks an upload gets. A failure
        // here drops the part with the handler's scope.
        let first = read_head(part.path())?;
        intake::sniff(format, &name, &first).map_err(from_intake)?;
        let metadata = intake::read_book_metadata(part.path(), format).map_err(from_intake)?;
        if self.cancel.load(Ordering::Relaxed) || !part.cancelled_before_rename() {
            return Err(DownloadError::Cancelled);
        }
        // The fingerprint was hashed as the chunks streamed in.
        let fingerprint = hasher.finish();
        let target = intake::finish_book_part(&mut part, &dir, &name).map_err(|e| DownloadError::Io(e.to_string()))?;
        // Past the rename the book is on storage either way. Live data
        // edited while it streamed (so adding it would save over the
        // edit) and a stopped library worker both leave the file for
        // the next scan, unrecorded.
        if self.store.live_data_edited() {
            log::info!("catalogue download: {} stays for the next scan (live data edited)", target.display());
            return Ok(());
        }
        let book = intake::library_book(&target, metadata, fingerprint).map_err(from_intake)?;
        match intake::add_book(&self.store, book) {
            Ok(book) => {
                if !book.id.is_empty() {
                    self.record(&key, &book.id);
                }
            }
            Err(intake::Error::WorkerStopped) => {
                log::info!("catalogue download: {} stays for the next scan (no library worker)", target.display());
            }
            Err(e) => return Err(from_intake(e)),
        }
        Ok(())
    }

    /// Reports a step; an error when the job was cancelled. Download
    /// progress is paced by [`Pacer`].
    fn step(&self, key: &Key, step: Step) -> Result<(), DownloadError> {
        if self.cancel.load(Ordering::Relaxed) {
            return Err(DownloadError::Cancelled);
        }
        let mut state = self.lock();
        let progress = match step {
            Step::Downloading { done, total } => Some((done, total)),
            _ => None,
        };
        let shown = matches!(&state.status.working, Some((w, s)) if w == key && *s == step);
        if state.pacer.due(progress, Instant::now()) && !shown {
            state.status.working = Some((key.clone(), step));
            state.status.revision += 1;
            self.wake(state);
        }
        Ok(())
    }

    /// Where downloads go: the saved `catalog_folder` while it is still
    /// a folder inside a library root, else the web app's default rule
    /// (the root with the most books).
    fn destination(&self) -> Result<PathBuf, DownloadError> {
        let roots = self.store.library_folders();
        if let Some(chosen) = self.store.settings().catalog_folder.as_deref() {
            match intake::validate_destination(chosen.to_str().unwrap_or(""), &roots, intake::list_names) {
                Ok(dir) => return Ok(dir),
                Err(e) => log::info!("catalogue download: the saved folder is unusable ({e}), using the default"),
            }
        }
        let index = self
            .store
            .running_library_worker()
            .map_or_else(|| Arc::new(LibraryIndex::default()), |worker| worker.current());
        intake::default_folder(&index, &roots).ok_or_else(|| DownloadError::Io("no library folder".into()))
    }

    fn records_path(&self) -> PathBuf {
        self.store.root().join(FILE)
    }

    /// Reads the records file once, on this thread.
    fn load(&self) {
        {
            if self.lock().loaded {
                return;
            }
        }
        let mut state = self.lock();
        if state.loaded {
            return;
        }
        self.load_locked(&mut state);
        state.loaded = true;
        state.status.revision += 1;
        self.wake(state);
    }

    /// [`Self::load`] with the state lock held.
    fn load_locked(&self, state: &mut State) {
        let loaded = load_records(&self.records_path());
        for (catalog, entries) in loaded {
            for (entry, book) in entries {
                let key = Key { catalog: catalog.clone(), entry };
                state.records.order.push(key.clone());
                state.records.books.insert(key, book);
            }
        }
        while state.records.order.len() > RECORDS_LIMIT {
            let oldest = state.records.order.remove(0);
            state.records.books.remove(&oldest);
        }
        state.status.books = state.records.books.clone();
    }

    /// Records a finished download and saves the records file.
    fn record(&self, key: &Key, book_id: &str) {
        {
            let mut state = self.lock();
            state.records.record(key, book_id);
            state.status.books = state.records.books.clone();
            state.status.revision += 1;
        }
        self.persist_records();
    }

    /// Drops a removed catalogue's records and saves the file.
    pub fn prune_catalog(&self, catalog_id: &str) {
        let changed = {
            let mut state = self.lock();
            if !state.loaded {
                self.load_locked(&mut state);
                state.loaded = true;
            }
            let changed = state.records.prune(catalog_id);
            if changed {
                state.status.books = state.records.books.clone();
            }
            changed
        };
        if changed {
            self.persist_records();
            let mut state = self.lock();
            state.status.revision += 1;
            self.wake(state);
        }
    }

    /// Writes the current records snapshot, serialized with other
    /// records writers (a prune racing a finished download).
    fn persist_records(&self) {
        let _writing = self.records_write.lock_unpoisoned();
        let snapshot = self.lock().records.snapshot();
        let Ok(bytes) = serde_json::to_vec(&snapshot) else { return };
        if let Err(e) = atomic_bytes(&self.records_path(), &bytes) {
            log::warn!("catalogue downloads: saving the records: {e}");
        }
    }
}

/// Reads `catalog-downloads.json`: `{ catalog id: { entry id: book id } }`.
/// A missing file is empty; a broken or oversized one is set aside as
/// `.bad` and reads empty (its parse error is never logged: an entry id
/// can quote a server URL).
fn load_records(path: &Path) -> BTreeMap<String, BTreeMap<String, String>> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return BTreeMap::new(),
        Err(e) => {
            log::warn!("catalogue downloads: reading {}: {e}", path.display());
            return BTreeMap::new();
        }
    };
    let mut bytes = Vec::new();
    if file.take(RECORDS_MAX_BYTES + 1).read_to_end(&mut bytes).is_err() || bytes.len() as u64 > RECORDS_MAX_BYTES {
        let _ = set_aside(path, &"catalogue downloads file too large");
        return BTreeMap::new();
    }
    match serde_json::from_slice::<BTreeMap<String, BTreeMap<String, String>>>(&bytes) {
        Ok(map) => map
            .into_iter()
            .map(|(catalog, entries)| {
                (
                    catalog,
                    entries
                        .into_iter()
                        .filter(|(entry, book)| !entry.is_empty() && !book.is_empty())
                        .collect::<BTreeMap<String, String>>(),
                )
            })
            .filter(|(catalog, entries)| !catalog.is_empty() && !entries.is_empty())
            .collect(),
        Err(_) => {
            let _ = set_aside(path, &"invalid catalogue downloads file");
            BTreeMap::new()
        }
    }
}

/// The format a download is saved as: the feed's, or the href
/// extension's when the feed gave none (an `octet-stream` link).
fn resolve_format(job: &Download) -> Option<BookFormat> {
    job.acquisition.format.or_else(|| {
        let path = job.acquisition.href.split(['?', '#']).next().unwrap_or("");
        BookFormat::from_path(Path::new(path))
    })
}

/// The cover name a title gives a book file: `<Title> - <Author>`, or
/// the server's own file name when the entry has no title (Gutenberg's
/// `pg1234-images-3.epub`). Slashes and control characters become
/// spaces, and the name is shortened to fit before
/// `sanitize_book_name`, which refuses rather than fixes.
fn build_name(job: &Download, format: BookFormat, server: Option<String>) -> Result<String, DownloadError> {
    let (stem, ext) = if !job.title.trim().is_empty() {
        let mut stem = job.title.clone();
        if !job.authors.is_empty() {
            stem.push_str(" - ");
            stem.push_str(&job.authors.join(", "));
        }
        // The compound subtype the acquisition URL carries (`.fb2.zip`,
        // `.fbz`, `.cbt`) stands; a conflicting one is the format's.
        (stem, match_extension(&job.acquisition.href, format).unwrap_or_else(|| format.extension().to_owned()))
    } else {
        match server {
            Some(name) => {
                let (stem, ext) = crate::library::format::split_name(&name);
                match BookFormat::from_path(Path::new(&name)) {
                    // Its own book extension stands (spelling included).
                    Some(_) => (stem.to_owned(), ext.unwrap_or_else(|| format.extension()).to_owned()),
                    None => (stem.to_owned(), format.extension().to_owned()),
                }
            }
            None => ("book".to_owned(), format.extension().to_owned()),
        }
    };
    let stem = clean_stem(&stem);
    let stem = if stem.is_empty() { "book" } else { &stem };
    let name = fit_name(stem, &ext);
    intake::sanitize_book_name(&name).map_err(|e| match e {
        intake::Error::Name(msg) | intake::Error::Invalid(msg) => DownloadError::Invalid(msg.to_owned()),
        other => from_intake(other),
    })
}

/// Slashes and control characters become spaces, whitespace collapses,
/// and trailing dots and spaces go (FAT drops them anyway).
fn clean_stem(raw: &str) -> String {
    let replaced: String = raw.chars().map(|c| if c == '/' || c == '\\' || c.is_control() { ' ' } else { c }).collect();
    crate::library::squash(&replaced).trim_end_matches(['.', ' ']).to_owned()
}

/// `stem.ext`, cut to [`MAX_NAME_BYTES`] at a character boundary.
fn fit_name(stem: &str, ext: &str) -> String {
    let budget = MAX_NAME_BYTES.saturating_sub(ext.len() + 1);
    let stem = super::feed::cap_bytes(stem, budget).trim_end_matches(['.', ' ']);
    format!("{stem}.{ext}")
}

/// The file name a `Content-Disposition` carries, else the href's last
/// path segment (percent-decoded).
fn server_name(answer: &crate::net::Answer, href: &str) -> Option<String> {
    answer
        .content_disposition
        .as_deref()
        .and_then(content_disposition_filename)
        .filter(|name| !name.trim().is_empty())
        .or_else(|| href_server_name(href))
}

/// The compound subtype the href's file name carries for `format`
/// (`.fb2.zip`, `.fbz`, `.cbt`), in its own spelling — so cap, sniff and
/// metadata see the extension the bytes came with. A subtype for another
/// format (a server extension conflicting with the acquisition's) is
/// none of this format's business.
fn match_extension(href: &str, format: BookFormat) -> Option<String> {
    let name = href_server_name(href)?;
    let (ext, matched) = (crate::library::format::split_name(&name).1, BookFormat::from_path(Path::new(&name))?);
    (matched == format).then(|| ext.unwrap_or_else(|| format.extension()).to_owned())
}

fn href_server_name(href: &str) -> Option<String> {
    let path = href.split(['?', '#']).next().unwrap_or(href);
    let last = path.rsplit('/').next().filter(|s| !s.is_empty())?;
    let decoded = percent_encoding::percent_decode_str(last).decode_utf8_lossy().into_owned();
    let name = decoded.trim();
    (!name.is_empty()).then(|| name.to_owned())
}

/// The most bytes a download of `format` (saved as `name`) may hold:
/// the format's own cap (Markdown's and plain FB2/TXT's, as uploads
/// apply), bounded by the hard cap.
fn format_cap(format: BookFormat, name: &str) -> u64 {
    let cap = match format {
        BookFormat::Markdown => crate::markdown::MAX_BYTES as u64,
        BookFormat::Fb2 if !intake::is_zipped_fb2(name) => crate::library::fb2::XML_LIMIT,
        BookFormat::Text => crate::library::fb2::XML_LIMIT,
        _ => u64::MAX,
    };
    cap.min(HARD_CAP)
}

/// The head of the part file, for intake's sniff (64 KiB covers every
/// format's header check).
fn read_head(path: &Path) -> Result<Vec<u8>, DownloadError> {
    let file = File::open(path).map_err(io_string)?;
    let mut buf = Vec::new();
    file.take(64 * 1024).read_to_end(&mut buf).map_err(io_string)?;
    Ok(buf)
}

#[cfg(test)]
mod tests;
