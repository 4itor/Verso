//! Touches: `gesture` (the body of `Screen::on_gesture`) routes them to the
//! selection, the open overlay or the page; `waiting_for_open` says whether
//! the previous screen stays up while a book opens; `on_footer` and
//! `open_layout` serve the footer hold and the menu's Layout button.
use super::draw::bar_data;
use super::*;

impl Reader {
    pub(super) fn gesture(&mut self, g: Gesture, cx: &mut EventCx) -> Action {
        if self.adjust_pending {
            // The jump's page hasn't arrived: ignore touches, so none turns
            // the page away or opens the hidden highlight's details. The
            // selection seeds when that page is displayed.
            return Action::None;
        }
        if self.selection.extending {
            if let Some(bar) = &mut self.extension {
                let on_handle = matches!(g, Gesture::Down(p) if self.selection.on_handle(p, cx.theme, None));
                let (owned, event) = bar.gesture(&g, on_handle);
                if owned {
                    if let Some(e) = event {
                        match e {
                            0 => self.go(self.target.saturating_sub(1), cx),
                            1 => self.go(self.target + 1, cx),
                            2 => {
                                if self.adjusting.is_some() {
                                    self.save_adjustment(cx);
                                } else {
                                    // Back to a plain passage selection, with the
                                    // usual actions; their Extend returns here.
                                    self.selection.extending = false;
                                    self.extension = None;
                                    self.open_passage_actions(cx);
                                }
                            }
                            _ => {
                                if self.adjusting.is_some() {
                                    self.end_adjustment(true);
                                } else {
                                    self.selection.clear();
                                    self.extension = None;
                                }
                            }
                        }
                    }
                    cx.redraw();
                    return Action::None;
                }
            }
            if let Some(context) = self.selection_context() {
                self.selection.on_gesture(g, context, &self.worker, cx);
                self.selection_released(cx);
            }
            return Action::None;
        }
        // A held picture keeps the rest of its touch from the page and from
        // the viewer that opens under the finger.
        if matches!(g, Gesture::Down(_)) {
            self.image_touch = false;
            self.panel_touch = false;
        }
        if self.image_touch {
            self.image_touch = !g.ends_touch();
            return Action::None;
        }
        if self.panel_touch {
            self.panel_touch = !g.ends_touch();
            return Action::None;
        }
        if self.reading_mark_touch(&g, cx) {
            return Action::None;
        }
        // The KOReader card's buttons answer it. A touch elsewhere counts as
        // Stay here, and does what it would have done anyway.
        if self.card_visible()
            && let Some(card) = self.offer.card_mut()
        {
            match card.on_gesture(&g) {
                (true, answer) => {
                    cx.redraw(); // pressed feedback
                    if let Some(answer) = answer {
                        self.offer_answer(answer, Some(cx));
                    }
                    return Action::None;
                }
                (false, _) if !matches!(g, Gesture::Down(_) | Gesture::Move(_)) => {
                    self.offer_answer(offer::Answer::Stay, Some(cx));
                }
                (false, _) => {}
            }
        }
        // Touches on the pills never turn pages or select text.
        if self.pill_gesture(&g, cx) {
            return Action::None;
        }
        if let Gesture::Down(p) = g {
            self.back_touch = self.back_visible() && self.back_rect.contains(p);
        }
        if self.back_touch {
            // Touches on the back pill never turn pages or select text.
            if g.ends_touch() {
                self.back_touch = false;
                if let Gesture::Tap(p) = g {
                    if Toast::close_part(self.back_rect, cx.theme).contains(p) {
                        // Its ×: stay here, as the next page turn would.
                        self.back = None;
                        cx.redraw();
                    } else {
                        if self.pending_turn {
                            self.commit_turn(cx);
                        }
                        self.go_back(cx);
                    }
                }
            }
            return Action::None;
        }
        // The search bar owns its touches, before links and highlights under it.
        if matches!(self.overlay, Overlay::None)
            && let Some(bar) = &mut self.search_bar
        {
            let (owned, event) = bar.on_gesture(&g);
            if owned {
                cx.redraw(); // pressed feedback
                if let Some(event) = event {
                    if self.pending_turn {
                        self.commit_turn(cx);
                    }
                    self.on_bar(event, cx);
                }
                return Action::None;
            }
        }
        // A tap on a link follows it; one beside a link, outside any
        // highlight, still does, since markers are small.
        let page_tap = match g {
            Gesture::Tap(p)
                if matches!(self.overlay, Overlay::None) && !self.pending_turn && self.selection.selected.is_none() =>
            {
                Some(p)
            }
            _ => None,
        };
        // The bookmark corner comes before links and highlights under it. A
        // tap right after a turn bookmarks the page it turned to.
        if let Gesture::Tap(p) = g
            && matches!(self.overlay, Overlay::None)
            && self.selection.selected.is_none()
            && reader::tap_zone(self.screen, p, self.settings.tap_zones, self.bookmark_corner(cx.theme), self.is_rtl())
                == Zone::Bookmark
        {
            if self.pending_turn {
                self.commit_turn(cx);
            }
            self.toggle_bookmark(false, false, cx);
            return Action::None;
        }
        if let Some(p) = page_tap
            && self.follow_link(p, 0)
        {
            return Action::None;
        }
        if let Some(p) = page_tap {
            let ids: Vec<_> = self
                .shown
                .as_ref()
                .filter(|page| self.annotations.paints_current(page.annotation_revision))
                .map(|page| {
                    page.annotations
                        .iter()
                        .filter(|(_, rects)| rects.iter().any(|r| r.contains(p)))
                        .filter_map(|(number, _)| self.annotations.highlight(*number))
                        .collect()
                })
                .unwrap_or_default();
            if !ids.is_empty() {
                let single = (ids.len() == 1).then_some(ids[0]);
                self.open_highlights(Some(ids), cx);
                if let (Some(i), Overlay::Highlights(view)) = (single, &mut self.overlay) {
                    view.detail(i);
                }
                cx.redraw();
                return Action::None;
            }
            if self.follow_link(p, cx.theme.mm(2.0)) {
                return Action::None;
            }
        }
        if self.pending_turn && matches!(g, Gesture::LongPress(_)) {
            self.commit_turn(cx);
        }
        // Holding a picture opens it, before text selection under it.
        if let Gesture::LongPress(p) = g
            && matches!(self.overlay, Overlay::None)
            && self.selection.selected.is_none()
            && self.hold_image(p, cx.theme)
        {
            self.image_touch = true;
            if self.highlight.take().is_some() {
                cx.redraw();
            }
            return Action::None;
        }
        // A long-press on a comic page zooms into its panel (or, in
        // Panels, back out to the previous view); the touch's lift is
        // spent, so it doesn't turn the page under the new view. On
        // comics it takes priority over the margin reading mark below:
        // the margin strip overlaps the art.
        if let Gesture::LongPress(p) = g
            && matches!(self.overlay, Overlay::None)
            && self.selection.selected.is_none()
            && self.panel_long_press(p)
        {
            return Action::None;
        }
        // Holding the footer opens the Layout panel, where it is set up; not
        // in the touch that dismissed a selection. The rest of the touch
        // reaches the panel, whose widgets saw no Down.
        if let Gesture::LongPress(p) = g
            && matches!(self.overlay, Overlay::None)
            && self.selection.selected.is_none()
            && !self.selection.owns_touch()
            && self.on_footer(p, cx.theme)
        {
            self.highlight = None;
            self.open_layout(cx.theme, cx.l10n);
            cx.redraw();
            return Action::None;
        }
        // Long-pressing the left or right margin places/moves/clears the
        // temporary mid-page reading dot without starting text selection.
        if let Gesture::LongPress(p) = g
            && self.settings.reading_mark
            && matches!(self.overlay, Overlay::None)
            && self.selection.selected.is_none()
            && self.margin_long_press(p, cx)
        {
            return Action::None;
        }
        // A selection handle beside the dictionary card or the passage bar:
        // the overlay closes and the drag adjusts the selection, which
        // reopens the card for a single word or the bar for a passage on
        // release.
        let beside = match &self.overlay {
            Overlay::Lookup(lookup) => {
                lookup.allows_handles() && matches!(g, Gesture::Down(p) if !lookup.rect(cx.theme).contains(p))
            }
            Overlay::SelectionActions(bar) => matches!(g, Gesture::Down(p) if !bar.bounds(cx.theme).contains(p)),
            _ => false,
        };
        if beside && self.selection.adjusting(g, cx.theme, self.handle_cover(cx.theme)) {
            if matches!(self.overlay, Overlay::Lookup(_))
                && let Some(worker) = &self.dictionary
            {
                worker.cancel();
            }
            self.overlay = Overlay::None;
            cx.redraw();
        }
        if matches!(self.overlay, Overlay::None)
            && let Some(context) = self.selection_context()
            && self.selection.on_gesture(g, context, &self.worker, cx)
        {
            if self.highlight.take().is_some() {
                cx.redraw();
            }
            self.selection_released(cx);
            return Action::None;
        }
        let rtl = self.is_rtl();
        match &mut self.overlay {
            Overlay::Lookup(lookup) => {
                if let Some(event) = lookup.on_gesture(&g, cx) {
                    cx.redraw();
                    if let LookupEvent::Set(set) = event {
                        if let Err(error) = self.save_choice(crate::store::position::Choice::DictionarySet(set)) {
                            log::error!("saving dictionary set: {error:#}");
                            cx.toast(cx.l10n.t("reader-save-dict-set-error"), None);
                        }
                        return Action::None;
                    }
                    if let LookupEvent::Edition(edition) = event {
                        let code = edition.code().to_owned();
                        if let Err(error) = self.save_choice(crate::store::position::Choice::WikipediaLanguage(code)) {
                            log::error!("saving the Wikipedia language: {error:#}");
                            cx.toast(cx.l10n.t("reader-save-wiki-lang-error"), None);
                        }
                        return Action::None;
                    }
                    if let LookupEvent::Target(code) = event {
                        if let Err(error) =
                            self.store.update_settings(|settings| settings.translate_language = Some(code.to_owned()))
                        {
                            log::error!("saving the translation language: {error:#}");
                            cx.toast(cx.l10n.t("reader-save-translate-lang-error"), None);
                        }
                        return Action::None;
                    }
                    if let LookupEvent::Provider(provider) = event {
                        if let Err(error) =
                            self.store.update_settings(|settings| settings.translate_provider = provider)
                        {
                            log::error!("saving the translation service: {error:#}");
                            cx.toast(cx.l10n.t("reader-save-translate-service-error"), None);
                        }
                        return Action::None;
                    }
                    if let LookupEvent::TextSize(pt) = event {
                        self.save_lookup_size(pt, cx);
                        return Action::None;
                    }
                    if let LookupEvent::Resized(expanded) = event {
                        if let Err(error) =
                            self.store.update_settings(|settings| settings.dictionary_expanded = expanded)
                        {
                            log::error!("saving the lookup card size: {error:#}");
                            cx.toast(cx.l10n.t("reader-save-card-size-error"), None);
                        }
                        return Action::None;
                    }
                    if let LookupEvent::PickStyle = event {
                        let color = self.store.color_mode() == crate::gfx::ColorMode::Color32;
                        lookup.pick_style(cx.theme, self.store.settings().highlight, color);
                        return Action::None;
                    }
                    if let LookupEvent::Manage(set) = &event {
                        return Action::Push(Box::new(crate::screens::dictionaries::Dictionaries::new(
                            cx.theme,
                            self.screen,
                            self.store.clone(),
                            self.worker.waker(),
                            set.as_deref(),
                        )));
                    }
                    match event {
                        // Each opens its own screen or closes the card on success.
                        LookupEvent::Highlight => self.save_highlight(None, cx),
                        LookupEvent::HighlightAs(mark) => self.save_highlight(Some(mark), cx),
                        LookupEvent::Note => self.note_selection(cx),
                        LookupEvent::Search(query) => self.open_search(Some(&query), cx),
                        LookupEvent::Extend => {
                            self.selection.extend();
                            self.extension = Some(annotations::ExtendBar::new(cx.theme, self.screen, cx.l10n, false));
                            self.overlay = Overlay::None;
                        }
                        LookupEvent::Install(module) => {
                            self.overlay = Overlay::Install(Box::new(ModuleSheet::new(
                                cx.theme,
                                self.screen,
                                module,
                                false,
                                None,
                                cx.l10n,
                            )));
                            self.selection.clear();
                        }
                        _ => {
                            self.overlay = Overlay::None;
                            self.selection.clear();
                        }
                    }
                    if !matches!(self.overlay, Overlay::Lookup(_))
                        && let Some(worker) = &self.dictionary
                    {
                        worker.cancel();
                    }
                }
            }
            Overlay::SelectionActions(actions) => {
                let before = actions.visual_state();
                let event = actions.on_gesture(&g);
                if event.is_some() || actions.visual_state() != before {
                    cx.redraw();
                }
                match event {
                    Some(SelectionAction::Highlight) => self.save_highlight(None, cx),
                    Some(SelectionAction::PickStyle) => {
                        let color = self.store.color_mode() == crate::gfx::ColorMode::Color32;
                        actions.pick_style(cx.theme, self.store.settings().highlight, color);
                    }
                    Some(SelectionAction::HighlightAs(mark)) => self.save_highlight(Some(mark), cx),
                    Some(SelectionAction::Note) => self.note_selection(cx),
                    Some(SelectionAction::Extend) => {
                        self.selection.extend();
                        self.extension = Some(annotations::ExtendBar::new(cx.theme, self.screen, cx.l10n, false));
                        self.overlay = Overlay::None;
                    }
                    Some(
                        action
                        @ (SelectionAction::Dictionary | SelectionAction::Wikipedia | SelectionAction::Translate),
                    ) => {
                        let tab = match action {
                            SelectionAction::Wikipedia => Tab::Wikipedia,
                            SelectionAction::Translate => Tab::Translate,
                            _ => Tab::Dictionary,
                        };
                        if let Some(query) = self.selection.selected.as_ref().map(|s| s.text.clone()) {
                            self.lookup(&query, tab, cx);
                        }
                    }
                    Some(SelectionAction::Search) => {
                        let query = self.selection.selected.as_ref().map(|s| s.text.clone());
                        self.open_search(query.as_deref(), cx);
                    }
                    Some(SelectionAction::Dismiss) => {
                        self.overlay = Overlay::None;
                        self.selection.clear();
                    }
                    None => {}
                }
            }
            Overlay::Highlights(view) => {
                let numbering = notes_numbering_for(&self.page_map, &self.bars, &self.settings, self.pdf.is_some());
                let before = view.visual_state();
                let event = view.gesture(&g, &self.annotations, numbering, cx.theme, self.layout.busy());
                if event.is_some() || view.visual_state() != before {
                    cx.redraw();
                }
                if let Some(event) = event {
                    self.annotation_event(event, cx);
                }
            }
            Overlay::Search(view) => {
                let before = view.visual_state();
                let event = view.on_gesture(&g, &mut self.search, cx.theme);
                if event.is_some() || view.visual_state() != before {
                    cx.redraw();
                }
                if let Some(event) = event {
                    self.on_search(event, cx);
                }
            }
            Overlay::Menu(menu) => {
                if menu.ignores(&g, cx.now) {
                    return Action::None;
                }
                let before = menu.visual_state();
                let event = menu.on_gesture(&g, !self.layout.busy());
                if event.is_some() || menu.visual_state() != before {
                    cx.redraw();
                }
                match event {
                    Some(MenuEvent::Books) => {
                        return match self.close() {
                            Ok(()) => Action::Pop,
                            Err(e) => {
                                cx.toast(e.to_string(), None);
                                Action::None
                            }
                        };
                    }
                    Some(MenuEvent::Close) => self.overlay = Overlay::None,
                    Some(MenuEvent::Contents) => self.open_contents(cx.theme),
                    Some(MenuEvent::Search) => self.open_search(None, cx),
                    Some(MenuEvent::Bookmark) => self.toggle_bookmark(false, true, cx),
                    Some(MenuEvent::Notes) => self.open_highlights(None, cx),
                    Some(MenuEvent::Text) if self.pdf.is_some() => self.page_view(cx.theme),
                    Some(MenuEvent::Text) => self.text(cx.theme),
                    Some(MenuEvent::Layout) => self.open_layout(cx.theme, cx.l10n),
                    Some(MenuEvent::QuickSettings) => {
                        self.overlay = Overlay::None;
                        return Action::OpenTopDrawer;
                    }
                    Some(MenuEvent::Page(index)) => {
                        let origin = self.back.take().or_else(|| self.here());
                        // The slider runs over main pages; at the page on
                        // screen's place it stands for that page (as drawn).
                        let hidden = &self.bars.hidden;
                        let here = (self.shown.as_ref()).filter(|p| hidden.main_index(p.number, self.pages) == index);
                        let page = here.map_or_else(|| hidden.main_page(index, self.pages), |p| p.number);
                        self.go_to(page, false, cx);
                        self.back = origin;
                    }
                    Some(MenuEvent::Chapter(delta)) => {
                        let chapter = if delta > 0 {
                            self.toc.iter().find(|c| c.page > self.target)
                        } else {
                            self.toc.iter().rev().find(|c| c.page < self.target)
                        };
                        if let Some(c) = chapter {
                            let (page, position) = (c.page, c.position.clone());
                            self.jump_away(Some(page), position, cx);
                        }
                    }
                    None => {}
                }
            }
            Overlay::Text(sheet) => {
                let before = sheet.visual_state();
                let typography = self.settings.typography.clone();
                let event = sheet.on_gesture(&g, &mut self.settings.typography);
                if event.is_some() || sheet.visual_state() != before {
                    cx.redraw();
                }
                match event {
                    Some(TextEvent::Close) => self.close_text(),
                    Some(TextEvent::Fonts) => {
                        self.overlay = Overlay::Fonts(Box::new(FontList::new(
                            cx.theme,
                            self.screen,
                            &self.fonts,
                            if self.metadata.publisher_fonts { FirstFont::Publisher } else { FirstFont::None },
                            &self.settings.typography.font,
                            &self.book_language(),
                            MoreFonts::new(&self.store.updates().offers(), cx.l10n),
                        )))
                    }
                    Some(TextEvent::Changed) => self.text_changed(&typography),
                    None => {}
                }
            }
            Overlay::PageView(sheet) => {
                let before = sheet.visual_state();
                let mut view = self.pdf.clone().unwrap_or_default();
                let event = sheet.on_gesture(&g, &mut view);
                if event.is_some() || sheet.visual_state() != before {
                    cx.redraw();
                }
                match event {
                    Some(PageViewEvent::Close) => self.overlay = Overlay::None,
                    Some(PageViewEvent::Changed) => self.pdf_changed(view),
                    None => {}
                }
            }
            Overlay::Layout(view) => {
                let data = bar_data(
                    &self.toc,
                    &self.metadata,
                    &self.page_map,
                    self.shown.as_deref(),
                    self.target,
                    self.pages,
                    &self.bars,
                    stable_pages(&self.bars, self.settings.page_chars(), self.pdf.is_some()),
                    cx.l10n,
                );
                let before = view.visual_state();
                let event = view.on_gesture(&g, cx.theme, &data);
                if event.is_some() || view.visual_state() != before {
                    cx.redraw();
                }
                if let Some(LayoutEvent::Close) = event {
                    // Back to reading, with the new layout.
                    self.leave_layout();
                }
            }
            Overlay::Fonts(fonts) => {
                let before = fonts.visual_state();
                let event = fonts.on_gesture(&g);
                if event.is_some() || fonts.visual_state() != before {
                    cx.redraw();
                }
                match event {
                    Some(FontEvent::Back) => self.text(cx.theme),
                    Some(FontEvent::Close) => self.close_text(),
                    Some(FontEvent::Chosen(name)) => {
                        self.settings.typography.font = name;
                        self.changed();
                        self.text(cx.theme);
                    }
                    Some(FontEvent::More) => {
                        let (store, waker) = (self.store.clone(), self.worker.waker());
                        let downloads =
                            crate::screens::downloads::DownloadsScreen::new(cx.theme, self.screen, store, waker);
                        return Action::Push(Box::new(downloads));
                    }
                    None => {}
                }
            }
            Overlay::Footnote(note) => {
                let before = note.visual_state();
                let event = note.on_gesture(&g);
                if event.is_some() || note.visual_state() != before {
                    cx.redraw();
                }
                match event {
                    Some(FootnoteEvent::Close) => self.overlay = Overlay::None,
                    Some(FootnoteEvent::GoTo(position)) => {
                        self.overlay = Overlay::None;
                        self.jump_away(None, position, cx);
                    }
                    None => {}
                }
            }
            Overlay::Install(sheet) => {
                let before = sheet.visual_state();
                let event = sheet.on_gesture(&g);
                if event.is_some() || sheet.visual_state() != before {
                    cx.redraw();
                }
                match event {
                    Some(true) => {
                        let job = sheet.job();
                        self.overlay = Overlay::None;
                        let (updates, waker) = (self.store.updates(), self.worker.waker());
                        return Action::Push(Box::new(UpdateScreen::new(
                            cx.theme,
                            self.screen,
                            updates,
                            waker,
                            job,
                            cx,
                        )));
                    }
                    Some(false) => self.overlay = Overlay::None,
                    None => {}
                }
            }
            Overlay::RemoveBookmark(confirm) => {
                let before = confirm.visual_state();
                let remove = confirm.on_gesture(&g);
                if remove.is_some() || confirm.visual_state() != before {
                    cx.redraw();
                }
                if let Some(remove) = remove {
                    let from_menu = confirm.target;
                    if from_menu {
                        self.menu(cx);
                    } else {
                        self.overlay = Overlay::None;
                    }
                    if remove {
                        self.toggle_bookmark(true, from_menu, cx);
                    }
                }
            }
            Overlay::End(sheet) => {
                // A backward page turn closes it and turns back.
                let back_dir = if rtl { Direction::Left } else { Direction::Right };
                if let Gesture::Swipe { dir, .. } = g
                    && dir == back_dir
                {
                    self.overlay = Overlay::None;
                    cx.redraw();
                    self.step(-1, cx);
                    return Action::None;
                }
                let before = sheet.visual_state();
                let event = sheet.on_gesture(&g);
                if event.is_some() || sheet.visual_state() != before {
                    cx.redraw();
                }
                match event {
                    Some(EndEvent::Close) => self.overlay = Overlay::None,
                    Some(EndEvent::Undo) => {
                        self.overlay = Overlay::None;
                        self.page_status = None;
                        self.finished = false;
                        self.rereading = false;
                        self.did_not_finish = false;
                        self.persistence.status(Status::Unfinished(crate::update::unix_now()));
                    }
                    Some(EndEvent::Home) => return self.leave_book(Leave::Home, cx),
                    Some(EndEvent::Next) => {
                        let leave = self.next_book.clone().map_or(Leave::Home, |b| Leave::Next(Box::new(b)));
                        return self.leave_book(leave, cx);
                    }
                    None => {}
                }
            }
            Overlay::ImageViewer(viewer) => {
                if viewer.on_gesture(&g, cx) {
                    self.overlay = Overlay::None;
                }
            }
            Overlay::Contents(contents) => {
                let before = contents.visual_state();
                let event = contents.on_gesture(&g, cx.theme);
                if event.is_some() || contents.visual_state() != before {
                    cx.redraw();
                }
                match event {
                    Some(ContentsEvent::Close) => self.menu(cx),
                    Some(ContentsEvent::Position(position)) => {
                        self.overlay = Overlay::None;
                        self.jump_away(None, position, cx);
                    }
                    Some(ContentsEvent::HideNotes(on)) => {
                        self.set_hide_notes(on);
                    }
                    Some(ContentsEvent::LeaveOut(section, hide)) => {
                        if self.set_section_hidden(&section, hide)
                            && let Overlay::Contents(contents) = &mut self.overlay
                        {
                            contents.set_left_out(&section, hide);
                        }
                    }
                    None => {}
                }
            }
            Overlay::None => {
                let step = match g {
                    Gesture::Tap(p) => {
                        match reader::tap_zone(
                            self.screen,
                            p,
                            self.settings.tap_zones,
                            self.bookmark_corner(cx.theme),
                            rtl,
                        ) {
                            // Taken before links and highlights, above.
                            Zone::Bookmark => return Action::None,
                            Zone::Menu => {
                                if self.pending_turn {
                                    self.commit_turn(cx);
                                }
                                self.menu(cx);
                                cx.redraw();
                                return Action::None;
                            }
                            Zone::Back => -1,
                            Zone::Forward => 1,
                        }
                    }
                    Gesture::Swipe { dir: Direction::Left, .. } => {
                        if rtl {
                            -1
                        } else {
                            1
                        }
                    }
                    Gesture::Swipe { dir: Direction::Right, .. } => {
                        if rtl {
                            1
                        } else {
                            -1
                        }
                    }
                    // The top edge belongs to the Top Drawer (`App`).
                    Gesture::Swipe { dir: Direction::Up, from, .. }
                        if self.screen.contains(from) && from.y >= self.screen.bottom() - self.screen.h / 10 =>
                    {
                        if self.pending_turn {
                            self.commit_turn(cx);
                        }
                        // A folded search bar takes the whole edge, so
                        // missing its tap areas doesn't open the menu.
                        if let Some(bar) = &mut self.search_bar
                            && bar.folded()
                        {
                            bar.set_folded(false);
                            cx.redraw();
                            return Action::None;
                        }
                        self.menu(cx);
                        if let Overlay::Menu(menu) = &mut self.overlay {
                            menu.opened_by_swipe(cx.now);
                        }
                        cx.redraw();
                        return Action::None;
                    }
                    _ => return Action::None,
                };
                self.step(step, cx);
            }
        }
        Action::None
    }
    /// The footer's hit area: the whole band below the text, full width,
    /// when it holds the bottom bar or the progress line (the bar alone is
    /// too thin to hold). A progress line at the top is not the footer.
    pub(super) fn on_footer(&self, p: crate::geom::Point, t: &Theme) -> bool {
        if self.shown.is_none() {
            return false;
        }
        let geometry = self.page_geometry(t.dpi);
        let band = self.screen.h - geometry.bottom;
        let footer = geometry.bottom_bar.is_some() || geometry.progress_line.is_some_and(|line| line.y >= band);
        footer && p.y >= band
    }
    /// Opens the in-book Layout panel: the fixed-page variant for PDFs and
    /// comics.
    pub(super) fn open_layout(&mut self, t: &Theme, l10n: crate::i18n::L10n) {
        let (layout, typography) = (&self.settings.page_layout, &self.settings.typography);
        let view = if self.pdf.is_some() {
            LayoutView::for_fixed_page(t, self.screen, layout, typography, l10n)
        } else {
            LayoutView::new(t, self.screen, layout, typography, l10n)
        };
        // The progress line follows flip-page-turns; the sketch's two-page
        // decision follows the book's own direction.
        self.overlay = Overlay::Layout(Box::new(view.with_rtl(self.is_rtl()).with_book_rtl(self.book_rtl())));
    }
    /// True while a book is opening within the brief grace period before
    /// showing `"Opening book…"`, leaving the previous screen intact so cached
    /// books land straight on their first page.
    pub(super) fn waiting_for_open(&self) -> bool {
        self.shown.is_none()
            && self.opening_notice_at.is_some()
            && self.error.is_none()
            && matches!(self.overlay, Overlay::None)
    }
}
