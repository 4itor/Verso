//! Layout fits: grid columns, tiles, the header row and badges across
//! screen sizes.

use super::*;
use crate::screens::books::cover_draw::{cover_title_style, library_grid_dims, library_grid_gaps};

#[test]
fn library_grid_columns_follow_the_screen_size() {
    let cases = [
        ((600, 800, 167), (3, 3)),
        ((800, 600, 167), (6, 2)),
        ((1072, 1448, 300), (3, 3)),
        ((1448, 1072, 300), (6, 2)),
        ((1236, 1648, 300), (4, 3)),
        ((1272, 1696, 300), (4, 3)),
        ((1696, 1272, 300), (6, 2)),
        ((1860, 2480, 300), (6, 4)),
        ((2480, 1860, 300), (8, 3)),
    ];
    for ((w, h, dpi), want) in cases {
        let t = Theme::for_dpi(dpi);
        let screen = Rect::new(0, 0, w, h);
        assert_eq!(library_grid_dims(screen, &t), want, "{w}x{h} @ {dpi}");
        // Covers stay about the Paperwhite's size: never tiny, never huge.
        let grid = Books::browsing_grid_for(screen, 12, LibraryView::Tiles, false, &t);
        let cover = grid_cover_rect(&grid, grid.cells()[0].1, &t);
        let cover_mm = cover.w as f32 * 25.4 / t.dpi;
        assert!((12.0..=26.0).contains(&cover_mm), "{w}x{h}: cover {cover_mm} mm wide");
    }
}

#[test]
fn small_text_covers_shrink_the_title_instead_of_breaking_words() {
    let mut text = crate::gfx::TextRenderer::new();
    let t = Theme::for_dpi(167);
    // A 3 × 3 grid cover on the 6" 167 dpi Basic, inside its insets.
    let width = 76;
    for title in ["Footnotes fixture", "Selection fixture", "Internationalization"] {
        let style = cover_title_style(&mut text, title, width, &t);
        assert!(style.size >= t.pt(5.5) && style.size <= t.heading.size, "{title}");
        if style.size > t.pt(5.5) {
            for word in title.split_whitespace() {
                assert!(text.width(word, style) <= width as f32, "{title}: {word} at {}", style.size);
            }
        }
    }
    // Short titles keep the full 10 pt.
    assert_eq!(cover_title_style(&mut text, "Dune", width, &t).size, t.heading.size);
}

#[test]
fn number_badges_follow_the_setting_and_multiselect_and_search_header_expands() -> anyhow::Result<()> {
    let (store, root) = collection_fixture("badge-and-search-header")?;
    std::fs::create_dir_all(store.cover_path("x").parent().unwrap())?;
    let mut index = store.library();
    for (k, b) in index.books.iter_mut().filter(|b| b.path.starts_with("/books/Fiction/Nested")).enumerate() {
        b.metadata.series = "Saga".into();
        b.metadata.series_index = format!("{}", k + 1);
        b.cover = Cover::Ready(b.id.clone());
        image::GrayImage::from_pixel(covers::WIDTH, covers::HEIGHT, image::Luma([0xcc]))
            .save(crate::library::covers::in_shard(store.cover_path(&b.id)))?;
    }
    store.save_library(&index)?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books = browsing_books(&t, screen, Rc::new(Worker::stub()), store.clone());
    books.scanning = false;
    with_cx(&t, screen, |cx| {
        books.navigate(Some("/books/Fiction/Nested".into()), cx);
    });
    assert_eq!(books.sort, Sort::Title);
    let cover0 = books.cover_rect(books.grid.cells()[0].1, &t);
    let inset = t.mm(1.0);
    let badge_h = t.mm(4.0);
    // Right edge of the top-right number badge interior (away from any digit stroke center).
    let sample = (cover0.right() - inset - 2, cover0.y + inset + badge_h / 2);
    let draw_px = |books: &mut Books| {
        let (mut canvas, mut text, mut icons) = renderers(1272, 1696);
        canvas.fill(PAPER);
        books.draw(&mut DrawCx::english(&mut canvas, &mut text, &mut icons, &t, &mut Vec::new()));
        canvas.gray_data()[sample.1 as usize * 1272 + sample.0 as usize]
    };

    assert_eq!(draw_px(&mut books), INK_FILL, "number badge draws in Title sort");
    let first_id = books.shown_book(0).unwrap().id.clone();
    let second_id = books.shown_book(1).unwrap().id.clone();
    with_cx(&t, screen, |cx| books.start_selection(Target::Book(first_id), cx));
    assert_eq!(draw_px(&mut books), 0xcc, "number badge hides during multi-select");
    // Carrying hides the selection tick and shows the number badge again.
    with_cx(&t, screen, |cx| books.start_move(vec![Target::Book(second_id)], cx));
    assert!(books.carrying());
    assert_eq!(draw_px(&mut books), INK_FILL, "number badge returns while carrying");
    with_cx(&t, screen, |cx| books.end_selection(cx));
    let mut settings = store.settings();
    settings.series_badges = false;
    store.save_settings(&settings)?;
    let mut forced = Vec::new();
    books.apply_folder_changes(&mut EventCx {
        theme: &t,
        screen,
        l10n: L10n::default(),
        now: std::time::Instant::now(),
        toast: &mut None,
        forced: &mut forced,
        needs_redraw: &mut false,
        swipe: &mut None,
        battery: None,
        dark: false,
    });
    assert!(forced.is_empty(), "covers don't flash for a badge: {forced:?}");
    assert_eq!(draw_px(&mut books), 0xcc, "the setting turns number badges off");

    // Search header expands into sort_button's space during multi-select (with and without pager).
    with_cx(&t, screen, |cx| {
        books.toggle_search(cx);
        books.search.as_mut().unwrap().keyboard.visible = false;
        books.refresh(cx.theme);
        assert!(books.pager.visible(), "multi-page search");
        let normal_right = books.header.right();
        assert_eq!(normal_right, books.sort_button.rect().x - t.mm(1.5));

        let id = books.shown_book(0).unwrap().id.clone();
        books.start_selection(Target::Book(id.clone()), cx);
        assert!(!books.show_sort());
        assert_eq!(books.header.right(), books.pager.rect().x - t.mm(3.0));
        assert!(books.header.right() > normal_right);
        books.end_selection(cx);
        assert_eq!(books.header.right(), normal_right);

        // Narrow to a single-page search (pager hidden): header reaches the right margin.
        let unique_title = books.shown_book(0).unwrap().metadata.title.clone();
        books.search.as_mut().unwrap().field.edit(&TextInput::Insert(unique_title));
        books.apply_search(cx);
        assert!(!books.pager.visible(), "single-page search");
        let single_normal_right = books.header.right();
        assert_eq!(single_normal_right, books.sort_button.rect().x - t.mm(1.5));

        books.start_selection(Target::Book(id), cx);
        assert_eq!(books.header.right(), screen.right() - t.margin);
        assert!(books.header.right() > single_normal_right);
        books.end_selection(cx);
        assert_eq!(books.header.right(), single_normal_right);
    });

    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn list_view_keeps_the_first_item_sizes_rows_by_content_and_loads_no_covers() -> anyhow::Result<()> {
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let shows = |books: &Books, item: usize| books.grid.cells().iter().any(|(i, _)| *i == item);
    let row_h = |books: &Books| books.grid.base_cell_size().1;
    let (store, root) = collection_fixture("list-view")?;
    let mut books = browsing_books(&t, screen, Rc::new(Worker::stub()), store);
    with_cx(&t, screen, |cx| {
        books.navigate(Some("/books/Fiction/Nested".into()), cx);
        books.go_to_page(1, cx);
        // Switching either way shows the page holding the first item on screen.
        for view in [LibraryView::List, LibraryView::Tiles, LibraryView::List] {
            let first = books.grid.cells()[0].0;
            books.set_view(view, cx);
            assert!(shows(&books, first), "{view:?} shows item {first}");
            assert_eq!(books.navigation.page(), books.grid.page);
        }
        // Books get two-line rows; a view of only folders one-line rows.
        assert_eq!(row_h(&books), t.mm(11.0));
        books.navigate(None, cx);
        assert!(books.folders_only());
        assert_eq!(row_h(&books), t.mm(7.0));
    });
    drop(books);
    std::fs::remove_dir_all(root)?;

    // Folders with art and books with covers: List picks no previews and
    // decodes, prefetches or warms no cover.
    let (store, root) = preview_fixture("list-view")?;
    store.update_settings(|s| s.library_view = LibraryView::List)?;
    let mut books = browsing_books(&t, screen, Rc::new(Worker::stub()), store);
    let (mut canvas, mut text, mut icons) = renderers(1272, 1696);
    for folder in [None, Some("/books/F00")] {
        with_cx(&t, screen, |cx| books.navigate(folder.map(PathBuf::from), cx));
        books.draw(&mut DrawCx::english(&mut canvas, &mut text, &mut icons, &t, &mut Vec::new()));
        assert!(books.previews.get(std::path::Path::new("/books/F00")).is_none(), "{folder:?}");
        assert!(books.thumbnails.images.is_empty() && books.thumbnails.requests.is_empty(), "{folder:?}");
        assert!(books.neighbour_covers(&t).is_empty(), "{folder:?}");
    }
    let book = books.shown_book(0).unwrap();
    let warm = WarmResult {
        seq: books.warm_seq,
        page: 0,
        total_items: 1,
        tiles: vec![WarmTile::Book { id: book.id.clone(), cover: book.cover.clone() }],
        states: None,
        states_complete: false,
        opened_ranks: None,
        reads: 0,
        listed: false,
        elapsed: std::time::Duration::ZERO,
    };
    assert!(books.warm_covers(&warm, &t).is_empty());
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn books_layout_fits_six_screens() -> anyhow::Result<()> {
    let (store, root) = collection_fixture("layout-sweep")?;
    let index = store.library();
    for (i, b) in index.books.iter().take(5).enumerate() {
        store.save_book(
            &b.id,
            &BookState {
                position: if i == 0 { crate::document::Position("p1".into()) } else { Default::default() },
                progress: 4500,
                last_opened: 50 - i as u64,
                ..Default::default()
            },
        )?;
    }
    store.rebuild_home_summary(&index)?;
    // One catalogue saved, so the Catalogs icon is in the tray throughout
    // the sweep below.
    store.update_catalogs(|catalogs| {
        catalogs.push(crate::store::Catalog {
            id: "fit".into(),
            name: "Fit catalogue".into(),
            url: "http://127.0.0.1/opds".into(),
            username: String::new(),
            password: String::new(),
            preset: "other".into(),
        })
    })?;
    let offer = Offer {
        version: "0.9.0".parse()?,
        released: "2026-12-01".into(),
        notes: "Update notes.".into(),
        components: vec!["app".into()],
        download: 1_000_000,
        unpacked: 1_500_000,
    };
    let (_, mut text, mut icons) = renderers(1, 1);
    for (w, h, dpi) in
        [(1272, 1696, 300), (1696, 1272, 300), (1072, 1448, 300), (1448, 1072, 300), (600, 800, 167), (800, 600, 167)]
    {
        let t = Theme::for_dpi(dpi);
        let screen = Rect::new(0, 0, w, h);
        let landscape = w > h;
        let mut books =
            Books::with_library(&t, screen, Rc::new(Worker::stub()), store.clone(), Some(LibraryWorker::stub()));
        books.notice = Some((offer.clone(), None));

        // The top bar: no overlaps, gaps before Wi-Fi and Exit, inside the screen.
        assert!(books.title_rect.right() <= books.battery_rect.x, "{w}x{h}");
        // The battery slot may run into search's touch target, not its glyph,
        // and holds "100%" beside a battery glyph.
        let search_glyph = books.search_action.rect().center().x - t.icon / 2;
        assert!(books.battery_rect.right() < search_glyph, "{w}x{h}");
        assert!(
            crate::ui::widget::battery_slot_icon(&mut text, &t, books.battery_rect.w).is_some(),
            "{w}x{h}: battery percentage fits"
        );
        assert!(books.search_action.rect().right() <= books.rescan_action.rect().x, "{w}x{h}");
        assert!(books.rescan_action.rect().right() <= books.catalogs_action.rect().x, "{w}x{h}: rescan|Catalogs");
        // Wide screens keep a real gap before Wi-Fi transfer; on a narrow
        // screen the icon's centre sits one touch target left of Wi-Fi's.
        if w < t.mm(100.0) {
            assert!(
                books.transfer_action.rect().center().x - books.catalogs_action.rect().center().x >= t.target - 1,
                "{w}x{h}: touch target before Wi-Fi"
            );
        } else {
            assert!(books.catalogs_action.rect().right() < books.transfer_action.rect().x, "{w}x{h}: gap before Wi-Fi");
        }
        assert!(books.transfer_action.rect().right() <= books.settings_action.rect().x, "{w}x{h}");
        // As before Wi-Fi: a real gap wide, one touch target (centre to
        // centre) on a narrow screen with the Catalogs icon.
        if w < t.mm(100.0) {
            assert!(
                books.exit.rect().center().x - books.settings_action.rect().center().x >= t.target - 1,
                "{w}x{h}: touch target before Exit"
            );
        } else {
            assert!(books.settings_action.rect().right() < books.exit.rect().x, "{w}x{h}: gap before Exit");
        }
        assert!(books.home_action.rect().right() <= books.battery_rect.x, "{w}x{h}");
        assert!(books.exit.rect().right() <= screen.right(), "{w}x{h}");
        // The titles there fit left of the battery in every language.
        for &l10n in crate::i18n::locales() {
            for title in [l10n.t("home-title"), l10n.t("library-search-title")] {
                let style = books.top_title_fit(&mut text, &title, &t);
                assert!(text.width(&title, style) <= books.title_rect.w as f32, "{w}x{h}: {title}");
            }
        }

        // Home: Continue, Recent books, the notice and the two bottom cards in bounds.
        assert!(books.home_view.continue_rect.y >= t.top_bar, "{w}x{h}");
        assert!(books.home_view.continue_rect.bottom() <= books.home_view.library_card.y, "{w}x{h}");
        let (library, stats) = (books.home_view.library_card, books.home_view.stats_card);
        assert!(library.x == t.margin && stats.right() == w - t.margin, "{w}x{h}");
        assert_eq!((library.y, library.w, library.h), (stats.y, stats.w, stats.h), "{w}x{h}");
        assert!((stats.x - library.right() - t.mm(HOME_CARD_GAP_MM)).abs() <= 1, "{w}x{h}");
        assert!(books.home_view.library_card.bottom() == h - t.margin, "{w}x{h}");
        assert!(books.home_view.notice_rect.bottom() < books.home_view.library_card.y, "{w}x{h}");
        assert!(books.grid.rect().bottom() < books.home_view.notice_rect.y, "{w}x{h}");
        if landscape {
            assert!(books.home_view.divider_y.is_none(), "{w}x{h}: no horizontal divider side-by-side");
            assert!(books.home_view.continue_rect.right() < books.header.x, "{w}x{h}: Continue left, Recent right");
            assert_eq!(books.home_view.notice_rect.x, books.header.x, "{w}x{h}: notice sits under Recent books");
            assert_eq!(books.home_view.notice_rect.w, books.header.w, "{w}x{h}");
            assert!((2..=3).contains(&books.books.len()), "{w}x{h}: 2-3 recent books in landscape");
        } else {
            assert!(books.home_view.divider_y.is_some(), "{w}x{h}");
            assert!(books.home_view.continue_rect.bottom() < books.header.y, "{w}x{h}: Continue above Recent");
            assert_eq!(books.books.len(), 4, "{w}x{h}: 4 recent books in portrait");
        }
        // The update notice's message, from a file too, fits beside its action (as `draw_notice_bar` lays it out).
        let r = books.home_view.notice_rect;
        let tight = r.w < t.mm(60.0);
        let (style, act) = if tight { (t.small, t.small.weight(Weight::SemiBold)) } else { (t.body, t.button) };
        let action_w = text.width("Update", act).ceil() as i32;
        let gap = t.mm(if tight { 1.5 } else { 3.0 });
        let room = r.w - 2 * t.mm(if tight { 2.0 } else { 3.0 }) - t.icon_small - t.mm(1.0) - action_w - gap;
        for &l10n in crate::i18n::locales() {
            for key in ["home-update-available", "home-update-from-file"] {
                let message = l10n.fmt(key, &[("version", "0.10.12".into())]);
                assert!(text.width(&message, style) <= room as f32, "{w}x{h}: {message}");
            }
        }
        let mut canvas = crate::gfx::Canvas::new(w as u32, h as u32);
        books.draw(&mut DrawCx::english(&mut canvas, &mut text, &mut icons, &t, &mut Vec::new()));

        // The shelf instead: two rows alone in portrait, one otherwise.
        let history = std::mem::take(&mut books.home);
        let unopened = index.books.iter().map(|b| library::home::Entry::new(b, &BookState::default()));
        let resume = history.books.iter().find(|e| e.can_resume()).cloned();
        for resume in [None, resume] {
            books.home = Summary::select(unopened.clone().chain(resume.clone()));
            books.refresh(&t);
            assert_eq!(books.home_view.continue_id.is_some(), resume.is_some(), "{w}x{h}");
            let cols = books.grid.cells().iter().filter(|(_, c)| c.y == books.grid.cells()[0].1.y).count();
            let rows = if landscape || resume.is_some() { 1 } else { 2 };
            assert_eq!(books.books.len(), cols * rows, "{w}x{h}: {rows} shelf rows");
            assert!(books.header.y >= t.top_bar && books.header.bottom() < books.grid.rect().y, "{w}x{h}");
            assert!(books.grid.rect().bottom() < books.home_view.notice_rect.y, "{w}x{h}");
            for (_, cell) in books.grid.cells() {
                let cover = books.cover_rect(cell, &t);
                assert!(cover.h * 100 >= cell.w * 3 / 2 * 80, "{w}x{h}: covers fill the cell: {cover:?} {cell:?}");
            }
            books.draw(&mut DrawCx::english(&mut canvas, &mut text, &mut icons, &t, &mut Vec::new()));
        }
        books.home = history;

        // Search: header, pager and grid clear each other; the battery stays put.
        let home_battery = books.battery_rect;
        books.home_active = false;
        books.refresh(&t);
        with_cx(&t, screen, |cx| {
            books.navigate(Some("/books/Fiction".into()), cx);
            books.toggle_search(cx);
            assert_eq!(books.search_action.icon, Icon::Close);
            assert_eq!(books.battery_rect, home_battery, "{w}x{h}: battery stays fixed in Search");
            assert!(books.pager.compact && books.pager.visible(), "{w}x{h}");
            assert!(books.header.right() <= books.pager.rect().x, "{w}x{h}: results header clears pager");
            assert!(books.header.bottom() < books.grid.rect().y, "{w}x{h}");
            assert!(books.grid.rect().bottom() <= screen.bottom() - t.margin, "{w}x{h}");
            if landscape {
                let search = books.search.as_ref().unwrap();
                assert_eq!(search.all.rect().y, t.top_bar + t.mm(2.0), "{w}x{h}");
                assert_eq!(search.current.rect().y, search.all.rect().y, "{w}x{h}");
                // The open keyboard may cover the bottom of row 0, as on a phone: short
                // landscape screens have no room for a whole row above it. The result
                // count and the top half of each cover, with its title, stay visible.
                let keyboard = search.keyboard.rect().y;
                let cover = grid_cover_rect(&books.grid, books.grid.cells()[0].1, &t);
                assert!(books.header.bottom() <= keyboard, "{w}x{h}: results header above the keyboard");
                assert!(cover.center().y <= keyboard, "{w}x{h}: cover {cover:?} half above the keyboard ({keyboard})");
            }
            let titles: Vec<_> = books.shown_books().map(|b| sort::Natural::new(&b.metadata.title)).collect();
            assert!(titles.is_sorted(), "{w}x{h}: fixed Title order");
        });
        books.draw(&mut DrawCx::english(&mut canvas, &mut text, &mut icons, &t, &mut Vec::new()));
        drop(books);

        // Library tiles: folder previews inside their tile, selection badges inside
        // their cover and clear of the count badge.
        let top = t.top_bar + t.mm(LIBRARY_HEADER_TOP_MM) + t.mm(LIBRARY_HEADER_H_MM) + t.mm(LIBRARY_HEADER_GAP_MM);
        let bottom = screen.bottom() - t.margin;
        let (cols, rows) = library_grid_dims(screen, &t);
        let (gap_x, gap_y) = library_grid_gaps(cols, &t);
        let mut grid = Grid::new(12, cols, rows);
        grid.place(Rect::new(t.margin, top, screen.w - 2 * t.margin, (bottom - top).max(t.target)), gap_x, gap_y);
        let cell = grid.cells()[0].1;
        let r = grid_folder_rect(&grid, cell, false, &t);
        let count_w = text.width("999", t.caption.weight(Weight::SemiBold).gray(INK)).ceil() as i32;
        // Stack previews of 1, 2 and 3 books pin the front cover to the bottom-left:
        // one badge spot for all.
        let stack3 = folder_tile::layout(FolderPreview::Stack, 3, r, &t).unwrap();
        let b3 = selection::badge_rect(stack3.front, &t);
        for books in [1, 2] {
            let l = folder_tile::layout(FolderPreview::Stack, books, r, &t).unwrap();
            assert_eq!(selection::badge_rect(l.front, &t), b3, "{w}x{h} Stack({books})");
        }
        for mode in [FolderPreview::Stack, FolderPreview::Latest, FolderPreview::Covers] {
            let l = folder_tile::layout(mode, 4, r, &t).unwrap();
            assert!(r.contains_rect(&l.bounds), "{w}x{h} {mode:?}: {:?} inside {r:?}", l.bounds);
            assert!(l.covers.iter().all(|c| !c.1.is_empty() && l.bounds.contains_rect(&c.1)), "{w}x{h} {mode:?}");
            let sel = selection::badge_rect(l.front, &t);
            let count = folder_tile::count_badge_rect(l.front, count_w, &t);
            assert!(l.front.contains_rect(&sel), "{w}x{h} {mode:?}: badge {sel:?} inside {:?}", l.front);
            assert!(sel.intersect(&count).is_none(), "{w}x{h} {mode:?}: {sel:?} clear of the count {count:?}");
        }
        // Icon tiles put the badge in the top-left of the tile; book tiles on the cover.
        assert!(r.contains_rect(&selection::badge_rect(r, &t)), "{w}x{h} Icon");
        let cover = grid_cover_rect(&grid, cell, &t);
        assert!(cover.contains_rect(&selection::badge_rect(cover, &t)), "{w}x{h} Book");

        // The selection bar's buttons fit their full labels.
        for &l10n in crate::i18n::locales() {
            let sel = Selection::new_for_test(&t, screen, l10n);
            for btn in [&sel.all, &sel.move_items, &sel.delete, &sel.paste, &sel.cancel] {
                let label_w = text.width(&btn.label, t.button).ceil() as i32;
                assert!(
                    label_w <= btn.rect().w - 2 * t.mm(2.0),
                    "{w}x{h} ({}): {:?} ({label_w} px) clips (avail {} px)",
                    l10n.code(),
                    btn.label,
                    btn.rect().w - 2 * t.mm(2.0)
                );
            }
        }
    }
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn library_header_row_controls_spacing_and_folder_path_sheet() -> anyhow::Result<()> {
    let (store, root) = collection_fixture("library-header-row")?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books = browsing_books(&t, screen, Rc::new(Worker::stub()), store);
    books.scanning = false;
    with_cx(&t, screen, |cx| {
        // Multi-root top level: no Back, no New folder, single page -> full title width.
        assert!(books.is_top_level());
        assert!(!books.pager.visible());
        assert_eq!(books.path_rect.x, t.margin);
        assert_eq!(books.browse_rect.right(), screen.right() - t.margin, "Browse by at the top level too");
        assert!(books.path_rect.right() < books.browse_rect.x);
        assert!(books.path_rect.y >= t.top_bar && books.path_rect.bottom() < books.grid.rect().y);
        // Subfolder with 20 books (2 pages): Back arrow, New folder, 6 mm gap, compact pager.
        books.navigate(Some("/books/Fiction/Nested".into()), cx);
        assert!(!books.is_top_level());
        assert!(books.back.enabled && books.new_folder.enabled && books.pager.visible());
        assert!(books.back.rect().y >= t.top_bar && books.back.rect().bottom() < books.grid.rect().y);
        assert!(books.back.rect().right() <= books.path_rect.x);
        assert!(books.path_rect.right() < books.browse_rect.x, "Browse by right of the path");
        assert!(books.browse_rect.right() < books.sort_button.rect().x, "and left of Sort");
        assert_eq!(books.sort_button.rect().right(), books.new_folder.rect().x, "Sort sits left of New folder");
        assert!(books.new_folder.rect().right() < books.pager.rect().x);
        let visual_gap = books.pager.rect().x - (books.new_folder.rect().center().x + t.icon / 2);
        assert!((visual_gap - t.mm(6.0)).abs() <= 2, "6 mm gap between New folder and pager: {visual_gap}");
        assert_eq!(books.pager.rect().right(), screen.right() - t.margin);
        let multipage_title_w = books.path_rect.w;
        // Tapping the folder title/subtitle area opens the "Folder path" sheet.
        let p = books.path_rect.center();
        tap(&mut books, p, cx);
        assert_eq!(books.details().unwrap().content, "/books/Fiction/Nested");
        books.overlay = None;
        // Single-page folder hides the pager and expands the title's max width.
        books.navigate(Some("/books/Fiction".into()), cx);
        assert!(!books.pager.visible());
        assert!(books.path_rect.w > multipage_title_w, "hiding pager expands title width");
        assert_eq!(books.new_folder.rect().center().x, screen.right() - t.margin - t.icon / 2);
    });
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn library_book_tiles_dimensions_outlines_and_progress_bars() -> anyhow::Result<()> {
    let (store, root) = collection_fixture("library-book-tiles")?;
    std::fs::create_dir_all(store.cover_path("x").parent().unwrap())?;
    let mut index = store.library();
    for b in index.books.iter_mut().filter(|b| b.path.starts_with("/books/Fiction/Nested")) {
        b.cover = Cover::Ready(b.id.clone());
        image::GrayImage::from_pixel(covers::WIDTH, covers::HEIGHT, image::Luma([0xcc]))
            .save(crate::library::covers::in_shard(store.cover_path(&b.id)))?;
    }
    store.save_library(&index)?;
    let resumable =
        BookState { position: crate::document::Position("exact".into()), last_opened: 5, ..Default::default() };
    store.save_book(&index.books[0].id, &resumable)?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books = browsing_books(&t, screen, Rc::new(Worker::stub()), store.clone());
    books.scanning = false;
    books.navigation.folder = Some("/books/Fiction/Nested".into());
    books.refresh(&t);
    assert!(books.home_view.continue_id.is_none(), "a resumable book stays on Home only");
    assert_eq!(books.home_view.continue_rect, Rect::default());
    // Set book 0 in progress (50%), book 1 finished, book 2 unread.
    let id0 = books.shown_book(0).unwrap().id.clone();
    let id1 = books.shown_book(1).unwrap().id.clone();
    let id2 = books.shown_book(2).unwrap().id.clone();
    books.set_book_state(
        id0,
        BookState { position: crate::document::Position("p".into()), progress: 5000, ..Default::default() },
    );
    books.set_book_state(
        id1,
        BookState { position: crate::document::Position("done".into()), finished: true, ..Default::default() },
    );
    books.remove_book_state(&id2);
    let id3 = books.shown_book(3).unwrap().id.clone();
    books.set_book_state(
        id3,
        BookState {
            position: crate::document::Position("again".into()),
            progress: 5000,
            finished: true,
            rereading: true,
            ..Default::default()
        },
    );
    let cells = books.grid.cells();
    assert_eq!(cells.len(), 12);
    for (_, cell) in &cells {
        let cover = books.cover_rect(*cell, &t);
        assert_eq!(cover.x, cell.x, "book covers are left-aligned in the cell");
        assert_eq!((cover.w, cover.h), (214, 321), "Paperwhite 4 × 3 book cover dimensions");
    }
    let (mut canvas, mut text, mut icons) = renderers(1272, 1696);
    canvas.fill(PAPER);
    books.draw(&mut DrawCx::english(&mut canvas, &mut text, &mut icons, &t, &mut Vec::new()));
    let px = |x: i32, y: i32| canvas.gray_data()[y as usize * 1272 + x as usize];
    // Book 0 (in progress, 50%): 2 px INK outline + 6 px bar (left INK, right LINE).
    let c0 = books.cover_rect(cells[0].1, &t);
    assert_eq!(px(c0.x, c0.y), INK);
    assert_eq!(px(c0.x + 1, c0.y + 1), INK);
    assert_eq!(px(c0.x + 5, c0.y + 5), 0xcc);
    assert_eq!(px(c0.x + 10, c0.bottom() + 2), INK, "in-progress filled portion");
    assert_eq!(px(c0.right() - 10, c0.bottom() + 2), crate::ui::theme::INK3, "in-progress remaining track");
    assert!(books.states.get(&books.shown_book(0).unwrap().id).is_some_and(|s| !s.finished));
    let badge = |c: Rect| {
        let size = t.mm(4.0);
        let (cx, cy) = (c.right() - t.mm(1.0) - size / 2, c.bottom() - t.mm(1.0) - size / 2);
        (cx - size / 2 + 2, cy)
    };
    let (bx, by) = badge(c0);
    assert_eq!(px(bx, by), 0xcc, "an unfinished cover has no badge");
    // Book 1 (finished): 2 px white gap below cover outline, then 100% solid INK bar.
    let c1 = books.cover_rect(cells[1].1, &t);
    assert_eq!(px(c1.x + 10, c1.bottom()), PAPER, "2 px white gap above finished bar");
    assert_eq!(px(c1.x + 10, c1.bottom() + 1), PAPER);
    assert_eq!(px(c1.x + 10, c1.bottom() + 4), INK, "finished 100% solid bar");
    assert_eq!(px(c1.right() - 10, c1.bottom() + 4), INK);
    let (bx, by) = badge(c1);
    assert_eq!(px(bx, by), INK_FILL, "finished cover has a check badge");
    // Book 2 (unread): no bar below the cover.
    let c2 = books.cover_rect(cells[2].1, &t);
    for dy in 0..8 {
        assert_eq!(px(c2.x + 10, c2.bottom() + dy), PAPER, "unread book has no progress bar");
    }
    // Book 3 (finished, re-reading at 50%): its real bar, and the badge stays.
    let c3 = books.cover_rect(cells[3].1, &t);
    assert_eq!(px(c3.x + 10, c3.bottom() + 2), INK, "re-reading filled portion");
    assert_eq!(px(c3.right() - 10, c3.bottom() + 2), crate::ui::theme::INK3, "re-reading remaining track");
    let (bx, by) = badge(c3);
    assert_eq!(px(bx, by), INK_FILL, "a re-reading cover keeps its check badge");
    // Dotted by length: dots start below the outline's gap, and the
    // unread book (length unknown) shows its full-width track.
    books.progress = progress::Look { style: ProgressStyle::Dotted, by_length: true };
    canvas.fill(PAPER);
    books.draw(&mut DrawCx::english(&mut canvas, &mut text, &mut icons, &t, &mut Vec::new()));
    let px = |x: i32, y: i32| canvas.gray_data()[y as usize * 1272 + x as usize];
    let outline = cover_outline(&t);
    assert_eq!(px(c0.x + 1, c0.bottom() + outline - 1), PAPER, "a gap below the cover outline");
    assert_eq!(px(c0.x + 1, c0.bottom() + outline), INK, "the first read dot");
    let small = (c2.x + 4, c2.bottom() + outline + 4);
    assert_eq!(px(small.0, small.1), INK, "an unread book's track, by length");
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}
