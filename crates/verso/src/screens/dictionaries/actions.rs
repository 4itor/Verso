//! Moving between views, and what the toolbar and the rows do.

use super::*;

impl Dictionaries {
    pub(super) fn open(&mut self, view: View, t: &Theme) {
        self.view = view;
        self.list.page = 0;
        // Dictionary actions use the already ordered catalog.
        if matches!(self.view, View::Set(_)) {
            self.catalog(false);
        }
        self.layout(t);
    }
    pub(super) fn back(&mut self, t: &Theme) -> Action {
        if self.editor.take().is_some() {
            self.layout(t);
            return Action::None;
        }
        match self.view.clone() {
            View::Sets => return Action::Pop,
            View::Set(_) | View::WordForms | View::Card => self.open(View::Sets, t),
            View::Dictionary(set, _) | View::Languages(set) => self.open(View::Set(set), t),
        }
        Action::None
    }
    pub(super) fn toolbar(&mut self, index: usize, cx: &mut EventCx) -> Action {
        if matches!(self.view, View::Sets) {
            if index == 0 {
                self.returning = true;
                let store = self.store.clone();
                return Action::Push(Box::new(GetDictionaries::new(cx.theme, self.screen, store, self.waker.clone())));
            }
            self.start_editor(Field::New, String::new(), cx.theme);
            return Action::None;
        }
        let Some(current) = self.current_set() else { return Action::None };
        let (name, languages) = (layout::set_display_name(current, cx.l10n).into_owned(), current.languages.join(", "));
        match self.view.clone() {
            View::Set(set) => match index {
                0 => self.start_editor(Field::Rename(set), current.name.clone(), cx.theme),
                1 => self.open(View::Languages(set), cx.theme),
                2 => {
                    let message = cx.l10n.fmt("dicts-delete-set-message", &[("name", name.into())]);
                    self.confirm = Some(ConfirmDelete::new(
                        cx.theme,
                        self.screen,
                        ConfirmTarget::Set(set),
                        &*cx.l10n.t("dicts-delete-set-title"),
                        message,
                        cx.l10n,
                    ));
                }
                _ => {}
            },
            View::Languages(set) => self.start_editor(Field::Languages(set), languages, cx.theme),
            _ => {}
        }
        Action::None
    }
    /// Whether `d` can be deleted here: only a dictionary in Verso's own
    /// folder. A downloaded pack's row links to Get dictionaries instead,
    /// and another folder's dictionary can only be turned off.
    pub(super) fn native(&self, d: &Dictionary) -> bool {
        self.sources.get(d.source).is_some_and(|s| s.native)
    }
    pub(super) fn pack(&self, d: &Dictionary) -> bool {
        self.sources.get(d.source).is_some_and(|s| s.downloads)
    }
    /// Asks before deleting this dictionary.
    pub(super) fn confirm_dictionary_delete(
        &mut self,
        set: String,
        dictionary: String,
        name: String,
        cx: &mut EventCx,
    ) {
        let message = cx.l10n.fmt("dicts-delete-dictionary-message", &[("name", name.into())]);
        self.confirm = Some(ConfirmDelete::new(
            cx.theme,
            self.screen,
            ConfirmTarget::Dictionary { set, dictionary },
            &*cx.l10n.t("dicts-delete-dictionary-title"),
            message,
            cx.l10n,
        ));
    }
    /// Turns a set's dictionary on (it becomes the last numbered one) or off.
    pub(super) fn toggle(&mut self, index: usize, cx: &mut EventCx) {
        let (View::Set(set), Some(item)) = (self.view.clone(), self.dictionaries.get(index)) else { return };
        let edit = Edit::Disabled { set, dictionary: item.id().into(), disabled: !item.disabled() };
        self.apply(edit, cx);
        self.layout(cx.theme);
    }
    /// Moves a numbered dictionary one place and keeps it in view.
    pub(super) fn shift(&mut self, index: usize, up: bool, cx: &mut EventCx) {
        let (View::Set(set), Some(item)) = (self.view.clone(), self.dictionaries.get(index)) else { return };
        let dictionary = item.id().to_owned();
        let Some(position) = self.move_target(&dictionary, up) else {
            cx.toast(cx.l10n.t("dicts-move-error"), None);
            return;
        };
        self.apply(Edit::MoveDictionary { set, dictionary: dictionary.clone(), position }, cx);
        self.layout(cx.theme);
        if let Some(moved) = self.dictionaries.iter().position(|d| d.id() == dictionary) {
            self.list.page = self.list.paging().page_of(moved);
            self.pager.set(self.list.page, self.list.paging().pages());
        }
    }
    pub(super) fn language_choices(&self) -> Vec<(String, String)> {
        // English and Russian first, the languages Verso has its own word forms for.
        let first = ["en", "ru"];
        let label = |code: &str| crate::screens::format::language_label(code, self.l10n).into_owned();
        let mut rest: Vec<_> = all_languages()
            .filter(|(code, _)| !first.contains(code))
            .map(|(code, _)| (code.to_owned(), label(code)))
            .collect();
        // By name in the interface language.
        rest.sort_by_cached_key(|(_, name)| name.to_lowercase());
        let mut choices: Vec<_> = first.iter().map(|code| ((*code).to_owned(), label(code))).collect();
        choices.extend(rest);
        if let Some(set) = self.current_set() {
            for code in &set.languages {
                if !choices.iter().any(|(c, _)| c == code) {
                    choices.push((code.clone(), code.clone()));
                }
            }
        }
        choices
    }
    pub(super) fn save_card_text_size(&mut self, size: TextSize, cx: &mut EventCx) {
        if let Err(e) = self.store.update_settings(|settings| settings.dictionary_size_pt = size.fixed) {
            log::error!("saving the lookup text size: {e:#}");
            cx.toast(cx.l10n.t("dicts-save-setting-error"), None);
            // Back to what is saved.
            self.layout(cx.theme);
        }
        cx.redraw();
    }
    pub(super) fn row(&mut self, index: usize, cx: &mut EventCx) -> Action {
        match self.view.clone() {
            View::Sets => match self.sets_rows().get(index) {
                Some(SetsRow::Set(i)) => self.open(View::Set(self.sets[*i].id.clone()), cx.theme),
                Some(SetsRow::WordForms) => self.open(View::WordForms, cx.theme),
                Some(SetsRow::Card) => self.open(View::Card, cx.theme),
                Some(SetsRow::Heading(_)) | None => {}
            },
            View::WordForms => {
                let Some(forms) = self.word_forms.get(index) else { return Action::None };
                if let Some(module) = self.offered(forms) {
                    self.install = Some(ModuleSheet::new(cx.theme, self.screen, module.clone(), false, None, cx.l10n));
                    return Action::None;
                }
                let text = word_forms_details(forms, cx.l10n);
                let name = crate::screens::format::language_name(&forms.language, cx.l10n).into_owned();
                let title = cx.l10n.fmt("dicts-wordforms-details-title", &[("language", name.into())]);
                self.details = Some(Details::from_text(cx.theme, self.screen, &title, text));
            }
            View::Set(set) => self.open(View::Dictionary(set, self.dictionaries[index].id().into()), cx.theme),
            View::Card => {
                if let Err(e) = self
                    .store
                    .update_settings(|settings| settings.dictionary_at_bottom = !settings.dictionary_at_bottom)
                {
                    log::error!("saving the lookup card placement: {e:#}");
                    cx.toast(cx.l10n.t("dicts-save-setting-error"), None);
                }
                self.layout(cx.theme);
            }
            View::Languages(set) => {
                let code = self.language_choices()[index].0.clone();
                let Some(mut languages) = self.current_set().map(|s| s.languages.clone()) else { return Action::None };
                if languages.contains(&code) {
                    languages.retain(|l| l != &code);
                } else {
                    languages.push(code);
                }
                self.edit(Edit::Languages { set, languages });
                self.layout(cx.theme);
            }
            View::Dictionary(set, dictionary) => {
                let d = match self.dictionary() {
                    Some(Item::Found(d)) => d,
                    Some(Item::Missing { id, .. }) => {
                        if index == 1 {
                            self.edit(Edit::Forget { set: set.clone(), dictionary });
                            self.view = View::Set(set);
                            self.layout(cx.theme);
                        } else {
                            let text = format!("{id}\n\n{}", cx.l10n.t("dicts-missing-details"));
                            self.details = Some(Details::from_text(
                                cx.theme,
                                self.screen,
                                &cx.l10n.t("dicts-missing-title"),
                                text,
                            ));
                        }
                        return Action::None;
                    }
                    None => return Action::None,
                };
                let edit = match index {
                    0 => {
                        let error_line = match &d.error {
                            None => cx.l10n.t("dicts-no-read-error").into_owned(),
                            Some(e) => format!("{}\n{e}", cx.l10n.t("dicts-detail-read-error")),
                        };
                        let mut text = format!(
                            "{}\n\n{}\n{}\n\n{}\n{}\n\n{}",
                            d.name,
                            cx.l10n.t("dicts-detail-source"),
                            d.location(&self.sources),
                            cx.l10n.t("dicts-detail-source-path"),
                            d.path.display(),
                            error_line,
                        );
                        if let Some(pack) = self.downloaded_pack(d) {
                            let from = cx.l10n.fmt("dicts-detail-from-pack", &[("name", pack.name.as_str().into())]);
                            text.push_str(&format!("\n\n{from}\n\n{}", credits(&pack, cx.l10n)));
                        }
                        self.details =
                            Some(Details::from_text(cx.theme, self.screen, &cx.l10n.t("dicts-details-title"), text));
                        return Action::None;
                    }
                    1 => Edit::Disabled { set, dictionary, disabled: !d.disabled },
                    2 => {
                        self.track(self.worker.retry(&set, &dictionary));
                        self.pending = true;
                        self.layout(cx.theme);
                        return Action::None;
                    }
                    3 => {
                        if self.pack(d) {
                            self.returning = true;
                            let store = self.store.clone();
                            return Action::Push(Box::new(GetDictionaries::new(
                                cx.theme,
                                self.screen,
                                store,
                                self.waker.clone(),
                            )));
                        }
                        if self.native(d) {
                            self.confirm_dictionary_delete(set, dictionary, d.name.clone(), cx);
                        }
                        return Action::None;
                    }
                    _ => return Action::None,
                };
                self.edit(edit);
                self.layout(cx.theme);
            }
        }
        Action::None
    }
}
