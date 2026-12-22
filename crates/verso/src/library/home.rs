//! A bounded display cache, never the authoritative reading position.
use super::format::TextFiles;
use super::{Book, Metadata};
use crate::store::BookState;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::PathBuf;

/// Maximum number of books a reader can pin to Home's Recent books row.
pub const MAX_PINNED: usize = 4;
/// Five recent candidates allow four recents even when the featured book is one
/// of them. One additional eligible resume candidate handles older unfinished books.
pub const RECENT_CANDIDATES: usize = 5;
/// Never-opened books kept while Home has no recents: two rows of four.
pub const SHELF: usize = 8;
/// One resume book plus either the recents or the shelf.
pub const MAX_BOOKS: usize = if RECENT_CANDIDATES > SHELF { RECENT_CANDIDATES + 1 } else { SHELF + 1 };

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Status {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reading_info: Option<Box<crate::reader::reading_info::ReadingInfo>>,
    pub has_position: bool,
    pub progress: u32,
    pub last_opened: u64,
    pub finished: bool,
    pub rereading: bool,
    pub did_not_finish: bool,
    pub hidden_from_continue: bool,
    pub pinned_at: u64,
}
impl From<&BookState> for Status {
    fn from(state: &BookState) -> Self {
        Self {
            reading_info: state.reading_info.clone(),
            has_position: !state.position.0.is_empty(),
            progress: state.progress.min(10000),
            last_opened: state.last_opened,
            finished: state.finished,
            rereading: state.finished && state.rereading,
            did_not_finish: state.did_not_finish && !state.finished,
            hidden_from_continue: state.hidden_from_continue,
            pinned_at: state.pinned_at,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// Reuses library display/cover/opening APIs. Source parsing fields are
    /// stripped; this Book must never replace an entry in the authoritative index.
    pub book: Book,
    pub status: Status,
}
impl Entry {
    pub fn new(book: &Book, state: &BookState) -> Self {
        Self::with_status(book, state.into())
    }
    pub fn with_status(book: &Book, status: Status) -> Self {
        Self { book: stripped(book), status }
    }
    #[cfg(test)]
    pub fn can_resume(&self) -> bool {
        self.keys().can_resume()
    }
    /// Pinned to Home's Recent books row, available, and not hidden or did-not-finish.
    pub fn is_pinned(&self) -> bool {
        self.keys().is_pinned()
    }
    /// Pinned, or opened, not hidden or did-not-finish, and still in progress (or being re-read): eligible for Recent books.
    pub fn can_recent(&self) -> bool {
        self.keys().can_recent()
    }
}

/// `book` without its source parsing fields. A struct literal without `..`,
/// so a new field of `Book` or `Metadata` must be decided here.
fn stripped(book: &Book) -> Book {
    let m = &book.metadata;
    Book {
        path: book.path.clone(),
        id: book.id.clone(),
        annotation_id: book.annotation_id.clone(),
        legacy_id: book.legacy_id.clone(),
        // Opening reads both (`open_book`); the fingerprint is a 64-char SHA-256.
        fingerprint: book.fingerprint.chars().take(64).collect(),
        fingerprint_attempted: book.fingerprint_attempted,
        stamp: book.stamp.clone(),
        metadata: Metadata {
            identifier: String::new(),
            title: m.title.chars().take(512).collect(),
            title_sort: String::new(),
            authors: m.authors.chars().take(512).collect(),
            language: m.language.chars().take(32).collect(),
            // Part of the cover key (a Markdown book's external cover is
            // stamped); dropped, never cut, if long: a cut path could be a
            // different valid one.
            cover: m.cover.clone().filter(|c| c.chars().count() <= 512),
            synopsis: m.synopsis,
            // The Continue reading card's Series slot reads these from Home,
            // without opening the book; kept, capped like the title.
            series: m.series.chars().take(128).collect(),
            series_index: m.series_index.chars().take(32).collect(),
            author_sort: String::new(),
            creators: Vec::new(),
            subjects: Vec::new(),
            length: m.length,
            page_progression: m.page_progression,
            // Read by the metadata read, persisted on the book below.
            drm_protected: m.drm_protected,
            version: m.version,
        },
        // Only whether there is one.
        error: book.error.as_ref().map(|_| String::new()),
        cover: book.cover.clone(),
        available: book.available,
        metadata_pending: book.metadata_pending,
        drm_protected: book.drm_protected,
    }
}

/// A Home candidate as selection sees it: a book and its reading status.
/// The full rebuild selects on borrowed books and builds an [`Entry`] only
/// for the winners.
pub(crate) trait Candidate {
    fn book(&self) -> &Book;
    fn status(&self) -> &Status;
    fn keys(&self) -> Keys<'_> {
        Keys { book: self.book(), status: self.status() }
    }
}
impl Candidate for Entry {
    fn book(&self) -> &Book {
        &self.book
    }
    fn status(&self) -> &Status {
        &self.status
    }
}
impl Candidate for (&Book, Status) {
    fn book(&self) -> &Book {
        self.0
    }
    fn status(&self) -> &Status {
        &self.1
    }
}

/// What selection reads: availability, error, path, stamp, id and status.
#[derive(Clone, Copy)]
pub(crate) struct Keys<'a> {
    book: &'a Book,
    status: &'a Status,
}
impl Keys<'_> {
    fn can_resume(self) -> bool {
        self.book.available
            && self.status.has_position
            && !self.status.did_not_finish
            && (!self.status.finished || self.status.rereading)
            && !self.status.hidden_from_continue
    }
    fn is_pinned(self) -> bool {
        self.book.available
            && self.status.pinned_at > 0
            && !self.status.did_not_finish
            && !self.status.hidden_from_continue
    }
    fn can_recent(self) -> bool {
        self.is_pinned()
            || (self.book.available
                && self.status.last_opened > 0
                && !self.status.did_not_finish
                && !self.status.hidden_from_continue
                && (!self.status.finished || self.status.rereading))
    }
    /// Never opened, readable and not finished or did-not-finish elsewhere.
    fn can_start(self) -> bool {
        self.book.available
            && self.status.last_opened == 0
            && !self.status.has_position
            && !self.status.finished
            && !self.status.did_not_finish
            && self.book.error.is_none()
    }
}

/// Library roots and text-file rules a [`Summary`]'s Library counts were built for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LibraryScope {
    pub roots: Vec<PathBuf>,
    pub text_files: bool,
    pub text_files_min_kb: u32,
    /// Whether the counts include the device store's books: false on a
    /// device without a store, so summaries saved before this field (which
    /// leave it out) still match there and aren't recounted.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub show_store_books: bool,
}
impl LibraryScope {
    /// `show_store_books`: the device has a store folder and its books are
    /// shown.
    pub fn new(roots: &[PathBuf], text_files: TextFiles, show_store_books: bool) -> Self {
        Self {
            roots: roots.to_vec(),
            text_files: text_files.show,
            text_files_min_kb: text_files.min_kb,
            show_store_books,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Summary {
    pub version: u32,
    /// A successful open can seed a usable partial cache before migration or
    /// after cache failure. Only a full background rebuild establishes history.
    #[serde(default)]
    pub complete: bool,
    pub books: Vec<Entry>,
    /// Cached top-level Library counts so Home renders its Library card without
    /// loading `library.json` or building `Collections` on startup.
    #[serde(default)]
    pub library_root_count: usize,
    #[serde(default)]
    pub library_folders: usize,
    #[serde(default)]
    pub library_books: usize,
    /// Library roots and text-file rules these counts were computed for.
    /// `None` on summaries written before this field existed.
    #[serde(default)]
    pub library_scope: Option<LibraryScope>,
}
impl Default for Summary {
    fn default() -> Self {
        Self {
            version: Self::VERSION,
            complete: false,
            books: Vec::new(),
            library_root_count: 0,
            library_folders: 0,
            library_books: 0,
            library_scope: None,
        }
    }
}
/// The book Continue reading features: the one opened last that can resume.
/// Pinned books sort first, so it isn't simply the first one.
fn resume_of<T: Candidate>(books: &[T]) -> Option<&T> {
    books
        .iter()
        .filter(|c| c.keys().can_resume())
        .max_by(|a, b| (a.status().last_opened, &a.book().id).cmp(&(b.status().last_opened, &b.book().id)))
}
impl Summary {
    /// 8: keeps each book's language, fingerprint and cover reference (7 blanked them).
    pub const VERSION: u32 = 8;
    pub fn set_library_counts(&mut self, (roots, folders, books): (usize, usize, usize)) {
        self.library_root_count = roots;
        self.library_folders = folders;
        self.library_books = books;
    }
    /// True when the cached Library counts were built for another scope
    /// (roots, text-file rules, store books) than `scope`. A complete summary
    /// without a scope (saved by an earlier version) is stale too, so it gets
    /// recounted once and its scope saved.
    pub fn library_counts_stale(&self, scope: &LibraryScope) -> bool {
        match &self.library_scope {
            Some(saved) => saved != scope,
            None => self.complete,
        }
    }
    pub fn valid(&self) -> bool {
        self.version == Self::VERSION
            && self.books.len() <= MAX_BOOKS
            && self.books.iter().all(|entry| !entry.book.id.is_empty())
            && self.books.iter().map(|entry| &entry.book.id).collect::<HashSet<_>>().len() == self.books.len()
    }
    pub fn resume(&self) -> Option<&Entry> {
        resume_of(&self.books)
    }
    pub fn pinned_count(&self) -> usize {
        self.books.iter().filter(|entry| entry.is_pinned()).count()
    }
    pub fn recents(&self, limit: usize) -> Vec<&Entry> {
        let featured = self.resume().map(|entry| &entry.book.id);
        self.books
            .iter()
            .filter(|entry| entry.can_recent() && Some(&entry.book.id) != featured)
            .take(limit.min(4))
            .collect()
    }
    /// Books to start with, newest first: only while there are no recents.
    pub fn shelf(&self, limit: usize) -> Vec<&Entry> {
        if !self.recents(1).is_empty() {
            return Vec::new();
        }
        self.books.iter().filter(|entry| entry.keys().can_start()).take(limit).collect()
    }
    /// Keeps the recents and the resume book. Without recents it also keeps
    /// never-opened books, so an empty selection means an empty library.
    pub fn select(candidates: impl IntoIterator<Item = Entry>) -> Self {
        Self { books: select(candidates), ..Default::default() }
    }
}

/// [`Summary::select`] over any candidates, in the order Home keeps them.
pub(crate) fn select<T: Candidate>(candidates: impl IntoIterator<Item = T>) -> Vec<T> {
    let mut books: Vec<_> = candidates.into_iter().filter(|c| c.book().available).collect();
    // Sort by recent-row priority: pinned books first (by pinned_at), then by last_opened.
    // Deduplicate on the same order so the newest copy wins.
    let pin = |c: &T| if c.keys().is_pinned() { c.status().pinned_at } else { 0 };
    books.sort_by(|a, b| {
        (pin(b), b.status().last_opened, &b.book().id).cmp(&(pin(a), a.status().last_opened, &a.book().id))
    });
    let first: Vec<bool> = {
        let mut seen = HashSet::new();
        books.iter().map(|c| seen.insert(c.book().id.as_str())).collect()
    };
    let mut first = first.into_iter();
    books.retain(|_| first.next().unwrap_or(false));
    let resume = resume_of(&books).map(|c| c.book().id.clone());
    let is_resume = |c: &T| Some(&c.book().id) == resume.as_ref();
    let (mut books, mut rest): (Vec<_>, Vec<_>) =
        books.into_iter().partition(|c| c.keys().can_recent() || is_resume(c));
    let mut recent = 0;
    books.retain(|c| {
        let keep_recent = c.keys().can_recent() && recent < RECENT_CANDIDATES;
        recent += usize::from(keep_recent);
        keep_recent || is_resume(c)
    });
    if books.iter().all(is_resume) {
        // Newest first, the order pre-layout prepares unopened books in.
        let newest = |c: &T| (c.book().stamp.modified_secs, c.book().stamp.modified_nanos);
        let start = |c: &T| c.keys().can_start();
        rest.sort_by(|a, b| (!start(a), newest(b), &a.book().path).cmp(&(!start(b), newest(a), &b.book().path)));
        books.extend(rest.into_iter().take(SHELF));
    }
    books
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{document::Position, library::selection_tests::book};

    #[test]
    fn older_resume_is_retained_while_hidden_finished_and_dnf_books_are_excluded() {
        let mut entries: Vec<_> = (0..30)
            .map(|id| {
                Entry::new(
                    &book(id),
                    &BookState {
                        position: if id == 0 { Position("saved".into()) } else { Position::default() },
                        last_opened: id as u64 + 1,
                        finished: (20..25).contains(&id),
                        did_not_finish: id == 18,
                        hidden_from_continue: id == 19,
                        ..Default::default()
                    },
                )
            })
            .collect();
        // Finished books stay out of Recent books unless actively re-reading.
        entries[24].status.rereading = true;
        entries[28].book.available = false;
        entries.push(entries[29].clone());
        let summary = Summary::select(entries);
        assert!(summary.valid());
        assert_eq!(summary.books.len(), RECENT_CANDIDATES + 1);
        assert_eq!(summary.resume().unwrap().book.id, "0");
        assert_eq!(summary.recents(4).iter().map(|e| e.book.id.as_str()).collect::<Vec<_>>(), ["29", "27", "26", "25"]);
        assert!(summary.books.iter().any(|e| e.book.id == "24"), "re-reading finished book stays eligible");
        assert!(!summary.books.iter().any(|e| e.book.id == "23"), "finished book is excluded from recents");
        assert!(!summary.books.iter().any(|e| e.book.id == "19"), "hidden book is excluded from recents");
        assert!(!summary.books.iter().any(|e| e.book.id == "18"), "did-not-finish book is excluded from recents");
        assert!(!Entry::new(&book(18), &BookState { did_not_finish: true, ..Default::default() }).keys().can_start());
        assert!(!serde_json::to_string(&summary).unwrap().contains("saved"));
    }

    #[test]
    fn a_rereading_finished_book_can_resume_and_a_finished_one_cannot() {
        let state = BookState { position: Position("p".into()), last_opened: 3, finished: true, ..Default::default() };
        assert!(!Entry::new(&book(1), &state).can_resume());
        let rereading = BookState { rereading: true, ..state.clone() };
        assert!(Entry::new(&book(1), &rereading).can_resume());
        assert!(!Entry::new(&book(1), &BookState { hidden_from_continue: true, ..rereading }).can_resume());
        // Re-reading means nothing without finished.
        let stray = BookState { finished: false, rereading: true, ..state };
        assert!(!Entry::new(&book(1), &stray).status.rereading);
    }

    #[test]
    fn never_opened_books_stay_until_there_are_recents_newest_first() {
        let opened = |id, at| {
            let state = BookState { position: Position("p".into()), last_opened: at, ..Default::default() };
            Entry::new(&book(id), &state)
        };
        let mut unopened: Vec<_> = (0..10).map(|id| Entry::new(&book(id), &BookState::default())).collect();
        unopened[9].status.finished = true;
        unopened[8].book.error = Some(String::new());
        let ids = |s: &Summary| s.books.iter().map(|e| e.book.id.clone()).collect::<Vec<_>>();
        let summary = Summary::select(unopened.clone());
        assert_eq!(ids(&summary), ["7", "6", "5", "4", "3", "2", "1", "0"]);
        assert_eq!(Summary::select(summary.books.clone()), summary, "a save selects from the summary's own books");
        assert_eq!(summary.shelf(3).iter().map(|e| e.book.id.as_str()).collect::<Vec<_>>(), ["7", "6", "5"]);
        // Books that can't be started still say the library has books.
        let unreadable = Summary::select(unopened[8..].to_vec());
        assert_eq!(ids(&unreadable), ["9", "8"]);
        assert!(unreadable.shelf(8).is_empty());
        // The first book opened leaves them; a finished book doesn't displace the shelf.
        let mut books = summary.books.clone();
        books.push(opened(7, 5));
        books.rotate_right(1);
        let one = Summary::select(books);
        assert!(one.valid() && one.resume().is_some_and(|e| e.book.id == "7"));
        assert_eq!(ids(&one), ["7", "6", "5", "4", "3", "2", "1", "0"]);
        assert_eq!(one.shelf(8).len(), 7, "the opened book left the shelf");
        let mut finished_other = one.books.clone();
        let mut done = opened(6, 9);
        done.status.finished = true;
        finished_other.insert(0, done);
        let with_finished = Summary::select(finished_other);
        assert!(with_finished.recents(4).is_empty() && with_finished.shelf(8).len() == 6);
        // A second unfinished book becomes a recent and hides the shelf.
        let mut books = one.books.clone();
        books.insert(0, opened(6, 9));
        assert_eq!(ids(&Summary::select(books)), ["6", "7"]);
        // Full: the resume book and a whole shelf.
        let full = Summary::select(unopened.iter().cloned().chain([opened(20, 5)]));
        assert!(full.valid() && full.books.len() == MAX_BOOKS && full.recents(4).is_empty());
        unopened.iter_mut().for_each(|e| e.book.available = false);
        assert!(Summary::select(unopened).books.is_empty());
    }

    #[test]
    fn featured_recent_is_excluded() {
        let state = BookState { position: Position("anchor".into()), last_opened: 7, ..Default::default() };
        let summary = Summary::select([Entry::new(&book(1), &state), Entry::new(&book(2), &state)]);
        assert_eq!(summary.resume().unwrap().book.id, "2");
        assert_eq!(summary.recents(4)[0].book.id, "1");
    }

    #[test]
    fn pinned_books_lead_recents_by_pin_time_and_skip_when_featured() {
        let entry = |id, opened, pinned_at, finished, dnf, hidden| {
            Entry::new(
                &book(id),
                &BookState {
                    position: if opened > 0 { Position("p".into()) } else { Position::default() },
                    last_opened: opened,
                    pinned_at,
                    finished,
                    did_not_finish: dnf,
                    hidden_from_continue: hidden,
                    ..Default::default()
                },
            )
        };
        fn ids(entries: Vec<&Entry>) -> Vec<&str> {
            entries.into_iter().map(|e| e.book.id.as_str()).collect()
        }
        // Unopened (1) and finished (2) pinned books lead by pinned_at, while
        // the most recently opened unfinished book (5) stays in Continue reading.
        let summary = Summary::select([
            entry(1, 0, 100, false, false, false),
            entry(2, 10, 200, true, false, false),
            entry(3, 50, 0, false, false, false),
            entry(4, 60, 0, false, false, false),
            entry(5, 90, 0, false, false, false),
            entry(6, 40, 300, false, true, false),
            entry(7, 45, 400, false, false, true),
        ]);
        assert!(summary.valid());
        assert_eq!(summary.resume().unwrap().book.id, "5");
        assert_eq!(summary.pinned_count(), 2);
        assert_eq!(ids(summary.recents(4)), ["2", "1", "4", "3"]);
        // When a pinned book is also Continue reading, it shows only there and
        // its slot in Recent books goes to the next candidate.
        let featured_pin = Summary::select([
            entry(1, 500, 100, false, false, false),
            entry(2, 10, 200, false, false, false),
            entry(3, 20, 300, false, false, false),
            entry(4, 30, 400, false, false, false),
            entry(5, 40, 0, false, false, false),
        ]);
        assert_eq!(featured_pin.resume().unwrap().book.id, "1");
        assert_eq!(ids(featured_pin.recents(4)), ["4", "3", "2", "5"]);
    }

    /// `select` against a brute-force oracle for the documented rules:
    /// unavailable books are filtered, duplicates keep the copy sorting first
    /// by (pinned_at desc, last_opened desc, id desc), at most
    /// `RECENT_CANDIDATES` recents plus the resume book are kept (or, with no
    /// recents, a shelf of never-opened books), and re-selecting a summary is
    /// a no-op. The resume book is the `can_resume` entry with the greatest
    /// (last_opened, id); recents exclude it and cap at four.
    #[tear_pbt::test]
    fn select_matches_the_documented_selection_oracle() {
        use tear_pbt::prelude::*;

        // One generated candidate: a pool of four ids (duplicates forced),
        // tiny timestamps and every flag combination independent, so copies of
        // one id usually differ in some field. `error` and the stamp feed the
        // shelf ordering (`can_start`, newest first).
        #[derive(Clone, Debug)]
        struct Cand {
            id: String,
            available: bool,
            has_position: bool,
            progress: u32,
            last_opened: u64,
            pinned_at: u64,
            finished: bool,
            rereading: bool,
            did_not_finish: bool,
            hidden_from_continue: bool,
            error: bool,
            modified_secs: u64,
            modified_nanos: u32,
        }
        impl Cand {
            fn entry(&self) -> Entry {
                let mut book = book(0);
                book.id = self.id.clone();
                book.path = format!("/books/{}.epub", self.id).into();
                book.available = self.available;
                book.error = self.error.then(String::new);
                book.stamp.modified_secs = self.modified_secs;
                book.stamp.modified_nanos = self.modified_nanos;
                Entry {
                    book,
                    status: Status {
                        reading_info: None,
                        has_position: self.has_position,
                        progress: self.progress,
                        last_opened: self.last_opened,
                        finished: self.finished,
                        rereading: self.rereading,
                        did_not_finish: self.did_not_finish,
                        hidden_from_continue: self.hidden_from_continue,
                        pinned_at: self.pinned_at,
                    },
                }
            }
            // The documented predicates, restated from the `Entry` docs (the
            // `available` conjunct is `select`'s filter, applied before them).
            fn can_resume(&self) -> bool {
                self.has_position
                    && !self.did_not_finish
                    && (!self.finished || self.rereading)
                    && !self.hidden_from_continue
            }
            fn is_pinned(&self) -> bool {
                self.pinned_at > 0 && !self.did_not_finish && !self.hidden_from_continue
            }
            fn can_recent(&self) -> bool {
                self.is_pinned()
                    || (self.last_opened > 0
                        && !self.did_not_finish
                        && !self.hidden_from_continue
                        && (!self.finished || self.rereading))
            }
            fn can_start(&self) -> bool {
                self.last_opened == 0 && !self.has_position && !self.finished && !self.did_not_finish && !self.error
            }
            // Recent-row priority: pinned first by pinned_at, then last_opened.
            // Ids are equal within one duplicate group, so the id tie-break of
            // the spec never decides between copies.
            fn pin_key(&self) -> (u64, u64) {
                (if self.is_pinned() { self.pinned_at } else { 0 }, self.last_opened)
            }
        }

        fn cand_gen() -> tear_pbt::r#gen::Gen<Cand> {
            // `gen::tuple` stops at arity 8, so the flags come in a second tuple.
            let flag = r#gen::bool();
            let head = r#gen::tuple((
                r#gen::constant_from(["a".to_string(), "b".to_string(), "c".to_string(), "d".to_string()]),
                flag.clone(),
                flag.clone(),
                r#gen::u32_range(0..=3u32),
                r#gen::u64_range(0..=3u64),
                r#gen::u64_range(0..=3u64),
            ));
            let flags = r#gen::tuple((
                flag.clone(),
                flag.clone(),
                flag.clone(),
                flag.clone(),
                flag.clone(),
                r#gen::u64_range(0..=2u64),
                r#gen::u32_range(0..=2u32),
            ));
            r#gen::tuple((head, flags)).map(
                |(
                    (id, available, has_position, progress, last_opened, pinned_at),
                    (finished, rereading, dnf, hidden, error, secs, nanos),
                )| Cand {
                    id,
                    available,
                    has_position,
                    progress,
                    last_opened,
                    pinned_at,
                    finished: finished && !dnf,
                    rereading: rereading && finished && !dnf,
                    did_not_finish: dnf,
                    hidden_from_continue: hidden,
                    error,
                    modified_secs: secs,
                    modified_nanos: nanos,
                },
            )
        }

        // The oracle: filter unavailable, keep each id's pin-first copy, order
        // by (pin, last_opened, id) desc, keep the first RECENT_CANDIDATES
        // recents plus the resume book, else append up to SHELF shelf books
        // (can_start first, then newest stamp, then path).
        fn oracle(cands: &[Cand]) -> Vec<String> {
            use std::collections::HashMap;
            let mut best: HashMap<&str, &Cand> = HashMap::new();
            for c in cands.iter().filter(|c| c.available) {
                let keep = match best.get(c.id.as_str()) {
                    Some(old) => c.pin_key() > old.pin_key(),
                    None => true,
                };
                if keep {
                    best.insert(c.id.as_str(), c);
                }
            }
            let mut deduped: Vec<&Cand> = best.into_values().collect();
            deduped.sort_by(|a, b| (b.pin_key(), &b.id).cmp(&(a.pin_key(), &a.id)));
            let resume = deduped
                .iter()
                .filter(|c| c.can_resume())
                .max_by(|a, b| (a.last_opened, &a.id).cmp(&(b.last_opened, &b.id)));
            let resume_id = resume.map(|c| c.id.clone());
            let mut recents_seen = 0usize;
            let mut kept: Vec<&Cand> = Vec::new();
            let mut rest: Vec<&Cand> = Vec::new();
            for c in deduped {
                let is_resume = resume_id.as_deref() == Some(c.id.as_str());
                if c.can_recent() || is_resume {
                    if c.can_recent() && recents_seen < RECENT_CANDIDATES {
                        recents_seen += 1;
                        kept.push(c);
                    } else if is_resume {
                        kept.push(c);
                    }
                } else {
                    rest.push(c);
                }
            }
            if kept.iter().all(|c| resume_id.as_deref() == Some(c.id.as_str())) {
                rest.sort_by(|a, b| {
                    let newest = |c: &Cand| (c.modified_secs, c.modified_nanos);
                    let path = |c: &Cand| format!("/books/{}.epub", c.id);
                    (!a.can_start(), newest(b), path(a)).cmp(&(!b.can_start(), newest(a), path(b)))
                });
                kept.extend(rest.into_iter().take(SHELF));
            }
            kept.iter().map(|c| c.id.clone()).collect()
        }

        let inputs = r#gen::vec(cand_gen(), 0..=14);
        tear_pbt::property(inputs, |cx, cands| {
            let _ = cx;
            let entries: Vec<Entry> = cands.iter().map(Cand::entry).collect();
            let summary = Summary::select(entries.iter().cloned());
            let ids: Vec<&str> = summary.books.iter().map(|e| e.book.id.as_str()).collect();
            let want = oracle(&cands);
            prop_assert_eq!(ids, want.iter().map(String::as_str).collect::<Vec<_>>(), "select summary ids");

            prop_assert!(summary.valid(), "select output invalid: {ids:?}");
            prop_assert_eq!(summary.version, Summary::VERSION, "select output version");
            prop_assert!(summary.books.iter().all(|e| e.book.available), "unavailable book kept: {ids:?}");
            prop_assert!(summary.books.len() <= MAX_BOOKS, "over MAX_BOOKS: {ids:?}");
            let recent_count = summary.books.iter().filter(|e| e.can_recent()).count();
            prop_assert!(recent_count <= RECENT_CANDIDATES, "{recent_count} recents kept: {ids:?}");
            if let Some(resume) = summary.resume() {
                let resume_id = resume.book.id.clone();
                prop_assert!(ids.contains(&resume_id.as_str()), "resume {resume_id} not kept: {ids:?}");
                prop_assert!(
                    !summary.recents(4).iter().any(|e| e.book.id == resume_id),
                    "recents contain the resume book {resume_id}"
                );
            }
            prop_assert!(summary.recents(4).len() <= 4, "recents(4) over the cap of 4");

            // Re-selecting a summary's own books changes nothing: a save
            // reselects this way, so drift here would churn home.json.
            prop_assert_eq!(Summary::select(summary.books.clone()), summary, "select not idempotent");
        })
        .check();
    }

    #[test]
    fn entry_strips_source_fields_and_bounds_language_and_fingerprint() {
        let mut b = book(1);
        b.metadata.authors = "Brandon Sanderson".into();
        b.metadata.series = "Mistborn".into();
        b.metadata.series_index = "3.0".into();
        b.metadata.author_sort = "Sanderson, Brandon".into();
        b.metadata.creators = vec![crate::library::Creator { name: "Brandon Sanderson".into(), sort: String::new() }];
        b.metadata.subjects = vec!["Fantasy".into()];
        b.metadata.language = "x".repeat(40);
        b.fingerprint = "f".repeat(80);
        let entry = Entry::new(&b, &BookState::default());
        assert_eq!(entry.book.metadata.title, "Title 1");
        assert_eq!(entry.book.metadata.authors, "Brandon Sanderson");
        // The card's series slot: kept, bounded like the other shown fields.
        assert_eq!(
            (entry.book.metadata.series.as_str(), entry.book.metadata.series_index.as_str()),
            ("Mistborn", "3.0")
        );
        assert!(entry.book.metadata.author_sort.is_empty());
        assert!(entry.book.metadata.creators.is_empty() && entry.book.metadata.subjects.is_empty());
        // Opening a Home book reads these two, so they stay, bounded.
        assert_eq!((entry.book.metadata.language.len(), entry.book.fingerprint.len()), (32, 64));
        // The cover reference stays, so a Markdown book's external cover gives
        // the summary the same cover key (and sleep cover file) as the full record.
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.md"), "x").unwrap();
        std::fs::write(dir.path().join("c.png"), "png").unwrap();
        b.path = dir.path().join("a.md");
        b.metadata.cover = Some("c.png".into());
        let key = |b: &Book| crate::library::covers::key(b, crate::gfx::ColorMode::Gray8, false);
        assert_eq!(key(&Entry::new(&b, &BookState::default()).book), key(&b));
        assert_ne!(key(&b), key(&Book { metadata: Metadata { cover: None, ..b.metadata.clone() }, ..b.clone() }));
        b.metadata.cover = Some("c".repeat(513));
        assert!(Entry::new(&b, &BookState::default()).book.metadata.cover.is_none());
        b.metadata.series = "s".repeat(200);
        b.metadata.series_index = "9".repeat(40);
        let capped = Entry::new(&b, &BookState::default()).book;
        assert_eq!((capped.metadata.series.chars().count(), capped.metadata.series_index.chars().count()), (128, 32));
    }
}
