//! Placing the current view's list and buttons, and the text on its rows.

use std::borrow::Cow;

use super::*;

pub(crate) fn set_display_name<'a>(set: &'a Set, l10n: L10n) -> Cow<'a, str> {
    if set.id == DEFAULT && set.name == "Default" { l10n.t("dicts-set-default") } else { Cow::Borrowed(&set.name) }
}

impl Dictionaries {
    pub(super) fn layout(&mut self, t: &Theme) {
        let l10n = self.l10n;
        let title = if let Some(editor) = &self.editor {
            match editor.field {
                Field::New => l10n.t("dicts-title-new-set"),
                Field::Rename(_) => l10n.t("dicts-title-rename-set"),
                Field::Languages(_) => l10n.t("dicts-title-set-languages"),
            }
            .into_owned()
        } else {
            match &self.view {
                View::Sets => l10n.t("dicts-title").into_owned(),
                View::Set(_) => self
                    .current_set()
                    .map_or_else(|| l10n.t("dicts-title-set").into_owned(), |s| set_display_name(s, l10n).into_owned()),
                View::Languages(_) => l10n.t("dicts-title-set-languages").into_owned(),
                View::Dictionary(_, _) => l10n.t("dicts-title-dictionary").into_owned(),
                View::WordForms => l10n.t("dicts-wordforms").into_owned(),
                View::Card => l10n.t("dicts-lookup-card").into_owned(),
            }
        };
        self.top = TopBar::new(title, true);
        self.top.place(self.screen, t);
        // While a delete runs, no other action on the dictionary's page can
        // be sent: a newer request would supersede the delete's reply and
        // lose its failure. The `pending` pass below already grays the rows,
        // the buttons and Rescan; this only has to reach the back arrow and
        // Folders, which ones outside the list don't wait for it.
        if self.deleting.is_some() {
            self.top.set_back_enabled(false);
            self.folders.enabled = false;
        }
        let c = self.screen.split_top(t.top_bar).1.inset(t.margin);
        let gap = t.mm(3.0);
        let y = c.bottom() - t.button_h;
        let w = (c.w - gap) / 2;
        self.rescan.place(Rect::new(c.x, y, w, t.button_h), t);
        self.folders.place(Rect::new(c.right() - w, y, w, t.button_h), t);
        self.note = Rect::new(c.x, y - t.mm(13.0) - gap, c.w, t.mm(13.0));
        self.pager.place(Rect::new(c.x, self.note.y - t.mm(12.0), c.w, t.mm(11.0)), t);
        let buttons: &[(&str, ButtonKind)] = match &self.view {
            View::Sets => &[("dicts-get-dictionaries", ButtonKind::Primary), ("dicts-new-set", ButtonKind::Secondary)],
            View::Set(id) if id != DEFAULT => &[
                ("dicts-rename", ButtonKind::Secondary),
                ("dicts-languages", ButtonKind::Secondary),
                ("dicts-delete", ButtonKind::Secondary),
            ],
            View::Set(_) => &[("dicts-rename", ButtonKind::Secondary)],
            View::Languages(_) => &[("dicts-edit-language-codes", ButtonKind::Secondary)],
            View::Dictionary(_, _) | View::WordForms | View::Card => &[],
        };
        self.toolbar = buttons
            .iter()
            .enumerate()
            .map(|(i, (key, kind))| {
                let mut b = Button::new(l10n.t(key), *kind);
                let w = (c.w - gap * (buttons.len() as i32 - 1)) / buttons.len() as i32;
                b.place(Rect::new(c.x + i as i32 * (w + gap), c.y, w, t.button_h), t);
                // Get dictionaries doesn't wait for the local catalog.
                b.enabled = !self.pending || (matches!(self.view, View::Sets) && i == 0);
                b
            })
            .collect();
        let start = if buttons.is_empty() { c.y } else { c.y + t.button_h + gap };
        self.list_rect = Rect::new(c.x, start, c.w, self.pager.rect().y - start);
        if self.screen.w > self.screen.h {
            let left_w = c.w * 3 / 5;
            let right_x = c.x + left_w + gap;
            let right_w = c.right() - right_x;
            for (i, button) in self.toolbar.iter_mut().enumerate() {
                button.place(Rect::new(right_x, c.y + i as i32 * (t.button_h + gap), right_w, t.button_h), t);
            }
            let y = c.y + self.toolbar.len() as i32 * (t.button_h + gap);
            self.rescan.place(Rect::new(right_x, y, right_w, t.button_h), t);
            self.folders.place(Rect::new(right_x, y + t.button_h + gap, right_w, t.button_h), t);
            self.note = Rect::new(c.x, c.bottom() - t.mm(8.0), left_w, t.mm(8.0));
            self.pager.place(Rect::new(c.x, self.note.y - t.mm(12.0), left_w, t.mm(11.0)), t);
            self.list_rect = Rect::new(c.x, c.y, left_w, self.pager.rect().y - c.y);
        }
        let rows = match &self.view {
            View::Sets => {
                let card_sub = l10n.t(if self.store.settings().dictionary_at_bottom {
                    "dicts-card-always-bottom"
                } else {
                    "dicts-card-away-from-word"
                });
                self.sets_rows()
                    .into_iter()
                    .map(|item| match item {
                        SetsRow::Heading(_) => Row::new("").inert(),
                        SetsRow::Set(i) => Row::new(set_display_name(&self.sets[i], l10n))
                            .sub(languages(&self.sets[i], l10n))
                            .chevron(),
                        SetsRow::WordForms => {
                            Row::new(l10n.t("dicts-wordforms")).sub(self.word_forms_summary()).chevron()
                        }
                        SetsRow::Card => Row::new(l10n.t("dicts-lookup-card")).sub(card_sub.clone()).chevron(),
                    })
                    .collect()
            }
            View::WordForms => self
                .word_forms
                .iter()
                .map(|forms| {
                    let name = l10n.fmt(
                        "dicts-wordforms-row-title",
                        &[(
                            "language",
                            crate::screens::format::language_name(&forms.language, l10n).into_owned().into(),
                        )],
                    );
                    if let Some(module) = self.offered(forms) {
                        let size = format::file_size(module.download, l10n);
                        let sub = l10n.fmt("dicts-wordforms-offer-sub", &[("size", size.into())]);
                        return Row::new(name).sub(sub);
                    }
                    Row::new(name).sub(match &forms.source {
                        WordFormsSource::NotInstalled => l10n.t("dicts-not-installed").into_owned(),
                        WordFormsSource::BuiltIn => l10n.t("dicts-built-in").into_owned(),
                        WordFormsSource::Pack(source) => source.clone(),
                        WordFormsSource::Hunspell { name, .. } => format!("Hunspell {name}"),
                        WordFormsSource::Unsupported { encoding, .. } => {
                            l10n.fmt("dicts-wordforms-unsupported-sub", &[("encoding", encoding.as_str().into())])
                        }
                        WordFormsSource::Error(_) => l10n.t("dicts-unreadable-tap").into_owned(),
                    })
                })
                .collect(),
            View::Set(_) => {
                // Enabled dictionaries come first, numbered in lookup order;
                // only they can move.
                let enabled = self.dictionaries.iter().filter(|d| !d.disabled()).count();
                let mut rank = 0;
                self.dictionaries
                    .iter()
                    .map(|item| {
                        let row = match item {
                            Item::Found(d) => {
                                let location = d.location(&self.sources);
                                let sub = if self.unprepared.contains(&d.id) {
                                    l10n.fmt("dicts-loc-needs-preparation", &[("location", location.into())])
                                } else if d.error.is_some() {
                                    l10n.fmt("dicts-loc-read-error", &[("location", location.into())])
                                } else {
                                    location
                                };
                                Row::new(&d.name).sub(sub)
                            }
                            Item::Missing { id, .. } => Row::new(id).sub(l10n.t("dicts-missing")),
                        };
                        if item.disabled() {
                            return row.rank(None).dim();
                        }
                        rank += 1;
                        row.rank(Some(rank)).reorder(rank > 1, rank < enabled)
                    })
                    .collect()
            }
            View::Languages(_) => self
                .language_choices()
                .iter()
                .map(|(code, name)| {
                    let owner = self.sets.iter().find(|s| s.languages.contains(code));
                    Row::new(format!("{name} · {code}"))
                        .sub(owner.map_or_else(
                            || l10n.t("dicts-unassigned").into_owned(),
                            |s| {
                                l10n.fmt(
                                    "dicts-assigned-to",
                                    &[("name", set_display_name(s, l10n).into_owned().into())],
                                )
                            },
                        ))
                        .toggle(owner.is_some_and(|s| s.id == self.set_id()))
                })
                .collect(),
            View::Dictionary(_, _) => self
                .dictionary_index()
                .map(|index| {
                    let d = match &self.dictionaries[index] {
                        Item::Found(d) => d,
                        Item::Missing { id, .. } => {
                            return vec![
                                Row::new(l10n.t("dicts-missing-title")).sub(id),
                                Row::new(l10n.t("dicts-forget")).sub(l10n.t("dicts-forget-sub")),
                            ];
                        }
                    };
                    let mut rows = vec![
                        Row::new(l10n.t("dicts-details")).sub(&d.name).chevron(),
                        Row::new(l10n.t(if d.disabled { "dicts-enable" } else { "dicts-disable" })),
                        Row::new(l10n.t("dicts-retry-reading")),
                    ];
                    // Retry only after a read failed; it reopens the dictionary.
                    rows[2].enabled = d.error.is_some();
                    // While deleting, every row on the page is grayed like
                    // Deleting… itself: no tap may send a newer request.
                    if self.deleting.is_some() {
                        for row in &mut rows {
                            row.enabled = false;
                        }
                    }
                    if self.pack(d) {
                        rows.push(Row::new(l10n.t("dicts-remove-in-get-dictionaries")).chevron());
                    } else if self.native(d) {
                        // Grayed and untappable while deleting, so a second
                        // tap can't send a delete that answers "not installed".
                        let deleting = self.deleting.as_deref() == Some(d.id.as_str());
                        let mut row =
                            Row::new(l10n.t(if deleting { "dicts-deleting" } else { "dicts-delete-dictionary" }));
                        row.enabled = !deleting;
                        rows.push(row);
                    } else {
                        rows.push(Row::new(l10n.t("dicts-note-dictionary-other")).inert());
                    }
                    rows
                })
                .unwrap_or_default(),
            View::Card => vec![
                Row::new(l10n.t("dicts-card-always-bottom"))
                    .sub(l10n.t("dicts-card-away-sub"))
                    .toggle(self.store.settings().dictionary_at_bottom),
            ],
        };
        // A worker reply can rearrange the rows under a held finger; its
        // release would act on whatever row now has the pressed index. A
        // label changing nowhere (a rank or a state) keeps the press.
        let moved = rows.len() != self.list.rows.len()
            || rows.iter().zip(&self.list.rows).any(|(new, old)| new.label != old.label);
        if moved {
            self.list.cancel_press();
        }
        self.list.rows = rows;
        // The card's switch doesn't wait for the catalog.
        if self.pending && !matches!(self.view, View::Card) {
            for row in &mut self.list.rows {
                row.enabled = false;
            }
        }
        self.list.slot = t.target;
        self.list.place(self.list_rect, t.row2, 0);
        if matches!(self.view, View::Card) {
            // Explains the switch right below it.
            self.note =
                Rect::new(self.list_rect.x, self.list_rect.y + t.row2 + t.mm(3.0), self.list_rect.w, t.mm(15.0));
            let below = |above: Rect, gap: f32, h: i32| Rect { y: above.bottom() + t.mm(gap), h, ..above };
            self.size_caption = below(self.note, 2.0, t.mm(6.0));
            let row = below(self.size_caption, 1.5, t.button_h);
            self.size_row.place(row, t);
            self.size_row.set(state::card_text_size(&self.store));
            self.size_hint = below(row, 2.0, t.mm(10.0));
        }
        self.pager.set(self.list.page, self.list.paging().pages());
        self.list.page = self.pager.page;
    }
    /// The pack a dictionary in the Downloads folder came from, as
    /// `installed.json` recorded it.
    pub(super) fn downloaded_pack(&self, d: &Dictionary) -> Option<verso_update::Pack> {
        if !self.sources.get(d.source).is_some_and(|s| s.downloads) {
            return None;
        }
        let id = d.path.parent()?.file_name()?.to_str()?;
        let folder = crate::dictionary::downloads::Folder::new(self.store.dictionary_downloads_dir());
        crate::dictionary::downloads::Installed::read(&folder).pack(id).cloned()
    }
    /// The rows of `View::Sets`: dictionary sets, then an Options heading,
    /// Word forms and Lookup card.
    pub(super) fn sets_rows(&self) -> Vec<SetsRow> {
        let mut items = Vec::with_capacity(self.sets.len() + 3);
        items.extend((0..self.sets.len()).map(SetsRow::Set));
        items.push(SetsRow::Heading("dicts-section-options"));
        items.push(SetsRow::WordForms);
        items.push(SetsRow::Card);
        items
    }
    /// Short summary for the Word forms row in `View::Sets`.
    fn word_forms_summary(&self) -> String {
        let mut active = Vec::new();
        let mut problems = 0usize;
        for forms in &self.word_forms {
            match forms.source {
                WordFormsSource::BuiltIn | WordFormsSource::Pack(_) | WordFormsSource::Hunspell { .. } => {
                    active.push(if active.is_empty() {
                        crate::screens::format::language_label(&forms.language, self.l10n)
                    } else {
                        crate::screens::format::language_name(&forms.language, self.l10n)
                    });
                }
                WordFormsSource::Unsupported { .. } | WordFormsSource::Error(_) => problems += 1,
                WordFormsSource::NotInstalled => {}
            }
        }
        let mut parts = Vec::new();
        if !active.is_empty() {
            parts.push(active.join(", "));
        }
        if self.offer.is_some() {
            parts.push(self.l10n.t("dicts-wordforms-russian-available").into_owned());
        }
        if problems > 0 {
            parts.push(self.l10n.count("dicts-wordforms-need-attention", problems));
        }
        if parts.is_empty() { self.l10n.t("dicts-wordforms-none").into_owned() } else { parts.join(" · ") }
    }
    /// The offered pack, for the word-forms row that is it.
    pub(super) fn offered(&self, forms: &WordFormsStatus) -> Option<&Module> {
        self.offer.as_ref().filter(|_| forms.language == "ru" && forms.source == WordFormsSource::NotInstalled)
    }
}

/// The details text for a word-form language: its source or error, its
/// Hunspell files and the Hunspell dictionaries it doesn't use.
pub(super) fn word_forms_details(forms: &WordFormsStatus, l10n: L10n) -> String {
    let name = crate::screens::format::language_name(&forms.language, l10n);
    let name = name.as_ref();
    let mut text = match &forms.source {
        WordFormsSource::NotInstalled => {
            return l10n.fmt("dicts-wordforms-not-installed-detail", &[("language", name.into())]);
        }
        WordFormsSource::BuiltIn => l10n.t("dicts-wordforms-builtin-detail").into_owned(),
        WordFormsSource::Pack(source) => l10n.fmt("dicts-wordforms-pack-detail", &[("source", source.as_str().into())]),
        WordFormsSource::Hunspell { name: dictionary, encoding, .. } => l10n.fmt(
            "dicts-wordforms-hunspell-detail",
            &[("dictionary", dictionary.as_str().into()), ("encoding", encoding.as_str().into())],
        ),
        WordFormsSource::Unsupported { name: dictionary, encoding } => l10n.fmt(
            "dicts-wordforms-unsupported-detail",
            &[
                ("dictionary", dictionary.as_str().into()),
                ("encoding", encoding.as_str().into()),
                ("language", name.into()),
            ],
        ),
        WordFormsSource::Error(error) => {
            format!("{}\n\n{error}", l10n.fmt("dicts-wordforms-error-detail", &[("language", name.into())]))
        }
    };
    if !forms.files.is_empty() {
        let line = l10n.fmt("dicts-wordforms-files", &[("files", forms.files.join(", ").into())]);
        text.push_str(&format!("\n\n{line}"));
    }
    if !forms.unused.is_empty() {
        let why = match forms.source {
            WordFormsSource::BuiltIn | WordFormsSource::Pack(_) => {
                l10n.fmt("dicts-wordforms-unused-own", &[("language", name.into())])
            }
            _ => l10n.t("dicts-wordforms-unused-first").into_owned(),
        };
        let line =
            l10n.fmt("dicts-wordforms-not-used", &[("why", why.into()), ("files", forms.unused.join(", ").into())]);
        text.push_str(&format!("\n\n{line}"));
    }
    let footer = l10n.fmt("dicts-wordforms-footer", &[("language", name.into())]);
    text.push_str(&format!("\n\n{footer}"));
    text
}

/// Whether Russian word forms are worth offering: a set covers Russian and
/// the pack isn't installed.
pub(super) fn wants_russian_forms(sets: &[Set], forms: &[WordFormsStatus]) -> bool {
    sets.iter().any(|s| s.languages.iter().any(|l| l == "ru"))
        && forms.iter().any(|f| f.language == "ru" && f.source == WordFormsSource::NotInstalled)
}

fn languages(set: &Set, l10n: L10n) -> String {
    if set.id == DEFAULT {
        l10n.t("dicts-set-fallback-sub").into_owned()
    } else if set.languages.is_empty() {
        l10n.t("dicts-set-no-languages").into_owned()
    } else {
        l10n.fmt("dicts-set-languages-sub", &[("languages", set.languages.join(", ").into())])
    }
}
