//! Book thread tests: pixel pool, prepared highlights and marks, layout
//! coalescing and PDF parts.

use super::pool::POOL_MAX_BUFFERS;
use super::*;

#[test]
fn shutdown_before_start_skips_font_discovery() {
    let mut worker = Worker::spawn(
        || panic!("resolved device paths before startup"),
        300,
        ColorMode::Gray8,
        Waker::new(|| {}),
        None,
    );
    worker.send(Command::Shutdown);
    worker.join.take().unwrap().join().unwrap();
}

#[test]
fn prepared_highlights_preserve_cached_pixels_and_cap_patch_memory() {
    let mut source = vec![255; 400];
    source[6 * 20 + 6] = 0;
    let original = source.clone();
    let fill = (Style::Highlight, MarkColor::Yellow);
    let rects = [Rect::new(0, 0, 10, 10), Rect::new(5, 5, 10, 10)].map(|r| (fill, r, None));
    let patches = Paint::prepare(rects.into_iter(), &source, (20, 20), ColorMode::Gray8, false);
    let mut canvas = crate::gfx::Canvas::new(20, 20);
    canvas.set_gray(&source);
    for p in patches {
        assert!(!p.pixels.is_empty());
        canvas.blit_gray(p.rect, &p.pixels, p.rect.w as usize);
    }
    assert_eq!(source, original);
    for y in 0..20 {
        for x in 0..20 {
            let inside = x < 10 && y < 10 || (5..15).contains(&x) && (5..15).contains(&y);
            assert_eq!(
                canvas.gray_data()[y * 20 + x],
                if inside { source[y * 20 + x].min(210) } else { source[y * 20 + x] }
            );
        }
    }
    let dark_patches = Paint::prepare(rects.into_iter(), &source, (20, 20), ColorMode::Gray8, true);
    assert_eq!(dark_patches[0].pixels[0], highlight_gray(true));
    let dense = [(fill, Rect::new(0, 0, 1000, 1000), None)].into_iter();
    let dense = Paint::prepare(dense, &vec![255; 1_000_000], (1000, 1000), ColorMode::Gray8, false);
    assert!(dense[0].pixels.is_empty(), "dense ranges don't retain a second page buffer");
}
#[test]
fn marks_merge_only_with_their_own_style_and_colour() {
    let yellow = (Style::Highlight, MarkColor::Yellow);
    let underline = (Style::Underline, MarkColor::Yellow);
    let blue = (Style::Highlight, MarkColor::Blue);
    let text = Some(TextLine { baseline: 7, x_height: 4, underline: 1 });
    let rects = [
        (yellow, Rect::new(0, 0, 10, 10), text),
        (underline, Rect::new(10, 0, 10, 10), text),
        (blue, Rect::new(20, 0, 10, 10), None),
        (yellow, Rect::new(5, 0, 10, 10), None),
    ];
    for (mode, patched) in [(ColorMode::Gray8, true), (ColorMode::Color32, false)] {
        let bands = Paint::prepare(rects.into_iter(), &[255; 400], (40, 10), mode, false);
        let got: Vec<_> = bands.iter().map(|b| ((b.style, b.color), b.rect, !b.pixels.is_empty(), b.text)).collect();
        assert_eq!(
            got,
            [
                (yellow, Rect::new(0, 0, 15, 10), patched, None),
                (blue, Rect::new(20, 0, 10, 10), patched, None),
                (underline, Rect::new(10, 0, 10, 10), false, text),
            ],
            "{mode:?}"
        );
    }
}
#[test]
fn lines_sit_on_the_text_line_or_else_the_rectangle_on_every_canvas() {
    let mark = |style, y, h, baseline: Option<i32>, whole| Paint {
        rect: Rect::new(0, y, 20, h),
        pixels: Vec::new(),
        style,
        color: MarkColor::Blue,
        text: baseline.map(|baseline| TextLine { baseline, x_height: 4, underline: 1 }),
        whole,
    };
    let marks = [
        // Below the baseline at the font's offset; through the x-height's middle.
        mark(Style::Underline, 0, 10, Some(6), true),
        mark(Style::Strikethrough, 10, 10, Some(16), true),
        // No text line: the rectangle's bottom and middle.
        mark(Style::Underline, 20, 10, None, true),
        mark(Style::Strikethrough, 30, 10, None, true),
        // A band cut from a taller rectangle whose line lies in another band.
        mark(Style::Underline, 40, 5, Some(47), false),
        // A whole rectangle whose line falls below it (a subscript): kept at its bottom.
        mark(Style::Underline, 45, 10, Some(54), true),
    ];
    for mode in [ColorMode::Gray8, ColorMode::Color32] {
        for dark in [false, true] {
            let mut canvas = crate::gfx::Canvas::with_mode(20, 55, mode);
            canvas.set_dark(dark);
            canvas.fill(255);
            Paint::draw(&marks, &mut canvas, 2);
            let first = canvas.raw().to_vec();
            Paint::draw(&marks, &mut canvas, 2);
            assert_eq!(canvas.raw(), first, "{mode:?} dark={dark}: drawing twice changes nothing");
            let line = MarkColor::Blue.tint().shades(dark).1;
            let expected: &[u8] = match mode {
                ColorMode::Gray8 => &[0],
                ColorMode::Color32 => &[line.r, line.g, line.b, 255],
            };
            let paper: &[u8] = &[255; 4][..expected.len()];
            for y in 0..55 {
                let lined = matches!(y, 7 | 8 | 13 | 14 | 28 | 29 | 34 | 35 | 53 | 54);
                let px = &first[y * 20 * expected.len()..][5 * expected.len()..][..expected.len()];
                assert_eq!(px, if lined { expected } else { paper }, "{mode:?} dark={dark} row {y}");
            }
        }
    }
}
#[test]
fn layouts_coalesce_without_discarding_navigation() {
    let (tx, rx) = mpsc::channel();
    let layout = |generation, preview| Command::Layout {
        generation,
        typography: Typography::default(),
        page: PageLayout::default(),
        position: Position::default(),
        pdf: None,
        preview,
        shaping: None,
        language: None,
        rtl: None,
    };
    // The latest layout wins whether it previews or not; the next command waits.
    let mut pending = VecDeque::new();
    for (first, last) in [(true, false), (false, true)] {
        tx.send(layout(2, true)).unwrap();
        tx.send(layout(3, last)).unwrap();
        tx.send(Command::Page { generation: 3, number: 9, part: 0, dark: false, prefetch: false }).unwrap();
        tx.send(Command::Close).unwrap();
        assert!(matches!(
            coalesce(layout(1, first), &rx, &mut pending, false),
            Some(Command::Layout { generation: 3, preview, .. }) if preview == last
        ));
        assert!(matches!(pending.pop_front(), Some(Command::Page { number: 9, .. })));
        assert!(pending.is_empty());
        assert!(matches!(rx.try_recv(), Ok(Command::Close)));
    }

    // Stale-polarity page commands are skipped while matching-polarity ones proceed.
    let stub = Worker::stub();
    stub.set_dark(true);
    let dark = stub.dark.load(Ordering::Acquire);
    let (_, empty_rx) = mpsc::channel();
    assert!(
        coalesce(
            Command::Page { generation: 2, number: 1, part: 0, dark: false, prefetch: false },
            &empty_rx,
            &mut pending,
            dark
        )
        .is_none()
    );
    assert!(matches!(
        coalesce(
            Command::Page { generation: 2, number: 2, part: 0, dark: true, prefetch: false },
            &empty_rx,
            &mut pending,
            dark
        ),
        Some(Command::Page { number: 2, dark: true, .. })
    ));
}
#[test]
fn prefetches_yield_to_turns_and_to_commands_behind_them() {
    let page = |number, prefetch| Command::Page { generation: 5, number, part: 0, dark: false, prefetch };
    let layout = |generation| Command::Layout {
        generation,
        typography: Typography::default(),
        page: PageLayout::default(),
        position: Position::default(),
        pdf: None,
        preview: false,
        shaping: None,
        language: None,
        rtl: None,
    };
    let (tx, rx) = mpsc::channel();
    let pending = RefCell::new(VecDeque::new());
    // What runs next, and the prefetches dropped on the way.
    let next = |first: Command, partial: Option<&Partial>| {
        let mut pending = pending.borrow_mut();
        let first = pending.pop_front().unwrap_or(first);
        let mut dropped = Vec::new();
        let run = schedule(first, &rx, &mut pending, false, 5, partial, &mut dropped);
        (run, dropped)
    };
    let run = |first: Command| next(first, None).0;
    // A turn queued behind stale prefetches runs first; a later prefetch stays.
    for c in [page(4, true), page(9, false), page(10, true)] {
        tx.send(c).unwrap();
    }
    assert!(matches!(next(page(6, true), None), (None, d) if d == [(5, 6, 0)]));
    assert!(matches!(next(page(0, true), None), (None, d) if d == [(5, 4, 0)]));
    assert!(matches!(run(page(0, true)), Some(Command::Page { number: 9, .. })));
    assert!(matches!(run(page(0, true)), Some(Command::Page { number: 10, .. })));
    // Close, a layout (the latest of those in a row), and what answers
    // about the shown page (a selection, a link) go before queued
    // prefetches, which then follow in order.
    let select = Command::Select {
        request: SelectionRequest { generation: 5, page: 3, id: 1 },
        query: SelectionQuery::Word(Point::new(10, 10)),
    };
    let link = Command::Link(LinkRequest { generation: 5, page: 3, link: 0, id: 2 });
    type GoesFirst = fn(&Command) -> bool;
    let rows: [(Vec<Command>, GoesFirst); 4] = [
        (vec![Command::Close], |c| matches!(c, Command::Close)),
        (vec![layout(6), layout(7)], |c| matches!(c, Command::Layout { generation: 7, .. })),
        (vec![select], |c| matches!(c, Command::Select { request: SelectionRequest { id: 1, .. }, .. })),
        (vec![link], |c| matches!(c, Command::Link(LinkRequest { id: 2, .. }))),
    ];
    for (behind, first) in rows {
        tx.send(page(4, true)).unwrap();
        for c in behind {
            tx.send(c).unwrap();
        }
        assert!(run(page(6, true)).as_ref().is_some_and(first), "the command behind the prefetches goes first");
        assert!(matches!(run(page(0, true)), Some(Command::Page { number: 6, .. })));
        assert!(matches!(run(page(0, true)), Some(Command::Page { number: 4, .. })));
        assert!(pending.borrow().is_empty());
    }
    // A promoted Position drops the prefetches of its layout it overtook
    // (its page moves the reader); in partial layout it still gets the full
    // layout first.
    let partial = Partial { typography: Typography::default(), page: PageLayout::default() };
    let old = Command::Page { generation: 4, number: 2, part: 0, dark: false, prefetch: true };
    for c in [page(4, true), old, Command::Position { generation: 5, position: Position::default(), jump: 1 }] {
        tx.send(c).unwrap();
    }
    assert!(matches!(
        next(page(6, true), Some(&partial)),
        (Some(Command::Layout { generation: 5, preview: false, .. }), d) if d == [(5, 6, 0), (5, 4, 0)]
    ));
    assert!(matches!(run(page(0, true)), Some(Command::Position { jump: 1, .. })));
    assert!(matches!(run(page(0, true)), Some(Command::Page { generation: 4, number: 2, .. })));
    assert!(pending.borrow().is_empty());
}
#[test]
fn pdf_pages_render_by_part() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/text.pdf");
    let view = PdfView { view: pdf::View::Width, ..PdfView::default() };
    let dims = (600, 800);
    let d = PdfDocument::open(&path, dims, 150, &PageLayout::default(), Some(view), 0).unwrap();
    let mut book = Book::Pdf(Box::new(d));
    let pool = PixelPool::new(pixel_bytes(dims, ColorMode::Gray8));
    let page = |book: &mut Book, number, part| {
        render(book, 1, Some((number, part)), dims, ColorMode::Gray8, &pool, 0, &Painted::default(), None, false)
            .unwrap()
    };
    let last = page(&mut book, 2, LAST_PART);
    assert!(last.parts > 1);
    assert_eq!((last.number, last.part, last.position.clone()), (2, last.parts - 1, pdf::position(2, last.part)));
    let next = page(&mut book, 3, 0);
    assert_eq!((next.number, next.part, next.position.0.as_str()), (3, 0, "pdf:3"));
    book.doc().go_to_position(&last.position).unwrap();
    assert_eq!(book.here(), (2, last.parts - 1));
}
#[test]
fn a_bookmark_on_a_scanned_page_holds_after_a_view_change() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/image.pdf");
    let mut d = PdfDocument::open(&path, (600, 800), 150, &PageLayout::default(), None, 0).unwrap();
    let opening = d.page_opening(0, OPENING_CHARS).unwrap();
    assert!(opening.text.is_empty(), "a scan has no words");
    let bookmark = Annotation {
        version: 1,
        kind: Kind::Bookmark,
        style: Default::default(),
        color: Default::default(),
        id: "b".into(),
        book: "book".into(),
        fingerprint: "content".into(),
        range: opening.range,
        quotation: opening.text,
        created: String::new(),
        chapter: String::new(),
        note: None,
        provenance: None,
    };
    for view in [pdf::View::Width, pdf::View::Columns] {
        d.set_view(PdfView { view, crop: false, ..d.view().clone() });
        let (entries, openings) = resolve_pdf(&mut d, &mut [bookmark.clone()], "content", false);
        assert_eq!((entries[0].page, openings.len()), (Some(0), 0), "{view:?}");
    }
}
#[test]
fn a_reused_check_repaints_only_when_a_style_or_colour_changed() {
    let highlight = Annotation {
        version: 1,
        kind: Kind::Highlight,
        style: Default::default(),
        color: Default::default(),
        id: "h".into(),
        book: "book".into(),
        fingerprint: "content".into(),
        range: crate::document::TextRange { start: Position("/a".into()), end: Position("/b".into()) },
        quotation: "words".into(),
        created: String::new(),
        chapter: String::new(),
        note: Some("a note isn't painted".into()),
        provenance: None,
    };
    let (mut held, mut painted) = (Painted::new(vec![highlight.clone()]), 3);
    restyle(&[Annotation { note: None, ..highlight.clone() }], 7, &mut held, &mut painted);
    assert_eq!((painted, held.records()[0].note.is_some()), (3, true), "pages painted before stay");
    let restyled = Annotation { style: crate::annotations::Style::Underline, ..highlight.clone() };
    let restyled = [restyled];
    assert!(same_checks(&restyled, held.records()));
    restyle(&restyled, 7, &mut held, &mut painted);
    assert_eq!((painted, held.records()[0].style), (7, crate::annotations::Style::Underline));
    // Highlights are numbered among highlights only; bookmarks aren't painted.
    let bookmark = Annotation { kind: Kind::Bookmark, ..highlight.clone() };
    let mixed = Painted::new(vec![highlight.clone(), bookmark, highlight]);
    let numbers: Vec<_> = (0..4).map(|i| mixed.highlight(i).map(|(_, n)| n)).collect();
    assert_eq!(numbers, [Some(0), None, Some(1), None]);
}
#[test]
fn pixel_pool_reuses_dropped_buffers_caps_count_and_clears_on_close() {
    let pool = PixelPool::new(1024);
    let a = pool.take();
    let ptr = a.as_ptr();
    assert_eq!(a.len(), 1024);
    assert_eq!(pool.len(), 0);
    // Cloning detaches from the pool so it does not double-return.
    let cloned = a.clone();
    drop(cloned);
    assert_eq!(pool.len(), 0);

    drop(a);
    assert_eq!(pool.len(), 1);
    let b = pool.take();
    assert_eq!(b.as_ptr(), ptr, "dropped buffer should be recycled without reallocating");
    assert_eq!(pool.len(), 0);

    // Dropping more buffers than POOL_MAX_BUFFERS caps the pool.
    let extra: Vec<_> = (0..POOL_MAX_BUFFERS + 2).map(|_| pool.take()).collect();
    drop(b);
    drop(extra);
    assert_eq!(pool.len(), POOL_MAX_BUFFERS);

    // Close frees queued buffers immediately and rejects late returns.
    let held = pool.take();
    assert_eq!(pool.len(), POOL_MAX_BUFFERS - 1);
    pool.close();
    assert_eq!(pool.len(), 0);
    drop(held);
    assert_eq!(pool.len(), 0);

    // Byte budget caps large Color32 buffers below POOL_MAX_BUFFERS while
    // keeping Gray8 at POOL_MAX_BUFFERS.
    let gray_pool = PixelPool::new(pixel_bytes((1272, 1696), ColorMode::Gray8));
    let color_pool = PixelPool::new(pixel_bytes((1272, 1696), ColorMode::Color32));
    assert_eq!(gray_pool.inner.lock().unwrap().max_buffers, 4);
    assert_eq!(color_pool.inner.lock().unwrap().max_buffers, 3);
}
