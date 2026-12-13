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
//! This service is the sole owner of `catalog-downloads.json`: an
//! ordered list of `{ catalog id, entry id, book id }` records, oldest
//! first, for the most recent [`RECORDS_LIMIT`] downloads. The file
//! is read on this service's thread when a screen activates it (before
//! any download it runs),
//! filtered to the catalogues still saved; a catalogue removed through
//! `Store::update_catalogs` queues its records' pruning here, so a
//! download finishing afterwards cannot recreate them. Downloads take
//! no awake guard and hold Wi-Fi only through `reach` for the transfer
//! itself.
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, Weak, mpsc};
use std::time::Instant;

use super::client::{CatalogueClient, ClientError, content_disposition_filename, log_host, save_url_chunked};
use super::feed::{Access, Acquisition, Entry};
use crate::library::format::BookFormat;
use crate::library::{Book, LibraryIndex, intake};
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
/// Entry keys arrive already compacted past 256 bytes (see
/// `feed::stored_record_key`, applied in `Entry::record_id` and at
/// load), so writes stay far under this cap however long ids are.
const RECORDS_MAX_BYTES: u64 = 4 * 1024 * 1024;
/// No download is saved past this, whatever its format allows.
const HARD_CAP: u64 = 2 * 1024 * 1024 * 1024;
/// For a download of unknown length, the room held ahead of the bytes
/// arriving: one stride is reserved, `wrote()` as its chunks land, and
/// renewed when it no longer covers the next chunk (falling back to
/// reserving that chunk exactly when a whole stride will not fit), so
/// the free-space probe is not paid per chunk.
const SPACE_STRIDE: u64 = 1024 * 1024;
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
    pub fn from_entry(catalog_id: &str, entry: &Entry, acquisition: &Acquisition) -> Self {
        Self {
            catalog: catalog_id.to_owned(),
            // The stable record identity (see `Entry::record_id`): the
            // server id, or the fallback derived from the entry's own
            // link, so an id-less book never shares another's record.
            entry: entry.record_id(),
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
    /// Catalogue entry → library book id, for finished downloads: an
    /// `Arc` (empty until the records load), so reading the status
    /// never clones the map — a page holding this status looks entries
    /// up in it directly, and a finished download publishes a fresh
    /// map rather than mutating the one a screen is reading.
    pub books: Arc<HashMap<Key, String>>,
    /// Catalogue entry → the book its download added, for the downloads
    /// finished this session. The records file holds ids only, so a
    /// book recorded in an earlier session resolves through the
    /// library worker's published index instead; this map is what lets
    /// *Open* right after a download hand Books the very [`Book`]
    /// `add_book` returned, before Books has taken the worker's new
    /// snapshot. Same `Arc` publication as `books`; in memory only.
    pub downloaded: Arc<HashMap<Key, Book>>,
    /// Changes whenever anything above does.
    pub revision: u64,
}

impl Status {
    /// The library book `entry` of `catalog` downloaded to, if recorded.
    pub fn book(&self, catalog: &str, entry: &str) -> Option<&str> {
        self.books.get(&Key { catalog: catalog.to_owned(), entry: entry.to_owned() }).map(String::as_str)
    }

    /// The book `entry` of `catalog` downloaded to this session, if it
    /// finished here (see `downloaded`): the `Book` `add_book` returned.
    pub fn downloaded_book(&self, catalog: &str, entry: &str) -> Option<&Book> {
        self.downloaded.get(&Key { catalog: catalog.to_owned(), entry: entry.to_owned() })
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
/// so the cap drops from the front. `downloaded` holds this session's
/// books beside their records (in memory only: the file keeps ids).
#[derive(Default)]
struct Records {
    order: Vec<Key>,
    books: HashMap<Key, String>,
    downloaded: HashMap<Key, Book>,
}

impl Records {
    fn record(&mut self, key: &Key, book: &str) {
        self.order.retain(|k| k != key);
        self.order.push(key.clone());
        self.books.insert(key.clone(), book.to_owned());
        while self.order.len() > RECORDS_LIMIT {
            let oldest = self.order.remove(0);
            self.books.remove(&oldest);
            self.downloaded.remove(&oldest);
        }
    }

    /// Drops one entry's record (and any session book behind it);
    /// whether one went. The sheet asks for this when a recorded book
    /// turns out gone from the library, so the stale record stops
    /// hiding a retry: the entry reads un-downloaded again.
    fn forget(&mut self, key: &Key) -> bool {
        if self.books.remove(key).is_none() {
            return false;
        }
        self.order.retain(|k| k != key);
        self.downloaded.remove(key);
        true
    }

    /// Drops a catalogue's records; whether any went.
    fn prune(&mut self, catalog: &str) -> bool {
        let before = self.order.len();
        self.order.retain(|k| k.catalog != catalog);
        if self.order.len() == before {
            return false;
        }
        self.books.retain(|k, _| k.catalog != catalog);
        self.downloaded.retain(|k, _| k.catalog != catalog);
        true
    }

    /// The books map as [`Status::books`] shows it: a fresh `Arc` over
    /// the records, so a status read never clones the map itself.
    fn books_arc(&self) -> Arc<HashMap<Key, String>> {
        Arc::new(self.books.clone())
    }

    /// The session's downloaded books, pruned to the records still held
    /// (a record dropped by the cap or a catalogue's removal takes its
    /// book with it).
    fn downloaded_arc(&self) -> Arc<HashMap<Key, Book>> {
        Arc::new(
            self.downloaded
                .iter()
                .filter(|(key, _)| self.books.contains_key(*key))
                .map(|(key, book)| (key.clone(), book.clone()))
                .collect(),
        )
    }

    /// The records as the file holds them: an ordered list, oldest
    /// record first, each `(catalog, entry, book)`. Keys are already
    /// in their stored form (`Entry::record_id` compacts long ones,
    /// and the load normalizes old raw keys), so the snapshot is the
    /// order as-is — the order is what the cap evicts by after a
    /// restart, so the file must carry it (a map's sorted keys would
    /// evict by catalogue and entry name instead of age).
    fn snapshot(&self) -> Vec<(String, String, String)> {
        let mut out = Vec::with_capacity(self.order.len());
        for key in &self.order {
            if let Some(book) = self.books.get(key) {
                out.push((key.catalog.clone(), key.entry.clone(), book.clone()));
            }
        }
        debug_assert!(out.len() <= RECORDS_LIMIT, "records are capped before they are written");
        out
    }
}

struct State {
    status: Status,
    records: Records,
    /// The records file was read (on this service's thread).
    loaded: bool,
    /// The records file is there but couldn't be read (a permission or
    /// read error, not a broken file): this session keeps its records
    /// in memory only and never writes the file, which would replace
    /// every record in it with this session's.
    unreadable: bool,
    /// A records load waits its turn on the download thread: queued by
    /// [`Downloads::activate`], or by a prune that raced one, ahead of
    /// the first job it runs. One request coalesces the rest.
    loading: bool,
    /// Catalogues removed after the records were read, whose records
    /// this thread still has to drop (in removal order): a download
    /// that finishes first records under its key, and the prune that
    /// follows drops it with the catalogue's other records. A download
    /// claimed after its prune is refused before it starts.
    pending_prune: VecDeque<String>,
    /// Entries whose recorded book is gone, asked to be forgotten
    /// before the records have loaded: the load drops them with the
    /// catalogue prunes above, so a stale record never resurrects.
    pending_forget: Vec<Key>,
    waker: Option<Waker>,
    /// Paces the running job's progress.
    pacer: Pacer,
    /// Jobs waiting their turn, in order. The queue itself (not the
    /// thread's channel) is what cancel removes from.
    queue: VecDeque<QueuedJob>,
    /// The next [`JobId`]; hands out identities monotonic per queueing.
    next_job: u64,
}

impl State {
    /// Publishes the records maps into the status (fresh `Arc`s, so a
    /// screen reading the previous status keeps it) and bumps the
    /// revision. The caller holds the state lock and sees to waking.
    fn publish_records(&mut self) {
        self.status.books = self.records.books_arc();
        self.status.downloaded = self.records.downloaded_arc();
        self.status.revision += 1;
    }
}

/// Book downloads from catalogues, shared by the catalogue page and the
/// book sheet. One job runs at a time on `verso-opds-download`; the
/// others wait in order.
pub struct Downloads {
    /// A clone with this service's own `OnceLock` stripped
    /// (`Store::catalog_context`), so the service never keeps the whole
    /// `Store` — and, through the shared lock, itself — alive: dropping
    /// the last outside `Arc` (and the lock's) drops the service.
    store: Store,
    device: Device,
    /// Set by Cancel for the running job.
    cancel: AtomicBool,
    state: Mutex<State>,
    #[allow(dead_code)] // written by `queue`; held to keep the thread's channel open
    jobs: Mutex<Option<mpsc::Sender<Work>>>,
    /// Serializes `catalog-downloads.json` snapshots and writes, so a
    /// prune racing a finished download never writes a stale file over
    /// a newer one. Only this service's thread takes it.
    records_write: Mutex<()>,
    /// Test-only: run between a chunk's space check and its write, so a
    /// test can take a competing reservation exactly there.
    #[cfg(test)]
    before_write: Mutex<Option<Arc<dyn Fn() + Send + Sync>>>,
}

/// What the download thread is asked to do, in order: the jobs a page
/// queued, and the [`Downloads::activate`] loads between them. One
/// thread runs them in channel order, so a load queued before a job is
/// finished before that job runs, and a catalogue prune queued by
/// `Store::update_catalogs` drops its records before a later download
/// for the entry could record afresh.
enum Work {
    Job(QueuedJob),
    Load,
    PruneCatalog(String),
    ForgetEntry(Key),
}

impl Downloads {
    pub fn new(store: &Store) -> Arc<Self> {
        let updates = store.updates();
        let device =
            Device { reach: Box::new(move |cancelled| updates.reach_network("a catalogue download", cancelled)) };
        Arc::new(Self::with(store.catalog_context(), device))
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
                unreadable: false,
                loading: false,
                pending_prune: VecDeque::new(),
                pending_forget: Vec::new(),
                waker: None,
                pacer: Pacer::default(),
                queue: VecDeque::new(),
                next_job: 1,
            }),
            jobs: Mutex::new(None),
            records_write: Mutex::new(()),
            #[cfg(test)]
            before_write: Mutex::new(None),
        }
    }

    /// Test-only: installs the hook run between each chunk's space
    /// check and its write.
    #[cfg(test)]
    pub(crate) fn set_before_write(&self, hook: Arc<dyn Fn() + Send + Sync>) {
        *self.before_write.lock_unpoisoned() = Some(hook);
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock_unpoisoned()
    }

    pub fn status(&self) -> Status {
        self.lock().status.clone()
    }

    pub fn revision(&self) -> u64 {
        self.lock().status.revision
    }

    /// Downloads `job`'s book in the background, unless it's already
    /// queued or running.
    pub fn download(self: &Arc<Self>, job: Download, waker: &Waker) {
        if let Some(queued) = self.enqueue(job) {
            self.queue(Work::Job(queued), waker);
        }
    }

    /// Starts the records load: the catalogue page and book sheet call
    /// this on activation, before any download, so [`Status::books`]
    /// fills in from `catalog-downloads.json` without the UI thread or
    /// a status lock ever reading the file. The load runs on this
    /// service's one thread, ahead of the first job it handles, and
    /// the page is woken when the map lands. Once loaded, this does
    /// nothing.
    pub fn activate(self: &Arc<Self>, waker: &Waker) {
        let queued = {
            let mut state = self.lock();
            state.waker = Some(waker.clone());
            if state.loaded || state.loading {
                false
            } else {
                state.loading = true;
                true
            }
        };
        if queued {
            self.queue(Work::Load, waker);
        }
    }

    /// Queues a removed catalogue's records for pruning on this
    /// service's thread, from `Store::update_catalogs` when a catalogue
    /// goes. Off-thread and lock-free past the state lock, so the UI
    /// thread never waits on the records file: a download still running
    /// for the catalogue records first and the queued prune drops it
    /// with the rest, in channel order; a job claimed after the prune
    /// is refused in `run_one` before it fetches. The channel is only
    /// used when the thread is already up — a record still to load
    /// waits in `pending_prune` and is filtered at load instead.
    pub(crate) fn forget_catalog(self: &Arc<Self>, catalog_id: &str) {
        let queued = {
            let mut state = self.lock();
            state.pending_prune.push_back(catalog_id.to_owned());
            // A load already queued is enough to carry the prune: the
            // load drains `pending_prune` after filtering. Only a
            // loaded service needs its own channel entry, and only if
            // its thread is up (a running download holds the upgrade,
            // so the sender exists whenever the thread does).
            state.loaded && self.jobs.lock_unpoisoned().is_some()
        };
        if queued {
            self.queue_work(Work::PruneCatalog(catalog_id.to_owned()));
        }
    }

    /// Forgets `key`'s record — the book it names is gone from the
    /// library, and the sheet found that out — so the entry reads
    /// un-downloaded again and a retry is not hidden behind the stale
    /// record. Queued on this service's thread like a catalogue prune:
    /// off the UI thread, past the state lock only, and the records
    /// file is rewritten there. A download already running for the
    /// entry records first and the queued forget drops it; a load
    /// still to run drops the record with the prunes it carries.
    pub fn forget_entry(self: &Arc<Self>, key: &Key) {
        let queued = {
            let mut state = self.lock();
            state.pending_forget.push(key.clone());
            // As in `forget_catalog`: a load already queued drops it.
            // Only a loaded service needs its own channel entry, and
            // the thread is up whenever the service has been activated.
            state.loaded && self.jobs.lock_unpoisoned().is_some()
        };
        if queued {
            self.queue_work(Work::ForgetEntry(key.clone()));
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

    /// Sends `work` to the download thread, starting it on first use,
    /// and stores `waker` as the page to wake. The thread holds only a
    /// weak reference, and ends when `Downloads` is dropped.
    fn queue(self: &Arc<Self>, work: Work, waker: &Waker) {
        self.lock().waker = Some(waker.clone());
        let _ = self.ensure_thread(work);
    }

    /// Sends to the running thread without a waker to store, for an item
    /// queued behind no page (`forget_catalog`); the thread is up
    /// whenever this matters, since the sender is only set once it is.
    /// A failed send (the thread gone) drops the item: the prune stays
    /// in `pending_prune` and a later load filters it.
    fn queue_work(&self, work: Work) {
        let jobs = self.jobs.lock_unpoisoned();
        if let Some(tx) = jobs.as_ref() {
            let _ = tx.send(work);
        }
    }

    /// Starts the download thread if it is not up and sends `work` to
    /// it. A thread that could not start fails the item it carried and
    /// leaves the service unstuck for a later try: a job is reported
    /// failed and dequeued, a load simply unqueued (the next activation
    /// retries, and no job can run without it, so nothing records
    /// first), a prune stays in `pending_prune` for the next load.
    fn ensure_thread(self: &Arc<Self>, work: Work) -> Result<(), ()> {
        let mut jobs = self.jobs.lock_unpoisoned();
        if jobs.is_none() {
            let (tx, rx) = mpsc::channel::<Work>();
            let this = Arc::downgrade(self);
            let spawned = std::thread::Builder::new().name("verso-opds-download".into()).spawn(move || {
                for work in rx {
                    let Some(this) = Weak::upgrade(&this) else { break };
                    // The records are read on this thread before the
                    // first job it handles: a queued `Load` is the
                    // normal path, and this covers a job or prune that
                    // arrived without an activation ahead of it.
                    this.load();
                    match work {
                        Work::Job(queued) => this.run(&queued),
                        Work::Load => {}
                        Work::PruneCatalog(catalog) => this.prune(&catalog),
                        Work::ForgetEntry(key) => this.forget(&key),
                    }
                }
            });
            match spawned {
                Ok(_) => *jobs = Some(tx),
                Err(e) => {
                    log::error!("starting catalogue downloads: {e}");
                    drop(jobs);
                    let mut state = self.lock();
                    state.loading = false;
                    if let Work::Job(queued) = &work {
                        let key = queued.job.key();
                        state.queue.retain(|q| q.id != queued.id);
                        state.status.queued.retain(|q| q != &key);
                        state
                            .status
                            .failed
                            .push((key, DownloadError::Io("could not start the download thread".into())));
                        state.status.revision += 1;
                    }
                    self.wake(state);
                    return Err(());
                }
            }
        }
        if let Some(tx) = jobs.as_ref() {
            let _ = tx.send(work);
        }
        Ok(())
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
    /// A job for a catalogue removed while it waited is refused at
    /// claim, so its record is never recreated (a job already running
    /// when the removal landed records, and the prune queued behind it
    /// drops the record again).
    fn run(&self, queued: &QueuedJob) {
        let job = &queued.job;
        let key = job.key();
        {
            let mut state = self.lock();
            let Some(at) = state.queue.iter().position(|q| q.id == queued.id) else { return };
            state.queue.remove(at);
            state.status.queued.retain(|q| q != &key);
            if state.pending_prune.iter().any(|c| c == &job.catalog) {
                state.status.failed.retain(|(f, _)| f != &key);
                state.status.failed.push((key, DownloadError::UnknownCatalog));
                state.status.revision += 1;
                self.wake(state);
                return;
            }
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
        // book against uploads. Past it each chunk then reserves the rest
        // of its room before it is written (below) — a server that
        // underreports the length spends only what the shared reserve
        // allows, never past it; an unknown length holds a stride instead
        // (see `SPACE_STRIDE`).
        let reserved = std::rc::Rc::new(std::cell::RefCell::new(
            self.store.space().reserve(&dir, job.acquisition.length.unwrap_or(0)).map_err(from_intake)?,
        ));
        intake::sweep_stale_parts(&dir);
        let mut part = intake::create_part(&dir, intake::UPLOAD_PART).map_err(|e| DownloadError::Io(e.to_string()))?;
        // The catalogue's shared login, learned by fetches and downloads
        // alike (the plan's one `Auth` per catalogue).
        let client = CatalogueClient::for_downloads(&catalog.url, self.store.catalog_auth(&catalog));
        #[cfg(test)]
        if let Some(hook) = self.before_write.lock_unpoisoned().clone() {
            client.set_before_write(hook);
        }
        // Progress never exceeds the stated total, so the pacer (which
        // wakes at `done >= total`) cannot storm when a server sends more
        // than it declared; past it the shown total is the cap.
        let total = job.acquisition.length.unwrap_or(cap).min(cap);
        let space = self.store.space();
        // One tracker behind a pointer: the chunk check reads it (how
        // much is written, how much is held) and the progress callback
        // advances it, in that order, for every chunk.
        let seen = std::cell::Cell::new(0u64);
        // The excess reservation for the chunk being written: taken in
        // the chunk check and held across the write (so a competing
        // receive between check and write finds the room already held),
        // released by the progress callback once the bytes are in
        // storage (where free space shows them), or by dropping it here
        // when the transfer stops.
        let excess: std::cell::RefCell<Option<intake::Reservation>> = std::cell::RefCell::new(None);
        // An unknown-length download instead holds its room in strides
        // (segments of `SPACE_STRIDE`, oldest first): taken in the chunk
        // check when the segments held no longer cover the chunk, held
        // across the write and the chunks after it, and settled by
        // `wrote()` in the progress callback as each chunk lands in
        // storage. Segment remainders are dropped when the transfer ends.
        let unknown_length = job.acquisition.length.is_none();
        let stride: std::cell::RefCell<Vec<intake::Reservation>> = std::cell::RefCell::new(Vec::new());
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
                let chunk_len = done - seen.get();
                if unknown_length {
                    let held = reserved.borrow().pending()
                        + stride.borrow().iter().map(intake::Reservation::pending).sum::<u64>();
                    let ahead = chunk_len.saturating_sub(held);
                    if ahead > 0 {
                        // The stride held is used up (or too small for
                        // this chunk): renew it, falling back to exactly
                        // this chunk's room when a whole stride will not
                        // fit beside the reserve.
                        let renewed = match space.reserve(&dir, SPACE_STRIDE) {
                            Ok(hold) => Ok(hold),
                            Err(_) => space.reserve(&dir, ahead),
                        };
                        match renewed {
                            Ok(hold) => stride.borrow_mut().push(hold),
                            Err(_) => {
                                stalled = true;
                                return false;
                            }
                        }
                    }
                } else {
                    // Held in `excess` until the progress callback below.
                    let ahead = chunk_len.saturating_sub(reserved.borrow().pending());
                    if ahead > 0 {
                        match space.reserve(&dir, ahead) {
                            Ok(hold) => *excess.borrow_mut() = Some(hold),
                            Err(_) => {
                                stalled = true;
                                return false;
                            }
                        }
                    }
                }
                hasher.update(bytes);
                true
            },
            &mut |done| {
                // The chunk is written: release its excess hold now that
                // free space shows the bytes, and settle the declared
                // length's hold the same way. An unknown-length stride
                // stays held instead: `wrote()` settles this chunk
                // against it (oldest segment first) and the rest covers
                // the chunks to come.
                let _ = excess.borrow_mut().take();
                if done > seen.get() {
                    let landed = done - seen.get();
                    if unknown_length {
                        let mut left = landed;
                        let mut holds = stride.borrow_mut();
                        while left > 0 && !holds.is_empty() {
                            let held = holds[0].pending();
                            if held == 0 {
                                holds.remove(0);
                                continue;
                            }
                            let took = held.min(left);
                            holds[0].wrote(took);
                            left -= took;
                            if holds[0].pending() == 0 {
                                holds.remove(0);
                            }
                        }
                    }
                    reserved.borrow_mut().wrote(landed);
                    seen.set(done);
                }
                self.step(&key, Step::Downloading { done: done.min(total), total }).is_ok()
            },
        );
        let _ = excess.borrow_mut().take();
        // The transfer is over: any stride room not written into is
        // released rather than held through the checks that follow.
        stride.borrow_mut().clear();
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
        // No second sync: `save_chunked` synced the file it wrote (this
        // `part` handle never wrote).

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
        // Any bytes pass as text, so an HTML page answering 200 (a
        // captive portal, an expired session's login) would be saved as
        // a book: refused by its type or its first bytes instead.
        let html = || super::atom::looks_like_html(answer.content_type.as_deref().unwrap_or(""), &first);
        match format {
            BookFormat::Text if html() => return Err(DownloadError::Invalid(intake::NOT_TEXT.to_owned())),
            BookFormat::Markdown if html() => return Err(DownloadError::Invalid(intake::NOT_MARKDOWN.to_owned())),
            _ => {}
        }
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
                // A sample enters the library but never stands for the
                // entry: recorded, the catalogue would show it as In
                // library and Open would open the sample, not the book.
                if !book.id.is_empty() && job.acquisition.access != Access::Sample {
                    self.record(&key, book);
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

    /// Reads the records file once, on this service's thread. The file
    /// is read and the saved catalogue list asked for with no state lock
    /// held, then merged under one brief lock: records of a catalogue
    /// no longer saved (removed while Verso was off, or queued in
    /// `pending_prune` just now) are dropped rather than shown, and the
    /// page is woken with the loaded map. A download cannot record
    /// before this runs — the thread calls it ahead of the first job
    /// and the queued `Load` ahead of any job queued after it — so the
    /// merge never meets a live record.
    fn load(&self) {
        {
            if self.lock().loaded {
                return;
            }
        }
        // Read and filter with no lock held. The bounded map is built
        // here off-lock, newest last: a `VecDeque` capped at
        // `RECORDS_LIMIT` (pop front is constant-time, never a shifting
        // `remove(0)` over the whole file), and every record not kept —
        // a catalogue no longer saved, one removed in this session, or
        // one past the cap — marks the load changed, so the filtered
        // snapshot is written back below.
        let (loaded, unreadable) = match load_records(&self.records_path()) {
            Some(records) => (records, false),
            None => (Vec::new(), true),
        };
        let saved: HashSet<String> = self.store.catalogs().into_iter().map(|c| c.id).collect();
        let removed: HashSet<String> = self.lock().pending_prune.iter().cloned().collect();
        let keep = |catalog: &str| saved.contains(catalog) && !removed.contains(catalog);
        let mut order: VecDeque<Key> = VecDeque::new();
        let mut books: HashMap<Key, String> = HashMap::new();
        let mut dropped = false;
        for (catalog, entry, book) in loaded {
            if !keep(&catalog) {
                dropped = true;
                continue;
            }
            let key = Key { catalog, entry };
            if order.len() == RECORDS_LIMIT
                && let Some(oldest) = order.pop_front()
            {
                books.remove(&oldest);
                dropped = true;
            }
            order.push_back(key.clone());
            books.insert(key, book);
        }
        let mut state = self.lock();
        if state.loaded {
            return;
        }
        // A catalogue removed while the file was being read (its
        // prune queued above after the snapshot) prunes whatever the
        // filtered map still holds for it, downloaded books included —
        // the prepared map's own order, never a shifting remove under
        // the lock. A catalogue saved again keeps what it held: the
        // removal was transient, so its prune is a refund, not a drop.
        let mut changed = dropped;
        // Entries forgotten before the load (a gone book found while
        // the records were still unread) drop with the prunes: the
        // record must not come back from the file.
        let mut forgotten: Vec<Key> = Vec::new();
        std::mem::swap(&mut forgotten, &mut state.pending_forget);
        for key in &forgotten {
            if books.remove(key).is_some() {
                changed = true;
            }
        }
        if !forgotten.is_empty() {
            order.retain(|k| !forgotten.contains(k));
        }
        let mut pending: VecDeque<String> = VecDeque::new();
        std::mem::swap(&mut pending, &mut state.pending_prune);
        while let Some(catalog) = pending.pop_front() {
            if keep(&catalog) {
                let before = books.len();
                books.retain(|k, _| k.catalog != catalog);
                if books.len() != before {
                    order.retain(|k| k.catalog != catalog);
                    changed = true;
                }
            }
        }
        state.records.order = order.into();
        state.records.books = books;
        // Session books stand only behind records still held: one
        // whose record this load dropped (a removed catalogue, or past
        // the cap) goes with it, exactly as `record`'s cap eviction
        // drops the oldest book too.
        let held: HashSet<Key> = state.records.books.keys().cloned().collect();
        state.records.downloaded.retain(|k, _| held.contains(k));
        state.loaded = true;
        state.unreadable = unreadable;
        state.loading = false;
        state.publish_records();
        self.wake(state);
        if changed {
            self.persist_records();
        }
    }

    /// Records a finished download and saves the records file. Only
    /// this service's thread calls it.
    fn record(&self, key: &Key, book: Book) {
        {
            let mut state = self.lock();
            state.records.record(key, &book.id);
            state.records.downloaded.insert(key.clone(), book);
            state.publish_records();
        }
        self.persist_records();
    }

    /// Drops a removed catalogue's records on this thread (queued by
    /// `forget_catalog`) and saves the file. A catalogue saved again
    /// after its removal keeps any records still in the map — the
    /// removal was transient. Persistence follows the wake, as the
    /// prune's atomic write must not hold the state lock and the page
    /// need not wait for it.
    fn prune(&self, catalog_id: &str) {
        let changed = {
            let mut state = self.lock();
            // Drain this catalogue's queue entry, wherever it sits:
            // the prune is being served now, and no later job for the
            // catalogue may be refused for it. (A removal queued after
            // this item still waits its turn.)
            if let Some(at) = state.pending_prune.iter().position(|c| c == catalog_id) {
                state.pending_prune.remove(at);
            }
            if self.store.catalogs().iter().any(|c| c.id == catalog_id) {
                false
            } else {
                let changed = state.records.prune(catalog_id);
                if changed {
                    state.publish_records();
                }
                changed
            }
        };
        if changed {
            self.wake(self.lock());
            self.persist_records();
        }
    }

    /// Drops one entry's record on this thread (queued by
    /// [`Downloads::forget_entry`]) and saves the file, as a prune
    /// does. Naming the queue entry this item carried is drained
    /// first, so a later load never applies it twice (a double
    /// forget is a no-op anyway).
    fn forget(&self, key: &Key) {
        let changed = {
            let mut state = self.lock();
            if let Some(at) = state.pending_forget.iter().position(|k| k == key) {
                state.pending_forget.remove(at);
            }
            // A download running for this entry when the forget was
            // asked is still ahead of this item in the channel: it
            // records first, and this drops that record again — the
            // book it added is the gone one the sheet found.
            let changed = state.records.forget(key);
            if changed {
                state.status.books = state.records.books_arc();
                state.status.downloaded = state.records.downloaded_arc();
                state.status.revision += 1;
            }
            changed
        };
        if changed {
            self.wake(self.lock());
            self.persist_records();
        }
    }

    /// Writes the current records snapshot, serialized with other
    /// records writers (a prune racing a finished download).
    fn persist_records(&self) {
        let _writing = self.records_write.lock_unpoisoned();
        let snapshot = {
            let state = self.lock();
            if state.unreadable {
                return;
            }
            state.records.snapshot()
        };
        let Ok(bytes) = serde_json::to_vec(&snapshot) else { return };
        if let Err(e) = atomic_bytes(&self.records_path(), &bytes) {
            log::warn!("catalogue downloads: saving the records: {e}");
        }
    }
}

/// Reads `catalog-downloads.json`: an ordered list of `[catalog id,
/// entry id, book id]` records, oldest first. A previous version's
/// nested `{ catalog id: { entry id: book id } }` map reads as a
/// fallback (see the body). Every entry key is normalized through
/// `feed::stored_record_key` exactly once (see the body).
/// A missing file is empty; a broken or oversized one is set aside as
/// `.bad` and reads empty (its parse error is never logged: an entry id
/// can quote a server URL). One that can't be opened or read is None:
/// the file may be fine, so it is neither set aside nor written over.
fn load_records(path: &Path) -> Option<Vec<(String, String, String)>> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Some(Vec::new()),
        Err(e) => {
            log::warn!("catalogue downloads: reading {}: {e}", path.display());
            return None;
        }
    };
    let mut bytes = Vec::new();
    if let Err(e) = file.take(RECORDS_MAX_BYTES + 1).read_to_end(&mut bytes) {
        log::warn!("catalogue downloads: reading {}: {e}", path.display());
        return None;
    }
    if bytes.len() as u64 > RECORDS_MAX_BYTES {
        let _ = set_aside(path, &"catalogue downloads file too large");
        return Some(Vec::new());
    }
    // The current format first: an ordered list of `[catalog, entry,
    // book]` records, oldest first — the order the file was written in
    // is the order the cap evicts in after a restart. A previous
    // version wrote a nested `{ catalog id: { entry id: book id } }`
    // map, whose chronology the map itself has already lost (its keys
    // are catalogue- then entry-sorted): read that as a fallback, in
    // map order, so an upgraded install keeps every record it had.
    let records = match serde_json::from_slice::<Vec<(String, String, String)>>(&bytes) {
        Ok(list) => list,
        Err(_) => match serde_json::from_slice::<BTreeMap<String, BTreeMap<String, String>>>(&bytes) {
            Ok(map) => map
                .into_iter()
                .flat_map(|(catalog, entries)| {
                    entries.into_iter().map(move |(entry, book)| (catalog.clone(), entry, book))
                })
                .collect::<Vec<(String, String, String)>>(),
            Err(_) => {
                let _ = set_aside(path, &"invalid catalogue downloads file");
                return Some(Vec::new());
            }
        },
    };
    // Entry keys normalize through `feed::stored_record_key` exactly
    // once: a long raw key written before keys were compacted at
    // derivation (or by the brief write-side-only compaction) reloads
    // under its compacted form, an already-hashed key is left alone
    // (never double-hashed), and a short key is untouched.
    let mut seen: HashSet<(String, String)> = HashSet::new();
    let records = records
        .into_iter()
        .filter(|(catalog, entry, book)| !catalog.is_empty() && !entry.is_empty() && !book.is_empty())
        .map(|(catalog, entry, book)| (catalog, super::feed::stored_record_key(&entry), book))
        .filter(|(catalog, entry, _)| seen.insert((catalog.clone(), entry.clone())))
        .collect();
    Some(records)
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
        // The acquisition URL's own extension stands only when it is
        // this format's (a compound subtype `.fb2.zip`, `.fbz`, `.cbt`
        // included): the bytes are sniffed and read as `format`, so a
        // conflicting server extension (an `.epub` name over FB2 bytes,
        // say) must not stand — the format's own extension wins.
        // `planned` picks the cap from this name, and the final name
        // below keeps the same subtype through the rename.
        (stem, server_extension(&job.acquisition.href, format))
    } else {
        match server {
            Some(name) => {
                // As above, whichever name the server gave (the planned
                // href name or a `Content-Disposition` one): its
                // extension stands whole only when it is this format's —
                // a conflicting compound subtype (`.fb2.zip` over
                // non-FB2 bytes) does not, and the name then ends in
                // the format's own extension, as the planned name did.
                let (stem, ext) = crate::library::format::split_name(&name);
                match BookFormat::from_path(Path::new(&name)) {
                    Some(matched) if matched == format => {
                        (stem.to_owned(), ext.unwrap_or_else(|| format.extension()).to_owned())
                    }
                    _ => (stem.to_owned(), format.extension().to_owned()),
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

/// The extension the href's file name carries, in its own spelling,
/// when it is `format`'s — a compound subtype (`.fb2.zip`, `.fbz`,
/// `.cbt`) whole — else `format`'s own extension. A conflicting
/// server extension never stands: the bytes are sniffed and read as
/// `format`, so the saved name must end in `format`'s spelling (the
/// planned name picks the cap, and the final name keeps the same
/// subtype through the rename).
fn server_extension(href: &str, format: BookFormat) -> String {
    let Some(name) = href_server_name(href) else { return format.extension().to_owned() };
    let ext = crate::library::format::split_name(&name).1;
    match BookFormat::from_path(Path::new(&name)) {
        Some(matched) if matched == format => ext.unwrap_or_else(|| format.extension()).to_owned(),
        _ => format.extension().to_owned(),
    }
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
