//! Shared helpers for the top drawer tests: drawers, taps, network states
//! and `FakeNet`, which `app/drawer.rs` also uses. The tests are in `tests/`.

use super::layout::{MIN_ROW_TILE_MM, row_parts};
use super::*;
use crate::geom::Point;
use crate::gfx::Canvas;
use crate::gfx::{IconRenderer, TextRenderer};
use crate::store::{LEGACY_DRAWER_TILES, Store};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

mod networking;
mod placing;
mod tiles;

fn mm(t: &Theme, px: i32) -> f32 {
    px as f32 * 25.4 / t.dpi
}

pub(crate) fn status(running: bool, wifi: bool) -> ssh::Status {
    ssh::Status {
        running,
        unavailable: None,
        address: wifi.then(|| "10.0.0.2".to_owned()),
        hostname: (running && wifi).then(|| "verso-2".to_owned()),
    }
}

fn net(wifi: Option<bool>, running: bool) -> NetState {
    NetState {
        wifi,
        probing: false,
        wifi_pending: None,
        wifi_auto: false,
        wifi_manual: false,
        bluetooth: None,
        bluetooth_pending: None,
        ssh: status(running, wifi == Some(true)),
        ssh_pending: None,
        finished: 0,
    }
}

const LIGHT: Frontlight = Frontlight { brightness: 12, warmth: Some(6) };

fn drawer(net: NetState) -> (Theme, TopDrawer) {
    let t = Theme::for_dpi(300);
    let d = TopDrawer::new(
        &t,
        Rect::new(0, 0, 1272, 1696),
        Orientation::Portrait,
        false,
        Some(LIGHT),
        LightRange::default(),
        net,
        LEGACY_DRAWER_TILES.to_vec(),
        None,
        Instant::now(),
        crate::i18n::L10n::english(),
    );
    (t, d)
}

fn tap(d: &mut TopDrawer, p: Point) -> Option<DrawerEvent> {
    assert_eq!(d.on_gesture(&Gesture::Down(p)), None);
    d.on_gesture(&Gesture::Tap(p))
}

fn tap_tile(d: &mut TopDrawer, tile: Tile) -> Option<DrawerEvent> {
    let p = tile_at(d, tile);
    tap(d, p)
}

fn tile_at(d: &TopDrawer, tile: Tile) -> Point {
    let i = d.tile_kinds().iter().position(|&k| k == tile).expect("tile shown");
    d.layout().tiles[i].center()
}

/// Wi-Fi and SSH in memory. With a gate, each switch waits for a permit.
pub(crate) struct FakeNet {
    wifi: Mutex<bool>,
    ssh: Mutex<bool>,
    pub fail_stop: AtomicBool,
    pub fail_wifi: AtomicBool,
    /// None: a device without Bluetooth.
    pub bluetooth: Mutex<Option<bool>>,
    pub calls: Mutex<Vec<String>>,
    gate: Mutex<Option<mpsc::Receiver<()>>>,
}

impl FakeNet {
    pub fn new(wifi: bool, ssh: bool) -> Self {
        Self {
            wifi: Mutex::new(wifi),
            ssh: Mutex::new(ssh),
            fail_stop: AtomicBool::new(false),
            fail_wifi: AtomicBool::new(false),
            bluetooth: Mutex::new(None),
            calls: Mutex::new(Vec::new()),
            gate: Mutex::new(None),
        }
    }
    /// From now on each switch waits for one message on the returned sender.
    pub fn gated(&self) -> mpsc::Sender<()> {
        let (tx, rx) = mpsc::channel();
        *self.gate.lock().unwrap() = Some(rx);
        tx
    }
    fn pass(&self, call: String) {
        if let Some(rx) = &*self.gate.lock().unwrap() {
            rx.recv_timeout(Duration::from_secs(10)).expect("permit");
        }
        self.calls.lock().unwrap().push(call);
    }
    pub fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }
}

impl FakeNet {
    /// A keeper switching this fake, with Automatic mode off.
    pub fn keeper(self: &Arc<Self>) -> Arc<wifi::Keeper> {
        Arc::new(wifi::Keeper::new(self.clone(), false))
    }
}

impl wifi::Radio for FakeNet {
    fn link(&self) -> anyhow::Result<wifi::Link> {
        Ok(if *self.wifi.lock().unwrap() { wifi::Link::Connected } else { wifi::Link::Off })
    }
    fn bluetooth_staying_on(&self) -> bool {
        false
    }
    fn set_wifi(&self, on: bool) -> anyhow::Result<()> {
        self.pass(format!("wifi {on}"));
        anyhow::ensure!(!self.fail_wifi.load(Ordering::SeqCst), "wifid said no");
        *self.wifi.lock().unwrap() = on;
        Ok(())
    }
    fn restore_bluetooth(&self, _: &dyn Fn()) {}
}

impl NetOps for FakeNet {
    fn bluetooth_enabled(&self) -> Option<bool> {
        *self.bluetooth.lock().unwrap()
    }
    fn set_bluetooth(&self, on: bool) -> anyhow::Result<()> {
        self.pass(format!("bluetooth {on}"));
        *self.bluetooth.lock().unwrap() = Some(on);
        Ok(())
    }
    fn ssh_status(&self) -> ssh::Status {
        status(*self.ssh.lock().unwrap(), *self.wifi.lock().unwrap())
    }
    fn ssh_start(&self, hostname: &str) -> anyhow::Result<()> {
        self.pass(format!("ssh start {hostname}"));
        *self.ssh.lock().unwrap() = true;
        Ok(())
    }
    fn ssh_stop(&self) -> anyhow::Result<()> {
        self.pass("ssh stop".into());
        anyhow::ensure!(!self.fail_stop.load(Ordering::SeqCst), "dropbear won't stop");
        *self.ssh.lock().unwrap() = false;
        Ok(())
    }
}
