//! Opening the screen, the worker requests and finding rows in its state.

use super::*;

/// The lookup card's text size as saved.
pub(super) fn card_text_size(store: &Store) -> TextSize {
    let settings = store.settings();
    TextSize { fixed: settings.dictionary_size_pt, automatic: settings.typography.companion_pt() }
}

impl Dictionaries {
    /// `set` opens that set directly (from a lookup); Back then shows all sets.
    pub fn new(t: &Theme, screen: Rect, store: Store, waker: Waker, set: Option<&str>) -> Self {
        let l10n = store.l10n();
        let worker = Worker::new(store.clone(), waker.clone());
        let request = worker.catalog_in(set.unwrap_or(DEFAULT), false);
        let size_row = SizeRow::new(card_text_size(&store), t, l10n);
        let mut this = Self {
            store,
            waker,
            worker,
            l10n,
            screen,
            top: TopBar::new(l10n.t("dicts-title"), true),
            view: set.map_or(View::Sets, |id| View::Set(id.into())),
            sets: vec![],
            dictionaries: vec![],
            unprepared: vec![],
            sources: vec![],
            warnings: vec![],
            word_forms: vec![],
            offer: None,
            install: None,
            request,
            delete_request: None,
            deleting: None,
            pending: true,
            returning: false,
            list: List::new(vec![]),
            list_rect: Rect::default(),
            pager: Pager::new(1),
            toolbar: vec![],
            rescan: Button::new(l10n.t("dicts-rescan"), ButtonKind::Secondary),
            folders: Button::new(l10n.t("dicts-folders"), ButtonKind::Secondary),
            note: Rect::default(),
            size_row,
            size_caption: Rect::default(),
            size_hint: Rect::default(),
            details: None,
            editor: None,
            confirm: None,
        };
        this.layout(t);
        this
    }
    pub(super) fn set_id(&self) -> &str {
        match &self.view {
            View::Sets | View::WordForms | View::Card => DEFAULT,
            View::Set(id) | View::Languages(id) | View::Dictionary(id, _) => id,
        }
    }
    pub(super) fn current_set(&self) -> Option<&Set> {
        self.sets.iter().find(|s| s.id == self.set_id())
    }
    pub(super) fn dictionary_index(&self) -> Option<usize> {
        let View::Dictionary(_, id) = &self.view else { return None };
        self.dictionaries.iter().position(|d| d.id() == id)
    }
    pub(super) fn dictionary(&self) -> Option<&Item> {
        self.dictionary_index().map(|i| &self.dictionaries[i])
    }
    /// The durable position of the visible neighbour, which also counts
    /// dictionaries that are temporarily missing.
    pub(super) fn move_target(&self, dictionary: &str, up: bool) -> Option<usize> {
        let visible = self.dictionaries.iter().position(|d| d.id() == dictionary)?;
        let neighbor = if up { visible.checked_sub(1)? } else { visible + 1 };
        let neighbor = self.dictionaries.get(neighbor)?.id();
        self.current_set()?.dictionaries.iter().position(|p| p.id == *neighbor)
    }
    /// Leave views whose set or dictionary disappeared, e.g. after a rescan.
    /// `quiet` after a delete: the screen already knows the page went away
    /// because this dictionary was deleted, so no "unavailable" toast.
    pub(super) fn settle_view(&mut self, cx: &mut EventCx, quiet: bool) {
        let view = match &self.view {
            View::Sets | View::WordForms | View::Card => return,
            View::Set(set) | View::Languages(set) | View::Dictionary(set, _)
                if !self.sets.iter().any(|s| s.id == *set) =>
            {
                View::Sets
            }
            View::Dictionary(set, _) if self.dictionary_index().is_none() => {
                if !quiet {
                    cx.toast(cx.l10n.t("dicts-unavailable"), None);
                }
                View::Set(set.clone())
            }
            _ => return,
        };
        self.view = view;
        self.list.page = 0;
    }
    pub(super) fn catalog(&mut self, rescan: bool) {
        let request = self.worker.catalog_in(self.set_id(), rescan);
        self.track(request);
        self.pending = true;
    }
    pub(super) fn edit(&mut self, edit: Edit) {
        let request = self.worker.edit(edit);
        self.track(request);
        self.pending = true;
    }
    /// Records the newest request. Sending one never clears a running
    /// delete: the worker handles commands in order, so a reply with an id
    /// at or after the delete's reflects the finished delete and is where
    /// the deleting state ends.
    pub(super) fn track(&mut self, request: u64) {
        self.request = request;
    }
    /// Starts deleting the dictionary named in `view`; the row shows it until
    /// a reply with an id at or after the delete's arrives.
    pub(super) fn delete_dictionary(&mut self, set: String, dictionary: String) {
        let request = self.worker.delete(&set, &dictionary);
        self.delete_request = Some(request);
        self.deleting = Some(dictionary);
        self.track(request);
        self.pending = true;
    }
    /// Applies an on/off or order change here first, so the list answers
    /// each tap at once, then saves it through the worker. Rows stay enabled
    /// meanwhile: the worker applies edits in order and its reply to the
    /// latest one replaces this state.
    pub(super) fn apply(&mut self, edit: Edit, cx: &mut EventCx) {
        let mut preferences = Preferences { sets: self.sets.clone() };
        if let Err(error) = preferences.edit(edit.clone()) {
            cx.toast(error.to_string(), None);
            return;
        }
        self.sets = preferences.sets;
        if let Edit::Disabled { dictionary, disabled, .. } = &edit
            && let Some(item) = self.dictionaries.iter_mut().find(|d| d.id() == dictionary)
        {
            item.set_disabled(*disabled);
        }
        let set = self.set_id().to_owned();
        self.order_items(&set);
        self.track(self.worker.edit(edit));
    }
    /// Sorts the rows by their saved place in `set`.
    pub(super) fn order_items(&mut self, set: &str) {
        let Some(set) = self.sets.iter().find(|s| s.id == set) else { return };
        let position = |id: &str| set.dictionaries.iter().position(|p| p.id == id).unwrap_or(usize::MAX);
        self.dictionaries.sort_by_key(|d| position(d.id()));
    }
}
