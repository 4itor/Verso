//! Placing the drawer from the screen size: the grid of tiles, the slider
//! rows and the rotation panel.

use super::*;

/// A row of tiles narrower than this wraps into one more balanced row.
pub(super) const MIN_ROW_TILE_MM: f32 = 17.0;

/// Between the Light row's value and its Auto button: wider than the gap
/// before the value, so the number reads as the slider's, not the button's.
const AUTO_GAP_MM: f32 = 2.4;

fn auto_width(t: &Theme) -> i32 {
    t.target.max(t.mm(13.0))
}

impl DrawerLayout {
    /// `sliders`: 0 (no frontlight reading), 1 (light) or 2 (light and
    /// warmth). `tiles`: 1 to `MAX_DRAWER_TILES` (balanced, 4 + 3 say, when
    /// wrapped).
    /// `book`: in-book header instead of the Home/Library status strip.
    /// `sensor`: an ambient light sensor (the Light row's Auto button), which
    /// widens Light's half of the wide layout by the button's width so both
    /// sliders keep about the same track. Callers who can't know yet pass
    /// `false` and `place` rebuilds the layout when the probe lands.
    pub fn new(
        t: &Theme,
        screen: Rect,
        sliders: usize,
        tiles: usize,
        book: bool,
        ssh_note: bool,
        sensor: bool,
    ) -> Self {
        let wide = screen.w > screen.h;
        let m = t.margin;
        let content_w = screen.w - 2 * m;
        let (status, ssh_rect, div0, after_div0) = if book {
            let pad = t.mm(0.35);
            let head_h = t.mm(if wide { 9.5 } else { 11.2 });
            let status = Rect::new(screen.x + m, screen.y + pad, content_w, head_h);
            if ssh_note {
                let note = Rect::new(screen.x + m, status.bottom(), content_w, t.mm(4.2));
                (status, Some(note), note.bottom() + t.mm(0.6), t.mm(if wide { 1.4 } else { 1.7 }))
            } else {
                (status, None, status.bottom(), t.mm(if wide { 1.4 } else { 1.7 }))
            }
        } else {
            let pad = t.mm(if wide { 1.5 } else { 1.7 });
            let status = Rect::new(screen.x + m, screen.y + pad, content_w, t.mm(6.4));
            (status, None, status.bottom() + t.mm(0.35), t.mm(if wide { 1.5 } else { 1.9 }))
        };
        let mut dividers = vec![div0];
        let mut y = dividers[0] + t.hairline + after_div0;
        let row_h = t.mm(if wide { 6.6 } else { 7.1 });
        let mut rows = Vec::new();
        if sliders > 0 {
            if wide && sliders == 2 {
                // Side by side, so the drawer stays short in landscape. With
                // the Auto button Light's half grows so its slider track
                // matches Warmth's (the button and its gap sit in Light's
                // half): the split moves by half the button-plus-gap, not
                // the whole button, and the halves keep their gap.
                let gap = t.mm(4.7);
                let extra = if sensor { auto_width(t) + t.mm(AUTO_GAP_MM) } else { 0 };
                let light_w = (content_w - gap + extra) / 2;
                let warmth_w = content_w - gap - light_w;
                rows.push(Rect::new(status.x, y, light_w, row_h));
                rows.push(Rect::new(status.right() - warmth_w, y, warmth_w, row_h));
                y += row_h;
            } else {
                for i in 0..sliders {
                    if i > 0 {
                        y += t.mm(1.2);
                    }
                    rows.push(Rect::new(status.x, y, content_w, row_h));
                    y += row_h;
                }
            }
            y += t.mm(1.5);
            dividers.push(y);
            y += t.hairline;
        }
        y += t.mm(if wide { 1.7 } else { 2.0 });
        let tiles_top = y;
        let tile_h = t.mm(13.4);
        let row_count = tile_rows(t, content_w, tiles);
        let mut rects = Vec::with_capacity(tiles);
        for row in 0..row_count {
            // Balanced, longer rows first: 10 in 3 is 4 + 3 + 3.
            let n = tiles / row_count + usize::from(row < tiles % row_count);
            let gap = t.mm(if n >= 4 { 1.5 } else { 2.0 });
            // Equal tiles with exact gaps; rounding goes into the tiles.
            let span = content_w + gap;
            for i in 0..n as i32 {
                let x0 = status.x + span * i / n as i32;
                let x1 = status.x + span * (i + 1) / n as i32 - gap;
                rects.push(Rect::new(x0, y, x1 - x0, tile_h));
            }
            y += tile_h;
            if row + 1 < row_count {
                y += t.mm(2.0);
            }
        }
        let rotation = Rect::new(status.x, tiles_top, content_w, (y - tiles_top).max(RotationPicker::size(t).1));
        y += t.mm(if wide { 1.9 } else { 2.2 });
        let handle_w = t.mm(12.2);
        let handle = Rect::new(screen.x + (screen.w - handle_w) / 2, y, handle_w, t.mm(0.8).max(2));
        let bottom = handle.bottom() + t.mm(if wide { 1.7 } else { 2.0 });
        Self {
            panel: Rect::new(screen.x, screen.y, screen.w, (bottom - screen.y).min(screen.h)),
            status,
            ssh_note: ssh_rect,
            dividers,
            sliders: rows,
            tiles: rects,
            rotation,
            handle,
            shifted: 0,
        }
    }

    /// Moves the handle and the bottom edge down (`open`) or back up, by how
    /// much the rotation panel is taller than the tiles (a single row; two
    /// rows have room).
    pub fn show_rotation(&mut self, open: bool, screen: Rect) {
        let tiles_bottom = self.tiles.iter().map(|r| r.bottom()).max().unwrap_or(self.rotation.y);
        let want = if open { (self.rotation.bottom() - tiles_bottom).max(0) } else { 0 };
        let delta = want - self.shifted;
        self.shifted = want;
        self.handle.y += delta;
        self.panel.h = (self.panel.h + delta).min(screen.bottom() - self.panel.y);
    }
}

impl RotationPanel {
    /// The height it needs: the picker, and the Auto-rotate row below it.
    pub(super) fn height(t: &Theme, auto: bool) -> i32 {
        let picker = RotationPicker::size(t).1;
        if auto { picker + t.mm(2.0) + t.target } else { picker }
    }

    pub(super) fn new(
        t: &Theme,
        area: Rect,
        orientation: Orientation,
        auto_rotate: Option<AutoRotate>,
        l10n: L10n,
    ) -> Self {
        let (w, h) = RotationPicker::size(t);
        let row_h = if auto_rotate.is_some() { t.mm(2.0) + t.target } else { 0 };
        let mut picker = RotationPicker::new(orientation);
        picker.place(Point::new(area.x + (area.w - w) / 2, area.y + (area.h - row_h - h) / 2), t);
        let mut back = IconButton::new(Icon::ArrowLeft);
        back.place_at(Point::new(area.x + t.target / 2 - t.mm(2.0), area.y + t.target / 2), t);
        let text_right = picker.rect().x - t.mm(2.0);
        let title_x = area.x + t.target - t.mm(1.0);
        let title = Rect::new(title_x, area.y, text_right - title_x, t.target);
        let hint = Rect::new(area.x, title.bottom() + t.mm(1.0), text_right - area.x, 0);
        let auto = auto_rotate.map(|mode| {
            let y = area.bottom() - t.target;
            let label = Rect::new(area.x, y, t.mm(24.0).min(area.w / 3), t.target);
            let x = label.right() + t.mm(2.0);
            let selected = AutoRotate::ALL.iter().position(|&m| m == mode).unwrap_or(0);
            let labels = AutoRotate::ALL.map(|m| format::auto_rotate_label(m, l10n));
            let label_refs: [&str; 4] = std::array::from_fn(|i| &*labels[i]);
            let mut modes = Segmented::texts(&label_refs, selected).proportional();
            modes.place(Rect::new(x, y, area.right() - x, t.target));
            (modes, label)
        });
        Self { back, title, hint, picker, auto }
    }
}

/// How many rows: the fewest whose longest row keeps its tiles at least
/// `MIN_ROW_TILE_MM` wide. Seven is one row on 6.8"+ landscape and 10.2"
/// portrait and 4 + 3 elsewhere; twelve is 6 + 6 in landscape and 4 + 4 + 4
/// upright. Three tiles or fewer always share a row.
pub(super) fn tile_rows(t: &Theme, content_w: i32, tiles: usize) -> usize {
    let tiles = tiles.max(1);
    let fits = |n: usize| {
        let gap = t.mm(if n >= 4 { 1.5 } else { 2.0 });
        n <= 3 || (content_w - gap * (n as i32 - 1)) / n as i32 >= t.mm(MIN_ROW_TILE_MM)
    };
    (1..=tiles).find(|&rows| fits(tiles.div_ceil(rows))).unwrap_or(tiles)
}

pub(super) fn row_parts(t: &Theme, row: Rect, wide: bool) -> RowParts {
    row_parts_auto(t, row, wide, false)
}

/// `auto` (the Light row, with a sensor): an Auto button at the row's right
/// end (the row's height; `place` expands its tap rect to at least a target,
/// like the slider's), and the value and the slider move left to make room for
/// it. [`slider_parts`] lines the Warmth row up with it.
pub(super) fn row_parts_auto(t: &Theme, row: Rect, wide: bool, auto: bool) -> RowParts {
    let gap = t.mm(if wide { 1.0 } else { 1.2 });
    let icon = Rect::new(row.x, row.y, t.mm(3.7), row.h);
    let label = Rect::new(icon.right() + gap, row.y, t.mm(if wide { 11.5 } else { 12.4 }), row.h);
    let value_w = t.mm(if wide { 4.7 } else { 5.2 });
    let auto = auto.then(|| {
        let w = auto_width(t);
        Rect::new(row.right() - w, row.y, w, row.h)
    });
    // The value sits left of the button where there is one.
    let value_right = auto.map_or(row.right(), |a| a.x - t.mm(AUTO_GAP_MM));
    let value = Rect::new(value_right - value_w, row.y, value_w, row.h);
    let x = label.right() + gap;
    let h = t.mm(6.0);
    let slider = Rect::new(x, row.center().y - h / 2, value.x - gap - x, h);
    RowParts { icon, label, slider, value, auto }
}

/// The parts of slider row `i` (0 Light, 1 Warmth), for placing and drawing.
/// `has_auto`: the Light row has the Auto button. A Warmth row under it
/// leaves the button's place empty, so the sliders and the values line up;
/// side by side (wide) Warmth fills its own row.
pub(super) fn slider_parts(t: &Theme, rows: &[Rect], i: usize, wide: bool, has_auto: bool) -> RowParts {
    let row = rows[i];
    if !has_auto || row.x != rows[0].x {
        return row_parts(t, row, wide);
    }
    let parts = row_parts_auto(t, row, wide, true);
    RowParts { auto: parts.auto.filter(|_| i == 0), ..parts }
}
