//! Book languages: the detected language and the languages online
//! lookups use.

use super::*;

#[test]
fn the_detected_language_is_saved_and_used_for_lookups() {
    use crate::library::language::{DETECTOR_VERSION, DetectedLanguage};
    let theme = Theme::for_dpi(150);
    let (mut r, commands) = test_reader("language-detection");
    let dir = tempfile::tempdir().unwrap();
    let wait = |r: &mut Reader| {
        let deadline = Instant::now() + Duration::from_secs(5);
        while r.language.running() {
            assert!(Instant::now() < deadline, "detection didn't finish");
            std::thread::sleep(Duration::from_millis(2));
            test_cx(&theme, |cx| r.on_background(cx));
        }
    };
    // A German book tagged English.
    let path = dir.path().join("german.epub");
    crate::library::epub::tests::fixture(
        &path,
        r#"<package><metadata/><manifest><item id="a" href="a.xhtml" media-type="application/xhtml+xml"/></manifest><spine><itemref idref="a"/></spine></package>"#,
        &[("OPS/a.xhtml", format!("<html><body><p>{}</p></body></html>", crate::library::language::tests::GERMAN.repeat(3)).as_bytes())],
    )
    .unwrap();
    r.language.tag = "en".into();
    r.book_path = Some(path.clone());
    r.layout = LayoutState::Idle { trying: false };
    assert_eq!(r.book_language(), "en");
    r.start_language_detection();
    wait(&mut r);
    assert_eq!(r.book_language(), "de");
    // A Latin language keeps `Light` shaping: no relayout.
    assert!(!r.layout.busy() && !r.language.pending_relayout);
    assert!(commands.try_iter().all(|c| !matches!(c, Command::Layout { .. })));
    r.persistence.flush().unwrap();
    let saved = r.store.book("book").language.unwrap();
    assert_eq!(saved, DetectedLanguage { code: "de".into(), reliable: true, version: DETECTOR_VERSION });
    // A current result isn't detected again; an older detector's is.
    r.start_language_detection();
    assert!(!r.language.running());
    r.detected_language(Some(DetectedLanguage { version: DETECTOR_VERSION - 1, ..saved }));
    assert_eq!(r.book_language(), "en");
    r.start_language_detection();
    assert!(r.language.running());
    wait(&mut r);
    assert_eq!(r.book_language(), "de");
    // An unreadable book keeps its tag and stores nothing.
    let (mut r, _commands) = test_reader("language-unreadable");
    let broken = dir.path().join("broken.epub");
    std::fs::write(&broken, b"not an EPUB").unwrap();
    r.language.tag = "fr".into();
    r.book_path = Some(broken);
    r.start_language_detection();
    wait(&mut r);
    assert_eq!(r.book_language(), "fr");
    r.persistence.flush().unwrap();
    assert!(r.store.book("book").language.is_none());
    for name in ["language-detection", "language-unreadable"] {
        let _ = std::fs::remove_dir_all(std::env::temp_dir().join(format!("verso-{name}-{}", std::process::id())));
    }
}

#[test]
fn online_lookups_use_the_saved_languages() {
    let (mut r, _commands) = test_reader("online-languages");
    let languages = |r: &Reader| {
        let languages = r.online_languages(&r.store.book(&r.id), &r.store.settings());
        (languages.wikipedia.code(), languages.target)
    };
    r.language.tag = "x-klingon".into();
    assert_eq!(languages(&r), ("en", None), "no such Wikipedia; nothing chosen");
    r.language.tag = "nb-NO".into();
    assert_eq!(languages(&r), ("no", None));
    // Saved: the Wikipedia with the book, the target with the settings.
    let state = BookState { wikipedia_language: Some("fr".into()), ..r.store.book("book") };
    r.store.save_book("book", &state).unwrap();
    let settings = Settings { translate_language: Some("de".into()), ..r.store.settings() };
    r.store.save_settings(&settings).unwrap();
    r.store = Store::at(std::env::temp_dir().join(format!("verso-online-languages-{}", std::process::id())));
    assert_eq!(languages(&r), ("fr", Some("de")));
    // The card's language list saves it: the book's own comes first.
    let offline = || Ok(crate::platform::wifi::Link::Off);
    let service = crate::online::Service::for_test("http://127.0.0.1:9", Duration::ZERO, Box::new(offline));
    r.store = r.store.clone().with_online(service);
    let theme = Theme::for_dpi(150);
    test_cx(&theme, |cx| r.lookup("word", Tab::Wikipedia, cx));
    for point in [Lookup::edition_point as fn(&Lookup) -> _, |lookup| lookup.choice_point(0)] {
        let Overlay::Lookup(lookup) = &r.overlay else { panic!("no lookup") };
        let p = point(lookup);
        test_cx(&theme, |cx| {
            r.on_gesture(Gesture::Down(p), cx);
            r.on_gesture(Gesture::Tap(p), cx);
        });
    }
    assert_eq!(r.store.book("book").wikipedia_language.as_deref(), Some("no"));
    assert!(matches!(&r.overlay, Overlay::Lookup(_)));
    // Translate's first choice is saved for every book. Nynorsk can't be it.
    let settings = Settings { translate_language: Some("nn".into()), ..r.store.settings() };
    r.store.save_settings(&settings).unwrap();
    assert_eq!(languages(&r).1, None);
    test_cx(&theme, |cx| r.lookup("word", Tab::Translate, cx));
    let Overlay::Lookup(lookup) = &r.overlay else { panic!("no lookup") };
    let p = lookup.list_point(0);
    test_cx(&theme, |cx| {
        r.on_gesture(Gesture::Down(p), cx);
        r.on_gesture(Gesture::Tap(p), cx);
    });
    assert_eq!(r.store.settings().translate_language.as_deref(), Some("en"));
    assert_eq!(languages(&r).1, Some("en"));
    assert!(matches!(&r.overlay, Overlay::Lookup(_)));
}

#[test]
fn detected_rtl_language_relayouts_in_full_and_defers_while_trying_text() {
    use crate::document::TextShaping;
    let theme = Theme::for_dpi(150);
    let dir = tempfile::tempdir().unwrap();
    let arabic = "في قديم الزمان كانت هناك مدينة كبيرة يزورها المسافرون من كل مكان لقراءة الكتب والمخطوطات القديمة. ";
    let epub_path = dir.path().join("arabic.epub");
    crate::library::epub::tests::fixture(
        &epub_path,
        r#"<package><metadata/><manifest><item id="a" href="a.xhtml" media-type="application/xhtml+xml"/></manifest><spine><itemref idref="a"/></spine></package>"#,
        &[("OPS/a.xhtml", format!("<html><body><p>{}</p></body></html>", arabic.repeat(4)).as_bytes())],
    )
    .unwrap();

    let wait = |r: &mut Reader| {
        let deadline = Instant::now() + Duration::from_secs(5);
        while r.language.running() {
            assert!(Instant::now() < deadline, "detection didn't finish");
            std::thread::sleep(Duration::from_millis(2));
            test_cx(&theme, |cx| r.on_background(cx));
        }
    };

    let full_layout = |r: &mut Reader, commands: &std::sync::mpsc::Receiver<Command>| {
        at(Instant::now() + Duration::from_secs(1), &theme, |cx| {
            r.on_tick(cx);
        });
        commands.try_iter().find_map(|c| match c {
            Command::Layout { shaping, language, rtl, preview: false, .. } => Some((shaping, language, rtl)),
            _ => None,
        })
    };

    // 1. Untagged Arabic book opened in Light relayouts in Full as soon as
    // detection finishes, like a settings change: a jump in flight is kept
    // for the new layout instead of waiting on a reply that gets dropped.
    let (mut r, commands) = test_reader("rtl-relayout-idle");
    r.layout = LayoutState::Idle { trying: false };
    r.pages = 5;
    r.book_path = Some(epub_path.clone());
    let destination = Position("chapter-3".into());
    test_cx(&theme, |cx| {
        r.jump_position(None, destination.clone(), cx);
    });
    assert_ne!(r.jump, 0);
    r.start_language_detection();
    wait(&mut r);
    assert_eq!(r.book_language(), "ar");
    assert_eq!((r.jump, r.pending_position.as_ref()), (0, Some(&destination)));
    assert_eq!(full_layout(&mut r, &commands), Some((Some(TextShaping::Full), Some("ar".into()), Some(true))));
    assert!(!r.language.pending_relayout);

    // 2. While a layout is under way, the Full relayout waits for it to land.
    let (mut r, commands) = test_reader("rtl-relayout-running");
    r.book_path = Some(epub_path.clone());
    assert!(matches!(r.layout, LayoutState::Running { .. }));
    r.start_language_detection();
    wait(&mut r);
    assert!(commands.try_iter().all(|c| !matches!(c, Command::Layout { .. })), "deferred while laying out");
    assert!(r.language.pending_relayout);
    let generation = r.cache.generation;
    test_cx(&theme, |cx| r.display(test_page(generation, 0), cx));
    assert_eq!(full_layout(&mut r, &commands), Some((Some(TextShaping::Full), Some("ar".into()), Some(true))));

    // 4. Detection flipping the direction (FreeType shaping unchanged)
    // relayouts when it flips the two-page decision.
    let (mut r, commands) = test_reader("rtl-direction-two-pages");
    r.screen = Rect::new(0, 0, 1200, 800);
    r.settings.page_layout.two_pages = true;
    r.settings.text_shaping = TextShaping::FreeType;
    r.layout = LayoutState::Idle { trying: false };
    r.book_path = Some(epub_path.clone());
    assert!(r.two_pages_now(), "two pages in landscape while the direction is unknown");
    r.start_language_detection();
    wait(&mut r);
    assert_eq!(r.book_language(), "ar");
    assert!(!r.two_pages_now(), "right-to-left shows one page");
    assert_eq!(
        full_layout(&mut r, &commands),
        Some((Some(TextShaping::FreeType), Some("ar".into()), Some(true))),
        "the direction change alone relayouts, carrying the new direction"
    );
    assert!(!r.language.pending_relayout);

    // 3. While trying text settings, the Full relayout is deferred until close_text().
    let (mut r, commands) = test_reader("rtl-relayout-trying");
    r.layout = LayoutState::Idle { trying: false };
    r.book_path = Some(epub_path);
    r.overlay = Overlay::Text(Box::new(crate::screens::text_sheet::TextSheet::new(
        &theme,
        r.screen,
        &r.settings.typography,
        L10n::default(),
    )));
    assert!(r.trying_text());
    r.start_language_detection();
    wait(&mut r);
    assert!(commands.try_iter().all(|c| !matches!(c, Command::Layout { .. })), "deferred while trying_text()");
    assert!(r.language.pending_relayout);
    r.close_text();
    let layout = commands.try_iter().find_map(|c| match c {
        Command::Layout { shaping, language, rtl, preview: false, .. } => Some((shaping, language, rtl)),
        _ => None,
    });
    assert_eq!(layout, Some((Some(TextShaping::Full), Some("ar".into()), Some(true))));

    for name in ["rtl-relayout-idle", "rtl-relayout-running", "rtl-relayout-trying", "rtl-direction-two-pages"] {
        let _ = std::fs::remove_dir_all(std::env::temp_dir().join(format!("verso-{name}-{}", std::process::id())));
    }
}

#[test]
fn an_untagged_books_shaping_follows_its_library_title() {
    use crate::document::TextShaping;
    let theme = Theme::for_dpi(150);
    let (mut r, _commands) = test_reader("shaping-title");
    let mut book = crate::library::selection_tests::book(1);
    book.metadata.language.clear();
    book.metadata.title = "رحلة ابن بطوطة".into();
    r.annotations(book, &BookState::default());
    assert_eq!(r.effective_shaping(), TextShaping::Full);
    // The engine names it in Latin: the shaping opening chose stays.
    let opened = Reply::Opened {
        columns: 1,
        contents_pending: false,
        generation: 1,
        metadata: Metadata { title: "Rihla".into(), ..Metadata::default() },
        toc: Default::default(),
        page_map: Default::default(),
        pages: 3,
        current: 0,
        part: 0,
        lost: false,
        pdf: None,
        flows: vec![],
        starts: vec![],
    };
    test_cx(&theme, |cx| r.receive(opened, cx));
    assert_eq!(r.metadata.title, "Rihla");
    assert_eq!(r.effective_shaping(), TextShaping::Full);
    remove_store("shaping-title");
}

#[test]
fn rtl_direction_precedence_and_live_updates() {
    use crate::library::PageProgression;
    let theme = Theme::for_dpi(150);
    let (mut r, _) = test_reader("rtl-precedence");

    // Explicit LTR metadata overrides an RTL language.
    r.language.tag = "ar".into();
    r.page_progression = Some(PageProgression::Ltr);
    assert!(!r.is_rtl());

    // Explicit RTL metadata applies even with an LTR language.
    r.language.tag = "en".into();
    r.page_progression = Some(PageProgression::Rtl);
    assert!(r.is_rtl());

    // Absent metadata falls back to resolved book language.
    r.page_progression = None;
    for (tag, expected) in [("ar", true), ("he", true), ("fa", true), ("en", false), ("", false)] {
        r.language.tag = tag.into();
        assert_eq!(r.is_rtl(), expected, "{tag}");
    }

    // Disabling rtl_page_turns via sync_settings turns it off live.
    r.language.tag = "ar".into();
    assert!(r.is_rtl());
    let mut saved = r.settings.clone();
    saved.rtl_page_turns = false;
    r.sync_settings(&saved);
    assert!(!r.is_rtl());
    assert!(r.book_rtl(), "the direction itself ignores the flip setting");
    saved.rtl_page_turns = true;
    r.sync_settings(&saved);
    assert!(r.is_rtl());

    // Live update from background language detection on an untagged Arabic EPUB.
    let dir = tempfile::tempdir().unwrap();
    let arabic = "في قديم الزمان كانت هناك مدينة كبيرة يزورها المسافرون من كل مكان لقراءة الكتب والمخطوطات القديمة. ";
    let epub_path = dir.path().join("arabic-live.epub");
    crate::library::epub::tests::fixture(
        &epub_path,
        r#"<package><metadata/><manifest><item id="a" href="a.xhtml" media-type="application/xhtml+xml"/></manifest><spine><itemref idref="a"/></spine></package>"#,
        &[("OPS/a.xhtml", format!("<html><body><p>{}</p></body></html>", arabic.repeat(4)).as_bytes())],
    )
    .unwrap();
    r.language.tag.clear();
    r.layout = LayoutState::Idle { trying: false };
    r.book_path = Some(epub_path);
    assert!(!r.is_rtl());
    // An open menu flips with it.
    test_cx(&theme, |cx| r.menu(cx));
    r.start_language_detection();
    let deadline = Instant::now() + Duration::from_secs(5);
    while r.language.running() {
        assert!(Instant::now() < deadline, "detection didn't finish");
        std::thread::sleep(Duration::from_millis(2));
        test_cx(&theme, |cx| r.on_background(cx));
    }
    assert!(r.is_rtl());
    let Overlay::Menu(menu) = &r.overlay else { panic!("no menu") };
    assert!(menu.progress.rtl);

    remove_store("rtl-precedence");
}

#[test]
fn rtl_swipes_end_sheet_and_wipe_direction() {
    use crate::geom::Point;
    use crate::library::PageProgression;
    use crate::platform::TurnDirection;
    use crate::ui::gesture::{Direction, Gesture};

    let theme = Theme::for_dpi(150);
    let (mut r, _) = test_reader("rtl-swipes");
    r.store = r.store.clone().with_page_animation(true);
    r.settings.page_animation = true;
    r.page_progression = Some(PageProgression::Rtl);
    r.pages = 5;
    r.layout = LayoutState::Idle { trying: false };
    place(&mut r, 0);

    let send = |r: &mut Reader, g: Gesture| -> Option<TurnDirection> {
        let mut swipe = None;
        let mut forced = Vec::new();
        let screen = r.screen;
        r.on_gesture(
            g,
            &mut EventCx {
                theme: &theme,
                screen,
                now: Instant::now() + Duration::from_secs(1),
                toast: &mut None,
                forced: &mut forced,
                needs_redraw: &mut false,
                swipe: &mut swipe,
                battery: None,
                dark: false,
                l10n: L10n::default(),
            },
        );
        swipe
    };

    // Right swipe advances and wipes in the opposite direction.
    r.cache.insert(test_page(1, 1), (0, 0));
    let swipe =
        send(&mut r, Gesture::Swipe { dir: Direction::Right, from: Point::new(100, 400), to: Point::new(500, 400) });
    assert_eq!(r.target, 1);
    assert_eq!(swipe, Some(TurnDirection::Back));

    // Left swipe goes back and wipes the other way.
    r.cache.insert(test_page(1, 0), (1, 0));
    let swipe =
        send(&mut r, Gesture::Swipe { dir: Direction::Left, from: Point::new(500, 400), to: Point::new(100, 400) });
    assert_eq!(r.target, 0);
    assert_eq!(swipe, Some(TurnDirection::Forward));

    // Left tap advances in RTL Standard tap zones.
    r.cache.insert(test_page(1, 1), (0, 0));
    send(&mut r, Gesture::Tap(Point::new(100, 400)));
    assert_eq!(r.target, 1);

    // End sheet opens past the last page and dismisses on Left swipe, not Right.
    place(&mut r, 4);
    send(&mut r, Gesture::Tap(Point::new(100, 400)));
    assert!(matches!(r.overlay, Overlay::End(_)));
    send(&mut r, Gesture::Swipe { dir: Direction::Right, from: Point::new(100, 400), to: Point::new(500, 400) });
    assert!(matches!(r.overlay, Overlay::End(_)), "right swipe does not dismiss RTL end sheet");
    r.cache.insert(test_page(1, 3), (4, 0));
    send(&mut r, Gesture::Swipe { dir: Direction::Left, from: Point::new(500, 400), to: Point::new(100, 400) });
    assert!(matches!(r.overlay, Overlay::None) && r.target == 3, "left swipe closes RTL end sheet and steps back");

    remove_store("rtl-swipes");
}

#[test]
fn on_background_redraws_when_rtl_page_turns_changes() {
    let theme = Theme::for_dpi(150);
    let (mut r, _) = test_reader("rtl-redraw");
    r.language.tag = "ar".into();
    assert!(r.is_rtl());
    r.store.update_settings(|s| s.rtl_page_turns = false).unwrap();

    let mut redraw = false;
    let screen = r.screen;
    r.on_background(&mut EventCx {
        theme: &theme,
        screen,
        now: Instant::now(),
        toast: &mut None,
        forced: &mut Vec::new(),
        needs_redraw: &mut redraw,
        swipe: &mut None,
        battery: None,
        dark: false,
        l10n: L10n::default(),
    });
    assert!(!r.is_rtl());
    assert!(redraw, "changing rtl_page_turns in sync_settings must request a redraw");

    remove_store("rtl-redraw");
}
