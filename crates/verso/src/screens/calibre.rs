//! The Calibre screen: Verso as a calibre wireless device. The connection
//! (`calibre::connection`, on `verso-calibre`) runs only while this screen
//! is open: Done or Disconnect, sleep and an exit stop it. The screen shows
//! the connection's [`Status`], redrawn when its revision changes, and what
//! calibre sent. Books land through the library worker, which this screen
//! keeps running (covers paused) so Books sees them arrive.

use crate::calibre::connection::{Connection, Failure, Phase, Platform, Status};
use crate::calibre::library::LibraryDevice;
use crate::calibre::session::End;
use crate::geom::Rect;
use crate::gfx::{HAlign, Icon};
use crate::i18n::L10n;
use crate::library::worker::{CoverPause, Worker as LibraryWorker};
use crate::platform::Waker;
use crate::screens::{Action, EventCx, Screen};
use crate::store::Store;
use crate::ui::gesture::Gesture;
use crate::ui::theme::{INK, INK2, LINE};
use crate::ui::widget::DrawCx;
use crate::ui::widgets::{Button, ButtonKind, TopBar};

/// Builds the connection's platform for each start.
type MakePlatform = Box<dyn Fn(&Store) -> Platform>;

pub struct CalibreScreen {
    top: TopBar,
    store: Store,
    waker: Waker,
    l10n: L10n,
    make_platform: MakePlatform,
    /// None once stopped (sleep, Done) or for a forced capture.
    connection: Option<Connection>,
    /// Keeps the library worker running for `LibraryDevice`, which adds
    /// books through it.
    _library: LibraryWorker,
    cover_pause: Option<CoverPause>,
    status: Status,
    /// The connection was stopped by sleep.
    slept: bool,
    /// A status forced for a simulator capture: nothing runs.
    forced: bool,
    /// The state and Try again; the left column in landscape.
    info: Rect,
    /// What calibre sent; below in portrait, the right column in landscape.
    list: Rect,
    done: Button,
    again: Button,
}

impl CalibreScreen {
    pub fn new(t: &crate::ui::theme::Theme, screen: Rect, store: Store, waker: Waker) -> Self {
        let forced = simulated();
        Self::with_platform(t, screen, store, waker, Box::new(Platform::current), forced)
    }

    pub(crate) fn with_platform(
        t: &crate::ui::theme::Theme,
        screen: Rect,
        store: Store,
        waker: Waker,
        make_platform: MakePlatform,
        forced: Option<Status>,
    ) -> Self {
        let l10n = store.l10n();
        let mut top = TopBar::new(l10n.t("calibre-title"), true);
        top.place(screen, t);
        let content = screen.split_top(t.top_bar).1.inset(t.margin);
        let bottom = content.bottom() - t.button_h;
        let (info, list, done_rect) = if screen.w > screen.h {
            let gap = t.mm(10.0);
            let info_w = (content.w - gap) * 58 / 100;
            let w = content.w - gap - info_w;
            let right = content.right() - w;
            (
                Rect::new(content.x, content.y, info_w, content.h),
                Rect::new(right, content.y + t.mm(4.0), w, bottom - t.mm(4.0) - content.y - t.mm(4.0)),
                Rect::new(right, bottom, w, t.button_h),
            )
        } else {
            let w = content.w.min(t.mm(110.0));
            let x = content.x + (content.w - w) / 2;
            let info_h = t.mm(58.0).min(bottom - content.y);
            let list_y = content.y + info_h;
            (
                Rect::new(x, content.y, w, info_h),
                Rect::new(x, list_y, w, bottom - t.mm(2.0) - list_y),
                Rect::new(x, bottom, w, t.button_h),
            )
        };
        let mut done = Button::new(l10n.t("action-done"), ButtonKind::Secondary);
        done.place(done_rect, t);
        let mut again = Button::new(l10n.t("common-try-again"), ButtonKind::Primary);
        let again_w = t.mm(45.0).min(info.w);
        again.place(Rect::new(info.x + (info.w - again_w) / 2, info.y + t.mm(44.0), again_w, t.button_h), t);
        let library = store.library_worker(waker.clone());
        let cover_pause = Some(library.pause_covers());
        let mut this = Self {
            top,
            store,
            waker,
            l10n,
            make_platform,
            connection: None,
            _library: library,
            cover_pause,
            status: Status::default(),
            slept: false,
            forced: forced.is_some(),
            info,
            list,
            done,
            again,
        };
        match forced {
            Some(status) => this.status = status,
            None => this.connect(),
        }
        this.sync();
        this
    }

    /// Starts a new connection, stopping any before it.
    fn connect(&mut self) {
        self.connection = None;
        self.slept = false;
        let store = self.store.clone();
        let connection = Connection::start(
            (self.make_platform)(&self.store),
            self.store.settings().calibre.address,
            move |events| LibraryDevice::new(store.clone(), events),
            self.waker.clone(),
        );
        self.status = connection.status();
        self.connection = Some(connection);
    }

    /// Stops the connection and resumes cover work.
    fn finish(&mut self) {
        if let Some(connection) = self.connection.take() {
            connection.stop();
        }
        self.cover_pause = None;
    }

    /// Reads the connection again; true if anything changed.
    fn refresh(&mut self) -> bool {
        let Some(connection) = &self.connection else { return false };
        let status = connection.status();
        if status == self.status {
            return false;
        }
        self.status = status;
        self.sync();
        true
    }

    fn sync(&mut self) {
        let key =
            if self.status.phase == Phase::Connected && !self.slept { "calibre-disconnect" } else { "action-done" };
        self.done.label = self.l10n.t(key).into_owned();
    }

    fn has_again(&self) -> bool {
        has_again(&self.status, self.slept)
    }

    /// Try again: a fresh connection where the old one has ended (sleep, or
    /// Wi-Fi that didn't come on), otherwise the same one again.
    fn try_again(&mut self) {
        if self.forced {
            return;
        }
        match &self.connection {
            Some(connection) if !self.slept && self.status.phase != Phase::Failed(Failure::Wifi) => connection.retry(),
            _ => self.connect(),
        }
        self.refresh();
    }

    fn draw_message(&self, cx: &mut DrawCx) {
        let t = cx.theme;
        let b = self.info;
        let typed = !self.store.settings().calibre.address.trim().is_empty();
        let (heading, note) = message(&self.status, self.slept, typed, cx.l10n);
        cx.line(&heading, t.heading, Rect::new(b.x, b.y + t.mm(14.0), b.w, t.mm(10.0)), HAlign::Center);
        cx.paragraph(&note, t.body.gray(INK2), Rect::new(b.x, b.y + t.mm(25.0), b.w, t.mm(16.0)), HAlign::Center);
        if self.has_again() {
            self.again.draw(cx);
        }
    }

    fn draw_activity(&self, cx: &mut DrawCx) {
        let t = cx.theme;
        let l10n = cx.l10n;
        let l = self.list;
        cx.hline(l.y, l.x, l.right(), t.hairline, LINE);
        cx.section_label(&l10n.t("calibre-received-label"), Rect::new(l.x, l.y + t.mm(3.0), l.w, t.mm(8.0)));
        let mut y = l.y + t.mm(10.0);
        let lines = activity(&self.status, l10n);
        if lines.is_empty() {
            let rect = Rect::new(l.x, y, l.w, t.mm(12.0));
            cx.paragraph(&l10n.t("calibre-received-empty"), t.small.gray(INK2), rect, HAlign::Left);
            return;
        }
        let icon_w = t.icon_small + t.mm(2.0);
        for line in lines {
            let h = t.mm(if line.note.is_some() { 12.0 } else { 8.0 });
            if y + h > l.bottom() {
                break;
            }
            let row = Rect::new(l.x, y, l.w, t.mm(8.0));
            if let Some(icon) = line.icon {
                cx.icon(icon, Rect { w: t.icon_small, ..row }, t.icon_small, INK);
            }
            let value_w = if line.value.is_empty() { 0 } else { (row.w / 3).min(t.mm(32.0)) };
            let label_rect = Rect::new(row.x + icon_w, row.y, row.w - icon_w - value_w - t.mm(2.0), row.h);
            cx.line(&line.label, t.body, label_rect, HAlign::Left);
            if !line.value.is_empty() {
                let value_rect = Rect::new(row.right() - value_w, row.y, value_w, row.h);
                cx.line(&line.value, t.small.gray(INK2), value_rect, HAlign::Right);
            }
            if let Some(note) = &line.note {
                let rect = Rect::new(row.x + icon_w, row.bottom() - t.mm(1.5), row.w - icon_w, t.mm(5.0));
                cx.line(note, t.small.gray(INK2), rect, HAlign::Left);
            }
            y += h;
        }
    }

    /// What shows pressed: the back arrow, Done and Try again.
    fn visual_state(&self) -> (bool, bool, bool) {
        (self.top.is_pressed(), self.done.is_pressed(), self.again.is_pressed())
    }
}

/// Try again is offered once the connection has stopped.
fn has_again(status: &Status, slept: bool) -> bool {
    slept || matches!(status.phase, Phase::NotFound | Phase::Failed(_) | Phase::Ended(_))
}

/// The heading and the note under it. `typed` is whether Settings holds
/// calibre's address.
fn message(status: &Status, slept: bool, typed: bool, l10n: L10n) -> (String, String) {
    let device = crate::platform::device_name();
    let t = |key: &str| l10n.t(key).into_owned();
    let host = status.host.as_deref().unwrap_or("calibre");
    if slept {
        return (t("calibre-slept-title"), l10n.fmt("calibre-slept-note", &[("device", device.into())]));
    }
    match &status.phase {
        Phase::Starting => {
            (t("transfer-starting-title"), l10n.fmt("transfer-saved-networks", &[("device", device.into())]))
        }
        Phase::Searching => (t("calibre-searching-title"), t("calibre-start-note")),
        Phase::Connecting => (l10n.fmt("calibre-connecting-title", &[("host", host.into())]), t("calibre-start-note")),
        Phase::Connected => {
            let library = status.library.as_deref().unwrap_or("calibre");
            (
                l10n.fmt("calibre-connected-title", &[("library", library.into())]),
                l10n.fmt("calibre-connected-note", &[("host", host.into())]),
            )
        }
        Phase::NotFound => (t("calibre-not-found-title"), t("calibre-not-found-note")),
        Phase::Failed(Failure::Wifi) => {
            (t("transfer-failed-wifi-title"), l10n.fmt("transfer-failed-wifi-note", &[("device", device.into())]))
        }
        Phase::Failed(Failure::Address) => (t("calibre-failed-address-title"), t("calibre-failed-address-note")),
        Phase::Failed(Failure::Connect) => (
            l10n.fmt("calibre-failed-connect-title", &[("host", host.into())]),
            t(if typed { "calibre-failed-connect-typed-note" } else { "calibre-failed-connect-note" }),
        ),
        Phase::Failed(Failure::Library(why)) => (t("calibre-failed-library-title"), why.clone()),
        Phase::Failed(Failure::Lost) => (t("calibre-failed-lost-title"), t("calibre-failed-lost-note")),
        Phase::Ended(End::Ejected | End::Closed) => (t("calibre-ended-title"), t("calibre-ended-note")),
        Phase::Ended(End::WrongPassword) => (t("calibre-wrong-password-title"), t("calibre-wrong-password-note")),
        Phase::Ended(End::Busy(other)) => {
            let other = if other.trim().is_empty() { t("calibre-busy-another") } else { other.clone() };
            (t("calibre-busy-title"), l10n.fmt("calibre-busy-note", &[("device", other.into())]))
        }
    }
}

/// One line of what calibre sent.
#[derive(Debug, PartialEq)]
struct Line {
    icon: Option<Icon>,
    label: String,
    value: String,
    /// A second, gray line: why a book was refused.
    note: Option<String>,
}

/// What calibre sent this time: the book arriving, the counts, calibre's
/// message, and refused books with why (last: the part that can run long).
fn activity(status: &Status, l10n: L10n) -> Vec<Line> {
    let mut lines = Vec::new();
    let line = |icon, label: String, value: String, note| Line { icon, label, value, note };
    if let Some((title, this, total)) = &status.receiving {
        let value = l10n.fmt("calibre-receiving-count", &[("this", (*this).into()), ("total", (*total).into())]);
        lines.push(line(None, l10n.fmt("calibre-receiving", &[("title", title.as_str().into())]), value, None));
    }
    if status.received > 0 {
        lines.push(line(Some(Icon::Check), l10n.count("calibre-received", status.received), String::new(), None));
    }
    if status.deleted > 0 {
        lines.push(line(Some(Icon::Trash), l10n.count("calibre-deleted", status.deleted), String::new(), None));
    }
    if let Some(message) = &status.message {
        lines.push(line(Some(Icon::Info), message.clone(), String::new(), None));
    }
    for (title, why) in &status.failed {
        lines.push(line(
            Some(Icon::Close),
            title.clone(),
            l10n.t("calibre-not-received").into_owned(),
            Some(why.clone()),
        ));
    }
    lines
}

/// VERSO_SIM_CALIBRE shows a state without connecting, for captures:
/// `phase=searching|connecting|connected|not-found|no-wifi|address|connect|library|lost|ended|password|busy`,
/// and `activity` fills the list.
#[cfg(not(any(feature = "kindle", feature = "kobo")))]
fn simulated() -> Option<Status> {
    let options = std::env::var("VERSO_SIM_CALIBRE").ok()?;
    let has = |name: &str| options.split(',').any(|o| o.trim() == name);
    let phase = options.split(',').find_map(|o| o.trim().strip_prefix("phase="))?;
    let phase = match phase {
        "starting" => Phase::Starting,
        "searching" => Phase::Searching,
        "connecting" => Phase::Connecting,
        "connected" => Phase::Connected,
        "not-found" => Phase::NotFound,
        "no-wifi" => Phase::Failed(Failure::Wifi),
        "address" => Phase::Failed(Failure::Address),
        "connect" => Phase::Failed(Failure::Connect),
        "library" => Phase::Failed(Failure::Library("Add a library folder first.".into())),
        "lost" => Phase::Failed(Failure::Lost),
        "ended" => Phase::Ended(End::Ejected),
        "password" => Phase::Ended(End::WrongPassword),
        "busy" => Phase::Ended(End::Busy("Kobo Libra".into())),
        _ => return None,
    };
    let mut status =
        Status { phase, host: Some("Laptop".into()), library: Some("Calibre Library".into()), ..Default::default() };
    if has("activity") {
        status.receiving = Some(("The Left Hand of Darkness".into(), 4, 5));
        status.received = 3;
        status.deleted = 1;
        status.failed = vec![("Dune".into(), "Verso doesn't open CBZ books.".into())];
        status.message = Some("Some books were not sent: no matching format.".into());
    }
    Some(status)
}

#[cfg(any(feature = "kindle", feature = "kobo"))]
fn simulated() -> Option<Status> {
    None
}

impl Screen for CalibreScreen {
    fn draw(&mut self, cx: &mut DrawCx) {
        self.top.draw(cx);
        self.draw_message(cx);
        self.draw_activity(cx);
        self.done.draw(cx);
    }

    fn on_gesture(&mut self, g: Gesture, cx: &mut EventCx) -> Action {
        let before = self.visual_state();
        let action = self.gesture(g);
        if !matches!(g, Gesture::Move(_)) || !matches!(action, Action::None) || self.visual_state() != before {
            cx.redraw();
        }
        action
    }

    fn on_background(&mut self, cx: &mut EventCx) {
        if self.refresh() {
            cx.redraw();
        }
    }

    fn on_sleep(&mut self) {
        if let Some(connection) = self.connection.take() {
            connection.stop();
            self.slept = true;
            self.sync();
        }
    }

    /// Exiting (also to connect USB) disconnects.
    fn on_quit(&mut self) -> anyhow::Result<()> {
        self.finish();
        Ok(())
    }

    /// Scripted screenshots wait for Wi-Fi.
    fn busy(&self) -> bool {
        self.status.phase == Phase::Starting && !self.forced && self.connection.is_some()
    }
}

impl CalibreScreen {
    fn gesture(&mut self, g: Gesture) -> Action {
        if self.top.on_gesture(&g) || self.done.on_gesture(&g) {
            self.finish();
            return Action::Pop;
        }
        if self.has_again() && self.again.on_gesture(&g) {
            self.try_again();
            self.sync();
        }
        Action::None
    }
}

#[cfg(test)]
mod tests;
