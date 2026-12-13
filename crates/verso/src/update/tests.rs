//! The update check and download end to end against a local HTTP server
//! serving the signed fixtures in `crates/verso-update/testdata` (release
//! 0.3.0: a required `app` and an optional `fonts` that needs app 0.3.0).
use super::*;
use crate::i18n::L10n;
use crate::net::tests::{Reply, Server};
use crate::platform::wifi::Radio;
use crate::platform::wifi::tests::FakeRadio;
use crate::screens::format;
use std::sync::atomic::{AtomicU8, AtomicU64};
use verso_update::InstalledComponent;
use verso_update::stage::{STAGED_DIR, STAGED_FILE, Staged};

const MANIFEST: &[u8] = include_bytes!("../../../verso-update/testdata/latest.json");
const SIG: &str = include_str!("../../../verso-update/testdata/latest.json.minisig");
const SIG_OTHER: &str = include_str!("../../../verso-update/testdata/latest.json.other.minisig");
const SIG_COMMENT: &str = include_str!("../../../verso-update/testdata/latest.json.comment.minisig");
const TEST_KEY: &str = include_str!("../../../verso-update/testdata/test.pub");
const APP_ARCHIVE: &[u8] = include_bytes!("../../../verso-update/testdata/app-0.3.0.tar.gz");
const FONTS_ARCHIVE: &[u8] = include_bytes!("../../../verso-update/testdata/fonts-0.3.0.tar.gz");

const START: u64 = 1_800_000_000;
const HOUR: u64 = 3600;

fn v(s: &str) -> Version {
    s.parse().unwrap()
}

/// A test bench: a temporary storage root, a server, a settable clock and
/// Wi-Fi link.
struct Bench {
    root: tempfile::TempDir,
    server: Server,
    now: Arc<AtomicU64>,
    /// 0 off, 1 connecting, 2 connected.
    link: Arc<AtomicU8>,
    /// The device's keep-awake setting, and every change made to it.
    awake: Arc<Mutex<(bool, Vec<bool>)>>,
    free: Arc<AtomicU64>,
    updates: Arc<Updates>,
}

fn serve(manifest: &[u8], signature: &str) -> Server {
    Server::start(vec![
        ("/latest.json", Reply::Ok(manifest.to_vec())),
        ("/latest.json.minisig", Reply::Ok(signature.as_bytes().to_vec())),
    ])
}

/// The signed release with its archives.
fn serve_release() -> Server {
    Server::start(vec![
        ("/latest.json", Reply::Ok(MANIFEST.to_vec())),
        ("/latest.json.minisig", Reply::Ok(SIG.as_bytes().to_vec())),
        ("/app-0.3.0.tar.gz", Reply::Ranged(APP_ARCHIVE.to_vec())),
        ("/fonts-0.3.0.tar.gz", Reply::Ranged(FONTS_ARCHIVE.to_vec())),
    ])
}

fn bench(server: Server) -> Bench {
    bench_with(server, None)
}

/// In Automatic Wi-Fi mode: the link is the radio's.
fn bench_auto(server: Server, radio: &Arc<FakeRadio>, keeper: &Arc<Keeper>) -> Bench {
    let mut b = bench_with(server, Some(keeper.clone()));
    let radio = radio.clone();
    Arc::get_mut(&mut b.updates).unwrap().device.link = Box::new(move || radio.link());
    b
}

fn bench_with(server: Server, keeper: Option<Arc<Keeper>>) -> Bench {
    let root = tempfile::tempdir().unwrap();
    let now = Arc::new(AtomicU64::new(START));
    let link = Arc::new(AtomicU8::new(2));
    let source = Source { url: server.url("/latest.json"), keys: vec![TEST_KEY.to_owned()] };
    let awake = Arc::new(Mutex::new((false, Vec::new())));
    let free = Arc::new(AtomicU64::new(1 << 40));
    let (clock, wifi, get, set, space) = (now.clone(), link.clone(), awake.clone(), awake.clone(), free.clone());
    let device = Device {
        link: Box::new(move || {
            Ok(match wifi.load(Ordering::Relaxed) {
                0 => Link::Off,
                1 => Link::Connecting,
                _ => Link::Connected,
            })
        }),
        clock: Box::new(move || clock.load(Ordering::Relaxed)),
        kept_awake: Box::new(move || Ok(get.lock().unwrap().0)),
        keep_awake: Box::new(move |on| {
            let mut state = set.lock().unwrap();
            state.0 = on;
            state.1.push(on);
            Ok(())
        }),
        free_space: Box::new(move |_| Ok(space.load(Ordering::Relaxed))),
        wifi: keeper,
    };
    let mut updates =
        Updates::with(Paths::at(root.path().to_owned(), verso_update::Platform::Kindle), source, v("0.1.0"), device);
    let short = Duration::from_millis(500);
    updates.timeouts = Timeouts {
        connect: short,
        total: short,
        idle: short,
        wake_poll: Duration::from_millis(20),
        wake_window: Duration::from_millis(1200),
        wifi: Duration::from_millis(300),
    };
    Bench { root, server, now, link, awake, free, updates: Arc::new(updates) }
}

impl Bench {
    fn install(&self, version: &str, dev: bool, components: &[(&str, &str)]) {
        let installed = Installed {
            format: verso_update::FORMAT,
            version: v(version),
            dev,
            components: components
                .iter()
                .map(|(id, hash)| InstalledComponent {
                    id: id.to_string(),
                    hash: hash.to_string(),
                    install: format!("verso/{id}"),
                    files: vec!["x".into()],
                })
                .collect(),
        };
        let path = self.root.path().join(INSTALLED_PATH);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, serde_json::to_vec(&installed).unwrap()).unwrap();
    }

    /// What `check_now` / `check_on_start` do, on this thread.
    fn check(&self, manual: bool) -> bool {
        assert!(self.updates.begin(manual), "a check is already running");
        self.updates.run(None, false)
    }

    /// What `check_on_start` does with this battery reading, on this thread.
    fn check_daily(&self, battery: Option<Battery>) -> bool {
        let daily = self.updates.may_turn_on(battery);
        assert!(self.updates.begin(false), "a check is already running");
        self.updates.run(None, daily)
    }

    /// What `check_on_wake` does, on this thread.
    fn wake(&self) {
        assert!(self.updates.begin_wake(), "already waiting after a wake");
        self.updates.run_after_wake(&Waker::new(|| {}));
    }

    fn saved(&self) -> State {
        State::parse(&std::fs::read(self.root.path().join(check::STATE_PATH)).unwrap()).unwrap()
    }

    fn note(&self) -> String {
        format::update_status_note(&self.updates.status(), |at| format!("at {}", at - START), L10n::default())
    }
}

impl Updates {
    /// Reads the files again on next use.
    fn forget(&self) {
        self.inner.lock().unwrap().installed = None;
    }
}

fn component_hash(id: &str) -> String {
    Manifest::parse(MANIFEST).unwrap().component(id).unwrap().hash.clone()
}

#[test]
fn finds_an_update_and_saves_it() {
    let b = bench(serve(MANIFEST, SIG));
    assert_eq!(b.note(), "Not checked yet.");
    assert!(b.check(true));
    assert_eq!(b.server.paths(), ["/latest.json", "/latest.json.minisig"]);
    let status = b.updates.status();
    assert!(!status.checking && status.problem.is_none());
    let offer = status.state.available.clone().unwrap();
    // No installed.json: the required app only; the optional fonts aren't installed.
    assert_eq!((offer.version.clone(), offer.components.clone(), offer.download), (v("0.3.0"), vec!["app".into()], 94));
    assert_eq!(offer.notes, "Faster page turns.");
    assert_eq!(b.saved(), status.state);
    assert_eq!(b.saved().checked, Some(START));
    assert_eq!(b.note(), "Verso 0.3.0 is available, a 0.1 MB download. Checked at 0.");
}

#[test]
fn automatic_checks_skip_dev_installs_and_wait_between_checks() {
    let b = bench(serve(MANIFEST, SIG));
    // No installed.json, then a development install: never automatic.
    assert!(!b.check(false));
    b.install("0.1.0", true, &[]);
    b.updates.forget();
    assert!(!b.check(false));
    assert!(b.server.paths().is_empty());
    assert!(b.root.path().join(check::STATE_PATH).metadata().is_err(), "nothing saved");
    // A release install checks, then not again until the next one is due.
    b.install("0.1.0", false, &[]);
    b.updates.forget();
    assert!(b.check(false));
    assert_eq!(b.server.paths().len(), 2);
    b.now.store(START + check::CHECK_EVERY - 1, Ordering::Relaxed);
    assert!(!b.check(false));
    assert_eq!(b.server.paths().len(), 2);
    // Settings can always check.
    assert!(b.check(true));
    assert_eq!(b.server.paths().len(), 4);
    b.now.store(START + 2 * check::CHECK_EVERY - 1, Ordering::Relaxed);
    assert!(b.check(false));
    assert_eq!(b.server.paths().len(), 6);
}

#[test]
fn a_wake_waits_for_wifi_to_reconnect() {
    // Wi-Fi joins a network during the wait.
    let b = bench(serve(MANIFEST, SIG));
    b.install("0.1.0", false, &[]);
    b.link.store(1, Ordering::Relaxed);
    let link = b.link.clone();
    let joined = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(100));
        link.store(2, Ordering::Relaxed);
    });
    b.wake();
    joined.join().unwrap();
    assert!(b.saved().available.is_some());
    assert!(b.updates.inner.lock().unwrap().wake_until.is_none());
    // Not due again: another wake ends at once, without the network.
    b.wake();
    assert_eq!(b.server.paths().len(), 2);

    // Wi-Fi off: no waiting. Never connected: gives up, and no attempt counts.
    for link in [0, 1] {
        let b = bench(serve(MANIFEST, SIG));
        b.install("0.1.0", false, &[]);
        b.link.store(link, Ordering::Relaxed);
        let started = Instant::now();
        b.wake();
        assert_eq!(started.elapsed() < b.updates.timeouts.wake_window, link == 0);
        assert!(b.server.paths().is_empty());
        assert_eq!(b.updates.status().state, State::default());
        assert!(b.updates.begin_wake(), "the next wake waits again");
    }

    // Connected but no answer (a stale address): tried again, and only the
    // last failure in the window counts.
    let b = bench(Server::start(vec![("/latest.json", Reply::Silent)]));
    b.install("0.1.0", false, &[]);
    b.wake();
    assert!(b.server.paths().len() >= 2, "retried");
    assert_eq!(b.saved().error.as_deref(), Some("timeout"));
}

#[test]
fn wifi_off_is_quiet_unless_asked() {
    let b = bench(serve(MANIFEST, SIG));
    b.install("0.1.0", false, &[]);
    for (link, problem, note) in [
        (0, CheckError::WifiOff, "Wi-Fi is off. Turn it on to check."),
        (1, CheckError::NotConnected, "Wi-Fi hasn’t connected to a network yet."),
    ] {
        b.link.store(link, Ordering::Relaxed);
        b.check(false);
        assert_eq!(b.updates.status().problem, None);
        assert_eq!(b.updates.status().state, State::default(), "an automatic check without Wi-Fi isn't an attempt");
        b.check(true);
        assert_eq!(b.updates.status().problem, Some(problem.clone()));
        assert_eq!(b.note(), note);
    }
    assert!(b.server.paths().is_empty(), "never touched the network");
    assert!(b.root.path().join(check::STATE_PATH).metadata().is_err());
    // Asking again clears the problem at once.
    b.link.store(2, Ordering::Relaxed);
    assert!(b.updates.begin(true));
    assert_eq!(b.updates.status().problem, None);
    assert_eq!(b.note(), "Checking…");
    b.updates.run(None, false);
    assert!(b.updates.status().state.available.is_some());
}

#[test]
fn automatic_wifi_turns_on_for_the_daily_check_only_when_due_with_enough_battery() {
    let low = Some(Battery { percent: download::MIN_BATTERY - 1, charging: false });
    let state = |checked: u64| format!(r#"{{"checked":{checked}}}"#);
    let setup = |checked: Option<u64>| {
        let (radio, keeper) = FakeRadio::auto_keeper();
        let b = bench_auto(serve(MANIFEST, SIG), &radio, &keeper);
        b.install("0.1.0", false, &[]);
        if let Some(checked) = checked {
            let path = b.root.path().join(check::STATE_PATH);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, state(checked)).unwrap();
        }
        (radio, keeper, b)
    };
    // Low battery and not charging: Wi-Fi stays off, and it isn't an attempt.
    let (radio, keeper, b) = setup(None);
    assert!(b.check_daily(low));
    assert!(radio.calls().is_empty() && b.server.paths().is_empty());
    assert_eq!(b.updates.status().state, State::default());
    // Charging, or unknown: on, checked, and let go.
    for battery in [Some(Battery { percent: 5, charging: true }), None] {
        let (radio, keeper, b) = setup(None);
        assert!(b.check_daily(battery));
        assert_eq!((radio.calls(), b.server.paths().len()), (vec!["wifi true".to_owned()], 2));
        assert_eq!(b.saved().checked, Some(START));
        assert!(!keeper.held());
    }
    drop((radio, keeper, b));
    // Due under the 6-hour rule but checked within a day: only over Wi-Fi
    // that's already on. A day after the last check, it turns Wi-Fi on.
    let (radio, _keeper, b) = setup(Some(START - check::CHECK_EVERY));
    b.check_daily(None);
    assert!(radio.calls().is_empty() && b.server.paths().is_empty());
    b.now.store(START - check::CHECK_EVERY + DAILY_CHECK, Ordering::Relaxed);
    b.check_daily(None);
    assert_eq!((radio.calls().len(), b.server.paths().len()), (1, 2));
    // Automatic Wi-Fi off: nothing turns Wi-Fi on.
    let b = bench_with(serve(MANIFEST, SIG), Some(Arc::new(Keeper::new(FakeRadio::new(true), false))));
    assert!(!b.updates.may_turn_on(None));
    // No network in time: quiet unless asked, and never an attempt, but
    // Wi-Fi isn't turned on for it again for a day.
    let radio = FakeRadio::new(false);
    let keeper = Arc::new(Keeper::new(radio.clone(), true));
    let b = bench_auto(serve(MANIFEST, SIG), &radio, &keeper);
    b.install("0.1.0", false, &[]);
    b.check_daily(None);
    assert_eq!((radio.calls(), b.updates.status().problem), (vec!["wifi true".to_owned()], None));
    let tried = State { woke_wifi: Some(START), ..State::default() };
    assert_eq!(b.saved(), tried);
    assert!(!b.updates.lock().daily_due(START + DAILY_CHECK - 1));
    assert!(b.updates.lock().daily_due(START + DAILY_CHECK));
    // Settings' check turns it on whatever the battery.
    b.check(true);
    assert_eq!(b.updates.status().problem, Some(CheckError::NoConnection));
    assert!(b.server.paths().is_empty());
    assert_eq!(b.updates.status().state, tried);
}

#[test]
fn wifi_joining_for_another_hold_runs_a_due_check() {
    let (radio, keeper) = FakeRadio::auto_keeper();
    let b = bench_auto(serve(MANIFEST, SIG), &radio, &keeper);
    b.install("0.1.0", false, &[]);
    assert!(!keeper.take_joined());
    let lookup = keeper.hold("a lookup");
    lookup.wait_connected(Duration::from_secs(5)).unwrap();
    assert!(keeper.take_joined());
    assert!(!keeper.take_joined(), "once per connect");
    // What `check_on_connect` does: due under the 6-hour rule, over Wi-Fi
    // that's on, held while it runs. The default route can still be missing.
    radio.routeless.store(2, Ordering::SeqCst);
    assert!(b.check(false));
    assert_eq!(radio.routeless.load(Ordering::SeqCst), 0, "waited for the route");
    assert_eq!(b.server.paths().len(), 2);
    assert_eq!(radio.calls(), ["wifi true"]);
    // Not due again.
    b.now.store(START + check::CHECK_EVERY - 1, Ordering::Relaxed);
    assert!(!b.check(false));
    assert_eq!(b.server.paths().len(), 2);
    drop(lookup);

    // Settings asks while such a check finds Wi-Fi off: it turns Wi-Fi on.
    let (radio, keeper) = FakeRadio::auto_keeper();
    let mut b = bench_auto(serve(MANIFEST, SIG), &radio, &keeper);
    b.install("0.1.0", false, &[]);
    let updates = Arc::new(std::sync::OnceLock::<std::sync::Weak<Updates>>::new());
    let (read, asks) = (radio.clone(), updates.clone());
    Arc::get_mut(&mut b.updates).unwrap().device.link = Box::new(move || {
        if let Some(updates) = asks.get().and_then(std::sync::Weak::upgrade) {
            assert!(!updates.begin(true), "joins the running check");
        }
        read.link()
    });
    updates.set(Arc::downgrade(&b.updates)).unwrap();
    assert!(b.check(false));
    assert_eq!((b.updates.status().problem, radio.calls()), (None, vec!["wifi true".to_owned()]));
    assert_eq!(b.server.paths().len(), 2);
}

#[test]
fn bad_signatures_are_refused_and_keep_the_last_offer() {
    let good = bench(serve(MANIFEST, SIG));
    good.check(true);
    let offer = good.updates.status().state.available.clone();
    assert!(offer.is_some());
    let tampered = String::from_utf8(MANIFEST.to_vec()).unwrap().replace("Faster", "Fastest");
    for (manifest, signature) in [(MANIFEST, SIG_OTHER), (MANIFEST, SIG_COMMENT), (tampered.as_bytes(), SIG)] {
        let b = bench(serve(manifest, signature));
        // Start from the good check's saved state.
        let path = b.root.path().join(check::STATE_PATH);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::copy(good.root.path().join(check::STATE_PATH), &path).unwrap();
        b.now.store(START + HOUR, Ordering::Relaxed);
        b.check(true);
        let state = b.saved();
        assert_eq!(state.error.as_deref(), Some("unsigned"));
        assert_eq!((state.checked, state.attempted), (Some(START), Some(START + HOUR)));
        assert_eq!(state.available, offer, "a refused manifest changes nothing");
        assert_eq!(b.note(), "Tried at 3600: The release isn’t signed by Verso, so it was ignored. Last checked at 0.");
    }
}

#[test]
fn downgrades_and_replays_are_not_offered() {
    // The same or an older release than installed: up to date.
    for installed in ["0.3.0", "0.4.0"] {
        let b = bench(serve(MANIFEST, SIG));
        b.install(installed, false, &[]);
        b.check(true);
        assert_eq!(b.saved().available, None);
        assert_eq!(b.note(), "Up to date. Checked at 0.");
    }
    // Newer than installed, but older than a release seen before.
    let b = bench(serve(MANIFEST, SIG));
    let path = b.root.path().join(check::STATE_PATH);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, br#"{"newest_seen":"0.4.0"}"#).unwrap();
    b.check(true);
    assert_eq!(b.saved().error.as_deref(), Some("stale"));
    assert_eq!(b.saved().available, None);
}

#[test]
fn minimum_app_version_and_skipped_versions() {
    // The app unchanged but the installed fonts changed: the new fonts
    // need app 0.3.0, and the app would stay 0.1.0.
    let b = bench(serve(MANIFEST, SIG));
    b.install("0.2.0", false, &[("app", &component_hash("app")), ("fonts", "old")]);
    b.check(true);
    assert_eq!(b.saved().error.as_deref(), Some("needs-newer"));
    // With the app changing too, both are offered together.
    let b = bench(serve(MANIFEST, SIG));
    b.install("0.2.0", false, &[("app", "old"), ("fonts", "old")]);
    let path = b.root.path().join(check::STATE_PATH);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, br#"{"skipped":["0.3.0","0.1.0"]}"#).unwrap();
    b.check(true);
    let state = b.saved();
    assert_eq!(state.available.unwrap().components, ["app", "fonts"]);
    assert_eq!(state.skipped, [v("0.3.0")], "skips at or below the installed release are dropped");
    assert_eq!(b.note(), "Verso 0.3.0 is available, a 0.1 MB download. You skipped it. Checked at 0.");
}

#[test]
fn network_failures_are_saved_as_codes() {
    let silent = Server::start(vec![("/latest.json", Reply::Silent)]);
    let b = bench(silent);
    let started = Instant::now();
    b.check(true);
    assert!(started.elapsed() < Duration::from_secs(3), "{:?}", started.elapsed());
    assert_eq!(b.saved().error.as_deref(), Some("timeout"));
    assert_eq!(b.saved().checked, None);
    assert_eq!(b.note(), "Tried at 0: The update server took too long to answer.");

    let b = bench(Server::start(vec![]));
    b.check(true);
    assert_eq!(b.saved().error.as_deref(), Some("not-found"));

    let b = bench(Server::start(vec![("/latest.json", Reply::Ok(vec![b' '; MAX_MANIFEST_BYTES + 1]))]));
    b.check(true);
    assert_eq!(b.saved().error.as_deref(), Some("too-large"));
    assert_eq!(b.server.paths(), ["/latest.json"], "no signature fetched after a failure");
}

#[test]
fn saved_failure_codes_read_back_and_older_sentences_are_unknown() {
    let all = [
        CheckFailure::WifiOff,
        CheckFailure::NotConnected,
        CheckFailure::NoConnection,
        CheckFailure::Timeout,
        CheckFailure::Unreachable,
        CheckFailure::Tls,
        CheckFailure::NotFound,
        CheckFailure::Status(503),
        CheckFailure::TooLarge,
        CheckFailure::Insecure,
        CheckFailure::Download,
        CheckFailure::NoKeys,
        CheckFailure::NeedsNewer,
        CheckFailure::Manifest,
        CheckFailure::Unsigned,
        CheckFailure::Stale,
        CheckFailure::Unread,
        CheckFailure::Unknown,
    ];
    for failure in all {
        assert_eq!(CheckFailure::parse(&failure.code()), failure, "{}", failure.code());
    }
    // A state.json from before the codes: its English sentence still loads.
    let old = br#"{"attempted": 5, "error": "The update server took too long to answer."}"#;
    let state = State::parse(old).unwrap();
    assert_eq!(CheckFailure::parse(state.error.as_deref().unwrap()), CheckFailure::Unknown);
}

#[test]
fn one_check_at_a_time() {
    let b = bench(serve(MANIFEST, SIG));
    assert!(b.updates.begin(false));
    assert!(!b.updates.begin(true), "joins the running check");
    assert_eq!(b.note(), "Checking…");
    // The running automatic check now counts as asked for: it runs even
    // though this is a development install.
    assert!(b.updates.run(None, false));
    assert!(b.updates.status().state.available.is_some());
    assert!(b.updates.begin(false));
}

#[test]
fn each_platform_reads_its_own_manifest() {
    for (configured, kindle, kobo) in [
        (None, "https://updates.verso-reader.app/latest.json", "https://updates.verso-reader.app/kobo/latest.json"),
        (Some("http://localhost:8000/"), "http://localhost:8000/latest.json", "http://localhost:8000/kobo/latest.json"),
        (Some("http://localhost:8000/my.json"), "http://localhost:8000/my.json", "http://localhost:8000/my.json"),
    ] {
        assert_eq!(manifest_url(configured, false), kindle, "{configured:?}");
        assert_eq!(manifest_url(configured, true), kobo, "{configured:?}");
    }
    assert_eq!(manifest_url(Some(" "), true), manifest_url(None, true), "a blank override is none");
}

#[test]
fn sources_and_sizes() {
    let s = Source { url: "http://localhost:8000/latest.json".into(), keys: vec![] };
    assert!(!s.https_only());
    assert_eq!(s.signature_url(), "http://localhost:8000/latest.json.minisig");
    assert!(Source { url: RELEASES_URL.into(), keys: vec![] }.https_only());
    assert_eq!(app_version().to_string(), env!("CARGO_PKG_VERSION"));
}

impl Bench {
    /// What `start` does for an update, on this thread.
    fn download(&self, version: &str, battery: Option<Battery>) -> DownloadState {
        self.run_job(Job::Update(v(version)), battery)
    }

    /// What `start` does, on this thread.
    fn run_job(&self, job: Job, battery: Option<Battery>) -> DownloadState {
        {
            let mut inner = self.updates.lock();
            assert!(!inner.running, "a job is already running");
            (inner.running, inner.downloading) = (true, true);
        }
        let waker = Waker::new(|| {});
        self.updates.run_download(&job, battery, &waker);
        let status = self.updates.status();
        assert!(!status.cancelling);
        status.download.unwrap()
    }

    fn awake_changes(&self) -> Vec<bool> {
        self.awake.lock().unwrap().1.clone()
    }

    fn marker(&self) -> bool {
        self.root.path().join(AWAKE_MARKER).exists()
    }

    fn staged_dir(&self) -> PathBuf {
        self.root.path().join(STAGED_DIR)
    }

    fn staged(&self) -> Option<Staged> {
        let path = self.root.path().join(STAGED_DIR).join(STAGED_FILE);
        Some(Staged::parse(&std::fs::read(path).ok()?).unwrap())
    }
}

const CHARGED: Option<Battery> = Some(Battery { percent: 80, charging: false });

#[test]
fn downloads_and_stages_the_offer_keeping_the_device_awake() {
    let b = bench(serve_release());
    b.install("0.2.0", false, &[("app", "old"), ("fonts", "old")]);
    b.check(true);
    assert_eq!(b.download("0.3.0", CHARGED), DownloadState::Ready(v("0.3.0")));
    let staged = b.staged().unwrap();
    assert_eq!(staged.components.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), ["app", "fonts"]);
    assert_eq!(staged.installed.version, v("0.3.0"));
    assert!(!staged.installed.dev);
    let app = b.root.path().join(STAGED_DIR).join("app/verso");
    assert_eq!(std::fs::read(app).unwrap().len(), 6);
    // Kept awake during the download only, and the marker is gone.
    assert_eq!(b.awake_changes(), [true, false]);
    assert!(!b.marker());
    // The release was fetched again, then the archives.
    assert_eq!(
        b.server.paths()[2..],
        ["/latest.json", "/latest.json.minisig", "/app-0.3.0.tar.gz", "/fonts-0.3.0.tar.gz"]
    );
    assert!(b.updates.begin(true), "jobs can run again");
}

#[test]
fn a_device_already_kept_awake_stays_so() {
    let b = bench(serve_release());
    b.awake.lock().unwrap().0 = true;
    assert_eq!(b.download("0.3.0", None), DownloadState::Ready(v("0.3.0")));
    assert!(b.awake_changes().is_empty());
    assert!(b.awake.lock().unwrap().0);
    assert!(!b.marker());
}

#[test]
fn failures_restore_keep_awake_and_stage_nothing() {
    // The archive is missing on the server.
    let server = Server::start(vec![
        ("/latest.json", Reply::Ok(MANIFEST.to_vec())),
        ("/latest.json.minisig", Reply::Ok(SIG.as_bytes().to_vec())),
    ]);
    let b = bench(server);
    let state = b.download("0.3.0", CHARGED);
    assert!(matches!(state, DownloadState::Failed(DownloadError::Network(FetchError::Status(404)))), "{state:?}");
    assert_eq!(b.awake_changes(), [true, false]);
    assert!(!b.updates.keeping_awake(), "the Sleep tile works again");
    assert!(!b.marker());
    assert!(b.staged().is_none());
    assert!(!b.root.path().join(STAGED_DIR).exists());
    // Not enough space.
    let b = bench(serve_release());
    b.free.store(1000, Ordering::Relaxed);
    let state = b.download("0.3.0", CHARGED);
    assert!(matches!(state, DownloadState::Failed(DownloadError::NotEnoughSpace { .. })), "{state:?}");
    assert_eq!(b.awake_changes(), [true, false]);
    // A tampered manifest: refused before any archive.
    let tampered = String::from_utf8(MANIFEST.to_vec()).unwrap().replace("Faster", "Fastest");
    let b = bench(serve(tampered.as_bytes(), SIG));
    let state = b.download("0.3.0", CHARGED);
    assert!(matches!(state, DownloadState::Failed(DownloadError::Check(CheckError::Release(_)))), "{state:?}");
    assert_eq!(b.server.paths(), ["/latest.json", "/latest.json.minisig"]);
}

#[test]
fn battery_and_wifi_are_checked_first() {
    let b = bench(serve_release());
    let low = Some(Battery { percent: 19, charging: false });
    assert_eq!(b.download("0.3.0", low), DownloadState::Failed(DownloadError::LowBattery(19)));
    b.link.store(0, Ordering::Relaxed);
    let charging = Some(Battery { percent: 5, charging: true });
    assert_eq!(b.download("0.3.0", charging), DownloadState::Failed(DownloadError::Check(CheckError::WifiOff)));
    assert!(b.server.paths().is_empty());
    assert!(b.awake_changes().is_empty(), "never kept awake");
    b.link.store(2, Ordering::Relaxed);
    let enough = Some(Battery { percent: 20, charging: false });
    assert_eq!(b.download("0.3.0", enough), DownloadState::Ready(v("0.3.0")));
}

#[test]
fn the_release_must_still_be_the_one_agreed_to() {
    let b = bench(serve_release());
    assert_eq!(b.download("0.2.5", CHARGED), DownloadState::Failed(DownloadError::ReleaseChanged(v("0.3.0"))));
    // What the server said is saved like a check's result.
    assert_eq!(b.saved().available.unwrap().version, v("0.3.0"));
    b.install("0.3.0", false, &[]);
    b.updates.forget();
    assert_eq!(b.download("0.3.0", CHARGED), DownloadState::Failed(DownloadError::UpToDate));
    assert_eq!(b.saved().available, None);
    assert!(b.staged().is_none());
}

#[test]
fn cancel_stops_the_download_and_restores_keep_awake() {
    let b = bench(serve_release());
    {
        let mut inner = b.updates.lock();
        (inner.running, inner.downloading) = (true, true);
    }
    b.updates.cancel_download();
    assert!(b.updates.status().cancelling);
    b.updates.run_download(&Job::Update(v("0.3.0")), CHARGED, &Waker::new(|| {}));
    let status = b.updates.status();
    assert_eq!(status.download, Some(DownloadState::Failed(DownloadError::Cancelled)));
    assert!(!status.cancelling);
    assert!(b.server.paths().is_empty());
    // Cancel without a download does nothing.
    b.updates.cancel_download();
    assert_eq!(b.download("0.3.0", CHARGED), DownloadState::Ready(v("0.3.0")));

    // Cancel while Automatic Wi-Fi waits for a network: no waiting it out.
    let radio = FakeRadio::new(false);
    let keeper = Arc::new(Keeper::new(radio.clone(), true));
    let mut b = bench_auto(serve_release(), &radio, &keeper);
    Arc::get_mut(&mut b.updates).unwrap().timeouts.wifi = Duration::from_secs(30);
    assert!(b.updates.start(Job::Update(v("0.3.0")), CHARGED, &Waker::new(|| {})));
    std::thread::sleep(Duration::from_millis(100));
    let start = Instant::now();
    b.updates.cancel_download();
    while b.updates.status().download != Some(DownloadState::Failed(DownloadError::Cancelled)) {
        assert!(start.elapsed() < Duration::from_secs(5), "{:?}", b.updates.status().download);
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(b.server.paths().is_empty());
}

#[test]
fn checks_and_downloads_run_one_at_a_time() {
    let b = bench(serve_release());
    let waker = Waker::new(|| {});
    assert!(b.updates.begin(false));
    assert!(!b.updates.start(Job::Update(v("0.3.0")), CHARGED, &waker), "a check is running");
    b.updates.run(None, false);
    {
        let mut inner = b.updates.lock();
        (inner.running, inner.downloading) = (true, true);
    }
    assert!(!b.updates.begin(true), "a download is running");
    assert!(!b.updates.status().checking, "and no check is shown");
    assert!(!b.updates.start(Job::Update(v("0.3.0")), CHARGED, &waker));
}

#[test]
fn the_download_thread_reports_back() {
    let b = bench(serve_release());
    let woken = Arc::new(AtomicU64::new(0));
    let count = woken.clone();
    let waker = Waker::new(move || {
        count.fetch_add(1, Ordering::Relaxed);
    });
    assert!(b.updates.start(Job::Update(v("0.3.0")), CHARGED, &waker));
    let deadline = Instant::now() + Duration::from_secs(5);
    while b.updates.status().download != Some(DownloadState::Ready(v("0.3.0"))) {
        assert!(Instant::now() < deadline, "{:?}", b.updates.status().download);
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(woken.load(Ordering::Relaxed) >= 2, "woken for progress and the end");
}

fn ids(staged: &[InstalledComponent]) -> Vec<&str> {
    staged.iter().map(|c| c.id.as_str()).collect()
}

#[test]
fn installing_a_module_stages_only_it_and_keeps_the_version() {
    let mut b = bench(serve_release());
    // The fonts module needs app 0.3.0.
    Arc::get_mut(&mut b.updates).unwrap().app = v("0.3.0");
    b.install("0.3.0", false, &[("app", &component_hash("app"))]);
    assert_eq!(b.run_job(Job::InstallModule("fonts".into()), CHARGED), DownloadState::Ready(v("0.3.0")));
    let staged = b.staged().unwrap();
    assert_eq!((&staged.version, staged.from.as_ref()), (&v("0.3.0"), Some(&v("0.3.0"))));
    assert_eq!(ids(&staged.components), ["fonts"]);
    assert_eq!((&staged.installed.version, ids(&staged.installed.components)), (&v("0.3.0"), vec!["app", "fonts"]));
    // The release again, then only the module's archive, kept awake meanwhile.
    assert_eq!(b.server.paths(), ["/latest.json", "/latest.json.minisig", "/fonts-0.3.0.tar.gz"]);
    assert_eq!(b.awake_changes(), [true, false]);
}

#[test]
fn a_module_waits_for_an_update_that_is_out() {
    let mut b = bench(serve_release());
    Arc::get_mut(&mut b.updates).unwrap().app = v("0.3.0");
    b.install("0.2.0", false, &[("app", "old")]);
    let state = b.run_job(Job::InstallModule("fonts".into()), CHARGED);
    assert_eq!(state, DownloadState::Failed(DownloadError::Module(ModuleRefusal::UpdateFirst)));
    assert!(matches!(&state, DownloadState::Failed(e) if !e.retry_helps()));
    assert!(b.staged().is_none());
    assert_eq!(b.server.paths(), ["/latest.json", "/latest.json.minisig"], "no archive");
    assert_eq!(b.saved().available.unwrap().version, v("0.3.0"), "the update it waits for is saved");
}

#[test]
fn removing_a_module_stages_no_download() {
    let b = bench(serve_release());
    b.install("0.3.0", false, &[("app", &component_hash("app")), ("fonts", &component_hash("fonts"))]);
    let remove = |id: &str| b.run_job(Job::RemoveModule(id.into()), None);
    let unknown = DownloadState::Failed(DownloadError::Module(ModuleRefusal::Unknown));
    // Only a module the last verified manifest offers, never a required component.
    assert_eq!(remove("fonts"), unknown);
    b.check(true);
    let fetched = b.server.paths().len();
    b.link.store(0, Ordering::Relaxed);
    assert_eq!(remove("app"), unknown);
    assert_eq!(remove("fonts"), DownloadState::Ready(v("0.3.0")));
    let staged = b.staged().unwrap();
    assert!(staged.components.is_empty());
    assert_eq!(staged.remove, ["verso/fonts/x"]);
    assert_eq!((&staged.installed.version, ids(&staged.installed.components)), (&v("0.3.0"), vec!["app"]));
    assert_eq!(b.server.paths().len(), fetched, "no network, with Wi-Fi off");
    assert!(b.awake_changes().is_empty());
    b.install("0.3.0", false, &[("app", &component_hash("app"))]);
    b.updates.forget();
    assert_eq!(remove("fonts"), DownloadState::Failed(DownloadError::NotInstalled));
}

#[test]
fn a_rolled_back_module_change_skips_no_version() {
    let b = bench(serve_release());
    let path = b.root.path().join(launcher::ROLLBACK_PATH);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, r#"{"format":1,"from":"0.3.0","to":"0.3.0","reason":"hang"}"#).unwrap();
    b.updates.note_rollback();
    assert!(b.updates.status().state.skipped.is_empty());
    std::fs::write(&path, r#"{"format":1,"from":"0.3.0","to":"0.2.0","reason":"hang"}"#).unwrap();
    b.updates.note_rollback();
    assert_eq!(b.updates.status().state.skipped, [v("0.3.0")]);
}

#[test]
fn keep_awake_left_by_a_crash_is_restored_at_start() {
    let b = bench(serve_release());
    b.updates.restore_awake_after_crash();
    assert!(b.awake_changes().is_empty(), "no marker, nothing to do");
    let marker = b.root.path().join(AWAKE_MARKER);
    std::fs::create_dir_all(marker.parent().unwrap()).unwrap();
    std::fs::write(&marker, "0\n").unwrap();
    b.updates.restore_awake_after_crash();
    assert_eq!(b.awake_changes(), [false]);
    assert!(!marker.exists());
}

#[test]
fn rollback_details_read_plainly() {
    let log: Vec<String> = [
        "2026/11/19 03:48:50.6053 INFO starting",
        "2026/11/19 03:48:50.7001 INFO library ready",
        "thread 'main' panicked at src/x.rs:1:1:",
        "index out of bounds",
    ]
    .map(String::from)
    .into();
    assert_eq!(rollback_details(&log, 8), ["thread 'main' panicked at src/x.rs:1:1:", "index out of bounds"]);
    assert_eq!(rollback_details(&log[..2], 1), ["INFO library ready"]);
    // As the Kindle wrote them for a build that panicked (Phase 6): the log
    // hook's copy of the panic is skipped, and so is the backtrace advice.
    let kindle: Vec<String> = [
        "2026-11-19 04:38:01 launcher: starting Verso",
        "[2026-11-19T00:38:01.961Z INFO  verso] screen: PaperWhite 6 1272x1696 @ 300 dpi, Portrait",
        "[2026-11-19T00:38:01.962Z ERROR verso::logging] panic: panicked at crates/verso/src/main.rs:178:5:",
        "    Phase 6 test build: this version panics on start on purpose",
        "",
        "thread 'main' (24597) panicked at crates/verso/src/main.rs:178:5:",
        "Phase 6 test build: this version panics on start on purpose",
        "note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace",
        "2026-11-19 04:38:02 launcher: Verso exited with code 134",
        "2026-11-19 04:38:02 launcher: the new version didn't start",
    ]
    .map(String::from)
    .into();
    assert_eq!(
        rollback_details(&kindle, 8),
        [
            "thread 'main' (24597) panicked at crates/verso/src/main.rs:178:5:",
            "Phase 6 test build: this version panics on start on purpose",
            "launcher: Verso exited with code 134",
            "launcher: the new version didn't start",
        ]
    );
    // A crash: the last lines, without their times.
    assert_eq!(
        rollback_details(&kindle[..2], 8),
        ["launcher: starting Verso", "INFO verso: screen: PaperWhite 6 1272x1696 @ 300 dpi, Portrait"]
    );
}

#[test]
fn whats_new_shows_once_after_an_update() {
    let mut b = bench(serve_release());
    // A version with release notes: the notes of later releases are built in
    // too, and must not count.
    Arc::get_mut(&mut b.updates).unwrap().app = v("0.1.0-beta.10");
    let seen = b.root.path().join(whats_new::SEEN_PATH);
    let write = |path: &std::path::Path, text: &str| {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    let shown = |b: &Bench| b.updates.whats_new().map(|n| (n.from.map(|v| v.to_string()), n.notes.len()));
    // A fresh install: nothing shown, this version remembered.
    b.install("0.1.0-beta.10", false, &[]);
    assert_eq!(shown(&b), None);
    assert_eq!(std::fs::read_to_string(&seen).unwrap(), "0.1.0-beta.10\n");
    // Updated from the ninth beta: the tenth beta's notes, until OK.
    write(&seen, "0.1.0-beta.9\n");
    assert_eq!(shown(&b), Some((Some("0.1.0-beta.9".into()), 1)));
    assert_eq!(shown(&b), Some((Some("0.1.0-beta.9".into()), 1)));
    b.updates.saw_whats_new();
    assert_eq!(shown(&b), None);
    // Nothing remembered, but the launcher says where the update came from.
    std::fs::remove_file(&seen).unwrap();
    write(&b.root.path().join(launcher::PREVIOUS_PLAN), "verso-plan\t1\nversion\t0.1.0-beta.10\nfrom\t0.1.0-beta.8\n");
    assert_eq!(shown(&b), Some((Some("0.1.0-beta.8".into()), 2)));
    // A development install remembers quietly.
    b.install("0.1.0-beta.10", true, &[]);
    b.updates.forget();
    assert_eq!(shown(&b), None);
    assert_eq!(std::fs::read_to_string(&seen).unwrap(), "0.1.0-beta.10\n");
}

/// A file that can't be read (not a missing one) is read again; until then
/// no check, download or What's-new works from the defaults, and
/// `state.json` isn't saved over.
#[test]
fn unreadable_update_files_are_read_again_and_never_saved_over() {
    let b = bench(serve_release());
    b.install("0.2.0", false, &[("app", "old"), ("fonts", "old")]);
    let root = b.root.path();
    let (installed, state) = (root.join(INSTALLED_PATH), root.join(check::STATE_PATH));
    std::fs::create_dir_all(state.parent().unwrap()).unwrap();
    std::fs::write(&state, br#"{"skipped":["0.3.0"]}"#).unwrap();
    std::fs::rename(&installed, root.join("installed")).unwrap();
    std::fs::create_dir(&installed).unwrap();
    assert!(!b.check(true));
    assert_eq!(b.updates.status().problem, Some(CheckError::Unread));
    assert_eq!(b.download("0.3.0", CHARGED), DownloadState::Failed(DownloadError::Check(CheckError::Unread)));
    assert!(b.updates.whats_new().is_none());
    assert!(!root.join(whats_new::SEEN_PATH).exists(), "this version isn't remembered");
    assert_eq!(std::fs::read(&state).unwrap(), br#"{"skipped":["0.3.0"]}"#);
    std::fs::remove_dir(&installed).unwrap();
    std::fs::rename(root.join("installed"), &installed).unwrap();
    assert!(b.check(true));
    assert_eq!(b.saved().skipped, [v("0.3.0")], "the skip survived");
}

#[test]
fn hints_offer_only_modules_downloads_would_install() {
    let module = |id: &str| Module {
        id: id.into(),
        name: String::new(),
        description: String::new(),
        download: 1,
        unpacked: 1,
        min_app: None,
        hash: String::new(),
        install: String::new(),
    };
    let modules = vec![
        (module("fonts-serif"), ModuleState::Available),
        (module("wordforms-ru"), ModuleState::Installed),
        (module("fonts-sans"), ModuleState::UpdateFirst),
    ];
    let ids = |launcher| offered(modules.clone(), launcher).into_iter().map(|m| m.id).collect::<Vec<_>>();
    assert_eq!(ids(true), ["fonts-serif"]);
    assert!(ids(false).is_empty(), "no launcher to install it");
}

/// A bench also trusting a key made for the run, with release zips to drop in its
/// storage root. The app is 0.3.0, so the fixture's optional `fonts` applies.
struct Zips {
    b: Bench,
    pk: minisign::PublicKey,
    sk: minisign::SecretKey,
}

fn zips(server: Server) -> Zips {
    let pair = minisign::KeyPair::generate_unencrypted_keypair(minisign::KeyAlgorithm::Ed25519).unwrap();
    let mut b = bench(server);
    let updates = Arc::get_mut(&mut b.updates).unwrap();
    updates.source.keys.push(pair.pk.to_box().unwrap().into_string());
    updates.app = v("0.3.0");
    Zips { b, pk: pair.pk, sk: pair.sk }
}

impl Zips {
    /// `verso-<version>.zip` in the root, with the fixture manifest at
    /// `version` signed by the run's key; returns its path.
    fn zip(&self, version: &str) -> PathBuf {
        let (manifest, sig) = self.signed(version);
        let path = self.b.root.path().join(format!("verso-{version}.zip"));
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
        let name = format!("verso/update/release/{version}/latest.json");
        // The required `app` component's file, as its archive holds it.
        let unpacked = tempfile::tempdir().unwrap();
        let app = Manifest::parse(MANIFEST).unwrap().component("app").unwrap().clone();
        verso_update::stage::unpack(APP_ARCHIVE, &app, &unpacked.path().join("app"), &mut || false).unwrap();
        let app = std::fs::read(unpacked.path().join("app/verso")).unwrap();
        for (name, bytes) in
            [(name.clone(), manifest), (format!("{name}.minisig"), sig.into_bytes()), ("verso/verso".to_owned(), app)]
        {
            zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
            std::io::Write::write_all(&mut zip, &bytes).unwrap();
        }
        zip.finish().unwrap();
        path
    }

    /// The fixture manifest at `version`, and its signature by the run's key.
    fn signed(&self, version: &str) -> (Vec<u8>, String) {
        let mut manifest: serde_json::Value = serde_json::from_slice(MANIFEST).unwrap();
        manifest["version"] = version.into();
        let manifest = serde_json::to_vec(&manifest).unwrap();
        let comment = verso_update::trusted_comment(&v(version), verso_update::Platform::Kindle);
        let sig = minisign::sign(Some(&self.pk), &self.sk, &manifest[..], Some(&comment), Some("test"))
            .unwrap()
            .into_string();
        (manifest, sig)
    }

    /// The kept release slot `slot`, holding the manifest signed at `version`.
    fn keep(&self, slot: &str, version: &str) {
        let (manifest, sig) = self.signed(version);
        let dir = self.b.root.path().join(format!("verso/update/release/{slot}"));
        mkdir(&dir);
        std::fs::write(dir.join("latest.json"), manifest).unwrap();
        std::fs::write(dir.join("latest.json.minisig"), sig).unwrap();
    }

    fn scan(&self) -> bool {
        self.b.updates.scan_once()
    }
}

#[test]
fn drops_follow_the_platform_and_where_the_root_is() {
    use verso_update::Platform::{Kindle, Kobo};
    let drops = |platform, root: &str| {
        Paths::drops(platform, Path::new(root))
            .into_iter()
            .map(|(k, p)| (k, p.display().to_string()))
            .collect::<Vec<_>>()
    };
    let top = |p: &str| vec![("top", p.to_owned())];
    assert_eq!(drops(Kindle, "/mnt/us"), [("top", "/mnt/us".into()), ("documents", "/mnt/us/documents".into())]);
    assert_eq!(drops(Kobo, "/mnt/onboard/.adds"), top("/mnt/onboard"), "the drive, not .adds");
    assert_eq!(drops(Kobo, "/tmp/preset"), top("/tmp/preset"), "a root not named .adds is the drive");
    assert_eq!(drops(Kobo, ".adds"), top("."), "a bare .adds has no parent folder to name");
}

#[test]
fn a_file_offer_wins_a_tie_unless_blocked_and_the_newer_offer_wins() {
    // (zip version, a stale `fonts` installed, which offer Home tells about)
    let cases = [
        ("0.4.0", false, "0.4.0", OfferSource::File),
        ("0.3.0", false, "0.3.0", OfferSource::File),
        ("0.2.0", false, "0.3.0", OfferSource::Online),
        // Fonts changed and installed, but no file for them: blocked, so it loses the tie.
        ("0.3.0", true, "0.3.0", OfferSource::Online),
        ("0.4.0", true, "0.4.0", OfferSource::File),
    ];
    for (zip, fonts, version, source) in cases {
        let z = zips(serve(MANIFEST, SIG));
        z.b.install("0.1.0", false, if fonts { &[("fonts", "stale")] } else { &[] });
        z.zip(zip);
        assert!(z.b.check(true) && z.scan());
        let status = z.b.updates.status();
        let (offer, from) = status.notice().unwrap();
        assert_eq!((offer.version.to_string().as_str(), from), (version, source), "{zip} fonts {fonts}");
        assert_eq!(status.update().map(|(o, s)| (o.version.clone(), s)), Some((v(version), source)));
    }
}

#[test]
fn home_tells_about_the_file_offer_even_when_a_newer_online_one_is_skipped() {
    let z = zips(serve(MANIFEST, SIG));
    z.b.install("0.1.0", false, &[]);
    z.zip("0.2.0");
    assert!(z.b.check(true) && z.scan());
    z.b.updates.skip(&v("0.3.0"));
    let status = z.b.updates.status();
    // Home tells about the file; `update()` is the skipped online one.
    assert_eq!(status.notice().map(|(o, s)| (o.version.clone(), s)), Some((v("0.2.0"), OfferSource::File)));
    assert_eq!(status.update().map(|(o, s)| (o.version.clone(), s)), Some((v("0.3.0"), OfferSource::Online)));
    assert!(status.notice_with_file().is_some_and(|(_, file)| file.is_some()));
}

#[test]
fn later_hides_a_file_offer_until_the_next_start_or_another_file() {
    let z = zips(serve(MANIFEST, SIG));
    z.b.install("0.1.0", false, &[]);
    let first = z.zip("0.3.0");
    assert!(z.scan());
    assert!(z.b.updates.status().notice().is_some());
    z.b.updates.postpone(&v("0.3.0"));
    let status = z.b.updates.status();
    assert!(status.notice().is_none() && status.update().is_some(), "hidden, the dot stays");
    assert!(!z.b.root.path().join(check::STATE_PATH).exists(), "a file's Later isn't saved");
    // The next start: a new Updates reads the same files.
    let device = Device {
        link: Box::new(|| Ok(Link::Off)),
        clock: Box::new(|| START),
        kept_awake: Box::new(|| Ok(false)),
        keep_awake: Box::new(|_| Ok(())),
        free_space: Box::new(|_| Ok(1 << 40)),
        wifi: None,
    };
    let paths = Paths::at(z.b.root.path().to_owned(), verso_update::Platform::Kindle);
    let restarted = Updates::with(paths, z.b.updates.source.clone(), v("0.3.0"), device);
    assert!(restarted.scan_once() && restarted.status().notice().is_some());
    // Another file brings it back.
    std::fs::remove_file(first).unwrap();
    z.zip("0.4.0");
    assert!(z.scan());
    assert!(z.b.updates.status().notice().is_some());
}

#[test]
fn later_hides_every_source_of_the_version() {
    // A file and an online offer of one version; with fonts stale the file is blocked and Online shows.
    for (zip, fonts) in [("0.3.0", false), ("0.3.0", true)] {
        let z = zips(serve(MANIFEST, SIG));
        z.b.install("0.1.0", false, if fonts { &[("fonts", "stale")] } else { &[] });
        z.zip(zip);
        assert!(z.b.check(true) && z.scan());
        let shown = z.b.updates.status().notice().map(|(o, s)| (o.version.clone(), s)).unwrap();
        z.b.updates.postpone(&shown.0);
        let status = z.b.updates.status();
        assert!(status.notice().is_none(), "{zip} fonts {fonts}: shown {shown:?}");
        assert!(status.update().is_some(), "the dot stays");
    }
}

#[test]
fn later_for_a_file_leaves_a_newer_online_offer() {
    let z = zips(serve(MANIFEST, SIG));
    z.b.install("0.1.0", false, &[]);
    z.zip("0.2.0");
    assert!(z.b.check(true) && z.scan());
    z.b.updates.postpone(&v("0.2.0"));
    let status = z.b.updates.status();
    assert_eq!(status.notice().map(|(o, s)| (o.version.clone(), s)), Some((v("0.3.0"), OfferSource::Online)));
}

#[test]
fn a_scan_and_the_start_up_check_both_run() {
    let z = zips(serve(MANIFEST, SIG));
    z.b.install("0.1.0", false, &[]);
    z.zip("0.3.0");
    let waker = Waker::new(|| {});
    z.b.updates.scan_files(&waker);
    z.b.updates.check_on_start(&waker, None);
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        let status = z.b.updates.status();
        if status.file.is_some() && status.state.checked.is_some() {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("not both done: {:?}", z.b.updates.status());
}

#[test]
fn a_file_job_that_fails_scans_again() {
    let z = zips(serve(MANIFEST, SIG));
    z.b.install("0.1.0", false, &[]);
    let zip = z.zip("0.3.0");
    let job = z.files_job();
    std::fs::remove_file(zip).unwrap();
    assert!(z.b.updates.start(job, None, &Waker::new(|| {})));
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        if z.b.updates.status().file.is_none() {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("the failed file's offer stayed: {:?}", z.b.updates.status());
}

#[test]
fn an_unchanged_scan_keeps_the_revision() {
    let z = zips(serve(MANIFEST, SIG));
    assert!(!z.scan(), "nothing there");
    z.zip("0.3.0");
    assert!(z.scan());
    let revision = z.b.updates.revision();
    assert!(!z.scan());
    assert_eq!(z.b.updates.revision(), revision);
    z.zip("0.4.0");
    assert!(z.scan());
    assert!(z.b.updates.revision() > revision);
}

#[test]
fn skip_hides_a_file_offer_until_a_newer_zip() {
    let z = zips(serve(MANIFEST, SIG));
    z.b.install("0.1.0", false, &[]);
    let first = z.zip("0.3.0");
    assert!(z.scan());
    z.b.updates.skip(&v("0.3.0"));
    let status = z.b.updates.status();
    assert!(status.notice().is_none() && status.update().is_some(), "hidden, the dot stays");
    std::fs::remove_file(first).unwrap();
    z.zip("0.4.0");
    assert!(z.scan());
    assert!(z.b.updates.status().notice().is_some());
}

#[test]
fn a_scan_after_the_install_changed_reads_the_zips_again() {
    let z = zips(serve(MANIFEST, SIG));
    z.b.install("0.1.0", false, &[]);
    z.zip("0.3.0");
    assert!(z.b.check(true) && z.scan());
    assert!(z.b.updates.status().file.is_some_and(|f| f.offer().is_some()));
    // Same files, but 0.3.0 is installed now: the zip is nothing new.
    let mut inner = z.b.updates.inner.lock().unwrap();
    inner.installed.as_mut().unwrap().as_mut().unwrap().version = v("0.3.0");
    drop(inner);
    assert!(z.scan());
    assert!(z.b.updates.status().file.is_none_or(|f| f.offer().is_none()));
}

impl Zips {
    /// The job the offer sheet starts for the file offer, after a scan (no check: Wi-Fi may be off).
    fn files_job(&self) -> Job {
        drop(self.b.updates.lock_read());
        self.scan();
        Job::UpdateFromFiles(self.b.updates.status().file.expect("a file offer"))
    }

    /// The optional `fonts` as a part file in the root.
    fn fonts_file(&self) -> PathBuf {
        let path = self.b.root.path().join("fonts-0.3.0.tar.gz");
        std::fs::write(&path, FONTS_ARCHIVE).unwrap();
        path
    }

    fn slot(&self, version: &str, file: &str) -> Vec<u8> {
        std::fs::read(self.b.root.path().join(format!("verso/update/release/{version}/{file}"))).unwrap()
    }
}

#[test]
fn a_file_update_needs_no_wifi_and_never_goes_online() {
    let (radio, keeper) = FakeRadio::auto_keeper();
    let mut z = zips(serve(MANIFEST, SIG));
    z.b = bench_auto(serve(MANIFEST, SIG), &radio, &keeper);
    let updates = Arc::get_mut(&mut z.b.updates).unwrap();
    updates.source.keys.push(z.pk.to_box().unwrap().into_string());
    updates.app = v("0.3.0");
    z.b.install("0.1.0", false, &[]);
    let zip = z.zip("0.4.0");
    let path = z.b.root.path().join(check::STATE_PATH);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, format!(r#"{{"checked":{START}}}"#)).unwrap();
    let job = z.files_job();
    let (before, state) = (z.b.server.paths().len(), std::fs::read(z.b.root.path().join(check::STATE_PATH)).ok());
    // The battery rule still holds.
    let percent = download::MIN_BATTERY - 1;
    let failed = z.b.run_job(job.clone(), Some(Battery { percent, charging: false }));
    assert_eq!(failed, DownloadState::Failed(DownloadError::LowBattery(percent)));
    // Wi-Fi is off, and stays so: nothing holds it.
    assert_eq!(z.b.run_job(job.clone(), CHARGED), DownloadState::Ready(v("0.4.0")));
    assert!(radio.calls().is_empty() && !keeper.held());
    assert_eq!(z.b.server.paths().len(), before, "no request");
    assert_eq!(std::fs::read(z.b.staged_dir().join("app/verso")).unwrap().len(), 6);
    assert_eq!(z.b.awake_changes(), [true, false], "kept awake like a download");
    // Neither state.json nor a check was touched.
    assert_eq!(std::fs::read(z.b.root.path().join(check::STATE_PATH)).ok(), state);
    // Its file gone and another found since: the job still reads its own
    // snapshot, fails, and doesn't fetch the release instead. The update
    // staged before is kept.
    std::fs::remove_file(zip).unwrap();
    z.zip("0.5.0");
    assert!(z.scan());
    let failed = z.b.run_job(job, CHARGED);
    assert_eq!(failed, DownloadState::Failed(DownloadError::FilesChanged));
    assert_eq!(z.b.server.paths().len(), before, "no request");
    assert_eq!(z.b.staged().unwrap().version, v("0.4.0"));
    // Too little space for the file found now fails the same way, before
    // the update staged is removed.
    let job = z.files_job();
    z.b.free.store(0, Ordering::Relaxed);
    let failed = z.b.run_job(job, CHARGED);
    assert!(matches!(failed, DownloadState::Failed(DownloadError::NotEnoughSpace { .. })), "{failed:?}");
    assert_eq!(z.b.staged().unwrap().version, v("0.4.0"));
    assert_eq!(std::fs::read(z.b.staged_dir().join("app/verso")).unwrap().len(), 6);
}

#[test]
fn a_file_update_takes_the_parts_present_and_waits_for_changed_ones_missing() {
    // A part not installed and its file there: it's added.
    let z = zips(serve(MANIFEST, SIG));
    z.b.install("0.1.0", false, &[]);
    z.zip("0.4.0");
    z.fonts_file();
    let job = z.files_job();
    assert_eq!(z.b.run_job(job, CHARGED), DownloadState::Ready(v("0.4.0")));
    assert_eq!(ids(&z.b.staged().unwrap().components), ["app", "fonts"]);
    assert!(z.b.staged_dir().join("fonts/A.ttf").exists());

    // Installed and changed, no file: blocked, named, and nothing touched.
    let z = zips(serve(MANIFEST, SIG));
    z.b.install("0.1.0", false, &[("fonts", "stale")]);
    z.zip("0.4.0");
    let job = z.files_job();
    let failed = z.b.run_job(job, CHARGED);
    assert_eq!(failed, DownloadState::Failed(DownloadError::Blocked(vec!["fonts-0.3.0.tar.gz".into()])));
    assert!(!z.b.staged_dir().exists() && z.b.awake_changes().is_empty());
    // The file arrives: the same update goes ahead with it.
    z.fonts_file();
    let job = z.files_job();
    assert_eq!(z.b.run_job(job, CHARGED), DownloadState::Ready(v("0.4.0")));
    assert_eq!(ids(&z.b.staged().unwrap().components), ["app", "fonts"]);
}

#[test]
fn staging_keeps_the_verified_release_from_either_source() {
    // Online: the bytes the release was verified from.
    let b = bench(serve_release());
    b.install("0.2.0", false, &[]);
    b.check(true);
    assert_eq!(b.download("0.3.0", CHARGED), DownloadState::Ready(v("0.3.0")));
    let slot = |file: &str| std::fs::read(b.root.path().join(format!("verso/update/release/0.3.0/{file}"))).unwrap();
    assert_eq!((slot("latest.json"), slot("latest.json.minisig")), (MANIFEST.to_vec(), SIG.as_bytes().to_vec()));
    // A failed download keeps nothing.
    let b = bench(serve_release());
    b.install("0.2.0", false, &[]);
    b.check(true);
    b.free.store(0, Ordering::Relaxed);
    assert!(matches!(b.download("0.3.0", CHARGED), DownloadState::Failed(DownloadError::NotEnoughSpace { .. })));
    assert!(!b.root.path().join("verso/update/release").exists());
    // From files: the zip's own manifest and signature.
    let z = zips(serve(MANIFEST, SIG));
    z.b.install("0.1.0", false, &[]);
    let zip = z.zip("0.4.0");
    let embedded = |name: &str| {
        let mut zip = zip::ZipArchive::new(std::fs::File::open(&zip).unwrap()).unwrap();
        let mut bytes = Vec::new();
        std::io::Read::read_to_end(&mut zip.by_name(name).unwrap(), &mut bytes).unwrap();
        bytes
    };
    // A failed staging from files keeps nothing either.
    z.b.free.store(0, Ordering::Relaxed);
    let job = z.files_job();
    assert!(matches!(z.b.run_job(job, CHARGED), DownloadState::Failed(DownloadError::NotEnoughSpace { .. })));
    assert!(!z.b.root.path().join("verso/update/release").exists());
    z.b.free.store(1 << 40, Ordering::Relaxed);
    let job = z.files_job();
    assert_eq!(z.b.run_job(job, CHARGED), DownloadState::Ready(v("0.4.0")));
    for file in ["latest.json", "latest.json.minisig"] {
        assert_eq!(z.slot("0.4.0", file), embedded(&format!("verso/update/release/0.4.0/{file}")), "{file}");
    }
}

#[test]
fn staging_from_files_records_what_a_download_does() {
    let z = zips(serve_release());
    z.b.install("0.1.0", false, &[("fonts", "stale")]);
    z.b.check(true);
    assert_eq!(z.b.download("0.3.0", CHARGED), DownloadState::Ready(v("0.3.0")));
    let online = z.b.staged().unwrap();
    z.zip("0.3.0");
    std::fs::write(z.b.root.path().join("fonts-0.3.0.tar.gz"), FONTS_ARCHIVE).unwrap();
    let job = z.files_job();
    assert_eq!(z.b.run_job(job, CHARGED), DownloadState::Ready(v("0.3.0")));
    assert_eq!(z.b.staged().unwrap(), online);
}

// Settling the files an update used (`files.rs`).

const FROM_FILES_PATH: &str = "verso/update/from-files.json";

impl Zips {
    /// Stages `0.4.0` from its zip (and the fonts file, if asked for); returns what was staged.
    fn stage_files(&self, parts: bool) -> Staged {
        self.zip("0.4.0");
        if parts {
            self.fonts_file();
        }
        let job = self.files_job();
        assert_eq!(self.b.run_job(job, CHARGED), DownloadState::Ready(v("0.4.0")));
        assert!(self.b.root.path().join(FROM_FILES_PATH).exists(), "recorded");
        self.b.staged().unwrap()
    }

    /// What the launcher does: the staged update goes in, and the trial ends.
    fn install(&self, staged: &Staged) {
        std::fs::remove_dir_all(self.b.staged_dir()).unwrap();
        let path = self.b.root.path().join(INSTALLED_PATH);
        std::fs::write(path, serde_json::to_vec(&staged.installed).unwrap()).unwrap();
        self.b.updates.forget();
        self.idle();
    }

    /// Nothing waits staged in memory.
    fn idle(&self) {
        self.b.updates.inner.lock().unwrap().download = None;
    }

    fn path(&self, name: &str) -> PathBuf {
        self.b.root.path().join(name)
    }

    fn recorded(&self) -> bool {
        self.path(FROM_FILES_PATH).exists()
    }
}

fn write(path: &Path, text: &str) {
    mkdir(path.parent().unwrap());
    std::fs::write(path, text).unwrap();
}

fn mkdir(path: &Path) {
    std::fs::create_dir_all(path).unwrap();
}

#[test]
fn the_files_go_only_once_installed_carries_the_staged_hashes_and_verso_is_idle() {
    let z = zips(serve(MANIFEST, SIG));
    z.b.install("0.1.0", false, &[]);
    let staged = z.stage_files(true);
    let record: serde_json::Value = serde_json::from_slice(&std::fs::read(z.path(FROM_FILES_PATH)).unwrap()).unwrap();
    assert_eq!(record["format"], 1);
    assert_eq!(record["version"], "0.4.0");
    assert_eq!(record["components"][0], serde_json::json!({"id": "app", "hash": component_hash("app")}));
    assert_eq!(record["components"][1]["id"], "fonts");
    let files: Vec<_> =
        record["files"].as_array().unwrap().iter().map(|f| (f["folder"].as_str(), f["name"].as_str())).collect();
    assert_eq!(files, [(Some("top"), Some("verso-0.4.0.zip")), (Some("top"), Some("fonts-0.3.0.tar.gz"))]);
    let untouched = |why: &str| {
        assert!(z.path("verso-0.4.0.zip").exists() && z.path("fonts-0.3.0.tar.gz").exists(), "{why}");
        assert!(z.recorded(), "{why}");
    };
    // Installed already carries the staged hashes; only what Verso is doing differs.
    let installed = z.path(INSTALLED_PATH);
    std::fs::write(&installed, serde_json::to_vec(&staged.installed).unwrap()).unwrap();
    z.b.updates.forget();
    // A staged update waits: in memory, then (after a restart) only on disk.
    z.scan();
    untouched("staged and ready");
    z.idle();
    z.scan();
    untouched("staged on disk");
    let staged_dir = z.path("verso/update/staged-away");
    std::fs::rename(z.b.staged_dir(), &staged_dir).unwrap();
    z.b.updates.inner.lock().unwrap().download = Some(DownloadState::Ready(v("0.4.0")));
    z.scan();
    untouched("ready in memory");
    z.idle();
    // A job runs.
    z.b.updates.inner.lock().unwrap().downloading = true;
    z.scan();
    untouched("a download runs");
    z.b.updates.inner.lock().unwrap().downloading = false;
    // The trial isn't over.
    write(&z.path(launcher::TRIAL_PATH), "1");
    z.scan();
    untouched("on trial");
    std::fs::remove_file(z.path(launcher::TRIAL_PATH)).unwrap();
    z.scan();
    assert!(!z.path("verso-0.4.0.zip").exists() && !z.path("fonts-0.3.0.tar.gz").exists());
    assert!(!z.recorded());
}

/// Installed from files, with the record swapped for a pipe, so a settle on
/// another thread waits at reading it until the pipe is written. Returns the
/// thread, the pipe's path and the record's bytes.
fn blocked_settle(z: &Zips) -> (std::thread::JoinHandle<()>, PathBuf, Vec<u8>) {
    let staged = z.stage_files(true);
    z.install(&staged);
    let pipe = z.path(FROM_FILES_PATH);
    let record = std::fs::read(&pipe).unwrap();
    std::fs::remove_file(&pipe).unwrap();
    assert!(std::process::Command::new("mkfifo").arg(&pipe).status().unwrap().success());
    let updates = z.b.updates.clone();
    let thread = std::thread::spawn(move || {
        updates.scan_once();
    });
    let deadline = Instant::now() + Duration::from_secs(10);
    while !z.b.updates.inner.lock().unwrap().settling {
        assert!(Instant::now() < deadline, "never settling");
        std::thread::sleep(Duration::from_millis(5));
    }
    (thread, pipe, record)
}

#[test]
fn start_refuses_while_settling_and_succeeds_once_it_ends() {
    let z = zips(serve(MANIFEST, SIG));
    z.b.install("0.1.0", false, &[]);
    let (thread, pipe, record) = blocked_settle(&z);
    let waker = Waker::new(|| {});
    let job = Job::RemoveModule("nothing".into());
    assert!(!z.b.updates.start(job.clone(), None, &waker));
    std::fs::write(&pipe, record).unwrap();
    thread.join().unwrap();
    assert!(!z.b.updates.inner.lock().unwrap().settling);
    assert!(!z.path("verso-0.4.0.zip").exists(), "settled");
    assert!(z.b.updates.start(job, None, &waker));
}

#[test]
fn a_running_check_does_not_stop_the_settle() {
    let z = zips(serve(MANIFEST, SIG));
    z.b.install("0.1.0", false, &[]);
    let staged = z.stage_files(true);
    z.install(&staged);
    // The start-up scan races the start-up check, which is running by then.
    z.b.updates.inner.lock().unwrap().running = true;
    z.scan();
    assert!(!z.recorded() && !z.path("verso-0.4.0.zip").exists());
}

#[test]
fn a_scan_with_only_the_installed_versions_slot_does_nothing() {
    let z = zips(serve(MANIFEST, SIG));
    z.b.install("0.1.0", false, &[]);
    mkdir(&z.path("verso/update/release/0.1.0"));
    assert!(!z.scan());
}

#[test]
fn a_changed_file_is_kept() {
    let z = zips(serve(MANIFEST, SIG));
    z.b.install("0.1.0", false, &[]);
    let staged = z.stage_files(true);
    z.install(&staged);
    // The zip grew; the part file was written again later.
    std::io::Write::write_all(
        &mut std::fs::OpenOptions::new().append(true).open(z.path("verso-0.4.0.zip")).unwrap(),
        b"x",
    )
    .unwrap();
    let part = std::fs::File::options().write(true).open(z.path("fonts-0.3.0.tar.gz")).unwrap();
    part.set_modified(SystemTime::now() + Duration::from_secs(3600)).unwrap();
    z.scan();
    assert!(z.path("verso-0.4.0.zip").exists() && z.path("fonts-0.3.0.tar.gz").exists());
    assert!(!z.recorded(), "the record goes all the same");
}

#[test]
fn a_rollback_and_a_hand_install_of_another_version_keep_the_files_but_the_same_one_deletes_them() {
    let (app, fonts) = (component_hash("app"), component_hash("fonts"));
    // (installed version, its components, with a part file, whether the files go)
    type Case<'a> = (&'a str, Vec<(&'a str, &'a str)>, bool, bool);
    let cases: [Case; 5] = [
        ("0.1.0", vec![("app", "old")], false, false),   // rolled back
        ("0.5.0", vec![("app", "other")], false, false), // hand install of another version
        ("0.4.0", vec![("app", &app)], false, true),     // the same version by hand, no parts recorded
        ("0.4.0", vec![("app", &app)], true, false),     // …but the fonts it staged aren't there
        ("0.4.0", vec![("app", &app), ("fonts", &fonts)], true, true),
    ];
    for (version, components, parts, goes) in cases {
        let z = zips(serve(MANIFEST, SIG));
        z.b.install("0.1.0", false, &[]);
        z.stage_files(parts);
        std::fs::remove_dir_all(z.b.staged_dir()).unwrap();
        z.b.install(version, false, &components);
        z.b.updates.forget();
        z.idle();
        z.scan();
        let name = format!("{version} {components:?} parts {parts}");
        assert_eq!(!z.path("verso-0.4.0.zip").exists(), goes, "{name}");
        assert_eq!(parts && !goes, z.path("fonts-0.3.0.tar.gz").exists(), "{name}");
        assert!(!z.recorded(), "{name}");
    }
}

#[test]
fn nothing_settles_or_prunes_while_installed_json_cannot_be_read() {
    let z = zips(serve(MANIFEST, SIG));
    z.b.install("0.1.0", false, &[]);
    let staged = z.stage_files(false);
    z.install(&staged);
    mkdir(&z.path("verso/update/release/0.0.1"));
    let installed = z.path(INSTALLED_PATH);
    std::fs::remove_file(&installed).unwrap();
    mkdir(&installed);
    z.b.updates.forget();
    assert!(!z.scan());
    assert!(z.path("verso-0.4.0.zip").exists() && z.recorded());
    assert!(z.path("verso/update/release/0.0.1").exists());
}

#[test]
fn another_staging_leaves_the_record_and_the_settle_deletes_or_forgets_by_the_hashes() {
    // (a module removal, not an online update; whether what is installed afterwards carries the record)
    for (removal, carried) in [(false, false), (true, false), (false, true), (true, true)] {
        let z = zips(serve_release());
        if removal {
            z.b.install("0.3.0", false, &[("app", "old"), ("fonts", &component_hash("fonts"))]);
        } else {
            z.b.install("0.1.0", false, &[]);
        }
        let first = z.stage_files(false);
        assert!(z.b.check(true));
        let state = if removal {
            z.b.run_job(Job::RemoveModule("fonts".into()), CHARGED)
        } else {
            z.b.download("0.3.0", CHARGED)
        };
        assert_eq!(state, DownloadState::Ready(v("0.3.0")), "removal {removal}");
        let name = format!("removal {removal} carried {carried}");
        assert!(z.recorded(), "{name}");
        if carried {
            z.install(&first);
        } else {
            std::fs::remove_dir_all(z.b.staged_dir()).unwrap();
            z.b.updates.forget();
            z.idle();
        }
        z.scan();
        assert!(!z.recorded(), "{name}");
        assert_eq!(!z.path("verso-0.4.0.zip").exists(), carried, "{name}");
    }
}

#[test]
fn a_file_staging_settles_the_record_of_the_update_before_only_when_installed_and_off_trial() {
    // (what happened to the first update, whether its files go)
    for (installed, trial, goes) in [(true, false, true), (false, false, false), (true, true, false)] {
        let z = zips(serve(MANIFEST, SIG));
        z.b.install("0.1.0", false, &[]);
        let first = z.stage_files(false);
        z.zip("0.5.0");
        let job = z.files_job();
        if installed {
            z.install(&first);
        } else {
            std::fs::remove_dir_all(z.b.staged_dir()).unwrap();
            z.b.updates.forget();
            z.idle();
        }
        if trial {
            write(&z.path(launcher::TRIAL_PATH), "1");
        }
        let name = format!("installed {installed} trial {trial}");
        assert_eq!(z.b.run_job(job, CHARGED), DownloadState::Ready(v("0.5.0")), "{name}");
        assert_eq!(!z.path("verso-0.4.0.zip").exists(), goes, "{name}");
        assert!(z.path("verso-0.5.0.zip").exists() && z.recorded(), "{name}");
        let record: serde_json::Value =
            serde_json::from_slice(&std::fs::read(z.path(FROM_FILES_PATH)).unwrap()).unwrap();
        assert_eq!(record["version"], "0.5.0", "{name}");
    }
}

#[test]
fn a_file_job_that_fails_keeps_the_record_of_the_update_staged() {
    let z = zips(serve(MANIFEST, SIG));
    z.b.install("0.1.0", false, &[]);
    let zip = z.zip("0.4.0");
    let job = z.files_job();
    assert_eq!(z.b.run_job(job.clone(), CHARGED), DownloadState::Ready(v("0.4.0")));
    std::fs::remove_file(zip).unwrap();
    z.zip("0.5.0");
    assert!(z.scan());
    assert_eq!(z.b.run_job(job, CHARGED), DownloadState::Failed(DownloadError::FilesChanged));
    assert_eq!(z.b.staged().unwrap().version, v("0.4.0"));
    assert!(z.recorded(), "its files are still to go once it installs");
}

#[test]
fn a_record_that_does_not_parse_is_dropped_and_deletes_nothing() {
    let z = zips(serve(MANIFEST, SIG));
    z.b.install("0.4.0", false, &[("app", &component_hash("app"))]);
    z.zip("0.4.0");
    for bytes in ["not json", r#"{"format":2,"version":"0.4.0","components":[],"files":[]}"#] {
        write(&z.path(FROM_FILES_PATH), bytes);
        z.scan();
        assert!(!z.recorded() && z.path("verso-0.4.0.zip").exists(), "{bytes}");
    }
}

#[test]
fn a_record_cannot_name_files_outside_the_drops() {
    let z = zips(serve(MANIFEST, SIG));
    z.b.install("0.4.0", false, &[("app", &component_hash("app"))]);
    let zip = z.zip("0.4.0");
    mkdir(&z.path("verso-1"));
    mkdir(&z.path("documents"));
    let meta = std::fs::symlink_metadata(&zip).unwrap();
    let mtime = |m: &std::fs::Metadata| m.modified().unwrap().duration_since(UNIX_EPOCH).unwrap().as_secs();
    let link = z.path("documents/verso-0.4.0.zip");
    std::os::unix::fs::symlink(&zip, &link).unwrap();
    let linked = std::fs::symlink_metadata(&link).unwrap();
    let absolute = zip.display().to_string();
    let tar = z.path("fonts-0.3.0.tar.gz");
    write(&tar, "x");
    let tar_meta = std::fs::symlink_metadata(&tar).unwrap();
    // Not names an update has, with the size and time they have now.
    let book = z.path("Book.epub");
    let notes = z.path("book.zip");
    write(&book, "x");
    write(&notes, "x");
    let book_meta = std::fs::symlink_metadata(&book).unwrap();
    let notes_meta = std::fs::symlink_metadata(&notes).unwrap();
    // (folder, name, size, mtime): each would reach the zip, or look like it.
    let cases = [
        ("top", "verso-1/../verso-0.4.0.zip".to_owned(), meta.len(), mtime(&meta)),
        ("top", absolute, meta.len(), mtime(&meta)),
        ("nowhere", "verso-0.4.0.zip".to_owned(), meta.len(), mtime(&meta)),
        ("top", "Book.epub".to_owned(), book_meta.len(), mtime(&book_meta)),
        ("top", "book.zip".to_owned(), notes_meta.len(), mtime(&notes_meta)),
        ("top", format!("{}/../fonts-0.3.0.tar.gz", z.path("verso-1").display()), tar_meta.len(), mtime(&tar_meta)),
        ("top", "sub/fonts-0.3.0.tar.gz".to_owned(), tar_meta.len(), mtime(&tar_meta)),
        ("documents", "verso-0.4.0.zip".to_owned(), linked.len(), mtime(&linked)),
        // The record matches what the link points to: a followed link would delete.
        ("documents", "verso-0.4.0.zip".to_owned(), meta.len(), mtime(&meta)),
    ];
    for (folder, name, size, mtime) in cases {
        let file = serde_json::json!({"folder": folder, "name": name, "size": size, "mtime": mtime});
        let record = serde_json::json!({
            "format": 1, "version": "0.4.0",
            "components": [{"id": "app", "hash": component_hash("app")}],
            "files": [file],
        });
        write(&z.path(FROM_FILES_PATH), &record.to_string());
        z.scan();
        assert!(zip.exists() && link.exists() && book.exists() && notes.exists() && tar.exists(), "{folder} {name}");
        assert!(!z.recorded(), "{folder} {name}");
    }
    // A record with no components carries everything, so it must not count.
    let file =
        serde_json::json!({"folder": "top", "name": "verso-0.4.0.zip", "size": meta.len(), "mtime": mtime(&meta)});
    let record = serde_json::json!({"format": 1, "version": "0.4.0", "components": [], "files": [file]});
    write(&z.path(FROM_FILES_PATH), &record.to_string());
    z.scan();
    assert!(zip.exists() && !z.recorded(), "no components");
}

#[test]
fn a_settle_leaves_state_json_alone_and_hints_gain_nothing_from_the_file() {
    let z = zips(serve(MANIFEST, SIG));
    z.b.install("0.1.0", false, &[]);
    let path = z.path(check::STATE_PATH);
    mkdir(path.parent().unwrap());
    write(&path, &format!(r#"{{"checked":{START},"newest_seen":"0.5.0","skipped":["0.2.0"]}}"#));
    let staged = z.stage_files(true);
    z.install(&staged);
    let before = std::fs::read(&path).unwrap();
    let offers = z.b.updates.offers();
    assert!(z.scan());
    assert!(!z.path("verso-0.4.0.zip").exists() && !z.recorded(), "settled");
    assert_eq!(std::fs::read(&path).unwrap(), before, "state.json byte for byte");
    // Downloads' rows may now come from the kept release; hints never do.
    assert!(z.b.updates.hint_rows().is_empty(), "hints read only state.modules");
    assert_eq!(z.b.updates.offers(), offers);
    assert!(z.b.updates.status().state.modules.is_empty());
}

#[test]
fn pruning_keeps_the_installed_go_backs_and_a_staged_versions_slots() {
    let z = zips(serve(MANIFEST, SIG));
    z.b.install("0.1.0", false, &[]);
    let release = z.path("verso/update/release");
    let slot = |version: &str| release.join(version);
    let staged = z.stage_files(false);
    for old in ["0.0.9", "0.2.0", "notes"] {
        mkdir(&slot(old));
    }
    // 0.4.0 is staged: nothing is pruned.
    z.idle();
    z.scan();
    assert!(["0.0.9", "0.2.0", "0.4.0", "notes"].iter().all(|s| slot(s).exists()));
    // Installed; going back would restore 0.2.0.
    z.install(&staged);
    write(&z.path(launcher::PREVIOUS_PLAN), "verso-plan\t1\nversion\t0.4.0\nfrom\t0.2.0\n");
    z.scan();
    let kept: Vec<_> = ["0.0.9", "0.2.0", "0.4.0", "notes"].iter().map(|s| slot(s).exists()).collect();
    assert_eq!(kept, [false, true, true, true]);
}

// The kept release manifest (`files.rs`, `status.rs`).

/// Downloads' rows as (id, state).
fn rows(updates: &Updates) -> Vec<(String, ModuleState)> {
    updates.modules().into_iter().map(|(m, s)| (m.id, s)).collect()
}

#[test]
fn downloads_rows_come_from_the_kept_manifest_unless_a_newer_offer_is_known() {
    let z = zips(serve(MANIFEST, SIG));
    z.b.install("0.1.0", false, &[]);
    z.keep("0.1.0", "0.1.0");
    let fonts = |state| vec![("fonts".to_owned(), state)];
    assert!(rows(&z.b.updates).is_empty(), "not read yet");
    assert!(z.scan(), "None to Some");
    let revision = z.b.updates.revision();
    assert!(!z.scan(), "the same slot changes nothing");
    assert_eq!(z.b.updates.revision(), revision);
    // No state.json at all, and nothing online.
    assert!(!z.path(check::STATE_PATH).exists());
    assert_eq!(rows(&z.b.updates), fonts(ModuleState::Available));
    assert!(z.b.updates.has_kept_rows());
    // A stale state.modules from an older check, needing a newer app.
    {
        let mut inner = z.b.updates.lock();
        let mut stale = Manifest::parse(MANIFEST).unwrap();
        stale.components.retain(|c| c.id == "fonts");
        stale.components[0].min_app = Some(v("9.0.0"));
        inner.state.set_modules(&stale);
    }
    assert_eq!(rows(&z.b.updates), fonts(ModuleState::Available), "the kept manifest wins");
    // An online offer newer than the install: state.modules, "Update Verso first".
    assert!(z.b.check(true));
    assert!(z.b.updates.status().state.update(&v("0.1.0")).is_some());
    assert_eq!(rows(&z.b.updates), fonts(ModuleState::UpdateFirst));
    assert!(!z.b.updates.has_kept_rows());
    // A newer release seen online with no offer (it changes only absent parts): still state.modules.
    {
        let mut inner = z.b.updates.lock();
        inner.state.newest_seen = Some(v("0.2.0"));
        inner.state.available = None;
        let mut stale = Manifest::parse(MANIFEST).unwrap();
        stale.components.retain(|c| c.id == "fonts");
        stale.components[0].min_app = Some(v("9.0.0"));
        inner.state.set_modules(&stale);
    }
    assert!(!z.b.updates.has_kept_rows());
    assert_eq!(rows(&z.b.updates), fonts(ModuleState::UpdateFirst));
}

#[test]
fn a_kept_slot_that_is_unsigned_too_big_or_another_version_is_ignored() {
    let z = zips(serve(MANIFEST, SIG));
    z.b.install("0.4.0", false, &[("app", &component_hash("app"))]);
    let slot = z.path("verso/update/release/0.4.0");
    let good = |z: &Zips| {
        z.keep("0.4.0", "0.4.0");
        z.scan();
        assert!(z.b.updates.has_kept_rows());
    };
    let ignored = |z: &Zips, what: &str| {
        z.scan();
        assert!(!z.b.updates.has_kept_rows() && z.b.updates.modules().is_empty(), "{what}");
    };
    good(&z);
    // Edited after signing.
    let manifest = std::fs::read_to_string(slot.join("latest.json")).unwrap();
    write(&slot.join("latest.json"), &manifest.replace("Faster", "Slower"));
    ignored(&z, "bad signature");
    // Too big. Signed, so only the size cap refuses it.
    let mut big = z.signed("0.4.0").0;
    big.resize(verso_update::MAX_MANIFEST_BYTES + 1, b' ');
    let comment = verso_update::trusted_comment(&v("0.4.0"), verso_update::Platform::Kindle);
    let sig = minisign::sign(Some(&z.pk), &z.sk, &big[..], Some(&comment), Some("test")).unwrap().into_string();
    std::fs::write(slot.join("latest.json"), &big).unwrap();
    write(&slot.join("latest.json.minisig"), &sig);
    ignored(&z, "too big");
    // No signature file.
    z.keep("0.4.0", "0.4.0");
    std::fs::remove_file(slot.join("latest.json.minisig")).unwrap();
    ignored(&z, "unsigned");
    // Signed, but for another version than its folder.
    z.keep("0.4.0", "0.5.0");
    ignored(&z, "another version");
    good(&z);
}

#[test]
fn after_go_back_the_older_versions_slot_is_used() {
    let z = zips(serve(MANIFEST, SIG));
    z.keep("0.2.0", "0.2.0");
    z.keep("0.4.0", "0.4.0");
    // Go back restored 0.2.0 (which has no fonts installed); both slots stay.
    write(&z.path(launcher::PREVIOUS_PLAN), "verso-plan\t1\nversion\t0.4.0\nfrom\t0.2.0\n");
    z.b.install("0.4.0", false, &[("app", &component_hash("app"))]);
    z.scan();
    assert!(z.b.updates.inner.lock().unwrap().kept.as_ref().is_some_and(|m| m.version == v("0.4.0")));
    z.b.install("0.2.0", false, &[("app", &component_hash("app"))]);
    z.b.updates.forget();
    z.scan();
    assert!(z.b.updates.inner.lock().unwrap().kept.as_ref().is_some_and(|m| m.version == v("0.2.0")));
}

#[test]
fn hints_offer_nothing_from_the_kept_manifest_and_removal_works_offline_but_not_for_required_parts() {
    let z = zips(serve(MANIFEST, SIG));
    z.b.install("0.4.0", false, &[("app", &component_hash("app")), ("fonts", &component_hash("fonts"))]);
    z.keep("0.4.0", "0.4.0");
    z.scan();
    z.b.link.store(0, Ordering::Relaxed);
    assert_eq!(rows(&z.b.updates), [("fonts".to_owned(), ModuleState::Installed)]);
    // Installed or not, the kept rows never become a hint.
    assert!(z.b.updates.offers().is_empty() && z.b.updates.offer("fonts").is_none());
    z.b.install("0.4.0", false, &[("app", &component_hash("app"))]);
    z.b.updates.forget();
    assert_eq!(rows(&z.b.updates), [("fonts".to_owned(), ModuleState::Available)]);
    let ids = |modules: Vec<Module>| modules.into_iter().map(|m| m.id).collect::<Vec<_>>();
    assert!(offered(z.b.updates.hint_rows(), true).is_empty(), "Install in Downloads, but no hint");
    // A check on an up-to-date install puts fonts in the hints.
    {
        let mut only_fonts = Manifest::parse(MANIFEST).unwrap();
        only_fonts.components.retain(|c| c.id == "fonts");
        z.b.updates.lock().state.set_modules(&only_fonts);
    }
    assert_eq!(ids(offered(z.b.updates.hint_rows(), true)), ["fonts"]);
    // Removal, offline, with no check ever made.
    z.b.install("0.4.0", false, &[("app", &component_hash("app")), ("fonts", &component_hash("fonts"))]);
    z.b.updates.forget();
    let unknown = DownloadState::Failed(DownloadError::Module(ModuleRefusal::Unknown));
    assert_eq!(z.b.run_job(Job::RemoveModule("app".into()), None), unknown, "required");
    assert_eq!(z.b.run_job(Job::RemoveModule("nothing".into()), None), unknown);
    assert_eq!(z.b.run_job(Job::RemoveModule("fonts".into()), None), DownloadState::Ready(v("0.4.0")));
    assert!(z.b.server.paths().is_empty(), "no network");
}

// Modules from part files (`files.rs`, `jobs.rs`).

impl Zips {
    /// 0.3.0 installed without the fonts, its kept release in place, and a scan.
    fn modules_bench(&self) {
        self.b.install("0.3.0", false, &[("app", &component_hash("app"))]);
        self.keep("0.3.0", "0.3.0");
        drop(self.b.updates.lock_read());
        self.scan();
    }

    /// What Downloads' Install does for the fonts row.
    fn module_job(&self) -> Option<Job> {
        let modules = self.b.updates.modules();
        let (module, _) = modules.iter().find(|(m, _)| m.id == "fonts")?;
        self.b.updates.module_file(module).map(Job::InstallModuleFromFile)
    }
}

#[test]
fn a_module_installs_from_its_part_file_without_wifi_and_stages_what_online_does() {
    let z = zips(serve(MANIFEST, SIG));
    z.modules_bench();
    assert!(z.module_job().is_none(), "no file yet");
    z.fonts_file();
    z.scan();
    z.b.link.store(0, Ordering::Relaxed);
    let job = z.module_job().expect("a row from the file");
    // A row of a module other than the kept release's has no file.
    let (mut other, _) = z.b.updates.modules().remove(0);
    other.hash.push('x');
    assert!(z.b.updates.module_file(&other).is_none());
    // The battery rule holds, as for a file update.
    let percent = download::MIN_BATTERY - 1;
    assert_eq!(
        z.b.run_job(job.clone(), Some(Battery { percent, charging: false })),
        DownloadState::Failed(DownloadError::LowBattery(percent))
    );
    assert_eq!(z.b.run_job(job.clone(), CHARGED), DownloadState::Ready(v("0.3.0")));
    assert!(z.b.server.paths().is_empty(), "no request");
    assert_eq!(z.b.awake_changes(), [true, false]);
    assert!(z.b.staged_dir().join("fonts/A.ttf").exists());
    let staged = z.b.staged().unwrap();
    // The online install of the same module.
    let mut online = bench(serve_release());
    Arc::get_mut(&mut online.updates).unwrap().app = v("0.3.0");
    online.install("0.3.0", false, &[("app", &component_hash("app"))]);
    assert_eq!(online.run_job(Job::InstallModule("fonts".into()), CHARGED), DownloadState::Ready(v("0.3.0")));
    assert_eq!(staged, online.staged().unwrap());
    // The record names that file alone, and the release slot is untouched.
    let record: serde_json::Value = serde_json::from_slice(&std::fs::read(z.path(FROM_FILES_PATH)).unwrap()).unwrap();
    assert_eq!(record["components"].as_array().unwrap().len(), 1);
    assert_eq!(record["components"][0], serde_json::json!({"id": "fonts", "hash": component_hash("fonts")}));
    assert_eq!(record["files"].as_array().unwrap().len(), 1);
    assert_eq!(record["files"][0]["name"], "fonts-0.3.0.tar.gz");
    assert_eq!(std::fs::read_dir(z.path("verso/update/release")).unwrap().count(), 1);

    // Once installed, only that file goes: a zip of the installed version stays.
    z.zip("0.3.0");
    z.install(&staged);
    z.scan();
    assert!(!z.path("fonts-0.3.0.tar.gz").exists() && !z.recorded());
    assert!(z.path("verso-0.3.0.zip").exists());
    // An installed part has no file row, and a job started before is refused.
    assert!(z.module_job().is_none());
    assert_eq!(z.b.run_job(job, CHARGED), DownloadState::Failed(DownloadError::Module(ModuleRefusal::Installed)));
}

#[test]
fn a_module_job_first_deletes_the_files_of_an_update_that_is_installed() {
    // Not while that update is on trial: the launcher may still roll it back.
    for trial in [false, true] {
        let z = zips(serve(MANIFEST, SIG));
        z.modules_bench();
        z.fonts_file();
        z.scan();
        let job = z.module_job().unwrap();
        // An earlier update from files, installed already: its record is still there.
        let zip = z.zip("0.3.0");
        let m = std::fs::metadata(&zip).unwrap();
        let mtime = m.modified().unwrap().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
        let record = serde_json::json!({"format": 1, "version": "0.3.0",
            "components": [{"id": "app", "hash": component_hash("app")}],
            "files": [{"folder": "top", "name": "verso-0.3.0.zip", "size": m.len(), "mtime": mtime}]});
        write(&z.path(FROM_FILES_PATH), &record.to_string());
        if trial {
            write(&z.path(launcher::TRIAL_PATH), "1");
        }
        assert_eq!(z.b.run_job(job, CHARGED), DownloadState::Ready(v("0.3.0")), "trial {trial}");
        assert_eq!(!zip.exists(), !trial, "settled before the new record replaces it: trial {trial}");
    }
}

#[test]
fn a_part_file_matching_no_kept_release_is_ignored_and_an_installed_part_has_no_file_row() {
    let z = zips(serve(MANIFEST, SIG));
    z.fonts_file();
    // Another version's slot only: nothing is kept for the installed 0.3.0.
    z.b.install("0.3.0", false, &[("app", &component_hash("app"))]);
    z.keep("0.4.0", "0.4.0");
    drop(z.b.updates.lock_read());
    z.scan();
    assert!(z.module_job().is_none() && z.b.updates.status().file.is_none_or(|f| f.found.module_parts.is_empty()));
    // The right slot appears, the files and installed.json as they were: not the cached scan.
    z.keep("0.3.0", "0.3.0");
    z.scan();
    assert!(z.module_job().is_some());
    // A file of another size or name.
    std::fs::write(z.path("fonts-0.3.0.tar.gz"), &FONTS_ARCHIVE[1..]).unwrap();
    std::fs::write(z.path("fonts-0.2.0.tar.gz"), FONTS_ARCHIVE).unwrap();
    z.scan();
    assert!(z.module_job().is_none());
    // The right file: a row from it, and Remove-side rows get none once installed.
    z.fonts_file();
    z.scan();
    assert!(z.module_job().is_some());
    z.b.install("0.3.0", false, &[("app", &component_hash("app")), ("fonts", &component_hash("fonts"))]);
    z.b.updates.forget();
    z.scan();
    assert_eq!(rows(&z.b.updates), [("fonts".to_owned(), ModuleState::Installed)]);
    assert!(z.module_job().is_none());
    assert!(z.b.updates.status().file.is_none_or(|f| f.found.module_parts.is_empty()));
}

#[test]
fn a_damaged_or_changed_module_file_fails_before_the_staged_update_is_touched() {
    let z = zips(serve(MANIFEST, SIG));
    z.modules_bench();
    let fonts = z.fonts_file();
    z.scan();
    let job = z.module_job().unwrap();
    assert_eq!(z.b.run_job(job.clone(), CHARGED), DownloadState::Ready(v("0.3.0")));
    let staged = z.b.staged().unwrap();
    // Damaged, the size the same: named, kept, and the staged update stays.
    let mut bytes = FONTS_ARCHIVE.to_vec();
    bytes[10] ^= 1;
    std::fs::write(&fonts, &bytes).unwrap();
    z.scan();
    let damaged = z.module_job().expect("the size matches");
    assert_eq!(
        z.b.run_job(damaged.clone(), CHARGED),
        DownloadState::Failed(DownloadError::PartDamaged("fonts-0.3.0.tar.gz".into()))
    );
    assert_eq!(std::fs::read(&fonts).unwrap(), bytes, "kept");
    assert_eq!(z.b.staged().unwrap(), staged);
    assert!(z.b.staged_dir().join("fonts/A.ttf").exists() && z.recorded());
    // Changed since the scan: the same.
    std::fs::write(&fonts, &bytes[1..]).unwrap();
    assert_eq!(z.b.run_job(damaged, CHARGED), DownloadState::Failed(DownloadError::FilesChanged));
    assert_eq!(z.b.staged().unwrap(), staged);
    assert!(z.b.staged_dir().join("fonts/A.ttf").exists() && z.recorded());
    assert!(z.b.server.paths().is_empty(), "no request");
}
