//! Cover loading and decoding, folder previews, and the off-thread warm-up
//! of the remembered library page.

use super::*;

#[test]
fn covers_use_tile_or_small_thumbnails_and_fall_back_to_the_full_one() -> anyhow::Result<()> {
    let (store, root) = collection_fixture("small-covers")?;
    let mut book = store.library().books[0].clone();
    book.cover = Cover::Ready("k".into());
    std::fs::create_dir_all(store.cover_path("k").parent().unwrap())?;
    image::GrayImage::from_pixel(288, 432, image::Luma([136]))
        .save(crate::library::covers::in_shard(store.cover_path("k")))?;
    let t = Theme::for_dpi(300);
    let (mut canvas, mut text, mut icons) = renderers(400, 400);
    let mut cache = Thumbnails::default();
    let (small, large) = (Rect::new(0, 0, 100, 150), Rect::new(0, 0, 200, 300));
    let mut draw = |rect: Rect, cache: &mut Thumbnails| {
        cache.clear();
        draw_cover(
            &mut DrawCx::english(&mut canvas, &mut text, &mut icons, &t, &mut Vec::new()),
            &book,
            rect,
            &store,
            cache,
            None,
        );
        cache.images.get(&("k".to_owned(), rect.w, rect.h, Fit::Cover)).map(|e| e.cover.sample_pixel(50, 50))
    };
    // Until the worker backfills it, a small slot resizes the full thumbnail.
    assert_eq!(draw(small, &mut cache), Some(136));
    image::GrayImage::from_pixel(144, 216, image::Luma([34]))
        .save(crate::library::covers::in_shard(store.small_cover_path("k")))?;
    assert_eq!(draw(small, &mut cache), Some(34));
    assert_eq!(draw(large, &mut cache), Some(136), "larger slots keep the full thumbnail");
    // Once the worker has made a thumbnail of the slot's size, it is used as it is.
    assert_eq!(cache.take_new_sizes(), [(200, 300)], "only sizes above the small one get tiles");
    image::GrayImage::from_pixel(200, 300, image::Luma([85]))
        .save(crate::library::covers::in_shard(store.tile_cover_path("k", 200, 300)))?;
    assert_eq!(draw(large, &mut cache), Some(85));
    assert!(cache.take_new_sizes().is_empty(), "each size is sent to the worker once");
    // A broken small file shows the title cover and asks for one repair.
    std::fs::write(crate::library::covers::in_shard(store.small_cover_path("k")), b"corrupt")?;
    assert_eq!(draw(small, &mut cache), None);
    assert_eq!(cache.requests, vec![book.id.clone()]);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn folder_previews_pick_visible_folders_only_and_follow_a_book_just_read() -> anyhow::Result<()> {
    let (store, root) = collection_fixture("previews")?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books =
        Books::with_library(&t, screen, Rc::new(Worker::stub()), store.clone(), Some(LibraryWorker::stub()));
    assert!(!books.previews.has_order(), "or starts clean");
    books.states.clear();
    books.home_active = false;
    books.navigation.folder = None;
    books.refresh(&t);
    let picked = |books: &Books, folder: &str| {
        books
            .previews
            .get(std::path::Path::new(folder))
            .map(|picks| picks.iter().map(|&i| books.index.books[i].id.clone()).collect::<Vec<_>>())
    };
    // Loose books before nested ones; pending covers count as art.
    assert_eq!(picked(&books, "/books").unwrap(), ["20", "0", "1", "10"]);
    assert_eq!(picked(&books, "/other/books").unwrap(), ["21"]);
    assert!(picked(&books, "/books/Fiction").is_none(), "only visible folders are picked");
    assert!(books.states.is_empty(), "previews read no reading states");
    with_cx(&t, screen, |cx| {
        books.navigate(Some("/books/Fiction/Nested".into()), cx);
        books.open("5".into(), cx);
        assert!(books.reader.is_some());
        let state =
            BookState { position: crate::document::Position("a".into()), last_opened: 50, ..Default::default() };
        store.save_book("5", &state).unwrap();
        books.returned(cx);
        assert!(!books.previews.has_order(), "the order is read again when next needed");
        books.navigate(None, cx);
    });
    assert_eq!(picked(&books, "/books").unwrap(), ["5", "20", "0", "1"]);
    assert!(books.previews.leads("5"));
    // A new index clears the picks; the visible ones are picked again.
    let index = (*books.index).clone();
    books.pending = Some(Snapshot { index: Arc::new(index), ..Default::default() });
    with_cx(&t, screen, |cx| assert!(books.apply_pending(cx)));
    assert_eq!(picked(&books, "/books").unwrap(), ["5", "20", "0", "1"]);
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn decoded_covers_keep_nearby_pages_within_their_budget() -> anyhow::Result<()> {
    let (store, root) = collection_fixture("covers")?;
    let mut index = store.library();
    std::fs::create_dir_all(store.cover_path("0").parent().unwrap())?;
    for b in &mut index.books {
        image::GrayImage::from_pixel(288, 432, image::Luma([136]))
            .save(crate::library::covers::in_shard(store.cover_path(&b.id)))?;
        b.cover = Cover::Ready(b.id.clone());
    }
    store.save_library(&index)?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books = browsing_books(&t, screen, Rc::new(Worker::stub()), store.clone());
    books.navigation.folder = Some("/books/Fiction/Nested".into());
    let (mut canvas, mut text, mut icons) = renderers(1272, 1696);
    let mut seen = HashSet::new();
    for page in 0..2 {
        books.pager.page = page;
        books.refresh(&t);
        books.draw(&mut DrawCx::english(&mut canvas, &mut text, &mut icons, &t, &mut Vec::new()));
        seen.extend(books.grid.cells().iter().map(|(i, _)| books.grid_book(*i).unwrap().id.clone()));
        let cached: HashSet<_> = books.thumbnails.images.keys().map(|(key, ..)| key.clone()).collect();
        assert_eq!(cached, seen, "earlier pages stay decoded");
    }
    // Every cover on a page has one size, so one tile thumbnail serves it.
    let sizes: HashSet<_> = books.thumbnails.images.keys().map(|(_, w, h, _)| (*w, *h)).collect();
    assert_eq!(sizes.len(), 1);
    // Going back a page decodes nothing, even with the files gone.
    let covers = store.covers_dir();
    let moved = root.join("covers-away");
    std::fs::rename(&covers, &moved)?;
    with_cx(&t, screen, |cx| books.go_to_page(0, cx));
    books.draw(&mut DrawCx::english(&mut canvas, &mut text, &mut icons, &t, &mut Vec::new()));
    assert!(books.thumbnails.failed.is_empty());
    std::fs::rename(&moved, &covers)?;
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn home_prepares_the_remembered_library_page_and_stays_as_it_was() -> anyhow::Result<()> {
    let (store, root) = warm_fixture("home", 0)?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    store.save_navigation(&Navigation { folder: Some("/books/F0".into()), ..Default::default() })?;
    let mut books = Books::with_store(&t, screen, Rc::new(Worker::stub()), store.clone());
    books.thumbnails = Thumbnails::prefetching(store.clone());
    assert!(books.is_home());
    books.refresh(&t);
    let (mut canvas, mut text, mut icons) = renderers(1272, 1696);
    let mut draw = |books: &mut Books| {
        let mut hints = Vec::new();
        canvas.fill(255);
        books.draw(&mut DrawCx::english(&mut canvas, &mut text, &mut icons, &t, &mut hints));
        canvas.gray_data().to_vec()
    };
    // Not before the worker's index is in, the scan is done and Home was
    // left alone for a moment.
    assert!(books.warm_at().is_none());
    wait_while(&mut books, &t, screen, |b| b.scanning || b.pending.is_none());
    books.scanning = true;
    assert!(books.warm_at().is_none());
    books.scanning = false;
    let home = draw(&mut books);
    assert!(books.warm_at().is_some_and(|at| at >= books.last_input + WARM_IDLE));
    books.warm_library(&t);
    let warm = wait_warm(&mut books);
    let covers = books.apply_warm(warm, &t);
    assert!(covers > 0);
    assert!(books.warm_at().is_none(), "once per visit to Home");
    assert!(books.is_home() && !books.browsing_ready && books.books.len() <= library::home::SHELF);
    let after = draw(&mut books);
    let changed: Vec<_> = (0..home.len()).filter(|&i| home[i] != after[i]).collect();
    let rows = changed.first().zip(changed.last()).map(|(a, b)| (a / 1272, b / 1272));
    assert!(changed.is_empty(), "Home looks the same; rows {rows:?} changed");
    books.thumbnails.wait_prefetch();
    let shelf = books.home_covers(&t).len();
    assert_eq!(books.thumbnails.images.len(), shelf + covers, "Home and the first page of the remembered folder");
    // The first visit draws from memory: with the files gone, nothing fails.
    let covers = store.covers_dir();
    std::fs::rename(&covers, root.join("covers-away"))?;
    let card = books.home_view.library_card.center();
    with_cx(&t, screen, |cx| tap(&mut books, card, cx));
    assert_eq!(books.navigation.folder, Some("/books/F0".into()));
    draw(&mut books);
    assert!(books.thumbnails.failed.is_empty());
    // Back from a book, Home prepares it again.
    books.warm_due = false;
    with_cx(&t, screen, |cx| books.returned(cx));
    assert!(books.warm_due);
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn off_thread_warm_matches_refresh_covers_and_protects_newer_states() -> anyhow::Result<()> {
    // 36 + 40 books exercises the sparse listed-states path (> LISTED_STATES),
    // with one saved record so we verify only saved records stay in memory.
    let (store, root) = warm_fixture("match", 40)?;
    store.save_book(
        "0",
        &BookState {
            position: crate::document::Position("old".into()),
            progress: 1200,
            last_opened: 50,
            ..Default::default()
        },
    )?;
    for (w, h, dpi) in [(1272, 1696, 300), (1696, 1272, 300), (600, 800, 167)] {
        let t = Theme::for_dpi(dpi);
        let screen = Rect::new(0, 0, w, h);
        for (folder, page, preview) in [
            (None, 0, FolderPreview::Stack),
            (Some(PathBuf::from("/books")), 0, FolderPreview::Stack),
            (Some(PathBuf::from("/books")), 0, FolderPreview::Latest),
            (Some(PathBuf::from("/books")), 0, FolderPreview::Icon),
            (Some(PathBuf::from("/books/F0")), 0, FolderPreview::Stack),
            (Some(PathBuf::from("/books/F0")), 2, FolderPreview::Stack),
        ] {
            let mut nav = Navigation { folder: folder.clone(), ..Default::default() };
            nav.set_page(page);
            store.save_navigation(&nav)?;
            let mut settings = store.settings();
            settings.folder_preview = preview;
            store.save_settings(&settings)?;
            let mut books = Books::with_store(&t, screen, Rc::new(Worker::stub()), store.clone());
            wait_while(&mut books, &t, screen, |b| b.scanning || b.pending.is_none());
            books.warm_library(&t);
            let warm = wait_warm(&mut books);
            let warm_specs = books.warm_covers(&warm, &t);
            books.apply_warm(warm, &t);
            if folder.as_deref() == Some(std::path::Path::new("/books/F0")) {
                assert!(books.states_loaded, "listed states marked complete");
                assert_eq!(books.states.len(), 1, "unread books take no map space");
            }
            if preview != FolderPreview::Icon || folder.as_deref() == Some(std::path::Path::new("/books/F0")) {
                assert!(!warm_specs.is_empty(), "{w}x{h} {folder:?} {preview:?}");
            }
            // Compare directly against full synchronous browsing layout.
            books.home_active = false;
            books.prepare_browsing();
            books.pager.page = books.navigation.page();
            books.refresh(&t);
            let expected = books.page_covers(&t, [books.grid.page]);
            assert_eq!(warm_specs, expected, "{w}x{h} {folder:?} {preview:?}");
        }
    }
    // Newer UI writes and deletes must never be overwritten by an in-flight warm-up.
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    store.save_navigation(&Navigation { folder: Some("/books/F0".into()), ..Default::default() })?;
    let mut books = Books::with_store(&t, screen, Rc::new(Worker::stub()), store.clone());
    books.warm_library(&t);
    let warm = wait_warm(&mut books);
    // Simulate a newer state written on the UI thread (book 0) and a deletion (book 1).
    books.set_book_state(
        "0".into(),
        BookState {
            position: crate::document::Position("newer".into()),
            progress: 8900,
            last_opened: 999,
            ..Default::default()
        },
    );
    books.remove_book_state("1");
    let mut warm_with_deleted = warm;
    if let Some(states) = &mut warm_with_deleted.states {
        states.insert("1".into(), BookState { progress: 500, ..Default::default() });
    }
    books.apply_warm(warm_with_deleted, &t);
    assert_eq!(books.states["0"].progress, 8900, "newer UI state kept");
    assert!(!books.states.contains_key("1"), "deleted book state not resurrected");
    // Opening a book bumps warm_seq and cancels prefetching stale results.
    books.warm_library(&t);
    let stale = wait_warm(&mut books);
    books.warm_seq = books.warm_seq.wrapping_add(1);
    assert_eq!(books.apply_warm(stale, &t), 0);
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn folder_previews_decode_one_page_per_mode_and_icon_decodes_nothing() -> anyhow::Result<()> {
    let (store, root) = preview_fixture("modes")?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books = browsing_books(&t, screen, Rc::new(Worker::stub()), store.clone());
    // Covers is disabled in Settings but kept working; set it directly.
    books.folder_preview = FolderPreview::Covers;
    books.navigation.folder = Some("/books".into());
    books.refresh(&t);
    assert_eq!((books.folders.len(), books.grid.cells().len()), (13, 12));
    let (mut canvas, mut text, mut icons) = renderers(1272, 1696);
    let mut draw = |books: &mut Books| {
        let mut hints = Vec::new();
        books.draw(&mut DrawCx::english(&mut canvas, &mut text, &mut icons, &t, &mut hints));
        hints.iter().filter(|h| h.mode == RefreshMode::Ui).count()
    };
    // Pixel values tell the small file (51) from the full one (136).
    let decoded = |books: &Books, behind: bool| {
        books
            .thumbnails
            .images
            .iter()
            .filter(|((_, _, _, f), _)| matches!(f, Fit::Behind(_)) == behind)
            .map(|(_, e)| e.cover.sample_pixel(5, 5))
            .collect::<Vec<_>>()
    };
    assert_eq!(draw(&mut books), 12, "each preview tile is a grayscale area");
    assert_eq!(books.thumbnails.images.len(), 48, "four previews for each of twelve tiles");
    assert!(books.thumbnails.bytes() <= Thumbnails::MAX_BYTES);
    assert!(decoded(&books, false).iter().all(|&v| v == 51), "mosaic slots decode small files");
    // Drawing again decodes nothing new, even with the files gone.
    let covers = store.covers_dir();
    let moved = root.join("covers-away");
    std::fs::rename(&covers, &moved)?;
    draw(&mut books);
    assert_eq!(books.thumbnails.images.len(), 48);
    assert!(books.thumbnails.failed.is_empty());
    std::fs::rename(&moved, &covers)?;
    // The thirteenth folder has no art: its tile shows the books' title
    // cards, decoding nothing.
    with_cx(&t, screen, |cx| books.go_to_page(1, cx));
    assert_eq!(draw(&mut books), 1);
    assert_eq!(books.thumbnails.images.len(), 48, "the previous page stays decoded");
    with_cx(&t, screen, |cx| books.go_to_page(0, cx));
    let set_mode = |books: &mut Books, mode| {
        let mut settings = store.settings();
        settings.folder_preview = mode;
        store.save_settings(&settings).unwrap();
        with_cx(&t, screen, |cx| books.apply_folder_changes(cx));
        assert_eq!(books.folder_preview, mode);
        assert!(books.thumbnails.images.is_empty(), "a new mode starts from an empty cache");
    };
    set_mode(&mut books, FolderPreview::Stack);
    assert_eq!(draw(&mut books), 12);
    assert_eq!(books.thumbnails.images.len(), 36);
    assert_eq!(decoded(&books, false), [136; 12], "front covers decode the full file");
    assert_eq!(decoded(&books, true), [51; 24], "covers behind decode small files");
    set_mode(&mut books, FolderPreview::Latest);
    assert_eq!(draw(&mut books), 12);
    assert_eq!(books.thumbnails.images.len(), 12);
    // The first pick is the same book in every mode.
    let latest: HashSet<_> = books.thumbnails.images.keys().map(|(key, ..)| key.clone()).collect();
    let first: HashSet<_> =
        books.visible_folders().filter_map(|f| books.preview_books(f).next()).map(|b| b.id.clone()).collect();
    assert_eq!((latest.len(), latest), (12, first));
    set_mode(&mut books, FolderPreview::Icon);
    assert_eq!(draw(&mut books), 0);
    assert!(books.thumbnails.images.is_empty());
    // Icon mode doesn't even read the opened order.
    let mut fresh = browsing_books(&t, screen, Rc::new(Worker::stub()), store.clone());
    fresh.navigation.folder = Some("/books".into());
    fresh.refresh(&t);
    assert!(!fresh.previews.has_order());
    drop((books, fresh));
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn failed_home_cover_shows_title_requests_one_repair_and_retries_after_reply() -> anyhow::Result<()> {
    let (store, root) = collection_fixture("cover-repair")?;
    let mut index = store.library();
    std::fs::create_dir_all(store.cover_path("0").parent().unwrap())?;
    for (i, b) in index.books.iter_mut().take(3).enumerate() {
        image::GrayImage::from_pixel(288, 432, image::Luma([136]))
            .save(crate::library::covers::in_shard(store.cover_path(&b.id)))?;
        b.cover = Cover::Ready(b.id.clone());
        store.save_book(
            &b.id,
            &BookState {
                position: crate::document::Position("anchor".into()),
                last_opened: i as u64 + 1,
                ..Default::default()
            },
        )?;
    }
    store.rebuild_home_summary(&index)?;
    std::fs::write(crate::library::covers::in_shard(store.cover_path("1")), b"corrupt")?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    // The stub: a real worker would treat these covers, of books not on
    // disk, as orphans.
    let mut books =
        Books::with_library(&t, screen, Rc::new(Worker::stub()), store.clone(), Some(LibraryWorker::stub()));
    assert!(books.is_home());
    let (mut canvas, mut text, mut icons) = renderers(1272, 1696);
    let mut draw = |books: &mut Books| {
        books.draw(&mut DrawCx::english(&mut canvas, &mut text, &mut icons, &t, &mut Vec::new()));
    };
    draw(&mut books);
    assert_eq!(books.thumbnails.images.len(), 2, "only Home's visible covers are decoded");
    assert!(books.thumbnails.take_new_sizes().is_empty(), "Home's covers get no tile thumbnails");
    assert!(books.thumbnails.failed.contains(&("1".into(), "1".into())));
    assert!(books.thumbnails.requests.is_empty(), "the repair request is sent after drawing");
    books.thumbnails.failed.insert(("2".into(), "missing".into()));
    draw(&mut books);
    assert!(books.thumbnails.requests.is_empty() && books.thumbnails.failed.len() == 2, "no reload loop");
    image::GrayImage::from_pixel(288, 432, image::Luma([136]))
        .save(crate::library::covers::in_shard(store.cover_path("1")))?;
    books.library.post_repaired(vec!["1".into()]);
    books.neighbours_due = false;
    with_cx(&t, screen, |cx| books.on_background(cx));
    assert!(books.neighbours_due, "repaired neighbours are prefetched again");
    draw(&mut books);
    assert_eq!(books.thumbnails.images.len(), 3);
    assert_eq!(books.thumbnails.failed.len(), 1);
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn home_startup_prefetches_exact_first_draw_covers_and_draw_keeps_queue() -> anyhow::Result<()> {
    for (w, h, dpi) in [(1272, 1696, 300), (1696, 1272, 300), (600, 800, 167)] {
        let root = temp_root(&format!("home-prefetch-{w}x{h}"));
        let _ = std::fs::remove_dir_all(&root);
        let store = Store::at(root.clone());
        std::fs::create_dir_all(store.cover_path("x").parent().unwrap())?;
        let mut index = LibraryIndex::default();
        for i in 0..5 {
            let id = format!("b{i}");
            let mut b = book(i);
            b.id = id.clone();
            b.cover = Cover::Ready(id.clone());
            image::GrayImage::from_pixel(covers::WIDTH, covers::HEIGHT, image::Luma([40 + i as u8 * 20]))
                .save(crate::library::covers::in_shard(store.cover_path(&id)))?;
            store.save_book(
                &id,
                &BookState {
                    position: if i == 0 { crate::document::Position("p1".into()) } else { Default::default() },
                    progress: if i == 0 { 3500 } else { 0 },
                    last_opened: 100 - i as u64,
                    ..Default::default()
                },
            )?;
            index.books.push(b);
        }
        store.rebuild_home_summary(&index)?;
        let t = Theme::for_dpi(dpi);
        let screen = Rect::new(0, 0, w, h);
        let mut books =
            Books::with_library(&t, screen, Rc::new(Worker::stub()), store.clone(), Some(LibraryWorker::stub()));
        books.thumbnails = Thumbnails::prefetching(store.clone());
        let specs = books.home_covers(&t);
        let expected = 1 + books.grid.cells().len();
        assert_eq!(specs.len(), expected, "{w}x{h}: resume + visible recent covers");
        assert!(expected >= 4, "{w}x{h}: resume + recent row");
        books.thumbnails.prefetch(specs.clone());
        books.thumbnails.wait_prefetch();
        assert_eq!(books.thumbnails.images.len(), specs.len());
        // Hide cover files on disk: any size or fit mismatch in draw() fails.
        let cover_dir = store.covers_dir();
        std::fs::remove_dir_all(&cover_dir)?;
        let (mut canvas, mut text, mut icons) = renderers(w, h);
        let mut hints = Vec::new();
        books.draw(&mut DrawCx::english(&mut canvas, &mut text, &mut icons, &t, &mut hints));
        assert!(books.thumbnails.failed.is_empty(), "{w}x{h}: every Home cover must hit prefetch");
        assert!(books.thumbnails.requests.is_empty());
        assert_eq!(books.thumbnails.images.len(), specs.len());
        // Home's draw must not cancel the startup prefetch set.
        assert!(!books.thumbnails.prefetching.is_empty());
        drop(books);
        std::fs::remove_dir_all(root).ok();
    }
    Ok(())
}
