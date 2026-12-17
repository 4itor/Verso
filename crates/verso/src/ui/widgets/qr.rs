//! QR codes drawn on the canvas: the modules as large as fit in a rect,
//! on whole pixels. Dark mode draws a tight 4-module white (canvas `INK`)
//! quiet-zone plate around dark (`PAPER`) modules so phones scan it on a
//! black page.

use crate::geom::Rect;
use crate::platform::RefreshMode;
use crate::ui::theme::{INK, PAPER};
use crate::ui::widget::DrawCx;

/// Draws `qr` centred in `rect`. The caller keeps the encoded text and its
/// `QrCode` so a screen that redraws for another reason doesn't encode it
/// again.
pub fn draw_qr(cx: &mut DrawCx, rect: Rect, qr: &qrcode::QrCode) {
    cx.hint(rect, RefreshMode::Ui);
    let n = qr.width() as i32;
    let dark_mode = cx.canvas.is_dark();
    let pad = if dark_mode { 8 } else { 2 };
    let module = (rect.w.min(rect.h) / (n + pad)).max(1);
    let x0 = rect.x + (rect.w - module * n) / 2;
    let y0 = rect.y + (rect.h - module * n) / 2;
    let module_gray = if dark_mode {
        if let Some(plate) =
            Rect::new(x0 - 4 * module, y0 - 4 * module, (n + 8) * module, (n + 8) * module).intersect(&rect)
        {
            cx.fill(plate, INK);
        }
        PAPER
    } else {
        INK
    };
    let colors = qr.to_colors();
    for y in 0..n {
        let mut x = 0;
        while x < n {
            let dark = |x: i32| colors[(y * n + x) as usize] == qrcode::Color::Dark;
            if !dark(x) {
                x += 1;
                continue;
            }
            let start = x;
            while x < n && dark(x) {
                x += 1;
            }
            cx.fill(Rect::new(x0 + start * module, y0 + y * module, (x - start) * module, module), module_gray);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::{Canvas, IconRenderer, TextRenderer};
    use crate::ui::theme::Theme;

    #[test]
    fn dark_qr_draws_a_tight_four_module_quiet_zone_plate() {
        let qr =
            qrcode::QrCode::with_error_correction_level(b"http://10.0.0.2/?code=4827", qrcode::EcLevel::M).unwrap();
        let n = qr.width() as i32;
        let rect = Rect::new(40, 40, 340, 340);
        let theme = Theme::for_dpi(300);
        let (mut text, mut icons, mut hints) = (TextRenderer::new(), IconRenderer::default(), vec![]);

        let mut light = Canvas::new(420, 420);
        light.fill(PAPER);
        draw_qr(&mut DrawCx::english(&mut light, &mut text, &mut icons, &theme, &mut hints), rect, &qr);
        // Light mode draws no plate: quiet zone outside modules remains PAPER.
        assert_eq!(light.gray_data()[40 * 420 + 40], PAPER);
        assert_eq!(hints.last().map(|u| (u.rect, u.mode)), Some((rect, RefreshMode::Ui)));

        let mut dark = Canvas::new(420, 420);
        dark.set_dark(true);
        dark.fill(PAPER);
        draw_qr(&mut DrawCx::english(&mut dark, &mut text, &mut icons, &theme, &mut vec![]), rect, &qr);

        let module = (rect.w.min(rect.h) / (n + 8)).max(1);
        let x0 = rect.x + (rect.w - module * n) / 2;
        let y0 = rect.y + (rect.h - module * n) / 2;
        let plate = Rect::new(x0 - 4 * module, y0 - 4 * module, (n + 8) * module, (n + 8) * module);
        let mut out = vec![0u8; 420 * 420];
        dark.copy_gray(dark.bounds(), &mut out, 420, true);
        let at = |x: i32, y: i32| out[y as usize * 420 + x as usize];
        // Outside plate is black background; inside 4-module border is white; (0, 0) finder corner is black.
        assert_eq!(at(plate.x - 1, plate.y), 0, "plate is tight to (n+8)*module");
        assert_eq!(at(plate.x, plate.y), 255, "quiet-zone corner is white on dark panel");
        assert_eq!(at(x0 - 1, y0 - 1), 255, "quiet-zone inner margin is white");
        assert_eq!(at(x0, y0), 0, "finder top-left dark module is black on dark panel");
    }
}
