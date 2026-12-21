//! Where everything on the card goes: `tall`, `frame`, `place`,
//! `place_list`, and which rows show: `definition_shown`, `edit_row`,
//! `retry_shown`, `another_language_shown`, `forms_hint`,
//! `download_shown`, `manage_shown`, `actions_shown`.
use super::*;
use lookups::target_rows;

impl Lookup {
    /// Portrait: at 80% height, as ⤢ left the card, or because the tab, the
    /// picker or the keyboard needs the room.
    pub(super) fn tall(&self) -> bool {
        let tab = if self.on_wikipedia() { !self.folded } else { self.expanded };
        tab || self.picking() || self.tabs.needs_target() || self.keyboard.visible
    }
    /// Portrait: compact (~54%) or 80%, at the edge away from the word in
    /// every state, so the tabs stay under the finger. Landscape: a
    /// full-height side panel.
    pub(super) fn frame(&self, t: &Theme) -> Rect {
        let s = self.screen;
        if self.landscape() {
            let right = self.word.is_none_or(|w| w.center().x < s.center().x);
            let width = (s.w * 52 / 100).max(t.mm(72.0)).min(s.w);
            return if right { s.split_right(width).0 } else { s.split_left(width).0 };
        }
        let top = self.word.is_some_and(|w| w.center().y >= s.center().y);
        let height = if !self.tall() {
            (s.h * 54 / 100).max(t.mm(72.0)).min(s.h * 60 / 100)
        } else if top && self.keyboard.visible {
            // At the top, the card ends where the keyboard starts.
            self.keyboard.rect().y - s.y
        } else {
            s.h * 4 / 5
        };
        if top { s.split_top(height).0 } else { s.split_bottom(height).0 }
    }
    fn definition_shown(&self) -> bool {
        !self.pending && matches!(self.state, State::Definition { .. })
    }
    /// The query field and Look up: while typing, and on a miss so editing
    /// the query is one tap away, unless the field would cut it. Pickers take
    /// their place.
    pub(super) fn edit_row(&self) -> bool {
        let missed = match self.tabs.current() {
            Tab::Dictionary => !self.pending && self.state == State::NoResult,
            Tab::Wikipedia => self.tabs.wikipedia().found_nothing(),
            Tab::Translate => false,
        };
        self.keyboard.visible || (!self.picking() && missed && !too_long(&self.query))
    }
    /// An online tab's error that may go away.
    pub(super) fn retry_shown(&self) -> bool {
        !self.keyboard.visible && !self.picking() && self.tabs.error().is_some_and(Error::retryable)
    }
    /// The way out of translating a text into its own language.
    pub(super) fn another_language_shown(&self) -> bool {
        !self.keyboard.visible && !self.picking() && self.tabs.needs_another_language()
    }
    /// The word-forms hint, under a miss for a Cyrillic word (in a set that
    /// may use Russian forms) while the pack is offered. Not for long text,
    /// which forms don't help.
    pub(super) fn forms_hint(&self) -> bool {
        let russian = self
            .sets
            .iter()
            .find(|s| s.id == self.active_set)
            .is_none_or(|s| s.languages.is_empty() || s.languages.iter().any(|l| l == "ru"));
        self.forms_offer.is_some()
            && self.on_dictionary()
            && !self.pending
            && self.state == State::NoResult
            && !too_long(&self.query)
            && word_script(&self.query) == Some(Script::Cyrillic)
            && russian
    }
    /// Its Download button, beside Manage.
    pub(super) fn download_shown(&self) -> bool {
        !self.keyboard.visible && !self.picking() && self.forms_hint()
    }
    /// Manage dictionaries, below anything but a definition.
    pub(super) fn manage_shown(&self) -> bool {
        self.on_dictionary() && !self.definition_shown()
    }
    /// The book-selection actions, only for the book's own word.
    fn actions_shown(&self) -> bool {
        !self.picking() && !self.keyboard.visible && self.history.is_empty()
    }
    /// Places everything for the current mode. Cheap, and called before
    /// each gesture and draw, since replies, the keyboard and the picker
    /// change which rows show.
    pub(super) fn place(&mut self, t: &Theme) {
        let frame = self.frame(t);
        if self.sheet.rect() != frame {
            self.sheet = Sheet::panel(frame, self.screen);
        }
        let landscape = self.landscape();
        let typing = self.keyboard.visible;
        let c = frame.inset_xy(t.margin, 0);
        let gap = t.mm(1.4);
        // Header: query ✎ … ⤢ ×
        let header = Rect::new(c.x, frame.y + t.mm(1.7), c.w, t.mm(8.6));
        let (side, cy) = (t.target, header.center().y);
        self.close.place(Rect::new(c.right() - side + t.mm(2.0), cy - side / 2, side, side));
        let expandable = !landscape && !self.picking() && !self.tabs.needs_target() && !typing;
        self.expand.icon = if self.tall() { Icon::Collapse } else { Icon::Expand };
        self.expand.place(if expandable {
            Rect::new(self.close.rect().x - side, cy - side / 2, side, side)
        } else {
            Rect::default()
        });
        let end = if expandable { self.expand.rect().x } else { self.close.rect().x };
        let sizable = !self.picking() && !self.tabs.needs_target() && !typing;
        self.text_button.place(if sizable {
            Rect::new(end - side, cy - side / 2, side, side)
        } else {
            Rect::default()
        });
        let end = if sizable { self.text_button.rect().x } else { end };
        let mut start = c.x;
        if !self.history.is_empty() && !self.picking() && !typing {
            // Inset like the mockup's bordered square, so its edge lines up
            // with the switcher's ‹ below.
            let back = Rect::new(c.x, cy - side / 2, side, side);
            self.back.place(back);
            start = back.right() + gap;
        } else {
            self.back.place(Rect::default());
        }
        self.heading = Rect::new(start, header.y, (end - gap - start).max(0), header.h);
        let mut y = header.bottom();
        // Dictionary · Wikipedia · Translate, over pickers too.
        if typing {
            self.tabs.place(Rect::default(), &self.query);
        } else {
            let row = Rect::new(c.x, y + t.mm(1.0), c.w, t.mm(7.8));
            self.tabs.place(row, &self.query);
            y = row.bottom();
        }
        let header_bottom = y;
        let row = Rect::new(c.x, y + t.mm(1.2), c.w, t.mm(7.8));
        let row = (!typing && !self.picking()).then_some(row);
        // Switcher: ‹ · name · i / N ▾ · ›
        if let Some(row) = row.filter(|_| self.on_dictionary()) {
            let arrow = t.mm(if landscape { 7.1 } else { 8.1 });
            self.previous.place(Rect::new(row.x, row.y, arrow, row.h), t);
            self.next.place(Rect::new(row.right() - arrow, row.y, arrow, row.h), t);
            self.switcher.place(Rect::new(row.x + arrow + gap, row.y, row.w - 2 * (arrow + gap), row.h));
            y = row.bottom();
        }
        // Wikipedia: Other matches · n ▾, language ▾
        for hidden in
            [&mut self.other_matches, &mut self.edition, &mut self.source, &mut self.target, &mut self.service]
        {
            hidden.place(Rect::default());
        }
        if let Some(row) = row.filter(|_| self.on_wikipedia()) {
            let (edition, rest) = row.split_right(row.w * 42 / 100);
            self.edition.place(edition);
            self.hit_count = Rect { w: rest.w - gap, ..rest };
            let found = self.tabs.wikipedia();
            if found.opened().is_some() && found.matches().len() > 1 {
                self.other_matches.place(self.hit_count);
            }
            y = row.bottom();
        }
        // Translate: from ▾ → into ▾, and Google ▾ / DeepL ▾ with a key
        if let Some(row) = row.filter(|_| self.tabs.current() == Tab::Translate) {
            self.translate_row = row;
            if !self.tabs.needs_target() {
                let (mut row, mut share) = (row, 56);
                if self.tabs.can_switch_provider() {
                    let (service, rest) = row.split_right(t.mm(20.0).min(row.w * 3 / 10));
                    self.service.place(service);
                    // The source then shortens to "Auto" where it must.
                    (row, share) = (Rect { w: rest.w - gap, ..rest }, 50);
                }
                let arrow = t.mm(4.4);
                // "Auto (Language)" takes more room than the target.
                let (source, rest) = row.split_left((row.w - arrow) * share / 100);
                self.source.place(source);
                self.target.place(rest.split_right(rest.w - arrow).0);
            }
            y = row.bottom();
        }
        if self.edit_row() {
            let row = Rect::new(c.x, y + gap, c.w, t.target);
            let search_w = t.mm(18.6).min(row.w / 3);
            self.field.place(Rect::new(row.x, row.y, row.w - search_w - gap, row.h));
            self.search.place(Rect::new(row.right() - search_w, row.y, search_w, row.h), t);
            y = row.bottom();
        }
        self.divider = y + t.mm(1.7);
        let top = self.divider + t.hairline + t.mm(1.5);
        // From the bottom edge up: actions, then Manage or the pager.
        let mut bottom = frame.bottom() - t.mm(2.4);
        if typing {
            bottom = bottom.min(self.keyboard.rect().y - t.mm(2.0));
        }
        self.actions_divider = None;
        if !self.actions_shown() {
            self.style_picker = None;
        }
        if !sizable {
            self.size_row = None;
        }
        // Deeper in a chain the strip shows only for the size row.
        if self.actions_shown() || self.size_row.is_some() {
            // One row, or two in a side panel too narrow for "Highlight".
            let gap = t.mm(if landscape { 1.2 } else { 1.7 });
            let cols = if (c.w - 3 * gap) / 4 < t.mm(17.0) { 2 } else { 4 };
            let (h, rows) = (t.mm(8.8), 4 / cols);
            let strip = Rect::new(c.x, bottom - rows * h - (rows - 1) * gap, c.w, rows * h + (rows - 1) * gap);
            let w = (strip.w - (cols - 1) * gap) / cols;
            for (i, b) in self.actions.iter_mut().enumerate() {
                let (col, row) = (i as i32 % cols, i as i32 / cols);
                b.place(Rect::new(strip.x + col * (w + gap), strip.y + row * (h + gap), w, h), t);
            }
            if let Some(picker) = &mut self.style_picker {
                picker.place(t, strip);
            }
            if let Some(row) = &mut self.size_row {
                row.place(strip, t);
            }
            let line = strip.y - t.mm(1.4) - t.hairline;
            self.actions_divider = Some(line);
            bottom = line - t.mm(1.4);
        }
        let manage = Rect::new(c.x, bottom - t.target, c.w, t.target);
        if self.download_shown() {
            // Download shares Manage's row, so the miss keeps its card.
            let w = (manage.w - gap) / 2;
            self.download.place(Rect { w, ..manage }, t);
            self.manage.place(Rect { x: manage.right() - w, w, ..manage }, t);
        } else {
            self.manage.place(manage, t);
        }
        let (lowest, pager_bottom) = if self.manage_shown() {
            (self.manage.rect().y - t.mm(2.0), self.manage.rect().y - t.mm(1.0))
        } else {
            (bottom, bottom)
        };
        let pager = Rect::new(c.x, pager_bottom - t.mm(7.0), c.w, t.mm(7.0));
        self.pager.place(pager, t);
        // Retry or Choose language stands right below the message.
        let retry_gap = t.mm(2.4);
        let retry_h = if self.retry_shown() || self.another_language_shown() { t.target + retry_gap } else { 0 };
        self.body_full = Rect::new(c.x, top, c.w, (lowest - top - retry_h).max(1));
        self.body_paged = Rect::new(c.x, top, c.w, (pager.y - t.mm(1.0) - top - retry_h).max(1));
        self.place_list(t);
        self.body = if self.paged { self.body_paged } else { self.body_full };
        let message = self.text_height.map_or(self.body.h, |h| h.min(self.body.h));
        let below = Rect::new(c.x, top + message + retry_gap, t.mm(30.0), t.target);
        self.retry.place(below, t);
        self.another_language.place(Rect { w: t.mm(38.0), ..below }, t);
        // Hidden, they keep the places where they last showed: they ignore
        // touches and let go of a press under way, as a reply may hide them.
        self.search.enabled = self.edit_row();
        self.retry.enabled = self.retry_shown();
        self.another_language.enabled = self.another_language_shown();
        self.download.enabled = self.download_shown();
        self.manage.enabled = self.manage_shown();
        let actions = self.actions_shown();
        self.actions.iter_mut().for_each(|b| b.enabled = actions);
        if let Some((_, chooser)) = &mut self.chooser {
            let area = Rect::new(c.x, top, c.w, frame.bottom() - t.mm(2.4) - top);
            chooser.place(area, t);
        }
        if let Some(p) = &mut self.picker {
            p.place(Rect::new(c.x, header_bottom + gap, c.w, frame.bottom() - t.mm(2.4) - header_bottom - gap), t);
        }
    }
    /// Wikipedia's matches, or the first choice of a language to translate
    /// into, as a list in the body, with the pager once they need it.
    fn place_list(&mut self, t: &Theme) {
        let matches = self.tabs.wikipedia().listing().filter(|_| self.on_wikipedia());
        if matches.is_none() && !self.tabs.needs_target() {
            self.list = None;
            return;
        }
        let languages = self.tabs.languages();
        let list = self.list.get_or_insert_with(|| {
            List::new(match matches {
                Some(matches) => matches.iter().map(Wikipedia::row).collect(),
                None => target_rows(languages, self.l10n),
            })
        });
        // Two matches a page even on a short side panel. Languages are dense,
        // as in the chooser.
        let row = match matches {
            Some(_) if self.body_paged.h >= 2 * t.row2 => t.row2,
            Some(_) => t.row,
            None => t.target,
        };
        list.place(self.body_full, row, 0);
        self.paged = list.paging().pages() > 1 && !self.keyboard.visible;
        if self.paged {
            list.place(self.body_paged, row, 0);
        }
        self.pager.set(self.restore_page.take().unwrap_or(self.pager.page), list.paging().pages());
        self.pager.incomplete = false;
        list.page = self.pager.page;
    }
}
