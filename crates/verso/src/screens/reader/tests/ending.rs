//! Opening and ending a book: reading speed, failed opens, finishing and
//! the end sheet.

use super::*;
use crate::screens::reader::draw::bar_data;

/// Times `r`'s reading in UTC from the noon returned, so a test run near
/// midnight doesn't split its sitting over two days.
fn time_from_noon(r: &mut Reader) -> u64 {
    r.stats = crate::stats::tracker::ReadingTracker::with_zone(|_| Some(0));
    1_795_435_200 // 2026-11-23 12:00
}

#[test]
fn forward_turns_measure_reading_speed_and_it_is_saved_and_carried_over() -> anyhow::Result<()> {
    use crate::geom::Point;
    let theme = Theme::for_dpi(150);
    let (mut r, _commands) = test_reader("reading-speed");
    let store = r.store.clone();
    r.reading_speed(None, None);
    r.pages = 40;
    r.layout = LayoutState::Idle { trying: false };
    let start = Instant::now();
    let mut clock = start;
    // Taps 30 s apart unless said otherwise; each turn reads 600 characters.
    let mut tap = |r: &mut Reader, x: i32, wait: u64| {
        clock += Duration::from_secs(wait);
        let next = if x > 400 { r.target + 1 } else { r.target.saturating_sub(1) };
        r.cache.insert(text_page(next), (r.target, 0));
        at(clock, &theme, |cx| {
            r.on_gesture(Gesture::Tap(Point::new(x, 400)), cx);
        });
        r.after_present();
    };
    at(start, &theme, |cx| r.receive(Reply::Page(text_page(0)), cx));
    for _ in 0..4 {
        tap(&mut r, 550, 30);
    }
    assert_eq!(r.bars.speed.value(), None, "four samples aren't enough");
    let shown = |r: &Reader| {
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
        (d.speed, d.speed_estimated)
    };
    assert_eq!(shown(&r), (Some(crate::reader::speed::TYPICAL_CHARS_PER_SEC), true), "a typical speed meanwhile");
    tap(&mut r, 550, 30);
    assert_eq!(r.bars.speed.value(), Some(20.0));
    assert_eq!(shown(&r), (Some(20.0), false));
    assert_eq!(r.bars.speed.samples, 5);
    // Skimming and stepping away aren't samples.
    tap(&mut r, 550, 1);
    tap(&mut r, 550, 600);
    assert_eq!(r.bars.speed.samples, 5);
    // The menu interrupts the page shown under it.
    tap(&mut r, 550, 30);
    assert_eq!(r.bars.speed.samples, 6);
    test_cx(&theme, |cx| {
        r.on_gesture(Gesture::Tap(Point::new(300, 400)), cx);
    });
    assert!(matches!(r.overlay, Overlay::Menu(_)));
    r.overlay = Overlay::None;
    tap(&mut r, 550, 30);
    assert_eq!(r.bars.speed.samples, 6, "the page under the menu isn't timed");
    // Back and forward again re-reads: no sample until a new page is read.
    tap(&mut r, 50, 30);
    tap(&mut r, 550, 30);
    assert_eq!(r.bars.speed.samples, 6);
    tap(&mut r, 550, 30);
    assert_eq!(r.bars.speed.samples, 7);
    // Sleep interrupts too.
    r.on_sleep();
    tap(&mut r, 550, 30);
    assert_eq!(r.bars.speed.samples, 7);

    // Saved with the position, without an extra write per turn.
    r.flush_position()?;
    let saved = store.book("book").reading_speed.expect("speed saved with the position");
    assert_eq!(saved, r.bars.speed);
    // Sleep wrote the global average; closing writes it again only after new samples.
    tap(&mut r, 550, 30);
    r.close()?;
    drop(r);
    let global = store.reading_speed().expect("carried over to other books");
    assert_eq!(global, store.book("book").reading_speed.unwrap());

    // Another book starts from it, and adding a sample grows the global
    // sample count rather than resetting it to the book's seeded count.
    let (mut other, _) = test_reader("reading-speed");
    other.reading_speed(store.book("other").reading_speed, store.reading_speed());
    assert_eq!(other.bars.speed.value(), Some(20.0));
    assert_eq!(other.bars.speed.samples, crate::reader::speed::ESTABLISHED);
    other.pages = 40;
    other.layout = LayoutState::Idle { trying: false };
    at(clock, &theme, |cx| other.receive(Reply::Page(text_page(0)), cx));
    other.cache.insert(text_page(1), (0, 0));
    at(clock + Duration::from_secs(30), &theme, |cx| {
        other.on_gesture(Gesture::Tap(Point::new(550, 400)), cx);
    });
    other.after_present();
    other.close()?;
    drop(other);
    assert_eq!(store.reading_speed().unwrap().samples, global.samples + 1);
    std::fs::remove_dir_all(std::env::temp_dir().join(format!("verso-reading-speed-{}", std::process::id())))?;
    Ok(())
}

#[test]
fn only_the_bare_page_is_timed_and_closing_writes_the_sitting() -> anyhow::Result<()> {
    use crate::geom::Point;
    let theme = Theme::for_dpi(150);
    let (mut r, _commands) = test_reader("reading-stats");
    let store = r.store.clone();
    r.pages = 40;
    r.layout = LayoutState::Idle { trying: false };
    let start = Instant::now();
    let unix = time_from_noon(&mut r);
    let moment = |secs: u64| Moment { mono: start + Duration::from_secs(secs), unix: unix + secs };
    let close_menu = |r: &mut Reader| r.overlay = Overlay::None;
    at(start, &theme, |cx| r.receive(Reply::Page(text_page(0)), cx));
    r.track_reading(moment(0));
    // The menu, then the Top Drawer (or a prompt) over the page.
    test_cx(&theme, |cx| {
        r.on_gesture(Gesture::Tap(Point::new(300, 400)), cx);
    });
    assert!(matches!(r.overlay, Overlay::Menu(_)));
    r.track_reading(moment(20));
    close_menu(&mut r);
    r.track_reading(moment(30));
    r.covered = true;
    r.track_reading(moment(50));
    r.covered = false;
    r.track_reading(moment(60));
    // A turn counts the page once; then the last page until close.
    r.cache.insert(text_page(1), (r.target, 0));
    at(start + Duration::from_secs(90), &theme, |cx| {
        r.on_gesture(Gesture::Tap(Point::new(550, 400)), cx);
    });
    r.track_reading(moment(90));
    r.stats.stop(moment(120));
    r.close()?;
    let stats = store.book("book").stats.expect("written on close");
    assert_eq!((stats.read_secs, stats.read_pages, stats.sessions), (20 + 20 + 30 + 30, 2, 1));
    assert_eq!(stats.read_chars, 0, "the first page was interrupted");
    drop(r);
    remove_store("reading-stats");
    Ok(())
}

#[test]
fn a_two_page_screen_counts_as_two_pages_read() -> anyhow::Result<()> {
    let (mut r, _commands) = test_reader("two-page-stats");
    let store = r.store.clone();
    r.screen = crate::geom::Rect::new(0, 0, 1200, 800);
    r.settings.page_layout.two_pages = true;
    r.columns = 2;
    r.pages = 40;
    r.layout = LayoutState::Idle { trying: false };
    let start = Instant::now();
    let unix = time_from_noon(&mut r);
    let moment = |secs: u64| Moment { mono: start + Duration::from_secs(secs), unix: unix + secs };
    r.shown = Some(text_page(0));
    r.stats_turn = Turn::Jump;
    r.track_reading(moment(0));
    r.shown = Some(text_page(1));
    r.stats_turn = Turn::Forward;
    r.track_reading(moment(30));
    r.stats.stop(moment(60));
    r.close()?;
    let stats = store.book("book").stats.expect("written on close");
    assert_eq!((stats.read_secs, stats.read_pages, stats.sessions), (60, 4, 1), "two screens of two pages");
    drop(r);
    remove_store("two-page-stats");
    Ok(())
}

#[test]
fn failed_opens_keep_state_successful_presentation_unhides_keeps_finished_and_saves_preserve_later_flags()
-> anyhow::Result<()> {
    let root = std::env::temp_dir().join(format!("verso-reader-library-{}", std::process::id()));
    let store = Store::at(root.clone());
    let saved = BookState {
        position: Position("old".into()),
        finished: true,
        hidden_from_continue: true,
        last_opened: 10,
        dictionary_set: Some("english".into()),
        ..Default::default()
    };
    store.save_book("book", &saved)?;
    let screen = Rect::new(0, 0, 20, 20);
    let mut r = Reader::new(
        screen,
        300,
        Rc::new(Worker::stub()),
        store.clone(),
        "book".into(),
        1,
        store.settings(),
        Vec::new(),
        saved.position,
    );
    let theme = Theme::for_dpi(300);
    let mut toast = None;
    let mut forced = Vec::new();
    let mut cx = EventCx {
        theme: &theme,
        screen,
        now: Instant::now(),
        toast: &mut toast,
        forced: &mut forced,
        needs_redraw: &mut false,
        swipe: &mut None,
        battery: None,
        dark: false,
        l10n: L10n::default(),
    };
    r.receive(Reply::Error { generation: 1, message: "failed open".into() }, &mut cx);
    assert!(cx.toast.is_none(), "without a page, the error is shown once, by the screen itself");
    r.after_present();
    assert!(r.open_error().is_some());
    assert!(store.book("book").finished && store.book("book").hidden_from_continue);
    assert_eq!(store.book("book").last_opened, 10);
    let page = |number| {
        Arc::new(Page {
            generation: 1,
            number,
            part: 0,
            parts: 1,
            color: crate::gfx::ColorMode::Gray8,
            pixels: vec![255; 400].into(),
            position: Position(format!("page-{number}")),
            progress: 2500,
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
    r.receive(
        Reply::Opened {
            columns: 1,
            contents_pending: false,
            generation: 1,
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
        &mut cx,
    );
    r.receive(Reply::Page(page(0)), &mut cx);
    // A render reply alone must not overwrite the old place before presentation.
    assert_eq!(store.book("book").position.0, "old");
    r.after_present();
    r.flush_position()?;
    let mut state = store.book("book");
    // Finished is sticky: opening only unhides.
    assert!(state.finished && !state.hidden_from_continue);
    assert!(state.last_opened > 10);
    assert_eq!(state.dictionary_set.as_deref(), Some("english"));
    state.dictionary_set = Some("russian".into());
    state.hidden_from_continue = true;
    store.save_book("book", &state)?;
    r.target = 1;
    r.receive(Reply::Page(page(1)), &mut cx);
    r.after_present();
    r.flush_position()?;
    assert!(store.book("book").hidden_from_continue);
    assert_eq!(store.book("book").position.0, "page-1");
    assert_eq!(store.book("book").dictionary_set.as_deref(), Some("russian"));
    // Cached neighbours, stale generations and an undisplayed target must
    // not replace the last submitted position at any lifecycle barrier.
    r.receive(Reply::Page(page(2)), &mut cx);
    let mut stale = (*page(0)).clone();
    stale.generation = 0;
    r.receive(Reply::Page(Arc::new(stale)), &mut cx);
    r.target = 3;
    r.receive(Reply::Page(page(3)), &mut cx);
    r.on_sleep();
    assert_eq!(store.book("book").page, 1);
    r.on_quit()?;
    assert_eq!(store.book("book").page, 1);
    r.close()?;
    assert_eq!(store.book("book").page, 1);
    // Close let the pages go; page 3 arrives again for the rest.
    r.receive(Reply::Page(page(3)), &mut cx);
    r.after_present();
    r.on_sleep();
    assert_eq!(store.book("book").page, 3);
    r.target = 4;
    r.receive(Reply::Page(page(4)), &mut cx);
    r.after_present();
    r.on_quit()?;
    assert_eq!(store.book("book").page, 4);
    r.target = 5;
    r.receive(Reply::Page(page(5)), &mut cx);
    r.after_present();
    r.close()?;
    assert_eq!(store.book("book").page, 5);

    // An actual filesystem failure is visible, blocks close/exit, and
    // survives sleep until recovery. Retrying saves the latest display.
    *cx.toast = None;
    let backup = root.with_extension("backup");
    std::fs::rename(&root, &backup)?;
    std::fs::write(&root, b"blocked directory")?;
    r.target = 6;
    r.receive(Reply::Page(page(6)), &mut cx);
    r.after_present();
    assert!(r.persistence.flush().is_err());
    r.on_background(&mut cx);
    assert!(cx.toast.is_some());
    assert!(r.save_error.is_some());
    *cx.toast = None;
    r.on_background(&mut cx);
    assert!(cx.toast.is_none(), "an unrelated wakeup doesn't toast the same failure again");
    assert!(r.close().is_err());
    assert!(r.on_quit().is_err());
    r.on_sleep();
    assert!(r.save_error.is_some());
    std::fs::remove_file(&root)?;
    std::fs::rename(&backup, &root)?;
    r.close()?;
    assert!(r.save_error.is_none());
    assert_eq!(store.book("book").page, 6);
    drop(r);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

/// A reader on page `at` of a laid-out book with `pages` pages, its
/// label loaded from `saved` as on open.
fn end_reader(name: &str, pages: usize, at: usize, saved: BookState) -> (Reader, std::sync::mpsc::Receiver<Command>) {
    remove_store(name);
    let (mut r, commands) = test_reader(name);
    r.store.save_book("book", &saved).unwrap();
    r.finished = saved.finished;
    r.rereading = saved.finished && saved.rereading;
    r.did_not_finish = saved.did_not_finish && !saved.finished;
    r.pages = pages;
    r.layout = LayoutState::Idle { trying: false };
    r.target = at;
    r.shown = Some(test_page(1, at));
    (r, commands)
}

fn tap_side(r: &mut Reader, theme: &Theme, forward: bool, next: usize) -> Action {
    let action = tap_unpresented(r, theme, forward, next);
    r.after_present();
    action
}

/// `tap_side` without the frame reaching the screen.
fn tap_unpresented(r: &mut Reader, theme: &Theme, forward: bool, next: usize) -> Action {
    r.cache.insert(test_page(1, next), (r.target, 0));
    let p = crate::geom::Point::new(if forward { 550 } else { 50 }, 400);
    let mut action = Action::None;
    test_cx(theme, |cx| {
        r.on_gesture(Gesture::Down(p), cx);
        action = r.on_gesture(Gesture::Tap(p), cx);
    });
    action
}

fn saved_state(r: &mut Reader) -> BookState {
    r.persistence.flush().unwrap();
    r.store.book("book")
}

#[test]
fn jumps_never_mark_the_book_and_a_forward_turn_onto_the_last_page_does() {
    let theme = Theme::for_dpi(150);
    let name = "end-jumps";
    let (mut r, commands) = end_reader(name, 5, 3, BookState::default());
    let not_marked = |r: &mut Reader, how: &str| {
        assert_eq!(r.shown.as_ref().unwrap().number, 4, "{how}: on the last page");
        assert!(!r.finished && !saved_state(r).finished, "{how} doesn't mark");
        place(r, 3);
    };
    // The progress slider, even by one page.
    r.cache.insert(test_page(1, 4), (3, 0));
    test_cx(&theme, |cx| r.go_to(4, false, cx));
    r.after_present();
    not_marked(&mut r, "the slider");
    // Contents, search hits, links, footnotes, bookmarks and Go there all
    // jump to a position: one already laid out, and one the book thread finds.
    r.cache.insert(test_page(1, 4), (3, 0));
    test_cx(&theme, |cx| {
        r.jump_position(Some(4), Position("page-4".into()), cx);
    });
    not_marked(&mut r, "a jump to a cached page");
    r.cache.reset(1);
    test_cx(&theme, |cx| {
        r.jump_away(None, Position("page-4".into()), cx);
        let jump = r.jump;
        assert!(jump > 0);
        r.receive(Reply::Jumped { jump, page: test_page(1, 4) }, cx);
    });
    not_marked(&mut r, "a jump the book thread finds");
    // A layout change that lands on the last page.
    r.layout = LayoutState::Running { trying: false, notice: Notice::Hidden };
    r.target = 4;
    test_cx(&theme, |cx| r.receive(Reply::Page(test_page(1, 4)), cx));
    not_marked(&mut r, "a layout change");
    // Opening at the saved position on the last page.
    let (mut opened, _opened_commands) = end_reader("end-jumps-open", 5, 0, BookState::default());
    opened.shown = None;
    opened.layout = LayoutState::Running { trying: false, notice: Notice::Hidden };
    test_cx(&theme, |cx| {
        opened.receive(
            Reply::Opened {
                columns: 1,
                contents_pending: false,
                generation: 1,
                metadata: Metadata::default(),
                toc: Default::default(),
                page_map: Default::default(),
                pages: 5,
                current: 4,
                part: 0,
                pdf: None,
                lost: false,
                flows: vec![],
                starts: vec![],
            },
            cx,
        );
        opened.receive(Reply::Page(test_page(1, 4)), cx);
    });
    opened.after_present();
    not_marked(&mut opened, "the position restored on open");

    // The end sheet's mark waits for the sheet: a sleep before it showed
    // drops both, so the bare page after waking marks nothing.
    place(&mut r, 4);
    tap_unpresented(&mut r, &theme, true, 4);
    assert!(matches!(r.overlay, Overlay::End(_)));
    r.on_sleep();
    r.after_present();
    assert!(!r.finished && !saved_state(&mut r).finished, "an unseen end sheet doesn't mark");
    place(&mut r, 3);
    r.save_pending = true;
    // Like its position, the mark waits for the page to reach the screen:
    // a sleep before then saves neither, the frame after waking both.
    r.after_present();
    tap_unpresented(&mut r, &theme, true, 4);
    r.on_sleep();
    let state = r.store.book("book");
    assert!(!state.finished && state.page == 3, "nothing saved for an unseen page");
    // A forward turn onto the last page marks it, with nothing drawn but the page.
    r.after_present();
    assert!(matches!(r.overlay, Overlay::None));
    let state = saved_state(&mut r);
    assert!(state.finished && !state.rereading && state.status_at > 0 && state.page == 4);
    let _ = commands.try_iter().count();
    drop((r, opened));
    remove_store(name);
    remove_store("end-jumps-open");
}

#[test]
fn a_tap_past_the_last_page_opens_the_sheet_with_undo_next_and_home() {
    use crate::geom::Point;
    let theme = Theme::for_dpi(150);
    let name = "end-sheet";
    let (mut r, _commands) = end_reader(name, 5, 4, BookState::default());
    // Three books in the folder, in natural order: 1, 2, 10.
    let folder = std::path::Path::new("/books/series");
    let books: Vec<_> = ["Book 10", "Book 2", "Book 1"]
        .iter()
        .enumerate()
        .map(|(i, title)| {
            let mut book = crate::library::selection_tests::book(i);
            book.path = folder.join(format!("{title}.epub"));
            book.metadata.title = format!("The {title}");
            book
        })
        .collect();
    let mut elsewhere = crate::library::selection_tests::book(7);
    elsewhere.path = "/books/Book 3.epub".into();
    let index = crate::library::LibraryIndex {
        version: crate::library::LibraryIndex::VERSION,
        books: [books.clone(), vec![elsewhere]].concat(),
        empty_folders: vec![],
    };
    r.store.save_library(&index).unwrap();
    r.book_path = Some(folder.join("Book 2.epub"));
    r.metadata.title = "The Book 2".into();
    let open = |r: &mut Reader| {
        tap_side(r, &theme, true, 4);
        let Overlay::End(sheet) = &r.overlay else { panic!("the sheet opens") };
        sheet.buttons()
    };

    // Without a snapshot-provided next_book, opening the sheet does not parse
    // `library.json` on the UI thread.
    let (undo, _, next) = open(&mut r);
    assert!(next.is_none() && r.next_book.is_none(), "never reads library.json on the UI thread");
    tap_at(&mut r, &theme, undo.center());
    r.next_book(crate::document::prelayout::next_in_folder(&index, &folder.join("Book 2.epub")).cloned());

    // Reached by a jump, so not yet marked: the tap past marks it, once
    // the sheet is on screen.
    tap_unpresented(&mut r, &theme, true, 4);
    assert!(!saved_state(&mut r).finished, "not before the sheet shows");
    r.after_present();
    let Overlay::End(sheet) = &r.overlay else { panic!("the sheet opens") };
    let (undo, _, next) = sheet.buttons();
    assert!(next.is_some(), "the folder has a next book");
    assert_eq!(r.next_book.as_ref().map(|b| b.metadata.title.as_str()), Some("The Book 10"));
    let marked = saved_state(&mut r);
    assert!(marked.finished && marked.status_at > 0);
    // Undo unmarks it and closes the sheet.
    tap_at(&mut r, &theme, undo.center());
    assert!(matches!(r.overlay, Overlay::None));
    let undone = saved_state(&mut r);
    assert!(!undone.finished && !undone.rereading && undone.status_at >= marked.status_at);
    // Tapping past again marks it again. A tap outside, a backward swipe
    // and the back button close the sheet; the book stays finished.
    open(&mut r);
    assert!(saved_state(&mut r).finished);
    tap_at(&mut r, &theme, Point::new(300, 100));
    assert!(matches!(r.overlay, Overlay::None) && r.target == 4);
    open(&mut r);
    r.cache.insert(test_page(1, 3), (4, 0));
    test_cx(&theme, |cx| {
        r.on_gesture(
            Gesture::Swipe { dir: Direction::Right, from: Point::new(100, 400), to: Point::new(500, 400) },
            cx,
        );
    });
    assert!(matches!(r.overlay, Overlay::None) && r.shown.as_ref().unwrap().number == 3, "closed and turned back");
    place(&mut r, 4);
    open(&mut r);
    r.cache.insert(test_page(1, 3), (4, 0));
    test_cx(&theme, |cx| {
        r.on_key(KeyAction::PageNext, cx);
        assert!(matches!(r.overlay, Overlay::End(_)), "forward does nothing over the sheet");
        r.on_key(KeyAction::PagePrev, cx);
    });
    assert!(matches!(r.overlay, Overlay::None) && r.shown.as_ref().unwrap().number == 3);
    assert!(saved_state(&mut r).finished);
    // Next closes the book and opens the next one in the folder.
    place(&mut r, 4);
    let (_, _, next) = open(&mut r);
    let mut action = Action::None;
    test_cx(&theme, |cx| {
        r.on_gesture(Gesture::Down(next.unwrap().center()), cx);
        action = r.on_gesture(Gesture::Tap(next.unwrap().center()), cx);
    });
    assert!(matches!(action, Action::Pop));
    assert!(matches!(r.take_leave(), Leave::Next(book) if book.path == folder.join("Book 10.epub")));
    assert!(matches!(r.take_leave(), Leave::Back), "asked once");
    drop(r);

    // The last book in the folder: no Next, and Home goes home.
    let (mut r, _commands) = end_reader(name, 1, 0, BookState::default());
    r.book_path = Some(folder.join("Book 10.epub"));
    tap_side(&mut r, &theme, true, 0);
    let Overlay::End(sheet) = &r.overlay else { panic!("a one-page book's sheet") };
    let (_, home, next) = sheet.buttons();
    assert!(next.is_none(), "no next book at the end of the folder");
    tap_at(&mut r, &theme, home.center());
    assert!(matches!(r.take_leave(), Leave::Home));
    assert!(r.store.book("book").finished, "saved on close");
    drop(r);

    // The user guide has no end sheet: forward on its last page does nothing.
    let (mut r, _commands) = end_reader(name, 1, 0, BookState::default());
    r.id = crate::guide::ID.into();
    tap_side(&mut r, &theme, true, 0);
    assert!(matches!(r.overlay, Overlay::None) && !r.finished);
    drop(r);
    remove_store(name);
}

#[test]
fn the_finished_sheet_counts_saved_and_unwritten_reading() {
    let theme = Theme::for_dpi(150);
    let name = "end-read";
    // The sheet's line after the last page was read for `secs`, unwritten.
    let read_line = |saved: BookState, secs: u64| {
        let (mut r, _commands) = end_reader(name, 5, 4, saved.clone());
        r.stats_saved = saved.stats.unwrap_or_default();
        if secs > 0 {
            let unix = time_from_noon(&mut r);
            let at = Moment { mono: Instant::now() - Duration::from_secs(secs), unix };
            r.stats.show(at, PageMark { generation: 1, number: 4, offset: None, pages: 1 }, Turn::Jump);
        }
        tap_side(&mut r, &theme, true, 4);
        let Overlay::End(sheet) = &r.overlay else { panic!("the sheet opens") };
        let line = sheet.read().map(str::to_owned);
        drop(r);
        remove_store(name);
        line
    };
    let earlier = crate::stats::BookStats {
        read_secs: 3600,
        days_read: 2,
        last_read_day: "2020-01-02".into(),
        ..Default::default()
    };
    let saved = BookState { stats: Some(earlier), ..Default::default() };
    assert_eq!(read_line(saved.clone(), 0).as_deref(), Some("Read in 1 h across 2 days"));
    // Today's sitting, not yet written, adds its time and its day.
    assert_eq!(read_line(saved, 120).as_deref(), Some("Read in 1 h 2 min across 3 days"));
    assert_eq!(read_line(BookState::default(), 120).as_deref(), Some("Read in 2 min"), "read in one sitting");
    assert_eq!(read_line(BookState::default(), 30), None, "under a minute");
}

#[test]
fn a_pdf_is_finished_only_by_turning_onto_the_last_part_of_the_last_page() {
    let (mut r, _commands) = end_reader("end-pdf-parts", 5, 3, BookState::default());
    let part = |part| Page { part, parts: 2, ..(*test_page(1, 4)).clone() };
    r.turned_forward_onto(&part(0));
    assert!(!r.finished);
    r.turned_forward_onto(&part(1));
    assert!(r.finished);
    drop(r);
    remove_store("end-pdf-parts");
}

#[test]
fn turning_pages_in_a_finished_book_rereads_it_until_the_end_again() {
    let theme = Theme::for_dpi(150);
    let name = "end-reread";
    let finished = BookState { finished: true, status_at: 100, ..Default::default() };
    let (mut r, _commands) = end_reader(name, 5, 1, finished.clone());
    // Looking around: a backward turn and a jump don't start a re-read.
    tap_side(&mut r, &theme, false, 0);
    r.cache.insert(test_page(1, 2), (2, 0));
    test_cx(&theme, |cx| {
        r.jump_position(Some(2), Position("page-2".into()), cx);
    });
    assert_eq!(r.shown.as_ref().unwrap().number, 2);
    r.after_present();
    let state = saved_state(&mut r);
    assert!(state.finished && !state.rereading);
    // The first forward turn does, keeping the finished date.
    tap_side(&mut r, &theme, true, 3);
    let state = saved_state(&mut r);
    assert!(state.finished && state.rereading && state.status_at == 100 && state.continues());
    // The end again ends the re-read and moves the date.
    tap_side(&mut r, &theme, true, 4);
    let state = saved_state(&mut r);
    assert!(state.finished && !state.rereading && state.status_at > 100);
    let date = state.status_at;
    // Paging back and on in the same session doesn't start another.
    tap_side(&mut r, &theme, false, 3);
    tap_side(&mut r, &theme, false, 2);
    tap_side(&mut r, &theme, true, 3);
    let state = saved_state(&mut r);
    assert!(!state.rereading && state.status_at == date);
    drop(r);
    // A session whose first forward turn lands on the last page leaves
    // a finished book as it was.
    let (mut r, _commands) = end_reader(name, 5, 3, finished);
    tap_side(&mut r, &theme, true, 4);
    tap_side(&mut r, &theme, false, 3);
    tap_side(&mut r, &theme, false, 2);
    tap_side(&mut r, &theme, true, 3);
    let state = saved_state(&mut r);
    assert!(state.finished && !state.rereading && state.status_at == 100);
    drop(r);
    // A did-not-finish book stays DNF when peeking or paging back, and resumes
    // on the first forward page turn.
    let dnf = BookState { did_not_finish: true, status_at: 100, ..Default::default() };
    let (mut r, _commands) = end_reader(name, 5, 1, dnf);
    tap_side(&mut r, &theme, false, 0);
    let state = saved_state(&mut r);
    assert!(state.did_not_finish && state.status_at == 100);
    tap_side(&mut r, &theme, true, 1);
    let state = saved_state(&mut r);
    assert!(!state.did_not_finish && !state.finished && state.status_at > 100 && state.continues());
    drop(r);
    remove_store(name);
}

#[test]
fn opening_notice_is_deferred_and_uses_one_full_ui_refresh_when_slow() {
    let theme = Theme::for_dpi(150);
    let (mut r, _) = test_reader("opening-defer");
    // Immediately after open, Reader leaves the canvas intact until OPENING_NOTICE_DELAY.
    assert!(r.waiting_for_open());
    assert!(r.fills_canvas() && r.keeps_canvas());
    assert!(r.deadline().is_some());
    let mut canvas = crate::gfx::Canvas::new(r.screen.w as u32, r.screen.h as u32);
    canvas.fill(119);
    let (mut text, mut icons, mut hints) =
        (crate::gfx::TextRenderer::new(), crate::gfx::IconRenderer::default(), Vec::new());
    r.draw(&mut DrawCx::english(&mut canvas, &mut text, &mut icons, &theme, &mut hints));
    assert!(canvas.gray_data().iter().all(|&p| p == 119), "canvas left untouched during grace period");
    // When the 150 ms timer fires before page 0 arrives, it requests one full Ui refresh.
    let due = r.opening_notice_at.unwrap();
    let mut toast = None;
    let mut forced = Vec::new();
    let mut needs_redraw = false;
    let mut cx = EventCx {
        theme: &theme,
        screen: r.screen,
        now: due,
        battery: None,
        toast: &mut toast,
        forced: &mut forced,
        needs_redraw: &mut needs_redraw,
        swipe: &mut None,
        dark: false,
        l10n: L10n::default(),
    };
    r.on_tick(&mut cx);
    assert!(!r.waiting_for_open());
    assert!(!r.fills_canvas());
    assert!(needs_redraw);
    assert_eq!(forced, vec![crate::platform::Update { rect: r.screen, mode: RefreshMode::Ui }]);
    // The notice appears once, in the middle: no status line above it.
    canvas.fill(crate::ui::theme::PAPER);
    r.draw(&mut DrawCx::english(&mut canvas, &mut text, &mut icons, &theme, &mut hints));
    let status = (theme.mm(16.0) * r.screen.w) as usize..(theme.mm(26.0) * r.screen.w) as usize;
    assert!(canvas.gray_data()[status].iter().all(|&p| p == crate::ui::theme::PAPER));
    // If page 0 arrives before the deadline, the timer is cleared cleanly.
    let (mut r2, _) = test_reader("opening-fast");
    assert!(r2.opening_notice_at.is_some());
    test_cx(&theme, |cx| r2.display(test_page(1, 0), cx));
    assert!(r2.opening_notice_at.is_none());
    assert!(r2.fills_canvas() && !r2.keeps_canvas());
    let _ = std::fs::remove_dir_all(settings_path(&r).parent().unwrap());
    let _ = std::fs::remove_dir_all(settings_path(&r2).parent().unwrap());
}

#[test]
fn an_untitled_book_is_named_by_its_file() {
    let theme = Theme::for_dpi(150);
    let (mut r, _) = test_reader("untitled");
    r.book_path = Some("/books/Field Notes.pdf".into());
    let opened = |title: &str| Reply::Opened {
        columns: 1,
        contents_pending: false,
        generation: 1,
        metadata: Metadata { title: title.into(), ..Metadata::default() },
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
    test_cx(&theme, |cx| r.receive(opened(""), cx));
    assert_eq!(r.metadata.title, "Field Notes");
    test_cx(&theme, |cx| r.receive(opened("A Quiet Test Book"), cx));
    assert_eq!(r.metadata.title, "A Quiet Test Book");
}
