//! Asking, the chain of looked-up words and choosing. Asking: `submit`,
//! `repeat`, `look_up_word`, `show_tab`, `stop_typing`, `reset_layout`,
//! `forget_dictionary`. The chain: `push_history`, `go_back`. Replies:
//! `take_reply`, `receive`. The online tabs' chooser: `choose_match`,
//! `choose_edition`, `choose_source`, `choose_target`, `choose_provider`,
//! `chosen`, `forget_translations`, `open_match`, `show_new_reply`,
//! `target_rows`. Dictionaries: `choose`, `cycle`, `open_picker`,
//! `refresh_picker`.
use super::*;
use content::same_query;

const FIRST_DRAW_WAIT: std::time::Duration = std::time::Duration::from_millis(12);
/// Earlier lookups Back can return to in a chain of looked-up words.
const HISTORY: usize = 24;
/// The most recent of them keep their reply, so Back shows them at once.
const CACHED: usize = 6;

impl Lookup {
    /// Looks up the field's text. A different word is a step in the chain,
    /// which Back returns from.
    pub(super) fn submit(&mut self, rescan: bool) {
        let query = self.field.value().to_owned();
        let changed = !same_query(&query, &self.query);
        if changed {
            self.push_history();
            // Typed: no longer the word on the page.
            self.context = None;
        }
        self.query = query;
        if self.on_dictionary() {
            self.repeat(rescan);
            return;
        }
        if changed {
            self.forget_dictionary();
            self.reset_layout();
        } else if self.tabs.error().is_some() {
            self.tabs.retry();
            self.reset_layout();
        }
        self.stop_typing();
        self.ask_online();
    }
    /// Asks the online tab shown about the text shown.
    fn ask_online(&mut self) {
        let query = self.shown_query().to_owned();
        self.tabs.ask(&query);
    }
    /// The shown match's text is no longer `before` (a reply, or another
    /// dictionary, matched a longer or shorter span): the online tabs'
    /// answers were about the old text.
    fn requery(&mut self, before: &str) {
        if self.shown_query() == before {
            return;
        }
        self.tabs.take_replies();
        if !self.on_dictionary() {
            self.reset_layout();
            self.ask_online();
        }
    }
    pub(super) fn stop_typing(&mut self) {
        self.field.focused = false;
        self.keyboard.visible = false;
    }
    /// The content changed: it's laid out again, from its first page.
    fn reset_layout(&mut self) {
        self.pages = None;
        self.list = None;
        self.layout_error = None;
        self.text_height = None;
        self.restore_at = None;
        self.size_anchor = None;
        self.pager.set(0, 1);
        self.pager.incomplete = true;
    }
    /// Lays the text out at `size`, on the page with the text now shown.
    /// False when it already has that size.
    pub fn set_text_size(&mut self, size: TextSize) -> bool {
        if size == self.text_size {
            return false;
        }
        let relayout = size.pt() != self.text_size.pt() && self.list.is_none();
        self.text_size = size;
        if let Some(row) = &mut self.size_row {
            row.set(size);
        }
        if relayout {
            let shown = || self.pages.as_ref().and_then(|p| p.page_start(self.pager.page));
            let at = self.size_anchor.or_else(shown);
            self.word_press = None;
            self.reset_layout();
            (self.size_anchor, self.restore_at) = (at, at);
        }
        true
    }
    /// The dictionaries haven't been asked for this word; they are once
    /// their tab shows.
    fn forget_dictionary(&mut self) {
        if self.asked && (self.pending || !self.complete) {
            self.worker.cancel();
        }
        self.asked = false;
        self.pending = true;
        self.complete = false;
        self.matches.clear();
        self.selected = None;
        self.preparing = None;
    }
    pub(super) fn show_tab(&mut self, tab: Tab) {
        let left = self.tabs.current();
        if tab == left {
            return;
        }
        // A tab left before it was laid out again still has its page to show.
        self.tab_pages[left.index()] = self.restore_page.unwrap_or(self.pager.page);
        self.tabs.show(tab);
        self.picker = None;
        self.chooser = None;
        self.word_press = None;
        self.folded = false;
        self.reset_layout();
        self.restore_page = Some(self.tab_pages[tab.index()]);
        if tab == Tab::Dictionary && !self.asked {
            self.repeat(false);
        }
        self.ask_online();
    }
    /// Looks up a word tapped in the definition, in `context` (the clusters
    /// or words around it), unless it is the word shown: the shown match's
    /// text, or the query without one.
    pub(super) fn look_up_word(&mut self, query: String, context: Option<ContextWindow>) {
        if same_query(&query, self.shown_query()) {
            return;
        }
        self.push_history();
        self.field.edit(&TextInput::Clear);
        self.field.edit(&TextInput::Insert(query.clone()));
        self.query = query;
        self.context = context;
        self.repeat(false);
    }
    /// Remembers the current lookup before the chain moves on, with its
    /// reply when finished. Only the newest `CACHED` visits keep theirs.
    fn push_history(&mut self) {
        let snapshot = (self.asked && self.complete && !self.pending).then(|| {
            Box::new(Snapshot {
                revision: self.revision,
                matches: self.matches.clone(),
                state: self.state.clone(),
                active_set: self.active_set.clone(),
                set_known: self.set_known,
            })
        });
        let tab = self.tabs.current();
        let mut pages = std::mem::take(&mut self.tab_pages);
        pages[tab.index()] = self.restore_page.take().unwrap_or(self.pager.page);
        self.history.push(Visit {
            query: self.query.clone(),
            tab,
            pages,
            selected: self.selected.clone(),
            context: self.context.clone(),
            snapshot,
            online: self.tabs.take_replies(),
        });
        self.folded = false;
        if self.history.len() > HISTORY {
            self.history.remove(0);
        }
        let mut cached = self.history.iter().filter(|v| v.snapshot.is_some()).count();
        let mut online = self.history.iter().filter(|v| !v.online.is_empty()).count();
        for visit in &mut self.history {
            if cached > CACHED && visit.snapshot.take().is_some() {
                cached -= 1;
            }
            if online > CACHED && !visit.online.is_empty() {
                visit.online = Replies::default();
                online -= 1;
            }
        }
    }
    /// Returns to the previous word of the chain: at once from its kept
    /// reply while the dictionaries are unchanged, otherwise by asking again
    /// for the same dictionary and page.
    pub(super) fn go_back(&mut self) {
        let Some(visit) = self.history.pop() else { return };
        // A reply still coming is for the word being left.
        self.forget_dictionary();
        self.tabs.restore(visit.tab, visit.online);
        self.folded = false;
        self.word_press = None;
        self.picker = None;
        self.chooser = None;
        self.field.edit(&TextInput::Clear);
        self.field.edit(&TextInput::Insert(one_line(&visit.query)));
        self.query = visit.query;
        self.context = visit.context;
        self.tab_pages = visit.pages;
        self.restore_page = Some(visit.pages[visit.tab.index()]);
        self.reset_layout();
        self.stop_typing();
        match visit.snapshot.filter(|s| s.revision == self.worker.revision()) {
            Some(s) => {
                let s = *s;
                self.revision = s.revision;
                self.matches = s.matches;
                self.state = s.state;
                self.active_set = s.active_set;
                self.set_known = s.set_known;
                self.selected = visit.selected;
                self.asked = true;
                self.pending = false;
                self.complete = true;
                self.first_frame = false;
                self.session_live = false;
            }
            // Asked again only if it shows.
            None if visit.tab != Tab::Dictionary => {}
            None => {
                self.repeat(false);
                if let Some(dictionary) = visit.selected {
                    // Opening queues behind the search, in its session.
                    self.worker.open(&dictionary);
                    self.selected = Some(dictionary);
                }
            }
        }
        self.ask_online();
    }
    /// Runs the last submitted query again, leaving any unsubmitted field edit.
    pub(super) fn repeat(&mut self, rescan: bool) {
        self.request =
            self.worker.lookup_context(self.query.clone(), rescan, self.selection.clone(), self.context.clone());
        self.session_live = true;
        self.asked = true;
        self.pending = true;
        self.complete = false;
        self.first_frame = true;
        self.matches.clear();
        self.selected = None;
        self.preparing = None;
        self.revision = self.worker.revision();
        if self.on_dictionary() {
            self.reset_layout();
            self.stop_typing();
        }
    }
    /// Consumes the worker's reply for the current request. `drawing` lets the
    /// first frame of a request wait briefly for it.
    pub(super) fn take_reply(&mut self, t: &Theme, drawing: bool) -> bool {
        if !self.asked {
            return false;
        }
        if self.revision != self.worker.revision() || self.returning && !self.complete {
            self.repeat(false);
        }
        self.returning = false;
        let first_frame = drawing && self.on_dictionary() && std::mem::take(&mut self.first_frame);
        // Also after choosing another dictionary: its definition is usually
        // here within the wait, which saves showing "Looking up…" first.
        let reply = if first_frame && self.pending && self.pages.is_none() {
            self.worker.receive_wait(FIRST_DRAW_WAIT)
        } else {
            self.worker.receive()
        };
        if let Some(reply) = reply
            && reply.id == self.request
        {
            self.complete = reply.complete;
            self.preparing = reply.preparing;
            self.catalog = reply.dictionaries;
            self.sources = reply.sources;
            self.warnings = reply.warnings;
            self.warnings.extend(
                self.catalog
                    .iter()
                    .filter(|d| !d.disabled)
                    .filter_map(|d| d.error.clone().map(crate::dictionary::worker::Warning::Plain)),
            );
            self.active_set = reply.active_set;
            self.set_known = true;
            // A final count must never replace a dictionary selected since the
            // first publication, or throw away its pagination/page. A chosen
            // dictionary the finished search no longer has (Back after a
            // rescan) gives way to the worker's choice.
            let gone = self
                .selected
                .as_ref()
                .is_some_and(|s| reply.complete && !reply.matches.iter().any(|m| &m.dictionary == s));
            let before = self.shown_query().to_owned();
            self.matches = reply.matches;
            self.sets = reply.sets;
            if (self.selected.is_none() || self.selected == reply.selected || gone)
                && let Some(state) = reply.state
            {
                // Within a request a dictionary's definition is rendered
                // once, so a later reply for the shown one carries the same
                // state: it isn't compared deeply.
                let shown = self.selected == reply.selected && matches!(&self.state, State::Definition { .. });
                let changed = self.pending || self.selected != reply.selected || !shown && self.state != state;
                self.pending = !self.complete && !matches!(&state, State::Definition { .. });
                self.selected = reply.selected;
                self.state = state;
                if changed && self.on_dictionary() {
                    self.reset_layout();
                }
            }
            if let Some(error) = reply.save_error {
                self.pending_save_error = Some(error);
            }
            self.requery(&before);
            self.refresh_picker(t);
            true
        } else {
            false
        }
    }
    pub fn receive(&mut self, cx: &mut EventCx) {
        if self.take_reply(cx.theme, false) {
            cx.redraw();
        }
        if self.tabs.receive() {
            self.reset_layout();
            cx.redraw();
        }
        if let Some(error) = self.pending_save_error.take() {
            log::warn!("dictionary preferences: {}", error.text(crate::i18n::L10n::english()));
            cx.toast(cx.l10n.t("lookup-save-prefs-error"), None);
        }
    }
    pub(super) fn choose_match(&mut self) {
        let found = self.tabs.wikipedia();
        let current = self.l10n.t("lookup-match-current");
        let rows =
            found.matches().iter().enumerate().map(|(i, hit)| {
                Wikipedia::row(hit).value(if found.opened() == Some(i) { current.as_ref() } else { "" })
            });
        self.chooser = Some((Choosing::Match, Chooser::new(rows.collect(), self.l10n)));
    }
    /// The likely ones first: the book's, the one in use and English.
    pub(super) fn choose_edition(&mut self) {
        let languages = self.tabs.languages();
        let mut editions: Vec<Edition> = Vec::new();
        let label = |e: Edition| crate::screens::format::language_label(e.code(), self.l10n).into_owned();
        // The rest by name in the interface language.
        let mut all = Edition::all();
        all.sort_by_cached_key(|&e| label(e).to_lowercase());
        for edition in languages.book.into_iter().chain([languages.wikipedia, Edition::ENGLISH]).chain(all) {
            if !editions.contains(&edition) {
                editions.push(edition);
            }
        }
        let chosen = self.l10n.t("lookup-choice-chosen");
        let this_book = self.l10n.t("lookup-choice-this-book");
        let rows = editions.iter().map(|&edition| {
            Row::new(label(edition)).value(if edition == languages.wikipedia {
                chosen.as_ref()
            } else if languages.book == Some(edition) {
                this_book.as_ref()
            } else {
                ""
            })
        });
        let chooser = Chooser::new(rows.collect(), self.l10n);
        self.chooser = Some((Choosing::Edition(editions), chooser));
    }
    pub(super) fn choose_source(&mut self) {
        let languages = self.tabs.languages();
        let sources = translate::sources(languages, self.tabs.translate().detected());
        let auto = self.l10n.t("lookup-translate-detect-auto");
        let chosen = self.l10n.t("lookup-choice-chosen");
        let this_book = self.l10n.t("lookup-choice-this-book");
        let rows = sources.iter().map(|&source| {
            let label = source.map_or(auto.clone(), |code| crate::screens::format::language_label(code, self.l10n));
            Row::new(label).value(if source == languages.source {
                chosen.as_ref()
            } else if source.is_some() && source == languages.written {
                this_book.as_ref()
            } else {
                ""
            })
        });
        let chooser = Chooser::new(rows.collect(), self.l10n);
        self.chooser = Some((Choosing::Source(sources), chooser));
    }
    pub(super) fn choose_target(&mut self) {
        let languages = self.tabs.languages();
        let chooser = Chooser::new(target_rows(languages, self.l10n), self.l10n);
        self.chooser = Some((Choosing::Target(translate::targets(languages)), chooser));
    }
    pub(super) fn choose_provider(&mut self) {
        let chooser = Chooser::new(translate::provider_rows(self.tabs.languages(), self.l10n), self.l10n);
        self.chooser = Some((Choosing::Provider, chooser));
    }
    pub(super) fn chosen(&mut self, choosing: Choosing, row: usize) -> Option<LookupEvent> {
        match choosing {
            Choosing::Match => {
                self.open_match(row);
                None
            }
            Choosing::Edition(editions) => {
                let edition = editions[row];
                if edition == self.tabs.languages().wikipedia {
                    return None;
                }
                self.tabs.set_edition(edition);
                // The chain's earlier articles are in the other language.
                for visit in &mut self.history {
                    visit.online.forget_wikipedia();
                    visit.pages[Tab::Wikipedia.index()] = 0;
                }
                self.show_new_reply();
                Some(LookupEvent::Edition(edition))
            }
            Choosing::Source(sources) => {
                if sources[row] != self.tabs.languages().source {
                    self.tabs.set_source(sources[row]);
                    self.forget_translations();
                }
                None
            }
            Choosing::Target(targets) => {
                if self.tabs.languages().target == Some(targets[row]) {
                    return None;
                }
                self.tabs.set_target(targets[row]);
                self.forget_translations();
                Some(LookupEvent::Target(targets[row]))
            }
            Choosing::Provider => {
                let provider = Provider::ALL[row];
                if self.tabs.languages().provider == provider {
                    return None;
                }
                self.tabs.set_provider(provider);
                self.forget_translations();
                Some(LookupEvent::Provider(provider))
            }
        }
    }
    /// The chain's earlier translations are between other languages.
    fn forget_translations(&mut self) {
        for visit in &mut self.history {
            visit.online.forget_translation();
            visit.pages[Tab::Translate.index()] = 0;
        }
        self.show_new_reply();
    }
    pub(super) fn open_match(&mut self, index: usize) {
        if self.tabs.open_match(index) {
            self.show_new_reply();
        }
    }
    /// The online tab has something else to show, which may have to be asked
    /// for first.
    pub(super) fn show_new_reply(&mut self) {
        self.restore_page = None;
        self.reset_layout();
        self.ask_online();
    }
    pub(super) fn choose(&mut self, index: usize) {
        let Some(matched) = self.matches.get(index) else { return };
        if self.selected.as_ref() == Some(&matched.dictionary) {
            return;
        }
        let dictionary = matched.dictionary.clone();
        if !self.session_live {
            // Back showed a kept reply; the worker's session is another word.
            self.request =
                self.worker.lookup_context(self.query.clone(), false, self.selection.clone(), self.context.clone());
            self.session_live = true;
            self.complete = false;
            self.revision = self.worker.revision();
        }
        self.worker.open(&dictionary);
        let before = self.shown_query().to_owned();
        self.selected = Some(dictionary);
        self.requery(&before);
        self.restore_page = None;
        self.pending = true;
        self.first_frame = true;
        self.reset_layout();
    }
    pub(super) fn cycle(&mut self, delta: isize) {
        let current = self.matches.iter().position(|m| Some(&m.dictionary) == self.selected.as_ref()).unwrap_or(0);
        let target = current as isize + delta;
        if target >= 0 {
            self.choose(target as usize);
        }
    }
    pub(super) fn open_picker(&mut self, t: &Theme) {
        self.picker = Some(DictionaryPicker::new(self.l10n));
        // Placed first: the rows' pages depend on the list's height.
        self.place(t);
        self.refresh_picker(t);
    }
    pub(super) fn refresh_picker(&mut self, _t: &Theme) {
        let Some(sets) = self.picker.as_ref().map(|p| p.sets) else { return };
        let l10n = self.l10n;
        let rows = if sets {
            let chosen = l10n.t("lookup-choice-chosen");
            self.sets
                .iter()
                .map(|s| {
                    Row::new(set_display_name(s, l10n))
                        .sub(if s.languages.is_empty() {
                            l10n.t("lookup-picker-no-languages").into_owned()
                        } else {
                            s.languages.join(", ")
                        })
                        .value(if self.selection.book_set.as_ref() == Some(&s.id) { chosen.as_ref() } else { "" })
                })
                .collect()
        } else {
            let current = l10n.t("lookup-dict-current");
            self.matches
                .iter()
                .map(|m| {
                    let name = self
                        .catalog
                        .iter()
                        .find(|d| d.id == m.dictionary)
                        .map_or_else(|| m.dictionary.clone(), |d| self.title(d));
                    let headwords = crate::gfx::isolate_bidi(&m.headwords().join(", ")).into_owned();
                    let label = match m.hits.forms {
                        Some(_) if m.hits.parts => {
                            l10n.fmt("lookup-match-parts", &[("headwords", headwords.as_str().into())])
                        }
                        Some(_) => l10n.fmt("lookup-match-base-form", &[("headwords", headwords.as_str().into())]),
                        None => headwords,
                    };
                    let entries = l10n.count("lookup-entry-count", m.hits.records.len());
                    Row::new(name)
                        .sub(format!("{label} · {entries}"))
                        .value(if self.selected.as_ref() == Some(&m.dictionary) { current.as_ref() } else { "" })
                })
                .collect()
        };
        let default_name = l10n.t("dicts-set-default");
        let set_name = self
            .sets
            .iter()
            .find(|s| s.id == self.active_set)
            .map(|s| set_display_name(s, l10n))
            .unwrap_or(default_name);
        if let Some(p) = &mut self.picker {
            p.set_rows(rows, &set_name, l10n);
        }
    }
}

pub(super) fn target_rows(languages: &Languages, l10n: L10n) -> Vec<Row> {
    let chosen = l10n.t("lookup-choice-chosen");
    let this_book = l10n.t("lookup-choice-this-book");
    let row = |code: &'static str| {
        Row::new(crate::screens::format::language_label(code, l10n)).value(if languages.target == Some(code) {
            chosen.as_ref()
        } else if languages.written == Some(code) {
            this_book.as_ref()
        } else {
            ""
        })
    };
    translate::targets(languages).into_iter().map(row).collect()
}
