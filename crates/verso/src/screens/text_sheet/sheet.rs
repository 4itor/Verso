//! The open Text sheet: tabs, touches, held steppers and drawing.

use super::*;

impl TextSheet {
    /// Top edge of the active tab's panel, so an enclosing screen knows the
    /// space above it.
    pub fn top(&self) -> i32 {
        self.sheets[self.tab].rect().y
    }

    /// Brings the controls in line with `typography` (e.g. after a background
    /// settings change or failed save).
    pub fn sync(&mut self, typography: &Typography) {
        for (_, n) in &mut self.numbers {
            n.sync(typography, self.l10n);
        }
        self.hyphenate.toggle.on = typography.hyphenate;
        self.book_styles.toggle.on = typography.book_styles;
        self.book_margins.toggle.on = typography.book_margins;
        self.book_line_spacing.toggle.on = typography.book_line_spacing;
        self.alignment.selected = Alignment::ALL.iter().position(|&a| a == typography.alignment).unwrap_or(0);
        let choice = (typography.paragraphs, typography.spaced_indent && typography.paragraphs == Paragraphs::Spaced);
        self.paragraphs.selected = PARAGRAPHS.iter().position(|&(_, p, indent)| (p, indent) == choice).unwrap_or(0);
    }

    pub(super) fn set_tab(&mut self, tab: usize) {
        if self.tab == tab {
            return;
        }
        self.tab = tab;
        self.tabs.selected = tab;
        self.tabs.place(self.tabs_rects[tab]);
        self.close.place(self.close_rects[tab]);
        self.font_press = Press::default();
        self.hyphenate.press = Press::default();
        self.book_styles.press = Press::default();
        self.book_margins.press = Press::default();
        self.book_line_spacing.press = Press::default();
        let cancel = Gesture::Cancel(Point::default());
        for (_, n) in &mut self.numbers {
            n.stepper.on_gesture(&cancel);
        }
    }

    pub fn deadline(&self) -> Option<Instant> {
        self.numbers.iter().filter(|(tab, _)| *tab == self.tab).filter_map(|(_, n)| n.stepper.deadline()).min()
    }

    pub fn on_tick(&mut self, now: Instant, t: &mut Typography) -> bool {
        let mut stepped = false;
        for (tab, n) in &mut self.numbers {
            if *tab == self.tab
                && let Some(step) = n.stepper.on_tick(now)
            {
                n.step(step, t, self.l10n);
                stepped = true;
            }
        }
        stepped
    }

    #[allow(clippy::type_complexity)]
    pub fn visual_state(&self) -> (usize, bool, bool, Vec<Option<Step>>) {
        (
            self.tab,
            self.close.is_pressed(),
            self.font_press.is_down(),
            self.numbers.iter().map(|(_, n)| n.stepper.pressed()).collect(),
        )
    }

    pub fn on_gesture(&mut self, g: &Gesture, t: &mut Typography) -> Option<TextEvent> {
        if !self.embedded && (self.sheets[self.tab].on_gesture(g) || self.close.on_gesture(g)) {
            return Some(TextEvent::Close);
        }
        if let Gesture::Swipe { dir, from, .. } = *g
            && self.sheets[self.tab].rect().contains(from)
        {
            match dir {
                Direction::Left if self.tab == TAB_TEXT => {
                    self.set_tab(TAB_FORMAT);
                    return None;
                }
                Direction::Right if self.tab == TAB_FORMAT => {
                    self.set_tab(TAB_TEXT);
                    return None;
                }
                _ => {}
            }
        }
        if let Some(tab) = self.tabs.on_gesture(g) {
            self.set_tab(tab);
            return None;
        }
        let tab = self.tab;
        if tab == TAB_TEXT
            && matches!(self.font_press.on_gesture(g, self.font_rect), Some(PressEvent::Tap | PressEvent::LongPressEnd))
        {
            return Some(TextEvent::Fonts);
        }
        let before = t.clone();
        for (p, n) in &mut self.numbers {
            if *p == tab
                && let Some(step) = n.stepper.on_gesture(g)
            {
                n.step(step, t, self.l10n);
            }
        }
        if tab == TAB_TEXT {
            if let Some(on) = self.hyphenate.on_gesture(g) {
                t.hyphenate = on;
            }
            if let Some(on) = self.book_styles.on_gesture(g) {
                t.book_styles = on;
            }
        } else {
            if let Some(i) = self.alignment.on_gesture(g) {
                t.alignment = Alignment::ALL[i];
            }
            if let Some(i) = self.paragraphs.on_gesture(g) {
                (_, t.paragraphs, t.spaced_indent) = PARAGRAPHS[i];
                // Spacing turns on and off with it.
                for (_, n) in &mut self.numbers {
                    n.sync(t, self.l10n);
                }
            }
            if let Some(on) = self.book_margins.on_gesture(g) {
                t.book_margins = on;
            }
            if let Some(on) = self.book_line_spacing.on_gesture(g) {
                t.book_line_spacing = on;
            }
        }
        (before != *t).then_some(TextEvent::Changed)
    }

    fn draw_font(&self, cx: &mut DrawCx, font_name: &str) {
        let t = cx.theme;
        let r = self.font_rect;
        let radius = r.h as f32 / 2.0;
        let pressed = self.font_press.is_down();
        let (fg, chev_fg) = if pressed {
            cx.canvas.fill_rounded_rect(r, radius, INK_FILL);
            cx.hint(r, RefreshMode::Fast);
            (PAPER, PAPER)
        } else {
            cx.canvas.fill_rounded_rect(r, radius, PAPER);
            cx.canvas.stroke_rounded_rect(r, radius, t.border as f32, INK);
            (INK, INK2)
        };
        let pad_l = t.mm(if self.wide { 3.0 } else { 3.4 });
        let pad_r = t.mm(if self.wide { 2.4 } else { 2.8 });
        let icon_gap = t.mm(1.2);
        let chev = Rect::new(r.right() - pad_r - t.icon_small, r.y, t.icon_small, r.h);
        cx.icon(Icon::ChevronRight, chev, t.icon_small, chev_fg);
        let font_name: Cow<'_, str> = if font_name == crate::document::PUBLISHER_FONT {
            cx.l10n.t("font-publisher")
        } else {
            Cow::Borrowed(font_name)
        };
        if self.wide {
            let val_rect = Rect::new(r.x + pad_l, r.y, (chev.x - icon_gap - (r.x + pad_l)).max(0), r.h);
            cx.line(&font_name, t.button.gray(fg), val_rect, HAlign::Left);
        } else {
            let font_lbl = cx.l10n.t("text-sheet-font");
            let label_w = cx.text.width(&font_lbl, t.body).ceil() as i32;
            let label_rect = Rect::new(r.x + pad_l, r.y, label_w + 2, r.h);
            cx.line(&font_lbl, t.body.gray(fg), label_rect, HAlign::Left);
            let val_x = label_rect.right() + t.mm(2.0);
            let val_rect = Rect::new(val_x, r.y, (chev.x - icon_gap - val_x).max(0), r.h);
            cx.line(&font_name, t.button.gray(fg), val_rect, HAlign::Right);
        }
    }

    pub fn draw(&mut self, cx: &mut DrawCx, t: &Typography) {
        let tab = self.tab;
        self.sheets[tab].draw(cx);
        self.tabs.draw(cx);
        if !self.embedded {
            self.close.draw(cx);
        }
        let theme = cx.theme;
        for (_, r, label) in self.captions.iter().filter(|c| c.0 == tab) {
            cx.line(label.as_ref(), theme.section, *r, HAlign::Left);
        }
        for (_, r, label) in self.inline_labels.iter().filter(|l| l.0 == tab) {
            cx.line(label.as_ref(), theme.body, *r, HAlign::Left);
        }
        if tab == TAB_TEXT {
            self.draw_font(cx, &t.font);
        }
        for (_, n) in self.numbers.iter().filter(|(p, _)| *p == tab) {
            n.stepper.draw(cx);
        }
        if tab == TAB_TEXT {
            cx.fill(self.toggle_divider, LINE);
            self.hyphenate.draw(cx);
            self.book_styles.draw(cx);
        } else {
            self.alignment.draw(cx);
            self.paragraphs.draw(cx);
            cx.fill(self.margins_divider, LINE);
            self.book_margins.draw(cx);
            self.book_line_spacing.draw(cx);
        }
    }

    #[cfg(test)]
    pub(crate) fn sheet_rect(&self) -> Rect {
        self.sheets[self.tab].rect()
    }

    #[cfg(test)]
    pub(crate) fn active_tab(&self) -> usize {
        self.tab
    }

    #[cfg(test)]
    pub(crate) fn tab_rect(&self, tab: usize) -> Rect {
        self.tabs.rect().columns(2, 0)[tab]
    }

    #[cfg(test)]
    pub(crate) fn close_rect(&self) -> Rect {
        self.close.rect()
    }

    #[cfg(test)]
    pub(crate) fn font_rect(&self) -> Rect {
        self.font_rect
    }

    #[cfg(test)]
    pub(crate) fn stepper_parts(&self, label: &str) -> (Rect, Rect, Rect) {
        self.numbers
            .iter()
            .find(|(_, n)| n.label == label)
            .unwrap_or_else(|| panic!("unknown stepper {label:?}"))
            .1
            .stepper
            .parts()
    }

    #[cfg(test)]
    pub(crate) fn toggle_rect(&self, label: &str) -> Rect {
        match label {
            "Hyphenation" | "Переносы" => self.hyphenate.cell,
            "Book styles" | "Стили книги" => self.book_styles.cell,
            "Book margins" | "Поля книги" => self.book_margins.cell,
            "Book line spacing" => self.book_line_spacing.cell,
            _ => panic!("unknown toggle {label:?}"),
        }
    }

    #[cfg(test)]
    pub(crate) fn segmented_rect(&self, label: &str) -> Rect {
        match label {
            "Alignment" => self.alignment.rect(),
            "Paragraphs" => self.paragraphs.rect(),
            _ => panic!("unknown segmented {label:?}"),
        }
    }
}
