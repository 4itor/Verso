//! Offers of a newer position from elsewhere, made on open: KOReader's
//! sidecar (the I/O thread reads it) and progress sync's server (`verso-sync`
//! pulls it, `server_sync` filters it). One offer at a time: when both
//! sources have one, the newer wins and the other isn't recorded, so it can
//! come up on the next open. The book thread finds the page without moving
//! the reader; a position that isn't in the book falls back to its
//! percentage. A position on another page gets a card over the page the book
//! opened at, while the reader is still there; one on the same page
//! (or just behind it, from Readest: `sync::elsewhere`) is recorded
//! silently. Anything other than *Go there* counts as *Stay here*.
//! The reader's side: `koreader_checked`, `offer_server`, `offer_locate`,
//! `offer_located`, `card_visible`, `offer_answer`.
use super::*;
use crate::clock::LocalDateTime;
use crate::document::Position;
use crate::document::thread::LocateRequest;
use crate::geom::Rect;
use crate::gfx::{HAlign, Weight};
use crate::i18n::L10n;
use crate::koreader::{OnOpen, Progress, Seen};
use crate::screens::format::ago;
use crate::store::BookState;
use crate::sync::Remote;
use crate::ui::gesture::Gesture;
use crate::ui::theme::{INK, INK2, PAPER, Theme};
use crate::ui::widget::DrawCx;
use crate::ui::widgets::{Button, ButtonKind};
use std::borrow::Cow;

pub(super) fn lost(l10n: L10n) -> Cow<'static, str> {
    l10n.t("offer-lost")
}

/// Where an offered position comes from.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Source {
    Koreader(Progress),
    /// With our last push's timestamp, as `server_sync::State::pulled`.
    Server(Remote, u64),
}
impl Source {
    /// When it was saved, Unix seconds: the sidecar's modified time, or the
    /// server's timestamp. An undated record's number is far below any time,
    /// so KOReader's position goes first and the server's comes up next open.
    pub fn at(&self) -> u64 {
        match self {
            Source::Koreader(p) => p.modified,
            Source::Server(r, _) => r.timestamp,
        }
    }
    /// [`Self::at`] as the card shows it: None for an undated record.
    fn shown_at(&self) -> Option<LocalDateTime> {
        match self {
            Source::Server(r, _) if r.undated => None,
            _ => LocalDateTime::at(self.at()),
        }
    }
    pub fn position(&self) -> Option<&Position> {
        match self {
            Source::Koreader(p) => Some(&p.position).filter(|p| !p.0.is_empty()),
            Source::Server(r, _) => r.position.as_ref(),
        }
    }
    /// 0–1. KOReader's 0 means missing.
    fn percent(&self) -> Option<f64> {
        match self {
            Source::Koreader(p) => Some(p.percent).filter(|&p| p > 0.0),
            Source::Server(r, _) => r.percent,
        }
    }
    /// The name the card shows.
    pub fn device(&self, l10n: L10n) -> Cow<'_, str> {
        match self {
            Source::Koreader(_) => Cow::Borrowed("KOReader"),
            Source::Server(r, _) => device_name(r, l10n),
        }
    }
    /// For the log, which never names the user's devices.
    fn kind(&self) -> &'static str {
        match self {
            Source::Koreader(_) => "KOReader",
            Source::Server(..) => "server",
        }
    }
}

/// The name a server record's device goes by on the card and the pill.
pub(super) fn device_name(remote: &Remote, l10n: L10n) -> Cow<'_, str> {
    if remote.device.is_empty() { l10n.t("offer-another-device") } else { Cow::Borrowed(&remote.device) }
}

/// The page `percent` (0–1) falls on, with its progress (0–10000).
pub(super) fn page_by_progress(percent: f64, pages: usize) -> (usize, u32) {
    let percent = percent.clamp(0.0, 1.0);
    let page = ((percent * pages as f64) as usize).min(pages.saturating_sub(1));
    (page, (percent * 10000.0).round() as u32)
}

#[derive(Default)]
pub(super) struct Check {
    /// What this open loaded: Verso's position and the KOReader position
    /// last dealt with.
    saved: Position,
    seen: Option<Position>,
    /// The I/O thread is checking the sidecar.
    reading: bool,
    stage: Stage,
    /// The newest offer taken this open: an older one is dropped unrecorded.
    newest: u64,
    /// The first page shown for this open, as (generation, number).
    opened: Option<(u64, usize)>,
    next_id: u64,
}
#[derive(Default)]
enum Stage {
    /// Nothing to offer: nothing was found, or it's dealt with.
    #[default]
    Idle,
    /// A new position, to locate once the book is open.
    Found(Source),
    /// The book thread is finding the position's page.
    Locating(LocateRequest, Source),
    Card(Box<Card>),
}
/// What the book thread's answer means (`Check::located`).
#[derive(Debug, PartialEq)]
pub(super) enum Located {
    /// A stale reply.
    Ignore,
    /// The reader moved on: nothing shown or recorded, so KOReader's
    /// position is offered again on the next open and the server's waits.
    Late(Source),
    /// The same page, or neither the position nor a percentage found one.
    Record(Source),
    /// On another page: show the card. `by_progress`: found by percentage.
    Offer { source: Source, page: usize, page_progress: u32, by_progress: bool, here: (u64, usize) },
}
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Answer {
    Stay,
    Go,
}
impl Check {
    /// `checking`: the KOReader setting is on and the check was sent to the
    /// I/O thread.
    pub fn new(saved: &BookState, checking: bool) -> Self {
        Self {
            saved: saved.position.clone(),
            seen: saved.koreader_seen.as_ref().map(|s| s.position.clone()),
            reading: checking,
            ..Self::default()
        }
    }
    /// Waiting for the I/O or the book thread.
    pub fn busy(&self) -> bool {
        self.reading || matches!(self.stage, Stage::Found(_) | Stage::Locating(..))
    }
    /// The saved position is the KOReader position Verso last dealt with
    /// (imported, or taken from the card).
    pub fn saved_from_koreader(&self) -> bool {
        !self.saved.0.is_empty() && self.seen.as_ref() == Some(&self.saved)
    }
    /// The I/O thread's reply. Returns a position to record at once: one
    /// exactly where Verso opened needs no page lookup.
    pub fn checked(&mut self, result: Result<Option<(OnOpen, Progress)>, String>) -> Option<Seen> {
        if !std::mem::take(&mut self.reading) {
            return None;
        }
        match result {
            Err(e) => log::warn!("KOReader progress: {e}"),
            Ok(Some((OnOpen::Offer, progress))) => {
                self.offer(Source::Koreader(progress));
            }
            Ok(Some((OnOpen::Record, progress))) => {
                // Where Verso is: an older offer from the server is stale.
                self.newest = self.newest.max(progress.modified);
                return Some(progress.seen());
            }
            Ok(Some((OnOpen::Nothing, _)) | None) => {}
        }
        None
    }
    /// A new position to offer. Taken (true) when it is newer than any this
    /// open had; it then replaces the one waiting or shown, unrecorded.
    pub fn offer(&mut self, source: Source) -> bool {
        if source.at() <= self.newest {
            return false;
        }
        self.newest = source.at();
        self.stage = Stage::Found(source);
        true
    }
    /// The offer waiting for its page.
    #[cfg(test)]
    pub fn waiting(&self) -> Option<&Source> {
        match &self.stage {
            Stage::Found(source) | Stage::Locating(_, source) => Some(source),
            _ => None,
        }
    }
    /// The first page shown for this open.
    pub fn shown(&mut self, generation: u64, page: usize) {
        self.opened.get_or_insert((generation, page));
    }
    /// Whether `here`, the page on screen, is still the one the book opened
    /// at (or none was shown yet): only then may a card come up.
    pub fn on_opened_page(&self, here: Option<(u64, usize)>) -> bool {
        self.opened.is_none() || here == self.opened
    }
    /// The book-thread query for a found position, once. A source with only
    /// a percentage has no position to look up.
    pub fn locate(&mut self, generation: u64) -> Option<(LocateRequest, Option<Position>)> {
        if !matches!(self.stage, Stage::Found(_)) {
            return None;
        }
        let Stage::Found(source) = std::mem::take(&mut self.stage) else { unreachable!() };
        let request = self.request(generation);
        let position = source.position().cloned();
        self.stage = Stage::Locating(request, source);
        Some((request, position))
    }
    /// A new book-thread query id, for the card's lookups and the pill's.
    pub fn request(&mut self, generation: u64) -> LocateRequest {
        self.next_id += 1;
        LocateRequest { generation, id: self.next_id }
    }
    /// The layout changed or the open failed before the card: a pending
    /// lookup is dropped (the book thread drops it too) and nothing is
    /// recorded. Returns its source.
    pub fn abandon(&mut self) -> Option<Source> {
        match std::mem::take(&mut self.stage) {
            Stage::Found(source) | Stage::Locating(_, source) => Some(source),
            other => {
                self.stage = other;
                None
            }
        }
    }
    /// The book thread's answer (`found` None: not in the book). `here`
    /// is the page on screen with no turn under way, `generation` the
    /// current layout's and `pages` its page count.
    pub fn located(
        &mut self,
        request: LocateRequest,
        found: Option<(usize, u32)>,
        here: Option<(u64, usize)>,
        generation: u64,
        pages: usize,
    ) -> Located {
        let Stage::Locating(pending, _) = &self.stage else { return Located::Ignore };
        if *pending != request {
            return Located::Ignore;
        }
        let Stage::Locating(_, source) = std::mem::take(&mut self.stage) else { unreachable!() };
        // Still on the page the book opened at, in its layout.
        let Some(here) = here.filter(|&h| request.generation == generation && Some(h) == self.opened) else {
            return Located::Late(source);
        };
        let remote = match &source {
            Source::Server(remote, _) => Some(remote),
            Source::Koreader(_) => None,
        };
        let by_progress = found.is_none();
        match found.or_else(|| source.percent().map(|p| page_by_progress(p, pages))) {
            Some((page, page_progress)) if crate::sync::elsewhere(remote, page, here.1) => {
                Located::Offer { source, page, page_progress, by_progress, here }
            }
            _ => Located::Record(source),
        }
    }
    pub fn show(&mut self, card: Card) {
        self.stage = Stage::Card(Box::new(card));
    }
    pub fn card(&self) -> Option<&Card> {
        if let Stage::Card(card) = &self.stage { Some(card) } else { None }
    }
    pub fn card_mut(&mut self) -> Option<&mut Card> {
        if let Stage::Card(card) = &mut self.stage { Some(card) } else { None }
    }
    /// Closes the card, answered either way.
    pub fn take_card(&mut self) -> Option<Box<Card>> {
        match std::mem::take(&mut self.stage) {
            Stage::Card(card) => Some(card),
            other => {
                self.stage = other;
                None
            }
        }
    }
}

/// The card above the bottom bar: the device, its page and percentage in
/// Verso's layout, how long ago it was saved there, and the two answers.
pub(super) struct Card {
    pub source: Source,
    /// The source's page in layout `here.0`.
    pub page: usize,
    /// Where *Go there* jumps: the source's position, or None when it was
    /// located by its percentage (the page then).
    pub jump: Option<Position>,
    /// The page the card is shown over, as (generation, number).
    pub here: (u64, usize),
    pub title: String,
    pub detail: String,
    stay: Button,
    go: Button,
    rect: Rect,
    /// The current touch started on the card.
    touch: bool,
}
impl Card {
    /// `label` and `percent` are Verso's page number and percentage for
    /// the source's page; `now` the local time.
    /// `by_progress`: the page came from the percentage. The card is
    /// centred in `area`, at its bottom.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        source: Source,
        page: usize,
        label: &str,
        by_progress: bool,
        percent: u32,
        here: (u64, usize),
        now: Option<LocalDateTime>,
        t: &Theme,
        area: Rect,
        l10n: L10n,
    ) -> Self {
        let dev_name = source.device(l10n);
        let device = crate::gfx::isolate_bidi(&dev_name);
        let title = l10n
            .fmt("offer-card-title", &[("device", device.into()), ("page", label.into()), ("percent", percent.into())]);
        let age = now.zip(source.shown_at()).map(|(now, at)| ago(at, now, l10n));
        let ahead = page > here.1;
        let detail = match age {
            Some(age) => l10n.fmt(if ahead { "offer-ahead-at" } else { "offer-behind-at" }, &[("age", age.into())]),
            None => l10n.t(if ahead { "offer-ahead" } else { "offer-behind" }).into_owned(),
        };
        let w = (area.w - 2 * t.margin).min(t.mm(110.0));
        let pad = t.mm(4.0);
        // The title's line has room above its text: a smaller top padding.
        let h = t.mm(3.0) + t.mm(7.0) + t.mm(6.0) + t.mm(3.0) + t.button_h + pad;
        let rect = Rect::new(area.center().x - w / 2, area.bottom() - h, w, h);
        let button_w = ((w - 2 * pad - t.mm(3.0)) / 2).min(t.mm(36.0));
        let y = rect.bottom() - pad - t.button_h;
        let mut go = Button::new(l10n.t("offer-go-there"), ButtonKind::Primary);
        go.place(Rect::new(rect.right() - pad - button_w, y, button_w, t.button_h), t);
        let mut stay = Button::new(l10n.t("offer-stay-here"), ButtonKind::Secondary);
        stay.place(Rect::new(go.rect().x - t.mm(3.0) - button_w, y, button_w, t.button_h), t);
        let jump = if by_progress { None } else { source.position().cloned() };
        Self { source, page, jump, here, title, detail, stay, go, rect, touch: false }
    }
    #[cfg(test)]
    pub fn rect(&self) -> Rect {
        self.rect
    }
    #[cfg(test)]
    pub fn buttons(&self) -> (Rect, Rect) {
        (self.stay.rect(), self.go.rect())
    }
    /// A touch that starts on the card belongs to it (true), and a tap on a
    /// button answers it. Touches elsewhere are the reader's.
    pub fn on_gesture(&mut self, g: &Gesture) -> (bool, Option<Answer>) {
        if let Gesture::Down(p) = *g {
            self.touch = self.rect.contains(p);
        }
        if !self.touch {
            return (false, None);
        }
        if g.ends_touch() {
            self.touch = false;
        }
        let answer = if self.go.on_gesture(g) {
            Some(Answer::Go)
        } else if self.stay.on_gesture(g) {
            Some(Answer::Stay)
        } else {
            None
        };
        (true, answer)
    }
    pub fn draw(&self, cx: &mut DrawCx) {
        let t = cx.theme;
        let (r, radius) = (self.rect, t.mm(2.2) as f32);
        cx.canvas.fill_rounded_rect(r.moved(t.mm(1.0), t.mm(1.0)), radius, cx.shadow_gray());
        cx.canvas.fill_rounded_rect(r, radius, PAPER);
        cx.canvas.stroke_rounded_rect(r, radius, t.border as f32, INK);
        let inner = Rect { y: r.y + t.mm(3.0), ..r.inset(t.mm(4.0)) };
        cx.line(
            &self.title,
            t.body.weight(Weight::SemiBold),
            Rect::new(inner.x, inner.y, inner.w, t.mm(7.0)),
            HAlign::Left,
        );
        cx.line(
            &self.detail,
            t.small.gray(INK2),
            Rect::new(inner.x, inner.y + t.mm(7.0), inner.w, t.mm(6.0)),
            HAlign::Left,
        );
        self.stay.draw(cx);
        self.go.draw(cx);
    }
}

impl Reader {
    /// The I/O thread's KOReader check arrived.
    pub(super) fn koreader_checked(
        &mut self,
        result: Result<Option<(crate::koreader::OnOpen, crate::koreader::Progress)>, String>,
        cx: &mut EventCx,
    ) {
        let had_card = self.offer.card().is_some();
        if let Some(seen) = self.offer.checked(result) {
            self.persistence.save_seen(seen);
        }
        self.offer_changed(had_card, cx);
    }
    /// A new position from the server (rules 1–3 hold): offered while the
    /// reader is still on the page it opened at, and not after a wake;
    /// otherwise it waits for the pill.
    pub(super) fn offer_server(&mut self, remote: Remote, pushed: u64, cx: &mut EventCx) {
        let here = self.shown.as_ref().map(|p| (p.generation, p.number));
        if self.sync.woke || !self.offer.on_opened_page(here) {
            self.sync_later(remote, pushed);
            self.pill_locate(cx);
            return;
        }
        let had_card = self.offer.card().is_some();
        if self.offer.offer(offer::Source::Server(remote, pushed)) {
            self.offer_changed(had_card, cx);
        }
    }
    /// A newer offer may have replaced the card; locate it.
    fn offer_changed(&mut self, had_card: bool, cx: &mut EventCx) {
        if had_card && self.offer.card().is_none() {
            cx.redraw();
        }
        self.offer_locate(cx);
    }
    /// Asks the book thread for a found position's page, once the book is
    /// open. Only in the layout it opened with: after a relayout the offer
    /// is dropped (KOReader's comes up on the next open, the server's waits).
    pub(super) fn offer_locate(&mut self, cx: &mut EventCx) {
        if self.cache.generation != self.bars.opened {
            let dropped = self.offer.abandon();
            self.offer_dropped(dropped);
        } else if self.pages > 0
            && let Some((request, position)) = self.offer.locate(self.cache.generation)
        {
            match position {
                Some(position) => self.worker.send(Command::Locate { request, position }),
                // A percentage alone needs no lookup.
                None => self.offer_located(request, None, cx),
            }
        }
    }
    pub(super) fn offer_located(&mut self, request: LocateRequest, found: Option<(usize, u32)>, cx: &mut EventCx) {
        // The page on screen, unless a turn is under way.
        let here = (self.shown.as_ref())
            .filter(|p| self.is_target(p) && !self.pending_turn && !self.turn_pending)
            .map(|p| (p.generation, p.number));
        match self.offer.located(request, found, here, self.cache.generation, self.pages) {
            offer::Located::Ignore => {}
            offer::Located::Late(source) => {
                self.offer_dropped(Some(source));
                self.pill_locate(cx);
            }
            offer::Located::Record(source) => self.offer_record(source),
            offer::Located::Offer { source, page, page_progress, by_progress, here } => {
                let t = cx.theme;
                // Main progress and page numbers, as the bars would show there.
                let hidden = &self.bars.hidden;
                let main = self.bars.main_progress(page_progress, None);
                let percent = reader::bars::book_percent(page, hidden.last_main_page(self.pages), main);
                let label = hidden.point_label(page);
                let now = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .ok()
                    .and_then(|d| crate::clock::LocalDateTime::at(d.as_secs()));
                let geometry = self.settings.page_layout.geometry(self.screen.w, self.screen.h, t.dpi);
                // Above the bottom bar, or over the bottom margin.
                let bottom = geometry.bottom_bar.map_or(self.screen.bottom() - t.mm(3.0), |b| b.y - t.mm(1.5));
                let area = Rect { h: bottom - self.screen.y, ..self.screen };
                log::info!("{} position offered: p. {} of {}", source.kind(), page + 1, self.pages);
                let card = offer::Card::new(source, page, &label, by_progress, percent, here, now, t, area, cx.l10n);
                self.offer.show(card);
                cx.redraw();
            }
        }
    }
    /// An offer the reader moved on from: the server's waits for the pill.
    pub(super) fn offer_dropped(&mut self, source: Option<offer::Source>) {
        if let Some(offer::Source::Server(remote, pushed)) = source {
            self.sync_later(remote, pushed);
        }
    }
    /// Records an offer as dealt with, through the position writer.
    fn offer_record(&mut self, source: offer::Source) {
        match source {
            offer::Source::Koreader(progress) => self.persistence.save_seen(progress.seen()),
            offer::Source::Server(remote, _) => self.record_sync_seen(&remote),
        }
    }
    /// The card shows over the page it was offered on, with nothing else
    /// over it.
    pub(super) fn card_visible(&self) -> bool {
        let Some(card) = self.offer.card() else { return false };
        matches!(self.overlay, Overlay::None)
            && self.selection.selected.is_none()
            && !self.selection.extending
            && self.search_bar.is_none()
            && !self.layout.busy()
            && self.shown.as_ref().is_some_and(|p| (p.generation, p.number) == card.here)
    }
    /// Closes the card: *Go there* jumps, with the way back offered;
    /// anything else is *Stay here*. Either way the position is recorded as
    /// dealt with.
    pub(super) fn offer_answer(&mut self, answer: offer::Answer, cx: Option<&mut EventCx>) {
        let Some(card) = self.offer.take_card() else { return };
        let offer::Card { source, page, jump, here, .. } = *card;
        self.offer_record(source);
        let Some(cx) = cx else { return };
        if answer == offer::Answer::Go {
            let same_layout = here.0 == self.cache.generation;
            match jump {
                Some(position) => self.jump_away(same_layout.then_some(page), position, cx),
                None if same_layout => self.jump_away_to_page(page, cx),
                None => {}
            }
        }
        cx.redraw();
    }
}

/// The card over a full screen, for `screens/fit_tests.rs`.
#[cfg(test)]
pub(super) fn fit_samples(t: &Theme, screen: Rect, l10n: L10n) -> Vec<crate::ui::fit::Parts> {
    let progress = Progress {
        position: Position("/k".into()),
        percent: 0.62,
        status: crate::koreader::Status::Reading,
        modified: 100,
        status_day: None,
    };
    let card = Card::new(Source::Koreader(progress), 213, "214", false, 62, (1, 4), None, t, screen, l10n);
    let (stay, go) = card.buttons();
    vec![crate::ui::fit::Parts::new("Card", card.rect(), [stay, go])]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::koreader::Status;

    fn progress(position: &str) -> Progress {
        Progress {
            position: Position(position.into()),
            percent: 0.6,
            status: Status::Reading,
            modified: 100,
            status_day: None,
        }
    }
    fn koreader(position: &str) -> Source {
        Source::Koreader(progress(position))
    }
    fn server(device_id: &str) -> Source {
        Source::Server(
            Remote {
                position: Some(Position("/s".into())),
                percent: Some(0.6),
                device: if device_id == "readest" { "Readest" } else { "Phone" }.into(),
                device_id: device_id.into(),
                timestamp: 100,
                ..Default::default()
            },
            0,
        )
    }

    #[test]
    fn a_found_position_is_located_once_and_answered_by_page() {
        let mut check = Check::new(&BookState::default(), true);
        assert!(check.busy());
        assert_eq!(check.checked(Ok(Some((OnOpen::Offer, progress("/k"))))), None);
        assert!(check.busy(), "waiting for the book to open");
        check.shown(1, 0);
        check.shown(1, 1);
        let (request, position) = check.locate(1).unwrap();
        assert_eq!(position.unwrap().0, "/k");
        assert!(check.locate(1).is_none(), "asked once");
        // Another request's reply is ignored; this one's offers the card.
        let other = LocateRequest { id: request.id + 1, ..request };
        assert_eq!(check.located(other, Some((9, 6000)), Some((1, 0)), 1, 20), Located::Ignore);
        assert!(matches!(
            check.located(request, Some((9, 6000)), Some((1, 0)), 1, 20),
            Located::Offer { page: 9, page_progress: 6000, by_progress: false, here: (1, 0), .. }
        ));
        assert!(!check.busy());
        // The same page, by position or by percentage: recorded. Not in the
        // book: by percentage. Moved, or relaid out: late.
        let mut no_percent = progress("/k");
        no_percent.percent = 0.0;
        for (source, found, here, generation, expected) in [
            (koreader("/k"), Some((0, 0)), Some((1, 0)), 1, Located::Record(koreader("/k"))),
            (koreader("/k"), None, Some((1, 12)), 1, Located::Record(koreader("/k"))),
            (
                Source::Koreader(no_percent.clone()),
                None,
                Some((1, 0)),
                1,
                Located::Record(Source::Koreader(no_percent)),
            ),
            (
                koreader("/k"),
                None,
                Some((1, 0)),
                1,
                Located::Offer {
                    source: koreader("/k"),
                    page: 12,
                    page_progress: 6000,
                    by_progress: true,
                    here: (1, 0),
                },
            ),
            (koreader("/k"), Some((9, 0)), Some((1, 1)), 1, Located::Late(koreader("/k"))),
            (koreader("/k"), Some((9, 0)), None, 1, Located::Late(koreader("/k"))),
            (koreader("/k"), Some((9, 0)), Some((1, 0)), 2, Located::Late(koreader("/k"))),
            // Readest's page a little behind is recorded; further behind,
            // ahead, and other devices are offered.
            (server("readest"), Some((9, 4500)), Some((1, 12)), 1, Located::Record(server("readest"))),
            (
                server("readest"),
                Some((8, 4500)),
                Some((1, 12)),
                1,
                Located::Offer {
                    source: server("readest"),
                    page: 8,
                    page_progress: 4500,
                    by_progress: false,
                    here: (1, 12),
                },
            ),
            (
                server("readest"),
                Some((13, 4500)),
                Some((1, 12)),
                1,
                Located::Offer {
                    source: server("readest"),
                    page: 13,
                    page_progress: 4500,
                    by_progress: false,
                    here: (1, 12),
                },
            ),
            (
                server("PHONE"),
                Some((9, 4500)),
                Some((1, 12)),
                1,
                Located::Offer {
                    source: server("PHONE"),
                    page: 9,
                    page_progress: 4500,
                    by_progress: false,
                    here: (1, 12),
                },
            ),
        ] {
            let mut check = Check::default();
            assert!(check.offer(source));
            let opened = here.filter(|h| h.1 == 12).unwrap_or((1, 0));
            check.shown(opened.0, opened.1);
            let (request, _) = check.locate(1).unwrap();
            assert_eq!(check.located(request, found, here, generation, 20), expected);
            assert!(!check.busy());
        }
    }

    #[test]
    fn replies_that_need_no_card() {
        // Exactly where Verso opened: recorded without a lookup.
        let mut check = Check::new(&BookState::default(), true);
        assert_eq!(check.checked(Ok(Some((OnOpen::Record, progress("/v"))))), Some(progress("/v").seen()));
        assert!(!check.busy() && check.locate(1).is_none());
        // Nothing, or an unreadable sidecar.
        for result in [Ok(None), Err("bad".to_string())] {
            let mut check = Check::new(&BookState::default(), true);
            assert_eq!(check.checked(result), None);
            assert!(!check.busy());
        }
        // Off: nothing is waited for, and a stray reply changes nothing.
        let mut check = Check::new(&BookState::default(), false);
        assert!(!check.busy());
        assert_eq!(check.checked(Ok(Some((OnOpen::Record, progress("/v"))))), None);
        // A relayout before the lookup drops it.
        let mut check = Check::new(&BookState::default(), true);
        check.checked(Ok(Some((OnOpen::Offer, progress("/k")))));
        assert_eq!(check.abandon(), Some(koreader("/k")));
        assert!(!check.busy() && check.locate(1).is_none());
    }

    #[test]
    fn the_saved_position_is_from_koreader_when_it_was_the_one_seen() {
        let mut state = BookState { position: Position("/k".into()), ..Default::default() };
        assert!(!Check::new(&state, false).saved_from_koreader());
        state.koreader_seen = Some(progress("/k").seen());
        assert!(Check::new(&state, false).saved_from_koreader());
        state.position = Position("/v".into());
        assert!(!Check::new(&state, false).saved_from_koreader());
        assert!(!Check::new(&BookState::default(), false).saved_from_koreader());
    }

    #[test]
    fn the_card_says_where_and_when() {
        let t = Theme::for_dpi(300);
        let screen = Rect::new(0, 0, 1272, 1696);
        let at = |day| LocalDateTime::at(100).map(|d| LocalDateTime { day, ..d });
        let now = at(LocalDateTime::at(100).unwrap().day + 3);
        let area = Rect { h: 1600, ..screen };
        let l10n = L10n::default();
        let card = Card::new(koreader("/k"), 213, "214", false, 62, (1, 4), now, &t, area, l10n);
        assert_eq!(card.title, "KOReader: p. 214 · 62%");
        assert_eq!(card.detail, "3 days ago · ahead of this page");
        assert_eq!(card.rect().bottom(), 1600);
        let (stay, go) = card.buttons();
        assert!(card.rect().contains(stay.center()) && card.rect().contains(go.center()) && stay.right() < go.x);
        let card = Card::new(koreader("/k"), 2, "3", false, 1, (1, 4), None, &t, area, l10n);
        assert_eq!(card.detail, "Behind this page");
        // A server's record names its device, or says it has none.
        let mut remote = Remote {
            position: None,
            percent: Some(0.62),
            device: "Phone".into(),
            device_id: "P".into(),
            timestamp: 100,
            ..Default::default()
        };
        let card = Card::new(Source::Server(remote.clone(), 0), 213, "214", true, 62, (1, 4), None, &t, area, l10n);
        assert_eq!((card.title.as_str(), card.jump.as_ref()), ("Phone: p. 214 · 62%", None));
        remote.device.clear();
        let card = Card::new(Source::Server(remote.clone(), 0), 213, "214", true, 62, (1, 4), now, &t, area, l10n);
        assert_eq!(card.title, "Another device: p. 214 · 62%");
        assert_eq!(card.detail, "3 days ago · ahead of this page");
        // Komga's record has no time to show.
        remote.undated = true;
        let card = Card::new(Source::Server(remote, 0), 213, "214", true, 62, (1, 4), now, &t, area, l10n);
        assert_eq!(card.detail, "Ahead of this page");
    }
}
