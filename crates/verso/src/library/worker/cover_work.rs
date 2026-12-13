//! Identity and cover work on the worker thread: `Background::fingerprint_books`,
//! `use_tile_sizes`, `covers` and its `next_cover` order, and the repairs the
//! UI asks for (`repair_requested`, `repair_covers`). `cover_key` and
//! `stale_cover_keys` name the cover files a book uses.
use super::background::SAVE_EVERY;
use super::scan::{Cancelled, fingerprint};
use super::types::{push_error, working_time};
use super::*;

/// Real cover changes are batched into one index publication per interval.
const PUBLISH_INTERVAL: Duration = Duration::from_millis(250);

pub(super) fn cover_key(book: &Book, color: crate::gfx::ColorMode, stretch: bool) -> String {
    match &book.cover {
        Cover::Ready(key) | Cover::Unavailable(key) => key.clone(),
        Cover::Pending => covers::key(book, color, stretch),
    }
}
/// Cover keys the old index used that no book of the new one does: a changed
/// file or a reassigned identity gets a new key and strands the old files.
pub(super) fn stale_cover_keys(
    old: &LibraryIndex,
    new: &LibraryIndex,
    color: crate::gfx::ColorMode,
    stretch: bool,
) -> Vec<String> {
    let kept: HashSet<String> =
        new.books.iter().flat_map(|b| [cover_key(b, color, stretch), covers::key(b, color, stretch)]).collect();
    let stale: HashSet<String> =
        old.books.iter().map(|b| cover_key(b, color, stretch)).filter(|k| !kept.contains(k)).collect();
    stale.into_iter().collect()
}

enum Next {
    Interrupted,
    Repairs,
    Cover(usize),
}

impl Background {
    /// Hashes books whose identity is still unattempted. Returns whether
    /// shutdown or a queued edit interrupted it, and how many were hashed.
    pub(super) fn fingerprint_books(&mut self, errors: &mut Vec<String>) -> (bool, usize) {
        let mut fingerprinted = 0;
        let mut interrupted = false;
        for i in 0..self.index.books.len() {
            if let Some(request) = self.channel.take_warm_request() {
                self.warm(request);
            }
            if interrupted || self.channel.interrupted() {
                interrupted = true;
                break;
            }
            let book = &self.index.books[i];
            if book.available && book.fingerprint.is_empty() && !book.fingerprint_attempted {
                let channel = &self.channel;
                let result = fingerprint(&book.path, &|| channel.fingerprint_yield());
                // Shutdown and queued folder edits cancel the read. Leave the
                // book unattempted so the restarted pass hashes it again.
                if result.as_ref().is_err_and(|e| e.is::<Cancelled>()) {
                    interrupted = true;
                    break;
                }
                match result {
                    Ok(fingerprint) => {
                        let book = &mut self.index.books[i];
                        book.fingerprint = fingerprint;
                        book.fingerprint_attempted = true;
                        self.unsaved = true;
                        fingerprinted += 1;
                        if fingerprinted % SAVE_EVERY == 0 {
                            self.save(errors, "library identity");
                        }
                    }
                    Err(e) => push_error(errors, format!("Couldn't fingerprint {}: {e}", book.path.display())),
                }
            }
        }
        (interrupted, fingerprinted)
    }

    /// Moves the sizes the library drew covers at to the front of the kept
    /// list, dropping the least recent beyond [`covers::TILE_SIZES`] with
    /// their files. True when a size is new and its thumbnails are needed.
    pub(super) fn use_tile_sizes(&mut self, drawn: &[(u32, u32)]) -> bool {
        let mut sizes = self.tile_sizes.clone();
        let mut added = false;
        for &size in drawn.iter().filter(|&&s| covers::tile_size(s)) {
            match sizes.iter().position(|&s| s == size) {
                Some(i) => {
                    sizes.remove(i);
                }
                None => added = true,
            }
            sizes.insert(0, size);
        }
        if sizes == self.tile_sizes {
            return false;
        }
        for &size in sizes.iter().skip(covers::TILE_SIZES) {
            log::info!("cover size {}x{}: no longer kept", size.0, size.1);
            covers::remove_tile_size(&self.store, size);
        }
        sizes.truncate(covers::TILE_SIZES);
        if let Err(e) = covers::save_tile_sizes(&self.store, &sizes) {
            log::warn!("saving cover sizes: {e:#}");
        }
        self.tile_sizes = sizes;
        added
    }

    fn generate_one_cover(&mut self, index: usize, listed: &covers::Listing, errors: &mut Vec<String>) -> Option<bool> {
        match covers::generate(&self.index.books[index], &self.store, &self.tile_sizes, listed, self.stretch_covers) {
            Ok(cover) if cover != self.index.books[index].cover => {
                let next_key = match &cover {
                    Cover::Ready(k) | Cover::Unavailable(k) => Some(k.as_str()),
                    Cover::Pending => None,
                };
                if let Cover::Ready(old) = &self.index.books[index].cover
                    && next_key != Some(old.as_str())
                {
                    covers::remove(&self.store, old, &self.tile_sizes);
                }
                self.index.books[index].cover = cover;
                self.changed();
                Some(true)
            }
            Ok(_) => Some(false),
            Err(e) => {
                push_error(errors, format!("Couldn't cache cover: {e}"));
                None
            }
        }
    }

    /// Generates covers for newly added books only, listing each book's own
    /// shard instead of walking all 256 shards or sweeping orphans. True when
    /// interrupted before draining `pending_covers`.
    pub(super) fn covers_for_pending(&mut self, errors: &mut Vec<String>) -> bool {
        let (covers_started, waited) = (Instant::now(), self.channel.waited.get());
        let mut since_publish = Instant::now();
        let (mut confirmed, mut changed, mut unsaved) = (0, 0, 0);
        while !self.pending_covers.is_empty() {
            if self.channel.take_home_request() {
                self.rebuild_home();
            }
            if let Some(request) = self.channel.take_warm_request() {
                self.warm(request);
            }
            let (_, repair_changed) = self.repair_requested(errors);
            if repair_changed {
                self.changed();
                unsaved += 1;
            }
            let Some(state) = self.wait_cover_turn() else {
                return true;
            };
            if !state.repairs.is_empty() {
                continue;
            }
            drop(state);
            let Some(id) = self.pending_covers.pop_front() else {
                break;
            };
            let Some(index) = self.index.books.iter().position(|b| b.id == id && b.available) else {
                continue;
            };
            let key = covers::key(&self.index.books[index], self.store.color_mode(), self.stretch_covers);
            let listed = covers::Listing::of_shard(&self.store, &key);
            match self.generate_one_cover(index, &listed, errors) {
                Some(true) => {
                    changed += 1;
                    unsaved += 1;
                }
                Some(false) => confirmed += 1,
                None => {}
            }
            if unsaved >= SAVE_EVERY {
                self.save(errors, "covers");
                unsaved = 0;
            }
            if self.unpublished && since_publish.elapsed() >= PUBLISH_INTERVAL {
                self.publish();
                since_publish = Instant::now();
            }
            self.set_status(false, true, errors);
        }
        let took = working_time(covers_started, self.channel.waited.get() - waited);
        log::info!("library pending covers: {confirmed} confirmed, {changed} changed in {took}");
        false
    }

    /// Makes missing thumbnails, visible books first, then Home's. Home shows
    /// its covers once they are all there, not after the whole library's, and
    /// not one by one. True when a scan request, folder edit or shutdown
    /// interrupted it.
    pub(super) fn covers(&mut self, errors: &mut Vec<String>) -> bool {
        let (covers_started, waited) = (Instant::now(), self.channel.waited.get());
        let mut pending: BTreeSet<_> =
            self.index.books.iter().enumerate().filter(|(_, b)| b.available).map(|(i, _)| i).collect();
        let id_indices: HashMap<_, _> = self.index.books.iter().enumerate().map(|(i, b)| (b.id.clone(), i)).collect();
        let home_books = |store: &Store| -> Vec<usize> {
            let books = store.home_summary().unwrap_or_default().books;
            books.iter().filter_map(|e| id_indices.get(&e.book.id).copied()).collect()
        };
        let mut home = home_books(&self.store);
        let mut since_publish = Instant::now();
        let (mut confirmed, mut changed, mut unsaved) = (0, 0, 0);
        let listed = self.startup_listing.take().unwrap_or_else(|| covers::Listing::of(&self.store));
        while !pending.is_empty() {
            if self.channel.take_home_request() {
                self.rebuild_home();
                home = home_books(&self.store);
            }
            if let Some(request) = self.channel.take_warm_request() {
                self.warm(request);
            }
            let (repaired, repair_changed) = self.repair_requested(errors);
            for i in repaired {
                pending.remove(&i);
            }
            if repair_changed {
                self.changed();
                unsaved += 1;
            }
            // Repairs can take the last pending books.
            if pending.is_empty() {
                break;
            }
            let next = match self.next_cover(&pending, &id_indices, &home) {
                Next::Interrupted => return true,
                Next::Repairs => continue,
                Next::Cover(i) => i,
            };
            pending.remove(&next);
            match self.generate_one_cover(next, &listed, errors) {
                Some(true) => {
                    changed += 1;
                    unsaved += 1;
                }
                Some(false) => confirmed += 1,
                None => {}
            }
            if !home.is_empty() {
                home.retain(|i| pending.contains(i));
                if home.is_empty() && std::mem::take(&mut self.home_stale) {
                    self.refresh_home_metadata();
                }
            }
            if unsaved >= SAVE_EVERY {
                self.save(errors, "covers");
                unsaved = 0;
            }
            if self.unpublished && since_publish.elapsed() >= PUBLISH_INTERVAL {
                self.publish();
                since_publish = Instant::now();
            }
            self.set_status(false, true, errors);
        }
        let color = self.store.color_mode();
        let keep = self.index.books.iter().map(|b| cover_key(b, color, self.stretch_covers)).collect();
        covers::sweep_orphans(&self.store, &listed, &keep);
        let took = working_time(covers_started, self.channel.waited.get() - waited);
        log::info!("library covers: {confirmed} confirmed, {changed} changed in {took}");
        false
    }

    /// Waits while cover work is paused, returning `None` if higher-priority
    /// work or shutdown should interrupt the current cover pass.
    fn wait_cover_turn(&self) -> Option<MutexGuard<'_, Shared>> {
        let mut state = self.channel.lock();
        while (state.paused || state.covers_paused > 0)
            && !state.stop
            && !state.requested
            && state.changes.is_empty()
            && state.mark_finished_requests.is_empty()
            && state.delete_requests.is_empty()
            && state.sleep_cover_request.is_none()
            && state.stretch_covers.is_none()
        {
            state = self.channel.wait(state);
        }
        // Removing or adding shifts book indices, so stop this cover pass. Only
        // edits that asked for a scan pass trigger one.
        if !state.changes.is_empty() {
            if state.changes.iter().any(|(_, _, rescan)| *rescan) {
                state.requested = true;
            }
            return None;
        }
        if state.stop
            || state.requested
            || !state.mark_finished_requests.is_empty()
            || !state.delete_requests.is_empty()
            || state.sleep_cover_request.is_some()
            || state.stretch_covers.is_some()
        {
            return None;
        }
        Some(state)
    }

    fn next_cover(&self, pending: &BTreeSet<usize>, id_indices: &HashMap<String, usize>, home: &[usize]) -> Next {
        let Some(state) = self.wait_cover_turn() else {
            return Next::Interrupted;
        };
        if !state.repairs.is_empty() {
            return Next::Repairs;
        }
        let visible = state.priority.iter().filter_map(|id| id_indices.get(id).copied());
        let first = visible.chain(home.iter().copied()).find(|i| pending.contains(i));
        Next::Cover(first.unwrap_or_else(|| *pending.first().unwrap()))
    }

    /// Returns the books processed and whether any cover changed.
    pub(super) fn repair_requested(&mut self, errors: &mut Vec<String>) -> (Vec<usize>, bool) {
        let ids = std::mem::take(&mut self.channel.lock().repairs);
        if ids.is_empty() {
            return (Vec::new(), false);
        }
        let (repaired, changed) = repair_covers(
            &mut self.index,
            &ids,
            &self.store,
            &self.tile_sizes,
            self.stretch_covers,
            &mut self.attempted,
            errors,
        );
        if !repaired.is_empty() {
            self.channel.lock().repaired.extend(repaired.iter().map(|&i| self.index.books[i].id.clone()));
            self.channel.waker.wake();
        }
        (repaired, changed)
    }
}

/// Returns the indices processed and whether a cover changed. Unknown,
/// unavailable and already attempted books are skipped without a reply, so a
/// persistent failure cannot loop.
fn repair_covers(
    index: &mut LibraryIndex,
    ids: &[String],
    store: &Store,
    tile_sizes: &[(u32, u32)],
    stretch: bool,
    attempted: &mut HashSet<String>,
    errors: &mut Vec<String>,
) -> (Vec<usize>, bool) {
    let mut repaired = Vec::new();
    let mut changed = false;
    for id in ids {
        let Some(i) = index.books.iter().position(|b| &b.id == id && b.available) else { continue };
        if !attempted.insert(covers::key(&index.books[i], store.color_mode(), stretch)) {
            continue;
        }
        match covers::repair(&index.books[i], store, tile_sizes, stretch) {
            Ok(cover) if cover != index.books[i].cover => {
                index.books[i].cover = cover;
                changed = true;
            }
            Ok(_) => {}
            Err(e) => push_error(errors, format!("Couldn't cache cover: {e}")),
        }
        repaired.push(i);
    }
    (repaired, changed)
}
