//! A simulator without a window, for screenshots: plays scripted touches,
//! saves the screen as a PNG after every update, then quits (`--hold`:
//! runs on until stopped, waking only for background work).
//! The device follows the simulator's `--device` preset and its overrides
//! (sim_device.rs): a color preset saves RGB PNGs, through the Kaleido 3
//! preview with VERSO_SIM_KALEIDO=1. The battery follows VERSO_SIM_BATTERY.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::Result;

use super::desktop::sim_battery;
use super::sim_device::SimDevice;
use super::{DeviceInfo, Event, Frontlight, Orientation, Platform, ScriptStep, Touch, TouchPhase, Update, Waker};
use crate::geom::Point;
use crate::gfx::{Canvas, save_gray_png, save_rgba_png};

pub struct Headless {
    info: DeviceInfo,
    /// VERSO_SIM_SIZE: the panel in portrait.
    native: (u32, u32),
    /// `None` is an idle moment between steps, so the app can finish slow
    /// work (like opening a book) before the next step.
    events: VecDeque<Option<Event>>,
    /// Events that wait [`SETTLE`] first, by how many events come before
    /// them, counted from the start.
    settles: Vec<usize>,
    /// Events taken so far.
    taken: usize,
    /// What the "screen" shows: 8-bit gray, or RGBA on a color preset
    /// (saved as an RGB PNG).
    panel: Vec<u8>,
    out: PathBuf,
    wake_tx: std::sync::mpsc::Sender<()>,
    wake_rx: std::sync::mpsc::Receiver<()>,
    light: Option<Frontlight>,
    /// The simulated auto brightness (sim_device.rs): while on and awake, a
    /// level for the room every 5 s.
    ambient: super::sim_device::AmbientReader,
    device: SimDevice,
    busy: bool,
    barrier: bool,
    barrier_since: Instant,
    /// Until when the next event waits for background work.
    settle_at: Option<Instant>,
    /// `--hold`: after the script, wait for background work instead of quitting.
    hold: bool,
}

/// How long `--settle` (and `--sleep`, which settles first) lets
/// background work that doesn't count as busy finish: the library worker
/// prepares sleep pictures after the library stops counting as busy, and on
/// a Kindle sleep comes long after that.
const SETTLE: Duration = Duration::from_secs(1);

impl Headless {
    pub fn new(out: &Path, script: Vec<ScriptStep>, device: SimDevice) -> Result<Self> {
        let (width, height, dpi) = (device.width, device.height, device.dpi);
        let info = DeviceInfo {
            name: format!("Headless simulator ({})", device.name),
            width,
            height,
            dpi,
            color: device.color_mode(),
        };
        // Touch times are made up: each step a second after the last, so
        // nothing counts as a double tap or a long-press by accident.
        let mut t = Instant::now();
        let mut events = VecDeque::new();
        let mut settles = Vec::new();
        let mut hold = false;
        events.push_back(None); // Wait for initial library discovery before playing touches.
        let touch = |events: &mut VecDeque<_>, phase, pos, at: Instant| {
            events.push_back(Some(Event::Touch(Touch { id: 0, phase, pos, time: at })))
        };
        for step in script {
            t += Duration::from_secs(1);
            match step {
                ScriptStep::Text(input) => events.push_back(Some(Event::TextInput { input, repeat: false })),
                ScriptStep::Key(action) => events.push_back(Some(Event::Key { action, from: super::KeyFrom::Button })),
                ScriptStep::Tap(p) => {
                    touch(&mut events, TouchPhase::Down, p, t);
                    touch(&mut events, TouchPhase::Up, p, t + Duration::from_millis(60));
                }
                ScriptStep::LongPress(p) => {
                    let held_at = Instant::now() - Duration::from_secs(1);
                    touch(&mut events, TouchPhase::Down, p, held_at);
                    events.push_back(None); // Let the gesture timer fire before lifting.
                    touch(&mut events, TouchPhase::Up, p, held_at + Duration::from_millis(650));
                }
                ScriptStep::HoldDrag(a, b) => {
                    let held_at = Instant::now() - Duration::from_secs(1);
                    touch(&mut events, TouchPhase::Down, a, held_at);
                    events.push_back(None);
                    touch(&mut events, TouchPhase::Move, b, held_at + Duration::from_millis(600));
                    touch(&mut events, TouchPhase::Up, b, held_at + Duration::from_millis(650));
                }
                ScriptStep::Press(p) => touch(&mut events, TouchPhase::Down, p, t),
                ScriptStep::Settle => settles.push(events.len()),
                ScriptStep::Hold => hold = true,
                ScriptStep::Sleep => {
                    settles.push(events.len());
                    events.push_back(Some(Event::Sleep));
                }
                ScriptStep::Swipe(a, b) => {
                    let mid = Point::new((a.x + b.x) / 2, (a.y + b.y) / 2);
                    touch(&mut events, TouchPhase::Down, a, t);
                    touch(&mut events, TouchPhase::Move, mid, t + Duration::from_millis(50));
                    touch(&mut events, TouchPhase::Move, b, t + Duration::from_millis(100));
                    touch(&mut events, TouchPhase::Up, b, t + Duration::from_millis(120));
                }
            }
            events.push_back(None);
        }
        events.push_back(None);
        if !hold {
            events.push_back(Some(Event::Quit));
        }
        let (wake_tx, wake_rx) = std::sync::mpsc::channel();
        Ok(Self {
            info,
            native: (width, height),
            events,
            settles,
            taken: 0,
            panel: vec![255; (width * height) as usize * if device.color { 4 } else { 1 }],
            out: out.to_owned(),
            wake_tx,
            wake_rx,
            light: device.initial_light(),
            ambient: super::sim_device::AmbientReader::new(device.light_sensor),
            device,
            busy: false,
            barrier: false,
            barrier_since: Instant::now(),
            settle_at: None,
            hold,
        })
    }
}

impl Headless {
    /// While the next event waits for background work: a wake, or nothing.
    fn settle(&mut self) -> Option<Option<Event>> {
        if !self.settles.contains(&self.taken) {
            return None;
        }
        let at = *self.settle_at.get_or_insert_with(|| Instant::now() + SETTLE);
        if let Some(wait) = at.checked_duration_since(Instant::now()) {
            return Some(self.wake_rx.recv_timeout(wait).ok().map(|()| Event::Background));
        }
        self.settle_at = None;
        self.settles.retain(|&i| i != self.taken);
        None
    }
}

impl Platform for Headless {
    fn battery(&mut self) -> Option<super::Battery> {
        sim_battery()
    }
    fn tracks_busy(&self) -> bool {
        true
    }
    fn set_busy(&mut self, busy: bool) {
        self.busy = busy;
    }
    fn waker(&self) -> Waker {
        let tx = self.wake_tx.clone();
        Waker::new(move || {
            let _ = tx.send(());
        })
    }
    fn frontlight(&mut self) -> Option<Frontlight> {
        self.light
    }
    fn initial_frontlight(&mut self) -> Option<super::StartupLight> {
        Some(super::StartupLight { light: self.light, sensor: self.device.light_sensor })
    }
    fn set_auto_brightness(&mut self, on: bool) {
        self.ambient.set_on(on);
    }
    fn set_auto_level(&mut self, level: u8) {
        self.light = self.light.map(|light| Frontlight { brightness: level, ..light });
    }
    fn prepare_sleep(&mut self) -> Result<()> {
        self.ambient.set_asleep(true);
        Ok(())
    }
    fn resume(&mut self) -> Result<()> {
        self.ambient.set_asleep(false);
        Ok(())
    }
    fn set_frontlight(&mut self, value: Frontlight) -> Result<()> {
        self.light = self.device.accept_light(value);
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
        // The screenshot simply comes out in the new orientation.
        let (w, h) = orientation.screen_size(self.native.0, self.native.1);
        (self.info.width, self.info.height) = (w, h);
        self.panel = vec![255; (w * h) as usize * if self.device.color { 4 } else { 1 }];
        Ok(())
    }

    fn next_event(&mut self, timeout: Option<Duration>) -> Result<Option<Event>> {
        // Deterministic for captures: one fixed sample per run (the room's
        // dark sample), sent once auto brightness is on and awake, never a
        // timer. The window simulator keeps the 5 s cadence and the L key.
        if let Some(sample) = self.ambient.take_fixed(&mut self.light) {
            return Ok(Some(Event::AutoLight(sample)));
        }
        if self.wake_rx.try_recv().is_ok() {
            return Ok(Some(Event::Background));
        }
        if let Some(event) = self.settle() {
            return Ok(event);
        }
        if self.events.front().is_some_and(Option::is_none) {
            if !self.barrier {
                self.barrier = true;
                self.barrier_since = Instant::now();
                return Ok(None);
            }
            if self.busy {
                anyhow::ensure!(
                    self.barrier_since.elapsed() < Duration::from_secs(90),
                    "screenshot timed out waiting for background work"
                );
                let wait = timeout.unwrap_or(Duration::from_millis(50)).min(Duration::from_millis(50));
                return Ok(self.wake_rx.recv_timeout(wait).ok().map(|()| Event::Background));
            }
            self.events.pop_front();
            self.taken += 1;
            self.barrier = false;
            if let Some(event) = self.settle() {
                return Ok(event);
            }
        }
        if self.events.is_empty() && self.hold {
            let woke = match timeout {
                Some(wait) => self.wake_rx.recv_timeout(wait).is_ok(),
                None => self.wake_rx.recv().is_ok(),
            };
            return Ok(woke.then_some(Event::Background));
        }
        self.taken += 1;
        let event = self.events.pop_front().unwrap_or(Some(Event::Quit));
        Ok(event)
    }

    fn present(&mut self, canvas: &Canvas, updates: &[Update]) -> Result<()> {
        let (w, h) = (self.info.width, self.info.height);
        let dark = canvas.is_dark();
        if self.device.color {
            for u in updates {
                canvas.copy_rgba(u.rect, &mut self.panel, w as usize, dark);
            }
            if self.device.kaleido {
                let mut shown = self.panel.clone();
                super::kaleido::preview(&mut shown, w as usize, h as usize);
                save_rgba_png(&self.out, w, h, &shown)?;
            } else {
                save_rgba_png(&self.out, w, h, &self.panel)?;
            }
        } else {
            for u in updates {
                canvas.copy_gray(u.rect, &mut self.panel, w as usize, dark);
            }
            save_gray_png(&self.out, w, h, &self.panel)?;
        }
        log::info!("saved {}", self.out.display());
        Ok(())
    }

    fn wait_for_complete(&mut self) -> Result<()> {
        Ok(())
    }
}
