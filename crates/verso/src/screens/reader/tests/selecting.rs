//! Selecting text: the selection, the dictionary card, the passage bar
//! and highlight styles.

use super::*;

#[test]
fn extension_bar_never_takes_a_selection_handle_or_a_drag_through_its_strip() {
    use crate::{
        document::{Selection, TextRange},
        geom::{Point, Rect},
    };
    let (mut r, _commands) = test_reader("extension-handle");
    let theme = Theme::for_dpi(150);
    r.pages = 10;
    r.target = 2;
    r.layout = LayoutState::Idle { trying: false };
    r.shown = Some(test_page(1, 2));
    // The last line ends 12 mm above the bottom, so its end handle sits inside the 13 mm bar.
    let line = Rect::new(100, r.screen.h - theme.mm(12.0) - 30, 200, 30);
    r.selection.selected = Some(Selection {
        range: TextRange { start: Position("a".into()), end: Position("b".into()) },
        text: "two words".into(),
        rects: vec![line],
        start_page: 2,
        start_visible: true,
        end_visible: true,
        start_rtl: false,
        end_rtl: false,
        context: None,
        offset: None,
    });
    r.selection.extend();
    r.extension = Some(annotations::ExtendBar::new(&theme, r.screen, L10n::default(), false));
    let handle = Point::new(line.right(), line.bottom() + theme.mm(1.2));
    test_cx(&theme, |cx| {
        r.on_gesture(Gesture::Down(handle), cx);
    });
    assert!(r.selection.adjusting(Gesture::Move(handle), &theme, None), "the handle was grabbed");
    // Dragging on through the strip and lifting there still reaches the selection.
    let low = Point::new(handle.x, r.screen.h - theme.mm(2.0));
    test_cx(&theme, |cx| {
        r.on_gesture(Gesture::Move(low), cx);
        r.on_gesture(Gesture::End(low), cx);
    });
    assert!(!r.selection.adjusting(Gesture::Move(low), &theme, None), "the drag ended");
    // A touch that starts on the bar itself still belongs to the bar.
    let blank = Point::new(10, r.screen.h - theme.mm(2.0));
    test_cx(&theme, |cx| {
        r.on_gesture(Gesture::Down(blank), cx);
    });
    assert!(!r.selection.adjusting(Gesture::Move(blank), &theme, None));
}

#[test]
fn the_dictionary_card_acts_on_the_book_selection_and_yields_handles_beside_it() {
    use crate::{
        document::{Selection, TextRange},
        geom::{Point, Rect},
    };
    let theme = Theme::for_dpi(150);
    let (mut r, commands) = test_reader("lookup-actions");
    r.pages = 10;
    r.target = 2;
    r.layout = LayoutState::Idle { trying: false };
    r.shown = Some(test_page(1, 2));
    let word = Rect::new(100, 100, 120, 30);
    let open_at = |r: &mut Reader, word: Rect| {
        r.selection.clear();
        r.extension = None;
        r.selection.selected = Some(Selection {
            range: TextRange { start: Position("a".into()), end: Position("b".into()) },
            text: "word".into(),
            rects: vec![word],
            start_page: 2,
            start_visible: true,
            end_visible: true,
            start_rtl: false,
            end_rtl: false,
            context: None,
            offset: None,
        });
        test_cx(&theme, |cx| r.lookup("word", Tab::Dictionary, cx));
        let Overlay::Lookup(lookup) = &r.overlay else { panic!("no lookup") };
        lookup.rect(&theme)
    };
    let open = |r: &mut Reader| open_at(r, word);
    let tap = |r: &mut Reader, p: crate::geom::Point| {
        test_cx(&theme, |cx| {
            r.on_gesture(Gesture::Down(p), cx);
            r.on_gesture(Gesture::Tap(p), cx);
        })
    };
    let action = |r: &Reader, i| match &r.overlay {
        Overlay::Lookup(lookup) => lookup.action_point(i),
        _ => panic!("no lookup"),
    };
    // By default the card opens at full height at the bottom.
    let card = open(&mut r);
    assert_eq!(card, Rect::new(0, 800 - 800 * 4 / 5, 600, 800 * 4 / 5));
    assert!(card.intersect(&word).is_none());
    // Highlight can't save before annotations are ready: the card stays.
    let p = action(&r, 0);
    tap(&mut r, p);
    assert!(matches!(r.overlay, Overlay::Lookup(_)));
    assert!(r.selection.selected.is_some());
    // Extend goes straight to extending the book selection.
    let p = action(&r, 3);
    tap(&mut r, p);
    assert!(matches!(r.overlay, Overlay::None));
    assert!(r.selection.extending && r.extension.is_some());
    // Search opens book search for the query.
    open(&mut r);
    let p = action(&r, 2);
    tap(&mut r, p);
    assert!(matches!(r.overlay, Overlay::Search(_)));
    assert_eq!(r.search.query, "word");
    assert!(commands.try_iter().any(|c| matches!(c, Command::Search { query, .. } if query == "word")));
    // A handle beside the card closes it and drags the selection.
    open(&mut r);
    let handle = Point::new(word.right(), word.bottom() + theme.mm(1.2));
    assert!(!card.contains(handle));
    test_cx(&theme, |cx| {
        r.on_gesture(Gesture::Down(handle), cx);
    });
    assert!(matches!(r.overlay, Overlay::None));
    assert!(r.selection.adjusting(Gesture::Move(handle), &theme, None), "the handle was grabbed");
    let to = Point::new(400, 300);
    test_cx(&theme, |cx| {
        r.on_gesture(Gesture::Move(to), cx);
        r.on_gesture(Gesture::End(to), cx);
    });
    assert!(
        commands.try_iter().any(|c| matches!(c, Command::Select { query: SelectionQuery::Extend { .. }, .. })),
        "the drag extends the selection"
    );
    // Elsewhere outside the card, a tap closes it and drops the selection.
    open(&mut r);
    tap(&mut r, Point::new(500, 120));
    assert!(matches!(r.overlay, Overlay::None));
    assert!(r.selection.selected.is_none());
    // With both settings off, a compact card stands away from the word.
    // ⤡ collapses the card, and the next one opens compact.
    open(&mut r);
    let p = match &r.overlay {
        Overlay::Lookup(lookup) => lookup.expand_point(),
        _ => panic!("no lookup"),
    };
    tap(&mut r, p);
    assert!(!r.store.settings().dictionary_expanded);
    assert_eq!(open(&mut r).bottom(), 800);
    assert!(open(&mut r).h < 800 / 2 + 100);
    // The text follows the book's size until one is chosen on the card.
    r.settings.typography.size_pt = 28.0;
    open(&mut r);
    let size = |r: &Reader| match &r.overlay {
        Overlay::Lookup(lookup) => (lookup.text_size().pt(), lookup.size_points()),
        _ => panic!("no lookup"),
    };
    let (pt, (aa, _)) = size(&r);
    assert_eq!(pt, 14);
    tap(&mut r, aa);
    let more = size(&r).1.1.unwrap()[1];
    tap(&mut r, more);
    assert_eq!(r.store.settings().dictionary_size_pt, Some(15));
    open(&mut r);
    assert_eq!(size(&r).0, 15);
    // Dictionaries, opened over the card, changes it there too.
    r.store.update_settings(|s| s.dictionary_size_pt = None).unwrap();
    test_cx(&theme, |cx| r.on_return(cx));
    assert_eq!(size(&r).0, (r.settings.typography.companion_pt()));
    // Not kept at the bottom, a compact card stands away from the word.
    let mut settings = r.store.settings();
    settings.dictionary_at_bottom = false;
    r.store.save_settings(&settings).unwrap();
    let low = Rect::new(100, 600, 120, 30);
    let card = open_at(&mut r, low);
    assert!(card.y == 0 && card.intersect(&low).is_none(), "{card:?}");
}

#[test]
fn a_long_press_stays_offline_and_sleeping_or_closing_drops_online_lookups() {
    use crate::{
        document::{Selection, TextRange},
        geom::{Point, Rect},
        online::Service,
        platform::wifi::Link,
    };
    use std::sync::{Arc, Condvar, Mutex};
    let theme = Theme::for_dpi(150);
    let server = crate::net::tests::Server::start(vec![]);
    // Reading the link, which each request starts with, waits for the gate.
    let gate = Arc::new((Mutex::new((false, 0)), Condvar::new()));
    let read = gate.clone();
    let link = move || {
        let mut state = read.0.lock().unwrap();
        state.1 += 1;
        while !state.0 {
            state = read.1.wait(state).unwrap();
        }
        Ok(Link::Connected)
    };
    let service = Service::for_test(&server.base, Duration::from_secs(5), Box::new(link));
    let wait_until = |done: &dyn Fn() -> bool| {
        let deadline = Instant::now() + Duration::from_secs(5);
        while !done() {
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(2));
        }
    };
    let (mut r, commands) = test_reader("lookup-cancel");
    r.store = r.store.clone().with_online(service.clone());
    r.pages = 10;
    r.target = 2;
    r.layout = LayoutState::Idle { trying: false };
    r.shown = Some(test_page(1, 2));
    let word = Selection {
        range: TextRange { start: Position("a".into()), end: Position("b".into()) },
        text: "word".into(),
        rects: vec![Rect::new(100, 100, 120, 30)],
        start_page: 2,
        start_visible: true,
        end_visible: true,
        start_rtl: false,
        end_rtl: false,
        context: None,
        offset: None,
    };
    let long = Selection { text: "字".repeat(LONGEST_WORD + 1), ..word.clone() };
    let settings = Settings { translate_language: Some("de".into()), ..r.store.settings() };
    r.store.save_settings(&settings).unwrap();
    for (i, (selected, close)) in [(&word, false), (&word, true), (&long, true)].into_iter().enumerate() {
        // A long press asks nothing online: it opens the card on
        // Dictionary, or the bar for a long passage without spaces.
        let p = selected.rects[0].center();
        test_cx(&theme, |cx| {
            r.on_gesture(Gesture::Down(p), cx);
            r.on_gesture(Gesture::LongPress(p), cx);
            r.on_gesture(Gesture::End(p), cx);
        });
        let request = commands
            .try_iter()
            .find_map(|c| if let Command::Select { request, .. } = c { Some(request) } else { None })
            .expect("a selection request");
        test_cx(&theme, |cx| r.receive(Reply::Selection { request, result: Ok(Some(selected.clone())) }, cx));
        assert_eq!((gate.0.lock().unwrap().1, service.threads()), (i, 0), "no online request");
        let online = match &r.overlay {
            Overlay::Lookup(lookup) if selected.text == word.text => {
                assert_eq!(lookup.tab(), Tab::Dictionary);
                lookup.tab_point(Tab::Wikipedia)
            }
            Overlay::SelectionActions(bar) if selected.text == long.text => {
                bar.cell(SelectionAction::Translate).center()
            }
            _ => panic!("no lookup or passage bar"),
        };
        // The online tab's request is under way when the card goes.
        test_cx(&theme, |cx| {
            r.on_gesture(Gesture::Down(online), cx);
            r.on_gesture(Gesture::Tap(online), cx);
        });
        wait_until(&|| gate.0.lock().unwrap().1 == i + 1);
        if close {
            let outside = Point::new(500, 20);
            test_cx(&theme, |cx| {
                r.on_gesture(Gesture::Down(outside), cx);
                r.on_gesture(Gesture::Tap(outside), cx);
            });
        } else {
            r.on_sleep();
        }
        assert!(matches!(r.overlay, Overlay::None));
        gate.0.lock().unwrap().0 = true;
        gate.1.notify_all();
        wait_until(&|| service.threads() == 0);
        gate.0.lock().unwrap().0 = false;
        assert!(server.requests.lock().unwrap().is_empty(), "it never reached the network");
    }
}

#[test]
fn the_highlight_follows_each_dictionarys_match_and_a_drag_looks_up_the_passage_alone() {
    use crate::{
        document::{ContextUnit, LookupContext, Selection, TextRange},
        geom::Rect,
    };
    let theme = Theme::for_dpi(150);
    let (mut r, commands) = test_reader("lookup-fit");
    // Dictionary a has the phrase, b the word alone.
    r.store.save_dictionary_folders(&[]).unwrap();
    std::fs::create_dir_all(r.store.dictionary_dir()).unwrap();
    for (name, word) in [("a", "in spite of"), ("b", "in")] {
        let path = r.store.dictionary_dir().join(name);
        let mut idx = word.as_bytes().to_vec();
        idx.extend_from_slice(&[0, 0, 0, 0, 0, 0, 0, 0, 7]);
        std::fs::write(path.with_extension("idx"), &idx).unwrap();
        std::fs::write(path.with_extension("dict"), b"meaning").unwrap();
        let ifo = format!(
            "StarDict's dict ifo file\nversion=2.4.2\nbookname={name}\nwordcount=1\nidxfilesize={}\nsametypesequence=m\n",
            idx.len()
        );
        std::fs::write(path.with_extension("ifo"), ifo).unwrap();
    }
    r.pages = 10;
    r.target = 2;
    r.layout = LayoutState::Idle { trying: false };
    r.shown = Some(test_page(1, 2));
    let at = |name: &str| Position(name.into());
    let unit = |i: usize, span| ContextUnit {
        span,
        range: TextRange { start: at(&format!("{i}")), end: at(&format!("{i}e")) },
    };
    let context = LookupContext {
        text: "in spite of the".into(),
        units: vec![unit(0, 0..2), unit(1, 3..8), unit(2, 9..11), unit(3, 12..15)],
        anchor: 0,
    };
    let word = Selection {
        range: TextRange { start: at("0"), end: at("0e") },
        text: "in".into(),
        rects: vec![Rect::new(100, 100, 40, 30)],
        start_page: 2,
        start_visible: true,
        end_visible: true,
        start_rtl: false,
        end_rtl: false,
        context: Some(context),
        offset: None,
    };
    let select = |commands: &std::sync::mpsc::Receiver<Command>| {
        commands
            .try_iter()
            .find_map(|c| if let Command::Select { request, query } = c { Some((request, query)) } else { None })
    };
    // Waits for the card's search, then draws, which fits the highlight.
    let settle = |r: &mut Reader| {
        let deadline = Instant::now() + Duration::from_secs(5);
        while !matches!(&r.overlay, Overlay::Lookup(lookup) if lookup.searched()) {
            assert!(Instant::now() < deadline, "no lookup reply");
            test_cx(&theme, |cx| r.on_background(cx));
            std::thread::sleep(Duration::from_millis(2));
        }
        draw_reader(r, &theme);
    };
    let shown = |r: &Reader| match &r.overlay {
        Overlay::Lookup(lookup) => lookup.shown_query().to_owned(),
        _ => panic!("no lookup"),
    };
    // A long-pressed word opens the card with its context.
    let p = word.rects[0].center();
    test_cx(&theme, |cx| {
        r.on_gesture(Gesture::Down(p), cx);
        r.on_gesture(Gesture::LongPress(p), cx);
        r.on_gesture(Gesture::End(p), cx);
    });
    let (request, _) = select(&commands).expect("a word request");
    test_cx(&theme, |cx| r.receive(Reply::Selection { request, result: Ok(Some(word.clone())) }, cx));
    settle(&mut r);
    assert_eq!(shown(&r), "in spite of");
    // The highlight grows to the phrase: its range and text at once, its
    // rectangles from the engine, keeping the context.
    let (request, query) = select(&commands).expect("the phrase's geometry");
    let phrase = TextRange { start: at("0"), end: at("2e") };
    assert!(matches!(&query, SelectionQuery::Geometry(range) if *range == phrase), "{query:?}");
    assert_eq!(r.selection.selected.as_ref().map(|s| s.text.as_str()), Some("in spite of"));
    let wide = vec![Rect::new(100, 100, 160, 30)];
    let geometry =
        Selection { text: String::new(), rects: wide.clone(), context: None, range: phrase.clone(), ..word.clone() };
    test_cx(&theme, |cx| r.receive(Reply::Selection { request, result: Ok(Some(geometry.clone())) }, cx));
    let selected = r.selection.selected.clone().unwrap();
    assert_eq!((selected.text.as_str(), &selected.range, &selected.rects), ("in spite of", &phrase, &wide));
    assert!(selected.context.is_some());
    draw_reader(&mut r, &theme);
    assert!(select(&commands).is_none(), "fitted once");
    // Switching to the dictionary that has the word alone shrinks it back.
    if let Overlay::Lookup(lookup) = &mut r.overlay {
        lookup.show_match(1);
    }
    draw_reader(&mut r, &theme);
    assert_eq!(shown(&r), "in");
    let (request, query) = select(&commands).expect("the word's geometry");
    assert!(matches!(&query, SelectionQuery::Geometry(range) if *range == word.range), "{query:?}");
    assert_eq!(r.selection.selected.as_ref().map(|s| s.text.as_str()), Some("in"));
    // If the engine finds nothing there, the range and text go back to
    // the rectangles still shown.
    test_cx(&theme, |cx| r.receive(Reply::Selection { request, result: Ok(None) }, cx));
    let selected = r.selection.selected.clone().unwrap();
    assert_eq!((selected.text.as_str(), &selected.range, &selected.rects), ("in spite of", &phrase, &wide));
    // A dragged selection has no context: the passage alone, as it is.
    r.overlay = Overlay::None;
    r.selection.clear();
    r.selection.selected = Some(Selection { context: None, ..word.clone() });
    test_cx(&theme, |cx| r.lookup("in", Tab::Dictionary, cx));
    settle(&mut r);
    assert_eq!(shown(&r), "in");
    assert!(select(&commands).is_none());
    // A fitted phrase looked up again (Extend, Done, Dict) stays as it is:
    // its context is for the word it grew from.
    r.overlay = Overlay::None;
    r.selection.clear();
    r.selection.selected = Some(Selection { text: "in spite of".into(), range: phrase.clone(), ..word.clone() });
    test_cx(&theme, |cx| r.lookup("in spite of", Tab::Dictionary, cx));
    settle(&mut r);
    assert_eq!(shown(&r), "in spite of");
    assert!(select(&commands).is_none(), "the phrase stays selected");
    drop(r);
    remove_store("lookup-fit");
}

#[test]
fn the_passage_bar_floats_beside_the_passage_and_yields_its_handles() {
    use crate::{
        document::{Selection, TextRange},
        geom::{Point, Rect},
    };
    let theme = Theme::for_dpi(150);
    let (mut r, commands) = test_reader("passage-bar");
    r.pages = 10;
    r.target = 2;
    r.layout = LayoutState::Idle { trying: false };
    r.shown = Some(test_page(1, 2));
    let lines = [Rect::new(60, 200, 480, 30), Rect::new(60, 230, 200, 30)];
    let open = |r: &mut Reader| {
        r.selection.clear();
        r.selection.selected = Some(Selection {
            range: TextRange { start: Position("a".into()), end: Position("b".into()) },
            text: "two words".into(),
            rects: lines.to_vec(),
            start_page: 2,
            start_visible: true,
            end_visible: true,
            start_rtl: false,
            end_rtl: false,
            context: None,
            offset: None,
        });
        test_cx(&theme, |cx| r.open_passage_actions(cx));
        let Overlay::SelectionActions(bar) = &r.overlay else { panic!("no passage bar") };
        bar.rect()
    };
    let tap = |r: &mut Reader, p: crate::geom::Point| {
        test_cx(&theme, |cx| {
            r.on_gesture(Gesture::Down(p), cx);
            r.on_gesture(Gesture::Tap(p), cx);
        })
    };
    let bar = open(&mut r);
    assert_eq!(bar.y, lines[1].bottom() + theme.mm(4.5), "below the passage, clear of its handles");
    // The end handle beside the bar closes it and drags the selection.
    let handle = Point::new(lines[1].right(), lines[1].bottom() + theme.mm(1.2));
    assert!(!bar.contains(handle));
    test_cx(&theme, |cx| {
        r.on_gesture(Gesture::Down(handle), cx);
    });
    assert!(matches!(r.overlay, Overlay::None));
    assert!(r.selection.adjusting(Gesture::Move(handle), &theme, None), "the handle was grabbed");
    let to = Point::new(400, 300);
    test_cx(&theme, |cx| {
        r.on_gesture(Gesture::Move(to), cx);
        r.on_gesture(Gesture::End(to), cx);
    });
    assert!(
        commands.try_iter().any(|c| matches!(c, Command::Select { query: SelectionQuery::Extend { .. }, .. })),
        "the drag extends the selection"
    );
    // Dict looks the passage up.
    open(&mut r);
    let dict = match &r.overlay {
        Overlay::SelectionActions(bar) => bar.cell(SelectionAction::Dictionary).center(),
        _ => unreachable!(),
    };
    tap(&mut r, dict);
    assert!(matches!(&r.overlay, Overlay::Lookup(lookup) if lookup.tab() == Tab::Dictionary));
    // Translate opens the card on its tab.
    open(&mut r);
    let translate = match &r.overlay {
        Overlay::SelectionActions(bar) => bar.cell(SelectionAction::Translate).center(),
        _ => unreachable!(),
    };
    tap(&mut r, translate);
    assert!(matches!(&r.overlay, Overlay::Lookup(lookup) if lookup.tab() == Tab::Translate));
    // A tap elsewhere dismisses the bar and the selection.
    open(&mut r);
    tap(&mut r, Point::new(300, 700));
    assert!(matches!(r.overlay, Overlay::None));
    assert!(r.selection.selected.is_none());
    // A long-press on Highlight opens the style picker: a tap elsewhere
    // returns to the bar with the selection kept, and a style saves the
    // highlight with the remembered colour and is remembered.
    use crate::annotations::{Color, Style};
    let book = crate::library::selection_tests::book(1);
    r.annotations.service =
        Some(crate::annotations::worker::Worker::new(r.store.clone(), book, r.worker.waker(), None));
    r.annotations.ready = true;
    open(&mut r);
    let picker = |r: &Reader| match &r.overlay {
        Overlay::SelectionActions(bar) => bar.picker().map(|p| p.style_rect(Style::Strikethrough).center()),
        _ => panic!("no passage bar"),
    };
    let highlight = match &r.overlay {
        Overlay::SelectionActions(bar) => bar.cell(SelectionAction::Highlight).center(),
        _ => unreachable!(),
    };
    let hold = |r: &mut Reader| {
        test_cx(&theme, |cx| {
            for g in [Gesture::Down(highlight), Gesture::LongPress(highlight), Gesture::End(highlight)] {
                r.on_gesture(g, cx);
            }
        })
    };
    hold(&mut r);
    assert!(picker(&r).is_some());
    let (away, mut redrawn) = (Point::new(300, 700), false);
    test_cx(&theme, |cx| {
        r.on_gesture(Gesture::Down(away), cx);
        r.on_gesture(Gesture::Tap(away), cx);
        redrawn = *cx.needs_redraw;
    });
    assert!(picker(&r).is_none() && r.selection.selected.is_some() && redrawn, "back to the bar");
    hold(&mut r);
    let strikethrough = picker(&r).expect("the style picker");
    tap(&mut r, strikethrough);
    assert!(matches!(r.overlay, Overlay::None));
    let saved = r.annotations.collection.records.last().unwrap();
    assert_eq!((saved.style, saved.color), (Style::Strikethrough, Color::Yellow));
    assert_eq!(r.store.settings().highlight.style, Style::Strikethrough);
    r.annotations.service = None;
    let _ = std::fs::remove_dir_all(settings_path(&r).parent().unwrap());
}

#[test]
fn extending_hides_search_controls_offers_passage_actions_on_done_and_restores_them_on_cancel() {
    use crate::{
        document::{Selection, TextRange},
        gfx::{Canvas, IconRenderer, TextRenderer},
    };
    let (mut r, _commands) = test_reader("extension-bars");
    let theme = Theme::for_dpi(150);
    r.pages = 10;
    r.target = 2;
    r.layout = LayoutState::Idle { trying: false };
    r.shown = Some(test_page(1, 2));
    r.search_bar = Some(SearchBar::new(&theme, r.screen, L10n::default()));
    r.search.query = "search".into();
    r.selection.selected = Some(Selection {
        range: TextRange { start: Position("a".into()), end: Position("b".into()) },
        text: "two words".into(),
        rects: vec![],
        start_page: 2,
        start_visible: true,
        end_visible: true,
        start_rtl: false,
        end_rtl: false,
        context: None,
        offset: None,
    });
    r.selection.extend();
    r.extension = Some(annotations::ExtendBar::new(&theme, r.screen, L10n::default(), false));
    let mut canvas = Canvas::new(600, 800);
    let mut text = TextRenderer::new();
    let mut icons = IconRenderer::default();
    let mut hints = vec![];
    let mut draw = |r: &mut Reader| {
        r.draw(&mut DrawCx::english(&mut canvas, &mut text, &mut icons, &theme, &mut hints));
        canvas.gray_data().to_vec()
    };
    let extending = draw(&mut r);
    let search_bar = r.search_bar.take();
    assert_eq!(extending, draw(&mut r), "search controls cannot cover the active extension controls");
    r.search_bar = search_bar;
    // Done, the third button, ends extending with the passage still
    // selected and opens the usual passage actions for it.
    let gap = theme.mm(2.0);
    let w = (r.screen.w - 2 * theme.margin - 3 * gap) / 4;
    let done = crate::geom::Point::new(theme.margin + 2 * (w + gap) + w / 2, r.screen.h - theme.mm(10.0));
    test_cx(&theme, |cx| {
        r.on_gesture(Gesture::Down(done), cx);
        r.on_gesture(Gesture::Tap(done), cx);
    });
    assert!(matches!(r.overlay, Overlay::SelectionActions(_)));
    assert!(!r.selection.extending && r.extension.is_none());
    assert_eq!(r.selection.selected.as_ref().map(|s| s.text.as_str()), Some("two words"));
    r.overlay = Overlay::None;
    r.selection.extend();
    r.extension = Some(annotations::ExtendBar::new(&theme, r.screen, L10n::default(), false));
    // Cancel is the fourth extension button, at the right end of the strip.
    let p = crate::geom::Point::new(530, r.screen.h - theme.mm(10.0));
    test_cx(&theme, |cx| {
        r.on_gesture(Gesture::Down(p), cx);
        r.on_gesture(Gesture::Tap(p), cx);
    });
    assert!(!r.selection.extending && r.extension.is_none());
    assert!(r.search_bar.is_some());
    assert_eq!(r.search.query, "search");
    let restored = draw(&mut r);
    r.search_bar = None;
    assert_ne!(restored, draw(&mut r), "the retained search bar is visible again");
}

fn adjust_fixture(name: &str) -> (Reader, std::sync::mpsc::Receiver<Command>) {
    use crate::document::{TextRange, thread::Resolved};
    let (mut r, commands) = test_reader(name);
    let book = crate::library::selection_tests::book(1);
    r.annotations.service =
        Some(crate::annotations::worker::Worker::new(r.store.clone(), book, r.worker.waker(), None));
    r.annotations.ready = true;
    r.annotations.revision = 1;
    r.annotations.painted = 1;
    let mark = |id: &str, start: &str, end: &str, quote: &str| crate::annotations::Annotation {
        version: 1,
        kind: crate::annotations::Kind::Highlight,
        style: Default::default(),
        color: Default::default(),
        id: id.into(),
        book: "book".into(),
        fingerprint: String::new(),
        range: TextRange { start: Position(start.into()), end: Position(end.into()) },
        quotation: quote.into(),
        created: String::new(),
        chapter: String::new(),
        note: Some("keep me".into()),
        provenance: None,
    };
    r.annotations.collection.add(mark("h0", "a", "b", "two words"));
    r.annotations.collection.add(mark("h1", "c", "d", "more words"));
    r.annotations.resolved = vec![
        Resolved { index: 0, page: Some(2), last: 2, offset: None },
        Resolved { index: 1, page: Some(5), last: 5, offset: None },
    ];
    r.pages = 10;
    r.layout = LayoutState::Idle { trying: false };
    r.toc = Default::default();
    (r, commands)
}
/// Page `number` holding highlight 0, rendered under `revision`.
fn highlighted_page(number: usize, revision: u64) -> Arc<Page> {
    let mut page = (*test_page(1, number)).clone();
    page.annotation_revision = revision;
    page.annotations = vec![(0, vec![Rect::new(10, 10, 50, 20)])];
    Arc::new(page)
}
fn seed_selection(r: &mut Reader, range: crate::document::TextRange, text: &str, page: usize) {
    use crate::document::Selection;
    r.selection.selected = Some(Selection {
        range,
        text: text.into(),
        rects: vec![Rect::new(100, 100, 200, 30)],
        start_page: page,
        start_visible: true,
        end_visible: true,
        start_rtl: false,
        end_rtl: false,
        context: None,
        offset: None,
    });
    r.selection.extending = true;
    r.selection.edited = true;
    r.extension = Some(annotations::ExtendBar::new(&Theme::for_dpi(150), r.screen, L10n::default(), true));
}
fn bar_button(theme: &Theme, screen: Rect, index: usize) -> crate::geom::Point {
    let gap = theme.mm(2.0);
    let w = (screen.w - 2 * theme.margin - 3 * gap) / 4;
    crate::geom::Point::new(theme.margin + index as i32 * (w + gap) + w / 2, screen.h - theme.mm(10.0))
}
fn tap_bar(r: &mut Reader, theme: &Theme, index: usize) {
    let p = bar_button(theme, r.screen, index);
    test_cx(theme, |cx| {
        r.on_gesture(Gesture::Down(p), cx);
        r.on_gesture(Gesture::Tap(p), cx);
    });
}
#[test]
fn adjusting_from_the_details_selects_the_saved_range_and_hides_the_paint() {
    use crate::document::Position as Pos;
    let theme = Theme::for_dpi(150);
    let (mut r, commands) = adjust_fixture("adjust-start");
    r.shown = Some(highlighted_page(2, 1));
    r.target = 2;
    let _ = commands.try_iter().count();
    // While a layout runs, Adjust refuses to start.
    r.layout = LayoutState::Running { trying: false, notice: Notice::Hidden };
    test_cx(&theme, |cx| r.annotation_event(annotations::Event::Adjust(0), cx));
    assert!(r.adjusting.is_none() && r.annotations.hidden.is_none(), "no adjust during a layout");
    r.layout = LayoutState::Idle { trying: false };
    // From the tap-opened details (page 2 shown): no jump, selection seeded.
    test_cx(&theme, |cx| r.annotation_event(annotations::Event::Adjust(0), cx));
    assert!(matches!(r.overlay, Overlay::None));
    assert_eq!(r.adjusting.as_deref(), Some("h0"));
    assert!(!r.adjust_pending);
    assert!(r.selection.extending && r.extension.is_some());
    let s = r.selection.selected.as_ref().expect("seeded");
    assert_eq!((s.range.start.clone(), s.range.end.clone()), (Pos("a".into()), Pos("b".into())));
    assert_eq!(s.text, "two words");
    assert_eq!(s.start_page, 2);
    assert_eq!(r.annotations.hidden.as_deref(), Some("h0"), "the old shading is hidden");
    let sent: Vec<_> = commands.try_iter().collect();
    assert!(matches!(sent.first(), Some(Command::Hide { id: Some(id), revision: Some(2) }) if id == "h0"));
    assert!(sent.iter().any(|c| matches!(c, Command::Select { query: SelectionQuery::Geometry(_), .. })));
    assert!(!sent.iter().any(|c| matches!(c, Command::Position { .. })), "no jump when the page is shown");
    assert!(
        sent.iter().any(|c| matches!(c, Command::Page { number: 2, prefetch: false, .. })),
        "the shown page is rendered again without the shading"
    );
    assert_eq!(r.back, None);
    remove_store("adjust-start");
}
#[test]
fn adjusting_from_notes_hides_before_it_jumps() {
    let theme = Theme::for_dpi(150);
    let (mut r, commands) = adjust_fixture("adjust-jump");
    r.shown = Some(test_page(1, 0));
    r.target = 0;
    let _ = commands.try_iter().count();
    test_cx(&theme, |cx| r.annotation_event(annotations::Event::Adjust(0), cx));
    assert!(matches!(r.overlay, Overlay::None));
    assert!(r.adjust_pending && r.adjusting.as_deref() == Some("h0"));
    assert_eq!(r.annotations.hidden.as_deref(), Some("h0"));
    let sent: Vec<_> = commands.try_iter().collect();
    let hide = sent.iter().position(|c| matches!(c, Command::Hide { .. }));
    let jump = sent.iter().position(|c| matches!(c, Command::Position { .. }));
    assert!(hide.is_some() && jump.is_some() && hide < jump, "the hide rides ahead of the jump");
    // The jump's page arrives under the new revision and seeds the selection.
    let jump_id = sent.iter().find_map(|c| match c {
        Command::Position { jump, .. } => Some(*jump),
        _ => None,
    });
    assert!(jump_id.is_some());
    let mut page = (*test_page(1, 2)).clone();
    page.annotation_revision = 2;
    test_cx(&theme, |cx| r.receive(Reply::Jumped { jump: jump_id.unwrap(), page: Arc::new(page) }, cx));
    assert!(!r.adjust_pending, "seeded when its page displayed");
    assert!(r.selection.extending && r.extension.is_some());
    assert_eq!(r.selection.selected.as_ref().map(|s| s.range.start.clone()), Some(Position("a".into())));
    assert_eq!(r.back.as_ref().map(|o| o.page), Some(0), "the way back is kept, as Jump does");
    assert_eq!(
        commands.try_iter().filter(|c| matches!(c, Command::Select { .. })).count(),
        1,
        "one engine lookup per entry: display asks once for the jump's page"
    );
    remove_store("adjust-jump");
}
#[test]
fn gestures_wait_out_a_pending_jump_and_a_page_elsewhere_ends_the_edit() {
    use crate::geom::Point;
    let theme = Theme::for_dpi(150);
    let (mut r, commands) = adjust_fixture("adjust-pending");
    r.shown = Some(test_page(1, 0));
    r.target = 0;
    test_cx(&theme, |cx| r.annotation_event(annotations::Event::Adjust(0), cx));
    assert!(r.adjust_pending && r.adjusting.as_deref() == Some("h0"));
    let _ = commands.try_iter().count();
    // A page-turn tap and a tap on the hidden highlight's area are ignored.
    for p in [Point::new(550, 400), Point::new(20, 20)] {
        test_cx(&theme, |cx| {
            r.on_gesture(Gesture::Down(p), cx);
            r.on_gesture(Gesture::Tap(p), cx);
        });
        assert!(r.adjust_pending && r.target == 0, "still waiting for the jump's page");
        assert!(matches!(r.overlay, Overlay::None), "no details opened");
        assert!(!commands.try_iter().any(|c| matches!(c, Command::Page { .. } | Command::Position { .. })));
    }
    // A page that is not the jump's, arriving by a key turn, ends the edit.
    r.target = 1;
    let elsewhere = {
        let mut page = (*test_page(1, 1)).clone();
        page.annotation_revision = r.annotations.painted;
        Arc::new(page)
    };
    test_cx(&theme, |cx| r.receive(Reply::Page(elsewhere), cx));
    assert!(!r.adjust_pending && r.adjusting.is_none() && r.selection.selected.is_none());
    assert_eq!(r.annotations.hidden, None, "the paint shows again");
    assert!(commands.try_iter().any(|c| matches!(c, Command::Hide { id: None, .. })));
    // A jump whose page fails ends the edit too, so touches work again.
    test_cx(&theme, |cx| r.annotation_event(annotations::Event::Adjust(0), cx));
    assert!(r.adjust_pending);
    let (generation, number) = (r.cache.generation, r.target);
    test_cx(&theme, |cx| r.receive(Reply::PageFailed { generation, number, part: 0, message: "failed".into() }, cx));
    assert!(!r.adjust_pending && r.adjusting.is_none() && r.annotations.hidden.is_none());
    remove_store("adjust-pending");
}
#[test]
fn saving_an_adjust_replaces_the_record_by_id_and_clears_the_hide() {
    use crate::document::{Position as Pos, TextRange};
    let theme = Theme::for_dpi(150);
    let (mut r, commands) = adjust_fixture("adjust-save");
    r.shown = Some(test_page(1, 2));
    r.target = 2;
    test_cx(&theme, |cx| r.annotation_event(annotations::Event::Adjust(0), cx));
    let _ = commands.try_iter().count();
    // Dragging the end handle grows the range; Save keeps the note.
    seed_selection(&mut r, TextRange { start: Pos("a".into()), end: Pos("b2".into()) }, "two words more", 2);
    tap_bar(&mut r, &theme, 2);
    assert!(r.adjusting.is_none() && r.extension.is_none() && !r.selection.extending);
    assert_eq!(r.annotations.hidden, None, "the hide is cleared");
    let saved = &r.annotations.collection.records[0];
    assert_ne!(saved.id, "h0", "a new record file");
    assert_eq!(saved.range.end, Pos("b2".into()));
    assert_eq!(saved.quotation, "two words more");
    assert_eq!(saved.note.as_deref(), Some("keep me"), "the note survives");
    assert_eq!(r.annotations.collection.records[1].id, "h1", "the other record is untouched");
    let sent: Vec<_> = commands.try_iter().collect();
    assert!(sent.iter().any(|c| matches!(c, Command::Hide { id: None, .. })), "hide cleared");
    assert!(sent.iter().any(|c| matches!(c, Command::Resolve { .. })), "a fresh resolution paints it");
    remove_store("adjust-save");
}
#[test]
fn saving_while_a_save_is_in_flight_toasts_and_keeps_the_edit() {
    use crate::document::{Position as Pos, TextRange};
    let theme = Theme::for_dpi(150);
    let (mut r, commands) = adjust_fixture("adjust-busy");
    r.shown = Some(test_page(1, 2));
    r.target = 2;
    test_cx(&theme, |cx| r.annotation_event(annotations::Event::Adjust(0), cx));
    let _ = commands.try_iter().count();
    r.annotations.pending = true;
    seed_selection(&mut r, TextRange { start: Pos("a".into()), end: Pos("b2".into()) }, "two words more", 2);
    // Drive the bar through a cx that records the toast.
    let mut seen = None;
    let p = bar_button(&theme, r.screen, 2);
    {
        let mut forced = vec![];
        let mut redraw = false;
        let mut cx = EventCx {
            theme: &theme,
            screen: r.screen,
            now: Instant::now(),
            toast: &mut seen,
            forced: &mut forced,
            needs_redraw: &mut redraw,
            swipe: &mut None,
            battery: None,
            dark: false,
            l10n: L10n::default(),
        };
        r.on_gesture(Gesture::Down(p), &mut cx);
        r.on_gesture(Gesture::Tap(p), &mut cx);
    }
    assert!(seen.is_some(), "Save while busy toasts");
    assert!(r.adjusting.is_some() && r.extension.is_some(), "the edit stays open");
    assert_eq!(r.annotations.collection.records[0].id, "h0", "nothing saved");
    assert_eq!(r.annotations.hidden.as_deref(), Some("h0"));
    let _ = commands.try_iter().count();
    remove_store("adjust-busy");
}
#[test]
fn cancelling_an_adjust_saves_nothing_and_shows_the_paint() {
    let theme = Theme::for_dpi(150);
    let (mut r, commands) = adjust_fixture("adjust-cancel");
    r.shown = Some(highlighted_page(2, 1));
    r.target = 2;
    // Save with the range as it was ends like Cancel: no check runs, so the
    // shown page (rendered without the shading) is asked for again.
    test_cx(&theme, |cx| r.annotation_event(annotations::Event::Adjust(0), cx));
    let page = highlighted_page(2, r.annotations.painted);
    test_cx(&theme, |cx| r.receive(Reply::Page(page), cx));
    // crengine rewrites the seeded range's form; an untouched Save is still
    // unchanged, whatever that form is.
    {
        let s = r.selection.selected.as_mut().expect("seeded");
        s.range.end = crate::document::Position("b-rewritten".into());
    }
    let _ = commands.try_iter().count();
    tap_bar(&mut r, &theme, 2);
    assert!(r.adjusting.is_none() && r.annotations.hidden.is_none());
    assert_eq!(r.annotations.collection.records[0].id, "h0", "nothing written");
    let sent: Vec<_> = commands.try_iter().collect();
    assert!(!sent.iter().any(|c| matches!(c, Command::Resolve { .. })));
    assert!(sent.iter().any(|c| matches!(c, Command::Page { number: 2, prefetch: false, .. })), "shown again");
    r.shown = Some(highlighted_page(2, r.annotations.painted));
    test_cx(&theme, |cx| r.annotation_event(annotations::Event::Adjust(0), cx));
    let page = highlighted_page(2, r.annotations.painted);
    test_cx(&theme, |cx| r.receive(Reply::Page(page), cx));
    let _ = commands.try_iter().count();
    tap_bar(&mut r, &theme, 3);
    assert!(r.adjusting.is_none() && r.extension.is_none() && !r.selection.extending);
    assert!(r.selection.selected.is_none());
    assert_eq!(r.annotations.hidden, None, "the paint shows again");
    assert_eq!(r.annotations.collection.records[0].id, "h0", "saved range unchanged");
    let sent: Vec<_> = commands.try_iter().collect();
    assert!(sent.iter().any(|c| matches!(c, Command::Hide { id: None, .. })));
    assert!(!sent.iter().any(|c| matches!(c, Command::Resolve { .. })));
    // Sleep ends an edit the same way.
    test_cx(&theme, |cx| r.annotation_event(annotations::Event::Adjust(0), cx));
    let _ = commands.try_iter().count();
    r.on_sleep();
    assert!(r.adjusting.is_none() && r.annotations.hidden.is_none());
    assert_eq!(r.annotations.collection.records[0].id, "h0");
    // Close renders nothing more ahead of the book thread's Close.
    r.shown = Some(highlighted_page(2, r.annotations.painted));
    test_cx(&theme, |cx| r.annotation_event(annotations::Event::Adjust(0), cx));
    let page = highlighted_page(2, r.annotations.painted);
    test_cx(&theme, |cx| r.receive(Reply::Page(page), cx));
    let _ = commands.try_iter().count();
    r.close().unwrap();
    let sent: Vec<_> = commands.try_iter().collect();
    assert!(matches!(sent.last(), Some(Command::Close)));
    assert!(!sent.iter().any(|c| matches!(c, Command::Page { prefetch: false, .. })), "no page render on close");
    remove_store("adjust-cancel");
}
#[test]
fn saving_after_the_record_was_removed_toasts_and_saves_nothing() {
    use crate::document::{Position as Pos, TextRange};
    let theme = Theme::for_dpi(150);
    let (mut r, commands) = adjust_fixture("adjust-gone");
    r.shown = Some(test_page(1, 2));
    r.target = 2;
    test_cx(&theme, |cx| r.annotation_event(annotations::Event::Adjust(0), cx));
    let _ = commands.try_iter().count();
    r.annotations.collection.remove("h0");
    seed_selection(&mut r, TextRange { start: Pos("a".into()), end: Pos("b2".into()) }, "two words more", 2);
    let mut seen = None;
    let p = bar_button(&theme, r.screen, 2);
    {
        let mut forced = vec![];
        let mut redraw = false;
        let mut cx = EventCx {
            theme: &theme,
            screen: r.screen,
            now: Instant::now(),
            toast: &mut seen,
            forced: &mut forced,
            needs_redraw: &mut redraw,
            swipe: &mut None,
            battery: None,
            dark: false,
            l10n: L10n::default(),
        };
        r.on_gesture(Gesture::Down(p), &mut cx);
        r.on_gesture(Gesture::Tap(p), &mut cx);
    }
    assert_eq!(seen.as_ref().map(|t| t.text.as_str()), Some("This highlight is no longer here."));
    assert!(r.adjusting.is_none() && r.extension.is_none(), "the edit ends");
    assert_eq!(r.annotations.hidden, None);
    assert!(commands.try_iter().all(|c| !matches!(c, Command::Resolve { .. })), "nothing saved");
    remove_store("adjust-gone");
}
#[test]
fn a_language_change_keeps_save_on_the_extend_bar() {
    let theme = Theme::for_dpi(150);
    let (mut r, _commands) = adjust_fixture("adjust-lang");
    r.shown = Some(test_page(1, 2));
    r.target = 2;
    test_cx(&theme, |cx| r.annotation_event(annotations::Event::Adjust(0), cx));
    assert!(r.extension.is_some());
    r.interface_changed(&theme);
    let bar = r.extension.as_ref().expect("the bar survives");
    assert_eq!(bar.label(2), "Save", "still Save after a language change");
    remove_store("adjust-lang");
}
#[test]
fn a_retained_reader_rediscovers_after_dictionary_folders_change() -> anyhow::Result<()> {
    let root = std::env::temp_dir().join(format!("verso-reader-dictionary-folders-{}", std::process::id()));
    let install = |dir: &std::path::Path, name: &str| -> std::io::Result<()> {
        std::fs::create_dir_all(dir)?;
        let path = dir.join(name);
        std::fs::write(
            path.with_extension("ifo"),
            format!(
                "StarDict's dict ifo file\nversion=2.4.2\nbookname={name}\nwordcount=1\nidxfilesize=14\nsametypesequence=m\n"
            ),
        )?;
        std::fs::write(path.with_extension("idx"), b"Hello\0\0\0\0\0\0\0\0\x07")?;
        std::fs::write(path.with_extension("dict"), b"meaning")
    };
    let store = Store::at(root.join("data"));
    store.save_dictionary_folders(&[])?;
    install(&store.dictionary_dir(), "native")?;
    install(&root.join("koreader"), "external")?;
    let screen = Rect::new(0, 0, 600, 800);
    let theme = Theme::for_dpi(150);
    let mut r = Reader::new(
        screen,
        150,
        Rc::new(Worker::stub()),
        store.clone(),
        "book".into(),
        1,
        Settings::default(),
        Vec::new(),
        Position::default(),
    );
    let (mut toast, mut forced, mut redraw) = (None, Vec::new(), false);
    let mut cx = EventCx {
        theme: &theme,
        screen,
        now: Instant::now(),
        toast: &mut toast,
        forced: &mut forced,
        needs_redraw: &mut redraw,
        swipe: &mut None,
        battery: None,
        dark: false,
        l10n: L10n::default(),
    };
    let catalog = |r: &Reader| {
        let worker = r.dictionary.as_ref().unwrap();
        let id = worker.catalog(false);
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            if let Some(reply) = worker.receive().filter(|reply| reply.id == id) {
                let mut names: Vec<_> = reply.dictionaries.into_iter().map(|d| d.name).collect();
                names.sort();
                return names;
            }
            assert!(Instant::now() < deadline, "no catalog");
            std::thread::sleep(Duration::from_millis(10));
        }
    };
    r.lookup("Hello", Tab::Dictionary, &mut cx);
    assert_eq!(catalog(&r), ["native"]);
    // The management button pushes a screen without dismissing the lookup
    // or changing the book/selected passage. Returning refreshes the query.
    r.lookup("Hello", Tab::Dictionary, &mut cx);
    let before = r.anchor.clone();
    let before_target = r.target;
    let button = crate::geom::Point::new(screen.w / 2, screen.h - theme.mm(20.0));
    r.on_gesture(Gesture::Down(button), &mut cx);
    let action = r.on_gesture(Gesture::Tap(button), &mut cx);
    assert!(matches!(action, Action::Push(_)));
    assert!(matches!(r.overlay, Overlay::Lookup(_)));
    assert_eq!(r.anchor, before);
    assert_eq!(r.target, before_target);
    drop(action);
    r.on_background(&mut cx);
    // Settings (stacked above the retained reader) adds a folder.
    store.save_dictionary_folders(&[root.join("koreader")])?;
    assert_eq!(catalog(&r), ["external", "native"], "the shared service notices folder saves itself");
    r.lookup("Hello", Tab::Dictionary, &mut cx);
    assert_eq!(catalog(&r), ["external", "native"], "the next lookup uses the new folders");
    // Settings edits the same service while this reader is retained.
    use crate::dictionary::{
        sets::{Edit, Selection},
        worker::Worker as Dictionaries,
    };
    let settings = Dictionaries::new(store.clone(), crate::platform::Waker::new(|| {}));
    let wait = |worker: &Dictionaries, id| {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            if let Some(reply) = worker.receive() {
                assert_eq!(reply.id, id);
                return reply;
            }
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(2));
        }
    };
    let edit = |change| {
        let reply = wait(&settings, settings.edit(change));
        assert!(reply.change_error.is_none() && reply.save_error.is_none());
    };
    edit(Edit::Create { id: "english".into(), name: "English".into() });
    edit(Edit::Languages { set: "english".into(), languages: vec!["eng".into()] });
    edit(Edit::Disabled { set: "english".into(), dictionary: "native.ifo".into(), disabled: false });
    // The engine tag disagrees: use library metadata, as supplied when the
    // book is handed to Reader::annotations, and then the persisted override.
    r.metadata.language = "ru".into();
    r.language.tag = "en-US".into();
    let lookup = |r: &mut Reader, cx: &mut EventCx| {
        r.lookup("Hello", Tab::Dictionary, cx);
        let worker = r.dictionary.as_ref().unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            if let Some(reply) = worker.receive() {
                return reply;
            }
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(2));
        }
    };
    let reply = lookup(&mut r, &mut cx);
    assert_eq!(reply.active_set, "english");
    assert_eq!(reply.selected.as_deref(), Some("native.ifo"));
    edit(Edit::Disabled { set: "english".into(), dictionary: "native.ifo".into(), disabled: true });
    assert_eq!(lookup(&mut r, &mut cx).state, Some(crate::dictionary::worker::State::Disabled));
    let mut state = store.book("book");
    state.dictionary_set = Some(crate::dictionary::sets::DEFAULT.into());
    store.save_book("book", &state)?;
    assert_eq!(lookup(&mut r, &mut cx).active_set, crate::dictionary::sets::DEFAULT);
    // A recreated client still resolves the persisted book choice.
    let selection = Selection { book_set: store.book("book").dictionary_set, language: "en".into() };
    let reply = wait(&settings, settings.lookup_in("Hello".into(), false, selection));
    assert_eq!(reply.active_set, crate::dictionary::sets::DEFAULT);
    drop(r);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn selection_composes_on_canvas_and_dismissal_or_sleep_restores_cached_pixels() {
    use crate::{
        app::App,
        document::{Selection, TextRange},
        geom::Point,
        platform::DeviceInfo,
    };
    for sleep in [false, true] {
        let screen = Rect::new(0, 0, 600, 800);
        let pixels: Vec<u8> = (0..600 * 800).map(|i| (i % 256) as u8).collect();
        let page = Arc::new(Page {
            generation: 1,
            number: 0,
            part: 0,
            parts: 1,
            color: crate::gfx::ColorMode::Gray8,
            pixels: pixels.clone().into(),
            position: Position("page0".into()),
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
        });
        let mut r = Reader::new(
            screen,
            150,
            Rc::new(Worker::stub()),
            Store::at(std::env::temp_dir().join("verso-selection-draw-unused")),
            "book".into(),
            1,
            with_bars(false, false),
            Vec::new(),
            Position::default(),
        );
        r.shown = Some(page.clone());
        r.cache.insert(page.clone(), (0, 0));
        r.pages = 3;
        r.layout = LayoutState::Idle { trying: false };
        r.selection.selected = Some(Selection {
            range: TextRange { start: Position("a".into()), end: Position("b".into()) },
            text: "selected".into(),
            rects: vec![Rect::new(100, 100, 200, 30)],
            start_page: 0,
            start_visible: true,
            end_visible: true,
            start_rtl: false,
            end_rtl: false,
            context: None,
            offset: None,
        });
        let info =
            DeviceInfo { name: "test".into(), width: 600, height: 800, dpi: 150, color: crate::gfx::ColorMode::Gray8 };
        let mut app = App::new(&info, Theme::for_dpi(150), Box::new(r));
        app.refresh_all(RefreshMode::Page);
        assert!(!app.frame().is_empty());
        assert_ne!(app.canvas().gray_data(), pixels);
        assert_eq!(page.pixels, pixels, "selection must not modify the shared page cache");
        if sleep {
            app.on_sleep();
            app.on_wake();
        } else {
            let p = Point::new(590, 400); // Forward page-turn zone.
            app.on_gesture(Gesture::Down(p));
            app.on_gesture(Gesture::Tap(p));
        }
        assert!(!app.frame().is_empty());
        assert_eq!(app.canvas().gray_data(), pixels, "same displayed page returns without selection");
    }
}

#[test]
fn a_style_picked_in_the_details_is_saved_remembered_and_used_by_the_next_highlight() {
    use crate::annotations::{Color, Style};
    let theme = Theme::for_dpi(150);
    let (mut r, commands) = test_reader("highlight-style");
    let book = crate::library::selection_tests::book(1);
    r.annotations.service =
        Some(crate::annotations::worker::Worker::new(r.store.clone(), book, r.worker.waker(), None));
    r.annotations.ready = true;
    let range = crate::document::TextRange { start: Position("/a".into()), end: Position("/b".into()) };
    r.annotations.collection.add(crate::annotations::Annotation {
        version: 1,
        kind: crate::annotations::Kind::Highlight,
        style: Style::Highlight,
        color: Color::Blue,
        id: "h".into(),
        book: "book".into(),
        fingerprint: String::new(),
        range: range.clone(),
        quotation: "words".into(),
        created: String::new(),
        chapter: String::new(),
        note: None,
        provenance: None,
    });
    let _: Vec<_> = commands.try_iter().collect();
    test_cx(&theme, |cx| r.annotation_event(annotations::Event::Style(0, Style::Underline, Color::Blue), cx));
    assert_eq!(r.annotations.collection.records[0].style, Style::Underline);
    assert!(r.annotations.pending && commands.try_iter().any(|c| matches!(c, Command::Resolve { .. })));
    let mark = r.store.settings().highlight;
    assert_eq!((mark.style, mark.color), (Style::Underline, Color::Yellow), "only what was picked");
    r.selection.selected = Some(crate::document::Selection {
        text: "new".into(),
        range,
        rects: vec![],
        start_page: 0,
        start_visible: true,
        end_visible: true,
        start_rtl: false,
        end_rtl: false,
        context: None,
        offset: None,
    });
    let next = r.draft(r.store.settings().highlight).unwrap();
    assert_eq!((next.style, next.color), (Style::Underline, Color::Yellow));
    r.annotations.service = None;
    let _ = std::fs::remove_dir_all(settings_path(&r).parent().unwrap());
}
