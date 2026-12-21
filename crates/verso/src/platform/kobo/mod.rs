//! Kobo backend, written so far up to input (the kobo-support plan, Phase
//! 4). `open` identifies the device through FBInk and names it; a model
//! Verso refuses (sunxi, or older than 2018) gets the Unsupported screen.
//! Otherwise the display switches to 8 bpp (32 on color panels) at the
//! canonical upright rotation and follows Kobo's waveform rules
//! (`eink::display`).
//!
//! Input comes from Verso's own evdev scan (`eink::input::open_kobo`): the
//! touchscreen, read by the model's protocol with FBInk's axis flags, and
//! the NTX device's page buttons and gyro. `poll` waits on those and the
//! wake `eventfd`. The gyro's turns go out as `Event::Turned` only while
//! auto-rotate is on; the last one read is kept for `held_orientation` and
//! for switching auto-rotate on.
//!
//! Sleep is Verso's own (`kobo_sleep.rs` for the rules, `suspend.rs` for
//! the device): the power button and the cover from the same scan, and the
//! idle timer with Nickel's timeouts from `Kobo eReader.conf`, read once at
//! start. The machine runs inside `next_event`: `Event::Sleep` goes out,
//! the next call after `prepare_sleep` finds the sleep screen on the panel,
//! and the suspend itself blocks in `next_event` until the device wakes.
//! Touches and page buttons are dropped while asleep.
//!
//! Battery and cable (`kobo_power.rs`): the battery's sysfs files, read
//! when the app asks and polled every minute while awake, the charger's
//! `online` for the MediaTek rule, and the kernel's uevents for the cable
//! on a netlink socket in the same poll. A computer
//! gives `Event::Usb`, power alone `Event::PowerChanged`, and the battery
//! is read again 2 s after either (its status lags, unchecked how much). A
//! cable event while asleep also rechecks the MediaTek rule early; the
//! rule itself reads sysfs first (`kobo_power::plugged`).
//!
//! The light (`kobo_light.rs`, `light.rs`) starts at Nickel's level until
//! main sets the one Verso kept in its settings. It ramps off when a sleep
//! starts, back on in `resume`, and goes off at power-off.
//!
//! Wi-Fi (`wifi/mod.rs`, `kobo_wifi.rs`) is the keeper's; the keeper turns
//! it off when the app goes to sleep, and the first suspend of a sleep and
//! power-off make sure it is off (`wifi::off_before_sleep`), after the light
//! is off, waiting for a switch that's running.

mod light;
mod suspend;
mod uevent;

use std::collections::VecDeque;
use std::os::fd::AsRawFd;
use std::time::{Duration, Instant, SystemTime};

use anyhow::{Result, bail};
use fbink_sys as fb;

use super::eink::display::{Display, Setup, hwtcon_night};
pub use super::eink::display::{restore_fb_bpp, restore_fb_rotate};
use super::eink::event_loop::{
    POLL_FAILED, drain_wake, fd_waker, install_signal_handlers, new_wake_fd, poll_fds, take_quit, wait_ms,
};
use super::eink::input::{self, KeySource, SystemKey, TouchInput};
use super::kobo_light;
use super::kobo_power::{self, BatteryFiles, ChargerFiles};
use super::kobo_sleep::{Action, Sleeper, Timeouts};
use super::remote::Gate;
use super::touch::Mapping;
use super::waveform::{Column, GRAYSCALE_8BIT_INVERTED};
use super::{
    Battery, DeviceInfo, DeviceModel, Event, FrameCheck, Frontlight, Orientation, Platform, Update, Waker,
    kobo_profiles,
};
use crate::gfx::Canvas;

/// FBInk's canonical upright rotation (`FB_ROTATE_UR`), which keeps the
/// touch transform the same on every model.
const CANONICAL_UPRIGHT: u8 = 0;

const POWER_SUPPLY: &str = "/sys/class/power_supply";
/// The battery poll while awake.
const BATTERY_POLL: Duration = Duration::from_secs(60);
/// After a cable event, when to read the battery again.
const BATTERY_AFTER_CABLE: Duration = Duration::from_secs(2);

pub struct Kobo {
    info: DeviceInfo,
    model: DeviceModel,
    /// The profile's facts for the session header.
    profile_line: String,
    display: Display,
    wake_fd: std::sync::Arc<std::os::fd::OwnedFd>,
    /// `poll`'s list, kept to reuse its allocation: the touchscreen,
    /// `wake_fd`, the key devices, then uevents.
    pfds: Vec<libc::pollfd>,
    touch: TouchInput,
    /// The devices with page buttons or the gyro (usually one, the NTX
    /// device); one that fails is dropped.
    keys: Vec<KeySource>,
    gate: Gate,
    auto_rotate: bool,
    queue: VecDeque<Event>,
    /// Input read while asleep, dropped.
    asleep_input: VecDeque<Event>,
    sleeper: Sleeper,
    mtk: bool,
    /// `prepare_sleep` was called: the sleep screen is on the panel by the
    /// next `next_event`.
    sleep_screen: bool,
    /// `state-extended` is 1.
    extended: bool,
    /// When the power-off alarm rings (RTC seconds), while it is set.
    alarm: Option<i64>,
    /// `awake::postponed` when last seen.
    postponed: u32,
    /// Wall clock when the current sleep started (survives suspend-to-RAM).
    slept_at: Option<SystemTime>,
    /// MediaTek: the plugged state last logged in this sleep, so the 10 s
    /// rechecks log only a change.
    plugged_logged: bool,
    battery: Option<BatteryFiles>,
    charger: Option<ChargerFiles>,
    cable: kobo_power::Cable,
    /// `None` when the socket couldn't be opened or failed: no cable events.
    uevents: Option<uevent::Uevents>,
    /// The next battery read while awake.
    battery_due: Instant,
    /// `None` when nothing could set the brightness.
    light: Option<light::FrontLight>,
}

pub fn open() -> Result<Box<dyn Platform>> {
    Ok(Box::new(Kobo::open()?))
}

/// Puts the MediaTek driver's night mode back (called by the launcher on
/// crash cleanup with the marker's value; night mode is off unless it says
/// `GRAYSCALE_8BIT_INVERTED`). Nothing to do on i.MX.
pub fn restore_fb_grayscale(value: u8) {
    match hwtcon_night(value == GRAYSCALE_8BIT_INVERTED) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => eprintln!("restore-fb-grayscale: {e}"),
        _ => {}
    }
}

/// Powers the Wi-Fi chip on or off through ntx_io (`CM_WIFI_CTRL`), for
/// `tools/wifi-on.sh` and `wifi-off.sh` (`verso --wifi-chip on|off`) on
/// `moal` and on models without `sdio_wifi_pwr.ko`. As KOReader's
/// `ntx_io.lua` does it (unchecked on a device). False when it failed.
pub fn wifi_chip(on: bool) -> bool {
    use std::os::unix::fs::OpenOptionsExt;
    const CM_WIFI_CTRL: libc::c_ulong = 208;
    let device = std::fs::File::options().read(true).custom_flags(libc::O_NONBLOCK).open("/dev/ntx_io");
    let result = device.and_then(|f| {
        // SAFETY: an ioctl with an int argument on an fd we own.
        match unsafe { libc::ioctl(f.as_raw_fd(), CM_WIFI_CTRL as _, libc::c_int::from(on)) } {
            0 => Ok(()),
            _ => Err(std::io::Error::last_os_error()),
        }
    });
    if let Err(e) = &result {
        eprintln!("wifi-chip: /dev/ntx_io: {e}");
    }
    result.is_ok()
}

impl Kobo {
    fn open() -> Result<Self> {
        install_signal_handlers();
        let t0 = Instant::now();
        let display = Display::open(|st| {
            let id = st.device_id;
            super::set_device_name(kobo_profiles::device_name(id));
            log::info!(
                "device id={id}, mtk={}, sunxi={}, tolino={}, color={}, {} bpp",
                st.is_mtk,
                st.is_sunxi,
                st.is_tolino,
                st.has_color_panel,
                st.bpp,
            );
            if let Some(reason) = kobo_profiles::refusal(id, st.is_sunxi) {
                return Err(reason);
            }
            // SAFETY: FBInk is initialised, so its rotation map is set.
            let upright = unsafe { fb::fbink_rota_canonical_to_native(CANONICAL_UPRIGHT) };
            let profile = kobo_profiles::lookup(id);
            Ok(Setup {
                rotate: Some(upright),
                bpp: Some(if st.has_color_panel { 32 } else { 8 }),
                column: kobo_profiles::column(id, st.is_mtk),
                unreliable_wait_for: profile.map_or(st.unreliable_wait_for, |p| p.unreliable_wait_for),
                eclipse_needs_32bpp: kobo_profiles::eclipse_needs_32bpp(id),
            })
        })?;
        let id = display.session.device_id;
        let profile = kobo_profiles::lookup(id);
        let caps = display.caps();
        let model = DeviceModel {
            // Where the driver sends GLKW16 FULL anyway, the setting has nothing to change.
            eclipse_waveforms: caps.has_eclipse_wfm && caps.column != (Column::Kobo { full_reagl: true }),
            ..kobo_profiles::model(id, &display.name)
        };
        let profile_line = match profile {
            Some(p) => format!(
                "model: {} ({}), family {:?}, unreliable wait-for: {}, columns: {:?}",
                model.name,
                if p.tested { "tested" } else { "untested" },
                p.family,
                p.unreliable_wait_for,
                caps.column,
            ),
            None => format!("model: not in the profile table, {} (untested), {:?}", model.name, caps.column),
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
        let wake_fd = new_wake_fd()?;
        log::debug!("startup stage: kobo open display_us={}", t0.elapsed().as_micros());
        let mapping = Mapping {
            width: display.width,
            height: display.height,
            swap_axes: display.touch_swap_axes,
            mirror_x: display.touch_mirror_x,
            mirror_y: display.touch_mirror_y,
            // `set_orientation` applies the settings' orientation.
            orientation: Orientation::Portrait,
            cold_spots: &[],
        };
        let (touch, keys) = input::open_kobo(mapping, profile.map(|p| p.touch), profile.and_then(|p| p.gyro))?;
        log::debug!("startup stage: kobo open input_us={}", t0.elapsed().as_micros());
        let mtk = display.session.is_mtk;
        let conf = nickel_conf();
        let timeouts = conf.as_deref().map_or_else(Timeouts::default, Timeouts::from_conf);
        let light = open_light(profile.map_or(UNKNOWN_LIGHT, |p| p.light), mtk, conf.as_deref());
        let model = DeviceModel { keeps_light: light.is_some(), ..model };
        let battery = BatteryFiles::find(std::path::Path::new(POWER_SUPPLY));
        match &battery {
            Some(files) => log::info!("power: {}", files.describe()),
            None => log::warn!("power: no battery folder in {POWER_SUPPLY}"),
        }
        let charger = ChargerFiles::find(std::path::Path::new(POWER_SUPPLY));
        log::info!(
            "charger: {}",
            charger.as_ref().map_or_else(|| "no Mains or USB supply".to_owned(), ChargerFiles::describe)
        );
        let uevents = uevent::Uevents::open().inspect_err(|e| log::warn!("uevent socket: {e}; no cable events")).ok();
        Ok(Self {
            info,
            model,
            profile_line,
            display,
            wake_fd,
            pfds: Vec::new(),
            touch,
            keys,
            gate: Gate::default(),
            auto_rotate: false,
            queue: VecDeque::new(),
            asleep_input: VecDeque::new(),
            sleeper: Sleeper::new(timeouts, mtk, Instant::now()),
            mtk,
            sleep_screen: false,
            extended: false,
            alarm: None,
            postponed: super::awake::postponed(),
            slept_at: None,
            plugged_logged: false,
            battery,
            charger,
            cable: kobo_power::Cable::default(),
            uevents,
            battery_due: Instant::now() + BATTERY_POLL,
            light,
        })
    }

    fn battery_desc(&self) -> String {
        self.battery.as_ref().map_or_else(|| "no battery".to_owned(), BatteryFiles::describe)
    }

    /// Does what the sleep machine asks, and what that leads to.
    fn act(&mut self, mut action: Option<Action>) {
        while let Some(a) = action.take() {
            log::debug!("sleep: {a:?} in {:?}", self.sleeper.state());
            let now = Instant::now();
            action = match a {
                Action::Sleep => {
                    self.slept_at = Some(SystemTime::now());
                    log::info!("going to sleep ({})", self.battery_desc());
                    self.queue.push_back(Event::Sleep);
                    None
                }
                Action::Wake => {
                    self.set_extended(false);
                    self.plugged_logged = false;
                    let slept = self
                        .slept_at
                        .take()
                        .and_then(|t| SystemTime::now().duration_since(t).ok())
                        .map(|d| format!(", slept {}s", d.as_secs()))
                        .unwrap_or_default();
                    log::info!("waking up ({}{slept})", self.battery_desc());
                    self.queue.push_back(Event::Wake);
                    None
                }
                Action::Prepare { first } => {
                    if first {
                        self.start_sleep();
                    }
                    self.set_extended(true);
                    self.sleeper.prepared(self.extended, now);
                    None
                }
                Action::Suspend => {
                    let result = self.suspend();
                    self.sleeper.suspended(result, Instant::now())
                }
                Action::ReadPlugged => {
                    let plugged = self.read_plugged();
                    self.sleeper.plugged(plugged, now)
                }
                Action::PowerOff => {
                    self.power_off();
                    None
                }
            };
        }
    }

    /// The first suspend of a sleep: the light and Wi-Fi off, the power-off
    /// alarm, and no key repeat from a closed cover. The light goes first:
    /// the Wi-Fi off may wait for a switch that's running.
    fn start_sleep(&mut self) {
        if let Some(light) = &mut self.light {
            light.ramp_off();
        }
        super::wifi::off_before_sleep();
        if let Some(after) = self.sleeper.timeouts().power_off {
            self.alarm = suspend::set_alarm(after).inspect_err(|e| log::warn!("setting the power-off alarm: {e}")).ok();
        }
        for source in self.keys.iter_mut().filter(|s| s.has_cover()) {
            source.set_repeat(false);
        }
    }

    fn set_extended(&mut self, on: bool) {
        if self.extended == on {
            return;
        }
        match suspend::state_extended(on) {
            Ok(()) => self.extended = on,
            Err(e) => log::warn!("writing {} to state-extended: {e}", u8::from(on)),
        }
    }

    /// Suspends until the device wakes: `Ok` with whether the power-off
    /// alarm woke it, `Err` when the kernel refused.
    fn suspend(&mut self) -> Result<bool, ()> {
        log::info!("suspending");
        let result = suspend::suspend();
        self.extended = false;
        match result {
            Ok(()) => {
                suspend::after_resume();
                let alarm = self.alarm.is_some_and(suspend::alarm_due);
                log::info!("resumed{} ({})", if alarm { " by the power-off alarm" } else { "" }, self.battery_desc());
                Ok(alarm)
            }
            Err(e) => {
                log::info!("suspend refused: {e}");
                if let Err(e) = suspend::state_extended(false) {
                    log::warn!("writing 0 to state-extended: {e}");
                }
                Err(())
            }
        }
    }

    fn cancel_alarm(&mut self) {
        if self.alarm.take().is_some()
            && let Err(e) = suspend::cancel_alarm()
        {
            log::warn!("cancelling the power-off alarm: {e}");
        }
    }

    /// The sleep screen is the off screen, and the position writer was
    /// flushed when it went up (`App::on_sleep`); Wi-Fi went off then too.
    fn power_off(&mut self) {
        log::info!("powering off");
        self.cancel_alarm();
        if let Some(light) = &mut self.light {
            light.off();
        }
        super::wifi::off_before_sleep();
        if let Err(e) = suspend::power_off(self.mtk) {
            log::error!("powering off: {e}");
            self.sleeper.power_off_failed();
        }
    }

    /// Reads what the touchscreen and the key devices have. Touches and
    /// page buttons reach the app only while awake; the power button and
    /// the cover go to the sleep machine.
    fn read_input(&mut self, pfds: &[libc::pollfd]) -> Result<()> {
        let awake = self.sleeper.awake();
        let before = self.queue.len();
        let out = if awake { &mut self.queue } else { &mut self.asleep_input };
        if pfds[0].revents & libc::POLLIN != 0 {
            self.touch.read(out)?;
        }
        // Backwards, so dropping a device doesn't shift the ones left.
        for i in (0..self.keys.len()).rev() {
            let revents = pfds[2 + i].revents;
            if revents == 0 {
                continue;
            }
            let source = &mut self.keys[i];
            // An errored device stays readable to poll: drop it, or it spins.
            let read = if revents & POLL_FAILED != 0 {
                Err(anyhow::anyhow!("poll flags {revents:#x}"))
            } else {
                source.read(self.display.orientation, &mut self.gate, out)
            };
            if let Err(e) = read {
                log::warn!("{}: {e:#}; no longer read", source.label());
                self.keys.remove(i);
            }
        }
        self.asleep_input.clear();
        let now = Instant::now();
        if self.queue.len() > before {
            self.sleeper.activity(now);
        }
        let system: Vec<_> = self.keys.iter_mut().flat_map(|s| s.system.drain(..)).collect();
        for key in system {
            let action = match key {
                SystemKey::Power(down) => self.sleeper.power(down, now),
                SystemKey::Cover(closed) => {
                    log::info!("cover {}", if closed { "closed" } else { "opened" });
                    self.sleeper.cover(closed, now)
                }
            };
            self.act(action);
        }
        Ok(())
    }

    fn charger_desc(&self) -> String {
        self.charger.as_ref().map_or_else(|| "no charger".to_owned(), ChargerFiles::describe)
    }

    /// Whether a cable is in, for the sleep machine (`kobo_power::plugged`).
    /// On MediaTek, while asleep, it logs a change and what decided it.
    fn read_plugged(&mut self) -> bool {
        let (plugged, by) =
            kobo_power::plugged(self.battery.as_ref(), self.charger.as_ref(), &self.cable, Instant::now());
        if self.mtk && !self.sleeper.awake() && plugged != self.plugged_logged {
            let cable = if self.cable.plugged() { "in" } else { "out" };
            let details = format!("by {by}; {}, {}, cable event: {cable}", self.battery_desc(), self.charger_desc());
            if plugged {
                log::info!("plugged in ({details}): not suspending on MediaTek");
            } else {
                log::info!("unplugged ({details}): suspending");
            }
            self.plugged_logged = plugged;
        }
        plugged
    }

    /// Reads the cable events waiting on the socket, whose poll flags are
    /// `revents`; an errored socket is dropped, so it can't spin the poll,
    /// while `POLLERR` still lets `socket.read` consume and recover from
    /// netlink `ENOBUFS` overruns.
    fn read_uevents(&mut self, revents: i16) {
        let Some(socket) = &mut self.uevents else { return };
        let mut events = Vec::new();
        let read = if revents & (libc::POLLHUP | libc::POLLNVAL) != 0 {
            Err(std::io::Error::other(format!("poll flags {revents:#x}")))
        } else {
            match socket.read(&mut events) {
                Ok(false) if revents & POLL_FAILED != 0 => {
                    Err(std::io::Error::other(format!("poll flags {revents:#x}")))
                }
                other => other,
            }
        };
        let lost = match read {
            Ok(lost) => lost,
            Err(e) => {
                log::warn!("uevent socket: {e}; no more cable events");
                self.uevents = None;
                false
            }
        };
        let now = Instant::now();
        if lost {
            log::warn!("uevents lost; the cable is read from the battery");
            self.cable.forget();
            self.queue.push_back(Event::PowerChanged);
        }
        for event in &events {
            let battery = self.battery.as_ref().map_or_else(|| "no battery".to_owned(), BatteryFiles::describe);
            log::info!("power: {event:?}, {battery}");
            let event = match self.cable.note(*event, now) {
                Some(connected) => Event::Usb(connected),
                None => Event::PowerChanged,
            };
            self.queue.push_back(event);
        }
        if lost || !events.is_empty() {
            self.battery_due = now + BATTERY_AFTER_CABLE;
            let plugged = self.read_plugged();
            let action = self.sleeper.plugged(plugged, now);
            self.act(action);
        }
    }
}

/// Nickel's settings (`Kobo eReader.conf`), for its sleep and power-off
/// times and the light it left; `None` when they can't be read.
fn nickel_conf() -> Option<String> {
    let storage = super::storage::paths().storage.as_deref().unwrap_or(std::path::Path::new("/mnt/onboard"));
    let conf = storage.join(".kobo/Kobo/Kobo eReader.conf");
    std::fs::read_to_string(&conf)
        .inspect_err(|e| log::info!("{}: {e}; sleep, power-off and light use the defaults", conf.display()))
        .ok()
}

/// A model missing from the table: brightness through ntx_io, no warmth.
const UNKNOWN_LIGHT: kobo_profiles::Light =
    kobo_profiles::Light { brightness: kobo_profiles::Brightness::NtxIo, warmth: None };

/// The light at Nickel's level (main then sets the one Verso kept).
fn open_light(profile: kobo_profiles::Light, mtk: bool, conf: Option<&str>) -> Option<light::FrontLight> {
    let nickel = conf.and_then(|c| kobo_light::from_nickel(c, profile.warmth.is_some()));
    let light = light::FrontLight::open(&profile, mtk, nickel.unwrap_or(kobo_light::DEFAULT))?;
    log::info!("{}, Nickel's level {nickel:?}", light.describe());
    Some(light)
}

impl Drop for Kobo {
    /// Quitting while asleep (a signal) leaves nothing set for Nickel.
    fn drop(&mut self) {
        self.cancel_alarm();
        self.set_extended(false);
        for source in &mut self.keys {
            source.set_repeat(true);
        }
    }
}

impl Platform for Kobo {
    fn waker(&self) -> Waker {
        fd_waker(self.wake_fd.clone())
    }

    fn info(&self) -> &DeviceInfo {
        &self.info
    }

    fn model(&self) -> DeviceModel {
        self.model.clone()
    }

    fn charge_now(&self) -> Option<u64> {
        self.battery.as_ref()?.charge_now()
    }

    fn battery(&mut self) -> Option<Battery> {
        self.battery.as_ref()?.battery()
    }

    fn frontlight(&mut self) -> Option<Frontlight> {
        Some(self.light.as_ref()?.level())
    }

    fn set_frontlight(&mut self, value: Frontlight) -> Result<()> {
        if let Some(light) = &mut self.light {
            light.set(value);
        }
        Ok(())
    }

    /// Only uevents tell: `None` until the first one about a computer.
    fn usb_connected(&mut self) -> Option<bool> {
        self.cable.computer()
    }

    fn session_details(&self) -> Vec<String> {
        let s = &self.display.session;
        let keys = self.keys.iter().map(KeySource::summary).collect::<Vec<_>>();
        vec![
            format!("fbink: {}", s.fbink_version),
            format!("device: {} ({}, {}, id={})", s.device_name, s.codename, s.platform, s.device_id),
            self.profile_line.clone(),
            self.light.as_ref().map_or_else(|| "light: none".into(), light::FrontLight::describe),
            format!(
                "display: view {}x{}+{}+{}, screen {}x{}, stride {}, {} bpp (found {}), pxfmt={}, color={}, eclipse={}, {} dpi, mtk={}, inverted={}, rotate found={}, dark rendering={:?}, dark={:?}",
                s.view_width,
                s.view_height,
                s.view_hori_origin,
                s.view_vert_origin,
                s.screen_width,
                s.screen_height,
                s.stride,
                s.bpp,
                self.display.bpp_found(),
                s.pixel_format,
                s.has_color_panel,
                self.display.caps().has_eclipse_wfm,
                s.dpi,
                s.is_mtk,
                s.inverted,
                self.display.rotate_found(),
                self.display.rendering(),
                self.display.dark_refresh(),
            ),
            format!("touch: {}", self.touch.summary()),
            format!("keys, gyro, power and cover: {}", if keys.is_empty() { "none".into() } else { keys.join("; ") }),
            format!("sleep: {:?}", self.sleeper.timeouts()),
            format!(
                "power: {}, {}, cable events: {}",
                self.battery.as_ref().map_or_else(|| "no battery folder".to_owned(), BatteryFiles::describe),
                self.charger_desc(),
                if self.uevents.is_some() { "uevent socket" } else { "none" },
            ),
        ]
    }

    fn set_orientation(&mut self, orientation: Orientation) -> Result<()> {
        self.display.orientation = orientation;
        self.touch.set_orientation(orientation);
        (self.info.width, self.info.height) = orientation.screen_size(self.display.width, self.display.height);
        // Touches and button presses already queued were mapped for the old
        // orientation.
        self.queue.retain(|e| !matches!(e, Event::Touch(_) | Event::Key { .. }));
        Ok(())
    }

    fn set_auto_rotate(&mut self, on: bool) {
        self.auto_rotate = on;
        for source in &mut self.keys {
            source.rotate = on;
        }
        // The gyro reports only turns, so switching on applies the last one.
        if let Some(held) = self.held_orientation().filter(|_| on) {
            self.queue.push_back(Event::Turned(held));
        }
    }

    fn held_orientation(&mut self) -> Option<Orientation> {
        self.keys.iter().find_map(|source| source.held)
    }

    fn prepare_sleep(&mut self) -> Result<()> {
        self.touch.end_wake_trace("sleep");
        self.sleep_screen = true;
        self.queue.clear();
        Ok(())
    }

    fn before_report(&mut self) {
        self.touch.log_wake_trace();
    }

    fn resume(&mut self) -> Result<()> {
        self.cancel_alarm();
        if let Some(light) = &mut self.light {
            light.ramp_on();
        }
        for source in &mut self.keys {
            source.set_repeat(true);
        }
        // Touches made while asleep are dropped.
        self.touch.resync()?;
        self.queue.clear();
        Ok(())
    }

    /// The drawer's Sleep tile: the same as the power button.
    fn request_sleep(&mut self) {
        let action = self.sleeper.sleep_tile();
        self.act(action);
    }

    fn set_dark_refresh(&mut self, dark: super::DarkRefresh) {
        self.display.set_dark_refresh(dark);
    }

    fn next_event(&mut self, timeout: Option<Duration>) -> Result<Option<Event>> {
        let deadline = timeout.map(|t| Instant::now() + t);
        loop {
            if take_quit() {
                return Ok(Some(Event::Quit));
            }
            let light_due = self.light.as_mut().and_then(|l| {
                l.run(Instant::now());
                l.due()
            });
            if std::mem::take(&mut self.sleep_screen) && self.sleeper.drawing() {
                let action = self.sleeper.screen_shown(Instant::now());
                self.act(action);
            }
            if let Some(e) = self.queue.pop_front() {
                return Ok(Some(e));
            }
            let kept_awake = super::awake::kept_awake().unwrap_or(false);
            let postponed = super::awake::postponed();
            if std::mem::replace(&mut self.postponed, postponed) != postponed {
                self.sleeper.activity(Instant::now());
            }
            let sleep_due = self.sleeper.deadline(kept_awake);
            if sleep_due.is_some_and(|d| Instant::now() >= d) {
                let action = self.sleeper.tick(Instant::now(), kept_awake);
                self.act(action);
                continue;
            }
            let awake = self.sleeper.awake();
            if awake && Instant::now() >= self.battery_due {
                self.battery_due = Instant::now() + BATTERY_POLL;
                return Ok(Some(Event::PowerChanged));
            }
            let wake = self.wake_fd.as_raw_fd();
            let fds = [self.touch.fd(), wake]
                .into_iter()
                .chain(self.keys.iter().map(KeySource::fd))
                .chain(self.uevents.as_ref().map(uevent::Uevents::fd));
            let battery_due = awake.then_some(self.battery_due);
            let wait = [deadline, sleep_due, battery_due, light_due].into_iter().flatten().min();
            // Out of `self` while `read_input` borrows it; put back to reuse
            // its allocation (an error ends the session anyway).
            let mut pfds = std::mem::take(&mut self.pfds);
            let Some(rc) = poll_fds(&mut pfds, fds, wait_ms(wait))? else {
                self.pfds = pfds;
                continue; // a signal; QUIT is checked at the top
            };
            if rc > 0 {
                if pfds[1].revents & libc::POLLIN != 0 {
                    drain_wake(wake);
                    self.pfds = pfds;
                    return Ok(Some(Event::Background));
                }
                if pfds[0].revents & POLL_FAILED != 0 {
                    bail!("the touchscreen stopped working (poll flags {:#x})", pfds[0].revents);
                }
                let uevent_flags = if self.uevents.is_some() { pfds.last().map_or(0, |p| p.revents) } else { 0 };
                if uevent_flags != 0 {
                    self.read_uevents(uevent_flags);
                }
                self.read_input(&pfds)?;
            }
            self.pfds = pfds;
            if self.queue.is_empty() && deadline.is_some_and(|d| Instant::now() >= d) {
                return Ok(None);
            }
        }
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
