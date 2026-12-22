//! Library search: scope, snapshots, typing and where it starts.

use super::*;

#[test]
fn search_preserves_scope_query_result_page_and_underlying_navigation() -> anyhow::Result<()> {
    let (store, root) = collection_fixture("search-return")?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books = browsing_books(&t, screen, Rc::new(Worker::stub()), store.clone());
    with_cx(&t, screen, |cx| {
        books.navigate(Some("/books/Fiction".into()), cx);
        let before = books.navigation.clone();
        books.toggle_search(cx);
        assert_eq!(
            books.search.as_ref().unwrap().scope,
            Scope::Collection { folder: "/books/Fiction".into(), store_books: None }
        );
        assert!(books.on_text_input(&TextInput::Insert("Title".into()), cx));
        assert!(books.on_text_input(&TextInput::Submit, cx));
        assert_eq!(books.books.len(), 20, "folder search includes nested books");
        assert!(books.folders.is_empty());
        let next = books.pager.rect().split_right(t.target).0.center();
        tap(&mut books, next, cx);
        assert_eq!(books.pager.page, 1);
        books.after_present();
        let id = books.grid_book(books.grid.cells()[0].0).unwrap().id.clone();
        books.open(id.clone(), cx);
        store
            .save_book(
                &id,
                &BookState {
                    progress: 4321,
                    position: crate::document::Position("anchor".into()),
                    ..Default::default()
                },
            )
            .unwrap();
        books.returned(cx);
        assert_eq!(books.pager.page, 1);
        let search = books.search.as_ref().unwrap();
        assert_eq!(search.field.value(), "Title");
        assert_eq!(search.scope, Scope::Collection { folder: "/books/Fiction".into(), store_books: None });
        assert_eq!(books.states[&id].progress, 4321);
        // The writer thread persists asynchronously; make the newest
        // snapshot durable so the file read below cannot race it.
        books.navigation_writer.flush().unwrap();
        assert_eq!(store.navigation(), before, "search paging never overwrites library navigation");
        books.open(id, cx);
        let reader = books.reader.as_mut().unwrap();
        reader.receive(Reply::Error { generation: books.generation, message: "fixture open failure".into() }, cx);
        assert!(reader.open_error().is_some());
        books.returned(cx);
        assert_eq!(books.pager.page, 1, "failed opens preserve the search too");
        books.toggle_search(cx);
        assert_eq!(books.navigation, before);
        assert_eq!(books.pager.page, before.page());
        assert_eq!(books.folders, [PathBuf::from("/books/Fiction/Nested")]);
        // At multi-root top level, "This folder" is disabled.
        books.navigate(None, cx);
        books.toggle_search(cx);
        assert!(!books.search.as_ref().unwrap().current.enabled);
        books.toggle_search(cx);
        assert!(books.navigation.folder.is_none());
    });
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn search_snapshots_capture_touches_update_matches_and_never_broaden_missing_scope() -> anyhow::Result<()> {
    let (store, root) = collection_fixture("search-scan")?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books = browsing_books(&t, screen, Rc::new(Worker::stub()), store);
    with_cx(&t, screen, |cx| {
        books.navigate(Some("/books/Fiction".into()), cx);
        books.toggle_search(cx);
        books.edit_search(&TextInput::Insert("Needle".into()), cx);
        cx.now = books.deadline().expect("typing arms search debounce");
        books.on_tick(cx);
        assert!(books.books.is_empty());
        let mut index = (*books.index).clone();
        index.books[0].metadata.title = "NEEDLE".into();
        books.pending = Some(Snapshot { index: Arc::new(index.clone()), ..Default::default() });
        books.apply_pending(cx);
        assert_eq!(books.books.len(), 1, "an open keyboard does not block updates");
        books.edit_search(&TextInput::Clear, cx);
        assert_eq!(books.books.len(), 20);
        books.edit_search(&TextInput::Submit, cx);
        books.pager.page = 2;
        books.save_navigation();
        let p = books.grid.cells()[0].1.center();
        books.on_gesture(Gesture::Down(p), cx);
        index.books.retain(|b| b.id == "0");
        books.pending = Some(Snapshot { index: Arc::new(index), ..Default::default() });
        books.apply_pending(cx);
        assert_eq!(books.books.len(), 20);
        books.on_gesture(Gesture::Cancel(p), cx);
        assert_eq!(books.books.len(), 1);
        assert_eq!(books.pager.page, 0);
        // Menus and sheets retain the old identity until dismissed.
        books.open_menu("0".into(), p, &t);
        books.pending = Some(Snapshot::default());
        books.apply_pending(cx);
        assert!(books.pending.is_some());
        books.overlay = None;
        books.overlay = Some(Overlay::Details(Details::from_text(&t, screen, "Details", "body".into())));
        books.apply_pending(cx);
        assert!(books.pending.is_some());
        books.overlay = None;
        books.apply_pending(cx);
        assert!(books.books.is_empty());
        assert_eq!(
            books.search.as_ref().unwrap().scope,
            Scope::Collection { folder: "/books/Fiction".into(), store_books: None }
        );
        assert!(books.navigation.folder.is_none());
        books.toggle_search(cx);
        assert!(books.navigation.folder.is_none());
    });
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn search_typing_debounces_and_flushes_on_clear_submit_or_dismiss() -> anyhow::Result<()> {
    let (store, root) = collection_fixture("search-debounce")?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books = browsing_books(&t, screen, Rc::new(Worker::stub()), store);
    books.working = false;
    with_cx(&t, screen, |cx| {
        books.toggle_search(cx);
        assert_eq!(books.books.len(), 22);
        assert!(books.deadline().is_none());
        assert!(!books.busy());

        // Rapid typing updates the field immediately but defers matching/sorting.
        let t0 = cx.now;
        books.edit_search(&TextInput::Insert("N".into()), cx);
        let d1 = books.deadline().expect("first keystroke arms debounce");
        assert_eq!(d1, t0 + SEARCH_DEBOUNCE);
        assert!(books.busy());
        assert_eq!(books.search.as_ref().unwrap().field.value(), "N");
        assert_eq!(books.books.len(), 22, "results wait for the debounce");

        cx.now = t0 + std::time::Duration::from_millis(50);
        books.edit_search(&TextInput::Insert("eedle".into()), cx);
        let d2 = books.deadline().expect("subsequent keystroke extends debounce");
        assert_eq!(d2, cx.now + SEARCH_DEBOUNCE);
        assert_eq!(books.books.len(), 22);

        // Ticking just before the deadline does not apply yet.
        cx.now = d2 - std::time::Duration::from_millis(1);
        books.on_tick(cx);
        assert!(books.busy());
        assert_eq!(books.books.len(), 22);

        // Ticking at the deadline applies the folded query once.
        cx.now = d2;
        books.on_tick(cx);
        assert!(books.deadline().is_none());
        assert!(!books.busy());
        assert!(books.books.is_empty());

        // Trailing whitespace does not change the folded query, so no debounce is armed.
        books.edit_search(&TextInput::Insert(" ".into()), cx);
        assert!(books.deadline().is_none());
        assert!(!books.busy());

        // Clear applies immediately without waiting for a debounce tick.
        books.edit_search(&TextInput::Clear, cx);
        assert!(books.deadline().is_none());
        assert!(!books.busy());
        assert_eq!(books.books.len(), 22);

        // Typing then backspacing back to the committed query cancels the pending debounce.
        books.edit_search(&TextInput::Insert("x".into()), cx);
        assert!(books.deadline().is_some());
        books.edit_search(&TextInput::Backspace, cx);
        assert!(books.deadline().is_none());
        assert!(!books.busy());

        // Submit flushes a pending debounced edit immediately.
        books.edit_search(&TextInput::Insert("Needle".into()), cx);
        assert!(books.deadline().is_some());
        books.edit_search(&TextInput::Submit, cx);
        assert!(books.deadline().is_none());
        assert!(!books.busy());
        assert!(!books.search.as_ref().unwrap().keyboard.visible);
        assert!(books.books.is_empty());

        // Dismiss also flushes a pending debounced edit immediately.
        books.search.as_mut().unwrap().keyboard.visible = true;
        books.search.as_mut().unwrap().field.focused = true;
        books.edit_search(&TextInput::Clear, cx);
        books.edit_search(&TextInput::Insert("Missing".into()), cx);
        assert!(books.deadline().is_some());
        books.edit_search(&TextInput::Dismiss, cx);
        assert!(books.deadline().is_none());
        assert!(!books.busy());
        assert!(books.books.is_empty());

        // Closing search drops any pending debounce.
        books.search.as_mut().unwrap().keyboard.visible = true;
        books.search.as_mut().unwrap().field.focused = true;
        books.edit_search(&TextInput::Insert("!".into()), cx);
        assert!(books.deadline().is_some());
        books.toggle_search(cx);
        assert!(books.deadline().is_none());
        assert!(!books.busy());
    });
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn typing_uses_local_updates_and_keyboard_dismissal_consumes_the_touch() -> anyhow::Result<()> {
    let (store, root) = collection_fixture("search-refresh")?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books = browsing_books(&t, screen, Rc::new(Worker::stub()), store);
    with_cx(&t, screen, |cx| {
        books.toggle_search(cx);
        let search_button = books.search_action.rect().center();
        tap(&mut books, search_button, cx);
        assert!(books.search.is_some(), "outside tap only dismisses the keyboard");
        assert!(!books.search.as_ref().unwrap().keyboard.visible);
        books.search.as_mut().unwrap().field.focused = true;
        books.search.as_mut().unwrap().keyboard.visible = true;
    });
    let mut app = crate::app::App::new(&paperwhite(), t.clone(), Box::new(books));
    app.frame();
    for text in ["q", "s", "p", "v", "ГРЕЦИЯ"] {
        assert!(app.on_text_input(&TextInput::Insert(text.into())));
        assert!(!app.wants_exit());
        let updates = app.frame();
        assert!(!updates.is_empty());
        assert!(updates.iter().all(|u| u.mode < RefreshMode::Clean && u.rect.y >= t.top_bar));
    }
    assert!(app.on_text_input(&TextInput::Clear));
    assert!(app.frame().iter().all(|u| u.mode < RefreshMode::Clean));
    assert!(app.on_text_input(&TextInput::Submit));
    app.frame();
    assert!(!app.on_text_input(&TextInput::Insert("q".into())), "unfocused input can reach simulator shortcuts");
    app.on_sleep();
    assert!(!app.on_text_input(&TextInput::Insert("x".into())));
    drop(app);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn search_starts_where_it_was_opened_and_names_the_place() -> anyhow::Result<()> {
    let (store, root) = browse_fixture("search-here")?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books = browsing_books(&t, screen, Rc::new(Worker::stub()), store);
    // Opens the tile named `name` in the current view of groups.
    fn open(b: &mut Books, name: &str, cx: &mut EventCx) {
        let tile = b.tiles.iter().find(|t| t.name == name).unwrap_or_else(|| panic!("no tile {name}"));
        let (group, series) = (tile.group.clone(), tile.series.clone());
        b.open_group(Some(group), series, cx);
    }
    let everything: Vec<String> = (0..17).map(|i| i.to_string()).collect();
    type Place = fn(&mut Books, &mut EventCx);
    let cases: [(&str, Place, &str, bool, Vec<String>); 7] = [
        ("Home", |b, cx| b.open_home(cx), "This folder", false, everything.clone()),
        ("a subfolder", |b, cx| b.navigate(Some("/books/Leckie".into()), cx), "This folder", true, vec!["16".into()]),
        (
            "an author",
            |b, cx| {
                b.set_browse(Browse::Authors, cx);
                open(b, "Ann Leckie", cx);
            },
            "This author",
            true,
            vec!["16".into()],
        ),
        (
            "standalones",
            |b, cx| {
                b.set_browse(Browse::Series, cx);
                open(b, "Standalones", cx);
            },
            "This group",
            true,
            (0..14).chain([16]).map(|i| i.to_string()).collect(),
        ),
        (
            "a genre's series",
            |b, cx| {
                b.set_browse(Browse::Genres, cx);
                open(b, "Fantasy", cx);
                open(b, "Farseer", cx);
            },
            "This series",
            true,
            vec!["14".into(), "15".into()],
        ),
        ("the Authors top", |b, cx| b.set_browse(Browse::Authors, cx), "This folder", false, everything.clone()),
        ("the single-root Folders top", |b, cx| b.set_browse(Browse::Folders, cx), "This folder", false, everything),
    ];
    with_cx(&t, screen, |cx| {
        for (place, go, label, enabled, ids) in cases {
            books.set_browse(Browse::Folders, cx);
            books.navigate(Some("/books".into()), cx);
            go(&mut books, cx);
            books.toggle_search(cx);
            let search = books.search.as_ref().unwrap();
            assert_eq!((search.current.label.as_str(), search.current.enabled), (label, enabled), "{place}");
            assert_eq!(search.scope == Scope::All, !enabled, "{place}: starts in here when there is one");
            let mut shown: Vec<_> = books.shown_books().map(|b| b.id.clone()).collect();
            shown.sort_by_key(|id| id.parse::<usize>().unwrap());
            assert_eq!(shown, ids, "{place}");
            books.toggle_search(cx);
        }
    });
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn folder_search_picks_the_store_folders_books_by_the_tree() -> anyhow::Result<()> {
    let (store, root) = store_books_fixture("search-store")?;
    let _kobo = crate::platform::storage::override_store_books("/store");
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books = browsing_books(&t, screen, Rc::new(Worker::stub()), store);
    with_cx(&t, screen, |cx| {
        // The root's counts include the store folder's books, which are not
        // beneath it on disk: its own scope picks them the same way.
        books.navigate(Some("/books".into()), cx);
        assert_eq!(books.collections.book_count(Some("/books".as_ref())), 22);
        let scope = books.collection_scope("/books".into());
        let mut cache = SearchCache::default();
        cache.sync(&books.index);
        let found: Vec<_> =
            books.index.books.iter().filter(|b| cache.matches(b, "", &scope)).map(|b| b.id.clone()).collect();
        assert_eq!(found.len(), 22, "the root's scope picks the store books its counts include");
        // Searching inside the store folder finds exactly its books.
        books.navigate(Some("/store".into()), cx);
        books.toggle_search(cx);
        let mut ids: Vec<_> = books.shown_books().map(|b| b.id.clone()).collect();
        ids.sort_by_key(|id| id.parse::<usize>().unwrap());
        assert_eq!(ids, ["20", "21"]);
        books.toggle_search(cx);
        // An ordinary folder stays prefix-only: the store's books don't
        // count in it and don't show in its search.
        books.navigate(Some("/books/Fiction".into()), cx);
        assert_eq!(books.collections.book_count(Some("/books/Fiction".as_ref())), 10);
        books.toggle_search(cx);
        assert_eq!(books.books.len(), 10);
        books.toggle_search(cx);
    });
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}
