//! What holds across Settings: every page fits every screen, the list fits
//! its columns, every page opens from its row and Back returns, pages turn
//! with the screen, and the list's summaries follow the settings.
use std::path::PathBuf;
use std::sync::Arc;

use super::model::RowId;
use super::screen::tests::{back, draw, env, tap};
use super::*;
use crate::screens::Action;
use crate::store::{ProgressStyle, SleepShow, TranslateProvider};
use crate::ui::fit::SCREENS;

fn store(dir: &tempfile::TempDir) -> Store {
    Store::at(dir.path().join("data"))
}

/// What doesn't fit of `page` on `screen`.
fn fit<P: Page>(t: &Theme, screen: Rect, store: &Store, page: P) -> Vec<String> {
    SettingsPage::new(t, screen, store.clone(), page).fit_errors(t, screen)
}

pub(super) fn offer() -> verso_update::check::Offer {
    verso_update::check::Offer {
        version: "99.0.0".parse().unwrap(),
        released: "2026-12-01".into(),
        notes: "Faster page turns.".into(),
        components: vec!["app".into()],
        download: 6_100_000,
        unpacked: 7_000_000,
    }
}

/// Every page in its fullest state: page buttons (on the 300 dpi screens,
/// as only the Voyage and Oasis have them), a motion sensor (there too, as
/// only the Oasis and Scribe 2 have one), two
/// folders with long names, SSH running and reachable, an update and a
/// version to go back to (and Go back without the update), developer
/// mode, many sleep pictures, Translate with DeepL with and without a key.
#[test]
fn every_page_fits_every_screen() {
    use crate::library::sleep::{Pictures, Ready};
    let dir = tempfile::tempdir().unwrap();
    let store = store(&dir).with_page_buttons(true).with_accelerometer(true).with_page_animation(true);
    let folders = ["/mnt/us/documents/Books from the library sale", "/mnt/us/documents/Calibre exports/Fiction"];
    store
        .update_settings(|s| {
            s.library_folders = Some(folders.map(PathBuf::from).to_vec());
            s.developer = true;
            s.sleep_show = SleepShow::Pictures;
        })
        .unwrap();
    let key = Some("12345678-1234-1234-1234-1234567890ab:fx".to_owned());
    let mut errors = Vec::new();
    for &l10n in crate::i18n::locales() {
        store.update_settings(|s| s.language = l10n.code().into()).unwrap();
        for (w, h, dpi) in SCREENS {
            let (t, screen) = (Theme::for_dpi(dpi), Rect::new(0, 0, w, h));
            let env = env(&store);
            let buttons = store.clone().with_page_buttons(dpi >= 300);
            errors.extend(fit(&t, screen, &buttons, reading::ReadingPage::new(super::screen::tests::env(&buttons))));
            errors.extend(fit(&t, screen, &store, reading::PagesPage::new(store.clone())));
            errors.extend(fit(&t, screen, &store, reading::TapZonesPage::new(screen, store.clone())));
            errors.extend(fit(&t, screen, &store, interface::KeyboardLayoutsPage::new(store.clone())));
            let colour = store.clone().with_color(crate::gfx::ColorMode::Color32);
            errors.extend(fit(&t, screen, &colour, reading::HighlightsPage::new(colour.clone())));
            let sensor = store.clone().with_accelerometer(dpi >= 300);
            errors.extend(fit(&t, screen, &sensor, display::DisplayPage::new(super::screen::tests::env(&sensor))));
            errors.extend(fit(&t, screen, &store, interface::InterfacePage::new(env.clone())));
            errors.extend(fit(&t, screen, &store, library::LibraryPage::new(env.clone())));
            errors.extend(fit(&t, screen, &store, library::HomePage::new(env.clone())));
            errors.extend(fit(&t, screen, &store, home_card::HomeCardPage::new(env.clone())));
            errors.extend(fit(&t, screen, &store, library::CoversPage::new(store.clone())));
            errors.extend(fit(&t, screen, &store, library::ProgressBarsPage::new(store.clone())));
            errors.extend(fit(&t, screen, &store, text_files::TextFilesPage::new(&t, screen, store.clone())));
            errors.extend(fit(&t, screen, &store, lookup::LookupPage::new(env.clone())));
            errors.extend(fit(&t, screen, &store, wifi::WifiPage::new(env.clone()).with_reachable_ssh()));
            let mut status = store.updates().status();
            let go_back = Some(("0.2.0".parse().unwrap(), "0.1.0".parse().unwrap()));
            for available in [Some(offer()), None] {
                status.state.available = available;
                let mut updates = updates::UpdatesPage::new(env.clone());
                updates.set_status(status.clone(), go_back.clone());
                errors.extend(fit(&t, screen, &store, updates));
            }
            // An update from a file, and one line for each kind of refused file.
            use verso_update::files::Reason::*;
            let refused = [OlderVersion, NotReleaseZip, NeedsNewer, NotSigned, Damaged]
                .map(|reason| ("verso-10.12.3-kobo-copy-of-the-release-zip.zip", reason));
            status.state.available = None;
            status.file = Some(crate::screens::update::sample_file(&[], &[], &refused));
            let mut updates = updates::UpdatesPage::new(env.clone());
            updates.set_status(status.clone(), go_back.clone());
            errors.extend(fit(&t, screen, &store, updates));
            status.file = None;
            errors.extend(fit(&t, screen, &store, help::HelpPage::new(env.clone())));
            // Its fullest state: the longest readings any supported Kindle gives.
            errors.extend(fit(&t, screen, &store, about::AboutPage::new(env.clone()).with_longest_readings()));
            errors.extend(fit(&t, screen, &store, advanced::AdvancedPage::new(store.clone())));
            // Progress sync, its Server page and Sync options with every row: an
            // http address shows its warning; both checks off shows its note;
            // status notes are checked with both the 401 stop and a long network error.
            let sync = store.clone();
            let sync_cfg = crate::sync::Config {
                on: true,
                check_on_open: false,
                check_on_wake: false,
                preset: crate::sync::Preset::BookOrbit,
                address: "http://192.168.100.200:3000".into(),
                username: "a-long-user-name@example.com".into(),
                key: "5f4dcc3b5aa765d61d8327deb882cf99".into(),
                ..Default::default()
            };
            sync.update_settings(|s| s.progress_sync = sync_cfg.clone()).unwrap();
            let long_net = crate::sync::SyncError::Network(
            "dns error: failed to lookup address information for very-long-hostname.local.example.com: Name or service not known".into(),
        );
            let login = sync_cfg.login();
            let statuses = [
                crate::sync::service::Status { stopped: Some(login.clone()), ..Default::default() },
                crate::sync::service::Status {
                    last: Some((0, Err(long_net.clone()))),
                    last_login: Some(login),
                    stopped: None,
                    ..Default::default()
                },
            ];
            for status in statuses {
                sync.sync().set_status(status);
                errors.extend(fit(&t, screen, &sync, progress_sync::ProgressSyncPage::new(env.clone())));
            }
            sync.sync().set_status(Default::default());
            let mut server = progress_sync::SyncServerPage::new(screen, env.clone());
            server.set_tested(Err(long_net.clone()));
            errors.extend(fit(&t, screen, &sync, server));
            errors.extend(fit(&t, screen, &sync, progress_sync::SyncOptionsPage::new(sync.clone())));
            sync.update_settings(|s| s.progress_sync = Default::default()).unwrap();
            // Readest signed out and signed in (with a long account label and
            // the longest test error).
            let readest = store.clone();
            readest
                .update_settings(|s| {
                    s.progress_sync =
                        crate::sync::Config { on: true, preset: crate::sync::Preset::Readest, ..Default::default() };
                })
                .unwrap();
            errors.extend(fit(
                &t,
                screen,
                &readest,
                progress_sync::SyncServerPage::new(screen, super::screen::tests::env(&readest)),
            ));
            readest
                .update_settings(|s| {
                    s.progress_sync.readest = crate::sync::ReadestLogin {
                        username: "a-very-long-readest-account-name@example.com".into(),
                        key: "5f4dcc3b5aa765d61d8327deb882cf99".into(),
                        key_id: "12345678-1234-5678-9abc-def012345678".into(),
                    };
                })
                .unwrap();
            let mut server = progress_sync::SyncServerPage::new(screen, super::screen::tests::env(&readest));
            server.set_tested(Err(long_net));
            errors.extend(fit(&t, screen, &readest, server));
            errors.extend(fit(&t, screen, &store, dark_mode::DarkModePage::new(store.clone())));
            // Selected, with a long RTL name in the Picture row: the longest
            // untrusted string on the page.
            store
                .update_settings(|s| {
                    s.sleep_order = crate::store::SleepOrder::Selected;
                    s.sleep_picture = Some("صورة-ذات-اسم-عربي-طويل-جداً-للاختبار-في-صف-الصورة-المحددة.png".into());
                })
                .unwrap();
            let mut sleep = sleep::SleepPage::new(super::screen::tests::env(&store));
            let ready = Ready { name: "a.png".into(), path: PathBuf::new(), thumb: PathBuf::new() };
            sleep.pictures = Arc::new(Pictures { ready: vec![ready; 1000], skipped: 1000, subfolders: 0 });
            errors.extend(fit(&t, screen, &store, sleep));
            errors.extend(fit(&t, screen, &store, sleep::SleepOptionsPage::new(super::screen::tests::env(&store))));
            for key in [key.clone(), None] {
                store
                    .update_settings(|s| (s.translate_provider, s.deepl_api_key) = (TranslateProvider::DeepL, key))
                    .unwrap();
                let page = translate::TranslatePage::new(&t, screen, store.clone(), Waker::new(|| {}));
                let translate = SettingsPage::new(&t, screen, store.clone(), page);
                assert!(translate.row_ids().contains(&"transfer"));
                errors.extend(translate.fit_errors(&t, screen));
            }
        }
    }
    // DisplayPage with auto-rotate also fits 6" and 7" Oasis screens (300 dpi;
    // Oasis models have no MediaTek page turn animation).
    let oasis_sensor = store.clone().with_accelerometer(true).with_page_animation(false);
    for (w, h, dpi) in [(1072, 1448, 300), (1448, 1072, 300), (1264, 1680, 300), (1680, 1264, 300)] {
        let (t, screen) = (Theme::for_dpi(dpi), Rect::new(0, 0, w, h));
        errors.extend(fit(
            &t,
            screen,
            &oasis_sensor,
            display::DisplayPage::new(super::screen::tests::env(&oasis_sensor)),
        ));
    }
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}

/// Eight rows in one column held upright everywhere, two on a 6" screen
/// held sideways; every row inside the margins and as high as a list row.
#[test]
fn the_list_fits_one_column_upright() {
    let dir = tempfile::tempdir().unwrap();
    let store = store(&dir);
    for (w, h, dpi) in SCREENS {
        let (t, screen) = (Theme::for_dpi(dpi), Rect::new(0, 0, w, h));
        let mut list = list::SettingsList::new(&t, screen, env(&store));
        draw(&mut list, &t, screen);
        let columns = list.columns();
        if h > w {
            assert_eq!(columns, 1, "{w}x{h}");
        }
        if (w, h) == (800, 600) {
            assert_eq!(columns, 2, "{w}x{h}");
        }
        for i in 0..PageId::CATEGORIES.len() {
            let row = list.row_rect(i);
            assert!(row.y > t.top_bar && row.bottom() <= h - t.margin, "{w}x{h}: row {i} {row:?}");
            assert!(row.h >= t.row, "{w}x{h}: row {i} {row:?}");
        }
    }
}

/// `parent`'s link `row` opens page `id`, whose back arrow pops it.
fn opens<P: Page>(parent: &mut SettingsPage<P>, row: RowId, id: PageId, t: &Theme, screen: Rect) {
    draw(parent, t, screen);
    let rect = parent.control(row);
    let (Action::Push(mut page), _) = tap(parent, t, screen, rect) else { panic!("{row} opens {id:?}") };
    assert_eq!(page.name(), id.log_name());
    draw(page.as_mut(), t, screen);
    assert!(matches!(tap(page.as_mut(), t, screen, back(t)).0, Action::Pop), "{id:?}'s Back");
}

#[test]
fn every_page_opens_from_its_row_and_back_returns() {
    let dir = tempfile::tempdir().unwrap();
    let store = store(&dir);
    let (t, screen) = (Theme::for_dpi(300), Rect::new(0, 0, 1272, 1696));
    let env = env(&store);
    let mut list = list::SettingsList::new(&t, screen, env.clone());
    draw(&mut list, &t, screen);
    for (i, id) in PageId::CATEGORIES.into_iter().enumerate() {
        let row = list.row_rect(i);
        let (Action::Push(mut page), _) = tap(&mut list, &t, screen, row) else { panic!("row {i} opens {id:?}") };
        assert_eq!(page.name(), id.log_name());
        draw(page.as_mut(), &t, screen);
        assert!(matches!(tap(page.as_mut(), &t, screen, back(&t)).0, Action::Pop), "{id:?}'s Back");
    }
    assert!(matches!(tap(&mut list, &t, screen, back(&t)).0, Action::Pop));
    // The deeper pages, from their parents.
    let mut reading = SettingsPage::new(&t, screen, store.clone(), reading::ReadingPage::new(env.clone()));
    opens(&mut reading, "text", PageId::Text, &t, screen);
    opens(&mut reading, "page_layout", PageId::PageLayout, &t, screen);
    opens(&mut reading, "pages", PageId::Pages, &t, screen);
    opens(&mut reading, "tap_zones", PageId::TapZones, &t, screen);
    opens(&mut reading, "highlights", PageId::Highlights, &t, screen);
    let mut display = SettingsPage::new(&t, screen, store.clone(), display::DisplayPage::new(env.clone()));
    opens(&mut display, "interface", PageId::Interface, &t, screen);
    opens(&mut display, "sleep", PageId::SleepScreen, &t, screen);
    // The Sleep page's Pictures row opens its subpage; the Pictures page's
    // Picture row pushes the picker (Pictures + Selected enable it).
    let mut sleep = SettingsPage::new(&t, screen, store.clone(), sleep::SleepPage::new(env.clone()));
    opens(&mut sleep, "pictures", PageId::SleepOptions, &t, screen);
    store
        .update_settings(|s| (s.sleep_show, s.sleep_order) = (SleepShow::Pictures, crate::store::SleepOrder::Selected))
        .unwrap();
    let mut options = SettingsPage::new(&t, screen, store.clone(), sleep::SleepOptionsPage::new(env.clone()));
    opens(&mut options, "picture", PageId::SleepPicture, &t, screen);
    let mut interface = SettingsPage::new(&t, screen, store.clone(), interface::InterfacePage::new(env.clone()));
    opens(&mut interface, "ui_font", PageId::InterfaceFont, &t, screen);
    opens(&mut interface, "dark_mode", PageId::DarkMode, &t, screen);
    opens(&mut interface, "top_drawer", PageId::TopDrawer, &t, screen);
    opens(&mut interface, "keyboard", PageId::KeyboardLayouts, &t, screen);
    let mut lookup = SettingsPage::new(&t, screen, store.clone(), lookup::LookupPage::new(env.clone()));
    opens(&mut lookup, "translate", PageId::Translate, &t, screen);
    let mut help = SettingsPage::new(&t, screen, store.clone(), help::HelpPage::new(env.clone()));
    opens(&mut help, "about", PageId::About, &t, screen);
    draw(&mut help, &t, screen);
    let guide = help.control("guide");
    let (action, _) = tap(&mut help, &t, screen, guide);
    assert!(matches!(action, Action::OpenUserGuide), "Help's guide row asks the app to open the guide");
    let mut library = SettingsPage::new(&t, screen, store.clone(), library::LibraryPage::new(env.clone()));
    opens(&mut library, "folders", PageId::LibraryFolders, &t, screen);
    opens(&mut library, "home", PageId::Home, &t, screen);
    opens(&mut library, "covers", PageId::Covers, &t, screen);
    opens(&mut library, "progress_bars", PageId::ProgressBars, &t, screen);
    opens(&mut library, "text_files", PageId::TextFiles, &t, screen);
    let mut home = SettingsPage::new(&t, screen, store.clone(), library::HomePage::new(env.clone()));
    opens(&mut home, "home_card", PageId::HomeCard, &t, screen);
    store.update_settings(|s| s.progress_sync.on = true).unwrap();
    let mut sync = SettingsPage::new(&t, screen, store.clone(), progress_sync::ProgressSyncPage::new(env.clone()));
    opens(&mut sync, "server", PageId::SyncServer, &t, screen);
    opens(&mut sync, "options", PageId::ProgressSyncOptions, &t, screen);
    for id in PageId::ALL {
        assert_eq!(id.parent().is_none(), PageId::CATEGORIES.contains(&id), "{id:?}");
        // The log names are the English titles, written out.
        assert_eq!(id.title(crate::i18n::L10n::english()), id.log_name(), "{id:?}");
    }
}

/// Every settings screen notes itself for the rebuild after the screen
/// turns (search with its query), and with nothing open or pending lets it
/// happen. (A dialog or
/// pending work holds it: the Wi-Fi, Updates and Translate pages' tests.)
#[test]
fn settings_screens_turn_with_the_screen() {
    let dir = tempfile::tempdir().unwrap();
    let store = store(&dir);
    let (t, screen) = (Theme::for_dpi(167), Rect::new(0, 0, 600, 800));
    let env = env(&store);
    let mut stack = vec![
        SettingsScreen::List,
        SettingsScreen::Search("sleep".into()),
        SettingsScreen::Catalog("cat-1".into()),
        SettingsScreen::CatalogPreset("cat-1".into()),
    ];
    stack.extend(PageId::ALL.map(SettingsScreen::Page));
    let screens = rebuild(&stack, &t, screen, &env);
    let mut state = crate::screens::RelayoutState::default();
    for s in &screens {
        assert!(s.can_auto_turn(), "{}", s.name());
        s.relayout_state(&mut state);
    }
    assert_eq!(state.settings, stack);
    assert_eq!(
        simulator_stack("settings/dark-mode"),
        Some(stack_of(&[PageId::Display, PageId::Interface, PageId::DarkMode]))
    );
    assert_eq!(simulator_stack("settings/text"), Some(stack_of(&[PageId::Reading, PageId::Text])));
    assert_eq!(simulator_stack("settings/page-layout"), Some(stack_of(&[PageId::Reading, PageId::PageLayout])));
    assert_eq!(simulator_stack("settings/tap-zones"), Some(stack_of(&[PageId::Reading, PageId::TapZones])));
    assert_eq!(
        simulator_stack("settings/sleep-options"),
        Some(stack_of(&[PageId::Display, PageId::SleepScreen, PageId::SleepOptions]))
    );
    assert_eq!(
        simulator_stack("settings/sleep-picture"),
        Some(stack_of(&[PageId::Display, PageId::SleepScreen, PageId::SleepOptions, PageId::SleepPicture]))
    );
    assert_eq!(simulator_stack("settings"), Some(vec![SettingsScreen::List]));
    assert_eq!(simulator_stack("settings/search"), Some(vec![SettingsScreen::List, SettingsScreen::Search("".into())]));
    assert_eq!(simulator_stack("settings/nowhere"), None);
}

fn stack_of(pages: &[PageId]) -> Vec<SettingsScreen> {
    [SettingsScreen::List].into_iter().chain(pages.iter().map(|&id| SettingsScreen::Page(id))).collect()
}

#[test]
fn summaries_follow_the_settings() {
    let dir = tempfile::tempdir().unwrap();
    let store = store(&dir);
    let (t, screen) = (Theme::for_dpi(300), Rect::new(0, 0, 1272, 1696));
    let mut list = list::SettingsList::new(&t, screen, env(&store));
    draw(&mut list, &t, screen);
    assert_eq!(list.summary(0), "Literata 10 pt · Standard tap zones · KOReader check");
    let mut zones = SettingsPage::new(&t, screen, store.clone(), reading::TapZonesPage::new(screen, store.clone()));
    draw(&mut zones, &t, screen);
    let halves = zones.control("zones").columns(3, 0)[2];
    tap(&mut zones, &t, screen, halves);
    let corner = zones.control("corner");
    tap(&mut zones, &t, screen, corner);
    let mut needs_redraw = false;
    super::screen::tests::with_cx(&t, screen, &mut needs_redraw, |cx| list.on_background(cx));
    assert!(needs_redraw, "the list sees the change");
    draw(&mut list, &t, screen);
    assert_eq!(list.summary(0), "Literata 10 pt · Halves tap zones · corner tap to bookmark off · KOReader check");
    // Redrawing with unchanged inputs reuses the cached summaries.
    draw(&mut list, &t, screen);
    assert_eq!(list.summary(0), "Literata 10 pt · Halves tap zones · corner tap to bookmark off · KOReader check");
    assert_eq!(PageId::TapZones.summary(&store), "Halves · corner tap to bookmark off");
    let mark = zones.control("reading_mark");
    tap(&mut zones, &t, screen, mark);
    assert!(!store.settings().reading_mark);
    assert_eq!(PageId::TapZones.summary(&store), "Halves · corner tap to bookmark off · reading mark off");
    let rtl_switch = zones.control("rtl_page_turns");
    tap(&mut zones, &t, screen, rtl_switch);
    assert!(!store.settings().rtl_page_turns);
    assert_eq!(
        PageId::TapZones.summary(&store),
        "Halves · corner tap to bookmark off · reading mark off · RTL page turns off"
    );
    assert_eq!(PageId::Text.summary(&store), "Literata · 10 pt");
    // The highlight's colour only where colours show.
    let colour = store.clone().with_color(crate::gfx::ColorMode::Color32);
    assert_eq!(PageId::Highlights.summary(&colour), "Highlight · Yellow");
    store.update_settings(|s| s.highlight.style = crate::annotations::Style::Underline).unwrap();
    assert_eq!(PageId::Highlights.summary(&store), "Underline");
    store
        .update_settings(|s| {
            s.typography.font = "Bookerly".into();
            s.typography.size_pt = 12.0;
        })
        .unwrap();
    assert_eq!(PageId::Text.summary(&store), "Bookerly · 12 pt");
    // A draw after a setting changes invalidates the cached summaries.
    draw(&mut list, &t, screen);
    assert!(list.summary(0).starts_with("Bookerly 12 pt"), "{}", list.summary(0));
    assert_eq!(PageId::PageLayout.summary(&store), "Bottom bar");
    store.update_settings(|s| s.page_layout.top.on = true).unwrap();
    assert_eq!(PageId::PageLayout.summary(&store), "Top & bottom bars");
    store.update_settings(|s| s.page_layout.bottom.on = false).unwrap();
    assert_eq!(PageId::PageLayout.summary(&store), "Top bar");
    store.update_settings(|s| s.page_layout.top.on = false).unwrap();
    assert_eq!(PageId::PageLayout.summary(&store), "Progress line only");
    store.update_settings(|s| s.page_layout.progress = crate::page_layout::ProgressLine::Off).unwrap();
    assert_eq!(PageId::PageLayout.summary(&store), "No bars");
    // Each category's summary starts with a capital, and a deeper page's
    // shows on its parent's link.
    store.update_settings(|s| (s.page_flash, s.dark_mode) = (0, true)).unwrap();
    assert_eq!(PageId::Display.summary(&store), "Portrait · no full refresh · dark mode");
    assert_eq!(PageId::SleepOptions.summary(&store), "Shuffle · Fill · Transparent");
    assert_eq!(PageId::DarkMode.summary(&store), "Balanced");
    assert_eq!(PageId::Advanced.summary(&store), "Light text shaping · hanging punctuation");
    store.update_settings(|s| s.stop_kindle_store = false).unwrap();
    assert_eq!(
        PageId::Advanced.summary(&store),
        "Light text shaping · hanging punctuation · Kindle Store kept running"
    );
    assert_eq!(PageId::Covers.summary(&store), "Stacked covers · series numbers · formats");
    store.update_settings(|s| s.stretch_covers = true).unwrap();
    assert_eq!(PageId::Covers.summary(&store), "Stacked covers · stretched · series numbers · formats");
    assert_eq!(PageId::ProgressBars.summary(&store), "Solid");
    store
        .update_settings(|s| (s.library_progress_style, s.library_progress_by_length) = (ProgressStyle::Dotted, true))
        .unwrap();
    assert_eq!(PageId::ProgressBars.summary(&store), "Dotted · by length");
    assert_eq!(PageId::Home.summary(&store), "Recent books · reading stats");
    store.update_settings(|s| s.home_reading_stats = false).unwrap();
    assert_eq!(PageId::Home.summary(&store), "Recent books");
    store.update_settings(|s| (s.home_recent_books, s.home_reading_stats) = (false, true)).unwrap();
    assert_eq!(PageId::Home.summary(&store), "Reading stats");
    store.update_settings(|s| s.home_reading_stats = false).unwrap();
    assert_eq!(PageId::Home.summary(&store), "Continue reading only");
}

#[test]
fn back_on_pickers_shows_pressed_and_pops_on_lift() {
    use crate::ui::gesture::Gesture;
    let dir = tempfile::tempdir().unwrap();
    let store = store(&dir);
    let (t, screen) = (Theme::for_dpi(300), Rect::new(0, 0, 1272, 1696));
    let env = env(&store);
    let back_rect = super::screen::tests::back(&t);
    let back_pt = back_rect.center();

    let mut pickers: Vec<(&str, Box<dyn Screen>)> = vec![
        ("Language", Box::new(display::LanguageScreen::new(&t, screen, env.clone()))),
        ("InterfaceFont", Box::new(interface::InterfaceFontScreen::new(&t, screen, env.clone()))),
        ("SleepPicture", Box::new(sleep::SleepPictureScreen::new(&t, screen, env.clone()))),
        ("CatalogPreset", Box::new(catalogs::CatalogPresetScreen::new(&t, screen, env.clone(), String::new()))),
        (
            "CatalogFolder",
            Box::new(catalogs::CatalogFolderScreen::new(PageId::CatalogFolder, &t, screen, store.clone(), None)),
        ),
    ];

    for (label, picker) in &mut pickers {
        let before = draw(picker.as_mut(), &t, screen);
        let mut redraw = false;
        let mut action = Action::None;
        super::screen::tests::with_cx(&t, screen, &mut redraw, |cx| {
            action = picker.on_gesture(Gesture::Down(back_pt), cx);
        });
        assert!(matches!(action, Action::None), "{label}: Down should not pop");
        assert!(redraw, "{label}: Down on Back should redraw for pressed feedback");
        let pressed = draw(picker.as_mut(), &t, screen);
        assert_ne!(before.raw(), pressed.raw(), "{label}: Back should draw pressed");

        let mut lift_action = Action::None;
        super::screen::tests::with_cx(&t, screen, &mut redraw, |cx| {
            lift_action = picker.on_gesture(Gesture::Tap(back_pt), cx);
        });
        assert!(matches!(lift_action, Action::Pop), "{label}: Tap on Back should pop");
    }
}
