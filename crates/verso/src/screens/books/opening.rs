//! Opening books, the reader's replies and return, reading states, library
//! warm-up and background pre-layout.
use super::*;
use crate::platform::Battery;
use crate::store::PrelayoutMode;

pub(super) fn prelayout_allowed(mode: PrelayoutMode, battery: Option<Battery>) -> bool {
    match mode {
        PrelayoutMode::Automatic => battery.is_none_or(|b| b.charging || b.percent >= PRELAYOUT_MIN_BATTERY),
        PrelayoutMode::ChargingOnly => battery.is_some_and(|b| b.charging),
        PrelayoutMode::Off => false,
    }
}

impl Books {
    fn listed_books(&self) -> impl Iterator<Item = &Book> {
        self.shown_books().chain(self.home.books.iter().map(|e| &e.book))
    }
    pub(super) fn book(&self, id: &str) -> Option<&Book> {
        self.listed_books().find(|b| b.id == id)
    }
    /// Match `book`'s first hit, with the full index as a fallback only for
    /// Mark all. Each dispatch borrows the current paths afresh.
    pub(super) fn batch_books<'a>(&'a self, count: usize, fallback: &'a [Book]) -> impl Fn(&str) -> Option<&'a Book> {
        let indexed = (count > 1).then(|| {
            let mut by_id = HashMap::with_capacity(self.books.len().max(fallback.len()));
            // Only the full index gives the last duplicate precedence.
            for book in self.listed_books().chain(fallback.iter().rev()) {
                by_id.entry(book.id.as_str()).or_insert(book);
            }
            by_id
        });
        move |id| match &indexed {
            Some(by_id) => by_id.get(id).copied(),
            None => self.book(id).or_else(|| fallback.iter().rfind(|b| b.id == id)),
        }
    }
    /// Home entries are display summaries: use an index already in memory when
    /// opening a reader. Without one the summary opens (it keeps the language
    /// and fingerprint), never parsing `library.json` on the UI thread.
    pub(super) fn reading_book(&self, id: &str) -> Option<Book> {
        self.full_book(id, false)
    }
    /// The full record of a displayed book. On Home with no index in memory,
    /// `read_library` falls back to parsing `library.json` (Details only).
    pub(super) fn full_book(&self, id: &str, read_library: bool) -> Option<Book> {
        let displayed = self.book(id)?.clone();
        if !self.is_home() {
            return Some(displayed);
        }
        let full = |index: &LibraryIndex| {
            index
                .books
                .iter()
                .find(|book| book.id == id && book.path == displayed.path && !book.metadata_pending)
                .cloned()
        };
        (self.browsing_ready.then(|| full(&self.index)).flatten())
            .or_else(|| self.pending.as_ref().and_then(|snapshot| full(&snapshot.index)))
            .or_else(|| read_library.then(|| full(&self.store.library())).flatten())
            .or(Some(displayed))
    }
    pub(super) fn open(&mut self, id: String, cx: &mut EventCx) {
        if let Some(error) = &self.engine_error {
            cx.toast(error.clone(), None);
            return;
        }
        let Some(book) = self.reading_book(&id) else { return };
        if let Err(e) = self.open_book(book, cx.theme) {
            open_failed(&e, cx);
        }
    }
    /// The open book's id.
    pub fn open_book_id(&self) -> Option<&str> {
        self.reader.as_ref().map(Reader::book_id)
    }
    /// The open reader, for tests presenting a page without the book thread.
    #[cfg(test)]
    pub(crate) fn reader_mut(&mut self) -> Option<&mut Reader> {
        self.reader.as_mut()
    }
    /// Library (a folder and page) rather than Home, under any open book.
    pub fn is_in_library(&self) -> bool {
        !self.home_active
    }
    /// A fresh `Books` after the display turned: back to the Library folder
    /// and page `Navigation` saved, or Home, and the open book reopened at
    /// the position its reader saved on the way out.
    /// A reader `kept` from before (`Screen::take_reader`, same screen
    /// size) is adopted as it is when it shows that book: no reopen.
    pub fn reopen_after_relayout(&mut self, state: &RelayoutState, t: &Theme, kept: Option<KeptReader>) {
        self.generation = self.generation.max(state.book_generation);
        if state.library_open {
            self.home_active = false;
            self.prepare_browsing();
            self.pager.page = self.navigation.page();
            self.refresh(t);
        }
        let Some(id) = &state.open_book else { return };
        if let Some(KeptReader { mut reader, path }) = kept.filter(|k| k.reader.book_id() == id) {
            self.library.pause(true);
            self.clear_thumbnails();
            self.generation = self.generation.max(reader.generation());
            reader.interface_changed(t);
            self.reader = Some(reader);
            self.reader_path = Some(path);
            self.fill_reader_next_book();
            return;
        }
        // The guide is outside the library: opened again by its path.
        if crate::guide::is(id) {
            if let Err(e) = self.open_guide(t) {
                log::warn!("not reopening the guide: {e:#}");
            }
            return;
        }
        // A book opened from search or another page isn't displayed now.
        let find = |index: &LibraryIndex| index.books.iter().find(|b| &b.id == id).cloned();
        let book = self
            .reading_book(id)
            .or_else(|| self.browsing_ready.then(|| find(&self.index)).flatten())
            .or_else(|| self.pending.as_ref().and_then(|snapshot| find(&snapshot.index)))
            .or_else(|| find(&self.store.library()));
        match book {
            Some(book) => {
                if let Err(e) = self.open_book(book, t) {
                    log::warn!("not reopening book {id}: {e:#}");
                    return;
                }
                if self.complete_index().is_none()
                    && let Some(next) = &state.next_book
                    && let Some(reader) = &mut self.reader
                {
                    reader.next_book(Some(next.clone()));
                }
            }
            None => log::warn!("book {id} to reopen is gone"),
        }
    }
    #[cfg(feature = "desktop")]
    pub fn open_path(&mut self, path: PathBuf, t: &Theme) -> anyhow::Result<()> {
        let path = std::fs::canonicalize(&path).unwrap_or(path);
        let id = crate::store::book_id(&path)?;
        let metadata = match crate::library::format::BookFormat::from_path(&path) {
            Some(crate::library::format::BookFormat::Markdown) => crate::markdown::read(&path).unwrap_or_default(),
            _ => crate::library::Metadata::default(),
        };
        self.open_book(
            Book {
                path,
                id: id.clone(),
                annotation_id: id.clone(),
                legacy_id: id,
                fingerprint: String::new(),
                fingerprint_attempted: false,
                stamp: crate::library::Stamp::default(),
                metadata,
                error: None,
                cover: Cover::Pending,
                available: true,
                metadata_pending: false,
                drm_protected: false,
            },
            t,
        )
    }
    /// Opens the user guide, which stays out of Home, the opened order,
    /// statistics and the sleep cover (`crate::guide`).
    pub fn open_guide(&mut self, t: &Theme) -> anyhow::Result<()> {
        self.open_book(crate::guide::book(), t)
    }
    /// The Help row's way to the guide (`Action::OpenUserGuide`): a book
    /// open here is left through the normal leave path — its reader closes
    /// (flushing its position and sending the worker `Close`) and
    /// `returned` runs — then the guide opens. False when saving the book
    /// failed: it stays open, where Settings returns to it.
    pub fn leave_for_guide(&mut self, cx: &mut EventCx) -> bool {
        if let Some(reader) = &mut self.reader
            && let Err(e) = reader.close()
        {
            let message = e.to_string();
            cx.toast(message, None);
            return false;
        }
        if self.reader.is_some() {
            self.returned(cx);
        }
        if let Err(e) = self.open_guide(cx.theme) {
            open_failed(&e, cx);
        }
        cx.refresh(self.screen, RefreshMode::Clean);
        true
    }
    /// A catalogue sheet's *Open* (`Action::OpenBook`): the carried
    /// `Book` opens the normal way — `open_book` sends `Command::Open`,
    /// and the book thread's `prelayout.before_open` runs before the
    /// layout — without waiting for this screen's snapshot to catch up
    /// with the download. True once the reader is in; False (with the
    /// reason toasted) when it couldn't be read in, so the app pops back
    /// to the catalogue instead.
    pub(super) fn open_downloaded(&mut self, book: &Book, cx: &mut EventCx) -> bool {
        if let Some(error) = &self.engine_error {
            cx.toast(error.clone(), None);
            return false;
        }
        match self.open_book(book.clone(), cx.theme) {
            Ok(()) => {
                cx.refresh(self.screen, RefreshMode::Clean);
                true
            }
            Err(e) => {
                open_failed(&e, cx);
                false
            }
        }
    }
    /// Opens `book` in a reader, or fails without opening when its saved
    /// state can't be read: a passing read error must not open it at the
    /// start, whose first presented page would then be saved over its place.
    pub(super) fn open_book(&mut self, book: Book, t: &Theme) -> anyhow::Result<()> {
        // Only an unreadable record is an error; one that doesn't parse is
        // set aside (lost either way) and the book opens fresh.
        let saved = self.store.book_state_to_edit(&book.id)?.unwrap_or_default();
        let id = book.id.clone();
        let path = book.path.clone();
        let annotation_book = book.clone();
        let guide = crate::guide::is(&id);
        if !guide {
            self.store.select_home_book(&book);
            // The card's synopsis is read while the book opens, so it is
            // there on return (nothing is read on the UI thread).
            self.start_synopsis_read(&book);
        }
        self.save_navigation();
        self.warm_seq = self.warm_seq.wrapping_add(1);
        self.warm_touched.insert(id.clone());
        if !guide {
            self.library.prepare_sleep_cover(book.clone());
        }
        self.library.pause(true);
        self.clear_thumbnails();
        // The engine and the reader must start with the same bar geometry.
        let mut settings = self.store.settings();
        settings.page_layout = settings.layout_for(&path).clone();
        let font_hinting = settings.font_hinting;
        self.worker.set_dark(settings.dark_mode);
        let (mut layout, typography, page) = self.open_settings(&settings, t);
        let language = crate::library::language::resolve(&book.metadata.language, saved.language.as_ref());
        layout.shaping = crate::document::effective_shaping(layout.shaping, &language, &book.metadata.title);
        layout.rtl = crate::document::book_is_rtl(book.metadata.page_progression, &language);
        self.generation += 1;
        self.reader = Some(Reader::new(
            self.screen,
            t.dpi as u32,
            self.worker.clone(),
            self.store.clone(),
            id,
            self.generation,
            settings,
            self.fonts.clone(),
            saved.position.clone(),
        ));
        self.reader_path = Some(path.clone());
        self.reader.as_mut().unwrap().annotations(annotation_book, &saved);
        self.reader.as_mut().unwrap().reading_speed(saved.reading_speed, self.store.reading_speed());
        let raw_progress = saved.raw_progress();
        self.reader.as_mut().unwrap().detected_language(saved.language);
        // The end-of-book sheet's Next, from an index already in memory; if no
        // complete snapshot has arrived yet, `receive` fills it when one does.
        self.fill_reader_next_book();
        self.reader.as_mut().unwrap().saved_pdf_view(saved.pdf.clone());
        self.reader.as_mut().unwrap().hide_notes(saved.hide_notes);
        self.reader.as_mut().unwrap().hidden_sections(saved.hidden_sections.clone());
        self.reader.as_mut().unwrap().reading_mark(saved.reading_mark.clone());
        self.worker.send(Command::Hinting(font_hinting));
        self.worker.send(Command::Open {
            generation: self.generation,
            path,
            language,
            layout,
            typography,
            page,
            position: saved.position,
            progress: raw_progress,
            pdf: saved.pdf,
        });
        Ok(())
    }
    fn complete_index(&self) -> Option<&LibraryIndex> {
        if self.browsing_ready {
            Some(&self.index)
        } else {
            self.pending.as_ref().filter(|s| !s.partial).map(|s| s.index.as_ref())
        }
    }
    pub(super) fn fill_reader_next_book(&mut self) {
        let (Some(path), Some(index)) = (self.reader_path.as_deref(), self.complete_index()) else {
            return;
        };
        let next = crate::document::prelayout::next_in_folder(index, path).cloned();
        if let Some(reader) = &mut self.reader {
            reader.next_book(next);
        }
    }
    /// What a book opens with. Background pre-layout uses the same, so the
    /// layout it caches is the one the reader asks for.
    fn open_settings(&self, settings: &crate::store::Settings, t: &Theme) -> (Layout, Typography, PageLayout) {
        let margin = (7.0 * t.dpi / 25.4).round() as u32;
        let layout = Layout {
            width: self.screen.w as u32,
            height: self.screen.h as u32,
            margins: [margin; 4],
            font_size: t.pt(settings.typography.size_pt) as u32,
            shaping: settings.text_shaping,
            // Per book, set at open and in pre-layout candidates.
            rtl: false,
            hanging_punctuation: settings.hanging_punctuation,
        };
        (layout, settings.typography.clone(), settings.page_layout.clone())
    }
    /// When background pre-layout should start, if it's due: once the engine
    /// is up, the library has settled and nothing was touched for a while.
    pub(super) fn prelayout_at(&self) -> Option<std::time::Instant> {
        (self.prelayout_due
            && self.reader.is_none()
            && self.engine_error.is_none()
            && !self.fonts.is_empty()
            && !self.scanning
            && !self.working)
            .then(|| self.last_input + PRELAYOUT_IDLE)
    }
    pub(super) fn set_book_state(&mut self, id: String, state: BookState) {
        self.warm_touched.insert(id.clone());
        self.states.insert(id, state);
        self.status_groups = None;
    }
    pub(super) fn remove_book_state(&mut self, id: &str) {
        self.warm_touched.insert(id.to_owned());
        self.states.remove(id);
        self.status_groups = None;
    }
    /// Drops a deleted book's state and its place on Home at once; the
    /// worker's changes settle the rest.
    pub(super) fn forget_deleted(&mut self, id: &str) {
        self.remove_book_state(id);
        self.home.books.retain(|e| e.book.id != id);
    }
    /// Reads the reading states the page shown needs, and those of the other
    /// books shown when few are missing. Many go to the worker, which lists
    /// them off the UI thread; folder-only views read none.
    pub(super) fn load_page_states(&mut self) {
        if self.states_loaded {
            return;
        }
        let started = std::time::Instant::now();
        let lead = self.lead();
        let books = &self.books;
        let index = &self.index.books;
        let (mut reads, mut listed) = load_states(
            &self.store,
            &mut self.states,
            &mut self.states_loaded,
            self.grid
                .cells()
                .into_iter()
                .filter_map(|(i, _)| i.checked_sub(lead).and_then(|j| books.get(index, j)).map(|b| b.id.as_str())),
        );
        if !self.states_loaded {
            let missing = self.shown_books().filter(|b| !self.states.contains_key(&b.id)).count();
            if missing > LISTED_STATES {
                self.request_states(missing);
            } else {
                let rest = load_states(
                    &self.store,
                    &mut self.states,
                    &mut self.states_loaded,
                    self.books.iter(&self.index.books).map(|b| b.id.as_str()),
                );
                (reads, listed) = (reads + rest.0, listed || rest.1);
            }
        }
        log::debug!(
            "startup stage: cached states reads={reads} listed={listed} elapsed_us={}",
            started.elapsed().as_micros()
        );
    }
    /// Asks the worker for every reading state, once per warm-up.
    pub(super) fn request_states(&mut self, missing: usize) {
        if self.states_seq == Some(self.warm_seq) {
            return;
        }
        self.warm_seq = self.warm_seq.wrapping_add(1);
        self.states_seq = Some(self.warm_seq);
        log::info!("{missing} reading states to load");
        self.library.warm(WarmRequest {
            seq: self.warm_seq,
            navigation: self.navigation.clone(),
            per_page: 0,
            folder_preview: FolderPreview::Icon,
            need_states: true,
            known_ranks: None,
            sort: self.sort,
        });
    }
    /// The index changed: Status groups are rebuilt, and a warm-up for
    /// their states, which a scan may have cancelled, asked again.
    pub(super) fn index_states_changed(&mut self) {
        self.status_groups = None;
        self.states_seq = None;
    }
    /// When Home should prepare the library's first page: once the worker's
    /// index is in (preparing never reads it here), the scan is done and
    /// nothing was touched for a moment.
    pub(super) fn warm_at(&self) -> Option<std::time::Instant> {
        // Only Folders is warmed; a view of groups draws from the newest snapshot.
        (self.warm_due
            && !self.in_groups()
            && self.is_home()
            && self.reader.is_none()
            && self.selection.is_none()
            && !self.overlay_open()
            && !self.touching
            && !self.scanning
            && (self.browsing_ready || self.pending.is_some()))
        .then(|| self.last_input + WARM_IDLE)
    }
    /// Starts preparing the remembered Library folder and page off the UI
    /// thread. The library worker reads states and `opened.json` and picks
    /// the page's tiles; `apply_warm` absorbs them and hands covers to
    /// `verso-thumb`.
    pub(super) fn warm_library(&mut self, t: &Theme) {
        self.warm_due = false;
        self.warm_seq = self.warm_seq.wrapping_add(1);
        self.warm_touched.clear();
        self.opened_touched = false;
        let per_page = self.browsing_grid(0, false, t).paging().per_page;
        // List picks no previews; the warm-up still loads reading states.
        let list = self.view == LibraryView::List;
        self.library.warm(WarmRequest {
            seq: self.warm_seq,
            navigation: self.navigation.clone(),
            per_page,
            folder_preview: if list { FolderPreview::Icon } else { self.folder_preview },
            need_states: !self.states_loaded,
            known_ranks: self.previews.ranks(),
            sort: self.sort,
        });
    }
    /// Absorbs the worker's off-thread warm-up result on the UI thread without
    /// file I/O or full-library cloning/sorting, and queues that page's covers
    /// on `verso-thumb` while still on Home.
    pub(super) fn apply_warm(&mut self, mut warm: WarmResult, t: &Theme) -> usize {
        if warm.seq != self.warm_seq {
            return 0;
        }
        let started = std::time::Instant::now();
        if let Some(loaded) = warm.states.take() {
            for (id, state) in loaded {
                if !self.warm_touched.contains(&id) && !self.states.contains_key(&id) {
                    self.states.insert(id, state);
                }
            }
            self.status_groups = None;
            if warm.states_complete {
                self.states_loaded = true;
            }
        }
        if !warm.states_complete && self.states_seq == Some(warm.seq) {
            self.states_seq = None;
        }
        if let Some(ranks) = warm.opened_ranks.take()
            && !self.opened_touched
            && !self.previews.has_order()
        {
            self.previews.set_ranks(ranks);
        }
        if !self.is_home() || self.reader.is_some() {
            return 0;
        }
        let covers = self.warm_covers(&warm, t);
        let count = covers.len();
        log::info!(
            "library warm: page {} with {} covers prepared in {:?} (worker {:?}, reads={}, listed={})",
            warm.page,
            count,
            started.elapsed(),
            warm.elapsed,
            warm.reads,
            warm.listed,
        );
        self.thumbnails.prefetch(covers);
        count
    }
    /// Converts the worker's single-page `WarmTile`s into `CoverSpec`s using
    /// the exact same grid and tile geometry as `page_covers`.
    pub(super) fn warm_covers(&self, warm: &WarmResult, t: &Theme) -> Vec<CoverSpec> {
        if self.view == LibraryView::List {
            return Vec::new();
        }
        let grid = self.browsing_grid(warm.total_items, false, t);
        let mut specs = Vec::new();
        let mut add = |id: &str, cover: &Cover, rect: Rect, fit: Fit| specs.extend(CoverSpec::of(id, cover, rect, fit));
        for ((_, cell), tile) in grid.cells_for_page(warm.page).into_iter().zip(&warm.tiles) {
            match tile {
                WarmTile::Folder { parent_line, picks } => {
                    let r = grid_folder_rect(&grid, cell, *parent_line, t);
                    for (k, rect, fit) in folder_tile::covers(self.folder_preview, picks.len(), r, t) {
                        let (id, cover) = &picks[k];
                        add(id, cover, rect, fit);
                    }
                }
                WarmTile::Book { id, cover } => add(id, cover, grid_cover_rect(&grid, cell, t), Fit::Cover),
            }
        }
        specs
    }
    pub(super) fn start_prelayout(&mut self, cx: &EventCx) {
        self.prelayout_due = false;
        let settings = self.store.settings();
        if !prelayout_allowed(settings.prelayout, cx.battery) {
            return;
        }
        let (layout, typography, page) = self.open_settings(&settings, cx.theme);
        self.worker.send(Command::Prelayout { layout, typography, page });
    }
    /// A book thread reply for the open reader. A book that didn't open
    /// closes it at once, its message shown over the screen it returns to.
    pub(super) fn reader_reply(&mut self, reply: Reply, cx: &mut EventCx) {
        let Some(r) = &mut self.reader else { return };
        r.receive(reply, cx);
        if let Some(message) = r.open_error() {
            cx.toast(message.to_owned(), None);
            self.worker.send(Command::Close);
            self.returned(cx);
        }
    }
    pub(super) fn returned(&mut self, cx: &mut EventCx) {
        let leave = self.reader.as_mut().map_or(Leave::Back, Reader::take_leave);
        self.library.pause(false);
        self.prelayout_due = true;
        self.warm_due = true;
        self.warm_seq = self.warm_seq.wrapping_add(1);
        self.last_input = cx.now;
        self.reload_home();
        if self.pending_home.as_ref().is_none_or(|summary| !summary.complete) {
            self.library.refresh_home();
        }
        // Only the reader writes reading state while it is open, so its book
        // is the only cached state that can be stale.
        self.reader_path = None;
        let mut guide = false;
        if let Some(r) = self.reader.take() {
            self.generation = r.generation();
            let id = r.book_id();
            guide = crate::guide::is(id);
            self.set_book_state(id.to_owned(), self.store.book(id));
            // The book now leads the opened order, unless it already did.
            if !guide && !self.previews.leads(id) {
                self.previews.forget_order();
                self.opened_touched = true;
            }
        }
        // The reader is dropped, which joined its writer: the summary is current.
        if !guide {
            self.reload_stats_card();
        }
        if !self.apply_pending(cx) {
            self.refresh(cx.theme);
        }
        self.save_navigation();
        // The end-of-book sheet's Next and Home.
        match leave {
            // The old page stays up until the next book's first page.
            Leave::Next(book) => match self.open_book(*book, cx.theme) {
                Ok(()) => return,
                Err(e) => open_failed(&e, cx),
            },
            Leave::Home if !self.is_home() => {
                self.open_home(cx);
                if self.is_home() {
                    return; // open_home refreshed the screen
                }
            }
            Leave::Home | Leave::Back => {}
        }
        cx.refresh(self.screen, RefreshMode::Clean);
    }
}

/// Caches the reading states of `ids`. Returns the records read and whether
/// the state directory was listed. Once a listing succeeds (`states_loaded`),
/// only saved records stay in `states` and absent ids are known to be default.
pub(super) fn load_states<'a>(
    store: &Store,
    states: &mut HashMap<String, BookState>,
    states_loaded: &mut bool,
    ids: impl IntoIterator<Item = &'a str>,
) -> (usize, bool) {
    if *states_loaded {
        return (0, false);
    }
    let mut missing: Vec<_> = ids.into_iter().filter(|id| !states.contains_key(*id)).collect();
    missing.sort_unstable();
    missing.dedup();
    if missing.len() > LISTED_STATES
        && let Some(saved) = store.saved_book_ids().into_set()
    {
        let mut reads = 0;
        for id in saved {
            states.entry(id).or_insert_with_key(|id| {
                reads += 1;
                store.book(id)
            });
        }
        *states_loaded = true;
        return (reads, true);
    }
    let mut reads = 0;
    for id in missing {
        reads += 1;
        states.insert(id.to_owned(), store.book(id));
    }
    (reads, false)
}

/// A book whose saved state couldn't be read stays closed (`open_book`).
fn open_failed(e: &anyhow::Error, cx: &mut EventCx) {
    log::warn!("not opening the book: {e:#}");
    cx.toast(cx.l10n.t("library-open-state-unreadable"), None);
}

/// The open book's reader and file, carried through a rebuild at the same
/// screen size (`Screen::take_reader`).
pub struct KeptReader {
    pub(super) reader: Reader,
    pub(super) path: PathBuf,
}
