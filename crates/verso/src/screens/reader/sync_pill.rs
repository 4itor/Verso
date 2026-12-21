//! The pill for a server position the card couldn't offer: one that
//! arrived after the reader turned from the page the book opened at, or
//! after a wake (`server_sync::State::pulled`). Once the book thread finds
//! its page in the current layout, "Phone: p. 214 · Go there" shows over the
//! bottom margin like the back pill (above it when both show), drawn over
//! the page on screen so `FrameDiff` gives it, and its removal, a `Ui`
//! update. Its state lives in `server_sync::State`. A tap jumps there with the way back; its ×, or the next page shown
//! after it was drawn, dismisses it. All record `sync_seen` through the position
//! writer. A relayout finds the page again; a position on the page shown is
//! recorded silently, like the card's. The reader's side: `pill_locate`,
//! `pill_located`, `pill_shown`, `pill_visible`, `pill_label`,
//! `draw_pill`, `pill_gesture`.
use super::*;
use crate::document::thread::LocateRequest;
use crate::sync::Remote;

/// A server position found in a layout, waiting to be taken or dismissed.
#[derive(Debug)]
pub(super) struct Pill {
    pub remote: Remote,
    /// Its page in layout `generation`.
    pub page: usize,
    pub generation: u64,
    /// Where the tap jumps: the position, or None when it was found by its
    /// percentage (the page then).
    pub jump: Option<Position>,
    /// The page it was first drawn over, as (generation, number): showing
    /// another one dismisses it.
    pub over: Option<(u64, usize)>,
}

impl Reader {
    /// Asks the book thread for the waiting position's page, once per
    /// remote and layout. A percentage alone needs no lookup.
    pub(super) fn pill_locate(&mut self, cx: &mut EventCx) {
        let Some((remote, _)) = &self.sync.pulled else { return };
        let generation = self.cache.generation;
        let pill = &self.sync.pill;
        if pill.as_ref().is_some_and(|p| p.remote == *remote && p.generation == generation)
            || (self.sync.lookup.as_ref()).is_some_and(|(r, l)| *l == *remote && r.generation == generation)
            || self.layout.busy()
            || self.pages == 0
            || self.shown.is_none()
        {
            return;
        }
        let remote = remote.clone();
        let request = self.offer.request(generation);
        let position = remote.position.clone();
        self.sync.lookup = Some((request, remote));
        match position {
            Some(position) => self.worker.send(Command::Locate { request, position }),
            None => self.pill_located(request, None, cx),
        }
    }
    /// Whether a book-thread answer is the pill's.
    pub(super) fn pill_lookup(&self, request: LocateRequest) -> bool {
        self.sync.lookup.as_ref().is_some_and(|(r, _)| *r == request)
    }
    /// The book thread's answer (`found` None: not in the book): the pill,
    /// unless the position falls on the page shown or nowhere.
    pub(super) fn pill_located(&mut self, request: LocateRequest, found: Option<(usize, u32)>, cx: &mut EventCx) {
        let Some((_, remote)) = self.sync.lookup.take_if(|(r, _)| *r == request) else { return };
        let waiting = self.sync.pulled.as_ref().is_some_and(|(r, _)| *r == remote);
        if !waiting || request.generation != self.cache.generation {
            return;
        }
        let here = (self.shown.as_ref()).filter(|p| p.generation == request.generation).map(|p| p.number);
        let page = found.map(|(page, _)| page).or_else(|| {
            let percent = remote.percent?;
            Some(offer::page_by_progress(percent, self.pages).0)
        });
        match page {
            Some(page) if here.is_none_or(|here| crate::sync::elsewhere(Some(&remote), page, here)) => {
                log::info!("server position waiting in the pill: p. {} of {}", page + 1, self.pages);
                let jump = found.and(remote.position.clone());
                self.sync.pill = Some(Pill { remote, page, generation: request.generation, jump, over: None });
                cx.redraw();
            }
            _ => {
                self.sync.pill = None;
                self.record_sync_seen(&remote);
            }
        }
    }
    /// A page reached the reader: one other than the page the pill was
    /// drawn over dismisses it, and a relayout finds its page again.
    pub(super) fn pill_shown(&mut self, cx: &mut EventCx) {
        let Some(page) = &self.shown else { return };
        let here = (page.generation, page.number);
        if let Some(pill) = &self.sync.pill {
            if pill.generation != page.generation {
                self.sync.pill = None;
            } else if pill.over.is_some_and(|over| over != here) || pill.over.is_none() && pill.page == here.1 {
                // Turned on, or reached its page another way.
                let Some(pill) = self.sync.pill.take() else { return };
                self.record_sync_seen(&pill.remote);
            }
        }
        self.pill_locate(cx);
    }
    /// The pill shows over a bare page in its layout, other than its own.
    pub(super) fn pill_visible(&self) -> bool {
        let Some(pill) = &self.sync.pill else { return false };
        matches!(self.overlay, Overlay::None)
            && !self.selection.extending
            && self.selection.selected.is_none()
            && self.search_bar.is_none()
            && !self.layout.busy()
            && pill.generation == self.cache.generation
            && !self.card_visible()
            && self.shown.as_ref().is_some_and(|p| {
                let here = (p.generation, p.number);
                p.generation == pill.generation && p.number != pill.page && pill.over.is_none_or(|o| o == here)
            })
    }
    pub(super) fn pill_label(&self) -> String {
        let Some(pill) = &self.sync.pill else { return String::new() };
        let l10n = self.store.l10n();
        let dev_name = offer::device_name(&pill.remote, l10n);
        let device = crate::gfx::isolate_bidi(&dev_name);
        l10n.fmt("sync-pill-go-there", &[("device", device.into()), ("page", (pill.page + 1).into())])
    }
    /// Draws the pill above `bottom`, and remembers the page under it.
    pub(super) fn draw_pill(&mut self, cx: &mut DrawCx, bottom: i32) {
        self.sync.rect = Rect::default();
        if !self.pill_visible() {
            return;
        }
        let pill = Toast { text: self.pill_label(), icon: None, until: Instant::now() };
        self.sync.rect = pill.draw_closable(cx, bottom);
        let here = self.shown.as_ref().map(|p| (p.generation, p.number));
        if let Some(pill) = &mut self.sync.pill {
            pill.over = pill.over.or(here);
        }
    }
    /// Touches that start on the pill are its own (true); a tap jumps to
    /// its page with the way back, or dismisses it on the ×.
    pub(super) fn pill_gesture(&mut self, g: &Gesture, cx: &mut EventCx) -> bool {
        if let Gesture::Down(p) = *g {
            self.sync.touch = self.pill_visible() && self.sync.rect.contains(p);
        }
        if !self.sync.touch {
            return false;
        }
        if g.ends_touch() {
            self.sync.touch = false;
            if let Gesture::Tap(p) = *g
                && let Some(pill) = self.sync.pill.take()
            {
                if Toast::close_part(self.sync.rect, cx.theme).contains(p) {
                    self.record_sync_seen(&pill.remote);
                    cx.redraw();
                    return true;
                }
                if self.pending_turn {
                    self.commit_turn(cx);
                }
                self.record_sync_seen(&pill.remote);
                match pill.jump {
                    Some(position) => self.jump_away(Some(pill.page), position, cx),
                    None => self.jump_away_to_page(pill.page, cx),
                }
                cx.redraw();
            }
        }
        true
    }
}
