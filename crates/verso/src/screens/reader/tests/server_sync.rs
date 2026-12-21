//! Progress sync's triggers: pulls carry the open's generation, close and
//! sleep never wait on the network, and turning sync on or off in Settings
//! reaches the open book.
use super::*;
use crate::sync::service::tests::{Setup, setup_with};
use crate::sync::service::{Offline, Reach, Trigger};
use crate::sync::{Config, Direction};

/// A reader for the setup's book, opened with `generation`, with the
/// service's progress sync settings, On.
fn sync_reader(t: &Setup, generation: u64) -> Reader {
    let (worker, _commands) = Worker::recording_stub();
    let store = Store::at(t.data.clone()).with_sync(t.service.clone());
    let mut settings = with_bars(false, false);
    settings.progress_sync = Config { on: true, ..t.config.lock().unwrap().clone() };
    let id = t.book.id.clone();
    let mut reader = Reader::new(
        Rect::new(0, 0, 600, 800),
        150,
        Rc::new(worker),
        store,
        id,
        generation,
        settings,
        vec![],
        Position::default(),
    );
    reader.start_sync(&t.book.path, &BookState::default());
    reader
}

/// Shows page `number` and lets the frame reach the screen.
fn present(reader: &mut Reader, number: usize) {
    reader.shown = Some(test_page(reader.bars.opened, number));
    reader.after_present();
}

#[test]
fn a_stale_reply_after_closing_is_dropped() {
    let t = setup_with(Some(Direction::Automatic), Box::new(|_, _, _| Ok(None)));
    t.record("PHONE", 500);
    let mut first = sync_reader(&t, 1);
    present(&mut first, 0);
    t.service.wait_idle();
    first.close().unwrap();
    // The book opens again before the first open took its reply.
    let mut again = sync_reader(&t, 2);
    test_cx(&Theme::for_dpi(150), |cx| again.receive_sync(cx));
    assert!(again.sync.pulled.is_none(), "the first open's reply is dropped");
    present(&mut again, 0);
    t.service.wait_idle();
    test_cx(&Theme::for_dpi(150), |cx| again.receive_sync(cx));
    let waiting = match again.offer.waiting() {
        Some(super::offer::Source::Server(remote, _)) => Some(remote.device_id.as_str()),
        _ => None,
    };
    assert_eq!(waiting, Some("PHONE"), "offered on the page it opened at");
}

#[test]
fn turning_sync_on_or_off_in_settings_reaches_the_open_book() {
    let t = setup_with(Some(Direction::Manual), Box::new(|_, _, _| Ok(None)));
    let mut reader = sync_reader(&t, 4);
    reader.book_path = Some(t.book.path.clone());
    let mut saved = reader.settings.clone();
    saved.progress_sync.on = false;
    reader.sync_settings(&saved);
    assert_eq!(t.service.open(), None, "Sync now no longer checks it");
    saved.progress_sync.on = true;
    reader.sync_settings(&saved);
    assert_eq!(t.service.open().map(|(book, generation)| (book.id, generation)), Some((t.book.id.clone(), 4)));
}

/// *Sync now* from over the reader sends the page on screen, in Manual too,
/// even the one the book opened at; a phone that read further and that we
/// haven't seen still stops the send, and its position is offered instead.
#[test]
fn sync_now_sends_the_page_on_screen_unless_another_device_read_further() {
    let t = setup_with(Some(Direction::Manual), Box::new(|_, _, _| Ok(None)));
    t.record("PHONE", 500);
    let mut reader = sync_reader(&t, 1);
    let sync_now = |expected: Result<(), crate::sync::SyncError>| {
        let id = t.service.ask(crate::sync::service::Asker::Drawer, crate::sync::service::Ask::SyncNow);
        t.service.wait_idle();
        assert_eq!(t.service.answer(id), Some(expected.clone()));
        assert_eq!(t.service.status().last.unwrap().1, expected);
    };
    present(&mut reader, 0);
    sync_now(Err(crate::sync::SyncError::Conflict));
    assert_eq!(t.fake.requests(), ["GET a.epub", "GET a.epub"], "refused: read, not overwritten");
    test_cx(&Theme::for_dpi(150), |cx| reader.receive_sync(cx));
    let Some(super::offer::Source::Server(remote, _)) = reader.offer.waiting() else {
        panic!("the refused position should still be offered");
    };
    assert_eq!(remote.device_id, "PHONE");
    // Stay here, then the phone re-sends the same position at a later time.
    reader.record_sync_seen(&remote.clone());
    t.record("PHONE", 600);
    sync_now(Ok(()));
    present(&mut reader, 1);
    sync_now(Ok(()));
    let sent: Vec<_> = t.fake.requests().into_iter().filter(|r| r.starts_with("PUT")).collect();
    assert_eq!(sent, ["PUT a.epub page-0", "PUT a.epub page-1"], "the unmoved page too");
}

/// With checking Manual and sending Automatic, the wake sends what a
/// sleep with Wi-Fi off left waiting.
#[test]
fn sending_alone_sends_on_wake() {
    let reach: Box<Reach> = Box::new(|trigger, _, _| if trigger == Trigger::Sleep { Err(Offline) } else { Ok(None) });
    let t = setup_with(Some(Direction::Automatic), reach);
    t.config.lock().unwrap().check = Direction::Manual;
    let mut reader = sync_reader(&t, 1);
    present(&mut reader, 0);
    present(&mut reader, 1);
    reader.on_sleep();
    t.service.wait_idle();
    assert!(t.fake.requests().is_empty(), "nothing sent at sleep");
    reader.sync_on_wake();
    present(&mut reader, 1);
    t.service.wait_idle();
    assert_eq!(t.fake.requests(), ["GET a.epub", "PUT a.epub page-1", "GET a.epub"]);
}

/// With checking Manual, the record that stopped a send at close shows on
/// the card at the next open, and one that stopped it at sleep in the pill
/// after the wake: the reader asks and the service answers from memory.
#[test]
fn a_refusal_shows_at_the_next_open_or_wake_without_checking() {
    let server = |reader: &Reader| match reader.offer.waiting() {
        Some(super::offer::Source::Server(remote, _)) => Some(remote.device_id.clone()),
        _ => reader.sync.pulled.as_ref().map(|(remote, _)| remote.device_id.clone()),
    };
    for at_sleep in [false, true] {
        let t = setup_with(Some(Direction::Automatic), Box::new(|_, _, _| Ok(None)));
        t.config.lock().unwrap().check = Direction::Manual;
        t.record("PHONE", 500);
        let mut reader = sync_reader(&t, 1);
        present(&mut reader, 0);
        present(&mut reader, 1);
        if at_sleep {
            reader.on_sleep();
        } else {
            reader.close().unwrap();
            reader = sync_reader(&t, 2);
        }
        t.service.wait_idle();
        assert_eq!(t.fake.requests(), ["GET a.epub"], "refused, at_sleep {at_sleep}");
        test_cx(&Theme::for_dpi(150), |cx| reader.receive_sync(cx));
        assert_eq!(server(&reader), None, "nothing offered before the next moment, at_sleep {at_sleep}");
        if at_sleep {
            reader.sync_on_wake();
        }
        present(&mut reader, 1);
        t.service.wait_idle();
        test_cx(&Theme::for_dpi(150), |cx| reader.receive_sync(cx));
        assert_eq!(t.fake.requests(), ["GET a.epub"], "answered from memory, at_sleep {at_sleep}");
        assert_eq!(server(&reader).as_deref(), Some("PHONE"), "at_sleep {at_sleep}");
        assert_eq!(reader.offer.waiting().is_some(), !at_sleep, "the card at an open, the pill after a wake");
    }
}

/// A page whose send was refused goes out at close once the reader stayed on
/// it over the offer. One that was sent doesn't go again over a phone that
/// read on since.
#[test]
fn staying_sends_the_refused_page_at_close() {
    for refused in [true, false] {
        let t = setup_with(Some(Direction::Automatic), Box::new(|_, _, _| Ok(None)));
        let mut reader = sync_reader(&t, 1);
        present(&mut reader, 0);
        t.service.wait_idle();
        present(&mut reader, 1);
        if refused {
            t.record("PHONE", 5000);
        }
        reader.on_sleep();
        t.service.wait_idle();
        if !refused {
            t.record("PHONE", 5000);
        }
        reader.sync_on_wake();
        present(&mut reader, 1);
        t.service.wait_idle();
        test_cx(&Theme::for_dpi(150), |cx| reader.receive_sync(cx));
        let (remote, _) = reader.sync.pulled.clone().expect("waits for the pill");
        reader.record_sync_seen(&remote);
        let before = t.fake.requests().len();
        reader.close().unwrap();
        t.service.wait_idle();
        let sent = t.fake.requests()[before..].iter().any(|r| r == "PUT a.epub page-1");
        assert_eq!(sent, refused, "refused {refused}");
    }
}

/// While reading, a page goes out once `send_every` minutes have passed
/// (never at 0), and a new interval restarts the timer.
#[test]
fn reading_sends_every_send_every_minutes() {
    fn show(reader: &mut Reader, number: usize, at: Instant) {
        reader.shown = Some(test_page(1, number));
        reader.sync_presented(at);
    }
    let puts = |t: &Setup| {
        t.service.wait_idle();
        t.fake.requests().iter().filter(|r| r.starts_with("PUT")).count()
    };
    let (start, minute, second) = (Instant::now(), Duration::from_secs(60), Duration::from_secs(1));
    let reader_every = |minutes| {
        let t = setup_with(Some(Direction::Automatic), Box::new(|_, _, _| Ok(None)));
        t.config.lock().unwrap().send_every = minutes;
        let mut reader = sync_reader(&t, 1);
        show(&mut reader, 0, start);
        (t, reader)
    };
    let (t, mut reader) = reader_every(0);
    show(&mut reader, 1, start + 60 * minute);
    assert_eq!(puts(&t), 0, "never at 0");

    let (t, mut reader) = reader_every(1);
    show(&mut reader, 1, start + minute - second);
    assert_eq!(puts(&t), 0, "not before a minute");
    show(&mut reader, 2, start + minute);
    assert_eq!(puts(&t), 1, "the first page after a minute");
    // Five minutes from the next page shown after the change.
    let mut saved = reader.settings.clone();
    saved.progress_sync.send_every = 5;
    reader.sync_settings(&saved);
    let changed = start + 90 * second;
    show(&mut reader, 3, changed);
    show(&mut reader, 4, changed + 5 * minute - second);
    assert_eq!(puts(&t), 1, "restarted at the change");
    show(&mut reader, 5, changed + 5 * minute);
    assert_eq!(puts(&t), 2);
}

#[test]
fn sleep_and_close_return_without_waiting_on_the_network() {
    // Wi-Fi never comes: each request waits until the test lets it go.
    let (release, gate) = std::sync::mpsc::channel::<()>();
    let gate = std::sync::Mutex::new(gate);
    let reach: Box<Reach> = Box::new(move |_, _, _| {
        let _ = gate.lock().unwrap().recv_timeout(Duration::from_secs(10));
        Err(Offline)
    });
    let t = setup_with(Some(Direction::Automatic), reach);
    let mut reader = sync_reader(&t, 1);
    present(&mut reader, 0);
    let started = Instant::now();
    present(&mut reader, 1);
    reader.on_sleep();
    present(&mut reader, 2);
    reader.close().unwrap();
    assert!(started.elapsed() < Duration::from_secs(2), "{:?}", started.elapsed());
    for _ in 0..3 {
        release.send(()).unwrap();
    }
    t.service.wait_idle();
    assert!(t.fake.requests().is_empty());
    let pending = t.state().pending;
    assert_eq!(pending.get("a").map(|l| l.position.0.as_str()), Some("page-2"), "both queued; the newest kept");
}

/// Quitting queues the moved page without reaching for the network, and
/// it is saved for the next launch to send.
#[test]
fn quitting_queues_the_page_for_the_next_launch() {
    let reach: Box<Reach> = Box::new(|_, _, _| panic!("quitting reached for the network"));
    let t = setup_with(Some(Direction::Automatic), reach);
    // No check at the open: only quitting could reach.
    t.config.lock().unwrap().check = Direction::Manual;
    let mut reader = sync_reader(&t, 1);
    present(&mut reader, 0);
    present(&mut reader, 1);
    reader.on_quit().unwrap();
    assert!(t.service.wait_idle_for(Duration::from_secs(5)));
    let pending = t.state().pending;
    assert_eq!(pending.get("a").map(|l| l.position.0.as_str()), Some("page-1"));
}

/// Closing on the same page after an offline reading push still flushes what
/// is pending and holds Wi-Fi under the Wi-Fi rule.
#[test]
fn close_on_same_page_flushes_after_an_offline_reading_push() {
    use crate::platform::wifi::{Radio, tests::FakeRadio};
    let (radio, keeper) = FakeRadio::auto_keeper();
    let (wifi, link) = (keeper.clone(), radio.clone());
    let reach: Box<Reach> = Box::new(move |trigger, battery, rule| {
        crate::sync::service::reach(&wifi, &|| link.link(), Duration::from_secs(5), trigger, battery, rule)
    });
    let t = setup_with(Some(Direction::Automatic), reach);
    {
        let mut cfg = t.config.lock().unwrap();
        cfg.check = Direction::Manual;
        cfg.send_every = 1;
    }
    let mut reader = sync_reader(&t, 1);
    let start = Instant::now();
    reader.shown = Some(test_page(1, 0));
    reader.sync_presented(start);
    // Reading push after 1 min: Wi-Fi is off and Reading never holds Wi-Fi.
    reader.shown = Some(test_page(1, 1));
    reader.sync_presented(start + Duration::from_secs(60));
    t.service.wait_idle();
    assert!(radio.calls().is_empty() && t.fake.requests().is_empty(), "reading push stayed offline");
    assert!(t.state().pending.contains_key("a"), "queued in pending");
    // Close without turning another page: must flush pending and hold Wi-Fi.
    reader.close().unwrap();
    t.service.wait_idle();
    assert_eq!(radio.calls(), ["wifi true"], "close holds Wi-Fi to flush");
    assert_eq!(t.fake.requests(), ["GET a.epub", "PUT a.epub page-1", "GET a.epub"]);
    assert!(t.state().pending.is_empty());
}

/// A reader for the setup's book with its annotations service running, sync
/// Off: edits save to the setup's folder through the real worker.
fn annotated_reader(t: &Setup) -> Reader {
    let (worker, _commands) = Worker::recording_stub();
    let store = Store::at(t.data.clone()).with_sync(t.service.clone());
    let mut settings = with_bars(false, false);
    settings.progress_sync = t.config.lock().unwrap().clone();
    let mut reader = Reader::new(
        Rect::new(0, 0, 600, 800),
        300,
        Rc::new(worker),
        store,
        "a".into(),
        1,
        settings,
        vec![],
        Position::default(),
    );
    let mut book = crate::library::selection_tests::book(1);
    book.id = "a".into();
    book.annotation_id = "ann-a".into();
    book.path = t.book.path.clone();
    reader.annotations(book, &BookState::default());
    let deadline = Instant::now() + Duration::from_secs(5);
    while !reader.annotations.ready {
        assert!(Instant::now() < deadline, "the annotations didn't load");
        test_cx(&Theme::for_dpi(150), |cx| reader.on_background(cx));
        std::thread::sleep(Duration::from_millis(2));
    }
    reader
}

fn a_highlight() -> crate::annotations::Annotation {
    crate::annotations::Annotation {
        version: 1,
        kind: crate::annotations::Kind::Highlight,
        style: crate::annotations::Style::Highlight,
        color: crate::annotations::Color::Yellow,
        id: "h1".into(),
        book: "ann-a".into(),
        fingerprint: String::new(),
        range: crate::document::TextRange {
            start: Position("/body/DocFragment[1]/p[1]/text().0".into()),
            end: Position("/body/DocFragment[1]/p[1]/text().5".into()),
        },
        quotation: "A quote".into(),
        created: "2026-11-15 03:08:00 UTC".into(),
        chapter: "Chapter".into(),
        note: None,
        provenance: None,
    }
}

fn due_books(t: &Setup) -> Vec<String> {
    crate::sync::clippings::ClippingsState::load(&crate::sync::clippings::ClippingsState::path(&t.data))
        .unwrap()
        .due
        .into_iter()
        .collect()
}

/// A saved highlight edit marks its book due with sync Off and no network.
#[test]
fn a_saved_edit_marks_its_book_due_with_sync_off() {
    let t = setup_with(None, Box::new(|_, _, _| Ok(None)));
    let mut reader = annotated_reader(&t);
    reader.annotations.add(a_highlight()).unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while reader.annotations.pending {
        assert!(Instant::now() < deadline, "the save didn't finish");
        test_cx(&Theme::for_dpi(150), |cx| reader.on_background(cx));
        std::thread::sleep(Duration::from_millis(2));
    }
    t.service.wait_idle();
    assert_eq!(due_books(&t), ["a"]);
    assert!(t.fake.requests().is_empty(), "marking due needs no network");
}

/// Stopping before a save's reply is read still marks the book due, after the
/// flush in save_all saved it.
#[test]
fn close_sleep_and_quit_mark_a_book_whose_save_was_never_read() {
    type Stop = fn(&mut Reader);
    let stops: [(&str, Stop); 3] =
        [("close", |r| r.close().unwrap()), ("sleep", |r| r.on_sleep()), ("quit", |r| r.on_quit().unwrap())];
    for (name, stop) in stops {
        let t = setup_with(None, Box::new(|_, _, _| Ok(None)));
        let mut reader = annotated_reader(&t);
        reader.annotations.add(a_highlight()).unwrap();
        stop(&mut reader);
        t.service.wait_idle();
        assert_eq!(due_books(&t), ["a"], "{name}");
    }
}

/// Sleep on the page last sent flushes what a reading push left pending
/// instead of pushing the page again.
#[test]
fn sleep_on_an_unmoved_page_flushes() {
    let reach: Box<Reach> = Box::new(|trigger, _, _| if trigger == Trigger::Reading { Err(Offline) } else { Ok(None) });
    let t = setup_with(Some(Direction::Automatic), reach);
    {
        let mut cfg = t.config.lock().unwrap();
        cfg.check = Direction::Manual;
        cfg.send_every = 1;
    }
    let mut reader = sync_reader(&t, 1);
    let start = Instant::now();
    reader.shown = Some(test_page(1, 0));
    reader.sync_presented(start);
    reader.shown = Some(test_page(1, 1));
    reader.sync_presented(start + Duration::from_secs(60));
    t.service.wait_idle();
    assert!(t.state().pending.contains_key("a"), "the reading push stayed offline");
    reader.on_sleep();
    t.service.wait_idle();
    assert_eq!(t.fake.requests(), ["GET a.epub", "PUT a.epub page-1", "GET a.epub"]);
    assert!(t.state().pending.is_empty(), "sleep's flush sent it");
}
