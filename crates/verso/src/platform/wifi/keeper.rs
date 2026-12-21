//! The one owner of Wi-Fi switches. Anything that needs the network takes a
//! `Hold`; screens read `Status` and never wait.
//!
//! In Automatic mode (`Settings::wifi_auto`) the first hold turns Wi-Fi on.
//! Once the last one is dropped, a `GRACE` starts; Wi-Fi goes off at its end
//! unless a hold came back. The manual switch (the drawer tile, Settings) is
//! a hold of its own until `sleep`, which also turns Wi-Fi off at once: holds
//! taken before a sleep no longer count, so nothing brings Wi-Fi back after
//! the wake until a new hold. Where the radio says so (`off_in_sleep`, the
//! Kobo), `sleep` turns Wi-Fi off with Automatic mode off too. With Automatic mode off, `set_manual` switches
//! straight through, and a hold turns Wi-Fi on only when it was off, and
//! back off without a grace once the last hold is dropped (Wi-Fi transfer).
//! `keep` holds for what runs until stopped (the SSH server), taken again
//! after a sleep; `start_grace` at startup lets Wi-Fi left on go off; and
//! `take_joined` tells when Wi-Fi joined a network for a hold, so a due
//! update check can run on it.
//!
//! Before its first switch in Automatic mode, the keeper writes the launch
//! state to the restore marker (`with_restore_marker`, unless one is there
//! from an earlier run in this launcher session); the launcher puts Wi-Fi
//! back from it on exit or a crash. Turning Automatic mode off removes it:
//! Wi-Fi is the reader's from then on.
//!
//! Switches run one at a time on `verso-wifi`, so the UI thread never waits
//! on `lipc`. Turning Wi-Fi off is airplane mode, which takes Bluetooth with
//! it: bringing Bluetooth back can take 30 s, so it runs on `verso-wifi-bt`
//! and a hold taken meanwhile turns Wi-Fi on at once. Bluetooth reads as off
//! while it comes back, so an off during a restore owes another restore,
//! sent after that off. While something wants the network and it isn't
//! connected yet, the link is read every `LINK_POLL`, and every `WAIT_POLL`
//! while a thread waits for it (`Hold::wait_connected`).

use crate::lock::MutexExt;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use anyhow::Result;

use super::Link;
use crate::platform::{NetError, Waker};

/// How long Wi-Fi stays on after the last hold is dropped, so a second
/// lookup doesn't wait for a reconnect.
pub const GRACE: Duration = Duration::from_secs(90);
/// How often the link is read while Wi-Fi is held but not connected. With no
/// network in range that can last until the sleep (the manual switch, the SSH
/// server), so it stays slow for the battery.
pub(super) const LINK_POLL: Duration = Duration::from_millis(500);
/// How often it's read while a thread waits for the connection, so a lookup
/// notices the address soon after it comes. Those waits all time out.
pub(super) const WAIT_POLL: Duration = Duration::from_millis(100);
/// How often Wi-Fi is read again after a reading failed, while a switch
/// waits on knowing it.
const READ_RETRY: Duration = Duration::from_secs(5);
/// How long leaving Verso waits for a Bluetooth restore to ask for Bluetooth,
/// which waits for it to go down first (about a second after the off). Once
/// asked, it comes back without Verso.
const RESTORE_ON_EXIT: Duration = Duration::from_secs(12);
/// How long a feature waits for Wi-Fi to join a network (`Hold::wait_connected`).
/// Joining took 5–9 s on the PW6.
pub const CONNECT_WAIT: Duration = Duration::from_secs(45);
/// How long after joining `wait_connected` waits for the default route to
/// follow the address: a request sent between the two fails with "network
/// unreachable". On the PW6 after a wake the route came more than 3 s after
/// the address. A network without a gateway never gets one, so past this
/// window the wait ends at once.
pub(super) const ROUTE_WAIT: Duration = Duration::from_secs(15);
const ROUTE_POLL: Duration = Duration::from_millis(100);

/// What the keeper switches: the device (`DeviceRadio`), or a fake in tests.
pub trait Radio: Send + Sync {
    fn link(&self) -> Result<Link>;
    /// Traffic can leave the local network: there's a default route.
    fn has_default_route(&self) -> bool {
        true
    }
    /// Bluetooth is on and not on its way off, so an off has to bring it back.
    fn bluetooth_staying_on(&self) -> bool;
    /// Wi-Fi alone; Bluetooth comes back through `restore_bluetooth`.
    fn set_wifi(&self, on: bool) -> Result<()>;
    /// Turns Bluetooth back on after an off. Can take tens of seconds;
    /// `asked` is called once the switch on was sent.
    fn restore_bluetooth(&self, asked: &dyn Fn());
    /// Wi-Fi must be off in sleep whatever the mode (a Kobo, where nothing
    /// else turns it off before the suspend), not only in Automatic mode.
    fn off_in_sleep(&self) -> bool {
        false
    }
    /// Airplane mode's switch (`wirelessEnable`) and Wi-Fi's (`wifid enable`),
    /// for the restore marker.
    fn switches(&self) -> Result<(bool, bool)> {
        let on = self.link()? != Link::Off;
        Ok((on, on))
    }
}

/// Wi-Fi as screens show it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// Off, with Automatic mode off.
    Off,
    /// Off in Automatic mode, until something needs it.
    Auto,
    /// On, or about to be, without a network yet.
    Connecting,
    /// Joined a network.
    On,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Status {
    /// None until the first reading, or when Wi-Fi couldn't be read.
    pub state: Option<State>,
    /// A switch on (true) or off is running or about to.
    pub pending: Option<bool>,
    /// The manual hold (Automatic mode only).
    pub manual: bool,
    pub auto: bool,
    /// The first reading is on its way.
    pub reading: bool,
}

impl Status {
    /// Whether Wi-Fi is on (or turning on for a hold).
    pub fn enabled(&self) -> Option<bool> {
        self.state.map(|s| matches!(s, State::Connecting | State::On))
    }
}

/// Why a wait for Wi-Fi ended without it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wait {
    /// Turning Wi-Fi on failed.
    Failed,
    TimedOut,
}

/// A reading: whether Wi-Fi is on, and its link.
type Reading = (Option<bool>, Option<Link>);

/// The keeper's decisions, without threads or a clock of its own: every
/// call gets the time.
pub(super) struct Core {
    auto: bool,
    /// The `epoch` each hold was taken in.
    holds: BTreeMap<u64, u64>,
    next_hold: u64,
    /// Counts sleeps in Automatic mode: holds from before the last one no
    /// longer keep Wi-Fi on.
    epoch: u64,
    /// Automatic mode: the manual hold.
    manual: bool,
    /// Automatic mode: the manual hold was dropped, so the off it causes is
    /// the reader's (and a failure is shown).
    manual_off: bool,
    /// Automatic mode off: a switch asked for, passed straight through.
    request: Option<bool>,
    /// Automatic mode off: holds turned Wi-Fi on, so it goes off after them.
    turned_on: bool,
    /// Manual mode: the last off nobody asked for failed, and the reader has
    /// been told once (cleared by the next off that works).
    off_failed: bool,
    wifi: Option<bool>,
    link: Option<Link>,
    /// When a reading first found the link connected; None while it isn't.
    connected_since: Option<Instant>,
    read_once: bool,
    last_read: Option<Instant>,
    /// A reading was asked for.
    refresh: bool,
    /// When the grace ends (or now, after a manual off or sleep).
    off_at: Option<Instant>,
    switching: Option<bool>,
    /// No switch on for the holds there are: one failed, or (Automatic mode
    /// off) the reader switched by hand since. A new hold clears it.
    blocked: bool,
    /// Counts failed switches on, so a hold sees one after it was taken.
    failed: u64,
    /// Bluetooth is on its way back after an off, and whether another
    /// restore is owed after it.
    restoring: bool,
    restore_owed: bool,
    /// The restore running hasn't asked for Bluetooth yet.
    restore_unasked: bool,
    /// Threads in `Hold::wait_*`: the link is read for them.
    pub(super) waiters: usize,
    /// Automatic mode: Wi-Fi joined a network for a hold, since `take_joined`.
    joined: bool,
    /// Failures of switches the reader asked for, to show as toasts.
    pub(super) errors: Vec<NetError>,
    /// Automatic mode was turned off: the restore marker goes.
    forget_launch_state: bool,
    /// `Radio::off_in_sleep`: a sleep turns Wi-Fi off with Automatic mode
    /// off too.
    pub(super) off_in_sleep: bool,
    quit: bool,
}

impl Core {
    pub(super) fn new(auto: bool) -> Self {
        Self {
            auto,
            holds: BTreeMap::new(),
            next_hold: 0,
            epoch: 0,
            manual: false,
            manual_off: false,
            request: None,
            turned_on: false,
            off_failed: false,
            wifi: None,
            link: None,
            connected_since: None,
            read_once: false,
            last_read: None,
            refresh: true,
            off_at: None,
            switching: None,
            blocked: false,
            failed: 0,
            restoring: false,
            restore_unasked: false,
            restore_owed: false,
            waiters: 0,
            joined: false,
            errors: Vec::new(),
            forget_launch_state: false,
            off_in_sleep: false,
            quit: false,
        }
    }

    /// A hold taken since the last sleep.
    fn held(&self) -> bool {
        self.holds.values().any(|&epoch| epoch == self.epoch)
    }

    /// Automatic mode, and something holds Wi-Fi.
    fn wanted(&self) -> bool {
        self.auto && (self.manual || self.held())
    }

    fn connected(&self) -> bool {
        self.wifi == Some(true) && self.link == Some(Link::Connected)
    }

    /// The switch to run now, if any.
    pub(super) fn target(&self, now: Instant) -> Option<bool> {
        if self.switching.is_some() {
            return None;
        }
        if !self.auto {
            if let Some(on) = self.request {
                return Some(on);
            }
            return if self.held() {
                (self.wifi == Some(false) && !self.turned_on && !self.blocked).then_some(true)
            } else {
                // After a failed off, `off_at` is when to try again.
                (self.turned_on && self.off_at.is_none_or(|at| now >= at)).then_some(false)
            };
        }
        if self.wanted() {
            return (self.wifi == Some(false) && !self.blocked).then_some(true);
        }
        let due = self.off_at.is_some_and(|at| now >= at);
        (due && self.wifi == Some(true)).then_some(false)
    }

    /// Forgets an off that's due but has nothing to switch. Not while Wi-Fi
    /// isn't known (before the first reading, or after one failed): the off
    /// waits for a reading.
    pub(super) fn tidy(&mut self, now: Instant) {
        if self.off_at.is_some_and(|at| now >= at) && self.wifi == Some(false) {
            self.off_at = None;
        }
    }

    /// Starts the switch `target` gave. True when a failure is the reader's to see.
    pub(super) fn begin(&mut self, on: bool) -> bool {
        self.switching = Some(on);
        self.off_at = None;
        if self.auto {
            (on && self.manual) || (!on && std::mem::take(&mut self.manual_off))
        } else {
            let asked = self.request.take().is_some();
            self.turned_on = on && !asked;
            asked
        }
    }

    pub(super) fn finish(&mut self, on: bool, result: &Result<()>, reading: Reading, asked: bool, now: Instant) {
        self.switching = None;
        self.apply(reading, now);
        if result.is_ok() && !on {
            self.off_failed = false;
        }
        if result.is_err() {
            if on {
                self.blocked = true;
                self.failed += 1;
                // The reader's switch shows off again, so a tap tries again
                // instead of turning the manual hold off.
                if self.auto && asked {
                    self.manual = false;
                }
            } else if self.auto && !self.wanted() {
                // `begin` forgot the off: try again after a grace.
                self.off_at = Some(now + GRACE);
            } else if !self.auto && !asked {
                // The off after the last hold: Wi-Fi is still on, so try again
                // after a grace, and say so once.
                self.turned_on = true;
                self.off_at = Some(now + GRACE);
                if !std::mem::replace(&mut self.off_failed, true) {
                    self.errors.push(NetError::WifiOff);
                }
            }
            if asked {
                self.errors.push(if on { NetError::WifiOn } else { NetError::WifiOff });
            }
        }
    }

    pub(super) fn apply(&mut self, (wifi, link): Reading, now: Instant) {
        let was = self.connected();
        (self.wifi, self.link) = (wifi, link);
        self.joined |= !was && self.connected() && self.wanted();
        self.connected_since = match (was, self.connected()) {
            (_, false) => None,
            (false, true) => Some(now),
            (true, true) => self.connected_since.or(Some(now)),
        };
        self.read_once = true;
        self.last_read = Some(now);
    }

    pub(super) fn hold(&mut self) -> u64 {
        self.next_hold += 1;
        self.holds.insert(self.next_hold, self.epoch);
        self.blocked = false;
        self.off_at = None;
        self.next_hold
    }

    /// The hold still counts: it was taken since the last sleep.
    fn current(&self, id: u64) -> bool {
        self.holds.get(&id) == Some(&self.epoch)
    }

    /// At startup in Automatic mode: Wi-Fi left on goes off after a grace,
    /// unless something holds it by then.
    pub(super) fn start_grace(&mut self, now: Instant) {
        if self.auto && !self.manual && !self.held() && self.off_at.is_none() {
            self.off_at = Some(now + GRACE);
        }
    }

    pub(super) fn take_joined(&mut self) -> bool {
        std::mem::take(&mut self.joined)
    }

    /// Whether the hold still counted (`current`) when it was released.
    pub(super) fn release(&mut self, id: u64, now: Instant) -> bool {
        let current = self.current(id);
        self.holds.remove(&id);
        if self.auto && !self.held() && !self.manual {
            self.off_at = Some(now + GRACE);
        }
        current
    }

    pub(super) fn set_manual(&mut self, on: bool, now: Instant) {
        if !self.auto {
            self.request = Some(on);
            self.blocked = true;
            return;
        }
        self.blocked = false;
        self.manual = on;
        self.manual_off = !on && !self.held();
        self.off_at = self.manual_off.then_some(now);
    }

    pub(super) fn sleep(&mut self, now: Instant) {
        if !self.auto {
            if self.off_in_sleep {
                // As the reader's switch would, so holds from before the
                // sleep don't turn it back on.
                self.epoch += 1;
                self.turned_on = false;
                if self.wifi != Some(false) {
                    self.request = Some(false);
                }
            }
            return;
        }
        self.manual = false;
        self.epoch += 1;
        self.off_at = Some(now);
    }

    pub(super) fn set_auto(&mut self, auto: bool, now: Instant) {
        if auto == self.auto {
            return;
        }
        self.auto = auto;
        self.forget_launch_state = !auto;
        (self.manual, self.manual_off, self.request, self.turned_on) = (false, false, None, false);
        self.off_at = (auto && !self.held()).then_some(now + GRACE);
    }

    pub(super) fn status(&self, now: Instant) -> Status {
        let shown = |on: bool| match (on, self.connected()) {
            (true, true) => State::On,
            (true, false) => State::Connecting,
            (false, _) if self.auto => State::Auto,
            (false, _) => State::Off,
        };
        let state = if self.wanted() && !self.blocked { Some(shown(true)) } else { self.wifi.map(shown) };
        Status {
            state,
            pending: self.switching.or_else(|| self.target(now)),
            manual: self.auto && self.manual,
            auto: self.auto,
            reading: !self.read_once,
        }
    }

    /// Something wants a connection that hasn't come yet.
    fn polling(&self) -> bool {
        self.wifi == Some(true)
            && self.link != Some(Link::Connected)
            && (self.wanted() || self.held() || self.waiters > 0)
    }

    /// A reading failed, and a switch on or off waits on knowing Wi-Fi.
    fn unknown(&self) -> bool {
        self.read_once
            && self.wifi.is_none()
            && (self.wanted() || self.held() || self.waiters > 0 || self.off_at.is_some())
    }

    /// How often Wi-Fi is read by itself now, if at all.
    fn read_every(&self) -> Option<Duration> {
        if self.polling() {
            Some(if self.waiters > 0 { WAIT_POLL } else { LINK_POLL })
        } else {
            self.unknown().then_some(READ_RETRY)
        }
    }

    pub(super) fn poll_due(&self, now: Instant) -> bool {
        self.read_every().is_some_and(|every| self.last_read.is_none_or(|at| now >= at + every))
    }

    /// When the thread has something to do next by itself. An off waits for
    /// a reading while Wi-Fi isn't known.
    fn deadline(&self) -> Option<Instant> {
        let poll = self.read_every().map(|every| self.last_read.map_or(Instant::now(), |at| at + every));
        let off = self.off_at.filter(|_| self.wifi.is_some());
        [off, poll].into_iter().flatten().min()
    }

    #[cfg(test)]
    fn idle(&self, now: Instant) -> bool {
        self.switching.is_none() && self.target(now).is_none() && !self.restoring
    }
}

struct Shared {
    core: Mutex<Core>,
    /// Signalled on every change, for the thread and for waiting holds.
    changed: Condvar,
    radio: Arc<dyn Radio>,
    waker: Mutex<Option<Waker>>,
    /// Where the launch state goes for the launcher (`with_restore_marker`).
    marker: Option<PathBuf>,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Core> {
        self.core.lock_unpoisoned()
    }

    /// Tells the thread, waiting holds and the UI that something changed.
    fn wake(&self) {
        self.changed.notify_all();
        let waker = self.waker.lock_unpoisoned().clone();
        if let Some(waker) = waker {
            waker.wake();
        }
    }
}

/// Owns Wi-Fi switching; one per process, in `Store` (`Store::wifi`). Its
/// thread starts with the first call that asks for anything.
pub struct Keeper {
    shared: Arc<Shared>,
    /// False under a launcher too old for Automatic mode (`without_auto`).
    auto_available: bool,
    thread: Mutex<Option<JoinHandle<()>>>,
    /// Holds for things that run until stopped (`keep`), by reason.
    kept: Mutex<BTreeMap<&'static str, Hold>>,
}

impl Keeper {
    pub fn new(radio: Arc<dyn Radio>, auto: bool) -> Self {
        let mut core = Core::new(auto);
        core.off_in_sleep = radio.off_in_sleep();
        let shared =
            Shared { core: Mutex::new(core), changed: Condvar::new(), radio, waker: Mutex::new(None), marker: None };
        Self {
            shared: Arc::new(shared),
            auto_available: true,
            thread: Mutex::new(None),
            kept: Mutex::new(BTreeMap::new()),
        }
    }

    /// Stays in manual mode whatever the setting says (see
    /// [`super::auto_available`]). Before anything else is asked of it.
    pub fn without_auto(mut self) -> Self {
        Arc::get_mut(&mut self.shared).expect("the keeper hasn't started").core.get_mut().unwrap().auto = false;
        self.auto_available = false;
        self
    }

    /// Whether Automatic mode can be switched on.
    pub fn auto_available(&self) -> bool {
        self.auto_available
    }

    /// Notes the launch state at `path` before the first switch in Automatic
    /// mode, for the launcher's restore (dist/kindle/verso/verso.sh has the
    /// same name). Before anything else is asked of the keeper.
    pub fn with_restore_marker(mut self, path: PathBuf) -> Self {
        Arc::get_mut(&mut self.shared).expect("the keeper hasn't started").marker = Some(path);
        self
    }

    /// Wakes the UI whenever the status changes.
    pub fn set_waker(&self, waker: Waker) {
        *self.shared.waker.lock_unpoisoned() = Some(waker);
    }

    pub fn status(&self) -> Status {
        self.shared.lock().status(Instant::now())
    }

    pub fn auto(&self) -> bool {
        self.shared.lock().auto
    }

    /// Reads Wi-Fi again in the background.
    pub fn refresh(&self) {
        self.change(|core, _| core.refresh = true);
    }

    /// Holds Wi-Fi on until the hold is dropped. `reason` is for the log.
    pub fn hold(&self, reason: &'static str) -> Hold {
        log::info!("Wi-Fi: held for {reason}");
        let (id, failed) = self.change(|core, _| (core.hold(), core.failed));
        Hold { shared: self.shared.clone(), id, failed, reason }
    }

    /// Holds Wi-Fi for `reason` while `on`, in Automatic mode only: for
    /// what runs until it's stopped, like the SSH server. A hold from before
    /// a sleep is taken again, so Wi-Fi comes back on for it.
    pub fn keep(&self, reason: &'static str, on: bool) {
        let mut kept = self.kept.lock_unpoisoned();
        if !on || !self.auto() {
            kept.remove(reason);
            return;
        }
        if kept.get(reason).is_some_and(|hold| self.shared.lock().current(hold.id)) {
            return;
        }
        // The new one first, so dropping the old one starts no grace.
        let hold = self.hold(reason);
        kept.insert(reason, hold);
    }

    /// At startup: in Automatic mode, Wi-Fi that's on goes off after the
    /// grace unless something holds it by then.
    pub fn start_grace(&self) {
        self.change(|core, now| core.start_grace(now));
    }

    /// Whether Wi-Fi joined a network for a hold (Automatic mode) since the
    /// last call, so a due update check can run on it.
    pub fn take_joined(&self) -> bool {
        self.shared.lock().take_joined()
    }

    /// Something holds Wi-Fi now.
    #[cfg(test)]
    pub fn held(&self) -> bool {
        self.shared.lock().held()
    }

    /// Moves the moment Wi-Fi joined `ago` into the past. On a machine up
    /// for less than `ago` there is no such moment: None ends the route
    /// wait just the same.
    #[cfg(test)]
    pub fn joined_ago(&self, ago: Duration) {
        let mut core = self.shared.lock();
        core.connected_since = core.connected_since.and_then(|at| at.checked_sub(ago));
    }

    /// The reader's switch: the manual hold in Automatic mode, otherwise
    /// straight through.
    pub fn set_manual(&self, on: bool) {
        log::info!("Wi-Fi: turned {} by hand", if on { "on" } else { "off" });
        self.change(|core, now| core.set_manual(on, now));
    }

    /// The device is going to sleep: in Automatic mode (and on a Kobo in
    /// any mode), Wi-Fi goes off now, and only holds taken after this keep
    /// it on again.
    pub fn sleep(&self) {
        self.change(|core, now| core.sleep(now));
    }

    /// Turns Automatic mode on or off; Wi-Fi as it is becomes the reader's.
    pub fn set_auto(&self, auto: bool) {
        let auto = auto && self.auto_available;
        log::info!("Wi-Fi: Automatic mode {}", if auto { "on" } else { "off" });
        self.change(|core, now| core.set_auto(auto, now));
    }

    /// Failures of switches the reader asked for, since the last call.
    pub fn take_errors(&self) -> Vec<NetError> {
        std::mem::take(&mut self.shared.lock().errors)
    }

    /// Waits until no switch runs or is due now and Bluetooth is back. True
    /// if that happened within `timeout`.
    #[cfg(test)]
    pub fn wait_idle(&self, timeout: Duration) -> bool {
        self.wait_until(timeout, Core::idle)
    }

    fn wait_until(&self, timeout: Duration, done: impl Fn(&Core, Instant) -> bool) -> bool {
        let deadline = Instant::now() + timeout;
        let mut core = self.shared.lock();
        loop {
            let now = Instant::now();
            if done(&core, now) {
                return true;
            }
            if now >= deadline {
                return false;
            }
            core = self.shared.changed.wait_timeout(core, deadline - now).unwrap_or_else(|e| e.into_inner()).0;
        }
    }

    /// Lets a switch that's running or due finish, then stops the thread.
    /// Waits for a Bluetooth restore to ask for Bluetooth, not for it to be back.
    pub fn shutdown(&self) {
        self.shared.lock().quit = true;
        self.shared.changed.notify_all();
        if let Some(thread) = self.thread.lock_unpoisoned().take() {
            let _ = thread.join();
        }
        let asked = |core: &Core, _| !core.restoring || (!core.restore_owed && !core.restore_unasked);
        if !self.wait_until(RESTORE_ON_EXIT, asked) {
            log::warn!("Wi-Fi: leaving before Bluetooth was asked back on");
        }
    }

    fn change<T>(&self, f: impl FnOnce(&mut Core, Instant) -> T) -> T {
        let value = f(&mut self.shared.lock(), Instant::now());
        self.start();
        self.shared.wake();
        value
    }

    fn start(&self) {
        let mut thread = self.thread.lock_unpoisoned();
        if thread.is_some() || self.shared.lock().quit {
            return;
        }
        let shared = self.shared.clone();
        match std::thread::Builder::new().name("verso-wifi".into()).spawn(move || run(shared)) {
            Ok(join) => *thread = Some(join),
            Err(e) => log::error!("starting the Wi-Fi thread: {e:#}"),
        }
    }
}

impl Drop for Keeper {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Keeps Wi-Fi on (in Automatic mode) while it lives.
pub struct Hold {
    shared: Arc<Shared>,
    id: u64,
    /// `Core::failed` when the hold was taken.
    failed: u64,
    reason: &'static str,
}

impl Hold {
    /// Blocks until Wi-Fi is on. Off the UI thread only.
    pub fn wait_enabled(&self, timeout: Duration) -> Result<(), Wait> {
        self.wait(timeout, |core| core.wifi == Some(true))
    }

    /// Blocks until Wi-Fi has joined a network and, if the network has one,
    /// its default route is there: up to [`ROUTE_WAIT`] after joining, then
    /// it counts as a network without a gateway. `TimedOut` when `timeout`
    /// ends first, so callers waiting in slices keep waiting. Off the UI
    /// thread only.
    pub fn wait_connected(&self, timeout: Duration) -> Result<(), Wait> {
        let deadline = Instant::now() + timeout;
        self.wait(timeout, Core::connected)?;
        loop {
            if self.shared.radio.has_default_route() {
                return Ok(());
            }
            let now = Instant::now();
            let joined = self.shared.lock().connected_since;
            if joined.is_none_or(|at| now >= at + ROUTE_WAIT) {
                return Ok(());
            }
            if now >= deadline {
                return Err(Wait::TimedOut);
            }
            std::thread::sleep(ROUTE_POLL.min(deadline - now));
        }
    }

    fn wait(&self, timeout: Duration, reached: impl Fn(&Core) -> bool) -> Result<(), Wait> {
        let deadline = Instant::now() + timeout;
        let mut core = self.shared.lock();
        core.waiters += 1;
        self.shared.changed.notify_all();
        let result = loop {
            if reached(&core) {
                break Ok(());
            }
            if core.failed != self.failed && core.switching.is_none() {
                break Err(Wait::Failed);
            }
            let now = Instant::now();
            if now >= deadline {
                break Err(Wait::TimedOut);
            }
            core = self.shared.changed.wait_timeout(core, deadline - now).unwrap_or_else(|e| e.into_inner()).0;
        };
        core.waiters -= 1;
        result
    }
}

impl Drop for Hold {
    fn drop(&mut self) {
        let current = self.shared.lock().release(self.id, Instant::now());
        // A hold from before a sleep no longer kept Wi-Fi on; `keep` drops
        // one right after taking its replacement, which isn't a release.
        if current {
            log::info!("Wi-Fi: {} let go", self.reason);
        } else {
            log::info!("Wi-Fi: dropped the hold for {} from before the sleep", self.reason);
        }
        self.shared.wake();
    }
}

fn read(radio: &dyn Radio) -> Reading {
    match radio.link() {
        Ok(Link::Off) => (Some(false), Some(Link::Off)),
        Ok(link) => (Some(true), Some(link)),
        Err(e) => {
            log::error!("Wi-Fi state: {e:#}");
            (None, None)
        }
    }
}

/// `verso-wifi`: readings and switches, one at a time.
fn run(shared: Arc<Shared>) {
    let mut core = shared.lock();
    loop {
        let now = Instant::now();
        core.tidy(now);
        if std::mem::take(&mut core.forget_launch_state) {
            drop(core);
            forget_launch_state(&shared);
            core = shared.lock();
            continue;
        }
        if core.quit && core.target(now).is_none() {
            return;
        }
        if !core.quit && (std::mem::take(&mut core.refresh) || core.poll_due(now)) {
            drop(core);
            let reading = read(&*shared.radio);
            core = shared.lock();
            let before = core.status(now);
            core.apply(reading, Instant::now());
            let changed = core.status(now) != before;
            drop(core);
            if changed {
                shared.wake();
            }
            core = shared.lock();
            continue;
        }
        if let Some(on) = core.target(now) {
            let asked = core.begin(on);
            let restoring = core.restoring;
            let auto = core.auto;
            drop(core);
            shared.wake();
            if auto {
                note_launch_state(&shared);
            }
            let word = if on { "on" } else { "off" };
            log::info!("Wi-Fi: turning {word}");
            // Bluetooth on its way back reads as off: that restore is owed again.
            let bluetooth = !on && (restoring || shared.radio.bluetooth_staying_on());
            let result = shared.radio.set_wifi(on);
            if let Err(e) = &result {
                log::error!("Wi-Fi: turning {word}: {e:#}");
            }
            let reading = read(&*shared.radio);
            core = shared.lock();
            core.finish(on, &result, reading, asked, Instant::now());
            // Owed only now, after the off: a restore sent before it would be undone.
            let spawn = bluetooth && !std::mem::replace(&mut core.restoring, true);
            core.restore_owed |= bluetooth;
            drop(core);
            if spawn {
                let restorer = shared.clone();
                if let Err(e) =
                    std::thread::Builder::new().name("verso-wifi-bt".into()).spawn(move || restore(&restorer))
                {
                    log::error!("starting the Bluetooth restore thread: {e:#}");
                    restore(&shared);
                }
            }
            shared.wake();
            core = shared.lock();
            continue;
        }
        core = match core.deadline() {
            Some(at) => {
                let wait = at.saturating_duration_since(now);
                shared.changed.wait_timeout(core, wait).unwrap_or_else(|e| e.into_inner()).0
            }
            None => shared.changed.wait(core).unwrap_or_else(|e| e.into_inner()),
        };
    }
}

/// Writes the launch state for the launcher, unless an earlier run in this
/// launcher session already did (Verso restarted for an update): one line,
/// `wirelessEnable` and `wifid enable` as 0 or 1.
fn note_launch_state(shared: &Shared) {
    let Some(path) = &shared.marker else { return };
    if path.exists() {
        return;
    }
    let (wireless, wifi) = match shared.radio.switches() {
        Ok(switches) => switches,
        Err(e) => {
            log::warn!("Wi-Fi: reading the launch state: {e:#}");
            return;
        }
    };
    let line = format!("{} {}\n", u8::from(wireless), u8::from(wifi));
    match std::fs::write(path, line) {
        Ok(()) => log::info!(
            "Wi-Fi: noted the launch state for the launcher (airplane mode {}, Wi-Fi {})",
            if wireless { "off" } else { "on" },
            if wifi { "on" } else { "off" }
        ),
        Err(e) => log::warn!("Wi-Fi: writing {}: {e}", path.display()),
    }
}

/// Automatic mode is off: Wi-Fi as it is now is the reader's to keep.
fn forget_launch_state(shared: &Shared) {
    let Some(path) = &shared.marker else { return };
    match std::fs::remove_file(path) {
        Ok(()) => log::info!("Wi-Fi: the launcher won't restore the launch state"),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => log::warn!("Wi-Fi: removing {}: {e}", path.display()),
    }
}

/// `verso-wifi-bt`: brings Bluetooth back for every off that owes it.
fn restore(shared: &Shared) {
    loop {
        {
            let mut core = shared.lock();
            if !std::mem::take(&mut core.restore_owed) {
                core.restoring = false;
                core.restore_unasked = false;
                drop(core);
                shared.wake();
                return;
            }
            core.restore_unasked = true;
        }
        log::info!("Wi-Fi: Bluetooth back on");
        shared.radio.restore_bluetooth(&|| {
            shared.lock().restore_unasked = false;
            shared.wake();
        });
    }
}
