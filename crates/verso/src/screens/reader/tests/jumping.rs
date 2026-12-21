//! Jumps, links and footnotes, the image viewer, repagination and the
//! contents.

use super::*;

#[test]
fn jumps_offer_one_tap_back_until_closed_or_the_next_page_turn() {
    use crate::document::TocEntry;
    use crate::geom::Point;
    use crate::gfx::{Canvas, IconRenderer, TextRenderer};
    let theme = Theme::for_dpi(150);
    let (mut r, commands) = test_reader("jump-back");
    r.pages = 20;
    r.layout = LayoutState::Idle { trying: false };
    let entry = |title: &str, page: usize| TocEntry {
        title: title.into(),
        level: 1,
        page,
        position: Position(format!("page-{page}")),
        y: None,
    };
    r.toc = vec![entry("One", 0), entry("Nine", 9)].into();
    r.shown = Some(test_page(1, 3));
    r.target = 3;
    let (mut canvas, mut text, mut icons) = (Canvas::new(600, 800), TextRenderer::new(), IconRenderer::default());
    let mut draw = |r: &mut Reader| {
        let mut hints = vec![];
        r.draw(&mut DrawCx::english(&mut canvas, &mut text, &mut icons, &theme, &mut hints));
        r.back_rect
    };
    // The book thread locates the latest jump and sends its page.
    let arrive = |r: &mut Reader, page: usize| {
        let jump = commands
            .try_iter()
            .filter_map(|c| match c {
                Command::Position { jump, .. } => Some(jump),
                _ => None,
            })
            .last()
            .expect("a jump was sent");
        test_cx(&theme, |cx| r.receive(Reply::Jumped { jump, page: test_page(1, page) }, cx));
    };
    let tap = |r: &mut Reader, p: crate::geom::Point| {
        test_cx(&theme, |cx| {
            r.on_gesture(Gesture::Down(p), cx);
            r.on_gesture(Gesture::Tap(p), cx);
        })
    };
    assert!(draw(&mut r).is_empty(), "nothing extra while reading");

    // A Contents jump: the pill names the page and chapter left behind.
    test_cx(&theme, |cx| r.jump_away(None, Position("page-9".into()), cx));
    assert!(!r.back_visible(), "not before the jump arrives");
    arrive(&mut r, 9);
    assert_eq!(r.back_label(), "Back to p. 4 · One");
    // In Book pages mode, the pill uses the book label, or falls back before the first marker.
    r.page_map = PageMap { entries: vec![crate::document::PageMapEntry { label: "12".into(), page: 3 }] };
    r.settings.page_numbers = Some(crate::page_layout::PageNumbers::Book);
    assert_eq!(r.back_label(), "Back to p. 12 · One");
    r.page_map.entries[0].page = 5;
    assert_eq!(r.back_label(), "Back to where you were");
    r.settings.page_numbers = Some(crate::page_layout::PageNumbers::Screen);
    r.page_map = PageMap::default();
    let pill = draw(&mut r);
    assert!(!pill.is_empty() && pill.bottom() <= 800);

    // A second jump before reading on keeps the first place.
    test_cx(&theme, |cx| r.jump_away(None, Position("page-12".into()), cx));
    arrive(&mut r, 12);
    assert_eq!(r.back.as_ref().map(|o| o.page), Some(3));
    // Hidden under overlays.
    test_cx(&theme, |cx| r.menu(cx));
    assert!(draw(&mut r).is_empty());
    r.overlay = Overlay::None;
    let pill = draw(&mut r);

    // Tapping it goes back, and the pill is gone.
    tap(&mut r, pill.center());
    assert!(r.back.is_none());
    arrive(&mut r, 3);
    assert_eq!(r.shown.as_ref().unwrap().number, 3);
    assert!(draw(&mut r).is_empty());

    // The next page turn after a jump drops the offer.
    test_cx(&theme, |cx| r.jump_away(None, Position("page-9".into()), cx));
    arrive(&mut r, 9);
    assert!(!draw(&mut r).is_empty());
    r.cache.insert(test_page(1, 10), (9, 0));
    tap(&mut r, Point::new(590, 400));
    assert_eq!(r.shown.as_ref().unwrap().number, 10);
    assert!(r.back.is_none());
    assert!(draw(&mut r).is_empty());

    // So does its ×, staying on the page.
    test_cx(&theme, |cx| r.jump_away(None, Position("page-9".into()), cx));
    arrive(&mut r, 9);
    let pill = draw(&mut r);
    tap(&mut r, Point::new(pill.right() - theme.target / 2, pill.center().y));
    assert!(r.back.is_none() && commands.try_iter().next().is_none(), "no jump and no page turn");
    assert_eq!((r.shown.as_ref().unwrap().number, r.target), (9, 9));
    assert!(draw(&mut r).is_empty());

    // Search hits keep their own Return on the search bar.
    test_cx(&theme, |cx| r.jump_away(None, Position("page-9".into()), cx));
    arrive(&mut r, 9);
    r.search_bar = Some(SearchBar::new(&theme, r.screen, L10n::default()));
    assert!(draw(&mut r).is_empty());
}

#[test]
fn a_footnote_marker_opens_its_note_and_other_links_jump() {
    use crate::document::{Link, Note};
    use crate::geom::Point;
    use crate::gfx::{Canvas, IconRenderer, TextRenderer};
    let theme = Theme::for_dpi(150);
    let (mut r, commands) = test_reader("footnotes");
    r.fonts = ["Literata", "Charis"].map(|name| FontFace { name: name.into(), file: None }).into();
    r.settings.typography.font = "Charis".into();
    r.pages = 20;
    r.layout = LayoutState::Idle { trying: false };
    let mut page = (*test_page(1, 3)).clone();
    page.links = vec![(4, Rect::new(200, 300, 10, 12)), (7, Rect::new(100, 500, 200, 20))];
    let linked = Arc::new(page);
    r.shown = Some(linked.clone());
    r.target = 3;
    let tap = |r: &mut Reader, p: crate::geom::Point| {
        test_cx(&theme, |cx| {
            r.on_gesture(Gesture::Down(p), cx);
            r.on_gesture(Gesture::Tap(p), cx);
        })
    };
    let link_sent = || {
        commands.try_iter().find_map(|c| match c {
            Command::Link(request) => Some(request),
            _ => None,
        })
    };

    // Away from links a tap turns the page as before.
    r.cache.insert(test_page(1, 4), (3, 0));
    tap(&mut r, Point::new(590, 700));
    assert!(link_sent().is_none());
    assert_eq!(r.shown.as_ref().unwrap().number, 4);
    r.shown = Some(linked.clone());
    r.target = 3;

    // Just beside the small marker still follows it.
    tap(&mut r, Point::new(213, 306));
    let request = link_sent().expect("the marker is followed");
    assert_eq!((request.page, request.link), (3, 4));
    assert!(r.busy());
    let stale = LinkRequest { id: request.id + 1, ..request };
    test_cx(&theme, |cx| r.receive(Reply::Link { request: stale, result: Ok(None) }, cx));
    assert!(r.link_pending.is_some(), "another request's reply is ignored");
    let note = Note { label: "12".into(), html: "<div>The note.</div>".into() };
    let link = Link { target: Position("note-12".into()), note: Some(note) };
    test_cx(&theme, |cx| r.receive(Reply::Link { request, result: Ok(Some(link)) }, cx));
    assert!(matches!(&r.overlay, Overlay::Footnote(note) if note.font() == Some("Charis")), "the book's font");
    assert_eq!(r.target, 3, "the reading position stays");
    let (mut canvas, mut text, mut icons) = (Canvas::new(600, 800), TextRenderer::new(), IconRenderer::default());
    let mut hints = vec![];
    r.draw(&mut DrawCx::english(&mut canvas, &mut text, &mut icons, &theme, &mut hints));

    // Go to note jumps there and offers the way back.
    let Overlay::Footnote(sheet) = &r.overlay else { unreachable!() };
    let go = sheet.go_rect().center();
    tap(&mut r, go);
    assert!(matches!(r.overlay, Overlay::None));
    let (position, jump) = commands
        .try_iter()
        .find_map(|c| match c {
            Command::Position { position, jump, .. } => Some((position, jump)),
            _ => None,
        })
        .expect("go to note jumps");
    assert_eq!(position, Position("note-12".into()));
    test_cx(&theme, |cx| r.receive(Reply::Jumped { jump, page: test_page(1, 15) }, cx));
    assert_eq!(r.back.as_ref().map(|o| o.page), Some(3));

    // A cross-reference jumps at once.
    r.back = None;
    r.shown = Some(linked.clone());
    r.target = 3;
    tap(&mut r, Point::new(150, 510));
    let request = link_sent().expect("the link is followed");
    assert_eq!(request.link, 7);
    let link = Link { target: Position("chapter-2".into()), note: None };
    test_cx(&theme, |cx| r.receive(Reply::Link { request, result: Ok(Some(link)) }, cx));
    assert!(matches!(r.overlay, Overlay::None));
    assert!(
        commands
            .try_iter()
            .any(|c| matches!(c, Command::Position { position, .. } if position == Position("chapter-2".into())))
    );
    assert_eq!(r.back.as_ref().map(|o| o.page), Some(3));
}

#[test]
fn holding_a_picture_opens_the_viewer_before_text_selection() {
    use crate::document::{ViewerImage, ViewerPixels};
    use crate::geom::Point;
    use crate::platform::Update;
    let theme = Theme::for_dpi(150); // 8 mm is 47 px
    let (mut r, commands) = test_reader("image-viewer");
    r.pages = 20;
    r.layout = LayoutState::Idle { trying: false };
    r.target = 3;
    let mut page = (*test_page(1, 3)).clone();
    let (picture, icon, strip) =
        (Rect::new(100, 100, 300, 200), Rect::new(100, 500, 30, 30), Rect::new(50, 600, 500, 20));
    page.image_rects = vec![picture, icon, strip];
    page.links = vec![(2, picture)];
    r.shown = Some(Arc::new(page));
    let mut forced = vec![];
    let mut play = |r: &mut Reader, gestures: &[Gesture]| {
        let mut cx = EventCx {
            theme: &theme,
            screen: r.screen,
            now: Instant::now(),
            toast: &mut None,
            forced: &mut forced,
            needs_redraw: &mut false,
            swipe: &mut None,
            battery: None,
            dark: false,
            l10n: L10n::default(),
        };
        for g in gestures {
            r.on_gesture(*g, &mut cx);
        }
        std::mem::take(cx.forced)
    };
    let hold =
        |p: Point| [Gesture::Down(p), Gesture::LongPress(p), Gesture::Move(Point::new(p.x + 40, p.y)), Gesture::End(p)];
    // (images asked for, selections asked for, links asked for)
    let sent = || {
        commands.try_iter().fold((vec![], 0, 0), |(mut images, selects, links), c| match c {
            Command::Image(request) => {
                images.push(request);
                (images, selects, links)
            }
            Command::Select { .. } => (images, selects + 1, links),
            Command::Link(_) => (images, selects, links + 1),
            _ => (images, selects, links),
        })
    };

    // A tap on a linked picture follows the link.
    play(&mut r, &[Gesture::Down(picture.center()), Gesture::Tap(picture.center())]);
    assert_eq!(sent(), (vec![], 0, 1));
    r.link_pending = None;
    // Holding text or a tiny inline icon selects; a thin wide strip opens.
    for (p, images) in [(Point::new(300, 750), 0), (icon.center(), 0), (strip.center(), 1)] {
        play(&mut r, &hold(p));
        let (sent_images, selects, _) = sent();
        assert_eq!((sent_images.len(), selects), (images, 1 - images), "{p:?}");
        r.selection.clear();
        r.image_pending = None;
    }
    // Holding the picture asks for it; the rest of the touch is spent.
    play(&mut r, &hold(picture.center()));
    let (images, selects, _) = sent();
    assert_eq!((images.len(), selects, r.busy()), (1, 0, true));
    assert_eq!((images[0].page, images[0].image), (3, 0));
    assert!(r.selection.selected.is_none() && !r.image_touch);
    // It opens full screen with a clean refresh, only for its own reply.
    let image = || Ok(ViewerImage { width: 40, height: 30, pixels: ViewerPixels::Gray8(vec![0; 1200]) });
    let clean = vec![Update { rect: r.screen, mode: RefreshMode::Clean }];
    let request = images[0];
    test_cx(&theme, |cx| r.receive(Reply::Image { request: ImageRequest { id: 99, ..request }, result: image() }, cx));
    assert!(matches!(r.overlay, Overlay::None) && r.image_pending.is_some());
    let mut cx_forced = vec![];
    let mut cx = EventCx {
        theme: &theme,
        screen: r.screen,
        now: Instant::now(),
        toast: &mut None,
        forced: &mut cx_forced,
        needs_redraw: &mut false,
        swipe: &mut None,
        battery: None,
        dark: false,
        l10n: L10n::default(),
    };
    r.receive(Reply::Image { request, result: image() }, &mut cx);
    assert_eq!(cx_forced, clean);
    let Overlay::ImageViewer(viewer) = &r.overlay else { panic!("the viewer is open") };
    let close = viewer.close_rect().center();
    draw_reader(&mut r, &theme);
    // × closes it with a clean refresh: the page holds the same picture.
    assert_eq!(play(&mut r, &[Gesture::Down(close), Gesture::Tap(close)]), clean);
    assert!(matches!(r.overlay, Overlay::None));
    assert_eq!(r.shown.as_ref().unwrap().number, 3);
    // Sleep, close and quit drop a request still waiting for its picture.
    r.image_pending = Some(request);
    r.stop_pending();
    assert!(r.image_pending.is_none());
    remove_store("image-viewer");
}

#[test]
fn dropped_prefetches_are_asked_for_again_when_needed() {
    let (mut r, commands) = test_reader("prefetch-dropped");
    r.pages = 20;
    r.layout = LayoutState::Idle { trying: false };
    r.target = 5;
    r.shown = Some(test_page(1, 5));
    r.cache.insert(test_page(1, 5), (5, 0));
    assert!(r.cache.request(4, 0) && r.cache.request(6, 0));
    test_cx(&Theme::for_dpi(150), |cx| {
        // A neighbour of the page on screen: prefetched again at once.
        r.receive(Reply::PrefetchDropped { generation: 1, number: 4, part: 0 }, cx);
        assert!(matches!(commands.try_recv(), Ok(Command::Page { number: 4, prefetch: true, .. })));
        assert!(commands.try_recv().is_err());
        // Turned to while on its way: it is asked for at once, as a turn.
        r.go(6, cx);
        assert!(commands.try_iter().next().is_none(), "page 6 is on its way");
        r.receive(Reply::PrefetchDropped { generation: 1, number: 6, part: 0 }, cx);
        assert!(matches!(commands.try_recv(), Ok(Command::Page { number: 6, prefetch: false, .. })));
        r.receive(Reply::Page(test_page(1, 6)), cx);
        commands.try_iter().for_each(drop);
        // No longer a neighbour: nothing is sent.
        r.receive(Reply::PrefetchDropped { generation: 1, number: 4, part: 0 }, cx);
        assert!(commands.try_recv().is_err());
        // Back on page 5, its dropped neighbour is prefetched again.
        r.go(5, cx);
        assert!(commands.try_iter().any(|c| matches!(c, Command::Page { number: 4, prefetch: true, .. })));
    });
    remove_store("prefetch-dropped");
}

#[test]
fn failed_page_requests_retry_without_releasing_other_inflight_pages() {
    let (mut r, commands) = test_reader("page-retry");
    r.pages = 20;
    r.layout = LayoutState::Idle { trying: false };
    r.target = 5;
    r.shown = Some(test_page(1, 5));
    r.cache.insert(test_page(1, 5), (5, 0));
    assert!(r.cache.request(4, 0));
    assert!(r.cache.request(6, 0));
    test_cx(&Theme::for_dpi(150), |cx| {
        r.go(6, cx);
        r.receive(Reply::PageFailed { generation: 0, number: 6, part: 0, message: "stale".into() }, cx);
        assert!(!r.cache.request(6, 0), "a stale failure must not release this generation's request");
        r.receive(Reply::PageFailed { generation: 1, number: 6, part: 0, message: "transient".into() }, cx);
        assert_eq!(r.target, 5);
        assert!(r.error.is_none() && cx.toast.is_some(), "over a shown page, a failure is only toasted");
        assert!(!r.cache.request(4, 0), "another in-flight page stays requested");
        assert!(commands.try_iter().next().is_none(), "errors do not automatically retry");
        r.go(6, cx);
        assert!(matches!(commands.try_recv(), Ok(Command::Page { generation: 1, number: 6, .. })));
        // A failed speculative page must not discard this retry's target.
        r.receive(Reply::PageFailed { generation: 1, number: 4, part: 0, message: "prefetch".into() }, cx);
        assert_eq!(r.target, 6);
        assert!(r.cache.request(4, 0));
        r.receive(Reply::Page(test_page(1, 6)), cx);
        assert_eq!(r.shown.as_ref().unwrap().number, 6);
        assert!(r.error.is_none());
        // An engine error stays until the shown page draws again (after a
        // polarity change, say), and ends a resolution it dropped.
        r.annotations.resolving = true;
        r.receive(Reply::Error { generation: 1, message: "engine".into() }, cx);
        assert!(r.error.is_some() && !r.annotations.resolving);
        r.receive(Reply::Page(test_page(1, 6)), cx);
        assert!(r.error.is_none());
    });
}

#[test]
fn repagination_keeps_the_latest_stable_destination_and_disables_old_page_numbers() {
    let (mut r, commands) = test_reader("pending-navigation");
    let theme = Theme::for_dpi(150);
    r.pages = 20;
    r.layout = LayoutState::Idle { trying: false };
    r.shown = Some(test_page(1, 0));
    r.layout.debounce(Instant::now() + Duration::from_secs(1));
    r.cache.reset(2);
    test_cx(&theme, |cx| {
        assert!(r.jump_position(Some(9), Position("chapter".into()), cx));
        assert_eq!(r.pending_position, Some(Position("chapter".into())));
        r.menu(cx);
        let point = match &r.overlay {
            Overlay::Menu(menu) => menu.progress.rect().center(),
            _ => unreachable!(),
        };
        r.on_gesture(Gesture::Down(point), cx);
        r.on_gesture(Gesture::Tap(point), cx);
        if let Overlay::Menu(menu) = &r.overlay {
            assert!(!menu.progress.is_dragging());
            assert_eq!(menu.progress.value, 0.0, "old page control cannot move during layout");
        }
        cx.now += Duration::from_secs(2);
        r.on_tick(cx);
        assert!(r.layout.running());
        assert!(matches!(commands.try_recv(), Ok(Command::Layout { generation: 2, .. })));
        // A passage chosen during layout supersedes the earlier chapter.
        assert!(r.jump_position(None, Position("passage".into()), cx));
        r.receive(
            Reply::Opened {
                columns: 1,
                contents_pending: false,
                generation: 2,
                metadata: Metadata::default(),
                toc: Default::default(),
                page_map: Default::default(),
                pages: 40,
                current: 1,
                part: 0,
                pdf: None,
                lost: false,
                flows: vec![],
                starts: vec![],
            },
            cx,
        );
        assert!(commands.try_iter().all(|c| !matches!(c, Command::Position { .. })));
        r.receive(Reply::Page(test_page(2, 1)), cx);
        let jump = commands
            .try_iter()
            .find_map(|c| match c {
                Command::Position { generation, position, jump } => {
                    assert_eq!(generation, 2);
                    assert_eq!(position, Position("passage".into()));
                    Some(jump)
                }
                _ => None,
            })
            .expect("stable destination is located in the new layout");
        assert!(r.pending_position.is_none());
        r.receive(Reply::Jumped { jump, page: test_page(2, 25) }, cx);
        assert_eq!(r.shown.as_ref().unwrap().number, 25);
        assert_eq!(r.target, 25);
    });
}

#[test]
fn search_started_during_layout_debounce_is_reissued_after_layout() {
    let (mut r, commands) = test_reader("debounced-search");
    r.layout = LayoutState::Idle { trying: false };
    r.search.start("chapter", 1, &r.worker);
    assert!(matches!(commands.try_recv(), Ok(Command::Search { request, .. }) if request.generation == 1));
    r.changed();
    test_cx(&Theme::for_dpi(150), |cx| {
        r.open_search(None, cx);
        let early = match commands.try_recv() {
            Ok(Command::Search { request, .. }) => request,
            _ => panic!("search should be requested during debounce"),
        };
        assert_eq!(early.generation, 2);
        cx.now += Duration::from_secs(1);
        r.on_tick(cx);
        assert!(matches!(commands.try_recv(), Ok(Command::Layout { generation: 2, .. })));
        assert!(matches!(commands.try_recv(), Ok(Command::Search { request, query })
            if request.generation == 2 && request.id > early.id && query == "chapter"));
    });
}

#[test]
fn in_flight_jump_survives_repagination() {
    let (mut r, commands) = test_reader("jump-layout-race");
    r.layout = LayoutState::Idle { trying: false };
    r.pages = 20;
    r.shown = Some(test_page(1, 0));
    test_cx(&Theme::for_dpi(150), |cx| {
        r.jump_position(None, Position("chapter".into()), cx);
        let old_jump = match commands.try_recv() {
            Ok(Command::Position { generation: 1, jump, .. }) => jump,
            _ => panic!("initial jump missing"),
        };
        r.changed();
        assert_eq!(r.pending_position, Some(Position("chapter".into())));
        assert_eq!(r.jump, 0);
        r.receive(Reply::Jumped { jump: old_jump, page: test_page(1, 12) }, cx);
        assert_eq!(r.shown.as_ref().unwrap().number, 0);
        cx.now += Duration::from_secs(1);
        r.on_tick(cx);
        assert!(matches!(commands.try_recv(), Ok(Command::Layout { generation: 2, .. })));
        r.receive(
            Reply::Opened {
                columns: 1,
                contents_pending: false,
                generation: 2,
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
        r.receive(Reply::Page(test_page(2, 0)), cx);
        let new_jump = commands.try_iter().find_map(|command| match command {
            Command::Position { generation: 2, position, jump } if position == Position("chapter".into()) => Some(jump),
            _ => None,
        });
        assert!(new_jump.is_some_and(|jump| jump > old_jump));
    });
}

#[test]
fn contents_opened_before_repagination_uses_positions_after_it_finishes() {
    let (mut r, commands) = test_reader("stale-contents");
    let theme = Theme::for_dpi(150);
    r.pages = 40;
    r.cache.reset(2);
    r.target = 0;
    r.shown = Some(test_page(2, 0));
    r.cache.insert(test_page(2, 1), (0, 0));
    let old_toc: Arc<[TocEntry]> =
        [TocEntry { title: "Chapter".into(), level: 1, page: 1, position: Position("chapter".into()), y: None }].into();
    let numbering = r.page_numbering();
    r.overlay = Overlay::Contents(Box::new(Contents::new(
        &theme,
        r.screen,
        old_toc,
        numbering,
        None,
        None,
        0,
        r.pages,
        false,
        None,
        None,
        L10n::default(),
    )));
    r.layout = LayoutState::Idle { trying: false }; // The new layout has finished since opening Contents.
    let p = crate::geom::Point::new(300, theme.top_bar + theme.mm(2.0) + theme.row / 2);
    test_cx(&theme, |cx| {
        r.on_gesture(Gesture::Down(p), cx);
        r.on_gesture(Gesture::Tap(p), cx);
    });
    assert!(matches!(r.overlay, Overlay::None));
    assert_eq!(r.shown.as_ref().unwrap().number, 0, "old page 1 must not use the new cached page 1");
    assert!(
        matches!(commands.try_recv(), Ok(Command::Position { generation: 2, position: Position(p), .. }) if p == "chapter")
    );
}

#[test]
fn contents_opened_while_book_is_opening_populates_when_contents_arrive() {
    let (mut r, commands) = test_reader("early-contents");
    let theme = Theme::for_dpi(150);
    // Initial open hasn't finished yet: pages is 0 and toc is empty.
    assert_eq!(r.pages, 0);
    r.bars.pages_stale = true;
    // A relayout keeps the text map of the earlier layout (none follows),
    // so the left-out appendix resolves only once the Contents come.
    let starts = [("ch1", 0), ("appendix", 8_000)];
    r.bars.text = Some(Arc::new(crate::reader::TextMap {
        length: 10_000,
        starts: starts.into_iter().map(|(p, o)| (p.into(), o)).collect(),
        ..Default::default()
    }));
    r.hidden_sections(vec![crate::store::HiddenSection { position: "appendix".into(), level: 1 }]);
    r.open_contents(&theme);
    let Overlay::Contents(contents) = &r.overlay else { panic!("Contents closed") };
    assert!(contents.shows_loading());
    let toc = vec![
        TocEntry { title: "Chapter 1".into(), level: 1, page: 2, position: Position("ch1".into()), y: None },
        TocEntry { title: "Appendix".into(), level: 1, page: 8, position: Position("appendix".into()), y: None },
    ];
    let p = crate::geom::Point::new(300, theme.top_bar + theme.mm(2.0) + theme.row / 2);
    test_cx(&theme, |cx| {
        r.receive(
            Reply::Opened {
                columns: 1,
                contents_pending: true,
                generation: r.cache.generation,
                metadata: Metadata::default(),
                toc: Default::default(),
                page_map: Default::default(),
                pages: 10,
                current: 0,
                part: 0,
                pdf: None,
                lost: false,
                flows: vec![],
                starts: vec![],
            },
            cx,
        );
        // A huge book: the contents' pages follow the first page.
        let Overlay::Contents(contents) = &r.overlay else { panic!("Contents closed") };
        assert!(contents.shows_loading(), "pages known, contents still loading");
        assert_eq!(r.bars.hidden.label(4, 10), "5 / 10", "nothing to resolve the appendix against yet");
        r.receive(Reply::Contents { generation: r.cache.generation, toc: toc.into() }, cx);
        assert!(!r.contents_pending);
        assert_eq!(r.bars.hidden.label(4, 10), "5 / 8", "the appendix is left out again");
        assert_eq!(r.hidden_sections.len(), 1, "and kept for the book");
        // Pages are still stale until the first page of the new layout arrives.
        let Overlay::Contents(contents) = &r.overlay else { panic!("Contents closed") };
        assert_eq!(contents.position(), "");
        r.receive(Reply::Page(test_page(r.cache.generation, 0)), cx);
        let Overlay::Contents(contents) = &r.overlay else { panic!("Contents closed") };
        assert_eq!(contents.position(), "p. 1 / 8");
        while commands.try_recv().is_ok() {}
        r.on_gesture(Gesture::Down(p), cx);
        r.on_gesture(Gesture::Tap(p), cx);
    });
    assert!(matches!(r.overlay, Overlay::None));
    assert!(
        matches!(commands.try_recv(), Ok(Command::Position { position: Position(pos), .. }) if pos == "ch1"),
        "tapping the populated row jumps to the chapter"
    );
}

#[test]
fn a_failed_pdf_part_does_not_cancel_a_turn_to_another_part() {
    let (mut r, _commands) = test_reader("failed-part");
    r.pages = 20;
    r.layout = LayoutState::Idle { trying: false };
    r.target = 5;
    r.shown = Some(test_page(1, 5));
    assert!(r.cache.request(5, 1) && r.cache.request(5, 2));
    r.target_part = 2;
    test_cx(&Theme::for_dpi(150), |cx| {
        r.receive(Reply::PageFailed { generation: 1, number: 5, part: 1, message: "prefetch".into() }, cx);
        assert_eq!((r.target, r.target_part), (5, 2), "the turn to part 2 stays");
        assert!(cx.toast.is_none());
        assert!(!r.cache.request(5, 2), "part 2 is still in flight");
        assert!(r.cache.request(5, 1), "part 1 can be asked for again");
        r.receive(Reply::PageFailed { generation: 1, number: 5, part: 2, message: "turn".into() }, cx);
        assert!(cx.toast.is_some());
    });
    remove_store("failed-part");
}

#[test]
fn a_text_map_sent_under_a_later_layout_generation_is_kept() {
    let (mut r, _commands) = test_reader("late-text-map");
    let map = Arc::new(crate::reader::TextMap::default());
    test_cx(&Theme::for_dpi(150), |cx| {
        // A relayout overtook the contents: the map comes under its generation.
        r.receive(Reply::TextMap { generation: r.bars.opened + 1, map: map.clone() }, cx);
        assert!(r.bars.text.is_some());
        r.bars.text = None;
        // From an earlier book it is not.
        r.bars.opened = 5;
        r.receive(Reply::TextMap { generation: 4, map }, cx);
        assert!(r.bars.text.is_none());
    });
    remove_store("late-text-map");
}

#[test]
fn showing_or_failing_the_target_page_ends_a_pending_repaint() {
    let (mut r, _commands) = test_reader("paint-pending");
    r.pages = 20;
    r.layout = LayoutState::Idle { trying: false };
    r.target = 6;
    r.annotations.paint_pending = true;
    test_cx(&Theme::for_dpi(150), |cx| r.display(test_page(1, 6), cx));
    assert!(!r.annotations.paint_pending);
    // A failed render of the target never displays, and nothing else would
    // clear it: busy() would hold a headless run.
    let generation = r.cache.generation;
    for failed in [
        Reply::PageFailed { generation, number: 6, part: 0, message: "boom".into() },
        Reply::Error { generation, message: "boom".into() },
    ] {
        r.annotations.paint_pending = true;
        test_cx(&Theme::for_dpi(150), |cx| r.receive(failed, cx));
        assert!(!r.annotations.paint_pending);
    }
    remove_store("paint-pending");
}

#[test]
fn a_link_reply_leaves_a_hold_that_started_meanwhile_its_touch() {
    use crate::document::{Link, Note};
    use crate::geom::Point;
    let theme = Theme::for_dpi(150);
    let (mut r, commands) = test_reader("late-link");
    r.pages = 20;
    r.layout = LayoutState::Idle { trying: false };
    let mut page = (*test_page(1, 3)).clone();
    page.links = vec![(4, Rect::new(200, 300, 10, 12))];
    r.shown = Some(Arc::new(page));
    r.target = 3;
    let marker = Point::new(205, 306);
    test_cx(&theme, |cx| {
        r.on_gesture(Gesture::Down(marker), cx);
        r.on_gesture(Gesture::Tap(marker), cx);
    });
    let request = commands
        .try_iter()
        .find_map(|c| if let Command::Link(request) = c { Some(request) } else { None })
        .expect("the marker is followed");
    // A hold starts before the note arrives; its word is still on the way.
    let word = Point::new(300, 600);
    test_cx(&theme, |cx| {
        r.on_gesture(Gesture::Down(word), cx);
        r.on_gesture(Gesture::LongPress(word), cx);
    });
    assert!(r.selection.busy());
    let note = Note { label: "12".into(), html: "<div>The note.</div>".into() };
    let link = Link { target: Position("note-12".into()), note: Some(note) };
    test_cx(&theme, |cx| r.receive(Reply::Link { request, result: Ok(Some(link)) }, cx));
    assert!(matches!(r.overlay, Overlay::None), "no note opens under the held finger");
}
