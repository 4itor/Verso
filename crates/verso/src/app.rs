//! The app: owns the canvas and the screen stack, turns gestures and timers
//! into redraws, and works out which parts of the display to refresh.
//!
//! App-wide overlays draw in fixed z-order over the active screen: `TopDrawer`,
//! queued startup `Notice`s (rollback, what's new, untested model), `UsbPrompt`,
//! `ExitPrompt` (only with Confirm before exiting on) and `Toast`. `fast_debt` queues areas last refreshed with
//! `RefreshMode::Fast` (1-bit DU) for an automatic `Ui` pass once the finger
//! lifts. Live orientation changes save screens via `prepare_orientation`, drop
//! the old stack so workers stop cleanly, and rebuild from `RelayoutState`.

use std::time::{Duration, Instant};

use crate::geom::Rect;
use crate::gfx::{Canvas, HAlign, IconRenderer, TextRenderer};
use crate::platform::ambient::{Sample, Window};
use crate::platform::{
    Battery, DarkRefresh, DeviceInfo, Frontlight, KeyAction, KeyFrom, LightRange, Orientation, RefreshMode,
    SleepRefusal, StartupLight, TextInput, TurnDirection, Update,
};
use crate::screens::prompts::{ExitChoice, ExitPrompt};
use crate::screens::top_drawer::{DrawerWorker, TopDrawer};
use crate::screens::untested::UntestedSheet;
use crate::screens::update::{RollbackSheet, WhatsNewSheet};
use crate::screens::{Action, EventCx, RelayoutState, Screen, SleepArt};
use crate::store::{AutoRotate, SleepBackground};
use crate::ui::damage::{self, FrameDiff};
use crate::ui::gesture::Gesture;
use crate::ui::theme::{INK2, PAPER, Theme};
use crate::ui::widget::DrawCx;
use crate::ui::widgets::Toast;

mod drawer;
mod screenshot;
pub use drawer::Services;

const DARK_SWITCH_WAIT: Duration = Duration::from_millis(500);

/// How long after a brightness drag with auto brightness on the light's
/// samples are skipped: one read before the level was written would move the
/// slider back.
const AUTO_DRAG_SETTLE: Duration = Duration::from_millis(500);

/// A sheet shown once over whatever screen is open, until OK.
pub enum Notice {
    /// Why the launcher went back to this version.
    Rollback(Box<RollbackSheet>),
    /// What changed since the version before an update.
    WhatsNew(Box<WhatsNewSheet>),
    /// This Kindle model hasn't been tested yet.
    Untested(Box<UntestedSheet>),
}

impl Notice {
    fn draw(&mut self, cx: &mut DrawCx) {
        match self {
            Self::Rollback(sheet) => sheet.draw(cx),
            Self::WhatsNew(sheet) => sheet.draw(cx),
            Self::Untested(sheet) => sheet.draw(cx),
        }
    }

    /// True when dismissed.
    fn on_gesture(&mut self, g: &Gesture) -> bool {
        match self {
            Self::Rollback(sheet) => sheet.on_gesture(g),
            Self::WhatsNew(sheet) => sheet.on_gesture(g),
            Self::Untested(sheet) => sheet.on_gesture(g),
        }
    }

    /// A page key turns the notes' pages; true when it did.
    fn on_key(&mut self, key: KeyAction) -> bool {
        match self {
            Self::WhatsNew(sheet) => sheet.on_key(key),
            Self::Rollback(_) | Self::Untested(_) => false,
        }
    }
}

pub struct App {
    canvas: Canvas,
    text: TextRenderer,
    icons: IconRenderer,
    theme: Theme,
    diff: FrameDiff,
    stack: Vec<Box<dyn Screen>>,
    toast: Option<Toast>,
    /// Where the toast was drawn last.
    toast_rect: Rect,
    /// The current touch started on the toast.
    toast_touch: bool,
    /// The countdown whose pill that touch started on: a finish that replaces
    /// the pill before the lift mustn't turn the cancel into a dismiss.
    toast_touch_countdown: Option<Instant>,
    /// Refreshes asked for regardless of what changed.
    forced: Vec<Update>,
    /// Areas last refreshed with `Fast` (black and white only). They get a
    /// clean `Ui` refresh once the finger lifts, even if nothing changed.
    fast_debt: Vec<Rect>,
    /// The canvas a screen keeps (`keeps_canvas`) was drawn over by an
    /// overlay or the sleep screen, so it no longer shows the kept frame.
    kept_dirty: bool,
    /// A screen opened or closed since the last frame (`Settings::screen_flash`).
    screen_changed: bool,
    /// Screen changes since the last large flash, outside the reader.
    screen_changes: u32,
    touch_down: bool,
    needs_redraw: bool,
    asleep: bool,
    exit: bool,
    exit_prompt: Option<ExitPrompt>,
    /// The exit code a screen asked for (`Action::ExitWith`).
    exit_code: Option<i32>,
    /// Startup notices, one at a time, over any screen.
    notices: std::collections::VecDeque<Notice>,
    stop_ssh_on_exit: bool,
    pub frontlight: Option<Frontlight>,
    light_request: Option<Frontlight>,
    /// The drawer changed the light since it opened: closing it saves the
    /// level where the store keeps it (`Store::keeps_light`).
    light_changed: bool,
    /// The light sliders' top step on this model.
    light_range: LightRange,
    /// Auto brightness is on (`Settings::auto_brightness`, off by default):
    /// the Kindle picks the brightness and `on_auto_light` follows it. A
    /// brightness drag leaves it on.
    auto_brightness: bool,
    /// Auto brightness switched on or off, for the platform.
    auto_brightness_request: Option<bool>,
    /// The Auto button just turned it off: the level it left the light at is
    /// still to come (`on_light_level`).
    auto_settling: bool,
    /// A brightness dragged with auto brightness on, for the platform.
    auto_level_request: Option<u8>,
    /// That drag, until a sample shows what the Kindle made of it: the level
    /// before it, and when the slider last moved.
    auto_dragged: Option<(u8, Instant)>,
    /// The samples for the next `ambient:` summary line, and when the last
    /// line went out.
    ambient: Window,
    ambient_last_summary: Option<Instant>,
    pub battery: Option<Battery>,
    usb_prompt: Option<Box<dyn Screen>>,
    usb_connected: bool,
    wake_cleanup: Option<Instant>,
    dark_pending: Option<(bool, Instant)>,
    dark_refresh_request: Option<DarkRefresh>,
    /// The page turn animation a screen asked for (`EventCx::swipe`), for
    /// the platform before the next `present`.
    swipe: Option<TurnDirection>,
    /// Which turns auto-rotate follows (Off without the sensor).
    auto_rotate: AutoRotate,
    /// Auto-rotate switched on or off, for the platform.
    auto_rotate_request: Option<bool>,
    /// The way the sensor last said the device is held, a turn auto-rotate
    /// doesn't follow included; `None` while auto-rotate is off.
    held: Option<Orientation>,
    orientation: Orientation,
    /// A screen asked to turn the display; see `prepare_orientation`.
    orientation_request: Option<Orientation>,
    /// A saved interface font to apply; see `prepare_rebuild`.
    ui_font_request: Option<Option<crate::store::UiFont>>,
    /// A saved language to show; see `prepare_rebuild`.
    language_request: bool,
    /// The language the screens were built in (`Store::l10n` when they were).
    l10n: crate::i18n::L10n,
    /// Auto-rotate's latest turn, waiting while a finger is down or a book
    /// is being laid out.
    turn: Option<Orientation>,
    /// The save before the pending turn failed (and was shown): no retry
    /// until the next touch ends or a new turn is asked for.
    relayout_blocked: bool,
    services: Option<Services>,
    /// The quick-settings drawer while it's open, over the top screen and
    /// under the prompts and toasts.
    drawer: Option<TopDrawer>,
    /// Switches Wi-Fi, Bluetooth and SSH for the Top Drawer and Settings →
    /// Wi-Fi & transfer; made on first use and kept, so a switch finishes
    /// (and its result is kept) after either screen closes.
    net: Option<std::sync::Arc<DrawerWorker>>,
    /// `NetState::finished` when the claimed SSH name was last checked.
    net_seen: u64,
    /// The drawer's Sleep tile, for the platform (`take_sleep_request`).
    sleep_request: bool,
    /// The area the drawer covered when its Sleep tile asked: a refusal
    /// returns to the screen and flashes it.
    sleep_drawer: Option<Rect>,
    /// A problem report the drawer's Report tile is building.
    report: Option<crate::report::Building>,
    /// The drawer's Sync tile sent *Sync now* and waits for the answer
    /// with this id.
    syncing: Option<u64>,
    /// `screenshot()` asked: the next drawn frame copies the canvas (after
    /// a dark-mode switch, if one holds frames back).
    screenshot_pending: bool,
    /// The save of the last copy, on its own thread.
    screenshot: Option<screenshot::Saving>,
    /// A delayed capture (the Screenshot tile's tap) fires at this time.
    screenshot_due: Option<Instant>,
}

impl App {
    pub fn new(info: &DeviceInfo, theme: Theme, screen: Box<dyn Screen>) -> Self {
        let canvas = Canvas::with_mode(info.width, info.height, info.color);
        Self {
            diff: FrameDiff::new(&canvas),
            canvas,
            text: TextRenderer::new(),
            icons: IconRenderer::default(),
            theme,
            stack: vec![screen],
            toast: None,
            toast_rect: Rect::default(),
            toast_touch: false,
            toast_touch_countdown: None,
            forced: Vec::new(),
            fast_debt: Vec::new(),
            kept_dirty: false,
            screen_changed: false,
            screen_changes: 0,
            touch_down: false,
            needs_redraw: true,
            asleep: false,
            exit: false,
            exit_prompt: None,
            exit_code: None,
            notices: Default::default(),
            stop_ssh_on_exit: false,
            frontlight: None,
            light_request: None,
            light_changed: false,
            light_range: LightRange::default(),
            auto_brightness: false,
            auto_brightness_request: None,
            auto_settling: false,
            auto_level_request: None,
            auto_dragged: None,
            ambient: Window::default(),
            ambient_last_summary: None,
            battery: None,
            usb_prompt: None,
            usb_connected: false,
            wake_cleanup: None,
            dark_pending: None,
            dark_refresh_request: None,
            swipe: None,
            auto_rotate: AutoRotate::Off,
            auto_rotate_request: None,
            held: None,
            orientation: Orientation::Portrait,
            orientation_request: None,
            ui_font_request: None,
            language_request: false,
            l10n: crate::i18n::L10n::default(),
            turn: None,
            relayout_blocked: false,
            services: None,
            drawer: None,
            net: None,
            net_seen: 0,
            sleep_request: false,
            sleep_drawer: None,
            report: None,
            syncing: None,
            screenshot_pending: false,
            screenshot: None,
            screenshot_due: None,
        }
    }

    /// Gives the app what the Top Drawer needs. Without it the drawer stays closed.
    pub fn set_services(&mut self, services: Services) {
        self.l10n = services.store.l10n();
        self.services = Some(services);
    }

    /// The orientation the canvas is drawn in (set at startup or by `relayout`).
    pub fn set_orientation(&mut self, orientation: Orientation) {
        self.orientation = orientation;
    }

    /// Draws the interface in `font` instead of Inter (`None`); false when
    /// its file can't be read and Inter stays, which the store notes for
    /// Settings → Display. Call before screens measure text: at startup
    /// (after `set_services`), before the first frame, or in `prepare_rebuild`.
    pub fn set_ui_font(&mut self, font: Option<&crate::store::UiFont>) -> bool {
        let loaded = self.text.set_ui_font(font.map(|f| (f.name.as_str(), f.file.as_path())));
        if let Some(services) = &self.services {
            services.store.set_ui_font_failed(!loaded);
        }
        loaded
    }

    /// Sets whether the canvas copies out inverted for dark mode.
    pub fn set_dark(&mut self, dark: bool) {
        self.dark_pending = None;
        self.canvas.set_dark(dark);
    }

    fn dark_mode(&self) -> bool {
        self.dark_pending.map_or(self.canvas.is_dark(), |(dark, _)| dark)
    }

    fn commit_dark_switch(&mut self, dark: bool) {
        self.dark_pending = None;
        self.canvas.set_dark(dark);
        self.refresh_all(RefreshMode::Full);
    }

    /// Tells every screen about a saved dark mode switch, and shows it once
    /// the top one has re-rendered.
    fn switch_dark(&mut self, dark: bool) {
        self.with_event_cx(dark, |cx, stack| {
            for screen in stack {
                screen.set_dark(dark, cx);
            }
        });
        if self.stack.last().is_some_and(|s| s.waiting_for_dark()) {
            self.dark_pending = Some((dark, Instant::now() + DARK_SWITCH_WAIT));
        } else {
            self.commit_dark_switch(dark);
        }
    }

    fn finish_dark_wait_if_ready(&mut self) {
        if let Some((dark, _)) = self.dark_pending
            && !self.stack.last().is_some_and(|s| s.waiting_for_dark())
        {
            self.commit_dark_switch(dark);
        }
    }

    /// Auto-rotate at startup (the platform was told already).
    pub fn set_auto_rotate(&mut self, mode: AutoRotate) {
        self.auto_rotate = mode;
    }

    /// The sensor says the device is held another way. Auto-rotate follows
    /// the turns its mode allows (portrait only keeps 180° turns). The turn
    /// waits while a finger is down, while a screen says no (see
    /// [`Screen::can_auto_turn`]) and while the exit prompt or a notice is
    /// up; the latest one wins, and turning back cancels it.
    pub fn on_turned(&mut self, orientation: Orientation) {
        if self.auto_rotate.is_on() {
            self.held = Some(orientation);
            self.follow_held();
        }
    }

    /// Turns where auto-rotate's mode puts the screen (`AutoRotate::pick`).
    fn follow_held(&mut self) {
        let to = self.auto_rotate.pick(self.held, self.orientation);
        self.relayout_blocked = false;
        self.turn = (to != self.orientation).then_some(to);
    }

    /// Saves the screens before handing the pending orientation to the
    /// platform, with what they showed so `relayout` can rebuild the same.
    /// A failed save leaves the request pending, and it's tried again only
    /// after the next touch or a new turn, not on every loop iteration.
    pub fn prepare_orientation(&mut self) -> Option<(Orientation, RelayoutState)> {
        if self.relayout_blocked {
            return None;
        }
        let orientation = match (self.orientation_request, self.turn) {
            (Some(o), _) => o,
            (None, Some(o)) if self.can_auto_turn() => o,
            _ => return None,
        };
        let state = self.relayout_state();
        if !self.prepare_relayout() {
            self.relayout_blocked = true;
            return None;
        }
        (self.orientation_request, self.turn) = (None, None);
        // The new screens read the saved language (see `prepare_rebuild`).
        self.take_language();
        Some((orientation, state))
    }

    /// Saves the screens and applies a saved interface font or language (a
    /// screen returned `Action::UiFont` or `Action::Language`), with what
    /// they showed so `rebuild` can build the same in the new font or
    /// language. A failed save leaves it pending like `prepare_orientation`.
    ///
    /// This is the only place the shown language changes: screens take it
    /// when they're built and never re-sync it. A language change waits
    /// while the exit prompt or a notice is up (they aren't rebuilt), and
    /// drops a toast already shown in the old language.
    pub fn prepare_rebuild(&mut self) -> Option<RelayoutState> {
        let saved = self.services.as_ref().map_or(self.l10n, |s| s.store.l10n());
        if self.language_request && saved == self.l10n {
            // Switched back before the rebuild, or saved again unchanged.
            self.language_request = false;
        }
        let language_waits = self.language_request && (self.exit_prompt.is_some() || !self.notices.is_empty());
        if self.relayout_blocked || language_waits || (self.ui_font_request.is_none() && !self.language_request) {
            return None;
        }
        let state = self.relayout_state();
        if !self.prepare_relayout() {
            self.relayout_blocked = true;
            return None;
        }
        if let Some(font) = self.ui_font_request.take() {
            self.set_ui_font(font.as_ref());
        }
        self.take_language();
        Some(state)
    }

    /// Shows the saved language from here on, for the screens about to be
    /// built in it; a toast in the old language goes.
    fn take_language(&mut self) {
        if !std::mem::take(&mut self.language_request) {
            return;
        }
        if let Some(services) = &self.services {
            let saved = services.store.l10n();
            if saved != self.l10n {
                log::info!("interface language: {}", saved.code());
                self.l10n = saved;
                self.toast = None;
            }
        }
    }

    /// A held auto-rotate turn may happen now. The exit prompt and notices
    /// aren't rebuilt, so they'd keep the old layout; the USB prompt is.
    fn can_auto_turn(&self) -> bool {
        !self.touch_down
            && self.exit_prompt.is_none()
            && self.notices.is_empty()
            && self.stack.iter().all(|s| s.can_auto_turn())
    }

    /// Saves auto-rotate's mode. Off saves the current orientation as the
    /// manual one, so the screen stays where it is.
    fn switch_auto_rotate(&mut self, mode: AutoRotate) -> bool {
        let Some(services) = &self.services else { return false };
        let orientation = self.orientation;
        let saved = services.store.update_settings(|s| {
            s.auto_rotate = mode;
            if !mode.is_on() {
                s.orientation = orientation;
            }
        });
        if let Err(e) = saved {
            log::error!("saving auto-rotate: {e:#}");
            self.toast = Some(Toast::new(self.l10n.t("toast-save-auto-rotate-failed"), None, Instant::now()));
            self.needs_redraw = true;
            return false;
        }
        self.auto_rotate_changed(mode);
        true
    }

    /// Auto-rotate's mode changed (saved already). Switching on starts the
    /// sensor, which reports the way the device is held; a change between
    /// modes turns the screen onto the newly kept side at once.
    fn auto_rotate_changed(&mut self, mode: AutoRotate) {
        let was = self.auto_rotate;
        self.auto_rotate = mode;
        if was != mode {
            log::info!("auto-rotate: {mode:?}");
        }
        if was.is_on() != mode.is_on() {
            self.auto_rotate_request = Some(mode.is_on());
        }
        if mode.is_on() {
            if !mode.allows(self.orientation) {
                // Explicit axis switch (e.g. Portrait <-> Landscape): turn
                // like a manual arrow rather than waiting on `can_auto_turn`.
                self.relayout_blocked = false;
                self.orientation_request = Some(mode.pick(self.held, self.orientation));
                self.turn = None;
            } else {
                self.follow_held();
            }
        } else {
            (self.held, self.turn) = (None, None);
        }
    }

    /// Seeds `held` from a synchronous sensor read when turning auto-rotate
    /// on, so an axis switch goes straight to the flipped side in one relayout.
    pub fn seed_held(&mut self, held: Option<Orientation>) {
        let Some(o) = held else { return };
        if !self.auto_rotate.is_on() || self.held.is_some() {
            return;
        }
        self.held = Some(o);
        if self.orientation_request.is_some() {
            let want = self.auto_rotate.pick(self.held, self.orientation);
            self.orientation_request = (want != self.orientation).then_some(want);
        } else {
            self.follow_held();
        }
    }

    /// An arrow chose this orientation (saved already, with auto-rotate
    /// off): auto-rotate stops, and the screen turns unless it's there.
    fn lock_orientation(&mut self, orientation: Orientation) {
        self.auto_rotate_changed(AutoRotate::Off);
        if orientation != self.orientation {
            self.relayout_blocked = false;
            self.orientation_request = Some(orientation);
        }
    }

    /// What the screens show, bottom to top.
    pub fn relayout_state(&self) -> RelayoutState {
        let mut state = RelayoutState::default();
        for s in &self.stack {
            s.relayout_state(&mut state);
        }
        state
    }

    /// Saves every screen like a normal exit, before a relayout. On failure
    /// the error is shown and the screens stay as they are.
    fn prepare_relayout(&mut self) -> bool {
        if let Some((dark, _)) = self.dark_pending.take() {
            self.commit_dark_switch(dark);
        }
        self.on_gesture(Gesture::Cancel(crate::geom::Point::default()));
        self.drop_drawer();
        for s in &mut self.stack {
            if let Err(e) = s.on_quit() {
                log::error!("before turning the screen: {e:#}");
                self.toast = Some(Toast::new(e.to_string(), None, Instant::now()));
                self.needs_redraw = true;
                return false;
            }
        }
        true
    }

    /// Replaces the screens with ones built for a new screen size (after
    /// `prepare_orientation`, whose `RelayoutState` says what to rebuild).
    /// The old screens are dropped first, so their workers stop before the
    /// new ones start.
    pub fn relayout(
        &mut self,
        info: &DeviceInfo,
        orientation: Orientation,
        build: impl FnOnce(&Theme, Rect) -> Vec<Box<dyn Screen>>,
    ) {
        self.stack.clear();
        self.drawer = None;
        self.orientation = orientation;
        let dark = self.dark_mode();
        self.dark_pending = None;
        self.canvas = Canvas::with_mode(info.width, info.height, info.color);
        self.canvas.set_dark(dark);
        self.diff = FrameDiff::new(&self.canvas);
        let stack = build(&self.theme, self.canvas.bounds());
        self.replace_stack(stack);
    }

    /// Replaces the screens with ones built at the same size in the new
    /// interface font (after `prepare_rebuild`). The open book's reader is
    /// taken from the old screens and handed to `build`, so the book isn't
    /// laid out again; the rest are dropped first, as in `relayout`.
    pub fn rebuild(
        &mut self,
        build: impl FnOnce(&Theme, Rect, Option<crate::screens::books::KeptReader>) -> Vec<Box<dyn Screen>>,
    ) {
        let kept = self.stack.iter_mut().find_map(|s| s.take_reader());
        self.stack.clear();
        self.drawer = None;
        let stack = build(&self.theme, self.canvas.bounds(), kept);
        self.replace_stack(stack);
    }

    /// The tail of `relayout` and `rebuild`: the new screens, a fresh USB
    /// prompt and a full refresh.
    fn replace_stack(&mut self, stack: Vec<Box<dyn Screen>>) {
        self.stack = stack;
        assert!(!self.stack.is_empty(), "relayout needs at least one screen");
        if self.usb_prompt.is_some() {
            self.usb_prompt =
                Some(Box::new(crate::screens::prompts::UsbPrompt::new(&self.theme, self.canvas.bounds(), self.l10n)));
        }
        self.toast_touch = false;
        self.touch_down = false;
        self.refresh_all(RefreshMode::Full);
    }

    /// What the last frame showed on top, for the log.
    pub fn screen_name(&self) -> &'static str {
        if self.exit_prompt.is_some() {
            "ExitPrompt"
        } else if let Some(prompt) = &self.usb_prompt {
            prompt.name()
        } else if let Some(notice) = self.notices.front() {
            match notice {
                Notice::Rollback(_) => "RollbackNotice",
                Notice::WhatsNew(_) => "WhatsNewNotice",
                Notice::Untested(_) => "UntestedNotice",
            }
        } else if self.drawer.is_some() {
            "TopDrawer"
        } else {
            self.stack.last().map_or("", |s| s.name())
        }
    }

    pub fn canvas(&self) -> &Canvas {
        &self.canvas
    }

    pub fn wants_exit(&self) -> bool {
        self.exit
    }

    /// Leaves without asking, with `code` for the launcher.
    pub fn exit_with(&mut self, code: i32) {
        self.apply(Action::ExitWith(code));
    }

    /// The process exit code: 0, or what a screen asked the launcher for.
    pub fn exit_code(&self) -> i32 {
        self.exit_code.unwrap_or(0)
    }

    /// Opens a screen over the current one (first-time setup at startup).
    pub fn push_screen(&mut self, screen: Box<dyn Screen>) {
        self.apply(Action::Push(screen));
    }

    /// Shows why the launcher went back to this version, over whatever
    /// screen is open, until OK.
    pub fn show_rollback(&mut self, sheet: RollbackSheet) {
        self.show_notice(Notice::Rollback(Box::new(sheet)));
    }

    /// Queues a sheet shown once over whatever screen is open, after the
    /// ones already queued.
    pub fn show_notice(&mut self, notice: Notice) {
        self.notices.push_back(notice);
        self.needs_redraw = true;
    }

    /// The model's light range, for the Top Drawer's sliders.
    pub fn set_light_range(&mut self, range: LightRange) {
        self.light_range = range;
    }

    /// User-requested exits ask first only with Confirm before exiting on:
    /// what to do with a running SSH server, or else just to confirm. System
    /// shutdown/recovery and headless capture completion bypass this prompt.
    pub fn request_exit(&mut self) {
        self.ask_exit(false);
    }

    /// `asked`: the reader already chose to exit (the USB prompt), so only a
    /// running SSH server is asked about.
    fn ask_exit(&mut self, asked: bool) {
        if self.exit_prompt.is_some() {
            return;
        }
        let services = self.services.as_ref();
        let confirm = services.is_some_and(|s| s.store.settings().confirm_exit);
        let ssh = confirm && services.is_some_and(|s| s.net.ssh_status().running);
        if confirm && (ssh || !asked) {
            self.show_exit_prompt(ssh);
        } else {
            self.exit = true;
        }
    }

    fn show_exit_prompt(&mut self, ssh: bool) {
        self.on_gesture(Gesture::Cancel(crate::geom::Point::default()));
        self.toast = None;
        self.toast_touch = false;
        self.exit_prompt = Some(ExitPrompt::new(&self.theme, self.canvas.bounds(), ssh, self.l10n));
        self.needs_redraw = true;
    }

    /// Refreshes the whole display in the next frame (first frame, wake).
    pub fn refresh_all(&mut self, mode: RefreshMode) {
        if mode == RefreshMode::Full {
            // A full refresh also satisfies queued layout refreshes and press cleanup.
            self.forced.clear();
            self.fast_debt.clear();
        }
        self.forced.push(Update { rect: self.canvas.bounds(), mode });
        self.needs_redraw = true;
    }

    /// Draws a new frame if anything changed, and returns the display updates.
    pub fn frame(&mut self) -> Vec<Update> {
        if self.asleep || self.dark_pending.is_some() || !self.needs_redraw {
            return Vec::new();
        }
        self.needs_redraw = false;
        let screenshot = std::mem::take(&mut self.screenshot_pending);

        let mut forced = std::mem::take(&mut self.forced);
        if !self.touch_down {
            forced.extend(self.fast_debt.drain(..).map(|rect| Update { rect, mode: RefreshMode::Ui }));
        }
        let bounds = self.canvas.bounds();
        self.pace_screen_flash(&mut forced, bounds);
        let keeps = self.stack.last().is_some_and(|s| s.keeps_canvas());
        let overlays = self.drawer.is_some()
            || !self.notices.is_empty()
            || self.usb_prompt.is_some()
            || self.exit_prompt.is_some()
            || self.toast.is_some();
        // Nothing draws over a kept canvas, so diffing it would find nothing:
        // only forced refreshes (a pressed cover's cleanup) go out.
        if keeps && !overlays && !self.kept_dirty {
            // The kept canvas is the frame on screen; drawing would blank it.
            if screenshot {
                self.start_screenshot(screenshot::Shot::of(&self.canvas));
            }
            let updates = damage::plan_forced(bounds, &forced);
            self.remember_fast_debt(&updates);
            log::trace!("frame: canvas kept, {} update(s)", updates.len());
            return updates;
        }
        // Check before drawing whether forced refreshes already guarantee a
        // full-screen bypass. DrawCx::hint only emits Fast or Ui, so any
        // full-screen forced refresh >= Ui with no stronger local forced rect
        // skips diffing and does not need diff.prev materialized beforehand.
        let bypass_mode = forced
            .iter()
            .filter(|u| u.rect == bounds)
            .map(|u| u.mode)
            .max()
            .filter(|&mode| mode >= RefreshMode::Ui && forced.iter().all(|u| u.mode <= mode));
        let sync_time = if bypass_mode.is_none() {
            let sync_started = Instant::now();
            self.diff.sync_baseline(&self.canvas);
            sync_started.elapsed()
        } else {
            Duration::ZERO
        };

        let draw_started = Instant::now();
        // A kept canvas an overlay or the sleep screen drew over can't show
        // the kept frame again: it goes blank until the screen draws.
        if !self.stack.last().is_some_and(|s| s.fills_canvas()) || keeps && !overlays {
            self.canvas.fill(PAPER);
        }
        self.kept_dirty = keeps && overlays;
        let mut hints = Vec::new();
        self.text.trim_glyphs();
        let shot;
        {
            let mut cx =
                DrawCx::new(&mut self.canvas, &mut self.text, &mut self.icons, &self.theme, self.l10n, &mut hints);
            cx.battery = self.battery;
            if let Some(screen) = self.stack.last_mut() {
                screen.draw(&mut cx);
            }
            if let Some(drawer) = &mut self.drawer {
                drawer.draw(&mut cx);
            }
            if let Some(notice) = self.notices.front_mut() {
                notice.draw(&mut cx);
            }
            if let Some(prompt) = &mut self.usb_prompt {
                prompt.draw(&mut cx);
            }
            if let Some(prompt) = &self.exit_prompt {
                prompt.draw(&mut cx);
            }
            // Before the toast layer, so this frame's toast isn't in the shot.
            // A kept canvas under an overlay can still hold an earlier toast.
            shot = screenshot.then(|| screenshot::Shot::of(cx.canvas));
            if let Some(toast) = &self.toast {
                self.toast_rect = toast.draw(&mut cx);
            }
        }
        if let Some(shot) = shot {
            self.start_screenshot(shot);
        }
        let drawn = draw_started.elapsed();

        let diff_started = Instant::now();
        // A known full-screen refresh already covers all changed pixels. Keep
        // its strongest mode (including wake/periodic flashes) and defer the
        // baseline copy until a partial frame actually needs to diff.
        let updates = if let Some(mode) = bypass_mode {
            let strongest = hints.iter().map(|u| u.mode).max().unwrap_or(mode).max(mode);
            self.diff.mark_canvas_as_baseline();
            vec![Update { rect: bounds, mode: strongest }]
        } else {
            // Pixels covered by a forced refresh of Ui or stronger (a List
            // page, a flash, `Fast` debt) go out at that mode anyway, since
            // DrawCx::hint only emits Fast or Ui: tile diffing neither reads
            // them (most of a library frame's diff time), nor binarizes a
            // `Fast` hint's grays there that would go out at Ui, nor emits a
            // redundant Ui update along unaligned edges of the forced rect.
            let skipped: Vec<Rect> = forced.iter().filter(|u| u.mode >= RefreshMode::Ui).map(|u| u.rect).collect();
            self.diff.present(&mut self.canvas, &skipped, &hints, RefreshMode::Ui, &forced)
        };
        let diffed = sync_time + diff_started.elapsed();
        self.remember_fast_debt(&updates);
        log::trace!("frame: drawn in {drawn:?}, diffed in {diffed:?}, {} update(s)", updates.len());
        updates
    }

    /// Counts a screen opened or closed, or a list's page shown without a
    /// flash, and flashes the whole screen on every `screen_flash`th
    /// (`Settings::screen_flash`; 0 never). A frame that already flashes
    /// most of the screen (library covers, a wake) starts the count over.
    /// The reader keeps its own count (`Screen::paces_flashes`).
    fn pace_screen_flash(&mut self, forced: &mut Vec<Update>, bounds: Rect) {
        let page = self.stack.last_mut().is_some_and(|s| s.take_page_change());
        let changed = std::mem::take(&mut self.screen_changed) || page;
        let area = |r: Rect| i64::from(r.w) * i64::from(r.h);
        if forced.iter().any(|u| u.mode >= RefreshMode::Clean && 2 * area(u.rect) >= area(bounds)) {
            self.screen_changes = 0;
            return;
        }
        if !changed || self.stack.last().is_some_and(|s| s.paces_flashes()) {
            return;
        }
        let every = self.services.as_ref().map_or(0, |s| s.store.settings().screen_flash);
        if every == 0 {
            return;
        }
        self.screen_changes += 1;
        if self.screen_changes >= every {
            self.screen_changes = 0;
            // As `refresh_all(Full)`: the flash covers every queued refresh.
            forced.clear();
            self.fast_debt.clear();
            forced.push(Update { rect: bounds, mode: RefreshMode::Full });
        }
    }

    /// `Fast` updates leave debt that gets a `Ui` pass once the finger lifts.
    /// Overlapping debt (a dragged slider thumb) is kept as one area.
    fn remember_fast_debt(&mut self, updates: &[Update]) {
        for u in updates.iter().filter(|u| u.mode == RefreshMode::Fast) {
            let mut rect = u.rect;
            while let Some(i) = self.fast_debt.iter().position(|d| d.intersect(&rect).is_some()) {
                rect = rect.union(&self.fast_debt.swap_remove(i));
            }
            self.fast_debt.push(rect);
        }
    }

    pub fn begin_batch(&mut self) {
        if !self.asleep
            && let Some(screen) = self.stack.last_mut()
        {
            screen.begin_batch();
        }
    }

    pub fn finish_batch(&mut self) {
        if self.asleep {
            return;
        }
        self.with_screen(|screen, cx| {
            screen.finish_batch(cx);
            Action::None
        });
    }

    pub fn on_gesture(&mut self, g: Gesture) {
        if self.asleep {
            return;
        }
        if matches!(g, Gesture::Down(_)) {
            self.touch_down = true;
            self.toast_touch = self.toast.is_some() && self.toast_rect.contains(g.pos());
            self.toast_touch_countdown = self.screenshot_due.filter(|_| self.toast_touch && self.shows_countdown());
        } else if g.ends_touch() {
            self.touch_down = false;
            self.relayout_blocked = false;
            // Fast pressed/drag feedback needs a grayscale cleanup even when
            // the release itself changes no pixels.
            self.needs_redraw |= !self.fast_debt.is_empty();
        }
        if let Some(mut prompt) = self.exit_prompt.take() {
            let choice = prompt.on_gesture(&g);
            self.needs_redraw = true;
            match choice {
                Some(ExitChoice::Cancel) => {}
                Some(ExitChoice::Exit) => self.exit = true,
                Some(ExitChoice::StopSsh) => {
                    self.exit = true;
                    self.stop_ssh_on_exit = true;
                    prompt.set_stopping(true);
                    self.exit_prompt = Some(prompt);
                }
                None => self.exit_prompt = Some(prompt),
            }
            return;
        }
        if let Some(mut prompt) = self.usb_prompt.take() {
            let dark = self.dark_mode();
            let action = self.with_event_cx(dark, |cx, _stack| prompt.on_gesture(g, cx));
            match action {
                Action::Exit => self.ask_exit(true),
                Action::Pop => self.needs_redraw = true,
                _ => self.usb_prompt = Some(prompt),
            }
            return;
        }
        if let Some(notice) = self.notices.front_mut() {
            if g.ends_touch() || matches!(g, Gesture::Down(_)) {
                self.needs_redraw = true;
            }
            if notice.on_gesture(&g) {
                self.notices.pop_front();
                self.on_background();
            }
            return;
        }
        if self.toast_touch {
            // Touches on the toast only dismiss it.
            if g.ends_touch() {
                self.toast_touch = false;
                if matches!(g, Gesture::Tap(_)) {
                    // Only a press on the countdown's own toast cancels it;
                    // another toast is just dismissed.
                    if self.toast_touch_countdown.is_some() && self.toast_touch_countdown == self.screenshot_due {
                        self.screenshot_due = None;
                    }
                    self.toast = None;
                    self.needs_redraw = true;
                }
            }
            return;
        }
        if self.drawer_takes(g) {
            return;
        }
        self.with_screen(|screen, cx| screen.on_gesture(g, cx));
    }

    /// A page key, from the device's own buttons, a remote or a frame
    /// double-tap. A notice with pages (What's new) turns them; prompts,
    /// other notices and the Top Drawer ignore it; the screen below them
    /// decides what it means.
    pub fn on_key(&mut self, key: KeyAction, from: KeyFrom) {
        if self.asleep
            || self.exit_prompt.is_some()
            || self.usb_prompt.is_some()
            || self.drawer.is_some()
            || self.touch_down
        {
            return;
        }
        let settings = self.services.as_ref().map(|s| s.store.settings());
        let setting = |pick: fn(&crate::store::Settings) -> bool| settings.as_ref().is_some_and(pick);
        let key = match from {
            KeyFrom::Button if setting(|s| s.swap_page_buttons) => key.reversed(),
            KeyFrom::FrameTap if !setting(|s| s.double_tap_turn) => return,
            _ => key,
        };
        if let Some(notice) = self.notices.front_mut() {
            if notice.on_key(key) {
                self.needs_redraw = true;
            }
            return;
        }
        self.with_screen(|screen, cx| screen.on_key(key, cx));
    }

    pub fn on_text_input(&mut self, input: &TextInput) -> bool {
        if self.asleep {
            return false;
        }
        if self.exit_prompt.is_some() {
            if matches!(input, TextInput::Dismiss) {
                self.exit_prompt = None;
                self.needs_redraw = true;
            }
            return true;
        }
        if self.usb_prompt.is_some() {
            if matches!(input, TextInput::Dismiss) {
                self.usb_prompt = None;
                self.needs_redraw = true;
            }
            return true;
        }
        if self.drawer.is_some() {
            // Nothing to type into, and the screen below doesn't get it: the
            // rest is left to the simulator's shortcuts.
            let dismiss = matches!(input, TextInput::Dismiss);
            if dismiss {
                self.close_drawer();
            }
            return dismiss;
        }
        let mut consumed = false;
        self.with_screen(|screen, cx| {
            consumed = screen.on_text_input(input, cx);
            Action::None
        });
        self.needs_redraw |= consumed;
        consumed
    }

    /// The next time `on_tick` should run, if any.
    pub fn deadline(&self) -> Option<Instant> {
        if self.asleep {
            return None;
        }
        let screen = self.stack.last().and_then(|s| s.deadline());
        let idle = self.stack.last().filter(|s| s.has_idle_work()).map(|_| Instant::now());
        let drawer = self.drawer.as_ref().and_then(TopDrawer::deadline);
        let dark = self.dark_pending.map(|(_, due)| due);
        [screen, idle, drawer, self.toast.as_ref().map(|t| t.until), self.wake_cleanup, dark, self.screenshot_due]
            .into_iter()
            .flatten()
            .min()
    }

    pub fn on_tick(&mut self, now: Instant) {
        if self.asleep {
            return;
        }
        // A pending redraw (usually input) is presented before more layout.
        if !self.needs_redraw
            && let Some(screen) = self.stack.last_mut().filter(|s| s.has_idle_work())
        {
            self.needs_redraw |= screen.on_idle(&mut self.text);
        }
        if self.wake_cleanup.is_some_and(|due| now >= due) {
            self.wake_cleanup = None;
            // The panel's bottom tenth, wherever it is on the canvas.
            let (cw, ch) = (self.canvas.width() as i32, self.canvas.height() as i32);
            let (pw, ph) = self.orientation.screen_size(cw as u32, ch as u32);
            let height = (ph as i32).div_euclid(10) + 1;
            let strip = Rect::new(0, ph as i32 - height, pw as i32, height);
            let rect = self.orientation.panel_to_canvas(strip, cw, ch);
            self.forced.push(Update { rect, mode: RefreshMode::Ui });
            self.needs_redraw = true;
        }
        // Fire before the toast expires, so the shot frame has neither
        // toast nor drawer.
        if self.screenshot_due.is_some_and(|due| now >= due) {
            self.screenshot();
        }
        if self.toast.as_ref().is_some_and(|t| now >= t.until) {
            self.toast = None;
            self.needs_redraw = true;
        }
        self.drawer_tick(now);
        if let Some((dark, due)) = self.dark_pending
            && (now >= due || !self.stack.last().is_some_and(|s| s.waiting_for_dark()))
        {
            self.commit_dark_switch(dark);
        }
        if self.stack.last().and_then(|s| s.deadline()).is_some_and(|d| now >= d) {
            self.with_screen(|screen, cx| screen.on_tick(cx));
        }
    }

    pub fn busy(&self) -> bool {
        self.dark_pending.is_some()
            || self.report.is_some()
            || self.screenshot.is_some()
            || self.screenshot_due.is_some()
            || self.stack.last().is_some_and(|s| s.busy())
            || self.net.as_ref().is_some_and(|n| n.busy())
    }

    pub fn has_pending_work(&self) -> bool {
        !self.asleep && self.stack.last().is_some_and(|s| s.has_pending_work())
    }

    pub fn run_pending_work(&mut self) {
        self.needs_redraw = true;
        self.with_screen(|screen, cx| screen.run_pending_work(cx));
    }

    pub fn on_background(&mut self) {
        // Asleep, nothing is picked up: a finished report's toast would run
        // out unseen. `on_wake` calls this right after clearing `asleep`, so
        // a report that finished meanwhile shows its toast on waking.
        if self.asleep {
            return;
        }
        self.sync_drawer();
        self.finish_report();
        self.finish_screenshot();
        self.finish_sync();
        self.with_screen(|screen, cx| {
            screen.on_background(cx);
            Action::None
        });
        self.finish_dark_wait_if_ready();
    }
    /// True once after a frame that showed a page turn.
    pub fn take_page_turn(&mut self) -> bool {
        self.stack.last_mut().is_some_and(|s| s.take_page_turn())
    }

    pub fn after_present(&mut self) {
        let covered = self.drawer.is_some()
            || self.exit_prompt.is_some()
            || self.usb_prompt.is_some()
            || !self.notices.is_empty();
        if let Some(s) = self.stack.last_mut() {
            s.set_covered(covered);
            s.after_present();
        }
    }
    /// Refuse a normal exit if durable saves failed, so the error remains
    /// visible and the reader can retry rather than silently losing its place.
    pub fn on_quit(&mut self) -> bool {
        if let Some(e) = self.stack.iter_mut().find_map(|s| s.on_quit().err()) {
            log::error!("exit: {e:#}");
            self.refuse_exit(e.to_string());
            return false;
        }
        // Save first: a failed save must keep both the app and SSH available.
        if std::mem::take(&mut self.stop_ssh_on_exit)
            && let Err(e) = crate::platform::ssh::stop()
        {
            log::error!("stopping SSH on exit: {e:#}");
            self.refuse_exit(self.l10n.t("exit-stop-ssh-failed").into_owned());
            return false;
        }
        true
    }

    /// Best-effort flush before handing the screen to the Kindle's PIN dialog.
    /// Never refuses exit: the device is asleep (`app.asleep == true`), so a
    /// refused exit cannot draw a toast or accept input and would freeze wake.
    pub fn on_passcode_exit(&mut self, code: i32) {
        self.exit_with(code);
        for s in &mut self.stack {
            if let Err(e) = s.on_quit() {
                log::error!("passcode exit: {e:#}");
            }
        }
    }

    /// Undoes everything a confirmed exit set, whichever step refused it.
    fn refuse_exit(&mut self, message: String) {
        self.toast = Some(Toast::new(message, None, Instant::now()));
        self.exit = false;
        // A launcher code left behind would turn a later plain exit into it.
        self.exit_code = None;
        self.stop_ssh_on_exit = false;
        // Screens that were waiting to exit stop waiting, so input is read again.
        self.stack.iter_mut().for_each(|s| s.exit_refused());
        if let Some(prompt) = &mut self.exit_prompt {
            prompt.set_stopping(false);
        }
        self.needs_redraw = true;
    }
    pub fn light_request(&mut self) -> Option<Frontlight> {
        self.light_request.take()
    }

    pub fn dark_refresh_request(&mut self) -> Option<DarkRefresh> {
        self.dark_refresh_request.take()
    }

    /// The page turn animation for the frame just made; taken every frame,
    /// so it never outlives it.
    pub fn take_swipe(&mut self) -> Option<TurnDirection> {
        self.swipe.take()
    }

    pub fn auto_rotate_request(&mut self) -> Option<bool> {
        self.auto_rotate_request.take()
    }

    /// Auto brightness switched on or off, for the platform (`main.rs`).
    pub fn auto_brightness_request(&mut self) -> Option<bool> {
        self.auto_brightness_request.take()
    }

    /// A brightness dragged with auto brightness on, for the platform
    /// (`Platform::set_auto_level`).
    pub fn auto_level_request(&mut self) -> Option<u8> {
        self.auto_level_request.take()
    }

    /// Whether the Light slider is on screen with auto brightness moving it:
    /// the platform then follows the level more closely.
    pub fn auto_light_shown(&self) -> bool {
        self.auto_brightness && self.drawer.is_some()
    }

    /// Auto brightness at startup (the platform was told already, before the
    /// sensor probe lands; the backend gates on it). No save, no request:
    /// startup passes the saved value.
    pub fn set_auto_brightness(&mut self, on: bool) {
        self.auto_brightness = on;
    }

    /// The drawer's Auto button: save the choice and tell the platform. A
    /// failed save puts the button back, like the drawer's other two-state
    /// tiles.
    pub(super) fn set_auto_brightness_from_drawer(&mut self, on: bool) {
        log::info!("auto brightness {} (Auto button)", if on { "on" } else { "off" });
        self.end_ambient_window();
        self.auto_brightness = on;
        self.auto_brightness_request = Some(on);
        self.auto_settling = !on;
        let saved = self
            .services
            .as_ref()
            .map_or(Ok(()), |services| services.store.update_settings(|s| s.auto_brightness = on).map(|_| ()));
        if let Err(e) = saved {
            log::error!("saving auto brightness: {e:#}");
            self.toast = Some(Toast::new(self.l10n.t("toast-save-auto-brightness-failed"), None, Instant::now()));
            self.needs_redraw = true;
            if let Some(drawer) = &mut self.drawer {
                drawer.set_auto_brightness(!on);
            }
            // Keep the app's state where the button now is; the platform was
            // told `on`, so tell it back.
            self.auto_brightness = !on;
            self.auto_brightness_request = Some(!on);
            self.auto_settling = on;
        }
    }

    /// Whether auto brightness is on.
    #[cfg(test)]
    pub fn auto_brightness(&self) -> bool {
        self.auto_brightness
    }

    /// A drag moved the brightness. With auto brightness on, the platform gets
    /// the level apart from `light_request`, whose brightness it drops then.
    fn brightness_dragged(&mut self, from: u8, to: u8) {
        // A level of the user's own from here on.
        self.auto_settling = false;
        if self.auto_brightness {
            self.auto_level_request = Some(to);
            let from = self.auto_dragged.map_or(from, |(first, _)| first);
            self.auto_dragged = Some((from, Instant::now()));
        }
    }

    /// Turns auto brightness off when the light is switched by its label, or
    /// when the Kindle refused it: the setting is saved, the platform told,
    /// and the button turned off in the open drawer.
    fn switch_auto_brightness_off(&mut self, why: &str) {
        // A level of the user's own from here on.
        self.auto_settling = false;
        if !self.auto_brightness {
            return;
        }
        log::info!("auto brightness off ({why})");
        self.end_ambient_window();
        self.auto_brightness = false;
        self.auto_brightness_request = Some(false);
        if let Some(drawer) = &mut self.drawer
            && drawer.set_auto_brightness(false)
        {
            self.needs_redraw = true;
        }
        if let Some(services) = &self.services
            && let Err(e) = services.store.update_settings(|s| s.auto_brightness = false)
        {
            log::error!("saving auto brightness: {e:#}");
            self.toast = Some(Toast::new(self.l10n.t("toast-save-auto-brightness-failed"), None, Instant::now()));
            self.needs_redraw = true;
        }
    }

    /// The Kindle didn't turn its auto brightness on: the button goes off
    /// again, and a message says why.
    pub fn on_auto_brightness_refused(&mut self) {
        if !self.auto_brightness {
            return;
        }
        self.switch_auto_brightness_off("the Kindle refused it");
        self.toast = Some(Toast::new(self.l10n.t("toast-auto-brightness-refused"), None, Instant::now()));
        self.needs_redraw = true;
    }

    /// The level auto brightness has the light at, every few seconds while
    /// it's on. Asleep, off or while the Light slider is held it does nothing:
    /// releasing the slider would report the old value as a drag. Just after
    /// a drag it does nothing either: the sample may be from before the write.
    /// (A queued sample after sleep is dropped here.)
    pub fn on_auto_light(&mut self, sample: Sample) {
        if self.asleep || !self.auto_brightness || self.drawer.as_ref().is_some_and(|d| d.light_dragging()) {
            return;
        }
        if self.auto_dragged.is_some_and(|(_, moved)| moved.elapsed() < AUTO_DRAG_SETTLE) {
            return;
        }
        self.ambient.add(sample);
        if let Some((from, _)) = self.auto_dragged.take() {
            let to = self.frontlight.map_or(0, |light| light.brightness);
            log::info!("ambient: dragged {from}→{to} with auto on; the Kindle has it at {}", sample.level);
        }
        if let Some((from, to)) = self.follow_light(sample.level) {
            let lux = sample.lux.map_or_else(|| "?".into(), |lux| lux.to_string());
            log::info!("ambient: the Kindle moved the light {from}→{to} (lux {lux})");
        }
        let now = Instant::now();
        if self.ambient_last_summary.is_none_or(|last| now.duration_since(last) >= Duration::from_secs(60))
            && let Some(line) = self.ambient.take_line()
        {
            log::info!("{line}");
            self.ambient_last_summary = Some(now);
        }
    }

    /// The level the light was left at as auto brightness went off. Samples
    /// are seconds apart, so the last one may be older. Not once the user
    /// moved the light since.
    pub fn on_light_level(&mut self, level: u8) {
        if std::mem::take(&mut self.auto_settling) && !self.asleep {
            self.follow_light(level);
        }
    }

    /// Takes in a brightness the Kindle chose: `app.frontlight` (warmth kept)
    /// and an open drawer's Light slider. Never asks for it back: a write
    /// would compete with the Kindle's auto brightness. Says what changed.
    fn follow_light(&mut self, level: u8) -> Option<(u8, u8)> {
        let light = self.frontlight.as_mut()?;
        let level = level.min(self.light_range.brightness);
        let from = std::mem::replace(&mut light.brightness, level);
        if from == level {
            return None;
        }
        if self.drawer.as_mut().is_some_and(|drawer| drawer.set_light_level(level)) {
            self.needs_redraw = true;
        }
        Some((from, level))
    }

    /// Logs the samples so far and starts a new `ambient:` summary window,
    /// whose first sample is logged at once: a short use of Auto still shows
    /// in a problem report.
    fn end_ambient_window(&mut self) {
        self.auto_dragged = None;
        if let Some(line) = self.ambient.take_line() {
            log::info!("{line}");
        }
        self.ambient = Window::default();
        self.ambient_last_summary = None;
    }

    /// True once after the Sleep tile: the platform should put the device
    /// to sleep (`Platform::request_sleep`).
    pub fn take_sleep_request(&mut self) -> bool {
        std::mem::take(&mut self.sleep_request)
    }

    /// The device didn't go to sleep when the Sleep tile asked.
    pub fn on_sleep_refused(&mut self, why: SleepRefusal) {
        let downloading = self.services.as_ref().is_some_and(|s| s.store.updates().keeping_awake());
        let message = match why {
            SleepRefusal::KeptAwake if downloading => self.l10n.t("sleep-refused-downloading").into_owned(),
            SleepRefusal::KeptAwake => self.l10n.t("sleep-refused-kept-awake").into_owned(),
            SleepRefusal::Failed => {
                self.l10n.fmt("sleep-refused-failed", &[("device", crate::platform::device_name().into())])
            }
        };
        if let Some(area) = self.sleep_drawer.take() {
            self.flash_drawer_area(area);
        }
        self.toast = Some(Toast::new(message, None, Instant::now()));
        self.needs_redraw = true;
    }

    /// The drawer's problem report, once built: a toast names the file, in
    /// `verso/reports/` (the path doesn't fit a 6" toast).
    fn finish_report(&mut self) {
        let Some(result) = self.report.as_ref().and_then(crate::report::Building::finished) else { return };
        self.report = None;
        let message = match result {
            Ok(filename) => self.l10n.fmt("report-saved", &[("name", filename.into())]),
            Err(e) => {
                log::error!("creating problem report: {e:#}");
                self.l10n.t("report-failed").into_owned()
            }
        };
        self.toast = Some(Toast::new(message, None, Instant::now()));
        self.needs_redraw = true;
    }

    pub fn on_sleep(&mut self) {
        // Cancel captures before dropping raw touch state, including overlays.
        self.on_gesture(Gesture::Cancel(crate::geom::Point::default()));
        self.drop_drawer();
        self.sleep_drawer = None;
        // The requested frame never drew; the wake frame is a different screen.
        self.screenshot_pending = false;
        // `end_countdown` drops the pill too: `Instant` doesn't advance across
        // suspend, so it would otherwise linger after waking.
        self.end_countdown();
        if let Some((dark, _)) = self.dark_pending.take() {
            self.canvas.set_dark(dark);
        }
        // Before the reader's send for sleep: that one waits for a *Sync now*
        // under way to stop.
        if let Some(sync) = self.services.as_ref().and_then(|services| services.store.sync_started()) {
            sync.sleeping();
        }
        for s in &mut self.stack {
            s.on_sleep();
        }
        if let Some(services) = &self.services {
            services.wifi.sleep();
        }
        self.asleep = true;
        self.auto_settling = false;
        self.end_ambient_window();
        self.touch_down = false;
        // Waking reads the sensor again.
        (self.held, self.turn) = (None, None);
        self.wake_cleanup = None;
    }

    /// Draws the sleep screen. Verso always draws its own: handing the
    /// screen to Amazon's sleep screen showed Amazon's UI for a moment,
    /// which looked like Verso had crashed.
    pub fn draw_sleep_screen(&mut self) {
        // The cover stays portrait, like Amazon's sleep screen. On a portrait
        // canvas it stands up the way the device is held (upside down on the
        // panel in `PortraitFlipped`); on a landscape one it is turned back
        // against the canvas's quarter turn, so it stands upright on the panel.
        let (cover_w, cover_h) = self.orientation.screen_size(self.canvas.width(), self.canvas.height());
        let art = self.stack.iter_mut().rev().find_map(|s| s.sleep_art(cover_w, cover_h));
        let bounds = self.canvas.bounds();
        match art {
            Some(SleepArt::Picture(picture, background)) => {
                // White and black as the panel shows them. Transparent keeps
                // the awake frame, still on the canvas, under the picture.
                let flip = if self.canvas.is_dark() { 0xff } else { 0 };
                match background {
                    SleepBackground::Transparent => {}
                    SleepBackground::White => self.canvas.fill(0xff ^ flip),
                    SleepBackground::Black => self.canvas.fill(flip),
                }
                let picture = match self.orientation {
                    Orientation::Landscape => picture.rotate90(),
                    Orientation::LandscapeFlipped => picture.rotate270(),
                    Orientation::Portrait | Orientation::PortraitFlipped => picture,
                };
                picture.draw(&mut self.canvas, bounds);
            }
            Some(SleepArt::Cover(cover)) => {
                self.canvas.fill(PAPER);
                let cover = match self.orientation {
                    Orientation::Landscape => cover.rotate90(),
                    Orientation::LandscapeFlipped => cover.rotate270(),
                    Orientation::Portrait | Orientation::PortraitFlipped => cover,
                };
                cover.blit(&mut self.canvas, bounds);
            }
            Some(SleepArt::Title { title, authors }) => {
                self.canvas.fill(PAPER);
                self.draw_sleep_title(&title, &authors);
            }
            None => {
                self.canvas.fill(PAPER);
                self.draw_sleep_title("Verso", "");
            }
        }
        self.diff.mark_canvas_as_baseline();
        self.kept_dirty = true;
    }

    /// The sleep screen is on the panel.
    pub fn after_sleep_present(&mut self) {
        for s in &mut self.stack {
            s.after_sleep_present();
        }
    }

    /// The title and authors, centred on the page as it is held.
    fn draw_sleep_title(&mut self, title: &str, authors: &str) {
        let t = &self.theme;
        let bounds = self.canvas.bounds();
        let w = bounds.w - 2 * t.mm(12.0);
        let (title_style, authors_style) = (t.title, t.body.gray(INK2));
        let mut height = |s: &str, style| self.text.measure(s, style, Some(w as f32)).1.ceil() as i32;
        let title_h = height(title, title_style);
        let gap = if authors.is_empty() { 0 } else { t.mm(4.0) };
        let authors_h = if authors.is_empty() { 0 } else { height(authors, authors_style) };
        let top = bounds.y + (bounds.h - title_h - gap - authors_h).max(0) / 2;
        let x = bounds.x + (bounds.w - w) / 2;
        let mut hints = Vec::new();
        let mut cx = DrawCx::new(&mut self.canvas, &mut self.text, &mut self.icons, t, self.l10n, &mut hints);
        cx.paragraph(title, title_style, Rect::new(x, top, w, title_h), HAlign::Center);
        if !authors.is_empty() {
            cx.paragraph(authors, authors_style, Rect::new(x, top + title_h + gap, w, authors_h), HAlign::Center);
        }
    }

    fn update_prelayout(&mut self) {
        for screen in &mut self.stack {
            screen.update_prelayout(self.battery);
        }
    }

    /// Keeps the reading for the next frame, and redraws only when something
    /// on screen shows it: a frame that changes nothing still copies the
    /// diff baseline.
    pub fn set_battery(&mut self, battery: Option<Battery>) {
        if self.battery != battery {
            let charging_changed = self.battery.map(|b| b.charging) != battery.map(|b| b.charging);
            self.battery = battery;
            if charging_changed {
                self.update_prelayout();
            }
            if self.drawer.is_some() || self.stack.last().is_none_or(|s| s.shows_live_battery()) {
                self.needs_redraw = true;
            }
        }
    }

    /// Delivers an asynchronous startup frontlight reading without overwriting
    /// a value already set by the user. The reading also says whether the
    /// device has an ambient light sensor, recorded in the store either way.
    pub fn set_initial_frontlight(&mut self, reading: StartupLight) {
        if reading.sensor
            && let Some(services) = &self.services
        {
            services.store.set_has_light_sensor();
            // A drawer opened before the probe landed gets its Auto button.
            if let Some(drawer) = self.drawer.take() {
                self.drawer = Some(drawer.with_auto_brightness(&self.theme, Some(self.auto_brightness)));
                self.needs_redraw = true;
            }
        }
        if self.frontlight.is_none()
            && let Some(light) = reading.light
        {
            self.frontlight = Some(light);
            if let Some(drawer) = &mut self.drawer
                && drawer.set_frontlight(&self.theme, light)
            {
                self.needs_redraw = true;
            }
            self.on_background();
        }
    }

    /// Returns true when connection state changes, so the caller can discard
    /// the raw gesture that may have started before this modal appeared/closed.
    pub fn on_usb(&mut self, connected: bool) -> bool {
        if connected == self.usb_connected {
            return false;
        }
        self.usb_connected = connected;
        if !self.asleep {
            self.on_gesture(Gesture::Cancel(crate::geom::Point::default()));
        }
        self.usb_prompt = connected.then(|| {
            Box::new(crate::screens::prompts::UsbPrompt::new(&self.theme, self.canvas.bounds(), self.l10n))
                as Box<dyn Screen>
        });
        self.needs_redraw = true;
        true
    }

    pub fn schedule_wake_cleanup(&mut self) {
        if !self.asleep {
            self.wake_cleanup = Some(Instant::now() + Duration::from_millis(1500));
        }
    }

    pub fn on_wake(&mut self) {
        self.asleep = false;
        let now = Instant::now();
        for s in &mut self.stack {
            s.on_wake(now);
        }
        self.on_background();
        // A sleep with Wi-Fi off can leave positions waiting. With a book open
        // the reader's wake pull sends them; otherwise this does.
        if let Some(services) = &self.services
            && services.store.settings().progress_sync.sends_automatically()
            && services.store.sync().open().is_none()
        {
            use crate::sync::service::{Job, Trigger};
            services.store.sync().send(Job::Flush { trigger: Trigger::Wake, battery: self.battery });
        }
        // Sleep turned Wi-Fi off and its holds stopped counting; a running SSH
        // server holds it again, so the Kindle can still be reached.
        if let Some(services) = &self.services {
            services.wifi.keep(crate::platform::ssh::SSH_HOLD, services.net.ssh_status().running);
        }
        self.refresh_all(RefreshMode::Full);
        // Use a bounded cleanup on every wake; firmware hibernation detection is
        // inconsistent on PW6, and this avoids reading Amazon's private state.
        self.schedule_wake_cleanup();
    }

    /// A screen is about to go on top of the current one.
    fn cover_top(&mut self) {
        if let Some(screen) = self.stack.last_mut() {
            screen.set_covered(true);
        }
    }

    /// Help's guide row (`Action::OpenUserGuide`): Settings pops back to
    /// the Books screen at the stack's bottom. When the guide is already
    /// the open book it just comes back on top; otherwise Books leaves the
    /// book open under Settings and opens the guide, and a book that
    /// wouldn't save keeps Settings where it is.
    fn open_user_guide(&mut self) {
        if self.stack.len() < 2 {
            return;
        }
        let guide_open = self.relayout_state().open_book.as_deref() == Some(crate::guide::ID);
        if !guide_open {
            // The Books screen at the stack's bottom leaves its book and
            // opens the guide; a book that wouldn't save keeps Settings.
            let dark = self.dark_mode();
            if !self.with_event_cx(dark, |cx, stack| stack[0].open_user_guide(cx)) {
                return;
            }
        }
        for screen in self.stack.iter_mut().skip(1) {
            screen.on_leave();
        }
        self.stack.truncate(1);
        self.with_screen(|screen, cx| {
            screen.on_return(cx);
            Action::None
        });
        self.needs_redraw = true;
    }

    /// A catalogue sheet's *Open* (`Action::OpenBook`): pop back to the
    /// Books screen at the stack's bottom and open the book there, the
    /// normal way. Books hasn't applied the worker's snapshot with the
    /// download yet, so the carried `Book` is what opens. When the book
    /// can't open (it's gone, or its saved state couldn't be read), the
    /// catalogue comes back on top with the gone message, and its sheet
    /// offers *Download* again.
    fn open_downloaded(&mut self, book: crate::library::Book) {
        if self.stack.len() < 2 {
            return;
        }
        // The catalogue stays under Books while it tries, so a failure
        // leaves the stack as it was (its sheet still open).
        let dark = self.dark_mode();
        let opened = self.with_event_cx(dark, |cx, stack| stack[0].open_book(&book, cx));
        if opened {
            for screen in self.stack.iter_mut().skip(1) {
                screen.on_leave();
            }
            self.stack.truncate(1);
            self.with_screen(|screen, cx| {
                screen.on_return(cx);
                Action::None
            });
            self.needs_redraw = true;
        } else {
            // Books couldn't open it (its toast already explains why,
            // where it has one): back on the catalogue, say it's gone so
            // the sheet's *Download* again is the way on.
            if self.toast.is_none() {
                let message = self.l10n.t("catalog-book-gone").into_owned();
                self.toast = Some(crate::ui::widgets::Toast::new(message, None, Instant::now()));
            }
            self.needs_redraw = true;
        }
    }

    /// Runs `f` with a fresh `EventCx` for `dark` and the screen stack, so
    /// a closure can reach a stack screen while holding the context (the
    /// fields the context borrows are disjoint from the stack).
    fn with_event_cx<R>(&mut self, dark: bool, f: impl FnOnce(&mut EventCx, &mut Vec<Box<dyn Screen>>) -> R) -> R {
        let mut cx = EventCx {
            theme: &self.theme,
            screen: self.canvas.bounds(),
            l10n: self.l10n,
            now: Instant::now(),
            battery: self.battery,
            toast: &mut self.toast,
            forced: &mut self.forced,
            needs_redraw: &mut self.needs_redraw,
            swipe: &mut self.swipe,
            dark,
        };
        f(&mut cx, &mut self.stack)
    }

    fn with_screen(&mut self, f: impl FnOnce(&mut dyn Screen, &mut EventCx) -> Action) {
        let dark = self.dark_mode();
        let action = self.with_event_cx(dark, |cx, stack| stack.last_mut().map(|screen| f(screen.as_mut(), cx)));
        if let Some(action) = action {
            self.apply(action);
        }
    }

    fn apply(&mut self, action: Action) {
        match action {
            Action::None => {}
            Action::Push(screen) => {
                self.cover_top();
                self.stack.push(screen);
                self.needs_redraw = true;
                self.screen_changed = true;
            }
            Action::PushAll(screens) => {
                self.cover_top();
                self.stack.extend(screens);
                self.needs_redraw = true;
                self.screen_changed = true;
            }
            Action::Pop => {
                self.needs_redraw = true;
                if self.stack.len() == 1 {
                    self.request_exit();
                } else {
                    self.stack.last_mut().expect("popped screen").on_leave();
                    self.stack.pop();
                    self.screen_changed = true;
                    self.with_screen(|screen, cx| {
                        screen.on_return(cx);
                        Action::None
                    });
                    self.on_background();
                }
            }
            Action::Exit => self.request_exit(),
            Action::ExitWith(code) => {
                self.exit = true;
                self.exit_code = Some(code);
            }
            Action::Orientation(o) => self.lock_orientation(o),
            Action::DarkMode(dark) => self.switch_dark(dark),
            // Only the waveforms change, from the next frame: the pixels on
            // screen stay right, so nothing flashes.
            Action::DarkRefresh(dark) => self.dark_refresh_request = Some(dark),
            Action::PrelayoutChanged => self.update_prelayout(),
            Action::AutoRotate(mode) => self.auto_rotate_changed(mode),
            Action::UiFont(font) => {
                self.relayout_blocked = false;
                self.ui_font_request = Some(font);
            }
            Action::Language => {
                self.relayout_blocked = false;
                self.language_request = true;
            }
            Action::OpenTopDrawer => self.open_drawer(),
            Action::OpenSettings(page) => self.open_settings(page),
            Action::OpenUserGuide => self.open_user_guide(),
            Action::OpenBook(book) => self.open_downloaded(*book),
        }
        self.finish_dark_wait_if_ready();
    }
}

#[cfg(test)]
mod tests;
