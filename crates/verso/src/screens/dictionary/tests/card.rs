//! The card: Russian word-form offers, where the compact card stands, how
//! it expands, and when the pager shows.

use super::*;
use crate::screens::dictionary::content::content;

#[test]
fn a_russian_miss_offers_word_forms_while_the_pack_is_offered() {
    let (root, store) = fixture();
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let worker = Rc::new(Worker::new(store, Waker::new(|| {})));
    let card = |query: &str, offer: Option<Module>| {
        let tabs = Tabs::offline(Tab::Dictionary);
        let mut lookup =
            Lookup::new(query, worker.clone(), &t, screen, None, Default::default(), tabs).with_forms_offer(offer, &t);
        assert!(!lookup.download_shown(), "{query}: not while pending");
        wait(&mut lookup, &t, screen);
        lookup.place(&t);
        lookup
    };
    for (query, offer, hinted) in
        [("читала", true, true), ("читала", false, false), ("zzz", true, false), ("boxes", true, false)]
    {
        let lookup = card(query, offer.then(forms_pack));
        assert_eq!(lookup.forms_hint() && lookup.download_shown(), hinted, "{query}, offered {offer}");
    }
    let mut lookup = card("читала", Some(forms_pack()));
    assert_eq!(lookup.download.label, "Download (2.8 MB)");
    let blocks = content(&lookup.state, false, false, &[], lookup.forms_hint(), &t, L10n::default());
    assert!(blocks.iter().any(|b| matches!(b, StyledBlock::Paragraph(p) if p.text == "Russian word forms find base forms like читать for читала.")));
    let download = lookup.download.rect().center();
    let event = tap(&mut lookup, download, &t, screen);
    assert!(matches!(event, Some(LookupEvent::Install(m)) if m.id == "wordforms-ru"));
    worker.flush().unwrap();
    drop(lookup);
    drop(worker);
    let _ = fs::remove_dir_all(root);
}

#[test]
fn the_compact_card_stands_away_from_the_word_and_expands_on_demand() {
    let root = std::env::temp_dir().join(format!("verso-lookup-geometry-{}", std::process::id()));
    let worker = Rc::new(Worker::new(Store::at(root.clone()), Waker::new(|| {})));
    for (w, h, dpi) in [(1272, 1696, 300), (1072, 1448, 300), (600, 800, 167)] {
        let t = Theme::for_dpi(dpi);
        let screen = Rect::new(0, 0, w, h);
        let compact = (h * 54 / 100).max(t.mm(72.0)).min(h * 60 / 100);
        let upper = Rect::new(w / 3, h / 4, t.mm(15.0), t.mm(4.0));
        let lower = Rect::new(w / 3, h * 3 / 4, t.mm(15.0), t.mm(4.0));
        for (word, top) in [(None, false), (Some(upper), false), (Some(lower), true)] {
            let mut lookup = Lookup::new(
                "word",
                worker.clone(),
                &t,
                screen,
                word,
                Default::default(),
                Tabs::offline(Tab::Dictionary),
            );
            let card = lookup.rect(&t);
            let expected = if top { Rect::new(0, 0, w, compact) } else { Rect::new(0, h - compact, w, compact) };
            assert_eq!(card, expected, "{w}×{h} {word:?}");
            assert!(word.is_none_or(|word| card.intersect(&word).is_none()), "the word stays visible");
            // Three header rows, the definition and the action strip all fit.
            assert!(lookup.body_full.h >= 3 * t.dictionary_body.line_height() as i32, "{w}×{h}");
            assert!(
                lookup.heading.bottom() < lookup.tabs.rect().y
                    && lookup.tabs.rect().bottom() < lookup.switcher.rect().y
            );
            assert!(lookup.heading.y >= card.y && lookup.actions[3].rect().bottom() <= card.bottom());
            assert!(
                lookup.switcher.rect().bottom() < lookup.body_full.y
                    && lookup.body_full.bottom() < lookup.actions[0].rect().y
            );
            assert!(lookup.actions.iter().all(|b| b.rect().w >= t.mm(9.0)), "touch targets on {w}×{h}");
            assert_eq!(lookup.expand.icon, Icon::Expand);
            {
                let p = lookup.expand.rect().center();
                tap(&mut lookup, p, &t, screen)
            };
            assert!(lookup.expanded);
            let tall = Rect::new(0, if top { 0 } else { h - h * 4 / 5 }, w, h * 4 / 5);
            assert_eq!(lookup.rect(&t), tall, "grows from its own edge");
            lookup.place(&t);
            assert_eq!(lookup.expand.icon, Icon::Collapse);
            {
                let p = lookup.expand.rect().center();
                tap(&mut lookup, p, &t, screen)
            };
            assert_eq!(lookup.rect(&t), expected, "collapsing restores the original edge");
            // Wikipedia opens tall at the same edge; pickers and typing stay there.
            let wikipedia = lookup.tab_point(Tab::Wikipedia);
            tap(&mut lookup, wikipedia, &t, screen);
            assert_eq!(lookup.rect(&t), tall);
            let collapse = lookup.expand.rect().center();
            assert!(tap(&mut lookup, collapse, &t, screen).is_none(), "its size isn't saved");
            assert_eq!(lookup.rect(&t), expected);
            let dictionary = lookup.tab_point(Tab::Dictionary);
            tap(&mut lookup, dictionary, &t, screen);
            assert_eq!(lookup.rect(&t), expected, "Dictionary keeps its own size");
            lookup.open_picker(&t);
            assert_eq!(lookup.rect(&t), tall);
            lookup.picker = None;
            lookup.start_editing();
            let keyboard = lookup.keyboard.rect().y;
            let typing = if top { Rect::new(0, 0, w, keyboard) } else { tall };
            assert_eq!(lookup.rect(&t), typing);
            lookup.place(&t);
            assert!(lookup.body_full.bottom() <= keyboard && lookup.search.rect().bottom() < keyboard, "{w}×{h}");
            lookup.stop_typing();
            lookup.place(&t);
            capture(&mut lookup, &t, screen, if top { "compact-top" } else { "compact-bottom" });
        }
    }
    // Landscape: a side panel away from the word, already full height.
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1696, 1272);
    let width = (1696 * 52 / 100).max(t.mm(72.0));
    for (x, right) in [(200, true), (1300, false)] {
        let word = Rect::new(x, 600, 150, 50);
        let lookup = Lookup::new(
            "word",
            worker.clone(),
            &t,
            screen,
            Some(word),
            Default::default(),
            Tabs::offline(Tab::Dictionary),
        );
        let card = lookup.rect(&t);
        assert_eq!(card, Rect::new(if right { 1696 - width } else { 0 }, 0, width, 1272));
        assert!(card.intersect(&word).is_none());
        assert_eq!(lookup.expand.rect().w, 0, "no expand button in landscape");
        // Too narrow for four "Highlight"-wide buttons in a row: two rows.
        assert!(lookup.actions[2].rect().y > lookup.actions[0].rect().bottom());
        assert!(lookup.actions.iter().all(|b| b.rect().w >= t.mm(17.0)));
        assert!(lookup.actions[0].rect().x >= card.x && lookup.actions[3].rect().right() <= card.right());
    }
    drop(worker);
    let _ = fs::remove_dir_all(root);
}

#[test]
fn picker_and_typing_expand_temporarily_and_actions_are_direct() {
    let (root, store) = fixture();
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let worker = Rc::new(Worker::new(store, Waker::new(|| {})));
    let word = Rect::new(400, 1300, 200, 50);
    let mut lookup = Lookup::new(
        "boxes",
        worker.clone(),
        &t,
        screen,
        Some(word),
        Default::default(),
        Tabs::offline(Tab::Dictionary),
    );
    wait(&mut lookup, &t, screen);
    let compact = lookup.rect(&t);
    assert_eq!(compact.y, 0, "a word in the lower half puts the card at the top");
    let expanded = Rect::new(0, 0, 1272, 1696 * 4 / 5);
    // The switcher opens the picker in the expanded layout; Back restores.
    {
        let p = lookup.switcher.rect().center();
        tap(&mut lookup, p, &t, screen)
    };
    assert!(lookup.picker.is_some());
    assert_eq!(lookup.rect(&t), expanded);
    assert!(!lookup.allows_handles());
    let back = lookup.picker.as_ref().unwrap().back.rect();
    assert!(expanded.contains(back.center()) && lookup.picker.as_ref().unwrap().set.rect().y > lookup.heading.y);
    tap(&mut lookup, back.center(), &t, screen);
    assert!(lookup.picker.is_none());
    assert_eq!(lookup.rect(&t), compact);
    // Holding it opens Manage dictionaries with the active set (none while
    // the set isn't known), and leaves it unpressed.
    let switcher = lookup.switcher.rect().center();
    let active = lookup.active_set.clone();
    for known in [true, false] {
        lookup.set_known = known;
        let held = cx(&t, screen, |cx| {
            [Gesture::Down(switcher), Gesture::LongPress(switcher), Gesture::End(switcher)]
                .map(|g| lookup.on_gesture(&g, cx))
        });
        let want = known.then(|| active.clone());
        assert!(matches!(&held, [None, Some(LookupEvent::Manage(set)), None] if *set == want), "known {known}");
        assert!(lookup.picker.is_none() && !lookup.switcher.press.is_down());
        lookup.returning = false;
    }
    lookup.set_known = true;
    // The header word opens the field and keyboard, also expanded.
    {
        let p = lookup.heading.center();
        tap(&mut lookup, p, &t, screen)
    };
    assert!(lookup.keyboard.visible && lookup.field.focused);
    assert_eq!(lookup.rect(&t), Rect::new(0, 0, 1272, lookup.keyboard.rect().y));
    capture(&mut lookup, &t, screen, "editing");
    assert!(lookup.body_full.bottom() <= lookup.keyboard.rect().y, "the definition stays above the keyboard");
    assert!(lookup.search.rect().bottom() < lookup.keyboard.rect().y);
    cx(&t, screen, |cx| lookup.on_text_input(&TextInput::Dismiss, cx));
    assert_eq!(lookup.rect(&t), compact);
    // A tap above the keyboard but away from the field puts it away too.
    {
        let p = lookup.heading.center();
        tap(&mut lookup, p, &t, screen)
    };
    tap(&mut lookup, crate::geom::Point::new(600, 300), &t, screen);
    assert!(!lookup.keyboard.visible);
    assert!(lookup.allows_handles());
    // The action strip reports its actions directly; Search takes the query.
    let events: Vec<_> = (0..4)
        .map(|i| {
            let p = lookup.actions[i].rect().center();
            tap(&mut lookup, p, &t, screen)
        })
        .collect();
    assert!(matches!(
        events.as_slice(),
        [Some(LookupEvent::Highlight), Some(LookupEvent::Note), Some(LookupEvent::Search(q)), Some(LookupEvent::Extend)]
            if q == "boxes"
    ));
    // A long-press on Highlight asks for the style picker, which takes the
    // strip's place: a tap outside it brings the strip back, one in it saves.
    let highlight = lookup.actions[0].rect().center();
    let held = cx(&t, screen, |cx| {
        [Gesture::Down(highlight), Gesture::LongPress(highlight), Gesture::End(highlight)]
            .map(|g| lookup.on_gesture(&g, cx))
    });
    assert!(matches!(held, [None, Some(LookupEvent::PickStyle), None]));
    let mark = crate::annotations::Mark::default();
    lookup.pick_style(&t, mark, true);
    let strip = lookup.actions[0].rect().union(&lookup.actions[3].rect());
    // The strip's width; its buttons leave the rounding remainder.
    let r = lookup.style_picker().unwrap().rect();
    assert!(r.union(&strip) == r && r.h == strip.h && r.w - strip.w < 4, "{r:?} in place of {strip:?}");
    let away = lookup.heading.center();
    assert!(tap(&mut lookup, away, &t, screen).is_none());
    assert!(lookup.style_picker().is_none());
    lookup.pick_style(&t, mark, true);
    let pink = lookup.style_picker().unwrap().color_rect(crate::annotations::Color::Pink).unwrap().center();
    let saved = tap(&mut lookup, pink, &t, screen);
    assert!(matches!(saved, Some(LookupEvent::HighlightAs(m)) if m.color == crate::annotations::Color::Pink));
    assert!(lookup.style_picker().is_none());
    // A miss offers the query field and Manage dictionaries at once.
    {
        let p = lookup.heading.center();
        tap(&mut lookup, p, &t, screen)
    };
    cx(&t, screen, |cx| {
        lookup.on_text_input(&TextInput::Clear, cx);
        lookup.on_text_input(&TextInput::Insert("nothing".into()), cx);
        lookup.on_text_input(&TextInput::Submit, cx);
    });
    assert!(!lookup.keyboard.visible);
    wait(&mut lookup, &t, screen);
    assert_eq!(lookup.state, State::NoResult);
    // The edited word is a step of the chain: no book actions.
    assert_eq!(lookup.depth(), 1);
    lookup.place(&t);
    assert!(lookup.actions_divider.is_none());
    // A miss for the book's own word keeps the actions.
    worker.flush().unwrap();
    let mut lookup = Lookup::new(
        "nothing",
        worker.clone(),
        &t,
        screen,
        Some(word),
        Default::default(),
        Tabs::offline(Tab::Dictionary),
    );
    wait(&mut lookup, &t, screen);
    assert_eq!(lookup.state, State::NoResult);
    lookup.place(&t);
    assert!(lookup.edit_row() && lookup.rect(&t) == compact);
    // With the incomplete-search notice (the fixture's broken dictionary)
    // the text needs more room than the compact card leaves: it grows once.
    let draw = |lookup: &mut Lookup| {
        let mut canvas = Canvas::new(screen.w as u32, screen.h as u32);
        let (mut text, mut icons) = (TextRenderer::new(), IconRenderer::default());
        lookup.draw(&mut DrawCx::english(&mut canvas, &mut text, &mut icons, &t, &mut vec![]));
        canvas.raw().to_vec()
    };
    assert!(!lookup.warnings.is_empty());
    let first = draw(&mut lookup);
    assert!(lookup.layout_error.is_none());
    assert!(lookup.expanded && lookup.grew);
    // The frame that grew the card already draws every control in the grown
    // card: nothing at the compact places under the text.
    assert!(first == draw(&mut lookup), "the first frame of the grown card differs from the next");
    capture(&mut lookup, &t, screen, "no-result");
    // Collapsed again by hand, it stays compact and pages by swipe alone.
    let p = lookup.expand.rect().center();
    tap(&mut lookup, p, &t, screen);
    draw(&mut lookup);
    assert!(lookup.layout_error.is_none() && !lookup.expanded && !lookup.paged);
    assert_eq!(lookup.rect(&t), compact);
    let field = crate::geom::Point::new(lookup.search.rect().x - t.mm(10.0), lookup.search.rect().center().y);
    assert!(compact.contains(field) && field.y < lookup.manage.rect().y);
    tap(&mut lookup, field, &t, screen);
    assert!(lookup.keyboard.visible, "tapping the field opens the keyboard");
    cx(&t, screen, |cx| lookup.on_text_input(&TextInput::Dismiss, cx));
    let event = {
        let p = lookup.manage.rect().center();
        tap(&mut lookup, p, &t, screen)
    };
    assert!(matches!(event, Some(LookupEvent::Manage(_))));
    worker.flush().unwrap();
    drop(lookup);
    drop(worker);
    let _ = fs::remove_dir_all(root);
}

#[test]
fn the_pager_shows_only_for_definitions_longer_than_a_page() {
    let (root, store) = fixture();
    let screen = Rect::new(0, 0, 1272, 1696);
    let t = Theme::for_dpi(300);
    let worker = Rc::new(Worker::new(store, Waker::new(|| {})));
    let mut lookup =
        Lookup::new("boxes", worker.clone(), &t, screen, None, Default::default(), Tabs::offline(Tab::Dictionary));
    wait(&mut lookup, &t, screen);
    let (mut text, mut icons) = (TextRenderer::new(), IconRenderer::default());
    let mut canvas = Canvas::new(screen.w as u32, screen.h as u32);
    let mut draw = |lookup: &mut Lookup| {
        canvas.fill(crate::ui::theme::PAPER);
        lookup.draw(&mut DrawCx::english(&mut canvas, &mut text, &mut icons, &t, &mut vec![]));
    };
    draw(&mut lookup);
    assert!(lookup.paged && lookup.pager.visible());
    assert_eq!(lookup.body, lookup.body_paged);
    assert_eq!(lookup.pages.as_ref().unwrap().size(), (lookup.body.w, lookup.body.h));
    // A short entry takes the pager's row for text.
    lookup.state = State::Definition {
        entries: vec![crate::dictionary::Entry { headword: "box".into(), blocks: vec![Block::plain("A container.")] }],
        base_forms: None,
    };
    lookup.pages = None;
    draw(&mut lookup);
    assert!(!lookup.paged && !lookup.pager.visible());
    assert_eq!(lookup.body, lookup.body_full);
    assert!(lookup.body_full.h > lookup.body_paged.h + t.mm(6.0));
    capture(&mut lookup, &t, screen, "one-page");
    // Expanding lays the entry out again at the new size.
    let compact = lookup.body.h;
    lookup.expanded = true;
    draw(&mut lookup);
    assert_eq!(lookup.pages.as_ref().unwrap().size(), (lookup.body.w, lookup.body.h));
    assert!(lookup.body.h > compact + t.mm(30.0));
    capture(&mut lookup, &t, screen, "expanded");
    worker.flush().unwrap();
    drop(lookup);
    drop(worker);
    let _ = fs::remove_dir_all(root);
}

#[test]
fn the_text_size_row_resizes_the_text_in_place() {
    let (root, store) = fixture();
    let worker = Rc::new(Worker::new(store, Waker::new(|| {})));
    let mut text = TextRenderer::new();
    for (w, h, dpi) in [(1272, 1696, 300), (600, 800, 167), (800, 600, 167)] {
        let (t, screen) = (Theme::for_dpi(dpi), Rect::new(0, 0, w, h));
        let tabs = Tabs::offline(Tab::Dictionary);
        let mut lookup = Lookup::new("boxes", worker.clone(), &t, screen, None, Default::default(), tabs)
            .with_text_size(TextSize { fixed: None, automatic: 14 });
        wait(&mut lookup, &t, screen);
        draw_hints(&mut lookup, &t, screen, &mut text);
        while lookup.paginating() {
            lookup.on_idle(&mut text);
        }
        for _ in 0..3 {
            assert!(lookup.on_key(crate::platform::KeyAction::PageNext, &t));
        }
        draw_hints(&mut lookup, &t, screen, &mut text);
        let start = |l: &Lookup, page| l.pages.as_ref().unwrap().page_start(page);
        let at = start(&lookup, 3).unwrap();
        let aa = lookup.size_points().0;
        assert!(tap(&mut lookup, aa, &t, screen).is_none());
        let [less, more, automatic] = lookup.size_points().1.unwrap();
        // Up to the largest: every size lays out, with the same text showing.
        for pt in 15..=32 {
            let event = tap(&mut lookup, more, &t, screen);
            assert!(matches!(event, Some(LookupEvent::TextSize(Some(size))) if size == pt), "{w}×{h} {pt}");
            draw_hints(&mut lookup, &t, screen, &mut text);
            assert_eq!(lookup.layout_error, None, "{w}×{h} {pt}");
            let page = lookup.pager.page;
            assert!(start(&lookup, page).unwrap() <= at, "{w}×{h} {pt}");
            assert!(start(&lookup, page + 1).is_none_or(|next| next > at), "{w}×{h} {pt}");
        }
        assert!(tap(&mut lookup, more, &t, screen).is_none(), "the largest");
        assert!(matches!(tap(&mut lookup, less, &t, screen), Some(LookupEvent::TextSize(Some(31)))));
        // Automatic goes back to the book's size, and to the first page shown.
        assert!(matches!(tap(&mut lookup, automatic, &t, screen), Some(LookupEvent::TextSize(None))));
        assert!(tap(&mut lookup, automatic, &t, screen).is_none(), "already automatic");
        draw_hints(&mut lookup, &t, screen, &mut text);
        assert_eq!((lookup.text_size().pt(), start(&lookup, lookup.pager.page)), (14, Some(at)), "{w}×{h}");
        // A touch elsewhere only closes the row.
        let highlight = lookup.heading.center();
        assert!(tap(&mut lookup, highlight, &t, screen).is_none());
        assert!(lookup.size_points().1.is_none() && !lookup.keyboard.visible);
    }
    worker.flush().unwrap();
    drop(worker);
    let _ = fs::remove_dir_all(root);
}
