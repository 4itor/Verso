//! One service per Store family, with independent cancellable client mailboxes.
//! Discovery is lazy; edits and durable writes share the lookup command queue.
//!
//! A lookup probes, per dictionary in order, an all-Han window's split word
//! first (bidirectional maximum matching), then the context spans (longest
//! covering or forward phrase; architecture.md §5 "Lookup"), answered from
//! the same memo, then the tapped word alone: exact, base forms, and — as a
//! second pass over the dictionaries that missed — compound parts. The
//! first definition found is published at once; the rest follow without
//! replacing it.
//!
//! Deleting a native dictionary (`Command::Delete`, for the web app and the
//! Kindle screen) also runs here: rescan to close its handles, remove the
//! files with the `.ifo` last (a failure leaves it listed), forget it in
//! every set, rescan.
use super::{
    COMPANION_EXTS, Catalog, ContextWindow, Dictionary, Entry, Hits, Source, SourceStatus,
    downloads::{self, Folder},
    forms::{self, WordForms, WordFormsStatus},
    sets::{DEFAULT, Edit, Preferences, Selection, Set},
};
use super::{Probe, dictzip::Definitions};
use crate::i18n::L10n;
use crate::{
    platform::Waker,
    store::{Store, atomic_bytes, default_dictionary_folders},
};
use std::path::{Path, PathBuf};
use std::sync::{
    Arc, Condvar, Mutex,
    atomic::{AtomicBool, AtomicU64, Ordering},
    mpsc,
};
use std::time::Duration;
use verso_update::Pack;

/// Shown when a matched entry can't be read; details live in management.
const UNREADABLE: &str = "Couldn’t read this entry. Open Manage dictionaries for details.";
/// How long a search may run before it publishes status-only progress
/// ("Searching…", index preparation). A first definition never waits for
/// this: it is published as soon as it is rendered. Why: most searches finish
/// sooner, and on e-ink a status shown briefly and then replaced is an extra
/// panel update.
const PROGRESS_DELAY: std::time::Duration = std::time::Duration::from_millis(150);
/// Every file we write must fit the same bound used when reopening it.
const PREFERENCES_LIMIT: usize = 1024 * 1024;

/// How a base-form or compound-part definition was found, for the line
/// above it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BaseForms {
    /// The query as submitted, which the lookup field may no longer show.
    pub query: String,
    /// Distinct base forms shown, from one to three, or the two parts.
    pub count: usize,
    /// The entries are the parts of a compound query, modifier first.
    pub parts: bool,
}

/// The outcome of a lookup. Discovery problems are not states: they arrive as
/// `Reply::warnings` next to whatever the working sources found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    Definition {
        entries: Vec<Entry>,
        /// Present only when the definition is for base forms or parts of
        /// the query.
        base_forms: Option<BaseForms>,
    },
    Missing,
    Disabled,
    NoResult,
    /// The dictionary itself could not be read.
    Error(String),
}
/// Index hits only: definitions are loaded for the selected dictionary.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Match {
    pub dictionary: String,
    pub hits: Hits,
    /// The text this dictionary matched: the query, or a longer span of the
    /// lookup's context.
    pub query: String,
    /// The context units it covers; `None` for a lookup without context.
    /// Each dictionary finds its own longest match, so this can differ
    /// between matches.
    pub units: Option<std::ops::Range<usize>>,
}
impl Match {
    pub fn headwords(&self) -> Vec<String> {
        let mut words = Vec::new();
        for (word, _, _) in &self.hits.records {
            if !words.contains(word) {
                words.push(word.clone());
            }
        }
        words
    }
}
#[derive(Clone)]
struct Session {
    active_set: String,
    /// The query's word-form languages, for retrying a failed read.
    form_languages: Vec<String>,
    matches: Vec<Match>,
    revision: u64,
}
#[derive(Clone)]
pub struct Reply {
    pub id: u64,
    pub matches: Vec<Match>,
    pub complete: bool,
    /// The dictionary whose index is being built; never inferred from a delay.
    pub preparing: Option<String>,
    /// Catalog replies only: dictionaries whose index must be built first.
    pub unprepared: Vec<String>,
    /// Catalog replies only: the active set's saved dictionaries that are not
    /// on disk now, in set order.
    pub missing: Vec<String>,
    pub dictionaries: Vec<Dictionary>,
    /// The native source first, then external folders in configured order.
    pub sources: Vec<Source>,
    /// Source and configuration problems; the screen words them.
    pub warnings: Vec<Warning>,
    pub selected: Option<String>,
    pub sets: Vec<Set>,
    pub active_set: String,
    pub change_error: Option<String>,
    /// Catalog replies only: every word-form language and its source or error.
    pub word_forms: Vec<WordFormsStatus>,
    /// `None` answers a catalog request.
    pub state: Option<State>,
    pub save_error: Option<PrefsError>,
}
enum Command {
    Lookup {
        request: Request,
        query: String,
        selection: Selection,
        context: Option<ContextWindow>,
        rescan: bool,
    },
    Catalog {
        request: Request,
        set: String,
        rescan: bool,
    },
    Edit {
        request: Request,
        edit: Edit,
    },
    Retry {
        request: Request,
        set: String,
        dictionary: String,
    },
    Open {
        request: Request,
        dictionary: String,
    },
    Prepare {
        ticket: u64,
        selection: Selection,
    },
    Release,
    Unload,
    Close {
        id: String,
        done: mpsc::Sender<()>,
    },
    /// A downloaded pack unpacked in `staged`, to swap in.
    Install {
        pack: Box<Pack>,
        staged: PathBuf,
        done: mpsc::Sender<Result<(), String>>,
    },
    Remove {
        id: String,
        done: mpsc::Sender<Result<(), String>>,
    },
    /// Deletes one native dictionary's files. `done` answers a caller that
    /// waits (the web app); a screen requests it like `Retry` and gets the
    /// catalog by mailbox, so either or both may be set.
    Delete {
        request: Option<Request>,
        set: String,
        dictionary: String,
        done: Option<mpsc::Sender<Result<String, DeleteError>>>,
    },
    Rescan,
    Flush(mpsc::Sender<Result<(), String>>),
    Stop,
}
struct Mailbox {
    result: Mutex<Option<Reply>>,
    ready: Condvar,
    session: Mutex<Option<Session>>,
    latest: AtomicU64,
    waker: Waker,
}
struct Request {
    id: u64,
    mailbox: Arc<Mailbox>,
    revision: u64,
}
/// The only owner of dictionary backends and preferences. Store creates this
/// on first use and retains it across screen/client lifetimes.
pub struct Service {
    tx: mpsc::Sender<Command>,
    /// Cancels obsolete searches on preferences or rescan.
    revision: Arc<AtomicU64>,
    /// Cancels every running command, including another client's, at shutdown.
    stopped: Arc<AtomicBool>,
    folders: Arc<AtomicU64>,
    /// Commands sent other than Prepare, which a running Prepare yields to.
    sent: Arc<AtomicU64>,
    /// Edits sent and not yet applied, and whether the last save failed:
    /// a flush with neither has nothing to wait for.
    unsaved: Arc<AtomicU64>,
    save_failed: Arc<AtomicBool>,
}
/// A screen's client, not a separate thread. Its replies and cancellation are
/// private; a Settings catalog can never replace a reader lookup.
/// How long closing a book or quitting waits for dictionary edits to save.
pub const FLUSH_WAIT: Duration = Duration::from_secs(2);

/// What a bounded flush found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flushed {
    Saved,
    /// The thread is still busy; the edits stay queued behind it.
    StillSaving,
}

pub struct Worker {
    service: Arc<Service>,
    mailbox: Arc<Mailbox>,
    /// Set by a lookup or warm-up: closing this client then frees the open
    /// Hunspell dictionary, so screens that never look words up (Library,
    /// Settings) don't keep it in memory.
    looked_up: AtomicBool,
}

/// A source or configuration problem. The worker keeps these across
/// replies, so it hands over what went wrong and the screen words it in
/// the language it draws in: a language switch never shows the old one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Warning {
    /// The dictionary folder settings couldn't be read.
    FolderSettings(String),
    /// A folder the user added isn't there.
    FolderAbsent(PathBuf),
    /// A folder holds more dictionaries than Verso reads.
    FolderLimit(PathBuf),
    /// New dictionaries couldn't be added to the sets.
    SetsNotAdded(PrefsError),
    /// The preference file couldn't be read.
    PrefsUnreadable(String),
    /// Error detail shown as it is (an unreadable folder, a dictionary's
    /// read error).
    Plain(String),
}
impl Warning {
    pub fn text(&self, l10n: L10n) -> String {
        let folder = |path: &Path| path.display().to_string();
        match self {
            Self::FolderSettings(e) => l10n.fmt("dicts-warn-folder-settings", &[("error", e.as_str().into())]),
            Self::FolderAbsent(path) => l10n.fmt("dicts-warn-folder-absent", &[("folder", folder(path).into())]),
            Self::FolderLimit(path) => l10n.fmt("dicts-warn-folder-limit", &[("folder", folder(path).into())]),
            Self::SetsNotAdded(e) => l10n.fmt("dicts-warn-sets-not-added", &[("error", e.text(l10n).into())]),
            Self::PrefsUnreadable(e) => l10n.fmt("dicts-warn-prefs-unreadable", &[("error", e.as_str().into())]),
            Self::Plain(text) => text.clone(),
        }
    }
}

/// Source and configuration problems worth showing. An absent native or
/// default folder is an ordinary empty installation; an absent folder the
/// user added is reported.
pub fn warnings(sources: &[Source], config_error: Option<&str>) -> Vec<Warning> {
    let defaults = default_dictionary_folders();
    let config = config_error.map(|e| Warning::FolderSettings(e.to_owned()));
    let sources = sources.iter().filter_map(|s| match &s.status {
        SourceStatus::Available => None,
        SourceStatus::Absent if s.native || s.downloads || defaults.contains(&s.root) => None,
        SourceStatus::Absent => Some(Warning::FolderAbsent(s.root.clone())),
        SourceStatus::Unreadable(e) => Some(Warning::Plain(e.clone())),
        SourceStatus::LimitReached => Some(Warning::FolderLimit(s.root.clone())),
    });
    config.into_iter().chain(sources).collect()
}

/// Everything the worker thread owns.
struct Inner {
    store: Store,
    prefs_path: std::path::PathBuf,
    preferences: Preferences,
    folders_seen: u64,
    active_set: String,
    /// The last discovered catalog. When stale it is only used to apply
    /// preference changes, never published.
    catalog: Catalog,
    warnings: Vec<Warning>,
    fresh: bool,
    /// Indexes opened since the last discovery, kept across lookups: a file
    /// handle each, so a search no longer reopens and revalidates every
    /// dictionary. Discovery, Retry and a failed read drop them.
    probes: std::collections::HashMap<String, Probe>,
    /// The one open definitions file, for the dictionary last shown; it keeps
    /// up to eight decompressed blocks. Closing the lookup releases it.
    definitions: Option<(String, Definitions)>,
    save_error: Option<PrefsError>,
    /// The query that failed in each dictionary.
    failed_queries: std::collections::HashMap<String, FailedQuery>,
    /// Base-form analyzers; packs and Hunspell dictionaries open on first use.
    word_forms: WordForms,
    /// The preference file exists but couldn't be read or parsed. Automatic
    /// saves then leave it alone; the user's next change replaces it.
    prefs_error: Option<String>,
    /// The problems behind "Search incomplete" as last logged, so a lookup
    /// logs them only when they change.
    logged_problems: Vec<String>,
}
/// Absent preferences are empty; an unreadable or invalid file is an error.
fn read_preferences(path: &std::path::Path) -> anyhow::Result<(Preferences, bool)> {
    if !path.try_exists()? {
        return Ok((Preferences::default(), false));
    }
    Preferences::parse(&super::bounded_read(path, PREFERENCES_LIMIT)?)
}
/// Why the preferences couldn't be saved. The worker keeps it across
/// replies, so the screen words it, like `Warning`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PrefsError {
    /// Over `PREFERENCES_LIMIT`.
    TooBig,
    /// Error detail shown as it is.
    Other(String),
}
impl PrefsError {
    pub fn text(&self, l10n: L10n) -> String {
        match self {
            Self::TooBig => l10n.t("dicts-err-prefs-too-big").into_owned(),
            Self::Other(e) => e.clone(),
        }
    }
}
fn preference_bytes(preferences: &Preferences) -> Result<Vec<u8>, PrefsError> {
    let bytes = serde_json::to_vec(preferences).map_err(|e| PrefsError::Other(e.to_string()))?;
    if bytes.len() > PREFERENCES_LIMIT {
        return Err(PrefsError::TooBig);
    }
    Ok(bytes)
}
/// A lookup that failed in a dictionary.
struct FailedQuery {
    query: String,
    /// Its word-form languages.
    languages: Vec<String>,
    /// It failed while looking for compound parts, which only run after
    /// every dictionary missed the word and its base forms.
    parts: bool,
}
/// Reopen files and repeat the failed query (including base forms, and
/// compound parts if they failed), so an error disappears only after the
/// operation that failed can succeed.
fn retry_read(
    dictionary: &Dictionary,
    cache: &std::path::Path,
    failed: Option<&FailedQuery>,
    word_forms: &mut WordForms,
    current: &impl Fn() -> bool,
) -> anyhow::Result<()> {
    let mut backend = super::Backend::open(&dictionary.path, cache, current)?;
    if let Some(FailedQuery { query, languages, parts }) = failed
        && backend.lookup(query)?.is_empty()
    {
        let found = match word_forms.candidates(languages, query) {
            Some(forms) => !backend.lookup_forms(&forms, current)?.0.is_empty(),
            None => false,
        };
        if !found
            && *parts
            && let Some(language) = forms::compound::language(languages)
        {
            let languages = [language.to_owned()];
            backend.lookup_parts(
                query,
                language,
                &mut |head| word_forms.loaded_candidates(&languages, head),
                current,
            )?;
        }
    }
    Ok(())
}
impl Inner {
    /// Reads the preference file, keeping the in-memory copy if it fails.
    fn load(&mut self) {
        match read_preferences(&self.prefs_path) {
            Ok((preferences, migrated)) => {
                self.preferences = preferences;
                self.prefs_error = None;
                if migrated {
                    self.save();
                }
            }
            Err(e) => self.prefs_error = Some(format!("{e:#}")),
        }
    }
    /// Rediscovers every source with the current folder configuration.
    /// `false` when cancelled: the catalog stays stale and nothing is published.
    fn discover(&mut self, current: &impl Fn() -> bool) -> bool {
        // Files may have changed; reopen from the new catalog. Word-form
        // packs reopen too, which retries one that couldn't be read.
        self.probes.clear();
        self.definitions = None;
        self.word_forms.reset();
        self.fresh = false;
        // Read the counter first: a save during the read then forces another scan.
        self.folders_seen = self.store.dictionary_folder_revision.load(Ordering::Relaxed);
        let folders = self.store.dictionary_folders();
        // A damaged file may have been a passing read failure (e.g. after USB).
        // Retry until the user replaces it, unless their own save is pending.
        if self.prefs_error.is_some() && self.save_error.is_none() {
            self.load();
        }
        match super::discover_with_downloads(
            &self.store.dictionary_dir(),
            &self.store.dictionary_downloads_dir(),
            &folders.folders,
            &self.preferences.set(DEFAULT).dictionaries,
            current,
        ) {
            Ok(mut catalog) => {
                let cache = self.store.dictionary_cache();
                for dictionary in &mut catalog.dictionaries {
                    if dictionary.error.is_none()
                        && self.catalog.dictionaries.iter().any(|d| d.id == dictionary.id && d.error.is_some())
                    {
                        dictionary.error = retry_read(
                            dictionary,
                            &cache,
                            self.failed_queries.get(&dictionary.id),
                            &mut self.word_forms,
                            current,
                        )
                        .err()
                        .map(|e| format!("{e:#}"));
                        if !current() {
                            return false;
                        }
                        if dictionary.error.is_none() {
                            self.failed_queries.remove(&dictionary.id);
                        }
                    }
                }
                self.failed_queries.retain(|id, _| catalog.dictionaries.iter().any(|d| d.id == *id));
                self.warnings = warnings(&catalog.sources, folders.error.as_deref());
                self.catalog = catalog;
                let mut candidate = self.preferences.clone();
                if candidate.discover(&self.catalog.dictionaries) {
                    match preference_bytes(&candidate) {
                        Ok(_) => {
                            self.preferences = candidate;
                            if self.prefs_error.is_none() {
                                self.save();
                            }
                        }
                        Err(e) => self.warnings.push(Warning::SetsNotAdded(e)),
                    }
                }
                self.fresh = true;
                true
            }
            Err(_) => false,
        }
    }
    /// Writes the whole preference file, replacing a damaged one.
    fn save(&mut self) {
        self.save_error = preference_bytes(&self.preferences)
            .and_then(|bytes| atomic_bytes(&self.prefs_path, &bytes).map_err(|e| PrefsError::Other(format!("{e:#}"))))
            .err();
        if self.save_error.is_none() {
            self.prefs_error = None;
        }
    }
    /// After a failed read, reads the file again before an edit or a retried
    /// save replaces it. `true` when it reads now: what was changed in
    /// memory was chosen on the defaults shown in its place, so it is dropped
    /// along with a failed save of it, and the user makes it again.
    fn reread(&mut self) -> bool {
        if self.prefs_error.is_none() {
            return false;
        }
        let pending = self.save_error.take();
        self.load();
        if self.prefs_error.is_none() {
            return true;
        }
        self.save_error = pending;
        false
    }
    /// Retries a failed save, unless the file it would replace reads again.
    fn retry_save(&mut self) -> Result<(), String> {
        if self.save_error.is_none() {
            return Ok(());
        }
        if self.reread() {
            return Err(self.store.l10n().t("dicts-err-prefs-reread").into_owned());
        }
        self.save();
        self.save_error.as_ref().map_or(Ok(()), |e| Err(e.text(self.store.l10n())))
    }
    /// A size rejection leaves both the accepted settings and saved file alone.
    /// I/O failures still retain the accepted edit for a later flush retry.
    fn edit_preferences(&mut self, edit: Edit) -> anyhow::Result<()> {
        // A damaged file may have been a passing read failure, even after an
        // earlier edit's save failed too.
        anyhow::ensure!(!self.reread(), self.store.l10n().t("dicts-err-prefs-reread"));
        let mut candidate = self.preferences.clone();
        candidate.edit(edit)?;
        preference_bytes(&candidate).map_err(|e| anyhow::anyhow!(e.text(self.store.l10n())))?;
        self.preferences = candidate;
        self.save();
        Ok(())
    }
    /// Swaps a downloaded pack in, after closing every open file (the old
    /// version's may be among them), adds a new pack's dictionaries to a
    /// set, and rescans. An update keeps its IDs, so its place, enabled
    /// state and sets stay.
    fn install_pack(&mut self, pack: &Pack, staged: &Path, alive: &impl Fn() -> bool) -> anyhow::Result<()> {
        self.probes.clear();
        self.definitions = None;
        let folder = Folder::new(self.store.dictionary_downloads_dir());
        // Rescan even after a failure: files may already have moved.
        let result = downloads::swap_in(&folder, pack, staged, &self.store.dictionary_cache()).map(|ids| {
            let mut candidate = self.preferences.clone();
            if self.prefs_error.is_none() && candidate.assign(&ids, &pack.languages.from) {
                match preference_bytes(&candidate) {
                    Ok(_) => {
                        self.preferences = candidate;
                        self.save();
                    }
                    Err(e) => log::warn!("dictionary {}: not added to a set: {}", pack.id, e.text(L10n::english())),
                }
            }
        });
        self.fresh = false;
        self.discover(alive);
        result
    }
    /// Deletes a downloaded pack and forgets its dictionaries in every set,
    /// so installing it again starts afresh.
    fn remove_pack(&mut self, id: &str, alive: &impl Fn() -> bool) -> anyhow::Result<()> {
        self.probes.clear();
        self.definitions = None;
        let folder = Folder::new(self.store.dictionary_downloads_dir());
        // Rescan even after a failure: files may already have moved.
        let result = downloads::remove(&folder, id, &self.store.dictionary_cache()).map(|ids| {
            if self.prefs_error.is_none() {
                for dictionary in ids {
                    // Forget only fails for an unknown set, and it names Default.
                    let _ = self.preferences.edit(Edit::Forget { set: DEFAULT.into(), dictionary });
                }
                self.save();
            }
        });
        self.fresh = false;
        self.discover(alive);
        result
    }
    /// Deletes one dictionary in Verso's own folder: closes its files, drops
    /// its index cache, forgets it in every set, and rescans, so nothing
    /// keeps a handle on the deleted files (which matters on FUSE). A pack's
    /// dictionaries are in the downloads folder, not native, and refuse.
    fn delete_dictionary(&mut self, id: &str, alive: &impl Fn() -> bool) -> Result<String, DeleteError> {
        if !self.discover(alive) {
            return Err(DeleteError::Unreadable);
        }
        let Some(dict) = self.catalog.dictionaries.iter().find(|d| d.id == id).cloned() else {
            return Err(DeleteError::NotFound);
        };
        if !self.catalog.sources.get(dict.source).is_some_and(|s| s.native) {
            return Err(DeleteError::NotNative);
        }
        self.close(id);
        // Rescan even after a failure: files may already have moved.
        let result = delete_dictionary_files(&dict, &self.store.dictionary_dir(), &self.store.dictionary_cache())
            .map_err(|e| DeleteError::Failed(e.to_string()));
        if result.is_ok() && self.prefs_error.is_none() {
            // Forget only fails for an unknown set, and it names Default.
            let _ = self.preferences.edit(Edit::Forget { set: DEFAULT.into(), dictionary: id.to_owned() });
            self.save();
        }
        self.fresh = false;
        self.discover(alive);
        result
            .inspect_err(|e| log::warn!("dictionary {}: deleting {}: {}", id, dict.path.display(), e))
            .map(|()| dict.name.clone())
    }
    fn apply_set(&mut self, set: &str) {
        let set = self.preferences.set(set);
        self.active_set = set.id.clone();
        set.apply(&mut self.catalog.dictionaries);
    }
    /// Search every enabled index in set order, keeping only compact index
    /// hits; opening another dictionary later never repeats the search.
    ///
    /// Publish the first usable definition as soon as it is ready, while
    /// counting other dictionaries. Long searches also publish preparation
    /// progress after `PROGRESS_DELAY`; more matches alone wait for the
    /// final count to keep e-ink redraws few.
    ///
    /// With a `context` whose selected unit is the query, each dictionary
    /// first tries the longer spans around it: in an all-Han window its split
    /// word (`ContextWindow::split_span`), then `ContextWindow::spans`,
    /// longest first, both answered from one memo per dictionary; then the
    /// query alone with base forms and parts.
    fn lookup_session(
        &mut self,
        request: &Request,
        query: &str,
        book_language: &str,
        context: Option<&ContextWindow>,
        current: &impl Fn() -> bool,
    ) {
        use std::{cell::RefCell, time::Instant};
        let started = Instant::now();
        let languages = self.preferences.set(&self.active_set).form_languages(book_language, query);
        // A context for another word (the query was edited) is ignored.
        let context = context.filter(|c| c.selected() == Some(query));
        // Vietnamese writes a space between syllables, so its words may
        // start before the tapped syllable, like those of unspaced scripts.
        // The book's language counts too: a set may list English first.
        let vietnamese =
            languages.first().is_some_and(|l| l == "vi") || super::languages::normalize_language(book_language) == "vi";
        let spans = context.map(|c| c.spans(vietnamese)).unwrap_or_default();
        let selected_unit = context.map(|c| c.anchor..c.anchor + 1);
        // Matches live only in the session; publications copy them.
        *request.mailbox.session.lock().unwrap() = Some(Session {
            active_set: self.active_set.clone(),
            form_languages: languages.clone(),
            matches: Vec::new(),
            revision: request.revision,
        });
        let ids: Vec<_> = self.catalog.dictionaries.iter().filter(|d| !d.disabled).map(|d| d.id.clone()).collect();
        log::debug!("dictionary search started: set {}, {} enabled", self.active_set, ids.len());
        let state = if self.catalog.dictionaries.is_empty() {
            State::Missing
        } else if ids.is_empty() {
            State::Disabled
        } else {
            State::NoResult
        };
        // Built once; the loop updates only the fields a search changes.
        let snapshot = RefCell::new(Reply { complete: false, ..self.reply(request.id, None, Some(state)) });
        let matches =
            || request.mailbox.session.lock().unwrap().as_ref().map(|s| s.matches.clone()).unwrap_or_default();
        // (selected, preparing) as last published.
        let shown = RefCell::new(None);
        let publish_snapshot = |first_definition: bool| {
            let valid = current();
            if valid && (first_definition || started.elapsed() >= PROGRESS_DELAY) {
                let snapshot = snapshot.borrow();
                let key = (snapshot.selected.clone(), snapshot.preparing.clone());
                if shown.borrow().as_ref() != Some(&key) {
                    publish(request, Reply { matches: matches(), ..snapshot.clone() }, current);
                    *shown.borrow_mut() = Some(key);
                }
            }
            valid
        };
        let progress = || publish_snapshot(false);
        // Generated on the first miss, once per query, so a pack opens only
        // when a dictionary lacks the exact word.
        let mut forms: Option<Option<forms::Candidates>> = None;
        // Compound parts run as a second pass, only after every dictionary
        // missed the exact word and its base forms, with each head's base
        // forms generated once per query. Why: parts are a much weaker match
        // than a later dictionary's whole word or base form.
        let compound = forms::compound::language(&languages).map(|l| [l.to_owned()]);
        let mut heads: std::collections::HashMap<String, Option<forms::Candidates>> = Default::default();
        // Readable dictionaries that missed in the first pass.
        let mut missed = Vec::new();
        let any_match = || request.mailbox.session.lock().unwrap().as_ref().is_some_and(|s| !s.matches.is_empty());
        if verso_dict::query_fits(query) {
            for parts in [false, true] {
                let pass = if !parts {
                    ids.clone()
                } else if compound.is_some() && !any_match() {
                    std::mem::take(&mut missed)
                } else {
                    break;
                };
                for id in pass {
                    if !progress() {
                        return;
                    }
                    let preparing = || snapshot.borrow_mut().preparing = Some(id.clone());
                    // Opened once; `probes` is borrowed alone so word forms stay usable.
                    let outcome = self.open_probe(&id, &progress, &preparing).map(|_| ()).and_then(|()| {
                        let probe = self.probes.get_mut(&id).expect("opened above");
                        let none = Hits { records: vec![], forms: None, parts: false };
                        if !probe.displayable() {
                            return Ok((none, None));
                        }
                        if parts {
                            let language = compound.as_ref().expect("parts pass for a compound language");
                            let splitting = Instant::now();
                            let word_forms = &mut self.word_forms;
                            let mut lemmas = |head: &str| {
                                heads
                                    .entry(head.to_owned())
                                    .or_insert_with(|| word_forms.loaded_candidates(language, head))
                                    .clone()
                            };
                            let hits = probe.find_parts(query, &language[0], &mut lemmas, &progress);
                            log::debug!("dictionary compound parts checked: {:?}", splitting.elapsed());
                            return Ok((hits?, None));
                        }
                        let mut memo: std::collections::HashMap<std::ops::Range<usize>, bool> = Default::default();
                        let mut split = (std::time::Duration::ZERO, 0);
                        let span_match = probe.find_span(context, &spans, &mut memo, &progress, &mut split)?;
                        if context.is_some_and(|c| c.han_only()) {
                            log::debug!("dictionary split checked: {:?}, {} probes", split.0, split.1);
                        }
                        if let Some((span, hits)) = span_match {
                            return Ok((hits, Some(span)));
                        }
                        let hits = probe.find(query, &progress)?;
                        if !hits.records.is_empty() {
                            return Ok((hits, None));
                        }
                        let forms = forms.get_or_insert_with(|| {
                            let generating = Instant::now();
                            // After a definition is shown, a later dictionary's
                            // base forms don't wait for a Hunspell dictionary to load.
                            let forms = if snapshot.borrow().selected.is_some() {
                                self.word_forms.loaded_candidates(&languages, query)
                            } else {
                                self.word_forms.candidates(&languages, query)
                            };
                            log::debug!(
                                "dictionary query: languages {languages:?}, {} generated candidates in {:?}",
                                forms.as_ref().map_or(0, forms::Candidates::count),
                                generating.elapsed()
                            );
                            forms
                        });
                        if let Some(forms) = forms {
                            let checking = Instant::now();
                            let hits = probe.find_forms(forms, &progress)?;
                            log::debug!("dictionary base forms checked: {:?}", checking.elapsed());
                            return Ok((hits, None));
                        }
                        Ok((hits, None))
                    });
                    snapshot.borrow_mut().preparing = None;
                    if !current() {
                        return;
                    }
                    let mut first_definition = false;
                    match outcome {
                        Ok((hits, span)) => {
                            // A readable index clears an earlier failure, as before
                            // sessions; an unreadable entry below records it again.
                            self.clear_error(&id);
                            if hits.records.is_empty() {
                                if !parts {
                                    missed.push(id.clone());
                                }
                            } else {
                                let (query, units) = match span {
                                    Some(span) => (
                                        context.and_then(|c| c.text(span.clone())).unwrap_or(query).to_owned(),
                                        Some(span),
                                    ),
                                    None => (query.to_owned(), selected_unit.clone()),
                                };
                                let matched = Match { dictionary: id.clone(), hits, query, units };
                                // Only the first usable definition is rendered during search.
                                if snapshot.borrow().selected.is_none() {
                                    match self.render_match(&matched, current) {
                                        Ok(definition) => {
                                            log::debug!("dictionary first definition: {:?}", started.elapsed());
                                            let mut snapshot = snapshot.borrow_mut();
                                            snapshot.selected = Some(id.clone());
                                            snapshot.state = Some(definition);
                                            first_definition = true;
                                        }
                                        Err(error) if current() => {
                                            self.read_error(&id, &matched.query, &languages, parts, error)
                                        }
                                        Err(_) => return,
                                    }
                                }
                                if let Some(session) = request.mailbox.session.lock().unwrap().as_mut() {
                                    session.matches.push(matched);
                                }
                            }
                        }
                        Err(error) => self.read_error(&id, query, &languages, parts, error),
                    }
                    // Keep the snapshot's errors in step without cloning the catalog.
                    let error = self.catalog.dictionaries.iter().find(|d| d.id == id).and_then(|d| d.error.clone());
                    if let Some(d) = snapshot.borrow_mut().dictionaries.iter_mut().find(|d| d.id == id) {
                        d.error = error;
                    }
                    if first_definition && !publish_snapshot(true) {
                        return;
                    }
                }
            }
        }
        if !current() {
            return;
        }
        let mut reply = snapshot.into_inner();
        reply.complete = true;
        reply.matches = matches();
        // Every match failed to render: show the first one's error page, not
        // a miss next to a nonzero count.
        if reply.selected.is_none()
            && let Some(first) = reply.matches.first()
        {
            reply.selected = Some(first.dictionary.clone());
            reply.state = Some(State::Error(UNREADABLE.into()));
        }
        self.log_lookup(query, &reply, started.elapsed());
        publish(request, reply, current);
    }
    /// Opens (building if needed) the index of every dictionary that some
    /// set searches, the word-form packs, and the Hunspell dictionary the
    /// book's words will use. Failures are left for the next lookup to find
    /// and report.
    fn prepare(&mut self, selection: &Selection, current: &impl Fn() -> bool) {
        let started = std::time::Instant::now();
        let searched =
            |id: &str| self.preferences.sets.iter().any(|s| s.dictionaries.iter().any(|p| p.id == id && !p.disabled));
        let ids: Vec<_> = self
            .catalog
            .dictionaries
            .iter()
            .filter(|d| d.error.is_none() && !self.probes.contains_key(&d.id) && searched(&d.id))
            .map(|d| d.id.clone())
            .collect();
        let mut opened = 0;
        for id in ids {
            if !current() {
                return;
            }
            match self.open_probe(&id, current, &|| {}) {
                Ok(_) => opened += 1,
                Err(e) => log::debug!("dictionary prepare: {id}: {e:#}"),
            }
        }
        if !current() {
            return;
        }
        self.word_forms.status();
        // The book's set (its languages replace the book's), else the book
        // language. Hunspell loading can't be cancelled, so check first.
        let set = self.preferences.choose(selection, "");
        let languages = if set.languages.is_empty() {
            vec![super::languages::normalize_language(&selection.language)]
        } else {
            set.languages.clone()
        };
        if !current() {
            return;
        }
        self.word_forms.warm(&languages);
        log::info!("dictionary prepare: {opened} indexes opened in {:?}", started.elapsed());
    }
    #[cfg(test)]
    fn lookup(&mut self, query: &str, current: &impl Fn() -> bool) -> (Option<String>, State) {
        self.lookup_language(query, "", current)
    }
    #[cfg(test)]
    fn lookup_language(&mut self, query: &str, language: &str, current: &impl Fn() -> bool) -> (Option<String>, State) {
        let mailbox = Arc::new(Mailbox {
            result: Mutex::new(None),
            ready: Condvar::new(),
            session: Mutex::new(None),
            latest: AtomicU64::new(0),
            waker: Waker::new(|| {}),
        });
        let request = Request { id: 0, mailbox: mailbox.clone(), revision: 0 };
        self.lookup_session(&request, query, language, None, current);
        let Some(reply) = mailbox.result.lock().unwrap().take() else { return (None, State::NoResult) };
        (reply.selected, reply.state.unwrap())
    }
    fn path(&self, id: &str) -> anyhow::Result<std::path::PathBuf> {
        let dictionary = self.catalog.dictionaries.iter().find(|d| d.id == id);
        Ok(dictionary.ok_or_else(|| anyhow::anyhow!("Dictionary disappeared"))?.path.clone())
    }
    /// The dictionary's open index, opening (and if needed building) it once.
    fn open_probe(
        &mut self,
        id: &str,
        current: &impl Fn() -> bool,
        preparing: &impl Fn(),
    ) -> anyhow::Result<&mut Probe> {
        if !self.probes.contains_key(id) {
            let probe = Probe::open_progress(&self.path(id)?, &self.store.dictionary_cache(), current, preparing)?;
            self.probes.insert(id.into(), probe);
        }
        Ok(self.probes.get_mut(id).unwrap())
    }
    fn render_match(&mut self, matched: &Match, current: &impl Fn() -> bool) -> anyhow::Result<State> {
        let id = &matched.dictionary;
        self.open_probe(id, current, &|| {})?;
        if self.definitions.as_ref().is_none_or(|(open, _)| open != id) {
            self.definitions = None;
            self.definitions = Some((id.clone(), super::open_definitions(&self.path(id)?)?));
        }
        let definitions = &mut self.definitions.as_mut().unwrap().1;
        let entries = self.probes[id].render(definitions, matched.hits.records.clone())?;
        Ok(State::Definition {
            entries,
            base_forms: matched.hits.forms.map(|count| BaseForms {
                query: matched.query.clone(),
                count,
                parts: matched.hits.parts,
            }),
        })
    }
    fn clear_error(&mut self, id: &str) {
        self.failed_queries.remove(id);
        if let Some(d) = self.catalog.dictionaries.iter_mut().find(|d| d.id == id) {
            d.error = None;
        }
    }
    /// Closes the dictionary's files, so its next use reopens and revalidates them.
    fn close(&mut self, id: &str) {
        self.probes.remove(id);
        if self.definitions.as_ref().is_some_and(|(open, _)| open == id) {
            self.definitions = None;
        }
    }
    fn read_error(&mut self, id: &str, query: &str, languages: &[String], parts: bool, error: anyhow::Error) {
        log::warn!("dictionary {id}: read failed: {error:#}");
        self.close(id);
        let failed = FailedQuery { query: query.into(), languages: languages.to_vec(), parts };
        self.failed_queries.insert(id.into(), failed);
        if let Some(d) = self.catalog.dictionaries.iter_mut().find(|d| d.id == id) {
            d.error = Some(format!("{error:#}"));
        }
    }
    /// One info line per finished lookup, and the problems that make the
    /// screen say "Search incomplete" (the same list it uses) whenever they
    /// change. The word itself stays out of the log: reports get shared.
    fn log_lookup(&mut self, query: &str, reply: &Reply, elapsed: std::time::Duration) {
        let problems: Vec<String> = reply
            .warnings
            .iter()
            .map(|w| w.text(L10n::english()))
            .chain(
                reply
                    .dictionaries
                    .iter()
                    .filter(|d| !d.disabled)
                    .filter_map(|d| d.error.as_ref().map(|e| format!("dictionary {}: {e}", d.id))),
            )
            .collect();
        let outcome = match &reply.state {
            Some(State::Definition { base_forms: Some(f), .. }) if f.parts => "compound parts",
            Some(State::Definition { base_forms: Some(_), .. }) => "base forms",
            Some(State::Definition { .. }) => "definition",
            Some(State::Missing) => "no dictionaries",
            Some(State::Disabled) => "all dictionaries off",
            Some(State::NoResult) => "no result",
            Some(State::Error(_)) => "unreadable",
            None => "none",
        };
        let searched = reply.dictionaries.iter().filter(|d| !d.disabled).count();
        log::info!(
            "dictionary lookup: {outcome} in {:?}, {} chars, {} matches from {searched} dictionaries, set {}, {} problems",
            elapsed,
            query.chars().count(),
            reply.matches.len(),
            self.active_set,
            problems.len()
        );
        if problems != self.logged_problems {
            for problem in &problems {
                log::warn!("dictionary problem: {problem}");
            }
            if problems.is_empty() {
                log::info!("dictionary problems: none now");
            }
            self.logged_problems = problems;
        }
    }

    /// A catalog reply: everything management shows, including the per-file
    /// preparation check that lookups never need. An open index is prepared,
    /// so only the others are hashed.
    fn catalog_reply(&mut self, id: u64) -> Reply {
        let cache = self.store.dictionary_cache();
        let unprepared = self
            .catalog
            .dictionaries
            .iter()
            .filter(|d| {
                d.error.is_none() && !self.probes.contains_key(&d.id) && !verso_dict::Index::prepared(&d.path, &cache)
            })
            .map(|d| d.id.clone())
            .collect();
        let missing = self
            .preferences
            .set(&self.active_set)
            .dictionaries
            .iter()
            .filter(|p| !self.catalog.dictionaries.iter().any(|d| d.id == p.id))
            .map(|p| p.id.clone())
            .collect();
        let word_forms = self.word_forms.status();
        Reply { unprepared, missing, word_forms, ..self.reply(id, None, None) }
    }
    fn reply(&self, id: u64, selected: Option<String>, state: Option<State>) -> Reply {
        Reply {
            id,
            matches: vec![],
            complete: true,
            preparing: None,
            unprepared: vec![],
            missing: vec![],
            dictionaries: self.catalog.dictionaries.clone(),
            sources: self.catalog.sources.clone(),
            warnings: self
                .warnings
                .iter()
                .cloned()
                .chain(self.prefs_error.clone().map(Warning::PrefsUnreadable))
                .collect(),
            selected,
            sets: self.preferences.sets.clone(),
            active_set: self.active_set.clone(),
            change_error: None,
            word_forms: vec![],
            state,
            save_error: self.save_error.clone(),
        }
    }
}

/// The worker thread's commands that do more than a line or two.
impl Inner {
    fn folders_changed(&self) -> bool {
        self.folders_seen != self.store.dictionary_folder_revision.load(Ordering::Relaxed)
    }
    /// Discovers again unless the catalog is fresh and `rescan` isn't asked;
    /// `false` when that discovery was cancelled.
    fn ensure_catalog(&mut self, rescan: bool, current: &impl Fn() -> bool) -> bool {
        (self.fresh && !rescan && !self.folders_changed()) || self.discover(current)
    }
    /// Shows another of the session's matches.
    fn open(&mut self, request: &Request, dictionary: String, current: &impl Fn() -> bool) {
        let session = request.mailbox.session.lock().unwrap().clone();
        let Some(session) = session.filter(|s| current() && s.revision == request.revision) else { return };
        let Some(matched) = session.matches.iter().find(|m| m.dictionary == dictionary) else { return };
        self.apply_set(&session.active_set);
        let state = match self.render_match(matched, current) {
            Ok(state) => {
                self.clear_error(&dictionary);
                state
            }
            Err(error) if current() => {
                self.read_error(&dictionary, &matched.query, &session.form_languages, matched.hits.parts, error);
                State::Error(UNREADABLE.into())
            }
            Err(_) => return,
        };
        let mut reply = self.reply(request.id, Some(dictionary), Some(state));
        reply.matches = session.matches;
        publish(request, reply, current);
    }
    /// Edits survive closing the requesting screen, so Forget's own check
    /// runs to the end unless `alive` says the service stops.
    fn edit(&mut self, request: &Request, edit: Edit, alive: &impl Fn() -> bool, current: &impl Fn() -> bool) {
        let set = edit.set().to_owned();
        if matches!(edit, Edit::Forget { .. }) && !self.ensure_catalog(false, alive) {
            return;
        }
        let error = if let Edit::Forget { dictionary, .. } = &edit
            && self.catalog.dictionaries.iter().any(|d| d.id == *dictionary)
        {
            Some(self.store.l10n().t("dicts-err-forget-present").into_owned())
        } else {
            self.edit_preferences(edit).err().map(|e| e.to_string())
        };
        // Only a fresh catalog is published. The edit itself is already
        // applied and saved, even if this is cancelled.
        if current() && !self.ensure_catalog(false, current) {
            return;
        }
        // Reply with the edited set (Default after a deletion).
        self.apply_set(&set);
        let mut reply = self.catalog_reply(request.id);
        reply.change_error = error;
        publish(request, reply, current);
    }
    /// Reopens a dictionary that failed and repeats what failed in it.
    fn retry(&mut self, request: &Request, set: &str, dictionary: &str, current: &impl Fn() -> bool) {
        if !self.ensure_catalog(false, current) {
            return;
        }
        self.close(dictionary);
        let cache = self.store.dictionary_cache();
        if let Some(d) = self.catalog.dictionaries.iter_mut().find(|d| d.id == dictionary) {
            let result = retry_read(d, &cache, self.failed_queries.get(dictionary), &mut self.word_forms, current);
            if !current() {
                return;
            }
            d.error = result.err().map(|e| format!("{e:#}"));
            match &d.error {
                Some(e) => log::warn!("dictionary {dictionary}: retry failed: {e}"),
                None => log::info!("dictionary {dictionary}: readable again"),
            }
            if d.error.is_none() {
                self.failed_queries.remove(dictionary);
                if let Ok(info) = super::Info::read(&d.path) {
                    d.name = info.name;
                }
            }
        }
        self.apply_set(set);
        publish(request, self.catalog_reply(request.id), current);
    }
}

impl Service {
    pub(crate) fn new(store: Store) -> Self {
        let (tx, commands) = mpsc::channel();
        let revision = Arc::new(AtomicU64::new(0));
        let generation = revision.clone();
        let stopped = Arc::new(AtomicBool::new(false));
        let stopping = stopped.clone();
        let folders = store.dictionary_folder_revision.clone();
        let sent = Arc::new(AtomicU64::new(0));
        let sent_seen = sent.clone();
        let unsaved = Arc::new(AtomicU64::new(0));
        let applied = unsaved.clone();
        let save_failed = Arc::new(AtomicBool::new(false));
        let save_seen = save_failed.clone();
        // Do not retain Store's service registry from its own thread.
        let store = store.dictionary_context();
        std::thread::Builder::new()
            .name("verso-dictionary".into())
            .spawn(move || {
                // Even preference reads wait for an actual request.
                let Ok(first) = commands.recv() else { return };
                let prefs_path = store.dictionary_preferences();
                let word_forms = WordForms::new(store.wordforms_dir(), store.hunspell_dir());
                let mut inner = Inner {
                    store,
                    prefs_path,
                    preferences: Preferences::default(),
                    folders_seen: 0,
                    active_set: DEFAULT.into(),
                    catalog: Catalog::default(),
                    warnings: Vec::new(),
                    fresh: false,
                    probes: Default::default(),
                    definitions: None,
                    save_error: None,
                    failed_queries: Default::default(),
                    word_forms,
                    prefs_error: None,
                    logged_problems: Vec::new(),
                };
                downloads::recover(&Folder::new(inner.store.dictionary_downloads_dir()));
                inner.load();
                for command in std::iter::once(first).chain(commands) {
                    // Only the asking client's newer request (or stopping the
                    // service) cancels; other clients' edits are queued in order.
                    let alive = || !stopping.load(Ordering::Relaxed);
                    let is_current = |r: &Request| alive() && r.mailbox.latest.load(Ordering::Relaxed) == r.id;
                    let unchanged = |r: &Request| generation.load(Ordering::Relaxed) == r.revision;
                    let is_edit = matches!(command, Command::Edit { .. });
                    match command {
                        Command::Stop => break,
                        Command::Open { request, dictionary } => {
                            inner.open(&request, dictionary, &|| is_current(&request) && unchanged(&request));
                        }
                        // Any command sent after it moves the send count on and stops it.
                        Command::Prepare { ticket, selection } => {
                            let current = || alive() && sent_seen.load(Ordering::Relaxed) == ticket;
                            if inner.ensure_catalog(false, &current) {
                                inner.prepare(&selection, &current);
                            }
                        }
                        // A client that looked words up closed (the reader):
                        // free the Hunspell dictionary.
                        Command::Unload => inner.word_forms.release(),
                        Command::Release => {
                            // A queued request from another client reopens what it needs.
                            // Open indexes stay: they are file handles, and the next
                            // lookup would otherwise reopen every one.
                            inner.definitions = None;
                        }
                        Command::Close { id, done } => {
                            inner.close(&id);
                            inner.fresh = false;
                            let _ = done.send(());
                        }
                        Command::Rescan => {
                            inner.discover(&alive);
                        }
                        Command::Install { pack, staged, done } => {
                            let result = inner.install_pack(&pack, &staged, &alive);
                            let _ = done.send(result.map_err(|e| format!("{e:#}")));
                        }
                        Command::Remove { id, done } => {
                            let result = inner.remove_pack(&id, &alive);
                            let _ = done.send(result.map_err(|e| format!("{e:#}")));
                        }
                        Command::Delete { request, set, dictionary, done } => {
                            let result = inner.delete_dictionary(&dictionary, &alive);
                            if let Some(request) = &request {
                                // The deletion itself completed above; only the
                                // screen's own newer request cancels the reply.
                                let current = || is_current(request);
                                if current() {
                                    inner.apply_set(&set);
                                    let mut reply = inner.catalog_reply(request.id);
                                    reply.change_error = result.as_ref().err().map(|e| e.text(inner.store.l10n()));
                                    publish(request, reply, &current);
                                }
                            }
                            if let Some(done) = done {
                                let _ = done.send(result);
                            }
                        }
                        Command::Flush(done) => {
                            let _ = done.send(inner.retry_save());
                        }
                        Command::Edit { request, edit } => inner.edit(&request, edit, &alive, &|| is_current(&request)),
                        Command::Retry { request, set, dictionary } => {
                            let current = || is_current(&request);
                            if current() {
                                inner.retry(&request, &set, &dictionary, &current);
                            }
                        }
                        Command::Catalog { request, set, rescan } => {
                            let current = || is_current(&request);
                            if current() && inner.ensure_catalog(rescan, &current) {
                                inner.apply_set(&set);
                                publish(&request, inner.catalog_reply(request.id), &current);
                            }
                        }
                        Command::Lookup { request, query, selection, context, rescan } if is_current(&request) => {
                            let folders_revision = inner.store.dictionary_folder_revision.clone();
                            let folders = folders_revision.load(Ordering::Relaxed);
                            let current = || {
                                is_current(&request)
                                    && unchanged(&request)
                                    && folders_revision.load(Ordering::Relaxed) == folders
                            };
                            // Indexes trim the word, so base forms and the set
                            // choice must too ("cats " from a selection).
                            let query = query.trim();
                            if inner.ensure_catalog(rescan, &current) {
                                let set = inner.preferences.choose(&selection, query).id.clone();
                                inner.apply_set(&set);
                                inner.lookup_session(&request, query, &selection.language, context.as_ref(), &current);
                            }
                        }
                        Command::Lookup { .. } => {}
                    }
                    // Any save may set or clear the error; publish it before
                    // the edit counts as applied, which a flush reads first.
                    save_seen.store(inner.save_error.is_some(), Ordering::SeqCst);
                    if is_edit {
                        applied.fetch_sub(1, Ordering::SeqCst);
                    }
                }
            })
            .expect("spawn dictionary worker");
        Self { tx, revision, stopped, folders, sent, unsaved, save_failed }
    }
    fn send(&self, command: Command) {
        if !matches!(command, Command::Prepare { .. }) {
            self.sent.fetch_add(1, Ordering::Relaxed);
        }
        if matches!(command, Command::Edit { .. }) {
            self.unsaved.fetch_add(1, Ordering::SeqCst);
        }
        let _ = self.tx.send(command);
    }
    /// Closes any open index or definitions file for `id` and waits until the
    /// worker thread confirms they are dropped (before deleting on FUSE).
    pub(crate) fn close_sync(&self, id: &str) {
        self.revision.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = mpsc::channel();
        self.send(Command::Close { id: id.into(), done: tx });
        let _ = rx.recv();
    }
    /// The store's service, started on first use.
    pub(crate) fn shared(store: &Store) -> Arc<Self> {
        store.dictionary_service.get_or_init(|| Arc::new(Service::new(store.clone()))).clone()
    }
    /// Swaps in a pack the download thread unpacked into `staged`, and
    /// waits until it's in. Searches running now are cancelled.
    pub(crate) fn install(&self, pack: Pack, staged: PathBuf) -> anyhow::Result<()> {
        let (tx, rx) = mpsc::channel();
        self.revision.fetch_add(1, Ordering::Relaxed);
        self.send(Command::Install { pack: Box::new(pack), staged, done: tx });
        rx.recv()?.map_err(anyhow::Error::msg)
    }
    /// Removes a downloaded pack and waits until it's gone.
    pub(crate) fn remove(&self, id: &str) -> anyhow::Result<()> {
        let (tx, rx) = mpsc::channel();
        self.revision.fetch_add(1, Ordering::Relaxed);
        self.send(Command::Remove { id: id.into(), done: tx });
        rx.recv()?.map_err(anyhow::Error::msg)
    }
    /// Deletes one native dictionary on the worker thread and waits until
    /// it's gone and forgotten in every set, answering with its name.
    /// Searches running now are cancelled.
    pub(crate) fn delete(&self, id: &str) -> Result<String, DeleteError> {
        let (tx, rx) = mpsc::channel();
        self.revision.fetch_add(1, Ordering::Relaxed);
        self.send(Command::Delete { request: None, set: String::new(), dictionary: id.into(), done: Some(tx) });
        // A stopped service drops the command without answering; that's
        // not the installed dictionaries being unreadable.
        rx.recv().map_err(|_| DeleteError::Stopped)?
    }
    /// Triggers a catalog rescan on the worker thread without tying it to a
    /// short-lived client mailbox.
    pub(crate) fn rescan(&self) {
        self.revision.fetch_add(1, Ordering::Relaxed);
        self.send(Command::Rescan);
    }
}
/// Removes a native dictionary's companion files and its index cache. When
/// no other dictionary shares its folder, its `res/` goes too and empty
/// folders are pruned up to the dictionaries root. The `.ifo` (or `.ifo.gz`)
/// goes last: it is what discovery lists the dictionary by, so a removal
/// that fails part way leaves a listed dictionary that can be deleted
/// again, not hidden leftovers.
fn delete_dictionary_files(dict: &Dictionary, dict_root: &Path, cache: &Path) -> anyhow::Result<()> {
    let Some(base) = super::basename(&dict.path) else {
        anyhow::bail!("no dictionary files to remove for {}", dict.path.display());
    };
    for ext in COMPANION_EXTS.iter().filter(|ext| !matches!(**ext, "ifo" | "ifo.gz")) {
        let path = super::sibling(&base, ext);
        if let Err(e) = std::fs::remove_file(&path)
            && e.kind() != std::io::ErrorKind::NotFound
        {
            anyhow::bail!("{}: {e}", path.display());
        }
    }
    for ext in ["ifo", "ifo.gz"] {
        let path = super::sibling(&base, ext);
        if let Err(e) = std::fs::remove_file(&path)
            && e.kind() != std::io::ErrorKind::NotFound
        {
            anyhow::bail!("{}: {e}", path.display());
        }
    }
    super::remove_cache(&dict.path, cache);
    if let Some(parent) = dict.path.parent()
        && parent != dict_root
        && parent.starts_with(dict_root)
        && !folder_has_other_dictionary(parent)
    {
        let res_dir = parent.join("res");
        if res_dir.is_dir() {
            let _ = std::fs::remove_dir_all(&res_dir);
        }
        prune_empty_dirs(parent, dict_root);
    }
    Ok(())
}

/// True also when the folder can't be listed, so a shared `res/` stays.
fn folder_has_other_dictionary(dir: &Path) -> bool {
    let Ok(entries) = std::fs::read_dir(dir) else { return true };
    entries.flatten().any(|e| e.path().is_file() && super::basename(&e.path()).is_some())
}

fn prune_empty_dirs(start: &Path, stop_at: &Path) {
    let mut current = start;
    while current != stop_at && current.starts_with(stop_at) {
        if std::fs::remove_dir(current).is_err() {
            break;
        }
        let Some(parent) = current.parent() else { break };
        current = parent;
    }
}

/// Why a native dictionary wasn't deleted, kept typed so the web app can
/// answer 404/403/500 and a screen can show the failure.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DeleteError {
    /// No dictionary has this id.
    NotFound,
    /// Only a dictionary in Verso's own folder can be deleted.
    NotNative,
    /// The installed dictionaries couldn't be read to find it.
    Unreadable,
    /// The dictionary service stopped before answering.
    Stopped,
    /// Deleting its files failed; the detail is technical text.
    Failed(String),
}
impl DeleteError {
    pub fn text(&self, l10n: L10n) -> String {
        match self {
            Self::NotFound => l10n.t("dicts-err-delete-missing").into_owned(),
            Self::NotNative => l10n.t("dicts-err-delete-not-native").into_owned(),
            Self::Unreadable => {
                l10n.fmt("dicts-err-delete-failed", &[("error", l10n.t("dicts-err-delete-read-detail").into())])
            }
            Self::Stopped => l10n.t("dicts-err-delete-stopped").into_owned(),
            Self::Failed(error) => l10n.fmt("dicts-err-delete-failed", &[("error", error.as_str().into())]),
        }
    }
}
impl std::fmt::Display for DeleteError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotFound => write!(f, "Dictionary not found."),
            Self::NotNative => write!(f, "Only dictionaries in Verso's folder can be deleted."),
            Self::Unreadable => write!(f, "Couldn't read the installed dictionaries."),
            Self::Stopped => write!(f, "The dictionary service stopped."),
            Self::Failed(error) => write!(f, "{error}"),
        }
    }
}
impl std::error::Error for DeleteError {}

fn publish(request: &Request, reply: Reply, current: &dyn Fn() -> bool) {
    if current() {
        *request.mailbox.result.lock().unwrap() = Some(reply);
        request.mailbox.ready.notify_one();
        request.mailbox.waker.wake();
    }
}
impl Drop for Service {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::Relaxed);
        let _ = self.tx.send(Command::Stop);
        // Never join a potentially slow removable-storage read on the UI thread.
    }
}
impl Worker {
    pub fn new(store: Store, waker: Waker) -> Self {
        let service = Service::shared(&store);
        Self {
            service,
            mailbox: Arc::new(Mailbox {
                result: Mutex::new(None),
                ready: Condvar::new(),
                session: Mutex::new(None),
                latest: AtomicU64::new(0),
                waker,
            }),
            looked_up: AtomicBool::new(false),
        }
    }
    fn request(&self) -> Request {
        let id = self.mailbox.latest.fetch_add(1, Ordering::Relaxed) + 1;
        *self.mailbox.result.lock().unwrap() = None;
        Request { id, mailbox: self.mailbox.clone(), revision: self.service.revision.load(Ordering::Relaxed) }
    }
    #[cfg(test)]
    pub fn lookup(&self, query: String, rescan: bool) -> u64 {
        self.lookup_in(query, rescan, Selection::default())
    }
    #[cfg(test)]
    pub fn lookup_in(&self, query: String, rescan: bool, selection: Selection) -> u64 {
        self.lookup_context(query, rescan, selection, None)
    }
    /// A lookup of `query`, the selected unit of `context` (a long-press in
    /// the book), that prefers the longest dictionary match around it. A
    /// dragged selection or a typed query has no context.
    pub fn lookup_context(
        &self,
        query: String,
        rescan: bool,
        selection: Selection,
        context: Option<ContextWindow>,
    ) -> u64 {
        if rescan {
            self.service.revision.fetch_add(1, Ordering::Relaxed);
        }
        self.looked_up.store(true, Ordering::Relaxed);
        let request = self.request();
        *self.mailbox.session.lock().unwrap() = None;
        let id = request.id;
        self.service.send(Command::Lookup { request, query, selection, context, rescan });
        id
    }
    pub fn catalog(&self, rescan: bool) -> u64 {
        self.catalog_in(DEFAULT, rescan)
    }
    pub fn catalog_in(&self, set: &str, rescan: bool) -> u64 {
        if rescan {
            self.service.revision.fetch_add(1, Ordering::Relaxed);
        }
        let request = self.request();
        let id = request.id;
        self.service.send(Command::Catalog { request, set: set.into(), rescan });
        id
    }
    pub fn edit(&self, edit: Edit) -> u64 {
        self.service.revision.fetch_add(1, Ordering::Relaxed);
        let request = self.request();
        let id = request.id;
        self.service.send(Command::Edit { request, edit });
        id
    }
    pub fn retry(&self, set: &str, dictionary: &str) -> u64 {
        self.service.revision.fetch_add(1, Ordering::Relaxed);
        let request = self.request();
        let id = request.id;
        self.service.send(Command::Retry { request, set: set.into(), dictionary: dictionary.into() });
        id
    }
    /// Deletes a dictionary in Verso's own folder; the catalog reply (with
    /// any failure as `change_error`) follows like `retry`'s.
    pub fn delete(&self, set: &str, dictionary: &str) -> u64 {
        self.service.revision.fetch_add(1, Ordering::Relaxed);
        let request = self.request();
        let id = request.id;
        self.service.send(Command::Delete {
            request: Some(request),
            set: set.into(),
            dictionary: dictionary.into(),
            done: None,
        });
        id
    }
    pub fn revision(&self) -> u64 {
        self.service.revision.load(Ordering::Relaxed).wrapping_add(self.service.folders.load(Ordering::Relaxed))
    }
    /// Opening a hit queues behind the bounded search and keeps the session ID.
    pub fn open(&self, dictionary: &str) {
        let request = Request {
            id: self.mailbox.latest.load(Ordering::Relaxed),
            mailbox: self.mailbox.clone(),
            revision: self.service.revision.load(Ordering::Relaxed),
        };
        self.service.send(Command::Open { request, dictionary: dictionary.into() });
    }
    /// Opens the indexes a lookup will search, and the Hunspell dictionary
    /// for the book's `selection`, in the background, so the first lookup in
    /// a book is as quick as the ones after it. Any request from any client
    /// stops it, except while a Hunspell dictionary is loading.
    pub fn prepare(&self, selection: Selection) {
        self.looked_up.store(true, Ordering::Relaxed);
        let ticket = self.service.sent.load(Ordering::Relaxed);
        let _ = self.service.tx.send(Command::Prepare { ticket, selection });
    }
    pub fn receive(&self) -> Option<Reply> {
        self.mailbox.result.lock().unwrap().take().filter(|r| r.id == self.mailbox.latest.load(Ordering::Relaxed))
    }
    /// Give a first draw a short chance to include an already nearly ready
    /// definition. The worker signals this condition when it publishes. A
    /// reply left by an older request doesn't end the wait.
    pub fn receive_wait(&self, timeout: std::time::Duration) -> Option<Reply> {
        let latest = || self.mailbox.latest.load(Ordering::Relaxed);
        let result = self.mailbox.result.lock().unwrap();
        let (mut result, _) = self
            .mailbox
            .ready
            .wait_timeout_while(result, timeout, |reply| reply.as_ref().is_none_or(|r| r.id != latest()))
            .unwrap();
        result.take().filter(|r| r.id == latest())
    }
    #[cfg(test)]
    pub fn result_for_test(&self, reply: Reply) {
        *self.mailbox.result.lock().unwrap() = Some(reply);
        self.mailbox.ready.notify_one();
    }
    pub fn cancel(&self) {
        self.mailbox.latest.fetch_add(1, Ordering::Relaxed);
        *self.mailbox.result.lock().unwrap() = None;
        *self.mailbox.session.lock().unwrap() = None;
        self.service.send(Command::Release);
    }
    /// Waits up to `timeout` until every edit sent so far is saved, retrying
    /// a failed save. With none pending and the last save fine it returns at
    /// once. The thread may be busy with a Hunspell load, a pack install or
    /// removal, or a scan, none of which can be cancelled, so the wait is
    /// bounded: on `StillSaving` the edits stay queued and are saved once the
    /// thread gets to them, as long as the app keeps running.
    pub fn flush_within(&self, timeout: Duration) -> anyhow::Result<Flushed> {
        self.cancel();
        if self.service.unsaved.load(Ordering::SeqCst) == 0 && !self.service.save_failed.load(Ordering::SeqCst) {
            return Ok(Flushed::Saved);
        }
        let (tx, rx) = mpsc::channel();
        self.service.send(Command::Flush(tx));
        match rx.recv_timeout(timeout) {
            Ok(result) => {
                result.map_err(|e| anyhow::anyhow!("Couldn't save dictionary preferences: {e}"))?;
                Ok(Flushed::Saved)
            }
            Err(mpsc::RecvTimeoutError::Timeout) => Ok(Flushed::StillSaving),
            Err(mpsc::RecvTimeoutError::Disconnected) => anyhow::bail!("dictionary worker stopped before saving"),
        }
    }
    /// Waits however long the save takes.
    #[cfg(test)]
    pub fn flush(&self) -> anyhow::Result<()> {
        assert_eq!(self.flush_within(Duration::MAX)?, Flushed::Saved);
        Ok(())
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        self.cancel();
        if self.looked_up.load(Ordering::Relaxed) {
            self.service.send(Command::Unload);
        }
    }
}

#[cfg(test)]
mod tests;
