//! Highlights, notes and bookmarks: `open_highlights`, `draft`,
//! `save_highlight`, `note_selection`, `export_names`, `annotation_event`;
//! `bookmark_page`, `page_bookmarked`, `redraw_for_annotations`,
//! `toggle_bookmark`, `mark_rect`, `bookmark_corner`.
//!
//! Adjusting a saved highlight (`adjust` to `save_adjustment` or
//! `end_adjustment`): `adjusting` holds the record's id for the whole edit,
//! and `adjust_pending` is set while the jump to its start page is on its
//! way (touches wait; a failed or different page ends the edit). Its paint is
//! hidden on `verso-book` (`hide_annotation`, `Command::Hide`) until the
//! edit ends. Save replaces the record by id only when a handle moved; sleep,
//! close and relayout end the edit without saving.
use super::*;

impl Reader {
    pub(super) fn open_highlights(&mut self, ids: Option<Vec<usize>>, cx: &mut EventCx) {
        self.selection.clear();
        self.extension = None;
        let here = self.shown.as_ref().filter(|p| p.generation == self.cache.generation).map(|p| p.number);
        self.overlay = Overlay::Highlights(Box::new(annotations::View::new(
            cx.theme,
            self.screen,
            &self.annotations,
            self.notes_numbering(),
            ids,
            here,
            &self.store.settings().keyboard_layouts,
            self.store.color_mode() == crate::gfx::ColorMode::Color32,
            cx.l10n,
        )));
        cx.redraw();
    }
    /// Hides one highlight from painted pages (while adjusting its range) or
    /// clears the hide when `id` is None. Takes a fresh revision, sets
    /// `painted`, sends `Command::Hide` and evicts every cached page holding
    /// a highlight: one kept under the old revision would ignore taps on its
    /// highlights (`paints_current`). When `repaint` is true, requests the
    /// shown page again if it was evicted, and prefetches. While a check runs
    /// the revision is left alone (taking one would make its reply look
    /// stale): its `Reply::Resolved` renders every highlighted page again.
    pub(super) fn hide_annotation(&mut self, id: Option<String>, repaint: bool) {
        if self.annotations.hidden == id {
            return;
        }
        self.annotations.hidden = id.clone();
        if self.annotations.resolving {
            self.worker.send(Command::Hide { id, revision: None });
            return;
        }
        self.annotations.revision += 1;
        let revision = self.annotations.revision;
        self.annotations.painted = revision;
        self.worker.send(Command::Hide { id, revision: Some(revision) });
        let stale =
            |p: &Page| p.annotation_revision != revision && (!p.annotations.is_empty() || !p.painted.is_empty());
        self.cache.evict(stale);
        if repaint {
            let shown = self.shown.as_ref().is_some_and(|p| {
                p.generation == self.cache.generation && self.is_target(p) && p.dark == self.dark && !stale(p)
            });
            if !shown && self.cache.get(self.target, self.target_part).is_none() {
                self.annotations.paint_pending = true;
                self.request_target();
            }
            self.prefetch();
        }
    }
    /// Starts adjusting highlight `index`: hides it, then jumps to where it
    /// starts (or seeds the selection at once when that page is shown). The
    /// hide goes first, so the page the jump renders already lacks the
    /// shading. No jump when the resolved page is shown, so no way back is
    /// recorded for it.
    pub(super) fn adjust(&mut self, index: usize, cx: &mut EventCx) {
        if self.layout.busy() || self.annotations.checking() {
            return;
        }
        let Some(record) = self.annotations.collection.records.get(index).cloned() else { return };
        let Some(page) = self.annotations.pages_of(index) else { return };
        self.overlay = Overlay::None;
        self.adjusting = Some(record.id.clone());
        self.adjust_pending = true;
        let shown_page = self
            .shown
            .as_ref()
            .filter(|p| p.generation == self.cache.generation && p.dark == self.dark && self.is_target(p))
            .map(|p| p.number);
        // Without a jump, nothing else renders the shown page without the
        // shading; with one, the jump's page does.
        self.hide_annotation(Some(record.id), shown_page == Some(page));
        self.selection.clear();
        self.extension = None;
        if shown_page == Some(page) {
            // The no-jump path asks for the rectangles here; the jump path's
            // `display` asks once the page arrives, so each entry costs one
            // engine lookup.
            self.seed_adjustment(cx.theme, true);
        } else {
            self.jump_away(None, record.range.start.clone(), cx);
        }
    }
    /// Seeds the selection with the adjusted highlight's range once its page
    /// is displayed, and asks for its rectangles like Extend does.
    /// `ask` only on the no-jump path: `display` covers the jump's page.
    pub(super) fn seed_adjustment(&mut self, t: &Theme, ask: bool) {
        let Some(id) = self.adjusting.clone() else { return };
        let Some(index) = self.annotations.adjust_index(&id) else {
            self.end_adjustment(true);
            return;
        };
        let Some(record) = self.annotations.collection.records.get(index).cloned() else {
            self.end_adjustment(true);
            return;
        };
        let Some(page) = self
            .shown
            .as_ref()
            .filter(|p| p.generation == self.cache.generation && p.dark == self.dark && self.is_target(p))
            .map(|p| p.number)
        else {
            return;
        };
        self.adjust_pending = false;
        self.selection.seed(record.range, record.quotation, page);
        self.selection.extending = true;
        self.extension = Some(annotations::ExtendBar::new(t, self.screen, self.store.l10n(), true));
        if ask && let Some(context) = self.selection_context() {
            self.selection.page(context, &self.worker);
        }
    }
    /// Saves the adjusted range: keeps the note, style and colour, clears the
    /// hide, and ends the edit. False while a save is in flight (the edit
    /// stays open, as the note editor does).
    pub(super) fn save_adjustment(&mut self, cx: &mut EventCx) -> bool {
        let selection = self.selection.selected.clone();
        let Some(s) = selection else { return false };
        let Some(id) = self.adjusting.clone() else { return false };
        let Some(index) = self.annotations.adjust_index(&id) else {
            cx.toast(cx.l10n.t("notes-highlight-missing"), None);
            self.end_adjustment(true);
            return true;
        };
        if !self.selection.edited {
            // Untouched since the seed: what it produced, in whatever form
            // crengine rewrote it into. Nothing to write (or check), even
            // while a save is in flight.
            self.end_adjustment(true);
            return true;
        }
        let chapter = reader::chapter_title(&self.toc, s.start_page).unwrap_or_default().into_owned();
        match self.annotations.set_range(
            index,
            s.range.clone(),
            s.text.clone(),
            chapter,
            self.cache.generation,
            &self.worker,
        ) {
            // An unchanged range starts no check, so the shown page is asked
            // for again here; a saved one's check renders it.
            Ok(_) => {
                self.end_adjustment(true);
                true
            }
            Err(message) => {
                cx.toast(message, None);
                false
            }
        }
    }
    /// Ends the edit without saving (or clears the hide after a save): drops
    /// the selection and bar, and shows the highlight's paint again. Without
    /// `repaint` (close, quit, relayout) the shown page isn't asked for again:
    /// nothing would show it, or the new layout renders it anyway.
    pub(super) fn end_adjustment(&mut self, repaint: bool) {
        let was_adjusting = self.adjusting.take().is_some();
        self.adjust_pending = false;
        if was_adjusting {
            self.selection.clear();
            self.extension = None;
            self.hide_annotation(None, repaint);
        }
    }
    /// A new record for the current selection (not yet added or saved).
    pub(super) fn draft(&self, mark: crate::annotations::Mark) -> Option<crate::annotations::Annotation> {
        let s = self.selection.selected.clone()?;
        let service = self.annotations.service.as_ref()?;
        let created = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos().to_string();
        let id = crate::annotations::digest(
            format!("{}:{}:{}", service.book.annotation_id, created, s.range.start.0).as_bytes(),
        );
        Some(crate::annotations::Annotation {
            version: 1,
            kind: crate::annotations::Kind::Highlight,
            style: mark.style,
            color: mark.color,
            id,
            book: service.book.annotation_id.clone(),
            fingerprint: service.book.fingerprint.clone(),
            range: s.range,
            quotation: s.text,
            created: crate::annotations::created_now(),
            chapter: reader::chapter_title(&self.toc, s.start_page).unwrap_or_default().into_owned(),
            note: None,
            provenance: None,
        })
    }
    /// Saves the selection as a highlight with the remembered style and
    /// colour, or with `picked` in the style picker, which is remembered.
    pub(super) fn save_highlight(&mut self, picked: Option<crate::annotations::Mark>, cx: &mut EventCx) {
        if !self.annotations.can_save() || self.selection.busy() {
            cx.toast(annotations::not_ready(cx.l10n), None);
            return;
        }
        let Some(a) = self.draft(picked.unwrap_or(self.store.settings().highlight)) else { return };
        let new_offset = self.selection.selected.as_ref().and_then(|s| s.offset);
        let new_start = a.range.start.0.clone();
        if let Err(message) = self.annotations.add(a) {
            cx.toast(message, None);
            return;
        }
        // Keep the selection's offset as a fallback while the text map is pending.
        if let Some(offset) = new_offset {
            self.annotations.offsets.insert(new_start, offset);
        }
        if let Some(mark) = picked
            && let Err(e) = self.store.update_settings(|s| s.highlight = mark)
        {
            log::error!("saving the highlight style: {e:#}");
            cx.toast(cx.l10n.t("reader-highlight-style-error"), None);
        }
        self.annotations.resolve(self.cache.generation, &self.worker);
        self.selection.clear();
        self.extension = None;
        self.overlay = Overlay::None;
        cx.redraw();
    }
    /// Opens the note editor for the selection; saving the note saves the
    /// highlight with it. The selection is cleared: Cancel returns to reading.
    pub(super) fn note_selection(&mut self, cx: &mut EventCx) {
        if !self.annotations.ready || self.selection.busy() {
            cx.toast(annotations::not_ready(cx.l10n), None);
            return;
        }
        let Some(a) = self.draft(self.store.settings().highlight) else { return };
        // Seed the new entry's label offset now: opening the editor clears
        // the selection it came from.
        if let Some(offset) = self.selection.selected.as_ref().and_then(|s| s.offset) {
            self.annotations.offsets.insert(a.range.start.0.clone(), offset);
        }
        self.open_highlights(None, cx);
        if let Overlay::Highlights(view) = &mut self.overlay {
            view.edit_note(annotations::NoteTarget::New(Box::new(a)), &self.annotations, cx.theme);
        }
    }
    /// Book title and author for an export: library metadata, then the
    /// opened document's, then the file name.
    fn export_names(&self) -> (String, String) {
        let book = self.annotations.service.as_ref().map(|w| &w.book);
        let pick = |a: Option<&String>, b: &String| a.filter(|s| !s.trim().is_empty()).unwrap_or(b).clone();
        let mut title = pick(book.map(|b| &b.metadata.title), &self.metadata.title);
        if title.trim().is_empty() {
            title = book.and_then(|b| b.path.file_stem()).map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        }
        (title, pick(book.map(|b| &b.metadata.authors), &self.metadata.authors))
    }
    pub(super) fn annotation_event(&mut self, event: annotations::Event, cx: &mut EventCx) {
        use annotations::Event;
        match event {
            Event::Close => {
                self.annotations.cancel_import();
                self.overlay = Overlay::None;
            }
            Event::Jump(i) => {
                if let Some(a) = self.annotations.collection.records.get(i) {
                    let p = a.range.start.clone();
                    self.overlay = Overlay::None;
                    self.jump_away(None, p, cx);
                }
            }
            Event::Adjust(i) => self.adjust(i, cx),
            Event::Remove(i) => {
                if self.annotations.remove(i, self.cache.generation, &self.worker) {
                    // A removed bookmark's mark goes when the list closes,
                    // which draws the page again.
                    if let Overlay::Highlights(view) = &mut self.overlay {
                        let numbering =
                            notes_numbering_for(&self.page_map, &self.bars, &self.settings, self.pdf.is_some());
                        view.after_remove(&self.annotations, numbering, cx.theme);
                    }
                }
            }
            Event::Preview(path) => self.annotations.start_import(path),
            Event::Confirm => {
                self.annotations.confirm(self.cache.generation, &self.worker);
                self.open_highlights(None, cx);
            }
            Event::CancelImport => {
                self.annotations.cancel_import();
                self.annotations.resolve(self.cache.generation, &self.worker);
            }
            Event::Retry => self.annotations.save(),
            Event::SaveNote(target, text) => {
                let note = crate::annotations::clean_note(&text);
                // A note that can't be saved yet stays in the open editor.
                let result = match target {
                    annotations::NoteTarget::New(mut a) => {
                        a.note = note;
                        self.annotations.add(*a).map(|()| {
                            self.annotations.resolve(self.cache.generation, &self.worker);
                            self.overlay = Overlay::None;
                        })
                    }
                    annotations::NoteTarget::Existing(i) => self.annotations.set_note(i, note).map(|_| {
                        if let Overlay::Highlights(view) = &mut self.overlay {
                            let numbering =
                                notes_numbering_for(&self.page_map, &self.bars, &self.settings, self.pdf.is_some());
                            view.refresh_keep(&self.annotations, numbering);
                            view.close_note(cx.theme);
                        }
                    }),
                };
                if let Err(message) = result {
                    cx.toast(message, None);
                }
            }
            Event::DeleteNote(i) => match self.annotations.set_note(i, None) {
                Ok(_) => {
                    if let Overlay::Highlights(view) = &mut self.overlay {
                        let numbering =
                            notes_numbering_for(&self.page_map, &self.bars, &self.settings, self.pdf.is_some());
                        view.refresh_keep(&self.annotations, numbering);
                        view.detail(i);
                    }
                }
                Err(message) => cx.toast(message, None),
            },
            Event::Style(i, style, color) => {
                let before = self.annotations.collection.records.get(i).map(|a| (a.style, a.color));
                match self.annotations.set_style(i, style, color, self.cache.generation, &self.worker) {
                    Ok(false) => {}
                    Ok(true) => {
                        // Remembered for the next Highlight: what was picked,
                        // keeping the other half of the choice.
                        let (old_style, old_color) = before.unwrap_or_default();
                        let saved = self.store.update_settings(|s| {
                            if style != old_style {
                                s.highlight.style = style;
                            }
                            if color != old_color {
                                s.highlight.color = color;
                            }
                        });
                        if let Err(e) = saved {
                            log::error!("saving the highlight style: {e:#}");
                            cx.toast(cx.l10n.t("reader-highlight-style-error"), None);
                        }
                        if let Overlay::Highlights(view) = &mut self.overlay {
                            let numbering =
                                notes_numbering_for(&self.page_map, &self.bars, &self.settings, self.pdf.is_some());
                            view.refresh_keep(&self.annotations, numbering);
                        }
                    }
                    Err(message) => cx.toast(message, None),
                }
            }
            Event::Export => {
                let (title, author) = self.export_names();
                self.annotations.export(title, author, self.pages, &self.page_map);
            }
        }
        cx.redraw();
    }
    /// The displayed page, when its bookmark can be toggled: laid out in the
    /// current layout.
    fn bookmark_page(&self) -> Option<usize> {
        let laid_out = !self.layout.busy();
        self.shown.as_ref().filter(|p| laid_out && p.generation == self.cache.generation).map(|p| p.number)
    }
    /// The displayed page shows the bookmark mark.
    pub(super) fn page_bookmarked(&self) -> bool {
        self.shown.as_ref().is_some_and(|p| self.annotations.bookmarked(p.number))
    }
    /// After annotation state changed: plain reading shows it only as the
    /// page's ribbon (highlights come with the page rendered again), so a
    /// frame is needed only for that or for an open overlay.
    pub(super) fn redraw_for_annotations(&self, bookmarked: bool, cx: &mut EventCx) {
        if !matches!(self.overlay, Overlay::None) || self.page_bookmarked() != bookmarked {
            cx.redraw();
        }
    }
    /// Toggles the bookmark on the displayed page (the corner tap, the menu's
    /// ribbon or a confirmed removal). Bookmarks with a note are removed only
    /// after asking; `from_menu` returns there after the question.
    pub(super) fn toggle_bookmark(&mut self, confirmed: bool, from_menu: bool, cx: &mut EventCx) {
        let Some(page) = self.bookmark_page() else {
            cx.toast(annotations::not_ready(cx.l10n), None);
            return;
        };
        match self.annotations.toggle_bookmark(self.cache.generation, page, confirmed, &self.worker) {
            Err(message) => cx.toast(message, None),
            // Added when the page's opening words arrive (`Reply::Opening`).
            Ok(annotations::Toggle::Requested | annotations::Toggle::Removed) => {}
            Ok(annotations::Toggle::Confirm) => {
                let several = self.annotations.bookmarks_on(page).len() > 1;
                let message =
                    cx.l10n.t(if several { "bookmark-remove-several-message" } else { "bookmark-remove-one-message" });
                self.overlay = Overlay::RemoveBookmark(Box::new(ConfirmDelete::with_action(
                    cx.theme,
                    self.screen,
                    from_menu,
                    cx.l10n.t("bookmark-remove-title").into_owned(),
                    message.into_owned(),
                    cx.l10n.t("bookmark-remove-action").into_owned(),
                    Icon::Trash,
                    cx.l10n,
                )));
            }
        }
        cx.redraw();
    }
    /// Page geometry for the open book: fixed-page geometry for PDFs and
    /// comics (ignoring reflowable text margins), reflowable geometry otherwise.
    pub(super) fn page_geometry(&self, dpi: f32) -> crate::page_layout::PageGeometry {
        if self.pdf.is_some() {
            self.settings.page_layout.fixed_geometry(self.screen.w, self.screen.h, dpi)
        } else {
            self.settings.page_layout.geometry(self.screen.w, self.screen.h, dpi)
        }
    }
    /// Where the bookmark mark hangs, for the current margins.
    #[cfg(test)]
    pub(super) fn mark_rect(&self, t: &Theme) -> Rect {
        self.mark_in(t, &self.page_geometry(t.dpi))
    }
    /// Where the bookmark mark hangs in `geometry`.
    pub(super) fn mark_in(&self, t: &Theme, geometry: &crate::page_layout::PageGeometry) -> Rect {
        reader::bookmark_mark(self.screen, geometry.side, |mm| t.mm(mm))
    }
    /// The bookmark corner's side in pixels, when the corner tap is on.
    pub(super) fn bookmark_corner(&self, t: &Theme) -> Option<i32> {
        self.settings.bookmark_corner.then(|| t.mm(reader::BOOKMARK_CORNER_MM))
    }
}
