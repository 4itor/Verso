//! Generated page numbers: blank while the text map is outstanding, the
//! picture-book and no-text rules, showing during a preview, the redraw
//! when the text map arrives, the reopened page's offset, and relabelling
//! on a characters-per-page change.
use super::*;
use crate::screens::reader::draw::bar_data;

fn book_page(r: &Reader) -> Option<String> {
    let d = bar_data(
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
    d.text(crate::page_layout::BarItem::BookPage).map(|t| t.tail)
}

fn place_text_page(r: &mut Reader, number: usize, offset: u64) {
    let mut page = (*test_page(1, number)).clone();
    page.offset = Some(offset);
    r.target = number;
    r.shown = Some(Arc::new(page));
}

#[test]
fn generated_pages_follow_the_picture_book_rule_and_show_during_a_preview() {
    let name = "stable-pages-picture";
    remove_store(name);
    let (mut r, _commands) = test_reader(name);
    r.pages = 20;
    let t = Theme::for_dpi(300);
    let map = |length: u64| Arc::new(TextMap { length, ..Default::default() });
    place_text_page(&mut r, 7, 7_200);
    // Before the text map arrives the bar waits blank, not on screen pages.
    assert_eq!(r.stable_pages(), crate::document::GeneratedPages::Waiting);
    assert_eq!(book_page(&r), None, "blank while the text map is outstanding");
    // 20 screen pages of 2 000 characters: generated pages.
    test_cx(&t, |cx| r.receive(Reply::TextMap { generation: 1, map: map(40_000) }, cx));
    assert_eq!(book_page(&r).as_deref(), Some("5 / 23"));
    // A preview in the old layout shows the same layout-independent label.
    r.bars.pages_stale = true;
    assert_eq!(book_page(&r).as_deref(), Some("5 / 23"), "shows during the preview");
    r.bars.pages_stale = false;
    assert_eq!(book_page(&r).as_deref(), Some("5 / 23"));
    // A picture book averaging under 100 characters per screen page keeps
    // screen pages: a fresh reader whose map says so decides Screen.
    let name2 = "stable-pages-picture2";
    remove_store(name2);
    let (mut r2, _c2) = test_reader(name2);
    r2.pages = 20;
    place_text_page(&mut r2, 7, 900);
    test_cx(&t, |cx| r2.receive(Reply::TextMap { generation: 1, map: map(1_800) }, cx));
    assert_eq!(r2.stable_pages(), crate::document::GeneratedPages::Screen);
    assert_eq!(book_page(&r2).as_deref(), Some("8 / 20"));
    // A book with no text (length 0) keeps screen pages too.
    let name3 = "stable-pages-picture3";
    remove_store(name3);
    let (mut r3, _c3) = test_reader(name3);
    r3.pages = 20;
    place_text_page(&mut r3, 7, 0);
    test_cx(&t, |cx| r3.receive(Reply::TextMap { generation: 1, map: map(0) }, cx));
    assert_eq!(r3.stable_pages(), crate::document::GeneratedPages::Screen);
    assert_eq!(book_page(&r3).as_deref(), Some("8 / 20"));
    // Two pages per screen: the check divides by pages x columns, so 150
    // characters per screen (75 per page) is still a picture book. The
    // columns are the layout's, not the settings' (off here): a relayout
    // under way must not pair the old page count with the new columns.
    let name4 = "stable-pages-picture4";
    remove_store(name4);
    let (mut r4, _c4) = test_reader(name4);
    r4.columns = 2;
    r4.pages = 20;
    place_text_page(&mut r4, 7, 900);
    test_cx(&t, |cx| r4.receive(Reply::TextMap { generation: 1, map: map(3_000) }, cx));
    assert_eq!(r4.stable_pages(), crate::document::GeneratedPages::Screen);
    assert_eq!(book_page(&r4).as_deref(), Some("8 / 20"));
    drop(r4);
    remove_store(name4);
    drop(r2);
    drop(r3);
    remove_store(name2);
    remove_store(name3);
    drop(r);
    remove_store(name);
}

#[test]
fn book_page_bar_redraws_when_the_text_map_arrives() {
    let name = "stable-pages-redraw";
    remove_store(name);
    let mut settings = Settings::default();
    settings.page_layout.bottom =
        crate::page_layout::Bar { on: true, slots: [None, Some(crate::page_layout::BarItem::BookPage), None] };
    settings.page_layout.top.on = false;
    settings.page_layout.progress = crate::page_layout::ProgressLine::Off;
    let (worker, _commands) = Worker::recording_stub();
    let mut r = Reader::new(
        Rect::new(0, 0, 600, 800),
        300,
        Rc::new(worker),
        Store::at(std::env::temp_dir().join(format!("verso-{name}-{}", std::process::id()))),
        "book".into(),
        1,
        settings,
        vec![],
        Position::default(),
    );
    r.pages = 20;
    place_text_page(&mut r, 7, 7_200);
    let t = Theme::for_dpi(300);
    let (_, redraw) = refreshes(&t, |cx| {
        r.receive(
            Reply::TextMap { generation: 1, map: Arc::new(TextMap { length: 40_000, ..Default::default() }) },
            cx,
        );
    });
    assert!(redraw, "a Book page bar needs the generated label");
    assert_eq!(book_page(&r).as_deref(), Some("5 / 23"));
    drop(r);
    remove_store(name);
}

#[test]
fn reopened_page_takes_its_offset_from_the_text_map() {
    let name = "stable-pages-reopen";
    remove_store(name);
    let (mut r, _commands) = test_reader(name);
    r.pages = 20;
    // The reopened page, as it comes back from the cache: no offset.
    place_text_page(&mut r, 7, 0);
    if let Some(p) = r.shown.as_mut() {
        Arc::make_mut(p).offset = None;
    }
    assert_eq!(book_page(&r), None, "blank while the text map is outstanding");
    let t = Theme::for_dpi(300);
    let mut opened = std::collections::HashMap::new();
    opened.insert("page-7".to_owned(), 7_200);
    let map = Arc::new(TextMap { length: 40_000, opened, ..Default::default() });
    test_cx(&t, |cx| r.receive(Reply::TextMap { generation: 1, map }, cx));
    assert_eq!(book_page(&r).as_deref(), Some("5 / 23"), "the reopened page shows its number");
    // A new book resets the override with the map: waiting again.
    r.bars.text = None;
    assert_eq!(book_page(&r), None, "blank until the new book's map arrives");
    drop(r);
    remove_store(name);
}

#[test]
fn a_pdf_shows_screen_pages_without_waiting_for_a_text_map() {
    let name = "stable-pages-pdf";
    remove_store(name);
    let (mut r, _commands) = test_reader(name);
    r.pdf = Some(Default::default());
    r.pages = 20;
    place_text_page(&mut r, 7, 7_200);
    assert_eq!(r.stable_pages(), crate::document::GeneratedPages::Screen);
    assert_eq!(book_page(&r).as_deref(), Some("8 / 20"), "screen pages at once, no map to wait for");
    drop(r);
    remove_store(name);
}

#[test]
fn page_chars_change_relabels_without_reopening() {
    let name = "stable-pages-chars";
    remove_store(name);
    let (mut r, _commands) = test_reader(name);
    r.pages = 20;
    place_text_page(&mut r, 7, 7_200);
    let t = Theme::for_dpi(300);
    test_cx(&t, |cx| {
        r.receive(
            Reply::TextMap { generation: 1, map: Arc::new(TextMap { length: 40_000, ..Default::default() }) },
            cx,
        );
    });
    assert_eq!(book_page(&r).as_deref(), Some("5 / 23"));
    // The setting arrives from another screen: the labels follow at once.
    let mut saved = r.settings.clone();
    saved.page_chars = Some(3_600);
    r.sync_settings(&saved);
    assert_eq!(book_page(&r).as_deref(), Some("3 / 12"));
    drop(r);
    remove_store(name);
}

#[test]
fn picture_book_decision_is_latched_when_the_text_map_arrives() {
    let name = "stable-pages-latch";
    remove_store(name);
    let (mut r, _commands) = test_reader(name);
    let t = Theme::for_dpi(300);
    let map = |length: u64| Arc::new(TextMap { length, ..Default::default() });
    // 20 pages of 2 000 chars: generated. A relayout to 500 pages (80/page)
    // must not flip it to screen pages for this open.
    r.pages = 20;
    place_text_page(&mut r, 7, 7_200);
    test_cx(&t, |cx| r.receive(Reply::TextMap { generation: 1, map: map(40_000) }, cx));
    assert!(matches!(r.stable_pages(), crate::document::GeneratedPages::Generated(_)));
    r.pages = 500;
    assert!(matches!(r.stable_pages(), crate::document::GeneratedPages::Generated(_)), "relayout doesn't re-evaluate");
    assert_eq!(book_page(&r).as_deref(), Some("5 / 23"));
    // And the other way: decided picture book at 20 pages (90/page) stays
    // screen pages even if a relayout drops to 2 pages (900/page).
    let name2 = "stable-pages-latch2";
    remove_store(name2);
    let (mut r2, _c2) = test_reader(name2);
    r2.pages = 20;
    place_text_page(&mut r2, 7, 900);
    test_cx(&t, |cx| r2.receive(Reply::TextMap { generation: 1, map: map(1_800) }, cx));
    assert_eq!(r2.stable_pages(), crate::document::GeneratedPages::Screen);
    r2.pages = 2;
    assert_eq!(r2.stable_pages(), crate::document::GeneratedPages::Screen, "still latched");
    drop(r);
    drop(r2);
    remove_store(name);
    remove_store(name2);
}

#[test]
fn contents_labels_use_chapter_starts_and_menu_slider_interpolates() {
    use crate::document::TocEntry;
    use crate::page_layout::PageNumbers;
    use crate::reader::TextMap;
    use crate::screens::reader_menu::slider_offset;
    use std::collections::HashMap;
    let name = "stable-pages-contents";
    remove_store(name);
    let (mut r, _commands) = test_reader(name);
    r.settings.page_numbers = Some(crate::page_layout::PageNumbers::Book);
    let t = Theme::for_dpi(300);
    r.pages = 20;
    r.toc = vec![
        TocEntry { title: "Ch1".into(), level: 1, page: 0, position: Position("c1".into()), y: None },
        TocEntry { title: "Ch2".into(), level: 1, page: 10, position: Position("c2".into()), y: None },
    ]
    .into();
    place_text_page(&mut r, 7, 7_200);
    let mut starts = HashMap::new();
    starts.insert("c1".to_owned(), 0);
    starts.insert("c2".to_owned(), 18_000);
    let map = Arc::new(TextMap { length: 40_000, starts, ..Default::default() });
    // With no visible bars, each overlay requests its own redraw.
    r.settings.page_layout.progress = crate::page_layout::ProgressLine::Off;
    r.settings.page_layout.bottom.on = false;
    r.settings.page_layout.top.on = false;
    for menu in [true, false] {
        r.bars.text = None;
        if menu {
            test_cx(&t, |cx| r.menu(cx));
        } else {
            r.open_contents(&t);
        }
        let (_, redraw) = refreshes(&t, |cx| r.receive(Reply::TextMap { generation: 1, map: map.clone() }, cx));
        assert!(redraw, "labels arrived with menu={menu}");
    }
    // Contents header and entries use generated pages.
    let Overlay::Contents(contents) = &r.overlay else { panic!("contents") };
    assert_eq!(contents.row_values(), vec![Some("1"), Some("11")], "chapter starts at 0 and 18 000");
    assert_eq!(contents.position(), "p. 5 / 23");
    // Slider estimate: exact on shown page, interpolated between
    // (0,0) -> (7,7200) -> (10,18000) -> (19,40000).
    let text = r.bars.text.as_deref();
    assert_eq!(slider_offset(&r.toc, text, Some(7), Some(7_200), 7, 20), Some(7_200), "exact on shown");
    assert_eq!(slider_offset(&r.toc, text, Some(7), Some(7_200), 10, 20), Some(18_000), "exact on chapter");
    assert_eq!(slider_offset(&r.toc, text, Some(7), Some(7_200), 5, 20), Some(5_142), "interpolated before shown");
    assert_eq!(slider_offset(&r.toc, text, Some(7), Some(7_200), 19, 20), Some(40_000), "last page is the length");
    assert_eq!(slider_offset(&r.toc, text, Some(7), Some(7_200), 0, 20), Some(0));
    assert_eq!(slider_offset(&r.toc, text, Some(8), Some(20_000), 9, 20), Some(19_000), "descending offsets");
    assert!(r.page_numbering().uses_generated());
    r.settings.page_numbers = Some(PageNumbers::Screen);
    assert!(!r.page_numbering().uses_generated());
    drop(r);
    remove_store(name);
}

#[test]
fn notes_list_labels_use_the_saved_annotations_offsets() {
    use crate::document::thread::Resolved;
    use crate::document::{GeneratedPages, StablePages};
    use crate::page_layout::PageNumbers;
    use crate::screens::reader::annotations::{State, View};
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1072, 1448);
    let mut state = State::default();
    state.ready = true;
    let ann = |id: &str, start: &str| crate::annotations::Annotation {
        version: 1,
        kind: crate::annotations::Kind::Highlight,
        style: Default::default(),
        color: Default::default(),
        id: id.into(),
        book: "book".into(),
        fingerprint: "content".into(),
        range: crate::document::TextRange {
            start: crate::document::Position(start.into()),
            end: crate::document::Position("/b".into()),
        },
        quotation: "Quote".into(),
        created: "2026-11-15".into(),
        chapter: "Chapter".into(),
        note: None,
        provenance: None,
    };
    state.collection.add(ann("h0", "/a"));
    state.collection.add(ann("h1", "/b"));
    // Resolved on pages 2 and 6, at generated pages 1 (offset 0) and 5
    // (offset 7 200 at 1 800 chars/page).
    state.resolved = vec![
        Resolved { index: 0, page: Some(2), last: 2, offset: Some(0) },
        Resolved { index: 1, page: Some(6), last: 6, offset: Some(7_200) },
    ];
    let empty_map = crate::document::PageMap::default();
    let numbering = crate::document::PageNumbering {
        map: &empty_map,
        mode: PageNumbers::Book,
        hidden: crate::reader::hidden::Hidden::none(),
        stable: GeneratedPages::Generated(StablePages { length: 40_000, chars: 1_800 }),
    };
    let view = View::new(&t, screen, &state, numbering, None, None, &[], false, crate::i18n::L10n::default());
    assert_eq!(view.row_subs(), vec![Some("Chapter · p. 1"), Some("Chapter · p. 5")]);
    // A resolved entry with no known offset shows no page, as front
    // matter before the first publisher page already does.
    state.resolved[1].offset = None;
    let view = View::new(&t, screen, &state, numbering, None, None, &[], false, crate::i18n::L10n::default());
    assert_eq!(view.row_subs(), vec![Some("Chapter · p. 1"), Some("Chapter")]);
    // When the resolution ran before the offsets were collected, the text
    // map's batch (by start position) labels the entry instead.
    let name = "stable-pages-late-map";
    remove_store(name);
    let (mut r, _commands) = test_reader(name);
    r.settings.page_numbers = Some(PageNumbers::Book);
    r.pages = 20;
    r.annotations = state;
    test_cx(&t, |cx| r.open_highlights(None, cx));
    let map =
        Arc::new(TextMap { length: 40_000, annotations: [("/b".to_owned(), 7_200)].into(), ..Default::default() });
    test_cx(&t, |cx| r.receive(Reply::TextMap { generation: 1, map }, cx));
    let Overlay::Highlights(view) = &r.overlay else { panic!("notes") };
    assert_eq!(view.row_subs(), vec![Some("Chapter · p. 1"), Some("Chapter · p. 5")]);
    drop(r);
    remove_store(name);
}

#[test]
fn back_pill_labels_use_the_origins_offset() {
    let name = "stable-pages-back";
    remove_store(name);
    let (mut r, _commands) = test_reader(name);
    r.settings.page_numbers = Some(crate::page_layout::PageNumbers::Book);
    let t = Theme::for_dpi(300);
    r.pages = 20;
    place_text_page(&mut r, 7, 7_200);
    test_cx(&t, |cx| {
        r.receive(
            Reply::TextMap { generation: 1, map: Arc::new(TextMap { length: 40_000, ..Default::default() }) },
            cx,
        );
    });
    // The shown page is the origin of the way back; its offset (7 200 at
    // 1 800 chars/page) labels it p. 5, not its screen page.
    let origin = r.here().expect("a shown page");
    assert_eq!(origin.offset, Some(7_200));
    r.back = Some(origin);
    assert!(r.back_label().contains("p. 5"), "back pill: {}", r.back_label());
    // A jump away keeps that origin (and its offset) for the way back.
    r.back = None;
    place_text_page(&mut r, 7, 7_200);
    test_cx(&t, |cx| r.jump_away_to_page(9, cx));
    assert_eq!(r.back.as_ref().and_then(|o| o.offset), Some(7_200), "jump_away keeps the offset");
    // Without an offset (shown before counting) the label falls back
    // gracefully to the plain way back.
    if let Some(p) = r.shown.as_mut() {
        Arc::make_mut(p).offset = None;
    }
    r.bars.text = None;
    let origin = r.here().expect("a shown page");
    assert_eq!(origin.offset, None);
    r.back = Some(origin);
    assert_eq!(r.back_label(), crate::i18n::L10n::english().t("reader-back-previous"));
    drop(r);
    remove_store(name);
}

#[test]
fn page_chars_defaults_and_clamps() {
    let mut s = Settings::default();
    assert_eq!(s.page_chars(), 1_800, "missing reads as the default");
    s.page_chars = Some(1);
    assert_eq!(s.page_chars(), 500);
    s.normalize();
    assert_eq!(s.page_chars, Some(500), "folded into range on read");
    s.page_chars = Some(999_999);
    assert_eq!(s.page_chars(), 5_000);
    s.page_chars = Some(2_500);
    assert_eq!(s.page_chars(), 2_500);
}
