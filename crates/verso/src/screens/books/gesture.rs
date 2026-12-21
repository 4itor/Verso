//! Touches: `handle_gesture` (the body of `Screen::on_gesture`) routes them
//! to the open book, an overlay or the search keyboard; `normal_gesture`
//! handles Home, Library and Search and opens the settings screens.
use super::*;

impl Books {
    /// What `normal_gesture` can change on Home, Library or Search without
    /// calling `cx.refresh` or returning a stack action. Each part's owner
    /// lists its own presses, next to the widgets it adds.
    fn normal_visual_state(&self) -> NormalVisual {
        let header = [
            &self.settings_action,
            &self.transfer_action,
            &self.catalogs_action,
            &self.search_action,
            &self.exit,
            &self.rescan_action,
            &self.home_action,
            &self.new_folder,
            &self.sort_button,
            &self.back,
        ];
        NormalVisual {
            header: header.map(IconButton::is_pressed),
            browse: self.browse_press.is_down(),
            home: self.home_view.visual_state(),
            scanning: self.scanning,
            overlay: self.overlay_open(),
            selection: self.selection.as_ref().map(Selection::visual_state),
            search: self.search.as_ref().map(SearchSession::visual_state),
            pager: self.pager.visual_state(),
            grid: self.grid.pressed(),
        }
    }

    /// The Catalogs icon tapped: one catalogue opens it directly, several
    /// open the chooser naming each (its address where it has no name).
    fn open_catalogs(&mut self, cx: &mut EventCx) -> Action {
        self.sync_catalogs_action(cx);
        if !self.has_catalogs {
            return Action::None;
        }
        let catalogs = self.store.catalogs();
        match catalogs.len() {
            0 => Action::None,
            1 => {
                let only = catalogs.into_iter().next().unwrap();
                self.open_catalog(cx, only)
            }
            _ => {
                let t = cx.theme;
                let items = catalogs
                    .iter()
                    .map(|c| {
                        let label = if c.name.trim().is_empty() { c.url.clone() } else { c.name.clone() };
                        (None, label)
                    })
                    .collect();
                let area = Rect { y: self.screen.y + t.top_bar, h: self.screen.h - t.top_bar, ..self.screen };
                let rect = self.catalogs_action.rect();
                let anchor = Point::new(rect.center().x, rect.bottom());
                // 50 catalogues at touch-target rows: the chooser pages
                // rather than shrinking its rows below target.
                let per_page = ((area.h - 2 * t.margin - 2 * t.mm(1.0) - t.target) / t.row).max(1) as usize;
                let menu = PopupMenu::open(items, anchor, area, t).paged(per_page, t, t.row);
                self.overlay = Some(Overlay::Catalogs(catalogs, menu));
                Action::None
            }
        }
    }

    /// Pushes one catalogue's page, flushing pending navigation first as
    /// the other screens pushed from here do.
    fn open_catalog(&mut self, cx: &mut EventCx, catalog: crate::store::Catalog) -> Action {
        self.flush_navigation();
        Action::Push(Box::new(crate::screens::catalog::Catalog::new(
            cx.theme,
            self.screen,
            self.store.clone(),
            self.worker.waker(),
            catalog,
        )))
    }

    fn normal_gesture(&mut self, g: &Gesture, cx: &mut EventCx) -> Action {
        if self.allows_top_drawer() && self.battery_press.on_gesture(g, self.battery_rect) == Some(PressEvent::Tap) {
            return Action::OpenTopDrawer;
        }
        if self.selection_controls(g, cx) {
            return Action::None;
        }
        if self.selection.is_none() && self.settings_action.on_gesture(g) {
            self.flush_navigation();
            return Action::OpenSettings(None);
        }
        if self.has_catalogs && self.selection.is_none() && self.catalogs_action.on_gesture(g) {
            return self.open_catalogs(cx);
        }
        if self.selection.is_none() && self.transfer_action.on_gesture(g) {
            self.flush_navigation();
            return Action::Push(Box::new(crate::screens::transfer::TransferScreen::new(
                cx.theme,
                self.screen,
                self.store.clone(),
                self.worker.waker(),
            )));
        }
        if self.selection.is_none() && self.search_action.on_gesture(g) {
            self.toggle_search(cx);
            self.apply_pending(cx);
            return Action::None;
        }
        if self.is_home()
            && self.selection.is_none()
            && (self.crash_notice.is_some() || self.notice.is_some())
            && let Some(PressEvent::Tap) = self.home_view.notice_press.on_gesture(g, self.home_view.notice_rect)
        {
            if let Some(crash) = self.crash_notice.clone() {
                self.overlay = Some(Overlay::Crash(CrashSheet::new(cx.theme, self.screen, crash, cx.l10n)));
            } else if let Some((offer, file)) = &self.notice {
                let sheet = OfferSheet::new(cx.theme, self.screen, offer.clone(), file.clone(), cx.l10n);
                self.overlay = Some(Overlay::Offer(sheet));
            }
            return Action::None;
        }
        if let Some(search) = &mut self.search {
            if search.field.on_gesture(g) {
                search.keyboard.visible = true;
                search.field.focused = true;
                self.apply_pending(cx);
                return Action::None;
            }
            let scope = if search.all.on_gesture(g) {
                Some(Scope::All)
            } else if search.current.on_gesture(g) {
                search.here.clone()
            } else {
                None
            };
            if let Some(scope) = scope {
                self.selection = None;
                search.scope = scope;
                search.debounce_at = None;
                search.folded = search::fold(search.field.value().trim());
                self.pager.page = 0;
                self.refresh(cx.theme);
                self.apply_pending(cx);
                return Action::None;
            }
        }
        if self.selection.is_none() && self.exit.on_gesture(g) {
            return Action::Pop;
        }
        if self.selection.is_none() && self.rescan_action.on_gesture(g) {
            // The completion toast waits for this rescan's pass, not one
            // that ends meanwhile.
            self.errors.clear();
            self.manual_rescan = Some(self.library.rescan());
            self.scanning = true;
            self.working = true;
            self.library_counts_scanning = true;
            return Action::None;
        }
        if !self.is_home() && self.search.is_none() && self.selection.is_none() && self.home_action.on_gesture(g) {
            self.open_home(cx);
            self.apply_pending(cx);
            return Action::None;
        }
        if self.is_home()
            && self.selection.is_none()
            && let Some(PressEvent::Tap) = self.home_view.library_card_press.on_gesture(g, self.home_view.library_card)
        {
            self.open_library(cx);
            self.apply_pending(cx);
            return Action::None;
        }
        if self.is_home()
            && self.home_reading_stats
            && self.selection.is_none()
            && let Some(PressEvent::Tap) = self.home_view.stats_card_press.on_gesture(g, self.home_view.stats_card)
        {
            self.flush_navigation();
            let stats =
                crate::screens::stats::StatsScreen::new(cx.theme, self.screen, self.store.clone(), self.worker.waker());
            return Action::Push(Box::new(stats));
        }
        let message = if self.is_home() && self.selection.is_none() { self.home_message() } else { None };
        let no_books = message == Some(HomeMessage::NoBooks);
        let choose = no_books
            || message == Some(HomeMessage::FolderMissing)
            || (self.selection.is_none() && self.missing_shown());
        self.home_view.transfer.enabled = no_books;
        self.home_view.folders.enabled = choose && !Store::library_folders_overridden();
        if self.home_view.transfer.on_gesture(g) {
            self.flush_navigation();
            return Action::Push(Box::new(crate::screens::transfer::TransferScreen::new(
                cx.theme,
                self.screen,
                self.store.clone(),
                self.worker.waker(),
            )));
        }
        if self.home_view.folders.on_gesture(g) {
            self.flush_navigation();
            return Action::OpenSettings(Some(crate::screens::settings::PageId::Library));
        }
        if self.show_browse() && self.browse_press.on_gesture(g, self.browse_rect) == Some(PressEvent::Tap) {
            self.open_browse_menu(cx.theme);
            return Action::None;
        }
        if self.show_sort() && self.sort_button.on_gesture(g) {
            self.open_sort_menu(cx.theme);
            return Action::None;
        }
        if !self.is_home() && self.search.is_none() {
            if self.show_new_folder()
                && let Some(path) = self.navigation.folder.clone()
                && self.new_folder.on_gesture(g)
            {
                self.start_name(NameOperation::Create(path), cx.theme);
                return Action::None;
            }
            if !self.is_top_level() && self.back.on_gesture(g) {
                if self.selection.is_some() && !self.carrying() {
                    self.end_selection(cx);
                    return Action::None;
                }
                if self.in_groups() {
                    self.group_back(cx);
                    self.apply_pending(cx);
                    return Action::None;
                }
                let parent = self
                    .navigation
                    .folder
                    .as_ref()
                    .and_then(|p| self.collections.folders.get(p))
                    .and_then(|f| f.parent.clone());
                self.navigate(parent, cx);
                self.apply_pending(cx);
                return Action::None;
            }
            if matches!(self.path_press.on_gesture(g, self.path_rect), Some(PressEvent::Tap | PressEvent::LongPress))
                && !self.in_groups()
                && let Some(path) = &self.navigation.folder
            {
                // The store folder's real path (.kobo/kepub) stays hidden:
                // its localized name is the complete value shown.
                let value = if files::is_store_books_folder(path) {
                    folder_name(path, cx.l10n)
                } else {
                    path.display().to_string()
                };
                self.overlay = Some(Overlay::Details(Details::from_text(
                    cx.theme,
                    self.screen,
                    &cx.l10n.t("library-folder-path"),
                    value,
                )));
                return Action::None;
            }
        }
        if !self.is_home() {
            let old_page = self.pager.page;
            if self.pager.on_gesture(g) == Some(PagerEvent::Jump) {
                let markers = self.jump_markers_for_listing();
                self.overlay = Some(Overlay::Jump(PageJump::new(
                    cx.theme,
                    self.screen,
                    self.pager.page,
                    self.pager.pages,
                    cx.l10n,
                    markers,
                )));
                return Action::None;
            }
            if let Gesture::Swipe { dir, .. } = *g {
                self.pager.on_swipe(dir);
            }
            if old_page != self.pager.page {
                self.go_to_page(self.pager.page, cx);
            }
        }
        let mut selected = None;
        if let Some(event) = self.grid.on_gesture(g) {
            let (i, long) = match event {
                GridEvent::Tapped(i) => (i, false),
                GridEvent::LongPressed(i) => (i, true),
            };
            if self.carrying() {
                if !long {
                    if let Some(path) = self.folders.get(i).cloned() {
                        self.navigate(Some(path), cx);
                    } else {
                        cx.toast(cx.l10n.t("library-paste-or-cancel-first"), None);
                    }
                }
                self.apply_pending(cx);
                return Action::None;
            }
            if self.selection.is_some() {
                if !long {
                    self.toggle_selection(i);
                }
                self.apply_pending(cx);
                return Action::None;
            }
            if let Some(path) = self.folders.get(i).cloned() {
                if long {
                    self.open_folder_menu(path, g.pos(), cx.theme);
                } else {
                    self.navigate(Some(path), cx);
                }
                self.apply_pending(cx);
                return Action::None;
            }
            if let Some(tile) = self.tile(i) {
                if long {
                    self.open_group_menu(i, g.pos(), cx.theme);
                } else {
                    let (group, series) = (tile.group.clone(), tile.series.clone());
                    self.open_group(Some(group), series, cx);
                }
                self.apply_pending(cx);
                return Action::None;
            }
            selected = self.grid_book(i).map(|b| (b.id.clone(), long));
        }
        if let Some(event) = self.home_view.continue_press.on_gesture(g, self.home_view.continue_rect)
            && let Some(id) = &self.home_view.continue_id
        {
            match event {
                PressEvent::Tap => selected = Some((id.clone(), false)),
                PressEvent::LongPress => selected = Some((id.clone(), true)),
                _ => {}
            }
        }
        if let Some((id, long)) = selected {
            if long {
                self.open_menu(id, g.pos(), cx.theme);
            } else {
                self.open(id, cx);
            }
        }
        Action::None
    }
    /// The body of `Screen::on_gesture`, which calls it: an inherent
    /// `on_gesture` would shadow the trait method at every call site.
    pub(super) fn handle_gesture(&mut self, g: Gesture, cx: &mut EventCx) -> Action {
        self.last_input = cx.now;
        if matches!(g, Gesture::Down(_)) {
            self.touching = true;
        }
        if g.ends_touch() {
            self.touching = false;
        }
        if let Some(reader) = &mut self.reader {
            match reader.on_gesture(g, cx) {
                Action::Pop => self.returned(cx),
                action => return action,
            }
            return Action::None;
        }
        if let Some(Overlay::Crash(sheet)) = &mut self.overlay {
            let before = (sheet.sheet.is_pressed(), sheet.ok.is_pressed());
            let closed = sheet.on_gesture(&g);
            if closed {
                if let Some(Overlay::Crash(done)) = self.overlay.take()
                    && let Err(e) = crate::report::dismiss_crash(&self.store.root(), &done.notice.filename)
                {
                    log::warn!("dismissing crash notice: {e:#}");
                }
                self.crash_notice = None;
                cx.redraw();
            } else if (sheet.sheet.is_pressed(), sheet.ok.is_pressed()) != before {
                cx.redraw();
            }
        } else if let Some(Overlay::Offer(offer)) = &mut self.overlay {
            let before = offer.visual_state();
            if let Some(event) = offer.on_gesture(&g) {
                let Some(Overlay::Offer(offer)) = self.overlay.take() else { unreachable!() };
                offer.apply(&event, &self.updates);
                cx.redraw();
                if event == OfferEvent::Update {
                    let (updates, waker) = (self.updates.clone(), self.worker.waker());
                    let job = offer.job();
                    return Action::Push(Box::new(UpdateScreen::new(cx.theme, self.screen, updates, waker, job, cx)));
                }
            } else if offer.visual_state() != before {
                cx.redraw();
            }
        } else if let Some(Overlay::Name(sheet)) = &mut self.overlay {
            let before = (
                sheet.keyboard.visual_state(),
                sheet.sheet.is_pressed(),
                sheet.cancel.is_pressed(),
                sheet.submit.is_pressed(),
                sheet.field.focused,
                sheet.field.value().to_owned(),
                sheet.error.clone(),
            );
            let event = sheet.on_gesture(&g, cx.theme);
            let changed = event.is_some()
                || (
                    sheet.keyboard.visual_state(),
                    sheet.sheet.is_pressed(),
                    sheet.cancel.is_pressed(),
                    sheet.submit.is_pressed(),
                    sheet.field.focused,
                    sheet.field.value().to_owned(),
                    sheet.error.clone(),
                ) != before;
            match event {
                Some(NameEvent::Cancel) => self.overlay = None,
                Some(NameEvent::Submit) => self.submit_name(cx),
                None => {}
            }
            if changed {
                cx.redraw();
            }
        } else if let Some(Overlay::Clash(clash)) = &mut self.overlay {
            let before = clash.visual_state();
            if let Some(answer) = clash.on_gesture(&g) {
                self.overlay = None;
                cx.redraw();
                match answer {
                    Some(choice) => self.continue_paste(Some(choice), cx),
                    None => self.finish_paste(PasteEnd::Cancelled, cx),
                }
            } else if clash.visual_state() != before {
                cx.redraw();
            }
        } else if let Some(Overlay::Confirm(confirm)) = &mut self.overlay {
            let before =
                (confirm.sheet.is_pressed(), confirm.cancel.is_pressed(), confirm.delete.is_pressed(), confirm.working);
            let answer = confirm.on_gesture(&g);
            if answer.is_some()
                || (
                    confirm.sheet.is_pressed(),
                    confirm.cancel.is_pressed(),
                    confirm.delete.is_pressed(),
                    confirm.working,
                ) != before
            {
                cx.redraw();
            }
            match answer {
                // A selection, a folder tree or a folder's books can be large:
                // show progress first, then act in `run_pending_work` once
                // that frame is on screen.
                Some(true)
                    if !matches!(
                        confirm.target,
                        ConfirmRequest::Item(Target::Book(_)) | ConfirmRequest::ResetStats(_)
                    ) =>
                {
                    confirm.start_working()
                }
                Some(true) => {
                    let Some(Overlay::Confirm(confirm)) = self.overlay.take() else { unreachable!() };
                    let target = confirm.target;
                    self.delete_target(target, cx);
                }
                Some(false) => self.overlay = None,
                None => {}
            }
        } else if let Some(Overlay::Synopsis(synopsis)) = &mut self.overlay {
            let (before, page) = (synopsis.visual_state(), synopsis.text.pager.page);
            if synopsis.on_gesture(&g).is_some() {
                self.overlay = None;
                cx.redraw();
            } else if synopsis.text.pager.page != page {
                refresh_sheet_page(synopsis.sheet.rect(), cx);
            } else if synopsis.visual_state() != before {
                cx.redraw();
            }
        } else if let Some(Overlay::Details(details)) = &mut self.overlay {
            let before = (details.sheet.is_pressed(), details.pager.visual_state());
            if let Some(id) = details.reset_tapped(&g) {
                self.ask_reset_stats(id, cx);
                cx.redraw();
            } else if details.on_gesture(&g, cx) {
                self.overlay = None;
                cx.redraw();
            } else if (details.sheet.is_pressed(), details.pager.visual_state()) != before {
                cx.redraw();
            }
        } else if let Some(Overlay::Browse(menu)) = &mut self.overlay {
            let before = menu.is_pressed();
            let event = menu.on_gesture(&g, cx.theme);
            if let Some(event) = event {
                self.overlay = None;
                if let MenuEvent::Chosen(i) = event {
                    self.set_browse(library::groups::Browse::ALL[i], cx);
                }
                cx.redraw();
            } else if menu.is_pressed() != before {
                cx.redraw();
            }
        } else if let Some(Overlay::Catalogs(_displayed, menu)) = &mut self.overlay {
            let before = menu.is_pressed();
            let event = menu.on_gesture(&g, cx.theme);
            if matches!(event, Some(MenuEvent::Paged)) {
                // The chooser turned a page: it stays open.
                cx.redraw();
            } else if let Some(event) = event {
                let Some(Overlay::Catalogs(saved, _)) = self.overlay.take() else { unreachable!() };
                let chosen = match event {
                    MenuEvent::Chosen(i) => saved.get(i).cloned(),
                    _ => None,
                };
                let action = match chosen {
                    Some(catalog) => self.open_catalog(cx, catalog),
                    None => Action::None,
                };
                cx.redraw();
                if !matches!(action, Action::None) {
                    return action;
                }
            } else if menu.is_pressed() != before {
                cx.redraw();
            }
        } else if let Some(Overlay::Sort(menu)) = &mut self.overlay {
            let before = menu.is_pressed();
            let event = menu.on_gesture(&g, cx.theme);
            if let Some(event) = event {
                self.overlay = None;
                match event {
                    MenuEvent::Chosen(i) => self.set_sort(Sort::ALL[i], cx),
                    MenuEvent::Switched(i) => self.set_view(LibraryView::ALL[i], cx),
                    MenuEvent::Dismissed | MenuEvent::Paged => {}
                }
                cx.redraw();
            } else if menu.is_pressed() != before {
                cx.redraw();
            }
        } else if let Some(Overlay::Menu(target, menu)) = &mut self.overlay {
            let before = menu.is_pressed();
            let event = menu.on_gesture(&g, cx.theme);
            let target = target.clone();
            if let Some(event) = event {
                self.overlay = None;
                if let MenuEvent::Chosen(i) = event {
                    match target {
                        MenuTarget::Book(id, actions) => {
                            if let Some(&action) = actions.get(i) {
                                self.book_menu_chosen(id, action, cx);
                            }
                        }
                        MenuTarget::Folder(path, actions) => {
                            if let Some(&action) = actions.get(i) {
                                self.folder_menu_chosen(path, action, cx);
                            }
                        }
                        MenuTarget::Group(group, series, actions) => {
                            if let Some(&action) = actions.get(i) {
                                self.group_menu_chosen(group, series, action, cx);
                            }
                        }
                    }
                }
                if self.reader.is_none() {
                    cx.redraw();
                }
            } else if menu.is_pressed() != before {
                cx.redraw();
            }
        } else if let Some(Overlay::Jump(jump)) = &mut self.overlay {
            let before = (jump.sheet.is_pressed(), jump.slider.value.to_bits());
            let event = jump.on_gesture(&g);
            let changed = event.is_some() || (jump.sheet.is_pressed(), jump.slider.value.to_bits()) != before;
            match event {
                Some(JumpEvent::Close) => self.overlay = None,
                Some(JumpEvent::Go(page)) => {
                    self.overlay = None;
                    self.go_to_page(page, cx);
                }
                None => {}
            }
            if changed {
                cx.redraw();
            }
        } else if self.search.as_ref().is_some_and(|s| s.keyboard.visible) {
            let before = self.search.as_ref().map(|s| (s.keyboard.rect(), s.keyboard.visual_state()));
            let input = self.search.as_mut().and_then(|s| s.keyboard.on_gesture(&g, cx.theme));
            let after = self.search.as_ref().map(|s| (s.keyboard.rect(), s.keyboard.visual_state()));
            if after.as_ref().map(|a| a.0) != before.as_ref().map(|b| b.0) {
                // Another language can add a row of keys.
                self.refresh(cx.theme);
            }
            if let Some(input) = input {
                self.edit_search(&input, cx);
                cx.redraw();
            } else if after != before {
                cx.redraw();
            }
        } else {
            let before = self.normal_visual_state();
            let action = self.normal_gesture(&g, cx);
            // Opening a book defers "Opening book…" in `Reader` so cached opens
            // land directly on the first page without an intermediate redraw.
            if self.reader.is_none() && self.normal_visual_state() != before {
                cx.redraw();
            }
            if !matches!(action, Action::None) {
                return action;
            }
        }
        self.apply_pending(cx);
        Action::None
    }
}
