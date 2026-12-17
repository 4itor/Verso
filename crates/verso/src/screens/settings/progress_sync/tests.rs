//! The Progress sync and Server pages: the directions save and survive
//! Off, the password saves only as its MD5, switching servers keeps the
//! login, and Test connection and Sync now answer on their pages, Sync now
//! checking the book the reader has open.
use super::server::{Field, halves};
use super::*;
use crate::net::tests::{Reply as NetReply, Server};
use crate::platform::TextInput;
use crate::screens::Screen;
use crate::screens::settings::screen::SettingsPage;
use crate::screens::settings::screen::tests::{back, draw, env, settle, tap, with_cx};
use crate::store::Store;
use crate::sync::service::tests::{Setup, setup_with};
use crate::sync::service::{Reply, SignInStep};
use crate::sync::{Config, Direction, ReadestLogin, WifiRule};
use std::time::Duration;

fn page(store: &Store) -> (Theme, Rect, SettingsPage<ProgressSyncPage>) {
    let (t, screen) = (Theme::for_dpi(300), Rect::new(0, 0, 1272, 1696));
    let mut page = SettingsPage::new(&t, screen, store.clone(), ProgressSyncPage::new(env(store)));
    draw(&mut page, &t, screen);
    (t, screen, page)
}

fn server_page(store: &Store) -> (Theme, Rect, SettingsPage<SyncServerPage>) {
    let (t, screen) = (Theme::for_dpi(300), Rect::new(0, 0, 1272, 1696));
    let mut page = SettingsPage::new(&t, screen, store.clone(), SyncServerPage::new(screen, env(store)));
    draw(&mut page, &t, screen);
    (t, screen, page)
}

fn options_page(store: &Store) -> (Theme, Rect, SettingsPage<SyncOptionsPage>) {
    let (t, screen) = (Theme::for_dpi(300), Rect::new(0, 0, 1272, 1696));
    let mut page = SettingsPage::new(&t, screen, store.clone(), SyncOptionsPage::new(store.clone()));
    draw(&mut page, &t, screen);
    (t, screen, page)
}

/// Whether row `id` is enabled on `page`.
fn enabled<P: Page>(page: &SettingsPage<P>, id: RowId) -> bool {
    let sections = page.page.sections();
    sections.iter().flat_map(|s| &s.rows).find(|r| r.id == id).expect(id).enabled
}

/// The note under row `id`.
fn note<P: Page>(page: &SettingsPage<P>, id: RowId) -> Option<String> {
    let sections = page.page.sections();
    sections.iter().flat_map(|s| &s.rows).find(|r| r.id == id).and_then(|r| r.note.clone())
}

/// Types `text` into the open panel and presses the keyboard's Save; the toast.
fn type_and_save(page: &mut SettingsPage<SyncServerPage>, t: &Theme, screen: Rect, text: &str) -> Option<String> {
    let mut redraw = false;
    with_cx(t, screen, &mut redraw, |cx| {
        assert!(page.on_text_input(&TextInput::Clear, cx));
        assert!(page.on_text_input(&TextInput::Insert(text.into()), cx));
        assert!(page.on_text_input(&TextInput::Submit, cx));
    })
}

#[test]
fn saving_a_password_stores_only_its_md5() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::at(dir.path().join("data"));
    let (t, screen, mut page) = server_page(&store);
    assert_eq!(PageId::SyncServer.summary(&store), "BookOrbit · login not set");

    let password = halves(page.control("login"), &t).1;
    tap(&mut page, &t, screen, password);
    assert!(page.page.has_overlay() && !page.can_auto_turn(), "typed text would be lost");
    let typing = page.page.editing.as_ref().map(|(field, panel)| (*field, panel.field.value()));
    assert_eq!(typing, Some((Field::Password, "")), "the password is never shown again");
    type_and_save(&mut page, &t, screen, "hunter2");
    assert!(!page.page.has_overlay());
    assert_eq!(store.settings().progress_sync.key, "2ab96390c7dbe3439de74d0c9b0b1767");
    let saved = std::fs::read_to_string(dir.path().join("data/settings.json")).unwrap();
    assert!(!saved.contains("hunter2"), "{saved}");

    // An address needs its scheme; a plain HTTP one shows the warning.
    draw(&mut page, &t, screen);
    assert!(!page.row_ids().contains(&"http_warning"));
    let address = page.control("address");
    tap(&mut page, &t, screen, address);
    let toast = type_and_save(&mut page, &t, screen, "sync.example.lan");
    assert_eq!(toast.as_deref(), Some("Start the address with https:// or http://"));
    assert!(page.page.has_overlay(), "kept for fixing");
    type_and_save(&mut page, &t, screen, " http://sync.example.lan:3000 ");
    assert_eq!(store.settings().progress_sync.address, "http://sync.example.lan:3000");
    draw(&mut page, &t, screen);
    assert!(page.row_ids().contains(&"http_warning"));
}

/// Each direction saves on its own, and turning sync Off hides every other
/// row but keeps both directions for turning it On again (§2 of the plan).
#[test]
fn off_hides_the_other_rows_and_keeps_the_directions() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::at(dir.path().join("data"));
    let (t, screen, mut page) = page(&store);
    assert_eq!(page.row_ids(), ["sync"], "Off shows only the Sync row");
    let on = page.control("sync").columns(2, 0)[1];
    tap(&mut page, &t, screen, on);
    draw(&mut page, &t, screen);
    assert_eq!(page.row_ids()[..3], ["sync", "check", "send"]);

    let check_manual = page.control("check").columns(2, 0)[1];
    tap(&mut page, &t, screen, check_manual);
    let sync = store.settings().progress_sync;
    assert_eq!((sync.check, sync.send), (Direction::Manual, Direction::Automatic));
    assert_eq!(PageId::ProgressSync.summary(&store), "BookOrbit · send only");
    draw(&mut page, &t, screen);
    let send_manual = page.control("send").columns(2, 0)[1];
    tap(&mut page, &t, screen, send_manual);
    assert_eq!(store.settings().progress_sync.send, Direction::Manual);
    assert_eq!(PageId::ProgressSync.summary(&store), "BookOrbit · Manual");
    draw(&mut page, &t, screen);
    let check_automatic = page.control("check").columns(2, 0)[0];
    tap(&mut page, &t, screen, check_automatic);
    assert_eq!(PageId::ProgressSync.summary(&store), "BookOrbit · check only");

    draw(&mut page, &t, screen);
    let off = page.control("sync").columns(2, 0)[0];
    tap(&mut page, &t, screen, off);
    draw(&mut page, &t, screen);
    assert_eq!(page.row_ids(), ["sync"]);
    assert_eq!(PageId::ProgressSync.summary(&store), "Off");
    tap(&mut page, &t, screen, on);
    let sync = store.settings().progress_sync;
    assert!(sync.on);
    assert_eq!((sync.check, sync.send), (Direction::Automatic, Direction::Manual), "kept through Off");
}

#[test]
fn switching_presets_keeps_the_login() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::at(dir.path().join("data"));
    let login = Config {
        on: true,
        preset: Preset::BookOrbit,
        address: "https://books.example".into(),
        username: "reader".into(),
        key: "5f4dcc3b5aa765d61d8327deb882cf99".into(),
        ..Config::default()
    };
    store.update_settings(|s| s.progress_sync = login.clone()).unwrap();
    let (t, screen, mut page) = server_page(&store);
    assert_eq!(PageId::SyncServer.summary(&store), "BookOrbit");
    assert!(!page.row_ids().contains(&"send_details"));
    assert!(!page.row_ids().contains(&"send_highlights"), "no highlights for BookOrbit");
    let presets = page.control("preset").columns(PRESETS.len(), 0);
    tap(&mut page, &t, screen, presets[1]);
    assert_eq!(store.settings().progress_sync, Config { preset: Preset::Koreader, ..login.clone() });
    draw(&mut page, &t, screen);
    assert!(!page.row_ids().contains(&"address"), "KOReader's server has its own address");
    assert!(!page.row_ids().contains(&"send_details"));
    assert!(!page.row_ids().contains(&"send_highlights"), "no highlights for KOReader");
    tap(&mut page, &t, screen, presets[4]);
    assert_eq!(store.settings().progress_sync, Config { preset: Preset::Other, ..login });
    draw(&mut page, &t, screen);
    assert!(page.row_ids().contains(&"address"));
    assert!(page.row_ids().contains(&"send_highlights"), "highlights for Other");
    let details = page.control("send_details");
    tap(&mut page, &t, screen, details);
    assert!(store.settings().progress_sync.send_details());
    draw(&mut page, &t, screen);
    tap(&mut page, &t, screen, presets[2]);
    draw(&mut page, &t, screen);
    assert_eq!(store.settings().progress_sync.preset, Preset::CrossPoint);
    let details = page.control("send_details");
    tap(&mut page, &t, screen, details);
    assert!(!store.settings().progress_sync.send_details());
    draw(&mut page, &t, screen);
    tap(&mut page, &t, screen, presets[4]);
    assert!(store.settings().progress_sync.send_details());
}

#[test]
fn test_connection_and_sync_now_answer_on_the_page() {
    let sync = setup_with(Some(Direction::Manual), Box::new(|_, _, _| Ok(None)));
    let store = Store::at(sync.data.clone()).with_sync(sync.service.clone());
    store
        .update_settings(|s| {
            s.progress_sync =
                // The service's login, so its result shows as this login's.
                Config {
                    on: true,
                    check: Direction::Manual,
                    send: Direction::Manual,
                    preset: Preset::Other,
                    username: "reader".into(),
                    key: "5f4d".into(),
                    ..Config::default()
                }
        })
        .unwrap();
    let (t, screen, mut server) = server_page(&store);
    assert!(!server.page.test.enabled, "no address yet");
    store.update_settings(|s| s.progress_sync.address = "https://sync.example".into()).unwrap();
    draw(&mut server, &t, screen);
    assert!(server.page.test.enabled);
    let test = server.page.test.rect();
    tap(&mut server, &t, screen, test);
    assert_eq!(settle(&mut server, &t, screen).as_deref(), Some("Connected"));
    assert_eq!(sync.fake.requests(), ["check"]);
    assert_eq!(note(&server, "test").as_deref(), Some("Connected: the address and login work."));
    // A 401 from BookOrbit points at its own sync login, not the web sign-in.
    server.page.tested = Some(Err(crate::sync::SyncError::Unauthorized));
    assert_eq!(note(&server, "test").as_deref(), Some("Wrong username or password."));
    store.update_settings(|s| s.progress_sync.preset = Preset::BookOrbit).unwrap();
    assert!(note(&server, "test").is_some_and(|n| n.contains("Settings → KOReader in BookOrbit")));
    store.update_settings(|s| s.progress_sync.preset = Preset::Other).unwrap();

    // The reader's open book is checked too.
    sync.service.set_open(sync.book.clone(), 3);
    let (t, screen, mut page) = page(&store);
    let sync_now = page.page.sync_now.rect();
    tap(&mut page, &t, screen, sync_now);
    assert_eq!(settle(&mut page, &t, screen).as_deref(), Some("Synced"));
    assert_eq!(sync.fake.requests(), ["check", "GET a.epub"]);
    assert!(matches!(&sync.service.take_pulls()[..], [Reply::Pulled { generation: 3, .. }]));
    assert_eq!(note(&page, "actions").as_deref(), Some("Synced just now."));
    // "just now" moves on with the clock: the page ticks within a minute and redraws.
    let due = page.deadline().expect("the page ticks while it shows when it synced");
    assert!(due <= Instant::now() + std::time::Duration::from_secs(60));
    // It stays put, so it comes due: one worked out afresh on every call
    // would stay ahead of the clock and never tick.
    std::thread::sleep(std::time::Duration::from_millis(2));
    assert_eq!(page.deadline(), Some(due), "the deadline is stored, not recomputed");
    let mut redraw = false;
    with_cx(&t, screen, &mut redraw, |cx| {
        page.on_tick(cx);
    });
    assert!(redraw);
    store.update_settings(|s| s.progress_sync.username = "other".into()).unwrap();
    let idle = "Sends positions not sent yet and checks the open book.";
    assert_eq!(note(&page, "actions").as_deref(), Some(idle), "another login's result isn't shown");
    assert_eq!(page.deadline(), None, "no time shown, no tick");
}

/// A test in flight when the password is saved never lands: its
/// answer, for the old login, neither toasts nor shows as the new
/// login's result. A fresh test after it still lands.
#[test]
fn a_test_in_flight_when_the_password_is_saved_never_lands() {
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    };
    let gate = Arc::new(AtomicBool::new(false));
    let sync = setup_with(
        Some(Direction::Manual),
        Box::new({
            let gate = gate.clone();
            move |_, _, _| {
                while !gate.load(Ordering::SeqCst) {
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
                Ok(None)
            }
        }),
    );
    let store = Store::at(sync.data.clone()).with_sync(sync.service.clone());
    store
        .update_settings(|s| {
            s.progress_sync = Config {
                on: true,
                check: Direction::Manual,
                send: Direction::Manual,
                preset: Preset::Other,
                address: "https://sync.example".into(),
                username: "reader".into(),
                key: "5f4d".into(),
                ..Config::default()
            }
        })
        .unwrap();
    let (t, screen, mut server) = server_page(&store);
    let test = server.page.test.rect();
    tap(&mut server, &t, screen, test);
    assert_eq!(note(&server, "test").as_deref(), Some("Testing the connection…"), "the test is on its way");

    // Save a new password while it is in flight.
    let password = halves(server.control("login"), &t).1;
    tap(&mut server, &t, screen, password);
    type_and_save(&mut server, &t, screen, "new-password");
    assert_ne!(store.settings().progress_sync.key, "5f4d", "the new password was saved");

    // The old test's answer arrives: discarded, with no toast and no
    // result shown for the new login.
    gate.store(true, Ordering::SeqCst);
    assert_eq!(settle(&mut server, &t, screen), None, "no toast for the old login's answer");
    assert_eq!(
        note(&server, "test").as_deref(),
        Some("Checks the address and login without syncing."),
        "no result for the new login"
    );

    // A fresh test is not stale: it lands as usual.
    draw(&mut server, &t, screen);
    let test = server.page.test.rect();
    tap(&mut server, &t, screen, test);
    assert_eq!(settle(&mut server, &t, screen).as_deref(), Some("Connected"));
    assert_eq!(note(&server, "test").as_deref(), Some("Connected: the address and login work."));
}

/// A 401's note shows while either direction is Automatic: that one waits
/// for a new login. With both Manual, nothing waits.
#[test]
fn the_stopped_note_shows_while_either_direction_is_automatic() {
    use Direction::{Automatic as A, Manual as M};
    let login = Config { address: "https://sync.example".into(), username: "reader".into(), ..Config::default() };
    let status = Status { stopped: Some(login.login()), ..Status::default() };
    for (check, send, stopped) in [(A, M, true), (M, A, true), (M, M, false)] {
        let sync = Config { on: true, check, send, ..login.clone() };
        let note = status_note(Some(&status), &sync, 0, L10n::default());
        assert_eq!(note.starts_with("Wrong username"), stopped, "{check:?} checking, {send:?} sending: {note}");
    }
    // Network errors stay concise rather than embedding raw transport text.
    let net_status = Status {
        last: Some((100, Err(crate::sync::SyncError::Network("dns error: very long transport detail".into())))),
        last_login: Some(login.login()),
        stopped: None,
        ..Default::default()
    };
    let sync = Config { on: true, ..login };
    assert_eq!(
        status_note(Some(&net_status), &sync, 110, L10n::default()),
        "Couldn't reach the server. Tried just now."
    );
}

/// Each option row saves its field, and the link's summary reflects changes.
#[test]
fn sync_options_save_each_field_and_summarize() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::at(dir.path().join("data"));
    let (t, screen, mut page) = options_page(&store);
    assert_eq!(PageId::ProgressSyncOptions.summary(&store), "Default");
    assert!(note(&page, "check_on_wake").is_none());

    let open = page.control("check_on_open");
    tap(&mut page, &t, screen, open);
    assert!(!store.settings().progress_sync.check_on_open);
    assert_eq!(PageId::ProgressSyncOptions.summary(&store), "Wake only");

    draw(&mut page, &t, screen);
    let wake = page.control("check_on_wake");
    tap(&mut page, &t, screen, wake);
    assert!(!store.settings().progress_sync.check_on_wake);
    assert!(
        note(&page, "check_on_wake").as_deref().is_some_and(|n| n.contains("Manual")),
        "both checks off shows the Manual note"
    );

    draw(&mut page, &t, screen);
    let send_15 = page.control("send_every").columns(4, 0)[3];
    tap(&mut page, &t, screen, send_15);
    assert_eq!(store.settings().progress_sync.send_every, 15);

    draw(&mut page, &t, screen);
    let wifi_never = page.control("wifi").columns(5, 0)[0];
    tap(&mut page, &t, screen, wifi_never);
    assert_eq!(store.settings().progress_sync.wifi, WifiRule::Never);
    assert_eq!(PageId::ProgressSyncOptions.summary(&store), "Checks off · every 15 min · Wi-Fi never");

    draw(&mut page, &t, screen);
    tap(&mut page, &t, screen, open);
    draw(&mut page, &t, screen);
    let send_off = page.control("send_every").columns(4, 0)[0];
    tap(&mut page, &t, screen, send_off);
    assert_eq!(PageId::ProgressSyncOptions.summary(&store), "Open only · no reading send · Wi-Fi never");
    for (send_every, wifi, want) in [
        (1, WifiRule::Battery10, "Open only · every 1 min · Wi-Fi 10%+"),
        (5, WifiRule::Battery30, "Open only · Wi-Fi 30%+"),
        (5, WifiRule::Always, "Open only · Wi-Fi always"),
    ] {
        store.update_settings(|s| (s.progress_sync.send_every, s.progress_sync.wifi) = (send_every, wifi)).unwrap();
        assert_eq!(PageId::ProgressSyncOptions.summary(&store), want);
    }
}

/// Disabled states follow the check/send directions and Automatic Wi-Fi, each
/// with a note explaining why; search still reaches the page and its rows.
#[test]
fn sync_options_disabled_states_and_search() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::at(dir.path().join("data"));
    let (t, screen, mut page) = options_page(&store);
    for id in ["check_on_open", "check_on_wake", "send_every", "wifi"] {
        assert!(enabled(&page, id), "{id} enabled by default");
    }

    store
        .update_settings(|s| {
            s.progress_sync.check = Direction::Manual;
            s.progress_sync.send = Direction::Manual;
            s.wifi_auto = false;
        })
        .unwrap();
    draw(&mut page, &t, screen);
    for id in ["check_on_open", "check_on_wake", "send_every", "wifi"] {
        assert!(!enabled(&page, id), "{id} disabled");
    }
    assert!(note(&page, "check_on_wake").as_deref().is_some_and(|n| n.contains("Check the server")));
    assert!(note(&page, "send_every").as_deref().is_some_and(|n| n.contains("Send my position")));
    assert!(note(&page, "wifi").as_deref().is_some_and(|n| n.contains("Automatic Wi-Fi")));

    // Tapping disabled controls leaves settings untouched.
    let open = page.control("check_on_open");
    tap(&mut page, &t, screen, open);
    let wake = page.control("check_on_wake");
    tap(&mut page, &t, screen, wake);
    let send_off = page.control("send_every").columns(4, 0)[0];
    tap(&mut page, &t, screen, send_off);
    let wifi_always = page.control("wifi").columns(5, 0)[4];
    tap(&mut page, &t, screen, wifi_always);
    let sync = store.settings().progress_sync;
    assert!(sync.check_on_open && sync.check_on_wake && sync.send_every == 5 && sync.wifi == WifiRule::Battery20);

    // Settings search reaches Sync options and its rows even while sync is Off.
    let idx = crate::screens::settings::search::index(&t, screen, &env(&store));
    let pages = |q: &str| {
        crate::screens::settings::search::find(&idx, q)
            .into_iter()
            .map(|i| (idx[i].page, idx[i].row))
            .collect::<Vec<_>>()
    };
    assert!(pages("sync options").contains(&(PageId::ProgressSyncOptions, None)));
    assert!(pages("turn wifi on to sync").contains(&(PageId::ProgressSyncOptions, Some("wifi"))));
    assert!(pages("send while reading").contains(&(PageId::ProgressSyncOptions, Some("send_every"))));
}
#[test]
fn send_highlights_switch_saves_per_preset_and_asks_for_a_backfill() {
    use crate::sync::clippings::ClippingsState;
    let dir = tempfile::tempdir().unwrap();
    let store = Store::at(dir.path().join("data"));
    let config = Config {
        on: true,
        preset: Preset::CrossPoint,
        username: "reader".into(),
        key: "5f4d".into(),
        ..Config::default()
    };
    // A backfill already ran for this server, before the service starts.
    ClippingsState { login: config.login().account(), backfilled: true, ..Default::default() }
        .save(&ClippingsState::path(&dir.path().join("data")))
        .unwrap();
    store.update_settings(|s| s.progress_sync = config).unwrap();
    let (t, screen, mut page) = server_page(&store);
    assert!(page.row_ids().contains(&"send_highlights"));
    assert!(
        note(&page, "send_highlights").is_some_and(|n| n.contains("Nothing comes back")),
        "the note says nothing comes back"
    );
    let highlights = page.control("send_highlights");
    tap(&mut page, &t, screen, highlights);
    assert!(store.settings().progress_sync.send_highlights(), "saved for CrossPoint");
    let service = store.sync_started().expect("turning highlights on starts sync");
    assert!(service.wait_idle_for(std::time::Duration::from_secs(5)));
    let state = ClippingsState::load(&ClippingsState::path(&dir.path().join("data"))).unwrap();
    assert!(!state.backfilled, "switching on asks for a backfill again");

    let presets = page.control("preset").columns(PRESETS.len(), 0);
    tap(&mut page, &t, screen, presets[4]);
    assert!(!store.settings().progress_sync.send_highlights(), "not carried to Other");
    draw(&mut page, &t, screen);
    let highlights = page.control("send_highlights");
    tap(&mut page, &t, screen, highlights);
    assert!(store.settings().progress_sync.send_highlights(), "saved for Other");
    let presets = page.control("preset").columns(PRESETS.len(), 0);
    tap(&mut page, &t, screen, presets[2]);
    assert!(store.settings().progress_sync.send_highlights(), "CrossPoint kept its own");

    let presets = page.control("preset").columns(PRESETS.len(), 0);
    tap(&mut page, &t, screen, presets[3]);
    assert!(!store.settings().progress_sync.send_highlights(), "not carried to Readest");
    draw(&mut page, &t, screen);
    assert!(
        note(&page, "send_highlights").is_some_and(|n| n.contains("don't carry over")),
        "Readest's note says notes, colours and edits don't carry over"
    );
    let highlights = page.control("send_highlights");
    tap(&mut page, &t, screen, highlights);
    assert!(store.settings().progress_sync.send_highlights(), "saved for Readest");
    let presets = page.control("preset").columns(PRESETS.len(), 0);
    tap(&mut page, &t, screen, presets[2]);
    assert!(store.settings().progress_sync.send_highlights(), "CrossPoint kept its own");
}

#[test]
fn the_unsupported_note_shows_for_the_server_that_refused_highlights() {
    use crate::sync::clippings::ClippingsState;
    let dir = tempfile::tempdir().unwrap();
    let store = Store::at(dir.path().join("data"));
    let config = Config {
        on: true,
        preset: Preset::CrossPoint,
        username: "reader".into(),
        key: "5f4d".into(),
        ..Config::default()
    };
    ClippingsState { login: config.login().account(), unsupported: true, ..Default::default() }
        .save(&ClippingsState::path(&dir.path().join("data")))
        .unwrap();
    store.update_settings(|s| s.progress_sync = config.clone()).unwrap();
    let (t, screen, mut page) = server_page(&store);
    store.sync();
    let deadline = Instant::now() + std::time::Duration::from_secs(5);
    while !store.sync().status().clippings_unsupported_for(&config) {
        assert!(Instant::now() < deadline, "the service publishes what it loaded");
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let mut redraw = false;
    with_cx(&t, screen, &mut redraw, |cx| page.on_background(cx));
    assert!(redraw, "the note changes while the page is open");
    draw(&mut page, &t, screen);
    assert_eq!(note(&page, "send_highlights").as_deref(), Some("The server doesn't take highlights."));
    let presets = page.control("preset").columns(PRESETS.len(), 0);
    tap(&mut page, &t, screen, presets[4]);
    draw(&mut page, &t, screen);
    assert_eq!(
        note(&page, "send_highlights").as_deref(),
        Some(
            "Sends your highlights and their notes to the server. Nothing comes back, and the server may pass them on to services connected there."
        ),
        "another server's refusal isn't shown"
    );
}

const KEY_ID: &str = "12345678-1234-5678-9abc-def012345678";

fn json_reply(status: u16, body: &str) -> NetReply {
    NetReply::Answer(status, "Content-Type: application/json\r\n".into(), body.as_bytes().to_vec())
}

fn start_body(device_code: &str, user_code: &str, expires_in: u64, interval: u64) -> String {
    serde_json::json!({
        "device_code": device_code,
        "user_code": user_code,
        "verification_uri": "https://web.readest.com/link",
        "expires_in": expires_in,
        "interval": interval,
    })
    .to_string()
}

/// A Readest setup whose Service reads and writes the returned Store's
/// settings through the hooks \`setup_with\` builds (its own config copy),
/// so tests copy the config back after a sign-out clears it.
fn readest_setup(server: &Server, login: Option<ReadestLogin>) -> (Setup, Store) {
    let t = setup_with(None, Box::new(|_, _, _| Ok(None)));
    *t.readest_base.lock().unwrap() = server.base.clone();
    *t.clock.lock().unwrap() = Some(Instant::now());
    let config = {
        let mut config = t.config.lock().unwrap();
        config.preset = Preset::Readest;
        config.readest = login.unwrap_or_default();
        config.clone()
    };
    let store = Store::at(t.data.clone()).with_sync(t.service.clone());
    store.update_settings(|s| s.progress_sync = config).unwrap();
    (t, store)
}

fn copy_config(store: &Store, t: &Setup) {
    let config = t.config.lock().unwrap().clone();
    store.update_settings(|s| s.progress_sync = config).unwrap();
}

#[test]
fn readest_hides_address_and_login_rows_and_shows_details_and_highlights() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::at(dir.path().join("data"));
    store
        .update_settings(|s| {
            s.progress_sync = Config { on: true, preset: Preset::Readest, ..Config::default() };
        })
        .unwrap();
    assert_eq!(PageId::SyncServer.summary(&store), "Readest · login not set");
    let (t, screen, mut page) = server_page(&store);
    let ids = page.row_ids();
    assert!(
        ids.contains(&"preset")
            && ids.contains(&"sign_in")
            && ids.contains(&"send_details")
            && ids.contains(&"send_highlights")
    );
    for hidden in ["address", "login", "test"] {
        assert!(!ids.contains(&hidden), "{hidden} is hidden for Readest");
    }
    assert!(
        note(&page, "send_highlights")
            .as_deref()
            .is_some_and(|n| n.contains("Notes, colours and edits don't carry over")),
        "the note says notes, colours and edits don't carry over"
    );
    assert!(!store.settings().progress_sync.send_highlights(), "highlights off by default for Readest");
    assert!(
        note(&page, "preset").as_deref().is_some_and(|n| n.contains("EPUB") && n.contains("Readest")),
        "the note says EPUB positions and Readest"
    );
    assert!(store.settings().progress_sync.send_details(), "details on by default for Readest");
    let details = page.control("send_details");
    tap(&mut page, &t, screen, details);
    assert!(!store.settings().progress_sync.send_details(), "saved for Readest");
    assert!(!store.settings().progress_sync.send_details.other, "other's choice stays");

    store
        .update_settings(|s| {
            s.progress_sync.readest =
                ReadestLogin { username: "reader@example.com".into(), key: "5f4d".into(), key_id: KEY_ID.into() };
        })
        .unwrap();
    assert_eq!(PageId::SyncServer.summary(&store), "Readest");
    let (t, screen, page) = server_page(&store);
    let ids = page.row_ids();
    assert!(
        ids.contains(&"account")
            && ids.contains(&"test")
            && ids.contains(&"sign_out")
            && ids.contains(&"send_highlights")
    );
    assert!(!ids.contains(&"sign_in"), "nothing to sign in to again while the key works");
    for hidden in ["address", "login"] {
        assert!(!ids.contains(&hidden), "{hidden} is hidden for signed-in Readest");
    }
    assert_eq!(page.control("preset").columns(PRESETS.len(), 0).len(), 5);
    let _ = (t, screen);
}

#[test]
fn readest_sign_in_panel_redraws_only_when_the_step_changes() {
    let server = Server::answering(|r| match (r.method.as_str(), r.path.as_str()) {
        ("POST", "/device/code") => json_reply(200, &start_body("device-secret", "ABCD-EFGH", 600, 5)),
        _ => NetReply::Status(404),
    });
    let (t, store) = readest_setup(&server, None);
    let (theme, screen, mut page) = server_page(&store);
    let mut redraw = false;
    with_cx(&theme, screen, &mut redraw, |cx| page.on_background(cx));
    assert!(!redraw, "nothing changed");
    assert!(!page.page.has_overlay() && !page.page.busy() && page.page.can_auto_turn());

    assert!(t.service.sign_in());
    t.service.wait_idle();
    assert!(matches!(t.service.sign_in_step(), SignInStep::Code { .. }));
    let mut redraw = false;
    with_cx(&theme, screen, &mut redraw, |cx| page.on_background(cx));
    assert!(redraw, "the new code changes the panel");
    let mut same = false;
    with_cx(&theme, screen, &mut same, |cx| page.on_background(cx));
    assert!(!same, "the same step redraws nothing");

    draw(&mut page, &theme, screen);
    assert!(page.page.has_overlay(), "the sign-in panel is shown");
    assert!(page.page.busy() && !page.page.can_auto_turn(), "a turn waits while signing in");
    assert!(page.page.panel_cancel_rect().is_some());

    // Cancel sends CancelSignIn; with no saved login the panel closes to Idle.
    let cancel = page.page.panel_cancel_rect().unwrap();
    tap(&mut page, &theme, screen, cancel);
    t.service.wait_idle();
    assert_eq!(t.service.sign_in_step(), SignInStep::Idle);
    draw(&mut page, &theme, screen);
    assert!(!page.page.has_overlay() && page.page.can_auto_turn());
}

#[test]
fn an_expired_readest_code_offers_try_again() {
    let server = Server::answering(|r| match (r.method.as_str(), r.path.as_str()) {
        ("POST", "/device/code") => json_reply(200, &start_body("device-secret", "ABCD-EFGH", 15, 5)),
        _ => NetReply::Status(404),
    });
    let (t, store) = readest_setup(&server, None);
    assert!(t.service.sign_in());
    t.service.wait_idle();
    assert!(matches!(t.service.sign_in_step(), SignInStep::Code { .. }));
    let base = t.clock.lock().unwrap().unwrap();
    *t.clock.lock().unwrap() = Some(base + Duration::from_secs(20));
    t.service.tick_sign_in();
    assert_eq!(t.service.sign_in_step(), SignInStep::Failed(crate::sync::service::SignInError::Expired));

    let (theme, screen, mut page) = server_page(&store);
    draw(&mut page, &theme, screen);
    assert!(page.page.has_overlay());
    let retry = page.page.panel_retry_rect().expect("Try again on an expired code");
    tap(&mut page, &theme, screen, retry);
    t.service.wait_idle();
    assert!(matches!(t.service.sign_in_step(), SignInStep::Code { .. }));
    assert_eq!(server.paths(), ["/device/code", "/device/code"]);
}

#[test]
fn readest_rebuild_keeps_the_code_while_leaving_or_switching_cancels() {
    let server = Server::answering(|r| match (r.method.as_str(), r.path.as_str()) {
        ("POST", "/device/code") => json_reply(200, &start_body("device-secret", "ABCD-EFGH", 600, 5)),
        _ => NetReply::Status(404),
    });
    let (t, store) = readest_setup(&server, None);
    let start = |t: &Setup| {
        assert!(t.service.sign_in());
        t.service.wait_idle();
        assert!(matches!(t.service.sign_in_step(), SignInStep::Code { .. }));
    };
    let (theme, screen, mut page) = server_page(&store);

    // A rebuild (rotation, interface font or language) quits old screens
    // through `flush(None)` and must keep the code and the sign-in.
    start(&t);
    page.on_quit().unwrap();
    t.service.wait_idle();
    assert!(matches!(t.service.sign_in_step(), SignInStep::Code { .. }), "rebuild left the sign-in");
    let (_, _, rebuilt) = server_page(&store);
    assert!(rebuilt.page.has_overlay() && rebuilt.page.panel_cancel_rect().is_some());

    // Back/leaving the page calls `flush(Some(cx))` and pops from the top
    // bar even while the panel is up.
    start(&t);
    draw(&mut page, &theme, screen);
    let mut redraw = false;
    with_cx(&theme, screen, &mut redraw, |cx| page.page.flush(Some(cx)).unwrap());
    t.service.wait_idle();
    assert_eq!(t.service.sign_in_step(), SignInStep::Idle, "leaving the page cancels");

    start(&t);
    draw(&mut page, &theme, screen);
    let (action, _) = tap(&mut page, &theme, screen, back(&theme));
    assert!(matches!(action, Action::Pop), "the back arrow still leaves the page");
    t.service.wait_idle();
    assert_eq!(t.service.sign_in_step(), SignInStep::Idle, "back cancels");

    // A screen dropped by the app calls `on_leave`.
    start(&t);
    page.on_leave();
    t.service.wait_idle();
    assert_eq!(t.service.sign_in_step(), SignInStep::Idle, "on_leave cancels");

    // Sleep ends it.
    start(&t);
    page.on_sleep();
    t.service.wait_idle();
    assert_eq!(t.service.sign_in_step(), SignInStep::Idle, "sleep cancels");

    // The Top Drawer (to light the QR code), a notice or a prompt over the
    // page doesn't.
    start(&t);
    page.set_covered(true);
    t.service.wait_idle();
    assert!(matches!(t.service.sign_in_step(), SignInStep::Code { .. }), "covering the page keeps the sign-in");

    // Choosing another preset cancels too.
    start(&t);
    let mut redraw = false;
    with_cx(&theme, screen, &mut redraw, |cx| {
        page.page.on_row("preset", RowEvent::Choose(4), cx);
    });
    t.service.wait_idle();
    assert_eq!(store.settings().progress_sync.preset, Preset::Other);
    assert_eq!(t.service.sign_in_step(), SignInStep::Idle, "choosing another preset cancels");
}

#[test]
fn readest_failed_sign_out_offers_sign_out_anyway() {
    let server = Server::answering(|r| match (r.method.as_str(), r.path.as_str()) {
        ("DELETE", _) => NetReply::Status(500),
        _ => NetReply::Status(404),
    });
    let login = ReadestLogin { username: "reader@example.com".into(), key: "saved-key".into(), key_id: KEY_ID.into() };
    let (t, store) = readest_setup(&server, Some(login.clone()));
    let (theme, screen, mut page) = server_page(&store);
    assert!(!page.row_ids().contains(&"sign_out_anyway"));

    let sign_out = page.control("sign_out");
    tap(&mut page, &theme, screen, sign_out);
    assert_eq!(t.service.sign_in_step(), SignInStep::SigningOut);
    t.service.wait_idle();
    assert_eq!(t.service.sign_in_step(), SignInStep::SignOutFailed(crate::sync::service::SignInError::Status(500)));
    assert_eq!(t.config.lock().unwrap().readest, login, "a failed sign-out keeps the login");
    let mut redraw = false;
    with_cx(&theme, screen, &mut redraw, |cx| page.on_background(cx));
    assert!(redraw, "the failed sign-out changes the page");
    draw(&mut page, &theme, screen);
    assert_eq!(note(&page, "sign_out").as_deref(), Some("Readest answered 500"));
    assert!(page.row_ids().contains(&"sign_out_anyway"));
    let anyway = page.control("sign_out_anyway");
    tap(&mut page, &theme, screen, anyway);
    t.service.wait_idle();
    assert_eq!(t.service.sign_in_step(), SignInStep::Idle);
    assert_eq!(t.config.lock().unwrap().readest, ReadestLogin::default());
    assert_eq!(server.paths().len(), 1, "Sign out anyway makes no request");
    copy_config(&store, &t);
    draw(&mut page, &theme, screen);
    assert!(!page.row_ids().contains(&"sign_out_anyway"));
    assert!(page.row_ids().contains(&"sign_in"));
    assert!(!page.row_ids().contains(&"account"));
}

#[test]
fn readest_server_page_fits_every_screen_even_after_failures() {
    let server = Server::answering(|r| match (r.method.as_str(), r.path.as_str()) {
        ("DELETE", _) => NetReply::Status(500),
        _ => NetReply::Status(404),
    });
    let login = ReadestLogin { username: "reader@example.com".into(), key: "saved-key".into(), key_id: KEY_ID.into() };
    let (t, store) = readest_setup(&server, Some(login));
    let (theme, screen, mut page) = server_page(&store);
    let sign_out = page.control("sign_out");
    tap(&mut page, &theme, screen, sign_out);
    t.service.wait_idle();
    assert!(matches!(t.service.sign_in_step(), SignInStep::SignOutFailed(_)));
    let long = crate::sync::SyncError::Network(
        "dns error: failed to lookup address information for very-long-hostname.local.example.com: Name or service not known".into(),
    );
    for &(w, h, dpi) in &crate::ui::fit::SCREENS {
        let screen = Rect::new(0, 0, w, h);
        let theme = Theme::for_dpi(dpi);
        for tested in [long.clone(), crate::sync::SyncError::Unauthorized] {
            let mut page = SettingsPage::new(&theme, screen, store.clone(), SyncServerPage::new(screen, env(&store)));
            page.page.set_tested(Err(tested.clone()));
            let errors = page.fit_errors(&theme, screen);
            assert!(errors.is_empty(), "signed-in failure {tested:?} at {w}x{h}: {errors:#?}");
        }
    }
    store
        .update_settings(|s| s.progress_sync = Config { on: true, preset: Preset::Readest, ..Config::default() })
        .unwrap();
    for &(w, h, dpi) in &crate::ui::fit::SCREENS {
        let screen = Rect::new(0, 0, w, h);
        let theme = Theme::for_dpi(dpi);
        let page = SettingsPage::new(&theme, screen, store.clone(), SyncServerPage::new(screen, env(&store)));
        let errors = page.fit_errors(&theme, screen);
        assert!(errors.is_empty(), "signed-out Readest at {w}x{h}: {errors:#?}");
    }
}

#[test]
fn a_failed_readest_re_sign_in_shows_failed_while_the_old_login_stays() {
    let server = Server::answering(|r| match r.method.as_str() {
        "POST" => NetReply::Status(500),
        _ => NetReply::Status(404),
    });
    let login = ReadestLogin { username: "reader@example.com".into(), key: "saved-key".into(), key_id: KEY_ID.into() };
    let (t, store) = readest_setup(&server, Some(login.clone()));
    let (theme, screen, mut page) = server_page(&store);
    page.page.set_tested(Err(crate::sync::SyncError::Unauthorized));
    let mut redraw = false;
    with_cx(&theme, screen, &mut redraw, |cx| page.on_background(cx));
    draw(&mut page, &theme, screen);
    let sign_in = page.control("sign_in");
    tap(&mut page, &theme, screen, sign_in);
    t.service.wait_idle();
    assert_eq!(t.service.sign_in_step(), SignInStep::Failed(crate::sync::service::SignInError::Status(500)));
    assert_eq!(store.settings().progress_sync.readest, login, "the old login is still saved");
    draw(&mut page, &theme, screen);
    assert!(page.page.has_overlay(), "the failed re-sign-in keeps the panel");
    assert!(page.row_ids().contains(&"account"), "the signed-in rows stay behind it");
    let cancel = page.page.panel_cancel_rect().unwrap();
    tap(&mut page, &theme, screen, cancel);
    t.service.wait_idle();
    assert_eq!(t.service.sign_in_step(), SignInStep::SignedIn);
    draw(&mut page, &theme, screen);
    assert!(!page.page.has_overlay());
    assert!(page.row_ids().contains(&"account") && page.row_ids().contains(&"sign_out"));
}

/// Signing in again after a refused key drops the old key's test result:
/// the new key was never tested, and *Sign in again* goes away.
#[test]
fn signing_in_to_readest_again_forgets_the_old_keys_test() {
    let server = Server::answering(|r| match (r.method.as_str(), r.path.as_str()) {
        ("POST", "/device/code") => json_reply(200, &start_body("device-secret", "ABCD-EFGH", 600, 5)),
        ("POST", "/device/token") => {
            let body = serde_json::json!({"access_token": "new-key", "id": KEY_ID, "username": "reader@example.com"});
            json_reply(200, &body.to_string())
        }
        _ => NetReply::Status(404),
    });
    let login = ReadestLogin { username: "reader@example.com".into(), key: "old-key".into(), key_id: KEY_ID.into() };
    let (t, store) = readest_setup(&server, Some(login));
    let (theme, screen, mut page) = server_page(&store);
    page.page.set_tested(Err(crate::sync::SyncError::Unauthorized));
    let mut redraw = false;
    with_cx(&theme, screen, &mut redraw, |cx| page.on_background(cx));
    draw(&mut page, &theme, screen);
    let sign_in = page.control("sign_in");
    tap(&mut page, &theme, screen, sign_in);
    t.service.wait_idle();
    let base = t.clock.lock().unwrap().unwrap();
    *t.clock.lock().unwrap() = Some(base + Duration::from_secs(6));
    t.service.tick_sign_in();
    assert_eq!(t.service.sign_in_step(), SignInStep::SignedIn);
    copy_config(&store, &t);
    let mut redraw = false;
    with_cx(&theme, screen, &mut redraw, |cx| page.on_background(cx));
    assert!(redraw && !page.row_ids().contains(&"sign_in"), "the new key isn't refused");
    assert_eq!(note(&page, "test").as_deref(), Some("Checks the sign-in without syncing."));
}

#[test]
fn a_401_under_readest_says_readest_signed_this_device_out() {
    let login = ReadestLogin { username: "reader@example.com".into(), key: "saved-key".into(), key_id: KEY_ID.into() };
    let sync = Config { on: true, preset: Preset::Readest, readest: login, ..Config::default() };
    let stopped = Status { stopped: Some(sync.login()), ..Status::default() };
    let l10n = L10n::default();
    let device = crate::platform::device_name();
    let stopped_note = status_note(Some(&stopped), &sync, 0, l10n);
    assert!(stopped_note.starts_with(&format!("Readest signed this {device} out")), "{stopped_note}");
    assert_eq!(
        format::sync_error_for(&crate::sync::SyncError::Unauthorized, Preset::Readest, l10n),
        format!("Readest signed this {device} out")
    );
    assert_eq!(
        format::sync_error_for(&crate::sync::SyncError::Unauthorized, Preset::BookOrbit, l10n),
        "Wrong username or password",
        "the old message stays for the other presets"
    );
    let dir = tempfile::tempdir().unwrap();
    let store = Store::at(dir.path().join("data"));
    store.update_settings(|s| s.progress_sync = sync).unwrap();
    let (t, screen, mut page) = server_page(&store);
    page.page.set_tested(Err(crate::sync::SyncError::Unauthorized));
    let expected = format!("Readest signed this {device} out.");
    assert_eq!(note(&page, "test").as_deref(), Some(expected.as_str()));
    let _ = (t, screen);
}
