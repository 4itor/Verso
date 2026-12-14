//! In-app updates, the app's side. The update check: a worker thread
//! fetches the signed release manifest, verifies it, works out what would
//! change and saves the result in `state.json`; Settings shows it. The
//! download: another worker fetches the changed components' archives,
//! verifies and stages them for the launcher (`download.rs`). The same
//! worker installs or removes a module (an optional component): the plan
//! keeps the release version, and an install needs the device up to date
//! with the newest release. After an update, "What's new" (`whats_new.rs`).
//!
//! In Automatic Wi-Fi mode, checks asked for in Settings, downloads and
//! module installs hold Wi-Fi and wait for a network. Automatic checks run
//! over Wi-Fi that's already connected, except the daily one: at start and
//! wake, once [`DAILY_CHECK`] has passed since a successful check and since
//! it last did this, it turns Wi-Fi on itself (with enough battery). Wi-Fi
//! joining a network for something else runs a check that's due
//! (`check_on_connect`).
mod checking;
pub mod download;
mod files;
mod jobs;
mod keep_awake;
mod launch;
mod network;
mod state;
mod status;
pub mod whats_new;

use crate::lock::MutexExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use verso_update::check::{self, Module, ModuleRefusal, ModuleState, Offer, Outcome, Refusal, State};
use verso_update::launcher::{self, Rollback};
use verso_update::stage::{AWAKE_MARKER, Staged};
use verso_update::{INSTALLED_PATH, Installed, MAX_MANIFEST_BYTES, MAX_SIGNATURE_BYTES, Manifest, Version};

use crate::net::{Client, FetchError};
use crate::platform::wifi::{self, Hold, Keeper, Link};
use crate::platform::{Battery, Waker, awake};
use download::{DownloadError, Pacer, Step};
use whats_new::{Due, WhatsNew};

use checking::fetch_release;
pub use files::{FileOffer, ModuleFile, OfferSource};
pub use launch::{can_install, mark_started, mark_started_soon, rollback_details};
#[cfg(test)]
use status::offered;

/// The newest release, on the R2 bucket that
/// `.github/workflows/updates-mirror.yml` fills from each published GitHub
/// Release: each platform's manifest ([`manifest_path`]) under this folder.
/// Archive URLs resolve against the manifest. `VERSO_UPDATE_URL` replaces it.
pub const RELEASES_URL: &str = "https://updates.verso-reader.app/";

/// A platform's manifest in a release folder: the Kindle's `latest.json`
/// at its root, the Kobo's in `kobo/` with the Kobo's archives beside it.
/// Both list the same versions; the components differ.
fn manifest_path(kobo: bool) -> &'static str {
    if kobo { "kobo/latest.json" } else { "latest.json" }
}

/// The manifest address: `configured` (`VERSO_UPDATE_URL`) when it names
/// one, the platform's manifest in it when it's a folder ending in `/`,
/// else the platform's manifest in [`RELEASES_URL`].
fn manifest_url(configured: Option<&str>, kobo: bool) -> String {
    match configured.filter(|u| !u.trim().is_empty()) {
        Some(folder) if folder.ends_with('/') => format!("{folder}{}", manifest_path(kobo)),
        Some(url) => url.to_owned(),
        None => format!("{RELEASES_URL}{}", manifest_path(kobo)),
    }
}
/// A check is two small files; give up rather than keep a thread waiting.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const CHECK_TIMEOUT: Duration = Duration::from_secs(30);
/// An archive download gives up when no data arrives for this long; a
/// retry continues where it stopped.
const IDLE_TIMEOUT: Duration = Duration::from_secs(20);
/// How often a wait for Wi-Fi looks at Cancel.
const WIFI_POLL: Duration = Duration::from_millis(250);
/// After a wake Wi-Fi takes about a minute to reconnect, so a due check
/// looks at it every [`WAKE_POLL`] until [`WAKE_WINDOW`] has passed.
const WAKE_POLL: Duration = Duration::from_secs(5);
const WAKE_WINDOW: Duration = Duration::from_secs(120);
/// In Automatic Wi-Fi mode, how long after the last successful check an
/// automatic one turns Wi-Fi on for itself.
pub const DAILY_CHECK: u64 = 24 * 60 * 60;

/// This build's version.
pub fn app_version() -> Version {
    env!("CARGO_PKG_VERSION").parse().expect("the crate version is a release version")
}

/// Where release files live: the storage root that component install
/// folders are relative to.
#[derive(Clone, Debug)]
pub struct Paths {
    pub root: PathBuf,
    /// The device this is for: picks the zip names update files have.
    pub platform: verso_update::Platform,
    /// Where update files are looked for: (key, folder). See [`Paths::drops`].
    pub drops: Vec<(&'static str, PathBuf)>,
}

impl Paths {
    /// The paths of a `platform` device whose install root is `root`.
    pub fn at(root: PathBuf, platform: verso_update::Platform) -> Self {
        let drops = Self::drops(platform, &root);
        Self { root, platform, drops }
    }

    /// The folders update files are looked for in, under `root`. The
    /// Kindle: its drive (`top`, the root) and `documents`. The Kobo: its
    /// drive (`top`), which is the parent of a root named `.adds`, where its
    /// zip unpacks. One rule for the device and the simulator.
    pub fn drops(platform: verso_update::Platform, root: &Path) -> Vec<(&'static str, PathBuf)> {
        match platform {
            verso_update::Platform::Kindle => vec![("top", root.to_owned()), ("documents", root.join("documents"))],
            verso_update::Platform::Kobo => {
                let top = match root.file_name() {
                    Some(name) if name == ".adds" => {
                        root.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."))
                    }
                    _ => root,
                };
                vec![("top", top.to_owned())]
            }
        }
    }

    /// The device's install root (`/mnt/us` on the Kindle). Without one (the
    /// simulator and unit tests) a pretend root in the data folder,
    /// `<data>/device`. `VERSO_STORAGE_ROOT` replaces either.
    pub fn for_device(data: &Path) -> Self {
        let root = std::env::var_os("VERSO_STORAGE_ROOT").map(PathBuf::from).unwrap_or_else(|| {
            crate::platform::storage::paths().install_root.clone().unwrap_or_else(|| data.join("device"))
        });
        Self::at(root, crate::platform::release_platform())
    }

    fn installed(&self) -> PathBuf {
        self.root.join(INSTALLED_PATH)
    }

    fn state(&self) -> PathBuf {
        self.root.join(check::STATE_PATH)
    }

    fn awake_marker(&self) -> PathBuf {
        self.root.join(AWAKE_MARKER)
    }
}

/// Where releases come from and which keys may sign them.
#[derive(Clone, Debug)]
pub struct Source {
    /// The manifest; its signature is the same address plus `.minisig`.
    pub url: String,
    pub keys: Vec<String>,
}

impl Source {
    /// The public releases, or `VERSO_UPDATE_URL` (a manifest address, or a
    /// release folder ending in `/`, laid out like the public one). The
    /// simulator also trusts the public key file named by `VERSO_UPDATE_KEY`,
    /// for testing against a local server with a throwaway key.
    pub fn configured() -> Self {
        let url = manifest_url(
            std::env::var("VERSO_UPDATE_URL").ok().as_deref(),
            crate::platform::release_platform() == verso_update::Platform::Kobo,
        );
        let keys = verso_update::release_keys().into_iter().map(str::to_owned).chain(test_key()).collect();
        Self { url, keys }
    }

    fn signature_url(&self) -> String {
        format!("{}.minisig", self.url)
    }

    /// Plain HTTP only for a local test server someone configured.
    fn https_only(&self) -> bool {
        !self.url.starts_with("http://")
    }
}

/// How long a check may take: per connection, and per request.
#[derive(Clone, Copy, Debug)]
pub struct Timeouts {
    pub connect: Duration,
    pub total: Duration,
    /// For archives: the longest wait for more data.
    pub idle: Duration,
    /// After a wake: how often to look for a network, and for how long.
    pub wake_poll: Duration,
    pub wake_window: Duration,
    /// Automatic Wi-Fi: the longest wait for a network.
    pub wifi: Duration,
}

impl Default for Timeouts {
    fn default() -> Self {
        Self {
            connect: CONNECT_TIMEOUT,
            total: CHECK_TIMEOUT,
            idle: IDLE_TIMEOUT,
            wake_poll: WAKE_POLL,
            wake_window: WAKE_WINDOW,
            wifi: wifi::CONNECT_WAIT,
        }
    }
}

/// The simulator's extra trusted key (`VERSO_UPDATE_KEY`). Never on the
/// Kindle: only the built-in keys may sign what it installs.
fn test_key() -> Option<String> {
    if !cfg!(feature = "desktop") {
        return None;
    }
    let path = std::env::var_os("VERSO_UPDATE_KEY")?;
    std::fs::read_to_string(&path).map_err(|e| log::error!("VERSO_UPDATE_KEY {}: {e}", Path::new(&path).display())).ok()
}

/// Why a check found nothing to act on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CheckError {
    WifiOff,
    /// Wi-Fi is on but hasn't joined a network.
    NotConnected,
    /// Automatic Wi-Fi didn't join a network in time.
    NoConnection,
    Fetch(FetchError),
    /// The manifest or its signature was refused.
    Release(verso_update::Error),
    Refused(Refusal),
    /// `installed.json` or `state.json` couldn't be read.
    Unread,
}

impl CheckError {
    /// What `state.json` remembers of it.
    pub fn failure(&self) -> CheckFailure {
        use verso_update::Error as R;
        match self {
            CheckError::WifiOff => CheckFailure::WifiOff,
            CheckError::NotConnected => CheckFailure::NotConnected,
            CheckError::NoConnection => CheckFailure::NoConnection,
            CheckError::Fetch(FetchError::Timeout) => CheckFailure::Timeout,
            CheckError::Fetch(FetchError::Unreachable(_)) => CheckFailure::Unreachable,
            CheckError::Fetch(FetchError::Tls(_)) => CheckFailure::Tls,
            CheckError::Fetch(FetchError::Status(404)) => CheckFailure::NotFound,
            CheckError::Fetch(FetchError::Status(code)) => CheckFailure::Status(*code),
            CheckError::Fetch(FetchError::TooLarge(_)) => CheckFailure::TooLarge,
            CheckError::Fetch(FetchError::Insecure(_)) => CheckFailure::Insecure,
            CheckError::Fetch(FetchError::Other(_)) => CheckFailure::Download,
            CheckError::Release(R::NoKeys) => CheckFailure::NoKeys,
            CheckError::Release(R::UnsupportedFormat(_)) | CheckError::Refused(Refusal::NeedsNewerApp { .. }) => {
                CheckFailure::NeedsNewer
            }
            CheckError::Release(R::Manifest(_)) => CheckFailure::Manifest,
            CheckError::Release(_) => CheckFailure::Unsigned,
            CheckError::Refused(Refusal::Stale { .. }) => CheckFailure::Stale,
            CheckError::Unread => CheckFailure::Unread,
        }
    }

    /// Wi-Fi wasn't ready, so nothing was tried.
    fn before_network(&self) -> bool {
        matches!(self, CheckError::WifiOff | CheckError::NotConnected | CheckError::NoConnection)
    }

    /// The network didn't answer, which is usual while Wi-Fi reconnects.
    fn no_answer(&self) -> bool {
        matches!(self, CheckError::Fetch(FetchError::Timeout | FetchError::Unreachable(_)))
    }
}

/// A failed check as `state.json` keeps it (`State::error`): a code
/// in no language, which the screens put in words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckFailure {
    WifiOff,
    NotConnected,
    NoConnection,
    Timeout,
    Unreachable,
    Tls,
    NotFound,
    /// Any other HTTP error status.
    Status(u16),
    TooLarge,
    Insecure,
    Download,
    NoKeys,
    NeedsNewer,
    Manifest,
    Unsigned,
    Stale,
    Unread,
    /// A code this version doesn't know, or the English sentence that
    /// Verso 0.x saved before the codes.
    Unknown,
}

impl CheckFailure {
    const CODES: [(CheckFailure, &str); 16] = [
        (CheckFailure::WifiOff, "wifi-off"),
        (CheckFailure::NotConnected, "not-connected"),
        (CheckFailure::NoConnection, "no-connection"),
        (CheckFailure::Timeout, "timeout"),
        (CheckFailure::Unreachable, "unreachable"),
        (CheckFailure::Tls, "tls"),
        (CheckFailure::NotFound, "not-found"),
        (CheckFailure::TooLarge, "too-large"),
        (CheckFailure::Insecure, "insecure"),
        (CheckFailure::Download, "download"),
        (CheckFailure::NoKeys, "no-keys"),
        (CheckFailure::NeedsNewer, "needs-newer"),
        (CheckFailure::Manifest, "manifest"),
        (CheckFailure::Unsigned, "unsigned"),
        (CheckFailure::Stale, "stale"),
        (CheckFailure::Unread, "unread"),
    ];

    /// Saved in `state.json`: never change one.
    pub fn code(self) -> String {
        match self {
            CheckFailure::Status(status) => format!("http-{status}"),
            CheckFailure::Unknown => "unknown".to_owned(),
            known => Self::CODES.iter().find(|(f, _)| *f == known).map_or("unknown", |(_, code)| code).to_owned(),
        }
    }

    /// The failure `code` names; `Unknown` for anything else.
    pub fn parse(code: &str) -> Self {
        if let Some(status) = code.strip_prefix("http-").and_then(|s| s.parse().ok()) {
            return CheckFailure::Status(status);
        }
        Self::CODES.iter().find(|(_, c)| *c == code).map_or(CheckFailure::Unknown, |(f, _)| *f)
    }
}

impl From<FetchError> for CheckError {
    fn from(e: FetchError) -> Self {
        CheckError::Fetch(e)
    }
}

/// What Settings shows.
#[derive(Clone, Debug)]
pub struct Status {
    /// A check is talking to the server.
    pub checking: bool,
    pub state: State,
    /// The installed release (the running app's version without
    /// `installed.json`).
    pub current: Version,
    /// A development install (or none recorded): no automatic checks.
    pub dev: bool,
    /// The last check asked for in Settings couldn't start (Wi-Fi). Not
    /// saved: it's about this moment.
    pub problem: Option<CheckError>,
    /// The download asked for in this session: where it is, or how it
    /// ended. None until one is started.
    pub download: Option<DownloadState>,
    /// The update files the last scan found; None before one, or with none.
    pub file: Option<Arc<FileOffer>>,
    /// "Later" was chosen for the offered file ([`Updates::postpone`]).
    pub file_later: bool,
    /// Cancel was pressed and the download is stopping.
    pub cancelling: bool,
    /// Changes whenever anything above does.
    pub revision: u64,
}

/// What the download worker stages for the launcher.
#[derive(Clone, PartialEq, Eq)]
pub enum Job {
    /// The release the person agreed to, from the network.
    Update(Version),
    /// The update found in a file on the device, as offered when it was
    /// started (a rescan can replace the offer). Never goes online.
    UpdateFromFiles(Arc<FileOffer>),
    /// A module of the newest release, by component id.
    InstallModule(String),
    /// A module not installed, from its part file on the device and the kept
    /// release of the installed version, as found when it was started. Never
    /// goes online.
    InstallModuleFromFile(Arc<ModuleFile>),
    /// An installed module: nothing to download.
    RemoveModule(String),
}

impl Job {
    /// The version of an update job (either source); None for a module job.
    pub fn update_version(&self) -> Option<&Version> {
        match self {
            Job::Update(version) => Some(version),
            Job::UpdateFromFiles(offer) => offer.offer().map(|o| &o.version),
            Job::InstallModule(_) | Job::InstallModuleFromFile(_) | Job::RemoveModule(_) => None,
        }
    }
}

impl std::fmt::Debug for Job {
    /// The offer's manifest and files stay out of the logs.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Job::Update(version) => f.debug_tuple("Update").field(version).finish(),
            Job::UpdateFromFiles(_) => f.debug_tuple("UpdateFromFiles").field(&self.update_version()).finish(),
            Job::InstallModule(id) => f.debug_tuple("InstallModule").field(id).finish(),
            Job::InstallModuleFromFile(file) => f.debug_tuple("InstallModuleFromFile").field(&file.part.id).finish(),
            Job::RemoveModule(id) => f.debug_tuple("RemoveModule").field(id).finish(),
        }
    }
}

/// A download's progress or result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DownloadState {
    Working(Step),
    /// Staged and ready for the launcher to install: the version it
    /// installs (a module change keeps the installed one).
    Ready(Version),
    Failed(DownloadError),
}

struct Inner {
    /// None until `installed.json` and `state.json` were read.
    installed: Option<Option<Installed>>,
    state: State,
    /// When reading them last failed (`Updates::lock`).
    read_failed: Option<Instant>,
    /// A worker thread exists (a check or a download).
    running: bool,
    /// The worker is a download.
    downloading: bool,
    download: Option<DownloadState>,
    /// Settings asked for a check (the worker skips the automatic rules).
    manual: bool,
    checking: bool,
    /// A thread waits for Wi-Fi after a wake, until then.
    wake_until: Option<Instant>,
    problem: Option<CheckError>,
    /// Counts changes of `state` handed to `save`, to write them in order.
    saves: u64,
    /// What the last scan for update files found (`files.rs`).
    file: Option<Arc<FileOffer>>,
    /// The file "Later" was chosen for, until the next start.
    file_later: Option<files::Stamp>,
    /// The installed version's kept release manifest, verified by the
    /// `update-files` worker (`files.rs`); screens never read the disk.
    kept: Option<Arc<Manifest>>,
    /// The `update-files` worker is deleting files an update used
    /// (`files.rs`): no download may start meanwhile.
    settling: bool,
}

impl Inner {
    /// The files couldn't be read: `state` is the default and
    /// `installed` unknown, so nothing may be saved or staged from them.
    fn unread(&self) -> bool {
        self.installed.is_none()
    }

    /// Whether an automatic check should run. Never on development installs.
    fn auto_due(&self, now: u64) -> bool {
        let dev = self.installed.as_ref().and_then(Option::as_ref).is_none_or(|i| i.dev);
        !dev && check::auto_check_due(&self.state, now)
    }

    /// Whether an automatic check may turn Wi-Fi on for itself: due, and
    /// in the last [`DAILY_CHECK`] neither a successful check nor another
    /// try that turned it on, however that one ended.
    fn daily_due(&self, now: u64) -> bool {
        let recent = |time: Option<u64>| time.is_some_and(|t| t <= now && now - t < DAILY_CHECK);
        self.auto_due(now) && !recent(self.state.checked) && !recent(self.state.woke_wifi)
    }
}

/// How a check or download gets on the network.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reach {
    /// Only over Wi-Fi that's already connected.
    Connected,
    /// In Automatic Wi-Fi mode, turns Wi-Fi on and waits for a network.
    TurnOn,
}

/// What the updater asks of the device; tests replace it.
pub(crate) struct Device {
    pub link: Box<dyn Fn() -> anyhow::Result<Link> + Send + Sync>,
    pub clock: Box<dyn Fn() -> u64 + Send + Sync>,
    /// Whether the device is kept from sleeping on its idle timeout…
    pub kept_awake: Box<dyn Fn() -> anyhow::Result<bool> + Send + Sync>,
    /// …and changing it.
    pub keep_awake: Box<dyn Fn(bool) -> anyhow::Result<()> + Send + Sync>,
    /// Bytes free on the filesystem holding a path.
    pub free_space: Box<download::FreeSpace>,
    /// Holds Wi-Fi in Automatic mode.
    pub wifi: Option<Arc<Keeper>>,
}

impl Device {
    fn real(wifi: Arc<Keeper>) -> Self {
        Self {
            link: Box::new(wifi::link),
            clock: Box::new(unix_now),
            kept_awake: Box::new(awake::kept_awake),
            keep_awake: Box::new(awake::keep_awake),
            free_space: Box::new(download::free_space),
            wifi: Some(wifi),
        }
    }
}

/// The update check and download, shared by the startup check, Settings
/// and the update screen.
pub struct Updates {
    paths: Paths,
    source: Source,
    app: Version,
    timeouts: Timeouts,
    device: Device,
    /// Set by Cancel; the download stops at its next step.
    cancel: AtomicBool,
    /// A download's `KeepAwake` guard is held: powerd ignores the power
    /// button meanwhile.
    awake: AtomicBool,
    /// Guards held (an update and dictionary downloads may overlap), and
    /// whether the last one to go turns keep-awake back off.
    awake_holders: Mutex<(usize, bool)>,
    inner: Mutex<Inner>,
    /// The `update-files` worker, apart from `Inner::running`: a scan never
    /// drops a check or a download.
    files: Mutex<files::Worker>,
    /// Changes whenever `status()` would: bumped under `inner`'s lock
    /// after each change, read without it.
    revision: AtomicU64,
    /// The last of `Inner::saves` written to `state.json`; shared with the
    /// threads `save_later` starts.
    written: Arc<Mutex<u64>>,
}

impl Updates {
    pub fn new(paths: Paths, source: Source, wifi: Arc<Keeper>) -> Self {
        Self::with(paths, source, app_version(), Device::real(wifi))
    }

    fn with(paths: Paths, source: Source, app: Version, device: Device) -> Self {
        let inner = Inner {
            installed: None,
            state: State::default(),
            read_failed: None,
            running: false,
            downloading: false,
            download: None,
            manual: false,
            checking: false,
            wake_until: None,
            problem: None,
            saves: 0,
            file: None,
            file_later: None,
            kept: None,
            settling: false,
        };
        let (cancel, awake) = (AtomicBool::new(false), AtomicBool::new(false));
        let (inner, written) = (Mutex::new(inner), Arc::new(Mutex::new(0)));
        let files = Mutex::new(files::Worker::default());
        let (awake_holders, revision) = (Mutex::new((0, false)), AtomicU64::new(0));
        let timeouts = Timeouts::default();
        Self { paths, source, app, timeouts, device, cancel, awake, awake_holders, inner, files, revision, written }
    }
}

/// Restores "keep awake" when a download ends, however it ends (short of
/// the process dying: see [`Updates::restore_awake_after_crash`]).
struct KeepAwake<'a> {
    updates: &'a Updates,
}

/// [`KeepAwake`] that owns its updater, for dictionary downloads.
pub(crate) struct AwakeGuard(Arc<Updates>);

pub fn unix_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

#[cfg(test)]
mod tests;
