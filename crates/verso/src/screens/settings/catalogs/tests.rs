use super::super::screen::SettingsPage;
use super::super::screen::tests::{back, draw, env, settle, tap};
use super::*;
use crate::net::tests::{Reply as Http, Server};
use crate::platform::wifi::tests::FakeRadio;
use crate::platform::wifi::{Keeper, Radio as _};
use std::time::Duration;

const SCREEN: Rect = Rect { x: 0, y: 0, w: 1272, h: 1696 };

fn sample(id: &str) -> Catalog {
    Catalog {
        id: id.into(),
        name: "Home".into(),
        url: "http://192.168.1.50:8080/opds".into(),
        username: "reader".into(),
        password: "test-only-password".into(),
        preset: "calibre".into(),
    }
}

/// A catalogue feed, for *Test connection*.
fn feed() -> Vec<u8> {
    br#"<feed xmlns="http://www.w3.org/2005/Atom"><title>Home</title><id>urn:1</id><updated>2026-01-01T00:00:00Z</updated></feed>"#
        .to_vec()
}

/// An editor over a keeper whose Wi-Fi is on and joined (or off), with
/// `wait` the most a test waits for the network.
fn editor(server: &Server, catalog: &Catalog, connects: bool, offline: bool) -> (CatalogScreen, Arc<FakeRadio>) {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::at(dir.path().join("data"));
    store.update_catalogs(|catalogs| catalogs.push(catalog.clone())).unwrap();
    let _ = server;
    let radio = FakeRadio::new(connects);
    if offline {
        // Wi-Fi off in manual mode: the radio never turns on.
        *radio.wifi.lock().unwrap() = false;
    } else {
        // Automatic mode: Wi-Fi on and joining (the keeper accepts a
        // hold at once; `wait_connected` succeeds on the joined radio).
        *radio.wifi.lock().unwrap() = true;
    }
    let keeper = Arc::new(Keeper::new(radio.clone(), !offline));
    let service = Arc::new(TestService::for_test(
        keeper,
        Box::new({
            let radio = radio.clone();
            move || radio.link()
        }),
        Duration::from_millis(50),
    ));
    let env = env(&store);
    let t = Theme::for_dpi(300);
    let screen = CatalogScreen::with_service(&t, SCREEN, env, catalog.id.clone(), Some(service));
    // The tempdir must outlive the screen: leak it (test-only store).
    std::mem::forget(dir);
    (screen, radio)
}

/// The password is never shown: the login row shows dots, the panel
/// opens empty, and saving an empty password keeps the saved one (asks
/// for one instead). A typed password replaces it and still shows dots.
#[test]
fn the_password_is_never_shown_only_whether_one_is_saved() {
    let server = Server::answering(|_| Http::Ok(feed()));
    let mut catalog = sample("home");
    catalog.password = "secret-pass".into();
    let (mut screen, _) = editor(&server, &catalog, true, false);
    let t = Theme::for_dpi(300);
    draw(&mut screen, &t, SCREEN);

    // The login row: username visible, password dots (its placeholder).
    let page = &screen.page.page;
    assert_eq!(page.username_field.value(), "reader");
    assert!(page.password_field.value().is_empty(), "the field holds no password");
    assert_eq!(page.password_field.placeholder.as_ref(), "••••••••");

    // The password panel starts empty, whatever is saved.
    let mut cx_screen = screen;
    let t = Theme::for_dpi(300);
    cx_screen.page.page.edit(Field::Password, &t, cx_screen.page.page.env.store.l10n());
    let (_, panel) = cx_screen.page.page.editing.as_ref().unwrap();
    assert!(panel.field.value().is_empty(), "the panel never starts from the saved password");

    // Saving it empty asks for one and keeps the saved password.
    let mut toast = None;
    let mut redraw = false;
    let mut cx = EventCx {
        theme: &t,
        screen: SCREEN,
        l10n: crate::i18n::L10n::default(),
        now: std::time::Instant::now(),
        toast: &mut toast,
        forced: &mut vec![],
        needs_redraw: &mut redraw,
        swipe: &mut None,
        battery: None,
        dark: false,
    };
    cx_screen.page.page.save_field(&mut cx);
    assert_eq!(toast.as_ref().map(|x| x.text.as_str()), Some("Enter a password"));
    assert_eq!(find_catalog(&cx_screen.page.page.env.store, "home").unwrap().password, "secret-pass");

    // A catalogue with no password shows the word, not dots.
    let mut bare = sample("bare");
    bare.password = String::new();
    let (mut screen, _) = editor(&server, &bare, true, false);
    draw(&mut screen, &t, SCREEN);
    assert_eq!(screen.page.page.password_field.placeholder.as_ref(), "Password");
}

/// *Test connection* answers on the page: on the editor when the
/// catalogue answers as a feed, and as its own note when the login is
/// refused or the address isn't a catalogue. Its thread runs the fetch;
/// the page picks the answer up in `on_background`.
#[test]
fn test_connection_answers_on_the_page() {
    // A feed at the address: connected, on the page and as a toast.
    let server = Server::answering(|_| Http::Ok(feed()));
    let mut catalog = sample("home");
    catalog.url = server.url("/opds");
    let (mut screen, _) = editor(&server, &catalog, true, false);
    let t = Theme::for_dpi(300);
    draw(&mut screen, &t, SCREEN);
    let test_rect = screen.page.control("test");
    let (_, toast) = tap(&mut screen, &t, SCREEN, test_rect);
    assert_eq!(toast, None, "nothing yet: the test is on its way");
    let toast = settle(&mut screen, &t, SCREEN);
    assert_eq!(toast.as_deref(), Some("Connected: the address and login work."));
    assert_eq!(screen.page.page.tested, Some(Ok(())));
    assert!(!server.paths().is_empty(), "the catalogue was asked");

    // A login refused twice: the wrong-login note.
    let server =
        Server::answering(|_| Http::Answer(401, "WWW-Authenticate: Basic realm=\"catalogue\"\r\n".into(), Vec::new()));
    let mut catalog = sample("home");
    catalog.url = server.url("/opds");
    let (mut screen, _) = editor(&server, &catalog, true, false);
    draw(&mut screen, &t, SCREEN);
    let test_rect = screen.page.control("test");
    tap(&mut screen, &t, SCREEN, test_rect);
    let toast = settle(&mut screen, &t, SCREEN);
    assert_eq!(toast.as_deref(), Some("Wrong username or password"));
    assert_eq!(screen.page.page.tested, Some(Err(TestError::Login)));

    // An HTML answer (a login page): not a catalogue.
    let server =
        Server::answering(|_| Http::Answer(200, "Content-Type: text/html\r\n".into(), b"<html>login</html>".to_vec()));
    let mut catalog = sample("home");
    catalog.url = server.url("/opds");
    let (mut screen, _) = editor(&server, &catalog, true, false);
    draw(&mut screen, &t, SCREEN);
    let test_rect = screen.page.control("test");
    tap(&mut screen, &t, SCREEN, test_rect);
    let toast = settle(&mut screen, &t, SCREEN);
    assert_eq!(toast.as_deref(), Some("This address isn't an OPDS catalog"));
    assert_eq!(screen.page.page.tested, Some(Err(TestError::NotCatalog)));

    // Wi-Fi off in manual mode: nothing is asked.
    let server = Server::answering(|_| Http::Ok(feed()));
    let mut catalog = sample("home");
    catalog.url = server.url("/opds");
    let (mut screen, _) = editor(&server, &catalog, false, true);
    draw(&mut screen, &t, SCREEN);
    let test_rect = screen.page.control("test");
    tap(&mut screen, &t, SCREEN, test_rect);
    let toast = settle(&mut screen, &t, SCREEN);
    assert_eq!(
        toast.as_deref(),
        Some(
            format!("Turn it on from the top drawer or {} settings, then retry.", crate::platform::device_name())
                .as_str()
        )
    );
    assert_eq!(screen.page.page.tested, Some(Err(TestError::WifiOff)));
    assert!(server.paths().is_empty(), "nothing was asked with Wi-Fi off");
}

/// *Remove* deletes the catalogue after its confirmation: Cancel keeps
/// it, Remove takes it off the list and pops back.
#[test]
fn remove_deletes_the_catalogue_after_asking() {
    let server = Server::answering(|_| Http::Ok(feed()));
    let catalog = sample("home");
    let (mut screen, _) = editor(&server, &catalog, true, false);
    let t = Theme::for_dpi(300);
    draw(&mut screen, &t, SCREEN);
    let store = screen.page.page.env.store.clone();

    let remove_rect = screen.page.control("remove");
    tap(&mut screen, &t, SCREEN, remove_rect);
    assert!(screen.page.page.confirming_remove.is_some(), "asked first");
    draw(&mut screen, &t, SCREEN);
    // Cancel: kept.
    let cancel = screen.page.page.confirming_remove.as_ref().unwrap().cancel.rect();
    tap(&mut screen, &t, SCREEN, cancel);
    assert!(screen.page.page.confirming_remove.is_none());
    assert_eq!(find_catalog(&store, "home"), Some(catalog.clone()));

    // Remove: gone, and back to the list.
    let remove_rect = screen.page.control("remove");
    tap(&mut screen, &t, SCREEN, remove_rect);
    draw(&mut screen, &t, SCREEN);
    let delete = screen.page.page.confirming_remove.as_ref().unwrap().delete.rect();
    let (action, _) = tap(&mut screen, &t, SCREEN, delete);
    assert!(matches!(action, Action::Pop), "back to the list");
    assert_eq!(find_catalog(&store, "home"), None);
    assert!(store.catalogs().is_empty());
}

/// *Save books to* lists only library folders: the saved roots and
/// their subfolders with books, each checkable where chosen, and the
/// built-in default first. The subfolders come from Books' index
/// snapshot, never from the saved index: an empty saved index still
/// offers the snapshot's subfolder, and a snapshot-less screen (no
/// Books under Settings) offers the roots alone. Choosing saves
/// `catalog_folder` and pops.
#[test]
fn save_books_to_lists_only_library_folders() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("lib");
    let sub = root.join("Novels");
    let other = dir.path().join("elsewhere");
    std::fs::create_dir_all(&sub).unwrap();
    std::fs::create_dir_all(&other).unwrap();
    std::fs::write(sub.join("a.epub"), b"").unwrap();

    let store = Store::at(dir.path().join("data"));
    store.update_settings(|s| s.library_folders = Some(vec![root.clone()])).unwrap();
    let mut book = crate::library::selection_tests::book(0);
    book.path = sub.join("a.epub");
    let snapshot = Arc::new(crate::library::LibraryIndex { books: vec![book], ..Default::default() });
    // The saved index stays empty: under the old disk read the subfolder
    // would vanish, so offering it proves the snapshot is the source.
    store.save_library(&crate::library::LibraryIndex::default()).unwrap();

    let t = Theme::for_dpi(300);
    let mut screen = CatalogFolderScreen::new(&t, SCREEN, store.clone(), Some(snapshot));
    draw(&mut screen, &t, SCREEN);
    assert_eq!(screen.offered_folders(), &[root.clone(), sub.clone()], "only library folders, roots first");
    assert!(!screen.offered_folders().contains(&other));

    // No Books under Settings: the roots alone, from the saved folders.
    let mut screen = CatalogFolderScreen::new(&t, SCREEN, store.clone(), None);
    draw(&mut screen, &t, SCREEN);
    assert_eq!(screen.offered_folders(), std::slice::from_ref(&root), "no snapshot, no subfolders");

    // Default first: choosing it clears the setting.
    store.update_settings(|s| s.catalog_folder = Some(sub.clone())).unwrap();
    let snapshot = Arc::new(crate::library::LibraryIndex {
        books: {
            let mut book = crate::library::selection_tests::book(0);
            book.path = sub.join("a.epub");
            vec![book]
        },
        ..Default::default()
    });
    let mut screen = CatalogFolderScreen::new(&t, SCREEN, store.clone(), Some(snapshot));
    draw(&mut screen, &t, SCREEN);
    let first = screen.row_rect(0);
    let (action, _) = tap(&mut screen, &t, SCREEN, first);
    assert!(matches!(action, Action::Pop));
    assert_eq!(store.settings().catalog_folder, None, "the built-in default");

    // A folder row saves it.
    let snapshot = Arc::new(crate::library::LibraryIndex {
        books: {
            let mut book = crate::library::selection_tests::book(0);
            book.path = sub.join("a.epub");
            vec![book]
        },
        ..Default::default()
    });
    let mut screen = CatalogFolderScreen::new(&t, SCREEN, store.clone(), Some(snapshot));
    draw(&mut screen, &t, SCREEN);
    let third = screen.row_rect(2);
    let (action, _) = tap(&mut screen, &t, SCREEN, third);
    assert!(matches!(action, Action::Pop));
    assert_eq!(store.settings().catalog_folder, Some(sub.clone()));
}

/// The list page: catalogues link to their editor, Add opens a fresh
/// one already saved, and the *Save books to* row opens the choice.
#[test]
fn the_list_links_to_each_catalogue_and_adds_one() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::at(dir.path().join("data"));
    store.update_catalogs(|catalogs| catalogs.push(sample("home"))).unwrap();
    let t = Theme::for_dpi(300);
    let mut page = SettingsPage::new(&t, SCREEN, store.clone(), CatalogsPage::new(env(&store)));
    draw(&mut page, &t, SCREEN);
    assert_eq!(PageId::Catalogs.summary(&store), "1 catalogue");

    // The catalogue's row opens its editor (by name).
    let row = page.control("catalog-0");
    let (Action::Push(mut editor), _) = tap(&mut page, &t, SCREEN, row) else { panic!("a catalogue opens its editor") };
    assert_eq!(editor.name(), "Catalogue");
    draw(editor.as_mut(), &t, SCREEN);
    assert!(matches!(tap(editor.as_mut(), &t, SCREEN, back(&t)).0, Action::Pop));

    // Add catalogue: a new empty one, saved, opened.
    let add = page.control("add");
    let (Action::Push(editor), _) = tap(&mut page, &t, SCREEN, add) else { panic!("Add opens a new catalogue") };
    assert_eq!(editor.name(), "Catalogue");
    assert_eq!(store.catalogs().len(), 2, "the new catalogue is saved");
    assert!(store.catalogs().iter().any(|c| c.url.is_empty() && c.name.is_empty()));

    // Save books to opens the choice page.
    let save_to = page.control("save_to");
    let (Action::Push(mut choice), _) = tap(&mut page, &t, SCREEN, save_to) else { panic!("Save books to") };
    assert_eq!(choice.name(), "Save books to");
    draw(choice.as_mut(), &t, SCREEN);
    assert!(matches!(tap(choice.as_mut(), &t, SCREEN, back(&t)).0, Action::Pop));
}

/// The editor fits every screen like the other pages (the fit sweep's
/// rules, over its own sections): no row leaves the content area or
/// overlaps, and the login row's fields stay inside the margins.
#[test]
fn the_editor_fits_every_screen() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::at(dir.path().join("data"));
    let mut catalog = sample("home");
    catalog.url = "http://192.168.100.200:8080/opds".into();
    store.update_catalogs(|catalogs| catalogs.push(catalog.clone())).unwrap();
    for (w, h, dpi) in crate::ui::fit::SCREENS {
        let (t, screen) = (Theme::for_dpi(dpi), Rect::new(0, 0, w, h));
        let page = CatalogPage::new(&t, screen, env(&store), "home".into());
        let wrapped = SettingsPage::new(&t, screen, store.clone(), page);
        let errors = wrapped.fit_errors(&t, screen);
        assert!(errors.is_empty(), "{w}x{h}: {}", errors.join("\n"));
    }
    // The HTTP warning shows under a plain-HTTP address with a password
    // set, and not without one.
    let warned = |password: &str| {
        let mut with = catalog.clone();
        with.password = password.into();
        store.update_catalogs(|catalogs| *catalogs = vec![with]).unwrap();
        CatalogPage::new(&Theme::for_dpi(300), SCREEN, env(&store), "home".into())
            .sections()
            .iter()
            .flat_map(|s| &s.rows)
            .any(|r| r.id == "http_warning")
    };
    assert!(warned("x"), "a password over plain HTTP warns");
    assert!(!warned(""), "no password, no warning");
}
