//! The Catalogs top-bar icon: it follows the "a catalogue exists" flag
//! (including one saved while Books sits under Settings), sits just left
//! of Wi-Fi transfer, and opens directly or through the chooser.

use super::*;

fn catalogue(id: &str, name: &str) -> crate::store::Catalog {
    crate::store::Catalog {
        id: id.into(),
        name: name.into(),
        url: format!("http://127.0.0.1/opds/{id}"),
        username: String::new(),
        password: String::new(),
        preset: "other".into(),
    }
}

fn tray_fits(books: &Books, screen: Rect) {
    assert!(books.search_action.rect().right() <= books.rescan_action.rect().x, "search|rescan");
    assert!(books.rescan_action.rect().right() < books.transfer_action.rect().x, "rescan|transfer: gap");
    assert!(books.transfer_action.rect().right() <= books.settings_action.rect().x, "transfer|settings");
    assert!(books.battery_rect.right() <= books.search_action.rect().x, "battery|search");
    assert!(books.title_rect.right() <= books.battery_rect.x, "title|battery");
    assert!(books.exit.rect().right() <= screen.right(), "exit inside");
}

#[test]
fn the_catalogs_icon_follows_the_flag_including_one_saved_under_settings() -> anyhow::Result<()> {
    let (store, root) = collection_fixture("catalogs-icon")?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books = browsing_books(&t, screen, Rc::new(Worker::stub()), store.clone());
    assert!(!books.has_catalogs && !books.catalogs_action.enabled, "no catalogue, no icon");

    // A catalogue saved while Books is under Settings: returning applies
    // it, although no settings save happened.
    store.update_catalogs(|catalogs| catalogs.push(catalogue("one", "One")))?;
    with_cx(&t, screen, |cx| books.on_return(cx));
    assert!(books.has_catalogs && books.catalogs_action.enabled, "the icon appears");
    tray_fits(&books, screen);
    let catalogs_rect = books.catalogs_action.rect();
    assert!(catalogs_rect.right() <= books.transfer_action.rect().x, "left of Wi-Fi transfer");
    assert!(catalogs_rect.x >= books.rescan_action.rect().right(), "right of rescan");

    // Applying again with nothing new changes nothing.
    let settled = books.catalogs_action.rect();
    with_cx(&t, screen, |cx| books.on_return(cx));
    assert_eq!(books.catalogs_action.rect(), settled);

    // The last catalogue removed elsewhere: the icon goes and the tray
    // closes up where it was.
    store.update_catalogs(|catalogs| catalogs.clear())?;
    with_cx(&t, screen, |cx| books.on_return(cx));
    assert!(!books.has_catalogs && !books.catalogs_action.enabled, "the icon goes");
    tray_fits(&books, screen);
    assert!(!books.catalogs_action.enabled, "hidden and inert, wherever it last lay");

    // A catalogue saved behind Books' back is also taken in on the next
    // background pass (`apply_settings_changes`), with no settings change.
    store.update_catalogs(|catalogs| catalogs.push(catalogue("two", "Two")))?;
    with_cx(&t, screen, |cx| books.apply_folder_changes(cx));
    assert!(books.has_catalogs && books.catalogs_action.enabled, "the background pass applies it too");
    tray_fits(&books, screen);
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn one_catalogue_opens_directly_and_several_open_the_chooser() -> anyhow::Result<()> {
    let (store, root) = collection_fixture("catalogs-open")?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books = browsing_books(&t, screen, Rc::new(Worker::stub()), store.clone());
    store.update_catalogs(|catalogs| catalogs.push(catalogue("one", "One")))?;
    with_cx(&t, screen, |cx| books.on_return(cx));

    // One catalogue: the tap pushes its page, no chooser.
    let icon = books.catalogs_action.rect().center();
    let mut pushed = false;
    with_cx(&t, screen, |cx| {
        books.on_gesture(Gesture::Down(icon), cx);
        pushed = matches!(books.on_gesture(Gesture::Tap(icon), cx), Action::Push(_));
    });
    assert!(pushed, "one catalogue opens directly");
    assert!(books.catalogs_menu().is_none(), "no chooser for one");

    // Several: the chooser names each (the address where a name is empty),
    // and picking one pushes that catalogue's page.
    store.update_catalogs(|catalogs| {
        catalogs.push(catalogue("two", "Two"));
        catalogs.push(catalogue("three", "   "));
    })?;
    with_cx(&t, screen, |cx| books.on_return(cx));
    let icon = books.catalogs_action.rect().center();
    with_cx(&t, screen, |cx| tap(&mut books, icon, cx));
    let menu = books.catalogs_menu().expect("several catalogues open the chooser");
    let labels: Vec<&str> = menu.items.iter().map(|(_, label)| label.as_str()).collect();
    assert_eq!(labels, ["One", "Two", "http://127.0.0.1/opds/three"], "names, then the address");

    let second = books.catalogs_menu().unwrap().item_rects(&t)[1].center();
    let mut pushed = false;
    with_cx(&t, screen, |cx| {
        books.on_gesture(Gesture::Down(second), cx);
        pushed = matches!(books.on_gesture(Gesture::Tap(second), cx), Action::Push(_));
    });
    assert!(pushed, "choosing opens that catalogue");
    assert!(books.catalogs_menu().is_none(), "the chooser closes");

    // Tapping outside dismisses it without opening anything.
    with_cx(&t, screen, |cx| tap(&mut books, icon, cx));
    assert!(books.catalogs_menu().is_some());
    let outside = Point::new(t.margin / 2, screen.bottom() - t.margin / 2);
    with_cx(&t, screen, |cx| {
        books.on_gesture(Gesture::Down(outside), cx);
        assert!(matches!(books.on_gesture(Gesture::Tap(outside), cx), Action::None));
    });
    assert!(books.catalogs_menu().is_none(), "outside dismisses");

    // With no catalogue the icon is inert: nothing opens.
    store.update_catalogs(|catalogs| catalogs.clear())?;
    with_cx(&t, screen, |cx| books.on_return(cx));
    assert!(!books.has_catalogs);
    with_cx(&t, screen, |cx| {
        books.on_gesture(Gesture::Down(icon), cx);
        assert!(matches!(books.on_gesture(Gesture::Tap(icon), cx), Action::None));
    });
    assert!(books.catalogs_menu().is_none());
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

/// Fifty catalogues: the chooser pages at touch-target rows (never
/// shrunk below target), every catalogue is reachable, and picking one
/// on a later page opens that catalogue. Both orientations.
#[test]
fn the_chooser_pages_fifty_catalogues_at_touch_targets() -> anyhow::Result<()> {
    for (w, h, dpi) in [(600, 800, 167), (800, 600, 167)] {
        let (store, root) = collection_fixture(&format!("catalogs-chooser-{w}x{h}"))?;
        let t = Theme::for_dpi(dpi);
        let screen = Rect::new(0, 0, w, h);
        let mut books = browsing_books(&t, screen, Rc::new(Worker::stub()), store.clone());
        store.update_catalogs(|catalogs| {
            *catalogs = (0..50).map(|i| catalogue(&format!("cat-{i}"), &format!("Catalogue {i}"))).collect()
        })?;
        with_cx(&t, screen, |cx| books.on_return(cx));
        let icon = books.catalogs_action.rect().center();
        with_cx(&t, screen, |cx| tap(&mut books, icon, cx));
        let menu = books.catalogs_menu().expect("the chooser");
        assert!(menu.pages() > 1, "{w}x{h}: {} pages", menu.pages());
        for (i, rect) in menu.item_rects(&t).into_iter().enumerate() {
            assert!(rect.h >= t.target, "{w}x{h} row {i}: {} < target {}", rect.h, t.target);
            assert!(rect.bottom() <= screen.bottom() - t.margin, "{w}x{h} row {i} leaves the screen");
        }
        assert_eq!(menu.items.len(), 50);
        // Turn every page: the shown slice's first item walks the list.
        let pages = menu.pages();
        let mut firsts = Vec::new();
        for p in 0..pages {
            let menu = books.catalogs_menu().unwrap();
            assert_eq!(menu.page(), p);
            firsts.push(menu.items[p * menu.item_rects(&t).len()].1.clone());
            if p + 1 < pages {
                // The next arrow: the strip's right button (its center is
                // 16mm right of the card's center).
                let rect = books.catalogs_menu().unwrap().rect();
                let next =
                    Point::new(rect.center().x + t.mm(16.0) + t.target / 2, rect.bottom() - t.mm(1.0) - t.target / 2);
                with_cx(&t, screen, |cx| {
                    books.on_gesture(Gesture::Down(next), cx);
                    books.on_gesture(Gesture::Tap(next), cx);
                });
                assert!(books.catalogs_menu().is_some(), "{w}x{h}: paging keeps the chooser open");
            }
        }
        assert_eq!(firsts.first().unwrap(), "Catalogue 0");
        // The last page's last shown item is the fiftieth catalogue: its
        // rect is the walk's last first plus its page's count, minus one.
        let menu = books.catalogs_menu().unwrap();
        let rects = menu.item_rects(&t);
        assert_eq!(menu.items[menu.items.len() - 1].1, "Catalogue 49");
        assert!(!rects.is_empty() && rects.last().unwrap().bottom() <= menu.rect().bottom());
        // Picking it opens that catalogue.
        let last = rects.last().unwrap().center();
        let mut pushed = false;
        with_cx(&t, screen, |cx| {
            books.on_gesture(Gesture::Down(last), cx);
            pushed = matches!(books.on_gesture(Gesture::Tap(last), cx), Action::Push(_));
        });
        assert!(pushed, "{w}x{h}: the fiftieth catalogue opens");
        drop(books);
        std::fs::remove_dir_all(root)?;
    }
    Ok(())
}
