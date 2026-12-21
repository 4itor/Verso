//! Settings → Library: links to the library folders, text files, the
//! Kobo/Tolino Store books switch with its hidden protected count, Home,
//! Covers, Progress bars, Catalogs, Calibre and the KOReader import; the Home, Covers and
//! Progress bars pages; and the Library folders screen, the one settings page
//! that pages, since it's a list rather than settings. Home also has Reset
//! reading stats, which asks, then resets every book's on a thread.
use std::borrow::Cow;

use crate::geom::Rect;
use crate::gfx::{HAlign, Icon};
use crate::i18n::L10n;
use crate::platform::Waker;
use crate::screens::books::ConfirmDelete;
use crate::screens::folder_choice::{FolderChoice, chosen_folders};
use crate::screens::folders::FolderPicker;
use crate::screens::format;
use crate::screens::koreader_import::{ImportSheet, Outcome};
use crate::screens::stats::{reset_ended, start_reset};
use crate::screens::{Action, EventCx, RelayoutState, Screen};
use crate::store::{FolderPreview, ProgressStyle, Settings, Store};
use crate::ui::gesture::Gesture;
use crate::ui::theme::{INK2, Theme};
use crate::ui::widget::DrawCx;
use crate::ui::widgets::{Button, ButtonKind, TopBar};

use super::layout::CONTROL_MM;
use super::model::{Page, Row, RowEvent, RowId, Section};
use super::{Env, PageId, SettingsScreen, join, save};

fn preview_names(l10n: L10n) -> [Cow<'static, str>; 3] {
    [l10n.t("library-preview-stack"), l10n.t("library-preview-latest"), l10n.t("library-preview-icon")]
}

fn preview_note(preview: FolderPreview, l10n: L10n) -> Cow<'static, str> {
    let key = match preview {
        FolderPreview::Covers => "library-preview-covers-note",
        FolderPreview::Stack => "library-preview-stack-note",
        FolderPreview::Latest => "library-preview-latest-note",
        FolderPreview::Icon => "library-preview-icon-note",
    };
    l10n.t(key)
}

fn folders_note(l10n: L10n) -> String {
    let dev = crate::platform::device_name();
    l10n.fmt("library-folders-note", &[("device", dev.into())])
}

/// The DRM-protected store books the library hides, from the index the worker
/// last published: read without touching the disk, and 0 while no worker runs
/// (nothing has been scanned yet).
fn hidden_store_books(store: &Store) -> usize {
    store.running_library_worker().map_or(0, |worker| worker.hidden_store_books())
}

pub(super) fn folders_summary(count: usize, l10n: L10n) -> String {
    l10n.count("library-folders-count", count)
}

pub(super) fn covers_summary(s: &Settings, l10n: L10n) -> String {
    let previews = match s.folder_preview {
        FolderPreview::Covers => l10n.t("library-covers-grids"),
        FolderPreview::Stack => l10n.t("library-covers-stacked"),
        FolderPreview::Latest => l10n.t("library-covers-latest"),
        FolderPreview::Icon => l10n.t("library-covers-icons"),
    };
    join(&[
        Some(previews.into_owned()),
        s.stretch_covers.then(|| l10n.t("library-covers-stretched").into_owned()),
        s.series_badges.then(|| l10n.t("library-covers-series").into_owned()),
        s.format_tags.then(|| l10n.t("library-covers-formats").into_owned()),
    ])
}

pub(super) fn summary(s: &Settings, store: &Store) -> String {
    let l10n = store.l10n();
    let previews = match s.folder_preview {
        FolderPreview::Covers => l10n.t("library-summary-grids"),
        FolderPreview::Stack => l10n.t("library-summary-stacked"),
        FolderPreview::Latest => l10n.t("library-summary-latest"),
        FolderPreview::Icon => l10n.t("library-summary-icons"),
    };
    join(&[
        Some(folders_summary(store.library_folders().len(), l10n)),
        Some(previews.into_owned()),
        s.stretch_covers.then(|| l10n.t("library-covers-stretched").into_owned()),
        s.series_badges.then(|| l10n.t("library-covers-series").into_owned()),
    ])
}

pub(super) struct LibraryPage {
    env: Env,
    import: Option<ImportSheet>,
    /// The hidden store-book count the page last drew; a new one redraws the
    /// note. The rows read the worker's current count.
    hidden_store_books: usize,
}

impl LibraryPage {
    pub(super) fn new(env: Env) -> Self {
        let hidden_store_books = hidden_store_books(&env.store);
        Self { env, import: None, hidden_store_books }
    }

    fn import_closed(&mut self, outcome: Outcome, cx: &mut EventCx) {
        self.import = None;
        if let Outcome::Imported(message) = outcome {
            cx.toast(message, None);
        }
        cx.redraw();
    }
}

impl Page for LibraryPage {
    fn id(&self) -> PageId {
        PageId::Library
    }

    fn sections(&self) -> Vec<Section> {
        let store = &self.env.store;
        let l10n = store.l10n();
        let settings = store.settings();
        let mut first = vec![
            Row::link("folders", PageId::LibraryFolders.title(l10n))
                .value(PageId::LibraryFolders.summary(store))
                .keywords(l10n.keywords("library-kw-folders"))
                .opens(PageId::LibraryFolders),
            Row::link("text_files", PageId::TextFiles.title(l10n))
                .value(PageId::TextFiles.summary(store))
                .keywords(l10n.keywords("library-kw-text-files"))
                .opens(PageId::TextFiles),
        ];
        // The device store's folder (Kobo's .kobo/kepub) exists only on
        // devices with a store; the switch lists its books in the library.
        if crate::platform::storage::store_books().is_some() {
            let hidden = hidden_store_books(store);
            let mut row = Row::switch("store_books", l10n.t("library-store-books"), settings.show_store_books)
                .keywords(l10n.keywords("library-kw-store-books"));
            if hidden > 0 {
                row = row.note(l10n.count("library-store-books-note", hidden));
            }
            first.push(row);
        }
        first.push(
            Row::link("home", PageId::Home.title(l10n))
                .value(PageId::Home.summary(store))
                .keywords(l10n.keywords("library-kw-home"))
                .opens(PageId::Home),
        );
        vec![
            Section::new(first),
            Section::new(vec![
                Row::link("covers", PageId::Covers.title(l10n))
                    .value(PageId::Covers.summary(store))
                    .keywords(l10n.keywords("library-kw-covers"))
                    .opens(PageId::Covers),
                Row::link("progress_bars", PageId::ProgressBars.title(l10n))
                    .value(PageId::ProgressBars.summary(store))
                    .opens(PageId::ProgressBars),
                Row::link("catalogs", PageId::Catalogs.title(l10n))
                    .value(PageId::Catalogs.summary(store))
                    .keywords(l10n.keywords("catalog-kw-open"))
                    .opens(PageId::Catalogs),
                Row::link("calibre", PageId::Calibre.title(l10n))
                    .value(PageId::Calibre.summary(store))
                    .keywords(l10n.keywords("library-kw-calibre"))
                    .opens(PageId::Calibre),
                Row::link("koreader", l10n.t("library-koreader-import")).keywords(l10n.keywords("library-kw-koreader")),
            ]),
        ]
    }

    fn on_row(&mut self, id: RowId, event: RowEvent, cx: &mut EventCx) -> Action {
        let store = &self.env.store;
        match (id, event) {
            ("folders", RowEvent::Tap) => {
                return Action::Push(PageId::LibraryFolders.open(cx.theme, cx.screen, &self.env));
            }
            ("home", RowEvent::Tap) => {
                return Action::Push(PageId::Home.open(cx.theme, cx.screen, &self.env));
            }
            ("calibre", RowEvent::Tap) => {
                return Action::Push(PageId::Calibre.open(cx.theme, cx.screen, &self.env));
            }
            ("covers", RowEvent::Tap) => {
                return Action::Push(PageId::Covers.open(cx.theme, cx.screen, &self.env));
            }
            ("progress_bars", RowEvent::Tap) => {
                return Action::Push(PageId::ProgressBars.open(cx.theme, cx.screen, &self.env));
            }
            ("text_files", RowEvent::Tap) => {
                return Action::Push(PageId::TextFiles.open(cx.theme, cx.screen, &self.env));
            }
            ("catalogs", RowEvent::Tap) => {
                return Action::Push(PageId::Catalogs.open(cx.theme, cx.screen, &self.env));
            }
            ("koreader", RowEvent::Tap) => {
                let (store, waker, open) = (store.clone(), self.env.waker.clone(), self.env.open_book.clone());
                self.import = Some(ImportSheet::open(cx.theme, cx.screen, store, waker, open, cx.l10n));
            }
            // Books picks the change up when Settings closes, as for the
            // text-file rule.
            ("store_books", RowEvent::Switch(on)) => {
                save(store, cx, "settings-what-store-books", |s| s.show_store_books = on);
            }
            _ => {}
        }
        Action::None
    }

    fn has_overlay(&self) -> bool {
        self.import.is_some()
    }

    fn draw_overlay(&mut self, cx: &mut DrawCx) {
        if let Some(sheet) = &self.import {
            sheet.draw(cx);
        }
    }

    fn overlay_gesture(&mut self, g: &Gesture, cx: &mut EventCx) -> Action {
        if let Some(sheet) = &mut self.import
            && let Some(outcome) = sheet.on_gesture(g, cx.theme)
        {
            self.import_closed(outcome, cx);
        }
        Action::None
    }

    fn on_background(&mut self, cx: &mut EventCx) {
        if let Some(sheet) = &mut self.import {
            let mut changed = false;
            if let Some(outcome) = sheet.on_background(cx.theme, &mut changed) {
                self.import_closed(outcome, cx);
            } else if changed {
                cx.redraw();
            }
        }
        let hidden = hidden_store_books(&self.env.store);
        if hidden != self.hidden_store_books {
            self.hidden_store_books = hidden;
            cx.redraw();
        }
    }

    fn busy(&self) -> bool {
        self.import.as_ref().is_some_and(ImportSheet::busy)
    }
}

/// "Recent books · reading stats", one of them, or "Continue reading only".
pub(super) fn home_summary(s: &Settings, l10n: L10n) -> String {
    let parts = [
        s.home_recent_books.then(|| l10n.t("home-recent-books-summary").into_owned()),
        s.home_reading_stats.then(|| l10n.t("home-reading-stats-summary").into_owned()),
    ];
    let joined = join(&parts);
    if joined.is_empty() { l10n.t("home-continue-only").into_owned() } else { joined }
}

/// The slots the Continue reading card shows, in reading order: the row
/// that opens its page and search results.
pub(super) fn home_card_summary(s: &Settings, l10n: L10n) -> String {
    let items = std::iter::once(s.home_card.under_author)
        .chain(s.home_card.rows.into_iter().flatten())
        .flatten()
        .map(|i| format::home_item_label(i, l10n).into_owned())
        .collect::<Vec<_>>();
    if items.is_empty() { l10n.t("layout-picker-nothing").into_owned() } else { items.join(" · ") }
}

/// Settings → Library → Home: what Home shows alongside Continue reading and
/// the Library card. `Books` picks changes up when Settings closes.
pub(super) struct HomePage {
    env: Env,
    /// "Reset all reading stats?"
    confirm_reset: Option<ConfirmDelete<()>>,
    /// The reset running on its thread.
    resetting: Option<std::sync::mpsc::Receiver<anyhow::Result<()>>>,
}

impl HomePage {
    pub(super) fn new(env: Env) -> Self {
        Self { env, confirm_reset: None, resetting: None }
    }
}

impl Page for HomePage {
    fn id(&self) -> PageId {
        PageId::Home
    }

    fn sections(&self) -> Vec<Section> {
        let s = self.env.store.settings();
        let l10n = self.env.store.l10n();
        vec![
            Section::new(vec![
                Row::switch("home_recent_books", l10n.t("home-recent-books"), s.home_recent_books)
                    .note(l10n.t("home-recent-books-note"))
                    .keywords(l10n.keywords("home-kw-recent")),
                Row::switch("home_reading_stats", l10n.t("home-reading-stats"), s.home_reading_stats)
                    .note(l10n.t("home-reading-stats-note"))
                    .keywords(l10n.keywords("home-kw-stats")),
            ]),
            Section::labelled(
                l10n.t("home-continue-reading"),
                vec![
                    Row::link("home_card", PageId::HomeCard.title(l10n))
                        .value(PageId::HomeCard.summary(&self.env.store))
                        .keywords(l10n.keywords("settings-kw-home-card"))
                        .opens(PageId::HomeCard),
                ],
            ),
            Section::new(vec![
                Row::button("reset_stats", l10n.t("library-reset-stats"), ButtonKind::Secondary)
                    .note(l10n.t("library-reset-stats-note"))
                    .enabled(self.resetting.is_none())
                    .keywords(l10n.keywords("library-kw-reset-stats")),
            ]),
        ]
    }

    fn on_row(&mut self, id: RowId, event: RowEvent, cx: &mut EventCx) -> Action {
        let store = &self.env.store;
        match (id, event) {
            ("home_recent_books", RowEvent::Switch(on)) => {
                save(store, cx, "settings-what-home", |s| s.home_recent_books = on);
            }
            ("home_reading_stats", RowEvent::Switch(on)) => {
                save(store, cx, "settings-what-home", |s| s.home_reading_stats = on);
            }
            ("home_card", RowEvent::Tap) => {
                return Action::Push(PageId::HomeCard.open(cx.theme, cx.screen, &self.env));
            }
            ("reset_stats", RowEvent::Tap) if self.resetting.is_none() => {
                self.confirm_reset = Some(ConfirmDelete::with_action(
                    cx.theme,
                    cx.screen,
                    (),
                    cx.l10n.t("library-reset-stats-title"),
                    cx.l10n.t("library-reset-stats-message").into_owned(),
                    cx.l10n.t("stats-reset"),
                    Icon::Trash,
                    cx.l10n,
                ));
            }
            _ => {}
        }
        Action::None
    }

    fn has_overlay(&self) -> bool {
        self.confirm_reset.is_some()
    }

    fn draw_overlay(&mut self, cx: &mut DrawCx) {
        if let Some(confirm) = &self.confirm_reset {
            confirm.draw(cx);
        }
    }

    fn overlay_gesture(&mut self, g: &Gesture, cx: &mut EventCx) -> Action {
        if let Some(confirm) = &mut self.confirm_reset {
            match confirm.on_gesture(g) {
                Some(true) => {
                    self.confirm_reset = None;
                    self.resetting = start_reset(&self.env.store, None, &self.env.waker);
                }
                Some(false) => self.confirm_reset = None,
                None => {}
            }
            cx.redraw();
        }
        Action::None
    }

    fn on_background(&mut self, cx: &mut EventCx) {
        if reset_ended(&mut self.resetting, cx) {
            cx.redraw();
        }
    }

    fn busy(&self) -> bool {
        self.resetting.is_some()
    }
}

/// Settings → Library → Covers: folder previews, stretching covers to fill
/// their frame, series number badges and format tags. `Books` picks changes up when
/// Settings closes.
pub(super) struct CoversPage {
    store: Store,
}

impl CoversPage {
    pub(super) fn new(store: Store) -> Self {
        Self { store }
    }
}

impl Page for CoversPage {
    fn id(&self) -> PageId {
        PageId::Covers
    }

    fn sections(&self) -> Vec<Section> {
        let s = self.store.settings();
        let l10n = self.store.l10n();
        let preview = FolderPreview::OFFERED.iter().position(|&p| p == s.folder_preview);
        vec![Section::new(vec![
            // Covers is disabled for now; see FolderPreview::OFFERED.
            Row::choice("previews", l10n.t("covers-folder-previews"), preview_names(l10n), preview)
                .note(preview_note(s.folder_preview, l10n))
                .variants(FolderPreview::OFFERED.map(|p| preview_note(p, l10n)))
                .keywords(l10n.keywords("covers-kw-previews")),
            Row::switch("stretch_covers", l10n.t("covers-stretch"), s.stretch_covers)
                .note(l10n.t("covers-stretch-note"))
                .keywords(l10n.keywords("covers-kw-stretch")),
            Row::switch("series", l10n.t("covers-series-badges"), s.series_badges)
                .note(l10n.t("covers-series-badges-note"))
                .keywords(l10n.keywords("covers-kw-series")),
            Row::switch("formats", l10n.t("covers-format-tags"), s.format_tags)
                .note(l10n.t("covers-format-tags-note"))
                .keywords(l10n.keywords("covers-kw-formats")),
        ])]
    }

    fn on_row(&mut self, id: RowId, event: RowEvent, cx: &mut EventCx) -> Action {
        match (id, event) {
            // Collections shows the new previews when Settings closes.
            ("previews", RowEvent::Choose(i)) => {
                save(&self.store, cx, "settings-what-folder-previews", |s| {
                    s.folder_preview = FolderPreview::OFFERED[i]
                });
            }
            ("stretch_covers", RowEvent::Switch(on)) => {
                save(&self.store, cx, "settings-what-stretch-covers", |s| s.stretch_covers = on);
            }
            ("series", RowEvent::Switch(on)) => {
                save(&self.store, cx, "settings-what-series-numbers", |s| s.series_badges = on);
            }
            ("formats", RowEvent::Switch(on)) => {
                save(&self.store, cx, "settings-what-format-tags", |s| s.format_tags = on);
            }
            _ => {}
        }
        Action::None
    }
}

const PROGRESS_STYLES: [ProgressStyle; 2] = [ProgressStyle::Solid, ProgressStyle::Dotted];
fn progress_style_names(l10n: L10n) -> [Cow<'static, str>; 2] {
    [l10n.t("progress-style-solid"), l10n.t("progress-style-dotted")]
}

/// "Solid", "Dotted", "Solid · by length" or "Dotted · by length".
pub(super) fn progress_summary(s: &Settings, l10n: L10n) -> String {
    let i = PROGRESS_STYLES.iter().position(|&p| p == s.library_progress_style).unwrap_or(0);
    join(&[
        Some(progress_style_names(l10n)[i].clone().into_owned()),
        s.library_progress_by_length.then(|| l10n.t("progress-by-length").into_owned()),
    ])
}

/// Settings → Library → Progress bars: how the bars under library books
/// look. `Books` picks the change up when Settings closes.
pub(super) struct ProgressBarsPage {
    store: Store,
}

impl ProgressBarsPage {
    pub(super) fn new(store: Store) -> Self {
        Self { store }
    }
}

impl Page for ProgressBarsPage {
    fn id(&self) -> PageId {
        PageId::ProgressBars
    }

    fn sections(&self) -> Vec<Section> {
        let s = self.store.settings();
        let l10n = self.store.l10n();
        let style = PROGRESS_STYLES.iter().position(|&p| p == s.library_progress_style);
        vec![Section::new(vec![
            Row::choice("progress_style", l10n.t("progress-style"), progress_style_names(l10n), style)
                .search(l10n.t("progress-style-search"))
                .keywords(l10n.keywords("progress-kw-style")),
            Row::switch("progress_length", l10n.t("progress-length"), s.library_progress_by_length)
                .note(l10n.t("progress-length-note"))
                .keywords(l10n.keywords("progress-kw-length")),
        ])]
    }

    fn on_row(&mut self, id: RowId, event: RowEvent, cx: &mut EventCx) -> Action {
        match (id, event) {
            ("progress_style", RowEvent::Choose(i)) => {
                save(&self.store, cx, "settings-what-progress-bars", |s| s.library_progress_style = PROGRESS_STYLES[i]);
            }
            ("progress_length", RowEvent::Switch(on)) => {
                save(&self.store, cx, "settings-what-progress-bars", |s| s.library_progress_by_length = on);
            }
            _ => {}
        }
        Action::None
    }
}

/// Settings → Library → Library folders: the folders as switches with their
/// book counts, and the folders found with books to switch on
/// ([`FolderChoice`]), a page at a time; then Add folder and the note.
pub(super) struct FoldersScreen {
    top: TopBar,
    store: Store,
    content: Rect,
    choice: FolderChoice,
    add: Button,
    /// `Store::settings_saves` when the folders were read.
    settings_seen: u64,
}

impl FoldersScreen {
    pub(super) fn new(t: &Theme, screen: Rect, store: Store, waker: Waker) -> Self {
        let l10n = store.l10n();
        let mut top = TopBar::new(PageId::LibraryFolders.title(l10n), true);
        top.show_battery = true;
        top.place(screen, t);
        let content = screen.split_top(t.top_bar).1.inset(t.margin);
        let pager = Rect::new(content.x, content.bottom() - t.mm(11.0), content.w, t.mm(11.0));
        // Add folder and the note go under the rows.
        let below = t.mm(3.0) + t.mm(CONTROL_MM) + t.mm(2.0) + t.mm(14.0);
        let rows = Rect::new(content.x, content.y, content.w, pager.y - below - content.y);
        let mut choice = FolderChoice::new(t, store.clone(), waker, false, l10n);
        choice.place(rows, pager, 0, t);
        Self {
            top,
            settings_seen: store.settings_saves(),
            store,
            content,
            choice,
            add: Button::new(l10n.t("folders-add"), ButtonKind::Secondary).with_icon(Icon::Folder),
        }
    }
}

impl Screen for FoldersScreen {
    fn name(&self) -> &'static str {
        PageId::LibraryFolders.log_name()
    }

    fn relayout_state(&self, state: &mut RelayoutState) {
        state.settings.push(SettingsScreen::Page(PageId::LibraryFolders));
    }

    fn can_auto_turn(&self) -> bool {
        true
    }

    /// The folder picker may have added one: count again.
    fn on_return(&mut self, cx: &mut EventCx) {
        self.settings_seen = self.store.settings_saves();
        self.choice.reload(cx.theme);
        cx.redraw();
    }

    fn draw(&mut self, cx: &mut DrawCx) {
        let t = cx.theme;
        self.top.draw(cx);
        self.choice.draw(cx);
        let c = self.content;
        let y = self.choice.bottom(t) + t.mm(3.0);
        self.add.place(Rect::new(c.x, y, c.w, t.mm(CONTROL_MM)), t);
        self.add.enabled = !Store::library_folders_overridden();
        self.add.draw(cx);
        let y = self.add.rect().bottom() + t.mm(2.0);
        cx.paragraph(&folders_note(cx.l10n), t.small.gray(INK2), Rect::new(c.x, y, c.w, t.mm(14.0)), HAlign::Left);
    }

    fn on_gesture(&mut self, g: Gesture, cx: &mut EventCx) -> Action {
        let before = self.visual_state();
        let action = self.gesture(g, cx);
        if !matches!(g, Gesture::Move(_)) || !matches!(action, Action::None) || self.visual_state() != before {
            cx.redraw();
        }
        action
    }

    fn on_key(&mut self, key: crate::platform::KeyAction, cx: &mut EventCx) -> Action {
        if self.choice.on_key(key) {
            cx.redraw();
        }
        Action::None
    }

    /// Follows the walk, and folders changed elsewhere (not the switches'
    /// own saves).
    fn on_background(&mut self, cx: &mut EventCx) {
        if self.choice.on_background(cx) {
            cx.redraw();
        }
        if self.store.settings_saves() != self.settings_seen {
            self.settings_seen = self.store.settings_saves();
            if chosen_folders(&self.store) != self.choice.folders() {
                self.choice.reload(cx.theme);
                cx.redraw();
            }
        }
    }

    fn busy(&self) -> bool {
        self.choice.busy()
    }
}

impl FoldersScreen {
    /// What shows pressed: the back arrow, the folder switches and pager,
    /// and Add folder.
    #[allow(clippy::type_complexity)]
    fn visual_state(&self) -> (bool, ((usize, Option<usize>, bool), (usize, usize, bool, bool, bool)), bool) {
        (self.top.is_pressed(), self.choice.visual_state(), self.add.is_pressed())
    }

    fn gesture(&mut self, g: Gesture, cx: &mut EventCx) -> Action {
        if self.top.on_gesture(&g) {
            return Action::Pop;
        }
        if self.choice.on_gesture(&g, cx) {
            return Action::None;
        }
        if self.add.on_gesture(&g) {
            let folders = self.choice.folders().to_vec();
            return Action::Push(Box::new(FolderPicker::new(
                cx.theme,
                cx.screen,
                self.store.clone(),
                folders,
                cx.l10n,
            )));
        }
        Action::None
    }
}

#[cfg(test)]
mod tests {
    use super::super::screen::SettingsPage;
    use super::super::screen::tests::{draw, env, settle, tap};
    use super::*;
    use crate::library::worker::Worker;
    use crate::ui::theme::PAPER;
    use std::path::PathBuf;

    fn folders(store: &Store, names: &[&str]) {
        store.update_settings(|s| s.library_folders = Some(names.iter().map(PathBuf::from).collect())).unwrap();
    }

    /// Library links to the Library folders screen with their count. There
    /// each folder is a switch and the last one stays on, Add folder opens
    /// the picker, and many folders page above the bottom margin.
    #[test]
    fn folders_are_linked_switched_and_added() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::at(dir.path().join("data"));
        folders(&store, &["/a", "/b"]);
        let (t, screen) = (Theme::for_dpi(300), Rect::new(0, 0, 1272, 1696));
        let mut page = SettingsPage::new(&t, screen, store.clone(), LibraryPage::new(env(&store)));
        draw(&mut page, &t, screen);
        assert_eq!(PageId::LibraryFolders.summary(&store), "2 folders");
        let link = page.control("folders");
        assert!(matches!(tap(&mut page, &t, screen, link).0, Action::Push(_)));
        let open = |store: &Store, t: &Theme, screen| {
            let mut s = FoldersScreen::new(t, screen, store.clone(), Waker::new(|| {}));
            settle(&mut s, t, screen);
            s
        };
        let mut s = open(&store, &t, screen);
        draw(&mut s, &t, screen);
        let first = s.choice.row_rect(0);
        tap(&mut s, &t, screen, first);
        assert_eq!(store.library_folders(), [PathBuf::from("/b")]);
        draw(&mut s, &t, screen);
        let second = s.choice.row_rect(1);
        let (_, toast) = tap(&mut s, &t, screen, second);
        assert_eq!(toast.as_deref(), Some("Keep at least one folder"));
        assert_eq!(store.library_folders(), [PathBuf::from("/b")]);
        let add = s.add.rect();
        let (Action::Push(picker), _) = tap(&mut s, &t, screen, add) else { panic!("Add folder opens the picker") };
        assert_eq!(picker.name(), "FolderPicker");

        let many: Vec<String> = (0..12).map(|i| format!("/folder-{i}")).collect();
        folders(&store, &many.iter().map(String::as_str).collect::<Vec<_>>());
        assert_eq!(PageId::LibraryFolders.summary(&store), "12 folders");
        for (w, h, dpi) in crate::ui::fit::SCREENS {
            let (t, screen) = (Theme::for_dpi(dpi), Rect::new(0, 0, w, h));
            let mut s = open(&store, &t, screen);
            let canvas = draw(&mut s, &t, screen);
            let margin = &canvas.gray_data()[(s.content.bottom() * w) as usize..];
            assert!(margin.iter().all(|&g| g == PAPER), "{w}x{h}: the folders reach the bottom margin");
            let pager = s.choice.pager();
            assert!(pager.pages > 1 && s.add.rect().bottom() < pager.rect().y, "{w}x{h}");
        }
    }

    /// The Store books switch: shown only where a store folder is configured,
    /// with a note counting the DRM-protected store books the worker hides.
    #[test]
    fn store_books_switch_shows_the_hidden_count() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::at(dir.path().join("data"));
        let (t, screen) = (Theme::for_dpi(300), Rect::new(0, 0, 1272, 1696));
        // No store folder (a Kindle, or desktop without one): no row.
        let mut page = SettingsPage::new(&t, screen, store.clone(), LibraryPage::new(env(&store)));
        draw(&mut page, &t, screen);
        assert!(!page.row_ids().contains(&"store_books"));
        // A store folder: the switch follows the setting, and the note counts
        // what the worker hides.
        let kepub = dir.path().join("kepub");
        std::fs::create_dir_all(&kepub).unwrap();
        let _kobo = crate::platform::storage::override_store_books(&kepub);
        let worker = Worker::stub();
        worker.post_hidden_store_books(2);
        store.install_library_worker(&worker);
        let note = |page: &SettingsPage<LibraryPage>| {
            page.page
                .sections()
                .into_iter()
                .flat_map(|section| section.rows)
                .find(|row| row.id == "store_books")
                .and_then(|row| row.note)
        };
        let mut page = SettingsPage::new(&t, screen, store.clone(), LibraryPage::new(env(&store)));
        draw(&mut page, &t, screen);
        assert!(page.row_ids().contains(&"store_books"));
        assert_eq!(note(&page).as_deref(), Some("2 DRM-protected books are hidden."));
        // Toggling off saves the setting.
        let switch = page.control("store_books");
        tap(&mut page, &t, screen, switch);
        assert!(!store.settings().show_store_books);
        // Nothing hidden: the note goes, the switch stays.
        worker.post_hidden_store_books(0);
        draw(&mut page, &t, screen);
        assert!(page.row_ids().contains(&"store_books"));
        assert_eq!(note(&page), None);
    }

    /// The import from KOReader: Cancel writes nothing, Import leaves out
    /// the book open under Settings.
    #[test]
    fn koreader_import_leaves_out_the_open_book() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let store = Store::at(dir.path().join("data"));
        let lib = dir.path().join("lib");
        let books: Vec<_> = (0..2)
            .map(|i| crate::library::Book {
                path: lib.join(format!("{i}.epub")),
                ..crate::library::selection_tests::book(i)
            })
            .collect();
        for book in &books {
            let path = crate::koreader::metadata_path(&book.path).unwrap();
            std::fs::create_dir_all(path.parent().unwrap())?;
            std::fs::write(&path, "return { last_xpointer = '/k', percent_finished = 0.25 }")?;
        }
        store.save_library(&crate::library::LibraryIndex { books, ..Default::default() })?;
        let (t, screen) = (Theme::for_dpi(300), Rect::new(0, 0, 1272, 1696));
        let env = Env { open_book: Some("1".into()), ..env(&store) };
        let mut page = SettingsPage::new(&t, screen, store.clone(), LibraryPage::new(env));
        draw(&mut page, &t, screen);
        let row = page.control("koreader");
        // Cancel: nothing written.
        tap(&mut page, &t, screen, row);
        assert!(page.page.import.is_some() && !page.can_auto_turn());
        settle(&mut page, &t, screen);
        draw(&mut page, &t, screen);
        let cancel = page.page.import.as_ref().unwrap().button("Cancel").unwrap();
        tap(&mut page, &t, screen, cancel);
        assert!(page.page.import.is_none());
        assert!(store.book("0").position.0.is_empty());
        // Import: the open book is left out.
        tap(&mut page, &t, screen, row);
        settle(&mut page, &t, screen);
        let import = page.page.import.as_ref().unwrap().button("Import").unwrap();
        assert_eq!(tap(&mut page, &t, screen, import).1, None);
        let toast = settle(&mut page, &t, screen);
        assert_eq!(toast.as_deref(), Some("Imported KOReader progress for 1 book"));
        assert!(page.page.import.is_none());
        assert_eq!((store.book("0").position.0.as_str(), store.book("1").position.0.as_str()), ("/k", ""));
        Ok(())
    }
}
