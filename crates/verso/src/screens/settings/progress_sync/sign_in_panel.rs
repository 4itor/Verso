//! The Readest sign-in panel: a sheet over the Server page with the link
//! and code to approve, a line for the state (waiting, or failed with why and
//! Try again) and Cancel. There is no countdown, so it only
//! draws the state the page last saw, and the page redraws it only when
//! `SignInStep` changes.

use crate::geom::Rect;
use crate::gfx::{Family, HAlign, TextRenderer, TextStyle, Weight};
use crate::i18n::L10n;
use crate::screens::format;
use crate::sync::service::SignInStep;
use crate::ui::gesture::Gesture;
use crate::ui::theme::{INK2, Theme};
use crate::ui::widget::DrawCx;
use crate::ui::widgets::{Button, ButtonKind, Sheet, draw_qr};

/// What a touch on the panel asks the page to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PanelEvent {
    Cancel,
    Retry,
}

/// The maximum QR code side, in millimetres; it shrinks to fit a small
/// screen or a long state line.
const QR_MM: f32 = 42.0;

pub(super) struct SignInPanel {
    screen: Rect,
    /// Built on the first draw, when the theme and language are known.
    sheet: Option<Sheet>,
    cancel: Button,
    retry: Button,
    /// Whether the last draw placed a failed state's Try again button.
    retry_visible: bool,
    /// The encoded link and its QR code, kept while the code stays the same.
    qr: Option<(String, qrcode::QrCode)>,
}

/// The text the panel shows for one step.
struct Contents<'a> {
    /// What the QR code holds: the link with the code.
    link: Option<&'a str>,
    /// Where to type the code instead.
    open: Option<String>,
    code: Option<&'a str>,
    state: String,
    retry: bool,
}

impl<'a> Contents<'a> {
    fn of(step: &'a SignInStep, l10n: L10n) -> Self {
        match step {
            SignInStep::Code { code, link, .. } => Self {
                link: Some(link),
                open: Some(l10n.fmt("sync-readest-open", &[("link", short_link(link).into())])),
                code: Some(code),
                state: l10n.t("sync-readest-waiting").into_owned(),
                retry: false,
            },
            SignInStep::Failed(error) => {
                Self { link: None, open: None, code: None, state: format::sign_in_error(error, l10n), retry: true }
            }
            // Waiting, and the fallback no page should draw.
            _ => Self {
                link: None,
                open: None,
                code: None,
                state: l10n.t("sync-readest-getting-code").into_owned(),
                retry: false,
            },
        }
    }
}

/// The link as someone types it: no scheme, and the code is shown apart.
fn short_link(link: &str) -> &str {
    let link = link.strip_prefix("https://").unwrap_or(link);
    link.split_once('?').map_or(link, |(page, _)| page)
}

/// Where each part of the panel goes.
struct Layout {
    qr: Option<Rect>,
    link: Option<Rect>,
    code: Option<Rect>,
    state: Rect,
    cancel: Rect,
    retry: Option<Rect>,
}

fn code_style(t: &Theme) -> TextStyle {
    TextStyle::new(t.pt(20.0), Weight::SemiBold, Family::Sans).tracking(0.15)
}

fn style_chars(t: &Theme) -> (TextStyle, TextStyle, TextStyle) {
    (t.body.gray(INK2), code_style(t), t.body)
}

impl SignInPanel {
    pub(super) fn new(screen: Rect, l10n: L10n) -> Self {
        Self {
            screen,
            sheet: None,
            cancel: Button::new(l10n.t("action-cancel"), ButtonKind::Secondary),
            retry: Button::new(l10n.t("common-try-again"), ButtonKind::Primary),
            retry_visible: false,
            qr: None,
        }
    }

    fn sheet(&mut self, t: &Theme, l10n: L10n) -> &Sheet {
        self.sheet.get_or_insert_with(|| {
            let height = (self.screen.h - t.top_bar).max(1);
            Sheet::open(l10n.t("sync-readest-sign-in").into_owned(), height, self.screen, t)
        })
    }

    fn layout(&self, text: &mut TextRenderer, t: &Theme, contents: &Contents<'_>) -> (Rect, Rect, Layout) {
        let sheet = self.sheet.as_ref().expect("built before layout");
        let rect = sheet.rect();
        let content = sheet.content(t);
        let inner = Rect::new(content.x, content.y + t.mm(2.0), content.w, (content.h - t.mm(4.0)).max(0));
        let (link_style, code_style, state_style) = style_chars(t);
        let state_h = |text: &mut TextRenderer, w: i32| {
            text.measure(&contents.state, state_style, Some(w as f32)).1.ceil() as i32
        };
        let link_h = |text: &mut TextRenderer, w: i32| {
            contents.open.as_deref().map_or(0, |link| text.measure(link, link_style, Some(w as f32)).1.ceil() as i32)
        };
        let code_h = code_style.line_height().ceil() as i32;
        let button_y = inner.bottom() - t.button_h;
        let (cancel_rect, retry_rect) = if contents.retry {
            let gap = t.mm(3.0);
            let w = ((inner.w - gap).max(0)) / 2;
            (Rect::new(inner.x, button_y, w, t.button_h), Some(Rect::new(inner.right() - w, button_y, w, t.button_h)))
        } else {
            (Rect::new(inner.x, button_y, inner.w, t.button_h), None)
        };
        let body_top = inner.y;
        let body_bottom = (button_y - t.mm(4.0)).max(body_top);
        let avail_h = body_bottom - body_top;
        let gap_text = t.mm(3.0);

        // Wide panels put the QR code on the left and the text on the right;
        // tall ones stack everything, shrinking the QR code first.
        if inner.w > inner.h
            && let Some(link) = contents.open.as_deref()
            && contents.code.is_some()
        {
            let gap = t.mm(6.0);
            let qr_side = t.mm(QR_MM).min(avail_h).min(inner.w * 2 / 5);
            let right_w = inner.w - qr_side - gap;
            if qr_side > 0 && right_w > 0 {
                let link_h = text.measure(link, link_style, Some(right_w as f32)).1.ceil() as i32;
                let state_h = text.measure(&contents.state, state_style, Some(right_w as f32)).1.ceil() as i32;
                let used_h = link_h + gap_text + code_h + gap_text + state_h;
                if used_h <= avail_h {
                    let qr = Rect::new(inner.x, body_top + (avail_h - qr_side) / 2, qr_side, qr_side);
                    let column_x = inner.x + qr_side + gap;
                    let mut y = body_top + (avail_h - used_h) / 2;
                    let link_rect = Rect::new(column_x, y, right_w, link_h);
                    y += link_h + gap_text;
                    let code_rect = Rect::new(column_x, y, right_w, code_h);
                    y += code_h + gap_text;
                    let state_rect = Rect::new(column_x, y, right_w, state_h);
                    return (
                        rect,
                        inner,
                        Layout {
                            qr: Some(qr),
                            link: Some(link_rect),
                            code: Some(code_rect),
                            state: state_rect,
                            cancel: cancel_rect,
                            retry: retry_rect,
                        },
                    );
                }
            }
        }

        // Stacked layout. The QR code takes what the text leaves; the text
        // pieces keep the height they measure so a long error still fits.
        let has_link = contents.open.is_some();
        let has_code = contents.code.is_some();
        let link_h = link_h(text, inner.w);
        let state_h = state_h(text, inner.w);
        let items = usize::from(has_link) + usize::from(has_code) + 1;
        let gaps = gap_text * items.saturating_sub(1) as i32;
        let fixed = link_h + if has_code { code_h } else { 0 } + state_h + gaps;
        let qr_gap = if has_code { t.mm(3.0) } else { 0 };
        let qr_side = if has_code { (avail_h - fixed - qr_gap).max(0).min(t.mm(QR_MM)).min(inner.w) } else { 0 };
        let used_h = fixed + if qr_side > 0 { qr_side + qr_gap } else { 0 };
        let mut y = body_top + ((avail_h - used_h).max(0)) / 2;
        let qr = (qr_side > 0).then(|| {
            let r = Rect::new(inner.x + (inner.w - qr_side) / 2, y, qr_side, qr_side);
            y += qr_side + qr_gap;
            r
        });
        let link_rect = has_link.then(|| {
            let r = Rect::new(inner.x, y, inner.w, link_h);
            y += link_h + gap_text;
            r
        });
        let code_rect = has_code.then(|| {
            let r = Rect::new(inner.x, y, inner.w, code_h);
            y += code_h + gap_text;
            r
        });
        let state_rect = Rect::new(inner.x, y, inner.w, state_h);
        (
            rect,
            inner,
            Layout { qr, link: link_rect, code: code_rect, state: state_rect, cancel: cancel_rect, retry: retry_rect },
        )
    }

    pub(super) fn draw(&mut self, cx: &mut DrawCx, step: &SignInStep) {
        let t = cx.theme;
        let l10n = cx.l10n;
        self.sheet(t, l10n);
        let contents = Contents::of(step, l10n);
        let (_, _, layout) = self.layout(cx.text, t, &contents);
        self.sheet(t, l10n).draw(cx);
        if let (Some(rect), Some(_)) = (layout.qr, contents.code) {
            if let Some(link) = contents.link
                && self.qr.as_ref().is_none_or(|(encoded, _)| encoded != link)
            {
                self.qr = qrcode::QrCode::with_error_correction_level(link.as_bytes(), qrcode::EcLevel::M)
                    .ok()
                    .map(|qr| (link.to_owned(), qr));
            }
            if let Some((_, qr)) = &self.qr {
                draw_qr(cx, rect, qr);
            }
        } else {
            self.qr = None;
        }
        let (link_style, code_style, state_style) = style_chars(t);
        if let (Some(rect), Some(link)) = (layout.link, contents.open.as_deref()) {
            cx.paragraph(link, link_style, rect, HAlign::Center);
        }
        if let (Some(rect), Some(code)) = (layout.code, contents.code) {
            cx.line(code, code_style, rect, HAlign::Center);
        }
        cx.paragraph(&contents.state, state_style, layout.state, HAlign::Center);
        self.cancel.label = l10n.t("action-cancel").into_owned();
        self.cancel.place(layout.cancel, t);
        self.cancel.draw(cx);
        self.retry_visible = layout.retry.is_some();
        if let Some(rect) = layout.retry {
            self.retry.label = l10n.t("common-try-again").into_owned();
            self.retry.place(rect, t);
            self.retry.draw(cx);
        }
    }

    pub(super) fn on_gesture(&mut self, g: &Gesture) -> Option<PanelEvent> {
        if let Some(sheet) = &mut self.sheet
            && sheet.on_gesture(g)
        {
            return Some(PanelEvent::Cancel);
        }
        if self.cancel.on_gesture(g) {
            return Some(PanelEvent::Cancel);
        }
        if self.retry_visible && self.retry.on_gesture(g) {
            return Some(PanelEvent::Retry);
        }
        None
    }

    #[cfg(test)]
    pub(super) fn cancel_rect(&self) -> Rect {
        self.cancel.rect()
    }

    #[cfg(test)]
    pub(super) fn retry_rect(&self) -> Option<Rect> {
        self.retry_visible.then(|| self.retry.rect())
    }

    /// The panel's parts for `screens/fit_tests.rs`.
    #[cfg(test)]
    pub(super) fn fit_parts(
        screen: Rect,
        step: &SignInStep,
        text: &mut TextRenderer,
        t: &Theme,
        l10n: L10n,
        name: &'static str,
    ) -> Vec<crate::ui::fit::Parts> {
        use crate::ui::fit::{Parts, text_h};
        let mut panel = SignInPanel::new(screen, l10n);
        panel.sheet(t, l10n);
        let contents = Contents::of(step, l10n);
        let (rect, _, layout) = panel.layout(text, t, &contents);
        let (link_style, _, state_style) = style_chars(t);
        let buttons: Vec<Rect> = [Some(layout.cancel), layout.retry].into_iter().flatten().collect();
        let mut parts = Parts::new(name, rect, buttons);
        if let (Some(rect), Some(link)) = (layout.link, contents.open.as_deref()) {
            parts = parts.body(rect, text_h(text, link, link_style, rect.w));
        }
        parts = parts.body(layout.state, text_h(text, &contents.state, state_style, layout.state.w));
        if let Some(title) = panel.sheet.as_ref().and_then(|s| s.title_rect(t)) {
            let needed = text.width(&l10n.t("sync-readest-sign-in"), t.heading).ceil() as i32;
            parts = parts.title(title, needed);
        }
        vec![parts]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sync::service::SignInError;

    #[test]
    fn panel_shows_the_link_code_and_state_for_each_step() {
        let t = Theme::for_dpi(167);
        let screen = Rect::new(0, 0, 600, 800);
        let l10n = L10n::default();
        let mut panel = SignInPanel::new(screen, l10n);
        panel.sheet(&t, l10n);
        let code = SignInStep::Code {
            code: "ABCD-EFGH".into(),
            link: "https://web.readest.com/link?code=ABCD-EFGH".into(),
            expires: std::time::Instant::now(),
        };
        let contents = Contents::of(&code, l10n);
        assert_eq!(contents.link, Some("https://web.readest.com/link?code=ABCD-EFGH"));
        assert!(
            contents.open.as_ref().is_some_and(|open| open.contains(" web.readest.com/link ")),
            "{:?}",
            contents.open
        );
        assert_eq!(contents.code, Some("ABCD-EFGH"));
        assert!(!contents.retry);
        let mut text = TextRenderer::new();
        let (_, _, layout) = panel.layout(&mut text, &t, &contents);
        assert!(layout.qr.is_some() && layout.link.is_some() && layout.code.is_some() && layout.retry.is_none());

        let expired = SignInStep::Failed(SignInError::Expired);
        let contents = Contents::of(&expired, l10n);
        assert!(contents.retry && contents.state == "The sign-in code expired");
        let (_, _, layout) = panel.layout(&mut text, &t, &contents);
        assert!(layout.qr.is_none() && layout.retry.is_some());

        let refused = SignInStep::Failed(SignInError::Refused);
        let contents = Contents::of(&refused, l10n);
        assert!(contents.retry && contents.state == "Readest refused the sign-in");
    }
}
