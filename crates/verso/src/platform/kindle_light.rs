//! Coalescing background writer for the Kindle's frontlight (`flIntensity`,
//! `currentAmberLevel` and powerd's auto brightness, `flAuto`, via
//! `lipc-set-prop`).
//!
//! Each `lipc-set-prop` call takes ~29 ms, so running it on the UI thread stalls
//! slider drags. A single long-lived thread (`verso-light`) owns the writes and
//! keeps only the newest pending value, sending only the channels that changed
//! since the last successful write.
//!
//! While powerd's auto brightness is on, the brightness is powerd's: a level
//! brings only its warmth. The one brightness written then is the user's own
//! (`set_auto_level`), for powerd to work from. `flAuto` goes out before a
//! level queued with it, so switching the light while turning it off isn't
//! overridden.

use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread::JoinHandle;

use anyhow::Result;

use super::Frontlight;
use super::kindle_profiles::Lights;

const THREAD_NAME: &str = "verso-light";

struct State {
    pending: Option<Frontlight>,
    /// `flAuto` to write. Not dropped by a reset, unlike `pending`.
    auto: Option<bool>,
    /// A brightness the user chose with `flAuto` on.
    auto_level: Option<u8>,
    reset: bool,
    stop: bool,
}

struct Shared {
    state: Mutex<State>,
    cv: Condvar,
}

/// Long-lived writer thread that applies only the newest pending frontlight level.
pub struct FrontlightWriter {
    lights: Lights,
    shared: Arc<Shared>,
    join: Option<JoinHandle<()>>,
}

impl FrontlightWriter {
    pub fn start(
        lights: Lights,
        mut set_prop: impl FnMut(&'static str, u8) -> Result<()> + Send + 'static,
    ) -> std::io::Result<Self> {
        let shared = Arc::new(Shared {
            state: Mutex::new(State { pending: None, auto: None, auto_level: None, reset: false, stop: false }),
            cv: Condvar::new(),
        });
        let worker = shared.clone();
        let join = std::thread::Builder::new().name(THREAD_NAME.into()).spawn(move || {
            let mut sent: Option<Frontlight> = None;
            let mut powerd_drives = false;
            loop {
                let next = {
                    let mut state = worker.state.lock().unwrap_or_else(PoisonError::into_inner);
                    loop {
                        if state.reset {
                            state.reset = false;
                            sent = None;
                        }
                        if state.auto.is_some() || state.auto_level.is_some() || state.pending.is_some() {
                            break Some((state.auto.take(), state.auto_level.take(), state.pending.take()));
                        }
                        if state.stop {
                            break None;
                        }
                        state = worker.cv.wait(state).unwrap_or_else(PoisonError::into_inner);
                    }
                };
                let Some((auto, mut auto_level, value)) = next else { break };
                // Before an `flAuto` that goes off (its write reports the
                // level the light is left at), after one that goes on.
                if auto == Some(false)
                    && let Some(level) = auto_level.take()
                    && let Err(e) = set_prop("flIntensity", level)
                {
                    log::error!("{e:#}");
                }
                if let Some(on) = auto {
                    let written = set_prop("flAuto", on.into()).inspect_err(|e| log::error!("{e:#}"));
                    powerd_drives = on && written.is_ok();
                    // powerd moved the light meanwhile, or is about to.
                    sent = None;
                }
                if let Some(level) = auto_level
                    && let Err(e) = set_prop("flIntensity", level)
                {
                    log::error!("{e:#}");
                }
                let Some(value) = value else { continue };
                let (brightness, warmth) = Lights::changes(sent.take(), value);
                let mut ok = true;
                if let Some(b) = brightness.filter(|_| !powerd_drives)
                    && let Err(e) = set_prop("flIntensity", b)
                {
                    log::error!("{e:#}");
                    ok = false;
                }
                if ok
                    && let Some(w) = warmth
                    && let Err(e) = set_prop("currentAmberLevel", w)
                {
                    log::error!("{e:#}");
                    ok = false;
                }
                if ok {
                    sent = Some(value);
                }
            }
        })?;
        Ok(Self { lights, shared, join: Some(join) })
    }

    /// Queues a frontlight level, replacing any unapplied pending value.
    pub fn set(&self, value: Frontlight) {
        let value = self.lights.clamp(value);
        let mut state = self.shared.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.pending = Some(value);
        self.shared.cv.notify_one();
    }

    /// Queues turning powerd's auto brightness on or off.
    pub fn set_auto(&self, on: bool) {
        let mut state = self.shared.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.auto = Some(on);
        self.shared.cv.notify_one();
    }

    /// Queues a brightness the user chose while powerd's auto brightness is on,
    /// replacing any unapplied one.
    pub fn set_auto_level(&self, level: u8) {
        let level = self.lights.clamp(Frontlight { brightness: level, warmth: None }).brightness;
        let mut state = self.shared.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.auto_level = Some(level);
        self.shared.cv.notify_one();
    }

    /// Drops any pending level and clears the last-sent cache (e.g. after wake,
    /// when powerd may have changed the light) so the next `set` sends both channels.
    pub fn reset(&self) {
        let mut state = self.shared.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.reset = true;
        state.pending = None;
        state.auto_level = None;
        self.shared.cv.notify_one();
    }
}

impl Drop for FrontlightWriter {
    fn drop(&mut self) {
        {
            let mut state = self.shared.state.lock().unwrap_or_else(PoisonError::into_inner);
            state.stop = true;
            self.shared.cv.notify_one();
        }
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::kindle_profiles::lookup;
    use std::sync::mpsc;

    fn pw6_lights() -> Lights {
        Lights::for_profile(lookup(0xC89))
    }

    fn light(brightness: u8, warmth: Option<u8>) -> Frontlight {
        Frontlight { brightness, warmth }
    }

    #[test]
    fn coalesces_pending_values_and_sends_only_changed_channels() {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let recorded = calls.clone();
        let (entered_tx, entered_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        let mut first = true;

        let writer = FrontlightWriter::start(pw6_lights(), move |name, value| {
            assert_eq!(std::thread::current().name(), Some(THREAD_NAME));
            recorded.lock().unwrap().push((name, value));
            if first {
                first = false;
                entered_tx.send(()).unwrap();
                release_rx.recv().unwrap();
            }
            Ok(())
        })
        .unwrap();

        writer.set(light(10, Some(4)));
        entered_rx.recv().unwrap();

        // While the first write is blocked, intermediate slider steps collapse
        // to the newest value (clamped to the model's 0..=24 range).
        writer.set(light(12, Some(4)));
        writer.set(light(15, Some(4)));
        writer.set(light(30, Some(4)));

        release_tx.send(()).unwrap();
        drop(writer);

        assert_eq!(*calls.lock().unwrap(), vec![("flIntensity", 10), ("currentAmberLevel", 4), ("flIntensity", 24)]);
    }

    #[test]
    fn failed_write_clears_sent_cache_for_next_update() {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let recorded = calls.clone();
        let (done_tx, done_rx) = mpsc::channel();
        let mut attempt = 0usize;

        let writer = FrontlightWriter::start(pw6_lights(), move |name, value| {
            recorded.lock().unwrap().push((name, value));
            attempt += 1;
            match attempt {
                // First attempt: flIntensity fails, so warmth is skipped.
                1 => {
                    done_tx.send(()).unwrap();
                    anyhow::bail!("simulated flIntensity failure")
                }
                // Second attempt: flIntensity succeeds, warmth fails.
                3 => {
                    done_tx.send(()).unwrap();
                    anyhow::bail!("simulated currentAmberLevel failure")
                }
                _ => Ok(()),
            }
        })
        .unwrap();

        writer.set(light(10, Some(4)));
        done_rx.recv().unwrap();

        writer.set(light(10, Some(4)));
        done_rx.recv().unwrap();

        writer.set(light(10, Some(4)));
        drop(writer);

        assert_eq!(
            *calls.lock().unwrap(),
            vec![
                ("flIntensity", 10),
                ("flIntensity", 10),
                ("currentAmberLevel", 4),
                ("flIntensity", 10),
                ("currentAmberLevel", 4),
            ]
        );
    }

    #[test]
    fn reset_drops_pending_and_resends_both_channels() {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let recorded = calls.clone();
        let (entered_tx, entered_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        let (warmth_tx, warmth_rx) = mpsc::channel();
        let mut call_num = 0usize;

        let writer = FrontlightWriter::start(pw6_lights(), move |name, value| {
            recorded.lock().unwrap().push((name, value));
            call_num += 1;
            if call_num == 1 {
                entered_tx.send(()).unwrap();
                release_rx.recv().unwrap();
            } else if call_num == 2 {
                warmth_tx.send(()).unwrap();
            }
            Ok(())
        })
        .unwrap();

        writer.set(light(10, Some(4)));
        entered_rx.recv().unwrap();

        // Queued before wake, then dropped by reset().
        writer.set(light(15, Some(6)));
        writer.reset();

        release_tx.send(()).unwrap();
        warmth_rx.recv().unwrap();

        // Same value as before reset must resend both channels.
        writer.set(light(10, Some(4)));
        drop(writer);

        assert_eq!(
            *calls.lock().unwrap(),
            vec![("flIntensity", 10), ("currentAmberLevel", 4), ("flIntensity", 10), ("currentAmberLevel", 4),]
        );
    }

    #[test]
    fn powerds_auto_brightness_owns_the_brightness_while_on() {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let recorded = calls.clone();
        let (done_tx, done_rx) = mpsc::channel();
        let (go_tx, go_rx) = mpsc::channel();
        let writer = FrontlightWriter::start(pw6_lights(), move |name, value| {
            recorded.lock().unwrap().push((name, value));
            done_tx.send(()).unwrap();
            go_rx.recv().unwrap();
            Ok(())
        })
        .unwrap();
        // Waits for the write under way, queues `next` behind it, lets it end.
        let step = |next: &dyn Fn()| {
            done_rx.recv_timeout(std::time::Duration::from_secs(5)).unwrap();
            next();
            go_tx.send(()).unwrap();
        };

        writer.set_auto(true);
        // A warmth change carries the app's brightness, after a wake too.
        step(&|| {
            writer.reset();
            writer.set(light(10, Some(6)));
        });
        // A drag leaves it on and writes its level.
        step(&|| {
            writer.set_auto_level(15);
            writer.set(light(15, Some(6)));
        });
        // Turned off just after another drag, powerd has that level first.
        step(&|| {
            writer.set_auto_level(16);
            writer.set_auto(false);
        });
        step(&|| {});
        step(&|| writer.set_auto(true));
        // The light switched by its label turns it off: flAuto first, then
        // the level. The reset at sleep keeps the flAuto write.
        step(&|| {
            writer.set_auto(false);
            writer.reset();
            writer.set(light(10, None));
        });
        step(&|| {});
        step(&|| {});
        drop(writer);
        assert_eq!(
            *calls.lock().unwrap(),
            vec![
                ("flAuto", 1),
                ("currentAmberLevel", 6),
                ("flIntensity", 15),
                ("flIntensity", 16),
                ("flAuto", 0),
                ("flAuto", 1),
                ("flAuto", 0),
                ("flIntensity", 10)
            ]
        );
    }

    #[test]
    fn drop_without_writes_exits_cleanly() {
        let writer = FrontlightWriter::start(pw6_lights(), |_, _| Ok(())).unwrap();
        drop(writer);
    }
}
