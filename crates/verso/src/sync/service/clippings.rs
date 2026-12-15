//! Sending highlights: the part of `verso-sync` that owns
//! `sync-clippings.json` and uploads to a server's clippings API
//! (`sync::clippings` builds the items). Upload only.
//!
//! - [`Job::Annotated`](super::Job::Annotated) marks a book `due` before the
//!   Off and login gates, with no network. Marks made while the file can't be
//!   read are kept and merged in once it can.
//! - Highlights go last in a job, after the positions, the pull and *Sync
//!   now*'s answer, and only when those reached the server. Outside *Sync
//!   now* a job sends at most [`BOOKS_PER_JOB`] books. Only a book whose
//!   position the server has (`State::pushed`) is sent, under that key.
//!   Quitting stops them after the request under way, so the jobs behind
//!   are saved in the time exit gives.
//! - What is about to be sent is saved before the first request
//!   (`ClippingsState::record_sending`): a crash or a lost answer leaves
//!   entries whose digest matches nothing, so they are sent again, or removed
//!   if the highlight is gone by then. Sending an item twice is harmless.
//! - Jobs run one at a time, so an edit made during its book's send marks the
//!   book due again after that send has cleared the mark.
//! - The first job that reaches the server with the switch on marks every
//!   highlighted library book due (`backfilled`), but not at sleep.
//! - No result here reaches `outcome()`: *Sync now*'s answer,
//!   `Status::last`, the back-off and the 401 stop are the positions'. The
//!   log gets counts and statuses, never text, titles, ids or keys.
use super::{Config, Key, SyncError, Worker, lock, loggable};
use crate::annotations::{self, Annotation};
use crate::sync::clippings::{ClippingsState, Item, batches, build_items, diff};
use crate::sync::syncable;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// How many books' highlights one job sends outside *Sync now*: a close or
/// a wake holds Wi-Fi meanwhile.
pub(super) const BOOKS_PER_JOB: usize = 5;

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

    /// The switch was turned on: the next job that reaches the server marks
    /// every highlighted book due again, for what changed while it was off.
    pub(super) fn highlights_on(&mut self) {
        self.highlights.switch_on();
        self.highlights.save();
    }

    pub(super) fn highlights_login(&mut self, login: &str) {
        if self.highlights.loaded {
            self.highlights.dirty |= self.highlights.state.for_login(login);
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
    /// and at most `limit`.
    pub(super) fn send_highlights(&mut self, config: &Config, limit: Option<usize>, open: Option<&str>) {
        self.backfill_highlights(config);
        if self.highlights_due(config) {
            self.send_due(config, limit.unwrap_or(usize::MAX), open);
        }
        self.highlights_rechecked();
    }

    /// Saves and shows what this job found out.
    pub(super) fn highlights_rechecked(&mut self) {
        self.highlights.save();
        self.publish_highlights();
    }

    fn send_due(&mut self, config: &Config, limit: usize, open: Option<&str>) {
        if self.in_time().is_err() {
            return;
        }
        let Some(library) = (self.hooks.highlights.library)() else { return };
        let gone: Vec<String> = (self.highlights.state.due.iter())
            .filter(|id| !library.get(*id).is_some_and(|book| syncable(&book.path)))
            .cloned()
            .collect();
        if !gone.is_empty() {
            log::info!("sync: clippings: dropping {} books not in the library", gone.len());
            gone.iter().for_each(|id| self.highlights.unmark(id));
        }
        let state = &self.highlights;
        let mut ids: Vec<String> =
            state.state.due.iter().filter(|id| self.state.pushed.contains_key(*id)).cloned().collect();
        // A book that keeps failing mustn't hold up the others.
        ids.sort_by_key(|id| (open != Some(id.as_str()), state.unread.contains(id) || state.failed.contains(id)));
        for id in ids.iter().take(limit) {
            if self.in_time().is_err() || self.quitting() {
                log::info!("sync: clippings: out of time before sleep or quitting");
                return;
            }
            let next = self.send_book(config, id, &library[id]);
            self.highlights.save();
            if matches!(next, Next::Stop) {
                return;
            }
        }
    }

    fn send_book(&mut self, config: &Config, id: &str, book: &LibraryBook) -> Next {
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
        let state = &mut self.highlights.state;
        let items = build_items(&records, state.removed.get(id));
        let diff = diff(items, &state.sent_digests(id, &key, &book.annotation_id));
        let (changed, removed) = (diff.upserts.len(), diff.removals.len());
        if changed + removed > 0 {
            state.record_sending(id, &key, &book.annotation_id, &diff);
            self.highlights.dirty = true;
            if !self.highlights.save() {
                return Next::Stop;
            }
        }
        for batch in batches(diff.upserts.into_iter().chain(diff.removals.into_iter().map(Item::removal))) {
            if self.quitting() {
                return Next::Stop;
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
                Err(e) => return self.highlights_failed(id, &e),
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

    fn highlights_failed(&mut self, id: &str, error: &SyncError) -> Next {
        log::info!("sync: clippings: {}", loggable(error));
        match error {
            // An invalid batch (its code is logged by the adapter).
            SyncError::Forbidden => {
                self.highlights.unmark(id);
                self.highlights.state.refused.insert(id.to_owned());
                self.highlights.dirty = true;
                Next::Book
            }
            SyncError::Status(404 | 405) | SyncError::Unreadable => self.highlights_unsupported(),
            // The login works for positions, so it isn't the login.
            SyncError::Unauthorized if self.answered => self.highlights_unsupported(),
            // Maybe only this book's (a 500, a 413): another goes first next time.
            _ => {
                self.highlights.failed.insert(id.to_owned());
                Next::Stop
            }
        }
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
