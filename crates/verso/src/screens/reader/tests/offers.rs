//! Offers on open: KOReader's check and the server's position, the card
//! and the jumps it offers.

use super::*;
use crate::document::thread::LocateRequest;

fn koreader_progress(position: &str) -> crate::koreader::Progress {
    crate::koreader::Progress {
        position: Position(position.into()),
        percent: 0.6,
        status: crate::koreader::Status::Reading,
        modified: KOREADER_AT,
        status_day: None,
    }
}

/// A reader waiting for the KOReader check, its book open on page 1.
fn koreader_reader(name: &str, theme: &Theme) -> (Reader, std::sync::mpsc::Receiver<Command>) {
    opened_reader(name, theme, true)
}

/// A reader with its book open on page 1 of 20; `koreader`: waiting for
/// the KOReader check.
fn opened_reader(name: &str, theme: &Theme, koreader: bool) -> (Reader, std::sync::mpsc::Receiver<Command>) {
    let (mut r, commands) = test_reader(name);
    r.offer = offer::Check::new(&BookState::default(), koreader);
    test_cx(theme, |cx| {
        r.receive(
            Reply::Opened {
                columns: 1,
                contents_pending: false,
                generation: 1,
                metadata: Metadata::default(),
                toc: Default::default(),
                page_map: Default::default(),
                pages: 20,
                current: 0,
                part: 0,
                pdf: None,
                lost: false,
                flows: vec![],
                starts: vec![],
            },
            cx,
        );
        r.receive(Reply::Page(test_page(1, 0)), cx);
    });
    (r, commands)
}

fn locate_sent(commands: &std::sync::mpsc::Receiver<Command>) -> Option<(LocateRequest, Position)> {
    commands.try_iter().find_map(|c| match c {
        Command::Locate { request, position } => Some((request, position)),
        _ => None,
    })
}

/// When KOReader's position was saved in `koreader_progress`.
const KOREADER_AT: u64 = 1_763_800_000;

/// The server's record from a phone, a minute newer than KOReader's.
fn remote(position: Option<&str>, percent: f64) -> crate::sync::Remote {
    crate::sync::Remote {
        position: position.map(|p| Position(p.into())),
        percent: Some(percent),
        device: "Phone".into(),
        device_id: "PHONE".into(),
        timestamp: KOREADER_AT + 60,
        ..Default::default()
    }
}

fn sync_seen(r: &mut Reader) -> Option<crate::sync::Seen> {
    r.persistence.flush().unwrap();
    r.store.book("book").sync_seen
}

fn koreader_seen(r: &mut Reader) -> Option<crate::koreader::Seen> {
    r.persistence.flush().unwrap();
    r.store.book("book").koreader_seen
}

#[test]
fn koreader_card_offers_a_newer_position_and_stay_here_records_it() {
    let theme = Theme::for_dpi(150);
    let (mut r, commands) = koreader_reader("koreader-stay", &theme);
    assert!(r.busy(), "waiting for the I/O thread");
    test_cx(&theme, |cx| r.koreader_checked(Ok(Some((crate::koreader::OnOpen::Offer, koreader_progress("/k")))), cx));
    let (request, position) = locate_sent(&commands).expect("the book thread is asked for the page");
    assert_eq!((request.generation, position.0.as_str()), (1, "/k"));
    assert!(r.busy() && r.offer.card().is_none());
    test_cx(&theme, |cx| r.receive(Reply::Located { request, found: Some((9, 4500)) }, cx));
    let card = r.offer.card().expect("the card is up");
    assert_eq!(card.title, "KOReader: p. 10 · 45%");
    assert!(card.detail.ends_with("ahead of this page"), "{}", card.detail);
    assert!(!r.busy());
    assert!(r.card_visible());
    // The card covers the page: nothing is timed under it.
    let at = Moment::now();
    r.track_reading(at);
    r.stats.stop(Moment { mono: at.mono + Duration::from_secs(30), unix: at.unix + 30 });
    assert!(r.stats.sittings().is_empty());
    draw_reader(&mut r, &theme);
    let (stay, _) = r.offer.card().unwrap().buttons();
    tap_at(&mut r, &theme, stay.center());
    assert!(r.offer.card().is_none());
    assert_eq!(r.shown.as_ref().unwrap().number, 0, "staying here");
    assert!(commands.try_iter().all(|c| !matches!(c, Command::Position { .. })));
    assert_eq!(koreader_seen(&mut r), Some(koreader_progress("/k").seen()));
    remove_store("koreader-stay");
}

#[test]
fn koreader_card_go_there_jumps_with_the_way_back() {
    let theme = Theme::for_dpi(150);
    let (mut r, commands) = koreader_reader("koreader-go", &theme);
    test_cx(&theme, |cx| r.koreader_checked(Ok(Some((crate::koreader::OnOpen::Offer, koreader_progress("/k")))), cx));
    let (request, _) = locate_sent(&commands).unwrap();
    test_cx(&theme, |cx| r.receive(Reply::Located { request, found: Some((9, 4500)) }, cx));
    let (_, go) = r.offer.card().unwrap().buttons();
    tap_at(&mut r, &theme, go.center());
    assert!(r.offer.card().is_none());
    let (position, jump) = commands
        .try_iter()
        .find_map(|c| match c {
            Command::Position { position, jump, .. } => Some((position, jump)),
            _ => None,
        })
        .expect("Go there jumps");
    assert_eq!(position.0, "/k");
    test_cx(&theme, |cx| r.receive(Reply::Jumped { jump, page: test_page(1, 9) }, cx));
    assert_eq!(r.shown.as_ref().unwrap().number, 9);
    assert!(r.back_visible());
    assert_eq!(r.back_label(), "Back to p. 1");
    assert_eq!(koreader_seen(&mut r), Some(koreader_progress("/k").seen()));
    remove_store("koreader-go");
}

#[test]
fn koreader_page_turns_before_and_after_the_reply() {
    use crate::geom::Point;
    let theme = Theme::for_dpi(150);
    // Before: nothing shown and nothing recorded, so the next open asks again.
    let (mut r, commands) = koreader_reader("koreader-turn-before", &theme);
    test_cx(&theme, |cx| r.koreader_checked(Ok(Some((crate::koreader::OnOpen::Offer, koreader_progress("/k")))), cx));
    let (request, _) = locate_sent(&commands).unwrap();
    r.cache.insert(test_page(1, 1), (0, 0));
    tap_at(&mut r, &theme, Point::new(590, 400));
    assert_eq!(r.shown.as_ref().unwrap().number, 1);
    test_cx(&theme, |cx| r.receive(Reply::Located { request, found: Some((9, 4500)) }, cx));
    assert!(r.offer.card().is_none() && !r.busy());
    assert_eq!(koreader_seen(&mut r), None);
    remove_store("koreader-turn-before");
    // After: the card is up, and a page turn counts as Stay here.
    let (mut r, commands) = koreader_reader("koreader-turn-after", &theme);
    test_cx(&theme, |cx| r.koreader_checked(Ok(Some((crate::koreader::OnOpen::Offer, koreader_progress("/k")))), cx));
    let (request, _) = locate_sent(&commands).unwrap();
    test_cx(&theme, |cx| r.receive(Reply::Located { request, found: Some((9, 4500)) }, cx));
    assert!(r.offer.card().is_some());
    r.cache.insert(test_page(1, 1), (0, 0));
    tap_at(&mut r, &theme, Point::new(590, 400));
    assert_eq!(r.shown.as_ref().unwrap().number, 1, "the page still turns");
    assert!(r.offer.card().is_none());
    assert_eq!(koreader_seen(&mut r), Some(koreader_progress("/k").seen()));
    remove_store("koreader-turn-after");
    // A page button, and the menu, count as Stay here too.
    let (mut r, commands) = koreader_reader("koreader-menu", &theme);
    test_cx(&theme, |cx| r.koreader_checked(Ok(Some((crate::koreader::OnOpen::Offer, koreader_progress("/k")))), cx));
    let (request, _) = locate_sent(&commands).unwrap();
    test_cx(&theme, |cx| r.receive(Reply::Located { request, found: Some((9, 4500)) }, cx));
    tap_at(&mut r, &theme, Point::new(300, 400));
    assert!(matches!(r.overlay, Overlay::Menu(_)) && r.offer.card().is_none());
    assert_eq!(koreader_seen(&mut r), Some(koreader_progress("/k").seen()));
    remove_store("koreader-menu");
}

#[test]
fn positions_without_a_card_are_recorded() {
    let theme = Theme::for_dpi(150);
    // On the page shown: KOReader's, and the server's by position or by
    // its percentage alone (no lookup).
    let (mut r, commands) = koreader_reader("koreader-same-page", &theme);
    test_cx(&theme, |cx| r.koreader_checked(Ok(Some((crate::koreader::OnOpen::Offer, koreader_progress("/k")))), cx));
    let (request, _) = locate_sent(&commands).unwrap();
    test_cx(&theme, |cx| r.receive(Reply::Located { request, found: Some((0, 0)) }, cx));
    assert!(r.offer.card().is_none() && !r.busy());
    assert_eq!(koreader_seen(&mut r), Some(koreader_progress("/k").seen()));
    remove_store("koreader-same-page");
    for (name, phone) in [("server-same-page", remote(Some("/s"), 0.02)), ("server-same-percent", remote(None, 0.01))] {
        let (mut r, commands) = opened_reader(name, &theme, false);
        test_cx(&theme, |cx| r.offer_server(phone.clone(), 0, cx));
        if let Some((request, _)) = locate_sent(&commands) {
            test_cx(&theme, |cx| r.receive(Reply::Located { request, found: Some((0, 200)) }, cx));
        }
        assert!(r.offer.card().is_none() && !r.busy(), "{name}");
        assert_eq!(sync_seen(&mut r), Some(crate::sync::Seen::of(&phone)), "{name}");
        remove_store(name);
    }
    // The pill records a Readest position at most 3 pages behind the page
    // shown, and still offers one further behind.
    for (name, found_page, offered) in [("pill-readest-near", 1, false), ("pill-readest-far", 0, true)] {
        let (mut r, commands) = opened_reader(name, &theme, false);
        r.shown = Some(test_page(1, 4));
        let mut readest = remote(Some("/r"), 0.2);
        readest.device_id = "readest".into();
        readest.device = "Readest".into();
        test_cx(&theme, |cx| r.offer_server(readest.clone(), 0, cx));
        let (request, _) = locate_sent(&commands).expect("the pill's page is looked up");
        test_cx(&theme, |cx| r.receive(Reply::Located { request, found: Some((found_page, 2000)) }, cx));
        assert_eq!(r.sync.pill.is_some(), offered, "{name}");
        assert_eq!(sync_seen(&mut r), (!offered).then(|| crate::sync::Seen::of(&readest)), "{name}");
        remove_store(name);
    }
    // Exactly where Verso opened: recorded without asking the book thread.
    let (mut r, commands) = koreader_reader("koreader-record", &theme);
    test_cx(&theme, |cx| {
        r.koreader_checked(Ok(Some((crate::koreader::OnOpen::Record, koreader_progress("page-0")))), cx)
    });
    assert!(locate_sent(&commands).is_none() && !r.busy());
    assert_eq!(koreader_seen(&mut r), Some(koreader_progress("page-0").seen()));
    remove_store("koreader-record");
    // A relayout before the reply drops the check: nothing recorded.
    let (mut r, commands) = koreader_reader("koreader-relayout", &theme);
    test_cx(&theme, |cx| r.koreader_checked(Ok(Some((crate::koreader::OnOpen::Offer, koreader_progress("/k")))), cx));
    let (request, _) = locate_sent(&commands).unwrap();
    r.changed();
    assert!(!r.offer.busy());
    test_cx(&theme, |cx| r.receive(Reply::Located { request, found: Some((9, 4500)) }, cx));
    assert!(r.offer.card().is_none());
    assert_eq!(koreader_seen(&mut r), None);
    remove_store("koreader-relayout");
    // The read arriving before the book opens waits for it.
    let (mut r, commands) = test_reader("koreader-early");
    r.offer = offer::Check::new(&BookState::default(), true);
    test_cx(&theme, |cx| r.koreader_checked(Ok(Some((crate::koreader::OnOpen::Offer, koreader_progress("/k")))), cx));
    assert!(locate_sent(&commands).is_none() && r.busy());
    test_cx(&theme, |cx| {
        r.receive(
            Reply::Opened {
                columns: 1,
                contents_pending: false,
                generation: 1,
                metadata: Metadata::default(),
                toc: Default::default(),
                page_map: Default::default(),
                pages: 20,
                current: 0,
                part: 0,
                pdf: None,
                lost: false,
                flows: vec![],
                starts: vec![],
            },
            cx,
        )
    });
    assert!(locate_sent(&commands).is_some());
    remove_store("koreader-early");
}

#[test]
fn an_imported_position_not_in_the_book_says_so() {
    let theme = Theme::for_dpi(150);
    let opened = |lost| Reply::Opened {
        columns: 1,
        contents_pending: false,
        generation: 1,
        metadata: Metadata::default(),
        toc: Default::default(),
        page_map: Default::default(),
        pages: 20,
        current: 0,
        part: 0,
        pdf: None,
        lost,
        flows: vec![],
        starts: vec![],
    };
    let toast_for = |saved: &BookState, lost: bool| {
        let (mut r, _commands) = test_reader("koreader-lost");
        r.offer = offer::Check::new(saved, false);
        let mut toast = None;
        r.receive(
            opened(lost),
            &mut EventCx {
                theme: &theme,
                screen: Rect::new(0, 0, 600, 800),
                now: Instant::now(),
                toast: &mut toast,
                forced: &mut vec![],
                needs_redraw: &mut false,
                swipe: &mut None,
                battery: None,
                dark: false,
                l10n: L10n::default(),
            },
        );
        toast.map(|t| t.text)
    };
    let imported = BookState {
        position: Position("/k".into()),
        koreader_seen: Some(koreader_progress("/k").seen()),
        ..Default::default()
    };
    assert_eq!(
        toast_for(&imported, true).as_deref(),
        Some("Couldn't find your KOReader position. Opened at the start.")
    );
    assert_eq!(toast_for(&imported, false), None, "found");
    let own = BookState { position: Position("/v".into()), ..imported.clone() };
    assert_eq!(toast_for(&own, true), None, "Verso's own position falls back quietly, as before");
    remove_store("koreader-lost");
}

#[test]
fn the_koreader_check_runs_on_the_io_thread_only_when_the_setting_is_on() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Book.epub");
    std::fs::write(&path, b"book bytes").unwrap();
    std::fs::create_dir(dir.path().join("Book.sdr")).unwrap();
    std::fs::write(dir.path().join("Book.sdr/metadata.epub.lua"), "return { last_xpointer = '/k' }").unwrap();
    for on in [false, true] {
        let name = format!("koreader-setting-{on}");
        let (mut r, _commands) = test_reader(&name);
        r.settings.koreader_progress = on;
        let mut book = crate::library::selection_tests::book(1);
        book.path = path.clone();
        r.annotations(book, &BookState::default());
        assert_eq!(r.offer.busy(), on);
        // Everything the I/O thread sends up to the annotations it loads.
        let mut replies = vec![];
        let deadline = Instant::now() + Duration::from_secs(5);
        while !replies.iter().any(|r| matches!(r, crate::annotations::worker::Reply::Loaded(_))) {
            assert!(Instant::now() < deadline, "the I/O thread didn't load");
            replies.extend(r.annotations.service.as_ref().unwrap().drain());
            std::thread::sleep(Duration::from_millis(2));
        }
        let checked = replies.iter().find_map(|r| match r {
            crate::annotations::worker::Reply::Koreader(result) => Some(result.clone()),
            _ => None,
        });
        if on {
            let (found, progress) = checked.expect("checked first").unwrap().unwrap();
            assert_eq!((found, progress.position.0.as_str()), (crate::koreader::OnOpen::Offer, "/k"));
            assert!(matches!(replies[0], crate::annotations::worker::Reply::Koreader(_)));
        } else {
            assert!(checked.is_none(), "off: the sidecar isn't looked at");
        }
        drop(r);
        remove_store(&name);
    }
}

#[test]
fn a_server_offer_shows_the_card_while_on_the_opened_page() {
    use crate::geom::Point;
    let theme = Theme::for_dpi(150);
    let phone = remote(Some("/s"), 0.45);
    let (mut r, commands) = opened_reader("server-card", &theme, false);
    test_cx(&theme, |cx| r.offer_server(phone.clone(), 0, cx));
    let (request, position) = locate_sent(&commands).expect("the book thread is asked for the page");
    assert_eq!(position.0, "/s");
    test_cx(&theme, |cx| r.receive(Reply::Located { request, found: Some((9, 4500)) }, cx));
    assert_eq!(r.offer.card().expect("the card is up").title, "Phone: p. 10 · 45%");
    assert!(r.card_visible());
    draw_reader(&mut r, &theme);
    let (stay, _) = r.offer.card().unwrap().buttons();
    tap_at(&mut r, &theme, stay.center());
    assert!(r.offer.card().is_none());
    assert_eq!(sync_seen(&mut r), Some(crate::sync::Seen::of(&phone)));
    remove_store("server-card");
    // After a page turn, or a wake, the pill offers it, unrecorded.
    for (name, woke) in [("server-turned", false), ("server-woke", true)] {
        let (mut r, commands) = opened_reader(name, &theme, false);
        if woke {
            r.sync_on_wake();
        } else {
            r.cache.insert(test_page(1, 1), (0, 0));
            tap_at(&mut r, &theme, Point::new(590, 400));
        }
        test_cx(&theme, |cx| r.offer_server(phone.clone(), 0, cx));
        assert!(r.offer.card().is_none(), "{name}");
        assert_eq!(r.sync.pulled.as_ref().map(|(remote, _)| remote), Some(&phone), "{name}");
        let (request, position) = locate_sent(&commands).expect("the pill's page is looked up");
        assert_eq!(position.0, "/s", "{name}");
        test_cx(&theme, |cx| r.receive(Reply::Located { request, found: Some((9, 4500)) }, cx));
        assert!(r.pill_visible(), "{name}");
        assert_eq!(r.pill_label(), "Phone: p. 10 · Go there", "{name}");
        assert_eq!(sync_seen(&mut r), None, "{name}");
        remove_store(name);
    }
}

/// A reader turned to page 2 with the phone's position on page 10 in the
/// pill, drawn.
fn reader_with_pill(name: &str, theme: &Theme) -> (Reader, std::sync::mpsc::Receiver<Command>, crate::sync::Remote) {
    let phone = remote(Some("/s"), 0.45);
    let (mut r, commands) = opened_reader(name, theme, false);
    r.cache.insert(test_page(1, 1), (0, 0));
    tap_at(&mut r, theme, crate::geom::Point::new(590, 400));
    test_cx(theme, |cx| r.offer_server(phone.clone(), 0, cx));
    let (request, _) = locate_sent(&commands).unwrap();
    test_cx(theme, |cx| r.receive(Reply::Located { request, found: Some((9, 4500)) }, cx));
    draw_reader(&mut r, theme);
    assert!(r.pill_visible());
    (r, commands, phone)
}

#[test]
fn the_pills_jump_and_its_dismissal_record_sync_seen() {
    use crate::geom::Point;
    let theme = Theme::for_dpi(150);
    // A tap jumps there, with the way back.
    let (mut r, commands, phone) = reader_with_pill("pill-go", &theme);
    let at = r.sync.rect.center();
    tap_at(&mut r, &theme, at);
    let (position, jump) = commands
        .try_iter()
        .find_map(|c| match c {
            Command::Position { position, jump, .. } => Some((position, jump)),
            _ => None,
        })
        .expect("the pill jumps");
    assert_eq!(position.0, "/s");
    test_cx(&theme, |cx| r.receive(Reply::Jumped { jump, page: test_page(1, 9) }, cx));
    assert!(r.sync.pill.is_none() && r.back_visible());
    assert_eq!(r.back_label(), "Back to p. 2");
    assert_eq!(sync_seen(&mut r), Some(crate::sync::Seen::of(&phone)));
    remove_store("pill-go");
    // The next page turn dismisses it.
    let (mut r, _commands, phone) = reader_with_pill("pill-turn", &theme);
    r.cache.insert(test_page(1, 2), (1, 0));
    tap_at(&mut r, &theme, Point::new(590, 400));
    assert_eq!(r.shown.as_ref().unwrap().number, 2, "the page still turns");
    assert!(r.sync.pill.is_none() && r.sync.pulled.is_none());
    assert_eq!(sync_seen(&mut r), Some(crate::sync::Seen::of(&phone)));
    remove_store("pill-turn");
    // So does its ×, without a jump or a turn.
    let (mut r, commands, phone) = reader_with_pill("pill-close", &theme);
    commands.try_iter().for_each(drop);
    let pill = r.sync.rect;
    tap_at(&mut r, &theme, Point::new(pill.right() - theme.target / 2, pill.center().y));
    assert!(!commands.try_iter().any(|c| matches!(c, Command::Position { .. })));
    assert_eq!((r.shown.as_ref().unwrap().number, r.target), (1, 1));
    assert!(r.sync.pill.is_none() && r.sync.pulled.is_none() && r.back.is_none());
    assert_eq!(sync_seen(&mut r), Some(crate::sync::Seen::of(&phone)));
    remove_store("pill-close");
}

#[test]
fn with_both_sources_the_newer_one_is_offered() {
    let theme = Theme::for_dpi(150);
    let koreader = || Ok(Some((crate::koreader::OnOpen::Offer, koreader_progress("/k"))));
    // KOReader's, then the server's newer one: the server's card.
    let (mut r, commands) = koreader_reader("both-server-newer", &theme);
    test_cx(&theme, |cx| r.koreader_checked(koreader(), cx));
    let (stale, _) = locate_sent(&commands).unwrap();
    test_cx(&theme, |cx| r.offer_server(remote(Some("/s"), 0.45), 0, cx));
    let (request, position) = locate_sent(&commands).unwrap();
    assert_eq!(position.0, "/s");
    test_cx(&theme, |cx| r.receive(Reply::Located { request: stale, found: Some((5, 2500)) }, cx));
    assert!(r.offer.card().is_none(), "KOReader's lookup is dropped");
    test_cx(&theme, |cx| r.receive(Reply::Located { request, found: Some((9, 4500)) }, cx));
    assert_eq!(r.offer.card().unwrap().title, "Phone: p. 10 · 45%");
    test_cx(&theme, |cx| r.offer_answer(offer::Answer::Stay, Some(cx)));
    assert_eq!((koreader_seen(&mut r), sync_seen(&mut r).is_some()), (None, true), "KOReader's isn't recorded");
    remove_store("both-server-newer");
    // KOReader's card, then an older one from the server: dropped.
    let (mut r, commands) = koreader_reader("both-server-older", &theme);
    test_cx(&theme, |cx| r.koreader_checked(koreader(), cx));
    let (request, _) = locate_sent(&commands).unwrap();
    test_cx(&theme, |cx| r.receive(Reply::Located { request, found: Some((5, 2500)) }, cx));
    let older = crate::sync::Remote { timestamp: KOREADER_AT - 60, ..remote(Some("/s"), 0.45) };
    test_cx(&theme, |cx| r.offer_server(older, 0, cx));
    assert!(locate_sent(&commands).is_none());
    assert!(r.offer.card().unwrap().title.starts_with("KOReader:"));
    test_cx(&theme, |cx| r.offer_answer(offer::Answer::Stay, Some(cx)));
    assert_eq!((koreader_seen(&mut r).is_some(), sync_seen(&mut r)), (true, None), "the server's isn't recorded");
    remove_store("both-server-older");
}

#[test]
fn a_percentage_only_remote_locates_by_progress() {
    let theme = Theme::for_dpi(150);
    let phone = remote(None, 0.62);
    let (mut r, commands) = opened_reader("server-percent", &theme, false);
    test_cx(&theme, |cx| r.offer_server(phone.clone(), 0, cx));
    assert!(locate_sent(&commands).is_none(), "nothing to look up");
    let card = r.offer.card().expect("the card is up");
    assert_eq!((card.title.as_str(), card.page), ("Phone: p. 13 · 62%", 12));
    // Go there turns to that page, with the way back.
    test_cx(&theme, |cx| r.offer_answer(offer::Answer::Go, Some(cx)));
    assert!(commands.try_iter().all(|c| !matches!(c, Command::Position { .. })));
    assert_eq!(r.target, 12);
    assert!(r.back.is_some());
    assert_eq!(sync_seen(&mut r), Some(crate::sync::Seen::of(&phone)));
    remove_store("server-percent");
}
