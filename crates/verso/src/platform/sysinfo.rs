//! Device and resource readings for the About page: memory, Verso's resident
//! size, the processor's use and Verso's share of it, the load average,
//! storage, uptime and the Kindle's firmware string (a Kobo has no
//! `/etc/prettyversion.txt`, so its firmware reads as missing).
//!
//! Every reader takes a filesystem root so tests can point at fixtures (the
//! device passes `/`). Nothing here is cached in a static: two tests with
//! different roots must not see each other's values.
//!
//! All parsers are pure and take the file's text, so the awkward cases
//! (a kernel without `MemAvailable`, a firmware template placeholder) are
//! testable without touching the filesystem.
use super::Waker;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// Memory, in KiB as `/proc/meminfo` reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Memory {
    pub total_kib: u64,
    pub available_kib: u64,
    /// `MemAvailable` was missing, so `available_kib` is derived from
    /// `MemFree + Buffers + Cached - Shmem` and should be shown as `(est.)`.
    /// Linux added `MemAvailable` in 3.14; the Paperwhite 2, Basic 1 and
    /// Voyage run 3.0.35 and lack it.
    pub estimated: bool,
}

/// One reading of everything on this page that comes from the filesystem.
/// Fields are `None` when their source is missing or unreadable, which the
/// page shows as `—` rather than a wrong number.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Snapshot {
    pub memory: Option<Memory>,
    /// Verso's current resident set. `perf::peak_rss_kib` reads `VmHWM`, the
    /// peak; this is `VmRSS`, what it is using now.
    pub rss_kib: Option<u64>,
    pub uptime_secs: Option<u64>,
    pub firmware: Option<String>,
    /// The three load averages, as `/proc/loadavg` gives them.
    pub load: Option<[f32; 3]>,
    /// Wi-Fi's address on the network, when it has joined one.
    pub address: Option<std::net::Ipv4Addr>,
}

/// What [`sim`] supplies in place of real readings, for deterministic
/// simulator captures.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SimReadings {
    pub snapshot: Snapshot,
    pub storage: Option<Storage>,
    /// System and app-process percentages.
    pub cpu: Option<(f32, f32)>,
}

impl Snapshot {
    /// Reads every source under `root`, which is `/` on a device. A missing
    /// or malformed file leaves its field `None`.
    pub fn read(root: &Path) -> Self {
        let firmware = std::fs::read_to_string(root.join("etc/prettyversion.txt")).ok();
        // A `getifaddrs` call, not a file; none on the desktop.
        #[cfg(any(feature = "kindle", feature = "kobo"))]
        let address = crate::platform::wifi::address();
        #[cfg(not(any(feature = "kindle", feature = "kobo")))]
        let address = None;
        Self { firmware: firmware.as_deref().and_then(parse_firmware), address, ..Self::read_live(root) }
    }

    /// Replaces only the figures that change, leaving the firmware as it
    /// was. Living beside the struct so a field added later has to choose a
    /// side here, rather than being silently wiped by a caller carrying
    /// fields across by hand.
    pub fn refresh_live(&mut self, root: &Path) {
        let live = Self::read_live(root);
        (self.memory, self.rss_kib, self.uptime_secs, self.load) =
            (live.memory, live.rss_kib, live.uptime_secs, live.load);
    }

    /// Only the figures that change: `/proc`, never the firmware. A tick
    /// uses this so a repeating page never touches rootfs flash.
    pub fn read_live(root: &Path) -> Self {
        let text = |rel: &str| std::fs::read_to_string(root.join(rel)).ok();
        Self {
            memory: text("proc/meminfo").as_deref().and_then(parse_meminfo),
            rss_kib: text("proc/self/status").as_deref().and_then(parse_vm_rss_kib),
            uptime_secs: text("proc/uptime").as_deref().and_then(parse_uptime_secs),
            firmware: None,
            load: text("proc/loadavg").as_deref().and_then(parse_loadavg),
            address: None,
        }
    }
}

/// Where the storage figures have got to. Reading them is a `statvfs` on
/// `/mnt/us`, which is FUSE on a Kindle, so it never runs on the UI thread.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Storage {
    /// The helper thread is still going; the page shows `…`.
    #[default]
    Reading,
    Ready {
        free: u64,
        total: u64,
    },
    /// The read failed, or its thread never started; the page shows `—`.
    Unavailable,
}

/// Reads the storage figures on a one-shot helper thread and wakes the UI
/// when they land. Called on open and on Refresh, never per tick.
/// A thread that won't start leaves `Unavailable` rather than blocking.
pub fn read_storage(path: PathBuf, waker: Waker) -> Arc<Mutex<Storage>> {
    let slot = Arc::new(Mutex::new(Storage::Reading));
    let shared = Arc::clone(&slot);
    let spawned = std::thread::Builder::new().name("verso-storage".into()).spawn(move || {
        let state = match crate::update::download::storage_space(&path) {
            Ok((free, total)) => Storage::Ready { free, total },
            Err(e) => {
                log::warn!("reading storage at {}: {e:#}", path.display());
                Storage::Unavailable
            }
        };
        *shared.lock().unwrap_or_else(|e| e.into_inner()) = state;
        waker.wake();
    });
    if let Err(e) = spawned {
        log::error!("starting the storage thread: {e:#}");
        *slot.lock().unwrap_or_else(|e| e.into_inner()) = Storage::Unavailable;
    }
    slot
}

/// A reading of the processor counters, which only mean something as the
/// difference between two of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CpuSample {
    /// Everything the aggregate `cpu` line counts, in jiffies.
    pub total: u64,
    /// The part of it that was idle (`idle` + `iowait`).
    pub idle: u64,
    /// This process's own CPU time, in nanoseconds.
    pub process_ns: u64,
    /// Wall time at the sample, for the process percentage.
    pub at: std::time::Instant,
    /// Online cores, so both percentages share one 0-100% scale.
    pub cores: u32,
}

/// Busy percentages between two samples: the whole machine, then this
/// process on the same scale (100% = every core). `None` when the counters
/// didn't move, or went backwards.
pub fn cpu_percentages(before: &CpuSample, after: &CpuSample) -> Option<(f32, f32)> {
    let total = after.total.checked_sub(before.total)?;
    let idle = after.idle.checked_sub(before.idle)?;
    if total == 0 || idle > total {
        return None;
    }
    let system = (total - idle) as f32 / total as f32 * 100.0;
    let elapsed = after.at.duration_since(before.at).as_nanos();
    let cores = after.cores.max(1) as u128;
    let process = match after.process_ns.checked_sub(before.process_ns) {
        Some(ns) if elapsed > 0 => (ns as u128 * 100) as f32 / (elapsed * cores) as f32,
        _ => 0.0,
    };
    Some((system.clamp(0.0, 100.0), process.clamp(0.0, 100.0)))
}

/// The aggregate `cpu` line of `/proc/stat` as (total, idle) jiffies, and
/// the number of `cpuN` lines.
///
/// Only the first eight columns are summed. Linux already counts columns 9
/// and 10 (`guest`, `guest_nice`) inside `user` and `nice`, so adding them
/// would double-count and make a busy machine look busier than it is.
pub fn parse_stat(text: &str) -> Option<(u64, u64, u32)> {
    let mut cores = 0;
    let mut totals = None;
    for line in text.lines() {
        let Some(rest) = line.strip_prefix("cpu") else { continue };
        match rest.split_once(char::is_whitespace) {
            // The aggregate line: "cpu  <user> <nice> ...".
            Some(("", fields)) => {
                // Collected as one Option: a field we cannot read would
                // otherwise shift idle and iowait onto the wrong columns and
                // produce a plausible but wrong percentage.
                let values: Option<Vec<u64>> = fields.split_whitespace().take(8).map(|v| v.parse().ok()).collect();
                let values = values?;
                if values.len() < 5 {
                    return None;
                }
                // idle is column 4, iowait column 5.
                totals = Some((values.iter().sum::<u64>(), values[3] + values[4]));
            }
            Some((n, _)) if n.bytes().all(|b| b.is_ascii_digit()) => cores += 1,
            _ => {}
        }
    }
    let (total, idle) = totals?;
    Some((total, idle, cores))
}

/// The first three fields of `/proc/loadavg`.
pub fn parse_loadavg(text: &str) -> Option<[f32; 3]> {
    let mut fields = text.split_whitespace();
    let mut next = || fields.next()?.parse::<f32>().ok().filter(|v| v.is_finite() && *v >= 0.0);
    Some([next()?, next()?, next()?])
}

/// This process's CPU time so far. Covers every thread, but not the
/// `--prelayout` child, which is why the page labels it the app process.
pub fn process_cpu_ns() -> u64 {
    let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: `t` is a valid writable timespec.
    unsafe { libc::clock_gettime(libc::CLOCK_PROCESS_CPUTIME_ID, &mut t) };
    t.tv_sec as u64 * 1_000_000_000 + t.tv_nsec as u64
}

/// One processor reading, from `root` so tests can use a fixture.
pub fn read_cpu(root: &Path) -> Option<CpuSample> {
    let text = std::fs::read_to_string(root.join("proc/stat")).ok()?;
    let (total, idle, cores) = parse_stat(&text)?;
    let cores = if cores > 0 { cores } else { std::thread::available_parallelism().map_or(1, |n| n.get() as u32) };
    Some(CpuSample { total, idle, process_ns: process_cpu_ns(), at: std::time::Instant::now(), cores })
}

/// The simulator's fixture override, so captured screenshots show the same
/// numbers on every machine. `VERSO_SIM_SYSINFO` holds `key=value` pairs
/// separated by `;`, any subset of:
///
/// `mem_total`, `mem_available` (KiB), `mem_estimated` (`1` to show the
/// `(est.)` suffix an old kernel produces), `rss` (KiB), `uptime` (seconds),
/// `firmware` (text), `storage_free`, `storage_total` (bytes),
/// `cpu_system`, `cpu_verso` (percentages) and `load` (three numbers
/// separated by spaces).
///
/// Unknown keys and unparsable values are ignored, so a capture script can
/// set only what its page shows.
#[cfg(any(feature = "desktop", test))]
pub fn parse_sim(spec: &str) -> SimReadings {
    let mut snap = Snapshot::default();
    let (mut total, mut available, mut estimated) = (None, None, false);
    let (mut free_b, mut total_b) = (None, None);
    let (mut cpu_system, mut cpu_verso) = (None, None);
    for (key, value) in spec.split(';').filter_map(|pair| pair.split_once('=')) {
        let (key, value) = (key.trim(), value.trim());
        let number = || value.parse::<u64>().ok();
        match key {
            "mem_total" => total = number(),
            "mem_available" => available = number(),
            "mem_estimated" => estimated = value == "1" || value.eq_ignore_ascii_case("true"),
            "rss" => snap.rss_kib = number(),
            "uptime" => snap.uptime_secs = number(),
            "firmware" => snap.firmware = (!value.is_empty()).then(|| value.to_owned()),
            "storage_free" => free_b = number(),
            "storage_total" => total_b = number(),
            "cpu_system" => cpu_system = value.parse::<f32>().ok(),
            "cpu_verso" => cpu_verso = value.parse::<f32>().ok(),
            "load" => snap.load = parse_loadavg(value),
            "address" => snap.address = value.parse().ok(),
            _ => {}
        }
    }
    if let (Some(total_kib), Some(available_kib)) = (total, available) {
        snap.memory = Some(Memory { total_kib, available_kib, estimated });
    }
    let storage = match (free_b, total_b) {
        (Some(free), Some(total)) => Some(Storage::Ready { free, total }),
        _ => None,
    };
    SimReadings { snapshot: snap, storage, cpu: cpu_system.zip(cpu_verso) }
}

/// [`parse_sim`] of `VERSO_SIM_SYSINFO`, when it is set. Read by the page,
/// not by [`Snapshot::read`], so unit tests passing a fixture root can never
/// pick up a stray environment variable.
///
/// Desktop only, like every other `VERSO_SIM_*` hook: on a Kindle a stray
/// variable must never stand in for a real reading.
#[cfg(feature = "desktop")]
pub fn sim() -> Option<SimReadings> {
    std::env::var("VERSO_SIM_SYSINFO").ok().map(|spec| parse_sim(&spec))
}

#[cfg(not(feature = "desktop"))]
pub fn sim() -> Option<SimReadings> {
    None
}

/// A `Key:  <number> kB` field, as `/proc/meminfo` and `/proc/self/status`
/// write them. The unit is always kB (meaning KiB) in both files.
fn field_kib(text: &str, key: &str) -> Option<u64> {
    text.lines()
        .find_map(|line| line.strip_prefix(key)?.strip_prefix(':'))
        .and_then(|rest| rest.split_whitespace().next()?.parse().ok())
}

/// `MemTotal` and what a new allocation could use. Without `MemAvailable`
/// (pre-3.14 kernels) this falls back to `MemFree + Buffers + Cached - Shmem`
/// and marks the result estimated. `Cached` counts tmpfs, which `Shmem`
/// subtracts; a kernel too old for `Shmem` leaves the estimate slightly high.
pub fn parse_meminfo(text: &str) -> Option<Memory> {
    let total_kib = field_kib(text, "MemTotal")?;
    if let Some(available_kib) = field_kib(text, "MemAvailable") {
        return Some(Memory { total_kib, available_kib, estimated: false });
    }
    let free = field_kib(text, "MemFree")?;
    let buffers = field_kib(text, "Buffers").unwrap_or(0);
    let cached = field_kib(text, "Cached").unwrap_or(0);
    let shmem = field_kib(text, "Shmem").unwrap_or(0);
    let available_kib = free.saturating_add(buffers).saturating_add(cached).saturating_sub(shmem);
    Some(Memory { total_kib, available_kib, estimated: true })
}

/// Verso's resident set from `/proc/self/status`, in KiB.
pub fn parse_vm_rss_kib(text: &str) -> Option<u64> {
    field_kib(text, "VmRSS")
}

/// Seconds since boot, the first field of `/proc/uptime`. On kernel 3.0.35
/// this freezes while suspended and on 5.15 it does not; shown as read.
pub fn parse_uptime_secs(text: &str) -> Option<u64> {
    let first = text.split_whitespace().next()?;
    let secs: f64 = first.parse().ok()?;
    (secs.is_finite() && secs >= 0.0).then_some(secs as u64)
}

/// The firmware line from `/etc/prettyversion.txt`, cleaned the way
/// `scripts/collect-diagnostics.sh` cleans it: drop unprintable characters,
/// drop a `(~~otaVersion~~)` template placeholder some firmware leaves
/// behind, trim, and take the first non-empty line (capped at 128 bytes).
/// The leading `Kindle ` is dropped too, since the model is its own row.
pub fn parse_firmware(text: &str) -> Option<String> {
    text.lines().find_map(|line| {
        // ASCII only, like the `[^[:print:]\t]` filter in
        // collect-diagnostics.sh. It also keeps the 128-byte cap below a
        // safe slice: a multi-byte char straddling it would panic.
        let printable: String = line.chars().filter(|c| *c == '\t' || c.is_ascii_graphic() || *c == ' ').collect();
        let cleaned = strip_placeholder(&printable);
        let cleaned = cleaned.trim().strip_prefix("Kindle ").unwrap_or(cleaned.trim());
        let capped = &cleaned[..cleaned.len().min(128)];
        (!capped.is_empty()).then(|| capped.trim_end().to_owned())
    })
}

/// [`DeviceModel::name`](crate::platform::DeviceModel::name) as a value
/// field rather than the prose the untested-model notice wants. The backend
/// writes one of three shapes:
///
/// - a known profile, `"Kindle Paperwhite 2 (2013)"` or `"Kobo Clara BW (2024)"`
///   — the leading brand goes, since the page title already names it;
/// - an unrecognised one, `"this Kindle (id 0x0f01)"` or `"this Tolino (id 699)"`;
/// - the simulator, `"the simulated pw6"`.
///
/// `None` when the backend didn't say, which the page shows as `—`.
pub fn display_model_name(name: &str) -> Option<String> {
    let name = name.trim();
    if name.is_empty() {
        return None;
    }
    // "this {device} (…)", whatever the device: keep only the bracket.
    if let Some((_, rest)) = name.strip_prefix("this ").and_then(|n| n.split_once(' ')) {
        return Some(format!("Unknown {rest}"));
    }
    if let Some(rest) = name.strip_prefix("the simulated ") {
        return Some(format!("Simulated {rest}"));
    }
    let brandless = ["Kindle ", "Kobo ", "Tolino "].iter().find_map(|brand| name.strip_prefix(brand));
    Some(brandless.unwrap_or(name).to_owned())
}

/// Removes every `(~~…~~)` group, and the spaces or tabs before it. The
/// contents never hold `~`, `(` or `)`, matching the awk in
/// `collect-diagnostics.sh`.
fn strip_placeholder(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find("(~~") {
        let after = &rest[open + 3..];
        let Some(end) = after.find("~~)") else { break };
        if after[..end].contains(['~', '(', ')']) {
            // Not a placeholder: keep it and carry on past the marker.
            out.push_str(&rest[..open + 3]);
            rest = after;
            continue;
        }
        out.push_str(rest[..open].trim_end_matches([' ', '\t']));
        rest = &after[end + 3..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const PW2_MEMINFO: &str = "\
MemTotal:         253952 kB
MemFree:           12345 kB
Buffers:            1234 kB
Cached:            45678 kB
Shmem:               567 kB
SwapTotal:             0 kB
";

    #[test]
    fn mem_available_is_used_when_the_kernel_reports_it() {
        let text = format!("{PW2_MEMINFO}MemAvailable:      56789 kB\n");
        let mem = parse_meminfo(&text).unwrap();
        assert_eq!(mem, Memory { total_kib: 253_952, available_kib: 56_789, estimated: false });
    }

    #[test]
    fn without_mem_available_it_is_estimated_from_free_buffers_and_cached() {
        let mem = parse_meminfo(PW2_MEMINFO).unwrap();
        // 12345 + 1234 + 45678 - 567 (Shmem is tmpfs, already inside Cached).
        assert_eq!(mem, Memory { total_kib: 253_952, available_kib: 58_690, estimated: true });
    }

    #[test]
    fn a_sparse_meminfo_defaults_its_missing_fields_to_zero() {
        // The fallback exists for old kernels, so it must cope with one that
        // reports neither Buffers, Cached nor Shmem: available is then just
        // MemFree, not a guess.
        let mem = parse_meminfo("MemTotal: 253952 kB\nMemFree: 12345 kB\n").unwrap();
        assert_eq!(mem, Memory { total_kib: 253_952, available_kib: 12_345, estimated: true });
    }

    #[test]
    fn a_shmem_larger_than_the_rest_saturates_instead_of_wrapping() {
        let text = "MemTotal: 100 kB\nMemFree: 1 kB\nBuffers: 1 kB\nCached: 1 kB\nShmem: 999 kB\n";
        assert_eq!(parse_meminfo(text).unwrap().available_kib, 0);
    }

    #[test]
    fn meminfo_without_a_total_or_any_free_figure_is_unreadable() {
        assert_eq!(parse_meminfo("MemFree: 10 kB\n"), None, "no MemTotal");
        assert_eq!(parse_meminfo("MemTotal: 100 kB\n"), None, "no MemAvailable and no MemFree");
    }

    #[test]
    fn vm_rss_is_the_current_set_not_the_peak() {
        let status = "Name:\tverso\nVmPeak:\t   90000 kB\nVmHWM:\t   45123 kB\nVmRSS:\t   40000 kB\n";
        assert_eq!(parse_vm_rss_kib(status), Some(40_000));
        assert_eq!(parse_vm_rss_kib("Name:\tverso\n"), None);
    }

    #[test]
    fn uptime_takes_the_first_field_and_ignores_idle_time() {
        assert_eq!(parse_uptime_secs("15036.17 29103.44\n"), Some(15_036));
        assert_eq!(parse_uptime_secs(""), None);
        assert_eq!(parse_uptime_secs("not-a-number 1.0\n"), None);
        assert_eq!(parse_uptime_secs("-1.0 0.0\n"), None, "a negative uptime is nonsense");
    }

    #[test]
    fn firmware_drops_the_template_placeholder_and_the_kindle_prefix() {
        assert_eq!(parse_firmware("Kindle 5.12.2.2 (379151 038)\n").as_deref(), Some("5.12.2.2 (379151 038)"));
        assert_eq!(parse_firmware("Kindle 5.18.5 (~~otaVersion~~)\n").as_deref(), Some("5.18.5"));
        assert_eq!(parse_firmware("5.16.2.1.1\n").as_deref(), Some("5.16.2.1.1"));
    }

    #[test]
    fn firmware_skips_blank_and_unprintable_leading_lines() {
        assert_eq!(parse_firmware("\n   \n\u{0}\nKindle 5.13.6\n").as_deref(), Some("5.13.6"));
        assert_eq!(parse_firmware(""), None);
        assert_eq!(parse_firmware("   \n"), None);
        let long = format!("Kindle {}\n", "9".repeat(200));
        assert_eq!(parse_firmware(&long).unwrap().len(), 128);
        // A non-ASCII character near the 128-byte cap must not panic, and
        // must not survive into the value.
        let wide = format!("Kindle {}\u{e9}{}", "9".repeat(120), "9".repeat(40));
        assert!(parse_firmware(&wide).is_some_and(|v| v.is_ascii() && v.len() <= 128));
    }

    #[test]
    fn a_lone_marker_is_left_alone_rather_than_eating_the_version() {
        assert_eq!(strip_placeholder("5.18.5 (~~unclosed"), "5.18.5 (~~unclosed");
        assert_eq!(strip_placeholder("5.18.5"), "5.18.5");
    }

    #[test]
    fn model_names_read_as_values_not_prose() {
        // The three shapes the backends produce (kindle_profiles::model,
        // kobo_profiles::model, sim_device::model).
        assert_eq!(display_model_name("Kindle Paperwhite 2 (2013)").as_deref(), Some("Paperwhite 2 (2013)"));
        assert_eq!(display_model_name("this Kindle (id 0x0f01)").as_deref(), Some("Unknown (id 0x0f01)"));
        assert_eq!(display_model_name("this Kindle (Kindle Scribe)").as_deref(), Some("Unknown (Kindle Scribe)"));
        assert_eq!(display_model_name("Kobo Clara BW (2024)").as_deref(), Some("Clara BW (2024)"));
        assert_eq!(display_model_name("Tolino Vision Color (2024)").as_deref(), Some("Vision Color (2024)"));
        assert_eq!(display_model_name("this Kobo (Clara 3)").as_deref(), Some("Unknown (Clara 3)"));
        assert_eq!(display_model_name("this Tolino (id 699)").as_deref(), Some("Unknown (id 699)"));
        assert_eq!(display_model_name("the simulated pw6").as_deref(), Some("Simulated pw6"));
        assert_eq!(display_model_name(""), None, "the backend didn't say");
        assert_eq!(display_model_name("   "), None);
    }

    #[test]
    fn reading_takes_every_source_from_the_given_root() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let write = |rel: &str, text: &str| {
            let path = root.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        write("proc/meminfo", PW2_MEMINFO);
        write("proc/self/status", "VmRSS:\t   40000 kB\n");
        write("proc/uptime", "15036.17 29103.44\n");
        write("etc/prettyversion.txt", "Kindle 5.12.2.2 (379151 038)\n");

        let snap = Snapshot::read(root);
        assert_eq!(snap.memory.unwrap().total_kib, 253_952);
        assert!(snap.memory.unwrap().estimated, "the fixture has no MemAvailable");
        assert_eq!(snap.rss_kib, Some(40_000));
        assert_eq!(snap.uptime_secs, Some(15_036));
        assert_eq!(snap.firmware.as_deref(), Some("5.12.2.2 (379151 038)"));
    }

    #[test]
    fn the_simulator_override_fills_only_what_it_names() {
        let SimReadings { snapshot: snap, storage, .. } = parse_sim(
            "mem_total=253952;mem_available=142000;rss=41000;uptime=8040;\
             firmware=5.12.2.2 (379151 038);storage_free=1288490188;storage_total=3435973836",
        );
        assert_eq!(snap.memory, Some(Memory { total_kib: 253_952, available_kib: 142_000, estimated: false }));
        let est = parse_sim("mem_total=100;mem_available=50;mem_estimated=1");
        assert!(est.snapshot.memory.unwrap().estimated, "the PW2's (est.) state must be reproducible for captures");
        assert_eq!(snap.rss_kib, Some(41_000));
        assert_eq!(snap.uptime_secs, Some(8_040));
        assert_eq!(snap.firmware.as_deref(), Some("5.12.2.2 (379151 038)"));
        assert_eq!(storage, Some(Storage::Ready { free: 1_288_490_188, total: 3_435_973_836 }));
    }

    #[test]
    fn a_partial_or_junk_override_is_ignored_field_by_field() {
        let SimReadings { snapshot: snap, storage, .. } =
            parse_sim("rss=41000;nonsense=1;uptime=notanumber;mem_total=100");
        assert_eq!(snap.rss_kib, Some(41_000));
        assert_eq!(snap.uptime_secs, None, "unparsable value");
        assert_eq!(snap.memory, None, "a total without an available figure says nothing");
        assert_eq!(storage, None, "storage needs both halves");
        assert_eq!(parse_sim(""), SimReadings::default());
    }

    #[test]
    fn stat_sums_the_first_eight_columns_and_counts_cores() {
        // guest and guest_nice (columns 9-10) are already inside user and
        // nice, so summing them would make a busy machine look busier.
        let text = "\
cpu  100 20 30 400 50 1 2 3 999 888
cpu0 50 10 15 200 25 0 1 1
cpu1 50 10 15 200 25 1 1 2
intr 12345
";
        let (total, idle, cores) = parse_stat(text).unwrap();
        assert_eq!(total, 100 + 20 + 30 + 400 + 50 + 1 + 2 + 3, "guest columns excluded");
        assert_eq!(idle, 450, "idle + iowait");
        assert_eq!(cores, 2);
    }

    #[test]
    fn stat_without_an_aggregate_line_or_with_too_few_columns_is_unreadable() {
        assert_eq!(parse_stat("intr 1\nctxt 2\n"), None);
        assert_eq!(parse_stat("cpu  1 2 3\n"), None, "needs at least idle and iowait");
        assert_eq!(parse_stat("cpu  1 2 x 4 5 6 7 8\n"), None, "a bad field would shift idle onto the wrong column");
    }

    #[test]
    fn cpu_percentages_need_two_samples_that_moved_forward() {
        let at = std::time::Instant::now();
        let later = at + std::time::Duration::from_secs(1);
        let before = CpuSample { total: 1_000, idle: 800, process_ns: 0, at, cores: 2 };
        // Half the machine's jiffies were busy; Verso used one core for 1s,
        // which on two cores is 50%.
        let after = CpuSample { total: 2_000, idle: 1_300, process_ns: 1_000_000_000, at: later, cores: 2 };
        let (system, verso) = cpu_percentages(&before, &after).unwrap();
        assert_eq!(system.round(), 50.0);
        assert_eq!(verso.round(), 50.0);

        let same = CpuSample { at: later, ..before };
        assert_eq!(cpu_percentages(&before, &same), None, "counters that didn't move say nothing");
        let backwards = CpuSample { total: 500, at: later, ..before };
        assert_eq!(cpu_percentages(&before, &backwards), None, "a counter reset says nothing");
        let impossible = CpuSample { total: 2_000, idle: 9_999, at: later, ..before };
        assert_eq!(cpu_percentages(&before, &impossible), None, "more idle than total");
    }

    #[test]
    fn verso_never_reads_higher_than_the_system_it_runs_in() {
        let at = std::time::Instant::now();
        let later = at + std::time::Duration::from_secs(1);
        let before = CpuSample { total: 0, idle: 0, process_ns: 0, at, cores: 4 };
        // Four cores fully busy for a second: still 100%, never 400%.
        let after = CpuSample { total: 400, idle: 0, process_ns: 4_000_000_000, at: later, cores: 4 };
        let (system, verso) = cpu_percentages(&before, &after).unwrap();
        assert_eq!((system.round(), verso.round()), (100.0, 100.0));
    }

    /// A sample claiming no cores must not divide by zero. `read_cpu`
    /// never makes one, but `CpuSample` is public.
    #[test]
    fn a_zero_core_count_does_not_divide_by_zero() {
        let at = std::time::Instant::now();
        let later = at + std::time::Duration::from_secs(1);
        let before = CpuSample { total: 0, idle: 0, process_ns: 0, at, cores: 0 };
        let after = CpuSample { total: 100, idle: 50, process_ns: 500_000_000, at: later, cores: 0 };
        let (system, verso) = cpu_percentages(&before, &after).expect("a reading, not a crash");
        assert_eq!(system.round(), 50.0);
        assert_eq!(verso.round(), 50.0, "one core assumed, not infinity clamped to 100");
    }

    #[test]
    fn loadavg_takes_three_numbers_and_rejects_nonsense() {
        assert_eq!(parse_loadavg("0.52 0.41 0.38 1/231 1234\n"), Some([0.52, 0.41, 0.38]));
        assert_eq!(parse_loadavg("0.52 0.41\n"), None);
        assert_eq!(parse_loadavg("x y z\n"), None);
        assert_eq!(parse_loadavg("-1.0 0.0 0.0\n"), None);
    }

    #[test]
    fn storage_is_read_off_the_ui_thread_and_wakes_it_when_ready() {
        let (tx, rx) = std::sync::mpsc::channel();
        let dir = tempfile::tempdir().unwrap();
        let slot = read_storage(
            dir.path().to_path_buf(),
            Waker::new(move || {
                let _ = tx.send(());
            }),
        );
        rx.recv_timeout(std::time::Duration::from_secs(60)).expect("the helper thread woke the UI");
        match *slot.lock().unwrap() {
            Storage::Ready { free, total } => assert!(total > 0 && free <= total, "free {free} total {total}"),
            other => panic!("expected Ready, got {other:?}"),
        }
    }

    #[test]
    fn an_empty_root_leaves_every_field_empty_rather_than_guessing() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(Snapshot::read(dir.path()), Snapshot::default());
    }
}
