//! Desktop simulator: shows the Kindle screen in a window.
//!
//! - The window keeps the panel's aspect ratio and scales to fit (start size
//!   set by `VERSO_SIM_SCALE`, default 0.5). `--device <name>` or
//!   `VERSO_SIM_DEVICE` picks a Kindle model (sim_device.rs); its screen size
//!   and density can be changed with `VERSO_SIM_SIZE=1072x1448` and
//!   `VERSO_SIM_DPI=300`, its lights with `VERSO_SIM_LIGHT=none|white|warm`.
//! - `VERSO_SIM_BATTERY=82` shows a battery at 82%; `82+` is charging.
//! - The left mouse button acts as a finger.
//! - Keys (by position on a non-Latin layout): Q / Esc quit · S sleep/wake · V toggle refresh visualisation ·
//!   P save a screenshot of the window to `screenshots/` · K take the app's own
//!   screenshot (into the data folder's `screenshots/`) · PgDn / PgUp the page-turn
//!   buttons (on every preset, so the Oasis's buttons can be tried anywhere)
//!   · C the Kaleido 3 preview, on color presets (kaleido.rs) · T a double-tap
//!   on the frame, on presets that have it · R turns the
//!   simulated device a quarter turn clockwise, on presets with a motion
//!   sensor: with auto-rotate on, the turn goes through the Kindle's code
//!   mapping and dwell (`motion::Follower`) · L cycles the simulated room
//!   through dark, dim, neutral, bright and dazzling (sample lux 3, 50,
//!   150, 1000, 40000), on presets with a light sensor (sim_device.rs).
//! - A color preset (`colorsoft`) keeps an RGBA panel and saves RGB
//!   screenshots; the others keep 8-bit gray.
//! - Like the real panel, `Fast` refreshes show only black and white.
//! - With visualisation on, refreshed areas flash a colour for a moment:
//!   red = Fast, blue = Ui, green = Page, orange = Full.

use std::collections::VecDeque;
use std::num::NonZeroU32;
use std::rc::Rc;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition};
use winit::event::{ElementState, Ime, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{Key, KeyCode, NamedKey, PhysicalKey};
use winit::platform::pump_events::{EventLoopExtPumpEvents, PumpStatus};
use winit::window::{Window, WindowId};

use super::motion::{self, Follower};
use super::sim_device::SimDevice;
use super::{
    DeviceInfo, Event, Frontlight, KeyAction, KeyFrom, Orientation, Platform, RefreshMode, TextInput, Touch,
    TouchPhase, Update, Waker,
};
use crate::geom::{Point, Rect};
use crate::gfx::{Canvas, luma, save_gray_png, save_rgba_png};

const FLASH_TIME: Duration = Duration::from_millis(350);
/// The sensor's x y z for the simulated device, held upright whichever way.
const UPRIGHT: [i32; 3] = [0, -1024, 0];
const LETTERBOX: u32 = 0x20_20_20;

pub struct Desktop {
    info: DeviceInfo,
    /// VERSO_SIM_SIZE: the panel in portrait.
    native: (u32, u32),
    event_loop: EventLoop<()>,
    sim: Sim,
    device: SimDevice,
}

impl Desktop {
    pub fn open(device: SimDevice) -> Result<Self> {
        let (width, height, dpi) = (device.width, device.height, device.dpi);
        let info =
            DeviceInfo { name: format!("Simulator ({})", device.name), width, height, dpi, color: device.color_mode() };

        let mut event_loop = EventLoop::<()>::with_user_event().build().context("can't open a window (no display?)")?;
        let mut sim = Sim::new(width as usize, height as usize, device.scale, device.color);
        sim.kaleido = device.kaleido;
        sim.title = format!("Verso simulator · {}", device.label());
        sim.light = device.initial_light();
        // Let winit create the window.
        let start = Instant::now();
        while sim.surface.is_none() {
            if let Some(e) = sim.error.take() {
                return Err(e);
            }
            if start.elapsed() > Duration::from_secs(5) {
                return Err(anyhow!("the simulator window didn't appear"));
            }
            if let PumpStatus::Exit(_) = event_loop.pump_app_events(Some(Duration::from_millis(10)), &mut sim) {
                return Err(anyhow!("window closed during startup"));
            }
        }
        sim.sensor = device.accelerometer;
        sim.frame_tap = device.frame_tap;
        sim.ambient = super::sim_device::AmbientReader::new(device.light_sensor);
        log::info!(
            "simulator keys: Q/Esc quit · S sleep/wake · V refresh visualisation · P window screenshot · K in-app screenshot · PgDn/PgUp page buttons{}{}{}{}",
            if device.color { " · C Kaleido 3 preview" } else { "" },
            if device.accelerometer { " · R turn the device" } else { "" },
            if device.frame_tap { " · T double-tap the frame" } else { "" },
            if device.light_sensor { " · L cycle the room light" } else { "" },
        );
        Ok(Self { info, native: (width, height), event_loop, sim, device })
    }
}

impl Platform for Desktop {
    fn battery(&mut self) -> Option<super::Battery> {
        sim_battery()
    }
    fn waker(&self) -> Waker {
        let proxy = self.event_loop.create_proxy();
        Waker::new(move || {
            let _ = proxy.send_event(());
        })
    }
    fn unhandled_text_input(&mut self, input: &TextInput, repeat: bool) {
        if repeat {
            return;
        }
        match input {
            TextInput::Insert(text) => self.sim.key(&Key::Character(shortcut(text, self.sim.pressed).into())),
            TextInput::Dismiss => self.sim.key(&Key::Named(NamedKey::Escape)),
            _ => {}
        }
    }
    fn frontlight(&mut self) -> Option<Frontlight> {
        self.sim.light
    }
    fn initial_frontlight(&mut self) -> Option<super::StartupLight> {
        Some(super::StartupLight { light: self.sim.light, sensor: self.device.light_sensor })
    }
    fn set_auto_brightness(&mut self, on: bool) {
        self.sim.ambient.set_on(on);
    }
    fn set_auto_level(&mut self, level: u8) {
        self.sim.light = self.sim.light.map(|light| Frontlight { brightness: level, ..light });
        self.sim.dirty = true;
    }
    fn set_frontlight(&mut self, light: Frontlight) -> Result<()> {
        self.sim.light = self.device.accept_light(light);
        self.sim.dirty = true;
        Ok(())
    }

    fn info(&self) -> &DeviceInfo {
        &self.info
    }

    fn model(&self) -> super::DeviceModel {
        self.device.model()
    }

    fn session_details(&self) -> Vec<String> {
        vec![self.device.details()]
    }

    fn set_orientation(&mut self, orientation: Orientation) -> Result<()> {
        // Unlike the Kindle, the simulator turns its window instead of
        // rotating pixels, which is easier to use with a mouse.
        let (w, h) = orientation.screen_size(self.native.0, self.native.1);
        (self.info.width, self.info.height) = (w, h);
        let sim = &mut self.sim;
        if (sim.width, sim.height) == (w as usize, h as usize) {
            return Ok(());
        }
        (sim.width, sim.height) = (w as usize, h as usize);
        sim.panel = vec![255; sim.width * sim.height * sim.bpp()];
        sim.flashes.clear();
        if let Some(window) = &sim.window {
            let size = window.inner_size();
            // Keep the panel's scale: swap the window's sides.
            let _ = window.request_inner_size(winit::dpi::PhysicalSize::new(size.height, size.width));
        }
        sim.dirty = true;
        Ok(())
    }

    fn set_auto_rotate(&mut self, on: bool) {
        self.sim.auto_rotate = on;
        self.sim.sync_motion();
    }

    fn held_orientation(&mut self) -> Option<Orientation> {
        self.sim.sensor.then_some(self.sim.held)
    }

    fn prepare_sleep(&mut self) -> Result<()> {
        self.sim.sync_motion();
        self.sim.ambient.set_asleep(true);
        Ok(())
    }

    fn resume(&mut self) -> Result<()> {
        self.sim.sync_motion();
        self.sim.ambient.set_asleep(false);
        Ok(())
    }

    /// As the S key does; S wakes it. Developer → Keep awake refuses, as
    /// powerd would.
    fn request_sleep(&mut self) {
        let sim = &mut self.sim;
        if super::awake::kept_awake().unwrap_or(false) {
            sim.events.push_back(Event::SleepRefused(super::SleepRefusal::KeptAwake));
        } else if !sim.asleep {
            sim.asleep = true;
            sim.events.push_back(Event::Sleep);
        }
        sim.dirty = true;
    }

    fn next_event(&mut self, timeout: Option<Duration>) -> Result<Option<Event>> {
        let deadline = timeout.map(|t| Instant::now() + t);
        // Even with a zero timeout, look at the window's events once.
        let mut pumped = false;
        loop {
            if let Some(e) = self.sim.error.take() {
                return Err(e);
            }
            if let Some(e) = self.sim.events.pop_front() {
                return Ok(Some(e));
            }
            let now = Instant::now();
            if self.sim.flash_until.is_some_and(|t| now >= t) {
                self.sim.flash_until = None;
                self.sim.flashes.clear();
                self.sim.dirty = true;
            }
            if self.sim.dirty {
                self.sim.paint()?;
            }
            if let Some(follower) = &mut self.sim.follower
                && follower.due().is_some_and(|due| now >= due)
            {
                let (turn, line) = follower.settle(Some(UPRIGHT), now);
                line.inspect(|line| log::info!("{line}"));
                if let Some(turn) = turn {
                    return Ok(Some(Event::Turned(turn)));
                }
            }
            if let Some(sample) = self.sim.ambient.take(&mut self.sim.light) {
                self.sim.dirty = true;
                return Ok(Some(Event::AutoLight(sample)));
            }
            if pumped && deadline.is_some_and(|d| now >= d) {
                return Ok(None);
            }
            pumped = true;
            let dwell = self.sim.follower.as_ref().and_then(Follower::due);
            let wake = [deadline, self.sim.flash_until, dwell, self.sim.ambient.due()].into_iter().flatten().min();
            let wait = wake.map(|w| w.saturating_duration_since(now));
            if let PumpStatus::Exit(_) = self.event_loop.pump_app_events(wait, &mut self.sim) {
                return Ok(Some(Event::Quit));
            }
        }
    }

    fn present(&mut self, canvas: &Canvas, updates: &[Update]) -> Result<()> {
        let sim = &mut self.sim;
        for u in updates {
            let dark = canvas.is_dark();
            if sim.color {
                canvas.copy_rgba(u.rect, &mut sim.panel, sim.width, dark);
            } else {
                canvas.copy_gray(u.rect, &mut sim.panel, sim.width, dark);
            }
            if u.mode == RefreshMode::Fast {
                sim.threshold(u.rect);
            }
        }
        if sim.visualize {
            sim.flashes.extend_from_slice(updates);
            sim.flash_until = Some(Instant::now() + FLASH_TIME);
        }
        sim.paint()
    }

    fn wait_for_complete(&mut self) -> Result<()> {
        Ok(())
    }
}

/// Where the panel sits inside the window.
#[derive(Clone, Copy)]
struct View {
    scale: f64,
    ox: f64,
    oy: f64,
}

struct Sim {
    width: usize,
    height: usize,
    start_scale: f64,
    window: Option<Rc<Window>>,
    surface: Option<softbuffer::Surface<Rc<Window>, Rc<Window>>>,
    /// What the simulated e-ink panel currently shows: 8-bit gray, or
    /// RGBA on a color panel.
    panel: Vec<u8>,
    color: bool,
    /// C: show the color panel through the Kaleido 3 preview.
    kaleido: bool,
    events: VecDeque<Event>,
    cursor: Option<PhysicalPosition<f64>>,
    mouse_down: bool,
    /// The key behind the last typed text, for `shortcut`.
    pressed: Option<KeyCode>,
    view: View,
    visualize: bool,
    flashes: Vec<Update>,
    flash_until: Option<Instant>,
    asleep: bool,
    /// The preset has a motion sensor, so R turns the device.
    sensor: bool,
    /// The preset reports frame double-taps, so T sends one.
    frame_tap: bool,
    /// The way the simulated device is held.
    held: Orientation,
    auto_rotate: bool,
    /// Following the sensor, like the Kindle's `verso-motion` thread: while
    /// auto-rotate is on and awake.
    follower: Option<Follower>,
    /// The simulated auto brightness (sim_device.rs): while on and awake, a
    /// level for the room every 5 s.
    ambient: super::sim_device::AmbientReader,
    /// `None`: the device has no frontlight.
    light: Option<Frontlight>,
    title: String,
    dirty: bool,
    error: Option<anyhow::Error>,
}

impl Sim {
    fn new(width: usize, height: usize, start_scale: f64, color: bool) -> Self {
        Self {
            width,
            height,
            start_scale,
            window: None,
            surface: None,
            panel: vec![255; width * height * if color { 4 } else { 1 }],
            color,
            kaleido: false,
            events: VecDeque::new(),
            cursor: None,
            mouse_down: false,
            pressed: None,
            view: View { scale: start_scale, ox: 0.0, oy: 0.0 },
            visualize: true,
            flashes: Vec::new(),
            flash_until: None,
            asleep: false,
            sensor: false,
            frame_tap: false,
            held: Orientation::Portrait,
            auto_rotate: false,
            follower: None,
            ambient: super::sim_device::AmbientReader::default(),
            light: None,
            title: "Verso simulator".into(),
            dirty: true,
            error: None,
        }
    }

    fn create_window(&mut self, el: &ActiveEventLoop) -> Result<()> {
        let size = LogicalSize::new(self.width as f64 * self.start_scale, self.height as f64 * self.start_scale);
        let attrs = Window::default_attributes().with_title(&self.title).with_inner_size(size);
        let window = Rc::new(el.create_window(attrs)?);
        window.set_ime_allowed(true);
        let context = softbuffer::Context::new(window.clone()).map_err(|e| anyhow!("softbuffer: {e}"))?;
        let surface = softbuffer::Surface::new(&context, window.clone()).map_err(|e| anyhow!("softbuffer: {e}"))?;
        self.window = Some(window);
        self.surface = Some(surface);
        self.dirty = true;
        Ok(())
    }

    fn bpp(&self) -> usize {
        if self.color { 4 } else { 1 }
    }

    /// `Fast` (DU) refreshes can only show black or white.
    fn threshold(&mut self, rect: Rect) {
        let Some(r) = rect.intersect(&Rect::new(0, 0, self.width as i32, self.height as i32)) else { return };
        let bpp = self.bpp();
        for y in r.y..r.bottom() {
            let row = y as usize * self.width;
            let span = &mut self.panel[(row + r.x as usize) * bpp..(row + r.right() as usize) * bpp];
            if bpp == 1 {
                for v in span {
                    *v = if *v < 128 { 0 } else { 255 };
                }
            } else {
                for px in span.as_chunks_mut::<4>().0 {
                    let v = if luma(px[0], px[1], px[2]) < 128 { 0 } else { 255 };
                    *px = [v, v, v, 255];
                }
            }
        }
    }

    /// The panel as it looks: through the Kaleido 3 preview when it's on.
    fn shown(panel: &[u8], width: usize, height: usize, kaleido: bool) -> std::borrow::Cow<'_, [u8]> {
        if kaleido {
            let mut filtered = panel.to_vec();
            super::kaleido::preview(&mut filtered, width, height);
            filtered.into()
        } else {
            panel.into()
        }
    }

    fn save_screenshot(&self, path: &std::path::Path) -> Result<()> {
        let (w, h) = (self.width as u32, self.height as u32);
        if self.color {
            save_rgba_png(path, w, h, &Self::shown(&self.panel, self.width, self.height, self.kaleido))
        } else {
            save_gray_png(path, w, h, &self.panel)
        }
    }

    fn paint(&mut self) -> Result<()> {
        self.dirty = false;
        let (Some(window), Some(surface)) = (&self.window, &mut self.surface) else { return Ok(()) };
        let size = window.inner_size();
        let (Some(ww), Some(wh)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height)) else {
            return Ok(());
        };
        surface.resize(ww, wh).map_err(|e| anyhow!("softbuffer: {e}"))?;
        let (ww, wh) = (size.width as usize, size.height as usize);

        let scale = (ww as f64 / self.width as f64).min(wh as f64 / self.height as f64);
        let (dw, dh) = ((self.width as f64 * scale) as usize, (self.height as f64 * scale) as usize);
        let (ox, oy) = ((ww - dw) / 2, (wh - dh) / 2);
        self.view = View { scale, ox: ox as f64, oy: oy as f64 };

        // For each window column/row, the range of panel pixels it covers
        // (averaged when shrinking, so text stays legible).
        let spans = |n: usize, limit: usize| -> Vec<(usize, usize)> {
            (0..n)
                .map(|i| {
                    let a = ((i as f64 / scale) as usize).min(limit - 1);
                    let b = (((i + 1) as f64 / scale) as usize).clamp(a + 1, limit);
                    (a, b)
                })
                .collect()
        };
        let xs = spans(dw, self.width);
        let ys = spans(dh, self.height);
        let color = self.color;
        let shown = Self::shown(&self.panel, self.width, self.height, color && self.kaleido);

        // Without a frontlight, the paper looks like a dimly lit one.
        let (dim, warm) = self
            .light
            .map_or((0.85, 0.0), |l| (0.75 + l.brightness as f32 / 96.0, l.warmth.unwrap_or(0) as f32 / 24.0));
        let (dim_g, dim_b) = (dim * (1.0 - warm * 0.06), dim * (1.0 - warm * 0.18));

        let mut buf = surface.buffer_mut().map_err(|e| anyhow!("softbuffer: {e}"))?;
        // Only the letterbox: every panel pixel is written below.
        buf[..oy * ww].fill(LETTERBOX);
        buf[(oy + dh) * ww..].fill(LETTERBOX);
        for row in buf[oy * ww..(oy + dh) * ww].chunks_exact_mut(ww) {
            row[..ox].fill(LETTERBOX);
            row[ox + dw..].fill(LETTERBOX);
        }
        for (dy, &(y0, y1)) in ys.iter().enumerate() {
            let out = &mut buf[(oy + dy) * ww + ox..(oy + dy) * ww + ox + dw];
            // The flashes this row of panel pixels crosses, latest first.
            let flashes: Vec<&Update> =
                self.flashes.iter().rev().filter(|u| (u.rect.y..u.rect.bottom()).contains(&(y0 as i32))).collect();
            for (dx, &(x0, x1)) in xs.iter().enumerate() {
                let n = ((y1 - y0) * (x1 - x0)) as u32;
                let (mut r, mut gr, mut b) = if color {
                    let mut sum = [0u32; 3];
                    for y in y0..y1 {
                        let row = &shown[(y * self.width + x0) * 4..(y * self.width + x1) * 4];
                        for px in row.as_chunks::<4>().0 {
                            sum[0] += px[0] as u32;
                            sum[1] += px[1] as u32;
                            sum[2] += px[2] as u32;
                        }
                    }
                    (sum[0] / n, sum[1] / n, sum[2] / n)
                } else {
                    let mut sum = 0u32;
                    for y in y0..y1 {
                        let row = &shown[y * self.width..];
                        sum += row[x0..x1].iter().map(|&v| v as u32).sum::<u32>();
                    }
                    let g = sum / n;
                    (g, g, g)
                };
                let p = Point::new(x0 as i32, y0 as i32);
                if let Some(u) = flashes.iter().find(|u| u.rect.contains(p)) {
                    let (tr, tg, tb) = tint(u.mode);
                    r = (r * 6 + tr * 4) / 10;
                    gr = (gr * 6 + tg * 4) / 10;
                    b = (b * 6 + tb * 4) / 10;
                }
                if self.asleep {
                    (r, gr, b) = (r / 4, gr / 4, b / 3 + 20);
                }
                r = (r as f32 * dim) as u32;
                gr = (gr as f32 * dim_g) as u32;
                b = (b as f32 * dim_b) as u32;
                out[dx] = (r << 16) | (gr << 8) | b;
            }
        }
        buf.present().map_err(|e| anyhow!("softbuffer: {e}"))?;
        Ok(())
    }

    /// Window position → panel position, if it's on the panel.
    fn to_panel(&self, pos: PhysicalPosition<f64>) -> Option<Point> {
        let x = (pos.x - self.view.ox) / self.view.scale;
        let y = (pos.y - self.view.oy) / self.view.scale;
        (x >= 0.0 && y >= 0.0 && x < self.width as f64 && y < self.height as f64)
            .then(|| Point::new(x as i32, y as i32))
    }

    fn touch(&mut self, phase: TouchPhase, pos: Point) {
        self.events.push_back(Event::Touch(Touch { id: 0, phase, pos, time: Instant::now() }));
    }

    fn clamp_to_panel(&self, pos: PhysicalPosition<f64>) -> Point {
        let x = ((pos.x - self.view.ox) / self.view.scale).clamp(0.0, self.width as f64 - 1.0);
        let y = ((pos.y - self.view.oy) / self.view.scale).clamp(0.0, self.height as f64 - 1.0);
        Point::new(x as i32, y as i32)
    }

    /// Starts or stops following the sensor; a start sends the way the
    /// device is held at once, as on the Kindle.
    fn sync_motion(&mut self) {
        if !(self.sensor && self.auto_rotate && !self.asleep) {
            self.follower = None;
        } else if self.follower.is_none() {
            let mut follower = Follower::default();
            let (turn, line) = follower.start(motion::code_for(self.held), Some(UPRIGHT));
            log::info!("{line}");
            self.events.extend(turn.map(Event::Turned));
            self.follower = Some(follower);
        }
    }

    /// R: a quarter turn clockwise, so the screen's left edge goes up. With
    /// auto-rotate on, the chip's code for it goes through the dwell.
    fn turn_device(&mut self) {
        self.held = self.held.with_top(super::Edge::Left);
        log::info!("simulated device turned: held {:?}", self.held);
        if let Some(follower) = &mut self.follower {
            for line in follower.code(motion::code_for(self.held), || Some(UPRIGHT), Instant::now()) {
                log::info!("{line}");
            }
        }
    }

    fn key(&mut self, key: &Key) {
        match key.as_ref() {
            Key::Named(NamedKey::Escape) | Key::Character("q" | "Q") => self.events.push_back(Event::Quit),
            Key::Character("s" | "S") => {
                self.asleep = !self.asleep;
                self.ambient.set_asleep(self.asleep);
                self.events.push_back(if self.asleep { Event::Sleep } else { Event::Wake });
                self.dirty = true;
            }
            Key::Character("l" | "L") if self.ambient.sensor => {
                // The reader sends the new room at once (`take`); pushing it
                // here too would be two readings, confirming it at once.
                let (lux, name) = self.ambient.cycle_room();
                log::info!("simulated room: {name} ({lux} lux)");
            }
            Key::Character("p" | "P") => {
                let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../screenshots");
                let millis =
                    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
                let path = dir.join(format!("verso-{millis}.png"));
                let saved = std::fs::create_dir_all(&dir)
                    .map_err(anyhow::Error::from)
                    .and_then(|_| self.save_screenshot(&path));
                match saved {
                    Ok(()) => log::info!("screenshot saved to {}", path.display()),
                    Err(e) => log::error!("couldn't save a screenshot: {e:#}"),
                }
            }
            Key::Character("k" | "K") => self.events.push_back(Event::Screenshot),
            Key::Character("v" | "V") => {
                self.visualize = !self.visualize;
                log::info!("refresh visualisation {}", if self.visualize { "on" } else { "off" });
            }
            Key::Character("r" | "R") if self.sensor => self.turn_device(),
            Key::Character("t" | "T") if self.frame_tap => {
                self.events.push_back(Event::Key { action: KeyAction::PageNext, from: KeyFrom::FrameTap });
            }
            Key::Character("c" | "C") if self.color => {
                self.kaleido = !self.kaleido;
                log::info!("Kaleido 3 preview {}", if self.kaleido { "on" } else { "off" });
                self.dirty = true;
            }
            _ => {}
        }
    }
}

impl ApplicationHandler for Sim {
    fn user_event(&mut self, _el: &ActiveEventLoop, _event: ()) {
        self.events.push_back(Event::Background);
    }

    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.window.is_none()
            && let Err(e) = self.create_window(el)
        {
            self.error = Some(e);
        }
    }

    fn window_event(&mut self, _el: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => self.events.push_back(Event::Quit),
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } | WindowEvent::RedrawRequested => {
                self.dirty = true
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor = Some(position);
                if self.mouse_down {
                    let p = self.clamp_to_panel(position);
                    self.touch(TouchPhase::Move, p);
                }
            }
            WindowEvent::CursorLeft { .. } => {
                if self.mouse_down {
                    self.mouse_down = false;
                    let p = self.cursor.map(|c| self.clamp_to_panel(c)).unwrap_or_default();
                    self.touch(TouchPhase::Up, p);
                }
            }
            WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => {
                let Some(cursor) = self.cursor else { return };
                match state {
                    ElementState::Pressed if !self.mouse_down => {
                        if let Some(p) = self.to_panel(cursor) {
                            self.mouse_down = true;
                            self.touch(TouchPhase::Down, p);
                        }
                    }
                    ElementState::Released if self.mouse_down => {
                        self.mouse_down = false;
                        let p = self.clamp_to_panel(cursor);
                        self.touch(TouchPhase::Up, p);
                    }
                    _ => {}
                }
            }
            WindowEvent::Ime(Ime::Commit(text)) => {
                self.pressed = None;
                self.events.push_back(Event::TextInput { input: TextInput::Insert(text), repeat: false });
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                // No text field uses these, so they're always the buttons.
                // Held keys don't repeat, like the Kindle's buttons.
                let page = match event.logical_key {
                    Key::Named(NamedKey::PageDown) => Some(KeyAction::PageNext),
                    Key::Named(NamedKey::PageUp) => Some(KeyAction::PagePrev),
                    _ => None,
                };
                if let Some(key) = page {
                    if !event.repeat {
                        self.events.push_back(Event::Key { action: key, from: KeyFrom::Button });
                    }
                    return;
                }
                let input = match event.logical_key {
                    Key::Named(NamedKey::Backspace) => Some(TextInput::Backspace),
                    Key::Named(NamedKey::Delete) => Some(TextInput::Delete),
                    Key::Named(NamedKey::ArrowLeft) => Some(TextInput::Left),
                    Key::Named(NamedKey::ArrowRight) => Some(TextInput::Right),
                    Key::Named(NamedKey::Home) => Some(TextInput::Home),
                    Key::Named(NamedKey::End) => Some(TextInput::End),
                    Key::Named(NamedKey::Enter) => Some(TextInput::Submit),
                    Key::Named(NamedKey::Escape) => Some(TextInput::Dismiss),
                    _ => event.text.map(|text| TextInput::Insert(text.to_string())),
                };
                if let Some(input) = input {
                    self.pressed = match event.physical_key {
                        PhysicalKey::Code(code) => Some(code),
                        PhysicalKey::Unidentified(_) => None,
                    };
                    self.events.push_back(Event::TextInput { input, repeat: event.repeat });
                }
            }
            _ => {}
        }
    }
}

/// The shortcut letter for typed `text`: itself on a Latin layout, else (a
/// Russian or Armenian one) the letter at that key on a US keyboard.
fn shortcut(text: &str, pressed: Option<KeyCode>) -> &str {
    if text.is_ascii() {
        return text;
    }
    match pressed {
        Some(KeyCode::KeyC) => "c",
        Some(KeyCode::KeyK) => "k",
        Some(KeyCode::KeyL) => "l",
        Some(KeyCode::KeyP) => "p",
        Some(KeyCode::KeyQ) => "q",
        Some(KeyCode::KeyR) => "r",
        Some(KeyCode::KeyS) => "s",
        Some(KeyCode::KeyT) => "t",
        Some(KeyCode::KeyV) => "v",
        _ => text,
    }
}

fn tint(mode: RefreshMode) -> (u32, u32, u32) {
    match mode {
        RefreshMode::Fast => (230, 50, 50),
        RefreshMode::Ui => (50, 110, 230),
        RefreshMode::Page => (40, 170, 80),
        RefreshMode::Clean => (170, 60, 200),
        RefreshMode::Full => (240, 150, 30),
    }
}

/// VERSO_SIM_BATTERY: `82` is 82%, `82+` charging; unset, no battery.
pub(super) fn sim_battery() -> Option<super::Battery> {
    let value = std::env::var("VERSO_SIM_BATTERY").ok()?;
    let charging = value.ends_with('+');
    let percent = value.trim_end_matches('+').parse::<u8>().ok()?.min(100);
    Some(super::Battery { percent, charging })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcuts_go_by_letter_or_by_key_on_a_non_latin_layout() {
        for (text, pressed, want) in [
            ("l", Some(KeyCode::KeyL), "l"),
            ("д", Some(KeyCode::KeyL), "l"),
            ("Д", Some(KeyCode::KeyL), "l"),
            // Dvorak: the letter typed, not the key's US one.
            ("l", Some(KeyCode::KeyP), "l"),
            ("ж", Some(KeyCode::Semicolon), "ж"),
            ("д", None, "д"),
        ] {
            assert_eq!(shortcut(text, pressed), want, "{text} {pressed:?}");
        }
    }
}
