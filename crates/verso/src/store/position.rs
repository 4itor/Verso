//! One FIFO for presented positions. Barriers retry the latest failed save and
//! acknowledge only after the durable write; speculative pages never enter it.
//! Reading statistics ride the same FIFO, best effort: a failed write is
//! logged and retried at the next barrier, never reported. Their derived
//! files wait until the queue is idle, after the barrier's acknowledgement.
use super::{BookState, BookWrite, HiddenSection, ReadingMark, Store};
use crate::stats::{Sitting, Title, store::Finish, store::Recorder};
use crate::{
    document::Position, document::pdf::PdfView, library::language::DetectedLanguage, platform::Waker,
    reader::speed::ReadingSpeed,
};
use anyhow::{Context, Result};
use std::sync::mpsc;
use std::thread::JoinHandle;

#[derive(Clone)]
pub struct Presented {
    pub reading_info: Option<Box<crate::reader::reading_info::ReadingInfo>>,
    pub position: Position,
    pub page: usize,
    pub progress: u32,
    /// Raw text progress when `progress` holds main progress that differs from it.
    pub raw_progress: Option<u32>,
    /// The book's left-out Contents entries, when ones that no longer
    /// resolve were dropped: they go with the next position save.
    pub hidden_sections: Option<Vec<HiddenSection>>,
    /// The book's reading speed, when it has samples.
    pub speed: Option<ReadingSpeed>,
    pub at: u64,
}
/// Something chosen for the book in the lookup card.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Choice {
    /// The dictionary set to look words up in.
    DictionarySet(String),
    /// The Wikipedia edition, by language code.
    WikipediaLanguage(String),
}
/// A change to the book's reading status made in the reader.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// Reached the end: finished at this time (Unix seconds), ending a re-read.
    Finished(u64),
    /// *Undo* on the end-of-book sheet: unfinished at this time.
    Unfinished(u64),
    /// Reading a finished book again.
    Rereading,
    /// Resumed reading a "did not finish" book on a forward page turn.
    Resumed(u64),
}
enum Command {
    Save(Presented),
    /// Saved in order with positions, so a page-turn save never writes back
    /// an older label.
    Status(Status),
    /// The global reading speed that seeds books opened for the first time.
    Seed(ReadingSpeed),
    /// The book's detected language, saved in order with its positions so
    /// neither write loses the other.
    Language(DetectedLanguage),
    /// The KOReader position offered, taken or recorded on open, saved in
    /// order with positions for the same reason.
    Seen(crate::koreader::Seen),
    /// The server position offered or answered (progress sync), in order
    /// with positions for the same reason.
    SyncSeen(crate::sync::Seen),
    /// Reading statistics: snapshots of sittings, in order with positions
    /// so both update the same `BookState`.
    Stats(Vec<Sitting>),
    /// The book's name for the statistics.
    Title(Title),
    /// A PDF's view, crop and contrast, in order with positions.
    PdfView(PdfView),
    /// A lookup card choice, in order with positions; the sender gets the
    /// write's result, which the reader shows.
    Choice(Choice, mpsc::Sender<Result<()>>),
    /// Whether marked non-linear notes are left out of progress for this book,
    /// in order with positions.
    HideNotes(bool),
    /// The Contents entries left out of progress, in order with positions.
    HiddenSections(Vec<HiddenSection>),
    /// The temporary mid-page reading mark, in order with positions.
    ReadingMark(Option<ReadingMark>),
    Flush(mpsc::Sender<Result<()>>),
    Stop,
}
trait Backend: Send + 'static {
    fn save(&mut self, p: &Presented) -> Result<()>;
    fn flush_home(&mut self) {}
    fn seed(&mut self, _speed: &ReadingSpeed) -> Result<()> {
        Ok(())
    }
    fn language(&mut self, _detected: &DetectedLanguage) -> Result<()> {
        Ok(())
    }
    fn seen(&mut self, _seen: &crate::koreader::Seen) -> Result<()> {
        Ok(())
    }
    fn sync_seen(&mut self, _seen: &crate::sync::Seen) -> Result<()> {
        Ok(())
    }
    fn status(&mut self, _status: Status) -> Result<()> {
        Ok(())
    }
    fn stats(&mut self, _sittings: &[Sitting]) -> Result<()> {
        Ok(())
    }
    fn title(&mut self, _title: Title) {}
    /// Nothing is queued: deferred, derived writes may run.
    fn idle(&mut self) {}
    fn pdf_view(&mut self, _view: &PdfView) -> Result<()> {
        Ok(())
    }
    fn choice(&mut self, _choice: &Choice) -> Result<()> {
        Ok(())
    }
    fn hide_notes(&mut self, _hide: bool) -> Result<()> {
        Ok(())
    }
    fn hidden_sections(&mut self, _sections: &[HiddenSection]) -> Result<()> {
        Ok(())
    }
    fn reading_mark(&mut self, _mark: Option<&ReadingMark>) -> Result<()> {
        Ok(())
    }
}
struct StoreBackend {
    store: Store,
    id: String,
    fresh_open: bool,
    home_dirty: bool,
    /// Last durable `BookState` written by this worker and the external
    /// `Store::book_saves` generation it came from, so routine page turns
    /// avoid re-reading `books/<id>.json`.
    cached: Option<(BookState, u64)>,
    /// `Store::book_saves` when the book opened: a removal after it (the
    /// book was deleted, from the web app say) is one to respect.
    opened_at: u64,
    /// The record was removed while the book was open: later writes would
    /// bring it back, so they stop.
    removed: bool,
    stats: Recorder,
    /// The user guide (`crate::guide`): its own state is kept, but nothing
    /// derived about it (Home, the opened order, statistics, the global
    /// reading speed, the finished status).
    guide: bool,
}
impl StoreBackend {
    fn new(store: Store, id: String) -> Self {
        let stats = Recorder::new(store.root(), id.clone());
        let opened_at = store.book_saves();
        let guide = crate::guide::is(&id);
        Self { store, id, fresh_open: true, home_dirty: false, cached: None, opened_at, removed: false, stats, guide }
    }
    /// The book's state to change and write back while the returned lock is
    /// held, so no external write lands in between (`Store::lock_books`).
    /// None once the record was removed under this worker.
    fn take_state(&mut self) -> Result<Option<(BookState, u64, BookWrite)>> {
        if self.removed {
            return Ok(None);
        }
        let lock = self.store.lock_books();
        let generation = self.store.book_saves();
        let state = match self.cached.take() {
            Some((state, cached_gen)) if cached_gen == generation => state,
            cached => match self.store.book_state_to_edit(&self.id)? {
                Some(state) => state,
                // It was there when this worker last wrote it, or was deleted
                // before the first save (a book never saved has no record).
                None if cached.is_some() || self.store.book_removed_since(&self.id, self.opened_at) => {
                    log::info!("not saving the state of {}: it was removed", self.id);
                    self.removed = true;
                    return Ok(None);
                }
                None => BookState::default(),
            },
        };
        Ok(Some((state, generation, lock)))
    }
    /// Writes a state from `take_state` and lets go of the lock.
    fn write(&mut self, state: BookState, generation: u64, lock: BookWrite) -> Result<()> {
        self.store.write_book(&lock, &self.id, &state)?;
        drop(lock);
        self.cached = Some((state, generation));
        Ok(())
    }
    /// Reads the current state, applies `edit`, and writes it back under the book lock.
    fn edit_state(&mut self, edit: impl FnOnce(&mut BookState)) -> Result<()> {
        let Some((mut state, generation, lock)) = self.take_state()? else { return Ok(()) };
        edit(&mut state);
        self.write(state, generation, lock)
    }
}
impl Backend for StoreBackend {
    fn save(&mut self, p: &Presented) -> Result<()> {
        let Some((mut state, generation, lock)) = self.take_state()? else { return Ok(()) };
        state.presented(p, self.fresh_open);
        // `scripts/perf` reads this line.
        let started = std::time::Instant::now();
        let result = self.write(state, generation, lock);
        log::debug!("position write: {:?}, ok={}", started.elapsed(), result.is_ok());
        result?;
        // Update Home on the first presented save of an open session so this
        // book becomes the resume book; routine page turns defer Home until Flush.
        if std::mem::replace(&mut self.fresh_open, false) {
            if let Some((state, _)) = &self.cached
                && !self.guide
            {
                self.store.sync_home(&self.id, state);
            }
            self.home_dirty = false;
        } else {
            self.home_dirty = !self.guide;
        }
        Ok(())
    }
    fn flush_home(&mut self) {
        if !self.home_dirty {
            return;
        }
        self.home_dirty = false;
        // Re-read after any external write (another book's counts too, and
        // not every external write updates Home: `save_books`).
        match self.take_state() {
            Ok(Some((state, generation, lock))) => {
                drop(lock);
                self.store.sync_home(&self.id, &state);
                self.cached = Some((state, generation));
            }
            Ok(None) => {}
            Err(e) => log::warn!("updating Home summary: {e:#}"),
        }
    }
    fn seed(&mut self, speed: &ReadingSpeed) -> Result<()> {
        if self.guide {
            return Ok(());
        }
        self.store.save_reading_speed(speed)
    }
    fn language(&mut self, detected: &DetectedLanguage) -> Result<()> {
        self.edit_state(|state| state.language = Some(detected.clone()))
    }
    fn seen(&mut self, seen: &crate::koreader::Seen) -> Result<()> {
        self.edit_state(|state| state.koreader_seen = Some(seen.clone()))
    }
    fn sync_seen(&mut self, seen: &crate::sync::Seen) -> Result<()> {
        self.edit_state(|state| state.sync_seen = Some(seen.clone()))
    }
    fn pdf_view(&mut self, view: &PdfView) -> Result<()> {
        self.edit_state(|state| state.pdf = Some(view.clone()))
    }
    fn choice(&mut self, choice: &Choice) -> Result<()> {
        self.edit_state(|state| match choice {
            Choice::DictionarySet(set) => state.dictionary_set = Some(set.clone()),
            Choice::WikipediaLanguage(code) => state.wikipedia_language = Some(code.clone()),
        })
    }
    fn hide_notes(&mut self, hide: bool) -> Result<()> {
        self.edit_state(|state| state.hide_notes = Some(hide))
    }
    fn hidden_sections(&mut self, sections: &[HiddenSection]) -> Result<()> {
        self.edit_state(|state| state.hidden_sections = sections.to_vec())
    }
    fn reading_mark(&mut self, mark: Option<&ReadingMark>) -> Result<()> {
        self.edit_state(|state| state.reading_mark = mark.cloned())
    }
    fn status(&mut self, status: Status) -> Result<()> {
        if self.guide {
            return Ok(());
        }
        let Some((mut state, generation, lock)) = self.take_state()? else { return Ok(()) };
        let old = state.clone();
        let changed = match status {
            Status::Finished(at) => state.mark_finished(true, at),
            Status::Unfinished(at) => state.mark_finished(false, at),
            Status::Rereading => {
                let start = state.finished && !state.rereading;
                state.rereading |= start;
                start
            }
            Status::Resumed(at) => state.mark_did_not_finish(false, at),
        };
        if !changed {
            drop(lock);
            self.cached = Some((state, generation));
            return Ok(());
        }
        let finish = Finish::between(&self.id, &old, &state, self.stats.zone());
        self.write(state, generation, lock)?;
        // Home and Library show the new label on return.
        if let Some((state, _)) = &self.cached {
            self.store.sync_home(&self.id, state);
        }
        if let Some(finish) = finish {
            self.store.record_finished(&[(finish, self.stats.title().cloned())]);
        }
        Ok(())
    }
    fn stats(&mut self, sittings: &[Sitting]) -> Result<()> {
        if self.guide {
            return Ok(());
        }
        self.stats.write_sessions(sittings)?;
        let Some((mut state, generation, lock)) = self.take_state()? else { return Ok(()) };
        let mut stats = state.stats.take().unwrap_or_default();
        self.stats.apply(sittings, &mut stats);
        state.stats = Some(stats);
        self.write(state, generation, lock)?;
        self.stats.state_saved(sittings);
        Ok(())
    }
    fn title(&mut self, title: Title) {
        self.stats.set_title(title);
    }
    fn idle(&mut self) {
        if let Err(e) = self.stats.write_derived() {
            log::warn!("saving the statistics summary: {e:#}");
        }
    }
}
/// Logs a best-effort FIFO write failure without notifying the UI.
fn best_effort(what: &str, result: Result<()>) {
    if let Err(e) = result {
        log::warn!("saving {what}: {e:#}");
    }
}
/// Writes statistics, keeping what failed (the latest snapshot of each
/// sitting) for the next try.
fn write_stats(backend: &mut impl Backend, failed: &mut Vec<Sitting>, sittings: Vec<Sitting>) {
    failed.retain(|f| !sittings.iter().any(|s| s.key == f.key));
    failed.extend(sittings);
    if failed.is_empty() {
        return;
    }
    match backend.stats(failed) {
        Ok(()) => failed.clear(),
        Err(e) => log::warn!("saving reading statistics: {e:#}"),
    }
}
/// Retries the failed position save and the failed status change,
/// forgetting each once it's written. Returns the first error.
fn retry(backend: &mut impl Backend, failed: &mut Option<Presented>, failed_status: &mut Option<Status>) -> Result<()> {
    let saved = failed.as_ref().map_or(Ok(()), |p| backend.save(p));
    if saved.is_ok() {
        *failed = None;
    }
    let status = failed_status.map_or(Ok(()), |s| backend.status(s));
    if status.is_ok() {
        *failed_status = None;
    }
    saved.and(status)
}
fn coalesce(mut c: Command, rx: &mpsc::Receiver<Command>, pending: &mut Option<Command>) -> Command {
    while matches!(c, Command::Save(_)) {
        match rx.try_recv() {
            // A dropped save's pruned Contents list goes with the one kept.
            Ok(Command::Save(mut next)) => {
                if let Command::Save(dropped) = &mut c
                    && next.hidden_sections.is_none()
                {
                    next.hidden_sections = dropped.hidden_sections.take();
                }
                c = Command::Save(next);
            }
            Ok(next) => {
                *pending = Some(next);
                break;
            }
            Err(_) => break,
        }
    }
    c
}
pub struct Writer {
    tx: mpsc::Sender<Command>,
    results: mpsc::Receiver<Result<()>>,
    join: Option<JoinHandle<()>>,
}
impl Writer {
    pub fn new(store: Store, id: String, waker: Waker) -> Self {
        Self::start_backend(waker, StoreBackend::new(store, id))
    }
    #[cfg(test)]
    fn start(waker: Waker, write: impl FnMut(&Presented) -> Result<()> + Send + 'static) -> Self {
        struct FnBackend<F>(F);
        impl<F: FnMut(&Presented) -> Result<()> + Send + 'static> Backend for FnBackend<F> {
            fn save(&mut self, p: &Presented) -> Result<()> {
                (self.0)(p)
            }
        }
        Self::start_backend(waker, FnBackend(write))
    }
    fn start_backend(waker: Waker, mut backend: impl Backend) -> Self {
        let (tx, commands) = mpsc::channel();
        let (results, rx) = mpsc::channel();
        let join = std::thread::Builder::new()
            .name("verso-position".into())
            .spawn(move || {
                let mut failed = None;
                let mut failed_status = None;
                let mut failed_stats = Vec::new();
                let mut was_error = false;
                let mut pending = None;
                // `clean`: nothing failed is left to retry, so a success
                // after an error is a recovery.
                let report = |result: Result<()>, was_error: &mut bool, clean: bool| match &result {
                    Err(e) => {
                        log::error!("saving position: {e:#}");
                        *was_error = true;
                        let _ = results.send(result);
                        waker.wake();
                    }
                    Ok(()) if *was_error && clean => {
                        *was_error = false;
                        let _ = results.send(result);
                        waker.wake();
                    }
                    Ok(()) => {}
                };
                loop {
                    let command = match pending.take() {
                        Some(command) => command,
                        None => match commands.try_recv() {
                            Ok(command) => command,
                            // After a barrier's acknowledgement rather than before it.
                            Err(mpsc::TryRecvError::Empty) => {
                                backend.idle();
                                match commands.recv() {
                                    Ok(command) => command,
                                    Err(_) => break,
                                }
                            }
                            Err(mpsc::TryRecvError::Disconnected) => break,
                        },
                    };
                    match coalesce(command, &commands, &mut pending) {
                        Command::Save(p) => {
                            let result = backend.save(&p);
                            failed = result.is_err().then_some(p);
                            report(result, &mut was_error, failed_status.is_none());
                        }
                        Command::Status(status) => {
                            let result = backend.status(status);
                            failed_status = result.is_err().then_some(status);
                            report(result, &mut was_error, failed.is_none());
                        }
                        Command::Flush(done) => {
                            write_stats(&mut backend, &mut failed_stats, Vec::new());
                            let result = retry(&mut backend, &mut failed, &mut failed_status);
                            if result.is_ok() {
                                was_error = false;
                                backend.flush_home();
                            }
                            // The UI can consume failure/recovery notifications even
                            // while waiting at a barrier. Keep the acknowledgement separate.
                            if let Err(e) = &result {
                                report(Err(anyhow::anyhow!("{e:#}")), &mut was_error, false);
                            }
                            let _ = done.send(result);
                        }
                        // Best effort: a missing seed only delays time left for a new book.
                        Command::Seed(speed) => best_effort("reading speed", backend.seed(&speed)),
                        // Best effort: without it the book is detected again on its next open.
                        Command::Language(detected) => best_effort("book language", backend.language(&detected)),
                        // Best effort: without it the same position is offered again.
                        Command::Seen(seen) => best_effort("the KOReader position seen", backend.seen(&seen)),
                        Command::SyncSeen(seen) => best_effort("the server position seen", backend.sync_seen(&seen)),
                        Command::Stats(sittings) => write_stats(&mut backend, &mut failed_stats, sittings),
                        Command::Title(title) => backend.title(title),
                        // Best effort: without it the book opens in its last saved view.
                        Command::PdfView(view) => best_effort("the PDF view", backend.pdf_view(&view)),
                        Command::Choice(choice, done) => {
                            let _ = done.send(backend.choice(&choice));
                        }
                        // Best effort: without it the book opens with its previous switch value.
                        Command::HideNotes(hide) => best_effort("the hide-notes switch", backend.hide_notes(hide)),
                        // Best effort: without it the book opens with its previous sections.
                        Command::HiddenSections(sections) => {
                            // A failed save's pruned list is older: its retry
                            // must not write it over this one.
                            if let Some(p) = &mut failed {
                                p.hidden_sections = None;
                            }
                            best_effort("the sections left out of progress", backend.hidden_sections(&sections));
                        }
                        // Best effort: temporary mid-page reading mark.
                        Command::ReadingMark(mark) => {
                            best_effort("the reading mark", backend.reading_mark(mark.as_ref()));
                        }
                        Command::Stop => {
                            write_stats(&mut backend, &mut failed_stats, Vec::new());
                            if let Err(e) = retry(&mut backend, &mut failed, &mut failed_status) {
                                log::error!("saving position: {e:#}");
                            }
                            if failed.is_none() {
                                backend.flush_home();
                            }
                            break;
                        }
                    }
                }
                backend.idle();
            })
            .expect("start position thread");
        Self { tx, results: rx, join: Some(join) }
    }
    pub fn save(&self, position: Presented) -> Result<()> {
        self.tx.send(Command::Save(position)).context("position worker stopped")
    }
    /// Queues the global reading speed; nothing waits for it.
    pub fn seed(&self, speed: ReadingSpeed) {
        let _ = self.tx.send(Command::Seed(speed));
    }
    /// Queues the book's detected language; nothing waits for it.
    pub fn save_language(&self, detected: DetectedLanguage) {
        let _ = self.tx.send(Command::Language(detected));
    }
    /// Queues a change to the finished label, after the positions before it.
    /// A failure shows like a failed position save and is retried at the
    /// next flush.
    pub fn status(&self, status: Status) {
        let _ = self.tx.send(Command::Status(status));
    }
    /// Queues sittings for the reading statistics; nothing waits for them.
    pub fn stats(&self, sittings: Vec<Sitting>) {
        let _ = self.tx.send(Command::Stats(sittings));
    }
    /// Names the book in the reading statistics.
    pub fn stats_title(&self, title: Title) {
        let _ = self.tx.send(Command::Title(title));
    }
    /// Queues the KOReader position dealt with on open; nothing waits for it.
    pub fn save_seen(&self, seen: crate::koreader::Seen) {
        let _ = self.tx.send(Command::Seen(seen));
    }
    /// Queues the server position dealt with; nothing waits for it.
    pub fn save_sync_seen(&self, seen: crate::sync::Seen) {
        let _ = self.tx.send(Command::SyncSeen(seen));
    }
    /// Queues a PDF's view; nothing waits for it.
    pub fn save_pdf_view(&self, view: PdfView) {
        let _ = self.tx.send(Command::PdfView(view));
    }
    /// Saves a lookup card choice after the positions before it, and waits
    /// for the write. A removed book stays removed.
    pub fn save_choice(&self, choice: Choice) -> Result<()> {
        let (done, result) = mpsc::channel();
        self.tx.send(Command::Choice(choice, done)).context("position worker stopped")?;
        result.recv().context("position worker stopped before saving")?
    }
    /// Queues the book's leave-notes-out-of-progress switch; nothing waits for it.
    pub fn save_hide_notes(&self, hide: bool) {
        let _ = self.tx.send(Command::HideNotes(hide));
    }
    /// Queues the book's left-out Contents entries; nothing waits for them.
    pub fn save_hidden_sections(&self, sections: Vec<HiddenSection>) {
        let _ = self.tx.send(Command::HiddenSections(sections));
    }
    /// Queues the book's temporary mid-page reading mark; nothing waits for it.
    pub fn save_reading_mark(&self, mark: Option<ReadingMark>) {
        let _ = self.tx.send(Command::ReadingMark(mark));
    }
    pub fn drain(&self) -> impl Iterator<Item = Result<()>> + '_ {
        self.results.try_iter()
    }
    pub fn flush(&self) -> Result<()> {
        let (done, result) = mpsc::channel();
        self.tx.send(Command::Flush(done)).context("position worker stopped")?;
        result.recv().context("position worker stopped before completing saves")?
    }
}
impl Drop for Writer {
    fn drop(&mut self) {
        // Also drain submitted saves during error unwinding / an unexpected close.
        let _ = self.tx.send(Command::Stop);
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};
    fn presented(page: usize) -> Presented {
        Presented {
            reading_info: None,
            position: Position(format!("page-{page}")),
            page,
            progress: 1234,
            raw_progress: None,
            hidden_sections: None,
            speed: None,
            at: 42,
        }
    }
    #[test]
    fn slow_writes_leave_submission_free_and_barrier_waits_for_every_save_in_order() {
        let (entered, started) = mpsc::channel();
        let (release, gate) = mpsc::channel();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let saved = seen.clone();
        let writer = Writer::start(Waker::new(|| {}), move |p| {
            entered.send(p.page).unwrap();
            gate.recv().unwrap();
            saved.lock().unwrap().push(p.page);
            Ok(())
        });
        writer.save(presented(1)).unwrap();
        assert_eq!(started.recv().unwrap(), 1);
        writer.save(presented(2)).unwrap(); // Must return while save 1 is blocked.
        let (complete, completed) = mpsc::channel();
        let waiter = std::thread::spawn(move || {
            writer.flush().unwrap();
            complete.send(()).unwrap();
        });
        assert!(completed.try_recv().is_err());
        release.send(()).unwrap();
        assert_eq!(started.recv().unwrap(), 2);
        assert!(completed.try_recv().is_err());
        release.send(()).unwrap();
        completed.recv().unwrap();
        waiter.join().unwrap();
        assert_eq!(*seen.lock().unwrap(), vec![1, 2]);
    }
    #[test]
    fn failures_wake_ui_and_flush_retries_latest_without_replaying_an_old_position() {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let saved = seen.clone();
        let (wake, wakes) = mpsc::channel();
        let mut attempt = 0;
        let writer = Writer::start(
            Waker::new(move || {
                let _ = wake.send(());
            }),
            move |p| {
                attempt += 1;
                saved.lock().unwrap().push(p.page);
                anyhow::ensure!(attempt > 2, "disk full");
                Ok(())
            },
        );
        writer.save(presented(1)).unwrap();
        wakes.recv().unwrap();
        assert!(writer.drain().next().unwrap().is_err());
        assert!(writer.flush().is_err()); // Still failing, must not acknowledge success.
        writer.save(presented(2)).unwrap();
        writer.flush().unwrap();
        assert_eq!(*seen.lock().unwrap(), vec![1, 1, 2]);
        assert!(writer.drain().last().unwrap().is_ok());
    }
    #[test]
    fn drop_completes_submitted_saves_and_retries_a_failed_one() {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let saved = seen.clone();
        let writer = Writer::start(Waker::new(|| {}), move |p| {
            let mut seen = saved.lock().unwrap();
            seen.push(p.page);
            anyhow::ensure!(seen.len() > 1, "disk busy");
            Ok(())
        });
        writer.save(presented(7)).unwrap();
        drop(writer);
        assert_eq!(*seen.lock().unwrap(), vec![7, 7]);
    }
    #[test]
    fn initial_failure_keeps_fresh_open_flags_until_a_successful_write() -> Result<()> {
        let root = std::env::temp_dir().join(format!("verso-position-first-failure-{}", std::process::id()));
        let store = Store::at(root.clone());
        store.save_book(
            "book",
            &super::super::BookState { finished: true, hidden_from_continue: true, ..Default::default() },
        )?;
        let tmp = store.book_path("book").with_extension("json.tmp");
        std::fs::create_dir(&tmp)?;
        let writer = Writer::new(store.clone(), "book".into(), Waker::new(|| {}));
        writer.save(presented(1))?;
        assert!(writer.flush().is_err());
        assert!(store.book("book").finished);
        std::fs::remove_dir(&tmp)?;
        writer.save(presented(2))?;
        writer.flush()?;
        let saved = store.book("book");
        assert_eq!(saved.page, 2);
        assert!(saved.finished && !saved.hidden_from_continue, "opening unhides but keeps finished");
        drop(writer);
        std::fs::remove_dir_all(root)?;
        Ok(())
    }
    #[test]
    fn coalesces_queued_saves_without_dropping_flush_or_metadata() {
        let (entered, started) = mpsc::channel();
        let (release, gate) = mpsc::channel();
        let events = Arc::new(Mutex::new(Vec::new()));
        struct Probe {
            entered: mpsc::Sender<usize>,
            gate: mpsc::Receiver<()>,
            events: Arc<Mutex<Vec<String>>>,
        }
        impl Backend for Probe {
            fn save(&mut self, p: &Presented) -> Result<()> {
                let _ = self.entered.send(p.page);
                self.gate.recv().unwrap();
                self.events.lock().unwrap().push(format!("save:{}", p.page));
                Ok(())
            }
            fn flush_home(&mut self) {
                self.events.lock().unwrap().push("flush_home".into());
            }
            fn language(&mut self, detected: &DetectedLanguage) -> Result<()> {
                self.events.lock().unwrap().push(format!("lang:{}", detected.code));
                Ok(())
            }
        }
        let writer = Writer::start_backend(Waker::new(|| {}), Probe { entered, gate, events: events.clone() });
        writer.save(presented(1)).unwrap();
        assert_eq!(started.recv().unwrap(), 1);
        // Queue rapid saves, a language update, more rapid saves, then Flush.
        writer.save(presented(2)).unwrap();
        writer.save(presented(3)).unwrap();
        writer.save(presented(4)).unwrap();
        writer.save_language(DetectedLanguage { code: "de".into(), reliable: true, version: 1 });
        writer.save(presented(5)).unwrap();
        writer.save(presented(6)).unwrap();
        let (complete, completed) = mpsc::channel();
        let waiter = std::thread::spawn(move || {
            writer.flush().unwrap();
            complete.send(()).unwrap();
            writer
        });
        // Release save 1 -> coalesces 2,3,4 into 4; runs lang:de; coalesces 5,6 into 6; flushes.
        release.send(()).unwrap();
        assert_eq!(started.recv().unwrap(), 4);
        release.send(()).unwrap();
        assert_eq!(started.recv().unwrap(), 6);
        release.send(()).unwrap();
        completed.recv().unwrap();
        let writer = waiter.join().unwrap();
        assert_eq!(*events.lock().unwrap(), vec!["save:1", "save:4", "lang:de", "save:6", "flush_home"]);
        drop(writer);
    }
    #[test]
    fn hide_notes_switch_keeps_its_order_between_page_saves() -> Result<()> {
        let (entered, started) = mpsc::channel();
        let (release, gate) = mpsc::channel();
        let events = Arc::new(Mutex::new(Vec::<String>::new()));
        struct Probe {
            entered: mpsc::Sender<usize>,
            gate: mpsc::Receiver<()>,
            events: Arc<Mutex<Vec<String>>>,
        }
        impl Backend for Probe {
            fn save(&mut self, p: &Presented) -> Result<()> {
                let _ = self.entered.send(p.page);
                self.gate.recv().unwrap();
                self.events.lock().unwrap().push(format!("save:{}", p.page));
                Ok(())
            }
            fn hide_notes(&mut self, hide: bool) -> Result<()> {
                self.events.lock().unwrap().push(format!("hide_notes:{hide}"));
                Ok(())
            }
        }
        let writer = Writer::start_backend(Waker::new(|| {}), Probe { entered, gate, events: events.clone() });
        writer.save(presented(1))?;
        assert_eq!(started.recv().unwrap(), 1);
        writer.save(presented(2))?;
        writer.save(presented(3))?;
        writer.save_hide_notes(true);
        writer.save(presented(4))?;
        writer.save(presented(5))?;
        let waiter = std::thread::spawn(move || {
            writer.flush().unwrap();
            writer
        });
        release.send(()).unwrap();
        assert_eq!(started.recv().unwrap(), 3);
        release.send(()).unwrap();
        assert_eq!(started.recv().unwrap(), 5);
        release.send(()).unwrap();
        let writer = waiter.join().unwrap();
        assert_eq!(*events.lock().unwrap(), vec!["save:1", "save:3", "hide_notes:true", "save:5"]);
        drop(writer);

        // Through StoreBackend, the switch and raw_progress survive a following page save.
        let dir = tempfile::tempdir()?;
        let store = Store::at(dir.path().to_path_buf());
        let writer = Writer::new(store.clone(), "book".into(), Waker::new(|| {}));
        writer.save(presented(1))?;
        writer.save_hide_notes(true);
        writer.save(Presented { progress: 5000, raw_progress: Some(4000), ..presented(2) })?;
        writer.flush()?;
        let saved = store.book("book");
        assert_eq!(
            (saved.page, saved.hide_notes, saved.progress, saved.raw_progress),
            (2, Some(true), 5000, Some(4000))
        );

        // The left-out sections too, and a pruned list riding on a save that
        // a later save replaces before it is written.
        let section = |position: &str| HiddenSection { position: position.into(), level: 1 };
        writer.save_hidden_sections(vec![section("a"), section("b")]);
        writer.save(presented(3))?;
        writer.flush()?;
        assert_eq!(
            (store.book("book").page, store.book("book").hidden_sections),
            (3, vec![section("a"), section("b")])
        );
        let (tx, commands) = mpsc::channel();
        tx.send(Command::Save(presented(5))).unwrap();
        let first = Presented { hidden_sections: Some(vec![section("a")]), ..presented(4) };
        let Command::Save(kept) = coalesce(Command::Save(first), &commands, &mut None) else { panic!("a save") };
        assert_eq!((kept.page, kept.hidden_sections), (5, Some(vec![section("a")])));

        // A failed save's pruned list, retried at Flush, doesn't overwrite a
        // list the reader saved after it.
        struct Flaky {
            fails: usize,
            sections: Arc<Mutex<Vec<HiddenSection>>>,
        }
        impl Backend for Flaky {
            fn save(&mut self, p: &Presented) -> Result<()> {
                if self.fails > 0 {
                    self.fails -= 1;
                    anyhow::bail!("disk full");
                }
                if let Some(sections) = &p.hidden_sections {
                    *self.sections.lock().unwrap() = sections.clone();
                }
                Ok(())
            }
            fn hidden_sections(&mut self, sections: &[HiddenSection]) -> Result<()> {
                *self.sections.lock().unwrap() = sections.to_vec();
                Ok(())
            }
        }
        let sections = Arc::new(Mutex::new(Vec::new()));
        let writer = Writer::start_backend(Waker::new(|| {}), Flaky { fails: 1, sections: sections.clone() });
        writer.save(Presented { hidden_sections: Some(vec![section("a")]), ..presented(1) })?;
        writer.save_hidden_sections(vec![section("a"), section("b")]);
        writer.flush()?;
        assert_eq!(*sections.lock().unwrap(), [section("a"), section("b")]);
        Ok(())
    }
    #[test]
    fn routine_ok_saves_do_not_wake_ui_while_error_and_recovery_do() {
        let wakes = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let wakes_bg = wakes.clone();
        let writer = Writer::start(
            Waker::new(move || {
                wakes_bg.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            }),
            move |p| {
                anyhow::ensure!(p.page != 3, "disk full");
                Ok(())
            },
        );
        // Two routine successful saves: no wakes, no queued results.
        writer.save(presented(1)).unwrap();
        writer.flush().unwrap();
        writer.save(presented(2)).unwrap();
        writer.flush().unwrap();
        assert_eq!(wakes.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert!(writer.drain().next().is_none());
        // Page 3 fails -> wakes once with Err.
        writer.save(presented(3)).unwrap();
        let mut drained = Vec::new();
        while drained.is_empty() {
            drained.extend(writer.drain());
            std::thread::yield_now();
        }
        assert_eq!(drained.len(), 1);
        assert!(drained[0].is_err());
        // The writer sends the result before it wakes, so wait for the wake.
        while wakes.load(std::sync::atomic::Ordering::SeqCst) == 0 {
            std::thread::yield_now();
        }
        assert_eq!(wakes.load(std::sync::atomic::Ordering::SeqCst), 1);
        // Page 4 recovers -> wakes once more with Ok(()).
        writer.save(presented(4)).unwrap();
        writer.flush().unwrap();
        let recovery: Vec<_> = writer.drain().collect();
        assert_eq!(recovery.len(), 1);
        assert!(recovery[0].is_ok());
        assert_eq!(wakes.load(std::sync::atomic::Ordering::SeqCst), 2);
        // Subsequent routine save after recovery -> no further wakeups.
        writer.save(presented(5)).unwrap();
        writer.flush().unwrap();
        assert_eq!(wakes.load(std::sync::atomic::Ordering::SeqCst), 2);
        assert!(writer.drain().next().is_none());
    }
    #[test]
    fn cached_state_preserves_language_and_reloads_on_external_save() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let store = Store::at(dir.path().to_path_buf());
        store.save_book("book", &BookState { dictionary_set: Some("english".into()), ..Default::default() })?;
        let writer = Writer::new(store.clone(), "book".into(), Waker::new(|| {}));
        writer.save(presented(1))?;
        writer.save_language(DetectedLanguage { code: "fr".into(), reliable: true, version: 1 });
        let seen = crate::koreader::Seen { modified: 7, position: Position("/k".into()) };
        writer.save_seen(seen.clone());
        let sync_seen =
            crate::sync::Seen { timestamp: 9, device_id: "PHONE".into(), position: None, ..Default::default() };
        writer.save_sync_seen(sync_seen.clone());
        let view = PdfView { view: crate::document::pdf::View::Columns, crop: false, ..PdfView::default() };
        writer.save_pdf_view(view.clone());
        writer.save(presented(2))?;
        writer.flush()?;
        let after_lang = store.book("book");
        assert_eq!(after_lang.page, 2);
        assert_eq!(after_lang.dictionary_set.as_deref(), Some("english"));
        assert_eq!(after_lang.language.as_ref().map(|l| l.code.as_str()), Some("fr"));
        assert_eq!(after_lang.koreader_seen, Some(seen.clone()), "kept by the position saved after it");
        assert_eq!(after_lang.sync_seen, Some(sync_seen.clone()), "the server's too");
        assert_eq!(after_lang.pdf, Some(view.clone()), "the PDF view too");
        // External dictionary_set save (via Store::save_book) invalidates cached BookState.
        let mut updated = after_lang;
        updated.dictionary_set = Some("french".into());
        store.save_book("book", &updated)?;
        writer.save(presented(3))?;
        writer.flush()?;
        let after_ext = store.book("book");
        assert_eq!(after_ext.page, 3);
        assert_eq!(after_ext.dictionary_set.as_deref(), Some("french"));
        assert_eq!(after_ext.language.as_ref().map(|l| l.code.as_str()), Some("fr"));
        assert_eq!(after_ext.koreader_seen, Some(seen));
        assert_eq!(after_ext.sync_seen, Some(sync_seen));
        assert_eq!(after_ext.pdf, Some(view));
        Ok(())
    }
    #[test]
    fn status_changes_keep_their_order_with_page_turn_saves() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let store = Store::at(dir.path().to_path_buf());
        let book = crate::library::selection_tests::book(5);
        store.select_home_book(&book);
        let writer = Writer::new(store.clone(), book.id.clone(), Waker::new(|| {}));
        // A turn onto the last page, the mark, and a save of the same page
        // queued right behind it: the later save keeps the mark.
        writer.save(presented(8))?;
        writer.save(presented(9))?;
        writer.status(Status::Finished(500));
        writer.save(presented(9))?;
        writer.flush()?;
        let state = store.book(&book.id);
        assert!(state.finished && !state.rereading && state.status_at == 500 && state.page == 9);
        let home = store.home_summary().unwrap();
        assert!(home.books.iter().any(|e| e.book.id == book.id && e.status.finished), "Home shows it");
        // Re-reading is only for a finished book, and doesn't move the date.
        writer.status(Status::Rereading);
        writer.save(presented(2))?;
        writer.flush()?;
        let state = store.book(&book.id);
        assert!(state.finished && state.rereading && state.status_at == 500 && state.page == 2);
        // Finishing again ends the re-read and moves the date; Undo clears it.
        writer.status(Status::Finished(600));
        writer.flush()?;
        let state = store.book(&book.id);
        assert!(state.finished && !state.rereading && state.status_at == 600);
        writer.status(Status::Unfinished(700));
        writer.status(Status::Rereading);
        writer.save(presented(9))?;
        writer.flush()?;
        let state = store.book(&book.id);
        assert!(!state.finished && !state.rereading && state.status_at == 700 && state.page == 9);
        Ok(())
    }
    #[test]
    fn statistics_ride_the_fifo_count_once_and_outlive_the_book() -> Result<()> {
        use crate::stats::{Dated, Day, Totals, store};
        let dir = tempfile::tempdir()?;
        let root = dir.path().to_path_buf();
        let book = crate::library::selection_tests::book(5);
        let s = Store::at(root.clone());
        s.select_home_book(&book);
        let writer = Writer::new(s.clone(), book.id.clone(), Waker::new(|| {}));
        writer.stats_title(Title { title: "Emma".into(), authors: "Jane Austen".into() });
        let day = Day::parse("2026-11-24").unwrap();
        let start = day.start(crate::clock::utc_offset(day.start(0)).unwrap_or(0)) + 3600;
        let sitting = |secs| Sitting {
            key: 0,
            dated: Some(Dated { day, start, end: start + secs, tz_offset_mins: 0 }),
            totals: Totals { secs, pages: secs / 60, chars: 0, timed_secs: 0 },
        };
        // A checkpoint, a page turn, the finished mark and the barrier's
        // snapshot of the same sitting.
        writer.stats(vec![sitting(600)]);
        writer.save(presented(9))?;
        writer.status(Status::Finished(start + 900));
        writer.stats(vec![sitting(900)]);
        writer.flush()?;
        let state = s.book(&book.id);
        let stats = state.stats.clone().unwrap();
        assert_eq!((state.page, state.finished), (9, true), "statistics keep the position and the mark");
        assert_eq!((stats.read_secs, stats.read_pages, stats.sessions, stats.days_read), (900, 15, 1, 1));
        assert_eq!(store::read_year(&root, 2026).sessions.iter().map(|s| s.secs).collect::<Vec<_>>(), [900]);
        drop(writer);
        // Deleting the book keeps its history, name and finished date.
        s.remove_book(&book.id)?;
        assert_eq!(store::read_year(&root, 2026).sessions.len(), 1);
        let record = &store::read_books(&root).books[&book.id];
        assert_eq!((record.title.as_str(), record.finished), ("Emma", true));
        assert_eq!(record.finished_dates, [Day::at(start + 900, crate::clock::utc_offset).unwrap().to_string()]);
        Ok(())
    }
    #[test]
    fn home_updates_on_first_save_and_flush_not_routine_turns() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let store = Store::at(dir.path().to_path_buf());
        let book = crate::library::selection_tests::book(5);
        store.select_home_book(&book);
        let writer = Writer::new(store.clone(), book.id.clone(), Waker::new(|| {}));
        let turn = |page, progress, at| Presented {
            reading_info: None,
            position: Position(format!("page-{page}")),
            page,
            progress,
            raw_progress: None,
            hidden_sections: None,
            speed: None,
            at,
        };
        // First presented save of the session updates home.json so the book becomes resume.
        writer.save(turn(1, 1000, 100))?;
        writer.flush()?;
        assert_eq!(store.home_summary().unwrap().resume().unwrap().status.progress, 1000);
        // Routine subsequent turn writes books/<id>.json without rewriting home.json.
        writer.save(turn(2, 2000, 101))?;
        // Wait until the worker has written page 2 to books/<id>.json without calling flush().
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while store.book(&book.id).page != 2 {
            assert!(std::time::Instant::now() < deadline, "timed out waiting for page 2 save");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(store.book(&book.id).progress, 2000);
        assert_eq!(
            store.home_summary().unwrap().resume().unwrap().status.progress,
            1000,
            "routine page turn must not rewrite home.json"
        );
        // Flush (close/sleep/exit) brings home.json up to date, even after
        // a write about another book that doesn't update Home (an import).
        store.save_books(&[("other".into(), BookState::default())], &mut |_, _| {});
        writer.flush()?;
        assert_eq!(store.home_summary().unwrap().resume().unwrap().status.progress, 2000);
        // A lookup card choice keeps the position.
        writer.save_choice(Choice::DictionarySet("french".into()))?;
        let saved = store.book(&book.id);
        assert_eq!((saved.dictionary_set.as_deref(), saved.progress), (Some("french"), 2000));
        // A delete (from the web app) under an open book isn't undone by its
        // later saves.
        store.remove_book(&book.id)?;
        writer.save(turn(3, 3000, 102))?;
        writer.save_language(DetectedLanguage { code: "fr".into(), reliable: true, version: 1 });
        writer.save_choice(Choice::WikipediaLanguage("fr".into()))?;
        writer.flush()?;
        assert!(!store.book_path(&book.id).exists());
        // Also when the delete comes before the session's first save.
        let writer = Writer::new(store.clone(), "other".into(), Waker::new(|| {}));
        store.remove_book("other")?;
        writer.save(turn(1, 1000, 103))?;
        writer.flush()?;
        assert!(!store.book_path("other").exists());
        Ok(())
    }
    #[test]
    fn the_guide_keeps_its_place_and_changes_nothing_else() -> Result<()> {
        use crate::stats::{Dated, Day, Totals};
        let dir = tempfile::tempdir()?;
        let root = dir.path().to_path_buf();
        let store = Store::at(root.clone());
        // A library book with Home, the opened order and statistics on disk.
        let book = crate::library::selection_tests::book(5);
        store.select_home_book(&book);
        let writer = Writer::new(store.clone(), book.id.clone(), Waker::new(|| {}));
        writer.save(presented(3))?;
        writer.flush()?;
        drop(writer);
        // Every file but the guide's own record.
        fn files(dir: &std::path::Path, out: &mut std::collections::BTreeMap<std::path::PathBuf, Vec<u8>>) {
            for entry in std::fs::read_dir(dir).unwrap().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    files(&path, out);
                } else {
                    out.insert(path.clone(), std::fs::read(&path).unwrap());
                }
            }
        }
        let others = || {
            let mut out = std::collections::BTreeMap::new();
            files(&root, &mut out);
            out.remove(&store.book_path(crate::guide::ID));
            out
        };
        let before = others();
        let writer = Writer::new(store.clone(), crate::guide::ID.into(), Waker::new(|| {}));
        writer.stats_title(Title { title: "Verso User Guide".into(), authors: String::new() });
        writer.seed(ReadingSpeed { chars_per_sec: 20.0, samples: 50 });
        let day = Day::parse("2026-11-24").unwrap();
        let sitting = Sitting {
            key: 0,
            dated: Some(Dated { day, start: day.start(0) + 3600, end: day.start(0) + 4200, tz_offset_mins: 0 }),
            totals: Totals { secs: 600, pages: 10, chars: 0, timed_secs: 0 },
        };
        writer.save(presented(8))?;
        writer.stats(vec![sitting]);
        writer.save(presented(9))?;
        writer.status(Status::Finished(500));
        writer.flush()?;
        drop(writer);
        assert_eq!(others(), before, "Home, the opened order, statistics and the reading speed are unchanged");
        let state = store.book(crate::guide::ID);
        assert_eq!((state.position.0.as_str(), state.finished, state.stats.is_none()), ("page-9", false, true));
        Ok(())
    }

    // ---- Model test over generated command traces (tear-pbt) ----
    //
    // A trace is a generated `Vec<Shape>` driven through the real `Writer`
    // against a fake `Backend` that fails attempt k (`fail_at[k]`). A pure
    // simulation of the writer loop (coalesce / pending / failed /
    // failed_status / write_stats / retry) predicts the backend event
    // sequence and every Flush/Choice acknowledgement (result and the
    // attempt count it was observed at). Determinism: a blocker Save is
    // submitted first and the driver waits until the worker is inside the
    // fake backend, queues the whole trace behind it, then releases gated
    // calls one at a time — so coalescing always sees the full queue.
    use crate::stats::{Dated, Day, Totals};
    use std::time::Duration;

    #[derive(Clone, Debug, PartialEq)]
    enum Shape {
        Blocker,
        Save { page: usize, sections: Option<Vec<HiddenSection>>, raw: Option<u32> },
        Status(Status),
        Language(DetectedLanguage),
        Seen(crate::koreader::Seen),
        SyncSeen(crate::sync::Seen),
        PdfView(PdfView),
        HideNotes(bool),
        HiddenSections(Vec<HiddenSection>),
        ReadingMark(Option<ReadingMark>),
        Seed(ReadingSpeed),
        Stats(Sitting),
        Title(Title),
        Choice(Choice),
        Flush,
        Stop,
    }

    fn blocker_presented() -> Presented {
        Presented {
            reading_info: None,
            position: Position("blocker".into()),
            page: usize::MAX,
            progress: 0,
            raw_progress: None,
            hidden_sections: None,
            speed: None,
            at: 0,
        }
    }
    fn to_presented(page: usize, sections: Option<Vec<HiddenSection>>, raw: Option<u32>) -> Presented {
        Presented {
            reading_info: None,
            position: Position(format!("page-{page}")),
            page,
            progress: 1000 + page as u32 * 10,
            raw_progress: raw,
            hidden_sections: sections,
            speed: None,
            at: 42,
        }
    }
    fn presented_of(shape: &Shape) -> Option<Presented> {
        match shape {
            Shape::Blocker => Some(blocker_presented()),
            Shape::Save { page, sections, raw } => Some(to_presented(*page, sections.clone(), *raw)),
            _ => None,
        }
    }

    fn fmt_sections(ss: &[HiddenSection]) -> String {
        ss.iter().map(|s| format!("{}:{}", s.position, s.level)).collect::<Vec<_>>().join(",")
    }
    fn fmt_save(p: &Presented) -> String {
        format!(
            "save:{}:hs={}",
            p.page,
            match &p.hidden_sections {
                None => "-".to_string(),
                Some(ss) => fmt_sections(ss),
            }
        )
    }
    fn fmt_status(s: Status) -> String {
        format!("status:{s:?}")
    }
    fn fmt_lang(d: &DetectedLanguage) -> String {
        format!("lang:{}:{}:{}", d.code, d.reliable, d.version)
    }
    fn fmt_seen(s: &crate::koreader::Seen) -> String {
        format!("seen:{}:{}", s.modified, s.position.0)
    }
    fn fmt_sync_seen(s: &crate::sync::Seen) -> String {
        format!("syncseen:{}:{}:{:?}", s.timestamp, s.device_id, s.position.as_ref().map(|p| p.0.clone()))
    }
    fn fmt_pdf(v: &PdfView) -> String {
        format!("pdf:{:?}:{}:{}", v.view, v.crop, v.contrast)
    }
    fn fmt_choice(c: &Choice) -> String {
        match c {
            Choice::DictionarySet(set) => format!("choice:dict:{set}"),
            Choice::WikipediaLanguage(code) => format!("choice:wiki:{code}"),
        }
    }
    fn fmt_hide(h: bool) -> String {
        format!("hide:{h}")
    }
    fn fmt_sections_cmd(ss: &[HiddenSection]) -> String {
        format!("sections:[{}]", fmt_sections(ss))
    }
    fn fmt_mark(m: Option<&ReadingMark>) -> String {
        match m {
            None => "mark:none".to_string(),
            Some(m) => format!("mark:{:?}:{}:{}", m.side, m.y_bp, m.page_position.0),
        }
    }
    fn fmt_seed(s: &ReadingSpeed) -> String {
        format!("seed:{}:{}", s.chars_per_sec.to_bits(), s.samples)
    }
    fn fmt_stats(ss: &[Sitting]) -> String {
        format!(
            "stats:[{}]",
            ss.iter().map(|s| format!("{}={}:{}", s.key, s.totals.secs, s.totals.pages)).collect::<Vec<_>>().join(",")
        )
    }
    fn fmt_title(t: &Title) -> String {
        format!("title:{}|{}", t.title, t.authors)
    }

    fn fail_at_get(fail_at: &[bool], attempt: &mut usize) -> bool {
        let f = fail_at.get(*attempt).copied().unwrap_or(false);
        *attempt += 1;
        f
    }

    /// Fake backend: logs every call, gates Result-returning calls on a
    /// channel (entered/release), fails attempt k when `fail_at[k]`.
    /// `choice` is ungated and always succeeds: the harness driver is the
    /// only sender, and gating it would deadlock against a synchronous
    /// `save_choice`; its failure forwarding is a one-liner in the worker.
    struct ModelFake {
        gate: Option<mpsc::Receiver<()>>,
        entered: Option<mpsc::Sender<usize>>,
        events: Arc<Mutex<Vec<String>>>,
        fail_at: Vec<bool>,
        attempt: usize,
        /// Set on panic/abort so a gated call never blocks the join in
        /// `Writer::drop` forever.
        abort: Arc<std::sync::atomic::AtomicBool>,
    }
    /// Sets `abort` when dropped (including during unwinding), so the fake
    /// backend's gate opens and the worker can drain and exit.
    struct AbortGuard(Arc<std::sync::atomic::AtomicBool>);
    impl Drop for AbortGuard {
        fn drop(&mut self) {
            self.0.store(true, std::sync::atomic::Ordering::SeqCst);
        }
    }
    impl ModelFake {
        fn gated(&mut self, ev: String) -> Result<()> {
            self.events.lock().unwrap().push(ev);
            let idx = self.attempt;
            self.attempt += 1;
            if self.gate.is_some() {
                if let Some(entered) = &self.entered {
                    let _ = entered.send(idx);
                }
                if let Some(gate) = &mut self.gate {
                    loop {
                        if self.abort.load(std::sync::atomic::Ordering::SeqCst) {
                            break;
                        }
                        match gate.recv_timeout(Duration::from_millis(10)) {
                            Ok(()) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
                            Err(mpsc::RecvTimeoutError::Timeout) => {}
                        }
                    }
                }
            }
            if self.fail_at.get(idx).copied().unwrap_or(false) {
                anyhow::bail!("injected backend failure");
            }
            Ok(())
        }
    }
    impl Backend for ModelFake {
        fn save(&mut self, p: &Presented) -> Result<()> {
            self.gated(fmt_save(p))
        }
        fn status(&mut self, s: Status) -> Result<()> {
            self.gated(fmt_status(s))
        }
        fn language(&mut self, d: &DetectedLanguage) -> Result<()> {
            self.gated(fmt_lang(d))
        }
        fn seen(&mut self, s: &crate::koreader::Seen) -> Result<()> {
            self.gated(fmt_seen(s))
        }
        fn sync_seen(&mut self, s: &crate::sync::Seen) -> Result<()> {
            self.gated(fmt_sync_seen(s))
        }
        fn pdf_view(&mut self, v: &PdfView) -> Result<()> {
            self.gated(fmt_pdf(v))
        }
        fn stats(&mut self, ss: &[Sitting]) -> Result<()> {
            self.gated(fmt_stats(ss))
        }
        fn seed(&mut self, s: &ReadingSpeed) -> Result<()> {
            self.gated(fmt_seed(s))
        }
        fn choice(&mut self, c: &Choice) -> Result<()> {
            self.events.lock().unwrap().push(fmt_choice(c));
            Ok(())
        }
        fn hide_notes(&mut self, h: bool) -> Result<()> {
            self.gated(fmt_hide(h))
        }
        fn hidden_sections(&mut self, ss: &[HiddenSection]) -> Result<()> {
            self.gated(fmt_sections_cmd(ss))
        }
        fn reading_mark(&mut self, m: Option<&ReadingMark>) -> Result<()> {
            self.gated(fmt_mark(m))
        }
        fn title(&mut self, t: Title) {
            self.events.lock().unwrap().push(fmt_title(&t));
        }
        fn flush_home(&mut self) {
            self.events.lock().unwrap().push("flush_home".into());
        }
    }

    /// The writer loop, simulated. `stream[0]` is the blocker save, which
    /// the harness guarantees is never coalesced (the trace is submitted
    /// only after the worker is inside the blocker's backend call), so it
    /// is dispatched without coalescing.
    fn simulate(stream: &[Shape], fail_at: &[bool]) -> (Vec<String>, Vec<(usize, bool, usize)>) {
        fn m_write_stats(
            events: &mut Vec<String>,
            failed: &mut Vec<Sitting>,
            sittings: Vec<Sitting>,
            attempt: &mut usize,
            fail_at: &[bool],
        ) {
            failed.retain(|f| !sittings.iter().any(|s| s.key == f.key));
            failed.extend(sittings);
            if failed.is_empty() {
                return;
            }
            events.push(fmt_stats(failed));
            if !fail_at_get(fail_at, attempt) {
                failed.clear();
            }
        }
        fn m_retry(
            events: &mut Vec<String>,
            failed: &mut Option<Presented>,
            failed_status: &mut Option<Status>,
            attempt: &mut usize,
            fail_at: &[bool],
        ) -> bool {
            let mut ok = true;
            if let Some(p) = failed.clone() {
                events.push(fmt_save(&p));
                if fail_at_get(fail_at, attempt) {
                    ok = false;
                } else {
                    *failed = None;
                }
            }
            if let Some(s) = *failed_status {
                events.push(fmt_status(s));
                if fail_at_get(fail_at, attempt) {
                    ok = false;
                } else {
                    *failed_status = None;
                }
            }
            ok
        }
        enum MCmd {
            Save(Presented),
            Other(usize, Shape),
        }
        let mut events: Vec<String> = Vec::new();
        let mut acks: Vec<(usize, bool, usize)> = Vec::new();
        let mut attempt = 0usize;
        let mut failed: Option<Presented> = None;
        let mut failed_status: Option<Status> = None;
        let mut failed_stats: Vec<Sitting> = Vec::new();
        let mut pending: Option<(usize, Shape)> = None;
        let mut stopped = false;
        // The blocker: attempt 0, never coalesced into the trace.
        if let Some(p) = presented_of(&stream[0]) {
            events.push(fmt_save(&p));
            let f = fail_at_get(fail_at, &mut attempt);
            failed = f.then_some(p);
        }
        let mut cursor = 1usize;
        while !stopped {
            let (idx, shape) = match pending.take() {
                Some(p) => p,
                None => {
                    if cursor >= stream.len() {
                        break;
                    }
                    let it = (cursor, stream[cursor].clone());
                    cursor += 1;
                    it
                }
            };
            // Coalesce consecutive saves, inheriting a dropped save's
            // hidden_sections when the kept one has none.
            let cmd = match presented_of(&shape) {
                Some(first) => {
                    let mut cur = MCmd::Save(first);
                    loop {
                        if cursor >= stream.len() {
                            break;
                        }
                        let nxt = stream[cursor].clone();
                        let nidx = cursor;
                        cursor += 1;
                        match presented_of(&nxt) {
                            Some(mut np) => {
                                if np.hidden_sections.is_none()
                                    && let MCmd::Save(cp) = &mut cur
                                {
                                    np.hidden_sections = cp.hidden_sections.take();
                                }
                                cur = MCmd::Save(np);
                            }
                            None => {
                                pending = Some((nidx, nxt));
                                break;
                            }
                        }
                    }
                    cur
                }
                None => MCmd::Other(idx, shape),
            };
            match cmd {
                MCmd::Save(p) => {
                    events.push(fmt_save(&p));
                    let f = fail_at_get(fail_at, &mut attempt);
                    failed = f.then_some(p);
                }
                MCmd::Other(idx, shape) => match shape {
                    Shape::Status(s) => {
                        events.push(fmt_status(s));
                        let f = fail_at_get(fail_at, &mut attempt);
                        failed_status = f.then_some(s);
                    }
                    Shape::Flush => {
                        m_write_stats(&mut events, &mut failed_stats, Vec::new(), &mut attempt, fail_at);
                        let ok = m_retry(&mut events, &mut failed, &mut failed_status, &mut attempt, fail_at);
                        acks.push((idx, ok, attempt));
                        if ok {
                            events.push("flush_home".into());
                        }
                    }
                    Shape::Choice(c) => {
                        events.push(fmt_choice(&c));
                        acks.push((idx, true, attempt));
                    }
                    Shape::Stats(s) => m_write_stats(&mut events, &mut failed_stats, vec![s], &mut attempt, fail_at),
                    Shape::Title(t) => events.push(fmt_title(&t)),
                    Shape::HiddenSections(ss) => {
                        if let Some(p) = &mut failed {
                            p.hidden_sections = None;
                        }
                        events.push(fmt_sections_cmd(&ss));
                        let _ = fail_at_get(fail_at, &mut attempt);
                    }
                    Shape::Stop => {
                        m_write_stats(&mut events, &mut failed_stats, Vec::new(), &mut attempt, fail_at);
                        let _ = m_retry(&mut events, &mut failed, &mut failed_status, &mut attempt, fail_at);
                        if failed.is_none() {
                            events.push("flush_home".into());
                        }
                        stopped = true;
                    }
                    other => {
                        let ev = match &other {
                            Shape::Language(d) => fmt_lang(d),
                            Shape::Seen(s) => fmt_seen(s),
                            Shape::SyncSeen(s) => fmt_sync_seen(s),
                            Shape::PdfView(v) => fmt_pdf(v),
                            Shape::HideNotes(h) => fmt_hide(*h),
                            Shape::ReadingMark(m) => fmt_mark(m.as_ref()),
                            Shape::Seed(s) => fmt_seed(s),
                            _ => unreachable!("non-save non-special shape {other:?}"),
                        };
                        events.push(ev);
                        let _ = fail_at_get(fail_at, &mut attempt);
                    }
                },
            }
        }
        if !stopped {
            // The harness drops the Writer: its Stop runs the same arm.
            m_write_stats(&mut events, &mut failed_stats, Vec::new(), &mut attempt, fail_at);
            let _ = m_retry(&mut events, &mut failed, &mut failed_status, &mut attempt, fail_at);
            if failed.is_none() {
                events.push("flush_home".into());
            }
        }
        (events, acks)
    }

    fn collect_acks(
        pending: &mut Vec<(usize, mpsc::Receiver<Result<()>>)>,
        observed: &mut Vec<(usize, bool, usize)>,
        released: usize,
    ) {
        let mut i = 0;
        while i < pending.len() {
            match pending[i].1.try_recv() {
                Ok(res) => {
                    let (idx, _) = pending.remove(i);
                    observed.push((idx, res.is_ok(), released));
                }
                Err(mpsc::TryRecvError::Empty) => i += 1,
                Err(mpsc::TryRecvError::Disconnected) => {
                    panic!("ack channel for command {} disconnected (worker died?)", pending[i].0)
                }
            }
        }
    }

    fn submit_shape(writer: &Writer, idx: usize, shape: &Shape, ack_rx: &mut Vec<(usize, mpsc::Receiver<Result<()>>)>) {
        match shape {
            Shape::Save { page, sections, raw } => {
                writer.save(to_presented(*page, sections.clone(), *raw)).unwrap();
            }
            Shape::Blocker => unreachable!("blocker is submitted separately"),
            Shape::Status(s) => writer.status(*s),
            Shape::Language(d) => writer.save_language(d.clone()),
            Shape::Seen(s) => writer.save_seen(s.clone()),
            Shape::SyncSeen(s) => writer.save_sync_seen(s.clone()),
            Shape::PdfView(v) => writer.save_pdf_view(v.clone()),
            Shape::HideNotes(h) => writer.save_hide_notes(*h),
            Shape::HiddenSections(ss) => writer.save_hidden_sections(ss.clone()),
            Shape::ReadingMark(m) => writer.save_reading_mark(m.clone()),
            Shape::Seed(s) => writer.seed(*s),
            Shape::Stats(s) => writer.stats(vec![s.clone()]),
            Shape::Title(t) => writer.stats_title(t.clone()),
            Shape::Choice(c) => {
                let (done, rx) = mpsc::channel();
                writer.tx.send(Command::Choice(c.clone(), done)).unwrap();
                ack_rx.push((idx, rx));
            }
            Shape::Flush => {
                let (done, rx) = mpsc::channel();
                writer.tx.send(Command::Flush(done)).unwrap();
                ack_rx.push((idx, rx));
            }
            Shape::Stop => {
                writer.tx.send(Command::Stop).unwrap();
            }
        }
    }

    /// Drives `stream` (blocker first) through the real Writer and returns
    /// (backend events, acks as (stream index, ok, releases at ack)).
    fn run_fifo(
        stream: &[Shape],
        fail_at: &[bool],
        expected_acks: usize,
        has_stop: bool,
    ) -> (Vec<String>, Vec<(usize, bool, usize)>) {
        let events = Arc::new(Mutex::new(Vec::new()));
        let (entered_tx, entered_rx) = mpsc::channel::<usize>();
        let (release_tx, release_rx) = mpsc::channel::<()>();
        let abort = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let backend = ModelFake {
            gate: Some(release_rx),
            entered: Some(entered_tx),
            events: events.clone(),
            fail_at: fail_at.to_vec(),
            attempt: 0,
            abort: abort.clone(),
        };
        let writer = Writer::start_backend(Waker::new(|| {}), backend);
        // On any early exit (panic included) the gate opens so dropping
        // the Writer can drain and join instead of deadlocking.
        let _abort_guard = AbortGuard(abort);
        writer.save(presented_of(&stream[0]).unwrap()).unwrap();
        entered_rx.recv_timeout(Duration::from_secs(5)).expect("worker never entered the blocker save");
        let mut ack_rx: Vec<(usize, mpsc::Receiver<Result<()>>)> = Vec::new();
        for (idx, shape) in stream.iter().enumerate().skip(1) {
            submit_shape(&writer, idx, shape, &mut ack_rx);
        }
        // The blocker entered above; release it now that the whole trace
        // is queued behind it.
        release_tx.send(()).unwrap();
        let mut observed: Vec<(usize, bool, usize)> = Vec::new();
        let mut released = 1usize;
        let mut spins = 0usize;
        let mut disconnected = false;
        loop {
            collect_acks(&mut ack_rx, &mut observed, released);
            if !has_stop && observed.len() >= expected_acks {
                break;
            }
            match entered_rx.recv_timeout(Duration::from_millis(50)) {
                Ok(n) => {
                    // A Choice/Flush ack precedes the next entered call
                    // causally; drain it before releasing so `after`
                    // counts are deterministic.
                    collect_acks(&mut ack_rx, &mut observed, released);
                    assert_eq!(n, released, "entered attempt out of sequence: stream={stream:?} fail_at={fail_at:?}");
                    released += 1;
                    release_tx.send(()).unwrap();
                    spins = 0;
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    spins += 1;
                    assert!(
                        spins < 200,
                        "worker stalled: stream={stream:?} fail_at={fail_at:?} observed={observed:?} events={:?}",
                        events.lock().unwrap()
                    );
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    disconnected = true;
                    break;
                }
            }
        }
        // Acks sent just before the worker exited (Choice/Flush ahead of
        // Stop) may not have been drained yet; drain with the release
        // count the worker had reached when it sent them.
        collect_acks(&mut ack_rx, &mut observed, released);
        let _ = disconnected;
        // Dropping sends Stop, whose retries are gated calls: release
        // from this thread while the dropper joins. The abort flag (set
        // by the guard on any other exit path) also unblocks the gate,
        // so this loop always terminates.
        let dropper = std::thread::spawn(move || drop(writer));
        let mut spins = 0usize;
        loop {
            if dropper.is_finished() {
                break;
            }
            match entered_rx.recv_timeout(Duration::from_millis(20)) {
                Ok(_) => {
                    let _ = release_tx.send(());
                    spins = 0;
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    spins += 1;
                    // Nudge the gate in case the worker is waiting and
                    // its `entered` is already consumed or not needed.
                    let _ = release_tx.send(());
                    assert!(
                        spins < 500 || dropper.is_finished(),
                        "worker stalled at Stop: stream={stream:?} fail_at={fail_at:?}"
                    );
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    // The worker exited (entered senders gone). It may
                    // need no further releases; wait for the dropper.
                    if dropper.is_finished() {
                        break;
                    }
                    spins += 1;
                    assert!(
                        spins < 500,
                        "worker stalled at Stop (disconnected): stream={stream:?} fail_at={fail_at:?}"
                    );
                    std::thread::sleep(Duration::from_millis(5));
                }
            }
        }
        dropper.join().unwrap();
        let ev = events.lock().unwrap().clone();
        observed.sort_by_key(|a| a.0);
        (ev, observed)
    }

    fn shape_gen() -> tear_pbt::prelude::Gen<Shape> {
        use tear_pbt::prelude::*;
        let sec = |position: &str, level: usize| HiddenSection { position: position.into(), level };
        let (a, b, c) = (sec("a", 1), sec("b", 2), sec("c", 1));
        let hs_opt = r#gen::frequency([
            (3, r#gen::constant(None)),
            (2, r#gen::constant(Some(vec![a.clone()]))),
            (1, r#gen::constant(Some(vec![a.clone(), b.clone()]))),
        ]);
        let save = r#gen::tuple((
            r#gen::usize_range(0..=7usize),
            hs_opt,
            r#gen::constant_from([None, Some(0u32), Some(500), Some(1234)]),
        ))
        .map(|(page, sections, raw)| Shape::Save { page, sections, raw });
        let status = r#gen::constant_from([
            Status::Finished(500),
            Status::Finished(600),
            Status::Unfinished(500),
            Status::Rereading,
            Status::Resumed(500),
        ])
        .map(Shape::Status);
        let language = r#gen::constant_from([
            DetectedLanguage { code: "de".into(), reliable: true, version: 1 },
            DetectedLanguage { code: "fr".into(), reliable: false, version: 1 },
            DetectedLanguage { code: String::new(), reliable: false, version: 2 },
        ])
        .map(Shape::Language);
        let seen = r#gen::constant_from([
            crate::koreader::Seen { modified: 1, position: Position("k1".into()) },
            crate::koreader::Seen { modified: 2, position: Position("k2".into()) },
        ])
        .map(Shape::Seen);
        let sync_seen = r#gen::constant_from([
            crate::sync::Seen {
                timestamp: 1,
                device_id: "PHONE".into(),
                position: Some(Position("s1".into())),
                ..Default::default()
            },
            crate::sync::Seen { timestamp: 2, device_id: "TAB".into(), position: None, ..Default::default() },
        ])
        .map(Shape::SyncSeen);
        let pdf = r#gen::tuple((
            r#gen::constant_from([
                crate::document::pdf::View::Page,
                crate::document::pdf::View::Width,
                crate::document::pdf::View::Columns,
            ]),
            r#gen::constant_from([true, false]),
            r#gen::i32_range(-2..=2),
        ))
        .map(|(view, crop, contrast)| {
            Shape::PdfView(PdfView { view, panels: false, crop, direction: None, contrast, boxes: None })
        });
        let hide = r#gen::constant_from([true, false]).map(Shape::HideNotes);
        let sections_cmd =
            r#gen::constant_from([vec![], vec![a.clone()], vec![a, b], vec![c]]).map(Shape::HiddenSections);
        let mark = r#gen::constant_from([
            None,
            Some(ReadingMark {
                side: super::super::MarginSide::Left,
                y_bp: 5000,
                page_position: Position("page-1".into()),
            }),
            Some(ReadingMark {
                side: super::super::MarginSide::Right,
                y_bp: 2500,
                page_position: Position("page-2".into()),
            }),
        ])
        .map(Shape::ReadingMark);
        let seed = r#gen::constant_from([
            ReadingSpeed { chars_per_sec: 12.5, samples: 3 },
            ReadingSpeed { chars_per_sec: 20.0, samples: 50 },
            ReadingSpeed { chars_per_sec: 0.0, samples: 0 },
        ])
        .map(Shape::Seed);
        let day = Day::parse("2026-11-24").unwrap();
        let day_start = day.start(0) + 3600;
        let stats = r#gen::tuple((r#gen::constant_from([0u64, 1]), r#gen::usize_range(0..=12usize), r#gen::bool()))
            .map(move |(key, secs, dated)| {
                let secs = secs as u64 * 60;
                Shape::Stats(Sitting {
                    key,
                    dated: dated.then_some(Dated { day, start: day_start, end: day_start + secs, tz_offset_mins: 0 }),
                    totals: Totals { secs, pages: secs / 60, chars: 0, timed_secs: 0 },
                })
            });
        let title = r#gen::constant_from([
            Title { title: "Emma".into(), authors: "Jane Austen".into() },
            Title { title: String::new(), authors: String::new() },
        ])
        .map(Shape::Title);
        let choice = r#gen::constant_from([
            Choice::DictionarySet("english".into()),
            Choice::DictionarySet("french".into()),
            Choice::WikipediaLanguage("de".into()),
        ])
        .map(Shape::Choice);
        r#gen::frequency([
            (3, save),
            (1, status),
            (1, language),
            (1, seen),
            (1, sync_seen),
            (1, pdf),
            (1, hide),
            (1, sections_cmd),
            (1, mark),
            (1, seed),
            (2, stats),
            (1, title),
            (1, choice),
            (2, r#gen::constant(Shape::Flush)),
        ])
    }

    fn trace_gen(allow_stop: bool) -> tear_pbt::prelude::Gen<Vec<Shape>> {
        use tear_pbt::prelude::*;
        if allow_stop {
            r#gen::tuple((r#gen::vec(shape_gen(), 0..=11usize), r#gen::bool())).map(|(mut v, stop)| {
                if stop {
                    v.push(Shape::Stop);
                }
                v
            })
        } else {
            r#gen::vec(shape_gen(), 0..=12usize)
        }
    }

    /// Generated command traces through the real Writer against a fake
    /// backend failing attempt k: backend events and Flush/Choice acks
    /// must match the simulated FIFO exactly (coalescing keeps only the
    /// newest save of a run and inherits its hidden_sections iff its own
    /// is None; non-save commands run exactly once in submission order;
    /// Flush acks only after pre-barrier retries and errs iff the latest
    /// failed save/status still fails; stats never fail a Flush).
    #[tear_pbt::test]
    fn position_writer_matches_fifo_model() {
        use tear_pbt::prelude::*;
        let sec = |position: &str, level: usize| HiddenSection { position: position.into(), level };
        let inputs = r#gen::tuple((trace_gen(true), r#gen::vec(r#gen::bool_with_prob(0.35), 0..=40usize)));
        let save =
            |page: usize, sections: Option<Vec<HiddenSection>>, raw: Option<u32>| Shape::Save { page, sections, raw };
        tear_pbt::property(inputs, |cx, (trace, fail_at)| {
            let _ = cx;
            let has_stop = matches!(trace.last(), Some(Shape::Stop));
            let mut stream: Vec<Shape> = vec![Shape::Blocker];
            stream.extend(trace.iter().cloned());
            if !has_stop {
                stream.push(Shape::Flush);
            }
            let (exp_events, exp_acks) = simulate(&stream, &fail_at);
            let (obs_events, obs_acks) = run_fifo(&stream, &fail_at, exp_acks.len(), has_stop);
            prop_assert_eq!(obs_events, exp_events, "backend events differ\n stream={stream:?}\n fail_at={fail_at:?}");
            prop_assert_eq!(
                obs_acks,
                exp_acks,
                "acks differ (idx, ok, attempts-at-ack)\n stream={stream:?}\n fail_at={fail_at:?}"
            );
        })
        // Pinned regressions: coalescing inheritance, and a failed save
        // superseded before Flush (no replay).
        .example((
            vec![
                save(1, Some(vec![sec("a", 1)]), None),
                save(2, None, Some(500)),
                Shape::Status(Status::Finished(500)),
                Shape::Flush,
            ],
            vec![],
        ))
        .example((
            vec![
                save(1, None, None),
                Shape::Language(DetectedLanguage { code: "de".into(), reliable: true, version: 1 }),
                save(2, None, None),
                Shape::Flush,
            ],
            vec![false, true, true, false],
        ))
        .check();
    }

    /// Guide-book isolation: arbitrary command sequences for
    /// `crate::guide::ID` through the real StoreBackend change nothing on
    /// disk except the guide's own record.
    #[tear_pbt::test(runs = 50)]
    fn guide_commands_change_nothing_but_the_guide_record() {
        use std::collections::BTreeMap;
        use tear_pbt::prelude::*;
        tear_pbt::property(trace_gen(false), |cx, trace| {
            let _ = cx;
            fn snapshot(root: &std::path::Path, guide_path: &std::path::Path) -> BTreeMap<std::path::PathBuf, Vec<u8>> {
                fn walk(dir: &std::path::Path, out: &mut BTreeMap<std::path::PathBuf, Vec<u8>>) {
                    for entry in std::fs::read_dir(dir).unwrap().flatten() {
                        let path = entry.path();
                        if path.is_dir() {
                            walk(&path, out);
                        } else {
                            out.insert(path.clone(), std::fs::read(&path).unwrap());
                        }
                    }
                }
                let mut out = BTreeMap::new();
                if root.exists() {
                    walk(root, &mut out);
                }
                out.remove(guide_path);
                out
            }
            let dir = tempfile::tempdir().unwrap();
            let root = dir.path().to_path_buf();
            let store = Store::at(root.clone());
            store
                .save_book(
                    "other-book",
                    &BookState { position: Position("other".into()), page: 3, progress: 300, ..Default::default() },
                )
                .unwrap();
            store.save_reading_speed(&ReadingSpeed { chars_per_sec: 9.0, samples: 7 }).unwrap();
            std::fs::create_dir_all(root.join("stats")).unwrap();
            for name in ["2026.json", "books.json", "summary.json"] {
                std::fs::write(root.join("stats").join(name), b"sentinel").unwrap();
            }
            let guide_path = store.book_path(crate::guide::ID);
            let before = snapshot(&root, &guide_path);
            let writer = Writer::new(store.clone(), crate::guide::ID.into(), Waker::new(|| {}));
            for shape in &trace {
                match shape {
                    Shape::Save { page, sections, raw } => {
                        writer.save(to_presented(*page, sections.clone(), *raw)).unwrap();
                    }
                    Shape::Status(s) => writer.status(*s),
                    Shape::Language(d) => writer.save_language(d.clone()),
                    Shape::Seen(s) => writer.save_seen(s.clone()),
                    Shape::SyncSeen(s) => writer.save_sync_seen(s.clone()),
                    Shape::PdfView(v) => writer.save_pdf_view(v.clone()),
                    Shape::HideNotes(h) => writer.save_hide_notes(*h),
                    Shape::HiddenSections(ss) => writer.save_hidden_sections(ss.clone()),
                    Shape::ReadingMark(m) => writer.save_reading_mark(m.clone()),
                    Shape::Seed(s) => writer.seed(*s),
                    Shape::Stats(s) => writer.stats(vec![s.clone()]),
                    Shape::Title(t) => writer.stats_title(t.clone()),
                    Shape::Choice(c) => {
                        writer.save_choice(c.clone()).unwrap();
                    }
                    Shape::Flush => writer.flush().unwrap(),
                    Shape::Blocker | Shape::Stop => unreachable!("not generated here"),
                }
            }
            writer.flush().unwrap();
            drop(writer);
            let after = snapshot(&root, &guide_path);
            prop_assert_eq!(before, after, "guide trace touched other files\n trace={trace:?}");
            let g = store.book(crate::guide::ID);
            prop_assert!(!g.finished, "guide finished by a status command\n trace={trace:?}");
            prop_assert!(g.stats.is_none(), "guide gained statistics\n trace={trace:?}");
        })
        .check();
    }
}
