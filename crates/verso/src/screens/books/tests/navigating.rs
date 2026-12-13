//! Moving through the library: sorting, paging, page jumps, collections
//! and browse by.

use super::*;
use crate::screens::books::opening::load_states;

#[test]
fn top_drawer_opens_from_the_battery_only_in_normal_home_and_library_states() -> anyhow::Result<()> {
    let (store, root) = collection_fixture("top-drawer")?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books = browsing_books(&t, screen, Rc::new(Worker::stub()), store.clone());
    books.navigation.folder = Some("/books/Fiction/Nested".into());
    books.refresh(&t);
    let battery = books.battery_rect.center();
    let opens = |books: &mut Books| {
        let mut opened = false;
        with_cx(&t, screen, |cx| {
            books.on_gesture(Gesture::Down(battery), cx);
            opened = matches!(books.on_gesture(Gesture::Tap(battery), cx), Action::OpenTopDrawer);
        });
        opened
    };
    assert!(books.allows_top_drawer(), "Library");
    assert!(opens(&mut books));
    with_cx(&t, screen, |cx| books.open_home(cx));
    assert!(books.allows_top_drawer(), "Home");
    assert!(opens(&mut books));
    with_cx(&t, screen, |cx| books.open_library(cx));
    with_cx(&t, screen, |cx| books.toggle_search(cx));
    assert!(!books.allows_top_drawer(), "Search");
    assert!(!opens(&mut books));
    with_cx(&t, screen, |cx| books.toggle_search(cx));
    assert!(books.allows_top_drawer());
    let id = books.shown_book(0).unwrap().id.clone();
    books.open_menu(id.clone(), Point::new(600, 800), &t);
    assert!(!books.allows_top_drawer(), "a menu is open");
    books.overlay = None;
    with_cx(&t, screen, |cx| books.start_selection(Target::Book(id.clone()), cx));
    assert!(!books.allows_top_drawer(), "Multi-select");
    books.selection = None;
    with_cx(&t, screen, |cx| books.start_move(vec![Target::Book(id)], cx));
    assert!(!books.allows_top_drawer(), "Cut-and-paste carrying");
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn browsing_takes_the_worker_hierarchy_unless_folders_or_edits_changed() -> anyhow::Result<()> {
    let (store, root) = collection_fixture("prebuilt")?;
    let index = store.library();
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books = Books::with_store(&t, screen, Rc::new(Worker::stub()), store.clone());
    // An empty marker: taken as it is, while a tree built here has folders.
    let tree = Arc::new(Collections::default());
    let snapshot = |roots: Vec<PathBuf>, cached: bool| Snapshot {
        index: Arc::new(index.clone()),
        collections: Some((roots, tree.clone())),
        cached,
        ..Default::default()
    };
    books.pending = Some(snapshot(books.roots.clone(), true));
    books.prepare_browsing();
    assert!(Arc::ptr_eq(&books.collections, &tree) && *books.index == index);
    books.home_active = false;
    with_cx(&t, screen, |cx| {
        // Browsing has an index now; the unchanged copy is dropped.
        books.receive(snapshot(books.roots.clone(), true), cx);
        assert!(books.pending.is_none());
        // A tree built for another folder list is rebuilt for this one.
        books.receive(snapshot(vec!["/elsewhere".into()], false), cx);
        assert!(!Arc::ptr_eq(&books.collections, &tree) && !books.collections.folders.is_empty());
        books.receive(snapshot(books.roots.clone(), false), cx);
        assert!(Arc::ptr_eq(&books.collections, &tree));
        // So is one under edits made since its index was published.
        let removed = index.books[0].path.clone();
        books.changes.push((1, PathChange::Remove(removed.clone())));
        books.receive(snapshot(books.roots.clone(), false), cx);
        assert!(!Arc::ptr_eq(&books.collections, &tree));
        assert!(!books.index.books.iter().any(|b| b.path == removed));
        let folder = removed.parent().unwrap();
        assert!(
            books
                .collections
                .folders
                .get(folder)
                .is_none_or(|f| !f.indices.iter().any(|&i| books.index.books[i].path == removed))
        );
    });
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn page_jump_moves_browsing_and_search_pages_and_defers_updates() -> anyhow::Result<()> {
    let (store, root) = collection_fixture("page-jump")?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books = browsing_books(&t, screen, Rc::new(Worker::stub()), store.clone());
    books.navigation.folder = Some("/books/Fiction/Nested".into());
    books.refresh(&t);
    assert_eq!(books.pager.pages, 2);
    let counter = books.pager.rect().center();
    let last = |books: &Books| {
        let r = books.jump().unwrap().slider.rect();
        Point::new(r.right() - 1, r.center().y)
    };
    with_cx(&t, screen, |cx| {
        // Page buttons page like a swipe, stopping at the ends, but not under a sheet.
        books.on_key(KeyAction::PageNext, cx);
        assert_eq!((books.pager.page, books.grid.page), (1, 1));
        books.on_key(KeyAction::PageNext, cx);
        assert_eq!(books.pager.page, 1);
        books.on_key(KeyAction::PagePrev, cx);
        assert_eq!((books.pager.page, books.grid.page), (0, 0));
        // Tapping above the sheet closes it without moving.
        tap(&mut books, counter, cx);
        assert!(books.jump().is_some());
        books.on_key(KeyAction::PageNext, cx);
        assert_eq!(books.pager.page, 0);
        assert_eq!(books.page_start(1), books.shown_book(12).unwrap().metadata.title);
        books.pending = Some(Snapshot { index: books.index.clone(), ..Default::default() });
        books.apply_pending(cx);
        assert!(books.pending.is_some(), "library updates wait for the sheet");
        tap(&mut books, Point::new(600, 400), cx);
        assert!(books.jump().is_none());
        assert_eq!(books.pager.page, 0);
        // Releasing the slider jumps and saves the page.
        tap(&mut books, counter, cx);
        let p = last(&books);
        tap(&mut books, p, cx);
        assert!(books.jump().is_none());
        assert_eq!((books.pager.page, books.grid.page), (1, 1));
        // Navigation goes to the writer once the frame showing it is presented.
        assert_ne!(store.navigation().page(), 1);
        books.after_present();
        books.navigation_writer.flush().unwrap();
        assert_eq!(store.navigation().page(), 1);
        // Search results keep their own page.
        books.toggle_search(cx);
        books.search.as_mut().unwrap().keyboard.visible = false;
        books.pager.page = 0;
        books.refresh(cx.theme);
        assert_eq!(books.pager.pages, 2);
        let search_counter = books.pager.rect().center();
        tap(&mut books, search_counter, cx);
        let p = last(&books);
        tap(&mut books, p, cx);
        assert_eq!(books.search.as_ref().unwrap().page, 1);
    });
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn sort_menu_checks_the_sort_and_a_choice_persists_on_page_one() -> anyhow::Result<()> {
    let (store, root) = collection_fixture("sort-menu")?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books = browsing_books(&t, screen, Rc::new(Worker::stub()), store.clone());
    with_cx(&t, screen, |cx| {
        // The multi-root list holds only folders: no sort button.
        assert!(!books.show_sort());
        books.navigate(Some("/books/Fiction/Nested".into()), cx);
        books.go_to_page(1, cx);
        let button = books.sort_button.rect().center();
        tap(&mut books, button, cx);
        let menu = books.sort_menu().unwrap();
        assert_eq!(menu.checked(), Some(0), "Title is the default");
        let author = menu.item_rects(&t)[1].center();
        tap(&mut books, author, cx);
        assert!(books.sort_menu().is_none());
        assert_eq!(books.sort, Sort::Author);
        assert_eq!(store.settings().library_sort, Sort::Title, "sort write waits for after_present");
        assert_eq!((books.pager.page, books.grid.page), (0, 0));
        books.after_present();
        books.navigation_writer.flush().unwrap();
        assert_eq!(store.settings().library_sort, Sort::Author);
        assert_eq!(store.navigation().page(), 0);
        tap(&mut books, button, cx);
        assert_eq!(books.sort_menu().unwrap().checked(), Some(1));
        // Search has the button too, and shares the choice.
        books.overlay = None;
        books.toggle_search(cx);
        assert!(books.show_sort());
        let button = books.sort_button.rect().center();
        assert!(books.header.right() <= books.sort_button.rect().x);
        tap(&mut books, button, cx);
        tap(&mut books, button, cx);
        assert_eq!(books.sort_menu().unwrap().checked(), Some(1));
    });
    drop(books);
    // A new start takes the saved sort.
    let books = browsing_books(&t, screen, Rc::new(Worker::stub()), store);
    assert_eq!(books.sort, Sort::Author);
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn sort_save_avoids_prelayout_flushes_for_settings_and_toasts_on_error() -> anyhow::Result<()> {
    let (store, root) = collection_fixture("sort-off-thread")?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books = browsing_books(&t, screen, Rc::new(Worker::stub()), store.clone());
    books.prelayout_due = false;
    with_cx(&t, screen, |cx| {
        books.navigate(Some("/books/Fiction/Nested".into()), cx);
        books.set_sort(Sort::Author, cx);
        assert!(books.choices_unsaved);
        assert_eq!(store.settings().library_sort, Sort::Title);
        books.after_present();
        books.navigation_writer.flush().unwrap();
        assert_eq!(store.settings().library_sort, Sort::Author);
        // Draining our own sort-save counter advances settings_seen without re-arming prelayout.
        books.on_background(cx);
        assert!(!books.prelayout_due, "own sort write must not trigger prelayout_due");

        // Opening Settings flushes a pending sort write before Settings reads settings.
        books.set_sort(Sort::Series, cx);
        assert_eq!(store.settings().library_sort, Sort::Author);
        let settings_btn = books.settings_action.rect().center();
        books.on_gesture(Gesture::Down(settings_btn), cx);
        assert!(matches!(books.on_gesture(Gesture::Tap(settings_btn), cx), Action::OpenSettings(None)));
        assert_eq!(store.settings().library_sort, Sort::Series);
        books.on_background(cx);
        assert!(!books.prelayout_due);

        // Opening Transfer flushes a pending sort write too.
        books.set_sort(Sort::RecentlyRead, cx);
        assert_eq!(store.settings().library_sort, Sort::Series);
        let transfer_btn = books.transfer_action.rect().center();
        books.on_gesture(Gesture::Down(transfer_btn), cx);
        assert!(matches!(books.on_gesture(Gesture::Tap(transfer_btn), cx), Action::Push(_)));
        assert_eq!(store.settings().library_sort, Sort::RecentlyRead);
        books.on_background(cx);
        assert!(!books.prelayout_due);

        // An external settings change still triggers prelayout_due (even interleaved with a sort write).
        books.set_sort(Sort::RecentlyAdded, cx);
        store.update_settings(|s| s.page_flash = 6).unwrap();
        books.after_present();
        books.navigation_writer.flush().unwrap();
        books.on_background(cx);
        assert!(books.prelayout_due, "external settings change must still trigger prelayout_due");
        assert_eq!(store.settings().page_flash, 6);
        assert_eq!(store.settings().library_sort, Sort::RecentlyAdded);

        // A failed background sort write wakes the UI and shows a toast.
        let tmp = root.join("settings.json.tmp");
        std::fs::create_dir(&tmp).unwrap();
        books.set_sort(Sort::Title, cx);
        books.after_present();
        let started = std::time::Instant::now();
        while books.navigation_error.is_none() && started.elapsed() < std::time::Duration::from_secs(5) {
            std::thread::yield_now();
            books.on_background(cx);
        }
        cx.now = std::time::Instant::now();
        assert!(books.deadline().is_some_and(|at| at <= cx.now));
        books.on_tick(cx);
        assert!(books.navigation_error.is_none());
        assert!(cx.toast.as_ref().unwrap().text.starts_with("Couldn't save the sort"));
        std::fs::remove_dir(&tmp).unwrap();
        books.flush_navigation();
        assert_eq!(store.settings().library_sort, Sort::Title);
    });
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn sort_change_resets_folder_pages_without_redundant_writes_and_mirrors_external_changes() -> anyhow::Result<()> {
    let (store, root) = collection_fixture("sort-pages")?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books = browsing_books(&t, screen, Rc::new(Worker::stub()), store.clone());
    let nested = PathBuf::from("/books/Fiction/Nested");
    let fiction = PathBuf::from("/books/Fiction");
    with_cx(&t, screen, |cx| {
        // Save non-zero pages across multiple folders.
        books.navigation.folder_pages.insert(fiction.clone(), 2);
        books.navigate(Some(nested.clone()), cx);
        books.go_to_page(1, cx);
        books.flush_navigation();
        assert_eq!(store.navigation().folder_pages.get(&fiction), Some(&2));
        assert_eq!(store.navigation().folder_pages.get(&nested), Some(&1));

        // Changing sort in a folder clears every folder's saved page to 1.
        books.set_sort(Sort::Author, cx);
        assert_eq!((books.pager.page, books.grid.page), (0, 0));
        assert!(books.navigation.folder_pages.is_empty());
        assert!(books.navigation_unsaved);
        books.flush_navigation();
        assert!(store.navigation().folder_pages.is_empty());
        assert_eq!(store.navigation().page(), 0);

        // A second sort change when folder_pages is already empty skips redundant navigation writes.
        books.set_sort(Sort::Series, cx);
        assert!(!books.navigation_unsaved, "empty folder_pages needs no navigation write");
        books.flush_navigation();

        // Changing sort from Search also clears every folder's saved page, and only writes once.
        books.navigation.folder_pages.insert(fiction.clone(), 2);
        books.navigation.folder_pages.insert(nested.clone(), 1);
        books.navigation_unsaved = true;
        books.flush_navigation();
        books.toggle_search(cx);
        books.search.as_mut().unwrap().keyboard.visible = false;
        books.go_to_page(1, cx);
        assert_eq!(books.search.as_ref().unwrap().page, 1);
        books.set_sort(Sort::RecentlyAdded, cx);
        assert_eq!((books.pager.page, books.grid.page), (0, 0));
        assert_eq!(books.search.as_ref().unwrap().page, 0);
        assert!(books.navigation.folder_pages.is_empty());
        assert!(books.navigation_unsaved);
        books.flush_navigation();
        assert!(store.navigation().folder_pages.is_empty());
        // Repeated sort change in Search avoids a redundant navigation write.
        books.set_sort(Sort::RecentlyRead, cx);
        assert!(!books.navigation_unsaved, "repeated sort change in Search needs no navigation write");
        books.flush_navigation();
        // Leaving Search lands back on page 1.
        books.toggle_search(cx);
        assert_eq!((books.pager.page, books.grid.page), (0, 0));

        // An external library_sort change mirrors page reset and folder_pages clearing.
        books.navigation.folder_pages.insert(fiction.clone(), 2);
        books.go_to_page(1, cx);
        books.flush_navigation();
        books.prelayout_due = false;
        store.update_settings(|s| s.library_sort = Sort::Title).unwrap();
        books.on_background(cx);
        assert_eq!(books.sort, Sort::Title);
        assert_eq!((books.pager.page, books.grid.page), (0, 0));
        assert!(books.navigation.folder_pages.is_empty());
        assert!(books.navigation_unsaved);
        assert!(books.prelayout_due);
    });
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn folder_views_read_no_states_and_large_folders_list_saved_states_once() -> anyhow::Result<()> {
    let (store, root) = collection_fixture("lazy-states")?;
    let mut index = store.library();
    index.books.extend((22..60).map(|i| {
        let mut b = book(i);
        b.path = format!("/books/Fiction/Nested/{i}.epub").into();
        b
    }));
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/library3.epub");
    index.books[5].path = path.clone();
    index.books[5].metadata = library::epub::read(&path)?;
    store.save_library(&index)?;
    store.save_book("40", &BookState { last_opened: 900, progress: 2500, ..Default::default() })?;
    store.save_book("5", &BookState { last_opened: 1000, ..Default::default() })?;
    store.rebuild_home_summary(&index)?;
    store.save_navigation(&Navigation::default())?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books = browsing_books(&t, screen, Rc::new(Worker::stub()), store.clone());
    // The multi-root top level shows only folders: no book needs a state.
    assert!(!books.folders.is_empty() && books.books.is_empty());
    assert!(books.states.is_empty());
    // The Home summary holds the newest books, so the sleep cover still
    // finds the last one without any cached state.
    assert!(books.sleep_art(600, 800).is_some());
    // Opening a large folder lists saved states once and keeps only saved records.
    let mut loaded = false;
    let ids = || books.index.books.iter().map(|b| b.id.as_str());
    let (reads, listed) = load_states(&store, &mut HashMap::new(), &mut loaded, ids());
    assert_eq!((reads, listed, loaded), (2, true, true));
    books.navigation.folder = Some("/books/Fiction/Nested".into());
    books.refresh(&t);
    // Opening it reads the page's states here and asks the worker for the rest.
    assert!(!books.states_loaded);
    assert!(books.visible_book_ids().iter().all(|id| books.states.contains_key(id)));
    assert_eq!(books.states_seq, Some(books.warm_seq));
    // Once listed, later refreshes read nothing.
    let (reads, listed) = load_states(
        &store,
        &mut books.states,
        &mut books.states_loaded,
        books.index.books.iter().map(|b| b.id.as_str()),
    );
    assert_eq!((reads, listed), (2, true));
    let (reads, listed) = load_states(
        &store,
        &mut books.states,
        &mut books.states_loaded,
        books.index.books.iter().map(|b| b.id.as_str()),
    );
    assert_eq!((reads, listed), (0, false));
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn paging_sorting_and_folder_navigation_flash_only_the_grid() -> anyhow::Result<()> {
    let (store, root) = collection_fixture("grid-only-refresh")?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books = browsing_books(&t, screen, Rc::new(Worker::stub()), store);
    books.navigation.folder = Some("/books/Fiction/Nested".into());
    books.refresh(&t);
    let grid_rect = books.grid.rect();
    let next_pos = Point::new(books.pager.rect().right() - t.target / 2, books.pager.rect().center().y);
    let back_pos = books.back.rect().center();
    let sort_pos = books.sort_button.rect().center();
    books.open_sort_menu(&t);
    let Some(Overlay::Sort(menu)) = books.overlay.take() else { panic!("the sort menu is open") };
    let author_pos = menu.item_rects(&t)[1].center();
    let choice = menu.choice_rect().unwrap();
    let list_pos = Point::new(choice.right() - choice.w / 4, choice.center().y);
    // Back at /books/Fiction, Nested is its only child: the first cell.
    books.navigation.folder = Some("/books/Fiction".into());
    books.refresh(&t);
    let child_pos = books.grid.cells()[0].1.center();
    books.navigation.folder = Some("/books/Fiction/Nested".into());
    books.refresh(&t);
    let mut app = crate::app::App::new(&paperwhite(), t.clone(), Box::new(books));
    app.frame();

    // Paging a folder: top bar stays untouched; Clean is confined to
    // the grid and ordered last (after pager Ui cleanup).
    app.on_gesture(Gesture::Down(next_pos));
    app.frame();
    app.on_gesture(Gesture::Tap(next_pos));
    let updates = app.frame();
    assert!(!updates.is_empty());
    assert_eq!(updates.last(), Some(&crate::platform::Update { rect: grid_rect, mode: RefreshMode::Clean }));
    assert!(
        updates[..updates.len() - 1].iter().all(|u| u.mode < RefreshMode::Clean),
        "non-flashing updates must precede Clean: {updates:?}"
    );
    assert!(updates.iter().all(|u| u.rect.y >= t.top_bar), "paging must not touch the top bar: {updates:?}");

    // A sort change: the same grid-only Clean; the header and the closing
    // menu take non-flashing updates below the top bar.
    app.on_gesture(Gesture::Down(sort_pos));
    app.frame();
    app.on_gesture(Gesture::Tap(sort_pos));
    app.frame();
    app.on_gesture(Gesture::Down(author_pos));
    app.frame();
    app.on_gesture(Gesture::Tap(author_pos));
    let updates = app.frame();
    assert_eq!(updates.last(), Some(&crate::platform::Update { rect: grid_rect, mode: RefreshMode::Clean }));
    assert!(updates[..updates.len() - 1].iter().all(|u| u.mode < RefreshMode::Clean), "one Clean: {updates:?}");
    assert!(updates.iter().all(|u| u.rect.y >= t.top_bar), "sorting must not touch the top bar: {updates:?}");

    // Navigating Back to parent folder: top bar stays untouched, Clean is confined to the grid.
    app.on_gesture(Gesture::Down(back_pos));
    app.frame();
    app.on_gesture(Gesture::Tap(back_pos));
    let updates = app.frame();
    let cleans: Vec<_> = updates.iter().filter(|u| u.mode == RefreshMode::Clean).collect();
    assert_eq!(cleans.len(), 1);
    assert_eq!(updates.last().map(|u| u.mode), Some(RefreshMode::Clean));
    assert!(cleans[0].rect.y >= t.top_bar, "folder flash must stay below top bar: {cleans:?}");
    assert!(updates.iter().all(|u| u.rect.y >= t.top_bar), "folder navigation must not touch top bar: {updates:?}");

    // In List, from the sort menu's View, rows of text page with Ui:
    // no flash anywhere.
    app.on_gesture(Gesture::Down(child_pos));
    app.on_gesture(Gesture::Tap(child_pos));
    app.frame();
    app.on_gesture(Gesture::Down(sort_pos));
    app.on_gesture(Gesture::Tap(sort_pos));
    app.frame();
    app.on_gesture(Gesture::Down(list_pos));
    app.on_gesture(Gesture::Tap(list_pos));
    app.frame();
    app.on_gesture(Gesture::Down(next_pos));
    app.on_gesture(Gesture::Tap(next_pos));
    let updates = app.frame();
    assert!(updates.iter().all(|u| u.mode <= RefreshMode::Ui), "List pages without a flash: {updates:?}");
    let grid_origin = (grid_rect.x, grid_rect.y);
    assert!(updates.iter().any(|u| u.mode == RefreshMode::Ui && (u.rect.x, u.rect.y) == grid_origin), "{updates:?}");

    drop(app);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn collections_share_state_and_restore_folder_pages_after_reader_and_restart() -> anyhow::Result<()> {
    let (store, root) = collection_fixture("resume")?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let worker = Rc::new(Worker::stub());
    let mut books = browsing_books(&t, screen, worker.clone(), store.clone());
    with_cx(&t, screen, |cx| {
        assert_eq!(books.folders, [PathBuf::from("/books"), PathBuf::from("/other/books")]);
        let p = books.grid.cells()[0].1.center();
        tap(&mut books, p, cx);
        assert_eq!(books.folders, [PathBuf::from("/books/Fiction")]);
        assert_eq!(books.shown_book(0).unwrap().id, "20", "loose root book stays directly in the root");
        let p = books.grid.cells()[0].1.center();
        tap(&mut books, p, cx);
        let p = books.grid.cells()[0].1.center();
        tap(&mut books, p, cx);
        assert_eq!(books.books.len(), 20);
        let next = books.pager.rect().split_right(t.target).0.center();
        tap(&mut books, next, cx);
        assert_eq!(books.pager.page, 1);
        let id = books.grid_book(books.grid.cells()[0].0).unwrap().id.clone();
        books.open(id.clone(), cx);
        assert!(books.reader.is_some());
        assert!(books.thumbnails.images.is_empty());
        let saved = BookState {
            position: crate::document::Position("same-anchor".into()),
            progress: 4321,
            ..Default::default()
        };
        store.save_book(&id, &saved).unwrap();
        books.returned(cx);
        assert_eq!(books.pager.page, 1);
        assert_eq!(books.navigation.folder, Some("/books/Fiction/Nested".into()));
        assert_eq!(books.states[&id].progress, 4321);
        let back = books.back.rect().center();
        tap(&mut books, back, cx);
        assert_eq!(books.navigation.folder, Some("/books/Fiction".into()));
        let p = books.grid.cells()[0].1.center();
        tap(&mut books, p, cx);
        assert_eq!(books.pager.page, 1, "Back and reenter retain the folder page");
        // Home icon returns to Home, and Library card reopens the exact folder and page.
        let home_btn = books.home_action.rect().center();
        tap(&mut books, home_btn, cx);
        assert!(books.is_home());
        let card = books.home_view.library_card.center();
        tap(&mut books, card, cx);
        assert!(!books.is_home());
        assert_eq!(books.navigation.folder, Some("/books/Fiction/Nested".into()));
        assert_eq!(books.pager.page, 1);
        books.after_present();
        books.navigation_writer.flush().unwrap();
        // Reader settings saves cannot overwrite library navigation.
        store.save_settings(&store.settings()).unwrap();
        assert_eq!(store.navigation(), books.navigation);
    });
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn collection_snapshots_defer_under_touch_and_overlays_then_fall_back_safely() -> anyhow::Result<()> {
    let (store, root) = collection_fixture("updates")?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books = browsing_books(&t, screen, Rc::new(Worker::stub()), store.clone());
    with_cx(&t, screen, |cx| {
        books.navigate(Some("/books/Fiction/Nested".into()), cx);
        books.pager.page = 1;
        books.save_navigation();
        books.after_present();
        books.navigation_writer.flush().unwrap();
        let old = (*books.index).clone();
        books.pending = Some(Snapshot { partial: true, ..Default::default() });
        books.apply_pending(cx);
        assert_eq!(books.navigation.folder, Some("/books/Fiction/Nested".into()));
        assert_eq!(store.navigation().page(), 1, "incomplete checkpoints cannot erase saved pages");
        books.pending = Some(Snapshot { index: Arc::new(old), ..Default::default() });
        books.apply_pending(cx);
        assert_eq!(books.pager.page, 1);
        let p = books.grid.cells()[0].1.center();
        books.on_gesture(Gesture::Down(p), cx);
        books.on_gesture(Gesture::LongPress(p), cx);
        let mut kept = book(0);
        kept.path = "/books/Fiction/Nested/0.epub".into();
        books.pending = Some(Snapshot {
            index: Arc::new(LibraryIndex { books: vec![kept], ..Default::default() }),
            ..Default::default()
        });
        books.apply_pending(cx);
        assert_eq!(books.books.len(), 20);
        books.on_gesture(Gesture::End(p), cx);
        books.apply_pending(cx);
        assert_eq!(books.books.len(), 20, "menu captures the old book identity");
        books.overlay = None;
        books.overlay = Some(Overlay::Details(Details::from_text(&t, screen, "Folder", "path".into())));
        books.apply_pending(cx);
        assert!(books.pending.is_some());
        let outside = Point::new(1, 1);
        books.on_gesture(Gesture::Down(outside), cx);
        assert!(matches!(books.on_gesture(Gesture::Tap(outside), cx), Action::None));
        assert!(books.details().is_none());
        assert_eq!(books.books.len(), 1, "closing Details applies the waiting update");
        assert_eq!((books.pager.page, books.grid.cells().len()), (0, 1), "the page clamps");
        books.pending = Some(Snapshot {
            index: Arc::new(LibraryIndex { books: vec![book(0)], ..Default::default() }),
            ..Default::default()
        });
        books.apply_pending(cx);
        books.after_present();
        books.navigation_writer.flush().unwrap();
        assert_eq!(books.navigation.folder, Some("/books".into()));
        assert_eq!(books.pager.page, 0);
        assert!(!store.navigation().folder_pages.contains_key(std::path::Path::new("/books/Fiction/Nested")));
        books.pending = Some(Snapshot::default());
        books.apply_pending(cx);
        assert!(books.navigation.folder.is_none());
    });
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn a_single_root_library_skips_the_chooser() -> anyhow::Result<()> {
    let root = temp_root("single-root");
    let library = root.join("My Library");
    std::fs::create_dir_all(&library)?;
    let store = Store::at(root.join("data"));
    store.save_library_folders(vec![root.join("documents"), library.clone()])?;
    let mut b0 = book(0);
    b0.path = library.join("loose.epub");
    let mut b1 = book(1);
    b1.path = library.join("Tolkien/hobbit.epub");
    let index = LibraryIndex { books: vec![b0, b1], ..Default::default() };
    store.save_library(&index)?;
    store.rebuild_home_summary(&index)?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books =
        Books::with_library(&t, screen, Rc::new(Worker::stub()), store.clone(), Some(LibraryWorker::stub()));
    assert_eq!(books.library_card_subtitle(), "1 folder · 2 books");
    let home_battery = books.battery_rect;
    // Tapping the Library card skips the root chooser because only My Library has books.
    with_cx(&t, screen, |cx| {
        let card = books.home_view.library_card.center();
        tap(&mut books, card, cx);
        books.scanning = false;
        assert!(!books.is_home());
        assert_eq!(books.navigation.folder, Some(library.clone()));
        assert!(books.is_top_level());
        assert_eq!(books.library_subtitle(), "1 folder · 2 books");
        assert!(!books.back.enabled, "no Back arrow at single-root top level");
        assert!(books.new_folder.enabled, "New folder enabled at single-root top level");
        assert_eq!(books.battery_rect, home_battery, "battery stays fixed across Home & Library");
        // Entering subfolder enables Back.
        books.navigate(Some(library.join("Tolkien")), cx);
        assert!(!books.is_top_level());
        assert_eq!(books.library_subtitle(), "1 book");
        assert!(books.back.enabled);
        // Tapping Home icon returns to Home.
        let home = books.home_action.rect().center();
        tap(&mut books, home, cx);
        assert!(books.is_home());
    });
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn browse_by_groups_navigate_like_folders_without_folder_actions() -> anyhow::Result<()> {
    let (store, root) = browse_fixture("navigate")?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books = browsing_books(&t, screen, Rc::new(Worker::stub()), store.clone());
    let names = |b: &Books| b.tiles.iter().map(|t| t.name.clone()).collect::<Vec<_>>();
    let ids = |b: &Books| b.shown_books().map(|b| b.id.clone()).collect::<Vec<_>>();
    with_cx(&t, screen, |cx| {
        let p = books.browse_rect.center();
        tap(&mut books, p, cx);
        let item = books.browse_menu().unwrap().item_rects(&t)[2].center();
        tap(&mut books, item, cx);
        assert_eq!(books.navigation.browse, library::groups::Browse::Authors);
        assert_eq!(names(&books), ["Hobb, Robin", "Ann Leckie"]);
        assert!(books.is_top_level() && books.books.is_empty());
        assert!(!books.show_new_folder(), "no New folder in a view of groups");

        let hobb = books.grid.cells()[0].1.center();
        tap(&mut books, hobb, cx);
        assert_eq!(books.breadcrumb(), ["Authors", "Hobb, Robin"]);
        assert_eq!((names(&books), books.books.len(), books.pager.pages), (vec!["Farseer".into()], 14, 2));
        // Book actions: no Move, in the menu or the selection.
        books.open_menu("0".into(), Point::new(600, 600), &t);
        let labels: Vec<_> = books.menu().unwrap().items.iter().map(|(_, l)| l.clone()).collect();
        books.overlay = None;
        assert!(labels.contains(&"Select".into()) && !labels.contains(&"Move".into()), "{labels:?}");
        books.start_selection(Target::Book("0".into()), cx);
        assert!(!books.selection.as_ref().unwrap().can_move);
        books.end_selection(cx);

        let next = books.pager.rect().split_right(t.target).0.center();
        tap(&mut books, next, cx);
        assert_eq!(books.pager.page, 1);
        let (group, series) = (books.tiles[0].group.clone(), books.tiles[0].series.clone());
        books.open_group(Some(group), series, cx);
        assert_eq!(books.breadcrumb(), ["Authors", "Hobb, Robin", "Farseer"]);
        assert_eq!(ids(&books), ["15", "14"], "series order, whatever the sort");
        assert!(!books.show_sort());
        let back = books.back.rect().center();
        tap(&mut books, back, cx);
        assert_eq!((books.breadcrumb().len(), books.pager.page), (2, 1), "back to the author at its page");
        tap(&mut books, back, cx);
        assert!(books.is_top_level());

        // A group's menu: no folder actions; its search finds only its books.
        books.open_group_menu(1, Point::new(600, 600), &t);
        let labels: Vec<_> = books.menu().unwrap().items.iter().map(|(_, l)| l.clone()).collect();
        assert_eq!(labels, ["Open", "Mark all finished", "Search in this group"]);
        let item = books.menu().unwrap().item_rects(&t)[2].center();
        tap(&mut books, item, cx);
        assert_eq!(ids(&books), ["16"]);
        books.search.as_mut().unwrap().keyboard.visible = false;
        let all = books.search.as_ref().unwrap().all.rect().center();
        tap(&mut books, all, cx);
        assert_eq!(books.books.len(), 17);
        let close = books.search_action.rect().center();
        tap(&mut books, close, cx);
        assert_eq!(books.breadcrumb(), ["Authors", "Ann Leckie"]);

        // A rescan without her book: back to the view's top.
        let mut index = store.library();
        index.books.retain(|b| b.id != "16");
        books.receive(Snapshot { index: Arc::new(index), revision: 1, ..Default::default() }, cx);
        assert!(books.is_top_level());
        assert_eq!(names(&books), ["Hobb, Robin"]);
        books.after_present();
        books.navigation_writer.flush().unwrap();
    });
    drop(books);
    // The view is remembered across restarts.
    let books = browsing_books(&t, screen, Rc::new(Worker::stub()), store);
    assert_eq!(books.navigation.browse, library::groups::Browse::Authors);
    assert_eq!(names(&books), ["Hobb, Robin", "Ann Leckie"], "the saved index still has her");
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn all_books_lists_every_library_book_in_sort_order_and_is_remembered() -> anyhow::Result<()> {
    let root = temp_root("all-books");
    let store = Store::at(root.clone());
    store.save_library_folders(vec!["/books".into()])?;
    // 16 library books, some nested, titled against index order and by
    // authors in it; then one gone from disk, one in a folder no longer in
    // the list, and one outside every library folder.
    let index: Vec<Book> = (0..19)
        .map(|i| {
            let mut b = book(i);
            (b.metadata.title, b.metadata.authors) = (format!("Title {:02}", 18 - i), format!("Author {i:02}"));
            b.path = match i {
                16 => "/books/gone.epub".into(),
                17 => "/off/17.epub".into(),
                18 => "/elsewhere/18.epub".into(),
                _ if i % 3 == 0 => format!("/books/Nested/Deeper/{i}.epub").into(),
                _ => format!("/books/{i}.epub").into(),
            };
            b.available = i != 16;
            b
        })
        .collect();
    store.save_library(&LibraryIndex { books: index, ..Default::default() })?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books = browsing_books(&t, screen, Rc::new(Worker::stub()), store.clone());
    let all: Vec<String> = (0..16).map(|i| i.to_string()).collect();
    let mut ids: Vec<String> = Vec::new();
    with_cx(&t, screen, |cx| {
        books.set_browse(Browse::Books, cx);
        assert!(books.is_top_level() && books.tiles.is_empty() && books.folders.is_empty());
        assert_eq!((books.breadcrumb(), books.library_subtitle()), (vec!["All books".into()], "16 books".into()));
        ids = books.shown_books().map(|b| b.id.clone()).collect();
        assert_eq!(ids, all.iter().rev().cloned().collect::<Vec<_>>(), "by Title");
        books.set_sort(Sort::Author, cx);
        ids = books.shown_books().map(|b| b.id.clone()).collect();
        assert_eq!(ids, all, "by Author");
        assert!(books.show_sort() && !books.show_new_folder());
        assert_eq!(books.pager.pages, 2);
        let next = books.pager.rect().split_right(t.target).0.center();
        tap(&mut books, next, cx);
        books.after_present();
        books.navigation_writer.flush().unwrap();
    });
    drop(books);
    let books = browsing_books(&t, screen, Rc::new(Worker::stub()), store);
    assert_eq!((books.navigation.browse, books.pager.page), (Browse::Books, 1), "view and page remembered");
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn jump_letters_mark_first_new_letters_and_fold_accents() {
    // The issue's example: B, F, G and T start over the pages, G on F's
    // page. On each page the first letter not seen before gets a marker,
    // so C, G and Z, which share a page with an earlier new letter, get none.
    let texts = ["Apple", "Apricot", "Banana", "Cherry", "Fig", "Grape", "Tango", "Zebra"];
    assert_eq!(Books::jump_markers(texts, 2), [('A', 0), ('B', 1), ('F', 2), ('T', 3)]);

    // Accents fold as search folds them, digits share `#` (a shorter number
    // sorts first, so 300 before 2001 is in order). In the sort's own byte
    // order ASCII Z comes before É, so the accented titles after Zebra add
    // no second E and the markers stay.
    let texts = ["300", "2001", "Eel", "Zebra", "Éclair", "Émile", "Ωmega"];
    assert_eq!(Books::jump_markers(texts, 1), [('#', 0), ('E', 2), ('Z', 3), ('Ω', 6)]);

    // A text starting with neither a letter nor a digit sorts ahead of the
    // letters and gets no marker, not the letter after its quote.
    assert_eq!(Books::jump_markers(["\"Quoted\"", "Apple", "Quince"], 1), [('A', 1), ('Q', 2)]);

    // A listing whose first characters go backwards has no markers: a folder's
    // name after a book's, and any other out-of-order text. (The Recent sorts
    // are covered at screen level: every label is empty, so no letter shows.)
    for texts in [["Zoo", "Apple"], ["b", "A"]] {
        assert!(Books::jump_markers(texts, 2).is_empty(), "{texts:?}");
    }
    assert!(Books::jump_markers([""; 0], 2).is_empty());
    assert!(Books::jump_markers(["Apple"], 0).is_empty());
}

#[test]
fn jump_letter_labels_drop_when_they_would_overlap() {
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut jump = PageJump::new(&t, screen, 0, 20, L10n::default(), vec![('A', 0), ('B', 1), ('C', 2), ('D', 19)]);
    let placed = jump.layout_markers(|_| 60);
    let letters: Vec<char> = placed.iter().map(|(c, _, _)| *c).collect();
    assert_eq!(letters, ['A', 'C', 'D'], "B sits on A's label and drops; D keeps the far edge");
    // Only a drawn label is tappable: B's slot still exists, but no label
    // was placed there, so a tap on the part of the slot clear of A's and
    // C's labels jumps nowhere.
    let slot = jump.marker_rects[1];
    let right_of_a = placed[0].1.right();
    let left_of_c = placed[1].1.x;
    let x = (right_of_a + left_of_c) / 2;
    assert!(slot.contains(Point::new(x, slot.center().y)), "the point is on B's slot");
    assert!(jump.on_gesture(&Gesture::Tap(Point::new(x, slot.center().y))).is_none(), "a dropped label isn't tappable");
}

#[test]
fn jump_sheet_letters_follow_the_sort_and_tapping_one_jumps() -> anyhow::Result<()> {
    let root = temp_root("jump-letters");
    let store = Store::at(root.clone());
    store.save_library_folders(vec!["/books".into()])?;
    // One author per letter run, titles against index order; 24 books give
    // two tiles pages in Author sort (12 per page at 300 dpi).
    let books: Vec<Book> = (0..24)
        .map(|i| {
            let mut b = book(i);
            b.path = format!("/books/{i}.epub").into();
            let letter = ['A', 'B', 'F', 'T'][i / 6];
            b.metadata.title = format!("Title {i:02}");
            b.metadata.authors = format!("Test {letter}uthor {i:02}");
            b.metadata.author_sort = format!("{letter}uthor {i:02}, Test");
            b
        })
        .collect();
    store.save_library(&LibraryIndex { books, ..Default::default() })?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books = browsing_books(&t, screen, Rc::new(Worker::stub()), store.clone());
    with_cx(&t, screen, |cx| {
        books.navigate(Some("/books".into()), cx);
        books.set_sort(Sort::Author, cx);
        assert_eq!(books.pager.pages, 2, "24 books at 12 per page");
        let counter = books.pager.rect().center();
        tap(&mut books, counter, cx);
        let jump = books.jump().expect("the sheet opens");
        assert_eq!(jump.markers, [('A', 0), ('F', 1)]);
        // The drawn label: its slot is a whole page wide, the label sits
        // at the slot's right end (page 1 is the track's far end).
        let rect = jump.layout_markers(|_| 20)[1].1;
        tap(&mut books, rect.center(), cx);
        assert_eq!(books.pager.page, 1, "tapping F jumps to its page");
        assert!(books.jump().is_none());

        // The Recently sorts have no text to show.
        books.set_sort(Sort::RecentlyAdded, cx);
        assert!(books.jump_markers_for_listing().is_empty());
        books.set_sort(Sort::RecentlyRead, cx);
        assert!(books.jump_markers_for_listing().is_empty());

        // A folder ahead of the books goes backwards in Author order.
        let mut index = store.library();
        let mut folder_book = book(24);
        folder_book.path = "/books/Zoo/z.epub".into();
        folder_book.metadata.authors = "Test Zoo".into();
        folder_book.metadata.author_sort = "Zoo, Test".into();
        index.books.push(folder_book);
        store.save_library(&index).unwrap();
        books.receive(Snapshot { index: Arc::new(index), ..Default::default() }, cx);
        books.set_sort(Sort::Author, cx);
        assert!(books.jump_markers_for_listing().is_empty(), "folders then books");

        // The Authors view orders by surname, not the displayed name: every
        // tile displays "Test …uthor NN" but sorts by "…uthor NN, Test".
        books.set_browse(Browse::Authors, cx);
        assert_eq!(books.jump_markers_for_listing(), [('A', 0), ('F', 1), ('Z', 2)]);

        // The Status view is left out explicitly.
        books.set_browse(Browse::Status, cx);
        assert!(books.jump_markers_for_listing().is_empty(), "Status shows none");
    });
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn shared_folder_names_follow_the_folders_and_navigation() -> anyhow::Result<()> {
    let (store, root) = collection_fixture("shared-names")?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books = browsing_books(&t, screen, Rc::new(Worker::stub()), store);
    let shared = HashSet::from(["books".to_owned()]);
    assert_eq!(books.shared_names, shared, "two top-level roots are named books");
    with_cx(&t, screen, |cx| books.navigate(Some("/books".into()), cx));
    assert!(books.shared_names.is_empty(), "inside a folder the path row names the parent");
    with_cx(&t, screen, |cx| books.navigate(None, cx));
    assert_eq!(books.shared_names, shared, "back at the top level");
    books.roots.retain(|r| r != std::path::Path::new("/other/books"));
    books.rebuild_collections();
    books.refresh(&t);
    assert!(books.shared_names.is_empty(), "one root left with that name");
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn library_change_on_shown_page_updates_indexed_books() -> anyhow::Result<()> {
    let (store, root) = collection_fixture("change-on-shown-page")?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books = browsing_books(&t, screen, Rc::new(Worker::stub()), store);
    with_cx(&t, screen, |cx| {
        books.navigate(Some("/books/Fiction/Nested".into()), cx);
        books.pager.page = 1;
        books.refresh(&t);
        let before: Vec<String> = books.shown_books().map(|b| b.id.clone()).collect();
        assert_eq!(before.len(), 20);
        // Remove the first book (shifting every later index in `self.index.books`)
        // and add a new one sorting onto the shown page.
        let removed_path = books.shown_book(0).unwrap().path.clone();
        let removed_id = books.shown_book(0).unwrap().id.clone();
        let mut added = book(99);
        added.path = "/books/Fiction/Nested/99.epub".into();
        books.apply_changes(vec![(1, PathChange::Remove(removed_path)), (2, PathChange::Add(Box::new(added)))], cx);
        assert_eq!(books.pager.page, 1);
        let mut expected = before;
        expected.retain(|id| id != &removed_id);
        expected.push("99".into());
        let visible = books.visible_book_ids();
        assert_eq!(visible, expected[12..]);
        for (i, _) in books.grid.cells() {
            let shown = books.grid_book(i).unwrap();
            let in_index = books.index.books.iter().find(|b| b.id == shown.id).unwrap();
            assert!(std::ptr::eq(shown, in_index), "grid borrows from self.index without cloning");
        }
        // A snapshot replacing `self.index` with reversed entries keeps page 1 accurate too.
        let mut next = (*books.index).clone();
        next.books.reverse();
        next.books.retain(|b| b.id != expected[12]);
        expected.remove(12);
        books.pending = Some(Snapshot { index: Arc::new(next), revision: 3, ..Default::default() });
        books.apply_pending(cx);
        assert_eq!(books.visible_book_ids(), expected[12..]);
    });
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}
