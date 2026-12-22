//! Small, versioned JSON records. Rename replaces a complete file atomically.
//!
//! `Store` owns paths under `<data>/` (`settings.json`, `library.json`,
//! `home.json`, `opened.json`, `library-navigation.json`, `reading-speed.json`,
//! `books/<id>.json`, `covers/`, `annotations/`, `dictionaries.json`,
//! `dictionary-folders.json`, `catalogs.json`), caches normalized `Settings`, and coordinates
//! shared lazy handles (`dictionary_service`, `library_worker`, `updates`, `sync`, `wifi`).
//! Atomic counters (`settings_saves`, `catalog_saves`, `book_saves`, `bulk_saves`) keep cached
//! readers/writers coherent without polling FUSE. Worker clones strip service
//! handles so threads never hold `Arc` cycles. `Store::freeze` silences all
//! writes before `EXIT_RESTART` after developer live-data edits.
mod atomic;
mod catalogs;
mod dictionary_folders;
mod home;
pub mod navigation;
pub mod position;
mod settings;
mod synopsis;
use crate::document::Position;
use crate::library::LibraryIndex;
use crate::library::collections::{Navigation, distinct_roots, normalize};
use crate::lock::MutexExt;
pub use crate::online::translate::Provider as TranslateProvider;
pub use crate::platform::{DarkPictures, DarkRefresh, Orientation};
pub use crate::reader::TapZones;
use anyhow::{Context, Result};
pub(crate) use atomic::{atomic, atomic_batch, atomic_bytes, read, read_checked, read_to_edit, set_aside};
use atomic::{atomic_batch_with_progress, frozen, sync_removals};
#[cfg(test)]
pub(crate) use atomic::{batch_sync_count, removal_sync_count};
pub use catalogs::Catalog;
#[allow(unused_imports)]
pub use catalogs::{MAX_CATALOG_FIELD_BYTES, MAX_CATALOG_URL_BYTES, MAX_CATALOGS};
pub use dictionary_folders::{
    MAX_DICTIONARY_FOLDERS, default_dictionary_folders, find_dictionary_folder, koreader_dictionary_folder,
    with_dictionary_folder, without_dictionary_folder,
};
use serde::{Deserialize, Serialize};
#[allow(unused_imports)]
pub use settings::MAX_DAILY_GOAL_PAGES;
pub use settings::{
    AutoRotate, DRAWER_TILES, FolderPreview, GoalKind, KeptLight, LibraryView, MAX_DAILY_GOAL_MINS, MAX_DRAWER_TILES,
    PrelayoutMode, ProgressStyle, Settings, SleepBackground, SleepFit, SleepOrder, SleepShow, UiFont, fix_drawer_tiles,
};
#[cfg(test)]
pub(crate) use settings::{DEFAULT_PAGE_FLASH, LEGACY_DRAWER_TILES};
use settings::{normalize_settings, read_settings};
use std::path::{Path, PathBuf};
pub use synopsis::Synopsis;

/// One catalogue's shared login, by catalogue id, with the address and
/// credentials it was built from (an edit rebuilds it): the scheme and
/// Digest nonce a fetch remembers carry over to a download, and back.
type CatalogAuths =
    std::collections::HashMap<String, (String, String, String, std::sync::Arc<crate::opds::client::Auth>)>;

fn is_zero(n: &u64) -> bool {
    *n == 0
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct BookState {
    /// Chapter, pages and time left for Home. Derived: a malformed value
    /// reads as none rather than failing the whole file.
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "lenient_info")]
    pub reading_info: Option<Box<crate::reader::reading_info::ReadingInfo>>,
    pub position: Position,
    pub page: usize,
    pub progress: u32,
    pub last_opened: u64,
    /// I have read this book. Sticky: opening the book doesn't clear it, only
    /// *Mark unfinished*.
    pub finished: bool,
    /// When `finished` last changed, in either direction (Unix seconds, 0 =
    /// never). While finished, this is the finished date.
    pub status_at: u64,
    /// Finished, and being read again: back in Continue reading with its real
    /// progress. Meaningless unless `finished` is set.
    pub rereading: bool,
    /// Stopped reading without finishing. Sticky on open: only a forward page
    /// turn or changing the book's status clears it. Mutually exclusive with
    /// `finished`.
    pub did_not_finish: bool,
    pub hidden_from_continue: bool,
    /// Pinned to Home's Recent books row (Unix seconds, 0 = not pinned).
    #[serde(skip_serializing_if = "is_zero")]
    pub pinned_at: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dictionary_set: Option<String>,
    /// The Wikipedia chosen for this book, instead of its language's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wikipedia_language: Option<String>,
    /// Characters per second read in this book, for the time-left items.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reading_speed: Option<crate::reader::speed::ReadingSpeed>,
    /// The language detected from the book's text on its first open.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<crate::library::language::DetectedLanguage>,
    /// The last KOReader position offered, taken or imported for this book.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub koreader_seen: Option<crate::koreader::Seen>,
    /// The last sync server position offered or answered for this book.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sync_seen: Option<crate::sync::Seen>,
    /// Reading time, pages and pace, kept by `verso-position` (`stats`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stats: Option<crate::stats::BookStats>,
    /// How a PDF is shown, with its computed crop; None for books.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pdf: Option<crate::document::pdf::PdfView>,
    /// Leave marked non-linear notes out of progress for this book; `None`
    /// follows `Settings::hide_notes`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hide_notes: Option<bool>,
    /// Raw text progress (basis points) when `progress` holds main progress
    /// that differs from it; feeds `known_progress` on reopen.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub raw_progress: Option<u32>,
    /// The Contents entries left out of progress, at most one per entry.
    /// Ones that no longer resolve are ignored, and dropped at the next
    /// position save; a malformed list or item reads as nothing.
    #[serde(skip_serializing_if = "Vec::is_empty", deserialize_with = "lenient_sections")]
    pub hidden_sections: Vec<HiddenSection>,
    /// Temporary mid-page reading mark (margin dot), cleared on page turn.
    /// A malformed value reads as none rather than failing the whole file.
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "lenient_mark")]
    pub reading_mark: Option<ReadingMark>,
}
/// Which side margin holds a temporary reading mark.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MarginSide {
    Left,
    Right,
}
/// Temporary mid-page reading mark (a dot in the left or right margin),
/// persisted with the book so it survives sleep/reopen and auto-cleared on
/// page turn.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReadingMark {
    pub side: MarginSide,
    /// Vertical position inside the page's text band, in basis points (`0..=10_000`).
    pub y_bp: u16,
    /// Start position of the page where the mark was placed (`Page::position`).
    pub page_position: Position,
}
/// `BookState::reading_info` as read: anything but valid details reads as none.
fn lenient_info<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<Option<Box<crate::reader::reading_info::ReadingInfo>>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Info {
        Info(Box<crate::reader::reading_info::ReadingInfo>),
        Other(serde::de::IgnoredAny),
    }
    Ok(match Info::deserialize(d)? {
        Info::Info(info) => Some(info),
        Info::Other(_) => None,
    })
}
/// `BookState::reading_mark` as read: anything but a valid mark reads as none.
fn lenient_mark<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<ReadingMark>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Mark {
        Mark(ReadingMark),
        Other(serde::de::IgnoredAny),
    }
    Ok(match Mark::deserialize(d)? {
        Mark::Mark(mark) => Some(mark),
        Mark::Other(_) => None,
    })
}
/// A Contents entry left out of progress: its position and level, since a
/// part and its first chapter can share a position.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct HiddenSection {
    pub position: String,
    pub level: usize,
}
/// `BookState::hidden_sections` as read: items that aren't a
/// `HiddenSection` (an older bare position, say) are dropped, and anything
/// but a list reads as none, so a bad value never fails the whole file.
fn lenient_sections<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<HiddenSection>, D::Error> {
    use serde::de::IgnoredAny;
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Item {
        Section(HiddenSection),
        Other(IgnoredAny),
    }
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum List {
        Items(Vec<Item>),
        Other(IgnoredAny),
    }
    Ok(match List::deserialize(d)? {
        List::Items(items) => items
            .into_iter()
            .filter_map(|item| match item {
                Item::Section(section) => Some(section),
                Item::Other(_) => None,
            })
            .collect(),
        List::Other(_) => Vec::new(),
    })
}
/// Snapshot of the ids that have a `books/<id>.json` state file.
/// When the directory listing fails (`None`), every id is treated as possibly
/// present so callers fall back to per-book reads.
#[derive(Clone, Debug, Default)]
pub struct BookStateIds(Option<std::collections::HashSet<String>>);

impl BookStateIds {
    /// Whether `id` may have a saved reading state on disk.
    pub fn contains(&self, id: &str) -> bool {
        self.0.as_ref().is_none_or(|ids| ids.contains(id))
    }
    /// Reads `id`'s state, returning the default without touching disk when
    /// the listing proved no state file exists.
    pub fn book(&self, store: &Store, id: &str) -> BookState {
        if self.contains(id) { store.book(id) } else { BookState::default() }
    }
    /// The listed ids, or `None` when the directory listing failed.
    pub fn into_set(self) -> Option<std::collections::HashSet<String>> {
        self.0
    }
}

#[cfg(test)]
thread_local! {
    static BOOK_EDIT_READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static REMOVE_BOOKS_CALLS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Reads on the current thread, so UI dispatch tests don't count worker I/O.
#[cfg(test)]
pub(crate) fn book_edit_reads() -> usize {
    BOOK_EDIT_READS.with(std::cell::Cell::get)
}

/// Calls to [`Store::remove_books`] on the current thread.
#[cfg(test)]
pub(crate) fn remove_books_calls() -> usize {
    REMOVE_BOOKS_CALLS.with(std::cell::Cell::get)
}

#[derive(Clone)]
pub struct Store {
    root: PathBuf,
    /// The user's sleep pictures and their prepared copies: the device's
    /// folders, or beside `root` when it is overridden (isolated state, tests).
    sleep_pictures: PathBuf,
    sleep_cache: PathBuf,
    /// Bundled word-form packs (`<lang>.vwf`), outside the user's data.
    wordforms: PathBuf,
    /// Downloaded dictionary packs (`/mnt/us/verso/dictionaries`), beside
    /// `root` when it is overridden.
    dictionary_downloads_dir: PathBuf,
    /// Dictionary downloads, made on first use.
    dictionary_downloads: std::sync::Arc<std::sync::OnceLock<std::sync::Arc<crate::dictionary::downloads::Downloads>>>,
    /// Catalogue downloads, made on first use. Stripped from worker clones
    /// (`dictionary_context`, `library_worker`) and from the clone the
    /// service itself holds (`catalog_context`), as `dictionary_downloads` is.
    #[allow(dead_code)] // the book sheet (Phase 10)
    catalog_downloads: std::sync::Arc<std::sync::OnceLock<std::sync::Arc<crate::opds::downloads::Downloads>>>,
    pub(crate) dictionary_service:
        std::sync::Arc<std::sync::OnceLock<std::sync::Arc<crate::dictionary::worker::Service>>>,
    pub(crate) dictionary_folder_revision: std::sync::Arc<std::sync::atomic::AtomicU64>,
    /// Shared library worker: screens and Wi-Fi transfer share one handle while
    /// any is open, and dropping the last handle stops and joins its thread.
    library_worker: std::sync::Arc<std::sync::Mutex<std::sync::Weak<crate::library::worker::WorkerInner>>>,
    /// The one free-space reservation uploads and catalogue downloads share
    /// (`library::intake::Space`): neither can spend the 50 MB reserve the
    /// other is holding. Made on first use.
    space: std::sync::Arc<std::sync::OnceLock<crate::library::intake::Space>>,
    selected_home: std::sync::Arc<std::sync::Mutex<Option<crate::library::Book>>>,
    /// The book known to lead `opened.json`, so its saves (page turns) skip
    /// reading the file. None when unknown.
    opened_leader: std::sync::Arc<std::sync::Mutex<Option<String>>>,
    /// Counts settings saves through this store and its clones, so screens
    /// can notice a change without rereading the file.
    settings_saves: std::sync::Arc<std::sync::atomic::AtomicU64>,
    /// Cached normalized `Settings`, populated on first read and updated on
    /// `save_settings` so repeated lookups avoid FUSE reads and JSON parses.
    settings_cache: std::sync::Arc<std::sync::Mutex<Option<Settings>>>,
    /// The language `l10n` gives instead of the saved one (`with_l10n`).
    l10n_override: Option<crate::i18n::L10n>,
    /// Serializes `settings.json` writes (shared `.tmp` file) and
    /// read-modify-write updates so concurrent writers never clobber each other.
    settings_write: std::sync::Arc<std::sync::Mutex<()>>,
    /// The catalogues (`catalogs.json`), cached like the settings and counted
    /// with `catalog_saves`, so screens notice one added without re-reading.
    catalogs_cache: std::sync::Arc<std::sync::Mutex<Option<Vec<Catalog>>>>,
    /// Serializes `catalogs.json` writes and read-modify-write updates.
    catalogs_write: std::sync::Arc<std::sync::Mutex<()>>,
    /// Counts catalogue saves through this store and its clones, like
    /// `settings_saves`.
    catalog_saves: std::sync::Arc<std::sync::atomic::AtomicU64>,
    /// One login per catalogue (see [`CatalogAuths`]), shared by its
    /// fetch threads and the download thread. Owned through `catalog_auth`.
    catalog_auths: std::sync::Arc<std::sync::Mutex<CatalogAuths>>,
    /// Counts external book-state writes through this store and its clones, so
    /// the position writer knows when to re-read its cached `BookState`.
    book_saves: std::sync::Arc<std::sync::atomic::AtomicU64>,
    /// Each removed book record and the `book_saves` count its removal made,
    /// so a position writer opened before it knows not to bring it back.
    removed_books: std::sync::Arc<std::sync::Mutex<std::collections::HashMap<String, u64>>>,
    /// Counts bulk state writes (the KOReader import), so the library
    /// reloads every cached state when it comes back from Settings.
    bulk_saves: std::sync::Arc<std::sync::atomic::AtomicU64>,
    /// The update check, shared by startup and Settings; made on first use.
    updates: std::sync::Arc<std::sync::OnceLock<std::sync::Arc<crate::update::Updates>>>,
    /// Online lookups, made on first use; it holds no `Store`.
    online: std::sync::Arc<std::sync::OnceLock<std::sync::Arc<crate::online::Service>>>,
    /// Progress sync's `verso-sync` thread, made on first use. It holds a
    /// clone without the service handles (`dictionary_context`).
    sync: std::sync::Arc<std::sync::OnceLock<std::sync::Arc<crate::sync::service::Service>>>,
    /// Every Wi-Fi switch, made on first use; it holds no `Store`.
    wifi: std::sync::Arc<std::sync::OnceLock<std::sync::Arc<crate::platform::wifi::Keeper>>>,
    /// Set when the web app's Files tab wrote into Verso's live data
    /// (developer mode): Verso still holds the old values and would save
    /// over the edits, so they wait for Restart to apply.
    live_data_edited: std::sync::Arc<std::sync::atomic::AtomicBool>,
    /// Display color mode for cover cache keys, thumbnails and sleep covers.
    color: crate::gfx::ColorMode,
    /// The panel's size held in portrait, which sleep pictures are prepared
    /// at; `(0, 0)` until the main loop sets it.
    panel: (u32, u32),
    /// The model as a value for the About page ("Paperwhite 2 (2013)"),
    /// plumbed from `platform.model()` at startup; empty off-device or when
    /// the backend doesn't say.
    model_name: String,
    /// The device has page-turn buttons, so Settings offers to swap them.
    page_buttons: bool,
    /// The device reports frame double-taps, so Settings offers them.
    frame_tap: bool,
    /// The panel has eclipse waveforms, so Settings offers dark mode's Updates row.
    eclipse_waveforms: bool,
    /// The device has a motion sensor, so Settings and the drawer offer
    /// Auto-rotate.
    accelerometer: bool,
    /// The display can animate page turns, so Settings offers Page turn
    /// animation and the reader asks for it.
    page_animation: bool,
    /// The light's levels are kept in `Settings::light` (`DeviceModel::keeps_light`).
    keeps_light: bool,
    /// A Bluetooth reading found the radio (`App::sync_drawer`), so the
    /// Top Drawer editor lists its tile. Shared by every clone.
    bluetooth: std::sync::Arc<std::sync::atomic::AtomicBool>,
    /// The startup reading found an ambient light sensor, so the Top Drawer
    /// shows its Auto button. Shared by every clone.
    light_sensor: std::sync::Arc<std::sync::atomic::AtomicBool>,
    /// `Orientation::ALL` index of the way the screen is turned now, set by
    /// the main loop; out of range until then.
    shown: std::sync::Arc<std::sync::atomic::AtomicU8>,
    /// The saved interface font's file couldn't be loaded, so the interface
    /// is in Inter; set by the app when it applies the setting.
    ui_font_failed: std::sync::Arc<std::sync::atomic::AtomicBool>,
    /// Book fonts registered by `verso-book`, attached by `main` (`with_fonts`).
    /// `None` outer means no book thread is attached (tests); `None` inner means
    /// registration is still running.
    fonts: Option<crate::document::thread::SharedFonts>,
}
impl Store {
    pub fn new() -> Self {
        let paths = crate::platform::storage::paths();
        let root = std::env::var_os("VERSO_DATA").map_or_else(|| paths.data.clone(), PathBuf::from);
        let (sleep_pictures, sleep_cache) = match std::env::var_os("VERSO_DATA") {
            Some(_) => beside(&root),
            None => (paths.sleep.clone(), paths.sleep_cache.clone()),
        };
        let wordforms = std::env::var_os("VERSO_WORDFORMS").map_or_else(|| paths.wordforms.clone(), PathBuf::from);
        let dictionary_downloads_dir = match std::env::var_os("VERSO_DATA") {
            Some(_) => root.parent().unwrap_or(&root).join("dictionaries"),
            None => paths.dictionary_downloads.clone(),
        };
        Self {
            root,
            sleep_pictures,
            sleep_cache,
            wordforms,
            dictionary_downloads_dir,
            dictionary_downloads: Default::default(),
            catalog_downloads: Default::default(),
            selected_home: Default::default(),
            opened_leader: Default::default(),
            settings_saves: Default::default(),
            settings_cache: Default::default(),
            l10n_override: None,
            settings_write: Default::default(),
            catalogs_cache: Default::default(),
            catalogs_write: Default::default(),
            catalog_auths: Default::default(),
            catalog_saves: Default::default(),
            book_saves: Default::default(),
            removed_books: Default::default(),
            bulk_saves: Default::default(),
            dictionary_service: Default::default(),
            dictionary_folder_revision: Default::default(),
            library_worker: Default::default(),
            space: Default::default(),
            updates: Default::default(),
            online: Default::default(),
            sync: Default::default(),
            wifi: Default::default(),
            live_data_edited: Default::default(),
            color: crate::gfx::ColorMode::Gray8,
            panel: (0, 0),
            model_name: String::new(),
            page_buttons: false,
            frame_tap: false,
            eclipse_waveforms: false,
            accelerometer: false,
            page_animation: false,
            keeps_light: false,
            bluetooth: Default::default(),
            light_sensor: Default::default(),
            shown: std::sync::Arc::new(u8::MAX.into()),
            ui_font_failed: Default::default(),
            fonts: None,
        }
    }
    pub fn with_fonts(mut self, fonts: crate::document::thread::SharedFonts) -> Self {
        self.fonts = Some(fonts);
        self
    }
    /// The book fonts `verso-book` registered (empty before it finishes or in
    /// tests without a book thread).
    pub fn fonts(&self) -> Vec<crate::document::FontFace> {
        self.fonts.as_ref().and_then(|shared| shared.lock_unpoisoned().clone()).unwrap_or_default()
    }
    /// True while a book thread is attached and still registering fonts.
    pub fn fonts_pending(&self) -> bool {
        self.fonts.as_ref().is_some_and(|shared| shared.lock_unpoisoned().is_none())
    }
    pub fn with_color(mut self, color: crate::gfx::ColorMode) -> Self {
        self.color = color;
        self
    }
    pub fn with_panel(mut self, portrait: (u32, u32)) -> Self {
        self.panel = portrait;
        self
    }
    /// The panel's size held in portrait; `(0, 0)` when unknown.
    pub fn panel(&self) -> (u32, u32) {
        self.panel
    }
    /// The model name for the About page, from `platform.model()`.
    pub fn with_model_name(mut self, model_name: String) -> Self {
        self.model_name = model_name;
        self
    }
    /// The model as a value field, or `None` when the backend didn't say
    /// (see `platform::sysinfo::display_model_name`).
    pub fn model_name(&self) -> Option<String> {
        crate::platform::sysinfo::display_model_name(&self.model_name)
    }
    pub fn with_page_buttons(mut self, page_buttons: bool) -> Self {
        self.page_buttons = page_buttons;
        self
    }
    pub fn has_page_buttons(&self) -> bool {
        self.page_buttons
    }
    pub fn with_frame_tap(mut self, frame_tap: bool) -> Self {
        self.frame_tap = frame_tap;
        self
    }
    pub fn has_frame_tap(&self) -> bool {
        self.frame_tap
    }
    pub fn with_eclipse_waveforms(mut self, eclipse_waveforms: bool) -> Self {
        self.eclipse_waveforms = eclipse_waveforms;
        self
    }
    pub fn has_eclipse_waveforms(&self) -> bool {
        self.eclipse_waveforms
    }
    pub fn with_keeps_light(mut self, keeps_light: bool) -> Self {
        self.keeps_light = keeps_light;
        self
    }
    pub fn keeps_light(&self) -> bool {
        self.keeps_light
    }
    pub fn with_accelerometer(mut self, accelerometer: bool) -> Self {
        self.accelerometer = accelerometer;
        self
    }
    pub fn has_accelerometer(&self) -> bool {
        self.accelerometer
    }
    pub fn with_page_animation(mut self, page_animation: bool) -> Self {
        self.page_animation = page_animation;
        self
    }
    pub fn has_page_animation(&self) -> bool {
        self.page_animation
    }
    pub fn set_has_bluetooth(&self) {
        self.bluetooth.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    /// Whether a reading this session found Bluetooth (`set_has_bluetooth`).
    pub fn has_bluetooth(&self) -> bool {
        self.bluetooth.load(std::sync::atomic::Ordering::Relaxed)
    }
    pub fn set_has_light_sensor(&self) {
        self.light_sensor.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    /// Whether the startup reading found an ambient light sensor
    /// (`set_has_light_sensor`).
    pub fn has_light_sensor(&self) -> bool {
        self.light_sensor.load(std::sync::atomic::Ordering::Relaxed)
    }
    /// The way the screen is turned now: where auto-rotate turned it, which
    /// isn't saved, or else the saved orientation.
    pub fn orientation(&self) -> Orientation {
        let shown = self.shown.load(std::sync::atomic::Ordering::Relaxed) as usize;
        Orientation::ALL.get(shown).copied().unwrap_or_else(|| self.settings().orientation)
    }
    pub fn set_orientation_shown(&self, orientation: Orientation) {
        let index = Orientation::ALL.iter().position(|&o| o == orientation).unwrap_or(0);
        self.shown.store(index as u8, std::sync::atomic::Ordering::Relaxed);
    }
    /// Whether the saved interface font failed to load (`set_ui_font_failed`).
    pub fn ui_font_failed(&self) -> bool {
        self.ui_font_failed.load(std::sync::atomic::Ordering::Relaxed)
    }
    pub fn set_ui_font_failed(&self, failed: bool) {
        self.ui_font_failed.store(failed, std::sync::atomic::Ordering::Relaxed);
    }
    pub fn color_mode(&self) -> crate::gfx::ColorMode {
        self.color
    }
    /// Worker clone: keeps data paths, caches, counters and device facts, and
    /// strips the lazy service handles so workers never hold `Arc` cycles back
    /// to themselves or spin up sibling services. Every field of `Store` is
    /// named here so adding a new one forces deciding whether workers share it.
    ///
    /// Pass `keep_library_worker = true` only when the worker needs
    /// `running_library_worker()` (catalogue downloads); the library worker
    /// itself must strip it.
    fn without_services(&self, keep_library_worker: bool) -> Self {
        let Self {
            root,
            sleep_pictures,
            sleep_cache,
            wordforms,
            dictionary_downloads_dir,
            dictionary_downloads: _,
            catalog_downloads: _,
            dictionary_service: _,
            dictionary_folder_revision,
            library_worker,
            space,
            selected_home,
            opened_leader,
            settings_saves,
            settings_cache,
            l10n_override: _,
            settings_write,
            catalogs_cache,
            catalogs_write,
            catalog_saves,
            catalog_auths,
            book_saves,
            removed_books,
            bulk_saves,
            updates: _,
            online: _,
            sync: _,
            wifi: _,
            live_data_edited,
            color,
            panel,
            model_name,
            page_buttons,
            frame_tap,
            eclipse_waveforms,
            accelerometer,
            page_animation,
            keeps_light,
            bluetooth,
            light_sensor,
            shown,
            ui_font_failed,
            fonts,
        } = self;
        Self {
            root: root.clone(),
            sleep_pictures: sleep_pictures.clone(),
            sleep_cache: sleep_cache.clone(),
            wordforms: wordforms.clone(),
            dictionary_downloads_dir: dictionary_downloads_dir.clone(),
            dictionary_downloads: Default::default(),
            catalog_downloads: Default::default(),
            dictionary_service: Default::default(),
            dictionary_folder_revision: dictionary_folder_revision.clone(),
            library_worker: if keep_library_worker { library_worker.clone() } else { Default::default() },
            space: space.clone(),
            selected_home: selected_home.clone(),
            opened_leader: opened_leader.clone(),
            settings_saves: settings_saves.clone(),
            settings_cache: settings_cache.clone(),
            l10n_override: None,
            settings_write: settings_write.clone(),
            catalogs_cache: catalogs_cache.clone(),
            catalogs_write: catalogs_write.clone(),
            catalog_saves: catalog_saves.clone(),
            catalog_auths: catalog_auths.clone(),
            book_saves: book_saves.clone(),
            removed_books: removed_books.clone(),
            bulk_saves: bulk_saves.clone(),
            updates: Default::default(),
            online: Default::default(),
            sync: Default::default(),
            wifi: Default::default(),
            live_data_edited: live_data_edited.clone(),
            color: *color,
            panel: *panel,
            model_name: model_name.clone(),
            page_buttons: *page_buttons,
            frame_tap: *frame_tap,
            eclipse_waveforms: *eclipse_waveforms,
            accelerometer: *accelerometer,
            page_animation: *page_animation,
            keeps_light: *keeps_light,
            bluetooth: bluetooth.clone(),
            light_sensor: light_sensor.clone(),
            shown: shown.clone(),
            ui_font_failed: ui_font_failed.clone(),
            fonts: fonts.clone(),
        }
    }
    /// The clone the catalogue download service holds: the data paths and
    /// shared counters, plus the running library worker handle (for intake),
    /// without the other lazy service registries.
    pub(crate) fn catalog_context(&self) -> Self {
        self.without_services(true)
    }
    /// A worker keeps the data paths and counters, without owning its service registry.
    pub(crate) fn dictionary_context(&self) -> Self {
        self.without_services(false)
    }
    /// The clone a helper thread that only reads and writes files holds (the
    /// Home synopsis read): data paths and counters, no service registries.
    pub(crate) fn file_context(&self) -> Self {
        self.without_services(false)
    }
    /// The clone the library worker holds: strips every lazy service handle,
    /// including `library_worker` and `dictionary_downloads`.
    fn library_worker_context(&self) -> Self {
        self.without_services(false)
    }
    /// Returns the shared library worker, starting one if none is running.
    pub fn library_worker(&self, waker: crate::platform::Waker) -> crate::library::worker::Worker {
        let mut slot = self.library_worker.lock_unpoisoned();
        if let Some(inner) = slot.upgrade() {
            return crate::library::worker::Worker::from_inner(inner);
        }
        let context = self.library_worker_context();
        let worker = crate::library::worker::Worker::new(context, self.library_folders(), waker);
        *slot = worker.weak();
        worker
    }
    /// Pauses background cover and fingerprint work on the shared library
    /// worker, if one is running. Does not start a worker when none exists.
    pub fn pause_library_covers(&self) -> Option<crate::library::worker::CoverPause> {
        Some(self.running_library_worker()?.pause_covers())
    }
    /// The shared library worker, if one is running; never starts one.
    pub fn running_library_worker(&self) -> Option<crate::library::worker::Worker> {
        let inner = self.library_worker.lock_unpoisoned().upgrade()?;
        Some(crate::library::worker::Worker::from_inner(inner))
    }
    /// Test-only: make this worker the shared one, as a running
    /// [`Self::library_worker`] would leave it, so screens that look the
    /// worker up find this one.
    #[cfg(test)]
    pub fn install_library_worker(&self, worker: &crate::library::worker::Worker) {
        *self.library_worker.lock_unpoisoned() = worker.weak();
    }
    /// The free-space reservation shared by book receives (uploads and
    /// catalogue downloads), made on first use. Worker clones keep it: it
    /// holds no `Store`, so it can't cycle.
    pub fn space(&self) -> &crate::library::intake::Space {
        self.space.get_or_init(crate::library::intake::Space::new)
    }
    /// Test-only: report free space through `free` instead of the device,
    /// for this store's shared reservation.
    #[cfg(test)]
    pub(crate) fn with_space_free(&self, free: crate::library::intake::FreeSpace) {
        let _ = self.space.set(crate::library::intake::Space::with_free(free));
    }
    /// The defaults while `settings.json` can't be read (see `read_settings`);
    /// they aren't cached, so the next call reads it again.
    pub fn settings(&self) -> Settings {
        self.settings_to_edit().unwrap_or_else(|e| {
            static LOGGED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
            if !LOGGED.swap(true, std::sync::atomic::Ordering::Relaxed) {
                log::error!("reading settings, using the defaults: {e:#}");
            }
            normalize_settings(Settings::default())
        })
    }
    /// The settings to change and save, or why they can't be read.
    fn settings_to_edit(&self) -> Result<Settings> {
        let mut slot = self.settings_cache.lock_unpoisoned();
        if let Some(cached) = slot.as_ref() {
            return Ok(cached.clone());
        }
        let s = normalize_settings(read_settings(&self.root.join("settings.json"))?);
        *slot = Some(s.clone());
        Ok(s)
    }
    /// Moves a saved choice of the old Atkinson Hyperlegible to its
    /// replacement (`Settings::replace_old_atkinson`). Call at startup,
    /// before anything reads the settings.
    pub fn replace_old_fonts(&self, dirs: impl FnOnce() -> Vec<PathBuf>) {
        let mut settings = self.settings();
        if !settings.uses_old_atkinson() {
            return;
        }
        settings.replace_old_atkinson(&dirs());
        if settings.uses_old_atkinson() {
            return;
        }
        let (font, ui_font) = (settings.typography.font, settings.ui_font);
        match self.update_settings(|s| (s.typography.font, s.ui_font) = (font, ui_font)) {
            Ok(_) => log::info!("Atkinson Hyperlegible is now Atkinson Hyperlegible Next"),
            Err(e) => log::error!("saving the replaced font: {e:#}"),
        }
    }
    /// Overwrites all settings. Tests only: elsewhere `update_settings`
    /// changes them, so concurrent edits of other fields aren't lost.
    #[cfg(test)]
    pub fn save_settings(&self, s: &Settings) -> Result<()> {
        let _guard = self.settings_write.lock_unpoisoned();
        self.write_settings_locked(s).map(|_| ())
    }
    /// Keeps the name the mDNS responder won (`verso-2` if another device
    /// had `verso`), so the Kindle is found by the same name next time.
    pub fn remember_hostname(&self, name: Option<&str>) {
        let Some(name) = name else { return };
        if self.settings().hostname == name {
            return;
        }
        if let Err(e) = self.update_settings(|s| s.hostname = name.to_owned()) {
            log::error!("saving the device name: {e:#}");
        }
    }
    /// Serialized read-modify-write of `settings.json`, returning the
    /// `(before, after)` `settings_saves` counters for this write.
    pub fn update_settings(&self, edit: impl FnOnce(&mut Settings)) -> Result<(u64, u64)> {
        let _guard = self.settings_write.lock_unpoisoned();
        let mut settings = self.settings_to_edit()?;
        edit(&mut settings);
        self.write_settings_locked(&settings)
    }
    /// Writes the normalized settings, the same ones it caches.
    fn write_settings_locked(&self, s: &Settings) -> Result<(u64, u64)> {
        let s = normalize_settings(s.clone());
        atomic(&self.root.join("settings.json"), &s)?;
        *self.settings_cache.lock_unpoisoned() = Some(s);
        let before = self.settings_saves.fetch_add(1, std::sync::atomic::Ordering::Release);
        Ok((before, before + 1))
    }
    /// A clone whose `l10n` is `l10n` whatever the saved language, for
    /// building screens' text in another language (settings search indexes
    /// the English names too). Everything else is shared with `self`; the
    /// worker contexts made from it drop the override, so a long-lived
    /// thread started through it still follows the saved language.
    pub fn with_l10n(&self, l10n: crate::i18n::L10n) -> Self {
        Self { l10n_override: Some(l10n), ..self.clone() }
    }
    /// Active UI localization bundle resolved from `Settings::language`.
    /// Called per row and per request, so it reads the cached language
    /// instead of cloning all the settings.
    pub fn l10n(&self) -> crate::i18n::L10n {
        if let Some(l10n) = self.l10n_override {
            return l10n;
        }
        if let Some(cached) = self.settings_cache.lock_unpoisoned().as_ref() {
            return crate::i18n::locale(&cached.language);
        }
        crate::i18n::locale(&self.settings().language)
    }
    /// Changes whenever settings were saved; compare to notice edits.
    pub fn settings_saves(&self) -> u64 {
        self.settings_saves.load(std::sync::atomic::Ordering::Acquire)
    }
    /// Lenient on purpose: a failed read opens Library at the top, and the
    /// next browse saves over it, as any move would.
    pub fn navigation(&self) -> Navigation {
        read(&self.root.join("library-navigation.json")).unwrap_or_default()
    }
    pub fn save_navigation(&self, navigation: &Navigation) -> Result<()> {
        let started = std::time::Instant::now();
        let result = atomic(&self.root.join("library-navigation.json"), navigation);
        log::debug!("navigation write: {:?}, ok={}", started.elapsed(), result.is_ok());
        result
    }
    /// The reading speed carried over from previous books. Lenient on
    /// purpose: it's an estimate, and a failed read only restarts it from
    /// this session's samples.
    pub fn reading_speed(&self) -> Option<crate::reader::speed::ReadingSpeed> {
        read(&self.root.join("reading-speed.json"))
    }
    pub fn save_reading_speed(&self, speed: &crate::reader::speed::ReadingSpeed) -> Result<()> {
        atomic(&self.root.join("reading-speed.json"), speed)
    }
    pub fn book(&self, id: &str) -> BookState {
        read(&self.book_path(id)).unwrap_or_default()
    }
    /// A book's state for a caller that decides a write from it outside the
    /// position writer (`read_checked`): a record that can't be read or parsed
    /// is an error rather than a fresh book, and is left in place.
    pub(crate) fn book_checked(&self, id: &str) -> Result<BookState> {
        Ok(read_checked(&self.book_path(id))?.unwrap_or_default())
    }
    /// A book's state to change and save again (see `read_to_edit`).
    pub(crate) fn book_to_edit(&self, id: &str) -> Result<BookState> {
        #[cfg(test)]
        BOOK_EDIT_READS.with(|n| n.set(n.get() + 1));
        Ok(self.book_state_to_edit(id)?.unwrap_or_default())
    }
    /// Like `book_to_edit`, but None when the book has no record.
    pub(crate) fn book_state_to_edit(&self, id: &str) -> Result<Option<BookState>> {
        read_to_edit(&self.book_path(id))
    }
    /// Changes whenever an external caller writes or removes a book record.
    pub(crate) fn book_saves(&self) -> u64 {
        self.book_saves.load(std::sync::atomic::Ordering::Acquire)
    }
    /// Writes `books/<id>.json` and updates Home (an external write: the
    /// position writer re-reads the record before its next save).
    pub fn save_book(&self, id: &str, s: &BookState) -> Result<()> {
        let lock = self.lock_books();
        self.write_book(&lock, id, s)?;
        self.book_saves.fetch_add(1, std::sync::atomic::Ordering::Release);
        drop(lock);
        self.sync_home(id, s);
        Ok(())
    }
    /// Holds off every other write of a book record. They share `<path>.tmp`,
    /// and the position writer checks `book_saves` and writes its cached
    /// state under it, so an external save can't land in between and be lost.
    /// External writers bump `book_saves` before letting go. A static, like
    /// Home's lock, so independent `Store` handles are covered too.
    pub(crate) fn lock_books(&self) -> BookWrite {
        static BOOK_WRITE: std::sync::Mutex<()> = std::sync::Mutex::new(());
        BookWrite { _guard: BOOK_WRITE.lock_unpoisoned() }
    }
    /// Writes authoritative `books/<id>.json` under `lock_books`. Derived
    /// Home caches are the caller's (`sync_home`, after letting go).
    pub(crate) fn write_book(&self, _lock: &BookWrite, id: &str, s: &BookState) -> Result<()> {
        atomic(&self.book_path(id), s)
    }
    /// Updates derived `home.json` and `opened.json` for a book whose state is
    /// already durable. Failures only log: a rebuildable display cache must
    /// never make a durable position look failed, cause an old position to
    /// replay, or erase book state.
    pub(crate) fn sync_home(&self, id: &str, s: &BookState) {
        if let Err(error) = self.update_home_after_save(id, s) {
            log::warn!("updating Home summary: {error:#}");
        }
    }
    /// Sets the finished flag of many books, skipping those that already have
    /// it (see `BookState::mark_finished`). Home is updated once, for the books it shows, rather than per
    /// book, and so are the statistics' finished dates, naming books by `title`.
    /// Returns the saved states, and the error that stopped the rest.
    pub fn set_finished(
        &self,
        ids: &[String],
        finished: bool,
        title: &dyn Fn(&str) -> Option<crate::stats::Title>,
    ) -> (Vec<(String, BookState)>, Option<anyhow::Error>) {
        let mut changed = Vec::new();
        let mut files = Vec::new();
        let mut finishes = Vec::new();
        let mut error = None;
        let now = crate::update::unix_now();
        let lock = self.lock_books();
        let saved = (!finished).then(|| self.saved_book_ids());
        for id in ids {
            if saved.as_ref().is_some_and(|saved| !saved.contains(id)) {
                continue;
            }
            let mut state = match self.book_to_edit(id) {
                Ok(state) => state,
                Err(e) => {
                    error = Some(e);
                    break;
                }
            };
            let old = state.clone();
            if !state.mark_finished(finished, now) {
                continue;
            }
            match serde_json::to_vec(&state) {
                Ok(bytes) => files.push((format!("{id}.json"), bytes)),
                Err(e) => {
                    error = Some(e.into());
                    break;
                }
            }
            finishes.push(
                crate::stats::store::Finish::between(id, &old, &state, crate::clock::utc_offset)
                    .map(|f| (f, title(id))),
            );
            changed.push((id.clone(), state));
        }
        // One data sync for them all; a failure keeps those renamed before it.
        let (written, failed) = atomic_batch(&self.root.join("books"), &files);
        if let Some((_, e)) = failed {
            error = Some(e);
        }
        changed.truncate(written);
        finishes.truncate(written);
        if !changed.is_empty() {
            self.book_saves.fetch_add(1, std::sync::atomic::Ordering::Release);
        }
        drop(lock);
        self.record_finished(&finishes.into_iter().flatten().collect::<Vec<_>>());
        if let Err(e) = self.update_shown_after_saves(&changed) {
            log::warn!("updating Home summary: {e:#}");
        }
        (changed, error)
    }
    /// `write_books` under its own lock.
    #[cfg(test)]
    pub fn save_books(
        &self,
        states: &[(String, BookState)],
        progress: &mut dyn FnMut(usize, usize),
    ) -> (usize, Option<anyhow::Error>) {
        self.write_books(&self.lock_books(), states, progress)
    }
    /// Writes many books' states in one pass (the KOReader import, which
    /// decided them under `lock`), stopping at the first failure. Home and
    /// the opened order aren't updated per book: the caller rebuilds them
    /// once. Returns how many were written, and the error that stopped the
    /// rest. `progress(written, total)` hears of each committed book,
    /// starting with `(0, total)` when `states` isn't empty.
    pub(crate) fn write_books(
        &self,
        _lock: &BookWrite,
        states: &[(String, BookState)],
        progress: &mut dyn FnMut(usize, usize),
    ) -> (usize, Option<anyhow::Error>) {
        if states.is_empty() {
            return (0, None);
        }
        let total = states.len();
        progress(0, total);
        let mut files = Vec::with_capacity(total);
        for (id, state) in states {
            match serde_json::to_vec(state) {
                Ok(bytes) => files.push((format!("{id}.json"), bytes)),
                Err(e) => {
                    return (0, Some(anyhow::Error::from(e).context(format!("saving the reading state of {id}"))));
                }
            }
        }
        let (written, error) = atomic_batch_with_progress(&self.root.join("books"), &files, progress);
        let error = error.map(|(index, e)| match index.and_then(|i| states.get(i)) {
            Some((id, _)) => e.context(format!("saving the reading state of {id}")),
            None => e.context("saving reading states"),
        });
        if written > 0 {
            self.book_saves.fetch_add(1, std::sync::atomic::Ordering::Release);
            self.bulk_saves.fetch_add(1, std::sync::atomic::Ordering::Release);
        }
        (written, error)
    }
    /// Resets reading statistics, of `book` or of every book: their sessions
    /// (`stats::store::reset_sessions`), then the totals cached in their
    /// states, in one pass under `lock_books`, so an open book's position
    /// writer reads its state again before its next save. Finished dates
    /// stay. A state that can't be read is left as it is and its error
    /// returned once the rest are written.
    pub fn reset_stats(&self, book: Option<&str>) -> Result<()> {
        crate::stats::store::reset_sessions(&self.root, book, crate::stats::Day::today())?;
        let lock = self.lock_books();
        let ids: Vec<String> = match book {
            Some(id) => vec![id.to_owned()],
            None => self.book_state_ids().context("listing reading states")?.into_iter().collect(),
        };
        let (mut states, mut error) = (Vec::new(), None);
        for id in ids {
            match self.book_state_to_edit(&id) {
                Ok(Some(state)) if state.stats.is_some() => states.push((id, BookState { stats: None, ..state })),
                Ok(_) => {}
                Err(e) => {
                    error.get_or_insert(e.context(format!("resetting the statistics of {id}")));
                }
            }
        }
        let (_, failed) = self.write_books(&lock, &states, &mut |_, _| {});
        failed.or(error).map_or(Ok(()), Err)
    }
    /// Records finished changes in the statistics. Best effort: the
    /// books' states already hold them.
    pub(crate) fn record_finished(&self, changes: &[(crate::stats::store::Finish, Option<crate::stats::Title>)]) {
        if changes.is_empty() {
            return;
        }
        if let Err(e) = crate::stats::store::record_finished(&self.root, changes) {
            log::warn!("saving finished dates in the statistics: {e:#}");
        }
    }
    /// Changes whenever `save_books` wrote something; compare to notice it.
    pub fn bulk_saves(&self) -> u64 {
        self.bulk_saves.load(std::sync::atomic::Ordering::Acquire)
    }
    /// Ids that have a reading-state record, from one directory listing, so
    /// books never opened cost no failed file open. None when listing fails.
    pub fn book_state_ids(&self) -> Option<std::collections::HashSet<String>> {
        let entries = match std::fs::read_dir(self.root.join("books")) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Some(Default::default()),
            Err(e) => {
                log::warn!("listing reading states: {e}");
                return None;
            }
        };
        let mut ids = std::collections::HashSet::new();
        for entry in entries {
            let name = entry.ok()?.file_name();
            if let Some(id) = name.to_str().and_then(|name| name.strip_suffix(".json")) {
                ids.insert(id.to_owned());
            }
        }
        Some(ids)
    }
    /// One directory listing of `books/*.json`, falling back to per-book reads
    /// when listing fails.
    pub fn saved_book_ids(&self) -> BookStateIds {
        BookStateIds(self.book_state_ids())
    }
    /// Removes a deleted book's reading state. A missing record is fine. Its
    /// statistics stay, named, under `stats/`.
    pub fn remove_book(&self, id: &str) -> Result<()> {
        self.remove_books([id])
    }
    /// `remove_book` for several books, with one folder sync for them all.
    /// Every record that can go goes; the first failure is returned.
    pub fn remove_books<'a>(&self, ids: impl IntoIterator<Item = &'a str>) -> Result<()> {
        #[cfg(test)]
        REMOVE_BOOKS_CALLS.with(|n| n.set(n.get() + 1));
        let books = self.root.join("books");
        if frozen(&books) {
            return Ok(());
        }
        let _lock = self.lock_books();
        let (mut removed, mut error) = (false, None);
        for id in ids {
            match std::fs::remove_file(self.book_path(id)) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                    error.get_or_insert(anyhow::Error::from(e).context(format!("removing the state of {id}")));
                    continue;
                }
                result => removed |= result.is_ok(),
            }
            let saves = self.book_saves.fetch_add(1, std::sync::atomic::Ordering::Release) + 1;
            self.removed_books.lock_unpoisoned().insert(id.to_owned(), saves);
        }
        // Only an actual removal: the worker repeats them for deleted books.
        if removed {
            sync_removals(&books)?;
        }
        error.map_or(Ok(()), Err)
    }
    /// Whether `id`'s record was removed after `book_saves` read `since`.
    pub(crate) fn book_removed_since(&self, id: &str, since: u64) -> bool {
        self.removed_books.lock_unpoisoned().get(id).is_some_and(|&at| at > since)
    }
    /// The library index to show; anything but a readable current index is
    /// empty. The library worker, which saves over it, uses `library_to_edit`.
    pub fn library(&self) -> LibraryIndex {
        let started = std::time::Instant::now();
        let index = read::<LibraryIndex>(&self.root.join("library.json"))
            .filter(|index| index.version == LibraryIndex::VERSION)
            .map(normalized)
            .unwrap_or_default();
        log_cached_index(&index, started);
        index
    }
    /// The index the library worker scans from and saves over. A missing or
    /// older file is empty, and an invalid one is set aside as
    /// `library.json.bad` and empty. One that can't be read, or that a newer
    /// Verso wrote, is an error: the book ids a scan assigns without it would
    /// orphan renamed and edited books' reading state, so it must never be
    /// replaced by that scan.
    pub(crate) fn library_to_edit(&self) -> Result<LibraryIndex> {
        #[derive(Deserialize)]
        struct Version {
            version: u32,
        }
        let started = std::time::Instant::now();
        let path = self.root.join("library.json");
        let newer =
            |version: u32| anyhow::anyhow!("{} is from a newer Verso (index version {version})", path.display());
        let bytes = match std::fs::read(&path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(LibraryIndex::default()),
            Err(e) => return Err(anyhow::Error::from(e).context(format!("reading {}", path.display()))),
        };
        let index = match serde_json::from_slice::<LibraryIndex>(&bytes) {
            Ok(index) if index.version > LibraryIndex::VERSION => return Err(newer(index.version)),
            Ok(index) if index.version == LibraryIndex::VERSION => normalized(index),
            Ok(_) => LibraryIndex::default(),
            Err(e) => {
                // A newer index may not parse as this one.
                if let Ok(Version { version }) = serde_json::from_slice(&bytes)
                    && version > LibraryIndex::VERSION
                {
                    return Err(newer(version));
                }
                set_aside(&path, &e)?;
                LibraryIndex::default()
            }
        };
        log_cached_index(&index, started);
        Ok(index)
    }
    pub fn save_library(&self, index: &LibraryIndex) -> Result<()> {
        let started = std::time::Instant::now();
        let result = atomic(&self.root.join("library.json"), index);
        // Every batch of covers saves the index: only a slow or failed save
        // is worth a line in a problem report.
        let elapsed = started.elapsed();
        let notable = result.is_err() || elapsed >= std::time::Duration::from_millis(500);
        log::log!(
            if notable { log::Level::Warn } else { log::Level::Debug },
            "startup stage: index persistence books={} elapsed_us={} ok={}",
            index.books.len(),
            elapsed.as_micros(),
            result.is_ok()
        );
        result
    }
    /// `covers/`: `sizes.json` and the shard folders the thumbnails are in.
    pub fn covers_dir(&self) -> PathBuf {
        self.root.join("covers")
    }
    /// The shard folder of a cover key's thumbnails: `covers/<first two
    /// hex digits>`. One flat folder of a large library's thumbnails would
    /// pass FAT32's 65,534 entries a folder (long names take several).
    pub fn cover_shard(&self, key: &str) -> PathBuf {
        self.covers_dir().join(key.get(..2).unwrap_or("00"))
    }
    pub fn cover_path(&self, key: &str) -> PathBuf {
        self.cover_shard(key).join(format!("{key}.png"))
    }
    /// The quarter-size thumbnail for folder previews; same key as the full one.
    pub fn small_cover_path(&self, key: &str) -> PathBuf {
        self.cover_shard(key).join(format!("{key}-s.png"))
    }
    /// A thumbnail at a tile size the library draws covers at.
    pub fn tile_cover_path(&self, key: &str, width: u32, height: u32) -> PathBuf {
        self.cover_shard(key).join(format!("{key}-{width}x{height}.png"))
    }
    /// The tile sizes `tile_cover_path` files are kept for.
    pub fn tile_sizes_path(&self) -> PathBuf {
        self.covers_dir().join("sizes.json")
    }
    /// Full-resolution covers kept for Home's Continue reading card (at most
    /// one book at a time, separate from `covers/` shards).
    pub fn hero_cover_dir(&self) -> PathBuf {
        self.root.join("home-covers")
    }
    /// A high-resolution cover for Home's Continue reading slot at `width × height`.
    pub fn hero_cover_path(&self, key: &str, width: u32, height: u32) -> PathBuf {
        self.hero_cover_dir().join(format!("{key}-{width}x{height}.png"))
    }
    pub fn annotation_dir(&self) -> PathBuf {
        self.root.join("annotations")
    }
    /// Markdown exports of highlights and notes, reachable over USB.
    pub fn export_dir(&self) -> PathBuf {
        self.root.join("exports")
    }
    /// Screenshots taken in the app, reachable over USB.
    pub fn screenshot_dir(&self) -> PathBuf {
        self.root.join("screenshots")
    }
    pub fn dictionary_dir(&self) -> PathBuf {
        self.root.join("dictionaries")
    }
    /// The user's sleep pictures (`/mnt/us/verso/sleep`).
    pub fn sleep_dir(&self) -> PathBuf {
        self.sleep_pictures.clone()
    }
    /// Sleep pictures prepared for the screen, rebuildable
    /// (`/mnt/us/verso/cache/sleep`).
    pub fn sleep_cache_dir(&self) -> PathBuf {
        self.sleep_cache.clone()
    }
    /// User-installed Hunspell dictionaries (`.aff`/`.dic` pairs) for base
    /// forms, next to the native dictionaries folder.
    pub fn hunspell_dir(&self) -> PathBuf {
        self.root.join("hunspell")
    }
    pub fn dictionary_cache(&self) -> PathBuf {
        self.root.join("dictionary-cache")
    }
    pub fn dictionary_preferences(&self) -> PathBuf {
        self.root.join("dictionaries.json")
    }
    /// Where downloaded dictionary packs are installed, one folder each.
    pub fn dictionary_downloads_dir(&self) -> PathBuf {
        self.dictionary_downloads_dir.clone()
    }
    /// The dictionary catalog and the `verso-dict-download` thread.
    pub fn dictionary_downloads(&self) -> std::sync::Arc<crate::dictionary::downloads::Downloads> {
        self.dictionary_downloads.get_or_init(|| crate::dictionary::downloads::Downloads::new(self)).clone()
    }
    /// Catalogue book downloads and the `verso-opds-download` thread.
    pub fn catalog_downloads(&self) -> std::sync::Arc<crate::opds::downloads::Downloads> {
        self.catalog_downloads.get_or_init(|| crate::opds::downloads::Downloads::new(self)).clone()
    }
    /// Test-only: register `service` as this store's catalogue download
    /// service, as `catalog_downloads` would have made it, so a removal
    /// through `update_catalogs` reaches a directly constructed service.
    /// `OnceLock` takes the first install only: a bench installs its
    /// service once per store.
    #[cfg(test)]
    pub(crate) fn install_catalog_downloads(&self, service: std::sync::Arc<crate::opds::downloads::Downloads>) {
        let _ = self.catalog_downloads.set(service);
    }
    /// The shared login for `catalog` (by its id, address and credentials):
    /// its fetch threads and the download thread answer challenges on this
    /// one [`Auth`](crate::opds::client::Auth), so a scheme learned by one
    /// is remembered by the others. An edit to the address or credentials
    /// rebuilds it; until a login is remembered it is anonymous in effect.
    pub fn catalog_auth(&self, catalog: &Catalog) -> std::sync::Arc<crate::opds::client::Auth> {
        let mut auths = self.catalog_auths.lock_unpoisoned();
        let built = (catalog.url.clone(), catalog.username.clone(), catalog.password.clone());
        match auths.get(&catalog.id) {
            Some((url, username, password, auth)) if (url, username, password) == (&built.0, &built.1, &built.2) => {
                auth.clone()
            }
            _ => {
                let auth = std::sync::Arc::new(crate::opds::client::Auth::for_catalog(catalog));
                auths.insert(catalog.id.clone(), (built.0, built.1, built.2, auth.clone()));
                auth
            }
        }
    }
    pub fn updates(&self) -> std::sync::Arc<crate::update::Updates> {
        self.updates
            .get_or_init(|| {
                let paths = crate::update::Paths::for_device(&self.root);
                let source = crate::update::Source::configured();
                std::sync::Arc::new(crate::update::Updates::new(paths, source, self.wifi()))
            })
            .clone()
    }
    pub fn online(&self) -> &std::sync::Arc<crate::online::Service> {
        self.online.get_or_init(|| crate::online::Service::new(self.wifi()))
    }
    /// Progress sync. Its thread holds a clone without the service handles.
    pub fn sync(&self) -> &std::sync::Arc<crate::sync::service::Service> {
        self.sync.get_or_init(|| crate::sync::service::Service::new(self.dictionary_context(), self.wifi()))
    }
    /// Progress sync if it has started: Settings reads its status without
    /// starting it.
    pub fn sync_started(&self) -> Option<&std::sync::Arc<crate::sync::service::Service>> {
        self.sync.get()
    }
    /// The Wi-Fi keeper, in the mode the settings ask for.
    pub fn wifi(&self) -> std::sync::Arc<crate::platform::wifi::Keeper> {
        self.wifi
            .get_or_init(|| {
                let radio = std::sync::Arc::new(crate::platform::wifi::DeviceRadio);
                let marker = crate::platform::storage::paths().temp.join(crate::platform::wifi::RESTORE_MARKER);
                let keeper = crate::platform::wifi::Keeper::new(radio, self.settings().wifi_auto);
                let mut keeper = keeper.with_restore_marker(marker);
                let protocol = verso_update::launcher::protocol();
                if !crate::platform::wifi::auto_available(protocol) {
                    log::info!("Wi-Fi: no Automatic mode under launcher protocol {protocol}");
                    keeper = keeper.without_auto();
                }
                std::sync::Arc::new(keeper)
            })
            .clone()
    }
    /// Syncs through `service` instead of the configured server.
    #[cfg(test)]
    pub fn with_sync(self, service: std::sync::Arc<crate::sync::service::Service>) -> Self {
        Self { sync: std::sync::Arc::new(std::sync::OnceLock::from(service)), ..self }
    }
    /// Looks things up through `service` instead of the internet.
    #[cfg(test)]
    pub fn with_online(self, service: std::sync::Arc<crate::online::Service>) -> Self {
        Self { online: std::sync::Arc::new(std::sync::OnceLock::from(service)), ..self }
    }
    /// Notes that the web app wrote into Verso's live data (`*.json`,
    /// `books`, `annotations`): see `live_data_edited`.
    pub fn note_live_data_edit(&self) {
        if !self.live_data_edited.swap(true, std::sync::atomic::Ordering::SeqCst) {
            log::info!("Verso's data was edited through the web app; it applies after a restart");
        }
    }
    /// True once the web app wrote into Verso's live data, until Verso
    /// starts again: Wi-Fi transfer offers Restart to apply and keeps its
    /// Books tab read-only.
    pub fn live_data_edited(&self) -> bool {
        self.live_data_edited.load(std::sync::atomic::Ordering::SeqCst)
    }
    /// Restart to apply: from now on nothing under the data folder is
    /// written, by this store, its clones or anything else that saves there
    /// (`atomic_bytes`). Verso is leaving so that it reads hand-edited data
    /// again, and its saves on the way out (screens, the library worker,
    /// the navigation and position writers, the dictionary service) would
    /// overwrite the edits. Never undone: the process exits.
    pub fn freeze(&self) {
        log::info!("not saving anything more in {}: restarting to apply edits", self.root.display());
        atomic::freeze(self.root.clone());
    }
    /// Whether `freeze` stopped saving: writes under the data folder are
    /// skipped (`atomic_bytes` returns `Ok`), so a writer that tells the
    /// reader "saved" checks this first.
    pub fn frozen(&self) -> bool {
        atomic::frozen(&self.root)
    }
    /// Verso's data folder (`/mnt/us/verso/data` on the Kindle).
    pub fn root(&self) -> PathBuf {
        self.root.clone()
    }
    pub fn wordforms_dir(&self) -> PathBuf {
        self.wordforms.clone()
    }
    pub fn library_folders(&self) -> Vec<PathBuf> {
        folder_paths_with(self.settings(), std::env::var_os("VERSO_BOOKS"))
    }
    /// `VERSO_BOOKS` replaces the saved folder list (for development).
    pub fn library_folders_overridden() -> bool {
        std::env::var_os("VERSO_BOOKS").is_some()
    }
    /// Saves the folder list edited in Settings.
    pub fn save_library_folders(&self, folders: Vec<PathBuf>) -> Result<()> {
        self.update_settings(|settings| {
            settings.library_folders = Some(folders);
            settings.library_folder = None;
        })
        .map(|_| ())
    }
    #[cfg(test)]
    pub fn at(root: PathBuf) -> Self {
        Self {
            // Inside the test's own folder, not beside it: most tests root
            // the store directly in the temp folder, where `beside` would
            // share one `/tmp/cache/sleep` between tests running side by side.
            sleep_pictures: root.join("sleep"),
            sleep_cache: root.join("cache").join("sleep"),
            wordforms: root.join("wordforms"),
            // Inside the test's own folder: tests run side by side.
            dictionary_downloads_dir: root.join("dictionary-downloads"),
            dictionary_downloads: Default::default(),
            catalog_downloads: Default::default(),
            root,
            selected_home: Default::default(),
            opened_leader: Default::default(),
            settings_saves: Default::default(),
            settings_cache: Default::default(),
            l10n_override: None,
            settings_write: Default::default(),
            catalogs_cache: Default::default(),
            catalogs_write: Default::default(),
            catalog_auths: Default::default(),
            catalog_saves: Default::default(),
            book_saves: Default::default(),
            removed_books: Default::default(),
            bulk_saves: Default::default(),
            dictionary_service: Default::default(),
            dictionary_folder_revision: Default::default(),
            library_worker: Default::default(),
            space: Default::default(),
            updates: Default::default(),
            online: Default::default(),
            sync: Default::default(),
            wifi: Default::default(),
            live_data_edited: Default::default(),
            color: crate::gfx::ColorMode::Gray8,
            panel: (0, 0),
            model_name: String::new(),
            page_buttons: false,
            frame_tap: false,
            eclipse_waveforms: false,
            accelerometer: false,
            page_animation: false,
            keeps_light: false,
            bluetooth: Default::default(),
            light_sensor: Default::default(),
            shown: std::sync::Arc::new(u8::MAX.into()),
            ui_font_failed: Default::default(),
            fonts: None,
        }
    }
    fn book_path(&self, id: &str) -> PathBuf {
        self.root.join("books").join(format!("{id}.json"))
    }
}
/// Proof that `Store::lock_books` is held.
pub(crate) struct BookWrite {
    _guard: std::sync::MutexGuard<'static, ()>,
}
/// Sleep picture folders beside a data folder, as on the Kindle
/// (`verso/data` → `verso/sleep`, `verso/cache/sleep`).
fn beside(root: &Path) -> (PathBuf, PathBuf) {
    let up = root.parent().unwrap_or(root);
    (up.join("sleep"), up.join("cache").join("sleep"))
}
/// A read index with its paths normalized. Older desktop defaults included
/// `crates/verso/../..`; normalizing cached paths too means a spelling change
/// in the scan roots can't be mistaken for a move or replacement.
fn normalized(mut index: LibraryIndex) -> LibraryIndex {
    for folder in &mut index.empty_folders {
        *folder = normalize(folder);
    }
    for book in &mut index.books {
        book.path = normalize(&book.path);
        if book.annotation_id.is_empty() {
            book.annotation_id = book.id.clone();
        }
    }
    index
}
fn log_cached_index(index: &LibraryIndex, started: std::time::Instant) {
    log::info!("startup stage: cached index books={} elapsed_us={}", index.books.len(), started.elapsed().as_micros());
}
#[cfg(any(test, feature = "desktop"))]
pub fn book_id(path: &Path) -> Result<String> {
    book_id_with_size(path, std::fs::metadata(path)?.len())
}
pub fn book_id_with_size(path: &Path, size: u64) -> Result<String> {
    let mut hash = 0xcbf29ce484222325u64;
    let name = path.file_name().context("book has no filename")?.as_encoded_bytes();
    for &b in name.iter().chain([0].iter()).chain(size.to_le_bytes().iter()) {
        hash = (hash ^ b as u64).wrapping_mul(0x100000001b3);
    }
    Ok(format!("{hash:016x}"))
}
/// The user's storage (`platform::storage::DevicePaths::storage`).
pub fn storage_root() -> Option<PathBuf> {
    crate::platform::storage::paths().storage.clone()
}
/// The library before a folder list is saved (`documents` on a Kindle).
/// Setup doesn't offer it as a choice: it finds the folders with books.
pub fn default_library_folders() -> Vec<PathBuf> {
    crate::platform::storage::paths().library_folders.clone()
}

impl BookState {
    pub fn presented(&mut self, p: &position::Presented, fresh_open: bool) {
        let old = self.reading_info.take().filter(|_| self.position == p.position);
        self.reading_info = match (p.reading_info.clone(), old) {
            (Some(new), Some(old)) => Some(Box::new(new.or(&old))),
            (new, old) => new.or(old),
        };
        self.position = p.position.clone();
        self.page = p.page;
        self.progress = p.progress;
        self.raw_progress = p.raw_progress.filter(|&raw| raw != p.progress);
        if let Some(sections) = &p.hidden_sections {
            self.hidden_sections = sections.clone();
        }
        self.last_opened = p.at;
        if p.speed.is_some() {
            self.reading_speed = p.speed;
        }
        // Finished is sticky: opening a finished book to look something up
        // keeps it.
        if fresh_open {
            self.hidden_from_continue = false;
        }
    }
    /// Raw text progress for `known_progress`, falling back to `progress` when
    /// nothing was hidden (including files written before `raw_progress`).
    pub fn raw_progress(&self) -> u32 {
        self.raw_progress.unwrap_or(self.progress)
    }
    /// Marks the book finished or unfinished at `now`, ending any re-read and
    /// clearing *did not finish*. False when nothing changed.
    pub fn mark_finished(&mut self, finished: bool, now: u64) -> bool {
        if self.finished == finished && !self.rereading && !self.did_not_finish {
            return false;
        }
        self.finished = finished;
        self.did_not_finish = false;
        self.status_at = now;
        self.rereading = false;
        true
    }
    /// Marks the book did not finish (or clears it) at `now`. Mutually
    /// exclusive with `finished`, and clears any Home pin. False when nothing changed.
    pub fn mark_did_not_finish(&mut self, did_not_finish: bool, now: u64) -> bool {
        if self.did_not_finish == did_not_finish && (!did_not_finish || (!self.finished && self.pinned_at == 0)) {
            return false;
        }
        self.did_not_finish = did_not_finish;
        if did_not_finish {
            self.finished = false;
            self.rereading = false;
            self.pinned_at = 0;
        }
        self.status_at = now;
        true
    }
    /// Whether the book is pinned to Home's Recent books row. Matches
    /// `home::Entry::is_pinned`: a stale pin on a hidden or did-not-finish
    /// book doesn't count.
    pub fn pinned(&self) -> bool {
        self.pinned_at > 0 && !self.did_not_finish && !self.hidden_from_continue
    }
    /// Whether the book belongs in Continue reading: it has a place, isn't
    /// hidden or did-not-finish, and is unfinished or being re-read.
    pub fn continues(&self) -> bool {
        !self.position.0.is_empty()
            && !self.hidden_from_continue
            && !self.did_not_finish
            && (!self.finished || self.rereading)
    }
    /// Finished and not being re-read: the solid 100% bar.
    pub fn done(&self) -> bool {
        self.finished && !self.rereading
    }
}

/// Adds `folder` to `folders`, replacing folders inside it. None when it is
/// already part of the library (listed, or inside a listed folder).
pub fn with_folder(folders: &[PathBuf], folder: &Path) -> Option<Vec<PathBuf>> {
    let folder = normalize(folder);
    if folders.iter().any(|f| folder.starts_with(normalize(f))) {
        return None;
    }
    let mut result: Vec<_> = folders.iter().filter(|f| !normalize(f).starts_with(&folder)).cloned().collect();
    result.push(folder);
    Some(result)
}

/// Swaps the listed folder holding `folder` for `folder` itself, so a
/// library set to a wide folder (even the whole storage) can be narrowed.
/// None unless `folder` is strictly inside a listed folder.
pub fn narrowed_to(folders: &[PathBuf], folder: &Path) -> Option<Vec<PathBuf>> {
    let folder = normalize(folder);
    let outer = folders.iter().position(|f| {
        let f = normalize(f);
        folder != f && folder.starts_with(f)
    })?;
    let mut result = folders.to_vec();
    result[outer] = folder;
    Some(result)
}

/// The library roots a settings snapshot names, `VERSO_BOOKS` included,
/// for a caller already holding the settings (so it is read once).
pub fn folder_paths(settings: &Settings) -> Vec<PathBuf> {
    folder_paths_with(settings.clone(), std::env::var_os("VERSO_BOOKS"))
}

fn folder_paths_with(settings: Settings, override_folders: Option<std::ffi::OsString>) -> Vec<PathBuf> {
    let folders = override_folders
        .map(|value| std::env::split_paths(&value).collect())
        .or(settings.library_folders)
        .or_else(|| settings.library_folder.map(|p| vec![p]))
        .unwrap_or_else(default_library_folders);
    let mut resolved = Vec::new();
    for folder in folders {
        let folder =
            if folder.is_relative() { std::env::current_dir().unwrap_or_default().join(folder) } else { folder };
        // Saved through KOReader's home folder as `/mnt/base-us/…` before
        // that was respelled: the same folder as `/mnt/us/…`.
        let folder = crate::platform::storage::on_storage(&folder);
        if !resolved.contains(&folder) {
            resolved.push(folder);
        }
    }
    distinct_roots(&resolved)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::Typography;
    #[test]
    fn koreader_seen_and_pdf_view_round_trip_and_are_left_out_when_unset() -> Result<()> {
        let plain = serde_json::to_string(&BookState::default())?;
        assert!(!plain.contains("koreader") && !plain.contains("pdf") && !plain.contains("reading_mark"), "{plain}");
        // Files written before PDFs load without a view.
        let old: BookState = serde_json::from_str(r#"{"position":"/body/p[1]","page":3}"#)?;
        assert_eq!((old.page, old.pdf, old.reading_mark), (3, None, None));
        let view = crate::document::pdf::PdfView { contrast: 2, ..Default::default() };
        let state = BookState { pdf: Some(view.clone()), ..Default::default() };
        let restored: BookState = serde_json::from_str(&serde_json::to_string(&state)?)?;
        assert_eq!(restored.pdf, Some(view));
        // Panels round-trips, and only when on: a build without the field
        // ignores it and keeps the book's place (and an old file without it
        // reads as off).
        let panels = crate::document::pdf::PdfView { panels: true, ..Default::default() };
        let json = serde_json::to_string(&BookState { pdf: Some(panels.clone()), ..Default::default() })?;
        assert!(json.contains("\"panels\":true"), "{json}");
        let restored: BookState = serde_json::from_str(&json)?;
        assert_eq!(restored.pdf, Some(panels));
        let old_json = json.replace(",\"panels\":true", "");
        let old: BookState = serde_json::from_str(&old_json)?;
        assert_eq!(old.pdf.as_ref().map(|v| v.panels), Some(false));
        // Direction round-trips when set, and is absent (reads as from
        // ComicInfo) when unset; a build without the field ignores it.
        let rtl = crate::document::pdf::PdfView {
            direction: Some(crate::library::PageProgression::Rtl),
            ..Default::default()
        };
        let json = serde_json::to_string(&BookState { pdf: Some(rtl.clone()), ..Default::default() })?;
        assert!(json.contains("\"direction\":\"rtl\""), "{json}");
        let restored: BookState = serde_json::from_str(&json)?;
        assert_eq!(restored.pdf, Some(rtl));
        let plain = serde_json::to_string(&BookState {
            pdf: Some(crate::document::pdf::PdfView::default()),
            ..Default::default()
        })?;
        assert!(!plain.contains("direction"), "{plain}");
        let old: BookState = serde_json::from_str(&plain)?;
        assert_eq!(old.pdf.as_ref().unwrap().direction, None);
        // An unknown direction (a newer build's value, say) reads as
        // None (follow ComicInfo) without failing the whole file.
        let future: BookState = serde_json::from_str(
            r#"{"page":3,"finished":true,"pdf":{"view":"page","crop":true,"direction":"sideways","contrast":0,"boxes":null}}"#,
        )?;
        assert_eq!(future.page, 3);
        assert!(future.finished);
        assert_eq!(future.pdf.as_ref().unwrap().direction, None);
        // A build without the field reads the same file the same way.
        #[derive(serde::Deserialize, PartialEq, Debug)]
        struct OldPdfView {
            #[serde(default)]
            view: crate::document::pdf::View,
            #[serde(default)]
            crop: bool,
            #[serde(default)]
            contrast: i32,
        }
        let value: serde_json::Value = serde_json::from_str(&json)?;
        let old_view: OldPdfView = serde_json::from_value(value["pdf"].clone())?;
        assert_eq!(old_view, OldPdfView { view: crate::document::pdf::View::Page, crop: true, contrast: 0 });
        let seen = crate::koreader::Seen { modified: 1763800000, position: Position("/body/p[3]".into()) };
        let state = BookState { koreader_seen: Some(seen.clone()), ..Default::default() };
        let restored: BookState = serde_json::from_str(&serde_json::to_string(&state)?)?;
        assert_eq!(restored.koreader_seen, Some(seen));
        let mark = ReadingMark { side: MarginSide::Left, y_bp: 4250, page_position: Position("/body/p[5]".into()) };
        let state = BookState { reading_mark: Some(mark.clone()), ..Default::default() };
        let restored: BookState = serde_json::from_str(&serde_json::to_string(&state)?)?;
        assert_eq!(restored.reading_mark, Some(mark));
        // A malformed mark is dropped without losing the place.
        let bad: BookState = serde_json::from_str(r#"{"page":3,"reading_mark":{"side":"top","y_bp":-1}}"#)?;
        assert_eq!((bad.page, bad.reading_mark), (3, None));
        // So are malformed Home details; ones from another version keep what they have.
        let bad: BookState = serde_json::from_str(r#"{"page":3,"reading_info":{"left":"x"}}"#)?;
        assert_eq!((bad.page, bad.reading_info), (3, None));
        let partial: BookState = serde_json::from_str(r#"{"reading_info":{"left":2,"later":true}}"#)?;
        assert_eq!(partial.reading_info.map(|i| i.left), Some(2));
        Ok(())
    }
    #[test]
    fn home_details_survive_a_reopen_at_the_same_place_only() {
        use crate::reader::reading_info::ReadingInfo;
        let full = ReadingInfo { left: 3, chapter_minutes: Some(4), book_minutes: Some(50), ..Default::default() };
        let early = ReadingInfo { left: 5, ..Default::default() };
        let after = |info: Option<&ReadingInfo>, at: &str| {
            let mut state = BookState {
                position: Position("/a".into()),
                reading_info: Some(Box::new(full.clone())),
                ..Default::default()
            };
            let p = position::Presented {
                reading_info: info.cloned().map(Box::new),
                position: Position(at.into()),
                page: 4,
                progress: 4200,
                raw_progress: None,
                hidden_sections: None,
                speed: None,
                at: 10,
            };
            state.presented(&p, true);
            state.reading_info.map(|i| (i.left, i.book_minutes))
        };
        assert_eq!(after(Some(&early), "/a"), Some((5, Some(50))), "before the text map");
        assert_eq!(after(None, "/a"), Some((3, Some(50))), "before the Contents");
        assert_eq!(after(Some(&early), "/b"), Some((5, None)), "another page");
        assert_eq!(after(None, "/b"), None);
    }
    #[test]
    fn old_book_state_reads_as_raw_progress_and_writes_nothing_new() -> Result<()> {
        let old: BookState = serde_json::from_str(r#"{"position":"/body/p[1]","page":3,"progress":4200}"#)?;
        assert_eq!((old.hide_notes, old.raw_progress, old.raw_progress()), (None, None, 4200));
        assert!(old.hidden_sections.is_empty());
        let json = serde_json::to_string(&old)?;
        assert!(
            !json.contains("hide_notes") && !json.contains("raw_progress") && !json.contains("hidden_sections"),
            "{json}"
        );

        // Equal raw_progress is omitted; differing raw_progress is saved and read back.
        let mut state = old;
        state.presented(
            &position::Presented {
                reading_info: None,
                position: Position("/body/p[2]".into()),
                page: 4,
                progress: 4200,
                raw_progress: Some(4200),
                hidden_sections: None,
                speed: None,
                at: 10,
            },
            false,
        );
        assert_eq!(state.raw_progress, None);
        assert!(!serde_json::to_string(&state)?.contains("raw_progress"));

        state.presented(
            &position::Presented {
                reading_info: None,
                position: Position("/body/p[2]".into()),
                page: 4,
                progress: 5000,
                raw_progress: Some(4000),
                hidden_sections: None,
                speed: None,
                at: 11,
            },
            false,
        );
        state.hide_notes = Some(true);
        state.hidden_sections = vec![HiddenSection { position: "/body/DocFragment[9]".into(), level: 2 }];
        let round_trip: BookState = serde_json::from_str(&serde_json::to_string(&state)?)?;
        assert_eq!((round_trip.progress, round_trip.raw_progress, round_trip.raw_progress()), (5000, Some(4000), 4000));
        assert_eq!((round_trip.hide_notes, round_trip.hidden_sections), (Some(true), state.hidden_sections));

        // A bad list or item reads as nothing rather than failing the file.
        let mixed: BookState = serde_json::from_str(
            r#"{"page":3,"hidden_sections":["/body/p[1]",{"position":"/body/p[2]","level":1},{"level":"x"}]}"#,
        )?;
        assert_eq!(
            (mixed.page, mixed.hidden_sections),
            (3, vec![HiddenSection { position: "/body/p[2]".into(), level: 1 }])
        );
        let bad: BookState = serde_json::from_str(r#"{"page":3,"hidden_sections":"/body/p[1]"}"#)?;
        assert_eq!((bad.page, bad.hidden_sections), (3, vec![]));
        Ok(())
    }
    #[test]
    fn adding_folders_skips_covered_ones_and_absorbs_subfolders() {
        let folders = vec![PathBuf::from("/mnt/us/documents"), PathBuf::from("/mnt/us/books/Tolkien")];
        assert_eq!(with_folder(&folders, Path::new("/mnt/us/documents")), None);
        assert_eq!(with_folder(&folders, Path::new("/mnt/us/documents/Fiction")), None);
        assert_eq!(
            with_folder(&folders, Path::new("/mnt/us/books")),
            Some(vec![PathBuf::from("/mnt/us/documents"), PathBuf::from("/mnt/us/books")])
        );
        // A shared prefix that isn't a parent folder is a different folder.
        assert_eq!(with_folder(&folders, Path::new("/mnt/us/doc")).map(|f| f.len()), Some(3));
        // Narrowing swaps the folder holding it, and only a strict parent.
        assert_eq!(
            narrowed_to(&folders, Path::new("/mnt/us/documents/Fiction")),
            Some(vec![PathBuf::from("/mnt/us/documents/Fiction"), PathBuf::from("/mnt/us/books/Tolkien")])
        );
        assert_eq!(narrowed_to(&folders, Path::new("/mnt/us/documents")), None);
        assert_eq!(narrowed_to(&folders, Path::new("/mnt/us/books")), None);
    }
    #[test]
    fn freezing_stops_every_save_in_that_data_folder_only() -> Result<()> {
        let frozen = tempfile::tempdir()?;
        let other = tempfile::tempdir()?;
        let store = Store::at(frozen.path().to_path_buf());
        let elsewhere = Store::at(other.path().to_path_buf());
        store.save_book("kept", &BookState::default())?;
        assert!(!store.live_data_edited());
        store.clone().note_live_data_edit();
        assert!(store.live_data_edited(), "clones share it");
        store.clone().freeze();
        store.save_settings(&Settings::default())?;
        store.save_library(&LibraryIndex::default())?;
        store.save_navigation(&Navigation::default())?;
        store.save_book("new", &BookState::default())?;
        let (written, err) = store
            .save_books(&[("b1".into(), BookState::default()), ("b2".into(), BookState::default())], &mut |_, _| {});
        assert_eq!((written, err.is_none()), (2, true));
        store.remove_book("kept")?;
        store.save_dictionary_folders(&[])?;
        for name in [
            "settings.json",
            "library.json",
            "library-navigation.json",
            "books/new.json",
            "books/b1.json",
            "books/b2.json",
            "dictionary-folders.json",
        ] {
            assert!(!frozen.path().join(name).exists(), "{name} was written");
        }
        assert!(frozen.path().join("books/kept.json").exists(), "nor removed");
        elsewhere.save_settings(&Settings::default())?;
        assert!(other.path().join("settings.json").exists(), "another data folder still saves");
        assert!(!elsewhere.live_data_edited());
        Ok(())
    }
    #[test]
    fn book_removals_are_synced_once_per_batch() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let store = Store::at(dir.path().to_path_buf());
        for id in ["a", "b", "c"] {
            store.save_book(id, &BookState::default())?;
        }
        let before = removal_sync_count();
        store.remove_books(["a", "b", "missing"])?;
        assert_eq!(removal_sync_count() - before, 1);
        let exists = |id: &str| dir.path().join(format!("books/{id}.json")).exists();
        assert_eq!((exists("a"), exists("b"), exists("c")), (false, false, true));
        store.remove_book("a")?;
        assert_eq!(removal_sync_count() - before, 1, "nothing removed, nothing to sync");
        Ok(())
    }
    #[test]
    fn edits_set_aside_invalid_records_and_stop_at_unreadable_ones() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let store = Store::at(dir.path().to_path_buf());
        std::fs::create_dir_all(dir.path().join("books"))?;
        assert!(store.book_to_edit("missing")?.position.0.is_empty());
        std::fs::write(dir.path().join("books/bad.json"), "{not json")?;
        assert!(store.book_to_edit("bad")?.position.0.is_empty());
        assert_eq!(std::fs::read(dir.path().join("books/bad.json.bad"))?, b"{not json");
        // Not a passing failure to read as a new book, and overwrite.
        std::fs::create_dir(dir.path().join("books/locked.json"))?;
        assert!(store.book_to_edit("locked").is_err());
        // Settings too: an unreadable file shows the defaults and isn't
        // overwritten by them; an invalid one is set aside.
        std::fs::create_dir(dir.path().join("settings.json"))?;
        assert_eq!(store.settings().page_flash, Settings::default().page_flash);
        assert!(store.update_settings(|s| s.page_flash = 3).is_err());
        assert!(dir.path().join("settings.json").is_dir());
        std::fs::remove_dir(dir.path().join("settings.json"))?;
        std::fs::write(dir.path().join("settings.json"), "[1]")?;
        store.update_settings(|s| s.page_flash = 3)?;
        assert_eq!(std::fs::read(dir.path().join("settings.json.bad"))?, b"[1]");
        assert_eq!(store.settings().page_flash, 3);
        Ok(())
    }
    #[test]
    fn settings_are_cached_across_clones_and_updated_on_save() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let store = Store::at(dir.path().to_path_buf());
        let clone = store.clone();
        std::fs::write(dir.path().join("settings.json"), r#"{"page_flash":12,"hostname":"bad host!"}"#)?;
        let initial = store.settings();
        assert_eq!(initial.page_flash, 12);
        assert_eq!(initial.hostname, verso_mdns::DEFAULT_LABEL);
        // External edits on disk are not re-read once cached.
        std::fs::write(dir.path().join("settings.json"), r#"{"page_flash":3}"#)?;
        assert_eq!(clone.settings().page_flash, 12);
        // Saving updates the cache across clones and normalizes the hostname.
        let updated = Settings { page_flash: 4, hostname: "still bad!".into(), ..initial };
        store.save_settings(&updated)?;
        let read_back = clone.settings();
        assert_eq!(read_back.page_flash, 4);
        assert_eq!(read_back.hostname, verso_mdns::DEFAULT_LABEL);
        // The file holds the normalized settings the cache does.
        store.update_settings(|s| s.text_files_min_kb = 100_001)?;
        let on_disk: Settings = serde_json::from_slice(&std::fs::read(dir.path().join("settings.json"))?)?;
        assert_eq!((on_disk.hostname.as_str(), on_disk.text_files_min_kb), (verso_mdns::DEFAULT_LABEL, 50));
        // A failed save leaves the cached settings untouched.
        std::fs::remove_file(dir.path().join("settings.json"))?;
        std::fs::create_dir_all(dir.path().join("settings.json"))?;
        let bad = Settings { page_flash: 99, ..read_back };
        assert!(store.save_settings(&bad).is_err());
        assert_eq!(clone.settings().page_flash, 4);
        Ok(())
    }
    #[test]
    fn saving_settings_is_noticed_by_clones() -> Result<()> {
        let root = std::env::temp_dir().join(format!("verso-store-saves-{}", std::process::id()));
        let store = Store::at(root.clone());
        let other = store.clone();
        let before = other.settings_saves();
        store.save_library_folders(vec!["/books".into()])?;
        assert_ne!(other.settings_saves(), before);
        assert_eq!(other.settings().library_folders, Some(vec![PathBuf::from("/books")]));
        std::fs::remove_dir_all(root)?;
        Ok(())
    }
    #[test]
    fn concurrent_update_settings_never_corrupts_or_loses_fields() -> Result<()> {
        use crate::library::sort::Sort;
        let dir = tempfile::tempdir()?;
        let store = Store::at(dir.path().to_path_buf());
        let rounds = 20usize;
        let barrier = std::sync::Arc::new(std::sync::Barrier::new(3));
        let key = "12345678-1234-1234-1234-1234567890ab:fx";

        let s1 = store.clone();
        let b1 = barrier.clone();
        let t1 = std::thread::spawn(move || {
            b1.wait();
            (0..rounds)
                .map(|i| {
                    let sort = if i + 1 == rounds { Sort::Series } else { Sort::ALL[i % Sort::ALL.len()] };
                    s1.update_settings(|s| s.library_sort = sort).unwrap()
                })
                .collect::<Vec<_>>()
        });
        let s2 = store.clone();
        let b2 = barrier.clone();
        let t2 = std::thread::spawn(move || {
            b2.wait();
            (0..rounds).map(|_| s2.update_settings(|s| s.page_flash += 1).unwrap()).collect::<Vec<_>>()
        });
        let s3 = store.clone();
        let b3 = barrier.clone();
        let t3 = std::thread::spawn(move || {
            b3.wait();
            (0..rounds)
                .map(|i| {
                    let provider = if i + 1 == rounds { TranslateProvider::DeepL } else { TranslateProvider::Google };
                    s3.update_settings(|s| {
                        s.translate_provider = provider;
                        s.deepl_api_key = Some(key.to_owned());
                    })
                    .unwrap()
                })
                .collect::<Vec<_>>()
        });

        let mut pairs = Vec::new();
        for t in [t1, t2, t3] {
            pairs.extend(t.join().unwrap());
        }
        assert_eq!(pairs.len(), rounds * 3);
        let mut befores: Vec<u64> = pairs
            .iter()
            .map(|&(before, after)| {
                assert_eq!(after, before + 1);
                before
            })
            .collect();
        befores.sort_unstable();
        assert_eq!(befores, (0..(rounds * 3) as u64).collect::<Vec<_>>());
        assert_eq!(store.settings_saves(), (rounds * 3) as u64);

        // Both cached and freshly read settings on disk preserve every thread's edits.
        for settings in [store.settings(), Store::at(dir.path().to_path_buf()).settings()] {
            assert_eq!(settings.library_sort, Sort::Series);
            assert_eq!(settings.page_flash, DEFAULT_PAGE_FLASH + rounds as u32);
            assert_eq!(settings.translate_provider, TranslateProvider::DeepL);
            assert_eq!(settings.deepl_api_key.as_deref(), Some(key));
        }
        Ok(())
    }
    #[test]
    fn folder_lists_preserve_spaces_and_override_legacy_settings() {
        let mut settings = Settings { library_folder: Some("/old".into()), ..Default::default() };
        assert_eq!(folder_paths_with(settings.clone(), None), vec![PathBuf::from("/old")]);
        settings.library_folders =
            Some(vec!["/mnt/us/documents".into(), "/mnt/us/My Library".into(), "/mnt/us/My Library".into()]);
        assert_eq!(
            folder_paths_with(settings.clone(), None),
            vec![PathBuf::from("/mnt/us/documents"), PathBuf::from("/mnt/us/My Library")]
        );
        assert_eq!(
            folder_paths_with(settings, Some("/override one:/override two".into())),
            vec![PathBuf::from("/override one"), PathBuf::from("/override two")]
        );
    }
    #[test]
    fn records_survive_interrupted_writes_removed_folders_and_moves() -> Result<()> {
        let root = std::env::temp_dir().join(format!("verso-store-{}", std::process::id()));
        std::fs::create_dir_all(&root)?;
        let store = Store::at(root.join("data"));
        let s = BookState {
            position: Position("/body/p[5]/text().23".into()),
            page: 6,
            progress: 3210,
            last_opened: 42,
            ..BookState::default()
        };
        store.save_book("abc", &s)?;
        // Saves remember the folder; one removed since is made again.
        std::fs::remove_dir_all(store.book_path("abc").parent().unwrap())?;
        store.save_book("abc", &s)?;
        std::fs::write(store.book_path("abc").with_extension("json.tmp"), b"{broken")?;
        assert_eq!(store.book("abc").position, s.position);
        assert_eq!(store.book("absent").progress, 0);
        store.save_settings(&Settings::default())?;
        assert_eq!(store.settings().typography, Typography::default());
        let a = root.join("a.epub");
        std::fs::write(&a, b"book")?;
        let id = book_id(&a)?;
        std::fs::create_dir_all(root.join("moved"))?;
        let b = root.join("moved/a.epub");
        std::fs::rename(&a, &b)?;
        assert_eq!(id, book_id(&b)?);
        std::fs::write(&b, b"different edition")?;
        assert_ne!(id, book_id(&b)?);
        std::fs::remove_dir_all(root)?;
        Ok(())
    }
    #[test]
    fn save_books_batches_cleans_up_tmp_files_and_uses_single_file_path_for_one() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let store = Store::at(dir.path().to_path_buf());
        let books_dir = dir.path().join("books");
        let tmp_files = || -> Vec<String> {
            std::fs::read_dir(&books_dir)
                .into_iter()
                .flatten()
                .flatten()
                .filter_map(|e| e.file_name().into_string().ok())
                .filter(|name| name.ends_with(".tmp"))
                .collect()
        };
        let state = |pos: &str| BookState { position: Position(pos.into()), ..Default::default() };

        // Empty batch does nothing.
        let before_syncs = batch_sync_count();
        assert_eq!(store.save_books(&[], &mut |_, _| {}).0, 0);
        assert_eq!((batch_sync_count(), store.book_saves(), store.bulk_saves()), (before_syncs, 0, 0));

        // Single-file batch uses f.sync_all() rather than sync_batch_data().
        let (written, err) = store.save_books(&[("solo".into(), state("/solo"))], &mut |_, _| {});
        assert_eq!((written, err.is_none()), (1, true));
        assert_eq!(batch_sync_count(), before_syncs, "single file must not trigger a batch sync");
        assert_eq!(store.book("solo").position.0, "/solo");
        assert!(tmp_files().is_empty());

        // Multi-file batch uses one batch sync and recovers if the cached folder was removed.
        std::fs::remove_dir_all(&books_dir)?;
        let (written, err) = store.save_books(
            &[("a".into(), state("/a")), ("b".into(), state("/b")), ("c".into(), state("/c"))],
            &mut |_, _| {},
        );
        assert_eq!((written, err.is_none()), (3, true));
        assert_eq!(batch_sync_count(), before_syncs + 1);
        assert_eq!((store.book("a").position.0.as_str(), store.book("c").position.0.as_str()), ("/a", "/c"));
        assert!(tmp_files().is_empty());

        // Phase 1 (.tmp create) failure writes nothing and cleans up earlier .tmp files.
        let blocked_tmp = books_dir.join("p1.json.tmp");
        std::fs::create_dir(&blocked_tmp)?;
        let (written, err) = store.save_books(
            &[("p0".into(), state("/p0")), ("p1".into(), state("/p1")), ("p2".into(), state("/p2"))],
            &mut |_, _| {},
        );
        assert_eq!(written, 0);
        assert!(err.unwrap().to_string().contains("p1"));
        assert!(store.book("p0").position.0.is_empty());
        assert!(!books_dir.join("p0.json.tmp").exists(), "staged .tmp removed");
        std::fs::remove_dir(&blocked_tmp)?;

        // Phase 3 (mid-batch rename) failure stops at first error and removes all unrenamed .tmp files.
        let blocked_dst = books_dir.join("m1.json");
        std::fs::create_dir_all(blocked_dst.join("in-the-way"))?;
        let (written, err) = store.save_books(
            &[("m0".into(), state("/m0")), ("m1".into(), state("/m1")), ("m2".into(), state("/m2"))],
            &mut |_, _| {},
        );
        assert_eq!(written, 1);
        assert!(err.unwrap().to_string().contains("m1"));
        assert_eq!(store.book("m0").position.0, "/m0");
        assert!(store.book("m2").position.0.is_empty(), "stopped on first rename failure");
        assert!(tmp_files().is_empty(), "unrenamed .tmp files removed");
        std::fs::remove_dir_all(&blocked_dst)?;

        // Retrying the remaining entries succeeds.
        let (written, err) =
            store.save_books(&[("m1".into(), state("/m1")), ("m2".into(), state("/m2"))], &mut |_, _| {});
        assert_eq!((written, err.is_none()), (2, true));
        assert_eq!((store.book("m1").position.0.as_str(), store.book("m2").position.0.as_str()), ("/m1", "/m2"));
        assert!(tmp_files().is_empty());
        Ok(())
    }

    #[test]
    fn unfinishing_skips_books_with_no_state() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let store = Store::at(dir.path().to_path_buf());
        store.save_book("saved", &BookState { finished: true, ..Default::default() })?;
        let ids: Vec<String> = ["missing-1", "saved", "missing-2", "missing-3"].map(str::to_owned).into();
        let before = BOOK_EDIT_READS.with(std::cell::Cell::get);
        let (changed, err) = store.set_finished(&ids, false, &|_| None);
        assert!(err.is_none());
        assert_eq!(BOOK_EDIT_READS.with(std::cell::Cell::get) - before, 1, "only saved book read");
        assert_eq!(changed.len(), 1);
        assert_eq!(changed[0].0, "saved");
        assert!(!changed[0].1.finished);
        Ok(())
    }

    #[test]
    fn library_worker_context_strips_service_handles() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::at(dir.path().to_path_buf());
        let ctx = store.library_worker_context();
        assert!(!std::sync::Arc::ptr_eq(&ctx.dictionary_service, &store.dictionary_service));
        assert!(!std::sync::Arc::ptr_eq(&ctx.dictionary_downloads, &store.dictionary_downloads));
        assert!(!std::sync::Arc::ptr_eq(&ctx.catalog_downloads, &store.catalog_downloads));
        assert!(!std::sync::Arc::ptr_eq(&ctx.library_worker, &store.library_worker));
        assert!(!std::sync::Arc::ptr_eq(&ctx.sync, &store.sync));
        assert!(!std::sync::Arc::ptr_eq(&ctx.wifi, &store.wifi));
        assert!(!std::sync::Arc::ptr_eq(&ctx.updates, &store.updates));
        assert!(!std::sync::Arc::ptr_eq(&ctx.online, &store.online));
        assert!(ctx.l10n_override.is_none());
        assert!(std::sync::Arc::ptr_eq(&ctx.space, &store.space));
        assert!(std::sync::Arc::ptr_eq(&ctx.book_saves, &store.book_saves));
        let catalog = store.catalog_context();
        assert!(std::sync::Arc::ptr_eq(&catalog.library_worker, &store.library_worker));
        assert!(!std::sync::Arc::ptr_eq(&catalog.catalog_downloads, &store.catalog_downloads));
        assert!(!std::sync::Arc::ptr_eq(&catalog.dictionary_downloads, &store.dictionary_downloads));
    }
}
