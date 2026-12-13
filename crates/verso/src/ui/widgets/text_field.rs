//! A single-line field. Cursor positions always lie on grapheme boundaries.
use std::borrow::Cow;

use unicode_segmentation::{GraphemeCursor, UnicodeSegmentation};

use crate::geom::Rect;
use crate::gfx::{HAlign, TextRenderer, TextStyle, starts_rtl};
use crate::platform::TextInput;
use crate::ui::gesture::Gesture;
use crate::ui::theme::{INK, INK2};
use crate::ui::widget::{DrawCx, Press, PressEvent};

#[derive(Default)]
pub struct TextField {
    value: String,
    cursor: usize,
    rect: Rect,
    press: Press,
    pub focused: bool,
    /// The most characters typing can reach.
    pub limit: Option<usize>,
    /// Shown as dots while typed: the value itself never reaches the screen.
    pub masked: bool,
    /// Shown while empty and unfocused.
    pub placeholder: Cow<'static, str>,
}

impl TextField {
    pub fn new(placeholder: impl Into<Cow<'static, str>>) -> Self {
        Self { placeholder: placeholder.into(), ..Self::default() }
    }
    pub fn value(&self) -> &str {
        &self.value
    }
    pub fn place(&mut self, rect: Rect) {
        self.rect = rect;
    }
    pub fn on_gesture(&mut self, g: &Gesture) -> bool {
        matches!(self.press.on_gesture(g, self.rect), Some(PressEvent::Tap | PressEvent::LongPressEnd))
    }
    /// Returns true only when the text changed (cursor movement is still drawn).
    pub fn edit(&mut self, input: &TextInput) -> bool {
        if let (TextInput::Insert(text), Some(limit)) = (input, self.limit) {
            let room = limit.saturating_sub(self.value.chars().count());
            let text = text.chars().filter(|c| !c.is_control()).take(room).collect();
            return edit(&mut self.value, &mut self.cursor, &TextInput::Insert(text));
        }
        edit(&mut self.value, &mut self.cursor, input)
    }
    /// Where the drawn text starts (a byte offset in the value), the text
    /// drawn, and where the caret falls in it (a byte offset). A masked
    /// field draws one dot per grapheme: its scroll and caret are the
    /// dots' own, mapped back to the value's graphemes.
    pub(crate) fn shown_at(
        &self,
        text: &mut TextRenderer,
        style: TextStyle,
        budget: f32,
    ) -> (usize, Cow<'_, str>, usize) {
        if self.masked {
            let before = &self.value[..self.cursor];
            let dots_before: String = before.graphemes(true).map(|_| "•").collect();
            let dstart = scroll_start(text, &dots_before, dots_before.len(), style, budget);
            let upto = dstart / "•".len();
            let start = self.value.grapheme_indices(true).nth(upto).map_or(self.cursor, |(i, _)| i);
            let shown: String = self.value[start..].graphemes(true).map(|_| "•").collect();
            let caret = dots_before.len() - dstart;
            return (start, Cow::Owned(shown), caret);
        }
        let start = scroll_start(text, &self.value, self.cursor, style, budget);
        let (shown, lead) = visible(&self.value, start);
        (start, shown, self.cursor - start + lead)
    }

    pub fn draw(&self, cx: &mut DrawCx) {
        let t = cx.theme;
        cx.canvas.stroke_rounded_rect(self.rect, t.radius, t.border as f32, INK);
        let inner = self.rect.inset_xy(t.mm(2.0), 0);
        if self.value.is_empty() && !self.focused {
            cx.line(&self.placeholder, t.body.gray(INK2), inner, HAlign::Left);
            return;
        }
        let budget = (inner.w - t.mm(2.0)).max(1) as f32;
        let (_, shown, caret_at) = self.shown_at(cx.text, t.body, budget);
        cx.line(&shown, t.body, inner, HAlign::Left);
        if self.focused {
            let caret = cx.text.line_caret_x(&shown, caret_at, t.body, inner.w as f32);
            let x = inner.x + caret.ceil() as i32;
            cx.fill(
                Rect::new(x.min(inner.right() - t.hairline), inner.y + t.mm(2.0), t.hairline, inner.h - t.mm(4.0)),
                INK,
            );
        }
    }
}

/// Where the field's shown text starts: the earliest grapheme start whose
/// text up to the cursor fits in `budget` (widths only grow going back),
/// found by bisection instead of shaping each. Text that fits whole is
/// measured once.
fn scroll_start(text: &mut TextRenderer, value: &str, cursor: usize, style: TextStyle, budget: f32) -> usize {
    if text.width(&value[..cursor], style) <= budget {
        return 0;
    }
    let starts: Vec<usize> = value[..cursor].grapheme_indices(true).map(|(i, _)| i).collect();
    let first_fit = starts.partition_point(|&i| text.width(&value[i..cursor], style) > budget);
    starts.get(first_fit).copied().unwrap_or(cursor)
}

/// The text shown from `start`, and the byte length of what was put before
/// it. A scrolled field keeps the direction of the whole value, set by its
/// first strong character, even when the visible part starts with a letter of
/// the other direction: a left or right mark in front carries it.
fn visible(value: &str, start: usize) -> (Cow<'_, str>, usize) {
    let tail = &value[start..];
    let rtl = starts_rtl(value);
    if start == 0 || rtl == starts_rtl(tail) {
        return (Cow::Borrowed(tail), 0);
    }
    let mark = if rtl { '\u{200F}' } else { '\u{200E}' };
    (Cow::Owned(format!("{mark}{tail}")), mark.len_utf8())
}

/// The grapheme boundary at or after `at`.
fn snap(value: &str, at: usize) -> usize {
    let mut c = GraphemeCursor::new(at, value.len(), true);
    if c.is_boundary(value, 0).unwrap_or(true) {
        return at;
    }
    c.next_boundary(value, 0).ok().flatten().unwrap_or(value.len())
}

/// Applies one edit to `value` at `cursor` (a byte offset kept on grapheme
/// boundaries). Inserted control characters are dropped. Returns true only
/// when the text changed. Shared by the single-line field and the text area.
pub(crate) fn edit(value: &mut String, cursor: &mut usize, input: &TextInput) -> bool {
    // Edits only insert or delete, so the length tells whether one changed it.
    let len = value.len();
    let previous =
        |value: &str, cursor: usize| value[..cursor].grapheme_indices(true).next_back().map_or(0, |(i, _)| i);
    let next = |value: &str, cursor: usize| value[cursor..].graphemes(true).next().map_or(cursor, |g| cursor + g.len());
    match input {
        TextInput::Insert(text) => {
            let text: String = text.chars().filter(|c| !c.is_control()).collect();
            value.insert_str(*cursor, &text);
            *cursor += text.len();
            // An inserted combining mark/ZWJ may merge with adjacent text.
            *cursor = snap(value, *cursor);
        }
        TextInput::Backspace => {
            let start = previous(value, *cursor);
            value.replace_range(start..*cursor, "");
            *cursor = start;
        }
        TextInput::Delete => {
            let end = next(value, *cursor);
            value.replace_range(*cursor..end, "");
        }
        TextInput::Left => *cursor = previous(value, *cursor),
        TextInput::Right => *cursor = next(value, *cursor),
        TextInput::Home => *cursor = 0,
        TextInput::End => *cursor = value.len(),
        TextInput::Clear => {
            value.clear();
            *cursor = 0;
        }
        TextInput::Submit | TextInput::Dismiss => {}
    }
    *cursor = snap(value, *cursor);
    value.len() != len
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::{Canvas, IconRenderer};
    use crate::ui::theme::Theme;

    fn drawn_caret_x(f: &mut TextField, text: &mut TextRenderer, t: &Theme) -> i32 {
        let w = (f.rect.right() + 20) as u32;
        let h = (f.rect.bottom() + 20) as u32;
        let mut icons = IconRenderer::default();
        let mut unfocused = Canvas::new(w, h);
        f.focused = false;
        f.draw(&mut DrawCx::english(&mut unfocused, text, &mut icons, t, &mut Vec::new()));
        let mut focused = Canvas::new(w, h);
        f.focused = true;
        f.draw(&mut DrawCx::english(&mut focused, text, &mut icons, t, &mut Vec::new()));

        let mut u_gray = vec![0u8; (w * h) as usize];
        let mut f_gray = vec![0u8; (w * h) as usize];
        unfocused.copy_gray(unfocused.bounds(), &mut u_gray, w as usize, false);
        focused.copy_gray(focused.bounds(), &mut f_gray, w as usize, false);
        let y = (f.rect.y + f.rect.h / 2) as usize;
        (0..w as usize)
            .find(|&x| u_gray[y * w as usize + x] != f_gray[y * w as usize + x])
            .expect("focused TextField should draw a caret") as i32
    }

    #[test]
    fn edits_whole_graphemes_and_inserts_at_cursor() {
        let mut f = TextField::default();
        f.edit(&TextInput::Insert("Яe\u{301}👩‍👩‍👧‍👦Z".into()));
        f.edit(&TextInput::Left);
        f.edit(&TextInput::Backspace);
        assert_eq!(f.value(), "Яe\u{301}Z");
        f.edit(&TextInput::Left);
        f.edit(&TextInput::Delete);
        assert_eq!(f.value(), "ЯZ");
        f.edit(&TextInput::Insert("ё".into()));
        assert_eq!(f.value(), "ЯёZ");
        f.edit(&TextInput::Home);
        assert!(!f.edit(&TextInput::Backspace));
        f.edit(&TextInput::End);
        assert!(!f.edit(&TextInput::Delete));
        f.edit(&TextInput::Clear);
        assert_eq!(f.value(), "");
        f.edit(&TextInput::Insert("e".into()));
        f.edit(&TextInput::Insert("\u{301}".into()));
        f.edit(&TextInput::Backspace);
        assert!(f.value().is_empty());
    }

    /// A masked field shows one dot per grapheme, never the value: its
    /// scroll and caret follow the dots, through grapheme clusters.
    #[test]
    fn a_masked_field_shows_dots_and_keeps_the_caret_among_them() {
        let t = Theme::for_dpi(300);
        let mut text = TextRenderer::new();
        let mut f = TextField { masked: true, ..Default::default() };
        f.place(Rect::new(10, 10, 220, 70));
        f.edit(&TextInput::Insert("päss👩‍👩‍👧‍👦word".into()));
        let (start, shown, caret) = f.shown_at(&mut text, t.body, 5000.0);
        assert_eq!(start, 0);
        assert_eq!(shown.as_ref(), "•••••••••", "nine graphemes (one cluster), nine dots");
        assert_eq!(caret, shown.len(), "the caret sits at the end, among the dots");
        f.edit(&TextInput::Home);
        let (_, shown, caret) = f.shown_at(&mut text, t.body, 5000.0);
        assert_eq!(caret, 0);
        assert_eq!(shown.as_ref(), "•••••••••");
        f.edit(&TextInput::End);
        // Scrolled to a narrow budget, the shown dots are the tail's and
        // the caret stays inside them.
        let (start, shown, caret) = f.shown_at(&mut text, t.body, 30.0);
        assert!(start > 0 && !shown.is_empty(), "scrolled to the tail: {start} {shown:?}");
        assert!(caret <= shown.len(), "the caret falls inside the drawn dots");
        assert!(!shown.contains('p') && !shown.contains('w'), "no value reaches the screen: {shown}");
    }

    #[test]
    fn scroll_start_is_the_bisection_over_every_grapheme() {
        let style = crate::ui::theme::Theme::for_dpi(300).body;
        let mut text = TextRenderer::new();
        let value = "Short then much longer text, Яé 👩‍👩‍👧‍👦 and more words to scroll past";
        for budget in [40.0, 300.0, 5000.0] {
            for (cursor, _) in value.grapheme_indices(true).chain([(value.len(), "")]) {
                let starts: Vec<usize> = value[..cursor].grapheme_indices(true).map(|(i, _)| i).collect();
                let first_fit = starts.partition_point(|&i| text.width(&value[i..cursor], style) > budget);
                let old = starts.get(first_fit).copied().unwrap_or(cursor);
                assert_eq!(scroll_start(&mut text, value, cursor, style, budget), old, "{budget} {cursor}");
            }
        }
    }

    #[test]
    fn rtl_caret_position_and_scroll_start_on_overflow() {
        let t = Theme::for_dpi(300);
        let mut text = TextRenderer::new();

        // Pure RTL fitting inside the field.
        let mut f = TextField::default();
        f.place(Rect::new(10, 10, 420, 70));
        let inner = f.rect.inset_xy(t.mm(2.0), 0);
        f.edit(&TextInput::Insert("ألف باء".into()));
        let x_end = drawn_caret_x(&mut f, &mut text, &t);
        assert!(
            x_end >= inner.x && x_end <= inner.x + 1,
            "RTL logical end should place caret at left edge: {x_end} vs {}",
            inner.x
        );

        f.edit(&TextInput::Home);
        let x_home = drawn_caret_x(&mut f, &mut text, &t);
        assert!(x_home > inner.x + 20, "RTL logical start should sit at right edge: {x_home}");

        for _ in 0..4 {
            f.edit(&TextInput::Right);
        }
        let x_mid = drawn_caret_x(&mut f, &mut text, &t);
        assert!(x_mid > x_end && x_mid < x_home, "mid caret {x_mid} should sit between {x_end} and {x_home}");

        // Mixed RTL/LTR: logical Right moves left in RTL and right in LTR.
        let mut mixed = TextField::default();
        mixed.place(Rect::new(10, 10, 500, 70));
        mixed.edit(&TextInput::Insert("ألف hello باء".into()));
        mixed.edit(&TextInput::Home);
        let rtl_0 = drawn_caret_x(&mut mixed, &mut text, &t);
        mixed.edit(&TextInput::Right);
        let rtl_1 = drawn_caret_x(&mut mixed, &mut text, &t);
        assert!(rtl_1 < rtl_0, "advancing in RTL should move caret left: {rtl_0} -> {rtl_1}");

        // The cursor is now just after the 'h' of "hello" (5 graphemes from the start).
        for _ in 0..4 {
            mixed.edit(&TextInput::Right);
        }
        let ltr_0 = drawn_caret_x(&mut mixed, &mut text, &t);
        mixed.edit(&TextInput::Right);
        mixed.edit(&TextInput::Right);
        let ltr_2 = drawn_caret_x(&mut mixed, &mut text, &t);
        assert!(ltr_2 > ltr_0, "advancing in embedded LTR should move caret right: {ltr_0} -> {ltr_2}");

        // Overflowing RTL: scroll_start keeps cursor visible and caret stays inside inner.
        let mut over = TextField::default();
        over.place(Rect::new(10, 10, 220, 70));
        let inner = over.rect.inset_xy(t.mm(2.0), 0);
        let budget = (inner.w - t.mm(2.0)).max(1) as f32;
        over.edit(&TextInput::Insert("ألف باء تاء ثاء جيم حاء خاء دال".into()));
        assert!(scroll_start(&mut text, over.value(), over.cursor, t.body, budget) > 0);
        let x_over_end = drawn_caret_x(&mut over, &mut text, &t);
        assert!(x_over_end >= inner.x && x_over_end <= inner.x + 1, "overflow end caret {x_over_end} vs {}", inner.x);

        over.edit(&TextInput::Home);
        assert_eq!(scroll_start(&mut text, over.value(), over.cursor, t.body, budget), 0);
        let x_over_home = drawn_caret_x(&mut over, &mut text, &t);
        assert!(x_over_home > inner.x + 20 && x_over_home < inner.right(), "home caret {x_over_home} out of {inner:?}");

        for _ in 0..16 {
            over.edit(&TextInput::Right);
        }
        assert!(scroll_start(&mut text, over.value(), over.cursor, t.body, budget) > 0);
        let x_over_mid = drawn_caret_x(&mut over, &mut text, &t);
        assert!(x_over_mid >= inner.x && x_over_mid < inner.right(), "mid caret {x_over_mid} out of {inner:?}");

        // A left-to-right value keeps its direction once the visible part starts
        // with Arabic: its Latin tail stays at the right.
        let mut ltr = TextField::default();
        ltr.place(Rect::new(10, 10, 220, 70));
        ltr.edit(&TextInput::Insert("Harry Potter ألف باء تاء ثاء جيم حاء خاء abc".into()));
        assert!(scroll_start(&mut text, ltr.value(), ltr.cursor, t.body, budget) > 0);
        let x_tail = drawn_caret_x(&mut ltr, &mut text, &t);
        assert!(x_tail > inner.x + inner.w / 2, "end of an LTR value should sit at the right: {x_tail}");
    }
}
