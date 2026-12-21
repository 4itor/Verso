//! The Top Drawer: quick settings pulled down from the top edge over Home,
//! Library and the reader.
//!
//! The app owns the drawer (`App`), drawn above the screen stack and below
//! its prompts and toasts. It shows the clock, battery, Light and Warmth (a
//! tap on a row's icon or label switches it between 0 and its on level,
//! `TopDrawer::switch_light`), and
//! a grid of up to 12 tiles the reader chooses in Settings → Display → Interface →
//! Top Drawer (`Settings::drawer_tiles`, read each time the drawer opens),
//! Settings always last. A Bluetooth tile shows
//! once a reading finds the device has it, a Page turn animation tile
//! where the display can animate, and a Swap page buttons tile on Kindles
//! with page buttons; a Sync tile while progress sync isn't Off
//! (`TileSupport`). The Orientation tile swaps the
//! grid for the rotation panel (`RotationPicker`) in place, growing the drawer only where the tiles are
//! shorter than the picker; on devices with a motion sensor a row below
//! the picker chooses Auto-rotate's mode, and the tile reads Locked, Auto,
//! Portrait or Landscape. Wi-Fi and SSH switch on [`DrawerWorker`]'s thread, so
//! opening the drawer or tapping a tile never waits on `lipc` or the mDNS
//! responder. Bluetooth switches on a thread of its own: it can take tens of
//! seconds, and mustn't hold up the others.
//!
//! A long press on a tile (finger still down) opens the settings page behind
//! it as `DrawerEvent::OpenSettings` (`Tile::settings_page`; Bluetooth, Screenshot,
//! Report, About, Exit and Settings have none) instead of switching it. The
//! page is pushed alone, so Back returns to the screen under the drawer, and
//! the movements and lift that follow reach the new page, which ignores them
//! because it saw no `Down`.

mod draw;
mod input;
mod layout;
mod ssh_recheck;
mod state;
mod tiles;
mod worker;

use layout::{row_parts_auto, slider_parts};
pub use tiles::shown_tiles;

use crate::lock::MutexExt;
use std::borrow::Cow;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::geom::{Point, Rect};
use crate::gfx::{HAlign, Icon, Weight};
use crate::i18n::L10n;
use crate::platform::{Edge, Frontlight, LightRange, NetError, Orientation, RefreshMode, Waker, bluetooth, ssh, wifi};
use crate::screens::{TopDrawerBook, format};
use crate::store::{AutoRotate, KeptLight, MAX_DRAWER_TILES};
use crate::ui::gesture::{Direction, Gesture};
use crate::ui::theme::{FILL, INK, INK_FILL, INK2, LINE, PAPER, Theme};
use crate::ui::widget::{DrawCx, Press, PressEvent};
use crate::ui::widgets::{IconButton, RotationPicker, Segmented, Slider, SliderEvent, rotation_picker};

/// While the server runs and Wi-Fi is on but the SSH address or name isn't
/// there yet (Wi-Fi still connecting), the status is read again this often,
/// for this long. Shared by the Top Drawer and Settings → Wi-Fi & transfer.
pub const SSH_RECHECK: Duration = Duration::from_secs(2);
pub const SSH_RECHECK_FOR: Duration = Duration::from_secs(90);
/// How long the Screenshot tile's tap waits before capturing.
pub const SCREENSHOT_DELAY: Duration = Duration::from_secs(3);

/// State machine for re-reading an incomplete SSH status (running with Wi-Fi
/// on, no switch pending, and missing address or hostname), plus a one-shot
/// re-read after sleep.
#[derive(Clone, Debug)]
pub struct SshRecheck {
    read_at: Instant,
    until: Instant,
    on_wake: bool,
}

/// A quick-settings tile. Saved by name in `Settings::drawer_tiles`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tile {
    Wifi,
    Bluetooth,
    Ssh,
    DarkMode,
    Orientation,
    Refresh,
    Transfer,
    /// Connects to calibre as a wireless device.
    Calibre,
    Settings,
    Sleep,
    Exit,
    Report,
    PageAnimation,
    SwapPageButtons,
    Sync,
    Screenshot,
    /// Opens the About page. Saved as `system_info`, its first name, so
    /// drawers that already show it keep it.
    #[serde(rename = "system_info")]
    About,
}

/// The tiles only some Kindles can show: Bluetooth once a reading finds
/// it, Page turn animation where the display can (`Store::has_page_animation`),
/// Swap page buttons where there are some (`Store::has_page_buttons`),
/// and Sync while progress sync isn't Off.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TileSupport {
    pub bluetooth: bool,
    pub page_animation: bool,
    pub page_buttons: bool,
    pub sync: bool,
}

/// How a tile looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TileState {
    /// White, black outline: off, or an action.
    Off,
    /// Solid black: Wi-Fi or Bluetooth on, SSH running, Dark mode, Page
    /// turn animation or Swap page buttons on.
    On,
    /// Light gray with a dashed outline: switching; taps are ignored.
    Pending,
}

/// What a touch on the drawer asks the app to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrawerEvent {
    Close,
    /// Close the open book and return to Home/Library.
    CloseBook,
    /// Open in-book search.
    Search,
    /// Light or warmth moved: set the frontlight.
    Light(Frontlight),
    /// The Light row's icon or label switched the light off or back on.
    LightSwitch(Frontlight),
    /// The Light row's Auto button: follow the ambient light sensor on or off.
    AutoBrightness(bool),
    /// Turn Wi-Fi on or off.
    Wifi(bool),
    /// Turn Bluetooth on or off.
    Bluetooth(bool),
    /// Read the Wi-Fi state again (it couldn't be read).
    Probe,
    /// Start or stop the SSH server.
    Ssh(bool),
    /// Switch dark mode on or off.
    DarkMode(bool),
    /// Switch the page turn animation on or off.
    PageAnimation(bool),
    /// Swap the page buttons or put them back.
    SwapPageButtons(bool),
    /// Progress sync's *Sync now*.
    Sync,
    /// A tap on Screenshot: save one after a short delay.
    Screenshot,
    /// Turn the screen.
    Orientation(Orientation),
    /// The rotation panel's Auto-rotate choice.
    AutoRotate(AutoRotate),
    /// Flash the whole screen to clear ghosting.
    Refresh,
    /// Open Wi-Fi transfer.
    Transfer,
    /// Open the Calibre screen.
    Calibre,
    /// Open Settings.
    Settings,
    /// Put the Kindle to sleep, as the power button does.
    Sleep,
    /// Leave Verso for the Kindle's home.
    Exit,
    /// Save a problem report.
    Report,
    /// Open a settings page alone over whatever is showing: the About tile,
    /// or a long press on a tile with a page of its own
    /// (`Tile::settings_page`).
    OpenSettings(crate::screens::settings::PageId),
}

/// Where everything in the drawer goes, from the screen size alone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DrawerLayout {
    /// The visible panel, flush with the top, left and right edges.
    pub panel: Rect,
    /// Status strip (Home/Library) or book header (in a book).
    pub status: Rect,
    /// Compact SSH address line below the book header while SSH runs.
    pub ssh_note: Option<Rect>,
    /// Top edges of the hairlines below the status strip and the sliders.
    pub dividers: Vec<i32>,
    /// Whole slider rows (icon, label, slider, value): Light, then Warmth.
    pub sliders: Vec<Rect>,
    pub tiles: Vec<Rect>,
    /// Where the rotation panel replaces the tiles: their area, made tall
    /// enough for the picker (`show_rotation` makes room for it).
    pub rotation: Rect,
    /// The pill above the bottom edge.
    pub handle: Rect,
    /// How far `show_rotation` moved the handle down.
    shifted: i32,
}

/// The rotation panel, in place of the tiles while open: a back arrow and
/// title, the hint below them, and the picker. With a motion sensor, a row
/// across the bottom has the Auto-rotate label and its four modes.
struct RotationPanel {
    back: IconButton,
    title: Rect,
    hint: Rect,
    picker: RotationPicker,
    /// The modes and their label, on devices with the sensor.
    auto: Option<(Segmented, Rect)>,
}

/// The parts of one slider row.
#[derive(Clone, Copy)]
struct RowParts {
    icon: Rect,
    label: Rect,
    slider: Rect,
    value: Rect,
    /// The Light row's Auto button; `None` on the Warmth row, and on Light
    /// without an ambient light sensor. A Warmth row under Light's leaves
    /// its place empty, so the rows line up.
    auto: Option<Rect>,
}

/// Wi-Fi, Bluetooth and SSH as the drawer shows them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NetState {
    /// Whether Wi-Fi is on. None until the first reading arrives, or when it
    /// couldn't be read.
    pub wifi: Option<bool>,
    /// A Wi-Fi reading is on its way ("Checking…" until the first one).
    pub probing: bool,
    /// Turning Wi-Fi on (true) or off.
    pub wifi_pending: Option<bool>,
    /// Automatic Wi-Fi mode, and whether the reader's manual hold is on in it.
    pub wifi_auto: bool,
    pub wifi_manual: bool,
    /// Whether Bluetooth is on. None until a reading succeeds, so for good on
    /// a device without it.
    pub bluetooth: Option<bool>,
    /// Turning Bluetooth on (true) or off.
    pub bluetooth_pending: Option<bool>,
    pub ssh: ssh::Status,
    /// Starting (true) or stopping the SSH server.
    pub ssh_pending: Option<bool>,
    /// Counts finished switches and readings.
    pub finished: u64,
}

/// What the worker calls: the device, or a fake in tests. Wi-Fi goes
/// through the `wifi::Keeper`.
pub trait NetOps: Send + Sync {
    fn bluetooth_enabled(&self) -> Option<bool>;
    fn set_bluetooth(&self, on: bool) -> anyhow::Result<()>;
    fn ssh_status(&self) -> ssh::Status;
    fn ssh_start(&self, hostname: &str) -> anyhow::Result<()>;
    fn ssh_stop(&self) -> anyhow::Result<()>;
}

/// The real Wi-Fi and SSH controls.
pub struct DeviceNet;

enum Job {
    Probe,
    /// Turns Wi-Fi off by hand with Automatic mode off, stopping SSH first.
    WifiOff,
    Ssh {
        on: bool,
        hostname: String,
    },
}

struct Shared {
    state: NetState,
    /// Failures to show as toasts.
    errors: Vec<NetError>,
}

struct WorkerThread {
    tx: mpsc::Sender<Job>,
    join: JoinHandle<()>,
}

/// Reads Bluetooth and switches SSH on one background thread, one job at a
/// time, so quick taps or closing the drawer or Wi-Fi page mid-switch can't
/// race. Wi-Fi switches go to the keeper, after stopping SSH on this thread
/// where that comes first. Owned by the app (shared by the Top Drawer and
/// Settings → Wi-Fi & transfer), so a switch carries on and its result is kept
/// after either screen closes. The thread starts with the first job.
pub struct DrawerWorker {
    ops: Arc<dyn NetOps>,
    wifi: Arc<wifi::Keeper>,
    shared: Arc<Mutex<Shared>>,
    waker: Waker,
    worker: Mutex<Option<WorkerThread>>,
}

/// The open drawer. Created when it opens and dropped when it closes.
pub struct TopDrawer {
    screen: Rect,
    orientation: Orientation,
    dark: bool,
    /// Open book context when pulled down inside a book; None on Home/Library.
    book: Option<TopDrawerBook>,
    back: Option<IconButton>,
    search: Option<IconButton>,
    /// Where the in-book search button sits, also without one (a comic):
    /// the clock and title keep their places.
    search_slot: Rect,
    layout: DrawerLayout,
    light: Option<Slider>,
    warmth: Option<Slider>,
    /// The Light row's Auto button: showing, pressed, and on or off.
    /// `None` without an ambient light sensor (or a frontlight reading).
    auto_button: Option<(bool, Press)>,
    /// Where the Auto button sits (its rect in `place`).
    auto_rect: Option<Rect>,
    /// Its tap rect: `auto_rect` grown to at least a target (like a slider's).
    auto_hit: Rect,
    /// The sliders' top step on this model.
    range: LightRange,
    /// The levels a tap on the Light or Warmth label restores: the last
    /// nonzero level the reader left (or the drawer opened at). `None` until
    /// one is known; the tap then uses half the range.
    light_on: Option<u8>,
    warmth_on: Option<u8>,
    /// `Settings::light_on` as the drawer opened, so closing saves only a change.
    saved_on: Option<KeptLight>,
    /// The Light and Warmth rows' icon and label: taps there switch the row
    /// off and back on.
    switches: [Press; 2],
    switch_hits: [Rect; 2],
    /// The saved tiles (`Settings::drawer_tiles`); `tiles` is what shows.
    chosen: Vec<Tile>,
    tiles: Vec<(Tile, Press)>,
    /// The rotation panel, placed with the rest and shown in place of the
    /// tiles while `rotation_open`. The drawer always opens on the tiles.
    rotation: RotationPanel,
    rotation_open: bool,
    /// Auto-rotate's mode; `None` without a motion sensor.
    auto_rotate: Option<AutoRotate>,
    /// Page turn animation on or off; `None` where the display can't.
    page_animation: Option<bool>,
    /// Swap page buttons on or off; `None` without page buttons.
    swap_page_buttons: Option<bool>,
    /// Progress sync isn't Off: the Sync tile shows.
    sync: bool,
    net: NetState,
    clock: Option<String>,
    clock_due: Instant,
    /// The current touch started below the drawer.
    outside: bool,
    /// Active UI locale.
    l10n: L10n,
    /// The network state when the current touch went down: a tile acts on
    /// what the finger saw, even if a switch finished while it was held.
    press_net: Option<NetState>,
    ssh_recheck: SshRecheck,
}

#[cfg(test)]
pub(crate) mod tests;
