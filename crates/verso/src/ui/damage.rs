//! Finding what changed on screen, and how to refresh it.
//!
//! Screens redraw everything into the canvas; this module compares the new
//! frame with the previous one in small tiles, groups the changed tiles into
//! rectangles, and gives each rectangle a refresh mode:
//! - widgets *hint* modes for areas they know about (a pressed button says
//!   "this rect, `Fast`"); a changed tile takes the strongest hint it overlaps,
//!   or the screen's default if nobody hinted it.
//! - screens can also *force* a refresh of an area even if nothing changed
//!   there (a periodic full flash, a redraw after wake).
//! - changed tiles that come out `Fast` (`WFM_DU`) are made black and white
//!   where they changed before they are sent and remembered: on i.MX panels
//!   `DU` leaves a pixel heading for a gray as it was while the controller
//!   still records the gray, so a later grayscale refresh would find nothing
//!   to fix. Binarized, the glass, the controller and the baseline agree, and
//!   the first non-`Fast` frame finds the grays changed and refreshes them.

use crate::geom::Rect;
use crate::gfx::Canvas;
use crate::platform::{RefreshMode, Update};

/// Tile size in pixels. Small enough not to refresh much more than changed,
/// big enough to keep the comparison and the rectangle count cheap.
pub const TILE: i32 = 16;

/// Pixel ranges `(start, end)` of a line.
type Spans = [(usize, usize)];

/// Which tiles changed between two frames.
#[derive(Default)]
pub struct Tiles {
    pub cols: i32,
    pub rows: i32,
    pub dirty: Vec<bool>,
}

impl Tiles {
    /// No tile changed, over `bounds`.
    #[cfg(test)]
    pub fn clean(bounds: Rect) -> Self {
        let (cols, rows) = ((bounds.w + TILE - 1) / TILE, (bounds.h + TILE - 1) / TILE);
        Self { cols, rows, dirty: vec![false; (cols * rows) as usize] }
    }

    fn tile_rect(&self, col: i32, row: i32) -> Rect {
        Rect::new(col * TILE, row * TILE, TILE, TILE)
    }

    #[cfg(test)]
    pub fn any(&self) -> bool {
        self.dirty.iter().any(|&d| d)
    }
}

/// Keeps a copy of the last frame sent to the screen, stored like the
/// canvas: 1 byte per pixel on a gray canvas, 4 on a color one.
pub struct FrameDiff {
    width: i32,
    height: i32,
    /// Bytes per pixel of `prev` and the canvas.
    bpp: usize,
    /// Empty until the first partial frame: startup and page turns are
    /// full-screen frames that never read it (2 MiB, 8 MiB on color).
    prev: Vec<u8>,
    /// True when the last presented frame bypassed tile diffing and `canvas`
    /// itself still holds that baseline, avoiding a full-buffer copy into
    /// `prev` across back-to-back full-screen frames (e.g. page turns).
    canvas_is_baseline: bool,
    /// Scratch kept between frames by `present`.
    tiles: Tiles,
    planner: Planner,
    #[cfg(test)]
    full_copies: usize,
}

impl FrameDiff {
    /// Takes `canvas` as the baseline, copied into `prev` only when a
    /// partial frame first needs it (`sync_baseline`).
    pub fn new(canvas: &Canvas) -> Self {
        Self {
            width: canvas.width() as i32,
            height: canvas.height() as i32,
            bpp: canvas.bytes_per_pixel(),
            prev: Vec::new(),
            canvas_is_baseline: true,
            tiles: Tiles::default(),
            planner: Planner::default(),
            #[cfg(test)]
            full_copies: 0,
        }
    }

    /// Synchronizes the baseline after a known full-screen update, without
    /// comparing tiles. Store exactly the pixels sent to the panel.
    pub fn commit_full(&mut self, canvas: &Canvas) {
        debug_assert_eq!(canvas.bytes_per_pixel(), self.bpp, "the canvas changed mode");
        if self.prev.is_empty() {
            self.prev = canvas.raw().to_vec();
        } else {
            canvas.copy_raw(canvas.bounds(), &mut self.prev);
        }
        self.canvas_is_baseline = false;
        #[cfg(test)]
        {
            self.full_copies += 1;
        }
    }

    /// Records that `canvas` now holds the last presented full-screen frame,
    /// deferring the copy into `prev` until a partial frame needs to diff
    /// against it.
    pub fn mark_canvas_as_baseline(&mut self) {
        self.canvas_is_baseline = true;
    }

    /// Materializes a deferred baseline into `prev` before a partial frame
    /// mutates `canvas`. No-op when `prev` is already current.
    pub fn sync_baseline(&mut self, canvas: &Canvas) {
        if self.canvas_is_baseline {
            self.commit_full(canvas);
        }
    }

    #[cfg(test)]
    pub fn is_baseline_deferred(&self) -> bool {
        self.canvas_is_baseline
    }

    #[cfg(test)]
    pub fn full_copies(&self) -> usize {
        self.full_copies
    }

    /// Compares `canvas` with the last committed frame.
    #[cfg(test)]
    pub fn changed(&mut self, canvas: &Canvas) -> Tiles {
        self.changed_outside(canvas, &[])
    }

    /// Compares `canvas` with the last committed frame everywhere except
    /// inside `skip`, and commits `skip` unconditionally. For areas that are
    /// sent to the panel anyway (a forced refresh of `Ui` or stronger), so comparing
    /// them is wasted reading. Tiles straddling a skipped edge are still
    /// marked if their outside part changed.
    #[cfg(test)]
    pub fn changed_outside(&mut self, canvas: &Canvas, skip: &[Rect]) -> Tiles {
        let mut tiles = Tiles::clean(canvas.bounds());
        self.compare(canvas, skip, &mut tiles);
        tiles
    }

    /// Finds what changed in `canvas` since the last frame (outside `skip`,
    /// as in `changed_outside`), makes its `Fast` tiles black and white
    /// (`binarize_fast`), remembers the frame, and returns the screen updates
    /// to send (`plan`). The tile map and the planner's lists are kept for
    /// the next frame.
    pub fn present(
        &mut self,
        canvas: &mut Canvas,
        skip: &[Rect],
        hints: &[Update],
        default: RefreshMode,
        forced: &[Update],
    ) -> Vec<Update> {
        let mut tiles = std::mem::take(&mut self.tiles);
        self.compare(canvas, skip, &mut tiles);
        let mut planner = std::mem::take(&mut self.planner);
        planner.tile_modes(&tiles, hints, default);
        self.binarize_fast(canvas, &mut tiles, &mut planner.modes, hints, default);
        let updates = planner.updates(&tiles, canvas.bounds(), forced);
        self.commit(canvas, &tiles);
        (self.tiles, self.planner) = (tiles, planner);
        updates
    }

    /// Tile comparison outside `skip` into `tiles`, copying the skipped
    /// pixels (clipped to the canvas) into the baseline in the same pass while
    /// their rows are in cache.
    fn compare(&mut self, canvas: &Canvas, skip: &[Rect], tiles: &mut Tiles) {
        debug_assert_eq!(canvas.bytes_per_pixel(), self.bpp, "the canvas changed mode");
        debug_assert!(!self.canvas_is_baseline, "sync_baseline must be called before mutating canvas for a diff");
        let bounds = canvas.bounds();
        let skip: Vec<Rect> = skip.iter().filter_map(|r| r.intersect(&bounds)).collect();
        let cur = canvas.raw();
        // Spans below are in pixels; `bpp` turns them into bytes (1 on a
        // gray canvas, so its loop is the same as ever).
        let bpp = self.bpp;
        let width = self.width as usize;
        let stride = width * bpp;
        let (cols, rows) = ((self.width + TILE - 1) / TILE, (self.height + TILE - 1) / TILE);
        tiles.cols = cols;
        tiles.rows = rows;
        tiles.dirty.clear();
        tiles.dirty.resize((cols * rows) as usize, false);
        // With nothing skipped, a line is one span outside.
        let whole_line = [(0, width)];
        for (row, tiles) in tiles.dirty.chunks_mut(cols as usize).enumerate() {
            let y0 = row * TILE as usize;
            let y1 = (y0 + TILE as usize).min(self.height as usize);
            let band_skipped = skip.iter().any(|r| (r.y as usize) < y1 && r.bottom() as usize > y0);
            if !band_skipped {
                let band = y0 * stride..y1 * stride;
                if same(&cur[band.clone()], &self.prev[band]) {
                    continue;
                }
            }
            // The parts of a line outside every skipped rect, and the skipped
            // ones (merged). Recomputed per line only in bands where a skipped
            // rect starts or ends.
            let spans_at = |y: usize| {
                let mut taken: Vec<(usize, usize)> = skip
                    .iter()
                    .filter(|r| (r.y as usize) <= y && y < r.bottom() as usize)
                    .map(|r| (r.x as usize, r.right() as usize))
                    .collect();
                taken.sort_unstable();
                let (mut outside, mut merged, mut x) = (Vec::new(), Vec::<(usize, usize)>::new(), 0);
                for (s, e) in taken {
                    if s > x {
                        outside.push((x, s));
                    }
                    match merged.last_mut() {
                        Some(last) if s <= last.1 => last.1 = last.1.max(e),
                        _ => merged.push((s, e)),
                    }
                    x = x.max(e);
                }
                if x < width {
                    outside.push((x, width));
                }
                (outside, merged)
            };
            let uniform = skip.iter().all(|r| {
                let (top, bottom) = (r.y as usize, r.bottom() as usize);
                bottom <= y0 || top >= y1 || (top <= y0 && bottom >= y1)
            });
            let band_spans = if uniform && !skip.is_empty() { spans_at(y0) } else { Default::default() };
            for y in y0..y1 {
                let line = y * stride..(y + 1) * stride;
                let a = &cur[line.clone()];
                let b = &mut self.prev[line];
                let line_spans;
                let (outside, taken): (&Spans, &Spans) = if skip.is_empty() {
                    (&whole_line, &[])
                } else if uniform {
                    (&band_spans.0, &band_spans.1)
                } else {
                    line_spans = spans_at(y);
                    (&line_spans.0, &line_spans.1)
                };
                for &(s, e) in taken {
                    b[s * bpp..e * bpp].copy_from_slice(&a[s * bpp..e * bpp]);
                }
                for &(s, e) in outside {
                    if same(&a[s * bpp..e * bpp], &b[s * bpp..e * bpp]) {
                        continue;
                    }
                    let first = s / TILE as usize;
                    for (col, d) in tiles[first..=(e - 1) / TILE as usize].iter_mut().enumerate() {
                        if !*d {
                            let x0 = ((first + col) * TILE as usize).max(s);
                            let x1 = ((first + col + 1) * TILE as usize).min(e);
                            *d = a[x0 * bpp..x1 * bpp] != b[x0 * bpp..x1 * bpp];
                        }
                    }
                }
            }
        }
    }

    /// Binarizes the changed tiles of `canvas` that resolve to `Fast` (their
    /// `modes` from `Planner::tile_modes`): only their pixels that differ
    /// from the baseline (the others are on the glass already), so a widget
    /// hinting the whole screen `Fast` touches no more than what changed. A
    /// tile that then matches the baseline is no longer changed, so redrawing
    /// a `Fast` scene that already went out black and white sends nothing.
    fn binarize_fast(
        &self,
        canvas: &mut Canvas,
        tiles: &mut Tiles,
        modes: &mut [Option<RefreshMode>],
        hints: &[Update],
        default: RefreshMode,
    ) {
        if default != RefreshMode::Fast && !hints.iter().any(|h| h.mode == RefreshMode::Fast) {
            return;
        }
        for (i, mode) in modes.iter_mut().enumerate() {
            if *mode == Some(RefreshMode::Fast) {
                let (col, row) = (i as i32 % tiles.cols, i as i32 / tiles.cols);
                if !canvas.binarize_changed(tiles.tile_rect(col, row), &self.prev) {
                    tiles.dirty[i] = false;
                    *mode = None;
                }
            }
        }
    }

    /// Remembers the changed tiles of `canvas` as what's now on screen,
    /// one copy per run of changed tiles in a row.
    pub fn commit(&mut self, canvas: &Canvas, tiles: &Tiles) {
        for (row, dirty) in tiles.dirty.chunks(tiles.cols as usize).enumerate() {
            let mut col = 0;
            while col < dirty.len() {
                if !dirty[col] {
                    col += 1;
                    continue;
                }
                let start = col;
                while col < dirty.len() && dirty[col] {
                    col += 1;
                }
                let run = Rect::new(start as i32 * TILE, row as i32 * TILE, (col - start) as i32 * TILE, TILE);
                canvas.copy_raw(run, &mut self.prev);
            }
        }
    }
}

/// Turns changed tiles plus hints and forced refreshes into the list of
/// screen updates to send, for a test (`FrameDiff::present` plans its own).
#[cfg(test)]
pub fn plan(tiles: &Tiles, bounds: Rect, hints: &[Update], default: RefreshMode, forced: &[Update]) -> Vec<Update> {
    let mut planner = Planner::default();
    planner.tile_modes(tiles, hints, default);
    planner.updates(tiles, bounds, forced)
}

/// `plan`'s lists, kept by `FrameDiff` from frame to frame.
#[derive(Default)]
struct Planner {
    /// Each tile's mode, `None` when it didn't change.
    modes: Vec<Option<RefreshMode>>,
    /// Indexes into the updates being built that ended on the previous row,
    /// and on this one.
    open: Vec<usize>,
    next_open: Vec<usize>,
}

impl Planner {
    fn tile_modes(&mut self, tiles: &Tiles, hints: &[Update], default: RefreshMode) {
        self.modes.clear();
        if hints.is_empty() || tiles.cols == 0 {
            self.modes.extend(tiles.dirty.iter().map(|&dirty| dirty.then_some(default)));
            return;
        }
        for (row, dirty) in tiles.dirty.chunks_exact(tiles.cols as usize).enumerate() {
            self.modes.extend(dirty.iter().enumerate().map(|(col, &dirty)| {
                dirty.then(|| tile_mode(tiles.tile_rect(col as i32, row as i32), hints, default))
            }));
        }
    }

    /// The updates for the changed tiles' `modes`, plus `forced`.
    fn updates(&mut self, tiles: &Tiles, bounds: Rect, forced: &[Update]) -> Vec<Update> {
        let modes = &self.modes;
        // Runs of same-mode tiles in each row, grown downwards while the next
        // row has a run with the same columns and mode.
        let mut updates: Vec<Update> = Vec::new();
        self.open.clear();
        for row in 0..tiles.rows {
            self.next_open.clear();
            let mut col = 0;
            while col < tiles.cols {
                let Some(mode) = modes[(row * tiles.cols + col) as usize] else {
                    col += 1;
                    continue;
                };
                let start = col;
                while col < tiles.cols && modes[(row * tiles.cols + col) as usize] == Some(mode) {
                    col += 1;
                }
                let run = Rect::new(start * TILE, row * TILE, (col - start) * TILE, TILE);
                let grown = self.open.iter().copied().find(|&i| {
                    let Update { rect: r, mode: m } = updates[i];
                    m == mode && r.x == run.x && r.w == run.w && r.bottom() == run.y
                });
                match grown {
                    Some(i) => {
                        updates[i].rect.h += TILE;
                        self.next_open.push(i);
                    }
                    None => {
                        updates.push(Update { rect: run, mode });
                        self.next_open.push(updates.len() - 1);
                    }
                }
            }
            std::mem::swap(&mut self.open, &mut self.next_open);
        }

        merge_touching(&mut updates);

        updates.retain_mut(|u| {
            let Some(rect) = u.rect.intersect(&bounds) else { return false };
            u.rect = rect;
            // Skip what a forced refresh of at least the same strength covers anyway.
            !forced.iter().any(|f| f.mode >= u.mode && f.rect.contains_rect(&u.rect))
        });
        add_forced(&mut updates, bounds, forced);
        updates
    }
}

/// The updates of a frame where nothing changed (a kept canvas): only
/// `forced`, as `plan` gives them over a clean tile map.
pub fn plan_forced(bounds: Rect, forced: &[Update]) -> Vec<Update> {
    let mut updates = Vec::new();
    add_forced(&mut updates, bounds, forced);
    updates
}

/// Adds `forced` to the changed areas' `updates` (clipped to `bounds`)
/// and puts flashes last.
fn add_forced(updates: &mut Vec<Update>, bounds: Rect, forced: &[Update]) {
    // Clip forced refreshes and drop any covered by a changed update or another
    // forced refresh of at least the same strength (e.g. a Fast→Ui cleanup
    // inside a changed area or inside a forced Full rect).
    let clipped_forced: Vec<Update> =
        forced.iter().filter_map(|f| f.rect.intersect(&bounds).map(|rect| Update { rect, mode: f.mode })).collect();
    for (i, &u) in clipped_forced.iter().enumerate() {
        let covered_by_changed = updates.iter().any(|other| other.mode >= u.mode && other.rect.contains_rect(&u.rect));
        let covered_by_forced = clipped_forced.iter().enumerate().any(|(j, other)| {
            j != i
                && other.mode >= u.mode
                && other.rect.contains_rect(&u.rect)
                && (other.mode > u.mode || other.rect != u.rect || j < i)
        });
        if !covered_by_changed && !covered_by_forced {
            updates.push(u);
        }
    }
    // Forced refreshes that overlap or touch (a drag's `Fast` debt cleaned up
    // on lift) or a changed area of their mode go out as one refresh.
    merge_touching(updates);
    // Send non-flashing updates before flashing ones so Display::present never
    // blocks on a flash it just started in the same frame.
    updates.sort_by_key(|u| u.mode >= RefreshMode::Clean);
}

/// A changed tile's mode: the strongest hint overlapping it, or `default`.
fn tile_mode(tile: Rect, hints: &[Update], default: RefreshMode) -> RefreshMode {
    hints.iter().filter(|h| h.rect.intersect(&tile).is_some()).map(|h| h.mode).max().unwrap_or(default)
}

/// Merges same-mode rectangles that overlap or share an edge into their
/// bounding box. Fewer, larger refreshes are cheaper on e-ink than many
/// small ones, but rectangles meeting only at a corner stay apart: their box
/// would be mostly unchanged pixels.
fn merge_touching(rects: &mut Vec<Update>) {
    let touch = |a: &Rect, b: &Rect| {
        let (x, y) = (a.x <= b.right() && b.x <= a.right(), a.y <= b.bottom() && b.y <= a.bottom());
        x && y && (a.x < b.right() && b.x < a.right() || a.y < b.bottom() && b.y < a.bottom())
    };
    let mut merged = true;
    while merged {
        merged = false;
        let mut i = 0;
        while i < rects.len() {
            // A grown rectangle may now touch ones already passed: look again.
            let mut j = i + 1;
            while j < rects.len() {
                let (Update { rect: a, mode: ma }, Update { rect: b, mode: mb }) = (rects[i], rects[j]);
                if ma == mb && touch(&a, &b) {
                    rects[i].rect = a.union(&b);
                    rects.swap_remove(j);
                    merged = true;
                    j = i + 1;
                } else {
                    j += 1;
                }
            }
            i += 1;
        }
    }
}

/// `a == b` for equal-length rows of pixels, in 64-byte blocks the
/// compiler turns into NEON on the Kindle. glibc's ARM `memcmp` is
/// several times slower on the long, mostly equal rows tile diffing reads.
fn same(a: &[u8], b: &[u8]) -> bool {
    debug_assert_eq!(a.len(), b.len());
    let ((ca, ra), (cb, rb)) = (a.as_chunks::<64>(), b.as_chunks::<64>());
    for (x, y) in ca.iter().zip(cb) {
        let mut diff = 0u8;
        for i in 0..64 {
            diff |= x[i] ^ y[i];
        }
        if diff != 0 {
            return false;
        }
    }
    ra == rb
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::{Color, ColorMode};
    use RefreshMode::*;

    const W: u32 = 160;
    const H: u32 = 96;

    #[test]
    fn bypassed_pages_synchronize_the_baseline_before_overlay_comparison() {
        let (mut canvas, mut diff) = setup();
        for value in [17, 42] {
            canvas.set_gray(&vec![value; (W * H) as usize]);
            canvas.fill_rect(Rect::new(0, 80, W as i32, 16), 255);
            diff.commit_full(&canvas);
        }
        assert!(!diff.changed(&canvas).any());
        canvas.fill_rect(Rect::new(20, 20, 3, 3), 0);
        let tiles = diff.changed(&canvas);
        assert_eq!(plan(&tiles, bounds(), &[], Ui, &[]), vec![Update { rect: Rect::new(16, 16, 16, 16), mode: Ui }]);
        diff.commit(&canvas, &tiles);
        canvas.set_gray(&vec![42; (W * H) as usize]);
        canvas.fill_rect(Rect::new(0, 80, W as i32, 16), 255);
        assert_eq!(
            plan(&diff.changed(&canvas), bounds(), &[], Ui, &[]),
            vec![Update { rect: Rect::new(16, 16, 16, 16), mode: Ui }]
        );
        diff.commit_full(&canvas);
        assert!(!diff.changed(&canvas).any());
    }

    #[test]
    fn deferred_baseline_skips_copies_across_full_frames_and_diffs_accurately_after() {
        for mode in [ColorMode::Gray8, ColorMode::Color32] {
            let mut canvas = Canvas::with_mode(W, H, mode);
            let mut diff = FrameDiff::new(&canvas);
            assert!(diff.is_baseline_deferred());
            // Back-to-back full-screen frames (startup, page turns) neither
            // copy nor allocate `prev`.
            for value in [17u8, 42, 88] {
                canvas.set_gray(&vec![value; (W * H) as usize]);
                diff.mark_canvas_as_baseline();
            }
            assert!(diff.is_baseline_deferred());
            assert_eq!(diff.full_copies(), 0, "no copies during full-screen bypasses");
            assert_eq!(diff.prev.capacity(), 0, "no baseline allocated before a partial frame");
            // Before a partial frame mutates `canvas`, sync copies once.
            diff.sync_baseline(&canvas);
            assert!(!diff.is_baseline_deferred());
            assert_eq!(diff.full_copies(), 1);
            assert_eq!(diff.prev.len(), (W * H) as usize * canvas.bytes_per_pixel());
            // A second sync is a no-op.
            diff.sync_baseline(&canvas);
            assert_eq!(diff.full_copies(), 1);
            // Mutate one small area and verify the diff finds only that tile against value 88.
            canvas.fill_rect(Rect::new(20, 20, 3, 3), 0);
            let tiles = diff.changed(&canvas);
            assert_eq!(
                plan(&tiles, bounds(), &[], Ui, &[]),
                vec![Update { rect: Rect::new(16, 16, 16, 16), mode: Ui }]
            );
            diff.commit(&canvas, &tiles);
            assert!(!diff.changed(&canvas).any());
        }
    }

    fn setup() -> (Canvas, FrameDiff) {
        let canvas = Canvas::new(W, H);
        let diff = synced(&canvas);
        (canvas, diff)
    }

    /// A diff whose baseline is `canvas` as it is now, before a test draws.
    fn synced(canvas: &Canvas) -> FrameDiff {
        let mut diff = FrameDiff::new(canvas);
        diff.sync_baseline(canvas);
        diff
    }

    fn bounds() -> Rect {
        Rect::new(0, 0, W as i32, H as i32)
    }

    #[test]
    fn a_color_canvas_marks_the_same_tiles_and_sees_single_channels() {
        let mut gray = Canvas::new(W, H);
        let mut color = Canvas::with_mode(W, H, ColorMode::Color32);
        let (mut gray_diff, mut color_diff) = (synced(&gray), synced(&color));
        assert_eq!(color_diff.prev.len(), (W * H * 4) as usize);
        for canvas in [&mut gray, &mut color] {
            canvas.fill_rect(Rect::new(20, 20, 30, 5), 0);
            canvas.fill_rect(Rect::new(100, 60, 4, 4), 90);
        }
        let (g, c) = (gray_diff.changed(&gray), color_diff.changed(&color));
        assert_eq!(g.dirty, c.dirty);
        assert_eq!(plan(&c, bounds(), &[], Ui, &[]).len(), 2);
        color_diff.commit(&color, &c);
        gray_diff.commit(&gray, &g);
        assert!(!color_diff.changed(&color).any());
        // Blue only: the same brightness on a gray screen would be nearly
        // the same, but the color screen shows it.
        color.fill_rect_color(Rect::new(70, 40, 1, 1), Color::rgb(255, 255, 0));
        let tiles = color_diff.changed(&color);
        assert_eq!(plan(&tiles, bounds(), &[], Ui, &[]), vec![Update { rect: Rect::new(64, 32, 16, 16), mode: Ui }]);
    }

    #[test]
    fn fast_tiles_go_out_black_and_white_and_the_next_frame_restores_their_grays() {
        for mode in [ColorMode::Gray8, ColorMode::Color32] {
            let at = |c: &Canvas, x: usize, y: usize| c.raw()[(y * W as usize + x) * c.bytes_per_pixel()];
            let scene = |c: &mut Canvas, pressed: bool| {
                c.fill(255);
                c.fill_rect(Rect::new(2, 2, 2, 2), 0x99); // unchanged, in the pressed tile
                c.fill_rect(Rect::new(20, 2, 2, 2), 0x99); // unchanged, in a Fast-hinted tile
                if pressed {
                    c.fill_rect(Rect::new(8, 8, 2, 2), 0x22); // a dark fill
                    c.fill_rect(Rect::new(8, 0, 2, 2), 0xbb); // a light line
                }
            };
            let fast = [Update { rect: Rect::new(0, 0, 32, 16), mode: Fast }];
            let mut canvas = Canvas::with_mode(W, H, mode);
            scene(&mut canvas, false);
            let mut diff = synced(&canvas);

            scene(&mut canvas, true);
            assert_eq!(
                diff.present(&mut canvas, &[], &fast, Ui, &[]),
                vec![Update { rect: Rect::new(0, 0, 16, 16), mode: Fast }]
            );
            assert_eq!([at(&canvas, 8, 8), at(&canvas, 8, 0)], [0, 255], "{mode:?}: changed pixels are 0 or 255");
            assert_eq!([at(&canvas, 2, 2), at(&canvas, 20, 2)], [0x99; 2], "{mode:?}: unchanged pixels stay");

            // Redrawn under the same hint, the binarized scene is no change.
            scene(&mut canvas, true);
            assert_eq!(diff.present(&mut canvas, &[], &fast, Ui, &[]), vec![], "{mode:?}");

            // Without the hint (the finger lifted), the grays come back as a change.
            scene(&mut canvas, true);
            assert_eq!(
                diff.present(&mut canvas, &[], &[], Ui, &[]),
                vec![Update { rect: Rect::new(0, 0, 16, 16), mode: Ui }]
            );
            assert_eq!([at(&canvas, 8, 8), at(&canvas, 8, 0)], [0x22, 0xbb], "{mode:?}");
            assert!(!diff.changed(&canvas).any(), "{mode:?}: committed");
        }
    }

    #[test]
    fn nothing_changed_means_no_updates() {
        let (canvas, mut diff) = setup();
        let tiles = diff.changed(&canvas);
        assert!(!tiles.any());
        assert!(plan(&tiles, bounds(), &[], Ui, &[]).is_empty());
    }

    #[test]
    fn a_change_becomes_one_tile_aligned_rect() {
        let (mut canvas, mut diff) = setup();
        canvas.fill_rect(Rect::new(20, 20, 30, 5), 0);
        let tiles = diff.changed(&canvas);
        let updates = plan(&tiles, bounds(), &[], Ui, &[]);
        assert_eq!(updates, vec![Update { rect: Rect::new(16, 16, 48, 16), mode: Ui }]);
    }

    #[test]
    fn commit_makes_the_next_frame_clean() {
        let (mut canvas, mut diff) = setup();
        canvas.fill_rect(Rect::new(0, 0, 10, 10), 0);
        let tiles = diff.changed(&canvas);
        diff.commit(&canvas, &tiles);
        assert!(!diff.changed(&canvas).any());
        canvas.fill_rect(Rect::new(0, 0, 10, 10), 255);
        assert!(diff.changed(&canvas).any(), "changing it back is a change too");
    }

    #[test]
    fn single_pixels_mark_their_tile_even_at_ragged_edges() {
        // 70 × 37 doesn't divide into 16 px tiles: the last column and row are partial.
        let mut canvas = Canvas::new(70, 37);
        let mut diff = synced(&canvas);
        let dots = [(0, 0), (15, 15), (16, 0), (69, 36), (33, 20), (64, 33)];
        for &(x, y) in &dots {
            canvas.fill_rect(Rect::new(x, y, 1, 1), 0);
        }
        let tiles = diff.changed(&canvas);
        assert_eq!((tiles.cols, tiles.rows), (5, 3));
        for row in 0..tiles.rows {
            for col in 0..tiles.cols {
                let expected = dots.iter().any(|&(x, y)| x / TILE == col && y / TILE == row);
                assert_eq!(tiles.dirty[(row * tiles.cols + col) as usize], expected, "tile {col},{row}");
            }
        }
    }

    #[test]
    fn separate_changes_stay_separate() {
        let (mut canvas, mut diff) = setup();
        canvas.fill_rect(Rect::new(0, 0, 4, 4), 0);
        canvas.fill_rect(Rect::new(100, 60, 4, 4), 0);
        let updates = plan(&diff.changed(&canvas), bounds(), &[], Ui, &[]);
        assert_eq!(updates.len(), 2);
        // Tiles meeting only at a corner aren't merged into their box.
        let (mut canvas, mut diff) = setup();
        canvas.fill_rect(Rect::new(0, 0, 4, 4), 0);
        canvas.fill_rect(Rect::new(16, 16, 4, 4), 0);
        let updates = plan(&diff.changed(&canvas), bounds(), &[], Ui, &[]);
        assert_eq!(updates.len(), 2);
    }

    #[test]
    fn hints_set_the_mode_and_split_the_area() {
        let (mut canvas, mut diff) = setup();
        // One changed band across the screen; a button on its left half hints Fast.
        canvas.fill_rect(Rect::new(0, 0, W as i32, 10), 0);
        let hints = [Update { rect: Rect::new(0, 0, 64, 16), mode: Fast }];
        let mut updates = plan(&diff.changed(&canvas), bounds(), &hints, Ui, &[]);
        updates.sort_by_key(|u| u.rect.x);
        assert_eq!(
            updates,
            vec![
                Update { rect: Rect::new(0, 0, 64, 16), mode: Fast },
                Update { rect: Rect::new(64, 0, 96, 16), mode: Ui },
            ]
        );
    }

    #[test]
    fn the_strongest_hint_wins() {
        let (mut canvas, mut diff) = setup();
        canvas.fill_rect(Rect::new(0, 0, 8, 8), 0);
        let hints = [Update { rect: Rect::new(0, 0, 8, 8), mode: Fast }, Update { rect: bounds(), mode: Page }];
        assert_eq!(plan(&diff.changed(&canvas), bounds(), &hints, Ui, &[])[0].mode, Page);
    }

    #[test]
    fn forced_refreshes_are_sent_and_cover_weaker_changes() {
        let (mut canvas, mut diff) = setup();
        canvas.fill_rect(Rect::new(0, 0, 8, 8), 0);
        let forced = [Update { rect: bounds(), mode: Full }];
        assert_eq!(plan(&diff.changed(&canvas), bounds(), &[], Ui, &forced), forced.to_vec());
        // A forced refresh with nothing changed still goes out.
        let clean = Canvas::new(W, H);
        let forced = [Update { rect: Rect::new(0, 0, 10, 10), mode: Ui }];
        assert_eq!(plan(&diff.changed(&clean), bounds(), &[], Ui, &forced), forced.to_vec());
        // Overlapping ones (a slider thumb's debt along a drag) go out as one.
        let forced = [Rect::new(0, 0, 20, 10), Rect::new(12, 0, 20, 10), Rect::new(24, 0, 20, 10)]
            .map(|rect| Update { rect, mode: Ui });
        let one = vec![Update { rect: Rect::new(0, 0, 44, 10), mode: Ui }];
        assert_eq!(plan(&diff.changed(&clean), bounds(), &[], Ui, &forced), one);
    }

    #[test]
    fn rects_are_clipped_to_the_screen() {
        // 100 px tall: the last tile row is only partly on screen.
        let mut canvas = Canvas::new(40, 100);
        let mut diff = synced(&canvas);
        canvas.fill_rect(Rect::new(0, 98, 2, 2), 0);
        let updates = plan(&diff.changed(&canvas), Rect::new(0, 0, 40, 100), &[], Ui, &[]);
        assert_eq!(updates, vec![Update { rect: Rect::new(0, 96, 16, 4), mode: Ui }]);
    }

    #[test]
    fn an_l_shape_merges_into_its_bounding_box() {
        let (mut canvas, mut diff) = setup();
        canvas.fill_rect(Rect::new(0, 0, 64, 16), 0);
        canvas.fill_rect(Rect::new(0, 16, 16, 32), 0);
        let updates = plan(&diff.changed(&canvas), bounds(), &[], Ui, &[]);
        assert_eq!(updates, vec![Update { rect: Rect::new(0, 0, 64, 48), mode: Ui }]);
    }

    #[test]
    fn forced_refreshes_drop_covered_weaker_forced_and_order_flashes_last() {
        let (canvas, mut diff) = setup();
        let grid = Rect::new(10, 20, 120, 60);
        let inside_debt = Update { rect: Rect::new(20, 30, 20, 20), mode: Ui };
        let outside_debt = Update { rect: Rect::new(10, 82, 30, 10), mode: Ui };
        // Full beats a Clean it covers; a Clean of its own still flashes last.
        let inside_clean = Update { rect: Rect::new(40, 30, 20, 20), mode: Clean };
        let outside_clean = Update { rect: Rect::new(132, 20, 20, 20), mode: Clean };
        let forced = [outside_clean, Update { rect: grid, mode: Full }, inside_debt, inside_clean, outside_debt];
        let updates = plan(&diff.changed(&canvas), bounds(), &[], Ui, &forced);
        assert_eq!(updates, vec![outside_debt, outside_clean, Update { rect: grid, mode: Full }]);
    }

    #[test]
    fn plan_forced_equals_the_plan_of_a_clean_frame() {
        let mut seed = 0x9e37_79b9_u32;
        let mut next = |n: u32| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed % n
        };
        let modes = [Fast, Ui, Page, Clean, Full];
        for _ in 0..300 {
            let forced: Vec<Update> = (0..next(5))
                .map(|_| Update {
                    rect: Rect::new(next(200) as i32 - 20, next(120) as i32 - 20, next(80) as i32, next(60) as i32),
                    mode: modes[next(5) as usize],
                })
                .collect();
            assert_eq!(plan_forced(bounds(), &forced), plan(&Tiles::clean(bounds()), bounds(), &[], Ui, &forced));
        }
    }

    #[test]
    fn forced_ui_covered_by_changed_ui_is_not_duplicated() {
        let (mut canvas, mut diff) = setup();
        canvas.fill_rect(Rect::new(0, 0, 64, 32), 0);
        let forced = [Update { rect: Rect::new(0, 0, 32, 32), mode: Ui }];
        let updates = plan(&diff.changed(&canvas), bounds(), &[], Ui, &forced);
        assert_eq!(updates, vec![Update { rect: Rect::new(0, 0, 64, 32), mode: Ui }]);
    }

    #[test]
    fn skipped_rects_compare_as_if_committed_first() {
        // Random frames and skip rects (overlapping, unaligned, off-screen):
        // skipping must mark exactly what committing the rects first and
        // comparing everything marked, and leave the same baseline.
        let mut seed = 0x2545_f491_u32;
        let mut next = |n: u32| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed % n
        };
        for i in 0..400 {
            // Every other frame on a color canvas, where a change can be in one channel.
            let mode = if i % 2 == 0 { ColorMode::Gray8 } else { ColorMode::Color32 };
            let mut canvas = Canvas::with_mode(70, 53, mode);
            let mut skipping = synced(&canvas);
            let mut committing = synced(&canvas);
            for _ in 0..next(6) {
                let r = Rect::new(next(80) as i32 - 5, next(60) as i32 - 5, next(20) as i32 + 1, next(20) as i32 + 1);
                let mut channel = || next(2) as u8 * 255;
                let color = Color::rgb(channel(), 255, channel());
                canvas.fill_rect_color(r, color);
            }
            let skip: Vec<Rect> = (0..next(4))
                .map(|_| Rect::new(next(80) as i32 - 5, next(60) as i32 - 5, next(50) as i32 + 1, next(40) as i32 + 1))
                .collect();
            for &r in &skip {
                if let Some(r) = r.intersect(&canvas.bounds()) {
                    canvas.copy_raw(r, &mut committing.prev);
                }
            }
            let expected = committing.changed(&canvas);
            let tiles = skipping.changed_outside(&canvas, &skip);
            assert_eq!(tiles.dirty, expected.dirty, "skip {skip:?}");
            skipping.commit(&canvas, &tiles);
            committing.commit(&canvas, &expected);
            assert!(skipping.prev == committing.prev);
            assert!(!skipping.changed(&canvas).any());
        }
    }

    /// `cargo test --release -- --ignored --nocapture diff_timing`: a
    /// grid-only library frame on the PW6 canvas.
    #[test]
    #[ignore]
    fn diff_timing() {
        let (w, h) = (1272, 1696);
        let mut canvas = Canvas::new(w, h);
        let grid = Rect::new(59, 609, 1154, 886);
        let mut diff = synced(&canvas);
        let runs = 50;
        let mut time = |skip: bool| {
            let mut spent = std::time::Duration::ZERO;
            for i in 0..runs {
                canvas.fill_rect(grid, (i * 7) as u8);
                canvas.fill_rect(Rect::new(500, 1560, 200, 30), (i * 11) as u8);
                let started = std::time::Instant::now();
                if skip {
                    let tiles = diff.changed_outside(&canvas, &[grid]);
                    diff.commit(&canvas, &tiles);
                } else {
                    canvas.copy_raw(grid, &mut diff.prev);
                    let tiles = diff.changed(&canvas);
                    diff.commit(&canvas, &tiles);
                }
                spent += started.elapsed();
            }
            spent / runs
        };
        let before = time(false);
        let after = time(true);
        let skip = [grid];
        let started = std::time::Instant::now();
        let mut tiles = Tiles::default();
        for _ in 0..runs {
            diff.compare(&canvas, &skip, &mut tiles);
            std::hint::black_box(&tiles);
        }
        let compare = started.elapsed() / runs;
        let started = std::time::Instant::now();
        for _ in 0..runs {
            diff.compare(&canvas, &[], &mut tiles);
            std::hint::black_box(&tiles);
        }
        let compare_all = started.elapsed() / runs;
        diff.compare(&canvas, &[], &mut tiles);
        let started = std::time::Instant::now();
        for _ in 0..runs {
            diff.commit(&canvas, &tiles);
        }
        let commit = started.elapsed() / runs;
        let started = std::time::Instant::now();
        for _ in 0..runs {
            canvas.copy_raw(grid, &mut diff.prev);
        }
        let copy_grid = started.elapsed() / runs;
        println!(
            "MiB parts: compare outside {compare:?}, compare all {compare_all:?}, clean commit {commit:?}, grid copy {copy_grid:?}"
        );
        println!("commit + compare all: {before:?}, compare outside: {after:?}");
        let n = 1 << 20;
        let (a, mut b) = (vec![1u8; n], vec![1u8; n]);
        let started = std::time::Instant::now();
        for _ in 0..runs {
            b.copy_from_slice(std::hint::black_box(&a));
        }
        let copy = started.elapsed() / runs;
        let started = std::time::Instant::now();
        for _ in 0..runs {
            assert!(std::hint::black_box(&a[..]) == std::hint::black_box(&b[..]));
        }
        let eq = started.elapsed() / runs;
        let started = std::time::Instant::now();
        for _ in 0..runs {
            assert!(super::same(std::hint::black_box(&a[..]), std::hint::black_box(&b[..])));
        }
        let fast = started.elapsed() / runs;
        println!("1 MiB: copy {copy:?}, slice == {eq:?}, same() {fast:?}");
    }

    // --- tear-pbt properties (property hunt over FrameDiff/planner) ---

    /// Bytes for one pixel of the generated scene: a small gray palette for setup
    /// buffers, so equal/differing pixels both occur often.
    fn prop_mode_gen() -> tear_pbt::r#gen::Gen<ColorMode> {
        tear_pbt::r#gen::one_of([
            tear_pbt::r#gen::constant(ColorMode::Gray8),
            tear_pbt::r#gen::constant(ColorMode::Color32),
        ])
    }

    /// A small generated frame: canvas size, mode, the per-pixel gray values of
    /// two scenes (A = baseline, B = new frame; one byte per pixel, expanded
    /// [g,g,g,255] on a color canvas), and random skip rects (unaligned,
    /// possibly empty or partly/fully off-screen). Palettes are small and
    /// shared, so B often equals A pixel-for-pixel — equal/differing mixes are
    /// what `binarize_fast`'s "still differs" logic turns on.
    type PropScene = (u32, u32, ColorMode, Vec<u8>, Vec<u8>, Vec<Rect>);

    fn prop_scene_gen(max_w: u32, max_h: u32) -> tear_pbt::r#gen::Gen<PropScene> {
        use tear_pbt::prelude::*;
        let gray = r#gen::constant_from([0u8, 22, 34, 128, 200, 255]);
        let palette = r#gen::vec(gray, 0..=32usize);
        let skip_rect = r#gen::tuple((
            r#gen::i32_range(-10..=90),
            r#gen::i32_range(-10..=70),
            r#gen::i32_range(0..=50),
            r#gen::i32_range(0..=40),
        ))
        .map(|(x, y, w, h)| Rect::new(x, y, w, h));
        r#gen::tuple((
            r#gen::u32_range(1..=max_w),
            r#gen::u32_range(1..=max_h),
            prop_mode_gen(),
            palette.clone(),
            palette,
            r#gen::vec(skip_rect, 0..=3usize),
        ))
        .map(|(w, h, mode, a_palette, b_palette, skip)| {
            let n = (w * h) as usize;
            let a: Vec<u8> =
                (0..n).map(|i| if a_palette.is_empty() { 255 } else { a_palette[i % a_palette.len()] }).collect();
            let b: Vec<u8> =
                (0..n).map(|i| if b_palette.is_empty() { 255 } else { b_palette[i % b_palette.len()] }).collect();
            (w, h, mode, a, b, skip)
        })
    }

    /// Fill `canvas` from a per-pixel gray buffer (length == w*h).
    fn apply_gray_scene(canvas: &mut Canvas, grays: &[u8]) {
        canvas.set_gray(grays);
    }

    fn prop_update_gen(
        x_range: std::ops::RangeInclusive<i32>,
        y_range: std::ops::RangeInclusive<i32>,
    ) -> tear_pbt::r#gen::Gen<Update> {
        use tear_pbt::prelude::*;
        let mode = r#gen::constant_from([Fast, Ui, Page, Clean, Full]);
        let rect = r#gen::tuple((
            r#gen::i32_range(x_range),
            r#gen::i32_range(y_range),
            r#gen::i32_range(0..=50),
            r#gen::i32_range(0..=40),
        ))
        .map(|(x, y, w, h)| Rect::new(x, y, w, h));
        r#gen::tuple((rect, mode)).map(|(rect, mode)| Update { rect, mode })
    }

    fn sorted_updates(mut updates: Vec<Update>) -> Vec<Update> {
        updates.sort_by_key(|u| (u.rect.x, u.rect.y, u.rect.w, u.rect.h, u.mode));
        updates
    }

    /// Whether `a` and `b` (same-mode) touch exactly as `merge_touching`
    /// defines it: closed-edge overlap with a positive-length overlap on at
    /// least one axis (corner-only contact does not count).
    fn prop_touch(a: &Rect, b: &Rect) -> bool {
        let (x, y) = (a.x <= b.right() && b.x <= a.right(), a.y <= b.bottom() && b.y <= a.bottom());
        x && y && (a.x < b.right() && b.x < a.right() || a.y < b.bottom() && b.y < a.bottom())
    }

    /// Property 1 — FrameDiff model equivalence (the `skipped_rects_compare_as_
    /// if_committed_first` oracle, over random sizes/modes/skip rects):
    /// `changed_outside(B, skip)` marks exactly what clipping `skip` into the
    /// baseline prev and calling full `changed(B)` marks; after `commit` the
    /// two baselines agree byte-for-byte and a fresh diff is clean.
    #[tear_pbt::test]
    fn prop_frame_diff_skip_model_equivalence() {
        use tear_pbt::prelude::*;
        let scenes = prop_scene_gen(80, 65);
        tear_pbt::property(scenes, |cx, (w, h, mode, a, b, skip)| {
            let _ = cx;
            if a.len() != b.len() {
                return;
            }
            let mut canvas = Canvas::with_mode(w, h, mode);
            apply_gray_scene(&mut canvas, &a);
            let mut skipping = synced(&canvas);
            let mut committing = synced(&canvas);
            apply_gray_scene(&mut canvas, &b);
            for &r in &skip {
                if let Some(r) = r.intersect(&canvas.bounds()) {
                    canvas.copy_raw(r, &mut committing.prev);
                }
            }
            let expected = committing.changed(&canvas);
            let tiles = skipping.changed_outside(&canvas, &skip);
            prop_assert_eq!(&tiles.dirty, &expected.dirty, "skip={skip:?} {}x{} {mode:?}", w, h);
            prop_assert_eq!((tiles.cols, tiles.rows), (expected.cols, expected.rows), "tile grid {}x{} {mode:?}", w, h);
            skipping.commit(&canvas, &tiles);
            committing.commit(&canvas, &expected);
            prop_assert_eq!(&skipping.prev, &committing.prev, "baselines {}x{} {mode:?}", w, h);
            prop_assert!(!skipping.changed(&canvas).any(), "clean after commit {}x{} {mode:?}", w, h);
        })
        .check();
    }

    /// Property 2 — `present`/`binarize_fast` invariants: after present the
    /// baseline is exactly the canvas (`prev == canvas.raw()`); re-presenting
    /// the same scene emits no Fast update for already-binarized tiles;
    /// dropping the Fast hint re-emits them at the default mode with grays
    /// restored; and every pixel that differed from baseline inside a Fast
    /// tile is now pure black/white (RGBA [v,v,v,255]) while equal pixels
    /// stay byte-identical.
    #[tear_pbt::test]
    fn prop_present_binarize_invariants() {
        use tear_pbt::prelude::*;
        let hint = prop_update_gen(-10..=90, -10..=70);
        let scenes = r#gen::tuple((prop_scene_gen(80, 65), r#gen::vec(hint, 0..=2usize), r#gen::bool(), r#gen::bool()))
            .map(|((w, h, mode, a, b, _skip), hints, use_default_fast, force_fast_hint)| {
                (w, h, mode, a, b, hints, use_default_fast, force_fast_hint)
            });
        tear_pbt::property(scenes, |cx, (w, h, mode, a, b, mut hints, use_default_fast, force_fast_hint)| {
            let _ = cx;
            if a.len() != b.len() || a.is_empty() {
                return;
            }
            let bpp = match mode {
                ColorMode::Gray8 => 1,
                ColorMode::Color32 => 4,
            };
            if force_fast_hint {
                hints.push(Update { rect: Rect::new(0, 0, w as i32, h as i32), mode: Fast });
            }
            let default = if use_default_fast { Fast } else { Ui };
            let mut canvas = Canvas::with_mode(w, h, mode);
            apply_gray_scene(&mut canvas, &a);
            let mut diff = synced(&canvas);
            let baseline_a: Vec<u8> = canvas.raw().to_vec();
            let has_fast = default == Fast || hints.iter().any(|u| u.mode == Fast);
            if !has_fast && !force_fast_hint {
                cx.collect("no-fast-path");
            } else {
                cx.collect("fast-path");
            }
            apply_gray_scene(&mut canvas, &b);
            let b_raw: Vec<u8> = canvas.raw().to_vec();
            let scene_b = b_raw.clone();
            let _updates = diff.present(&mut canvas, &[], &hints, default, &[]);
            // (a) baseline is exactly what was sent.
            prop_assert_eq!(&diff.prev, &canvas.raw(), "prev after present {mode:?} {}x{}", w, h);
            // (d) inside Fast tiles, changed pixels are binarized, equal ones untouched.
            {
                let cols = (w as i32 + TILE - 1) / TILE;
                let rows = (h as i32 + TILE - 1) / TILE;
                // Rebuild the pre-binarize dirty/mode map from A and B.
                let mut dirty = vec![false; (cols * rows) as usize];
                for y in 0..h as i32 {
                    for x in 0..w as i32 {
                        let i = (y as usize * w as usize + x as usize) * bpp;
                        let differs = baseline_a[i..i + bpp] != scene_b[i..i + bpp];
                        if differs {
                            dirty[((y / TILE) * cols + (x / TILE)) as usize] = true;
                        }
                    }
                }
                for (idx, &is_dirty) in dirty.iter().enumerate() {
                    if !is_dirty {
                        continue;
                    }
                    let (col, row) = (idx as i32 % cols, idx as i32 / cols);
                    let tile = Rect::new(col * TILE, row * TILE, TILE, TILE);
                    let mode = tile_mode(tile, &hints, default);
                    if mode != Fast {
                        continue;
                    }
                    if has_fast {
                        cx.collect("fast-tile");
                    }
                    for y in tile.y..(tile.y + TILE).min(h as i32) {
                        for x in tile.x..(tile.x + TILE).min(w as i32) {
                            let i = (y as usize * w as usize + x as usize) * bpp;
                            let before = &baseline_a[i..i + bpp];
                            let sent = &canvas.raw()[i..i + bpp];
                            let shown_b = &scene_b[i..i + bpp];
                            if before == shown_b {
                                prop_assert_eq!(
                                    sent,
                                    before,
                                    "unchanged pixel ({x},{y}) modified in Fast tile {mode:?}"
                                );
                            } else if bpp == 1 {
                                prop_assert!(
                                    sent[0] == 0 || sent[0] == 255,
                                    "changed pixel ({x},{y}) not binarized: {}",
                                    sent[0]
                                );
                            } else {
                                prop_assert!(
                                    sent[3] == 255
                                        && sent[0] == sent[1]
                                        && sent[1] == sent[2]
                                        && (sent[0] == 0 || sent[0] == 255),
                                    "changed pixel ({x},{y}) not binarized: {sent:?}"
                                );
                            }
                        }
                    }
                }
            }
            // (b) Re-presenting the same scene: no Fast update at all now.
            apply_gray_scene(&mut canvas, &b);
            let again = diff.present(&mut canvas, &[], &hints, default, &[]);
            prop_assert!(
                again.iter().all(|u| u.mode != Fast),
                "re-present emitted Fast: {again:?} {mode:?} {}x{} default={default:?}",
                w,
                h
            );
            prop_assert_eq!(&diff.prev, &canvas.raw(), "prev after re-present {mode:?}");
            // (c) Drop the Fast hint (and default): grays come back as a change
            // at the default mode, unless nothing was ever binarized to a gray.
            {
                let mut canvas2 = Canvas::with_mode(w, h, mode);
                apply_gray_scene(&mut canvas2, &a);
                let mut diff2 = synced(&canvas2);
                apply_gray_scene(&mut canvas2, &b);
                let first = diff2.present(&mut canvas2, &[], &hints, default, &[]);
                let _ = first;
                prop_assert_eq!(&diff2.prev, &canvas2.raw(), "prev (fresh) {mode:?}");
                apply_gray_scene(&mut canvas2, &b);
                let no_fast_hints: Vec<Update> = hints.iter().filter(|u| u.mode != Fast).copied().collect();
                let restored = diff2.present(&mut canvas2, &[], &no_fast_hints, Ui, &[]);
                // Every restored update is at a non-Fast mode (Ui or a stronger hint).
                prop_assert!(
                    restored.iter().all(|u| u.mode != Fast),
                    "restored updates contain Fast: {restored:?} {mode:?}"
                );
                prop_assert_eq!(&diff2.prev, &canvas2.raw(), "prev after restore {mode:?}");
                prop_assert!(!diff2.changed(&canvas2).any(), "clean after restore {mode:?}");
                if has_fast {
                    cx.collect("fast-restored");
                }
            }
        })
        .check();
    }

    /// Property 3 — planner coverage/ordering/permutation invariance: every
    /// dirty tile (∩ bounds) is covered by an update of mode ≥ its tile mode
    /// (or a forced update ≥ that containing it); every forced rect ∩ bounds
    /// is covered by some output ≥ its mode; every output is non-empty and
    /// ⊆ bounds; non-flashing outputs precede flashing ones; shuffling
    /// hints/forced yields the same output set.
    #[tear_pbt::test]
    fn prop_planner_coverage_and_ordering() {
        use tear_pbt::prelude::*;
        let bounds_rect = r#gen::tuple((
            r#gen::i32_range(0..=40),
            r#gen::i32_range(0..=40),
            r#gen::i32_range(1..=80),
            r#gen::i32_range(1..=65),
        ))
        .map(|(x, y, w, h)| Rect::new(x, y, w, h));
        let hints = r#gen::vec(prop_update_gen(-10..=90, -10..=70), 0..=3usize);
        let forced = r#gen::vec(prop_update_gen(-10..=90, -10..=70), 0..=3usize);
        let cols = r#gen::i32_range(1..=6);
        let rows = r#gen::i32_range(1..=5);
        let dirty = r#gen::vec(r#gen::bool(), 0..=30usize);
        let default_mode = r#gen::constant_from([Fast, Ui, Page, Clean, Full]);
        let tile_count = r#gen::tuple((cols, rows));
        let scenes = r#gen::tuple((tile_count, dirty, bounds_rect, hints, default_mode, forced))
            .map(|((c, r), dirty, bounds, hints, default, forced)| (c, r, dirty, bounds, hints, default, forced));
        tear_pbt::property(
            scenes,
            |cx, (c, r, dirty_bits, bounds, hints, default, forced)| {
                let _ = cx;
                let n = (c * r) as usize;
                let mut dirty = vec![false; n];
                for (i, &d) in dirty_bits.iter().enumerate() {
                    if i < n {
                        dirty[i] = d;
                    }
                }
                let tiles = Tiles { cols: c, rows: r, dirty: dirty.clone() };
                let outputs = plan(&tiles, bounds, &hints, default, &forced);
                // (c) outputs non-empty and inside bounds.
                for u in &outputs {
                    prop_assert!(!u.rect.is_empty(), "empty output {u:?} bounds={bounds:?}");
                    prop_assert!(bounds.contains_rect(&u.rect), "output {u:?} escapes bounds {bounds:?}");
                }
                // (d) flashes last.
                for pair in outputs.windows(2) {
                    prop_assert!(
                        !(pair[0].mode >= Clean && pair[1].mode < Clean),
                        "flash before non-flash: {outputs:?}"
                    );
                }
                // (a) dirty-tile coverage.
                for row in 0..r {
                    for col in 0..c {
                        let idx = (row * c + col) as usize;
                        if !dirty[idx] {
                            continue;
                        }
                        let tile = tiles.tile_rect(col, row);
                        let Some(cover) = tile.intersect(&bounds) else { continue };
                        let want = tile_mode(tile, &hints, default);
                        let covered = outputs.iter().any(|u| u.mode >= want && u.rect.contains_rect(&cover))
                            || forced.iter().any(|f| f.mode >= want && f.rect.contains_rect(&tile));
                        prop_assert!(
                            covered,
                            "dirty tile ({col},{row}) {tile:?} need >= {want:?} in bounds {bounds:?}; outputs={outputs:?} forced={forced:?} default={default:?}"
                        );
                    }
                }
                // (b) forced-rect coverage.
                for f in &forced {
                    let Some(fr) = f.rect.intersect(&bounds) else { continue };
                    let covered = outputs.iter().any(|u| u.mode >= f.mode && u.rect.contains_rect(&fr));
                    prop_assert!(
                        covered,
                        "forced {f:?} (∩bounds {fr:?}) uncovered; bounds={bounds:?} outputs={outputs:?} hints={hints:?} default={default:?} dirty={dirty:?}"
                    );
                }
                // (e) permutation invariance of the output SET.
                let mut rev_hints = hints.clone();
                rev_hints.reverse();
                let mut rev_forced = forced.clone();
                rev_forced.reverse();
                let shuffled = plan(&tiles, bounds, &rev_hints, default, &rev_forced);
                prop_assert_eq!(
                    sorted_updates(outputs.clone()),
                    sorted_updates(shuffled),
                    "hints/forced order changed output set; bounds={bounds:?} default={default:?}"
                );
            },
        )
        .check();
    }

    /// Property 4 — `merge_touching` fixpoint/geometry: same-mode outputs
    /// never touch; every input pixel stays covered; merging is idempotent;
    /// and permuting the input (reverse / swap_remove-style reordering) yields
    /// the same set of boxes whenever all rects are non-empty. Empty rects
    /// are excluded from the permutation claim: `merge_touching` treats an
    /// empty rect as the identity element of `Rect::union`, so which empty
    /// rect survives a merge is order-dependent (see `Rect::union`).
    #[tear_pbt::test]
    fn prop_merge_touching_fixpoint_and_geometry() {
        use tear_pbt::prelude::*;
        let modes = r#gen::constant_from([Ui, Page]);
        let nonempty = r#gen::tuple((
            r#gen::i32_range(-5..=30),
            r#gen::i32_range(-5..=30),
            r#gen::i32_range(1..=25),
            r#gen::i32_range(1..=25),
            modes.clone(),
        ))
        .map(|(x, y, w, h, mode)| Update { rect: Rect::new(x, y, w, h), mode });
        let cases = r#gen::vec(nonempty, 0..=7usize);
        tear_pbt::property(cases, |cx, input| {
            let _ = cx;
            let mut out = input.clone();
            merge_touching(&mut out);
            // (a) pairwise same-mode outputs never touch.
            for i in 0..out.len() {
                for j in (i + 1)..out.len() {
                    if out[i].mode == out[j].mode {
                        prop_assert!(
                            !prop_touch(&out[i].rect, &out[j].rect),
                            "same-mode outputs touch: {:?} vs {:?}; input={input:?}",
                            out[i],
                            out[j]
                        );
                    }
                }
            }
            // (b) coverage: every input pixel inside some same-mode output.
            for u in &input {
                for y in u.rect.y..u.rect.bottom() {
                    for x in u.rect.x..u.rect.right() {
                        let covered =
                            out.iter().any(|o| o.mode == u.mode && o.rect.contains(crate::geom::Point::new(x, y)));
                        prop_assert!(covered, "pixel ({x},{y}) of {u:?} lost; out={out:?}");
                    }
                }
            }
            // (c) idempotent.
            let mut again = out.clone();
            merge_touching(&mut again);
            prop_assert_eq!(sorted_updates(again), sorted_updates(out.clone()), "not idempotent; input={input:?}");
            // (d) permutation-invariant as a set (reversed order).
            let mut rev = input.clone();
            rev.reverse();
            merge_touching(&mut rev);
            prop_assert_eq!(
                sorted_updates(rev),
                sorted_updates(out.clone()),
                "permutation changed merge result; input={input:?}"
            );
        })
        .check();
    }

    #[test]
    fn skipped_rects_drop_unaligned_forced_full_edges() {
        let (mut canvas, mut diff) = setup();
        let grid = Rect::new(10, 20, 120, 50);
        canvas.fill_rect(grid, 0);
        // A separate change outside the forced rect (e.g. pager).
        canvas.fill_rect(Rect::new(10, 84, 20, 6), 0);
        let tiles = diff.changed_outside(&canvas, &[grid]);
        let forced = [Update { rect: grid, mode: Full }];
        let updates = plan(&tiles, bounds(), &[], Ui, &forced);
        diff.commit(&canvas, &tiles);
        assert_eq!(
            updates,
            vec![Update { rect: Rect::new(0, 80, 32, 16), mode: Ui }, Update { rect: grid, mode: Full }]
        );
        assert!(!diff.changed(&canvas).any());
    }
}
