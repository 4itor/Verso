//! Settings → Reading → Progress sync → Server: the preset, the address,
//! the username and the password (each typed in a panel above the
//! keyboard), the plain-HTTP warning, *Test connection*, and whether pushes
//! carry the book's details for CrossPoint and Other, and whether
//! highlights go to the server there too. Verso saves only the MD5
//! hash that kosync uses as the key.
//! The test runs on `verso-sync` like *Sync now*; its answer shows on this
//! page only.
use crate::geom::Rect;
use crate::i18n::L10n;
use crate::platform::TextInput;
use crate::screens::format;
use crate::screens::{Action, EventCx};
use crate::store::Settings;
use crate::sync::kosync::is_plain_http;
use crate::sync::service::{Ask, Job};
use crate::sync::{Preset, SyncError, parse_address, password_key};
use crate::ui::gesture::Gesture;
use crate::ui::theme::Theme;
use crate::ui::widget::DrawCx;
use crate::ui::widgets::{Button, ButtonKind, TextField};

use super::super::input_panel::{InputPanel, PanelEvent};
use super::super::model::{Page, Row, RowEvent, RowId, Section};
use super::super::{Env, PageId, save};
use super::{Asking, PRESETS, index, preset_name, preset_names};

/// Under an `http://` address.
pub(in crate::screens::settings) fn http_warning(l10n: L10n, highlights: bool) -> std::borrow::Cow<'static, str> {
    l10n.t(if highlights { "sync-http-warning-highlights" } else { "sync-http-warning" })
}

/// The Server row's value: the server's name, and whether its login is
/// still missing.
pub(in crate::screens::settings) fn server_summary(s: &Settings, l10n: L10n) -> String {
    let sync = &s.progress_sync;
    match sync.has_login() {
        true => preset_name(sync, l10n).into_owned(),
        false => l10n.fmt("sync-server-login-missing", &[("server", preset_name(sync, l10n).as_ref().into())]),
    }
}

/// `rect` split in two side by side, with a gap.
pub(super) fn halves(rect: Rect, t: &Theme) -> (Rect, Rect) {
    let w = (rect.w - t.mm(3.0)) / 2;
    (Rect::new(rect.x, rect.y, w, rect.h), Rect::new(rect.right() - w, rect.y, w, rect.h))
}

/// A login field the panel is typing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Field {
    Address,
    Username,
    Password,
}

pub(in crate::screens::settings) struct SyncServerPage {
    env: Env,
    screen: Rect,
    /// The field being typed, with its panel open (built only then).
    pub(super) editing: Option<(Field, InputPanel)>,
    /// *Test connection*, until its answer comes.
    asking: Asking,
    /// *Test connection*'s answer, while the page is open.
    pub(super) tested: Option<Result<(), SyncError>>,
    /// The login or server changed while a test was in flight: its
    /// answer tested the old one, so `on_background` discards it.
    stale: bool,
    /// The login row: each field opens its panel.
    username_field: TextField,
    password_field: TextField,
    pub(super) test: Button,
    /// `highlights_unsupported` when last looked at.
    unsupported: bool,
}

/// The server doesn't take highlights, as far as the last send showed.
fn highlights_unsupported(env: &Env) -> bool {
    env.store
        .sync_started()
        .is_some_and(|service| service.status().clippings_unsupported_for(&env.store.settings().progress_sync))
}

impl SyncServerPage {
    pub(in crate::screens::settings) fn new(screen: Rect, env: Env) -> Self {
        let asking = Asking::new(&env, Ask::Check);
        let l10n = env.store.l10n();
        Self {
            unsupported: highlights_unsupported(&env),
            env,
            screen,
            editing: None,
            asking,
            tested: None,
            stale: false,
            username_field: TextField::new(l10n.t("sync-username")),
            password_field: TextField::new(l10n.t("sync-password")),
            test: Button::new(l10n.t("sync-test-connection"), ButtonKind::Secondary),
        }
    }

    /// The login fields side by side: the saved username, and dots for a
    /// saved password (only its MD5 is kept, so there is nothing to show).
    fn show_login(&mut self, rect: Rect, t: &Theme, l10n: L10n) {
        let sync = self.env.store.settings().progress_sync;
        let (left, right) = halves(rect, t);
        if self.username_field.value() != sync.username {
            self.username_field.edit(&TextInput::Clear);
            self.username_field.edit(&TextInput::Insert(sync.username));
        }
        self.password_field.placeholder =
            if sync.key.is_empty() { l10n.t("sync-password") } else { "••••••••".into() };
        self.username_field.place(left);
        self.password_field.place(right);
    }

    /// Opens `field`'s panel with its saved value; the password's starts empty.
    fn edit(&mut self, field: Field, t: &Theme, l10n: L10n) {
        let s = self.env.store.settings();
        let sync = &s.progress_sync;
        let (heading, placeholder, value, limit) = match field {
            Field::Address => (l10n.t("sync-server-address-heading"), "https://…".into(), sync.address.clone(), 512),
            Field::Username => (l10n.t("sync-username"), l10n.t("sync-username"), sync.username.clone(), 256),
            Field::Password => (l10n.t("sync-password"), l10n.t("sync-password"), String::new(), 256),
        };
        let mut panel = InputPanel::new(t, self.screen, &s.keyboard_layouts, heading, placeholder, l10n);
        if field == Field::Password {
            panel = panel.masked();
        }
        panel.open(t, &value, limit);
        self.editing = Some((field, panel));
    }

    fn close(&mut self) {
        self.editing = None;
    }

    /// Saves what was typed; a value that can't be one stays with a toast
    /// saying why.
    fn save_field(&mut self, cx: &mut EventCx) {
        let Some((field, panel)) = &self.editing else { return };
        let (field, typed) = (*field, panel.field.value().to_owned());
        let store = &self.env.store;
        let saved = match field {
            Field::Address => match parse_address(&typed) {
                Ok(address) => save(store, cx, "settings-what-sync-address", |s| s.progress_sync.address = address),
                Err(why) => return cx.toast(format::sync_address_error(why, cx.l10n), None),
            },
            Field::Username => {
                let username = typed.trim().to_owned();
                save(store, cx, "settings-what-sync-username", |s| s.progress_sync.username = username)
            }
            Field::Password if typed.is_empty() => return cx.toast(cx.l10n.t("sync-enter-password"), None),
            Field::Password => {
                let key = password_key(&typed);
                save(store, cx, "settings-what-sync-password", |s| s.progress_sync.key = key)
            }
        };
        if saved {
            self.tested = None;
            if self.asking.id.is_some() {
                self.stale = true;
            }
            self.close();
        }
    }

    fn apply_input(&mut self, input: &TextInput, cx: &mut EventCx) {
        if matches!(input, TextInput::Submit) {
            self.save_field(cx);
        } else if let Some((_, panel)) = &mut self.editing {
            panel.field.edit(input);
        }
    }

    /// The login is complete and no test is on its way.
    fn can_test(&self) -> bool {
        self.env.store.settings().progress_sync.has_login() && self.asking.id.is_none()
    }

    #[cfg(test)]
    pub(in crate::screens::settings) fn set_tested(&mut self, result: Result<(), SyncError>) {
        self.tested = Some(result);
    }
}

impl Page for SyncServerPage {
    fn id(&self) -> PageId {
        PageId::SyncServer
    }

    fn sections(&self) -> Vec<Section> {
        let s = self.env.store.settings();
        let l10n = self.env.store.l10n();
        let sync = &s.progress_sync;
        let preset = index(&PRESETS, &sync.preset);
        let mut preset_row = Row::choice("preset", PageId::SyncServer.title(l10n), preset_names(l10n), Some(preset))
            .proportional()
            .search(l10n.t("sync-server-search"))
            .keywords(l10n.keywords("sync-server-kw-preset"));
        match sync.preset {
            Preset::Koreader => preset_row = preset_row.note(l10n.t("sync-koreader-note")),
            Preset::CrossPoint => preset_row = preset_row.note(l10n.t("sync-crosspoint-library-note")),
            Preset::BookOrbit | Preset::Readest | Preset::Other => {}
        }
        let mut rows = vec![preset_row];
        if !sync.preset.fixed_address() {
            let value =
                if sync.address.is_empty() { l10n.t("sync-not-set").into_owned() } else { sync.address.clone() };
            rows.push(
                Row::link("address", l10n.t("sync-address"))
                    .value(value)
                    .search(l10n.t("sync-address-search"))
                    .keywords(l10n.keywords("sync-server-kw-address")),
            );
            if is_plain_http(sync.address.trim()) {
                rows.push(Row::text("http_warning", http_warning(l10n, sync.send_highlights())));
            }
        }
        rows.push(Row::custom("login", l10n.t("sync-login")).keywords(l10n.keywords("sync-server-kw-login")));
        let note = match (self.asking.id, &self.tested) {
            (Some(_), _) => l10n.t("sync-testing").into_owned(),
            (None, Some(Ok(()))) => l10n.t("sync-test-ok").into_owned(),
            (None, Some(Err(SyncError::Network(_)))) => l10n.t("sync-test-unreachable").into_owned(),
            // BookOrbit's sync login is its own, not the web sign-in people try first.
            (None, Some(Err(SyncError::Unauthorized))) if sync.preset == Preset::BookOrbit => {
                l10n.t("sync-test-bookorbit-login").into_owned()
            }
            (None, Some(Err(e))) => l10n.fmt("sync-test-error", &[("error", format::sync_error(e, l10n).into())]),
            (None, None) => l10n.t("sync-test-idle").into_owned(),
        };
        rows.push(
            Row::custom("test", l10n.t("sync-test-connection"))
                .keywords(l10n.keywords("sync-server-kw-test"))
                .note(note),
        );
        // Two sections, so the login and the test start the second column
        // on a screen held sideways.
        let login = rows.split_off(rows.len() - 2);
        let mut sections = vec![Section::new(rows), Section::new(login)];
        if matches!(sync.preset, Preset::CrossPoint | Preset::Other) {
            let details = Row::switch("send_details", l10n.t("sync-send-details"), sync.send_details())
                .note(l10n.t("sync-send-details-note"))
                .keywords(l10n.keywords("sync-server-kw-details"));
            let highlights = Row::switch("send_highlights", l10n.t("sync-send-highlights"), sync.send_highlights())
                .note(l10n.t(if highlights_unsupported(&self.env) {
                    "sync-send-highlights-unsupported"
                } else {
                    "sync-send-highlights-note"
                }))
                .keywords(l10n.keywords("sync-server-kw-highlights"));
            sections.push(Section::new(vec![details, highlights]));
        }
        sections
    }

    fn custom_height(&self, id: RowId, _w: i32, t: &Theme, _text: &mut crate::gfx::TextRenderer) -> i32 {
        if id == "login" { t.target } else { t.button_h }
    }

    fn draw_custom(&mut self, id: RowId, rect: Rect, cx: &mut DrawCx) {
        if id == "login" {
            self.show_login(rect, cx.theme, cx.l10n);
            self.username_field.draw(cx);
            self.password_field.draw(cx);
            return;
        }
        self.test.enabled = self.can_test();
        self.test.place(rect, cx.theme);
        self.test.draw(cx);
    }

    fn custom_pressed(&self) -> u32 {
        u32::from(self.test.is_pressed())
    }

    fn custom_gesture(&mut self, id: RowId, rect: Rect, g: &Gesture, cx: &mut EventCx) -> Action {
        if id == "login" {
            self.show_login(rect, cx.theme, cx.l10n);
            if self.username_field.on_gesture(g) {
                self.edit(Field::Username, cx.theme, cx.l10n);
            } else if self.password_field.on_gesture(g) {
                self.edit(Field::Password, cx.theme, cx.l10n);
            }
            return Action::None;
        }
        self.test.place(rect, cx.theme);
        self.test.enabled = self.can_test();
        if self.test.on_gesture(g) {
            self.tested = None;
            self.asking.ask(&self.env, cx);
        }
        Action::None
    }

    fn on_row(&mut self, id: RowId, event: RowEvent, cx: &mut EventCx) -> Action {
        match (id, event) {
            // Only the kind of server changes: the login stays for switching back.
            ("preset", RowEvent::Choose(i)) => {
                if save(&self.env.store, cx, "settings-what-sync-server", |s| s.progress_sync.preset = PRESETS[i]) {
                    self.tested = None;
                    if self.asking.id.is_some() {
                        self.stale = true;
                    }
                }
            }
            ("address", RowEvent::Tap) => self.edit(Field::Address, cx.theme, cx.l10n),
            ("send_details", RowEvent::Switch(on)) => {
                save(&self.env.store, cx, "settings-what-sync-server", |s| s.progress_sync.set_send_details(on));
            }
            // After the setting is saved, and only off-to-on: highlights from
            // before go with the next sends.
            ("send_highlights", RowEvent::Switch(on)) => {
                let was_on = self.env.store.settings().progress_sync.send_highlights();
                if save(&self.env.store, cx, "settings-what-sync-server", |s| s.progress_sync.set_send_highlights(on))
                    && on
                    && !was_on
                {
                    self.env.store.sync().send(Job::HighlightsOn);
                }
            }
            _ => {}
        }
        Action::None
    }

    fn has_overlay(&self) -> bool {
        self.editing.is_some()
    }

    fn draw_overlay(&mut self, cx: &mut DrawCx) {
        if let Some((_, panel)) = &mut self.editing {
            panel.draw(cx);
        }
    }

    fn overlay_gesture(&mut self, g: &Gesture, cx: &mut EventCx) -> Action {
        let Some((_, panel)) = &mut self.editing else { return Action::None };
        match panel.on_gesture(g, cx.theme) {
            Some(PanelEvent::Input(input)) => self.apply_input(&input, cx),
            Some(PanelEvent::Cancel) => self.close(),
            Some(PanelEvent::Save) => self.save_field(cx),
            None => {}
        }
        Action::None
    }

    fn on_text_input(&mut self, input: &TextInput, cx: &mut EventCx) -> bool {
        if self.editing.is_none() {
            return false;
        }
        cx.redraw();
        self.apply_input(input, cx);
        true
    }

    /// Takes the answer to the test sent, and no one else's. Highlights go
    /// after that answer, so their note can change later.
    fn on_background(&mut self, cx: &mut EventCx) {
        let unsupported = highlights_unsupported(&self.env);
        if std::mem::replace(&mut self.unsupported, unsupported) != unsupported {
            cx.redraw();
        }
        let Some(result) = self.asking.answer(&self.env) else { return };
        if self.stale {
            self.stale = false;
            cx.redraw();
            return;
        }
        match &result {
            Ok(()) => cx.toast(cx.l10n.t("sync-connected-toast"), None),
            Err(e) => cx.toast(format::sync_error(e, cx.l10n), None),
        }
        self.tested = Some(result);
        cx.redraw();
    }

    fn busy(&self) -> bool {
        self.asking.id.is_some()
    }

    /// As on the Progress sync page: an answer arriving during a rebuild
    /// would go unshown.
    fn can_auto_turn(&self) -> bool {
        self.asking.id.is_none()
    }
}
