use super::*;
use crate::geom::Point;
use crate::platform::wifi::Keeper;
use crate::platform::wifi::tests::FakeRadio;
use crate::ui::theme::Theme;
use std::io::Read;
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

const SCREEN: Rect = Rect { x: 0, y: 0, w: 1272, h: 1696 };

fn with_cx<R>(t: &Theme, f: impl FnOnce(&mut EventCx) -> R) -> R {
    let mut cx = EventCx {
        theme: t,
        screen: SCREEN,
        now: std::time::Instant::now(),
        battery: None,
        toast: &mut None,
        forced: &mut vec![],
        needs_redraw: &mut false,
        swipe: &mut None,
        dark: false,
        l10n: L10n::default(),
    };
    f(&mut cx)
}

fn tap(screen: &mut CalibreScreen, point: Point, t: &Theme) -> Action {
    with_cx(t, |cx| {
        screen.on_gesture(Gesture::Down(point), cx);
        screen.on_gesture(Gesture::Tap(point), cx)
    })
}

/// Wi-Fi that joins a network at once, and no search.
fn platform(markers: PathBuf) -> Platform {
    Platform {
        wifi: Arc::new(Keeper::new(FakeRadio::new(true), false)),
        postpone_sleep: Box::new(|| Ok(())),
        postpone_every: Duration::from_secs(60),
        firewall: Box::new(|_| {}),
        markers,
        discovery_port: 0,
        calibre: Box::new(Vec::new),
        search: Duration::from_secs(1),
        network_wait: Duration::from_secs(1),
        devices: Box::leak(Box::new(std::sync::Mutex::new(()))),
    }
}

#[test]
fn each_state_says_what_happened_and_offers_try_again_once_stopped() {
    let l10n = L10n::default();
    let status =
        |phase| Status { phase, host: Some("laptop".into()), library: Some("Books".into()), ..Status::default() };
    let library = || Phase::Failed(Failure::Library("No room.".into()));
    let cases = [
        (status(Phase::Searching), false, "Looking for calibre…", false),
        (status(Phase::Connecting), false, "Connecting to laptop…", false),
        (status(Phase::Connected), false, "Connected to “Books”", false),
        (status(Phase::NotFound), false, "Calibre not found", true),
        (status(library()), false, "Can’t receive books", true),
        (status(Phase::Ended(End::WrongPassword)), false, "Wrong password", true),
        (status(Phase::Ended(End::Busy("Kobo".into()))), false, "Calibre is busy", true),
        // Sleep stopped a connected session.
        (status(Phase::Connected), true, "Disconnected", true),
    ];
    for (status, slept, heading, again) in cases {
        assert_eq!(message(&status, slept, false, l10n).0, heading, "{:?}", status.phase);
        assert_eq!(has_again(&status, slept), again, "{:?}", status.phase);
    }
    assert_eq!(message(&status(library()), false, false, l10n).1, "No room.");
    let (_, busy) = message(&status(Phase::Ended(End::Busy("Kobo".into()))), false, false, l10n);
    assert!(busy.contains("Kobo"), "{busy}");
}

#[test]
fn done_disconnects_from_calibre() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("books");
    std::fs::create_dir_all(&root).unwrap();
    let store = Store::at(dir.path().join("data"));
    let calibre = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = calibre.local_addr().unwrap().to_string();
    store
        .update_settings(|s| {
            s.library_folders = Some(vec![root.clone()]);
            s.calibre.address = address;
        })
        .unwrap();
    let t = Theme::for_dpi(300);
    let markers = dir.path().join("markers");
    let make = Box::new(move |_: &Store| platform(markers.clone()));
    let mut screen = CalibreScreen::with_platform(&t, SCREEN, store, Waker::new(|| {}), make, None);
    let (mut verso, _) = calibre.accept().unwrap();

    let done = screen.done.rect().center();
    assert!(matches!(tap(&mut screen, done, &t), Action::Pop));
    verso.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    assert_eq!(verso.read(&mut [0; 1]).unwrap(), 0, "Verso hung up");
}
#[test]
fn try_again_uses_the_address_settings_hold_now_and_sleep_keeps_why_it_stopped() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("books");
    std::fs::create_dir_all(&root).unwrap();
    let store = Store::at(dir.path().join("data"));
    let closed = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().to_string();
    store
        .update_settings(|s| {
            s.library_folders = Some(vec![root.clone()]);
            s.calibre.address = closed;
        })
        .unwrap();
    let t = Theme::for_dpi(300);
    let markers = dir.path().join("markers");
    let make = Box::new(move |_: &Store| platform(markers.clone()));
    let mut screen = CalibreScreen::with_platform(&t, SCREEN, store.clone(), Waker::new(|| {}), make, None);
    let started = std::time::Instant::now();
    while screen.status.phase != Phase::Failed(Failure::Connect) {
        assert!(started.elapsed() < Duration::from_secs(5), "{:?}", screen.status.phase);
        std::thread::sleep(Duration::from_millis(20));
        screen.refresh();
    }
    // Sleeping after the attempt stopped doesn't hide why it did.
    screen.on_sleep();
    assert!(!screen.slept && screen.has_again());

    let calibre = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = calibre.local_addr().unwrap().to_string();
    store.update_settings(|s| s.calibre.address = address).unwrap();
    let again = screen.again.rect().center();
    tap(&mut screen, again, &t);
    calibre.set_nonblocking(true).unwrap();
    let started = std::time::Instant::now();
    while calibre.accept().is_err() {
        assert!(started.elapsed() < Duration::from_secs(5), "Try again kept the old address");
        std::thread::sleep(Duration::from_millis(20));
    }
}
