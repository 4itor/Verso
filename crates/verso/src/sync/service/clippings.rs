//! Sending highlights: the part of `verso-sync` that owns
//! `sync-clippings.json` and uploads to a server's clippings API
//! (`sync::clippings` builds the items). Upload only.
//!
//! - [`Job::Annotated`](super::Job::Annotated) marks a book `due` before the
//!   Off and login gates, with no network. Marks made while the file can't be
//!   read are kept and merged in once it can.
//! - Highlights go last in a job, after the positions, the pull and *Sync
//!   now*'s answer, and only when those reached the server. Outside *Sync
//!   now* a job sends at most [`BOOKS_PER_JOB`] books and
//!   [`BATCHES_PER_JOB`] batches; a book cut short stays due and goes on
//!   from there. Only a book whose position the server has (`State::pushed`)
//!   is sent, under that key. Quitting stops them after the request under way, so the jobs behind
//!   are saved in the time exit gives.
//! - *Sync now* has no such limit but makes way: when a job waits or a Readest
//!   sign-in's poll is due, it stops after the request under way and leaves
//!   its books, and the Wi-Fi hold, in `Worker::rest` ([`Rest`]). The thread
//!   goes on with them whenever no job waits. Each book gets one try per *Sync now*. Sleep, quitting, another
//!   *Sync now*, a login or switch change, and a back-off or 401 stop that
//!   comes up meanwhile end it; what is left stays due.
//! - What is about to be sent is saved before the first request
//!   (`ClippingsState::record_sending`): a crash or a lost answer leaves
//!   entries whose digest matches nothing, so they are sent again, or removed
//!   if the highlight is gone by then. Sending an item twice is harmless.
//! - Marks are taken between requests at the earliest, never during one: an
//!   edit made during its book's last request marks the book due again after
//!   that send has cleared the mark, and one made before is read when the
//!   book goes on.
//! - The first job that reaches the server with the switch on marks every
//!   highlighted library book due (`backfilled`), but not at sleep.
//! - No result here reaches `outcome()`: *Sync now*'s answer,
//!   `Status::last`, the back-off and the 401 stop are the positions'. The
//!   log gets counts and statuses, never text, titles, ids or keys.
use super::{Config, Key, Preset, SyncError, Worker, lock, loggable};
use crate::annotations::{self, Annotation};
use crate::platform::wifi::Hold;
use crate::sync::clippings::{ClippingsState, Item, batches, build_items, diff};
use crate::sync::syncable;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};

/// How many books' highlights one job sends outside *Sync now*: a close or
/// a wake holds Wi-Fi meanwhile.
pub(super) const BOOKS_PER_JOB: usize = 5;
/// How many batches one job sends outside *Sync now* (about 1,000
/// highlights): five books can hold thousands of imported ones.
pub(super) const BATCHES_PER_JOB: usize = 20;

/// A library book, as sending its highlights needs it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LibraryBook {
    pub path: PathBuf,
    pub annotation_id: String,
    /// Its file was there at the last scan and isn't hidden.
    pub available: bool,
}

type ReadRecords = dyn Fn(&str) -> anyhow::Result<Vec<Annotation>> + Send;

/// What sending highlights asks of the rest of Verso; tests replace it.
pub(crate) struct Hooks {
    /// The library's books by id (of a duplicate id, the first available
    /// one). Unavailable ones too: sending needs only the saved key and
    /// records, not the file. `None` when there are none: a library not
    /// scanned or not readable yet says nothing about which books are gone.
    pub library: Box<dyn Fn() -> Option<HashMap<String, LibraryBook>> + Send>,
    /// The `annotation_id`s with a manifest, for the backfill; `None` when
    /// they can't be listed.
    pub annotated: Box<dyn Fn() -> Option<HashSet<String>> + Send>,
    /// A book's records by `annotation_id`. Records are immutable and the
    /// manifest is swapped atomically, so this thread may read them.
    pub records: Box<ReadRecords>,
}
impl Hooks {
    pub fn new(store: &crate::store::Store) -> Self {
        let (library, annotated, records) = (store.clone(), store.clone(), store.clone());
        Self {
            library: Box::new(move || library_books(&library)),
            annotated: Box::new(move || {
                annotations::manifest_ids(&annotated)
                    .map_err(|e| log::warn!("sync: clippings: listing highlighted books: {e}"))
                    .ok()
            }),
            records: Box::new(move |id| Ok(annotations::Collection::load(&records, id)?.records)),
        }
    }
}

fn library_books(store: &crate::store::Store) -> Option<HashMap<String, LibraryBook>> {
    let mut books = HashMap::new();
    for book in store.library().books {
        if book.id.is_empty() || books.get(&book.id).is_some_and(|b: &LibraryBook| b.available || !book.available) {
            continue;
        }
        let found = LibraryBook { path: book.path, annotation_id: book.annotation_id, available: book.available };
        books.insert(book.id, found);
    }
    (!books.is_empty()).then_some(books)
}

/// `sync-clippings.json` and what is only kept while Verso runs.
pub(super) struct Highlights {
    path: PathBuf,
    state: ClippingsState,
    /// `state` came from the file. Until it does, `state` holds only new
    /// marks, and nothing is sent or saved.
    loaded: bool,
    /// `state` has changes to save.
    dirty: bool,
    /// The switch was turned on while the file couldn't be read.
    switched_on: bool,
    /// Books whose records couldn't be read once; a second time they leave
    /// `due`.
    unread: HashSet<String>,
    /// Books whose last send failed: the others go before them.
    failed: HashSet<String>,
}
impl Highlights {
    /// For the `sync-state.json` at `state`, beside it.
    pub fn new(state: &Path) -> Self {
        let mut this = Self {
            path: ClippingsState::path(state.parent().unwrap_or(Path::new(""))),
            state: ClippingsState::default(),
            loaded: false,
            dirty: false,
            switched_on: false,
            unread: HashSet::new(),
            failed: HashSet::new(),
        };
        this.load();
        this
    }

    /// Reads the file unless it was read, keeping the marks made meanwhile.
    fn load(&mut self) {
        if self.loaded {
            return;
        }
        match ClippingsState::load(&self.path) {
            Ok(saved) => {
                let marked = std::mem::replace(&mut self.state, saved).due;
                self.loaded = true;
                marked.into_iter().for_each(|book| self.mark(book));
                if std::mem::take(&mut self.switched_on) {
                    self.switch_on();
                }
            }
            Err(e) => log::warn!("sync: {e:#}; reading it again before the next job"),
        }
    }

    /// Saves what changed; false when it couldn't.
    fn save(&mut self) -> bool {
        if !self.loaded {
            return false;
        }
        if self.dirty {
            match self.state.save(&self.path) {
                Ok(()) => self.dirty = false,
                Err(e) => log::warn!("sync: saving {}: {e:#}", crate::sync::clippings::FILE),
            }
        }
        !self.dirty
    }

    fn mark(&mut self, book: String) {
        self.unread.remove(&book);
        self.dirty |= self.state.refused.remove(&book);
        self.dirty |= self.state.due.insert(book);
    }

    fn unmark(&mut self, book: &str) {
        self.unread.remove(book);
        self.failed.remove(book);
        self.dirty |= self.state.due.remove(book);
    }

    fn switch_on(&mut self) {
        if !self.loaded {
            self.switched_on = true;
        } else if self.state.backfilled {
            self.state.backfilled = false;
            self.dirty = true;
        }
    }
}

/// Whether to go on with the job's next book.
enum Next {
    Book,
    Stop,
    /// A job waits: *Sync now* goes on from here after it.
    Yield,
}

/// How far a job's highlights go.
enum Limit {
    /// So many more books and batches.
    Job { books: usize, batches: usize },
    /// Until another job waits, or a sleep after this count.
    SyncNow { sleeps: u64 },
}

/// What is left of a *Sync now*'s highlights while other jobs run.
pub(super) struct Rest {
    /// The one it started with.
    config: Config,
    /// Books not tried yet, the next first.
    books: VecDeque<String>,
    /// `Worker::answered` in its job.
    answered: bool,
    /// `Shared::sleeps` when it was asked for.
    sleeps: u64,
    /// Keeps Wi-Fi on until the rest is sent or dropped.
    _hold: Option<Hold>,
}
impl Rest {
    pub fn allowed(&self, now: &Config) -> bool {
        still_allowed(&self.config, now)
    }
}

/// Whether highlights started under `config` may go on with the settings
/// as they are `now`.
fn still_allowed(config: &Config, now: &Config) -> bool {
    now.on && now.send_highlights() && now.login() == config.login()
}

/// Whether the positions' part of a job shows a server that answers, so
/// highlights may follow. One book's record or rejection says nothing
/// against it.
pub(super) fn went_through(result: &Result<(), SyncError>) -> bool {
    matches!(result, Ok(()) | Err(SyncError::Conflict | SyncError::Unreadable | SyncError::Status(404 | 422)))
}

impl Worker {
    /// Before each job: reads the file if it couldn't be read before.
    pub(super) fn load_highlights(&mut self) {
        if !self.highlights.loaded {
            self.highlights.load();
            self.highlights.save();
            self.publish_highlights();
        }
    }

    /// A book's highlights changed.
    pub(super) fn annotated(&mut self, book: &str) {
        self.highlights.mark(book.to_owned());
        self.highlights.save();
    }

    /// The book has a new `key` (a renamed or changed file), a new document
    /// on the server: highlights sent under the old one go again.
    pub(super) fn highlights_renamed(&mut self, book: &str, key: &Key) {
        if self.highlights.state.sent.get(book).is_some_and(|sent| sent.key != *key) {
            self.annotated(book);
        }
    }

    /// The switch was turned on: the next job that reaches the server marks
    /// every highlighted book due again, for what changed while it was off.
    pub(super) fn highlights_on(&mut self) {
        self.highlights.switch_on();
        self.highlights.save();
    }

    /// `account`: `Login::account`.
    pub(super) fn highlights_login(&mut self, account: &str) {
        if self.highlights.loaded {
            self.highlights.dirty |= self.highlights.state.for_login(account);
            self.highlights.save();
            self.publish_highlights();
        }
    }

    /// *Sync now* and *Test connection* reached the server: it may have a
    /// clippings API by now.
    pub(super) fn recheck_highlights(&mut self) {
        self.highlights.dirty |= std::mem::take(&mut self.highlights.state.unsupported);
    }

    /// *Sync now*: books the server refused go again.
    pub(super) fn retry_refused_highlights(&mut self) {
        for book in std::mem::take(&mut self.highlights.state.refused) {
            self.highlights.mark(book);
            self.highlights.dirty = true;
        }
    }

    /// Some highlights could go out now, as pending positions would. Books
    /// the server doesn't know don't count: waking for them would hold
    /// Wi-Fi for nothing.
    pub(super) fn highlights_due(&self, config: &Config) -> bool {
        let state = &self.highlights.state;
        config.send_highlights()
            && self.highlights.loaded
            && !state.unsupported
            && state.due.iter().any(|id| self.state.pushed.contains_key(id))
    }

    /// Marks every highlighted library book due, once per login and
    /// switch-on. Not at sleep, which has no time for it.
    pub(super) fn backfill_highlights(&mut self, config: &Config) {
        let highlights = &self.highlights;
        if !config.send_highlights()
            || !highlights.loaded
            || highlights.state.backfilled
            || highlights.state.unsupported
            || self.deadline.is_some()
        {
            return;
        }
        let hooks = &self.hooks.highlights;
        let Some(mut library) = (hooks.library)() else { return };
        library.retain(|_, book| book.available);
        if library.is_empty() {
            return;
        }
        let Some(annotated) = (hooks.annotated)() else { return };
        let before = self.highlights.state.due.len();
        for (id, book) in library {
            if syncable(&book.path) && annotated.contains(&book.annotation_id) {
                self.highlights.mark(id);
            }
        }
        self.highlights.state.backfilled = true;
        self.highlights.dirty = true;
        self.highlights.save();
        log::info!("sync: clippings: backfill marked {} books", self.highlights.state.due.len() - before);
    }

    /// A job's last step: backfills, then sends the due books, `open` first
    /// and within the limits of one job.
    pub(super) fn send_highlights(&mut self, config: &Config, open: Option<&str>) {
        self.backfill_highlights(config);
        if self.highlights_due(config) {
            let mut limit = Limit::Job { books: BOOKS_PER_JOB, batches: BATCHES_PER_JOB };
            self.send_books(config, &mut self.due_books(open), &mut limit);
        }
        self.highlights_rechecked();
    }

    /// *Sync now*'s last step: like [`Self::send_highlights`], but every due
    /// book, making way for other jobs. `sleeps` is `Shared::sleeps` when
    /// it was asked for.
    pub(super) fn sync_now_highlights(&mut self, config: &Config, open: Option<&str>, sleeps: u64, hold: Option<Hold>) {
        self.backfill_highlights(config);
        self.rest = Some(Rest {
            config: config.clone(),
            books: self.due_books(open),
            answered: self.answered,
            sleeps,
            _hold: hold,
        });
        self.resume_highlights();
    }

    /// Goes on with *Sync now*'s highlights until they are sent, end, or make
    /// way again.
    pub(super) fn resume_highlights(&mut self) {
        let Some(mut rest) = self.rest.take() else { return };
        if self.highlights_due(&rest.config) {
            self.answered = rest.answered;
            let mut limit = Limit::SyncNow { sleeps: rest.sleeps };
            if matches!(self.send_books(&rest.config, &mut rest.books, &mut limit), Next::Yield) {
                self.rest = Some(rest);
            }
        }
        self.highlights_rechecked();
    }

    /// Saves and shows what this job found out.
    pub(super) fn highlights_rechecked(&mut self) {
        self.highlights.save();
        self.publish_highlights();
    }

    /// The due books the server knows, in the order to send them.
    fn due_books(&self, open: Option<&str>) -> VecDeque<String> {
        let state = &self.highlights;
        let mut ids: Vec<String> =
            state.state.due.iter().filter(|id| self.state.pushed.contains_key(*id)).cloned().collect();
        // A book that keeps failing mustn't hold up the others.
        ids.sort_by_key(|id| (open != Some(id.as_str()), state.unread.contains(id) || state.failed.contains(id)));
        ids.into()
    }

    /// Why to stop before the next book or request, if at all.
    fn halted(&mut self, config: &Config, limit: &Limit) -> Option<Next> {
        if self.quitting() {
            return Some(Next::Stop);
        }
        match *limit {
            Limit::Job { books, batches } => (books == 0 || batches == 0).then_some(Next::Stop),
            Limit::SyncNow { sleeps } => {
                if lock(&self.shared).sleeps != sleeps || !still_allowed(config, &(self.hooks.config)()) {
                    return Some(Next::Stop);
                }
                self.job_waiting().then_some(Next::Yield)
            }
        }
    }

    /// Sends `books` in order, taking out each one tried.
    fn send_books(&mut self, config: &Config, books: &mut VecDeque<String>, limit: &mut Limit) -> Next {
        if self.in_time().is_err() {
            return Next::Stop;
        }
        let Some(library) = (self.hooks.highlights.library)() else { return Next::Stop };
        let gone: Vec<String> = (self.highlights.state.due.iter())
            .filter(|id| !library.get(*id).is_some_and(|book| syncable(&book.path)))
            .cloned()
            .collect();
        if !gone.is_empty() {
            log::info!("sync: clippings: dropping {} books not in the library", gone.len());
            gone.iter().for_each(|id| self.highlights.unmark(id));
        }
        while let Some(id) = books.front() {
            // Not due any more: just dropped, or sent by a job in between.
            let Some(book) = library.get(id).filter(|_| self.highlights.state.due.contains(id)) else {
                books.pop_front();
                continue;
            };
            if self.in_time().is_err() {
                log::info!("sync: clippings: out of time before sleep");
                return Next::Stop;
            }
            if let Some(next) = self.halted(config, limit) {
                return next;
            }
            let next = self.send_book(config, id, book, limit);
            self.highlights.save();
            if !matches!(next, Next::Book) {
                return next;
            }
            books.pop_front();
            if let Limit::Job { books, .. } = limit {
                *books -= 1;
            }
        }
        Next::Stop
    }

    fn send_book(&mut self, config: &Config, id: &str, book: &LibraryBook, limit: &mut Limit) -> Next {
        let Some(key) = self.pushed_key(config, id, &book.path) else { return Next::Book };
        let records = match (self.hooks.highlights.records)(&book.annotation_id) {
            Ok(records) => records,
            // Only the outermost text: a parse error quotes the record.
            Err(e) if self.highlights.unread.insert(id.to_owned()) => {
                log::warn!("sync: clippings: reading a book's highlights: {e}; trying once more later");
                return Next::Book;
            }
            Err(e) => {
                log::warn!("sync: clippings: reading a book's highlights: {e}; dropping it until they change");
                self.highlights.unmark(id);
                return Next::Book;
            }
        };
        self.highlights.unread.remove(id);
        let readest = config.preset == Preset::Readest;
        let state = &mut self.highlights.state;
        let items = build_items(&records, state.removed.get(id), readest);
        let mut diff = diff(items, &state.sent_digests(id, &key, &book.annotation_id));
        if readest && !diff.upserts.is_empty() {
            let targets: Vec<usize> = diff
                .upserts
                .iter()
                .enumerate()
                .filter_map(|(index, item)| item.offset_request().map(|_| index))
                .collect();
            let requests: Vec<(&str, &str)> =
                targets.iter().filter_map(|&index| diff.upserts[index].offset_request()).collect();
            let offsets = crate::library::epub::offsets::offsets(&book.path, &requests);
            for (index, offset) in targets.into_iter().zip(offsets) {
                diff.upserts[index].set_offsets(offset);
            }
        }
        let (changed, removed) = (diff.upserts.len(), diff.removals.len());
        if changed + removed > 0 {
            state.record_sending(id, &key, &book.annotation_id, &diff);
            self.highlights.dirty = true;
            if !self.highlights.save() {
                return Next::Stop;
            }
        }
        for batch in batches(diff.upserts.into_iter().chain(diff.removals.into_iter().map(Item::removal))) {
            if let Some(next) = self.halted(config, limit) {
                return next;
            }
            if let Limit::Job { batches, .. } = limit {
                *batches -= 1;
            }
            match self.in_time().and_then(|()| self.server(config).send_clippings(&key, &batch)) {
                Ok(accepted) if accepted == batch.len() => {
                    self.highlights.state.record_accepted(id, &key, &book.annotation_id, &batch);
                    self.highlights.dirty = true;
                }
                Ok(accepted) => {
                    log::warn!("sync: clippings: the server took {accepted} of {}; keeping them", batch.len());
                    self.highlights.failed.insert(id.to_owned());
                    return Next::Book;
                }
                Err(e) => return self.highlights_failed(config, id, &e),
            }
        }
        self.highlights.unmark(id);
        log::info!("sync: clippings: sent a book, {changed} new or changed, {removed} removed");
        Next::Book
    }

    /// The key the server has the book's position under. `None` when that
    /// was another key (a renamed file): the book waits for its next push.
    fn pushed_key(&mut self, config: &Config, id: &str, path: &Path) -> Option<Key> {
        let key = match self.state.known_key(id, config.matching) {
            Some(key) => Some(key),
            None if path.is_file() => {
                let (key, changed) = self.ensure_key(config, id, path)?;
                if changed {
                    self.save();
                }
                Some(key)
            }
            None => self.state.last_key(id, config.matching),
        };
        key.filter(|_| self.state.pushed.contains_key(id))
    }

    fn highlights_failed(&mut self, config: &Config, id: &str, error: &SyncError) -> Next {
        log::info!("sync: clippings: {}", loggable(error));
        match error {
            // An invalid batch (its code is logged by the adapter).
            SyncError::Forbidden => self.highlights_refused(id),
            // Readest's answer for one.
            SyncError::Status(400) if config.preset == Preset::Readest => self.highlights_refused(id),
            SyncError::Status(404 | 405) => self.highlights_unsupported(),
            // Positions work, so it isn't the login, nor a Wi-Fi login page
            // answering everything with its own 200.
            SyncError::Unauthorized | SyncError::Unreadable if self.answered => self.highlights_unsupported(),
            // Maybe only this book's (a 500, a 413): another goes first next time.
            _ => {
                self.highlights.failed.insert(id.to_owned());
                Next::Stop
            }
        }
    }

    /// The server won't take one of the book's batches: the book leaves
    /// `due` until its highlights change or the next *Sync now*.
    fn highlights_refused(&mut self, id: &str) -> Next {
        self.highlights.unmark(id);
        self.highlights.state.refused.insert(id.to_owned());
        self.highlights.dirty = true;
        Next::Book
    }

    fn quitting(&self) -> bool {
        lock(&self.shared).quitting
    }

    fn highlights_unsupported(&mut self) -> Next {
        log::info!("sync: clippings: the server doesn't take highlights");
        self.highlights.state.unsupported = true;
        self.highlights.dirty = true;
        Next::Stop
    }

    /// Puts `unsupported` in `Status`, waking the UI when it changed.
    pub(super) fn publish_highlights(&self) {
        let state = &self.highlights.state;
        let unsupported = state.unsupported.then(|| state.login.clone());
        let waker = {
            let mut shared = lock(&self.shared);
            if shared.status.clippings_unsupported == unsupported {
                return;
            }
            shared.status.clippings_unsupported = unsupported;
            shared.waker.clone()
        };
        if let Some(waker) = waker {
            waker.wake();
        }
    }
}
