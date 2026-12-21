//! Auto brightness on the Kindle. powerd does it, as for Amazon's reader:
//! Verso's Auto button sets powerd's `flAuto` (through the `verso-light`
//! writer, `kindle_light.rs`), powerd reads the sensor and moves the light,
//! and the `verso-ambient` thread here follows the level it picked, so the
//! slider shows it. It runs while auto brightness is on and the Kindle is
//! awake, and sends its samples to the UI thread through a channel and the
//! `Waker` (like `verso-motion`).
//!
//! Don't pick levels from `alsLux` with `flAuto` at 0 instead: the reading
//! freezes then (a PW6 SE sent 0 lux for two days). With `flAuto` at 1, powerd
//! moves the light around a level of its own, which levels written with
//! `flAuto` at 0 don't change. So the only brightness written meanwhile is one
//! the user drags to.
//!
//! Every value is a `lipc-get-prop` child (~29 ms). Stopping sets a flag and
//! doesn't join: a read in flight finishes on its own and its result goes to
//! the dropped receiver.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use super::Waker;

#[cfg(feature = "desktop")]
pub mod follower;

/// How often the reader follows the light while it runs.
pub const POLL: Duration = Duration::from_secs(5);
/// The same while the Light slider is on screen: powerd fades the light over
/// some 15 s, and the slider should move with it.
pub const POLL_SHOWN: Duration = Duration::from_secs(1);
/// Readings in a row that fail before the reader gives up.
const MAX_FAILURES: u32 = 5;
/// The first sample and every this many after it (a minute at [`POLL`])
/// also read `flAuto`, which only the log needs.
const AUTO_EVERY: u32 = 12;

/// What the `verso-ambient` reader sends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sample {
    /// powerd's `flIntensity`: the level the light is at.
    pub level: u8,
    /// `alsLux`, for the log.
    pub lux: Option<u32>,
    /// Whether powerd's `flAuto` is on, for the log; `None` when not read.
    pub auto: Option<bool>,
}

/// The samples since the last `ambient:` summary line. A report shows with it
/// whether powerd moves the light when the room's light changes.
#[derive(Clone, Copy, Debug, Default)]
pub struct Window {
    readings: u32,
    lux: Option<(u32, u32)>,
    /// The first and the last level.
    level: Option<(u8, u8)>,
    auto: Option<bool>,
}

impl Window {
    pub fn add(&mut self, sample: Sample) {
        self.readings += 1;
        if let Some(lux) = sample.lux {
            let (min, max) = self.lux.unwrap_or((lux, lux));
            self.lux = Some((min.min(lux), max.max(lux)));
        }
        self.level = Some((self.level.map_or(sample.level, |(first, _)| first), sample.level));
        self.auto = sample.auto.or(self.auto);
    }

    /// The summary line, and an empty window after it; `None` without samples.
    /// `flAuto` carries over, as not every sample reads it.
    pub fn take_line(&mut self) -> Option<String> {
        let Self { readings, lux, level, auto } = std::mem::take(self);
        self.auto = auto;
        let (first, last) = level?;
        let lux = lux.map_or_else(|| "?".into(), |(min, max)| format!("{min}–{max}"));
        let auto = auto.map_or("?", |on| if on { "1" } else { "0" });
        Some(format!("ambient: {readings} readings, lux {lux}, light {first}→{last}, flAuto {auto}"))
    }
}

/// A `lipc-get-prop` answer: the lux it reports, 0 included. `None` for an
/// error (`lipcErrNoSuchProperty` on a Kindle without a sensor) or junk.
pub fn parse_lux(out: &str) -> Option<u32> {
    out.trim().parse().ok()
}

/// Whether the `verso-ambient` reader should run: auto brightness on, the
/// startup probe found a sensor, and the Kindle awake. `sensor` is `None`
/// until the probe result lands.
pub fn should_run(on: bool, sensor: Option<bool>, awake: bool) -> bool {
    on && sensor.unwrap_or(false) && awake
}

/// One `alsLux` reading, off the UI thread.
pub fn read_lux() -> Option<u32> {
    read_powerd("alsLux")
}

/// One sample, off the UI thread; `None` when the light's level can't be read.
pub fn read_sample(with_auto: bool) -> Option<Sample> {
    let level = read_powerd("flIntensity").and_then(|v| u8::try_from(v).ok())?;
    let auto = with_auto.then(|| read_powerd("flAuto")).flatten().map(|v| v != 0);
    Some(Sample { level, lux: read_lux(), auto })
}

fn read_powerd(property: &str) -> Option<u32> {
    let out = std::process::Command::new("lipc-get-prop").args(["com.lab126.powerd", property]).output().ok()?;
    if !out.status.success() {
        return None;
    }
    parse_lux(&String::from_utf8_lossy(&out.stdout))
}

/// The `verso-ambient` reader: reads at once, then every `poll`, sending
/// each sample. `read` is told whether to read `flAuto` too ([`AUTO_EVERY`]).
/// A failed read is logged once and skipped; [`MAX_FAILURES`] in a row end
/// the thread with a warning. `stop` ends it between reads once the thread
/// is unparked (the wait parks, so it costs no wakeups).
/// `poll` gives the interval between reads, asked again whenever the thread
/// is unparked.
pub fn run(
    tx: Sender<Sample>,
    waker: Waker,
    stop: Arc<AtomicBool>,
    poll: impl Fn() -> Duration,
    mut read: impl FnMut(bool) -> Option<Sample>,
) {
    let mut failures = 0;
    let mut logged = false;
    let mut readings = 0u32;
    loop {
        if stop.load(Ordering::Relaxed) {
            return;
        }
        match read(readings.is_multiple_of(AUTO_EVERY)) {
            Some(sample) => {
                failures = 0;
                logged = false;
                readings = readings.wrapping_add(1);
                if tx.send(sample).is_err() {
                    // The receiver is gone (stopped, or the app is closing):
                    // nothing reads this any more.
                    return;
                }
                waker.wake();
            }
            None => {
                failures += 1;
                if !logged {
                    log::warn!("ambient: can't read the light's level; skipping");
                    logged = true;
                }
                if failures >= MAX_FAILURES {
                    log::warn!("ambient: flIntensity failed {failures} times in a row; stopping");
                    return;
                }
            }
        }
        // Parked, not sleeping in slices: a stop unparks it at once.
        let read_at = Instant::now();
        while !stop.load(Ordering::Relaxed) {
            let left = poll().saturating_sub(read_at.elapsed());
            if left.is_zero() {
                break;
            }
            std::thread::park_timeout(left);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(level: u8) -> Sample {
        Sample { level, lux: None, auto: None }
    }

    #[test]
    fn a_window_sums_up_its_samples_and_keeps_the_last_flauto() {
        let mut w = Window::default();
        assert_eq!(w.take_line(), None);
        w.add(Sample { level: 12, lux: Some(40), auto: Some(true) });
        w.add(Sample { level: 17, lux: Some(262), auto: None });
        w.add(Sample { level: 15, lux: Some(90), auto: None });
        assert_eq!(w.take_line().unwrap(), "ambient: 3 readings, lux 40–262, light 12→15, flAuto 1");
        w.add(sample(15));
        assert_eq!(w.take_line().unwrap(), "ambient: 1 readings, lux ?, light 15→15, flAuto 1");
        assert_eq!(w.take_line(), None);
    }

    #[test]
    fn an_integer_is_a_sensor_and_anything_else_is_not() {
        for (out, want) in [
            ("0", Some(0)),
            ("42", Some(42)),
            (" 42\n", Some(42)),
            ("", None),
            ("lipcErrNoSuchProperty", None),
            ("12.5", None),
            ("-3", None),
            ("junk", None),
        ] {
            assert_eq!(parse_lux(out), want, "{out:?}");
        }
    }

    #[test]
    fn the_reader_runs_only_when_on_found_and_awake() {
        // sensor: None (not probed yet) or not found, off, or asleep: never.
        for (on, sensor, awake) in [
            (false, None, true),
            (false, Some(true), true),
            (false, Some(false), true),
            (true, None, true),
            (true, Some(false), true),
            (true, Some(true), false),
        ] {
            assert!(!should_run(on, sensor, awake), "on={on} sensor={sensor:?} awake={awake}");
        }
        assert!(should_run(true, Some(true), true));
    }

    #[test]
    fn the_reader_sends_readings_stops_on_the_flag_and_gives_up_after_failures() {
        let waker = || Waker::new(|| {});
        let fast = Duration::from_millis(1);

        // Samples go out in order, the first and every AUTO_EVERYth after it
        // with flAuto; the stop flag ends the thread between reads.
        let stop = Arc::new(AtomicBool::new(false));
        let (tx, rx) = std::sync::mpsc::channel();
        let thread_stop = stop.clone();
        let mut levels = 0..;
        let join = std::thread::spawn(move || {
            run(
                tx,
                waker(),
                thread_stop,
                || fast,
                |auto| levels.next().map(|level| Sample { auto: auto.then_some(true), ..sample(level) }),
            );
        });
        for level in 0..=AUTO_EVERY as u8 {
            let want = Sample { auto: u32::from(level).is_multiple_of(AUTO_EVERY).then_some(true), ..sample(level) };
            assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), want);
        }
        stop.store(true, Ordering::Relaxed);
        join.join().unwrap();

        // Unparking a reader that waits out a long poll makes it take a
        // shorter one at once, and a stop ends it at once.
        let stop = Arc::new(AtomicBool::new(false));
        let shown = Arc::new(AtomicBool::new(false));
        let (tx, rx) = std::sync::mpsc::channel();
        let (thread_stop, thread_shown) = (stop.clone(), shown.clone());
        let join = std::thread::spawn(move || {
            let poll = || if thread_shown.load(Ordering::Relaxed) { fast } else { Duration::from_secs(3600) };
            run(tx, waker(), thread_stop, poll, |_| Some(sample(1)));
        });
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), sample(1));
        shown.store(true, Ordering::Relaxed);
        join.thread().unpark();
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), sample(1));
        stop.store(true, Ordering::Relaxed);
        join.thread().unpark();
        join.join().unwrap();

        // Retries: failures are skipped, a success resets the count, and
        // MAX_FAILURES in a row end the thread.
        let (tx, rx) = std::sync::mpsc::channel();
        let mut script = [
            None,
            None,
            Some(5), // two failures, then a reading
            None,
            None,
            None,
            None,
            None,    // five in a row: stop
            Some(9), // never read
        ]
        .into_iter();
        let stop = Arc::new(AtomicBool::new(false));
        let join = std::thread::spawn(move || {
            run(tx, waker(), stop, || fast, |_| script.next().unwrap_or(Some(9)).map(sample));
        });
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), sample(5));
        join.join().unwrap();
        assert!(rx.try_recv().is_err(), "nothing after the reader gave up");
    }
}
