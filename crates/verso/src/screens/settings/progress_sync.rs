//! Settings → Reading → Progress sync: Off or On, then checking the server
//! and sending the position, each Automatic or Manual (turning sync Off keeps
//! both for turning it On again), links to the server and options pages, and
//! *Sync now* with the last result. Syncs run on `verso-sync`; the page sends
//! the job and picks up the answer in `on_background`. Reading the last result
//! never starts the service. The server page (the preset, the address, the
//! login, Readest signing in and out and *Test connection*) is in
//! `server.rs`; the options page is in `options.rs`.
use std::borrow::Cow;
use std::cell::Cell;
use std::time::Instant;

use crate::clock::LocalDateTime;
use crate::geom::Rect;
use crate::i18n::L10n;
use crate::screens::format;
use crate::screens::{Action, EventCx};
use crate::store::Settings;
use crate::sync::service::{Ask, Asker, Status};
use crate::sync::{Config, Direction, Preset};
use crate::ui::gesture::Gesture;
use crate::ui::theme::Theme;
use crate::ui::widget::DrawCx;
use crate::ui::widgets::{Button, ButtonKind};

use super::model::{Page, Row, RowEvent, RowId, Section};
use super::{Env, PageId, relabel_due, save};

mod options;
mod server;
mod sign_in_panel;
pub(super) use options::{SyncOptionsPage, options_summary};
pub(super) use server::{SyncServerPage, server_summary};

fn on_names(l10n: L10n) -> [Cow<'static, str>; 2] {
    [l10n.t("switch-off"), l10n.t("switch-on")]
}
/// A direction's choices, by index.
const DIRECTIONS: [Direction; 2] = [Direction::Automatic, Direction::Manual];
fn direction_names(l10n: L10n) -> [Cow<'static, str>; 2] {
    [l10n.t("sync-dir-auto"), l10n.t("sync-dir-manual")]
}
const PRESETS: [Preset; 5] = [Preset::BookOrbit, Preset::Koreader, Preset::CrossPoint, Preset::Readest, Preset::Other];
fn preset_names(l10n: L10n) -> [Cow<'static, str>; 5] {
    ["BookOrbit".into(), "KOReader".into(), "CrossPoint".into(), "Readest".into(), l10n.t("sync-preset-other")]
}

fn index<T: PartialEq>(all: &[T], value: &T) -> usize {
    all.iter().position(|v| v == value).unwrap_or(0)
}

/// The server's name: "BookOrbit", "KOReader", "CrossPoint", "Readest" or
/// "Other".
fn preset_name(sync: &Config, l10n: L10n) -> Cow<'static, str> {
    preset_names(l10n)[index(&PRESETS, &sync.preset)].clone()
}

/// The Progress sync row's value: "Off", or the server, followed by the
/// directions unless both are Automatic.
pub(super) fn summary(s: &Settings, l10n: L10n) -> String {
    let sync = &s.progress_sync;
    if !sync.on {
        return l10n.t("switch-off").into_owned();
    }
    let server = preset_name(sync, l10n);
    match (sync.checks_automatically(), sync.sends_automatically()) {
        (true, true) => server.into_owned(),
        (true, false) => l10n.fmt("sync-summary-check-only", &[("server", server.as_ref().into())]),
        (false, true) => l10n.fmt("sync-summary-send-only", &[("server", server.as_ref().into())]),
        (false, false) => l10n.fmt("sync-summary-manual", &[("server", server.as_ref().into())]),
    }
}

/// How long ago `at` was, in Unix seconds: "just now", "5 min ago", "2 hours
/// ago", then by the day.
fn ago(at: u64, now: u64, l10n: L10n) -> String {
    match now.saturating_sub(at) {
        0..60 => l10n.t("sync-ago-just-now").into_owned(),
        s @ 60..3600 => l10n.count("sync-ago-minutes", (s / 60) as usize),
        s @ 3600..86_400 => l10n.count("sync-ago-hours", (s / 3600) as usize),
        _ => LocalDateTime::at(at)
            .zip(LocalDateTime::at(now))
            .map_or_else(|| l10n.t("sync-ago-earlier").into_owned(), |(at, now)| format::ago(at, now, l10n)),
    }
}

fn unix_now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// The last request's outcome, under *Sync now*.
/// Another login's or server's result isn't shown: it says nothing about this one.
fn status_note(status: Option<&Status>, sync: &Config, now: u64, l10n: L10n) -> String {
    if status.is_some_and(|s| waits_for_login(s, sync)) {
        return match sync.preset {
            Preset::Readest => {
                l10n.fmt("sync-readest-note-signed-out", &[("device", crate::platform::device_name().into())])
            }
            _ => l10n.t("sync-note-wrong-login").into_owned(),
        };
    }
    match status.and_then(|s| s.last_for(sync)) {
        Some((at, Ok(()))) => l10n.fmt("sync-note-synced", &[("when", ago(*at, now, l10n).into())]),
        Some((at, Err(crate::sync::SyncError::Network(_)))) => {
            l10n.fmt("sync-note-unreachable", &[("when", ago(*at, now, l10n).into())])
        }
        Some((at, Err(e))) => l10n.fmt(
            "sync-note-error",
            &[("error", format::sync_error_for(e, sync.preset, l10n).into()), ("when", ago(*at, now, l10n).into())],
        ),
        None => l10n.t("sync-note-idle").into_owned(),
    }
}

/// Automatic sync stopped at a 401 for this login: the note says so
/// instead of when it last tried.
fn waits_for_login(status: &Status, sync: &Config) -> bool {
    (sync.checks_automatically() || sync.sends_automatically()) && status.stopped_for(sync)
}

/// What a page asked `verso-sync` and is waiting for: one kind of question
/// per page, so a page rebuilt for a turn takes back only its own.
struct Asking {
    kind: Ask,
    /// The question's id, until its answer comes.
    id: Option<u64>,
}

impl Asking {
    fn new(env: &Env, kind: Ask) -> Self {
        let waiting = env.store.sync_started().and_then(|sync| sync.waiting(Asker::Settings));
        Self { kind, id: waiting.filter(|&(_, ask)| ask == kind).map(|(id, _)| id) }
    }

    /// Sends the question; the answer comes back through the waker.
    fn ask(&mut self, env: &Env, cx: &mut EventCx) {
        let sync = env.store.sync();
        sync.set_waker(env.waker.clone());
        self.id = Some(sync.ask(Asker::Settings, self.kind));
        cx.redraw();
    }

    /// The answer, once, when it has come.
    fn answer(&mut self, env: &Env) -> Option<Result<(), crate::sync::SyncError>> {
        let result = env.store.sync().answer(self.id?)?;
        self.id = None;
        Some(result)
    }
}

pub(super) struct ProgressSyncPage {
    env: Env,
    /// *Sync now*, until its answer comes.
    asking: Asking,
    sync_now: Button,
    /// When the request whose "… ago" the rows last showed was made.
    shown_at: Cell<Option<u64>>,
    /// When that "… ago" next changes. Stored, not worked out from now in
    /// `deadline`: a deadline recomputed on every call never comes due.
    relabel_at: Cell<Option<Instant>>,
}

impl ProgressSyncPage {
    pub(super) fn new(env: Env) -> Self {
        let asking = Asking::new(&env, Ask::SyncNow);
        let l10n = env.store.l10n();
        Self {
            env,
            asking,
            sync_now: Button::new(l10n.t("sync-now"), ButtonKind::Primary),
            shown_at: Cell::new(None),
            relabel_at: Cell::new(None),
        }
    }

    /// Sets the next relabel from the time the rows show.
    fn schedule_relabel(&self) {
        self.relabel_at.set(self.shown_at.get().map(|at| relabel_due(at, unix_now())));
    }

    /// The login is complete and nothing is on its way.
    fn can_sync(&self) -> bool {
        self.env.store.settings().progress_sync.has_login() && self.asking.id.is_none()
    }
}

impl Page for ProgressSyncPage {
    fn id(&self) -> PageId {
        PageId::ProgressSync
    }

    fn sections(&self) -> Vec<Section> {
        let s = self.env.store.settings();
        let l10n = self.env.store.l10n();
        let sync = &s.progress_sync;
        let sync_row = Row::choice("sync", l10n.t("sync-label"), on_names(l10n), Some(usize::from(sync.on)))
            .search(l10n.t("sync-search"))
            .keywords(l10n.keywords("sync-kw-sync"));
        if !sync.on {
            return vec![Section::new(vec![sync_row.note(l10n.t("sync-off-note"))])];
        }
        let direction = |id: RowId, label: Cow<'static, str>, value: Direction| {
            Row::choice(id, label, direction_names(l10n), Some(index(&DIRECTIONS, &value)))
        };
        let check_row =
            direction("check", l10n.t("sync-check-server"), sync.check).keywords(l10n.keywords("sync-kw-check"));
        let send_row =
            direction("send", l10n.t("sync-send-position"), sync.send).keywords(l10n.keywords("sync-kw-send"));
        let server = Row::link("server", PageId::SyncServer.title(l10n))
            .value(server_summary(&s, l10n))
            .opens(PageId::SyncServer);
        let options = Row::link("options", l10n.t("sync-options-row"))
            .value(options_summary(&s, l10n))
            .opens(PageId::ProgressSyncOptions);
        let status = self.asking.id.is_none().then(|| self.env.store.sync_started().map(|service| service.status()));
        let shown = status.as_ref().and_then(Option::as_ref).filter(|s| !waits_for_login(s, sync));
        self.shown_at.set(shown.and_then(|s| s.last_for(sync)).map(|(at, _)| *at));
        self.schedule_relabel();
        let note = match status {
            None => l10n.t("toast-syncing").into_owned(),
            Some(status) => status_note(status.as_ref(), sync, unix_now(), l10n),
        };
        let actions = Row::custom("actions", l10n.t("sync-now")).keywords(l10n.keywords("sync-kw-actions")).note(note);
        vec![Section::new(vec![sync_row, check_row, send_row]), Section::new(vec![server, options, actions])]
    }

    fn custom_height(&self, _id: RowId, _w: i32, t: &Theme, _text: &mut crate::gfx::TextRenderer) -> i32 {
        t.button_h
    }

    fn draw_custom(&mut self, _id: RowId, rect: Rect, cx: &mut DrawCx) {
        self.sync_now.enabled = self.can_sync();
        self.sync_now.place(rect, cx.theme);
        self.sync_now.draw(cx);
    }

    fn custom_pressed(&self) -> u32 {
        u32::from(self.sync_now.is_pressed())
    }

    fn custom_gesture(&mut self, _id: RowId, rect: Rect, g: &Gesture, cx: &mut EventCx) -> Action {
        self.sync_now.place(rect, cx.theme);
        self.sync_now.enabled = self.can_sync();
        if self.sync_now.on_gesture(g) {
            self.asking.ask(&self.env, cx);
        }
        Action::None
    }

    fn on_row(&mut self, id: RowId, event: RowEvent, cx: &mut EventCx) -> Action {
        let store = &self.env.store;
        match (id, event) {
            // Off keeps the directions for turning sync on again.
            ("sync", RowEvent::Choose(i)) => {
                save(store, cx, "settings-what-progress-sync", |s| s.progress_sync.on = i == 1);
            }
            ("check", RowEvent::Choose(i)) => {
                save(store, cx, "settings-what-progress-sync", |s| s.progress_sync.check = DIRECTIONS[i]);
            }
            ("send", RowEvent::Choose(i)) => {
                save(store, cx, "settings-what-progress-sync", |s| s.progress_sync.send = DIRECTIONS[i]);
            }
            ("server", RowEvent::Tap) => return Action::Push(PageId::SyncServer.open(cx.theme, cx.screen, &self.env)),
            ("options", RowEvent::Tap) => {
                return Action::Push(PageId::ProgressSyncOptions.open(cx.theme, cx.screen, &self.env));
            }
            _ => {}
        }
        Action::None
    }

    /// Takes the answer to the sync sent, and no one else's.
    fn on_background(&mut self, cx: &mut EventCx) {
        let Some(result) = self.asking.answer(&self.env) else { return };
        match result {
            Ok(()) => cx.toast(cx.l10n.t("toast-synced"), None),
            Err(e) => {
                cx.toast(format::sync_error_for(&e, self.env.store.settings().progress_sync.preset, cx.l10n), None)
            }
        }
        cx.redraw();
    }

    /// "Synced 5 min ago" moves on with the clock.
    fn deadline(&self) -> Option<Instant> {
        self.relabel_at.get()
    }

    fn on_tick(&mut self, cx: &mut EventCx) -> Action {
        self.schedule_relabel();
        cx.redraw();
        Action::None
    }

    fn busy(&self) -> bool {
        self.asking.id.is_some()
    }

    /// A rebuilt page waits on for the question (`Service::waiting`), but
    /// an answer arriving in between would go unshown.
    fn can_auto_turn(&self) -> bool {
        self.asking.id.is_none()
    }
}

/// The Readest sign-in panels, for `screens/fit_tests.rs`.
#[cfg(test)]
pub(super) fn fit_samples(
    t: &Theme,
    screen: Rect,
    text: &mut crate::gfx::TextRenderer,
    l10n: L10n,
) -> Vec<crate::ui::fit::Parts> {
    server::fit_samples(t, screen, text, l10n)
}

#[cfg(test)]
mod tests;
