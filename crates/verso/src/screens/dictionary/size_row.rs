//! The lookup card's text size: `TextSize`, and `SizeRow`, the − 14 pt + and
//! Automatic controls. The card shows them in the action strip's place after
//! a tap on Aa; Dictionaries → Lookup card has them too.
use crate::{
    geom::Rect,
    i18n::L10n,
    store::Settings,
    ui::{
        gesture::Gesture,
        theme::Theme,
        widget::DrawCx,
        widgets::{Button, ButtonKind, SideLabel, Step, Stepper},
    },
};
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextSize {
    /// The size chosen by hand, in points; None is Automatic.
    pub fixed: Option<i32>,
    /// What Automatic gives for the book (`Typography::companion_pt`).
    pub automatic: i32,
}
impl TextSize {
    pub fn pt(self) -> i32 {
        self.fixed.unwrap_or(self.automatic)
    }
}

pub struct SizeRow {
    size: TextSize,
    l10n: L10n,
    stepper: Stepper,
    /// Filled while the size is automatic.
    automatic: Button,
    rect: Rect,
    /// The touch started outside the row.
    outside: bool,
}
impl SizeRow {
    pub fn new(size: TextSize, t: &Theme, l10n: L10n) -> Self {
        let sign = |text: &str| SideLabel { text: text.into(), style: t.heading };
        let mut row = Self {
            size,
            l10n,
            stepper: Stepper::new(sign("−"), sign("+"), ""),
            automatic: Button::new(l10n.t("lookup-size-automatic"), ButtonKind::Secondary),
            rect: Rect::default(),
            outside: false,
        };
        row.set(size);
        row
    }
    /// Shows `size`; a held side stays held.
    pub fn set(&mut self, size: TextSize) {
        let (pt, range) = (size.pt(), Settings::DICTIONARY_SIZE);
        self.size = size;
        self.stepper.value = self.l10n.fmt("text-sheet-pt", &[("value", pt.into())]);
        self.stepper.can_less = pt > range.min;
        self.stepper.can_more = pt < range.max;
        self.automatic.kind = if size.fixed.is_none() { ButtonKind::Primary } else { ButtonKind::Secondary };
    }
    /// Automatic goes under the stepper when `rect` has room for two rows,
    /// otherwise beside it.
    pub fn place(&mut self, rect: Rect, t: &Theme) {
        self.rect = rect;
        let gap = t.mm(1.5);
        let (stepper, automatic) = if rect.h >= 2 * t.mm(7.0) + gap {
            let h = (rect.h - gap) / 2;
            (Rect { h, ..rect }, Rect { y: rect.bottom() - h, h, ..rect })
        } else {
            let w = (rect.w - gap) * 3 / 5;
            (Rect { w, ..rect }, Rect { x: rect.x + w + gap, w: rect.w - w - gap, ..rect })
        };
        self.stepper.place(stepper, t.mm(12.0).min(stepper.w / 3));
        self.automatic.place(automatic, t);
    }
    pub fn visual_state(&self) -> (Option<Step>, bool) {
        (self.stepper.pressed(), self.automatic.is_pressed())
    }
    /// The new size, when this touch chose one.
    pub fn on_gesture(&mut self, g: &Gesture) -> Option<TextSize> {
        if let Some(step) = self.stepper.on_gesture(g) {
            return Some(self.step(step));
        }
        (self.automatic.on_gesture(g) && self.size.fixed.is_some()).then(|| self.choose(None))
    }
    /// Whether this touch started outside the row.
    pub fn outside(&mut self, g: &Gesture) -> bool {
        if let Gesture::Down(p) = *g {
            self.outside = !self.rect.contains(p);
        }
        self.outside
    }
    /// When `on_tick` wants to be called, while a side is held.
    pub fn deadline(&self) -> Option<Instant> {
        self.stepper.deadline()
    }
    pub fn on_tick(&mut self, now: Instant) -> Option<TextSize> {
        self.stepper.on_tick(now).map(|step| self.step(step))
    }
    fn step(&mut self, step: Step) -> TextSize {
        self.choose(Some(Settings::DICTIONARY_SIZE.next(self.size.pt(), step == Step::More)))
    }
    fn choose(&mut self, fixed: Option<i32>) -> TextSize {
        self.set(TextSize { fixed, ..self.size });
        self.size
    }
    pub fn draw(&self, cx: &mut DrawCx) {
        self.stepper.draw(cx);
        self.automatic.draw(cx);
    }
    /// −, + and Automatic.
    #[cfg(test)]
    pub fn targets(&self) -> [Rect; 3] {
        let (less, _, more) = self.stepper.parts();
        [less, more, self.automatic.rect()]
    }
}
