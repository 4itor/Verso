//! Temporary mid-page reading mark: a dot in the left or right margin placed by
//! long-pressing the margin, snapped to the optical middle of the nearest text
//! line from the rendered page pixels, optionally dragged while holding,
//! toggled off by long-pressing the same line, and auto-cleared on page turn.
use super::*;
use crate::geom::Point;
use crate::gfx::ColorMode;
use crate::page_layout::{PageGeometry, PageLayout};
use crate::store::{MarginSide, ReadingMark};

/// Dot radius in millimetres (~2.2 mm diameter at 300 DPI).
const DOT_RADIUS_MM: f32 = 1.1;
/// Maximum distance from the text column to the dot centre, so wide margins
/// keep the dot close to the text rather than floating near the screen edge.
const DOT_TEXT_GAP_MM: f32 = 3.5;
/// Fallback vertical hit slop for toggling off an unsnapped dot (blank/image pages).
const TOGGLE_HIT_MM: f32 = 4.5;
/// Minimum luminance difference from the page background to count as text ink.
const INK_DELTA: u8 = 64;
/// Minimum ink band height to count as a text line (filters out isolated specks/accents).
const MIN_LINE_MM: f32 = 0.8;
/// Maximum ink band height to count as a text line (skips illustrations/images).
const MAX_LINE_MM: f32 = 18.0;
/// Maximum distance from touch `y` to snap to a text line (keeps touches beside
/// tall skipped illustrations from jumping far away).
const MAX_SNAP_MM: f32 = 15.0;
/// Horizontal pixel sampling interval when scanning rows for text ink.
const SAMPLE_STEP_MM: f32 = 0.25;

#[derive(Clone, Copy, Debug)]
struct MarkTouch {
    side: MarginSide,
    dragging: bool,
    /// The press removed the mark: the rest of the touch leaves it removed,
    /// since a held finger always jitters a little.
    removed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct LinesKey {
    generation: u64,
    number: usize,
    part: usize,
    side: i32,
    top: i32,
    bottom: i32,
    /// The page (of two side by side) and column count the lines were
    /// scanned from: the other page's lines must not snap this side's dot.
    margin: MarginSide,
    columns: u32,
}

#[derive(Default)]
pub(super) struct ReadingMarkState {
    pub mark: Option<ReadingMark>,
    touch: Option<MarkTouch>,
    /// True after a drag moved the mark; flushed on release or sleep/close.
    dirty: bool,
    /// Cached line-center `y` coordinates for the page currently being marked.
    lines_cache: Option<(LinesKey, Vec<i32>)>,
}

impl ReadingMarkState {
    /// A margin touch is under way or a drag is still unsaved.
    pub fn active(&self) -> bool {
        self.touch.is_some() || self.dirty
    }

    /// Clears any active mark and persists the removal if one was set.
    pub fn clear(&mut self, persistence: &Writer) {
        self.touch = None;
        self.dirty = false;
        self.lines_cache = None;
        if self.mark.take().is_some() {
            persistence.save_reading_mark(None);
        }
    }

    /// Ends an active touch on sleep/close/quit and flushes any unsaved drag.
    pub fn stop_pending(&mut self, persistence: &Writer) {
        self.touch = None;
        self.lines_cache = None;
        if std::mem::take(&mut self.dirty) {
            persistence.save_reading_mark(self.mark.clone());
        }
    }

    /// Snaps `raw_y` to the optical vertical center of the nearest text line on
    /// `page`, caching the page's line centers while a gesture is active.
    /// Returns `(y, snapped)`.
    #[allow(clippy::too_many_arguments)]
    fn snap_y(
        &mut self,
        raw_y: i32,
        page: &Page,
        screen: Rect,
        geometry: &PageGeometry,
        t: &Theme,
        margin: MarginSide,
        columns: u32,
        font_px: i32,
    ) -> (i32, bool) {
        let key = LinesKey {
            generation: page.generation,
            number: page.number,
            part: page.part,
            side: geometry.side,
            top: geometry.top,
            bottom: geometry.bottom,
            margin,
            columns,
        };
        let needs_scan = self.lines_cache.as_ref().is_none_or(|(k, _)| *k != key);
        if needs_scan {
            let scan = text_scan_range(screen, geometry, margin, columns, font_px);
            let lines = detect_line_centers(page, screen, geometry, t, scan);
            self.lines_cache = Some((key, lines));
        }
        let lines = &self.lines_cache.as_ref().expect("populated above").1;
        snap_to_nearest_line(raw_y, lines, t.mm(MAX_SNAP_MM))
    }

    /// Handles a touch continuation (`Move`, `End`, `Cancel`) while a margin
    /// long-press is active, and clears stale touch state on a fresh `Down`.
    /// Returns `true` when the gesture was consumed.
    #[allow(clippy::too_many_arguments)]
    pub fn handle_active_touch(
        &mut self,
        g: &Gesture,
        screen: Rect,
        geometry: &PageGeometry,
        page: Option<&Page>,
        persistence: &Writer,
        cx: &mut EventCx,
        columns: u32,
        font_px: i32,
    ) -> bool {
        if matches!(g, Gesture::Down(_)) {
            self.stop_pending(persistence);
            return false;
        }
        let Some(mut touch) = self.touch else {
            return false;
        };
        match *g {
            Gesture::Move(p) if !touch.removed => {
                if let Some(page) = page {
                    let (y, _) = self.snap_y(p.y, page, screen, geometry, cx.theme, touch.side, columns, font_px);
                    let y_bp = y_to_bp(y, screen, geometry);
                    let moved = self.mark.as_ref().is_none_or(|m| m.side != touch.side || m.y_bp != y_bp);
                    if moved {
                        self.mark = Some(ReadingMark { side: touch.side, y_bp, page_position: page.position.clone() });
                        touch.dragging = true;
                        self.touch = Some(touch);
                        self.dirty = true;
                        cx.redraw();
                    }
                }
            }
            // The drag's Fast trail gets its Ui pass from the app's fast debt
            // when the finger lifts; nothing to redraw here.
            Gesture::End(_) | Gesture::Cancel(_) => {
                self.touch = None;
                self.lines_cache = None;
                if std::mem::take(&mut self.dirty) {
                    persistence.save_reading_mark(self.mark.clone());
                }
            }
            _ => {}
        }
        true
    }

    /// Handles a `Gesture::LongPress` over a bare page. Returns `true` when
    /// the point fell in the left or right margin and placed or removed a mark.
    #[allow(clippy::too_many_arguments)]
    pub fn long_press(
        &mut self,
        p: Point,
        screen: Rect,
        geometry: &PageGeometry,
        page: &Page,
        persistence: &Writer,
        cx: &mut EventCx,
        columns: u32,
        font_px: i32,
    ) -> bool {
        let Some(side) = margin_side(p, screen, geometry) else {
            return false;
        };
        let (y, snapped) = self.snap_y(p.y, page, screen, geometry, cx.theme, side, columns, font_px);
        let hit_existing = self.mark.as_ref().is_some_and(|m| {
            m.page_position == page.position && m.side == side && {
                let c = dot_center(m, screen, geometry, cx.theme);
                let tol = if snapped { 2 } else { cx.theme.mm(TOGGLE_HIT_MM) };
                (y - c.y).abs() <= tol
            }
        });
        if hit_existing {
            self.mark = None;
        } else {
            let y_bp = y_to_bp(y, screen, geometry);
            self.mark = Some(ReadingMark { side, y_bp, page_position: page.position.clone() });
        }
        self.touch = Some(MarkTouch { side, dragging: false, removed: hit_existing });
        self.dirty = false;
        persistence.save_reading_mark(self.mark.clone());
        cx.redraw();
        true
    }

    /// Draws the margin dot when the current page matches its saved position.
    pub fn draw(&self, cx: &mut DrawCx, screen: Rect, geometry: &PageGeometry, page_position: &Position) {
        if let Some(mark) = &self.mark
            && mark.page_position == *page_position
        {
            let t = cx.theme;
            let radius = dot_radius(t);
            let center = dot_center(mark, screen, geometry, t);
            cx.canvas.fill_circle(center.x as f32, center.y as f32, radius as f32, INK);
        }
        if let Some(touch) = self.touch
            && touch.dragging
        {
            let strip = margin_strip(touch.side, screen, geometry);
            cx.hint(strip, RefreshMode::Fast);
        }
    }
}

/// The horizontal span to scan for lines on `margin`'s side: the whole
/// text column, or with two pages per screen only that page's column
/// (the gutter between them is `PageLayout::two_page_gutter`).
pub(super) fn text_scan_range(
    screen: Rect,
    geometry: &PageGeometry,
    margin: MarginSide,
    columns: u32,
    font_px: i32,
) -> (i32, i32) {
    let (x0, x1) = (geometry.side, screen.w - geometry.side);
    if columns < 2 {
        return (x0, x1);
    }
    let mid = screen.w / 2;
    let half_gutter = PageLayout::two_page_gutter(geometry.side, font_px) / 2;
    match margin {
        MarginSide::Left => (x0, (mid - half_gutter).max(x0)),
        MarginSide::Right => ((mid + half_gutter).min(x1), x1),
    }
}

/// Finds the ink-weighted vertical centers of text lines inside `scan`
/// (one page's text column) from its already-rendered pixel buffer.
pub(super) fn detect_line_centers(
    page: &Page,
    screen: Rect,
    geometry: &PageGeometry,
    t: &Theme,
    scan: (i32, i32),
) -> Vec<i32> {
    let w = screen.w.max(0) as usize;
    let h = screen.h.max(0) as usize;
    let bpp = match page.color {
        ColorMode::Gray8 => 1,
        ColorMode::Color32 => 4,
    };
    if w == 0 || h == 0 || page.pixels.len() != w * h * bpp {
        return Vec::new();
    }
    let top = geometry.top.clamp(0, screen.h) as usize;
    let bottom = (screen.h - geometry.bottom).clamp(geometry.top, screen.h) as usize;
    let x0 = scan.0.clamp(0, screen.w) as usize;
    let x1 = scan.1.clamp(0, screen.w) as usize;
    if bottom <= top || x1 <= x0 {
        return Vec::new();
    }

    let luma = |x: usize, y: usize| -> u8 {
        let idx = (y * w + x) * bpp;
        match page.color {
            ColorMode::Gray8 => page.pixels[idx],
            ColorMode::Color32 => {
                let r = u32::from(page.pixels[idx]);
                let g = u32::from(page.pixels[idx + 1]);
                let b = u32::from(page.pixels[idx + 2]);
                ((r * 77 + g * 150 + b * 29) >> 8) as u8
            }
        }
    };

    // Sample the left margin at five heights to determine page background luminance.
    let margin_x = (geometry.side / 2).clamp(0, screen.w - 1) as usize;
    let mut bg_samples = [255u8; 5];
    for (i, sample) in bg_samples.iter_mut().enumerate() {
        let sy = top + (bottom - top) * (i + 1) / 6;
        *sample = luma(margin_x, sy.min(h - 1));
    }
    bg_samples.sort_unstable();
    let bg = bg_samples[2];

    let step = t.mm(SAMPLE_STEP_MM).max(1) as usize;
    let min_h = t.mm(MIN_LINE_MM).max(3) as usize;
    let max_h = t.mm(MAX_LINE_MM).max(min_h as i32 + 1) as usize;

    let mut centers = Vec::new();
    let mut band_start: Option<usize> = None;
    let mut sum_wy: u64 = 0;
    let mut sum_w: u64 = 0;

    let finish_band = |start: usize, end: usize, wy: u64, sw: u64, out: &mut Vec<i32>| {
        let height = end - start + 1;
        if height >= min_h && height <= max_h && sw > 0 {
            out.push(((wy + sw / 2) / sw) as i32);
        }
    };

    for y in top..bottom {
        let mut row_w: u64 = 0;
        let mut hits: u32 = 0;
        let mut x = x0;
        while x < x1 {
            let d = bg.abs_diff(luma(x, y));
            if d > INK_DELTA {
                row_w += u64::from(d);
                hits += 1;
            }
            x += step;
        }
        // Require at least two sampled ink hits so stray 1 px specks don't bridge lines.
        if hits >= 2 {
            if band_start.is_none() {
                band_start = Some(y);
                sum_wy = 0;
                sum_w = 0;
            }
            sum_wy += row_w * (y as u64);
            sum_w += row_w;
        } else if let Some(start) = band_start.take() {
            finish_band(start, y - 1, sum_wy, sum_w, &mut centers);
        }
    }
    if let Some(start) = band_start.take() {
        finish_band(start, bottom - 1, sum_wy, sum_w, &mut centers);
    }
    centers
}

fn snap_to_nearest_line(raw_y: i32, lines: &[i32], max_snap: i32) -> (i32, bool) {
    let best = match lines.binary_search(&raw_y) {
        Ok(i) => Some(lines[i]),
        Err(i) => {
            let before = i.checked_sub(1).map(|j| lines[j]);
            let after = lines.get(i).copied();
            match (before, after) {
                (Some(a), Some(b)) => Some(if (raw_y - a).abs() <= (b - raw_y).abs() { a } else { b }),
                (Some(a), None) => Some(a),
                (None, Some(b)) => Some(b),
                (None, None) => None,
            }
        }
    };
    match best {
        Some(line_y) if (line_y - raw_y).abs() <= max_snap => (line_y, true),
        _ => (raw_y, false),
    }
}

pub(super) fn dot_radius(t: &Theme) -> i32 {
    t.mm(DOT_RADIUS_MM).max(3)
}

pub(super) fn margin_side(p: Point, screen: Rect, geometry: &PageGeometry) -> Option<MarginSide> {
    let bottom = screen.h - geometry.bottom;
    if p.y < geometry.top || p.y > bottom || geometry.side <= 0 {
        return None;
    }
    if p.x < geometry.side {
        Some(MarginSide::Left)
    } else if p.x >= screen.w - geometry.side {
        Some(MarginSide::Right)
    } else {
        None
    }
}

fn margin_strip(side: MarginSide, screen: Rect, geometry: &PageGeometry) -> Rect {
    let h = (screen.h - geometry.top - geometry.bottom).max(0);
    let x = match side {
        MarginSide::Left => 0,
        MarginSide::Right => (screen.w - geometry.side).max(0),
    };
    Rect::new(x, geometry.top, geometry.side.max(0), h)
}

pub(super) fn y_to_bp(y: i32, screen: Rect, geometry: &PageGeometry) -> u16 {
    let top = geometry.top;
    let height = (screen.h - geometry.bottom - top).max(1);
    let clamped = (y - top).clamp(0, height);
    ((clamped as f32 / height as f32) * 10_000.0).round() as u16
}

pub(super) fn dot_center(mark: &ReadingMark, screen: Rect, geometry: &PageGeometry, t: &Theme) -> Point {
    let radius = dot_radius(t);
    let offset = (geometry.side / 2).min(t.mm(DOT_TEXT_GAP_MM));
    let x = match mark.side {
        MarginSide::Left => (geometry.side - offset).max(radius + 2),
        MarginSide::Right => (screen.w - geometry.side + offset).min(screen.w - radius - 2),
    };
    let top = geometry.top;
    let bottom = screen.h - geometry.bottom;
    let height = (bottom - top).max(1);
    let raw_y = top + ((mark.y_bp.min(10_000) as f32 / 10_000.0) * height as f32).round() as i32;
    let max_y = (bottom - radius).max(top + radius);
    let y = raw_y.clamp(top + radius, max_y);
    Point::new(x, y)
}

impl Reader {
    /// Restores the book's saved temporary reading mark on open.
    pub fn reading_mark(&mut self, mark: Option<ReadingMark>) {
        self.reading_mark.mark = mark;
    }

    pub(super) fn clear_reading_mark(&mut self) {
        self.reading_mark.clear(&self.persistence);
    }

    pub(super) fn reading_mark_touch(&mut self, g: &Gesture, cx: &mut EventCx) -> bool {
        if !self.reading_mark.active() {
            return false;
        }
        let geometry = self.page_geometry(cx.theme.dpi);
        let page = self.shown.as_deref().filter(|p| p.dark == self.dark);
        self.reading_mark.handle_active_touch(
            g,
            self.screen,
            &geometry,
            page,
            &self.persistence,
            cx,
            self.columns(),
            self.font_px(),
        )
    }

    pub(super) fn margin_long_press(&mut self, p: Point, cx: &mut EventCx) -> bool {
        if self.layout.busy() {
            return false;
        }
        let Some(page) = self.shown.as_deref().filter(|p| p.dark == self.dark) else {
            return false;
        };
        let geometry = self.page_geometry(cx.theme.dpi);
        self.reading_mark.long_press(
            p,
            self.screen,
            &geometry,
            page,
            &self.persistence,
            cx,
            self.columns(),
            self.font_px(),
        )
    }
}
