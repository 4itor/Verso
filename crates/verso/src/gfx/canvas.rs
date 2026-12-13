//! An opaque drawing surface, shared by every backend.
//!
//! A canvas is either 8-bit gray (`ColorMode::Gray8`, every monochrome
//! Kindle) or 32-bit RGBA (`ColorMode::Color32`, color panels), chosen once
//! when it is made. Each call branches on the mode once, never per pixel, so
//! the gray canvas keeps its 1 byte per pixel and its loops.
//!
//! Saved highlights are drawn here when the book thread hasn't prepared a
//! gray patch for them: `highlight_rect` darkens a fill with the mark's
//! `Tint` (the one highlight gray on a gray canvas), and `mark_line` draws an
//! underline or strikethrough in ink, or in the tint's line shade in colour.
//! Both take the smaller of each channel, so overlaps don't depend on order
//! and drawing twice changes nothing.

use tiny_skia::{FillRule, Paint, Path, PathBuilder, PixmapMut, Stroke, Transform};

use super::dither::{dither_row, dither_row_from};
use crate::geom::Rect;
use crate::platform::Orientation;

// Straight parts of rounded rectangles use short reusable RGBA bands.
// Curved caps stay intact to preserve the rasterizer's edge coverage.
const SHAPE_ROWS: usize = 64;

/// How a canvas stores its pixels, chosen once at startup from the device.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ColorMode {
    /// One gray byte per pixel.
    #[default]
    Gray8,
    /// Four bytes per pixel, R, G, B and an alpha that is always 255.
    Color32,
}

/// A color to draw with. UI chrome stays gray; color is for book content,
/// covers and highlights.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Color {
    pub const fn gray(v: u8) -> Self {
        Self { r: v, g: v, b: v }
    }
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }
    /// What a gray screen shows for this color.
    pub fn to_luma(self) -> u8 {
        luma(self.r, self.g, self.b)
    }
    fn rgba(self) -> [u8; 4] {
        [self.r, self.g, self.b, 255]
    }
}

/// The gray screen's highlight.
const HIGHLIGHT_GRAY: u8 = 210;
/// Dark-mode highlight gray on the panel (`0x55`); stored pre-flipped on the
/// light canvas so the panel flip restores `0x55` under white ink.
const HIGHLIGHT_GRAY_DARK: u8 = 0x55 ^ 0xff;

/// Highlight gray stored on the light canvas for `dark` polarity.
pub const fn highlight_gray(dark: bool) -> u8 {
    if dark { HIGHLIGHT_GRAY_DARK } else { HIGHLIGHT_GRAY }
}

/// A saved mark's colour on a colour screen. Fills are about as light as the
/// gray screen's 210 (dark ones about as dark as its `0x55`), so text under
/// them stays as legible; lines use a deeper shade of the same hue that reads
/// at Kaleido's half-resolution colour. Everything is applied as "darken"
/// (the smaller of each channel), like the gray screen's `min`: dark ink stays
/// dark, overlapping colours don't depend on drawing order, and drawing a
/// mark twice changes nothing. Gray screens ignore the tint: fills are the
/// highlight gray and lines are ink.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tint {
    fill: Color,
    line: Color,
    /// Panel colours in dark mode; `tint` stores them pre-flipped.
    fill_dark: Color,
    line_dark: Color,
}
impl Tint {
    /// The fill and line stored on the light canvas for `dark` polarity.
    pub const fn shades(self, dark: bool) -> (Color, Color) {
        if dark { (flipped(self.fill_dark), flipped(self.line_dark)) } else { (self.fill, self.line) }
    }
}
const fn flipped(c: Color) -> Color {
    Color::rgb(c.r ^ 0xff, c.g ^ 0xff, c.b ^ 0xff)
}
pub const YELLOW: Tint = Tint {
    fill: Color::rgb(255, 222, 110),
    line: Color::rgb(200, 150, 0),
    fill_dark: Color::rgb(145, 112, 0),
    line_dark: Color::rgb(240, 200, 40),
};
pub const ORANGE: Tint = Tint {
    fill: Color::rgb(255, 182, 135),
    line: Color::rgb(230, 110, 0),
    fill_dark: Color::rgb(160, 85, 20),
    line_dark: Color::rgb(255, 150, 50),
};
pub const BLUE: Tint = Tint {
    fill: Color::rgb(170, 210, 255),
    line: Color::rgb(30, 100, 220),
    fill_dark: Color::rgb(50, 100, 165),
    line_dark: Color::rgb(110, 170, 255),
};
pub const PINK: Tint = Tint {
    fill: Color::rgb(255, 180, 210),
    line: Color::rgb(210, 50, 130),
    fill_dark: Color::rgb(150, 70, 110),
    line_dark: Color::rgb(255, 120, 190),
};
pub const GREEN: Tint = Tint {
    fill: Color::rgb(175, 225, 150),
    line: Color::rgb(40, 150, 60),
    fill_dark: Color::rgb(70, 120, 55),
    line_dark: Color::rgb(120, 210, 110),
};

enum Pixels {
    Gray(Vec<u8>),
    Rgba(Vec<u8>),
}

pub struct Canvas {
    width: u32,
    height: u32,
    pixels: Pixels,
    /// When set, copying the canvas to the panel flips every channel (keeping
    /// RGBA alpha at `0xff`). Drawing, diffing and cached pages stay light.
    dark: bool,
    /// Gray canvases only: shape-sized RGBA bands for tiny-skia.
    shape_rgba: Vec<u8>,
}

impl Canvas {
    /// A white gray canvas.
    #[cfg(test)]
    pub fn new(width: u32, height: u32) -> Self {
        Self::with_mode(width, height, ColorMode::Gray8)
    }

    /// A white canvas storing its pixels as `mode` says.
    pub fn with_mode(width: u32, height: u32, mode: ColorMode) -> Self {
        assert!(width > 0 && height > 0, "canvas size must be non-zero");
        let len = (width as usize).checked_mul(height as usize).expect("canvas size overflow");
        let pixels = match mode {
            ColorMode::Gray8 => Pixels::Gray(vec![255; len]),
            ColorMode::Color32 => Pixels::Rgba(vec![255; len.checked_mul(4).expect("canvas size overflow")]),
        };
        Self { width, height, pixels, dark: false, shape_rgba: Vec::new() }
    }

    pub fn is_dark(&self) -> bool {
        self.dark
    }

    pub fn set_dark(&mut self, dark: bool) {
        self.dark = dark;
    }

    pub fn width(&self) -> u32 {
        self.width
    }
    pub fn height(&self) -> u32 {
        self.height
    }

    pub fn mode(&self) -> ColorMode {
        match self.pixels {
            Pixels::Gray(_) => ColorMode::Gray8,
            Pixels::Rgba(_) => ColorMode::Color32,
        }
    }

    pub fn bytes_per_pixel(&self) -> usize {
        match self.pixels {
            Pixels::Gray(_) => 1,
            Pixels::Rgba(_) => 4,
        }
    }

    pub fn bounds(&self) -> Rect {
        Rect::new(0, 0, self.width as i32, self.height as i32)
    }

    /// The pixels as stored: gray bytes, or RGBA.
    pub fn raw(&self) -> &[u8] {
        match &self.pixels {
            Pixels::Gray(p) | Pixels::Rgba(p) => p,
        }
    }

    /// Runs `gray` on each row of `r` (inside the canvas) of a gray canvas,
    /// or `rgba` on each row of pixels of a color one, with the row's index
    /// in `r`. One format check for the whole area keeps it out of the row
    /// loops.
    #[inline(always)]
    fn rows_mut(
        &mut self,
        r: Rect,
        mut gray: impl FnMut(usize, &mut [u8]),
        mut rgba: impl FnMut(usize, &mut [[u8; 4]]),
    ) {
        let (w, x0, x1) = (self.width as usize, r.x as usize, r.right() as usize);
        let (y0, h) = (r.y as usize, r.h as usize);
        match &mut self.pixels {
            Pixels::Gray(p) => {
                for (i, row) in p.chunks_exact_mut(w).skip(y0).take(h).enumerate() {
                    gray(i, &mut row[x0..x1]);
                }
            }
            Pixels::Rgba(p) => {
                for (i, row) in p.as_chunks_mut::<4>().0.chunks_exact_mut(w).skip(y0).take(h).enumerate() {
                    rgba(i, &mut row[x0..x1]);
                }
            }
        }
    }

    /// `rows_mut` for copying rows out into `dst`, which both closures get.
    #[inline(always)]
    fn rows_into(
        &self,
        r: Rect,
        dst: &mut [u8],
        mut gray: impl FnMut(&mut [u8], usize, &[u8]),
        mut rgba: impl FnMut(&mut [u8], usize, &[[u8; 4]]),
    ) {
        let (w, x0, x1) = (self.width as usize, r.x as usize, r.right() as usize);
        let (y0, h) = (r.y as usize, r.h as usize);
        match &self.pixels {
            Pixels::Gray(p) => {
                for (i, row) in p.chunks_exact(w).skip(y0).take(h).enumerate() {
                    gray(dst, i, &row[x0..x1]);
                }
            }
            Pixels::Rgba(p) => {
                for (i, row) in p.as_chunks::<4>().0.chunks_exact(w).skip(y0).take(h).enumerate() {
                    rgba(dst, i, &row[x0..x1]);
                }
            }
        }
    }

    pub fn fill(&mut self, gray: u8) {
        match &mut self.pixels {
            Pixels::Gray(p) => p.fill(gray),
            Pixels::Rgba(p) => p.as_chunks_mut::<4>().0.fill([gray, gray, gray, 255]),
        }
    }

    /// Replaces the whole canvas with a cached grayscale page.
    pub fn set_gray(&mut self, pixels: &[u8]) {
        match &mut self.pixels {
            Pixels::Gray(p) => p.copy_from_slice(pixels),
            Pixels::Rgba(p) => {
                assert_eq!(pixels.len() * 4, p.len(), "page size");
                for (px, &g) in p.as_chunks_mut::<4>().0.iter_mut().zip(pixels) {
                    *px = [g, g, g, 255];
                }
            }
        }
    }

    /// Replaces the whole canvas with an RGBA image (alpha ignored: pages
    /// are opaque). A gray canvas keeps each pixel's brightness.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn set_rgba(&mut self, pixels: &[u8]) {
        match &mut self.pixels {
            Pixels::Gray(p) => {
                assert_eq!(p.len() * 4, pixels.len(), "page size");
                rgba_to_luma(p, pixels.as_chunks::<4>().0);
            }
            Pixels::Rgba(p) => {
                p.copy_from_slice(pixels);
                for px in p.as_chunks_mut::<4>().0 {
                    px[3] = 255;
                }
            }
        }
    }

    /// Replaces the whole canvas with an already-opaque RGBA image (every alpha
    /// byte is `255`, as written by `crengine`'s `verso_cre_draw_rgba`),
    /// avoiding a second full-buffer alpha pass on `Color32` canvases.
    pub fn set_rgba_opaque(&mut self, pixels: &[u8]) {
        match &mut self.pixels {
            Pixels::Gray(p) => {
                assert_eq!(p.len() * 4, pixels.len(), "page size");
                rgba_to_luma(p, pixels.as_chunks::<4>().0);
            }
            Pixels::Rgba(p) => {
                debug_assert!(
                    pixels.as_chunks::<4>().0.iter().all(|px| px[3] == 255),
                    "set_rgba_opaque requires opaque RGBA pixels (alpha == 255)"
                );
                p.copy_from_slice(pixels);
            }
        }
    }

    /// The gray pixels of a `Gray8` canvas.
    #[cfg(test)]
    pub fn gray_data(&self) -> &[u8] {
        match &self.pixels {
            Pixels::Gray(p) => p,
            Pixels::Rgba(_) => panic!("gray_data on a color canvas"),
        }
    }

    /// Blend a carried library card towards paper while preserving its details.
    pub fn fade_rect(&mut self, rect: Rect) {
        let Some(r) = rect.intersect(&self.bounds()) else { return };
        let fade = |v: u8| 153 + (v as u16 * 102 / 255) as u8;
        self.rows_mut(
            r,
            |_, row| row.iter_mut().for_each(|v| *v = fade(*v)),
            |_, row| row.iter_mut().for_each(|px| *px = [fade(px[0]), fade(px[1]), fade(px[2]), 255]),
        );
    }

    /// A saved highlight's fill: light gray (or pre-flipped dark gray) on a
    /// gray canvas, the tint's fill on a color one.
    pub fn highlight_rect(&mut self, rect: Rect, tint: Tint) {
        let gray = highlight_gray(self.dark);
        self.darken(rect, gray, tint.shades(self.dark).0);
    }

    /// An underline or strikethrough: ink on a gray canvas (white on the
    /// panel in dark mode), the tint's line shade on a color one.
    pub fn mark_line(&mut self, rect: Rect, tint: Tint) {
        self.darken(rect, 0, tint.shades(self.dark).1);
    }

    /// Each pixel in `rect` becomes the smaller of itself and `gray` (or of
    /// each channel and `color`).
    fn darken(&mut self, rect: Rect, gray: u8, color: Color) {
        let Some(r) = rect.intersect(&self.bounds()) else { return };
        let [hr, hg, hb, _] = color.rgba();
        self.rows_mut(
            r,
            |_, row| row.iter_mut().for_each(|v| *v = (*v).min(gray)),
            |_, row| row.iter_mut().for_each(|px| *px = [px[0].min(hr), px[1].min(hg), px[2].min(hb), 255]),
        );
    }

    pub fn fill_rect(&mut self, rect: Rect, gray: u8) {
        self.fill_rect_color(rect, Color::gray(gray));
    }

    /// Fills `rect` with `color`; a gray canvas gets its brightness.
    pub fn fill_rect_color(&mut self, rect: Rect, color: Color) {
        let Some(r) = rect.intersect(&self.bounds()) else { return };
        let (gray, rgba) = (color.to_luma(), color.rgba());
        self.rows_mut(r, |_, row| row.fill(gray), |_, row| row.fill(rgba));
    }

    /// Selection is composed on the canvas after copying cached page pixels.
    pub fn invert_rect(&mut self, rect: Rect) {
        let Some(r) = rect.intersect(&self.bounds()) else { return };
        self.rows_mut(
            r,
            |_, row| row.iter_mut().for_each(|v| *v = 255 - *v),
            |_, row| row.iter_mut().for_each(|px| *px = [255 - px[0], 255 - px[1], 255 - px[2], 255]),
        );
    }

    /// Turns the pixels in `rect` that differ from `prev` (a frame laid out
    /// like this canvas) pure black or white, split at luma 128, and returns
    /// whether any still differ. For `RefreshMode::Fast` (`WFM_DU`): see
    /// `FrameDiff::binarize_fast`.
    pub fn binarize_changed(&mut self, rect: Rect, prev: &[u8]) -> bool {
        let Some(r) = rect.intersect(&self.bounds()) else { return false };
        // The pixel index in `prev` where row `i` of `r` starts.
        let width = self.width as usize;
        let start = |i: usize| (r.y as usize + i) * width + r.x as usize;
        let (mut gray_differs, mut rgba_differs) = (false, false);
        self.rows_mut(
            r,
            |i, row| {
                for (px, &o) in row.iter_mut().zip(&prev[start(i)..]) {
                    if *px != o {
                        *px = if *px < 128 { 0 } else { 255 };
                        gray_differs |= *px != o;
                    }
                }
            },
            |i, row| {
                for (px, o) in row.iter_mut().zip(&prev.as_chunks::<4>().0[start(i)..]) {
                    if px != o {
                        let v = if luma(px[0], px[1], px[2]) < 128 { 0 } else { 255 };
                        *px = [v, v, v, 255];
                        rgba_differs |= px != o;
                    }
                }
            },
        );
        gray_differs || rgba_differs
    }

    pub fn fill_rounded_rect(&mut self, rect: Rect, radius: f32, gray: u8) {
        if rect.w <= 0 || rect.h <= 0 {
            return;
        }
        let rad = radius.min(rect.w as f32 / 2.0).min(rect.h as f32 / 2.0).max(0.0);
        if rad == 0.0 {
            self.fill_rect(rect, gray);
            return;
        }
        let Some(path) = rounded_rect_path(rect, radius) else { return };
        // Integer-coordinate rounded fills have exact pixel-aligned straight
        // sides between the corners. Fill everything but the corner boxes
        // directly with `fill_rect` and only rasterize those through tiny-skia
        // (draw_path's 1 px outset plus a 2 px margin): a wide sheet's corner
        // bands shrink to two corners, and a pill splits into its two caps.
        let bounds = Rect::new(rect.x - 1, rect.y - 1, rect.w + 2, rect.h + 2);
        let Some(area) = bounds.intersect(&self.bounds()) else { return };
        let top_end = ((rect.y as f32 + rad + 3.0).ceil() as i32).clamp(area.y, area.bottom());
        let bottom_start = ((rect.bottom() as f32 - rad - 3.0).floor() as i32).clamp(area.y, area.bottom());
        let left_end = ((rect.x as f32 + rad + 3.0).ceil() as i32).clamp(area.x, area.right());
        let right_start = ((rect.right() as f32 - rad - 3.0).floor() as i32).clamp(area.x, area.right());
        let Some(cells) = self.corner_cells(true, bounds, area, (top_end, bottom_start), (left_end, right_start))
        else {
            // A circle: no straight part to cut along.
            self.draw_path(&path, None, gray);
            return;
        };
        self.draw_corners(cells, &[rect], &path, None, gray);
    }

    /// Strokes the outline *inside* `rect`, so it never spills outside it.
    pub fn stroke_rounded_rect(&mut self, rect: Rect, radius: f32, width: f32, gray: u8) {
        let half = width / 2.0;
        let Some(inner) = tiny_skia::Rect::from_xywh(
            rect.x as f32 + half,
            rect.y as f32 + half,
            rect.w as f32 - width,
            rect.h as f32 - width,
        ) else {
            return;
        };
        let rad = (radius - half).max(0.0).min(inner.width() / 2.0).min(inner.height() / 2.0);
        let integer_width = width >= 1.0 && width.fract() == 0.0 && width <= i32::MAX as f32;
        // A 1 px stroke goes through tiny-skia's hairline rasterizer, whose
        // corner pixels are only partly covered, so only thicker square
        // outlines are plain strips.
        if integer_width && width > 1.0 && rad == 0.0 {
            let w = width as i32;
            if rect.w > w && rect.h > w {
                let mid_h = (rect.h - 2 * w).max(0);
                self.fill_rect(Rect::new(rect.x, rect.y, rect.w, w), gray);
                self.fill_rect(Rect::new(rect.x, rect.bottom() - w, rect.w, w), gray);
                if mid_h > 0 {
                    self.fill_rect(Rect::new(rect.x, rect.y + w, w, mid_h), gray);
                    self.fill_rect(Rect::new(rect.right() - w, rect.y + w, w, mid_h), gray);
                }
                return;
            }
        }
        let Some(path) = rounded_path(inner, rad) else { return };
        let stroke = Stroke { width, ..Stroke::default() };
        if !integer_width {
            self.draw_path(&path, Some(&stroke), gray);
            return;
        }
        // Integer-width outlines (rounded, or square 1 px hairlines and small
        // squares) have exact pixel-aligned straight sides between the two
        // corner bands. Stroke the path once, fill the straight vertical sides
        // directly, and only rasterize the top and bottom corner bands through
        // tiny-skia (with a 1 px margin matching draw_path so conservative
        // bounds never clip an arc).
        let bounds = Rect::new(rect.x - 1, rect.y - 1, rect.w + 2, rect.h + 2);
        let Some(area) = bounds.intersect(&self.bounds()) else { return };
        let w = width as i32;
        let top_end = ((inner.top() + rad + half + 2.0).ceil() as i32).clamp(area.y, area.bottom());
        let bottom_start = ((inner.bottom() - rad - half - 2.0).floor() as i32).clamp(area.y, area.bottom());
        // Rows only: see `corner_cells`.
        let Some(cells) = self.corner_cells(false, bounds, area, (top_end, bottom_start), (0, 0)) else {
            self.draw_path(&path, Some(&stroke), gray);
            return;
        };
        // tiny-skia routes width <= 1.0 through its hairline rasterizer, so
        // only pre-stroke thick paths (width > 1.0) to match pixel-for-pixel.
        let stroked = (width > 1.0).then(|| path.stroke(&stroke, 1.0)).flatten();
        let (band_path, band_stroke) = match &stroked {
            Some(stroked) => (stroked, None),
            None => (&path, Some(&stroke)),
        };
        let sides = [Rect::new(rect.x, rect.y, w, rect.h), Rect::new(rect.right() - w, rect.y, w, rect.h)];
        self.draw_corners(cells, &sides, band_path, band_stroke, gray);
    }

    /// Cuts `area` (a rounded shape's bounds plus margin, on the canvas)
    /// into a 3×3 grid along its straight row band `rows` and column band
    /// `cols` (start, end), each empty when the corners leave no straight
    /// part. The cuts cross only straight, pixel-aligned edges: cutting
    /// through a curve changes tiny-skia's subdivision and so its edge
    /// coverage. Columns are cut only on a gray canvas, as a color one is
    /// drawn in full-width rows, and only when `cut_cols`: cutting a stroke's
    /// outline into columns changed its coverage in a randomized comparison
    /// with the whole path (thick and pill outlines), fills' didn't. An axis is cut only where no corner is
    /// partly off the canvas `bounds` (the shape's, plus margin): tiny-skia
    /// chops a curve at a surface edge, and moved to a corner cell's origin
    /// the chop rounds differently. `None` when nothing can be cut.
    fn corner_cells(
        &self,
        cut_cols: bool,
        bounds: Rect,
        area: Rect,
        rows: (i32, i32),
        cols: (i32, i32),
    ) -> Option<[[(Rect, bool); 3]; 3]> {
        // Each end is on the canvas, or its corner is wholly off it.
        let whole = |(a, b): (i32, i32), (lo, hi): (i32, i32), (blo, bhi): (i32, i32)| {
            a < b && (lo == blo || a == lo) && (hi == bhi || b == hi)
        };
        let split_rows = whole(rows, (area.y, area.bottom()), (bounds.y, bounds.bottom()));
        let split_cols = cut_cols
            && whole(cols, (area.x, area.right()), (bounds.x, bounds.right()))
            && matches!(self.pixels, Pixels::Gray(_));
        if !split_rows && !split_cols {
            return None;
        }
        // (start, end, curved) along one axis; an unsplit axis is one curved
        // range and two empty ones.
        let ranges = |split: bool, (a, b): (i32, i32), (lo, hi): (i32, i32)| {
            if split {
                [(lo, a, true), (a, b, false), (b, hi, true)]
            } else {
                [(lo, hi, true), (hi, hi, false), (hi, hi, true)]
            }
        };
        let ys = ranges(split_rows, rows, (area.y, area.bottom()));
        let xs = ranges(split_cols, cols, (area.x, area.right()));
        Some(ys.map(|(y0, y1, cy)| xs.map(|(x0, x1, cx)| (Rect::new(x0, y0, x1 - x0, y1 - y0), cy && cx))))
    }

    /// Draws a rounded shape from `corner_cells`: corner cells through
    /// tiny-skia, the others by filling where they meet `solid`, the
    /// shape's fully covered straight parts.
    fn draw_corners(
        &mut self,
        cells: [[(Rect, bool); 3]; 3],
        solid: &[Rect],
        path: &Path,
        stroke: Option<&Stroke>,
        gray: u8,
    ) {
        let paint = paint(gray);
        for (cell, corner) in cells.into_iter().flatten() {
            if cell.w <= 0 || cell.h <= 0 {
                continue;
            }
            if corner {
                self.rasterize_path(cell, path, stroke, &paint);
            } else {
                for part in solid.iter().filter_map(|s| s.intersect(&cell)) {
                    self.fill_rect(part, gray);
                }
            }
        }
        self.trim_shape_rgba();
    }

    /// Strokes a dashed outline *inside* `rect` (`dash` px on, `dash` px off),
    /// for controls waiting on something (a Wi-Fi tile turning on).
    pub fn stroke_dashed_rounded_rect(&mut self, rect: Rect, radius: f32, width: f32, dash: f32, gray: u8) {
        let half = width / 2.0;
        let Some(inner) = tiny_skia::Rect::from_xywh(
            rect.x as f32 + half,
            rect.y as f32 + half,
            rect.w as f32 - width,
            rect.h as f32 - width,
        ) else {
            return;
        };
        let rad = (radius - half).max(0.0).min(inner.width() / 2.0).min(inner.height() / 2.0);
        let Some(path) = rounded_path(inner, rad) else { return };
        let Some(dash) = tiny_skia::StrokeDash::new(vec![dash.max(1.0), dash.max(1.0)], 0.0) else { return };
        let stroke = Stroke { width, dash: Some(dash), ..Stroke::default() };
        self.draw_path(&path, Some(&stroke), gray);
    }

    pub fn fill_circle(&mut self, cx: f32, cy: f32, r: f32, gray: u8) {
        if let Some(path) = PathBuilder::from_circle(cx, cy, r) {
            self.draw_path(&path, None, gray);
        }
    }

    /// Strokes a circle *inside* radius `r`.
    pub fn stroke_circle(&mut self, cx: f32, cy: f32, r: f32, width: f32, gray: u8) {
        if let Some(path) = PathBuilder::from_circle(cx, cy, r - width / 2.0) {
            self.draw_path(&path, Some(&Stroke { width, ..Stroke::default() }), gray);
        }
    }

    /// Fills the closed polygon through `points`.
    pub fn fill_polygon(&mut self, points: &[(f32, f32)], gray: u8) {
        let mut pb = PathBuilder::new();
        for (i, &(x, y)) in points.iter().enumerate() {
            if i == 0 { pb.move_to(x, y) } else { pb.line_to(x, y) }
        }
        pb.close();
        if let Some(path) = pb.finish() {
            self.draw_path(&path, None, gray);
        }
    }

    /// Seed shape-sized RGBA surfaces with the opaque destination before using
    /// the existing rasterizer, preserving antialiasing and blend rounding.
    fn draw_path(&mut self, path: &Path, stroke: Option<&Stroke>, gray: u8) {
        let b = path.bounds();
        let outset = stroke.map_or(1.0, |s| s.width / 2.0 + 1.0);
        let x = (b.left() - outset).floor() as i32;
        let y = (b.top() - outset).floor() as i32;
        let bounds = Rect::new(x, y, (b.right() + outset).ceil() as i32 - x, (b.bottom() + outset).ceil() as i32 - y);
        let Some(area) = bounds.intersect(&self.bounds()) else { return };
        // Never split a curve across surfaces: clipping the middle of a curve
        // changes tiny-skia's subdivision and can change edge coverage, and
        // shifting a stroked cap to a separate surface can also change it
        // through rounding. (`fill_rounded_rect` fills its straight middle
        // itself and only comes here when there is none.)
        let paint = paint(gray);
        if let Pixels::Rgba(_) = self.pixels {
            // Nothing to copy: tiny-skia draws straight into the rows.
            self.rasterize_path(area, path, stroke, &paint);
            return;
        }
        self.rasterize_path(area, path, stroke, &paint);
        self.trim_shape_rgba();
    }

    fn rasterize_path(&mut self, area: Rect, path: &Path, stroke: Option<&Stroke>, paint: &Paint<'_>) {
        if area.w <= 0 || area.h <= 0 {
            return;
        }
        let Pixels::Gray(gray) = &mut self.pixels else {
            // A color canvas is tiny-skia's own (opaque, so premultiplied)
            // format: draw into its full-width rows of `area` directly.
            let Pixels::Rgba(rgba) = &mut self.pixels else { unreachable!() };
            let stride = self.width as usize * 4;
            let rows = &mut rgba[area.y as usize * stride..area.bottom() as usize * stride];
            let mut surface = PixmapMut::from_bytes(rows, self.width, area.h as u32).unwrap();
            let transform = Transform::from_translate(0.0, -area.y as f32);
            if let Some(stroke) = stroke {
                surface.stroke_path(path, paint, stroke, transform, None);
            } else {
                surface.fill_path(path, paint, FillRule::Winding, transform, None);
            }
            return;
        };
        let band_width = area.w as usize;
        let height = area.h as usize;
        let size = band_width * height * 4;
        // Sized up front, then seeded from the canvas rows.
        self.shape_rgba.resize(size, 255);
        for (row, dst) in self.shape_rgba.chunks_exact_mut(band_width * 4).enumerate() {
            let offset = (area.y as usize + row) * self.width as usize + area.x as usize;
            for (px, &g) in dst.as_chunks_mut::<4>().0.iter_mut().zip(&gray[offset..offset + band_width]) {
                *px = [g, g, g, 255];
            }
        }
        let pixels = &mut self.shape_rgba[..];
        let mut surface = PixmapMut::from_bytes(pixels, band_width as u32, height as u32).unwrap();
        let transform = Transform::from_translate(-area.x as f32, -area.y as f32);
        if let Some(stroke) = stroke {
            surface.stroke_path(path, paint, stroke, transform, None);
        } else {
            surface.fill_path(path, paint, FillRule::Winding, transform, None);
        }
        for (row, src) in pixels.chunks_exact(band_width * 4).enumerate() {
            let offset = (area.y as usize + row) * self.width as usize + area.x as usize;
            for (out, px) in gray[offset..offset + band_width].iter_mut().zip(src.as_chunks::<4>().0) {
                *out = px[0];
            }
        }
    }

    /// Large outline surfaces are temporary. Retain only a small scratch
    /// allocation between shapes/frames, including during cached page turns.
    fn trim_shape_rgba(&mut self) {
        if self.shape_rgba.capacity() > self.width as usize * SHAPE_ROWS * 4 {
            self.shape_rgba = Vec::new();
        }
    }

    /// Blends a single-channel coverage mask (0 = none, 255 = full) onto the
    /// canvas in the given gray. Used for glyphs and icons.
    #[allow(clippy::too_many_arguments)]
    pub fn blend_mask(&mut self, x: i32, y: i32, w: u32, h: u32, mask: &[u8], gray: u8, clip: Rect) {
        self.blend_coverage::<1>(x, y, w, h, mask, gray, clip);
    }

    /// `blend_mask` with an RGBA image's alpha as the coverage: colour
    /// glyphs (emoji) draw in the text's gray.
    #[allow(clippy::too_many_arguments)]
    pub fn blend_rgba_alpha(&mut self, x: i32, y: i32, w: u32, h: u32, rgba: &[u8], gray: u8, clip: Rect) {
        self.blend_coverage::<4>(x, y, w, h, rgba, gray, clip);
    }

    /// Coverage is the last of each pixel's `CH` bytes.
    #[allow(clippy::too_many_arguments)]
    fn blend_coverage<const CH: usize>(&mut self, x: i32, y: i32, w: u32, h: u32, mask: &[u8], gray: u8, clip: Rect) {
        let Some(clip) = clip.intersect(&self.bounds()) else { return };
        let Some(area) = Rect::new(x, y, w as i32, h as i32).intersect(&clip) else { return };
        // Glyph cores are opaque: the blend of 255 is `gray` itself.
        let blend = |v: &mut u8, a: u32| {
            *v = if a == 255 { gray } else { ((*v as u32 * (255 - a) + gray as u32 * a + 127) / 255) as u8 }
        };
        let mask_row = |i: usize| {
            let at = (area.y - y) as usize * w as usize + i * w as usize + (area.x - x) as usize;
            mask[at * CH..(at + area.w as usize) * CH].as_chunks::<CH>().0.iter().map(|px| px[CH - 1])
        };
        self.rows_mut(
            area,
            |i, row| {
                for (out, a) in row.iter_mut().zip(mask_row(i)) {
                    if a != 0 {
                        blend(out, a as u32);
                    }
                }
            },
            |i, row| {
                for (px, a) in row.iter_mut().zip(mask_row(i)) {
                    if a != 0 {
                        px[..3].iter_mut().for_each(|v| blend(v, a as u32));
                    }
                }
            },
        );
    }

    /// Copies an 8-bit grayscale image (`stride` bytes per row) onto the
    /// canvas, with its top-left corner at the top-left of `rect`.
    pub fn blit_gray(&mut self, rect: Rect, src: &[u8], stride: usize) {
        self.blit_gray_inner(rect, src, stride, false);
    }

    /// Copies an 8-bit grayscale picture (`stride` bytes per row) onto the
    /// canvas, pre-flipping pixels when `self.dark` is true so copying to the
    /// panel restores the picture unchanged. A gray canvas dithers it to the
    /// panel's grays.
    pub fn blit_gray_picture(&mut self, rect: Rect, src: &[u8], stride: usize) {
        let Some(r) = rect.intersect(&self.bounds()) else { return };
        if matches!(self.pixels, Pixels::Rgba(_)) {
            return self.blit_gray_inner(rect, src, stride, self.dark);
        }
        let flip = if self.dark { 0xff } else { 0 };
        let src = |i: usize| &src[source_at(rect, r, stride, i)..][..r.w as usize];
        let (x, y) = (r.x as usize, r.y as usize);
        self.rows_mut(r, |i, row| dither_row_from(row, src(i), x, y + i, flip), |_, _| {});
    }

    /// `blit_gray_picture` for a picture already dithered to the panel's
    /// grays (`dither_picture`), copied as it is.
    pub fn blit_dithered_gray_picture(&mut self, rect: Rect, src: &[u8], stride: usize) {
        self.blit_gray_inner(rect, src, stride, self.dark);
    }

    fn blit_gray_inner(&mut self, rect: Rect, src: &[u8], stride: usize, invert: bool) {
        let Some(r) = rect.intersect(&self.bounds()) else { return };
        let flip = if invert { 0xff } else { 0 };
        let src = |i: usize| &src[source_at(rect, r, stride, i)..][..r.w as usize];
        self.rows_mut(
            r,
            |i, row| if invert { copy_inverted(row, src(i)) } else { row.copy_from_slice(src(i)) },
            |i, row| {
                for (px, &g) in row.iter_mut().zip(src(i)) {
                    let g = g ^ flip;
                    *px = [g, g, g, 255];
                }
            },
        );
    }

    /// Copies a 24-bit RGB picture (`stride` pixels per row) onto the canvas,
    /// pre-flipping pixels when `self.dark` is true (on `Gray8`, flipping after
    /// `luma` to avoid 1-LSB truncation drift) so copying to the panel restores
    /// the picture unchanged. A gray canvas dithers it to the panel's grays.
    pub fn blit_rgb_picture(&mut self, rect: Rect, src: &[u8], stride: usize) {
        let Some(r) = rect.intersect(&self.bounds()) else { return };
        let flip = if self.dark { 0xff } else { 0 };
        let src = |i: usize| &src.as_chunks::<3>().0[source_at(rect, r, stride, i)..][..r.w as usize];
        let (x, y) = (r.x as usize, r.y as usize);
        self.rows_mut(
            r,
            |i, row| {
                for (out, px) in row.iter_mut().zip(src(i)) {
                    *out = luma(px[0], px[1], px[2]);
                }
                dither_row(row, x, y + i);
                if flip != 0 {
                    row.iter_mut().for_each(|v| *v ^= flip);
                }
            },
            |i, row| {
                for (out, px) in row.iter_mut().zip(src(i)) {
                    *out = [px[0] ^ flip, px[1] ^ flip, px[2] ^ flip, 255];
                }
            },
        );
    }

    /// Draws a picture over the canvas: `src` holds its colours already on
    /// black (`channels` 1 for gray, 3 for RGB, `stride` pixels per row) and
    /// `alpha` how much of each pixel is the picture. Blended as the panel
    /// shows it, pre-flipped when `self.dark` is true, like the other
    /// pictures, and dithered on a gray canvas.
    pub fn blend_picture(&mut self, rect: Rect, src: &[u8], channels: usize, alpha: &[u8], stride: usize) {
        let Some(r) = rect.intersect(&self.bounds()) else { return };
        let flip = if self.dark { 0xff } else { 0 };
        let over = |c: u8, under: u8, a: u8| {
            let under = (under ^ flip) as u32 * (255 - a as u32);
            ((c as u32 + (under + 127) / 255).min(255) as u8) ^ flip
        };
        let n = r.w as usize;
        // Row `i` of `r`: its source colours and alpha.
        let row_src = |i: usize| {
            let s = source_at(rect, r, stride, i);
            (&src[s * channels..(s + n) * channels], &alpha[s..s + n])
        };
        let (x, y) = (r.x as usize, r.y as usize);
        self.rows_mut(
            r,
            |i, row| {
                let (src, alpha) = row_src(i);
                for (j, out) in row.iter_mut().enumerate() {
                    let gray = match channels {
                        1 => src[j],
                        _ => luma(src[3 * j], src[3 * j + 1], src[3 * j + 2]),
                    };
                    // In the panel's polarity, so the dither sees what it shows.
                    *out = over(gray, *out, alpha[j]) ^ flip;
                }
                dither_row(row, x, y + i);
                if flip != 0 {
                    row.iter_mut().for_each(|v| *v ^= flip);
                }
            },
            |i, row| {
                let (src, alpha) = row_src(i);
                for (j, px) in row.iter_mut().enumerate() {
                    for k in 0..3 {
                        let c = if channels == 1 { src[j] } else { src[3 * j + k] };
                        px[k] = over(c, px[k], alpha[j]);
                    }
                    px[3] = 255;
                }
            },
        );
    }

    /// Copies an RGBA image (`stride` pixels per row, alpha ignored) onto
    /// the canvas, with its top-left corner at the top-left of `rect`. A
    /// gray canvas keeps each pixel's brightness.
    #[cfg_attr(not(test), allow(dead_code))] // color covers and illustrations come with the color content
    pub fn blit_rgba(&mut self, rect: Rect, src: &[u8], stride: usize) {
        let Some(r) = rect.intersect(&self.bounds()) else { return };
        let src = |i: usize| &src.as_chunks::<4>().0[source_at(rect, r, stride, i)..][..r.w as usize];
        self.rows_mut(
            r,
            |i, row| rgba_to_luma(row, src(i)),
            |i, row| {
                for (px, s) in row.iter_mut().zip(src(i)) {
                    *px = [s[0], s[1], s[2], 255];
                }
            },
        );
    }

    /// Copies `rect` into a screen-layout grayscale buffer, preserving padding.
    /// When `invert` is true, flips every copied byte (`v ^ 0xff`) on the way
    /// out without reading back from `dst`.
    pub fn copy_gray(&self, rect: Rect, dst: &mut [u8], stride: usize, invert: bool) {
        let Some(r) = rect.intersect(&self.bounds()) else { return };
        if let Pixels::Gray(p) = &self.pixels
            && r == self.bounds()
            && stride == self.width as usize
        {
            if invert {
                copy_inverted(&mut dst[..p.len()], p);
            } else {
                dst[..p.len()].copy_from_slice(p);
            }
            return;
        }
        let flip = if invert { 0xff } else { 0 };
        let (w, at) = (r.w as usize, |i: usize| (r.y as usize + i) * stride + r.x as usize);
        self.rows_into(
            r,
            dst,
            |dst, i, src| {
                let out = &mut dst[at(i)..][..w];
                if invert { copy_inverted(out, src) } else { out.copy_from_slice(src) }
            },
            |dst, i, src| {
                for (out, px) in dst[at(i)..][..w].iter_mut().zip(src) {
                    *out = luma(px[0], px[1], px[2]) ^ flip;
                }
            },
        );
    }

    /// Copies `rect` into a screen-layout RGBA buffer (`stride` pixels per
    /// row), preserving padding. Gray pixels become `[g, g, g, 255]`. When
    /// `invert` is true, flips RGB (`v ^ 0xff`) and keeps alpha at `0xff`.
    #[cfg_attr(not(feature = "desktop"), allow(dead_code))] // the simulator's panels
    pub fn copy_rgba(&self, rect: Rect, dst: &mut [u8], stride: usize, invert: bool) {
        self.copy_panel_rgba(rect, dst, stride, invert, false);
    }

    /// `copy_rgba`, with red and blue swapped when `swap_rb` (a BGRA panel).
    fn copy_panel_rgba(&self, rect: Rect, dst: &mut [u8], stride: usize, invert: bool, swap_rb: bool) {
        let Some(r) = rect.intersect(&self.bounds()) else { return };
        let flip = if invert { 0xff } else { 0 };
        if let Pixels::Rgba(p) = &self.pixels
            && r == self.bounds()
            && stride == self.width as usize
        {
            if invert || swap_rb {
                panel_rgba(dst[..p.len()].as_chunks_mut::<4>().0, p.as_chunks::<4>().0.iter(), flip, swap_rb);
            } else {
                dst[..p.len()].copy_from_slice(p);
            }
            return;
        }
        let (w, at) = (r.w as usize, |i: usize| (r.y as usize + i) * stride + r.x as usize);
        self.rows_into(
            r,
            dst,
            |dst, i, src| {
                for (px, &g) in dst.as_chunks_mut::<4>().0[at(i)..][..w].iter_mut().zip(src) {
                    let g = g ^ flip;
                    *px = [g, g, g, 255];
                }
            },
            |dst, i, src| {
                let out = &mut dst.as_chunks_mut::<4>().0[at(i)..][..w];
                if invert || swap_rb {
                    panel_rgba(out, src.iter(), flip, swap_rb);
                } else {
                    out.copy_from_slice(src);
                }
            },
        );
    }

    /// Makes `out` hold the pixels of `rect` (inside the canvas), dark like
    /// this one, reusing its pixel buffer.
    #[cfg_attr(not(any(feature = "kindle", feature = "kobo", test)), allow(dead_code))] // the frame check
    pub fn crop_into(&self, rect: Rect, out: &mut Canvas) {
        let bpp = self.bytes_per_pixel();
        let stride = self.width as usize * bpp;
        let (x0, x1) = (rect.x as usize * bpp, rect.right() as usize * bpp);
        let (Pixels::Gray(mut buf) | Pixels::Rgba(mut buf)) =
            std::mem::replace(&mut out.pixels, Pixels::Gray(Vec::new()));
        buf.clear();
        for row in self.raw().chunks_exact(stride).skip(rect.y as usize).take(rect.h as usize) {
            buf.extend_from_slice(&row[x0..x1]);
        }
        out.pixels = match self.pixels {
            Pixels::Gray(_) => Pixels::Gray(buf),
            Pixels::Rgba(_) => Pixels::Rgba(buf),
        };
        (out.width, out.height, out.dark) = (rect.w as u32, rect.h as u32, self.dark);
    }

    /// Copies `rect` as stored (gray or RGBA) into a buffer laid out like
    /// this canvas, for keeping a copy of a frame. Never flips for dark mode.
    pub fn copy_raw(&self, rect: Rect, dst: &mut [u8]) {
        let Some(r) = rect.intersect(&self.bounds()) else { return };
        let bpp = self.bytes_per_pixel();
        let stride = self.width as usize * bpp;
        let src = self.raw();
        if r.w == self.width as i32 {
            // Whole rows are one contiguous run.
            let span = r.y as usize * stride..r.bottom() as usize * stride;
            dst[span.clone()].copy_from_slice(&src[span]);
            return;
        }
        for y in r.y as usize..r.bottom() as usize {
            let span = y * stride + r.x as usize * bpp..y * stride + r.right() as usize * bpp;
            dst[span.clone()].copy_from_slice(&src[span]);
        }
    }

    /// Copies `rect` into a grayscale panel that shows this canvas held in
    /// `orientation` (the panel is the canvas's size, sides swapped in
    /// landscape; `stride` bytes per panel row; the pixel rules are on
    /// `Orientation`). Returns the panel rectangle that changed. When
    /// `invert` is true, flips every copied byte (`v ^ 0xff`).
    #[cfg_attr(not(feature = "kindle"), allow(dead_code))] // the simulator turns its window instead
    pub fn copy_gray_oriented(
        &self,
        rect: Rect,
        orientation: Orientation,
        dst: &mut [u8],
        stride: usize,
        scratch: &mut RotateScratch,
        invert: bool,
    ) -> Option<Rect> {
        let r = rect.intersect(&self.bounds())?;
        match orientation {
            Orientation::Portrait => self.copy_gray(r, dst, stride, invert),
            Orientation::PortraitFlipped => self.copy_gray_flipped(r, dst, stride, invert),
            Orientation::Landscape | Orientation::LandscapeFlipped => {
                self.copy_gray_turned(r, orientation.is_flipped(), dst, stride, scratch, invert)
            }
        }
        Some(orientation.canvas_to_panel(r, self.width as i32, self.height as i32))
    }

    /// `copy_gray_oriented` for an RGBA panel (`stride` pixels per row).
    /// Gray pixels become `[g, g, g, 255]`; `invert` flips RGB and keeps
    /// alpha at `0xff`; `swap_rb` swaps red and blue (a BGRA panel). Every
    /// pixel is finished in cached memory and `dst` is only written, never
    /// read, so it can be the mapped framebuffer.
    #[cfg_attr(not(any(feature = "kindle", test)), allow(dead_code))] // the Kindle's true-color path
    #[allow(clippy::too_many_arguments)]
    pub fn copy_rgba_oriented(
        &self,
        rect: Rect,
        orientation: Orientation,
        dst: &mut [u8],
        stride: usize,
        scratch: &mut RotateScratch,
        invert: bool,
        swap_rb: bool,
    ) -> Option<Rect> {
        let r = rect.intersect(&self.bounds())?;
        match orientation {
            Orientation::Portrait => self.copy_panel_rgba(r, dst, stride, invert, swap_rb),
            Orientation::PortraitFlipped => self.copy_rgba_flipped(r, dst, stride, invert, swap_rb),
            Orientation::Landscape | Orientation::LandscapeFlipped => {
                self.copy_rgba_turned(r, orientation.is_flipped(), dst, stride, scratch, invert, swap_rb)
            }
        }
        Some(orientation.canvas_to_panel(r, self.width as i32, self.height as i32))
    }

    /// Where row `i` of `r` starts in a 180° panel (`stride` pixels per
    /// row): the mirrored row, from the mirrored right edge.
    fn flipped_row(&self, r: Rect, stride: usize) -> impl Fn(usize) -> usize {
        let (cw, ch) = (self.width as usize, self.height as usize);
        let (y0, x) = (r.y as usize, cw - r.right() as usize);
        move |i| (ch - 1 - (y0 + i)) * stride + x
    }

    /// 180°: each canvas row is a panel row read backwards, so it's written
    /// straight into `dst`. `r` lies inside the canvas.
    #[cfg_attr(not(feature = "kindle"), allow(dead_code))]
    fn copy_gray_flipped(&self, r: Rect, dst: &mut [u8], stride: usize, invert: bool) {
        let flip = if invert { 0xff } else { 0 };
        let (w, at) = (r.w as usize, self.flipped_row(r, stride));
        self.rows_into(
            r,
            dst,
            |dst, i, src| {
                for (o, &v) in dst[at(i)..][..w].iter_mut().zip(src.iter().rev()) {
                    *o = v ^ flip;
                }
            },
            |dst, i, src| {
                for (o, px) in dst[at(i)..][..w].iter_mut().zip(src.iter().rev()) {
                    *o = luma(px[0], px[1], px[2]) ^ flip;
                }
            },
        );
    }

    /// `copy_gray_flipped` for an RGBA panel, whole pixels reversed.
    fn copy_rgba_flipped(&self, r: Rect, dst: &mut [u8], stride: usize, invert: bool, swap_rb: bool) {
        let flip = if invert { 0xff } else { 0 };
        let (w, at) = (r.w as usize, self.flipped_row(r, stride));
        self.rows_into(
            r,
            dst,
            |dst, i, src| {
                for (o, &g) in dst.as_chunks_mut::<4>().0[at(i)..][..w].iter_mut().zip(src.iter().rev()) {
                    let g = g ^ flip;
                    *o = [g, g, g, 255];
                }
            },
            |dst, i, src| panel_rgba(&mut dst.as_chunks_mut::<4>().0[at(i)..][..w], src.iter().rev(), flip, swap_rb),
        );
    }

    /// A quarter turn: canvas column x becomes a panel row, in band
    /// transposes. Clockwise (`Landscape`) it is panel row `cw - 1 - x`
    /// holding the column top to bottom; counter-clockwise (`ccw`) it is
    /// panel row `x` holding it bottom to top, so each finished band line
    /// is reversed in cached RAM, then copied into `dst` (inverted on the
    /// way). `r` lies inside the canvas.
    #[cfg_attr(not(feature = "kindle"), allow(dead_code))]
    fn copy_gray_turned(
        &self,
        r: Rect,
        ccw: bool,
        dst: &mut [u8],
        stride: usize,
        scratch: &mut RotateScratch,
        invert: bool,
    ) {
        let cw = self.width as usize;
        let ch = self.height as usize;
        let (x0, x1, y0, y1) = (r.x as usize, r.right() as usize, r.y as usize, r.bottom() as usize);
        let turned = Turned { ccw, cw, ch, stride, y0, y1 };
        let gray = match &self.pixels {
            Pixels::Gray(gray) => gray,
            Pixels::Rgba(rgba) => {
                let flip = if invert { 0xff } else { 0 };
                for x in x0..x1 {
                    for y in y0..y1 {
                        let p = &rgba[(y * cw + x) * 4..];
                        dst[turned.at(x, y)] = luma(p[0], p[1], p[2]) ^ flip;
                    }
                }
                return;
            }
        };
        turned.check(x0, x1, dst.len());
        const BAND: usize = 64;
        let h = y1 - y0;
        let band = RotateScratch::band(&mut scratch.gray, BAND * h);
        for bx in (x0..x1).step_by(BAND) {
            let bw = (bx + BAND).min(x1) - bx;
            transpose_gray_band(gray, cw, ch, bx, bw, y0, y1, band);
            for i in 0..bw {
                let row = turned.row(bx + i);
                let line = &mut band[i * h..(i + 1) * h];
                if ccw {
                    line.reverse();
                }
                if invert {
                    copy_inverted(&mut dst[row..row + h], line);
                } else {
                    dst[row..row + h].copy_from_slice(line);
                }
            }
        }
    }

    /// `copy_gray_turned` for an RGBA panel (`stride` pixels per row).
    #[allow(clippy::too_many_arguments)]
    fn copy_rgba_turned(
        &self,
        r: Rect,
        ccw: bool,
        dst: &mut [u8],
        stride: usize,
        scratch: &mut RotateScratch,
        invert: bool,
        swap_rb: bool,
    ) {
        let cw = self.width as usize;
        let ch = self.height as usize;
        let (x0, x1, y0, y1) = (r.x as usize, r.right() as usize, r.y as usize, r.bottom() as usize);
        let turned = Turned { ccw, cw, ch, stride, y0, y1 };
        turned.check(x0, x1, dst.len() / 4);
        let h = y1 - y0;
        match &self.pixels {
            Pixels::Gray(gray) => {
                const BAND: usize = 64;
                let band = RotateScratch::band(&mut scratch.gray, BAND * h);
                for bx in (x0..x1).step_by(BAND) {
                    let bw = (bx + BAND).min(x1) - bx;
                    transpose_gray_band(gray, cw, ch, bx, bw, y0, y1, band);
                    for i in 0..bw {
                        let row = turned.row(bx + i);
                        let line = &mut band[i * h..(i + 1) * h];
                        if ccw {
                            line.reverse();
                        }
                        let flip = if invert { 0xff } else { 0 };
                        for (px, &g) in dst[row * 4..(row + h) * 4].as_chunks_mut::<4>().0.iter_mut().zip(&*line) {
                            let g = g ^ flip;
                            *px = [g, g, g, 255];
                        }
                    }
                }
            }
            Pixels::Rgba(rgba) => {
                const BAND: usize = 16;
                let band = RotateScratch::band(&mut scratch.rgba, BAND * h);
                let flip = if invert { 0xff } else { 0 };
                for bx in (x0..x1).step_by(BAND) {
                    let bw = (bx + BAND).min(x1) - bx;
                    transpose_rgba_band(rgba, cw, ch, bx, bw, y0, y1, band);
                    for i in 0..bw {
                        let row = turned.row(bx + i);
                        let line = &mut band[i * h..(i + 1) * h];
                        if ccw {
                            line.reverse();
                        }
                        // SAFETY: `line` is `h` initialized `u32`s, `h * 4` bytes.
                        let bytes = unsafe { std::slice::from_raw_parts(line.as_ptr().cast::<u8>(), h * 4) };
                        let out = &mut dst[row * 4..(row + h) * 4];
                        if invert || swap_rb {
                            // One pass from cached RAM, writing `dst` once.
                            panel_rgba(out.as_chunks_mut::<4>().0, bytes.as_chunks::<4>().0.iter(), flip, swap_rb);
                        } else {
                            out.copy_from_slice(bytes);
                        }
                    }
                }
            }
        }
    }
}

/// RGBA pixels as a panel shows them: RGB flipped by `flip` (0 or 0xff), red
/// and blue swapped when `swap_rb`, alpha opaque.
#[inline(always)]
fn panel_rgba<'a>(out: &mut [[u8; 4]], src: impl Iterator<Item = &'a [u8; 4]>, flip: u8, swap_rb: bool) {
    if swap_rb {
        for (o, s) in out.iter_mut().zip(src) {
            *o = [s[2] ^ flip, s[1] ^ flip, s[0] ^ flip, 0xff];
        }
    } else {
        for (o, s) in out.iter_mut().zip(src) {
            *o = [s[0] ^ flip, s[1] ^ flip, s[2] ^ flip, 0xff];
        }
    }
}

/// Where a quarter-turned copy puts canvas rows `y0..y1` of a column in the
/// panel (in pixels; the panel is `ch` wide and `cw` tall).
struct Turned {
    ccw: bool,
    cw: usize,
    ch: usize,
    stride: usize,
    y0: usize,
    y1: usize,
}

impl Turned {
    /// The panel index of canvas column `x`'s first pixel in `y0..y1`
    /// order (reversed for `ccw`).
    fn row(&self, x: usize) -> usize {
        if self.ccw { x * self.stride + (self.ch - self.y1) } else { (self.cw - 1 - x) * self.stride + self.y0 }
    }

    /// The panel index of canvas pixel (x, y).
    #[cfg_attr(not(feature = "kindle"), allow(dead_code))]
    fn at(&self, x: usize, y: usize) -> usize {
        if self.ccw { x * self.stride + (self.ch - 1 - y) } else { (self.cw - 1 - x) * self.stride + y }
    }

    /// Panics unless a panel of `len` pixels holds columns `x0..x1`.
    fn check(&self, x0: usize, x1: usize, len: usize) {
        let last = if self.ccw { self.row(x1 - 1) } else { self.row(x0) };
        assert!(self.stride >= self.ch && len >= last + (self.y1 - self.y0), "panel too small");
    }
}

/// The band buffers of the rotated copies, kept by the caller so a
/// landscape frame allocates nothing.
#[derive(Default)]
pub struct RotateScratch {
    gray: Vec<u8>,
    rgba: Vec<u32>,
}

impl RotateScratch {
    /// The first `len` elements, growing the buffer if needed. Old contents
    /// stay: the transposes write every element they read back.
    fn band<T: Copy + Default>(buf: &mut Vec<T>, len: usize) -> &mut [T] {
        if buf.len() < len {
            buf.resize(len, T::default());
        }
        &mut buf[..len]
    }
}

/// Transposes a band of up to 64 gray columns (`bx..bx + bw`, rows `y0..y1`)
/// into `band` (column `i` lands in `band[i * h..(i + 1) * h]`).
///
/// Walking down a band crosses a 4 KiB page every two or three rows, which the
/// hardware prefetcher doesn't follow, so rows a few blocks ahead are requested
/// explicitly: on the Kindle a full page takes ~5 ms this way and ~13 ms
/// without (the arithmetic is not the cost: NEON 8×16 blocks measured no
/// faster). Byte-by-byte turning took ~30 ms.
#[allow(clippy::too_many_arguments)]
fn transpose_gray_band(gray: &[u8], cw: usize, ch: usize, bx: usize, bw: usize, y0: usize, y1: usize, band: &mut [u8]) {
    const BAND: usize = 64;
    const AHEAD: usize = 8;
    let h = y1 - y0;
    let whole = bw / 4 * 4;
    let mut y = y0;
    // The canvas rows y..y + 4 and band rows 0..whole are in bounds for every
    // block below: y + 4 <= y1 <= ch, bx + whole <= cw, and whole * h <= band.len().
    assert!(y1 <= ch && bx + whole <= cw && whole * h <= band.len() && gray.len() >= ch * cw);
    let (src, out) = (gray.as_ptr(), band.as_mut_ptr());
    while y + 4 <= y1 {
        for k in y + AHEAD..y + AHEAD + 4 {
            // A row's 64 bytes may straddle two cache lines.
            let row = src.wrapping_add(k * cw + bx);
            prefetch(row);
            prefetch(row.wrapping_add(BAND - 1));
        }
        let at = y * cw + bx;
        for i in (0..whole).step_by(4) {
            // SAFETY: in bounds as asserted above; unaligned 32-bit access is
            // allowed on every target we build for.
            unsafe {
                let word = |k: usize| u32::from_le(src.add(at + k * cw + i).cast::<u32>().read_unaligned());
                let t = transpose4([word(0), word(1), word(2), word(3)]);
                for (j, column) in t.iter().enumerate() {
                    out.add((i + j) * h + (y - y0)).cast::<u32>().write_unaligned(column.to_le());
                }
            }
        }
        y += 4;
    }
    // Columns past the last whole block, and rows past the last whole block,
    // one pixel at a time.
    for yy in y0..y1 {
        let first = if yy < y { whole } else { 0 };
        for i in first..bw {
            band[i * h + (yy - y0)] = gray[yy * cw + bx + i];
        }
    }
}

/// Transposes a band of up to 16 RGBA columns (64 bytes = one cache line of
/// each canvas row; `bx..bx + bw`, rows `y0..y1`) into `band` in 4×4
/// blocks of u32 pixels (column `i` lands in `band[i * h..(i + 1) * h]`),
/// prefetching rows ahead as it crosses 4 KiB pages like `transpose_gray_band`.
#[allow(clippy::too_many_arguments)]
fn transpose_rgba_band(
    rgba: &[u8],
    cw: usize,
    ch: usize,
    bx: usize,
    bw: usize,
    y0: usize,
    y1: usize,
    band: &mut [u32],
) {
    const BAND: usize = 16;
    const AHEAD: usize = 8;
    let h = y1 - y0;
    let whole = bw / 4 * 4;
    let mut y = y0;
    // The canvas rows y..y + 4 and band rows 0..whole are in bounds for every
    // block below: y + 4 <= y1 <= ch, bx + whole <= cw, and whole * h <= band.len().
    assert!(y1 <= ch && bx + whole <= cw && whole * h <= band.len() && rgba.len() >= ch * cw * 4);
    let (src, out) = (rgba.as_ptr(), band.as_mut_ptr());
    while y + 4 <= y1 {
        for k in y + AHEAD..y + AHEAD + 4 {
            // A row's 64 bytes may straddle two cache lines.
            let row = src.wrapping_add((k * cw + bx) * 4);
            prefetch(row);
            prefetch(row.wrapping_add(BAND * 4 - 1));
        }
        let at = y * cw + bx;
        let dy = y - y0;
        for i in (0..whole).step_by(4) {
            // SAFETY: in bounds as asserted above; unaligned 32-bit access is
            // allowed on every target we build for.
            unsafe {
                let row = |k: usize| src.add((at + k * cw + i) * 4).cast::<[u32; 4]>().read_unaligned();
                let rows = [row(0), row(1), row(2), row(3)];
                for j in 0..4 {
                    out.add((i + j) * h + dy).cast::<[u32; 4]>().write_unaligned(rows.map(|r| r[j]));
                }
            }
        }
        y += 4;
    }
    // Columns past the last whole block, and rows past the last whole block,
    // one pixel at a time.
    for yy in y0..y1 {
        let first = if yy < y { whole } else { 0 };
        for i in first..bw {
            let p = (yy * cw + bx + i) * 4;
            band[i * h + (yy - y0)] = u32::from_ne_bytes(rgba[p..p + 4].try_into().unwrap());
        }
    }
}

/// Asks the CPU to start loading the cache line holding `p`. Only a hint:
/// any address is fine, including one past the end of a buffer.
#[inline(always)]
fn prefetch(p: *const u8) {
    // SAFETY: PLD reads nothing architecturally and never faults, whatever
    // the address.
    #[cfg(target_arch = "arm")]
    unsafe {
        std::arch::asm!("pld [{p}]", p = in(reg) p, options(nostack, preserves_flags, readonly))
    };
    #[cfg(not(target_arch = "arm"))]
    let _ = p;
}

/// Transposes a 4×4 block of bytes, one row per word (byte `j` of row `i`
/// is column `j`): swap the 2×2 quarters, then single bytes inside them.
fn transpose4([a, b, c, d]: [u32; 4]) -> [u32; 4] {
    const LOW: u32 = 0x0000_ffff;
    let (a, c) = ((a & LOW) | (c << 16), (a >> 16) | (c & !LOW));
    let (b, d) = ((b & LOW) | (d << 16), (b >> 16) | (d & !LOW));
    const EVEN: u32 = 0x00ff_00ff;
    let (a, b) = ((a & EVEN) | ((b & EVEN) << 8), ((a >> 8) & EVEN) | (b & !EVEN));
    let (c, d) = ((c & EVEN) | ((d & EVEN) << 8), ((c >> 8) & EVEN) | (d & !EVEN));
    [a, b, c, d]
}

/// Saves an 8-bit grayscale image as a PNG.
#[cfg(feature = "desktop")]
pub fn save_gray_png(path: &std::path::Path, width: u32, height: u32, gray: &[u8]) -> anyhow::Result<()> {
    image::save_buffer(path, gray, width, height, image::ColorType::L8)?;
    Ok(())
}

/// Saves an RGBA image (alpha ignored) as an RGB PNG.
#[cfg(feature = "desktop")]
pub fn save_rgba_png(path: &std::path::Path, width: u32, height: u32, rgba: &[u8]) -> anyhow::Result<()> {
    let rgb: Vec<u8> = rgba.as_chunks::<4>().0.iter().flat_map(|p| [p[0], p[1], p[2]]).collect();
    image::save_buffer(path, &rgb, width, height, image::ColorType::Rgb8)?;
    Ok(())
}

/// Where row `i` of `r` (a part of `rect`) starts in a picture drawn at
/// `rect` with `stride` pixels per row, in pixels.
fn source_at(rect: Rect, r: Rect, stride: usize, i: usize) -> usize {
    (r.y - rect.y) as usize * stride + i * stride + (r.x - rect.x) as usize
}

/// Each RGBA pixel's brightness.
fn rgba_to_luma(dst: &mut [u8], src: &[[u8; 4]]) {
    for (out, px) in dst.iter_mut().zip(src) {
        *out = luma(px[0], px[1], px[2]);
    }
}

/// Copies `src` into `dst` while flipping every byte (`v ^ 0xff`), writing
/// `dst` once without reading it back.
fn copy_inverted(dst: &mut [u8], src: &[u8]) {
    let (dst_chunks, dst_tail) = dst.as_chunks_mut::<16>();
    let (src_chunks, src_tail) = src.as_chunks::<16>();
    for (out, inp) in dst_chunks.iter_mut().zip(src_chunks) {
        for i in 0..16 {
            out[i] = inp[i] ^ 0xff;
        }
    }
    for (out, &inp) in dst_tail.iter_mut().zip(src_tail) {
        *out = inp ^ 0xff;
    }
}

/// Perceptual brightness of an (opaque) RGB pixel. Grays map to themselves.
pub fn luma(r: u8, g: u8, b: u8) -> u8 {
    ((r as u32 * 77 + g as u32 * 150 + b as u32 * 29) >> 8) as u8
}

fn paint(gray: u8) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color_rgba8(gray, gray, gray, 255);
    paint.anti_alias = true;
    paint
}

fn rounded_rect_path(rect: Rect, radius: f32) -> Option<tiny_skia::Path> {
    let r = tiny_skia::Rect::from_xywh(rect.x as f32, rect.y as f32, rect.w as f32, rect.h as f32)?;
    rounded_path(r, radius)
}

fn rounded_path(r: tiny_skia::Rect, radius: f32) -> Option<tiny_skia::Path> {
    let rad = radius.min(r.width() / 2.0).min(r.height() / 2.0).max(0.0);
    if rad == 0.0 {
        return Some(PathBuilder::from_rect(r));
    }
    // Circle approximation constant for cubic Béziers.
    let k = rad * 0.552_284_8;
    let (l, t, rt, b) = (r.left(), r.top(), r.right(), r.bottom());
    let mut pb = PathBuilder::new();
    pb.move_to(l + rad, t);
    pb.line_to(rt - rad, t);
    pb.cubic_to(rt - rad + k, t, rt, t + rad - k, rt, t + rad);
    pb.line_to(rt, b - rad);
    pb.cubic_to(rt, b - rad + k, rt - rad + k, b, rt - rad, b);
    pb.line_to(l + rad, b);
    pb.cubic_to(l + rad - k, b, l, b - rad + k, l, b - rad);
    pb.line_to(l, t + rad);
    pb.cubic_to(l, t + rad - k, l + rad - k, t, l + rad, t);
    pb.close();
    pb.finish()
}

#[cfg(test)]
mod tests;
