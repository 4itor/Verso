//! Redrawing: grayscale, the page cache, highlight renders, dark mode,
//! contrast and the page turn animation.

use super::*;

#[test]
fn bars_take_the_clock_and_battery_only_on_reader_redraws() {
    use crate::gfx::{Canvas, IconRenderer, TextRenderer};
    use crate::platform::Battery;
    let theme = Theme::for_dpi(150);
    let (mut r, _commands) = test_reader("live-bars");
    r.pages = 20;
    r.layout = LayoutState::Idle { trying: false };
    r.shown = Some(test_page(1, 3));
    let (mut canvas, mut text, mut icons) = (Canvas::new(600, 800), TextRenderer::new(), IconRenderer::default());
    let mut draw = |r: &mut Reader, percent| {
        let mut hints = vec![];
        let mut cx = DrawCx::english(&mut canvas, &mut text, &mut icons, &theme, &mut hints);
        cx.battery = Some(Battery { percent, charging: false });
        r.draw(&mut cx);
    };
    draw(&mut r, 80);
    assert_eq!(r.bars.battery.map(|b| b.percent), Some(80));
    assert!(r.bars.clock.is_some());
    // A battery poll redraws the screen but the bars keep their value.
    draw(&mut r, 79);
    assert_eq!(r.bars.battery.map(|b| b.percent), Some(80));
    // Closing an overlay, a new page and wake take fresh values.
    r.overlay = Overlay::Text(Box::new(TextSheet::new(&theme, r.screen, &r.settings.typography, L10n::default())));
    draw(&mut r, 78);
    assert!(!r.shows_live_battery(), "so a battery change doesn't redraw under a sheet");
    r.overlay = Overlay::None;
    draw(&mut r, 77);
    assert_eq!(r.bars.battery.map(|b| b.percent), Some(77));
    assert!(!r.shows_live_battery(), "nor while reading bare");
    r.cache.insert(test_page(1, 4), (3, 0));
    test_cx(&theme, |cx| r.go(4, cx));
    draw(&mut r, 76);
    assert_eq!(r.bars.battery.map(|b| b.percent), Some(76));
    r.on_sleep();
    draw(&mut r, 75);
    assert_eq!(r.bars.battery.map(|b| b.percent), Some(75));
    // The Reader Menu and the Layout overlay show it live.
    test_cx(&theme, |cx| r.menu(cx));
    assert!(r.shows_live_battery(), "the Reader Menu");
    let Overlay::Menu(menu) = &r.overlay else { unreachable!() };
    let layout = menu.button_rects()[3].center();
    test_cx(&theme, |cx| {
        r.on_gesture(Gesture::Down(layout), cx);
        r.on_gesture(Gesture::Tap(layout), cx);
    });
    assert!(matches!(r.overlay, Overlay::Layout(_)) && r.shows_live_battery(), "the Layout overlay");
}

#[test]
fn full_screen_lists_skip_the_page_but_keep_save_errors_and_reset_pill_targets() {
    use crate::gfx::{Canvas, IconRenderer, TextRenderer};
    let theme = Theme::for_dpi(150);
    let (mut r, _commands) = test_reader("reader-lists");
    r.pages = 20;
    r.layout = LayoutState::Idle { trying: false };
    r.settings.page_layout = with_bars(false, true).page_layout;
    place(&mut r, 3);
    let (mut text, mut icons) = (TextRenderer::new(), IconRenderer::default());
    let mut draw = |r: &mut Reader| {
        let mut canvas = Canvas::new(600, 800);
        let mut hints = vec![];
        r.draw(&mut DrawCx::english(&mut canvas, &mut text, &mut icons, &theme, &mut hints));
        (canvas, hints)
    };
    let mut check_list = |r: &mut Reader| {
        r.bars.ticks = None;
        r.back_rect = r.screen;
        r.sync.rect = r.screen;
        let (plain, hints) = draw(r);
        assert!(r.back_rect.is_empty() && r.sync.rect.is_empty());
        r.save_error = Some("write failed".into());
        let (error, error_hints) = draw(r);
        assert!(plain.gray_data() != error.gray_data(), "the save error must show above the list");
        assert_eq!(hints, error_hints);
        assert!(r.bars.ticks.is_none(), "the hidden page bars should not be drawn");
        r.save_error = None;
        let back = crate::geom::Point::new(theme.margin + theme.target / 2, theme.top_bar / 2);
        tap_at(r, &theme, back);
        // Contents returns to the menu. Search and Notes close to the book.
        draw(r);
        assert!(r.bars.ticks.is_some(), "draw the page again, including under the menu");
    };
    r.open_contents(&theme);
    check_list(&mut r);
    assert!(matches!(r.overlay, Overlay::Menu(_)));
    test_cx(&theme, |cx| r.open_search(Some("word"), cx));
    check_list(&mut r);
    assert!(matches!(r.overlay, Overlay::None));
    test_cx(&theme, |cx| r.open_highlights(None, cx));
    check_list(&mut r);
    assert!(matches!(r.overlay, Overlay::None));
    let center = r.screen.center();
    tap_at(&mut r, &theme, center);
    assert!(matches!(r.overlay, Overlay::Menu(_)));
}

#[test]
fn grayscale_pages_restore_after_menus_usb_and_wake_with_or_without_bars() {
    use crate::{
        app::App,
        geom::Point,
        platform::{DeviceInfo, Update},
    };
    let info =
        DeviceInfo { name: "test".into(), width: 600, height: 800, dpi: 150, color: crate::gfx::ColorMode::Gray8 };
    let screen = Rect::new(0, 0, 600, 800);
    let root = std::env::temp_dir().join(format!("verso-gray-reader-{}", std::process::id()));
    for (top, bottom) in [(false, false), (false, true), (true, true)] {
        let page = |number| {
            Arc::new(Page {
                generation: 1,
                number,
                part: 0,
                parts: 1,
                color: crate::gfx::ColorMode::Gray8,
                pixels: (0..600 * 800).map(|i| ((i + number * 31) % 256) as u8).collect::<Vec<_>>().into(),
                position: Position(format!("page-{number}")),
                progress: 2500,
                offset: None,
                images: false,
                panels: false,
                grid: false,
                part_at: None,
                annotation_revision: 0,
                contrast: 0,
                hinting: Default::default(),
                dark: false,
                annotations: vec![],
                painted: vec![],
                links: vec![],
                image_rects: vec![],
            })
        };
        let mut reader = Reader::new(
            screen,
            150,
            Rc::new(Worker::stub()),
            Store::at(root.clone()),
            "book".into(),
            1,
            Settings {
                page_layout: crate::page_layout::PageLayout {
                    progress: crate::page_layout::ProgressLine::Top,
                    ..with_bars(top, bottom).page_layout
                },
                ..Settings::default()
            },
            Vec::new(),
            Position::default(),
        );
        reader.shown = Some(page(0));
        reader.cache.insert(page(1), (0, 0));
        reader.pages = 3;
        reader.layout = LayoutState::Idle { trying: false };
        let mut app = App::new(&info, Theme::for_dpi(150), Box::new(reader));
        app.refresh_all(RefreshMode::Page);
        assert_eq!(app.frame(), vec![Update { rect: screen, mode: RefreshMode::Page }]);
        let first = app.canvas().gray_data().to_vec();
        for _ in 0..2 {
            app.on_gesture(Gesture::Down(Point::new(300, 400)));
            app.on_gesture(Gesture::Tap(Point::new(300, 400)));
            assert!(!app.frame().is_empty());
        }
        assert_eq!(app.canvas().gray_data(), first);
        // The next cached turn must bypass comparison even after an overlay.
        app.on_gesture(Gesture::Tap(Point::new(550, 400)));
        assert_eq!(app.frame(), vec![Update { rect: screen, mode: RefreshMode::Page }]);
        app.after_present();
        let second = app.canvas().gray_data().to_vec();
        assert_ne!(first, second);
        app.on_usb(true);
        assert!(!app.frame().is_empty());
        app.on_usb(false);
        assert!(!app.frame().is_empty());
        assert_eq!(app.canvas().gray_data(), second);
        app.on_sleep();
        assert!(app.frame().is_empty());
        app.on_wake();
        assert_eq!(app.frame(), vec![Update { rect: screen, mode: RefreshMode::Full }]);
        assert_eq!(app.canvas().gray_data(), second);
        app.on_tick(Instant::now() + Duration::from_secs(2));
        assert_eq!(app.frame(), vec![Update { rect: Rect::new(0, 719, 600, 81), mode: RefreshMode::Ui }]);
        assert_eq!(app.canvas().gray_data(), second);
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn cache_replies_and_bare_touches_do_not_invalidate_but_pages_and_controls_do() {
    use crate::geom::Point;
    let theme = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let (worker, _commands) = Worker::recording_stub();
    let mut r = Reader::new(
        screen,
        300,
        Rc::new(worker),
        Store::at(std::env::temp_dir().join("verso-redraw-test-unused")),
        "book".into(),
        1,
        Settings::default(),
        Vec::new(),
        Position::default(),
    );
    let mut cx = EventCx {
        theme: &theme,
        screen,
        now: Instant::now(),
        toast: &mut None,
        forced: &mut Vec::new(),
        needs_redraw: &mut false,
        swipe: &mut None,
        battery: None,
        dark: false,
        l10n: L10n::default(),
    };
    let page = |generation, number| {
        Reply::Page(Arc::new(Page {
            generation,
            number,
            part: 0,
            parts: 1,
            color: crate::gfx::ColorMode::Gray8,
            pixels: Vec::new().into(),
            position: Position(format!("page-{number}")),
            progress: 2500,
            offset: None,
            images: false,
            panels: false,
            grid: false,
            part_at: None,
            annotation_revision: 0,
            contrast: 0,
            hinting: Default::default(),
            dark: false,
            annotations: vec![],
            painted: vec![],
            links: vec![],
            image_rects: vec![],
        }))
    };
    r.receive(
        Reply::Opened {
            columns: 1,
            contents_pending: false,
            generation: 1,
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
        &mut cx,
    );
    assert!(!*cx.needs_redraw);
    r.receive(page(1, 0), &mut cx);
    assert!(*cx.needs_redraw);
    *cx.needs_redraw = false;
    cx.forced.clear();
    for reply in [page(1, 0), page(1, 1), page(0, 2)] {
        r.receive(reply, &mut cx);
        assert!(!*cx.needs_redraw);
        assert!(cx.forced.is_empty());
    }
    assert!(r.cache.get(1, 0).is_some());
    // Only inward swipes up from the bottom edge open the controls (the
    // top edge belongs to the Top Drawer, in `App`). Opening them
    // preserves the displayed page and requests a redraw.
    for (dir, from_y, to_y, opens) in [
        (Direction::Down, 0, 400, false),
        (Direction::Down, 168, 500, false),
        (Direction::Down, 169, 500, false),
        (Direction::Up, 1695, 1300, true),
        (Direction::Up, 1527, 1200, true),
        (Direction::Up, 1526, 1200, false),
        (Direction::Up, 100, 0, false),
        (Direction::Down, 1600, 1695, false),
        (Direction::Down, 700, 1100, false),
        (Direction::Up, 1100, 700, false),
    ] {
        let from = Point::new(636, from_y);
        let to = Point::new(636, to_y);
        for g in [Gesture::Down(from), Gesture::Move(to), Gesture::Swipe { dir, from, to }] {
            r.on_gesture(g, &mut cx);
        }
        assert_eq!(matches!(r.overlay, Overlay::Menu(_)), opens, "{dir:?} from {from_y}");
        assert_eq!(*cx.needs_redraw, opens);
        assert_eq!(r.target, 0);
        assert_eq!(r.shown.as_ref().unwrap().number, 0);
        assert!(cx.forced.is_empty());
        r.overlay = Overlay::None;
        *cx.needs_redraw = false;
    }
    // A touch that starts right after the opening swipe, like the rest of
    // a swipe the panel lost halfway, moves nothing. A later one does.
    let from = Point::new(636, 1600);
    r.on_gesture(Gesture::Down(from), &mut cx);
    r.on_gesture(Gesture::Swipe { dir: Direction::Up, from, to: Point::new(636, 1480) }, &mut cx);
    let Overlay::Menu(menu) = &r.overlay else { panic!("menu did not open") };
    let on_slider = menu.progress.rect().center();
    let opened = cx.now;
    for (start, end, jumps) in [(249, 600, false), (700, 750, true)] {
        cx.now = opened + Duration::from_millis(start);
        r.on_gesture(Gesture::Down(on_slider), &mut cx);
        cx.now = opened + Duration::from_millis(end);
        r.on_gesture(Gesture::Tap(on_slider), &mut cx);
        assert_eq!(r.target != 0, jumps, "touch {start} ms after the swipe");
    }
    r.target = 0;
    r.turn_pending = false;
    r.overlay = Overlay::None;
    r.back = None;
    *cx.needs_redraw = false;
    // Horizontal swipes still turn pages, including from the same edges.
    for (dir, from_y, expected) in [(Direction::Left, 100, 1), (Direction::Right, 1600, 0)] {
        let (from_x, to_x) = if dir == Direction::Left { (1000, 300) } else { (300, 1000) };
        r.on_gesture(Gesture::Swipe { dir, from: Point::new(from_x, from_y), to: Point::new(to_x, from_y) }, &mut cx);
        assert!(matches!(r.overlay, Overlay::None));
        assert_eq!(r.shown.as_ref().unwrap().number, expected);
        assert!(*cx.needs_redraw);
        *cx.needs_redraw = false;
        cx.forced.clear();
    }
    let p = Point::new(1100, 1000);
    for g in [Gesture::Down(p), Gesture::Move(p), Gesture::Cancel(p)] {
        r.on_gesture(g, &mut cx);
        assert!(!*cx.needs_redraw);
    }
    // A cached turn updates both page and footer and keeps the refresh policy.
    r.on_gesture(Gesture::Tap(p), &mut cx);
    assert!(*cx.needs_redraw);
    assert_eq!(r.shown.as_ref().unwrap().number, 1);
    assert_eq!(cx.forced.len(), 1);
    *cx.needs_redraw = false;
    r.on_gesture(Gesture::Tap(Point::new(636, 848)), &mut cx);
    assert!(*cx.needs_redraw);
    let slider = match &r.overlay {
        Overlay::Menu(menu) => menu.progress.rect(),
        _ => panic!("menu did not open"),
    };
    for g in [Gesture::Down(slider.center()), Gesture::Move(Point::new(slider.right(), slider.center().y))] {
        *cx.needs_redraw = false;
        r.on_gesture(g, &mut cx);
        assert!(*cx.needs_redraw, "slider must update before release");
    }
}

#[test]
fn resolutions_render_again_only_pages_whose_highlights_change() {
    let theme = Theme::for_dpi(150);
    let (mut r, commands) = test_reader("annotation-frames");
    r.pages = 3;
    test_cx(&theme, |cx| r.receive(Reply::Page(test_page(1, 0)), cx));
    test_cx(&theme, |cx| r.receive(Reply::Page(test_page(1, 1)), cx));
    let screen = r.screen;
    let redrawn = |r: &mut Reader, reply: Reply| {
        let mut needs_redraw = false;
        let mut cx = EventCx {
            theme: &theme,
            screen,
            now: Instant::now(),
            toast: &mut None,
            forced: &mut vec![],
            needs_redraw: &mut needs_redraw,
            swipe: &mut None,
            battery: None,
            dark: false,
            l10n: L10n::default(),
        };
        r.receive(reply, &mut cx);
        needs_redraw
    };
    let rendered = || -> Vec<usize> {
        commands
            .try_iter()
            .filter_map(|c| if let Command::Page { number, .. } = c { Some(number) } else { None })
            .collect()
    };
    let generation = r.cache.generation;
    let resolve = |r: &mut Reader, entries: Vec<crate::document::thread::Resolved>, painted| {
        r.annotations.revision += 1;
        r.annotations.resolving = true;
        let revision = r.annotations.revision;
        redrawn(r, Reply::Resolved { generation, revision, entries, openings: vec![], preview: false, painted })
    };
    rendered();
    // Nothing on these pages, before or after: nothing renders or draws again.
    assert!(!resolve(&mut r, vec![], 1));
    assert!(rendered().is_empty() && !r.annotations.paint_pending);
    // A highlight now on the next page renders just that page again.
    r.annotations.collection.records = vec![crate::annotations::Annotation {
        version: 1,
        kind: crate::annotations::Kind::Highlight,
        style: Default::default(),
        color: Default::default(),
        id: "h".into(),
        book: "book".into(),
        fingerprint: String::new(),
        range: crate::document::TextRange { start: Position::default(), end: Position::default() },
        quotation: "words".into(),
        created: String::new(),
        chapter: String::new(),
        note: None,
        provenance: None,
    }];
    let on = |page, last| vec![crate::document::thread::Resolved { index: 0, page: Some(page), last, offset: None }];
    assert!(!resolve(&mut r, on(1, 1), 2));
    assert_eq!(rendered(), vec![1]);
    assert!(!r.annotations.paint_pending, "the shown page is still right");
    let mut next = (*test_page(1, 1)).clone();
    next.annotation_revision = 2;
    next.annotations = vec![(0, vec![Rect::new(0, 0, 10, 10)])];
    test_cx(&theme, |cx| r.receive(Reply::Page(Arc::new(next)), cx));
    // Located again after a relayout (painted under the same revision):
    // the pages it painted stay.
    assert!(!resolve(&mut r, on(1, 1), 2));
    assert!(rendered().is_empty() && r.cache.get(1, 0).is_some());
    // Spreading onto the shown page renders it again, and draws it.
    assert!(!resolve(&mut r, on(0, 1), 4));
    assert_eq!(rendered(), vec![0, 1]);
    assert!(r.annotations.paint_pending);
    // A page painted under the replaced resolution is dropped, and can be asked for again.
    let mut old = (*test_page(1, 1)).clone();
    old.annotation_revision = 2;
    let book = crate::library::selection_tests::book(1);
    r.annotations.service =
        Some(crate::annotations::worker::Worker::new(r.store.clone(), book, r.worker.waker(), None));
    test_cx(&theme, |cx| r.receive(Reply::Page(Arc::new(old)), cx));
    assert!(r.cache.get(1, 0).is_none() && r.cache.request(1, 0));
    r.annotations.service = None;
    let mut page = (*test_page(1, 0)).clone();
    page.annotation_revision = 4;
    page.painted = vec![crate::document::thread::Paint {
        rect: Rect::new(0, 0, 10, 10),
        pixels: vec![],
        style: Default::default(),
        color: Default::default(),
        text: None,
        whole: false,
    }];
    assert!(redrawn(&mut r, Reply::Page(Arc::new(page))));
    assert!(!r.annotations.paint_pending);
    let _ = std::fs::remove_dir_all(settings_path(&r).parent().unwrap());
}
#[test]
fn hiding_a_highlight_takes_a_revision_and_evicts_highlighted_pages() {
    let theme = Theme::for_dpi(150);
    let (mut r, commands) = test_reader("reader-hide");
    let book = crate::library::selection_tests::book(1);
    r.annotations.service =
        Some(crate::annotations::worker::Worker::new(r.store.clone(), book, r.worker.waker(), None));
    r.annotations.ready = true;
    r.annotations.revision = 1;
    r.annotations.painted = 1;
    let mark = |id: &str| crate::annotations::Annotation {
        version: 1,
        kind: crate::annotations::Kind::Highlight,
        style: Default::default(),
        color: Default::default(),
        id: id.into(),
        book: "book".into(),
        fingerprint: String::new(),
        range: crate::document::TextRange { start: Position::default(), end: Position::default() },
        quotation: "words".into(),
        created: String::new(),
        chapter: String::new(),
        note: None,
        provenance: None,
    };
    r.annotations.collection.add(mark("h0"));
    r.annotations.collection.add(mark("h1"));
    let generation = r.cache.generation;
    let page_with = |number, rev, highlight| {
        let mut p = (*test_page(generation, number)).clone();
        p.annotation_revision = rev;
        p.annotations = vec![(highlight, vec![Rect::new(0, 0, 10, 10)])];
        Arc::new(p)
    };
    // Page 0 has no highlights, page 1 (shown) holds h0, page 2 only h1.
    let mut p0 = (*test_page(generation, 0)).clone();
    p0.annotation_revision = 1;
    let p1 = page_with(1, 1, 0);
    r.cache.insert(Arc::new(p0), (1, 0));
    r.cache.insert(p1.clone(), (1, 0));
    r.cache.insert(page_with(2, 1, 1), (1, 0));
    assert!((0..3).all(|n| r.cache.get(n, 0).is_some()));
    r.shown = Some(p1);
    r.target = 1;
    r.pages = 4;
    let _ = commands.try_iter().count();

    r.hide_annotation(Some("h0".into()), true);
    assert_eq!((r.annotations.revision, r.annotations.painted), (2, 2));
    // A page kept under the old revision would ignore taps on its highlights.
    assert!(r.cache.get(1, 0).is_none() && r.cache.get(2, 0).is_none(), "every page holding a highlight is evicted");
    assert!(r.cache.get(0, 0).is_some(), "pages without highlights stay cached");
    let sent: Vec<_> = commands.try_iter().collect();
    assert!(matches!(sent.first(), Some(Command::Hide { id: Some(id), revision: Some(2) }) if id == "h0"));
    assert!(sent.iter().any(|c| matches!(c, Command::Page { number: 1, prefetch: false, .. })));
    assert!(sent.iter().any(|c| matches!(c, Command::Page { number: 2, prefetch: true, .. })), "neighbour prefetched");

    let mut needs_redraw = false;
    test_cx(&theme, |cx| {
        r.receive(Reply::Page(page_with(1, 2, 0)), cx);
        needs_redraw = *cx.needs_redraw;
    });
    assert_eq!(r.shown.as_ref().map(|p| p.annotation_revision), Some(2), "reply under new revision is accepted");
    assert!(r.cache.get(1, 0).is_some());
    assert!(needs_redraw && !r.annotations.paint_pending);

    r.hide_annotation(None, true);
    assert_eq!((r.annotations.revision, r.annotations.painted), (3, 3));
    assert!(r.cache.get(1, 0).is_none() && r.cache.get(0, 0).is_some());
    let sent: Vec<_> = commands.try_iter().collect();
    assert!(matches!(sent.first(), Some(Command::Hide { id: None, revision: Some(3) })));
    assert!(sent.iter().any(|c| matches!(c, Command::Page { number: 1, prefetch: false, .. })));

    // While a check runs, the revision stays (its reply must stay current)
    // and the cache is left to `Reply::Resolved`.
    r.cache.insert(page_with(1, 3, 0), (1, 0));
    r.annotations.resolving = true;
    r.hide_annotation(Some("h0".into()), true);
    assert_eq!((r.annotations.revision, r.annotations.painted), (3, 3));
    assert!(r.cache.get(1, 0).is_some());
    let sent: Vec<_> = commands.try_iter().collect();
    assert!(matches!(sent.as_slice(), [Command::Hide { id: Some(id), revision: None }] if id == "h0"));
    let _ = std::fs::remove_dir_all(settings_path(&r).parent().unwrap());
}

#[test]
fn non_visual_reader_ticks_do_not_redraw_but_stepper_repeat_does() {
    let theme = Theme::for_dpi(150);
    let (mut r, _) = test_reader("reader-ticks");
    r.opening_notice_at = None;
    r.shown = Some(test_page(1, 0));
    r.layout = LayoutState::Idle { trying: false };
    let now = Instant::now();
    r.layout.debounce(now);
    let mut toast = None;
    let mut forced = Vec::new();
    let mut needs_redraw = false;
    let mut cx = EventCx {
        theme: &theme,
        screen: r.screen,
        now,
        battery: None,
        toast: &mut toast,
        forced: &mut forced,
        needs_redraw: &mut needs_redraw,
        swipe: &mut None,
        dark: false,
        l10n: L10n::default(),
    };
    r.on_tick(&mut cx);
    assert!(r.layout.running() && r.layout.due().is_none());
    assert!(!needs_redraw, "debounced layout_at sends command without a redundant redraw");
    // Held TextSheet stepper repeats and redraws, but only save after they rest.
    for label in ["Size", "Contrast"] {
        r.text(&theme);
        let Overlay::Text(sheet) = &mut r.overlay else { unreachable!() };
        let more = sheet.stepper_parts(label).2.center();
        let _ = sheet.on_gesture(&Gesture::Down(more), &mut r.settings.typography);
        let _ = sheet.on_gesture(&Gesture::LongPress(more), &mut r.settings.typography);
        let repeat_due = r.deadline().expect("stepper repeat deadline");
        let mut needs_redraw = false;
        let mut cx = EventCx {
            theme: &theme,
            screen: r.screen,
            now: repeat_due,
            battery: None,
            toast: &mut toast,
            forced: &mut forced,
            needs_redraw: &mut needs_redraw,
            swipe: &mut None,
            dark: false,
            l10n: L10n::default(),
        };
        r.on_tick(&mut cx);
        assert!(needs_redraw, "held {label} stepper tick updates its visible setting");
        let due = r.settings_save_at.expect("the step waits to be saved");
        assert_ne!(r.store.settings().typography, r.settings.typography, "a {label} step isn't written at once");
        r.overlay = Overlay::None;
        test_cx(&theme, |cx| {
            cx.now = due;
            r.on_tick(cx);
        });
        assert_eq!(r.store.settings().typography, r.settings.typography);
        assert!(r.settings_save_at.is_none() && !r.settings_save_pending);
    }
    // Opening the top drawer (the way to Settings) saves a waiting step at once.
    let before = r.settings.typography.clone();
    r.settings.typography.size_pt += 1.0;
    r.text_changed(&before);
    assert!(r.settings_save_at.is_some());
    r.top_drawer_opened();
    assert_eq!(r.store.settings().typography, r.settings.typography);
    assert!(r.settings_save_at.is_none() && !r.settings_save_pending);
    let _ = std::fs::remove_dir_all(settings_path(&r).parent().unwrap());
}

#[test]
fn contrast_draws_the_page_again_in_the_same_layout() {
    let theme = Theme::for_dpi(150);
    let (mut r, commands) = test_reader("contrast-redraw");
    r.pages = 20;
    r.layout = LayoutState::Idle { trying: false };
    r.target = 3;
    r.shown = Some(test_page(1, 3));
    r.cache.insert(test_page(1, 4), (3, 0));
    r.text(&theme);
    let more = match &r.overlay {
        Overlay::Text(sheet) => sheet.stepper_parts("Contrast").2.center(),
        _ => unreachable!(),
    };
    test_cx(&theme, |cx| {
        r.on_gesture(Gesture::Down(more), cx);
        r.on_gesture(Gesture::Tap(more), cx);
    });
    assert_eq!(r.settings.typography.contrast, Typography::CONTRAST.step);
    assert!(r.layout.due().is_none() && !r.layout.running(), "no layout");
    assert_eq!(r.cache.generation, 1);
    assert!(r.cache.get(4, 0).is_none(), "pages drawn at the old contrast are dropped");
    let sent: Vec<_> = commands.try_iter().collect();
    assert!(matches!(sent.as_slice(), [Command::Contrast(1), Command::Page { generation: 1, number: 3, .. }]));
    // A page drawn before the change is asked for again, not shown.
    test_cx(&theme, |cx| r.receive(Reply::Page(test_page(1, 3)), cx));
    assert_eq!(r.shown.as_ref().unwrap().contrast, 0);
    let mut page = (*test_page(1, 3)).clone();
    page.contrast = 1;
    test_cx(&theme, |cx| r.receive(Reply::Page(Arc::new(page)), cx));
    assert_eq!(r.shown.as_ref().unwrap().contrast, 1);
    let _ = std::fs::remove_dir_all(settings_path(&r).parent().unwrap());
}

#[test]
fn dark_mode_switch_renders_paper_on_timeout_keeps_position_and_handles_stale_replies() {
    let theme = Theme::for_dpi(150);
    let (mut r, commands) = test_reader("dark-switch");
    r.pages = 10;
    r.layout = LayoutState::Idle { trying: false };
    r.target = 3;
    let mut light_p3 = (*test_page(1, 3)).clone();
    light_p3.pixels = vec![0x10; 600 * 800].into();
    light_p3.offset = Some(1000);
    let light_p3 = Arc::new(light_p3);
    let start = Instant::now();
    at(start, &theme, |cx| r.display(light_p3, cx));
    r.save_pending = false;
    r.bars.speed.add(25.0);
    let samples_before = r.bars.speed.samples;
    r.highlight = Some((SelectionRequest { generation: 1, page: 3, id: 1 }, vec![Rect::new(20, 20, 40, 20)]));
    r.selection.selected = Some(crate::document::Selection {
        text: "word".into(),
        range: crate::document::TextRange { start: Position("s".into()), end: Position("e".into()) },
        rects: vec![Rect::new(30, 80, 50, 20)],
        start_page: 3,
        start_visible: true,
        end_visible: true,
        start_rtl: false,
        end_rtl: false,
        context: None,
        offset: None,
    });
    r.cache.insert(test_page(1, 4), (3, 0));
    let _: Vec<_> = commands.try_iter().collect();

    // Switch to dark mode: cache resets (including requested), shown stays, position/selection/sampler untouched.
    test_cx(&theme, |cx| r.set_dark(true, cx));
    assert!(r.waiting_for_dark());
    assert!(!r.fills_canvas(), "timeout frame clears to dark paper");
    assert_eq!(r.cache.generation, 1);
    assert!(r.cache.get(4, 0).is_none());
    assert!(!r.save_pending && r.selection.selected.is_some());
    let sent: Vec<_> = commands.try_iter().collect();
    assert!(matches!(
        sent.as_slice(),
        [Command::Page { generation: 1, number: 3, part: 0, dark: true, prefetch: false }]
    ));

    // Timeout draw keeps dark paper (no "Opening book…", no light pixels, no white invert_rect boxes).
    let mut canvas = crate::gfx::Canvas::new(600, 800);
    canvas.set_dark(true);
    canvas.fill(crate::ui::theme::PAPER);
    let (mut text, mut icons, mut hints) =
        (crate::gfx::TextRenderer::new(), crate::gfx::IconRenderer::default(), Vec::new());
    {
        let mut cx = DrawCx::english(&mut canvas, &mut text, &mut icons, &theme, &mut hints);
        r.draw(&mut cx);
    }
    assert_eq!(canvas.gray_data()[100 * 600 + 100], crate::ui::theme::PAPER, "timeout shows paper, not old page");
    assert_eq!(canvas.gray_data()[25 * 600 + 25], crate::ui::theme::PAPER, "highlight invert suppressed");
    assert_eq!(canvas.gray_data()[90 * 600 + 40], crate::ui::theme::PAPER, "selection invert suppressed");
    assert_eq!(canvas.gray_data()[400 * 600 + 300], crate::ui::theme::PAPER, "no Opening book notice");

    // Stale-polarity Reply::Page is never shown and re-requests when target isn't in flight.
    r.cache.reset(1);
    test_cx(&theme, |cx| r.receive(Reply::Page(test_page(1, 3)), cx));
    assert!(!r.shown.as_ref().unwrap().dark);
    assert!(matches!(
        commands.try_iter().collect::<Vec<_>>().as_slice(),
        [Command::Page { generation: 1, number: 3, part: 0, dark: true, prefetch: false }]
    ));

    // Stale-polarity Reply::Jumped accepts target without showing wrong-polarity page, and re-requests.
    test_cx(&theme, |cx| assert!(r.jump_position(None, Position("jump".into()), cx)));
    let jump_id = r.jump;
    let _: Vec<_> = commands.try_iter().collect();
    test_cx(&theme, |cx| r.receive(Reply::Jumped { jump: jump_id, page: test_page(1, 6) }, cx));
    assert_eq!(r.target, 6);
    assert_eq!(r.shown.as_ref().unwrap().number, 3, "light jumped page never displays");
    assert!(matches!(
        commands.try_iter().collect::<Vec<_>>().as_slice(),
        [Command::Page { generation: 1, number: 6, part: 0, dark: true, prefetch: false }]
    ));

    // Back on target 3: arriving dark page replaces unmarked shown, redraws, prefetches, keeps sampler & selection.
    r.target = 3;
    let mut dark_p3 = (*test_page(1, 3)).clone();
    dark_p3.dark = true;
    dark_p3.pixels = vec![0x42; 600 * 800].into();
    let mut redraw = false;
    let screen = r.screen;
    r.receive(
        Reply::Page(Arc::new(dark_p3)),
        &mut EventCx {
            theme: &theme,
            screen,
            now: Instant::now(),
            toast: &mut None,
            forced: &mut vec![],
            needs_redraw: &mut redraw,
            swipe: &mut None,
            battery: None,
            dark: false,
            l10n: L10n::default(),
        },
    );
    assert!(redraw && !r.waiting_for_dark() && r.fills_canvas());
    assert!(!r.save_pending, "re-render must not trigger a position write");
    assert_eq!(r.bars.speed.samples, samples_before);
    assert!(
        r.bars
            .sampler
            .shown(start + Duration::from_secs(20), Some(1500), crate::reader::speed::Turn::Forward)
            .is_some(),
        "polarity switch must keep active page timing in sampler"
    );
    assert!(r.selection.selected.is_some());
    let prefetches: Vec<_> = commands.try_iter().collect();
    assert!(prefetches.iter().all(|c| matches!(c, Command::Page { dark: true, .. })));
    assert!(!prefetches.is_empty(), "neighbours prefetched on polarity change");

    // waiting_for_open cancels gracefully on set_dark so old covers don't linger.
    let (mut opening, _) = test_reader("opening-dark");
    assert!(opening.waiting_for_open() && opening.keeps_canvas());
    let mut redraw2 = false;
    opening.set_dark(
        true,
        &mut EventCx {
            theme: &theme,
            screen,
            now: Instant::now(),
            toast: &mut None,
            forced: &mut vec![],
            needs_redraw: &mut redraw2,
            swipe: &mut None,
            battery: None,
            dark: false,
            l10n: L10n::default(),
        },
    );
    assert!(redraw2 && !opening.waiting_for_open() && !opening.keeps_canvas());
    let _ = std::fs::remove_dir_all(settings_path(&r).parent().unwrap());
    let _ = std::fs::remove_dir_all(settings_path(&opening).parent().unwrap());
}

/// A plain page turn asks for a swipe in its direction, with the setting
/// on a Kindle that can; turns that flash, jumps, the setting off and a
/// Kindle without the capability don't.
#[test]
fn plain_page_turns_ask_for_a_swipe_in_their_direction() {
    use TurnDirection::{Back, Forward};
    let theme = Theme::for_dpi(150);
    let (mut r, _commands) = test_reader("swipe");
    r.pages = 20;
    r.layout = LayoutState::Idle { trying: false };
    r.refresh.set_every(4);
    place(&mut r, 5);
    let start = Instant::now();
    let mut seconds = 0;
    // A second apart, so the periodic flash isn't deferred.
    let mut turn = |r: &mut Reader, page: usize, stepping: bool| {
        seconds += 1;
        let cached = Page { images: page == 4, ..(*test_page(1, page)).clone() };
        r.cache.insert(Arc::new(cached), (page, 0));
        let (screen, mut forced, mut swipe) = (r.screen, vec![], None);
        r.go_to(
            page,
            stepping,
            &mut EventCx {
                theme: &theme,
                screen,
                now: start + Duration::from_secs(seconds),
                toast: &mut None,
                forced: &mut forced,
                needs_redraw: &mut false,
                swipe: &mut swipe,
                battery: None,
                dark: false,
                l10n: L10n::default(),
            },
        );
        (forced.last().map(|u| u.mode), swipe)
    };
    let page = Some(RefreshMode::Page);
    r.settings.page_animation = true;
    assert_eq!(turn(&mut r, 6, true), (page, None), "no capability");
    r.store = r.store.clone().with_page_animation(true);
    r.settings.page_animation = false;
    assert_eq!(turn(&mut r, 5, true), (page, None), "setting off");
    r.settings.page_animation = true;
    assert_eq!(turn(&mut r, 6, true), (page, Some(Forward)));
    assert_eq!(turn(&mut r, 7, true), (Some(RefreshMode::Full), None), "the periodic flash");
    assert_eq!(turn(&mut r, 6, true), (page, Some(Back)));
    assert_eq!(turn(&mut r, 4, true), (Some(RefreshMode::Clean), None), "a page with pictures");
    assert_eq!(turn(&mut r, 12, false), (page, None), "a jump");
    remove_store("swipe");
}

#[test]
fn slow_book_open_animates_dots_after_five_seconds_and_stops_on_page_or_error() {
    use crate::gfx::{Canvas, IconRenderer, TextRenderer};
    let theme = Theme::for_dpi(150);
    let (mut r, _) = test_reader("opening-dots");
    let started = r.opened_at.unwrap();
    // First deadline is the 150 ms opening notice grace period.
    let notice_due = r.opening_notice_at.unwrap();
    assert_eq!(r.deadline(), Some(notice_due));
    let tick = |r: &mut Reader, now: Instant| -> bool {
        let mut needs_redraw = false;
        r.on_tick(&mut EventCx {
            theme: &theme,
            screen: r.screen,
            now,
            toast: &mut None,
            forced: &mut vec![],
            needs_redraw: &mut needs_redraw,
            swipe: &mut None,
            battery: None,
            dark: false,
            l10n: L10n::default(),
        });
        needs_redraw
    };
    assert!(tick(&mut r, notice_due), "150 ms notice shows static Opening book…");
    // Next wakeup is at 5 seconds; nothing redraws before then.
    let anim_start = started + crate::ui::widgets::busy::ANIMATE_AFTER;
    assert_eq!(r.deadline(), Some(anim_start));
    assert!(!tick(&mut r, anim_start - Duration::from_millis(1)));

    // At 5s and 6s, Reader redraws and hints the dot slot with RefreshMode::Fast.
    assert!(tick(&mut r, anim_start));
    assert_eq!(r.opening_dots.dots(), ".");
    assert_eq!(r.deadline(), Some(anim_start + Duration::from_secs(1)));
    let mut canvas = Canvas::new(600, 800);
    let (mut text, mut icons, mut hints) = (TextRenderer::new(), IconRenderer::default(), Vec::new());
    r.draw(&mut DrawCx::english(&mut canvas, &mut text, &mut icons, &theme, &mut hints));
    assert_eq!(hints.len(), 1);
    assert_eq!(hints[0].mode, RefreshMode::Fast);

    assert!(tick(&mut r, anim_start + Duration::from_secs(1)));
    assert_eq!(r.opening_dots.dots(), "..");

    // Once the first page arrives, no dot timer remains.
    test_cx(&theme, |cx| r.display(test_page(1, 0), cx));
    assert_eq!(r.deadline(), None);

    // An open error also stops the dot timer.
    let (mut r_err, _) = test_reader("opening-dots-err");
    test_cx(&theme, |cx| r_err.receive(Reply::Error { generation: 1, message: "broken".into() }, cx));
    assert_eq!(r_err.deadline(), None);

    remove_store("opening-dots");
    remove_store("opening-dots-err");
}

/// The overlays that used to redraw on every touch (Notes, the module
/// install sheet and the remove-bookmark confirmation): a finger move
/// redraws only when it lifts a press on one of their controls.
#[test]
fn overlay_moves_redraw_only_when_pressed_state_changes() {
    use crate::geom::Point;

    let theme = Theme::for_dpi(150);
    // A sheet's close button: at its top-right corner, mm(62) from the bottom.
    let close_p = Point::new(600 - theme.margin - theme.mm(2.0), 800 - theme.mm(62.0) + theme.mm(6.5));
    let back_p = Point::new(theme.margin + theme.target / 2 - theme.mm(2.0), theme.top_bar / 2);
    let check = |r: &mut Reader, p: Point, name: &str| {
        let redraws = |r: &mut Reader, g: Gesture| {
            refreshes(&theme, |cx| {
                r.on_gesture(g, cx);
            })
            .1
        };
        assert!(!redraws(r, Gesture::Move(p)), "{name}: a move with nothing held");
        assert!(redraws(r, Gesture::Down(p)), "{name}: pressing redraws");
        assert!(redraws(r, Gesture::Move(p)), "{name}: the move lifting the press");
        assert!(!redraws(r, Gesture::Move(p)), "{name}: a second move changes nothing");
    };

    let (mut r, _) = test_reader("overlay-move-highlights");
    test_cx(&theme, |cx| r.open_highlights(None, cx));
    check(&mut r, back_p, "Highlights");

    let (mut r, _) = test_reader("overlay-move-install");
    let module = verso_update::check::Module {
        id: "fonts-serif".into(),
        name: "Serif fonts".into(),
        description: "Charis, Source Serif 4 and EB Garamond".into(),
        download: 4_200_000,
        unpacked: 9_800_000,
        min_app: None,
        hash: String::new(),
        install: "verso/fonts/serif".into(),
    };
    r.overlay = Overlay::Install(Box::new(ModuleSheet::new(&theme, r.screen, module, false, None, L10n::default())));
    check(&mut r, close_p, "Install");

    let (mut r, _) = test_reader("overlay-move-remove");
    r.overlay = Overlay::RemoveBookmark(Box::new(ConfirmDelete::with_action(
        &theme,
        r.screen,
        true,
        "Remove bookmark?",
        "This bookmark has a note.".into(),
        "Remove",
        Icon::Trash,
        L10n::default(),
    )));
    check(&mut r, close_p, "RemoveBookmark");

    remove_store("overlay-move-highlights");
    remove_store("overlay-move-install");
    remove_store("overlay-move-remove");
}
