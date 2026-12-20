//! Background pre-layout. While the library is idle, a
//! separate `verso --prelayout` process opens and closes the books the reader
//! is likely to open next, so crengine's cache holds their layout, contents
//! and page map, and their first open is as fast as a reopen. The process can be killed at any moment
//! (a tapped book never waits behind it); crengine's cache survives that.
//! Before it starts the child, the book thread checks whether any book needs
//! laying out (reading home.json, library.json and the books/ listing), so a
//! re-arm with nothing new costs no process.

use std::collections::HashSet;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::Instant;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use super::{CreEngine, Document, Layout, Paths, Typography};
use crate::library::format::BookFormat;
use crate::library::home::Summary;
use crate::library::sort::{self, Ranks, Sort};
use crate::library::{Book, LibraryIndex, Stamp};
use crate::page_layout::PageLayout;

/// The argument that starts Verso as the pre-layout process.
pub const ARG: &str = "--prelayout";
/// Books laid out at most per run.
const MAX_BOOKS: usize = 8;
/// The newest unopened books laid out (All books → Recent order).
const NEWEST_UNOPENED: usize = 3;
/// Read this far (ten-thousandths), the next book in the folder is prepared.
const NEXT_AFTER_PROGRESS: u32 = 5000;
/// Books the record keeps; older ones are likely out of crengine's cache.
const RECORD_BOOKS: usize = 64;
/// crengine never caches a file smaller than this (`LVDocView::swapToCache`
/// hard-codes it); such books open in well under 0.1 s anyway.
const MIN_CACHED_SIZE: u64 = 30_000;
/// Layouts at least this slow (device scale) mark the book `slow`, so
/// prelayout skips it in later runs even across settings changes and updates.
pub const SLOW_LAYOUT_MS: u32 = 20_000;

/// Everything the child needs to lay books out exactly as the reader opens
/// them (`Books::open_settings`), so the cached layout is reused.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Job {
    pub layout: Layout,
    pub typography: Typography,
    pub page: PageLayout,
    pub dpi: u32,
    /// The book thread's `CreEngine::font_hash`: the child registers the same
    /// fonts, but chooses its books before starting an engine, and stops if
    /// its engine's hash differs.
    pub font_hash: u32,
}

impl Job {
    /// The run's settings; each book's own key adds its shaping and language.
    pub fn key(&self) -> String {
        key(&self.layout, &self.typography, &self.page, self.dpi, self.font_hash, "")
    }
}

/// Identifies the layout settings crengine caches a book for. A book laid out
/// at another key is laid out again when opened. Contrast and hanging
/// punctuation, and the font hinting mode, only redraw, so they aren't part
/// of it. The font hash is:
/// adding or removing a font file (a font pack) changes crengine's cache key
/// for every book, though no setting changed. So is `language`, the one the
/// book is opened with: crengine's main language for a book that declares
/// none, whose hyphenation settings are in its cache key.
pub fn key(
    layout: &Layout,
    typography: &Typography,
    page: &PageLayout,
    dpi: u32,
    font_hash: u32,
    language: &str,
) -> String {
    let mut t = typography.clone();
    t.normalize();
    let mut p = page.clone();
    p.normalize();
    let px = t.font_px(dpi as f32);
    let g = p.geometry(layout.width as i32, layout.height as i32, dpi as f32);
    let mut text = format!(
        "{}|{font_hash:08x}|{}x{}@{dpi}|{:?}|{:?}|{}|{}|{px}|{}|{}|{}|{:?}|{}|{}|{:?}|{}|{}|{}|{},{},{}|{language}",
        env!("CARGO_PKG_VERSION"),
        layout.width,
        layout.height,
        layout.shaping,
        layout.margins,
        layout.font_size,
        t.font,
        t.weight,
        t.line_spacing,
        t.word_spacing,
        t.paragraphs,
        t.spaced_indent,
        t.paragraph_spacing,
        t.alignment,
        t.hyphenate,
        t.book_styles,
        t.book_margins,
        g.side,
        g.top,
        g.bottom
    );
    // Only the effective decision goes in, and only when it shows two
    // pages: layouts that show one (the setting off, portrait, a huge
    // font, right-to-left) keep the key they had before the setting.
    if p.effective_two_pages(layout.width as i32, layout.height as i32, px, layout.rtl) {
        text.push_str("|two-pages");
    }
    if p.text_reaches_footer() {
        text.push_str("|text-to-footer");
    }
    if !t.book_line_spacing {
        text.push_str("|no-book-line-spacing");
    }
    let mut hash = 0xcbf29ce484222325u64;
    for byte in text.bytes() {
        hash = (hash ^ byte as u64).wrapping_mul(0x100000001b3);
    }
    format!("{hash:016x}")
}

/// One book laid out (or failed) at `key`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub path: PathBuf,
    pub stamp: Stamp,
    /// Layout key for this book (effective shaping included). Empty only in
    /// older `prepared.json` files where `Record::key` applied to all entries.
    #[serde(default)]
    pub key: String,
    /// The engine couldn't lay it out (or the process died on it): not retried
    /// at this key.
    #[serde(default)]
    pub failed: bool,
    /// Its layout exceeded [`SLOW_LAYOUT_MS`]: skipped in later pre-layout runs
    /// across settings changes and app updates until the file changes.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub slow: bool,
}

/// The books known to be laid out in crengine's cache, newest first.
/// Only the book thread writes it; the child reads it. A cache eviction it
/// doesn't see only means a book isn't prepared again.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    /// Legacy single-key field from older `prepared.json` files; migrated to
    /// per-entry `key` on the next write.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub key: String,
    pub books: Vec<Entry>,
}

impl Record {
    pub fn path(cache: &Path) -> PathBuf {
        cache.join("prepared.json")
    }
    pub fn load(path: &Path) -> Self {
        std::fs::read(path).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
    }
    /// A rebuildable hint: no fsync, so a synced write never stalls the book thread.
    pub fn save(&self, path: &Path) -> Result<()> {
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec(self)?)?;
        std::fs::rename(&tmp, path)?;
        Ok(())
    }
    fn entry_key<'a>(&'a self, entry: &'a Entry) -> &'a str {
        if entry.key.is_empty() { &self.key } else { &entry.key }
    }
    /// Whether `path` at `stamp` was laid out (or failed) at `key`.
    pub fn has(&self, key: &str, path: &Path, stamp: &Stamp) -> bool {
        self.books.iter().any(|e| e.path == path && e.stamp == *stamp && self.entry_key(e) == key)
    }
    /// Whether `path` at `stamp` was marked slow at any key.
    pub fn is_slow(&self, path: &Path, stamp: &Stamp) -> bool {
        self.books.iter().any(|e| e.path == path && e.stamp == *stamp && e.slow)
    }
    /// Whether pre-layout should skip `path` at `stamp` for `key` (already
    /// prepared/failed at `key`, or marked slow at any key).
    pub fn skips(&self, key: &str, path: &Path, stamp: &Stamp) -> bool {
        self.has(key, path, stamp) || self.is_slow(path, stamp)
    }
    /// `path` is now laid out at `key` in the cache, keeping entries for other
    /// books at their own keys (e.g. LTR books at `Light` alongside RTL books
    /// at `Full`). Preserves `slow` for the same `(path, stamp)` so a fast
    /// cached reopen doesn't forget that laying the book out from scratch is
    /// slow. Returns whether it changed.
    pub fn note(&mut self, key: &str, path: &Path, stamp: Stamp, failed: bool, slow: bool) -> bool {
        if !self.key.is_empty() {
            let legacy = std::mem::take(&mut self.key);
            for e in &mut self.books {
                if e.key.is_empty() {
                    e.key = legacy.clone();
                }
            }
        }
        let slow = slow || self.is_slow(path, &stamp);
        let entry = Entry { path: path.to_owned(), stamp, key: key.to_owned(), failed, slow };
        if self.books.first() == Some(&entry) {
            return false;
        }
        self.books.retain(|e| e.path != path);
        self.books.insert(0, entry);
        self.books.truncate(RECORD_BOOKS);
        true
    }
}

fn pick_books<'a>(home: &Summary, index: &'a LibraryIndex, opened: Option<&HashSet<String>>) -> Vec<&'a Book> {
    let usable = |b: &&Book| {
        b.available
            && b.error.is_none()
            && !matches!(BookFormat::from_path(&b.path), Some(BookFormat::Pdf | BookFormat::Comic))
    };
    let by_id = |id: &str| index.books.iter().filter(usable).find(|b| b.id == id);
    let mut recent: Vec<_> = home.books.iter().filter(|e| e.status.last_opened > 0).collect();
    recent.sort_by_key(|e| std::cmp::Reverse(e.status.last_opened));

    let mut picks: Vec<&Book> = Vec::new();
    if let Some(book) = home.resume().and_then(|e| by_id(&e.book.id)) {
        picks.push(book);
    }
    if let Some(last) = recent.first()
        && (last.status.finished || last.status.progress >= NEXT_AFTER_PROGRESS)
        && let Some(book) = by_id(&last.book.id)
        && let Some(next) = next_in_folder(index, &book.path).filter(usable)
    {
        picks.push(next);
    }
    picks.extend(recent.iter().filter_map(|e| by_id(&e.book.id)));
    // Pinning a book writes its state, so it isn't unopened any more.
    picks.extend(home.books.iter().filter(|e| e.is_pinned()).filter_map(|e| by_id(&e.book.id)));
    if let Some(opened) = opened {
        let mut unopened: Vec<&Book> = index.books.iter().filter(usable).filter(|b| !opened.contains(&b.id)).collect();
        unopened.sort_by(|a, b| {
            (b.stamp.modified_secs, b.stamp.modified_nanos, &a.path).cmp(&(
                a.stamp.modified_secs,
                a.stamp.modified_nanos,
                &b.path,
            ))
        });
        picks.extend(unopened.into_iter().take(NEWEST_UNOPENED));
    }

    let mut seen = HashSet::new();
    picks.into_iter().filter(|b| seen.insert(&b.path)).filter(|b| b.stamp.size >= MIN_CACHED_SIZE).collect()
}

/// The books worth laying out now, most likely to be opened first: the book
/// to resume, the next book in the folder of the book read last (once it is
/// half read or finished), the other Home books, pinned ones never opened,
/// then the newest unopened books. Skips books the record has at `key`, books with errors, PDFs and
/// comics (nothing to lay out) and books too small for crengine to cache.
/// `opened` holds the ids with reading state (None: unknown, so no unopened books).
/// Each with its library language, which the reader opens it with too.
#[cfg(test)]
pub fn candidates(
    home: &Summary,
    index: &LibraryIndex,
    opened: Option<&HashSet<String>>,
    record: &Record,
    key: &str,
) -> Vec<(PathBuf, Stamp, String)> {
    pick_books(home, index, opened)
        .into_iter()
        .filter(|b| !record.skips(key, &b.path, &b.stamp))
        .take(MAX_BOOKS)
        .map(|b| (b.path.clone(), b.stamp.clone(), b.metadata.language.clone()))
        .collect()
}

/// One book chosen for pre-layout with its resolved language and effective layout.
pub struct Candidate {
    pub path: PathBuf,
    pub stamp: Stamp,
    pub language: String,
    pub layout: Layout,
    pub key: String,
}

/// Like `candidates`, resolving each book's language, effective shaping
/// (`Light` → `Full` for RTL/complex scripts) and direction so its cache
/// key matches `Books::open_book`.
pub fn candidates_for_job(
    home: &Summary,
    index: &LibraryIndex,
    opened: Option<&HashSet<String>>,
    record: &Record,
    job: &Job,
    saved_language: impl Fn(&str) -> Option<crate::library::language::DetectedLanguage>,
) -> Vec<Candidate> {
    pick_books(home, index, opened)
        .into_iter()
        .filter_map(|b| {
            let saved = saved_language(&b.id);
            let language = crate::library::language::resolve(&b.metadata.language, saved.as_ref());
            let shaping = super::effective_shaping(job.layout.shaping, &language, &b.metadata.title);
            let rtl = super::book_is_rtl(b.metadata.page_progression, &language);
            let layout = Layout { shaping, rtl, ..job.layout.clone() };
            let book_key = key(&layout, &job.typography, &job.page, job.dpi, job.font_hash, &language);
            (!record.skips(&book_key, &b.path, &b.stamp)).then(|| Candidate {
                path: b.path.clone(),
                stamp: b.stamp.clone(),
                language,
                layout,
                key: book_key,
            })
        })
        .take(MAX_BOOKS)
        .collect()
}

/// The book after the one at `path` in its folder, in [`Sort::Series`] order
/// (series metadata first, then guessed numbers, then title and file name).
/// Also the end-of-book sheet's *Next*.
pub(crate) fn next_in_folder<'a>(index: &'a LibraryIndex, path: &Path) -> Option<&'a Book> {
    let folder = path.parent()?;
    let mut siblings: Vec<usize> = index
        .books
        .iter()
        .enumerate()
        .filter(|(_, b)| b.available && b.error.is_none() && b.path.parent() == Some(folder))
        .map(|(i, _)| i)
        .collect();
    sort::order(&index.books, &mut siblings, Sort::Series, &Ranks::new());
    let at = siblings.iter().position(|&i| index.books[i].path == path)?;
    siblings.get(at + 1).map(|&i| &index.books[i])
}

/// The file's size and modification time, as the library index records them.
fn stamp_of(path: &Path) -> Option<Stamp> {
    std::fs::metadata(path).ok().and_then(|m| crate::library::worker::stamp(&m).ok())
}

/// What the child tells the book thread, one JSON line each.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Report {
    /// About to start crengine, which writes its cache index as it starts.
    Engine,
    /// About to lay out `path`: if the process dies now, this book is why.
    Started {
        path: PathBuf,
        #[serde(default)]
        key: String,
    },
    Prepared {
        key: String,
        path: PathBuf,
        stamp: Stamp,
        parse_ms: u32,
        layout_ms: u32,
        close_ms: u32,
        pages: usize,
    },
    Failed {
        key: String,
        path: PathBuf,
        stamp: Stamp,
        error: String,
    },
}

/// The child process: lays out the chosen books and exits. Reads its `Job`
/// from stdin; never writes Verso's records (only crengine's cache).
pub fn run_child() -> Result<()> {
    let started = Instant::now();
    // crengine prints notices to stdout: reports get stdout's pipe to
    // themselves, and stdout goes to the log.
    // SAFETY: plain descriptor calls; `reports` is a new descriptor we own.
    let mut out = unsafe {
        use std::os::fd::FromRawFd;
        let reports = libc::dup(1);
        anyhow::ensure!(reports >= 0 && libc::dup2(2, 1) >= 0, "couldn't set up the report pipe");
        std::fs::File::from_raw_fd(reports)
    };
    let job: Job = serde_json::from_reader(std::io::stdin().lock()).context("reading the job")?;
    let paths = Paths::for_device();
    let cache = paths.cache.clone().context("no book cache")?;
    let job_key = job.key();
    let record = Record::load(&Record::path(&cache));
    let store = crate::store::Store::new();
    let home = store.home_summary().unwrap_or_default();
    let index = store.library();
    let opened = store.book_state_ids();
    let books = candidates_for_job(&home, &index, opened.as_ref(), &record, &job, |id| store.book(id).language);
    log::info!(
        "prelayout: {} book(s) to lay out at {job_key}, chosen from {} in {:?}",
        books.len(),
        index.books.len(),
        started.elapsed()
    );
    if books.is_empty() {
        return Ok(());
    }
    let mut send = |report: &Report| -> Result<()> {
        serde_json::to_writer(&mut out, report)?;
        out.write_all(b"\n")?;
        out.flush()?;
        Ok(())
    };
    send(&Report::Engine)?;
    let engine = CreEngine::new(paths, job.dpi)?;
    // A font folder read differently from the book thread's (a failed scan,
    // say) would lay books out under another cache key while reporting them
    // prepared at the job's: the reader would lay them out again on open.
    let font_hash = engine.font_hash();
    if font_hash != job.font_hash {
        log::warn!(
            "prelayout: fonts differ from the book thread's ({font_hash:08x}, not {:08x}); stopping",
            job.font_hash
        );
        return Ok(());
    }
    engine.keep_cache_top(true);
    for Candidate { path, stamp, language, layout, key } in books {
        // The stamp of the file laid out, in case it changed since the scan.
        let stamp = stamp_of(&path).unwrap_or(stamp);
        send(&Report::Started { path: path.clone(), key: key.clone() })?;
        match engine.open_with_language(&path, &language, &layout, Some((&job.typography, &job.page))) {
            Ok(mut doc) => {
                let (stats, pages) = (doc.stats, doc.page_count());
                // Saved before the extras, so a run stopped during them (a
                // book opening) keeps the layout; closing saves them too.
                let saving = Instant::now();
                if let Err(e) = doc.save_cache() {
                    log::warn!("prelayout: saving {}: {e:#}", path.display());
                }
                let save_ms = saving.elapsed().as_millis();
                // The cache keeps the contents and the publisher's page map
                // with their page numbers, so the reader's first open needn't
                // work them out.
                let extras = Instant::now();
                let contents = doc.toc().map(|toc| toc.len()).unwrap_or_else(|e| {
                    log::warn!("prelayout: contents of {}: {e:#}", path.display());
                    0
                });
                let map = doc.page_map().entries.len();
                let extras_ms = extras.elapsed().as_millis();
                let closing = Instant::now();
                // Closing writes the contents and the map to the cache.
                drop(doc);
                let close_ms = closing.elapsed().as_millis() as u32;
                log::info!(
                    "prelayout: {} laid out: parse {} ms, layout {} ms, save {save_ms} ms, {contents} contents \
                     entries and {map} map pages {extras_ms} ms, close {close_ms} ms, {pages} pages",
                    path.display(),
                    stats.load_ms,
                    stats.layout_ms
                );
                send(&Report::Prepared {
                    key,
                    path,
                    stamp,
                    parse_ms: stats.load_ms,
                    layout_ms: stats.layout_ms,
                    close_ms,
                    pages,
                })?;
            }
            Err(e) => {
                log::warn!("prelayout: {}: {e:#}", path.display());
                send(&Report::Failed { key, path, stamp, error: format!("{e:#}") })?;
            }
        }
    }
    log::info!("prelayout: done in {:?}", started.elapsed());
    Ok(())
}

/// Messages from the thread reading a run's reports.
pub enum Event {
    Report { run: u64, report: Report },
    Ended { run: u64 },
}

/// The reader thread: passes each report on, then `Ended`. An `Engine` or
/// `Started` sets `stale` before it is passed on: the child writes to the
/// cache only after one, and the book thread may open a book before it
/// handles it.
fn read_reports(reports: impl BufRead, run: u64, stale: &AtomicBool, events: impl Fn(Event)) {
    for line in reports.lines() {
        let Ok(line) = line else { break };
        match serde_json::from_str(&line) {
            Ok(report) => {
                if matches!(report, Report::Engine | Report::Started { .. }) {
                    stale.store(true, Ordering::Release);
                }
                events(Event::Report { run, report });
            }
            Err(e) => log::warn!("prelayout: unreadable report {line:?}: {e}"),
        }
    }
    events(Event::Ended { run });
}

struct Running {
    run: u64,
    key: String,
    child: Child,
    reader: Option<JoinHandle<()>>,
    /// Started and not yet reported done.
    current: Option<(PathBuf, String)>,
    started: Instant,
}

/// The book thread's side: starts, stops and hears from the child, and keeps
/// the record. Owned by the book thread, the only crengine user in the app.
pub struct Runner {
    record_path: Option<PathBuf>,
    record: Option<Record>,
    record_unsaved: bool,
    running: Option<Running>,
    runs: u64,
    /// When each book's entry was last written, as the `runs` count then:
    /// an entry written at or after a run's number is newer than that run.
    noted: std::collections::HashMap<PathBuf, u64>,
    /// A child may have changed the cache index since the engine read it.
    /// Set by the reader thread (see `read_reports`).
    cache_stale: Arc<AtomicBool>,
    /// Read-only here: `start` chooses books from it before spawning. A fresh
    /// `Store::new()` like the child's, so it holds no started service handles
    /// and can't form an `Arc` cycle with the app's `Store`.
    store: crate::store::Store,
    /// Starts the child; tests swap it so none is exec'd.
    spawner: fn(&Job) -> Result<Child>,
}

impl Runner {
    /// `VERSO_PRELAYOUT=0` turns background layout off (measurements).
    pub fn new(cache: Option<&Path>) -> Self {
        let enabled = std::env::var("VERSO_PRELAYOUT").as_deref() != Ok("0");
        if !enabled {
            log::info!("prelayout: off (VERSO_PRELAYOUT=0)");
        }
        Self {
            record_path: cache.filter(|_| enabled).map(Record::path),
            record: None,
            record_unsaved: false,
            running: None,
            runs: 0,
            noted: Default::default(),
            cache_stale: Arc::default(),
            store: crate::store::Store::new(),
            spawner: spawn,
        }
    }

    fn record(&mut self) -> &mut Record {
        let path = self.record_path.clone();
        self.record.get_or_insert_with(|| path.map(|p| Record::load(&p)).unwrap_or_default())
    }

    fn save_record(&mut self) {
        if !self.record_unsaved {
            return;
        }
        self.record_unsaved = false;
        if let (Some(path), Some(record)) = (&self.record_path, &self.record)
            && let Err(e) = record.save(path)
        {
            log::warn!("prelayout: saving {}: {e:#}", path.display());
        }
    }

    fn note(&mut self, key: &str, path: &Path, stamp: Stamp, failed: bool, slow: bool) {
        if self.record_path.is_none() {
            return;
        }
        self.noted.insert(path.to_owned(), self.runs);
        if self.record().note(key, path, stamp, failed, slow) {
            self.record_unsaved = true;
        }
    }

    /// The book's entry was written since `run` started (an open, a
    /// relayout or a later run), so that run's late report is older.
    fn superseded(&self, run: u64, path: &Path) -> bool {
        self.noted.get(path).is_some_and(|&at| at >= run)
    }

    /// The app laid `path` out at `key` (an open or a settings change).
    pub fn laid_out(&mut self, key: &str, path: &Path, layout_ms: u32) {
        if let Some(stamp) = stamp_of(path) {
            self.note(key, path, stamp, false, layout_ms >= SLOW_LAYOUT_MS);
        }
    }

    /// Starts a run unless one at the same settings is going; a run at other
    /// settings is stopped first. `events` is called from the reader thread.
    pub fn start(&mut self, job: &Job, events: impl Fn(Event) + Send + 'static) {
        if self.record_path.is_none() {
            return;
        }
        let key = job.key();
        if self.running.as_ref().is_some_and(|r| r.key == key) {
            return;
        }
        self.stop("settings changed");
        self.save_record();
        // The child would choose nothing, and costs a process, a reader thread
        // and its own parse of library.json: skip it. Reads what the child
        // reads (home.json, library.json, the books/ listing, one
        // books/<id>.json per pick for its language).
        let checking = Instant::now();
        self.record();
        let record = self.record.as_ref().expect("loaded");
        let store = &self.store;
        let home = store.home_summary().unwrap_or_default();
        let index = store.library();
        let opened = store.book_state_ids();
        if candidates_for_job(&home, &index, opened.as_ref(), record, job, |id| store.book(id).language).is_empty() {
            log::info!(
                "prelayout: nothing to lay out at {key}, checked {} books in {:?}",
                index.books.len(),
                checking.elapsed()
            );
            return;
        }
        self.runs += 1;
        let run = self.runs;
        match (self.spawner)(job) {
            Ok(mut child) => {
                let stdout = child.stdout.take().expect("piped");
                let stale = self.cache_stale.clone();
                let spawned = std::thread::Builder::new()
                    .name("verso-prelayout".into())
                    .spawn(move || read_reports(std::io::BufReader::new(stdout), run, &stale, events));
                // Without its reader the run could never end or be read, and
                // would block a restart at the same settings.
                let reader = match spawned {
                    Ok(reader) => Some(reader),
                    Err(e) => {
                        log::warn!("prelayout: couldn't start the report reader: {e}");
                        let _ = child.kill();
                        let _ = child.wait();
                        return;
                    }
                };
                log::info!("prelayout: run {run} started (pid {})", child.id());
                self.running = Some(Running { run, key, child, reader, current: None, started: Instant::now() });
            }
            Err(e) => log::warn!("prelayout: couldn't start: {e:#}"),
        }
    }

    /// Kills a running child at once and waits for it, so it writes nothing more.
    pub fn stop(&mut self, why: &str) {
        let Some(mut r) = self.running.take() else { return };
        let killing = Instant::now();
        let _ = r.child.kill();
        let _ = r.child.wait();
        if let Some(reader) = r.reader.take() {
            let _ = reader.join();
        }
        log::info!(
            "prelayout: run {} stopped ({why}) after {:?}, in {:?}{}",
            r.run,
            r.started.elapsed(),
            killing.elapsed(),
            r.current.map(|(p, _)| format!(", during {}", p.display())).unwrap_or_default()
        );
    }

    /// Before the app opens a book: stop the child and read the cache index
    /// it may have changed, so the app neither loses nor overwrites its work.
    pub fn before_open(&mut self, engine: &CreEngine) {
        if self.cache_changed() {
            let started = Instant::now();
            match engine.reload_cache() {
                Ok(()) => log::info!("prelayout: cache index reloaded in {:?}", started.elapsed()),
                Err(e) => log::warn!("prelayout: {e:#}"),
            }
        }
    }

    /// Stops the child; whether a run started laying out a book since the
    /// last call. Stopping joins the reader thread, so it has read every
    /// report the child wrote.
    fn cache_changed(&mut self) -> bool {
        self.stop("a book is opening");
        self.cache_stale.swap(false, Ordering::AcqRel)
    }

    pub fn on_event(&mut self, event: Event) {
        match event {
            Event::Report { run, report } => {
                let current = self.running.as_mut().filter(|r| r.run == run);
                match report {
                    Report::Engine => {}
                    Report::Started { path, key } => {
                        if let Some(r) = current {
                            r.current = Some((path, key));
                        }
                    }
                    // Valid even from a run since stopped (the book is in the
                    // cache), unless the book's entry was written since that
                    // run started. Older entries (at a previous version's key,
                    // say) are replaced.
                    Report::Prepared { key, path, stamp, layout_ms, .. } => {
                        if let Some(r) = current {
                            r.current = None;
                        } else if self.superseded(run, &path) {
                            return;
                        }
                        self.note(&key, &path, stamp, false, layout_ms >= SLOW_LAYOUT_MS);
                    }
                    Report::Failed { key, path, stamp, .. } => {
                        if let Some(r) = current {
                            r.current = None;
                        } else if self.superseded(run, &path) {
                            return;
                        }
                        self.note(&key, &path, stamp, true, false);
                    }
                }
            }
            Event::Ended { run } => {
                if self.running.as_ref().is_none_or(|r| r.run != run) {
                    return;
                }
                let mut r = self.running.take().expect("checked");
                let status = r.child.wait();
                if let Some(reader) = r.reader.take() {
                    let _ = reader.join();
                }
                let ok = status.as_ref().is_ok_and(|s| s.success());
                log::info!("prelayout: run {run} ended after {:?}: {status:?}", r.started.elapsed());
                // It died on this book (a crash, say): don't try it again.
                if !ok && let Some((path, book_key)) = r.current.take() {
                    log::warn!("prelayout: giving up on {}", path.display());
                    if let Some(stamp) = stamp_of(&path) {
                        let k = if book_key.is_empty() { &r.key } else { &book_key };
                        self.note(k, &path, stamp, true, false);
                    }
                }
                self.save_record();
            }
        }
    }

    /// Stops the child and saves the record (exit).
    pub fn shutdown(&mut self) {
        self.stop("exit");
        self.save_record();
    }
}

impl Drop for Runner {
    fn drop(&mut self) {
        self.stop("exit");
    }
}

/// Starts this executable as a child. Linux also lowers CPU and I/O priority
/// and kills the child if the app dies.
fn spawn(job: &Job) -> Result<Child> {
    #[cfg(target_os = "linux")]
    let parent = std::process::id();
    #[cfg(target_os = "linux")]
    let mut command = Command::new("/proc/self/exe");
    #[cfg(not(target_os = "linux"))]
    let mut command = Command::new(std::env::current_exe()?);
    command.arg(ARG).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::inherit());
    // SAFETY: prctl, getppid, setpriority, syscall and _exit are
    // async-signal-safe, as required between fork and exec.
    #[cfg(target_os = "linux")]
    unsafe {
        use std::os::unix::process::CommandExt;
        command.pre_exec(move || {
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
            // The app died before prctl took effect.
            if libc::getppid() as u32 != parent {
                libc::_exit(0);
            }
            libc::setpriority(libc::PRIO_PROCESS, 0, 19);
            // IOPRIO_WHO_PROCESS, this process, IOPRIO_CLASS_IDLE.
            libc::syscall(libc::SYS_ioprio_set, 1, 0, 3 << 13);
            Ok(())
        });
    }
    let mut child = command.spawn().context("starting the pre-layout process")?;
    let job = serde_json::to_vec(job)?;
    let mut stdin = child.stdin.take().expect("piped");
    if let Err(e) = stdin.write_all(&job) {
        let _ = child.kill();
        let _ = child.wait();
        return Err(e).context("sending the job");
    }
    Ok(child)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::TextShaping;
    use crate::library::home::{Entry as HomeEntry, Status};
    use crate::library::selection_tests::book;

    fn index(books: Vec<Book>) -> LibraryIndex {
        LibraryIndex { books, ..Default::default() }
    }
    fn home(entries: &[(&Book, u64, u32, bool)]) -> Summary {
        Summary {
            books: entries
                .iter()
                .map(|(b, opened, progress, finished)| HomeEntry {
                    book: (*b).clone(),
                    status: Status {
                        reading_info: None,
                        has_position: true,
                        progress: *progress,
                        last_opened: *opened,
                        finished: *finished,
                        rereading: false,
                        did_not_finish: false,
                        hidden_from_continue: false,
                        pinned_at: 0,
                    },
                })
                .collect(),
            ..Default::default()
        }
    }
    fn at(id: usize, path: &str) -> Book {
        let mut b = Book { path: path.into(), ..book(id) };
        b.stamp.size = MIN_CACHED_SIZE;
        b
    }
    fn paths(picks: &[(PathBuf, Stamp, String)]) -> Vec<&str> {
        picks.iter().map(|(p, ..)| p.to_str().unwrap()).collect()
    }

    #[test]
    fn picks_resume_next_in_folder_home_then_newest_unopened() {
        let books = vec![
            at(1, "/s/Book 2.epub"),
            at(2, "/s/Book 10.epub"),
            at(3, "/s/Book 1.epub"),
            at(4, "/other/finished.epub"),
            at(5, "/new/a.epub"),
            at(6, "/new/b.epub"),
            at(7, "/new/c.epub"),
            at(8, "/new/d.epub"),
            at(9, "/new/scan.pdf"),
            at(10, "/new/pinned.epub"),
        ];
        let mut summary = home(&[(&books[0], 30, 6000, false), (&books[3], 20, 10000, true), (&books[9], 0, 0, false)]);
        summary.books[2].status.pinned_at = 1;
        // Pinning wrote its state, so the pinned book counts as opened.
        let opened: HashSet<String> = ["1", "4", "10"].map(String::from).into();
        let picks = candidates(&summary, &index(books), Some(&opened), &Record::default(), "k");
        // Book 2 is resumed and over half read, so Book 10 (not Book 1) is
        // next; then the other Home book, the pinned one never opened and
        // the three newest unopened books, skipping the PDF.
        assert_eq!(
            paths(&picks),
            [
                "/s/Book 2.epub",
                "/s/Book 10.epub",
                "/other/finished.epub",
                "/new/pinned.epub",
                "/new/d.epub",
                "/new/c.epub",
                "/new/b.epub"
            ]
        );
    }

    #[test]
    fn next_in_folder_follows_metadata_series_and_natural_numbers() {
        let mut first = at(1, "/mistborn/z-empire.epub");
        first.metadata.series = "Mistborn".into();
        first.metadata.series_index = "1".into();
        let mut second = at(2, "/mistborn/a-well.epub");
        second.metadata.series = "Mistborn".into();
        second.metadata.series_index = "2".into();
        let mut third = at(3, "/mistborn/m-hero.epub");
        third.metadata.series = "Mistborn".into();
        third.metadata.series_index = "3".into();

        let books = vec![
            first,
            second,
            third,
            at(4, "/num/Book 10.epub"),
            at(5, "/num/Book 2.epub"),
            at(6, "/num/Book 1.epub"),
        ];
        let idx = index(books);
        let next = |p: &str| next_in_folder(&idx, Path::new(p)).map(|b| b.path.to_str().unwrap());
        assert_eq!(next("/mistborn/z-empire.epub"), Some("/mistborn/a-well.epub"));
        assert_eq!(next("/mistborn/a-well.epub"), Some("/mistborn/m-hero.epub"));
        assert_eq!(next("/mistborn/m-hero.epub"), None);
        assert_eq!(next("/num/Book 1.epub"), Some("/num/Book 2.epub"));
        assert_eq!(next("/num/Book 2.epub"), Some("/num/Book 10.epub"));
        assert_eq!(next("/num/Book 10.epub"), None);
    }

    #[test]
    fn skips_books_too_small_for_the_cache() {
        let mut books = vec![at(1, "/a.epub"), at(2, "/b.epub")];
        books[0].stamp.size = MIN_CACHED_SIZE - 1;
        let summary = home(&[(&books[0], 30, 0, false), (&books[1], 20, 0, false)]);
        let picks = candidates(&summary, &index(books), None, &Record::default(), "k");
        assert_eq!(paths(&picks), ["/b.epub"]);
    }

    #[test]
    fn next_in_folder_waits_for_half_and_skips_recorded_and_broken_books() {
        let mut books = vec![at(1, "/s/01.epub"), at(2, "/s/02.epub"), at(3, "/s/03.epub")];
        let summary = home(&[(&books[0], 30, 4999, false)]);
        let opened: HashSet<String> = ["1", "2", "3"].map(String::from).into();
        let picks = candidates(&summary, &index(books.clone()), Some(&opened), &Record::default(), "k");
        assert_eq!(paths(&picks), ["/s/01.epub"], "not half read yet");

        let summary = home(&[(&books[0], 30, 5000, false)]);
        let mut record = Record::default();
        record.note("k", Path::new("/s/01.epub"), books[0].stamp.clone(), false, false);
        let picks = candidates(&summary, &index(books.clone()), Some(&opened), &record, "k");
        assert_eq!(paths(&picks), ["/s/02.epub"], "the resumed book is laid out already");
        let picks = candidates(&summary, &index(books.clone()), Some(&opened), &record, "other");
        assert_eq!(paths(&picks), ["/s/01.epub", "/s/02.epub"], "but not at these settings");

        books[1].error = Some("broken".into());
        let picks = candidates(&summary, &index(books.clone()), Some(&opened), &Record::default(), "k");
        assert_eq!(paths(&picks), ["/s/01.epub", "/s/03.epub"], "a broken book is passed over");
        books[1].error = None;
        books[0].stamp.size += 1;
        let picks = candidates(&summary, &index(books), Some(&opened), &record, "k");
        assert_eq!(paths(&picks), ["/s/01.epub", "/s/02.epub"], "a changed file is laid out again");
    }

    #[test]
    fn unknown_reading_state_leaves_out_unopened_books_and_runs_are_capped() {
        let books: Vec<Book> = (0..20).map(|i| at(i, &format!("/b/{i:02}.epub"))).collect();
        let picks = candidates(&Summary::default(), &index(books.clone()), None, &Record::default(), "k");
        assert!(picks.is_empty());
        let entries: Vec<_> = books.iter().take(6).enumerate().map(|(i, b)| (b, 100 - i as u64, 0, false)).collect();
        let summary = home(&entries);
        let picks = candidates(&summary, &index(books), Some(&HashSet::new()), &Record::default(), "k");
        assert_eq!(picks.len(), MAX_BOOKS);
        assert_eq!(&paths(&picks)[..2], ["/b/00.epub", "/b/01.epub"]);
        assert_eq!(&paths(&picks)[6..], ["/b/19.epub", "/b/18.epub"], "newest unopened after Home");
    }

    #[test]
    fn record_keeps_per_book_keys_and_stays_bounded() {
        let mut record = Record::default();
        let stamp = Stamp { size: 1, ..Default::default() };
        assert!(record.note("a", Path::new("/x.epub"), stamp.clone(), false, false));
        assert!(!record.note("a", Path::new("/x.epub"), stamp.clone(), false, false), "unchanged");
        assert!(record.has("a", Path::new("/x.epub"), &stamp));
        assert!(!record.has("b", Path::new("/x.epub"), &stamp));
        assert!(record.note("b", Path::new("/y.epub"), stamp.clone(), true, false));
        assert_eq!(record.books.len(), 2, "a layout at another book's key keeps earlier entries");
        assert!(record.has("a", Path::new("/x.epub"), &stamp));
        assert!(record.has("b", Path::new("/y.epub"), &stamp));
        assert!(record.note("b", Path::new("/x.epub"), stamp.clone(), false, false));
        assert!(!record.has("a", Path::new("/x.epub"), &stamp));
        assert!(record.has("b", Path::new("/x.epub"), &stamp));
        for i in 0..100 {
            record.note("b", Path::new(&format!("/{i}.epub")), stamp.clone(), false, false);
        }
        assert_eq!(record.books.len(), RECORD_BOOKS);
        assert_eq!(record.books[0].path, Path::new("/99.epub"));

        let dir = std::env::temp_dir().join(format!("verso-prepared-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = Record::path(&dir);
        record.save(&path).unwrap();
        assert_eq!(Record::load(&path), record);
        std::fs::write(&path, b"{").unwrap();
        assert_eq!(Record::load(&path), Record::default(), "a damaged record reads as empty");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_stopped_runs_late_report_yields_only_to_newer_entries() {
        let dir = tempfile::tempdir().unwrap();
        let book = dir.path().join("book.epub");
        std::fs::write(&book, b"book").unwrap();
        let stamp = stamp_of(&book).unwrap();
        let late = |key: &str| Report::Prepared {
            key: key.into(),
            path: book.clone(),
            stamp: stamp.clone(),
            parse_ms: 0,
            layout_ms: 0,
            close_ms: 0,
            pages: 1,
        };
        // Run 1 started, then stopped by an open that laid the book out at
        // newer settings: its late report is dropped.
        let mut runner = Runner::new(Some(dir.path()));
        runner.runs = 1;
        runner.laid_out("new", &book, 0);
        runner.on_event(Event::Report { run: 1, report: late("run") });
        assert!(runner.record().has("new", &book, &stamp));
        // An entry from before the run (a previous version's key, say) is
        // older: the run's finished work is kept.
        let mut runner = Runner::new(Some(dir.path()));
        runner.laid_out("previous", &book, 0);
        runner.runs = 1;
        runner.on_event(Event::Report { run: 1, report: late("run") });
        assert!(runner.record().has("run", &book, &stamp));
    }

    #[test]
    fn only_a_run_with_books_makes_the_cache_index_stale() {
        let line = |report: &Report| serde_json::to_string(report).unwrap() + "\n";
        let started = line(&Report::Started { path: "/a.epub".into(), key: "k".into() });
        // The engine's start writes the index before the first book.
        let engine = line(&Report::Engine);
        // A run with nothing to do ends without reports; an Engine or Started
        // the book thread hasn't handled yet still counts.
        for (reports, stale) in [("", false), (started.as_str(), true), (engine.as_str(), true)] {
            let mut runner = Runner::new(None);
            read_reports(reports.as_bytes(), 1, &runner.cache_stale, |_| {});
            assert_eq!(runner.cache_changed(), stale, "{reports:?}");
            assert!(!runner.cache_changed(), "read once");
        }
    }

    #[test]
    fn key_follows_what_changes_the_layout() {
        let layout = Layout {
            width: 1272,
            height: 1696,
            margins: [83; 4],
            font_size: 42,
            shaping: TextShaping::Light,
            rtl: false,
            hanging_punctuation: true,
        };
        let (t, p) = (Typography::default(), PageLayout::default());
        let k = key(&layout, &t, &p, 300, 7, "en");
        assert_eq!(k, key(&layout, &t, &p, 300, 7, "en"));
        for changed in [
            Typography { size_pt: 11.0, ..t.clone() },
            Typography { weight: 450, ..t.clone() },
            Typography { line_spacing: 125, ..t.clone() },
            Typography { word_spacing: 90, ..t.clone() },
            Typography { paragraphs: super::super::Paragraphs::Spaced, ..t.clone() },
            Typography { spaced_indent: true, ..t.clone() },
            Typography { paragraph_spacing: 100, ..t.clone() },
            Typography { alignment: super::super::Alignment::Left, ..t.clone() },
            Typography { alignment: super::super::Alignment::Justify, ..t.clone() },
            Typography { hyphenate: false, ..t.clone() },
            Typography { book_styles: false, ..t.clone() },
            Typography { book_margins: false, ..t.clone() },
            Typography { book_line_spacing: false, ..t.clone() },
        ] {
            assert_ne!(k, key(&layout, &changed, &p, 300, 7, "en"), "{changed:?}");
        }
        // These only redraw.
        assert_eq!(k, key(&layout, &Typography { contrast: 4, ..t.clone() }, &p, 300, 7, "en"));
        assert_eq!(k, key(&Layout { hanging_punctuation: false, ..layout.clone() }, &t, &p, 300, 7, "en"));
        assert_ne!(k, key(&Layout { width: 1696, height: 1272, ..layout.clone() }, &t, &p, 300, 7, "en"));
        assert_ne!(k, key(&Layout { shaping: TextShaping::Full, ..layout.clone() }, &t, &p, 300, 7, "en"));
        let to_footer = PageLayout { text_to_footer: true, ..p.clone() };
        assert_ne!(k, key(&layout, &t, &to_footer, 300, 7, "en"));
        // Only the effective two-page decision enters the key: in
        // portrait, at a huge font or right-to-left it stays off and the
        // key is the one-page key (before the setting existed).
        let two_pages = PageLayout { two_pages: true, ..p.clone() };
        let landscape = Layout { width: 1696, height: 1272, ..layout.clone() };
        assert_eq!(k, key(&layout, &t, &two_pages, 300, 7, "en"), "portrait keeps the old key");
        assert_ne!(
            key(&landscape, &t, &two_pages, 300, 7, "en"),
            key(&landscape, &t, &p, 300, 7, "en"),
            "landscape with two pages is another layout"
        );
        assert_eq!(
            key(&Layout { rtl: true, ..landscape.clone() }, &t, &two_pages, 300, 7, "en"),
            key(&landscape, &t, &p, 300, 7, "en"),
            "right-to-left shows one page"
        );
        let huge = Typography { size_pt: 24.0, ..t.clone() };
        assert_eq!(
            key(&landscape, &huge, &two_pages, 300, 7, "en"),
            key(&landscape, &huge, &p, 300, 7, "en"),
            "over the font limit shows one page"
        );
        assert_ne!(k, key(&layout, &t, &p, 300, 8, "en"), "a font file added or removed");
        assert_ne!(k, key(&layout, &t, &p, 300, 7, "ar"), "a detected language crengine hyphenates in");
        let job_key = key(&layout, &t, &p, 300, 7, "");
        let job = Job { layout, typography: t, page: p, dpi: 300, font_hash: 7 };
        assert_eq!(job.key(), job_key);
        let json = serde_json::to_string(&job).unwrap();
        assert_eq!(serde_json::from_str::<Job>(&json).unwrap(), job);
    }

    #[test]
    fn reports_round_trip_as_lines() {
        let report = Report::Prepared {
            key: "k".into(),
            path: "/a b.epub".into(),
            stamp: Stamp::default(),
            parse_ms: 1,
            layout_ms: 2,
            close_ms: 3,
            pages: 4,
        };
        let line = serde_json::to_string(&report).unwrap();
        assert!(!line.contains('\n'));
        assert_eq!(serde_json::from_str::<Report>(&line).unwrap(), report);
    }

    #[test]
    fn candidates_for_job_promotes_rtl_without_wiping_ltr_record() {
        use crate::library::language::{DETECTOR_VERSION, DetectedLanguage};
        let mut ltr = at(1, "/ltr.epub");
        ltr.metadata.language = "en".into();
        let mut rtl = at(2, "/rtl.epub");
        rtl.metadata.language = String::new();
        rtl.metadata.title = "Untitled".into();
        let summary = home(&[(&ltr, 30, 0, false), (&rtl, 20, 0, false)]);
        let job = Job {
            layout: Layout {
                width: 1272,
                height: 1696,
                margins: [83; 4],
                font_size: 42,
                shaping: TextShaping::Light,
                rtl: false,
                hanging_punctuation: true,
            },
            typography: Typography::default(),
            page: PageLayout::default(),
            dpi: 300,
            font_hash: 7,
        };
        let saved = |id: &str| {
            (id == "2").then(|| DetectedLanguage { code: "ar".into(), reliable: true, version: DETECTOR_VERSION })
        };
        let mut record = Record::default();
        let picks = candidates_for_job(&summary, &index(vec![ltr.clone(), rtl.clone()]), None, &record, &job, saved);
        assert_eq!(picks.len(), 2);
        assert_eq!(picks[0].layout.shaping, TextShaping::Light);
        assert_eq!(picks[1].layout.shaping, TextShaping::Full);
        assert_eq!(picks[1].language, "ar");
        // Noting the RTL book at its Full key keeps the LTR book at its Light key.
        record.note(&picks[0].key, &picks[0].path, picks[0].stamp.clone(), false, false);
        record.note(&picks[1].key, &picks[1].path, picks[1].stamp.clone(), false, false);
        assert!(record.has(&picks[0].key, &ltr.path, &ltr.stamp));
        assert!(record.has(&picks[1].key, &rtl.path, &rtl.stamp));
        assert!(candidates_for_job(&summary, &index(vec![ltr, rtl]), None, &record, &job, saved).is_empty());
    }

    #[test]
    fn slow_books_are_skipped_across_keys_reopens_and_legacy_records() {
        let dir = tempfile::tempdir().unwrap();
        let slow_path = dir.path().join("huge.fb2");
        let fast_path = dir.path().join("short.epub");
        std::fs::write(&slow_path, vec![b'a'; MIN_CACHED_SIZE as usize]).unwrap();
        std::fs::write(&fast_path, vec![b'b'; MIN_CACHED_SIZE as usize]).unwrap();
        let slow_stamp = stamp_of(&slow_path).unwrap();
        let fast_stamp = stamp_of(&fast_path).unwrap();
        let mut slow_book = at(1, slow_path.to_str().unwrap());
        slow_book.stamp = slow_stamp.clone();
        let mut fast_book = at(2, fast_path.to_str().unwrap());
        fast_book.stamp = fast_stamp.clone();
        let summary = home(&[(&slow_book, 30, 0, false), (&fast_book, 20, 0, false)]);

        let mut runner = Runner::new(Some(dir.path()));
        runner.laid_out("v0.3.0-k1", &slow_path, SLOW_LAYOUT_MS);
        // A fast cached reopen at the same stamp must not clear the slow flag.
        runner.laid_out("v0.3.0-k1", &slow_path, 5);
        runner.laid_out("v0.3.0-k1", &fast_path, SLOW_LAYOUT_MS - 1);
        runner.save_record();

        let reloaded = Record::load(&Record::path(dir.path()));
        assert!(reloaded.is_slow(&slow_path, &slow_stamp));
        assert!(!reloaded.is_slow(&fast_path, &fast_stamp));

        // After a settings change or app update (different key), the slow book
        // stays skipped while the fast book is laid out again.
        let picks = candidates(&summary, &index(vec![slow_book.clone(), fast_book.clone()]), None, &reloaded, "v0.3.1");
        assert_eq!(paths(&picks), [fast_path.to_str().unwrap()]);

        // Changing the file itself clears the match so the new file is tried.
        slow_book.stamp.size += 1;
        let picks = candidates(&summary, &index(vec![slow_book, fast_book]), None, &reloaded, "v0.3.1");
        assert_eq!(paths(&picks), [slow_path.to_str().unwrap(), fast_path.to_str().unwrap()]);

        // Legacy prepared.json entries without `slow` load cleanly as not slow.
        let legacy = serde_json::json!({
            "books": [{ "path": fast_path, "stamp": fast_stamp, "key": "old", "failed": false }]
        });
        let parsed: Record = serde_json::from_value(legacy).unwrap();
        assert!(!parsed.is_slow(&fast_path, &fast_stamp));
    }

    thread_local!(static SPAWNS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) });
    // The record file's bytes as they were when the spawner last ran.
    thread_local!(static RECORD_AT_SPAWN: std::cell::RefCell<(std::path::PathBuf, Vec<u8>)> = Default::default());
    fn counting_spawner(_: &Job) -> Result<Child> {
        SPAWNS.with(|n| n.set(n.get() + 1));
        RECORD_AT_SPAWN.with(|r| {
            let mut r = r.borrow_mut();
            r.1 = std::fs::read(&r.0).unwrap_or_default();
        });
        anyhow::bail!("not spawned in tests")
    }

    #[test]
    fn start_spawns_only_when_a_book_needs_layout_and_saves_the_record_first() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("book.epub");
        std::fs::write(&path, vec![b'a'; MIN_CACHED_SIZE as usize]).unwrap();
        let mut b = at(1, path.to_str().unwrap());
        b.stamp = stamp_of(&path).unwrap();
        let store = crate::store::Store::at(dir.path().to_path_buf());
        store.save_library(&index(vec![b])).unwrap();
        let job = Job {
            layout: Layout {
                width: 1272,
                height: 1696,
                margins: [83; 4],
                font_size: 42,
                shaping: TextShaping::Light,
                rtl: false,
                hanging_punctuation: true,
            },
            typography: Typography::default(),
            page: PageLayout::default(),
            dpi: 300,
            font_hash: 7,
        };
        let mut runner = Runner::new(Some(dir.path()));
        runner.store = store;
        runner.spawner = counting_spawner;
        SPAWNS.with(|n| n.set(0));

        // A new book is eligible: the run starts as before.
        runner.start(&job, |_| {});
        assert_eq!(SPAWNS.with(|n| n.get()), 1);

        // The app laid it out at the book's own key (an open, say): nothing
        // is left, so no child starts, and the note reaches the disk first.
        let (home, index) = (runner.store.home_summary().unwrap_or_default(), runner.store.library());
        let picked = candidates_for_job(&home, &index, Some(&HashSet::new()), &Record::default(), &job, |_| None);
        runner.laid_out(&picked[0].key, &path, 0);
        runner.start(&job, |_| {});
        assert_eq!(SPAWNS.with(|n| n.get()), 1, "nothing to lay out");
        let saved = Record::load(&Record::path(dir.path()));
        assert!(saved.has(&picked[0].key, &path, &picked[0].stamp));

        // The file changed: it is eligible again.
        std::fs::write(&path, vec![b'b'; MIN_CACHED_SIZE as usize + 1]).unwrap();
        let mut changed = index.books[0].clone();
        changed.stamp = stamp_of(&path).unwrap();
        runner.store.save_library(&self::index(vec![changed])).unwrap();
        runner.start(&job, |_| {});
        assert_eq!(SPAWNS.with(|n| n.get()), 2);

        // An unsaved note for book A, with book B eligible: the child that
        // starts reads the record from disk, so A's note is there first.
        let noted = dir.path().join("noted.epub");
        std::fs::write(&noted, vec![b'c'; MIN_CACHED_SIZE as usize]).unwrap();
        let mut a = at(2, noted.to_str().unwrap());
        a.stamp = stamp_of(&noted).unwrap();
        let mut b = runner.store.library().books[0].clone();
        b.stamp = stamp_of(&path).unwrap();
        let both = self::index(vec![a.clone(), b]);
        runner.store.save_library(&both).unwrap();
        let (home, index) = (runner.store.home_summary().unwrap_or_default(), runner.store.library());
        let picked = candidates_for_job(&home, &index, Some(&HashSet::new()), &Record::default(), &job, |_| None);
        let key = &picked.iter().find(|p| p.path == noted).unwrap().key;
        runner.laid_out(key, &noted, 0);
        RECORD_AT_SPAWN.with(|r| r.borrow_mut().0 = Record::path(dir.path()));
        runner.start(&job, |_| {});
        assert_eq!(SPAWNS.with(|n| n.get()), 3);
        let on_disk = RECORD_AT_SPAWN.with(|r| String::from_utf8(r.borrow().1.clone()).unwrap());
        assert!(on_disk.contains("noted.epub"), "A's note is saved before the spawn: {on_disk}");
    }
}
