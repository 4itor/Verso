//! Kindle backend: FBInk for the screen, evdev for touch.
//!
//! `poll` waits on the touchscreen fd, the page-key fds (Oasis/Voyage buttons,
//! remotes) and an `eventfd` `Waker` shared with background workers, the remote
//! threads (`verso-remotes`, `verso-remote-port`), the `lipc-wait-event`
//! listeners for `powerd` (thread `verso-power`) and `hal`'s USB events
//! (`verso-hal`, see `power`), the lazy frontlight writer (`verso-light`, see
//! `kindle_light`), the one-shot startup frontlight reader (`verso-frontlight`)
//! and Top Drawer sleep thread (`verso-sleep`). The motion sensor's
//! `verso-motion` thread (`motion.rs`) runs only while auto-rotate is on
//! and the Kindle is awake, and sends turns through the same waker. Opening the touchscreen
//! takes ~80 ms in the kernel, so `verso-input-init` does it while the first
//! frame draws; `finish_startup` (or the first call needing input) joins it.
//! Battery and cable state read `/sys/class/power_supply`
//! directly (<1 ms) with a cached `battStateInfo` `lipc` fallback. Verso
//! sleeps on its own sleep screen and keeps the display and touchscreen.

mod motion;

use std::collections::VecDeque;
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow, bail};

use super::eink::display::{Display, Setup};
pub use super::eink::display::{restore_fb_grayscale, restore_fb_rotate};
use super::eink::event_loop::{
    POLL_FAILED, drain_wake, fd_waker, install_signal_handlers, new_wake_fd, poll_fds, take_quit, wait_ms,
};
use super::eink::input::{self, KeySource, Remote, TouchInput};
use super::kindle_light::FrontlightWriter;
use super::kindle_profiles::{self, Lights};
use super::power::{Hal, Link};
use super::remote::{self, Gate};
use super::touch::Mapping;
use super::{
    Battery, DeviceInfo, DeviceModel, Event, FrameCheck, Frontlight, KeyFrom, Orientation, PageButtons, Platform,
    StartupLight, Unsupported, Update, Waker,
};
use crate::gfx::Canvas;

pub struct Kindle {
    info: DeviceInfo,
    model: DeviceModel,
    /// The model's lights and their range.
    lights: Lights,
    /// Coalescing `verso-light` writer, started on first use (`light_writer`).
    light_writer: Option<FrontlightWriter>,
    /// The profile's facts for the session header.
    profile_line: String,
    display: Display,
    /// `None` until `finish_startup` joins `opening`.
    inputs: Option<Inputs>,
    motion: motion::Found,
    /// Auto-rotate is on, and the thread following the sensor while awake.
    auto_rotate: bool,
    motion_watcher: Option<motion::Watcher>,
    /// Auto brightness is on (`set_auto_brightness`); the `verso-ambient`
    /// reader runs while the probe found a sensor and the Kindle is awake.
    auto_brightness: bool,
    /// A sensor, from the startup reading (`take_frontlight`); `None` until then.
    light_sensor: Option<bool>,
    /// The `verso-ambient` reader's stop flag, its thread (unparked on stop)
    /// and its readings. The thread isn't joined on stop: a `lipc` read in
    /// flight finishes on its own.
    ambient_stop: Option<(std::sync::Arc<AtomicBool>, std::thread::Thread)>,
    ambient_rx: Option<std::sync::mpsc::Receiver<super::ambient::Sample>>,
    /// The Light slider is on screen (`set_auto_light_shown`), for the reader.
    ambient_shown: std::sync::Arc<AtomicBool>,
    /// The light readings after the last wake; dropped at sleep, which ends them.
    wake_light: Option<super::light_trace::WakeReadings>,
    opening: Option<std::thread::JoinHandle<Result<Inputs>>>,
    queue: VecDeque<Event>,
    wake_fd: std::sync::Arc<std::os::fd::OwnedFd>,
    /// `poll`'s list, kept to reuse its allocation: the touchscreen, `wake_fd`,
    /// then the key devices.
    pfds: Vec<libc::pollfd>,
    power: Listener,
    power_rx: std::sync::mpsc::Receiver<Event>,
    /// Into `power_rx`: what `request_sleep`'s thread and the light writer
    /// found.
    sent_tx: std::sync::mpsc::Sender<Event>,
    /// `None` from the channel: the hal listener stopped. Logged on every
    /// firmware, used only where `Cable::use_hal`.
    _hal: Option<Listener>,
    hal_rx: std::sync::mpsc::Receiver<Option<Hal>>,
    frontlight_rx: Option<std::sync::mpsc::Receiver<StartupLight>>,
    battery_poll: super::power::BatteryPoll,
    sleeping: bool,
    status: Option<(Instant, Option<super::power::Status>)>,
    /// Battery and cable from sysfs; powerd (`lipc`) when missing.
    power_files: Option<super::power::PowerFiles>,
    cable: super::power::Cable,
}

struct Inputs {
    touch: TouchInput,
    /// The Kindle's page-turn buttons, if it has any, and the remotes
    /// connected now.
    keys: Vec<KeySource>,
    remotes: std::sync::mpsc::Receiver<Remote>,
    gate: Gate,
    /// When a remote last postponed the idle sleep.
    postponed: Option<Instant>,
    /// The motion sensor's axes, for the session log.
    motion_axes: Option<String>,
}

impl Inputs {
    /// Takes in what the remote threads sent, and says whether there was
    /// anything. Presses while `asleep` are dropped.
    fn take_remotes(&mut self, queue: &mut VecDeque<Event>, asleep: bool) -> bool {
        let mut took = false;
        while let Ok(remote) = self.remotes.try_recv() {
            took = true;
            match remote {
                Remote::Found(source) => self.keys.push(source),
                Remote::Page(action) => {
                    log::debug!("remote port: {action:?}");
                    if !asleep && self.gate.accept((input::PORT_ID, 0), Instant::now()) {
                        queue.push_back(Event::Key { action, from: KeyFrom::Remote });
                        self.remote_used();
                    }
                }
            }
        }
        took
    }

    /// Reads the key devices whose poll flags are set. Losing one isn't worth
    /// ending the session over: the touchscreen still turns pages. A remote
    /// pressed while `asleep` doesn't postpone the Kindle's suspend.
    fn read_keys(
        &mut self,
        pfds: &[libc::pollfd],
        orientation: Orientation,
        queue: &mut VecDeque<Event>,
        asleep: bool,
    ) {
        let mut remote_used = false;
        for i in (0..pfds.len()).rev().filter(|&i| pfds[i].revents != 0) {
            let source = &mut self.keys[i];
            let before = queue.len();
            let read = if pfds[i].revents & POLL_FAILED != 0 {
                Err(anyhow!("poll flags {:#x}", pfds[i].revents))
            } else {
                source.read(orientation, &mut self.gate, queue)
            };
            remote_used |= source.is_remote() && queue.len() > before;
            if let Err(e) = read {
                log::info!("{}: gone: {e:#}", source.label());
                self.keys.remove(i);
            }
        }
        if remote_used && !asleep {
            self.remote_used();
        }
    }

    /// A remote in use keeps the Kindle awake like a touch does; powerd
    /// doesn't see every remote.
    fn remote_used(&mut self) {
        const EVERY: Duration = Duration::from_secs(60);
        if self.postponed.is_some_and(|at| at.elapsed() < EVERY) {
            return;
        }
        self.postponed = Some(Instant::now());
        // Starting lipc-set-prop takes ~29 ms.
        let postpone = std::thread::Builder::new().name("verso-postpone".into()).spawn(|| {
            if let Err(e) = super::awake::postpone_sleep() {
                log::debug!("{e:#}");
            }
        });
        if let Err(e) = postpone {
            log::warn!("couldn't start the sleep postponing thread: {e}");
        }
    }
}

/// Follows remotes on two threads, until the process ends.
fn start_remotes(held: Vec<String>, tx: std::sync::mpsc::Sender<Remote>, waker: Waker) {
    let (port_tx, port_waker) = (tx.clone(), waker.clone());
    let watch = std::thread::Builder::new().name("verso-remotes".into()).spawn(move || {
        let held: Vec<&str> = held.iter().map(String::as_str).collect();
        input::watch(&held, |source| {
            let _ = tx.send(Remote::Found(source));
            waker.wake();
        });
    });
    let port = std::thread::Builder::new().name("verso-remote-port".into()).spawn(move || match remote::listen() {
        Ok(listener) => {
            log::info!("remote port: {}", remote::PORT);
            remote::serve(&listener, |action| {
                let _ = port_tx.send(Remote::Page(action));
                port_waker.wake();
            });
        }
        Err(e) => log::warn!("remote port {}: {e}", remote::PORT),
    });
    for e in [watch.err(), port.err()].into_iter().flatten() {
        log::warn!("couldn't start a remote thread: {e}");
    }
}

/// Starts a process, about 29 ms.
fn powerd_status() -> Option<super::power::Status> {
    let out = std::process::Command::new("lipc-get-prop").args(["com.lab126.powerd", "battStateInfo"]).output().ok()?;
    out.status.success().then(|| super::power::Status::parse(&out.stdout))?
}

impl Kindle {
    pub fn open() -> Result<Self> {
        install_signal_handlers();
        let t0 = Instant::now();
        log::info!("startup: opening display (FBInk)");
        let display =
            Display::open(|st| Ok(Setup::kindle(kindle_profiles::lookup(st.device_id).and_then(|p| p.upright))))?;
        let display_us = t0.elapsed().as_micros();
        let id = display.session.device_id;
        log::info!(
            "startup: display ready ({}, {}x{}, id={:#06x}); opening input and power",
            display.name,
            display.width,
            display.height,
            id,
        );
        let profile = kindle_profiles::lookup(id);
        // A model missing from the table may have buttons.
        let buttons = profile.map_or(Some(PageButtons::Named), |p| p.page_buttons);
        let mapping = Mapping {
            width: display.width,
            height: display.height,
            swap_axes: display.touch_swap_axes,
            mirror_x: display.touch_mirror_x,
            mirror_y: display.touch_mirror_y,
            // `finish_startup` applies the settings' orientation.
            orientation: Orientation::Portrait,
            cold_spots: profile.map_or(&[], |p| p.cold_spots),
        };
        let wake_fd = new_wake_fd()?;
        let waker = fd_waker(wake_fd.clone());
        let motion = motion::Found::scan();
        let motion_probe = motion.clone();
        let frame_tap = input::find_named(remote::FRAME_TAP);
        let frame_tap_path = frame_tap.clone();
        let opening = std::thread::Builder::new().name("verso-input-init".into()).spawn(move || {
            let started = Instant::now();
            let (touch, buttons) = input::open(mapping, buttons)?;
            log::debug!("startup stage: kindle input open input_us={}", started.elapsed().as_micros());
            let tap = frame_tap_path.as_deref().and_then(input::open_frame_tap);
            let held = std::iter::once(touch.path()).chain(buttons.iter().chain(&tap).map(KeySource::path));
            let held = held.map(str::to_owned).collect();
            let (tx, remotes) = std::sync::mpsc::channel();
            start_remotes(held, tx, waker);
            let keys = buttons.into_iter().chain(tap).collect();
            let motion_axes = motion_probe.axes();
            Ok(Inputs { touch, keys, remotes, gate: Gate::default(), postponed: None, motion_axes })
        })?;
        let model = DeviceModel {
            eclipse_waveforms: display.session.has_eclipse_wfm,
            accelerometer: motion.can_auto_rotate(),
            frame_tap: frame_tap.is_some(),
            ..kindle_profiles::model(profile, id, &display.name)
        };
        let lights = Lights::for_profile(profile);
        let profile_line = match profile {
            Some(p) => format!(
                "model: {} ({}), light: {}, page buttons: {}, epdc: {:?}",
                p.model,
                if p.tested { "tested" } else { "untested" },
                lights.describe(),
                if p.page_buttons.is_some() { "yes" } else { "no" },
                p.epdc,
            ),
            None => format!("model: not in the profile table, {} (untested), light: {}", model.name, lights.describe()),
        };
        let color = if display.session.has_color_panel && display.session.bpp == 32 {
            crate::gfx::ColorMode::Color32
        } else {
            crate::gfx::ColorMode::Gray8
        };
        let info = DeviceInfo {
            name: display.name.clone(),
            width: display.width,
            height: display.height,
            dpi: display.dpi,
            color,
        };
        let t_pw = Instant::now();
        let (tx, power_rx) = std::sync::mpsc::channel();
        let sent_tx = tx.clone();
        let power = Listener::start(
            "verso-power",
            "com.lab126.powerd",
            super::power::EVENTS,
            super::power::parse,
            {
                let mut trace = super::power::Trace::default();
                move |line| if trace.shows(line, Instant::now()) { log::Level::Info } else { log::Level::Debug }
            },
            // Without power events we cannot safely own the display. Exit via
            // the launcher rather than leave an unresponsive reader running.
            (Event::Quit, "power event listener stopped; returning to Kindle UI"),
            tx,
            fd_waker(wake_fd.clone()),
        )?;
        let (hal_tx, hal_rx) = std::sync::mpsc::channel();
        let hal = Listener::start(
            "verso-hal",
            "com.lab126.hal",
            Hal::EVENTS,
            |line| Hal::parse(line).map(Some),
            // `hal_event` logs the ones it uses.
            |_| log::Level::Debug,
            (None, "hal listener stopped; asking powerd about cables"),
            hal_tx,
            fd_waker(wake_fd.clone()),
        )
        .inspect_err(|e| log::warn!("couldn't start the hal listener: {e}"))
        .ok();
        let mut cable = super::power::Cable::default();
        // Mass-storage firmware: udev sends usbConfigured itself.
        if hal.is_some()
            && std::fs::read_to_string("/lib/udev/bin/notifyusb").is_ok_and(|s| s.contains("usbConfigured"))
        {
            cable.use_hal();
        }
        let power_events_us = t_pw.elapsed().as_micros();
        let frontlight_rx = spawn_frontlight_read(fd_waker(wake_fd.clone()), lights);
        let t_pf = Instant::now();
        let power_files = super::power::PowerFiles::find(
            std::path::Path::new("/sys/class/power_supply"),
            std::path::Path::new("/sys/class/udc"),
        );
        let power_files_us = t_pf.elapsed().as_micros();
        log::debug!(
            "startup stage: kindle open display_us={display_us} power_events_us={power_events_us} power_files_us={power_files_us} total_us={} (input opening in the background)",
            t0.elapsed().as_micros(),
        );
        Ok(Self {
            info,
            model,
            lights,
            light_writer: None,
            profile_line,
            display,
            inputs: None,
            motion,
            auto_rotate: false,
            motion_watcher: None,
            auto_brightness: false,
            light_sensor: None,
            ambient_stop: None,
            ambient_rx: None,
            ambient_shown: std::sync::Arc::default(),
            wake_light: None,
            opening: Some(opening),
            queue: VecDeque::new(),
            wake_fd,
            pfds: Vec::new(),
            power,
            power_rx,
            sent_tx,
            _hal: hal,
            hal_rx,
            frontlight_rx,
            battery_poll: super::power::BatteryPoll::new(Instant::now()),
            sleeping: false,
            status: None,
            power_files,
            cable,
        })
    }

    fn system_status(&mut self) -> Option<super::power::Status> {
        // The fallback when sysfs is missing. Battery and USB queries share
        // one snapshot: power events, USB, wake and the battery poll replace
        // it, otherwise it lasts 5 minutes, since each read starts a process
        // (~29 ms) on the UI thread.
        if let Some((at, status)) = self.status
            && at.elapsed() < Duration::from_secs(5 * 60)
        {
            return status;
        }
        let status = powerd_status();
        self.status = Some((Instant::now(), status));
        status
    }

    fn system_event(&mut self, event: Event) -> Event {
        if matches!(event, Event::PowerChanged | Event::Usb(_) | Event::Wake) {
            self.status = None;
            self.battery_poll.reset(Instant::now());
        }
        if event == Event::Wake {
            self.cable.forget();
            crate::platform::wifi::forget_enable();
        }
        if let Event::Usb(connected) = event {
            self.cable.recheck(Instant::now());
            self.log_power(if connected { "charging event" } else { "notCharging event" });
        }
        event
    }

    /// A hal event that may change the answer becomes a cable read.
    fn hal_event(&mut self, event: Option<Hal>) -> Option<Event> {
        let Some(event) = event else {
            self.cable.drop_hal();
            return Some(Event::PowerChanged);
        };
        self.log_power(&format!("hal {}", event.name()));
        self.cable.hal(event).then_some(Event::PowerChanged)
    }

    fn log_power(&self, when: &str) {
        let files = self.power_files.as_ref().map_or_else(|| "no sysfs".to_owned(), |f| f.describe());
        log::info!("power: {when}: {files}");
    }

    /// Page buttons follow the touchscreen's grab, and remotes drop what was
    /// pressed meanwhile. A failure is logged rather than fatal: it only costs
    /// the buttons' exclusivity, or the remote is gone and the next poll says so.
    fn grab_buttons(&mut self, grab: bool) {
        for source in &mut self.inputs_mut().keys {
            if let Err(e) = source.grab(grab) {
                log::warn!("{e:#}");
            }
        }
    }

    /// The light writer, started on first use.
    fn light_writer(&mut self) -> Result<&FrontlightWriter> {
        if self.light_writer.is_none() {
            let (tx, waker) = (self.sent_tx.clone(), self.waker());
            let write = move |name: &'static str, value: u8| {
                let written = set_property(name, value);
                if name != "flAuto" {
                    return written;
                }
                // A Kindle may take the write and go back to 0, as the base
                // PW6 does. Turned off, powerd leaves the light where it is.
                let refused = value == 1 && (written.is_err() || property("flAuto") == Some(0));
                let level = || property("flIntensity").and_then(|v| u8::try_from(v).ok()).map(Event::LightLevel);
                let event = match value {
                    0 => level(),
                    _ => refused.then_some(Event::AutoBrightnessRefused),
                };
                if let Some(event) = event {
                    let _ = tx.send(event);
                    waker.wake();
                }
                written?;
                anyhow::ensure!(!refused, "powerd's flAuto went back to 0");
                Ok(())
            };
            let writer = FrontlightWriter::start(self.lights, write).context("couldn't start frontlight writer")?;
            self.light_writer = Some(writer);
        }
        Ok(self.light_writer.as_ref().expect("just started"))
    }

    /// Turns powerd's auto brightness on or off, once the probe found a sensor.
    fn write_auto_brightness(&mut self) {
        if self.light_sensor != Some(true) {
            return;
        }
        let on = self.auto_brightness;
        match self.light_writer() {
            Ok(writer) => writer.set_auto(on),
            Err(e) => log::error!("{e:#}"),
        }
    }

    /// Follows the light powerd sets while auto brightness is on, the
    /// probe found a sensor and the Kindle is awake. Stopping sets the flag
    /// only: a read in flight finishes on its own (its result goes to a
    /// dropped receiver).
    fn sync_ambient(&mut self) {
        let wanted = super::ambient::should_run(self.auto_brightness, self.light_sensor, !self.sleeping);
        if !wanted {
            if let Some((stop, thread)) = self.ambient_stop.take() {
                let _ = self.ambient_rx.take();
                stop.store(true, Ordering::Relaxed);
                thread.unpark();
            }
        } else if self.ambient_stop.is_none() {
            let (tx, rx) = std::sync::mpsc::channel();
            let stop = std::sync::Arc::new(AtomicBool::new(false));
            let (thread_stop, waker, shown) = (stop.clone(), self.waker(), self.ambient_shown.clone());
            let spawned = std::thread::Builder::new().name("verso-ambient".into()).spawn(move || {
                use super::ambient::{POLL, POLL_SHOWN, read_sample, run};
                let poll = || if shown.load(Ordering::Relaxed) { POLL_SHOWN } else { POLL };
                run(tx, waker, thread_stop, poll, read_sample);
            });
            match spawned {
                Ok(handle) => {
                    self.ambient_stop = Some((stop, handle.thread().clone()));
                    self.ambient_rx = Some(rx);
                }
                Err(e) => log::warn!("couldn't start following auto brightness: {e}"),
            }
        }
    }

    /// Follows the sensor while auto-rotate is on and the Kindle is awake.
    /// Each start sends the orientation it reads at once.
    fn sync_motion(&mut self) {
        let wanted = self.auto_rotate && !self.sleeping && self.motion.can_auto_rotate();
        if !wanted {
            self.motion_watcher = None;
        } else if self.motion_watcher.is_none() {
            match motion::Watcher::start(&self.motion, self.waker()) {
                Ok(watcher) => self.motion_watcher = Some(watcher),
                Err(e) => log::warn!("couldn't start following the motion sensor: {e:#}"),
            }
        }
    }

    fn inputs_mut(&mut self) -> &mut Inputs {
        self.inputs.as_mut().expect("finish_startup opens the inputs first")
    }

    /// What the threads that wake `poll` through `wake_fd` sent, except the
    /// workers, which send nothing: `Some(None)` when something was read
    /// but there is nothing to deliver (a hal event that changes nothing, a
    /// remote connecting).
    fn take_sent(&mut self) -> Option<Option<Event>> {
        if let Some(light) = self.take_frontlight() {
            return Some(Some(Event::Frontlight(light)));
        }
        if let Ok(e) = self.power_rx.try_recv() {
            return Some(Some(self.system_event(e)));
        }
        if let Some(sample) = self.ambient_rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            return Some(Some(Event::AutoLight(sample)));
        }
        if let Some(turn) = self.motion_watcher.as_ref().and_then(|w| w.turns.try_recv().ok()) {
            return Some(Some(Event::Turned(turn)));
        }
        if let Ok(e) = self.hal_rx.try_recv() {
            return Some(self.hal_event(e));
        }
        let inputs = self.inputs.as_mut().expect("finish_startup opened the inputs");
        inputs.take_remotes(&mut self.queue, self.sleeping).then(|| self.queue.pop_front())
    }

    /// The startup reading, once: as `Event::Frontlight` or, when ready
    /// before the first frame, through `initial_frontlight`. Either way the
    /// probe result may start auto brightness (already on when Verso opened;
    /// the launcher turned powerd's off).
    fn take_frontlight(&mut self) -> Option<StartupLight> {
        let rx = self.frontlight_rx.as_ref()?;
        let reading = match rx.try_recv() {
            Ok(reading) => reading,
            Err(std::sync::mpsc::TryRecvError::Empty) => return None,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => StartupLight::default(),
        };
        self.frontlight_rx = None;
        self.light_sensor = Some(reading.sensor);
        if self.auto_brightness {
            self.write_auto_brightness();
        }
        self.sync_ambient();
        Some(reading)
    }
}

impl Platform for Kindle {
    fn charge_now(&self) -> Option<u64> {
        self.power_files.as_ref()?.charge_now()
    }

    fn battery(&mut self) -> Option<Battery> {
        if let Some(files) = &self.power_files {
            let started = Instant::now();
            let battery = files.battery();
            log::debug!("battery read in {} us: {battery:?}", started.elapsed().as_micros());
            if battery.is_some() {
                return battery;
            }
        }
        if let Some(battery) = self.system_status().and_then(|s| s.battery) {
            return Some(battery);
        }
        let percent = property("battLevel")?;
        let charging = property("isCharging")? != 0;
        Some(Battery { percent: percent.clamp(0, 100) as u8, charging })
    }

    fn usb_connected(&mut self) -> Option<bool> {
        // Unlike isCharging, this stays true for a full battery on a cable.
        // usbState is an undocumented enum and does not mean "connected != 0".
        let usb = match self.power_files.as_ref().and_then(|f| f.link()) {
            // Asking powerd would delay the first frame: ask at the first
            // recheck instead.
            Some(Link::Unsure) if self.opening.is_some() => {
                self.cable.recheck(Instant::now());
                return None;
            }
            Some(link) => self.cable.computer(link, || {
                let usb = powerd_status().and_then(|s| s.usb);
                log::info!("power: powerd usb={usb:?}");
                usb
            }),
            None => self.system_status()?.usb?,
        };
        Some(self.cable.settle(usb, Instant::now()))
    }

    fn finish_startup(&mut self) -> Result<()> {
        let Some(opening) = self.opening.take() else { return Ok(()) };
        let started = Instant::now();
        let opened = opening.join().map_err(|_| anyhow!("the input thread panicked")).and_then(|r| r);
        let mut inputs = match opened {
            Ok(inputs) => inputs,
            Err(e) => {
                if let Some(Unsupported(reason)) = e.downcast_ref::<Unsupported>() {
                    self.display.show_refusal(reason);
                }
                return Err(e);
            }
        };
        self.power.wait_started()?;
        inputs.touch.set_orientation(self.display.orientation);
        log::info!("session touch: {}", inputs.touch.summary());
        // Only the Kindle's own so far; remotes log themselves.
        let label = |label: &str| inputs.keys.iter().find(|k| k.label().starts_with(label)).map(KeySource::summary);
        log::info!("session page buttons: {}", label("page buttons").unwrap_or_else(|| "none".into()));
        log::info!("session double-tap: {}", label("double-tap").unwrap_or_else(|| "none".into()));
        if let Some(axes) = &inputs.motion_axes {
            log::info!("session motion sensor: {axes}");
        }
        log::debug!("startup stage: kindle input ready waited_us={}", started.elapsed().as_micros());
        self.inputs = Some(inputs);
        Ok(())
    }

    fn prepare_sleep(&mut self) -> Result<()> {
        self.finish_startup()?;
        self.inputs_mut().touch.end_wake_trace("sleep");
        self.sleeping = true;
        self.wake_light = None;
        self.sync_motion();
        self.sync_ambient();
        self.queue.clear();
        if let Some(writer) = &self.light_writer {
            // A level still pending (a drag) must not reach powerd after the
            // screensaver turned the light off.
            writer.reset();
        }
        Ok(())
    }

    fn before_report(&mut self) {
        if let Some(inputs) = &self.inputs {
            inputs.touch.log_wake_trace();
        }
    }

    fn resume(&mut self) -> Result<()> {
        self.finish_startup()?;
        // Touches, button and remote presses made while asleep are dropped.
        self.inputs_mut().touch.resync()?;
        self.display.restore_rotation();
        self.grab_buttons(true);
        self.queue.clear();
        self.sleeping = false;
        self.sync_motion();
        self.sync_ambient();
        self.battery_poll.wake(Instant::now());
        if let Some(writer) = &self.light_writer {
            writer.reset();
        }
        Ok(())
    }
    fn waker(&self) -> Waker {
        fd_waker(self.wake_fd.clone())
    }
    /// powerd's `powerButton` property, the button's own path, so
    /// `goingToScreenSaver` follows as for a press. While
    /// `preventScreenSaver` is set powerd would ignore it, so that's
    /// refused instead. `lipc` runs on a one-shot `verso-sleep` thread.
    fn request_sleep(&mut self) {
        let (tx, waker) = (self.sent_tx.clone(), self.waker());
        let spawned = std::thread::Builder::new().name("verso-sleep".into()).spawn(move || {
            let refusal = match super::awake::kept_awake() {
                Ok(true) => Some(super::SleepRefusal::KeptAwake),
                // Unreadable: ask anyway.
                Ok(false) | Err(_) => set_property("powerButton", 1)
                    .inspect_err(|e| log::error!("asking powerd to sleep: {e:#}"))
                    .err()
                    .map(|_| super::SleepRefusal::Failed),
            };
            if let Some(refusal) = refusal {
                log::info!("sleep refused: {refusal:?}");
                let _ = tx.send(Event::SleepRefused(refusal));
                waker.wake();
            }
        });
        if let Err(e) = spawned {
            log::error!("starting the sleep thread: {e}");
            self.queue.push_back(Event::SleepRefused(super::SleepRefusal::Failed));
        }
    }
    fn frontlight(&mut self) -> Option<Frontlight> {
        self.lights.reading(property("flIntensity"), property("currentAmberLevel"))
    }
    fn initial_frontlight(&mut self) -> Option<StartupLight> {
        self.take_frontlight()
    }
    fn set_auto_brightness(&mut self, on: bool) {
        self.auto_brightness = on;
        self.write_auto_brightness();
        self.sync_ambient();
    }
    fn set_auto_level(&mut self, level: u8) {
        match self.light_writer() {
            Ok(writer) => writer.set_auto_level(level),
            Err(e) => log::error!("{e:#}"),
        }
    }
    fn set_auto_light_shown(&mut self, shown: bool) {
        if self.ambient_shown.swap(shown, Ordering::Relaxed) != shown
            && let Some((_, thread)) = &self.ambient_stop
        {
            thread.unpark();
        }
    }
    fn log_sleep_light(&mut self, known: Option<Frontlight>) {
        super::light_trace::log_sleep(known, self.auto_brightness);
    }
    fn log_wake_light(&mut self, known: Option<Frontlight>) {
        self.wake_light = super::light_trace::WakeReadings::start(known, property)
            .inspect_err(|e| log::warn!("couldn't start reading the light after the wake: {e}"))
            .ok();
    }
    fn set_frontlight(&mut self, value: Frontlight) -> Result<()> {
        self.light_writer()?.set(value);
        Ok(())
    }

    fn info(&self) -> &DeviceInfo {
        &self.info
    }

    fn model(&self) -> DeviceModel {
        self.model.clone()
    }

    fn session_details(&self) -> Vec<String> {
        let s = &self.display.session;
        vec![
            format!("fbink: {}", s.fbink_version),
            format!("device: {} ({}, {}, id={:#06x})", s.device_name, s.codename, s.platform, s.device_id),
            self.profile_line.clone(),
            format!(
                "display: view {}x{}+{}+{}, screen {}x{}, stride {}, {} bpp, pxfmt={}, color={}, eclipse={}, {} dpi, mtk={}, inverted={}, rotate={}, grayscale={:?}, dark rendering={:?}, dark={:?}",
                s.view_width,
                s.view_height,
                s.view_hori_origin,
                s.view_vert_origin,
                s.screen_width,
                s.screen_height,
                s.stride,
                s.bpp,
                s.pixel_format,
                s.has_color_panel,
                s.has_eclipse_wfm,
                s.dpi,
                s.is_mtk,
                s.inverted,
                self.display.rotate_found(),
                self.display.grayscale_found(),
                self.display.rendering(),
                self.display.dark_refresh(),
            ),
            // Touch, page buttons and the motion sensor's axes are logged
            // by `finish_startup`.
            self.motion.describe(),
            format!(
                "battery: {}, computer: {}",
                if self.power_files.as_ref().is_some_and(|f| f.battery().is_some()) { "sysfs" } else { "powerd" },
                if self.cable.uses_hal() { "hal usbConfigured" } else { "powerd usb" },
            ),
        ]
    }

    fn set_orientation(&mut self, orientation: Orientation) -> Result<()> {
        self.display.orientation = orientation;
        // Before `finish_startup` (the settings' orientation, ahead of the
        // first frame), it picks this up from the display.
        if let Some(inputs) = &mut self.inputs {
            inputs.touch.set_orientation(orientation);
        }
        (self.info.width, self.info.height) = orientation.screen_size(self.display.width, self.display.height);
        // Touches and button presses already queued were mapped for the old
        // orientation.
        self.queue.retain(|e| !matches!(e, Event::Touch(_) | Event::Key { .. }));
        Ok(())
    }

    fn set_dark_refresh(&mut self, dark: super::DarkRefresh) {
        self.display.set_dark_refresh(dark);
    }

    fn set_auto_rotate(&mut self, on: bool) {
        self.auto_rotate = on;
        self.sync_motion();
    }

    fn held_orientation(&mut self) -> Option<Orientation> {
        self.motion.held()
    }

    fn next_event(&mut self, timeout: Option<Duration>) -> Result<Option<Event>> {
        self.finish_startup()?;
        let deadline = timeout.map(|t| Instant::now() + t);
        loop {
            // A failed persistence barrier can refuse this exit. Consume the
            // request once so input remains usable and the user can retry.
            if take_quit() {
                return Ok(Some(Event::Quit));
            }
            match self.take_sent() {
                Some(Some(e)) => return Ok(Some(e)),
                Some(None) => continue,
                None => {}
            }
            if let Some(e) = self.queue.pop_front() {
                return Ok(Some(e));
            }
            if !self.sleeping
                && let Some(read) = self.battery_poll.take_due(Instant::now())
            {
                // The powerd snapshot is as old as the period: kept, the poll
                // would read it again and ask powerd only every other time.
                self.status = None;
                if read == super::power::BatteryRead::WakeRecheck {
                    self.battery_snapshot("wake recheck");
                }
                return Ok(Some(Event::PowerChanged));
            }
            if !self.sleeping && self.cable.take_due(Instant::now()) {
                self.status = None;
                self.log_power("read again");
                return Ok(Some(Event::PowerChanged));
            }
            // Poll at least once, even when the deadline has passed (a zero
            // timeout means "anything waiting?").
            let poll_deadline = if self.sleeping {
                deadline
            } else {
                [deadline, Some(self.battery_poll.due()), self.cable.next_due()].into_iter().flatten().min()
            };
            let wait = wait_ms(poll_deadline);
            use std::os::fd::AsRawFd;
            let inputs = self.inputs.as_mut().expect("finish_startup opened the inputs");
            let fds =
                [inputs.touch.fd(), self.wake_fd.as_raw_fd()].into_iter().chain(inputs.keys.iter().map(KeySource::fd));
            let Some(rc) = poll_fds(&mut self.pfds, fds, wait)? else {
                continue; // a signal; QUIT is checked at the top
            };
            if rc > 0 {
                if self.pfds[1].revents & libc::POLLIN != 0 {
                    let value = drain_wake(self.wake_fd.as_raw_fd());
                    // What the waking thread sent, so a hal, motion or
                    // remote wakeup is one event, not `Background` first.
                    let sent = self.take_sent();
                    let (event, background) = super::after_wake(value, sent);
                    if background {
                        self.queue.push_back(Event::Background);
                    }
                    match event {
                        Some(e) => return Ok(Some(e)),
                        None => continue,
                    }
                }
                let pfd = &self.pfds[0];
                if pfd.revents & POLL_FAILED != 0 {
                    bail!("the touchscreen stopped working (poll flags {:#x})", pfd.revents);
                }
                let inputs = self.inputs.as_mut().expect("finish_startup opened the inputs");
                if pfd.revents & libc::POLLIN != 0 {
                    inputs.touch.read(&mut self.queue)?;
                }
                inputs.read_keys(&self.pfds[2..], self.display.orientation, &mut self.queue, self.sleeping);
                if self.sleeping {
                    // Read only to drain the devices: touches and presses
                    // while asleep would arm gesture timers for nothing.
                    self.queue.clear();
                }
            }
            if self.queue.is_empty() && deadline.is_some_and(|d| Instant::now() >= d) {
                return Ok(None);
            }
        }
    }

    fn set_next_swipe(&mut self, swipe: Option<super::TurnDirection>) {
        self.display.set_next_swipe(swipe);
    }

    fn present(&mut self, canvas: &Canvas, updates: &[Update]) -> Result<()> {
        self.display.present(canvas, updates)
    }

    fn wait_for_complete(&mut self) -> Result<()> {
        self.display.wait_for_complete();
        Ok(())
    }

    fn check_frame(&mut self, canvas: &Canvas) -> Option<FrameCheck> {
        Some(self.display.check_frame(canvas))
    }

    fn failed_refreshes(&self) -> u32 {
        self.display.failed_refreshes
    }
}

/// Reads the light off the UI thread (two lipc calls). For a model missing
/// from the profile table this is also the probe: no `flIntensity` hides
/// the light controls, no `currentAmberLevel` the warmth slider. With a
/// light, it probes the ambient light sensor (`alsLux`) too: powerd
/// answering with an integer is what auto brightness needs anyway.
fn spawn_frontlight_read(waker: Waker, lights: Lights) -> Option<std::sync::mpsc::Receiver<StartupLight>> {
    let (tx, rx) = std::sync::mpsc::channel();
    match std::thread::Builder::new().name("verso-frontlight".into()).spawn(move || {
        let started = Instant::now();
        let fl = property("flIntensity");
        let amber = property("currentAmberLevel");
        log::info!(
            "session frontlight: flIntensity={}, currentAmberLevel={}",
            if fl.is_some() { "yes" } else { "no" },
            if amber.is_some() { "yes" } else { "no" },
        );
        let light = lights.reading(fl, amber);
        let sensor = light.is_some() && super::ambient::read_lux().is_some();
        log::info!("session light sensor: {}", if sensor { "yes" } else { "no" });
        log::debug!("frontlight read off-thread in {} us: {light:?}", started.elapsed().as_micros());
        let _ = tx.send(StartupLight { light, sensor });
        waker.wake();
    }) {
        Ok(_) => Some(rx),
        Err(e) => {
            log::warn!("couldn't start frontlight thread: {e}");
            None
        }
    }
}
fn property(name: &str) -> Option<i32> {
    let out = std::process::Command::new("lipc-get-prop").args(["com.lab126.powerd", name]).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().parse().ok()).flatten()
}
fn set_property(name: &str, value: u8) -> Result<()> {
    let status =
        std::process::Command::new("lipc-set-prop").args(["com.lab126.powerd", name, &value.to_string()]).status()?;
    anyhow::ensure!(status.success(), "couldn't set powerd's {name}");
    Ok(())
}
/// A `lipc-wait-event -m` child and the thread reading it.
struct Listener {
    /// The child, once its thread has started it.
    child: std::sync::Arc<std::sync::Mutex<Option<std::process::Child>>>,
    join: Option<std::thread::JoinHandle<()>>,
    shutdown: std::sync::Arc<AtomicBool>,
    /// Whether the child started; taken by `wait_started`.
    started: Option<std::sync::mpsc::Receiver<io::Result<()>>>,
}
impl Listener {
    /// Starts the thread, which spawns `lipc-wait-event` itself: the fork
    /// (~5 ms) stays off the UI thread, and `PR_SET_PDEATHSIG` fires when the
    /// *thread* that forked the child exits, so that must be the thread that
    /// lives as long as the listener (never a short-lived one). `level` says
    /// how to log each line. `stopped` is sent, and its note logged, if the
    /// child ends or can't start.
    fn start<T: Send + 'static>(
        thread: &str,
        publisher: &'static str,
        events: &'static str,
        parse: fn(&str) -> Option<T>,
        mut level: impl FnMut(&str) -> log::Level + Send + 'static,
        stopped: (T, &'static str),
        tx: std::sync::mpsc::Sender<T>,
        waker: Waker,
    ) -> Result<Self> {
        let child = std::sync::Arc::new(std::sync::Mutex::new(None));
        let shutdown = std::sync::Arc::new(AtomicBool::new(false));
        let (started_tx, started) = std::sync::mpsc::channel();
        let (slot, stopping) = (child.clone(), shutdown.clone());
        let join = std::thread::Builder::new().name(thread.into()).spawn(move || {
            let spawned = {
                // Under the lock, so `drop` either sees the child or stops it starting.
                let mut slot = slot.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                if stopping.load(Ordering::Relaxed) {
                    return;
                }
                match listener_command(publisher, events).spawn() {
                    Ok(mut child) => {
                        let stdout = child.stdout.take().expect("piped events");
                        *slot = Some(child);
                        let _ = started_tx.send(Ok(()));
                        Some(stdout)
                    }
                    Err(e) => {
                        let _ = started_tx.send(Err(e));
                        None
                    }
                }
            };
            for line in spawned.into_iter().flat_map(|out| lossy_lines(std::io::BufReader::new(out))) {
                log::log!(level(&line), "{publisher}: {line}");
                let Some(e) = parse(&line) else { continue };
                if tx.send(e).is_err() {
                    return;
                }
                waker.wake();
            }
            if !stopping.load(Ordering::Relaxed) {
                log::warn!("{}", stopped.1);
                let _ = tx.send(stopped.0);
                waker.wake();
            }
        })?;
        Ok(Self { child, join: Some(join), shutdown, started: Some(started) })
    }

    /// Waits until the listener runs; failing to start it ends startup.
    fn wait_started(&mut self) -> Result<()> {
        if let Some(started) = self.started.take() {
            started.recv().context("the listener thread stopped")?.context("couldn't start lipc-wait-event")?;
        }
        Ok(())
    }
}

/// Lines up to a read error, with invalid UTF-8 replaced: a stray byte in an
/// event must not end the listener, whose end reads as the publisher stopping.
fn lossy_lines(mut reader: impl std::io::BufRead) -> impl Iterator<Item = String> {
    let mut buf = Vec::new();
    std::iter::from_fn(move || {
        buf.clear();
        match reader.read_until(b'\n', &mut buf) {
            Ok(0) | Err(_) => None,
            Ok(_) => {
                let line = String::from_utf8_lossy(&buf);
                Some(line.trim_end_matches(['\n', '\r']).to_owned())
            }
        }
    })
}

fn listener_command(publisher: &str, events: &str) -> std::process::Command {
    use std::os::unix::process::CommandExt;
    let mut command = std::process::Command::new("lipc-wait-event");
    command.args(["-m", publisher, events]).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null());
    let parent = std::process::id() as libc::pid_t;
    // SAFETY: only async-signal-safe syscalls run between fork and exec.
    // The listener must also exit when Verso is killed without running Drop.
    unsafe {
        command.pre_exec(move || {
            if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM) != 0 {
                return Err(io::Error::last_os_error());
            }
            if libc::getppid() != parent {
                return Err(io::Error::from_raw_os_error(libc::ECHILD));
            }
            Ok(())
        });
    }
    command
}

impl Drop for Listener {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::Relaxed);
        if let Some(mut child) = self.child.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}
