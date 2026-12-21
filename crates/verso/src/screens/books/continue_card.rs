//! The text half of Home's Continue reading card: the section label, title,
//! author, the slot under the author and the two rows above the progress
//! bar, laid out bottom-up so the rows keep their place and the title gives
//! its second line up first. Shared by Home and its Settings preview.
use super::cover_draw::draw_cover_fit;
use super::thumbnails::{Fit, Thumbnails};
use crate::geom::Rect;
use crate::gfx::{HAlign, TextStyle};
use crate::home_card::{HomeCard, HomeItem};
use crate::i18n::L10n;
use crate::library::Book;
use crate::platform::RefreshMode;
use crate::reader::bars::{BarData, ItemText};
use crate::reader::reading_info::ReadingInfo;
use crate::screens::format;
use crate::screens::reader::bars::{BarStyle, slots};
use crate::store::Store;
use crate::ui::theme::{INK, INK_FILL, INK2, INK3, LINE, PAPER, Theme};
use crate::ui::widget::DrawCx;

/// What the card's text is built from: the Continue reading book (or the
/// preview's sample) and what is known about its place.
pub(crate) struct CardData<'a> {
    pub title: &'a str,
    pub author: &'a str,
    /// The series label, already worded (`format::series_label`).
    pub series: Option<&'a str>,
    /// Book percentage in hundredths, as `home::Status::progress`.
    pub progress: u32,
    /// Saved with the book's last presented position.
    pub info: Option<&'a ReadingInfo>,
    /// The saved synopsis excerpt, when one was read.
    pub synopsis: Option<&'a str>,
}

/// Sizes and styles for the card's text half: Home's real card, or the
/// settings preview's sketch.
#[derive(Clone, Copy)]
pub(crate) struct CardStyle {
    pub pad_top: i32,
    pub section_h: i32,
    pub title_gap: i32,
    pub title: TextStyle,
    pub author_gap: i32,
    pub author_h: i32,
    pub author: TextStyle,
    /// One slot line's height.
    pub slot_h: i32,
    /// Between the author and the slot under it.
    pub under_gap: i32,
    pub synopsis_lh: i32,
    pub synopsis: TextStyle,
    /// The progress line's thickness, the band it shares with the
    /// percentage, and the band's centre from the column's bottom.
    pub line_h: i32,
    pub band_h: i32,
    pub band_inset: i32,
    pub percent: TextStyle,
}
impl CardStyle {
    /// Home's side-by-side card, as before the slots.
    pub(crate) fn home(t: &Theme, compact: bool) -> Self {
        let title = if compact {
            t.title
        } else {
            TextStyle::new(t.pt(14.4), crate::gfx::Weight::SemiBold, crate::gfx::Family::Serif)
        };
        let synopsis = t.caption.gray(INK2);
        Self {
            pad_top: t.mm(0.9),
            section_h: t.mm(2.8),
            title_gap: t.mm(1.0),
            title,
            author_gap: t.mm(1.2),
            author_h: t.mm(3.8),
            author: if compact { t.small.gray(INK2) } else { t.body.gray(INK2) },
            slot_h: t.mm(3.6),
            under_gap: t.mm(0.6),
            synopsis_lh: synopsis.line_height().round() as i32,
            synopsis,
            line_h: t.mm(0.5).max(2),
            band_h: t.mm(3.6),
            band_inset: t.mm(2.4),
            percent: t.small.gray(INK2),
        }
    }
    /// The settings preview's: every slot a touch target tall.
    pub(crate) fn sketch(t: &Theme) -> Self {
        Self { slot_h: t.target, under_gap: t.mm(0.8), ..Self::home(t, false) }
    }
}

/// Where each part of the card's text half goes.
pub(crate) struct CardLayout {
    pub section: Rect,
    pub title: Rect,
    pub title_lines: usize,
    pub author: Rect,
    /// The slot under the author as a one-line item.
    pub under: Option<Rect>,
    /// The slot under the author as a synopsis, the whole lines left.
    pub synopsis: Option<Rect>,
    pub synopsis_lines: usize,
    pub rows: [Option<Rect>; 2],
    /// The progress line, and the percentage's box.
    pub bar: Rect,
    pub percent: Rect,
}

/// The text for `item`: the reader bars' wording from `data.info`, with
/// Series and Synopsis Home's own. None when the book has nothing for it.
pub(crate) fn slot_text(item: HomeItem, data: &CardData<'_>, l10n: L10n) -> Option<ItemText> {
    match item {
        HomeItem::Series => data.series.map(|s| ItemText::short(s.to_owned())),
        // Drawn as wrapped lines, not as one slot's text.
        HomeItem::Synopsis => None,
        other => BarData { l10n, ..BarData::default() }.home_text(other, data.info),
    }
}

/// Like [`slot_text`], but a synopsis shows its first line: the settings
/// preview draws one slot line per slot.
pub(crate) fn slot_text_sketch(item: HomeItem, data: &CardData<'_>, l10n: L10n) -> Option<ItemText> {
    match item {
        HomeItem::Synopsis => data.synopsis.map(|s| ItemText::short(s.to_owned())),
        other => slot_text(other, data, l10n),
    }
}

/// The texts of row `r`, left and right.
pub(crate) fn row_texts(card: &HomeCard, r: usize, data: &CardData<'_>, l10n: L10n) -> [Option<ItemText>; 2] {
    card.rows[r].map(|slot| slot.and_then(|item| slot_text(item, data, l10n)))
}

fn row_shows(texts: &[Option<ItemText>; 2]) -> bool {
    texts.iter().any(Option::is_some)
}

/// Lays the text half out in `rect`, the column beside the cover. The rows
/// are placed first, directly above the progress band, then a one-line
/// under-author item, and the title keeps its second line only when they
/// still fit.
pub(crate) fn layout(
    text: &mut crate::gfx::TextRenderer,
    rect: Rect,
    card: &HomeCard,
    data: &CardData<'_>,
    style: &CardStyle,
    l10n: L10n,
) -> CardLayout {
    let w = rect.w.max(1);
    let x = rect.x;
    let lh = style.title.line_height().round() as i32;
    let section = Rect::new(x, rect.y + style.pad_top, w, style.section_h);
    let title_y = section.bottom() + style.title_gap;
    // With one title line; the second moves everything below it down by `lh`.
    let author_bottom_1 = title_y + lh + style.author_gap + style.author_h;
    // The progress band: the bar's line and the percentage, at the bottom.
    let bar_cy = rect.bottom() - style.band_inset;
    let band_top = bar_cy - style.band_h / 2;
    let pct_text = format!("{}%", data.progress.min(10_000) / 100);
    let pct_w = text.width(&pct_text, style.percent).ceil() as i32 + 2;
    let bar = Rect::new(x, bar_cy - style.line_h / 2, (w - pct_w - style.band_h / 2).max(1), style.line_h);
    let percent = Rect::new(rect.right() - pct_w, band_top, pct_w, style.band_h);

    // The rows keep their place above the bar, the bottom one first; a row
    // with nothing to show, or one that would touch the author, collapses.
    let texts = [row_texts(card, 0, data, l10n), row_texts(card, 1, data, l10n)];
    let mut rows: [Option<Rect>; 2] = [None, None];
    let mut rows_top = band_top;
    for r in [1, 0] {
        if row_shows(&texts[r]) && rows_top - style.slot_h >= author_bottom_1 {
            rows[r] = Some(Rect::new(x, rows_top - style.slot_h, w, style.slot_h));
            rows_top -= style.slot_h;
        }
    }

    // The slot under the author: one line, placed before the title's second
    // line, or a synopsis, which only fills whole lines left after it.
    let synopsis = (card.under_author == Some(HomeItem::Synopsis)).then_some(data.synopsis).flatten();
    let one_line = card
        .under_author
        .filter(|i| *i != HomeItem::Synopsis)
        .and_then(|item| slot_text(item, data, l10n))
        .map(|_| style.slot_h);
    let second_line =
        title_y + 2 * lh + style.author_gap + style.author_h + one_line.map_or(0, |h| style.under_gap + h) <= rows_top;
    let (_, measured_h) = text.measure(data.title, style.title, Some(w as f32));
    let needed = ((measured_h / style.title.line_height()).round() as i32).clamp(1, 2) as usize;
    let title_lines = if needed == 2 && second_line { 2 } else { 1 };
    let title = Rect::new(x, title_y, w, title_lines as i32 * lh);
    let author = Rect::new(x, title.bottom() + style.author_gap, w, style.author_h);

    let under = (one_line.is_some() && author.bottom() + style.under_gap + style.slot_h <= rows_top)
        .then(|| Rect::new(x, author.bottom() + style.under_gap, w, style.slot_h));
    let synopsis_rect = synopsis.and_then(|_| {
        let top = author.bottom() + style.under_gap;
        let lines = ((rows_top - top) / style.synopsis_lh.max(1)).max(0) as usize;
        (lines >= 2).then(|| Rect::new(x, top, w, lines as i32 * style.synopsis_lh))
    });
    let synopsis_lines = synopsis_rect.map_or(0, |r| (r.h / style.synopsis_lh.max(1)) as usize);

    CardLayout {
        section,
        title,
        title_lines,
        author,
        under,
        synopsis: synopsis_rect,
        synopsis_lines,
        rows,
        bar,
        percent,
    }
}

/// Draws the laid-out text half.
pub(crate) fn draw(cx: &mut DrawCx, layout: &CardLayout, card: &HomeCard, data: &CardData<'_>, style: &CardStyle) {
    let l10n = cx.l10n;
    cx.section_label(&l10n.t("home-continue-reading"), layout.section);
    cx.text.draw_lines(cx.canvas, data.title, style.title, layout.title, HAlign::Left, layout.title_lines);
    cx.line(data.author, style.author, layout.author, HAlign::Left);
    if let (Some(rect), Some(item)) = (layout.under, card.under_author)
        && let Some(text) = slot_text(item, data, l10n)
    {
        draw_slot(cx, rect, &text, false);
    }
    if let (Some(rect), Some(synopsis)) = (layout.synopsis, data.synopsis) {
        // `draw_lines` centres a shorter text in its box: give it only the
        // lines it fills, so it stays under the author.
        let (_, h) = cx.text.measure(synopsis, style.synopsis, Some(rect.w as f32));
        let filled = ((h / style.synopsis.line_height()).round() as usize).clamp(1, layout.synopsis_lines);
        let rect = Rect { h: filled as i32 * style.synopsis_lh, ..rect };
        cx.text.draw_lines(cx.canvas, synopsis, style.synopsis, rect, HAlign::Left, filled);
    }
    for (r, rect) in layout.rows.iter().enumerate() {
        if let Some(rect) = rect {
            draw_row(cx, *rect, &row_texts(card, r, data, l10n));
        }
    }
    draw_progress(cx, layout.bar, layout.percent, data.progress, style);
}

/// One slot's value, left-aligned and cut to fit.
pub(crate) fn draw_slot(cx: &mut DrawCx, rect: Rect, text: &ItemText, right: bool) {
    let item = Some((text.clone(), INK2));
    let items = if right { [None, None, item] } else { [item, None, None] };
    slots(cx, &items, rect, &BarStyle::page(cx.theme));
}

/// A row's two values across `rect`: the left from the left edge, the right
/// from the right, each taking the full width when the other is empty.
pub(crate) fn draw_row(cx: &mut DrawCx, rect: Rect, texts: &[Option<ItemText>; 2]) {
    let items = [texts[0].as_ref().map(|t| (t.clone(), INK2)), None, texts[1].as_ref().map(|t| (t.clone(), INK2))];
    let style = BarStyle::page(cx.theme);
    if fits(cx, &items, rect, &style) {
        slots(cx, &items, rect, &style);
        return;
    }
    // The bars never cut a short item, so two of them side by side can run
    // into each other on the card's narrow column. One that needs less than
    // half the row keeps its width; the other is cut to what is left.
    let room = (rect.w - style.gap).max(0);
    let width = |cx: &mut DrawCx, text: &Option<ItemText>| {
        text.as_ref().map_or(0, |t| {
            (cx.text.width(&t.head, style.text).ceil() + cx.text.width(&t.tail, style.text).ceil()) as i32
        })
    };
    let (left, right) = (width(cx, &texts[0]), width(cx, &texts[1]));
    let left_w = if texts[1].is_none() {
        rect.w
    } else if left <= room / 2 {
        left
    } else {
        (room - right).max(room / 2)
    };
    let right_w = if texts[0].is_none() { rect.w } else { room - left_w };
    if let Some(text) = &texts[0] {
        draw_cut(cx, Rect::new(rect.x, rect.y, left_w, rect.h), text, false, &style);
    }
    if let Some(text) = &texts[1] {
        draw_cut(cx, Rect::new(rect.right() - right_w, rect.y, right_w, rect.h), text, true, &style);
    }
}

/// Whether `slots` would draw these items without running into each other.
fn fits(cx: &mut DrawCx, items: &[Option<(ItemText, u8)>; 3], rect: Rect, style: &BarStyle) -> bool {
    let mut need = |text: &ItemText| {
        let head = cx.text.width(&text.head, style.text).ceil() as i32;
        let tail = cx.text.width(&text.tail, style.text).ceil() as i32;
        crate::reader::bars::Need { min: tail, full: head + tail }
    };
    let needs = std::array::from_fn(|i| items[i].as_ref().map(|(t, _)| need(t)));
    let given = crate::reader::bars::fit(needs, rect.w, style.gap);
    let gap = if given[0] > 0 && given[2] > 0 { style.gap } else { 0 };
    given[0] + given[2] + gap <= rect.w
}

/// One item cut to `rect`: a title gives its head up first, the tail
/// staying whole as in the bars; anything else is cut with an ellipsis.
fn draw_cut(cx: &mut DrawCx, rect: Rect, text: &ItemText, right: bool, style: &BarStyle) {
    let align = if right { HAlign::Right } else { HAlign::Left };
    let tail_w = cx.text.width(&text.tail, style.text).ceil() as i32;
    let head_w = cx.text.width(&text.head, style.text).ceil() as i32;
    if text.head.is_empty() || head_w + tail_w <= rect.w {
        let whole = format!("{}{}", text.head, text.tail);
        cx.text.draw_lines(cx.canvas, &whole, style.text, rect, align, 1);
        return;
    }
    // With no room for even a few letters of the head, the tail stands alone,
    // without the separator that joined them.
    if rect.w - tail_w < 2 * rect.h {
        let tail = text.tail.trim_start_matches([' ', '·']);
        cx.text.draw_lines(cx.canvas, tail, style.text, rect, align, 1);
        return;
    }
    let head_rect = Rect::new(rect.x, rect.y, rect.w - tail_w, rect.h);
    let tail_rect = if right {
        Rect::new(rect.right() - tail_w, rect.y, tail_w, rect.h)
    } else {
        Rect::new(rect.x + head_rect.w, rect.y, tail_w, rect.h)
    };
    cx.text.draw_lines(cx.canvas, &text.head, style.text, head_rect, align, 1);
    cx.text.draw_lines(cx.canvas, &text.tail, style.text, tail_rect, HAlign::Left, 1);
}

/// The progress line and the percentage beside it.
pub(crate) fn draw_progress(cx: &mut DrawCx, bar: Rect, percent: Rect, progress: u32, style: &CardStyle) {
    cx.fill(bar, LINE);
    cx.fill(Rect { w: (bar.w as i64 * progress.min(10_000) as i64 / 10_000) as i32, ..bar }, INK);
    cx.line(&format!("{}%", progress.min(10_000) / 100), style.percent, percent, HAlign::Right);
}

/// One preview slot, outlined so every place to tap shows: the value, the
/// item's name in lighter gray when the book has none for it (as Page
/// layout's sketch does), or "+" when the slot is empty. A pressed slot
/// inverts.
pub(crate) fn draw_slot_sketch(
    cx: &mut DrawCx,
    rect: Rect,
    item: Option<HomeItem>,
    text: Option<&ItemText>,
    right: bool,
    pressed: bool,
) {
    let t = cx.theme;
    if pressed {
        cx.canvas.fill_rounded_rect(rect, t.radius, INK_FILL);
        cx.hint(rect, RefreshMode::Fast);
    } else {
        cx.canvas.stroke_rounded_rect(rect, t.radius, (t.border as f32 / 2.0).max(1.0), INK3);
    }
    let gray = |ink: u8| if pressed { PAPER } else { ink };
    let inner = rect.inset_xy(t.mm(1.4), 0);
    let bar = BarStyle::page(t);
    match (item, text) {
        (Some(_), Some(text)) => {
            draw_cut(cx, inner, text, right, &BarStyle { text: bar.text.gray(gray(INK2)), ..bar });
        }
        (Some(item), None) => {
            let name = ItemText::short(format::home_item_label(item, cx.l10n).into_owned());
            draw_cut(cx, inner, &name, right, &BarStyle { text: bar.text.gray(gray(INK3)), ..bar });
        }
        (None, _) => cx.line("+", t.body.gray(gray(INK2)), rect, HAlign::Center),
    }
}

/// The settings preview's cover: Home's own, from the saved thumbnail, or a
/// title card.
pub(crate) struct PreviewCover {
    book: Book,
    thumbnails: Thumbnails,
}
impl PreviewCover {
    pub(crate) fn new(book: Book) -> Self {
        let mut thumbnails = Thumbnails::default();
        thumbnails.home = true;
        Self { book, thumbnails }
    }
    pub(crate) fn draw(&mut self, cx: &mut DrawCx, rect: Rect, store: &Store) {
        draw_cover_fit(cx, &self.book, rect, Fit::Cover, store, &mut self.thumbnails);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::TextRenderer;
    use crate::ui::fit::SCREENS;

    /// A card with every slot filled, a long title and a synopsis.
    fn full(info: &ReadingInfo) -> (HomeCard, CardData<'_>) {
        let card = HomeCard {
            under_author: Some(HomeItem::Synopsis),
            rows: [
                [Some(HomeItem::ChapterPagesLeft), Some(HomeItem::PageInChapter)],
                [Some(HomeItem::TimeLeftBook), Some(HomeItem::PagesLeft)],
            ],
        };
        let data = CardData {
            title: "A Very Long Book Title That Should Wrap Cleanly Across Two Lines Without Overflowing",
            author: "Ada Lovelace",
            series: Some("The Sea Trilogy · Book 2"),
            progress: 3_400,
            info: Some(info),
            synopsis: Some(
                "A quiet story of a summer spent by the water, and the people who come back to it every year.",
            ),
        };
        (card, data)
    }

    fn info() -> ReadingInfo {
        ReadingInfo {
            chapter_head: "The Harbour in Winter".into(),
            chapter_tail: " · IV".into(),
            left: 12,
            chapter_page: "3 / 15".into(),
            page_total: "41 / 320".into(),
            book_page: Some("41".into()),
            chapter_minutes: Some(14),
            book_minutes: Some(260),
            estimated: false,
        }
    }

    /// Every part drawn stays inside the column and clear of the others, on
    /// every screen and both card sizes, with everything filled.
    #[test]
    fn a_full_card_never_overlaps_its_parts_on_any_screen() {
        let info = info();
        let (card, data) = full(&info);
        let mut text = TextRenderer::new();
        for (_, _, dpi) in SCREENS {
            let t = Theme::for_dpi(dpi);
            for compact in [false, true] {
                let style = CardStyle::home(&t, compact);
                for column_h in [t.mm(28.0), t.mm(39.6), t.mm(58.0)] {
                    let rect = Rect::new(0, 0, t.mm(55.0), column_h);
                    let l = layout(&mut text, rect, &card, &data, &style, L10n::default());
                    let mut parts: Vec<(&str, Rect)> =
                        vec![("section", l.section), ("title", l.title), ("author", l.author)];
                    if let Some(r) = l.under {
                        parts.push(("under", r));
                    }
                    if let Some(r) = l.synopsis {
                        parts.push(("synopsis", r));
                    }
                    for (i, r) in l.rows.iter().enumerate() {
                        if let Some(r) = r {
                            parts.push(if i == 0 { ("row 1", *r) } else { ("row 2", *r) });
                        }
                    }
                    parts.push(("bar", l.bar));
                    parts.push(("percent", l.percent));
                    for (name, r) in &parts {
                        assert!(
                            r.x >= rect.x && r.right() <= rect.right() && r.y >= rect.y && r.bottom() <= rect.bottom(),
                            "{name} {r:?} leaves {rect:?} at {dpi} dpi, compact={compact}"
                        );
                    }
                    for (i, (name, r)) in parts.iter().enumerate() {
                        for (other, o) in &parts[i + 1..] {
                            assert!(r.intersect(o).is_none(), "{name} {r:?} overlaps {other} {o:?} at {dpi} dpi");
                        }
                    }
                    // Order, where each is shown: author over the slot under
                    // it, over the rows, over the bar.
                    assert!(l.title.bottom() <= l.author.y, "the title clears the author");
                    if let Some(r) = l.under.or(l.synopsis) {
                        assert!(l.author.bottom() <= r.y, "the author clears the slot under it");
                        assert!(r.bottom() <= l.rows.iter().flatten().next().map_or(l.bar.y, |r| r.y));
                    }
                    for r in l.rows.iter().flatten() {
                        assert!(r.bottom() <= l.bar.y, "the rows clear the bar");
                    }
                }
            }
        }
    }

    /// The sketch's synopsis slot keeps its line inside the slot, cut with
    /// an ellipsis, instead of running off the page.
    #[test]
    fn the_sketch_cuts_a_long_synopsis_to_its_slot() {
        use crate::gfx::{Canvas, IconRenderer};
        let t = Theme::for_dpi(167);
        let (mut canvas, mut text, mut icons) = (Canvas::new(600, 80), TextRenderer::new(), IconRenderer::default());
        let mut hints = Vec::new();
        let mut cx = DrawCx::english(&mut canvas, &mut text, &mut icons, &t, &mut hints);
        let slot = Rect::new(100, 10, 300, t.target);
        let synopsis = ItemText::short(
            "A quiet story of a summer by the water, and the people who come back to it every year.".into(),
        );
        draw_slot_sketch(&mut cx, slot, Some(HomeItem::Synopsis), Some(&synopsis), false, false);
        let pixels = canvas.gray_data();
        let outside = (slot.y..slot.bottom())
            .flat_map(|y| (slot.right()..600).map(move |x| (x, y)))
            .filter(|&(x, y)| pixels[y as usize * 600 + x as usize] < PAPER)
            .count();
        assert_eq!(outside, 0, "the synopsis line must stay inside its slot");
    }
    /// Two short items that don't fit side by side are each cut to their
    /// half, never drawn over each other.
    #[test]
    fn two_short_row_items_never_run_into_each_other() {
        use crate::gfx::{Canvas, IconRenderer};
        let t = Theme::for_dpi(300);
        let (mut canvas, mut text, mut icons) = (Canvas::new(400, 80), TextRenderer::new(), IconRenderer::default());
        let mut hints = Vec::new();
        let mut cx = DrawCx::english(&mut canvas, &mut text, &mut icons, &t, &mut hints);
        let row = Rect::new(0, 0, 200, t.mm(3.6));
        let texts =
            [Some(ItemText::short("4 h 20 min left in book".into())), Some(ItemText::short("12 pages left".into()))];
        draw_row(&mut cx, row, &texts);
        let pixels = canvas.gray_data();
        let half = (row.w - BarStyle::page(&t).gap) / 2;
        let middle = Rect::new(row.x + half, row.y, row.w - 2 * half, row.h);
        let ink = (middle.y..middle.bottom())
            .flat_map(|y| (middle.x..middle.right()).map(move |x| (x, y)))
            .filter(|&(x, y)| pixels[y as usize * 400 + x as usize] < PAPER)
            .count();
        assert_eq!(ink, 0, "the halves must not run into each other");
    }
    /// A one-line slot under the author and the rows both keep their place
    /// before the title's second line, and a row with nothing to show
    /// collapses.
    #[test]
    fn the_rows_and_the_under_slot_come_before_the_titles_second_line() {
        let t = Theme::for_dpi(300);
        let style = CardStyle::home(&t, false);
        let mut text = TextRenderer::new();
        let info = info();
        let data = CardData {
            title: "A Very Long Book Title That Should Wrap Cleanly Across Two Lines Without Overflowing",
            author: "Ada Lovelace",
            series: None,
            progress: 3_400,
            info: Some(&info),
            synopsis: None,
        };
        let card = HomeCard {
            under_author: Some(HomeItem::ChapterTitle),
            rows: [[Some(HomeItem::TimeLeftBook), None], [None, None]],
        };
        // A column too short for the second title line and the slots: the
        // title gives its line up and both show.
        let rect = Rect::new(0, 0, t.mm(55.0), t.mm(30.0));
        let l = layout(&mut text, rect, &card, &data, &style, L10n::default());
        assert_eq!(l.title_lines, 1, "the title gave its second line up");
        assert!(l.under.is_some(), "the slot under the author stays");
        assert!(l.rows[0].is_some(), "the filled row stays");
        assert!(l.rows[1].is_none(), "the empty row collapsed");
        // A synopsis takes only what the title leaves.
        let story = CardData { synopsis: Some("A quiet story of a summer by the water."), ..data };
        let card = HomeCard { under_author: Some(HomeItem::Synopsis), ..card };
        let l = layout(&mut text, Rect { h: t.mm(31.0), ..rect }, &card, &story, &style, L10n::default());
        assert_eq!(l.title_lines, 2, "the title keeps its second line over a synopsis");
        // With nothing to show at all, only the title, author and bar remain.
        let bare = HomeCard { under_author: None, rows: [[None, None], [None, None]] };
        let l = layout(&mut text, rect, &bare, &data, &style, L10n::default());
        assert!(l.under.is_none() && l.rows == [None, None] && l.synopsis.is_none());
    }
}
