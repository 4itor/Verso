//! Searching the book: hits, their highlights and the way back.

use super::*;
use crate::screens::reader::search::{BarEvent, SearchEvent};

#[test]
fn search_hits_highlight_navigate_and_return_to_where_search_began() {
    use crate::document::{SearchBatch, SearchHit, SearchStatus, Selection, TextRange, thread::SearchRequest};
    use crate::geom::Point;
    let (worker, commands) = Worker::recording_stub();
    let screen = Rect::new(0, 0, 600, 800);
    let theme = Theme::for_dpi(150);
    let mut r = Reader::new(
        screen,
        150,
        Rc::new(worker),
        Store::at(std::env::temp_dir().join("verso-search-reader-unused")),
        "book".into(),
        1,
        Settings::default(),
        Vec::new(),
        Position::default(),
    );
    let page = |number: usize| {
        Arc::new(Page {
            generation: 1,
            number,
            part: 0,
            parts: 1,
            color: crate::gfx::ColorMode::Gray8,
            pixels: vec![255; 600 * 800].into(),
            position: Position(format!("page-{number}")),
            progress: 0,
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
    r.pages = 10;
    r.layout = LayoutState::Idle { trying: false };
    r.shown = Some(page(2));
    r.target = 2;
    r.cache.insert(page(2), (2, 0));
    r.cache.insert(page(3), (2, 0));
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
    // Neighbour prefetches are covered elsewhere.
    let drain = || commands.try_iter().filter(|c| !matches!(c, Command::Page { .. })).collect::<Vec<_>>();
    r.open_search(Some("  Ada "), &mut cx);
    let request = match drain().as_slice() {
        [Command::Search { request, query }] if query == "Ada" => *request,
        _ => panic!("expected one search"),
    };
    let hit = |page: usize| SearchHit {
        range: TextRange { start: Position(format!("hit-{page}")), end: Position(format!("end-{page}")) },
        page,
        before: "Paragraph. ".into(),
        matched: "Ada".into(),
        after: " watched.".into(),
        boxes: vec![],
        offset: None,
    };
    let batch =
        SearchBatch { hits: vec![hit(3), hit(7)], searched_pages: 10, pages: 10, status: SearchStatus::Finished };
    let stale = SearchRequest { id: request.id + 1, ..request };
    r.receive(Reply::Search { request: stale, result: Ok(batch.clone()) }, &mut cx);
    assert!(r.search.hits.is_empty(), "replies for other requests are ignored");
    r.receive(Reply::Search { request, result: Ok(batch) }, &mut cx);
    assert_eq!(r.search.hits.len(), 2);

    // A cached hit page shows at once, then its range is highlighted.
    r.on_search(SearchEvent::Open(0), &mut cx);
    assert!(matches!(r.overlay, Overlay::None));
    assert_eq!(r.shown.as_ref().unwrap().number, 3);
    assert_eq!(r.search.origin.as_ref().unwrap().position, Position("page-2".into()));
    let highlight = match drain().as_slice() {
        [Command::Select { request, query: SelectionQuery::Range(range) }] => {
            assert_eq!(range.start, Position("hit-3".into()));
            *request
        }
        _ => panic!("expected a highlight request"),
    };
    assert_eq!((highlight.page, highlight.id & HIGHLIGHT_ID), (3, HIGHLIGHT_ID));
    let folded = |r: &Reader| r.search_bar.as_ref().unwrap().folded();
    assert!(!folded(&r));
    // A hit under the bar leaves the bar open: only the reader folds it.
    let rects = vec![Rect::new(10, 780, 50, 15)];
    let found = Selection {
        start_page: 0,
        start_visible: true,
        end_visible: true,
        start_rtl: false,
        end_rtl: false,
        context: None,
        offset: None,
        range: TextRange { start: Position("hit-3".into()), end: Position("end-3".into()) },
        text: "Ada".into(),
        rects: rects.clone(),
    };
    r.receive(Reply::Selection { request: highlight, result: Ok(Some(found.clone())) }, &mut cx);
    assert_eq!(r.highlight.as_ref().map(|(_, r)| r.clone()), Some(rects));
    assert!(!folded(&r));
    // Opening the hit already shown settles at once: no turn stays pending.
    // Opening a hit from Results unfolds the bar.
    r.search_bar.as_mut().unwrap().set_folded(true);
    r.open_hit(0, true, &mut cx);
    assert!(!r.turn_pending);
    assert!(!folded(&r));
    drain();

    // Touches on the bar never turn pages or follow a link under it;
    // touches above it still do.
    let bar = r.search_bar.as_ref().unwrap().rect();
    let on_bar = Point::new(bar.center().x - 60, bar.center().y);
    let mut linked = (**r.shown.as_ref().unwrap()).clone();
    linked.links = vec![(0, Rect::new(on_bar.x - 20, on_bar.y - 10, 40, 20))];
    r.shown = Some(Arc::new(linked));
    r.on_gesture(Gesture::Down(on_bar), &mut cx);
    r.on_gesture(Gesture::Tap(on_bar), &mut cx);
    assert_eq!(r.shown.as_ref().unwrap().number, 3);
    assert!(r.link_pending.is_none());

    // The fold button folds the bar; the rest of the strip is the page's
    // again. With the bottom bar on, the folded bar shows in its band:
    // Show bar unfolds it, and so does a swipe up from anywhere on the
    // bottom edge, which opens no menu meanwhile. A swipe down on the bar
    // folds it too.
    assert!(r.settings.page_layout.bottom.on);
    let swipe = |r: &mut Reader, cx: &mut EventCx, dir: Direction, from: Point, to_y: i32| {
        r.on_gesture(Gesture::Down(from), cx);
        r.on_gesture(Gesture::Swipe { dir, from, to: Point::new(from.x, to_y) }, cx);
    };
    let tap = |r: &mut Reader, cx: &mut EventCx, p: Point| {
        r.on_gesture(Gesture::Down(p), cx);
        r.on_gesture(Gesture::Tap(p), cx);
    };
    let fold = r.search_bar.as_ref().unwrap().fold_button().center();
    tap(&mut r, &mut cx, fold);
    assert!(folded(&r));
    draw_reader(&mut r, &theme);
    let [_, next, show] = r.search_bar.as_ref().unwrap().folded_touch()[..] else {
        panic!("expected ‹, › and Show bar")
    };
    let beside = Point::new(bar.x + 2, bar.bottom() - 2);
    assert!(!r.search_bar.as_mut().unwrap().on_gesture(&Gesture::Down(beside)).0);
    tap(&mut r, &mut cx, show.center());
    assert!(!folded(&r));
    swipe(&mut r, &mut cx, Direction::Down, bar.center(), 799);
    assert!(folded(&r));
    swipe(&mut r, &mut cx, Direction::Up, beside, 500);
    assert!(!folded(&r));
    assert!(matches!(r.overlay, Overlay::None));
    assert_eq!(r.shown.as_ref().unwrap().number, 3);

    // An uncached hit asks the book thread to locate it; only that jump's
    // reply decides the page, not an earlier prefetch. Stepping with the
    // folded › keeps the bar folded.
    tap(&mut r, &mut cx, fold);
    tap(&mut r, &mut cx, next.center());
    let (jump, highlight) = match drain().as_slice() {
        [Command::Position { position, jump, .. }, Command::Select { request, .. }] => {
            assert_eq!(*position, Position("hit-7".into()));
            assert_eq!(request.page, 7);
            (*jump, *request)
        }
        _ => panic!("expected a jump and a highlight"),
    };
    r.receive(Reply::Page(page(4)), &mut cx);
    assert_eq!(r.shown.as_ref().unwrap().number, 3);
    // The highlight found before its page arrives waits for it; the bar
    // stays folded.
    let rects = vec![Rect::new(10, 400, 50, 15)];
    let found = Selection { rects: rects.clone(), ..found };
    r.receive(Reply::Selection { request: highlight, result: Ok(Some(found)) }, &mut cx);
    assert!(r.highlight.is_none(), "a different page drops the old highlight");
    r.receive(Reply::Jumped { jump, page: page(7) }, &mut cx);
    assert_eq!(r.shown.as_ref().unwrap().number, 7);
    assert_eq!(r.highlight.as_ref().map(|(_, r)| r.clone()), Some(rects));
    assert!(folded(&r));
    assert_eq!(r.search.current, Some(1));

    // A new query from Results drops the old hit's mark but keeps the bar
    // and the way back; until one of its hits opens, › opens the first.
    r.on_search(SearchEvent::Submit("Lovelace".into()), &mut cx);
    let request = match drain().as_slice() {
        [Command::Search { request, query }] if query == "Lovelace" => *request,
        _ => panic!("expected the new search"),
    };
    let batch =
        SearchBatch { hits: vec![hit(3), hit(7)], searched_pages: 10, pages: 10, status: SearchStatus::Finished };
    r.receive(Reply::Search { request, result: Ok(batch) }, &mut cx);
    assert!(r.highlight.is_none() && r.highlight_pending.is_none() && r.highlight_found.is_none());
    assert!(r.search_bar.is_some() && r.search.origin.is_some());
    r.on_bar(BarEvent::Next, &mut cx);
    assert_eq!(r.search.current, Some(0));
    assert!(drain().iter().any(|c| matches!(c, Command::Select { request, .. } if request.page == 3)));
    r.on_bar(BarEvent::Next, &mut cx);
    assert_eq!(r.search.current, Some(1));
    drain();

    r.on_bar(BarEvent::Return, &mut cx);
    let jump = match drain().as_slice() {
        [Command::Position { position, jump, .. }] if *position == Position("page-2".into()) => *jump,
        _ => panic!("expected a jump back to the origin"),
    };
    r.receive(Reply::Jumped { jump, page: page(2) }, &mut cx);
    assert_eq!(r.shown.as_ref().unwrap().number, 2);
    r.cache.insert(page(3), (2, 0));
    assert!(r.search.origin.is_none() && r.search_bar.is_none());
    let forward = Point::new(590, 700);
    r.on_gesture(Gesture::Down(forward), &mut cx);
    r.on_gesture(Gesture::Tap(forward), &mut cx);
    assert_eq!(r.shown.as_ref().unwrap().number, 3, "normal reading resumes");

    // The session survives; a relayout re-runs the query for its pages.
    r.open_search(None, &mut cx);
    assert_eq!(r.search.hits.len(), 2);
    assert!(drain().is_empty());
    r.overlay = Overlay::None;
    r.changed();
    // A hit stepped to during the debounce keeps the old hits and goes by
    // its text position; the search waits for the Layout.
    r.on_bar(BarEvent::Previous, &mut cx);
    assert!(drain().is_empty());
    assert_eq!((r.search.hits.len(), r.pending_position.clone()), (2, Some(Position("hit-3".into()))));
    cx.now = Instant::now() + Duration::from_secs(1);
    r.on_tick(&mut cx);
    match drain().as_slice() {
        [Command::Layout { generation: 2, .. }, Command::Search { request, query }] => {
            assert_eq!((request.generation, query.as_str()), (2, "Lovelace"));
        }
        _ => panic!("expected a relayout and a fresh search"),
    }
    // Closing the bar after a sleep interrupted the search doesn't restart it.
    r.search.cancel(&r.worker);
    drain();
    r.on_bar(BarEvent::Close, &mut cx);
    assert!(drain().is_empty());
}

#[test]
fn a_pdf_hit_opens_the_part_holding_it_and_is_marked_there_only() {
    use crate::document::{SearchHit, Selection, TextRange};
    let theme = Theme::for_dpi(150);
    let (mut r, commands) = test_reader("pdf-hit");
    let mut cx = EventCx {
        theme: &theme,
        screen: Rect::new(0, 0, 600, 800),
        now: Instant::now(),
        toast: &mut None,
        forced: &mut vec![],
        needs_redraw: &mut false,
        swipe: &mut None,
        battery: None,
        dark: false,
        l10n: L10n::default(),
    };
    let opened = Reply::Opened {
        columns: 1,
        contents_pending: false,
        generation: 1,
        metadata: Default::default(),
        toc: Default::default(),
        page_map: Default::default(),
        pages: 4,
        current: 0,
        part: 0,
        lost: false,
        pdf: Some(PdfView { view: pdf::View::Width, ..PdfView::default() }),
        flows: vec![],
        starts: vec![],
    };
    r.receive(opened, &mut cx);
    r.receive(Reply::Page(Arc::new(Page { parts: 2, ..(*test_page(1, 0)).clone() })), &mut cx);
    commands.try_iter().for_each(drop);
    // A hit at the foot of page 3, in its bottom part.
    let boxes = vec![[300.0, 740.0, 306.0, 752.0]];
    let at = pdf::position(2, 1);
    let hit = SearchHit {
        range: TextRange { start: at.clone(), end: at.clone() },
        page: 2,
        before: String::new(),
        matched: "3".into(),
        after: String::new(),
        boxes: boxes.clone(),
        offset: None,
    };
    r.search.hits = vec![hit];
    r.on_search(SearchEvent::Open(0), &mut cx);
    let sent: Vec<_> = commands.try_iter().filter(|c| !matches!(c, Command::Page { .. })).collect();
    let (jump, request) = match sent.as_slice() {
        [
            Command::Position { position, jump, .. },
            Command::Select { request, query: SelectionQuery::Boxes { at: a, boxes: b } },
        ] if *position == at && *a == at && *b == boxes => (*jump, *request),
        _ => panic!("expected a jump to the bottom part and its hit rects"),
    };
    let shown =
        |part| Arc::new(Page { part, parts: 2, position: pdf::position(2, part), ..(*test_page(1, 2)).clone() });
    let rects = vec![Rect::new(280, 700, 12, 22)];
    let found = Selection {
        range: TextRange { start: at.clone(), end: at.clone() },
        text: String::new(),
        rects: rects.clone(),
        start_page: 2,
        start_visible: true,
        end_visible: true,
        start_rtl: false,
        end_rtl: false,
        context: None,
        offset: None,
    };
    r.receive(Reply::Jumped { jump, page: shown(1) }, &mut cx);
    r.receive(Reply::Selection { request, result: Ok(Some(found)) }, &mut cx);
    assert_eq!(
        (r.shown.as_ref().map(|p| (p.number, p.part)), r.highlight.clone().map(|(_, r)| r)),
        (Some((2, 1)), Some(rects.clone()))
    );
    // Rects for another part of the page aren't drawn over this one.
    assert!(r.hit_shown(request, &at) && !r.hit_shown(request, &pdf::position(2, 0)));
    // Rects that arrive before their page is on screen wait for it.
    r.highlight = None;
    r.shown = Some(shown(0));
    r.highlight_pending = Some(request);
    let found = Selection {
        range: TextRange { start: at.clone(), end: at.clone() },
        text: String::new(),
        rects: rects.clone(),
        start_page: 2,
        start_visible: true,
        end_visible: true,
        start_rtl: false,
        end_rtl: false,
        context: None,
        offset: None,
    };
    r.receive(Reply::Selection { request, result: Ok(Some(found)) }, &mut cx);
    assert!(r.highlight.is_none() && r.highlight_found.is_some());
    r.display(shown(1), &mut cx);
    assert_eq!(r.highlight.clone().map(|(_, r)| r), Some(rects));
    assert!(r.highlight_found.is_none());
    remove_store("pdf-hit");
}
