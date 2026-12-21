//! Saving as the reader goes and when it stops: positions reach the
//! position writer only after they are on screen (`after_present`), and
//! sleep, close and quit share one teardown (`stop_pending`, `save_all`).
use super::{LayoutState, Overlay, Reader};
use crate::dictionary::worker::{FLUSH_WAIT, Flushed};
use crate::document::thread::Command;
use crate::stats::tracker::{Moment, PageMark};
use crate::store::position::Presented;
use std::time::{SystemTime, UNIX_EPOCH};

impl Reader {
    pub(super) fn save(&mut self) {
        // A preview is no place to save: the latch waits for the full layout.
        if !self.save_pending || self.bars.pages_stale {
            return;
        }
        let Some(page) = &self.shown else {
            return;
        };
        let progress = self.bars.progress(page);
        let data = super::draw::bar_data(
            &self.toc,
            &self.metadata,
            &self.page_map,
            Some(page),
            self.target,
            self.pages,
            &self.bars,
            self.stable_pages(),
            self.store.l10n(),
        );
        let position = Presented {
            // Without the Contents the chapter would read as the whole book;
            // their arrival saves again.
            reading_info: (!self.contents_pending).then(|| Box::new(data.reading_info())),
            position: page.position.clone(),
            page: page.number,
            progress,
            raw_progress: (page.progress != progress).then_some(page.progress),
            hidden_sections: self.sections_pruned.then(|| self.hidden_sections.clone()),
            speed: (self.bars.speed.samples > 0).then_some(self.bars.speed),
            at: SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()),
        };
        match self.persistence.save(position) {
            Ok(()) => {
                self.save_pending = false;
                self.sections_pruned = false;
            }
            Err(e) => {
                self.save_error = Some(format!("{e:#}"));
                self.worker.waker().wake();
            }
        }
    }
    /// Carries the global reading speed over to the next new book. Written
    /// on close and sleep, not per page turn.
    pub(super) fn save_seed(&mut self) {
        if self.bars.unsaved_seed && self.bars.global_speed.value().is_some() {
            self.persistence.seed(self.bars.global_speed);
            self.bars.unsaved_seed = false;
        }
    }
    /// Times the page for the statistics after a frame reached the screen:
    /// the bare page reads on, anything over it pauses. A turn or pause
    /// writes a checkpoint when one is due.
    pub(super) fn track_reading(&mut self, at: Moment) {
        let bare = !self.covered
            && matches!(self.overlay, Overlay::None)
            && self.selection.selected.is_none()
            && !self.selection.extending
            && self.extension.is_none()
            && self.search_bar.is_none()
            && !self.card_visible();
        match &self.shown {
            Some(page) if bare => {
                let mark = PageMark {
                    generation: page.generation,
                    number: page.number,
                    offset: page.offset,
                    // A two-page screen counts as the pages it shows.
                    pages: u64::from(self.columns),
                };
                self.stats.show(at, mark, self.stats_turn);
            }
            _ => self.stats.pause(at),
        }
        if self.stats.checkpoint_due(at.mono) {
            self.persistence.stats(self.stats.take(at.mono));
        }
    }
    /// Sleep, close and quit: the sitting ends and goes to the position
    /// writer ahead of its barrier.
    pub(super) fn stop_reading(&mut self) {
        let at = Moment::now();
        self.stats.stop(at);
        let sittings = self.stats.take(at.mono);
        if !sittings.is_empty() {
            self.persistence.stats(sittings);
        }
    }
    pub(super) fn flush_position(&mut self) -> anyhow::Result<()> {
        // Only after_present may submit a position. A page received immediately
        // before sleep/close may not have reached the display yet.
        let result = self.persistence.flush();
        self.persistence.drain().for_each(drop);
        self.save_error = result.as_ref().err().map(|e| format!("{e:#}"));
        if let Err(e) = &result {
            log::error!("completing position saves: {e:#}");
        }
        result.map_err(|e| anyhow::anyhow!("{}: {e:#}", self.store.l10n().t("reader-save-place-error")))
    }
    /// Sleep, close and quit: drops what is under way over the page, so no
    /// reply lands on a reader that has stopped.
    pub(super) fn stop_pending(&mut self) {
        self.batching = false;
        self.pending_turn = false;
        if let LayoutState::Finalizing { pending_step } = &mut self.layout {
            *pending_step = None;
        }
        self.extension = None;
        self.annotations.cancel_import();
        self.end_adjustment(false);
        self.selection.sleep();
        self.search.cancel(&self.worker);
        self.highlight = None;
        self.highlight_pending = None;
        self.highlight_found = None;
        self.link_pending = None;
        self.image_pending = None;
        self.panel_pending = None;
        self.panel_touch = false;
        self.reading_mark.stop_pending(&self.persistence);
        if let Some(worker) = &self.dictionary {
            worker.cancel();
        }
    }
    /// Sleep, close and quit: writes everything still pending, keeping what
    /// was set on the layout screen. Every step runs even when one before it
    /// fails (a settings error mustn't lose the place); the first error wins.
    pub(super) fn save_all(&mut self) -> anyhow::Result<()> {
        self.leave_layout();
        let settings = self.flush_text_settings();
        let annotations = self.annotations.flush();
        // Here, so sync reads the saved records, and before the caller's
        // send for sleep or close.
        if annotations.is_ok() && std::mem::take(&mut self.annotations.changed) {
            self.annotations.saved = true;
            self.sync_annotated();
        }
        self.stop_reading();
        let position = self.flush_position();
        self.save_seed();
        settings.and(annotations).and(position)
    }
    /// Close and quit also write the dictionary preferences; sleep doesn't wait for them.
    /// The wait is bounded: an edit still queued behind a busy dictionary
    /// thread is saved later if the app keeps running, so a close carries
    /// on, but a `quit` refuses until it's saved.
    pub(super) fn save_all_and_dictionary(&mut self, quit: bool) -> anyhow::Result<()> {
        let saved = self.save_all();
        let dictionary = match self.dictionary.as_ref().map(|w| w.flush_within(FLUSH_WAIT)) {
            Some(Ok(Flushed::StillSaving)) if quit => Err(anyhow::anyhow!(self.store.l10n().t("exit-dictionary-busy"))),
            Some(Ok(Flushed::StillSaving)) => {
                log::warn!("close: dictionary edits still saving behind the busy dictionary thread");
                Ok(())
            }
            Some(Err(e)) => Err(e),
            Some(Ok(Flushed::Saved)) | None => Ok(()),
        };
        saved.and(dictionary)
    }
    pub fn close(&mut self) -> anyhow::Result<()> {
        self.stop_pending();
        // Close can't wait behind the hash of a large book that isn't in the index.
        self.annotations.stop_loading();
        // Flush `sync_seen` to `books/<id>.json` before `sync_closed` may send
        // a `Job::Flush` that reads it on `verso-sync`.
        let saved = self.save_all_and_dictionary(false);
        self.sync_closed();
        saved?;
        // The page buffers go before the book thread trims the heap on Close.
        self.shown = None;
        // Never presented, so never sent; a reopen derives it again.
        self.page_status = None;
        self.cache.reset(self.cache.generation);
        self.worker.send(Command::Close);
        Ok(())
    }
}
