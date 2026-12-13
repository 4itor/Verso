//! Writing the app's canvas into the Kindle's framebuffer, whatever its
//! pixel format and viewport.
//!
//! An 8-bit panel (every monochrome Kindle) gets the exact 8-bit grayscale
//! copy it always had. A 32-bit panel (Colorsoft) writes true color pixels
//! in the panel's channel order (`RGBA`/`RGB32` or `BGRA`/`BGR32`).

use crate::geom::Rect;
use crate::gfx::{Canvas, ColorMode, RotateScratch};
use crate::platform::{FrameCheck, Orientation};

/// Panel rows `Writer::check` compares: enough to notice a status bar.
const CHECK_STRIPS: u32 = 48;

/// How a framebuffer pixel is laid out in memory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// One byte of gray per pixel.
    Gray8,
    /// Four bytes per pixel: `[R, G, B, A/X]` (`RGBA`, `RGB32`).
    Rgba32,
    /// Four bytes per pixel: `[B, G, R, A/X]` (`BGRA`, `BGR32`).
    Bgra32,
}

impl Format {
    /// The layout for FBInk's `bpp` and pixel format name, if Verso can
    /// draw on it.
    pub fn from_fbink(bpp: u32, pixel_format: &str) -> Option<Self> {
        match (bpp, pixel_format) {
            (8, _) => Some(Self::Gray8),
            (32, "RGBA" | "RGB32") => Some(Self::Rgba32),
            (32, "BGRA" | "BGR32") => Some(Self::Bgra32),
            _ => None,
        }
    }

    pub fn bytes(self) -> usize {
        match self {
            Self::Gray8 => 1,
            Self::Rgba32 | Self::Bgra32 => 4,
        }
    }
}

/// Where the visible panel sits in the framebuffer mapping.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    pub format: Format,
    /// Bytes per framebuffer row.
    pub stride: usize,
    /// The viewport's top-left pixel in the framebuffer.
    pub origin: (u32, u32),
    /// The viewport (the panel, in portrait).
    pub width: u32,
    pub height: u32,
    /// The panel shows 0 as white.
    pub inverted: bool,
}

impl Layout {
    /// Physical framebuffer origin from FBInk's state.
    ///
    /// FBInk adds `view_vert_offset` (vertical padding to centre its bitmap
    /// text grid when `view_height` isn't a multiple of its cell height) onto
    /// `view_vert_origin`. Subtracting it recovers the real panel viewport
    /// origin, matching FBInk's own `viewVertOrigin - viewVertOffset`.
    pub fn fbink_origin(view_hori_origin: u8, view_vert_origin: u8, view_vert_offset: u8) -> (u32, u32) {
        (view_hori_origin as u32, view_vert_origin.saturating_sub(view_vert_offset) as u32)
    }

    /// Whether the viewport lies inside the visible screen (`screen_width`×`screen_height`),
    /// so every refresh rectangle stays within the EPDC's bounds.
    pub fn fits_screen(&self, screen_width: u32, screen_height: u32) -> bool {
        self.width > 0
            && self.height > 0
            && self.origin.0.checked_add(self.width).is_some_and(|r| r <= screen_width)
            && self.origin.1.checked_add(self.height).is_some_and(|b| b <= screen_height)
    }

    /// The bytes the mapping must hold for every viewport pixel, or `None`
    /// when the viewport doesn't fit in a row.
    pub fn required_len(&self) -> Option<usize> {
        let bytes = self.format.bytes();
        let (x0, y0) = (self.origin.0 as usize, self.origin.1 as usize);
        let row_end = (x0 + self.width as usize) * bytes;
        (row_end <= self.stride && self.height > 0).then(|| (y0 + self.height as usize - 1) * self.stride + row_end)
    }

    fn offset(&self) -> usize {
        self.origin.1 as usize * self.stride + self.origin.0 as usize * self.format.bytes()
    }
}

pub struct Writer {
    layout: Layout,
    /// The landscape transpose's bands, kept between frames.
    scratch: RotateScratch,
    /// `check`'s canvas pixels of one strip and the panel row they make,
    /// kept between checks.
    strip: Canvas,
    expected: Vec<u8>,
}

impl Writer {
    pub fn new(layout: Layout) -> Self {
        Self {
            layout,
            scratch: RotateScratch::default(),
            strip: Canvas::with_mode(1, 1, ColorMode::Gray8),
            expected: Vec::new(),
        }
    }

    pub fn inverted(&self) -> bool {
        self.layout.inverted
    }

    pub fn set_inverted(&mut self, inverted: bool) {
        self.layout.inverted = inverted;
    }

    pub fn required_len(&self) -> Option<usize> {
        self.layout.required_len()
    }

    /// Copies `rect` of `canvas` (drawn in `orientation`) into `fb`, the
    /// whole framebuffer mapping, which must be at least
    /// `layout.required_len()` long. Returns the changed panel rectangle in
    /// framebuffer coordinates (viewport origin added), ready to refresh.
    pub fn write(&mut self, canvas: &Canvas, rect: Rect, orientation: Orientation, fb: &mut [u8]) -> Option<Rect> {
        Self::write_in(self.layout, &mut self.scratch, canvas, rect, orientation, fb)
    }

    /// `write` into a framebuffer laid out as `l`.
    fn write_in(
        l: Layout,
        scratch: &mut RotateScratch,
        canvas: &Canvas,
        rect: Rect,
        orientation: Orientation,
        fb: &mut [u8],
    ) -> Option<Rect> {
        let flip = canvas.is_dark() ^ l.inverted;
        let r = match l.format {
            Format::Gray8 => {
                let dst = &mut fb[l.offset()..];
                canvas.copy_gray_oriented(rect, orientation, dst, l.stride, scratch, flip)?
            }
            Format::Rgba32 | Format::Bgra32 => {
                // Rows of whole pixels: FBInk's 32-bit line length is
                // `xres_virtual * 4`.
                debug_assert_eq!(l.stride % 4, 0, "a 32-bit row isn't whole pixels");
                let dst = &mut fb[l.offset()..];
                let swap_rb = l.format == Format::Bgra32;
                canvas.copy_rgba_oriented(rect, orientation, dst, l.stride / 4, scratch, flip, swap_rb)?
            }
        };
        Some(Rect::new(r.x + l.origin.0 as i32, r.y + l.origin.1 as i32, r.w, r.h))
    }

    /// Compares evenly spaced panel rows of `fb` with what `write` puts there
    /// for `canvas`.
    pub fn check(&mut self, canvas: &Canvas, orientation: Orientation, fb: &[u8]) -> FrameCheck {
        let l = self.layout;
        // Each strip is written as a one-row panel: the canvas pixels it
        // shows, cropped, held in the same orientation.
        let row_bytes = l.width as usize * l.format.bytes();
        let one_row = Layout { stride: row_bytes, origin: (0, 0), height: 1, ..l };
        self.expected.resize(row_bytes, 0);
        let mut check = FrameCheck { strips: 0, changed: 0, rows: (0, 0) };
        let (cw, ch) = (canvas.width() as i32, canvas.height() as i32);
        for i in 0..CHECK_STRIPS.min(l.height) {
            let row = ((2 * i + 1) * l.height / (2 * CHECK_STRIPS.min(l.height))) as i32;
            let rect = orientation.panel_to_canvas(Rect::new(0, row, l.width as i32, 1), cw, ch);
            if rect.intersect(&canvas.bounds()) != Some(rect) {
                continue;
            }
            canvas.crop_into(rect, &mut self.strip);
            let (strip, expected) = (&self.strip, &mut self.expected);
            if Self::write_in(one_row, &mut self.scratch, strip, strip.bounds(), orientation, expected).is_none() {
                continue;
            }
            let start = (l.origin.1 as usize + row as usize) * l.stride + l.origin.0 as usize * l.format.bytes();
            check.strips += 1;
            if fb[start..start + row_bytes] != self.expected[..] {
                check.rows = (if check.changed == 0 { row } else { check.rows.0 }, row);
                check.changed += 1;
            }
        }
        check
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: u32 = 6;
    const H: u32 = 4;

    /// A portrait canvas whose pixel (x, y) is `10 * y + x`.
    fn canvas(orientation: Orientation) -> Canvas {
        let (w, h) = orientation.screen_size(W, H);
        let mut c = Canvas::new(w, h);
        let pixels: Vec<u8> = (0..h).flat_map(|y| (0..w).map(move |x| (10 * y + x) as u8)).collect();
        c.blit_gray(Rect::new(0, 0, w as i32, h as i32), &pixels, w as usize);
        c
    }

    /// The canvas pixel that panel pixel (x, y) shows (the landscape canvas
    /// is H wide and W tall).
    fn canvas_pixel(orientation: Orientation, x: u32, y: u32) -> (u32, u32) {
        match orientation {
            Orientation::Portrait => (x, y),
            Orientation::Landscape => (H - 1 - y, x),
            Orientation::PortraitFlipped => (W - 1 - x, H - 1 - y),
            Orientation::LandscapeFlipped => (y, W - 1 - x),
        }
    }

    fn layout(format: Format, origin: (u32, u32), inverted: bool) -> Layout {
        // Two spare pixels at the end of every row, like a padded stride.
        let stride = (origin.0 + W + 2) as usize * format.bytes();
        Layout { format, stride, origin, width: W, height: H, inverted }
    }

    /// The gray value the framebuffer holds for panel pixel (x, y).
    fn gray_at(fb: &[u8], l: &Layout, x: u32, y: u32) -> u8 {
        let i = (l.origin.1 + y) as usize * l.stride + (l.origin.0 + x) as usize * l.format.bytes();
        if matches!(l.format, Format::Rgba32 | Format::Bgra32) {
            assert_eq!(fb[i + 1], fb[i], "gray: equal channels");
            assert_eq!(fb[i + 2], fb[i]);
            assert_eq!(fb[i + 3], 0xff, "opaque");
        }
        fb[i]
    }

    #[test]
    fn pixel_formats_map_to_layouts() {
        for name in ["RGBA", "RGB32"] {
            assert_eq!(Format::from_fbink(32, name), Some(Format::Rgba32), "{name}");
        }
        for name in ["BGRA", "BGR32"] {
            assert_eq!(Format::from_fbink(32, name), Some(Format::Bgra32), "{name}");
        }
        assert_eq!(Format::from_fbink(8, "Y8"), Some(Format::Gray8));
        assert_eq!(Format::from_fbink(8, "UNKNOWN"), Some(Format::Gray8));
        for (bpp, name) in [(16, "RGB565"), (24, "RGB24"), (32, "UNKNOWN"), (4, "Y4")] {
            assert_eq!(Format::from_fbink(bpp, name), None, "{bpp} {name}");
        }
    }

    #[test]
    fn required_len_covers_the_viewport_and_refuses_one_wider_than_a_row() {
        let l = layout(Format::Bgra32, (2, 3), false);
        assert_eq!(l.required_len(), Some((3 + 3) * l.stride + (2 + 6) * 4));
        assert_eq!(Layout { stride: 8 * 4 - 1, ..l }.required_len(), None);
        assert_eq!(Layout { height: 0, ..l }.required_len(), None);
    }

    #[test]
    fn fbink_origin_strips_text_row_offset_and_fits_screen_catches_overflow() {
        // Basic 5 (1072x1448): FBInk adds +4 px row centering onto view_vert_origin;
        // PW5/Oasis/Scribe add +8 px. Physical viewport stays at (0, 0).
        assert_eq!(Layout::fbink_origin(0, 4, 4), (0, 0));
        assert_eq!(Layout::fbink_origin(0, 8, 8), (0, 0));
        // A real hardware bezel viewport keeps its physical origin after stripping the text offset.
        assert_eq!(Layout::fbink_origin(0, 14, 4), (0, 10));

        let basic5 = Layout {
            format: Format::Gray8,
            stride: 1072,
            origin: Layout::fbink_origin(0, 4, 4),
            width: 1072,
            height: 1448,
            inverted: false,
        };
        assert!(basic5.fits_screen(1072, 1448));

        // Shifting by the unstripped +4 px offset overflows the visible 1448 px screen
        // even though it still fits inside a double-buffered 1072x2896 mapping.
        let shifted = Layout { origin: (0, 4), ..basic5 };
        assert!(shifted.required_len().unwrap() < 1072 * 2896);
        assert!(!shifted.fits_screen(1072, 1448));
        assert!(!Layout { origin: (1, 0), ..basic5 }.fits_screen(1072, 1448));
        assert!(!Layout { width: 0, ..basic5 }.fits_screen(1072, 1448));
    }

    #[test]
    fn every_format_origin_and_orientation_lands_each_pixel_in_its_place() {
        for format in [Format::Gray8, Format::Rgba32, Format::Bgra32] {
            for origin in [(0, 0), (3, 2)] {
                for inverted in [false, true] {
                    for dark in [false, true] {
                        for orientation in Orientation::ALL {
                            let l = layout(format, origin, inverted);
                            let mut fb = vec![0x55u8; l.required_len().unwrap() + 7];
                            let mut c = canvas(orientation);
                            c.set_dark(dark);
                            let mut writer = Writer::new(l);
                            let changed = writer.write(&c, c.bounds(), orientation, &mut fb);
                            let what = format!("{format:?} {origin:?} inverted={inverted} dark={dark} {orientation:?}");
                            assert_eq!(
                                changed,
                                Some(Rect::new(origin.0 as i32, origin.1 as i32, W as i32, H as i32)),
                                "{what}"
                            );
                            let flip = dark ^ inverted;
                            for y in 0..H {
                                for x in 0..W {
                                    // The canvas pixel panel pixel (x, y) shows.
                                    let (cx, cy) = canvas_pixel(orientation, x, y);
                                    let want = (10 * cy + cx) as u8;
                                    let want = if flip { !want } else { want };
                                    assert_eq!(gray_at(&fb, &l, x, y), want, "{what} at ({x}, {y})");
                                }
                            }
                            // A check finds exactly the rows something else drew over.
                            assert_eq!(writer.check(&c, orientation, &fb).changed, 0, "{what}");
                            let drawn_over = fb.clone();
                            for y in 1..3 {
                                let i =
                                    (origin.1 + y) as usize * l.stride + (origin.0 + W - 1) as usize * format.bytes();
                                fb[i] ^= 0x40;
                            }
                            let check = writer.check(&c, orientation, &fb);
                            assert_eq!((check.strips, check.changed, check.rows), (H, 2, (1, 2)), "{what}");
                            fb = drawn_over;
                            // Nothing outside the viewport is touched.
                            let bytes = format.bytes();
                            for (i, &v) in fb.iter().enumerate() {
                                let (row, col) = (i / l.stride, i % l.stride);
                                let inside = (origin.1 as usize..(origin.1 + H) as usize).contains(&row)
                                    && (origin.0 as usize * bytes..(origin.0 + W) as usize * bytes).contains(&col);
                                if !inside {
                                    assert_eq!(v, 0x55, "{what}: byte {i} outside the viewport");
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_partial_update_writes_only_its_rectangle() {
        let rect = Rect::new(0, 1, 3, 2);
        // The panel rectangle it lands on, before the viewport origin.
        let panel = [
            (Orientation::Portrait, Rect::new(0, 1, 3, 2)),
            (Orientation::Landscape, Rect::new(1, 1, 2, 3)),
            (Orientation::PortraitFlipped, Rect::new(3, 1, 3, 2)),
            (Orientation::LandscapeFlipped, Rect::new(3, 0, 2, 3)),
        ];
        for format in [Format::Gray8, Format::Rgba32, Format::Bgra32] {
            for (orientation, want) in panel {
                let what = format!("{format:?} {orientation:?}");
                let l = layout(format, (1, 1), false);
                let mut fb = vec![0u8; l.required_len().unwrap()];
                let c = canvas(orientation);
                let mut writer = Writer::new(l);
                let changed = writer.write(&c, rect, orientation, &mut fb);
                assert_eq!(changed, Some(Rect::new(want.x + 1, want.y + 1, want.w, want.h)), "{what}");
                for y in 0..H {
                    for x in 0..W {
                        let (cx, cy) = canvas_pixel(orientation, x, y);
                        let i = (1 + y) as usize * l.stride + (1 + x) as usize * format.bytes();
                        if rect.contains(crate::geom::Point::new(cx as i32, cy as i32)) {
                            assert_eq!(gray_at(&fb, &l, x, y), (10 * cy + cx) as u8, "{what} ({x}, {y})");
                        } else {
                            assert_eq!(fb[i], 0, "{what} ({x}, {y}) untouched");
                        }
                    }
                }
                // Off the panel: nothing to refresh.
                assert_eq!(writer.write(&c, Rect::new(50, 50, 4, 4), orientation, &mut fb), None);
            }
        }
    }

    #[test]
    fn color_canvas_swizzles_channels_for_rgba32_and_bgra32() {
        use crate::gfx::{ColorMode, luma};
        for format in [Format::Gray8, Format::Rgba32, Format::Bgra32] {
            for inverted in [false, true] {
                for dark in [false, true] {
                    for orientation in Orientation::ALL {
                        let (cw, ch) = orientation.screen_size(W, H);
                        let mut c = Canvas::with_mode(cw, ch, ColorMode::Color32);
                        c.set_dark(dark);
                        let mut rgba = Vec::with_capacity((cw * ch * 4) as usize);
                        for y in 0..ch {
                            for x in 0..cw {
                                rgba.extend_from_slice(&[(10 + x * 20) as u8, (100 + y * 15) as u8, 230, 255]);
                            }
                        }
                        c.set_rgba(&rgba);
                        let l = layout(format, (2, 1), inverted);
                        let mut fb = vec![0x44u8; l.required_len().unwrap()];
                        let mut writer = Writer::new(l);
                        let changed = writer.write(&c, c.bounds(), orientation, &mut fb);
                        assert_eq!(changed, Some(Rect::new(2, 1, W as i32, H as i32)));
                        let inv = if dark ^ inverted { 0xff } else { 0 };
                        for y in 0..H {
                            for x in 0..W {
                                let (cx, cy) = canvas_pixel(orientation, x, y);
                                let (r0, g0, b0) = ((10 + cx * 20) as u8, (100 + cy * 15) as u8, 230u8);
                                let i = (1 + y) as usize * l.stride + (2 + x) as usize * format.bytes();
                                match format {
                                    Format::Gray8 => {
                                        assert_eq!(
                                            fb[i],
                                            luma(r0, g0, b0) ^ inv,
                                            "{format:?} inverted={inverted} dark={dark} {orientation:?} at ({x}, {y})"
                                        );
                                    }
                                    Format::Rgba32 | Format::Bgra32 => {
                                        let (r, g, b) = (r0 ^ inv, g0 ^ inv, b0 ^ inv);
                                        let want = match format {
                                            Format::Rgba32 => [r, g, b, 0xff],
                                            Format::Bgra32 => [b, g, r, 0xff],
                                            Format::Gray8 => unreachable!(),
                                        };
                                        assert_eq!(
                                            &fb[i..i + 4],
                                            &want,
                                            "{format:?} inverted={inverted} dark={dark} {orientation:?} at ({x}, {y})"
                                        );
                                    }
                                }
                            }
                        }
                        assert_eq!(writer.check(&c, orientation, &fb).changed, 0);
                    }
                }
            }
        }
    }

    #[test]
    fn set_inverted_updates_write_and_check_polarity() {
        for format in [Format::Gray8, Format::Rgba32, Format::Bgra32] {
            let l = layout(format, (1, 1), false);
            let mut fb = vec![0u8; l.required_len().unwrap()];
            let mut c = canvas(Orientation::Portrait);
            c.set_dark(true);
            let mut writer = Writer::new(l);
            assert!(!writer.inverted());
            assert!(writer.required_len().is_some());

            writer.write(&c, c.bounds(), Orientation::Portrait, &mut fb);
            assert_eq!(writer.check(&c, Orientation::Portrait, &fb).changed, 0);

            writer.set_inverted(true);
            assert!(writer.inverted());
            assert_eq!(writer.check(&c, Orientation::Portrait, &fb).changed, H, "{format:?}");
            writer.write(&c, c.bounds(), Orientation::Portrait, &mut fb);
            assert_eq!(writer.check(&c, Orientation::Portrait, &fb).changed, 0);
            assert_eq!(gray_at(&fb, &l, 0, 0), 0);
        }
    }
}
