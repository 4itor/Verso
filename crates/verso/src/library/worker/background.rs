//! The worker thread's loop: `Background::run` waits for requests and runs
//! `pass` (scan, covers, identities), finished-state batches, recursive counts
//! and deletes, sleep pictures and one-shot sleep covers, queued `change_paths`, and publishing
//! (`changed`, `publish`, `save`, `set_status`) and Home (`rebuild_home`, `add_to_home`, `refresh_home_metadata`).
//! Identity work an interrupted `pass` left is finished by the idle cover
//! branches, which end like `pass` does (`finish_identities`).
//! `hierarchy` and `groups` build the cached Collections hierarchy and groups
//! each publication ships.
use super::cover_work::{cover_key, stale_cover_keys};
use super::scan::{self, scan_roots};
use super::types::{push_error, working_time};
use super::*;
use crate::library::files;
use crate::library::home::LibraryScope;

/// Changed books between index checkpoints, so an interrupted pass keeps progress.
pub(super) const SAVE_EVERY: usize = 64;

impl Background {
    pub(super) fn run(mut self) {
        {
            let mut state = self.channel.lock();
            state.current = Some(Arc::new(self.index.clone()));
            state.hidden_store_books = scan::hidden_store_books(&self.index, self.store_scan());
            drop(state);
            self.channel.notify_applied();
        }
        // First: a book opened early pauses the passes that prepare pictures,
        // and sleeping in it should still show the cached ones.
        self.sleep_pictures(false);
        // Before the Home rebuild: Home already loads thumbnails from their
        // shards, so legacy flat ones should move there as soon as possible.
        self.startup_listing = Some(covers::sweep(&self.store));
        // A complete summary without a Library scope (saved by an earlier
        // version) has counts Home can't trust; rebuilding saves the scope.
        if self.store.home_summary().is_none_or(|summary| !summary.complete || summary.library_scope.is_none())
            || self.store.opened().is_none_or(|opened| !opened.complete)
        {
            self.rebuild_home();
        }
        self.tile_sizes = covers::tile_sizes(&self.store);
        loop {
            // State writes are useful even while scanning is paused behind an
            // open book, and must not wait behind an idle worker.
            if let Some(request) = self.channel.take_mark_finished_request() {
                self.mark_finished(request);
                continue;
            }
            if let Some(request) = self.channel.take_delete_request() {
                if matches!(&request.operation, DeleteOperation::Folder(_) | DeleteOperation::Selection(_)) {
                    // Deletes use the index to find reading states. Apply edits
                    // queued by renames, moves and earlier deletes before it.
                    let changes = {
                        let mut state = self.channel.lock();
                        if state.changes.iter().any(|(_, _, rescan)| *rescan) {
                            state.requested = true;
                        }
                        std::mem::take(&mut state.changes)
                    };
                    self.change_paths(&changes);
                }
                self.delete_files(request);
                continue;
            }
            if let Some(request) = self.channel.take_sleep_cover_request() {
                self.sleep_cover(request);
                continue;
            }
            let (retry, rescans, scan, home, hero, run_covers, run_pending_covers, repairs, run_sleep) = {
                let mut state = self.channel.lock();
                while !state.stop
                    && state.mark_finished_requests.is_empty()
                    && state.delete_requests.is_empty()
                    && state.sleep_cover_request.is_none()
                    && !state.requested
                    && !state.home_requested
                    && state.changes.is_empty()
                    && state.drawn_sizes.is_empty()
                    && state.stretch_covers.is_none()
                    && ((state.paused || state.covers_paused > 0)
                        || (!self.covers_needed
                            && self.pending_covers.is_empty()
                            && !self.sleep_needed
                            && !state.sleep_requested
                            && state.hero_request.is_none()
                            && state.repairs.is_empty()))
                    && (state.paused || state.warm_request.is_none())
                {
                    state = self.channel.wait(state);
                }
                if state.stop {
                    break;
                }
                let changes = std::mem::take(&mut state.changes);
                // With the folders: a request made once the lock is released
                // belongs to the next pass, which takes its folders too.
                let requested = std::mem::take(&mut state.requested);
                let rescans = state.rescans;
                let retry = std::mem::take(&mut state.retry);
                if let Some(roots) = state.roots.take()
                    && roots != self.roots
                {
                    self.roots = roots;
                    self.roots_changed = true;
                    // Folders no longer chosen aren't missing; the pass
                    // checks the rest, and its status must not name old ones.
                    let roots = &self.roots;
                    self.missing.retain(|path| roots.contains(path));
                }
                if let Some(text_files) = state.text_files.take()
                    && text_files != self.text_files
                {
                    self.text_files = text_files;
                    self.roots_changed = true;
                }
                if let Some(show) = state.show_store_books.take()
                    && show != self.show_store_books
                {
                    self.show_store_books = show;
                    self.roots_changed = true;
                }
                if let Some(stretch) = state.stretch_covers.take()
                    && stretch != self.stretch_covers
                {
                    self.stretch_covers = stretch;
                    self.covers_needed = true;
                }
                let drawn = std::mem::take(&mut state.drawn_sizes);
                self.sleep_needed |= std::mem::take(&mut state.sleep_requested);
                drop(state);
                if self.use_tile_sizes(&drawn) {
                    self.covers_needed = true;
                }
                let needs_scan = changes.iter().any(|(_, _, rescan)| *rescan);
                self.change_paths(&changes);
                let mut state = self.channel.lock();
                let covers_ok = !state.paused && state.covers_paused == 0;
                let hero = if covers_ok { state.hero_request.take() } else { None };
                let scan = requested || needs_scan;
                let run_covers = !scan && covers_ok && std::mem::take(&mut self.covers_needed);
                let run_pending_covers = !scan && !run_covers && covers_ok && !self.pending_covers.is_empty();
                let repairs = !scan && !run_covers && !run_pending_covers && covers_ok && !state.repairs.is_empty();
                let run_sleep = !scan
                    && !run_covers
                    && !run_pending_covers
                    && !repairs
                    && covers_ok
                    && std::mem::take(&mut self.sleep_needed);
                (
                    retry,
                    rescans,
                    scan,
                    std::mem::take(&mut state.home_requested),
                    hero,
                    run_covers,
                    run_pending_covers,
                    repairs,
                    run_sleep,
                )
            };
            if home {
                self.rebuild_home();
            }
            if let Some((id, w, h)) = hero {
                self.render_hero(&id, w, h);
            }
            if scan {
                self.status.rescan = rescans;
                if !self.pass(retry) {
                    break;
                }
            } else if run_covers {
                // Missing covers (from a new tile size, stretch change, or an interrupted pass), without a scan.
                let mut errors = self.last_errors.clone();
                self.set_status(false, true, &errors);
                let mut interrupted = self.covers(&mut errors);
                let mut identities = None;
                if !interrupted {
                    self.pending_covers.clear();
                    // Identity work a scan-free edit interrupted resumes here.
                    let identity_started = (Instant::now(), self.channel.waited.get());
                    let (stopped, fingerprinted) = self.fingerprint_books(&mut errors);
                    interrupted = stopped;
                    if !stopped && !self.channel.stopped() && std::mem::take(&mut self.identities_owed) {
                        identities = Some((identity_started, fingerprinted));
                    }
                }
                if interrupted && !self.channel.stopped() {
                    self.covers_needed = true;
                }
                if let Some((started, fingerprinted)) = identities {
                    self.finish_identities(errors, started, fingerprinted);
                    continue;
                }
                self.save(&mut errors, "covers");
                if std::mem::take(&mut self.home_stale) {
                    self.refresh_home_metadata();
                }
                self.publish();
                self.set_status(false, interrupted && !self.channel.stopped(), &errors);
                self.last_errors = errors;
            } else if run_pending_covers {
                // Newly added books' covers only, without walking every shard or sweeping orphans.
                let mut errors = self.last_errors.clone();
                self.set_status(false, true, &errors);
                let mut interrupted = self.covers_for_pending(&mut errors);
                if !interrupted {
                    let identity_started = (Instant::now(), self.channel.waited.get());
                    let (stopped, fingerprinted) = self.fingerprint_books(&mut errors);
                    interrupted = stopped;
                    if interrupted && !self.channel.stopped() {
                        self.covers_needed = true;
                    }
                    if !interrupted && !self.channel.stopped() && std::mem::take(&mut self.identities_owed) {
                        self.finish_identities(errors, identity_started, fingerprinted);
                        continue;
                    }
                }
                self.save(&mut errors, "covers");
                if std::mem::take(&mut self.home_stale) {
                    self.refresh_home_metadata();
                }
                self.publish();
                self.set_status(false, interrupted && !self.channel.stopped(), &errors);
                self.last_errors = errors;
            } else if repairs {
                // Outside a pass, only an actual cover change is saved and published.
                let mut errors = self.last_errors.clone();
                if self.repair_requested(&mut errors).1 {
                    self.save(&mut errors, "covers");
                    self.refresh_home_metadata();
                    self.publish();
                }
                self.set_status(false, false, &errors);
                self.last_errors = errors;
            } else if run_sleep {
                self.sleep_pictures(true);
            } else if let Some(request) = self.channel.take_warm_request() {
                self.warm(request);
            }
        }
        // Finished-state batches are the user's own taps: one queued as a quit
        // ended the idle wait is still written. Deletes can be slow and are dropped.
        while let Some(request) = self.channel.take_mark_finished_request() {
            self.mark_finished(request);
        }
        // Persist queued index edits even when shutdown interrupted the current pass.
        let changes = std::mem::take(&mut self.channel.lock().changes);
        self.change_paths(&changes);
        // Covers and fingerprints since the last checkpoint are done: keep them
        // rather than redo up to `SAVE_EVERY` of them next launch.
        let mut errors = Vec::new();
        self.save(&mut errors, "library");
        errors.iter().for_each(|e| log::warn!("{e}"));
        self.channel.notify_applied();
    }

    /// Reads and writes the whole batch here; the UI only absorbs its reply.
    fn mark_finished(&self, request: MarkFinishedRequest) {
        let MarkFinishedRequest { seq, name, ids, finished, titles } = request;
        let (changed, error) = self.store.set_finished(&ids, finished, &|id| titles.get(id).cloned());
        self.channel.mark_finished(MarkFinishedResult { seq, name, finished, changed, error });
    }

    /// Walks and removes folder trees here; the UI only builds sheets and
    /// applies the returned index changes.
    fn delete_files(&self, request: DeleteRequest) {
        let seq = request.seq;
        let result = match request.operation {
            DeleteOperation::CountFolder { path, text_files } => {
                DeleteResult::Contents { seq, result: files::count_contents(&path, &text_files) }
            }
            DeleteOperation::CountSelection { items, text_files } => {
                DeleteResult::Contents { seq, result: files::selection_contents(&items, &text_files) }
            }
            DeleteOperation::Folder(path) => {
                let deletion = files::delete_folder(&path, &self.index, &self.store);
                let parent_empty = deletion.error.is_none() && path.parent().is_some_and(files::is_empty);
                DeleteResult::Folder { seq, path, parent_empty, deletion }
            }
            DeleteOperation::Selection(items) => {
                let started = Instant::now();
                let count = items.len();
                let result = files::delete_selection(&items, &self.index, &self.store);
                log::info!(
                    "selection delete: {} items, {} failed, {} sidecar errors in {:?}",
                    count,
                    result.errors.len(),
                    result.sidecar_errors.len(),
                    started.elapsed()
                );
                DeleteResult::Selection { seq, item_count: count, result }
            }
        };
        self.channel.delete_finished(result);
    }

    /// One scan, cover and identity pass. Returns false on shutdown.
    fn pass(&mut self, retry: bool) -> bool {
        let mut errors = Vec::new();
        if self.index_unread.is_some() {
            self.read_index();
        }
        if let Some(e) = &self.index_unread {
            push_error(&mut errors, format!("Couldn't read the library index, so changes aren't saved: {e}"));
        }
        self.set_status(true, true, &errors);
        let mut checkpoint_index: Option<Arc<LibraryIndex>> = None;
        let unread = self.index_unread.is_some();
        let result = {
            // Not `store_scan`: the closure below borrows other fields mutably.
            let store_books = self.store_books.as_deref().map(|dir| StoreBooks { dir, shown: self.show_store_books });
            let (channel, store, roots, text_files) = (&self.channel, &self.store, &self.roots, &self.text_files);
            let (built, grouped) = (&mut self.collections, &mut self.groups);
            // Checkpoints happen only when the scan found new files to read.
            let storage_root = crate::store::storage_root();
            scan_roots(
                roots,
                storage_root.as_deref(),
                text_files,
                store_books,
                &self.index,
                retry,
                &|| channel.yield_point(),
                |checkpoint| {
                    if !unread && let Err(e) = store.save_library(checkpoint) {
                        push_error(&mut errors, format!("Couldn't save library: {e}"));
                    }
                    let collections = hierarchy(built, checkpoint, roots, store_books.map(|s| s.dir));
                    let groups = groups(grouped, checkpoint, roots, &collections);
                    let index = Arc::new(checkpoint.clone());
                    channel.content(Snapshot {
                        index: Arc::clone(&index),
                        partial: true,
                        revision: self.revision,
                        collections: Some((roots.clone(), collections)),
                        groups: Some(groups),
                        cached: false,
                    });
                    checkpoint_index = Some(index);
                },
            )
        };
        let checkpointed = checkpoint_index.is_some();
        self.published |= checkpointed;
        let Some(scan) = result else {
            // A folder edit or shutdown cancelled the scan after it showed new
            // books. Keep that index, which is already saved and published, so
            // the edit applies to it and the restarted scan continues from it
            // instead of hiding the books and reading them all again.
            if let Some(checkpoint) = checkpoint_index {
                self.index = Arc::unwrap_or_clone(checkpoint);
            }
            return !self.channel.stopped();
        };
        log::debug!("scan completed with {} metadata reads", scan.metadata_reads);
        errors.extend(scan.errors);
        self.missing = scan.missing;
        self.channel.hidden_store_books(scan::hidden_store_books(&scan.index, self.store_scan()));
        let roots_changed = std::mem::take(&mut self.roots_changed);
        if checkpointed
            || self.index != scan.index
            || roots_changed
            || self.store.home_summary().is_none_or(|s| s.library_counts_stale(&self.scope()))
        {
            if checkpointed || self.index != scan.index {
                let stale = stale_cover_keys(&self.index, &scan.index, self.store.color_mode(), self.stretch_covers);
                self.index = scan.index;
                for key in stale {
                    covers::remove(&self.store, &key, &self.tile_sizes);
                }
                self.unsaved = true;
                self.unpublished = true;
            }
            self.home_stale = false;
            self.rebuild_home();
        }
        self.save(&mut errors, "library");
        self.channel.scanned(&self.roots);
        self.publish();
        self.set_status(false, true, &errors);
        if let Some(request) = self.channel.take_warm_request() {
            self.warm(request);
        }

        let mut interrupted = self.covers(&mut errors);
        if interrupted && !self.channel.stopped() {
            self.covers_needed = true;
        } else if !interrupted {
            self.covers_needed = false;
            self.pending_covers.clear();
        }

        // Before identities: those aren't displayed, and new pictures are few.
        if !interrupted {
            self.sleep_pictures(true);
        }

        let identity_started = (Instant::now(), self.channel.waited.get());
        // Fingerprinting new additions is deferred until metadata and covers are
        // visible. Only possible moves need it before identity assignment. Identity
        // is persisted but not displayed, so it changes no UI publication.
        let mut fingerprinted = 0;
        if !interrupted {
            (interrupted, fingerprinted) = self.fingerprint_books(&mut errors);
        }
        if self.channel.stopped() {
            return false;
        }
        if interrupted {
            // A scan edit restarts the pass at once. A scan-free edit does not, so
            // leave the remaining identity work to the idle cover branch.
            self.covers_needed = true;
            self.sleep_needed = true;
            self.identities_owed = true;
            self.publish();
            self.set_status(false, true, &errors);
            return true;
        }
        self.finish_identities(errors, identity_started, fingerprinted);
        true
    }

    /// What follows identity work that ran to the end, in the startup pass or
    /// in the idle branch that resumes it after an interruption: saves and
    /// publishes, marks startup complete (once), and names the books in the
    /// statistics. `started` is when the identity step began and how long the
    /// channel had waited then.
    fn finish_identities(&mut self, mut errors: Vec<String>, started: (Instant, Duration), fingerprinted: usize) {
        // A later full pass settles what an interrupted one owed.
        self.identities_owed = false;
        let took = working_time(started.0, self.channel.waited.get() - started.1);
        log::info!("library identities: {fingerprinted} fingerprinted in {took}");
        self.save(&mut errors, "library");
        if std::mem::take(&mut self.home_stale) {
            self.refresh_home_metadata();
        }
        self.publish();
        self.set_status(false, false, &errors);
        self.last_errors = errors;
        if let Some(startup) = self.startup.take() {
            log::info!("startup stage: background complete elapsed_us={}", startup.elapsed().as_micros());
        }
        let channel = &self.channel;
        // An index that couldn't be read holds ids never matched to the file.
        if self.index_unread.is_none()
            && let Err(e) = crate::stats::store::sync_books(&self.store, &self.index, &|| channel.stopped())
        {
            log::warn!("naming books in the statistics: {e:#}");
        }
    }

    /// Renders one open or last-read book's sleep cover. Unlike the ordinary
    /// cover pass, this bounded one-shot runs while a reader pauses the library.
    fn sleep_cover(&self, request: SleepCoverRequest) {
        let book = match request {
            SleepCoverRequest::Book(book) => Some(*book),
            SleepCoverRequest::LastRead => {
                // A fit change over an opening reader can arrive before its
                // first position save reaches Home. Prefer its staged book.
                let opening = self.channel.lock().paused.then(|| self.store.selected_home_book()).flatten();
                opening.or_else(|| {
                    self.store
                        .home_summary()
                        .and_then(|summary| {
                            summary
                                .books
                                .into_iter()
                                .filter(|entry| entry.book.available && entry.status.last_opened > 0)
                                .max_by_key(|entry| entry.status.last_opened)
                        })
                        .map(|entry| entry.book)
                })
            }
        };
        let Some(book) = book else { return };
        let (width, height) = self.store.panel();
        if width == 0 || height == 0 {
            return;
        }
        let settings = self.store.settings();
        let fill = settings.sleep_cover_fit == crate::store::SleepFit::Fill;
        let background = settings.sleep_cover_background;
        if let Err(e) = covers::prepare_sleep(&book, &self.store, width, height, fill, background) {
            log::debug!("preparing sleep cover for {}: {e:#}", book.path.display());
        }
    }

    /// Prepares new sleep pictures and publishes the ready list, also during
    /// the pass and when it is interrupted: an open book pauses this pass,
    /// and sleep while reading needs the pictures already cached. Without
    /// `prepare` it only publishes the cached ones, as at startup.
    fn sleep_pictures(&mut self, prepare: bool) {
        let (started, waited, prepared) = (Instant::now(), self.channel.waited.get(), self.sleep.prepared);
        let channel = &self.channel;
        let mut cached = 0;
        let interrupted = || !prepare || channel.interrupted();
        let mut publish = |ready: sleep::Pictures| {
            cached = ready.ready.len();
            channel.sleep_pictures(ready);
        };
        match self.sleep.pass(&self.store, &interrupted, &mut publish) {
            sleep::Outcome::Off => {}
            sleep::Outcome::Interrupted if !prepare => {
                log::info!("sleep pictures: {cached} cached at startup");
                self.sleep_needed = true;
            }
            sleep::Outcome::Interrupted => self.sleep_needed = !self.channel.stopped(),
            sleep::Outcome::Done(pictures) => {
                let took = working_time(started, self.channel.waited.get() - waited);
                log::info!(
                    "sleep pictures: {} ready, {} skipped, {} prepared in {took}, {} subfolder(s) ignored",
                    pictures.ready.len(),
                    pictures.skipped,
                    self.sleep.prepared - prepared,
                    pictures.subfolders
                );
                self.channel.sleep_pictures(pictures);
            }
        }
    }

    fn change_paths(&mut self, changes: &[(u64, PathChange, bool)]) {
        if changes.is_empty() {
            return;
        }
        let color = self.store.color_mode();
        let stretch = self.stretch_covers;
        // Ids Home must look at again when the batch only adds (see
        // `Store::add_to_home`); `None` rebuilds Home in full.
        let mut touched =
            changes.iter().all(|(_, c, _)| matches!(c, PathChange::Add(_) | PathChange::AddEmpty(_))).then(Vec::new);
        for (revision, change, _) in changes {
            match change {
                PathChange::Remove(path) => {
                    let removed = self.index.books.iter().filter(|b| b.path.starts_with(path));
                    if let Err(e) = self.store.remove_books(removed.clone().map(|b| b.id.as_str())) {
                        log::warn!("removing deleted reading state: {e:#}");
                    }
                    for book in removed {
                        covers::remove(&self.store, &cover_key(book, color, stretch), &self.tile_sizes);
                    }
                    change.apply(&mut self.index);
                }
                PathChange::Add(book) => {
                    let (added, dropped) = self.index.add_book_with_dropped((**book).clone());
                    let keep_cover = cover_key(&added, color, stretch);
                    let keep_expected = covers::key(&added, color, stretch);
                    for old in &dropped {
                        let old_key = cover_key(old, color, stretch);
                        if old_key != keep_cover && old_key != keep_expected {
                            covers::remove(&self.store, &old_key, &self.tile_sizes);
                        }
                    }
                    if let Some(touched) = &mut touched {
                        touched.extend(dropped.into_iter().map(|b| b.id));
                        touched.push(added.id.clone());
                    }
                    if !self.pending_covers.contains(&added.id) {
                        self.pending_covers.push_back(added.id);
                    }
                }
                PathChange::Move(_, _) | PathChange::AddEmpty(_) => {
                    change.apply(&mut self.index);
                }
            }
            self.revision = *revision;
        }
        self.unsaved = true;
        self.unpublished = true;
        let mut errors = Vec::new();
        self.save(&mut errors, "library");
        if !errors.is_empty() {
            errors.iter().for_each(|e| log::warn!("{e}"));
            let mut all = self.status.errors.clone();
            for e in errors {
                if !all.contains(&e) {
                    push_error(&mut all, e);
                }
            }
            self.set_status(self.status.scanning, self.status.working, &all);
        }
        match touched {
            Some(touched) => self.add_to_home(&touched),
            // This also runs during shutdown; stop between records then.
            None => self.rebuild_home(),
        }
        self.publish();
        {
            let mut state = self.channel.lock();
            state.applied_revision = state.applied_revision.max(self.revision);
        }
        self.channel.notify_applied();
    }
    /// Records a displayed content change.
    /// Reads `library.json` again after it couldn't be. Once it reads, the
    /// rebuild shown meanwhile is dropped and the pass scans from the file.
    fn read_index(&mut self) {
        match self.store.library_to_edit() {
            Ok(index) => {
                log::info!("library index read after an earlier failure");
                self.index = index;
                self.index_unread = None;
                self.unsaved = false;
                self.unpublished = true;
                self.rebuild_home();
            }
            Err(e) => self.index_unread = Some(format!("{e:#}")),
        }
    }
    pub(super) fn changed(&mut self) {
        self.unsaved = true;
        self.unpublished = true;
        self.home_stale = true;
    }
    /// Sends a changed index to the UI. The first call sends it even when
    /// unchanged (`cached`), with its hierarchy, so the first visit to
    /// Collections or All books does no index work on the UI thread.
    pub(super) fn publish(&mut self) {
        let changed = std::mem::take(&mut self.unpublished);
        if changed || !self.published {
            let started = Instant::now();
            let collections = self.hierarchy();
            let groups = groups(&mut self.groups, &self.index, &self.roots, &collections);
            self.channel.content(Snapshot {
                index: Arc::new(self.index.clone()),
                partial: false,
                revision: self.revision,
                collections: Some((self.roots.clone(), collections)),
                groups: Some(groups),
                cached: !changed && !self.published,
            });
            self.published = true;
            log::debug!("library published: {} books in {:?}", self.index.books.len(), started.elapsed());
        }
    }
    pub(super) fn save(&mut self, errors: &mut Vec<String>, what: &str) {
        if !self.unsaved || self.index_unread.is_some() {
            return;
        }
        match self.store.save_library(&self.index) {
            Ok(()) => self.unsaved = false,
            Err(e) => push_error(errors, format!("Couldn't save {what}: {e}")),
        }
    }
    pub(super) fn set_status(&mut self, scanning: bool, working: bool, errors: &[String]) {
        if self.status.scanning == scanning
            && self.status.working == working
            && self.status.errors == errors
            && self.status.missing == self.missing
        {
            return;
        }
        let missing = self.missing.clone();
        self.status = Status { scanning, working, errors: errors.to_vec(), missing, rescan: self.status.rescan };
        self.channel.status(self.status.clone());
    }

    /// Rebuilds and saves Home and the opened order from the index. Not while
    /// `library.json` can't be read: a scan without it gives moved books new
    /// ids, so their reading state would drop out of the saved caches, which
    /// are marked complete and kept. `read_index` rebuilds once it reads.
    pub(super) fn rebuild_home(&mut self) {
        if self.index_unread.is_some() {
            return;
        }
        let counts = self.hierarchy().top_level_counts(&self.roots);
        let channel = &self.channel;
        match self.store.rebuild_home_summary_until(&self.index, counts, &self.scope(), &|| channel.stopped()) {
            Ok(rebuilt) => channel.rebuilt(rebuilt, self.revision),
            Err(_) if channel.stopped() => {}
            Err(error) => log::warn!("rebuilding Home summary: {error:#}"),
        }
    }
    /// Home after a batch of adds, falling back to [`Self::rebuild_home`]
    /// wherever only a full rebuild can tell.
    fn add_to_home(&mut self, touched: &[String]) {
        if self.index_unread.is_some() {
            return;
        }
        let counts = self.hierarchy().top_level_counts(&self.roots);
        match self.store.add_to_home(&self.index, touched, counts, &self.scope()) {
            Ok(Some(rebuilt)) => self.channel.rebuilt(rebuilt, self.revision),
            Ok(None) => self.rebuild_home(),
            Err(error) => log::warn!("updating Home after an add: {error:#}"),
        }
    }
    /// The store folder for the scan, with whether its books are shown.
    pub(super) fn store_scan(&self) -> Option<StoreBooks<'_>> {
        self.store_books.as_deref().map(|dir| StoreBooks { dir, shown: self.show_store_books })
    }
    /// What Home's Library counts depend on besides the index.
    fn scope(&self) -> LibraryScope {
        LibraryScope::new(&self.roots, self.text_files, self.store_books.is_some() && self.show_store_books)
    }
    /// The Collections hierarchy of the current index.
    pub(super) fn hierarchy(&mut self) -> Arc<Collections> {
        hierarchy(&mut self.collections, &self.index, &self.roots, self.store_books.as_deref())
    }
    pub(super) fn refresh_home_metadata(&mut self) {
        match self.store.refresh_home_metadata(&self.index) {
            Ok(Some(summary)) => self.channel.home(summary, self.revision),
            Ok(None) => self.rebuild_home(),
            Err(error) => log::warn!("refreshing Home metadata: {error:#}"),
        }
    }
}

/// `index`'s Collections hierarchy under `roots` and the store folder,
/// reusing `cache` when no book path, availability, empty folder or root
/// changed.
pub(super) fn hierarchy(
    cache: &mut Option<(u64, Arc<Collections>)>,
    index: &LibraryIndex,
    roots: &[PathBuf],
    store_books: Option<&Path>,
) -> Arc<Collections> {
    let mut hasher = DefaultHasher::new();
    (roots, store_books).hash(&mut hasher);
    for book in &index.books {
        (book.available, &book.path).hash(&mut hasher);
    }
    index.empty_folders.hash(&mut hasher);
    let key = hasher.finish();
    if let Some((cached, collections)) = cache
        && *cached == key
    {
        return collections.clone();
    }
    let collections = Arc::new(Collections::with_store_books(index, roots, store_books));
    *cache = Some((key, collections.clone()));
    collections
}

/// `index`'s groups, reusing `cache` when nothing they read changed.
fn groups(
    cache: &mut Option<(u64, Arc<Groups>)>,
    index: &LibraryIndex,
    roots: &[PathBuf],
    collections: &Collections,
) -> Arc<Groups> {
    let mut hasher = DefaultHasher::new();
    roots.hash(&mut hasher);
    for book in &index.books {
        let m = &book.metadata;
        (book.available, &book.path, &m.title, &m.authors, &m.author_sort, &m.creators).hash(&mut hasher);
        (&m.series, &m.series_index, &m.subjects).hash(&mut hasher);
    }
    let key = hasher.finish();
    if let Some((cached, groups)) = cache
        && *cached == key
    {
        return groups.clone();
    }
    let started = Instant::now();
    let groups = Arc::new(Groups::build(index, collections));
    log::debug!(
        "groups built: {} authors, {} series, {} genres in {:?}",
        groups.authors.len(),
        groups.series.len(),
        groups.genres.len(),
        started.elapsed()
    );
    *cache = Some((key, groups.clone()));
    groups
}
