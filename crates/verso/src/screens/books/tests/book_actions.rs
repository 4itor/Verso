//! Book and folder actions: deleting, naming folders, marking finished,
//! the synopsis and the details sheet.

use super::*;
use crate::screens::books::sheets::detail_pages;
use crate::screens::books::text::reading_stats;

#[test]
fn book_actions_hide_inapplicable_removal_and_keep_delete_routing() -> anyhow::Result<()> {
    let (store, root) = collection_fixture("conditional-actions")?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books = browsing_books(&t, screen, Rc::new(Worker::stub()), store.clone());
    books.navigation.folder = Some("/books/Fiction/Nested".into());
    books.refresh(&t);
    // Browsing in Library never offers the removal.
    let reading = BookState { position: crate::document::Position("saved-position".into()), ..Default::default() };
    store.save_book("0", &reading).unwrap();
    books.set_book_state("0".into(), reading);
    books.open_menu("0".into(), Point::new(600, 600), &t);
    assert!(!books.menu().unwrap().items.iter().any(|(_, l)| l == "Remove from Home"));
    assert!(books.menu().unwrap().items.iter().any(|(_, l)| l == "Mark did not finish"));
    books.overlay = None;
    books.home_active = true;
    with_cx(&t, screen, |cx| {
        for (position, hidden, finished, dnf, can_remove, can_dnf, expected_len) in [
            ("", false, false, false, false, false, 5),
            ("saved-position", false, false, false, true, true, 7),
            ("saved-position", true, false, false, false, true, 6),
            ("saved-position", false, true, false, false, false, 5),
            ("saved-position", false, false, true, false, false, 5),
        ] {
            let state = BookState {
                position: crate::document::Position(position.into()),
                hidden_from_continue: hidden,
                finished,
                did_not_finish: dnf,
                ..Default::default()
            };
            store.save_book("0", &state).unwrap();
            // The menu reads the screen's cached state, kept in step with saves.
            books.set_book_state("0".into(), state);
            books.open_menu("0".into(), Point::new(600, 600), &t);
            let menu = &books.menu().unwrap();
            assert_eq!(menu.items.iter().any(|(_, label)| label == "Remove from Home"), can_remove);
            assert_eq!(menu.items.iter().any(|(_, label)| label == "Mark did not finish"), can_dnf);
            assert_eq!(menu.items.len(), expected_len);
            let rect = menu.rect();
            let delete =
                Point::new(rect.center().x, rect.y + t.mm(1.0) + (menu.items.len() as i32 - 1) * t.row + t.row / 2);
            tap(&mut books, delete, cx);
            assert!(books.confirm().is_some(), "the last row always asks to delete");
            assert_eq!(store.book("0").hidden_from_continue, hidden);
            books.overlay = None;
        }
        let state = BookState { position: crate::document::Position("saved-position".into()), ..Default::default() };
        store.save_book("0", &state).unwrap();
        books.set_book_state("0".into(), state);
        books.open_menu("0".into(), Point::new(600, 600), &t);
        let rect = books.menu().unwrap().rect();
        // Row 3: Mark did not finish; Row 4: Pin to Home; Row 5: Remove from Home.
        let remove = Point::new(rect.center().x, rect.y + t.mm(1.0) + 5 * t.row + t.row / 2);
        tap(&mut books, remove, cx);
        assert!(store.book("0").hidden_from_continue);
        assert!(books.confirm().is_none());
        // Marking did not finish persists and clears on Mark unfinished.
        let state = BookState { position: crate::document::Position("saved-position".into()), ..Default::default() };
        store.save_book("0", &state).unwrap();
        books.set_book_state("0".into(), state);
        books.open_menu("0".into(), Point::new(600, 600), &t);
        let rect = books.menu().unwrap().rect();
        let dnf = Point::new(rect.center().x, rect.y + t.mm(1.0) + 3 * t.row + t.row / 2);
        tap(&mut books, dnf, cx);
        assert!(store.book("0").did_not_finish && !store.book("0").finished);
        books.open_menu("0".into(), Point::new(600, 600), &t);
        let rect = books.menu().unwrap().rect();
        let unmark = Point::new(rect.center().x, rect.y + t.mm(1.0) + 3 * t.row + t.row / 2);
        tap(&mut books, unmark, cx);
        assert!(!store.book("0").did_not_finish && !store.book("0").finished);
    });
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn details_reset_asks_then_clears_the_books_stats_off_the_ui_thread() -> anyhow::Result<()> {
    use crate::stats::store::{ReadingSession, Year};
    let (store, _root) = collection_fixture("reset-stats")?;
    let stats = crate::stats::BookStats { read_secs: 600, sessions: 1, ..Default::default() };
    store.save_book("0", &BookState { finished: true, stats: Some(stats), ..Default::default() })?;
    let year = crate::stats::store::dir(&store.root()).join("2026.json");
    std::fs::create_dir_all(year.parent().unwrap())?;
    let session = |id: u64, book: &str| ReadingSession {
        id,
        book_id: book.into(),
        date: "2026-12-01".into(),
        secs: 600,
        ..Default::default()
    };
    let sessions = vec![session(1, "0"), session(2, "1")];
    crate::store::atomic(&year, &Year { sessions, ..Default::default() })?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books = browsing_books(&t, screen, Rc::new(Worker::stub()), store.clone());
    books.navigation.folder = Some("/books/Fiction/Nested".into());
    books.refresh(&t);
    with_cx(&t, screen, |cx| {
        books.book_menu_chosen("0".into(), BookAction::Details, cx);
        let reset = books.details().unwrap().reset.as_ref().unwrap().1.rect().center();
        tap(&mut books, reset, cx);
        let cancel = books.confirm().expect("asks first").cancel.rect().center();
        tap(&mut books, cancel, cx);
        assert!(books.confirm().is_none() && books.stats_reset.is_none(), "Cancel keeps everything");
        books.book_menu_chosen("0".into(), BookAction::Details, cx);
        tap(&mut books, reset, cx);
        let accept = books.confirm().unwrap().delete.rect().center();
        tap(&mut books, accept, cx);
        assert!(books.overlay.is_none() && books.stats_reset.is_some(), "resets on a thread of its own");
    });
    let toasts = wait_while(&mut books, &t, screen, |b| b.stats_reset.is_some());
    assert_eq!(toasts, ["Reading stats reset"]);
    assert_eq!((store.book("0").stats, store.book("0").finished), (None, true));
    assert_eq!(books.states["0"].stats, None, "the screen's cached state is read again");
    let left: Year = serde_json::from_slice(&std::fs::read(&year)?)?;
    assert_eq!(left.sessions.iter().map(|s| s.book_id.as_str()).collect::<Vec<_>>(), ["1"]);
    // Without time recorded, Details has no Reset.
    with_cx(&t, screen, |cx| books.book_menu_chosen("0".into(), BookAction::Details, cx));
    assert!(books.details().unwrap().reset.is_none());
    Ok(())
}

#[test]
fn delete_asks_first_then_removes_file_state_index_and_cover() -> anyhow::Result<()> {
    let (store, root) = collection_fixture("delete")?;
    // The book lives in a library folder with its real stamp and a ready
    // cover under its real key, so the library worker's startup pass
    // finds nothing to change. Otherwise, if that pass finished before
    // the test, the book would be unavailable and gone from the view.
    let library = root.join("Library");
    std::fs::create_dir_all(&library)?;
    let mut settings = store.settings();
    settings.library_folders.get_or_insert_default().push(library.clone());
    store.save_settings(&settings)?;
    let file = library.join("doomed.epub");
    std::fs::write(&file, b"not really an epub")?;
    let mut index = store.library();
    index.books[0].path = file.clone();
    index.books[0].stamp = library::worker::stamp(&std::fs::metadata(&file)?)?;
    let cover = library::covers::key(&index.books[0], crate::gfx::ColorMode::Gray8, false);
    index.books[0].cover = Cover::Ready(cover.clone());
    store.save_library(&index)?;
    std::fs::create_dir_all(store.cover_path("x").parent().unwrap())?;
    std::fs::write(crate::library::covers::in_shard(store.cover_path(&cover)), b"png")?;
    std::fs::write(crate::library::covers::in_shard(store.small_cover_path(&cover)), b"png")?;
    store.save_book("0", &BookState { progress: 1234, ..Default::default() })?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books = browsing_books_live(&t, screen, Rc::new(Worker::stub()), store.clone());
    books.navigation.folder = Some(library.clone());
    books.refresh(&t);
    let item = |books: &Books| {
        let menu = &books.menu().unwrap();
        Point::new(
            menu.rect().center().x,
            menu.rect().y + t.mm(1.0) + (menu.items.len() as i32 - 1) * t.row + t.row / 2,
        )
    };
    with_cx(&t, screen, |cx| {
        assert!(books.shown_books().any(|b| b.id == "0"));
        // Cancel keeps everything.
        books.open_menu("0".into(), Point::new(600, 600), &t);
        let p = item(&books);
        tap(&mut books, p, cx);
        assert!(books.confirm().is_some());
        let cancel = books.confirm().unwrap().cancel.rect().center();
        tap(&mut books, cancel, cx);
        assert!(books.confirm().is_none() && file.exists());
        // Delete removes the file and reading state, and the view updates at once.
        books.open_menu("0".into(), Point::new(600, 600), &t);
        let p = item(&books);
        tap(&mut books, p, cx);
        let delete = books.confirm().unwrap().delete.rect().center();
        tap(&mut books, delete, cx);
        assert!(books.confirm().is_none());
        assert!(!file.exists());
        assert_eq!(store.book("0").progress, 0);
        assert!(!books.shown_books().any(|b| b.id == "0"));
        assert!(!books.index.books.iter().any(|b| b.id == "0"));
        // An index published before the worker dropped the book doesn't bring it back.
        books.pending = Some(Snapshot { index: Arc::new(index.clone()), ..Default::default() });
        books.apply_pending(cx);
        assert!(!books.shown_books().any(|b| b.id == "0"));
    });
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while store.library().books.iter().any(|b| b.path == file)
        || store.cover_path(&cover).exists()
        || store.small_cover_path(&cover).exists()
    {
        assert!(std::time::Instant::now() < deadline, "the library worker drops the deleted book");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn folder_name_errors_root_menu_and_stale_publications() -> anyhow::Result<()> {
    let (store, root) = collection_fixture("folder-actions")?;
    let library = root.join("library");
    std::fs::create_dir_all(&library)?;
    let mut settings = store.settings();
    settings.library_folders = Some(vec![library.clone()]);
    store.save_settings(&settings)?;
    store.save_library(&LibraryIndex { empty_folders: vec![library.clone()], ..Default::default() })?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books = browsing_books_live(&t, screen, Rc::new(Worker::stub()), store.clone());
    wait_while(&mut books, &t, screen, |b| b.scanning || b.working);
    with_cx(&t, screen, |cx| {
        books.navigate(Some(library.clone()), cx);
        books.open_folder_menu(library.clone(), Point::new(200, 600), &t);
        let rect = books.menu().unwrap().rect();
        let rename = Point::new(rect.center().x, rect.y + t.mm(1.0) + 7 * t.row + t.row / 2);
        tap(&mut books, rename, cx);
        assert!(books.menu().is_some() && books.name_sheet().is_none(), "root rename is disabled");
        let delete = Point::new(rename.x, rename.y + t.row);
        tap(&mut books, delete, cx);
        assert!(books.menu().is_some() && books.confirm().is_none(), "root delete is disabled");
        books.overlay = None;
        // A folder that only contains a library folder lies outside every
        // root: nothing there could be created and ever shown.
        let parent = root.clone();
        assert!(!books.folder_creatable(&parent) && books.folder_creatable(&library));
        books.open_folder_menu(parent.clone(), Point::new(200, 600), &t);
        let rect = books.menu().unwrap().rect();
        let new_row = Point::new(rect.center().x, rect.y + t.mm(1.0) + 6 * t.row + t.row / 2);
        tap(&mut books, new_row, cx);
        assert!(books.menu().is_some() && books.name_sheet().is_none(), "New folder is disabled above a root");
        books.overlay = None;
        books.start_name(NameOperation::Create(parent.clone()), &t);
        books.on_text_input(&TextInput::Insert("Lost".into()), cx);
        books.on_text_input(&TextInput::Submit, cx);
        assert!(!parent.join("Lost").exists());
        books.overlay = None;
        let create = books.new_folder.rect().center();
        tap(&mut books, create, cx);
        assert!(books.name_sheet().is_some());
        books.on_text_input(&TextInput::Insert(".hidden".into()), cx);
        books.on_text_input(&TextInput::Submit, cx);
        assert!(!books.name_sheet().unwrap().error.is_empty());
        books.on_text_input(&TextInput::Clear, cx);
        books.on_text_input(&TextInput::Insert("Old".into()), cx);
        books.on_text_input(&TextInput::Submit, cx);
        assert!(books.name_sheet().is_none());
        let old = library.join("Old");
        assert!(books.folders.contains(&old));
        let before = (*books.index).clone();
        books.navigate(Some(old.clone()), cx);
        books.start_name(NameOperation::Rename(old.clone()), &t);
        books.on_text_input(&TextInput::Clear, cx);
        books.on_text_input(&TextInput::Insert("New".into()), cx);
        books.on_text_input(&TextInput::Submit, cx);
        let new = library.join("New");
        assert!(new.exists() && !old.exists());
        assert_eq!(books.navigation.folder, Some(new.clone()));
        books.pending = Some(Snapshot { index: Arc::new(before), ..Default::default() });
        books.apply_pending(cx);
        assert!(books.index.empty_folders.contains(&new));
        assert!(!books.index.empty_folders.contains(&old));
        let revision = books.changes.last().unwrap().0;
        let acknowledged = (*books.index).clone();
        books.pending = Some(Snapshot { index: Arc::new(acknowledged), revision, ..Default::default() });
        books.apply_pending(cx);
        assert_eq!(books.navigation.folder, Some(new.clone()));
        // Submitting the unchanged name closes the sheet and queues nothing.
        let queued = books.changes.len();
        books.start_name(NameOperation::Rename(new.clone()), &t);
        books.on_text_input(&TextInput::Submit, cx);
        assert!(books.name_sheet().is_none() && books.changes.len() == queued);
        // Reuse Old after rename. An acknowledged snapshot must keep it.
        books.start_name(NameOperation::Create(library.clone()), &t);
        books.on_text_input(&TextInput::Insert("Old".into()), cx);
        books.on_text_input(&TextInput::Submit, cx);
        let revision = books.changes.last().unwrap().0;
        books.pending = Some(Snapshot { index: books.index.clone(), revision, ..Default::default() });
        books.apply_pending(cx);
        assert!(books.index.empty_folders.contains(&old));
        books.ask_delete_folder(new.clone(), cx);
        assert!(books.confirm().unwrap().working && new.exists());
        books.run_pending_work(cx);
        assert!(!books.has_pending_work() && new.exists(), "counting does not delete or redispatch");
        // A quick count waits for the counting sheet's refresh.
        std::thread::sleep(std::time::Duration::from_millis(50));
        books.on_background(cx);
        assert!(books.confirm().unwrap().working && books.deadline().is_some_and(|at| at <= cx.now + COUNT_SETTLE));
        wait_deleting(&mut books, cx);
        assert!(!books.confirm().unwrap().working && new.exists());
        let cancel = books.confirm().unwrap().cancel.rect().center();
        tap(&mut books, cancel, cx);
        assert!(new.exists());
        books.ask_delete_folder(new.clone(), cx);
        books.run_pending_work(cx);
        wait_deleting(&mut books, cx);
        let delete = books.confirm().unwrap().delete.rect().center();
        tap(&mut books, delete, cx);
        assert!(books.has_pending_work() && new.exists(), "a folder tree deletes after its progress frame");
        books.run_pending_work(cx);
        // The worker may already be deleting, so the folder can be gone here.
        assert!(!books.has_pending_work());
        assert!(books.confirm().is_some_and(|c| c.working), "progress sheet stays open while deleting");
        books.run_pending_work(cx);
        assert_eq!(books.pending_deletes.len(), 1, "a confirmed delete dispatches only once");
        wait_deleting(&mut books, cx);
        assert!(books.confirm().is_none());
        assert!(!new.exists());
        assert_eq!(books.navigation.folder, Some(library.clone()));
        assert!(books.folders.contains(&old));
        // Once the index and a worker Home both carry the edits, drop them.
        let latest = books.changes.last().unwrap().0;
        books.worker_home_revision = latest - 1;
        books.pending = Some(Snapshot { index: books.index.clone(), revision: latest, ..Default::default() });
        books.apply_pending(cx);
        assert_eq!(books.changes.iter().map(|(r, _)| *r).collect::<Vec<_>>(), [latest]);
        books.worker_home_revision = latest;
        books.prune_changes();
        assert!(books.changes.is_empty());
    });
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn deleting_the_last_book_keeps_its_empty_folder() -> anyhow::Result<()> {
    let (store, root) = collection_fixture("last-book")?;
    let folder = root.join("Only");
    std::fs::create_dir_all(&folder)?;
    let path = folder.join("book.epub");
    std::fs::write(&path, b"book")?;
    // KOReader's sidecar would otherwise keep the folder non-empty.
    std::fs::create_dir(folder.join("book.sdr"))?;
    std::fs::write(folder.join("book.sdr/metadata.epub.lua"), b"progress")?;
    let mut b = book(0);
    b.path = path;
    store.save_library(&LibraryIndex { books: vec![b], ..Default::default() })?;
    let mut settings = store.settings();
    settings.library_folders = Some(vec![root.clone()]);
    store.save_settings(&settings)?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books = browsing_books(&t, screen, Rc::new(Worker::stub()), store);
    with_cx(&t, screen, |cx| {
        books.navigate(Some(folder.clone()), cx);
        books.delete("0", cx);
        assert!(!folder.join("book.sdr").exists(), "the sidecar goes with its book");
        assert_eq!(books.navigation.folder, Some(folder.clone()));
        assert_eq!(books.collections.folders[&folder].count, 0);
        assert!(books.index.empty_folders.contains(&folder));
        assert!(books.books.is_empty());
    });
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn home_delete_before_browsing_defers_the_index_and_replays_on_load() -> anyhow::Result<()> {
    let (store, root) = collection_fixture("home-delete")?;
    let book = store.library().books.into_iter().find(|b| b.id == "20").unwrap();
    store.select_home_book(&book);
    store.save_book(&book.id, &BookState { last_opened: 7, progress: 1000, ..Default::default() })?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books =
        Books::with_library(&t, screen, Rc::new(Worker::stub()), store.clone(), Some(LibraryWorker::stub()));
    let on_home = |books: &Books| books.home.books.iter().any(|e| e.book.id == book.id);
    with_cx(&t, screen, |cx| {
        assert!(on_home(&books));
        books.delete(&book.id, cx);
        assert!(!books.browsing_ready && books.index.books.is_empty(), "Home deletes don't load the index");
        assert!(!on_home(&books));
        // The stubbed library worker never saves, like one that hasn't caught up.
        assert!(store.library().books.iter().any(|b| b.id == book.id));
        books.reload_home();
        books.apply_pending(cx);
        assert!(!on_home(&books), "a saved summary predating the delete is patched");
        // The worker catches up: its saved summary has the delete, counted once.
        let mut index = store.library();
        index.books.retain(|b| b.id != book.id);
        let caught_up = store.rebuild_home_summary(&index).unwrap();
        books.library.post_home(caught_up.clone(), books.changes.last().unwrap().0);
        books.reload_home();
        assert!(books.library.take_home().is_none(), "the older summary is dropped");
        books.apply_pending(cx);
        assert_eq!(books.home.library_books, caught_up.library_books, "the delete isn't replayed");
        books.prepare_browsing();
        assert!(books.browsing_ready);
        assert!(!books.index.books.iter().any(|b| b.id == book.id));
        assert_eq!(books.index.books.len(), 21);
    });
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn delete_messages_and_folder_subtitles_name_what_is_inside() {
    let l10n = L10n::default();
    let folder = |books, folders, other_files| {
        folder_delete_message("Tolkien", &files::Contents { books, folders, other_files }, l10n)
    };
    let selection = |books, folders, other_files, has_folders| {
        selection::selection_delete_message(&files::Contents { books, folders, other_files }, has_folders, l10n)
    };
    for (message, expected) in [
        (folder(0, 0, 0), "The empty folder “Tolkien” will be removed from this device."),
        (folder(0, 1, 0), "“Tolkien” and the empty folder in it will be removed from this device."),
        (folder(0, 3, 0), "“Tolkien” and the 3 empty folders in it will be removed from this device."),
        (
            folder(1, 0, 0),
            "“Tolkien” and everything in it will be removed from this device: 1 book and its reading progress.",
        ),
        (
            folder(12, 2, 3),
            "“Tolkien” and everything in it will be removed from this device: \
                 12 books and their reading progress, 3 other files.",
        ),
        (folder(0, 1, 1), "“Tolkien” and everything in it will be removed from this device: 1 other file."),
        (selection(1, 0, 0, false), "1 book and its reading progress will be removed from this device."),
        (selection(3, 0, 0, false), "3 books and their reading progress will be removed from this device."),
        (
            selection(0, 2, 0, true),
            "The selection and everything in its folders will be removed from this device: 2 folders.",
        ),
        (
            selection(1, 1, 3, true),
            "The selection and everything in its folders will be removed from this device: \
                 1 book and its reading progress, 1 folder, 3 other files.",
        ),
    ] {
        assert_eq!(message, expected);
    }
    let mut folder = collections::Folder::default();
    assert_eq!(folder_subtitle(&folder, l10n), "No books", "a library folder may hold other files");
    folder.parent = Some("/books".into());
    assert_eq!(folder_subtitle(&folder, l10n), "Empty");
    folder.children.insert("/books/Tolkien/nested".into());
    assert_eq!(folder_subtitle(&folder, l10n), "1 folder");
    folder.count = 2;
    assert_eq!(folder_subtitle(&folder, l10n), "2 books");
}

#[test]
fn details_paginate_long_unicode_paths_and_page_without_a_flash() {
    let theme = Theme::for_dpi(167);
    let mut text = crate::gfx::TextRenderer::new();
    let content = format!("Title\n\nAuthor\n\nFile: {}", "Папка 世界 / ".repeat(300));
    let area = Rect::new(0, 0, 400, 500);
    let pages = detail_pages(&mut text, &content, theme.body, area);
    assert!(pages.len() > 1);
    assert_eq!(pages.concat(), content);
    for page in &pages {
        assert!(text.measure(page, theme.body, Some(area.w as f32)).1 <= area.h as f32);
    }
    // Paging the sheet cleans it with `Ui` in both modes, never a flash.
    let screen = Rect::new(0, 0, 600, 800);
    for dark in [false, true] {
        let mut details = Details::from_text(&theme, screen, "Details", content.clone());
        details.pager.set(0, pages.len());
        let mut forced = Vec::new();
        let swipe = Gesture::Swipe {
            dir: crate::ui::gesture::Direction::Left,
            from: Point::new(500, 600),
            to: Point::new(100, 600),
        };
        let closed = details.on_gesture(
            &swipe,
            &mut EventCx {
                theme: &theme,
                screen,
                l10n: L10n::default(),
                now: std::time::Instant::now(),
                battery: None,
                dark,
                toast: &mut None,
                forced: &mut forced,
                needs_redraw: &mut false,
                swipe: &mut None,
            },
        );
        assert!(!closed);
        assert_eq!(details.pager.page, 1);
        assert_eq!(
            forced,
            [crate::platform::Update { rect: details.sheet.rect(), mode: RefreshMode::Ui }],
            "dark: {dark}"
        );
    }
}

#[test]
fn synopsis_html_keeps_markup_and_plain_paragraphs() {
    assert_eq!(synopsis_html("<p>A <i>saga</i>.</p>"), "<p>A <i>saga</i>.</p>");
    assert_eq!(
        synopsis_html("One & two\nlines.\r\n\r\n  Next 1 < 2.\n\n\n"),
        "<p>One &amp; two<br>lines.</p><p>Next 1 &lt; 2.</p>"
    );
    let blocks = crate::dictionary::html_blocks(&synopsis_html("First.\n\nSecond."));
    let texts: Vec<_> = blocks.iter().filter(|b| !b.text.is_empty()).map(|b| b.text.as_str()).collect();
    assert_eq!(texts, ["First.", "Second."]);
}

#[test]
fn synopsis_shows_from_the_menu_only_for_books_that_have_one() -> anyhow::Result<()> {
    let root = temp_root("library-synopsis");
    std::fs::create_dir_all(root.join("books-folder"))?;
    let store = Store::at(root.join("state"));
    let mut settings = store.settings();
    settings.library_folder = Some(root.join("books-folder"));
    store.save_settings(&settings)?;
    let with = root.join("books-folder/0.epub");
    crate::library::epub::tests::fixture(
        &with,
        r#"<package><metadata><title>T</title><description>&lt;p&gt;A &lt;i&gt;sweeping&lt;/i&gt; saga.&lt;/p&gt;</description></metadata></package>"#,
        &[],
    )?;
    let md_with = root.join("books-folder/2.md");
    std::fs::write(&md_with, "---\ntitle: Field Notes\ndescription: Plain Markdown synopsis.\n---\n\nBody\n")?;
    let mut shelf: Vec<_> = (0..2)
        .map(|i| {
            let mut b = book(i);
            b.path = root.join(format!("books-folder/{i}.epub"));
            b.metadata.synopsis = Some(i == 0);
            b
        })
        .collect();
    let mut md_book = book(2);
    md_book.path = md_with;
    md_book.metadata = library::read_metadata(&md_book.path)?;
    shelf.push(md_book);
    store.save_library(&LibraryIndex { books: shelf, ..Default::default() })?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books = browsing_books(&t, screen, Rc::new(Worker::stub()), store);
    books.pager.page = 1;
    books.refresh(&t);
    let labels =
        |books: &Books| -> Vec<String> { books.menu().unwrap().items.iter().map(|(_, l)| l.clone()).collect() };
    books.open_menu("1".into(), Point::new(600, 800), &t);
    assert!(!labels(&books).iter().any(|l| l == "Synopsis"));
    books.open_menu("0".into(), Point::new(600, 800), &t);
    let items = labels(&books);
    assert_eq!(items[..4], ["Open", "Details", "Synopsis", "Mark finished"]);
    let tap = |books: &mut Books, cx: &mut EventCx, label: &str| {
        let (menu_items, rects) = {
            let menu = &books.menu().unwrap();
            (labels(books), menu.item_rects(cx.theme))
        };
        let at = rects[menu_items.iter().position(|l| l == label).unwrap()].center();
        books.on_gesture(Gesture::Down(at), cx);
        books.on_gesture(Gesture::Tap(at), cx);
    };
    with_cx(&t, screen, |cx| {
        tap(&mut books, cx, "Synopsis");
        let sheet = books.synopsis().expect("the synopsis opens");
        let crate::gfx::StyledBlock::Paragraph(p) = &sheet.text.blocks()[0] else { panic!() };
        assert_eq!(p.text, "A sweeping saga.");
        assert!(
            p.spans
                .iter()
                .any(|s| &p.text[s.bytes.clone()] == "sweeping" && s.style.contains(crate::gfx::SpanStyle::ITALIC))
        );
        let outside = Point::new(1, 1);
        books.on_gesture(Gesture::Down(outside), cx);
        books.on_gesture(Gesture::Tap(outside), cx);
        assert!(books.synopsis().is_none());
        // The items after it still do what they say.
        books.open_menu("0".into(), Point::new(600, 800), &t);
        tap(&mut books, cx, "Mark finished");
        // Markdown synopsis dispatches through library::read_synopsis.
        books.open_menu("2".into(), Point::new(600, 800), &t);
        tap(&mut books, cx, "Synopsis");
        let sheet = books.synopsis().expect("markdown synopsis opens");
        let crate::gfx::StyledBlock::Paragraph(p) = &sheet.text.blocks()[0] else { panic!() };
        assert_eq!(p.text, "Plain Markdown synopsis.");
    });
    assert!(books.store.book("0").finished);
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn status_waits_for_states_then_follows_marking_finished() -> anyhow::Result<()> {
    // 36 books: more states than are read on the UI thread.
    let (store, root) = warm_fixture("status", 0)?;
    let reading = BookState { position: crate::document::Position("p".into()), last_opened: 5, ..Default::default() };
    store.save_book("0", &reading)?;
    store.save_book("1", &BookState { finished: true, ..reading })?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books = browsing_books_live(&t, screen, Rc::new(Worker::stub()), store);
    wait_while(&mut books, &t, screen, |b| b.scanning);
    let shown = |b: &Books| b.tiles.iter().map(|t| (t.name.clone(), t.books.len())).collect::<Vec<_>>();
    with_cx(&t, screen, |cx| books.set_browse(Browse::Status, cx));
    assert!(books.status_waiting() && books.tiles.is_empty());
    assert_eq!(books.groups_empty_message(), "Loading reading states…");
    wait_while(&mut books, &t, screen, |b| b.status_waiting());
    assert_eq!(shown(&books), [("Reading".into(), 1), ("Unread".into(), 34), ("Finished".into(), 1)]);

    with_cx(&t, screen, |cx| {
        books.open_group(Some("reading".into()), None, cx);
        assert_eq!(books.shown_books().map(|b| b.id.as_str()).collect::<Vec<_>>(), ["0"]);
        // Marked finished off-thread, the book moves and its emptied group goes.
        books.mark_books("Reading", &["0".into()], true);
        wait_marking(&mut books, cx);
    });
    assert!(books.is_top_level());
    assert_eq!(shown(&books), [("Unread".into(), 34), ("Finished".into(), 2)]);
    // Returning to Home clears group tiles so Recent books aren't displaced by them.
    with_cx(&t, screen, |cx| books.open_home(cx));
    assert!(books.is_home() && books.tiles.is_empty() && books.tile(0).is_none());
    assert!(!books.books.is_empty());
    assert_eq!(books.grid_book(0).map(|b| b.id.as_str()), Some(books.shown_book(0).unwrap().id.as_str()));
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn book_details_show_reading_stats_once_recorded() {
    use crate::reader::speed::ReadingSpeed;
    let l10n = L10n::default();
    let established = ReadingSpeed { chars_per_sec: 20.0, samples: 40 };
    assert_eq!(reading_stats(&BookState::default(), l10n), None, "nothing read");
    let young = BookState { reading_speed: Some(ReadingSpeed { samples: 1, ..established }), ..Default::default() };
    assert_eq!(reading_stats(&young, l10n), None, "a speed not yet established");
    // Speed only: the pace falls back to it.
    let speed = BookState { reading_speed: Some(established), ..Default::default() };
    assert_eq!(reading_stats(&speed, l10n).as_deref(), Some("Reading stats\nReading pace: 240 words/min"));
    // Recorded time: the pace comes from timed turns, not the estimate.
    let stats = crate::stats::BookStats {
        read_secs: 6 * 3600 + 12 * 60,
        read_pages: 248,
        read_chars: 250 * 60 * 5,
        timed_secs: 3600,
        days_read: 8,
        first_read: 1_795_000_000,
        ..Default::default()
    };
    let read = BookState { stats: Some(stats.clone()), ..speed.clone() };
    let first = crate::screens::format::date(crate::clock::LocalDateTime::at(1_795_000_000).unwrap(), l10n);
    let text = reading_stats(&read, l10n).unwrap();
    // The day it was recorded on, after travel to another zone.
    let recorded = crate::stats::BookStats { first_read_day: "2026-11-17".into(), ..stats };
    let travelled = reading_stats(&BookState { stats: Some(recorded), ..speed }, l10n).unwrap();
    assert!(travelled.ends_with("First read: 17 Nov 2026"), "{travelled}");
    assert_eq!(
        text,
        format!(
            "Reading stats\nTime read: 6 h 12 min\nReading pace: 250 words/min\nPages read: 248\nDays read: 8\nFirst read: {first}"
        )
    );
    let book = crate::library::selection_tests::book(0);
    let t = Theme::for_dpi(300);
    let details = Details::new(&t, Rect::new(0, 0, 1272, 1696), &book, &read, l10n);
    assert!(details.content.ends_with(&format!("\n\n{text}")), "{}", details.content);
}

#[test]
fn status_text_names_new_progress_finished_and_rereading() {
    let l10n = L10n::default();
    let reading = BookState { position: crate::document::Position("p".into()), progress: 3456, ..Default::default() };
    assert_eq!(status(&BookState::default(), l10n), "New");
    assert_eq!(status(&reading, l10n), "34%");
    let finished = BookState { finished: true, ..reading };
    assert_eq!(status(&finished, l10n), "Finished", "no date for books marked before dates were kept");
    let rereading = BookState { rereading: true, ..finished.clone() };
    assert_eq!(status(&rereading, l10n), "Finished · re-reading 34%");
    let at = crate::screens::format::date(crate::clock::LocalDateTime::at(1_795_000_000).unwrap(), l10n);
    assert_eq!(
        status(&BookState { status_at: 1_795_000_000, ..rereading }, l10n),
        format!("Finished · {at} · re-reading 34%")
    );
    let dnf = BookState { did_not_finish: true, finished: false, rereading: false, ..finished };
    assert_eq!(status(&dnf, l10n), "Did not finish · 34%");
    assert_eq!(status(&BookState { status_at: 1_795_000_000, ..dnf }, l10n), format!("Did not finish · {at} · 34%"));
    assert_eq!(status(&BookState { did_not_finish: true, ..Default::default() }, l10n), "Did not finish");
}

#[test]
fn large_folder_menus_leave_state_reads_to_the_worker() -> anyhow::Result<()> {
    let (store, root) = warm_fixture("menu-states", 40)?;
    let index = store.library();
    let ids_in = |folder: &std::path::Path| {
        index.books.iter().filter(|b| b.path.starts_with(folder)).map(|b| b.id.clone()).collect::<Vec<_>>()
    };
    let folder = PathBuf::from("/books/F0");
    let small_folder = PathBuf::from("/books/F1");
    let large = ids_in(&folder);
    let small = ids_in(&small_folder);
    assert!(large.len() > LISTED_STATES && small.len() <= LISTED_STATES);
    for id in &large {
        store.save_book(id, &BookState { finished: true, ..Default::default() })?;
    }
    store.save_book("4", &BookState { finished: true, ..Default::default() })?;
    // A saved record outside both folders reveals a whole-library listing.
    store.save_book("8", &BookState { finished: true, ..Default::default() })?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books = browsing_books_live(&t, screen, Rc::new(Worker::stub()), store.clone());
    wait_while(&mut books, &t, screen, |b| b.scanning);
    let label = |books: &Books| books.menu().unwrap().items[3].1.clone();
    assert!(books.states.is_empty());

    let warm_seq = books.warm_seq;
    books.open_folder_menu(small_folder, Point::new(200, 600), &t);
    assert_eq!(label(&books), "Mark all finished");
    assert_eq!(books.warm_seq, warm_seq);
    assert!(books.states_seq.is_none() && !books.states_loaded);
    assert_eq!(books.states.len(), small.len());
    assert!(small.iter().all(|id| books.states.contains_key(id)));
    assert!(!books.states.contains_key("8"));

    books.overlay = None;
    books.open_folder_menu(folder.clone(), Point::new(200, 600), &t);
    assert_eq!(label(&books), "Mark all finished", "provisional until the worker's states land");
    assert!(books.warm_seq > warm_seq);
    assert_eq!(books.states_seq, Some(books.warm_seq));
    assert!(!books.states_loaded);
    assert_eq!(books.states.len(), small.len(), "a large folder's records are not read on the UI thread");
    assert!(!books.relabel_mark_all());

    // The live worker handles the state-only request even though the current
    // folder (/books) has no direct books, completing the library cache.
    let warm = wait_warm(&mut books);
    assert!(warm.states_complete);
    books.apply_warm(warm, &t);
    assert!(books.states_loaded && books.states.contains_key("8"));
    assert!(books.relabel_mark_all(), "the open menu is corrected when the states land");
    assert_eq!(label(&books), "Mark all unfinished");
    assert!(!books.relabel_mark_all());
    books.open_folder_menu(folder, Point::new(200, 600), &t);
    assert_eq!(label(&books), "Mark all unfinished");

    // An incomplete state reply must clear `states_seq` so later requests aren't wedged.
    books.states_loaded = false;
    books.states_seq = Some(books.warm_seq);
    books.apply_warm(
        WarmResult {
            seq: books.warm_seq,
            page: 0,
            total_items: 0,
            tiles: Vec::new(),
            states: Some(HashMap::new()),
            states_complete: false,
            opened_ranks: None,
            reads: 0,
            listed: false,
            elapsed: std::time::Duration::ZERO,
        },
        &t,
    );
    assert!(books.states_seq.is_none());
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn finishing_and_unfinishing_books_and_folders() -> anyhow::Result<()> {
    let (store, root) = collection_fixture("mark-finished")?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books = browsing_books_live(&t, screen, Rc::new(Worker::stub()), store.clone());
    wait_while(&mut books, &t, screen, |b| b.scanning);
    let nested = std::path::PathBuf::from("/books/Fiction/Nested");
    let ids = books.folder_book_ids(&nested);
    assert_eq!(ids.len(), 20);
    let label = |books: &Books| books.menu().unwrap().items[3].1.clone();
    with_cx(&t, screen, |cx| {
        // A partly finished folder offers "Mark all finished"; the book menu follows each book.
        books.mark_book(&ids[0], true, cx);
        assert!(store.book(&ids[0]).finished && books.is_finished(&ids[0]));
        assert!(store.book(&ids[0]).status_at > 0, "Mark finished dates the book");
        assert!(status(&store.book(&ids[0]), L10n::default()).starts_with("Finished · "), "Details shows the date");
        assert!(crate::stats::store::read_books(&store.root()).books[&ids[0]].finished, "and the statistics");
        books.open_menu(ids[0].clone(), Point::new(200, 600), &t);
        assert_eq!(books.menu().unwrap().items[2].1, "Mark unfinished");
        books.open_menu(ids[1].clone(), Point::new(200, 600), &t);
        assert_eq!(books.menu().unwrap().items[2].1, "Mark finished");
        books.open_folder_menu(nested.clone(), Point::new(200, 600), &t);
        assert_eq!(label(&books), "Mark all finished");
        books.overlay = None;
        // Marking the folder finishes every book in it and its subfolders, and nothing else.
        books.ask_mark_folder("/books/Fiction".into(), true, cx);
        let confirm = books.confirm().expect("the confirmation is open");
        let accept = confirm.delete.rect().center();
        let cancel = confirm.cancel.rect().center();
        tap(&mut books, accept, cx);
        assert!(books.has_pending_work() && books.confirm().unwrap().working);
        cx.toast.take();
        let reads = crate::store::book_edit_reads();
        books.run_pending_work(cx);
        assert!(!books.has_pending_work());
        assert!(!books.pending_marks.is_empty(), "the confirmed batch is pending its worker reply");
        assert!(books.confirm().is_some_and(|c| c.working), "progress sheet stays open while marking");
        tap(&mut books, cancel, cx);
        assert!(books.confirm().is_some(), "the sheet ignores touches while marking");
        assert!(cx.toast.is_none(), "dispatch does not report completion early");
        assert_eq!(crate::store::book_edit_reads(), reads, "dispatch performs no record reads on the UI thread");
        wait_marking(&mut books, cx);
        assert!(books.confirm().is_none(), "the progress sheet closes once the reply lands");
        assert_eq!(cx.toast.as_ref().map(|t| t.text.as_str()), Some("Marked 19 books in “Fiction” finished"));
        assert!(books.folder_book_ids("/books/Fiction".as_ref()).iter().all(|id| store.book(id).finished));
        assert!(!store.book("20").finished, "a book outside the folder is untouched");
        assert!(ids.iter().all(|id| store.book(id).status_at > 0), "Mark all finished dates every book");
        let named = crate::stats::store::read_books(&store.root());
        assert!(
            ids[1..].iter().all(|id| named.books.get(id).is_some_and(|b| !b.title.is_empty())),
            "statistics name subfolders' books"
        );
        books.open_folder_menu(nested.clone(), Point::new(200, 600), &t);
        assert_eq!(label(&books), "Mark all unfinished");
        books.overlay = None;
        // Unmarking one book turns the folder back to "Mark all finished"; positions stay.
        let before = store.book(&ids[3]).position.clone();
        store.save_book(&ids[3], &BookState { status_at: 1, rereading: true, ..store.book(&ids[3]) }).unwrap();
        books.mark_book(&ids[3], false, cx);
        let unmarked = store.book(&ids[3]);
        assert!(!unmarked.finished && !unmarked.rereading && unmarked.status_at > 1);
        assert_eq!(store.book(&ids[3]).position, before);
        books.open_folder_menu(nested.clone(), Point::new(200, 600), &t);
        assert_eq!(label(&books), "Mark all finished");
        books.overlay = None;
        books.mark_books("Nested", &ids, false);
        wait_marking(&mut books, cx);
        assert_eq!(cx.toast.as_ref().map(|t| t.text.as_str()), Some("Marked 19 books in “Nested” unfinished"));
        assert!(ids.iter().all(|id| !store.book(id).finished));

        // A record that can't be read stops the batch, but the earlier durable
        // change is still absorbed and the existing partial-error toast shown.
        let blocked = store.root().join("books").join(format!("{}.json", ids[1]));
        std::fs::remove_file(&blocked).unwrap();
        std::fs::create_dir(&blocked).unwrap();
        books.mark_books("Nested", &ids, true);
        wait_marking(&mut books, cx);
        let toast = cx.toast.as_ref().map(|t| t.text.as_str()).unwrap();
        assert!(toast.starts_with("Couldn't save book status: "), "{toast}");
        assert!(toast.ends_with(". 1 book marked."), "{toast}");
        assert!(store.book(&ids[0]).finished && books.is_finished(&ids[0]));
        assert!(ids[2..].iter().all(|id| !store.book(id).finished));
        assert!(!books.is_finished(&ids[1]), "the failed record keeps its last UI state");
    });
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn folder_mark_all_picks_the_store_folders_books_by_the_tree() -> anyhow::Result<()> {
    let (store, root) = store_books_fixture("mark-store")?;
    let _kobo = crate::platform::storage::override_store_books("/store");
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let books = browsing_books(&t, screen, Rc::new(Worker::stub()), store);
    let mut ids = books.folder_book_ids("/books".as_ref());
    ids.sort_by_key(|id| id.parse::<usize>().unwrap());
    assert_eq!(
        ids,
        (0..22).map(|i| i.to_string()).collect::<Vec<_>>(),
        "the root's counts include the store folder's books"
    );
    assert_eq!(books.folder_book_ids("/store".as_ref()), ["20", "21"]);
    assert_eq!(books.folder_book_ids("/books/Fiction".as_ref()).len(), 10, "an ordinary folder stays prefix-only");
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn the_store_folder_shows_its_name_and_blocks_folder_actions() -> anyhow::Result<()> {
    let (store, root) = store_books_fixture("store-folder")?;
    let _kobo = crate::platform::storage::override_store_books("/store");
    // Fiction's books hide, so the store folder leads the grid: `page_start`
    // names a page's first item only.
    let mut index = store.library();
    index.books.retain(|b| !b.path.starts_with("/books/Fiction"));
    store.save_library(&index)?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books = browsing_books(&t, screen, Rc::new(Worker::stub()), store);
    let store_folder = PathBuf::from("/store");
    with_cx(&t, screen, |cx| {
        books.navigate(Some("/books".into()), cx);
        assert_eq!(books.folders.first(), Some(&store_folder));
        // Every render site takes its name from one helper: the tile, the
        // top bar, the jump sheet, the details sheet and the mark prompt.
        assert_eq!(folder_name(&store_folder, cx.l10n), "Store books");
        assert_eq!(books.page_start(0), "Store books");
        books.folder_details(&store_folder, &t);
        let details = books.details().unwrap().content.clone();
        assert!(details.starts_with("Store books"), "{details}");
        assert!(!details.contains("kepub") && !details.contains(".kobo"), "the real path stays hidden: {details}");
        books.overlay = None;
        books.ask_mark_folder(store_folder.clone(), true, cx);
        assert!(books.confirm().unwrap().message.contains("Store books"));
        books.overlay = None;

        // The folder menu's Select, Move, New folder, Rename and Delete are
        // disabled, exactly like a library root's.
        assert!(books.folder_protected(&store_folder) && !books.folder_creatable(&store_folder));
        books.open_folder_menu(store_folder.clone(), Point::new(200, 600), &t);
        let labels: Vec<String> = books.menu().unwrap().items.iter().map(|(_, l)| l.clone()).collect();
        let rects = books.menu().unwrap().item_rects(&t);
        for (i, label) in labels.iter().enumerate().skip(4) {
            tap(&mut books, rects[i].center(), cx);
            assert!(books.menu().is_some(), "tapping disabled {label} keeps the menu open");
        }
        assert!(
            books.selection.is_none() && !books.carrying() && books.name_sheet().is_none() && books.confirm().is_none()
        );
        books.overlay = None;
        books.start_selection(Target::Folder(store_folder.clone()), cx);
        books.start_move(vec![Target::Folder(store_folder.clone())], cx);
        assert!(books.selection.is_none() && !books.carrying(), "the folder cannot be selected or moved");

        // Bulk selection leaves the store folder out: a tap cannot tick it
        // and Select all skips it.
        books.start_selection(Target::Book("0".into()), cx);
        books.toggle_selection(0);
        assert!(!books.selection.as_ref().unwrap().items.contains(&Target::Folder(store_folder.clone())));
        let all = books.selection.as_ref().unwrap().all.rect().center();
        tap(&mut books, all, cx);
        assert!(!books.selection.as_ref().unwrap().items.contains(&Target::Folder(store_folder.clone())));
        books.end_selection(cx);

        // Paste is refused in the store folder, and no New folder is offered.
        books.start_move(vec![Target::Book("0".into())], cx);
        books.navigate(Some(store_folder.clone()), cx);
        assert_eq!(books.paste_reason().as_deref(), Some("Choose a different folder"));
        assert_eq!(books.library_subtitle(), "Choose a different folder");
        assert!(!books.show_new_folder() && !books.new_folder.enabled);
        // An ordinary folder still takes the same book.
        books.navigate(Some("/books/Fiction".into()), cx);
        assert!(books.paste_reason().is_none());
        books.end_selection(cx);

        // The "Folder path" sheet shows the name too, not .kobo/kepub.
        books.navigate(Some(store_folder.clone()), cx);
        let p = books.path_rect.center();
        tap(&mut books, p, cx);
        assert_eq!(books.details().unwrap().content, "Store books");
        books.overlay = None;
    });
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn pinning_books_respects_limit_and_status_rules() -> anyhow::Result<()> {
    let (store, root) = collection_fixture("pinning")?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books = browsing_books(&t, screen, Rc::new(Worker::stub()), store.clone());
    books.navigation.folder = Some("/books/Fiction/Nested".into());
    books.refresh(&t);
    with_cx(&t, screen, |cx| {
        // Pin four books from Library (including an unopened one).
        for id in ["0", "1", "2", "3"] {
            books.set_pinned(id, true, cx);
            assert!(store.book(id).pinned(), "book {id} should be pinned");
        }
        assert_eq!(books.pinned_count(), 4);
        // A fifth pin is rejected.
        books.set_pinned("4", true, cx);
        assert!(!store.book("4").pinned(), "5th pin must be blocked by the cap");
        // Marking finished keeps the pin.
        books.mark_book("1", true, cx);
        assert!(store.book("1").finished && store.book("1").pinned());
        // Marking did-not-finish clears the pin and frees a slot.
        books.mark_did_not_finish("2", cx);
        assert!(store.book("2").did_not_finish && store.book("2").pinned_at == 0);
        assert_eq!(books.pinned_count(), 3);
        // A did-not-finish book isn't offered a pin, and pinning it changes nothing.
        books.open_menu("2".into(), Point::new(600, 600), &t);
        assert!(!books.menu().unwrap().items.iter().any(|(_, l)| l.contains("Pin")));
        books.overlay = None;
        books.set_pinned("2", true, cx);
        assert!(store.book("2").did_not_finish && store.book("2").pinned_at == 0);
        books.set_pinned("4", true, cx);
        assert!(store.book("4").pinned());
        // Remove from Home clears the pin.
        books.hide_from_continue("3", cx);
        assert!(store.book("3").hidden_from_continue && store.book("3").pinned_at == 0);
        // Unpinning clears the pin and updates the menu label.
        books.open_menu("0".into(), Point::new(600, 600), &t);
        assert!(books.menu().unwrap().items.iter().any(|(_, l)| l == "Unpin from Home"));
        books.overlay = None;
        books.set_pinned("0", false, cx);
        assert!(!store.book("0").pinned());
        books.open_menu("0".into(), Point::new(600, 600), &t);
        assert!(books.menu().unwrap().items.iter().any(|(_, l)| l == "Pin to Home"));
        books.overlay = None;
        // With Recent books off a pin would show nowhere, so none is offered.
        books.home_recent_books = false;
        books.open_menu("0".into(), Point::new(600, 600), &t);
        assert!(!books.menu().unwrap().items.iter().any(|(_, l)| l == "Pin to Home"));
    });
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}
