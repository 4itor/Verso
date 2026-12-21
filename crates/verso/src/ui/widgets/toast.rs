//! A short message in a black pill near the bottom of the screen. It goes
//! away by itself after a few seconds, or when tapped. The reader's pills
//! that stay (the way back, another device's position) share its look and
//! end in an × (`draw_closable`, `close_part`).

use std::time::{Duration, Instant};

use crate::geom::Rect;
use crate::gfx::{HAlign, Icon};
use crate::ui::theme::{INK_FILL, INK3, PAPER, Theme};
use crate::ui::widget::DrawCx;

pub const TOAST_TIME: Duration = Duration::from_millis(2500);

/// Width of a closable pill's ×, in mm.
const CLOSE_W: f32 = 12.0;

pub struct Toast {
    pub text: String,
    pub icon: Option<Icon>,
    pub until: Instant,
}

impl Toast {
    pub fn new(text: impl Into<String>, icon: Option<Icon>, now: Instant) -> Self {
        Self { text: text.into(), icon, until: now + TOAST_TIME }
    }

    /// Where the pill goes for this text, its bottom edge at `bottom`.
    pub fn rect(&self, text_w: i32, screen: Rect, bottom: i32, theme: &Theme) -> Rect {
        let icon_w = if self.icon.is_some() { theme.icon_small + theme.mm(2.0) } else { 0 };
        let w = (text_w + icon_w + theme.mm(12.0)).min(screen.w - 2 * theme.margin);
        let h = theme.mm(10.0);
        Rect::new(screen.center().x - w / 2, bottom - h, w, h)
    }

    /// Draws the toast; returns where it is.
    pub fn draw(&self, cx: &mut DrawCx) -> Rect {
        let bottom = cx.bounds().bottom() - cx.theme.mm(22.0);
        self.draw_above(cx, bottom)
    }

    /// Draws the pill with its bottom edge at `bottom`; returns where it is.
    pub fn draw_above(&self, cx: &mut DrawCx, bottom: i32) -> Rect {
        let t = cx.theme;
        let text_w = self.text_width(cx);
        let r = self.rect(text_w, cx.bounds(), bottom, t);
        cx.canvas.fill_rounded_rect(r, r.h as f32 / 2.0, INK_FILL);
        self.draw_label(cx, r.inset_xy(t.mm(6.0), 0));
        r
    }

    /// `draw_above` with an × at the right end, behind a divider. The
    /// caller tells its taps apart with `close_part`.
    pub fn draw_closable(&self, cx: &mut DrawCx, bottom: i32) -> Rect {
        let t = cx.theme;
        // The × replaces the right padding, less the gap before the divider.
        let gap = t.mm(3.0);
        let text_w = self.text_width(cx) + gap + t.mm(CLOSE_W) - t.mm(6.0);
        let r = self.rect(text_w, cx.bounds(), bottom, t);
        cx.canvas.fill_rounded_rect(r, r.h as f32 / 2.0, INK_FILL);
        let close = Self::close_part(r, t);
        cx.canvas.fill_rect(Rect::new(close.x, r.y + t.mm(2.5), t.border, r.h - 2 * t.mm(2.5)), INK3);
        // A little left of centre, away from the rounded end.
        cx.icon(Icon::Close, close.split_right(t.mm(1.0)).1, t.icon_small, PAPER);
        let left = r.x + t.mm(6.0);
        self.draw_label(cx, Rect::new(left, r.y, close.x - gap - left, r.h));
        r
    }

    /// The × of a `draw_closable` pill drawn at `pill`, as a touch target.
    pub fn close_part(pill: Rect, theme: &Theme) -> Rect {
        pill.split_right(theme.mm(CLOSE_W)).0
    }

    fn text_width(&self, cx: &mut DrawCx) -> i32 {
        cx.text.width(&self.text, cx.theme.body.gray(PAPER)).ceil() as i32
    }

    fn draw_label(&self, cx: &mut DrawCx, mut inner: Rect) {
        let t = cx.theme;
        if let Some(icon) = self.icon {
            let (icon_rect, rest) = inner.split_left(t.icon_small);
            cx.icon(icon, icon_rect, t.icon_small, PAPER);
            inner = rest.split_left(t.mm(2.0)).1;
        }
        cx.line(&self.text, t.body.gray(PAPER), inner, HAlign::Center);
    }
}
