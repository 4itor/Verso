//! The types the library worker shares with the UI and between its threads:
//! `Status`, `Snapshot`, `LISTED_STATES`, the warm-up `WarmRequest`, `WarmTile`
//! and `WarmResult`, finished-state batches and delete requests; the locked `Shared`
//! state in `SyncState`; the worker thread's `Channel` to it, with `push_error`
//! and `working_time` for its status and log.
use super::*;

/// Scan and cover progress plus errors. Carries no index and is delivered even
/// when the library content is unchanged.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Status {
    pub scanning: bool,
    pub working: bool,
    pub errors: Vec<String>,
    /// The library folders the last finished scan couldn't find.
    pub missing: Vec<PathBuf>,
    /// The newest [`Worker::rescan`] the current or last pass covers: a pass
    /// that ends before an asked rescan starts doesn't announce it.
    pub rescan: u64,
}
impl Default for Status {
    /// Matches the UI's initial state: a launch always starts with a pass.
    fn default() -> Self {
        Self { scanning: true, working: true, errors: Vec::new(), missing: Vec::new(), rescan: 0 }
    }
}
/// A changed library index. `partial` marks a scan checkpoint whose metadata or
/// folders may still be incomplete. The index is shared, never cloned: the
/// worker's `current`, Settings' snapshot and Books' applied index can all
/// hold the one `Arc`, and an edit copy-on-writes it.
#[derive(Clone, Default)]
pub struct Snapshot {
    pub index: Arc<LibraryIndex>,
    pub partial: bool,
    pub revision: u64,
    /// The Collections hierarchy of `index`, built here instead of on the UI
    /// thread, with the folder list it was built for.
    pub collections: Option<(Vec<PathBuf>, Arc<Collections>)>,
    /// The Authors, Series and Genres groups of `index`, built with
    /// `collections` and for the same folders.
    pub groups: Option<Arc<Groups>>,
    /// The index as saved before this launch, unchanged. The first pass
    /// publishes it so browsing needn't read `library.json` on the UI thread.
    pub cached: bool,
}
/// Above this many uncached books, one directory listing replaces failed opens
/// of books never read; below it, single reads are cheaper.
pub(crate) const LISTED_STATES: usize = 32;

/// Input for preparing the remembered browsing page off the UI thread.
#[derive(Clone, Debug)]
pub struct WarmRequest {
    pub seq: u64,
    pub navigation: Navigation,
    pub per_page: usize,
    pub folder_preview: FolderPreview,
    /// True when the screen has not yet loaded all saved reading states.
    pub need_states: bool,
    /// Already-loaded `opened.json` preview ranks, if any.
    pub known_ranks: Option<Arc<HashMap<String, u32>>>,
    /// The order of the folder's books.
    pub sort: Sort,
}

/// One tile on the prepared browsing page: only what the UI needs to compute
/// `CoverSpec`s for `verso-thumb`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WarmTile {
    Folder {
        parent_line: bool,
        /// Preview picks (up to `folder_preview.slots()`), in pick order.
        picks: Vec<(String, Cover)>,
    },
    Book {
        id: String,
        cover: Cover,
    },
}

/// Result of preparing the remembered browsing page off the UI thread.
pub struct WarmResult {
    pub seq: u64,
    pub page: usize,
    pub total_items: usize,
    pub tiles: Vec<WarmTile>,
    /// Saved states read from disk. When `states_complete` is true, every
    /// existing state record in `books/` was read and absent ids have default
    /// state.
    pub states: Option<HashMap<String, BookState>>,
    pub states_complete: bool,
    /// `opened.json` ranks when read off-thread for folder previews.
    pub opened_ranks: Option<Arc<HashMap<String, u32>>>,
    pub reads: usize,
    pub listed: bool,
    pub elapsed: Duration,
}

/// A finished-state batch to read and write off the UI thread. Statistics
/// titles are resolved from the screen's index before dispatch.
#[derive(Clone, Debug)]
pub struct MarkFinishedRequest {
    pub seq: u64,
    pub name: String,
    pub ids: Vec<String>,
    pub finished: bool,
    pub titles: HashMap<String, crate::stats::Title>,
}

/// The durable changes and partial error of a [`MarkFinishedRequest`].
pub struct MarkFinishedResult {
    pub seq: u64,
    pub name: String,
    pub finished: bool,
    pub changed: Vec<(String, BookState)>,
    pub error: Option<anyhow::Error>,
}

/// Recursive folder counts and confirmed deletes to run off the UI thread.
#[derive(Clone, Debug)]
pub enum DeleteOperation {
    CountFolder { path: PathBuf, text_files: TextFiles },
    CountSelection { items: Vec<crate::library::files::DeleteItem>, text_files: TextFiles },
    Folder(PathBuf),
    Selection(Vec<crate::library::files::DeleteItem>),
}

#[derive(Clone, Debug)]
pub struct DeleteRequest {
    pub seq: u64,
    pub operation: DeleteOperation,
}

/// The completed count or filesystem changes of a [`DeleteRequest`].
pub enum DeleteResult {
    Contents { seq: u64, result: Result<crate::library::files::Contents> },
    Folder { seq: u64, path: PathBuf, parent_empty: bool, deletion: crate::library::files::Deletion },
    Selection { seq: u64, item_count: usize, result: crate::library::files::BatchDeletion },
}
impl DeleteResult {
    pub fn seq(&self) -> u64 {
        match self {
            Self::Contents { seq, .. } | Self::Folder { seq, .. } | Self::Selection { seq, .. } => *seq,
        }
    }
}

/// One screen-sized book cover to prepare. Only the latest request is kept:
/// sleep shows the open or last-read book, not a backlog of earlier opens.
#[derive(Clone, Debug)]
pub(super) enum SleepCoverRequest {
    Book(Box<Book>),
    LastRead,
}

#[derive(Default)]
pub(super) struct Shared {
    pub(super) stop: bool,
    pub(super) requested: bool,
    /// Counts [`Worker::rescan`] calls; see [`Status::rescan`].
    pub(super) rescans: u64,
    pub(super) retry: bool,
    pub(super) paused: bool,
    /// Number of active [`CoverPause`] guards (e.g. Wi-Fi transfer or KOReader import).
    pub(super) covers_paused: usize,
    pub(super) priority: Vec<String>,
    pub(super) latest: Option<Snapshot>,
    /// The worker's current index, readable without emptying `latest`.
    pub(super) current: Option<Arc<LibraryIndex>>,
    pub(super) status: Option<Status>,
    pub(super) home_requested: bool,
    pub(super) latest_home: Option<(Summary, u64)>,
    /// `opened.json` was rebuilt with a different order.
    pub(super) opened_changed: bool,
    /// Book ids whose visible thumbnail failed to load, and those since repaired.
    pub(super) repairs: Vec<String>,
    pub(super) repaired: Vec<String>,
    /// Queued index edits: `(revision, change, rescan)`.
    pub(super) changes: Vec<(u64, PathChange, bool)>,
    pub(super) revision: u64,
    /// Highest `revision` applied to `current` and persisted.
    pub(super) applied_revision: u64,
    /// A new folder list from Settings, used from the next pass.
    pub(super) roots: Option<Vec<PathBuf>>,
    /// The folder list last asked for (at start or by `set_roots`).
    pub(super) wanted: Vec<PathBuf>,
    /// A new text-file rule from Settings, used from the next pass.
    pub(super) text_files: Option<TextFiles>,
    /// The rule last asked for (at start or by `set_text_files`).
    #[cfg_attr(not(test), allow(dead_code))]
    pub(super) wanted_text_files: TextFiles,
    /// A new store-books setting from Settings, used from the next pass,
    /// and the one last asked for (at start or by `set_show_store_books`).
    pub(super) show_store_books: Option<bool>,
    #[cfg_attr(not(test), expect(dead_code, reason = "read by `set_show_store_books`, not wired yet"))]
    pub(super) wanted_show_store_books: bool,
    /// DRM-protected store books the published index hides.
    pub(super) hidden_store_books: usize,
    /// A new stretch-covers setting from Settings, used from the next cover pass.
    pub(super) stretch_covers: Option<bool>,
    /// The stretch-covers value last asked for (at start or by `set_stretch_covers`).
    pub(super) wanted_stretch_covers: bool,
    /// The folders of the last scan pass that finished.
    pub(super) scanned: Option<Vec<PathBuf>>,
    /// Cover sizes the library screen drew since the worker last looked.
    pub(super) drawn_sizes: Vec<(u32, u32)>,
    /// Pending Home warm-up request and its completed result.
    pub(super) warm_request: Option<WarmRequest>,
    pub(super) warm_result: Option<WarmResult>,
    /// Finished-state batches and their completed replies, in request order.
    /// Unlike warm-up reads, writes are never coalesced. Each request's `seq`
    /// lets the UI reject a stale or duplicate reply.
    pub(super) mark_finished_requests: VecDeque<MarkFinishedRequest>,
    pub(super) mark_finished_results: VecDeque<MarkFinishedResult>,
    /// Recursive counts and confirmed deletes, with their replies, in request order.
    pub(super) delete_requests: VecDeque<DeleteRequest>,
    pub(super) delete_results: VecDeque<DeleteResult>,
    /// The sleep settings changed: prepare sleep pictures without a scan.
    pub(super) sleep_requested: bool,
    /// The open or last-read book whose sleep cover should be prepared. This
    /// one-shot request runs while ordinary library work is paused for reading.
    pub(super) sleep_cover_request: Option<SleepCoverRequest>,
    /// The latest sleep pictures pass.
    pub(super) sleep_pictures: Arc<sleep::Pictures>,
    /// High-res hero cover requested for Home's Continue reading card: `(book_id, w, h)`.
    pub(super) hero_request: Option<(String, u32, u32)>,
    /// Finished hero covers ready to replace their upscaled thumbnail: `(key, w, h)`.
    pub(super) hero_ready: Vec<(String, u32, u32)>,
}

#[derive(Default)]
pub(super) struct SyncState {
    pub(super) state: Mutex<Shared>,
    pub(super) wake: Condvar,
    /// Notified whenever `current` becomes ready, `applied_revision` advances,
    /// or the worker stops.
    pub(super) applied: Condvar,
}

pub(super) const ERROR_LIMIT: usize = 32;

pub(super) fn push_error(errors: &mut Vec<String>, error: String) {
    if errors.len() < ERROR_LIMIT {
        errors.push(error);
    }
}

/// The worker thread's side of the shared state.
pub(super) struct Channel {
    pub(super) shared: Arc<SyncState>,
    pub(super) waker: Waker,
    /// How long the worker has waited, so far, for the log's timings.
    pub(super) waited: std::cell::Cell<Duration>,
}

/// `started.elapsed()` for the log, without the time spent paused.
pub(super) fn working_time(started: Instant, paused: Duration) -> String {
    let working = started.elapsed().saturating_sub(paused);
    if paused < Duration::from_millis(100) {
        format!("{working:?}")
    } else {
        format!("{working:?} (paused {paused:?})")
    }
}

impl Channel {
    pub(super) fn lock(&self) -> MutexGuard<'_, Shared> {
        self.shared.state.lock().unwrap()
    }
    pub(super) fn wait<'a>(&self, state: MutexGuard<'a, Shared>) -> MutexGuard<'a, Shared> {
        let started = Instant::now();
        let state = self.shared.wake.wait(state).unwrap();
        self.waited.set(self.waited.get() + started.elapsed());
        state
    }
    pub(super) fn notify_applied(&self) {
        self.shared.applied.notify_all();
    }
    pub(super) fn stopped(&self) -> bool {
        self.lock().stop
    }
    /// Scan reads block while a book is open; true on shutdown, queued edits or
    /// deletes, a sleep cover to prepare, or changed library folders or rules
    /// (text files, store books).
    pub(super) fn yield_point(&self) -> bool {
        let mut state = self.lock();
        while state.paused
            && !state.stop
            && state.changes.is_empty()
            && state.mark_finished_requests.is_empty()
            && state.delete_requests.is_empty()
            && state.sleep_cover_request.is_none()
            && state.roots.is_none()
            && state.text_files.is_none()
            && state.show_store_books.is_none()
        {
            state = self.wait(state);
        }
        if !state.changes.is_empty()
            || !state.mark_finished_requests.is_empty()
            || !state.delete_requests.is_empty()
            || state.sleep_cover_request.is_some()
            || state.roots.is_some()
            || state.text_files.is_some()
            || state.show_store_books.is_some()
        {
            // A scan was interrupted before completing; run it again after the
            // queued work or new folder/text-file settings are applied.
            state.requested = true;
        }
        state.stop
            || !state.changes.is_empty()
            || !state.mark_finished_requests.is_empty()
            || !state.delete_requests.is_empty()
            || state.sleep_cover_request.is_some()
            || state.roots.is_some()
            || state.text_files.is_some()
            || state.show_store_books.is_some()
    }
    /// Fingerprint reads also yield while cover work is paused (Wi-Fi transfer)
    /// and never escalate a non-scanning edit into a full scan pass.
    pub(super) fn fingerprint_yield(&self) -> bool {
        let mut state = self.lock();
        while (state.paused || state.covers_paused > 0)
            && !state.stop
            && !state.requested
            && state.changes.is_empty()
            && state.mark_finished_requests.is_empty()
            && state.delete_requests.is_empty()
            && state.sleep_cover_request.is_none()
            && state.stretch_covers.is_none()
        {
            state = self.wait(state);
        }
        if state.changes.iter().any(|(_, _, rescan)| *rescan) {
            state.requested = true;
        }
        state.stop
            || state.requested
            || !state.changes.is_empty()
            || !state.mark_finished_requests.is_empty()
            || !state.delete_requests.is_empty()
            || state.sleep_cover_request.is_some()
            || state.stretch_covers.is_some()
    }
    /// Cover and identity work stop for a new scan request or queued edits.
    pub(super) fn interrupted(&self) -> bool {
        self.fingerprint_yield()
    }
    pub(super) fn content(&self, snapshot: Snapshot) {
        let current = snapshot.index.clone();
        let mut state = self.lock();
        state.current = Some(current);
        // A replaced, unconsumed publication already has a pending wake.
        let wake = state.latest.replace(snapshot).is_none();
        drop(state);
        self.notify_applied();
        if wake {
            self.waker.wake();
        }
    }
    /// A pass over `roots` finished and saved its index. Always wakes: the
    /// screen waiting for it (setup) doesn't empty the other mailboxes.
    pub(super) fn scanned(&self, roots: &[PathBuf]) {
        self.lock().scanned = Some(roots.to_vec());
        self.waker.wake();
    }
    pub(super) fn status(&self, status: Status) {
        if self.lock().status.replace(status).is_none() {
            self.waker.wake();
        }
    }
    pub(super) fn home(&self, summary: Summary, revision: u64) {
        self.lock().latest_home = Some((summary, revision));
        self.waker.wake();
    }
    /// The Home rebuild returns whether it changed the opened order.
    pub(super) fn rebuilt(&self, (summary, opened_changed): (Summary, bool), revision: u64) {
        if opened_changed {
            self.lock().opened_changed = true;
        }
        self.home(summary, revision);
    }
    pub(super) fn take_home_request(&self) -> bool {
        std::mem::take(&mut self.lock().home_requested)
    }
    pub(super) fn take_warm_request(&self) -> Option<WarmRequest> {
        let mut state = self.lock();
        if state.paused || state.stop || !state.changes.is_empty() {
            return None;
        }
        state.warm_request.take()
    }
    pub(super) fn warm(&self, result: WarmResult) {
        if self.lock().warm_result.replace(result).is_none() {
            self.waker.wake();
        }
    }
    pub(super) fn take_mark_finished_request(&self) -> Option<MarkFinishedRequest> {
        self.lock().mark_finished_requests.pop_front()
    }
    pub(super) fn mark_finished(&self, result: MarkFinishedResult) {
        let mut state = self.lock();
        let wake = state.mark_finished_results.is_empty();
        state.mark_finished_results.push_back(result);
        drop(state);
        if wake {
            self.waker.wake();
        }
    }
    pub(super) fn take_delete_request(&self) -> Option<DeleteRequest> {
        self.lock().delete_requests.pop_front()
    }
    pub(super) fn delete_finished(&self, result: DeleteResult) {
        let mut state = self.lock();
        let wake = state.delete_results.is_empty();
        state.delete_results.push_back(result);
        drop(state);
        if wake {
            self.waker.wake();
        }
    }
    pub(super) fn take_sleep_cover_request(&self) -> Option<SleepCoverRequest> {
        self.lock().sleep_cover_request.take()
    }
    /// Publishes the hidden store-book count; see [`Worker::hidden_store_books`].
    pub(super) fn hidden_store_books(&self, count: usize) {
        self.lock().hidden_store_books = count;
    }
    pub(super) fn sleep_pictures(&self, pictures: sleep::Pictures) {
        let mut state = self.lock();
        if *state.sleep_pictures != pictures {
            state.sleep_pictures = Arc::new(pictures);
            drop(state);
            self.waker.wake();
        }
    }
}
