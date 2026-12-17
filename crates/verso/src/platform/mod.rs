//! The boundary between Verso and the device. Everything above this module is
//! the same on the Kindle, the Kobo and in the desktop simulator.

use std::sync::OnceLock;
use std::time::{Duration, Instant};

use anyhow::Result;

use crate::geom::{Point, Rect};
use crate::gfx::{Canvas, ColorMode};

#[cfg_attr(not(feature = "kindle"), allow(dead_code))]
pub mod ambient;
pub mod awake;
pub mod bluetooth;
#[cfg(feature = "desktop")]
mod desktop;
#[cfg(any(feature = "kindle", feature = "kobo"))]
mod eink;
#[cfg(any(feature = "kindle", feature = "kobo", test))]
pub mod firewall;
#[cfg(any(feature = "kindle", feature = "kobo", test))]
#[cfg_attr(not(any(feature = "kindle", feature = "kobo")), allow(dead_code))]
mod flash;
#[cfg(any(feature = "kindle", feature = "kobo", test))]
#[cfg_attr(not(any(feature = "kindle", feature = "kobo")), allow(dead_code))]
mod framebuffer;
#[cfg(feature = "desktop")]
mod headless;
#[cfg(any(feature = "kindle", feature = "kobo", test))]
#[cfg_attr(not(any(feature = "kindle", feature = "kobo")), allow(dead_code))]
mod input_scan;
#[cfg(feature = "desktop")]
mod kaleido;
#[cfg(feature = "kindle")]
mod kindle;
#[cfg(any(feature = "kindle", test))]
#[cfg_attr(not(feature = "kindle"), allow(dead_code))]
mod kindle_light;
#[cfg(any(feature = "kindle", test))]
#[cfg_attr(not(feature = "kindle"), allow(dead_code))]
mod kindle_profiles;
#[cfg(feature = "kobo")]
mod kobo;
#[cfg(any(feature = "kobo", test))]
#[cfg_attr(not(feature = "kobo"), allow(dead_code))]
mod kobo_light;
#[cfg(any(feature = "kobo", test))]
#[cfg_attr(not(feature = "kobo"), allow(dead_code))]
mod kobo_power;
#[cfg(any(feature = "kobo", test))]
#[cfg_attr(not(feature = "kobo"), allow(dead_code))]
mod kobo_profiles;
#[cfg(any(feature = "kobo", test))]
#[cfg_attr(not(feature = "kobo"), allow(dead_code))]
mod kobo_sleep;
#[cfg(any(feature = "kobo", test))]
#[cfg_attr(not(feature = "kobo"), allow(dead_code))]
mod kobo_wifi;
#[cfg(any(feature = "kindle", test))]
#[cfg_attr(not(feature = "kindle"), allow(dead_code))]
mod light_trace;
#[cfg(any(feature = "kindle", feature = "kobo"))]
pub mod mdns;
#[cfg_attr(not(feature = "kindle"), allow(dead_code))]
mod motion;
#[cfg(any(feature = "kindle", test))]
mod power;
#[cfg(any(feature = "kindle", feature = "kobo", test))]
#[cfg_attr(not(any(feature = "kindle", feature = "kobo")), allow(dead_code))]
mod process;
#[cfg(any(feature = "kindle", feature = "kobo", test))]
#[cfg_attr(not(any(feature = "kindle", feature = "kobo")), allow(dead_code))]
mod remote;
#[cfg(feature = "desktop")]
mod sim_device;
pub mod ssh;
pub mod storage;
pub mod sysinfo;
#[cfg(any(feature = "kindle", feature = "kobo", test))]
#[cfg_attr(not(any(feature = "kindle", feature = "kobo")), allow(dead_code))]
mod touch;
pub mod waveform;
pub use waveform::{DarkPictures, DarkRefresh, TurnDirection};
pub mod wifi;

/// A Wi-Fi, Bluetooth or SSH switch that failed, shown as a toast.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NetError {
    WifiOff,
    WifiOn,
    /// The Bluetooth thread didn't start.
    BluetoothSwitch,
    BluetoothOn,
    BluetoothOff,
    /// The Wi-Fi and SSH thread didn't start.
    WifiOrSsh,
    /// Turning Wi-Fi off stopped at SSH, which wouldn't stop.
    SshStopWifiLeftOn,
    SshStart,
    SshStop,
}

/// How an area of the e-ink screen should be refreshed. The app states its
/// intent; each backend picks the matching waveform. Ordered from weakest to
/// strongest: when areas overlap, the stronger mode wins.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RefreshMode {
    /// Fastest, black and white only, may leave slight ghosting. Button feedback.
    Fast,
    /// Clean grayscale without a flash. Menus and screen changes.
    Ui,
    /// Tuned for text. Page turns.
    Page,
    /// Pictures: covers and image pages. The same as `Full` in light mode;
    /// in dark mode only the changed pixels flash, so the black around a
    /// picture stays black.
    Clean,
    /// Full flash that clears all ghosting. Wake, switches, explicit refresh.
    Full,
}

/// A part of the screen to update, and how.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Update {
    pub rect: Rect,
    pub mode: RefreshMode,
}

/// Which way the user holds the device, named after where its top edge is.
/// The Paperwhite's panel is portrait and can't rotate in hardware, so the
/// app draws on a canvas the way the reader sees it and the copy to the
/// screen turns it (`Canvas::copy_gray_oriented`).
///
/// An unknown saved value (a newer build's, after a rollback) fails only
/// this field: `settings.json` is read field by field then.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Orientation {
    #[default]
    Portrait,
    /// The device turned a quarter turn clockwise: its top edge on the right.
    /// Canvas pixel (x, y) is panel pixel (y, canvas width - 1 - x).
    Landscape,
    /// Upside down. Canvas pixel (x, y) is panel pixel (w - 1 - x, h - 1 - y).
    PortraitFlipped,
    /// A quarter turn counter-clockwise: the top edge on the left. Canvas
    /// pixel (x, y) is panel pixel (canvas height - 1 - y, x).
    LandscapeFlipped,
}

/// An edge of the screen as the reader sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Top,
    Right,
    Bottom,
    Left,
}

impl Edge {
    pub const ALL: [Self; 4] = [Self::Top, Self::Right, Self::Bottom, Self::Left];
}

impl Orientation {
    pub const ALL: [Self; 4] = [Self::Portrait, Self::Landscape, Self::PortraitFlipped, Self::LandscapeFlipped];

    pub fn is_landscape(self) -> bool {
        matches!(self, Self::Landscape | Self::LandscapeFlipped)
    }

    /// Turned 180° from `Portrait` or `Landscape`.
    pub fn is_flipped(self) -> bool {
        matches!(self, Self::PortraitFlipped | Self::LandscapeFlipped)
    }

    /// The orientation in which `edge` of this one's canvas, as the reader
    /// sees it now, becomes the top. From `Portrait`, the left edge gives
    /// `Landscape` (the device turned clockwise).
    pub fn with_top(self, edge: Edge) -> Self {
        // Quarter turns clockwise, for both.
        let turns = |o| match o {
            Self::Portrait => 0,
            Self::Landscape => 1,
            Self::PortraitFlipped => 2,
            Self::LandscapeFlipped => 3,
        };
        let by = match edge {
            Edge::Top => 0,
            Edge::Left => 1,
            Edge::Bottom => 2,
            Edge::Right => 3,
        };
        match (turns(self) + by) % 4 {
            0 => Self::Portrait,
            1 => Self::Landscape,
            2 => Self::PortraitFlipped,
            _ => Self::LandscapeFlipped,
        }
    }

    /// The app's screen size for a panel of `width`×`height` (its native,
    /// unrotated size). Also the panel's size for a canvas of that size.
    pub fn screen_size(self, width: u32, height: u32) -> (u32, u32) {
        if self.is_landscape() { (height, width) } else { (width, height) }
    }

    /// The panel rectangle showing canvas rectangle `r` of a `cw`×`ch` canvas.
    pub fn canvas_to_panel(self, r: Rect, cw: i32, ch: i32) -> Rect {
        match self {
            Self::Portrait => r,
            Self::Landscape => Rect::new(r.y, cw - r.right(), r.h, r.w),
            Self::PortraitFlipped => Rect::new(cw - r.right(), ch - r.bottom(), r.w, r.h),
            Self::LandscapeFlipped => Rect::new(ch - r.bottom(), r.x, r.h, r.w),
        }
    }

    /// The canvas rectangle (canvas `cw`×`ch`) that panel rectangle `r`
    /// shows: the inverse of `canvas_to_panel`.
    pub fn panel_to_canvas(self, r: Rect, cw: i32, ch: i32) -> Rect {
        match self {
            Self::Portrait => r,
            Self::Landscape => Rect::new(cw - r.bottom(), r.x, r.h, r.w),
            Self::PortraitFlipped => Rect::new(cw - r.right(), ch - r.bottom(), r.w, r.h),
            Self::LandscapeFlipped => Rect::new(r.y, ch - r.right(), r.h, r.w),
        }
    }
}

/// Static facts about the screen, in the app's orientation.
#[derive(Clone, Debug)]
pub struct DeviceInfo {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub dpi: u32,
    /// How the app's canvas stores pixels: `Color32` only when the backend
    /// can show color.
    pub color: ColorMode,
}

/// The top step of the light controls, in the platform's own scale: on a
/// Kindle powerd's (`flIntensity` and `currentAmberLevel`), 0..=24 on every
/// model so far; on a Kobo `kobo_profiles::RANGE`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LightRange {
    pub brightness: u8,
    pub warmth: u8,
}

impl Default for LightRange {
    fn default() -> Self {
        Self { brightness: 24, warmth: 24 }
    }
}

/// What people call the device in Verso's text ("on the Kindle"): "Kindle",
/// "Kobo" or "Tolino". The platform sets it when it opens (the simulator
/// from its preset); until then, and in unit tests, it is the build's.
pub fn device_name() -> &'static str {
    DEVICE_NAME.get().copied().unwrap_or(if cfg!(feature = "kobo") { "Kobo" } else { "Kindle" })
}

static DEVICE_NAME: OnceLock<&'static str> = OnceLock::new();

/// Whose releases this device takes: the manifest it reads and the platform
/// its signature must name. A Kobo or Tolino build takes the Kobo's, a
/// Kindle build the Kindle's; the simulator takes its preset's, so a Kobo
/// preset checks the Kobo's releases.
pub fn release_platform() -> verso_update::Platform {
    let kobo = if cfg!(feature = "desktop") { device_name() != "Kindle" } else { cfg!(feature = "kobo") };
    if kobo { verso_update::Platform::Kobo } else { verso_update::Platform::Kindle }
}

/// Called once, before anything shows text; a later call is ignored.
#[cfg_attr(feature = "kindle", allow(dead_code))] // the build's default is right
fn set_device_name(name: &'static str) {
    if DEVICE_NAME.set(name).is_err() {
        log::warn!("device name already set; ignoring {name:?}");
    }
}

/// Another program (Amazon's UI) can draw over Verso's frame, so
/// `frame_watch` checks that it stayed on screen.
pub const SHARED_SCREEN: bool = cfg!(feature = "kindle");

/// What the app knows about the device model, beyond its screen.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DeviceModel {
    /// "Kindle Paperwhite 5 (2021)"; empty when the backend doesn't say.
    pub name: String,
    /// Nobody has confirmed that Verso works on this model yet: the
    /// untested-model notice shows once.
    pub untested: bool,
    /// The model's key in `Settings::untested_seen`.
    pub key: String,
    pub light_range: LightRange,
    /// It has page-turn buttons: Settings offers to swap them.
    pub page_buttons: bool,
    /// It reports double-taps on its frame as a key (the `gesture_tap`
    /// device of the Paperwhite 6 Signature Edition and the Colorsoft):
    /// Settings offers Double-tap to turn pages.
    pub frame_tap: bool,
    /// The panel has eclipse waveforms: Settings offers dark mode's Updates row.
    pub eclipse_waveforms: bool,
    /// It has a motion sensor with an orientation interrupt
    /// (`platform/motion.rs`): the drawer and Settings offer Auto-rotate.
    pub accelerometer: bool,
    /// The display controller can swipe a page turn across the panel
    /// (MediaTek): Settings offers Page turn animation.
    pub page_animation: bool,
    /// The light can't be read back (Kobo): Verso keeps its levels in
    /// `Settings::light` and sets them at start.
    pub keeps_light: bool,
}

/// The device has a screen or input Verso can't drive yet. The backend has
/// already said so on screen; Verso exits with
/// `EXIT_UNSUPPORTED` and the launcher saves a problem report.
#[derive(Debug)]
pub struct Unsupported(pub String);

impl std::fmt::Display for Unsupported {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "this {} isn't supported yet: {}", device_name(), self.0)
    }
}

impl std::error::Error for Unsupported {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TouchPhase {
    Down,
    Move,
    Up,
}

/// One finger's raw touch report, in screen pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Touch {
    /// Stays the same for one finger from Down to Up.
    pub id: i32,
    pub phase: TouchPhase,
    pub pos: Point,
    pub time: Instant,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[allow(dead_code)] // System events are produced by the Kindle backend.
pub enum Event {
    Touch(Touch),
    TextInput {
        input: TextInput,
        repeat: bool,
    },
    Background,
    /// The device is going to sleep: save state, stop drawing.
    Sleep,
    /// The device woke up: the screen may have been drawn over, redraw everything.
    Wake,
    /// Late firmware drawing after suspend or screensaver exit.
    WakeRepaint,
    /// Waking, the Kindle asks for its passcode, and sends `Wake` only once
    /// it's entered in its own PIN dialog, which can't show over Verso.
    Passcode,
    PowerChanged,
    Usb(bool),
    /// Asynchronous startup frontlight reading from hardware.
    Frontlight(StartupLight),
    /// While auto brightness runs, every few seconds: the level it picked
    /// (`Platform::set_auto_brightness`).
    AutoLight(ambient::Sample),
    /// Auto brightness just went off: the level it left the light at.
    LightLevel(u8),
    /// The Kindle didn't turn its auto brightness on.
    AutoBrightnessRefused,
    /// A page-turn button or remote was pressed, or the frame double-tapped
    /// (PgUp/PgDn and T in the simulator), already turned to the way the
    /// device is held.
    Key {
        action: KeyAction,
        from: KeyFrom,
    },
    /// Auto-rotate: the device is held another way (`Platform::set_auto_rotate`).
    Turned(Orientation),
    /// Leave the app (window closed, or a signal on the device).
    Quit,
    /// `Platform::request_sleep` didn't put the device to sleep.
    SleepRefused(SleepRefusal),
    /// The simulator's key for an in-app screenshot.
    #[cfg(feature = "desktop")]
    Screenshot,
}

/// What a wakeup of a backend's shared waker delivers. `wakes`: how many
/// wakeups its counter held. `sent`: what the threads that also send
/// something had (`Some(None)`: something read, nothing to deliver). Worker
/// threads send nothing, so a wakeup nothing explains is theirs:
/// `Background`. With several wakeups a worker's may be among them, so a
/// `Background` follows (the bool) what was sent.
#[cfg(any(feature = "kindle", test))]
#[cfg_attr(not(feature = "kindle"), allow(dead_code))]
pub fn after_wake(wakes: u64, sent: Option<Option<Event>>) -> (Option<Event>, bool) {
    match sent {
        None => (Some(Event::Background), false),
        Some(event) => (event, wakes > 1),
    }
}

/// Why the device didn't go to sleep when asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SleepRefusal {
    /// Something keeps it awake (powerd's `preventScreenSaver`), so powerd
    /// ignores the power button.
    KeptAwake,
    /// Asking failed (logged).
    #[cfg_attr(not(feature = "kindle"), allow(dead_code))] // the simulator can't fail
    Failed,
}

/// Where a page key came from, which decides the settings that apply.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyFrom {
    /// The device's own buttons: `Settings::swap_page_buttons` applies.
    Button,
    /// A remote, its virtual keyboard or the local port.
    #[cfg_attr(feature = "desktop", allow(dead_code))] // the simulator has none
    Remote,
    /// A double-tap on the frame: forward only, and only while
    /// `Settings::double_tap_turn` is on.
    FrameTap,
}

/// What a hardware button asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyAction {
    PageNext,
    PagePrev,
}

/// How a model's page-turn buttons use the page keys.
#[cfg(any(feature = "kindle", feature = "kobo", test))]
#[cfg_attr(not(any(feature = "kindle", feature = "kobo")), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageButtons {
    /// As FBInk's input scan names them: `KEY_PAGEUP` and `KEY_F23` go back,
    /// `KEY_PAGEDOWN`, `KEY_YEN` and `KEY_F24` (Kobo) forward. "Back" is
    /// the upper one, which a quarter turn clockwise (`Landscape`) moves to
    /// the right, where forward belongs, so the two swap. On the Forma and
    /// the Libras the buttons are on the right edge, `KEY_F23` the upper one.
    Named,
    /// The Oasis: the top button sends `KEY_PAGEUP` but goes forward, as in
    /// Amazon's reader and KOReader. `Landscape` moves it to the right of the
    /// bottom edge, still the forward side, so nothing swaps.
    Oasis,
}

impl KeyAction {
    /// The page-turn meaning of a Kindle button's evdev key code, held in
    /// `orientation` (remotes: `remote::page_key`). The flipped orientations
    /// swap what their unflipped counterparts do.
    #[cfg(any(feature = "kindle", feature = "kobo", test))]
    #[cfg_attr(not(any(feature = "kindle", feature = "kobo")), allow(dead_code))]
    pub fn from_evdev(code: u16, buttons: PageButtons, orientation: Orientation) -> Option<Self> {
        const KEY_PAGEUP: u16 = 104;
        const KEY_PAGEDOWN: u16 = 109;
        const KEY_YEN: u16 = 124;
        const KEY_F23: u16 = 193;
        const KEY_F24: u16 = 194;
        let named = match code {
            KEY_PAGEUP | KEY_F23 => Self::PagePrev,
            KEY_PAGEDOWN | KEY_YEN | KEY_F24 => Self::PageNext,
            _ => return None,
        };
        let upright = match (buttons, orientation.is_landscape()) {
            (PageButtons::Named, false) => named,
            (PageButtons::Named, true) | (PageButtons::Oasis, _) => named.reversed(),
        };
        // Turned 180°, the buttons swap ends.
        Some(if orientation.is_flipped() { upright.reversed() } else { upright })
    }

    pub fn reversed(self) -> Self {
        match self {
            Self::PageNext => Self::PagePrev,
            Self::PagePrev => Self::PageNext,
        }
    }

    /// Pages to move: +1 or -1.
    pub fn step(self) -> isize {
        match self {
            Self::PageNext => 1,
            Self::PagePrev => -1,
        }
    }
}

/// Single-line entry commands shared by hardware and touch keyboards.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TextInput {
    Insert(String),
    Backspace,
    Delete,
    Left,
    Right,
    Home,
    End,
    Clear,
    Submit,
    Dismiss,
}

/// A thread-safe way to interrupt a platform's blocking event wait.
#[derive(Clone)]
pub struct Waker(std::sync::Arc<dyn Fn() + Send + Sync>);

impl Waker {
    pub fn new(wake: impl Fn() + Send + Sync + 'static) -> Self {
        Self(std::sync::Arc::new(wake))
    }
    pub fn wake(&self) {
        (self.0)();
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frontlight {
    pub brightness: u8,
    pub warmth: Option<u8>,
}

/// One startup frontlight reading: the light, and whether the device has an
/// ambient light sensor (for auto brightness). `light` is `None` when the
/// device has no frontlight; the sensor was probed only with a light reading.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StartupLight {
    pub light: Option<Frontlight>,
    pub sensor: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Battery {
    pub percent: u8,
    pub charging: bool,
}

pub trait Platform {
    fn waker(&self) -> Waker;
    /// Whether `set_busy` is wanted: `App::busy` takes locks.
    fn tracks_busy(&self) -> bool {
        false
    }
    fn set_busy(&mut self, _busy: bool) {}
    fn battery(&mut self) -> Option<Battery> {
        None
    }
    /// Raw sysfs charge counter, if the device exposes one. Only read for diagnostics.
    fn charge_now(&self) -> Option<u64> {
        None
    }
    /// Keep lifecycle readings in the session summary even when the detailed log rolls over.
    fn battery_snapshot(&mut self, event: &str) -> Option<Battery> {
        let battery = self.battery();
        if let Some(Battery { percent, charging }) = battery {
            let charge = self.charge_now().map_or_else(|| "?".to_owned(), |n| n.to_string());
            log::info!("battery: {event} percent={percent} charging={charging} charge_now={charge}");
        } else {
            log::info!("battery: {event} unavailable");
        }
        battery
    }
    fn usb_connected(&mut self) -> Option<bool> {
        None
    }
    /// Going to sleep on Verso's own sleep screen, which keeps the display
    /// and the touchscreen.
    fn prepare_sleep(&mut self) -> Result<()> {
        Ok(())
    }
    /// Awake again.
    fn resume(&mut self) -> Result<()> {
        Ok(())
    }
    /// Puts the device to sleep as its power button would, without waiting:
    /// `Event::Sleep` follows, or `Event::SleepRefused`.
    fn request_sleep(&mut self) {
        log::info!("sleep isn't simulated here");
    }
    /// A problem report is about to read the log: write what is only
    /// counted so far (the touch trace after a wake).
    fn before_report(&mut self) {}
    /// Simulator shortcuts run only after the focused screen declines entry.
    fn unhandled_text_input(&mut self, _input: &TextInput, _repeat: bool) {}
    fn frontlight(&mut self) -> Option<Frontlight> {
        None
    }
    /// Non-blocking startup frontlight read. Immediate backends return `Some`;
    /// backends that query hardware off-thread return `None` until ready and
    /// deliver `Event::Frontlight` when the read completes.
    fn initial_frontlight(&mut self) -> Option<StartupLight> {
        Some(StartupLight { light: self.frontlight(), sensor: false })
    }
    fn set_frontlight(&mut self, _value: Frontlight) -> Result<()> {
        Ok(())
    }
    /// Has the Kindle set the brightness from its ambient light sensor, and
    /// sends the level as `Event::AutoLight` while on and awake. Meanwhile
    /// `set_frontlight` changes only the warmth. Only with a sensor (probed
    /// at startup).
    fn set_auto_brightness(&mut self, _on: bool) {}
    /// A brightness the user chose while auto brightness is on, for the
    /// Kindle to work from.
    fn set_auto_level(&mut self, _level: u8) {}
    /// Whether the slider that shows auto brightness's level is on screen:
    /// the samples come more often then. Told every turn of the main loop.
    fn set_auto_light_shown(&mut self, _shown: bool) {}
    /// Logs the light for problem reports, `known` being the level the app
    /// last knew: once going to sleep, and a few times just after a wake.
    fn log_sleep_light(&mut self, _known: Option<Frontlight>) {}
    fn log_wake_light(&mut self, _known: Option<Frontlight>) {}

    fn info(&self) -> &DeviceInfo;

    /// The model, its light range and whether it has been tested.
    fn model(&self) -> DeviceModel {
        DeviceModel::default()
    }

    /// Finishes what opening started in the background (the Kindle's
    /// touchscreen), once the first frame is on its way. An `Unsupported`
    /// error has already been shown on screen.
    fn finish_startup(&mut self) -> Result<()> {
        Ok(())
    }

    /// Platform-specific lines included in the startup session header block.
    fn session_details(&self) -> Vec<String> {
        Vec::new()
    }

    /// Turns the screen; `info()` then reports the new size. The next frame
    /// must redraw everything.
    fn set_orientation(&mut self, orientation: Orientation) -> Result<()>;

    /// Selects how dark mode refreshes the e-ink panel (waveforms and driver night mode).
    fn set_dark_refresh(&mut self, _dark: DarkRefresh) {}

    /// Follows the motion sensor while on, except in sleep, sending
    /// `Event::Turned` when the device is held another way: at once for the
    /// reading when it starts (and on wake), after a second's dwell for a
    /// turn. Only where `DeviceModel::accelerometer`.
    fn set_auto_rotate(&mut self, _on: bool) {}

    /// The way the device is held now, for the startup orientation with
    /// auto-rotate on; `None` when the sensor can't tell.
    fn held_orientation(&mut self) -> Option<Orientation> {
        None
    }

    /// Waits for the next event. Returns `None` if `timeout` passes first;
    /// `None` as the timeout waits forever.
    fn next_event(&mut self, timeout: Option<Duration>) -> Result<Option<Event>>;

    /// Swipes the next `present`'s full-screen `Page` refresh in as a page
    /// turn going `swipe`, where `DeviceModel::page_animation`. It applies
    /// to that one `present` only.
    fn set_next_swipe(&mut self, _swipe: Option<TurnDirection>) {}

    /// Copies the given areas of `canvas` to the screen and refreshes them.
    fn present(&mut self, canvas: &Canvas, updates: &[Update]) -> Result<()>;

    /// Blocks until every refresh sent so far has finished on the panel.
    fn wait_for_complete(&mut self) -> Result<()>;

    /// Whether the framebuffer still holds `canvas`, as last presented, for
    /// the log. `None` where nothing else can draw.
    fn check_frame(&mut self, _canvas: &Canvas) -> Option<FrameCheck> {
        None
    }

    /// Display refreshes that failed this session.
    fn failed_refreshes(&self) -> u32 {
        0
    }
}

/// How much of a presented frame something else drew over: a sample of panel
/// rows, as many as `strips`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "kindle"), allow(dead_code))] // the simulator's window is its own
pub struct FrameCheck {
    pub strips: u32,
    pub changed: u32,
    /// The first and last changed panel rows, from the panel's top.
    pub rows: (i32, i32),
}

impl std::fmt::Display for FrameCheck {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        if self.changed == 0 {
            return write!(f, "framebuffer intact");
        }
        let (first, last) = self.rows;
        write!(f, "framebuffer OVERWRITTEN in {} of {} rows, panel rows {first} to {last}", self.changed, self.strips)
    }
}

/// A scripted touch, for screenshots without a window.
#[derive(Clone, Debug)]
#[cfg_attr(not(feature = "desktop"), allow(dead_code))] // screenshots are simulator-only
pub enum ScriptStep {
    Text(TextInput),
    /// A page-turn button press.
    Key(KeyAction),
    Tap(Point),
    LongPress(Point),
    HoldDrag(Point, Point),
    /// Finger down, never lifted (to capture pressed states).
    Press(Point),
    Swipe(Point, Point),
    /// Waits a second for background work that doesn't count as busy.
    Settle,
    /// The power button, after settling: the sleep screen comes last.
    Sleep,
    /// Keeps running after the other steps instead of quitting, until the
    /// process is stopped: the Wi-Fi transfer page stays served for
    /// browser captures (`scripts/sim.py`'s `WebApp`).
    Hold,
}

/// A platform without a window that plays `script`, saves what's on its
/// "screen" to `path` as a PNG after every update, and then quits.
/// `device`: the simulator preset from `--device`.
pub fn open_headless(
    path: &std::path::Path,
    script: Vec<ScriptStep>,
    device: Option<&str>,
) -> Result<Box<dyn Platform>> {
    #[cfg(feature = "desktop")]
    return Ok(Box::new(headless::Headless::new(path, script, sim_device(device)?)?));
    #[cfg(not(feature = "desktop"))]
    {
        let _ = (path, script, device);
        anyhow::bail!("screenshots only work in the simulator")
    }
}

/// Opens the platform this binary was built for. `device`: the simulator
/// preset from `--device` (devices ignore it).
pub fn open(device: Option<&str>) -> Result<Box<dyn Platform>> {
    #[cfg(feature = "desktop")]
    return Ok(Box::new(desktop::Desktop::open(sim_device(device)?)?));
    #[cfg(feature = "kindle")]
    {
        let _ = device;
        Ok(Box::new(kindle::Kindle::open()?))
    }
    #[cfg(feature = "kobo")]
    {
        let _ = device;
        kobo::open()
    }
}

/// The simulator's preset, which also names the device.
#[cfg(feature = "desktop")]
fn sim_device(flag: Option<&str>) -> Result<sim_device::SimDevice> {
    let device = sim_device::SimDevice::from_env(flag)?;
    set_device_name(device.device_name());
    Ok(device)
}

/// Restores the framebuffer's 8-bit grayscale mode, or on a Kobo the
/// driver's night mode (called by the launcher on crash cleanup).
pub fn restore_fb_grayscale(value: u8) {
    #[cfg(feature = "kindle")]
    kindle::restore_fb_grayscale(value);
    #[cfg(feature = "kobo")]
    kobo::restore_fb_grayscale(value);
    #[cfg(feature = "desktop")]
    let _ = value;
}

/// Restores the framebuffer's native rotation (called by the launcher on crash cleanup).
pub fn restore_fb_rotate(value: u32) {
    #[cfg(feature = "kindle")]
    kindle::restore_fb_rotate(value);
    #[cfg(feature = "kobo")]
    kobo::restore_fb_rotate(value);
    #[cfg(feature = "desktop")]
    let _ = value;
}

/// Powers a Kobo's Wi-Fi chip on or off through ntx_io (`verso
/// --wifi-chip`, for the Wi-Fi scripts). False when it failed or there is
/// no such switch.
pub fn wifi_chip(on: bool) -> bool {
    #[cfg(feature = "kobo")]
    return kobo::wifi_chip(on);
    #[cfg(not(feature = "kobo"))]
    {
        let _ = on;
        false
    }
}

/// Restores the framebuffer's bit depth (called by the Kobo launcher on
/// crash cleanup; Verso doesn't change it on a Kindle).
pub fn restore_fb_bpp(value: u32) {
    #[cfg(feature = "kobo")]
    kobo::restore_fb_bpp(value);
    #[cfg(not(feature = "kobo"))]
    let _ = value;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_keys_follow_the_way_the_kindle_is_held() {
        use KeyAction::*;
        use Orientation::*;
        for (code, named, other) in [
            (104, PagePrev, PageNext),
            (193, PagePrev, PageNext),
            (109, PageNext, PagePrev),
            (124, PageNext, PagePrev),
            (194, PageNext, PagePrev),
        ] {
            for (buttons, portrait, landscape) in
                [(PageButtons::Named, named, other), (PageButtons::Oasis, other, other)]
            {
                let key = |orientation| KeyAction::from_evdev(code, buttons, orientation).unwrap();
                assert_eq!((key(Portrait), key(Landscape)), (portrait, landscape), "{buttons:?} {code}");
                // Upside down, the buttons swap ends.
                assert_eq!(
                    (key(PortraitFlipped), key(LandscapeFlipped)),
                    (portrait.reversed(), landscape.reversed()),
                    "{buttons:?} {code} flipped"
                );
            }
        }
        // Power, Home and anything else aren't page keys.
        for code in [116, 102, 1, 0] {
            assert_eq!(KeyAction::from_evdev(code, PageButtons::Named, Portrait), None);
        }
        assert_eq!((PageNext.step(), PagePrev.step()), (1, -1));
    }

    #[test]
    fn a_wakeup_is_one_event_and_a_workers_is_background() {
        // A worker's: the fallback `Background`.
        assert_eq!(after_wake(1, None), (Some(Event::Background), false));
        // A hal, motion or remote thread's: what it sent, or nothing.
        let turned = Some(Event::Turned(Orientation::Landscape));
        assert_eq!(after_wake(1, Some(turned.clone())), (turned.clone(), false));
        assert_eq!(after_wake(1, Some(None)), (None, false));
        // With a worker's among them, `Background` follows.
        assert_eq!(after_wake(2, Some(turned.clone())), (turned, true));
        assert_eq!(after_wake(2, Some(None)), (None, true));
    }

    #[test]
    fn with_top_turns_the_tapped_edge_to_the_top() {
        use Orientation::*;
        assert_eq!(Portrait.with_top(Edge::Left), Landscape);
        assert_eq!(Portrait.with_top(Edge::Right), LandscapeFlipped);
        assert_eq!(Portrait.with_top(Edge::Bottom), PortraitFlipped);
        for o in Orientation::ALL {
            assert_eq!(o.with_top(Edge::Top), o);
            let four = (0..4).fold(o, |o, _| o.with_top(Edge::Right));
            assert_eq!(four, o, "four right turns come back");
        }
    }

    #[test]
    fn panel_rects_round_trip() {
        for o in Orientation::ALL {
            let (cw, ch) = o.screen_size(6, 4);
            let (cw, ch) = (cw as i32, ch as i32);
            let r = Rect::new(1, 0, 2, 3);
            let panel = o.canvas_to_panel(r, cw, ch);
            assert_eq!(o.panel_to_canvas(panel, cw, ch), r, "{o:?}");
            let whole = Rect::new(0, 0, cw, ch);
            assert_eq!(o.canvas_to_panel(whole, cw, ch), Rect::new(0, 0, 6, 4), "{o:?}");
        }
    }
}
