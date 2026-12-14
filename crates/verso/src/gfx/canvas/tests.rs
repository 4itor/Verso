//! Canvas tests: gray and RGBA drawing, oriented copies, highlights and the
//! ignored rotation benchmark.

use super::*;

#[test]
fn dashed_outline_alternates_along_edges_and_stays_inside() {
    let mut canvas = Canvas::new(120, 60);
    canvas.fill(255);
    canvas.stroke_dashed_rounded_rect(Rect::new(10, 10, 100, 40), 6.0, 4.0, 8.0, 0x55);
    let px = |x: u32, y: u32| canvas.gray_data()[(y * 120 + x) as usize];
    // Along the straight top edge (row 11, inside the 4 px stroke) there
    // are both inked dashes and paper gaps.
    let top: Vec<u8> = (20..100).map(|x| px(x, 11)).collect();
    assert!(top.contains(&0x55) && top.contains(&255), "{top:?}");
    // Nothing outside the rect, and the inside stays clear.
    for y in 0..60 {
        for x in 0..120 {
            if !Rect::new(10, 10, 100, 40).contains(crate::geom::Point::new(x as i32, y as i32)) {
                assert_eq!(px(x, y), 255, "({x}, {y})");
            }
        }
    }
    assert_eq!(px(60, 30), 255);
}

#[test]
fn saved_highlights_preserve_black_text_and_overlaps_are_idempotent() {
    let mut canvas = Canvas::new(20, 20);
    canvas.fill_rect(Rect::new(4, 4, 5, 5), 0);
    canvas.highlight_rect(Rect::new(0, 0, 12, 12), YELLOW);
    let first = canvas.gray_data().to_vec();
    canvas.highlight_rect(Rect::new(0, 0, 12, 12), YELLOW);
    assert_eq!(canvas.gray_data(), first);
    assert_eq!(canvas.gray_data()[4 * 20 + 4], 0);
    assert_eq!(canvas.gray_data()[0], 210);
    assert_eq!(canvas.gray_data()[19 * 20 + 19], 255);

    // Dark mode keeps white ink readable on panel, tints dark paper, and stays idempotent.
    for mode in [ColorMode::Gray8, ColorMode::Color32] {
        let mut dark = Canvas::with_mode(20, 20, mode);
        dark.set_dark(true);
        dark.fill(255); // paper (flips to 0)
        dark.fill_rect(Rect::new(4, 4, 5, 5), 0); // ink (flips to 255)
        dark.highlight_rect(Rect::new(0, 0, 12, 12), YELLOW);
        let first = dark.raw().to_vec();
        dark.highlight_rect(Rect::new(0, 0, 12, 12), YELLOW);
        assert_eq!(dark.raw(), first);
        let mut out = vec![0u8; 20 * 20 * dark.bytes_per_pixel()];
        if mode == ColorMode::Gray8 {
            dark.copy_gray(dark.bounds(), &mut out, 20, true);
            assert_eq!(out[4 * 20 + 4], 255, "white ink preserved");
            assert_eq!(out[0], 0x55, "dark highlight gray on panel");
            assert_eq!(out[19 * 20 + 19], 0, "dark paper outside highlight");
        } else {
            dark.copy_rgba(dark.bounds(), &mut out, 20, true);
            assert_eq!(&out[(4 * 20 + 4) * 4..][..4], &[255, 255, 255, 255]);
            assert_eq!(&out[..4], &[145, 112, 0, 255]);
            assert_eq!(&out[(19 * 20 + 19) * 4..][..4], &[0, 0, 0, 255]);
        }
    }
}

#[test]
fn dark_picture_blits_preserve_pixels_after_copy_while_blit_gray_does_not_flip() {
    let rgb: Vec<u8> = [
        [17, 41, 89],
        [200, 10, 30],
        [1, 2, 3], // exercises luma truncation vs ^ 0xff
        [250, 251, 252],
        [80, 160, 40],
        [128, 128, 128],
    ]
    .into_iter()
    .flatten()
    .collect();
    let gray = vec![0u8, 34, 102, 153, 204, 255];

    for mode in [ColorMode::Gray8, ColorMode::Color32] {
        let mut light = Canvas::with_mode(6, 4, mode);
        let mut dark = Canvas::with_mode(6, 4, mode);
        dark.set_dark(true);

        light.blit_rgb_picture(Rect::new(1, 0, 3, 2), &rgb, 3);
        dark.blit_rgb_picture(Rect::new(1, 0, 3, 2), &rgb, 3);
        light.blit_gray_picture(Rect::new(1, 2, 3, 2), &gray, 3);
        dark.blit_gray_picture(Rect::new(1, 2, 3, 2), &gray, 3);

        if mode == ColorMode::Gray8 {
            let (mut l_out, mut d_out) = (vec![0u8; 24], vec![0u8; 24]);
            light.copy_gray(light.bounds(), &mut l_out, 6, false);
            dark.copy_gray(dark.bounds(), &mut d_out, 6, true);
            for y in 0..4 {
                for x in 1..4 {
                    assert_eq!(d_out[y * 6 + x], l_out[y * 6 + x], "Gray8 ({x},{y})");
                }
            }
        } else {
            let (mut l_out, mut d_out) = (vec![0u8; 24 * 4], vec![0u8; 24 * 4]);
            light.copy_rgba(light.bounds(), &mut l_out, 6, false);
            dark.copy_rgba(dark.bounds(), &mut d_out, 6, true);
            for y in 0..4 {
                for x in 1..4 {
                    let i = (y * 6 + x) * 4;
                    assert_eq!(&d_out[i..i + 4], &l_out[i..i + 4], "Color32 ({x},{y})");
                }
            }
        }

        // Plain blit_gray (used for highlight patches) must not flip on a dark canvas.
        let mut patch_dark = Canvas::with_mode(3, 2, mode);
        patch_dark.set_dark(true);
        patch_dark.blit_gray(Rect::new(0, 0, 3, 2), &gray, 3);
        assert_eq!(patch_dark.raw()[0], 0);
    }
}
#[test]
fn bounded_shapes_match_the_full_rgba_rasterizer() {
    let (w, h) = (371, 289);
    let mut canvas = Canvas::new(w, h);
    let page: Vec<_> = (0..w * h).map(|i| (i % 256) as u8).collect();
    canvas.set_gray(&page);
    let mut rgba = tiny_skia::Pixmap::new(w, h).unwrap();
    for (px, &g) in rgba.data_mut().as_chunks_mut::<4>().0.iter_mut().zip(&page) {
        *px = [g, g, g, 255];
    }
    let paths = [
        rounded_rect_path(Rect::new(5, 3, 360, 280), 17.3).unwrap(),
        rounded_rect_path(Rect::new(-11, -9, 150, 180), 9.8).unwrap(),
        rounded_rect_path(Rect::new(325, 229, 92, 103), 16.0).unwrap(),
        rounded_rect_path(Rect::new(29, 51, 300, 56), 28.0).unwrap(),
        rounded_rect_path(Rect::new(7, 113, 23, 150), 11.5).unwrap(),
        PathBuilder::from_circle(187.25, 137.75, 103.6).unwrap(),
        PathBuilder::from_circle(-1.5, 280.5, 28.75).unwrap(),
    ];
    for (i, path) in paths.iter().enumerate() {
        for width in [None, Some(0.75), Some(1.0), Some(3.5), Some(9.0)] {
            let stroke = width.map(|width| Stroke { width, ..Stroke::default() });
            let gray = (i * 47) as u8;
            canvas.draw_path(path, stroke.as_ref(), gray);
            if let Some(stroke) = &stroke {
                rgba.stroke_path(path, &paint(gray), stroke, Transform::identity(), None);
            } else {
                rgba.fill_path(path, &paint(gray), FillRule::Winding, Transform::identity(), None);
            }
            let expected: Vec<_> = rgba.pixels().iter().map(|p| p.red()).collect();
            let mismatches: Vec<_> =
                canvas.gray_data().iter().zip(&expected).enumerate().filter(|(_, (a, b))| a != b).take(5).collect();
            assert!(mismatches.is_empty(), "path {i}, stroke {width:?}: {mismatches:?}");
        }
    }
    assert_eq!(canvas.gray_data().len(), (w * h) as usize);
    let mut screen = Canvas::new(1272, 1696);
    screen.fill_rounded_rect(screen.bounds(), 12.0, 51);
    screen.stroke_rounded_rect(screen.bounds(), 12.0, 3.0, 0);
    assert!(screen.shape_rgba.capacity() <= 1272 * SHAPE_ROWS * 4);
    canvas.set_gray(&page);
    assert_eq!(canvas.gray_data(), page, "restoring a page removes all shapes");
}

#[test]
fn stroke_rounded_rect_matches_full_tiny_skia_pixel_for_pixel() {
    let cases: &[(u32, u32, Rect, f32, f32, u8)] = &[
        // Square corners (Stack covers, Latest frame)
        (400, 500, Rect::new(20, 30, 210, 315), 0.0, 1.0, 0),
        (400, 500, Rect::new(20, 30, 210, 315), 0.0, 3.0, 0),
        (400, 500, Rect::new(20, 30, 210, 315), 0.0, 4.0, 51),
        (400, 500, Rect::new(20, 30, 210, 315), 1.5, 4.0, 0), // radius <= width/2 -> square inner path
        (400, 500, Rect::new(-15, -10, 120, 140), 0.0, 3.0, 17), // clipped top-left
        (400, 500, Rect::new(340, 440, 120, 140), 0.0, 4.0, 85), // clipped bottom-right
        (400, 500, Rect::new(10, 10, 5, 20), 0.0, 3.0, 0),    // 2*width > rect.w (solid fill)
        (400, 500, Rect::new(10, 10, 20, 5), 0.0, 3.0, 0),    // 2*width > rect.h (solid fill)
        (400, 500, Rect::new(10, 10, 3, 20), 0.0, 3.0, 0),    // rect.w == width (empty inner)
        // Rounded corners (All books covers, buttons, sheets, menus)
        (400, 500, Rect::new(25, 40, 257, 365), 18.0, 4.0, 0),
        (400, 500, Rect::new(25, 40, 257, 365), 18.0, 8.0, 34),
        (400, 500, Rect::new(13, 17, 350, 106), 18.0, 4.0, 0), // wide button
        (400, 500, Rect::new(13, 17, 350, 53), 26.5, 4.0, 0),  // wide pill (badge/toggle)
        (400, 500, Rect::new(13, 17, 53, 350), 26.5, 4.0, 0),  // tall pill
        (400, 500, Rect::new(13, 17, 40, 40), 20.0, 4.0, 0),   // circle-sized rounded square
        (400, 500, Rect::new(5, 3, 360, 280), 17.3, 3.0, 119), // fractional radius
        (400, 500, Rect::new(5, 3, 360, 280), 35.0, 1.0, 0),   // sheet radius, 1px stroke
        (400, 500, Rect::new(5, 3, 360, 280), 35.0, 9.0, 68),  // thick stroke
        (400, 500, Rect::new(-11, -9, 150, 180), 18.0, 4.0, 0), // clipped top-left
        (400, 500, Rect::new(325, 410, 150, 180), 18.0, 4.0, 0), // clipped bottom-right
        (400, 500, Rect::new(10, 10, 200, 30), 18.0, 12.0, 0), // thick stroke on thin rect
        (400, 500, Rect::new(10, 10, 120, 120), 18.0, 0.75, 0), // fractional hairline width
        (400, 500, Rect::new(10, 10, 120, 120), 18.0, 3.5, 0), // fractional width
        (400, 500, Rect::new(500, 500, 100, 100), 18.0, 4.0, 0), // completely off-screen
        // Full Kindle screen coordinates (tests large y/x translations)
        (1272, 1696, Rect::new(59, 609, 257, 365), 18.0, 4.0, 0),
        (1272, 1696, Rect::new(59, 1010, 257, 365), 18.0, 8.0, 0),
        (1272, 1696, Rect::new(59, 200, 1154, 1300), 35.0, 4.0, 0),
    ];
    for (i, &(w, h, rect, radius, width, gray)) in cases.iter().enumerate() {
        let page: Vec<u8> = (0..w as usize * h as usize).map(|k| ((k * 37 + i * 13) % 256) as u8).collect();
        let mut canvas = Canvas::new(w, h);
        canvas.set_gray(&page);
        canvas.stroke_rounded_rect(rect, radius, width, gray);

        // Reference: today's full-pixmap tiny-skia stroke_path.
        let mut rgba = tiny_skia::Pixmap::new(w, h).unwrap();
        for (px, &g) in rgba.data_mut().as_chunks_mut::<4>().0.iter_mut().zip(&page) {
            *px = [g, g, g, 255];
        }
        let half = width / 2.0;
        let inner = tiny_skia::Rect::from_xywh(
            rect.x as f32 + half,
            rect.y as f32 + half,
            rect.w as f32 - width,
            rect.h as f32 - width,
        );
        if let Some(path) = inner.and_then(|r| rounded_path(r, (radius - half).max(0.0))) {
            rgba.stroke_path(&path, &paint(gray), &Stroke { width, ..Stroke::default() }, Transform::identity(), None);
        }
        let expected: Vec<u8> = rgba.pixels().iter().map(|p| p.red()).collect();
        let mismatches: Vec<_> = canvas
            .gray_data()
            .iter()
            .zip(&expected)
            .enumerate()
            .filter(|(_, (a, b))| a != b)
            .take(5)
            .map(|(idx, (a, b))| (idx % w as usize, idx / w as usize, *a, *b))
            .collect();
        assert!(mismatches.is_empty(), "case {i} ({rect:?}, r={radius}, w={width}): {mismatches:?}");
    }
}

#[test]
fn fill_rounded_rect_matches_full_tiny_skia_pixel_for_pixel() {
    let cases: &[(u32, u32, Rect, f32, u8)] = &[
        // Square corners
        (400, 500, Rect::new(20, 30, 210, 315), 0.0, 0),
        (400, 500, Rect::new(-15, -10, 120, 140), 0.0, 51),
        (400, 500, Rect::new(340, 440, 120, 140), 0.0, 255),
        // Odd widths/heights and fractional radii
        (371, 289, Rect::new(5, 3, 359, 279), 17.3, 119),
        (371, 289, Rect::new(7, 11, 101, 213), 12.5, 0),
        (371, 289, Rect::new(13, 17, 351, 53), 26.5, 34),  // wide pill
        (371, 289, Rect::new(13, 17, 53, 251), 26.5, 204), // tall pill
        (371, 289, Rect::new(13, 17, 41, 41), 25.0, 68),   // clamped radius
        (371, 289, Rect::new(10, 10, 1, 1), 5.0, 0),       // 1x1
        (371, 289, Rect::new(10, 10, 0, 50), 10.0, 0),     // empty
        // Clipped sheets / TopDrawer / ReaderMenu top bar (corners off-screen)
        (400, 500, Rect::new(-4, -70, 408, 260), 35.0, 255), // top drawer / reader top panel
        (400, 500, Rect::new(-70, 220, 540, 350), 35.0, 255), // bottom sheet
        (400, 500, Rect::new(-11, -9, 150, 180), 18.0, 17),  // clipped top-left
        (400, 500, Rect::new(325, 410, 150, 180), 18.0, 85), // clipped bottom-right
        (400, 500, Rect::new(500, 500, 100, 100), 18.0, 0),  // completely off-screen
        // Full Kindle screen coordinates (ReaderMenu top bar, sheets, lookup card)
        (1272, 1696, Rect::new(-4, -70, 1280, 245), 35.0, 255),
        (1272, 1696, Rect::new(-70, 896, 1412, 870), 35.0, 255),
        (1272, 1696, Rect::new(59, 200, 1154, 1300), 35.0, 240),
        (1272, 1696, Rect::new(59, 609, 1154, 118), 59.0, 34), // Settings pill (Segmented, Stepper)
        (1272, 1696, Rect::new(-30, 609, 600, 117), 58.5, 34), // clipped pill, odd height
        (1272, 1696, Rect::new(30, 1200, 110, 150), 18.0, 68), // keyboard key
    ];
    for (i, &(w, h, rect, radius, gray)) in cases.iter().enumerate() {
        let page: Vec<u8> = (0..w as usize * h as usize).map(|k| ((k * 37 + i * 13) % 256) as u8).collect();
        let mut rgba = tiny_skia::Pixmap::new(w, h).unwrap();
        for (px, &g) in rgba.data_mut().as_chunks_mut::<4>().0.iter_mut().zip(&page) {
            *px = [g, g, g, 255];
        }
        let mut color = Canvas::with_mode(w, h, ColorMode::Color32);
        color.set_rgba(rgba.data());
        color.fill_rounded_rect(rect, radius, gray);
        if let Some(path) = rounded_rect_path(rect, radius) {
            rgba.fill_path(&path, &paint(gray), FillRule::Winding, Transform::identity(), None);
        }
        assert!(color.raw() == rgba.data(), "case {i} ({rect:?}, r={radius}): Color32");
        let mut canvas = Canvas::new(w, h);
        canvas.set_gray(&page);
        canvas.fill_rounded_rect(rect, radius, gray);
        let expected: Vec<u8> = rgba.pixels().iter().map(|p| p.red()).collect();
        let mismatches: Vec<_> = canvas
            .gray_data()
            .iter()
            .zip(&expected)
            .enumerate()
            .filter(|(_, (a, b))| a != b)
            .take(5)
            .map(|(idx, (a, b))| (idx % w as usize, idx / w as usize, *a, *b))
            .collect();
        assert!(mismatches.is_empty(), "case {i} ({rect:?}, r={radius}): {mismatches:?}");
    }
}

#[test]
fn grayscale_masks_preserve_coverage_rounding_and_clipping() {
    let mut canvas = Canvas::new(260, 2);
    canvas.fill(119);
    let mask: Vec<u8> = (0..=255).collect();
    canvas.blend_mask(2, 0, 256, 1, &mask, 51, canvas.bounds());
    assert_eq!(&canvas.gray_data()[..4], &[119, 119, 119, 119]);
    assert_eq!(canvas.gray_data()[2 + 127], 85);
    assert_eq!(&canvas.gray_data()[257..260], &[51, 119, 119]);
    assert!(canvas.gray_data()[260..].iter().all(|&g| g == 119));
    let mut out = vec![77; 264 * 2];
    canvas.copy_gray(Rect::new(-2, 0, 265, 2), &mut out, 264, false);
    assert_eq!(&out[..260], &canvas.gray_data()[..260]);
    assert_eq!(&out[260..264], &[77; 4]);
}

#[test]
fn grays_survive_conversion() {
    for g in [0u8, 1, 77, 128, 254, 255] {
        assert_eq!(luma(g, g, g), g);
    }
}

#[test]
fn copy_gray_only_touches_rect() {
    let mut c = Canvas::new(8, 4);
    c.fill_rect(Rect::new(2, 1, 3, 2), 0);
    let mut out = vec![200u8; 8 * 4];
    c.copy_gray(Rect::new(1, 1, 5, 1), &mut out, 8, false);
    assert_eq!(&out[8..16], &[200, 255, 0, 0, 0, 255, 200, 200]);
    assert!(out[..8].iter().all(|&v| v == 200));
}

/// Where canvas pixel (x, y) of a `w`×`h` canvas lands in a panel with
/// `stride` pixels per row, written out for each orientation.
fn panel_index(o: Orientation, w: usize, h: usize, stride: usize, x: usize, y: usize) -> usize {
    match o {
        Orientation::Portrait => y * stride + x,
        Orientation::Landscape => (w - 1 - x) * stride + y,
        Orientation::PortraitFlipped => (h - 1 - y) * stride + (w - 1 - x),
        Orientation::LandscapeFlipped => x * stride + (h - 1 - y),
    }
}

/// The panel rectangle covering every pixel of `rect` (on a `w`×`h`
/// canvas), from `panel_index`.
fn panel_rect(o: Orientation, w: usize, h: usize, rect: Rect) -> Option<Rect> {
    let r = rect.intersect(&Rect::new(0, 0, w as i32, h as i32))?;
    let stride = o.screen_size(w as u32, h as u32).0 as usize;
    let corners = [(r.x, r.y), (r.right() - 1, r.bottom() - 1)]
        .map(|(x, y)| panel_index(o, w, h, stride, x as usize, y as usize))
        .map(|i| ((i % stride) as i32, (i / stride) as i32));
    let (x0, x1) = (corners[0].0.min(corners[1].0), corners[0].0.max(corners[1].0));
    let (y0, y1) = (corners[0].1.min(corners[1].1), corners[0].1.max(corners[1].1));
    Some(Rect::new(x0, y0, x1 - x0 + 1, y1 - y0 + 1))
}

#[test]
fn oriented_copies_turn_a_small_canvas() {
    // A 3x2 canvas: 1 2 3 over 4 5 6.
    let mut c = Canvas::new(3, 2);
    c.blit_gray(c.bounds(), &[1, 2, 3, 4, 5, 6], 3);
    for (o, panel, corner) in [
        (Orientation::Portrait, [1, 2, 3, 4, 5, 6], (5, Rect::new(2, 1, 1, 1))),
        // Panel rows, top to bottom, are the canvas columns from right to left.
        (Orientation::Landscape, [3, 6, 2, 5, 1, 4], (1, Rect::new(1, 0, 1, 1))),
        (Orientation::PortraitFlipped, [6, 5, 4, 3, 2, 1], (0, Rect::new(0, 0, 1, 1))),
        // ...and from left to right, each read bottom to top.
        (Orientation::LandscapeFlipped, [4, 1, 5, 2, 6, 3], (4, Rect::new(0, 2, 1, 1))),
    ] {
        let stride = o.screen_size(3, 2).0 as usize;
        let mut out = vec![0u8; 6];
        let whole = c.copy_gray_oriented(c.bounds(), o, &mut out, stride, &mut RotateScratch::default(), false);
        assert_eq!(whole.map(|r| (r.w, r.h)), Some((stride as i32, 6 / stride as i32)), "{o:?}");
        assert_eq!(out, panel, "{o:?}");
        // Only the canvas's bottom-right pixel, from a rect hanging off it.
        let mut out = vec![0u8; 6];
        let changed =
            c.copy_gray_oriented(Rect::new(2, 1, 5, 5), o, &mut out, stride, &mut RotateScratch::default(), false);
        assert_eq!(changed, Some(corner.1), "{o:?}");
        assert_eq!(out.iter().position(|&v| v != 0), Some(corner.0), "{o:?}");
        assert_eq!(out[corner.0], 6);
    }
}

#[test]
fn oriented_gray_copy_matches_the_pixel_rule_across_bands() {
    let (w, h) = (171usize, 67usize);
    let mut c = Canvas::new(w as u32, h as u32);
    let pixels: Vec<u8> = (0..w * h).map(|i| (i * 7 % 251) as u8).collect();
    c.blit_gray(c.bounds(), &pixels, w);
    // The whole canvas, then rectangles with every block and band
    // remainder, down to a single pixel in the corner.
    let rects = [
        c.bounds(),
        Rect::new(5, 3, 160, 60),
        Rect::new(0, 0, 64, 4),
        Rect::new(1, 2, 65, 9),
        Rect::new(17, 7, 129, 23),
        Rect::new(3, 0, 15, 67),
        Rect::new(100, 40, 7, 3),
        Rect::new(170, 66, 1, 1),
    ];
    // One scratch for every rectangle, as the framebuffer writer keeps it.
    let mut scratch = RotateScratch::default();
    for o in Orientation::ALL {
        let stride = o.screen_size(w as u32, h as u32).0 as usize;
        for invert in [false, true] {
            let flip = if invert { 0xff } else { 0 };
            for rect in rects {
                let mut out = vec![9u8; h * w];
                let changed = c.copy_gray_oriented(rect, o, &mut out, stride, &mut scratch, invert);
                assert_eq!(changed, panel_rect(o, w, h, rect), "{o:?} {rect:?}");
                for y in 0..h {
                    for x in 0..w {
                        let inside = rect.contains(crate::geom::Point::new(x as i32, y as i32));
                        let want = if inside { pixels[y * w + x] ^ flip } else { 9 };
                        let at = panel_index(o, w, h, stride, x, y);
                        assert_eq!(out[at], want, "{o:?} invert={invert} {rect:?}: canvas ({x}, {y})");
                    }
                }
            }
        }
    }
}

#[test]
fn transpose4_swaps_rows_and_columns() {
    let rows: [u32; 4] = std::array::from_fn(|i| u32::from_le_bytes(std::array::from_fn(|j| (i * 4 + j) as u8)));
    for (j, column) in transpose4(rows).iter().enumerate() {
        assert_eq!(column.to_le_bytes(), std::array::from_fn::<u8, 4, _>(|i| (i * 4 + j) as u8));
    }
}

#[test]
fn blit_gray_round_trips() {
    let mut c = Canvas::new(4, 3);
    let src = [10u8, 20, 30, 40, 50, 60];
    c.blit_gray(Rect::new(1, 1, 3, 2), &src, 3);
    let mut out = vec![0u8; 12];
    c.copy_gray(c.bounds(), &mut out, 4, false);
    assert_eq!(out, [255, 255, 255, 255, 255, 10, 20, 30, 255, 40, 50, 60]);
    // Partly off the top-left corner: the picture is cut, not shifted.
    c.blit_gray(Rect::new(-1, -1, 3, 2), &src, 3);
    c.copy_gray(c.bounds(), &mut out, 4, false);
    assert_eq!(out, [50, 60, 255, 255, 255, 10, 20, 30, 255, 40, 50, 60]);
}

#[test]
fn circles_are_drawn_where_asked() {
    let mut c = Canvas::new(40, 40);
    c.fill_circle(20.0, 20.0, 10.0, 0);
    let mut out = vec![0u8; 1600];
    c.copy_gray(c.bounds(), &mut out, 40, false);
    assert_eq!(out[20 * 40 + 20], 0);
    assert_eq!(out[20 * 40 + 35], 255);
    c.fill(255);
    c.stroke_circle(20.0, 20.0, 10.0, 2.0, 0);
    c.copy_gray(c.bounds(), &mut out, 40, false);
    assert_eq!(out[20 * 40 + 20], 255, "a stroked circle is hollow");
    assert!(out[20 * 40 + 29] < 128, "the ring is just inside the radius");
}

#[test]
fn blend_mask_is_clipped() {
    let mut c = Canvas::new(4, 4);
    let mask = [255u8; 9];
    c.blend_mask(-1, -1, 3, 3, &mask, 0, Rect::new(0, 0, 1, 4));
    let mut out = vec![0u8; 16];
    c.copy_gray(Rect::new(0, 0, 4, 4), &mut out, 4, false);
    assert_eq!(&out[0..4], &[0, 255, 255, 255]);
    assert_eq!(&out[4..8], &[0, 255, 255, 255]);
    assert_eq!(&out[8..12], &[255, 255, 255, 255]);
}

#[test]
fn colour_glyphs_blend_their_alpha_like_a_mask() {
    // A 5x3 RGBA glyph whose colour channels differ from its alpha, placed
    // partly off a clipped canvas.
    let rgba: Vec<u8> = (0..15u8).flat_map(|i| [200, 10, 90, i * 17]).collect();
    let alpha: Vec<u8> = rgba.as_chunks::<4>().0.iter().map(|px| px[3]).collect();
    for mode in [ColorMode::Gray8, ColorMode::Color32] {
        let (mut from_rgba, mut from_mask) = (Canvas::with_mode(6, 4, mode), Canvas::with_mode(6, 4, mode));
        let clip = Rect::new(0, 0, 5, 4);
        from_rgba.blend_rgba_alpha(-1, 1, 5, 3, &rgba, 40, clip);
        from_mask.blend_mask(-1, 1, 5, 3, &alpha, 40, clip);
        assert!(from_rgba.raw() == from_mask.raw(), "{mode:?}");
        assert!(from_rgba.raw() != Canvas::with_mode(6, 4, mode).raw(), "{mode:?}: something was drawn");
    }
}

#[test]
fn color_values_and_luma() {
    assert_eq!(Color::gray(77), Color::rgb(77, 77, 77));
    assert_eq!(Color::gray(200).to_luma(), 200);
    assert_eq!(Color::rgb(255, 0, 0).to_luma(), 76);
    // Every colour's fill is about as light as the gray highlight (dark
    // ones about as dark), so text under it reads the same on either
    // screen.
    for tint in [YELLOW, ORANGE, BLUE, PINK, GREEN] {
        let light = tint.fill.to_luma() as i32;
        assert!((light - HIGHLIGHT_GRAY as i32).abs() <= 12, "{tint:?}: {light}");
        let dark = tint.fill_dark.to_luma() as i32;
        assert!((dark - (HIGHLIGHT_GRAY_DARK ^ 0xff) as i32).abs() <= 24, "{tint:?}: {dark}");
    }
}

fn rgba_at(c: &Canvas, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * c.width() + x) * 4) as usize;
    c.raw()[i..i + 4].try_into().unwrap()
}

/// Draws the same scene on both canvases: gray drawing on a color
/// canvas must be the gray canvas's pixels, `[g, g, g, 255]`.
#[test]
fn gray_drawing_on_a_color_canvas_matches_the_gray_canvas() {
    let (w, h) = (371u32, 289u32);
    let page: Vec<u8> = (0..w * h).map(|i| (i * 7 % 253) as u8).collect();
    let mut gray = Canvas::new(w, h);
    let mut color = Canvas::with_mode(w, h, ColorMode::Color32);
    assert_eq!(
        (color.mode(), color.bytes_per_pixel(), color.raw().len()),
        (ColorMode::Color32, 4, (w * h * 4) as usize)
    );
    let mask: Vec<u8> = (0..40 * 30).map(|i| (i * 13 % 256) as u8).collect();
    let cover: Vec<u8> = (0..50 * 60).map(|i| (i % 256) as u8).collect();
    for c in [&mut gray, &mut color] {
        c.set_gray(&page);
        c.fill_rect(Rect::new(-5, 10, 100, 20), 51);
        c.fade_rect(Rect::new(30, 0, 60, 60));
        c.invert_rect(Rect::new(200, 200, 80, 80));
        c.highlight_rect(Rect::new(0, 100, 371, 10), YELLOW);
        c.fill_rounded_rect(Rect::new(5, 3, 360, 280), 17.3, 119);
        c.stroke_rounded_rect(Rect::new(25, 40, 257, 365), 18.0, 4.0, 0);
        c.stroke_rounded_rect(Rect::new(20, 30, 210, 315), 0.0, 3.0, 17);
        c.stroke_rounded_rect(Rect::new(5, 3, 360, 280), 35.0, 1.0, 0);
        c.stroke_dashed_rounded_rect(Rect::new(10, 10, 100, 40), 6.0, 4.0, 8.0, 0x55);
        c.fill_circle(187.25, 137.75, 103.6, 34);
        c.stroke_circle(-1.5, 280.5, 28.75, 3.5, 200);
        c.fill_polygon(&[(10.0, 250.0), (60.5, 200.25), (90.0, 280.0)], 85);
        c.blend_mask(300, 250, 40, 30, &mask, 0, Rect::new(0, 0, 360, 270));
        c.blit_gray(Rect::new(320, 10, 50, 60), &cover, 50);
    }
    // The highlight is the one place colors differ; compare it apart.
    let mut expected = Vec::new();
    for (i, &g) in gray.gray_data().iter().enumerate() {
        let in_highlight = (100..110).contains(&(i as u32 / w));
        expected.extend(if in_highlight { [0, 0, 0, 0] } else { [g, g, g, 255] });
    }
    let got: Vec<u8> = color
        .raw()
        .chunks(4)
        .enumerate()
        .flat_map(|(i, p)| if (100..110).contains(&(i as u32 / w)) { [0, 0, 0, 0] } else { p.try_into().unwrap() })
        .collect();
    let mismatches: Vec<_> =
        got.chunks(4).zip(expected.chunks(4)).enumerate().filter(|(_, (a, b))| a != b).take(5).collect();
    assert!(mismatches.is_empty(), "{mismatches:?}");
    // copy_gray of a color canvas is what a gray screen shows.
    let mut out = vec![0u8; (w * h) as usize];
    color.copy_gray(color.bounds(), &mut out, w as usize, false);
    assert_eq!(&out[..100 * w as usize], &gray.gray_data()[..100 * w as usize]);
}

#[test]
fn color_shapes_use_the_full_canvas_without_a_scratch_band() {
    let mut c = Canvas::with_mode(1272, 1696, ColorMode::Color32);
    c.fill_rounded_rect(c.bounds(), 12.0, 51);
    c.stroke_rounded_rect(c.bounds(), 12.0, 3.0, 0);
    assert_eq!(c.shape_rgba.capacity(), 0);
    assert_eq!(rgba_at(&c, 600, 800), [51, 51, 51, 255]);
    assert_eq!(rgba_at(&c, 1, 800), [0, 0, 0, 255]);
}

#[test]
fn color_highlights_tint_paper_keep_ink_and_are_idempotent() {
    let mut c = Canvas::with_mode(20, 20, ColorMode::Color32);
    c.fill_rect(Rect::new(4, 4, 5, 5), 0);
    c.fill_rect_color(Rect::new(10, 0, 2, 2), Color::rgb(40, 90, 230));
    c.highlight_rect(Rect::new(0, 0, 12, 12), YELLOW);
    let first = c.raw().to_vec();
    c.highlight_rect(Rect::new(0, 0, 12, 12), YELLOW);
    assert_eq!(c.raw(), first);
    assert_eq!(rgba_at(&c, 0, 0), [YELLOW.fill.r, YELLOW.fill.g, YELLOW.fill.b, 255], "paper turns yellow");
    assert_eq!(rgba_at(&c, 4, 4), [0, 0, 0, 255], "ink stays black");
    assert_eq!(rgba_at(&c, 10, 0), [40, 90, YELLOW.fill.b, 255], "colors darken toward yellow");
    assert_eq!(rgba_at(&c, 19, 19), [255, 255, 255, 255], "outside is untouched");
}

#[test]
fn rgba_images_go_in_and_out_of_both_canvases() {
    // 3×2 image: red, green, blue / white, gray, black, alpha 0 to show it's ignored.
    let img = [255, 0, 0, 0, 0, 255, 0, 9, 0, 0, 255, 255, 255, 255, 255, 255, 128, 128, 128, 0, 0, 0, 0, 255];
    let mut color = Canvas::with_mode(4, 3, ColorMode::Color32);
    color.blit_rgba(Rect::new(1, 1, 3, 2), &img, 3);
    assert_eq!(rgba_at(&color, 1, 1), [255, 0, 0, 255]);
    assert_eq!(rgba_at(&color, 3, 1), [0, 0, 255, 255]);
    assert_eq!(rgba_at(&color, 2, 2), [128, 128, 128, 255]);
    assert_eq!(rgba_at(&color, 0, 0), [255; 4]);
    let mut gray = Canvas::new(4, 3);
    gray.blit_rgba(Rect::new(1, 1, 3, 2), &img, 3);
    assert_eq!(&gray.gray_data()[5..8], &[luma(255, 0, 0), luma(0, 255, 0), luma(0, 0, 255)]);
    assert_eq!(&gray.gray_data()[9..12], &[255, 128, 0]);

    // copy_rgba keeps padding, and a gray canvas comes out as gray RGBA.
    let mut out = vec![7u8; 5 * 3 * 4];
    color.copy_rgba(Rect::new(1, 1, 3, 1), &mut out, 5, false);
    assert_eq!(
        &out[(5 + 1) * 4..(5 + 4) * 4],
        &img[..12].iter().enumerate().map(|(i, &v)| if i % 4 == 3 { 255 } else { v }).collect::<Vec<_>>()[..]
    );
    assert!(out[..(5 + 1) * 4].iter().all(|&v| v == 7) && out[(5 + 4) * 4..].iter().all(|&v| v == 7));
    let mut out = vec![0u8; 4 * 3 * 4];
    gray.copy_rgba(gray.bounds(), &mut out, 4, false);
    assert_eq!(&out[5 * 4..6 * 4], &[luma(255, 0, 0), luma(255, 0, 0), luma(255, 0, 0), 255]);

    // A whole page, both ways.
    let page: Vec<u8> = (0..4 * 3).flat_map(|i| [i as u8 * 20, 255 - i as u8, 3, 0]).collect();
    color.set_rgba(&page);
    assert_eq!(rgba_at(&color, 1, 2), [9 * 20, 255 - 9, 3, 255]);
    let mut out = vec![0u8; page.len()];
    color.copy_rgba(color.bounds(), &mut out, 4, false);
    assert_eq!(out, page.iter().enumerate().map(|(i, &v)| if i % 4 == 3 { 255 } else { v }).collect::<Vec<_>>());
    gray.set_rgba(&page);
    assert_eq!(gray.gray_data()[9], luma(180, 246, 3));
    color.set_gray(&[9; 12]);
    assert_eq!(rgba_at(&color, 3, 2), [9, 9, 9, 255]);
}

#[test]
fn color_rotation_matches_the_gray_rule() {
    let (w, h) = (37usize, 23usize);
    let mut c = Canvas::with_mode(w as u32, h as u32, ColorMode::Color32);
    let page: Vec<u8> = (0..w * h).flat_map(|i| [(i * 7) as u8, (i * 3) as u8, (i * 11) as u8, 255]).collect();
    c.set_rgba(&page);
    for o in Orientation::ALL {
        let stride = o.screen_size(w as u32, h as u32).0 as usize;
        for rect in [c.bounds(), Rect::new(3, 2, 20, 9), Rect::new(36, 22, 4, 4)] {
            for invert in [false, true] {
                let flip = if invert { 0xff } else { 0 };
                let mut out = vec![9u8; w * h * 4];
                let changed =
                    c.copy_rgba_oriented(rect, o, &mut out, stride, &mut RotateScratch::default(), invert, false);
                let mut gray = vec![9u8; w * h];
                let scratch = &mut RotateScratch::default();
                assert_eq!(c.copy_gray_oriented(rect, o, &mut gray, stride, scratch, invert), changed, "{o:?}");
                for y in 0..h {
                    for x in 0..w {
                        let inside = rect.contains(crate::geom::Point::new(x as i32, y as i32));
                        let at = panel_index(o, w, h, stride, x, y);
                        let src = &page[(y * w + x) * 4..(y * w + x) * 4 + 4];
                        let want = if inside { [src[0] ^ flip, src[1] ^ flip, src[2] ^ flip, 255] } else { [9; 4] };
                        assert_eq!(out[at * 4..at * 4 + 4], want, "{o:?} {rect:?}: ({x}, {y})");
                        assert_eq!(gray[at], if inside { luma(src[0], src[1], src[2]) ^ flip } else { 9 });
                    }
                }
            }
        }
    }
    // A gray canvas turns into an RGBA panel as gray pixels.
    let mut g = Canvas::new(3, 2);
    g.blit_gray(g.bounds(), &[1, 2, 3, 4, 5, 6], 3);
    let mut out = vec![0u8; 6 * 4];
    g.copy_rgba_oriented(g.bounds(), Orientation::Landscape, &mut out, 2, &mut RotateScratch::default(), false, false);
    assert_eq!(out.chunks(4).map(|p| p[0]).collect::<Vec<_>>(), [3, 6, 2, 5, 1, 4]);
    assert!(out.chunks(4).all(|p| p[0] == p[1] && p[1] == p[2] && p[3] == 255));
}

#[test]
fn copy_raw_copies_the_stored_bytes() {
    let mut c = Canvas::with_mode(4, 2, ColorMode::Color32);
    c.fill_rect_color(Rect::new(1, 0, 2, 1), Color::rgb(1, 2, 3));
    let mut out = vec![0u8; 4 * 2 * 4];
    c.copy_raw(Rect::new(2, 0, 5, 5), &mut out);
    assert_eq!(&out[8..16], &[1, 2, 3, 255, 255, 255, 255, 255]);
    assert!(out[..8].iter().all(|&v| v == 0));
    // Whole rows (clipped to the canvas) go as one run.
    let mut out = vec![0u8; 4 * 2 * 4];
    c.copy_raw(Rect::new(-1, 1, 9, 3), &mut out);
    assert!(out[..16].iter().all(|&v| v == 0));
    assert!(out[16..].iter().all(|&v| v == 255));
}

#[test]
fn set_rgba_opaque_preserves_color_and_converts_gray() {
    let page: Vec<u8> =
        (0..4 * 3).flat_map(|i| [(i as u8).wrapping_mul(29), 255 - i as u8 * 7, i as u8 * 3, 255]).collect();
    let mut color = Canvas::with_mode(4, 3, ColorMode::Color32);
    color.set_rgba_opaque(&page);
    assert_eq!(color.raw(), page);
    let mut gray = Canvas::new(4, 3);
    gray.set_rgba_opaque(&page);
    let mut via_set_rgba = Canvas::new(4, 3);
    via_set_rgba.set_rgba(&page);
    assert_eq!(gray.gray_data(), via_set_rgba.gray_data());
}

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "opaque RGBA")]
fn set_rgba_opaque_debug_asserts_full_alpha() {
    let mut color = Canvas::with_mode(2, 1, ColorMode::Color32);
    color.set_rgba_opaque(&[10, 20, 30, 255, 40, 50, 60, 128]);
}

#[test]
fn oriented_rgba_copy_matches_pixel_rule_across_bands_for_gray_and_rgba() {
    // Odd dimensions, ragged/unaligned rects covering every 4×4 and band
    // remainder, clipped rects, and a padded destination stride.
    for &(w, h, pad) in &[(171usize, 67usize, 0usize), (171, 67, 7), (17, 5, 3), (3, 5, 0), (1, 1, 2)] {
        let rgba_pixels: Vec<u8> = (0..w * h)
            .flat_map(|i| [((i * 7) % 251) as u8, ((i * 13 + 3) % 251) as u8, ((i * 29 + 5) % 251) as u8, 255])
            .collect();
        let gray_pixels: Vec<u8> = (0..w * h).map(|i| ((i * 11 + 1) % 251) as u8).collect();
        let mut color = Canvas::with_mode(w as u32, h as u32, ColorMode::Color32);
        color.set_rgba_opaque(&rgba_pixels);
        let mut gray = Canvas::new(w as u32, h as u32);
        gray.set_gray(&gray_pixels);

        let rects = [
            color.bounds(),
            Rect::new(0, 0, 16, 4),
            Rect::new(1, 2, 17, 9),
            Rect::new(5, 3, 160, 60),
            Rect::new(17, 7, 129, 23),
            Rect::new(3, 0, 15, h as i32),
            Rect::new(100, 40, 7, 3),
            Rect::new(w as i32 - 1, h as i32 - 1, 1, 1),
            Rect::new(-3, -2, 25, 11),
            Rect::new(w as i32 - 5, h as i32 - 3, 20, 20),
            Rect::new(w as i32 + 5, 0, 10, 10),
        ];
        let mut scratch = RotateScratch::default();
        for o in Orientation::ALL {
            let (pw, ph) = o.screen_size(w as u32, h as u32);
            let (pw, ph) = (pw as usize, ph as usize);
            let stride = pw + pad;
            for (invert, swap_rb) in [(false, false), (true, false), (false, true), (true, true)] {
                let flip = if invert { 0xff } else { 0 };
                for rect in rects {
                    let what = format!("({w}x{h}, pad={pad}) {o:?} invert={invert} swap_rb={swap_rb} {rect:?}");
                    let expected_changed = panel_rect(o, w, h, rect);
                    let mut out_rgba = vec![9u8; ph * stride * 4];
                    let changed =
                        color.copy_rgba_oriented(rect, o, &mut out_rgba, stride, &mut scratch, invert, swap_rb);
                    assert_eq!(changed, expected_changed, "{what}");
                    let mut out_gray = vec![9u8; ph * stride * 4];
                    let changed =
                        gray.copy_rgba_oriented(rect, o, &mut out_gray, stride, &mut scratch, invert, swap_rb);
                    assert_eq!(changed, expected_changed, "{what}");

                    let mut want_rgba = vec![9u8; ph * stride * 4];
                    let mut want_gray = vec![9u8; ph * stride * 4];
                    for y in 0..h {
                        for x in 0..w {
                            if !rect.contains(crate::geom::Point::new(x as i32, y as i32)) {
                                continue;
                            }
                            let at = panel_index(o, w, h, stride, x, y) * 4;
                            let s = &rgba_pixels[(y * w + x) * 4..];
                            let (r, b) = if swap_rb { (s[2], s[0]) } else { (s[0], s[2]) };
                            want_rgba[at..at + 4].copy_from_slice(&[r ^ flip, s[1] ^ flip, b ^ flip, 255]);
                            let g = gray_pixels[y * w + x] ^ flip;
                            want_gray[at..at + 4].copy_from_slice(&[g, g, g, 255]);
                        }
                    }
                    assert!(out_rgba == want_rgba, "rgba {what}");
                    assert!(out_gray == want_gray, "gray {what}");
                }
            }
        }
    }
}

#[test]
fn copy_gray_and_rgba_invert_exact_channels_and_keep_alpha_opaque() {
    let (w, h) = (19usize, 5usize); // exercises 16-byte chunks + tail remainder
    let gray_px: Vec<u8> = (0..w * h).map(|i| (i * 13 % 256) as u8).collect();
    let rgba_px: Vec<u8> =
        (0..w * h).flat_map(|i| [(i * 7 % 256) as u8, (i * 17 % 256) as u8, (i * 29 % 256) as u8, 255]).collect();
    let mut gray = Canvas::new(w as u32, h as u32);
    gray.set_gray(&gray_px);
    gray.set_dark(true);
    let mut color = Canvas::with_mode(w as u32, h as u32, ColorMode::Color32);
    color.set_rgba_opaque(&rgba_px);
    color.set_dark(true);

    // Full-bounds fast paths (stride == width).
    let mut g_full = vec![0u8; w * h];
    gray.copy_gray(gray.bounds(), &mut g_full, w, true);
    assert_eq!(g_full, gray_px.iter().map(|&v| v ^ 0xff).collect::<Vec<_>>());

    let mut c_full = vec![0u8; w * h * 4];
    color.copy_rgba(color.bounds(), &mut c_full, w, true);
    for (got, src) in c_full.as_chunks::<4>().0.iter().zip(rgba_px.as_chunks::<4>().0) {
        assert_eq!(*got, [src[0] ^ 0xff, src[1] ^ 0xff, src[2] ^ 0xff, 0xff]);
    }

    // Partial rect with padded stride, both canvas modes into both targets.
    let stride = w + 3;
    let rect = Rect::new(2, 1, 17, 3);
    let mut g_part = vec![0x77u8; stride * h];
    gray.copy_gray(rect, &mut g_part, stride, true);
    let mut c_to_g = vec![0x77u8; stride * h];
    color.copy_gray(rect, &mut c_to_g, stride, true);
    let mut g_to_c = vec![0x77u8; stride * h * 4];
    gray.copy_rgba(rect, &mut g_to_c, stride, true);
    let mut c_part = vec![0x77u8; stride * h * 4];
    color.copy_rgba(rect, &mut c_part, stride, true);

    for y in 0..h {
        for x in 0..stride {
            let inside = x < w && rect.contains(crate::geom::Point::new(x as i32, y as i32));
            let dst = y * stride + x;
            if inside {
                let g = gray_px[y * w + x] ^ 0xff;
                let src = &rgba_px[(y * w + x) * 4..(y * w + x) * 4 + 4];
                assert_eq!(g_part[dst], g);
                assert_eq!(c_to_g[dst], luma(src[0], src[1], src[2]) ^ 0xff);
                assert_eq!(&g_to_c[dst * 4..dst * 4 + 4], &[g, g, g, 0xff]);
                assert_eq!(&c_part[dst * 4..dst * 4 + 4], &[src[0] ^ 0xff, src[1] ^ 0xff, src[2] ^ 0xff, 0xff]);
            } else {
                assert_eq!(g_part[dst], 0x77);
                assert_eq!(c_to_g[dst], 0x77);
                assert_eq!(&g_to_c[dst * 4..dst * 4 + 4], &[0x77; 4]);
                assert_eq!(&c_part[dst * 4..dst * 4 + 4], &[0x77; 4]);
            }
        }
    }

    // copy_raw never flips even when canvas.is_dark() is true.
    let mut raw = vec![0u8; w * h * 4];
    color.copy_raw(color.bounds(), &mut raw);
    assert_eq!(raw, rgba_px);
}

#[test]
#[ignore = "timing benchmark comparing naive vs tiled Color32 1272x1696 rotation"]
fn bench_copy_rgba_rotated_color32_1272x1696() {
    // Landscape Color32 canvas (1696 × 1272) rotating onto a 1272 × 1696 portrait panel.
    let (w, h) = (1696usize, 1272usize);
    let page: Vec<u8> = (0..w * h).flat_map(|i| [(i as u8), (i >> 4) as u8, (i >> 8) as u8, 255]).collect();
    let mut c = Canvas::with_mode(w as u32, h as u32, ColorMode::Color32);
    c.set_rgba_opaque(&page);
    let mut dst_old = vec![0u8; w * h * 4];
    let mut dst_new = vec![0u8; w * h * 4];

    let naive = |src: &[u8], dst: &mut [u8]| {
        for x in 0..w {
            let row = (w - 1 - x) * h;
            for y in 0..h {
                let s = (y * w + x) * 4;
                let d = (row + y) * 4;
                dst[d..d + 4].copy_from_slice(&src[s..s + 4]);
            }
        }
    };

    const ITERS: usize = 20;
    naive(c.raw(), &mut dst_old);
    let mut scratch = RotateScratch::default();
    c.copy_rgba_oriented(c.bounds(), Orientation::Landscape, &mut dst_new, h, &mut scratch, false, false);
    assert_eq!(dst_old, dst_new, "tiled rotation must match naive pixel-for-pixel");

    let t0 = std::time::Instant::now();
    for _ in 0..ITERS {
        naive(std::hint::black_box(c.raw()), std::hint::black_box(&mut dst_old));
    }
    let old_ms = t0.elapsed().as_secs_f64() * 1000.0 / ITERS as f64;

    let t1 = std::time::Instant::now();
    for _ in 0..ITERS {
        let dst = std::hint::black_box(&mut dst_new);
        std::hint::black_box(c.copy_rgba_oriented(
            c.bounds(),
            Orientation::Landscape,
            dst,
            h,
            &mut scratch,
            false,
            false,
        ));
    }
    let new_ms = t1.elapsed().as_secs_f64() * 1000.0 / ITERS as f64;

    println!(
        "Color32 1696x1272 rotation ({ITERS} iters): naive={old_ms:.2} ms, tiled={new_ms:.2} ms, speedup={:.2}x",
        old_ms / new_ms
    );
}
