//! Settings → Library → Catalogs: the user's OPDS catalogues and where
//! downloaded books go. The list page (`CatalogsPage`) shows one link
//! row per catalogue and Add catalogue; each catalogue opens the editor
//! page (`CatalogPage`), a `Page` in a screen of its own
//! (`CatalogScreen`) because it needs the catalogue's id. The editor
//! holds its preset, name, address, username and password (each typed
//! in a panel above the keyboard, the password never shown), the
//! plain-HTTP warning, *Test connection* on a short-lived thread, and
//! *Remove*. *Save books to* (`CatalogFolderScreen`) is a choice of the
//! library folders built from Books' index snapshot.
//!
//! Everything saves through `Store::update_catalogs` /
//! `update_settings`, so the web app's edits and these share one file.
use std::borrow::Cow;
use std::io::Read;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use crate::geom::Rect;
use crate::i18n::L10n;
use crate::lock::MutexExt;
use crate::opds::client::{Auth, CatalogueClient, ClientError, is_plain_http};
use crate::platform::TextInput;
use crate::platform::Waker;
use crate::platform::wifi::{Hold, Link, Wait};
use crate::screens::books::ConfirmDelete;
use crate::screens::format::sync_address_error;
use crate::screens::{Action, EventCx, RelayoutState, Screen};
use crate::store::Store;
use crate::store::{Catalog, MAX_CATALOG_FIELD_BYTES, MAX_CATALOG_URL_BYTES, MAX_CATALOGS};
use crate::sync::parse_address;
use crate::ui::gesture::Gesture;
use crate::ui::theme::Theme;
use crate::ui::widget::DrawCx;
use crate::ui::widgets::{Button, ButtonKind, List, ListEvent, Pager, PagerEvent, TextField, TopBar, list};

use super::input_panel::{InputPanel, PanelEvent};
use super::model::{Page, Row, RowEvent, RowId, Section};
use super::{Env, PageId, SettingsScreen, save};

#[cfg(test)]
mod tests;

/// Why *Test connection* couldn't reach the catalogue. The client
/// errors map onto the online lookup's words; an HTML answer is no
/// catalogue.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum TestError {
    WifiOff,
    Connecting,
    NoConnection,
    Fetch(crate::net::FetchError),
    Login,
    Forbidden,
    NotFound,
    Status(u16),
    NotCatalog,
}

impl TestError {
    fn message(&self, l10n: L10n) -> String {
        use crate::net::FetchError as F;
        let dev = crate::platform::device_name();
        match self {
            TestError::WifiOff => l10n.fmt("online-err-wifi-off", &[("device", dev.into())]),
            TestError::Connecting => l10n.t("online-err-connecting").into_owned(),
            TestError::NoConnection => l10n.t("online-err-no-connection").into_owned(),
            TestError::Fetch(F::Tls(_)) => l10n.fmt("online-err-tls", &[("device", dev.into())]),
            TestError::Fetch(F::Timeout) => l10n.t("online-err-timeout").into_owned(),
            TestError::Fetch(F::Unreachable(_)) => l10n.t("online-err-unreachable").into_owned(),
            TestError::Fetch(F::Status(429)) => l10n.t("online-err-busy").into_owned(),
            TestError::Fetch(F::Status(code)) => l10n.fmt("online-err-status", &[("code", (*code).into())]),
            TestError::Fetch(F::TooLarge(_)) => l10n.t("online-err-too-large").into_owned(),
            TestError::Fetch(_) => l10n.t("online-err-unreadable").into_owned(),
            TestError::Login => l10n.t("catalog-test-login").into_owned(),
            TestError::Forbidden => l10n.t("catalog-test-forbidden").into_owned(),
            TestError::NotFound | TestError::NotCatalog => l10n.t("catalog-test-not-a-catalog").into_owned(),
            TestError::Status(code) => l10n.fmt("online-err-status", &[("code", (*code).into())]),
        }
    }
}

impl From<ClientError> for TestError {
    fn from(error: ClientError) -> Self {
        match error {
            ClientError::Login => TestError::Login,
            ClientError::Forbidden => TestError::Forbidden,
            ClientError::NotFound => TestError::NotFound,
            ClientError::Status(code) => TestError::Status(code),
            ClientError::Fetch(e) => TestError::Fetch(e),
            ClientError::Save(_) => TestError::NoConnection,
        }
    }
}

/// One preset a catalogue can be added from: its stored key, shown
/// name, the address pattern its address field starts from, and the
/// finished placeholder that hints at the shape. `<computer>` and
/// `<server>` are where the reader types theirs. Kavita's key is part
/// of its address, so it starts from nothing; Gutenberg and Standard
/// Ebooks are finished addresses.
#[derive(Clone, Copy)]
struct Preset {
    key: &'static str,
    name: &'static str,
    pattern: &'static str,
    placeholder: &'static str,
}

const PRESETS: [Preset; 8] = [
    Preset { key: "calibre", name: "Calibre", pattern: "http://", placeholder: "http://<computer>:8080/opds" },
    Preset { key: "calibre-web", name: "calibre-web", pattern: "http://", placeholder: "http://<server>/opds" },
    Preset { key: "cops", name: "COPS", pattern: "http://", placeholder: "http://<server>/feed.php" },
    Preset { key: "kavita", name: "Kavita", pattern: "", placeholder: "http://<server>/api/opds/<key>" },
    Preset { key: "komga", name: "Komga", pattern: "http://", placeholder: "http://<server>/opds/v1.2/catalog" },
    Preset {
        key: "gutenberg",
        name: "Project Gutenberg",
        pattern: "https://www.gutenberg.org/ebooks/search.opds/",
        placeholder: "https://www.gutenberg.org/ebooks/search.opds/",
    },
    Preset {
        key: "standard-ebooks",
        name: "Standard Ebooks",
        pattern: "https://standardebooks.org/feeds/opds",
        placeholder: "https://standardebooks.org/feeds/opds",
    },
    Preset { key: "", name: "Other", pattern: "", placeholder: "https://…" },
];

fn preset_index(key: &str) -> usize {
    PRESETS.iter().position(|p| p.key == key).unwrap_or(PRESETS.len() - 1)
}

fn preset_name(key: &str, l10n: L10n) -> String {
    if key.is_empty() {
        l10n.t("catalog-preset-other").into_owned()
    } else {
        PRESETS[preset_index(key)].name.to_owned()
    }
}

/// The list row's value: "Calibre · http://…" — the address cut so a
/// long Kavita key doesn't crowd the row. A catalogue at no address
/// (a hand edit) reads as its preset's name.
fn catalog_value(catalog: &Catalog, l10n: L10n) -> String {
    if catalog.url.is_empty() {
        preset_name(&catalog.preset, l10n)
    } else {
        let shown: String = catalog.url.chars().take(48).collect();
        let shown = if catalog.url.chars().count() > 48 { format!("{shown}…") } else { shown };
        format!("{} · {shown}", preset_name(&catalog.preset, l10n))
    }
}

/// The Catalogs row's value on the Library page.
pub(super) fn catalogs_summary(store: &Store) -> String {
    let l10n = store.l10n();
    match store.catalogs().len() {
        0 => l10n.t("catalog-none").into_owned(),
        1 => l10n.t("catalog-count-one").into_owned(),
        count => l10n.count("catalog-count", count),
    }
}

/// The *Save books to* row's value: the chosen folder's name, or the
/// built-in default where `catalog_folder` is unset.
pub(super) fn catalog_folder_summary(store: &Store) -> String {
    let l10n = store.l10n();
    match store.settings().catalog_folder.as_deref() {
        Some(folder) => folder_label(folder, &store.library_folders()),
        None => l10n.t("catalog-folder-default").into_owned(),
    }
}

/// A folder's label inside its library roots, as the web app's folder
/// lists spell them (`transfer::books::folder_label`; Phase 9 shares it).
fn folder_label(folder: &std::path::Path, roots: &[PathBuf]) -> String {
    let roots = crate::library::collections::distinct_roots(roots);
    for root in &roots {
        if let Ok(rel) = folder.strip_prefix(root) {
            if rel.as_os_str().is_empty() {
                return crate::library::collections::name(root);
            }
            let tail: String =
                rel.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join(" / ");
            return if roots.len() == 1 {
                tail
            } else {
                format!("{} / {tail}", crate::library::collections::name(root))
            };
        }
    }
    crate::library::collections::name(folder)
}

/// A fresh catalogue id: random hex, so two catalogues added together
/// never collide; a `/dev/urandom` failure falls back to the clock.
fn new_catalog_id() -> String {
    let mut bytes = [0u8; 8];
    if std::fs::File::open("/dev/urandom").is_ok_and(|mut f| f.read_exact(&mut bytes).is_ok()) {
        return bytes.iter().map(|b| format!("{b:02x}")).collect();
    }
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    format!("{nanos:x}")
}

/// The preset-filling address pattern: a scheme alone (`http://`) is
/// where the reader types theirs, so the panel opens on it and its
/// placeholder stays until something of their own is typed.
fn address_shown(typed: &str, preset: &Preset) -> String {
    if typed.is_empty() || typed == preset.pattern { preset.pattern.to_owned() } else { typed.to_owned() }
}

/// The plain-HTTP warning, shown under an `http://` address when a
/// password is set: the login can be read on the network.
fn http_warning(l10n: L10n) -> Cow<'static, str> {
    l10n.t("catalog-http-warning")
}

/// Adds or replaces a catalogue through the one serialized write. A
/// failure is logged (never quoting a field, which can be a password)
/// and reported to the caller.
fn upsert(store: &Store, catalog: &Catalog) -> bool {
    match store.update_catalogs(|catalogs| {
        if let Some(existing) = catalogs.iter_mut().find(|c| c.id == catalog.id) {
            *existing = catalog.clone();
        } else {
            catalogs.push(catalog.clone());
        }
    }) {
        Ok(_) => true,
        Err(e) => {
            log::error!("saving a catalogue: {e:#}");
            false
        }
    }
}

fn find_catalog(store: &Store, id: &str) -> Option<Catalog> {
    store.catalogs().into_iter().find(|c| c.id == id)
}

/// One static row id per catalogue position (the list's rows need ids
/// that outlive a draw; the catalogue's own id arrives with its row).
const CATALOG_ROW_IDS: [&str; 50] = [
    "catalog-0",
    "catalog-1",
    "catalog-2",
    "catalog-3",
    "catalog-4",
    "catalog-5",
    "catalog-6",
    "catalog-7",
    "catalog-8",
    "catalog-9",
    "catalog-10",
    "catalog-11",
    "catalog-12",
    "catalog-13",
    "catalog-14",
    "catalog-15",
    "catalog-16",
    "catalog-17",
    "catalog-18",
    "catalog-19",
    "catalog-20",
    "catalog-21",
    "catalog-22",
    "catalog-23",
    "catalog-24",
    "catalog-25",
    "catalog-26",
    "catalog-27",
    "catalog-28",
    "catalog-29",
    "catalog-30",
    "catalog-31",
    "catalog-32",
    "catalog-33",
    "catalog-34",
    "catalog-35",
    "catalog-36",
    "catalog-37",
    "catalog-38",
    "catalog-39",
    "catalog-40",
    "catalog-41",
    "catalog-42",
    "catalog-43",
    "catalog-44",
    "catalog-45",
    "catalog-46",
    "catalog-47",
    "catalog-48",
    "catalog-49",
];

// ---------------------------------------------------------------------------
// Test connection: a short-lived thread, as in `online::worker`, with its
// own mailbox so only the newest answer arrives.

struct TestMailbox {
    inner: Mutex<TestInbox>,
    waker: Waker,
}

#[derive(Default)]
struct TestInbox {
    latest: u64,
    reply: Option<(u64, Result<(), TestError>)>,
}

struct TestService {
    keeper: Arc<crate::platform::wifi::Keeper>,
    /// For tests: how `wifi::link` reads. Production reads the device.
    link: Box<dyn Fn() -> anyhow::Result<Link> + Send + Sync>,
    wait: std::time::Duration,
}

impl TestService {
    fn new(keeper: Arc<crate::platform::wifi::Keeper>) -> Self {
        Self { keeper, link: Box::new(crate::platform::wifi::link), wait: crate::platform::wifi::CONNECT_WAIT }
    }

    #[cfg(test)]
    fn for_test(
        keeper: Arc<crate::platform::wifi::Keeper>,
        link: Box<dyn Fn() -> anyhow::Result<Link> + Send + Sync>,
        wait: std::time::Duration,
    ) -> Self {
        Self { keeper, link, wait }
    }

    /// Test connection's answer: reach the network, then fetch the
    /// catalogue's address and parse it as a feed. The address and
    /// login go only to the catalogue's origin; errors are mapped
    /// before any logging, which names the host and the status only.
    fn check(&self, catalog: &Catalog, current: &dyn Fn() -> bool) -> Result<(), TestError> {
        let _hold: Option<Hold> = self.reach(current)?;
        let url = catalog.url.trim();
        let auth = Arc::new(Auth::new(url, catalog.username.clone(), catalog.password.clone()));
        let client = CatalogueClient::new(url, auth);
        let answer = client.get(url, crate::opds::atom::FEED_LIMIT).map_err(TestError::from)?;
        let content_type = answer.content_type.as_deref().unwrap_or("");
        let looks_html = content_type.to_ascii_lowercase().contains("html")
            || answer.body.windows(5).any(|w| w.eq_ignore_ascii_case(b"<html") || w.eq_ignore_ascii_case(b"<!doc"));
        if looks_html {
            log::info!("catalogue test at {}: not a catalogue", crate::opds::client::log_host(url));
            return Err(TestError::NotCatalog);
        }
        crate::opds::atom::parse(&answer.body, &answer.final_url, Some(content_type))
            .map_err(|_| TestError::NotCatalog)?;
        Ok(())
    }

    /// Gets on the network: in Automatic mode a hold that waits for
    /// it, in slices so an obsolete test lets its thread go; otherwise
    /// the link is read and Wi-Fi off is its own note.
    fn reach(&self, current: &dyn Fn() -> bool) -> Result<Option<Hold>, TestError> {
        if !self.keeper.auto() {
            match (self.link)() {
                Ok(Link::Off) => return Err(TestError::WifiOff),
                Ok(Link::Connecting) => return Err(TestError::Connecting),
                Ok(Link::Connected) => return Ok(None),
                Err(e) => {
                    log::warn!("catalogues: reading Wi-Fi state: {e:#}");
                    return Ok(None);
                }
            }
        }
        let hold = self.keeper.hold("a catalogue test");
        let deadline = std::time::Instant::now() + self.wait;
        loop {
            let slice = deadline
                .saturating_duration_since(std::time::Instant::now())
                .min(std::time::Duration::from_millis(500));
            match hold.wait_connected(slice) {
                Ok(()) => return Ok(Some(hold)),
                Err(Wait::Failed) => return Err(TestError::NoConnection),
                Err(Wait::TimedOut) if std::time::Instant::now() >= deadline => return Err(TestError::NoConnection),
                Err(Wait::TimedOut) if !current() => return Err(TestError::NoConnection),
                Err(Wait::TimedOut) => {}
            }
        }
    }
}

/// One editor's test requests. Only the newest one's reply arrives;
/// [`cancel`](TestWorker::cancel) (or dropping the worker) forgets it.
///
/// [`receive`]: TestWorker::receive
pub(super) struct TestWorker {
    service: Arc<TestService>,
    mailbox: Arc<TestMailbox>,
}

impl TestWorker {
    fn new(service: Arc<TestService>, waker: Waker) -> Self {
        Self { service, mailbox: Arc::new(TestMailbox { inner: Mutex::default(), waker }) }
    }

    fn advance(&self) -> u64 {
        let mut inbox = self.mailbox.inner.lock_unpoisoned();
        inbox.latest += 1;
        inbox.reply = None;
        inbox.latest
    }

    /// Starts a test, replacing the one before. Returns its ID.
    fn request(&self, catalog: Catalog) -> u64 {
        let id = self.advance();
        let service = self.service.clone();
        let mailbox = self.mailbox.clone();
        let spawned = std::thread::Builder::new().name("catalogue-test".into()).spawn(move || {
            let current = {
                let mailbox = mailbox.clone();
                move || mailbox.inner.lock_unpoisoned().latest == id
            };
            let result = service.check(&catalog, &current);
            {
                let mut inbox = mailbox.inner.lock_unpoisoned();
                if inbox.latest == id {
                    inbox.reply = Some((id, result));
                }
            }
            mailbox.waker.wake();
        });
        if let Err(e) = spawned {
            log::error!("starting a catalogue test: {e}");
            let mut inbox = self.mailbox.inner.lock_unpoisoned();
            if inbox.latest == id {
                inbox.reply = Some((id, Err(TestError::NoConnection)));
            }
        }
        id
    }

    /// The newest test's reply, once.
    fn receive(&self) -> Option<(u64, Result<(), TestError>)> {
        self.mailbox.inner.lock_unpoisoned().reply.take()
    }

    /// Drops whatever was asked for.
    fn cancel(&self) {
        self.advance();
    }
}

impl Drop for TestWorker {
    fn drop(&mut self) {
        self.cancel();
    }
}

// ---------------------------------------------------------------------------
// The list page.

pub(super) struct CatalogsPage {
    env: Env,
}

impl CatalogsPage {
    pub(super) fn new(env: Env) -> Self {
        Self { env }
    }

    /// A new, empty catalogue, saved so the editor opens on a record
    /// that exists. None when it couldn't be saved (the toast says so).
    fn add(&self, cx: &mut EventCx) -> Option<String> {
        let catalog = Catalog {
            id: new_catalog_id(),
            name: String::new(),
            url: String::new(),
            username: String::new(),
            password: String::new(),
            preset: String::new(),
        };
        if upsert(&self.env.store, &catalog) {
            Some(catalog.id)
        } else {
            cx.toast(cx.l10n.t("catalog-save-failed"), None);
            None
        }
    }
}

impl Page for CatalogsPage {
    fn id(&self) -> PageId {
        PageId::Catalogs
    }

    fn sections(&self) -> Vec<Section> {
        let store = &self.env.store;
        let l10n = store.l10n();
        let catalogs = store.catalogs();
        let mut rows: Vec<Row> = catalogs
            .iter()
            .enumerate()
            .map(|(i, catalog)| {
                Row::link(
                    CATALOG_ROW_IDS[i],
                    if catalog.name.trim().is_empty() { catalog_value(catalog, l10n) } else { catalog.name.clone() },
                )
                .value(catalog_value(catalog, l10n))
                .keywords(l10n.keywords("catalog-kw-open"))
            })
            .collect();
        rows.push(
            Row::button("add", l10n.t("catalog-add"), ButtonKind::Secondary)
                .enabled(catalogs.len() < MAX_CATALOGS)
                .keywords(l10n.keywords("catalog-kw-add")),
        );
        let save_to = Row::link("save_to", l10n.t("catalog-save-to"))
            .value(catalog_folder_summary(store))
            .keywords(l10n.keywords("catalog-kw-save-to"))
            .opens(PageId::CatalogFolder);
        let mut sections = vec![Section::new(rows), Section::new(vec![save_to])];
        if catalogs.is_empty() {
            sections.push(Section::new(vec![Row::text("empty", l10n.t("catalog-empty-note"))]));
        }
        sections
    }

    fn on_row(&mut self, id: RowId, event: RowEvent, cx: &mut EventCx) -> Action {
        match (id, event) {
            ("add", RowEvent::Tap) => {
                if let Some(new_id) = self.add(cx) {
                    return Action::Push(Box::new(CatalogScreen::new(cx.theme, cx.screen, self.env.clone(), new_id)));
                }
            }
            ("save_to", RowEvent::Tap) => {
                return Action::Push(PageId::CatalogFolder.open(cx.theme, cx.screen, &self.env));
            }
            _ if id.starts_with("catalog-") && matches!(event, RowEvent::Tap) => {
                let index: usize = id.trim_start_matches("catalog-").parse().unwrap_or(usize::MAX);
                if let Some(catalog) = self.env.store.catalogs().get(index).cloned() {
                    return Action::Push(Box::new(CatalogScreen::new(
                        cx.theme,
                        cx.screen,
                        self.env.clone(),
                        catalog.id,
                    )));
                }
            }
            _ => {}
        }
        Action::None
    }

    fn on_return(&mut self, cx: &mut EventCx) {
        cx.redraw();
    }
}

// ---------------------------------------------------------------------------
// One catalogue's editor page: the `Page` (its rows and fields), wrapped
// below in `CatalogScreen` so the screen can carry the catalogue's id
// through a turn.

/// A login field the panel is typing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Field {
    Name,
    Address,
    Username,
    Password,
}

pub(super) struct CatalogPage {
    env: Env,
    screen: Rect,
    /// The catalogue being edited: the draft as typed, saved per field.
    catalog: Catalog,
    /// The field being typed, with its panel open (built only then).
    editing: Option<(Field, InputPanel)>,
    /// *Remove*'s confirmation, while open.
    confirming_remove: Option<ConfirmDelete<String>>,
    /// *Test connection*'s worker and its in-flight id.
    test: Option<TestWorker>,
    testing: Option<u64>,
    /// *Test connection*'s answer, while the screen is open.
    tested: Option<Result<(), TestError>>,
    /// The login row: each field opens its panel.
    username_field: TextField,
    password_field: TextField,
    test_button: Button,
    remove_button: Button,
    /// `Store::catalog_saves` when the catalogue was last read or saved.
    saves_seen: u64,
}

impl CatalogPage {
    pub(super) fn new(t: &Theme, screen: Rect, env: Env, id: String) -> Self {
        Self::with_service(t, screen, env, id, None)
    }

    fn with_service(t: &Theme, screen: Rect, env: Env, id: String, service: Option<Arc<TestService>>) -> Self {
        let l10n = env.store.l10n();
        let mut catalog = find_catalog(&env.store, &id).unwrap_or_default();
        if catalog.id.is_empty() {
            catalog.id = id;
        }
        let saves_seen = env.store.catalog_saves();
        let service = service.unwrap_or_else(|| Arc::new(TestService::new(env.store.wifi())));
        let worker = TestWorker::new(service, env.waker.clone());
        let _ = t;
        Self {
            env,
            screen,
            catalog,
            editing: None,
            confirming_remove: None,
            test: Some(worker),
            testing: None,
            tested: None,
            username_field: TextField::new(l10n.t("catalog-username")),
            password_field: TextField::new(l10n.t("catalog-password")),
            test_button: Button::new(l10n.t("catalog-test-connection"), ButtonKind::Secondary),
            remove_button: Button::new(l10n.t("catalog-remove"), ButtonKind::Secondary),
            saves_seen,
        }
    }

    /// The catalogue as typed (the draft): an untouched address reads
    /// as its preset's pattern, so tests and saves see the fill.
    fn draft(&self) -> Catalog {
        let preset = &PRESETS[preset_index(&self.catalog.preset)];
        let mut draft = self.catalog.clone();
        draft.url = address_shown(&draft.url, preset);
        draft
    }

    /// Saves the draft, clearing the test's answer. A failure toasts.
    fn persist(&mut self, cx: &mut EventCx) -> bool {
        let mut catalog = self.draft();
        // A scheme-only pattern (`http://`) is never an address: the
        // field stays empty until something of its own is typed.
        let preset = &PRESETS[preset_index(&catalog.preset)];
        if catalog.url == preset.pattern && preset.pattern.ends_with("://") {
            catalog.url = String::new();
        }
        match self.env.store.update_catalogs(|catalogs| {
            if let Some(existing) = catalogs.iter_mut().find(|c| c.id == catalog.id) {
                *existing = catalog.clone();
            } else {
                catalogs.push(catalog.clone());
            }
        }) {
            Ok(_) => {
                self.catalog = catalog;
                self.saves_seen = self.env.store.catalog_saves();
                self.tested = None;
                true
            }
            Err(e) => {
                log::error!("saving a catalogue: {e:#}");
                cx.toast(cx.l10n.t("catalog-save-failed"), None);
                false
            }
        }
    }

    /// Opens `field`'s panel with its saved value; the password's
    /// starts empty.
    fn edit(&mut self, field: Field, t: &Theme, l10n: L10n) {
        let s = self.env.store.settings();
        let (heading, placeholder, value, limit) = match field {
            Field::Name => {
                (l10n.t("catalog-name"), l10n.t("catalog-name"), self.catalog.name.clone(), MAX_CATALOG_FIELD_BYTES)
            }
            Field::Address => {
                let preset = &PRESETS[preset_index(&self.catalog.preset)];
                (
                    l10n.t("catalog-address"),
                    preset.placeholder.into(),
                    address_shown(&self.catalog.url, preset),
                    MAX_CATALOG_URL_BYTES,
                )
            }
            Field::Username => (
                l10n.t("catalog-username"),
                l10n.t("catalog-username"),
                self.catalog.username.clone(),
                MAX_CATALOG_FIELD_BYTES,
            ),
            Field::Password => {
                (l10n.t("catalog-password"), l10n.t("catalog-password"), String::new(), MAX_CATALOG_FIELD_BYTES)
            }
        };
        let mut panel = InputPanel::new(t, self.screen, &s.keyboard_layouts, heading, placeholder, l10n);
        panel.open(t, &value, limit);
        self.editing = Some((field, panel));
    }

    fn close_panel(&mut self) {
        self.editing = None;
    }

    /// Saves what was typed; a value that can't be one stays with a
    /// toast saying why.
    fn save_field(&mut self, cx: &mut EventCx) {
        let Some((field, panel)) = &self.editing else { return };
        let (field, typed) = (*field, panel.field.value().to_owned());
        match field {
            Field::Name => {
                self.catalog.name = typed.trim().to_owned();
            }
            Field::Address => match parse_address(&typed) {
                Ok(address) => {
                    self.catalog.url = address;
                }
                Err(why) => {
                    cx.toast(sync_address_error(why, cx.l10n).into_owned(), None);
                    return;
                }
            },
            Field::Username => {
                self.catalog.username = typed.trim().to_owned();
            }
            Field::Password if typed.is_empty() => {
                cx.toast(cx.l10n.t("catalog-enter-password"), None);
                return;
            }
            Field::Password => {
                self.catalog.password = typed;
            }
        }
        if self.persist(cx) {
            self.close_panel();
        }
    }

    fn apply_input(&mut self, input: &TextInput, cx: &mut EventCx) {
        if matches!(input, TextInput::Submit) {
            self.save_field(cx);
        } else if let Some((_, panel)) = &mut self.editing {
            panel.field.edit(input);
        }
    }

    /// The login fields side by side: the saved username, and dots
    /// for a saved password (never the password itself).
    fn show_login(&mut self, rect: Rect, t: &Theme, l10n: L10n) {
        let (left, right) = halves(rect, t);
        if self.username_field.value() != self.catalog.username {
            self.username_field.edit(&TextInput::Clear);
            self.username_field.edit(&TextInput::Insert(self.catalog.username.clone()));
        }
        self.password_field.placeholder = if self.catalog.password.is_empty() {
            l10n.t("catalog-password")
        } else {
            "••••••••".into()
        };
        self.username_field.place(left);
        self.password_field.place(right);
    }

    /// The address as the row shows it: the typed address, or the
    /// preset's pattern while it is untouched.
    fn address_value(&self) -> String {
        let preset = &PRESETS[preset_index(&self.catalog.preset)];
        if self.catalog.url.is_empty() { preset.pattern.to_owned() } else { self.catalog.url.clone() }
    }

    /// Whether a test can go out: an address is set and none is on
    /// its way.
    fn can_test(&self) -> bool {
        !self.draft().url.trim().is_empty() && self.testing.is_none()
    }

    fn ask_test(&mut self, cx: &mut EventCx) {
        let Some(worker) = &self.test else { return };
        self.tested = None;
        self.testing = Some(worker.request(self.draft()));
        cx.redraw();
    }

    /// Removes this catalogue after the confirmation sheet.
    fn remove(&mut self, cx: &mut EventCx) -> Action {
        let id = self.catalog.id.clone();
        match self.env.store.update_catalogs(|catalogs| catalogs.retain(|c| c.id != id)) {
            Ok(_) => {
                self.saves_seen = self.env.store.catalog_saves();
                Action::Pop
            }
            Err(e) => {
                log::error!("removing a catalogue: {e:#}");
                self.confirming_remove = None;
                cx.toast(cx.l10n.t("catalog-save-failed"), None);
                Action::None
            }
        }
    }

    fn open_remove(&mut self, cx: &mut EventCx) {
        let name = if self.catalog.name.trim().is_empty() {
            catalog_value(&self.catalog, cx.l10n)
        } else {
            self.catalog.name.clone()
        };
        let message = cx.l10n.fmt("catalog-remove-message", &[("name", name.into())]);
        self.confirming_remove = Some(ConfirmDelete::with_action(
            cx.theme,
            cx.screen,
            self.catalog.id.clone(),
            cx.l10n.t("catalog-remove-title"),
            message,
            cx.l10n.t("catalog-remove"),
            crate::gfx::Icon::Trash,
            cx.l10n,
        ));
    }
}

fn halves(rect: Rect, t: &Theme) -> (Rect, Rect) {
    let w = (rect.w - t.mm(3.0)) / 2;
    (Rect::new(rect.x, rect.y, w, rect.h), Rect::new(rect.right() - w, rect.y, w, rect.h))
}

impl Page for CatalogPage {
    fn id(&self) -> PageId {
        PageId::CatalogOne
    }

    fn sections(&self) -> Vec<Section> {
        let store = &self.env.store;
        let l10n = store.l10n();
        let mut rows = vec![
            Row::link("preset", l10n.t("catalog-preset"))
                .value(preset_name(&self.catalog.preset, l10n))
                .keywords(l10n.keywords("catalog-kw-preset"))
                .opens(PageId::CatalogPreset),
            Row::link("name", l10n.t("catalog-name"))
                .value(if self.catalog.name.is_empty() {
                    l10n.t("catalog-not-set").into_owned()
                } else {
                    self.catalog.name.clone()
                })
                .keywords(l10n.keywords("catalog-kw-name")),
            Row::link("address", l10n.t("catalog-address"))
                .value(self.address_value())
                .keywords(l10n.keywords("catalog-kw-address")),
        ];
        if is_plain_http(self.catalog.url.trim()) && !self.catalog.password.is_empty() {
            rows.push(Row::text("http_warning", http_warning(l10n)));
        }
        rows.push(Row::custom("login", l10n.t("catalog-login")).keywords(l10n.keywords("catalog-kw-login")));
        let note = match (self.testing, &self.tested) {
            (Some(_), _) => l10n.t("catalog-testing").into_owned(),
            (None, Some(Ok(()))) => l10n.t("catalog-test-ok").into_owned(),
            (None, Some(Err(e))) => l10n.fmt("catalog-test-error", &[("error", e.message(l10n).into())]),
            (None, None) => l10n.t("catalog-test-idle").into_owned(),
        };
        rows.push(
            Row::custom("test", l10n.t("catalog-test-connection"))
                .keywords(l10n.keywords("catalog-kw-test"))
                .note(note),
        );
        rows.push(Row::custom("remove", l10n.t("catalog-remove")).keywords(l10n.keywords("catalog-kw-remove")));
        let login = rows.split_off(rows.len() - 3);
        vec![Section::new(rows), Section::new(login)]
    }

    fn custom_height(&self, id: RowId, _w: i32, t: &Theme, _text: &mut crate::gfx::TextRenderer) -> i32 {
        if id == "login" { t.target } else { t.button_h }
    }

    fn draw_custom(&mut self, id: RowId, rect: Rect, cx: &mut DrawCx) {
        match id {
            "login" => {
                self.show_login(rect, cx.theme, cx.l10n);
                self.username_field.draw(cx);
                self.password_field.draw(cx);
            }
            "test" => {
                self.test_button.enabled = self.can_test();
                self.test_button.place(rect, cx.theme);
                self.test_button.draw(cx);
            }
            "remove" => {
                self.remove_button.place(rect, cx.theme);
                self.remove_button.draw(cx);
            }
            _ => {}
        }
    }

    fn custom_pressed(&self) -> u32 {
        u32::from(self.test_button.is_pressed()) | (u32::from(self.remove_button.is_pressed()) << 1)
    }

    fn custom_gesture(&mut self, id: RowId, rect: Rect, g: &Gesture, cx: &mut EventCx) -> Action {
        match id {
            "login" => {
                self.show_login(rect, cx.theme, cx.l10n);
                if self.username_field.on_gesture(g) {
                    self.edit(Field::Username, cx.theme, cx.l10n);
                } else if self.password_field.on_gesture(g) {
                    self.edit(Field::Password, cx.theme, cx.l10n);
                }
            }
            "test" => {
                self.test_button.place(rect, cx.theme);
                self.test_button.enabled = self.can_test();
                if self.test_button.on_gesture(g) {
                    self.ask_test(cx);
                }
            }
            "remove" => {
                self.remove_button.place(rect, cx.theme);
                if self.remove_button.on_gesture(g) {
                    self.open_remove(cx);
                }
            }
            _ => {}
        }
        Action::None
    }

    fn on_row(&mut self, id: RowId, event: RowEvent, cx: &mut EventCx) -> Action {
        match (id, event) {
            ("preset", RowEvent::Tap) => {
                return Action::Push(Box::new(CatalogPresetScreen::new(
                    cx.theme,
                    cx.screen,
                    self.env.clone(),
                    self.catalog.id.clone(),
                )));
            }
            ("name", RowEvent::Tap) => self.edit(Field::Name, cx.theme, cx.l10n),
            ("address", RowEvent::Tap) => self.edit(Field::Address, cx.theme, cx.l10n),
            _ => {}
        }
        Action::None
    }

    fn has_overlay(&self) -> bool {
        self.editing.is_some() || self.confirming_remove.is_some()
    }

    fn draw_overlay(&mut self, cx: &mut DrawCx) {
        if let Some((_, panel)) = &mut self.editing {
            panel.draw(cx);
        }
        if let Some(confirm) = &self.confirming_remove {
            confirm.draw(cx);
        }
    }

    fn overlay_gesture(&mut self, g: &Gesture, cx: &mut EventCx) -> Action {
        if let Some(confirm) = &mut self.confirming_remove {
            match confirm.on_gesture(g) {
                Some(true) => {
                    self.confirming_remove.take();
                    return self.remove(cx);
                }
                Some(false) => {
                    self.confirming_remove = None;
                    cx.redraw();
                }
                None => {
                    cx.redraw();
                }
            }
            return Action::None;
        }
        let Some((_, panel)) = &mut self.editing else { return Action::None };
        match panel.on_gesture(g, cx.theme) {
            Some(PanelEvent::Input(input)) => self.apply_input(&input, cx),
            Some(PanelEvent::Cancel) => self.close_panel(),
            Some(PanelEvent::Save) => self.save_field(cx),
            None => {}
        }
        Action::None
    }

    fn on_text_input(&mut self, input: &TextInput, cx: &mut EventCx) -> bool {
        if self.editing.is_none() {
            return false;
        }
        cx.redraw();
        self.apply_input(input, cx);
        true
    }

    fn on_background(&mut self, cx: &mut EventCx) {
        if self.editing.is_some() {
            return;
        }
        let Some((id, result)) = self.test.as_ref().and_then(|w| w.receive()) else { return };
        if self.testing == Some(id) {
            self.testing = None;
            match &result {
                Ok(()) => cx.toast(cx.l10n.t("catalog-connected-toast"), None),
                Err(e) => cx.toast(e.message(cx.l10n), None),
            }
            self.tested = Some(result);
            cx.redraw();
        }
    }

    fn on_return(&mut self, cx: &mut EventCx) {
        // The web app may have edited or removed it meanwhile.
        if self.env.store.catalog_saves() != self.saves_seen {
            self.saves_seen = self.env.store.catalog_saves();
            match find_catalog(&self.env.store, &self.catalog.id) {
                Some(catalog) => {
                    self.catalog = catalog;
                    self.tested = None;
                }
                None => {
                    cx.toast(cx.l10n.t("catalog-removed-elsewhere"), None);
                }
            }
        }
        cx.redraw();
    }

    fn busy(&self) -> bool {
        self.testing.is_some()
    }

    /// A test in flight holds the turn: a rebuilt page would still find
    /// its catalogue, but the answer would have nowhere to land.
    fn can_auto_turn(&self) -> bool {
        self.testing.is_none()
    }
}

/// The editor as a screen: the page's rows drawn by `SettingsPage`, with
/// the catalogue's id kept for the rebuild (`SettingsScreen::Catalog`).
pub(super) struct CatalogScreen {
    page: super::screen::SettingsPage<CatalogPage>,
}

impl CatalogScreen {
    pub(super) fn new(t: &Theme, screen: Rect, env: Env, id: String) -> Self {
        let store = env.store.clone();
        let page = CatalogPage::new(t, screen, env, id);
        Self { page: super::screen::SettingsPage::new(t, screen, store, page) }
    }

    #[cfg(test)]
    fn with_service(t: &Theme, screen: Rect, env: Env, id: String, service: Option<Arc<TestService>>) -> Self {
        let store = env.store.clone();
        let page = CatalogPage::with_service(t, screen, env, id, service);
        Self { page: super::screen::SettingsPage::new(t, screen, store, page) }
    }
}

impl Screen for CatalogScreen {
    fn name(&self) -> &'static str {
        "Catalogue"
    }

    fn relayout_state(&self, state: &mut RelayoutState) {
        state.settings.push(SettingsScreen::Catalog(self.page.page.catalog.id.clone()));
    }

    fn draw(&mut self, cx: &mut DrawCx) {
        self.page.draw(cx);
    }

    fn on_gesture(&mut self, g: Gesture, cx: &mut EventCx) -> Action {
        self.page.on_gesture(g, cx)
    }

    fn on_text_input(&mut self, input: &TextInput, cx: &mut EventCx) -> bool {
        self.page.on_text_input(input, cx)
    }

    fn on_background(&mut self, cx: &mut EventCx) {
        self.page.on_background(cx);
    }

    fn busy(&self) -> bool {
        self.page.busy()
    }

    fn can_auto_turn(&self) -> bool {
        self.page.can_auto_turn()
    }

    fn on_return(&mut self, cx: &mut EventCx) {
        self.page.on_return(cx);
    }

    fn on_sleep(&mut self) {
        self.page.on_sleep();
    }

    fn on_wake(&mut self, now: std::time::Instant) {
        self.page.on_wake(now);
    }

    fn deadline(&self) -> Option<std::time::Instant> {
        self.page.deadline()
    }

    fn on_tick(&mut self, cx: &mut EventCx) -> Action {
        self.page.on_tick(cx)
    }

    fn after_present(&mut self) {
        self.page.after_present();
    }

    fn set_covered(&mut self, covered: bool) {
        self.page.set_covered(covered);
    }

    fn has_pending_work(&self) -> bool {
        self.page.has_pending_work()
    }

    fn run_pending_work(&mut self, cx: &mut EventCx) -> Action {
        self.page.run_pending_work(cx)
    }

    fn exit_refused(&mut self) {
        self.page.exit_refused();
    }
}

// ---------------------------------------------------------------------------
// The preset picker: a list of the presets with a check on the
// catalogue's, like the Language screen. Choosing one saves the
// catalogue with its preset (and the pattern in an untouched address)
// and pops back to the editor.

pub(super) struct CatalogPresetScreen {
    top: TopBar,
    env: Env,
    screen: Rect,
    /// The catalogue whose preset is being chosen.
    id: String,
    list: List,
    pager: Pager,
}

impl CatalogPresetScreen {
    pub(super) fn new(t: &Theme, screen: Rect, env: Env, id: String) -> Self {
        let l10n = env.store.l10n();
        let mut top = TopBar::new(PageId::CatalogPreset.title(l10n), true);
        top.show_battery = true;
        top.place(screen, t);
        let mut this = Self { top, env, screen, id, list: List::new(Vec::new()), pager: Pager::new(1) };
        this.reload(t);
        this
    }

    fn reload(&mut self, t: &Theme) {
        let l10n = self.env.store.l10n();
        let current = find_catalog(&self.env.store, &self.id).map(|c| c.preset).unwrap_or_default();
        let rows = PRESETS
            .iter()
            .map(|preset| {
                let row = list::Row::new(preset_name(preset.key, l10n));
                if preset.key == current { row.check() } else { row }
            })
            .collect();
        let page = self.list.page;
        self.list = List::new(rows);
        self.list.page = page;
        let below = self.screen.split_top(t.top_bar).1;
        let pager_h = t.button_h + t.margin;
        let (list_rect, pager_rect) = (
            Rect { h: below.h - pager_h, ..below },
            Rect::new(below.x + t.margin, below.bottom() - pager_h, below.w - 2 * t.margin, t.button_h),
        );
        self.list.place(list_rect, t.row, t.margin);
        self.pager.place(pager_rect, t);
        self.pager.set(self.list.page, self.list.paging().pages());
    }

    /// Saves preset `index` for this catalogue and pops, filling an
    /// untouched address with the new pattern.
    fn choose(&mut self, index: usize, cx: &mut EventCx) -> Action {
        let Some(mut catalog) = find_catalog(&self.env.store, &self.id) else { return Action::Pop };
        let preset = &PRESETS[index];
        catalog.preset = preset.key.to_owned();
        if catalog.url.is_empty() || PRESETS.iter().any(|p| p.pattern == catalog.url) {
            catalog.url = preset.pattern.to_owned();
        }
        if !upsert(&self.env.store, &catalog) {
            cx.toast(cx.l10n.t("catalog-save-failed"), None);
            return Action::None;
        }
        Action::Pop
    }
}

impl Screen for CatalogPresetScreen {
    fn name(&self) -> &'static str {
        PageId::CatalogPreset.log_name()
    }

    fn fills_canvas(&self) -> bool {
        true
    }

    fn relayout_state(&self, state: &mut RelayoutState) {
        state.settings.push(SettingsScreen::CatalogPreset(self.id.clone()));
    }

    fn can_auto_turn(&self) -> bool {
        true
    }

    fn on_return(&mut self, cx: &mut EventCx) {
        self.reload(cx.theme);
        cx.redraw();
    }

    fn draw(&mut self, cx: &mut DrawCx) {
        self.top.draw(cx);
        self.list.draw(cx);
        if self.pager.visible() {
            self.pager.draw(cx);
        }
    }

    fn on_gesture(&mut self, g: Gesture, cx: &mut EventCx) -> Action {
        cx.redraw();
        if self.top.on_gesture(&g) {
            return Action::Pop;
        }
        if let Gesture::Swipe { dir, from, .. } = g
            && self.list.rect().contains(from)
            && let Some(page) = self.pager.on_swipe(dir)
        {
            self.list.page = page;
            return Action::None;
        }
        if let Some(PagerEvent::Changed(page)) = self.pager.on_gesture(&g) {
            self.list.page = page;
            return Action::None;
        }
        if let Some(ListEvent::Tapped(i)) = self.list.on_gesture(&g) {
            return self.choose(i, cx);
        }
        Action::None
    }

    fn on_key(&mut self, key: crate::platform::KeyAction, cx: &mut EventCx) -> Action {
        if let Some(page) = self.pager.on_key(key) {
            self.list.page = page;
            cx.redraw();
        }
        Action::None
    }
}

// ---------------------------------------------------------------------------
// Save books to: a choice of the library folders, like Library folders
// above it. The folders come from Books' index snapshot (`Env::library`,
// shared as-is when Settings opened over Books; never read from disk or
// waited on here, and none means the library folders alone); each is a
// row with its label, a check where chosen, and the built-in default
// first.

pub(super) struct CatalogFolderScreen {
    top: TopBar,
    store: Store,
    /// Books' index snapshot (`Env::library`), shared as-is; the
    /// subfolders it names are the ones offered. Held for the screen's
    /// life, so a reload after `on_return` offers the same folders.
    library: Option<Arc<crate::library::LibraryIndex>>,
    /// The screen's size, for placing the list.
    screen: Rect,
    list: List,
    pager: Pager,
    /// The offered folders in row order (the default row is first and
    /// has no entry here).
    folders: Vec<PathBuf>,
    /// `Store::settings_saves` when the folders were read.
    settings_seen: u64,
}

impl CatalogFolderScreen {
    pub(super) fn new(
        t: &Theme,
        screen: Rect,
        store: Store,
        library: Option<Arc<crate::library::LibraryIndex>>,
    ) -> Self {
        let l10n = store.l10n();
        let mut top = TopBar::new(PageId::CatalogFolder.title(l10n), true);
        top.show_battery = true;
        top.place(screen, t);
        let mut this = Self {
            top,
            store,
            library,
            screen,
            list: List::new(Vec::new()),
            pager: Pager::new(1),
            folders: Vec::new(),
            settings_seen: 0,
        };
        this.settings_seen = this.store.settings_saves();
        this.reload(t);
        this
    }

    /// The library folders to offer, from Books' index snapshot: the
    /// saved library folders that exist, then their subfolders that
    /// hold books (from the snapshot's Collections), each with its
    /// label. With no snapshot (no Books under Settings), the library
    /// folders alone are offered. A folder outside every library root
    /// is never offered.
    fn offered(&self) -> Vec<PathBuf> {
        let store = &self.store;
        let roots = store.library_folders();
        let tree =
            self.library.as_deref().map(|index| crate::library::collections::Collections::from_index(index, &roots));
        let mut existing: Vec<PathBuf> = Vec::new();
        for root in &roots {
            if root.is_dir() && !existing.contains(root) {
                existing.push(root.clone());
            }
        }
        let mut subs: Vec<PathBuf> = tree.as_ref().map_or_else(Vec::new, |tree| {
            tree.folders.keys().filter(|p| !existing.contains(*p) && p.is_dir()).cloned().collect()
        });
        subs.sort_by_cached_key(|p| {
            let root_pos = roots.iter().position(|r| p.starts_with(r)).unwrap_or(usize::MAX);
            (root_pos, folder_label(p, &roots).to_lowercase(), p.clone())
        });
        let mut out = Vec::new();
        for root in &existing {
            out.push(root.clone());
            for sub in subs.iter().filter(|p| p.starts_with(root)) {
                out.push(sub.clone());
            }
        }
        out
    }

    fn reload(&mut self, t: &Theme) {
        let l10n = self.store.l10n();
        let chosen = self.store.settings().catalog_folder;
        self.folders = self.offered();
        let mut rows = vec![{
            let mut row = list::Row::new(l10n.t("catalog-folder-default-row"));
            if chosen.is_none() {
                row = row.check();
            }
            row.sub(l10n.t("catalog-folder-auto").into_owned())
        }];
        for folder in &self.folders {
            let mut row = list::Row::new(folder_label(folder, &self.store.library_folders()));
            if chosen.as_deref() == Some(folder.as_path()) {
                row = row.check();
            }
            rows.push(row);
        }
        let page = self.list.page;
        self.list = List::new(rows);
        self.list.page = page;
        let below = self.screen.split_top(t.top_bar).1;
        let pager_h = t.button_h + t.margin;
        let (list_rect, pager_rect) = (
            Rect { h: below.h - pager_h, ..below },
            Rect::new(below.x + t.margin, below.bottom() - pager_h, below.w - 2 * t.margin, t.button_h),
        );
        self.list.place(list_rect, t.row, t.margin);
        self.pager.place(pager_rect, t);
        self.pager.set(self.list.page, self.list.paging().pages());
    }

    /// Saves the choice and pops back to the Catalogs list.
    fn choose(&mut self, index: usize, cx: &mut EventCx) -> Action {
        let folder = if index == 0 { None } else { self.folders.get(index - 1).cloned() };
        let store = self.store.clone();
        save(&store, cx, "settings-what-catalog-folder", |s| s.catalog_folder = folder);
        self.settings_seen = self.store.settings_saves();
        Action::Pop
    }

    #[cfg(test)]
    fn row_rect(&self, i: usize) -> Rect {
        self.list.row_rect(i)
    }

    #[cfg(test)]
    fn offered_folders(&self) -> &[PathBuf] {
        &self.folders
    }
}

impl Screen for CatalogFolderScreen {
    fn name(&self) -> &'static str {
        PageId::CatalogFolder.log_name()
    }

    fn fills_canvas(&self) -> bool {
        true
    }

    fn relayout_state(&self, state: &mut RelayoutState) {
        state.settings.push(SettingsScreen::Page(PageId::CatalogFolder));
    }

    fn can_auto_turn(&self) -> bool {
        true
    }

    fn on_return(&mut self, cx: &mut EventCx) {
        self.reload(cx.theme);
        cx.redraw();
    }

    fn draw(&mut self, cx: &mut DrawCx) {
        self.top.draw(cx);
        self.list.draw(cx);
        if self.pager.visible() {
            self.pager.draw(cx);
        }
    }

    fn on_gesture(&mut self, g: Gesture, cx: &mut EventCx) -> Action {
        cx.redraw();
        if self.top.on_gesture(&g) {
            return Action::Pop;
        }
        if let Gesture::Swipe { dir, from, .. } = g
            && self.list.rect().contains(from)
            && let Some(page) = self.pager.on_swipe(dir)
        {
            self.list.page = page;
            return Action::None;
        }
        if let Some(PagerEvent::Changed(page)) = self.pager.on_gesture(&g) {
            self.list.page = page;
            return Action::None;
        }
        if let Some(ListEvent::Tapped(i)) = self.list.on_gesture(&g) {
            return self.choose(i, cx);
        }
        Action::None
    }

    fn on_key(&mut self, key: crate::platform::KeyAction, cx: &mut EventCx) -> Action {
        if let Some(page) = self.pager.on_key(key) {
            self.list.page = page;
            cx.redraw();
        }
        Action::None
    }

    /// The choice saved elsewhere (the web app) shows on return; a
    /// settings save since the folders were read reloads them.
    fn on_background(&mut self, cx: &mut EventCx) {
        if self.store.settings_saves() != self.settings_seen {
            self.settings_seen = self.store.settings_saves();
            self.reload(cx.theme);
            cx.redraw();
        }
    }
}
