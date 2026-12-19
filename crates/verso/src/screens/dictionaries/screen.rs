//! `impl Screen`: drawing, input and the worker's replies.

use super::*;

impl Screen for Dictionaries {
    fn draw(&mut self, cx: &mut DrawCx) {
        self.top.draw(cx);
        if let Some(editor) = &self.editor {
            editor.input.draw(cx);
            let hint_key = if matches!(editor.field, Field::Languages(_)) {
                "dicts-hint-languages"
            } else if matches!(editor.field, Field::New) {
                "dicts-hint-new"
            } else {
                "dicts-hint-rename"
            };
            cx.paragraph(&cx.l10n.t(hint_key), cx.theme.small.gray(INK2), editor.hint, HAlign::Left);
            editor.cancel.draw(cx);
            editor.save.draw(cx);
            editor.keyboard.draw(cx);
            return;
        }
        self.list.draw(cx);
        if matches!(self.view, View::Sets) {
            let items = self.sets_rows();
            let page = self.list.paging().range(self.list.page);
            for (k, i) in page.enumerate() {
                if let Some(SetsRow::Heading(heading)) = items.get(i) {
                    let r = Rect::new(
                        self.list_rect.x,
                        self.list_rect.y + k as i32 * cx.theme.row2,
                        self.list_rect.w,
                        cx.theme.row2,
                    );
                    // Nearer the line below it, which starts its section.
                    let line = r.split_top(r.h * 2 / 5).1;
                    cx.line(
                        &cx.l10n.t(heading),
                        cx.theme.small.weight(Weight::SemiBold).gray(INK2),
                        line,
                        HAlign::Left,
                    );
                }
            }
        }
        for button in &self.toolbar {
            button.draw(cx);
        }
        self.pager.draw(cx);
        let card = matches!(self.view, View::Card);
        let dictionary_note = match self.dictionary() {
            Some(Item::Found(d)) if self.pack(d) => Some("dicts-note-dictionary-pack"),
            _ => None,
        };
        let note_key = if card {
            "dicts-note-card"
        } else if self.pending {
            "dicts-note-checking"
        } else if !self.warnings.is_empty() {
            // A tap on the note opens the problems whenever there are warnings.
            "dicts-note-warnings"
        } else if let Some(key) = dictionary_note {
            key
        } else if matches!(self.view, View::WordForms) {
            "dicts-note-wordforms"
        } else if matches!(self.view, View::Set(_)) && self.list.rows.is_empty() {
            "dicts-note-empty-set"
        } else if matches!(self.view, View::Set(_)) {
            "dicts-note-set"
        } else {
            "dicts-note-sets"
        };
        cx.paragraph(&cx.l10n.t(note_key), cx.theme.small.gray(INK2), self.note, HAlign::Left);
        if card {
            cx.line(&cx.l10n.t("dicts-card-text-size"), cx.theme.body, self.size_caption, HAlign::Left);
            self.size_row.draw(cx);
            let hint = cx.theme.small.gray(INK2);
            cx.paragraph(&cx.l10n.t("dicts-card-text-size-hint"), hint, self.size_hint, HAlign::Left);
        } else {
            self.rescan.enabled = !self.pending;
            self.rescan.draw(cx);
            self.folders.draw(cx);
        }
        if let Some(details) = &mut self.details {
            details.draw(cx);
        }
        if let Some(confirm) = &self.confirm {
            confirm.draw(cx);
        }
        if let Some(install) = &self.install {
            install.draw(cx);
        }
    }
    fn on_key(&mut self, key: crate::platform::KeyAction, cx: &mut EventCx) -> Action {
        if self.install.is_some() || self.confirm.is_some() || self.editor.is_some() {
            return Action::None;
        }
        if let Some(details) = &mut self.details {
            details.on_key(key, cx);
        } else if let Some(page) = self.pager.on_key(key) {
            self.list.page = page;
            cx.redraw();
        }
        Action::None
    }

    fn on_gesture(&mut self, g: Gesture, cx: &mut EventCx) -> Action {
        let before = self.visual_state();
        let action = self.gesture(g, cx);
        if !matches!(g, Gesture::Move(_)) || !matches!(action, Action::None) || self.visual_state() != before {
            cx.redraw();
        }
        action
    }

    fn on_text_input(&mut self, input: &TextInput, cx: &mut EventCx) -> bool {
        let Some(editor) = &mut self.editor else { return false };
        match input {
            TextInput::Submit => self.save_editor(cx),
            TextInput::Dismiss => {
                editor.keyboard.visible = false;
                editor.input.focused = false;
            }
            _ => {
                editor.input.edit(input);
            }
        }
        cx.redraw();
        true
    }
    fn deadline(&self) -> Option<std::time::Instant> {
        self.size_row.deadline()
    }
    fn on_tick(&mut self, cx: &mut EventCx) -> Action {
        if let Some(size) = self.size_row.on_tick(cx.now) {
            self.save_card_text_size(size, cx);
        }
        Action::None
    }
    fn busy(&self) -> bool {
        self.pending
    }
    fn on_background(&mut self, cx: &mut EventCx) {
        if self.returning {
            self.returning = false;
            self.catalog(false);
            self.layout(cx.theme);
        }
        if let Some(reply) = self.worker.receive()
            && reply.id == self.request
        {
            // The delete's reply, or a newer request's reply that reached it
            // in the worker's order, ends the deleting state. A successful
            // delete then leaves the dictionary's page for its set's list.
            let after_delete = self.delete_request.is_some_and(|delete| reply.id >= delete);
            let deleted = after_delete && self.deleting.is_some() && reply.change_error.is_none();
            if after_delete {
                self.deleting = None;
                self.delete_request = None;
            }
            self.pending = false;
            self.sets = reply.sets;
            self.unprepared = reply.unprepared;
            // The worker applied the active set to the found dictionaries;
            // missing ones take their saved place and state.
            self.dictionaries = reply.dictionaries.into_iter().map(Item::Found).collect();
            if let Some(set) = self.sets.iter().find(|s| s.id == reply.active_set) {
                self.dictionaries.extend(reply.missing.into_iter().map(|id| Item::Missing {
                    disabled: set.dictionaries.iter().find(|p| p.id == id).is_none_or(|p| p.disabled),
                    id,
                }));
                self.order_items(&reply.active_set);
            }
            self.sources = reply.sources;
            self.warnings = reply.warnings;
            // Only catalog replies list word forms; a lookup reply never reaches here.
            self.word_forms = reply.word_forms;
            self.offer = wants_russian_forms(&self.sets, &self.word_forms)
                .then(|| self.store.updates().offer(RUSSIAN_FORMS))
                .flatten();
            if let Some(error) = reply.change_error {
                cx.toast(error, None);
            }
            if let Some(error) = reply.save_error {
                cx.toast(cx.l10n.fmt("dicts-save-prefs-error", &[("error", error.text(cx.l10n).into())]), None);
            }
            if deleted && let View::Dictionary(set, _) = &self.view {
                self.view = View::Set(set.clone());
                self.list.page = 0;
            }
            // A post-delete reply may find the dictionary gone without the
            // delete's own reply having landed; that is the delete finishing,
            // not a disappearance to announce.
            let quiet = after_delete && self.dictionary_index().is_none();
            self.settle_view(cx, quiet);
            self.layout(cx.theme);
            cx.redraw();
        }
    }
    fn on_quit(&mut self) -> anyhow::Result<()> {
        // The app exits next and the worker with it, so an edit still queued
        // behind a pack install or scan keeps the app open until it's saved.
        match self.worker.flush_within(FLUSH_WAIT)? {
            Flushed::Saved => Ok(()),
            Flushed::StillSaving => Err(anyhow::anyhow!(self.store.l10n().t("exit-dictionary-busy"))),
        }
    }
}

impl Dictionaries {
    /// What shows pressed or open: the install, details and confirm
    /// sheets, the editor and its keyboard, the back arrow, the toolbar,
    /// the footer buttons, the pager and the list.
    #[allow(clippy::type_complexity)]
    fn visual_state(
        &self,
    ) -> (
        Option<[bool; 3]>,
        Option<(bool, (usize, usize, bool, bool, bool), bool)>,
        Option<([bool; 3], bool)>,
        Option<(bool, (Rect, (bool, usize, bool, u8, Option<usize>)), bool, bool)>,
        bool,
        Vec<bool>,
        bool,
        bool,
        (usize, usize, bool, bool, bool),
        (usize, Option<usize>, bool),
        (Option<Step>, bool),
    ) {
        (
            self.install.as_ref().map(|s| s.visual_state()),
            self.details.as_ref().map(|d| d.visual_state()),
            self.confirm.as_ref().map(|c| c.visual_state()),
            self.editor.as_ref().map(|e| {
                (
                    e.input.focused,
                    (e.keyboard.rect(), e.keyboard.visual_state()),
                    e.cancel.is_pressed(),
                    e.save.is_pressed(),
                )
            }),
            self.top.is_pressed(),
            self.toolbar.iter().map(|b| b.is_pressed()).collect(),
            self.folders.is_pressed(),
            self.rescan.is_pressed(),
            self.pager.visual_state(),
            self.list.visual_state(),
            self.size_row.visual_state(),
        )
    }

    fn gesture(&mut self, g: Gesture, cx: &mut EventCx) -> Action {
        if let Some(install) = &mut self.install {
            match install.on_gesture(&g) {
                Some(true) => {
                    let job = install.job();
                    self.install = None;
                    let (updates, waker) = (self.store.updates(), self.waker.clone());
                    return Action::Push(Box::new(UpdateScreen::new(cx.theme, self.screen, updates, waker, job, cx)));
                }
                Some(false) => self.install = None,
                None => {}
            }
            return Action::None;
        }
        if let Some(details) = &mut self.details {
            if details.on_gesture(&g, cx) {
                self.details = None;
            }
            return Action::None;
        }
        if let Some(confirm) = &mut self.confirm {
            match confirm.on_gesture(&g) {
                Some(true) => match self.confirm.take().map(|c| c.target) {
                    Some(ConfirmTarget::Set(set)) => {
                        self.edit(Edit::Delete { set });
                        self.view = View::Sets;
                        self.list.page = 0;
                        self.layout(cx.theme);
                    }
                    Some(ConfirmTarget::Dictionary { set, dictionary }) => {
                        self.delete_dictionary(set, dictionary);
                        self.layout(cx.theme);
                    }
                    None => {}
                },
                Some(false) => self.confirm = None,
                None => {}
            }
            return Action::None;
        }
        if let Some(editor) = &mut self.editor {
            if editor.keyboard.visible
                && let Some(input) = editor.keyboard.on_gesture_inside(&g, cx.theme)
            {
                if let Some(input) = input {
                    self.on_text_input(&input, cx);
                }
                return Action::None;
            }
            if editor.cancel.on_gesture(&g) || self.top.on_gesture(&g) {
                return self.back(cx.theme);
            }
            if editor.save.on_gesture(&g) {
                self.save_editor(cx);
            } else if editor.input.on_gesture(&g) {
                editor.input.focused = true;
                editor.keyboard.visible = true;
            }
            return Action::None;
        }
        if let Gesture::Tap(p) = g
            && self.note.contains(p)
            && !self.warnings.is_empty()
        {
            self.details = Some(Details::from_text(
                cx.theme,
                self.screen,
                &cx.l10n.t("dicts-problems-title"),
                self.warnings.iter().map(|w| w.text(cx.l10n)).collect::<Vec<_>>().join("\n\n"),
            ));
            return Action::None;
        }
        // Back from a running delete would open the set and send a catalog.
        if self.deleting.is_none() && self.top.on_gesture(&g) {
            return self.back(cx.theme);
        }
        if let Some(i) = self.toolbar.iter_mut().position(|b| b.on_gesture(&g)) {
            return self.toolbar(i, cx);
        }
        if self.deleting.is_none() && !matches!(self.view, View::Card) && self.folders.on_gesture(&g) {
            self.returning = true;
            return Action::Push(Box::new(DictionaryFolders::new(
                cx.theme,
                self.screen,
                self.store.clone(),
                self.waker.clone(),
                cx.l10n,
            )));
        }
        if !self.pending && !matches!(self.view, View::Card) && self.rescan.on_gesture(&g) {
            self.catalog(true);
            self.layout(cx.theme);
        }
        if matches!(self.view, View::Card)
            && let Some(size) = self.size_row.on_gesture(&g)
        {
            self.save_card_text_size(size, cx);
            return Action::None;
        }
        let page = self.pager.page;
        self.pager.on_gesture(&g);
        if let Gesture::Swipe { dir, from, .. } = g
            && self.list_rect.contains(from)
        {
            self.pager.on_swipe(dir);
        }
        if page != self.pager.page {
            self.list.page = self.pager.page;
        }
        match self.list.on_gesture(&g) {
            Some(ListEvent::Tapped(i)) => return self.row(i, cx),
            Some(ListEvent::Lead(i)) => self.toggle(i, cx),
            Some(ListEvent::Up(i)) => self.shift(i, true, cx),
            Some(ListEvent::Down(i)) => self.shift(i, false, cx),
            _ => {}
        }
        Action::None
    }
}
