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
fn editor(
    server: &Server,
    catalog: &Catalog,
    connects: bool,
    offline: bool,
) -> (SettingsPage<CatalogPage>, Arc<FakeRadio>) {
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
    let screen = CatalogPage::screen_with_service(&t, SCREEN, env, catalog.id.clone(), Some(service));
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
    let page = &screen.page;
    assert_eq!(page.username_field.value(), "reader");
    assert!(page.password_field.value().is_empty(), "the field holds no password");
    assert_eq!(page.password_field.placeholder.as_ref(), "••••••••");

    // The password panel starts empty, whatever is saved.
    let mut cx_screen = screen;
    let t = Theme::for_dpi(300);
    cx_screen.page.edit(Field::Password, &t, cx_screen.page.env.store.l10n());
    let (_, panel) = cx_screen.page.editing.as_ref().unwrap();
    assert!(panel.field.value().is_empty(), "the panel never starts from the saved password");

    // Typing in the panel is masked: dots, never the typed characters,
    // and the caret sits among the dots.
    {
        let (_, panel) = cx_screen.page.editing.as_ref().unwrap();
        assert!(panel.field.masked, "the password panel's field is masked");
    }
    cx_screen.page.apply_input(
        &TextInput::Insert("typed-pass".into()),
        &mut EventCx {
            theme: &t,
            screen: SCREEN,
            l10n: crate::i18n::L10n::default(),
            now: std::time::Instant::now(),
            toast: &mut None,
            forced: &mut vec![],
            needs_redraw: &mut false,
            swipe: &mut None,
            battery: None,
            dark: false,
        },
    );
    {
        let mut text = crate::gfx::TextRenderer::new();
        let (_, panel) = cx_screen.page.editing.as_ref().unwrap();
        assert_eq!(panel.field.value(), "typed-pass", "the value is kept for saving");
        let (_, shown, caret) = panel.field.shown_at(&mut text, t.body, 5000.0);
        assert_eq!(shown.as_ref(), "••••••••••", "ten graphemes, ten dots: {shown}");
        assert_eq!(caret, shown.len(), "the caret sits at the dots' end");
        // Typing grapheme clusters: still dots, caret with them.
        cx_screen.page.apply_input(
            &TextInput::Insert("é👩‍👩‍👧‍👦".into()),
            &mut EventCx {
                theme: &t,
                screen: SCREEN,
                l10n: crate::i18n::L10n::default(),
                now: std::time::Instant::now(),
                toast: &mut None,
                forced: &mut vec![],
                needs_redraw: &mut false,
                swipe: &mut None,
                battery: None,
                dark: false,
            },
        );
        let (_, panel) = cx_screen.page.editing.as_ref().unwrap();
        let (_, shown, caret) = panel.field.shown_at(&mut text, t.body, 5000.0);
        assert_eq!(shown.as_ref(), "••••••••••••", "twelve graphemes, twelve dots: {shown}");
        assert_eq!(caret, shown.len());
    }

    // Saving the panel typed asks for nothing and replaces the password,
    // still never shown.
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
    cx_screen.page.save_field(&mut cx);
    assert!(toast.is_none(), "no toast on a good save");
    assert_eq!(
        find_catalog(&cx_screen.page.env.store, "home").unwrap().password,
        "typed-passé👩‍👩‍👧‍👦",
        "the typed password is saved, shown nowhere"
    );

    // Reopening opens empty again, and saving that empty asks for one
    // and keeps the saved password.
    cx_screen.page.edit(Field::Password, &t, cx_screen.page.env.store.l10n());
    let (_, panel) = cx_screen.page.editing.as_ref().unwrap();
    assert!(panel.field.value().is_empty() && panel.field.masked);
    let mut toast = None;
    let mut cx = EventCx {
        theme: &t,
        screen: SCREEN,
        l10n: crate::i18n::L10n::default(),
        now: std::time::Instant::now(),
        toast: &mut toast,
        forced: &mut vec![],
        needs_redraw: &mut false,
        swipe: &mut None,
        battery: None,
        dark: false,
    };
    cx_screen.page.save_field(&mut cx);
    assert_eq!(toast.as_ref().map(|x| x.text.as_str()), Some("Enter a password"));
    assert_eq!(find_catalog(&cx_screen.page.env.store, "home").unwrap().password, "typed-passé👩‍👩‍👧‍👦");

    // A catalogue with no password shows the word, not dots.
    let mut bare = sample("bare");
    bare.password = String::new();
    let (mut screen, _) = editor(&server, &bare, true, false);
    draw(&mut screen, &t, SCREEN);
    assert_eq!(screen.page.password_field.placeholder.as_ref(), "Password");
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
    let test_rect = screen.control("test");
    let (_, toast) = tap(&mut screen, &t, SCREEN, test_rect);
    assert_eq!(toast, None, "nothing yet: the test is on its way");
    let toast = settle(&mut screen, &t, SCREEN);
    assert_eq!(toast.as_deref(), Some("Connected: the address and login work."));
    assert_eq!(screen.page.tested, Some(Ok(())));
    assert!(!server.paths().is_empty(), "the catalogue was asked");

    // A login refused twice: the wrong-login note.
    let server =
        Server::answering(|_| Http::Answer(401, "WWW-Authenticate: Basic realm=\"catalogue\"\r\n".into(), Vec::new()));
    let mut catalog = sample("home");
    catalog.url = server.url("/opds");
    let (mut screen, _) = editor(&server, &catalog, true, false);
    draw(&mut screen, &t, SCREEN);
    let test_rect = screen.control("test");
    tap(&mut screen, &t, SCREEN, test_rect);
    let toast = settle(&mut screen, &t, SCREEN);
    assert_eq!(toast.as_deref(), Some("Wrong username or password"));
    assert_eq!(screen.page.tested, Some(Err(TestError::Login)));

    // An HTML answer (a login page): not a catalogue.
    let server =
        Server::answering(|_| Http::Answer(200, "Content-Type: text/html\r\n".into(), b"<html>login</html>".to_vec()));
    let mut catalog = sample("home");
    catalog.url = server.url("/opds");
    let (mut screen, _) = editor(&server, &catalog, true, false);
    draw(&mut screen, &t, SCREEN);
    let test_rect = screen.control("test");
    tap(&mut screen, &t, SCREEN, test_rect);
    let toast = settle(&mut screen, &t, SCREEN);
    assert_eq!(toast.as_deref(), Some("This address isn't an OPDS catalog"));
    assert_eq!(screen.page.tested, Some(Err(TestError::NotCatalog)));

    // Nothing listens there (port 1): the server's fault, not the internet's,
    // and the note under the button ends in one full stop.
    let mut catalog = sample("home");
    catalog.url = "http://127.0.0.1:1/opds".into();
    let (mut screen, _) = editor(&server, &catalog, true, false);
    draw(&mut screen, &t, SCREEN);
    let test_rect = screen.control("test");
    tap(&mut screen, &t, SCREEN, test_rect);
    let toast = settle(&mut screen, &t, SCREEN);
    let unreachable = "Couldn't reach the server at this address.";
    assert_eq!(toast.as_deref(), Some(unreachable));
    let sections = screen.page.sections();
    let note = sections.iter().flat_map(|s| &s.rows).find(|r| r.id == "test").and_then(|r| r.note.as_deref());
    assert_eq!(note, Some(unreachable));

    // A real feed mislabelled `text/html` (chitanka.info): the body
    // decides, so it connects.
    let server = Server::answering(|_| Http::Answer(200, "Content-Type: text/html; charset=UTF-8\r\n".into(), feed()));
    let mut catalog = sample("home");
    catalog.url = server.url("/opds");
    let (mut screen, _) = editor(&server, &catalog, true, false);
    draw(&mut screen, &t, SCREEN);
    let test_rect = screen.control("test");
    tap(&mut screen, &t, SCREEN, test_rect);
    settle(&mut screen, &t, SCREEN);
    assert_eq!(screen.page.tested, Some(Ok(())));

    // Wi-Fi off in manual mode: nothing is asked.
    let server = Server::answering(|_| Http::Ok(feed()));
    let mut catalog = sample("home");
    catalog.url = server.url("/opds");
    let (mut screen, _) = editor(&server, &catalog, false, true);
    draw(&mut screen, &t, SCREEN);
    let test_rect = screen.control("test");
    tap(&mut screen, &t, SCREEN, test_rect);
    let toast = settle(&mut screen, &t, SCREEN);
    assert_eq!(
        toast.as_deref(),
        Some(
            format!("Turn it on from the top drawer or {} settings, then retry.", crate::platform::device_name())
                .as_str()
        )
    );
    assert_eq!(screen.page.tested, Some(Err(TestError::WifiOff)));
    assert!(server.paths().is_empty(), "nothing was asked with Wi-Fi off");
}

/// A test in flight when the catalogue is saved (or the editor returns
/// from a screen over it) is forgotten: its reply, asked of the old
/// address and login, never lands on the editor.
#[test]
fn a_test_in_flight_when_the_catalogue_is_saved_never_lands() {
    use std::sync::atomic::{AtomicBool, Ordering};
    let gate = Arc::new(AtomicBool::new(false));
    let server = Server::answering({
        let gate = gate.clone();
        move |_| {
            while !gate.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(5));
            }
            Http::Ok(feed())
        }
    });
    let mut catalog = sample("home");
    catalog.url = server.url("/opds");
    let (mut screen, _) = editor(&server, &catalog, true, false);
    let t = Theme::for_dpi(300);
    draw(&mut screen, &t, SCREEN);
    let test_rect = screen.control("test");
    tap(&mut screen, &t, SCREEN, test_rect);
    assert!(screen.page.testing.is_some(), "the test is on its way");

    // Save a field: the in-flight test is forgotten at once.
    let mut cx = EventCx {
        theme: &t,
        screen: SCREEN,
        l10n: screen.page.env.store.l10n(),
        now: std::time::Instant::now(),
        toast: &mut None,
        forced: &mut vec![],
        needs_redraw: &mut false,
        swipe: &mut None,
        battery: None,
        dark: false,
    };
    screen.page.catalog.name = "Renamed".into();
    assert!(screen.page.persist(&mut cx));
    assert!(screen.page.testing.is_none() && screen.page.tested.is_none(), "the save forgot the test");

    // Even when the old request eventually answers, nothing lands.
    gate.store(true, Ordering::SeqCst);
    let toast = settle(&mut screen, &t, SCREEN);
    assert_eq!(toast, None, "no stale toast: {toast:?}");
    assert_eq!(screen.page.tested, None, "no stale answer on the page");
    assert_eq!(find_catalog(&screen.page.env.store, "home").unwrap().name, "Renamed");

    // Returning likewise: a test asked, then Back from over the editor.
    let gate2 = Arc::new(AtomicBool::new(false));
    let server2 = Server::answering({
        let gate2 = gate2.clone();
        move |_| {
            while !gate2.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(5));
            }
            Http::Ok(feed())
        }
    });
    let mut catalog2 = sample("home2");
    catalog2.url = server2.url("/opds");
    let (mut screen2, _) = editor(&server2, &catalog2, true, false);
    draw(&mut screen2, &t, SCREEN);
    let test_rect2 = screen2.control("test");
    tap(&mut screen2, &t, SCREEN, test_rect2);
    assert!(screen2.page.testing.is_some());
    let mut cx2 = EventCx {
        theme: &t,
        screen: SCREEN,
        l10n: screen2.page.env.store.l10n(),
        now: std::time::Instant::now(),
        toast: &mut None,
        forced: &mut vec![],
        needs_redraw: &mut false,
        swipe: &mut None,
        battery: None,
        dark: false,
    };
    screen2.page.on_return(&mut cx2);
    assert!(screen2.page.testing.is_none(), "the return forgot the test");
    gate2.store(true, Ordering::SeqCst);
    assert_eq!(settle(&mut screen2, &t, SCREEN), None);
    assert_eq!(screen2.page.tested, None);
}

/// Cancelling a field's panel lands a test's reply that arrived
/// behind it: the panel holds `on_background`, so without landing it
/// on cancel the editor would stay on "Testing…" until another wake.
#[test]
fn cancelling_a_panel_lands_a_test_reply_that_arrived_behind_it() {
    use std::sync::atomic::{AtomicBool, Ordering};
    let gate = Arc::new(AtomicBool::new(false));
    let server = Server::answering({
        let gate = gate.clone();
        move |_| {
            while !gate.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(5));
            }
            Http::Ok(feed())
        }
    });
    let mut catalog = sample("home");
    catalog.url = server.url("/opds");
    let (mut screen, _) = editor(&server, &catalog, true, false);
    let t = Theme::for_dpi(300);
    draw(&mut screen, &t, SCREEN);
    let test_rect = screen.control("test");
    tap(&mut screen, &t, SCREEN, test_rect);
    assert!(screen.page.testing.is_some(), "the test is on its way");

    // Open a panel: the reply now arrives behind it, unlanded.
    screen.page.edit(Field::Name, &t, screen.page.env.store.l10n());
    gate.store(true, Ordering::SeqCst);
    // Wait for the worker's reply to reach the mailbox itself: while
    // the panel is open, `on_background` leaves it there.
    let mut arrived = false;
    for _ in 0..1000 {
        arrived = screen.page.test.as_ref().unwrap().mailbox.inner.lock().unwrap().reply.is_some();
        if arrived {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(arrived, "the test answered behind the panel");

    // Cancelling the panel lands it now.
    let cancel = screen.page.editing.as_ref().unwrap().1.cancel.rect();
    let (_, toast) = tap(&mut screen, &t, SCREEN, cancel);
    assert_eq!(toast.as_deref(), Some("Connected: the address and login work."));
    assert_eq!(screen.page.tested, Some(Ok(())));
    assert!(screen.page.testing.is_none(), "no longer testing");
    assert!(screen.page.editing.is_none(), "the panel closed");
}

/// A preset's scheme-only pattern (`http://`) is not an address: *Test
/// connection* stays disabled until something of the reader's own is
/// typed, and a save stores the field empty.
#[test]
fn a_scheme_only_address_cannot_be_tested_and_saves_empty() {
    let server = Server::answering(|_| Http::Ok(feed()));
    let mut catalog = sample("home");
    catalog.url = "http://".into();
    catalog.preset = "calibre".into();
    let (mut screen, _) = editor(&server, &catalog, true, false);
    let t = Theme::for_dpi(300);
    draw(&mut screen, &t, SCREEN);
    assert!(!screen.page.can_test(), "a scheme alone tests nothing");
    assert_eq!(screen.page.catalog.url, "http://", "the field holds only the pattern");
    assert_eq!(screen.page.draft().url, "http://", "the pattern, not an address");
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
    screen.page.catalog.name = "Named".into();
    assert!(screen.page.persist(&mut cx));
    assert_eq!(find_catalog(&screen.page.env.store, "home").unwrap().url, "", "saved empty, not the pattern");
    // With a host typed, the preset's path is added and shown.
    screen.page.catalog.url = "http://10.0.0.5:8080".into();
    assert!(screen.page.persist(&mut cx));
    assert_eq!(screen.page.address_value(), "http://10.0.0.5:8080/opds");
    assert!(server.paths().is_empty(), "nothing was asked");
}

/// Add then an actual edit: the catalogue is saved on that first save,
/// and only then (the editor's `persist` upserts a record that does
/// not exist yet, so one field typed is enough).
#[test]
fn an_added_catalogue_is_saved_on_its_first_edit() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::at(dir.path().join("data"));
    let t = Theme::for_dpi(300);
    let mut page = SettingsPage::new(&t, SCREEN, store.clone(), CatalogsPage::new(env(&store)));
    draw(&mut page, &t, SCREEN);
    let add = page.control("add");
    let (Action::Push(mut editor), _) = tap(&mut page, &t, SCREEN, add) else { panic!("Add") };
    assert!(store.catalogs().is_empty(), "Add alone saves nothing");
    draw(editor.as_mut(), &t, SCREEN);
    // The editor over the unsaved id: typing a name and saving saves it.
    let mut editor_page = CatalogPage::new(&t, SCREEN, env(&store), page.page.pending_new.clone().unwrap());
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
    editor_page.edit(Field::Name, &t, store.l10n());
    editor_page.apply_input(&TextInput::Insert("Home".into()), &mut cx);
    assert!(store.catalogs().is_empty(), "typing alone saves nothing");
    editor_page.save_field(&mut cx);
    assert_eq!(store.catalogs().len(), 1, "the first saved field creates the catalogue");
    assert_eq!(store.catalogs()[0].name, "Home");
    drop(editor);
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
    let store = screen.page.env.store.clone();

    let remove_rect = screen.control("remove");
    tap(&mut screen, &t, SCREEN, remove_rect);
    assert!(screen.page.confirming_remove.is_some(), "asked first");
    draw(&mut screen, &t, SCREEN);
    // Cancel: kept.
    let cancel = screen.page.confirming_remove.as_ref().unwrap().cancel.rect();
    tap(&mut screen, &t, SCREEN, cancel);
    assert!(screen.page.confirming_remove.is_none());
    assert_eq!(find_catalog(&store, "home"), Some(catalog.clone()));

    // Remove: gone, and back to the list.
    let remove_rect = screen.control("remove");
    tap(&mut screen, &t, SCREEN, remove_rect);
    draw(&mut screen, &t, SCREEN);
    let delete = screen.page.confirming_remove.as_ref().unwrap().delete.rect();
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
    // A Kobo's store folder, under the library folder, is never offered.
    let kepub = root.join(".kobo/kepub");
    let _kobo = crate::platform::storage::override_store_books(&kepub);

    let store = Store::at(dir.path().join("data"));
    store.update_settings(|s| s.library_folders = Some(vec![root.clone()])).unwrap();
    let mut book = crate::library::selection_tests::book(0);
    book.path = sub.join("a.epub");
    let mut store_book = crate::library::selection_tests::book(1);
    store_book.path = kepub.join("2edaaf40");
    let snapshot = Arc::new(crate::library::LibraryIndex { books: vec![book, store_book], ..Default::default() });
    // The saved index stays empty: under the old disk read the subfolder
    // would vanish, so offering it proves the snapshot is the source.
    store.save_library(&crate::library::LibraryIndex::default()).unwrap();

    let t = Theme::for_dpi(300);
    let mut screen = CatalogFolderScreen::new(PageId::CatalogFolder, &t, SCREEN, store.clone(), Some(snapshot));
    draw(&mut screen, &t, SCREEN);
    assert_eq!(screen.offered_folders(), &[root.clone(), sub.clone()], "only library folders, roots first");
    assert!(!screen.offered_folders().contains(&other));

    // No Books under Settings: the roots alone, from the saved folders.
    let mut screen = CatalogFolderScreen::new(PageId::CatalogFolder, &t, SCREEN, store.clone(), None);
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
    let mut screen = CatalogFolderScreen::new(PageId::CatalogFolder, &t, SCREEN, store.clone(), Some(snapshot));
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
    let mut screen = CatalogFolderScreen::new(PageId::CatalogFolder, &t, SCREEN, store.clone(), Some(snapshot));
    draw(&mut screen, &t, SCREEN);
    let third = screen.row_rect(2);
    let (action, _) = tap(&mut screen, &t, SCREEN, third);
    assert!(matches!(action, Action::Pop));
    assert_eq!(store.settings().catalog_folder, Some(sub.clone()));
}

/// The list page: catalogues link to their editor, Add opens a fresh
/// one (unsaved until its editor saves a field), and the *Save books
/// to* row opens the choice.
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

    // Add catalogue: a new empty one, opened unsaved — Back without
    // editing creates no shortcut and no record.
    let add = page.control("add");
    let (Action::Push(mut editor), _) = tap(&mut page, &t, SCREEN, add) else { panic!("Add opens a new catalogue") };
    assert_eq!(editor.name(), "Catalogue");
    assert_eq!(store.catalogs().len(), 1, "nothing is saved until the editor saves a field");
    draw(editor.as_mut(), &t, SCREEN);
    assert!(matches!(tap(editor.as_mut(), &t, SCREEN, back(&t)).0, Action::Pop));
    assert_eq!(store.catalogs().len(), 1, "Add then Back leaves no catalogue behind");

    // Save books to opens the choice page.
    let save_to = page.control("save_to");
    let (Action::Push(mut choice), _) = tap(&mut page, &t, SCREEN, save_to) else { panic!("Save books to") };
    assert_eq!(choice.name(), "Save books to");
    // Both pickers draw only their controls over the app's cleared background.
    let presets = CatalogPresetScreen::new(&t, SCREEN, env(&store), "home".into());
    assert!(!choice.fills_canvas() && !presets.fills_canvas());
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

/// Fifty catalogues in both orientations: the list pages (every row
/// reachable, *Save books to* and Add on the last page), the editor
/// fits, and search still finds the list.
#[test]
fn fifty_catalogues_page_in_both_orientations() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::at(dir.path().join("data"));
    let many: Vec<Catalog> = (0..50)
        .map(|i| {
            let mut c = sample(&format!("cat-{i}"));
            c.name = format!("Catalogue {i}");
            c
        })
        .collect();
    store.update_catalogs(|catalogs| *catalogs = many).unwrap();
    // Small: the 6" profile both ways (600x800 at 167 dpi).
    for (w, h) in [(600, 800), (800, 600)] {
        let t = Theme::for_dpi(167);
        let screen = Rect::new(0, 0, w, h);
        let content = screen.split_top(t.top_bar).1.inset(t.margin);
        let mut page = CatalogsPage::new(env(&store));
        let window = page.window(&t, content).expect("fifty catalogues page");
        assert!(window.pages > 1, "{w}x{h}: {} pages", window.pages);
        // Every catalogue is shown on exactly one page, and the last
        // page carries Add (disabled at fifty) and *Save books to*.
        let mut seen: Vec<String> = Vec::new();
        for p in 0..window.pages {
            page.page = p;
            let shown = page.shown(&t, content, screen);
            for row in shown.iter().flat_map(|s| &s.rows) {
                if row.id.starts_with("catalog-") {
                    seen.push(row.label.clone());
                }
            }
            if p + 1 == window.pages {
                let ids: Vec<_> = shown.iter().flat_map(|s| &s.rows).map(|r| r.id).collect();
                assert!(ids.contains(&"add"), "{w}x{h}: Add on the last page");
                assert!(ids.contains(&"save_to"), "{w}x{h}: Save books to shown");
            } else {
                assert!(
                    !page.shown(&t, content, screen).iter().flat_map(|s| &s.rows).any(|r| r.id == "add"),
                    "{w}x{h}: Add only on the last page"
                );
            }
        }
        assert_eq!(seen.len(), 50, "{w}x{h}: every catalogue reachable");
        assert_eq!(seen.first().unwrap(), "Catalogue 0");
        assert_eq!(seen.last().unwrap(), "Catalogue 49");
        // Drawn: rows stay inside the content, clear of the pager strip.
        page.page = 0;
        let mut wrapped = SettingsPage::new(&t, screen, store.clone(), page);
        draw(&mut wrapped, &t, screen);
        let errors = wrapped.fit_errors(&t, screen);
        assert!(errors.is_empty(), "{w}x{h}: {}", errors.join("\n"));
        // A page-turn key reaches the paged Catalogs list.
        let mut redraw = false;
        super::super::screen::tests::with_cx(&t, screen, &mut redraw, |cx| {
            wrapped.on_key(crate::platform::KeyAction::PageNext, cx);
        });
        assert!(redraw, "{w}x{h}: NextPage redraws the Catalogs list");
    }
    // Search finds the Catalogs page (and its rows) with fifty saved.
    let t = Theme::for_dpi(300);
    let index = super::super::search::index(&t, SCREEN, &env(&store));
    let found = super::super::search::find(&index, "catalogs");
    assert!(found.iter().any(|&i| index[i].page == PageId::Catalogs), "the Catalogs list stays searchable at fifty");
}

#[test]
fn catalog_editor_is_a_settings_page_and_receives_keys() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::at(dir.path().join("data"));
    store.update_catalogs(|catalogs| catalogs.push(sample("home"))).unwrap();
    let t = Theme::for_dpi(300);
    let mut editor = CatalogPage::screen(&t, SCREEN, env(&store), "home".into());
    assert_eq!(editor.name(), "Catalogue");
    let mut state = RelayoutState::default();
    editor.relayout_state(&mut state);
    assert_eq!(state.settings, vec![SettingsScreen::Catalog("home".into())]);

    // With an overlay open, `on_key` goes through `SettingsPage::on_key`
    // (rather than being dropped by a manual `Screen` wrapper).
    editor.page.edit(Field::Name, &t, store.l10n());
    draw(&mut editor, &t, SCREEN);
    assert!(!editor.stale);
    let mut redraw = false;
    super::super::screen::tests::with_cx(&t, SCREEN, &mut redraw, |cx| {
        editor.on_key(crate::platform::KeyAction::PageNext, cx);
    });
    assert!(editor.stale, "on_key reaches the catalogue editor's SettingsPage");
}
