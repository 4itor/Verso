//! On-demand Wi-Fi control. The firmware owns saved networks and reconnecting;
//! Verso only reads and changes whether Wi-Fi is enabled. Every switch goes
//! through the `Keeper` (keeper.rs), on a thread of its own.
//!
//! On a Kindle, `lipc` asks Amazon's wifid. On a Kobo, Verso runs the
//! shipped `tools/wifi-on.sh` and `wifi-off.sh` (`kobo_wifi.rs` picks
//! what they're told), and `wpa_supplicant` joins the networks saved in
//! Kobo's settings by itself. Wi-Fi is on while the interface exists and is
//! up, and connected once its `operstate` is up with an address. Wi-Fi goes off
//! before every suspend (`off_before_sleep`) and, through the launcher,
//! before Nickel comes back.

mod keeper;
#[cfg(test)]
pub(crate) mod tests;

pub use keeper::{CONNECT_WAIT, Hold, Keeper, Radio, State, Wait};

use crate::lock::MutexExt;
use anyhow::Result;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// The simulator's switch, for its pretend SSH address.
#[cfg(not(feature = "kindle"))]
pub fn enabled() -> Result<bool> {
    imp::enabled()
}

/// The device's Wi-Fi, for the keeper. Turning Wi-Fi off is airplane mode
/// (`wirelessEnable 0`), which takes Bluetooth with it: the keeper brings
/// Bluetooth back on a thread of its own (`restore_bluetooth`).
pub struct DeviceRadio;

impl Radio for DeviceRadio {
    fn link(&self) -> Result<Link> {
        link()
    }
    fn has_default_route(&self) -> bool {
        #[cfg(any(feature = "kindle", feature = "kobo"))]
        return has_default_route();
        #[cfg(not(any(feature = "kindle", feature = "kobo")))]
        true
    }
    fn bluetooth_staying_on(&self) -> bool {
        #[cfg(feature = "kindle")]
        return crate::platform::bluetooth::staying_on();
        #[cfg(not(feature = "kindle"))]
        false
    }
    fn set_wifi(&self, on: bool) -> Result<()> {
        let result = imp::set_enabled(on);
        ENABLE.forget();
        result
    }
    fn restore_bluetooth(&self, asked: &dyn Fn()) {
        #[cfg(feature = "kindle")]
        let result = crate::platform::bluetooth::bring_back(asked);
        #[cfg(not(feature = "kindle"))]
        let result = crate::platform::bluetooth::set_enabled(true).inspect(|()| asked());
        if let Err(e) = result {
            log::warn!("Bluetooth back on after Wi-Fi off: {e:#}");
        }
    }
    fn switches(&self) -> Result<(bool, bool)> {
        imp::switches()
    }
    fn off_in_sleep(&self) -> bool {
        cfg!(feature = "kobo")
    }
}

/// Whether Automatic Wi-Fi may run under the launcher that said
/// `protocol`. One older than 3 never reads the restore marker, so Wi-Fi
/// would stay as Automatic mode left it, and the next launch would apply the
/// marker over whatever was chosen since. That happens after every update
/// installed from inside such a version, because the old launcher keeps
/// running and starts the new Verso. 0 is no launcher at all (the
/// simulator, a start by hand).
pub fn auto_available(protocol: u32) -> bool {
    protocol == 0 || protocol >= 3
}

/// The launcher restores Wi-Fi from this marker, in the device's marker
/// folder (/tmp on the Kindle); dist/kindle/verso/verso.sh has the same name.
pub const RESTORE_MARKER: &str = "verso-wifi-restore";

/// Whether Wi-Fi can be used right now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Link {
    Off,
    /// Enabled, but it has no address yet (still joining a network, or
    /// none in range).
    Connecting,
    /// Joined a network. It may still have no internet access (a travel
    /// router, a hotspot without data).
    Connected,
}

/// The Wi-Fi link, for the log: the network and access point as short hashes
/// (an access point's hardware address can be looked up on a map), the band
/// and the signal. None where it can't be read (a firmware without
/// `wpa_cli`).
#[cfg(any(feature = "kindle", feature = "kobo"))]
pub fn link_details() -> Option<String> {
    use std::process::{Command, Stdio};
    let wpa_cli = |command: &str| {
        Command::new("wpa_cli")
            .args(["-i", interface(), command])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            .unwrap_or_default()
    };
    let wireless = std::fs::read_to_string("/proc/net/wireless").unwrap_or_default();
    describe_link(&wpa_cli("status"), &wpa_cli("signal_poll"), &wireless, interface())
}

/// The Wi-Fi interface: `wlan0`, or on a Kobo with FW 4 what Nickel says.
#[cfg(any(feature = "kindle", feature = "kobo"))]
pub fn interface() -> &'static str {
    imp::interface()
}

/// Traffic can leave the local network: Wi-Fi has the default route.
#[cfg(any(feature = "kindle", feature = "kobo"))]
fn has_default_route() -> bool {
    // Columns: interface, destination (all zeroes for the default), …
    std::fs::read_to_string("/proc/net/route").is_ok_and(|routes| {
        routes.lines().any(|line| {
            let mut fields = line.split_ascii_whitespace();
            fields.next() == Some(interface()) && fields.next() == Some("00000000")
        })
    })
}

/// Turns Wi-Fi off before a suspend if it's still on, after any switch the
/// keeper is running (its off for the sleep, usually). Blocks for as long
/// as the script runs.
#[cfg(feature = "kobo")]
pub fn off_before_sleep() {
    imp::off_now();
}

/// Puts together `wpa_cli status`, `wpa_cli signal_poll` and
/// /proc/net/wireless (signal when `signal_poll` has none, from
/// `interface`'s line), each possibly empty.
#[cfg(any(feature = "kindle", feature = "kobo", test))]
fn describe_link(status: &str, signal: &str, wireless: &str, interface: &str) -> Option<String> {
    use sha2::{Digest, Sha256};
    fn value<'a>(text: &'a str, key: &str) -> Option<&'a str> {
        text.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix('=')).map(str::trim).filter(|v| !v.is_empty())
    }
    let short = |v: &str| Sha256::digest(v.as_bytes())[..2].iter().map(|b| format!("{b:02x}")).collect::<String>();
    let mut parts = Vec::new();
    if let Some(state) = value(status, "wpa_state") {
        parts.push(format!("state {state}"));
    }
    if let Some(ssid) = value(status, "ssid") {
        parts.push(format!("network {}", short(ssid)));
    }
    if let Some(bssid) = value(status, "bssid") {
        parts.push(format!("access point {}", short(&bssid.to_ascii_lowercase())));
    }
    if let Some(mhz) = value(status, "freq").or(value(signal, "FREQUENCY")).and_then(|f| f.parse::<u32>().ok()) {
        let band = if mhz >= 5900 {
            "6 GHz"
        } else if mhz >= 4900 {
            "5 GHz"
        } else {
            "2.4 GHz"
        };
        parts.push(format!("{band} ({mhz} MHz)"));
    }
    // /proc/net/wireless: "wlan0: 0000   54.  -56.  -256 …", the level third.
    let level = || {
        let line = wireless
            .lines()
            .find(|l| l.trim_start().strip_prefix(interface).is_some_and(|rest| rest.starts_with(':')))?;
        line.split_whitespace().nth(3)?.trim_end_matches('.').parse::<i32>().ok().filter(|&dbm| dbm < 0)
    };
    if let Some(dbm) = value(signal, "RSSI").and_then(|r| r.parse::<i32>().ok()).or_else(level) {
        parts.push(format!("signal {dbm} dBm"));
    }
    if let Some(mbps) = value(signal, "LINKSPEED") {
        parts.push(format!("{mbps} Mbps"));
    }
    (!parts.is_empty()).then(|| parts.join(", "))
}

/// Wi-Fi's address on the network (`wlan0`'s), if it has joined one. Read
/// with `getifaddrs`, so a network without a gateway counts too.
#[cfg(any(feature = "kindle", feature = "kobo"))]
pub fn address() -> Option<std::net::Ipv4Addr> {
    verso_mdns::interface_address(interface()).map(|a| a.addr)
}

/// Reads the link without changing anything: an address lookup, and on the
/// Kindle a `lipc` call when `wifid enable` is due (`ENABLE_EVERY`), so call
/// it off the UI thread.
pub fn link() -> Result<Link> {
    #[cfg(feature = "kobo")]
    return imp::link();
    #[cfg(not(feature = "kobo"))]
    link_with(&ENABLE, Instant::now(), imp::enabled, imp::has_route)
}

#[cfg_attr(feature = "kobo", allow(dead_code))]
fn link_with(
    enable: &EnableCache,
    now: Instant,
    read: impl FnOnce() -> Result<bool>,
    has_route: impl FnOnce() -> bool,
) -> Result<Link> {
    if !enable.get(now, read)? {
        return Ok(Link::Off);
    }
    Ok(if has_route() { Link::Connected } else { Link::Connecting })
}

/// How long a reading of `wifid enable` is kept. Reading it forks
/// `lipc-get-prop` (about 29 ms of CPU on the PW6), and the keeper reads the
/// link up to every 100 ms while it waits for a network; the address it reads in
/// process each time. Switches go through `set_wifi`, which forgets the value,
/// as does a wake.
const ENABLE_EVERY: Duration = Duration::from_secs(10);

static ENABLE: EnableCache = EnableCache::new();

/// The last reading of `wifid enable` and when it was taken, and how many
/// times it was forgotten.
struct EnableCache(Mutex<(Option<(Instant, bool)>, u64)>);

impl EnableCache {
    const fn new() -> Self {
        Self(Mutex::new((None, 0)))
    }

    /// The reading kept, or a new one from `read` once it's `ENABLE_EVERY`
    /// old. A failed reading isn't kept.
    fn get(&self, now: Instant, read: impl FnOnce() -> Result<bool>) -> Result<bool> {
        let forgotten = match *self.0.lock_unpoisoned() {
            (Some((at, on)), _) if now.saturating_duration_since(at) < ENABLE_EVERY => return Ok(on),
            (_, forgotten) => forgotten,
        };
        // Read without the lock: a wake forgets on the UI thread. Other
        // threads (sync, lookups, updates) read the link too, so one reading
        // across a `set_wifi` may have the old value: it isn't kept.
        let on = read()?;
        let mut cache = self.0.lock_unpoisoned();
        if cache.1 == forgotten {
            cache.0 = Some((now, on));
        }
        Ok(on)
    }

    fn forget(&self) {
        let mut cache = self.0.lock_unpoisoned();
        *cache = (None, cache.1 + 1);
    }
}

/// After a wake: Wi-Fi may have changed while the Kindle slept, so the next
/// link reading asks `wifid` again.
#[cfg(feature = "kindle")]
pub fn forget_enable() {
    ENABLE.forget();
}

#[cfg(feature = "kindle")]
mod imp {
    use anyhow::{Context, Result, ensure};
    use std::process::Command;
    use std::time::{Duration, Instant};

    /// How long to wait for wifid to report a change it has accepted.
    const SETTLE_TIMEOUT: Duration = Duration::from_secs(2);
    const SETTLE_POLL: Duration = Duration::from_millis(100);

    pub fn enabled() -> Result<bool> {
        get("com.lab126.wifid", "enable")
    }

    /// `wirelessEnable` (airplane mode off) and `wifid enable`.
    pub fn switches() -> Result<(bool, bool)> {
        Ok((get("com.lab126.cmd", "wirelessEnable")?, enabled()?))
    }

    fn get(service: &str, property: &str) -> Result<bool> {
        let output = Command::new("lipc-get-prop")
            .args(["-i", service, property])
            .output()
            .with_context(|| format!("reading {service} {property}"))?;
        ensure!(output.status.success(), "couldn't read {service} {property}");
        match output.stdout.trim_ascii() {
            b"0" => Ok(false),
            b"1" => Ok(true),
            _ => anyhow::bail!("unexpected {service} {property}"),
        }
    }

    pub fn interface() -> &'static str {
        "wlan0"
    }

    /// Wi-Fi has an address once it has joined a network.
    pub fn has_route() -> bool {
        super::address().is_some()
    }

    /// Wi-Fi only: the keeper brings Bluetooth back after an off.
    pub fn set_enabled(on: bool) -> Result<()> {
        // Follow KOReader's kindleEnableWifi ordering: allow wireless before
        // enabling Wi-Fi, and disable Wi-Fi before disabling wireless.
        let properties = [("com.lab126.cmd", "wirelessEnable"), ("com.lab126.wifid", "enable")];
        let properties = if on { properties } else { [properties[1], properties[0]] };
        let mut result = Ok(());
        for (service, property) in properties {
            // Attempt both even if one fails. The caller reads the actual
            // state again, since firmware may have accepted only one change.
            let attempt = (|| {
                let output = Command::new("lipc-set-prop")
                    .args(["-i", service, property, if on { "1" } else { "0" }])
                    .output()
                    .with_context(|| format!("setting {service} {property}"))?;
                ensure!(output.status.success(), "couldn't set {service} {property}");
                Ok(())
            })();
            if result.is_ok() {
                result = attempt;
            }
        }
        if result.is_ok() {
            // wifid applies the change asynchronously: the first read right
            // after turning off can still return 1 (measured). Wait until it
            // reports the requested state so the caller's read is current.
            let deadline = Instant::now() + SETTLE_TIMEOUT;
            while enabled().ok() != Some(on) && Instant::now() < deadline {
                std::thread::sleep(SETTLE_POLL);
            }
        }
        result
    }
}

#[cfg(feature = "kobo")]
mod imp {
    use super::Link;
    use crate::platform::kobo_wifi::{self, Setup};
    use anyhow::{Context, Result, bail};
    use std::os::unix::process::CommandExt;
    use std::path::Path;
    use std::process::{Command, Stdio};
    use std::sync::{LazyLock, Mutex};
    use std::time::{Duration, Instant};

    /// Bringing Wi-Fi up waits for the chip and the module (a few seconds);
    /// a script still running after this is stuck.
    const SCRIPT_TIMEOUT: Duration = Duration::from_secs(60);

    static SETUP: LazyLock<Setup> = LazyLock::new(|| {
        let firmware = kobo_wifi::firmware_line(|path| Path::new(path).exists());
        let setup = Setup::new(|name| std::env::var(name).ok(), firmware);
        log::info!(
            "Wi-Fi: module {}, platform {}, interface {}, firmware {}.x",
            setup.module.as_deref().unwrap_or("unknown"),
            if setup.platform.is_empty() { "unknown" } else { &setup.platform },
            setup.interface,
            setup.firmware,
        );
        setup
    });

    /// One script at a time: the keeper's switches and `off_now`.
    static SWITCH: Mutex<()> = Mutex::new(());

    pub fn interface() -> &'static str {
        &SETUP.interface
    }

    /// The interface exists: the module may be loaded and the chip powered,
    /// so the offs (`set_enabled`, `off_now`) run the script.
    fn present() -> bool {
        Path::new("/sys/class/net").join(interface()).exists()
    }

    /// Wi-Fi is on: the interface exists and is up. `wifi-off.sh` takes it
    /// down on every module, while MediaTek's may stay (its module stays
    /// loaded), and that must read as off for the keeper to turn it on.
    fn on() -> bool {
        let flags = std::fs::read_to_string(Path::new("/sys/class/net").join(interface()).join("flags")).ok();
        present() && kobo_wifi::interface_up(flags.as_deref())
    }

    pub fn enabled() -> Result<bool> {
        Ok(on())
    }

    /// No airplane mode: both are whether Wi-Fi is on.
    pub fn switches() -> Result<(bool, bool)> {
        let on = on();
        Ok((on, on))
    }

    pub fn link() -> Result<Link> {
        let operstate = std::fs::read_to_string(Path::new("/sys/class/net").join(interface()).join("operstate")).ok();
        Ok(kobo_wifi::link(on(), operstate.as_deref(), super::address().is_some()))
    }

    pub fn set_enabled(on: bool) -> Result<()> {
        let _switch = SWITCH.lock().unwrap_or_else(|e| e.into_inner());
        // An off for nothing would still poke the MediaTek chip, whose
        // module stays loaded.
        if !on && !present() {
            return Ok(());
        }
        run(on)
    }

    pub fn off_now() {
        let _switch = SWITCH.lock().unwrap_or_else(|e| e.into_inner());
        if present() {
            log::info!("Wi-Fi: turning off before suspending");
            if let Err(e) = run(false) {
                log::error!("Wi-Fi: turning off before suspending: {e:#}");
            }
        }
    }

    /// Runs the script, its output into the log.
    fn run(on: bool) -> Result<()> {
        let paths = crate::platform::storage::paths();
        let app = paths.app();
        let onboard = paths.storage.as_deref().unwrap_or(Path::new("/mnt/onboard"));
        // Not current_exe(): once an update replaced the binary, that reads
        // "verso (deleted)".
        let verso = app.join("verso");
        let script = SETUP.script(on, &app.join("tools"), onboard, &verso).map_err(anyhow::Error::msg)?;
        // Into a file, not a pipe: wpa_supplicant and the DHCP client stay
        // behind as daemons, and a pipe they kept would never close.
        let output = paths.temp.join("verso-wifi.log");
        let out = std::fs::File::create(&output).with_context(|| format!("creating {}", output.display()))?;
        let started = Instant::now();
        // In a process group of its own, so a timeout stops what it started too.
        let mut child = Command::new("sh")
            .process_group(0)
            .arg(&script.path)
            .envs(script.env.iter().map(|(k, v)| (k, v)))
            .current_dir(app)
            .stdin(Stdio::null())
            .stdout(out.try_clone()?)
            .stderr(out)
            .spawn()
            .with_context(|| format!("running {}", script.path.display()))?;
        let status = loop {
            if let Some(status) = child.try_wait()? {
                break Some(status);
            }
            if started.elapsed() >= SCRIPT_TIMEOUT {
                let group = i32::try_from(child.id()).unwrap_or(0);
                if group > 0 {
                    // SAFETY: kill(2) with a negative PID signals the group; no memory is involved.
                    unsafe { libc::kill(-group, libc::SIGKILL) };
                }
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
            std::thread::sleep(Duration::from_millis(50));
        };
        let name = script.path.file_name().unwrap_or_default().to_string_lossy();
        for line in std::fs::read_to_string(&output).unwrap_or_default().lines().filter(|l| !l.trim().is_empty()) {
            log::info!("{name}: {line}");
        }
        let _ = std::fs::remove_file(&output);
        log::info!("Wi-Fi: {name} took {} ms", started.elapsed().as_millis());
        match status {
            None => bail!("{name} didn't finish in {} s", SCRIPT_TIMEOUT.as_secs()),
            Some(s) if !s.success() => bail!("{name} failed ({s})"),
            Some(_) => Ok(()),
        }
    }
}

/// Simulated state lasts for the process, including reopening Settings.
#[cfg(not(any(feature = "kindle", feature = "kobo")))]
mod imp {
    use anyhow::Result;
    use std::sync::atomic::{AtomicBool, Ordering};

    static ENABLED: AtomicBool = AtomicBool::new(true);

    pub fn enabled() -> Result<bool> {
        Ok(ENABLED.load(Ordering::Relaxed))
    }

    pub fn switches() -> Result<(bool, bool)> {
        Ok((true, enabled()?))
    }

    pub fn set_enabled(on: bool) -> Result<()> {
        ENABLED.store(on, Ordering::Relaxed);
        Ok(())
    }

    /// The simulator's computer is assumed to be online, unless
    /// `VERSO_SIM_NO_NETWORK=1`: then Wi-Fi never joins a network.
    pub fn has_route() -> bool {
        std::env::var_os("VERSO_SIM_NO_NETWORK").is_none_or(|v| v != "1")
    }
}
