//! The menu and the sheets that change how the book reads: `menu`, `kind`,
//! `text`, `page_view`, `saved_pdf_view`, `pdf_changed`, `leave_layout`,
//! `apply_layout`; saving and applying text settings: `save_text_settings`,
//! `changed`, `text_changed`, `contrast_changed`, `apply_contrast`,
//! `send_contrast`, `draw_pages_again`, `contrast`, `hinting`, `relayout`,
//! `flush_text_settings`, `sync_settings`.
use super::*;

impl Reader {
    /// Generated pages for this book: its text length at the configured
    /// characters per page. Screen pages with a publisher page list, a PDF,
    /// a book with no text, or a picture book averaging under 100 characters
    /// per screen page when the text map arrived; waiting while outstanding.
    pub(super) fn stable_pages(&self) -> crate::document::GeneratedPages {
        if !self.page_map.is_empty() {
            return crate::document::GeneratedPages::Screen;
        }
        stable_pages(&self.bars, self.settings.page_chars(), self.pdf.is_some())
    }
    /// Offset for generated labels, pinned across relayouts until navigation.
    pub(super) fn shown_offset(&self) -> Option<u64> {
        let page = self.shown.as_deref()?;
        self.bars
            .anchor_offset()
            .or(page.offset)
            .or_else(|| self.bars.text.as_deref().and_then(|t| t.opened.get(&page.position.0).copied()))
    }
    /// This open's picture-book decision from the just-arrived text map and
    /// the page count then standing. A relayout before the map with no pages
    /// yet leaves it unset for the next arrival.
    pub(super) fn latch_stable_screen(&mut self) {
        if self.bars.stable_screen.is_some() || self.pdf.is_some() {
            return;
        }
        let Some(text) = self.bars.text.as_deref() else { return };
        if self.pages == 0 {
            return;
        }
        let pages = self.pages as u64 * u64::from(self.columns);
        self.bars.stable_screen = Some(text.length == 0 || text.length / pages < 100);
    }
    /// Page numbers as the reader shows them: main pages when notes are
    /// left out of progress.
    pub(super) fn page_numbering(&self) -> PageNumbering<'_> {
        page_numbering(&self.page_map, &self.bars.hidden, self.settings.page_numbers(), self.stable_pages())
    }
    /// Page numbers for highlights and notes, which keep raw numbers.
    pub(super) fn notes_numbering(&self) -> PageNumbering<'_> {
        notes_numbering(&self.page_map, self.settings.page_numbers(), self.stable_pages())
    }
    pub(super) fn open_contents(&mut self, theme: &Theme) {
        let hide_notes =
            self.bars.text.as_ref().is_some_and(|t| t.has_non_linear_flows).then(|| self.effective_hide_notes());
        // PDFs have no text offsets to leave an entry out by.
        let left_out = self.pdf.is_none().then(|| {
            let hidden: std::collections::HashSet<(&str, usize)> =
                self.hidden_sections.iter().map(|s| (s.position.as_str(), s.level)).collect();
            self.toc.iter().map(|e| hidden.contains(&(e.position.0.as_str(), e.level))).collect()
        });
        let mut contents = Contents::new(
            theme,
            self.screen,
            Arc::clone(&self.toc),
            self.page_numbering(),
            self.bars.text.as_deref(),
            self.shown_offset(),
            self.target,
            self.pages,
            self.bars.pages_stale,
            hide_notes,
            left_out,
            self.store.l10n(),
        );
        contents.set_pending(self.contents_pending);
        self.overlay = Overlay::Contents(Box::new(contents));
    }
    pub(super) fn menu(&mut self, cx: &EventCx) {
        self.overlay = Overlay::Menu(Box::new(ReaderMenu::new(
            cx.theme,
            self.screen,
            &self.metadata.title,
            self.bars.hidden.main_index(self.target, self.pages),
            self.bars.hidden.main_total(self.pages),
            self.kind(),
            self.is_rtl(),
        )));
    }
    pub(super) fn sync_overlay_rtl(&mut self) {
        let rtl = self.is_rtl();
        let book_rtl = self.book_rtl();
        match &mut self.overlay {
            Overlay::Menu(menu) => menu.set_rtl(rtl),
            Overlay::Layout(view) => {
                view.set_rtl(rtl);
                view.set_book_rtl(book_rtl);
            }
            _ => {}
        }
    }
    /// A book of text, a PDF or a comic (a PDF opened from a comic file).
    pub(super) fn kind(&self) -> BookKind {
        let comic = || {
            self.book_path.as_deref().and_then(crate::library::format::BookFormat::from_path)
                == Some(crate::library::format::BookFormat::Comic)
        };
        match &self.pdf {
            None => BookKind::Text,
            Some(_) if comic() => BookKind::Comic,
            Some(_) => BookKind::Pdf,
        }
    }
    pub(super) fn text(&mut self, t: &Theme) {
        self.overlay =
            Overlay::Text(Box::new(TextSheet::new(t, self.screen, &self.settings.typography, self.store.l10n())));
    }
    /// Whether Panels view is on: saved on and the book a comic (`panels`
    /// on a PDF acts as off, as on `verso-book`).
    pub(super) fn panels_on(&self) -> bool {
        self.kind() == BookKind::Comic && self.pdf.as_ref().is_some_and(|v| v.panels)
    }
    /// Whether pages show as Grid quarters: Grid view with Panels off.
    pub(super) fn grid_on(&self) -> bool {
        !self.panels_on() && self.pdf.as_ref().is_some_and(|v| v.view == pdf::View::Grid)
    }
    /// A PDF's Page view sheet, in place of the text sheet. A comic's sheet
    /// also offers Panels and the Right to left switch (on from ComicInfo
    /// unless the saved view overrides it).
    pub(super) fn page_view(&mut self, t: &Theme) {
        let view = self.pdf.clone().unwrap_or_default();
        let comic = self.kind() == BookKind::Comic;
        let comic_rtl =
            comic && matches!(view.direction.or(self.comic_progression), Some(crate::library::PageProgression::Rtl));
        self.overlay =
            Overlay::PageView(Box::new(PageViewSheet::new(t, self.screen, &view, comic, comic_rtl, self.store.l10n())));
    }
    /// The view saved for this book, which it opens in.
    pub fn saved_pdf_view(&mut self, view: Option<PdfView>) {
        self.saved_pdf = view;
    }
    /// The Page view sheet changed the PDF's view, crop or contrast: saved,
    /// and the PDF laid out again at the same page, redrawn with `Full`. A
    /// contrast-only change keeps the layout: the page is drawn again, also
    /// with `Full` (`display`). While a layout is due or under way, it lays
    /// out again too: that layout's `Opened` would bring back the view it
    /// was sent with, contrast and all.
    pub(super) fn pdf_changed(&mut self, view: PdfView) {
        let contrast_only =
            self.pdf.as_ref().is_some_and(|old| *old == PdfView { contrast: old.contrast, ..view.clone() });
        // Switching Panels, Grid or direction re-anchors to the page's
        // first part: a Width part 2 must not land on panel 2 or the third
        // quarter. (A page drawn in the other mode that lands after this is
        // caught in `display`.)
        let grid = |v: &PdfView| v.view == pdf::View::Grid;
        if self
            .pdf
            .as_ref()
            .is_some_and(|old| old.panels != view.panels || old.direction != view.direction || grid(old) != grid(&view))
        {
            self.anchor = pdf::position(self.target, 0);
        }
        if view.view != pdf::View::Grid {
            self.grid_return = None;
        }
        self.saved_pdf = Some(view.clone());
        self.persistence.save_pdf_view(view.clone());
        self.pdf = Some(view);
        if contrast_only && !self.layout.busy() {
            self.send_contrast();
        } else {
            self.relayout();
        }
    }
    /// Closes the Page layout screen, if open, and applies what it changed:
    /// one re-layout when margins or bars moved the text, otherwise only a
    /// save and a redraw.
    pub(super) fn leave_layout(&mut self) -> bool {
        if !matches!(self.overlay, Overlay::Layout(_)) {
            return false;
        }
        let Overlay::Layout(view) = std::mem::replace(&mut self.overlay, Overlay::None) else { unreachable!() };
        self.apply_layout(view.layout);
        true
    }
    fn apply_layout(&mut self, layout: PageLayout) {
        if layout == self.settings.page_layout {
            return;
        }
        let moves = if self.pdf.is_some() {
            layout.moves_fixed(&self.settings.page_layout)
        } else {
            layout.moves_text(&self.settings.page_layout, self.screen.w, self.screen.h, self.font_px(), self.book_rtl())
        };
        self.settings.page_layout = layout;
        if moves {
            self.changed();
        } else {
            self.save_text_settings();
        }
    }
    /// Text settings and the page layout are saved together; a failure stays
    /// pending, shows a message and is retried on the next change, sleep and exit.
    fn save_text_settings(&mut self) {
        self.settings_save_pending = true;
        let _ = self.flush_text_settings();
    }
    pub(super) fn changed(&mut self) {
        self.relayout();
        self.save_text_settings();
    }
    /// The text sheet changed the text settings from `before`.
    pub(super) fn text_changed(&mut self, before: &Typography) {
        let rest = Typography { contrast: before.contrast, ..self.settings.typography.clone() };
        if rest == *before {
            self.contrast_changed();
        } else {
            self.relayout();
        }
        self.settings_save_pending = true;
        self.settings_save_at = Some(Instant::now() + TEXT_SAVE_DELAY);
    }
    /// Contrast only changes how pages draw: the page on screen is drawn
    /// again in the same layout, and its neighbours once it shows.
    fn contrast_changed(&mut self) {
        self.apply_contrast();
    }
    fn apply_contrast(&mut self) {
        // A PDF keeps its own contrast, in its view (`pdf_changed`).
        if self.pdf.is_some() {
            return;
        }
        self.send_contrast();
    }
    /// Pages are drawn at `contrast()` from now on, the one shown again.
    fn send_contrast(&mut self) {
        self.worker.send(Command::Contrast(self.contrast()));
        self.draw_pages_again();
    }
    fn draw_pages_again(&mut self) {
        // Every page cached or on its way has the old contrast or hinting.
        self.cache.reset(self.cache.generation);
        // A page asked for now would end the preview with a full layout: the
        // page is previewed again instead.
        if self.layout.trying() {
            self.relayout();
            return;
        }
        // A layout under way draws its first page again when it arrives.
        if !self.layout.busy() && self.pages > 0 {
            self.request_target();
        }
    }
    /// The hinting pages are drawn in: a PDF has none to choose.
    pub(super) fn hinting(&self) -> crate::document::FontHinting {
        if self.pdf.is_some() { Default::default() } else { self.settings.font_hinting }
    }
    /// The contrast pages are drawn with: the PDF view's, or the text settings'.
    pub(super) fn contrast(&self) -> i32 {
        match &self.pdf {
            Some(view) => view.contrast,
            None => Typography::CONTRAST.clamp(self.settings.typography.contrast),
        }
    }
    /// Lays the book out again (debounced) for new text settings.
    pub(super) fn relayout(&mut self) {
        self.offer_answer(offer::Answer::Stay, None);
        let dropped = self.offer.abandon();
        self.offer_dropped(dropped);
        self.pending_turn = false;
        if self.jump != 0 {
            self.pending_position = self.jump_destination.take();
            self.jump = 0;
        }
        self.extension = None;
        self.selection.clear();
        self.end_adjustment(false);
        self.highlight = None;
        self.highlight_pending = None;
        self.highlight_found = None;
        // A panel or image query from the old layout gets no reply (the
        // book thread drops it by generation): clear it here so `busy()`
        // doesn't wait on it forever.
        self.panel_pending = None;
        self.image_pending = None;
        // A short debounce makes several quick taps one layout.
        self.annotations.invalidate_import(&self.store.l10n().t("notes-import-text-changed"));
        self.cache.reset(self.cache.generation + 1);
        self.layout.debounce(Instant::now() + Duration::from_millis(180));
    }
    pub(super) fn flush_text_settings(&mut self) -> anyhow::Result<()> {
        self.settings_save_at = None;
        if !self.settings_save_pending {
            return Ok(());
        }
        // Other screens or background writers may have saved while this reader was retained.
        self.store
            .update_settings(|settings| {
                if self.pdf.is_some() {
                    settings.fixed_layout = Some(self.settings.page_layout.clone());
                } else {
                    settings.typography = self.settings.typography.clone();
                    settings.page_layout = self.settings.page_layout.clone();
                }
            })
            .map_err(|e| {
                log::error!("saving typography: {e:#}");
                anyhow::anyhow!("{}: {e:#}", self.store.l10n().t("reader-save-text-error"))
            })?;
        self.settings_save_pending = false;
        // Includes any other screen's saves read above.
        let saved = self.store.settings();
        self.sync_settings(&saved);
        Ok(())
    }
    /// Takes settings saved by another screen over an open book, including
    /// `page_layout` and `typography` (unless this reader's own text/layout
    /// edits are still waiting to be saved).
    pub(super) fn sync_settings(&mut self, saved: &Settings) {
        self.settings_seen = self.store.settings_saves();
        self.settings.tap_zones = saved.tap_zones;
        self.settings.bookmark_corner = saved.bookmark_corner;
        self.settings.reading_mark = saved.reading_mark;
        self.settings.rtl_page_turns = saved.rtl_page_turns;
        self.sync_overlay_rtl();
        let page_numbers_changed = self.settings.page_numbers() != saved.page_numbers();
        self.settings.page_numbers = saved.page_numbers;
        let page_chars_changed = self.settings.page_chars() != saved.page_chars();
        self.settings.page_chars = saved.page_chars;
        if page_numbers_changed || page_chars_changed {
            let shown_off = self.shown_offset();
            match &mut self.overlay {
                Overlay::Contents(contents) => {
                    let numbering = page_numbering_for(&self.page_map, &self.bars, &self.settings, self.pdf.is_some());
                    contents.refresh_labels(
                        numbering,
                        self.bars.text.as_deref(),
                        shown_off,
                        self.target,
                        self.pages,
                        self.bars.pages_stale,
                    );
                }
                Overlay::Highlights(view) => {
                    let numbering = notes_numbering_for(&self.page_map, &self.bars, &self.settings, self.pdf.is_some());
                    view.refresh_keep(&self.annotations, numbering);
                }
                _ => {}
            }
        }
        self.settings.developer = saved.developer;
        self.settings.page_animation = saved.page_animation;
        if saved.progress_sync != self.settings.progress_sync {
            self.sync_config_changed(&saved.progress_sync);
        }
        // The reader never edits hinting, so a pending text save doesn't hold
        // it back. Sent before any layout or contrast below, so the page they
        // ask for is drawn once, in the new mode.
        let mut hinting_redraw = saved.font_hinting != self.settings.font_hinting && self.pdf.is_none();
        self.settings.font_hinting = saved.font_hinting;
        if hinting_redraw {
            self.worker.send(Command::Hinting(self.settings.font_hinting));
        }
        if !self.settings_save_pending {
            let mut needs_relayout = false;
            let mut contrast_only = false;
            let page = self.book_path.as_deref().map_or(&saved.page_layout, |path| saved.layout_for(path));
            if page != &self.settings.page_layout {
                needs_relayout |= if self.pdf.is_some() {
                    page.moves_fixed(&self.settings.page_layout)
                } else {
                    // The decision at the saved font size: that is the
                    // layout about to be applied, tracking any size change
                    // saved with it (which relayouts below regardless).
                    page.moves_text(
                        &self.settings.page_layout,
                        self.screen.w,
                        self.screen.h,
                        saved.typography.font_px(self.dpi as f32),
                        self.book_rtl(),
                    )
                };
                self.settings.page_layout = page.clone();
            }
            if saved.typography != self.settings.typography {
                let rest = Typography { contrast: self.settings.typography.contrast, ..saved.typography.clone() };
                let only_contrast = rest == self.settings.typography;
                self.settings.typography = saved.typography.clone();
                if self.pdf.is_none() {
                    if only_contrast {
                        contrast_only = true;
                    } else {
                        needs_relayout = true;
                    }
                }
            }
            if saved.text_shaping != self.settings.text_shaping {
                let before = self.effective_shaping();
                self.settings.text_shaping = saved.text_shaping;
                if self.pdf.is_none() && self.effective_shaping() != before {
                    needs_relayout = true;
                }
            }
            if needs_relayout {
                self.relayout();
            } else if contrast_only {
                self.apply_contrast();
                hinting_redraw = false;
            }
        }
        if hinting_redraw {
            self.draw_pages_again();
        }
        if self.settings.page_flash != saved.page_flash {
            self.settings.page_flash = saved.page_flash;
            self.refresh.set_every(saved.page_flash);
        }
        if (self.settings.dark_page_flash, self.settings.dark_chapter_flash)
            != (saved.dark_page_flash, saved.dark_chapter_flash)
        {
            self.settings.dark_page_flash = saved.dark_page_flash;
            self.settings.dark_chapter_flash = saved.dark_chapter_flash;
            self.refresh.set_dark(saved.dark_page_flash, saved.dark_chapter_flash);
        }
        if self.settings.skip_hidden != saved.skip_hidden {
            self.settings.skip_hidden = saved.skip_hidden;
            // The next turns land elsewhere: render those pages ahead.
            self.prefetch_settled();
        }
        if saved.hide_notes != self.settings.hide_notes {
            self.settings.hide_notes = saved.hide_notes;
            if self.hide_notes.is_none() {
                self.rebuild_hidden();
                if self.bars.text.as_ref().is_some_and(|t| !t.marked_hidden.is_empty()) {
                    self.save_pending = true;
                }
                let on = self.effective_hide_notes();
                if let Overlay::Contents(contents) = &mut self.overlay {
                    contents.set_hide_notes(on);
                }
            }
        }
    }
}

/// Generated pages from the bars' text map once this open's picture-book
/// decision is latched (`stable_screen`): generated pages unless the book
/// has no text or averages under 100 characters per screen page, waiting
/// while the map or its decision is outstanding, and screen pages for a PDF.
pub(super) fn stable_pages(bars: &BarState, chars: u32, pdf: bool) -> crate::document::GeneratedPages {
    use crate::document::{GeneratedPages, StablePages};
    if pdf {
        return GeneratedPages::Screen;
    }
    let Some(text) = bars.text.as_deref() else { return GeneratedPages::Waiting };
    match bars.stable_screen {
        None => GeneratedPages::Waiting,
        Some(true) => GeneratedPages::Screen,
        Some(false) => GeneratedPages::Generated(StablePages { length: text.length, chars }),
    }
}
/// Page numbers from the fields they read, so a site holding `overlay`
/// mutably can still build them.
pub(super) fn page_numbering<'a>(
    map: &'a PageMap,
    hidden: &'a Hidden,
    mode: crate::page_layout::PageNumbers,
    stable: crate::document::GeneratedPages,
) -> PageNumbering<'a> {
    PageNumbering { map, mode, hidden, stable }
}
pub(super) fn notes_numbering<'a>(
    map: &'a PageMap,
    mode: crate::page_layout::PageNumbers,
    stable: crate::document::GeneratedPages,
) -> PageNumbering<'a> {
    PageNumbering { map, mode, hidden: Hidden::none(), stable }
}
/// Page numbers from disjoint fields, for a site holding overlay
/// mutably: hidden pages counted, generated pages from stable_pages.
pub(super) fn page_numbering_for<'a>(
    map: &'a PageMap,
    bars: &'a BarState,
    settings: &Settings,
    pdf: bool,
) -> PageNumbering<'a> {
    page_numbering(map, &bars.hidden, settings.page_numbers(), stable_pages(bars, settings.page_chars(), pdf))
}
/// Notes numbers from disjoint fields: raw numbers, with highlights and
/// notes left out of hidden counting.
pub(super) fn notes_numbering_for<'a>(
    map: &'a PageMap,
    bars: &'a BarState,
    settings: &Settings,
    pdf: bool,
) -> PageNumbering<'a> {
    PageNumbering { hidden: Hidden::none(), ..page_numbering_for(map, bars, settings, pdf) }
}
