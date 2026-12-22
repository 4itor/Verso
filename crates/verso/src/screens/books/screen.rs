//! `impl Screen` for `Books`: drawing, keys, ticks, background work,
//! sleep and wake, and the sleep picture or cover.
use super::*;

impl Books {
    /// The style of a top-bar title (Home, Search): shrunk as button labels
    /// are where a translation is longer than the room left of the battery
    /// on a 6" screen.
    pub(super) fn top_title_fit(&self, text: &mut crate::gfx::TextRenderer, title: &str, t: &Theme) -> TextStyle {
        // Lower than a button label goes: Turkish "Ana sayfa" on a 6" screen.
        crate::ui::widgets::button::shrink_to(text, title, top_title_style(t, self.screen), self.title_rect.w, 0.7)
    }
    /// Library folder header subtitle: `paste_reason_with(l10n)` whenever Paste
    /// is disabled, otherwise `"Scanning…"` or the smart folder/book count
    /// (counting all books in this folder and its subfolders).
    #[cfg(test)]
    pub(super) fn library_subtitle(&self) -> String {
        self.library_subtitle_with(self.l10n)
    }
    pub(super) fn library_subtitle_with(&self, l10n: L10n) -> String {
        if let Some(reason) = self.paste_reason_with(l10n) {
            reason.into_owned()
        } else if self.in_groups() {
            self.group_subtitle(l10n)
        } else if self.scanning {
            l10n.t("library-scanning").into_owned()
        } else {
            smart_counts(self.folders.len(), self.collections.book_count(self.navigation.folder.as_deref()), l10n)
        }
    }
    /// The next sleep picture, or none (no ready pictures, or the one chosen
    /// doesn't load). In order, its name is saved once it's on the panel,
    /// also when it doesn't load, so the next sleep moves past it.
    fn sleep_picture(&mut self, width: u32, height: u32, settings: &crate::store::Settings) -> Option<SleepArt> {
        let order = settings.sleep_order;
        let pictures = self.library.sleep_pictures();
        let last = match order {
            SleepOrder::InOrder => std::fs::read_to_string(self.store.sleep_cache_dir().join(sleep::LAST)).ok(),
            SleepOrder::Shuffle | SleepOrder::Selected => None,
        };
        let selected = match order {
            SleepOrder::Selected => settings.sleep_picture.as_deref(),
            SleepOrder::Shuffle | SleepOrder::InOrder => None,
        };
        let ready = self.sleep_chooser.next(&pictures.ready, order, last.as_deref().map(str::trim), selected)?;
        if order == SleepOrder::InOrder {
            self.sleep_shown = Some(ready.name.clone());
        }
        match sleep::load(&ready.path, width, height, self.store.color_mode()) {
            Ok(picture) => Some(SleepArt::Picture(picture, settings.sleep_background)),
            Err(e) => {
                log::warn!("sleep picture unavailable: {e:#}");
                None
            }
        }
    }
    /// The open book's cover, or the last-read one, or its title.
    fn sleep_cover(&self, width: u32, height: u32) -> Option<SleepArt> {
        let book = if let Some(reader) = &self.reader {
            if self.browsing_ready {
                self.index.books.iter().find(|b| b.id == reader.book_id() && b.available)?
            } else {
                self.book(reader.book_id())?
            }
        } else if self.is_home() {
            &self
                .home
                .books
                .iter()
                .filter(|e| e.book.available && e.status.last_opened > 0)
                .max_by_key(|e| e.status.last_opened)?
                .book
        } else {
            // Only shown books have cached states. The Home summary holds the
            // most recently opened books, so together they find the newest.
            let summary: HashMap<_, _> =
                self.home.books.iter().map(|e| (e.book.id.as_str(), e.status.last_opened)).collect();
            let opened = |b: &Book| {
                let cached = self.states.get(&b.id).map_or(0, |s| s.last_opened);
                cached.max(summary.get(b.id.as_str()).copied().unwrap_or(0))
            };
            self.index.books.iter().filter(|b| b.available && opened(b) > 0).max_by_key(|b| opened(b))?
        };
        let color = self.store.color_mode();
        let settings = self.store.settings();
        let fill = settings.sleep_cover_fit == crate::store::SleepFit::Fill;
        let background = settings.sleep_cover_background;
        let key = covers::key(book, color, false);
        let path = covers::sleep_path(&self.store, &key, width, height, fill, background);
        match covers::load_sleep(&path, width, height, color) {
            Ok(image) => Some(SleepArt::Cover(image)),
            Err(e) => {
                // The chosen background's cover isn't ready yet (say, just
                // after switching): the other background's, same fit,
                // beats the title until the worker re-renders.
                let other = match background {
                    crate::store::SleepBackground::White => crate::store::SleepBackground::Black,
                    _ => crate::store::SleepBackground::White,
                };
                let other_path = covers::sleep_path(&self.store, &key, width, height, fill, other);
                match covers::load_sleep(&other_path, width, height, color) {
                    Ok(image) => Some(SleepArt::Cover(image)),
                    Err(other_err) => {
                        log::debug!("prepared sleep cover unavailable: {e:#}; {other_err:#}");
                        let title = crate::screens::reader::book_title(book);
                        Some(SleepArt::Title { title, authors: book.metadata.authors.clone() })
                    }
                }
            }
        }
    }
}

/// The dot on the Settings icon while an update is available.
fn draw_dot(cx: &mut DrawCx, icon: Rect) {
    let t = cx.theme;
    let r = t.mm(0.9) as f32;
    let c = icon.center();
    let (x, y) = ((c.x + t.icon / 2) as f32 - r * 0.4, (c.y - t.icon / 2) as f32 + r * 0.4);
    // A paper ring keeps it apart from the gear's outline.
    cx.canvas.fill_circle(x, y, r + t.hairline as f32 * 2.0, crate::ui::theme::PAPER);
    cx.canvas.fill_circle(x, y, r, INK);
}
impl Screen for Books {
    fn name(&self) -> &'static str {
        match &self.reader {
            Some(reader) => reader.name(),
            None if self.search.is_some() => "Search",
            None if self.is_home() => "Home",
            None => "Library",
        }
    }
    fn fills_canvas(&self) -> bool {
        self.reader.as_ref().is_some_and(Screen::fills_canvas)
    }
    fn keeps_canvas(&self) -> bool {
        self.reader.as_ref().is_some_and(Screen::keeps_canvas)
    }
    fn paces_flashes(&self) -> bool {
        self.reader.is_some()
    }
    fn take_page_change(&mut self) -> bool {
        std::mem::take(&mut self.page_changed)
    }
    fn take_reader(&mut self) -> Option<KeptReader> {
        let (reader, path) = (self.reader.take()?, self.reader_path.take()?);
        Some(KeptReader { reader, path })
    }
    /// The index Books would show: a newer finished snapshot waiting
    /// behind Home wins over the applied one; the worker's published
    /// index covers a Books that has applied neither yet. Never a wait,
    /// and the applied index is shared, not cloned: while Home is up a
    /// partial pass must not hide the library folders a scan found, so
    /// only a finished snapshot
    /// displaces the applied index, which starts empty.
    fn library_snapshot(&self) -> Option<Arc<LibraryIndex>> {
        if let Some(snapshot) = &self.pending
            && !snapshot.partial
        {
            return Some(snapshot.index.clone());
        }
        if self.browsing_ready || !self.index.books.is_empty() {
            return Some(self.index.clone());
        }
        self.library.current_nowait()
    }
    fn relayout_state(&self, state: &mut RelayoutState) {
        state.open_book = self.open_book_id().map(str::to_owned);
        state.next_book = self.reader.as_ref().and_then(Reader::cached_next_book).cloned();
        state.library_open = self.is_in_library();
        state.book_generation = self.reader.as_ref().map_or(self.generation, Reader::generation);
    }
    /// Home and Library in their normal states: no book, sheet, menu,
    /// search, multi-select or Cut-and-paste.
    fn allows_top_drawer(&self) -> bool {
        if let Some(reader) = &self.reader {
            return reader.allows_top_drawer();
        }
        !self.overlay_open() && self.search.is_none() && self.selection.is_none() && self.carry.is_none()
    }
    fn draw(&mut self, cx: &mut DrawCx) {
        if let Some(reader) = &mut self.reader {
            reader.draw(cx);
            return;
        }
        let t = cx.theme;
        self.thumbnails.home = self.is_home();
        let paste_enabled = self.paste_reason_with(cx.l10n).is_none();
        if let Some(selection) = &mut self.selection {
            selection.paste.enabled = paste_enabled;
            selection.draw(cx);
        } else {
            let title = if self.is_home() {
                Some(cx.l10n.t("home-title"))
            } else if self.search.is_some() {
                Some(cx.l10n.t("library-search-title"))
            } else {
                None
            };
            if let Some(title) = title {
                let style = self.top_title_fit(cx.text, &title, t);
                cx.line(&title, style, self.title_rect, HAlign::Left);
            } else {
                self.home_action.draw(cx);
            }
            cx.battery_indicator(self.battery_rect);
            self.search_action.draw(cx);
            self.rescan_action.draw(cx);
            if self.has_catalogs {
                self.catalogs_action.draw(cx);
            }
            self.transfer_action.draw(cx);
            self.settings_action.draw(cx);
            if self.update_dot {
                draw_dot(cx, self.settings_action.rect());
            }
            self.exit.draw(cx);
        }
        if let Some(search) = &mut self.search {
            search.field.draw(cx);
            search.all.draw(cx);
            search.current.draw(cx);
            let label = match &search.scope {
                Scope::All => counted(self.books.len(), CountNoun::Result, cx.l10n),
                Scope::Collection { folder, .. } => {
                    format!(
                        "{} · {}",
                        counted(self.books.len(), CountNoun::Result, cx.l10n),
                        crate::gfx::isolate_bidi(&folder_name(folder, cx.l10n))
                    )
                }
                Scope::Group(name, _) => {
                    format!(
                        "{} · {}",
                        counted(self.books.len(), CountNoun::Result, cx.l10n),
                        crate::gfx::isolate_bidi(name)
                    )
                }
            };
            cx.line(&label, t.heading, self.header, HAlign::Left);
            if self.show_sort() {
                self.sort_button.draw(cx);
            }
            self.pager.draw(cx);
        }
        if !self.is_home() && self.search.is_none() {
            if !self.is_top_level() {
                self.back.draw(cx);
            }
            let title_w = self.path_text_width(cx.text, t, cx.l10n);
            let title = if self.in_groups() {
                browse::fit_breadcrumb(
                    cx.text,
                    &self.breadcrumb_with(cx.l10n),
                    folder_title_style(t, self.screen),
                    title_w,
                )
            } else {
                self.navigation
                    .folder
                    .as_deref()
                    .map(|p| folder_name(p, cx.l10n))
                    .unwrap_or_else(|| cx.l10n.t("library-title").into_owned())
            };
            cx.line(
                &title,
                folder_title_style(t, self.screen),
                Rect::new(self.path_rect.x, self.path_rect.y, title_w, t.mm(6.4)),
                HAlign::Left,
            );
            let subtitle = self.library_subtitle_with(cx.l10n);
            let sub_style = if self.paste_reason_with(cx.l10n).is_some()
                && cx.text.width(&subtitle, t.small) > self.path_rect.w as f32
            {
                t.caption.gray(INK2)
            } else {
                t.small.gray(INK2)
            };
            cx.line(
                &subtitle,
                sub_style,
                Rect::new(self.path_rect.x, self.path_rect.y + t.mm(7.1), self.path_rect.w, t.mm(3.8)),
                HAlign::Left,
            );
            if self.show_new_folder() {
                self.new_folder.draw(cx);
            }
            if self.show_sort() {
                self.sort_button.draw(cx);
            }
            self.draw_browse(cx);
            self.pager.draw(cx);
        }
        if self.is_home() {
            self.draw_continue(cx);
        }
        if self.is_home() && !self.books.is_empty() {
            let key = if self.home.recents(1).is_empty() { "home-start-reading" } else { "home-recent-heading" };
            cx.line(&cx.l10n.t(key), t.heading, self.header, HAlign::Left);
        }
        let row_status = if self.list() { rows::status_width(cx) } else { 0 };
        for (i, cell) in self.grid.cells() {
            if self.list() {
                self.draw_row(cx, i, cell, row_status);
                continue;
            }
            if let Some(path) = self.folders.get(i) {
                let folder = &self.collections.folders[path];
                let name = folder_name(path, cx.l10n);
                // The collision check uses the folder's own name; shared_names
                // never counts the store folder.
                let parent_line = self.shared_names.contains(&collections::name(path));
                let r = self.folder_rect(cell, parent_line, t);
                // Fields, not preview_books, so the cache can be borrowed too.
                let picks: Vec<&Book> = self
                    .previews
                    .get(path)
                    .unwrap_or_default()
                    .iter()
                    .take(self.folder_preview.slots())
                    .filter_map(|&i| self.index.books.get(i))
                    .collect();
                let pressed = self.grid.pressed() == Some(i);
                let tile = folder_tile::Tile {
                    mode: self.folder_preview,
                    books: &picks,
                    count: folder.count,
                    r,
                    cell,
                    name: &name,
                    subtitle: folder_subtitle(folder, cx.l10n),
                    pressed,
                    // Like book covers: no Ui hint while selecting, so the
                    // fast circular badge keeps its own mode.
                    ui_hint: !pressed && self.selection.is_none(),
                };
                let front = folder_tile::draw_tile(cx, tile, &self.store, &mut self.thumbnails);
                if parent_line {
                    let context = path.parent().map(|p| p.display().to_string()).unwrap_or_default();
                    let context = path_tail(cx.text, &context, t.caption, cell.w);
                    // Under the name.
                    let y = r.bottom() + t.mm(1.1) + t.mm(3.5);
                    cx.line(&context, t.caption.gray(INK2), Rect::new(cell.x, y, cell.w, t.mm(3.2)), HAlign::Left);
                }
                if self.selection.is_some() {
                    self.draw_tick(cx, Target::Folder(path.clone()), cell, front);
                }
                continue;
            }
            if self.tile(i).is_some() {
                self.draw_group_tile(cx, i, cell);
                continue;
            }
            let Some(book) = self.books.get(&self.index.books, i - self.lead()) else { continue };
            let cover = self.cover_rect(cell, t);
            let tag = format_tag(book).filter(|_| self.format_tags && !self.is_home());
            draw_cover(cx, book, cover, &self.store, &mut self.thumbnails, tag);
            if self.grid.pressed() == Some(i) {
                cx.canvas.stroke_rounded_rect(cover, 0.0, (2 * t.border) as f32, INK);
                cx.hint(cover, RefreshMode::Fast);
            } else if self.selection.is_none() {
                cx.hint(cover, RefreshMode::Ui);
            }
            // While selecting, the cover takes the default grayscale mode; a
            // Ui hint would override the fast tick box drawn over its corner.
            let state = self.states.get(&book.id);
            let home_entry = self.is_home().then(|| self.home.books.iter().find(|e| e.book.id == book.id)).flatten();
            let finished = state.map_or_else(|| home_entry.is_some_and(|e| e.status.finished), |s| s.finished);
            let did_not_finish = state.is_some_and(|s| s.did_not_finish);
            if finished {
                draw_finished_badge(cx, cover);
            }
            if home_entry.is_some_and(|e| e.is_pinned()) {
                draw_pinned_badge(cx, cover);
            }
            let badge = self.series_badges && !self.is_home() && (self.selection.is_none() || self.carrying());
            if let Some(number) = library::series_badge(book).filter(|_| badge) {
                draw_number_badge(cx, cover, &number);
            }
            let title_style = if finished || did_not_finish {
                t.small.weight(Weight::SemiBold).gray(FINISHED_TITLE)
            } else {
                t.small.weight(Weight::SemiBold)
            };
            // Home has no cached states, only its summary's statuses.
            let fill = if self.is_home() {
                home_entry.and_then(|e| progress::Fill::on_home(&e.status))
            } else {
                progress::Fill::of(state, self.progress)
            };
            if let Some(fill) = fill {
                // A solid bar being read sits flush under the cover; a
                // finished one, and dots always, leave a paper gap the
                // outline's width so they stay apart from dark covers.
                let flush = self.progress.style == ProgressStyle::Solid && fill != progress::Fill::Done;
                let y = cover.bottom() + if flush { 0 } else { cover_outline(t) };
                let bar = Rect::new(cover.x, y, cover.w, progress::height(t));
                progress::draw(cx, bar, book.metadata.length, fill, self.progress, false);
            }
            let y = cover.bottom() + t.mm(1.4);
            let title_h = t.mm(3.4);
            cx.line(&book.metadata.title, title_style, Rect::new(cell.x, y, cell.w, title_h), HAlign::Left);
            let authors = Rect::new(cell.x, y + title_h, cell.w, t.mm(3.2));
            cx.line(&book.metadata.authors, t.caption.gray(INK2), authors, HAlign::Left);
            if !self.is_home() && self.selection.is_some() && !crate::library::format::is_store_book(&book.path) {
                self.draw_tick(cx, Target::Book(book.id.clone()), cell, cover);
            }
        }
        if !self.is_home() && self.books.is_empty() && self.folders.is_empty() && self.tiles.is_empty() {
            if self.search.is_none()
                && self.scanning
                && (self.in_groups() || (self.is_top_level() && !self.missing_shown()))
            {
                let area = Rect::new(t.margin, self.grid.rect().y, self.screen.w - 2 * t.margin, self.grid.rect().h);
                self.scanning_dots.draw_notice(cx, &cx.l10n.t("library-finding-books"), area);
                if !self.in_groups() && !self.roots.is_empty() {
                    let roots = self.roots.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join(" • ");
                    let sub_y = area.y + area.h / 2 + (t.heading.line_height() / 2.0).ceil() as i32 + t.mm(2.0);
                    let sub_h = ((t.small.line_height() * 2.0).ceil() as i32).min((area.bottom() - sub_y).max(0));
                    if sub_h > 0 {
                        cx.paragraph(
                            &roots,
                            t.small.gray(INK2),
                            Rect::new(area.x, sub_y, area.w, sub_h),
                            HAlign::Center,
                        );
                    }
                }
            } else {
                let message = if let Some(search) = &self.search {
                    if search.folded.is_empty() {
                        cx.l10n.t("library-search-empty-scope").into_owned()
                    } else {
                        cx.l10n.t("library-search-no-match").into_owned()
                    }
                } else if self.in_groups() {
                    self.groups_empty_message_with(cx.l10n)
                } else if !self.is_top_level() {
                    cx.l10n.t("library-empty-folder").into_owned()
                } else if self.missing_shown() {
                    missing_message(&self.missing_roots, cx.l10n)
                } else {
                    let paths = self.roots.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join(" • ");
                    format!(
                        "{}\n{}",
                        cx.l10n.fmt("library-no-books-found-in", &[("paths", paths.as_str().into())]),
                        cx.l10n.t("library-add-books-hint")
                    )
                };
                cx.paragraph(
                    &message,
                    t.body.gray(INK2),
                    Rect::new(t.margin, self.grid.rect().y + t.mm(4.0), self.screen.w - 2 * t.margin, t.mm(24.0)),
                    HAlign::Left,
                );
                if self.missing_shown() {
                    self.home_view.folders.enabled = !Store::library_folders_overridden();
                    self.home_view.folders.draw(cx);
                }
            }
        }
        if self.is_home() {
            self.draw_home_footer(cx);
        }
        if let Some(search) = &self.search {
            search.keyboard.draw(cx);
        }
        if matches!(self.overlay, Some(Overlay::Jump(_))) {
            let page = match &self.overlay {
                Some(Overlay::Jump(jump)) => jump.page(),
                _ => unreachable!(),
            };
            let start = self.page_start(page);
            if let Some(Overlay::Jump(jump)) = &mut self.overlay {
                jump.draw(cx, self.pager.pages, &start);
            }
        }
        match &mut self.overlay {
            Some(Overlay::Menu(_, menu) | Overlay::Sort(menu) | Overlay::Browse(menu) | Overlay::Catalogs(_, menu)) => {
                menu.draw(cx)
            }
            Some(Overlay::Details(details)) => details.draw(cx),
            Some(Overlay::Synopsis(synopsis)) => synopsis.draw(cx),
            Some(Overlay::Confirm(confirm)) => confirm.draw(cx),
            Some(Overlay::Clash(clash)) => clash.draw(cx),
            Some(Overlay::Name(sheet)) => sheet.draw(cx),
            Some(Overlay::Offer(offer)) => offer.draw(cx),
            Some(Overlay::Crash(sheet)) => sheet.draw(cx),
            Some(Overlay::Jump(_)) | None => {}
        }
        if !self.thumbnails.requests.is_empty() {
            self.library.repair(std::mem::take(&mut self.thumbnails.requests));
        }
        if let Some((id, w, h)) = self.thumbnails.take_hero_request() {
            self.library.request_hero(id, w, h);
        }
        let sizes = self.thumbnails.take_new_sizes();
        if !sizes.is_empty() {
            self.library.drew_cover_sizes(sizes);
        }
        // Home's own covers and the warm-up's own the prefetcher there.
        if !self.is_home() && std::mem::take(&mut self.neighbours_due) {
            let neighbours = self.neighbour_covers(t);
            self.thumbnails.prefetch(neighbours);
        }
    }
    fn on_gesture(&mut self, g: Gesture, cx: &mut EventCx) -> Action {
        self.handle_gesture(g, cx)
    }
    fn begin_batch(&mut self) {
        if let Some(reader) = &mut self.reader {
            reader.begin_batch();
        }
    }
    fn finish_batch(&mut self, cx: &mut EventCx) {
        if let Some(reader) = &mut self.reader {
            reader.finish_batch(cx);
        }
    }
    /// Page buttons turn an open book's pages; in the library they page the
    /// browsing grid or a details sheet as a swipe would.
    fn on_key(&mut self, key: crate::platform::KeyAction, cx: &mut EventCx) -> Action {
        self.last_input = cx.now;
        if let Some(reader) = &mut self.reader {
            return reader.on_key(key, cx);
        }
        match &mut self.overlay {
            Some(Overlay::Details(details)) => details.on_key(key, cx),
            Some(Overlay::Synopsis(synopsis)) => {
                if synopsis.on_key(key) {
                    refresh_sheet_page(synopsis.sheet.rect(), cx);
                }
            }
            Some(Overlay::Offer(offer)) => {
                if offer.on_key(key) {
                    cx.redraw();
                }
            }
            Some(_) => {}
            None => {
                if !self.is_home() && self.pager.on_key(key).is_some() {
                    self.go_to_page(self.pager.page, cx);
                }
            }
        }
        Action::None
    }
    fn on_text_input(&mut self, input: &TextInput, cx: &mut EventCx) -> bool {
        if let Some(reader) = &mut self.reader {
            return reader.on_text_input(input, cx);
        }
        if let Some(Overlay::Name(sheet)) = &mut self.overlay {
            let event = sheet.edit(input);
            if matches!(event, Some(NameEvent::Submit)) {
                self.submit_name(cx);
            }
            cx.redraw();
            return true;
        }
        if matches!(self.overlay, Some(Overlay::Confirm(_))) || self.carrying() {
            return true;
        }
        if self.search.is_none() {
            return false;
        }
        // Entry overlays retain ownership until their touch is released.
        if self.overlay.is_some() || self.touching {
            return true;
        }
        if !self.search.as_ref().is_some_and(|s| s.field.focused) {
            return false;
        }
        self.edit_search(input, cx);
        self.apply_pending(cx);
        true
    }
    /// Scripted screenshots also wait for a running update check or search debounce.
    fn busy(&self) -> bool {
        self.reader.as_ref().map_or(
            self.working
                || !self.pending_marks.is_empty()
                || !self.pending_deletes.is_empty()
                || self.stats_reset.is_some()
                || self.updates.checking()
                || self.search.as_ref().is_some_and(|s| s.debounce_at.is_some()),
            Screen::busy,
        )
    }
    fn has_pending_work(&self) -> bool {
        self.reader.is_none()
            && self.pending_deletes.is_empty()
            && self.pending_marks.is_empty()
            && matches!(&self.overlay, Some(Overlay::Confirm(c)) if c.working)
    }
    fn run_pending_work(&mut self, cx: &mut EventCx) -> Action {
        if !self.pending_deletes.is_empty() || !self.pending_marks.is_empty() {
            return Action::None;
        }
        let Some(Overlay::Confirm(confirm)) = &self.overlay else {
            return Action::None;
        };
        if !confirm.working {
            return Action::None;
        }
        let request = confirm.target.clone();
        match request {
            ConfirmRequest::CountItem(_) | ConfirmRequest::CountSelection(_) => self.count_delete_target(request, cx),
            _ => self.delete_target(request, cx),
        }
        Action::None
    }
    fn deadline(&self) -> Option<std::time::Instant> {
        // A failed navigation write is reported at the next tick.
        if let Some((at, _)) = &self.navigation_error {
            return Some(*at);
        }
        if let Some(reader) = &self.reader {
            return reader.deadline();
        }
        let scanning_dots = self.showing_finding_notice().then(|| self.scanning_dots.deadline()).flatten();
        let debounce = self.search.as_ref().and_then(|s| s.debounce_at);
        [debounce, self.prelayout_at(), self.warm_at(), scanning_dots, self.count_held_until]
            .into_iter()
            .flatten()
            .min()
    }
    fn has_idle_work(&self) -> bool {
        self.reader.as_ref().is_some_and(Screen::has_idle_work)
    }
    fn on_idle(&mut self, text: &mut crate::gfx::TextRenderer) -> bool {
        self.reader.as_mut().is_some_and(|r| r.on_idle(text))
    }
    fn on_tick(&mut self, cx: &mut EventCx) -> Action {
        if let Some((_, error)) = self.navigation_error.take() {
            cx.toast(error, None);
        }
        if let Some(reader) = &mut self.reader {
            return reader.on_tick(cx);
        }
        if self.search.as_ref().and_then(|s| s.debounce_at).is_some_and(|at| cx.now >= at) {
            self.apply_search(cx);
        }
        if self.count_held_until.is_some_and(|at| cx.now >= at) {
            self.take_deletes(cx);
        }
        if self.warm_at().is_some_and(|at| cx.now >= at) {
            self.warm_library(cx.theme);
        }
        if self.prelayout_at().is_some_and(|at| cx.now >= at) {
            self.start_prelayout(cx);
        }
        if self.showing_finding_notice() {
            self.scanning_dots.ensure_started(cx.now);
            if self.scanning_dots.on_tick(cx.now) {
                cx.redraw();
            }
        } else {
            self.scanning_dots.stop();
        }
        Action::None
    }
    fn top_drawer_book(&self) -> Option<TopDrawerBook> {
        self.reader.as_ref().and_then(Screen::top_drawer_book)
    }
    fn open_user_guide(&mut self, cx: &mut EventCx) -> bool {
        self.leave_for_guide(cx)
    }
    fn open_book(&mut self, book: &crate::library::Book, cx: &mut EventCx) -> bool {
        self.open_downloaded(book, cx)
    }
    fn on_top_drawer_book(&mut self, action: TopDrawerBookAction, cx: &mut EventCx) -> Action {
        if let Some(reader) = &mut self.reader {
            match reader.on_top_drawer_book(action, cx) {
                Action::Pop => self.returned(cx),
                action => return action,
            }
        }
        Action::None
    }
    fn top_drawer_opened(&mut self) {
        self.flush_navigation();
        if let Some(reader) = &mut self.reader {
            reader.top_drawer_opened();
        }
    }
    /// Back from Settings or Wi-Fi transfer: take in the KOReader import's
    /// states, and leave a book whose file the transfer deleted.
    fn on_return(&mut self, cx: &mut EventCx) {
        self.sync_catalogs_action(cx);
        self.reload_bulk_states(cx);
        self.reload_stats_card();
        while let Some(result) = self.library.take_mark_finished() {
            self.apply_mark_finished(result, cx);
        }
        self.apply_stats_reset(cx);
        // A synopsis read that finished while Settings was up lands here.
        self.take_synopsis(cx);
        self.take_deletes(cx);
        let Some(reader) = &mut self.reader else { return };
        if self.reader_path.as_ref().is_none_or(|path| path.exists()) {
            reader.on_return(cx);
            return;
        }
        log::info!("open book removed: {:?}", self.reader_path);
        if let Err(e) = reader.close() {
            log::warn!("closing a removed book: {e:#}");
        }
        self.returned(cx);
        cx.toast(cx.l10n.t("library-open-book-removed"), None);
    }
    fn on_background(&mut self, cx: &mut EventCx) {
        if let Some(e) = self.navigation_writer.errors().last() {
            self.navigation_failed(e);
        }
        // Before the Home the same pass left first: a status taken here never
        // announces a finished scan whose Home isn't in hand.
        let status = self.library.take_status();
        self.scanned = self.library.scanned();
        let started_scan = self.apply_settings_changes(cx);
        if let Some((mut home, revision)) = self.library.take_home() {
            // Reading records can change after the worker assembled this summary.
            for entry in &mut home.books {
                entry.status = (&self.store.book(&entry.book.id)).into();
            }
            self.pending_home = Some(home);
            self.pending_home_revision = revision;
            self.worker_home_revision = revision;
            self.prune_changes();
        }
        if self.library.take_opened_changed() {
            self.previews.forget_order();
            self.opened_touched = true;
            if self.is_home() {
                if self.sort == Sort::RecentlyRead || self.folder_preview != FolderPreview::Icon {
                    self.warm_seq = self.warm_seq.wrapping_add(1);
                    self.warm_due = true;
                }
            } else {
                self.pending_opened = true;
            }
        }
        while let Some(result) = self.library.take_mark_finished() {
            self.apply_mark_finished(result, cx);
        }
        self.apply_stats_reset(cx);
        self.take_synopsis(cx);
        self.take_deletes(cx);
        if let Some(warm) = self.library.take_warm() {
            let waiting = self.status_waiting();
            self.apply_warm(warm, cx.theme);
            if self.relabel_mark_all() {
                cx.redraw();
            }
            if waiting && self.reader.is_none() && !self.is_home() {
                let old_grid = self.grid.rect();
                self.refresh(cx.theme);
                self.refresh_grid(cx, old_grid);
            }
        }
        let repaired = self.library.take_repaired();
        if !repaired.is_empty() {
            // Pixels change in place; no item moves beneath a touch or overlay.
            self.thumbnails.repaired(&repaired);
            // A repaired neighbour is decoded off the UI thread, not at the page turn.
            self.neighbours_due = true;
            if self.reader.is_none() {
                cx.redraw();
            }
        }
        let heroes = self.library.take_hero_ready();
        if !heroes.is_empty() {
            self.thumbnails.hero_ready(&heroes);
            if self.reader.is_none() && self.is_home() {
                cx.redraw();
            }
        }
        self.apply_pending(cx);
        if let Some(r) = &mut self.reader {
            r.on_background(cx);
        }
        // Status only redraws when the displayed scanning label actually changes.
        if let Some(status) = status {
            let was_scanning = self.scanning;
            // An earlier pass ending doesn't end the asked rescan or a folder/text-file change.
            let asked = self.manual_rescan.filter(|&asked| status.rescan < asked);
            let waiting_roots = self.library_counts_scanning && self.scanned.as_ref() != Some(&self.roots);
            self.scanning = status.scanning || asked.is_some() || started_scan || waiting_roots;
            self.working = status.working || asked.is_some() || started_scan || waiting_roots;
            if !self.scanning && self.pending_home.is_none() && self.scanned.as_ref() == Some(&self.roots) {
                self.library_counts_scanning = false;
            }
            if self.reader.is_none() && was_scanning != self.scanning && !self.is_home() && self.search.is_none() {
                cx.redraw();
            }
            // A wake's rescan repeats what is already known; Refresh announces it all.
            let shown = self.wake_rescan.as_ref().filter(|_| self.manual_rescan.is_none()).map(|(_, e)| e);
            for error in &status.errors {
                if !self.errors.contains(error) && !shown.is_some_and(|shown| shown.contains(error)) {
                    log::warn!("{error}");
                    cx.toast(error.clone(), None);
                }
            }
            if !status.scanning && self.wake_rescan.as_ref().is_some_and(|&(asked, _)| status.rescan >= asked) {
                self.wake_rescan = None;
            }
            if was_scanning && !self.scanning && self.manual_rescan.is_some() {
                self.manual_rescan = None;
                if status.errors.is_empty() {
                    cx.toast(cx.l10n.t("library-updated"), None);
                }
            }
            if status.missing != self.missing_roots {
                self.missing_roots = status.missing;
                if self.reader.is_none() {
                    self.refresh(cx.theme);
                    cx.redraw();
                }
            }
            self.errors = status.errors;
        }
        self.redraw_home_status(cx);
        if let Some(snapshot) = self.library.take() {
            self.receive(snapshot, cx);
        }
        self.sync_scanning_dots(cx.now);
        for reply in self.worker.drain() {
            match reply {
                Reply::Fonts(fonts) => {
                    self.fonts = fonts.clone();
                    if let Some(r) = &mut self.reader {
                        r.fonts = fonts;
                    }
                }
                Reply::Error { generation: 0, message } => {
                    self.engine_error = Some(message.clone());
                    cx.toast(message, None);
                    if self.reader.is_some() {
                        self.worker.send(Command::Close);
                        self.returned(cx);
                    }
                }
                reply => self.reader_reply(reply, cx),
            }
        }
    }
    fn after_present(&mut self) {
        self.persist_navigation();
        if let Some(r) = &mut self.reader {
            r.after_present();
        }
    }
    fn set_covered(&mut self, covered: bool) {
        if let Some(r) = &mut self.reader {
            r.set_covered(covered);
        }
    }
    fn take_page_turn(&mut self) -> bool {
        self.reader.as_mut().is_some_and(|r| r.take_page_turn())
    }
    fn update_prelayout(&mut self, battery: Option<crate::platform::Battery>) {
        self.prelayout_due = opening::prelayout_allowed(self.store.settings().prelayout, battery);
        if !self.prelayout_due {
            self.worker.send(Command::StopPrelayout);
        }
    }
    fn on_sleep(&mut self) {
        // A clash sheet can wait through sleep, and power can fail meanwhile.
        self.persist_paste();
        self.flush_navigation();
        self.touching = false;
        // Nothing runs while asleep; it starts over after waking.
        self.worker.send(Command::StopPrelayout);
        self.prelayout_due = true;
        if let Some(r) = &mut self.reader {
            r.on_sleep();
        }
    }
    fn on_wake(&mut self, now: std::time::Instant) {
        // Waking is usually for reading: wait for the idle delay again.
        self.last_input = now;
        // A library folder that went missing may be back (a computer
        // restored it, or the storage is ready now).
        if !self.missing_roots.is_empty() {
            // A wake during an earlier wake's pass finds the errors cleared
            // by its start, so it keeps what that wake had shown.
            let mut shown = self.wake_rescan.take().map(|(_, shown)| shown).unwrap_or_default();
            for error in &self.errors {
                if !shown.contains(error) {
                    shown.push(error.clone());
                }
            }
            self.wake_rescan = Some((self.library.rescan_without_retry(), shown));
        }
        // A new day or week since the card was drawn.
        self.reload_stats_card();
        // The open book asks the server for its position after a wake.
        if let Some(r) = &mut self.reader {
            r.on_wake(now);
        }
    }
    fn set_dark(&mut self, dark: bool, cx: &mut EventCx) {
        self.worker.set_dark(dark);
        if let Some(reader) = &mut self.reader {
            reader.set_dark(dark, cx);
        }
    }
    fn waiting_for_dark(&self) -> bool {
        self.reader.as_ref().is_some_and(Screen::waiting_for_dark)
    }
    /// Plain reading, or Home or Library with nothing open over them.
    fn can_auto_turn(&self) -> bool {
        match &self.reader {
            Some(reader) => reader.can_auto_turn(),
            None => self.allows_top_drawer(),
        }
    }
    fn sleep_art(&mut self, width: u32, height: u32) -> Option<SleepArt> {
        let settings = self.store.settings();
        let picture = match settings.sleep_show {
            SleepShow::BookCover => false,
            SleepShow::Pictures => true,
            SleepShow::CoverWhileReading => self.reader.is_none(),
        };
        if picture && let Some(art) = self.sleep_picture(width, height, &settings) {
            return Some(art);
        }
        self.sleep_cover(width, height)
    }
    fn after_sleep_present(&mut self) {
        if let Some(name) = self.sleep_shown.take() {
            let path = self.store.sleep_cache_dir().join(sleep::LAST);
            if let Err(e) = crate::store::atomic_bytes(&path, name.as_bytes()) {
                log::warn!("saving the last sleep picture: {e:#}");
            }
        }
    }
    fn on_quit(&mut self) -> anyhow::Result<()> {
        self.persist_paste();
        // A failed navigation save is shown but doesn't keep the app open.
        self.flush_navigation();
        if let Some(r) = &mut self.reader {
            r.on_quit()?;
        }
        Ok(())
    }
}
