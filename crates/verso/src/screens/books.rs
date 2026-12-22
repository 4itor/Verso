//! Paginated library, engine-independent discovery, and the existing reader flow.
//!
//! Library and Search show cover tiles or, in List, text rows (`rows`) in the
//! same grid; Home always shows covers. Grid changes refresh with `Clean` in
//! Tiles, which has pictures to clean, and with `Ui` in List.
//!
//! Children: `refreshing` (what Library and Search show), `navigation`,
//! `opening` (books and the reader's replies), `actions` (menus, naming,
//! deleting), `gesture`, `screen` (`impl Screen`, `draw`), `sheets`, `text` and
//! `cover_draw`; `rg -n '^//!'` lists the rest.
use crate::document::{
    FontFace, Layout, Typography,
    thread::{Command, Reply, Worker},
};
use crate::geom::{Point, Rect};
use crate::gfx::{Family, HAlign, Icon, TextStyle, Weight};
use crate::i18n::L10n;
use crate::library::{
    self, Book, Cover, LibraryIndex, PathChange,
    collections::{self, Collections, Navigation},
    covers, files,
    groups::{Browse, Groups},
    home::Summary,
    previews::Previews,
    search::{self, Scope, SearchCache},
    sleep,
    sort::{self, Ranks, Sort},
    worker::{
        DeleteOperation, DeleteRequest, DeleteResult, LISTED_STATES, MarkFinishedRequest, MarkFinishedResult, Snapshot,
        WarmRequest, WarmResult, WarmTile, Worker as LibraryWorker,
    },
};
use crate::page_layout::PageLayout;
use crate::platform::{RefreshMode, TextInput};
use crate::screens::reader::{Leave, Reader};
use crate::screens::styled_sheet::StyledSheet;
use crate::screens::update::{OfferEvent, OfferSheet, UpdateScreen};
use crate::screens::{
    Action, EventCx, RelayoutState, SEARCH_DEBOUNCE, Screen, SleepArt, TopDrawerBook, TopDrawerBookAction,
};
use crate::store::{
    BookState, FolderPreview, LibraryView, ProgressStyle, SleepOrder, SleepShow, Store,
    navigation::{Choices, Writer as NavigationWriter},
};
use crate::ui::gesture::Gesture;
use crate::ui::theme::{INK, INK_FILL, INK2, LINE, PAPER, Theme};
use crate::ui::widget::{DrawCx, Press, PressEvent};
use crate::ui::widgets::{
    BusyDots, Button, ButtonKind, Grid, GridEvent, IconButton, Keyboard, KeyboardLayout, MenuEvent, Pager, PagerEvent,
    PopupMenu, Segmented, Sheet, Slider, SliderEvent, TextField,
};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use verso_update::check::Offer;

mod actions;
mod browse;
pub(crate) mod continue_card;
mod cover_draw;
mod folder_tile;
mod gesture;
mod home;
mod moving;
mod navigation;
mod opening;
mod progress;
mod refreshing;
pub mod resume;
mod rows;
mod screen;
mod selection;
mod sheets;
mod synopsis;
mod text;
mod thumbnails;
use browse::GroupTile;
pub(crate) use cover_draw::cover_title_style;
use cover_draw::{
    FINISHED_TITLE, LIBRARY_HEADER_GAP_MM, LIBRARY_HEADER_H_MM, LIBRARY_HEADER_TOP_MM, cover_outline, draw_cover,
    draw_finished_badge, draw_number_badge, draw_pinned_badge, folder_title_style, format_tag, grid_cover_rect,
    grid_folder_rect, top_title_style,
};
use home::{CrashSheet, HomeMessage, HomeView, home_recent_cover_rect};
use moving::{Carry, ClashSheet, PasteEnd};
pub use navigation::relayout_stack;
pub use opening::KeptReader;
use rows::library_grid;
use selection::Selection;
#[cfg(test)]
pub(super) use sheets::fit_samples;
pub(crate) use sheets::{ConfirmDelete, Details, synopsis_html};
use sheets::{ConfirmRequest, JumpEvent, NameEvent, NameOperation, NameSheet, PageJump, refresh_sheet_page};
use text::{
    CountNoun, counted, folder_delete_message, folder_name, folder_subtitle, missing_message, path_tail, smart_counts,
    status,
};
use thumbnails::{CoverSpec, Fit, Thumbnails};

/// Untouched this long with the library settled, books likely to be opened
/// next are laid out in the background.
const PRELAYOUT_IDLE: std::time::Duration = std::time::Duration::from_secs(5);
/// Idle time on Home before the library's first page is prepared.
const WARM_IDLE: std::time::Duration = std::time::Duration::from_secs(1);
/// Below this charge, unless charging, nothing is laid out in the background.
const PRELAYOUT_MIN_BATTERY: u8 = 20;
/// How long a "Counting…" sheet stays before the count replaces it, even when
/// the count takes a few milliseconds. The sheet is drawn over the cleanup of
/// the menu row or button just pressed; a third refresh of that area while
/// those two run can leave the sheet's grayed-out Delete button on the panel.
const COUNT_SETTLE: std::time::Duration = std::time::Duration::from_millis(750);
/// Sort menu rows: tighter than the 9 mm touch target for a compact list; the
/// rows touch, so every tap still lands on one.
const SORT_ROW_MM: f32 = 6.0;

struct SearchSession {
    field: TextField,
    folded: String,
    debounce_at: Option<std::time::Instant>,
    scope: Scope,
    /// What the second button searches, and where Search starts: the folder
    /// or group Search was opened in; `None` on Home and at a view's top.
    here: Option<Scope>,
    page: usize,
    cache: SearchCache,
    all: Button,
    current: Button,
    keyboard: Keyboard,
}

impl SearchSession {
    /// Focus, keyboard and scope buttons, for `NormalVisual`.
    fn visual_state(&self) -> (bool, bool, bool, bool, bool) {
        let all = matches!(self.scope, Scope::All);
        (self.field.focused, self.keyboard.visible, self.all.is_pressed(), self.current.is_pressed(), all)
    }
}

/// What a touch on Home, Library or Search changed, compared before and
/// after it (see `Books::normal_visual_state`).
#[derive(PartialEq)]
struct NormalVisual {
    /// The top bar's and Library header's icon buttons, pressed.
    header: [bool; 10],
    browse: bool,
    home: [bool; 6],
    scanning: bool,
    overlay: bool,
    selection: Option<(bool, usize, [bool; 5])>,
    search: Option<(bool, bool, bool, bool, bool)>,
    pager: (usize, usize, bool, bool, bool),
    grid: Option<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Target {
    Book(String),
    Folder(PathBuf),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BookAction {
    Open,
    Details,
    Synopsis,
    MarkFinished,
    MarkUnfinished,
    MarkDidNotFinish,
    PinToHome,
    UnpinFromHome,
    RemoveFromHome,
    Select,
    Move,
    Delete,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FolderAction {
    Open,
    Details,
    Search,
    MarkAll(bool),
    Select,
    Move,
    NewFolder,
    Rename,
    Delete,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum GroupAction {
    Open,
    MarkAll(bool),
    Search,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum MenuTarget {
    Book(String, Vec<BookAction>),
    Folder(PathBuf, Vec<FolderAction>),
    Group(String, Option<String>, Vec<GroupAction>),
}

/// A menu or sheet over Home, Library or Search; one at a time, and it
/// takes every touch until it closes.
// Books holds one, so the variants' sizes don't matter.
#[allow(clippy::large_enum_variant)]
enum Overlay {
    /// A book's, folder's or group's menu.
    Menu(MenuTarget, PopupMenu),
    Sort(PopupMenu),
    Browse(PopupMenu),
    /// Which catalogue to open, when several exist.
    Catalogs(Vec<crate::store::Catalog>, PopupMenu),
    Jump(PageJump),
    Details(Details),
    /// A book's synopsis, opened from its menu.
    Synopsis(StyledSheet),
    Confirm(ConfirmDelete<ConfirmRequest>),
    Clash(ClashSheet),
    Name(NameSheet),
    Offer(OfferSheet),
    Crash(CrashSheet),
}

/// The books currently shown in the grid: Home holds its summary's copies,
/// while Library and Search index `Books::index.books` without cloning.
///
/// Any write to `Books::index` clears `Indexed` via [`ShownBooks::clear_indexed`]
/// so stale positions are never read before `refresh()` rebuilds them.
enum ShownBooks {
    Home(Vec<Book>),
    Indexed(Vec<usize>),
}

impl Default for ShownBooks {
    fn default() -> Self {
        Self::Home(Vec::new())
    }
}

impl ShownBooks {
    fn len(&self) -> usize {
        match self {
            Self::Home(books) => books.len(),
            Self::Indexed(indices) => indices.len(),
        }
    }
    fn is_empty(&self) -> bool {
        self.len() == 0
    }
    fn clear_indexed(&mut self) {
        if let Self::Indexed(indices) = self {
            indices.clear();
        }
    }
    fn get<'a>(&'a self, index: &'a [Book], i: usize) -> Option<&'a Book> {
        match self {
            Self::Home(books) => books.get(i),
            Self::Indexed(indices) => indices.get(i).and_then(|&idx| index.get(idx)),
        }
    }
    fn iter<'a>(&'a self, index: &'a [Book]) -> impl DoubleEndedIterator<Item = &'a Book> + 'a {
        (0..self.len()).filter_map(move |i| self.get(index, i))
    }
}

pub struct Books {
    screen: Rect,
    worker: Rc<Worker>,
    library: LibraryWorker,
    store: Store,
    l10n: L10n,
    roots: Vec<PathBuf>,
    /// `Store::settings_saves` when `roots` was last checked.
    settings_seen: u64,
    /// The index Books shows, shared so a screen opened over Books
    /// (Settings) can read the same snapshot without cloning it.
    index: Arc<LibraryIndex>,
    browsing_ready: bool,
    home_active: bool,
    home: Summary,
    pending_home: Option<Summary>,
    pending_home_revision: u64,
    books: ShownBooks,
    /// Shared with the library worker, which builds it (see `use_collections`).
    collections: Arc<Collections>,
    /// Preview picks for folder tiles shown so far.
    previews: Previews,
    /// What folder tiles show; changes when Settings closes.
    folder_preview: FolderPreview,
    /// The order of books in the library and search.
    sort: Sort,
    /// Series numbers on covers (Settings → Library).
    series_badges: bool,
    /// Format tags on non-EPUB books (Settings → Library → Covers).
    format_tags: bool,
    /// How progress bars look (Settings → Library → Progress bars).
    progress: progress::Look,
    /// Show Recent books / Start reading on Home (Settings → Library → Home).
    home_recent_books: bool,
    /// What the Continue reading card shows (Settings → Library → Home).
    home_card: crate::home_card::HomeCard,
    /// The saved synopsis excerpt for the card (`home-synopsis.json`),
    /// loaded at startup so Home's first frame can show it.
    home_synopsis: Option<crate::store::Synopsis>,
    /// The synopsis read running on its thread; one at a time.
    synopsis_read: Option<synopsis::Read>,
    /// Show the Reading stats card on Home (Settings → Library → Home).
    home_reading_stats: bool,
    /// Tiles or rows in Library and Search, chosen in the sort menu.
    view: LibraryView,
    /// Every book's key in `sort`; cleared with preview picks.
    sort_keys: sort::Keys,
    folders: Vec<PathBuf>,
    /// Names two top-level `folders` share; those tiles and rows show their
    /// parent. Set with `folders`. Folders inside a folder share its parent,
    /// already shown in the path row, so this is empty there.
    shared_names: HashSet<String>,
    /// The page or what it shows changed since the neighbouring pages'
    /// covers were last handed to the prefetcher (set by `prioritize`).
    neighbours_due: bool,
    /// The worker's groups for `index` (see `use_collections`); built
    /// here when needed if it couldn't send them.
    groups: Option<Arc<Groups>>,
    /// The Status view's groups, built here from `states`; dropped when a
    /// state or the index changes.
    status_groups: Option<Arc<Groups>>,
    /// The warm-up that asks the worker for every reading state (for Status
    /// or a large list), by its `warm_seq`; None when none is under way.
    states_seq: Option<u64>,
    /// Groups or series sub-folders shown in a view of groups, where
    /// `folders` go in Folders.
    tiles: Vec<GroupTile>,
    navigation: Navigation,
    /// Navigation changed since it was last sent to the writer; see `persist_navigation`.
    navigation_unsaved: bool,
    /// A page of the List view or a folder shown without a flash since the
    /// app last asked (`Screen::take_page_change`).
    page_changed: bool,
    /// Sort or view changed since they were last sent to the writer; see `persist_navigation`.
    choices_unsaved: bool,
    navigation_writer: NavigationWriter,
    navigation_error: Option<(std::time::Instant, String)>,
    home_action: IconButton,
    back: IconButton,
    new_folder: IconButton,
    /// Opens the sort menu, in the Library folder header and the Search header.
    sort_button: IconButton,
    /// Browse by: the button in the Library header.
    browse_rect: Rect,
    browse_press: Press,
    path_rect: Rect,
    path_press: Press,
    states: HashMap<String, BookState>,
    /// True once every saved record in `books/` has been loaded, so ids absent
    /// from `states` are known to have default state without storing them.
    states_loaded: bool,
    /// `Store::bulk_saves` when `states` was last known current: the
    /// KOReader import in Settings writes many states at once.
    bulk_saves_seen: u64,
    fonts: Vec<FontFace>,
    title_rect: Rect,
    battery_rect: Rect,
    /// Tapping the battery opens the Top Drawer.
    battery_press: Press,
    exit: IconButton,
    search_action: IconButton,
    rescan_action: IconButton,
    settings_action: IconButton,
    /// Opens Wi-Fi transfer ("Add books over Wi-Fi").
    transfer_action: IconButton,
    /// Opens a catalogue (or the chooser, with several); shown only while
    /// a catalogue exists, just left of Wi-Fi transfer.
    catalogs_action: IconButton,
    /// Whether any catalogue exists, as last laid out (see `has_catalogs`).
    has_catalogs: bool,
    /// `Store::catalog_saves` when `has_catalogs` was last checked.
    catalogs_seen: u64,
    search: Option<SearchSession>,
    grid: Grid,
    pager: Pager,
    header: Rect,
    home_view: HomeView,
    /// The one menu or sheet open over Home, Library or Search.
    overlay: Option<Overlay>,
    selection: Option<Selection>,
    carry: Option<Carry>,
    /// Edits after a publication's revision are replayed in order. Acknowledged
    /// publications are never patched twice, including rename chains and reuse.
    changes: Vec<(u64, PathChange)>,
    /// Worker revisions behind the applied index and the newest worker Home.
    /// Edits at or below both are acknowledged and dropped from `changes`.
    index_revision: u64,
    worker_home_revision: u64,
    touching: bool,
    pending: Option<Snapshot>,
    /// `opened.json` changed in the background while browsing; consumed in `apply_pending`.
    pending_opened: bool,
    scanning: bool,
    /// Delayed animated dots for `"Finding books…"` / `"Finding your books…"`.
    scanning_dots: BusyDots,
    working: bool,
    /// Library folders, text-file rules, or a manual rescan invalidated Home's
    /// cached Library card counts until the new scan finishes.
    library_counts_scanning: bool,
    /// The folders of the last finished scan (`LibraryWorker::scanned`).
    scanned: Option<Vec<PathBuf>>,
    /// The manual rescan whose finished pass toasts, by [`library::worker::Status::rescan`].
    manual_rescan: Option<u64>,
    /// The rescan a wake asked for, by [`library::worker::Status::rescan`],
    /// with the errors already shown then: its pass doesn't toast them again.
    wake_rescan: Option<(u64, Vec<String>)>,
    /// Search's folded fields, kept between searches and updated per book.
    search_cache: SearchCache,
    errors: Vec<String>,
    /// The library folders the last finished scan couldn't find
    /// (`library::worker::Status::missing`).
    missing_roots: Vec<PathBuf>,
    thumbnails: Thumbnails,
    reader: Option<Reader>,
    /// Picks each sleep picture.
    sleep_chooser: sleep::Chooser,
    /// The picture shown in order this sleep, saved once it's on the panel.
    sleep_shown: Option<String>,
    /// The open book's file, checked when a screen over the book closes
    /// (Wi-Fi transfer can delete it).
    reader_path: Option<PathBuf>,
    generation: u64,
    engine_error: Option<String>,
    // The update notice on Home and the dot on the Settings icon.
    updates: Arc<crate::update::Updates>,
    /// `Updates::revision` when the notice and dot were last taken.
    update_revision: u64,
    /// The update Home's notice offers, and the file it comes from, if any.
    notice: Option<(Offer, Option<Arc<crate::update::FileOffer>>)>,
    /// An update is available, even if skipped or postponed.
    update_dot: bool,
    /// Unseen crash report from the previous run, shown in Home's notice spot.
    crash_notice: Option<crate::report::CrashNotice>,
    /// Background pre-layout should run at the next idle moment: set on start,
    /// on returning from a book, on settings and library changes and on sleep.
    prelayout_due: bool,
    /// The last touch, for the idle delay.
    last_input: std::time::Instant,
    /// Home should prepare the library's first page in the background at the
    /// next idle moment: set on start and on coming back from a book.
    warm_due: bool,
    /// Bumped for each warm-up request and on actions that invalidate it.
    warm_seq: u64,
    /// Sequence for finished-state batches, and the requests awaiting replies.
    /// Replies arrive in this order; stale or duplicate ones are ignored.
    mark_seq: u64,
    pending_marks: VecDeque<u64>,
    /// A book's reading stats reset running on its thread, and the book.
    stats_reset: Option<std::sync::mpsc::Receiver<anyhow::Result<()>>>,
    stats_reset_book: String,
    /// Sequence for recursive counts and deletes, and the requests awaiting replies.
    delete_seq: u64,
    pending_deletes: VecDeque<u64>,
    /// Until when a count's reply waits in the queue (`COUNT_SETTLE`).
    count_held_until: Option<std::time::Instant>,
    /// Book ids whose reading state changed or was deleted since the last warm
    /// request, so off-thread reads never overwrite newer writes.
    warm_touched: HashSet<String>,
    /// True when the opened order was invalidated since the last warm request.
    opened_touched: bool,
}
impl Books {
    pub fn new(t: &Theme, screen: Rect, worker: Rc<Worker>) -> Self {
        Self::with_store(t, screen, worker, Store::new())
    }
    /// Screens sharing one Store also share its dictionary service.
    pub fn with_store(t: &Theme, screen: Rect, worker: Rc<Worker>, store: Store) -> Self {
        Self::with_library(t, screen, worker, store, None)
    }
    /// [`Books::with_store`]'s setup with the library worker supplied by the
    /// caller, so tests can pass `LibraryWorker::stub` and run without the
    /// background thread; `None` starts the real worker where `with_store`
    /// always has.
    fn with_library(t: &Theme, screen: Rect, worker: Rc<Worker>, store: Store, library: Option<LibraryWorker>) -> Self {
        let l10n = store.l10n();
        let roots = store.library_folders();
        let settings_seen = store.settings_saves();
        let bulk_saves_seen = store.bulk_saves();
        let settings = store.settings();
        let started = std::time::Instant::now();
        let home = store.home_summary();
        log::info!(
            "startup stage: Home summary books={} valid={} elapsed_us={}",
            home.as_ref().map_or(0, |summary| summary.books.len()),
            home.is_some(),
            started.elapsed().as_micros()
        );
        let mut home = home.unwrap_or_default();
        let library_counts_scanning = home.library_counts_stale(&settings.library_scope(&roots));
        if library_counts_scanning {
            home.set_library_counts((0, 0, 0));
        }
        let t_nav = std::time::Instant::now();
        let navigation = store.navigation();
        let nav_us = t_nav.elapsed().as_micros();
        let t_lib = std::time::Instant::now();
        let library = library.unwrap_or_else(|| store.library_worker(worker.waker()));
        let worker_us = t_lib.elapsed().as_micros();
        let navigation_writer = NavigationWriter::new(store.clone(), worker.waker());
        // Loaded before the first layout: the stacked card reserves the
        // excerpt's lines from the first frame.
        let home_synopsis = store.home_synopsis();
        let cy = t.top_bar / 2;
        let narrow = screen.w < t.mm(100.0);
        // Read before the tray is placed: on a narrow screen the Catalogs
        // icon also tightens Exit's gap (see the catalogs block below).
        let has_catalogs = store.has_catalogs();
        let catalogs_seen = store.catalog_saves();
        let narrow_catalogs = narrow && has_catalogs;
        let (group_step, exit_step) = if narrow_catalogs {
            (t.mm(10.0), t.target)
        } else if narrow {
            (t.mm(10.0), t.mm(10.0))
        } else {
            (t.mm(12.2), t.mm(10.5))
        };
        let mut exit = IconButton::new(Icon::Exit);
        let exit_cx = screen.right() - t.margin - t.icon / 2;
        exit.place_at(Point::new(exit_cx, cy), t);
        let mut settings_action = IconButton::new(Icon::Settings);
        let settings_cx = exit_cx - exit_step;
        settings_action.place_at(Point::new(settings_cx, cy), t);
        let mut transfer_action = IconButton::new(Icon::Transfer);
        let transfer_cx = settings_cx - t.target;
        transfer_action.place_at(Point::new(transfer_cx, cy), t);
        let mut rescan_action = IconButton::new(Icon::Refresh);
        let refresh_cx = transfer_cx - group_step;
        rescan_action.place_at(Point::new(refresh_cx, cy), t);
        let mut search_action = IconButton::new(Icon::Search);
        let search_cx = refresh_cx - t.target;
        search_action.place_at(Point::new(search_cx, cy), t);
        // The Catalogs icon sits just left of Wi-Fi transfer, under the same
        // `group_step` gap the rescan button keeps from it, so the tray
        // flows one button wider when a catalogue exists. On a narrow
        // screen the title is already as wide as it gets, so there the
        // gaps the icon adds are taken from the wider inter-group gaps and
        // the battery slot instead (see `navigation::battery_slot`).
        let mut catalogs_action = IconButton::new(Icon::Library);
        catalogs_action.enabled = has_catalogs;
        if has_catalogs && !narrow {
            let catalogs_cx = transfer_cx - group_step;
            catalogs_action.place_at(Point::new(catalogs_cx, cy), t);
            // The rest of the tray flows left by the same step, keeping
            // `t.target` between neighbours.
            rescan_action.place_at(Point::new(catalogs_cx - t.target, cy), t);
            search_action.place_at(Point::new(catalogs_cx - 2 * t.target, cy), t);
        } else if has_catalogs {
            // Narrow: rescan and Catalogs keep touch-target gaps to their
            // neighbours and to Wi-Fi transfer, whose place is kept, and
            // search follows at a touch target. The battery slot below
            // takes what the title would otherwise lose.
            let catalogs_cx = transfer_cx - t.target;
            catalogs_action.place_at(Point::new(catalogs_cx, cy), t);
            rescan_action.place_at(Point::new(catalogs_cx - t.target, cy), t);
            search_action.place_at(Point::new(catalogs_cx - 2 * t.target, cy), t);
        }
        let mut home_action = IconButton::new(Icon::Home);
        home_action.place_at(Point::new(t.margin + t.icon / 2, cy), t);
        let battery_rect = navigation::battery_slot(t, narrow, has_catalogs, search_action.rect());
        let title_rect = Rect::new(t.margin, 0, (battery_rect.x - t.margin - t.mm(2.0)).max(0), t.top_bar);
        let mut pager = Pager::new(1);
        pager.jump = true;
        pager.compact = true;
        let fonts = worker.fonts();
        // Read with the first frame: a notice saved by an earlier check is
        // drawn at once (two small files).
        let t_upd = std::time::Instant::now();
        let updates = store.updates();
        let update_status = updates.status();
        let updates_us = t_upd.elapsed().as_micros();
        let t_crash = std::time::Instant::now();
        let crash_notice = crate::report::newest_unseen_crash(&store.root());
        let crash_us = t_crash.elapsed().as_micros();
        let thumbnails = Thumbnails::new(store.clone());
        let mut s = Self {
            screen,
            worker,
            library,
            store,
            l10n,
            roots,
            settings_seen,
            index: Arc::new(LibraryIndex::default()),
            browsing_ready: false,
            home_active: true,
            home,
            pending_home: None,
            pending_home_revision: 0,
            books: ShownBooks::default(),
            collections: Arc::default(),
            previews: Previews::default(),
            folder_preview: settings.folder_preview,
            sort: settings.library_sort,
            series_badges: settings.series_badges,
            format_tags: settings.format_tags,
            progress: progress::Look::of(&settings),
            home_recent_books: settings.home_recent_books,
            home_card: settings.home_card,
            home_synopsis,
            synopsis_read: None,
            home_reading_stats: settings.home_reading_stats,
            view: settings.library_view,
            sort_keys: sort::Keys::default(),
            folders: Vec::new(),
            shared_names: HashSet::new(),
            neighbours_due: false,
            groups: None,
            status_groups: None,
            states_seq: None,
            tiles: Vec::new(),
            navigation,
            navigation_unsaved: false,
            page_changed: false,
            choices_unsaved: false,
            navigation_writer,
            navigation_error: None,
            home_action,
            back: IconButton::new(Icon::ArrowLeft),
            new_folder: IconButton::new(Icon::FolderPlus),
            sort_button: IconButton::new(Icon::Sort),
            browse_rect: Rect::default(),
            browse_press: Press::default(),
            path_rect: Rect::default(),
            path_press: Press::default(),
            states: HashMap::new(),
            states_loaded: false,
            bulk_saves_seen,
            fonts,
            title_rect,
            battery_rect,
            battery_press: Press::default(),
            exit,
            search_action,
            rescan_action,
            settings_action,
            transfer_action,
            catalogs_action,
            has_catalogs,
            catalogs_seen,
            search: None,
            grid: Grid::new(0, 4, 3),
            pager,
            header: Rect::default(),
            home_view: HomeView::new(l10n),
            overlay: None,
            selection: None,
            carry: None,
            changes: Vec::new(),
            index_revision: 0,
            worker_home_revision: 0,
            touching: false,
            pending: None,
            pending_opened: false,
            scanning: true,
            scanning_dots: BusyDots::default(),
            working: true,
            library_counts_scanning,
            scanned: None,
            manual_rescan: None,
            wake_rescan: None,
            search_cache: SearchCache::default(),
            errors: Vec::new(),
            missing_roots: Vec::new(),
            thumbnails,
            reader: None,
            sleep_chooser: sleep::Chooser::default(),
            sleep_shown: None,
            reader_path: None,
            generation: 0,
            engine_error: None,
            notice: update_status.notice_with_file().map(|(offer, file)| (offer.clone(), file)),
            update_dot: update_status.update().is_some(),
            update_revision: update_status.revision,
            updates,
            crash_notice,
            prelayout_due: true,
            last_input: std::time::Instant::now(),
            warm_due: true,
            warm_seq: 0,
            mark_seq: 0,
            pending_marks: VecDeque::new(),
            stats_reset: None,
            stats_reset_book: String::new(),
            delete_seq: 0,
            pending_deletes: VecDeque::new(),
            count_held_until: None,
            warm_touched: HashSet::new(),
            opened_touched: false,
        };
        s.pager.page = s.navigation.page();
        s.reload_stats_card();
        let t_ref = std::time::Instant::now();
        s.refresh(t);
        s.sync_scanning_dots(std::time::Instant::now());
        let refresh_us = t_ref.elapsed().as_micros();
        let t_pre = std::time::Instant::now();
        if s.is_home() {
            let covers = s.home_covers(t);
            s.thumbnails.prefetch(covers);
        }
        let prefetch_us = t_pre.elapsed().as_micros();
        log::debug!(
            "startup stage: books init nav_us={nav_us} worker_us={worker_us} updates_us={updates_us} crash_us={crash_us} refresh_us={refresh_us} prefetch_us={prefetch_us}"
        );
        s.library.prepare_last_sleep_cover();
        s
    }
    fn is_home(&self) -> bool {
        self.home_active && self.search.is_none()
    }
    /// True when the active view is displaying a `"Finding books…"` or
    /// `"Finding your books…"` notice whose dots animate after 5 seconds.
    pub(super) fn showing_finding_notice(&self) -> bool {
        if self.reader.is_some() || self.search.is_some() || self.overlay.is_some() {
            return false;
        }
        if self.is_home() {
            self.home_message() == Some(HomeMessage::Finding)
        } else if self.books.is_empty() && self.folders.is_empty() && self.tiles.is_empty() {
            if self.in_groups() { self.scanning } else { self.is_top_level() && !self.missing_shown() && self.scanning }
        } else {
            false
        }
    }
    /// Keeps `scanning_dots` aligned with `showing_finding_notice()`.
    pub(super) fn sync_scanning_dots(&mut self, now: std::time::Instant) {
        if self.showing_finding_notice() {
            self.scanning_dots.ensure_started(now);
        } else {
            self.scanning_dots.stop();
        }
    }
    /// True when Library is at its top level (either the single active root or
    /// the multi-root chooser `None`).
    fn is_top_level(&self) -> bool {
        if self.in_groups() {
            return self.navigation.group.is_none();
        }
        self.navigation.folder.as_deref() == self.collections.single_root(&self.roots)
    }
    /// Library's top level is empty and a library folder is missing: it says
    /// so and offers Choose folders (Home's button) in place of an empty grid.
    pub(super) fn missing_shown(&self) -> bool {
        !self.is_home()
            && self.search.is_none()
            && !self.in_groups()
            && self.is_top_level()
            && !self.missing_roots.is_empty()
            && self.books.is_empty()
            && self.folders.is_empty()
    }
    /// `New folder` is shown inside any folder during normal browsing and
    /// Cut-and-paste carrying, hidden at the multi-root list, during
    /// multi-select and inside the read-only store books folder.
    pub(super) fn show_new_folder(&self) -> bool {
        !self.in_groups()
            && self.navigation.folder.as_deref().is_some_and(|p| !files::is_store_books_folder(p))
            && (self.selection.is_none() || self.carrying())
    }
    /// The sort button shows in Search and, like `New folder`, inside folders
    /// outside multi-select (the multi-root list holds only folders). In a
    /// view of groups it shows except inside a series, always in series
    /// order; at the top it still switches Tiles and List.
    pub(super) fn show_sort(&self) -> bool {
        let here = if self.search.is_some() {
            true
        } else if self.in_groups() {
            !self.in_series()
        } else {
            self.navigation.folder.is_some()
        };
        !self.is_home() && here && (self.selection.is_none() || self.carrying())
    }
}

#[cfg(test)]
mod tests;
