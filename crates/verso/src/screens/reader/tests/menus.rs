//! Page buttons, bookmarks, the menu and settings saved while reading.

use super::*;

#[test]
fn queued_turns_in_one_batch_skip_intermediate_pages() {
    let (mut r, commands) = test_reader("batch-skip");
    let theme = Theme::for_dpi(150);
    r.pages = 20;
    r.layout = LayoutState::Idle { trying: false };
    r.target = 5;
    r.shown = Some(test_page(1, 5));
    r.cache.insert(test_page(1, 5), (5, 0));
    r.cache.insert(test_page(1, 6), (5, 0)); // already prefetched
    let forward = crate::geom::Point::new(500, 400);
    let back = crate::geom::Point::new(50, 400);

    // Three rapid forward taps queued together skip cached page 6 and uncached page 7.
    test_cx(&theme, |cx| {
        r.begin_batch();
        for _ in 0..3 {
            r.on_gesture(Gesture::Tap(forward), cx);
        }
        assert_eq!(r.target, 8);
        assert_eq!(r.shown.as_ref().unwrap().number, 5);
        assert!(!*cx.needs_redraw);
        assert!(cx.forced.is_empty());
        assert!(commands.try_iter().next().is_none());
        r.finish_batch(cx);
        assert_eq!(r.shown.as_ref().unwrap().number, 5, "stale cached page 6 must not be shown");
        assert!(cx.forced.is_empty());
        let requested: Vec<_> = commands
            .try_iter()
            .filter_map(|c| match c {
                Command::Page { number, .. } => Some(number),
                _ => None,
            })
            .collect();
        assert_eq!(requested, vec![8], "only the final target page should be requested");
        r.receive(Reply::Page(test_page(1, 8)), cx);
        assert_eq!(r.shown.as_ref().unwrap().number, 8);
        assert_eq!(cx.forced.len(), 1);
        // Drain neighbour prefetches queued by display(8).
        let _ = commands.try_iter().count();
    });

    // Forward then back in the same batch cancels out with no redraw or request.
    r.cache.insert(test_page(1, 9), (8, 0));
    test_cx(&theme, |cx| {
        r.begin_batch();
        r.on_gesture(Gesture::Tap(forward), cx);
        r.on_gesture(Gesture::Tap(back), cx);
        r.finish_batch(cx);
        assert_eq!(r.target, 8);
        assert_eq!(r.shown.as_ref().unwrap().number, 8);
        assert!(!*cx.needs_redraw);
        assert!(cx.forced.is_empty());
        assert!(commands.try_iter().next().is_none());
    });

    // A single cached tap in a batch still displays immediately on finish_batch.
    test_cx(&theme, |cx| {
        r.begin_batch();
        r.on_gesture(Gesture::Tap(forward), cx);
        r.finish_batch(cx);
        assert_eq!(r.shown.as_ref().unwrap().number, 9);
        assert_eq!(cx.forced.len(), 1);
    });

    // A background page reply arriving mid-batch doesn't display before later taps run.
    test_cx(&theme, |cx| {
        r.begin_batch();
        r.on_gesture(Gesture::Tap(forward), cx); // target -> 10
        r.receive(Reply::Page(test_page(1, 10)), cx);
        assert_eq!(r.shown.as_ref().unwrap().number, 9);
        r.on_gesture(Gesture::Tap(forward), cx); // target -> 11
        r.finish_batch(cx);
        assert_eq!(r.shown.as_ref().unwrap().number, 9);
        assert_eq!(r.target, 11);
    });

    // A turn followed by opening the menu in the same batch commits the turn first.
    r.shown = Some(test_page(1, 9));
    r.target = 9;
    r.cache.insert(test_page(1, 10), (9, 0));
    test_cx(&theme, |cx| {
        r.begin_batch();
        r.on_gesture(Gesture::Tap(forward), cx);
        r.on_gesture(Gesture::Tap(crate::geom::Point::new(300, 400)), cx);
        r.finish_batch(cx);
        assert_eq!(r.shown.as_ref().unwrap().number, 10);
        assert!(matches!(r.overlay, Overlay::Menu(_)));
    });

    let _ = std::fs::remove_dir_all(settings_path(&r).parent().unwrap());
}

#[test]
fn page_buttons_turn_pages_in_plain_reading_and_page_open_lists() {
    let (mut r, commands) = test_reader("page-buttons");
    let theme = Theme::for_dpi(150);
    r.pages = 20;
    r.layout = LayoutState::Idle { trying: false };
    r.target = 5;
    r.shown = Some(test_page(1, 5));
    r.cache.insert(test_page(1, 5), (5, 0));
    r.cache.insert(test_page(1, 6), (5, 0));
    r.cache.insert(test_page(1, 4), (5, 0));
    test_cx(&theme, |cx| {
        r.on_key(KeyAction::PageNext, cx);
        assert_eq!(r.target, 6);
        assert_eq!(r.shown.as_ref().unwrap().number, 6, "a cached page shows at once");
        r.cache.insert(test_page(1, 5), (6, 0));
        r.on_key(KeyAction::PagePrev, cx);
        r.on_key(KeyAction::PagePrev, cx);
        assert_eq!(r.target, 4);
    });
    // The first page stays put going back.
    r.target = 0;
    r.shown = Some(test_page(1, 0));
    test_cx(&theme, |cx| {
        r.on_key(KeyAction::PagePrev, cx);
        assert_eq!(r.target, 0);
    });
    // Over the Reader Menu a button does nothing.
    test_cx(&theme, |cx| {
        r.menu(cx);
        assert!(matches!(r.overlay, Overlay::Menu(_)));
        r.on_key(KeyAction::PageNext, cx);
        assert_eq!(r.target, 0);
        assert!(matches!(r.overlay, Overlay::Menu(_)));
    });
    // Over Contents they page its list as a swipe would, not the book.
    let toc: Vec<_> = (0..100)
        .map(|i| TocEntry {
            title: format!("Chapter {i}"),
            level: 1,
            page: i / 5,
            position: Position(format!("{i}")),
            y: None,
        })
        .collect();
    let numbering = r.page_numbering();
    r.overlay = Overlay::Contents(Box::new(Contents::new(
        &theme,
        r.screen,
        toc.into(),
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
    let contents_page = |r: &Reader| match &r.overlay {
        Overlay::Contents(contents) => contents.visual_state().2.0,
        _ => panic!("Contents closed"),
    };
    test_cx(&theme, |cx| {
        r.on_key(KeyAction::PageNext, cx);
        assert_eq!((contents_page(&r), r.target), (1, 0));
        r.on_key(KeyAction::PagePrev, cx);
        r.on_key(KeyAction::PagePrev, cx);
        assert_eq!(contents_page(&r), 0);
    });
    let _ = commands.try_iter().count();
    let _ = std::fs::remove_dir_all(settings_path(&r).parent().unwrap());
}

#[test]
fn the_corner_and_the_menu_ribbon_toggle_the_bookmark_without_rendering_the_page() {
    use crate::document::{Opening, TextRange};
    use crate::geom::Point;
    let theme = Theme::for_dpi(150);
    let (mut r, commands) = test_reader("bookmarks");
    r.pages = 10;
    r.layout = LayoutState::Idle { trying: false };
    r.target = 3;
    r.shown = Some(test_page(1, 3));
    r.cache.insert(test_page(1, 3), (3, 0));
    r.cache.insert(test_page(1, 4), (3, 0));
    r.annotations.ready = true;
    let corner = Point::new(598, 2);
    let tap = |r: &mut Reader, p: Point, cx: &mut EventCx| {
        r.on_gesture(Gesture::Down(p), cx);
        r.on_gesture(Gesture::Tap(p), cx);
    };
    let opening = |commands: &std::sync::mpsc::Receiver<Command>| {
        commands.try_iter().find_map(|c| match c {
            Command::Opening(request) => Some(request),
            _ => None,
        })
    };
    let reply = |request| Reply::Opening {
        request,
        result: Ok(Opening {
            range: TextRange { start: Position("/p[3]".into()), end: Position("/p[3]/text().20".into()) },
            text: "It was a bright cold".into(),
            offset: None,
        }),
    };
    let draw = |r: &mut Reader| {
        let (mut canvas, mut text, mut icons) =
            (crate::gfx::Canvas::new(600, 800), crate::gfx::TextRenderer::new(), crate::gfx::IconRenderer::default());
        let mut hints = vec![];
        r.draw(&mut DrawCx::english(&mut canvas, &mut text, &mut icons, &theme, &mut hints));
        let mark = r.mark_rect(&theme);
        let inked = canvas.gray_data()[(mark.center().y * 600 + mark.center().x) as usize] == INK;
        assert!(hints.iter().all(|h| h.mode != RefreshMode::Fast), "a tapped mark gets a grayscale refresh");
        inked
    };
    assert!(!draw(&mut r));
    // The corner tap asks for the page's opening words, then shows the mark,
    // The page stays the cached one.
    test_cx(&theme, |cx| tap(&mut r, corner, cx));
    let request = opening(&commands).expect("asks for the opening words");
    assert_eq!((request.page, r.target), (3, 3), "a corner tap never turns the page");
    test_cx(&theme, |cx| r.receive(reply(request), cx));
    assert!(r.annotations.bookmarked(3));
    assert!(draw(&mut r));
    assert!(!commands.try_iter().any(|c| matches!(c, Command::Page { .. } | Command::Resolve { .. })));
    r.annotations.pending = false;
    // The menu's ribbon shows the state and removes it; the menu stays.
    test_cx(&theme, |cx| {
        r.menu(cx);
        let Overlay::Menu(menu) = &r.overlay else { unreachable!() };
        let ribbon = menu.bookmark_rect().center();
        tap(&mut r, ribbon, cx);
    });
    assert!(matches!(r.overlay, Overlay::Menu(_)) && !r.annotations.bookmarked(3));
    // Tapping again while the removal saves says it isn't ready yet.
    let mut toast = None;
    let Overlay::Menu(menu) = &r.overlay else { unreachable!() };
    let ribbon = menu.bookmark_rect().center();
    r.on_gesture(
        Gesture::Down(ribbon),
        &mut EventCx {
            theme: &theme,
            screen: r.screen,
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
    r.on_gesture(
        Gesture::Tap(ribbon),
        &mut EventCx {
            theme: &theme,
            screen: r.screen,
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
    assert_eq!(toast.map(|t| t.text).as_deref(), Some("Highlights aren't ready to save yet. Try again in a moment."));
    r.annotations.pending = false;
    r.overlay = Overlay::None;
    // A bookmark with a note is removed only after asking.
    test_cx(&theme, |cx| tap(&mut r, corner, cx));
    let request = opening(&commands).unwrap();
    test_cx(&theme, |cx| r.receive(reply(request), cx));
    r.annotations.pending = false;
    r.annotations.collection.records[0].note = Some("Opening image".into());
    for remove in [false, true] {
        test_cx(&theme, |cx| tap(&mut r, corner, cx));
        let Overlay::RemoveBookmark(confirm) = &r.overlay else { panic!("asks first") };
        let button = if remove { confirm.delete.rect() } else { confirm.cancel.rect() };
        test_cx(&theme, |cx| tap(&mut r, button.center(), cx));
        assert!(matches!(r.overlay, Overlay::None));
        assert_eq!(r.annotations.bookmarked(3), !remove);
    }
    // With the corner tap off, the corner turns the page like the rest of
    // the forward zone.
    r.annotations.pending = false;
    r.settings.bookmark_corner = false;
    test_cx(&theme, |cx| tap(&mut r, corner, cx));
    assert_eq!(r.target, 4);
    assert!(opening(&commands).is_none());
    // A corner tap right after a turn in the same batch bookmarks the page
    // it turned to.
    r.settings.bookmark_corner = true;
    r.cache.insert(test_page(1, 5), (4, 0));
    test_cx(&theme, |cx| {
        r.begin_batch();
        tap(&mut r, Point::new(500, 400), cx);
        tap(&mut r, corner, cx);
        r.finish_batch(cx);
    });
    assert_eq!(r.shown.as_ref().map(|p| p.number), Some(5));
    assert_eq!(opening(&commands).map(|request| request.page), Some(5));
    let _ = std::fs::remove_dir_all(settings_path(&r).parent().unwrap());
}

#[test]
fn menu_opens_quick_settings_and_the_drawer_only_in_plain_reading() {
    let theme = Theme::for_dpi(150);
    let (mut r, _) = test_reader("menu-quick-settings");
    r.pages = 10;
    r.layout = LayoutState::Idle { trying: false };
    r.metadata.title = "Ender's Game".into();
    assert!(r.allows_top_drawer(), "plain reading");
    assert_eq!(r.top_drawer_book(), Some(TopDrawerBook { title: "Ender's Game".into(), searchable: true }));
    test_cx(&theme, |cx| {
        // Both the Sun button and the Battery indicator close the menu and ask for the drawer.
        for target in [true, false] {
            r.menu(cx);
            assert!(r.allows_top_drawer(), "the drawer replaces the menu");
            let Overlay::Menu(menu) = &r.overlay else { unreachable!() };
            let p = if target { menu.light_rect().center() } else { menu.battery_rect().center() };
            r.on_gesture(Gesture::Down(p), cx);
            assert!(matches!(r.on_gesture(Gesture::Tap(p), cx), Action::OpenTopDrawer));
            assert!(matches!(r.overlay, Overlay::None));
        }
        // In-book drawer actions open search and close the book.
        assert!(matches!(r.on_top_drawer_book(TopDrawerBookAction::Search, cx), Action::None));
        assert!(matches!(r.overlay, Overlay::Search(_)));
        r.overlay = Overlay::None;
        assert!(matches!(r.on_top_drawer_book(TopDrawerBookAction::CloseBook, cx), Action::Pop));
        // A swipe opening the drawer over the menu closes it too.
        r.menu(cx);
    });
    r.top_drawer_opened();
    assert!(matches!(r.overlay, Overlay::None));
    r.top_drawer_opened();
    assert!(matches!(r.overlay, Overlay::None), "nothing else is closed");
    r.text(&theme);
    assert!(!r.allows_top_drawer(), "a sheet is open");
    r.overlay = Overlay::None;
    r.extension = Some(annotations::ExtendBar::new(&theme, r.screen, L10n::default(), false));
    assert!(!r.allows_top_drawer(), "extending a highlight");
    r.extension = None;
    r.selection.extending = true;
    assert!(!r.allows_top_drawer(), "selecting");
    r.selection.clear();
    assert!(r.allows_top_drawer());
    let _ = std::fs::remove_dir_all(settings_path(&r).parent().unwrap());
}

#[test]
fn hinting_saved_over_the_book_draws_the_page_again_without_a_layout() -> anyhow::Result<()> {
    let theme = Theme::for_dpi(150);
    let (mut r, commands) = test_reader("hinting-sync");
    r.pages = 10;
    r.layout = LayoutState::Idle { trying: false };
    let mut settings = r.settings.clone();
    r.store.save_settings(&settings)?;
    while commands.try_recv().is_ok() {}
    // Saved with a contrast change: both apply before the one page drawn.
    settings.font_hinting = crate::document::FontHinting::FontsOwn;
    settings.typography.contrast += 1;
    r.store.save_settings(&settings)?;
    test_cx(&theme, |cx| r.on_background(cx));
    assert_eq!(r.settings.font_hinting, crate::document::FontHinting::FontsOwn);
    assert!(r.layout.due().is_none() && !r.layout.running(), "no layout");
    let sent: Vec<_> = commands.try_iter().collect();
    let hinting = sent.iter().position(|c| matches!(c, Command::Hinting(crate::document::FontHinting::FontsOwn)));
    let pages: Vec<_> = sent.iter().enumerate().filter(|(_, c)| matches!(c, Command::Page { .. })).collect();
    assert_eq!(pages.len(), 1, "one page drawn, in the new hinting and contrast");
    assert!(hinting.is_some_and(|h| h < pages[0].0), "hinting is sent before the page");
    // The page shown was drawn in the old hinting: the one drawn again
    // replaces it and the screen redraws, though nothing else about it differs.
    let own = crate::document::FontHinting::FontsOwn;
    r.target = 3;
    r.shown = Some(test_page(1, 3));
    let mut old = (*test_page(1, 4)).clone();
    old.generation = 1;
    old.contrast = r.contrast();
    let (mut redraw, mut forced, mut toast) = (false, vec![], None);
    let mut receive = |r: &mut Reader, page: Arc<Page>, redraw: &mut bool| {
        let mut cx = EventCx {
            theme: &theme,
            screen: Rect::new(0, 0, 600, 800),
            now: Instant::now(),
            toast: &mut toast,
            forced: &mut forced,
            needs_redraw: redraw,
            swipe: &mut None,
            battery: None,
            dark: false,
            l10n: L10n::default(),
        };
        r.receive(Reply::Page(page), &mut cx);
    };
    // A page drawn in the old hinting isn't cached.
    receive(&mut r, Arc::new(old), &mut redraw);
    assert!(r.cache.get(4, 0).is_none(), "a page in the old hinting is dropped");
    assert_eq!(r.shown.as_ref().unwrap().hinting, Default::default());
    let mut page = (*test_page(1, 3)).clone();
    page.hinting = own;
    page.contrast = r.contrast();
    receive(&mut r, Arc::new(page), &mut redraw);
    assert_eq!(r.shown.as_ref().unwrap().hinting, own);
    assert!(redraw, "the page on screen is drawn again");
    // The reader never edits hinting, so its pending text save doesn't hold it back.
    r.settings_save_pending = true;
    settings.font_hinting = crate::document::FontHinting::Automatic;
    r.store.save_settings(&settings)?;
    test_cx(&theme, |cx| r.on_background(cx));
    assert!(commands.try_iter().any(|c| matches!(c, Command::Hinting(crate::document::FontHinting::Automatic))));
    r.settings_save_pending = false;
    let _ = std::fs::remove_dir_all(settings_path(&r).parent().unwrap());
    Ok(())
}

#[test]
fn settings_saved_over_the_book_apply_without_reopening_it() -> anyhow::Result<()> {
    let theme = Theme::for_dpi(150);
    let (mut r, commands) = test_reader("settings-sync");
    let mut settings = r.store.settings();
    settings.typography.size_pt = 20.0;
    settings.tap_zones = crate::reader::TapZones::Halves;
    settings.page_flash = 3;
    settings.dark_page_flash = Some(2);
    settings.dark_chapter_flash = true;
    settings.developer = true;
    settings.page_animation = true;
    settings.page_layout.top.on = true;
    r.store.save_settings(&settings)?;
    r.layout = LayoutState::Idle { trying: false };
    test_cx(&theme, |cx| r.on_background(cx));
    assert_eq!(r.settings.tap_zones, crate::reader::TapZones::Halves);
    assert_eq!(r.settings.page_flash, 3);
    assert!(r.settings.developer && r.settings.page_animation);
    // Setup/Settings turned a bar on and changed text size: both apply and trigger a relayout.
    assert!(r.settings.page_layout.top.on);
    assert_eq!(r.settings.typography.size_pt, 20.0);
    assert!(r.layout.due().is_some());
    // A layout-affecting typography change on its own triggers a relayout.
    r.layout = LayoutState::Idle { trying: false };
    settings.typography.size_pt = 22.0;
    r.store.save_settings(&settings)?;
    test_cx(&theme, |cx| r.on_background(cx));
    assert_eq!(r.settings.typography.size_pt, 22.0);
    assert!(r.layout.due().is_some());
    // A contrast-only change updates contrast and requests the current page without relayout.
    r.pages = 10;
    r.layout = LayoutState::Idle { trying: false };
    r.layout = LayoutState::Idle { trying: false };
    while commands.try_recv().is_ok() {}
    settings.typography.contrast = 4;
    r.store.save_settings(&settings)?;
    test_cx(&theme, |cx| r.on_background(cx));
    assert_eq!(r.settings.typography.contrast, 4);
    assert!(r.layout.due().is_none());
    let sent: Vec<_> = commands.try_iter().collect();
    assert!(sent.iter().any(|c| matches!(c, Command::Contrast(4))));
    assert!(sent.iter().any(|c| matches!(c, Command::Page { .. })));
    // Pending reader-side text/layout saves keep external typography and page_layout edits out.
    r.settings_save_pending = true;
    r.layout = LayoutState::Idle { trying: false };
    settings.typography.size_pt = 26.0;
    settings.typography.contrast = 1;
    settings.page_layout.top.on = false;
    r.store.save_settings(&settings)?;
    test_cx(&theme, |cx| r.on_background(cx));
    assert_eq!(r.settings.typography.size_pt, 22.0);
    assert_eq!(r.settings.typography.contrast, 4);
    assert!(r.settings.page_layout.top.on);
    assert!(r.layout.due().is_none());
    assert!(commands.try_recv().is_err());
    r.settings_save_pending = false;
    // On a PDF, external typography and margin-only layout saves update stored settings without relayout.
    r.pdf = Some(PdfView::default());
    r.layout = LayoutState::Idle { trying: false };
    settings.typography.size_pt = 24.0;
    settings.typography.contrast = 2;
    settings.page_layout = r.settings.page_layout.clone();
    settings.page_layout.margins.top = 16;
    r.store.save_settings(&settings)?;
    test_cx(&theme, |cx| r.on_background(cx));
    assert_eq!(r.settings.typography.size_pt, 24.0);
    assert_eq!(r.settings.typography.contrast, 2);
    assert_eq!(r.settings.page_layout.margins.top, 16);
    assert!(r.layout.due().is_none());
    assert!(commands.try_recv().is_err());
    settings.typography.contrast = 3;
    r.store.save_settings(&settings)?;
    test_cx(&theme, |cx| r.on_background(cx));
    assert_eq!(r.settings.typography.contrast, 3);
    assert!(r.layout.due().is_none());
    assert!(commands.try_recv().is_err());
    r.pdf = None;
    // Returning from Settings syncs newly saved typography, page_layout and page_numbers
    // immediately, rebuilds an open Contents overlay, and redraws.
    r.layout = LayoutState::Idle { trying: false };
    r.pages = 25;
    r.target = 7;
    r.toc = vec![
        TocEntry { title: "Cover".into(), level: 1, page: 0, position: Position("cover".into()), y: None },
        TocEntry { title: "Chapter 1".into(), level: 1, page: 7, position: Position("ch1".into()), y: None },
    ]
    .into();
    r.page_map = PageMap {
        entries: vec![
            crate::document::PageMapEntry { page: 7, label: "12".into() },
            crate::document::PageMapEntry { page: 20, label: "340".into() },
        ],
    };
    r.open_contents(&theme);
    let Overlay::Contents(contents) = &r.overlay else { unreachable!() };
    assert_eq!(contents.position(), "p. 8 / 25");
    assert_eq!(contents.row_values(), vec![Some("1"), Some("8")]);
    settings.typography.size_pt = 18.0;
    settings.page_layout.bottom.on = true;
    settings.page_numbers = Some(crate::page_layout::PageNumbers::Book);
    r.store.save_settings(&settings)?;
    let mut needs_redraw = false;
    r.on_return(&mut EventCx {
        theme: &theme,
        screen: r.screen,
        now: Instant::now(),
        toast: &mut None,
        forced: &mut vec![],
        needs_redraw: &mut needs_redraw,
        swipe: &mut None,
        battery: None,
        dark: false,
        l10n: L10n::default(),
    });
    assert!(needs_redraw);
    assert_eq!(r.settings.typography.size_pt, 18.0);
    assert!(r.settings.page_layout.bottom.on);
    assert_eq!(r.settings.page_numbers(), crate::page_layout::PageNumbers::Book);
    let Overlay::Contents(contents) = &r.overlay else { unreachable!() };
    assert_eq!(contents.position(), "p. 12 / 340");
    assert_eq!(contents.row_values(), vec![None, Some("12")]);
    assert!(r.layout.due().is_some());
    // Changing Page numbers also refreshes an open Highlights overlay on return.
    r.annotations.ready = true;
    r.annotations.collection.add(crate::annotations::Annotation {
        version: 1,
        kind: crate::annotations::Kind::Highlight,
        style: Default::default(),
        color: Default::default(),
        id: "h1".into(),
        book: "b".into(),
        fingerprint: String::new(),
        range: crate::document::TextRange { start: Position("a".into()), end: Position("b".into()) },
        quotation: "Quoted text".into(),
        created: "2026-01-01T00:00:00Z".into(),
        chapter: "Chapter 1".into(),
        note: None,
        provenance: None,
    });
    r.annotations.resolved = vec![crate::document::thread::Resolved { index: 0, page: Some(7), last: 7, offset: None }];
    test_cx(&theme, |cx| r.open_highlights(None, cx));
    let Overlay::Highlights(view) = &r.overlay else { unreachable!() };
    assert_eq!(view.row_subs(), vec![Some("Chapter 1 · p. 12")]);
    settings.page_numbers = Some(crate::page_layout::PageNumbers::Screen);
    r.store.save_settings(&settings)?;
    test_cx(&theme, |cx| r.on_return(cx));
    let Overlay::Highlights(view) = &r.overlay else { unreachable!() };
    assert_eq!(view.row_subs(), vec![Some("Chapter 1 · p. 8 (book 12)")]);
    // A relayout's Reply::Opened refreshes an open Highlights list so stale
    // page numbers switch to "Locating…" while annotations re-resolve.
    let mut opened_redraw = false;
    r.receive(
        Reply::Opened {
            columns: 1,
            contents_pending: false,
            generation: r.cache.generation,
            metadata: Metadata::default(),
            toc: Default::default(),
            page_map: r.page_map.clone(),
            pages: 20,
            current: 7,
            part: 0,
            lost: false,
            pdf: None,
            flows: vec![],
            starts: vec![],
        },
        &mut EventCx {
            theme: &theme,
            screen: r.screen,
            now: Instant::now(),
            toast: &mut None,
            forced: &mut vec![],
            needs_redraw: &mut opened_redraw,
            swipe: &mut None,
            battery: None,
            dark: false,
            l10n: L10n::default(),
        },
    );
    assert!(opened_redraw);
    let Overlay::Highlights(view) = &r.overlay else { unreachable!() };
    assert_eq!(view.row_subs(), vec![Some("Chapter 1 · Locating…")]);
    // The new refresh interval applies to the next turns.
    let start = Instant::now();
    let modes: Vec<_> =
        (0..3u32).map(|i| r.refresh.turn(false, false, false, start + i * Duration::from_secs(1))).collect();
    assert_eq!(modes, [RefreshMode::Page, RefreshMode::Page, RefreshMode::Full]);
    // And the dark interval and chapter-start flag.
    let dark: Vec<_> = [(false, 10), (false, 11), (true, 12)]
        .map(|(chapter, s)| r.refresh.turn(false, chapter, true, start + Duration::from_secs(s)))
        .into();
    assert_eq!(dark, [RefreshMode::Page, RefreshMode::Full, RefreshMode::Full]);
    let _ = std::fs::remove_dir_all(settings_path(&r).parent().unwrap());
    Ok(())
}

#[test]
fn menu_ignores_noop_outside_down_but_redraws_on_press_drag_and_close() {
    let theme = Theme::for_dpi(150);
    let (mut r, _) = test_reader("menu-noop");
    r.pages = 20;
    r.layout = LayoutState::Idle { trying: false };
    r.shown = Some(test_page(1, 5));
    r.target = 5;
    let run = |r: &mut Reader, g: Gesture| {
        let mut toast = None;
        let mut forced = Vec::new();
        let mut needs_redraw = false;
        let mut cx = EventCx {
            theme: &theme,
            screen: r.screen,
            now: Instant::now(),
            battery: None,
            toast: &mut toast,
            forced: &mut forced,
            needs_redraw: &mut needs_redraw,
            swipe: &mut None,
            dark: false,
            l10n: L10n::default(),
        };
        r.on_gesture(g, &mut cx);
        needs_redraw
    };
    test_cx(&theme, |cx| r.menu(cx));
    let Overlay::Menu(menu) = &r.overlay else { unreachable!() };
    let outside = crate::geom::Point::new(300, 400);
    let text_btn = menu.button_rects()[2].center();
    let slider_right = crate::geom::Point::new(menu.progress.rect().right() - 4, menu.progress.rect().center().y);
    // Down outside the menu changes nothing visually.
    assert!(!run(&mut r, Gesture::Down(outside)));
    assert!(!run(&mut r, Gesture::Move(outside)));
    // Pressing and cancelling a button redraws immediately.
    assert!(run(&mut r, Gesture::Down(text_btn)));
    assert!(run(&mut r, Gesture::Cancel(text_btn)));
    assert!(!run(&mut r, Gesture::Cancel(text_btn)));
    // Scrubbing the progress slider redraws as value changes.
    assert!(run(&mut r, Gesture::Down(slider_right)));
    assert!(run(&mut r, Gesture::Tap(slider_right)));
    // Tap outside closes the menu and redraws.
    assert!(!run(&mut r, Gesture::Down(outside)));
    assert!(run(&mut r, Gesture::Tap(outside)));
    assert!(matches!(r.overlay, Overlay::None));
    let _ = std::fs::remove_dir_all(settings_path(&r).parent().unwrap());
}

#[test]
fn auto_rotate_waits_for_plain_reading() {
    let (mut r, _) = test_reader("auto-turn");
    assert!(!r.can_auto_turn(), "the book is still being laid out");
    r.layout = LayoutState::Idle { trying: false };
    assert!(r.can_auto_turn());
    // An overlay would close, and a note being typed would be lost.
    r.text(&Theme::for_dpi(150));
    assert!(!r.can_auto_turn());
}

#[test]
fn holding_the_footer_band_opens_the_layout_panel() {
    use crate::geom::Point;
    use crate::page_layout::ProgressLine;
    let (mut r, _commands) = test_reader("footer-hold");
    let theme = Theme::for_dpi(150);
    r.pages = 20;
    r.layout = LayoutState::Idle { trying: false };
    let line = |progress| {
        let mut s = with_bars(false, false);
        s.page_layout.progress = progress;
        s
    };
    let selection = crate::document::Selection {
        text: "word".into(),
        range: crate::document::TextRange { start: Position("s".into()), end: Position("e".into()) },
        rects: vec![Rect::new(30, 80, 50, 20)],
        start_page: 5,
        start_visible: true,
        end_visible: true,
        start_rtl: false,
        end_rtl: false,
        context: None,
        offset: None,
    };
    // (case, settings, pdf, selected, menu open, y from the band's top, opens: fixed page?)
    let cases = [
        ("bottom bar", with_bars(false, true), false, false, false, 0, Some(false)),
        ("bottom bar, screen edge", with_bars(false, true), false, false, false, -1, Some(false)),
        ("bottom line only", line(ProgressLine::Bottom), false, false, false, 0, Some(false)),
        ("pdf", with_bars(false, true), true, false, false, 0, Some(true)),
        ("above the band", with_bars(false, true), false, false, false, -2, None),
        ("bar and line off", with_bars(false, false), false, false, false, -1, None),
        ("line at the top", line(ProgressLine::Top), false, false, false, -1, None),
        ("selection", with_bars(false, true), false, true, false, 0, None),
        ("menu open", with_bars(false, true), false, false, true, 0, None),
    ];
    for (case, settings, pdf, selected, menu, dy, opens) in cases {
        r.settings = settings;
        r.pdf = pdf.then(Default::default);
        r.selection.selected = selected.then(|| selection.clone());
        r.overlay = Overlay::None;
        place(&mut r, 5);
        let band = r.screen.h - r.page_geometry(theme.dpi).bottom;
        // -1: the screen's last row; -2: one pixel above the band.
        let y = match dy {
            -1 => r.screen.h - 1,
            -2 => band - 1,
            _ => band,
        };
        let p = Point::new(300, y);
        test_cx(&theme, |cx| {
            if menu {
                r.menu(cx);
            }
            r.on_gesture(Gesture::Down(p), cx);
            r.on_gesture(Gesture::LongPress(p), cx);
        });
        match (&r.overlay, opens) {
            (Overlay::Layout(view), Some(fixed)) => assert_eq!(view.fixed_page, fixed, "{case}"),
            (Overlay::Layout(_), None) => panic!("{case}: opened the Layout panel"),
            (_, Some(_)) => panic!("{case}: didn't open the Layout panel"),
            (_, None) => {}
        }
        if opens.is_none() {
            continue;
        }
        // The rest of the touch, slid into the panel, changes nothing there.
        let Overlay::Layout(view) = &r.overlay else { unreachable!() };
        let before = view.visual_state();
        test_cx(&theme, |cx| {
            for to in [Point::new(300, 400), Point::new(300, 200)] {
                r.on_gesture(Gesture::Move(to), cx);
            }
            r.on_gesture(Gesture::End(Point::new(300, 200)), cx);
        });
        let Overlay::Layout(view) = &r.overlay else { panic!("{case}: the panel closed") };
        assert_eq!(view.visual_state(), before, "{case}");
    }
    // A tap in the band still turns the page.
    r.settings = with_bars(false, true);
    r.pdf = None;
    r.selection.selected = None;
    r.overlay = Overlay::None;
    place(&mut r, 5);
    let edge = Point::new(500, r.screen.h - 1);
    tap_at(&mut r, &theme, edge);
    assert!(matches!(r.overlay, Overlay::None));
    assert_eq!(r.target, 6);
    remove_store("footer-hold");
}
