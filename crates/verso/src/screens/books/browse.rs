//! Browse by: Library's Folders, All books, Authors, Series, Genres and Status
//! views. Authors, Series, Genres and Status list the worker's `Groups` as virtual folders
//! (`GroupTile`s, ahead of any books in the grid, where folders go in
//! Folders) and is browsed like folders: back, path, pages, Sort, Search in
//! a group. Folder-only actions (Move, Paste, New folder, Rename) are absent.
//! All books is a view of groups with no groups: its top lists every book of
//! `groups::members` (available, beneath a library folder) in Sort order.
//!
//! Search opened inside a folder or group starts scoped to it, named by the
//! place (*This folder*, *This author*, *This series*…); at the top of a view
//! the place is the whole library, so it starts on All books.
//!
//! A location is `Navigation::browse` with its `group` and `series`
//! keys; `group_pages` keep each one's page. Group order is the groups'
//! own (by name); Sort orders books inside a group, except inside a series,
//! which is always in series order.
//!
//! Status groups are built here from `states` once every book's state is
//! loaded: a large library asks the worker for them (a warm-up for the Status
//! view), a few missing ones are read here. Until then the view shows the
//! loading message. A state change drops them, so a book marked finished
//! moves at the next refresh.
use super::opening::load_states;
use super::*;
use crate::i18n::L10n;
use crate::library::groups::{self, Group, ReadingStatus};
use crate::screens::format;

/// A view name's letters at most, in the button's style (Inter SemiBold,
/// `small`): its slot is sized without text measurement, which layout
/// doesn't have, and the outline drawn inside it fits the text.
const BROWSE_LETTER_MM: f32 = 1.5;
/// Inside the outline, at either side.
const BROWSE_PAD_MM: f32 = 1.5;
/// The button's outline, inside its touch target.
const BROWSE_H_MM: f32 = 7.0;

/// A group or series sub-folder shown as a tile or row.
pub(super) struct GroupTile {
    /// Where tapping goes: a group's key, and a series sub-folder's.
    pub(super) group: String,
    pub(super) series: Option<String>,
    /// `collections::group_place` of that place, for previews and pages.
    pub(super) place: String,
    pub(super) name: String,
    /// The group's sort text (`Group::sort`), for the Go to page slider.
    pub(super) sort: String,
    /// Every book inside, sub-folders included, as index positions.
    pub(super) books: Vec<usize>,
}
impl GroupTile {
    fn new(browse: Browse, group: &str, series: Option<&Group>, shown: &Group, l10n: L10n) -> Self {
        let series_key = series.map(|s| s.key.clone());
        let name = if series.is_some() {
            shown.name.clone()
        } else {
            format::group_display_name(browse, shown, l10n).into_owned()
        };
        Self {
            place: collections::group_place(browse, Some(group), series_key.as_deref()),
            group: group.to_owned(),
            series: series_key,
            name,
            sort: shown.sort.clone(),
            books: shown.all_books().collect(),
        }
    }
}

/// What a location shows: tiles, then books as index positions, and whether
/// those books are in series order already (Sort doesn't apply).
pub(super) struct GroupView {
    pub(super) tiles: Vec<GroupTile>,
    pub(super) books: Vec<usize>,
    pub(super) in_series: bool,
}

impl Books {
    /// Library shows a view of groups rather than folders (Search aside).
    pub(super) fn in_groups(&self) -> bool {
        self.navigation.browse != Browse::Folders
    }
    /// The groups of the index shown, built here only when the worker's
    /// couldn't be used (edits replayed over its index, another folder list).
    pub(super) fn groups(&mut self) -> Arc<Groups> {
        if let Some(groups) = &self.groups {
            return groups.clone();
        }
        let started = std::time::Instant::now();
        let groups = Arc::new(Groups::build(&self.index, &self.collections));
        log::debug!("groups built on the UI thread in {:?}", started.elapsed());
        self.groups = Some(groups.clone());
        groups
    }
    /// The groups of the view shown; None while Status waits for states.
    pub(super) fn view_groups(&mut self) -> Option<Arc<Groups>> {
        if self.navigation.browse == Browse::Status { self.status_groups() } else { Some(self.groups()) }
    }
    /// The groups of the view shown, if built already.
    fn built_groups(&self) -> Option<&Arc<Groups>> {
        if self.navigation.browse == Browse::Status { self.status_groups.as_ref() } else { self.groups.as_ref() }
    }
    /// Status is waiting for reading states.
    pub(super) fn status_waiting(&self) -> bool {
        self.navigation.browse == Browse::Status && self.status_groups.is_none()
    }
    /// The Status groups, once every book's state is loaded. Asks the worker
    /// for them when many are missing; reads a few missing ones here.
    fn status_groups(&mut self) -> Option<Arc<Groups>> {
        if let Some(groups) = &self.status_groups {
            return Some(groups.clone());
        }
        let members = groups::members(&self.collections);
        if !self.states_loaded {
            let books = &self.index.books;
            let missing = members.iter().filter(|&&i| !self.states.contains_key(&books[i].id)).count();
            if missing > LISTED_STATES {
                self.request_states(missing);
                return None;
            }
            load_states(
                &self.store,
                &mut self.states,
                &mut self.states_loaded,
                members.iter().map(|&i| books[i].id.as_str()),
            );
        }
        let started = std::time::Instant::now();
        let default = BookState::default();
        let states = &self.states;
        let status =
            Groups::status(&members, |i| ReadingStatus::of(states.get(&self.index.books[i].id).unwrap_or(&default)));
        log::debug!("status groups built in {:?}", started.elapsed());
        self.previews.forget_groups(Browse::Status.place_key());
        let groups = Arc::new(Groups { status, ..Groups::default() });
        self.status_groups = Some(groups.clone());
        Some(groups)
    }
    /// Tiles and books of the current location in a view of groups.
    pub(super) fn group_view(&mut self) -> GroupView {
        let empty = GroupView { tiles: Vec::new(), books: Vec::new(), in_series: false };
        if self.navigation.browse == Browse::Books {
            return GroupView { books: groups::members(&self.collections), ..empty };
        }
        let Some(groups) = self.view_groups() else { return empty };
        let nav = &self.navigation;
        let browse = nav.browse;
        let Some(key) = &nav.group else {
            let tiles =
                groups.view(browse).iter().map(|g| GroupTile::new(browse, &g.key, None, g, self.l10n)).collect();
            return GroupView { tiles, ..empty };
        };
        let Some(group) = groups.find(browse, key, None) else { return empty };
        match &nav.series {
            Some(series) => match group.series.iter().find(|s| &s.key == series) {
                Some(s) => GroupView { books: s.books.clone(), in_series: true, ..empty },
                None => empty,
            },
            None => GroupView {
                tiles: group.series.iter().map(|s| GroupTile::new(browse, key, Some(s), s, self.l10n)).collect(),
                books: group.books.clone(),
                in_series: self.in_series(),
            },
        }
    }
    /// Inside a series, books keep series order and Sort is hidden.
    pub(super) fn in_series(&self) -> bool {
        let nav = &self.navigation;
        self.in_groups()
            && nav
                .group
                .as_ref()
                .is_some_and(|key| nav.series.is_some() || (nav.browse == Browse::Series && !key.is_empty()))
    }
    /// A group or series that a rescan (or for Status, a state change)
    /// removed falls back: a series to its group, a group to its view's top.
    pub(super) fn restore_group(&mut self) {
        if !self.in_groups() || self.navigation.group.is_none() {
            return;
        }
        // Status keeps its place until the states are in.
        let Some(groups) = self.view_groups() else { return };
        let nav = &mut self.navigation;
        let key = nav.group.as_deref().unwrap_or_default();
        if groups.find(nav.browse, key, None).is_none() {
            log::info!("browse: {:?} group gone, back to the top", nav.browse);
            (nav.group, nav.series) = (None, None);
        } else if nav.series.is_some() && groups.find(nav.browse, key, nav.series.as_deref()).is_none() {
            nav.series = None;
        }
    }
    /// The location's names, from the view's: `Authors › Le Guin, Ursula K. › Earthsea`.
    #[cfg(test)]
    pub(super) fn breadcrumb(&self) -> Vec<String> {
        self.breadcrumb_with(self.l10n)
    }
    pub(super) fn breadcrumb_with(&self, l10n: L10n) -> Vec<String> {
        let nav = &self.navigation;
        let mut parts = vec![format::browse_label(nav.browse, l10n).into_owned()];
        if let (Some(groups), Some(key)) = (self.built_groups(), &nav.group) {
            parts.extend(
                groups
                    .find(nav.browse, key, None)
                    .map(|g| format::group_display_name(nav.browse, g, l10n).into_owned()),
            );
            if let Some(series) = &nav.series {
                parts.extend(groups.find(nav.browse, key, Some(series)).map(|s| s.name.clone()));
            }
        }
        parts
    }
    /// The header's second line in a view of groups.
    pub(super) fn group_subtitle(&self, l10n: L10n) -> String {
        if self.status_waiting() {
            return l10n.t("library-loading-states").into_owned();
        }
        if self.navigation.group.is_none() {
            let browse = self.navigation.browse;
            let count = if browse == Browse::Books { self.books.len() } else { self.tiles.len() };
            if browse == Browse::Series
                && let Some(last) = self.tiles.last().filter(|tile| tile.group.is_empty())
            {
                let standalone = l10n.count("library-count-standalones", last.books.len());
                return if count == 1 {
                    standalone
                } else {
                    format!("{} · {standalone}", format::browse_counted(browse, count - 1, l10n))
                };
            }
            return if count == 0 && self.scanning {
                l10n.t("library-scanning").into_owned()
            } else {
                format::browse_counted(browse, count, l10n)
            };
        }
        let books = self.books.len() + self.tiles.iter().map(|t| t.books.len()).sum::<usize>();
        match self.tiles.len() {
            0 => counted(books, CountNoun::Book, l10n),
            n => format!(
                "{} · {}",
                format::browse_counted(Browse::Series, n, l10n),
                counted(books, CountNoun::Book, l10n)
            ),
        }
    }
    /// Shown when a view of groups has nothing in it.
    #[cfg(test)]
    pub(super) fn groups_empty_message(&self) -> String {
        self.groups_empty_message_with(self.l10n)
    }
    pub(super) fn groups_empty_message_with(&self, l10n: L10n) -> String {
        if self.scanning {
            return l10n.t("library-finding-books-ellipsis").into_owned();
        }
        if self.status_waiting() {
            return l10n.t("library-loading-states").into_owned();
        }
        let key = match (self.navigation.browse, self.navigation.group.is_some()) {
            (_, true) => "library-empty-group",
            (Browse::Series, _) => "library-empty-series",
            (Browse::Genres, _) => "library-empty-genres",
            _ => "library-empty-books",
        };
        l10n.t(key).into_owned()
    }
    /// Goes to the top of `browse`, keeping each place's page.
    pub(super) fn set_browse(&mut self, browse: Browse, cx: &mut EventCx) {
        if browse == self.navigation.browse && self.is_top_level() {
            return;
        }
        log::info!("browse by: {browse:?}");
        self.end_selection(cx);
        let old_grid = self.grid.rect();
        self.navigation.set_page(self.pager.page);
        self.navigation.browse = browse;
        (self.navigation.group, self.navigation.series) = (None, None);
        if browse == Browse::Folders {
            self.navigation.folder = self.collections.single_root(&self.roots).map(std::path::Path::to_owned);
        }
        self.pager.page = self.navigation.page();
        self.refresh(cx.theme);
        self.sync_scanning_dots(cx.now);
        self.save_navigation();
        self.refresh_grid(cx, old_grid);
        cx.redraw();
    }
    /// Opens a place in the current view of groups: `None` is its top.
    pub(super) fn open_group(&mut self, group: Option<String>, series: Option<String>, cx: &mut EventCx) {
        self.end_selection(cx);
        let started = std::time::Instant::now();
        let old_grid = self.grid.rect();
        self.navigation.set_page(self.pager.page);
        (self.navigation.group, self.navigation.series) = (group, series);
        self.pager.page = self.navigation.page();
        self.refresh(cx.theme);
        self.sync_scanning_dots(cx.now);
        self.save_navigation();
        self.refresh_grid(cx, old_grid);
        log::info!("group switch: prepared in {:?}", started.elapsed());
    }
    /// Back: from a series to its group, from a group to the view's top.
    pub(super) fn group_back(&mut self, cx: &mut EventCx) {
        let group = self.navigation.series.is_some().then(|| self.navigation.group.clone()).flatten();
        self.open_group(group, None, cx);
    }
    pub(super) fn tile(&self, i: usize) -> Option<&GroupTile> {
        i.checked_sub(self.folders.len()).and_then(|i| self.tiles.get(i))
    }
    /// The books `tile` previews: the prefix of its pick the mode uses.
    pub(super) fn tile_previews(&self, tile: &GroupTile) -> Vec<&Book> {
        let picks = self.previews.get_group(&tile.place).unwrap_or_default();
        picks.iter().take(self.folder_preview.slots()).filter_map(|&i| self.index.books.get(i)).collect()
    }
    /// The search scope of the location shown: its books and its sub-folders'.
    pub(super) fn group_scope(&self) -> Option<Scope> {
        self.navigation.group.as_ref()?;
        let paths = self
            .shown_books()
            .map(|b| b.path.clone())
            .chain(
                self.tiles
                    .iter()
                    .flat_map(|t| &t.books)
                    .filter_map(|&i| self.index.books.get(i))
                    .map(|b| b.path.clone()),
            )
            .collect();
        let name = self.breadcrumb_with(self.l10n).pop().unwrap_or_default();
        Some(Scope::Group(name, Arc::new(paths)))
    }
    pub(super) fn tile_ids(&self, tile: &GroupTile) -> Vec<String> {
        tile.books.iter().filter_map(|&i| self.index.books.get(i)).map(|b| b.id.clone()).collect()
    }
    pub(super) fn open_group_menu(&mut self, i: usize, anchor: Point, t: &Theme) {
        let Some(tile) = self.tile(i) else { return };
        let ids = self.tile_ids(tile);
        let group = tile.group.clone();
        let series = tile.series.clone();
        let (mark_finished, mark_item) = self.mark_all_item(&ids, self.l10n);
        let actions = vec![GroupAction::Open, GroupAction::MarkAll(mark_finished), GroupAction::Search];
        let items = vec![
            (Some(Icon::Folder), self.l10n.t("library-action-open").into_owned()),
            mark_item,
            (Some(Icon::Search), self.l10n.t("library-action-search-group").into_owned()),
        ];
        let area = Rect { y: self.screen.y + t.top_bar, h: self.screen.h - t.top_bar, ..self.screen };
        let menu = PopupMenu::open(items, anchor, area, t);
        self.overlay = Some(Overlay::Menu(MenuTarget::Group(group, series, actions), menu));
        self.grid.on_gesture(&Gesture::Cancel(anchor));
    }
    /// A group's menu choice; the tile is found again by where it leads.
    pub(super) fn group_menu_chosen(
        &mut self,
        group: String,
        series: Option<String>,
        action: GroupAction,
        cx: &mut EventCx,
    ) {
        let Some(tile) = self.tiles.iter().find(|t| t.group == group && t.series == series) else { return };
        match action {
            GroupAction::Open => self.open_group(Some(group), series, cx),
            GroupAction::MarkAll(finished) => {
                let ids = self.tile_ids(tile);
                let name = tile.name.clone();
                self.ask_mark_books(name, ids, finished, false, cx);
            }
            GroupAction::Search => {
                self.open_group(Some(group), series, cx);
                self.toggle_search(cx);
            }
        }
    }

    /// Browse by shows in the Library at every level, outside Search and
    /// selection.
    pub(super) fn show_browse(&self) -> bool {
        !self.is_home() && self.search.is_none() && self.selection.is_none()
    }
    /// Right of the path, left of Sort, New folder or the pager, whichever
    /// comes first; returns the room it leaves the path.
    pub(super) fn place_browse(&mut self, controls_right: i32, t: &Theme) -> i32 {
        if !self.show_browse() {
            self.browse_rect = Rect::default();
            return controls_right;
        }
        let letters = format::browse_label(self.navigation.browse, self.l10n).chars().count() as f32;
        let w = t.mm(letters * BROWSE_LETTER_MM + 1.0 + 2.0 * BROWSE_PAD_MM) + t.icon_small;
        let cy = self.sort_button.rect().center().y;
        self.browse_rect = Rect::new(controls_right - w, cy - t.target / 2, w, t.target);
        self.browse_rect.x - t.mm(1.0)
    }
    pub(super) fn draw_browse(&self, cx: &mut DrawCx) {
        if !self.show_browse() || self.browse_rect.w == 0 {
            return;
        }
        let t = cx.theme;
        let label = format::browse_label(self.navigation.browse, cx.l10n);
        let style = t.small.weight(Weight::SemiBold);
        let chevron = t.icon_small;
        let pad = t.mm(BROWSE_PAD_MM);
        let (outline, text_w) = self.browse_outline(cx.text, t, cx.l10n);
        let h = outline.h;
        let fg = if self.browse_press.is_down() {
            cx.canvas.fill_rounded_rect(outline, t.radius, INK_FILL);
            cx.hint(outline, RefreshMode::Fast);
            PAPER
        } else {
            cx.canvas.stroke_rounded_rect(outline, t.radius, t.border as f32, INK);
            INK
        };
        let text = Rect::new(outline.x + pad, outline.y, text_w, h);
        cx.line(&label, style.gray(fg), text, HAlign::Left);
        let icon = Rect::new(outline.right() - pad - chevron, outline.y, chevron, h);
        cx.icon(Icon::ChevronDown, icon, chevron, fg);
    }
    /// The button's outline at the right of its slot, and its label's width.
    fn browse_outline(&self, text: &mut crate::gfx::TextRenderer, t: &Theme, l10n: L10n) -> (Rect, i32) {
        let style = t.small.weight(Weight::SemiBold);
        let label = format::browse_label(self.navigation.browse, l10n);
        let text_w = text.width(&label, style).ceil() as i32 + 1;
        let w = (text_w + t.mm(1.0) + t.icon_small + 2 * t.mm(BROWSE_PAD_MM)).min(self.browse_rect.w);
        let (r, h) = (self.browse_rect, t.mm(BROWSE_H_MM));
        (Rect::new(r.right() - w, r.center().y - h / 2, w, h), text_w)
    }
    /// The path's drawn width: up to the outline, which is often narrower
    /// than the slot sized by letter count (`All books` on a 6" screen).
    pub(super) fn path_text_width(&self, text: &mut crate::gfx::TextRenderer, t: &Theme, l10n: L10n) -> i32 {
        if !self.show_browse() || self.browse_rect.w == 0 {
            return self.path_rect.w;
        }
        let outline = self.browse_outline(text, t, l10n).0;
        (outline.x - t.mm(1.0) - self.path_rect.x).max(self.path_rect.w)
    }
    pub(super) fn open_browse_menu(&mut self, t: &Theme) {
        let items = Browse::ALL.iter().map(|&b| (None, format::browse_label(b, self.l10n).into_owned())).collect();
        let area = Rect { y: self.screen.y + t.top_bar, h: self.screen.h - t.top_bar, ..self.screen };
        let anchor = Point::new(self.browse_rect.center().x, self.browse_rect.bottom());
        let mut menu = PopupMenu::open_with_row(items, anchor, area, t, t.mm(SORT_ROW_MM));
        menu.set_checked(Browse::ALL.iter().position(|&b| b == self.navigation.browse));
        self.overlay = Some(Overlay::Browse(menu));
    }

    /// A group's tile: its preview or the folder icon, its name below.
    pub(super) fn draw_group_tile(&mut self, cx: &mut DrawCx, i: usize, cell: Rect) {
        let t = cx.theme;
        let Some(tile) = self.tile(i) else { return };
        let r = self.folder_rect(cell, false, t);
        let count = tile.books.len();
        let name = tile.name.clone();
        let picks: Vec<&Book> = self
            .previews
            .get_group(&tile.place)
            .unwrap_or_default()
            .iter()
            .take(self.folder_preview.slots())
            .filter_map(|&i| self.index.books.get(i))
            .collect();
        let tile = folder_tile::Tile {
            mode: self.folder_preview,
            books: &picks,
            count,
            r,
            cell,
            name: &name,
            subtitle: counted(count, CountNoun::Book, cx.l10n),
            pressed: self.grid.pressed() == Some(i),
            ui_hint: self.grid.pressed() != Some(i) && self.selection.is_none(),
        };
        folder_tile::draw_tile(cx, tile, &self.store, &mut self.thumbnails);
    }
}

/// `parts` joined by › in `width`; too wide, the middle goes, then the
/// view's name (Browse by shows it), so the place itself stays readable.
pub(super) fn fit_breadcrumb(
    text: &mut crate::gfx::TextRenderer,
    parts: &[String],
    style: TextStyle,
    width: i32,
) -> String {
    if parts.len() <= 1 {
        return parts.first().cloned().unwrap_or_default();
    }
    let isolated: Vec<String> = parts.iter().map(|p| crate::gfx::isolate_bidi(p).into_owned()).collect();
    let joined = isolated.join(" › ");
    let [first, .., last] = isolated.as_slice() else { return joined };
    if text.width(&joined, style) <= width as f32 {
        return joined;
    }
    let middle = format!("{first} › … › {last}");
    if parts.len() > 2 && text.width(&middle, style) <= width as f32 { middle } else { parts.last().unwrap().clone() }
}
