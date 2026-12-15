//! Layout checks for the book test: the position across relayouts, partial
//! layout and the book thread's preview protocol, alignment, and page maps
//! (the publisher's only).

use super::*;

/// The page shown holds text offset `offset`, and `page_info` reports that
/// page's own bookmark (as a fresh `position()` reads it). Moves to the next
/// page to check where this one ends.
fn shows(doc: &mut CreDocument, offset: u64) {
    let info = doc.page_info().unwrap();
    assert_eq!(info.position, doc.position().unwrap(), "page_info's bookmark is the page's own");
    assert!(info.offset.unwrap() <= offset, "page {} starts after the position", info.page);
    doc.go_to_page(info.page + 1);
    assert!(doc.page_info().unwrap().offset.unwrap() > offset, "page {} ends before the position", info.page);
}

/// The reading position survives a rotation and a font-size change, and
/// `page_info`'s bookmark (kept from `go_to_page`) follows each relayout.
/// Sizes past crengine's default 72 px cap still lay out larger.
pub(super) fn position_checks(engine: &CreEngine, layout: &Layout, book: &std::path::Path) {
    let (w, h) = (layout.width as usize, layout.height as usize);
    let draw = |d: &mut CreDocument, w: usize, h: usize| d.draw(&mut vec![255u8; w * h], w, false).unwrap();
    let mut doc = engine.open(book, layout, None).unwrap();
    doc.go_to_page(5);
    draw(&mut doc, w, h);
    let start = doc.page_info().unwrap();
    assert_eq!(start.position, doc.position().unwrap());
    let offset = start.offset.unwrap();

    // A rotation lays out at the new size on the next draw; turning back
    // shows the same page again (the view's bookmark is still that page's).
    draw(&mut doc, h, w);
    let turned = doc.page_info().unwrap();
    assert_eq!(turned.position, doc.position().unwrap(), "page_info's bookmark is the page's own");
    assert!(turned.offset.unwrap() <= offset, "the turned page starts at or before the position");
    draw(&mut doc, w, h);
    let back = doc.page_info().unwrap();
    assert_eq!((back.page, &back.position), (5, &start.position));
    draw(&mut doc, h, w);
    shows(&mut doc, offset);

    draw(&mut doc, w, h);
    doc.go_to_page(5);
    doc.set_typography(&Typography { size_pt: 19.2, ..Typography::default() }, 150, &PageLayout::default()).unwrap();
    shows(&mut doc, offset);

    let mut pages = |size_pt| {
        doc.set_typography(&Typography { size_pt, ..Typography::default() }, 150, &PageLayout::default()).unwrap();
        doc.page_count()
    };
    let (px75, px100) = (pages(36.0), pages(48.0));
    assert!(px100 > px75, "48 pt at 150 dpi lays out larger than 36 pt: {px100} vs {px75} pages");
}

/// The book thread previews text settings in partial layout and ends it
/// with one full layout; books that can't lay out in part get full ones. Only
/// opens and full layouts reply with `Opened`. A PDF keeps its contents
/// across a relayout.
pub(super) fn preview_protocol_checks(engine: CreEngine, paths: Paths, layout: &Layout) {
    use thread::{Command, Reply, Worker};
    let dir = tempfile::tempdir().unwrap();
    let book = dir.path().join("sections.epub");
    write_sections_epub(&book, &(0..6).map(|n| chapter(n, 40)).collect::<Vec<_>>());
    let single = dir.path().join("single.epub");
    write_sections_epub(&single, &[chapter(0, 240)]);
    let worker =
        Worker::with_engine(engine, paths, 300, crate::gfx::ColorMode::Gray8, crate::platform::Waker::new(|| {}));
    // Replies up to the first that `last` accepts (Fonts and TextMap left
    // out).
    let until = |last: &dyn Fn(&Reply) -> bool| {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
        let mut got = Vec::new();
        loop {
            for reply in worker.drain() {
                match reply {
                    Reply::Error { message, .. } => panic!("{message}"),
                    reply if last(&reply) => {
                        got.push(reply);
                        return got;
                    }
                    Reply::Fonts(_) | Reply::TextMap { .. } => {}
                    reply => got.push(reply),
                }
            }
            assert!(std::time::Instant::now() < deadline, "no reply");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    };
    let is_page = |r: &Reply| matches!(r, Reply::Page(_));
    let page = PageLayout::default();
    let base = Typography { size_pt: 12.0, ..Typography::default() };
    let bigger = Typography { size_pt: 16.0, ..base.clone() };
    let open = |generation, path: &std::path::Path, typography: &Typography, position: Position| {
        worker.send(Command::Open {
            generation,
            path: path.to_owned(),
            language: String::new(),
            layout: layout.clone(),
            typography: typography.clone(),
            page: page.clone(),
            position,
            progress: 0,
            pdf: None,
        });
    };
    let relayout = |generation, typography: &Typography, position: &Position, preview| {
        worker.send(Command::Layout {
            generation,
            typography: typography.clone(),
            page: page.clone(),
            position: position.clone(),
            pdf: None,
            preview,
            shaping: None,
            language: None,
            rtl: None,
        });
    };
    // (pages, current page, TOC pages) of an Opened, and its page.
    let full = |replies: Vec<Reply>| match replies.as_slice() {
        [Reply::Opened { pages, current, toc, .. }, Reply::Page(p)] => {
            assert!(!toc.is_empty());
            ((*pages, *current, toc.iter().map(|e| e.page).collect::<Vec<_>>()), p.clone())
        }
        other => panic!("{} replies, not Opened and Page", other.len()),
    };

    // An Open that beats Start must start the worker and still be handled.
    open(1, &book, &base, Position::default());
    let ((pages, ..), _) = full(until(&is_page));
    worker.send(Command::Page { generation: 1, number: pages / 2, part: 0, dark: false, prefetch: false });
    let middle = match until(&is_page).as_slice() {
        [Reply::Page(p)] => p.clone(),
        other => panic!("{} replies, not one page", other.len()),
    };
    let anchor = middle.position.clone();
    // Other commands about the layout reply only for themselves: no
    // `Opened`.
    worker.send(Command::Contrast(base.contrast));
    let request = thread::LocateRequest { generation: 1, id: 1 };
    worker.send(Command::Locate { request, position: anchor.clone() });
    worker.send(Command::Position { generation: 1, position: anchor.clone(), jump: 1 });
    match until(&|r| matches!(r, Reply::Jumped { .. })).as_slice() {
        [Reply::Located { found: Some(_), .. }, Reply::Jumped { jump: 1, .. }] => {}
        other => panic!("{} replies, not Located and Jumped", other.len()),
    }

    // Previews reply with their page alone; the closing layout is full.
    let mut preview = None;
    for (generation, size_pt) in [(2, 14.0), (3, 16.0)] {
        relayout(generation, &Typography { size_pt, ..base.clone() }, &anchor, true);
        match until(&|r| matches!(r, Reply::Preview(_))).as_slice() {
            [Reply::Preview(p)] => {
                assert_eq!(p.generation, generation);
                assert!(p.pixels != middle.pixels, "{size_pt} pt shows");
                preview = Some(p.clone());
            }
            other => panic!("{} replies, not one preview", other.len()),
        }
    }
    relayout(4, &bigger, &anchor, false);
    let (finished, final_page) = full(until(&is_page));
    assert_eq!(final_page.generation, 4);
    assert!(final_page.pixels == preview.unwrap().pixels, "the last preview was the final page");

    // A command for the previewed layout first gets the full layout.
    relayout(5, &base, &anchor, true);
    until(&|r| matches!(r, Reply::Preview(_)));
    worker.send(Command::Page { generation: 5, number: 3, part: 0, dark: false, prefetch: false });
    let mut replies = until(&|r| matches!(r, Reply::Page(p) if p.number == 3));
    let turned = replies.pop();
    assert_eq!(full(replies).0.0, pages, "back at the opening size");
    assert!(matches!(turned, Some(Reply::Page(p)) if p.generation == 5));

    // A clean full layout at the final size agrees with the finished one.
    // The reopened page may not be counted: the text map carries the saved
    // position's offset, keyed by it.
    open(6, &book, &bigger, anchor.clone());
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    let (mut replies, mut map) = (Vec::new(), None);
    while map.is_none() || !replies.iter().any(&is_page) {
        for reply in worker.drain() {
            match reply {
                Reply::Error { message, .. } => panic!("{message}"),
                Reply::TextMap { generation: 6, map: m } => map = Some(m),
                Reply::Opened { .. } | Reply::Page(_) if !replies.iter().any(&is_page) => replies.push(reply),
                _ => {}
            }
        }
        assert!(std::time::Instant::now() < deadline, "no page and text map");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let (clean, clean_page) = full(replies);
    assert_eq!(finished, clean);
    assert!(final_page.pixels == clean_page.pixels);
    let map = map.expect("waited for above");
    assert!(map.opened.contains_key(&anchor.0), "the saved position's offset");
    assert!(clean_page.offset.or_else(|| map.opened.get(&clean_page.position.0).copied()).is_some());

    // A preview crossing the two-page decision lays out in full: partial
    // layout keeps the page width, and the decision halves or doubles it.
    let two_pages = PageLayout { two_pages: true, ..page.clone() };
    let landscape = Layout { width: 1200, height: 800, ..layout.clone() };
    let relayout_two = |generation, typography: &Typography, position: &Position, preview| {
        worker.send(Command::Layout {
            generation,
            typography: typography.clone(),
            page: two_pages.clone(),
            position: position.clone(),
            pdf: None,
            preview,
            shaping: None,
            language: None,
            rtl: None,
        });
    };
    worker.send(Command::Open {
        generation: 61,
        path: book.to_owned(),
        language: String::new(),
        layout: landscape,
        typography: base.clone(),
        page: two_pages.clone(),
        position: anchor.clone(),
        progress: 0,
        pdf: None,
    });
    let replies = until(&is_page);
    assert!(matches!(replies.first(), Some(Reply::Opened { columns: 2, .. })), "the layout reports its columns");
    let ((two_screen_pages, ..), _) = full(replies);
    assert!(two_screen_pages < pages, "two pages per screen: {two_screen_pages} screens vs {pages} pages");
    // 13 pt at 300 dpi is 54 px: 1200 >= 20 * 54, still two pages, so the
    // preview stays partial.
    relayout_two(62, &Typography { size_pt: 13.0, ..base.clone() }, &anchor, true);
    match until(&|r| matches!(r, Reply::Preview(_))).as_slice() {
        [Reply::Preview(p)] => assert_eq!(p.generation, 62),
        other => panic!("{} replies, not one preview", other.len()),
    }
    // 16 pt is 67 px: 1200 < 20 * 67 crosses to one page, ending partial
    // mode with a full layout.
    relayout_two(63, &Typography { size_pt: 16.0, ..base.clone() }, &anchor, true);
    let (_, crossed_page) = full(until(&is_page));
    assert_eq!(crossed_page.generation, 63, "the crossing preview laid out in full");
    // Still one page at 17 pt: partial previews resume in the new layout.
    relayout_two(64, &Typography { size_pt: 17.0, ..base.clone() }, &anchor, true);
    match until(&|r| matches!(r, Reply::Preview(_))).as_slice() {
        [Reply::Preview(p)] => assert_eq!(p.generation, 64),
        other => panic!("{} replies, not one preview", other.len()),
    }

    // A single-section book previews with full layouts.
    open(7, &single, &base, Position::default());
    until(&is_page);
    relayout(8, &bigger, &Position::default(), true);
    let (_, p) = full(until(&is_page));
    assert_eq!(p.generation, 8);

    // Command::Hide omits one highlight from painted pages without shifting
    // numbers, survives a resolution, and paints again when cleared.
    let mut picked = Vec::new();
    for y in (120..700).step_by(40) {
        worker.send(Command::Select {
            request: thread::SelectionRequest { generation: 8, id: y as u64, page: 0 },
            query: SelectionQuery::Word(crate::geom::Point::new(120, y)),
        });
        let found = until(&|r| matches!(r, Reply::Selection { .. })).into_iter().find_map(|r| match r {
            Reply::Selection { result: Ok(Some(s)), .. } => Some(s),
            _ => None,
        });
        if let Some(s) = found
            && picked.iter().all(|prev: &Selection| prev.range != s.range && prev.rects != s.rects)
        {
            picked.push(s);
            if picked.len() == 2 {
                break;
            }
        }
    }
    assert_eq!(picked.len(), 2, "two distinct words on page 0");
    let highlight = |id: &str, s: &Selection| crate::annotations::Annotation {
        version: 1,
        kind: crate::annotations::Kind::Highlight,
        style: Default::default(),
        color: Default::default(),
        id: id.into(),
        book: "book".into(),
        fingerprint: "fp".into(),
        range: s.range.clone(),
        quotation: s.text.clone(),
        created: String::new(),
        chapter: String::new(),
        note: None,
        provenance: None,
    };
    let (h0, h1) = (highlight("h0", &picked[0]), highlight("h1", &picked[1]));
    let resolve = |revision, records: Vec<crate::annotations::Annotation>| {
        let expected: Vec<_> = records
            .iter()
            .map(|a| picked.iter().find(|s| s.range == a.range).unwrap().offset.expect("text map already collected"))
            .collect();
        worker.send(Command::Resolve { generation: 8, revision, records, fingerprint: "fp".into(), preview: false });
        let replies = until(&|r| matches!(r, Reply::Resolved { .. }));
        let Some(Reply::Resolved { entries, .. }) = replies.last() else { unreachable!() };
        assert_eq!(entries.len(), expected.len());
        for e in entries {
            assert_eq!(e.offset, Some(expected[e.index]));
        }
    };
    let page0 = || {
        worker.send(Command::Page { generation: 8, number: 0, part: 0, dark: false, prefetch: false });
        match until(&is_page).as_slice() {
            [Reply::Page(p)] => p.clone(),
            other => panic!("{} replies, not one page", other.len()),
        }
    };
    let numbers = |p: &thread::Page| p.annotations.iter().map(|(n, _)| *n).collect::<Vec<_>>();
    let rects = |p: &thread::Page| p.painted.iter().map(|m| m.rect).collect::<Vec<_>>();

    resolve(1, vec![h0.clone(), h1.clone()]);
    let both = page0();
    assert_eq!(both.annotation_revision, 1);
    assert_eq!(numbers(&both), vec![0, 1]);
    assert_eq!(rects(&both).len(), picked[0].rects.len() + picked[1].rects.len());

    worker.send(Command::Hide { id: Some("h0".into()), revision: Some(2) });
    let hidden = page0();
    assert_eq!(hidden.annotation_revision, 2);
    assert_eq!(numbers(&hidden), vec![0, 1], "other highlight keeps its number");
    assert_eq!(rects(&hidden), picked[1].rects, "only the unhidden highlight is painted");

    // A full resolution finishing while hidden keeps the hide.
    let mut h1_underlined = h1.clone();
    h1_underlined.style = crate::annotations::Style::Underline;
    let bookmark = crate::annotations::Annotation { kind: crate::annotations::Kind::Bookmark, ..h1.clone() };
    resolve(3, vec![h0.clone(), h1_underlined, bookmark]);
    let after_resolve = page0();
    assert_eq!(after_resolve.annotation_revision, 3);
    assert_eq!(numbers(&after_resolve), vec![0, 1]);
    assert_eq!(rects(&after_resolve), picked[1].rects, "hide survives a resolution");

    worker.send(Command::Hide { id: None, revision: Some(4) });
    let shown_again = page0();
    assert_eq!(shown_again.annotation_revision, 4);
    assert_eq!(rects(&shown_again).len(), picked[0].rects.len() + picked[1].rects.len());

    // A PDF relayout in another view keeps its contents, shared rather
    // than copied.
    let pdf = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/text.pdf");
    open(9, &pdf, &base, Position::default());
    let replies = until(&is_page);
    let Some(Reply::Opened { toc: first, .. }) = replies.first() else { panic!("no Opened") };
    let first = std::sync::Arc::clone(first);
    let ((.., contents), _) = full(replies);
    worker.send(Command::Layout {
        generation: 10,
        typography: base.clone(),
        page: page.clone(),
        position: Position::default(),
        pdf: Some(pdf::PdfView { view: pdf::View::Width, ..pdf::PdfView::default() }),
        preview: false,
        shaping: None,
        language: None,
        rtl: None,
    });
    let replies = until(&is_page);
    assert!(matches!(replies.first(), Some(Reply::Opened { toc, .. }) if std::sync::Arc::ptr_eq(toc, &first)));
    assert_eq!(full(replies).0.2, contents);

    // Hinting draws the page again in the same layout, and holds for the next
    // book (the engine's mode outlives a view; crengine-sys tests that a new
    // view doesn't reset it).
    let turn = |generation| {
        worker.send(Command::Page { generation, number: 1, part: 0, dark: false, prefetch: false });
        match until(&is_page).as_slice() {
            [Reply::Page(p)] => p.clone(),
            other => panic!("{} replies, not one page", other.len()),
        }
    };
    open(11, &book, &base, Position::default());
    until(&is_page);
    let automatic = turn(11);
    worker.send(Command::Hinting(FontHinting::FontsOwn));
    let own = turn(11);
    assert!(own.pixels != automatic.pixels, "the font's own hinting draws differently");
    assert_eq!(own.position, automatic.position);
    worker.send(Command::Hinting(FontHinting::Automatic));
    assert!(turn(11).pixels == automatic.pixels, "and back");
    // Sent with no book open, it applies to the next one.
    worker.send(Command::Close);
    worker.send(Command::Hinting(FontHinting::FontsOwn));
    open(12, &book, &base, Position::default());
    until(&is_page);
    assert!(turn(12).pixels == own.pixels, "a mode sent between books applies to the next");
    worker.send(Command::Hinting(FontHinting::Automatic)); // the engine's mode is the process's
}

/// Trying text settings in partial layout ends where a clean full layout
/// would: same page, pixels and highlight. Books it can't help decline.
pub(super) fn partial_layout_checks(engine: &CreEngine, layout: &Layout) {
    let dir = tempfile::tempdir().unwrap();
    let book = dir.path().join("sections.epub");
    write_sections_epub(&book, &(0..6).map(|n| chapter(n, 40)).collect::<Vec<_>>());
    let page = PageLayout::default();
    let base = Typography { size_pt: 12.0, ..Typography::default() };
    let bigger = Typography { size_pt: 16.0, ..base.clone() };
    let open = |path: &std::path::Path| engine.open(path, layout, Some((&base, &page))).unwrap();
    let draw = |d: &mut CreDocument| {
        let mut buf = vec![255u8; 600 * 800];
        d.draw(&mut buf, 600, false).unwrap();
        buf
    };
    let keep = |d: &mut CreDocument, o: &Opening| {
        d.annotation_clear();
        assert!(d.annotation_check(&o.range, &o.text).unwrap());
        d.annotation_keep(1, true).unwrap();
        d.annotation_finish(1);
    };
    let painted = |d: &mut CreDocument, o: &Opening| {
        let p = d.current_page();
        let marks = d.annotation_page(p);
        assert_eq!(marks.iter().map(|m| m.0).collect::<Vec<_>>(), vec![1], "the highlight is on the shown page");
        let drawn = d.annotation_geometry(p, marks[0].1, false).unwrap().0;
        assert_eq!(drawn, d.select(p, &SelectionQuery::Geometry(o.range.clone())).unwrap().unwrap().rects);
        drawn
    };

    // A clean full layout with the final settings, from a page in the middle.
    let mut clean = open(&book);
    let middle = clean.page_count() / 2;
    clean.go_to_page(middle);
    let anchor = clean.page_info().unwrap().position;
    let opening = clean.page_opening(40).unwrap();
    keep(&mut clean, &opening);
    clean.set_typography(&bigger, 150, &page).unwrap();
    let want = (clean.page_count(), clean.current_page(), clean.page_info().unwrap().position);
    let want_pixels = draw(&mut clean);
    let want_rects = painted(&mut clean, &opening);
    assert!(!want_rects.is_empty());
    drop(clean);

    let mut doc = open(&book);
    doc.go_to_position(&anchor).unwrap();
    keep(&mut doc, &opening);
    let before = draw(&mut doc);
    assert!(doc.begin_partial(&anchor).unwrap(), "a book of several sections lays out in part");
    assert!(doc.is_partial());
    let anchor_offset = doc.text_offsets(std::slice::from_ref(&anchor)).unwrap().0[0].unwrap();
    for size_pt in [14.0, 16.0] {
        doc.set_typography_partial(&Typography { size_pt, ..base.clone() }, 150, &page).unwrap();
        assert_ne!(draw(&mut doc), before, "{size_pt} pt shows");
        let info = doc.page_info().unwrap();
        assert_eq!(info.position, doc.position().unwrap(), "{size_pt} pt: the preview page's own bookmark");
        assert!(info.offset.unwrap() <= anchor_offset, "{size_pt} pt: the preview starts at or before the anchor");
    }
    let preview = draw(&mut doc);
    let preview_rects = painted(&mut doc, &opening);
    doc.finish_partial(&bigger, 150, &page).unwrap();
    assert!(!doc.is_partial());
    assert_eq!((doc.page_count(), doc.current_page(), doc.page_info().unwrap().position), want);
    assert!(draw(&mut doc) == want_pixels, "the full layout draws the clean page");
    assert_eq!(painted(&mut doc, &opening), want_rects);
    assert!(preview == want_pixels, "the last preview was the final page");
    assert_eq!(preview_rects, want_rects);
    drop(doc);

    // Settings never drawn in partial mode (or never applied) still get
    // their full layout.
    for staged in [true, false] {
        let mut doc = open(&book);
        doc.go_to_position(&anchor).unwrap();
        assert!(doc.begin_partial(&anchor).unwrap());
        if staged {
            doc.set_typography_partial(&bigger, 150, &page).unwrap();
        }
        doc.finish_partial(&bigger, 150, &page).unwrap();
        assert_eq!((doc.page_count(), doc.current_page(), doc.page_info().unwrap().position), want, "staged: {staged}");
        assert!(draw(&mut doc) == want_pixels, "staged: {staged}");
    }

    // Text offsets count the DOM, so a re-layout keeps them.
    let mut doc = open(&book);
    doc.go_to_page(3);
    doc.page_info().unwrap();
    doc.set_typography(&bigger, 150, &page).unwrap();
    doc.go_to_page(5);
    let here = doc.position().unwrap();
    doc.remember_progress(here.clone(), 4321);
    let offset = doc.page_info().unwrap().offset;
    assert!(offset.is_some(), "a re-layout keeps the counted offsets");
    assert_eq!(doc.text_offsets(std::slice::from_ref(&here)).unwrap().0, vec![offset]);
    drop(doc);

    // One section, or one section with most of the book: full layouts.
    let single = dir.path().join("single.epub");
    write_sections_epub(&single, &[chapter(0, 240)]);
    let cover_and_body = dir.path().join("cover-and-body.epub");
    write_sections_epub(&cover_and_body, &["<p>Cover</p>".to_string(), chapter(1, 240)]);
    for path in [single, cover_and_body] {
        let mut doc = open(&path);
        let middle = doc.page_count() / 2;
        doc.go_to_page(middle);
        let anchor = doc.page_info().unwrap().position;
        assert!(!doc.begin_partial(&anchor).unwrap(), "{}", path.display());
        assert!(!doc.is_partial());
    }
}

/// EPUB and TXT without a page-list have no page map (no synthetic one), and
/// the `page-list.epub` fixture's EPUB 3 publisher page-list has unnumbered
/// front matter before the first marker.
pub(super) fn page_map_checks(engine: &CreEngine, layout: &Layout, book: &std::path::Path) {
    let fixtures = book.parent().unwrap();
    for path in [book, &fixtures.join("prose.txt")] {
        let mut doc = engine.open(path, layout, None).unwrap();
        assert!(doc.page_map().is_empty(), "{} has no publisher page-list", path.display());
    }

    let mut doc = engine.open(&fixtures.join("page-list.epub"), layout, None).unwrap();
    let pub_map = doc.page_map();
    let labels: Vec<&str> = pub_map.entries.iter().map(|e| e.label.as_str()).collect();
    assert_eq!(labels, vec!["iv", "v", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12"]);
    assert_eq!(pub_map.labels_on(0), None, "title page precedes the first marker");
    assert!(pub_map.entries[0].page > 0, "roman front matter starts after the title page");
}

/// Book alignment keeps center/right `<p>` headers; Left and Justify
/// override body paragraphs while still preserving center/right (direct
/// or inherited from a parent container).
pub(super) fn alignment_checks(engine: &CreEngine, layout: &Layout) {
    use std::io::Write;
    let path = std::env::temp_dir().join(format!("verso-align-cre-{}.epub", std::process::id()));
    let mut out = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
    let opts = zip::write::SimpleFileOptions::default();
    out.start_file(
        "mimetype",
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored),
    )
    .unwrap();
    out.write_all(b"application/epub+zip").unwrap();
    out.start_file("META-INF/container.xml", opts).unwrap();
    out.write_all(
        br#"<?xml version="1.0"?><container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="content.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#,
    )
    .unwrap();
    out.start_file("content.opf", opts).unwrap();
    out.write_all(
        br#"<?xml version="1.0"?><package xmlns="http://www.idpf.org/2007/opf" version="2.0"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>Alignment Fixture</dc:title></metadata><manifest><item id="ch1" href="ch1.xhtml" media-type="application/xhtml+xml"/></manifest><spine><itemref idref="ch1"/></spine></package>"#,
    )
    .unwrap();
    out.start_file("ch1.xhtml", opts).unwrap();
    out.write_all(
        br#"<?xml version="1.0" encoding="utf-8"?><html xmlns="http://www.w3.org/1999/xhtml"><head><title>Align</title><style>
.right { text-align: right; text-indent: 0; }
.center { text-align: center; text-indent: 0; }
.wrap { text-align: center; }
.inwrap { text-indent: 0; }
.just { text-align: justify; text-indent: 0; }
.rag { text-align: left; text-indent: 0; }
</style></head><body>
<p class="right">RightMark</p>
<p class="center">CenterMark</p>
<div class="wrap"><p class="inwrap">WrapMark</p></div>
<p class="just">JustStart alpha beta 123456789012345678901234567890 words follow on the next line.</p>
<p class="rag">RagStart alpha beta 123456789012345678901234567890 words follow on the next line.</p>
</body></html>"#,
    )
    .unwrap();
    out.finish().unwrap();

    let word_rect = |d: &mut CreDocument, q: &str| {
        d.search_start(q).unwrap();
        loop {
            let b = d.search_step(std::time::Duration::from_secs(1)).unwrap();
            if let Some(hit) = b.hits.first() {
                return d.select(hit.page, &SelectionQuery::Range(hit.range.clone())).unwrap().unwrap().rects[0];
            }
            assert_eq!(b.status, SearchStatus::Searching, "missing {q}");
        }
    };
    let line_width = |d: &mut CreDocument, first_word: &str| {
        // Measure how far across the page the first line of the paragraph spans
        // by checking the rightmost dark pixel on that line's band.
        let r = word_rect(d, first_word);
        let mut buf = vec![255u8; 600 * 800];
        d.draw(&mut buf, 600, false).unwrap();
        let mut max_x = 0usize;
        for y in (r.y.max(0) as usize)..(r.bottom().min(800) as usize) {
            for x in (0..600).rev() {
                if buf[y * 600 + x] < 200 {
                    max_x = max_x.max(x);
                    break;
                }
            }
        }
        max_x as i32
    };

    let base = Typography { size_pt: 12.0, alignment: Alignment::Book, ..Typography::default() };
    let mut doc = engine.open(&path, layout, Some((&base, &PageLayout::default()))).unwrap();

    let check_headers = |d: &mut CreDocument, label: &str| {
        let right = word_rect(d, "RightMark");
        let center = word_rect(d, "CenterMark");
        let wrap = word_rect(d, "WrapMark");
        assert!(
            right.right() > 540 && right.x > 600 - right.right() + 150,
            "{label}: RightMark should be right-aligned: {right:?}"
        );
        assert!((center.x + center.right() - 600).abs() < 40, "{label}: CenterMark should be centered: {center:?}");
        assert!((wrap.x + wrap.right() - 600).abs() < 40, "{label}: WrapMark should inherit center: {wrap:?}");
    };

    // Book: right/center preserved; explicit justify stays justified, explicit left stays ragged.
    check_headers(&mut doc, "Book");
    let just_book = line_width(&mut doc, "JustStart");
    let rag_book = line_width(&mut doc, "RagStart");
    assert!(
        just_book > rag_book + 20,
        "Book: justified ({just_book}) should reach further right than ragged ({rag_book})"
    );

    // Left: explicit justify becomes ragged, while right/center stay untouched.
    doc.set_typography(&Typography { alignment: Alignment::Left, ..base.clone() }, 150, &PageLayout::default())
        .unwrap();
    check_headers(&mut doc, "Left");
    let just_left = line_width(&mut doc, "JustStart");
    assert!(just_left < just_book - 20, "Left: justified paragraph should become ragged ({just_left} vs {just_book})");

    // Justify: explicit left becomes justified, while right/center stay untouched.
    doc.set_typography(&Typography { alignment: Alignment::Justify, ..base.clone() }, 150, &PageLayout::default())
        .unwrap();
    check_headers(&mut doc, "Justify");
    let rag_just = line_width(&mut doc, "RagStart");
    assert!(rag_just > rag_book + 20, "Justify: ragged paragraph should become justified ({rag_just} vs {rag_book})");

    drop(doc);
    let _ = std::fs::remove_file(&path);
}
/// The Layout editor's gutter (PageLayout::two_page_gutter) against what
/// crengine actually lays out: in two-page landscape, selection rectangles
/// of a whole screen's text show the left column starting at the side margin
/// and the right column starting exactly half the gutter right of the
/// screen's middle (crengine splits the screen symmetrically between the
/// pages), for a small margin (where 0.8 em wins) and a large one (where
/// the side margin wins). Line starts sit exactly on a column edge, unlike
/// line ends (glyph bearings, hanging punctuation). The font is 40 px at
/// 300 dpi so 0.8 em is even: crengine splits its middle margin with
/// truncating division, which can put the true gap a pixel either side of
/// the formula on odd splits.
pub(super) fn two_page_gutter_checks(engine: &CreEngine, layout: &Layout) {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/reader.epub");
    let landscape = Layout { width: 1200, height: 800, ..layout.clone() };
    let typography = Typography { size_pt: 9.6, ..Typography::default() };
    let font_px = typography.font_px(300.0);
    assert_eq!(font_px, 40);
    for sides in [2, 20] {
        let mut page = PageLayout { two_pages: true, ..PageLayout::default() };
        page.margins.sides = sides;
        let side = page.geometry(1200, 800, 300.0).side;
        let mut doc = engine.open(&path, &landscape, Some((&typography, &page))).unwrap();
        assert!(doc.two_pages(), "{sides} mm side margins: two pages in landscape");
        let mut measured = None;
        for s in 0..doc.page_count() {
            doc.go_to_page(s);
            let start = doc.position().unwrap();
            doc.go_to_page(s + 1);
            let end = doc.position().unwrap();
            let sel =
                doc.select(s, &SelectionQuery::Range(TextRange { start, end })).unwrap().expect("screen text selects");
            let mid = 600;
            let left: Vec<_> = sel.rects.iter().filter(|r| r.right() <= mid).collect();
            let right: Vec<_> = sel.rects.iter().filter(|r| r.x >= mid).collect();
            if left.len() < 8 || right.len() < 8 {
                continue;
            }
            let left_start = left.iter().map(|r| r.x).min().unwrap();
            let right_start = right.iter().map(|r| r.x).min().unwrap();
            assert_eq!(left_start, side, "{sides} mm: the left column at the side margin");
            measured = Some(2 * (right_start - mid));
            break;
        }
        assert_eq!(
            measured,
            Some(PageLayout::two_page_gutter(side, font_px)),
            "{sides} mm side margins ({side} px): crengine's gutter"
        );
    }
}
