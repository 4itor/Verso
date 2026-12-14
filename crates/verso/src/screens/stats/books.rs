//! Reading Stats' Books tab: every book read or finished (`All`, most time
//! first) or only those finished (`Finished`, latest finish first), a page
//! at a time. A book deleted in Verso keeps its name from `stats/books.json`
//! and a `Removed` tag (its reading state went with it); a book finished
//! without time recorded here (before statistics, or imported from KOReader)
//! shows its finish date rather than `0 min · 0 pages`.
//!
//! Tapping a book opens its Book Stats sheet: a bottom sheet in portrait, a
//! side sheet in landscape, with its totals and its sessions, newest first,
//! paged. A book with time recorded has a Reset button beside the sessions'
//! label, which asks the screen to reset its statistics.

use std::borrow::Cow;

use super::overview::{Sizes, draw_kpis};
use super::{compact, days, duration, grouped, line_h, long_date, pages, session_h, short_date, short_duration};
use crate::geom::Rect;
use crate::gfx::{HAlign, Icon, Weight};
use crate::i18n::L10n;
use crate::platform::RefreshMode;
use crate::stats::Day;
use crate::stats::aggregate::{BookLine, Filter, History};
use crate::store::BookStateIds;
use crate::ui::gesture::{Direction, Gesture};
use crate::ui::theme::{FILL, INK, INK_FILL, INK2, INK3, LINE, PAPER, Theme};
use crate::ui::widget::{DrawCx, Press, PressEvent};
use crate::ui::widgets::{Button, ButtonKind, Pager, PagerEvent, Segmented, Sheet};

const FILTERS: [Filter; 2] = [Filter::All, Filter::Finished];

fn filter_labels(l10n: L10n) -> [Cow<'static, str>; 2] {
    [l10n.t("stats-filter-all"), l10n.t("stats-filter-finished")]
}

/// Where everything goes; see `BooksTab::place`.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Layout {
    count: Rect,
    pub(super) list: Rect,
}

pub struct BooksTab {
    pub filter: Filter,
    pub(super) filters: Segmented,
    pub(super) pager: Pager,
    pub(super) sheet: Option<BookSheet>,
    /// The ids with a reading state, read with the history: a book deleted
    /// in Verso has none.
    kept: BookStateIds,
    /// The listed book a touch started on.
    pressed: Option<usize>,
    press: Press,
    pub(super) l: Layout,
    pub(super) row_h: i32,
    screen: Rect,
}

impl BooksTab {
    pub fn new(kept: BookStateIds, l10n: L10n) -> Self {
        let labels = filter_labels(l10n);
        let label_refs = labels.each_ref().map(Cow::as_ref);
        Self {
            filter: Filter::All,
            filters: Segmented::texts(&label_refs, 0),
            pager: Pager::new(1),
            sheet: None,
            kept,
            pressed: None,
            press: Press::default(),
            l: Layout::default(),
            row_h: 1,
            screen: Rect::default(),
        }
    }

    pub fn place(&mut self, t: &Theme, area: Rect, screen: Rect) {
        self.screen = screen;
        let compact = compact(t, screen);
        let short = screen.h < t.mm(100.0);
        let z = Sizes::new(t, compact);
        let top = Rect { h: z.seg_h, ..area };
        let filters = Rect { w: t.mm(40.0).min(area.w / 2), ..top };
        self.filters.place(filters);
        let pager_h = t.mm(if short { 9.5 } else { 10.5 });
        let list_y = top.bottom() + t.mm(1.6);
        let pager = Rect::new(area.x, area.bottom() - pager_h, area.w, pager_h);
        self.pager.place(pager, t);
        self.row_h = t.mm(if short {
            12.2
        } else if compact {
            13.6
        } else {
            14.5
        });
        self.l = Layout {
            count: Rect { x: filters.right() + t.mm(3.0), w: top.right() - filters.right() - t.mm(3.0), ..top },
            list: Rect::new(area.x, list_y, area.w, pager.y - list_y),
        };
    }

    pub fn per_page(&self) -> usize {
        (self.l.list.h / self.row_h).max(1) as usize
    }

    /// Lists `filter`'s books from the first page.
    pub fn set_filter(&mut self, filter: Filter, history: &History) {
        self.filter = filter;
        self.filters.selected = FILTERS.iter().position(|&f| f == filter).unwrap_or(0);
        self.pager.set(0, history.books(filter).len().div_ceil(self.per_page()));
    }

    /// The page holding the `first`th book.
    pub fn show_first(&mut self, first: usize, history: &History) {
        let pages = history.books(self.filter).len().div_ceil(self.per_page());
        self.pager.set(first / self.per_page(), pages);
    }

    pub fn first_shown(&self) -> usize {
        self.pager.page * self.per_page()
    }

    pub fn open_book(&mut self, t: &Theme, id: &str, history: &History, l10n: L10n) {
        let Some(book) = history.book(id) else { return };
        let removed = !self.is_kept(id);
        let sessions = history.session_indices(id);
        self.sheet = Some(BookSheet::new(t, self.screen, book, sessions, removed, l10n));
    }

    /// After the files were read again: books may have been deleted or
    /// imported meanwhile. Keeps the page and the sheet open, but drops a
    /// held row: another book may sit at its index now.
    pub fn reload(&mut self, history: &History, kept: BookStateIds) {
        self.kept = kept;
        self.pressed = None;
        self.press = Press::default();
        self.show_first(self.first_shown(), history);
        if let Some(id) = self.sheet.as_ref().map(|s| s.id.clone()) {
            match history.book(&id) {
                Some(_) => {
                    let removed = !self.is_kept(&id);
                    let sheet = self.sheet.as_mut().unwrap();
                    sheet.removed = removed;
                    sheet.sessions = history.session_indices(&id);
                }
                None => self.sheet = None,
            }
        }
    }

    pub(super) fn is_kept(&self, id: &str) -> bool {
        self.kept.contains(id)
    }

    /// The rows of the page shown, by index in the list.
    fn rows(&self, count: usize) -> Vec<(usize, Rect)> {
        let first = self.first_shown();
        let row = |k: usize| Rect { y: self.l.list.y + k as i32 * self.row_h, h: self.row_h, ..self.l.list };
        (first..(first + self.per_page()).min(count)).enumerate().map(|(k, i)| (i, row(k))).collect()
    }

    /// A page button pages the open sheet's sessions, or else the list.
    pub fn on_key(&mut self, key: crate::platform::KeyAction) -> bool {
        match &mut self.sheet {
            Some(sheet) => sheet.pager.on_key(key).is_some(),
            None => self.pager.on_key(key).is_some(),
        }
    }

    /// What shows pressed or open: the filters, the pager, the held row,
    /// and the open book sheet.
    #[allow(clippy::type_complexity)]
    pub fn visual_state(
        &self,
    ) -> (
        usize,
        (usize, usize, bool, bool, bool),
        Option<usize>,
        bool,
        Option<(bool, (usize, usize, bool, bool, bool), bool)>,
    ) {
        (
            self.filters.selected,
            self.pager.visual_state(),
            self.pressed,
            self.press.is_down(),
            self.sheet.as_ref().map(|s| s.visual_state()),
        )
    }

    /// The book whose Reset button was tapped, if one was.
    pub fn on_gesture(&mut self, g: &Gesture, t: &Theme, history: &History, l10n: L10n) -> Option<String> {
        if let Some(sheet) = &mut self.sheet {
            match sheet.on_gesture(g) {
                Some(SheetEvent::Close) => self.sheet = None,
                Some(SheetEvent::Reset) => return Some(sheet.id.clone()),
                None => {}
            }
            return None;
        }
        if let Some(i) = self.filters.on_gesture(g) {
            self.set_filter(FILTERS[i], history);
            return None;
        }
        if let Gesture::Swipe { dir, from, .. } = *g
            && self.l.list.contains(from)
            && matches!(dir, Direction::Left | Direction::Right)
        {
            self.pressed = None;
            self.press = Press::default();
            self.pager.on_swipe(dir);
            return None;
        }
        if matches!(self.pager.on_gesture(g), Some(PagerEvent::Changed(_))) {
            return None;
        }
        let books = history.books(self.filter);
        if let Gesture::Down(p) = *g {
            self.pressed = self.rows(books.len()).into_iter().find(|(_, r)| r.contains(p)).map(|(i, _)| i);
        }
        let i = self.pressed?;
        let row = self.rows(books.len()).into_iter().find(|&(j, _)| j == i).map(|(_, r)| r).unwrap_or_default();
        if self.press.on_gesture(g, row) == Some(PressEvent::Tap)
            && let Some(book) = books.get(i)
        {
            let id = book.id.clone();
            self.open_book(t, &id, history, l10n);
        }
        if !self.press.is_down() {
            self.pressed = None;
        }
        None
    }

    pub fn draw(&mut self, cx: &mut DrawCx, history: &History) {
        let t = cx.theme;
        let l10n = cx.l10n;
        self.filters.draw(cx);
        let books = history.books(self.filter);
        self.pager.set(self.pager.page, books.len().div_ceil(self.per_page()));
        let count = match self.filter {
            Filter::All => l10n.count("stats-books-count", books.len()),
            Filter::Finished => l10n.count("stats-books-finished-count", books.len()),
        };
        cx.line(&count, t.small.gray(INK2), self.l.count, HAlign::Right);
        let most = books.iter().map(|b| b.totals.secs).max().unwrap_or(0).max(1);
        let rows = self.rows(books.len());
        for (k, &(i, r)) in rows.iter().enumerate() {
            let book = books[i];
            let removed = !self.is_kept(&book.id);
            let pressed = self.pressed == Some(i) && self.press.is_down();
            let row =
                Row { book, removed, filter: self.filter, most, today: history.today(), last: k + 1 == rows.len() };
            row.draw(cx, r, pressed);
        }
        if books.is_empty() {
            let note = match self.filter {
                Filter::All => l10n.t("stats-books-empty-all"),
                Filter::Finished => l10n.t("stats-books-empty-finished"),
            };
            cx.paragraph(&note, t.body.gray(INK2), self.l.list.inset_xy(0, self.l.list.h / 3), HAlign::Center);
        }
        self.pager.draw(cx);
        if let Some(sheet) = &mut self.sheet {
            sheet.draw(cx, history);
        }
    }
}

/// A book's name, or what stands for it when no record names it.
pub(super) fn title(book: &BookLine, l10n: L10n) -> Cow<'_, str> {
    if book.title.is_empty() { l10n.t("stats-untitled") } else { Cow::Borrowed(&book.title) }
}

/// `Finished 14 Oct 2026`, or `Finished` on a day nobody knows.
fn finished(book: &BookLine, l10n: L10n) -> String {
    match book.finished_dates.last() {
        Some(&day) => l10n.fmt("stats-finished-on", &[("date", long_date(day, l10n).into())]),
        None => l10n.t("stats-status-finished").into_owned(),
    }
}

/// Where the book stands now. A book unfinished with finishes before is
/// being read again (a re-read, or a finish undone after one).
fn status(book: &BookLine, l10n: L10n) -> Cow<'static, str> {
    match (book.finished, book.finished_dates.is_empty()) {
        (true, _) => l10n.t("stats-status-finished"),
        (false, true) => l10n.t("status-reading"),
        (false, false) => l10n.t("stats-status-rereading"),
    }
}

/// One book in the list.
struct Row<'a> {
    book: &'a BookLine,
    removed: bool,
    filter: Filter,
    /// The most time any listed book has, for the bars.
    most: u64,
    today: Day,
    last: bool,
}

/// What a book's row says on the right, big then small: its time and
/// whether it is finished, or under `Finished` its latest finish and time.
/// A book without time recorded says so rather than `0 min`.
pub(super) fn right_side(b: &BookLine, filter: Filter, today: Day, l10n: L10n) -> (String, String) {
    let time = |none: &str| if b.totals.secs > 0 { short_duration(b.totals.secs, l10n) } else { none.to_owned() };
    let no_time = l10n.t("stats-no-time-logged");
    match filter {
        Filter::All if b.totals.secs == 0 => (l10n.t("stats-status-finished").into_owned(), no_time.into_owned()),
        Filter::All => (time(""), status(b, l10n).into_owned()),
        Filter::Finished => {
            let day = b
                .finished_dates
                .last()
                .map_or_else(|| l10n.t("stats-status-finished").into_owned(), |&d| short_date(d, today, l10n));
            (day, time(&no_time))
        }
    }
}

impl Row<'_> {
    fn draw(&self, cx: &mut DrawCx, r: Rect, pressed: bool) {
        let t = cx.theme;
        let l10n = cx.l10n;
        let b = self.book;
        let (fg, fg2) = if pressed {
            cx.fill(r, INK_FILL);
            cx.hint(r, RefreshMode::Fast);
            (PAPER, PAPER)
        } else {
            (INK, INK2)
        };
        if !self.last && !pressed {
            cx.fill(Rect { y: r.bottom() - t.hairline, h: t.hairline, ..r }, LINE);
        }
        let bold = t.body.weight(Weight::SemiBold).gray(fg);
        let (main, sub) = right_side(b, self.filter, self.today, l10n);
        let chevron = t.icon_small;
        let right_w = cx.text.width(&main, bold).max(cx.text.width(&sub, t.caption)).ceil() as i32;
        let right = Rect::new(r.right() - chevron - t.mm(1.4) - right_w, r.y, right_w, r.h);
        cx.icon(
            Icon::ChevronRight,
            Rect { x: r.right() - chevron, w: chevron, ..r },
            chevron,
            if pressed { PAPER } else { INK2 },
        );
        let (main_h, sub_h) = (line_h(t.body), line_h(t.caption));
        let y = r.center().y - (main_h + sub_h) / 2;
        cx.line(&main, bold, Rect { y, h: main_h, ..right }, HAlign::Right);
        cx.line(&sub, t.caption.gray(fg2), Rect { y: y + main_h, h: sub_h, ..right }, HAlign::Right);
        // The left side: the title (and tag), the author and totals, a bar.
        let left = Rect { w: right.x - t.mm(2.5) - r.x, ..r };
        let bar = self.filter == Filter::All && b.totals.secs > 0;
        let block = line_h(t.body) + t.mm(0.45) + line_h(t.small) + if bar { t.mm(1.7) } else { 0 };
        let mut y = r.center().y - block / 2;
        let tag = l10n.t("stats-removed-tag");
        let tag_style = t.caption.weight(Weight::SemiBold).gray(fg2);
        let tag_w = if self.removed { cx.text.width(&tag, tag_style).ceil() as i32 + 2 * t.mm(1.0) } else { 0 };
        let name = title(b, l10n);
        let room = left.w - if self.removed { tag_w + t.mm(1.2) } else { 0 };
        let name_w = (cx.text.width(&name, bold).ceil() as i32).min(room).max(0);
        cx.line(&name, bold, Rect::new(left.x, y, name_w, main_h), HAlign::Left);
        if self.removed {
            let h = line_h(t.caption);
            let pill = Rect::new(left.x + name_w + t.mm(1.2), y + (main_h - h) / 2, tag_w, h);
            cx.canvas.stroke_rounded_rect(
                pill,
                t.mm(0.7) as f32,
                t.hairline as f32,
                if pressed { PAPER } else { INK3 },
            );
            cx.line(&tag, tag_style, pill, HAlign::Center);
        }
        y += main_h + t.mm(0.45);
        let mut parts: Vec<String> = Vec::new();
        if !b.authors.is_empty() {
            parts.push(crate::gfx::isolate_bidi(&b.authors).into_owned());
        }
        if b.totals.secs > 0 {
            parts.push(pages(b.totals.pages, l10n));
            parts.push(l10n.fmt("stats-days-compact", &[("days", b.days_read.into())]));
        } else {
            parts.push(finished(b, l10n));
        }
        cx.line(&parts.join(" · "), t.small.gray(fg2), Rect::new(left.x, y, left.w, line_h(t.small)), HAlign::Left);
        if bar {
            let track =
                Rect::new(left.x, y + line_h(t.small) + t.mm(1.0), (left.w * 72 / 100).min(t.mm(44.0)), t.mm(0.7));
            cx.fill(track, if pressed { INK2 } else { FILL });
            let w = (i64::from(track.w) * b.totals.secs as i64 / self.most as i64) as i32;
            cx.fill(Rect { w: w.max(1), ..track }, if pressed { PAPER } else { INK_FILL });
        }
    }
}

/// Where the Book Stats sheet's parts go.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct SheetLayout {
    sub: Rect,
    pub(super) kpis: Rect,
    dates: Rect,
    label: Rect,
    pub(super) list: Rect,
    /// The note in place of the totals, without time recorded.
    note: Rect,
}

/// One book's totals and sessions.
pub(super) struct BookSheet {
    pub(super) id: String,
    pub(super) sheet: Sheet,
    pub(super) pager: Pager,
    pub(super) l: SheetLayout,
    /// Beside the sessions' label; None without time recorded.
    pub(super) reset: Option<Button>,
    per_page: usize,
    /// Indexes into the history's sessions, newest first.
    pub(super) sessions: Vec<usize>,
    removed: bool,
    compact: bool,
}

/// What a touch on the Book Stats sheet asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SheetEvent {
    Close,
    Reset,
}

impl BookSheet {
    pub(super) fn new(
        t: &Theme,
        screen: Rect,
        book: &BookLine,
        sessions: Vec<usize>,
        removed: bool,
        l10n: L10n,
    ) -> Self {
        let compact = compact(t, screen);
        let landscape = screen.w > screen.h;
        let z = Sizes::new(t, compact);
        let timed = book.totals.secs > 0;
        let (header, pad) = (t.mm(13.0), t.mm(3.5));
        let sub_h = line_h(t.small) + t.mm(2.0);
        let note_h = 2 * t.mm(2.8) + 3 * t.body.line_height().round() as i32;
        let name = title(book, l10n);
        // In portrait the sessions' label shares its row with the Reset
        // button; a side sheet has it at its foot, beside the pager.
        let (reset_h, pager_h) = (t.mm(7.5), t.mm(7.5));
        let (gap_above, label_h, gap_below) = if landscape {
            (t.mm(2.2), line_h(t.section), t.mm(0.8))
        } else {
            (t.mm(1.0), line_h(t.section).max(reset_h), t.mm(0.3))
        };
        // Above the sessions: the header, the line under it, the totals,
        // the dates and the sessions' label.
        let above = header + sub_h + z.kpis_h(t) + t.mm(1.6) + line_h(t.small) + gap_above + label_h + gap_below;
        let row = session_h(t);
        let most = if landscape { screen.h } else { screen.h * if compact { 80 } else { 75 } / 100 };
        let mut per_page = ((most - above - pad - pager_h) / row).max(1) as usize;
        let count = sessions.len();
        let height = match count {
            _ if !timed => header + sub_h + note_h + pad,
            n if n <= per_page => {
                per_page = n.max(1);
                above + per_page as i32 * row + pad
            }
            _ => above + per_page as i32 * row + pager_h + pad,
        };
        let sheet = if landscape {
            Sheet::side(name, screen.w * 62 / 100, true, screen, t)
        } else {
            Sheet::open(name, height, screen, t)
        };
        let c = sheet.content(t);
        let sub = Rect { h: line_h(t.small), ..c };
        let kpis = Rect { y: c.y + sub_h, h: z.kpis_h(t), ..c };
        let dates = Rect { y: kpis.bottom() + t.mm(1.6), h: line_h(t.small), ..c };
        let row_y = dates.bottom() + gap_above;
        let label = Rect { y: row_y + (label_h - line_h(t.section)) / 2, h: line_h(t.section), ..c };
        let list_y = row_y + label_h + gap_below;
        let list = Rect { y: list_y, h: per_page as i32 * row, ..c };
        // At the foot of a side sheet; under the sessions in a bottom one.
        let pager_y = if landscape { c.bottom() - pad - pager_h } else { list.bottom() };
        let reset_w = t.mm(22.0).min(c.w / 3);
        let reset = timed.then(|| {
            let mut button = Button::new(l10n.t("stats-reset-book"), ButtonKind::Secondary);
            let y = if landscape { pager_y } else { row_y + (label_h - reset_h) / 2 };
            button.place(Rect::new(c.right() - reset_w, y, reset_w, reset_h), t);
            button
        });
        let beside = |r: Rect| match &reset {
            Some(b) => Rect { w: b.rect().x - t.mm(2.0) - r.x, ..r },
            None => r,
        };
        let label = if landscape { label } else { beside(label) };
        let mut pager = Pager::new(count.div_ceil(per_page));
        pager.compact = true;
        let pager_rect = Rect { y: pager_y, h: pager_h, ..c };
        pager.place(if landscape { beside(pager_rect) } else { pager_rect }, t);
        let l = SheetLayout { sub, kpis, dates, label, list, note: Rect { y: c.y + sub_h, h: note_h, ..c } };
        Self { id: book.id.clone(), sheet, pager, l, reset, per_page, sessions, removed, compact }
    }

    /// What shows pressed in the book sheet.
    fn visual_state(&self) -> (bool, (usize, usize, bool, bool, bool), bool) {
        (self.sheet.is_pressed(), self.pager.visual_state(), self.reset.as_ref().is_some_and(Button::is_pressed))
    }

    fn on_gesture(&mut self, g: &Gesture) -> Option<SheetEvent> {
        if let Gesture::Swipe { dir, from, .. } = *g
            && self.sheet.rect().contains(from)
        {
            self.pager.on_swipe(dir);
            return None;
        }
        if self.pager.on_gesture(g).is_some() {
            return None;
        }
        if self.reset.as_mut().is_some_and(|b| b.on_gesture(g)) {
            return Some(SheetEvent::Reset);
        }
        self.sheet.on_gesture(g).then_some(SheetEvent::Close)
    }

    fn draw(&mut self, cx: &mut DrawCx, history: &History) {
        let t = cx.theme;
        let l10n = cx.l10n;
        self.sheet.draw(cx);
        let Some(book) = history.book(&self.id) else { return };
        let mut sub: Vec<String> = Vec::new();
        if !book.authors.is_empty() {
            sub.push(crate::gfx::isolate_bidi(&book.authors).into_owned());
        }
        if self.removed {
            sub.push(l10n.t("stats-removed-from-library").into_owned());
        }
        sub.push(if book.finished { finished(book, l10n) } else { status(book, l10n).into_owned() });
        cx.line(&sub.join(" · "), t.small.gray(INK2), self.l.sub, HAlign::Left);
        if book.totals.secs == 0 {
            let note = match book.finished_dates.last() {
                Some(&day) => l10n.fmt("stats-untimed-finished-on", &[("date", long_date(day, l10n).into())]),
                None => l10n.t("stats-untimed-finished").into_owned(),
            };
            cx.canvas.stroke_rounded_rect(self.l.note, t.radius, t.hairline as f32, LINE);
            cx.paragraph(&note, t.body.gray(INK2), self.l.note.inset(t.mm(2.8)), HAlign::Left);
            return;
        }
        let z = Sizes::new(t, self.compact);
        let pace = book
            .totals
            .words_per_min()
            .map_or_else(|| "–".to_owned(), |w| l10n.fmt("stats-pace-wpm", &[("wpm", w.into())]));
        let cells = [
            (duration(book.totals.secs, l10n), l10n.t("stats-kpi-time-read")),
            (pace, l10n.t("stats-kpi-reading-pace")),
            (grouped(book.totals.pages, l10n), l10n.t("stats-kpi-pages-read")),
            (days(book.days_read, l10n), l10n.t("stats-kpi-days-read")),
        ];
        draw_kpis(cx, self.l.kpis, &cells, &z);
        let mut dates = Vec::new();
        if let Some(first) = book.first_read {
            dates.push(l10n.fmt("stats-first-read", &[("date", long_date(first, l10n).into())]));
        }
        if let Some(&last) = book.finished_dates.last() {
            dates.push(l10n.fmt("stats-finished-date", &[("date", long_date(last, l10n).into())]));
        }
        cx.line(&dates.join(" · "), t.small.gray(INK2), self.l.dates, HAlign::Left);
        let count = self.sessions.len();
        cx.section_label(&l10n.fmt("stats-reading-sessions", &[("count", count.into())]), self.l.label);
        self.pager.set(self.pager.page, count.div_ceil(self.per_page));
        let first = (self.pager.page * self.per_page).min(count);
        let shown = history.sessions_at(&self.sessions[first..(first + self.per_page).min(count)]);
        let today = history.today();
        super::draw_sessions(cx, self.l.list, &shown, |e| short_date(e.day, today, l10n));
        self.pager.draw(cx);
        if let Some(reset) = &self.reset {
            reset.draw(cx);
        }
    }
}

#[cfg(test)]
pub(super) fn fit_samples(t: &Theme, screen: Rect, l10n: L10n) -> Vec<crate::ui::fit::Parts> {
    use super::overview::kpi_cells;
    use crate::stats::Totals;
    use crate::ui::fit::Parts;
    let mut text = crate::gfx::TextRenderer::new();
    let s = super::tests::sample(t, screen, l10n);
    let b = &s.books;
    let panel = Rect::new(screen.x + t.margin, t.top_bar, screen.w - 2 * t.margin, screen.h - t.top_bar);
    let z = Sizes::new(t, compact(t, screen));
    let rows = (0..b.per_page()).map(|k| Rect { y: b.l.list.y + k as i32 * b.row_h, h: b.row_h, ..b.l.list });
    let mut parts = vec![
        Parts::new(
            "Reading stats books",
            panel,
            [s.tabs.rect(), b.filters.rect(), b.pager.rect()].into_iter().chain(rows),
        )
        .dense(z.seg_h)
        .title(b.l.count, text.width(&l10n.count("stats-books-finished-count", 999), t.small).ceil() as i32),
    ];
    // A row keeps room for the title beside the widest right side.
    let bold = t.body.weight(Weight::SemiBold);
    let right = text
        .width(&l10n.t("stats-no-time-logged"), t.caption)
        .max(text.width(&short_duration(999 * 3600 + 59 * 60, l10n), bold))
        .ceil() as i32;
    let left = b.l.list.w - right - t.icon_small - t.mm(1.4) - t.mm(2.5);
    parts.push(Parts::new("Reading stats book row", panel, []).title(Rect { w: left, ..b.l.list }, t.mm(30.0)));
    let book = BookLine {
        id: "a".into(),
        title: "The Left Hand of Darkness".into(),
        authors: "Ursula K. Le Guin".into(),
        totals: Totals { secs: 3600, pages: 40, chars: 60_000, timed_secs: 3000 },
        sessions: 40,
        days_read: 30,
        first_read: Day::parse("2026-11-01"),
        last_read: Day::parse("2026-11-30"),
        finished_dates: vec![],
        finished: false,
    };
    let sheet = BookSheet::new(t, screen, &book, (0..40).collect(), true, l10n);
    let title = sheet.sheet.title_rect(t).unwrap();
    parts.push(
        Parts::new(
            "Reading stats book sheet",
            sheet.sheet.rect(),
            [sheet.pager.rect(), sheet.reset.as_ref().unwrap().rect()],
        )
        .dense(t.mm(7.5))
        .title(title, text.width("Speaker for the Dead", t.heading).ceil() as i32)
        .body(sheet.l.kpis, z.kpis_h(t))
        .body(sheet.l.list, session_h(t) * 3),
    );
    for (cell, label) in kpi_cells(sheet.l.kpis, &z).iter().zip([
        l10n.t("stats-kpi-time-read"),
        l10n.t("stats-kpi-reading-pace"),
        l10n.t("stats-kpi-pages-read"),
        l10n.t("stats-kpi-days-read"),
    ]) {
        let needed = text.width(&label.to_uppercase(), t.section).ceil() as i32;
        parts.push(Parts::new("Reading stats book sheet total label", panel, []).title(*cell, needed));
        let value = text.width(&duration(999 * 3600 + 59 * 60, l10n), z.kpi_value).ceil() as i32;
        parts.push(Parts::new("Reading stats book sheet total", panel, []).title(*cell, value));
    }
    let untimed = BookLine { totals: Totals::default(), finished: true, ..book };
    let sheet = BookSheet::new(t, screen, &untimed, Vec::new(), false, l10n);
    let note =
        l10n.fmt("stats-untimed-finished-on", &[("date", long_date(Day::parse("2026-09-30").unwrap(), l10n).into())]);
    let needed = crate::ui::fit::text_h(&mut text, &note, t.body, sheet.l.note.w - 2 * t.mm(2.8)) + 2 * t.mm(2.8);
    parts.push(Parts::new("Reading stats untimed book sheet", sheet.sheet.rect(), []).body(sheet.l.note, needed));
    parts
}
