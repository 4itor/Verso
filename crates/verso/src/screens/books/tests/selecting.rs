//! Multi-select: selection across pages, ticks, ending rules and batch
//! delete.

use super::*;

#[test]
fn selection_across_pages_and_ending_rules() -> anyhow::Result<()> {
    let (store, root) = collection_fixture("selection")?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books = browsing_books(&t, screen, Rc::new(Worker::stub()), store);
    with_cx(&t, screen, |cx| {
        books.navigate(Some("/books/Fiction/Nested".into()), cx);
        let first = Target::Book(books.books[0].id.clone());
        books.open_menu(books.books[0].id.clone(), Point::new(190, 650), &t);
        let menu = &books.menu().unwrap();
        let row = menu.items.iter().position(|(_, label)| label == "Select").unwrap();
        let p = Point::new(menu.rect().center().x, menu.rect().y + t.mm(1.0) + row as i32 * t.row + t.row / 2);
        tap(&mut books, p, cx);
        assert!(books.selection.as_ref().unwrap().items.contains(&first));
        let all = books.selection.as_ref().unwrap().all.rect().center();
        tap(&mut books, all, cx);
        assert_eq!(books.selection.as_ref().unwrap().items.len(), 20);
        books.go_to_page(1, cx);
        assert_eq!(books.selection.as_ref().unwrap().items.len(), 20);
        let p = books.grid.cells()[0].1.center();
        tap(&mut books, p, cx);
        assert_eq!(books.selection.as_ref().unwrap().items.len(), 19);
        books.on_gesture(Gesture::Down(p), cx);
        books.on_gesture(Gesture::LongPress(p), cx);
        books.on_gesture(Gesture::End(p), cx);
        assert!(books.menu().is_none() && books.reader.is_none());
        assert_eq!(books.selection.as_ref().unwrap().items.len(), 19);
        books.navigate(None, cx);
        assert!(books.selection.is_none());
        books.start_selection(Target::Folder("/books".into()), cx);
        assert!(books.selection.is_none(), "library roots cannot be selected");
        books.navigate(Some("/books".into()), cx);
        books.start_selection(Target::Book("20".into()), cx);
        let p = books.back.rect().center();
        tap(&mut books, p, cx);
        assert!(books.selection.is_none());
        assert_eq!(books.navigation.folder, Some("/books".into()), "Back cancels before navigating");
        books.start_selection(Target::Book("20".into()), cx);
        books.navigate(Some("/books/Fiction/Nested".into()), cx);
        assert!(books.selection.is_none());
        books.start_selection(Target::Book("0".into()), cx);
        books.toggle_search(cx);
        assert!(books.selection.is_none());
        books.on_text_input(&TextInput::Submit, cx);
        books.start_selection(Target::Book("0".into()), cx);
        books.edit_search(&TextInput::Insert("Title".into()), cx);
        assert!(books.selection.is_none(), "query changes end selection");
        books.start_selection(Target::Book("0".into()), cx);
        let p = books.search.as_ref().unwrap().current.rect().center();
        tap(&mut books, p, cx);
        assert!(books.selection.is_none(), "scope changes end selection");
        books.start_selection(Target::Book("0".into()), cx);
        let all = books.selection.as_ref().unwrap().all.rect().center();
        tap(&mut books, all, cx);
        assert_eq!(books.selection.as_ref().unwrap().items.len(), 20, "Select all uses the whole scoped result");
        books.toggle_search(cx);
        books.start_selection(Target::Book("0".into()), cx);
        let p = books.selection.as_ref().unwrap().cancel.rect().center();
        tap(&mut books, p, cx);
        assert!(books.selection.is_none());
        books.home_active = true;
        books.refresh(&t);
        books.start_selection(Target::Book("0".into()), cx);
        assert!(books.selection.is_none(), "Home has no selection");
        // A folder holding a library folder can be neither deleted nor
        // moved, so it is never selectable, by menu, tap or Select all.
        books.home_active = false;
        books.navigate(Some("/books/Fiction".into()), cx);
        let nested = PathBuf::from("/books/Fiction/Nested");
        assert!(books.folders.contains(&nested));
        books.roots.push(nested.join("Deep"));
        books.open_folder_menu(nested.clone(), Point::new(190, 650), &t);
        let menu = &books.menu().unwrap();
        let row = menu.items.iter().position(|(_, label)| label == "Select").unwrap();
        let p = Point::new(menu.rect().center().x, menu.rect().y + t.mm(1.0) + row as i32 * t.row + t.row / 2);
        tap(&mut books, p, cx);
        assert!(books.menu().is_some() && books.selection.is_none(), "Select is disabled");
        books.overlay = None;
        books.start_selection(Target::Folder(nested.clone()), cx);
        assert!(books.selection.is_none());
        books.roots.pop();
    });
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn scans_end_selection_only_when_they_move_the_folder() -> anyhow::Result<()> {
    let (store, root) = collection_fixture("selection-scan")?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books = browsing_books(&t, screen, Rc::new(Worker::stub()), store.clone());
    with_cx(&t, screen, |cx| {
        books.navigate(Some("/books/Fiction/Nested".into()), cx);
        books.start_selection(Target::Book("0".into()), cx);
        books.toggle_selection(1);
        assert_eq!(books.selection.as_ref().unwrap().items.len(), 2);
        // A scan that drops one selected book keeps the rest selected.
        let mut index = store.library();
        index.books.retain(|b| b.id != "0");
        books.pending = Some(Snapshot { index: Arc::new(index.clone()), ..Default::default() });
        books.apply_pending(cx);
        assert_eq!(books.navigation.folder, Some("/books/Fiction/Nested".into()));
        assert_eq!(books.selection.as_ref().unwrap().items.len(), 1);
        // A scan that removes the folder moves to the nearest shown ancestor
        // (the emptied Fiction root is hidden too) and ends selection.
        index.books.retain(|b| !b.path.starts_with("/books/Fiction/Nested"));
        books.pending = Some(Snapshot { index: Arc::new(index), ..Default::default() });
        books.apply_pending(cx);
        assert_eq!(books.navigation.folder, Some("/books".into()));
        assert!(books.selection.is_none());
    });
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn selection_ticks_refresh_in_grayscale_without_covering_the_cover() -> anyhow::Result<()> {
    let (store, root) = collection_fixture("selection-hints")?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books = browsing_books(&t, screen, Rc::new(Worker::stub()), store);
    let (mut canvas, mut text, mut icons) = renderers(1272, 1696);
    books.navigation.folder = Some("/books/Fiction/Nested".into());
    books.refresh(&t);
    let cell0 = books.grid.cells()[0].1;
    let cell1 = books.grid.cells()[1].1;
    let cover0 = books.cover_rect(cell0, &t);
    let cover1 = books.cover_rect(cell1, &t);
    let badge0 = selection::badge_rect(cover0, &t);
    let badge1 = selection::badge_rect(cover1, &t);
    assert_eq!((badge0.w, badge0.h), (52, 52), "52 × 52 px circular badge at 300 dpi");
    assert_eq!((badge0.x - cover0.x, badge0.y - cover0.y), (12, 12), "12 px inset from cover top-left");
    let mut draw = |books: &mut Books| {
        let mut hints = Vec::new();
        canvas.fill(PAPER);
        books.draw(&mut DrawCx::english(&mut canvas, &mut text, &mut icons, &t, &mut hints));
        let mode = |p: Point| hints.iter().filter(|h| h.rect.contains(p)).map(|h| h.mode).max();
        (mode(cover0.center()), mode(badge0.center()))
    };
    assert_eq!(draw(&mut books).0, Some(RefreshMode::Ui));
    with_cx(&t, screen, |cx| books.start_selection(Target::Book(books.books[0].id.clone()), cx));
    // Neither a cover that loads while selecting nor the badge hints a mode:
    // a Fast badge would stay black and white for the whole selection.
    assert_eq!(draw(&mut books), (None, None));
    let px = |x: i32, y: i32| canvas.gray_data()[y as usize * 1272 + x as usize];
    // Selected badge: solid INK_FILL circle with white checkmark inside.
    assert_eq!(px(badge0.x + 12, badge0.y + 12), INK_FILL, "selected badge fills solid INK");
    let check_white = (badge0.y + 10..badge0.bottom() - 10)
        .flat_map(|y| (badge0.x + 10..badge0.right() - 10).map(move |x| px(x, y)))
        .any(|g| g > 200);
    assert!(check_white, "selected badge draws a white checkmark");
    // Unselected badge: white interior with 4 px INK ring.
    assert_eq!(px(badge1.center().x, badge1.center().y), PAPER, "unselected badge has white interior");
    assert_eq!(px(badge1.center().x, badge1.y + 2), INK, "unselected badge has 4 px INK border");
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn multi_select_hides_new_folder_and_keeps_header_and_pager() -> anyhow::Result<()> {
    let (store, root) = collection_fixture("multi-select-header")?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books = browsing_books(&t, screen, Rc::new(Worker::stub()), store);
    books.scanning = false;
    with_cx(&t, screen, |cx| {
        books.navigate(Some("/books/Fiction/Nested".into()), cx);
        assert!(books.show_new_folder() && books.pager.visible());
        let normal_path = books.path_rect;
        let new_folder_pt = books.new_folder.rect().center();
        let home_pt = books.home_action.rect().center();

        // Entering multi-select hides New folder and expands the folder title slot.
        books.start_selection(Target::Book(books.books[0].id.clone()), cx);
        assert!(!books.show_new_folder());
        assert!(books.path_rect.w > normal_path.w, "hiding New folder expands title width");
        assert!(books.path_rect.right() <= books.pager.rect().x);
        assert_eq!(books.library_subtitle(), "20 books");

        // Tapping where New folder used to be does not open NameSheet.
        tap(&mut books, new_folder_pt, cx);
        assert!(books.name_sheet().is_none());

        // Tapping the top-left Home icon position does not leave Library while selecting.
        tap(&mut books, home_pt, cx);
        assert!(!books.is_home() && books.selection.is_some());

        // Compact pager stays active for cross-page selection.
        let next = books.pager.rect().split_right(t.target).0.center();
        tap(&mut books, next, cx);
        assert_eq!(books.pager.page, 1);
        let p = books.grid.cells()[0].1.center();
        tap(&mut books, p, cx);
        assert_eq!(books.selection.as_ref().unwrap().items.len(), 2);

        // Back arrow cancels multi-select first without leaving the folder, restoring New folder.
        let back = books.back.rect().center();
        tap(&mut books, back, cx);
        assert!(books.selection.is_none());
        assert_eq!(books.navigation.folder, Some("/books/Fiction/Nested".into()));
        assert!(books.show_new_folder());
        assert_eq!(books.path_rect, normal_path);
    });
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn mixed_selection_delete_confirms_once_and_batches_updates() -> anyhow::Result<()> {
    let (store, root) = collection_fixture("selection-delete")?;
    let library = root.join("Library");
    let folder = library.join("Folder");
    std::fs::create_dir_all(folder.join("Empty"))?;
    std::fs::write(folder.join("nested.epub"), b"book")?;
    std::fs::write(folder.join("notes.docx"), b"other")?;
    std::fs::write(library.join("loose.epub"), b"book")?;
    let mut nested = book(0);
    nested.path = folder.join("nested.epub");
    let mut loose = book(1);
    loose.path = library.join("loose.epub");
    store.save_library(&LibraryIndex {
        books: vec![nested, loose],
        empty_folders: vec![folder.join("Empty")],
        ..Default::default()
    })?;
    let mut settings = store.settings();
    settings.library_folders = Some(vec![library.clone()]);
    store.save_settings(&settings)?;
    for id in ["0", "1"] {
        store.save_book(id, &BookState { progress: 3500, ..Default::default() })?;
    }
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books = browsing_books_live(&t, screen, Rc::new(Worker::stub()), store.clone());
    wait_while(&mut books, &t, screen, |b| b.scanning || b.working);
    with_cx(&t, screen, |cx| {
        books.navigate(Some(library.clone()), cx);
        books.start_selection(Target::Folder(folder.clone()), cx);
        let all = books.selection.as_ref().unwrap().all.rect().center();
        tap(&mut books, all, cx);
        let delete = books.selection.as_ref().unwrap().delete.rect().center();
        tap(&mut books, delete, cx);
        assert!(books.confirm().unwrap().working && folder.exists());
        books.run_pending_work(cx);
        assert!(!books.has_pending_work() && folder.exists(), "counting does not delete or redispatch");
        wait_deleting(&mut books, cx);
        let confirm = books.confirm().unwrap();
        assert_eq!(
            confirm.message,
            "The selection and everything in its folders will be removed from this device: \
                 2 books and their reading progress, 2 folders, 1 other file."
        );
        let cancel = confirm.cancel.rect().center();
        tap(&mut books, cancel, cx);
        assert!(folder.exists() && books.selection.is_some());
        tap(&mut books, delete, cx);
        books.run_pending_work(cx);
        wait_deleting(&mut books, cx);
        let delete = books.confirm().unwrap().delete.rect().center();
        tap(&mut books, delete, cx);
        // The sheet shows progress first; deleting waits for that frame.
        let confirm = books.confirm().unwrap();
        assert!(confirm.working && confirm.message == "Deleting 2 items…");
        assert!(books.has_pending_work() && folder.exists());
        let cancel = confirm.cancel.rect().center();
        tap(&mut books, cancel, cx);
        assert!(books.confirm().is_some(), "the sheet ignores touches while deleting");
        books.run_pending_work(cx);
        // The worker may already be deleting, so the folder can be gone here.
        assert!(!books.has_pending_work() && books.pending_deletes.len() == 1, "a confirmed delete dispatches once");
        assert!(books.confirm().is_some_and(|c| c.working), "progress sheet stays open while deleting");
        tap(&mut books, cancel, cx);
        assert!(books.confirm().is_some(), "the sheet keeps ignoring touches while deleting");
        wait_deleting(&mut books, cx);
        assert!(books.selection.is_none() && books.confirm().is_none());
        assert!(!folder.exists() && !library.join("loose.epub").exists());
        assert!(books.index.books.is_empty());
        assert_eq!(store.book("0").progress, 0);
        assert_eq!(store.book("1").progress, 0);
        assert!(books.index.empty_folders.contains(&library));
        let stale = store.library();
        books.pending = Some(Snapshot { index: Arc::new(stale), ..Default::default() });
        books.apply_pending(cx);
        assert!(books.index.books.is_empty(), "older snapshots cannot restore a batch delete");
        let blocked = library.join("blocked.epub");
        std::fs::create_dir(&blocked).unwrap();
        let mut survivor = book(2);
        survivor.path = blocked;
        let mut index = (*books.index).clone();
        index.books.push(survivor);
        books.index = Arc::new(index);
        books.collections = Arc::new(Collections::from_index(&books.index, &books.roots));
        books.refresh(&t);
        books.start_selection(Target::Book("2".into()), cx);
        books.delete_selection(vec![Target::Book("2".into())], cx);
        wait_deleting(&mut books, cx);
        assert!(books.details().unwrap().content.starts_with("Deleted 0 of 1:"));
        assert!(books.index.books.iter().any(|b| b.id == "2"));
    });
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}
