//! Shared chrome for settings pickers: the top bar (back arrow with press
//! feedback, title, battery) and `PagedChecklist` (top bar + paged `List`
//! + `Pager`) used by Language, Catalogue preset and Save books to.
use crate::geom::Rect;
use crate::platform::KeyAction;
use crate::screens::EventCx;
use crate::ui::gesture::Gesture;
use crate::ui::theme::Theme;
use crate::ui::widget::DrawCx;
use crate::ui::widgets::{List, ListEvent, Pager, PagerEvent, TopBar, list};

/// A settings screen's top bar: title, back arrow and battery, placed on
/// `screen`.
pub(super) fn top_bar(title: impl Into<String>, screen: Rect, t: &Theme) -> TopBar {
    let mut top = TopBar::new(title, true);
    top.show_battery = true;
    top.place(screen, t);
    top
}

/// Hands `g` to `top`, redrawing whenever the back arrow's pressed state
/// changes. Returns `true` when Back was tapped.
pub(super) fn top_bar_gesture(top: &mut TopBar, g: &Gesture, cx: &mut EventCx) -> bool {
    let before = top.is_pressed();
    let popped = top.on_gesture(g);
    if popped || top.is_pressed() != before {
        cx.redraw();
    }
    popped
}

/// What a gesture did to a `PagedChecklist`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ChecklistEvent {
    None,
    Back,
    Tapped(usize),
}

/// A settings picker with a top bar, a full-width checklist and a pager
/// underneath when the rows span more than one page.
pub(super) struct PagedChecklist {
    screen: Rect,
    pub(super) top: TopBar,
    pub(super) list: List,
    pager: Pager,
}

impl PagedChecklist {
    pub(super) fn new(title: impl Into<String>, t: &Theme, screen: Rect) -> Self {
        Self { screen, top: top_bar(title, screen, t), list: List::new(Vec::new()), pager: Pager::new(1) }
    }

    /// Replaces the rows, preserving the current page (clamped by
    /// `List::place`), and places the list and pager below the top bar.
    pub(super) fn set_rows(&mut self, rows: Vec<list::Row>, t: &Theme) {
        let page = self.list.page;
        self.list = List::new(rows);
        self.list.page = page;
        let below = self.screen.split_top(t.top_bar).1;
        let pager_h = t.button_h + t.margin;
        let (list_rect, pager_rect) = (
            Rect { h: below.h - pager_h, ..below },
            Rect::new(below.x + t.margin, below.bottom() - pager_h, below.w - 2 * t.margin, t.button_h),
        );
        self.list.place(list_rect, t.row, t.margin);
        self.pager.place(pager_rect, t);
        self.pager.set(self.list.page, self.list.paging().pages());
    }

    pub(super) fn draw(&mut self, cx: &mut DrawCx) {
        self.top.draw(cx);
        self.list.draw(cx);
        if self.list.paging().pages() > 1 {
            self.pager.draw(cx);
        }
    }

    pub(super) fn on_key(&mut self, key: KeyAction, cx: &mut EventCx) {
        if let Some(p) = self.pager.on_key(key) {
            self.list.page = p;
            cx.redraw();
        }
    }

    pub(super) fn on_gesture(&mut self, g: &Gesture, cx: &mut EventCx) -> ChecklistEvent {
        if top_bar_gesture(&mut self.top, g, cx) {
            return ChecklistEvent::Back;
        }
        if self.list.paging().pages() > 1 {
            let before = self.pager.visual_state();
            let event = self.pager.on_gesture(g);
            if self.pager.visual_state() != before {
                cx.redraw();
            }
            if let Some(PagerEvent::Changed(p)) = event {
                self.list.page = p;
                self.pager.set(p, self.list.paging().pages());
                cx.redraw();
                return ChecklistEvent::None;
            }
        }
        let before = self.list.visual_state();
        let event = self.list.on_gesture(g);
        if event.is_some() || self.list.visual_state() != before {
            cx.redraw();
        }
        // A swipe on the list turns its page, after the list has let the
        // touch go so no row stays pressed.
        if let Gesture::Swipe { dir, from, .. } = *g
            && self.list.rect().contains(from)
            && let Some(p) = self.pager.on_swipe(dir)
        {
            self.list.page = p;
            cx.redraw();
            return ChecklistEvent::None;
        }
        match event {
            Some(ListEvent::Tapped(i)) => ChecklistEvent::Tapped(i),
            _ => ChecklistEvent::None,
        }
    }
}
