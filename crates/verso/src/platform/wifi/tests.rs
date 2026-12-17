//! The keeper's rules against a fake clock (`Core`), and its threads
//! against a fake radio.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use super::keeper::{Core, GRACE, LINK_POLL, ROUTE_WAIT, WAIT_POLL};
use super::*;

/// A switch `target` asks for at `now`, run as if it worked.
fn step(core: &mut Core, now: Instant) -> Option<bool> {
    let on = core.target(now)?;
    let asked = core.begin(on);
    let link = if on { Link::Connected } else { Link::Off };
    core.finish(on, &Ok(()), (Some(on), Some(link)), asked, now);
    Some(on)
}

fn core(auto: bool, wifi: bool, now: Instant) -> Core {
    let mut core = Core::new(auto);
    core.apply((Some(wifi), Some(if wifi { Link::Connected } else { Link::Off })), now);
    core
}

#[test]
fn the_first_hold_turns_wifi_on_and_later_holds_dont_switch_again() {
    let t = Instant::now();
    let mut c = core(true, false, t);
    assert_eq!(c.status(t).state, Some(State::Auto));
    assert_eq!(step(&mut c, t), None, "nothing holds it");
    let first = c.hold();
    assert_eq!((c.status(t).state, c.status(t).pending), (Some(State::Connecting), Some(true)));
    assert_eq!(step(&mut c, t), Some(true));
    assert_eq!(c.status(t).state, Some(State::On));
    let second = c.hold();
    c.release(first, t);
    assert_eq!(step(&mut c, t + GRACE * 2), None, "the second hold keeps it on");
    c.release(second, t);
    assert_eq!(step(&mut c, t), None);
}

#[test]
fn wifi_goes_off_only_after_the_grace_with_no_holds_and_a_hold_cancels_it() {
    assert_eq!(GRACE, Duration::from_secs(90), "the Automatic Wi-Fi note says 90 seconds");
    let t = Instant::now();
    let mut c = core(true, false, t);
    let hold = c.hold();
    step(&mut c, t);
    c.release(hold, t);
    assert_eq!(step(&mut c, t + GRACE - Duration::from_secs(1)), None);
    // A hold within the grace: no switch, and no off after the grace either.
    let hold = c.hold();
    assert_eq!(step(&mut c, t + GRACE), None);
    // Its grace starts when it's dropped.
    let later = t + GRACE + Duration::from_secs(10);
    c.release(hold, later);
    assert_eq!(step(&mut c, later + GRACE - Duration::from_secs(1)), None);
    assert_eq!(c.status(later + GRACE).pending, Some(false));
    assert_eq!(step(&mut c, later + GRACE), Some(false));
    assert_eq!(c.status(later + GRACE).state, Some(State::Auto));
    // Wi-Fi left on at launch goes off after a grace too.
    let mut c = core(true, true, t);
    c.start_grace(t);
    assert_eq!(step(&mut c, t + GRACE - Duration::from_secs(1)), None);
    assert_eq!(step(&mut c, t + GRACE), Some(false));
}

#[test]
fn sleep_turns_wifi_off_at_once_and_drops_the_manual_hold() {
    let t = Instant::now();
    let mut c = core(true, false, t);
    c.set_manual(true, t);
    assert_eq!(step(&mut c, t), Some(true));
    assert!(c.status(t).manual);
    assert_eq!(step(&mut c, t + GRACE * 10), None, "the manual hold lasts");
    // A stopped transfer or an open lookup tab still holds it.
    let before = c.hold();
    c.sleep(t);
    assert!(!c.status(t).manual);
    assert_eq!(step(&mut c, t), Some(false), "no grace, despite the hold");
    assert_eq!(c.status(t).state, Some(State::Auto));
    assert_eq!(step(&mut c, t + GRACE), None, "nothing brings it back after the wake");
    let after = c.hold();
    assert_eq!(step(&mut c, t), Some(true), "until a new hold");
    c.release(before, t);
    assert_eq!(step(&mut c, t + GRACE), None, "the new one still holds it");
    c.release(after, t);
    assert_eq!(step(&mut c, t + GRACE), Some(false));
}

#[test]
fn manual_off_keeps_wifi_on_while_a_feature_holds_it() {
    let t = Instant::now();
    let mut c = core(true, false, t);
    c.set_manual(true, t);
    step(&mut c, t);
    let hold = c.hold();
    c.set_manual(false, t);
    assert_eq!(step(&mut c, t + GRACE * 2), None);
    assert_eq!(c.status(t).state, Some(State::On));
    c.release(hold, t);
    assert_eq!(step(&mut c, t + GRACE), Some(false), "then the grace as usual");
    // With nothing holding it, manual off is at once.
    c.set_manual(true, t);
    step(&mut c, t);
    c.set_manual(false, t);
    assert_eq!(step(&mut c, t), Some(false));
}

#[test]
fn automatic_off_passes_switches_straight_through() {
    let t = Instant::now();
    let mut c = core(false, true, t);
    assert_eq!(c.status(t).state, Some(State::On));
    assert_eq!(step(&mut c, t + GRACE), None, "no grace off");
    c.set_manual(false, t);
    assert_eq!(step(&mut c, t), Some(false));
    assert_eq!(c.status(t).state, Some(State::Off));
    c.sleep(t);
    c.set_manual(true, t);
    assert_eq!(step(&mut c, t), Some(true));
    c.sleep(t);
    assert_eq!(step(&mut c, t), None, "sleep leaves it alone");
    // A switch asked for runs even while held; holds never switch it back.
    let hold = c.hold();
    c.set_manual(false, t);
    assert_eq!(step(&mut c, t), Some(false));
    assert_eq!(step(&mut c, t), None);
    c.release(hold, t);
    // A hold turns Wi-Fi on only when it's off, and back off right after.
    let hold = c.hold();
    assert_eq!(step(&mut c, t), Some(true));
    c.release(hold, t);
    assert_eq!(step(&mut c, t), Some(false));
    c.set_manual(true, t);
    step(&mut c, t);
    let hold = c.hold();
    c.release(hold, t);
    assert_eq!(step(&mut c, t), None, "it was already on");
}

#[test]
fn where_the_radio_says_so_sleep_turns_wifi_off_with_automatic_mode_off_too() {
    let t = Instant::now();
    let mut c = core(false, true, t);
    c.off_in_sleep = true;
    let before = c.hold();
    c.sleep(t);
    assert_eq!(step(&mut c, t), Some(false));
    assert_eq!(step(&mut c, t), None, "the hold from before the sleep doesn't bring it back");
    c.sleep(t);
    assert_eq!(step(&mut c, t), None, "already off");
    c.release(before, t);
    let after = c.hold();
    assert_eq!(step(&mut c, t), Some(true), "a new hold does");
    c.release(after, t);
    assert_eq!(step(&mut c, t), Some(false));
}

#[test]
fn a_failed_switch_leaves_the_manual_switch_off_and_retries_an_off_after_a_grace() {
    let t = Instant::now();
    let failed = |c: &mut Core, now: Instant, wifi: bool| {
        let on = c.target(now).unwrap();
        let asked = c.begin(on);
        let link = if wifi { Link::Connected } else { Link::Off };
        c.finish(on, &Err(anyhow::anyhow!("no")), (Some(wifi), Some(link)), asked, now);
        on
    };
    let mut c = core(true, false, t);
    c.set_manual(true, t);
    assert!(failed(&mut c, t, false));
    assert!(!c.status(t).manual, "a tap turns it on again");
    let mut c = core(true, true, t);
    c.start_grace(t);
    assert!(!failed(&mut c, t + GRACE, true));
    assert_eq!(step(&mut c, t + GRACE * 2 - Duration::from_secs(1)), None);
    assert_eq!(step(&mut c, t + GRACE * 2), Some(false), "the off is tried again");
    // Manual mode: the off after the last hold is retried after a grace and reported once.
    let mut c = core(false, false, t);
    let hold = c.hold();
    assert_eq!(step(&mut c, t), Some(true));
    c.release(hold, t);
    assert!(!failed(&mut c, t, true));
    assert_eq!(c.errors, [crate::platform::NetError::WifiOff]);
    assert_eq!(step(&mut c, t + GRACE - Duration::from_secs(1)), None);
    assert!(!failed(&mut c, t + GRACE, true));
    assert_eq!(c.errors.len(), 1, "the retry isn't reported again");
    assert_eq!(step(&mut c, t + GRACE * 2), Some(false));
}

#[test]
fn a_failed_reading_is_retried_and_the_switch_waiting_on_it_still_runs() {
    let t = Instant::now();
    let later = t + GRACE;
    let unread = |c: &mut Core, now: Instant| c.apply((None, None), now);
    // The off at sleep isn't forgotten.
    let mut c = core(true, true, t);
    unread(&mut c, t);
    c.sleep(t);
    c.tidy(t);
    assert_eq!((c.target(t), c.poll_due(t)), (None, false));
    assert!(c.poll_due(later), "read again");
    c.apply((Some(true), Some(Link::Connected)), later);
    c.tidy(later);
    assert_eq!(step(&mut c, later), Some(false));
    // A hold still turns Wi-Fi on.
    unread(&mut c, t);
    let _hold = c.hold();
    assert_eq!(c.target(t), None);
    assert!(c.poll_due(later), "read again");
    c.apply((Some(false), Some(Link::Off)), later);
    assert_eq!(step(&mut c, later), Some(true));
}

#[test]
fn the_link_is_read_fast_only_while_a_thread_waits_for_it() {
    let t = Instant::now();
    let mut c = core(true, true, t);
    c.set_manual(true, t);
    c.apply((Some(true), Some(Link::Connecting)), t);
    assert!(!c.poll_due(t + WAIT_POLL), "only held: slow, for the battery");
    assert!(c.poll_due(t + LINK_POLL));
    c.waiters = 1;
    assert!(c.poll_due(t + WAIT_POLL));
    c.apply((Some(true), Some(Link::Connected)), t);
    assert!(!c.poll_due(t + GRACE), "connected: not read at all");
}

/// A radio for keeper tests here and for the features that hold Wi-Fi.
#[derive(Default)]
pub(crate) struct FakeRadio {
    pub wifi: Mutex<bool>,
    /// Wi-Fi that's on has joined a network.
    pub connects: AtomicBool,
    /// How many more readings find no default route yet.
    pub routeless: AtomicUsize,
    bluetooth: AtomicBool,
    calls: Mutex<Vec<String>>,
    /// Bringing Bluetooth back waits for a message here.
    restore_gate: Mutex<Option<mpsc::Receiver<()>>>,
}

impl FakeRadio {
    /// Wi-Fi off; it joins a network once on if `connects`.
    pub fn new(connects: bool) -> Arc<Self> {
        Arc::new(Self { connects: AtomicBool::new(connects), ..Default::default() })
    }
    /// A keeper in Automatic mode on a radio that joins a network once on.
    pub fn auto_keeper() -> (Arc<Self>, Arc<Keeper>) {
        let radio = Self::new(true);
        let keeper = Arc::new(Keeper::new(radio.clone(), true));
        (radio, keeper)
    }
    pub fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }
    fn wait_for_call(&self, call: &str) {
        let start = Instant::now();
        while !self.calls().iter().any(|c| c == call) {
            assert!(start.elapsed() < Duration::from_secs(5), "waiting for {call}: {:?}", self.calls());
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

impl Radio for FakeRadio {
    fn link(&self) -> anyhow::Result<Link> {
        Ok(match (*self.wifi.lock().unwrap(), self.connects.load(Ordering::SeqCst)) {
            (false, _) => Link::Off,
            (true, false) => Link::Connecting,
            (true, true) => Link::Connected,
        })
    }
    fn has_default_route(&self) -> bool {
        // Only the waiting test thread reads this.
        let left = self.routeless.load(Ordering::SeqCst);
        self.routeless.store(left.saturating_sub(1), Ordering::SeqCst);
        left == 0
    }
    fn bluetooth_staying_on(&self) -> bool {
        self.bluetooth.load(Ordering::SeqCst)
    }
    fn set_wifi(&self, on: bool) -> anyhow::Result<()> {
        self.calls.lock().unwrap().push(format!("wifi {on}"));
        *self.wifi.lock().unwrap() = on;
        if !on {
            self.bluetooth.store(false, Ordering::SeqCst);
        }
        Ok(())
    }
    fn restore_bluetooth(&self, asked: &dyn Fn()) {
        self.calls.lock().unwrap().push("bluetooth restoring".into());
        asked();
        // Bluetooth takes its time to come back.
        if let Some(gate) = &*self.restore_gate.lock().unwrap() {
            gate.recv_timeout(Duration::from_secs(10)).expect("permit");
        }
        self.bluetooth.store(true, Ordering::SeqCst);
    }
}

#[test]
fn an_old_launcher_gets_no_automatic_mode() {
    // beta.16 and before say 2 or less and don't restore Wi-Fi.
    assert_eq!([0, 1, 2, 3].map(super::auto_available), [true, false, false, true]);
    let dir = tempfile::tempdir().unwrap();
    let marker = dir.path().join(super::RESTORE_MARKER);
    let radio = FakeRadio::new(true);
    let keeper = Keeper::new(radio.clone(), true).with_restore_marker(marker.clone()).without_auto();
    keeper.set_auto(true);
    assert!(!keeper.auto());
    keeper.set_manual(true);
    assert!(keeper.wait_idle(Duration::from_secs(5)));
    assert_eq!(radio.calls(), ["wifi true"]);
    assert!(!marker.exists(), "nothing left for a later launch to apply");
}

#[test]
fn wait_connected_times_out() {
    let radio = Arc::new(FakeRadio::default());
    let keeper = Keeper::new(radio.clone(), true);
    let hold = keeper.hold("lookup");
    assert_eq!(hold.wait_enabled(Duration::from_secs(5)), Ok(()));
    assert_eq!(hold.wait_connected(Duration::from_millis(50)), Err(Wait::TimedOut));
    assert_eq!(keeper.status().state, Some(State::Connecting));
    // The link is read again while something waits.
    radio.connects.store(true, Ordering::SeqCst);
    assert_eq!(hold.wait_connected(Duration::from_secs(5)), Ok(()));
    assert_eq!(keeper.status().state, Some(State::On));
    // A request waits for the default route, which can follow the address.
    radio.routeless.store(2, Ordering::SeqCst);
    assert_eq!(hold.wait_connected(Duration::from_secs(5)), Ok(()));
    assert_eq!(radio.routeless.load(Ordering::SeqCst), 0);
    // Right after joining, a route still missing when the caller's time is
    // up means wait longer, not go ahead into "network unreachable".
    radio.routeless.store(usize::MAX, Ordering::SeqCst);
    assert_eq!(hold.wait_connected(Duration::from_millis(50)), Err(Wait::TimedOut));
    // Long enough after joining it's a network without a gateway: no wait.
    keeper.joined_ago(ROUTE_WAIT);
    let started = Instant::now();
    assert_eq!(hold.wait_connected(Duration::from_secs(5)), Ok(()));
    assert!(started.elapsed() < Duration::from_secs(1), "waited {:?}", started.elapsed());
}

#[test]
fn leaving_waits_for_bluetooth_to_be_asked_back_not_for_it_to_be_back() {
    let radio = Arc::new(FakeRadio { wifi: Mutex::new(true), ..Default::default() });
    radio.bluetooth.store(true, Ordering::SeqCst);
    let (gate, rx) = mpsc::channel();
    *radio.restore_gate.lock().unwrap() = Some(rx);
    let keeper = Keeper::new(radio.clone(), true);
    keeper.set_manual(true);
    keeper.set_manual(false);
    radio.wait_for_call("bluetooth restoring");
    let started = Instant::now();
    keeper.shutdown();
    assert!(started.elapsed() < Duration::from_secs(1), "waited {:?}", started.elapsed());
    gate.send(()).unwrap();
}

#[test]
fn a_hold_taken_while_an_off_restores_bluetooth_ends_with_wifi_on() {
    let radio = Arc::new(FakeRadio { wifi: Mutex::new(true), connects: AtomicBool::new(true), ..Default::default() });
    radio.bluetooth.store(true, Ordering::SeqCst);
    let (gate, rx) = mpsc::channel();
    *radio.restore_gate.lock().unwrap() = Some(rx);
    let keeper = Keeper::new(radio.clone(), true);
    keeper.set_manual(true);
    keeper.set_manual(false);
    radio.wait_for_call("bluetooth restoring");
    // No link yet, so the worker turning Wi-Fi on can't race this to On.
    radio.connects.store(false, Ordering::SeqCst);
    let hold = keeper.hold("lookup");
    assert_eq!(keeper.status().state, Some(State::Connecting), "at once");
    assert_eq!(hold.wait_enabled(Duration::from_secs(5)), Ok(()), "not behind the restore");
    assert_eq!(radio.calls(), ["wifi false", "bluetooth restoring", "wifi true"]);
    // An off while Bluetooth is still coming back owes another restore after it.
    drop(hold);
    keeper.set_manual(true);
    keeper.set_manual(false);
    let offs = || radio.calls().iter().filter(|c| *c == "wifi false").count();
    let start = Instant::now();
    while offs() < 2 {
        assert!(start.elapsed() < Duration::from_secs(5), "{:?}", radio.calls());
        std::thread::sleep(Duration::from_millis(5));
    }
    gate.send(()).unwrap();
    gate.send(()).unwrap();
    assert!(keeper.wait_idle(Duration::from_secs(5)));
    assert_eq!(radio.calls(), ["wifi false", "bluetooth restoring", "wifi true", "wifi false", "bluetooth restoring"]);
    assert!(radio.bluetooth.load(Ordering::SeqCst));
}

#[test]
fn the_launch_state_is_noted_before_the_first_automatic_switch_and_forgotten_with_automatic_mode() {
    let dir = tempfile::tempdir().unwrap();
    let marker = dir.path().join(RESTORE_MARKER);
    let on = || FakeRadio { wifi: Mutex::new(true), connects: AtomicBool::new(true), ..Default::default() };
    // Automatic mode off: switches leave no marker.
    let radio = Arc::new(on());
    let keeper = Keeper::new(radio.clone(), false).with_restore_marker(marker.clone());
    keeper.set_manual(false);
    radio.wait_for_call("wifi false");
    assert!(keeper.wait_idle(Duration::from_secs(5)));
    assert!(!marker.exists());
    // Automatic mode: the state from before the first switch.
    let radio = Arc::new(on());
    let keeper = Keeper::new(radio.clone(), true).with_restore_marker(marker.clone());
    keeper.set_manual(true);
    keeper.set_manual(false);
    radio.wait_for_call("wifi false");
    assert!(keeper.wait_idle(Duration::from_secs(5)));
    assert_eq!(std::fs::read_to_string(&marker).unwrap(), "1 1\n");
    // A restart in the same launcher session keeps the first one.
    let radio = Arc::new(FakeRadio::default());
    let keeper = Keeper::new(radio.clone(), true).with_restore_marker(marker.clone());
    keeper.set_manual(true);
    radio.wait_for_call("wifi true");
    assert!(keeper.wait_idle(Duration::from_secs(5)));
    assert_eq!(std::fs::read_to_string(&marker).unwrap(), "1 1\n");
    keeper.set_auto(false);
    assert!(keeper.wait_idle(Duration::from_secs(5)));
    let start = Instant::now();
    while marker.exists() {
        assert!(start.elapsed() < Duration::from_secs(5), "the marker stays");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn wifid_enable_is_read_at_most_every_ten_seconds_until_forgotten() {
    let t = Instant::now();
    let cache = EnableCache::new();
    let reads = AtomicUsize::new(0);
    let link = |now| {
        let read = || {
            reads.fetch_add(1, Ordering::Relaxed);
            Ok(true)
        };
        link_with(&cache, now, read, || false).unwrap()
    };
    // A lookup waits 25 s for a connecting link, read every 100 ms.
    for poll in 0..250 {
        assert_eq!(link(t + Duration::from_millis(100) * poll), Link::Connecting);
    }
    assert_eq!(reads.load(Ordering::Relaxed), 3, "at 0, 10 and 20 s");
    // `set_wifi` and a wake forget it: the next reading asks again.
    cache.forget();
    link(t + Duration::from_secs(25));
    assert_eq!(reads.load(Ordering::Relaxed), 4);
    // A reading that a switch forgot while it ran isn't kept either.
    let _ = cache.get(t + Duration::from_secs(40), || {
        cache.forget();
        Ok(false)
    });
    link(t + Duration::from_secs(41));
    assert_eq!(reads.load(Ordering::Relaxed), 5);
    // A failed reading isn't kept.
    let cache = EnableCache::new();
    assert!(link_with(&cache, t, || anyhow::bail!("lipc"), || true).is_err());
    assert_eq!(link_with(&cache, t, || Ok(false), || true).unwrap(), Link::Off);
}

#[test]
fn describes_the_link_without_naming_the_network_or_access_point() {
    let status = "bssid=AA:BB:CC:DD:EE:FF\nfreq=5180\nssid=Corner Cafe\nid=0\nmode=station\nwpa_state=COMPLETED\nip_address=10.1.2.3\n";
    let signal = "RSSI=-61\nLINKSPEED=72\nNOISE=9999\nFREQUENCY=5180\n";
    let wireless =
        "Inter-| sta-|   Quality        |\n face | tus | link level noise |\n wlan0: 0000   54.  -48.  -256        0\n";
    let full = super::describe_link(status, signal, wireless, "wlan0").unwrap();
    assert!(full.starts_with("state COMPLETED, network "), "{full}");
    assert!(full.ends_with("5 GHz (5180 MHz), signal -61 dBm, 72 Mbps"), "{full}");
    assert!(!full.contains("Cafe") && !full.contains("AA:BB") && !full.contains("aa:bb"), "{full}");
    // The same access point reads the same in any case; the signal falls
    // back to /proc/net/wireless.
    let lower = status.replace("AA:BB:CC:DD:EE:FF", "aa:bb:cc:dd:ee:ff");
    let fallback = super::describe_link(&lower, "", wireless, "wlan0").unwrap();
    assert_eq!(fallback, full.replace("signal -61 dBm, 72 Mbps", "signal -48 dBm"));
    // The Wi-Fi interface's line: eth0 on a Kobo with FW 4.
    let on_eth0 = super::describe_link(&lower, "", &wireless.replace("wlan0:", "eth0:"), "eth0").unwrap();
    assert_eq!(on_eth0, fallback);
    assert_eq!(super::describe_link(&lower, "", wireless, "eth0"), Some(fallback.replace(", signal -48 dBm", "")));
    assert_eq!(super::describe_link("", "", "", "wlan0"), None);
}
