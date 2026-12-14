//! The table of contents: one row per entry, paged. Entries with entries
//! under them fold: ▸ / ▾ in front opens or folds a section, and the title
//! jumps there. A table longer than two pages opens folded to its top level,
//! except along the path to the current entry (and through a lone root that
//! wraps the whole book); a shorter one opens unfolded. Folding isn't saved.
//! Each level indents one disclosure slot; top-level rows of a nested table
//! are SemiBold, and the current entry (or its folded section) is marked.
//! In crengine books a long press on an entry offers to leave it out of
//! progress, or to count it in again; left-out entries are dimmed.

use crate::document::{PageNumbering, Position, TocEntry};
use crate::geom::Rect;
use crate::gfx::HAlign;
use crate::i18n::L10n;
use crate::reader::TextMap;
use crate::store::HiddenSection;
use crate::ui::gesture::Gesture;
use crate::ui::theme::{INK2, LINE, Theme};
use crate::ui::widget::DrawCx;
use crate::ui::widgets::{List, ListEvent, MenuEvent, Pager, PopupMenu, Row, ToggleCell, TopBar};
use std::sync::Arc;

/// Nesting deeper than this draws at this depth: deep tables would push
/// titles off the screen.
const MAX_INDENT_DEPTH: usize = 3;

pub enum ContentsEvent {
    Close,
    Position(Position),
    HideNotes(bool),
    /// Leave this entry out of progress (true) or count it in again (false).
    LeaveOut(HiddenSection, bool),
}
pub struct Contents {
    screen: Rect,
    l10n: L10n,
    top: TopBar,
    hide_notes: Option<ToggleCell>,
    divider: Rect,
    list: List,
    pager: Pager,
    entries: Arc<[TocEntry]>,
    /// Per entry: formatted page label (`None` before the first book-page marker).
    labels: Vec<Option<String>>,
    /// Per entry: its parent entry, and whether entries sit under it.
    parent: Vec<Option<usize>>,
    has_children: Vec<bool>,
    /// Per entry: how many parents it has (0 at the top level).
    depths: Vec<usize>,
    /// Per entry with children: shown unfolded.
    open: Vec<bool>,
    /// The entries shown, in order: one per list row.
    shown: Vec<usize>,
    /// The entry holding the current page.
    current: Option<usize>,
    /// "p. 12 / 340", "p. 12–13 / 340", "p. iv", or empty while opening,
    /// before the first marker, or while pages are stale.
    position: String,
    /// True while the book hasn't finished opening (`pages == 0`).
    loading: bool,
    /// True while the book thread still works out the contents' pages (a
    /// huge book, just opened or laid out again).
    pending: bool,
    /// Bumped by each fold or unfold, so the reader sees a visual change.
    folds: usize,
    /// Per entry: left out of progress. None where entries can't be left
    /// out (PDF), which also means no long-press menu.
    left_out: Option<Vec<bool>>,
    /// The long-press menu and the entry it is for.
    popup: Option<(usize, PopupMenu)>,
}
impl Contents {
    /// `current` is the reader's page and `pages` the book's count (0 while
    /// it is still opening, when an empty table shows "Loading contents…").
    /// `left_out` is per entry, or None where entries can't be left out.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        t: &Theme,
        screen: Rect,
        toc: Arc<[TocEntry]>,
        numbering: PageNumbering<'_>,
        text: Option<&TextMap>,
        current_offset: Option<u64>,
        current: usize,
        pages: usize,
        pages_stale: bool,
        hide_notes: Option<bool>,
        left_out: Option<Vec<bool>>,
        l10n: L10n,
    ) -> Self {
        let mut top = TopBar::new(l10n.t("contents-title"), true);
        top.place(screen, t);
        let mut pager = Pager::new(1);
        // The position on the left, the pager on the right.
        // A little inside the screen margin, to leave the titles room.
        let pad = t.mm(4.5);
        let bar = Rect::new(pad, screen.bottom() - t.mm(11.0), screen.w - 2 * pad, t.mm(11.0));
        let pager_w = t.mm(42.0).min(bar.w * 3 / 5);
        pager.place(Rect::new(bar.right() - pager_w, bar.y, pager_w, bar.h), t);
        let mut list = List::new(Vec::new());
        list.slot = t.mm(3.5);
        let (hide_cell, divider, list_top) = match hide_notes {
            Some(on) => {
                let row = Rect::new(pad, t.top_bar + t.mm(1.0), screen.w - 2 * pad, t.row);
                let cell = ToggleCell::new(l10n.t("contents-leave-notes-out"), on, row, t);
                let div = Rect::new(pad, row.bottom(), screen.w - 2 * pad, t.border);
                (Some(cell), div, div.bottom() + t.mm(1.0))
            }
            None => (None, Rect::default(), t.top_bar + t.mm(2.0)),
        };
        let area = Rect::new(0, list_top, screen.w, bar.y - list_top);
        list.place(area, t.row, pad);
        let per = (area.h / t.row).max(1) as usize;

        let (parent, has_children, depths) = tree(&toc);
        let mut open = vec![toc.len() <= 2 * per; toc.len()];
        let current_entry = toc.iter().rposition(|e| e.page <= current);
        let mut ancestor = current_entry.and_then(|i| parent[i]);
        while let Some(a) = ancestor {
            open[a] = true;
            ancestor = parent[a];
        }
        // A lone root (the book's own title, say) would hide everything.
        let mut level: Vec<usize> = (0..toc.len()).filter(|&i| parent[i].is_none()).collect();
        while let [only] = level[..]
            && has_children[only]
        {
            open[only] = true;
            level = (only + 1..toc.len()).filter(|&i| parent[i] == Some(only)).collect();
        }

        let labels = entry_labels(numbering, &toc, text);
        let position = format_position(numbering, current, current_offset, pages, pages_stale, l10n);
        let mut contents = Self {
            screen,
            l10n,
            top,
            hide_notes: hide_cell,
            divider,
            list,
            pager,
            entries: toc,
            labels,
            parent,
            has_children,
            depths,
            open,
            shown: Vec::new(),
            current: current_entry,
            position,
            loading: pages == 0,
            pending: false,
            folds: 0,
            left_out,
            popup: None,
        };
        contents.rebuild();
        let marked = contents.marked().and_then(|m| contents.shown.iter().position(|&i| i == m));
        contents.list.page = contents.list.paging().clamp(marked.unwrap_or(0) / per);
        contents.pager.set(contents.list.page, contents.list.paging().pages());
        contents
    }

    /// Shows "Loading contents…" while the table is empty and its pages are
    /// still being worked out.
    pub fn set_pending(&mut self, pending: bool) {
        self.pending = pending;
    }

    /// Rebuilds the entry labels and position label for updated page-number
    /// settings, keeping the current fold state and list page.
    pub fn refresh_labels(
        &mut self,
        numbering: PageNumbering<'_>,
        text: Option<&TextMap>,
        current_offset: Option<u64>,
        current: usize,
        pages: usize,
        pages_stale: bool,
    ) {
        self.labels = entry_labels(numbering, &self.entries, text);
        self.position = format_position(numbering, current, current_offset, pages, pages_stale, self.l10n);
        self.loading = pages == 0;
        self.rebuild();
    }

    pub fn set_hide_notes(&mut self, on: bool) {
        if let Some(cell) = &mut self.hide_notes {
            cell.toggle.on = on;
        }
    }

    /// Marks the entries `section` names as left out of progress or not.
    pub fn set_left_out(&mut self, section: &HiddenSection, on: bool) {
        let Some(left_out) = &mut self.left_out else { return };
        for (flag, e) in left_out.iter_mut().zip(self.entries.iter()) {
            if e.position.0 == section.position && e.level == section.level {
                *flag = on;
            }
        }
        self.rebuild();
    }

    #[cfg(test)]
    pub fn has_popup(&self) -> bool {
        self.popup.is_some()
    }

    /// The long-press menu's items and where they are.
    #[cfg(test)]
    pub fn popup_items(&self, t: &Theme) -> Vec<(String, Rect)> {
        let Some((_, menu)) = &self.popup else { return Vec::new() };
        menu.items.iter().map(|(_, label)| label.clone()).zip(menu.item_rects(t)).collect()
    }

    /// Where the entry titled `title` is in the list, if it shows on this page.
    #[cfg(test)]
    pub fn entry_rect(&self, title: &str) -> Option<Rect> {
        let row = self.shown.iter().position(|&i| self.entries[i].title == title)?;
        let range = self.list.paging().range(self.list.page);
        range.contains(&row).then(|| self.list.row_rect(row - range.start))
    }

    /// Whether the entry titled `title` shows as left out.
    #[cfg(test)]
    pub fn dimmed(&self, title: &str) -> bool {
        let row = self.shown.iter().position(|&i| self.entries[i].title == title);
        row.is_some_and(|row| self.list.rows[row].dim)
    }

    #[cfg(test)]
    pub fn has_hide_notes(&self) -> bool {
        self.hide_notes.is_some()
    }

    #[cfg(test)]
    pub fn hide_notes_rect(&self) -> Option<Rect> {
        self.hide_notes.as_ref().map(|c| c.cell)
    }

    #[cfg(test)]
    pub fn labels(&self) -> &[Option<String>] {
        &self.labels
    }
    #[cfg(test)]
    pub fn position(&self) -> &str {
        &self.position
    }

    #[cfg(test)]
    pub fn row_values(&self) -> Vec<Option<&str>> {
        self.list.rows.iter().map(|r| r.value.as_deref()).collect()
    }

    /// The entry the mark goes on: the current one, or the folded section
    /// that hides it.
    fn marked(&self) -> Option<usize> {
        let mut m = self.current?;
        while !self.is_shown(m) {
            m = self.parent[m]?;
        }
        Some(m)
    }

    fn is_shown(&self, i: usize) -> bool {
        let mut p = self.parent[i];
        while let Some(a) = p {
            if !self.open[a] {
                return false;
            }
            p = self.parent[a];
        }
        true
    }

    /// Recomputes the shown entries and their rows, keeping the page.
    fn rebuild(&mut self) {
        let step = self.list.slot;
        self.shown = (0..self.entries.len()).filter(|&i| self.is_shown(i)).collect();
        let nested = self.has_children.iter().any(|&c| c);
        let marked = self.marked();
        let rows = self
            .shown
            .iter()
            .map(|&i| {
                let e = &self.entries[i];
                let depth = self.depths[i];
                let indent = depth.min(MAX_INDENT_DEPTH) as i32 * step;
                let mut row = Row::new(e.title.clone());
                if let Some(label) = &self.labels[i] {
                    row = row.value(label.clone());
                }
                row = if self.has_children[i] {
                    row.disclosure(self.open[i]).indent(indent)
                } else {
                    // Leaves line up with their siblings' titles, past the triangles.
                    row.indent(indent + if nested { step } else { 0 })
                };
                if nested && depth == 0 {
                    row = row.bold();
                }
                if Some(i) == marked {
                    row = row.mark();
                }
                if self.left_out.as_ref().is_some_and(|l| l[i]) {
                    row = row.dim();
                }
                row
            })
            .collect();
        self.list.rows = rows;
        self.list.page = self.list.paging().clamp(self.list.page);
        self.pager.set(self.list.page, self.list.paging().pages());
    }

    pub fn draw(&mut self, cx: &mut DrawCx) {
        cx.canvas.fill(crate::ui::theme::PAPER);
        self.top.draw(cx);
        if let Some(cell) = &self.hide_notes {
            cell.draw(cx);
            cx.fill(self.divider, LINE);
        }
        self.list.draw(cx);
        self.pager.draw(cx);
        let t = cx.theme;
        let bar = self.pager.rect();
        let pad = cx.canvas.width() as i32 - bar.right();
        cx.line(&self.position, t.small.gray(INK2), Rect::new(pad, bar.y, bar.x - pad, bar.h), HAlign::Left);
        if self.entries.is_empty() {
            let empty_y = if self.hide_notes.is_some() { self.divider.bottom() + t.mm(1.0) } else { t.top_bar };
            cx.line(
                &if self.loading || self.pending { cx.l10n.t("contents-loading") } else { cx.l10n.t("contents-empty") },
                t.body,
                Rect::new(t.margin, empty_y, cx.canvas.width() as i32 - 2 * t.margin, t.row),
                HAlign::Left,
            );
        }
        if let Some((_, menu)) = &self.popup {
            menu.draw(cx);
        }
    }
    #[cfg(test)]
    pub fn shows_loading(&self) -> bool {
        self.entries.is_empty() && (self.loading || self.pending)
    }
    #[allow(clippy::type_complexity)]
    pub fn visual_state(
        &self,
    ) -> (
        bool,
        Option<bool>,
        (usize, usize, bool, bool, bool),
        (usize, Option<usize>, bool),
        usize,
        Option<(usize, Option<usize>)>,
    ) {
        (
            self.top.is_pressed(),
            self.hide_notes.as_ref().map(|c| c.toggle.on),
            self.pager.visual_state(),
            self.list.visual_state(),
            self.folds,
            self.popup.as_ref().map(|(i, menu)| (*i, menu.is_pressed())),
        )
    }

    pub fn on_key(&mut self, key: crate::platform::KeyAction) -> bool {
        if self.popup.is_some() {
            return false;
        }
        let Some(page) = self.pager.on_key(key) else { return false };
        self.list.page = page;
        true
    }

    pub fn on_gesture(&mut self, g: &Gesture, t: &Theme) -> Option<ContentsEvent> {
        if let Some((i, menu)) = &mut self.popup {
            let i = *i;
            // The long press that opened the menu ends on the row.
            if g.ends_touch() {
                self.list.on_gesture(g);
            }
            match menu.on_gesture(g, t) {
                Some(MenuEvent::Chosen(_)) => {
                    self.popup = None;
                    let hide = !self.left_out.as_ref().is_some_and(|l| l[i]);
                    let e = &self.entries[i];
                    let section = HiddenSection { position: e.position.0.clone(), level: e.level };
                    return Some(ContentsEvent::LeaveOut(section, hide));
                }
                Some(MenuEvent::Dismissed) => self.popup = None,
                Some(MenuEvent::Switched(_) | MenuEvent::Paged) | None => {}
            }
            return None;
        }
        if self.top.on_gesture(g) {
            return Some(ContentsEvent::Close);
        }
        if let Some(cell) = &mut self.hide_notes
            && let Some(on) = cell.on_gesture(g)
        {
            return Some(ContentsEvent::HideNotes(on));
        }
        self.pager.on_gesture(g);
        if let Gesture::Swipe { dir, .. } = g {
            self.pager.on_swipe(*dir);
        }
        self.list.page = self.pager.page;
        match self.list.on_gesture(g) {
            Some(ListEvent::Tapped(row)) => {
                return Some(ContentsEvent::Position(self.entries[self.shown[row]].position.clone()));
            }
            Some(ListEvent::LongPressed(row)) => {
                if let (Some(left_out), Gesture::LongPress(p)) = (&self.left_out, g) {
                    let i = self.shown[row];
                    let label = self.l10n.t(if left_out[i] { "contents-count-in" } else { "contents-leave-out" });
                    self.popup = Some((i, PopupMenu::open(vec![(None, label.into_owned())], *p, self.screen, t)));
                }
            }
            Some(ListEvent::Lead(row)) => {
                // Only rows after the tapped one move, so it stays on this page.
                let i = self.shown[row];
                self.open[i] = !self.open[i];
                self.folds += 1;
                self.rebuild();
            }
            _ => {}
        }
        None
    }
}

/// An entry's label: its screen page, or its generated page from its text
/// start (`TextMap::starts` by position) where generated pages apply.
fn entry_labels(numbering: PageNumbering<'_>, toc: &[TocEntry], text: Option<&TextMap>) -> Vec<Option<String>> {
    toc.iter().map(|e| numbering.point_label(e.page, text.and_then(|t| t.starts.get(&e.position.0).copied()))).collect()
}

/// Formats the current position ("p. 12 / 340", "p. 12–13 / 340", "p. iv"),
/// or empty while pages are stale in a non-generated mode or no label
/// applies. Generated pages show during a preview, as in the bars.
fn format_position(
    numbering: PageNumbering<'_>,
    current: usize,
    current_offset: Option<u64>,
    pages: usize,
    pages_stale: bool,
    l10n: L10n,
) -> String {
    if pages_stale && !numbering.uses_generated() {
        return String::new();
    }
    numbering
        .position_label(current, current_offset, pages)
        .map_or_else(String::new, |label| l10n.fmt("contents-page-position", &[("label", label.into())]))
}

/// Each entry's parent (the nearest earlier entry with a lower level),
/// whether any entry has it as parent, and its depth (how many parents it
/// has). Levels may skip (1 → 3).
fn tree(toc: &[TocEntry]) -> (Vec<Option<usize>>, Vec<bool>, Vec<usize>) {
    let mut parent = vec![None; toc.len()];
    let mut has_children = vec![false; toc.len()];
    let mut depths = vec![0; toc.len()];
    let mut stack: Vec<usize> = Vec::new();
    for (i, e) in toc.iter().enumerate() {
        while stack.last().is_some_and(|&s| toc[s].level >= e.level) {
            stack.pop();
        }
        if let Some(&p) = stack.last() {
            parent[i] = Some(p);
            has_children[p] = true;
            depths[i] = depths[p] + 1;
        }
        stack.push(i);
    }
    (parent, has_children, depths)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::{GeneratedPages, PageMap, PageMapEntry};
    use crate::geom::Point;
    use crate::page_layout::PageNumbers;

    fn entry(title: &str, level: usize, page: usize) -> TocEntry {
        TocEntry { title: title.into(), level, page, position: Position(title.into()), y: None }
    }

    fn tap(c: &mut Contents, p: Point) -> Option<ContentsEvent> {
        c.on_gesture(&Gesture::Down(p), &Theme::for_dpi(300));
        c.on_gesture(&Gesture::Tap(p), &Theme::for_dpi(300))
    }

    fn titles(c: &Contents) -> Vec<&str> {
        c.shown.iter().map(|&i| c.entries[i].title.as_str()).collect()
    }

    #[test]
    fn long_tables_fold_to_the_current_entry_and_sections_toggle_in_place() {
        let theme = Theme::for_dpi(300);
        let screen = Rect::new(0, 0, 1072, 1448);
        // A lone root wrapping 20 parts of 3 chapters each; levels skip 2 → 4.
        let mut toc = vec![entry("Book", 1, 0)];
        for p in 0..20 {
            toc.push(entry(&format!("Part {p}"), 2, p * 10));
            for c in 0..3 {
                toc.push(entry(&format!("Part {p} ch {c}"), 4, p * 10 + c * 3 + 1));
            }
        }
        let toc: Arc<[TocEntry]> = toc.into();
        let empty = PageMap::default();
        let l10n = L10n::default();
        let screen_num = PageNumbering {
            stable: GeneratedPages::Screen,
            map: &empty,
            mode: PageNumbers::Screen,
            hidden: crate::reader::hidden::Hidden::none(),
        };
        let mut c =
            Contents::new(&theme, screen, toc.clone(), screen_num, None, None, 54, 200, false, None, None, l10n);
        assert_eq!(c.position, "p. 55 / 200");
        // The root opens by itself, and only the current part shows its chapters.
        let mut expected = vec!["Book".to_string()];
        for p in 0..20 {
            expected.push(format!("Part {p}"));
            if p == 5 {
                expected.extend((0..3).map(|ch| format!("Part 5 ch {ch}")));
            }
        }
        assert_eq!(titles(&c), expected);
        let row = c.shown.iter().position(|&i| c.entries[i].title == "Part 5 ch 1").unwrap();
        assert!(c.list.rows[row].mark);
        let per = c.list.paging().range(0).len();
        assert_eq!(c.list.page, row / per, "opens on the current entry's page");
        assert!(c.list.rows[0].bold && !c.list.rows[1].bold, "only the top level is bold");
        let step = c.list.slot;
        assert_eq!((c.list.rows[1].indent, c.list.rows[row].indent), (step, 3 * step), "one slot per level, past ▸");
        let mut expected_depths = vec![0];
        for _ in 0..20 {
            expected_depths.extend([1, 2, 2, 2]);
        }
        assert_eq!(c.depths, expected_depths);

        // Folding Part 5 keeps it on this page and moves the mark onto it.
        let part5 = c.shown.iter().position(|&i| c.entries[i].title == "Part 5").unwrap();
        let page = part5 / per;
        let pages = c.list.paging().pages();
        c.pager.set(page, pages);
        let y = c.list.row_rect(part5 % per).center().y;
        assert!(tap(&mut c, Point::new(5, y)).is_none());
        assert_eq!(c.shown.len(), 21);
        assert_eq!(c.list.page, page);
        assert!(c.list.rows[part5].mark);
        // Unfolding another part; its title still jumps there.
        let part6 = part5 + 1;
        let y = c.list.row_rect(part6 % per).center().y;
        tap(&mut c, Point::new(5, y));
        assert_eq!(titles(&c)[part6 + 1], "Part 6 ch 0");
        assert_eq!(c.list.rows[part6 + 1].indent, 3 * step, "unfolding a deep section indents as before");
        let jump = tap(&mut c, Point::new(600, y));
        assert!(matches!(jump, Some(ContentsEvent::Position(Position(p))) if p == "Part 6"));

        // A table that fits on two pages opens unfolded.
        let c = Contents::new(&theme, screen, toc[..5].into(), screen_num, None, None, 0, 200, false, None, None, l10n);
        assert_eq!(c.shown.len(), 5);

        // Book pages: entries use the first label on their screen page (blank before
        // the first marker); the header uses the bar's range + total form, and is
        // hidden while pages are stale while rows keep their labels.
        let map = PageMap {
            entries: vec![
                PageMapEntry { page: 2, label: "iv".into() },
                PageMapEntry { page: 7, label: "12".into() },
                PageMapEntry { page: 7, label: "13".into() },
                PageMapEntry { page: 20, label: "340".into() },
            ],
        };
        let short_toc: Arc<[TocEntry]> =
            [entry("Cover", 1, 0), entry("Preface", 1, 2), entry("Chapter 1", 1, 7)].into();
        let book_num = PageNumbering {
            stable: GeneratedPages::Screen,
            map: &map,
            mode: PageNumbers::Book,
            hidden: crate::reader::hidden::Hidden::none(),
        };
        let c = Contents::new(&theme, screen, short_toc.clone(), book_num, None, None, 7, 25, false, None, None, l10n);
        assert_eq!(c.position(), "p. 12–13 / 340");
        assert_eq!(c.row_values(), vec![None, Some("iv"), Some("12")]);
        let front =
            Contents::new(&theme, screen, short_toc.clone(), book_num, None, None, 0, 25, false, None, None, l10n);
        assert_eq!(front.position(), "");
        assert!(!front.loading);
        let roman =
            Contents::new(&theme, screen, short_toc.clone(), book_num, None, None, 2, 25, false, None, None, l10n);
        assert_eq!(roman.position(), "p. iv");
        // While pages are stale, the header is hidden in both modes; rows keep theirs.
        let stale_book =
            Contents::new(&theme, screen, short_toc.clone(), book_num, None, None, 7, 25, true, None, None, l10n);
        assert_eq!(stale_book.position(), "");
        assert_eq!(stale_book.row_values(), vec![None, Some("iv"), Some("12")]);
        let stale_screen = Contents::new(
            &theme,
            screen,
            short_toc,
            PageNumbering {
                stable: GeneratedPages::Screen,
                map: &map,
                mode: PageNumbers::Screen,
                hidden: crate::reader::hidden::Hidden::none(),
            },
            None,
            None,
            7,
            25,
            true,
            None,
            None,
            l10n,
        );
        assert_eq!(stale_screen.position(), "");
        assert_eq!(stale_screen.row_values(), vec![Some("1"), Some("3"), Some("8")]);
    }
}
