//! Settings → Reading → Page layout: full-screen `LayoutView` (bars, slots,
//! progress line, chapter marks, margins and Reset) over sample page data.
//! Changes save immediately on tap (or on lift after a held margin stepper)
//! and apply to all books.
use std::time::Instant;

use crate::document::TocEntry;
use crate::geom::Rect;
use crate::i18n::L10n;
use crate::page_layout::ProgressLine;
use crate::screens::reader::layout::{LayoutEvent, LayoutView, sample_data, sample_toc};
use crate::screens::{Action, EventCx, RelayoutState, Screen};
use crate::store::{Settings, Store};
use crate::ui::gesture::Gesture;
use crate::ui::theme::Theme;
use crate::ui::widget::DrawCx;

use super::{PageId, PendingSave, SettingsScreen};

/// Current bar configuration, for Reading's link row and Settings search.
pub(super) fn summary(s: &Settings, l10n: L10n) -> String {
    let l = &s.page_layout;
    let key = match (l.top.on, l.bottom.on) {
        (true, true) => "page-layout-top-bottom",
        (true, false) => "page-layout-top",
        (false, true) => "page-layout-bottom",
        (false, false) if l.progress != ProgressLine::Off => "page-layout-progress-only",
        (false, false) => "page-layout-none",
    };
    l10n.t(key).into_owned()
}

pub(super) struct PageLayoutScreen {
    store: Store,
    view: LayoutView,
    sample_toc: Vec<TocEntry>,
    pending: PendingSave,
}

impl PageLayoutScreen {
    pub(super) fn new(t: &Theme, screen: Rect, store: Store) -> Self {
        let settings = store.settings();
        let pending = PendingSave::new(&store);
        let view = LayoutView::new(t, screen, &settings.page_layout, &settings.typography, store.l10n()).with_battery();
        Self { store, view, sample_toc: sample_toc(), pending }
    }

    fn save_layout(&mut self, cx: &mut EventCx) {
        if !self.pending.save_now(&self.store, cx, "settings-what-page-layout", |s| {
            s.page_layout = self.view.layout.clone();
        }) {
            self.view.reset(&self.store.settings().page_layout);
        }
    }

    fn flush_save(&mut self, cx: &mut EventCx) {
        if !self.pending.flush(&self.store, cx, "settings-what-page-layout", |(), s| {
            s.page_layout = self.view.layout.clone();
        }) {
            self.view.reset(&self.store.settings().page_layout);
        }
    }
}

impl Screen for PageLayoutScreen {
    fn name(&self) -> &'static str {
        PageId::PageLayout.log_name()
    }

    fn relayout_state(&self, state: &mut RelayoutState) {
        state.settings.push(SettingsScreen::Page(PageId::PageLayout));
    }

    fn can_auto_turn(&self) -> bool {
        !self.pending.is_pending() && !self.view.picker_open()
    }

    fn deadline(&self) -> Option<Instant> {
        self.view.deadline()
    }

    fn draw(&mut self, cx: &mut DrawCx) {
        let data = sample_data(&self.sample_toc, cx.l10n);
        self.view.draw(cx, &data);
    }

    fn on_gesture(&mut self, g: Gesture, cx: &mut EventCx) -> Action {
        let data = sample_data(&self.sample_toc, cx.l10n);
        let before = self.view.visual_state();
        let before_layout = self.view.layout.clone();
        let event = self.view.on_gesture(&g, cx.theme, &data);
        if event.is_some() || self.view.visual_state() != before {
            cx.redraw();
        }
        if self.view.layout != before_layout {
            if self.view.deadline().is_some() {
                self.pending.mark(());
            } else {
                self.save_layout(cx);
            }
        } else if self.view.deadline().is_none() {
            self.flush_save(cx);
        }
        if matches!(event, Some(LayoutEvent::Close)) {
            self.flush_save(cx);
            return Action::Pop;
        }
        Action::None
    }

    fn on_tick(&mut self, cx: &mut EventCx) -> Action {
        if self.view.on_tick(cx.now) {
            self.pending.mark(());
            cx.redraw();
        }
        Action::None
    }

    fn on_background(&mut self, cx: &mut EventCx) {
        if self.pending.changed_elsewhere(&self.store) {
            self.view.reset(&self.store.settings().page_layout);
            cx.redraw();
        }
    }

    fn on_sleep(&mut self) {
        self.pending.flush_on_sleep(&self.store, "page layout", |(), s| s.page_layout = self.view.layout.clone());
    }

    fn on_quit(&mut self) -> anyhow::Result<()> {
        self.pending.flush_on_quit(&self.store, |(), s| s.page_layout = self.view.layout.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::super::screen::tests::{back, draw, tap, with_cx};
    use super::*;
    use crate::page_layout::{BarItem, Margins};

    const PW: Rect = Rect { x: 0, y: 0, w: 1272, h: 1696 };

    #[test]
    fn bars_slots_margins_and_back_save_and_pop() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::at(dir.path().join("data"));
        let t = Theme::for_dpi(300);
        let mut s = PageLayoutScreen::new(&t, PW, store.clone());
        draw(&mut s, &t, PW);
        assert_eq!(summary(&store.settings(), L10n::default()), "Bottom bar");

        // Turn top bar on.
        let top_toggle = s.view.bar_toggle(0);
        tap(&mut s, &t, PW, top_toggle);
        assert!(store.settings().page_layout.top.on);
        assert_eq!(summary(&store.settings(), L10n::default()), "Top & bottom bars");

        // Open a slot picker and pick Battery.
        let slot = s.view.slot(&t, 0, 1);
        tap(&mut s, &t, PW, slot);
        assert!(s.view.picker_open());
        assert!(!s.can_auto_turn());
        let battery = s.view.picker_item(&t, BarItem::Battery);
        tap(&mut s, &t, PW, battery);
        assert!(!s.view.picker_open());
        assert_eq!(store.settings().page_layout.top.slots[1], Some(BarItem::Battery));

        // Tap Side margin + saves immediately.
        let side_more = s.view.margin_more(0);
        let default_sides = Margins::default().sides;
        tap(&mut s, &t, PW, side_more);
        assert_eq!(store.settings().page_layout.margins.sides, default_sides + 1);

        // Hold-to-repeat on Side margin saves once on lift.
        let saves_before = store.settings_saves();
        let p = side_more.center();
        let mut redraw = false;
        with_cx(&t, PW, &mut redraw, |cx| {
            s.on_gesture(Gesture::Down(p), cx);
            s.on_gesture(Gesture::LongPress(p), cx);
        });
        assert!(s.pending.is_pending());
        assert_eq!(store.settings_saves(), saves_before);
        let due = s.deadline().expect("repeat deadline");
        with_cx(&t, PW, &mut redraw, |cx| {
            cx.now = due;
            s.on_tick(cx);
        });
        with_cx(&t, PW, &mut redraw, |cx| {
            s.on_gesture(Gesture::End(p), cx);
        });
        assert!(!s.pending.is_pending());
        assert_eq!(store.settings_saves(), saves_before + 1);
        assert_eq!(store.settings().page_layout.margins.sides, default_sides + 3);

        // Reset restores default margins.
        let reset = s.view.reset_rect();
        tap(&mut s, &t, PW, reset);
        assert_eq!(store.settings().page_layout.margins, Margins::default());

        // Back pops cleanly.
        assert!(matches!(tap(&mut s, &t, PW, back(&t)).0, Action::Pop));
    }
}
