//! Settings' main list: the eight categories, each with a line of its
//! current values (`PageId::summary`), in one column, or two where eight
//! rows don't fit (a 6" screen held sideways). Updates carries the update
//! dot while one is available. Rows reach the screen edges, their text
//! inset by the margin. 🔍 at the right of the top bar opens search.
use crate::geom::{Point, Rect};
use crate::gfx::Icon;
use crate::screens::{Action, EventCx, RelayoutState, Screen};
use crate::ui::gesture::Gesture;
use crate::ui::theme::Theme;
use crate::ui::widget::DrawCx;
use crate::ui::widgets::{IconButton, List, ListEvent, TopBar, list};

use super::search::SettingsSearch;
use super::{Env, PageId, SettingsScreen};

/// The rows in each column.
const ROWS: usize = PageId::CATEGORIES.len();

pub(super) struct SettingsList {
    top: TopBar,
    search: IconButton,
    env: Env,
    /// One list per column, the categories in order down the first.
    columns: Vec<List>,
    /// The summaries and the update dot as last drawn.
    shown: (Vec<String>, bool),
    /// What `shown` was made from (`inputs`), as last drawn.
    inputs_seen: Option<Inputs>,
}

/// Everything the summaries and the dot are read from, beyond what never
/// changes on a device: a change to any of them changes this. Cheap to
/// read on every wake, unlike the summaries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Inputs {
    settings: u64,
    /// The orientation shown (Display, without auto-rotate).
    orientation: crate::platform::Orientation,
    /// Wi-Fi on or off (Wi-Fi).
    wifi: Option<bool>,
    /// An update check or download (Updates, the dot).
    updates: u64,
}

impl SettingsList {
    pub(super) fn new(t: &Theme, screen: Rect, env: Env) -> Self {
        let mut top = TopBar::new(env.store.l10n().t("settings-title"), true);
        top.place(screen, t);
        // At the right end, as the back arrow is at the left; the battery
        // beside it.
        let mut search = IconButton::new(Icon::Search);
        let x = screen.right() - t.margin - t.target / 2 + t.mm(2.0);
        search.place_at(Point::new(x, top.rect().center().y), t);
        top.trailing = screen.right() - search.rect().x + t.mm(32.0);
        let mut this = Self { top, search, env, columns: Vec::new(), shown: (Vec::new(), false), inputs_seen: None };
        this.place(t, screen);
        this
    }

    /// One column of rows at least `t.row` high, or else two; rows at most
    /// `t.row2` high, for their two lines.
    fn place(&mut self, t: &Theme, screen: Rect) {
        let top = screen.y + t.top_bar + t.mm(2.0);
        let area = Rect::new(screen.x, top, screen.w, screen.bottom() - t.margin - top);
        let one = area.h / ROWS as i32 >= t.row;
        let per = if one { ROWS } else { ROWS.div_ceil(2) };
        let row_h = (area.h / per as i32).min(t.row2);
        let columns = if one { vec![area] } else { vec![area.split_left(area.w / 2).0, area.split_left(area.w / 2).1] };
        self.columns = columns
            .into_iter()
            .map(|rect| {
                let mut list = List::new(Vec::new());
                list.place(Rect { h: row_h * per as i32, ..rect }, row_h, t.margin);
                list
            })
            .collect();
        let per = self.per_column();
        let l10n = self.env.store.l10n();
        for (i, list) in self.columns.iter_mut().enumerate() {
            list.rows = PageId::CATEGORIES[i * per..((i + 1) * per).min(ROWS)]
                .iter()
                .map(|id| list::Row::new(id.title(l10n)).icon(id.icon()).chevron())
                .collect();
        }
    }

    /// What the back arrow, 🔍 and the rows show pressed.
    fn pressed(&self) -> (bool, bool, Option<(usize, usize)>) {
        let row = self
            .columns
            .iter()
            .enumerate()
            .find_map(|(c, list)| (0..list.rows.len()).find(|&k| list.is_pressed(k)).map(|k| (c, k)));
        (self.top.is_pressed(), self.search.is_pressed(), row)
    }

    /// A touch to the top bar, 🔍 and the rows: the page it opens, or Back.
    fn route(&mut self, g: &Gesture, cx: &mut EventCx) -> Action {
        if self.top.on_gesture(g) {
            return Action::Pop;
        }
        if self.search.on_gesture(g) {
            return Action::Push(Box::new(SettingsSearch::new(cx.theme, cx.screen, self.env.clone(), "")));
        }
        let per = self.per_column();
        for (c, list) in self.columns.iter_mut().enumerate() {
            if let Some(ListEvent::Tapped(k)) = list.on_gesture(g) {
                let id = PageId::CATEGORIES[c * per + k];
                return Action::Push(id.open(cx.theme, cx.screen, &self.env));
            }
        }
        Action::None
    }

    fn per_column(&self) -> usize {
        ROWS.div_ceil(self.columns.len().max(1))
    }

    fn inputs(&self) -> Inputs {
        let store = &self.env.store;
        Inputs {
            settings: store.settings_saves(),
            orientation: store.orientation(),
            wifi: store.wifi().status().enabled(),
            updates: store.updates().revision(),
        }
    }

    /// The summaries and the dot as they are now.
    fn current(&self) -> (Vec<String>, bool) {
        let store = &self.env.store;
        let summaries = PageId::CATEGORIES.iter().map(|id| id.summary(store)).collect();
        (summaries, store.updates().status().update().is_some())
    }

    /// Where category `i`'s row is, for tests and captures.
    #[cfg(test)]
    pub(super) fn row_rect(&self, i: usize) -> Rect {
        let per = self.per_column();
        self.columns[i / per].row_rect(i % per)
    }

    /// Category `i`'s summary as last drawn.
    #[cfg(test)]
    pub(super) fn summary(&self, i: usize) -> &str {
        &self.shown.0[i]
    }

    /// Where 🔍 is.
    #[cfg(test)]
    pub(super) fn search_rect(&self) -> Rect {
        self.search.rect()
    }

    #[cfg(test)]
    pub(super) fn columns(&self) -> usize {
        self.columns.len()
    }
}

impl Screen for SettingsList {
    fn name(&self) -> &'static str {
        "Settings"
    }

    fn relayout_state(&self, state: &mut RelayoutState) {
        state.settings.push(SettingsScreen::List);
    }

    fn can_auto_turn(&self) -> bool {
        true
    }

    fn on_return(&mut self, cx: &mut EventCx) {
        cx.redraw();
    }

    fn draw(&mut self, cx: &mut DrawCx) {
        let t = cx.theme;
        self.top.draw(cx);
        self.search.draw(cx);
        let bar = self.top.rect().inset_xy(t.margin, 0);
        cx.battery(Rect { w: self.search.rect().x - t.mm(1.0) - bar.x, ..bar });
        // Read before the summaries: a change between the two only costs
        // another look on the next wake.
        let inputs = self.inputs();
        if self.inputs_seen != Some(inputs) {
            self.inputs_seen = Some(inputs);
            self.shown = self.current();
            let per = self.per_column();
            let (summaries, dot) = &self.shown;
            for (c, list) in self.columns.iter_mut().enumerate() {
                for (k, row) in list.rows.iter_mut().enumerate() {
                    let i = c * per + k;
                    row.sub = Some(summaries[i].clone());
                    row.dot = *dot && PageId::CATEGORIES[i] == PageId::Updates;
                }
            }
        }
        for list in &self.columns {
            list.draw(cx);
        }
    }

    /// Redraws only for a press shown or lifted, or a page opening.
    fn on_gesture(&mut self, g: Gesture, cx: &mut EventCx) -> Action {
        let before = self.pressed();
        let action = self.route(&g, cx);
        if !matches!(action, Action::None) || self.pressed() != before {
            cx.redraw();
        }
        action
    }

    /// A summary or the update dot changed: a setting saved elsewhere, a
    /// finished update check, Wi-Fi turning on.
    fn on_background(&mut self, cx: &mut EventCx) {
        let inputs = self.inputs();
        if self.inputs_seen == Some(inputs) {
            return;
        }
        if self.current() != self.shown {
            cx.redraw();
        } else {
            self.inputs_seen = Some(inputs);
        }
    }
}
