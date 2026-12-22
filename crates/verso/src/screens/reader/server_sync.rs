//! Progress sync's triggers in the reader. Opening the book and waking the
//! Kindle always send a pull with the next page shown, so the battery
//! reading in the bars is fresh; the service decides from its settings
//! whether it checks the server, sends what is pending (a wake's) or answers
//! from the record that stopped one of our sends. Close and sleep queue the page
//! when it moved since the open or the last send (or that send was refused
//! and its offer has been dealt with: `page_unsent`), and while reading one is
//! sent at most every `send_every` minutes (never at 0); a new interval
//! restarts the timer. Each new page that reaches the screen, moved or not,
//! is also handed to the service (`set_page`): *Sync now* from Settings or
//! the Top Drawer sends it, in Manual too. Nothing here waits: `verso-sync` does
//! the work, and its pull replies come back through the waker, dropped
//! unless they carry this open's generation and book. A new one goes to the
//! card (`offer`) while the reader is still on the page it opened at;
//! otherwise, and always after a wake, the newest waits in `State::pulled`
//! for the pill (`sync_pill`). An offer dealt with is recorded as `sync_seen` through the
//! position writer. The service also knows the open book, so *Sync now*
//! from Settings checks it too. Turning sync on or off in Settings starts
//! or forgets it for the open book. A saved highlight change is told to
//! the service (`Job::Annotated`), whatever the sync settings. The
//! reader's side: `start_sync`,
//! `sync_config_changed`, `sync_presented`,
//! `queue_sync`, `sync_closed`, `sync_on_wake`, `receive_sync`, `sync_later`,
//! `record_sync_seen`.
use super::{EventCx, Reader};
use crate::document::Position;
use crate::store::BookState;
use crate::sync::service::{Book, Job, Reply, Trigger};
use crate::sync::{Config, Local, Remote, Seen};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[derive(Default)]
pub(super) struct State {
    /// The open book, when sync isn't Off and its format syncs.
    book: Option<Book>,
    /// A pull to send with the next page shown.
    pull_due: Option<Trigger>,
    /// The position queued last, or the one the book opened at: an
    /// unchanged page isn't sent again.
    sent: Option<Position>,
    /// An offer was dealt with since the last send: if a newer record
    /// stopped that one, the page goes again though it hasn't moved.
    dealt: bool,
    /// The page last handed to the service for *Sync now*.
    handed: Option<Position>,
    /// When the next push while reading may go.
    next_push: Option<Instant>,
    /// The server's newer position from another device, with our last
    /// push's timestamp, waiting for the pill.
    pub pulled: Option<(Remote, u64)>,
    /// The Kindle woke since the open: no more cards, only the pill.
    pub woke: bool,
    /// `pulled` found in a layout, for the pill (`sync_pill`).
    pub pill: Option<super::sync_pill::Pill>,
    /// The book thread is finding this remote's page for the pill.
    pub lookup: Option<(crate::document::thread::LocateRequest, Remote)>,
    /// Where the pill was drawn last, and whether the current touch
    /// started on it.
    pub rect: crate::geom::Rect,
    pub touch: bool,
}

impl Reader {
    /// The book opened with `saved`: a pull goes with its first page.
    pub(super) fn start_sync(&mut self, path: &std::path::Path, saved: &BookState) {
        let config = &self.settings.progress_sync;
        if !config.on || !crate::sync::syncable(path) {
            return;
        }
        let book = Book {
            id: self.id.clone(),
            path: path.to_path_buf(),
            seen: saved.sync_seen.clone(),
            details: self.sync_details.clone(),
        };
        let sync = self.store.sync();
        sync.set_open(book.clone(), self.bars.opened);
        self.sync = State { book: Some(book), pull_due: Some(Trigger::Open), ..State::default() };
        sync.set_waker(self.worker.waker());
    }

    /// Settings saved a new progress sync setup over the open book. Leaving
    /// Off starts sync for it as opening it would; going Off forgets it, so
    /// *Sync now* no longer checks it. A new reading interval starts again
    /// from the next page shown.
    pub(super) fn sync_config_changed(&mut self, config: &Config) {
        let old = std::mem::replace(&mut self.settings.progress_sync, config.clone());
        if old.send_every != config.send_every {
            self.sync.next_push = None;
        }
        let was = old.on;
        if !was && config.on {
            // Not open yet: `annotations` starts sync with these settings.
            let Some(path) = self.book_path.clone() else { return };
            let saved = self.store.book(&self.id);
            self.start_sync(&path, &saved);
        } else if was && !config.on {
            if self.sync.book.is_some() {
                self.store.sync().closed(self.bars.opened);
            }
            self.sync = State::default();
        }
    }

    /// A frame reached the screen: the due pull, and a push while reading.
    pub(super) fn sync_presented(&mut self, now: Instant) {
        let (Some(book), Some(page)) = (&self.sync.book, &self.shown) else { return };
        let battery = self.bars.battery;
        if let Some(trigger) = self.sync.pull_due.take() {
            let job = Job::Pull { book: book.clone(), generation: self.bars.opened, trigger, battery };
            self.store.sync().send(job);
        }
        // A preview sits at or just before the real page: nothing of it is
        // handed over or sent, as `lifecycle::save` saves nothing of it.
        if self.bars.pages_stale {
            return;
        }
        // The page the book opened at isn't sent back.
        self.sync.sent.get_or_insert_with(|| page.position.clone());
        if self.sync.handed.as_ref() != Some(&page.position) {
            self.sync.handed = Some(page.position.clone());
            self.store.sync().set_page(self.bars.opened, local(page));
        }
        let config = &self.settings.progress_sync;
        if config.send_every == 0 {
            return;
        }
        let every = Duration::from_secs(60 * u64::from(config.send_every));
        let next = *self.sync.next_push.get_or_insert(now + every);
        if config.sends_automatically() && now >= next && self.page_unsent() {
            self.sync.next_push = Some(now + every);
            self.queue_sync(Trigger::Reading);
        }
    }

    /// The book closes: sends the page if it moved, else flushes anything
    /// still waiting from an offline reading or sleep send, and tells the
    /// service *Sync now* no longer checks it.
    pub(super) fn sync_closed(&mut self) {
        if !self.queue_sync(Trigger::Close) && self.sync.book.is_some() {
            self.store.sync().send(Job::Flush { trigger: Trigger::Close, battery: self.bars.battery });
        }
        if self.sync.book.is_some() {
            self.store.sync().closed(self.bars.opened);
        }
    }

    /// Quitting: queues the page shown when it moved, without sending it
    /// (exit doesn't wait for the network). The next launch's first send
    /// takes it; the book reopens on it as already sent.
    pub(super) fn sync_quit(&mut self) {
        let (Some(book), Some(page)) = (&self.sync.book, &self.shown) else { return };
        if !self.page_unsent() {
            return;
        }
        self.sync.sent = Some(page.position.clone());
        self.sync.dealt = false;
        self.store.sync().send(Job::Queue { book: book.clone(), local: local(page) });
    }

    /// Tells sync once highlights are saved, whatever the sync settings
    /// (`sync.book` is `None` while Off).
    pub(super) fn sync_annotated(&mut self) {
        if std::mem::take(&mut self.annotations.saved) {
            self.store.sync().send(Job::Annotated { book: self.id.clone() });
        }
    }

    /// Sleep: sends the page if it moved, else what is still waiting
    /// (positions and highlights).
    pub(super) fn sync_sleep(&mut self) {
        if !self.queue_sync(Trigger::Sleep) && self.sync.book.is_some() {
            self.store.sync().send(Job::Flush { trigger: Trigger::Sleep, battery: self.bars.battery });
        }
    }

    /// Close, sleep and reading: queues the page shown when it moved; returns
    /// true when a push was sent.
    pub(super) fn queue_sync(&mut self, trigger: Trigger) -> bool {
        let (Some(book), Some(page)) = (&self.sync.book, &self.shown) else { return false };
        if !self.page_unsent() {
            return false;
        }
        let job = Job::Push { book: book.clone(), local: local(page), trigger, battery: self.bars.battery };
        self.sync.sent = Some(page.position.clone());
        self.sync.dealt = false;
        self.store.sync().send(job);
        true
    }

    /// The page shown is still to send: it moved since the open or the last
    /// send, or the reader stayed on it over the record that stopped that one.
    fn page_unsent(&self) -> bool {
        let (Some(book), Some(page)) = (&self.sync.book, &self.shown) else { return false };
        self.sync.sent.as_ref() != Some(&page.position) || self.sync.dealt && self.store.sync().stopped(&book.id)
    }

    /// The Kindle woke: a pull goes with the next page shown.
    pub(super) fn sync_on_wake(&mut self) {
        self.sync.woke = true;
        if self.sync.book.is_some() {
            self.sync.pull_due = Some(Trigger::Wake);
        }
    }

    #[cfg(test)]
    pub(crate) fn woke_for_sync(&self) -> bool {
        self.sync.woke
    }

    /// Takes the pull replies: a new position for this open is offered,
    /// the rest (an earlier open's, one already dealt with) dropped.
    pub(super) fn receive_sync(&mut self, cx: &mut EventCx) {
        if self.sync.book.is_none() {
            return;
        }
        for reply in self.store.sync().take_pulls() {
            let Some(book) = &self.sync.book else { return };
            let Reply::Pulled { generation, id, remote, pushed, ours } = reply else { continue };
            if generation != self.bars.opened || id != book.id {
                log::debug!("sync: dropping a reply for an earlier open");
                continue;
            }
            match remote {
                Some(remote) if crate::sync::fresh(&remote, &ours, book.seen.as_ref(), pushed) => {
                    log::info!("sync: the server has a newer position from another device");
                    self.offer_server(remote, pushed, cx);
                }
                _ => {}
            }
        }
    }

    /// A new position the card can't offer waits for the pill, unless a
    /// newer one already does. Undated records can share a number.
    pub(super) fn sync_later(&mut self, remote: Remote, pushed: u64) {
        if self
            .sync
            .pulled
            .as_ref()
            .is_none_or(|(r, _)| r.timestamp < remote.timestamp || r.timestamp == remote.timestamp && *r != remote)
        {
            self.sync.pulled = Some((remote, pushed));
        }
    }

    /// The server's position was offered and dealt with: later pulls and
    /// pushes for this open see it, and the next open reads it from
    /// `books/<id>.json`.
    pub(super) fn record_sync_seen(&mut self, remote: &Remote) {
        let seen = Seen::of(remote);
        self.sync.dealt = true;
        if let Some(book) = &mut self.sync.book {
            book.seen = Some(seen.clone());
            self.store.sync().set_open(book.clone(), self.bars.opened);
        }
        self.sync.pulled.take_if(|(r, _)| r.timestamp <= seen.timestamp);
        self.persistence.save_sync_seen(seen);
    }
}

/// The page shown as a position to send, read now.
fn local(page: &super::Page) -> Local {
    let at = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    Local { position: page.position.clone(), progress: page.progress, at }
}
