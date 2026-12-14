//! Settings → Dictionaries & translation → Get dictionaries (also the
//! first row of Manage dictionaries): the packs of the signed dictionary
//! catalog (`dictionary::downloads`), searchable by English and native
//! language names and pair codes (`de-en`). Packs for the languages of the
//! library's books come first, most books first, then the others A–Z by
//! language. A row shows the pack's languages and size and its state:
//! Installed, Update, or how far an install got. Tapping one opens its
//! sheet: description, sizes, the large-download warning (from [`LARGE`]),
//! licence, attribution and source, and Install, Update, Remove or Stop.
//!
//! Opening the page fetches the catalog (Automatic Wi-Fi); the saved one
//! shows meanwhile, and offline with a line saying so. Jobs run on
//! `verso-dict-download`: the page only queues them and follows
//! `Status::revision`. Counting the books' languages reads saved book
//! states, so it runs on a short-lived thread.
use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::Instant;

use verso_update::Pack;

use crate::dictionary::downloads::{Downloads, InstallError, Status, Step};
use crate::dictionary::languages::{language_name, native_name, normalize_language};
use crate::geom::Rect;
use crate::gfx::{HAlign, Weight};
use crate::i18n::L10n;
use crate::library::search::fold;
use crate::platform::{TextInput, Waker};
use crate::screens::format::{file_size, install_error_plain};
use crate::screens::format::{language_label, language_name as localized_name};
use crate::screens::update::{release_date, sheet};
use crate::screens::{Action, EventCx, SEARCH_DEBOUNCE, Screen};
use crate::store::Store;
use crate::ui::gesture::Gesture;
use crate::ui::theme::{INK2, Theme};
use crate::ui::widget::DrawCx;
use crate::ui::widgets::{
    Button, ButtonKind, Keyboard, List, ListEvent, Pager, PagerEvent, Row, Sheet, TextField, TopBar,
};

/// Downloads of this many bytes or more warn first.
pub const LARGE: u64 = 100_000_000;
const BOOKS_HEADING: &str = "get-dicts-heading-books";
const OTHERS_HEADING: &str = "get-dicts-heading-others";

/// Where a pack stands: from the catalog, `installed.json` and the queue.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RowState {
    Available,
    Installed,
    /// Installed, and the catalog has another version.
    Update,
    /// Queued behind another pack's job.
    Waiting,
    /// Being installed, updated or removed.
    Working(Step),
}

/// Pack `id`'s state; `offered` is the catalog's entry for it.
pub fn row_state(id: &str, offered: Option<&Pack>, status: &Status) -> RowState {
    if let Some((working, step)) = &status.working
        && working == id
    {
        return RowState::Working(step.clone());
    }
    if status.queued.iter().any(|q| q.pack() == Some(id)) {
        return RowState::Waiting;
    }
    match status.installed.pack(id) {
        Some(installed) if offered.is_some_and(|p| p.version != installed.version) => RowState::Update,
        Some(_) => RowState::Installed,
        None => RowState::Available,
    }
}

/// The state on the right of a row; nothing for a pack that's only offered.
fn state_label(state: &RowState, l10n: L10n) -> Option<String> {
    Some(match state {
        RowState::Available => return None,
        RowState::Installed => l10n.t("get-dicts-state-installed").into_owned(),
        RowState::Update => l10n.t("get-dicts-state-update").into_owned(),
        RowState::Waiting => l10n.t("get-dicts-state-waiting").into_owned(),
        RowState::Working(Step::Preparing) => l10n.t("get-dicts-state-preparing").into_owned(),
        RowState::Working(Step::Downloading { done, total }) => {
            l10n.fmt("get-dicts-state-downloading", &[("percent", (done * 100 / (*total).max(1)).into())])
        }
        RowState::Working(Step::Unpacking) => l10n.t("get-dicts-state-unpacking").into_owned(),
        RowState::Working(Step::Installing) => l10n.t("get-dicts-state-installing").into_owned(),
        RowState::Working(Step::Removing) => l10n.t("get-dicts-state-removing").into_owned(),
    })
}

pub fn is_large(pack: &Pack) -> bool {
    pack.download >= LARGE
}

/// `German → English`, `German` for a monolingual dictionary,
/// `English thesaurus`.
pub fn languages(pack: &Pack, l10n: L10n) -> String {
    let (from, to) = (&pack.languages.from, &pack.languages.to);
    match (from == to, pack.kind == "thesaurus") {
        (true, true) => {
            l10n.fmt("get-dicts-thesaurus", &[("language", localized_name(from, l10n).into_owned().into())])
        }
        (true, false) => language_label(from, l10n).into_owned(),
        _ => format!("{} → {}", language_label(from, l10n), localized_name(to, l10n)),
    }
}

/// The words a pack is found by, folded: its name, the English and native
/// names of its languages and their names in the interface language, their
/// codes and the pair code (`de-en`).
fn search_words(pack: &Pack, l10n: L10n) -> Vec<String> {
    let l = &pack.languages;
    let mut text = vec![pack.name.clone()];
    for code in [&l.from, &l.to] {
        text.push(language_name(code).to_owned());
        text.push(localized_name(code, l10n).into_owned());
        text.extend(native_name(code).map(str::to_owned));
        text.push(code.clone());
    }
    let mut words: Vec<String> = text
        .iter()
        .flat_map(|t| fold(t).split(|c: char| !c.is_alphanumeric()).map(str::to_owned).collect::<Vec<_>>())
        .filter(|w| !w.is_empty())
        .collect();
    words.push(format!("{}-{}", l.from, l.to));
    words
}

/// Every word typed starts one of the pack's words.
pub fn matches(pack: &Pack, query: &str, l10n: L10n) -> bool {
    let words = search_words(pack, l10n);
    fold(query)
        .split_whitespace()
        .map(|q| q.trim_matches(|c: char| !c.is_alphanumeric()))
        .filter(|q| !q.is_empty())
        .all(|q| words.iter().any(|w| w.starts_with(q)))
}

/// One line of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Item {
    Heading(&'static str),
    /// An index into the packs.
    Pack(usize),
}

/// The packs `query` finds, in the page's order: those for
/// `book_languages` (most books first) under their heading, then the
/// others A–Z by language. Without packs for the books' languages there
/// are no headings.
pub fn arrange(packs: &[Pack], book_languages: &[String], query: &str, l10n: L10n) -> Vec<Item> {
    let rank = |p: &Pack| book_languages.iter().position(|l| *l == p.languages.from);
    // Within a language: its own dictionaries, then thesauri, then
    // translations, each by name.
    let key = |p: &Pack| {
        let l = &p.languages;
        (
            localized_name(&l.from, l10n).to_lowercase(),
            l.from != l.to,
            localized_name(&l.to, l10n).to_lowercase(),
            p.name.clone(),
        )
    };
    let (mut ours, mut others): (Vec<usize>, Vec<usize>) =
        (0..packs.len()).filter(|&i| matches(&packs[i], query, l10n)).partition(|&i| rank(&packs[i]).is_some());
    ours.sort_by_key(|&i| (rank(&packs[i]), key(&packs[i])));
    others.sort_by_key(|&i| key(&packs[i]));
    if ours.is_empty() {
        return others.into_iter().map(Item::Pack).collect();
    }
    let mut items = vec![Item::Heading(BOOKS_HEADING)];
    items.extend(ours.into_iter().map(Item::Pack));
    if !others.is_empty() {
        items.push(Item::Heading(OTHERS_HEADING));
        items.extend(others.into_iter().map(Item::Pack));
    }
    items
}

/// The catalog's packs, and installed packs it no longer lists (so they
/// can still be removed).
fn packs(status: &Status) -> Vec<Pack> {
    let mut packs: Vec<Pack> = status.catalog.as_ref().map_or_else(Vec::new, |c| c.packs.clone());
    for installed in &status.installed.packs {
        if !packs.iter().any(|p| p.id == installed.id) {
            packs.push(installed.clone());
        }
    }
    packs
}

/// The languages of the library's books, most books first: each book's
/// reliable detection, else its tag.
fn book_languages(store: &Store) -> Vec<String> {
    let mut counts: HashMap<String, usize> = HashMap::new();
    let saved = store.saved_book_ids();
    for book in store.library().books.iter().filter(|b| b.available) {
        let detected = saved.book(store, &book.id).language;
        let code = normalize_language(&crate::library::language::resolve(&book.metadata.language, detected.as_ref()));
        if !code.is_empty() {
            *counts.entry(code).or_default() += 1;
        }
    }
    let mut languages: Vec<(String, usize)> = counts.into_iter().collect();
    languages.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    languages.into_iter().map(|(code, _)| code).collect()
}

/// A pack's licence, attribution and source, for its sheet and Manage
/// dictionaries' details.
pub fn credits(pack: &Pack, l10n: L10n) -> String {
    let attribution = pack.attribution.trim();
    let mut text = l10n.fmt("get-dicts-licence", &[("licence", pack.licence.trim_end_matches('.').into())]);
    if !attribution.is_empty() {
        text.push(' ');
        text.push_str(attribution);
    }
    let source = l10n.fmt("get-dicts-source", &[("url", pack.source_url.as_str().into())]);
    format!("{text} {source}")
}

pub struct GetDictionaries {
    downloads: Arc<Downloads>,
    waker: Waker,
    l10n: L10n,
    screen: Rect,
    top: TopBar,
    field: TextField,
    keyboard: Keyboard,
    status: Status,
    /// This Verso, for packs that need a newer one.
    app: verso_update::Version,
    packs: Vec<Pack>,
    book_languages: Vec<String>,
    /// The books' languages, while they're counted.
    counting: Option<Receiver<Vec<String>>>,
    /// What was typed when the list was arranged.
    query: String,
    items: Vec<Item>,
    /// When the list follows what's typed.
    debounce_at: Option<Instant>,
    list: List,
    list_rect: Rect,
    pager: Pager,
    note: Rect,
    sheet: Option<PackSheet>,
    #[cfg(test)]
    row_rebuilds: usize,
}

impl GetDictionaries {
    pub fn new(t: &Theme, screen: Rect, store: Store, waker: Waker) -> Self {
        let l10n = store.l10n();
        let downloads = store.dictionary_downloads();
        downloads.fetch_catalog(&waker);
        let mut top = TopBar::new(l10n.t("lookup-get-dictionaries"), true);
        top.place(screen, t);
        let mut keyboard = Keyboard::new(&store.settings().keyboard_layouts);
        keyboard.set_submit(l10n.t("action-done"));
        keyboard.place(screen, t);
        keyboard.visible = false;
        let (tx, rx) = mpsc::channel();
        let (counter, wake) = (store, waker.clone());
        let spawned = std::thread::Builder::new().name("verso-book-languages".into()).spawn(move || {
            let _ = tx.send(book_languages(&counter));
            wake.wake();
        });
        if let Err(e) = &spawned {
            log::warn!("counting the books' languages: {e}");
        }
        let mut this = Self {
            status: downloads.status(),
            app: crate::update::app_version(),
            downloads,
            waker,
            l10n,
            screen,
            top,
            field: TextField::new(l10n.t("get-dicts-search-placeholder")),
            keyboard,
            packs: Vec::new(),
            book_languages: Vec::new(),
            counting: spawned.ok().map(|_| rx),
            query: String::new(),
            items: Vec::new(),
            debounce_at: None,
            list: List::new(Vec::new()),
            list_rect: Rect::default(),
            pager: Pager::new(1),
            note: Rect::default(),
            sheet: None,
            #[cfg(test)]
            row_rebuilds: 0,
        };
        this.reload(t);
        this
    }

    /// The status again, and the list and an open sheet with it.
    fn reload(&mut self, t: &Theme) {
        self.status = self.downloads.status();
        self.packs = packs(&self.status);
        self.items = arrange(&self.packs, &self.book_languages, &self.query, self.l10n);
        if let Some(open) = &self.sheet {
            let id = open.pack.id.clone();
            self.sheet = self.packs.iter().find(|p| p.id == id).map(|pack| self.pack_sheet(pack.clone(), t, self.l10n));
        }
        self.rebuild_rows();
        self.place(t);
    }

    fn state(&self, pack: &Pack) -> RowState {
        let offered = self.status.catalog.as_ref().and_then(|c| c.pack(&pack.id));
        row_state(&pack.id, offered, &self.status)
    }

    fn failure(&self, id: &str) -> Option<&InstallError> {
        self.status.failed.iter().find(|(f, _)| f == id).map(|(_, e)| e)
    }

    fn pack_sheet(&self, pack: Pack, t: &Theme, l10n: L10n) -> PackSheet {
        let state = self.state(&pack);
        let failure = self.failure(&pack.id).map(|e| install_error_plain(e, l10n));
        let too_new = self.too_new(&pack, &state);
        PackSheet::new(t, self.screen, pack, state, failure, too_new, l10n)
    }

    /// The pack needs a newer Verso to install or update.
    fn too_new(&self, pack: &Pack, state: &RowState) -> bool {
        matches!(state, RowState::Available | RowState::Update) && pack.min_app > self.app
    }

    /// Rebuilds the list's rows from `self.items`, `self.packs` and
    /// `self.status`, keeping a held press when the rows stay in place.
    fn rebuild_rows(&mut self) {
        let l10n = self.l10n;
        let rows: Vec<Row> = self
            .items
            .iter()
            .map(|item| match item {
                Item::Heading(_) => Row::new("").inert(),
                Item::Pack(i) => {
                    let pack = &self.packs[*i];
                    let row = Row::new(&pack.name).sub(format!(
                        "{} · {}",
                        languages(pack, l10n),
                        file_size(pack.download, l10n)
                    ));
                    let state = self.state(pack);
                    let failed = self.failure(&pack.id).is_some() && !matches!(state, RowState::Working(_));
                    match state_label(&state, l10n) {
                        _ if self.too_new(pack, &state) => row.value(l10n.t("get-dicts-needs-newer")),
                        _ if failed => row.value(l10n.t("get-dicts-failed")),
                        Some(label) => row.value(label),
                        None => row,
                    }
                }
            })
            .collect();
        // A held tap would open the sheet of whichever pack moved under it
        // when a background reply rearranges the list; a state label
        // changing in place (download progress) keeps it.
        let moved = rows.len() != self.list.rows.len()
            || rows.iter().zip(&self.list.rows).any(|(new, old)| new.label != old.label);
        if moved {
            self.list.cancel_press();
        }
        self.list.rows = rows;
        #[cfg(test)]
        {
            self.row_rebuilds += 1;
        }
    }

    /// The field under the top bar, the list below it down to the keyboard
    /// or the pager, and the note at the bottom.
    fn place(&mut self, t: &Theme) {
        let s = self.screen;
        let c = s.split_top(t.top_bar).1.inset_xy(t.margin, 0);
        self.field.place(Rect::new(c.x, c.y + t.mm(2.0), c.w, t.target));
        let top = self.field_rect_bottom(t) + t.mm(2.0);
        let bottom = if self.keyboard.visible {
            self.keyboard.rect().y
        } else {
            self.note = Rect::new(c.x, s.bottom() - t.margin - t.mm(13.0), c.w, t.mm(13.0));
            self.pager.place(Rect::new(c.x, self.note.y - t.mm(12.0), c.w, t.mm(11.0)), t);
            self.pager.rect().y
        };
        self.list_rect = Rect::new(s.x, top, s.w, (bottom - top).max(0));
        self.list.place(self.list_rect, t.row2, t.margin);
        self.pager.set(self.list.page, self.list.paging().pages());
        self.list.page = self.pager.page;
    }

    fn field_rect_bottom(&self, t: &Theme) -> i32 {
        self.screen.y + t.top_bar + t.mm(2.0) + t.target
    }

    /// The list for what's typed now.
    fn apply(&mut self, t: &Theme) {
        self.debounce_at = None;
        if self.field.value() != self.query {
            self.query = self.field.value().to_owned();
            self.items = arrange(&self.packs, &self.book_languages, &self.query, self.l10n);
            self.list.page = 0;
            self.pager.page = 0;
            self.rebuild_rows();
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

    /// The line at the bottom: the catalog fetch, or what the page does.
    fn note_text(&self, l10n: L10n) -> String {
        let s = &self.status;
        match (&s.catalog, &s.catalog_error) {
            (None, _) if s.fetching => l10n.t("get-dicts-note-fetching").into_owned(),
            (None, Some(error)) => install_error_plain(error, l10n),
            (Some(catalog), Some(error)) if !s.fresh => l10n.fmt(
                "get-dicts-note-stale",
                &[
                    ("date", release_date(&catalog.generated, l10n).into()),
                    ("error", install_error_plain(error, l10n).into()),
                ],
            ),
            _ if s.fetching => l10n.t("get-dicts-note-checking").into_owned(),
            _ => l10n.t("get-dicts-note-ready").into_owned(),
        }
    }

    /// Takes the books' languages once they're counted.
    fn receive_languages(&mut self, t: &Theme) -> bool {
        let Some(rx) = &self.counting else { return false };
        match rx.try_recv() {
            Ok(languages) => {
                self.counting = None;
                self.book_languages = languages;
                self.items = arrange(&self.packs, &self.book_languages, &self.query, self.l10n);
                self.rebuild_rows();
                self.place(t);
                true
            }
            Err(TryRecvError::Empty) => false,
            Err(TryRecvError::Disconnected) => {
                self.counting = None;
                false
            }
        }
    }

    /// A toast when a job this page shows ended well.
    fn finished(&self, before: &Status, cx: &mut EventCx) {
        let Some((id, step)) = &before.working else { return };
        if self.status.working.as_ref().is_some_and(|(w, _)| w == id) || self.failure(id).is_some() {
            return;
        }
        let Some(pack) = self.packs.iter().find(|p| &p.id == id).or_else(|| before.installed.pack(id)) else {
            return;
        };
        let installed = self.status.installed.pack(id).is_some();
        match step {
            Step::Removing if !installed => {
                cx.toast(cx.l10n.fmt("get-dicts-toast-removed", &[("name", pack.name.as_str().into())]), None)
            }
            Step::Removing => {}
            _ if installed => {
                cx.toast(cx.l10n.fmt("get-dicts-toast-ready", &[("name", pack.name.as_str().into())]), None)
            }
            _ => {}
        }
    }
}

impl Screen for GetDictionaries {
    fn name(&self) -> &'static str {
        "Get dictionaries"
    }

    fn draw(&mut self, cx: &mut DrawCx) {
        let t = cx.theme;
        self.top.draw(cx);
        self.field.draw(cx);
        self.list.draw(cx);
        let page = self.list.paging().range(self.list.page);
        for (k, i) in page.enumerate() {
            if let Item::Heading(heading) = self.items[i] {
                let r = Rect::new(
                    self.list_rect.x + t.margin,
                    self.list_rect.y + k as i32 * t.row2,
                    self.list_rect.w - 2 * t.margin,
                    t.row2,
                );
                // Nearer the line below it, which starts its section.
                let line = r.split_top(r.h * 2 / 5).1;
                cx.line(&cx.l10n.t(heading), t.small.weight(Weight::SemiBold).gray(INK2), line, HAlign::Left);
            }
        }
        if self.items.is_empty() {
            let l = Rect::new(
                self.screen.x + t.margin,
                self.field_rect_bottom(t) + t.mm(4.0),
                self.screen.w - 2 * t.margin,
                t.row,
            );
            let text = if !self.query.trim().is_empty() && !self.packs.is_empty() {
                cx.l10n.t("get-dicts-empty-search")
            } else if self.status.fetching || self.status.catalog.is_none() && self.status.catalog_error.is_none() {
                Cow::Borrowed("")
            } else {
                cx.l10n.t("get-dicts-empty")
            };
            cx.line(&text, t.body.gray(INK2), l, HAlign::Left);
        }
        if self.keyboard.visible {
            self.keyboard.draw(cx);
        } else {
            if self.pager.visible() {
                self.pager.draw(cx);
            }
            cx.paragraph(&self.note_text(cx.l10n), t.small.gray(INK2), self.note, HAlign::Left);
        }
        if let Some(sheet) = &self.sheet {
            sheet.draw(cx);
        }
    }

    /// Swipes page under the keyboard too, so the buttons do.
    fn on_key(&mut self, key: crate::platform::KeyAction, cx: &mut EventCx) -> Action {
        if self.sheet.is_none()
            && let Some(page) = self.pager.on_key(key)
        {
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

    fn on_background(&mut self, cx: &mut EventCx) {
        if self.receive_languages(cx.theme) {
            cx.redraw();
        }
        if self.downloads.revision() != self.status.revision {
            let before = std::mem::take(&mut self.status);
            self.reload(cx.theme);
            self.finished(&before, cx);
            cx.redraw();
        }
    }

    /// Scripted screenshots wait for the catalog, the books' languages and
    /// the list to follow what's typed.
    fn busy(&self) -> bool {
        self.status.fetching || self.counting.is_some() || self.debounce_at.is_some()
    }
}

impl GetDictionaries {
    /// What shows pressed or open: the pack sheet, the keyboard and its
    /// pressed key, the back arrow, the field, the pager and the list.
    #[allow(clippy::type_complexity)]
    fn visual_state(
        &self,
    ) -> (
        Option<(bool, Vec<bool>)>,
        (bool, Rect, (bool, usize, bool, u8, Option<usize>)),
        bool,
        bool,
        (usize, usize, bool, bool, bool),
        (usize, Option<usize>, bool),
    ) {
        (
            self.sheet.as_ref().map(|s| s.visual_state()),
            (self.keyboard.visible, self.keyboard.rect(), self.keyboard.visual_state()),
            self.top.is_pressed(),
            self.field.focused,
            self.pager.visual_state(),
            self.list.visual_state(),
        )
    }

    fn gesture(&mut self, g: Gesture, cx: &mut EventCx) -> Action {
        let t = cx.theme;
        if let Some(open) = &mut self.sheet {
            let Some(choice) = open.on_gesture(&g) else { return Action::None };
            let id = open.pack.id.clone();
            self.sheet = None;
            match choice {
                Choice::Close => {}
                Choice::Install => self.downloads.install(&id, cx.battery, &self.waker),
                Choice::Remove => self.downloads.remove(&id, &self.waker),
                Choice::Stop => self.downloads.cancel(&id),
            }
            self.reload(t);
            return Action::None;
        }
        if self.keyboard.visible
            && let Some(input) = self.keyboard.on_gesture_inside(&g, t)
        {
            if let Some(input) = input {
                self.edit(&input, cx);
            }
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
        let paged = match g {
            Gesture::Swipe { dir, .. } => self.pager.on_swipe(dir).is_some(),
            _ => !self.keyboard.visible && matches!(self.pager.on_gesture(&g), Some(PagerEvent::Changed(_))),
        };
        if paged {
            self.list.page = self.pager.page;
            return Action::None;
        }
        if let Some(ListEvent::Tapped(i)) = self.list.on_gesture(&g)
            && let Some(Item::Pack(p)) = self.items.get(i)
        {
            (self.keyboard.visible, self.field.focused) = (false, false);
            self.sheet = Some(self.pack_sheet(self.packs[*p].clone(), t, cx.l10n));
            self.place(t);
        }
        Action::None
    }
}

/// What a sheet's button asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Choice {
    Close,
    Install,
    Remove,
    /// Cancel a queued or running install.
    Stop,
}

/// One pack: what it is, its sizes, the large-download warning or the
/// last failure, its licence, attribution and source, and what can be
/// done with it now.
pub struct PackSheet {
    sheet: Sheet,
    pack: Pack,
    message: String,
    message_rect: Rect,
    credits: String,
    credits_rect: Rect,
    buttons: Vec<(Button, Choice)>,
}

impl PackSheet {
    /// `too_new`: it needs a newer Verso to install or update.
    fn new(
        t: &Theme,
        screen: Rect,
        pack: Pack,
        state: RowState,
        failure: Option<String>,
        too_new: bool,
        l10n: L10n,
    ) -> Self {
        let mut message = String::new();
        let description = pack.description.trim();
        if !description.is_empty() {
            message.push_str(description);
            message.push_str("\n\n");
        }
        let (download, unpacked) = (file_size(pack.download, l10n), file_size(pack.unpacked, l10n));
        let sizes = match state {
            RowState::Installed => l10n.fmt("pack-sheet-installed", &[("unpacked", unpacked.into())]),
            RowState::Working(Step::Removing) => l10n.fmt("pack-sheet-removing", &[("unpacked", unpacked.into())]),
            _ if is_large(&pack) => {
                l10n.fmt("pack-sheet-large", &[("download", download.into()), ("unpacked", unpacked.into())])
            }
            RowState::Update => {
                l10n.fmt("pack-sheet-update", &[("download", download.into()), ("unpacked", unpacked.into())])
            }
            _ => l10n.fmt("pack-sheet-available", &[("download", download.into()), ("unpacked", unpacked.into())]),
        };
        message.push_str(&sizes);
        if too_new {
            message.push_str("\n\n");
            message.push_str(&l10n.fmt("pack-sheet-needs-newer", &[("version", pack.min_app.to_string().into())]));
        }
        if let Some(failure) = failure.filter(|_| !matches!(state, RowState::Working(_))) {
            message.push_str("\n\n");
            message.push_str(&failure);
        }
        let choices: &[(&str, ButtonKind, Choice)] = match state {
            RowState::Available if too_new => &[("common-close", ButtonKind::Secondary, Choice::Close)],
            RowState::Update if too_new => &[
                ("common-close", ButtonKind::Secondary, Choice::Close),
                ("downloads-remove", ButtonKind::Secondary, Choice::Remove),
            ],
            RowState::Available => &[
                ("common-cancel", ButtonKind::Secondary, Choice::Close),
                ("downloads-install", ButtonKind::Primary, Choice::Install),
            ],
            RowState::Installed => &[
                ("common-close", ButtonKind::Secondary, Choice::Close),
                ("downloads-remove", ButtonKind::Secondary, Choice::Remove),
            ],
            RowState::Update => &[
                ("downloads-remove", ButtonKind::Secondary, Choice::Remove),
                ("get-dicts-action-update", ButtonKind::Primary, Choice::Install),
            ],
            RowState::Waiting | RowState::Working(Step::Preparing | Step::Downloading { .. } | Step::Unpacking) => &[
                ("common-close", ButtonKind::Secondary, Choice::Close),
                ("get-dicts-action-stop", ButtonKind::Secondary, Choice::Stop),
            ],
            RowState::Working(Step::Installing | Step::Removing) => {
                &[("common-close", ButtonKind::Secondary, Choice::Close)]
            }
        };
        let sheet = sheet(pack.name.clone(), t.mm(110.0), screen, t);
        let c = sheet.content(t);
        let buttons_y = c.bottom() - t.margin - t.button_h;
        let gap = t.mm(3.0);
        let w = (c.w - gap) / 2;
        let buttons = choices
            .iter()
            .enumerate()
            .map(|(k, (key, kind, choice))| {
                let mut button = Button::new(l10n.t(key), *kind);
                // One button sits on the right, where the second would be.
                let x = if k == 1 || choices.len() == 1 { c.right() - w } else { c.x };
                button.place(Rect::new(x, buttons_y, w, t.button_h), t);
                (button, *choice)
            })
            .collect();
        let credits_h = t.mm(22.0);
        let credits_rect = Rect::new(c.x, buttons_y - gap - credits_h, c.w, credits_h);
        let message_rect = Rect::new(c.x, c.y, c.w, credits_rect.y - gap - c.y);
        Self { sheet, credits: credits(&pack, l10n), pack, message, message_rect, credits_rect, buttons }
    }

    fn draw(&self, cx: &mut DrawCx) {
        let t = cx.theme;
        self.sheet.draw(cx);
        // The message from the top, the credits down by the buttons.
        let m = self.message_rect;
        let h = cx.text.measure(&self.message, t.body, Some(m.w as f32)).1.ceil() as i32;
        cx.paragraph(&self.message, t.body, Rect { h: h.min(m.h), ..m }, HAlign::Left);
        let c = self.credits_rect;
        let h = (cx.text.measure(&self.credits, t.small, Some(c.w as f32)).1.ceil() as i32).min(c.h);
        cx.paragraph(&self.credits, t.small.gray(INK2), Rect { y: c.bottom() - h, h, ..c }, HAlign::Left);
        for (button, _) in &self.buttons {
            button.draw(cx);
        }
    }

    /// What shows pressed: the close button and the choice buttons.
    fn visual_state(&self) -> (bool, Vec<bool>) {
        (self.sheet.is_pressed(), self.buttons.iter().map(|(b, _)| b.is_pressed()).collect())
    }

    fn on_gesture(&mut self, g: &Gesture) -> Option<Choice> {
        if self.sheet.on_gesture(g) {
            return Some(Choice::Close);
        }
        self.buttons.iter_mut().find_map(|(button, choice)| button.on_gesture(g).then_some(*choice))
    }
}

/// A large pack's install sheet with a failure, and an installed pack's,
/// for `screens/fit_tests.rs`.
#[cfg(test)]
pub(super) fn fit_samples(
    t: &Theme,
    screen: Rect,
    text: &mut crate::gfx::TextRenderer,
    l10n: L10n,
) -> Vec<crate::ui::fit::Parts> {
    use crate::ui::fit::{Parts, text_h};
    let pack = tests::pack("en-wiktionary", "en", "en", 180_000_000);
    let failure = install_error_plain(&InstallError::NotEnoughSpace { needed: 600_000_000, free: 200_000_000 }, l10n);
    [("PackSheet install", RowState::Update, Some(failure)), ("PackSheet installed", RowState::Installed, None)]
        .into_iter()
        .map(|(name, state, failure)| {
            let s = PackSheet::new(t, screen, pack.clone(), state, failure, false, l10n);
            let title = s.sheet.title_rect(t).unwrap_or_default();
            Parts::new(name, s.sheet.rect(), s.buttons.iter().map(|(b, _)| b.rect()))
                .title(title, text.width(&s.sheet.title, t.heading).ceil() as i32)
                .body(s.message_rect, text_h(text, &s.message, t.body, s.message_rect.w))
                .body(s.credits_rect, text_h(text, &s.credits, t.small, s.credits_rect.w))
        })
        .collect()
}

#[cfg(test)]
mod tests;
