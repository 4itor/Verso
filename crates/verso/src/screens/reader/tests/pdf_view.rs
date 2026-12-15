//! PDF views: turning through parts and changing the view.

use super::*;

fn serve_pdf(r: &mut Reader, commands: &std::sync::mpsc::Receiver<Command>, parts: &[usize], cx: &mut EventCx) {
    while let Ok(command) = commands.try_recv() {
        if let Command::Page { generation, number, part, dark, .. } = command {
            let part = part.min(parts[number] - 1);
            let mut page = (*test_page(generation, number)).clone();
            (page.part, page.parts, page.dark) = (part, parts[number], dark);
            page.position = pdf::position(number, part);
            r.receive(Reply::Page(Arc::new(page)), cx);
        }
    }
}

#[test]
fn pdf_turns_step_through_parts_then_pages_in_each_view_forward_and_back() {
    use crate::document::Document;
    let theme = Theme::for_dpi(150);
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/columns.pdf");
    for view in [pdf::View::Page, pdf::View::Width, pdf::View::Columns] {
        let view = PdfView { view, ..PdfView::default() };
        // Each page's part count in this view, from the document itself.
        let mut d =
            pdf::PdfDocument::open(&path, (600, 800), 150, &PageLayout::default(), Some(view.clone()), 0).unwrap();
        let parts: Vec<usize> = (0..d.page_count()).map(|n| d.parts(n).unwrap().len()).collect();
        assert_eq!(parts.iter().any(|&n| n > 1), view.view != pdf::View::Page, "{view:?}: {parts:?}");
        let order: Vec<(usize, usize)> =
            parts.iter().enumerate().flat_map(|(n, &count)| (0..count).map(move |k| (n, k))).collect();

        let (mut r, commands) = test_reader(&format!("pdf-turns-{:?}", view.view));
        // Only chapter starts flash.
        r.refresh = Refresh::new(0);
        let chapter = TocEntry { title: "Two".into(), level: 1, page: 1, position: pdf::position(1, 0), y: None };
        // Shows the first page (x = 0) or taps at x: what shows, and whether it flashed.
        let turn = |r: &mut Reader, x: i32| {
            let mut forced = vec![];
            let mut cx = EventCx {
                theme: &theme,
                screen: Rect::new(0, 0, 600, 800),
                now: Instant::now(),
                toast: &mut None,
                forced: &mut forced,
                needs_redraw: &mut false,
                swipe: &mut None,
                battery: None,
                dark: false,
                l10n: L10n::default(),
            };
            if x == 0 {
                let opened = Reply::Opened {
                    columns: 1,
                    contents_pending: false,
                    generation: 1,
                    metadata: Default::default(),
                    toc: vec![chapter.clone(), TocEntry { title: "Section".into(), level: 2, ..chapter.clone() }]
                        .into(),
                    page_map: Default::default(),
                    pages: parts.len(),
                    current: 0,
                    part: 0,
                    lost: false,
                    pdf: Some(view.clone()),
                    flows: vec![],
                    starts: vec![],
                };
                r.receive(opened, &mut cx);
                r.receive(Reply::Page(Arc::new(Page { parts: parts[0], ..(*test_page(1, 0)).clone() })), &mut cx);
            } else {
                let p = crate::geom::Point::new(x, 400);
                r.on_gesture(Gesture::Down(p), &mut cx);
                r.on_gesture(Gesture::Tap(p), &mut cx);
            }
            serve_pdf(r, &commands, &parts, &mut cx);
            let page = r.shown.as_ref().unwrap();
            ((page.number, page.part), forced.iter().any(|u| u.mode == RefreshMode::Full))
        };
        let (shown, flashes): (Vec<_>, Vec<_>) =
            (0..order.len()).map(|i| turn(&mut r, if i == 0 { 0 } else { 550 })).unzip();
        assert_eq!(shown, order, "{view:?} forward");
        let starts: Vec<bool> = order.iter().map(|&spot| spot == (1, 0)).collect();
        assert_eq!(flashes[1..], starts[1..], "{view:?}: a chapter flashes on its first part only");
        let shown: Vec<_> = (1..order.len()).map(|_| turn(&mut r, 50).0).collect();
        let back: Vec<_> = order.iter().rev().skip(1).copied().collect();
        assert_eq!(shown, back, "{view:?} back");
        remove_store(&format!("pdf-turns-{:?}", view.view));
    }
}

#[test]
fn a_pdf_view_change_is_saved_and_lays_out_again_at_the_same_page_with_full() {
    let theme = Theme::for_dpi(150);
    let (mut r, commands) = test_reader("pdf-view-change");
    let width = PdfView { view: pdf::View::Width, ..PdfView::default() };
    r.saved_pdf_view(Some(width.clone()));
    let opened = |generation, part, view: &PdfView| Reply::Opened {
        columns: 1,
        contents_pending: false,
        generation,
        metadata: Default::default(),
        toc: Default::default(),
        page_map: Default::default(),
        pages: 5,
        current: 2,
        part,
        lost: false,
        pdf: Some(view.clone()),
        flows: vec![],
        starts: vec![],
    };
    let page = |generation, part, parts| {
        let mut page = (*test_page(generation, 2)).clone();
        (page.part, page.parts, page.position) = (part, parts, pdf::position(2, part));
        Arc::new(page)
    };
    test_cx(&theme, |cx| {
        r.receive(opened(1, 1, &width), cx);
        r.receive(Reply::Page(page(1, 1, 3)), cx);
    });
    let _ = commands.try_iter().count();
    // Page view: View → Page, the first segment. A PDF's sheet has three
    // segments; the point is the first one's centre, from the sheet itself.
    r.page_view(&theme);
    let Overlay::PageView(sheet) = &r.overlay else { panic!("the Page view sheet opens") };
    let segment = sheet.segment_center(0);
    tap_at(&mut r, &theme, segment);
    let page_view = PdfView { view: pdf::View::Page, ..width };
    assert_eq!(r.pdf, Some(page_view.clone()));
    r.layout.debounce(Instant::now());
    test_cx(&theme, |cx| {
        r.on_tick(cx);
    });
    let sent: Vec<_> = commands.try_iter().collect();
    let [Command::Layout { generation: 2, position, pdf: Some(view), .. }, ..] = sent.as_slice() else {
        panic!("lays out again: {}", sent.len())
    };
    assert_eq!((position, view), (&pdf::position(2, 1), &page_view), "at the page shown, in the new view");
    // The book thread keeps the page; the part the view lacks is its first.
    let mut forced = vec![];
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
    r.receive(opened(2, 0, &page_view), &mut cx);
    r.receive(Reply::Page(page(2, 0, 1)), &mut cx);
    assert_eq!(r.shown.as_ref().map(|p| (p.number, p.part)), Some((2, 0)));
    assert!(forced.iter().any(|u| u.mode == RefreshMode::Full), "{forced:?}");
    r.persistence.flush().unwrap();
    assert_eq!(r.store.book("book").pdf, Some(page_view), "saved through the position FIFO");
    remove_store("pdf-view-change");
}

#[test]
fn a_pdf_contrast_change_draws_the_page_again_calmly_without_a_layout() {
    let theme = Theme::for_dpi(150);
    let (mut r, commands) = test_reader("pdf-contrast-change");
    let width = PdfView { view: pdf::View::Width, ..PdfView::default() };
    let page = |contrast| {
        let mut page = (*test_page(1, 2)).clone();
        (page.part, page.parts, page.position, page.contrast) = (1, 3, pdf::position(2, 1), contrast);
        Arc::new(page)
    };
    let opened = |generation, view: &PdfView| Reply::Opened {
        columns: 1,
        contents_pending: false,
        generation,
        metadata: Default::default(),
        toc: Default::default(),
        page_map: Default::default(),
        pages: 5,
        current: 2,
        part: 1,
        lost: false,
        pdf: Some(view.clone()),
        flows: vec![],
        starts: vec![],
    };
    test_cx(&theme, |cx| {
        r.receive(opened(1, &width), cx);
        r.receive(Reply::Page(page(0)), cx);
    });
    let _ = commands.try_iter().count();
    // A view change lays out again (above); contrast alone doesn't.
    let darker = PdfView { contrast: 2, ..width };
    r.pdf_changed(darker.clone());
    assert!(r.layout.due().is_none() && !r.layout.running(), "no layout");
    let sent: Vec<_> = commands.try_iter().collect();
    assert!(
        matches!(sent.as_slice(), [Command::Contrast(2), Command::Page { generation: 1, number: 2, part: 1, .. }]),
        "{} commands",
        sent.len()
    );
    // Like a text book's contrast: a redraw, no flash.
    let (forced, redraw) = refreshes(&theme, |cx| r.receive(Reply::Page(page(2)), cx));
    assert_eq!(r.shown.as_ref().map(|p| p.contrast), Some(2));
    assert!(forced.is_empty() && redraw);
    r.persistence.flush().unwrap();
    assert_eq!(r.store.book("book").pdf, Some(darker.clone()));
    // While a layout is under way, contrast lays out again: that layout's
    // Opened carries the view it was sent with, which would undo it.
    let uncropped = PdfView { crop: false, ..darker };
    r.pdf_changed(uncropped.clone());
    r.layout.debounce(Instant::now());
    test_cx(&theme, |cx| {
        r.on_tick(cx);
    });
    assert!(matches!(commands.try_iter().last(), Some(Command::Layout { generation: 2, .. })));
    let lighter = PdfView { contrast: 1, ..uncropped.clone() };
    r.pdf_changed(lighter.clone());
    test_cx(&theme, |cx| r.receive(opened(2, &uncropped), cx));
    assert_eq!((r.contrast(), r.pdf.as_ref()), (1, Some(&lighter)));
    assert!(!commands.try_iter().any(|c| matches!(c, Command::Contrast(_))));
    remove_store("pdf-contrast-change");
}

#[test]
fn switching_panels_reanchors_to_the_pages_first_part() {
    let theme = Theme::for_dpi(150);
    let (mut r, commands) = test_reader("pdf-panels-anchor");
    let width = PdfView { view: pdf::View::Width, ..PdfView::default() };
    let opened = |generation, part, view: &PdfView| Reply::Opened {
        columns: 1,
        contents_pending: false,
        generation,
        metadata: Default::default(),
        toc: Default::default(),
        page_map: Default::default(),
        pages: 5,
        current: 2,
        part,
        lost: false,
        pdf: Some(view.clone()),
        flows: vec![],
        starts: vec![],
    };
    let page = |generation, part, parts, panels| {
        let mut page = (*test_page(generation, 2)).clone();
        (page.part, page.parts, page.position, page.panels) = (part, parts, pdf::position(2, part), panels);
        Arc::new(page)
    };
    test_cx(&theme, |cx| {
        r.receive(opened(1, 1, &width), cx);
        r.receive(Reply::Page(page(1, 1, 3, false)), cx);
    });
    assert_eq!(r.anchor, pdf::position(2, 1));
    let _ = commands.try_iter().count();
    // Panels on, through the sheet as a reader: the page drawn in Width is
    // still on screen, but the re-layout goes to its first part, not the
    // Width part shown. (The sheet is Panels-capable only for a comic; this
    // reader's book path is unset, so open it as one.)
    r.book_path = Some("comic.cbz".into());
    r.page_view(&theme);
    let Overlay::PageView(sheet) = &r.overlay else { panic!("the Page view sheet opens") };
    let segment = sheet.segment_center(4);
    tap_at(&mut r, &theme, segment);
    r.layout.debounce(Instant::now() - std::time::Duration::from_secs(1));
    test_cx(&theme, |cx| {
        r.on_tick(cx);
    });
    let sent: Vec<_> = commands.try_iter().collect();
    assert!(
        sent.iter().any(|c| matches!(c, Command::Layout { position, pdf: Some(v), .. } if position == &pdf::position(2, 0) && v.panels)),
        "no layout at part 0 with Panels: {} commands",
        sent.len()
    );
    // The switch already put the anchor at part 0.
    assert_eq!(r.anchor, pdf::position(2, 0));
    // A Width part drawn before the switch landing late (the new layout
    // has landed in the meantime) must not pull the anchor back to its
    // part.
    r.layout = LayoutState::Idle { trying: false };
    test_cx(&theme, |cx| r.display(page(1, 2, 3, false), cx));
    assert_eq!(r.anchor, pdf::position(2, 0));
    // Panels off again: part 0 once more.
    r.pdf_changed(width.clone());
    assert_eq!(r.anchor, pdf::position(2, 0));
    // Width to Grid and back re-anchors too: a Width part is no quarter.
    r.anchor = pdf::position(2, 2);
    r.pdf_changed(PdfView { view: pdf::View::Grid, ..width.clone() });
    assert_eq!(r.anchor, pdf::position(2, 0));
    r.anchor = pdf::position(2, 2);
    r.pdf_changed(width.clone());
    assert_eq!(r.anchor, pdf::position(2, 0));
    remove_store("pdf-panels-anchor");
}

#[test]
fn a_long_press_zooms_into_the_pressed_panel_and_back_out() {
    let theme = Theme::for_dpi(150);
    let (mut r, commands) = test_reader("pdf-panel-long-press");
    r.book_path = Some("comic.cbz".into());
    let page_view = PdfView { view: pdf::View::Page, ..PdfView::default() };
    let page = |panels: bool, part_at| {
        let mut page = (*test_page(1, 2)).clone();
        (page.position, page.panels, page.part_at) = (pdf::position(2, 0), panels, part_at);
        Arc::new(page)
    };
    // The whole page drawn filling the screen, as Page view would.
    let drawn = Some((crate::geom::Point::new(0, 0), Rect::new(0, 0, 600, 800), 1.0));
    test_cx(&theme, |cx| {
        r.receive(
            Reply::Opened {
                columns: 1,
                contents_pending: false,
                generation: 1,
                metadata: Default::default(),
                toc: Default::default(),
                page_map: Default::default(),
                pages: 5,
                current: 2,
                part: 0,
                lost: false,
                pdf: Some(page_view.clone()),
                flows: vec![],
                starts: vec![],
            },
            cx,
        );
        r.receive(Reply::Page(page(false, drawn)), cx);
    });
    assert_eq!(r.shown.as_ref().map(|p| (p.number, p.part)), Some((2, 0)));
    let _ = commands.try_iter().count();
    // A long-press asks the book thread for the panel under it.
    let press = crate::geom::Point::new(300, 400);
    test_cx(&theme, |cx| {
        r.on_gesture(Gesture::Down(press), cx);
        r.on_gesture(Gesture::LongPress(press), cx);
    });
    let sent: Vec<_> = commands.try_iter().collect();
    let [Command::Panel(request)] = sent.as_slice() else { panic!("a panel query: {} commands", sent.len()) };
    assert_eq!((request.generation, request.page, request.part, request.at), (1, 2, 0, press));
    // Its lift is spent: no page turn.
    test_cx(&theme, |cx| {
        let _ = r.on_gesture(Gesture::End(press), cx);
    });
    assert_eq!(r.shown.as_ref().map(|p| (p.number, p.part)), Some((2, 0)), "the lift didn't turn");
    // The reply switches Panels on at the pressed panel.
    let request = *request;
    test_cx(&theme, |cx| r.receive(Reply::Panel { request, zoom: Some(pdf::Zoom::Panel(2)) }, cx));
    assert!(r.pdf.as_ref().is_some_and(|v| v.panels), "Panels on");
    assert_eq!(r.anchor, pdf::position(2, 2), "at the pressed panel");
    r.layout.debounce(Instant::now() - std::time::Duration::from_secs(1));
    test_cx(&theme, |cx| {
        let _ = r.on_tick(cx);
    });
    let sent: Vec<_> = commands.try_iter().collect();
    assert!(
        sent.iter().any(|c| matches!(c, Command::Layout { position, pdf: Some(v), .. } if position == &pdf::position(2, 2) && v.panels)),
        "lays out at the panel: {} commands",
        sent.len()
    );
    r.persistence.flush().unwrap();
    assert!(r.store.book("book").pdf.is_some_and(|v| v.panels), "saved");
    // A page drawn in the old mode landing after the long-press (before
    // the new layout) must not override the pressed panel with part 0.
    r.layout = LayoutState::Idle { trying: false };
    let mut stale = (*page(false, drawn)).clone();
    (stale.part, stale.parts, stale.position) = (1, 4, pdf::position(2, 1));
    test_cx(&theme, |cx| r.display(Arc::new(stale), cx));
    assert_eq!(r.anchor, pdf::position(2, 2), "a stale page kept the pressed panel");
    // A reply whose page turned meanwhile is dropped.
    r.layout = LayoutState::Idle { trying: false };
    r.panel_pending = Some(PanelRequest { generation: 1, page: 2, part: 0, at: press, id: 99 });
    r.shown = Some(page(true, Some((crate::geom::Point::new(0, 0), Rect::new(0, 0, 600, 800), 1.0))));
    if let Some(shown) = &mut r.shown {
        Arc::get_mut(shown).unwrap().part = 1;
    }
    let panels_before = r.pdf.clone();
    test_cx(&theme, |cx| {
        r.receive(
            Reply::Panel {
                request: PanelRequest { generation: 1, page: 2, part: 0, at: press, id: 99 },
                zoom: Some(pdf::Zoom::Panel(3)),
            },
            cx,
        )
    });
    assert_eq!(r.pdf, panels_before, "a stale reply is dropped");
    assert_eq!(r.anchor, pdf::position(2, 2));
    // A page without panels: a toast, and nothing changes.
    r.panel_pending = Some(PanelRequest { generation: 1, page: 2, part: 1, at: press, id: 100 });
    r.pdf = Some(page_view.clone());
    let mut toast = None;
    let mut cx = EventCx {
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
    };
    r.receive(
        Reply::Panel { request: PanelRequest { generation: 1, page: 2, part: 1, at: press, id: 100 }, zoom: None },
        &mut cx,
    );
    assert!(toast.is_some(), "off the page toasts");
    assert!(!r.pdf.as_ref().is_some_and(|v| v.panels), "Panels stays off");
    // A page without panels zooms to the pressed Grid quarter instead, and
    // the next long-press goes back to the view it came from, at part 0.
    // The reply's toast, if any.
    let toasted = |r: &mut Reader, request: PanelRequest, zoom| {
        let mut toast = None;
        let mut cx = EventCx {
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
        };
        r.panel_pending = Some(request);
        r.receive(Reply::Panel { request, zoom }, &mut cx);
        toast.is_some()
    };
    let request = PanelRequest { generation: 1, page: 2, part: 1, at: press, id: 102 };
    assert!(!toasted(&mut r, request, Some(pdf::Zoom::Quarter(3))), "no toast");
    assert_eq!(r.pdf.as_ref().map(|v| (v.view, v.panels)), Some((pdf::View::Grid, false)), "Grid");
    assert_eq!(r.anchor, pdf::position(2, 3), "at the pressed quarter");
    // Already in Grid, a page without panels toasts and stays.
    r.layout = LayoutState::Idle { trying: false };
    let request = PanelRequest { id: 103, ..request };
    assert!(toasted(&mut r, request, Some(pdf::Zoom::Quarter(0))), "no panels in Grid toasts");
    assert_eq!(r.anchor, pdf::position(2, 3));
    test_cx(&theme, |cx| {
        r.on_gesture(Gesture::Down(press), cx);
        r.on_gesture(Gesture::LongPress(press), cx);
        let _ = r.on_gesture(Gesture::End(press), cx);
    });
    assert_eq!(r.pdf.as_ref().map(|v| v.view), Some(pdf::View::Page), "back to Page");
    assert_eq!(r.anchor, pdf::position(2, 0), "back at the first part");
    assert!(r.grid_return.is_none());
    r.layout = LayoutState::Idle { trying: false };
    // A panel query whose generation moved on (a relayout started) gets no
    // reply: the relayout drops it, so `busy()` doesn't wait on it forever.
    r.panel_pending = Some(PanelRequest { generation: 1, page: 2, part: 1, at: press, id: 101 });
    r.image_pending = Some(crate::document::thread::ImageRequest { generation: 1, page: 2, image: 0, id: 101 });
    r.relayout();
    assert!(r.panel_pending.is_none() && r.image_pending.is_none(), "a relayout drops waiting queries");
    r.layout = LayoutState::Idle { trying: false };
    // A long-press in Panels goes back to the previous view at part 0.
    r.pdf = Some(PdfView { panels: true, ..page_view.clone() });
    r.anchor = pdf::position(2, 3);
    test_cx(&theme, |cx| {
        r.on_gesture(Gesture::Down(press), cx);
        r.on_gesture(Gesture::LongPress(press), cx);
    });
    assert!(!r.pdf.as_ref().is_some_and(|v| v.panels), "Panels off");
    assert_eq!(r.anchor, pdf::position(2, 0), "back at the first part");
    test_cx(&theme, |cx| {
        let _ = r.on_gesture(Gesture::End(press), cx);
    });
    assert_eq!(r.shown.as_ref().map(|p| (p.number, p.part)), Some((2, 1)), "the lift didn't turn");
    // With the reading mark on, a long-press in the side margin strip of
    // a comic zooms into its panel (Panels off here, so a panel query goes
    // out) instead of placing a reading-mark dot; the strip overlaps the
    // art.
    r.settings.reading_mark = true;
    r.layout = LayoutState::Idle { trying: false };
    r.shown = Some(page(false, drawn));
    r.cache.generation = r.shown.as_ref().unwrap().generation;
    let _ = commands.try_iter().count();
    let margin = crate::geom::Point::new(20, 400);
    test_cx(&theme, |cx| {
        r.on_gesture(Gesture::Down(margin), cx);
        r.on_gesture(Gesture::LongPress(margin), cx);
    });
    let sent: Vec<_> = commands.try_iter().collect();
    assert!(
        sent.iter().any(|c| matches!(c, Command::Panel(request) if request.at == margin)),
        "a panel query from the margin: {} commands",
        sent.len()
    );
    assert!(r.reading_mark.mark.is_none(), "no dot from a comic margin long-press");
    test_cx(&theme, |cx| {
        let _ = r.on_gesture(Gesture::End(margin), cx);
    });
    remove_store("pdf-panel-long-press");
}

#[test]
fn a_panel_step_within_a_page_does_not_flash_but_a_new_page_does() {
    let theme = Theme::for_dpi(150);
    let (mut r, _commands) = test_reader("pdf-panels-refresh");
    r.book_path = Some("comic.cbz".into());
    r.refresh = Refresh::new(0);
    let panels = PdfView { panels: true, ..PdfView::default() };
    let page = |number, part, parts| {
        let mut page = (*test_page(1, number)).clone();
        (page.part, page.parts, page.position, page.images, page.panels) =
            (part, parts, pdf::position(number, part), true, true);
        Arc::new(page)
    };
    let state = |r: &mut Reader, number, part, parts| {
        r.target = number;
        r.shown = Some(page(number, part, parts));
    };
    // Shown at page 2's first panel, the opening layout landed.
    state(&mut r, 2, 0, 4);
    r.layout.landed(true);
    r.pdf = Some(panels.clone());
    // A step to the next panel of the same page: no flash at all.
    r.turn_pending = true;
    let (forced, _) = refreshes(&theme, |cx| r.display(page(2, 1, 4), cx));
    assert!(forced.iter().all(|u| u.mode < RefreshMode::Clean), "within-page panel step flashed: {forced:?}");
    assert_eq!(r.shown.as_ref().map(|p| (p.number, p.part)), Some((2, 1)));
    // Onto the next page's first panel: the comic Clean flash.
    r.turn_pending = true;
    let (forced, _) = refreshes(&theme, |cx| r.display(page(3, 0, 3), cx));
    assert_eq!(
        forced.iter().map(|u| u.mode).collect::<Vec<_>>(),
        [RefreshMode::Clean],
        "a new page flashes Clean: {forced:?}"
    );
    // Back within the page: calm again.
    r.turn_pending = true;
    let (forced, _) = refreshes(&theme, |cx| r.display(page(3, 1, 3), cx));
    assert!(forced.iter().all(|u| u.mode < RefreshMode::Clean), "back within the page flashed: {forced:?}");
    // Without Panels, an image page's parts flash as before.
    r.pdf = Some(PdfView::default());
    r.turn_pending = true;
    let (forced, _) = refreshes(&theme, |cx| {
        let _ = cx;
        r.display(page(3, 2, 3), cx)
    });
    assert!(forced.iter().any(|u| u.mode == RefreshMode::Clean), "Panels off: the image flash is back: {forced:?}");
    // `panels` saved on a PDF acts as off: its image parts flash as before.
    r.book_path = Some("book.pdf".into());
    r.pdf = Some(panels.clone());
    r.turn_pending = true;
    let mut pdf_page = (*page(3, 1, 3)).clone();
    pdf_page.panels = false;
    let (forced, _) = refreshes(&theme, |cx| r.display(Arc::new(pdf_page), cx));
    assert!(forced.iter().any(|u| u.mode == RefreshMode::Clean), "a PDF's parts flash: {forced:?}");
    remove_store("pdf-panels-refresh");
}

#[test]
fn a_comics_direction_switch_wins_over_comic_info_both_ways_and_reanchors() {
    use crate::library::PageProgression;
    let (mut r, _commands) = test_reader("pdf-direction");
    r.book_path = Some("comic.cbz".into());
    r.pdf = Some(PdfView::default());
    r.target = 2;
    // ComicInfo RTL: the book reads RTL.
    r.comic_progression = Some(PageProgression::Rtl);
    assert!(r.is_rtl());
    // The switch's explicit LTR wins.
    r.anchor = pdf::position(2, 3);
    r.pdf_changed(PdfView { direction: Some(PageProgression::Ltr), ..PdfView::default() });
    assert!(!r.is_rtl());
    assert_eq!(r.anchor, pdf::position(2, 0), "a direction change re-anchors to part 0");
    // And its explicit RTL wins over ComicInfo's absence.
    r.comic_progression = None;
    r.pdf_changed(PdfView { direction: Some(PageProgression::Rtl), ..PdfView::default() });
    assert!(r.is_rtl());
    // With the flip setting off, `is_rtl` is off (the document still orders
    // panels and columns RTL; see the pdf test).
    r.settings.rtl_page_turns = false;
    assert!(!r.is_rtl());
    remove_store("pdf-direction");
}
