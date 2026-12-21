//! The Page layout screen: a sketch of the page with the bars' real values,
//! and compact controls for the bars (2-up), progress line (`Chapter marks`
//! beside the heading), and 3-column margins with `Reset` and the
//! `Two pages in landscape` switch in their header and `Extend text to the
//! footer` below them. It edits a copy of
//! the layout; the reader applies it when the screen closes, so the book is
//! laid out at most once per visit.
//!
//! First-time setup shows the same editor [embedded](LayoutView::embedded)
//! in its own page: no top bar, only the bar rows (margins need the real
//! page; Reader Menu → Layout has them), with [sample values](sample_data).
use super::bars::{self, BarStyle};
use crate::clock::LocalTime;
use crate::document::{Alignment, PageMap, PageMapEntry, Position, TocEntry, Typography};
use crate::geom::{Point, Rect};
use crate::gfx::{HAlign, Weight};
use crate::i18n::L10n;
use crate::page_layout::{
    BAR_MM, Bar, BarItem, MAX_MARGIN_MM, MIN_MARGIN_MM, Margins, PageGeometry, PageLayout, ProgressLine, TICK_MM,
};
use crate::platform::{Battery, RefreshMode};
use crate::reader::bars::{BarData, ItemText};
use crate::screens::format::bar_item_label;
use crate::ui::gesture::Gesture;
use crate::ui::theme::{INK, INK_FILL, INK2, INK3, LINE, PAPER, Theme};
use crate::ui::widget::{DrawCx, Press, PressEvent};
use crate::ui::widgets::{MenuEvent, PopupMenu, Segmented, SideLabel, Step, Stepper, Toggle, TopBar};
use std::borrow::Cow;
use std::sync::OnceLock;
use std::time::Instant;

fn bar_labels(l10n: L10n) -> [Cow<'static, str>; 2] {
    [l10n.t("layout-bar-top"), l10n.t("layout-bar-bottom")]
}
fn margin_labels(l10n: L10n) -> [Cow<'static, str>; 3] {
    [l10n.t("layout-margin-side"), l10n.t("layout-margin-top"), l10n.t("layout-margin-bottom")]
}
const LINES: [ProgressLine; 3] = [ProgressLine::Off, ProgressLine::Top, ProgressLine::Bottom];
/// Page left showing past the bar and the progress line in each sketch piece.
const SKETCH_SPARE_MM: f32 = 2.0;
/// Space between the sketch's top and bottom pieces, where the caption goes.
const SKETCH_GAP_MM: f32 = 5.0;
/// The same in landscape, where the controls leave the sketch little height.
const SKETCH_GAP_WIDE_MM: f32 = 4.2;
/// Margin cell width from which steppers show `" mm"` instead of `(MM)` in the header.
const MARGIN_UNIT_MIN_MM: f32 = 35.0;
/// Width reserved for the `MARGINS` heading in its header row, beside the
/// two-pages switch: enough for `MARGINS (MM)` in every language.
const MARGINS_HEADING_MM: f32 = 22.0;
const RESET_W_MM: f32 = 14.5;

/// Bar values for the editor when no book is open.
pub(crate) fn sample_toc() -> Vec<TocEntry> {
    [
        ("The Lighthouse Keeper", 4),
        ("Low Tide", 58),
        ("The Letters", 121),
        ("Storm Season", 196),
        ("The Long Way Home", 268),
    ]
    .into_iter()
    .map(|(title, page)| TocEntry { title: title.into(), level: 1, page, position: Position::default(), y: None })
    .collect()
}
fn sample_page_map() -> &'static PageMap {
    static MAP: OnceLock<PageMap> = OnceLock::new();
    MAP.get_or_init(|| PageMap {
        entries: vec![
            PageMapEntry { label: "1".into(), page: 0 },
            PageMapEntry { label: "10".into(), page: 11 },
            PageMapEntry { label: "310".into(), page: 339 },
        ],
    })
}
pub(crate) fn sample_data(toc: &[TocEntry], l10n: L10n) -> BarData<'_> {
    BarData {
        toc,
        title: "A Summer by the Sea",
        author: "Ada Lovelace",
        page: 11,
        pages: 340,
        progress: 400,
        page_map: Some(sample_page_map()),
        clock: Some(LocalTime { hour: 9, minute: 41 }),
        battery: Some(Battery { percent: 80, charging: false }),
        l10n,
        ..BarData::default()
    }
}

pub(crate) enum LayoutEvent {
    Close,
}

/// An open slot picker: which bar (0 top, 1 bottom) and slot it fills.
struct Picker {
    bar: usize,
    slot: usize,
    menu: PopupMenu,
}

pub(crate) struct LayoutView {
    l10n: L10n,
    /// The layout being edited.
    pub layout: PageLayout,
    /// The page the sketch shows.
    screen: Rect,
    /// Where the view draws: below the top bar, or setup's page body.
    frame: Rect,
    /// Distance between text lines on the page, in pixels.
    line_pitch: f32,
    /// The font size in pixels, for the two-page decision the sketch shows.
    font_px: i32,
    justify: bool,
    /// True when opened from a PDF or comic: hides the Margins section and
    /// sketches fixed-page bar geometry.
    pub(super) fixed_page: bool,
    /// True when the open book's reading direction is right-to-left.
    rtl: bool,
    /// The open book's own direction (`Reader::book_rtl`), whatever the
    /// flip-page-turns setting (`rtl`) says: it bars two pages in the sketch.
    /// False with no book open (Settings, setup).
    book_rtl: bool,
    /// None when embedded.
    top_bar: Option<TopBar>,
    /// The sketch: the top and bottom of the page, `half` tall each, with
    /// the middle left out. `scale` maps page pixels to sketch pixels;
    /// `blank` further shortens the top and bottom margins.
    sketch: Rect,
    half: i32,
    scale: f32,
    blank: f32,
    target: i32,
    caption: Rect,
    /// Bounding box of all controls below the sketch.
    #[cfg_attr(not(test), allow(dead_code))]
    controls: Rect,
    /// Optional `BARS` section caption in landscape.
    bars_hdr: Option<Rect>,
    bars_row: Rect,
    bar_cells: [Rect; 2],
    bar_pad: i32,
    bar_press: [Press; 2],
    bars: [Toggle; 2],
    prog_hdr: Rect,
    marks_hit: Rect,
    marks_press: Press,
    marks: Toggle,
    progress: Segmented,
    /// Present only in full-screen mode (omitted when embedded).
    margins_hdr: Option<Rect>,
    reset_pill: Rect,
    reset_hit: Rect,
    reset_press: Press,
    margin_labels: Vec<Rect>,
    show_unit: bool,
    /// Empty when embedded.
    margins: Vec<Stepper>,
    /// The `Two pages in landscape` switch in the margins header: shown
    /// exactly when the margins are (full-screen text pages only, not
    /// embedded, not fixed pages). Its label sits beside it, like
    /// `Chapter marks`.
    show_two_pages: bool,
    two_label: Rect,
    two_hit: Rect,
    two_toggle: Toggle,
    two_press: Press,
    /// `Extend text to the footer`, the row under the margins. Empty
    /// without them; greyed out when the page has no footer.
    footer_row: Rect,
    footer_toggle: Toggle,
    footer_press: Press,
    press: Press,
    pressed: Option<(usize, usize)>,
    picker: Option<Picker>,
}

impl LayoutView {
    /// The Page layout screen over the whole of `screen`.
    pub fn new(t: &Theme, screen: Rect, layout: &PageLayout, typography: &Typography, l10n: L10n) -> Self {
        Self::full_screen(t, screen, layout, typography, false, l10n)
    }

    /// The Page layout screen for a PDF or comic: hides text margins and
    /// sketches fixed-page bar geometry.
    pub fn for_fixed_page(t: &Theme, screen: Rect, layout: &PageLayout, typography: &Typography, l10n: L10n) -> Self {
        Self::full_screen(t, screen, layout, typography, true, l10n)
    }

    fn full_screen(
        t: &Theme,
        screen: Rect,
        layout: &PageLayout,
        typography: &Typography,
        fixed_page: bool,
        l10n: L10n,
    ) -> Self {
        let mut top_bar = TopBar::new(l10n.t("layout-title"), true);
        top_bar.place(screen, t);
        let body_y = top_bar.rect().bottom();
        let frame = Rect::new(screen.x, body_y, screen.w, screen.bottom() - body_y);
        Self::build(t, screen, frame, Some(top_bar), layout, typography, fixed_page, l10n)
    }

    /// Shows the battery icon in the top bar (for Settings → Reading → Page layout).
    pub fn with_battery(mut self) -> Self {
        if let Some(bar) = &mut self.top_bar {
            bar.show_battery = true;
        }
        self
    }

    /// Sketches the progress line right-to-left for RTL books.
    pub fn with_rtl(mut self, rtl: bool) -> Self {
        self.rtl = rtl;
        self
    }

    pub fn set_rtl(&mut self, rtl: bool) {
        self.rtl = rtl;
    }

    /// The book's own direction, for the sketch's two-page decision. This is
    /// not `with_rtl`: that is the flip-page-turns setting, which must not
    /// change how many pages the sketch (or the engine) shows.
    pub fn with_book_rtl(mut self, rtl: bool) -> Self {
        self.book_rtl = rtl;
        self
    }

    pub fn set_book_rtl(&mut self, rtl: bool) {
        self.book_rtl = rtl;
    }

    /// The editor inside `frame` (already clear of the screen's margins),
    /// with no top bar and only the bar rows: setup's Your page.
    pub fn embedded(
        t: &Theme,
        screen: Rect,
        frame: Rect,
        layout: &PageLayout,
        typography: &Typography,
        l10n: L10n,
    ) -> Self {
        Self::build(t, screen, frame, None, layout, typography, false, l10n)
    }

    #[allow(clippy::too_many_arguments)]
    fn build(
        t: &Theme,
        screen: Rect,
        frame: Rect,
        top_bar: Option<TopBar>,
        layout: &PageLayout,
        typography: &Typography,
        fixed_page: bool,
        l10n: L10n,
    ) -> Self {
        let full = top_bar.is_some();
        let show_margins = full && !fixed_page;
        let wide = screen.w > screen.h;
        let pad = t.mm(3.5);
        // Embedded, the frame already keeps clear of the margins and edges.
        let (edge, inset) = if full { (t.mm(4.0), t.margin) } else { (0, 0) };
        let inner_w = frame.w - 2 * inset;

        let ctl_h = t.button_h;
        let (_, toggle_h) = Toggle::size(t);
        let prog_hdr_h = toggle_h;
        // ~1.5 mm visual breathing room between the Chapter marks pill bottom
        // and the [ Off | Top | Bottom ] pill border, borrowed from the gap above.
        let prog_hdr_gap = t.mm(1.5);
        let prog_block_h = prog_hdr_h + prog_hdr_gap + ctl_h;
        let bars_h = ctl_h;
        let gap_above_prog = t.mm(2.5);
        let gap_above_margins = t.mm(3.5);
        let row_gap = t.mm(2.5);

        let margins_hdr_h = t.mm(5.5);
        let margins_hdr_gap = t.mm(1.0);
        let margin_lbl_h = (t.small.size * 1.2).ceil() as i32;
        let margin_lbl_gap = t.mm(0.7);
        let footer_gap = if wide { 0 } else { t.mm(1.0) };
        let footer_row_h = t.target;
        let margins_block_h =
            margins_hdr_h + margins_hdr_gap + margin_lbl_h + margin_lbl_gap + ctl_h + footer_gap + footer_row_h;

        let controls_h = if wide {
            prog_block_h + if show_margins { row_gap + margins_block_h } else { 0 }
        } else {
            bars_h + gap_above_prog + prog_block_h + if show_margins { gap_above_margins + margins_block_h } else { 0 }
        };

        // The footer row is a touch target, taller than its toggle: let its
        // blank part use some of the edge.
        let bottom_edge = if show_margins { edge - t.mm(3.0) } else { edge };
        let controls = Rect::new(frame.x + inset, frame.bottom() - bottom_edge - controls_h, inner_w, controls_h);
        let area_y = frame.y + edge;
        let area = Rect::new(controls.x, area_y, inner_w, controls.y - pad - area_y);

        // The sketch takes the full width, so its bar text is as large as the
        // screen allows. Each half would ideally hold the largest top or
        // bottom margin to scale, with its bar.
        let scale = (inner_w as f32 / screen.w as f32).min(1.0);
        let around_bar = t.mm(BAR_MM + TICK_MM + SKETCH_SPARE_MM) as f32;
        let outer_margin = t.mm(MAX_MARGIN_MM as f32 / 2.0) as f32;
        let half = (area.h - t.mm(if wide { SKETCH_GAP_WIDE_MM } else { SKETCH_GAP_MM })) / 2;
        let caption = Rect::new(area.x, area.y + half, inner_w, area.h - 2 * half);
        // Where a half is too short for that, margins are drawn shorter, all by
        // the same factor, so stepping a margin still moves the bar.
        let blank = ((half as f32 / scale - around_bar) / outer_margin).clamp(0.0, 1.0);
        let sketch_w = (screen.w as f32 * scale) as i32;
        let sketch = Rect::new(area.center().x - sketch_w / 2, area.y, sketch_w, area.h);

        let narrow_land = wide && inner_w < t.mm(125.0);
        let (bars_hdr, bars_row, prog_col, next_y) = if wide {
            let col_gap = t.mm(if narrow_land { 4.5 } else { 7.0 });
            let cols = Rect::new(controls.x, controls.y, controls.w, prog_block_h).columns(2, col_gap);
            let bh = Rect::new(cols[0].x, cols[0].y, cols[0].w, prog_hdr_h);
            let br = Rect::new(cols[0].x, bh.bottom() + prog_hdr_gap, cols[0].w, bars_h);
            (Some(bh), br, cols[1], cols[0].bottom() + row_gap)
        } else {
            let br = Rect::new(controls.x, controls.y, controls.w, bars_h);
            let pc = Rect::new(controls.x, br.bottom() + gap_above_prog, controls.w, prog_block_h);
            (None, br, pc, pc.bottom() + gap_above_margins)
        };

        let bar_cols = bars_row.columns(2, 0);
        let bar_cells = [bar_cols[0], bar_cols[1]];
        let bar_pad = t.mm(if narrow_land { 1.5 } else { 3.0 });
        let mut bars = [layout.top.on, layout.bottom.on].map(Toggle::new);
        bars[0].place(bar_cells[0].right() - bar_pad, bar_cells[0].center().y, t);
        bars[1].place(bar_cells[1].right(), bar_cells[1].center().y, t);

        let prog_hdr = Rect::new(prog_col.x, prog_col.y, prog_col.w, prog_hdr_h);
        let progress_rect = Rect::new(prog_col.x, prog_hdr.bottom() + prog_hdr_gap, prog_col.w, ctl_h);
        let mut progress = Segmented::texts(
            &[&*l10n.t("layout-progress-off"), &*l10n.t("layout-progress-top"), &*l10n.t("layout-progress-bottom")],
            line_index(layout.progress),
        );
        progress.place(progress_rect);

        let mut marks = Toggle::new(layout.chapter_marks);
        marks.place(prog_hdr.right(), prog_hdr.center().y, t);
        // Clamp Chapter marks touch rect above the segmented pill while keeping
        // a full `t.target` height (extending into the gap above the header).
        let marks_hit_w = t.mm(30.0).min((prog_col.w - t.mm(23.5)).max(t.target));
        let marks_hit = Rect::new(prog_col.right() - marks_hit_w, progress_rect.y - t.target, marks_hit_w, t.target);

        let (margins_hdr, reset_pill, reset_hit, margin_labels, show_unit, margins, two_label, two_hit, two_toggle) =
            if show_margins {
                let mhdr = Rect::new(controls.x, next_y, controls.w, margins_hdr_h);
                let reset_w = t.mm(RESET_W_MM);
                let rpill = Rect::new(mhdr.right() - reset_w, mhdr.y, reset_w, mhdr.h);
                let rhit = rpill.at_least(t.target, t.target);
                // The two-pages switch, between the heading and Reset.
                let seg_x = mhdr.x + t.mm(MARGINS_HEADING_MM) + t.mm(2.0);
                let (toggle_w, _) = Toggle::size(t);
                let mut two_toggle = Toggle::new(layout.two_pages);
                let toggle_r = rpill.x - t.mm(3.0);
                two_toggle.place(toggle_r, mhdr.center().y, t);
                let two_label = Rect::new(seg_x, mhdr.y, (toggle_r - toggle_w - t.mm(1.6) - seg_x).max(0), mhdr.h);
                let two_hit = two_toggle.rect().at_least(t.target, t.target);
                let gap3 = t.mm(if inner_w < t.mm(85.0) { 2.0 } else { 3.0 });
                let lbl_y = mhdr.bottom() + margins_hdr_gap;
                let stp_y = lbl_y + margin_lbl_h + margin_lbl_gap;
                let mcols = Rect::new(controls.x, stp_y, controls.w, ctl_h).columns(3, gap3);
                let cell_w = mcols[0].w;
                let show_unit = cell_w >= t.mm(MARGIN_UNIT_MIN_MM);
                let min_mid = t.mm(if show_unit { 12.0 } else { 7.0 });
                let side_w = t.mm(10.0).min((cell_w - min_mid) / 2).max(t.target);
                let labels = mcols.iter().map(|c| Rect::new(c.x, lbl_y, c.w, margin_lbl_h)).collect();
                let steppers = mcols
                    .into_iter()
                    .map(|r| {
                        let label = |text: &str| SideLabel { text: text.into(), style: t.heading };
                        let mut stepper = Stepper::new(label("−"), label("+"), "");
                        stepper.place(r, side_w);
                        stepper
                    })
                    .collect();
                (Some(mhdr), rpill, rhit, labels, show_unit, steppers, two_label, two_hit, two_toggle)
            } else {
                (
                    None,
                    Rect::default(),
                    Rect::default(),
                    Vec::new(),
                    false,
                    Vec::new(),
                    Rect::default(),
                    Rect::default(),
                    Toggle::new(false),
                )
            };

        let footer_row = if show_margins {
            Rect::new(controls.x, controls.bottom() - footer_row_h, controls.w, footer_row_h)
        } else {
            Rect::default()
        };
        let mut footer_toggle = Toggle::new(layout.text_to_footer);
        footer_toggle.place(footer_row.right(), footer_row.center().y, t);

        let spacing = typography.line_spacing as f32 / 100.0;
        let font_px = typography.font_px(t.dpi);
        let mut view = Self {
            l10n,
            layout: layout.clone(),
            screen,
            frame,
            line_pitch: font_px as f32 * 1.2 * spacing,
            font_px,
            justify: typography.alignment != Alignment::Left,
            fixed_page,
            rtl: false,
            book_rtl: false,
            top_bar,
            sketch,
            half,
            scale,
            blank,
            target: t.target,
            caption,
            controls,
            bars_hdr,
            bars_row,
            bar_cells,
            bar_pad,
            bar_press: [Press::default(), Press::default()],
            bars,
            prog_hdr,
            marks_hit,
            marks_press: Press::default(),
            marks,
            progress,
            margins_hdr,
            reset_pill,
            reset_hit,
            reset_press: Press::default(),
            margin_labels,
            show_unit,
            margins,
            show_two_pages: show_margins,
            two_label,
            two_hit,
            two_toggle,
            two_press: Press::default(),
            footer_row,
            footer_toggle,
            footer_press: Press::default(),
            press: Press::default(),
            pressed: None,
            picker: None,
        };
        view.sync();
        view
    }

    fn can_reset(&self) -> bool {
        !self.margins.is_empty() && self.layout.margins != Margins::default()
    }

    fn margin(&mut self, k: usize) -> &mut u32 {
        let m = &mut self.layout.margins;
        [&mut m.sides, &mut m.top, &mut m.bottom].into_iter().nth(k).expect("three margins")
    }

    fn bar(&mut self, k: usize) -> &mut Bar {
        if k == 0 { &mut self.layout.top } else { &mut self.layout.bottom }
    }

    /// Brings the controls in line with the layout.
    fn sync(&mut self) {
        self.bars[0].on = self.layout.top.on;
        self.bars[1].on = self.layout.bottom.on;
        self.marks.on = self.layout.chapter_marks;
        self.marks.enabled = self.layout.progress != ProgressLine::Off;
        self.two_toggle.on = self.layout.two_pages;
        self.footer_toggle.on = self.layout.text_to_footer;
        self.footer_toggle.enabled = self.layout.has_footer();
        self.progress.selected = line_index(self.layout.progress);
        let show_unit = self.show_unit;
        for k in 0..self.margins.len() {
            let value = *self.margin(k);
            let stepper = &mut self.margins[k];
            stepper.value = if show_unit {
                self.l10n.fmt("layout-margin-mm", &[("value", value.into())])
            } else {
                value.to_string()
            };
            stepper.can_less = value > MIN_MARGIN_MM;
            stepper.can_more = value < MAX_MARGIN_MM;
        }
    }

    fn step(&mut self, k: usize, step: Step) {
        let m = self.margin(k);
        *m = if step == Step::Less { m.saturating_sub(1) } else { *m + 1 }.clamp(MIN_MARGIN_MM, MAX_MARGIN_MM);
        self.sync();
    }

    /// Bars and the progress line are independent: a line whose bar is off
    /// gets a thin strip of its own.
    fn set_bar(&mut self, k: usize, on: bool) {
        self.bar(k).on = on;
        self.sync();
    }
    fn set_line(&mut self, line: ProgressLine) {
        self.layout.progress = line;
        self.sync();
    }

    /// The top and bottom pieces of the sketch.
    fn pieces(&self) -> [Rect; 2] {
        let sk = self.sketch;
        [Rect::new(sk.x, sk.y, sk.w, self.half), Rect::new(sk.x, sk.bottom() - self.half, sk.w, self.half)]
    }

    /// How much of the page each piece shows, in page pixels.
    fn half_page(&self) -> i32 {
        (self.half as f32 / self.scale) as i32
    }

    /// Maps a rectangle on the page to the sketch: the upper half of the page
    /// to the top piece, the lower half to the bottom piece.
    fn map(&self, r: Rect) -> Rect {
        let s = |v: i32| (v as f32 * self.scale).round() as i32;
        let (x, right) = (self.sketch.x + s(r.x), self.sketch.x + s(r.right()));
        let (y, bottom) = if r.center().y < self.screen.h / 2 {
            (self.sketch.y + s(r.y), self.sketch.y + s(r.bottom()))
        } else {
            let from_bottom = |v: i32| self.sketch.bottom() - s(self.screen.h - v);
            (from_bottom(r.y), from_bottom(r.bottom()))
        };
        Rect::new(x, y, right - x, bottom - y)
    }

    /// The page's geometry as the sketch shows it: on short screens the blank
    /// space above and below the bars is shortened (see `blank`).
    fn sketch_geometry(&self, dpi: f32) -> PageGeometry {
        if self.fixed_page {
            return self.layout.fixed_geometry(self.screen.w, self.screen.h, dpi);
        }
        let mut g = self.layout.geometry(self.screen.w, self.screen.h, dpi);
        let m = &self.layout.margins;
        // What leaves each half of a margin: outside the bar, and by the text.
        let [top, bottom] = [m.top, m.bottom].map(|mm| {
            let half = mm as f32 / 2.0 * dpi / 25.4;
            (half * (1.0 - self.blank)).round() as i32
        });
        let shift = |r: Rect| r.moved(0, if r.center().y < self.screen.h / 2 { -top } else { bottom });
        g.top -= 2 * top;
        // With the text reaching the footer, only the outer half is left.
        g.bottom -= if self.layout.text_reaches_footer() { bottom } else { 2 * bottom };
        [g.top_bar, g.bottom_bar, g.progress_line] = [g.top_bar, g.bottom_bar, g.progress_line].map(|r| r.map(shift));
        g
    }

    /// The bars that are on, as drawn in the sketch: (bar, rect).
    fn sketch_bars(&self, dpi: f32) -> Vec<(usize, Rect)> {
        let g = self.sketch_geometry(dpi);
        [g.top_bar, g.bottom_bar].into_iter().enumerate().filter_map(|(k, r)| Some((k, self.map(r?)))).collect()
    }

    /// Tap areas for the slots of the bars that are on: the bar's thirds,
    /// grown to a full touch target.
    fn slot_rects(&self, dpi: f32) -> Vec<(usize, usize, Rect)> {
        self.sketch_bars(dpi)
            .into_iter()
            .flat_map(|(k, r)| {
                let target = self.target;
                r.columns(3, 0).into_iter().enumerate().map(move |(slot, c)| (k, slot, c.at_least(0, target)))
            })
            .collect()
    }

    fn open_picker(&mut self, bar: usize, slot: usize, anchor: Point, t: &Theme, data: &BarData) {
        let mut items = vec![(None, self.l10n.t("layout-picker-nothing").into_owned())];
        items.extend(BarItem::ALL.iter().map(|&item| {
            let name = bar_item_label(item, self.l10n);
            let label = match data.text(item) {
                Some(text) => format!("{name} — {}{}", crate::gfx::isolate_bidi(&text.head), text.tail),
                None => name.into_owned(),
            };
            (None, label)
        }));
        let mut menu = PopupMenu::open(items, anchor, self.screen, t);
        let current = self.bar(bar).slots[slot];
        menu.set_checked(Some(current.and_then(|c| BarItem::ALL.iter().position(|&i| i == c)).map_or(0, |i| i + 1)));
        self.picker = Some(Picker { bar, slot, menu });
    }

    /// Shows `layout` (setup couldn't save a change).
    pub fn reset(&mut self, layout: &PageLayout) {
        self.layout = layout.clone();
        self.sync();
    }

    pub fn picker_open(&self) -> bool {
        self.picker.is_some()
    }

    #[allow(clippy::type_complexity)]
    pub fn visual_state(
        &self,
    ) -> (Option<(usize, usize, Option<usize>)>, bool, Option<(usize, usize)>, bool, PageLayout, Vec<Option<Step>>)
    {
        (
            self.picker.as_ref().map(|p| (p.bar, p.slot, p.menu.is_pressed())),
            self.top_bar.as_ref().is_some_and(TopBar::is_pressed),
            self.pressed,
            self.can_reset() && self.reset_press.is_down(),
            self.layout.clone(),
            self.margins.iter().map(Stepper::pressed).collect(),
        )
    }

    pub fn on_gesture(&mut self, g: &Gesture, t: &Theme, data: &BarData) -> Option<LayoutEvent> {
        if let Some(picker) = &mut self.picker {
            match picker.menu.on_gesture(g, t) {
                Some(MenuEvent::Chosen(i)) => {
                    let (bar, slot) = (picker.bar, picker.slot);
                    self.picker = None;
                    self.bar(bar).slots[slot] = i.checked_sub(1).map(|k| BarItem::ALL[k]);
                }
                Some(MenuEvent::Dismissed) => self.picker = None,
                Some(MenuEvent::Switched(_) | MenuEvent::Paged) | None => {}
            }
            return None;
        }
        if let Some(top_bar) = &mut self.top_bar
            && top_bar.on_gesture(g)
        {
            return Some(LayoutEvent::Close);
        }
        let slots = self.slot_rects(t.dpi);
        if let Gesture::Down(p) = *g {
            self.pressed = slots.iter().find(|s| s.2.contains(p)).map(|s| (s.0, s.1));
        }
        if let Some((bar, slot)) = self.pressed
            && let Some(&(_, _, rect)) = slots.iter().find(|s| (s.0, s.1) == (bar, slot))
        {
            let event = self.press.on_gesture(g, rect);
            if !self.press.is_down() {
                self.pressed = None;
            }
            if let Some(PressEvent::Tap | PressEvent::LongPressEnd) = event {
                self.open_picker(bar, slot, rect.center(), t, data);
            }
            return None;
        }
        for k in 0..2 {
            if matches!(
                self.bar_press[k].on_gesture(g, self.bar_cells[k]),
                Some(PressEvent::Tap | PressEvent::LongPressEnd)
            ) {
                self.set_bar(k, !self.bars[k].on);
            }
        }
        if self.marks.enabled {
            if matches!(
                self.marks_press.on_gesture(g, self.marks_hit),
                Some(PressEvent::Tap | PressEvent::LongPressEnd)
            ) {
                self.layout.chapter_marks = !self.layout.chapter_marks;
                self.sync();
            }
        } else {
            self.marks_press = Press::default();
        }
        if let Some(i) = self.progress.on_gesture(g) {
            self.set_line(LINES[i.min(2)]);
        }
        if self.show_two_pages {
            if matches!(self.two_press.on_gesture(g, self.two_hit), Some(PressEvent::Tap | PressEvent::LongPressEnd)) {
                self.layout.two_pages = !self.layout.two_pages;
                self.sync();
            }
        } else {
            self.two_press = Press::default();
        }
        if !self.footer_row.is_empty() && self.footer_toggle.enabled {
            if matches!(
                self.footer_press.on_gesture(g, self.footer_row),
                Some(PressEvent::Tap | PressEvent::LongPressEnd)
            ) {
                self.layout.text_to_footer = !self.layout.text_to_footer;
                self.sync();
            }
        } else {
            self.footer_press = Press::default();
        }
        if self.can_reset() {
            if matches!(
                self.reset_press.on_gesture(g, self.reset_hit),
                Some(PressEvent::Tap | PressEvent::LongPressEnd)
            ) {
                self.layout.margins = Margins::default();
                self.sync();
            }
        } else {
            self.reset_press = Press::default();
        }
        for k in 0..self.margins.len() {
            if let Some(step) = self.margins[k].on_gesture(g) {
                self.step(k, step);
            }
        }
        None
    }

    /// When a held stepper repeats next.
    pub fn deadline(&self) -> Option<Instant> {
        self.margins.iter().filter_map(Stepper::deadline).min()
    }
    /// Repeats held steppers; true when a value changed.
    pub fn on_tick(&mut self, now: Instant) -> bool {
        let mut changed = false;
        for k in 0..self.margins.len() {
            if let Some(step) = self.margins[k].on_tick(now) {
                self.step(k, step);
                changed = true;
            }
        }
        changed
    }

    pub fn draw(&self, cx: &mut DrawCx, data: &BarData) {
        let t = cx.theme;
        cx.fill(if self.top_bar.is_some() { self.screen } else { self.frame }, PAPER);
        if let Some(top_bar) = &self.top_bar {
            top_bar.draw(cx);
        }
        self.draw_sketch(cx, data);

        // Bars row: optional BARS heading (landscape), 2-up Top bar | Bottom bar.
        if let Some(hdr) = self.bars_hdr {
            cx.line(&cx.l10n.t("layout-bars-cap"), t.section, hdr, HAlign::Left);
        }
        for (k, label) in bar_labels(cx.l10n).iter().enumerate() {
            let cell = self.bar_cells[k];
            let left_x = if k == 0 { cell.x } else { cell.x + self.bar_pad };
            let label_w = (self.bars[k].rect().x - left_x - t.mm(1.2)).max(0);
            let label_rect = Rect::new(left_x, cell.y, label_w, cell.h);
            let style = if cx.text.width(label.as_ref(), t.body) <= label_w as f32 { t.body } else { t.small };
            cx.line(label.as_ref(), style, label_rect, HAlign::Left);
            self.bars[k].draw(cx);
        }
        let div_inset = self.bars_row.h / 4;
        let div_x = self.bar_cells[0].right() - t.hairline / 2;
        cx.fill(Rect::new(div_x, self.bars_row.y + div_inset, t.hairline, self.bars_row.h - 2 * div_inset), LINE);

        // Progress line header: PROGRESS LINE left, Chapter marks [toggle] right.
        let prog_lbl = cx.l10n.t("layout-progress-line-cap");
        let marks_lbl = cx.l10n.t("layout-chapter-marks");
        let marks_label_right = self.marks.rect().x - t.mm(1.6);
        let prog_title_w = cx.text.width(&prog_lbl, t.section).ceil() as i32;
        let marks_avail = (marks_label_right - self.prog_hdr.x - prog_title_w - t.mm(1.5)).max(0);
        let marks_style = if cx.text.width(&marks_lbl, t.small) <= marks_avail as f32 { t.small } else { t.caption };
        let marks_w = cx.text.width(&marks_lbl, marks_style).ceil() as i32;
        let prog_label_w = (marks_label_right - marks_w - t.mm(1.5) - self.prog_hdr.x).max(0);
        cx.line(
            &prog_lbl,
            t.section,
            Rect::new(self.prog_hdr.x, self.prog_hdr.y, prog_label_w, self.prog_hdr.h),
            HAlign::Left,
        );
        cx.line(
            &marks_lbl,
            marks_style.gray(if self.marks.enabled { INK } else { INK3 }),
            Rect::new(marks_label_right - marks_w, self.prog_hdr.y, marks_w, self.prog_hdr.h),
            HAlign::Right,
        );
        self.marks.draw(cx);
        self.progress.draw(cx);

        // Margins block (full-screen only): MARGINS[(MM)], the two-pages switch
        // and the Reset pill in the header, then the 3-col steppers.
        if let Some(hdr) = self.margins_hdr {
            let heading =
                if self.show_unit { cx.l10n.t("layout-margins-cap") } else { cx.l10n.t("layout-margins-mm-cap") };
            let reset_lbl = cx.l10n.t("layout-reset");
            let label_r = Rect::new(hdr.x, hdr.y, (self.two_label.x - hdr.x - t.mm(2.0)).max(0), hdr.h);
            cx.line(&heading, t.section, label_r, HAlign::Left);
            if self.show_two_pages {
                let two_lbl = cx.l10n.t("layout-two-pages");
                let two_style =
                    if cx.text.width(&two_lbl, t.small) <= self.two_label.w as f32 { t.small } else { t.caption };
                cx.line(&two_lbl, two_style, self.two_label, HAlign::Right);
                self.two_toggle.draw(cx);
            }
            let can_reset = self.can_reset();
            let radius = self.reset_pill.h as f32 / 2.0;
            let pressed = can_reset && self.reset_press.is_down();
            let reset_style = t.caption.weight(Weight::SemiBold);
            if pressed {
                cx.canvas.fill_rounded_rect(self.reset_pill, radius, INK_FILL);
                cx.hint(self.reset_pill, RefreshMode::Fast);
                cx.line(&reset_lbl, reset_style.gray(PAPER), self.reset_pill, HAlign::Center);
            } else if can_reset {
                cx.canvas.fill_rounded_rect(self.reset_pill, radius, PAPER);
                cx.canvas.stroke_rounded_rect(self.reset_pill, radius, t.border as f32, INK);
                cx.line(&reset_lbl, reset_style.gray(INK), self.reset_pill, HAlign::Center);
            } else {
                cx.canvas.fill_rounded_rect(self.reset_pill, radius, PAPER);
                cx.canvas.stroke_rounded_rect(self.reset_pill, radius, t.hairline as f32, LINE);
                cx.line(&reset_lbl, reset_style.gray(INK3), self.reset_pill, HAlign::Center);
            }
            for (rect, label) in self.margin_labels.iter().zip(margin_labels(cx.l10n)) {
                cx.line(label.as_ref(), t.small.gray(INK2), *rect, HAlign::Center);
            }
            self.margins.iter().for_each(|stepper| stepper.draw(cx));
            let label = cx.l10n.t("layout-text-to-footer");
            let row = self.footer_row;
            let label_rect = Rect::new(row.x, row.y, (self.footer_toggle.rect().x - row.x - t.mm(1.6)).max(0), row.h);
            let style = if cx.text.width(&label, t.body) <= label_rect.w as f32 { t.body } else { t.small };
            let gray = if self.footer_toggle.enabled { INK } else { INK3 };
            cx.line(&label, style.gray(gray), label_rect, HAlign::Left);
            self.footer_toggle.draw(cx);
        }

        if let Some(picker) = &self.picker {
            if let Some(&(_, _, rect)) = self.slot_rects(t.dpi).iter().find(|s| (s.0, s.1) == (picker.bar, picker.slot))
            {
                cx.canvas.stroke_rounded_rect(rect.inset_xy(0, t.mm(1.5)), t.radius, t.border as f32, INK);
            }
            picker.menu.draw(cx);
        }
    }

    /// Whether the sketch's page shows two pages: the one decision
    /// (effective_two_pages) with the book's own direction, never for a
    /// fixed page.
    fn two_pages_sketch(&self) -> bool {
        !self.fixed_page && self.layout.effective_two_pages(self.screen.w, self.screen.h, self.font_px, self.book_rtl)
    }

    /// The text columns the sketch draws, in page pixels: the whole column,
    /// or two columns split by crengine's gutter when two pages show.
    fn sketch_columns(&self, side: i32) -> Vec<Rect> {
        let column = (self.screen.w - 2 * side).max(0);
        if !self.two_pages_sketch() {
            return vec![Rect::new(side, 0, column, self.screen.h)];
        }
        let gutter = PageLayout::two_page_gutter(side, self.font_px);
        let left_w = ((column - gutter) / 2).max(0);
        let right_w = (column - gutter - left_w).max(0);
        vec![Rect::new(side, 0, left_w, self.screen.h), Rect::new(side + left_w + gutter, 0, right_w, self.screen.h)]
    }

    /// The page's top and bottom at near real size: margins to scale (top and
    /// bottom ones shortened on short screens), grey lines for text, and the
    /// bars with their real values. Empty slots show "+" in a thin outline; the
    /// middle of the page is left out, and the caption goes there.
    fn draw_sketch(&self, cx: &mut DrawCx, data: &BarData) {
        let t = cx.theme;
        let s = self.scale;
        let [top, bottom] = self.pieces();
        // Two cards, open where the page is cut.
        let open = t.radius_sheet as i32 + 2 * t.border;
        cx.canvas.stroke_rounded_rect(
            top.inset(-t.border).union(&top.moved(0, open)),
            t.radius_sheet,
            t.border as f32,
            INK,
        );
        cx.canvas.stroke_rounded_rect(
            bottom.inset(-t.border).union(&bottom.moved(0, -open)),
            t.radius_sheet,
            t.border as f32,
            INK,
        );
        let gap = Rect::new(top.x - 2 * t.border, top.bottom(), top.w + 4 * t.border, bottom.y - top.bottom());
        cx.fill(gap, PAPER);
        cx.line(&cx.l10n.t("layout-tap-slot-hint"), t.small.gray(INK2), self.caption, HAlign::Center);
        let g = self.sketch_geometry(t.dpi);
        let columns = self.sketch_columns(g.side);
        let height = self.screen.h;
        let half_page = self.half_page();
        let mut y = g.top as f32;
        for k in 0.. {
            if y + self.line_pitch > (height - g.bottom) as f32 + 0.5 {
                break;
            }
            let (line_top, line_bottom) = (y as i32, (y + self.line_pitch) as i32);
            y += self.line_pitch;
            if line_bottom > half_page && line_top < height - half_page {
                continue; // The middle of the page isn't shown.
            }
            // Paragraphs of seven lines: an indent, and a short last line.
            let indent = if k % 7 == 0 { (self.line_pitch * 1.5) as i32 } else { 0 };
            let share = if k % 7 == 6 {
                0.55
            } else if self.justify {
                1.0
            } else {
                [1.0, 0.93, 0.97, 0.9, 0.95, 0.98][k % 6]
            };
            // About an x-height of ink in the middle of the line.
            let ink = (self.line_pitch * 0.25) as i32;
            for column in &columns {
                let line = Rect::new(
                    column.x + indent,
                    line_top + (line_bottom - line_top - ink) / 2,
                    (column.w as f32 * share) as i32 - indent,
                    ink,
                );
                let mut r = self.map(line);
                r.h = r.h.max(2);
                cx.fill(r, LINE);
            }
        }
        let style = BarStyle::scaled(t, s, t.caption.size((t.caption.size * s).round()).gray(INK2));
        let pressed = self.pressed.filter(|_| self.press.is_down());
        // The line on its bar or in its own strip; slots only on bars.
        for rect in self.sketch_bars(t.dpi).into_iter().map(|b| b.1).chain(g.progress_line.map(|r| self.map(r))) {
            cx.fill(rect, PAPER);
        }
        if let Some(rect) = g.progress_line {
            let rect = self.map(rect);
            let at_bottom = self.layout.progress == ProgressLine::Bottom;
            bars::progress(cx, rect, at_bottom, self.layout.chapter_marks, self.rtl, data, &style);
        }
        for (k, rect) in self.sketch_bars(t.dpi) {
            let bar = if k == 0 { &self.layout.top } else { &self.layout.bottom };
            let thirds = rect.columns(3, 0);
            let texts: [Option<(ItemText, u8)>; 3] = std::array::from_fn(|slot| {
                let down = pressed == Some((k, slot));
                if down {
                    let r = thirds[slot];
                    cx.canvas.fill_rounded_rect(r, t.radius, INK_FILL);
                    cx.hint(r, RefreshMode::Fast);
                }
                let (text, gray) = match bar.slots[slot] {
                    None => {
                        // A small "+" box where the slot's text would start.
                        let h = (rect.h * 4 / 5).max(t.mm(2.5));
                        let w = 2 * h;
                        let x = [rect.x, rect.center().x - w / 2, rect.right() - w][slot];
                        let r = Rect::new(x, rect.center().y - h / 2, w, h);
                        let ink = if down { PAPER } else { INK3 };
                        cx.canvas.stroke_rounded_rect(r, h as f32 / 3.0, (t.border as f32 / 2.0).max(1.0), ink);
                        cx.line("+", style.text.gray(if down { PAPER } else { INK2 }), r, HAlign::Center);
                        return None;
                    }
                    Some(item) => match data.text(item) {
                        Some(text) => (text, style.text.gray),
                        // Items without a value yet show their name.
                        None => (ItemText::short(bar_item_label(item, cx.l10n).into_owned()), INK3),
                    },
                };
                Some((text, if down { PAPER } else { gray }))
            });
            bars::slots(cx, &texts, rect, &style);
        }
    }
}

/// Tap points for setup's tests.
#[cfg(test)]
impl LayoutView {
    pub(crate) fn bar_toggle(&self, k: usize) -> Rect {
        self.bars[k].rect()
    }
    pub(crate) fn slot(&self, t: &Theme, bar: usize, slot: usize) -> Rect {
        self.slot_rects(t.dpi).into_iter().find(|s| (s.0, s.1) == (bar, slot)).expect("the bar is on").2
    }
    /// Item `i` of the open picker, after "Nothing".
    pub(crate) fn picker_item(&self, t: &Theme, item: BarItem) -> Rect {
        let i = BarItem::ALL.iter().position(|&b| b == item).unwrap() + 1;
        self.picker.as_ref().expect("a picker is open").menu.item_rects(t)[i]
    }
    pub(crate) fn margin_more(&self, k: usize) -> Rect {
        self.margins[k].parts().2
    }
    pub(crate) fn reset_rect(&self) -> Rect {
        self.reset_pill
    }
}

/// The slot picker on the bottom bar's centre: each item's name fits its
/// row (the value after it may be cut short), for `screens/fit_tests.rs`.
#[cfg(test)]
pub(super) fn fit_samples(
    t: &Theme,
    screen: Rect,
    text: &mut crate::gfx::TextRenderer,
    l10n: L10n,
) -> Vec<crate::ui::fit::Parts> {
    use crate::ui::fit::Parts;
    let toc = sample_toc();
    let data = sample_data(&toc, l10n);
    let mut view = LayoutView::new(t, screen, &PageLayout::default(), &Typography::default(), l10n);
    let (_, _, centre) = view.slot_rects(t.dpi).into_iter().find(|s| (s.0, s.1) == (1, 1)).unwrap();
    view.open_picker(1, 1, centre.center(), t, &data);
    let menu = &view.picker.as_ref().unwrap().menu;
    let names =
        std::iter::once(l10n.t("layout-picker-nothing")).chain(BarItem::ALL.iter().map(|&i| bar_item_label(i, l10n)));
    names
        .enumerate()
        .map(|(k, name)| {
            let needed = text.width(&name, t.body).ceil() as i32;
            Parts::new("Page layout picker item", menu.rect(), []).title(menu.text_rect(k, t), needed)
        })
        .collect()
}

fn line_index(line: ProgressLine) -> usize {
    LINES.iter().position(|&l| l == line).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::{Position, TocEntry};

    fn data(toc: &[TocEntry]) -> BarData<'_> {
        BarData {
            toc,
            title: "Dune",
            author: "Frank Herbert",
            page: 4,
            pages: 20,
            progress: 2500,
            ..BarData::default()
        }
    }
    fn tap(view: &mut LayoutView, p: Point, t: &Theme, data: &BarData) -> Option<LayoutEvent> {
        view.on_gesture(&Gesture::Down(p), t, data);
        view.on_gesture(&Gesture::Tap(p), t, data)
    }
    /// The Page layout screen and setup's embedded editor on each screen.
    fn views() -> Vec<(Theme, LayoutView)> {
        [
            (1272, 1696, 300),
            (1696, 1272, 300),
            (600, 800, 167),
            (800, 600, 167),
            (1448, 1072, 300),
            (1860, 2480, 300),
            (2480, 1860, 300),
        ]
        .into_iter()
        .flat_map(|(w, h, dpi)| {
            let screen = Rect::new(0, 0, w, h);
            let t = Theme::for_dpi(dpi);
            let full = like(None, &t, screen, &PageLayout::default());
            let embedded = like(Some(&full), &t, screen, &PageLayout::default());
            [(t.clone(), full), (t, embedded)]
        })
        .collect()
    }
    /// A full view, or with `embedded_like` an embedded one in setup's body.
    fn like(embedded_like: Option<&LayoutView>, t: &Theme, screen: Rect, layout: &PageLayout) -> LayoutView {
        let l10n = L10n::default();
        match embedded_like {
            None => LayoutView::new(t, screen, layout, &Typography::default(), l10n),
            Some(_) => {
                let body = crate::screens::setup::body_rect(t, screen);
                LayoutView::embedded(t, screen, body, layout, &Typography::default(), l10n)
            }
        }
    }

    #[test]
    fn controls_hold_their_text_on_every_screen() {
        let mut text = crate::gfx::TextRenderer::new();
        let l10n = L10n::default();
        for (t, view) in views() {
            let size = (view.screen.w, view.screen.h);
            for (k, label) in bar_labels(l10n).iter().enumerate() {
                let cell = view.bar_cells[k];
                let left_x = if k == 0 { cell.x } else { cell.x + view.bar_pad };
                let label_w = view.bars[k].rect().x - left_x - t.mm(1.2);
                assert!(
                    text.width(label.as_ref(), t.small) <= label_w as f32,
                    "{size:?}: {label} cut short ({label_w})"
                );
            }
            // Progress line header fits both PROGRESS LINE and Chapter marks + toggle.
            let prog_w = text.width(&l10n.t("layout-progress-line-cap"), t.section);
            let marks_w = text.width(&l10n.t("layout-chapter-marks"), t.caption);
            let toggle_w = Toggle::size(&t).0 as f32;
            assert!(
                prog_w + marks_w + toggle_w + t.mm(3.0) as f32 <= view.prog_hdr.w as f32,
                "{size:?}: progress header too narrow ({})",
                view.prog_hdr.w
            );
            // Segment labels may shrink to 80% before they're cut.
            let segment = view.progress.rect().w / 3 - 2 * t.mm(1.0);
            assert!(
                text.width(&l10n.t("layout-progress-bottom"), t.button) * 0.8 <= segment as f32,
                "{size:?}: progress {segment}"
            );
            assert!(view.progress.rect().right() <= view.controls.right());
            // The two-pages switch shows exactly with the margins: never embedded.
            assert_eq!(view.show_two_pages, view.margins_hdr.is_some(), "{size:?}");
            // Margins (full-screen only): 3-col steppers and Reset pill.
            if let Some(hdr) = view.margins_hdr {
                let avail = view.two_label.x - hdr.x - t.mm(2.0);
                for lang in crate::i18n::locales() {
                    let heading =
                        if view.show_unit { lang.t("layout-margins-cap") } else { lang.t("layout-margins-mm-cap") };
                    assert!(text.width(&heading, t.section) <= avail as f32, "{size:?}: {heading} cut short");
                    // Two-pages label, at its smallest style.
                    let two_lbl = lang.t("layout-two-pages");
                    assert!(
                        text.width(&two_lbl, t.caption) <= view.two_label.w as f32,
                        "{size:?}: {two_lbl} cut short ({})",
                        view.two_label.w
                    );
                }
                let reset_w = text.width(&l10n.t("layout-reset"), t.caption.weight(Weight::SemiBold));
                assert!(reset_w + t.mm(3.0) as f32 <= view.reset_pill.w as f32, "{size:?}: Reset pill too narrow");
                let sample_val =
                    if view.show_unit { l10n.fmt("layout-margin-mm", &[("value", 20.into())]) } else { "20".into() };
                for stepper in &view.margins {
                    let (less, value, more) = stepper.parts();
                    assert!(less.w >= t.target && more.w >= t.target, "{size:?}: stepper sides {less:?} {more:?}");
                    assert!(text.width(&sample_val, t.button) <= value.w as f32, "{size:?}: value {value:?}");
                }
            }
        }
    }

    #[test]
    fn controls_fit_the_screen_without_overlapping() {
        for (t, view) in views() {
            let screen = view.screen;
            let size = (screen.w, screen.h);
            let frame = view.frame;
            assert!(
                view.sketch.y >= frame.y && view.controls.bottom() <= frame.bottom() && view.controls.y >= frame.y,
                "{size:?}: out of frame"
            );
            // Its text is only as readable as it is wide, however short the screen.
            assert!(view.sketch.w >= screen.w * 85 / 100, "{size:?}: narrow sketch {:?}", view.sketch);
            assert!(view.sketch.intersect(&view.controls).is_none(), "{size:?}");
            // Chapter marks clearance above Progress line (~1.5 mm) and non-overlapping touch target.
            let clearance = view.progress.rect().y - view.marks.rect().bottom();
            assert!(clearance >= t.mm(1.4), "{size:?}: marks clearance {clearance}px < 1.4mm");
            assert!(view.marks_hit.h >= t.target && view.marks_hit.w >= t.target, "{size:?}: marks hit");
            assert!(view.marks_hit.intersect(&view.progress.rect()).is_none(), "{size:?}: marks hits progress");
            assert!(view.marks_hit.intersect(&view.bars_row).is_none(), "{size:?}: marks hits bars");
            assert!(view.marks_hit.intersect(&view.sketch).is_none(), "{size:?}: marks hits sketch");
            if view.margins_hdr.is_some() {
                assert!(view.reset_hit.h >= t.target && view.reset_hit.w >= t.target, "{size:?}: reset hit");
                assert!(view.reset_hit.intersect(&view.progress.rect()).is_none(), "{size:?}: reset hits progress");
                for stepper in &view.margins {
                    assert!(view.reset_hit.intersect(&stepper.rect()).is_none(), "{size:?}: reset hits stepper");
                }
                // The footer row: a full touch target below the steppers.
                assert!(view.footer_row.h >= t.target, "{size:?}: footer row");
                assert!(view.margins.iter().all(|s| s.rect().bottom() <= view.footer_row.y), "{size:?}: footer row");
                // The two-pages switch in the header: a full touch target clear
                // of its neighbours.
                assert!(view.two_hit.h >= t.target && view.two_hit.w >= t.target, "{size:?}: two-pages hit");
                assert!(view.two_hit.intersect(&view.progress.rect()).is_none(), "{size:?}: two-pages hits progress");
                assert!(view.two_hit.intersect(&view.reset_hit).is_none(), "{size:?}: two-pages hits Reset");
                for stepper in &view.margins {
                    assert!(view.two_hit.intersect(&stepper.rect()).is_none(), "{size:?}: two-pages hits stepper");
                }
            }
            let [top, bottom] = view.pieces();
            assert!(view.caption.y >= top.bottom() && view.caption.bottom() <= bottom.y, "{size:?}");
            // At any margin each half holds its bar and line, and a larger
            // margin draws the bar further in.
            let embedded = view.top_bar.is_none().then_some(&view);
            let mut inward: Vec<[i32; 2]> = Vec::new();
            for margin in MIN_MARGIN_MM..=MAX_MARGIN_MM {
                let mut layout = PageLayout::default();
                layout.top.on = true;
                layout.progress = ProgressLine::Top;
                (layout.margins.top, layout.margins.bottom) = (margin, margin);
                let view = like(embedded, &t, screen, &layout);
                let [top, bottom] = view.pieces();
                let bars = view.sketch_bars(t.dpi);
                let line = view.map(view.sketch_geometry(t.dpi).progress_line.unwrap());
                assert!(line.y >= top.y && line.bottom() <= top.bottom(), "{size:?} {margin} mm: line {line:?}");
                let depths = [bars[0].1.y - top.y, bottom.bottom() - bars[1].1.bottom()];
                for (k, piece) in [top, bottom].into_iter().enumerate() {
                    let bar = bars[k].1;
                    assert!(bar.y >= piece.y && bar.bottom() <= piece.bottom(), "{size:?} {margin} mm: {bar:?}");
                    // Never back, and 2 mm always shows (1 mm can round away).
                    assert!(inward.last().is_none_or(|d| depths[k] >= d[k]), "{size:?} {margin} mm: bar {k}");
                    assert!(
                        inward.iter().rev().nth(1).is_none_or(|d| depths[k] > d[k]),
                        "{size:?} {margin} mm: bar {k}"
                    );
                }
                inward.push(depths);
            }
            // Slot taps are full targets and stay off the top bar and the controls.
            let mut layout = PageLayout::default();
            layout.top.on = true;
            let embedded = view.top_bar.is_none().then_some(&view);
            let view = like(embedded, &t, screen, &layout);
            // Embedded, a slot may reach into the gap under setup's top bar.
            let top_limit = if embedded.is_some() { screen.y + t.top_bar } else { frame.y };
            let slots = view.slot_rects(t.dpi);
            assert_eq!(slots.len(), 6);
            for (_, _, r) in &slots {
                assert!(r.h >= t.target, "{size:?}");
                assert!(r.y >= top_limit, "{size:?}: {r:?}");
                assert!(r.intersect(&view.controls).is_none(), "{size:?}: {r:?}");
                assert!(r.intersect(&view.bars[0].rect()).is_none());
            }
        }
    }

    #[test]
    fn the_picker_isolates_an_rtl_chapter_title_from_the_pages_left_after_it() {
        let toc =
            vec![TocEntry {
                title: "الفصل الأول".into(), level: 1, page: 2, position: Position::default(), y: None
            }];
        let data = data(&toc);
        let (t, mut view) = views().into_iter().next().unwrap();
        let (_, _, centre) = view.slot_rects(t.dpi).into_iter().find(|s| (s.0, s.1) == (1, 1)).unwrap();
        tap(&mut view, centre.center(), &t, &data);
        let picker = view.picker.as_ref().expect("a tap opens the picker");
        assert!(picker.menu.items[2].1.ends_with("— \u{2068}الفصل الأول\u{2069} · 15 pages left"));
    }

    #[test]
    fn picking_a_slot_sets_its_item_or_nothing() {
        let toc = vec![TocEntry {
            title: "The Desert Planet".into(),
            level: 1,
            page: 2,
            position: Position::default(),
            y: None,
        }];
        let data = data(&toc);
        for (t, mut view) in views() {
            // The bottom bar's centre slot.
            let (_, _, centre) = view.slot_rects(t.dpi).into_iter().find(|s| (s.0, s.1) == (1, 1)).unwrap();
            assert!(tap(&mut view, centre.center(), &t, &data).is_none());
            let picker = view.picker.as_ref().expect("a tap opens the picker");
            assert_eq!(picker.menu.items.len(), BarItem::ALL.len() + 1);
            assert_eq!(picker.menu.items[0].1, "Nothing");
            assert_eq!(picker.menu.items[8].1, "Percent — 25%");
            assert!(picker.menu.items[2].1.ends_with("— The Desert Planet · 15 pages left"));
            assert_eq!(picker.menu.items[12].1, "Clock (24 h)", "items without a value yet show just the name");
            // Choose Page / total (item 9: after "Nothing").
            let item = item_center(&view, &t, 9);
            tap(&mut view, item, &t, &data);
            assert!(view.picker.is_none());
            assert_eq!(view.layout.bottom.slots[1], Some(BarItem::PageTotal));
            // Now clear the left slot.
            let (_, _, left) = view.slot_rects(t.dpi).into_iter().find(|s| (s.0, s.1) == (1, 0)).unwrap();
            tap(&mut view, left.center(), &t, &data);
            let nothing = item_center(&view, &t, 0);
            tap(&mut view, nothing, &t, &data);
            assert_eq!(view.layout.bottom.slots, [None, Some(BarItem::PageTotal), Some(BarItem::Percent)]);
            // An empty slot opens the picker too; tapping outside closes it unchanged.
            tap(&mut view, left.center(), &t, &data);
            assert!(view.picker.is_some());
            let outside = Point::new(view.screen.x + 1, view.screen.y + 1);
            tap(&mut view, outside, &t, &data);
            assert!(view.picker.is_none());
            assert_eq!(view.layout.bottom.slots[0], None);
            assert!(
                !view.layout.moves_text(&PageLayout::default(), 600, 800, 40, false),
                "slot picks never re-lay out"
            );
        }
    }

    fn item_center(view: &LayoutView, t: &Theme, i: usize) -> Point {
        view.picker.as_ref().unwrap().menu.item_rects(t)[i].center()
    }

    #[test]
    fn a_bar_that_is_off_has_no_slots() {
        let (t, mut view) = views().remove(0);
        assert!(view.slot_rects(t.dpi).iter().all(|s| s.0 == 1), "the top bar is off by default");
        let toggle = view.bars[0].rect().center();
        tap(&mut view, toggle, &t, &data(&[]));
        assert!(view.layout.top.on);
        assert_eq!(view.slot_rects(t.dpi).len(), 6);
    }

    #[test]
    fn steppers_toggles_and_the_line_edit_the_copy() {
        let (t, mut view) = views().remove(0);
        let d = data(&[]);
        assert!(!view.can_reset(), "Reset is disabled at default margins");
        let less = |v: &LayoutView, k: usize| {
            let r = v.margins[k].rect();
            Point::new(r.x + t.mm(3.0), r.center().y)
        };
        let more = |v: &LayoutView, k: usize| {
            let r = v.margins[k].rect();
            Point::new(r.right() - t.mm(3.0), r.center().y)
        };
        let p = more(&view, 0);
        tap(&mut view, p, &t, &d);
        let p = more(&view, 1);
        tap(&mut view, p, &t, &d);
        let p = more(&view, 2);
        tap(&mut view, p, &t, &d);
        assert_eq!((view.layout.margins.sides, view.layout.margins.top, view.layout.margins.bottom), (4, 3, 3));
        assert_eq!(view.margins[0].value, if view.show_unit { "4 mm" } else { "4" });
        assert!(view.can_reset());
        // The two-pages switch flips on its touch rect, like Chapter marks.
        let two_pt = view.two_hit.center();
        tap(&mut view, two_pt, &t, &d);
        assert!(view.layout.two_pages && view.two_toggle.on);
        // Pressing Reset updates visual_state and tapping restores the default
        // margins; the two-pages switch stays as it was.
        let reset_pt = view.reset_hit.center();
        let before = view.visual_state();
        view.on_gesture(&Gesture::Down(reset_pt), &t, &d);
        assert_ne!(view.visual_state(), before);
        view.on_gesture(&Gesture::Tap(reset_pt), &t, &d);
        assert_eq!(view.layout.margins, Margins::default());
        assert!(view.layout.two_pages && view.two_toggle.on, "Reset is for the margins only");
        assert!(!view.can_reset(), "Reset disables once back at defaults");
        tap(&mut view, two_pt, &t, &d);
        assert!(!view.layout.two_pages && !view.two_toggle.on);
        // The footer switch flips anywhere on its row, and only with a footer.
        let footer_pt = Point::new(view.footer_row.x + t.mm(2.0), view.footer_row.center().y);
        tap(&mut view, footer_pt, &t, &d);
        assert!(view.layout.text_to_footer && view.footer_toggle.on);
        let (bar_on, line) = (view.layout.bottom.on, view.layout.progress);
        view.set_bar(1, false);
        assert!(view.footer_toggle.enabled, "the progress line alone is a footer");
        view.set_line(ProgressLine::Off);
        tap(&mut view, footer_pt, &t, &d);
        assert!(view.layout.text_to_footer && !view.footer_toggle.enabled);
        view.set_bar(1, bar_on);
        view.set_line(line);
        tap(&mut view, footer_pt, &t, &d);
        assert!(!view.layout.text_to_footer && !view.footer_toggle.on);
        // Limits hold, and the stepper side greys out there.
        for _ in 0..30 {
            let p = less(&view, 1);
            tap(&mut view, p, &t, &d);
        }
        assert_eq!(view.layout.margins.top, MIN_MARGIN_MM);
        assert!(!view.margins[1].can_less);
        // The line and the bars are independent: a line on a bar that is off
        // stays, with no slots of its own.
        let seg = view.progress.rect().columns(3, 0);
        tap(&mut view, seg[1].center(), &t, &d);
        assert_eq!(view.layout.progress, ProgressLine::Top);
        assert!(!view.layout.top.on && !view.bars[0].on);
        assert!(view.slot_rects(t.dpi).iter().all(|s| s.0 == 1), "no slots on the line's strip");
        // Tapping anywhere in a bar half-row (not just the toggle pill) flips it.
        let label_side = Point::new(view.bar_cells[1].x + t.mm(2.0), view.bar_cells[1].center().y);
        tap(&mut view, label_side, &t, &d);
        assert!(!view.layout.bottom.on);
        assert_eq!((view.layout.progress, view.progress.selected), (ProgressLine::Top, 1));
        // The chapter marks toggle flips when Progress line is on, and ignores taps when Off.
        assert!(view.layout.chapter_marks && view.marks.enabled);
        let marks = view.marks_hit.center();
        tap(&mut view, marks, &t, &d);
        assert!(!view.layout.chapter_marks && !view.marks.on);
        tap(&mut view, seg[0].center(), &t, &d);
        assert_eq!(view.layout.progress, ProgressLine::Off);
        assert!(!view.marks.enabled);
        tap(&mut view, marks, &t, &d);
        assert!(!view.layout.chapter_marks, "Chapter marks ignores taps when Progress line is Off");
        // The back arrow closes.
        let back = Point::new(t.margin + t.target / 2 - t.mm(2.0), view.top_bar.as_ref().unwrap().rect().center().y);
        assert!(matches!(tap(&mut view, back, &t, &d), Some(LayoutEvent::Close)));
    }

    #[test]
    fn holding_a_stepper_repeats() {
        let (t, mut view) = views().remove(0);
        let d = data(&[]);
        let r = view.margins[0].rect();
        let p = Point::new(r.right() - t.mm(3.0), r.center().y);
        view.on_gesture(&Gesture::Down(p), &t, &d);
        view.on_gesture(&Gesture::LongPress(p), &t, &d);
        assert_eq!(view.layout.margins.sides, 4);
        let at = view.deadline().expect("repeating");
        assert!(view.on_tick(at));
        assert_eq!(view.layout.margins.sides, 5);
        view.on_gesture(&Gesture::End(p), &t, &d);
        assert!(view.deadline().is_none());
    }

    #[test]
    fn fixed_page_layout_hides_margins_and_sketches_fixed_geometry() {
        let screen = Rect::new(0, 0, 1272, 1696);
        let t = Theme::for_dpi(300);
        let layout = PageLayout { margins: Margins { sides: 18, top: 18, bottom: 18 }, ..Default::default() };
        let view = LayoutView::for_fixed_page(&t, screen, &layout, &Typography::default(), L10n::default());
        assert!(view.top_bar.is_some());
        assert!(view.margins_hdr.is_none());
        assert!(view.margins.is_empty());
        assert!(!view.show_two_pages, "fixed pages hide the text-only switch");
        assert_eq!(view.sketch_geometry(t.dpi).top, 0);
        assert!(view.sketch.intersect(&view.controls).is_none());
    }

    #[test]
    fn the_sketch_shows_two_columns_only_when_the_decision_is_on() {
        let t = Theme::for_dpi(300);
        let on = PageLayout { two_pages: true, ..PageLayout::default() };
        let landscape = Rect::new(0, 0, 1696, 1272);
        let view = |screen: Rect, layout: &PageLayout, typography: &Typography| {
            LayoutView::new(&t, screen, layout, typography, L10n::default())
        };
        // Landscape, switch on: two columns at the side margins, split by the gutter.
        let v = view(landscape, &on, &Typography::default());
        let side = v.sketch_geometry(t.dpi).side;
        let font_px = Typography::default().font_px(t.dpi);
        let cols = v.sketch_columns(side);
        assert_eq!(cols.len(), 2, "landscape with the switch on");
        assert_eq!((cols[0].x, cols[1].right()), (side, landscape.w - side));
        assert_eq!(cols[1].x - cols[0].right(), PageLayout::two_page_gutter(side, font_px), "{cols:?}");
        // Portrait, the switch off, a huge font and a fixed page each show one column.
        let portrait = Rect::new(0, 0, 1272, 1696);
        assert_eq!(view(portrait, &on, &Typography::default()).sketch_columns(side).len(), 1, "portrait");
        assert_eq!(
            view(landscape, &PageLayout::default(), &Typography::default()).sketch_columns(side).len(),
            1,
            "off"
        );
        let huge = Typography { size_pt: 48.0, ..Typography::default() };
        assert_eq!(view(landscape, &on, &huge).sketch_columns(side).len(), 1, "a font over 20 em");
        let fixed = LayoutView::for_fixed_page(&t, landscape, &on, &Typography::default(), L10n::default());
        assert_eq!(fixed.sketch_columns(side).len(), 1, "fixed pages");
        // The book's own direction bars two pages; flip-page-turns does not.
        let rtl_book = view(landscape, &on, &Typography::default()).with_book_rtl(true);
        assert_eq!(rtl_book.sketch_columns(side).len(), 1, "an RTL book");
        let flipped = view(landscape, &on, &Typography::default()).with_rtl(true);
        assert_eq!(flipped.sketch_columns(side).len(), 2, "flip-page-turns on its own");
    }
}
