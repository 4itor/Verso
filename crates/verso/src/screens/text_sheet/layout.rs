//! Building the Text sheet: where both tabs' controls go.

use super::*;

/// Width below which 2-up steppers tighten side caps to 9.2 mm (6" portrait).
const NARROW_MAX_MM: f32 = 100.0;

impl TextSheet {
    pub fn new(t: &Theme, screen: Rect, typography: &Typography, l10n: L10n) -> Self {
        Self::build(t, screen, typography, false, l10n)
    }

    /// Embedded in Settings → Reading → Text: no close button, and tapping
    /// above the controls stays on the screen.
    pub fn embedded(t: &Theme, screen: Rect, typography: &Typography, l10n: L10n) -> Self {
        Self::build(t, screen, typography, true, l10n)
    }

    fn build(t: &Theme, screen: Rect, typography: &Typography, embedded: bool, l10n: L10n) -> Self {
        let wide = screen.w > screen.h;
        let narrow = screen.w < t.mm(NARROW_MAX_MM);
        let m = t.margin;
        let cw = screen.w - 2 * m;
        let top_pad = t.mm(if wide { 1.5 } else { 2.0 });
        let bottom_pad = t.mm(if wide { 2.5 } else { 3.0 });
        let head_h = t.button_h;
        let head_gap = t.mm(if wide { 1.2 } else { 1.6 });
        let body_gap = t.mm(if wide { 1.2 } else { 1.6 });
        let caption_h = (t.section.size * 1.2).ceil() as i32;
        let caption_gap = t.mm(0.7);
        let ctl_h = t.button_h;
        let field_h = caption_h + caption_gap + ctl_h;
        let toggle_h = t.target.max(t.mm(9.5));
        let div_gap = t.mm(if wide { 0.6 } else { 0.8 });
        let col_gap2 = t.mm(3.2);
        let col_gap3 = t.mm(2.8);
        let side_w = t.mm(if narrow { 9.2 } else { 9.5 }).max(t.target);

        let text_h = if wide {
            top_pad
                + head_h
                + head_gap
                + field_h
                + body_gap
                + field_h
                + body_gap
                + t.hairline
                + div_gap
                + toggle_h
                + bottom_pad
        } else {
            top_pad
                + head_h
                + head_gap
                + ctl_h
                + body_gap
                + field_h
                + body_gap
                + field_h
                + body_gap
                + t.hairline
                + div_gap
                + toggle_h
                + bottom_pad
        };
        let margins_h = body_gap + t.hairline + div_gap + toggle_h;
        let format_h = if wide {
            top_pad + head_h + head_gap + field_h + body_gap + field_h + margins_h + bottom_pad
        } else {
            top_pad
                + head_h
                + head_gap
                + ctl_h
                + body_gap
                + field_h
                + body_gap
                + field_h
                + body_gap
                + ctl_h
                + margins_h
                + bottom_pad
        };

        let panel_text = screen.split_bottom(text_h).0;
        let panel_format = screen.split_bottom(format_h).0;
        let sheets = [Sheet::panel(panel_text, screen), Sheet::panel(panel_format, screen)];

        let header_row = |panel: Rect| {
            let y = panel.y + top_pad;
            let close = Rect::new(screen.right() - m - t.target, y + (head_h - t.target) / 2, t.target, t.target);
            let tabs_w = (close.x - m - t.mm(3.0)).min(t.mm(60.0));
            let tabs = Rect::new(m, y, tabs_w, head_h);
            (tabs, close)
        };
        let (tabs_text, close_text) = header_row(panel_text);
        let (tabs_format, close_format) = header_row(panel_format);
        let tabs_rects = [tabs_text, tabs_format];
        let close_rects = [close_text, close_format];

        let mut tabs =
            Segmented::texts(&[&*l10n.t("text-sheet-tab-text"), &*l10n.t("text-sheet-tab-format")], TAB_TEXT);
        tabs.place(tabs_rects[TAB_TEXT]);
        let mut close = IconButton::new(Icon::Close);
        close.round = true;
        close.place(close_rects[TAB_TEXT]);

        let mut captions = Vec::new();
        let mut inline_labels = Vec::new();

        // Tab 1 (Text): Frequency-first layout.
        let mut y = panel_text.y + top_pad + head_h + head_gap;
        let (font_rect, size_rect, weight_rect) = if wide {
            let cols = Rect::new(m, y, cw, field_h).columns(3, col_gap3);
            let [c0, c1, c2] = [cols[0], cols[1], cols[2]];
            captions.push((TAB_TEXT, Rect::new(c0.x, y, c0.w, caption_h), l10n.t("text-sheet-font-cap")));
            captions.push((TAB_TEXT, Rect::new(c1.x, y, c1.w, caption_h), l10n.t("text-sheet-size-cap")));
            captions.push((TAB_TEXT, Rect::new(c2.x, y, c2.w, caption_h), l10n.t("text-sheet-weight-cap")));
            let cy = y + caption_h + caption_gap;
            y += field_h + body_gap;
            (Rect::new(c0.x, cy, c0.w, ctl_h), Rect::new(c1.x, cy, c1.w, ctl_h), Rect::new(c2.x, cy, c2.w, ctl_h))
        } else {
            let font_rect = Rect::new(m, y, cw, ctl_h);
            y = font_rect.bottom() + body_gap;
            let cols = Rect::new(m, y, cw, field_h).columns(2, col_gap2);
            let [c0, c1] = [cols[0], cols[1]];
            captions.push((TAB_TEXT, Rect::new(c0.x, y, c0.w, caption_h), l10n.t("text-sheet-size-cap")));
            captions.push((TAB_TEXT, Rect::new(c1.x, y, c1.w, caption_h), l10n.t("text-sheet-weight-cap")));
            let cy = y + caption_h + caption_gap;
            y += field_h + body_gap;
            (font_rect, Rect::new(c0.x, cy, c0.w, ctl_h), Rect::new(c1.x, cy, c1.w, ctl_h))
        };

        let cols = Rect::new(m, y, cw, field_h).columns(2, col_gap2);
        let [c0, c1] = [cols[0], cols[1]];
        captions.push((TAB_TEXT, Rect::new(c0.x, y, c0.w, caption_h), l10n.t("text-sheet-line-spacing-cap")));
        captions.push((TAB_TEXT, Rect::new(c1.x, y, c1.w, caption_h), l10n.t("text-sheet-contrast-cap")));
        let cy = y + caption_h + caption_gap;
        let line_spacing_rect = Rect::new(c0.x, cy, c0.w, ctl_h);
        let contrast_rect = Rect::new(c1.x, cy, c1.w, ctl_h);
        y += field_h + body_gap;

        let toggle_divider = Rect::new(m, y, cw, t.hairline);
        y = toggle_divider.bottom() + div_gap;
        let tcols = Rect::new(m, y, cw, toggle_h).columns(2, col_gap2);
        let hyphenate = ToggleCell::new(l10n.t("text-sheet-hyphenation"), typography.hyphenate, tcols[0], t);
        let book_styles = ToggleCell::new(l10n.t("text-sheet-book-styles"), typography.book_styles, tcols[1], t);

        // Tab 2 (Format).
        let mut y = panel_format.y + top_pad + head_h + head_gap;
        let (word_spacing_rect, alignment_rect, paragraphs_rect, paragraph_spacing_rect) = if wide {
            let gap = t.mm(3.0);
            let ws_w = ((cw - gap) as f32 / 2.45).round() as i32;
            let align_w = cw - gap - ws_w;
            let ax = m + ws_w + gap;
            captions.push((TAB_FORMAT, Rect::new(m, y, ws_w, caption_h), l10n.t("text-sheet-word-spacing-cap")));
            captions.push((TAB_FORMAT, Rect::new(ax, y, align_w, caption_h), l10n.t("text-sheet-alignment-cap")));
            let cy = y + caption_h + caption_gap;
            let ws_rect = Rect::new(m, cy, ws_w, ctl_h);
            let align_rect = Rect::new(ax, cy, align_w, ctl_h);
            y += field_h + body_gap;
            // Paragraph spacing under Word spacing, Paragraphs under Alignment.
            captions.push((TAB_FORMAT, Rect::new(m, y, ws_w, caption_h), l10n.t("text-sheet-paragraph-spacing-cap")));
            captions.push((TAB_FORMAT, Rect::new(ax, y, align_w, caption_h), l10n.t("text-sheet-paragraphs-cap")));
            let cy = y + caption_h + caption_gap;
            let ps_rect = Rect::new(m, cy, ws_w, ctl_h);
            let para_rect = Rect::new(ax, cy, align_w, ctl_h);
            (ws_rect, align_rect, para_rect, ps_rect)
        } else {
            let gap = t.mm(3.0);
            let ctl_w = (cw - t.mm(26.0)).min(t.mm(62.0));
            let ws_rect = Rect::new(screen.right() - m - ctl_w, y, ctl_w, ctl_h);
            inline_labels.push((
                TAB_FORMAT,
                Rect::new(m, y, ws_rect.x - m - gap, ctl_h),
                l10n.t("text-sheet-word-spacing"),
            ));
            y += ctl_h + body_gap;
            captions.push((TAB_FORMAT, Rect::new(m, y, cw, caption_h), l10n.t("text-sheet-alignment-cap")));
            let align_rect = Rect::new(m, y + caption_h + caption_gap, cw, ctl_h);
            y += field_h + body_gap;
            captions.push((TAB_FORMAT, Rect::new(m, y, cw, caption_h), l10n.t("text-sheet-paragraphs-cap")));
            let para_rect = Rect::new(m, y + caption_h + caption_gap, cw, ctl_h);
            y += field_h + body_gap;
            let ps_rect = Rect::new(ws_rect.x, y, ctl_w, ctl_h);
            let label = l10n.t("text-sheet-paragraph-spacing");
            inline_labels.push((TAB_FORMAT, Rect::new(m, y, ps_rect.x - m - gap, ctl_h), label));
            (ws_rect, align_rect, para_rect, ps_rect)
        };
        let margins_divider = Rect::new(m, paragraph_spacing_rect.bottom() + body_gap, cw, t.hairline);
        let tcols = Rect::new(m, margins_divider.bottom() + div_gap, cw, toggle_h).columns(2, col_gap2);
        let book_margins = ToggleCell::new(l10n.t("text-sheet-book-margins"), typography.book_margins, tcols[0], t);
        let book_line_spacing =
            ToggleCell::new(l10n.t("text-sheet-book-line-spacing"), typography.book_line_spacing, tcols[1], t);

        let sign = |text: &str| SideLabel { text: text.into(), style: t.heading };
        let number = |tab: usize,
                      label: &'static str,
                      rect: Rect,
                      steps: Steps,
                      get: fn(&Typography) -> i32,
                      set: fn(&mut Typography, i32),
                      show: fn(i32, L10n) -> String| {
            let mut stepper = Stepper::new(sign("−"), sign("+"), "");
            stepper.place(rect, side_w);
            let mut n = Number { label, stepper, steps, get, set, show, enabled: |_| true };
            n.sync(typography, l10n);
            (tab, n)
        };
        let numbers = vec![
            number(
                TAB_TEXT,
                "Size",
                size_rect,
                Typography::SIZE,
                |t| t.size_pt.round() as i32,
                |t, v| t.size_pt = v as f32,
                |v, l10n| l10n.fmt("text-sheet-pt", &[("value", v.into())]),
            ),
            number(
                TAB_TEXT,
                "Weight",
                weight_rect,
                Typography::WEIGHT,
                |t| t.weight,
                |t, v| t.weight = v,
                |v, _| v.to_string(),
            ),
            number(
                TAB_TEXT,
                "Line spacing",
                line_spacing_rect,
                Typography::LINE_SPACING,
                |t| t.line_spacing,
                |t, v| t.line_spacing = v,
                |v, _| format!("{v}%"),
            ),
            number(
                TAB_TEXT,
                "Contrast",
                contrast_rect,
                Typography::CONTRAST,
                |t| t.contrast,
                |t, v| t.contrast = v,
                |v, _| match v {
                    0 => "0".into(),
                    v if v < 0 => format!("−{}", -v),
                    v => format!("+{v}"),
                },
            ),
            number(
                TAB_FORMAT,
                "Word spacing",
                word_spacing_rect,
                Typography::WORD_SPACING,
                |t| t.word_spacing,
                |t, v| t.word_spacing = v,
                |v, _| format!("{v}%"),
            ),
            {
                let (tab, mut n) = number(
                    TAB_FORMAT,
                    "Paragraph spacing",
                    paragraph_spacing_rect,
                    Typography::PARAGRAPH_SPACING,
                    |t| t.paragraph_spacing,
                    |t, v| t.paragraph_spacing = v,
                    |v, _| format!("{v}%"),
                );
                n.enabled = |t| t.paragraphs == Paragraphs::Spaced;
                n.sync(typography, l10n);
                (tab, n)
            },
        ];

        let selected = Alignment::ALL.iter().position(|&a| a == typography.alignment).unwrap_or(0);
        let mut alignment = Segmented::texts(
            &[
                &*l10n.t("text-sheet-align-book"),
                &*l10n.t("text-sheet-align-left"),
                &*l10n.t("text-sheet-align-justify"),
            ],
            selected,
        );
        alignment.place(alignment_rect);
        let choice = (typography.paragraphs, typography.spaced_indent && typography.paragraphs == Paragraphs::Spaced);
        let selected = PARAGRAPHS.iter().position(|&(_, p, indent)| (p, indent) == choice).unwrap_or(0);
        let p_labels = paragraph_labels(l10n);
        let p_refs: [&str; 4] = std::array::from_fn(|i| &*p_labels[i]);
        let mut paragraphs = Segmented::texts(&p_refs, selected);
        paragraphs.place(paragraphs_rect);

        Self {
            l10n,
            tab: TAB_TEXT,
            wide,
            embedded,
            sheets,
            tabs_rects,
            close_rects,
            tabs,
            close,
            captions,
            inline_labels,
            font_rect,
            font_press: Press::default(),
            numbers,
            toggle_divider,
            hyphenate,
            book_styles,
            alignment,
            paragraphs,
            margins_divider,
            book_margins,
            book_line_spacing,
        }
    }
}
