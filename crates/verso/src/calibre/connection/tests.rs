use super::*;
use crate::calibre::tests::{Fake, OnDrop};
use crate::calibre::wire::Op;
use serde_json::json;
use std::net::TcpListener;

/// Calibre's side of the fake connection.
impl Stream for TcpStream {}

struct Radio;

impl wifi::Radio for Radio {
    fn link(&self) -> anyhow::Result<wifi::Link> {
        Ok(wifi::Link::Connected)
    }
    fn bluetooth_staying_on(&self) -> bool {
        false
    }
    fn set_wifi(&self, _: bool) -> anyhow::Result<()> {
        Ok(())
    }
    fn restore_bluetooth(&self, _: &dyn Fn()) {}
}

/// Firewall changes and sleep postponements, in order.
type Calls = Arc<Mutex<Vec<&'static str>>>;

fn platform(markers: &Path, calibre: Vec<SocketAddr>, calls: &Calls) -> Platform {
    let (firewall, postpone) = (calls.clone(), calls.clone());
    Platform {
        wifi: Arc::new(wifi::Keeper::new(Arc::new(Radio), false)),
        postpone_sleep: Box::new(move || {
            postpone.lock().unwrap().push("awake");
            Ok(())
        }),
        postpone_every: Duration::from_secs(60),
        firewall: Box::new(move |open| firewall.lock().unwrap().push(if open { "open" } else { "close" })),
        markers: markers.to_owned(),
        discovery_port: 0,
        calibre: Box::new(move || calibre.clone()),
        search: Duration::from_secs(5),
        network_wait: Duration::from_secs(1),
        devices: Box::leak(Box::new(Mutex::new(()))),
    }
}

fn start(platform: Platform, address: &str) -> Connection {
    Connection::start(
        platform,
        address.into(),
        |events| {
            let mut device = Fake::default();
            device.forward = Some(events);
            Ok(device)
        },
        Waker::new(|| {}),
    )
}

fn wait_for(connection: &Connection, done: impl Fn(&Status) -> bool) -> Status {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let status = connection.status();
        if done(&status) {
            return status;
        }
        assert!(Instant::now() < deadline, "still {status:?}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Calibre's wireless connection on localhost: it answers every `hello`
/// with its TCP port, and plays `script` with the device that connects.
fn calibre(
    script: impl FnOnce(&mut Conn<TcpStream>) + Send + 'static,
) -> (SocketAddr, SocketAddr, std::thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let tcp = listener.local_addr().unwrap();
    let udp = UdpSocket::bind("127.0.0.1:0").unwrap();
    let discovery = udp.local_addr().unwrap();
    udp.set_read_timeout(Some(Duration::from_millis(100))).unwrap();
    let thread = std::thread::spawn(move || {
        let reply = format!("calibre wireless device client (on desk);8080,{}", tcp.port());
        listener.set_nonblocking(true).unwrap();
        let deadline = Instant::now() + Duration::from_secs(10);
        let stream = loop {
            let mut buf = [0u8; 16];
            if let Ok((len, from)) = udp.recv_from(&mut buf) {
                assert_eq!(&buf[..len], b"hello");
                udp.send_to(reply.as_bytes(), from).unwrap();
            }
            match listener.accept() {
                Ok((stream, _)) => break stream,
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => assert!(Instant::now() < deadline),
                Err(e) => panic!("{e}"),
            }
        };
        stream.set_nonblocking(false).unwrap();
        stream.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        script(&mut Conn::new(stream));
    });
    (discovery, tcp, thread)
}

fn handshake(calibre: &mut Conn<TcpStream>) {
    let init = json!({ "serverProtocolVersion": 1, "passwordChallenge": "", "currentLibraryName": "Books" });
    calibre.send(Op::GetInitializationInfo, &init).unwrap();
    assert_eq!(calibre.read_frame().unwrap().unwrap().op, Some(Op::Ok));
    // Asked only once the password is accepted: the device is connected.
    calibre.send(Op::GetDeviceInformation, &json!({})).unwrap();
    assert_eq!(calibre.read_frame().unwrap().unwrap().op, Some(Op::Ok));
}

#[test]
fn finds_calibre_and_runs_the_session_until_calibre_ejects() {
    let markers = tempfile::tempdir().unwrap();
    let calls = Calls::default();
    let (discovery, _, calibre) = calibre(|calibre| {
        handshake(calibre);
        calibre.send(Op::Noop, &json!({ "ejecting": true })).unwrap();
        assert_eq!(calibre.read_frame().unwrap().unwrap().op, Some(Op::Ok));
    });
    let connection = start(platform(markers.path(), vec![discovery], &calls), "");
    let status = wait_for(&connection, |s| matches!(s.phase, Phase::Ended(_)));
    calibre.join().unwrap();
    assert_eq!(status.phase, Phase::Ended(End::Ejected));
    assert_eq!((status.host.as_deref(), status.library.as_deref()), (Some("desk"), Some("Books")));
    // The discovery port was open only while searching, and nothing marks it
    // open now.
    assert_eq!(*calls.lock().unwrap(), ["awake", "open", "close"]);
    assert!(!markers.path().join(FIREWALL_MARKER).exists());
}

#[test]
fn closing_the_screen_disconnects_at_once() {
    let markers = tempfile::tempdir().unwrap();
    let calls = Calls::default();
    let (_, tcp, calibre) = calibre(|calibre| {
        handshake(calibre);
        // Waits for calibre's next request; the device hangs up instead.
        assert!(calibre.read_frame().unwrap().is_none(), "the device kept the connection");
    });
    let connection = start(platform(markers.path(), Vec::new(), &calls), &format!("127.0.0.1:{}", tcp.port()));
    wait_for(&connection, |s| s.library.is_some());
    let started = Instant::now();
    drop(connection);
    calibre.join().unwrap();
    assert!(started.elapsed() < Duration::from_secs(2));
    // A typed address needs no search, so no firewall change.
    assert_eq!(*calls.lock().unwrap(), ["awake"]);
}

#[test]
fn says_when_calibre_isnt_there_and_tries_again() {
    let markers = tempfile::tempdir().unwrap();
    let calls = Calls::default();
    // Two of calibre's ports, with nobody answering, noting when hellos come.
    let ports = [(); 2].map(|()| UdpSocket::bind("127.0.0.1:0").unwrap());
    let targets: Vec<SocketAddr> = ports.iter().map(|p| p.local_addr().unwrap()).collect();
    let heard: Vec<_> = ports
        .into_iter()
        .map(|port| {
            std::thread::spawn(move || {
                port.recv(&mut [0; 16]).unwrap();
                Instant::now()
            })
        })
        .collect();
    let searching = || {
        let mut searching = platform(markers.path(), targets.clone(), &calls);
        searching.search = Duration::from_millis(300);
        searching
    };
    let first = searching();
    let wifi = first.wifi.clone();
    let connection = start(first, "");
    wait_for(&connection, |s| s.phase == Phase::NotFound);
    // Nothing is connected: Wi-Fi is let go and sleep no longer put off.
    assert!(!wifi.held());
    // Spaced, not a burst: access points drop a burst's first packets.
    let mut heard = heard.into_iter().map(|h| h.join().unwrap());
    let (a, b) = (heard.next().unwrap(), heard.next().unwrap());
    assert!(b.duration_since(a) >= GAP - Duration::from_millis(50), "{:?}", b.duration_since(a));
    // Try again is a new connection, which searches again.
    let connection = start(searching(), "");
    wait_for(&connection, |s| s.phase == Phase::NotFound);
    assert_eq!(*calls.lock().unwrap(), ["awake", "open", "close", "awake", "open", "close"]);

    let closed = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
    let calls = Calls::default();
    let connection = start(platform(markers.path(), Vec::new(), &calls), &closed.to_string());
    wait_for(&connection, |s| s.phase == Phase::Failed(Failure::Connect));
    let connection = start(platform(markers.path(), Vec::new(), &calls), "no such host:80");
    wait_for(&connection, |s| s.phase == Phase::Failed(Failure::Address));
}

#[test]
fn a_new_connection_opens_the_device_after_the_last_one_dropped_it() {
    let markers = tempfile::tempdir().unwrap();
    let calls = Calls::default();
    let order: Arc<Mutex<Vec<&'static str>>> = Default::default();
    let devices: &'static Mutex<()> = Box::leak(Box::new(Mutex::new(())));
    let connect = |name: &'static str, on_drop: Option<OnDrop>| {
        let (_, tcp, calibre) = calibre(|calibre| {
            handshake(calibre);
            let _ = calibre.read_frame();
        });
        let mut platform = platform(markers.path(), Vec::new(), &calls);
        platform.devices = devices;
        let order = order.clone();
        let mut on_drop = on_drop;
        let open = move |events| {
            order.lock().unwrap().push(name);
            let mut device = Fake::default();
            device.forward = Some(events);
            device.on_drop = on_drop.take();
            Ok(device)
        };
        let connection = Connection::start(platform, format!("127.0.0.1:{}", tcp.port()), open, Waker::new(|| {}));
        wait_for(&connection, |s| s.library.is_some());
        (connection, calibre)
    };
    // The first device is still saving when its screen closes.
    let saved = order.clone();
    let slow_save = OnDrop(Box::new(move || {
        std::thread::sleep(Duration::from_millis(300));
        saved.lock().unwrap().push("first saved");
    }));
    let (first, first_calibre) = connect("first opened", Some(slow_save));
    drop(first);
    let (_second, _) = connect("second opened", None);
    first_calibre.join().unwrap();
    assert_eq!(*order.lock().unwrap(), ["first opened", "first saved", "second opened"]);
}

#[test]
fn reads_calibres_reply_and_typed_addresses() {
    let reply = |text: &str| parse_reply(text.as_bytes());
    assert_eq!(reply("calibre wireless device client (on desk);8080,9090"), Some(("desk".into(), 9090)));
    assert_eq!(reply("calibre wireless device client (on my (pc));,9191"), Some(("my (pc)".into(), 9191)));
    assert_eq!(reply("calibre wireless device client (on desk);8080,"), None);
    assert_eq!(reply("hello"), None);

    let broadcast = subnet_broadcast(Ipv4Addr::new(192, 168, 27, 6), Ipv4Addr::new(255, 255, 255, 0));
    assert_eq!(broadcast, Ipv4Addr::new(192, 168, 27, 255));

    assert_eq!(parse_address("192.168.1.5"), Some(("192.168.1.5".into(), DEFAULT_PORT)));
    assert_eq!(parse_address(" desk.lan:9191 "), Some(("desk.lan".into(), 9191)));
    assert_eq!(parse_address("[fe80::1]:9191"), Some(("fe80::1".into(), 9191)));
    assert_eq!(parse_address("fe80::1"), Some(("fe80::1".into(), DEFAULT_PORT)));
    for bad in ["", ":9090", "desk:0", "[::1]:0", "desk:port", "a/b", "[desk]:9090"] {
        assert_eq!(parse_address(bad), None, "{bad}");
    }
}
