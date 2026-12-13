//! Target-independent e-ink waveform and flash-fence selection, the dark
//! rendering each panel gets, and who owns the driver's grayscale flag.
//!
//! Kept outside `platform/kindle/` so host `cargo test` verifies every light
//! and dark waveform rule, capability gate (`has_eclipse_wfm`, `is_mtk`),
//! `FlashFence` trigger and grayscale flag decision without needing ARM
//! hardware or FBInk bindings.

use crate::geom::Rect;
use crate::platform::{Orientation, RefreshMode, Update};
use std::time::{Duration, Instant};

/// Panel capabilities reported by FBInk at startup.
#[cfg_attr(not(any(feature = "kindle", feature = "kobo", test)), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PanelCaps {
    pub has_color_panel: bool,
    pub has_eclipse_wfm: bool,
    pub is_mtk: bool,
    pub column: Column,
}

/// Whose waveform rules `plan_refresh` follows.
#[cfg_attr(not(any(feature = "kindle", feature = "kobo", test)), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Column {
    Kindle,
    /// Kobo's mxcfb (Mark 7 to 10) and hwtcon (MediaTek) drivers, through
    /// FBInk's Kobo build, which has no `DUNM`, `GLRCK16` or `GCCK16`.
    /// `full_reagl`: the driver wants `REAGL`, `GLRC16`, `GCC16` and
    /// `GLKW16` sent as `UPDATE_MODE_FULL` (they don't flash). That's
    /// MediaTek from the Libra Colour on; the i.MX models and the Elipsa 2E
    /// take them PARTIAL (FBInk's `refresh_kobo_mtk`, KOReader's
    /// `framebuffer_mxcfb.lua`).
    Kobo {
        full_reagl: bool,
    },
}

/// How far out the MediaTek Kobo driver's refresh regions are aligned: it
/// can cut a region one pixel short and leave stale pixels (KOReader's
/// `alignment_constraint`).
#[cfg_attr(not(any(feature = "kobo", test)), allow(dead_code))]
pub const KOBO_MTK_ALIGN: i32 = 16;

/// `r` grown out to multiples of `to` pixels, kept inside a
/// `width`×`height` framebuffer. The pixels it adds already hold the
/// frame on screen, so refreshing them changes nothing.
#[cfg_attr(not(any(feature = "kobo", test)), allow(dead_code))]
pub fn align_region(r: Rect, to: i32, width: u32, height: u32) -> Rect {
    let down = |v: i32| v.div_euclid(to) * to;
    let up = |v: i32| (v + to - 1).div_euclid(to) * to;
    let (x0, y0) = (down(r.x).max(0), down(r.y).max(0));
    let x1 = up(r.x + r.w).min(width as i32);
    let y1 = up(r.y + r.h).min(height as i32);
    Rect::new(x0, y0, x1 - x0, y1 - y0)
}

/// Waveform mode requested from FBInk for one refresh.
#[cfg_attr(not(any(feature = "kindle", test)), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Waveform {
    Du,
    Dunm,
    Gl16,
    Glkw16,
    Reagl,
    Glrc16,
    Glrck16,
    Gc16,
    Gck16,
    Gcc16,
    Gcck16,
}

#[cfg(any(feature = "kindle", feature = "kobo"))]
impl Waveform {
    pub fn to_fbink(self) -> fbink_sys::WFM_MODE_INDEX_T {
        use fbink_sys as fb;
        match self {
            Self::Du => fb::WFM_MODE_INDEX_E_WFM_DU,
            Self::Dunm => fb::WFM_MODE_INDEX_E_WFM_DUNM,
            Self::Gl16 => fb::WFM_MODE_INDEX_E_WFM_GL16,
            Self::Glkw16 => fb::WFM_MODE_INDEX_E_WFM_GLKW16,
            Self::Reagl => fb::WFM_MODE_INDEX_E_WFM_REAGL,
            Self::Glrc16 => fb::WFM_MODE_INDEX_E_WFM_GLRC16,
            Self::Glrck16 => fb::WFM_MODE_INDEX_E_WFM_GLRCK16,
            Self::Gc16 => fb::WFM_MODE_INDEX_E_WFM_GC16,
            Self::Gck16 => fb::WFM_MODE_INDEX_E_WFM_GCK16,
            Self::Gcc16 => fb::WFM_MODE_INDEX_E_WFM_GCC16,
            Self::Gcck16 => fb::WFM_MODE_INDEX_E_WFM_GCCK16,
        }
    }
}

/// How dark mode draws on the panel, chosen by the panel (`for_panel`).
#[cfg_attr(not(any(feature = "kindle", test)), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DarkRendering {
    /// Software pixel flip with eclipse waveforms (`GLKW16` etc.).
    Eclipse,
    /// Driver night mode (`GRAYSCALE_8BIT_INVERTED`) with eclipse waveforms.
    DriverNight,
    /// Software pixel flip with the light waveforms (`REAGL` etc.).
    Light,
}

#[cfg_attr(not(any(feature = "kindle", test)), allow(dead_code))]
impl DarkRendering {
    /// The rendering for a panel. Eclipse waveforms on an 8-bit MTK panel
    /// white the screen out unless the driver is in night mode (Basic 5 and
    /// PW5, MT8110), so those panels use driver night mode; on a Kindle it
    /// can't engage above 8 bpp (Colorsoft). A MediaTek Kobo's night mode is
    /// the global `/proc/hwtcon/cmd` switch, which works at any depth.
    /// Without eclipse waveforms only the light ones are left.
    pub fn for_panel(caps: PanelCaps, bpp: u32) -> Self {
        let kobo = caps.column != Column::Kindle;
        if !caps.has_eclipse_wfm {
            Self::Light
        } else if caps.is_mtk && (kobo || bpp == 8 && !caps.has_color_panel) {
            Self::DriverNight
        } else {
            Self::Eclipse
        }
    }

    /// The rendering a dark frame gets: eclipse waveforms go out under driver
    /// night mode only while it is engaged, and light ones until it is.
    pub fn for_frame(self, night_engaged: bool) -> Self {
        if self == Self::DriverNight && !night_engaged { Self::Light } else { self }
    }
}

/// `vInfo.grayscale` on 8-bit panels: day mode.
#[cfg_attr(not(any(feature = "kindle", test)), allow(dead_code))]
pub const GRAYSCALE_8BIT: u8 = 1;
/// `vInfo.grayscale` on 8-bit panels: the driver's night mode.
#[cfg_attr(not(any(feature = "kindle", test)), allow(dead_code))]
pub const GRAYSCALE_8BIT_INVERTED: u8 = 2;

/// The driver's grayscale flag on panels that render dark mode with driver
/// night mode. Verso sets it to match its own mode for the whole session
/// (night mode while dark, day mode while light) so the waveforms it sends
/// match the driver, and hands back the value it found (Amazon's, its dark
/// mode included) at exit. `Display` makes the FBInk
/// calls and keeps the found value in the marker file while the flag differs
/// from it, for the launcher after a crash.
#[cfg_attr(not(any(feature = "kindle", test)), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GrayscaleFlag {
    found: u8,
    current: u8,
    /// A switch to this value failed: not tried again (nor warned about)
    /// until Verso wants another value, so a full `/tmp` doesn't cost every frame.
    refused: Option<u8>,
}

#[cfg_attr(not(any(feature = "kindle", test)), allow(dead_code))]
impl GrayscaleFlag {
    pub fn new(found: u8) -> Self {
        Self { found, current: found, refused: None }
    }

    /// The flag at launch: the driver holds `current`, and `left` is the
    /// marker file a Verso that died in dark mode left. That holds Amazon's
    /// value, which is what to hand back, not the night mode found now.
    pub fn at_launch(current: u8, left: Option<u8>) -> Self {
        let mut flag = Self::new(left.unwrap_or(current));
        flag.observed(current);
        flag
    }

    /// The value found at startup, which the flag goes back to.
    pub fn found(&self) -> u8 {
        self.found
    }

    /// The value the driver has now.
    pub fn current(&self) -> u8 {
        self.current
    }

    /// The value Verso wants while its canvas is `dark`, or to hand the
    /// display back (`None`).
    pub fn wanted(&self, dark: Option<bool>) -> u8 {
        match dark {
            Some(true) => GRAYSCALE_8BIT_INVERTED,
            Some(false) if self.found == GRAYSCALE_8BIT_INVERTED => GRAYSCALE_8BIT,
            _ => self.found,
        }
    }

    /// The value to switch the driver to, if it doesn't have the wanted one.
    /// A value refused before isn't tried again while Verso keeps wanting it,
    /// except to hand the display back.
    pub fn switch(&mut self, dark: Option<bool>) -> Option<u8> {
        let want = self.wanted(dark);
        if want == self.current {
            self.refused = None;
            return None;
        }
        (dark.is_none() || self.refused != Some(want)).then_some(want)
    }

    pub fn switched(&mut self, to: u8) {
        self.current = to;
        self.refused = None;
    }

    pub fn refused(&mut self, to: u8) {
        self.refused = Some(to);
    }

    /// The driver was found holding `value` (it may reset the flag while the
    /// Kindle sleeps), so the next `switch` sets the wanted one again.
    pub fn observed(&mut self, value: u8) {
        self.current = value;
        self.refused = None;
    }

    /// Whether the driver is in night mode.
    pub fn night(&self) -> bool {
        self.current == GRAYSCALE_8BIT_INVERTED
    }

    /// Whether the flag differs from the value found (the marker file holds it).
    pub fn changed(&self) -> bool {
        self.current != self.found
    }
}

/// How dark image pages and cover grids (`RefreshMode::Clean`) refresh
/// (`Settings::dark_pictures`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DarkPictures {
    /// Like a page turn, without the flash fence.
    NoFlash,
    /// The GC-class waveform on changed pixels only (`UPDATE_MODE_PARTIAL`).
    #[default]
    Changed,
    /// The GC-class waveform with a flash (`UPDATE_MODE_FULL`).
    Full,
}

/// The dark mode settings `plan_refresh` needs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DarkRefresh {
    /// `GLKW16` uses `UPDATE_MODE_FULL` (every pixel in the area redraws).
    pub full_updates: bool,
    pub pictures: DarkPictures,
}

/// What `Display::present` sends to FBInk and whether it arms `FlashFence`.
#[cfg_attr(not(any(feature = "kindle", test)), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RefreshPlan {
    pub waveform: Waveform,
    /// Maps to FBInk's `is_flashing` (`UPDATE_MODE_FULL` when true).
    pub is_flashing: bool,
    /// Whether `Display::present` records the marker in `FlashFence`.
    /// Gated on `RefreshMode::Full` and `Clean`, never on `is_flashing`.
    pub mark_flash_fence: bool,
}

/// Picks the waveform, update mode and flash-fence flag for `mode`.
///
/// On monochrome i.MX (`!is_mtk`), `GL16` is strictly from-white-to-any and
/// leaves gray halos on antialiased text transitioning to dark UI fills, so the
/// light `Ui` mode uses non-flashing `GC16` (from-any-to-any 16-level gray).
///
/// Eclipse waveforms (`GLKW16`, `GCK16`, `GLRCK16`, `GCCK16`) are gated on
/// `caps.has_eclipse_wfm` and `rendering`; under `DarkRendering::Light` or
/// without them, dark canvases fall back to the light
/// waveforms (`DU` / `GL16` / `REAGL` / `GC16` or color equivalents) with
/// `UPDATE_MODE_PARTIAL` for non-`Full`. `DUNM` is gated on `caps.is_mtk`
/// because FBInk maps `DUNM` to `AUTO` on i.MX.
///
/// Light mode ignores `dark`. `Clean` is `Full` in light mode. On a dark
/// canvas it keeps the GC-class waveform (pre-flipped pictures are bright and
/// grey, so `GLKW16` would leave ghosts) and `dark.pictures` picks the update
/// mode: `UPDATE_MODE_PARTIAL` by default, so unchanged black stays black.
///
/// The Kobo column (`Column::Kobo`) uses `GL16` for `Ui` on every panel,
/// `DU` and the monochrome eclipse waveforms where FBInk's Kobo build lacks
/// `DUNM` and the color ones, and sends the waveforms its driver wants FULL
/// as FULL (`full_reagl`), whatever the dark mode settings say. Light `REAGL`
/// on i.MX Kindles is FULL too, without a flash fence.
#[cfg_attr(not(any(feature = "kindle", feature = "kobo", test)), allow(dead_code))]
pub fn plan_refresh(
    mode: RefreshMode,
    is_dark: bool,
    caps: PanelCaps,
    rendering: DarkRendering,
    dark: DarkRefresh,
) -> RefreshPlan {
    let plan = plan_waveform(mode, is_dark, caps, rendering, dark);
    let full = matches!(plan.waveform, Waveform::Reagl | Waveform::Glrc16 | Waveform::Gcc16 | Waveform::Glkw16);
    if caps.column == (Column::Kobo { full_reagl: true }) && full {
        return RefreshPlan { is_flashing: true, ..plan };
    }
    // FBInk's Kindle refresh functions say "REAGL should always be paired with
    // FULL", and KOReader does that. A full REAGL update doesn't visibly flash.
    // Dark stays partial: KOReader uses other night waveforms there (a partial
    // GL16_INV, or on Zelda and Rex models a full GLKW16, which is what
    // `DarkRefresh::full_updates` already gives).
    if caps.column == Column::Kindle && !caps.is_mtk && !is_dark && plan.waveform == Waveform::Reagl {
        return RefreshPlan { is_flashing: true, ..plan };
    }
    plan
}

fn plan_waveform(
    mode: RefreshMode,
    is_dark: bool,
    caps: PanelCaps,
    rendering: DarkRendering,
    dark: DarkRefresh,
) -> RefreshPlan {
    let kindle = caps.column == Column::Kindle;
    if is_dark && mode == RefreshMode::Clean {
        match dark.pictures {
            DarkPictures::NoFlash => return plan_refresh(RefreshMode::Page, is_dark, caps, rendering, dark),
            DarkPictures::Changed => {}
            DarkPictures::Full => {
                let plan = plan_refresh(RefreshMode::Full, is_dark, caps, rendering, dark);
                return RefreshPlan { is_flashing: true, ..plan };
            }
        }
    }
    let mark_flash_fence = mode >= RefreshMode::Clean;
    if !is_dark || !caps.has_eclipse_wfm || rendering == DarkRendering::Light {
        let waveform = if caps.has_color_panel {
            match mode {
                RefreshMode::Fast => Waveform::Du,
                RefreshMode::Ui => Waveform::Gl16,
                RefreshMode::Page => Waveform::Glrc16,
                RefreshMode::Clean | RefreshMode::Full => Waveform::Gcc16,
            }
        } else {
            match mode {
                RefreshMode::Fast => Waveform::Du,
                RefreshMode::Ui => {
                    if caps.is_mtk || !kindle {
                        Waveform::Gl16
                    } else {
                        Waveform::Gc16
                    }
                }
                RefreshMode::Page => Waveform::Reagl,
                RefreshMode::Clean | RefreshMode::Full => Waveform::Gc16,
            }
        };
        let is_flashing = mode == RefreshMode::Full || mode == RefreshMode::Clean && !is_dark;
        return RefreshPlan { waveform, is_flashing, mark_flash_fence };
    }

    let waveform = match mode {
        RefreshMode::Fast => {
            if caps.is_mtk && kindle {
                Waveform::Dunm
            } else {
                Waveform::Du
            }
        }
        RefreshMode::Ui => Waveform::Glkw16,
        RefreshMode::Page => {
            if caps.has_color_panel && kindle {
                Waveform::Glrck16
            } else {
                Waveform::Glkw16
            }
        }
        RefreshMode::Clean | RefreshMode::Full => {
            if caps.has_color_panel && kindle {
                Waveform::Gcck16
            } else {
                Waveform::Gck16
            }
        }
    };
    let is_flashing = mode == RefreshMode::Full || dark.full_updates && waveform == Waveform::Glkw16;
    RefreshPlan { waveform, is_flashing, mark_flash_fence }
}

/// Which way a page turn goes, for its animation (`EventCx::swipe`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TurnDirection {
    Forward,
    Back,
}

impl TurnDirection {
    /// Opposite wipe direction, for RTL books.
    pub fn invert(self) -> Self {
        match self {
            TurnDirection::Forward => TurnDirection::Back,
            TurnDirection::Back => TurnDirection::Forward,
        }
    }
}

/// The way a swipe sweeps across the panel (`MTK_SWIPE_DIR_*`), in panel
/// coordinates.
#[cfg_attr(not(any(feature = "kindle", test)), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwipeDir {
    Down,
    Up,
    Left,
    Right,
}

/// The panel swipe for a turn shown in `orientation`: a forward turn's new
/// page enters from the reader's right and sweeps to their left, a back
/// turn's the other way. Verso turns frames in software, so the panel's
/// directions turn with the orientation (see `Orientation`'s pixel maps).
#[cfg_attr(not(any(feature = "kindle", test)), allow(dead_code))]
pub fn panel_swipe(dir: TurnDirection, orientation: Orientation) -> SwipeDir {
    let (forward, back) = match orientation {
        Orientation::Portrait => (SwipeDir::Left, SwipeDir::Right),
        // Canvas x runs up the panel.
        Orientation::Landscape => (SwipeDir::Down, SwipeDir::Up),
        Orientation::PortraitFlipped => (SwipeDir::Right, SwipeDir::Left),
        // Canvas x runs down the panel.
        Orientation::LandscapeFlipped => (SwipeDir::Up, SwipeDir::Down),
    };
    match dir {
        TurnDirection::Forward => forward,
        TurnDirection::Back => back,
    }
}

/// How long a 12-step swipe plays on the PW6 panel (measured: about 400 ms).
const SWIPE_ON_SCREEN: Duration = Duration::from_millis(450);

/// The page turn animation's state in `Display`: the swipe the next
/// `present` plays, and the direction last given to the panel, which is
/// global state set only when it changes.
#[cfg_attr(not(any(feature = "kindle", test)), allow(dead_code))]
#[derive(Debug, Default)]
pub struct Swipe {
    next: Option<TurnDirection>,
    set: Option<SwipeDir>,
    /// When the last swipe started.
    last: Option<Instant>,
    /// Setting the direction failed: no animation for the session.
    off: bool,
}

/// What one `present` animates.
#[cfg_attr(not(any(feature = "kindle", test)), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SwipePlan {
    /// The index of the update that swipes.
    pub update: usize,
    pub dir: SwipeDir,
    /// The panel has another direction set: set this one first.
    pub set_first: bool,
}

#[cfg_attr(not(any(feature = "kindle", test)), allow(dead_code))]
impl Swipe {
    /// The swipe for the next `present` (`Platform::set_next_swipe`).
    pub fn request(&mut self, swipe: Option<TurnDirection>) {
        self.next = swipe;
    }
    /// Plans one `present` of `updates` at `now`, spending the request.
    /// Only the full-screen `Page` update swipes, of a light frame or a dark
    /// one under engaged driver night mode (`dark` is the frame's rendering).
    /// A software-flipped dark frame would get light waveforms. Under driver
    /// night mode the display sends the swipe as KOReader does (GLKW16, full);
    /// the PW6 doesn't animate it, other models may. A turn
    /// while the last swipe still plays doesn't swipe: the panel plays swipes
    /// one after another, so rapid turns would fall behind, and a flash
    /// queued behind them would block `present` until they finish.
    pub fn plan(
        &mut self,
        updates: &[Update],
        bounds: Rect,
        dark: Option<DarkRendering>,
        orientation: Orientation,
        now: Instant,
    ) -> Option<SwipePlan> {
        let turn = self.next.take()?;
        if self.off
            || dark.is_some_and(|r| r != DarkRendering::DriverNight)
            || self.last.is_some_and(|t| now.saturating_duration_since(t) < SWIPE_ON_SCREEN)
        {
            return None;
        }
        let update =
            updates.iter().position(|u| u.mode == RefreshMode::Page && u.rect.intersect(&bounds) == Some(bounds))?;
        let dir = panel_swipe(turn, orientation);
        Some(SwipePlan { update, dir, set_first: self.set != Some(dir) })
    }
    /// No direction given to the panel yet this session.
    #[cfg_attr(not(feature = "kindle"), allow(dead_code))]
    pub fn is_unset(&self) -> bool {
        self.set.is_none()
    }
    /// The swipe went to the panel at `at` (after any wait for a flash, so
    /// not when it was planned).
    pub fn played(&mut self, at: Instant) {
        self.last = Some(at);
    }
    /// The panel took `dir`.
    pub fn set(&mut self, dir: SwipeDir) {
        self.set = Some(dir);
    }
    /// The panel refused a direction: the animation is off for the session.
    pub fn failed(&mut self) {
        self.off = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use DarkRendering::{DriverNight, Eclipse, Light};

    #[test]
    fn panel_swipe_turns_with_the_orientation() {
        use Orientation::*;
        use SwipeDir::{Down, Left, Right, Up};
        for (orientation, forward, back) in [
            (Portrait, Left, Right),
            (Landscape, Down, Up),
            (PortraitFlipped, Right, Left),
            (LandscapeFlipped, Up, Down),
        ] {
            assert_eq!(panel_swipe(TurnDirection::Forward, orientation), forward, "{orientation:?}");
            assert_eq!(panel_swipe(TurnDirection::Back, orientation), back, "{orientation:?}");
        }
    }

    /// One `present` only, only its full-screen `Page` update of a light
    /// frame or one under driver night mode, the direction set only when it changes, not while the last
    /// swipe still plays, and never again after the panel refused one.
    #[test]
    fn a_swipe_plays_once_on_the_full_screen_page_update_of_a_light_or_night_frame() {
        // Each plan a while after the last, so no swipe is still playing.
        let start = Instant::now();
        let mut at = 0;
        let mut later = || {
            at += 1;
            start + SWIPE_ON_SCREEN * at
        };
        let screen = Rect::new(0, 0, 600, 800);
        let page = Update { rect: screen, mode: RefreshMode::Page };
        let bar = Update { rect: Rect::new(0, 760, 600, 40), mode: RefreshMode::Ui };
        let (portrait, forward) = (Orientation::Portrait, Some(TurnDirection::Forward));
        let mut swipe = Swipe::default();
        assert_eq!(swipe.plan(&[page], screen, None, portrait, later()), None, "not asked");
        swipe.request(forward);
        let plan = swipe.plan(&[bar, page], screen, None, portrait, later());
        assert_eq!(plan, Some(SwipePlan { update: 1, dir: SwipeDir::Left, set_first: true }));
        swipe.set(SwipeDir::Left);
        assert_eq!(swipe.plan(&[page], screen, None, portrait, later()), None, "spent by the present that asked");
        swipe.request(forward);
        assert_eq!(
            swipe.plan(&[page], screen, None, portrait, later()).map(|p| p.set_first),
            Some(false),
            "already set"
        );
        let half = Update { rect: Rect::new(0, 0, 600, 400), ..page };
        for (updates, dark) in [
            (vec![Update { mode: RefreshMode::Full, ..page }], None),
            (vec![Update { mode: RefreshMode::Clean, ..page }], None),
            (vec![half, bar], None),
            (vec![page], Some(Eclipse)),
            (vec![page], Some(Light)),
        ] {
            swipe.request(forward);
            assert_eq!(swipe.plan(&updates, screen, dark, portrait, later()), None, "{updates:?} dark={dark:?}");
            assert_eq!(swipe.plan(&[page], screen, None, portrait, later()), None, "not carried to the next present");
        }
        swipe.request(forward);
        assert!(swipe.plan(&[page], screen, Some(DriverNight), portrait, later()).is_some(), "driver night mode");
        // A turn while the last swipe plays doesn't swipe.
        swipe.request(forward);
        let now = later();
        assert!(swipe.plan(&[page], screen, None, portrait, now).is_some());
        swipe.played(now);
        swipe.request(forward);
        let rapid = now + SWIPE_ON_SCREEN - Duration::from_millis(1);
        assert_eq!(swipe.plan(&[page], screen, None, portrait, rapid), None, "rapid turn");
        swipe.failed();
        swipe.request(forward);
        assert_eq!(swipe.plan(&[page], screen, None, portrait, later()), None, "off for the session");
    }

    const ALL_MODES: [RefreshMode; 5] =
        [RefreshMode::Fast, RefreshMode::Ui, RefreshMode::Page, RefreshMode::Clean, RefreshMode::Full];
    const RENDERINGS: [DarkRendering; 3] = [Eclipse, DriverNight, Light];
    /// Mono MTK with eclipse waveforms (PW5, PW6, Basic 5, Scribe).
    const PW6: PanelCaps =
        PanelCaps { has_color_panel: false, has_eclipse_wfm: true, is_mtk: true, column: Column::Kindle };
    const COLORSOFT: PanelCaps =
        PanelCaps { has_color_panel: true, has_eclipse_wfm: true, is_mtk: true, column: Column::Kindle };

    /// Every combination of the dark refresh settings.
    fn all_dark() -> Vec<DarkRefresh> {
        let mut all = Vec::new();
        for full_updates in [false, true] {
            for pictures in [DarkPictures::NoFlash, DarkPictures::Changed, DarkPictures::Full] {
                all.push(DarkRefresh { full_updates, pictures });
            }
        }
        all
    }

    /// The plans of a dark canvas, one per mode.
    fn dark_plans(caps: PanelCaps, rendering: DarkRendering, dark: DarkRefresh) -> [RefreshPlan; 5] {
        ALL_MODES.map(|m| plan_refresh(m, true, caps, rendering, dark))
    }

    /// What a dark canvas gets without eclipse waveforms (or under `Light`):
    /// the light plans, except that `Clean` refreshes only changed pixels and
    /// i.MX `REAGL` (FULL when light) stays partial.
    fn light_with_partial_clean(caps: PanelCaps) -> [RefreshPlan; 5] {
        ALL_MODES.map(|m| {
            let plan = plan_refresh(m, false, caps, Light, DarkRefresh::default());
            let partial = m == RefreshMode::Clean || plan.waveform == Waveform::Reagl;
            RefreshPlan { is_flashing: plan.is_flashing && !partial, ..plan }
        })
    }

    #[test]
    fn each_panel_gets_its_dark_rendering() {
        let imx = |has_eclipse_wfm| PanelCaps {
            has_color_panel: false,
            has_eclipse_wfm,
            is_mtk: false,
            column: Column::Kindle,
        };
        for (panel, caps, bpp, rendering) in [
            ("8-bit mono MTK (PW5, Basic 5, PW6)", PW6, 8, DriverNight),
            ("32-bit color MTK (Colorsoft)", COLORSOFT, 32, Eclipse),
            ("i.MX with eclipse waveforms (Oasis 3)", imx(true), 8, Eclipse),
            ("no eclipse waveforms (PW4, Basic 3)", imx(false), 8, Light),
            ("MTK without eclipse waveforms", PanelCaps { has_eclipse_wfm: false, ..PW6 }, 8, Light),
        ] {
            assert_eq!(DarkRendering::for_panel(caps, bpp), rendering, "{panel}");
        }
    }

    #[test]
    fn dark_frames_get_eclipse_waveforms_under_driver_night_only_while_it_is_engaged() {
        let eclipse = [Waveform::Dunm, Waveform::Glkw16, Waveform::Glrck16, Waveform::Gck16, Waveform::Gcck16];
        let rendering = DarkRendering::for_panel(PW6, 8);
        for dark in all_dark() {
            let off = dark_plans(PW6, rendering.for_frame(false), dark);
            assert!(off.iter().all(|p| !eclipse.contains(&p.waveform)), "{dark:?}: {off:?}");
            assert_eq!(dark_plans(PW6, rendering.for_frame(true), dark), dark_plans(PW6, Eclipse, dark));
        }
        for rendering in [Eclipse, Light] {
            assert_eq!([false, true].map(|engaged| rendering.for_frame(engaged)), [rendering; 2]);
        }
    }

    #[test]
    fn verso_sets_the_grayscale_flag_for_its_mode_and_hands_back_the_value_found() {
        // Found 2: Amazon's dark mode was on when Verso started.
        for (found, light) in [(0, 0), (GRAYSCALE_8BIT, GRAYSCALE_8BIT), (GRAYSCALE_8BIT_INVERTED, GRAYSCALE_8BIT)] {
            let mut flag = GrayscaleFlag::new(found);
            let session =
                [(Some(false), light), (Some(true), GRAYSCALE_8BIT_INVERTED), (Some(false), light), (None, found)];
            for (dark, want) in session {
                assert_eq!(flag.wanted(dark), want);
                let to = flag.switch(dark);
                assert_eq!(to, (want != flag.current()).then_some(want), "found {found}, {dark:?}");
                if let Some(to) = to {
                    flag.switched(to);
                }
                assert_eq!((flag.night(), flag.changed()), (want == GRAYSCALE_8BIT_INVERTED, want != found));
                assert_eq!(flag.found(), found);
            }
        }

        // A refused switch isn't retried while Verso keeps wanting it; handing
        // the display back always tries.
        let mut flag = GrayscaleFlag::new(GRAYSCALE_8BIT);
        assert_eq!(flag.switch(Some(true)), Some(GRAYSCALE_8BIT_INVERTED));
        flag.refused(GRAYSCALE_8BIT_INVERTED);
        assert_eq!(flag.switch(Some(true)), None);
        assert!(!flag.night() && !flag.changed());
        assert_eq!(flag.switch(Some(false)), None);
        assert_eq!(flag.switch(Some(true)), Some(GRAYSCALE_8BIT_INVERTED), "tried again after light mode");
        flag.switched(GRAYSCALE_8BIT_INVERTED);
        flag.refused(GRAYSCALE_8BIT);
        assert_eq!(flag.switch(Some(false)), None);
        assert_eq!(flag.switch(None), Some(GRAYSCALE_8BIT));

        // The driver went back to day mode while Verso slept dark: set again.
        let mut flag = GrayscaleFlag::new(GRAYSCALE_8BIT);
        flag.switched(GRAYSCALE_8BIT_INVERTED);
        flag.observed(GRAYSCALE_8BIT);
        assert_eq!(flag.switch(Some(true)), Some(GRAYSCALE_8BIT_INVERTED));

        // A Verso that died dark left Amazon's day mode in the marker: that is
        // what goes back, and the marker stays until it does.
        let mut flag = GrayscaleFlag::at_launch(GRAYSCALE_8BIT_INVERTED, Some(GRAYSCALE_8BIT));
        assert!(flag.night() && flag.changed());
        assert_eq!(flag.switch(None), Some(GRAYSCALE_8BIT));
        assert_eq!(GrayscaleFlag::at_launch(GRAYSCALE_8BIT, None), GrayscaleFlag::new(GRAYSCALE_8BIT));
    }

    #[test]
    fn light_waveforms_match_panel_color_and_flash_only_clean_full_and_imx_reagl() {
        for has_eclipse_wfm in [false, true] {
            for is_mtk in [false, true] {
                for (dark, rendering) in all_dark().into_iter().flat_map(|d| RENDERINGS.map(|r| (d, r))) {
                    let mono = PanelCaps { has_color_panel: false, has_eclipse_wfm, is_mtk, column: Column::Kindle };
                    let got: Vec<_> = ALL_MODES.map(|m| plan_refresh(m, false, mono, rendering, dark)).into();
                    // i.MX sends light REAGL as FULL (no fence); MediaTek keeps it partial.
                    let (ui, reagl_flashes) = if is_mtk { (Waveform::Gl16, false) } else { (Waveform::Gc16, true) };
                    assert_eq!(
                        got,
                        vec![
                            RefreshPlan { waveform: Waveform::Du, is_flashing: false, mark_flash_fence: false },
                            RefreshPlan { waveform: ui, is_flashing: false, mark_flash_fence: false },
                            RefreshPlan {
                                waveform: Waveform::Reagl,
                                is_flashing: reagl_flashes,
                                mark_flash_fence: false
                            },
                            RefreshPlan { waveform: Waveform::Gc16, is_flashing: true, mark_flash_fence: true },
                            RefreshPlan { waveform: Waveform::Gc16, is_flashing: true, mark_flash_fence: true },
                        ],
                        "is_mtk={is_mtk}"
                    );

                    let color = PanelCaps { has_color_panel: true, has_eclipse_wfm, is_mtk, column: Column::Kindle };
                    let got: Vec<_> = ALL_MODES.map(|m| plan_refresh(m, false, color, rendering, dark)).into();
                    assert_eq!(
                        got,
                        vec![
                            RefreshPlan { waveform: Waveform::Du, is_flashing: false, mark_flash_fence: false },
                            RefreshPlan { waveform: Waveform::Gl16, is_flashing: false, mark_flash_fence: false },
                            RefreshPlan { waveform: Waveform::Glrc16, is_flashing: false, mark_flash_fence: false },
                            RefreshPlan { waveform: Waveform::Gcc16, is_flashing: true, mark_flash_fence: true },
                            RefreshPlan { waveform: Waveform::Gcc16, is_flashing: true, mark_flash_fence: true },
                        ]
                    );
                    // Light Clean is Full, field for field.
                    for caps in [mono, color] {
                        assert_eq!(
                            plan_refresh(RefreshMode::Clean, false, caps, rendering, dark),
                            plan_refresh(RefreshMode::Full, false, caps, rendering, dark)
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn dark_eclipse_waveforms_gate_on_has_eclipse_wfm_and_dunm_on_is_mtk() {
        let default = DarkRefresh::default();
        assert_eq!(
            dark_plans(PW6, Eclipse, default),
            [
                RefreshPlan { waveform: Waveform::Dunm, is_flashing: false, mark_flash_fence: false },
                RefreshPlan { waveform: Waveform::Glkw16, is_flashing: false, mark_flash_fence: false },
                RefreshPlan { waveform: Waveform::Glkw16, is_flashing: false, mark_flash_fence: false },
                RefreshPlan { waveform: Waveform::Gck16, is_flashing: false, mark_flash_fence: true },
                RefreshPlan { waveform: Waveform::Gck16, is_flashing: true, mark_flash_fence: true },
            ]
        );

        // Non-MTK with eclipse waveforms: DUNM falls back to DU, eclipse modes stay on.
        let imx_eclipse =
            PanelCaps { has_color_panel: false, has_eclipse_wfm: true, is_mtk: false, column: Column::Kindle };
        assert_eq!(
            dark_plans(imx_eclipse, Eclipse, default),
            [
                RefreshPlan { waveform: Waveform::Du, is_flashing: false, mark_flash_fence: false },
                RefreshPlan { waveform: Waveform::Glkw16, is_flashing: false, mark_flash_fence: false },
                RefreshPlan { waveform: Waveform::Glkw16, is_flashing: false, mark_flash_fence: false },
                RefreshPlan { waveform: Waveform::Gck16, is_flashing: false, mark_flash_fence: true },
                RefreshPlan { waveform: Waveform::Gck16, is_flashing: true, mark_flash_fence: true },
            ]
        );

        assert_eq!(
            dark_plans(COLORSOFT, Eclipse, default),
            [
                RefreshPlan { waveform: Waveform::Dunm, is_flashing: false, mark_flash_fence: false },
                RefreshPlan { waveform: Waveform::Glkw16, is_flashing: false, mark_flash_fence: false },
                RefreshPlan { waveform: Waveform::Glrck16, is_flashing: false, mark_flash_fence: false },
                RefreshPlan { waveform: Waveform::Gcck16, is_flashing: false, mark_flash_fence: true },
                RefreshPlan { waveform: Waveform::Gcck16, is_flashing: true, mark_flash_fence: true },
            ]
        );

        // Without has_eclipse_wfm (PW4, Basic 3, PW3): fall back to light waveforms
        // with PARTIAL for non-Full (Clean included) even with full updates.
        for is_mtk in [false, true] {
            for full_updates in [false, true] {
                for rendering in RENDERINGS {
                    let dark = DarkRefresh { full_updates, ..default };
                    let old_mono =
                        PanelCaps { has_color_panel: false, has_eclipse_wfm: false, is_mtk, column: Column::Kindle };
                    assert_eq!(
                        dark_plans(old_mono, rendering, dark),
                        light_with_partial_clean(old_mono),
                        "mono fallback is_mtk={is_mtk} {rendering:?} {dark:?}"
                    );
                    let old_color =
                        PanelCaps { has_color_panel: true, has_eclipse_wfm: false, is_mtk, column: Column::Kindle };
                    assert_eq!(
                        dark_plans(old_color, rendering, dark),
                        light_with_partial_clean(old_color),
                        "color fallback is_mtk={is_mtk} {rendering:?} {dark:?}"
                    );
                }
            }
        }
    }

    /// Kobo panels by family: Mark 7 (no eclipse waveforms), Mark 9 and 10,
    /// the Elipsa 2E at 8 bpp (no eclipse waveforms there, REAGL PARTIAL),
    /// and the later MediaTek panels, monochrome and color.
    const fn kobo(has_color_panel: bool, has_eclipse_wfm: bool, is_mtk: bool, full_reagl: bool) -> PanelCaps {
        PanelCaps { has_color_panel, has_eclipse_wfm, is_mtk, column: Column::Kobo { full_reagl } }
    }
    const MK7: PanelCaps = kobo(false, false, false, false);
    const MK9: PanelCaps = kobo(false, true, false, false);
    const ELIPSA_2E: PanelCaps = kobo(false, false, true, false);
    const CLARA_BW: PanelCaps = kobo(false, true, true, true);
    const LIBRA_COLOUR: PanelCaps = kobo(true, true, true, true);

    #[test]
    fn kobo_waveforms_and_update_modes_follow_the_family() {
        use Waveform::*;
        let plan = |waveform, is_flashing, mark_flash_fence| RefreshPlan { waveform, is_flashing, mark_flash_fence };
        let default = DarkRefresh::default();
        let light = |caps| ALL_MODES.map(|m| plan_refresh(m, false, caps, Light, default));
        // REAGL goes FULL only where the MediaTek driver wants it.
        for (caps, full) in [(MK7, false), (MK9, false), (ELIPSA_2E, false), (CLARA_BW, true)] {
            assert_eq!(
                light(caps),
                [
                    plan(Du, false, false),
                    plan(Gl16, false, false),
                    plan(Reagl, full, false),
                    plan(Gc16, true, true),
                    plan(Gc16, true, true)
                ],
                "{caps:?}"
            );
        }
        assert_eq!(
            light(LIBRA_COLOUR),
            [
                plan(Du, false, false),
                plan(Gl16, false, false),
                plan(Glrc16, true, false),
                plan(Gcc16, true, true),
                plan(Gcc16, true, true)
            ]
        );

        // Dark: Mark 7 and the Elipsa 2E at 8 bpp flip pixels under light
        // waveforms; Mark 9/10 flip them under eclipse waveforms; later
        // MediaTek panels use driver night mode, with DU and the monochrome
        // eclipse waveforms (FBInk's Kobo build has no DUNM or color ones).
        for caps in [MK7, ELIPSA_2E] {
            assert_eq!(DarkRendering::for_panel(caps, 8), Light);
            assert_eq!(dark_plans(caps, Light, default), light_with_partial_clean(caps), "{caps:?}");
        }
        assert_eq!(DarkRendering::for_panel(MK9, 8), Eclipse);
        assert_eq!(
            dark_plans(MK9, Eclipse, default),
            [
                plan(Du, false, false),
                plan(Glkw16, false, false),
                plan(Glkw16, false, false),
                plan(Gck16, false, true),
                plan(Gck16, true, true)
            ]
        );
        for (caps, bpp) in [(CLARA_BW, 8), (LIBRA_COLOUR, 32)] {
            assert_eq!(DarkRendering::for_panel(caps, bpp), DriverNight, "{caps:?}");
            for dark in all_dark().into_iter().filter(|d| d.pictures == DarkPictures::Changed) {
                assert_eq!(
                    dark_plans(caps, DriverNight.for_frame(true), dark),
                    [
                        plan(Du, false, false),
                        plan(Glkw16, true, false),
                        plan(Glkw16, true, false),
                        plan(Gck16, false, true),
                        plan(Gck16, true, true)
                    ],
                    "{caps:?} {dark:?}"
                );
            }
        }
        // Before night mode engages: light waveforms, with the MediaTek FULL ones FULL.
        assert_eq!(
            dark_plans(LIBRA_COLOUR, DriverNight.for_frame(false), default),
            [
                plan(Du, false, false),
                plan(Gl16, false, false),
                plan(Glrc16, true, false),
                plan(Gcc16, true, true),
                plan(Gcc16, true, true)
            ]
        );
    }

    #[test]
    fn mediatek_kobo_regions_grow_to_16_px_inside_the_framebuffer() {
        let align = |x, y, w, h| align_region(Rect::new(x, y, w, h), KOBO_MTK_ALIGN, 1072, 1448);
        assert_eq!(align(17, 33, 10, 1), Rect::new(16, 32, 16, 16));
        assert_eq!(align(0, 0, 16, 32), Rect::new(0, 0, 16, 32), "already aligned");
        assert_eq!(align(15, 15, 2, 2), Rect::new(0, 0, 32, 32), "straddling a boundary");
        // 1448 isn't a multiple of 16: the region stops at the edge.
        assert_eq!(align(1060, 1445, 12, 3), Rect::new(1056, 1440, 16, 8));
        assert_eq!(align(0, 0, 1072, 1448), Rect::new(0, 0, 1072, 1448));
    }

    #[test]
    fn full_updates_flash_only_glkw16_and_never_mark_the_flash_fence() {
        let partial = DarkRefresh::default();
        let full = DarkRefresh { full_updates: true, ..partial };
        for caps in [PW6, COLORSOFT] {
            // Driver night mode uses the same waveforms as the pixel flip.
            let plans = dark_plans(caps, Eclipse, full);
            assert_eq!(plans, dark_plans(caps, DriverNight, full));
            let base = dark_plans(caps, Eclipse, partial);
            assert_eq!(base, dark_plans(caps, DriverNight, partial));
            for (plan, base) in plans.iter().zip(base) {
                let glkw16 = plan.waveform == Waveform::Glkw16;
                assert_eq!(*plan, RefreshPlan { is_flashing: base.is_flashing || glkw16, ..base }, "{caps:?}");
            }
        }
        assert_eq!(
            dark_plans(PW6, DriverNight, full),
            [
                RefreshPlan { waveform: Waveform::Dunm, is_flashing: false, mark_flash_fence: false },
                RefreshPlan { waveform: Waveform::Glkw16, is_flashing: true, mark_flash_fence: false },
                RefreshPlan { waveform: Waveform::Glkw16, is_flashing: true, mark_flash_fence: false },
                RefreshPlan { waveform: Waveform::Gck16, is_flashing: false, mark_flash_fence: true },
                RefreshPlan { waveform: Waveform::Gck16, is_flashing: true, mark_flash_fence: true },
            ]
        );
        // Light uses light waveforms on dark canvases and ignores full updates.
        for dark in [partial, full] {
            assert_eq!(dark_plans(PW6, Light, dark), light_with_partial_clean(PW6));
        }
    }

    #[test]
    fn dark_pictures_pick_partial_flashing_or_the_page_plan_for_clean() {
        for has_color_panel in [false, true] {
            for has_eclipse_wfm in [false, true] {
                let caps = PanelCaps { has_color_panel, has_eclipse_wfm, is_mtk: true, column: Column::Kindle };
                for (dark, r) in all_dark().into_iter().flat_map(|d| RENDERINGS.map(|r| (d, r))) {
                    let changed = DarkRefresh { pictures: DarkPictures::Changed, ..dark };
                    let plan = plan_refresh(RefreshMode::Clean, true, caps, r, dark);
                    let partial = plan_refresh(RefreshMode::Clean, true, caps, r, changed);
                    assert!(!partial.is_flashing && partial.mark_flash_fence, "{caps:?} {r:?} {dark:?}");
                    let want = match dark.pictures {
                        DarkPictures::Changed => partial,
                        DarkPictures::Full => RefreshPlan { is_flashing: true, ..partial },
                        DarkPictures::NoFlash => plan_refresh(RefreshMode::Page, true, caps, r, dark),
                    };
                    assert_eq!(plan, want, "{caps:?} {r:?} {dark:?}");
                    assert!(dark.pictures != DarkPictures::NoFlash || !plan.mark_flash_fence);
                    // Only Clean changes.
                    for m in ALL_MODES.into_iter().filter(|&m| m != RefreshMode::Clean) {
                        assert_eq!(plan_refresh(m, true, caps, r, dark), plan_refresh(m, true, caps, r, changed));
                    }
                }
            }
        }
    }
}
