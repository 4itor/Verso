//! A small menu that pops up next to what was long-pressed: a white card with
//! a black border and a flat gray offset. Tap an item, or tap outside to close.
//! A menu can end with a labelled segmented choice (the sort menu's View).

use crate::geom::{Point, Rect};
use crate::gfx::{HAlign, Icon};
use crate::platform::RefreshMode;
use crate::ui::gesture::Gesture;
use crate::ui::theme::{INK, INK_FILL, PAPER, Theme};
use crate::ui::widget::{DrawCx, Press, PressEvent};
use crate::ui::widgets::Segmented;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuEvent {
    Chosen(usize),
    /// Another segment of the choice under the items was tapped.
    Switched(usize),
    /// The page under the items changed: the caller redraws the menu.
    Paged,
    Dismissed,
}

/// A labelled segmented control in its own row under a menu's items.
struct Choice {
    label: String,
    control: Segmented,
    /// The row, label and control together.
    rect: Rect,
    /// The current touch started on the control.
    touched: bool,
}

pub struct PopupMenu {
    pub items: Vec<(Option<Icon>, String)>,
    rect: Rect,
    row_h: i32,
    rows: usize,
    pressed: Option<usize>,
    press: Press,
    /// A touch started outside the card.
    outside: bool,
    enabled: Vec<bool>,
    /// The current choice, marked with a check at the right.
    checked: Option<usize>,
    choice: Option<Choice>,
    /// A paging menu's page: items slice by it, indices staying global.
    /// `None` is unpaged (every menu but the catalogue chooser).
    page: Option<usize>,
    /// How many items fit one page, when paged.
    per_page: usize,
    /// The pager's strip under the items, when paged.
    pager_rect: Rect,
    /// The pager's ‹ and › buttons' rects, when paged.
    prev_rect: Rect,
    next_rect: Rect,
}

impl PopupMenu {
    /// Opens the menu just below `anchor`, or above it if there's no room.
    /// If it fits neither (a short landscape screen), it opens beside the
    /// anchor instead. Always kept inside the screen margins.
    pub fn open(items: Vec<(Option<Icon>, String)>, anchor: Point, screen: Rect, theme: &Theme) -> Self {
        Self::open_with_row(items, anchor, screen, theme, theme.row)
    }

    /// [`open`](Self::open) with rows at most `row` tall.
    pub fn open_with_row(
        items: Vec<(Option<Icon>, String)>,
        anchor: Point,
        screen: Rect,
        theme: &Theme,
        row: i32,
    ) -> Self {
        Self::open_with_choice(items, anchor, screen, theme, row, None)
    }

    /// [`open_with_row`](Self::open_with_row) with `choice`, a label and
    /// its segmented control, in a touch-target-high row under the items.
    pub fn open_with_choice(
        items: Vec<(Option<Icon>, String)>,
        anchor: Point,
        screen: Rect,
        theme: &Theme,
        row: i32,
        choice: Option<(String, Segmented)>,
    ) -> Self {
        let m = theme.margin;
        let choice_h = if choice.is_some() { theme.target } else { 0 };
        let gap = theme.mm(2.0);
        let available_h = screen.h - 2 * m - 2 * theme.mm(1.0) - choice_h;
        let columns = if available_h / (items.len().max(1) as i32) < theme.target { 2 } else { 1 };
        let rows = items.len().max(1).div_ceil(columns);
        let w = theme.mm(70.0 * columns as f32).min(screen.w - 2 * m);
        let row_h = row.min(available_h / rows as i32);
        let h = row_h * rows as i32 + 2 * theme.mm(1.0) + choice_h;
        let centered = (anchor.x - w / 2).clamp(screen.x + m, screen.right() - m - w);
        let (below, above) = (anchor.y + gap, anchor.y - gap - h);
        let (x, y) = if below + h <= screen.bottom() - m {
            (centered, below)
        } else if above >= screen.y + m {
            (centered, above)
        } else {
            let right = anchor.x + gap;
            let x = if right + w <= screen.right() - m { right } else { anchor.x - gap - w };
            let y = (anchor.y - h / 2).clamp(screen.y + m, (screen.bottom() - m - h).max(screen.y + m));
            (x.clamp(screen.x + m, screen.right() - m - w), y)
        };
        let enabled = vec![true; items.len()];
        let choice = choice.map(|(label, mut control)| {
            let rect = Rect::new(x + theme.border, y + h - theme.mm(1.0) - choice_h, w - 2 * theme.border, choice_h);
            let inner = rect.inset_xy(theme.mm(4.0) - theme.border, theme.mm(1.0));
            let control_w = inner.w * 3 / 5;
            control.place(Rect::new(inner.right() - control_w, inner.y, control_w, inner.h));
            Choice { label, control, rect, touched: false }
        });
        Self {
            items,
            rect: Rect::new(x, y, w, h),
            row_h,
            rows,
            pressed: None,
            press: Press::default(),
            outside: false,
            enabled,
            checked: None,
            choice,
            page: None,
            per_page: 0,
            pager_rect: Rect::default(),
            prev_rect: Rect::default(),
            next_rect: Rect::default(),
        }
    }

    /// Pages this menu: at most `per_page` items show at once, with a
    /// ‹ › strip under them. Rows keep at least `theme.target` height.
    /// The menu's height is re-derived from its page's slice.
    pub fn paged(mut self, per_page: usize, theme: &Theme, row: i32) -> Self {
        self.page = Some(0);
        self.per_page = per_page.max(1);
        self.row_h = row.max(theme.target);
        self.relayout(theme);
        self
    }

    /// How many pages this menu has (1 when unpaged).
    pub fn pages(&self) -> usize {
        match self.page {
            None => 1,
            Some(_) => self.items.len().div_ceil(self.per_page.max(1)).max(1),
        }
    }

    /// The page shown now.
    pub fn page(&self) -> usize {
        self.page.unwrap_or(0)
    }

    /// The global indices shown on the current page.
    fn shown(&self) -> Vec<usize> {
        match self.page {
            None => (0..self.items.len()).collect(),
            Some(page) => {
                let from = page * self.per_page;
                let to = (from + self.per_page).min(self.items.len());
                (from..to).collect()
            }
        }
    }

    /// Re-derives the card's height from the current page's slice: rows
    /// at `row_h`, plus the pager strip when paged over one page.
    fn relayout(&mut self, theme: &Theme) {
        let shown = self.shown();
        let rows = shown.len().max(1);
        let choice_h = if self.choice.is_some() { theme.target } else { 0 };
        let pager_h = if self.pages() > 1 { theme.target } else { 0 };
        let h = self.row_h * rows as i32 + 2 * theme.mm(1.0) + choice_h + pager_h;
        self.rect.h = h;
        let y = self.rect.y;
        let items_bottom = y + theme.mm(1.0) + self.row_h * rows as i32;
        self.pager_rect = Rect::new(self.rect.x, items_bottom, self.rect.w, pager_h);
        let (counter_w, btn_w) = (theme.mm(32.0), theme.target);
        let cx = self.rect.center().x;
        self.prev_rect = Rect::new(cx - counter_w / 2 - btn_w, items_bottom, btn_w, pager_h);
        self.next_rect = Rect::new(cx + counter_w / 2, items_bottom, btn_w, pager_h);
        self.pressed = None;
    }

    /// Turns to `page`, clamped; the caller redraws. True when it moved.
    pub fn set_page(&mut self, page: usize, theme: &Theme) -> bool {
        let Some(current) = self.page else { return false };
        let target = page.min(self.pages() - 1);
        if target == current {
            return false;
        }
        self.page = Some(target);
        self.relayout(theme);
        true
    }

    /// Marks `item` as the current choice.
    pub fn set_checked(&mut self, item: Option<usize>) {
        self.checked = item;
    }

    #[cfg(test)]
    pub fn checked(&self) -> Option<usize> {
        self.checked
    }

    pub fn set_enabled(&mut self, item: usize, enabled: bool) {
        if let Some(value) = self.enabled.get_mut(item) {
            *value = enabled;
        }
    }

    pub fn rect(&self) -> Rect {
        self.rect
    }

    pub fn is_pressed(&self) -> Option<usize> {
        self.pressed.filter(|_| self.press.is_down())
    }

    /// What shows pressed or paged: the held item, the page, and the
    /// choice segment picked.
    pub fn visual_state(&self) -> (Option<usize>, usize, Option<usize>) {
        (self.is_pressed(), self.page(), self.choice.as_ref().map(|c| c.control.selected))
    }

    /// The area the menu covers, including its shadow.
    pub fn bounds(&self, theme: &Theme) -> Rect {
        self.rect.union(&self.rect.moved(theme.mm(1.0), theme.mm(1.0)))
    }

    fn columns(&self) -> usize {
        if self.page.is_some() { 1 } else { self.items.len().max(1).div_ceil(self.rows) }
    }
    /// Which of item `k`'s corners (top-left, top-right, bottom-left,
    /// bottom-right) lie in a corner of the card. Items fill column by
    /// column, by their slot among the shown ones.
    fn card_corners(&self, k: usize) -> [bool; 4] {
        let shown = self.shown();
        let slot = shown.iter().position(|&i| i == k).unwrap_or(0);
        let rows = if self.page.is_some() { shown.len().max(1) } else { self.rows };
        let (row, column) = (slot % rows, slot / rows);
        let (first, last) = (column == 0, column + 1 == self.columns());
        let (top, bottom) = (row == 0, row + 1 == rows);
        [top && first, top && last, bottom && first, bottom && last]
    }

    /// Where each shown item is, for routing taps (and tests), in global
    /// item order. A paging menu's are its page's slice only.
    pub fn item_rects(&self, theme: &Theme) -> Vec<Rect> {
        self.shown().into_iter().map(|k| self.item_rect(k, theme)).collect()
    }

    /// Where item `k` is: its slot among the shown items.
    fn item_rect(&self, k: usize, theme: &Theme) -> Rect {
        let shown = self.shown();
        let slot = shown.iter().position(|&i| i == k).unwrap_or(usize::MAX);
        let width = (self.rect.w - 2 * theme.border) / self.columns() as i32;
        let rows = if self.page.is_some() { shown.len().max(1) } else { self.rows };
        Rect::new(
            self.rect.x + theme.border + (slot / rows) as i32 * width,
            self.rect.y + theme.mm(1.0) + (slot % rows) as i32 * self.row_h,
            width,
            self.row_h,
        )
    }

    /// Where item `k`'s label goes: after its icon, before its check mark.
    pub fn text_rect(&self, k: usize, theme: &Theme) -> Rect {
        let ir = self.item_rect(k, theme);
        let mut x = ir.x + theme.mm(4.0) - theme.border;
        if self.items.get(k).is_some_and(|item| item.0.is_some()) {
            x += theme.icon_small + theme.mm(3.0);
        }
        let mut right = ir.right() - theme.mm(3.0);
        if self.checked == Some(k) {
            right -= theme.icon_small + theme.mm(2.0);
        }
        Rect::new(x, ir.y, right - x, ir.h)
    }

    /// The segmented control's rect, if the menu has a choice.
    pub fn choice_rect(&self) -> Option<Rect> {
        self.choice.as_ref().map(|c| c.control.rect())
    }

    /// A tap starting in the pager strip, turned as a page change.
    fn pager_tap(&mut self, g: &Gesture, theme: &Theme) -> Option<MenuEvent> {
        if self.page.is_none() || self.pages() <= 1 {
            return None;
        }
        let (Gesture::Down(p) | Gesture::Tap(p)) = *g else { return None };
        let delta = if self.prev_rect.contains(p) {
            -1isize
        } else if self.next_rect.contains(p) {
            1
        } else {
            return None;
        };
        if !g.ends_touch() {
            return None;
        }
        let page = (self.page() as isize + delta).clamp(0, self.pages() as isize - 1) as usize;
        self.set_page(page, theme).then_some(MenuEvent::Paged)
    }

    pub fn on_gesture(&mut self, g: &Gesture, theme: &Theme) -> Option<MenuEvent> {
        if let Gesture::Down(p) = *g {
            self.outside = !self.rect.contains(p);
            self.pressed = self.shown().into_iter().find(|&k| self.item_rect(k, theme).contains(p));
            if let Some(choice) = &mut self.choice {
                choice.touched = choice.rect.contains(p);
            }
        }
        if self.outside {
            // Any touch that starts outside closes the menu when it ends.
            return g.ends_touch().then_some(MenuEvent::Dismissed);
        }
        if let Some(event) = self.pager_tap(g, theme) {
            return Some(event);
        }
        if let Some(choice) = self.choice.as_mut().filter(|c| c.touched) {
            choice.touched = !g.ends_touch();
            return choice.control.on_gesture(g).map(MenuEvent::Switched);
        }
        let i = self.pressed?;
        if !self.enabled[i] {
            if g.ends_touch() {
                self.pressed = None;
            }
            return None;
        }
        let event = match self.press.on_gesture(g, self.item_rect(i, theme)) {
            Some(PressEvent::Tap | PressEvent::LongPressEnd) => Some(MenuEvent::Chosen(i)),
            _ => None,
        };
        if !self.press.is_down() {
            self.pressed = None;
        }
        event
    }

    pub fn draw(&self, cx: &mut DrawCx) {
        let t = cx.theme;
        let r = self.rect;
        cx.canvas.fill_rounded_rect(r.moved(t.mm(1.0), t.mm(1.0)), t.radius_sheet, cx.shadow_gray());
        cx.canvas.fill_rounded_rect(r, t.radius_sheet, PAPER);
        cx.canvas.stroke_rounded_rect(r, t.radius_sheet, t.border as f32, INK);
        for k in self.shown() {
            let item = &self.items[k];
            let ir = self.item_rect(k, t);
            let fg = if !self.enabled[k] {
                crate::ui::theme::INK3
            } else if self.pressed == Some(k) && self.press.is_down() {
                // Round only the corners that sit in a corner of the card.
                cx.canvas.fill_rounded_rect(ir, t.radius_sheet - t.border as f32, INK_FILL);
                let [top_left, top_right, bottom_left, bottom_right] = self.card_corners(k);
                let c = (t.radius_sheet.ceil() as i32).min(ir.w / 2).min(ir.h / 2);
                for (rounded, x, y) in [
                    (top_left, ir.x, ir.y),
                    (top_right, ir.right() - c, ir.y),
                    (bottom_left, ir.x, ir.bottom() - c),
                    (bottom_right, ir.right() - c, ir.bottom() - c),
                ] {
                    if !rounded {
                        cx.fill(Rect::new(x, y, c, c), INK_FILL);
                    }
                }
                cx.hint(ir, RefreshMode::Fast);
                PAPER
            } else {
                INK
            };
            let text = self.text_rect(k, t);
            if let Some(icon) = item.0 {
                let x = text.x - t.icon_small - t.mm(3.0);
                cx.icon(icon, Rect::new(x, ir.y, t.icon_small, ir.h), t.icon_small, fg);
            }
            if self.checked == Some(k) {
                let x = ir.right() - t.mm(3.0) - t.icon_small;
                cx.icon(Icon::Check, Rect::new(x, ir.y, t.icon_small, ir.h), t.icon_small, fg);
            }
            cx.line(&item.1, t.body.gray(fg), text, HAlign::Left);
        }
        if let Some(choice) = &self.choice {
            let c = choice.rect;
            cx.hline(c.y, c.x, c.right(), t.hairline, crate::ui::theme::LINE);
            let label = Rect::new(c.x + t.mm(4.0) - t.border, c.y, choice.control.rect().x - c.x, c.h);
            cx.line(&choice.label, t.body, label, HAlign::Left);
            choice.control.draw(cx);
        }
        if self.pages() > 1 {
            let p = self.pager_rect;
            cx.hline(p.y, p.x, p.right(), t.hairline, crate::ui::theme::LINE);
            for (rect, enabled) in [(self.prev_rect, self.page() > 0), (self.next_rect, self.page() + 1 < self.pages())]
            {
                let fg = if enabled { INK } else { crate::ui::theme::INK3 };
                cx.icon(
                    if rect.x < p.center().x { Icon::ChevronLeft } else { Icon::ChevronRight },
                    rect,
                    t.icon_small,
                    fg,
                );
            }
            let label = format!("{} / {}", self.page() + 1, self.pages());
            cx.line(&label, t.body, Rect::new(p.center().x - t.mm(16.0), p.y, t.mm(32.0), p.h), HAlign::Center);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn menu(theme: &Theme) -> PopupMenu {
        let items = vec![(Some(Icon::BookOpen), "Open".into()), (None, "Details".into())];
        PopupMenu::open(items, Point::new(600, 400), Rect::new(0, 0, 1272, 1696), theme)
    }

    #[test]
    fn six_and_eight_actions_keep_touch_targets_and_route_both_columns() {
        for (w, h, dpi) in [(1272, 1696, 300), (1696, 1272, 300), (600, 800, 167), (800, 600, 167)] {
            let t = Theme::for_dpi(dpi);
            let area = Rect::new(0, t.top_bar, w, h - t.top_bar);
            for n in [6, 8] {
                let mut menu = PopupMenu::open(vec![(None, "Action".into()); n], area.center(), area, &t);
                assert!(menu.row_h >= t.target, "{w}x{h}: {} < {}", menu.row_h, t.target);
                assert!(menu.rect().y >= area.y && menu.rect().bottom() <= area.bottom() - t.margin);
                for (i, rect) in menu.item_rects(&t).into_iter().enumerate() {
                    assert!(rect.w >= t.target);
                    let p = rect.center();
                    menu.on_gesture(&Gesture::Down(p), &t);
                    assert_eq!(menu.on_gesture(&Gesture::Tap(p), &t), Some(MenuEvent::Chosen(i)));
                    menu.set_enabled(i, false);
                    menu.on_gesture(&Gesture::Down(p), &t);
                    assert_eq!(menu.on_gesture(&Gesture::Tap(p), &t), None);
                }
            }
        }
    }

    #[test]
    fn pressed_items_round_only_the_cards_corners() {
        let t = Theme::for_dpi(300);
        let mut menu =
            PopupMenu::open(vec![(None, "Action".into()); 3], Point::new(600, 400), Rect::new(0, 0, 1272, 1696), &t);
        assert_eq!(menu.card_corners(0), [true, true, false, false]);
        assert_eq!(menu.card_corners(1), [false; 4]);
        assert_eq!(menu.card_corners(2), [false, false, true, true]);
        // Two columns of four: corners go to the outer items of each column.
        menu.items = vec![(None, "Action".into()); 8];
        menu.rows = 4;
        let corners: Vec<_> = (0..8).map(|k| menu.card_corners(k)).collect();
        assert_eq!(corners[0], [true, false, false, false]);
        assert_eq!(corners[3], [false, false, true, false]);
        assert_eq!(corners[4], [false, true, false, false]);
        assert_eq!(corners[7], [false, false, false, true]);
        assert!([1, 2, 5, 6].iter().all(|&k| corners[k] == [false; 4]));
        // A shorter last column leaves the bottom-right corner empty.
        menu.items.pop();
        assert_eq!(menu.card_corners(6), [false; 4]);
    }

    #[test]
    fn choose_an_item() {
        let theme = Theme::for_dpi(300);
        let mut m = menu(&theme);
        let second = m.item_rects(&theme)[1].center();
        m.on_gesture(&Gesture::Down(second), &theme);
        assert_eq!(m.on_gesture(&Gesture::Tap(second), &theme), Some(MenuEvent::Chosen(1)));
    }

    #[test]
    fn a_choice_under_the_items_switches_without_choosing_an_item() {
        let t = Theme::for_dpi(300);
        let screen = Rect::new(0, 0, 1272, 1696);
        let items = vec![(None, "A".to_string()); 3];
        let choice = Segmented::texts(&["Tiles", "List"], 0);
        let mut m = PopupMenu::open_with_choice(
            items,
            Point::new(600, 400),
            screen,
            &t,
            t.mm(6.0),
            Some(("View".into(), choice)),
        );
        let control = m.choice_rect().unwrap();
        let last = m.item_rects(&t)[2];
        assert!(control.y >= last.bottom() && control.bottom() <= m.rect().bottom(), "under the items, in the card");
        let list = Point::new(control.right() - control.w / 4, control.center().y);
        m.on_gesture(&Gesture::Down(list), &t);
        assert_eq!(m.on_gesture(&Gesture::Tap(list), &t), Some(MenuEvent::Switched(1)));
        let a = m.item_rects(&t)[0].center();
        m.on_gesture(&Gesture::Down(a), &t);
        assert_eq!(m.on_gesture(&Gesture::Tap(a), &t), Some(MenuEvent::Chosen(0)), "items still choose");
    }

    #[test]
    fn tapping_outside_dismisses() {
        let theme = Theme::for_dpi(300);
        let mut m = menu(&theme);
        let outside = Point::new(10, 10);
        assert_eq!(m.on_gesture(&Gesture::Down(outside), &theme), None);
        assert_eq!(m.on_gesture(&Gesture::Tap(outside), &theme), Some(MenuEvent::Dismissed));
    }

    #[test]
    fn stays_on_screen() {
        let theme = Theme::for_dpi(300);
        let screen = Rect::new(0, 0, 1272, 1696);
        let items = vec![(None, "A".to_string()); 4];
        let m = PopupMenu::open(items, Point::new(1260, 1650), screen, &theme);
        assert!(m.rect().right() <= screen.right() - theme.margin);
        assert!(m.rect().bottom() < 1650, "opens above the finger when there's no room below");
    }

    #[test]
    fn opens_beside_the_finger_on_a_short_screen() {
        let theme = Theme::for_dpi(300);
        let screen = Rect::new(0, 0, 1696, 1272);
        let items = vec![(None, "A".to_string()); 5];
        for finger in [Point::new(240, 700), Point::new(1500, 700)] {
            let m = PopupMenu::open(items.clone(), finger, screen, &theme);
            assert!(!m.rect().contains(finger), "the long-pressed book stays visible");
            assert!(m.rect().y >= theme.margin && m.rect().bottom() <= screen.bottom() - theme.margin);
            assert!(m.rect().x >= theme.margin && m.rect().right() <= screen.right() - theme.margin);
        }
    }
}
