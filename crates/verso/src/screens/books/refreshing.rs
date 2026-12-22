//! Building what Library and Search show: refresh, folder previews,
//! collections, grid geometry, paging, sort and view, and saving navigation.
//!
//! `jump_markers` gives the Go to page letters: only when the listing's first
//! characters never go backwards as the sort compares them (every digit
//! counts alike), the first new shown letter on each page.
use super::*;

impl Books {
    /// Loading the browsing model is explicitly deferred until the user asks for it.
    pub(super) fn prepare_browsing(&mut self) {
        if self.browsing_ready {
            return;
        }
        // Usually the worker's first pass has published the index with its
        // hierarchy by now; reading and building them here is the fallback.
        let snapshot = self.pending.take();
        let complete = snapshot.as_ref().is_none_or(|s| !s.partial);
        let (mut index, revision, built, groups) = snapshot.map_or_else(
            || (Arc::new(self.store.library()), 0, None, None),
            |s| (s.index, s.revision, s.collections, s.groups),
        );
        // Before browsing, only Home deletions can be queued. Their removals
        // are idempotent, so replaying them over the saved index is safe even
        // when the worker already saved them.
        let mut replayed = false;
        for (r, change) in &self.changes {
            if *r > revision {
                change.apply(Arc::make_mut(&mut index));
                replayed = true;
            }
        }
        self.index = index;
        self.books.clear_indexed();
        self.index_revision = revision;
        self.sort_keys.clear();
        let started = std::time::Instant::now();
        let prebuilt = self.use_collections(built, groups, replayed);
        log::info!(
            "startup stage: collections books={} elapsed_us={} prebuilt={prebuilt}",
            self.index.books.len(),
            started.elapsed().as_micros()
        );
        if complete {
            self.navigation.folder = self.collections.restore_for(self.navigation.folder.as_deref(), &self.roots);
            self.restore_group();
            self.home.set_library_counts(self.collections.top_level_counts(&self.roots));
        }
        self.browsing_ready = true;
    }
    pub(super) fn refresh(&mut self, t: &Theme) {
        if self.is_home() {
            self.refresh_home(t);
            // Whatever changed Home may have changed its book or its card.
            self.ensure_synopsis_read();
            return;
        }
        self.pending_opened = false;
        self.prepare_browsing();
        let started = std::time::Instant::now();
        let in_library = self.search.is_none();
        let top_level = self.is_top_level();
        self.back.enabled = !top_level;
        self.new_folder.enabled = self.navigation.folder.as_deref().is_some_and(|p| self.folder_creatable(p));
        let in_groups = in_library && self.in_groups();
        self.folders = if in_library && !in_groups {
            self.collections.children(self.navigation.folder.as_deref())
        } else {
            Vec::new()
        };
        self.shared_names = if self.navigation.folder.is_none() {
            self.collections.shared_names(&self.folders)
        } else {
            HashSet::new()
        };
        if in_groups && self.navigation.browse == Browse::Status {
            // A state change can empty the open group.
            let place = self.navigation.group_place();
            self.restore_group();
            if self.navigation.group_place() != place {
                self.pager.page = self.navigation.page();
            }
        }
        let group_view = in_groups.then(|| self.group_view());
        let ranks = self.sort_ranks();
        let folder = self.navigation.folder.as_ref().and_then(|p| self.collections.folders.get(p));
        let books = &self.index.books;
        let mut in_series = false;
        let mut shown: Vec<usize> = if let Some(view) = group_view {
            self.tiles = view.tiles;
            in_series = view.in_series;
            view.books.into_iter().filter(|&i| books.get(i).is_some_and(|b| b.available)).collect()
        } else {
            self.tiles = Vec::new();
            if let Some(search) = &self.search {
                (0..books.len())
                    .filter(|&i| books[i].available && search.cache.matches(&books[i], &search.folded, &search.scope))
                    .collect()
            } else {
                // The hierarchy was built from this index: its positions hold.
                folder.map_or_else(Vec::new, |f| f.indices.clone())
            }
        };
        if !in_series {
            sort::order_by_keys(books, self.sort_keys.get(books, self.sort, &ranks), &mut shown);
        }
        self.books = ShownBooks::Indexed(shown);
        // The resume card lives on Home only; Library and Search are plain grids.
        self.home_view.continue_id = None;
        self.home_view.continue_rect = Rect::default();
        self.home_view.continue_cover = Rect::default();
        self.home_view.continue_stacked = false;
        self.home_view.divider_y = None;
        self.home_view.library_card = Rect::default();
        self.home_view.stats_card = Rect::default();
        let landscape = self.screen.w > self.screen.h;
        let width = self.screen.w - 2 * t.margin;
        let pager_w = Pager::compact_width(t);
        let pager_h = t.mm(4.1);
        let grid_bottom = self.screen.bottom() - t.margin;
        if let Some(search) = &mut self.search {
            search.all.kind = if search.scope == Scope::All { ButtonKind::Primary } else { ButtonKind::Secondary };
            search.current.kind = if search.scope == Scope::All { ButtonKind::Secondary } else { ButtonKind::Primary };
            let y = t.top_bar + t.mm(2.0);
            let gap = t.mm(2.0);
            let header_y = if landscape {
                // One row for the field and scope so the top row of results
                // stays visible above the open keyboard.
                let w = (width * 2 / 5 - gap) / 2;
                let field_w = width - 2 * (w + gap);
                search.field.place(Rect::new(t.margin, y, field_w, t.target));
                search.all.place(Rect::new(t.margin + field_w + gap, y, w, t.target), t);
                search.current.place(Rect::new(self.screen.right() - t.margin - w, y, w, t.target), t);
                y + t.target + t.mm(1.8)
            } else {
                search.field.place(Rect::new(t.margin, y, width, t.target));
                let scope_y = y + t.target + gap;
                let w = (width - gap) / 2;
                search.all.place(Rect::new(t.margin, scope_y, w, t.target), t);
                search.current.place(Rect::new(t.margin + w + gap, scope_y, w, t.target), t);
                scope_y + t.target + t.mm(1.7)
            };
            let header_h = t.mm(7.0);
            let grid_top = header_y + header_h + t.mm(1.8);
            let area = Rect::new(t.margin, grid_top, width, (grid_bottom - grid_top).max(t.target));
            self.grid = library_grid(self.screen, area, self.books.len(), self.view, false, t);
            self.pager.set(self.pager.page, self.grid.paging().pages());
            self.grid.page = self.pager.page;
            search.page = self.pager.page;
            let header_cy = header_y + header_h / 2;
            let pager_rect =
                Rect::new(self.screen.right() - t.margin - pager_w, header_cy - pager_h / 2, pager_w, pager_h);
            self.pager.place(pager_rect, t);
            let sort_cx = if self.pager.visible() {
                pager_rect.x - t.mm(6.0) - t.icon / 2
            } else {
                self.screen.right() - t.margin - t.icon / 2
            };
            self.sort_button.place_at(Point::new(sort_cx, header_cy), t);
            self.header = Rect::new(t.margin, header_y, 0, header_h);
            self.update_header_rect(t);
            self.path_rect = Rect::default();
        } else {
            let header_y = t.top_bar + t.mm(LIBRARY_HEADER_TOP_MM);
            let back_cy = header_y + t.mm(3.6);
            // At the top level the controls center on the title and its
            // subtitle together; inside a folder they share the title line
            // with Back, where a long title runs up beside them.
            let controls_cy = if self.is_top_level() { header_y + t.mm(5.7) } else { back_cy };
            self.grid = self.browsing_grid(self.lead() + self.books.len(), self.folders_only(), t);
            self.pager.set(self.pager.page, self.grid.paging().pages());
            self.grid.page = self.pager.page;
            let pager_rect =
                Rect::new(self.screen.right() - t.margin - pager_w, controls_cy - pager_h / 2, pager_w, pager_h);
            self.pager.place(pager_rect, t);
            self.back.place_at(Point::new(t.margin + t.icon / 2, back_cy), t);
            let new_folder_cx = if self.pager.visible() {
                pager_rect.x - t.mm(6.0) - t.icon / 2
            } else {
                self.screen.right() - t.margin - t.icon / 2
            };
            self.new_folder.place_at(Point::new(new_folder_cx, controls_cy), t);
            // No New folder in a view of groups: Sort takes its place.
            let sort_cx = if self.in_groups() { new_folder_cx } else { new_folder_cx - t.target };
            self.sort_button.place_at(Point::new(sort_cx, controls_cy), t);
            self.update_header_rect(t);
            self.header = Rect::default();
        }
        if self.missing_shown() {
            // Under the message the empty state draws at the grid's top.
            let w = (self.screen.w - 2 * t.margin).min(t.mm(70.0));
            self.home_view.folders.place(Rect::new(t.margin, self.grid.rect().y + t.mm(30.0), w, t.button_h), t);
        }
        self.load_page_states();
        self.retain_selection();
        self.prioritize();
        log::debug!("startup stage: view books={} elapsed_us={}", self.books.len(), started.elapsed().as_micros());
    }
    /// Drops the decoded covers and the prefetcher's queue; the next draw
    /// asks for the neighbouring pages' covers again.
    pub(super) fn clear_thumbnails(&mut self) {
        self.thumbnails.clear();
        self.neighbours_due = true;
    }
    /// Covers of visible books come first, then those of visible previews.
    /// List shows neither.
    pub(super) fn prioritize(&mut self) {
        self.neighbours_due = true;
        if self.list() {
            self.library.prioritize(Vec::new());
            return;
        }
        self.pick_previews();
        let mut ids: Vec<_> = self.home_view.continue_id.iter().cloned().collect();
        ids.extend(self.grid.cells().iter().filter_map(|(i, _)| self.grid_book(*i)).map(|b| b.id.clone()));
        for folder in self.visible_folders() {
            ids.extend(self.preview_books(folder).map(|b| b.id.clone()));
        }
        for (i, _) in self.grid.cells() {
            if let Some(tile) = self.tile(i) {
                ids.extend(self.tile_previews(tile).into_iter().map(|b| b.id.clone()));
            }
        }
        self.library.prioritize(ids);
    }
    /// The books `folder`'s tile shows: the prefix of its pick the mode uses.
    pub(super) fn preview_books(&self, folder: &std::path::Path) -> impl Iterator<Item = &Book> {
        let picks = self.previews.get(folder).unwrap_or_default();
        picks.iter().take(self.folder_preview.slots()).filter_map(|&i| self.index.books.get(i))
    }
    pub(super) fn visible_folders(&self) -> impl Iterator<Item = &PathBuf> {
        self.grid.cells().into_iter().filter_map(|(i, _)| self.folders.get(i))
    }
    /// Folders on the current page and the pages either side of it.
    fn nearby_folders(&self) -> impl Iterator<Item = &PathBuf> {
        let page = self.grid.page;
        (page.saturating_sub(1)..=page + 1)
            .flat_map(|p| self.grid.cells_for_page(p))
            .filter_map(|(i, _)| self.folders.get(i))
    }
    /// Picks previews for the folder tiles on the current page and the pages
    /// either side, which the prefetcher prepares. The opened order is read
    /// on first need, so views without folders read nothing.
    fn pick_previews(&mut self) {
        let page = self.grid.page;
        let nearby_tiles: Vec<usize> = (page.saturating_sub(1)..=page + 1)
            .flat_map(|p| self.grid.cells_for_page(p))
            .filter_map(|(i, _)| self.tile(i).map(|_| i - self.folders.len()))
            .collect();
        if self.folder_preview == FolderPreview::Icon
            || (self.nearby_folders().next().is_none() && nearby_tiles.is_empty())
        {
            return;
        }
        if !self.previews.has_order() {
            let started = std::time::Instant::now();
            let opened = self.store.opened().unwrap_or_default();
            self.previews.set_order(&opened);
            log::debug!("opened order: {} books in {:?}", opened.books.len(), started.elapsed());
        }
        let started = std::time::Instant::now();
        let folders: Vec<_> = self.nearby_folders().cloned().collect();
        self.previews.update(&self.index, &self.collections, &folders);
        let tiles = nearby_tiles.iter().map(|&i| (self.tiles[i].place.as_str(), self.tiles[i].books.as_slice()));
        self.previews.update_groups(&self.index, tiles);
        log::debug!(
            "folder previews: {} folders, {} groups in {:?}",
            folders.len(),
            nearby_tiles.len(),
            started.elapsed()
        );
    }
    /// The opened order when the sort needs it (Recently read), read on first
    /// need as folder previews read it.
    fn sort_ranks(&mut self) -> Arc<Ranks> {
        if self.sort != Sort::RecentlyRead {
            return Arc::default();
        }
        if !self.previews.has_order() {
            let opened = self.store.opened().unwrap_or_default();
            self.previews.set_order(&opened);
        }
        self.previews.ranks().unwrap_or_default()
    }
    /// Every new index or folder list goes through here, so preview picks and
    /// sort keys, which hold index positions, never outlive their index.
    pub(super) fn rebuild_collections(&mut self) {
        self.collections = Arc::new(Collections::from_index(&self.index, &self.roots));
        self.groups = None;
        self.index_states_changed();
        self.previews.index_changed();
        self.sort_keys.clear();
    }
    /// Takes a hierarchy the worker built for the index just applied, unless
    /// the folder list changed since or edits were replayed over that index.
    /// Returns whether it could.
    pub(super) fn use_collections(
        &mut self,
        built: Option<(Vec<PathBuf>, Arc<Collections>)>,
        groups: Option<Arc<Groups>>,
        replayed: bool,
    ) -> bool {
        match built {
            Some((roots, collections)) if roots == self.roots && !replayed => {
                self.collections = collections;
                self.groups = groups;
                // Previews pick by cover; the sort keys don't look at one
                // (callers drop them when the index changed otherwise).
                self.index_states_changed();
                self.previews.index_changed();
                true
            }
            _ => {
                self.rebuild_collections();
                false
            }
        }
    }
    /// Browsing grid layout (outside search) for `count` items, in rows of
    /// one line when the view holds only folders (List).
    /// Shared by `refresh` and Home's off-thread warm-up so prefetched cover
    /// sizes match the browsing grid pixel-for-pixel.
    pub(super) fn browsing_grid(&self, count: usize, folders_only: bool, t: &Theme) -> Grid {
        Self::browsing_grid_for(self.screen, count, self.view, folders_only, t)
    }
    pub(super) fn browsing_grid_for(
        screen: Rect,
        count: usize,
        view: LibraryView,
        folders_only: bool,
        t: &Theme,
    ) -> Grid {
        let top = t.top_bar + t.mm(LIBRARY_HEADER_TOP_MM) + t.mm(LIBRARY_HEADER_H_MM) + t.mm(LIBRARY_HEADER_GAP_MM);
        let bottom = screen.bottom() - t.margin;
        let area = Rect::new(t.margin, top, screen.w - 2 * t.margin, (bottom - top).max(t.target));
        library_grid(screen, area, count, view, folders_only, t)
    }
    /// A book's cover in grid cell `cell`. Every cell's cover has the size
    /// of the narrowest cell's, so a page draws one tile thumbnail size.
    pub(super) fn cover_rect(&self, cell: Rect, t: &Theme) -> Rect {
        if self.is_home() { home_recent_cover_rect(&self.grid, cell, t) } else { grid_cover_rect(&self.grid, cell, t) }
    }
    /// A folder tile's preview or icon area in `cell`, above its labels; the
    /// same size in every cell, like covers.
    pub(super) fn folder_rect(&self, cell: Rect, parent_line: bool, t: &Theme) -> Rect {
        grid_folder_rect(&self.grid, cell, parent_line, t)
    }
    /// The covers on the pages either side of the current one, next page
    /// first, for the prefetcher to decode while this one is on screen.
    pub(super) fn neighbour_covers(&self, t: &Theme) -> Vec<CoverSpec> {
        if self.list() {
            return Vec::new();
        }
        let page = self.grid.page;
        self.page_covers(t, [Some(page + 1), page.checked_sub(1)].into_iter().flatten())
    }
    /// The covers drawn on `pages` of the browsing grid, in that order.
    pub(super) fn page_covers(&self, t: &Theme, pages: impl IntoIterator<Item = usize>) -> Vec<CoverSpec> {
        let mut specs = Vec::new();
        let mut add = |book: &Book, rect: Rect, fit: Fit| specs.extend(CoverSpec::of(&book.id, &book.cover, rect, fit));
        for p in pages {
            for (i, cell) in self.grid.cells_for_page(p) {
                if let Some(path) = self.folders.get(i) {
                    let parent_line = self.shared_names.contains(&collections::name(path));
                    let picks: Vec<&Book> = self.preview_books(path).collect();
                    let r = self.folder_rect(cell, parent_line, t);
                    for (k, rect, fit) in folder_tile::covers(self.folder_preview, picks.len(), r, t) {
                        add(picks[k], rect, fit);
                    }
                } else if let Some(tile) = self.tile(i) {
                    let picks = self.tile_previews(tile);
                    let r = self.folder_rect(cell, false, t);
                    for (k, rect, fit) in folder_tile::covers(self.folder_preview, picks.len(), r, t) {
                        add(picks[k], rect, fit);
                    }
                } else if let Some(book) = self.grid_book(i) {
                    add(book, self.cover_rect(cell, t), Fit::Cover);
                }
            }
        }
        specs
    }
    /// Items ahead of the books in the grid: folders, or group tiles.
    pub(super) fn lead(&self) -> usize {
        self.folders.len() + self.tiles.len()
    }
    pub(super) fn shown_book(&self, i: usize) -> Option<&Book> {
        self.books.get(&self.index.books, i)
    }
    pub(super) fn shown_books(&self) -> impl DoubleEndedIterator<Item = &Book> {
        self.books.iter(&self.index.books)
    }
    pub(super) fn grid_book(&self, i: usize) -> Option<&Book> {
        i.checked_sub(self.lead()).and_then(|i| self.shown_book(i))
    }
    pub(super) fn visible_book_ids(&self) -> Vec<String> {
        self.grid.cells().into_iter().filter_map(|(i, _)| self.grid_book(i).map(|b| b.id.clone())).collect()
    }
    pub(super) fn save_navigation(&mut self) {
        if let Some(search) = &mut self.search {
            search.page = self.pager.page;
            return;
        }
        if self.is_home() {
            return;
        }
        self.navigation.set_page(self.pager.page);
        self.navigation_unsaved = true;
    }
    /// Hands navigation and sort changes to the writer thread once their frame
    /// is on screen. A synced write took 5–951 ms on the Kindle (measured); on
    /// the UI thread it held back the frame, and later the next touch.
    pub(super) fn persist_navigation(&mut self) {
        if std::mem::take(&mut self.navigation_unsaved)
            && let Err(e) = self.navigation_writer.save(self.navigation.clone())
        {
            let err = format!("{e:#}");
            let msg = self.l10n.fmt("library-save-nav-error", &[("error", err.as_str().into())]);
            self.navigation_failed(anyhow::anyhow!(msg));
        }
        if std::mem::take(&mut self.choices_unsaved)
            && let Err(e) = self.navigation_writer.save_choices(Choices { sort: self.sort, view: self.view })
        {
            let err = format!("{e:#}");
            let msg = self.l10n.fmt("library-save-choices-error", &[("error", err.as_str().into())]);
            self.navigation_failed(anyhow::anyhow!(msg));
        }
    }
    /// Advances `settings_seen` past our own completed background sort and
    /// view writes so they don't look like external edits and trigger `prelayout_due`.
    pub(super) fn drain_sort_saves(&mut self) {
        for (before, after) in self.navigation_writer.choice_saves() {
            if before == self.settings_seen {
                self.settings_seen = after;
            }
        }
    }
    /// Sleep, quit, relayout and opening Settings/Transfer wait until the
    /// newest navigation and sort are durably written.
    pub(super) fn flush_navigation(&mut self) {
        self.persist_navigation();
        if let Err(e) = self.navigation_writer.flush() {
            // The writer reported this failure too; show it once.
            self.navigation_writer.errors().for_each(drop);
            self.navigation_failed(e);
        }
        self.drain_sort_saves();
    }
    /// Shown as a toast at the next tick.
    pub(super) fn navigation_failed(&mut self, e: anyhow::Error) {
        self.navigation_error = Some((std::time::Instant::now(), format!("{e:#}")));
    }
    /// Flashes only the browsing grid (covering its previous and current bounds)
    /// so the top bar, tabs and other chrome stay steady. Rows of text in List
    /// have no pictures to clean and take `Ui`.
    pub(super) fn refresh_grid(&self, cx: &mut EventCx, previous: Rect) {
        let current = self.grid.rect();
        let rect = match (previous.w > 0 && previous.h > 0, current.w > 0 && current.h > 0) {
            (true, true) => previous.union(&current),
            (true, false) => previous,
            (false, true) => current,
            (false, false) => {
                cx.redraw();
                return;
            }
        };
        cx.refresh(rect, if self.list() { RefreshMode::Ui } else { RefreshMode::Clean });
    }
    /// Shows another page of the browsing grid: arrows, swipes and the page jump.
    pub(super) fn go_to_page(&mut self, page: usize, cx: &mut EventCx) {
        self.pager.set(page, self.pager.pages);
        self.grid.page = self.pager.page;
        self.load_page_states();
        self.prioritize();
        self.save_navigation();
        self.page_changed |= self.list();
        self.refresh_grid(cx, self.grid.rect());
    }
    /// The jump sheet's letter markers for a listing: on each page, the first
    /// letter not seen on an earlier page (a page with nothing new gets
    /// none), and none at all when the listing isn't alphabetical. `texts`
    /// is each item's sort text in display order (`page_start`'s),
    /// `per_page` the paging. One pass, with no allocation per ASCII item.
    pub(super) fn jump_markers<'a>(texts: impl IntoIterator<Item = &'a str>, per_page: usize) -> Vec<(char, usize)> {
        if per_page == 0 {
            return Vec::new();
        }
        let mut prev: Option<char> = None;
        let mut seen: Vec<char> = Vec::new();
        let mut markers: Vec<(char, usize)> = Vec::new();
        for (i, text) in texts.into_iter().enumerate() {
            let Some(first) = text.chars().next() else { continue };
            // The order check: first characters as the sort compares them
            // (lowercased, not folded, every digit alike) never go backwards.
            let key = sort_first(first);
            if prev.is_some_and(|p| key < p) {
                return Vec::new();
            }
            prev = Some(key);
            let Some(letter) = shown_letter(first) else { continue };
            if seen.contains(&letter) {
                continue;
            }
            seen.push(letter);
            let page = i / per_page;
            if markers.last().is_none_or(|&(_, p)| p != page) {
                markers.push((letter, page));
            }
        }
        markers
    }
    pub(super) fn jump_markers_for_listing(&self) -> Vec<(char, usize)> {
        let started = std::time::Instant::now();
        let markers = if self.navigation.browse == Browse::Status && self.search.is_none() {
            Vec::new()
        } else {
            let per_page = self.grid.paging().per_page.max(1);
            let folders: Vec<String> = self.folders.iter().map(|p| folder_name(p, self.l10n)).collect();
            let texts = folders
                .iter()
                .map(String::as_str)
                .chain(self.tiles.iter().map(|t| t.sort.as_str()))
                .chain(self.shown_books().map(|b| self.sort.page_label(b)));
            Self::jump_markers(texts, per_page)
        };
        if self.books.len() + self.folders.len() + self.tiles.len() > 200 {
            log::debug!("jump markers for {} items took {:?}", self.lead() + self.books.len(), started.elapsed());
        }
        markers
    }
    /// What the jump sheet shows for `page`: the first folder's name, or the
    /// first book's text in the current sort.
    pub(super) fn page_start(&self, page: usize) -> String {
        let i = page * self.grid.paging().per_page;
        if let Some(path) = self.folders.get(i) {
            return folder_name(path, self.l10n);
        }
        if let Some(tile) = self.tile(i) {
            return tile.name.clone();
        }
        self.grid_book(i).map_or_else(String::new, |b| self.sort.page_label(b).to_owned())
    }
    pub(super) fn open_sort_menu(&mut self, t: &Theme) {
        let items =
            Sort::ALL.iter().map(|&s| (None, crate::screens::format::sort_label(s, self.l10n).into_owned())).collect();
        let button = self.sort_button.rect();
        let area = Rect { y: self.screen.y + t.top_bar, h: self.screen.h - t.top_bar, ..self.screen };
        // Compact rows: five short words don't need full-height rows.
        let anchor = Point::new(button.center().x, button.bottom());
        let tiles = self.l10n.t("library-view-tiles");
        let list = self.l10n.t("library-view-list");
        let view = Segmented::texts(
            &[tiles.as_ref(), list.as_ref()],
            LibraryView::ALL.iter().position(|&v| v == self.view).unwrap_or(0),
        );
        let choice = Some((self.l10n.t("library-view-label").into_owned(), view));
        let mut menu = PopupMenu::open_with_choice(items, anchor, area, t, t.mm(SORT_ROW_MM), choice);
        menu.set_checked(Sort::ALL.iter().position(|&s| s == self.sort));
        self.overlay = Some(Overlay::Sort(menu));
    }
    /// Switches to `sort` and shows page 1 in it; persistence goes to
    /// `verso-navigation` after the frame presents. Only the grid flashes, as
    /// in paging; the pager and the menu's area take a `Ui` pass.
    pub(super) fn set_sort(&mut self, sort: Sort, cx: &mut EventCx) {
        if sort == self.sort {
            return;
        }
        log::info!("library sort: {sort:?}");
        self.sort = sort;
        self.choices_unsaved = true;
        self.warm_seq = self.warm_seq.wrapping_add(1);
        let previous = self.grid.rect();
        self.pager.page = 0;
        if !self.navigation.folder_pages.is_empty() || !self.navigation.group_pages.is_empty() {
            self.navigation.folder_pages.clear();
            self.navigation.group_pages.clear();
            self.navigation_unsaved = true;
        }
        self.refresh(cx.theme);
        self.refresh_grid(cx, previous);
    }
    /// Switches Library and Search to `view`; persistence goes to
    /// `verso-navigation` after the frame presents, like the sort.
    pub(super) fn set_view(&mut self, view: LibraryView, cx: &mut EventCx) {
        if view == self.view {
            return;
        }
        let previous = self.grid.rect();
        self.switch_view(view, cx.theme);
        self.choices_unsaved = true;
        self.refresh_grid(cx, previous);
    }
    /// Shows `view` from the page holding the first item on screen now.
    pub(super) fn switch_view(&mut self, view: LibraryView, t: &Theme) {
        log::info!("library view: {view:?}");
        let first = self.grid.page * self.grid.paging().per_page;
        self.view = view;
        self.warm_seq = self.warm_seq.wrapping_add(1);
        if self.is_home() {
            self.warm_due = true;
            return;
        }
        self.refresh(t);
        self.pager.set(first / self.grid.paging().per_page.max(1), self.pager.pages);
        self.grid.page = self.pager.page;
        self.load_page_states();
        self.save_navigation();
        self.prioritize();
    }
    /// Updates the Library or Search header bounds when controls
    /// (Back, Sort and `New folder`, compact pager) appear or hide.
    pub(super) fn update_header_rect(&mut self, t: &Theme) {
        if self.is_home() {
            return;
        }
        if self.search.is_some() {
            let right = if self.show_sort() {
                self.sort_button.rect().x - t.mm(1.5)
            } else if self.pager.visible() {
                self.pager.rect().x - t.mm(3.0)
            } else {
                self.screen.right() - t.margin
            };
            self.header = Rect::new(t.margin, self.header.y, (right - t.margin).max(0), self.header.h);
            return;
        }
        let header_y = t.top_bar + t.mm(LIBRARY_HEADER_TOP_MM);
        let header_h = t.mm(LIBRARY_HEADER_H_MM);
        let left = if self.is_top_level() {
            t.margin
        } else {
            (t.margin + t.icon + t.mm(2.0)).max(self.back.rect().right() + t.mm(0.5))
        };
        let right = if self.show_sort() {
            self.sort_button.rect().x - t.mm(1.5)
        } else if self.show_new_folder() {
            self.new_folder.rect().x - t.mm(1.5)
        } else if self.pager.visible() {
            self.pager.rect().x - t.mm(3.0)
        } else {
            self.screen.right() - t.margin
        };
        let right = self.place_browse(right, t);
        self.path_rect = Rect::new(left, header_y, (right - left).max(0), header_h);
    }
}

/// A text's first character as the sort compares it (`Natural`):
/// lowercased, not folded, and every ASCII digit alike, since a digit run
/// sorts by its length first (`300` before `2001`). A multi-char
/// lowercase compares by its first char.
fn sort_first(c: char) -> char {
    if c.is_ascii_digit() {
        return '0';
    }
    c.to_lowercase().next().unwrap_or(c)
}

/// The letter a jump marker shows for a text starting with `c`: `c`
/// uppercased and folded as search folds it (`É` shows as `E`); every
/// digit is `#`. None when it is neither a letter nor a digit: a leading
/// quote or bracket sorts ahead of the letters, so the letter after it
/// would mark the wrong page.
fn shown_letter(c: char) -> Option<char> {
    if !c.is_alphanumeric() {
        return None;
    }
    if c.is_ascii() {
        return Some(if c.is_ascii_digit() { '#' } else { c.to_ascii_uppercase() });
    }
    let folded = crate::library::search::fold(&c.to_string());
    let first = folded.chars().next()?;
    if first.is_ascii_digit() {
        return Some('#');
    }
    first.to_uppercase().next()
}
