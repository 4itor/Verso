//! Main progress with hidden non-linear ranges: effective switch precedence,
//! delayed `TextMap` redraw + correction save, and reopen fast-path handling.
//! Main pages: finishing on the last main page, the slider over main pages,
//! and the page numbers in Contents, the way back and the KOReader card.
use super::*;
use crate::screens::reader::draw::bar_data;
use crate::store::HiddenSection;

fn page_at(number: usize, progress: u32, offset: Option<u64>) -> Arc<Page> {
    let mut page = (*test_page(1, number)).clone();
    page.progress = progress;
    page.offset = offset;
    Arc::new(page)
}

fn notes_text_map() -> Arc<TextMap> {
    Arc::new(TextMap {
        length: 10_000,
        starts: [("ch2".into(), 4_000), ("notes".into(), 8_000)].into_iter().collect(),
        marked_hidden: vec![(8_000, 10_000)],
        has_non_linear_flows: true,
        ..Default::default()
    })
}

fn open_reader(name: &str, settings: Settings) -> Reader {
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
    r.pages = 10;
    r
}

#[test]
fn effective_switch_is_book_value_else_settings_default() {
    let cases = [
        (false, None, false, 4_000),
        (true, None, true, 5_000),
        (true, Some(false), false, 4_000),
        (false, Some(true), true, 5_000),
    ];
    for (i, (default_hide, book_hide, expected_on, expected_progress)) in cases.into_iter().enumerate() {
        let name = format!("hidden-switch-{i}");
        remove_store(&name);
        let mut settings = with_bars(false, true);
        settings.hide_notes = default_hide;
        let mut r = open_reader(&name, settings);
        r.hide_notes(book_hide);
        assert_eq!(r.effective_hide_notes(), expected_on, "case {i}");
        let t = Theme::for_dpi(300);
        test_cx(&t, |cx| {
            r.receive(Reply::TextMap { generation: 1, map: notes_text_map() }, cx);
        });
        let p = page_at(4, 4_000, Some(4_000));
        r.shown = Some(p);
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
        assert_eq!(d.progress, expected_progress, "case {i}");
        drop(r);
        remove_store(&name);
    }
}

#[test]
fn ranges_arriving_after_first_page_redraw_bars_and_correct_saved_progress() {
    let name = "hidden-textmap-correct";
    remove_store(name);
    let mut settings = with_bars(false, true);
    settings.page_layout.bottom.slots = [None, None, Some(crate::page_layout::BarItem::Percent)];
    settings.page_layout.progress = crate::page_layout::ProgressLine::Off;
    let mut r = open_reader(name, settings);
    r.hide_notes(Some(true));
    let t = Theme::for_dpi(300);

    // First page arrives and is presented/saved before TextMap arrives.
    r.target = 4;
    test_cx(&t, |cx| {
        r.receive(Reply::Page(page_at(4, 4_000, Some(4_000))), cx);
    });
    assert!(r.save_pending);
    r.after_present();
    r.flush_position().unwrap();
    let before = r.store.book("book");
    assert_eq!((before.progress, before.raw_progress), (4_000, None));
    assert!(!r.save_pending);

    // When TextMap arrives with hidden ranges, bars redraw and save_pending is set.
    let (_, redraw) = refreshes(&t, |cx| {
        r.receive(Reply::TextMap { generation: 1, map: notes_text_map() }, cx);
    });
    assert!(redraw, "bars showing Percent must redraw when hidden ranges arrive");
    assert!(r.save_pending, "next save must correct the raw progress saved before ranges arrived");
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
    assert_eq!((d.progress, d.percent()), (5_000, 50));

    // The next present saves main progress alongside raw_progress.
    r.after_present();
    r.flush_position().unwrap();
    let after = r.store.book("book");
    assert_eq!((after.progress, after.raw_progress), (5_000, Some(4_000)));
    drop(r);
    remove_store(name);
}

#[test]
fn reopen_fast_path_first_page_is_not_converted_twice() {
    let name = "hidden-reopen-fast";
    remove_store(name);
    let store = Store::at(std::env::temp_dir().join(format!("verso-{name}-{}", std::process::id())));
    store
        .save_book(
            "book",
            &BookState {
                position: Position("page-4".into()),
                page: 4,
                progress: 5_000,
                raw_progress: Some(4_000),
                hide_notes: Some(true),
                ..Default::default()
            },
        )
        .unwrap();

    // Reopen feeds known_progress from raw_progress (4000), not main progress (5000).
    let saved = store.book("book");
    assert_eq!(saved.raw_progress(), 4_000);
    let mut r = open_reader(name, with_bars(false, true));
    r.hide_notes(saved.hide_notes);
    let t = Theme::for_dpi(300);

    // Fast-path first page has offset = None and raw progress from known_progress.
    r.target = 4;
    test_cx(&t, |cx| {
        r.receive(Reply::Page(page_at(4, saved.raw_progress(), None)), cx);
        r.receive(Reply::TextMap { generation: 1, map: notes_text_map() }, cx);
    });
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
    assert_eq!(d.progress, 5_000, "fast-path progress must convert once (4000 -> 5000), not twice");
    assert_eq!(d.percent(), 50);

    r.after_present();
    r.flush_position().unwrap();
    let resaved = r.store.book("book");
    assert_eq!((resaved.progress, resaved.raw_progress), (5_000, Some(4_000)));
    drop(r);
    remove_store(name);
}

#[test]
fn contents_toggle_appears_only_with_marked_notes() {
    let name = "hidden-contents-visibility";
    remove_store(name);
    let mut r = open_reader(name, with_bars(false, true));
    let t = Theme::for_dpi(300);

    // Without marked non-linear flows, Contents has no toggle.
    test_cx(&t, |cx| {
        r.receive(
            Reply::TextMap { generation: 1, map: Arc::new(TextMap { length: 10_000, ..Default::default() }) },
            cx,
        );
    });
    r.open_contents(&t);
    match &r.overlay {
        Overlay::Contents(c) => assert!(!c.has_hide_notes()),
        _ => panic!("expected Contents overlay"),
    }

    // With marked non-linear flows, Contents shows the toggle.
    test_cx(&t, |cx| {
        r.receive(Reply::TextMap { generation: 1, map: notes_text_map() }, cx);
    });
    r.open_contents(&t);
    match &r.overlay {
        Overlay::Contents(c) => assert!(c.has_hide_notes()),
        _ => panic!("expected Contents overlay"),
    }
    drop(r);
    remove_store(name);
}

#[test]
fn toggling_in_contents_changes_percentage_and_saves_per_book_value() {
    let name = "hidden-contents-toggle";
    remove_store(name);
    let mut r = open_reader(name, with_bars(false, true));
    let t = Theme::for_dpi(300);
    r.target = 4;
    r.shown = Some(page_at(4, 4_000, Some(4_000)));
    test_cx(&t, |cx| {
        r.receive(Reply::TextMap { generation: 1, map: notes_text_map() }, cx);
    });
    assert_eq!(
        bar_data(
            &r.toc,
            &r.metadata,
            &r.page_map,
            r.shown.as_deref(),
            r.target,
            r.pages,
            &r.bars,
            r.stable_pages(),
            crate::i18n::L10n::english()
        )
        .percent(),
        40
    );

    // Toggling on in Contents recounts immediately and marks save_pending.
    r.open_contents(&t);
    let toggle_pos = match &r.overlay {
        Overlay::Contents(c) => c.hide_notes_rect().expect("toggle rect").center(),
        _ => panic!("expected Contents overlay"),
    };
    r.save_pending = false;
    test_cx(&t, |cx| {
        r.on_gesture(Gesture::Down(toggle_pos), cx);
        r.on_gesture(Gesture::Tap(toggle_pos), cx);
    });
    assert!(r.save_pending);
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
    assert_eq!((d.progress, d.percent()), (5_000, 50));

    r.after_present();
    r.flush_position().unwrap();
    let saved = r.store.book("book");
    assert_eq!((saved.hide_notes, saved.progress, saved.raw_progress), (Some(true), 5_000, Some(4_000)));

    // Toggling off restores raw progress and saves Some(false).
    test_cx(&t, |cx| {
        r.on_gesture(Gesture::Down(toggle_pos), cx);
        r.on_gesture(Gesture::Tap(toggle_pos), cx);
    });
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
    assert_eq!((d.progress, d.percent()), (4_000, 40));
    r.after_present();
    r.flush_position().unwrap();
    let saved = r.store.book("book");
    assert_eq!(saved.hide_notes, Some(false));
    drop(r);
    remove_store(name);
}

#[test]
fn open_book_without_own_value_follows_settings_default() {
    let name = "hidden-settings-follow";
    remove_store(name);
    let mut r = open_reader(name, with_bars(false, true));
    let t = Theme::for_dpi(300);
    r.hide_notes(None);
    r.target = 4;
    r.shown = Some(page_at(4, 4_000, Some(4_000)));
    test_cx(&t, |cx| {
        r.receive(Reply::TextMap { generation: 1, map: notes_text_map() }, cx);
    });
    assert_eq!(
        bar_data(
            &r.toc,
            &r.metadata,
            &r.page_map,
            r.shown.as_deref(),
            r.target,
            r.pages,
            &r.bars,
            r.stable_pages(),
            crate::i18n::L10n::english()
        )
        .percent(),
        40
    );

    // Settings default turns on -> open book without own value follows it.
    let mut saved = r.settings.clone();
    saved.hide_notes = true;
    r.save_pending = false;
    r.sync_settings(&saved);
    assert!(r.effective_hide_notes());
    assert!(r.save_pending);
    assert_eq!(
        bar_data(
            &r.toc,
            &r.metadata,
            &r.page_map,
            r.shown.as_deref(),
            r.target,
            r.pages,
            &r.bars,
            r.stable_pages(),
            crate::i18n::L10n::english()
        )
        .percent(),
        50
    );

    // Once the book has its own value, Settings changes no longer override it.
    r.set_hide_notes(false);
    saved.hide_notes = false;
    r.sync_settings(&saved);
    saved.hide_notes = true;
    r.sync_settings(&saved);
    assert!(!r.effective_hide_notes());
    assert_eq!(
        bar_data(
            &r.toc,
            &r.metadata,
            &r.page_map,
            r.shown.as_deref(),
            r.target,
            r.pages,
            &r.bars,
            r.stable_pages(),
            crate::i18n::L10n::english()
        )
        .percent(),
        40
    );
    drop(r);
    remove_store(name);
}

/// A laid-out book of eight pages whose pages 1–2 and 6–7 are notes, with
/// the switch on: main pages 0, 3, 4 and 5. Its label loads from `saved`.
fn notes_reader(name: &str, saved: BookState) -> Reader {
    remove_store(name);
    let mut r = open_reader(name, with_bars(false, false));
    r.store.save_book("book", &saved).unwrap();
    r.finished = saved.finished;
    r.rereading = saved.finished && saved.rereading;
    r.hide_notes(Some(true));
    test_cx(&Theme::for_dpi(150), |cx| {
        r.receive(
            Reply::Opened {
                columns: 1,
                generation: 1,
                metadata: Metadata::default(),
                toc: Default::default(),
                page_map: Default::default(),
                pages: 8,
                current: 0,
                part: 0,
                pdf: None,
                lost: false,
                contents_pending: false,
                flows: vec![0, 1, 1, 0, 0, 0, 1, 1],
                starts: vec![],
            },
            cx,
        );
    });
    r.layout = LayoutState::Idle { trying: false };
    r
}

/// A forward tap, with page `next` (if any) ready to show.
fn tap_forward(r: &mut Reader, theme: &Theme, next: Option<usize>) {
    if let Some(next) = next {
        r.cache.insert(test_page(1, next), (r.target, 0));
    }
    tap_at(r, theme, crate::geom::Point::new(550, 400));
    r.after_present();
}

fn saved_label(r: &mut Reader) -> BookState {
    r.persistence.flush().unwrap();
    r.store.book("book")
}

#[test]
fn the_last_main_page_reads_100_and_finishes_and_later_notes_neither_reread_nor_end() {
    let t = Theme::for_dpi(150);
    let name = "hidden-finish";
    let mut r = notes_reader(name, BookState::default());
    place(&mut r, 4);
    tap_forward(&mut r, &t, Some(5));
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
    assert_eq!((d.page, d.percent(), d.fraction()), (5, 100, 1.0));
    assert!(r.finished && saved_label(&mut r).finished, "the last main page marks the book finished");
    // On into the notes after it: no end sheet.
    tap_forward(&mut r, &t, Some(6));
    assert_eq!(r.shown.as_ref().unwrap().number, 6);
    assert!(matches!(r.overlay, Overlay::None));
    drop(r);

    // A finished book, in the notes after the last main page: a forward
    // turn starts no re-read; past the real last page the end sheet opens.
    let finished = BookState { finished: true, status_at: 100, ..Default::default() };
    let mut r = notes_reader(name, finished);
    place(&mut r, 6);
    tap_forward(&mut r, &t, Some(7));
    assert_eq!(r.shown.as_ref().unwrap().number, 7);
    assert!(matches!(r.overlay, Overlay::None));
    let state = saved_label(&mut r);
    assert!(!r.rereading && state.finished && !state.rereading && state.status_at == 100);
    tap_forward(&mut r, &t, None);
    assert!(matches!(r.overlay, Overlay::End(_)));
    drop(r);
    remove_store(name);
}

#[test]
fn skipping_turns_jump_over_hidden_runs_and_render_the_landing_page_ahead() {
    let t = Theme::for_dpi(150);
    let name = "hidden-skip";
    // Off, turns walk into the notes.
    let mut r = notes_reader(name, BookState::default());
    place(&mut r, 0);
    tap_forward(&mut r, &t, Some(1));
    assert_eq!(r.shown.as_ref().unwrap().number, 1);
    drop(r);

    let mut r = notes_reader(name, BookState::default());
    // Turned on in Settings over the open book, on page 0: page 3 is
    // rendered ahead, and kept when it arrives, so the forward turn over
    // pages 1–2 shows it at once.
    place(&mut r, 0);
    let mut saved = r.settings.clone();
    saved.skip_hidden = true;
    r.sync_settings(&saved);
    assert!(!r.cache.request(3, 0) && r.cache.request(1, 0), "the landing page is the one rendered ahead");
    tap_forward(&mut r, &t, Some(3));
    assert_eq!((r.shown.as_ref().unwrap().number, r.neighbour(true)), (3, Some((4, 0))));
    // Back from 3 lands on 0; back from 0 does nothing.
    place(&mut r, 3);
    assert_eq!(r.neighbour(false), Some((0, 0)));
    place(&mut r, 0);
    assert_eq!(r.neighbour(false), None);
    // Inside the notes, turns walk them and step out onto the next main page.
    place(&mut r, 1);
    tap_forward(&mut r, &t, Some(2));
    tap_forward(&mut r, &t, Some(3));
    assert_eq!(r.shown.as_ref().unwrap().number, 3);
    // After the last main page, the end sheet opens.
    place(&mut r, 5);
    tap_forward(&mut r, &t, None);
    assert!(matches!(r.overlay, Overlay::End(_)) && r.finished);
    drop(r);
    remove_store(name);
}

#[test]
fn the_slider_runs_over_main_pages_and_lands_on_that_main_page() {
    let t = Theme::for_dpi(150);
    let name = "hidden-slider";
    let mut r = notes_reader(name, BookState::default());
    // On a hidden page, the slider sits at the main page after it.
    place(&mut r, 2);
    test_cx(&t, |cx| r.menu(cx));
    let Overlay::Menu(menu) = &r.overlay else { panic!("expected the menu") };
    assert_eq!((menu.progress.value, menu.progress.max), (1.0, 3.0));
    let slider = menu.progress.rect();
    // Main index 1, where the page on screen sits, stays on it, as its label
    // says; main index 2 is page 4; the end of the slider is the last main
    // page, 5.
    for (x, page) in [(slider.x + slider.w / 3, 2), (slider.x + slider.w * 2 / 3, 4), (slider.right() - 4, 5)] {
        tap_at(&mut r, &t, crate::geom::Point::new(x, slider.center().y));
        assert_eq!(r.target, page);
    }
    drop(r);
    remove_store(name);
}

#[test]
fn contents_the_way_back_and_the_koreader_card_show_main_page_numbers() {
    let t = Theme::for_dpi(150);
    let name = "hidden-labels";
    let mut r = notes_reader(name, BookState::default());
    r.bars.text = Some(notes_text_map());
    r.rebuild_hidden();
    let entry =
        |title: &str, page| TocEntry { title: title.into(), level: 1, page, position: Position(title.into()), y: None };
    r.toc = vec![entry("One", 0), entry("Notes", 1), entry("Two", 3)].into();
    place(&mut r, 4);
    r.open_contents(&t);
    let contents = |r: &Reader| match &r.overlay {
        Overlay::Contents(c) => (c.labels().to_vec(), c.position().to_owned()),
        _ => panic!("Contents closed"),
    };
    let label = |s: &str| Some(s.to_owned());
    assert_eq!(contents(&r), (vec![label("1"), label("[1]"), label("2")], "p. 3 / 4".into()));
    // Counting the notes again renumbers the open Contents.
    r.set_hide_notes(false);
    assert_eq!(contents(&r), (vec![label("1"), label("2"), label("4")], "p. 5 / 8".into()));
    r.set_hide_notes(true);
    r.overlay = Overlay::None;

    // The way back, to a main page and to a note page; highlights keep raw numbers.
    for (page, back) in [(3, "Back to p. 2 · Two"), (2, "Back to p. [2] · Notes")] {
        r.back = Some(Origin { position: Position::default(), page, generation: 1, offset: None });
        assert_eq!(r.back_label(), back);
    }
    assert_eq!(r.notes_numbering().point_label(3, None).as_deref(), Some("4"));

    // KOReader at 60% of the book: page 4, the third main page, and 75% of
    // the main text.
    place(&mut r, 0);
    r.offer = offer::Check::new(&BookState::default(), true);
    r.offer.shown(1, 0);
    let progress = crate::koreader::Progress {
        position: Position::default(),
        percent: 0.6,
        status: crate::koreader::Status::Reading,
        modified: 100,
        status_day: None,
    };
    test_cx(&t, |cx| r.koreader_checked(Ok(Some((crate::koreader::OnOpen::Offer, progress))), cx));
    assert_eq!(r.offer.card().expect("the card is up").title, "KOReader: p. 3 · 75%");
    drop(r);
    remove_store(name);
}

/// A laid-out book of ten pages, chapters on pages 0 and 4 and an appendix
/// on page 8 (text offsets 0, 4 000 and 8 000 of 10 000), on page 4, with
/// `saved`'s left-out sections.
fn sections_reader(name: &str, saved: BookState) -> Reader {
    remove_store(name);
    let mut r = open_reader(name, with_bars(false, false));
    r.store.save_book("book", &saved).unwrap();
    r.hidden_sections(saved.hidden_sections);
    let entry =
        |title: &str, page| TocEntry { title: title.into(), level: 1, page, position: Position(title.into()), y: None };
    let t = Theme::for_dpi(150);
    test_cx(&t, |cx| {
        r.receive(
            Reply::Opened {
                columns: 1,
                generation: 1,
                metadata: Metadata::default(),
                toc: vec![
                    entry("one", 0),
                    entry("two", 4),
                    entry("appendix", 8),
                    // Not in the text map: an entry with no place in the text.
                    TocEntry { level: 2, ..entry("nowhere", 9) },
                ]
                .into(),
                page_map: Default::default(),
                pages: 10,
                current: 4,
                part: 0,
                pdf: None,
                lost: false,
                contents_pending: false,
                flows: Vec::new(),
                starts: vec![],
            },
            cx,
        );
    });
    r.layout = LayoutState::Idle { trying: false };
    r.target = 4;
    r.shown = Some(page_at(4, 4_000, Some(4_000)));
    let starts = [("one", 0), ("two", 4_000), ("appendix", 8_000)];
    let map = TextMap {
        length: 10_000,
        starts: starts.into_iter().map(|(p, o)| (p.into(), o)).collect(),
        ..Default::default()
    };
    test_cx(&t, |cx| r.receive(Reply::TextMap { generation: 1, map: Arc::new(map) }, cx));
    r
}

/// The level-1 entry at `position`, as stored.
fn section(position: &str) -> HiddenSection {
    HiddenSection { position: position.into(), level: 1 }
}

/// Percentage, page total and characters left in the book on page 4.
fn counts(r: &Reader) -> (u32, String, Option<u64>) {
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
    (d.percent(), r.bars.hidden.label(4, 10), d.chars_left(false))
}

#[test]
fn a_left_out_chapter_is_out_of_the_counts_until_counted_in_again() {
    let name = "hidden-sections";
    let mut r = sections_reader(name, BookState::default());
    let generation = r.cache.generation;
    let appendix = section("appendix");
    assert_eq!(counts(&r), (40, "5 / 10".into(), Some(6_000)));

    assert!(r.set_section_hidden(&appendix, true));
    assert_eq!(counts(&r), (50, "5 / 8".into(), Some(4_000)));
    assert!(r.save_pending && r.cache.generation == generation, "recounted with no relayout");
    // Leaving it out again stores nothing new; an entry not in the Contents
    // (or not at that level), or with no place in the text, isn't stored.
    for refused in [appendix.clone(), section("gone"), HiddenSection { level: 2, ..section("appendix") }] {
        assert!(!r.set_section_hidden(&refused, true), "{refused:?}");
    }
    assert!(!r.set_section_hidden(&HiddenSection { level: 2, ..section("nowhere") }, true));
    r.after_present();
    r.flush_position().unwrap();
    let saved = r.store.book("book");
    assert_eq!(
        (saved.hidden_sections, saved.progress, saved.raw_progress),
        (vec![appendix.clone()], 5_000, Some(4_000))
    );

    // On a relayout whose Reply::Page arrives and presents before a pending
    // Contents, Reply::Contents refreshes an open menu slider and re-arms
    // save_pending so main progress replaces the raw save.
    let t = Theme::for_dpi(150);
    let toc = r.toc.clone();
    r.relayout();
    test_cx(&t, |cx| {
        r.menu(cx);
        r.receive(
            Reply::Opened {
                columns: 1,
                generation: r.cache.generation,
                metadata: Metadata::default(),
                toc: Default::default(),
                page_map: Default::default(),
                pages: 10,
                current: 4,
                part: 0,
                pdf: None,
                lost: false,
                contents_pending: true,
                flows: Vec::new(),
                starts: vec![],
            },
            cx,
        );
        let mut page = (*page_at(4, 4_000, Some(4_000))).clone();
        page.generation = r.cache.generation;
        r.receive(Reply::Page(Arc::new(page)), cx);
    });
    r.after_present();
    r.flush_position().unwrap();
    assert_eq!(r.store.book("book").progress, 4_000, "raw progress saved while Contents were pending");
    assert!(!r.save_pending);
    if let Overlay::Menu(menu) = &r.overlay {
        assert_eq!((menu.progress.value, menu.progress.max), (4.0, 9.0));
    } else {
        panic!("expected the menu");
    }
    test_cx(&t, |cx| {
        r.receive(Reply::Contents { generation: r.cache.generation, toc }, cx);
    });
    assert!(r.save_pending, "Reply::Contents must re-save main progress");
    if let Overlay::Menu(menu) = &r.overlay {
        assert_eq!((menu.progress.value, menu.progress.max), (4.0, 7.0));
    }
    r.overlay = Overlay::None;
    r.after_present();
    r.flush_position().unwrap();
    let saved = r.store.book("book");
    assert_eq!((saved.progress, saved.raw_progress), (5_000, Some(4_000)));

    assert!(r.set_section_hidden(&appendix, false));
    assert_eq!(counts(&r), (40, "5 / 10".into(), Some(6_000)));
    r.after_present();
    r.flush_position().unwrap();
    let saved = r.store.book("book");
    assert_eq!((saved.hidden_sections, saved.progress, saved.raw_progress), (vec![], 4_000, None));
    drop(r);
    remove_store(name);
}

#[test]
fn a_left_out_entry_that_no_longer_resolves_is_ignored_and_dropped_at_the_next_save() {
    let name = "hidden-sections-gone";
    let saved = BookState { hidden_sections: vec![section("gone"), section("appendix")], ..Default::default() };
    let mut r = sections_reader(name, saved);
    assert_eq!(counts(&r), (50, "5 / 8".into(), Some(4_000)));
    assert_eq!(r.store.book("book").hidden_sections, [section("gone"), section("appendix")], "no write of its own");
    r.after_present();
    r.flush_position().unwrap();
    assert_eq!(r.store.book("book").hidden_sections, [section("appendix")]);
    drop(r);
    remove_store(name);
}

fn open_contents(r: &Reader) -> &crate::screens::contents::Contents {
    match &r.overlay {
        Overlay::Contents(c) => c,
        _ => panic!("Contents closed"),
    }
}

/// Long-presses the Contents entry `title` and chooses the menu's one item,
/// which must read `item`.
fn choose_on_entry(r: &mut Reader, t: &Theme, title: &str, item: &str) {
    let p = open_contents(r).entry_rect(title).expect("on this page").center();
    test_cx(t, |cx| {
        for g in [Gesture::Down(p), Gesture::LongPress(p), Gesture::End(p)] {
            r.on_gesture(g, cx);
        }
    });
    let items = open_contents(r).popup_items(t);
    let [(label, rect)] = &items[..] else { panic!("one item, not {items:?}") };
    assert_eq!(label, item);
    tap_at(r, t, rect.center());
    assert!(!open_contents(r).has_popup());
}

#[test]
fn the_contents_menu_leaves_an_entry_out_and_counts_it_in_again_except_in_pdfs() {
    let name = "hidden-sections-menu";
    let t = Theme::for_dpi(150);
    let mut r = sections_reader(name, BookState::default());
    r.open_contents(&t);
    choose_on_entry(&mut r, &t, "appendix", "Leave out of progress");
    assert_eq!(counts(&r), (50, "5 / 8".into(), Some(4_000)));
    assert!(open_contents(&r).dimmed("appendix") && !open_contents(&r).dimmed("two"));
    // Reopened, the mark comes from the book's list.
    r.open_contents(&t);
    assert!(open_contents(&r).dimmed("appendix"));
    choose_on_entry(&mut r, &t, "appendix", "Count in progress");
    assert_eq!(counts(&r), (40, "5 / 10".into(), Some(6_000)));
    assert!(!open_contents(&r).dimmed("appendix"));

    // A PDF's Contents offers no menu, and a PDF counts every page.
    assert!(r.set_section_hidden(&section("appendix"), true));
    r.pdf = Some(Default::default());
    r.rebuild_hidden();
    assert_eq!(r.bars.hidden.label(4, 10), "5 / 10");
    assert_eq!(r.hidden_sections, [section("appendix")], "kept for the book");
    r.open_contents(&t);
    let p = open_contents(&r).entry_rect("appendix").unwrap().center();
    test_cx(&t, |cx| {
        for g in [Gesture::Down(p), Gesture::LongPress(p), Gesture::End(p)] {
            r.on_gesture(g, cx);
        }
    });
    assert!(!open_contents(&r).has_popup());
    drop(r);
    remove_store(name);
}
