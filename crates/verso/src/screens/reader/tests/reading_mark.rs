//! Temporary mid-page reading mark: margin long-press, drag, toggle, draw and
//! auto-clear on page turn.

use super::*;
use crate::geom::Point;
use crate::gfx::{Canvas, IconRenderer, TextRenderer};
use crate::screens::reader::reading_mark::{detect_line_centers, dot_center, text_scan_range};
use crate::store::{MarginSide, ReadingMark};

/// Paints a horizontal band of ink across the text column on a 600x800 Gray8 page.
fn paint_band(pixels: &mut [u8], x0: usize, x1: usize, y0: usize, y1: usize, gray: u8) {
    for y in y0..=y1 {
        for x in x0..x1 {
            pixels[y * 600 + x] = gray;
        }
    }
}

fn ready_reader(name: &str) -> (Reader, std::sync::mpsc::Receiver<Command>, Theme) {
    let (mut r, commands) = test_reader(name);
    let theme = Theme::for_dpi(150);
    r.pages = 10;
    r.layout = LayoutState::Idle { trying: false };
    r.target = 5;
    r.shown = Some(test_page(1, 5));
    r.cache.insert(test_page(1, 5), (5, 0));
    r.cache.insert(test_page(1, 6), (5, 0));
    (r, commands, theme)
}

#[test]
fn margin_long_press_places_drags_draws_and_toggles_dot() {
    let (mut r, commands, theme) = ready_reader("reading-mark-basic");
    let geometry = r.page_geometry(theme.dpi);
    let left_p = Point::new(geometry.side / 2, 320);

    // Long-press in the left margin places a dot without starting selection.
    test_cx(&theme, |cx| {
        r.on_gesture(Gesture::Down(left_p), cx);
        r.on_gesture(Gesture::LongPress(left_p), cx);
        r.on_gesture(Gesture::End(left_p), cx);
        assert!(*cx.needs_redraw);
    });
    assert!(commands.try_iter().all(|c| !matches!(c, Command::Select { .. })));
    let placed = r.reading_mark.mark.clone().expect("dot should be placed");
    assert_eq!(placed.side, MarginSide::Left);
    assert_eq!(placed.page_position, Position("page-5".into()));

    // Drawing paints the dot at its computed center on the matching page.
    let center = dot_center(&placed, r.screen, &geometry, &theme);
    let (mut canvas, mut text, mut icons) = (Canvas::new(600, 800), TextRenderer::new(), IconRenderer::default());
    let mut hints = vec![];
    r.draw(&mut DrawCx::new(&mut canvas, &mut text, &mut icons, &theme, crate::i18n::L10n::english(), &mut hints));
    assert_eq!(canvas.gray_data()[(center.y * 600 + center.x) as usize], INK);
    assert!(hints.is_empty());

    // Long-press in the right margin moves the dot; dragging shifts it with Fast hint.
    let right_start = Point::new(r.screen.w - geometry.side / 2, 420);
    let right_drag = Point::new(r.screen.w - geometry.side / 2, 540);
    test_cx(&theme, |cx| {
        r.on_gesture(Gesture::Down(right_start), cx);
        r.on_gesture(Gesture::LongPress(right_start), cx);
        r.on_gesture(Gesture::Move(right_drag), cx);
    });
    let dragged = r.reading_mark.mark.clone().expect("dot should follow drag");
    assert_eq!(dragged.side, MarginSide::Right);
    assert!(dragged.y_bp > placed.y_bp);

    let mut drag_hints = vec![];
    r.draw(&mut DrawCx::new(&mut canvas, &mut text, &mut icons, &theme, crate::i18n::L10n::english(), &mut drag_hints));
    assert!(drag_hints.iter().any(|u| u.mode == RefreshMode::Fast));

    // Lifting saves the drag; the app's fast debt cleans up its trail.
    test_cx(&theme, |cx| {
        r.on_gesture(Gesture::End(right_drag), cx);
    });
    assert!(!r.reading_mark.active());

    // Long-press inside the text column does not move the dot (routes to selection).
    let text_p = Point::new(300, 260);
    test_cx(&theme, |cx| {
        r.on_gesture(Gesture::Down(text_p), cx);
        r.on_gesture(Gesture::LongPress(text_p), cx);
        r.on_gesture(Gesture::End(text_p), cx);
    });
    assert_eq!(r.reading_mark.mark.as_ref(), Some(&dragged));
    assert!(commands.try_iter().any(|c| matches!(c, Command::Select { .. })));

    // Long-pressing near the existing dot removes it, and the held finger's
    // jitter doesn't put it back.
    let jitter = Point::new(right_drag.x + 1, right_drag.y + 1);
    test_cx(&theme, |cx| {
        r.on_gesture(Gesture::Down(right_drag), cx);
        r.on_gesture(Gesture::LongPress(right_drag), cx);
        r.on_gesture(Gesture::Move(jitter), cx);
        r.on_gesture(Gesture::End(jitter), cx);
    });
    assert!(r.reading_mark.mark.is_none());

    // With the setting off, a margin long-press is an ordinary one.
    r.settings.reading_mark = false;
    test_cx(&theme, |cx| {
        r.on_gesture(Gesture::Down(left_p), cx);
        r.on_gesture(Gesture::LongPress(left_p), cx);
        r.on_gesture(Gesture::End(left_p), cx);
    });
    assert!(r.reading_mark.mark.is_none());

    remove_store("reading-mark-basic");
}

#[test]
fn page_turn_auto_clears_reading_mark_and_persists() {
    let (mut r, _commands, theme) = ready_reader("reading-mark-clear");
    let geometry = r.page_geometry(theme.dpi);
    let left_p = Point::new(geometry.side / 2, 400);

    test_cx(&theme, |cx| {
        r.on_gesture(Gesture::Down(left_p), cx);
        r.on_gesture(Gesture::LongPress(left_p), cx);
        r.on_gesture(Gesture::End(left_p), cx);
    });
    r.flush_position().expect("flush saved mark");
    let saved = r.store.book("book").reading_mark.expect("mark saved in BookState");
    assert_eq!(saved.side, MarginSide::Left);
    assert_eq!(saved.page_position, Position("page-5".into()));

    // A jump away and back (a link, Contents, Back) keeps the mark.
    test_cx(&theme, |cx| r.go_to(6, false, cx));
    assert_eq!(r.shown.as_ref().unwrap().number, 6);
    test_cx(&theme, |cx| r.go_to(5, false, cx));
    assert_eq!(r.shown.as_ref().unwrap().number, 5);
    assert_eq!(r.reading_mark.mark.as_ref(), Some(&saved));

    // Turning forward to page 6 auto-clears the mark in memory and on disk.
    tap_at(&mut r, &theme, Point::new(500, 400));
    assert_eq!(r.shown.as_ref().unwrap().number, 6);
    assert!(r.reading_mark.mark.is_none());
    r.flush_position().expect("flush cleared mark");
    assert!(r.store.book("book").reading_mark.is_none());

    // Restoring a mark whose page_position doesn't match the shown page draws nothing.
    r.reading_mark(Some(ReadingMark { side: MarginSide::Left, y_bp: 5000, page_position: Position("page-5".into()) }));
    let center = dot_center(r.reading_mark.mark.as_ref().unwrap(), r.screen, &geometry, &theme);
    let (mut canvas, mut text, mut icons) = (Canvas::new(600, 800), TextRenderer::new(), IconRenderer::default());
    let mut hints = vec![];
    r.draw(&mut DrawCx::new(&mut canvas, &mut text, &mut icons, &theme, crate::i18n::L10n::english(), &mut hints));
    assert_eq!(canvas.gray_data()[(center.y * 600 + center.x) as usize], 255);

    remove_store("reading-mark-clear");
}

#[test]
fn margin_long_press_snaps_to_nearest_line_center_and_moves_to_adjacent_line() {
    let (mut r, _commands, theme) = ready_reader("reading-mark-snap");
    let geometry = r.page_geometry(theme.dpi);
    let mut page = (*test_page(1, 5)).clone();
    let mut pixels = vec![255u8; 600 * 800];
    let (x0, x1) = (geometry.side as usize + 4, (600 - geometry.side) as usize - 4);
    // Line 1: dense x-height at y=200..=214, plus sparse descender tail at y=215..=219.
    paint_band(&mut pixels, x0, x1, 200, 214, 0);
    paint_band(&mut pixels, x0, x0 + 30, 215, 219, 0);
    // Line 2: close below at y=236..=250 (22 px / ~3.7 mm below line 1 center).
    paint_band(&mut pixels, x0, x1, 236, 250, 0);
    // Tall illustration block at y=400..=560 (> 18 mm at 150 dpi): ignored by line detection.
    paint_band(&mut pixels, x0, x1, 400, 560, 0);
    page.pixels = pixels.into();
    let page = Arc::new(page);
    r.shown = Some(page.clone());

    let lines = detect_line_centers(
        &page,
        r.screen,
        &geometry,
        &theme,
        text_scan_range(r.screen, &geometry, MarginSide::Left, 1, 0),
    );
    assert_eq!(lines.len(), 2, "expected 2 text lines and skipped illustration, got {lines:?}");
    // Weighted center stays inside the dense x-height body (near 207) rather than
    // being dragged to the geometric midpoint (210) by the sparse descender.
    assert!((lines[0] - 207).abs() <= 1, "line 1 optical center: {}", lines[0]);
    assert_eq!(lines[1], 243);

    // Long-pressing in the gap between lines (y=220, closer to line 1) snaps to line 1.
    let gap_near_1 = Point::new(geometry.side / 2, 220);
    test_cx(&theme, |cx| {
        r.on_gesture(Gesture::Down(gap_near_1), cx);
        r.on_gesture(Gesture::LongPress(gap_near_1), cx);
        r.on_gesture(Gesture::End(gap_near_1), cx);
    });
    let c1 = dot_center(r.reading_mark.mark.as_ref().unwrap(), r.screen, &geometry, &theme);
    assert!((c1.y - lines[0]).abs() <= 1, "expected snap to line 1 ({}), got {}", lines[0], c1.y);

    // Long-pressing on the adjacent line 2 moves the dot there instead of deleting it.
    let on_line_2 = Point::new(geometry.side / 2, 240);
    test_cx(&theme, |cx| {
        r.on_gesture(Gesture::Down(on_line_2), cx);
        r.on_gesture(Gesture::LongPress(on_line_2), cx);
        r.on_gesture(Gesture::End(on_line_2), cx);
    });
    let c2 = dot_center(r.reading_mark.mark.as_ref().unwrap(), r.screen, &geometry, &theme);
    assert!((c2.y - lines[1]).abs() <= 1, "expected move to line 2 ({}), got {}", lines[1], c2.y);

    // Long-pressing the same line 2 again toggles the dot off.
    test_cx(&theme, |cx| {
        r.on_gesture(Gesture::Down(on_line_2), cx);
        r.on_gesture(Gesture::LongPress(on_line_2), cx);
        r.on_gesture(Gesture::End(on_line_2), cx);
    });
    assert!(r.reading_mark.mark.is_none());

    // Long-pressing beside the skipped illustration falls back to raw touch y (y=480).
    let beside_image = Point::new(geometry.side / 2, 480);
    test_cx(&theme, |cx| {
        r.on_gesture(Gesture::Down(beside_image), cx);
        r.on_gesture(Gesture::LongPress(beside_image), cx);
        r.on_gesture(Gesture::End(beside_image), cx);
    });
    let ci = dot_center(r.reading_mark.mark.as_ref().unwrap(), r.screen, &geometry, &theme);
    assert!((ci.y - 480).abs() <= 1, "expected unsnapped fallback at 480, got {}", ci.y);

    remove_store("reading-mark-snap");
}
#[test]
fn two_page_reading_mark_snaps_to_its_own_page() {
    let (mut r, _commands) = test_reader("reading-mark-two-pages");
    let theme = Theme::for_dpi(300);
    r.screen = crate::geom::Rect::new(0, 0, 1200, 800);
    r.dpi = 300;
    r.settings.page_layout.two_pages = true;
    assert_eq!(r.columns(), 2);
    r.pages = 10;
    r.layout = LayoutState::Idle { trying: false };
    let geometry = r.page_geometry(theme.dpi);
    let mut page = (*test_page(1, 5)).clone();
    let mut pixels = vec![255u8; 1200 * 800];
    let paint = |pixels: &mut [u8], (x0, x1): (i32, i32), y0: usize, y1: usize| {
        for y in y0..=y1 {
            for x in (x0 + 4)..(x1 - 4) {
                pixels[y * 1200 + x as usize] = 0;
            }
        }
    };
    let font_px = r.font_px();
    let left = text_scan_range(r.screen, &geometry, MarginSide::Left, 2, font_px);
    let right = text_scan_range(r.screen, &geometry, MarginSide::Right, 2, font_px);
    paint(&mut pixels, left, 200, 214);
    paint(&mut pixels, right, 260, 274);
    page.pixels = pixels.into();
    let page = Arc::new(page);
    r.shown = Some(page.clone());
    assert_eq!(detect_line_centers(&page, r.screen, &geometry, &theme, left), vec![207]);
    assert_eq!(detect_line_centers(&page, r.screen, &geometry, &theme, right), vec![267]);
    let left_p = Point::new(geometry.side / 2, 260);
    test_cx(&theme, |cx| {
        r.on_gesture(Gesture::Down(left_p), cx);
        r.on_gesture(Gesture::LongPress(left_p), cx);
        r.on_gesture(Gesture::End(left_p), cx);
    });
    let placed = r.reading_mark.mark.clone().expect("dot placed in the left margin");
    assert_eq!(placed.side, MarginSide::Left);
    let center = dot_center(&placed, r.screen, &geometry, &theme);
    assert!((center.y - 207).abs() <= 1, "snapped to the left page line: {}", center.y);
    let right_p = Point::new(r.screen.w - geometry.side / 2, 207);
    test_cx(&theme, |cx| {
        r.on_gesture(Gesture::Down(right_p), cx);
        r.on_gesture(Gesture::LongPress(right_p), cx);
        r.on_gesture(Gesture::End(right_p), cx);
    });
    let placed = r.reading_mark.mark.clone().expect("dot placed in the right margin");
    assert_eq!(placed.side, MarginSide::Right);
    let center = dot_center(&placed, r.screen, &geometry, &theme);
    assert!((center.y - 267).abs() <= 1, "snapped to the right page line: {}", center.y);
    remove_store("reading-mark-two-pages");
}
