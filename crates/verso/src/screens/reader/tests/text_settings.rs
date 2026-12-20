//! Text settings: the Page layout screen, the font picker and the Text
//! sheet.

use super::*;
use crate::screens::reader::draw::bar_data;

#[test]
fn text_settings_errors_survive_rendering_and_retry_without_overwriting_other_settings() -> anyhow::Result<()> {
    let (mut r, _commands) = test_reader("text-settings-retry");
    let root = r.store.dictionary_preferences().parent().unwrap().to_owned();
    let path = root.join("settings.json");
    std::fs::create_dir_all(&path)?; // Atomic file replacement must fail.
    r.layout = LayoutState::Idle { trying: false };
    r.settings.typography.size_pt += 2.0;
    r.changed();
    assert!(r.settings_save_pending);
    test_cx(&Theme::for_dpi(150), |cx| {
        cx.now += Duration::from_secs(1);
        r.on_tick(cx);
        r.receive(
            Reply::Opened {
                columns: 1,
                contents_pending: false,
                generation: 2,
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
        r.receive(Reply::Page(test_page(2, 0)), cx);
        assert!(r.settings_save_pending, "page display cannot acknowledge a failed settings save");
    });
    assert!(r.on_quit().is_err(), "lifecycle save retries and reports a continuing failure");
    std::fs::remove_dir(&path)?;
    let settings =
        Settings { orientation: crate::platform::Orientation::Landscape, developer: true, ..Default::default() };
    r.store.save_settings(&settings)?;
    r.on_quit()?;
    assert!(!r.settings_save_pending);
    let saved = r.store.settings();
    assert_eq!(saved.typography.size_pt, r.settings.typography.size_pt);
    assert!(!saved.page_layout.bottom.on);
    assert_eq!(saved.orientation, settings.orientation);
    assert!(saved.developer);
    drop(r);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

/// Opens the Page layout screen from the Reader Menu's Layout button.
fn open_layout(r: &mut Reader, theme: &Theme) {
    test_cx(theme, |cx| {
        r.menu(cx);
        let Overlay::Menu(menu) = &r.overlay else { unreachable!() };
        let layout = menu.button_rects().last().unwrap().center();
        r.on_gesture(Gesture::Down(layout), cx);
        r.on_gesture(Gesture::Tap(layout), cx);
    });
    assert!(matches!(r.overlay, Overlay::Layout(_)));
}

fn edit_layout(r: &mut Reader, f: impl FnOnce(&mut PageLayout)) {
    let Overlay::Layout(view) = &mut r.overlay else { panic!("layout screen is not open") };
    f(&mut view.layout);
}

/// Taps the back arrow, then lets any debounced layout start.
fn leave_layout_screen(r: &mut Reader, theme: &Theme) {
    let back = crate::geom::Point::new(theme.margin + theme.target / 2 - theme.mm(2.0), theme.top_bar / 2);
    test_cx(theme, |cx| {
        r.on_gesture(Gesture::Down(back), cx);
        r.on_gesture(Gesture::Tap(back), cx);
        assert!(matches!(r.overlay, Overlay::None), "back returns to reading");
        cx.now += Duration::from_secs(1);
        r.on_tick(cx);
    });
}

fn layouts(commands: &std::sync::mpsc::Receiver<Command>) -> Vec<PageLayout> {
    commands
        .try_iter()
        .filter_map(|c| match c {
            Command::Layout { page, .. } => Some(page),
            _ => None,
        })
        .collect()
}

#[test]
fn fixed_layout_bars_survive_book_edits_and_reopening() -> anyhow::Result<()> {
    let (mut r, _commands) = test_reader("comic-bars");
    let theme = Theme::for_dpi(150);
    r.store.save_settings(&with_bars(true, true))?;
    r.book_path = Some("first.cbz".into());
    r.pdf = Some(PdfView::default());
    r.layout = LayoutState::Idle { trying: false };
    r.settings = r.store.settings();
    open_layout(&mut r, &theme);
    edit_layout(&mut r, |l| {
        l.top.on = false;
        l.bottom.on = false;
        l.progress = crate::page_layout::ProgressLine::Off;
        l.top.slots[0] = None;
    });
    leave_layout_screen(&mut r, &theme);
    let bare = with_bars(false, false);
    assert_eq!(r.settings.page_layout.bottom, bare.page_layout.bottom);
    assert_eq!(r.store.settings().page_layout, with_bars(true, true).page_layout);
    r.store.update_settings(|s| s.page_layout.top.on = false)?;
    let saved = Store::at(settings_path(&r).parent().unwrap().to_owned()).settings();
    r.sync_settings(&saved);
    let comic = saved.layout_for(std::path::Path::new("next.cbt"));
    assert_eq!(comic, &r.settings.page_layout);
    assert!(!comic.top.on && !comic.bottom.on && comic.top.slots[0].is_none());
    assert_eq!(comic.progress, crate::page_layout::ProgressLine::Off);
    assert_eq!(saved.layout_for(std::path::Path::new("book.pdf")), comic);
    for path in ["book.epub", "book.fb2"] {
        assert_eq!(saved.layout_for(std::path::Path::new(path)), &PageLayout::default());
    }
    Ok(())
}

#[test]
fn leaving_page_layout_relays_out_once_only_when_the_text_moves() {
    let (mut r, commands) = test_reader("page-layout-leave");
    let _ = std::fs::remove_file(settings_path(&r));
    let theme = Theme::for_dpi(150);
    r.layout = LayoutState::Idle { trying: false };
    r.pages = 20;
    r.shown = Some(test_page(1, 3));
    // No changes: nothing to lay out or save.
    open_layout(&mut r, &theme);
    leave_layout_screen(&mut r, &theme);
    assert!(layouts(&commands).is_empty());
    assert_eq!(r.cache.generation, 1);
    assert!(!settings_path(&r).exists(), "an unchanged layout is not saved");
    // Slots and chapter marks only redraw, but are saved.
    open_layout(&mut r, &theme);
    edit_layout(&mut r, |l| {
        l.bottom.slots[1] = Some(crate::page_layout::BarItem::Battery);
        l.chapter_marks = false;
    });
    leave_layout_screen(&mut r, &theme);
    assert!(layouts(&commands).is_empty(), "slot picks keep the layout");
    assert_eq!(r.cache.generation, 1);
    assert!(r.layout.due().is_none() && !r.settings_save_pending);
    let saved = r.store.settings().page_layout;
    assert_eq!(saved.bottom.slots[1], Some(crate::page_layout::BarItem::Battery));
    assert_eq!(saved, r.settings.page_layout);
    // Several margin and bar changes in one visit: one layout, on leaving.
    open_layout(&mut r, &theme);
    edit_layout(&mut r, |l| {
        l.margins.sides += 2;
        l.margins.top = 9;
        l.top.on = true;
    });
    test_cx(&theme, |cx| {
        cx.now += Duration::from_secs(1);
        r.on_tick(cx);
    });
    assert!(layouts(&commands).is_empty(), "nothing is laid out while the screen is open");
    leave_layout_screen(&mut r, &theme);
    let sent = layouts(&commands);
    assert_eq!(sent.len(), 1);
    assert_eq!((sent[0].margins.sides, sent[0].margins.top, sent[0].top.on), (5, 9, true));
    assert_eq!(r.cache.generation, 2);
    assert_eq!(r.store.settings().page_layout, sent[0]);
    let _ = std::fs::remove_dir_all(settings_path(&r).parent().unwrap());
}

#[test]
fn flipping_two_pages_relays_out_only_where_the_decision_flips() {
    let (mut r, commands) = test_reader("two-pages-flip");
    let _ = std::fs::remove_file(settings_path(&r));
    let theme = Theme::for_dpi(150);
    r.layout = LayoutState::Idle { trying: false };
    r.pages = 20;
    r.shown = Some(test_page(1, 3));
    // Portrait (the test reader's 600x800): turning two pages on saves
    // the switch but lays out nothing, because the decision stays off.
    open_layout(&mut r, &theme);
    edit_layout(&mut r, |l| l.two_pages = true);
    leave_layout_screen(&mut r, &theme);
    assert!(layouts(&commands).is_empty(), "no relayout in portrait");
    assert_eq!(r.cache.generation, 1);
    assert!(r.store.settings().page_layout.two_pages, "the switch is saved");
    // Landscape: both flips change the decision, so each relayouts once.
    r.screen = Rect::new(0, 0, 1200, 800);
    open_layout(&mut r, &theme);
    edit_layout(&mut r, |l| l.two_pages = false);
    leave_layout_screen(&mut r, &theme);
    let sent = layouts(&commands);
    assert_eq!(sent.len(), 1, "turning it off in landscape relayouts");
    assert!(!sent[0].two_pages);
    assert_eq!(r.cache.generation, 2);
    open_layout(&mut r, &theme);
    edit_layout(&mut r, |l| l.two_pages = true);
    leave_layout_screen(&mut r, &theme);
    let sent = layouts(&commands);
    assert_eq!(sent.len(), 1, "turning it on in landscape relayouts");
    assert!(sent[0].two_pages);
    assert_eq!(r.cache.generation, 3);
    let _ = std::fs::remove_dir_all(settings_path(&r).parent().unwrap());
}

#[test]
fn page_layout_save_failures_stay_pending_and_retry() -> anyhow::Result<()> {
    let (mut r, commands) = test_reader("page-layout-retry");
    let theme = Theme::for_dpi(150);
    let path = settings_path(&r);
    std::fs::create_dir_all(&path)?; // Atomic file replacement must fail.
    r.layout = LayoutState::Idle { trying: false };
    r.shown = Some(test_page(1, 3));
    r.save_pending = true;
    r.after_present();
    open_layout(&mut r, &theme);
    edit_layout(&mut r, |l| l.top.slots = [None, Some(crate::page_layout::BarItem::Author), None]);
    leave_layout_screen(&mut r, &theme);
    assert!(r.settings_save_pending, "a failed save stays pending");
    assert!(layouts(&commands).is_empty());
    assert!(r.on_quit().is_err(), "exit retries and reports a continuing failure");
    assert_eq!(r.store.book(&r.id).page, 3, "the place is saved all the same");
    std::fs::remove_dir(&path)?;
    // Sleep with the screen open keeps its edits and retries the save.
    open_layout(&mut r, &theme);
    edit_layout(&mut r, |l| l.margins.bottom = 12);
    r.on_sleep();
    assert!(matches!(r.overlay, Overlay::None));
    assert!(!r.settings_save_pending);
    let saved = r.store.settings().page_layout;
    assert_eq!(saved.top.slots[1], Some(crate::page_layout::BarItem::Author));
    assert_eq!(saved.margins.bottom, 12);
    assert!(r.layout.due().is_some(), "the margin change lays out once, after wake");
    // So does closing the book.
    open_layout(&mut r, &theme);
    edit_layout(&mut r, |l| l.margins.bottom = 14);
    r.close()?;
    assert_eq!(r.store.settings().page_layout.margins.bottom, 14);
    std::fs::remove_dir_all(path.parent().unwrap())?;
    Ok(())
}

#[test]
fn font_picker_back_returns_to_text_sheet_and_close_returns_to_book() {
    let (mut r, _) = test_reader("font-picker-routing");
    let theme = Theme::for_dpi(300);
    r.screen = Rect::new(0, 0, 1272, 1696);
    r.fonts = vec![
        crate::document::FontFace { name: "Bookerly".into(), file: None },
        crate::document::FontFace { name: "Literata".into(), file: None },
    ];
    let tap = |r: &mut Reader, p: crate::geom::Point| {
        test_cx(&theme, |cx| {
            r.on_gesture(Gesture::Down(p), cx);
            r.on_gesture(Gesture::Tap(p), cx);
        });
    };

    // Open TextSheet → FontList, then tap `← Font` → returns to TextSheet.
    r.text(&theme);
    let font_p = match &r.overlay {
        Overlay::Text(sheet) => sheet.font_rect().center(),
        _ => panic!("expected TextSheet"),
    };
    tap(&mut r, font_p);
    let back_p = match &r.overlay {
        Overlay::Fonts(list) => list.back_rect().center(),
        _ => panic!("expected FontList"),
    };
    tap(&mut r, back_p);
    assert!(matches!(r.overlay, Overlay::Text(_)), "`← Font` returns to TextSheet");

    // Re-open FontList and tap `×` → closes straight to the book.
    tap(&mut r, font_p);
    let close_p = match &r.overlay {
        Overlay::Fonts(list) => list.close_rect().center(),
        _ => panic!("expected FontList"),
    };
    tap(&mut r, close_p);
    assert!(matches!(r.overlay, Overlay::None), "`×` closes straight to the book");

    // Re-open FontList and pick a font → updates typography and returns to TextSheet.
    r.text(&theme);
    tap(&mut r, font_p);
    let pick_p = match &r.overlay {
        Overlay::Fonts(list) => list.row_rect(0).center(),
        _ => panic!("expected FontList"),
    };
    tap(&mut r, pick_p);
    assert_eq!(r.settings.typography.font, "Bookerly");
    assert!(matches!(r.overlay, Overlay::Text(_)), "picking a font returns to TextSheet");

    let _ = std::fs::remove_dir_all(settings_path(&r).parent().unwrap());
}

/// A reader on page 5 of 20 with the Text sheet open.
fn text_sheet_reader(name: &str, theme: &Theme) -> (Reader, std::sync::mpsc::Receiver<Command>) {
    remove_store(name);
    let (mut r, commands) = test_reader(name);
    r.pages = 20;
    r.layout = LayoutState::Idle { trying: false };
    r.opening_notice_at = None;
    place(&mut r, 5);
    r.anchor = Position("page-5".into());
    r.text(theme);
    (r, commands)
}

/// Taps a Text sheet control (or, closed, the page) at `pick`'s point.
fn tap_sheet(r: &mut Reader, theme: &Theme, pick: impl FnOnce(&TextSheet) -> Rect) {
    let p = match &r.overlay {
        Overlay::Text(sheet) => pick(sheet).center(),
        _ => panic!("expected the Text sheet"),
    };
    tap_at(r, theme, p);
}

/// Steps the size up and lets the debounce pass: the layout it sent.
fn step_size(r: &mut Reader, theme: &Theme, commands: &std::sync::mpsc::Receiver<Command>) -> Command {
    tap_sheet(r, theme, |s| s.stepper_parts("Size").2);
    at(Instant::now() + Duration::from_secs(1), theme, |cx| {
        r.on_tick(cx);
    });
    commands.try_iter().filter(|c| matches!(c, Command::Layout { .. })).last().expect("a layout")
}

#[test]
fn text_sheet_previews_keep_the_anchor_refresh_calmly_and_save_nothing() {
    use crate::sync::service::tests::setup_with;
    use crate::sync::{Config, Direction};
    let theme = Theme::for_dpi(150);
    let (mut r, commands) = text_sheet_reader("text-previews", &theme);
    let t = setup_with(Some(Direction::Automatic), Box::new(|_, _, _| Ok(None)));
    Arc::make_mut(r.shown.as_mut().unwrap()).offset = Some(7_250);
    test_cx(&theme, |cx| {
        r.receive(Reply::TextMap { generation: 1, map: Arc::new(TextMap { length: 40_000, ..Default::default() }) }, cx)
    });
    // Present the newly available Home details before starting a preview.
    r.after_present();
    let ui = |r: &Reader| vec![crate::platform::Update { rect: r.screen, mode: RefreshMode::Ui }];
    for generation in [2, 3] {
        let layout = step_size(&mut r, &theme, &commands);
        assert!(
            matches!(&layout, Command::Layout { generation: g, preview: true, position, .. }
                if *g == generation && position.0 == "page-5"),
            "each step previews at the pinned anchor"
        );
        // The preview lands earlier in the book than the anchor's page.
        let preview = Page { progress: 1234, offset: Some(6_900), ..(*test_page(generation, 3)).clone() };
        let (forced, _) = refreshes(&theme, |cx| r.receive(Reply::Preview(Arc::new(preview)), cx));
        assert_eq!(forced, ui(&r));
        assert_eq!(r.shown.as_ref().unwrap().number, 3);
        assert_eq!(r.anchor, Position("page-5".into()));
        assert!(r.bars.pages_stale && !r.save_pending);
        assert_eq!((r.pages, r.target), (20, 5));
        // The bars place the chapter by the anchor's page, not the preview's.
        let bars = bar_data(
            &r.toc,
            &r.metadata,
            &r.page_map,
            r.shown.as_deref(),
            r.target,
            r.pages,
            &r.bars,
            r.stable_pages(),
            crate::i18n::L10n::english(),
        );
        assert_eq!((bars.page, bars.progress), (5, 1234));
        assert_eq!(bars.offset, Some(6_900));
        assert_eq!(bars.text(crate::page_layout::BarItem::BookPage).unwrap().tail, "5 / 23");
        assert!(commands.try_recv().is_err(), "nothing is read ahead from a preview");
    }
    // A latch set over a preview (a TextMap with hidden ranges) waits for
    // the full layout: the preview's page number is no place to save.
    r.save_pending = true;
    r.after_present();
    assert!(r.save_pending, "nothing saved from a preview");
    // Nor is a preview page sent as a Reading push, however long since the
    // last one: the full layout's page goes out instead (checked below,
    // where the layout lands).
    {
        let now = Instant::now();
        r.settings.progress_sync = Config { on: true, send_every: 1, ..t.config.lock().unwrap().clone() };
        r.store = r.store.clone().with_sync(t.service.clone());
        let saved = BookState::default();
        r.start_sync(&t.book.path.clone(), &saved);
        // The open's pull goes with the first presented page, preview or
        // not; let it run. A full page then starts the Reading interval,
        // so it has elapsed by the preview below.
        r.sync_presented(now);
        t.service.wait_idle();
        assert_eq!(t.fake.requests(), ["GET a.epub"], "the open pull, no push");
        let preview_page = r.shown.clone().expect("the preview on screen");
        r.bars.pages_stale = false;
        r.shown = Some(test_page(3, 4));
        r.sync_presented(now);
        r.bars.pages_stale = true;
        r.shown = Some(Arc::new(Page { position: Position("page-2".into()), ..(*preview_page).clone() }));
        r.sync_presented(now + Duration::from_secs(60));
        t.service.wait_idle();
        assert_eq!(t.fake.requests(), ["GET a.epub"], "no push from a preview page");
        r.shown = Some(preview_page);
        // Sync off again for the rest of the test, as it was.
        r.settings.progress_sync.on = false;
        r.sync = Default::default();
    }
    // A preview of an older layout is dropped.
    refreshes(&theme, |cx| r.receive(Reply::Preview(test_page(2, 9)), cx));
    assert_eq!(r.shown.as_ref().unwrap().number, 3);
    // "Laying out…" waits 400 ms over the sheet.
    let sent = Instant::now();
    step_size(&mut r, &theme, &commands);
    let at_tick = |r: &mut Reader, ms: u64| {
        at(sent + Duration::from_millis(1000 + ms), &theme, |cx| {
            r.on_tick(cx);
        })
    };
    at_tick(&mut r, 300);
    assert!(!r.layout_notice());
    at_tick(&mut r, 600);
    assert!(r.layout_notice());
    // A book that can't preview lays out in full, still calmly, still anchored.
    let opened = Reply::Opened {
        columns: 1,
        contents_pending: false,
        generation: 4,
        metadata: Metadata::default(),
        toc: Default::default(),
        page_map: Default::default(),
        pages: 30,
        current: 4,
        part: 0,
        pdf: None,
        lost: false,
        flows: vec![],
        starts: vec![],
    };
    let (forced, _) = refreshes(&theme, |cx| {
        r.receive(opened, cx);
        let mut page = test_page(4, 4);
        Arc::make_mut(&mut page).offset = Some(6_900);
        r.receive(Reply::Page(page), cx);
    });
    assert_eq!(forced, ui(&r));
    assert!(!r.layout_notice() && !r.bars.pages_stale);
    assert_eq!(r.anchor, Position("page-5".into()));
    r.after_present();
    assert!(!r.save_pending, "the full layout's page saves");
    // And it is sent: the Reading push the preview held back fires now.
    {
        let now = Instant::now();
        r.settings.progress_sync.on = true;
        r.settings.progress_sync.send_every = 1;
        let saved = BookState::default();
        r.start_sync(&t.book.path.clone(), &saved);
        r.sync_presented(now);
        t.service.wait_idle();
        assert_eq!(t.fake.requests(), ["GET a.epub", "GET a.epub"], "the open pull again");
        r.shown = Some(test_page(4, 6));
        r.sync_presented(now + Duration::from_secs(60));
        t.service.wait_idle();
        assert!(
            t.fake.requests().iter().any(|q| q.starts_with("PUT")),
            "the full layout's page is sent: {:?}",
            t.fake.requests()
        );
        r.shown = Some(test_page(4, 4));
        r.sync = Default::default();
        r.settings.progress_sync.on = false;
    }
    // That layout is final: closing sends nothing.
    tap_sheet(&mut r, &theme, |s| s.close_rect());
    assert!(matches!(r.overlay, Overlay::None));
    assert!(commands.try_iter().all(|c| !matches!(c, Command::Layout { .. })));
    assert_eq!(r.shown_offset(), Some(7_250), "the full layout keeps the label");
    let mut next = test_page(4, 5);
    Arc::make_mut(&mut next).offset = Some(9_100);
    r.target = 5;
    test_cx(&theme, |cx| r.display(next, cx));
    assert_eq!(r.shown_offset(), Some(9_100), "navigation releases the label");
    remove_store("text-previews");
}

#[test]
fn closing_the_text_sheet_lays_out_in_full_at_once_and_quietly() {
    let theme = Theme::for_dpi(150);
    // Without changes, closing sends nothing.
    let (mut r, commands) = text_sheet_reader("text-close", &theme);
    tap_sheet(&mut r, &theme, |s| s.close_rect());
    assert!(matches!(r.overlay, Overlay::None) && !matches!(r.layout, LayoutState::Finalizing { .. }));
    assert!(commands.try_recv().is_err());
    let images = |mut page: Page| {
        page.images = true;
        page.pixels = vec![0; 600 * 800].into();
        page
    };
    let darker = |mut page: Page| {
        page.pixels = vec![0; 600 * 800].into();
        page
    };
    type Final = fn(Page) -> Page;
    let cases: [(Final, Option<RefreshMode>); 3] =
        [(|p| p, None), (darker, Some(RefreshMode::Ui)), (images, Some(RefreshMode::Clean))];
    for (k, (finish, mode)) in cases.into_iter().enumerate() {
        let generation = 2 * k as u64;
        r.text(&theme);
        step_size(&mut r, &theme, &commands);
        refreshes(&theme, |cx| r.receive(Reply::Preview(test_page(generation + 2, 5)), cx));
        // Closing dismisses the sheet now and asks for the full layout.
        tap_sheet(&mut r, &theme, |s| s.close_rect());
        assert!(matches!(r.overlay, Overlay::None));
        assert!(matches!(commands.try_recv(), Ok(Command::Layout { generation: g, preview: false, position, .. })
            if g == generation + 3 && position.0 == "page-5"));
        assert!(
            matches!(r.layout, LayoutState::Finalizing { .. }) && !r.layout_notice(),
            "the full layout runs quietly"
        );
        // A page turn waits for it, with "Laying out…".
        tap_at(&mut r, &theme, crate::geom::Point::new(550, 400));
        assert_eq!(r.layout.pending_step(), Some(1));
        assert!(r.layout_notice());
        assert!(commands.try_recv().is_err());
        let opened = Reply::Opened {
            columns: 1,
            contents_pending: false,
            generation: generation + 3,
            metadata: Metadata::default(),
            toc: Default::default(),
            page_map: Default::default(),
            pages: 30,
            current: 5,
            part: 0,
            pdf: None,
            lost: false,
            flows: vec![],
            starts: vec![],
        };
        let (forced, redraw) = refreshes(&theme, |cx| {
            r.receive(opened, cx);
            r.receive(Reply::Page(Arc::new(finish((*test_page(generation + 3, 5)).clone()))), cx);
        });
        let expected: Vec<_> = mode.map(|mode| crate::platform::Update { rect: r.screen, mode }).into_iter().collect();
        assert_eq!(forced, expected, "case {k}");
        assert!(redraw && !matches!(r.layout, LayoutState::Finalizing { .. }) && !r.bars.pages_stale);
        // The queued turn goes on to the next page of the new layout.
        assert_eq!((r.pages, r.target, r.layout.pending_step()), (30, 6, None));
        assert!(commands.try_iter().any(|c| matches!(c, Command::Page { generation: g, number: 6, .. }
            if g == generation + 3)));
        refreshes(&theme, |cx| r.receive(Reply::Page(test_page(generation + 3, 6)), cx));
        assert_eq!(r.shown.as_ref().unwrap().number, 6);
        place(&mut r, 5);
        r.anchor = Position("page-5".into());
    }
    remove_store("text-close");
}

#[test]
fn sleep_over_the_text_sheet_lays_out_tried_settings_without_waiting() {
    let theme = Theme::for_dpi(150);
    let (mut r, commands) = text_sheet_reader("text-sleep", &theme);
    // A step still in its debounce.
    tap_sheet(&mut r, &theme, |s| s.stepper_parts("Size").2);
    assert!(r.layout.due().is_some());
    r.on_sleep();
    assert!(matches!(r.overlay, Overlay::None));
    assert!(r.layout.due().is_none() && matches!(r.layout, LayoutState::Finalizing { .. }));
    assert!(commands.try_iter().any(|c| matches!(c, Command::Layout { preview: false, .. })));
    remove_store("text-sleep");
}
