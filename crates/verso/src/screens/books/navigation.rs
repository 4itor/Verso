//! Moving between Home, Library, folders and Search, applying published
//! indexes, settings changes and update status, and rebuilding the stack
//! after a relayout.
use super::*;

impl Books {
    pub(super) fn open_library(&mut self, cx: &mut EventCx) {
        self.end_selection(cx);
        self.home_active = false;
        self.prepare_browsing();
        self.pager.page = self.navigation.page();
        self.refresh(cx.theme);
        self.sync_scanning_dots(cx.now);
        self.save_navigation();
        cx.refresh(self.screen, RefreshMode::Clean);
    }
    pub(super) fn open_home(&mut self, cx: &mut EventCx) {
        if self.is_home() || self.carrying() {
            return;
        }
        self.end_selection(cx);
        if self.search.is_none() {
            self.save_navigation();
        }
        self.home_active = true;
        self.refresh(cx.theme);
        self.sync_scanning_dots(cx.now);
        cx.refresh(self.screen, RefreshMode::Clean);
    }
    pub(super) fn navigate(&mut self, folder: Option<PathBuf>, cx: &mut EventCx) {
        if !self.carrying() {
            self.end_selection(cx);
        }
        let started = std::time::Instant::now();
        let old_grid = self.grid.rect();
        self.home_active = false;
        self.prepare_browsing();
        self.navigation.set_page(self.pager.page);
        self.navigation.folder =
            folder.or_else(|| self.collections.single_root(&self.roots).map(std::path::Path::to_owned));
        self.pager.page = self.navigation.page();
        self.refresh(cx.theme);
        self.sync_scanning_dots(cx.now);
        self.save_navigation();
        self.page_changed |= self.list();
        self.refresh_grid(cx, old_grid);
        log::info!("collection switch {:?}: prepared in {:?}", self.navigation.folder, started.elapsed());
    }
    /// Library folders or the text-file rule edited in Settings: scan again.
    /// The index that scan publishes rebuilds collections and restores
    /// navigation as usual.
    #[cfg(test)]
    pub(super) fn apply_folder_changes(&mut self, cx: &mut EventCx) {
        self.apply_settings_changes(cx);
    }
    /// Re-lays out the top bar's tray for the Catalogs icon: it sits just
    /// left of Wi-Fi transfer, which keeps its place, so the buttons left
    /// of it flow one step wider when a catalogue exists. The battery slot
    /// and title follow the search button, as in `with_library`.
    fn layout_catalogs_action(&mut self, t: &Theme) {
        let cy = t.top_bar / 2;
        let screen = self.screen;
        let narrow = screen.w < t.mm(100.0);
        let group_step = if narrow { t.mm(10.0) } else { t.mm(12.2) };
        // On a narrow screen the icon also tightens Exit's gap, moving
        // Settings and Wi-Fi transfer right by the difference (as in
        // `with_library`); Exit itself is anchored at the right edge.
        if narrow {
            let exit_step = if self.has_catalogs { t.target } else { t.mm(10.0) };
            let settings_cx = self.exit.rect().center().x - exit_step;
            self.settings_action.place_at(Point::new(settings_cx, cy), t);
            self.transfer_action.place_at(Point::new(settings_cx - t.target, cy), t);
        }
        let transfer_cx = self.transfer_action.rect().center().x;
        self.catalogs_action.enabled = self.has_catalogs;
        if self.has_catalogs && !narrow {
            let catalogs_cx = transfer_cx - group_step;
            self.catalogs_action.place_at(Point::new(catalogs_cx, cy), t);
            self.rescan_action.place_at(Point::new(catalogs_cx - t.target, cy), t);
            self.search_action.place_at(Point::new(catalogs_cx - 2 * t.target, cy), t);
        } else if self.has_catalogs {
            // Narrow: touch-target gaps only; the battery slot below
            // gives up the rest (as in `with_library`).
            let catalogs_cx = transfer_cx - t.target;
            self.catalogs_action.place_at(Point::new(catalogs_cx, cy), t);
            self.rescan_action.place_at(Point::new(catalogs_cx - t.target, cy), t);
            self.search_action.place_at(Point::new(catalogs_cx - 2 * t.target, cy), t);
        } else {
            let refresh_cx = transfer_cx - group_step;
            self.rescan_action.place_at(Point::new(refresh_cx, cy), t);
            self.search_action.place_at(Point::new(refresh_cx - t.target, cy), t);
        }
        self.battery_rect = battery_slot(t, narrow, self.has_catalogs, self.search_action.rect());
        self.title_rect = Rect::new(t.margin, 0, (self.battery_rect.x - t.margin - t.mm(2.0)).max(0), t.top_bar);
    }
    /// Takes a catalogue added or removed in Settings or the web app while
    /// Books was under it: the icon appears or goes, and the tray is laid
    /// out again. Cheap when nothing changed (`catalog_saves` is a counter).
    pub(super) fn sync_catalogs_action(&mut self, cx: &mut EventCx) {
        if self.store.catalog_saves() == self.catalogs_seen {
            return;
        }
        self.catalogs_seen = self.store.catalog_saves();
        let has = self.store.has_catalogs();
        if has == self.has_catalogs {
            return;
        }
        self.has_catalogs = has;
        self.layout_catalogs_action(cx.theme);
        cx.redraw();
    }
    /// Applies Settings changes and returns whether a new library scan started.
    pub(super) fn apply_settings_changes(&mut self, cx: &mut EventCx) -> bool {
        self.drain_sort_saves();
        // A catalogue save is not a settings save, so it is taken in
        // before the early return below: the icon follows the flag even
        // when nothing in settings.json changed.
        self.sync_catalogs_action(cx);
        let saves = self.store.settings_saves();
        if saves == self.settings_seen {
            return false;
        }
        let mut started_scan = false;
        self.settings_seen = saves;
        self.prelayout_due = true;
        let settings = self.store.settings();
        let mode = settings.folder_preview;
        if mode != self.folder_preview {
            log::info!("folder previews: {mode:?}");
            self.folder_preview = mode;
            self.warm_seq = self.warm_seq.wrapping_add(1);
            if self.is_home() {
                self.warm_due = true;
            }
            // Picks don't depend on the mode; each mode shows a prefix.
            self.clear_thumbnails();
            if !self.is_home() {
                self.refresh(cx.theme);
                cx.refresh(self.screen, RefreshMode::Clean);
            }
        }
        // Badges and progress bars are lines and text over still covers: the
        // tiles' own hints refresh what changed, without a flash.
        if settings.series_badges != self.series_badges {
            self.series_badges = settings.series_badges;
            cx.redraw();
        }
        if settings.format_tags != self.format_tags {
            self.format_tags = settings.format_tags;
            cx.redraw();
        }
        if progress::Look::of(&settings) != self.progress {
            self.progress = progress::Look::of(&settings);
            cx.redraw();
        }
        if settings.home_card != self.home_card
            || settings.home_recent_books != self.home_recent_books
            || settings.home_reading_stats != self.home_reading_stats
        {
            let stats_turned_on = settings.home_reading_stats && !self.home_reading_stats;
            self.home_card = settings.home_card;
            self.home_recent_books = settings.home_recent_books;
            self.home_reading_stats = settings.home_reading_stats;
            if stats_turned_on {
                self.reload_stats_card();
            }
            if self.is_home() {
                self.refresh(cx.theme);
                cx.refresh(self.screen, RefreshMode::Clean);
            }
        }
        if settings.library_view != self.view {
            self.choices_unsaved = false;
            self.switch_view(settings.library_view, cx.theme);
            if !self.is_home() {
                cx.refresh(self.screen, RefreshMode::Clean);
            }
        }
        if settings.library_sort != self.sort {
            log::info!("library sort: {:?}", settings.library_sort);
            self.sort = settings.library_sort;
            self.choices_unsaved = false;
            self.warm_seq = self.warm_seq.wrapping_add(1);
            self.pager.page = 0;
            if !self.navigation.folder_pages.is_empty() || !self.navigation.group_pages.is_empty() {
                self.navigation.folder_pages.clear();
                self.navigation.group_pages.clear();
                self.navigation_unsaved = true;
            }
            if self.is_home() {
                self.warm_due = true;
            } else {
                self.refresh(cx.theme);
                cx.refresh(self.screen, RefreshMode::Clean);
            }
        }
        let roots = self.store.library_folders();
        if roots != self.roots {
            log::info!("library folders changed: {roots:?}");
            self.end_selection(cx);
            self.roots = roots.clone();
            self.warm_seq = self.warm_seq.wrapping_add(1);
            if self.is_home() {
                self.warm_due = true;
            }
            // Setup may have asked for this list already: its pass's status
            // is still in the mailbox.
            if self.library.set_roots(roots) {
                self.scanning = true;
                self.working = true;
                self.library_counts_scanning = true;
                started_scan = true;
            } else if self.scanning || self.scanned.as_ref() != Some(&self.roots) {
                self.library_counts_scanning = true;
            }
            if self.browsing_ready {
                // Folders outside the new list leave Collections at once.
                self.rebuild_collections();
                self.navigation.folder = self.collections.restore_for(self.navigation.folder.as_deref(), &self.roots);
                self.home.set_library_counts(self.collections.top_level_counts(&self.roots));
            } else {
                self.home.set_library_counts((0, 0, 0));
            }
            self.refresh(cx.theme);
            cx.redraw();
        }
        // The text-file rule changed: the pass's index adds or drops the
        // `.txt` books like any other.
        let text_files = settings.text_files();
        if self.library.set_text_files(text_files) {
            log::info!("text files changed: {text_files:?}");
            self.scanning = true;
            self.working = true;
            self.library_counts_scanning = true;
            started_scan = true;
        }
        // The store-books setting changed: the pass adds or hides the device
        // store's books, like the text-file rule's.
        if self.library.set_show_store_books(settings.show_store_books) {
            log::info!("store books shown: {}", settings.show_store_books);
            self.scanning = true;
            self.working = true;
            self.library_counts_scanning = true;
            started_scan = true;
        }
        if self.library.set_stretch_covers(settings.stretch_covers) {
            log::info!("stretch covers: {}", settings.stretch_covers);
            self.working = true;
        }
        self.sync_scanning_dots(cx.now);
        started_scan
    }
    /// A published index waits for touches and overlays in `pending`. The
    /// saved index, unchanged, is only of use before browsing has read one.
    pub(super) fn receive(&mut self, snapshot: Snapshot, cx: &mut EventCx) {
        self.prelayout_due = true;
        if snapshot.cached && self.browsing_ready {
            return;
        }
        if !snapshot.partial
            && let (Some(reader), Some(path)) = (&mut self.reader, &self.reader_path)
        {
            let next = crate::document::prelayout::next_in_folder(&snapshot.index, path).cloned();
            reader.next_book(next);
        }
        self.pending = Some(snapshot);
        self.apply_pending(cx);
    }
    /// A menu, sheet or dialog is open over the screen.
    pub(super) fn overlay_open(&self) -> bool {
        self.overlay.is_some()
    }
    /// Returns whether applying the updates rebuilt the current view.
    pub(super) fn apply_pending(&mut self, cx: &mut EventCx) -> bool {
        if self.touching || self.overlay_open() || self.reader.is_some() {
            return false;
        }
        let mut refreshed = false;
        self.apply_update_status(cx);
        if let Some(mut home) = self.pending_home.take()
            && {
                let settings = self.store.settings();
                let text_files = settings.text_files();
                let stale = home.library_counts_stale(&settings.library_scope(&self.roots));
                if stale {
                    home.set_library_counts((0, 0, 0));
                }
                let mut replayed = false;
                for (revision, change) in &self.changes {
                    if *revision > self.pending_home_revision {
                        change.apply_home(&mut home, &self.roots, &text_files);
                        replayed = true;
                    }
                }
                if replayed && self.browsing_ready && !stale {
                    home.set_library_counts(self.collections.top_level_counts(&self.roots));
                }
                self.home != home
            }
        {
            self.home = home;
            if self.is_home() {
                self.refresh(cx.theme);
                refreshed = true;
                cx.redraw();
            }
        }
        if !self.scanning && self.pending_home.is_none() && self.scanned.as_ref() == Some(&self.roots) {
            self.library_counts_scanning = false;
        }
        self.redraw_home_status(cx);
        // Retain only the newest index while Home is visible. Do not prepare it.
        if self.is_home() {
            return refreshed;
        }
        let opened_changed = std::mem::take(&mut self.pending_opened);
        let old_grid = self.grid.rect();
        let before_visible = (opened_changed && self.sort == Sort::RecentlyRead).then(|| self.visible_book_ids());
        let mut grid_flashed = false;
        if let Some(mut snapshot) = self.pending.take() {
            let mut replayed = false;
            for (revision, change) in &self.changes {
                if *revision > snapshot.revision {
                    // A publication older than a queued edit must not undo
                    // it: replay the edit over the snapshot, as below.
                    change.apply(Arc::make_mut(&mut snapshot.index));
                    replayed = true;
                }
            }
            let started = std::time::Instant::now();
            cx.redraw();
            self.sort_keys.index_changed(&self.index.books, &snapshot.index.books);
            self.index = snapshot.index;
            self.books.clear_indexed();
            self.index_revision = snapshot.revision;
            self.prune_changes();
            self.use_collections(snapshot.collections.take(), snapshot.groups.take(), replayed);
            if let Some(search) = &mut self.search {
                search.cache.sync(&self.index);
            }
            let old_navigation = self.navigation.clone();
            let place = |n: &Navigation| (n.folder.clone(), n.group.clone(), n.series.clone());
            let old_folder = place(&self.navigation);
            // Initial metadata checkpoints may not yet contain the saved folder.
            if !snapshot.partial {
                self.navigation.folder = self.collections.restore_for(self.navigation.folder.as_deref(), &self.roots);
                self.navigation.folder_pages.retain(|p, _| self.collections.folders.contains_key(p));
                self.restore_group();
                self.home.set_library_counts(self.collections.top_level_counts(&self.roots));
            }
            if old_folder != place(&self.navigation) && !self.carrying() {
                self.end_selection(cx);
            }
            let page = self.pager.page;
            self.pager.page = self.search.as_ref().map_or_else(|| self.navigation.page(), |s| s.page);
            self.refresh(cx.theme);
            refreshed = true;
            if !snapshot.partial {
                if self.search.is_none() {
                    self.navigation.set_page(self.pager.page);
                }
                self.navigation_unsaved |= old_navigation != self.navigation;
            }
            if self.search.is_none() && (self.pager.page != page || old_folder != place(&self.navigation)) {
                self.refresh_grid(cx, old_grid);
                grid_flashed = true;
            }
            log::info!(
                "startup stage: snapshot application books={} elapsed_us={}",
                self.index.books.len(),
                started.elapsed().as_micros()
            );
        }
        if let Some(before) = before_visible {
            if !refreshed {
                self.refresh(cx.theme);
                refreshed = true;
            }
            if !grid_flashed && self.visible_book_ids() != before {
                self.refresh_grid(cx, old_grid);
            }
        } else if opened_changed && !refreshed && self.browsing_ready {
            self.prioritize();
        }
        refreshed
    }
    /// The search scope of `folder`: its path's subtree, plus the store
    /// folder's books when the tree hangs the store folder from it (the
    /// folder's counts include them, but they are not beneath it on disk).
    pub(super) fn collection_scope(&self, folder: PathBuf) -> Scope {
        let store_books = self.collections.store_books_under(&folder, &self.index);
        Scope::Collection { folder, store_books }
    }
    pub(super) fn toggle_search(&mut self, cx: &mut EventCx) {
        self.end_selection(cx);
        if let Some(search) = self.search.take() {
            self.search_cache = search.cache;
            self.search_action.icon = Icon::Search;
            self.pager.page = self.navigation.page();
            self.refresh(cx.theme);
            self.save_navigation();
        } else {
            self.save_navigation();
            self.prepare_browsing();
            let mut cache = std::mem::take(&mut self.search_cache);
            let started = std::time::Instant::now();
            cache.sync(&self.index);
            log::info!("search cache: {} books in {:?}", self.index.books.len(), started.elapsed());
            // At the top of a view, "here" is the whole library.
            let here = if self.home_active || self.is_top_level() {
                None
            } else if self.in_groups() {
                self.group_scope()
            } else {
                self.navigation.folder.clone().map(|folder| self.collection_scope(folder))
            };
            let key = match self.navigation.browse {
                _ if here.is_none() => "library-scope-folder",
                Browse::Folders => "library-scope-folder",
                _ if self.in_series() => "library-scope-series",
                Browse::Authors => "library-scope-author",
                Browse::Genres => "library-scope-genre",
                _ => "library-scope-group",
            };
            let mut current = Button::new(cx.l10n.t(key), ButtonKind::Secondary);
            current.enabled = here.is_some();
            let mut keyboard = Keyboard::new(&self.store.settings().keyboard_layouts);
            keyboard.visible = true;
            keyboard.place(self.screen, cx.theme);
            let mut field = TextField::new(cx.l10n.t("library-search-placeholder"));
            field.focused = true;
            self.search = Some(SearchSession {
                field,
                folded: String::new(),
                debounce_at: None,
                scope: here.clone().unwrap_or(Scope::All),
                here,
                page: 0,
                cache,
                all: Button::new(cx.l10n.t("browse-all-books"), ButtonKind::Primary),
                current,
                keyboard,
            });
            self.search_action.icon = Icon::Close;
            self.pager.page = 0;
            self.refresh(cx.theme);
        }
    }

    pub(super) fn apply_search(&mut self, cx: &mut EventCx) {
        let Some(search) = &mut self.search else { return };
        search.debounce_at = None;
        let folded = search::fold(search.field.value().trim());
        if folded == search.folded {
            return;
        }
        self.selection = None;
        let started = std::time::Instant::now();
        search.folded = folded;
        self.pager.page = 0;
        self.refresh(cx.theme);
        cx.redraw();
        log::debug!("search query: {} matches prepared in {:?}", self.books.len(), started.elapsed());
    }

    pub(super) fn edit_search(&mut self, input: &TextInput, cx: &mut EventCx) {
        let Some(search) = &mut self.search else { return };
        if matches!(input, TextInput::Submit | TextInput::Dismiss) {
            search.keyboard.visible = false;
            search.field.focused = false;
            self.apply_search(cx);
        } else if search.field.edit(input) {
            let had_selection = self.selection.take().is_some();
            if matches!(input, TextInput::Clear) {
                self.apply_search(cx);
            } else {
                if search::fold(search.field.value().trim()) == search.folded {
                    search.debounce_at = None;
                } else {
                    // Coalesce rapid keystrokes so sorting and grid redraws wait for a brief pause.
                    search.debounce_at = Some(cx.now + SEARCH_DEBOUNCE);
                }
                if had_selection {
                    self.update_header_rect(cx.theme);
                }
            }
        }
    }
    /// A check finished, or Later or Skip was chosen: the notice and the
    /// dot follow, in their reserved places, once no finger or overlay is
    /// on Home (see `apply_pending`). Nothing else moves.
    fn apply_update_status(&mut self, cx: &mut EventCx) {
        if self.updates.revision() == self.update_revision {
            return;
        }
        let status = self.updates.status();
        self.update_revision = status.revision;
        let notice = status.notice_with_file().map(|(offer, file)| (offer.clone(), file));
        let dot = status.update().is_some();
        if notice != self.notice || dot != self.update_dot {
            self.notice = notice;
            self.update_dot = dot;
            cx.redraw();
        }
    }
    /// Reload status changes from Store without accepting older cached paths.
    pub(super) fn reload_home(&mut self) {
        // A summary the worker left (while another screen was on top, or
        // before a book opened) is in `home.json` already and may predate
        // writes since: it would replace what's read here. Keep its revision.
        if let Some((_, revision)) = self.library.take_home() {
            self.worker_home_revision = revision;
            self.prune_changes();
        }
        self.pending_home = self.store.home_summary().map(|mut summary| {
            if self.browsing_ready {
                summary.books.retain_mut(|e| {
                    if let Some(book) = self.index.books.iter().find(|b| b.id == e.book.id && b.available) {
                        e.book.path = book.path.clone();
                        true
                    } else {
                        false
                    }
                });
                summary.set_library_counts(self.collections.top_level_counts(&self.roots));
            }
            summary
        });
        // Browsing patched paths from the index, which has every edit. Before
        // browsing, the saved summary may predate a Home deletion: replay the
        // ones the worker's summaries don't have. A removal's count isn't
        // idempotent, so one the worker saved must not be replayed again.
        self.pending_home_revision =
            if self.browsing_ready { self.changes.last().map_or(0, |(r, _)| *r) } else { self.worker_home_revision };
    }
    pub(super) fn prune_changes(&mut self) {
        let acknowledged = self.index_revision.min(self.worker_home_revision);
        self.changes.retain(|(r, _)| *r > acknowledged);
    }
}

/// The Home and Library top bar's battery slot, between the title and the
/// search button. On a narrow screen with the Catalogs icon the title keeps
/// its width by starting the slot 1.5 mm later, and the slot runs on into
/// the empty part of search's touch target, up to a hair before its glyph,
/// so the percentage still fits beside a (smaller) battery glyph. The
/// battery isn't tappable, so sharing that air takes nothing from search.
pub(super) fn battery_slot(t: &Theme, narrow: bool, has_catalogs: bool, search: Rect) -> Rect {
    let search_left = search.x;
    if narrow && has_catalogs {
        let x = t.margin + t.mm(18.0);
        let right = search.center().x - t.icon / 2 - t.mm(0.8);
        Rect::new(x, 0, (right - x).max(0), t.top_bar)
    } else if narrow {
        let title_end = t.margin + t.mm(16.5);
        let avail = (search_left - title_end - t.mm(1.5)).max(0);
        let slot_w = t.mm(14.5).min(avail);
        let x = title_end + (avail - slot_w) / 2;
        Rect::new(x, 0, slot_w, t.top_bar)
    } else {
        let x = search_left - t.mm(16.2);
        let w = (search_left - x - t.mm(1.5)).max(0);
        Rect::new(x, 0, w, t.top_bar)
    }
}

/// Home or Library and any open book after the display turned (or the
/// interface font changed, `kept` holding the open book's reader), with the
/// settings screens (and setup) on top as they were.
pub fn relayout_stack(
    state: &RelayoutState,
    t: &Theme,
    screen: Rect,
    worker: Rc<Worker>,
    store: Store,
    net: std::sync::Arc<crate::screens::top_drawer::DrawerWorker>,
    kept: Option<KeptReader>,
) -> Vec<Box<dyn Screen>> {
    let waker = worker.waker();
    let books = Books::with_store(t, screen, worker, store.clone());
    relayout_stack_from(books, state, t, store, waker, net, kept)
}
/// [`relayout_stack`] with `Books` made by the caller (tests stub its library worker).
pub(super) fn relayout_stack_from(
    mut books: Books,
    state: &RelayoutState,
    t: &Theme,
    store: Store,
    waker: crate::platform::Waker,
    net: std::sync::Arc<crate::screens::top_drawer::DrawerWorker>,
    kept: Option<KeptReader>,
) -> Vec<Box<dyn Screen>> {
    let screen = books.screen;
    let library = books.library_snapshot();
    books.reopen_after_relayout(state, t, kept);
    // The KOReader import leaves out the book open under Settings.
    let open = books.open_book_id().map(str::to_owned);
    let mut screens: Vec<Box<dyn Screen>> = vec![Box::new(books)];
    if let Some(stats) = &state.in_stats {
        screens.push(Box::new(crate::screens::stats::StatsScreen::resume(
            t,
            screen,
            store.clone(),
            waker.clone(),
            stats,
        )));
    }
    let env = crate::screens::settings::Env {
        store: store.clone(),
        waker: waker.clone(),
        net,
        open_book: open.clone(),
        library,
    };
    screens.extend(crate::screens::settings::rebuild(&state.settings, t, screen, &env));
    if let Some(setup) = &state.setup {
        let setup = crate::screens::setup::SetupScreen::resume(t, screen, store, waker, setup);
        screens.push(Box::new(setup.with_open_book(open)));
    }
    screens
}
