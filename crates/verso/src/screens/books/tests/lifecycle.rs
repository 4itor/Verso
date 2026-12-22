//! Relayout, returning from the reader, sleep and quit, the KOReader
//! import, opened ordering and rescans.

use super::*;
use crate::screens::books::navigation::relayout_stack_from;

#[test]
fn prelayout_respects_power_and_mode_changes() -> anyhow::Result<()> {
    use crate::platform::Battery;
    use crate::store::PrelayoutMode::{Automatic, ChargingOnly, Off};

    let dir = tempfile::tempdir()?;
    let store = Store::at(dir.path().join("data"));
    let (worker, commands) = Worker::recording_stub();
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books = browsing_books(&t, screen, Rc::new(worker), store.clone());
    let charging = Some(Battery { percent: 10, charging: true });
    let low = Some(Battery { percent: 19, charging: false });
    let normal = Some(Battery { percent: 20, charging: false });
    for (mode, battery, allowed) in [
        (Automatic, None, true),
        (Automatic, low, false),
        (Automatic, normal, true),
        (Automatic, charging, true),
        (ChargingOnly, None, false),
        (ChargingOnly, charging, true),
        (ChargingOnly, normal, false),
        (Off, charging, false),
    ] {
        store.update_settings(|s| s.prelayout = mode)?;
        books.update_prelayout(battery);
        assert_eq!(books.prelayout_due, allowed);
        assert_eq!(commands.try_iter().any(|c| matches!(c, Command::StopPrelayout)), !allowed);
        // A scan or a wake can re-arm the timer independently of power.
        with_cx(&t, screen, |cx| {
            cx.battery = battery;
            books.start_prelayout(cx);
        });
        assert_eq!(commands.try_iter().any(|c| matches!(c, Command::Prelayout { .. })), allowed);
        assert!(!books.prelayout_due);
    }
    Ok(())
}

#[test]
fn turning_the_screen_keeps_home_library_page_open_book_and_settings() -> anyhow::Result<()> {
    let (store, root) = collection_fixture("relayout")?;
    let t = Theme::for_dpi(300);
    let portrait = Rect::new(0, 0, 1272, 1696);
    let landscape = Rect::new(0, 0, 1696, 1272);
    let worker = Rc::new(Worker::stub());
    let snapshot = |screens: &[&dyn Screen]| {
        let mut state = RelayoutState::default();
        for s in screens {
            s.relayout_state(&mut state);
        }
        state
    };
    let rebuilt = |state: &RelayoutState, worker: Rc<Worker>| {
        let mut books = Books::with_library(&t, landscape, worker, store.clone(), Some(LibraryWorker::stub()));
        books.reopen_after_relayout(state, &t, None);
        books
    };

    // Home stays Home.
    let mut books = Books::with_library(&t, portrait, worker.clone(), store.clone(), Some(LibraryWorker::stub()));
    assert!(books.is_home());
    let state = snapshot(&[&books]);
    assert_eq!(state, RelayoutState::default());
    books.on_quit()?;
    let books = rebuilt(&state, worker.clone());
    assert!(books.is_home() && books.reader.is_none());
    assert_eq!(books.screen, landscape);
    drop(books);

    // A Library folder keeps its page.
    let nested = PathBuf::from("/books/Fiction/Nested");
    let mut books = browsing_books(&t, portrait, worker.clone(), store.clone());
    with_cx(&t, portrait, |cx| {
        books.navigate(Some(nested.clone()), cx);
        let next = books.pager.rect().split_right(t.target).0.center();
        tap(&mut books, next, cx);
        assert_eq!(books.pager.page, 1);
    });
    let state = snapshot(&[&books]);
    assert_eq!(state, RelayoutState { library_open: true, ..Default::default() });
    books.on_quit()?;
    let id = books.grid_book(books.grid.cells()[0].0).unwrap().id.clone();
    let books = rebuilt(&state, worker.clone());
    assert!(books.is_in_library() && !books.is_home());
    assert_eq!(books.navigation.folder.as_ref(), Some(&nested));
    assert_eq!(books.pager.page, 1, "the same folder page");
    drop(books);

    // A book opened from that page reopens at its saved place, over the
    // same Library page, with a new generation.
    store.save_book(
        &id,
        &BookState {
            position: crate::document::Position("chapter-3".into()),
            progress: 2500,
            raw_progress: Some(2000),
            ..Default::default()
        },
    )?;
    let mut books = browsing_books(&t, portrait, worker.clone(), store.clone());
    with_cx(&t, portrait, |cx| {
        books.navigate(Some(nested.clone()), cx);
        books.open(id.clone(), cx);
    });
    let expected_next =
        crate::document::prelayout::next_in_folder(&books.index, books.reader_path.as_deref().unwrap()).cloned();
    assert!(expected_next.is_some());
    let state = snapshot(&[&books]);
    assert_eq!(
        state,
        RelayoutState {
            open_book: Some(id.clone()),
            next_book: expected_next,
            library_open: true,
            settings: Vec::new(),
            in_stats: None,
            setup: None,
            book_generation: 1
        }
    );
    books.on_quit()?;
    drop(books);
    let (recording, commands) = Worker::recording_stub();
    let mut books = rebuilt(&state, Rc::new(recording));
    assert_eq!(books.open_book_id(), Some(id.as_str()));
    let open = commands.try_iter().find_map(|c| match c {
        Command::Open { generation, layout, position, progress, .. } => {
            Some((generation, layout.width, position, progress))
        }
        _ => None,
    });
    assert_eq!(open, Some((2, 1696, crate::document::Position("chapter-3".into()), 2000)));
    with_cx(&t, landscape, |cx| books.returned(cx));
    assert!(books.is_in_library());
    assert_eq!(books.navigation.folder.as_ref(), Some(&nested));
    drop(books);

    // Settings (the list and a page under a page) and setup over a book
    // come back on top of the reopened book.
    let mut books = browsing_books(&t, portrait, worker.clone(), store.clone());
    with_cx(&t, portrait, |cx| books.open(id.clone(), cx));
    use crate::screens::settings::{Env, PageId, SettingsScreen};
    let net = std::sync::Arc::new(crate::screens::top_drawer::DrawerWorker::new(
        std::sync::Arc::new(crate::screens::top_drawer::DeviceNet),
        store.wifi(),
        worker.waker(),
    ));
    let env = Env {
        store: store.clone(),
        waker: worker.waker(),
        net: net.clone(),
        open_book: Some(id.clone()),
        library: books.library_snapshot(),
    };
    let list = crate::screens::settings::open_list(&t, portrait, &env);
    let (display, dark) = (PageId::Display.open(&t, portrait, &env), PageId::DarkMode.open(&t, portrait, &env));
    // Setup run again over Settings keeps its page.
    let resume = crate::screens::setup::SetupResume { page: 1, ..Default::default() };
    let setup = crate::screens::setup::SetupScreen::resume(&t, portrait, store.clone(), worker.waker(), &resume);
    let state = snapshot(&[&books, list.as_ref(), display.as_ref(), dark.as_ref(), &setup]);
    let pages = [SettingsScreen::List, SettingsScreen::Page(PageId::Display), SettingsScreen::Page(PageId::DarkMode)];
    assert_eq!(state.settings, pages);
    assert_eq!(state.open_book.as_deref(), Some(id.as_str()));
    assert_eq!(state.setup, Some(resume));
    books.on_quit()?;
    drop((books, list, display, dark, setup));
    let books = Books::with_library(&t, landscape, worker.clone(), store.clone(), Some(LibraryWorker::stub()));
    let stack = relayout_stack_from(books, &state, &t, store.clone(), worker.waker(), net.clone(), None);
    assert_eq!(stack.len(), 5);
    let after = snapshot(&stack.iter().map(|s| s.as_ref()).collect::<Vec<_>>());
    assert_eq!(after, RelayoutState { book_generation: state.book_generation + 1, ..state });
    drop(stack);

    // An interface font or language change rebuilds onto the same Settings
    // page and keeps the open book's reader: nothing is opened or laid out
    // again, and what the reader keeps up takes the new language.
    let (recording, commands) = Worker::recording_stub();
    let recording = Rc::new(recording);
    let mut books = browsing_books(&t, portrait, recording.clone(), store.clone());
    with_cx(&t, portrait, |cx| books.open(id.clone(), cx));
    let list = crate::screens::settings::open_list(&t, portrait, &env);
    let (display, font) = (PageId::Display.open(&t, portrait, &env), PageId::InterfaceFont.open(&t, portrait, &env));
    let state = snapshot(&[&books, list.as_ref(), display.as_ref(), font.as_ref()]);
    books.reader.as_mut().unwrap().show_search_bar(&t);
    books.on_quit()?;
    let kept = books.take_reader();
    assert!(kept.is_some() && books.reader.is_none());
    drop((books, list, display, font));
    let _ = commands.try_iter().count();
    let books = Books::with_library(&t, portrait, recording.clone(), store.clone(), Some(LibraryWorker::stub()));
    store.update_settings(|s| s.language = "ru".into())?;
    let mut stack = relayout_stack_from(books, &state, &t, store.clone(), recording.waker(), net, kept);
    let after = snapshot(&stack.iter().map(|s| s.as_ref()).collect::<Vec<_>>());
    assert_eq!(after, state, "the same pages and book, in the same generation");
    assert_eq!(after.settings.last(), Some(&SettingsScreen::Page(PageId::InterfaceFont)));
    assert!(!commands.try_iter().any(|c| matches!(c, Command::Open { .. } | Command::Layout { .. })));
    let reader = stack[0].take_reader().expect("the kept reader").reader;
    assert_eq!(reader.kept_text(), (crate::i18n::locale("ru"), Some("Все".to_owned())));
    drop(stack);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn returning_over_a_book_closes_it_only_when_its_file_was_removed() -> anyhow::Result<()> {
    let (store, root) = collection_fixture("removed-book")?;
    let file = root.join("open.epub");
    std::fs::write(&file, b"epub")?;
    let mut settings = store.settings();
    settings.library_folders.get_or_insert_default().push(root.clone());
    store.save_settings(&settings)?;
    let mut index = store.library();
    index.books[0].path = file.clone();
    store.save_library(&index)?;
    let book = index.books[0].clone();
    store.select_home_book(&book);
    store.save_book(&book.id, &BookState { last_opened: 7, progress: 1000, ..Default::default() })?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    // No library worker: its scan of `root` would replace the fixture's
    // index and Home summary mid-test, so the book could vanish.
    let mut books =
        Books::with_library(&t, screen, Rc::new(Worker::stub()), store.clone(), Some(LibraryWorker::stub()));
    let mut toast = None;
    with_cx(&t, screen, |cx| {
        assert!(books.top_drawer_book().is_none(), "Home has no open book");
        books.open(book.id.clone(), cx);
        assert!(books.reader.is_some());
        books.on_wake(std::time::Instant::now());
        assert!(books.reader.as_ref().unwrap().woke_for_sync(), "a wake reaches the open book");
        assert!(books.allows_top_drawer(), "plain reading allows the drawer");
        assert!(books.top_drawer_book().is_some(), "open book exposes its header context");
        // In-book drawer Search opens search; CloseBook closes the book back to Home.
        assert!(matches!(books.on_top_drawer_book(TopDrawerBookAction::Search, cx), Action::None));
        assert!(!books.allows_top_drawer(), "in-book search is open");
        assert!(matches!(books.on_top_drawer_book(TopDrawerBookAction::CloseBook, cx), Action::None));
        assert!(books.reader.is_none() && books.is_home());
        assert!(books.top_drawer_book().is_none());
        books.open(book.id.clone(), cx);
        books.on_return(cx);
        assert!(books.reader.is_some(), "the book is still there");
        std::fs::remove_file(&file).unwrap();
        books.on_return(cx);
        assert!(books.reader.is_none() && books.is_home());
        toast = cx.toast.take();
    });
    assert_eq!(toast.map(|t| t.text), Some("Book was removed".to_owned()));
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn home_reader_uses_authoritative_position_and_returns_to_home() -> anyhow::Result<()> {
    let (store, root) = collection_fixture("home-return")?;
    let mut index = store.library();
    index.books[0].metadata.language = "ru".into();
    store.save_library(&index)?;
    let book = index.books[0].clone();
    let state = BookState {
        position: crate::document::Position("authoritative-anchor".into()),
        last_opened: 7,
        progress: 1000,
        ..Default::default()
    };
    store.select_home_book(&book);
    store.save_book(&book.id, &state)?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books = Books::with_store(&t, screen, Rc::new(Worker::stub()), store.clone());
    assert!(books.home.books.iter().any(|entry| entry.book.id == book.id && entry.book.metadata.language == "ru"));
    assert_eq!(books.reading_book(&book.id).unwrap().metadata.language, "ru");
    with_cx(&t, screen, |cx| {
        let point = Point::new(t.margin + 10, books.home_view.continue_rect.y + 10);
        tap(&mut books, point, cx);
        assert!(books.reader.is_some());
        // Reader-owned overlays can push management through the outer
        // library screen, while retaining this reader and its query.
        books.reader.as_mut().unwrap().lookup("Hello", crate::screens::dictionary::Tab::Dictionary, cx);
        let manage = Point::new(screen.w / 2, screen.h - t.mm(20.0));
        books.on_gesture(Gesture::Down(manage), cx);
        assert!(matches!(books.on_gesture(Gesture::Tap(manage), cx), Action::Push(_)));
        assert!(books.reader.is_some());
        books.on_background(cx);
        assert!(!books.browsing_ready && books.index.books.is_empty());
        let mut updated = state.clone();
        updated.progress = 6789;
        store.save_book(&book.id, &updated).unwrap();
        books.returned(cx);
        assert!(books.is_home());
        assert_eq!(books.home.resume().unwrap().status.progress, 6789);
        assert_eq!(books.states.get(&book.id).unwrap().progress, 6789);
        assert!(!books.browsing_ready);
        assert_eq!(store.book(&book.id).position.0, "authoritative-anchor");
        books.home_active = false;
        books.navigation.folder = Some("/books/Fiction/Nested".into());
        books.refresh(&t);
        assert_eq!(books.states.get(&book.id).unwrap().progress, 6789);
    });
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn failed_open_from_home_returns_home_and_leaves_history_unchanged() -> anyhow::Result<()> {
    let (store, root) = collection_fixture("home-failed-open")?;
    let index = store.library();
    for (i, b) in index.books.iter().take(3).enumerate() {
        store.save_book(
            &b.id,
            &BookState {
                position: crate::document::Position("exact".into()),
                last_opened: i as u64 + 1,
                ..Default::default()
            },
        )?;
    }
    store.rebuild_home_summary(&index)?;
    // A real library worker may resolve covers while the open fails.
    // Compare persisted history, which cover repair must not change.
    let history = || -> anyhow::Result<Vec<_>> {
        let summary: Summary = serde_json::from_slice(&std::fs::read(root.join("home.json"))?)?;
        Ok(summary.books.into_iter().map(|entry| (entry.book.id, entry.status)).collect())
    };
    let before = history()?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books = Books::with_store(&t, screen, Rc::new(Worker::stub()), store.clone());
    assert_eq!(books.home_view.continue_id.as_deref(), Some("2"));
    with_cx(&t, screen, |cx| {
        // Open the oldest recent book, then fail before any page is shown.
        books.open("0".into(), cx);
        let reader = books.reader.as_mut().unwrap();
        reader.receive(Reply::Error { generation: books.generation, message: "fixture open failure".into() }, cx);
        assert!(reader.open_error().is_some());
        books.returned(cx);
        assert!(books.is_home() && books.reader.is_none());
        assert_eq!(books.home.resume().unwrap().book.id, "2", "a failed open never becomes the resume book");
        assert!(!books.browsing_ready);
    });
    assert_eq!(history()?, before, "a failed open adds no history");
    assert_eq!(store.book("0").last_opened, 1);
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn opened_changed_reorders_recently_read_with_grid_flash_and_defers_for_touch_and_overlays() -> anyhow::Result<()> {
    let (store, root) = collection_fixture("opened-live")?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books = browsing_books(&t, screen, Rc::new(Worker::stub()), store.clone());
    books.folder_preview = FolderPreview::Icon;
    let nested = PathBuf::from("/books/Fiction/Nested");
    let run_cx = |books: &mut Books, f: &dyn Fn(&mut Books, &mut EventCx)| -> Vec<crate::platform::Update> {
        let mut forced = Vec::new();
        let mut toast = None;
        let mut needs_redraw = false;
        let mut cx = EventCx {
            theme: &t,
            screen,
            l10n: L10n::default(),
            now: std::time::Instant::now(),
            toast: &mut toast,
            forced: &mut forced,
            needs_redraw: &mut needs_redraw,
            swipe: &mut None,
            battery: None,
            dark: false,
        };
        f(books, &mut cx);
        forced
    };
    let mark_opened = |books: &Books, id: &str, at: u64| -> anyhow::Result<()> {
        store.save_book(id, &BookState { last_opened: at, ..Default::default() })?;
        store.rebuild_home_summary(&books.index)?;
        Ok(())
    };

    // Leaf folder with 20 books (12 on page 1, 8 on page 2) in RecentlyRead + Icon mode.
    run_cx(&mut books, &|b, cx| {
        b.navigate(Some(nested.clone()), cx);
        b.set_sort(Sort::RecentlyRead, cx);
    });
    assert_eq!(books.pager.pages, 2);
    let page2_first = books.shown_book(12).unwrap().id.clone();
    assert!(!books.visible_book_ids().contains(&page2_first));

    // Background opened_changed moving a page-2 book to the top reorders with a grid-only Clean flash.
    mark_opened(&books, &page2_first, 100)?;
    books.library.post_opened_changed();
    let updates = run_cx(&mut books, &|b, cx| b.on_background(cx));
    assert_eq!(books.visible_book_ids()[0], page2_first);
    assert_eq!(updates, vec![crate::platform::Update { rect: books.grid.rect(), mode: RefreshMode::Clean }]);

    // When the visible page's book IDs are unchanged (editing page-1 order while viewing page 2), skip the flash.
    let page1_second = books.shown_book(1).unwrap().id.clone();
    run_cx(&mut books, &|b, cx| b.go_to_page(1, cx));
    let page2_before = books.visible_book_ids();
    mark_opened(&books, &page1_second, 200)?;
    books.library.post_opened_changed();
    let updates = run_cx(&mut books, &|b, cx| b.on_background(cx));
    assert_eq!(books.visible_book_ids(), page2_before);
    assert!(updates.is_empty(), "unchanged visible page skips the Clean flash: {updates:?}");
    assert_eq!(books.shown_book(0).unwrap().id, page1_second, "off-screen page 1 still reordered");

    // Defer while touching or while an overlay is open, then apply once both end.
    run_cx(&mut books, &|b, cx| b.go_to_page(0, cx));
    let deferred_id = books.shown_book(15).unwrap().id.clone();
    mark_opened(&books, &deferred_id, 300)?;
    books.library.post_opened_changed();
    let updates = run_cx(&mut books, &|b, cx| {
        b.on_gesture(Gesture::Down(Point::new(1, 1)), cx);
        b.on_background(cx);
    });
    assert!(books.pending_opened);
    assert_ne!(books.visible_book_ids()[0], deferred_id);
    assert!(updates.is_empty());

    // Ending touch while an overlay is open still defers.
    books.open_sort_menu(&t);
    let updates = run_cx(&mut books, &|b, cx| {
        b.on_gesture(Gesture::Cancel(Point::new(1, 1)), cx);
    });
    assert!(books.pending_opened);
    assert_ne!(books.visible_book_ids()[0], deferred_id);
    assert!(updates.is_empty());

    // Closing the overlay consumes pending_opened and flashes the grid.
    books.overlay = None;
    let updates = run_cx(&mut books, &|b, cx| assert!(b.apply_pending(cx)));
    assert!(!books.pending_opened);
    assert_eq!(books.visible_book_ids()[0], deferred_id);
    assert_eq!(updates, vec![crate::platform::Update { rect: books.grid.rect(), mode: RefreshMode::Clean }]);

    // Any explicit non-Home refresh() clears pending_opened.
    books.touching = true;
    books.library.post_opened_changed();
    run_cx(&mut books, &|b, cx| b.on_background(cx));
    assert!(books.pending_opened);
    books.refresh(&t);
    assert!(!books.pending_opened);
    books.touching = false;

    // Search in RecentlyRead also reorders live with a grid-only Clean flash.
    run_cx(&mut books, &|b, cx| {
        b.toggle_search(cx);
        b.search.as_mut().unwrap().keyboard.visible = false;
    });
    let search_target = books.shown_books().next_back().unwrap().id.clone();
    assert_ne!(books.visible_book_ids()[0], search_target);
    mark_opened(&books, &search_target, 400)?;
    books.library.post_opened_changed();
    let updates = run_cx(&mut books, &|b, cx| b.on_background(cx));
    assert_eq!(books.visible_book_ids()[0], search_target);
    assert_eq!(updates, vec![crate::platform::Update { rect: books.grid.rect(), mode: RefreshMode::Clean }]);

    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn opened_changed_on_home_invalidates_warm_up_and_rearms_warm_due() -> anyhow::Result<()> {
    let (store, root) = warm_fixture("opened-home", 0)?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books = Books::with_store(&t, screen, Rc::new(Worker::stub()), store.clone());
    wait_while(&mut books, &t, screen, |b| b.scanning || b.pending.is_none());
    assert!(books.is_home());

    // RecentlyRead + Icon on Home: opened_changed bumps warm_seq, re-arms warm_due,
    // and drops an in-flight WarmResult so old-order covers are not prefetched.
    books.sort = Sort::RecentlyRead;
    books.folder_preview = FolderPreview::Icon;
    books.warm_library(&t);
    let stale = wait_warm(&mut books);
    let seq = books.warm_seq;
    assert!(!books.warm_due);
    books.library.post_opened_changed();
    with_cx(&t, screen, |cx| books.on_background(cx));
    assert_ne!(books.warm_seq, seq);
    assert!(books.warm_due);
    assert_eq!(books.apply_warm(stale, &t), 0, "stale WarmResult must be dropped");
    assert!(!books.previews.has_order());

    // Non-Icon folder preview on Home also invalidates and re-arms warm_due in Title sort.
    books.sort = Sort::Title;
    books.folder_preview = FolderPreview::Stack;
    books.warm_due = false;
    let seq = books.warm_seq;
    books.library.post_opened_changed();
    with_cx(&t, screen, |cx| books.on_background(cx));
    assert_ne!(books.warm_seq, seq);
    assert!(books.warm_due);

    // Title + Icon on Home does not depend on opened.json: no unnecessary re-warm.
    books.sort = Sort::Title;
    books.folder_preview = FolderPreview::Icon;
    books.warm_due = false;
    let seq = books.warm_seq;
    books.library.post_opened_changed();
    with_cx(&t, screen, |cx| books.on_background(cx));
    assert_eq!(books.warm_seq, seq);
    assert!(!books.warm_due);

    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn sleep_and_quit_wait_for_navigation_and_failed_writes_show_a_toast() -> anyhow::Result<()> {
    let (store, root) = collection_fixture("navigation-writer")?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books = browsing_books(&t, screen, Rc::new(Worker::stub()), store.clone());
    books.pager.page = 1;
    books.save_navigation();
    // Sleep can come before the frame is presented; it still saves.
    books.on_sleep();
    assert_eq!(store.navigation().page(), 1);
    books.pager.page = 2;
    books.save_navigation();
    books.on_quit()?;
    assert_eq!(store.navigation().page(), 2);
    // A directory in place of the temporary file makes every write fail.
    let tmp = root.join("library-navigation.json.tmp");
    std::fs::create_dir(&tmp)?;
    books.pager.page = 0;
    books.save_navigation();
    books.after_present();
    assert!(books.navigation_error.is_none(), "presenting never waits for the write");
    with_cx(&t, screen, |cx| {
        let started = std::time::Instant::now();
        while books.navigation_error.is_none() && started.elapsed() < std::time::Duration::from_secs(5) {
            std::thread::yield_now();
            books.on_background(cx);
        }
        assert!(books.deadline().is_some());
        books.on_tick(cx);
        assert!(cx.toast.as_ref().unwrap().text.starts_with("Couldn't save library navigation"));
    });
    // Quitting retries the newest navigation and reports the failure once,
    // without refusing to exit.
    books.on_quit()?;
    assert!(books.navigation_error.take().is_some());
    assert_eq!(books.navigation_writer.errors().count(), 0);
    std::fs::remove_dir(&tmp)?;
    books.on_sleep();
    assert_eq!(store.navigation().page(), 0);
    assert!(books.navigation_error.is_none());
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn sleep_art_follows_the_last_book_when_search_or_collections_hide_continue() -> anyhow::Result<()> {
    let (store, root) = collection_fixture("sleep-cover")?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books = browsing_books(&t, screen, Rc::new(Worker::stub()), store.clone());
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/library3.epub");
    let mut index = (*books.index).clone();
    index.books[0].path = path.clone();
    index.books[0].metadata = library::epub::read(&path)?;
    books.index = Arc::new(index);
    let id = books.index.books[0].id.clone();
    covers::prepare_sleep(
        &books.index.books[0].clone(),
        &store,
        600,
        800,
        false,
        crate::store::SleepBackground::Black,
    )?;
    let mut index = (*books.index).clone();
    index.books[0].path = root.join("source-book-removed.epub");
    books.index = Arc::new(index);
    books.set_book_state(id, BookState { last_opened: 10, ..Default::default() });
    books.home_view.continue_id = None;
    let cover = |books: &mut Books| matches!(books.sleep_art(600, 800), Some(SleepArt::Cover(_)));
    assert!(cover(&mut books));
    with_cx(&t, screen, |cx| books.toggle_search(cx));
    assert!(cover(&mut books));
    // The setting names the cached cover: White prepares its own file,
    // with white bars, and shows it. Until it is prepared, the other
    // background's cover shows instead of the title. (The book's source
    // is the removed path above, so prepare from the fixture again.)
    let mut index = (*books.index).clone();
    index.books[0].path = path.clone();
    books.index = Arc::new(index);
    covers::prepare_sleep(
        &books.index.books[0].clone(),
        &store,
        600,
        800,
        false,
        crate::store::SleepBackground::White,
    )?;
    let mut index = (*books.index).clone();
    index.books[0].path = root.join("source-book-removed.epub");
    books.index = Arc::new(index);
    let white_path = covers::sleep_path(
        &store,
        &covers::key(&books.index.books[0], store.color_mode(), false),
        600,
        800,
        false,
        crate::store::SleepBackground::White,
    );
    store.update_settings(|s| s.sleep_cover_background = crate::store::SleepBackground::White)?;
    assert!(cover(&mut books), "the white cover shows");
    let Some(SleepArt::Cover(covers::CoverImage::Gray(white))) = books.sleep_art(600, 800) else {
        panic!("the white sleep cover should be gray")
    };
    assert_eq!(white.get_pixel(0, 0)[0], 255, "the named cover's bars are white");
    std::fs::remove_file(&white_path)?;
    assert!(cover(&mut books), "the black cover covers until the white one is prepared");
    assert!(covers::load_sleep(&white_path, 600, 800, store.color_mode()).is_err());
    // Without a cover that decodes, the title and authors.
    let mut index = (*books.index).clone();
    let b = &mut index.books[0];
    (b.metadata.cover, b.path) = (None, root.join("gone.epub"));
    b.stamp.size += 1;
    let (title, authors) = (b.metadata.title.clone(), b.metadata.authors.clone());
    books.index = Arc::new(index);
    assert!(
        matches!(books.sleep_art(600, 800), Some(SleepArt::Title { title: t, authors: a }) if t == title && a == authors)
    );
    let mut index = (*books.index).clone();
    index.books[0].available = false;
    books.index = Arc::new(index);
    assert!(books.sleep_art(600, 800).is_none());
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn sleep_shows_pictures_by_setting_and_falls_back_to_the_cover() -> anyhow::Result<()> {
    use crate::library::sleep::{Pictures, Ready};
    use crate::store::{SleepOrder, SleepShow};
    let (store, root) = collection_fixture("sleep-pictures")?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books = browsing_books(&t, screen, Rc::new(Worker::stub()), store.clone());
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/library3.epub");
    let mut index = (*books.index).clone();
    index.books[0].path = path.clone();
    index.books[0].metadata = library::epub::read(&path)?;
    books.index = Arc::new(index);
    let book = books.index.books[0].clone();
    covers::prepare_sleep(&book, &store, 600, 800, false, crate::store::SleepBackground::Black)?;
    books.set_book_state(book.id.clone(), BookState { last_opened: 10, ..Default::default() });
    books.home_view.continue_id = None;
    // Prepared pictures: uniform grays, one that doesn't decode.
    let cache = store.sleep_cache_dir();
    std::fs::create_dir_all(&cache)?;
    let mut ready = Vec::new();
    for (name, gray) in [("a.png", 7), ("b.png", 9)] {
        let path = cache.join(name);
        image::GrayImage::from_pixel(600, 800, image::Luma([gray])).save(&path)?;
        ready.push(Ready { name: name.into(), thumb: PathBuf::new(), path });
    }
    std::fs::write(cache.join("bad.png"), "not a png")?;
    let bad = Ready { name: "bad.png".into(), path: cache.join("bad.png"), thumb: PathBuf::new() };
    let shown = |books: &mut Books| match books.sleep_art(600, 800) {
        Some(SleepArt::Picture(sleep::Picture { image: covers::CoverImage::Gray(img), alpha: None }, _)) => {
            match img.as_raw()[..] {
                [7, ..] if img.as_raw().iter().all(|&p| p == 7) => "a",
                [9, ..] if img.as_raw().iter().all(|&p| p == 9) => "b",
                _ => "picture",
            }
        }
        Some(SleepArt::Picture(..)) => "picture",
        Some(SleepArt::Cover(_)) => "cover",
        Some(SleepArt::Title { .. }) => "title",
        None => "Verso",
    };
    let show = |books: &mut Books, show, list: &[Ready]| {
        store.update_settings(|s| (s.sleep_show, s.sleep_order) = (show, SleepOrder::InOrder)).unwrap();
        books.library.set_sleep_pictures(Pictures { ready: list.to_vec(), skipped: 0, subfolders: 0 });
        let _ = std::fs::remove_file(cache.join(sleep::LAST));
    };
    let show_selected = |books: &mut Books, show, list: &[Ready]| {
        store
            .update_settings(|s| {
                (s.sleep_show, s.sleep_order, s.sleep_picture) = (show, SleepOrder::Selected, Some("b.png".into()));
            })
            .unwrap();
        books.library.set_sleep_pictures(Pictures { ready: list.to_vec(), skipped: 0, subfolders: 0 });
        let _ = std::fs::remove_file(cache.join(sleep::LAST));
    };
    // (Show, reading, without reader, with reader).
    let table = [
        (SleepShow::BookCover, ["cover", "cover"]),
        (SleepShow::Pictures, ["a", "a"]),
        (SleepShow::CoverWhileReading, ["a", "cover"]),
    ];
    for (setting, expected) in table {
        show(&mut books, setting, &ready);
        books.reader = None;
        let home = shown(&mut books);
        books.open_book(book.clone(), &t).unwrap();
        let reading = shown(&mut books);
        assert_eq!([home, reading], expected, "{setting:?}");
        // No ready pictures, or one that doesn't load: the cover.
        for list in [&[][..], std::slice::from_ref(&bad)] {
            show(&mut books, setting, list);
            books.reader = None;
            assert_eq!(shown(&mut books), "cover", "{setting:?}");
            books.open_book(book.clone(), &t).unwrap();
            assert_eq!(shown(&mut books), "cover", "{setting:?}");
        }
    }
    // Selected shows the named picture where pictures show at all, and
    // leaves LAST unwritten; an empty list, one without the named b.png,
    // and one whose named picture doesn't load all fall back to the cover.
    // Present the InOrder table's last pick first, as a real sleep would,
    // so its pending name isn't written from under Selected.
    books.after_sleep_present();
    let bad_b = Ready { name: "b.png".into(), path: bad.path.clone(), thumb: bad.thumb.clone() };
    for (setting, expected) in table {
        show_selected(&mut books, setting, &ready);
        books.reader = None;
        let home = shown(&mut books);
        books.open_book(book.clone(), &t).unwrap();
        let reading = shown(&mut books);
        assert_eq!([home, reading], expected.map(|cell| if cell == "a" { "b" } else { cell }), "{setting:?}");
        books.after_sleep_present();
        assert!(!cache.join(sleep::LAST).exists(), "LAST is not written for Selected");
        for list in [&[][..], std::slice::from_ref(&bad), std::slice::from_ref(&bad_b)] {
            show_selected(&mut books, setting, list);
            books.reader = None;
            assert_eq!(shown(&mut books), "cover", "{setting:?}");
            books.open_book(book.clone(), &t).unwrap();
            assert_eq!(shown(&mut books), "cover", "{setting:?}");
        }
    }
    // In order, the name is saved once the frame is on the panel.
    show(&mut books, SleepShow::Pictures, &ready);
    assert_eq!(shown(&mut books), "a");
    assert_eq!(shown(&mut books), "a", "not saved before it's presented");
    books.after_sleep_present();
    assert_eq!(std::fs::read_to_string(cache.join(sleep::LAST))?, "a.png");
    assert_eq!(shown(&mut books), "b");
    books.after_sleep_present();
    assert_eq!(shown(&mut books), "a");
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn back_from_the_koreader_import_every_state_and_home_are_reloaded() -> anyhow::Result<()> {
    let (store, root) = collection_fixture("koreader-import")?;
    let index = store.library();
    store.save_book(
        "3",
        &BookState { position: crate::document::Position("/v".into()), last_opened: 50, ..Default::default() },
    )?;
    store.rebuild_home_summary(&index)?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books = browsing_books(&t, screen, Rc::new(Worker::stub()), store.clone());
    books.navigation.folder = Some("/books/Fiction/Nested".into());
    books.refresh(&t);
    assert_eq!(books.states.get("3").map(|s| s.last_opened), Some(50));
    assert_eq!(books.home.resume().unwrap().book.id, "3");
    // The import in Settings: book 7 read last in KOReader, 3 finished there.
    let imported = BookState {
        position: crate::document::Position("/k".into()),
        progress: 4000,
        last_opened: 90,
        ..Default::default()
    };
    let finished = BookState { finished: true, ..store.book("3") };
    // A scan that ended under Settings or setup left its summary untaken.
    books.library.post_home(store.home_summary().unwrap(), 0);
    let (written, error) = store.save_books(&[("7".into(), imported), ("3".into(), finished)], &mut |_, _| {});
    assert_eq!((written, error.is_none()), (2, true));
    store.rebuild_home_summary(&index)?;
    with_cx(&t, screen, |cx| {
        books.on_return(cx);
        books.on_background(cx);
    });
    assert!(books.states["3"].finished);
    assert_eq!(books.states["7"].progress, 4000);
    assert_eq!(books.home.resume().unwrap().book.id, "7", "Continue reading");
    assert!(books.home.recents(4).is_empty(), "finished book 3 stays out of Recent books");
    // Nothing new: nothing is reloaded.
    books.states.insert("3".into(), BookState::default());
    with_cx(&t, screen, |cx| books.on_return(cx));
    assert!(!books.states["3"].finished);
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn a_check_finishing_waits_for_the_finger_and_moves_nothing() -> anyhow::Result<()> {
    let root = temp_root("update-notice");
    let state = verso_update::check::State {
        available: Some(Offer {
            version: "99.0.0".parse()?,
            released: "2026-12-01".into(),
            notes: "Faster page turns.".into(),
            components: vec!["app".into()],
            download: 6_100_000,
            unpacked: 7_000_000,
        }),
        ..Default::default()
    };
    let path = root.join("device").join(verso_update::check::STATE_PATH);
    std::fs::create_dir_all(path.parent().unwrap())?;
    std::fs::write(&path, serde_json::to_vec(&state)?)?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books = Books::with_store(&t, screen, Rc::new(Worker::stub()), Store::at(root.clone()));
    books.refresh(&t);
    assert!(books.notice.is_some() && books.update_dot, "the notice is there from the first frame");
    let layout = (books.home_view.continue_rect, books.home_view.notice_rect);
    // The library worker reports its first scan whenever it ends, which
    // redraws the status line; let it finish so only the check changes.
    wait_while(&mut books, &t, screen, |b| b.scanning || b.working);
    with_cx(&t, screen, |cx| {
        let finger = Point::new(screen.w / 2, screen.h / 2);
        books.on_gesture(Gesture::Down(finger), cx);
        // A check (here: Skip from elsewhere) changes the status while
        // the finger is down: nothing on Home changes yet.
        books.updates.skip(&"99.0.0".parse().unwrap());
        *cx.needs_redraw = false;
        books.on_background(cx);
        assert!(books.notice.is_some(), "nothing changes under a finger");
        assert!(!*cx.needs_redraw);
        books.on_gesture(Gesture::Cancel(finger), cx);
        books.on_background(cx);
    });
    assert!(books.notice.is_none(), "the notice goes once the finger lifts");
    assert!(books.update_dot, "the Settings dot stays while an update exists");
    assert_eq!((books.home_view.continue_rect, books.home_view.notice_rect), layout, "its spot stays reserved");
    std::fs::remove_dir_all(root).ok();
    Ok(())
}

#[test]
fn manual_refresh_triggers_rescan_and_toasts_on_completion() -> anyhow::Result<()> {
    let root = temp_root("manual-refresh");
    let library = root.join("books");
    std::fs::create_dir_all(&library)?;
    let store = Store::at(root.join("data"));
    store.save_library_folders(vec![library])?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books = Books::with_store(&t, screen, Rc::new(Worker::stub()), store);
    // Let the initial startup scan settle without toasting.
    let toasts = wait_while(&mut books, &t, screen, |b| b.scanning || b.working);
    assert!(toasts.is_empty(), "startup scan never toasts: {toasts:?}");
    // Tapping Refresh triggers a rescan and toasts once it finishes.
    // An earlier pass ending meanwhile (held here) doesn't count.
    books.library.pause(true);
    let btn = books.rescan_action.rect().center();
    with_cx(&t, screen, |cx| tap(&mut books, btn, cx));
    let asked = books.manual_rescan.expect("a rescan was asked");
    assert!(books.scanning);
    std::thread::sleep(std::time::Duration::from_millis(50));
    books.library.post_status(crate::library::worker::Status {
        scanning: false,
        working: false,
        errors: Vec::new(),
        missing: Vec::new(),
        rescan: asked - 1,
    });
    with_cx(&t, screen, |cx| {
        books.on_background(cx);
        assert!(cx.toast.is_none(), "an earlier pass doesn't announce the rescan");
    });
    assert!(books.scanning && books.manual_rescan.is_some());
    books.library.pause(false);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    let mut toasted = None;
    while toasted.is_none() && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(5));
        with_cx(&t, screen, |cx| {
            books.on_background(cx);
            if let Some(t) = cx.toast.take() {
                toasted = Some(t.text);
            }
        });
    }
    assert_eq!(toasted.as_deref(), Some("Library updated"));
    assert!(books.manual_rescan.is_none());
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

/// A library folder that's gone: Home and Library say so and offer Choose
/// folders, New folder is off, and waking looks for the folder again.
#[test]
fn a_missing_library_folder_offers_choose_folders_until_it_returns() -> anyhow::Result<()> {
    let root = temp_root("missing-folder");
    let library = root.join("epubs");
    let store = Store::at(root.join("data"));
    store.save_library_folders(vec![library.clone()])?;
    let (t, screen) = (Theme::for_dpi(300), Rect::new(0, 0, 1272, 1696));
    let mut books = Books::with_store(&t, screen, Rc::new(Worker::stub()), store);
    let toasts = wait_while(&mut books, &t, screen, |b| {
        b.scanning || b.working || b.home_message() != Some(HomeMessage::FolderMissing)
    });
    assert_eq!(toasts, [format!("Can't find the library folder {}", library.display())]);
    assert_eq!(books.missing_roots, std::slice::from_ref(&library));
    with_cx(&t, screen, |cx| books.open_library(cx));
    assert!(books.missing_shown() && !books.new_folder.enabled);
    let (mut canvas, mut text, mut icons) = renderers(screen.w, screen.h);
    books.draw(&mut DrawCx::english(&mut canvas, &mut text, &mut icons, &t, &mut Vec::new()));
    let choose = books.home_view.folders.rect();
    assert!(choose.y > books.grid.rect().y, "Choose folders sits under the message");
    with_cx(&t, screen, |cx| {
        books.on_gesture(Gesture::Down(choose.center()), cx);
        assert!(
            matches!(
                books.on_gesture(Gesture::Tap(choose.center()), cx),
                Action::OpenSettings(Some(crate::screens::settings::PageId::Library))
            ),
            "Choose folders opens Settings"
        );
    });
    // A wake's pass, posted here so the UI sees both ends: its start clears
    // the errors and its end reports the folder again, which isn't news.
    books.wake_rescan = Some((1, books.errors.clone()));
    for errors in [Vec::new(), books.errors.clone()] {
        let scanning = errors.is_empty();
        let missing = books.missing_roots.clone();
        books.library.post_status(crate::library::worker::Status {
            scanning,
            working: scanning,
            errors,
            missing,
            rescan: 1,
        });
        with_cx(&t, screen, |cx| {
            books.on_background(cx);
            assert!(cx.toast.is_none(), "a wake doesn't toast the missing folder again");
        });
    }
    assert!(books.wake_rescan.is_none(), "the wake's pass ended");
    // Waking again during that pass, whose start cleared the errors, keeps
    // what was shown, so the real pass this wake starts doesn't toast either.
    let shown = books.errors.clone();
    books.wake_rescan = Some((1, shown.clone()));
    books.errors.clear();
    books.on_wake(std::time::Instant::now());
    assert_eq!(books.wake_rescan.as_ref().map(|(_, shown)| shown), Some(&shown));
    let toasts = wait_while(&mut books, &t, screen, |b| b.wake_rescan.is_some());
    assert!(toasts.is_empty(), "a second wake doesn't toast the missing folder again: {toasts:?}");
    std::fs::create_dir_all(&library)?;
    books.on_wake(std::time::Instant::now());
    wait_while(&mut books, &t, screen, |b| !b.missing_roots.is_empty());
    assert!(!books.missing_shown() && books.new_folder.enabled);
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

/// Saving the text-file rule in Settings rescans: the pass drops the
/// `.txt` book it hides.
#[test]
fn a_text_files_change_rescans() -> anyhow::Result<()> {
    let root = temp_root("text-files-change");
    let library = root.join("books");
    std::fs::create_dir_all(&library)?;
    std::fs::write(library.join("novel.txt"), "Once upon a time there was a bridge. ".repeat(2000))?;
    let store = Store::at(root.join("data"));
    store.save_library_folders(vec![library])?;
    let (t, screen) = (Theme::for_dpi(300), Rect::new(0, 0, 1272, 1696));
    let mut books = Books::with_store(&t, screen, Rc::new(Worker::stub()), store.clone());
    let listed = |books: &Books| books.library.current().books.iter().filter(|b| b.available).count();
    wait_while(&mut books, &t, screen, |b| b.scanning || b.working || listed(b) == 0);
    store.update_settings(|s| s.text_files = false)?;
    with_cx(&t, screen, |cx| books.apply_folder_changes(cx));
    assert!(books.scanning, "the new rule starts a pass");
    wait_while(&mut books, &t, screen, |b| b.scanning || b.working || listed(b) == 1);
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

/// Saving the store-books switch in Settings asks the library worker for a
/// pass: the device store's books are listed or hidden like the text-file
/// rule's.
#[test]
fn a_store_books_change_asks_the_worker() -> anyhow::Result<()> {
    let root = temp_root("store-books-change");
    let library = root.join("books");
    std::fs::create_dir_all(&library)?;
    let kepub = root.join(".kobo/kepub");
    std::fs::create_dir_all(&kepub)?;
    let _kobo = crate::platform::storage::override_store_books(&kepub);
    let store = Store::at(root.join("data"));
    store.save_library_folders(vec![library])?;
    let (t, screen) = (Theme::for_dpi(300), Rect::new(0, 0, 1272, 1696));
    let mut books = Books::with_store(&t, screen, Rc::new(Worker::stub()), store.clone());
    wait_while(&mut books, &t, screen, |b| b.scanning || b.working);
    store.update_settings(|s| s.show_store_books = false)?;
    with_cx(&t, screen, |cx| books.apply_folder_changes(cx));
    assert!(books.scanning, "the new setting starts a pass");
    assert!(!books.library.set_show_store_books(false), "the pass was asked for the saved value");
    wait_while(&mut books, &t, screen, |b| b.scanning || b.working);
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn finding_notices_animate_dots_after_five_seconds_and_stop_when_done() -> anyhow::Result<()> {
    let root = temp_root("finding-dots");
    let library = root.join("books");
    std::fs::create_dir_all(&library)?;
    let store = Store::at(root.join("data"));
    store.save_library_folders(vec![library.clone()])?;
    let (t, screen) = (Theme::for_dpi(300), Rect::new(0, 0, 1272, 1696));
    let mut books = Books::with_library(&t, screen, Rc::new(Worker::stub()), store, Some(LibraryWorker::stub()));
    // Disable unrelated idle timers so deadline() isolates scanning_dots.
    books.warm_due = false;
    books.prelayout_due = false;
    let tick = |books: &mut Books, now: std::time::Instant| -> bool {
        let mut needs_redraw = false;
        books.on_tick(&mut EventCx {
            theme: &t,
            screen,
            l10n: L10n::default(),
            now,
            toast: &mut None,
            forced: &mut vec![],
            needs_redraw: &mut needs_redraw,
            swipe: &mut None,
            battery: None,
            dark: false,
        });
        needs_redraw
    };

    // On Home while scanning with no books yet: Finding notice schedules a 5s wakeup.
    assert!(books.is_home());
    assert!(books.showing_finding_notice());
    let anim_start = books.deadline().expect("Home finding notice schedules 5s wakeup");
    assert!(!tick(&mut books, anim_start - std::time::Duration::from_millis(1)));
    assert!(tick(&mut books, anim_start));
    assert_eq!(books.scanning_dots.dots(), ".");
    assert_eq!(books.deadline(), Some(anim_start + std::time::Duration::from_secs(1)));

    // Drawing Home's Finding notice hints RefreshMode::Fast on the dot slot.
    let (mut canvas, mut text, mut icons) = renderers(screen.w, screen.h);
    let mut hints = Vec::new();
    books.draw(&mut DrawCx::english(&mut canvas, &mut text, &mut icons, &t, &mut hints));
    assert!(hints.iter().any(|h| h.mode == RefreshMode::Fast));

    // Switching to empty Library while still scanning keeps animating dots and draws Fast hint.
    with_cx(&t, screen, |cx| books.open_library(cx));
    assert!(!books.is_home() && books.showing_finding_notice());
    assert!(tick(&mut books, anim_start + std::time::Duration::from_secs(1)));
    assert_eq!(books.scanning_dots.dots(), "..");
    hints.clear();
    books.draw(&mut DrawCx::english(&mut canvas, &mut text, &mut icons, &t, &mut hints));
    assert!(hints.iter().any(|h| h.mode == RefreshMode::Fast));

    // Once scanning finishes, the finding notice and its timer stop.
    books.scanning = false;
    books.working = false;
    books.scanned = Some(vec![library]);
    with_cx(&t, screen, |cx| books.sync_scanning_dots(cx.now));
    assert!(!books.showing_finding_notice());
    assert_eq!(books.deadline(), None);

    // Also stops when books appear on Home even if scanning is still running.
    books.scanning = true;
    books.home_active = true;
    books.books = ShownBooks::Home(vec![book(1)]);
    with_cx(&t, screen, |cx| books.sync_scanning_dots(cx.now));
    assert!(!books.showing_finding_notice());
    assert_eq!(books.deadline(), None);

    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn reopening_untagged_rtl_book_uses_saved_language_for_full_shaping() -> anyhow::Result<()> {
    use crate::document::TextShaping;
    use crate::library::language::{DETECTOR_VERSION, DetectedLanguage};
    let (store, root) = collection_fixture("reopen-untagged-rtl")?;
    let mut b = book(1);
    b.metadata.language.clear();
    b.metadata.title = "Untitled".into();
    let (recording, commands) = Worker::recording_stub();
    let writer = crate::store::position::Writer::new(store.clone(), b.id.clone(), recording.waker());
    writer.save_language(DetectedLanguage { code: "ar".into(), reliable: true, version: DETECTOR_VERSION });
    writer.flush()?;
    let t = Theme::for_dpi(300);
    let portrait = Rect::new(0, 0, 1272, 1696);
    let mut books = browsing_books(&t, portrait, Rc::new(recording), store);
    books.open_book(b, &t).unwrap();
    let open = commands.try_iter().find_map(|c| match c {
        Command::Open { layout, language, .. } => Some((layout.shaping, language)),
        _ => None,
    });
    assert_eq!(open, Some((TextShaping::Full, "ar".into())));
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn a_book_whose_saved_state_cant_be_read_stays_closed() -> anyhow::Result<()> {
    let (store, root) = collection_fixture("unreadable-state")?;
    let b = book(1);
    // A directory in the record's place: reading it is an I/O error, not a
    // missing record, like a passing FUSE failure.
    let record = root.join("books").join(format!("{}.json", b.id));
    std::fs::create_dir_all(&record)?;
    let (recording, commands) = Worker::recording_stub();
    let t = Theme::for_dpi(300);
    let mut books = browsing_books(&t, Rect::new(0, 0, 1272, 1696), Rc::new(recording), store);
    assert!(books.open_book(b, &t).is_err());
    assert!(books.reader.is_none(), "no reader to save page 1 over the place");
    assert!(!commands.try_iter().any(|c| matches!(c, Command::Open { .. })));
    assert!(record.is_dir(), "the record is left for a later open");
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn complete_snapshot_fills_open_reader_next_book_and_relayout_keeps_it() -> anyhow::Result<()> {
    let (store, root) = collection_fixture("next-book-snapshot")?;
    let index = store.library();
    let folder = PathBuf::from("/books/Fiction/Nested");
    let first = index
        .books
        .iter()
        .filter(|b| b.path.parent() == Some(folder.as_path()))
        .min_by(|a, b| a.path.cmp(&b.path))
        .unwrap()
        .clone();
    let expected_next = crate::document::prelayout::next_in_folder(&index, &first.path).cloned().unwrap();

    let t = Theme::for_dpi(300);
    let portrait = Rect::new(0, 0, 1272, 1696);
    let landscape = Rect::new(0, 0, 1696, 1272);
    let worker = Rc::new(Worker::stub());

    // Open from Home before any snapshot arrives: next_book starts empty.
    let mut books = Books::with_library(&t, portrait, worker.clone(), store.clone(), Some(LibraryWorker::stub()));
    assert!(books.is_home() && !books.browsing_ready && books.pending.is_none());
    books.open_book(first.clone(), &t).unwrap();
    assert_eq!(books.reader.as_ref().unwrap().cached_next_book(), None);

    // A partial scan checkpoint does not fill next_book.
    with_cx(&t, portrait, |cx| {
        books
            .receive(Snapshot { index: Arc::new(index.clone()), partial: true, revision: 1, ..Default::default() }, cx);
    });
    assert_eq!(books.reader.as_ref().unwrap().cached_next_book(), None);

    // A complete snapshot fills next_book even while the reader is open.
    with_cx(&t, portrait, |cx| {
        books.receive(Snapshot { index: Arc::new(index), partial: false, revision: 2, ..Default::default() }, cx);
    });
    assert_eq!(books.reader.as_ref().unwrap().cached_next_book(), Some(&expected_next));

    // Rotating the screen from Home (without browsing_ready) preserves next_book
    // on the reopened reader via RelayoutState.
    let mut state = RelayoutState::default();
    books.relayout_state(&mut state);
    assert_eq!(state.next_book.as_ref(), Some(&expected_next));
    books.on_quit()?;
    drop(books);

    let mut rebuilt = Books::with_library(&t, landscape, worker, store, Some(LibraryWorker::stub()));
    rebuilt.reopen_after_relayout(&state, &t, None);
    assert!(rebuilt.is_home() && !rebuilt.browsing_ready);
    assert_eq!(rebuilt.reader.as_ref().unwrap().cached_next_book(), Some(&expected_next));

    drop(rebuilt);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn the_guide_reopens_by_path_and_stays_off_home_and_the_sleep_cover() -> anyhow::Result<()> {
    let (store, root) = collection_fixture("guide")?;
    // The Home book staged by the last library open stays staged: a staged
    // guide would become the sleep cover the next pass prepares.
    let staged = store.library().books[0].clone();
    store.select_home_book(&staged);
    let still_staged = || store.selected_home_book().map(|b| b.id) == Some(staged.id.clone());
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let worker = Rc::new(Worker::stub());
    let mut books = Books::with_library(&t, screen, worker.clone(), store.clone(), Some(LibraryWorker::stub()));
    books.open_guide(&t).unwrap();
    assert_eq!(books.open_book_id(), Some(crate::guide::ID));
    assert_eq!(books.library.sleep_cover_book(), None, "the guide never becomes the sleep cover");
    assert!(still_staged(), "the guide isn't staged for Home");
    // A passcode wake saves the screens in the marker; the next start and a
    // relayout both reopen the guide, which isn't in the library, by its path.
    let mut state = RelayoutState::default();
    books.relayout_state(&mut state);
    let temp = tempfile::tempdir()?;
    super::super::resume::save(temp.path(), &state)?;
    let state = super::super::resume::take(temp.path()).unwrap();
    assert_eq!(state.open_book.as_deref(), Some(crate::guide::ID));
    books.on_quit()?;
    drop(books);
    let mut books = Books::with_library(&t, screen, worker, store.clone(), Some(LibraryWorker::stub()));
    books.reopen_after_relayout(&state, &t, None);
    assert_eq!(books.open_book_id(), Some(crate::guide::ID));
    assert_eq!(books.library.sleep_cover_book(), None);
    // Closing it leaves the opened order alone.
    with_cx(&t, screen, |cx| books.returned(cx));
    assert!(books.reader.is_none() && !books.opened_touched);
    books.on_quit()?;
    drop(books);
    assert!(still_staged());
    std::fs::remove_dir_all(root)?;
    Ok(())
}

/// A catalogue sheet's *Open* (`Action::OpenBook`): the book a download
/// just added opens the normal way even though this screen's index
/// hasn't taken the worker's new snapshot yet — the carried `Book` is
/// what opens, by id and path, with `Command::Open` sent to the thread
/// (whose `prelayout.before_open` runs before the layout).
#[test]
fn opening_a_downloaded_book_needs_no_snapshot_yet() -> anyhow::Result<()> {
    let (store, root) = collection_fixture("open-downloaded")?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let (worker, commands) = Worker::recording_stub();
    let mut books = browsing_books(&t, screen, Rc::new(worker), store.clone());
    // A download finished while the catalogue was up: `add_book`
    // returned this book, but Books' index doesn't hold it yet.
    let mut added = book(99);
    added.path = PathBuf::from("/books/Fiction/Nested/just-downloaded.epub");
    assert!(books.book(&added.id).is_none(), "the snapshot hasn't caught up");
    let mut opened = false;
    with_cx(&t, screen, |cx| {
        opened = books.open_book_via_screen(&added, cx);
    });
    assert!(opened, "the downloaded book opens");
    assert_eq!(books.open_book_id(), Some(added.id.as_str()));
    assert_eq!(books.reader_path.as_deref(), Some(added.path.as_path()));
    let sent_open = commands.try_iter().any(|c| match c {
        Command::Open { path, .. } => *path == added.path,
        _ => false,
    });
    assert!(sent_open, "the book thread was asked to open it");
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn returning_to_library_applies_queued_snapshot_and_restores_page() -> anyhow::Result<()> {
    let (store, root) = collection_fixture("library-return")?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books = browsing_books(&t, screen, Rc::new(Worker::stub()), store.clone());
    with_cx(&t, screen, |cx| {
        let nested = PathBuf::from("/books/Fiction/Nested");
        books.navigate(Some(nested.clone()), cx);
        books.go_to_page(1, cx);
        let id = books.visible_book_ids()[0].clone();
        books.open(id.clone(), cx);
        assert!(books.reader.is_some());
        books.returned(cx);
        assert_eq!(books.pager.page, 1);
        assert_eq!(books.visible_book_ids()[0], id);

        books.open(id, cx);
        let mut index = store.library();
        index.books.retain(|b| !b.path.starts_with(&nested));
        books.receive(Snapshot { index: Arc::new(index), ..Default::default() }, cx);
        assert!(books.pending.is_some());
        books.returned(cx);
        assert!(books.pending.is_none());
        assert_eq!(books.navigation.folder, Some("/books".into()));
        assert_eq!(books.pager.page, 0);
        assert_eq!(books.navigation.page(), 0);
        assert_eq!(books.visible_book_ids(), ["20"]);
    });
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}
