//! One catalogue open: its feeds as text rows — sections to tap into, books
//! opening a sheet with the cover, details, summary and one *Download*
//! button per readable format (or *Open* for a book already in the
//! library) — paging through the feed's entries locally
//! and through the server's *Previous* and *Next* links, Back up the
//! visited stack, and 🔍 where the server offers search. Fetches run on
//! short-lived threads through [`CatalogueClient`], at most three at a time,
//! each worker with its own mailbox so a description fetch never cancels a
//! feed fetch and a cover fetch never cancels either; only the newest
//! request's reply arrives, by generation, so a stale reply after Back is
//! dropped. Parsing and cover decoding happen on the thread; the UI gets a
//! finished [`Feed`] or a scaled cover. Downloads run on
//! [`crate::opds::downloads::Downloads`], shared through the store; opening
//! the page activates it (with the page's waker) so the cold records load on
//! its thread, and rows and the sheet follow its `Status::revision`. An
//! open catalogue holds Wi-Fi in Automatic mode, like an open Wikipedia
//! tab, dropping the hold on sleep and taking it again on wake; with
//! Automatic mode off and Wi-Fi off nothing is requested and the page shows
//! lookup's Wi-Fi-off note.
//!
//! The stack keeps its parsed feeds until they would pass [`STACK_BYTES`];
//! beyond that only the URL (and the page's local list page, and its server
//! neighbours kept in the entry) is kept, and Back fetches that feed again.
//! Turning the screen goes back to the Library: the page is not in
//! `RelayoutState`.
mod sheet;
mod worker;

use std::sync::Arc;
use std::time::Instant;

use crate::geom::Rect;
use crate::gfx::{HAlign, Icon};
use crate::i18n::L10n;
use crate::opds::downloads::{Download, Downloads, Key, Status};
use crate::opds::feed::{Access, Acquisition, ENTRY_LIMIT, Entry, EntryKind, Feed, Search};
use crate::opds::opensearch::Template;
use crate::platform::wifi::Hold;
use crate::platform::{KeyAction, TextInput, Waker};
use crate::screens::{Action, EventCx, Screen};
use crate::store::{Catalog as SavedCatalog, Store};
use crate::ui::gesture::{Direction, Gesture};
use crate::ui::theme::{INK2, Theme};
use crate::ui::widget::DrawCx;
use crate::ui::widgets::{Button, ButtonKind, IconButton, Keyboard, List, ListEvent, Pager, TextField, TopBar};

use sheet::{BookSheet, BookState, SheetChoice, format_list, state_line};
pub use worker::FetchFail;
use worker::{Ask, Got, Service, Worker};

/// The cover slot in the book sheet, on a monochrome screen.
const COVER_W: u32 = crate::library::covers::WIDTH;
/// The cover slot's height, shared by the sheet and cover decoding.
const COVER_H: u32 = crate::library::covers::HEIGHT;
/// The most parsed-feed bytes the Back stack keeps: titles, entries and the
/// links they retain, as the plan counts them.
const STACK_BYTES: usize = 2 * 1024 * 1024;

/// One visited feed: its parsed form while the stack can keep it, else only
/// its URL and neighbours, so Back fetches it again. `page` is the local
/// list page within the feed, kept either way. The feed is an `Arc` shared
/// with the shown page, so showing and caching never clone it; a description
/// reply that resolves the feed's search replaces both with a fresh `Arc`.
#[derive(Clone)]
struct Visited {
    url: String,
    feed: Option<Arc<Feed>>,
    page: usize,
    /// The server neighbours, kept when the feed itself is shed.
    previous: Option<String>,
    next: Option<String>,
}

impl Visited {
    fn new(url: String) -> Self {
        Self { url, feed: None, page: 0, previous: None, next: None }
    }

    fn bytes(&self) -> usize {
        self.feed.as_ref().map_or(0, |feed| feed_bytes(feed))
    }

    fn record(&mut self, feed: &Arc<Feed>) {
        self.previous = feed.previous.clone();
        self.next = feed.next.clone();
        self.feed = Some(feed.clone());
    }
}

/// The bytes a parsed feed retains: titles, authors, summaries and every
/// retained link's href (the plan's counting rule), plus the `Vec` storage
/// behind them (capacity, not length: a vector that grew then shrank still
/// holds its allocation) and each entry's own storage.
fn feed_bytes(feed: &Feed) -> usize {
    let mut bytes = std::mem::size_of::<Feed>();
    bytes += feed.title.len();
    bytes += feed.next.as_deref().map_or(0, str::len);
    bytes += feed.previous.as_deref().map_or(0, str::len);
    bytes += feed.up.as_deref().map_or(0, str::len);
    bytes += feed.start.as_deref().map_or(0, str::len);
    bytes += match &feed.search {
        Some(Search::Template(t)) => t.as_str().len() + std::mem::size_of::<Template>(),
        Some(Search::Description(u)) => u.capacity(),
        None => 0,
    };
    bytes += feed.entries.capacity() * std::mem::size_of::<Entry>();
    for entry in &feed.entries {
        bytes += std::mem::size_of::<Entry>();
        bytes += entry.id.capacity() + entry.title.capacity();
        bytes += entry.summary.as_deref().map_or(0, str::len);
        bytes += entry.series.as_deref().map_or(0, str::len);
        bytes += entry.language.as_deref().map_or(0, str::len);
        bytes += entry.cover.as_deref().map_or(0, str::len);
        bytes += entry.thumbnail.as_deref().map_or(0, str::len);
        bytes += entry.authors.capacity() * std::mem::size_of::<String>();
        for author in &entry.authors {
            bytes += author.capacity();
        }
        match &entry.kind {
            EntryKind::Navigation { href } => bytes += href.capacity(),
            EntryKind::Publication { acquisitions } => {
                bytes += acquisitions.capacity() * std::mem::size_of::<Acquisition>();
                for acquisition in acquisitions {
                    bytes += std::mem::size_of::<Acquisition>();
                    bytes += acquisition.href.capacity();
                    bytes += acquisition.title.as_deref().map_or(0, str::len);
                }
            }
        }
    }
    bytes
}

/// What the page shows: the feed loading, its rows, or its failure. The feed
/// is the stack top's `Arc`, shared with the cache rather than cloned; a
/// description reply replaces both with a fresh `Arc`.
#[derive(Clone, Debug)]
enum Showing {
    Loading,
    Feed(Arc<Feed>),
    Failed(FetchFail),
}

/// Search's field and keyboard, while the keyboard is up.
struct SearchBox {
    field: TextField,
    keyboard: Keyboard,
}

/// Search's state. With a template 🔍 opens the keyboard at once
/// (`Searching`); with only a description it fetches that description
/// first (`Awaiting`, by request id), opening the keyboard when a usable
/// template lands and keeping a *Try again* note (`Failed`) when the
/// fetch fails. A description yielding no template hides 🔍 and returns
/// to `Idle`, as do Back and any fetch for another feed.
enum SearchState {
    Idle,
    Awaiting(u64),
    Failed(FetchFail),
    Searching(SearchBox),
}

impl SearchState {
    fn is_searching(&self) -> bool {
        matches!(self, SearchState::Searching(_))
    }

    fn search_box(&self) -> Option<&SearchBox> {
        match self {
            SearchState::Searching(search) => Some(search),
            _ => None,
        }
    }

    fn search_box_mut(&mut self) -> Option<&mut SearchBox> {
        match self {
            SearchState::Searching(search) => Some(search),
            _ => None,
        }
    }
}

/// The catalogue page. `new` opens the catalogue's own address; sections
/// and searches push a feed, while paging replaces the current feed.
pub struct Catalog {
    screen: Rect,
    /// Kept for the keyboard's layouts and language when 🔍 opens.
    store: Store,
    service: Arc<Service>,
    feeds: Worker,
    descriptions: Worker,
    covers: Worker,
    /// The catalogue whose page this is (its id keys downloads).
    catalog_id: String,
    /// Book downloads, shared through the store.
    downloads: Arc<Downloads>,
    /// The last [`Status`] revision the rows and sheet were laid out
    /// for; the page refreshes when it moves.
    seen_revision: u64,
    /// The visited stack, bottom first; the last is showing.
    stack: Vec<Visited>,
    showing: Showing,
    /// The in-flight feed request's id.
    pending_feed: Option<u64>,
    /// A cover fetch in flight for the open sheet, if any.
    pending_cover: Option<u64>,
    /// Search's state (see [`SearchState`]).
    search_state: SearchState,
    /// The feed the rows were built for, and the language they were
    /// built in: `place` rebuilds the rows only when either changes,
    /// so paging and layout never re-strip the feed's HTML summaries.
    rows_feed: Option<Arc<Feed>>,
    rows_l10n: Option<L10n>,
    #[cfg(test)]
    row_rebuilds: usize,
    /// The book sheet, while a book is open.
    sheet: Option<BookSheet>,
    top: TopBar,
    search_button: IconButton,
    list: List,
    list_rect: Rect,
    /// The local paging of the showing feed's entries.
    pager: Pager,
    prev_button: Button,
    next_button: Button,
    retry_button: Button,
    /// *Try again* for a failed OpenSearch description fetch, beside the
    /// note under the rows.
    search_retry_button: Button,
    /// The Wi-Fi hold while the page is open (dropped on sleep).
    hold: Option<Hold>,
    /// The waker the workers and downloads wake the page with.
    waker: Waker,
}

impl Catalog {
    pub fn new(t: &Theme, screen: Rect, store: Store, waker: Waker, catalog: SavedCatalog) -> Self {
        let service = Service::new(&store, &catalog);
        Self::with_service(t, screen, store, waker, service, catalog)
    }

    fn with_service(
        t: &Theme,
        screen: Rect,
        store: Store,
        waker: Waker,
        service: Arc<Service>,
        catalog: SavedCatalog,
    ) -> Self {
        Self::with_downloads(t, screen, store, waker, service, catalog, None)
    }

    fn with_downloads(
        t: &Theme,
        screen: Rect,
        store: Store,
        waker: Waker,
        service: Arc<Service>,
        catalog: SavedCatalog,
        downloads: Option<Arc<Downloads>>,
    ) -> Self {
        let l10n = store.l10n();
        let mut top = TopBar::new(catalog.name.clone(), true);
        if top.title.trim().is_empty() {
            top.title = catalog.url.clone();
        }
        top.place(screen, t);
        let downloads = downloads.unwrap_or_else(|| store.catalog_downloads());
        let seen_revision = downloads.revision();
        let covers = Worker::new(service.clone(), waker.clone());
        let mut this = Self {
            screen,
            store,
            service: service.clone(),
            feeds: Worker::new(service.clone(), waker.clone()),
            descriptions: Worker::new(service, waker.clone()),
            covers,
            catalog_id: catalog.id.clone(),
            downloads: downloads.clone(),
            seen_revision,
            stack: vec![Visited::new(catalog.url.trim().to_owned())],
            showing: Showing::Loading,
            pending_feed: None,
            pending_cover: None,
            search_state: SearchState::Idle,
            rows_feed: None,
            rows_l10n: None,
            #[cfg(test)]
            row_rebuilds: 0,
            sheet: None,
            top,
            search_button: IconButton::new(Icon::Search),
            list: List::new(Vec::new()),
            list_rect: Rect::default(),
            pager: Pager::new(1),
            prev_button: Button::new(l10n.t("catalog-prev"), ButtonKind::Secondary),
            next_button: Button::new(l10n.t("catalog-next"), ButtonKind::Secondary),
            retry_button: Button::new(l10n.t("common-try-again"), ButtonKind::Primary),
            search_retry_button: Button::new(l10n.t("common-try-again"), ButtonKind::Secondary),
            hold: None,
            waker: waker.clone(),
        };
        // The cold records load on the download thread, woken here.
        downloads.activate(&waker);
        this.hold = this.service.hold_wifi();
        this.place(t);
        this.fetch_top(t);
        this
    }

    /// Places the top bar (with 🔍 when the showing feed offers search),
    /// the rows, and the footer: the local pager, and *Previous*/*Next*
    /// where the server links them.
    fn place(&mut self, t: &Theme) {
        // The title is the showing feed's, else the catalogue's.
        if let Showing::Feed(feed) = &self.showing
            && !feed.title.trim().is_empty()
        {
            self.top.title = feed.title.clone();
        }
        self.top.place(self.screen, t);
        let show_search = self.searchable() && !self.search_state.is_searching();
        self.top.trailing = if show_search { t.target + t.mm(2.0) } else { 0 };
        self.top.place(self.screen, t);
        let search_rect =
            Rect::new(self.top.rect().right() - t.margin - t.target, self.top.rect().y, t.target, self.top.rect().h);
        self.search_button.place(search_rect);
        self.search_button.enabled = show_search;
        // Lay out the footer from the bottom up: server controls, local
        // pager, then any notices. Only the remaining space holds entries.
        let below = self.screen.split_top(t.top_bar).1;
        let content = below.inset_xy(t.margin, 0);
        let footer_visible = matches!(self.showing, Showing::Feed(_)) && !self.search_state.is_searching();
        let footer_y = below.bottom() - t.margin - t.button_h;
        let footer_h = if footer_visible { t.button_h + t.mm(2.0) } else { 0 };
        if footer_visible {
            let btn_w = (content.w / 3).max(t.mm(28.0)).min(content.w);
            self.prev_button.place(Rect::new(content.x, footer_y, btn_w, t.button_h), t);
            self.next_button.place(Rect::new(content.right() - btn_w, footer_y, btn_w, t.button_h), t);
        }
        self.retry_button.place(
            Rect::new(content.x + (content.w - t.mm(40.0)) / 2, footer_y, t.mm(40.0).min(content.w), t.button_h),
            t,
        );
        let (list_top, list_bottom) = if let SearchState::Searching(search) = &mut self.search_state {
            // Below the search field, above the keyboard.
            let gap = t.mm(2.0);
            let field = Rect::new(content.x, below.y + gap, content.w, t.target);
            search.field.place(field);
            search.keyboard.place(self.screen, t);
            (field.bottom() + gap, search.keyboard.rect().y)
        } else {
            (below.y, below.bottom() - t.margin - footer_h)
        };
        let gap = t.mm(2.0);
        let truncated_h = if matches!(&self.showing, Showing::Feed(feed) if feed.truncated) { t.row + gap } else { 0 };
        let retry_h = if matches!(self.search_state, SearchState::Failed(_)) { t.button_h + gap } else { 0 };
        let mut rows_bottom = list_bottom - truncated_h - retry_h;
        let pager_h = t.mm(11.0);
        // Whether the entries paginate locally decides if the pager row
        // is reserved — but that is counted from the rows' height, which
        // the reservation itself shrinks. Measure once with the space
        // reserved, so the page count is final the first time and the
        // wanted page is never clamped by a preliminary taller height.
        let pager_reserved = footer_visible && {
            let per_page = ((rows_bottom - gap - pager_h - list_top).max(0) / t.row2.max(1)).max(1) as usize;
            self.entry_count() > per_page
        };
        if pager_reserved {
            self.pager.place(Rect::new(content.x, list_bottom - pager_h, content.w, pager_h), t);
            rows_bottom -= pager_h + gap;
        }
        self.list_rect = Rect::new(below.x, list_top, below.w, (rows_bottom - list_top).max(0));
        if self.rows_stale() {
            self.rebuild_rows();
        }
        if matches!(self.search_state, SearchState::Failed(_)) {
            let note_y = self.list_rect.bottom() + gap + truncated_h;
            let btn_w = t.mm(40.0).min(content.w);
            self.search_retry_button.place(Rect::new(content.x, note_y, btn_w, t.button_h), t);
        }
        self.list.place(self.list_rect, t.row2, t.margin);
        self.pager.set(self.list.page, self.list.paging().pages());
        self.list.page = self.pager.page;
    }

    fn entry_count(&self) -> usize {
        match &self.showing {
            Showing::Feed(feed) => feed.entries.len(),
            _ => 0,
        }
    }

    /// Whether 🔍 shows: the showing feed carries a search template, or a
    /// description still to fetch (which resolves on first tap). A template
    /// whose URL can't be built hides it too.
    fn searchable(&self) -> bool {
        match (&self.showing, self.template()) {
            (Showing::Feed(feed), Some(_)) => {
                let _ = feed;
                true
            }
            (Showing::Feed(feed), None) => matches!(feed.search, Some(Search::Description(_))),
            _ => false,
        }
    }

    /// The template the showing feed searches with, once a description has
    /// resolved. A direct template searches at once; one that builds no URL
    /// (an unknown required parameter) is no template.
    fn template(&self) -> Option<Template> {
        let Showing::Feed(feed) = &self.showing else { return None };
        match &feed.search {
            Some(Search::Template(t)) => t.search_url("x").map(|_| t.clone()),
            _ => None,
        }
    }

    /// Starts a fetch for the stack's top entry, replacing any in flight.
    /// The top entry's remembered list page is restored when its feed
    /// lands (`receive_feed`), so Back after a refetch and a search
    /// reached by following a link come back where the reader was.
    fn fetch_top(&mut self, t: &Theme) {
        self.feeds.cancel();
        self.descriptions.cancel();
        self.search_state = SearchState::Idle;
        self.showing = Showing::Loading;
        let url = self.stack.last().map_or_else(String::new, |top| top.url.clone());
        self.pending_feed = Some(self.feeds.request(Ask::Feed(url)));
        self.place(t);
    }

    /// Pushes `url` onto the stack and fetches it, shedding parsed feeds
    /// from the bottom first so a push never stands over the cap.
    fn push(&mut self, url: String, t: &Theme) {
        if let Some(top) = self.stack.last_mut() {
            top.page = self.list.page;
        }
        self.stack.push(Visited::new(url));
        self.shed();
        self.fetch_top(t);
    }

    /// Drops parsed feeds from the bottom of the stack until they fit
    /// [`STACK_BYTES`] again, keeping their URLs and list pages. The top
    /// (showing) entry is never shed.
    fn shed(&mut self) {
        let mut total: usize = self.stack.iter().map(Visited::bytes).sum();
        let mut i = 0;
        while total > STACK_BYTES && i + 1 < self.stack.len() {
            if self.stack[i].feed.is_some() {
                total -= self.stack[i].bytes();
                self.stack[i].feed = None;
            }
            i += 1;
        }
    }

    /// Back: pop the stack. Inside the cap the popped-to feed shows as it
    /// was, with no refetch; beyond it, its URL is fetched again. At the
    /// bottom, Back leaves the catalogue.
    fn back(&mut self, t: &Theme) -> Action {
        self.search_state = SearchState::Idle;
        self.feeds.cancel();
        self.descriptions.cancel();
        self.pending_feed = None;
        if self.stack.len() <= 1 {
            return Action::Pop;
        }
        self.stack.pop();
        match self.stack.last().and_then(|top| top.feed.clone()) {
            Some(feed) => {
                let page = self.stack.last().map_or(0, |top| top.page);
                self.showing = Showing::Feed(feed);
                self.list.page = page;
                self.pager.page = page;
                self.place(t);
                Action::None
            }
            None => {
                self.fetch_top(t);
                Action::None
            }
        }
    }

    /// Server pages belong to the same list, so Back skips them.
    fn change_page(&mut self, url: String, t: &Theme) {
        if let Some(top) = self.stack.last_mut() {
            *top = Visited::new(url);
            self.fetch_top(t);
        }
    }

    /// Whether the rows must be rebuilt: the showing feed moved (by
    /// identity — a description reply swaps in a fresh `Arc`) or the
    /// language did, or rows from a feed still stand while no feed
    /// shows. Download values are not part of this: `update_row_values`
    /// keeps them fresh without a rebuild.
    fn rows_stale(&self) -> bool {
        match &self.showing {
            Showing::Feed(feed) => {
                !(self.rows_feed.as_ref().is_some_and(|built| Arc::ptr_eq(built, feed))
                    && self.rows_l10n == Some(self.store.l10n()))
            }
            _ => self.rows_feed.is_some() || !self.list.rows.is_empty(),
        }
    }

    /// Rebuilds the rows for the showing feed: sections with a chevron,
    /// books with their authors and formats — the work that strips each
    /// section summary's HTML. `place` calls this only when
    /// [`rows_stale`](Self::rows_stale), so layout and paging never redo
    /// it. A tap's index is the feed entry's. Only the label, sub and
    /// value decide a row's identity: a download-status change touches
    /// just the rows whose value moved (progress is a value), never the
    /// whole list — and never an armed touch on a row that did not change.
    fn rebuild_rows(&mut self) {
        let status = self.downloads.status();
        let l10n = self.store.l10n();
        let rows = match &self.showing {
            Showing::Feed(feed) => feed.entries.iter().map(|e| row_for(e, &self.catalog_id, &status, l10n)).collect(),
            _ => Vec::new(),
        };
        if rows.len() != self.list.rows.len() {
            self.list.cancel_press();
            self.list.rows = rows;
        } else {
            let mut moved = false;
            let mut updates: Vec<(usize, crate::ui::widgets::list::Row)> = Vec::new();
            let mut value_updates: Vec<(usize, Option<String>)> = Vec::new();
            for (i, (new, old)) in rows.iter().zip(self.list.rows.iter()).enumerate() {
                if new.label != old.label || new.sub != old.sub {
                    moved = true;
                    updates.push((i, new.clone()));
                } else if new.value != old.value {
                    value_updates.push((i, new.value.clone()));
                }
            }
            if moved {
                self.list.cancel_press();
            }
            for (i, row) in updates {
                self.list.rows[i] = row;
            }
            for (i, value) in value_updates {
                self.list.rows[i].value = value;
            }
        }
        self.rows_feed = match &self.showing {
            Showing::Feed(feed) => Some(feed.clone()),
            _ => None,
        };
        self.rows_l10n = Some(l10n);
        #[cfg(test)]
        {
            self.row_rebuilds += 1;
        }
    }

    /// Takes a download-status change in: rows and the open sheet follow
    /// the new revision. Returns whether anything changed. A progress
    /// tick updates only the rows whose value moved (and the sheet's
    /// note) — no full rebuild, and an armed touch on an unchanged row
    /// survives. The sheet's state stamps whether its in-flight job is
    /// a sample (`pending_acquisition`, set when the reader tapped);
    /// a settled job (failed, or recorded) clears that stamp, so a
    /// later failure line or retry reads as the full book again.
    fn receive_status(&mut self, t: &Theme) -> bool {
        let status = self.downloads.status();
        if status.revision == self.seen_revision {
            return false;
        }
        self.seen_revision = status.revision;
        let l10n = self.store.l10n();
        if let Some(sheet) = &mut self.sheet {
            let entry_id = sheet.entry.record_id();
            let sample = sheet
                .pending_acquisition
                .is_some_and(|a| sheet.entry.acquisitions().get(a).is_some_and(|x| x.access == Access::Sample));
            let state = BookState::from_status_sample(&status, &self.catalog_id, &entry_id, sample);
            if !matches!(state, BookState::Waiting { .. } | BookState::Working(..))
                && sheet.pending_acquisition.is_some()
                && !matches!(state, BookState::Failed(_, true))
            {
                sheet.pending_acquisition = None;
            }
            if sheet.state != state {
                sheet.set_state(state, t, l10n);
            }
        }
        if self.sheet.is_none() {
            self.update_row_values(&status, l10n);
            self.list.place(self.list_rect, t.row2, t.margin);
        } else {
            // The sheet covers the rows; keep their values fresh for
            // when it closes, without a full place.
            self.update_row_values(&status, l10n);
        }
        true
    }

    /// Updates only the rows whose download value changed under `status`
    /// (progress, waiting, in-library): no rebuild, no press cancel for
    /// rows that did not move.
    fn update_row_values(&mut self, status: &Status, l10n: L10n) {
        let Showing::Feed(feed) = &self.showing else { return };
        if feed.entries.len() != self.list.rows.len() {
            return;
        }
        for (entry, row) in feed.entries.iter().zip(self.list.rows.iter_mut()) {
            if !matches!(entry.kind, EntryKind::Publication { .. }) {
                continue;
            }
            let value = match BookState::from_status(status, &self.catalog_id, &entry.record_id()) {
                BookState::Available | BookState::Failed(..) | BookState::Gone => None,
                BookState::InLibrary => Some(l10n.t("catalog-in-library").into_owned()),
                BookState::Waiting { .. } => Some(l10n.t("catalog-state-waiting").into_owned()),
                BookState::Working(step, _) => Some(state_line(&step, l10n)),
            };
            if row.value != value {
                row.value = value;
            }
        }
    }

    /// Opens the book sheet for `entry`: its cover fetch starts (the
    /// thumbnail preferred), and the sheet follows the download status.
    fn open_sheet(&mut self, entry: &Entry, t: &Theme) {
        let url = entry.thumbnail.clone().or_else(|| entry.cover.clone());
        self.pending_cover = url.map(|u| self.covers.request(Ask::Cover(u)));
        let status = self.downloads.status();
        let l10n = self.store.l10n();
        let sheet =
            BookSheet::new(t, self.screen, entry, &self.catalog_id, &status, None, self.pending_cover.is_some(), l10n);
        self.sheet = Some(sheet);
    }

    fn close_sheet(&mut self) {
        self.sheet = None;
        self.covers.cancel();
        self.pending_cover = None;
    }

    /// Queues `entry`'s `acquisition` for download.
    fn start_download(&mut self, entry: &Entry, acquisition: usize, waker: &Waker) {
        let Some(job_entry) = entry.acquisitions().get(acquisition) else { return };
        let job = Download::from_entry(&self.catalog_id, entry, job_entry);
        self.downloads.download(job, waker);
    }

    /// A tap on the open sheet: download, cancel a queued or running
    /// download, open the downloaded book, or close.
    fn sheet_choice(&mut self, choice: SheetChoice, cx: &mut EventCx) -> Action {
        match choice {
            SheetChoice::Close => {
                self.close_sheet();
                Action::None
            }
            SheetChoice::Download(acquisition) => {
                let entry = self.sheet.as_ref().map(|s| s.entry.clone());
                if let Some(entry) = entry {
                    // Remember which acquisition is now in flight: the
                    // status keys by entry, and the sheet needs to
                    // know whether that job is a sample (see
                    // `visible_format_buttons`).
                    if let Some(sheet) = &mut self.sheet {
                        sheet.pending_acquisition = Some(acquisition);
                    }
                    let waker = self.waker.clone();
                    self.start_download(&entry, acquisition, &waker);
                }
                Action::None
            }
            SheetChoice::Repage => {
                let t = cx.theme;
                let l10n = cx.l10n;
                if let Some(sheet) = &mut self.sheet {
                    sheet.place(t, l10n);
                }
                cx.redraw();
                Action::None
            }
            SheetChoice::Cancel => {
                if let Some(sheet) = &self.sheet {
                    let key = Key { catalog: self.catalog_id.clone(), entry: sheet.entry.record_id() };
                    self.downloads.cancel(&key);
                }
                Action::None
            }
            SheetChoice::Open => self.open_downloaded(cx),
        }
    }

    /// *Open* tapped: the recorded book opens, resolved by id through
    /// the library worker's published index — never waited on, so the
    /// UI thread stays free. The published index outranks the Book
    /// this session's download cached in the status: once the worker
    /// has published, it is the library's current truth, so a book
    /// renamed or deleted since the download resolves as it stands
    /// now (the file it moved to, or gone), never as the cached copy
    /// pointed. The cached Book stands only where no index is
    /// published yet — the instant after a download, before the
    /// worker's snapshot lands — which keeps *Open* immediate there.
    ///
    /// A published index with no available book of that id means the
    /// book is gone: the sheet turns to *Gone*, says so, offers
    /// *Download* again, and the stale record is forgotten so it
    /// stops hiding the retry (its progress and its failures show).
    /// No published index and no cached book is not gone: nothing
    /// has contradicted the record yet. The screen is left waiting
    /// in *In library* with a redraw — the next published index is
    /// what `receive_status` (and any fresh *Open* tap) resolves
    /// against, and a book Books can't open pops back here with the
    /// gone toast if it truly has vanished by then.
    ///
    /// Returning the book leaves the sheet open: `App` accepts or
    /// refuses it (`App::open_downloaded` truncates the stack —
    /// disposing this page and its sheet — only on success), so a
    /// refusal, e.g. an unreadable saved state, finds the sheet as
    /// it was.
    fn open_downloaded(&mut self, cx: &mut EventCx) -> Action {
        let Some(sheet) = &self.sheet else { return Action::None };
        let t = cx.theme;
        let l10n = cx.l10n;
        let entry_id = sheet.entry.record_id();
        let status = self.downloads.status();
        let recorded = status.book(&self.catalog_id, &entry_id).map(str::to_owned);
        let published = self.store.running_library_worker().and_then(|worker| worker.current_nowait()).map(|index| {
            index.books.iter().find(|b| recorded.as_deref() == Some(b.id.as_str()) && b.available).cloned()
        });
        let is_published = published.is_some();
        let book = match recorded.as_deref() {
            Some(id) => match published {
                Some(Some(book)) => Some(book),
                Some(None) => None,
                None => status.downloaded_book(&self.catalog_id, &entry_id).cloned().filter(|b| b.id == id),
            },
            None => status.downloaded_book(&self.catalog_id, &entry_id).cloned(),
        };
        match book {
            Some(book) => Action::OpenBook(Box::new(book)),
            None if is_published => {
                // Published, and the book isn't in it: gone.
                let key = Key { catalog: self.catalog_id.clone(), entry: entry_id };
                self.downloads.forget_entry(&key);
                if let Some(sheet) = &mut self.sheet {
                    sheet.set_state(BookState::Gone, t, l10n);
                }
                cx.redraw();
                Action::None
            }
            None => {
                cx.redraw();
                Action::None
            }
        }
    }

    /// Takes a cover reply in: the sheet's picture lands, or stays the
    /// placeholder when the fetch or decode failed.
    fn receive_cover(&mut self, t: &Theme) -> bool {
        let Some((id, result)) = self.covers.receive() else { return false };
        if self.pending_cover != Some(id) {
            return false;
        }
        self.pending_cover = None;
        let cover = match result {
            Ok(Got::Cover(cover)) => cover,
            _ => None,
        };
        let Some(sheet) = &mut self.sheet else { return true };
        sheet.cover = cover;
        sheet.pending_cover = false;
        let l10n = self.store.l10n();
        sheet.place(t, l10n);
        true
    }

    /// The server neighbours of the showing feed (its own links, or the
    /// shed stack entry's kept ones).
    fn neighbours(&self) -> (bool, bool) {
        let (has_prev, has_next) = match &self.showing {
            Showing::Feed(feed) => (feed.previous.is_some(), feed.next.is_some()),
            _ => {
                let top = self.stack.last();
                (top.is_some_and(|v| v.previous.is_some()), top.is_some_and(|v| v.next.is_some()))
            }
        };
        (has_prev, has_next)
    }

    /// The server page line: *n of m* when the feed gives its total and
    /// page size, counted from its start index. Without a start index
    /// the current page is unknown, so no counter shows rather than a
    /// bogus page 1.
    fn server_counter(&self) -> Option<String> {
        let Showing::Feed(feed) = &self.showing else { return None };
        let (total, per) = (feed.total?, feed.per_page?);
        if per == 0 || total == 0 {
            return None;
        }
        let pages = total.div_ceil(per).max(1);
        if pages <= 1 {
            return None;
        }
        let start = feed.start_index?;
        let current = ((start.saturating_sub(1) / per) + 1).min(pages);
        let l10n = self.store.l10n();
        Some(l10n.fmt("pager-counter", &[("current", current.into()), ("total", pages.into())]))
    }

    /// Takes a feed reply in: a reply for a request this page no longer
    /// waits on (after Back, or a newer fetch) is stale and dropped. The
    /// stack top's remembered list page is restored, so Back after a
    /// refetch and a searched feed opened from a list come back
    /// where the reader was; a fresh push starts at page 0.
    fn receive_feed(&mut self, t: &Theme) -> bool {
        let Some((id, result)) = self.feeds.receive() else { return false };
        if self.pending_feed != Some(id) {
            return false;
        }
        self.pending_feed = None;
        match result {
            Ok(Got::Feed(feed)) => {
                let feed = Arc::new(*feed);
                let page = self.stack.last().map_or(0, |top| top.page);
                if let Some(top) = self.stack.last_mut() {
                    top.record(&feed);
                }
                self.showing = Showing::Feed(feed);
                self.list.page = page;
                self.pager.page = page;
                self.shed();
                self.place(t);
                true
            }
            Ok(_) => false,
            Err(fail) => {
                self.showing = Showing::Failed(fail);
                self.place(t);
                true
            }
        }
    }

    /// Takes a description reply in: the showing feed's search becomes its
    /// template (or none, hiding 🔍 when the description yields nothing).
    /// A network failure leaves 🔍 with a localized *Try again* note under
    /// the rows instead of silently hiding search.
    fn receive_description(&mut self, t: &Theme) -> bool {
        let Some((id, result)) = self.descriptions.receive() else { return false };
        if !matches!(self.search_state, SearchState::Awaiting(pending) if pending == id) {
            return false;
        }
        match result {
            Ok(Got::Description(template)) => {
                let applied = if let Showing::Feed(feed) = &self.showing
                    && matches!(feed.search, Some(Search::Description(_)))
                {
                    let mut fresh = (**feed).clone();
                    fresh.search = template.map(Search::Template);
                    let fresh = Arc::new(fresh);
                    self.showing = Showing::Feed(fresh.clone());
                    if let Some(top) = self.stack.last_mut() {
                        top.feed = Some(fresh);
                    }
                    true
                } else {
                    false
                };
                // The reader asked for the keyboard by tapping 🔍: a usable
                // template opens it here, where the reply lands; none
                // (🔍 hides) or an unapplied reply leaves search idle.
                if applied && self.template().is_some() {
                    self.open_search(t);
                } else {
                    self.search_state = SearchState::Idle;
                    if applied {
                        self.place(t);
                    }
                }
                true
            }
            Err(fail) => {
                self.search_state = SearchState::Failed(fail);
                self.place(t);
                true
            }
            _ => {
                self.search_state = SearchState::Idle;
                true
            }
        }
    }

    /// 🔍 tapped: with a template, the keyboard opens; with a description,
    /// it is fetched first and the keyboard opens when its template lands
    /// (or stays hidden when it yields none).
    fn ask_search(&mut self, t: &Theme, cx: &mut EventCx) {
        if self.template().is_some() {
            self.open_search(t);
            return;
        }
        let Showing::Feed(feed) = &self.showing else { return };
        let Some(Search::Description(url)) = feed.search.clone() else { return };
        if matches!(self.search_state, SearchState::Failed(_)) {
            self.search_state = SearchState::Idle;
            self.place(t);
        }
        let id = self.descriptions.request(Ask::Description(url));
        self.search_state = SearchState::Awaiting(id);
        cx.redraw();
    }

    fn open_search(&mut self, t: &Theme) {
        let l10n = self.store.l10n();
        let mut keyboard = Keyboard::new(&self.store.settings().keyboard_layouts);
        keyboard.set_submit(l10n.t("action-done"));
        keyboard.visible = true;
        let mut field = TextField::new(l10n.t("catalog-search-placeholder"));
        field.focused = true;
        self.search_state = SearchState::Searching(SearchBox { field, keyboard });
        self.place(t);
    }

    /// Submits the typed query: its URL is built from the template and
    /// pushed like any other feed. An empty query just closes the keyboard.
    fn submit_search(&mut self, t: &Theme) {
        let SearchState::Searching(search) = &self.search_state else { return };
        let query = search.field.value().trim().to_owned();
        self.search_state = SearchState::Idle;
        if query.is_empty() {
            self.place(t);
            return;
        }
        match self.template().and_then(|template| template.search_url(&query)) {
            Some(url) => self.push(url, t),
            None => self.place(t),
        }
    }

    /// A row tapped: a section pushes its feed, a book opens its sheet.
    fn tapped(&mut self, index: usize, t: &Theme) {
        let Showing::Feed(feed) = &self.showing else { return };
        let Some(entry) = feed.entries.get(index).cloned() else { return };
        if let Some(href) = entry.navigation_href() {
            self.push(href.to_owned(), t);
            return;
        }
        self.open_sheet(&entry, t);
    }

    /// The showing feed's server link for `next`.
    fn server_link(&self, next: bool) -> Option<String> {
        match &self.showing {
            Showing::Feed(feed) => {
                if next {
                    feed.next.clone()
                } else {
                    feed.previous.clone()
                }
            }
            _ => self.stack.last().and_then(|v| if next { v.next.clone() } else { v.previous.clone() }),
        }
    }
}

/// One feed entry as a row: a section (chevron, its summary as text) or a
/// book (authors and formats under its title, and its download state on
/// the right: progress while it downloads, *In library* once it has).
fn row_for(
    entry: &crate::opds::feed::Entry,
    catalog_id: &str,
    status: &Status,
    l10n: L10n,
) -> crate::ui::widgets::list::Row {
    let mut row = crate::ui::widgets::list::Row::new(entry.title.clone());
    match &entry.kind {
        EntryKind::Navigation { .. } => {
            row = row.chevron();
            if let Some(summary) = entry.summary.as_deref().map(plain_summary).filter(|s| !s.is_empty()) {
                row = row.sub(summary);
            }
        }
        EntryKind::Publication { acquisitions } => {
            let mut sub = String::new();
            if !entry.authors.is_empty() {
                sub.push_str(&entry.authors.join(", "));
            }
            let formats = format_list(acquisitions);
            if !formats.is_empty() {
                if !sub.is_empty() {
                    sub.push_str(" · ");
                }
                sub.push_str(&formats);
            }
            if !sub.is_empty() {
                row = row.sub(sub);
            }
            match BookState::from_status(status, catalog_id, &entry.record_id()) {
                BookState::Available | BookState::Failed(..) | BookState::Gone => {}
                BookState::InLibrary => {
                    row = row.value(l10n.t("catalog-in-library").into_owned());
                }
                BookState::Waiting { .. } => {
                    row = row.value(l10n.t("catalog-state-waiting").into_owned());
                }
                BookState::Working(step, _) => {
                    row = row.value(state_line(&step, l10n));
                }
            }
        }
    }
    row
}

/// The plain text of an HTML summary, for a section row's second line: the
/// full HTML is the book sheet's. Blocks' text joined, whitespace collapsed.
fn plain_summary(html: &str) -> String {
    let mut out = String::new();
    for block in crate::dictionary::html_blocks(html) {
        if !block.text.is_empty() {
            if !out.is_empty() {
                out.push(' ');
            }
            out.push_str(block.text.trim());
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

impl Screen for Catalog {
    fn name(&self) -> &'static str {
        "Catalogue"
    }

    fn draw(&mut self, cx: &mut DrawCx) {
        let t = cx.theme;
        self.top.draw(cx);
        if self.searchable() && !self.search_state.is_searching() && self.sheet.is_none() {
            self.search_button.draw(cx);
        }
        if let Some(sheet) = &mut self.sheet {
            sheet.draw(cx);
            return;
        }
        match &self.showing {
            Showing::Loading => {
                let line = Rect::new(
                    self.screen.x + t.margin,
                    self.screen.y + t.top_bar + t.mm(4.0),
                    self.screen.w - 2 * t.margin,
                    t.row,
                );
                cx.line(&cx.l10n.t("catalog-loading"), t.body.gray(INK2), line, HAlign::Left);
            }
            Showing::Feed(_) => {
                self.list.draw(cx);
            }
            Showing::Failed(fail) => {
                let line = Rect::new(
                    self.screen.x + t.margin,
                    self.screen.y + t.top_bar + t.mm(4.0),
                    self.screen.w - 2 * t.margin,
                    t.row,
                );
                cx.paragraph(&fail.message(cx.l10n), t.body.gray(INK2), line, HAlign::Left);
                self.retry_button.draw(cx);
            }
        }
        if let SearchState::Searching(search) = &self.search_state {
            search.field.draw(cx);
            if search.keyboard.visible {
                search.keyboard.draw(cx);
            }
        } else if matches!(self.showing, Showing::Feed(_)) {
            self.draw_footer(cx);
        }
    }

    fn on_gesture(&mut self, g: Gesture, cx: &mut EventCx) -> Action {
        let before = matches!(g, Gesture::Move(_)).then(|| self.visual_state());
        let action = self.gesture(g, cx);
        if before.is_none_or(|before| !matches!(action, Action::None) || self.visual_state() != before) {
            cx.redraw();
        }
        action
    }

    fn on_key(&mut self, key: KeyAction, cx: &mut EventCx) -> Action {
        cx.redraw();
        if let Some(sheet) = &mut self.sheet {
            sheet.on_key(key);
            return Action::None;
        }
        if self.search_state.is_searching() {
            // Page-turn keys do nothing while typing; the keyboard owns
            // the screen. Back is a gesture, not a key here.
            return Action::None;
        }
        if !matches!(self.showing, Showing::Feed(_)) {
            return Action::None;
        }
        match key {
            KeyAction::PageNext => {
                if let Some(page) = self.pager.on_key(key) {
                    self.list.page = page;
                } else if let Some(url) = self.server_link(true) {
                    self.change_page(url, cx.theme);
                }
            }
            KeyAction::PagePrev => {
                if let Some(page) = self.pager.on_key(key) {
                    self.list.page = page;
                } else if let Some(url) = self.server_link(false) {
                    self.change_page(url, cx.theme);
                }
            }
        }
        Action::None
    }

    fn on_text_input(&mut self, input: &TextInput, cx: &mut EventCx) -> bool {
        if !self.search_state.is_searching() {
            return false;
        }
        match input {
            TextInput::Submit => self.submit_search(cx.theme),
            TextInput::Dismiss => {
                self.search_state = SearchState::Idle;
                self.place(cx.theme);
            }
            _ => {
                if let SearchState::Searching(search) = &mut self.search_state {
                    search.field.edit(input);
                }
            }
        }
        cx.redraw();
        true
    }

    fn on_background(&mut self, cx: &mut EventCx) {
        let mut changed = self.receive_feed(cx.theme);
        changed |= self.receive_description(cx.theme);
        changed |= self.receive_cover(cx.theme);
        changed |= self.receive_status(cx.theme);
        if changed {
            cx.redraw();
        }
    }

    fn busy(&self) -> bool {
        self.pending_feed.is_some()
            || matches!(self.search_state, SearchState::Awaiting(_))
            || self.pending_cover.is_some()
    }

    fn on_sleep(&mut self) {
        self.hold = None;
    }

    fn on_wake(&mut self, _now: Instant) {
        if self.hold.is_none() {
            self.hold = self.service.hold_wifi();
        }
    }
}

impl Catalog {
    /// What shows pressed or open: the back arrow and 🔍, the open sheet,
    /// the search keyboard and its field, the list, the local pager and
    /// the footer buttons. A finger move redraws only when this moves.
    #[allow(clippy::type_complexity)]
    fn visual_state(
        &self,
    ) -> (
        bool,
        bool,
        Option<(bool, u64, Option<[bool; 2]>, bool, bool, (usize, usize, bool, bool, bool))>,
        Option<(bool, Rect, (bool, usize, bool, u8, Option<usize>), bool)>,
        (usize, Option<usize>, bool),
        (usize, usize, bool, bool, bool),
        bool,
        bool,
        bool,
        bool,
    ) {
        (
            self.top.is_pressed(),
            self.search_button.is_pressed(),
            self.sheet.as_ref().map(|sheet| sheet.visual_state()),
            self.search_state.search_box().map(|search| {
                (search.keyboard.visible, search.keyboard.rect(), search.keyboard.visual_state(), search.field.focused)
            }),
            self.list.visual_state(),
            self.pager.visual_state(),
            self.prev_button.is_pressed(),
            self.next_button.is_pressed(),
            self.retry_button.is_pressed(),
            self.search_retry_button.is_pressed(),
        )
    }

    fn gesture(&mut self, g: Gesture, cx: &mut EventCx) -> Action {
        let t = cx.theme;
        if self.sheet.is_some() {
            let choice = self.sheet.as_mut().unwrap().on_gesture(&g);
            if let Some(choice) = choice {
                return self.sheet_choice(choice, cx);
            }
            return Action::None;
        }
        if self.search_state.is_searching() {
            // The keyboard consumes touches that started on it (`None`
            // input is a press in flight — Down, drag, shift, symbols —
            // never a submit); only the explicit *Done* key submits.
            // Consuming without a relayout keeps an armed key press
            // alive. A touch outside the keyboard on the field raises
            // it; Back (or a Cancel gesture) closes search without
            // submitting.
            let keyboard_visible = self.search_state.search_box().is_some_and(|search| search.keyboard.visible);
            if keyboard_visible {
                let input = match &mut self.search_state {
                    SearchState::Searching(search) => search.keyboard.on_gesture_inside(&g, t),
                    _ => None,
                };
                match input {
                    Some(Some(TextInput::Submit)) => {
                        self.submit_search(t);
                        return Action::None;
                    }
                    Some(Some(TextInput::Dismiss)) => {
                        self.search_state = SearchState::Idle;
                        self.place(t);
                        return Action::None;
                    }
                    Some(Some(input)) => {
                        if let SearchState::Searching(search) = &mut self.search_state {
                            search.field.edit(&input);
                        }
                    }
                    Some(None) => {}
                    None => {
                        if self.top.on_gesture(&g) {
                            self.search_state = SearchState::Idle;
                            self.place(t);
                            return Action::None;
                        }
                        if matches!(g, Gesture::Cancel(_)) {
                            if let SearchState::Searching(search) = &mut self.search_state {
                                search.keyboard.visible = false;
                                search.field.focused = false;
                            }
                            self.place(t);
                            return Action::None;
                        }
                        if self.search_state.search_box_mut().is_some_and(|search| search.field.on_gesture(&g)) {
                            return Action::None;
                        }
                    }
                }
                return Action::None;
            }
            if self.search_state.search_box_mut().is_some_and(|search| search.field.on_gesture(&g)) {
                if let SearchState::Searching(search) = &mut self.search_state {
                    search.keyboard.visible = true;
                    search.field.focused = true;
                }
                self.place(t);
                return Action::None;
            }
            if self.top.on_gesture(&g) {
                self.search_state = SearchState::Idle;
                self.place(t);
                return Action::None;
            }
            if matches!(g, Gesture::Cancel(_)) {
                self.search_state = SearchState::Idle;
                self.place(t);
                return Action::None;
            }
            return Action::None;
        }
        if self.top.on_gesture(&g) {
            return self.back(t);
        }
        if self.searchable()
            && !matches!(self.search_state, SearchState::Awaiting(_))
            && self.search_button.on_gesture(&g)
        {
            self.ask_search(t, cx);
            return Action::None;
        }
        if matches!(self.search_state, SearchState::Failed(_)) && self.search_retry_button.on_gesture(&g) {
            self.ask_search(t, cx);
            return Action::None;
        }
        if matches!(self.showing, Showing::Failed(_)) && self.retry_button.on_gesture(&g) {
            self.fetch_top(t);
            return Action::None;
        }
        let (has_prev, has_next) = self.neighbours();
        if has_prev && self.prev_button.on_gesture(&g) {
            if let Some(url) = self.server_link(false) {
                self.change_page(url, t);
            }
            return Action::None;
        }
        if has_next && self.next_button.on_gesture(&g) {
            if let Some(url) = self.server_link(true) {
                self.change_page(url, t);
            }
            return Action::None;
        }
        // Local paging by swipe and the local pager, in the rows' area.
        if let Gesture::Swipe { dir, from, .. } = g
            && self.list.rect().contains(from)
        {
            match dir {
                Direction::Left => {
                    if let Some(page) = self.pager.on_swipe(dir) {
                        self.list.page = page;
                    } else if has_next && let Some(url) = self.server_link(true) {
                        self.change_page(url, t);
                    }
                    return Action::None;
                }
                Direction::Right => {
                    if let Some(page) = self.pager.on_swipe(dir) {
                        self.list.page = page;
                    } else if has_prev && let Some(url) = self.server_link(false) {
                        self.change_page(url, t);
                    }
                    return Action::None;
                }
                _ => {}
            }
        }
        if self.pager.visible()
            && let Some(crate::ui::widgets::PagerEvent::Changed(page)) = self.pager.on_gesture(&g)
        {
            self.list.page = page;
            return Action::None;
        }
        if let Some(ListEvent::Tapped(i)) = self.list.on_gesture(&g) {
            self.tapped(i, t);
        }
        Action::None
    }

    /// The footer under the rows: the local pager (when the feed's entries
    /// paginate), *Previous* and *Next* where the server links them, and
    /// the server's *n of m* between them when its total is known. A feed
    /// cut at the entry cap says so above the pager, and a failed
    /// description fetch shows its note with *Try again*.
    fn draw_footer(&mut self, cx: &mut DrawCx) {
        let t = cx.theme;
        let (has_prev, has_next) = self.neighbours();
        if has_prev {
            self.prev_button.draw(cx);
        }
        if has_next {
            self.next_button.draw(cx);
        }
        if let Some(counter) = self.server_counter() {
            let footer = Rect::new(
                self.screen.x + t.margin,
                self.screen.bottom() - t.margin - t.button_h,
                self.screen.w - 2 * t.margin,
                t.button_h,
            );
            let line = Rect::new(footer.x + footer.w / 3, footer.y, footer.w / 3, footer.h);
            cx.line(&counter, t.small.gray(INK2), line, HAlign::Center);
        }
        if self.pager.visible() {
            self.pager.draw(cx);
        }
        if let Showing::Feed(feed) = &self.showing
            && feed.truncated
        {
            let note = cx.l10n.fmt("catalog-truncated", &[("limit", ENTRY_LIMIT.into())]);
            let y = self.list_rect.bottom() + t.mm(2.0);
            let rect = Rect::new(self.screen.x + t.margin, y, self.screen.w - 2 * t.margin, t.row);
            cx.line(&note, t.small.gray(INK2), rect, HAlign::Left);
        }
        if let SearchState::Failed(fail) = &self.search_state {
            let note = fail.message(cx.l10n);
            let btn = self.search_retry_button.rect();
            let label = Rect::new(
                btn.right() + t.mm(2.0),
                btn.y,
                (self.screen.x + self.screen.w - t.margin - (btn.right() + t.mm(2.0))).max(0),
                t.button_h,
            );
            self.search_retry_button.draw(cx);
            cx.line(&note, t.small.gray(INK2), label, HAlign::Left);
        }
    }
}

#[cfg(test)]
mod tests;
