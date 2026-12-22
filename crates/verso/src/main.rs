//! Verso — a fast, modern e-reader.
//!
//! Simulator only: `--screenshot out.png` renders without a window, saves a
//! grayscale PNG at device size and exits. `--screen books|settings|transfer|downloads|get-dictionaries|catalogs|gallery` picks the
//! start screen (`settings/<page>` opens a settings page over the list, as
//! `settings/dark-mode`); `--tap x,y`, `--press x,y` (finger down, not lifted) and
//! `--swipe x1,y1,x2,y2`, `--key next|prev` (a page-turn button),
//! `--settle` (a second for background work) and `--sleep` (the power
//! button; all repeatable, played in order) run first. `--hold` keeps the
//! headless run going after them until it is stopped (browser captures of
//! the Wi-Fi transfer page).
//! `--device pw6` (or another preset: `basic-167`, `oasis3`, `colorsoft`,
//! `clara-bw`, `libra-colour`, …) picks the simulated Kindle or Kobo, with
//! or without a window (platform/sim_device.rs).
//! `VERSO_WHATS_NEW_FROM=<version>` shows "What's new" since that version.

// The Kobo backend is a stub that refuses to run until the Kobo display
// and input exist (the kobo-support plan, Phases 3 and 4); drop this then.
#![cfg_attr(feature = "kobo", allow(dead_code))]

#[cfg(any(
    all(feature = "desktop", feature = "kindle"),
    all(feature = "desktop", feature = "kobo"),
    all(feature = "kindle", feature = "kobo")
))]
compile_error!("Enable exactly one backend: `desktop` (default), `kindle` or `kobo`.");
#[cfg(not(any(feature = "desktop", feature = "kindle", feature = "kobo")))]
compile_error!("Enable a backend: `desktop` (default), `kindle` or `kobo`.");

mod annotations;
mod app;
mod calibre;
mod clock;
mod dictionary;
mod document;
mod frame_watch;
mod geom;
mod gfx;
mod guide;
mod home_card;
mod i18n;
// Used by the check on open and the bulk import.
#[cfg_attr(not(test), allow(dead_code))]
mod koreader;
mod library;
mod lock;
mod logging;
mod markdown;
mod net;
mod online;
// Only the resolvers and search templates so far; later phases use them.
#[cfg_attr(not(test), allow(dead_code))]
mod opds;
mod page_layout;
mod perf;
mod platform;
mod reader;
mod report;
mod screens;
mod stats;
mod store;
#[allow(dead_code)] // the offer card and the Settings page (Sync now, Test connection) are still to come
mod sync;
mod touch_timeline;
mod transfer;
mod ui;
mod update;

use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};

use app::App;
use geom::Point;
use platform::{Event, RefreshMode, ScriptStep, TextInput};
use screens::Screen;
use ui::gesture::{GestureConfig, GestureDetector};

/// Events handled at most before drawing a frame.
const MAX_BATCH: usize = 64;
/// Longer than this between two looks at input, the UI thread logs that it
/// was busy: it never blocks, so a stall is a bug (or a slow device).
/// Startup, the sleep screen and `run_pending_work` are allowed to take longer.
const STALL: Duration = Duration::from_secs(1);

const fn build_abi() -> &'static str {
    if cfg!(target_env = "musl") {
        if cfg!(target_feature = "crt-static") { "static musl" } else { "musl" }
    } else if cfg!(target_env = "gnu") {
        if cfg!(target_feature = "crt-static") { "static glibc" } else { "glibc" }
    } else {
        "other"
    }
}

fn main() {
    if matches!(std::env::args().nth(1).as_deref(), Some("--version" | "-V")) {
        println!("Verso {} ({}, {})", env!("CARGO_PKG_VERSION"), env!("VERSO_GIT_COMMIT"), build_abi());
        return;
    }
    if std::env::args().nth(1).as_deref() == Some(document::prelayout::ARG) {
        logging::init_tagged("prelayout");
        if let Err(e) = document::prelayout::run_child() {
            log::error!("prelayout: {e:#}");
            std::process::exit(1);
        }
        return;
    }
    if std::env::args().nth(1).as_deref() == Some("--restore-fb-grayscale") {
        if let Some(val) = std::env::args().nth(2).and_then(|s| s.parse::<u8>().ok()) {
            platform::restore_fb_grayscale(val);
        }
        return;
    }
    if std::env::args().nth(1).as_deref() == Some("--restore-fb-rotate") {
        if let Some(val) = std::env::args().nth(2).and_then(|s| s.parse::<u32>().ok()) {
            platform::restore_fb_rotate(val);
        }
        return;
    }
    if std::env::args().nth(1).as_deref() == Some("--wifi-chip") {
        let on = match std::env::args().nth(2).as_deref() {
            Some("on") => true,
            Some("off") => false,
            _ => std::process::exit(2),
        };
        std::process::exit(if platform::wifi_chip(on) { 0 } else { 1 });
    }
    if std::env::args().nth(1).as_deref() == Some("--restore-fb-bpp") {
        if let Some(val) = std::env::args().nth(2).and_then(|s| s.parse::<u32>().ok()) {
            platform::restore_fb_bpp(val);
        }
        return;
    }
    logging::init();
    log::info!(
        "Verso {} ({}, {}) starting (pid={})",
        env!("CARGO_PKG_VERSION"),
        env!("VERSO_GIT_COMMIT"),
        build_abi(),
        std::process::id()
    );
    match run() {
        Ok(0) => {}
        // Everything is saved and dropped; the launcher takes it from here.
        Ok(code) => std::process::exit(code),
        Err(e) => {
            log::error!("{e:#}");
            std::process::exit(1);
        }
    }
}

#[derive(Default)]
struct Options {
    screen: Option<String>,
    screenshot: Option<std::path::PathBuf>,
    script: Vec<ScriptStep>,
    device: Option<String>,
    #[cfg(feature = "desktop")]
    book: Option<std::path::PathBuf>,
}

fn parse_args() -> Result<Options> {
    let mut opts = Options::default();
    let mut args = std::env::args().skip(1);
    let numbers = |s: Option<String>, n: usize, flag: &str| -> Result<Vec<i32>> {
        let s = s.with_context(|| format!("{flag} needs a value"))?;
        let v: Vec<i32> = s
            .split(',')
            .map(|p| p.trim().parse())
            .collect::<Result<_, _>>()
            .with_context(|| format!("{flag} {s:?}: expected {n} comma-separated numbers"))?;
        if v.len() != n {
            bail!("{flag} {s:?}: expected {n} comma-separated numbers");
        }
        Ok(v)
    };
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--screen" => opts.screen = Some(args.next().context("--screen needs a name")?),
            "--screenshot" => opts.screenshot = Some(args.next().context("--screenshot needs a file name")?.into()),
            "--device" => opts.device = Some(args.next().context("--device needs a name, e.g. pw6")?),
            #[cfg(feature = "desktop")]
            "--book" => opts.book = Some(args.next().context("--book needs a file path")?.into()),
            "--text" => {
                opts.script.push(ScriptStep::Text(TextInput::Insert(args.next().context("--text needs text")?)))
            }
            "--edit" => {
                let key = args.next().context("--edit needs a command")?;
                let input = match key.as_str() {
                    "backspace" => TextInput::Backspace,
                    "delete" => TextInput::Delete,
                    "left" => TextInput::Left,
                    "right" => TextInput::Right,
                    "home" => TextInput::Home,
                    "end" => TextInput::End,
                    "clear" => TextInput::Clear,
                    "submit" => TextInput::Submit,
                    "dismiss" => TextInput::Dismiss,
                    _ => bail!("unknown edit command {key:?}"),
                };
                opts.script.push(ScriptStep::Text(input));
            }
            "--key" => {
                let key = args.next().context("--key needs next or prev")?;
                opts.script.push(ScriptStep::Key(match key.as_str() {
                    "next" => platform::KeyAction::PageNext,
                    "prev" => platform::KeyAction::PagePrev,
                    _ => bail!("unknown key {key:?}: expected next or prev"),
                }));
            }
            "--tap" => {
                let v = numbers(args.next(), 2, "--tap")?;
                opts.script.push(ScriptStep::Tap(Point::new(v[0], v[1])));
            }
            "--long-press" => {
                let v = numbers(args.next(), 2, "--long-press")?;
                opts.script.push(ScriptStep::LongPress(Point::new(v[0], v[1])));
            }
            "--hold-drag" => {
                let v = numbers(args.next(), 4, "--hold-drag")?;
                opts.script.push(ScriptStep::HoldDrag(Point::new(v[0], v[1]), Point::new(v[2], v[3])));
            }
            "--press" => {
                let v = numbers(args.next(), 2, "--press")?;
                opts.script.push(ScriptStep::Press(Point::new(v[0], v[1])));
            }
            "--swipe" => {
                let v = numbers(args.next(), 4, "--swipe")?;
                opts.script.push(ScriptStep::Swipe(Point::new(v[0], v[1]), Point::new(v[2], v[3])));
            }
            "--settle" => opts.script.push(ScriptStep::Settle),
            "--sleep" => opts.script.push(ScriptStep::Sleep),
            "--hold" => opts.script.push(ScriptStep::Hold),
            other => bail!("unknown argument {other:?} (see the top of main.rs)"),
        }
    }
    if !opts.script.is_empty() && opts.screenshot.is_none() {
        bail!("scripted input only works with --screenshot");
    }
    Ok(opts)
}

/// The start screens, bottom first: one, or the settings screens up to a
/// page (`settings/<page>`).
fn start_screens(
    name: Option<&str>,
    theme: &ui::theme::Theme,
    rect: geom::Rect,
    worker: std::rc::Rc<document::thread::Worker>,
    store: store::Store,
    net: std::sync::Arc<screens::top_drawer::DrawerWorker>,
) -> Result<Vec<Box<dyn Screen>>> {
    let name = name.unwrap_or("home");
    if let Some(stack) = screens::settings::simulator_stack(name) {
        let env = screens::settings::Env { store, waker: worker.waker(), net, open_book: None, library: None };
        return Ok(screens::settings::rebuild(&stack, theme, rect, &env));
    }
    Ok(vec![match name {
        "gallery" => Box::new(screens::gallery::Gallery::new(theme, rect, worker)),
        "home" | "library" | "books" | "reader" => {
            Box::new(screens::books::Books::with_store(theme, rect, worker, store))
        }
        "catalogs" => {
            // The first catalogue saved, over a Home underneath (Back from
            // the catalogue goes there). With none saved, Home alone.
            let mut stack: Vec<Box<dyn Screen>> =
                vec![Box::new(screens::books::Books::with_store(theme, rect, worker.clone(), store.clone()))];
            if let Some(catalog) = store.catalogs().into_iter().next() {
                stack.push(Box::new(screens::catalog::Catalog::new(theme, rect, store, worker.waker(), catalog)));
            }
            return Ok(stack);
        }
        "transfer" => Box::new(screens::transfer::TransferScreen::new(theme, rect, store, worker.waker())),
        "calibre" => Box::new(screens::calibre::CalibreScreen::new(theme, rect, store, worker.waker())),
        "downloads" => Box::new(screens::downloads::DownloadsScreen::new(theme, rect, store, worker.waker())),
        "get-dictionaries" => {
            Box::new(screens::get_dictionaries::GetDictionaries::new(theme, rect, store, worker.waker()))
        }
        other => bail!(
            "unknown screen {other:?}; try home, library, {}, transfer, calibre, downloads, get-dictionaries, catalogs or gallery",
            screens::settings::simulator_names()
        ),
    }])
}

/// The screens after turning the display or changing the interface font,
/// showing what they showed before.
#[allow(clippy::too_many_arguments)]
fn relayout_screens(
    name: Option<&str>,
    theme: &ui::theme::Theme,
    rect: geom::Rect,
    worker: std::rc::Rc<document::thread::Worker>,
    store: store::Store,
    net: std::sync::Arc<screens::top_drawer::DrawerWorker>,
    state: &screens::RelayoutState,
    kept: Option<screens::books::KeptReader>,
) -> Vec<Box<dyn Screen>> {
    match name.unwrap_or("home") {
        "home" | "library" | "books" | "reader" => {
            screens::books::relayout_stack(state, theme, rect, worker, store, net, kept)
        }
        settings if !state.settings.is_empty() && screens::settings::simulator_stack(settings).is_some() => {
            let env = screens::settings::Env { store, waker: worker.waker(), net, open_book: None, library: None };
            screens::settings::rebuild(&state.settings, theme, rect, &env)
        }
        _ => start_screens(name, theme, rect, worker, store, net).expect("checked at startup"),
    }
}

/// The launcher's exit code for a Kindle Verso doesn't support (already said
/// on screen; the launcher saves a problem report), or `e` itself.
fn unsupported(e: anyhow::Error) -> Result<i32> {
    if e.downcast_ref::<platform::Unsupported>().is_none() {
        return Err(e);
    }
    log::error!("{e:#}");
    Ok(verso_update::launcher::EXIT_UNSUPPORTED)
}

/// Runs Verso; the exit code for the launcher (0, or one a screen asked for).
fn run() -> Result<i32> {
    if std::env::var("VERSO_SEARCH_BENCH").as_deref() == Ok("1") {
        let store = store::Store::new();
        let ranks = store.opened().unwrap_or_default().ranks();
        println!("{}", library::search::benchmark(&store.library(), &ranks));
        return Ok(0);
    }
    if std::env::var("VERSO_GROUPS_BENCH").as_deref() == Ok("1") {
        println!("{}", library::groups::benchmark(5000));
        return Ok(0);
    }
    if std::env::var("VERSO_PREVIEW_BENCH").as_deref() == Ok("1") {
        let store = store::Store::new();
        println!("{}", library::previews::benchmark(&store, &store.library(), &store.library_folders()));
        return Ok(0);
    }
    if std::env::var("VERSO_FONT_BENCH").as_deref() == Ok("1") {
        // Starts the book engine the way the book thread does: with the font
        // list from the last start, or writing it when there is none.
        let started = Instant::now();
        let engine = document::CreEngine::new(document::Paths::for_device(), 300)?;
        println!(
            "fonts: {} faces, engine ready in {:?}, font hash {:08x}",
            engine.fonts().len(),
            started.elapsed(),
            engine.font_hash()
        );
        return Ok(0);
    }
    if std::env::var("VERSO_LANGUAGE_BENCH").as_deref() == Ok("1") {
        println!("{}", library::language::benchmark(&store::Store::new().library()));
        return Ok(0);
    }
    if std::env::var("VERSO_COVER_BENCH").as_deref() == Ok("1") {
        let store = store::Store::new();
        println!("{}", library::covers::benchmark(&store, &store.library()));
        return Ok(0);
    }
    let started = Instant::now();
    let opts = if cfg!(feature = "desktop") { parse_args()? } else { Options::default() };
    let opened = match &opts.screenshot {
        Some(path) => platform::open_headless(path, opts.script.clone(), opts.device.as_deref()),
        None => platform::open(opts.device.as_deref()),
    };
    let mut platform = match opened {
        Ok(platform) => platform,
        Err(e) => return unsupported(e),
    };
    let platform_us = started.elapsed().as_micros();
    // One Store for every screen, so they share preferences and the dictionary service.
    let store = store::Store::new();
    store.replace_old_fonts(|| document::Paths::for_device().font_dirs);
    let settings = store.settings();
    platform.set_dark_refresh(settings.dark_refresh());
    let model = platform.model();
    // Auto-rotate starts the way the device is held, else as saved, on the
    // side its mode keeps (`AutoRotate::pick`).
    let auto_rotate = if model.accelerometer { settings.auto_rotate } else { store::AutoRotate::Off };
    let held = if auto_rotate.is_on() { platform.held_orientation() } else { None };
    let orientation = auto_rotate.pick(held, settings.orientation);
    if orientation != platform::Orientation::Portrait {
        platform.set_orientation(orientation)?;
    }
    platform.set_auto_rotate(auto_rotate.is_on());
    // Auto brightness: no sensor check here (the probe hasn't landed yet;
    // the backend gates on it), and off by default.
    platform.set_auto_brightness(settings.auto_brightness);
    let info = platform.info().clone();
    let store = store
        .with_color(info.color)
        .with_panel(orientation.screen_size(info.width, info.height))
        .with_model_name(model.name.clone())
        .with_page_buttons(model.page_buttons)
        .with_frame_tap(model.frame_tap)
        .with_eclipse_waveforms(model.eclipse_waveforms)
        .with_accelerometer(model.accelerometer)
        .with_keeps_light(model.keeps_light)
        .with_page_animation(model.page_animation);
    store.set_orientation_shown(orientation);
    // Where people put sleep pictures, over USB or the Files tab.
    if let Err(e) = std::fs::create_dir_all(store.sleep_dir()) {
        log::warn!("creating {}: {e}", store.sleep_dir().display());
    }
    let mut session = format!(
        "=== Verso session ===\nversion: {} ({}, {})\norientation: {:?}{}\nscreen: {} {}x{} @ {} dpi",
        env!("CARGO_PKG_VERSION"),
        env!("VERSO_GIT_COMMIT"),
        build_abi(),
        orientation,
        if auto_rotate.is_on() { format!(", auto-rotate {auto_rotate:?}") } else { String::new() },
        info.name,
        info.width,
        info.height,
        info.dpi,
    );
    for line in platform.session_details() {
        session.push('\n');
        session.push_str(&line);
    }
    session.push_str("\n=== end session ===");
    log::info!("{session}");

    let theme = ui::theme::Theme::for_dpi(info.dpi);
    let bounds = geom::Rect::new(0, 0, info.width as i32, info.height as i32);
    let worker = std::rc::Rc::new(document::thread::Worker::new(info.dpi, info.color, platform.waker()));
    let store = store.with_fonts(worker.shared_fonts());
    worker.set_dark(settings.dark_mode);
    let t_screen = Instant::now();
    // Started again after a passcode unlock: what was open before.
    let reopen =
        opts.screen.is_none().then(|| screens::books::resume::take(&platform::storage::paths().temp)).flatten();
    if let Some(state) = &reopen {
        log::info!("reopening after the passcode: book {:?}, library {}", state.open_book, state.library_open);
    }
    let services = app::Services::device(store.clone(), platform.waker());
    let net = services.drawer_worker();
    #[cfg(feature = "desktop")]
    let mut screens: Vec<Box<dyn Screen>> = if let Some(path) = opts.book.clone() {
        let mut books = screens::books::Books::with_store(&theme, bounds, worker.clone(), store.clone());
        books.open_path(path, &theme)?;
        vec![Box::new(books)]
    } else if let Some(state) = &reopen {
        screens::books::relayout_stack(state, &theme, bounds, worker.clone(), store.clone(), net.clone(), None)
    } else {
        start_screens(opts.screen.as_deref(), &theme, bounds, worker.clone(), store.clone(), net.clone())?
    };
    #[cfg(not(feature = "desktop"))]
    let mut screens = match &reopen {
        Some(state) => {
            screens::books::relayout_stack(state, &theme, bounds, worker.clone(), store.clone(), net.clone(), None)
        }
        None => start_screens(opts.screen.as_deref(), &theme, bounds, worker.clone(), store.clone(), net.clone())?,
    };
    let screen_us = t_screen.elapsed().as_micros();
    let t_app = Instant::now();
    let mut app = App::new(&info, theme.clone(), screens.remove(0));
    for screen in screens {
        app.push_screen(screen);
    }
    let app_us = t_app.elapsed().as_micros();
    let t_setup = Instant::now();
    app.set_orientation(orientation);
    app.set_auto_rotate(auto_rotate);
    app.set_auto_brightness(settings.auto_brightness);
    app.set_dark(settings.dark_mode);
    app.set_services(services);
    app.set_net(net.clone());
    app.set_ui_font(settings.ui_font.as_ref());
    // After a rollback, the restored version says why with its first frame.
    if let Some(rollback) = store.updates().rollback() {
        log::info!("showing the rollback note: {:?}", rollback.reason);
        app.show_rollback(screens::update::RollbackSheet::new(
            &theme,
            bounds,
            store.updates(),
            &rollback,
            store.l10n(),
        ));
    }
    let home = matches!(opts.screen.as_deref(), None | Some("home"));
    let setup = home && screens::setup::due(&store.settings());
    // After an update, what's new in it, once; not over first-time setup.
    if let Some(news) = store.updates().whats_new() {
        if setup {
            store.updates().saw_whats_new();
        } else {
            log::info!("showing what's new since {:?}", news.from);
            app.show_notice(app::Notice::WhatsNew(Box::new(screens::update::WhatsNewSheet::after_update(
                &theme,
                bounds,
                store.updates(),
                &news,
                store.l10n(),
            ))));
        }
    }
    app.set_light_range(model.light_range);
    // First-time setup over Home; it shows the untested-model line itself.
    if setup {
        log::info!("showing first-time setup");
        let untested = screens::setup::take_untested(&store, &model);
        app.push_screen(Box::new(screens::setup::SetupScreen::new(
            &theme,
            bounds,
            store.clone(),
            platform.waker(),
            untested,
        )));
    } else if screens::untested::due(&store.settings(), &model) {
        log::info!("showing the untested-model notice: {}", model.name);
        app.show_notice(app::Notice::Untested(Box::new(screens::untested::UntestedSheet::new(
            &theme,
            bounds,
            store.clone(),
            &model,
            store.l10n(),
        ))));
    }
    if let Some(reading) = platform.initial_frontlight() {
        app.set_initial_frontlight(reading);
    }
    // The light can't be read back: set the level Verso kept, else keep the
    // platform's starting one (Nickel's on a Kobo).
    if model.keeps_light {
        let kept = settings.light.map(|k| platform::Frontlight { brightness: k.brightness, warmth: k.warmth });
        if let Some(light) = kept.or(app.frontlight) {
            if let Err(e) = platform.set_frontlight(light) {
                log::error!("{e:#}");
            }
            app.frontlight = platform.frontlight();
        }
    }
    app.set_battery(platform.battery_snapshot("launch"));
    if let Some(connected) = platform.usb_connected() {
        app.on_usb(connected);
    }
    let setup_us = t_setup.elapsed().as_micros();
    log::debug!(
        "startup stage: init platform_us={platform_us} screen_us={screen_us} app_us={app_us} setup_us={setup_us}"
    );
    let mut gestures = GestureDetector::new(GestureConfig::for_dpi(info.dpi));
    app.refresh_all(RefreshMode::Full);
    let mut first_frame = true;
    let mut quit = false;
    let mut perf = perf::SessionPerf::default();
    // When the last finger lifted: a page turn is timed from there.
    let mut last_release: Option<Instant> = None;
    let mut watch = frame_watch::FrameWatch::new(platform::SHARED_SCREEN);
    let mut timeline = touch_timeline::TouchTimeline::default();
    let mut shown_screen = "";
    // When the loop last came back from waiting for input.
    let mut input_seen = Instant::now();

    'main: loop {
        // Before the light: switching the light by its label turns auto
        // brightness off and sends both, and the level is dropped while it's on.
        if let Some(on) = app.auto_brightness_request() {
            platform.set_auto_brightness(on);
        }
        if let Some(level) = app.auto_level_request() {
            platform.set_auto_level(level);
        }
        platform.set_auto_light_shown(app.auto_light_shown());
        if let Some(light) = app.light_request()
            && let Err(e) = platform.set_frontlight(light)
        {
            log::error!("{e:#}");
            app.frontlight = platform.frontlight();
        }
        if let Some(dark) = app.dark_refresh_request() {
            platform.set_dark_refresh(dark);
        }
        if let Some(on) = app.auto_rotate_request() {
            platform.set_auto_rotate(on);
            if on {
                app.seed_held(platform.held_orientation());
            }
        }
        let frame_started = Instant::now();
        let updates = app.frame();
        let frame_us = frame_started.elapsed().as_micros();
        // Taken every frame, so a swipe never outlives the frame that asked.
        let swipe = app.take_swipe();
        if !updates.is_empty() {
            platform.set_next_swipe(swipe);
            let t = Instant::now();
            platform.present(app.canvas(), &updates)?;
            let present_us = t.elapsed().as_micros();
            let save_started = Instant::now();
            app.after_present();
            watch.presented(&updates, t);
            let screen = app.screen_name();
            if screen != shown_screen {
                log::info!("screen: {screen}");
                shown_screen = screen;
            }
            log::debug!("after_present: {:?}", save_started.elapsed());
            log::debug!("presented {} update(s) in {:?}: {updates:?}", updates.len(), t.elapsed());
            let turned = app.take_page_turn();
            timeline.presented(turned, Instant::now());
            if turned && let Some(released) = last_release.take() {
                perf.page_turn(released.elapsed());
            }
            if first_frame {
                log::debug!("startup stage: first frame draw_us={frame_us} present_us={present_us}");
                perf.first_frame(started.elapsed());
                log::info!(
                    "first frame on screen {:?} after start (display request returned; optical completion unmeasured)",
                    started.elapsed()
                );
                first_frame = false;
                // The Kindle's touchscreen opened while this frame drew.
                if let Err(e) = platform.finish_startup() {
                    return unsupported(e);
                }
                // Fonts load now rather than alongside the first frame.
                worker.start();
                // So the first Top Drawer knows whether there's Bluetooth.
                app.probe_net();
                // An SSH server left running (or started by KOReader) gets its
                // name back. After the first frame, so startup isn't delayed.
                let settings = store.settings();
                platform::ssh::advertise(&settings.hostname);
                // In Automatic mode a running server holds Wi-Fi; otherwise
                // Wi-Fi left on at launch goes off after the grace.
                let keeper = store.wifi();
                keeper.keep(platform::ssh::SSH_HOLD, platform::ssh::running());
                keeper.start_grace();
                // A version on trial counts as started a little later.
                update::mark_started_soon();
                // An update download cut short may have left the Kindle
                // kept awake (a file check; rare lipc call).
                store.updates().restore_awake_after_crash();
                // Wi-Fi transfer may have left port 80 open (a file check).
                transfer::cleanup_after_crash(&transfer::Device::current(&store));
                // So may a calibre search, its UDP port.
                calibre::connection::cleanup_after_crash(&calibre::connection::Platform::current(&store));
                // A version the launcher went back from isn't offered again.
                store.updates().note_rollback();
                // The update files scan has a thread of its own; "Check
                // automatically" doesn't apply to it.
                store.updates().scan_files(&platform.waker());
                // The update check reads its files and Wi-Fi on its own thread.
                if settings.check_updates {
                    store.updates().check_on_start(&platform.waker(), platform.battery());
                }
                input_seen = Instant::now();
            }
        }
        if let Some(line) = watch.take_touch_summary() {
            log::info!("{line}");
        }
        // The canvas is as last presented until the next `app.frame()`.
        // When the guard and the timed check fall due together, one look
        // serves both.
        let now = Instant::now();
        let mut guard_check = None;
        if let Some(what) = watch.take_guard_due(now) {
            guard_check = platform.check_frame(app.canvas());
            if let Some(check) = guard_check
                && check.changed > 0
            {
                log::info!("{what}: {check}; drawing it again");
                app.refresh_all(RefreshMode::Ui);
                continue;
            }
        }
        if let Some(what) = watch.take_due(now)
            && let Some(check) = guard_check.or_else(|| platform.check_frame(app.canvas()))
        {
            log::info!("{what}: {check}");
        }
        // After the frame that closed the drawer.
        if app.take_sleep_request() {
            platform.request_sleep();
        }
        if report::log_requested() {
            if let Some(line) = timeline.summary("report", Instant::now()) {
                log::info!("{line}");
            }
            platform.before_report();
            report::platform_logged();
        }
        if quit || app.wants_exit() {
            if app.on_quit() {
                log::info!("exit requested");
                break;
            }
            quit = false;
            continue;
        }
        if let Some((orientation, state)) = app.prepare_orientation() {
            platform.set_orientation(orientation)?;
            let info = platform.info().clone();
            log::info!("screen turned: {}x{}, {orientation:?}, {}", info.width, info.height, state.summary());
            gestures.reset();
            store.set_orientation_shown(orientation);
            let name = opts.screen.as_deref();
            app.relayout(&info, orientation, |theme, rect| {
                relayout_screens(name, theme, rect, worker.clone(), store.clone(), net.clone(), &state, None)
            });
            continue;
        }
        if let Some(state) = app.prepare_rebuild() {
            log::info!("interface font or language changed: {}", state.summary());
            gestures.reset();
            let name = opts.screen.as_deref();
            app.rebuild(|theme, rect, kept| {
                relayout_screens(name, theme, rect, worker.clone(), store.clone(), net.clone(), &state, kept)
            });
            continue;
        }
        if app.has_pending_work() {
            // Its "please wait" frame is on screen now; do the slow part.
            app.run_pending_work();
            input_seen = Instant::now();
            continue;
        }

        if platform.tracks_busy() {
            platform.set_busy(app.busy());
        }
        let deadline = [gestures.next_deadline(), app.deadline(), watch.deadline()].into_iter().flatten().min();
        let mut timeout = deadline.map(|d| d.saturating_duration_since(Instant::now()));
        // Handle everything that's already waiting before drawing, so a fast
        // drag or burst of taps draws once per batch instead of once per report.
        app.begin_batch();
        for _ in 0..MAX_BATCH {
            let busy = input_seen.elapsed();
            if busy > STALL {
                log::warn!("the UI thread was busy {:.1} s without reading input ({shown_screen})", busy.as_secs_f32());
            }
            let event = platform.next_event(timeout)?;
            input_seen = Instant::now();
            match event {
                None => break,
                Some(Event::Background) => app.on_background(),
                Some(Event::TextInput { input, repeat }) => {
                    if !app.on_text_input(&input) {
                        platform.unhandled_text_input(&input, repeat);
                    }
                }
                Some(Event::Key { action, from }) => {
                    log::debug!("{action:?} from {from:?}");
                    // A button press is timed like a lifted finger.
                    last_release = Some(Instant::now());
                    app.on_key(action, from);
                }
                Some(Event::Touch(t)) => {
                    log::trace!("{t:?}");
                    if t.phase == platform::TouchPhase::Up {
                        last_release = Some(t.time);
                    }
                    if let Some(what) = watch.touch(t.phase, t.time) {
                        match platform.check_frame(app.canvas()) {
                            Some(check) => log::info!("{what}: {check}"),
                            None => log::info!("{what}"),
                        }
                    }
                    if let Some(g) = gestures.on_touch(&t) {
                        log::debug!("{g:?}");
                        timeline.gesture(&g, Instant::now());
                        app.on_gesture(g);
                        // A release after a missed timer classifies as a
                        // long press; deliver its release in this same batch.
                        if matches!(t.phase, platform::TouchPhase::Up)
                            && matches!(g, ui::gesture::Gesture::LongPress(_))
                        {
                            app.on_gesture(ui::gesture::Gesture::End(t.pos));
                        }
                    }
                }
                Some(Event::Sleep) => {
                    log::info!("sleep");
                    if let Some(line) = timeline.end("sleep", Instant::now()) {
                        log::info!("{line}");
                    }
                    let sleeping = std::time::Instant::now();
                    perf.sleep();
                    watch.sleep();
                    app.finish_batch();
                    gestures.reset();
                    app.on_sleep();
                    app.draw_sleep_screen();
                    platform.prepare_sleep()?;
                    let rect = app.canvas().bounds();
                    platform.present(app.canvas(), &[platform::Update { rect, mode: RefreshMode::Full }])?;
                    platform.wait_for_complete()?;
                    log::info!("sleep screen on the panel in {} ms", sleeping.elapsed().as_millis());
                    app.after_sleep_present();
                    platform.battery_snapshot("sleep");
                    platform.log_sleep_light(app.frontlight);
                    input_seen = Instant::now();
                }
                Some(Event::Wake) => {
                    log::info!("wake");
                    // Before `resume`, to catch a short flash.
                    platform.log_wake_light(app.frontlight);
                    platform.resume()?;
                    gestures.reset();
                    app.set_battery(platform.battery_snapshot("wake"));
                    app.on_wake();
                    watch.wake();
                    timeline.wake(Instant::now());
                    if let Some(connected) = platform.usb_connected() {
                        app.on_usb(connected);
                    }
                    if store.settings().check_updates {
                        store.updates().check_on_wake(&platform.waker(), platform.battery());
                    }
                }
                Some(Event::WakeRepaint) => {
                    app.schedule_wake_cleanup();
                }
                Some(Event::Passcode) => {
                    // A launcher of protocol 4 shows the PIN dialog and
                    // starts Verso again in the open book; an older one
                    // brings back the Kindle UI, which shows it too.
                    let code = if verso_update::launcher::protocol() >= 4 {
                        let dir = &platform::storage::paths().temp;
                        if let Err(e) = screens::books::resume::save(dir, &app.relayout_state()) {
                            log::warn!("passcode: couldn't note the open book: {e}");
                        }
                        verso_update::launcher::EXIT_PASSCODE
                    } else {
                        0
                    };
                    log::info!("passcode: the Kindle asks for its PIN; leaving for its dialog (exit code {code})");
                    app.on_passcode_exit(code);
                    break 'main;
                }
                Some(Event::PowerChanged) => {
                    app.set_battery(platform.battery());
                    if let Some(connected) = platform.usb_connected()
                        && app.on_usb(connected)
                    {
                        gestures.reset();
                    }
                }
                Some(Event::Usb(connected)) => {
                    app.set_battery(platform.battery());
                    if app.on_usb(platform.usb_connected().unwrap_or(connected)) {
                        gestures.reset();
                    }
                }
                Some(Event::Frontlight(reading)) => app.set_initial_frontlight(reading),
                Some(Event::AutoLight(sample)) => app.on_auto_light(sample),
                Some(Event::AutoBrightnessRefused) => app.on_auto_brightness_refused(),
                Some(Event::LightLevel(level)) => app.on_light_level(level),
                Some(Event::SleepRefused(why)) => app.on_sleep_refused(why),
                Some(Event::Turned(orientation)) => app.on_turned(orientation),
                #[cfg(feature = "desktop")]
                Some(Event::Screenshot) => app.screenshot(),
                Some(Event::Quit) => {
                    if cfg!(feature = "desktop") && opts.screenshot.is_none() {
                        app.request_exit();
                        break;
                    }
                    // Draw what's pending first (screenshots need the last frame).
                    quit = true;
                    break;
                }
            }
            timeout = Some(Duration::ZERO);
        }
        let now = Instant::now();
        if let Some(g) = gestures.on_tick(now) {
            log::debug!("{g:?}");
            timeline.gesture(&g, now);
            app.on_gesture(g);
        }
        app.finish_batch();
        app.on_tick(now);
        // Wi-Fi joined a network for something else (Automatic mode): a due
        // update check runs over it, and progress sync sends what is pending.
        if store.wifi().take_joined() {
            let settings = store.settings();
            if settings.check_updates {
                store.updates().check_on_connect(&platform.waker());
            }
            if settings.progress_sync.on {
                store.sync().send(sync::service::Job::Flush { trigger: sync::service::Trigger::Joined, battery: None });
            }
        }
    }

    if let Some(line) = timeline.end("exit", Instant::now()) {
        log::info!("{line}");
    }
    platform.wait_for_complete()?;
    if !first_frame {
        // Closed cleanly before the started delay ran out: it works.
        update::mark_started();
    }
    log::info!("{}", perf.summary(perf::peak_rss_kib(), platform.failed_refreshes()));
    let code = app.exit_code();
    // Screens let go of Wi-Fi as they close; a switch that starts still finishes.
    drop(app);
    // Quitting queued the open book's page; let the sync thread save it.
    // A request already waiting on the network isn't waited for.
    if let Some(sync) = store.sync_started()
        && !sync.quit(Duration::from_secs(2))
    {
        log::warn!("sync: still busy at exit; a page queued by quitting may not be saved");
    }
    store.wifi().shutdown();
    platform.battery_snapshot("exit");
    log::info!("bye{}", if code == 0 { String::new() } else { format!(" (exit code {code} for the launcher)") });
    Ok(code)
}
