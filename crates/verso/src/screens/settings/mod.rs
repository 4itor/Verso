//! Settings: a list of eight categories (`list`), each a page of its own,
//! with deeper pages under some (Text, Page layout, Page numbers, Tap zones, Highlights,
//! Progress sync, Full refresh, Interface, Dark mode, Sleep screen, Top Drawer, Interface font, Keyboard layouts,
//! Translate, Library folders, Home, Progress bars, Text files, About this Kindle, titled for the device). A page is data (`model`): sections of rows built from
//! the stored settings, laid out (`layout`) and shown by
//! `SettingsPage` (`screen`). Every page is an ordinary screen on the app
//! stack, so Back and links from elsewhere work like the rest of the app,
//! and each page keeps only the state it shows. 🔍 on the list opens
//! `search`, which indexes the pages by building them, so every row is
//! found with no list of settings to keep in step.
//!
//! After the screen turns, the settings screens come back as they were:
//! each notes itself in `RelayoutState::settings` and `rebuild` makes them
//! again. Settings opens on the list and never remembers a page, except
//! that the Top Drawer opens one page directly: About from its tile, and a
//! tile's own page from a long press on it.
mod about;
mod advanced;
mod calibre;
mod catalogs;
mod dark_mode;
mod display;
mod drawer;
mod help;
mod home_card;
mod input_panel;
mod interface;
mod layout;
mod library;
mod list;
mod lookup;
mod model;
mod page_layout;
mod picker;
mod progress_sync;
mod reading;
mod refresh;
mod report;
mod screen;
mod search;
mod sleep;
mod text;
mod text_files;
mod translate;
mod updates;
mod wifi;

use std::borrow::Cow;

use crate::geom::Rect;
use crate::gfx::Icon;
use crate::i18n::L10n;
use crate::platform::Waker;
use crate::screens::{EventCx, Screen};
use crate::store::{Settings, Store};
use crate::ui::theme::Theme;

pub(super) use layout::{draw_zones, switch_row};
use model::{Page, RowId, Section};
use screen::SettingsPage;

/// Every settings page: the eight categories on the list, then the pages
/// under them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PageId {
    Reading,
    Display,
    Library,
    Lookup,
    Wifi,
    Updates,
    Help,
    Advanced,
    DarkMode,
    SleepScreen,
    SleepOptions,
    SleepPicture,
    Language,
    Translate,
    LibraryFolders,
    Home,
    HomeCard,
    Covers,
    ProgressBars,
    TopDrawer,
    KeyboardLayouts,
    Text,
    PageLayout,
    Pages,
    TapZones,
    Highlights,
    TextFiles,
    Interface,
    InterfaceFont,
    ProgressSync,
    SyncServer,
    ProgressSyncOptions,
    About,
    Refresh,
    Catalogs,
    CatalogFolder,
    Calibre,
    CalibreFolder,
}

impl PageId {
    /// The list's rows, in order.
    pub const CATEGORIES: [PageId; 8] = [
        Self::Reading,
        Self::Display,
        Self::Library,
        Self::Lookup,
        Self::Wifi,
        Self::Updates,
        Self::Help,
        Self::Advanced,
    ];

    /// The categories, then the deeper pages. One catalogue's editor and
    /// its preset picker stay out: they need the catalogue's id, which
    /// `PageId` cannot carry (`SettingsScreen::Catalog` /
    /// `CatalogPreset`), so generic walks (search, the turn sweep) never
    /// meet them; the Catalogs list stays searchable instead.
    pub const ALL: [PageId; 38] = [
        Self::Reading,
        Self::Display,
        Self::Library,
        Self::Lookup,
        Self::Wifi,
        Self::Updates,
        Self::Help,
        Self::Advanced,
        Self::DarkMode,
        Self::SleepScreen,
        Self::SleepOptions,
        Self::SleepPicture,
        Self::Language,
        Self::Translate,
        Self::LibraryFolders,
        Self::Home,
        Self::HomeCard,
        Self::Covers,
        Self::ProgressBars,
        Self::TopDrawer,
        Self::KeyboardLayouts,
        Self::Text,
        Self::PageLayout,
        Self::Pages,
        Self::TapZones,
        Self::Highlights,
        Self::TextFiles,
        Self::Interface,
        Self::InterfaceFont,
        Self::ProgressSync,
        Self::SyncServer,
        Self::ProgressSyncOptions,
        Self::About,
        Self::Refresh,
        Self::Catalogs,
        Self::CatalogFolder,
        Self::Calibre,
        Self::CalibreFolder,
    ];

    /// Fixed English page name for logs, screen stacks, and diagnostics.
    pub fn log_name(self) -> &'static str {
        match self {
            Self::About => match crate::platform::device_name() {
                "Kobo" => "About this Kobo",
                "Tolino" => "About this Tolino",
                _ => "About this Kindle",
            },
            Self::Reading => "Reading",
            Self::Display => "Display",
            Self::Library => "Library",
            Self::Lookup => "Dictionaries & translation",
            Self::Wifi => "Wi-Fi & transfer",
            Self::Updates => "Updates & downloads",
            Self::Help => "Help",
            Self::Advanced => "Advanced",
            Self::DarkMode => "Dark mode",
            Self::SleepScreen => "Sleep screen",
            Self::SleepOptions => "Pictures",
            Self::SleepPicture => "Sleep picture",
            Self::Language => "Language",
            Self::Translate => "Translate",
            Self::LibraryFolders => "Library folders",
            Self::Home => "Home",
            Self::HomeCard => "Continue reading",
            Self::Covers => "Covers",
            Self::ProgressBars => "Progress bars",
            Self::TopDrawer => "Top Drawer",
            Self::KeyboardLayouts => "Keyboard layouts",
            Self::Text => "Text",
            Self::PageLayout => "Page layout",
            Self::Pages => "Pages",
            Self::TapZones => "Tap zones",
            Self::Highlights => "Highlights",
            Self::TextFiles => "Text files",
            Self::Interface => "Interface",
            Self::InterfaceFont => "Interface font",
            Self::ProgressSync => "Progress sync",
            Self::SyncServer => "Server",
            Self::ProgressSyncOptions => "Sync options",
            Self::Refresh => "Full refresh",
            Self::Catalogs => "Catalogs",
            Self::CatalogFolder => "Save books to",
            Self::Calibre => "Calibre",
            Self::CalibreFolder => "Send books to",
        }
    }

    pub fn title(self, l10n: L10n) -> Cow<'static, str> {
        let key = match self {
            Self::About => {
                return Cow::Owned(
                    l10n.fmt("settings-page-about", &[("device", crate::platform::device_name().into())]),
                );
            }
            Self::Reading => "settings-page-reading",
            Self::Display => "settings-page-display",
            Self::Library => "settings-page-library",
            Self::Lookup => "settings-page-lookup",
            Self::Wifi => "settings-page-wifi",
            Self::Updates => "settings-page-updates",
            Self::Help => "settings-page-help",
            Self::Advanced => "settings-page-advanced",
            Self::DarkMode => "settings-page-dark-mode",
            Self::SleepScreen => "settings-page-sleep-screen",
            Self::SleepOptions => "settings-page-sleep-options",
            Self::SleepPicture => "settings-page-sleep-picture",
            Self::Language => "settings-page-language",
            Self::Translate => "settings-page-translate",
            Self::LibraryFolders => "settings-page-library-folders",
            Self::Home => "settings-page-home",
            Self::HomeCard => "settings-page-home-card",
            Self::Covers => "settings-page-covers",
            Self::ProgressBars => "settings-page-progress-bars",
            Self::TopDrawer => "settings-page-top-drawer",
            Self::KeyboardLayouts => "settings-page-keyboard-layouts",
            Self::Text => "settings-page-text",
            Self::PageLayout => "settings-page-page-layout",
            Self::Pages => "settings-page-pages",
            Self::TapZones => "settings-page-tap-zones",
            Self::Highlights => "settings-page-highlights",
            Self::TextFiles => "settings-page-text-files",
            Self::Interface => "settings-page-interface",
            Self::InterfaceFont => "settings-page-interface-font",
            Self::ProgressSync => "settings-page-progress-sync",
            Self::SyncServer => "settings-page-sync-server",
            Self::ProgressSyncOptions => "settings-page-sync-options",
            Self::Refresh => "settings-page-refresh",
            Self::Catalogs => "settings-page-catalogs",
            Self::CatalogFolder => "settings-page-catalog-folder",
            Self::Calibre => "settings-page-calibre",
            Self::CalibreFolder => "settings-page-calibre-folder",
        };
        l10n.t(key)
    }

    /// The title in the top bar of a narrow screen, where the long ones
    /// don't fit beside the battery.
    fn short_title(self, l10n: L10n) -> Cow<'static, str> {
        match self {
            Self::Lookup => l10n.t("settings-short-lookup"),
            Self::Updates => l10n.t("settings-short-updates"),
            Self::About => l10n.t("settings-short-about"),
            Self::KeyboardLayouts => l10n.t("settings-short-keyboard-layouts"),
            Self::ProgressSyncOptions => l10n.t("settings-short-sync-options"),
            other => other.title(l10n),
        }
    }

    /// Its picture on the list (and in search results).
    pub fn icon(self) -> Icon {
        match self {
            Self::Reading | Self::Pages | Self::TapZones => Icon::BookOpen,
            Self::Text | Self::InterfaceFont => Icon::TextSize,
            Self::PageLayout => Icon::Layout,
            Self::Display | Self::Refresh => Icon::Sun,
            Self::Library
            | Self::LibraryFolders
            | Self::Covers
            | Self::ProgressBars
            | Self::TextFiles
            | Self::CatalogFolder
            | Self::CalibreFolder => Icon::Folder,
            Self::Calibre => Icon::Library,
            Self::Catalogs => Icon::Globe,
            Self::Home | Self::HomeCard => Icon::Home,
            Self::Lookup => Icon::TextSize,
            Self::Wifi => Icon::Wifi,
            Self::Updates => Icon::Refresh,
            Self::ProgressSync | Self::SyncServer | Self::ProgressSyncOptions => Icon::Sync,
            Self::Help => Icon::Info,
            Self::Advanced => Icon::Settings,
            Self::DarkMode => Icon::Moon,
            Self::SleepScreen | Self::SleepOptions | Self::SleepPicture => Icon::Portrait,
            Self::Translate | Self::Language => Icon::Globe,
            Self::TopDrawer | Self::Interface | Self::KeyboardLayouts => Icon::Menu,
            Self::Highlights => Icon::Highlighter,
            Self::About => Icon::Info,
        }
    }

    /// The page with the link to this one; None for the list's categories.
    pub fn parent(self) -> Option<PageId> {
        match self {
            Self::SleepPicture => Some(Self::SleepOptions),
            Self::SleepOptions => Some(Self::SleepScreen),
            Self::SleepScreen | Self::Interface | Self::Refresh => Some(Self::Display),
            Self::DarkMode | Self::TopDrawer | Self::InterfaceFont | Self::KeyboardLayouts | Self::Language => {
                Some(Self::Interface)
            }
            Self::Translate => Some(Self::Lookup),
            Self::About => Some(Self::Help),
            Self::LibraryFolders | Self::Home | Self::Covers | Self::ProgressBars | Self::TextFiles => {
                Some(Self::Library)
            }
            Self::HomeCard => Some(Self::Home),
            Self::Catalogs | Self::CatalogFolder => Some(Self::Library),
            Self::Calibre => Some(Self::Library),
            Self::CalibreFolder => Some(Self::Calibre),
            Self::SyncServer | Self::ProgressSyncOptions => Some(Self::ProgressSync),
            Self::Text | Self::PageLayout | Self::Pages | Self::TapZones | Self::Highlights | Self::ProgressSync => {
                Some(Self::Reading)
            }
            _ => None,
        }
    }

    /// What the page holds, for the second line of the row or search result
    /// that opens it, where the value alone would hide it. The link rows on
    /// pages set their own subs; search asks here.
    fn page_sub(self, l10n: L10n) -> Option<String> {
        match self {
            Self::Interface => Some(interface::interface_sub(l10n)),
            Self::Lookup => Some(l10n.t("lookup-page-sub").into_owned()),
            _ => None,
        }
    }

    /// The page and the pages above it, top first.
    fn path(self) -> Vec<PageId> {
        let mut path = vec![self];
        while let Some(parent) = path[0].parent() {
            path.insert(0, parent);
        }
        path
    }

    /// Words search finds the page by that its title doesn't use.
    fn keywords(self, l10n: L10n) -> Vec<String> {
        let key = match self {
            Self::Display => "settings-kw-display",
            Self::Library | Self::LibraryFolders => "settings-kw-library",
            Self::Lookup => "settings-kw-lookup",
            Self::Wifi => "settings-kw-wifi",
            Self::Updates => "settings-kw-updates",
            Self::Help => "settings-kw-help",
            Self::DarkMode => "settings-kw-dark-mode",
            Self::SleepScreen => "settings-kw-sleep-screen",
            Self::SleepOptions => "settings-kw-sleep-options",
            Self::SleepPicture => "settings-kw-sleep-picture",
            Self::Language => "settings-kw-language",
            Self::Translate => "settings-kw-translate",
            Self::TopDrawer => "settings-kw-top-drawer",
            Self::Home => "settings-kw-home",
            Self::HomeCard => "settings-kw-home-card",
            Self::Covers => "settings-kw-covers",
            Self::ProgressBars => "settings-kw-progress-bars",
            Self::KeyboardLayouts => "settings-kw-keyboard-layouts",
            Self::Text => "settings-kw-text",
            Self::PageLayout => "settings-kw-page-layout",
            Self::Pages => "settings-kw-pages",
            Self::TapZones => "settings-kw-tap-zones",
            Self::Highlights => "settings-kw-highlights",
            Self::TextFiles => "settings-kw-text-files",
            Self::Interface => "settings-kw-interface",
            Self::InterfaceFont => "settings-kw-interface-font",
            Self::ProgressSync => "settings-kw-progress-sync",
            Self::SyncServer => "settings-kw-sync-server",
            Self::ProgressSyncOptions => "settings-kw-sync-options",
            Self::About => "settings-kw-about",
            Self::Refresh => "settings-kw-refresh",
            Self::Catalogs => "settings-kw-catalogs",
            Self::CatalogFolder => "settings-kw-catalog-folder",
            Self::Calibre => "settings-kw-calibre",
            Self::CalibreFolder => "settings-kw-calibre-folder",
            Self::Reading | Self::Advanced => return Vec::new(),
        };
        l10n.keywords(key)
    }

    /// Its name for `--screen settings/<name>` in the simulator.
    fn slug(self) -> &'static str {
        match self {
            Self::Reading => "reading",
            Self::Display => "display",
            Self::Library => "library",
            Self::Lookup => "dictionaries",
            Self::Wifi => "wifi",
            Self::Updates => "updates",
            Self::Help => "help",
            Self::Advanced => "advanced",
            Self::DarkMode => "dark-mode",
            Self::SleepScreen => "sleep-screen",
            Self::SleepOptions => "sleep-options",
            Self::SleepPicture => "sleep-picture",
            Self::Language => "language",
            Self::Translate => "translate",
            Self::LibraryFolders => "library-folders",
            Self::Home => "home",
            Self::HomeCard => "home-card",
            Self::Covers => "covers",
            Self::ProgressBars => "progress-bars",
            Self::TopDrawer => "top-drawer",
            Self::KeyboardLayouts => "keyboard-layouts",
            Self::Text => "text",
            Self::PageLayout => "page-layout",
            Self::Pages => "pages",
            Self::TapZones => "tap-zones",
            Self::Highlights => "highlights",
            Self::TextFiles => "text-files",
            Self::Interface => "interface",
            Self::InterfaceFont => "interface-font",
            Self::ProgressSync => "progress-sync",
            Self::SyncServer => "sync-server",
            Self::ProgressSyncOptions => "sync-options",
            Self::About => "about",
            Self::Refresh => "refresh",
            Self::Catalogs => "catalogs",
            Self::CatalogFolder => "catalog-folder",
            Self::Calibre => "calibre",
            Self::CalibreFolder => "calibre-folder",
        }
    }

    /// The page's current values in a line, for the row that opens it.
    /// Reads the store's cached state only: no page is made.
    pub fn summary(self, store: &Store) -> String {
        let s = store.settings();
        let l10n = store.l10n();
        match self {
            Self::Reading => reading::summary(&s, l10n),
            Self::Display => display::summary(&s, store),
            Self::Library => library::summary(&s, store),
            Self::Lookup => {
                l10n.fmt("settings-summary-lookup", &[("translate", translate::translate_summary(&s, l10n).into())])
            }
            Self::Wifi => wifi::summary(&s, store),
            Self::Updates => updates::summary(&s, store),
            Self::Help => l10n.t("settings-summary-help").into_owned(),
            Self::About => l10n.t("settings-summary-about").into_owned(),
            Self::Advanced => advanced::summary(&s, l10n),
            Self::DarkMode if !s.dark_mode => l10n.t("switch-off").into_owned(),
            Self::DarkMode => dark_mode::dark_summary(&s, store.has_eclipse_waveforms(), l10n).into_owned(),
            Self::SleepScreen => sleep::sleep_summary(&s, l10n),
            Self::SleepOptions => sleep::options_summary(&s, l10n),
            Self::SleepPicture => sleep::sleep_picture_value(&s, l10n).into_owned(),
            Self::Language => l10n.name().to_owned(),
            Self::Translate => translate::translate_summary(&s, l10n),
            Self::LibraryFolders => library::folders_summary(store.library_folders().len(), l10n),
            Self::Home => library::home_summary(&s, l10n),
            Self::HomeCard => library::home_card_summary(&s, l10n),
            Self::Covers => library::covers_summary(&s, l10n),
            Self::ProgressBars => library::progress_summary(&s, l10n),
            Self::TopDrawer => drawer::summary(store),
            Self::KeyboardLayouts => interface::keyboard_summary(&s),
            Self::Text => text::summary(&s, l10n),
            Self::PageLayout => page_layout::summary(&s, l10n),
            Self::Pages => reading::pages_summary(&s, l10n),
            Self::TapZones => reading::tap_zones_summary(&s, l10n),
            Self::Highlights => reading::highlights_summary(&s, reading::colour_screen(store), l10n),
            Self::TextFiles => text_files::summary(&s, l10n),
            Self::Interface => interface::summary(&s, l10n),
            Self::InterfaceFont => interface::font_summary(&s),
            Self::ProgressSync => progress_sync::summary(&s, l10n),
            Self::SyncServer => progress_sync::server_summary(&s, l10n),
            Self::ProgressSyncOptions => progress_sync::options_summary(&s, l10n),
            Self::Refresh => refresh::summary(&s, l10n),
            Self::Catalogs => catalogs::catalogs_summary(store),
            Self::CatalogFolder => catalogs::catalog_folder_summary(store),
            Self::Calibre => calibre::summary(&s, l10n),
            Self::CalibreFolder => catalogs::calibre_folder_summary(store),
        }
    }

    /// The page as a screen to push.
    pub fn open(self, t: &Theme, screen: Rect, env: &Env) -> Box<dyn Screen> {
        self.open_marked(t, screen, env, None)
    }

    /// The page with a bar beside row `mark` until the next touch, for a
    /// search result.
    fn open_marked(self, t: &Theme, screen: Rect, env: &Env, mark: Option<RowId>) -> Box<dyn Screen> {
        // A macro, not a closure: each page is its own type.
        macro_rules! page {
            ($page:expr) => {{
                let mut page = SettingsPage::new(t, screen, env.store.clone(), $page);
                page.mark = mark;
                Box::new(page)
            }};
        }
        let store = env.store.clone();
        match self {
            Self::About => page!(about::AboutPage::new(env.clone()).opened()),
            Self::Reading => page!(reading::ReadingPage::new(env.clone())),
            Self::Display => page!(display::DisplayPage::new(env.clone())),
            Self::Library => page!(library::LibraryPage::new(env.clone())),
            Self::Lookup => page!(lookup::LookupPage::new(env.clone())),
            Self::Wifi => page!(wifi::WifiPage::new(env.clone()).opened()),
            Self::Updates => page!(updates::UpdatesPage::new(env.clone()).opened()),
            Self::Help => page!(help::HelpPage::new(env.clone())),
            Self::Advanced => page!(advanced::AdvancedPage::new(store)),
            Self::DarkMode => page!(dark_mode::DarkModePage::new(store)),
            Self::SleepScreen => page!(sleep::SleepPage::new(env.clone())),
            Self::SleepOptions => page!(sleep::SleepOptionsPage::new(env.clone())),
            Self::SleepPicture => Box::new(sleep::SleepPictureScreen::new(t, screen, env.clone())),
            Self::Language => Box::new(display::LanguageScreen::new(t, screen, env.clone())),
            Self::Translate => page!(translate::TranslatePage::new(t, screen, store, env.waker.clone())),
            Self::LibraryFolders => Box::new(library::FoldersScreen::new(t, screen, store, env.waker.clone())),
            Self::Home => page!(library::HomePage::new(env.clone())),
            Self::HomeCard => page!(home_card::HomeCardPage::new(env.clone())),
            Self::Covers => page!(library::CoversPage::new(store)),
            Self::ProgressBars => page!(library::ProgressBarsPage::new(store)),
            Self::TopDrawer => Box::new(drawer::DrawerScreen::new(t, screen, store)),
            Self::KeyboardLayouts => page!(interface::KeyboardLayoutsPage::new(store)),
            Self::Text => Box::new(text::TextScreen::new(t, screen, env.clone())),
            Self::PageLayout => Box::new(page_layout::PageLayoutScreen::new(t, screen, store)),
            Self::Pages => page!(reading::PagesPage::new(store)),
            Self::TapZones => page!(reading::TapZonesPage::new(screen, store)),
            Self::Highlights => page!(reading::HighlightsPage::new(store)),
            Self::TextFiles => page!(text_files::TextFilesPage::new(t, screen, store)),
            Self::Interface => page!(interface::InterfacePage::new(env.clone())),
            Self::InterfaceFont => Box::new(interface::InterfaceFontScreen::new(t, screen, env.clone())),
            Self::ProgressSync => page!(progress_sync::ProgressSyncPage::new(env.clone())),
            Self::SyncServer => page!(progress_sync::SyncServerPage::new(screen, env.clone())),
            Self::ProgressSyncOptions => page!(progress_sync::SyncOptionsPage::new(store)),
            Self::Refresh => page!(refresh::RefreshPage::new(store)),
            Self::Catalogs => page!(catalogs::CatalogsPage::new(env.clone())),
            Self::CatalogFolder | Self::CalibreFolder => {
                Box::new(catalogs::CatalogFolderScreen::new(self, t, screen, store, env.library.clone()))
            }
            Self::Calibre => page!(calibre::CalibrePage::new(screen, env.clone())),
        }
    }

    /// The page's rows as it would show them now, for search. Builds the
    /// page without opening it; the Library folders and Top Drawer pages
    /// are lists, not settings, and have none.
    fn sections(self, t: &Theme, screen: Rect, env: &Env) -> Vec<Section> {
        let store = env.store.clone();
        match self {
            Self::About => about::AboutPage::new(env.clone()).sections(),
            Self::Reading => reading::ReadingPage::new(env.clone()).sections(),
            Self::Display => display::DisplayPage::new(env.clone()).sections(),
            Self::Library => library::LibraryPage::new(env.clone()).sections(),
            Self::Lookup => lookup::LookupPage::new(env.clone()).sections(),
            Self::Wifi => wifi::WifiPage::new(env.clone()).indexed().sections(),
            Self::Updates => updates::UpdatesPage::new(env.clone()).sections(),
            Self::Help => help::HelpPage::new(env.clone()).sections(),
            Self::Advanced => advanced::AdvancedPage::new(store).sections(),
            Self::DarkMode => dark_mode::DarkModePage::new(store).sections(),
            Self::SleepScreen => sleep::SleepPage::new(env.clone()).sections(),
            Self::SleepOptions => sleep::SleepOptionsPage::new(env.clone()).sections(),
            Self::Translate => translate::TranslatePage::new(t, screen, store, env.waker.clone()).sections(),
            Self::Home => library::HomePage::new(env.clone()).sections(),
            Self::HomeCard => home_card::HomeCardPage::new(env.clone()).sections(),
            Self::Covers => library::CoversPage::new(store).sections(),
            Self::ProgressBars => library::ProgressBarsPage::new(store).sections(),
            Self::KeyboardLayouts => interface::KeyboardLayoutsPage::new(store).sections(),
            Self::Pages => reading::PagesPage::new(store).sections(),
            Self::TapZones => reading::TapZonesPage::new(screen, store).sections(),
            Self::Highlights => reading::HighlightsPage::new(store).sections(),
            Self::TextFiles => text_files::TextFilesPage::new(t, screen, store).sections(),
            Self::Interface => interface::InterfacePage::new(env.clone()).sections(),
            Self::ProgressSync => progress_sync::ProgressSyncPage::new(env.clone()).sections(),
            Self::SyncServer => progress_sync::SyncServerPage::new(screen, env.clone()).sections(),
            Self::ProgressSyncOptions => progress_sync::SyncOptionsPage::new(store).sections(),
            Self::Refresh => refresh::RefreshPage::new(store).sections(),
            Self::Catalogs => catalogs::CatalogsPage::new(env.clone()).sections(),
            Self::Calibre => calibre::CalibrePage::new(screen, env.clone()).sections(),
            Self::LibraryFolders
            | Self::CatalogFolder
            | Self::CalibreFolder
            | Self::TopDrawer
            | Self::Text
            | Self::PageLayout
            | Self::InterfaceFont
            | Self::SleepPicture
            | Self::Language => Vec::new(),
        }
    }
}

/// What every settings screen may need to open the next one.
#[derive(Clone)]
pub struct Env {
    pub store: Store,
    /// For the workers of the screens it opens (dictionaries, Wi-Fi
    /// transfer, the update check).
    pub waker: Waker,
    /// Shared Wi-Fi / Bluetooth / SSH worker owned by the app (shared with
    /// the Top Drawer).
    pub net: std::sync::Arc<crate::screens::top_drawer::DrawerWorker>,
    /// The book open under Settings, which the KOReader import leaves out
    /// and setup is told about.
    pub open_book: Option<String>,
    /// Books' library index snapshot, shared as-is: *Save books to* reads
    /// it instead of the saved index, so opening Settings never reads
    /// `library.json` or waits on the library worker. `None` where no
    /// Books is under Settings (the simulator's settings stack, tests):
    /// the choice page then offers the library folders alone.
    pub library: Option<std::sync::Arc<crate::library::LibraryIndex>>,
}

/// One settings screen on the app stack, as `RelayoutState` remembers it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SettingsScreen {
    List,
    Page(PageId),
    /// One catalogue's editor, by the catalogue's id: the editor is a
    /// screen of its own (a `PageId` cannot carry the id).
    Catalog(String),
    /// The preset picker for one catalogue, by its id.
    CatalogPreset(String),
    /// Search, with what was typed.
    Search(String),
}

/// The list of categories, where Settings opens.
pub fn open_list(t: &Theme, screen: Rect, env: &Env) -> Box<dyn Screen> {
    Box::new(list::SettingsList::new(t, screen, env.clone()))
}

/// The settings screens as they were before the screen turned.
pub fn rebuild(stack: &[SettingsScreen], t: &Theme, screen: Rect, env: &Env) -> Vec<Box<dyn Screen>> {
    stack
        .iter()
        .map(|shown| match shown {
            SettingsScreen::List => open_list(t, screen, env),
            SettingsScreen::Page(id) => id.open(t, screen, env),
            SettingsScreen::Catalog(id) => Box::new(catalogs::CatalogPage::screen(t, screen, env.clone(), id.clone())),
            SettingsScreen::CatalogPreset(id) => {
                Box::new(catalogs::CatalogPresetScreen::new(t, screen, env.clone(), id.clone()))
            }
            SettingsScreen::Search(query) => Box::new(search::SettingsSearch::new(t, screen, env.clone(), query)),
        })
        .collect()
}

/// The simulator's `--screen settings` (the list), `settings/<page>` (the
/// page over the list and its parent pages), `settings/search` (search
/// over the list, with the keyboard up), or the id-keyed catalogue
/// editor (`settings/catalogue`, its first catalogue) and preset picker
/// (`settings/catalog-preset`) over the list; None for another name.
pub fn simulator_stack(name: &str) -> Option<Vec<SettingsScreen>> {
    let mut stack = vec![SettingsScreen::List];
    match name.strip_prefix("settings") {
        Some("") => {}
        Some("/search") => stack.push(SettingsScreen::Search(String::new())),
        Some("/catalogue") => stack.push(SettingsScreen::Catalog(String::new())),
        Some("/catalog-preset") => stack.push(SettingsScreen::CatalogPreset(String::new())),
        Some(slug) => {
            let slug = slug.strip_prefix('/')?;
            let id = PageId::ALL.into_iter().find(|id| id.slug() == slug)?;
            stack.extend(id.path().into_iter().map(SettingsScreen::Page));
        }
        None => return None,
    }
    Some(stack)
}

/// The names `simulator_stack` knows, for its error.
pub fn simulator_names() -> String {
    let pages: Vec<_> = PageId::ALL.iter().map(|id| id.slug()).collect();
    format!("settings, settings/{{{},search,catalogue,catalog-preset}}", pages.join(","))
}

/// Saves a change to the settings. A failure is logged and shown in a
/// toast; the next draw shows the stored value again.
fn save(store: &Store, cx: &mut EventCx, what_key: &str, change: impl FnOnce(&mut Settings)) -> bool {
    match store.update_settings(change) {
        Ok(_) => true,
        Err(e) => {
            log::error!("saving {what_key}: {e:#}");
            let msg = cx.l10n.fmt("settings-save-failed", &[("what", cx.l10n.t(what_key).into())]);
            cx.toast(msg, None);
            false
        }
    }
}

/// Deferred settings save for screens with repeating steppers: holds an edit
/// while a stepper repeats and flushes it once on lift, sleep, pop or quit,
/// while tracking `Store::settings_saves` so external saves can be noticed
/// without clobbering an in-progress hold.
pub(super) struct PendingSave<T = ()> {
    pending: Option<T>,
    seen: u64,
}

impl<T> PendingSave<T> {
    pub(super) fn new(store: &Store) -> Self {
        Self { pending: None, seen: store.settings_saves() }
    }

    pub(super) fn is_pending(&self) -> bool {
        self.pending.is_some()
    }

    pub(super) fn pending(&self) -> Option<&T> {
        self.pending.as_ref()
    }

    pub(super) fn mark(&mut self, value: T) {
        self.pending = Some(value);
    }

    /// True if settings were saved elsewhere while nothing is pending here.
    pub(super) fn changed_elsewhere(&mut self, store: &Store) -> bool {
        if self.pending.is_some() {
            return false;
        }
        let saves = store.settings_saves();
        if saves == self.seen {
            return false;
        }
        self.seen = saves;
        true
    }

    /// Saves immediately (not deferred), clearing any pending state.
    pub(super) fn save_now(
        &mut self,
        store: &Store,
        cx: &mut EventCx,
        what_key: &str,
        change: impl FnOnce(&mut Settings),
    ) -> bool {
        let ok = save(store, cx, what_key, change);
        self.pending = None;
        self.seen = store.settings_saves();
        ok
    }

    /// Flushes a pending save with toast on error. Returns `true` if nothing
    /// was pending or the save succeeded; `false` if the save failed.
    pub(super) fn flush(
        &mut self,
        store: &Store,
        cx: &mut EventCx,
        what_key: &str,
        change: impl FnOnce(T, &mut Settings),
    ) -> bool {
        let Some(value) = self.pending.take() else { return true };
        let ok = save(store, cx, what_key, |s| change(value, s));
        self.seen = store.settings_saves();
        ok
    }

    /// Flushes a pending save on sleep, logging any error.
    pub(super) fn flush_on_sleep(&mut self, store: &Store, label: &str, change: impl FnOnce(T, &mut Settings)) {
        let Some(value) = self.pending.take() else { return };
        if let Err(e) = store.update_settings(|s| change(value, s)) {
            log::warn!("saving {label}: {e:#}");
        }
        self.seen = store.settings_saves();
    }

    /// Flushes a pending save on quit, returning any error.
    pub(super) fn flush_on_quit(&mut self, store: &Store, change: impl FnOnce(T, &mut Settings)) -> anyhow::Result<()> {
        let Some(value) = self.pending.take() else { return Ok(()) };
        let res = store.update_settings(|s| change(value, s));
        self.seen = store.settings_saves();
        res.map(|_| ())
    }
}

/// When a label saying how long ago `at` was (Unix seconds, as is `now`)
/// can next change: at the next whole minute since `at`. A page showing
/// one ticks then, as its rows are built again only after a call into it.
fn relabel_due(at: u64, now: u64) -> std::time::Instant {
    std::time::Instant::now() + std::time::Duration::from_secs(60 - now.saturating_sub(at) % 60)
}

/// `parts` that are there, as one line: "Standard tap zones · bookmark
/// corner", starting with a capital.
fn join(parts: &[Option<String>]) -> String {
    let line = parts.iter().flatten().map(String::as_str).collect::<Vec<_>>().join(" · ");
    let mut chars = line.chars();
    chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

/// The problem report sheet and the panels for typing a DeepL key and the
/// text files' minimum size, for
/// `screens/fit_tests.rs`. Pages have their own sweep
/// (`every_page_fits_every_screen`).
#[cfg(test)]
pub(super) fn fit_samples(
    t: &Theme,
    screen: Rect,
    text: &mut crate::gfx::TextRenderer,
    l10n: L10n,
) -> Vec<crate::ui::fit::Parts> {
    let mut samples = report::fit_samples(t, screen, text, l10n);
    samples.extend(translate::fit_samples(t, screen, text, l10n));
    samples.extend(text_files::fit_samples(t, screen, text, l10n));
    samples.extend(progress_sync::fit_samples(t, screen, text, l10n));
    samples
}

#[cfg(test)]
mod tests;

/// Where the Dark mode page shows its switch, for tests outside Settings.
#[cfg(test)]
pub(crate) fn dark_mode_switch(t: &Theme, screen: Rect, store: Store) -> Rect {
    let mut page = SettingsPage::new(t, screen, store.clone(), dark_mode::DarkModePage::new(store));
    screen::tests::draw(&mut page, t, screen);
    page.control("dark_mode")
}
