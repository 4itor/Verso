//! `impl Screen` for `Reader`: `draw`, keys, touches (through `gesture`),
//! batches, ticks, idle and background work, presenting, sleep and quit.
use super::draw::bar_data;
use super::*;

impl Screen for Reader {
    fn set_dark(&mut self, dark: bool, cx: &mut EventCx) {
        self.settings.dark_mode = dark;
        self.settings_seen = self.store.settings_saves();
        if self.dark == dark {
            return;
        }
        self.dark = dark;
        self.worker.set_dark(dark);
        self.cache.reset(self.cache.generation);
        self.opening_notice_at = None;
        if self.shown.is_none() {
            cx.redraw();
        }
        if !self.layout.busy() && self.pages > 0 {
            self.request_target();
        }
    }

    /// Plain reading only: no menu, sheet, selection or search bar. Not
    /// while the book is laid out either, so turning back and forth doesn't
    /// stack relayouts.
    fn can_auto_turn(&self) -> bool {
        !self.layout.running()
            && matches!(self.overlay, Overlay::None)
            && self.selection.selected.is_none()
            && !self.selection.extending
            && self.extension.is_none()
            && self.search_bar.is_none()
    }
    fn waiting_for_dark(&self) -> bool {
        self.error.is_none()
            && !matches!(self.overlay, Overlay::Layout(_))
            && self.shown.as_ref().is_some_and(|p| p.dark != self.dark)
    }

    fn fills_canvas(&self) -> bool {
        self.shown.as_ref().is_some_and(|p| p.dark == self.dark) || self.waiting_for_open()
    }

    fn keeps_canvas(&self) -> bool {
        self.waiting_for_open()
    }

    /// The bars keep the reading of the reader's last own redraw (see
    /// `draw`); only the Reader Menu and the Layout overlay show it live.
    fn shows_live_battery(&self) -> bool {
        matches!(self.overlay, Overlay::Menu(_) | Overlay::Layout(_))
    }

    /// Plain reading (no selection, highlight extension or search bar) and
    /// the Reader Menu, which the drawer replaces.
    fn allows_top_drawer(&self) -> bool {
        match self.overlay {
            Overlay::Menu(_) => true,
            Overlay::None => {
                self.selection.selected.is_none()
                    && !self.selection.extending
                    && self.extension.is_none()
                    && self.search_bar.is_none()
            }
            _ => false,
        }
    }

    fn top_drawer_book(&self) -> Option<TopDrawerBook> {
        Some(TopDrawerBook { title: self.metadata.title.clone(), searchable: self.kind() != BookKind::Comic })
    }

    fn on_top_drawer_book(&mut self, action: TopDrawerBookAction, cx: &mut EventCx) -> Action {
        match action {
            TopDrawerBookAction::CloseBook => match self.close() {
                Ok(()) => Action::Pop,
                Err(e) => {
                    cx.toast(e.to_string(), None);
                    Action::None
                }
            },
            TopDrawerBookAction::Search => {
                self.open_search(None, cx);
                Action::None
            }
        }
    }

    fn top_drawer_opened(&mut self) {
        self.offer_answer(offer::Answer::Stay, None);
        // Settings opens from the drawer: a pending text or layout save would
        // otherwise be written over what it changes. A failure shows in the pill.
        let _ = self.flush_text_settings();
        if matches!(self.overlay, Overlay::Menu(_)) {
            self.overlay = Overlay::None;
        }
    }

    fn draw(&mut self, cx: &mut DrawCx) {
        if self.waiting_for_open() {
            return;
        }
        let t = cx.theme;
        // The clock and battery change only with the reader's own redraws
        // (a new page, closing an overlay, wake), never with a battery poll
        // alone. The layout screen shows them live.
        let bare = matches!(self.overlay, Overlay::None);
        if self.bars.live_due || bare && !self.bars.drawn_bare || matches!(self.overlay, Overlay::Layout(_)) {
            self.bars.clock = crate::clock::LocalTime::now();
            self.bars.battery = cx.battery;
            self.bars.live_due = false;
        }
        self.bars.drawn_bare = bare;
        if let Overlay::ImageViewer(viewer) = &mut self.overlay {
            viewer.draw(cx);
            return;
        }
        if let Overlay::Layout(view) = &self.overlay {
            // Full screen: the page underneath isn't drawn.
            let data = bar_data(
                &self.toc,
                &self.metadata,
                &self.page_map,
                self.shown.as_deref(),
                self.target,
                self.pages,
                &self.bars,
                stable_pages(&self.bars, self.bars.stable_screen, self.settings.page_chars(), self.pdf.is_some()),
                cx.l10n,
            );
            view.draw(cx, &data);
            return;
        }
        // Once per draw: the bars, the bookmark mark and the folded search bar.
        let geometry = self.page_geometry(t.dpi);
        if let Some(page) = &self.shown {
            if page.dark == self.dark {
                match page.color {
                    crate::gfx::ColorMode::Gray8 => cx.canvas.set_gray(&page.pixels),
                    crate::gfx::ColorMode::Color32 => cx.canvas.set_rgba_opaque(&page.pixels),
                }
            }
            let layout = &self.settings.page_layout;
            if layout.top.on || layout.bottom.on || layout.progress != crate::page_layout::ProgressLine::Off {
                let started = Instant::now();
                if layout.chapter_marks && self.bars.ticks.is_none() {
                    let ticks = bar_data(
                        &self.toc,
                        &self.metadata,
                        &self.page_map,
                        Some(page),
                        self.target,
                        self.pages,
                        &self.bars,
                        stable_pages(
                            &self.bars,
                            self.bars.stable_screen,
                            self.settings.page_chars(),
                            self.pdf.is_some(),
                        ),
                        cx.l10n,
                    )
                    .chapter_starts();
                    self.bars.ticks = Some(ticks);
                }
                let data = bar_data(
                    &self.toc,
                    &self.metadata,
                    &self.page_map,
                    Some(page),
                    self.target,
                    self.pages,
                    &self.bars,
                    stable_pages(&self.bars, self.bars.stable_screen, self.settings.page_chars(), self.pdf.is_some()),
                    cx.l10n,
                );
                bars::draw(cx, layout, &geometry, &data, self.is_rtl());
                log::debug!("bars drawn in {} us", started.elapsed().as_micros());
            }
        } else if let Some(error) = &self.error {
            let width = self.screen.w - 2 * t.margin;
            let r = Rect::new(t.margin, self.screen.h / 2 - t.mm(10.0), width, t.mm(20.0));
            cx.paragraph(error, t.body, r, HAlign::Center);
        } else {
            self.opening_dots.draw_notice(cx, &cx.l10n.t("reader-opening-book"), self.screen.inset(t.margin));
        }
        let matching_page = self.shown.as_ref().is_some_and(|p| p.dark == self.dark);
        if let Some(page) = &self.shown
            && page.dark == self.dark
        {
            // About 0.2 mm on gray screens, half as thick again in colour so
            // a line reads at Kaleido's half-resolution colour.
            let line = t.mm(0.2).max(1);
            let line = if cx.canvas.mode() == crate::gfx::ColorMode::Color32 { line * 3 / 2 } else { line };
            crate::document::thread::Paint::draw(&page.painted, cx.canvas, line);
        }
        if matching_page && let Some((_, rects)) = &self.highlight {
            for rect in rects {
                cx.canvas.invert_rect(*rect);
            }
        }
        // Looked up at draw time, so toggling never renders the page again.
        let mark = self.mark_in(t, &geometry);
        if self.page_bookmarked() {
            cx.icons.draw(cx.canvas, Icon::BookmarkRibbon, mark, INK);
        }
        if let Some(page) = &self.shown
            && page.dark == self.dark
            && self.settings.reading_mark
        {
            self.reading_mark.draw(cx, self.screen, &geometry, &page.position);
        }
        if let Some(bar) = &mut self.extension {
            bar.draw(cx, self.target, self.pages, self.selection.busy() || self.layout.running());
        }
        // After the bar, so a handle over its buttons stays visible.
        if matching_page {
            self.selection.draw(cx, self.handle_cover(t));
        }
        // Folded, the search bar shows in the bottom bar's band (the page
        // bars' geometry), or on the bottom edge; with no page there is
        // nothing to fold onto.
        if !self.selection.extending
            && self.search_bar.as_ref().is_some_and(|bar| !bar.folded() || self.shown.is_some())
            && let Some(bar) = &mut self.search_bar
        {
            bar.place_folded(geometry.bottom_bar);
            bar.draw(cx, &self.search);
        }
        self.back_rect = Rect::default();
        if self.back_visible() {
            // Over the bottom margin, where the search bar sits.
            let pill = Toast { text: self.back_label(), icon: Some(Icon::ArrowLeft), until: Instant::now() };
            self.back_rect = pill.draw_above(cx, self.screen.bottom() - t.mm(1.5));
        }
        // The server's position, above the back pill when both show.
        let bottom =
            if self.back_rect.is_empty() { self.screen.bottom() - t.mm(1.5) } else { self.back_rect.y - t.mm(2.0) };
        self.draw_pill(cx, bottom);
        if self.card_visible()
            && let Some(card) = self.offer.card()
        {
            card.draw(cx);
        }
        let shown_off = self.shown_offset();
        let shown_num = self.shown.as_ref().map(|p| p.number);
        match &mut self.overlay {
            Overlay::None => {}
            Overlay::Menu(menu) => {
                // The slider runs over main pages; at the page on screen's
                // place (a hidden page sits at the main page after it), it
                // stands for that page.
                let hidden = &self.bars.hidden;
                let index = menu.progress.value as usize;
                let here = (self.shown.as_ref()).filter(|p| hidden.main_index(p.number, self.pages) == index);
                let page = here.map_or_else(|| hidden.main_page(index, self.pages), |p| p.number);
                let book_fallback = cx.l10n.t("reader-book-fallback");
                let title = reader::chapter_title(&self.toc, page).unwrap_or(book_fallback);
                // The same percentage as the bars and Home, for the page on screen.
                let last_main = hidden.last_main_page(self.pages);
                let percent = here.map(|p| reader::bars::book_percent(p.number, last_main, self.bars.progress(p)));
                let laid_out = !self.layout.busy();
                let on = self.shown.as_ref().is_some_and(|p| self.annotations.bookmarked(p.number));
                menu.set_bookmark(on, laid_out && !self.annotations.checking());
                let numbering = page_numbering(
                    &self.page_map,
                    &self.bars.hidden,
                    self.settings.page_numbers(),
                    stable_pages(&self.bars, self.bars.stable_screen, self.settings.page_chars(), self.pdf.is_some()),
                );
                let offset = if numbering.uses_generated() {
                    crate::screens::reader_menu::slider_offset(
                        &self.toc,
                        self.bars.text.as_deref(),
                        shown_num,
                        shown_off,
                        page,
                        self.pages,
                    )
                } else {
                    None
                };
                menu.draw(
                    cx,
                    &MenuBook {
                        chapter: &title,
                        page,
                        pages: self.pages,
                        percent,
                        pages_ready: laid_out,
                        pages_stale: self.bars.pages_stale,
                        numbering,
                        offset,
                    },
                );
            }
            Overlay::Text(sheet) => sheet.draw(cx, &self.settings.typography),
            Overlay::PageView(sheet) => sheet.draw(cx),
            Overlay::Layout(_) => {}
            Overlay::Fonts(fonts) => fonts.draw(cx),
            Overlay::Contents(contents) => contents.draw(cx),
            Overlay::Lookup(lookup) => lookup.draw(cx),
            Overlay::SelectionActions(actions) => actions.draw(cx),
            Overlay::Search(view) => {
                let numbering = page_numbering(
                    &self.page_map,
                    &self.bars.hidden,
                    self.settings.page_numbers(),
                    stable_pages(&self.bars, self.bars.stable_screen, self.settings.page_chars(), self.pdf.is_some()),
                );
                view.draw(cx, &self.search, &self.toc, self.cache.generation, numbering);
            }
            Overlay::Highlights(view) => {
                let numbering = notes_numbering(
                    &self.page_map,
                    self.settings.page_numbers(),
                    stable_pages(&self.bars, self.bars.stable_screen, self.settings.page_chars(), self.pdf.is_some()),
                );
                view.draw(cx, &self.annotations, numbering, self.layout.busy());
            }
            Overlay::Footnote(note) => note.draw(cx),
            Overlay::RemoveBookmark(confirm) => confirm.draw(cx),
            Overlay::Install(sheet) => sheet.draw(cx),
            Overlay::End(sheet) => sheet.draw(cx),
            Overlay::ImageViewer(_) => {}
        }
        // Drawing the card may have taken a reply that matched another span.
        self.fit_selection();
        // Without a page, the centred message above is the only one.
        let settings_failed = self.settings_save_pending && self.settings_save_at.is_none();
        if self.shown.is_some()
            && (self.layout_notice() || self.error.is_some() || self.save_error.is_some() || settings_failed)
        {
            let message: std::borrow::Cow<'_, str> = self
                .error
                .as_deref()
                .map(std::borrow::Cow::Borrowed)
                .or_else(|| self.save_error.as_ref().map(|_| cx.l10n.t("reader-save-place-error")))
                .or_else(|| settings_failed.then(|| cx.l10n.t("reader-save-text-error")))
                .unwrap_or_else(|| cx.l10n.t("reader-laying-out"));
            // Styled like the back pill, its top where the plain line's was.
            let pill = Toast { text: message.into_owned(), icon: None, until: Instant::now() };
            pill.draw_above(cx, t.mm(26.0));
        }
    }
    /// Page buttons turn pages in plain reading, like a tap on a page-turn
    /// zone, and page an open list or card as a swipe on it would; over a
    /// selection or other overlays they do nothing.
    fn on_key(&mut self, key: KeyAction, cx: &mut EventCx) -> Action {
        if self.card_visible() {
            self.offer_answer(offer::Answer::Stay, Some(cx));
        }
        // Over the end-of-book sheet, back closes it and turns back.
        if matches!(self.overlay, Overlay::End(_)) {
            if key.step() < 0 {
                self.overlay = Overlay::None;
                cx.redraw();
                self.step(key.step(), cx);
            }
            return Action::None;
        }
        let paged = match &mut self.overlay {
            Overlay::None => {
                if self.selection.selected.is_none() && !self.selection.extending && self.extension.is_none() {
                    self.step(key.step(), cx);
                }
                false
            }
            Overlay::Contents(contents) => contents.on_key(key),
            Overlay::Fonts(fonts) => fonts.on_key(key),
            Overlay::Search(view) => view.on_key(key, &mut self.search),
            Overlay::Highlights(view) => view.on_key(key),
            Overlay::Lookup(lookup) => lookup.on_key(key, cx.theme),
            Overlay::Footnote(note) => note.on_key(key),
            _ => false,
        };
        if paged {
            cx.redraw();
        }
        Action::None
    }
    fn on_gesture(&mut self, g: Gesture, cx: &mut EventCx) -> Action {
        let action = self.gesture(g, cx);
        // Menus, selection and lookups interrupt reading: the page shown
        // now isn't timed for reading speed.
        if !matches!(self.overlay, Overlay::None) || self.selection.selected.is_some() || self.selection.extending {
            self.bars.sampler.reset();
        }
        action
    }
    fn begin_batch(&mut self) {
        self.batching = true;
    }
    fn finish_batch(&mut self, cx: &mut EventCx) {
        self.batching = false;
        if self.pending_turn {
            self.commit_turn(cx);
        }
    }
    fn busy(&self) -> bool {
        self.annotations.resolving
            || self.offer.busy()
            || self.language.busy()
            || self.annotations.paint_pending
            || self.annotations.importing
            || self.annotations.exporting
            || self.annotations.pending
            || self.annotations.service.is_some() && !self.annotations.ready && self.annotations.load_error.is_none()
            || matches!(&self.overlay, Overlay::Lookup(lookup) if lookup.busy())
            || matches!(&self.overlay, Overlay::Search(_)) && self.search.running()
            || self.highlight_pending.is_some()
            || self.link_pending.is_some()
            || self.image_pending.is_some()
            || self.panel_pending.is_some()
            || self.jump != 0
            || self.selection.busy()
            || self.layout.busy()
            || self.shown.as_ref().is_some_and(|p| !self.is_target(p) || p.dark != self.dark)
    }
    fn deadline(&self) -> Option<Instant> {
        let step = match &self.overlay {
            Overlay::Text(s) => s.deadline(),
            Overlay::PageView(s) => s.deadline(),
            Overlay::Layout(view) => view.deadline(),
            _ => None,
        };
        let opening_dots =
            (self.shown.is_none() && self.error.is_none()).then(|| self.opening_dots.deadline()).flatten();
        [
            self.layout.due(),
            match self.layout.notice() {
                Notice::At(at) => Some(at),
                _ => None,
            },
            step,
            self.opening_notice_at,
            opening_dots,
            self.dictionary_prepare_at,
            self.language.detect_at,
            self.settings_save_at,
        ]
        .into_iter()
        .flatten()
        .min()
    }
    fn has_idle_work(&self) -> bool {
        matches!(&self.overlay, Overlay::Lookup(lookup) if lookup.paginating())
    }
    fn on_idle(&mut self, text: &mut crate::gfx::TextRenderer) -> bool {
        if let Overlay::Lookup(lookup) = &mut self.overlay { lookup.on_idle(text) } else { false }
    }
    fn on_tick(&mut self, cx: &mut EventCx) -> Action {
        if let Overlay::Text(s) = &mut self.overlay {
            let typography = self.settings.typography.clone();
            if s.on_tick(cx.now, &mut self.settings.typography) {
                self.text_changed(&typography);
                cx.redraw();
            }
        }
        if let Overlay::PageView(s) = &mut self.overlay
            && let Some(mut view) = self.pdf.clone()
            && s.on_tick(cx.now, &mut view)
        {
            self.pdf_changed(view);
            cx.redraw();
        }
        if let Overlay::Layout(view) = &mut self.overlay
            && view.on_tick(cx.now)
        {
            cx.redraw();
        }
        // A failure shows in the pill.
        if self.settings_save_at.is_some_and(|t| cx.now >= t) && self.flush_text_settings().is_err() {
            cx.redraw();
        }
        if self.opening_notice_at.is_some_and(|t| cx.now >= t) {
            self.opening_notice_at = None;
            if self.shown.is_none() && self.error.is_none() {
                cx.refresh(self.screen, RefreshMode::Ui);
            }
        }
        if self.shown.is_none() && self.error.is_none() {
            if self.opening_dots.on_tick(cx.now) {
                cx.redraw();
            }
        } else {
            self.opening_dots.stop();
        }
        if self.dictionary_prepare_at.is_some_and(|t| cx.now >= t) {
            self.dictionary_prepare_at = None;
            let selection = self.dictionary_selection(&self.store.book(&self.id));
            self.dictionary_service().prepare(selection);
        }
        if self.language.detect_at.is_some_and(|t| cx.now >= t) {
            self.language.detect_at = None;
            self.start_language_detection();
        }
        if self.layout.due().is_some_and(|t| cx.now >= t) {
            // Over the Text sheet, a preview: partial where the book allows.
            let preview = self.trying_text();
            let (trying, notice) = match self.layout.notice() {
                Notice::Hidden if preview => (true, Notice::At(cx.now + LAYOUT_NOTICE_DELAY)),
                notice => (preview || self.layout.trying(), notice),
            };
            self.layout = LayoutState::Running { trying, notice };
            self.send_layout(preview);
        }
        if let LayoutState::Debouncing { notice, .. } | LayoutState::Running { notice, .. } = &mut self.layout
            && matches!(notice, Notice::At(t) if cx.now >= *t)
        {
            *notice = Notice::Shown;
            cx.redraw();
        }
        Action::None
    }
    fn on_return(&mut self, cx: &mut EventCx) {
        if self.store.settings_saves() != self.settings_seen {
            let saved = self.store.settings();
            self.sync_settings(&saved);
            cx.redraw();
        }
        // A pull *Sync now* asked for while Settings was on top.
        self.receive_sync(cx);
    }
    fn on_background(&mut self, cx: &mut EventCx) {
        if self.store.settings_saves() != self.settings_seen {
            // Settings (perhaps opened over this book) saved: apply what the
            // reader reads from them on its own.
            let saved = self.store.settings();
            let before_rtl = self.is_rtl();
            let before_hide = self.effective_hide_notes();
            self.sync_settings(&saved);
            if self.is_rtl() != before_rtl || self.effective_hide_notes() != before_hide {
                cx.redraw();
            }
        }
        if let Overlay::Lookup(lookup) = &mut self.overlay {
            lookup.receive(cx);
        }
        let bookmarked = self.page_bookmarked();
        if self.annotations.drain(self.cache.generation, &self.worker, cx) {
            if let Overlay::Highlights(view) = &mut self.overlay {
                let numbering = notes_numbering(
                    &self.page_map,
                    self.settings.page_numbers(),
                    stable_pages(&self.bars, self.bars.stable_screen, self.settings.page_chars(), self.pdf.is_some()),
                );
                view.refresh_keep(&self.annotations, numbering);
            }
            self.redraw_for_annotations(bookmarked, cx);
        }
        if let Some(result) = self.annotations.koreader.take() {
            self.koreader_checked(result, cx);
        }
        let before_rtl = self.is_rtl();
        self.receive_language();
        if self.is_rtl() != before_rtl {
            cx.redraw();
        }
        self.receive_sync(cx);
        let had_error = self.save_error.is_some();
        for result in self.persistence.drain() {
            self.save_error = result.err().map(|e| format!("{e:#}"));
            if self.save_error.is_some() {
                // Report even a failure followed by a successful later save
                // in this same batch of worker replies.
                cx.toast(cx.l10n.t("reader-save-place-error"), None);
            }
        }
        // A failure that persists stays in the pill `draw` shows; it isn't toasted again on every wakeup.
        if had_error && self.save_error.is_none() {
            cx.redraw();
        }
    }
    fn on_text_input(&mut self, input: &crate::platform::TextInput, cx: &mut EventCx) -> bool {
        match &mut self.overlay {
            Overlay::Lookup(lookup) => lookup.on_text_input(input, cx),
            Overlay::Highlights(view) => {
                let (consumed, event) = view.input(input);
                if consumed {
                    cx.redraw();
                }
                if let Some(event) = event {
                    self.annotation_event(event, cx);
                }
                consumed
            }
            Overlay::Search(view) => {
                let (consumed, event) = view.on_text_input(input);
                if consumed {
                    cx.redraw();
                }
                if let Some(event) = event {
                    self.on_search(event, cx);
                }
                consumed
            }
            _ => false,
        }
    }
    fn take_page_turn(&mut self) -> bool {
        std::mem::take(&mut self.turned)
    }
    fn after_present(&mut self) {
        if self.shown.is_some()
            && let Some(started) = self.opened_at.take()
        {
            log::info!("startup stage: book first page requested elapsed_us={}", started.elapsed().as_micros());
            let at = Instant::now() + DICTIONARY_PREPARE_DELAY;
            // Nothing is looked up in a PDF.
            self.dictionary_prepare_at = self.pdf.is_none().then_some(at);
            if self.language.needs_detection() {
                self.language.detect_at = Some(at);
            }
        }
        self.save();
        self.send_page_status();
        self.track_reading(Moment::now());
        self.sync_presented(Instant::now());
    }
    fn set_covered(&mut self, covered: bool) {
        self.covered = covered;
        if covered {
            self.stats.pause(Moment::now());
        }
    }
    fn on_sleep(&mut self) {
        // The page comes back with the highlight's shading while asleep, so
        // it shows on wake; close and quit don't ask for it.
        self.end_adjustment(true);
        self.stop_pending();
        // The end sheet is dropped below, so its mark goes too: it waits for
        // the sheet to reach the screen. A forward turn's stays, like the
        // position, and is sent when its page shows after wake.
        if self.page_status == Some(paging::PageStatus::End) {
            self.page_status = None;
        }
        // Tried settings are laid out in full, not waited for.
        if self.trying_text() {
            self.close_text();
        }
        // Failures stay pending and show after wake; the log keeps them too.
        if let Err(e) = self.save_all() {
            log::error!("saving before sleep: {e:#}");
        }
        self.queue_sync(crate::sync::service::Trigger::Sleep);
        // Sleep interrupts reading; after wake the bars show the new time.
        self.bars.sampler.reset();
        self.bars.live_due = true;
        // Dropping the controls cancels held steppers and slider drags. An open
        // note editor stays, so typed text survives sleep.
        if !matches!(&self.overlay, Overlay::Highlights(view) if view.editing_note()) {
            self.overlay = Overlay::None;
        }
    }
    fn on_wake(&mut self, _now: Instant) {
        self.sync_on_wake();
    }
    fn on_quit(&mut self) -> anyhow::Result<()> {
        self.stop_pending();
        // Saved first, as at close: the sync thread reads `sync_seen`.
        let saved = self.save_all_and_dictionary(true);
        self.sync_quit();
        saved
    }
}
