//! Selection and lookup glue: `selection_context`, `selected_rect`,
//! `handle_cover`, `selection_released` and `open_passage_actions` for the
//! selection; `lookup` opens the card and `fit_selection` resizes the
//! selection to its match, with `dictionary_service`,
//! `dictionary_selection`, `online_languages` and `save_choice`.
use super::*;

impl Reader {
    pub(super) fn dictionary_service(&mut self) -> &Rc<crate::dictionary::worker::Worker> {
        self.dictionary.get_or_insert_with(|| {
            Rc::new(crate::dictionary::worker::Worker::new(self.store.clone(), self.worker.waker()))
        })
    }
    /// The book's dictionary set choice and language, for lookups and the
    /// warm-up.
    pub(super) fn dictionary_selection(&self, state: &crate::store::BookState) -> crate::dictionary::sets::Selection {
        crate::dictionary::sets::Selection { book_set: state.dictionary_set.clone(), language: self.book_language() }
    }
    /// Saves something chosen in the lookup card with the book, through the
    /// position FIFO like every write about it, and waits so a failure can
    /// be shown and the next card reads it back.
    pub(super) fn save_choice(&mut self, choice: crate::store::position::Choice) -> anyhow::Result<()> {
        self.persistence.save_choice(choice)
    }
    /// The overlay drawn over the selection, which hides the handles of lines
    /// under it.
    pub(super) fn handle_cover(&self, t: &Theme) -> Option<Rect> {
        match &self.overlay {
            Overlay::Lookup(lookup) => Some(lookup.rect(t)),
            Overlay::SelectionActions(bar) => Some(bar.bounds(t)),
            _ => None,
        }
    }

    /// Where the selection is on the page: the box around its rectangles.
    fn selected_rect(&self) -> Option<Rect> {
        self.selection.selected.as_ref().and_then(|s| s.rects.iter().copied().reduce(|a, b| a.union(&b)))
    }
    /// What the lookup card's online tabs look things up in.
    pub(super) fn online_languages(&self, state: &crate::store::BookState, settings: &Settings) -> Languages {
        use crate::online::{translate, wikipedia::Edition};
        let chosen = state.wikipedia_language.as_deref();
        let language = self.book_language();
        let book = Edition::for_language(&language);
        let wikipedia = chosen.and_then(Edition::for_language).or(book);
        Languages {
            wikipedia: wikipedia.unwrap_or(Edition::ENGLISH),
            book,
            source: None,
            target: settings.translate_language.as_deref().and_then(translate::language),
            written: translate::language(&language),
            provider: settings.translate_provider,
            deepl_api_key: settings.deepl_api_key.clone(),
        }
    }
    /// The lookup card's text size, for `settings` as saved.
    pub(super) fn lookup_text_size(&self, settings: &Settings) -> TextSize {
        TextSize { fixed: settings.dictionary_size_pt, automatic: self.settings.typography.companion_pt() }
    }
    /// Applies a size saved in Dictionaries, opened over the card.
    pub(super) fn sync_lookup_size(&mut self, saved: &Settings, cx: &mut EventCx) {
        let size = self.lookup_text_size(saved);
        if let Overlay::Lookup(lookup) = &mut self.overlay
            && lookup.set_text_size(size)
        {
            cx.redraw();
        }
    }
    pub(super) fn save_lookup_size(&self, pt: Option<i32>, cx: &mut EventCx) {
        if let Err(error) = self.store.update_settings(|settings| settings.dictionary_size_pt = pt) {
            log::error!("saving the lookup text size: {error:#}");
            cx.toast(cx.l10n.t("reader-save-lookup-text-size-error"), None);
        }
    }
    pub(in crate::screens) fn lookup(&mut self, query: &str, tab: Tab, cx: &mut EventCx) {
        self.dictionary_prepare_at = None;
        let service = self.dictionary_service().clone();
        let settings = self.store.settings();
        // Without the word, the card takes its place at the bottom.
        let word = if settings.dictionary_at_bottom { None } else { self.selected_rect() };
        let state = self.store.book(&self.id);
        let selection = self.dictionary_selection(&state);
        let languages = self.online_languages(&state, &settings);
        let tabs = Tabs::new(tab, self.store.online(), self.worker.waker(), languages, cx.l10n);
        let offer = self.store.updates().offer("wordforms-ru");
        // A long-pressed word (not a drag) comes with the units around it.
        let context = self.selection.selected.as_ref().and_then(|s| s.context.as_ref()).map(Into::into);
        let mut lookup =
            Lookup::in_context(query, context, service, cx.theme, self.screen, word, selection, tabs, cx.l10n)
                .with_keyboard_layouts(&settings.keyboard_layouts, cx.theme)
                .with_forms_offer(offer, cx.theme)
                .with_text_size(self.lookup_text_size(&settings));
        if settings.dictionary_expanded {
            lookup = lookup.expanded(cx.theme);
        }
        self.overlay = Overlay::Lookup(Box::new(lookup));
        cx.redraw();
    }
    /// Resizes the book's selection to the span the card's shown dictionary
    /// matched, which may be longer or shorter than the long-pressed word.
    pub(super) fn fit_selection(&mut self) {
        let Overlay::Lookup(lookup) = &self.overlay else { return };
        if let Some(units) = lookup.book_units()
            && let Some(context) = self.selection_context()
        {
            self.selection.fit(units, context, &self.worker);
        }
    }
    pub(super) fn selection_released(&mut self, cx: &mut EventCx) {
        if let Some(text) = self.selection.take_released() {
            if self.selection.extending {
                return;
            }
            if text.split_whitespace().count() == 1 && text.trim().chars().count() <= LONGEST_WORD {
                self.lookup(&text, Tab::Dictionary, cx);
            } else {
                self.open_passage_actions(cx);
            }
        }
    }
    /// The floating bar beside the selected passage; centred when its
    /// rectangles are unknown.
    pub(super) fn open_passage_actions(&mut self, cx: &mut EventCx) {
        let passage = self.selected_rect().unwrap_or_else(|| Rect::centered(self.screen.center(), 0, 0));
        let text = self.selection.selected.as_ref().map_or("", |s| s.text.as_str());
        let bar = SelectionActions::new(cx.theme, self.screen, passage, text, cx.l10n);
        self.overlay = Overlay::SelectionActions(Box::new(bar));
        cx.redraw();
    }
    /// The page text can be selected on; PDFs have no selection (or lookup).
    pub(super) fn selection_context(&self) -> Option<SelectionRequest> {
        if self.layout.busy() || self.pdf.is_some() {
            return None;
        }
        self.shown.as_ref().filter(|p| p.generation == self.cache.generation).map(|p| SelectionRequest {
            generation: p.generation,
            page: p.number,
            id: 0,
        })
    }
}
