//! The update check: when one is due, the worker thread and the wait after
//! a wake.

use super::*;

/// Downloads and verifies the manifest: the signature is checked over the
/// raw bytes before anything parses them. `cancelled` is asked between the
/// two files; when it says yes, the error is for the caller to replace.
/// Returns the manifest with the bytes and signature it was verified from,
/// which a download keeps with its staged update.
pub fn fetch_release(
    source: &Source,
    timeouts: Timeouts,
    cancelled: &dyn Fn() -> bool,
) -> Result<(Manifest, Vec<u8>, String), CheckError> {
    let client = Client::new(timeouts.connect, timeouts.total, source.https_only());
    let manifest = client.get(&source.url, MAX_MANIFEST_BYTES as u64)?;
    if cancelled() {
        return Err(CheckError::Fetch(FetchError::Other("cancelled".into())));
    }
    let signature = client.get(&source.signature_url(), MAX_SIGNATURE_BYTES as u64)?;
    let signature =
        String::from_utf8(signature).map_err(|_| CheckError::Release(verso_update::Error::BadSignatureFile))?;
    let keys: Vec<&str> = source.keys.iter().map(String::as_str).collect();
    let verified = verso_update::verify_manifest(&manifest, &signature, &keys, crate::platform::release_platform())
        .map_err(CheckError::Release)?;
    Ok((verified, manifest, signature))
}

impl Updates {
    /// "Check for updates" in Settings: checks now, in the background.
    pub fn check_now(self: &Arc<Self>, waker: &Waker) {
        if self.begin(true) {
            self.spawn(waker, false);
        }
    }

    /// At startup, once the first frame is on screen: checks in the
    /// background if one is due (see `check::auto_check_due`), this isn't
    /// a development install and Wi-Fi is already connected. In Automatic
    /// Wi-Fi mode a daily check turns Wi-Fi on for itself, unless the
    /// battery is low (`battery`: the platform's reading). Quiet on
    /// failure; the error shows in Settings.
    pub fn check_on_start(self: &Arc<Self>, waker: &Waker, battery: Option<Battery>) {
        let daily = self.may_turn_on(battery);
        if self.begin(false) {
            self.spawn(waker, daily);
        }
    }

    /// Wi-Fi joined a network for something else (Automatic mode): checks
    /// over it if one is due.
    pub fn check_on_connect(self: &Arc<Self>, waker: &Waker) {
        if self.begin(false) {
            self.spawn(waker, false);
        }
    }

    /// Whether an automatic check may turn Wi-Fi on: Automatic Wi-Fi mode,
    /// and the battery charging or at [`download::MIN_BATTERY`] (unknown
    /// counts as enough, like downloads).
    pub(super) fn may_turn_on(&self, battery: Option<Battery>) -> bool {
        let charged = battery.is_none_or(|b| b.charging || b.percent >= download::MIN_BATTERY);
        charged && self.auto_wifi().is_some()
    }

    /// After the Kindle wakes: like `check_on_start`, but a due check waits
    /// a while for Wi-Fi to reconnect. Waking again restarts that wait. In
    /// Automatic Wi-Fi mode the sleep turned Wi-Fi off, so there's nothing to
    /// wait for: the same as `check_on_start`.
    pub fn check_on_wake(self: &Arc<Self>, waker: &Waker, battery: Option<Battery>) {
        if self.auto_wifi().is_some() {
            return self.check_on_start(waker, battery);
        }
        if !self.begin_wake() {
            return;
        }
        let this = self.clone();
        let waker = waker.clone();
        let spawned = std::thread::Builder::new().name("update-wake".into()).spawn(move || this.run_after_wake(&waker));
        if let Err(e) = spawned {
            log::error!("starting the update check after a wake: {e}");
            self.inner.lock_unpoisoned().wake_until = None;
        }
    }

    /// Starts or restarts the wait; true when a thread should start.
    pub(super) fn begin_wake(&self) -> bool {
        let until = Instant::now() + self.timeouts.wake_window;
        let mut inner = self.inner.lock_unpoisoned();
        inner.wake_until.replace(until).is_none()
    }

    /// The job of the thread `check_on_wake` starts. It isn't the worker
    /// while it waits, so Settings can check and downloads can start.
    pub(super) fn run_after_wake(&self, waker: &Waker) {
        loop {
            let now = (self.device.clock)();
            let until = {
                let mut inner = self.lock();
                let until = inner.wake_until.filter(|until| Instant::now() < *until);
                if until.is_none() || !inner.auto_due(now) {
                    inner.wake_until = None;
                    return;
                }
                until
            };
            // Wait first: an address kept from before the sleep may be stale.
            std::thread::sleep(self.timeouts.wake_poll);
            match self.wifi_ready() {
                Ok(()) if self.begin(false) => {
                    self.run(until, false);
                    waker.wake();
                }
                Err(CheckError::WifiOff) => {
                    self.lock().wake_until = None;
                    return;
                }
                _ => {}
            }
        }
    }

    /// Records the request; true when a worker should start.
    pub(super) fn begin(&self, manual: bool) -> bool {
        let mut inner = self.inner.lock_unpoisoned();
        if inner.downloading {
            // The download fetches the release again anyway.
            return false;
        }
        if manual {
            inner.manual = true;
            inner.problem = None;
            // Shown at once, before the worker has even started.
            inner.checking = true;
            self.bump();
        }
        !std::mem::replace(&mut inner.running, true)
    }

    fn spawn(self: &Arc<Self>, waker: &Waker, daily: bool) {
        let this = self.clone();
        let waker = waker.clone();
        let spawned = std::thread::Builder::new().name("update-check".into()).spawn(move || {
            this.run(None, daily);
            waker.wake();
        });
        if let Err(e) = spawned {
            log::error!("starting the update check: {e}");
            let mut inner = self.inner.lock_unpoisoned();
            (inner.running, inner.manual, inner.checking) = (false, false, false);
            self.bump();
        }
    }

    /// The worker's job. Returns whether a check actually ran. Every exit
    /// bumps `revision` and wakes the loop, so a waiting update download can
    /// start even when an automatic check was not due. Until `retry_until`
    /// an automatic check that got no answer isn't recorded, so the caller
    /// can try again. `daily`: an automatic check may turn Wi-Fi on if the
    /// daily one is due (see `may_turn_on`).
    pub(super) fn run(&self, retry_until: Option<Instant>, daily: bool) -> bool {
        let now = (self.device.clock)();
        let reach = {
            let mut inner = self.lock_read();
            // Checking from the default state would offer skipped versions
            // and drop the replay guard; an automatic check isn't due anyway
            // (`auto_due` reads an unknown install as a development one).
            if inner.unread() {
                inner.problem = inner.manual.then_some(CheckError::Unread);
                (inner.running, inner.manual, inner.checking) = (false, false, false);
                self.bump();
                log::info!("update check: skipped, its files couldn't be read");
                return false;
            }
            if !inner.manual && !inner.auto_due(now) {
                inner.running = false;
                self.bump();
                log::debug!("update check: not due");
                return false;
            }
            if inner.manual {
                Reach::TurnOn
            } else if daily && inner.daily_due(now) {
                // Saved first: a sleep or a crash while waiting counts too.
                inner.state.woke_wifi = Some(now);
                self.save(inner);
                Reach::TurnOn
            } else {
                Reach::Connected
            }
        };
        let started = Instant::now();
        // Kept until the check is done.
        let mut hold = self.reach(reach, "an update check", &|| false);
        let mut manual = self.inner.lock_unpoisoned().manual;
        // Settings asked meanwhile: that check turns Wi-Fi on.
        if manual && reach == Reach::Connected && hold.as_ref().is_err_and(CheckError::before_network) {
            hold = self.reach(Reach::TurnOn, "an update check", &|| false);
        }
        let result = hold.as_ref().map(|_| ()).map_err(Clone::clone);
        let result = result.and_then(|()| {
            if !manual {
                let mut inner = self.inner.lock_unpoisoned();
                inner.checking = true;
                self.bump();
            }
            let (manifest, ..) = fetch_release(&self.source, self.timeouts, &|| false)?;
            let inner = self.lock();
            let installed = inner.installed.as_ref().and_then(Option::as_ref);
            let outcome = check::evaluate(&manifest, installed, &self.app, inner.state.newest_seen.as_ref())
                .map_err(CheckError::Refused)?;
            Ok((manifest, outcome))
        });
        let mut inner = self.lock();
        manual |= inner.manual;
        let current = inner.installed.as_ref().and_then(Option::as_ref).map_or(&self.app, |i| &i.version).clone();
        let save = match result {
            Err(e)
                if e.before_network()
                    || !manual
                        && e.no_answer()
                        && retry_until.is_some_and(|t| Instant::now() + self.timeouts.wake_poll < t) =>
            {
                log::info!("update check: skipped, {e:?}");
                // Only someone who asked hears about Wi-Fi.
                inner.problem = manual.then_some(e);
                false
            }
            Err(e) => {
                log::warn!("update check failed after {:?}: {e:?}", started.elapsed());
                inner.state.record_failure(e.failure().code(), now);
                true
            }
            Ok((manifest, outcome)) => {
                log::info!(
                    "update check: release {}, installed {current}: {outcome:?} in {:?}",
                    manifest.version,
                    started.elapsed()
                );
                inner.state.record_success(&manifest, outcome, &current, now);
                true
            }
        };
        (inner.running, inner.manual, inner.checking) = (false, false, false);
        self.bump();
        if save {
            self.save(inner);
        }
        true
    }
}
