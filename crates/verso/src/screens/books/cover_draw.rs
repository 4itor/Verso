//! Library grid geometry and cover drawing: `library_grid_dims`,
//! `library_grid_gaps`, `grid_cover_rect`, `grid_folder_rect`, the badges
//! (`draw_finished_badge`, `draw_pinned_badge`, `draw_format_badge`, drawn
//! by `draw_cover` for `format_tag`), `cover_outline`, the title
//! styles, and `draw_cover`/`draw_cover_fit` (a title card when there is no image).
use super::*;

const LIBRARY_BOOK_LABELS_MM: f32 = 8.0;
pub(super) const LIBRARY_HEADER_TOP_MM: f32 = 2.2;
pub(super) const LIBRARY_HEADER_H_MM: f32 = 11.0;
pub(super) const LIBRARY_HEADER_GAP_MM: f32 = 2.9;

/// Grid dimensions for Library and Search: 4 × 3 on Paperwhite portrait,
/// 6 × 2 in landscape, and 3 × 3 on narrow 6" portrait screens (< 100 mm).
/// Larger screens (10.2" Scribe) get more columns of about the same cover
/// width and as many rows as fit at about the same cover height.
pub(super) fn library_grid_dims(screen: Rect, t: &Theme) -> (usize, usize) {
    let landscape = screen.w > screen.h;
    let content_w = screen.w - 2 * t.margin;
    let (cols, min_rows) = if landscape {
        ((content_w / t.mm(22.0)).clamp(6, 8) as usize, 2)
    } else if screen.w < t.mm(100.0) {
        (3, 3)
    } else {
        ((content_w / t.mm(24.5)).clamp(4, 8) as usize, 3)
    };
    let (gap_x, gap_y) = library_grid_gaps(cols, t);
    let cell_w = (content_w - gap_x * (cols as i32 - 1)) / cols as i32;
    let cell_h = cell_w * 3 / 2 + t.mm(LIBRARY_BOOK_LABELS_MM) + gap_y;
    let top = t.top_bar + t.mm(LIBRARY_HEADER_TOP_MM) + t.mm(LIBRARY_HEADER_H_MM) + t.mm(LIBRARY_HEADER_GAP_MM);
    let grid_h = screen.h - top - t.margin + gap_y;
    let rows = ((grid_h + cell_h / 2) / cell_h.max(1)).max(min_rows) as usize;
    (cols, rows)
}

pub(super) fn library_grid_gaps(cols: usize, t: &Theme) -> (i32, i32) {
    let gap_x = match cols {
        3 => t.mm(2.8),
        4 | 5 => t.mm(3.4),
        _ => t.mm(2.6),
    };
    (gap_x, t.mm(2.0))
}

/// A finished book's title, a shade lighter than unread and in-progress ones.
pub(super) const FINISHED_TITLE: u8 = 0x30;

/// A solid check circle in the bottom-right corner of a finished book's
/// cover, with a paper ring so it shows on dark covers.
pub(super) fn draw_finished_badge(cx: &mut DrawCx, cover: Rect) {
    let t = cx.theme;
    let size = t.mm(4.0);
    let inset = t.mm(1.0);
    let badge = Rect::new(cover.right() - inset - size, cover.bottom() - inset - size, size, size);
    let r = size as f32 / 2.0;
    let (x, y) = (badge.x as f32 + r, badge.y as f32 + r);
    cx.canvas.fill_circle(x, y, r + (2 * t.border) as f32, PAPER);
    cx.canvas.fill_circle(x, y, r, INK_FILL);
    cx.icon(Icon::Check, badge, t.mm(2.4), PAPER);
}

/// A solid pin circle in the top-right corner of a pinned book's cover on Home,
/// with a paper ring so it shows on dark covers.
pub(super) fn draw_pinned_badge(cx: &mut DrawCx, cover: Rect) {
    let t = cx.theme;
    let size = t.mm(4.0);
    let inset = t.mm(1.0);
    let badge = Rect::new(cover.right() - inset - size, cover.y + inset, size, size);
    let r = size as f32 / 2.0;
    let (x, y) = (badge.x as f32 + r, badge.y as f32 + r);
    cx.canvas.fill_circle(x, y, r + (2 * t.border) as f32, PAPER);
    cx.canvas.fill_circle(x, y, r, INK_FILL);
    cx.icon(Icon::Pin, badge, t.mm(2.4), PAPER);
}

/// A series number in a rounded ink label at the cover's top-right, clear
/// of the finished badge (bottom-right) and hidden during multi-select.
pub(super) fn draw_number_badge(cx: &mut DrawCx, cover: Rect, number: &str) {
    let t = cx.theme;
    let style = t.caption.weight(Weight::SemiBold).gray(PAPER);
    let h = t.mm(4.0);
    let w = (cx.text.width(number, style).ceil() as i32 + t.mm(2.0)).max(h).min(cover.w - 2 * t.mm(1.0));
    let inset = t.mm(1.0);
    let badge = Rect::new(cover.right() - inset - w, cover.y + inset, w, h);
    let ring = 2 * t.border;
    let r = h as f32 / 2.0;
    cx.canvas.fill_rounded_rect(
        Rect::new(badge.x - ring, badge.y - ring, badge.w + 2 * ring, badge.h + 2 * ring),
        r + ring as f32,
        PAPER,
    );
    cx.canvas.fill_rounded_rect(badge, r, INK_FILL);
    cx.line(number, style, badge, HAlign::Center);
}

/// The format tag a book shows in Library and Search: every format but
/// EPUB, which most books are, so the tag marks the odd ones out.
pub(super) fn format_tag(book: &Book) -> Option<&'static str> {
    use crate::library::format::BookFormat;
    BookFormat::label(&book.path).filter(|_| BookFormat::from_path(&book.path) != Some(BookFormat::Epub))
}

/// The format tag's height and its inset from the cover's corner.
const TAG_MM: f32 = 3.6;
const TAG_INSET_MM: f32 = 1.0;

/// The top of the format tag on `cover`.
fn tag_top(cover: Rect, t: &Theme) -> i32 {
    cover.bottom() - t.mm(TAG_INSET_MM) - t.mm(TAG_MM)
}

/// A format tag in a paper label with an ink outline at the cover's
/// bottom-left, clear of the finished badge (bottom-right) and the selection
/// tick (top-left).
fn draw_format_badge(cx: &mut DrawCx, cover: Rect, tag: &str) {
    let t = cx.theme;
    let style = t.caption.weight(Weight::SemiBold);
    let h = t.mm(TAG_MM);
    let inset = t.mm(TAG_INSET_MM);
    // Leave the finished badge's corner (4 mm) free.
    let room = cover.w - 3 * inset - t.mm(4.0);
    let w = (cx.text.width(tag, style).ceil() as i32 + t.mm(2.0)).min(room);
    if w < h {
        return;
    }
    let badge = Rect::new(cover.x + inset, cover.bottom() - inset - h, w, h);
    let r = h as f32 / 2.0;
    cx.canvas.fill_rounded_rect(badge, r, PAPER);
    cx.canvas.stroke_rounded_rect(badge, r, cover_outline(t) as f32, INK);
    cx.line(tag, style, badge, HAlign::Center);
}

/// Crisp 2 px cover outline at 300 dpi (1 px at 167 dpi).
pub(super) fn cover_outline(t: &Theme) -> i32 {
    t.mm(0.17).max(1)
}

/// Left-aligned 2:3 book cover in a Library or Search grid cell (`214 × 321`
/// on Paperwhite portrait 4 × 3), aligning with labels and folder front covers.
pub(super) fn grid_cover_rect(grid: &Grid, cell: Rect, t: &Theme) -> Rect {
    let (w, h) = grid.base_cell_size();
    let cover_h = (h - t.mm(LIBRARY_BOOK_LABELS_MM)).min(w * 3 / 2).max(1);
    let cover_w = (cover_h * 2 / 3).max(1);
    Rect::new(cell.x, cell.y, cover_w, cover_h)
}

pub(super) fn grid_folder_rect(grid: &Grid, cell: Rect, parent_line: bool, t: &Theme) -> Rect {
    let (w, h) = grid.base_cell_size();
    let labels = t.mm(if parent_line { 8.0 } else { 5.1 });
    Rect::new(cell.x, cell.y, w, (h - labels).min(w * 3 / 2).max(1))
}

/// Top-bar title style (`"Home"` / `"Search"`): Literata SemiBold, scaled on narrow panels.
pub(super) fn top_title_style(t: &Theme, screen: Rect) -> TextStyle {
    if screen.w < t.mm(100.0) { t.title } else { TextStyle::new(t.pt(15.4), Weight::SemiBold, Family::Serif) }
}

/// Library / Subfolder header title style: Literata SemiBold (`56 px` at 300 dpi).
pub(super) fn folder_title_style(t: &Theme, screen: Rect) -> TextStyle {
    if screen.w < t.mm(100.0) { t.title } else { TextStyle::new(t.pt(13.4), Weight::SemiBold, Family::Serif) }
}

/// The title style on a cover drawn without an image: 10 pt Literata, or
/// smaller on small covers (6" grids), so no word of the title breaks
/// mid-word. Never below 5.5 pt.
pub(crate) fn cover_title_style(text: &mut crate::gfx::TextRenderer, title: &str, width: i32, t: &Theme) -> TextStyle {
    let mut style = TextStyle { family: Family::Serif, ..t.heading };
    let longest = text.longest_word(title, style);
    // A little slack for hinting at the smaller size.
    let room = width as f32 * 0.97;
    if longest > room {
        style.size = (style.size * room / longest).floor().max(t.pt(5.5));
    }
    style
}

/// A Library or Search cover with its format tag, if any (`format_tag`).
pub(super) fn draw_cover(
    cx: &mut DrawCx,
    book: &Book,
    rect: Rect,
    store: &Store,
    cache: &mut Thumbnails,
    tag: Option<&str>,
) {
    draw_any_cover(cx, book, rect, Fit::Cover, store, cache, tag.is_some());
    if let Some(tag) = tag {
        draw_format_badge(cx, rect, tag);
    }
}
pub(super) fn draw_cover_fit(
    cx: &mut DrawCx,
    book: &Book,
    rect: Rect,
    fit: Fit,
    store: &Store,
    cache: &mut Thumbnails,
) {
    draw_any_cover(cx, book, rect, fit, store, cache, false);
}

/// The cover image, or a title card: the title, a short rule and the
/// author. With `tagged`, the rule and author move up to sit just above
/// the format tag, and the title's area shrinks to make room.
fn draw_any_cover(
    cx: &mut DrawCx,
    book: &Book,
    rect: Rect,
    fit: Fit,
    store: &Store,
    cache: &mut Thumbnails,
    tagged: bool,
) {
    if let Some(cover) = cache.load(store, book, rect.w, rect.h, fit) {
        cover.blit(cx.canvas, rect);
        cx.canvas.stroke_rounded_rect(rect, 0.0, cover_outline(cx.theme) as f32, INK);
        return;
    }
    let above = tagged.then(|| tag_top(rect, cx.theme));
    draw_title_card(cx, book, rect, above, true);
}

/// A book without a cover image: its title, a short rule and the author,
/// on what is already under `rect`, with a rounded `outline`. With
/// `above`, the rule and author move up to end above that y, clear of a
/// format tag or a count badge. Folder and series tiles draw it too, on
/// paper, for a book they can't show the cover of.
pub(super) fn draw_title_card(cx: &mut DrawCx, book: &Book, rect: Rect, above: Option<i32>, outline: bool) {
    let t = cx.theme;
    if outline {
        cx.canvas.stroke_rounded_rect(rect, t.radius, t.border as f32, INK);
    }
    let inset = t.mm(2.0).min(rect.w / 12);
    let title_y = rect.y + rect.h / 8;
    let author_h = rect.h / 8;
    let (title_h, rule_y, author_y) = if let Some(above) = above {
        let author_y = above - t.mm(0.5) - author_h;
        let rule_y = author_y - rect.h / 32;
        (rule_y - rect.h / 16 - title_y, rule_y, author_y)
    } else {
        (rect.h * 3 / 5, rect.y + rect.h * 3 / 4, rect.bottom() - rect.h / 6)
    };
    let title = Rect::new(rect.x + inset, title_y, rect.w - 2 * inset, title_h.max(0));
    let style = cover_title_style(cx.text, &book.metadata.title, title.w, t);
    cx.paragraph(&book.metadata.title, style, title, HAlign::Center);
    cx.hline(rule_y, rect.x + rect.w * 2 / 5, rect.x + rect.w * 3 / 5, t.hairline, INK);
    cx.line(
        &book.metadata.authors,
        t.caption.gray(INK2),
        Rect::new(rect.x + inset, author_y, rect.w - 2 * inset, author_h),
        HAlign::Center,
    );
}
