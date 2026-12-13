//! The Notes overlay: building it, its rows and moving between its modes.

use super::*;

/// A bookmark's opening words for its row and details, or what stands in
/// for them on a page without text.
pub(super) fn bookmark_label(opening: &str, l10n: L10n) -> String {
    let words = opening.split_whitespace().collect::<Vec<_>>().join(" ");
    if words.is_empty() { l10n.t("notes-blank-page").into_owned() } else { format!("{words}…") }
}
pub(super) fn format_page_status(
    screen_page: usize,
    offset: Option<u64>,
    numbering: PageNumbering<'_>,
    l10n: L10n,
) -> String {
    match numbering.mode {
        PageNumbers::Book => numbering
            .point_label(screen_page, offset)
            .map(|l| l10n.fmt("notes-page-short", &[("page", l.into())]))
            .unwrap_or_default(),
        PageNumbers::Screen => {
            if let Some(label) = numbering.map.format_page(screen_page) {
                l10n.fmt("notes-page-with-book", &[("screen", (screen_page + 1).into()), ("book", label.into())])
            } else {
                l10n.fmt("notes-page-short", &[("page", (screen_page + 1).into())])
            }
        }
    }
}

impl View {
    /// The Notes list, or (`ids`) just the highlights under a tap. It opens
    /// on the pager page holding the entry nearest page `here`. A `color`
    /// screen also picks and filters by colour.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        t: &Theme,
        screen: Rect,
        state: &State,
        numbering: PageNumbering<'_>,
        ids: Option<Vec<usize>>,
        here: Option<usize>,
        layouts: &[KeyboardLayout],
        color: bool,
        l10n: L10n,
    ) -> Self {
        let mut top = TopBar::new(l10n.t("notes-title"), true);
        top.place(screen, t);
        let mut close = IconButton::new(Icon::Close);
        close.place_at(
            crate::geom::Point::new(screen.right() - t.margin - t.target / 2 + t.mm(2.0), top.rect().center().y),
            t,
        );
        let mut pager = Pager::new(1);
        pager.place(Rect::new(t.margin, screen.bottom() - t.mm(11.0), screen.w - 2 * t.margin, t.mm(11.0)), t);
        let gap = t.mm(3.0);
        let width = (screen.w - 2 * t.margin - gap) / 2;
        let left = |y| Rect::new(t.margin, y, width, t.target);
        let right = |y| Rect::new(screen.w - t.margin - width, y, width, t.target);
        let mut import = Button::new(l10n.t("notes-import-button"), ButtonKind::Secondary);
        import.place(left(t.top_bar + t.mm(2.0)), t);
        let mut export = Button::new(l10n.t("notes-export"), ButtonKind::Secondary);
        export.place(right(t.top_bar + t.mm(2.0)), t);
        let mut primary = Button::new(l10n.t("notes-jump-passage"), ButtonKind::Primary);
        let mut remove = Button::new(l10n.t("notes-remove"), ButtonKind::Secondary);
        let y = pager.rect().y - t.target - gap;
        primary.place(left(y), t);
        remove.place(right(y), t);
        let mut edit_note = Button::new(l10n.t("notes-add-note"), ButtonKind::Secondary);
        let mut delete_note = Button::new(l10n.t("notes-delete-note"), ButtonKind::Secondary);
        let mut adjust = Button::new(l10n.t("notes-adjust"), ButtonKind::Secondary);
        let note_y = y - t.target - gap;
        edit_note.place(left(note_y), t);
        delete_note.place(right(note_y), t);
        let mut save_note = Button::new(l10n.t("action-save"), ButtonKind::Primary);
        let mut cancel_note = Button::new(l10n.t("action-cancel"), ButtonKind::Secondary);
        save_note.place(left(y), t);
        cancel_note.place(right(y), t);
        let mut retry = Button::new(l10n.t("notes-retry-saving"), ButtonKind::Secondary);
        retry.place(import.rect(), t);
        let body = Rect::new(
            t.margin,
            import.rect().bottom() + gap,
            screen.w - 2 * t.margin,
            y - import.rect().bottom() - t.mm(5.0),
        );
        let detail_body = Rect { h: note_y - body.y - t.mm(2.0), ..body };
        let row = |y| Rect::new(t.margin, y, body.w, t.target);
        let icons = Style::ALL.iter().map(|&s| Segment::Icon(style_icon(s))).collect();
        let mut styles = Segmented::new(icons, 0);
        // Adjust shares the style row (three icons need only half of it), so
        // the passage keeps its three lines on a 6" 167 dpi screen.
        let styles_y = note_y - t.target - gap;
        styles.place(left(styles_y));
        adjust.place(right(styles_y), t);
        let swatches = || Color::ALL.iter().map(|c| Segment::Swatch(c.tint())).collect();
        let colors = color.then(|| {
            let mut colors = Segmented::new(swatches(), 0);
            colors.place(row(styles.rect().y - t.target - gap));
            colors
        });
        let rows_top = colors.as_ref().unwrap_or(&styles).rect().y;
        let highlight_body = Rect { h: rows_top - body.y - t.mm(2.0), ..body };
        let f = filters(l10n);
        let mut filter = Segmented::texts(&[&*f[0], &*f[1], &*f[2]], 0);
        filter.place(row(body.y));
        let chips = color.then(|| {
            let mut chips = Segmented::new(swatches(), Color::ALL.len());
            chips.place(row(filter.rect().bottom() + t.mm(2.0)));
            chips
        });
        let mut field = TextField::new(l10n.t("notes-koreader-path-placeholder"));
        field.place(Rect::new(t.margin, body.y, body.w, t.target));
        if let Some(w) = &state.service {
            field.edit(&TextInput::Insert(
                w.book.path.with_extension("sdr").join("metadata.epub.lua").display().to_string(),
            ));
        }
        let mut keyboard = Keyboard::new(layouts);
        keyboard.place(screen, t);
        let mut v = Self {
            l10n,
            top,
            close,
            list: List::new(vec![]),
            pager,
            ids: vec![],
            subset: ids.is_some(),
            mode: Mode::List,
            import,
            export,
            primary,
            remove,
            retry,
            edit_note,
            delete_note,
            adjust,
            save_note,
            cancel_note,
            field,
            note: TextArea::new(l10n.t("notes-write-placeholder"), NOTE_LIMIT),
            keyboard,
            screen,
            body,
            list_rect: Rect::default(),
            row_h: t.row2,
            here,
            detail_body,
            highlight_body,
            detail_pages: vec![],
            preview_path: None,
            filter,
            chips,
            chip: None,
            styles,
            colors,
        };
        v.place_list(t);
        v.refresh(state, numbering, ids);
        v.show_here(state);
        v
    }
    /// The rows' area: under the filter (or right under the buttons for a
    /// subset, which has none), leaving room for the export status line,
    /// whose path can wrap once.
    fn place_list(&mut self, t: &Theme) {
        let above = self.chips.as_ref().unwrap_or(&self.filter).rect();
        let top = if self.subset { self.body.y } else { above.bottom() + t.mm(3.0) };
        let bottom = self.pager.rect().y - 2 * t.small.line_height() as i32 - t.mm(2.0);
        self.list_rect = Rect::new(self.body.x, top, self.body.w, bottom - top);
    }
    /// Turns the list to the pager page holding the entry nearest the page
    /// the list was opened from: the last one starting on or before it, or
    /// else the first after it.
    pub(super) fn show_here(&mut self, state: &State) {
        let pages = state.pages();
        let located: Vec<(usize, usize)> =
            self.ids.iter().enumerate().filter_map(|(k, &i)| pages.get(i).copied().flatten().map(|p| (k, p))).collect();
        let row = self.here.and_then(|here| {
            located.iter().rev().find(|(_, p)| *p <= here).or_else(|| located.first()).map(|(k, _)| *k)
        });
        let page = self.list.paging().page_of(row.unwrap_or(0));
        self.pager.set(page, self.list.paging().pages());
        self.list.page = self.pager.page;
    }
    /// Back to the full list after an entry was removed (indices shifted, so
    /// a tapped overlap subset no longer applies), keeping the filter.
    pub fn after_remove(&mut self, state: &State, numbering: PageNumbering<'_>, t: &Theme) {
        self.subset = false;
        self.place_list(t);
        self.mode = Mode::List;
        self.refresh(state, numbering, None);
    }
    /// The details text's area: a highlight's ends above its style rows.
    pub(super) fn detail_body(&self, kind: Kind) -> Rect {
        if kind == Kind::Highlight { self.highlight_body } else { self.detail_body }
    }
    pub fn detail(&mut self, index: usize) {
        self.mode = Mode::Detail(index);
        self.detail_pages.clear();
        self.pager.set(0, 1);
    }
    /// Opens the note editor with the keyboard up.
    pub fn edit_note(&mut self, target: NoteTarget, state: &State, t: &Theme) {
        let current = match &target {
            NoteTarget::New(a) => a.note.clone(),
            NoteTarget::Existing(i) => state.collection.records.get(*i).and_then(|a| a.note.clone()),
        };
        self.note.set_value(current.as_deref().unwrap_or(""));
        self.mode = Mode::Note(target);
        self.field.focused = false;
        self.focus_note(true, t);
    }
    pub(super) fn focus_note(&mut self, focused: bool, t: &Theme) {
        self.note.focused = focused;
        self.keyboard.set_submit(if focused { self.l10n.t("action-save") } else { Cow::Borrowed("") });
        self.keyboard.place(self.screen, t);
        self.keyboard.visible = focused;
    }
    /// The note editor is open; it survives sleep so typed text isn't lost.
    pub fn editing_note(&self) -> bool {
        matches!(self.mode, Mode::Note(_))
    }
    #[cfg(test)]
    pub fn row_subs(&self) -> Vec<Option<&str>> {
        self.list.rows.iter().map(|r| r.sub.as_deref()).collect()
    }
    /// Follows the entries a resolution removed (`State::removed`, numbered
    /// before the removal): later indices shift down, so an open entry, its
    /// note editor and a tapped subset keep their records. An open entry
    /// that was removed itself goes back to the list.
    pub fn records_removed(&mut self, removed: &[usize], t: &Theme) {
        if removed.is_empty() {
            return;
        }
        let shift = |i: usize| (!removed.contains(&i)).then(|| i - removed.iter().filter(|&&r| r < i).count());
        self.ids = self.ids.iter().filter_map(|&i| shift(i)).collect();
        let (Mode::Detail(i) | Mode::Note(NoteTarget::Existing(i))) = &mut self.mode else { return };
        if let Some(moved) = shift(*i) {
            *i = moved;
            return;
        }
        if self.editing_note() {
            self.focus_note(false, t);
        }
        self.mode = Mode::List;
    }
    /// Refreshes after a worker reply. A view opened for a tapped overlap
    /// keeps that subset; the full list refreshes from the whole collection so
    /// opening it while highlights are still loading populates once ready.
    pub fn refresh_keep(&mut self, state: &State, numbering: PageNumbering<'_>) {
        let ids =
            self.subset.then(|| self.ids.iter().copied().filter(|i| *i < state.collection.records.len()).collect());
        self.refresh(state, numbering, ids);
    }
    pub fn refresh(&mut self, state: &State, numbering: PageNumbering<'_>, ids: Option<Vec<usize>>) {
        self.detail_pages.clear();
        let records = &state.collection.records;
        let kind = match self.filter.selected {
            1 => Some(Kind::Highlight),
            2 => Some(Kind::Bookmark),
            _ => None,
        };
        let before = std::mem::take(&mut self.ids);
        self.ids = ids.unwrap_or_else(|| {
            state
                .ordered()
                .into_iter()
                .filter(|&i| kind.is_none_or(|k| records.get(i).is_some_and(|a| a.kind == k)))
                .filter(|&i| self.chip.is_none_or(|c| records.get(i).is_some_and(|a| a.color == c)))
                .collect()
        });
        if self.ids != before {
            // A held tap on a row would open whichever entry moved under it.
            self.list.cancel_press();
        }
        let pages = state.pages();
        // Each entry's start offset for generated labels, built once for
        // all rows: its resolution's own when it has one (the first such
        // entry, as State::offset_of reads), else the text map's batch
        // by its start position.
        let mut offsets: Vec<Option<u64>> =
            records.iter().map(|a| state.offsets.get(&a.range.start.0).copied()).collect();
        let mut seen = vec![false; records.len()];
        for e in &state.resolved {
            let Some(used) = seen.get_mut(e.index) else { continue };
            if *used {
                continue;
            }
            *used = true;
            if e.offset.is_some() {
                offsets[e.index] = e.offset;
            }
        }
        self.list.rows = self
            .ids
            .iter()
            .filter_map(|i| {
                state.collection.records.get(*i).map(|a| {
                    // A fresh resolution batch clears earlier results; until it
                    // finishes, no row is known to be unresolved.
                    let status = if state.resolving {
                        self.l10n.t("notes-locating").into_owned()
                    } else if let Some(page) = pages.get(*i).copied().flatten() {
                        let offset = offsets.get(*i).copied().flatten();
                        format_page_status(page, offset, numbering, self.l10n)
                    } else {
                        self.l10n.t("notes-unresolved").into_owned()
                    };
                    let one_line = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
                    let mut chapter = a.chapter.trim().to_string();
                    if a.note.is_some() && chapter.chars().count() > 24 {
                        // Keep a long chapter title from hiding the note.
                        chapter = format!("{}…", chapter.chars().take(24).collect::<String>().trim_end());
                    }
                    let mut sub: Vec<String> = [chapter, status]
                        .into_iter()
                        .filter(|s| !s.is_empty())
                        .map(|s| crate::gfx::isolate_bidi(&s).into_owned())
                        .collect();
                    if let Some(note) = a.note.as_deref() {
                        sub.push(
                            self.l10n
                                .fmt("notes-row-note", &[("note", crate::gfx::isolate_bidi(&one_line(note)).into())]),
                        );
                    }
                    let (icon, label) = match a.kind {
                        Kind::Highlight => (style_icon(a.style), one_line(&a.quotation)),
                        Kind::Bookmark => (Icon::BookmarkFilled, bookmark_label(&a.quotation, self.l10n)),
                    };
                    let mut row = Row::new(label).icon(icon);
                    if !sub.is_empty() {
                        row = row.sub(sub.join(" · "));
                    }
                    if a.kind == Kind::Highlight && self.colors.is_some() {
                        row.swatch = Some(a.color.tint());
                    }
                    row
                })
            })
            .collect();
        self.list.place(self.list_rect, self.row_h, 0);
        if matches!(self.mode, Mode::List) {
            self.pager.set(self.pager.page, self.list.paging().pages());
        }
    }
    /// The editor's quotation line, note box and (with the keyboard hidden)
    /// Save · Cancel row. A short screen with the keyboard up drops the
    /// quotation to keep room for typing; the keyboard's Save key saves.
    pub(super) fn note_layout(&self, t: &Theme) -> (Option<Rect>, Rect) {
        let top = self.top.rect().bottom() + t.mm(3.0);
        let bottom = if self.keyboard.visible { self.keyboard.rect().y } else { self.save_note.rect().y } - t.mm(3.0);
        let excerpt_h = 2 * t.small.line_height() as i32;
        let w = self.screen.w - 2 * t.margin;
        if !self.keyboard.visible || bottom - top >= excerpt_h + t.mm(28.0) {
            let area_y = top + excerpt_h + t.mm(3.0);
            (Some(Rect::new(t.margin, top, w, excerpt_h)), Rect::new(t.margin, area_y, w, bottom - area_y))
        } else {
            (None, Rect::new(t.margin, top, w, bottom - top))
        }
    }
}
