//! Worker replies and the requests that lead to them: `receive` handles
//! each reply and `report_error` shows what failed; `display` and
//! `show_preview` put a page on screen. Layouts: `send_layout`,
//! `close_text`, `layout_landed`, `trying_text`, `layout_notice`. Pages:
//! `prefetch`, `neighbour`, `is_target`, `target_shown`, `request_target`.
use super::draw::same_pixels;
use super::*;

impl Reader {
    pub fn receive(&mut self, reply: Reply, cx: &mut EventCx) {
        match reply {
            reply @ Reply::Resolved { generation, preview, revision, .. } if generation == self.cache.generation => {
                let current = if preview {
                    revision == self.annotations.import_id
                } else {
                    revision == self.annotations.revision
                };
                let bookmarked = self.page_bookmarked();
                if current && self.annotations.receive(reply) {
                    let removed = std::mem::take(&mut self.annotations.removed);
                    if !preview {
                        // Pages painted under another revision are rendered
                        // again only where highlights were or now are; the
                        // others would come back with the same pixels.
                        let annotations = &self.annotations;
                        let stale = |p: &Page| {
                            p.annotation_revision != annotations.painted
                                && (!p.annotations.is_empty()
                                    || !p.painted.is_empty()
                                    || annotations.highlighted(p.number))
                        };
                        self.cache.evict(stale);
                        let shown = self.shown.as_ref().is_some_and(|p| {
                            p.generation == self.cache.generation
                                && self.is_target(p)
                                && p.dark == self.dark
                                && !stale(p)
                        });
                        if !shown && self.cache.get(self.target, self.target_part).is_none() {
                            self.annotations.paint_pending = true;
                            self.request_target();
                        }
                        self.prefetch();
                    }
                    if let Overlay::Highlights(view) = &mut self.overlay {
                        let numbering = notes_numbering(
                            &self.page_map,
                            self.settings.page_numbers(),
                            stable_pages(
                                &self.bars,
                                self.bars.stable_screen,
                                self.settings.page_chars(),
                                self.pdf.is_some(),
                            ),
                        );
                        view.records_removed(&removed, cx.theme);
                        view.refresh_keep(&self.annotations, numbering);
                    }
                    self.redraw_for_annotations(bookmarked, cx);
                }
            }
            Reply::Selection { request, result } if self.highlight_pending == Some(request) => {
                self.highlight_pending = None;
                match result {
                    Ok(Some(found)) if self.hit_shown(request, &found.range.start) => {
                        self.show_hit(request, found.rects);
                        cx.redraw();
                    }
                    // Not on screen yet: keep it for when its page arrives.
                    Ok(Some(found)) if request.generation == self.cache.generation && !self.layout.running() => {
                        self.highlight_found = Some((request, found.range.start, found.rects));
                    }
                    Ok(_) => {}
                    Err(message) => log::warn!("search highlight: {message}"),
                }
            }
            Reply::Selection { request, result } => {
                let context = self.selection_context();
                self.selection.receive(request, result, context, &self.worker, cx);
                self.selection_released(cx);
            }
            Reply::Jumped { jump, page } if page.generation == self.cache.generation => {
                if jump == self.jump {
                    self.jump = 0;
                    self.jump_destination = None;
                    self.target = page.number;
                    self.target_part = page.part;
                }
                let dark_ok = page.dark == self.dark;
                let current = page.contrast == self.contrast() && page.hinting == self.hinting() && dark_ok;
                if current {
                    self.cache.insert(page.clone(), (self.target, self.target_part));
                }
                if self.is_target(&page) {
                    if dark_ok {
                        self.display(page, cx);
                    } else if let Some(cached) = self.cache.get(self.target, self.target_part) {
                        self.display(cached, cx);
                    }
                    if !current {
                        self.request_target();
                    }
                }
            }
            Reply::Link { request, result } => self.link_arrived(request, result, cx),
            Reply::Image { request, result } => self.image_arrived(request, result, cx),
            Reply::Panel { request, zoom } => self.panel_arrived(request, zoom, cx),
            Reply::Located { request, found } if self.pill_lookup(request) => self.pill_located(request, found, cx),
            Reply::Located { request, found } => self.offer_located(request, found, cx),
            Reply::Opening { request, result } => {
                let chapter = reader::chapter_title(&self.toc, request.page).unwrap_or_default().into_owned();
                if let Some(message) = self.annotations.receive_opening(request, result, self.cache.generation, chapter)
                {
                    cx.toast(message, None);
                }
                cx.redraw();
            }
            Reply::Search { request, result } => {
                if self.search.receive(request, result)
                    && (matches!(self.overlay, Overlay::Search(_)) || self.search_bar.is_some())
                    && (!self.search.running() || self.search_redraw.is_none_or(|t| cx.now >= t))
                {
                    // Bounded e-ink updates while hits stream in; the final reply always shows.
                    self.search_redraw = Some(cx.now + Duration::from_secs(1));
                    cx.redraw();
                }
            }
            Reply::Opened {
                generation,
                metadata,
                toc,
                page_map,
                pages,
                current,
                part,
                lost,
                pdf,
                contents_pending,
                flows,
                starts,
            } if generation == self.cache.generation => {
                // A comic's direction, when the library didn't carry it
                // (the view's override still wins in `is_rtl`).
                if self.kind() == BookKind::Comic && metadata.page_progression.is_some() {
                    self.comic_progression = metadata.page_progression;
                }
                self.metadata = metadata;
                // Untitled books (common for PDFs) show their file name, as
                // in the library, rather than the bars' "Book".
                if self.metadata.title.trim().is_empty()
                    && let Some(path) = &self.book_path
                {
                    self.metadata.title = file_title(path);
                }
                self.toc = toc;
                self.contents_pending = contents_pending;
                self.bars.ticks = None;
                self.page_map = page_map;
                self.pages = pages.max(1);
                self.bars.flows = flows;
                self.bars.starts = starts;
                self.pdf = pdf;
                self.rebuild_hidden();
                // The crop computed on first open, or a view the book thread
                // corrected: saved in order with positions.
                if let Some(view) = &self.pdf
                    && self.saved_pdf.as_ref() != Some(view)
                {
                    self.saved_pdf = Some(view.clone());
                    self.persistence.save_pdf_view(view.clone());
                }
                // Not lost progress: a KOReader position that doesn't fit.
                if lost && generation == self.bars.opened && self.offer.saved_from_koreader() {
                    cx.toast(offer::lost(cx.l10n), None);
                }
                self.offer_locate(cx);
                self.annotations.resolve(generation, &self.worker);
                self.target = current.min(self.pages - 1);
                self.target_part = part;
                if matches!(self.overlay, Overlay::Contents(_)) {
                    self.open_contents(cx.theme);
                    cx.redraw();
                } else if let Overlay::Highlights(view) = &mut self.overlay {
                    let numbering = notes_numbering(
                        &self.page_map,
                        self.settings.page_numbers(),
                        stable_pages(
                            &self.bars,
                            self.bars.stable_screen,
                            self.settings.page_chars(),
                            self.pdf.is_some(),
                        ),
                    );
                    view.refresh_keep(&self.annotations, numbering);
                    cx.redraw();
                } else if matches!(self.overlay, Overlay::Menu(_)) {
                    cx.redraw();
                }
            }
            Reply::Contents { generation, toc } if generation == self.cache.generation => {
                // The bars' chapter items and marks, the Contents list and
                // chapter names now have it; the redraw shows what changed.
                self.toc = toc;
                self.contents_pending = false;
                self.bars.ticks = None;
                // Left-out sections resolve against the Contents: after a
                // relayout no text map follows to rebuild them, so a page
                // already presented with an empty Contents must re-save.
                if self.rebuild_hidden() || self.sections_pruned {
                    self.save_pending = true;
                }
                if matches!(self.overlay, Overlay::Contents(_)) {
                    self.open_contents(cx.theme);
                }
                cx.redraw();
            }
            Reply::TextMap { generation, map } if generation >= self.bars.opened => {
                self.annotations.offsets = map.annotations.clone();
                self.bars.text = Some(map);
                self.latch_stable_screen();
                self.bars.ticks = None;
                self.rebuild_hidden();
                let shown_off = self.shown_offset();
                if matches!(self.overlay, Overlay::Contents(_))
                    && self.bars.text.as_ref().is_some_and(|t| t.has_non_linear_flows)
                {
                    self.open_contents(cx.theme);
                    cx.redraw();
                } else if let Overlay::Highlights(view) = &mut self.overlay {
                    // Entries resolved before the offsets were collected
                    // take their generated labels from the map now.
                    let numbering = notes_numbering(
                        &self.page_map,
                        self.settings.page_numbers(),
                        stable_pages(
                            &self.bars,
                            self.bars.stable_screen,
                            self.settings.page_chars(),
                            self.pdf.is_some(),
                        ),
                    );
                    view.refresh_keep(&self.annotations, numbering);
                    cx.redraw();
                } else if let Overlay::Contents(contents) = &mut self.overlay {
                    // Generated pages may label the entries now.
                    let numbering = page_numbering(
                        &self.page_map,
                        &self.bars.hidden,
                        self.settings.page_numbers(),
                        stable_pages(
                            &self.bars,
                            self.bars.stable_screen,
                            self.settings.page_chars(),
                            self.pdf.is_some(),
                        ),
                    );
                    contents.refresh_labels(
                        numbering,
                        self.bars.text.as_deref(),
                        shown_off,
                        self.target,
                        self.pages,
                        self.bars.pages_stale,
                    );
                }
                if matches!(self.overlay, Overlay::Contents(_) | Overlay::Menu(_))
                    && self.page_map.is_empty()
                    && self.settings.page_numbers() == crate::page_layout::PageNumbers::Book
                {
                    cx.redraw();
                }
                let has_hidden = !self.bars.hidden.is_empty();
                if has_hidden {
                    self.save_pending = true;
                }
                // Time left, ticks, a generated Book page and (with hidden
                // ranges) percentage can now show; the first page is often
                // up already.
                let layout = &self.settings.page_layout;
                let uses = |bar: &crate::page_layout::Bar| {
                    bar.on
                        && bar.slots.iter().flatten().any(|i| {
                            matches!(
                                i,
                                crate::page_layout::BarItem::TimeLeftChapter
                                    | crate::page_layout::BarItem::TimeLeftBook
                            ) || (has_hidden && *i == crate::page_layout::BarItem::Percent)
                        })
                };
                // The bar redraws on the map's arrival whenever it would
                // change: from blank while waiting to generated pages, or
                // to screen pages for a book with no text.
                let generated_bar = self.page_map.is_empty()
                    && self.pdf.is_none()
                    && self.settings.page_layout.shows(crate::page_layout::BarItem::BookPage);
                let bars_need = uses(&layout.top)
                    || uses(&layout.bottom)
                    || layout.progress != crate::page_layout::ProgressLine::Off
                    || generated_bar
                    || (has_hidden && matches!(self.overlay, Overlay::Menu(_)));
                if self.shown.is_some() && bars_need {
                    cx.redraw();
                }
            }
            // Drawn before a contrast, hinting or polarity change: only the page wanted now is drawn again.
            Reply::Page(page)
                if page.generation == self.cache.generation
                    && (page.contrast != self.contrast()
                        || page.hinting != self.hinting()
                        || page.dark != self.dark) =>
            {
                if self.is_target(&page)
                    && !self.pending_turn
                    && self.cache.get(self.target, self.target_part).is_none()
                    && self.cache.request(page.number, page.part)
                {
                    self.worker.send(Command::Page {
                        generation: page.generation,
                        number: page.number,
                        part: page.part,
                        dark: self.dark,
                        prefetch: false,
                    });
                }
            }
            Reply::Page(page)
                if page.generation == self.cache.generation
                    && (self.annotations.service.is_none()
                        || self.annotations.resolving
                        || page.annotation_revision == self.annotations.painted) =>
            {
                self.cache.insert(page.clone(), (self.target, self.target_part));
                if self.is_target(&page) && !self.pending_turn {
                    self.display(page, cx);
                }
            }
            // Painted under a resolution since replaced: asked for again if
            // wanted now, and never left in `requested`.
            Reply::Page(page) if page.generation == self.cache.generation => {
                self.cache.dropped(page.number, page.part);
                if page.number == self.target && !self.pending_turn && self.cache.request(page.number, page.part) {
                    self.worker.send(Command::Page {
                        generation: page.generation,
                        number: page.number,
                        part: page.part,
                        dark: self.dark,
                        prefetch: false,
                    });
                }
            }
            // Dropped for a newer turn or a jump: the target (turned back
            // to) is asked for now, and a neighbour of the page on screen
            // too; otherwise the next prefetch asks again.
            Reply::PrefetchDropped { generation, number, part } if generation == self.cache.generation => {
                self.cache.dropped(number, part);
                if number == self.target && !self.pending_turn {
                    self.request_target();
                } else if !self.pending_turn
                    && self.jump == 0
                    && !self.layout.running()
                    && self.shown.as_ref().is_some_and(|p| p.generation == generation && self.is_target(p))
                {
                    self.prefetch();
                }
            }
            Reply::PageFailed { generation, number, part, message } if generation == self.cache.generation => {
                self.cache.dropped(number, part);
                log::error!("page {}: {message}", number + 1);
                // A speculative failure must not abandon another pending turn.
                if number == self.target
                    && self.cache.resolve(number, part) == self.cache.resolve(number, self.target_part)
                {
                    self.target_shown();
                    self.turn_pending = false;
                    self.pending_turn = false;
                    // A repaint of the target ends here too: it never displays.
                    self.annotations.paint_pending = false;
                    // So does an Adjust waiting for this page, or touches
                    // would stay ignored. Asking for the page again would
                    // only fail again.
                    self.end_adjustment(false);
                    // Over a page still shown, the toast is enough: reading goes on.
                    if self.shown.is_none() {
                        self.error = Some(message.clone());
                        self.opening_dots.stop();
                    }
                    self.report_error(message, cx);
                }
            }
            Reply::Preview(page) if page.generation == self.cache.generation && self.layout.trying() => {
                self.show_preview(page, cx);
            }
            Reply::Error { generation, message } if generation == 0 || generation == self.cache.generation => {
                log::error!("{message}");
                let dropped = self.offer.abandon();
                self.offer_dropped(dropped);
                self.error = Some(message.clone());
                // A failed layout drops the resolution it would have started,
                // and the repaint it would have shown.
                self.annotations.resolving = false;
                self.annotations.paint_pending = false;
                self.end_adjustment(false);
                self.opening_notice_at = None;
                self.opening_dots.stop();
                self.layout = LayoutState::Idle { trying: self.layout.trying() };
                self.pending_position = None;
                self.jump = 0;
                self.jump_destination = None;
                self.turn_pending = false;
                self.pending_turn = false;
                self.target_shown();
                if self.shown.is_none() {
                    cx.refresh(self.screen, RefreshMode::Ui);
                }
                self.report_error(message, cx);
            }
            _ => {}
        }
    }
    /// A toast over the page; without one, `draw` shows the error itself.
    fn report_error(&self, message: String, cx: &mut EventCx) {
        if self.shown.is_some() {
            cx.toast(message, None);
        } else {
            cx.redraw();
        }
    }
    pub(super) fn display(&mut self, page: Arc<Page>, cx: &mut EventCx) {
        // A page of the current revision is up, whether it came from a
        // repaint or the cache: nothing is left to repaint.
        if page.number == self.target {
            self.annotations.paint_pending = false;
        }
        let layout_changed = self.layout.running();
        // The full layout after closing the Text sheet: usually the same
        // pixels as the preview on screen, which then stays without a flash.
        let finalized = matches!(self.layout, LayoutState::Finalizing { .. });
        let unchanged = finalized && self.shown.as_ref().is_some_and(|shown| same_pixels(shown, &page));
        let queued = match &mut self.layout {
            LayoutState::Finalizing { pending_step } => pending_step.take(),
            _ => None,
        };
        let different = self
            .shown
            .as_ref()
            .is_none_or(|p| p.generation != page.generation || (p.number, p.part) != (page.number, page.part));
        if !different {
            // A jump to the page already shown: it has arrived.
            if page.number == self.target {
                self.turn_pending = false;
                self.bars.stepping = false;
                // Drawn again (a polarity change, say): the engine works again.
                if self.error.take().is_some() {
                    cx.redraw();
                }
            }
            if let Some(shown) = &self.shown
                && (shown.annotation_revision != page.annotation_revision
                    || shown.contrast != page.contrast
                    || shown.hinting != page.hinting
                    || shown.dark != page.dark)
            {
                let polarity_changed = shown.dark != page.dark;
                // Rendered again after a resolution: without highlights on
                // either version, the pixels are the same.
                let unmarked = |p: &Page| p.annotations.is_empty() && p.painted.is_empty();
                let restyled = shown.contrast != page.contrast || shown.hinting != page.hinting;
                let same = !polarity_changed && !restyled && unmarked(shown) && unmarked(&page);
                self.shown = Some(page);
                if !same {
                    cx.redraw();
                }
                if polarity_changed {
                    self.prefetch();
                }
            }
            return;
        }
        self.opening_notice_at = None;
        self.opening_dots.stop();
        if layout_changed {
            // The latest layout asked for, in full.
            self.layout.landed(true);
            self.bars.pages_stale = false;
        } else {
            self.bars.label_anchor = None;
        }
        // A page turn rather than a jump (links, Contents, Back), however
        // many pages a quick run of turns skipped.
        let stepped = self.bars.stepping && !layout_changed;
        // The page on screen before this one, for the refresh below.
        let shown_page = self.shown.as_ref().map(|p| p.number);
        let turn = match self.shown.as_deref() {
            Some(p) if std::mem::take(&mut self.bars.stepping) && !layout_changed => {
                let last = p.part + 1 >= p.parts;
                if (page.number, page.part) == (p.number, p.part + 1)
                    || page.number == p.number + 1 && page.part == 0 && last
                {
                    Turn::Forward
                } else if page.number == p.number && page.part + 1 == p.part
                    || page.number + 1 == p.number && page.part + 1 >= page.parts && p.part == 0
                {
                    Turn::Back
                } else {
                    Turn::Jump
                }
            }
            _ => Turn::Jump,
        };
        self.stats_turn = turn;
        // Sent once the page is on screen; a page displayed before then
        // replaces it.
        self.page_status = (turn == Turn::Forward).then_some(paging::PageStatus::TurnedForward);
        if let Some(sample) = self.bars.sampler.shown(cx.now, page.offset, turn) {
            self.bars.speed.add(sample);
            self.bars.global_speed.add(sample);
            self.bars.unsaved_seed = true;
        }
        self.bars.stepping = false;
        self.bars.live_due = true;
        if !self.selection.extending {
            self.selection.clear();
        }
        // The reading mark lasts until the reader turns the page; a jump
        // away and back keeps it.
        if stepped && self.shown.is_some() {
            self.clear_reading_mark();
        }
        self.highlight = None;
        if !self.trying_text() {
            // Switching Panels re-anchors to the page's first part, so a
            // Width part 2 never lands on panel 2: a page drawn in the other
            // mode landing after the switch (no layout for the new mode
            // running yet, so `pdf_changed`'s anchor stands) must not move
            // the anchor back to its own part. The pressed panel or Grid
            // quarter a long-press anchors to on the same page stands too.
            let shown = self.shown.as_ref().map_or((false, false), |p| (p.panels, p.grid));
            let panels_switched = !layout_changed && (self.panels_on(), self.grid_on()) != shown;
            if panels_switched {
                let anchor_page = pdf::parse_position(&self.anchor).map(|(page, _)| page);
                if anchor_page != Some(page.number) {
                    self.anchor = pdf::position(page.number, 0);
                }
            } else {
                self.anchor = page.position.clone();
            }
        }
        if let Some((request, _, rects)) = self.highlight_found.take_if(|(r, at, _)| {
            page.generation == r.generation
                && page.number == r.page
                && (self.pdf.is_none() || pdf::parse_position(at).is_some_and(|(_, part)| part == page.part))
        }) && self.layout.due().is_none()
        {
            self.show_hit(request, rects);
        }
        self.offer.shown(page.generation, page.number);
        if page.number == self.target {
            // A last part asked for is now known.
            self.target_part = page.part;
        }
        self.shown = Some(page.clone());
        self.pill_shown(cx);
        if self.adjust_pending {
            // The jump's page, nothing else: navigation (a key, a link) that
            // lands elsewhere ends the edit, showing the paint again, rather
            // than seeding its range on the wrong page.
            let seeded = self.shown.as_ref().is_some_and(|p| {
                p.generation == self.cache.generation
                    && self.adjusting.as_deref().is_some_and(|id| {
                        self.annotations
                            .adjust_index(id)
                            .is_some_and(|i| self.annotations.pages_of(i) == Some(p.number))
                    })
            });
            if seeded {
                self.seed_adjustment(cx.theme, false);
            } else {
                self.end_adjustment(true);
            }
        }
        if self.selection.extending
            && let Some(context) = self.selection_context()
        {
            self.selection.page(context, &self.worker);
        }
        self.save_pending = true;
        self.error = None;
        let mode = if unchanged {
            // Only the bars change: `FrameDiff` finds them.
            None
        } else if layout_changed && !finalized && !self.trying_text() {
            Some(RefreshMode::Full)
        } else if finalized && page.images {
            // Like a turn onto an image page: dark mode follows `dark_pictures`.
            Some(RefreshMode::Clean)
        } else if layout_changed {
            // Trying text settings, and the layout after: calm, no flash.
            Some(RefreshMode::Ui)
        } else if self.turn_pending {
            self.turned = true;
            // Each part of a PDF page is a turn, but only its first part can start a chapter.
            let chapter_start = page.part == 0 && self.toc.binary_search_by_key(&page.number, |c| c.page).is_ok();
            // Panels view: a step to another panel of the same page does not
            // flash (the page's first part keeps today's comic refresh, a
            // `Clean` full flash in light mode); the flash cadence counts
            // the step as any turn.
            let within_page = self.panels_on() && shown_page == Some(page.number);
            let mode = self.refresh.turn(page.images && !within_page, chapter_start, cx.dark, cx.now);
            // Only a plain turn: flashes stay as they are.
            if mode == RefreshMode::Page
                && self.settings.page_animation
                && self.store.has_page_animation()
                && let Some(dir) = self.turn_direction
            {
                cx.swipe(if self.is_rtl() { dir.invert() } else { dir });
            }
            Some(mode)
        } else {
            Some(RefreshMode::Ui)
        };
        self.turn_pending = false;
        match mode {
            Some(mode) => cx.refresh(self.screen, mode),
            None => cx.redraw(),
        }
        self.prefetch();
        if let Overlay::Menu(menu) = &mut self.overlay {
            // The slider runs over main pages.
            menu.progress.value = self.bars.hidden.main_index(page.number, self.pages) as f32;
            menu.progress.max = self.bars.hidden.main_total(self.pages).saturating_sub(1) as f32;
        }
        let shown_off = self.shown_offset();
        if layout_changed && let Overlay::Contents(contents) = &mut self.overlay {
            let numbering = page_numbering(
                &self.page_map,
                &self.bars.hidden,
                self.settings.page_numbers(),
                stable_pages(&self.bars, self.bars.stable_screen, self.settings.page_chars(), self.pdf.is_some()),
            );
            contents.refresh_labels(
                numbering,
                self.bars.text.as_deref(),
                shown_off,
                self.target,
                self.pages,
                self.bars.pages_stale,
            );
        }
        if layout_changed && let Some(position) = self.pending_position.take() {
            self.jump_position(None, position, cx);
        }
        if let Some(step) = queued {
            self.step(step, cx);
        }
        self.maybe_shaping_relayout();
    }
    /// A preview of tried text settings, in partial layout at the pinned
    /// anchor. It is no place to save or read ahead from: the full layout
    /// that follows closing the sheet is.
    fn show_preview(&mut self, page: Arc<Page>, cx: &mut EventCx) {
        self.layout.landed(false);
        self.bars.pages_stale = true;
        self.error = None;
        self.shown = Some(page);
        cx.refresh(self.screen, RefreshMode::Ui);
    }
    /// The Text sheet or Font list is open: text settings are being tried.
    pub(super) fn trying_text(&self) -> bool {
        matches!(self.overlay, Overlay::Text(_) | Overlay::Fonts(_))
    }
    /// Whether `draw` shows "Laying out…".
    pub(super) fn layout_notice(&self) -> bool {
        match self.layout {
            LayoutState::Finalizing { pending_step } => pending_step.is_some(),
            _ if self.trying_text() => self.layout.notice() == Notice::Shown,
            _ => self.layout.busy(),
        }
    }
    /// Sends the layout for the current settings at the anchor; the caller
    /// sets `layout`.
    pub(super) fn send_layout(&mut self, preview: bool) {
        // A new page top may fall on the other side of a generated page
        // boundary. Pin only the label, leaving progress and timing alone.
        if self.bars.label_anchor.is_none()
            && self.pdf.is_none()
            && self.page_map.is_empty()
            && let Some(page) = &self.shown
        {
            let offset = if page.number + 1 == self.pages {
                self.bars.text.as_ref().map(|t| t.length).or(page.offset)
            } else {
                page.offset
            };
            self.bars.label_anchor = Some((page.position.clone(), offset));
        }
        if !preview {
            self.language.pending_shaping_relayout = false;
        }
        self.worker.send(Command::Layout {
            generation: self.cache.generation,
            typography: self.settings.typography.clone(),
            page: self.settings.page_layout.clone(),
            position: self.anchor.clone(),
            pdf: self.pdf.clone(),
            preview,
            shaping: Some(self.effective_shaping()),
            language: Some(self.book_language()),
        });
        // Hit pages belong to a layout: re-run the query for the new one. A
        // search would end a preview with a full layout, so it waits for one.
        if !preview {
            self.search.refresh_after_layout(self.cache.generation, &self.worker);
        }
    }
    /// Closes the Text sheet or Font list onto the page on screen. After
    /// settings were tried, the book is laid out in full at once, silently.
    pub(super) fn close_text(&mut self) {
        self.overlay = Overlay::None;
        if !self.layout.trying() && self.layout.due().is_none() && !self.language.pending_shaping_relayout {
            return;
        }
        self.language.pending_shaping_relayout = false;
        // Previews of the old generation that land late are dropped, as is
        // a panel or image query still waiting on one.
        self.panel_pending = None;
        self.image_pending = None;
        self.cache.reset(self.cache.generation + 1);
        self.layout = LayoutState::Finalizing { pending_step: None };
        self.send_layout(false);
    }
    pub(super) fn prefetch(&mut self) {
        // Skipping turns land beyond the next page: keep what they render.
        self.cache.ahead = [self.neighbour(true), self.neighbour(false)];
        self.cache.retain_neighbours((self.target, self.target_part));
        // Forward first: it is the common direction.
        for (number, part) in [self.neighbour(true), self.neighbour(false)].into_iter().flatten() {
            if self.cache.request(number, part) {
                self.worker.send(Command::Page {
                    generation: self.cache.generation,
                    number,
                    part,
                    dark: self.dark,
                    prefetch: true,
                });
            }
        }
    }
    /// The page and part one turn forward or back from the target: the
    /// next part of a PDF page, else the next page (onto its last part going
    /// back), over hidden sections with `skip_hidden`. A page whose parts
    /// aren't known yet turns as a whole.
    pub(super) fn neighbour(&self, forward: bool) -> Option<(usize, usize)> {
        let (page, part) = (self.target, self.cache.resolve(self.target, self.target_part));
        let parts = self.cache.parts(page);
        if forward {
            match parts {
                Some(parts) if part + 1 < parts => Some((page, part + 1)),
                _ => self.turn_page(true).map(|p| (p, 0)),
            }
        } else if part > 0 && part != LAST_PART {
            Some((page, part - 1))
        } else {
            let last = if self.pdf.is_some() { LAST_PART } else { 0 };
            self.turn_page(false).map(|p| (p, last))
        }
    }
    /// The page a turn from the target's page lands on, if any.
    pub(super) fn turn_page(&self, forward: bool) -> Option<usize> {
        self.bars.hidden.turn(self.target, forward, self.pages, self.settings.skip_hidden)
    }
    /// Whether `p` is the page and part the reader wants on screen.
    pub(super) fn is_target(&self, p: &Page) -> bool {
        reader::shows(p, self.target, self.target_part)
    }
    /// The target goes back to the page on screen.
    fn target_shown(&mut self) {
        (self.target, self.target_part) = self.shown.as_ref().map_or((0, 0), |p| (p.number, p.part));
    }
    /// Asks for the target page unless it is cached or on its way.
    pub(super) fn request_target(&mut self) {
        if self.cache.request(self.target, self.target_part) {
            self.worker.send(Command::Page {
                generation: self.cache.generation,
                number: self.target,
                part: self.target_part,
                dark: self.dark,
                prefetch: false,
            });
        }
    }
}
