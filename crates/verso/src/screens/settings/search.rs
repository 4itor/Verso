//! Settings search, opened from the list's 🔍.
//!
//! The index is a walk over the pages as they would show now
//! (`PageId::sections`): each category, its named rows, and the deeper
//! pages its links open (in the link's place, then their rows). So a new
//! setting is found as soon as it exists, and a row its page hides
//! (Developer without developer mode, the DeepL key with Google) isn't.
//! A row's name (its label, or a longer `Row::search` name) and keywords
//! are folded as in the library's search; every word typed must start a
//! word of them. Matches by name come first, then keyword-only ones, each
//! in page order. Under another language the walk runs again in English,
//! and each entry takes its English name (ranked as a name) and keywords,
//! so the English words of the user guide still find it.
//!
//! The screen: the field in the top bar, results below in one column (two
//! held sideways, where the keyboard leaves little height) and the
//! keyboard. Results follow `SEARCH_DEBOUNCE` after the last key, so a key
//! redraws only the field. Done hides the keyboard, and results that still
//! don't fit page. A result opens its page over the pages it's under, its
//! row marked; Back comes back here with the query kept.
use std::time::Instant;

use crate::geom::Rect;
use crate::gfx::HAlign;
use crate::i18n::L10n;
use crate::library::search::fold;
use crate::platform::TextInput;
use crate::screens::{Action, EventCx, RelayoutState, SEARCH_DEBOUNCE, Screen};
use crate::store::Store;
use crate::ui::gesture::Gesture;
use crate::ui::theme::{INK2, Theme};
use crate::ui::widget::DrawCx;
use crate::ui::widgets::{Keyboard, List, ListEvent, Pager, PagerEvent, TextField, TopBar, list};

use super::model::RowId;
use super::{Env, PageId, SettingsScreen};

/// The keyboard in the settings' layouts, its submit key Done.
fn keyboard(t: &Theme, screen: Rect, env: &Env) -> Keyboard {
    let mut keyboard = Keyboard::new(&env.store.settings().keyboard_layouts);
    keyboard.set_submit(env.store.l10n().t("action-done"));
    keyboard.place(screen, t);
    keyboard
}

/// One thing search finds: a page, or a row on one.
pub(super) struct Entry {
    /// The page it opens.
    pub(super) page: PageId,
    /// The row marked there; None for the page itself.
    pub(super) row: Option<RowId>,
    pub(super) name: String,
    /// Its value now: a page's summary, a row's option, switch or link value.
    value: Option<String>,
    /// The name's words, folded.
    words: Vec<String>,
    /// Its English name's words, under another language (`index`).
    english: Vec<String>,
    keywords: Vec<String>,
}

impl Entry {
    fn new(page: PageId, row: Option<RowId>, name: &str, value: Option<String>, keywords: &[String]) -> Self {
        Self {
            page,
            row,
            name: name.to_owned(),
            value,
            words: words(name),
            english: Vec::new(),
            keywords: keywords.iter().flat_map(|k| words(k)).collect(),
        }
    }

    /// The line under its name: the pages it's on, what the page holds, and
    /// its value. A page's own entry names its contents where the value
    /// alone would hide them (Interface, Lookup); for a row the path already
    /// says the page.
    pub(super) fn sub(&self, l10n: L10n) -> String {
        let mut path = self.page.path();
        // A page's own entry ("Interface") stops above itself, so it doesn't
        // repeat its name; a row's path keeps its page ("Display › Interface").
        if self.row.is_none() {
            path.pop();
        }
        let path = path.iter().map(|id| id.title(l10n)).collect::<Vec<_>>().join(" › ");
        let held = self.row.is_none().then(|| self.page.page_sub(l10n)).flatten();
        [Some(path).filter(|p| !p.is_empty()), held, self.value.clone()]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" · ")
    }

    /// 0 when every word of `query` starts a word of the name (or of the
    /// English name), 1 when it takes the keywords too, None when it doesn't
    /// match.
    fn rank(&self, query: &[&str]) -> Option<u8> {
        let starts = |words: &[String], q: &str| words.iter().any(|w| w.starts_with(q));
        if query.iter().all(|q| starts(&self.words, q)) || query.iter().all(|q| starts(&self.english, q)) {
            Some(0)
        } else if query.iter().all(|q| starts(&self.words, q) || starts(&self.english, q) || starts(&self.keywords, q))
        {
            Some(1)
        } else {
            None
        }
    }
}

/// `text`'s words, folded, split at anything but letters and digits; a
/// word with a hyphen is also there whole, so "wifi" finds "Wi-Fi".
fn words(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for part in fold(text).split_whitespace() {
        let pieces: Vec<&str> = part.split(|c: char| !c.is_alphanumeric()).filter(|p| !p.is_empty()).collect();
        if pieces.len() > 1 {
            out.push(pieces.concat());
        }
        out.extend(pieces.into_iter().map(str::to_owned));
    }
    out
}

/// Every category, page and named row, in page order.
pub(super) fn index(t: &Theme, screen: Rect, env: &Env) -> Vec<Entry> {
    let mut entries = walk(t, screen, env);
    if env.store.l10n() != L10n::english() {
        let english = Env { store: env.store.with_l10n(L10n::english()), ..env.clone() };
        let mut words: std::collections::HashMap<_, (Vec<String>, Vec<String>)> = Default::default();
        for entry in walk(t, screen, &english) {
            let (name, keywords) = words.entry((entry.page, entry.row)).or_default();
            name.extend(entry.words);
            keywords.extend(entry.keywords);
        }
        for entry in &mut entries {
            if let Some((name, keywords)) = words.get(&(entry.page, entry.row)) {
                entry.english.extend(name.iter().cloned());
                entry.keywords.extend(keywords.iter().cloned());
            }
        }
    }
    entries
}

/// `index` in the store's language only.
fn walk(t: &Theme, screen: Rect, env: &Env) -> Vec<Entry> {
    let mut entries = Vec::new();
    for id in PageId::CATEGORIES {
        entries.push(page_entry(id, &env.store));
        add_rows(id, t, screen, env, &mut entries);
    }
    entries
}

fn page_entry(id: PageId, store: &Store) -> Entry {
    let l10n = store.l10n();
    Entry::new(id, None, &id.title(l10n), Some(id.summary(store)), &id.keywords(l10n))
}

/// Page `id`'s rows, and the pages its links open with theirs. A page
/// under `id` whose link is hidden now (the sync server while sync is Off)
/// comes after them, so search still finds it.
fn add_rows(id: PageId, t: &Theme, screen: Rect, env: &Env, out: &mut Vec<Entry>) {
    let l10n = env.store.l10n();
    let mut linked = Vec::new();
    for row in id.sections(t, screen, env).iter().flat_map(|s| &s.rows) {
        if let Some(page) = row.opens {
            linked.push(page);
            out.push(page_entry(page, &env.store));
            add_rows(page, t, screen, env, out);
        } else if let Some(name) = row.search_name() {
            out.push(Entry::new(id, Some(row.id), name, row.current(l10n), &row.keywords));
        }
    }
    for page in PageId::ALL.into_iter().filter(|p| p.parent() == Some(id) && !linked.contains(p)) {
        out.push(page_entry(page, &env.store));
        add_rows(page, t, screen, env, out);
    }
}

/// The entries `query` finds, best first.
pub(super) fn find(index: &[Entry], query: &str) -> Vec<usize> {
    let folded = fold(query);
    let query: Vec<&str> = folded.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    if query.is_empty() {
        return Vec::new();
    }
    let mut found: Vec<(u8, usize)> =
        index.iter().enumerate().filter_map(|(i, entry)| Some((entry.rank(&query)?, i))).collect();
    found.sort_unstable();
    found.into_iter().map(|(_, i)| i).collect()
}

pub(super) struct SettingsSearch {
    top: TopBar,
    field: TextField,
    keyboard: Keyboard,
    env: Env,
    screen: Rect,
    index: Vec<Entry>,
    /// `Store::settings_saves` when the index was built.
    settings_seen: u64,
    /// What was typed when the results were found.
    query: String,
    results: Vec<usize>,
    /// When the results follow what's typed.
    debounce_at: Option<Instant>,
    /// One list per column, this page's results down the first.
    columns: Vec<List>,
    /// The rows a column holds.
    per: usize,
    /// `(start, per, columns)` for which `columns` was built; `None` when
    /// the index or results changed and rows must be rebuilt.
    rows_for: Option<(usize, usize, usize)>,
    pager: Pager,
    #[cfg(test)]
    row_rebuilds: usize,
}

impl SettingsSearch {
    /// Search for `query`; with none, the keyboard is up to type one.
    pub(super) fn new(t: &Theme, screen: Rect, env: Env, query: &str) -> Self {
        let mut top = TopBar::new("", true);
        top.place(screen, t);
        let mut field = TextField::new(env.store.l10n().t("settings-search-placeholder"));
        field.edit(&TextInput::Insert(query.to_owned()));
        // Where the title would be, to the right margin.
        let x = screen.x + t.margin + t.target - t.mm(1.0);
        let bar = top.rect();
        field.place(Rect::new(x, bar.center().y - t.target / 2, screen.right() - t.margin - x, t.target));
        let mut keyboard = keyboard(t, screen, &env);
        (keyboard.visible, field.focused) = (query.is_empty(), query.is_empty());
        let mut this = Self {
            top,
            field,
            keyboard,
            settings_seen: env.store.settings_saves(),
            index: index(t, screen, &env),
            env,
            screen,
            query: query.to_owned(),
            results: Vec::new(),
            debounce_at: None,
            columns: Vec::new(),
            per: 1,
            rows_for: None,
            pager: Pager::new(1),
            #[cfg(test)]
            row_rebuilds: 0,
        };
        this.results = find(&this.index, query);
        this.place(t);
        this
    }

    /// The index again, for settings changed since, and the results in it;
    /// the keyboard again when its layouts changed (Keyboard layouts is
    /// found from here).
    fn reindex(&mut self, t: &Theme) {
        self.settings_seen = self.env.store.settings_saves();
        let keyboard = keyboard(t, self.screen, &self.env);
        if keyboard.layouts() != self.keyboard.layouts() {
            let visible = self.keyboard.visible;
            self.keyboard = keyboard;
            self.keyboard.visible = visible;
        }
        self.index = index(t, self.screen, &self.env);
        self.results = find(&self.index, &self.query);
        self.rows_for = None;
        self.place(t);
    }

    /// The results for what's typed now.
    fn apply(&mut self, t: &Theme) {
        self.debounce_at = None;
        if self.field.value() != self.query {
            self.query = self.field.value().to_owned();
            self.results = find(&self.index, &self.query);
            self.pager.page = 0;
            self.rows_for = None;
            self.place(t);
        }
    }

    fn edit(&mut self, input: &TextInput, cx: &mut EventCx) {
        match input {
            TextInput::Submit | TextInput::Dismiss => {
                (self.keyboard.visible, self.field.focused) = (false, false);
                self.apply(cx.theme);
                self.place(cx.theme);
            }
            TextInput::Clear if self.field.edit(input) => self.apply(cx.theme),
            _ if self.field.edit(input) => self.debounce_at = Some(cx.now + SEARCH_DEBOUNCE),
            _ => {}
        }
        cx.redraw();
    }

    /// Rebuilds the column lists for `(start, per, columns)`.
    fn rebuild_rows(&mut self, start: usize, per: usize, columns: usize) {
        let l10n = self.env.store.l10n();
        self.columns = (0..columns)
            .map(|c| {
                let from = (start + c * per).min(self.results.len());
                let to = (from + per).min(self.results.len());
                let rows = self.results[from..to]
                    .iter()
                    .map(|&i| {
                        let entry = &self.index[i];
                        list::Row::new(entry.name.clone()).sub(entry.sub(l10n)).icon(entry.page.icon()).chevron()
                    })
                    .collect();
                List::new(rows)
            })
            .collect();
        self.rows_for = Some((start, per, columns));
        #[cfg(test)]
        {
            self.row_rebuilds += 1;
        }
    }

    /// Rows of `t.row2` between the top bar and the keyboard (or the bottom
    /// margin), in one column or two held sideways, and the pager below
    /// them when the keyboard is down and they don't fit. Rebuilds the
    /// column rows only when the shown slice changed or was invalidated.
    fn place(&mut self, t: &Theme) {
        let s = self.screen;
        let top = s.y + t.top_bar + t.mm(2.0);
        let bottom = if self.keyboard.visible { self.keyboard.rect().y } else { s.bottom() - t.margin };
        let columns = if s.w > s.h { 2 } else { 1 };
        let fit = |h: i32| (h / t.row2).max(1) as usize;
        let mut per = fit(bottom - top);
        let mut pages = 1;
        if !self.keyboard.visible && self.results.len() > per * columns {
            let pager_h = t.mm(11.0);
            per = fit(bottom - pager_h - top);
            pages = self.results.len().div_ceil(per * columns);
            self.pager.place(Rect::new(s.x + t.margin, bottom - pager_h, s.w - 2 * t.margin, pager_h), t);
        }
        self.pager.set(self.pager.page, pages);
        let area = Rect::new(s.x, top, s.w, per as i32 * t.row2);
        let (left, right) = area.split_left(area.w / 2);
        let rects = if columns == 2 { &[left, right][..] } else { &[area][..] };
        self.per = per;
        let start = self.pager.page * per * columns;
        if self.rows_for != Some((start, per, columns)) {
            self.rebuild_rows(start, per, columns);
        }
        for (list, &rect) in self.columns.iter_mut().zip(rects) {
            list.place(rect, t.row2, t.margin);
        }
    }

    /// The first result on the page shown.
    fn first(&self) -> usize {
        self.pager.page * self.per * self.columns.len()
    }

    /// Opens result `k`: its page over the pages it's under, its row
    /// marked.
    fn open(&mut self, k: usize, cx: &mut EventCx) -> Action {
        let Some(&i) = self.results.get(k) else { return Action::None };
        let entry = &self.index[i];
        let path = entry.page.path();
        let last = path.len() - 1;
        let screens = path
            .iter()
            .enumerate()
            .map(|(n, id)| id.open_marked(cx.theme, cx.screen, &self.env, entry.row.filter(|_| n == last)))
            .collect();
        (self.keyboard.visible, self.field.focused) = (false, false);
        self.place(cx.theme);
        Action::PushAll(screens)
    }

    /// Where result `k` of those shown is, for tests and captures.
    #[cfg(test)]
    pub(super) fn result_rect(&self, k: usize) -> Rect {
        self.columns[k / self.per].row_rect(k % self.per)
    }

    /// The names of the results shown, in order.
    #[cfg(test)]
    pub(super) fn shown(&self) -> Vec<String> {
        self.columns.iter().flat_map(|c| c.rows.iter().map(|r| r.label.clone())).collect()
    }
}

impl Screen for SettingsSearch {
    fn name(&self) -> &'static str {
        "Settings search"
    }

    fn relayout_state(&self, state: &mut RelayoutState) {
        state.settings.push(SettingsScreen::Search(self.field.value().to_owned()));
    }

    /// Not while typing: the keyboard and the half-typed query would go.
    fn can_auto_turn(&self) -> bool {
        !self.keyboard.visible && self.debounce_at.is_none()
    }

    /// Back from a result: its page may have changed what's found.
    fn on_return(&mut self, cx: &mut EventCx) {
        self.reindex(cx.theme);
        cx.redraw();
    }

    fn on_background(&mut self, cx: &mut EventCx) {
        if self.env.store.settings_saves() != self.settings_seen {
            self.reindex(cx.theme);
            cx.redraw();
        }
    }

    fn draw(&mut self, cx: &mut DrawCx) {
        let t = cx.theme;
        self.top.draw(cx);
        self.field.draw(cx);
        for list in &self.columns {
            list.draw(cx);
        }
        if self.results.is_empty() && !self.query.trim().is_empty() {
            let top = self.screen.y + t.top_bar + t.mm(2.0);
            let line = Rect::new(self.screen.x + t.margin, top, self.screen.w - 2 * t.margin, t.row);
            cx.line(&cx.l10n.t("settings-no-match"), t.body.gray(INK2), line, HAlign::Left);
        }
        if self.keyboard.visible {
            self.keyboard.draw(cx);
        } else if self.pager.visible() {
            self.pager.draw(cx);
        }
    }

    fn on_key(&mut self, key: crate::platform::KeyAction, cx: &mut EventCx) -> Action {
        if !self.keyboard.visible && self.pager.visible() && self.pager.on_key(key).is_some() {
            self.place(cx.theme);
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
        if !self.field.focused {
            return false;
        }
        self.edit(input, cx);
        true
    }

    fn deadline(&self) -> Option<Instant> {
        self.debounce_at
    }

    fn on_tick(&mut self, cx: &mut EventCx) -> Action {
        if self.debounce_at.is_some_and(|at| cx.now >= at) {
            self.apply(cx.theme);
            cx.redraw();
        }
        Action::None
    }

    /// Scripted screenshots wait for the results.
    fn busy(&self) -> bool {
        self.debounce_at.is_some()
    }
}

impl SettingsSearch {
    /// What shows pressed or open: the keyboard and its pressed key, the
    /// back arrow, the field, the pager and each results column.
    #[allow(clippy::type_complexity)]
    fn visual_state(
        &self,
    ) -> (
        (bool, Rect, (bool, usize, bool, u8, Option<usize>)),
        bool,
        bool,
        (usize, usize, bool, bool, bool),
        Vec<(usize, Option<usize>, bool)>,
    ) {
        (
            (self.keyboard.visible, self.keyboard.rect(), self.keyboard.visual_state()),
            self.top.is_pressed(),
            self.field.focused,
            self.pager.visual_state(),
            self.columns.iter().map(|c| c.visual_state()).collect(),
        )
    }

    fn gesture(&mut self, g: Gesture, cx: &mut EventCx) -> Action {
        let t = cx.theme;
        if self.keyboard.visible
            && let Some(input) = self.keyboard.on_gesture_inside(&g, t)
        {
            if let Some(input) = input {
                self.edit(&input, cx);
            }
            // Another language can add a row of keys.
            self.place(t);
            return Action::None;
        }
        if self.top.on_gesture(&g) {
            return Action::Pop;
        }
        if self.field.on_gesture(&g) {
            (self.keyboard.visible, self.field.focused) = (true, true);
            self.place(t);
            return Action::None;
        }
        if !self.keyboard.visible && self.pager.visible() {
            let paged = match g {
                Gesture::Swipe { dir, .. } => self.pager.on_swipe(dir).is_some(),
                _ => matches!(self.pager.on_gesture(&g), Some(PagerEvent::Changed(_))),
            };
            if paged {
                self.place(t);
                return Action::None;
            }
        }
        let (first, per) = (self.first(), self.per);
        for (c, list) in self.columns.iter_mut().enumerate() {
            if let Some(ListEvent::Tapped(k)) = list.on_gesture(&g) {
                return self.open(first + c * per + k, cx);
            }
        }
        Action::None
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::super::list::SettingsList;
    use super::super::model::Kind;
    use super::super::screen::tests::{draw, env, tap, with_cx};
    use super::*;
    use crate::store::TranslateProvider;
    use crate::ui::theme::PAPER;
    use crate::ui::widgets::KeyboardLayout;

    const SCREEN: Rect = Rect { x: 0, y: 0, w: 1272, h: 1696 };

    fn store(dir: &tempfile::TempDir) -> Store {
        Store::at(dir.path().join("data"))
    }

    /// What `query` finds, as (page, row).
    fn found(index: &[Entry], query: &str) -> Vec<(PageId, Option<RowId>)> {
        find(index, query).into_iter().map(|i| (index[i].page, index[i].row)).collect()
    }

    /// Every page and every named row is found by its own name, with every
    /// row kind among them. Three folders (Library links to their page),
    /// developer mode, page buttons, a motion sensor and DeepL without a
    /// key show the most rows; progress sync Off hides the Server link, so
    /// its page is found without it.
    #[test]
    fn every_page_and_row_is_found_by_its_name() {
        let dir = tempfile::tempdir().unwrap();
        let store = store(&dir).with_page_buttons(true).with_accelerometer(true).with_page_animation(true);
        store
            .update_settings(|s| {
                s.library_folders = Some(["/a", "/b", "/c"].map(PathBuf::from).to_vec());
                s.developer = true;
                s.translate_provider = TranslateProvider::DeepL;
            })
            .unwrap();
        let t = Theme::for_dpi(300);
        let env = env(&store);
        let index = index(&t, SCREEN, &env);
        let mut kinds = Vec::new();
        for id in PageId::ALL {
            assert!(found(&index, &id.title(L10n::default())).contains(&(id, None)), "{id:?}");
            for row in id.sections(&t, SCREEN, &env).iter().flat_map(|s| &s.rows) {
                kinds.push(std::mem::discriminant(&row.kind));
                let Some(name) = row.search_name().filter(|_| row.opens.is_none()) else { continue };
                assert!(found(&index, name).contains(&(id, Some(row.id))), "{id:?} {name:?}");
            }
        }
        let rows = [
            Kind::Choice { options: vec![], selected: None, proportional: false },
            Kind::Switch { on: false },
            Kind::Button { kind: crate::ui::widgets::ButtonKind::Primary },
            Kind::Link { value: None, sub: None },
            Kind::Custom,
        ];
        for kind in &rows {
            assert!(kinds.contains(&std::mem::discriminant(kind)), "a row of every kind");
        }
    }

    /// Keywords find rows and pages whose names don't have the word; a
    /// match by name comes before keyword-only ones, each in page order.
    /// "wifi", "Wi-Fi" and "wí fi" find the same, a word's middle nothing.
    #[test]
    fn keywords_find_rows_after_names_and_text_is_folded() {
        let dir = tempfile::tempdir().unwrap();
        let store = store(&dir);
        let t = Theme::for_dpi(300);
        let index = index(&t, SCREEN, &env(&store));
        let names = |query| find(&index, query).into_iter().map(|i| index[i].name.as_str()).collect::<Vec<_>>();
        assert_eq!(names("night"), ["Dark mode", "Use dark mode"]);
        // "font" is in two titles, then a keyword of Text.
        assert_eq!(names("font")[..3], ["Font’s own hinting", "Interface font", "Text"]);
        assert_eq!(names("ui")[0], "Interface font");
        assert_eq!(names("interface")[..2], ["Interface", "Interface font"]);
        assert!(names("typeface").contains(&"Interface font"));
        for query in [
            "text",
            "weight",
            "line spacing",
            "word spacing",
            "contrast",
            "alignment",
            "paragraphs",
            "hyphenation",
            "book styles",
        ] {
            assert_eq!(names(query)[0], "Text", "{query}");
        }
        // Text files' Minimum size has the word in its name.
        assert!(names("size").contains(&"Text"));
        assert_eq!(names("text files")[0], "Text files");
        assert!(names("txt").contains(&"Text files"));
        for query in ["margins", "page layout", "header", "footer", "progress line", "two pages"] {
            assert_eq!(names(query)[0], "Page layout", "{query}");
        }
        assert!(names("landscape").contains(&"Page layout"));
        assert!(names("bars").contains(&"Page layout"));
        assert_eq!(names("stardict"), ["Dictionaries"]);
        assert_eq!(names("ghosting")[0], "Full refresh");
        assert_eq!(names("terminal"), ["SSH server"]);
        assert_eq!(names("screensaver")[0], "Sleep screen");
        assert_eq!(names("drawer"), ["Top Drawer"]);
        assert_eq!(names("quick settings"), ["Top Drawer"]);
        assert_eq!(
            names("flash"),
            [
                "Flash chapter starts in dark mode",
                "Full refresh",
                "Full refresh of book pages",
                "Full refresh of menus and library",
                "Full refresh in dark mode",
                "Pictures and covers in dark mode"
            ]
        );
        let wifi = names("wifi");
        assert!(wifi.contains(&"Automatic Wi-Fi") && wifi.contains(&"Wi-Fi transfer"), "{wifi:?}");
        for query in ["Wi-Fi", "wí fi", "WIFI"] {
            assert_eq!(names(query), wifi, "{query}");
        }
        assert!(names("ifi").is_empty() && names("").is_empty());
    }

    /// The Pictures page's Picture row indexes the picker as a page, never
    /// as a row — reachable even while the row is disabled (Shuffle, or
    /// Book cover). Order, Fit and Background are rows of the Pictures
    /// page now.
    #[test]
    fn the_sleep_picture_picker_is_a_page_entry_not_a_row() {
        let dir = tempfile::tempdir().unwrap();
        let store = store(&dir);
        let t = Theme::for_dpi(300);
        // Book cover and Shuffle: the row is disabled, the page is found.
        let index = index(&t, SCREEN, &env(&store));
        assert!(found(&index, "Sleep picture").contains(&(PageId::SleepPicture, None)));
        assert!(!found(&index, "Picture").contains(&(PageId::SleepOptions, Some("picture"))));
        assert!(found(&index, "photo").contains(&(PageId::SleepPicture, None)), "by its keywords");
        assert!(found(&index, "Pictures").contains(&(PageId::SleepOptions, None)), "the Pictures page");
        // Selected: still a page entry, not a row.
        store.update_settings(|s| s.sleep_order = crate::store::SleepOrder::Selected).unwrap();
        let index = super::index(&t, SCREEN, &env(&store));
        assert!(found(&index, "Sleep picture").contains(&(PageId::SleepPicture, None)));
        assert!(!found(&index, "Picture").contains(&(PageId::SleepOptions, Some("picture"))));
        assert!(found(&index, "single").contains(&(PageId::SleepOptions, Some("order"))), "Order's own entry");
    }

    /// Under Russian, the English names and keywords still find their
    /// pages and rows, which keep their Russian names.
    #[test]
    fn english_words_find_entries_in_another_language() {
        let dir = tempfile::tempdir().unwrap();
        let store = store(&dir);
        let t = Theme::for_dpi(300);
        let english = index(&t, SCREEN, &env(&store));
        let named = |name| english.iter().find(|e| e.name == name).map(|e| (e.page, e.row)).unwrap();
        let use_dark = named("Use dark mode");
        let first = |index: &[Entry], query| found(index, query)[0];
        let firsts = ["language", "dark mode"].map(|query| first(&english, query));
        store.update_settings(|s| s.language = "ru".into()).unwrap();
        let index = index(&t, SCREEN, &env(&store));
        for (query, entry) in [
            ("use dark mode", use_dark),
            ("dark mode", (PageId::DarkMode, None)),
            ("screensaver", (PageId::SleepScreen, None)),
        ] {
            assert!(found(&index, query).contains(&entry), "{query}");
        }
        // An English name ranks as a name, before keyword-only matches.
        assert_eq!(["language", "dark mode"].map(|query| first(&index, query)), firsts);
        let dark = index.iter().find(|e| (e.page, e.row) == (PageId::DarkMode, None)).unwrap();
        assert_eq!(dark.name, PageId::DarkMode.title(crate::i18n::locale("ru")));
        assert_ne!(dark.name, "Dark mode");
    }

    /// A page's own result names what it holds where its value alone would
    /// hide it: "Display · Font, Dark mode, … · Inter" for Interface, and
    /// the dictionaries and Translate for Lookup. A row's sub stays its
    /// path and value.
    #[test]
    fn a_pages_result_names_what_it_holds() {
        let dir = tempfile::tempdir().unwrap();
        let store = store(&dir);
        let t = Theme::for_dpi(300);
        let index = index(&t, SCREEN, &env(&store));
        let en = L10n::default();
        let page = |id| index.iter().find(|e| (e.page, e.row) == (id, None)).unwrap().sub(en);
        assert_eq!(
            page(PageId::Interface),
            "Display · Font, Dark mode, Top Drawer, Keyboard layouts and Language · Inter"
        );
        assert_eq!(page(PageId::Lookup), "Dictionaries, Get dictionaries and Translate · Translate: Google");
        let dark = index.iter().find(|e| (e.page, e.row) == (PageId::DarkMode, None)).unwrap();
        assert_eq!(dark.sub(en), "Display › Interface · Off", "other pages keep their path and value");
    }

    /// Rows their page hides now aren't found.
    #[test]
    fn hidden_rows_are_not_found() {
        let dir = tempfile::tempdir().unwrap();
        let store = store(&dir);
        let t = Theme::for_dpi(300);
        let rows = |query| {
            let index = index(&t, SCREEN, &env(&store));
            found(&index, query).into_iter().filter_map(|(_, row)| row).collect::<Vec<_>>()
        };
        assert!(!rows("developer").contains(&"developer"));
        assert!(!rows("deepl api key").contains(&"deepl_key"));
        store.update_settings(|s| (s.developer, s.translate_provider) = (true, TranslateProvider::DeepL)).unwrap();
        assert!(rows("developer").contains(&"developer"));
        assert!(rows("deepl api key").contains(&"deepl_key"));
    }

    /// 🔍 on the list opens search with the keyboard up. A key leaves the
    /// results as they are until the pause after it, and the screen doesn't
    /// turn while typing. A result opens its page over its parent with the
    /// row marked until the next touch; Back finds the query kept.
    #[test]
    fn a_result_opens_its_row_and_back_keeps_the_query() {
        let dir = tempfile::tempdir().unwrap();
        let store = store(&dir);
        let t = Theme::for_dpi(300);
        let mut list = SettingsList::new(&t, SCREEN, env(&store));
        draw(&mut list, &t, SCREEN);
        let glass = list.search_rect();
        let (Action::Push(mut search), _) = tap(&mut list, &t, SCREEN, glass) else { panic!("🔍") };
        assert_eq!(search.name(), "Settings search");
        assert!(!search.can_auto_turn(), "the keyboard is up");
        let mut redraw = false;
        with_cx(&t, SCREEN, &mut redraw, |cx| assert!(search.on_text_input(&TextInput::Insert("sleep".into()), cx)));
        assert!(search.busy(), "the results wait for a pause");
        with_cx(&t, SCREEN, &mut redraw, |cx| {
            cx.now += SEARCH_DEBOUNCE;
            search.on_tick(cx);
            search.on_text_input(&TextInput::Submit, cx);
        });
        assert!(!search.busy() && search.can_auto_turn());
        draw(search.as_mut(), &t, SCREEN);

        let mut search = SettingsSearch::new(&t, SCREEN, env(&store), "sleep");
        draw(&mut search, &t, SCREEN);
        assert_eq!(search.shown()[..2], ["Sleep screen", "Sleep screen shows"]);
        let row = search.result_rect(1);
        let (Action::PushAll(mut pages), _) = tap(&mut search, &t, SCREEN, row) else { panic!("a result") };
        let names: Vec<_> = pages.iter().map(|p| p.name()).collect();
        assert_eq!(names, ["Display", "Sleep screen"]);
        let page = pages.last_mut().unwrap().as_mut();
        // Below the top bar's line.
        let margin = Rect::new(t.margin - t.mm(2.5), t.top_bar + t.mm(1.0), 1, SCREEN.h - t.top_bar - t.mm(1.0));
        let marked = |page: &mut dyn Screen| {
            let canvas = draw(page, &t, SCREEN);
            let column = (margin.y..margin.bottom()).map(|y| canvas.gray_data()[(y * SCREEN.w + margin.x) as usize]);
            column.into_iter().any(|g| g != PAPER)
        };
        assert!(marked(page), "the row is marked");
        tap(page, &t, SCREEN, Rect::new(SCREEN.w / 2, SCREEN.h - t.margin / 2, 1, 1));
        assert!(!marked(page), "until the next touch");

        store.update_settings(|s| s.keyboard_layouts = vec![KeyboardLayout::En, KeyboardLayout::Ru]).unwrap();
        with_cx(&t, SCREEN, &mut redraw, |cx| search.on_return(cx));
        draw(&mut search, &t, SCREEN);
        assert_eq!(search.shown()[..2], ["Sleep screen", "Sleep screen shows"]);
        assert_eq!(search.keyboard.layouts(), [KeyboardLayout::En, KeyboardLayout::Ru], "layouts changed meanwhile");
        let mut state = RelayoutState::default();
        search.relayout_state(&mut state);
        assert_eq!(state.settings, [SettingsScreen::Search("sleep".into())]);

        for (query, expected) in [("hyphenation", ["Reading", "Text"]), ("margins", ["Reading", "Page layout"])] {
            let mut search = SettingsSearch::new(&t, SCREEN, env(&store), query);
            draw(&mut search, &t, SCREEN);
            let row = search.result_rect(0);
            let (Action::PushAll(pages), _) = tap(&mut search, &t, SCREEN, row) else { panic!("{query}") };
            let names: Vec<_> = pages.iter().map(|p| p.name()).collect();
            assert_eq!(names, expected, "{query}");
        }
    }

    /// Key down, move and tap on the keyboard lay out geometry without
    /// rebuilding result rows; rows rebuild once when the debounced query
    /// changes, and a relayout still places the rows in their new rect.
    #[test]
    fn typing_rebuilds_rows_once_per_changed_query_and_relayout_places_them() {
        use crate::geom::Point;

        let dir = tempfile::tempdir().unwrap();
        let store = store(&dir);
        let t = Theme::for_dpi(300);
        let mut search = SettingsSearch::new(&t, SCREEN, env(&store), "");
        let baseline = search.row_rebuilds;
        let kb = search.keyboard.rect();
        // Top row of QWERTY: 'w' and 'i' -> "wi" matches Wi-Fi settings.
        let key_w = Point::new(kb.x + kb.w * 3 / 20, kb.y + kb.h / 8);
        let key_i = Point::new(kb.x + kb.w * 15 / 20, kb.y + kb.h / 8);
        let mut redraw = false;
        with_cx(&t, SCREEN, &mut redraw, |cx| {
            // Down + Move cancels without rebuilding rows.
            search.on_gesture(Gesture::Down(key_w), cx);
            search.on_gesture(Gesture::Move(Point::new(key_w.x + 1, key_w.y)), cx);
            // Down + Tap types each letter without rebuilding rows yet.
            for p in [key_w, key_i] {
                search.on_gesture(Gesture::Down(p), cx);
                search.on_gesture(Gesture::Tap(p), cx);
            }
        });
        assert_eq!(search.field.value(), "wi");
        assert_eq!(search.row_rebuilds, baseline, "key down/move/tap should not rebuild rows");

        with_cx(&t, SCREEN, &mut redraw, |cx| {
            cx.now += SEARCH_DEBOUNCE;
            search.on_tick(cx);
        });
        assert_eq!(search.row_rebuilds, baseline + 1, "debounced query change rebuilds once");
        assert!(!search.shown().is_empty());

        // Another key down/move that doesn't change the query doesn't rebuild.
        with_cx(&t, SCREEN, &mut redraw, |cx| {
            search.on_gesture(Gesture::Down(key_w), cx);
            search.on_gesture(Gesture::Move(key_w), cx);
        });
        assert_eq!(search.row_rebuilds, baseline + 1);

        // Relayout with the same slice still places the columns into the new rect.
        let before_rect = search.columns[0].rect();
        search.screen.y += 20;
        search.place(&t);
        assert_eq!(search.row_rebuilds, baseline + 1, "same slice does not rebuild rows");
        assert_eq!(search.columns[0].rect().y, before_rect.y + 20, "relayout still places rows");
        search.screen.y -= 20;

        // Dismissing the keyboard grows the list area and places the rows over it.
        let before_bottom = search.columns[0].rect().bottom();
        with_cx(&t, SCREEN, &mut redraw, |cx| {
            assert!(search.on_text_input(&TextInput::Submit, cx));
        });
        assert!(search.columns[0].rect().bottom() > before_bottom);
        assert!(!search.shown().is_empty());
    }
}
