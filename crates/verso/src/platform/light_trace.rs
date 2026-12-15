//! The light in the log around sleep and wake (`light:` lines), so a problem
//! report shows a wrong brightness after waking: the level Verso last knew as
//! the Kindle goes to sleep, then readings just after it wakes.
//!
//! A reading holds powerd's level (`flIntensity`) and the backlight driver's
//! own: powerd can report its set level while the panel is brighter. Nothing
//! before Verso runs again (the kernel's resume from hibernation) can show.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use super::Frontlight;

const BACKLIGHTS: &str = "/sys/class/backlight";

/// When the readings after a wake are due.
const AFTER_WAKE: [Duration; 3] = [Duration::ZERO, Duration::from_millis(500), Duration::from_secs(2)];

/// The readings after one wake, on a one-shot `verso-wake-light` thread (the
/// `lipc` calls take ~29 ms each). Dropping it ends them, unjoined: a sleep
/// soon after would otherwise log them late, at the next wake.
pub struct WakeReadings(Arc<AtomicBool>);

impl WakeReadings {
    /// `property` reads one of powerd's integers.
    pub fn start(
        known: Option<Frontlight>,
        property: impl Fn(&str) -> Option<i32> + Send + 'static,
    ) -> std::io::Result<Self> {
        let woke = Instant::now();
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        std::thread::Builder::new().name("verso-wake-light".into()).spawn(move || {
            for due in AFTER_WAKE {
                std::thread::sleep(due.saturating_sub(woke.elapsed()));
                if stopped.load(Ordering::Relaxed) {
                    return;
                }
                // The driver first: it's the quick one, and a flash is short.
                let at = woke.elapsed();
                let panel = panel(Path::new(BACKLIGHTS));
                let (powerd, auto) = (property("flIntensity"), property("flAuto"));
                log::info!(
                    "light: wake +{:.1} s panel {panel} powerd={} flAuto={} verso={}",
                    at.as_secs_f32(),
                    number(powerd),
                    number(auto),
                    level(known),
                );
            }
        })?;
        Ok(Self(stop))
    }
}

impl Drop for WakeReadings {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

/// The level Verso last knew, as the Kindle goes to sleep.
pub fn log_sleep(known: Option<Frontlight>, auto: bool) {
    log::info!("light: sleep verso={} auto={}", level(known), if auto { "on" } else { "off" });
}

fn number(value: Option<i32>) -> String {
    value.map_or_else(|| "?".into(), |v| v.to_string())
}

/// Brightness, then warmth where there is one: `4/18`.
fn level(light: Option<Frontlight>) -> String {
    match light {
        Some(Frontlight { brightness, warmth: Some(warmth) }) => format!("{brightness}/{warmth}"),
        Some(Frontlight { brightness, warmth: None }) => brightness.to_string(),
        None => "?".into(),
    }
}

/// Each backlight's level in the driver's own steps: `fp9967-bl0=453
/// fp9967-bl1=264` on a PW6 (one per LED colour).
fn panel(dir: &Path) -> String {
    let mut lights: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let read = |name| std::fs::read_to_string(entry.path().join(name)).ok();
            let value = read("actual_brightness").or_else(|| read("brightness"))?;
            Some(format!("{}={}", entry.file_name().to_string_lossy(), value.trim()))
        })
        .collect();
    lights.sort();
    if lights.is_empty() { "?".into() } else { lights.join(" ") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_panel_lists_every_backlight_and_survives_none() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(panel(&dir.path().join("missing")), "?");
        for (light, file, value) in
            [("bl1", "brightness", "264\n"), ("bl0", "brightness", "9\n"), ("bl0", "actual_brightness", "453\n")]
        {
            std::fs::create_dir_all(dir.path().join(light)).unwrap();
            std::fs::write(dir.path().join(light).join(file), value).unwrap();
        }
        assert_eq!(panel(dir.path()), "bl0=453 bl1=264", "the driver's actual level wins");
    }
}
