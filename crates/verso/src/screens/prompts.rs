//! The small app-wide prompts: confirm exit (or SSH still running on exit),
//! and USB connected.
use crate::geom::Rect;
use crate::gfx::HAlign;
use crate::i18n::L10n;
use crate::screens::{Action, EventCx, Screen};
use crate::ui::gesture::Gesture;
use crate::ui::theme::Theme;
use crate::ui::widget::DrawCx;
use crate::ui::widgets::{Button, ButtonKind, Sheet};

#[derive(Clone, Copy)]
pub enum ExitChoice {
    Cancel,
    /// Exit, leaving a running SSH server running.
    Exit,
    StopSsh,
}

/// App-wide confirmation: no touches reach the screen below it. With SSH
/// running it offers Stop and exit / Exit, else Exit / Cancel.
pub struct ExitPrompt {
    sheet: Sheet,
    first: Button,
    second: Button,
    text: Rect,
    l10n: L10n,
    pub(crate) ssh: bool,
    stopping: bool,
}
impl ExitPrompt {
    pub fn new(t: &Theme, screen: Rect, ssh: bool, l10n: L10n) -> Self {
        let (title, h, text_h, first, second) = if ssh {
            (l10n.t("exit-ssh-title"), 63.0, 23.0, l10n.t("exit-stop-and-exit"), l10n.t("exit-button"))
        } else {
            (l10n.t("exit-title"), 50.0, 10.0, l10n.t("exit-button"), l10n.t("action-cancel"))
        };
        let sheet = Sheet::open(title, t.mm(h).min(screen.h), screen, t);
        let content = sheet.content(t);
        let mut first = Button::new(first, ButtonKind::Primary);
        first.place(Rect::new(content.x, screen.bottom() - t.mm(24.0), content.w, t.button_h), t);
        let mut second = Button::new(second, ButtonKind::Secondary);
        second.place(Rect::new(content.x, screen.bottom() - t.mm(12.0), content.w, t.button_h), t);
        Self { text: Rect { h: t.mm(text_h), ..content }, sheet, first, second, l10n, ssh, stopping: false }
    }

    pub fn set_stopping(&mut self, stopping: bool) {
        self.stopping = stopping;
        self.first.enabled = !stopping;
        self.second.enabled = !stopping;
    }

    fn message(&self) -> String {
        if !self.ssh {
            let dev = crate::platform::device_name();
            self.l10n.fmt("exit-message", &[("device", dev.into())])
        } else if self.stopping {
            self.l10n.t("exit-ssh-stopping").into_owned()
        } else {
            self.l10n.t("exit-ssh-message").into_owned()
        }
    }

    pub fn draw(&self, cx: &mut DrawCx) {
        self.sheet.draw(cx);
        cx.paragraph(&self.message(), cx.theme.small, self.text, HAlign::Left);
        self.first.draw(cx);
        self.second.draw(cx);
    }

    pub fn on_gesture(&mut self, g: &Gesture) -> Option<ExitChoice> {
        if self.stopping {
            return None;
        }
        if self.sheet.on_gesture(g) {
            Some(ExitChoice::Cancel)
        } else if self.first.on_gesture(g) {
            Some(if self.ssh { ExitChoice::StopSsh } else { ExitChoice::Exit })
        } else if self.second.on_gesture(g) {
            Some(if self.ssh { ExitChoice::Exit } else { ExitChoice::Cancel })
        } else {
            None
        }
    }
}

pub struct UsbPrompt {
    sheet: Sheet,
    message: String,
    exit: Button,
    stay: Button,
    text: Rect,
}
impl UsbPrompt {
    pub fn new(t: &Theme, screen: Rect, l10n: L10n) -> Self {
        Self::on(crate::platform::device_name(), t, screen, l10n)
    }
    fn on(device: &str, t: &Theme, screen: Rect, l10n: L10n) -> Self {
        let sheet = Sheet::open(l10n.t("usb-title"), t.mm(57.0).min(screen.h), screen, t);
        let content = sheet.content(t);
        let message = l10n.fmt("usb-message", &[("device", device.into())]);
        let exit_label = l10n.fmt("usb-exit-button", &[("device", device.into())]);
        let mut exit = Button::new(exit_label, ButtonKind::Primary);
        exit.place(Rect::new(content.x, screen.bottom() - t.mm(24.0), content.w, t.button_h), t);
        let mut stay = Button::new(l10n.t("usb-keep-reading"), ButtonKind::Secondary);
        stay.place(Rect::new(content.x, screen.bottom() - t.mm(12.0), content.w, t.button_h), t);
        Self { text: Rect { h: t.mm(15.0), ..content }, sheet, message, exit, stay }
    }
}
impl Screen for UsbPrompt {
    fn draw(&mut self, cx: &mut DrawCx) {
        self.sheet.draw(cx);
        cx.paragraph(&self.message, cx.theme.small, self.text, HAlign::Left);
        self.exit.draw(cx);
        self.stay.draw(cx);
    }
    fn on_gesture(&mut self, g: Gesture, cx: &mut EventCx) -> Action {
        let before = self.visual_state();
        let action = self.gesture(g, cx);
        if !matches!(g, Gesture::Move(_)) || !matches!(action, Action::None) || self.visual_state() != before {
            cx.redraw();
        }
        action
    }
}

impl UsbPrompt {
    /// What shows pressed: the sheet's close button and both choices.
    fn visual_state(&self) -> (bool, bool, bool) {
        (self.sheet.is_pressed(), self.exit.is_pressed(), self.stay.is_pressed())
    }

    fn gesture(&mut self, g: Gesture, _cx: &mut EventCx) -> Action {
        if self.exit.on_gesture(&g) {
            Action::Exit
        } else if self.stay.on_gesture(&g) || self.sheet.on_gesture(&g) {
            Action::Pop
        } else {
            Action::None
        }
    }
}

/// The exit and USB prompts, for `screens/fit_tests.rs`.
#[cfg(test)]
pub(super) fn fit_samples(
    t: &Theme,
    screen: Rect,
    text: &mut crate::gfx::TextRenderer,
    l10n: L10n,
) -> Vec<crate::ui::fit::Parts> {
    use crate::ui::fit::{Parts, text_h};
    let mut exit = |ssh| {
        let exit = ExitPrompt::new(t, screen, ssh, l10n);
        let name = if ssh { "ExitPrompt SSH" } else { "ExitPrompt" };
        Parts::new(name, exit.sheet.rect(), [exit.first.rect(), exit.second.rect()])
            .body(exit.text, text_h(text, &exit.message(), t.small, exit.text.w))
    };
    let mut parts = vec![exit(false), exit(true)];
    let mut usb = |device, name| {
        let usb = UsbPrompt::on(device, t, screen, l10n);
        Parts::new(name, usb.sheet.rect(), [usb.exit.rect(), usb.stay.rect()])
            .body(usb.text, text_h(text, &usb.message, t.small, usb.text.w))
    };
    parts.extend([usb("Kindle", "UsbPrompt"), usb("Tolino", "UsbPrompt Tolino")]);
    parts
}
