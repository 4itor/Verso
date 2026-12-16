//! Settings → Display → Interface → Top Drawer: which tiles the drawer shows and in
//! what order (`Settings::drawer_tiles`). Shown tiles are numbered in
//! drawer order with ▲/▼, Settings pinned last; tapping a number turns a
//! tile off, and tapping a tile under More tiles adds it just before
//! Settings, up to `MAX_DRAWER_TILES`. Bluetooth is listed only once a
//! reading found it (`Store::has_bluetooth`), Page turn animation only
//! where the display can, Swap page buttons only where there are page
//! buttons, and Progress sync only while it isn't Off; unlisted, a tile stays where it was saved. Every change saves at once. Like Library folders it's a list,
//! not settings, so it is a screen of its own and pages where the rows
//! don't fit.
use std::borrow::Cow;
use std::ops::Range;

use crate::geom::Rect;
use crate::gfx::HAlign;
use crate::i18n::L10n;
use crate::screens::top_drawer::{Tile, TileSupport, shown_tiles};
use crate::screens::{Action, EventCx, RelayoutState, Screen};
use crate::store::{DRAWER_TILES, MAX_DRAWER_TILES, Store, fix_drawer_tiles};
use crate::ui::gesture::Gesture;
use crate::ui::theme::{INK2, Theme};
use crate::ui::widget::DrawCx;
use crate::ui::widgets::{Button, ButtonKind, List, ListEvent, Pager, PagerEvent, Row, TopBar};

use super::layout::{CONTROL_MM, LABEL_MM};
use super::{PageId, SettingsScreen, save};

/// Below the top bar, and above the bottom edge.
const TOP_MM: f32 = 2.5;
const BOTTOM_MM: f32 = 3.0;
/// Above More tiles and above Reset to default.
const GAP_MM: f32 = 3.0;

/// The line under a tile in More tiles.
fn note(tile: Tile, l10n: L10n) -> String {
    match tile {
        Tile::Wifi => l10n.t("drawer-tile-wifi-note").into_owned(),
        Tile::Bluetooth => l10n.t("drawer-tile-bluetooth-note").into_owned(),
        Tile::Ssh => l10n.t("drawer-tile-ssh-note").into_owned(),
        Tile::DarkMode => l10n.t("drawer-tile-dark-note").into_owned(),
        Tile::Orientation => l10n.t("drawer-tile-orientation-note").into_owned(),
        Tile::Refresh => l10n.t("drawer-tile-refresh-note").into_owned(),
        Tile::Transfer => l10n.t("drawer-tile-transfer-note").into_owned(),
        Tile::Calibre => l10n.t("drawer-tile-calibre-note").into_owned(),
        Tile::Settings => l10n.t("drawer-tile-settings-note").into_owned(),
        Tile::Sleep => l10n.t("drawer-tile-sleep-note").into_owned(),
        Tile::Exit => l10n.fmt("drawer-tile-exit-note", &[("device", crate::platform::device_name().into())]),
        Tile::Report => l10n.t("drawer-tile-report-note").into_owned(),
        Tile::PageAnimation => l10n.t("drawer-tile-page-animation-note").into_owned(),
        Tile::SwapPageButtons => l10n.t("drawer-tile-swap-buttons-note").into_owned(),
        Tile::Sync => l10n.t("drawer-tile-sync-note").into_owned(),
        Tile::Screenshot => {
            l10n.count("drawer-tile-screenshot-note", crate::screens::top_drawer::SCREENSHOT_DELAY.as_secs() as usize)
        }
        Tile::About => l10n.t("drawer-tile-about-note").into_owned(),
    }
}

/// The tiles this device can show.
fn support(store: &Store) -> TileSupport {
    TileSupport {
        bluetooth: store.has_bluetooth(),
        page_animation: store.has_page_animation(),
        page_buttons: store.has_page_buttons(),
        sync: store.settings().progress_sync.on,
    }
}

/// The tiles shown on this device: the count on Display's row.
pub(super) fn summary(store: &Store) -> String {
    let count = shown_tiles(&store.settings().drawer_tiles, support(store)).len();
    store.l10n().count("drawer-tiles-count", count)
}

/// The saved tiles and the edits the page makes to them.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Tiles {
    saved: Vec<Tile>,
    support: TileSupport,
}

impl Tiles {
    fn read(store: &Store) -> Self {
        Self { saved: store.settings().drawer_tiles, support: support(store) }
    }

    /// In drawer order, Settings last.
    fn shown(&self) -> Vec<Tile> {
        shown_tiles(&self.saved, self.support)
    }

    /// The device's other tiles, in `Tile::ALL` order.
    fn more(&self) -> Vec<Tile> {
        let shown = self.shown();
        Tile::ALL.into_iter().filter(|&t| !shown.contains(&t) && self.support.has(t)).collect()
    }

    /// Without `tile`; Settings stays.
    fn without(&self, tile: Tile) -> Option<Vec<Tile>> {
        (tile != Tile::Settings).then(|| self.saved.iter().copied().filter(|&k| k != tile).collect())
    }

    /// With `tile` just before Settings; None when the drawer is full.
    fn with(&self, tile: Tile) -> Option<Vec<Tile>> {
        if self.shown().len() >= MAX_DRAWER_TILES {
            return None;
        }
        let mut tiles = self.saved.clone();
        tiles.insert(tiles.iter().position(|&k| k == Tile::Settings).unwrap_or(tiles.len()), tile);
        Some(tiles)
    }

    /// With `tile` swapped with the shown tile above or below it; None at
    /// either end, and for Settings.
    fn shifted(&self, tile: Tile, up: bool) -> Option<Vec<Tile>> {
        let shown = self.shown();
        let i = shown.iter().position(|&k| k == tile)?;
        let other = *shown.get(if up { i.checked_sub(1)? } else { i + 1 })?;
        if tile == Tile::Settings || other == Tile::Settings {
            return None;
        }
        let mut tiles = self.saved.clone();
        let (a, b) = (tiles.iter().position(|&k| k == tile)?, tiles.iter().position(|&k| k == other)?);
        tiles.swap(a, b);
        Some(tiles)
    }
}

/// One line of the page, top to bottom.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Line {
    ShownLabel,
    /// The shown tile at this index.
    Shown(usize),
    MoreLabel,
    More(usize),
    Reset,
}

impl Line {
    fn height(self, t: &Theme, first: bool) -> i32 {
        let gap = if first { 0 } else { t.mm(GAP_MM) };
        match self {
            Line::ShownLabel => t.mm(LABEL_MM),
            Line::MoreLabel => gap + t.mm(LABEL_MM),
            Line::Shown(_) | Line::More(_) => t.target,
            Line::Reset => gap + t.mm(CONTROL_MM),
        }
    }
}

/// `lines` split into pages: all on one if they fit `room`, else pages of
/// `paged` (the room above the pager). A label goes with the row under it.
fn paginate(lines: &[Line], t: &Theme, room: i32, paged: i32) -> Vec<Range<usize>> {
    let total: i32 = lines.iter().enumerate().map(|(i, l)| l.height(t, i == 0)).sum();
    if total <= room {
        return std::iter::once(0..lines.len()).collect();
    }
    let mut pages = Vec::new();
    let (mut start, mut y) = (0, 0);
    for (i, &line) in lines.iter().enumerate() {
        let mut need = line.height(t, i == start);
        if matches!(line, Line::ShownLabel | Line::MoreLabel)
            && let Some(next) = lines.get(i + 1)
        {
            need += next.height(t, false);
        }
        if i > start && y + need > paged {
            pages.push(start..i);
            (start, y) = (i, 0);
        }
        y += line.height(t, i == start);
    }
    pages.push(start..lines.len());
    pages
}

/// Settings → Display → Interface → Top Drawer.
pub(super) struct DrawerScreen {
    top: TopBar,
    store: Store,
    /// Below the top bar, between the margins.
    content: Rect,
    tiles: Tiles,
    lines: Vec<Line>,
    pages: Vec<Range<usize>>,
    /// This page's section labels, with Shown's count.
    labels: Vec<(Rect, Cow<'static, str>, Option<String>)>,
    /// This page's shown and more rows, and the tile index each row is.
    shown: List,
    shown_rows: Vec<usize>,
    more: List,
    more_rows: Vec<usize>,
    reset: Button,
    /// Whether this page has Reset to default.
    reset_here: bool,
    pager: Pager,
    /// `Store::settings_saves` when the tiles were read.
    settings_seen: u64,
}

impl DrawerScreen {
    pub(super) fn new(t: &Theme, screen: Rect, store: Store) -> Self {
        let l10n = store.l10n();
        let mut top = TopBar::new(PageId::TopDrawer.title(l10n), true);
        top.show_battery = true;
        top.place(screen, t);
        let below = screen.split_top(t.top_bar).1;
        let content = Rect::new(
            below.x + t.margin,
            below.y + t.mm(TOP_MM),
            below.w - 2 * t.margin,
            below.h - t.mm(TOP_MM) - t.mm(BOTTOM_MM),
        );
        let mut pager = Pager::new(1);
        let pager_h = t.mm(11.0);
        pager.place(Rect::new(content.x, screen.bottom() - t.margin - pager_h, content.w, pager_h), t);
        let mut this = Self {
            top,
            settings_seen: store.settings_saves(),
            tiles: Tiles::read(&store),
            store,
            content,
            lines: Vec::new(),
            pages: Vec::new(),
            labels: Vec::new(),
            shown: List::new(Vec::new()),
            shown_rows: Vec::new(),
            more: List::new(Vec::new()),
            more_rows: Vec::new(),
            reset: Button::new(l10n.t("action-reset-default"), ButtonKind::Secondary),
            reset_here: false,
            pager,
        };
        this.load(t);
        this
    }

    /// Reads the tiles again and lays out the page.
    fn load(&mut self, t: &Theme) {
        self.settings_seen = self.store.settings_saves();
        self.tiles = Tiles::read(&self.store);
        let (shown, more) = (self.tiles.shown(), self.tiles.more());
        self.lines = std::iter::once(Line::ShownLabel)
            .chain((0..shown.len()).map(Line::Shown))
            .chain((!more.is_empty()).then_some(Line::MoreLabel))
            .chain((0..more.len()).map(Line::More))
            .chain([Line::Reset])
            .collect();
        let paged = self.pager.rect().y - t.mm(2.0) - self.content.y;
        self.pages = paginate(&self.lines, t, self.content.h, paged);
        let page = self.pager.page.min(self.pages.len() - 1);
        self.pager.set(page, self.pages.len());
        self.place(t);
    }

    /// Lays out the current page's lines.
    fn place(&mut self, t: &Theme) {
        let (shown, more) = (self.tiles.shown(), self.tiles.more());
        let l10n = self.store.l10n();
        let c = self.content;
        let (mut y, mut shown_y, mut more_y) = (c.y, None, None);
        self.labels.clear();
        (self.shown_rows, self.more_rows, self.reset_here) = (Vec::new(), Vec::new(), false);
        let range = self.pages[self.pager.page].clone();
        for (i, &line) in self.lines[range.clone()].iter().enumerate() {
            let h = line.height(t, i == 0);
            let bottom = Rect::new(c.x, y + h - t.mm(LABEL_MM), c.w, t.mm(LABEL_MM));
            match line {
                Line::ShownLabel => {
                    let count = l10n
                        .fmt("drawer-shown-count", &[("shown", shown.len().into()), ("max", MAX_DRAWER_TILES.into())]);
                    self.labels.push((bottom, l10n.t("drawer-shown"), Some(count)));
                }
                Line::MoreLabel => self.labels.push((bottom, l10n.t("drawer-more-tiles"), None)),
                Line::Shown(k) => {
                    shown_y.get_or_insert(y);
                    self.shown_rows.push(k);
                }
                Line::More(k) => {
                    more_y.get_or_insert(y);
                    self.more_rows.push(k);
                }
                Line::Reset => {
                    self.reset.place(Rect::new(c.x, y + h - t.mm(CONTROL_MM), c.w, t.mm(CONTROL_MM)), t);
                    self.reset_here = true;
                }
            }
            y += h;
        }
        // The last movable tile is the one before Settings.
        let last = shown.len().saturating_sub(1);
        let rows = self
            .shown_rows
            .iter()
            .map(|&k| {
                let tile = shown[k];
                let row = Row::new(tile.label(l10n)).icon(tile.icon()).inert();
                match tile {
                    Tile::Settings => row.pinned(k + 1).value(l10n.t("drawer-always-last")),
                    _ => row.rank(Some(k + 1)).reorder(k > 0, k + 1 < last),
                }
            })
            .collect();
        place_list(&mut self.shown, rows, shown_y, t, c);
        let rows = self
            .more_rows
            .iter()
            .map(|&k| Row::new(more[k].label(l10n)).sub(note(more[k], l10n)).icon(more[k].icon()).rank(None))
            .collect();
        place_list(&mut self.more, rows, more_y, t, c);
        self.reset.enabled = self.tiles.saved != DRAWER_TILES;
    }

    /// Saves `tiles` and shows them.
    fn save(&mut self, tiles: Vec<Tile>, cx: &mut EventCx) {
        save(&self.store, cx, "settings-what-drawer-tiles", |s| s.drawer_tiles = fix_drawer_tiles(tiles));
        self.load(cx.theme);
    }

    /// Turns to the page with shown tile `tile`.
    fn show_tile(&mut self, tile: Tile, t: &Theme) {
        let Some(k) = self.tiles.shown().iter().position(|&s| s == tile) else { return };
        if let Some(page) = self.pages.iter().position(|p| self.lines[p.clone()].contains(&Line::Shown(k))) {
            self.pager.set(page, self.pages.len());
            self.place(t);
        }
    }

    #[cfg(test)]
    fn shown_names(&self) -> Vec<String> {
        self.tiles.shown().iter().map(|t| t.label(L10n::default()).into_owned()).collect()
    }
}

/// Puts `rows` in `list` from `y`, one row each.
fn place_list(list: &mut List, rows: Vec<Row>, y: Option<i32>, t: &Theme, c: Rect) {
    let n = rows.len() as i32;
    list.rows = rows;
    list.slot = t.target;
    list.page = 0;
    list.place(Rect::new(c.x, y.unwrap_or(c.y), c.w, n * t.target), t.target, 0);
}

impl Screen for DrawerScreen {
    fn name(&self) -> &'static str {
        PageId::TopDrawer.log_name()
    }

    fn relayout_state(&self, state: &mut RelayoutState) {
        state.settings.push(SettingsScreen::Page(PageId::TopDrawer));
    }

    fn can_auto_turn(&self) -> bool {
        true
    }

    fn draw(&mut self, cx: &mut DrawCx) {
        let t = cx.theme;
        self.top.draw(cx);
        for (rect, label, count) in &self.labels {
            cx.section_label(label, *rect);
            if let Some(count) = count {
                cx.line(count, t.caption.gray(INK2), *rect, HAlign::Right);
            }
        }
        self.shown.draw(cx);
        self.more.draw(cx);
        if self.reset_here {
            self.reset.draw(cx);
        }
        self.pager.draw(cx);
    }

    fn on_key(&mut self, key: crate::platform::KeyAction, cx: &mut EventCx) -> Action {
        if self.pager.on_key(key).is_some() {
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

    /// The tiles changed elsewhere, or Bluetooth was found.
    fn on_background(&mut self, cx: &mut EventCx) {
        if self.store.settings_saves() != self.settings_seen
            || self.store.has_bluetooth() != self.tiles.support.bluetooth
        {
            let before = (self.tiles.shown(), self.tiles.more());
            self.load(cx.theme);
            if (self.tiles.shown(), self.tiles.more()) != before {
                // A held press would act on whichever tile moved under it.
                self.shown.cancel_press();
                self.more.cancel_press();
            }
            cx.redraw();
        }
    }
}

impl DrawerScreen {
    /// What shows pressed: the back arrow, the pager, the Shown and More
    /// tile lists and Reset.
    #[allow(clippy::type_complexity)]
    fn visual_state(
        &self,
    ) -> (bool, (usize, usize, bool, bool, bool), (usize, Option<usize>, bool), (usize, Option<usize>, bool), bool, bool)
    {
        (
            self.top.is_pressed(),
            self.pager.visual_state(),
            self.shown.visual_state(),
            self.more.visual_state(),
            self.reset_here && self.reset.is_pressed(),
            self.reset_here,
        )
    }

    fn gesture(&mut self, g: Gesture, cx: &mut EventCx) -> Action {
        if self.top.on_gesture(&g) {
            return Action::Pop;
        }
        let page = self.pager.page;
        if let Some(PagerEvent::Changed(_)) = self.pager.on_gesture(&g) {
            self.place(cx.theme);
            return Action::None;
        }
        if let Gesture::Swipe { dir, .. } = g
            && self.pager.on_swipe(dir).is_some()
        {
            if self.pager.page != page {
                self.place(cx.theme);
            }
            return Action::None;
        }
        if self.reset_here && self.reset.on_gesture(&g) {
            self.save(DRAWER_TILES.to_vec(), cx);
            return Action::None;
        }
        let (shown, more) = (self.tiles.shown(), self.tiles.more());
        match self.shown.on_gesture(&g) {
            Some(ListEvent::Lead(i)) => {
                if let Some(tiles) = self.tiles.without(shown[self.shown_rows[i]]) {
                    self.save(tiles, cx);
                }
            }
            Some(event @ (ListEvent::Up(i) | ListEvent::Down(i))) => {
                let tile = shown[self.shown_rows[i]];
                if let Some(tiles) = self.tiles.shifted(tile, matches!(event, ListEvent::Up(_))) {
                    self.save(tiles, cx);
                    self.show_tile(tile, cx.theme);
                }
            }
            _ => {}
        }
        if let Some(ListEvent::Lead(i) | ListEvent::Tapped(i)) = self.more.on_gesture(&g) {
            match self.tiles.with(more[self.more_rows[i]]) {
                Some(tiles) => self.save(tiles, cx),
                None => cx.toast(cx.l10n.t("drawer-full"), None),
            }
        }
        Action::None
    }
}

#[cfg(test)]
mod tests {
    use super::super::screen::tests::{back, draw, tap};
    use super::*;
    use crate::ui::fit::SCREENS;

    const PW: Rect = Rect { x: 0, y: 0, w: 1272, h: 1696 };

    /// The touch areas of a row's circle and of its ▲ and ▼.
    fn lead(list: &List, i: usize, t: &Theme) -> Rect {
        let r = list.row_rect(i);
        Rect::new(r.x, r.y, t.target, r.h)
    }
    fn up(list: &List, i: usize, t: &Theme) -> Rect {
        let r = list.row_rect(i);
        Rect::new(r.right() - 2 * t.target, r.y, t.target, r.h)
    }
    fn down(list: &List, i: usize, t: &Theme) -> Rect {
        let r = list.row_rect(i);
        Rect::new(r.right() - t.target, r.y, t.target, r.h)
    }

    /// Turning a tile off moves it to More tiles, and turning one on (its
    /// circle or its row) puts it just before Settings. Arrows move a tile
    /// one place and do nothing at the ends; Settings can't be turned off
    /// or moved. A thirteenth is refused with a toast, and Reset brings back
    /// the new-install set. Every change is saved at once.
    #[test]
    fn tiles_turn_on_and_off_move_and_reset() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::at(dir.path().join("data"));
        store.set_has_bluetooth();
        let t = Theme::for_dpi(300);
        let mut s = DrawerScreen::new(&t, PW, store.clone());
        draw(&mut s, &t, PW);
        assert_eq!(summary(&store), "7 tiles");
        assert!(!s.reset.enabled, "already the default");
        let more_row = |s: &DrawerScreen, tile| s.tiles.more().iter().position(|&k| k == tile).unwrap();
        let tap = |s: &mut DrawerScreen, rect| {
            let toast = tap(s, &t, PW, rect).1;
            draw(s, &t, PW);
            toast
        };
        // Off: Bluetooth.
        let r = lead(&s.shown, 1, &t);
        tap(&mut s, r);
        let shown = ["Wi-Fi", "Dark mode", "Orientation", "Refresh", "Wi-Fi transfer", "Settings"];
        assert_eq!(s.shown_names(), shown);
        assert_eq!(s.tiles.more()[0], Tile::Bluetooth);
        assert_eq!(store.settings().drawer_tiles, s.tiles.saved);
        // On: Calibre by its circle, Bluetooth by its row.
        let r = lead(&s.more, more_row(&s, Tile::Calibre), &t);
        tap(&mut s, r);
        let row = s.more.row_rect(more_row(&s, Tile::Bluetooth));
        tap(&mut s, row);
        let shown =
            ["Wi-Fi", "Dark mode", "Orientation", "Refresh", "Wi-Fi transfer", "Calibre", "Bluetooth", "Settings"];
        assert_eq!(s.shown_names(), shown);
        // ▲ moves Calibre up one; ▲ on the first and ▼ on the last before
        // Settings do nothing.
        let r = up(&s.shown, 5, &t);
        tap(&mut s, r);
        assert_eq!(s.shown_names()[4..6], ["Calibre", "Wi-Fi transfer"]);
        let before = s.tiles.saved.clone();
        let r = up(&s.shown, 0, &t);
        tap(&mut s, r);
        let r = down(&s.shown, 6, &t);
        tap(&mut s, r);
        // Settings: its circle, its row and where arrows would be.
        let settings = [lead(&s.shown, 7, &t), s.shown.row_rect(7), up(&s.shown, 7, &t), down(&s.shown, 7, &t)];
        for rect in settings {
            tap(&mut s, rect);
        }
        assert_eq!(s.tiles.saved, before);
        // The thirteenth: every other tile but Screenshot and Calibre is on, and sync adds one more.
        store
            .update_settings(|st| {
                st.drawer_tiles = fix_drawer_tiles(
                    Tile::ALL.into_iter().filter(|&k| !matches!(k, Tile::Sync | Tile::Screenshot | Tile::Calibre)),
                );
                st.progress_sync.on = true;
            })
            .unwrap();
        let mut s = DrawerScreen::new(&t, PW, store.clone());
        draw(&mut s, &t, PW);
        assert_eq!(s.tiles.more(), [Tile::Sync, Tile::Screenshot, Tile::Calibre]);
        let page = s.pages.iter().position(|p| s.lines[p.clone()].contains(&Line::More(0))).unwrap();
        s.pager.set(page, s.pages.len());
        s.place(&t);
        draw(&mut s, &t, PW);
        let before = s.tiles.saved.clone();
        let r = lead(&s.more, 0, &t);
        let toast = tap(&mut s, r);
        assert_eq!(toast.as_deref(), Some(L10n::default().t("drawer-full").as_ref()));
        assert_eq!((s.tiles.saved.clone(), summary(&store)), (before, "12 tiles".into()));
        // Reset, on the last page: the list no longer fits one.
        let pages = s.pages.len();
        s.pager.set(pages - 1, pages);
        s.place(&t);
        draw(&mut s, &t, PW);
        assert!(s.reset_here && s.reset.enabled);
        let r = s.reset.rect();
        tap(&mut s, r);
        assert_eq!(store.settings().drawer_tiles, DRAWER_TILES);
        assert!(matches!(super::super::screen::tests::tap(&mut s, &t, PW, back(&t)).0, Action::Pop));
    }

    /// Until a reading finds Bluetooth it isn't listed or counted, and it
    /// stays saved where it was through an edit. Page turn animation and Swap
    /// page buttons are listed only where the device has them, Progress sync
    /// only while it isn't Off.
    #[test]
    fn bluetooth_unfound_is_left_out_and_kept() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::at(dir.path().join("data"));
        let t = Theme::for_dpi(300);
        let mut s = DrawerScreen::new(&t, PW, store.clone());
        draw(&mut s, &t, PW);
        assert_eq!(summary(&store), "6 tiles");
        assert!(!s.shown_names().iter().any(|n| n == "Bluetooth") && !s.tiles.more().contains(&Tile::Bluetooth));
        assert!(!s.tiles.more().contains(&Tile::PageAnimation), "no animating display, no tile");
        assert!(!s.tiles.more().contains(&Tile::SwapPageButtons), "no page buttons, no tile");
        assert!(!s.tiles.more().contains(&Tile::Sync), "sync Off, no tile");
        let s2 = DrawerScreen::new(&t, PW, store.clone().with_page_animation(true).with_page_buttons(true));
        assert!(s2.tiles.more().contains(&Tile::PageAnimation) && s2.tiles.more().contains(&Tile::SwapPageButtons));
        store.update_settings(|s| s.progress_sync.on = true).unwrap();
        super::super::screen::tests::settle(&mut s, &t, PW);
        assert!(s.tiles.more().contains(&Tile::Sync), "listed once sync is on");
        store.update_settings(|s| s.progress_sync.on = false).unwrap();
        let wifi = lead(&s.shown, 0, &t);
        tap(&mut s, &t, PW, wifi);
        assert_eq!(store.settings().drawer_tiles[0], Tile::Bluetooth, "Wi-Fi off, Bluetooth kept");
        // Found later, under a held press: listed without reopening, and
        // the press doesn't land on the tile that moved under it.
        let first = lead(&s.shown, 0, &t).center();
        let gesture = |s: &mut DrawerScreen, g| {
            super::super::screen::tests::with_cx(&t, PW, &mut false, |cx| {
                s.on_gesture(g, cx);
            })
        };
        gesture(&mut s, Gesture::Down(first));
        store.set_has_bluetooth();
        super::super::screen::tests::settle(&mut s, &t, PW);
        assert_eq!(s.shown_names()[0], "Bluetooth");
        let saved = store.settings().drawer_tiles;
        gesture(&mut s, Gesture::Tap(first));
        assert_eq!(store.settings().drawer_tiles, saved, "nothing turned off");
    }

    /// Every line is on one page, inside the content and above the pager
    /// where there is one. A Paperwhite upright needs two pages with
    /// Bluetooth and 8 shown: adding the About tile put the list one line
    /// past what a single page holds.
    #[test]
    fn the_page_fits_or_pages_on_every_screen() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::at(dir.path().join("data"));
        store.set_has_bluetooth();
        store.update_settings(|s| s.drawer_tiles = crate::store::LEGACY_DRAWER_TILES.to_vec()).unwrap();
        for (w, h, dpi) in SCREENS {
            let (t, screen) = (Theme::for_dpi(dpi), Rect::new(0, 0, w, h));
            let mut s = DrawerScreen::new(&t, screen, store.clone());
            let pages = s.pages.clone();
            assert_eq!(pages.iter().map(|p| p.len()).sum::<usize>(), s.lines.len(), "{w}x{h}");
            if (w, h) == (1272, 1696) {
                assert_eq!(pages.len(), 2);
            }
            let bottom = if pages.len() > 1 { s.pager.rect().y } else { s.content.bottom() };
            for page in 0..pages.len() {
                s.pager.set(page, pages.len());
                s.place(&t);
                let mut parts: Vec<Rect> = s.labels.iter().map(|l| l.0).collect();
                parts.extend((0..s.shown_rows.len()).map(|i| s.shown.row_rect(i)));
                parts.extend((0..s.more_rows.len()).map(|i| s.more.row_rect(i)));
                parts.extend(s.reset_here.then(|| s.reset.rect()));
                for r in parts {
                    assert!(r.y >= s.content.y && r.bottom() <= bottom, "{w}x{h} page {page}: {r:?}");
                }
            }
        }
    }
}
