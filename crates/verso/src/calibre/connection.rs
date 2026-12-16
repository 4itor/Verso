//! The `verso-calibre` thread: one connection to calibre while the Calibre
//! screen is open. It holds Wi-Fi, keeps the Kindle awake, finds calibre,
//! connects over TCP and runs `session::run` against a `Device` it opens for
//! each connection. The screen reads [`Status`] and is woken on changes.
//!
//! Calibre is found like KOReader finds it: a UDP `hello` broadcast to
//! calibre's five ports, from local port 8134, whose reply names calibre's
//! TCP port. The firewall lets UDP in to 8134 only while searching, with a
//! marker in the temp folder so a crash leaves nothing open (here at the next
//! start, and in the launcher). A typed `host[:port]` skips the search.
//!
//! Calibre sends a `NOOP` every few seconds to a connected device, so a read
//! that waits [`READ_TIMEOUT`] means calibre is gone (a laptop that slept).
//! Stopping shuts the socket down, which ends the blocked read at once.
//!
//! Wi-Fi is held and sleep put off only during an attempt: once it ended
//! (not found, refused, lost), nothing is connected until Try again.
//! Devices open one at a time ([`DEVICES`]): a closed screen's thread may
//! still be saving `calibre.json` when the next one opens it.

use super::session::{self, Device, End, Event};
use super::wire::{Conn, Stream};
use crate::platform::Waker;
use crate::platform::wifi;
use crate::store::Store;
use std::io::{self, Read, Write};
use std::net::{IpAddr, Ipv4Addr, Shutdown, SocketAddr, TcpStream, ToSocketAddrs, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// The local port calibre's discovery reply comes to (KOReader's).
pub const DISCOVERY_PORT: u16 = 8134;
/// Where calibre listens for discovery broadcasts.
pub const CALIBRE_PORTS: [u16; 5] = [54982, 48123, 39001, 44044, 59678];
/// Calibre's TCP port when a typed address has none.
pub const DEFAULT_PORT: u16 = 9090;
/// In the temp folder while the discovery port is open.
pub const FIREWALL_MARKER: &str = "verso-calibre-firewall";

const READ_TIMEOUT: Duration = Duration::from_secs(120);
const WRITE_TIMEOUT: Duration = Duration::from_secs(60);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const WIFI_WAIT: Duration = Duration::from_secs(30);
const SLICE: Duration = Duration::from_millis(250);
/// How often the `hello`s go out again while searching.
const RESEND: Duration = Duration::from_secs(2);
/// Between two `hello`s of a round. Wi-Fi access points drop the first
/// packets of a broadcast burst: sent back to back, the one to calibre's
/// usual port arrived 31% of the time; 100-200 ms apart, about 90%.
const GAP: Duration = Duration::from_millis(200);

/// One search at a time: a connection stopped while searching may still
/// hold the port (and its firewall rule) when the next one starts.
static SEARCH: Mutex<()> = Mutex::new(());
/// Held from opening a device until it's dropped (`Platform::devices`).
static DEVICES: Mutex<()> = Mutex::new(());

type Hook<T> = Box<dyn Fn() -> T + Send + Sync>;

/// What the connection needs from the device; tests and the simulator fake
/// it.
pub struct Platform {
    pub wifi: Arc<wifi::Keeper>,
    /// Restarts the idle countdown (platform::awake), every `postpone_every`.
    pub postpone_sleep: Hook<anyhow::Result<()>>,
    pub postpone_every: Duration,
    /// Opens (true) or closes the discovery port in the firewall.
    pub firewall: Box<dyn Fn(bool) + Send + Sync>,
    /// Where the crash marker goes.
    pub markers: PathBuf,
    /// The local UDP port replies come to; 0 picks any (tests).
    pub discovery_port: u16,
    /// Where the `hello` goes, worked out when a search starts.
    pub calibre: Hook<Vec<SocketAddr>>,
    /// How long to search before giving up.
    pub search: Duration,
    /// How long to wait for a network after Wi-Fi is on.
    pub network_wait: Duration,
    /// One open device at a time, across connections.
    pub devices: &'static Mutex<()>,
}

impl Platform {
    pub fn current(store: &Store) -> Self {
        Self {
            wifi: store.wifi(),
            postpone_sleep: Box::new(crate::platform::awake::postpone_sleep),
            postpone_every: crate::transfer::POSTPONE_SLEEP,
            #[cfg(any(feature = "kindle", feature = "kobo"))]
            firewall: Box::new(|open| crate::platform::firewall::set_udp(DISCOVERY_PORT, open)),
            #[cfg(not(any(feature = "kindle", feature = "kobo")))]
            firewall: Box::new(|_| {}),
            markers: crate::platform::storage::paths().temp.clone(),
            discovery_port: DISCOVERY_PORT,
            calibre: Box::new(|| {
                let to = broadcast_address();
                CALIBRE_PORTS.iter().map(|&p| SocketAddr::from((to, p))).collect()
            }),
            search: Duration::from_secs(10),
            network_wait: crate::transfer::NETWORK_WAIT,
            devices: &DEVICES,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    /// Waiting for Wi-Fi and a network.
    #[default]
    Starting,
    Searching,
    /// Connecting to calibre at `Status::host`.
    Connecting,
    Connected,
    /// The search found no calibre.
    NotFound,
    Failed(Failure),
    Ended(End),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// Wi-Fi didn't come on, or joined no network.
    Wifi,
    /// The typed address isn't one.
    Address,
    /// Calibre couldn't be reached at the address.
    Connect,
    /// Books can't be received; the reason is shown.
    Library(String),
    /// The connection broke or calibre went quiet.
    Lost,
}

/// What the screen shows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Status {
    pub phase: Phase,
    /// Calibre's host, as calibre names it or as typed.
    pub host: Option<String>,
    pub library: Option<String>,
    /// The book arriving: its title, which one and of how many.
    pub receiving: Option<(String, u64, u64)>,
    pub received: usize,
    pub deleted: usize,
    /// Books refused: title and why.
    pub failed: Vec<(String, String)>,
    /// Calibre's last message for the user.
    pub message: Option<String>,
    /// Changes with every change, for the screen's redraw.
    pub revision: u64,
}

struct Inner {
    status: Status,
    stop: bool,
    /// The connected socket, for `stop` to shut down.
    stream: Option<TcpStream>,
}

struct Shared {
    inner: Mutex<Inner>,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn stopping(&self) -> bool {
        self.lock().stop
    }

    /// Changes the status and wakes the screen.
    fn update(&self, waker: &Waker, change: impl FnOnce(&mut Status)) {
        {
            let mut inner = self.lock();
            change(&mut inner.status);
            inner.status.revision += 1;
        }
        waker.wake();
    }
}

/// A running connection; dropping it disconnects.
pub struct Connection {
    shared: Arc<Shared>,
}

impl Connection {
    /// Starts connecting to `address` (`host[:port]`, empty to search).
    /// `open` opens the device for each connection, given where its events
    /// go, or says why books can't be received.
    pub fn start<D, F>(platform: Platform, address: String, mut open: F, waker: Waker) -> Self
    where
        D: Device,
        F: FnMut(Box<dyn FnMut(Event) + Send>) -> Result<D, String> + Send + 'static,
    {
        let shared =
            Arc::new(Shared { inner: Mutex::new(Inner { status: Status::default(), stop: false, stream: None }) });
        let thread_shared = shared.clone();
        let spawned = std::thread::Builder::new().name("verso-calibre".into()).spawn(move || {
            run(&platform, address.trim(), &mut open, &thread_shared, &waker);
            thread_shared.lock().stream = None;
        });
        if let Err(e) = spawned {
            log::error!("calibre: starting its thread: {e}");
            shared.lock().status.phase = Phase::Failed(Failure::Lost);
        }
        Self { shared }
    }

    pub fn status(&self) -> Status {
        self.shared.lock().status.clone()
    }

    /// Disconnects without waiting for the thread, which ends at once.
    pub fn stop(&self) {
        let stream = {
            let mut inner = self.shared.lock();
            inner.stop = true;
            inner.stream.take()
        };
        if let Some(stream) = stream {
            let _ = stream.shutdown(Shutdown::Both);
        }
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        self.stop();
    }
}

fn run<D, F>(platform: &Platform, address: &str, open: &mut F, shared: &Arc<Shared>, waker: &Waker)
where
    D: Device,
    F: FnMut(Box<dyn FnMut(Event) + Send>) -> Result<D, String>,
{
    // One attempt: Try again starts a new connection, which reads the
    // settings again.
    let phase = {
        let Some(_hold) = wait_network(platform, shared) else {
            if !shared.stopping() {
                log::error!("calibre: no Wi-Fi network");
                shared.update(waker, |s| s.phase = Phase::Failed(Failure::Wifi));
            }
            return;
        };
        let awake = Mutex::new(Awake::new(platform));
        attempt(platform, address, open, shared, waker, &awake)
    };
    if shared.stopping() {
        return;
    }
    match &phase {
        // The other device's name stays out of the log.
        Phase::Ended(End::Busy(_)) => log::info!("calibre: Ended(Busy)"),
        // The reason may name a folder.
        Phase::Failed(Failure::Library(_)) => log::info!("calibre: Failed(Library)"),
        phase => log::info!("calibre: {phase:?}"),
    }
    shared.update(waker, |s| {
        s.phase = phase;
        s.receiving = None;
    });
}

/// What a session event changes on the screen.
fn apply(status: &mut Status, event: Event) {
    match event {
        Event::Connected { library } => {
            status.phase = Phase::Connected;
            status.library = Some(library);
        }
        Event::Receiving { title, this, total } => status.receiving = Some((title, this, total)),
        Event::Received { .. } => {
            status.received += 1;
            status.receiving = None;
        }
        Event::Failed { title, message } => {
            status.failed.push((title, message));
            status.receiving = None;
        }
        Event::Deleted { count } => status.deleted += count,
        Event::Message(message) => status.message = Some(message),
    }
}

/// Holds Wi-Fi until it has joined a network; `None` if it didn't or the
/// screen closed first.
fn wait_network(platform: &Platform, shared: &Shared) -> Option<wifi::Hold> {
    let hold = platform.wifi.hold("calibre");
    let started = Instant::now();
    let limit = WIFI_WAIT + platform.network_wait;
    loop {
        match hold.wait_connected(SLICE) {
            Ok(()) => return Some(hold),
            Err(wifi::Wait::Failed) => return None,
            Err(wifi::Wait::TimedOut) if shared.stopping() || started.elapsed() >= limit => return None,
            Err(wifi::Wait::TimedOut) => {}
        }
    }
}

/// One connection, from finding calibre to the end; how it ended.
fn attempt<D, F>(
    platform: &Platform,
    address: &str,
    open: &mut F,
    shared: &Arc<Shared>,
    waker: &Waker,
    awake: &Mutex<Awake>,
) -> Phase
where
    D: Device,
    F: FnMut(Box<dyn FnMut(Event) + Send>) -> Result<D, String>,
{
    let (host, target) = if address.is_empty() {
        shared.update(waker, |s| s.phase = Phase::Searching);
        match search(platform, shared, awake) {
            Ok(Some(found)) => found,
            Ok(None) => return Phase::NotFound,
            Err(e) => {
                log::error!("calibre: searching: {e}");
                return Phase::NotFound;
            }
        }
    } else {
        let Some((host, port)) = parse_address(address) else { return Phase::Failed(Failure::Address) };
        match (host.as_str(), port).to_socket_addrs().map(|mut a| a.next()) {
            Ok(Some(target)) => (host, target),
            Ok(None) | Err(_) => {
                log::warn!("calibre: the typed address doesn't resolve");
                return Phase::Failed(Failure::Connect);
            }
        }
    };
    if shared.stopping() {
        return Phase::Starting;
    }
    shared.update(waker, |s| {
        s.phase = Phase::Connecting;
        s.host = Some(host.clone());
    });
    log::info!("calibre: connecting to port {}", target.port());

    // Declared before the device, so it's released after the device drops.
    let _device = platform.devices.lock().unwrap_or_else(|e| e.into_inner());
    if shared.stopping() {
        return Phase::Starting;
    }
    let mut device = {
        let waker = waker.clone();
        let shared = shared.clone();
        match open(Box::new(move |event| shared.update(&waker, |s| apply(s, event)))) {
            Ok(device) => device,
            Err(message) => return Phase::Failed(Failure::Library(message)),
        }
    };
    let stream = match TcpStream::connect_timeout(&target, CONNECT_TIMEOUT) {
        Ok(stream) => stream,
        Err(e) => {
            log::warn!("calibre: connecting: {e}");
            return Phase::Failed(Failure::Connect);
        }
    };
    let setup = stream
        .set_read_timeout(Some(READ_TIMEOUT))
        .and_then(|()| stream.set_write_timeout(Some(WRITE_TIMEOUT)))
        .and_then(|()| stream.set_nodelay(true))
        .and_then(|()| stream.try_clone());
    match setup {
        Ok(clone) => {
            let mut inner = shared.lock();
            if inner.stop {
                return Phase::Starting;
            }
            inner.stream = Some(clone);
        }
        Err(e) => {
            log::warn!("calibre: setting up the connection: {e}");
            return Phase::Failed(Failure::Lost);
        }
    }
    // Connected only once calibre accepts the password (Event::Connected).
    let mut conn = Conn::new(Ticking { stream, awake });
    let result = session::run(&mut conn, &mut device);
    shared.lock().stream = None;
    match result {
        Ok(end) => Phase::Ended(end),
        Err(e) => {
            if !shared.stopping() {
                log::warn!("calibre: connection lost: {e}");
            }
            Phase::Failed(Failure::Lost)
        }
    }
}

/// The search: `hello` to calibre's ports every [`RESEND`] until a reply
/// names calibre, `platform.search` runs out or the screen closes. Calibre's
/// host name and TCP address.
fn search(platform: &Platform, shared: &Shared, awake: &Mutex<Awake>) -> io::Result<Option<(String, SocketAddr)>> {
    let _one = SEARCH.lock().unwrap_or_else(|e| e.into_inner());
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, platform.discovery_port))?;
    socket.set_broadcast(true)?;
    let targets = (platform.calibre)();
    // Crash recovery closes the port only when the marker says it's open.
    write_marker(&platform.markers)?;
    (platform.firewall)(true);
    let found = listen(platform, &socket, &targets, shared, awake);
    (platform.firewall)(false);
    remove_marker(&platform.markers);
    found
}

fn listen(
    platform: &Platform,
    socket: &UdpSocket,
    targets: &[SocketAddr],
    shared: &Shared,
    awake: &Mutex<Awake>,
) -> io::Result<Option<(String, SocketAddr)>> {
    let started = Instant::now();
    // A round sends one `hello` per target, GAP apart, every RESEND.
    let (mut round, mut next, mut at) = (started, started, 0);
    let mut warned = false;
    let mut buf = [0u8; 512];
    while started.elapsed() < platform.search && !shared.stopping() {
        awake.lock().unwrap_or_else(|e| e.into_inner()).tick();
        let now = Instant::now();
        if now >= next && !targets.is_empty() {
            if at == 0 {
                round = now;
            }
            let target = targets[at];
            if let Err(e) = socket.send_to(b"hello", target)
                && !std::mem::replace(&mut warned, true)
            {
                log::warn!("calibre: hello to port {}: {e}", target.port());
            }
            at = (at + 1) % targets.len();
            next = if at == 0 { round + RESEND } else { now + GAP };
        }
        // Replies are read between sends; a zero timeout isn't allowed.
        let wait = next.saturating_duration_since(Instant::now()).clamp(Duration::from_millis(1), SLICE);
        socket.set_read_timeout(Some(wait))?;
        match socket.recv_from(&mut buf) {
            Ok((len, from)) => {
                if let Some((host, port)) = parse_reply(&buf[..len]) {
                    log::info!("calibre: found on port {port}");
                    return Ok(Some((host, SocketAddr::new(from.ip(), port))));
                }
            }
            Err(e) if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) => {}
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    Ok(None)
}

/// Where discovery broadcasts go: Wi-Fi's subnet broadcast, which, unlike
/// 255.255.255.255, needs no default route (a hotspot without internet has
/// none, and Linux refuses the send).
fn broadcast_address() -> Ipv4Addr {
    #[cfg(any(feature = "kindle", feature = "kobo"))]
    if let Some(wifi) = verso_mdns::interface_address(crate::platform::wifi::interface()) {
        return subnet_broadcast(wifi.addr, wifi.netmask);
    }
    Ipv4Addr::BROADCAST
}

#[cfg_attr(not(any(feature = "kindle", feature = "kobo")), allow(dead_code))]
fn subnet_broadcast(addr: Ipv4Addr, netmask: Ipv4Addr) -> Ipv4Addr {
    Ipv4Addr::from(u32::from(addr) | !u32::from(netmask))
}

/// Calibre's reply to `hello`: `calibre wireless device client (on HOST);`
/// then its content server's port (may be empty), a comma and the port the
/// device connects to.
pub fn parse_reply(reply: &[u8]) -> Option<(String, u16)> {
    let reply = std::str::from_utf8(reply).ok()?;
    let rest = reply.strip_prefix("calibre wireless device client (on ")?;
    let (host, ports) = rest.rsplit_once(");")?;
    let port = ports.rsplit_once(',')?.1.trim().parse().ok().filter(|&p| p != 0)?;
    Some((host.to_owned(), port))
}

/// A typed `host[:port]` (`[v6]:port` too); the port defaults to
/// [`DEFAULT_PORT`].
pub fn parse_address(typed: &str) -> Option<(String, u16)> {
    let typed = typed.trim();
    if let Some(rest) = typed.strip_prefix('[') {
        let (host, after) = rest.split_once(']')?;
        let port = match after.strip_prefix(':') {
            Some(port) => port.parse().ok()?,
            None if after.is_empty() => DEFAULT_PORT,
            None => return None,
        };
        return host.parse::<IpAddr>().ok().filter(|ip| ip.is_ipv6() && port != 0).map(|_| (host.to_owned(), port));
    }
    if typed.parse::<std::net::Ipv6Addr>().is_ok() {
        return Some((typed.to_owned(), DEFAULT_PORT));
    }
    let (host, port) = match typed.split_once(':') {
        Some((host, port)) => (host, port.parse().ok()?),
        None => (typed, DEFAULT_PORT),
    };
    let valid = !host.is_empty() && host.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-');
    (valid && port != 0).then(|| (host.to_owned(), port))
}

/// At startup: a search cut short by a crash may have left the discovery
/// port open (the launcher's restore undoes this too).
pub fn cleanup_after_crash(platform: &Platform) {
    if platform.markers.join(FIREWALL_MARKER).exists() {
        log::info!("closing UDP port {} left open by calibre", platform.discovery_port);
        (platform.firewall)(false);
        remove_marker(&platform.markers);
    }
}

fn write_marker(dir: &Path) -> io::Result<()> {
    std::fs::create_dir_all(dir)?;
    std::fs::write(dir.join(FIREWALL_MARKER), "1\n")
}

fn remove_marker(dir: &Path) {
    let path = dir.join(FIREWALL_MARKER);
    if let Err(e) = std::fs::remove_file(&path)
        && e.kind() != io::ErrorKind::NotFound
    {
        log::warn!("removing {}: {e}", path.display());
    }
}

/// Restarts the idle countdown every `postpone_every` while connected, the
/// way Wi-Fi transfer does (transfer::Awake).
struct Awake<'a> {
    platform: &'a Platform,
    last: Instant,
    warned: bool,
}

impl<'a> Awake<'a> {
    fn new(platform: &'a Platform) -> Self {
        let mut awake = Self { platform, last: Instant::now(), warned: false };
        awake.postpone();
        awake
    }

    fn tick(&mut self) {
        if self.last.elapsed() >= self.platform.postpone_every {
            self.postpone();
        }
    }

    fn postpone(&mut self) {
        self.last = Instant::now();
        if let Err(e) = (self.platform.postpone_sleep)()
            && !std::mem::replace(&mut self.warned, true)
        {
            log::warn!("calibre: keeping the Kindle awake: {e:#}");
        }
    }
}

/// The socket, keeping the Kindle awake while calibre uses it: a request
/// other than its keep-alive `NOOP`, or a book's bytes either way.
struct Ticking<'a, 'p> {
    stream: TcpStream,
    awake: &'a Mutex<Awake<'p>>,
}

impl Read for Ticking<'_, '_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.stream.read(buf)
    }
}

impl Write for Ticking<'_, '_> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.stream.write(buf)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.stream.flush()
    }
}

impl Stream for Ticking<'_, '_> {
    fn active(&mut self) {
        self.awake.lock().unwrap_or_else(|e| e.into_inner()).tick();
    }
}

#[cfg(test)]
mod tests;
