//! List view: Library and Search items as rows of text in the same `Grid`,
//! one column (two in landscape) of one row height per view. Views with
//! books use two-line rows (title, then author · series · format tag, status at the
//! right; book rows add their progress bar below, from `progress`); views
//! of only folders use one-line rows that touch, like the sort menu's. No covers or previews are drawn or requested, so pages refresh
//! with `Ui` instead of `Clean`.
use super::cover_draw::{format_tag, library_grid_dims, library_grid_gaps};
use super::progress::{self, Fill};
use super::text::{CountNoun, counted, folder_name, folder_subtitle, path_tail};
use super::{Books, Target};
use crate::geom::Rect;
use crate::gfx::{HAlign, Icon, Weight};
use crate::i18n::L10n;
use crate::library::{self, Book, collections};
use crate::platform::RefreshMode;
use crate::store::LibraryView;
use crate::ui::theme::{INK, INK_FILL, INK2, LINE, PAPER, Theme};
use crate::ui::widget::DrawCx;
use crate::ui::widgets::Grid;

/// A row with a second line: a title over author and series, or a folder's
/// name over its count.
const TWO_LINE_MM: f32 = 11.0;
/// A one-line row, in views of only folders.
const ONE_LINE_MM: f32 = 7.0;
/// Between the two columns of rows in landscape.
const COLUMN_GAP_MM: f32 = 6.0;
/// Text inset from the row's sides, clear of the pressed row's edge.
const PAD_MM: f32 = 1.5;
/// Room at the row's left for the selection tick.
const TICK_MM: f32 = 7.0;

/// Library and Search's grid of `count` items in `area`: cover tiles, or
/// rows of one height for the view in List. Shared by `refresh` and Home's
/// off-thread warm-up, so a warmed page is the page `refresh` shows.
pub(super) fn library_grid(
    screen: Rect,
    area: Rect,
    count: usize,
    view: LibraryView,
    one_line: bool,
    t: &Theme,
) -> Grid {
    match view {
        LibraryView::Tiles => {
            let (cols, rows) = library_grid_dims(screen, t);
            let (gap_x, gap_y) = library_grid_gaps(cols, t);
            let mut grid = Grid::new(count, cols, rows);
            grid.place(area, gap_x, gap_y);
            grid
        }
        LibraryView::List => {
            // One column of 120+ mm rows would waste a landscape screen.
            let cols = if screen.w > screen.h { 2 } else { 1 };
            let row_h = t.mm(if one_line { ONE_LINE_MM } else { TWO_LINE_MM });
            let rows = (area.h / row_h).max(1);
            let mut grid = Grid::new(count, cols, rows as usize);
            grid.place(Rect { h: rows * row_h, ..area }, t.mm(COLUMN_GAP_MM), 0);
            grid
        }
    }
}

/// A book row's second line: author, series and number, then the format
/// tag if any: `Brandon Sanderson · Mistborn · Book 3 · PDF`.
fn byline(book: &Book, l10n: L10n, tag: Option<&str>) -> String {
    let line = author_series(book, l10n);
    match tag {
        Some(tag) if line.is_empty() => tag.to_owned(),
        Some(tag) => format!("{line} · {tag}"),
        None => line,
    }
}

fn author_series(book: &Book, l10n: L10n) -> String {
    let m = &book.metadata;
    let authors = m.authors.trim();
    let series = m.series.trim();
    if series.is_empty() {
        return authors.to_owned();
    }
    let number = library::series_number(&m.series_index);
    let series_part = if !number.is_empty() {
        let iso_series = crate::gfx::isolate_bidi(series);
        l10n.fmt("book-series-number", &[("series", iso_series.into()), ("number", number.into())])
    } else if !authors.is_empty() {
        crate::gfx::isolate_bidi(series).into_owned()
    } else {
        series.to_owned()
    };
    if authors.is_empty() { series_part } else { format!("{} · {series_part}", crate::gfx::isolate_bidi(authors)) }
}

/// The strip a book row keeps clear at its right for the widest status, so
/// bars by length compare across rows whatever their percent says.
pub(super) fn status_width(cx: &mut DrawCx) -> i32 {
    let t = cx.theme;
    (cx.text.width("100%", t.small).ceil() as i32 + 1).max(t.icon_small)
}

impl Books {
    /// Library and Search show rows (Home always shows covers).
    pub(super) fn list(&self) -> bool {
        self.view == LibraryView::List && !self.is_home()
    }

    /// The view holds only folders: one-line rows.
    pub(super) fn folders_only(&self) -> bool {
        self.books.is_empty() && (!self.folders.is_empty() || !self.tiles.is_empty())
    }

    /// Item `i` as a row in `cell`: a hairline below, inverted while pressed,
    /// the selection tick at the left. `status` is `status_width`, measured
    /// once per draw.
    pub(super) fn draw_row(&self, cx: &mut DrawCx, i: usize, cell: Rect, status: i32) {
        let t = cx.theme;
        let pressed = self.grid.pressed() == Some(i);
        let (fg, sub) = if pressed {
            cx.fill(cell, INK_FILL);
            cx.hint(cell, RefreshMode::Fast);
            (PAPER, PAPER)
        } else {
            cx.hline(cell.bottom() - t.hairline, cell.x, cell.right(), t.hairline, LINE);
            (INK, INK2)
        };
        let ticked = self.selection.as_ref().is_some_and(|s| !s.carrying);
        let left = cell.x + t.mm(if ticked { TICK_MM } else { PAD_MM });
        let inner = Rect::new(left, cell.y, (cell.right() - t.mm(PAD_MM) - left).max(0), cell.h);
        let one_line = self.folders_only();
        // Targets are built only while selecting, the only time ticks draw.
        let selecting = self.selection.is_some();
        let target = if let Some(path) = self.folders.get(i) {
            let parent_line = self.shared_names.contains(&collections::name(path));
            self.draw_folder_row(cx, path, inner, one_line, parent_line, fg, sub);
            selecting.then(|| Target::Folder(path.clone()))
        } else if let Some(tile) = self.tile(i) {
            // Groups aren't selected: no tick.
            let count = counted(tile.books.len(), CountNoun::Book, cx.l10n);
            self.draw_named_row(cx, &tile.name, &count, inner, one_line, fg, sub);
            return;
        } else if let Some(book) = self.grid_book(i) {
            self.draw_book_row(cx, book, inner, pressed, status, fg, sub);
            // Store books take no tick (see `draw_tick`).
            (selecting && !crate::library::format::is_store_book(&book.path)).then(|| Target::Book(book.id.clone()))
        } else {
            return;
        };
        let Some(target) = target else { return };
        // The tick's badge sits in the row's left, centred on it.
        let size = t.mm(4.4);
        let front = Rect::new(cell.x + t.mm(PAD_MM) - t.mm(1.0), cell.center().y - size / 2 - t.mm(1.0), size, size);
        self.draw_tick(cx, target, cell, front);
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_folder_row(
        &self,
        cx: &mut DrawCx,
        path: &std::path::Path,
        r: Rect,
        one_line: bool,
        parent_line: bool,
        fg: u8,
        sub: u8,
    ) {
        let Some(folder) = self.collections.folders.get(path) else { return };
        let name = folder_name(path, cx.l10n);
        let (end, rest) = self.draw_named_row(cx, &name, &folder_subtitle(folder, cx.l10n), r, one_line, fg, sub);
        // Two roots with one name: the parent tells them apart.
        let t = cx.theme;
        if one_line && parent_line && rest > t.mm(8.0) {
            let context = path.parent().map(|p| p.display().to_string()).unwrap_or_default();
            let context = path_tail(cx.text, &context, t.caption, rest);
            cx.line(&context, t.caption.gray(sub), Rect::new(end, r.y, rest, r.h), HAlign::Left);
        }
    }

    /// A folder or group row: the folder icon, its name and count. One-line
    /// rows return where free room after the name starts, and its width.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_named_row(
        &self,
        cx: &mut DrawCx,
        name: &str,
        count: &str,
        r: Rect,
        one_line: bool,
        fg: u8,
        sub: u8,
    ) -> (i32, i32) {
        let t = cx.theme;
        let icon = t.icon;
        cx.icon(Icon::Folder, Rect::new(r.x, r.y, icon, r.h), icon, fg);
        let x = r.x + icon + t.mm(2.5);
        let w = (r.right() - x).max(0);
        let name_style = t.body.weight(Weight::SemiBold).gray(fg);
        let count_style = t.small.gray(sub);
        if one_line {
            let count_w = cx.text.width(count, count_style).ceil() as i32 + 1;
            cx.line(count, count_style, Rect::new(r.right() - count_w, r.y, count_w, r.h), HAlign::Right);
            let room = (r.right() - count_w - t.mm(3.0) - x).max(0);
            let name_w = (cx.text.width(name, name_style).ceil() as i32 + 1).min(room);
            cx.line(name, name_style, Rect::new(x, r.y, name_w, r.h), HAlign::Left);
            let gap = t.mm(2.0);
            return (x + name_w + gap, room - name_w - gap);
        }
        let (top, bottom) = two_lines(r, t);
        cx.line(name, name_style, Rect { x, w, ..top }, HAlign::Left);
        cx.line(count, count_style, Rect { x, w, ..bottom }, HAlign::Left);
        (r.right(), 0)
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_book_row(&self, cx: &mut DrawCx, book: &Book, r: Rect, pressed: bool, status: i32, fg: u8, sub: u8) {
        let t = cx.theme;
        let state = self.states.get(&book.id);
        // A check when finished, DNF when did not finish, the percent while reading, nothing unopened.
        let mut right = r.right();
        if state.is_some_and(|s| s.done()) {
            let size = t.icon_small;
            cx.icon(Icon::Check, Rect::new(r.right() - size, r.y, size, r.h), size, fg);
            right -= size + t.mm(3.0);
        } else if state.is_some_and(|s| s.did_not_finish) {
            let dnf = cx.l10n.t("library-row-dnf");
            let style = t.small.gray(sub);
            let w = cx.text.width(&dnf, style).ceil() as i32 + 1;
            cx.line(&dnf, style, Rect::new(r.right() - w, r.y, w, r.h), HAlign::Right);
            right -= w + t.mm(3.0);
        } else if let Some(state) = state.filter(|s| !s.position.0.is_empty()) {
            let percent = format!("{}%", state.progress.min(10000) / 100);
            let style = t.small.gray(sub);
            let w = cx.text.width(&percent, style).ceil() as i32 + 1;
            cx.line(&percent, style, Rect::new(r.right() - w, r.y, w, r.h), HAlign::Right);
            right -= w + t.mm(3.0);
        }
        let w = (right - r.x).max(0);
        let (top, bottom, bar) = book_lines(r, t);
        cx.line(&book.metadata.title, t.body.weight(Weight::SemiBold).gray(fg), Rect { w, ..top }, HAlign::Left);
        let tag = format_tag(book).filter(|_| self.format_tags);
        cx.line(&byline(book, cx.l10n, tag), t.small.gray(sub), Rect { w, ..bottom }, HAlign::Left);
        if let Some(fill) = Fill::of(state, self.progress) {
            let bar = Rect { w: (r.w - status - t.mm(3.0)).max(0), ..bar };
            progress::draw(cx, bar, book.metadata.length, fill, self.progress, pressed);
        }
    }
}

/// A book row's title, byline and progress bar, centred together in `r`.
/// Every book row keeps this layout, bar or not, so rows line up.
fn book_lines(r: Rect, t: &Theme) -> (Rect, Rect, Rect) {
    let (title_h, sub_h, gap, bar_h) = (t.mm(4.6), t.mm(3.8), t.mm(0.6), progress::height(t));
    let y = r.y + (r.h - title_h - sub_h - gap - bar_h) / 2;
    let bar_y = y + title_h + sub_h + gap;
    (Rect::new(r.x, y, r.w, title_h), Rect::new(r.x, y + title_h, r.w, sub_h), Rect::new(r.x, bar_y, r.w, bar_h))
}

/// A two-line row's title and second line, centred together in `r`.
fn two_lines(r: Rect, t: &Theme) -> (Rect, Rect) {
    let (title_h, sub_h) = (t.mm(4.6), t.mm(3.8));
    let y = r.y + (r.h - title_h - sub_h) / 2;
    (Rect::new(r.x, y, r.w, title_h), Rect::new(r.x, y + title_h, r.w, sub_h))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bylines_join_author_series_number_and_format() {
        let l10n = L10n::default();
        let mut book = crate::library::selection_tests::book(0);
        let m = &mut book.metadata;
        (m.authors, m.series, m.series_index) = ("Brandon Sanderson".into(), "Mistborn".into(), "3".into());
        assert_eq!(byline(&book, l10n, None), "Brandon Sanderson · Mistborn · Book 3");
        assert_eq!(byline(&book, l10n, Some("PDF")), "Brandon Sanderson · Mistborn · Book 3 · PDF");
        book.metadata.series_index.clear();
        assert_eq!(byline(&book, l10n, None), "Brandon Sanderson · Mistborn");
        book.metadata.authors.clear();
        book.metadata.series.clear();
        book.metadata.series_index = "3".into();
        assert_eq!(byline(&book, l10n, None), "");
        assert_eq!(byline(&book, l10n, Some("PDF")), "PDF");
        // Only books that aren't EPUB are tagged.
        book.path = "a/Saga.cbt".into();
        assert_eq!(format_tag(&book), Some("CBT"));
        book.path = "a/Saga.epub".into();
        assert_eq!(format_tag(&book), None);
        (book.metadata.authors, book.metadata.series, book.metadata.series_index) =
            ("نجيب محفوظ".into(), "الثلاثية".into(), "1".into());
        assert_eq!(byline(&book, l10n, None), "\u{2068}نجيب محفوظ\u{2069} · \u{2068}الثلاثية\u{2069} · Book 1");
        book.metadata.authors.clear();
        book.metadata.series_index.clear();
        assert_eq!(byline(&book, l10n, None), "الثلاثية");
    }
}
