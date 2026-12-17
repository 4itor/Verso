//! Settings → Reading → Progress sync → Server: the preset, the address,
//! the username and the password (each typed in a panel above the
//! keyboard), the plain-HTTP warning, *Test connection*, and whether pushes
//! carry the book's details for CrossPoint, Readest and Other, and whether
//! highlights go to the server there too. Verso saves only the MD5 hash
//! that kosync uses as the key.
//! For Readest the page shows the account, or *Sign in with Readest* and its
//! sign-in panel (the shared QR widget, link, code, state and Cancel), plus
//! *Test connection*, *Sign out*, *Sign out anyway* after a failed sign-out
//! and *Sign in again* without signing out first.
//! The test runs on `verso-sync` like *Sync now*; its answer shows on this
//! page only.
use crate::geom::Rect;
use crate::gfx::HAlign;
use crate::i18n::L10n;
use crate::platform::TextInput;
use crate::screens::format;
use crate::screens::{Action, EventCx};
use crate::store::Settings;
use crate::sync::kosync::is_plain_http;
use crate::sync::service::{Ask, Job, SignInStep};
use crate::sync::{Preset, SyncError, parse_address, password_key};
use crate::ui::gesture::Gesture;
use crate::ui::theme::Theme;
use crate::ui::widget::DrawCx;
use crate::ui::widgets::{Button, ButtonKind, TextField};

use super::super::input_panel::{InputPanel, PanelEvent};
use super::super::model::{Page, Row, RowEvent, RowId, Section};
use super::super::{Env, PageId, save};
use super::sign_in_panel::{PanelEvent as SignInEvent, SignInPanel};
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

/// The step `verso-sync` keeps for the Server page, or Idle before it runs.
fn current_step(env: &Env) -> SignInStep {
    env.store.sync_started().map_or(SignInStep::Idle, |service| service.sign_in_step())
}

/// The sign-in panel is open while a code is asked for, shown or refused,
/// whether or not an older login is still saved.
fn panel_open(step: &SignInStep) -> bool {
    matches!(step, SignInStep::Waiting | SignInStep::Code { .. } | SignInStep::Failed(_))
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
    sign_in_panel: SignInPanel,
    sign_in_button: Button,
    sign_out_button: Button,
    sign_out_anyway_button: Button,
    /// The sign-in step last seen, so the page redraws only when it changes.
    shown_step: SignInStep,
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
        let shown_step = current_step(&env);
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
            sign_in_panel: SignInPanel::new(screen, l10n),
            sign_in_button: Button::new(l10n.t("sync-readest-sign-in"), ButtonKind::Primary),
            sign_out_button: Button::new(l10n.t("sync-readest-sign-out"), ButtonKind::Secondary),
            sign_out_anyway_button: Button::new(l10n.t("sync-readest-sign-out-anyway"), ButtonKind::Primary),
            shown_step,
        }
    }

    fn step(&self) -> SignInStep {
        current_step(&self.env)
    }

    fn readest_panel_open(&self, step: &SignInStep) -> bool {
        self.env.store.settings().progress_sync.preset == Preset::Readest && panel_open(step)
    }

    /// Readest refused the saved key, as far as the last test or sync shows:
    /// only then is signing in again offered beside *Sign out*.
    fn key_refused(&self, sync: &crate::sync::Config) -> bool {
        self.tested == Some(Err(SyncError::Unauthorized))
            || self.env.store.sync_started().is_some_and(|service| service.status().stopped_for(sync))
    }

    /// Cancels a Readest sign-in under way (or a failed attempt's panel),
    /// when one exists; leaving the page, sleeping, switching presets and
    /// Cancel all come here. A rebuild never calls this.
    fn cancel_sign_in(&self) {
        let Some(service) = self.env.store.sync_started() else { return };
        if panel_open(&service.sign_in_step()) {
            service.cancel_sign_in();
        }
    }

    /// Readest's login is about to change: a test's result, shown or still
    /// on its way, was the old one's.
    fn forget_test(&mut self) {
        self.tested = None;
        if self.asking.id.is_some() {
            self.stale = true;
        }
    }

    /// Starts a Readest sign-in and wakes this page for its step changes.
    fn begin_sign_in(&mut self, cx: &mut EventCx) {
        let service = self.env.store.sync();
        service.set_waker(self.env.waker.clone());
        service.sign_in();
        self.forget_test();
        cx.redraw();
    }

    /// Signs out of Readest by revoking the saved key.
    fn begin_sign_out(&mut self, cx: &mut EventCx) {
        let key_id = self.env.store.settings().progress_sync.readest.key_id;
        if key_id.is_empty() {
            return;
        }
        let service = self.env.store.sync();
        service.set_waker(self.env.waker.clone());
        service.sign_out(key_id);
        self.forget_test();
        cx.redraw();
    }

    /// *Sign out anyway*: clears the saved Readest login locally.
    fn forget_readest(&mut self, cx: &mut EventCx) {
        let service = self.env.store.sync();
        service.set_waker(self.env.waker.clone());
        service.forget_readest();
        self.forget_test();
        cx.redraw();
    }

    /// The login fields side by side: the saved username, and dots for a
    /// saved password (only its MD5 is kept, so there is nothing to show).
    fn show_login(&mut self, rect: Rect, t: &Theme, l10n: L10n) {
        let sync = self.env.store.settings().progress_sync;
        let (left, right) = halves(rect, t);
        if self.username_field.value() != sync.username {
            self.username_field.edit(&TextInput::Clear);
            self.username_field.edit(&TextInput::Insert(sync.username.clone()));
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

    fn place_sign_in(&mut self, rect: Rect, t: &Theme, l10n: L10n) {
        let signed_in = self.env.store.settings().progress_sync.readest_signed_in();
        let key = if signed_in { "sync-readest-sign-in-again" } else { "sync-readest-sign-in" };
        self.sign_in_button.label = l10n.t(key).into_owned();
        self.sign_in_button.enabled = !matches!(self.step(), SignInStep::SigningOut);
        self.sign_in_button.place(rect, t);
    }

    fn place_sign_out(&mut self, rect: Rect, t: &Theme, l10n: L10n) {
        let signing_out = matches!(self.step(), SignInStep::SigningOut);
        let key = if signing_out { "sync-readest-signing-out" } else { "sync-readest-sign-out" };
        self.sign_out_button.label = l10n.t(key).into_owned();
        self.sign_out_button.enabled = !signing_out;
        self.sign_out_button.place(rect, t);
    }

    fn place_sign_out_anyway(&mut self, rect: Rect, t: &Theme, l10n: L10n) {
        self.sign_out_anyway_button.label = l10n.t("sync-readest-sign-out-anyway").into_owned();
        self.sign_out_anyway_button.place(rect, t);
    }

    #[cfg(test)]
    pub(in crate::screens::settings) fn set_tested(&mut self, result: Result<(), SyncError>) {
        self.tested = Some(result);
    }

    #[cfg(test)]
    pub(super) fn panel_cancel_rect(&self) -> Option<Rect> {
        self.readest_panel_open(&self.step()).then(|| self.sign_in_panel.cancel_rect())
    }

    #[cfg(test)]
    pub(super) fn panel_retry_rect(&self) -> Option<Rect> {
        self.readest_panel_open(&self.step()).then(|| self.sign_in_panel.retry_rect()).flatten()
    }
}

/// The Readest sign-in panel in its tallest states, for `screens/fit_tests.rs`.
#[cfg(test)]
pub(super) fn fit_samples(
    t: &Theme,
    screen: Rect,
    text: &mut crate::gfx::TextRenderer,
    l10n: L10n,
) -> Vec<crate::ui::fit::Parts> {
    use crate::sync::service::SignInError;
    let code = SignInStep::Code {
        code: "ABCD-EFGH".into(),
        link: "https://web.readest.com/link?code=ABCD-EFGH".into(),
        expires: std::time::Instant::now(),
    };
    let long = SignInStep::Failed(SignInError::Network(
        "dns error: failed to lookup address information for very-long-hostname.local.example.com: Name or service not known".into(),
    ));
    let expired = SignInStep::Failed(SignInError::Expired);
    let mut parts = SignInPanel::fit_parts(screen, &code, text, t, l10n, "Readest sign-in code panel");
    parts.extend(SignInPanel::fit_parts(screen, &long, text, t, l10n, "Readest sign-in failed panel"));
    parts.extend(SignInPanel::fit_parts(screen, &expired, text, t, l10n, "Readest sign-in expired panel"));
    parts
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
            Preset::Readest => preset_row = preset_row.note(l10n.t("sync-readest-note")),
            Preset::BookOrbit | Preset::Other => {}
        }
        let note = match (self.asking.id, &self.tested) {
            (Some(_), _) => l10n.t("sync-testing").into_owned(),
            (None, Some(Ok(()))) => l10n.t("sync-test-ok").into_owned(),
            (None, Some(Err(SyncError::Network(_)))) => l10n.t("sync-test-unreachable").into_owned(),
            // BookOrbit's sync login is its own, not the web sign-in people try first.
            (None, Some(Err(SyncError::Unauthorized))) if sync.preset == Preset::BookOrbit => {
                l10n.t("sync-test-bookorbit-login").into_owned()
            }
            (None, Some(Err(e))) => {
                l10n.fmt("sync-test-error", &[("error", format::sync_error_for(e, sync.preset, l10n).into())])
            }
            (None, None) if sync.preset == Preset::Readest => l10n.t("sync-readest-test-idle").into_owned(),
            (None, None) => l10n.t("sync-test-idle").into_owned(),
        };
        let details = matches!(sync.preset, Preset::CrossPoint | Preset::Readest | Preset::Other);
        let details_row = || {
            Row::switch("send_details", l10n.t("sync-send-details"), sync.send_details())
                .note(l10n.t("sync-send-details-note"))
                .keywords(l10n.keywords("sync-server-kw-details"))
        };
        let highlights_row = || {
            let key = if highlights_unsupported(&self.env) {
                "sync-send-highlights-unsupported"
            } else if sync.preset == Preset::Readest {
                "sync-send-highlights-readest-note"
            } else {
                "sync-send-highlights-note"
            };
            Row::switch("send_highlights", l10n.t("sync-send-highlights"), sync.send_highlights())
                .note(l10n.t(key))
                .keywords(l10n.keywords("sync-server-kw-highlights"))
        };
        if sync.preset == Preset::Readest {
            let step = self.step();
            let mut rows = Vec::new();
            if sync.readest_signed_in() {
                let account = l10n.fmt("sync-readest-account", &[("username", sync.readest.username.as_str().into())]);
                rows.push(
                    Row::custom("account", l10n.t("sync-username"))
                        .search(account)
                        .keywords(l10n.keywords("sync-server-kw-login")),
                );
                // After a failed sign-out, *Sign out anyway* comes first.
                if self.key_refused(sync) && !matches!(step, SignInStep::SignOutFailed(_)) {
                    rows.push(
                        Row::custom("sign_in", l10n.t("sync-readest-sign-in-again"))
                            .keywords(l10n.keywords("sync-server-kw-login")),
                    );
                }
                rows.push(
                    Row::custom("test", l10n.t("sync-test-connection"))
                        .keywords(l10n.keywords("sync-server-kw-test"))
                        .note(note),
                );
                let mut sign_out = Row::custom("sign_out", l10n.t("sync-readest-sign-out"))
                    .keywords(l10n.keywords("sync-server-kw-login"));
                if let SignInStep::SignOutFailed(error) = &step {
                    sign_out = sign_out.note(format::sign_in_error(error, l10n));
                }
                rows.push(sign_out);
                if matches!(step, SignInStep::SignOutFailed(_)) {
                    rows.push(
                        Row::custom("sign_out_anyway", l10n.t("sync-readest-sign-out-anyway"))
                            .keywords(l10n.keywords("sync-server-kw-login")),
                    );
                }
            } else {
                rows.push(
                    Row::custom("sign_in", l10n.t("sync-readest-sign-in"))
                        .keywords(l10n.keywords("sync-server-kw-login")),
                );
            }
            if details {
                rows.push(details_row());
                rows.push(highlights_row());
            }
            // Each row its own section, so a small landscape screen can
            // balance them across the two columns (a failed sign-out adds
            // *Sign out anyway*).
            let mut sections = vec![Section::new(vec![preset_row]).wide()];
            sections.extend(rows.into_iter().map(|row| Section::new(vec![row])));
            return sections;
        }
        let mut rows = Vec::new();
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
        rows.push(
            Row::custom("test", l10n.t("sync-test-connection"))
                .keywords(l10n.keywords("sync-server-kw-test"))
                .note(note),
        );
        // Two sections, so the login and the test start the second column
        // on a screen held sideways.
        let login = rows.split_off(rows.len() - 2);
        let mut sections = vec![Section::new(vec![preset_row]).wide()];
        if !rows.is_empty() {
            sections.push(Section::new(rows));
        }
        sections.push(Section::new(login));
        if details {
            let mut group = vec![details_row()];
            if matches!(sync.preset, Preset::CrossPoint | Preset::Other) {
                group.push(highlights_row());
            }
            sections.push(Section::new(group));
        }
        sections
    }

    fn custom_height(&self, id: RowId, _w: i32, t: &Theme, _text: &mut crate::gfx::TextRenderer) -> i32 {
        match id {
            "login" => t.target,
            "account" => t.mm(7.0),
            _ => t.button_h,
        }
    }

    fn draw_custom(&mut self, id: RowId, rect: Rect, cx: &mut DrawCx) {
        match id {
            "login" => {
                self.show_login(rect, cx.theme, cx.l10n);
                self.username_field.draw(cx);
                self.password_field.draw(cx);
            }
            "account" => {
                let sync = self.env.store.settings().progress_sync;
                let account =
                    cx.l10n.fmt("sync-readest-account", &[("username", sync.readest.username.as_str().into())]);
                cx.line(&account, cx.theme.body, rect, HAlign::Left);
            }
            "sign_in" => {
                self.place_sign_in(rect, cx.theme, cx.l10n);
                self.sign_in_button.draw(cx);
            }
            "test" => {
                self.test.enabled = self.can_test();
                self.test.place(rect, cx.theme);
                self.test.draw(cx);
            }
            "sign_out" => {
                self.place_sign_out(rect, cx.theme, cx.l10n);
                self.sign_out_button.draw(cx);
            }
            "sign_out_anyway" => {
                self.place_sign_out_anyway(rect, cx.theme, cx.l10n);
                self.sign_out_anyway_button.draw(cx);
            }
            _ => {}
        }
    }

    fn custom_pressed(&self) -> u32 {
        u32::from(self.test.is_pressed())
            | (u32::from(self.sign_in_button.is_pressed()) << 1)
            | (u32::from(self.sign_out_button.is_pressed()) << 2)
            | (u32::from(self.sign_out_anyway_button.is_pressed()) << 3)
    }

    fn custom_gesture(&mut self, id: RowId, rect: Rect, g: &Gesture, cx: &mut EventCx) -> Action {
        match id {
            "login" => {
                self.show_login(rect, cx.theme, cx.l10n);
                if self.username_field.on_gesture(g) {
                    self.edit(Field::Username, cx.theme, cx.l10n);
                } else if self.password_field.on_gesture(g) {
                    self.edit(Field::Password, cx.theme, cx.l10n);
                }
            }
            "sign_in" => {
                self.place_sign_in(rect, cx.theme, cx.l10n);
                if self.sign_in_button.on_gesture(g) {
                    self.begin_sign_in(cx);
                }
            }
            "test" => {
                self.test.place(rect, cx.theme);
                self.test.enabled = self.can_test();
                if self.test.on_gesture(g) {
                    self.tested = None;
                    self.asking.ask(&self.env, cx);
                }
            }
            "sign_out" => {
                self.place_sign_out(rect, cx.theme, cx.l10n);
                if self.sign_out_button.on_gesture(g) {
                    self.begin_sign_out(cx);
                }
            }
            "sign_out_anyway" => {
                self.place_sign_out_anyway(rect, cx.theme, cx.l10n);
                if self.sign_out_anyway_button.on_gesture(g) {
                    self.forget_readest(cx);
                }
            }
            _ => {}
        }
        Action::None
    }

    fn on_row(&mut self, id: RowId, event: RowEvent, cx: &mut EventCx) -> Action {
        match (id, event) {
            // Only the kind of server changes: the login stays for switching back.
            ("preset", RowEvent::Choose(i)) => {
                let changed = self.env.store.settings().progress_sync.preset != PRESETS[i];
                if save(&self.env.store, cx, "settings-what-sync-server", |s| s.progress_sync.preset = PRESETS[i]) {
                    if changed {
                        self.cancel_sign_in();
                    }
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
        self.editing.is_some() || self.readest_panel_open(&self.step())
    }

    fn draw_overlay(&mut self, cx: &mut DrawCx) {
        if let Some((_, panel)) = &mut self.editing {
            panel.draw(cx);
        }
        let step = self.step();
        if self.readest_panel_open(&step) {
            self.sign_in_panel.draw(cx, &step);
        }
    }

    fn overlay_gesture(&mut self, g: &Gesture, cx: &mut EventCx) -> Action {
        let step = self.step();
        if self.readest_panel_open(&step) {
            // The panel leaves the top bar visible: its back arrow still
            // leaves the page (cancelling the sign-in) instead of only
            // closing the panel.
            if let Gesture::Tap(p) = *g
                && p.y < cx.theme.top_bar
                && p.x < cx.screen.x + cx.theme.margin + cx.theme.target + cx.theme.mm(2.0)
            {
                self.cancel_sign_in();
                return Action::Pop;
            }
            match self.sign_in_panel.on_gesture(g) {
                Some(SignInEvent::Cancel) => self.cancel_sign_in(),
                Some(SignInEvent::Retry) => self.begin_sign_in(cx),
                None => {}
            }
            return Action::None;
        }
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

    fn on_sleep(&mut self) {
        self.cancel_sign_in();
    }

    fn on_leave(&mut self) {
        self.cancel_sign_in();
    }

    fn flush(&mut self, cx: Option<&mut EventCx>) -> anyhow::Result<()> {
        // `Some` is leaving the page (back); `None` is quitting/rebuilding,
        // and a rebuild keeps the code and the sign-in under way.
        if cx.is_some() {
            self.cancel_sign_in();
        }
        Ok(())
    }

    fn set_covered(&mut self, covered: bool) {
        if covered {
            self.cancel_sign_in();
        }
    }

    /// Takes the answer to the test sent, and no one else's. Highlights go
    /// after that answer, so their note can change later.
    fn on_background(&mut self, cx: &mut EventCx) {
        let step = self.step();
        let step_changed = step != self.shown_step;
        if step_changed {
            self.shown_step = step;
        }
        let unsupported = highlights_unsupported(&self.env);
        let unsupported_changed = std::mem::replace(&mut self.unsupported, unsupported) != unsupported;
        if step_changed || unsupported_changed {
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
            Err(e) => {
                let preset = self.env.store.settings().progress_sync.preset;
                cx.toast(format::sync_error_for(e, preset, cx.l10n), None);
            }
        }
        self.tested = Some(result);
        cx.redraw();
    }

    fn busy(&self) -> bool {
        self.asking.id.is_some()
            || matches!(self.step(), SignInStep::Waiting | SignInStep::Code { .. } | SignInStep::SigningOut)
    }

    /// As on the Progress sync page: an answer arriving during a rebuild
    /// would go unshown. The sign-in panel also holds a turn while shown.
    fn can_auto_turn(&self) -> bool {
        self.asking.id.is_none() && !panel_open(&self.step())
    }
}
