//! A panel for typing one value on a settings page: a heading, the field,
//! Cancel and Save, above the keyboard. The page owns what is typed: it
//! applies each input, checks the value and saves it.
use std::borrow::Cow;

use crate::geom::Rect;
use crate::gfx::HAlign;
use crate::i18n::L10n;
use crate::platform::TextInput;
use crate::ui::gesture::Gesture;
use crate::ui::theme::{INK, PAPER, Theme};
use crate::ui::widget::DrawCx;
use crate::ui::widgets::{Button, ButtonKind, Keyboard, KeyboardLayout, TextField};

/// What a touch on the panel asks the page to do.
pub(super) enum PanelEvent {
    /// A key, Save on the keyboard included (`TextInput::Submit`).
    Input(TextInput),
    Cancel,
    Save,
}

pub(super) struct InputPanel {
    screen: Rect,
    heading: Cow<'static, str>,
    placeholder: Cow<'static, str>,
    /// Opens on the symbols layer, whose first row is the digits.
    numbers: bool,
    /// The field is drawn masked (a password): set before `open`.
    masked: bool,
    pub(super) open: bool,
    pub(super) field: TextField,
    field_rect: Rect,
    pub(super) keyboard: Keyboard,
    pub(super) cancel: Button,
    pub(super) save: Button,
}

impl InputPanel {
    pub(super) fn new(
        t: &Theme,
        screen: Rect,
        layouts: &[KeyboardLayout],
        heading: impl Into<Cow<'static, str>>,
        placeholder: impl Into<Cow<'static, str>>,
        l10n: L10n,
    ) -> Self {
        let heading = heading.into();
        let placeholder = placeholder.into();
        let mut keyboard = Keyboard::new(layouts);
        keyboard.set_submit(l10n.t("action-save"));
        keyboard.place(screen, t);
        let mut this = Self {
            screen,
            heading,
            placeholder: placeholder.clone(),
            numbers: false,
            masked: false,
            open: false,
            field: TextField::new(placeholder),
            field_rect: Rect::default(),
            keyboard,
            cancel: Button::new(l10n.t("action-cancel"), ButtonKind::Secondary),
            save: Button::new(l10n.t("action-save"), ButtonKind::Primary),
        };
        this.place(t);
        this
    }

    /// For a number: the keyboard opens on its digits.
    pub(super) fn numbers(mut self) -> Self {
        self.numbers = true;
        self
    }

    /// For a password: the field draws dots, never the typed value.
    pub(super) fn masked(mut self) -> Self {
        self.masked = true;
        self
    }

    /// The field and buttons, above the keyboard.
    fn place(&mut self, t: &Theme) {
        let kb = self.keyboard.rect();
        let edit_h = (t.mm(14.0) + t.target + t.mm(3.0) + t.button_h + t.margin).min(kb.y);
        let edit_y = (kb.y - edit_h).max(0);
        let inner = Rect::new(self.screen.x + t.margin, edit_y + t.mm(14.0), self.screen.w - 2 * t.margin, edit_h);
        self.field_rect = Rect::new(inner.x, inner.y, inner.w, t.target);
        let gap = t.mm(3.0);
        let w = (inner.w - gap) / 2;
        let row_y = inner.y + t.target + t.mm(3.0);
        self.cancel.place(Rect::new(inner.x, row_y, w, t.button_h), t);
        self.save.place(Rect::new(inner.right() - w, row_y, w, t.button_h), t);
    }

    /// Opens with `value` typed, holding at most `limit` characters.
    pub(super) fn open(&mut self, t: &Theme, value: &str, limit: usize) {
        self.open = true;
        self.field = TextField::new(self.placeholder.clone());
        self.field.masked = self.masked;
        self.field.limit = Some(limit);
        self.field.focused = true;
        self.field.place(self.field_rect);
        self.field.edit(&TextInput::Insert(value.into()));
        self.keyboard.set_symbols(self.numbers);
        self.keyboard.place(self.screen, t);
        self.keyboard.visible = true;
        self.save.enabled = true;
    }

    pub(super) fn close(&mut self) {
        self.open = false;
        self.field.focused = false;
        self.keyboard.visible = false;
    }

    pub(super) fn draw(&mut self, cx: &mut DrawCx) {
        let t = cx.theme;
        let kb = self.keyboard.rect();
        let top = (self.field_rect.y - t.mm(14.0)).max(0);
        let panel = Rect::new(self.screen.x, top, self.screen.w, kb.y - top);
        cx.fill(panel, PAPER);
        cx.hline(panel.y, panel.x, panel.right(), t.border, INK);
        cx.line(
            &self.heading,
            t.heading,
            Rect::new(panel.x + t.margin, panel.y + t.mm(3.0), panel.w - 2 * t.margin, t.mm(9.0)),
            HAlign::Left,
        );
        self.field.draw(cx);
        self.cancel.draw(cx);
        self.save.draw(cx);
        self.keyboard.draw(cx);
    }

    pub(super) fn on_gesture(&mut self, g: &Gesture, t: &Theme) -> Option<PanelEvent> {
        // Only touches on the keys: Cancel and Save are outside it.
        if let Some(input) = self.keyboard.on_gesture_inside(g, t) {
            return input.map(PanelEvent::Input);
        }
        if self.field.on_gesture(g) {
            None
        } else if self.cancel.on_gesture(g) {
            Some(PanelEvent::Cancel)
        } else if self.save.on_gesture(g) {
            Some(PanelEvent::Save)
        } else {
            None
        }
    }

    /// The panel's touch targets and keyboard, and its submit key's label,
    /// for `screens/fit_tests.rs`.
    #[cfg(test)]
    pub(super) fn fit_parts(
        &self,
        name: &'static str,
        text: &mut crate::gfx::TextRenderer,
        t: &Theme,
        l10n: L10n,
    ) -> Vec<crate::ui::fit::Parts> {
        use crate::ui::fit::Parts;
        let targets = [self.field_rect, self.cancel.rect(), self.save.rect()];
        let (key, needed) = self.keyboard.submit_fit(text, l10n, t);
        vec![
            Parts::new(name, self.screen, targets).keyboard(self.keyboard.rect()),
            Parts::new("Panel keyboard submit key", self.screen, []).title(key, needed),
        ]
    }
}
