//! The touchscreen, read straight from the Linux input device (evdev).
//!
//! What its events mean is in `platform/touch.rs`; what each device is for,
//! from its capability bits, in `platform/input_scan.rs`.
//!
//! Page-turn buttons (Oasis, Kobo) and remotes are separate key devices
//! (`KeySource`), read alongside. On a Kobo the device with the buttons also
//! carries the gyro's reports, which become `Event::Turned` while
//! auto-rotate is on, and the power button and the sleep cover, which go
//! to the Kobo's sleep machine. A Kindle's frame double-tap device
//! (`remote::FRAME_TAP`) is one more key source, grabbed like the buttons
//! so the paused Kindle UI doesn't turn its own pages. Remotes come and go: `watch` follows `/dev/input`
//! with inotify. Their rules are in `platform/remote.rs`.

use std::collections::{HashMap, VecDeque};
use std::ffi::CStr;
use std::fs::{File, OpenOptions};
use std::io::{ErrorKind, Read};
use std::os::fd::{AsRawFd, FromRawFd, RawFd};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};

use crate::platform::input_scan::{self, Caps, KEY_BYTES, KEY_F1, KEY_H, KEY_POWER, KeyBits, MSC_RAW, RotationMap};
use crate::platform::remote::{self, Gate, Kind};
use crate::platform::touch::{
    ABS_MT_POSITION_X, ABS_MT_POSITION_Y, ABS_MT_SLOT, ABS_MT_TRACKING_ID, BTN_TOUCH, Decoder, MAX_SLOTS, Mapping,
    Protocol, WakeTrace, interrupt_count, interrupt_line,
};
use crate::platform::{Event, KeyAction, KeyFrom, Orientation, PageButtons, Unsupported};

// Event types and codes from <linux/input-event-codes.h>.
const EV_KEY: u16 = 0x01;
const EV_ABS: u16 = 0x03;
const EV_MSC: u16 = 0x04;
const KEY_VOLUMEDOWN: u16 = 114;

/// `struct input_event` on 32-bit ARM: the timestamp is two `long`s.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub(in crate::platform) struct InputEvent {
    sec: libc::c_long,
    usec: libc::c_long,
    pub kind: u16,
    pub code: u16,
    pub value: i32,
}

/// `struct input_absinfo`.
#[repr(C)]
#[derive(Default, Debug)]
pub(in crate::platform) struct AbsInfo {
    pub value: i32,
    pub minimum: i32,
    pub maximum: i32,
    pub fuzz: i32,
    pub flat: i32,
    pub resolution: i32,
}

// ioctl request numbers, built like the kernel's _IOC macros.
const fn ioc(dir: u32, nr: u32, size: u32) -> u32 {
    (dir << 30) | (size << 16) | ((b'E' as u32) << 8) | nr
}
const IOC_WRITE: u32 = 1;
const IOC_READ: u32 = 2;
const EVIOCGID: u32 = ioc(IOC_READ, 0x02, size_of::<[u16; 4]>() as u32);
const fn eviocgname(len: u32) -> u32 {
    ioc(IOC_READ, 0x06, len)
}
const fn eviocguniq(len: u32) -> u32 {
    ioc(IOC_READ, 0x08, len)
}
const fn eviocgbit_abs(len: u32) -> u32 {
    ioc(IOC_READ, 0x20 + EV_ABS as u32, len)
}
const fn eviocgbit_key(len: u32) -> u32 {
    ioc(IOC_READ, 0x20 + EV_KEY as u32, len)
}
const fn eviocgbit_msc(len: u32) -> u32 {
    ioc(IOC_READ, 0x20 + EV_MSC as u32, len)
}
const fn eviocgabs(axis: u16) -> u32 {
    ioc(IOC_READ, 0x40 + axis as u32, size_of::<AbsInfo>() as u32)
}
const EVIOCGKEY: u32 = ioc(IOC_READ, 0x18, KEY_BYTES as u32);
const EVIOCGRAB: u32 = ioc(IOC_WRITE, 0x90, size_of::<libc::c_int>() as u32);
#[cfg_attr(not(feature = "kobo"), allow(dead_code))]
const EVIOCGREP: u32 = ioc(IOC_READ, 0x03, size_of::<[libc::c_uint; 2]>() as u32);
#[cfg_attr(not(feature = "kobo"), allow(dead_code))]
const EVIOCSREP: u32 = ioc(IOC_WRITE, 0x03, size_of::<[libc::c_uint; 2]>() as u32);

pub struct TouchInput {
    file: File,
    path: String,
    device_name: String,
    touches: Decoder,
    buf: Vec<InputEvent>,
    /// Counts what came in and out from the last wake to the next sleep.
    wake: Option<WakeTrace>,
    /// The panel's interrupt in `/proc/interrupts` (its number, like `263`).
    irq: Option<String>,
}

impl TouchInput {
    /// `protocol`: the model's, or `None` to go by whether the panel has slots.
    fn from_file(file: File, path: &Path, map: Mapping, caps: &Caps, protocol: Option<Protocol>) -> Result<Self> {
        let fd = file.as_raw_fd();
        let name = device_name(fd);
        let x = abs_info(fd, ABS_MT_POSITION_X)?;
        let y = abs_info(fd, ABS_MT_POSITION_Y)?;
        // Exclusive grab: the paused Kindle UI (or Nickel) must not collect our taps.
        // The kernel releases it automatically if we exit or crash.
        // SAFETY: EVIOCGRAB takes an int argument by value.
        if unsafe { libc::ioctl(fd, EVIOCGRAB as _, 1 as libc::c_int) } < 0 {
            bail!("can't grab {}: {}", path.display(), std::io::Error::last_os_error());
        }
        let protocol = protocol.unwrap_or(Protocol::from_slots(caps.slotted()));
        let mut input = Self {
            file,
            path: path.display().to_string(),
            device_name: name,
            touches: Decoder::new(map, (x.minimum, x.maximum), (y.minimum, y.maximum), protocol),
            buf: vec![InputEvent::default(); 64],
            wake: None,
            irq: None,
        };
        input.reset_contacts();
        input.irq = input.log_driver(path);
        Ok(input)
    }

    /// Logs the panel's interrupt line and the names of its driver's sysfs
    /// files (a power or mode setting may be among them), for problem
    /// reports; returns the interrupt's number.
    fn log_driver(&self, path: &Path) -> Option<String> {
        let event = path.file_name()?.to_str()?;
        let device = PathBuf::from(format!("/sys/class/input/{event}/device/device"));
        let driver = std::fs::read_link(device.join("driver")).ok();
        let driver = driver.as_ref().and_then(|d| d.file_name()).and_then(|d| d.to_str());
        let table = std::fs::read_to_string("/proc/interrupts").unwrap_or_default();
        let names: Vec<&str> = [Some(self.device_name.as_str()), driver].into_iter().flatten().collect();
        let line = interrupt_line(&table, &names);
        match line {
            Some(line) => log::info!("touch interrupt: {}", line.split_whitespace().collect::<Vec<_>>().join(" ")),
            None => {
                let all: Vec<_> = table.lines().skip(1).filter_map(|l| l.split_whitespace().last()).collect();
                log::info!("touch interrupt: none named {} among: {}", names.join(" or "), all.join(" "));
            }
        }
        let mut files: Vec<String> = std::fs::read_dir(&device)
            .map(|dir| {
                let files = dir.filter_map(|e| e.ok()).filter_map(|e| {
                    let dir = e.file_type().is_ok_and(|t| t.is_dir());
                    e.file_name().to_str().map(|n| if dir { format!("{n}/") } else { n.to_owned() })
                });
                files.collect()
            })
            .unwrap_or_default();
        files.sort();
        log::info!("touch driver {} files: {}", driver.unwrap_or("?"), files.join(" "));
        line.and_then(|l| l.split(':').next()).map(|n| n.trim().to_owned())
    }

    pub fn summary(&self) -> String {
        let Decoder { map, x_range, y_range, protocol, .. } = &self.touches;
        format!(
            "{} ({}), x {}..{}, y {}..{}, swap={}, mirror_x={}, mirror_y={}, protocol={protocol:?}",
            self.path,
            self.device_name,
            x_range.0,
            x_range.1,
            y_range.0,
            y_range.1,
            map.swap_axes,
            map.mirror_x,
            map.mirror_y,
        )
    }

    pub fn path(&self) -> &str {
        &self.path
    }

    pub fn set_orientation(&mut self, orientation: Orientation) {
        self.touches.map.orientation = orientation;
    }

    pub fn fd(&self) -> RawFd {
        self.file.as_raw_fd()
    }

    /// On wake: drops touches made while asleep, resyncs the contacts and
    /// starts the wake trace.
    pub fn resync(&mut self) -> Result<()> {
        self.end_wake_trace("next wake");
        self.read(&mut VecDeque::new())?;
        let kernel = self.reset_contacts();
        self.wake = Some(WakeTrace::new(Instant::now(), kernel, interrupts(self.irq.as_deref())));
        Ok(())
    }

    /// Logs the wake trace, if one is running.
    pub fn end_wake_trace(&mut self, why: &str) {
        if let Some(trace) = self.wake.take() {
            log::info!("{}", trace.summary(why, &self.touches, Instant::now(), interrupts(self.irq.as_deref())));
        }
    }

    /// Logs the wake trace so far and keeps it running: a problem report is
    /// about to read the log.
    pub fn log_wake_trace(&self) {
        if let Some(trace) = &self.wake {
            let irqs = interrupts(self.irq.as_deref());
            log::info!("{}", trace.summary("report", &self.touches, Instant::now(), irqs));
        }
    }

    /// Returns the kernel's contact state, for the wake trace.
    fn reset_contacts(&mut self) -> String {
        let mut ids = Vec::new();
        // evdev suppresses unchanged coordinates, even across EVIOCGRAB. Keep
        // the kernel's per-slot positions or the first tap after wake may have
        // one axis at zero. (Without slots evdev keeps and suppresses nothing.)
        // The tracking ids are only logged: a contact the kernel still holds.
        for code in [ABS_MT_POSITION_X, ABS_MT_POSITION_Y, ABS_MT_TRACKING_ID] {
            let mut values = [0i32; MAX_SLOTS + 1];
            values[0] = code as i32;
            let request = ioc(IOC_READ, 0x0a, size_of_val(&values) as u32); // EVIOCGMTSLOTS
            if unsafe { libc::ioctl(self.fd(), request as _, values.as_mut_ptr()) } < 0 {
                continue;
            }
            if code == ABS_MT_TRACKING_ID {
                let held = values[1..].iter().enumerate().filter(|(_, id)| **id >= 0);
                ids.extend(held.map(|(i, id)| format!("{i}:{id}")));
            } else {
                self.touches.set_positions(code, &values[1..]);
            }
        }
        let slot = abs_info(self.fd(), ABS_MT_SLOT).map_or(0, |info| info.value);
        let held = key_state(self.fd()).is_some_and(|keys| keys.has(BTN_TOUCH));
        self.touches.reset(slot, held);
        let ids = if ids.is_empty() { "none".into() } else { ids.join(" ") };
        format!("slot {slot}, BTN_TOUCH {}, ids {ids}", if held { "down" } else { "up" })
    }

    /// Reads everything available (without blocking) and queues touch events.
    pub fn read(&mut self, out: &mut VecDeque<Event>) -> Result<()> {
        loop {
            let event_size = size_of::<InputEvent>();
            // SAFETY: InputEvent is plain old data; any bytes are a valid value.
            let bytes = unsafe {
                std::slice::from_raw_parts_mut(self.buf.as_mut_ptr() as *mut u8, self.buf.len() * event_size)
            };
            let n = match self.file.read(bytes) {
                Ok(n) => n,
                Err(e) if e.kind() == ErrorKind::WouldBlock => return Ok(()),
                Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                Err(e) => return Err(e).with_context(|| format!("reading {}", self.path)),
            };
            if n == 0 {
                bail!("{} closed", self.path);
            }
            let now = Instant::now();
            if let Some(trace) = &mut self.wake {
                let irqs = if trace.pausing(now) { interrupts(self.irq.as_deref()) } else { None };
                trace.batch(now, irqs);
            }
            for i in 0..n / event_size {
                let ev = self.buf[i];
                let before = out.len();
                if let Some(trace) = &mut self.wake {
                    let stamp = Duration::new(ev.sec as u64, ev.usec as u32 * 1000);
                    trace.note(ev.kind, ev.code, ev.value, stamp);
                }
                if self.touches.handle(ev.kind, ev.code, ev.value, now, out) {
                    self.reset_contacts();
                }
                if let Some(trace) = &mut self.wake {
                    out.range(before..).for_each(|e| trace.out(e));
                }
            }
            if let Some(trace) = &mut self.wake
                && trace.lifted()
            {
                trace.at_rest(interrupts(self.irq.as_deref()));
            }
        }
    }
}

/// Page keys: the Kindle's own buttons or a remote (`platform/remote.rs`).
pub struct KeySource {
    id: u32,
    kind: Kind,
    /// For the Kindle's own buttons; `None` for remotes found by `watch`.
    layout: Option<PageButtons>,
    file: File,
    path: String,
    device_name: String,
    /// Only the Kindle's buttons are grabbed, and only when the device has no
    /// power key, which powerd must keep seeing (if a Kindle ever puts both on
    /// one device). Remotes are shared: the mapper may read the same device.
    can_grab: bool,
    grabbed: bool,
    has_volume_down: bool,
    /// A Kobo gyro's reports on this device, and how to read them.
    gyro: Option<&'static RotationMap>,
    /// Send the gyro's turns (auto-rotate is on).
    pub rotate: bool,
    /// The way the gyro last said the device is held.
    pub held: Option<Orientation>,
    /// A Kobo's power button and sleep cover on this device: their presses
    /// go to `system` for the sleep machine (`kobo_sleep.rs`).
    power: bool,
    cover: bool,
    pub system: VecDeque<SystemKey>,
    /// The key repeat (delay, period) while it is switched off for sleep.
    #[cfg_attr(not(feature = "kobo"), allow(dead_code))]
    saved_repeat: Option<[libc::c_uint; 2]>,
    counts: Counts,
    buf: Vec<InputEvent>,
}

/// Presses since the source was opened.
#[derive(Default)]
struct Counts {
    forward: u32,
    back: u32,
    /// Dropped by the `Gate`.
    echoes: u32,
    other: u32,
}

/// What the remote threads send the event loop.
pub enum Remote {
    Found(KeySource),
    /// Asked for on the local port.
    Page(KeyAction),
}

/// A Kobo's power button (`true`: down) or sleep cover (`true`: closed).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SystemKey {
    Power(bool),
    Cover(bool),
}

/// The `Gate`'s id for the local port; devices count up from 1.
pub const PORT_ID: u32 = 0;
static NEXT_ID: AtomicU32 = AtomicU32::new(PORT_ID + 1);

fn event_paths() -> Result<Vec<PathBuf>> {
    let mut paths: Vec<_> = std::fs::read_dir("/dev/input")
        .context("can't list /dev/input")?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("event")))
        .collect();
    paths.sort();
    Ok(paths)
}

pub(in crate::platform) fn open_device(path: &Path) -> std::io::Result<File> {
    OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK | libc::O_CLOEXEC).open(path)
}

/// The `/dev/input` device sysfs names `name`, found without opening any.
#[cfg(feature = "kindle")]
pub fn find_named(name: &str) -> Option<PathBuf> {
    event_paths().ok()?.into_iter().find(|path| sysfs_name_bus(path).is_some_and(|(n, _)| n == name))
}

/// Opens and grabs the frame's double-tap device at `path`; `None`
/// (logged) when it can't be opened or isn't one.
#[cfg(feature = "kindle")]
pub fn open_frame_tap(path: &Path) -> Option<KeySource> {
    let file = open_device(path).map_err(|e| log::warn!("{}: can't open: {e}", path.display())).ok()?;
    let Some(mut source) = KeySource::from_file(file, path, None).filter(|s| s.kind == Kind::FrameTap) else {
        log::warn!("{}: {} without its double-tap key", path.display(), remote::FRAME_TAP);
        return None;
    };
    if let Err(e) = source.grab(true) {
        log::warn!("{e:#}");
    }
    Some(source)
}

/// Scans `/dev/input/event*` once to find the touchscreen and, when requested,
/// the Kindle's page-turn buttons. Touch-only Kindles pass no `layout`
/// and stop scanning as soon as the touchscreen is found; remotes are
/// left to `watch`, off the startup path.
pub fn open(map: Mapping, layout: Option<PageButtons>) -> Result<(TouchInput, Option<KeySource>)> {
    let mut touch: Option<TouchInput> = None;
    let mut buttons: Option<KeySource> = None;
    let mut map = Some(map);
    for path in event_paths()? {
        if touch.is_some() && (layout.is_none() || buttons.is_some()) {
            break;
        }
        let Ok(file) = open_device(&path) else { continue };
        let caps = read_caps(file.as_raw_fd());
        if caps.roles().touchscreen {
            if touch.is_none() {
                let map = map.take().expect("touch opened once");
                touch = Some(TouchInput::from_file(file, &path, map, &caps, None)?);
            }
            continue;
        }
        if layout.is_some() && buttons.is_none() {
            buttons = KeySource::from_file(file, &path, layout).filter(|s| s.kind == Kind::Buttons);
            if let Some(buttons) = &mut buttons
                && let Err(e) = buttons.grab(true)
            {
                log::warn!("{e:#}");
            }
        }
    }
    let touch = touch.ok_or_else(|| Unsupported("no touchscreen found in /dev/input".into()))?;
    Ok((touch, buttons))
}

/// Scans every `/dev/input/event*` on a Kobo, logging what each device is
/// for (`input_scan`). Opens the touchscreen, read by the model's
/// `protocol` (`None`: by its slots), and the devices with page buttons or,
/// when the model has a `gyro`, its reports, and the power button and the
/// sleep cover.
#[cfg(feature = "kobo")]
pub fn open_kobo(
    map: Mapping,
    protocol: Option<Protocol>,
    gyro: Option<&'static RotationMap>,
) -> Result<(TouchInput, Vec<KeySource>)> {
    let mut touch: Option<TouchInput> = None;
    let mut keys = Vec::new();
    let mut map = Some(map);
    for path in event_paths()? {
        let file = match open_device(&path) {
            Ok(file) => file,
            Err(e) => {
                log::info!("input device {}: can't open: {e}", path.display());
                continue;
            }
        };
        let caps = read_caps(file.as_raw_fd());
        let roles = caps.roles();
        log::info!("input device {} ({}): {}", path.display(), device_name(file.as_raw_fd()), roles.describe());
        if roles.touchscreen {
            if touch.is_none() {
                let map = map.take().expect("touch opened once");
                touch = Some(TouchInput::from_file(file, &path, map, &caps, protocol)?);
            }
        } else if roles.page_keys || (roles.rotation && gyro.is_some()) || roles.power || roles.cover {
            keys.push(KeySource::kobo(file, &path, &caps, roles, gyro));
        }
    }
    let touch = touch.ok_or_else(|| Unsupported("no touchscreen found in /dev/input".into()))?;
    Ok((touch, keys))
}

/// Sends every remote there is and every one that appears later, until the
/// process ends. `held`: the devices `open` took. Opening a device can be
/// slow, so this has its own thread (`verso-remotes`).
pub fn watch(held: &[&str], mut found: impl FnMut(KeySource)) {
    // Which device each path was when we looked at it. A remote that comes
    // back may get its old path.
    let mut seen: HashMap<PathBuf, (u64, u64)> = HashMap::new();
    for path in held.iter().map(PathBuf::from) {
        if let Some(id) = identity(&path) {
            seen.insert(path, id);
        }
    }
    // Before the first scan, so nothing appears unnoticed in between.
    let notify = watch_directory(c"/dev/input");
    scan(&mut seen, &mut found);
    let mut notify = match notify {
        Ok(notify) => notify,
        Err(e) => {
            log::warn!("remotes connected from now on won't be noticed: {e}");
            return;
        }
    };
    let mut events = [0u8; 4096];
    loop {
        match notify.read(&mut events) {
            Ok(_) => {}
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            Err(e) => {
                log::warn!("remotes connected from now on won't be noticed: {e}");
                return;
            }
        }
        // A new device isn't ready at once: udev sets its permissions, and
        // Bluetooth devices get their address (which `mapper_binds` needs) late.
        for (i, delay) in [500, 2000].into_iter().enumerate() {
            std::thread::sleep(Duration::from_millis(delay));
            if i == 0 {
                // These scans cover what arrived meanwhile; later events start
                // another round.
                drain(&notify, &mut events);
            }
            scan(&mut seen, &mut found);
        }
    }
}

/// Reads the inotify events waiting, without blocking.
fn drain(notify: &File, buf: &mut [u8]) {
    let mut pfd = libc::pollfd { fd: notify.as_raw_fd(), events: libc::POLLIN, revents: 0 };
    // SAFETY: one initialized pollfd backed by a live descriptor; the buffer
    // is as long as passed.
    while unsafe { libc::poll(&mut pfd, 1, 0) } > 0 && pfd.revents & libc::POLLIN != 0 {
        if unsafe { libc::read(pfd.fd, buf.as_mut_ptr().cast(), buf.len()) } <= 0 {
            break;
        }
    }
}

/// A device's name and bus from sysfs, to skip opening one that can't be a
/// remote; `None` if sysfs doesn't say.
fn sysfs_name_bus(path: &Path) -> Option<(String, u16)> {
    let device = Path::new("/sys/class/input").join(path.file_name()?).join("device");
    let name = std::fs::read_to_string(device.join("name")).ok()?;
    let bus = std::fs::read_to_string(device.join("id/bustype")).ok()?;
    Some((name.trim_end().to_owned(), u16::from_str_radix(bus.trim(), 16).ok()?))
}

fn scan(seen: &mut HashMap<PathBuf, (u64, u64)>, found: &mut impl FnMut(KeySource)) {
    let paths = match event_paths() {
        Ok(paths) => paths,
        Err(e) => return log::warn!("{e:#}"),
    };
    seen.retain(|path, _| paths.contains(path));
    for path in paths {
        let Some(id) = identity(&path) else { continue };
        if seen.get(&path) == Some(&id) {
            continue;
        }
        if let Some((name, bus)) = sysfs_name_bus(&path)
            && !remote::may_classify(&name, bus)
        {
            seen.insert(path.clone(), id);
            log::info!("input device {}: {name}", path.display());
            continue;
        }
        let file = match open_device(&path) {
            Ok(file) => file,
            Err(e) => {
                log::info!("input device {}: can't open: {e}", path.display());
                continue;
            }
        };
        seen.insert(path.clone(), id);
        log::info!("input device {}: {}", path.display(), device_name(file.as_raw_fd()));
        if read_caps(file.as_raw_fd()).roles().touchscreen {
            continue;
        }
        if let Some(source) = KeySource::from_file(file, &path, None) {
            if source.kind == Kind::Remote && source.bound_in_mapper() {
                log::info!("{}: left to {}, which has bindings for it", source.label(), remote::MAPPER);
                continue;
            }
            log::info!("{}: connected ({:?})", source.label(), source.kind);
            found(source);
        }
    }
}

/// Tells a device from a later one at the same path: its file in `/dev`, and
/// its folder in sysfs, which is new even if the `/dev` file was left behind.
fn identity(path: &Path) -> Option<(u64, u64)> {
    let node = std::fs::metadata(path).ok()?.ino();
    let sysfs = std::fs::metadata(Path::new("/sys/class/input").join(path.file_name()?)).map_or(0, |m| m.ino());
    Some((node, sysfs))
}

fn watch_directory(dir: &CStr) -> std::io::Result<File> {
    // SAFETY: plain syscalls; the new descriptor is owned by the File at once.
    unsafe {
        let fd = libc::inotify_init1(libc::IN_CLOEXEC);
        if fd < 0 {
            return Err(std::io::Error::last_os_error());
        }
        let file = File::from_raw_fd(fd);
        if libc::inotify_add_watch(fd, dir.as_ptr(), libc::IN_CREATE | libc::IN_MOVED_TO | libc::IN_ATTRIB) < 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(file)
    }
}

impl KeySource {
    fn from_file(file: File, path: &Path, layout: Option<PageButtons>) -> Option<Self> {
        let fd = file.as_raw_fd();
        let keys = key_bits(fd)?;
        let device_name = device_name(fd);
        let kind = remote::classify(&device_name, bus(fd), |code| keys.has(code), layout.is_some())?;
        Some(Self {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            kind,
            layout,
            file,
            path: path.display().to_string(),
            device_name,
            can_grab: matches!(kind, Kind::Buttons | Kind::FrameTap) && !keys.has(KEY_POWER),
            grabbed: false,
            has_volume_down: keys.has(KEY_VOLUMEDOWN),
            gyro: None,
            rotate: false,
            held: None,
            power: false,
            cover: false,
            system: VecDeque::new(),
            saved_repeat: None,
            counts: Counts::default(),
            buf: vec![InputEvent::default(); 16],
        })
    }

    /// A Kobo's own device with page buttons, gyro reports, the power button
    /// or the sleep cover.
    #[cfg(feature = "kobo")]
    fn kobo(
        file: File,
        path: &Path,
        caps: &Caps,
        roles: input_scan::Roles,
        gyro: Option<&'static RotationMap>,
    ) -> Self {
        Self {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            kind: Kind::Buttons,
            layout: roles.page_keys.then_some(PageButtons::Named),
            device_name: device_name(file.as_raw_fd()),
            file,
            path: path.display().to_string(),
            can_grab: !caps.keys.has(KEY_POWER),
            grabbed: false,
            has_volume_down: false,
            gyro: gyro.filter(|_| roles.rotation),
            rotate: false,
            held: None,
            power: roles.power,
            cover: roles.cover,
            system: VecDeque::new(),
            saved_repeat: None,
            counts: Counts::default(),
            buf: vec![InputEvent::default(); 16],
        }
    }

    fn bound_in_mapper(&self) -> bool {
        Path::new(remote::MAPPER_BINARY).exists()
            && std::fs::read(remote::MAPPER_CONFIG).is_ok_and(|config| {
                remote::mapper_binds(&String::from_utf8_lossy(&config), &self.device_name, &device_uniq(self.fd()))
            })
    }

    pub fn summary(&self) -> String {
        format!(
            "{} ({}), {}",
            self.path,
            self.device_name,
            if self.grabbed {
                "grabbed"
            } else if self.can_grab {
                "not grabbed"
            } else {
                "shared with the power key, not grabbed"
            }
        )
    }

    pub fn path(&self) -> &str {
        &self.path
    }

    /// For the log (`report.sh` picks lines by it).
    pub fn label(&self) -> String {
        let what = match self.kind {
            Kind::Buttons => "page buttons",
            Kind::FrameTap => "double-tap",
            Kind::Virtual | Kind::Remote => "remote",
        };
        format!("{what} {}", self.device_name)
    }

    pub fn is_remote(&self) -> bool {
        matches!(self.kind, Kind::Virtual | Kind::Remote)
    }

    pub fn fd(&self) -> RawFd {
        self.file.as_raw_fd()
    }

    /// Takes or releases the buttons (remotes are never taken); presses made
    /// meanwhile are dropped.
    pub fn grab(&mut self, grab: bool) -> Result<()> {
        while self.read_batch()? > 0 {}
        let grab = grab && self.can_grab;
        if self.grabbed == grab {
            return Ok(());
        }
        // SAFETY: EVIOCGRAB takes an int argument by value.
        if unsafe { libc::ioctl(self.fd(), EVIOCGRAB as _, i32::from(grab)) } < 0 {
            bail!("can't change the grab of {}: {}", self.label(), std::io::Error::last_os_error());
        }
        self.grabbed = grab;
        Ok(())
    }

    /// Reads everything available (without blocking) and queues a key
    /// event for each page-key press. Releases and auto-repeat are ignored,
    /// except the power button's and the cover's, which go to `system`.
    pub fn read(&mut self, orientation: Orientation, gate: &mut Gate, out: &mut VecDeque<Event>) -> Result<()> {
        loop {
            let n = self.read_batch()?;
            if n == 0 {
                return Ok(());
            }
            for i in 0..n {
                let ev = self.buf[i];
                if ev.kind == EV_KEY
                    && ev.value != 2
                    && let Some(key) = self.system_key(ev.code, ev.value == 1)
                {
                    self.system.push_back(key);
                } else if ev.kind == EV_KEY && ev.value == 1 {
                    self.press(ev.code, orientation, gate, out);
                } else if ev.kind == EV_MSC && ev.code == MSC_RAW {
                    self.gyro_report(ev.value, out);
                }
            }
        }
    }

    fn press(&mut self, code: u16, orientation: Orientation, gate: &mut Gate, out: &mut VecDeque<Event>) {
        // The Gate takes the Kindle's buttons as one: quick presses of two of
        // them are real.
        let (name, key, button) = match self.kind {
            Kind::Buttons => {
                let key = self.layout.and_then(|layout| KeyAction::from_evdev(code, layout, orientation));
                ("page button", key, 0)
            }
            // Forward only, however the device is held: a tap on the back
            // has no "back" side.
            Kind::FrameTap => ("double-tap", (code == remote::KEY_F7).then_some(KeyAction::PageNext), 0),
            Kind::Virtual | Kind::Remote => match remote::page_key(code, self.has_volume_down) {
                Some((name, action)) => (name, Some(action), code),
                None => ("", None, 0),
            },
        };
        let Some(action) = key else {
            self.counts.other += 1;
            return;
        };
        if !gate.accept((self.id, button), Instant::now()) {
            self.counts.echoes += 1;
            return;
        }
        if self.counts.forward + self.counts.back == 0 {
            log::info!("{}: first {name}, {orientation:?}, {action:?}", self.label());
        }
        match action {
            KeyAction::PageNext => self.counts.forward += 1,
            KeyAction::PagePrev => self.counts.back += 1,
        }
        let from = match self.kind {
            Kind::Buttons => KeyFrom::Button,
            Kind::FrameTap => KeyFrom::FrameTap,
            Kind::Virtual | Kind::Remote => KeyFrom::Remote,
        };
        out.push_back(Event::Key { action, from });
    }

    fn system_key(&self, code: u16, down: bool) -> Option<SystemKey> {
        match code {
            KEY_POWER if self.power => Some(SystemKey::Power(down)),
            // A press is the cover closing (KOReader's `SleepCoverClosed`).
            KEY_F1 | KEY_H if self.cover => Some(SystemKey::Cover(down)),
            _ => None,
        }
    }

    /// Whether this device has the sleep cover.
    #[cfg(feature = "kobo")]
    pub fn has_cover(&self) -> bool {
        self.cover
    }

    /// Switches the key repeat off for sleep and back on: a closed cover is
    /// a held key, which would otherwise repeat for as long as it stays
    /// closed (KOReader does the same).
    #[cfg(feature = "kobo")]
    pub fn set_repeat(&mut self, on: bool) {
        let fd = self.fd();
        if on {
            let Some(saved) = self.saved_repeat.take() else { return };
            // SAFETY: EVIOCSREP reads two unsigned ints, the size in the request.
            if unsafe { libc::ioctl(fd, EVIOCSREP as _, saved.as_ptr()) } < 0 {
                log::warn!("{}: can't restore key repeat: {}", self.path, std::io::Error::last_os_error());
            }
            return;
        }
        if self.saved_repeat.is_some() {
            return;
        }
        let mut saved: [libc::c_uint; 2] = [0; 2];
        let off: [libc::c_uint; 2] = [0; 2];
        // SAFETY: both requests carry two unsigned ints, the size encoded in them.
        let ok = unsafe {
            libc::ioctl(fd, EVIOCGREP as _, saved.as_mut_ptr()) >= 0
                && libc::ioctl(fd, EVIOCSREP as _, off.as_ptr()) >= 0
        };
        if ok {
            self.saved_repeat = Some(saved);
        } else {
            log::debug!("{}: can't switch key repeat off: {}", self.path, std::io::Error::last_os_error());
        }
    }

    /// A Kobo gyro's report: the way the device is held now, sent on while
    /// auto-rotate is on. The board's driver settles a turn before it
    /// reports it, so there's no dwell here (KOReader turns at once too).
    fn gyro_report(&mut self, value: i32, out: &mut VecDeque<Event>) {
        let Some(to) = self.gyro.and_then(|map| input_scan::rotation(map, value)) else { return };
        if self.held != Some(to) {
            log::info!("gyro: {value:#x} ({to:?}), auto-rotate {}", if self.rotate { "on" } else { "off" });
        }
        self.held = Some(to);
        if self.rotate {
            out.push_back(Event::Turned(to));
        }
    }

    /// The number of events now in `buf`; 0 when there are none waiting.
    fn read_batch(&mut self) -> Result<usize> {
        let event_size = size_of::<InputEvent>();
        loop {
            // SAFETY: InputEvent is plain old data; any bytes are a valid value.
            let bytes = unsafe {
                std::slice::from_raw_parts_mut(self.buf.as_mut_ptr() as *mut u8, self.buf.len() * event_size)
            };
            return match self.file.read(bytes) {
                Ok(0) => bail!("{} closed", self.path),
                Ok(n) => Ok(n / event_size),
                Err(e) if e.kind() == ErrorKind::WouldBlock => Ok(0),
                Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                Err(e) => Err(e).with_context(|| format!("reading {}", self.path)),
            };
        }
    }
}

impl Drop for KeySource {
    fn drop(&mut self) {
        if self.grabbed {
            // SAFETY: EVIOCGRAB takes an int argument by value.
            unsafe { libc::ioctl(self.file.as_raw_fd(), EVIOCGRAB as _, 0 as libc::c_int) };
        }
        let Counts { forward, back, echoes, other } = self.counts;
        if forward + back + echoes + other > 0 {
            log::info!("{}: {forward} forward, {back} back, {echoes} echoes dropped, {other} other keys", self.label());
        }
    }
}

/// The keys a device has.
fn key_bits(fd: RawFd) -> Option<KeyBits> {
    read_keys(fd, eviocgbit_key(KEY_BYTES as u32))
}

/// The keys held down now.
fn key_state(fd: RawFd) -> Option<KeyBits> {
    read_keys(fd, EVIOCGKEY)
}

fn read_keys(fd: RawFd, request: u32) -> Option<KeyBits> {
    let mut bits = KeyBits::default();
    // SAFETY: the buffer is as long as the size encoded in both requests.
    let rc = unsafe { libc::ioctl(fd, request as _, bits.0.as_mut_ptr()) };
    (rc >= 0).then_some(bits)
}

/// The count of interrupt `irq` now; `None` when it's unknown.
fn interrupts(irq: Option<&str>) -> Option<u64> {
    let irq = irq?;
    let table = std::fs::read_to_string("/proc/interrupts").ok()?;
    let line = table.lines().find(|l| l.trim_start().split_once(':').is_some_and(|(n, _)| n == irq))?;
    interrupt_count(line)
}

impl Drop for TouchInput {
    fn drop(&mut self) {
        self.end_wake_trace("exit");
        // SAFETY: EVIOCGRAB takes an int argument by value.
        unsafe { libc::ioctl(self.file.as_raw_fd(), EVIOCGRAB as _, 0 as libc::c_int) };
    }
}

/// What `input_scan` classifies a device by; a bit set it can't read is empty.
fn read_caps(fd: RawFd) -> Caps {
    Caps { keys: key_bits(fd).unwrap_or_default(), abs: bits64(fd, eviocgbit_abs), msc: bits64(fd, eviocgbit_msc) }
}

/// Up to 64 bits of one event type's codes (ABS_MAX is 0x3f, MSC_MAX 0x07).
fn bits64(fd: RawFd, request: fn(u32) -> u32) -> u64 {
    let mut bits = [0u8; 8];
    // SAFETY: the buffer is as long as the size encoded in the request.
    let rc = unsafe { libc::ioctl(fd, request(bits.len() as u32) as _, bits.as_mut_ptr()) };
    if rc < 0 { 0 } else { u64::from_le_bytes(bits) }
}

fn device_name(fd: RawFd) -> String {
    device_string(fd, eviocgname).unwrap_or_else(|| "unknown".into())
}

/// A Bluetooth device's address; never logged.
fn device_uniq(fd: RawFd) -> String {
    device_string(fd, eviocguniq).unwrap_or_default()
}

fn device_string(fd: RawFd, request: fn(u32) -> u32) -> Option<String> {
    let mut text = [0u8; 128];
    // SAFETY: the buffer is as long as the size encoded in the request.
    let rc = unsafe { libc::ioctl(fd, request(text.len() as u32 - 1) as _, text.as_mut_ptr()) };
    if rc < 0 {
        return None;
    }
    CStr::from_bytes_until_nul(&text).ok().map(|s| s.to_string_lossy().into_owned())
}

/// The bus a device is on (`BUS_USB`, `BUS_BLUETOOTH`, …).
fn bus(fd: RawFd) -> u16 {
    let mut id = [0u16; 4]; // struct input_id: bustype, vendor, product, version
    // SAFETY: the buffer is as long as the size encoded in the request.
    let rc = unsafe { libc::ioctl(fd, EVIOCGID as _, id.as_mut_ptr()) };
    if rc < 0 { 0 } else { id[0] }
}

pub(in crate::platform) fn abs_info(fd: RawFd, axis: u16) -> Result<AbsInfo> {
    let mut info = AbsInfo::default();
    // SAFETY: AbsInfo matches struct input_absinfo, whose size is in the request.
    if unsafe { libc::ioctl(fd, eviocgabs(axis) as _, &mut info as *mut AbsInfo) } < 0 {
        bail!("can't read the range of axis {axis:#x}: {}", std::io::Error::last_os_error());
    }
    Ok(info)
}
