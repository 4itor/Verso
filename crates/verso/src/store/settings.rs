//! `settings.json`: the user's settings, their defaults and the fixes
//! applied when an older or hand-edited file is read.
use super::{DarkPictures, DarkRefresh, Orientation, TapZones, TranslateProvider, read_to_edit};
use crate::document::{FontHinting, TextShaping, Typography};
use crate::library::format::TextFiles;
use crate::page_layout::{BarItem, PageLayout, PageNumbers};
use crate::screens::top_drawer::Tile;
use crate::ui::widgets::{KeyboardLayout, fix_keyboard_layouts};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub typography: Typography,
    /// Margins and the reader's top and bottom bars.
    pub page_layout: PageLayout,
    /// PDFs and comics use only the bars and progress strip. Older files shared them with books.
    #[serde(alias = "comic_layout")]
    pub fixed_layout: Option<PageLayout>,
    /// Which page numbering the reader uses outside the page bars. Missing in
    /// a saved file reads as `None`, which `normalize` migrates from the bars;
    /// read through `Settings::page_numbers()`.
    #[serde(default)]
    pub page_numbers: Option<PageNumbers>,
    /// Characters per generated page in a book without publisher page
    /// numbers. Missing in a saved file reads as `None`, which
    /// `Settings::page_chars()` reads as the default; read through it.
    #[serde(default)]
    pub page_chars: Option<u32>,
    /// The old progress-footer toggle, read once to migrate into
    /// `page_layout` and never written again.
    #[serde(rename = "footer", skip_serializing)]
    pub legacy_footer: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub library_folder: Option<PathBuf>, // Legacy single-folder setting.
    pub library_folders: Option<Vec<PathBuf>>,
    /// Where downloaded catalogue books go, inside a library folder;
    /// `None` is the root with the most books. Omitted from reports
    /// (`report.sh`'s denylist), like the folders themselves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub catalog_folder: Option<PathBuf>,
    /// Page turns between full flashes that clear ghosting; 0 never flashes
    /// periodically (chapter starts and pictures still do).
    pub page_flash: u32,
    /// Screen changes outside the reader (a screen opened or closed, a page
    /// of a list) between full flashes; 0 never flashes. Settings → Display
    /// → Full refresh, with `page_flash`.
    pub screen_flash: u32,
    pub tap_zones: TapZones,
    /// A tap in the top-right corner of a page toggles its bookmark.
    /// Settings → Reading.
    pub bookmark_corner: bool,
    /// Long-pressing a side margin places the reading mark.
    /// Settings → Reading → Tap zones.
    pub reading_mark: bool,
    /// Flip page-turn taps, swipes and wipe animation for RTL books.
    /// Settings → Reading → Tap zones.
    pub rtl_page_turns: bool,
    /// The device's page-turn buttons the other way round; remotes have their
    /// own mapping. Settings → Reading, on devices with buttons.
    pub swap_page_buttons: bool,
    /// A double-tap on the frame turns to the next page, on devices that
    /// report one (`Store::has_frame_tap`). Settings → Reading. Off by
    /// default: a bump shouldn't turn pages until asked for.
    pub double_tap_turn: bool,
    /// The way the screen is turned when auto-rotate is off; auto turns
    /// don't change it.
    pub orientation: Orientation,
    /// Follow the motion sensor (`Platform::set_auto_rotate`), on all four
    /// sides or keeping portrait or landscape. Settings → Display and the
    /// drawer's rotation panel, on devices with the sensor; ignored
    /// elsewhere. Switching it off saves the current orientation. Older
    /// files hold `true` or `false`.
    #[serde(deserialize_with = "read_auto_rotate")]
    pub auto_rotate: AutoRotate,
    /// Page turns swipe across the screen (`EventCx::swipe`). Settings →
    /// Display, on Kindles whose display can (`Store::has_page_animation`);
    /// ignored elsewhere.
    pub page_animation: bool,
    /// Developer options in Settings (tap the version five times).
    pub developer: bool,
    /// The name the device is found by on Wi-Fi while SSH runs, without
    /// `.local`. Changes only when another device already has it.
    pub hostname: String,
    /// Settings → Advanced. Applies from the next book open.
    pub text_shaping: TextShaping,
    /// Settings → Display. Redraws the open book; no new layout.
    pub font_hinting: FontHinting,
    /// Settings → Advanced. Applies from the next book open.
    pub hanging_punctuation: bool,
    /// Check for updates when Verso starts or the Kindle wakes (at most every
    /// `CHECK_EVERY`, never turning Wi-Fi on). Settings → Updates & downloads.
    pub check_updates: bool,
    /// How folder tiles in Collections look. Older files read as Covers.
    pub folder_preview: FolderPreview,
    /// The order of books in the library and search.
    pub library_sort: crate::library::sort::Sort,
    /// Series numbers on library covers. Settings → Library.
    pub series_badges: bool,
    /// A format tag (PDF, CBZ…) on books in Library and Search; EPUB has
    /// none. Settings → Library → Covers.
    pub format_tags: bool,
    /// Stretch book covers to fill their 2:3 frame without margins.
    /// Settings → Library.
    pub stretch_covers: bool,
    /// Library and Search items as cover tiles or rows of text, chosen in
    /// the sort menu.
    pub library_view: LibraryView,
    /// How the progress bars under library books look. Settings → Library →
    /// Progress bars, like the one below.
    pub library_progress_style: ProgressStyle,
    /// Each bar as long as its book (`Metadata::length`), not the full width.
    pub library_progress_by_length: bool,
    /// Show the Recent books (or Start reading) grid on Home. Settings → Library → Home.
    pub home_recent_books: bool,
    /// What Continue reading's card on Home shows: the item under the
    /// author and the two rows above the progress bar.
    /// Settings → Library → Home.
    pub home_card: crate::home_card::HomeCard,
    /// List `.txt` files as books. Settings → Library → Text files, like the one below.
    pub text_files: bool,
    /// The smallest `.txt` listed, in KB; 0 lists every size, at most
    /// `TextFiles::MAX_MIN_KB`.
    pub text_files_min_kb: u32,
    /// List the device store's DRM-free books (Kobo's `.kobo/kepub`) where
    /// there is a store. Settings → Library.
    pub show_store_books: bool,
    /// Show the Reading stats card on Home. Settings → Library → Home.
    pub home_reading_stats: bool,
    /// Untested Kindle models whose notice was dismissed
    /// (`DeviceModel::key`), so it shows once per model.
    pub untested_seen: Vec<String>,
    /// When a book opens, offer KOReader's newer position. Settings → Reading.
    pub koreader_progress: bool,
    /// Leave marked non-linear notes out of progress for books without their
    /// own choice. Settings → Reading.
    pub hide_notes: bool,
    /// Page turns from the main text jump over hidden sections (left out of
    /// progress). Settings → Reading.
    pub skip_hidden: bool,
    /// The lookup card's size in portrait as ⤢ last left it: it opens
    /// expanded until collapsed.
    pub dictionary_expanded: bool,
    /// The compact lookup card stays at the bottom (the right in landscape)
    /// rather than moving away from the word. Dictionaries → Lookup card.
    pub dictionary_at_bottom: bool,
    /// The lookup card's text size in points; None follows the book's
    /// (`Typography::companion_pt`).
    pub dictionary_size_pt: Option<i32>,
    /// The language Translate translates into, in every book; unset until
    /// the reader chooses one, and nothing is translated before.
    pub translate_language: Option<String>,
    /// The light's levels where the hardware can't report them (Kobo,
    /// `Store::keeps_light`), saved when the Top Drawer closes; unset until
    /// the light is first changed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub light: Option<KeptLight>,
    /// The levels a tap on the Top Drawer's Light or Warmth label turns the
    /// light back on to: the last nonzero levels, saved when the drawer
    /// closes; unset until it first closes with the light on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub light_on: Option<KeptLight>,
    /// Follow the ambient light sensor (`Platform::set_auto_brightness`),
    /// on Kindles that have one; the Top Drawer's Auto button in the Light
    /// row switches it. Off by default; older files read as off, and an
    /// older Verso drops the key. A Light slider drag turns it off.
    pub auto_brightness: bool,
    /// Translation service: Google Translate (default) or DeepL.
    pub translate_provider: TranslateProvider,
    /// Optional DeepL API key (Free keys end with `:fx`). Omitted/redacted from
    /// problem reports (`report.sh`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deepl_api_key: Option<String>,
    /// Reading-position sync with a server; Off until set up. Settings →
    /// Reading → Progress sync. Read field by field (`sync::Config`).
    pub progress_sync: crate::sync::Config,
    /// Calibre's wireless device connection: its address, password and
    /// where books go (`calibre::Config`). Problem reports redact it.
    pub calibre: crate::calibre::Config,
    /// First-time setup was finished or skipped; until then it shows over
    /// Home on every launch (`screens/setup.rs`).
    pub setup_done: bool,
    /// Light text on black across the whole app. Toggled from the Top Drawer.
    pub dark_mode: bool,
    /// Page turns between full flashes in dark mode; `None` uses
    /// `page_flash`. Settings → Display → Interface → Dark mode, like the rest below.
    pub dark_page_flash: Option<u32>,
    /// Chapter starts flash in dark mode too.
    pub dark_chapter_flash: bool,
    /// How dark image pages and cover grids refresh.
    pub dark_pictures: DarkPictures,
    /// Dark page turns and menus redraw every pixel in the area (eclipse
    /// waveforms only). No row of its own: only the presets set it.
    pub dark_full_updates: bool,
    /// Automatic Wi-Fi: off until something needs it (`wifi::Keeper`).
    /// On for existing users too.
    pub wifi_auto: bool,
    /// Whether Wi-Fi transfer asks for the 4-digit code: anyone on the
    /// same Wi-Fi can open the web app without it. On by default, in
    /// existing files too. Settings → Wi-Fi & transfer.
    #[serde(default = "default_true")]
    pub transfer_code: bool,
    /// What the sleep screen shows. Settings → Display → Sleep screen, like
    /// the two below. The removed `sleep_screen` key is ignored.
    pub sleep_show: SleepShow,
    /// Which sleep picture comes next.
    pub sleep_order: SleepOrder,
    /// The sleep picture `Selected` always shows, by file name; unset
    /// until one is picked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sleep_picture: Option<String>,
    /// How sleep pictures meet the screen's shape.
    pub sleep_fit: SleepFit,
    /// How the sleep screen's book cover meets the screen's shape: Fit by
    /// default, unlike pictures, so covers look as they did before it.
    pub sleep_cover_fit: SleepFit,
    /// What shows through a sleep picture's see-through pixels.
    pub sleep_background: SleepBackground,
    /// What shows around and through a sleep cover. Baked into the cover,
    /// so White and Black only; a saved Transparent reads as Black.
    pub sleep_cover_background: SleepBackground,
    /// The Top Drawer's tiles in drawer order, Settings last. A file without
    /// the key keeps the set from before tiles could be chosen (SSH
    /// included); new installs get `DRAWER_TILES`. Read forgivingly
    /// (`read_drawer_tiles`).
    #[serde(default = "legacy_drawer_tiles", deserialize_with = "read_drawer_tiles")]
    pub drawer_tiles: Vec<Tile>,
    /// Minutes a day the reader means to read, for Reading Stats' goal bar
    /// and streaks; 0 is off, at most `MAX_DAILY_GOAL_MINS`. Set in Reading Stats
    /// in 15 minute steps; a value off that grid is kept.
    pub daily_reading_goal_mins: u32,
    /// Whether the daily goal counts minutes or pages (`daily_reading_goal_mins`
    /// or `daily_reading_goal_pages`); the other kind's value is kept.
    pub daily_goal_kind: GoalKind,
    /// Pages a day the reader means to read when the goal counts pages;
    /// 0 is off, at most `MAX_DAILY_GOAL_PAGES`.
    pub daily_reading_goal_pages: u32,
    /// Group a day's sessions by book in Reading Stats' Calendar tab.
    pub stats_group_by_book: bool,
    pub prelayout: PrelayoutMode,
    /// Ask before exiting (about a running SSH server when there is one);
    /// off, exits never ask and SSH keeps running. Settings → Advanced.
    pub confirm_exit: bool,
    /// The launcher stops Amazon's Kindle Store service (`stored`) while
    /// Verso runs; on by default. Read by `verso.sh` from this file when Verso
    /// has started, so it applies from the next launch; keep the key's name
    /// (the launcher treats anything but an explicit `false` as on). Settings →
    /// Advanced, on Kindles.
    pub stop_kindle_store: bool,
    /// The on-screen keyboard's layouts, which Globe cycles; English alone
    /// for everyone until chosen. Settings → Display → Interface → Keyboard layouts.
    /// Read forgivingly (`read_keyboard_layouts`).
    #[serde(deserialize_with = "read_keyboard_layouts")]
    pub keyboard_layouts: Vec<KeyboardLayout>,
    /// What Highlight saves with: picking in a highlight's details or in the
    /// style picker (a long-press on Highlight) changes it, and so does
    /// Settings → Reading → Highlights.
    pub highlight: crate::annotations::Mark,
    /// The font that replaces Inter in the interface; `None` is Inter.
    /// Settings → Display → Interface → Interface font.
    pub ui_font: Option<UiFont>,
    /// Interface language code (`"en"`, `"ru"`, ...), matching a `.ftl` file in `locales/`.
    /// Settings → Display → Interface → Language.
    #[serde(default = "default_language")]
    pub language: String,
}

fn default_language() -> String {
    crate::i18n::DEFAULT_CODE.to_owned()
}

fn default_true() -> bool {
    true
}

/// [`Settings::light`]: the platform's `Frontlight`, in its own scale.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeptLight {
    pub brightness: u8,
    /// `None` without warm LEDs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub warmth: Option<u8>,
}

/// An interface font: its family name and file, from `FontFace`. The file
/// is kept because the first frame is drawn before the book worker has
/// listed the fonts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UiFont {
    pub name: String,
    pub file: PathBuf,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            typography: Typography::default(),
            page_layout: PageLayout::default(),
            fixed_layout: None,
            page_numbers: Some(PageNumbers::Screen),
            page_chars: None,
            legacy_footer: None,
            library_folder: None,
            library_folders: None,
            catalog_folder: None,
            page_flash: DEFAULT_PAGE_FLASH,
            screen_flash: 0,
            tap_zones: TapZones::Standard,
            bookmark_corner: true,
            reading_mark: true,
            rtl_page_turns: true,
            swap_page_buttons: false,
            double_tap_turn: false,
            orientation: Orientation::Portrait,
            auto_rotate: AutoRotate::Off,
            page_animation: false,
            developer: false,
            hostname: verso_mdns::DEFAULT_LABEL.to_owned(),
            text_shaping: TextShaping::default(),
            font_hinting: FontHinting::default(),
            hanging_punctuation: true,
            check_updates: true,
            folder_preview: FolderPreview::default(),
            library_sort: Default::default(),
            series_badges: true,
            format_tags: true,
            stretch_covers: false,
            library_view: LibraryView::default(),
            library_progress_style: ProgressStyle::default(),
            library_progress_by_length: false,
            home_recent_books: true,
            home_card: crate::home_card::HomeCard::default(),
            text_files: true,
            text_files_min_kb: TextFiles::DEFAULT_MIN_KB,
            show_store_books: true,
            home_reading_stats: true,
            untested_seen: Vec::new(),
            koreader_progress: true,
            hide_notes: false,
            skip_hidden: false,
            dictionary_expanded: true,
            dictionary_at_bottom: true,
            dictionary_size_pt: None,
            translate_language: None,
            light: None,
            light_on: None,
            auto_brightness: false,
            translate_provider: TranslateProvider::default(),
            deepl_api_key: None,
            progress_sync: Default::default(),
            calibre: Default::default(),
            setup_done: false,
            dark_mode: false,
            dark_page_flash: None,
            dark_chapter_flash: false,
            dark_pictures: DarkPictures::default(),
            dark_full_updates: false,
            wifi_auto: true,
            transfer_code: true,
            sleep_show: SleepShow::default(),
            sleep_order: SleepOrder::default(),
            sleep_picture: None,
            sleep_fit: SleepFit::default(),
            sleep_cover_fit: SleepFit::Fit,
            sleep_background: SleepBackground::default(),
            sleep_cover_background: SleepBackground::Black,
            drawer_tiles: DRAWER_TILES.to_vec(),
            daily_reading_goal_mins: 0,
            daily_goal_kind: GoalKind::default(),
            daily_reading_goal_pages: 0,
            stats_group_by_book: false,
            prelayout: PrelayoutMode::default(),
            confirm_exit: false,
            stop_kindle_store: true,
            keyboard_layouts: vec![KeyboardLayout::En],
            highlight: Default::default(),
            ui_font: None,
            language: default_language(),
        }
    }
}
impl Settings {
    pub fn layout_for(&self, path: &Path) -> &PageLayout {
        use crate::library::format::BookFormat;
        if matches!(BookFormat::from_path(path), Some(BookFormat::Pdf | BookFormat::Comic)) {
            self.fixed_layout.as_ref().unwrap_or(&self.page_layout)
        } else {
            &self.page_layout
        }
    }

    /// Default generated-page size in characters, about a paperback page.
    pub const PAGE_CHARS_DEFAULT: u32 = 1_800;
    pub const PAGE_CHARS_MIN: u32 = 500;
    pub const PAGE_CHARS_MAX: u32 = 5_000;
    pub const PAGE_CHARS_STEP: u32 = 100;
    /// Shows the interface in `code` and adds that language's keyboard
    /// layout when Verso has one. Never removes a layout.
    pub fn set_language(&mut self, code: &str) {
        self.language = code.to_owned();
        if let Some(layout) = KeyboardLayout::for_language(code) {
            self.keyboard_layouts = fix_keyboard_layouts(self.keyboard_layouts.iter().copied().chain([layout]));
        }
    }
    /// Which page numbering the reader uses outside the page bars.
    pub fn page_numbers(&self) -> PageNumbers {
        self.page_numbers.unwrap_or(PageNumbers::Screen)
    }
    /// Characters per generated page in a book without publisher page
    /// numbers, clamped to [`Settings::PAGE_CHARS_MIN`]..=[`Settings::PAGE_CHARS_MAX`].
    pub fn page_chars(&self) -> u32 {
        self.page_chars
            .map_or(Settings::PAGE_CHARS_DEFAULT, |c| c.clamp(Settings::PAGE_CHARS_MIN, Settings::PAGE_CHARS_MAX))
    }
    /// Which `.txt` files the library lists.
    pub fn text_files(&self) -> TextFiles {
        TextFiles { show: self.text_files, min_kb: self.text_files_min_kb }
    }
    /// What Home's Library counts for `roots` depend on besides the index:
    /// store books count only where the device has a store.
    pub fn library_scope(&self, roots: &[std::path::PathBuf]) -> crate::library::home::LibraryScope {
        let store_books = self.show_store_books && crate::platform::storage::store_books().is_some();
        crate::library::home::LibraryScope::new(roots, self.text_files(), store_books)
    }
    /// The dark-mode waveform settings the platform needs.
    pub fn dark_refresh(&self) -> DarkRefresh {
        DarkRefresh { full_updates: self.dark_full_updates, pictures: self.dark_pictures }
    }
    /// Moves old fields into their replacements and clamps out-of-range values.
    /// The lookup card's own text sizes, in points.
    pub const DICTIONARY_SIZE: crate::document::Steps = crate::document::Steps::new(7, 32, 1);

    pub fn normalize(&mut self) {
        self.page_layout.migrate(self.legacy_footer.take(), self.typography.legacy_margins.take());
        self.page_layout.normalize();
        // Snapshot once, before the next edit to either layout.
        let fixed = self.fixed_layout.get_or_insert_with(|| self.page_layout.clone());
        fixed.migrate(None, None);
        fixed.normalize();
        if self.page_numbers.is_none() {
            let shows = |item| self.page_layout.shows(item);
            self.page_numbers = Some(if shows(BarItem::BookPage) && !shows(BarItem::PageTotal) {
                PageNumbers::Book
            } else {
                PageNumbers::Screen
            });
        }
        if let Some(chars) = self.page_chars {
            self.page_chars = Some(chars.clamp(Self::PAGE_CHARS_MIN, Self::PAGE_CHARS_MAX));
        }
        self.typography.normalize();
        self.dictionary_size_pt = self.dictionary_size_pt.map(|pt| Self::DICTIONARY_SIZE.clamp(pt));
        if !FolderPreview::OFFERED.contains(&self.folder_preview) {
            self.folder_preview = FolderPreview::default();
        }
        self.deepl_api_key =
            self.deepl_api_key.as_deref().and_then(|key| crate::online::translate::parse_deepl_key(key).ok().flatten());
        if self.text_files_min_kb > TextFiles::MAX_MIN_KB {
            self.text_files_min_kb = TextFiles::DEFAULT_MIN_KB;
        }
        self.daily_reading_goal_mins = self.daily_reading_goal_mins.min(MAX_DAILY_GOAL_MINS);
        self.daily_reading_goal_pages = self.daily_reading_goal_pages.min(MAX_DAILY_GOAL_PAGES);
        // Covers bake their bars, so Transparent has no meaning for them;
        // today's black is the graceful reading of a hand-edited file.
        if self.sleep_cover_background == SleepBackground::Transparent {
            self.sleep_cover_background = SleepBackground::Black;
        }
        self.language = crate::i18n::normalize_code(&self.language).to_owned();
    }

    /// Whether a saved font is the old Atkinson Hyperlegible, which the
    /// sans-serif pack had before Atkinson Hyperlegible Next.
    pub(super) fn uses_old_atkinson(&self) -> bool {
        self.typography.font == OLD_ATKINSON || self.ui_font.as_ref().is_some_and(|f| f.name == OLD_ATKINSON)
    }
    /// Moves saved choices of the old Atkinson Hyperlegible to Next, once
    /// `dirs` (the font folders) have Next and no longer the old one: a
    /// reader's own copy of the old one, or a pack not updated yet, keeps it.
    pub(super) fn replace_old_atkinson(&mut self, dirs: &[PathBuf]) {
        let mut next = None;
        for path in dirs.iter().filter_map(|d| std::fs::read_dir(d).ok()).flatten().flatten().map(|e| e.path()) {
            let name = path.file_name().unwrap_or_default().to_string_lossy().to_ascii_lowercase();
            if !name.contains("atkinson") || !(name.ends_with(".ttf") || name.ends_with(".otf")) {
                continue;
            }
            if name == "atkinsonhyperlegiblenext-regular.ttf" {
                next.get_or_insert(path);
            } else if !name.contains("next") && !name.contains("mono") {
                return;
            }
        }
        let Some(file) = next else { return };
        if self.typography.font == OLD_ATKINSON {
            self.typography.font = NEXT_ATKINSON.into();
        }
        if let Some(font) = self.ui_font.as_mut().filter(|f| f.name == OLD_ATKINSON) {
            *font = UiFont { name: NEXT_ATKINSON.into(), file };
        }
    }
}
const OLD_ATKINSON: &str = "Atkinson Hyperlegible";
const NEXT_ATKINSON: &str = "Atkinson Hyperlegible Next";

/// The longest daily reading goal, in minutes: 8 hours. A longer saved one
/// reads as this.
pub const MAX_DAILY_GOAL_MINS: u32 = 8 * 60;
/// The longest daily reading goal, in pages. A longer saved one reads as this.
pub const MAX_DAILY_GOAL_PAGES: u32 = 1000;

/// When to prepare likely next books while Home or Library is idle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrelayoutMode {
    #[default]
    Automatic,
    ChargingOnly,
    Off,
}

/// Whether the daily reading goal counts time or pages.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GoalKind {
    #[default]
    Time,
    Pages,
}
pub const DEFAULT_PAGE_FLASH: u32 = 0;
/// The Top Drawer's tiles on a new install.
pub const DRAWER_TILES: [Tile; 7] =
    [Tile::Wifi, Tile::Bluetooth, Tile::DarkMode, Tile::Orientation, Tile::Refresh, Tile::Transfer, Tile::Settings];
/// The tiles before they could be chosen, kept for settings files without
/// the key.
pub const LEGACY_DRAWER_TILES: [Tile; 8] = [
    Tile::Wifi,
    Tile::Bluetooth,
    Tile::Ssh,
    Tile::DarkMode,
    Tile::Orientation,
    Tile::Refresh,
    Tile::Transfer,
    Tile::Settings,
];
/// Three rows upright, two in landscape (`top_drawer::layout`). The tiles
/// only some devices show don't count (`fix_drawer_tiles`), so a saved list
/// can hold more.
pub const MAX_DRAWER_TILES: usize = 12;
fn legacy_drawer_tiles() -> Vec<Tile> {
    LEGACY_DRAWER_TILES.to_vec()
}
/// Skips names this build doesn't know (a newer build's tile, after a
/// rollback) rather than failing; anything but a list reads as missing.
fn read_drawer_tiles<'de, D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Vec<Tile>, D::Error> {
    let value = serde_json::Value::deserialize(d)?;
    let Some(names) = value.as_array() else { return Ok(legacy_drawer_tiles()) };
    Ok(fix_drawer_tiles(names.iter().filter_map(|name| Tile::deserialize(name).ok())))
}
/// Drops repeats, puts Settings last (adding it when missing) and keeps at
/// most `MAX_DRAWER_TILES`, Settings included and the tiles not always
/// shown (`TileSupport`) not counted.
pub fn fix_drawer_tiles(tiles: impl IntoIterator<Item = Tile>) -> Vec<Tile> {
    let mut fixed = Vec::new();
    let mut counted = 1;
    for tile in tiles {
        if tile == Tile::Settings || fixed.contains(&tile) {
            continue;
        }
        if !matches!(tile, Tile::Bluetooth | Tile::PageAnimation | Tile::SwapPageButtons | Tile::Sync) {
            if counted == MAX_DRAWER_TILES {
                continue;
            }
            counted += 1;
        }
        fixed.push(tile);
    }
    fixed.push(Tile::Settings);
    fixed
}
/// Skips codes this build doesn't know (a newer build's layout, after a
/// rollback) and repeats, in the keyboard's order; English when none is
/// left or the value isn't a list.
fn read_keyboard_layouts<'de, D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Vec<KeyboardLayout>, D::Error> {
    let value = serde_json::Value::deserialize(d)?;
    let codes = value.as_array().map(Vec::as_slice).unwrap_or_default();
    Ok(fix_keyboard_layouts(codes.iter().filter_map(|code| KeyboardLayout::deserialize(code).ok())))
}
/// Which turns auto-rotate follows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AutoRotate {
    #[default]
    Off,
    /// Only the 180° turns that keep the screen portrait, so lying on your
    /// side doesn't turn it to landscape.
    Portrait,
    /// Only the 180° turns that keep it landscape.
    Landscape,
    /// All four sides.
    All,
}

impl AutoRotate {
    /// In the order Settings and the drawer offer them.
    pub const ALL: [AutoRotate; 4] = [AutoRotate::Off, AutoRotate::Portrait, AutoRotate::Landscape, AutoRotate::All];

    pub fn is_on(self) -> bool {
        self != AutoRotate::Off
    }

    /// Whether it follows a turn to `o`.
    pub fn allows(self, o: Orientation) -> bool {
        match self {
            AutoRotate::Off => false,
            AutoRotate::Portrait => !o.is_landscape(),
            AutoRotate::Landscape => o.is_landscape(),
            AutoRotate::All => true,
        }
    }

    /// Where the screen goes when it's on: the way the device is held when
    /// that is allowed, else `current` when that is, else upright on the
    /// kept axis. Off keeps `current`.
    pub fn pick(self, held: Option<Orientation>, current: Orientation) -> Orientation {
        match self {
            AutoRotate::Off => current,
            _ => match held.filter(|&o| self.allows(o)) {
                Some(o) => o,
                None if self.allows(current) => current,
                None if self == AutoRotate::Landscape => Orientation::Landscape,
                None => Orientation::Portrait,
            },
        }
    }
}

/// Older files' `true` is All and `false` Off; an unknown value (a newer
/// build's, after a rollback) is Off.
fn read_auto_rotate<'de, D: serde::Deserializer<'de>>(d: D) -> std::result::Result<AutoRotate, D::Error> {
    let value = serde_json::Value::deserialize(d)?;
    Ok(match value {
        serde_json::Value::Bool(true) => AutoRotate::All,
        v => AutoRotate::deserialize(v).unwrap_or_default(),
    })
}

/// What the sleep screen shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SleepShow {
    /// The cover of the book being read or read last.
    #[default]
    BookCover,
    /// A picture from the sleep folder.
    Pictures,
    /// The open book's cover while reading, a picture otherwise.
    CoverWhileReading,
}
/// Which sleep picture comes next.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SleepOrder {
    #[default]
    Shuffle,
    /// By file name, in natural order.
    InOrder,
    /// Always the one picture `sleep_picture` names.
    Selected,
}
/// How a sleep picture meets the screen's shape.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SleepFit {
    /// Scaled to cover the screen and cropped centred.
    #[default]
    Fill,
    /// The whole picture, centred; the bars show the background.
    Fit,
}
/// What shows through a sleep picture's see-through pixels and Fit's bars.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SleepBackground {
    /// The screen as it was before sleep.
    #[default]
    Transparent,
    White,
    Black,
}
/// How Library and Search show books and folders. An unknown value (a newer
/// build's, after a rollback) reads as Tiles.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LibraryView {
    /// Covers and folder previews in a grid.
    #[default]
    Tiles,
    /// Rows of text: no covers to decode, and pages turn without a flash.
    List,
}
impl LibraryView {
    /// In the order the sort menu offers them.
    pub const ALL: [LibraryView; 2] = [LibraryView::Tiles, LibraryView::List];
}
/// How the progress bars under library books are drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProgressStyle {
    /// A gray track with the read part in ink.
    #[default]
    Solid,
    /// A row of small dots, the read ones larger.
    Dotted,
}
/// What a folder tile in Collections shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FolderPreview {
    /// A 2×2 grid of four covers. Disabled for now: it isn't in `OFFERED`,
    /// so Settings doesn't show it and a saved choice reads as the default.
    Covers,
    /// Three covers, each shifted behind the one in front.
    #[default]
    Stack,
    /// The cover of the book read most recently, under a folder tab.
    Latest,
    /// The folder icon and count.
    Icon,
}
impl FolderPreview {
    /// Every mode, including disabled ones, for tests.
    #[cfg(test)]
    pub const ALL: [FolderPreview; 4] =
        [FolderPreview::Covers, FolderPreview::Stack, FolderPreview::Latest, FolderPreview::Icon];
    /// The modes Settings offers, in its order. Covers is left out until its
    /// grid looks right on the panel; add it back
    /// here, with its label in Settings, to enable it again.
    pub const OFFERED: [FolderPreview; 3] = [FolderPreview::Stack, FolderPreview::Latest, FolderPreview::Icon];
    /// How many of a folder's preview books the tile shows: a prefix of its pick.
    pub fn slots(self) -> usize {
        match self {
            FolderPreview::Covers => 4,
            FolderPreview::Stack => 3,
            FolderPreview::Latest => 1,
            FolderPreview::Icon => 0,
        }
    }
}
/// Normalizes settings and enforces a valid mDNS hostname label.
pub(super) fn normalize_settings(mut s: Settings) -> Settings {
    s.normalize();
    if !verso_mdns::valid_label(&s.hostname) {
        s.hostname = verso_mdns::DEFAULT_LABEL.to_owned();
    }
    s
}

/// Reads settings field by field when the whole file doesn't parse, so one
/// invalid value (a typo in a hand-edited enum) resets only that setting.
/// A missing file is the defaults, and so is one that isn't a JSON object,
/// set aside as `settings.json.bad`. One that can't be read is an error, so
/// the next save doesn't write the defaults over it (`read_to_edit`).
pub(super) fn read_settings(path: &Path) -> anyhow::Result<Settings> {
    let Some(mut fields) = read_to_edit::<serde_json::Map<String, serde_json::Value>>(path)? else {
        return Ok(Settings::default());
    };
    let legacy = LegacyDarkVariant::find(&fields);
    let mut settings = match serde_json::from_value::<Settings>(serde_json::Value::Object(fields.clone())) {
        Ok(s) => s,
        Err(e) => {
            log::warn!("ignoring invalid {}: {e}", path.display());
            fields.retain(|key, value| {
                let single = serde_json::Map::from_iter([(key.clone(), value.clone())]);
                let ok = serde_json::from_value::<Settings>(serde_json::Value::Object(single)).is_ok();
                if !ok {
                    log::warn!("ignoring invalid setting {key} in {}", path.display());
                }
                ok
            });
            serde_json::from_value(serde_json::Value::Object(fields)).unwrap_or_default()
        }
    };
    if let Some(legacy) = legacy {
        legacy.migrate(&mut settings);
    }
    Ok(settings)
}

/// The five-way dark refresh picker that the `dark_*` settings replaced,
/// read once from older files; `Settings` no longer writes it.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
enum LegacyDarkVariant {
    A,
    B,
    C,
    #[serde(alias = "c-partial")]
    CPartial,
    Reagl,
}
impl LegacyDarkVariant {
    /// The old key, unless the file already has any of the new ones
    /// (`dark_rendering` too, which later builds dropped).
    fn find(fields: &serde_json::Map<String, serde_json::Value>) -> Option<Self> {
        const NEW: [&str; 5] =
            ["dark_page_flash", "dark_chapter_flash", "dark_pictures", "dark_full_updates", "dark_rendering"];
        if NEW.iter().any(|key| fields.contains_key(*key)) {
            return None;
        }
        serde_json::from_value(fields.get("dark_variant")?.clone()).ok()
    }
    fn migrate(self, s: &mut Settings) {
        // The rendering each one picked is the panel's choice now.
        s.dark_full_updates = matches!(self, Self::B | Self::C);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::Result;

    #[test]
    fn existing_settings_default_to_stack_and_round_trip() -> Result<()> {
        // The removed sleep screen choice is ignored in existing files.
        let mut settings: Settings = serde_json::from_str(r#"{"footer":false,"sleep_screen":"amazon"}"#)?;
        settings.normalize();
        assert_eq!(settings.prelayout, PrelayoutMode::Automatic);
        assert_eq!(settings.folder_preview, FolderPreview::Stack);
        assert!(settings.koreader_progress, "KOReader progress is on by default, in existing files too");
        assert!(!settings.progress_sync.on, "progress sync is off");
        assert_eq!(settings.ui_font, None, "the interface font is Inter");
        assert!(settings.stop_kindle_store, "the Kindle Store is stopped by default, in existing files too");
        // The launcher greps for this exact key.
        let off = serde_json::to_string(&Settings { stop_kindle_store: false, ..Settings::default() })?;
        assert!(off.contains(r#""stop_kindle_store":false"#), "{off}");
        assert!(settings.transfer_code, "Wi-Fi transfer asks for the code by default, in existing files too");
        let no_code: Settings = serde_json::from_str(r#"{"transfer_code":false}"#)?;
        assert!(!no_code.transfer_code);
        let json = serde_json::to_string(&no_code)?;
        assert!(json.contains(r#""transfer_code":false"#), "{json}");
        assert!(!serde_json::from_str::<Settings>(&json)?.transfer_code);
        assert_eq!(settings.text_files(), TextFiles { show: true, min_kb: 50 }, "text files too");
        // A minimum over the limit reads as the default; the limit itself stays.
        for (saved, read) in [(100_001, 50), (100_000, 100_000), (0, 0)] {
            let mut s: Settings = serde_json::from_str(&format!(r#"{{"text_files_min_kb":{saved}}}"#))?;
            s.normalize();
            assert_eq!(s.text_files_min_kb, read);
        }
        assert_eq!(
            (settings.sleep_show, settings.sleep_order, settings.sleep_fit, settings.sleep_background),
            (SleepShow::BookCover, SleepOrder::Shuffle, SleepFit::Fill, SleepBackground::Transparent)
        );
        assert_eq!(settings.sleep_cover_fit, SleepFit::Fit, "sleep covers keep their bars by default");
        assert_eq!(
            settings.sleep_cover_background,
            SleepBackground::Black,
            "a file without the key reads Black, as today's bars"
        );
        assert_eq!(settings.sleep_picture, None, "no picture is selected in an old file");
        // A hand-edited Transparent for covers degrades to Black; White round-trips.
        let mut transparent: Settings = serde_json::from_str(r#"{"sleep_cover_background":"transparent"}"#)?;
        transparent.normalize();
        assert_eq!(transparent.sleep_cover_background, SleepBackground::Black);
        let white = Settings { sleep_cover_background: SleepBackground::White, ..Settings::default() };
        let json = serde_json::to_string(&white)?;
        assert!(json.contains(r#""sleep_cover_background":"white""#), "{json}");
        let restored: Settings = serde_json::from_str(&json)?;
        assert_eq!(restored.sleep_cover_background, SleepBackground::White);
        // Selected with a name round-trips; unset is omitted.
        settings.sleep_order = SleepOrder::Selected;
        settings.sleep_picture = Some("cat.png".into());
        let json = serde_json::to_string(&settings)?;
        assert!(
            json.contains(r#""sleep_order":"selected""#) && json.contains(r#""sleep_picture":"cat.png""#),
            "{json}"
        );
        let restored: Settings = serde_json::from_str(&json)?;
        assert_eq!((restored.sleep_order, restored.sleep_picture), (SleepOrder::Selected, Some("cat.png".into())));
        assert!(!serde_json::to_string(&Settings::default())?.contains("sleep_picture"));
        // An unknown order (a hand-edited typo, or a rollback to a build
        // without Selected) falls back to Shuffle, its neighbours kept.
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("settings.json");
        std::fs::write(&path, r#"{"sleep_order":"bogus","sleep_picture":"cat.png","page_flash":7}"#)?;
        let s = read_settings(&path).unwrap();
        assert_eq!((s.sleep_order, s.sleep_picture, s.page_flash), (SleepOrder::Shuffle, Some("cat.png".into()), 7));
        // Covers is disabled: a saved choice reads as Stack.
        let mut covers: Settings = serde_json::from_str(r#"{"folder_preview":"covers"}"#)?;
        covers.normalize();
        assert_eq!(covers.folder_preview, FolderPreview::Stack);
        assert!(!settings.page_layout.bottom.on);
        let restored: Settings = serde_json::from_slice(&serde_json::to_vec(&settings)?)?;
        for mode in FolderPreview::ALL {
            settings.folder_preview = mode;
            let restored: Settings = serde_json::from_slice(&serde_json::to_vec(&settings)?)?;
            assert_eq!(restored.folder_preview, mode);
        }
        assert!(!restored.page_layout.bottom.on);
        Ok(())
    }
    /// One bad key resets only its own field, and `normalize` is idempotent
    /// by encoded bytes. A valid serialized `Settings` is mutated in exactly
    /// one key to an arbitrary JSON value; `read_settings` must keep every
    /// other key's field (plus the documented migration partners: a bad
    /// `footer`/`margins` falls back inside `page_layout`, a bad `dark_variant`
    /// neighbor leaves the legacy key stale, and unknown keys are dropped on
    /// the next encode). Forgiving fields (`drawer_tiles`, `keyboard_layouts`,
    /// `auto_rotate`, `progress_sync` and its subfields) salvage rather than
    /// reset — the comparison is against a per-field oracle, so an unexpected
    /// reset fails here.
    #[tear_pbt::test]
    fn one_bad_key_resets_only_its_field_and_normalize_is_idempotent() {
        use crate::library::format::TextFiles as TF;
        use tear_pbt::prelude::*;

        // A known-good base document: the default, with a few fields set so
        // the salvage of their neighbours is observable.
        fn base_map() -> serde_json::Map<String, serde_json::Value> {
            let s = Settings {
                page_flash: 7,
                developer: true,
                hostname: "verso".into(),
                library_sort: crate::library::sort::Sort::Author,
                daily_reading_goal_mins: 30,
                daily_goal_kind: GoalKind::Pages,
                daily_reading_goal_pages: 50,
                ..Settings::default()
            };
            match serde_json::to_value(&s).unwrap() {
                serde_json::Value::Object(map) => map,
                _ => unreachable!(),
            }
        }
        fn base_settings() -> Settings {
            Settings {
                page_flash: 7,
                developer: true,
                hostname: "verso".into(),
                library_sort: crate::library::sort::Sort::Author,
                daily_reading_goal_mins: 30,
                daily_goal_kind: GoalKind::Pages,
                daily_reading_goal_pages: 50,
                ..Settings::default()
            }
        }

        // Arbitrary JSON the mutation can write into the chosen key.
        let arbitrary: tear_pbt::r#gen::Gen<serde_json::Value> = r#gen::frequency([
            (2, r#gen::u64_range(0..=3u64).map(serde_json::Value::from)),
            (2, r#gen::bool().map(serde_json::Value::from)),
            (2, r#gen::constant_from(["", "bogus", "yes", "en", "ru-RU", "1", "auto"]).map(|s| serde_json::json!(s))),
            (1, r#gen::constant(serde_json::Value::Null)),
            (
                1,
                r#gen::vec(
                    r#gen::constant_from([serde_json::json!("wifi"), serde_json::json!(7), serde_json::json!("en")]),
                    0..=3,
                )
                .map(serde_json::Value::Array),
            ),
            (1, r#gen::constant(serde_json::json!({"on": true}))),
        ]);

        // --- Oracle: the settings a mutated key should produce -------------

        fn oracle_field_for(key: &str) -> String {
            match key {
                "margins" => "typography".to_owned(),
                "dark_variant" => "dark_full_updates".to_owned(),
                _ => key.to_owned(),
            }
        }
        fn field_value(s: &Settings, field: &str) -> serde_json::Value {
            let v = serde_json::to_value(s).unwrap();
            v.get(field).cloned().unwrap_or(serde_json::Value::Null)
        }
        fn expected_mutated(key: &str, value: &serde_json::Value) -> Settings {
            // Whether the field parses alone on the default: if it does (a
            // forgiving reader, or a valid value), build the expectation from
            // the base with just this key replaced; otherwise the whole-file
            // parse fails and the field resets alone to its default, which
            // the base without the key gives.
            let mut single = serde_json::Map::new();
            single.insert(key.to_owned(), value.clone());
            let salvages = serde_json::from_value::<Settings>(serde_json::Value::Object(single)).is_ok();
            let mut map = base_map();
            if salvages {
                map.insert(key.to_owned(), value.clone());
            } else {
                map.remove(key);
            }
            let mut out = serde_json::from_value::<Settings>(serde_json::Value::Object(map)).unwrap_or_default();
            // `read_settings` migrates a lone legacy `dark_variant` (no new
            // dark key present); the base document carries all of them, so
            // the mutation there is only the stale-key case.
            out.normalize();
            out
        }

        let keys = r#gen::constant_from([
            "page_flash",
            "developer",
            "series_badges",
            "text_files",
            "text_files_min_kb",
            "library_view",
            "library_progress_style",
            "folder_preview",
            "sleep_order",
            "sleep_fit",
            "tap_zones",
            "orientation",
            "auto_rotate",
            "auto_brightness",
            "dark_pictures",
            "drawer_tiles",
            "keyboard_layouts",
            "progress_sync",
            "language",
            "hostname",
            "font_hinting",
            "page_numbers",
            "page_chars",
            "footer",
            "daily_goal_kind",
            "daily_reading_goal_pages",
            "dark_variant",
            "unknown_zzz",
        ]);
        let inputs = r#gen::tuple((keys, arbitrary));

        tear_pbt::property(inputs, |cx, (key, bad)| {
            let _ = cx;
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("settings.json");
            let mut map = base_map();
            map.insert(key.to_owned(), bad.clone());
            std::fs::write(&path, serde_json::to_vec(&serde_json::Value::Object(map)).unwrap()).unwrap();
            // `Store::settings()` normalizes what `read_settings` returns, and
            // the oracle below is normalized too, so compare like with like:
            // the legacy `footer` migration into `page_layout` only happens
            // in `normalize`, not in the raw read.
            let mut got = read_settings(&path).unwrap();
            got.normalize();
            let mut base = base_settings();
            base.normalize();
            let want = expected_mutated(key, &bad);
            let field = oracle_field_for(key);
            for f in [
                "typography",
                "page_layout",
                "page_numbers",
                "page_chars",
                "library_folder",
                "library_folders",
                "page_flash",
                "tap_zones",
                "bookmark_corner",
                "reading_mark",
                "rtl_page_turns",
                "swap_page_buttons",
                "double_tap_turn",
                "orientation",
                "auto_rotate",
                "page_animation",
                "developer",
                "hostname",
                "text_shaping",
                "font_hinting",
                "hanging_punctuation",
                "check_updates",
                "folder_preview",
                "library_sort",
                "series_badges",
                "format_tags",
                "stretch_covers",
                "library_view",
                "library_progress_style",
                "library_progress_by_length",
                "home_recent_books",
                "home_card",
                "text_files",
                "text_files_min_kb",
                "home_reading_stats",
                "untested_seen",
                "koreader_progress",
                "hide_notes",
                "skip_hidden",
                "dictionary_expanded",
                "dictionary_at_bottom",
                "dictionary_size_pt",
                "translate_language",
                "light",
                "light_on",
                "translate_provider",
                "deepl_api_key",
                "progress_sync",
                "calibre",
                "setup_done",
                "dark_mode",
                "dark_page_flash",
                "dark_chapter_flash",
                "dark_pictures",
                "dark_full_updates",
                "wifi_auto",
                "transfer_code",
                "sleep_show",
                "sleep_order",
                "sleep_picture",
                "sleep_fit",
                "sleep_cover_fit",
                "sleep_background",
                "sleep_cover_background",
                "drawer_tiles",
                "daily_reading_goal_mins",
                "daily_goal_kind",
                "daily_reading_goal_pages",
                "stats_group_by_book",
                "prelayout",
                "confirm_exit",
                "stop_kindle_store",
                "keyboard_layouts",
                "highlight",
                "ui_font",
                "language",
            ] {
                if f == field {
                    continue;
                }
                prop_assert_eq!(
                    field_value(&got, f),
                    field_value(&want, f),
                    "mutating {key} to {bad} changed unrelated field {f}: got {:?}, want {:?}",
                    field_value(&got, f),
                    field_value(&want, f)
                );
            }
            // The mutated field itself: salvaged or reset, never a neighbour's.
            // `language`, `page_numbers` and `footer` are exempt: `language`
            // and `page_numbers` are folded only by `normalize`
            // (`normalize_code`, and the bars migration), and `footer` is a
            // legacy key with no field of its own — its effect lands in
            // `page_layout`, checked above. That folding is checked by the
            // idempotence assertions below and by the example tests.
            if key != "language" && key != "page_numbers" && key != "footer" {
                prop_assert_eq!(
                    field_value(&got, &field),
                    field_value(&want, &field),
                    "mutating {key} to {bad}: field {field} got {:?}, want {:?}",
                    field_value(&got, &field),
                    field_value(&want, &field)
                );
            }

            // Unknown keys are dropped on the next encode.
            let encoded = serde_json::to_string(&got).unwrap();
            prop_assert!(!encoded.contains("unknown_zzz"), "unknown key survived encode: {encoded}");
            prop_assert!(!encoded.contains("dark_variant"), "legacy dark key survived encode: {encoded}");

            // normalize(normalize(x)) == normalize(x), by encoded bytes, and
            // the legacy keys are gone after one round-trip.
            let mut once = got.clone();
            once.normalize();
            let mut twice = once.clone();
            twice.normalize();
            prop_assert_eq!(
                serde_json::to_vec(&twice).unwrap(),
                serde_json::to_vec(&once).unwrap(),
                "normalize not idempotent for mutation {key}={bad}"
            );
            let round_tripped = serde_json::to_string(&once).unwrap();
            prop_assert!(!round_tripped.contains("\"footer\""), "footer written again: {round_tripped}");
            prop_assert!(!round_tripped.contains("\"margins\":2"), "legacy margins written again");
            // text_files_min_kb clamps (or resets) into range and stays there.
            prop_assert!(
                got.text_files_min_kb <= TF::MAX_MIN_KB,
                "text_files_min_kb {} over the cap",
                got.text_files_min_kb
            );
        })
        .check();
    }

    #[test]
    fn drawer_tiles_keep_the_old_set_in_old_files_and_are_fixed_on_read() -> Result<()> {
        let read = |json: &str| serde_json::from_str::<Settings>(json).map(|s| s.drawer_tiles);
        assert_eq!(read("{}")?, LEGACY_DRAWER_TILES, "existing users keep SSH");
        assert_eq!(Settings::default().drawer_tiles, DRAWER_TILES, "new installs");
        assert_eq!(Settings::default().drawer_tiles.len(), 7);
        let json = serde_json::to_value(Settings::default())?;
        assert_eq!(
            json["drawer_tiles"],
            serde_json::json!(["wifi", "bluetooth", "dark_mode", "orientation", "refresh", "transfer", "settings"])
        );
        // Unknown names and repeats go, Settings moves (or is added) last.
        let wild = r#"{"drawer_tiles":["report","settings","shiny","wifi","report",7,"dark_mode"],"page_flash":3}"#;
        assert_eq!(read(wild)?, [Tile::Report, Tile::Wifi, Tile::DarkMode, Tile::Settings]);
        assert_eq!(read(r#"{"drawer_tiles":["sleep"]}"#)?, [Tile::Sleep, Tile::Settings]);
        // About keeps the name it was first saved under.
        assert_eq!(read(r#"{"drawer_tiles":["system_info"]}"#)?, [Tile::About, Tile::Settings]);
        assert_eq!(serde_json::to_value(Tile::About)?, "system_info");
        assert_eq!(read(r#"{"drawer_tiles":[]}"#)?, [Tile::Settings]);
        // Not a list: as if missing, and the rest of the file still reads.
        let s: Settings = serde_json::from_str(r#"{"drawer_tiles":"wifi","page_flash":3}"#)?;
        assert_eq!((s.drawer_tiles.as_slice(), s.page_flash), (LEGACY_DRAWER_TILES.as_slice(), 3));
        // Every tile: the four only some devices show don't count toward
        // the cap, and past it the last before Settings (About) gives way.
        let all = serde_json::to_string(&serde_json::json!({ "drawer_tiles": Tile::ALL }))?;
        let capped: Vec<Tile> = Tile::ALL.into_iter().filter(|&k| k != Tile::About).collect();
        assert_eq!(read(&all)?, capped);
        Ok(())
    }
    /// A language adds its layout once, in the keyboard's order, and never
    /// removes one; a language without a layout leaves the list alone.
    #[test]
    fn a_language_adds_its_keyboard_layout() {
        use KeyboardLayout::{Ar, No, Ru, Sv};
        let mut s = Settings { keyboard_layouts: vec![Ar], ..Default::default() };
        let mut chose = |code| {
            s.set_language(code);
            (s.language.clone(), s.keyboard_layouts.clone())
        };
        assert_eq!(chose("ru"), ("ru".into(), vec![Ru, Ar]));
        assert_eq!(chose("ru"), ("ru".into(), vec![Ru, Ar]), "once");
        assert_eq!(chose("en"), ("en".into(), vec![Ru, Ar]), "English adds none, removes none");
        assert_eq!(chose("hy"), ("hy".into(), vec![Ru, Ar]), "no Armenian layout");
        assert_eq!(chose("nb-NO"), ("nb-NO".into(), vec![No, Ru, Ar]));
        assert_eq!(chose("fi"), ("fi".into(), vec![No, Sv, Ru, Ar]));
    }
    #[test]
    fn keyboard_layouts_default_to_english_and_read_forgivingly() -> Result<()> {
        use KeyboardLayout::{Ar, Da, En, He, Ru};
        let read = |json: &str| serde_json::from_str::<Settings>(json);
        assert_eq!(read("{}")?.keyboard_layouts, [En], "existing users too");
        assert_eq!(serde_json::to_value(Settings::default())?["keyboard_layouts"], serde_json::json!(["en"]));
        // Unknown codes and repeats go, the keyboard's order is kept, and
        // the rest of the file still reads.
        let s = read(r#"{"keyboard_layouts":["he","da","fr","ar","en","da"],"page_flash":3}"#)?;
        assert_eq!((s.keyboard_layouts.as_slice(), s.page_flash), ([En, Da, Ar, He].as_slice(), 3));
        assert_eq!(read(r#"{"keyboard_layouts":["ru"]}"#)?.keyboard_layouts, [Ru]);
        assert_eq!(read(r#"{"keyboard_layouts":["ar"]}"#)?.keyboard_layouts, [Ar]);
        assert_eq!(read(r#"{"keyboard_layouts":["he"]}"#)?.keyboard_layouts, [He]);
        let custom = Settings { keyboard_layouts: vec![Ar, He], ..Default::default() };
        assert_eq!(serde_json::to_value(custom)?["keyboard_layouts"], serde_json::json!(["ar", "he"]));
        for nothing in ["[]", r#"["fr","xx"]"#, r#""ru""#, "null", "7"] {
            let s = read(&format!(r#"{{"keyboard_layouts":{nothing},"page_flash":3,"developer":true}}"#))?;
            assert_eq!(
                (s.keyboard_layouts.as_slice(), s.page_flash, s.developer),
                ([En].as_slice(), 3, true),
                "{nothing}"
            );
        }
        Ok(())
    }
    #[test]
    fn one_invalid_setting_resets_only_itself() -> Result<()> {
        let dir = std::env::temp_dir().join(format!("verso-settings-{}", std::process::id()));
        std::fs::create_dir_all(&dir)?;
        let path = dir.join("settings.json");
        std::fs::write(
            &path,
            r#"{"series_badges":"yes","page_flash":7,"developer":true,"library_view":"shelf","library_progress_style":"wavy","text_files":"no","text_files_min_kb":-5}"#,
        )?;
        let s = read_settings(&path).unwrap();
        assert_eq!(s.text_files(), TextFiles::default());
        assert_eq!(s.series_badges, Settings::default().series_badges);
        assert_eq!(s.library_view, LibraryView::Tiles);
        assert_eq!(s.library_progress_style, ProgressStyle::Solid);
        assert_eq!(s.page_flash, 7);
        assert!(s.developer);
        // Saved orientations keep their names; an unknown one (a newer
        // build's, after a rollback) falls back to portrait alone.
        for (name, orientation) in [
            ("portrait", Orientation::Portrait),
            ("landscape", Orientation::Landscape),
            ("portrait_flipped", Orientation::PortraitFlipped),
            ("landscape_flipped", Orientation::LandscapeFlipped),
        ] {
            std::fs::write(&path, format!(r#"{{"orientation":"{name}","page_flash":7}}"#))?;
            assert_eq!(read_settings(&path).unwrap().orientation, orientation);
            assert_eq!(serde_json::to_value(orientation)?, name);
        }
        std::fs::write(&path, r#"{"orientation":"sideways","page_flash":7}"#)?;
        let s = read_settings(&path).unwrap();
        assert_eq!((s.orientation, s.page_flash), (Orientation::Portrait, 7));
        // A removed setting (the motion probe's log_motion) is ignored.
        // An older on/off auto-rotate reads as All or Off.
        std::fs::write(&path, r#"{"log_motion":true,"auto_rotate":true,"page_flash":7}"#)?;
        let s = read_settings(&path).unwrap();
        assert_eq!((s.auto_rotate, s.page_flash), (AutoRotate::All, 7));
        for (json, mode) in [
            ("false", AutoRotate::Off),
            (r#""portrait""#, AutoRotate::Portrait),
            (r#""landscape""#, AutoRotate::Landscape),
            (r#""all""#, AutoRotate::All),
            (r#""sideways""#, AutoRotate::Off),
            ("null", AutoRotate::Off),
            ("7", AutoRotate::Off),
            ("{}", AutoRotate::Off),
        ] {
            std::fs::write(&path, format!(r#"{{"auto_rotate":{json},"page_flash":7}}"#))?;
            assert_eq!(read_settings(&path).unwrap().auto_rotate, mode, "{json}");
        }
        std::fs::write(&path, "{}")?;
        assert_eq!(read_settings(&path).unwrap().auto_rotate, AutoRotate::Off);
        for mode in AutoRotate::ALL {
            let encoded = serde_json::to_string(&mode)?;
            assert_eq!(serde_json::from_str::<AutoRotate>(&encoded)?, mode);
        }
        {
            use Orientation::{Landscape, LandscapeFlipped, Portrait, PortraitFlipped};
            for current in [Portrait, Landscape, PortraitFlipped, LandscapeFlipped] {
                assert_eq!(AutoRotate::Off.pick(Some(Landscape), current), current);
                assert_eq!(AutoRotate::All.pick(None, current), current);
                for held in [Portrait, Landscape, PortraitFlipped, LandscapeFlipped] {
                    assert_eq!(AutoRotate::All.pick(Some(held), current), held);
                    assert!(!AutoRotate::Off.allows(held));
                }
            }
            assert_eq!(AutoRotate::Portrait.pick(Some(Landscape), Landscape), Portrait);
            assert_eq!(AutoRotate::Portrait.pick(Some(Landscape), PortraitFlipped), PortraitFlipped);
            assert_eq!(AutoRotate::Portrait.pick(Some(PortraitFlipped), Landscape), PortraitFlipped);
            assert_eq!(AutoRotate::Landscape.pick(Some(Portrait), Portrait), Landscape);
            assert_eq!(AutoRotate::Landscape.pick(Some(Portrait), LandscapeFlipped), LandscapeFlipped);
            assert_eq!(AutoRotate::Landscape.pick(Some(LandscapeFlipped), Portrait), LandscapeFlipped);
        }
        std::fs::write(&path, "not json")?;
        assert_eq!(read_settings(&path).unwrap().page_flash, DEFAULT_PAGE_FLASH);
        let _ = std::fs::remove_dir_all(&dir);
        Ok(())
    }
    #[test]
    fn old_dark_variant_migrates_once_and_new_fields_win() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("settings.json");
        for (old, full_updates) in
            [("a", false), ("b", true), ("c", true), ("c_partial", false), ("c-partial", false), ("reagl", false)]
        {
            // An invalid neighbour takes the field-by-field path, which migrates too.
            for extra in ["", r#","series_badges":"nope""#] {
                std::fs::write(&path, format!(r#"{{"dark_variant":"{old}","page_flash":6{extra}}}"#))?;
                let s = read_settings(&path).unwrap();
                assert_eq!((s.dark_full_updates, s.page_flash), (full_updates, 6), "{old}");
                assert_eq!(
                    (s.dark_pictures, s.dark_page_flash, s.dark_chapter_flash),
                    (DarkPictures::Changed, None, false)
                );
                let json = serde_json::to_string(&s)?;
                assert!(!json.contains("dark_variant"), "{json}");
            }
        }
        // Any new field means the old key is stale.
        std::fs::write(&path, r#"{"dark_variant":"c","dark_pictures":"full"}"#)?;
        let s = read_settings(&path).unwrap();
        assert_eq!((s.dark_full_updates, s.dark_pictures), (false, DarkPictures::Full));
        for newer in [r#""dark_page_flash":null"#, r#""dark_rendering":"driver_night""#] {
            std::fs::write(&path, format!(r#"{{"dark_variant":"b",{newer}}}"#))?;
            assert!(!read_settings(&path).unwrap().dark_full_updates, "{newer}");
        }
        // A file from the builds with a Rendering row loads whole, and the
        // next write drops the row's value.
        std::fs::write(&path, r#"{"dark_rendering":"reagl","dark_full_updates":true,"page_flash":5}"#)?;
        let s = read_settings(&path).unwrap();
        assert_eq!((s.dark_full_updates, s.page_flash), (true, 5));
        assert!(!serde_json::to_string(&s)?.contains("dark_rendering"));
        // The new fields round trip.
        let s = Settings {
            dark_page_flash: Some(12),
            dark_chapter_flash: true,
            dark_pictures: DarkPictures::NoFlash,
            dark_full_updates: true,
            ..Settings::default()
        };
        std::fs::write(&path, serde_json::to_vec(&s)?)?;
        assert_eq!(read_settings(&path).unwrap().dark_refresh(), s.dark_refresh());
        assert_eq!(read_settings(&path).unwrap().dark_page_flash, Some(12));
        Ok(())
    }
    #[test]
    fn old_footer_margins_spacing_and_justify_migrate_once_and_are_not_written() -> Result<()> {
        let old = r#"{"typography":{"font":"Literata","size_pt":11.0,"spacing":0,"margins":2,"justify":false},"footer":false}"#;
        let mut settings: Settings = serde_json::from_str(old)?;
        settings.normalize();
        assert_eq!(settings.page_layout.margins.sides, 10);
        assert!(!settings.page_layout.bottom.on);
        assert_eq!(settings.page_layout.progress, crate::page_layout::ProgressLine::Off, "the footer off had no line");
        assert_eq!(
            (settings.typography.size_pt, settings.typography.line_spacing, settings.typography.alignment),
            (11.0, 100, crate::document::Alignment::Left),
            "tight spacing and justify off"
        );
        assert_eq!(settings.typography.paragraph_spacing, 60, "the gap Spaced always had");
        let json = serde_json::to_string(&settings)?;
        assert!(!json.contains(r#""footer""#) && !json.contains(r#""margins":2"#), "{json}");
        assert!(!json.contains(r#""spacing""#) && !json.contains(r#""justify""#), "{json}");
        let mut restored: Settings = serde_json::from_str(&json)?;
        restored.normalize();
        assert_eq!(restored.page_layout, settings.page_layout);
        assert_eq!(restored.typography, settings.typography);
        // Normal margins and the footer on are exactly the new defaults.
        let mut normal: Settings =
            serde_json::from_str(r#"{"typography":{"margins":1,"spacing":1,"justify":true},"footer":true}"#)?;
        normal.normalize();
        assert_eq!(normal.typography, crate::document::Typography::default());
        assert_eq!(
            normal.page_layout,
            PageLayout {
                margins: crate::page_layout::Margins { sides: 7, ..Default::default() },
                ..PageLayout::default()
            }
        );
        // Files migrated before lines could stand alone keep a hidden line
        // hidden; a standalone line saved since then is kept.
        let migrated = r#"{"page_layout":{"bottom":{"on":false,"slots":[null,null,null]},"progress":"bottom"}}"#;
        let mut migrated: Settings = serde_json::from_str(migrated)?;
        migrated.normalize();
        assert_eq!(migrated.page_layout.progress, crate::page_layout::ProgressLine::Off);
        migrated.page_layout.progress = crate::page_layout::ProgressLine::Bottom;
        let mut restored: Settings = serde_json::from_str(&serde_json::to_string(&migrated)?)?;
        restored.normalize();
        assert_eq!(restored.page_layout, migrated.page_layout);
        // Out-of-range margins, sizes and contrast are clamped.
        let wild = r#"{"page_layout":{"margins":{"sides":1,"top":50}},"typography":{"size_pt":60.0,"contrast":40},"dictionary_size_pt":99}"#;
        let mut wild: Settings = serde_json::from_str(wild)?;
        wild.normalize();
        assert_eq!((wild.page_layout.margins.sides, wild.page_layout.margins.top), (2, 20));
        assert_eq!((wild.typography.size_pt, wild.typography.contrast), (48.0, 34));
        assert_eq!(wild.dictionary_size_pt, Some(32));
        // Automatic dictionary text keeps 9 pt at the default size, and is capped.
        let companion = |size_pt| Typography { size_pt, ..Typography::default() }.companion_pt();
        assert_eq!([6.0, 10.0, 12.0, 28.0, 48.0].map(companion), [9, 9, 11, 14, 14]);
        Ok(())
    }
    #[test]
    fn old_atkinson_choices_move_to_next_only_once_it_replaced_the_old_font() -> Result<()> {
        const NEXT: &str = "AtkinsonHyperlegibleNext-Regular.ttf";
        let old = Settings {
            typography: Typography { font: OLD_ATKINSON.into(), ..Typography::default() },
            ui_font: Some(UiFont { name: OLD_ATKINSON.into(), file: "/gone/AtkinsonHyperlegible-Regular.ttf".into() }),
            ..Settings::default()
        };
        // (the pack's file, a file in the reader's own folder, moves to Next)
        for (pack, own, moves) in [
            (NEXT, "Other.ttf", true),
            (NEXT, "Atkinson-Hyperlegible-Regular-102.ttf", false),
            ("AtkinsonHyperlegible-Regular.ttf", "Other.ttf", false),
            ("Other.ttf", "Other.ttf", false),
        ] {
            let dir = tempfile::tempdir()?;
            let dirs = ["pack", "own"].map(|d| dir.path().join(d));
            for (dir, file) in dirs.iter().zip([pack, own]) {
                std::fs::create_dir(dir)?;
                std::fs::write(dir.join(file), b"")?;
            }
            let mut s = old.clone();
            s.replace_old_atkinson(&dirs);
            let expected = if moves {
                (NEXT_ATKINSON, Some(UiFont { name: NEXT_ATKINSON.into(), file: dirs[0].join(NEXT) }))
            } else {
                (OLD_ATKINSON, old.ui_font.clone())
            };
            assert_eq!((s.typography.font.as_str(), s.ui_font), expected, "{pack}, {own}");
            // Other fonts stay as chosen.
            let mut other = Settings::default();
            other.replace_old_atkinson(&dirs);
            assert_eq!((other.typography.font.as_str(), other.ui_font), ("Literata", None));
        }
        Ok(())
    }
    #[test]
    fn reader_settings_default_and_round_trip() -> Result<()> {
        let mut settings: Settings = serde_json::from_str(r#"{"footer":true}"#)?;
        assert_eq!(
            (settings.page_flash, settings.tap_zones, settings.bookmark_corner, settings.rtl_page_turns),
            (0, TapZones::Standard, true, true)
        );
        assert!(settings.reading_mark);
        assert_eq!((settings.home_recent_books, settings.home_reading_stats), (true, true));
        settings.page_flash = 6;
        settings.tap_zones = TapZones::Mirrored;
        settings.bookmark_corner = false;
        settings.rtl_page_turns = false;
        assert_eq!(settings.home_card, crate::home_card::HomeCard::default());
        settings.home_card.under_author = Some(crate::home_card::HomeItem::Series);
        settings.home_card.rows = [
            [Some(crate::home_card::HomeItem::ChapterPagesLeft), None],
            [Some(crate::home_card::HomeItem::TimeLeftBook), Some(crate::home_card::HomeItem::BookPage)],
        ];
        settings.home_recent_books = false;
        settings.home_reading_stats = false;
        let json = serde_json::to_string(&settings)?;
        assert!(json.contains(r#""tap_zones":"mirrored""#), "{json}");
        let restored: Settings = serde_json::from_str(&json)?;
        assert_eq!(
            (restored.page_flash, restored.tap_zones, restored.bookmark_corner, restored.rtl_page_turns),
            (6, TapZones::Mirrored, false, false)
        );
        assert_eq!(restored.home_card, settings.home_card);
        assert_eq!((restored.home_recent_books, restored.home_reading_stats), (false, false));
        // The daily goal starts off, round-trips and stays within 8 hours.
        assert_eq!(restored.daily_reading_goal_mins, 0);
        let goal = |mins: u32| -> Result<u32> {
            let mut s: Settings = serde_json::from_str(&serde_json::to_string(&Settings {
                daily_reading_goal_mins: mins,
                ..Settings::default()
            })?)?;
            s.normalize();
            Ok(s.daily_reading_goal_mins)
        };
        assert_eq!([goal(45)?, goal(20)?, goal(480)?, goal(500)?], [45, 20, 480, 480]);
        // The goal counts time by default, with no page goal; the page goal
        // round-trips and stays within 1000.
        let restored: Settings = serde_json::from_str("{}")?;
        assert_eq!((restored.daily_goal_kind, restored.daily_reading_goal_pages), (GoalKind::Time, 0));
        let mut pages =
            Settings { daily_goal_kind: GoalKind::Pages, daily_reading_goal_pages: 50, ..Settings::default() };
        let json = serde_json::to_string(&pages)?;
        assert!(json.contains(r#""daily_goal_kind":"pages""#), "{json}");
        let restored: Settings = serde_json::from_str(&json)?;
        assert_eq!((restored.daily_goal_kind, restored.daily_reading_goal_pages), (GoalKind::Pages, 50));
        pages.daily_reading_goal_pages = 1500;
        let mut clamped: Settings = serde_json::from_str(&serde_json::to_string(&pages)?)?;
        clamped.normalize();
        assert_eq!(clamped.daily_reading_goal_pages, MAX_DAILY_GOAL_PAGES);
        Ok(())
    }
    #[test]
    fn text_shaping_and_font_hinting_default_and_round_trip() -> Result<()> {
        let mut settings: Settings = serde_json::from_str(r#"{"footer":true}"#)?;
        assert_eq!(settings.text_shaping, TextShaping::Light, "existing settings switch to light");
        assert_eq!(settings.font_hinting, FontHinting::Automatic, "settings saved before it read as automatic");
        settings.text_shaping = TextShaping::FreeType;
        settings.font_hinting = FontHinting::FontsOwn;
        let json = serde_json::to_string(&settings)?;
        assert!(json.contains(r#""text_shaping":"freetype""#), "{json}");
        assert!(json.contains(r#""font_hinting":"fonts_own""#), "{json}");
        let back = serde_json::from_str::<Settings>(&json)?;
        assert_eq!((back.text_shaping, back.font_hinting), (TextShaping::FreeType, FontHinting::FontsOwn));
        let full: Settings = serde_json::from_str(r#"{"text_shaping":"full"}"#)?;
        assert_eq!(full.text_shaping, TextShaping::Full);
        Ok(())
    }
    #[test]
    fn page_numbers_migrates_from_bars_and_round_trips() -> Result<()> {
        let load = |json: &str| -> Result<Settings> {
            let mut s: Settings = serde_json::from_str(json)?;
            s.normalize();
            Ok(s)
        };
        // Fresh default is Screen.
        let mut fresh = Settings::default();
        fresh.normalize();
        assert_eq!(fresh.page_numbers(), PageNumbers::Screen);
        // Missing field with BookPage (and no PageTotal) in a shown bar -> Book.
        let migrated =
            load(r#"{"page_layout":{"bottom":{"on":true,"slots":["chapter_title","book_page","percent"]}}}"#)?;
        assert_eq!(migrated.page_numbers(), PageNumbers::Book);
        // Both BookPage and PageTotal in shown bars -> Screen.
        let both = load(
            r#"{"page_layout":{"top":{"on":true,"slots":["book_page",null,null]},"bottom":{"on":true,"slots":[null,"page_total",null]}}}"#,
        )?;
        assert_eq!(both.page_numbers(), PageNumbers::Screen);
        // BookPage only in a bar that is off -> Screen.
        let hidden = load(
            r#"{"page_layout":{"top":{"on":false,"slots":["book_page",null,null]},"bottom":{"on":true,"slots":[null,"percent",null]}}}"#,
        )?;
        assert_eq!(hidden.page_numbers(), PageNumbers::Screen);
        // Explicit Screen stays Screen even with BookPage in a shown slot.
        let explicit =
            load(r#"{"page_numbers":"screen","page_layout":{"bottom":{"on":true,"slots":[null,"book_page",null]}}}"#)?;
        assert_eq!(explicit.page_numbers(), PageNumbers::Screen);
        // Round-trip.
        let json = serde_json::to_string(&migrated)?;
        assert!(json.contains(r#""page_numbers":"book""#), "{json}");
        assert_eq!(load(&json)?.page_numbers(), PageNumbers::Book);
        Ok(())
    }
    #[test]
    fn language_normalizes_and_falls_back_across_persisted_formats() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("settings.json");

        // Missing field defaults to "en".
        std::fs::write(&path, "{}")?;
        assert_eq!(read_settings(&path).unwrap().language, "en");

        // Canonical and legacy region/case aliases normalize via Settings::normalize().
        for (raw, expected) in [
            ("en", "en"),
            ("ru", "ru"),
            ("RU", "ru"),
            ("ru-RU", "ru"),
            ("ru_RU", "ru"),
            ("en-US", "en"),
            ("xx", "en"),
            ("", "en"),
        ] {
            std::fs::write(&path, format!(r#"{{"language":{raw:?}}}"#))?;
            let mut loaded = read_settings(&path)?;
            loaded.normalize();
            assert_eq!(loaded.language, expected, "{raw:?}");
        }

        // Invalid JSON field types fall back to "en" while keeping valid neighbors.
        for bad in [r#"{"language":null,"page_flash":5}"#, r#"{"language":7,"page_flash":5}"#] {
            std::fs::write(&path, bad)?;
            let loaded = read_settings(&path).unwrap();
            assert_eq!(loaded.language, "en", "{bad}");
            assert_eq!(loaded.page_flash, 5, "{bad}");
        }

        // Round-trip.
        let saved = Settings { language: "ru".into(), ..Settings::default() };
        let json = serde_json::to_string(&saved)?;
        assert!(json.contains(r#""language":"ru""#), "{json}");
        std::fs::write(&path, json)?;
        assert_eq!(read_settings(&path).unwrap().language, "ru");
        Ok(())
    }
}
