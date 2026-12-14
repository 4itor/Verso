//! Reading Stats' Calendar tab: a month (stepped with ‹ ›, or by swiping
//! the grid) as a Monday-first grid of days shaded by the time read on
//! them, in three grays (`aggregate::shade`: half an hour or the daily
//! goal). Under a page goal the cells show pages and are shaded by pages
//! instead; the month subtitle stays in time. Tapping a day shows its
//! sessions, newest first: in a paged Day sheet in portrait, and in
//! landscape in a panel beside the grid, which
//! always shows a day (the one tapped, else today or the month's last day
//! read). Days after today can't be tapped.
//!
//! A cell is never taller than 6/5 of its width, so a short month's grid
//! doesn't stretch; six rows fit a 6" Kindle in both orientations.

use std::borrow::Cow;

use super::overview::{Sizes, period_label};
use super::{compact, days, duration, line_h, long_date, pages, session_h, short_duration, short_pages};
use crate::geom::{Point, Rect};
use crate::gfx::{HAlign, Icon, TextStyle, Weight};
use crate::i18n::L10n;
use crate::stats::Day;
use crate::stats::aggregate::{Goal, History, Measure, Period, shade};
use crate::ui::gesture::{Direction, Gesture};
use crate::ui::theme::{FILL, INK, INK_FILL, INK2, INK3, LINE, PAPER, Theme};
use crate::ui::widget::DrawCx;
use crate::ui::widgets::{IconButton, Pager, PagerEvent, Sheet, Toggle};

const WEEKDAY_SHORT_KEYS: [&str; 7] = [
    "weekday-short-1",
    "weekday-short-2",
    "weekday-short-3",
    "weekday-short-4",
    "weekday-short-5",
    "weekday-short-6",
    "weekday-short-7",
];
const WEEKDAY_INITIAL_KEYS: [&str; 7] = [
    "weekday-initial-1",
    "weekday-initial-2",
    "weekday-initial-3",
    "weekday-initial-4",
    "weekday-initial-5",
    "weekday-initial-6",
    "weekday-initial-7",
];

fn weekday_short(index: usize, l10n: L10n) -> Cow<'static, str> {
    l10n.t(WEEKDAY_SHORT_KEYS[index])
}

fn weekday_initial(index: usize, l10n: L10n) -> Cow<'static, str> {
    l10n.t(WEEKDAY_INITIAL_KEYS[index])
}

/// The middle shade, between `FILL` and `INK_FILL`.
const SHADE: u8 = 0xcc;

/// Where everything goes; see `Calendar::place`.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Layout {
    label: Rect,
    /// The month's totals, in portrait.
    sub: Rect,
    weekdays: Rect,
    /// The room the grid and its legend may take.
    pub(super) grid: Rect,
    /// The day beside the grid, in landscape.
    panel: Rect,
}

pub struct Calendar {
    pub month: Period,
    /// The day tapped.
    pub selected: Option<Day>,
    /// Merge sessions of the same book in a day's list.
    pub group_by_book: bool,
    pub(super) prev: IconButton,
    pub(super) next: IconButton,
    pub(super) sheet: Option<DaySheet>,
    /// The landscape panel's toggle and pages.
    pub(super) group_toggle: Toggle,
    pub(super) pager: Pager,
    /// The day a touch started on.
    down: Option<Day>,
    pub(super) l: Layout,
    screen: Rect,
    compact: bool,
    landscape: bool,
}

impl Calendar {
    pub fn new(month: Period, group_by_book: bool) -> Self {
        let mut pager = Pager::new(1);
        pager.compact = true;
        Self {
            month,
            selected: None,
            group_by_book,
            prev: IconButton::new(Icon::ChevronLeft),
            next: IconButton::new(Icon::ChevronRight),
            sheet: None,
            group_toggle: Toggle::new(group_by_book),
            pager,
            down: None,
            l: Layout::default(),
            screen: Rect::default(),
            compact: false,
            landscape: false,
        }
    }

    pub fn sync_group_by_book(&mut self, grouped: bool) {
        self.group_by_book = grouped;
        self.group_toggle.on = grouped;
        if let Some(sheet) = &mut self.sheet {
            sheet.group_toggle.on = grouped;
        }
    }

    /// Shows `month`, with `day` picked if it is in it.
    pub fn show(&mut self, month: Period, day: Option<Day>) {
        self.month = month;
        self.selected = day.filter(|&d| month.contains(d));
        self.sheet = None;
        self.pager.set(0, 1);
    }

    pub fn place(&mut self, t: &Theme, area: Rect, screen: Rect) {
        self.screen = screen;
        self.compact = compact(t, screen);
        self.landscape = screen.w > screen.h;
        let z = Sizes::new(t, self.compact);
        let (left, panel) = if self.landscape {
            let w = area.w * 54 / 100;
            let gap = t.mm(4.0);
            (Rect { w, ..area }, Rect::new(area.x + w + gap, area.y, area.w - w - gap, area.h))
        } else {
            (area, Rect::default())
        };
        let nav = Rect { h: z.nav_h, ..left };
        self.prev.place(Rect { w: z.nav_h, ..nav });
        self.next.place(Rect { x: nav.right() - z.nav_h, w: z.nav_h, ..nav });
        self.prev.size = Some(t.mm(4.4));
        self.next.size = Some(t.mm(4.4));
        let mut y = nav.bottom();
        let sub = if self.landscape {
            Rect::default()
        } else {
            let r = Rect::new(left.x, y, left.w, line_h(t.small));
            y = r.bottom() + t.mm(1.8);
            r
        };
        let weekdays = Rect::new(left.x, y, left.w, line_h(t.section));
        let grid_y = weekdays.bottom() + t.mm(1.0);
        self.l = Layout {
            label: nav.inset_xy(z.nav_h, 0),
            sub,
            weekdays,
            grid: Rect::new(left.x, grid_y, left.w, left.bottom() - grid_y),
            panel,
        };
        if self.landscape {
            let inner = self.panel_inner(t);
            let (_, _, toggle_row, _) = self.panel_parts(t);
            self.group_toggle.place(toggle_row.right(), toggle_row.center().y, t);
            self.pager.place(Rect::new(inner.x, inner.bottom() - t.mm(7.5), inner.w, t.mm(7.5)), t);
        }
        self.sheet = None;
    }

    fn gap(&self, t: &Theme) -> i32 {
        if self.landscape { t.mm(0.8).max(1) } else { t.mm(1.2) }
    }

    /// The legend's height under the grid, and the gap above it.
    fn foot_h(t: &Theme) -> (i32, i32) {
        (line_h(t.caption).max(t.mm(2.5)), t.mm(2.0))
    }

    /// The cells of a grid of `rows` weeks, row by row.
    pub(super) fn cells(&self, t: &Theme, rows: usize) -> Vec<Rect> {
        let gap = self.gap(t);
        let (foot, foot_gap) = Self::foot_h(t);
        let area = Rect { h: self.l.grid.h - foot - foot_gap, ..self.l.grid };
        let columns = area.columns(7, gap);
        let rows = rows.max(1) as i32;
        let row_h = ((area.h - (rows - 1) * gap) / rows).min(columns[0].w * 6 / 5);
        (0..rows)
            .flat_map(|row| columns.iter().map(move |c| Rect::new(c.x, area.y + row * (row_h + gap), c.w, row_h)))
            .collect()
    }

    /// The day a cell shows at `p`, past days and today only.
    fn day_at(&self, t: &Theme, p: Point, history: &History) -> Option<Day> {
        let calendar = history.calendar(self.month);
        let i = self.cells(t, calendar.rows()).iter().position(|r| r.contains(p))?;
        let (day, _) = *calendar.days.get(i.checked_sub(calendar.lead)?)?;
        (day <= history.today()).then_some(day)
    }

    /// The day the landscape panel shows: the one tapped, else today in
    /// this month, else its last day read, else its first.
    pub(super) fn shown(&self, history: &History) -> Day {
        let read =
            || history.calendar(self.month).days.iter().rev().find(|(_, totals)| totals.secs > 0).map(|&(d, _)| d);
        let today = Some(history.today()).filter(|&d| self.month.contains(d));
        self.selected.or(today).or_else(read).unwrap_or(self.month.first)
    }

    pub fn open_day(&mut self, t: &Theme, day: Day, history: &History, l10n: L10n) {
        self.selected = Some(day);
        if !self.landscape {
            let detail = history.day(day);
            let rows = day_rows(&detail, self.group_by_book);
            self.sheet =
                Some(DaySheet::new(t, self.screen, day, rows, !detail.sessions.is_empty(), self.group_by_book, l10n));
        }
    }

    fn panel_inner(&self, t: &Theme) -> Rect {
        let p = self.l.panel;
        Rect::new(p.x + t.mm(3.8), p.y, (p.w - t.mm(3.8)).max(0), p.h)
    }

    /// The panel's header (date, totals, group toggle) and the room for sessions.
    fn panel_parts(&self, t: &Theme) -> (Rect, Rect, Rect, Rect) {
        let inner = self.panel_inner(t);
        let title = Rect { h: line_h(t.heading), ..inner };
        let sum = Rect { y: title.bottom() + t.mm(0.5), h: line_h(t.small), ..inner };
        let toggle = Rect { y: sum.bottom() + t.mm(1.0), h: t.mm(7.0), ..inner };
        let list_y = toggle.bottom() + t.mm(0.8) + t.hairline;
        let list = Rect { y: list_y, h: inner.bottom() - t.mm(7.5) - list_y, ..inner };
        (title, sum, toggle, list)
    }

    fn per_page(&self, t: &Theme) -> usize {
        (self.panel_parts(t).3.h / session_h(t)).max(1) as usize
    }

    /// Keeps the arrows within the history and the panel's pager within
    /// its day.
    fn sync(&mut self, t: &Theme, history: &History) {
        self.prev.enabled = history.step(self.month, false).is_some();
        self.next.enabled = history.step(self.month, true).is_some();
        if self.landscape {
            let n = day_rows(&history.day(self.shown(history)), self.group_by_book);
            self.pager.set(self.pager.page, n.div_ceil(self.per_page(t)));
        }
    }

    fn step(&mut self, history: &History, forward: bool) {
        if let Some(month) = history.step(self.month, forward) {
            self.show(month, None);
        }
    }

    /// A page button pages the open day sheet or, as a swipe on the grid
    /// does, steps a month; true when something moved.
    pub fn on_key(&mut self, key: crate::platform::KeyAction, history: &History) -> bool {
        if let Some(sheet) = &mut self.sheet {
            return sheet.pager.on_key(key).is_some();
        }
        let month = self.month;
        self.step(history, key.step() > 0);
        self.month != month
    }

    /// What shows pressed: the month arrows, the group toggle, the
    /// landscape pager's arrows and counter, and the open day sheet.
    #[allow(clippy::type_complexity)]
    pub fn visual_state(
        &self,
    ) -> (bool, bool, bool, (usize, usize, bool, bool, bool), Option<(bool, bool, (usize, usize, bool, bool, bool))>)
    {
        (
            self.prev.is_pressed(),
            self.next.is_pressed(),
            self.group_toggle.on,
            self.pager.visual_state(),
            self.sheet.as_ref().map(|s| s.visual_state()),
        )
    }

    /// Returns `Some(grouped)` when the "Group by book" preference changed.
    pub fn on_gesture(&mut self, g: &Gesture, t: &Theme, history: &History, l10n: L10n) -> Option<bool> {
        if let Some(sheet) = &mut self.sheet {
            let day = sheet.day;
            let has_sessions = !history.day(day).sessions.is_empty();
            match sheet.on_gesture(g, has_sessions) {
                DaySheetEvent::None => return None,
                DaySheetEvent::Close => {
                    self.sheet = None;
                    return None;
                }
                DaySheetEvent::Group(grouped) => {
                    self.group_by_book = grouped;
                    self.group_toggle.on = grouped;
                    self.open_day(t, day, history, l10n);
                    return Some(grouped);
                }
            }
        }
        self.sync(t, history);
        if self.prev.on_gesture(g) {
            self.step(history, false);
        }
        if self.next.on_gesture(g) {
            self.step(history, true);
        }
        if let Gesture::Swipe { dir, from, .. } = *g {
            if self.l.grid.contains(from) && matches!(dir, Direction::Left | Direction::Right) {
                self.step(history, dir == Direction::Left);
            } else if self.landscape && self.l.panel.contains(from) {
                self.pager.on_swipe(dir);
            }
            return None;
        }
        if self.landscape
            && !history.day(self.shown(history)).sessions.is_empty()
            && let Some(grouped) = self.group_toggle.on_gesture(g)
        {
            self.group_by_book = grouped;
            self.pager.set(0, 1);
            self.sync(t, history);
            return Some(grouped);
        }
        if self.landscape && matches!(self.pager.on_gesture(g), Some(PagerEvent::Changed(_))) {
            return None;
        }
        match *g {
            Gesture::Down(p) => self.down = self.day_at(t, p, history),
            Gesture::Tap(p) => {
                let day = self.day_at(t, p, history);
                if let Some(day) = self.down.take().filter(|&d| Some(d) == day) {
                    self.pager.set(0, 1);
                    self.open_day(t, day, history, l10n);
                }
            }
            _ => self.down = None,
        }
        None
    }

    pub fn draw(&mut self, cx: &mut DrawCx, history: &History, goal: Goal) {
        let t = cx.theme;
        let l10n = cx.l10n;
        self.sync(t, history);
        self.prev.draw(cx);
        self.next.draw(cx);
        cx.line(&period_label(self.month, l10n), t.button, self.l.label, HAlign::Center);
        let summary = history.summary(self.month);
        if !self.landscape {
            let mut parts = vec![
                duration(summary.totals.secs, l10n),
                l10n.fmt("stats-chart-days-read", &[("days", days(summary.days_read, l10n).into())]),
            ];
            if summary.books_finished > 0 {
                parts.push(l10n.count("stats-month-finished", summary.books_finished as usize));
            }
            cx.line(&parts.join(" · "), t.small.gray(INK2), self.l.sub, HAlign::Center);
        }
        let calendar = history.calendar(self.month);
        let cells = self.cells(t, calendar.rows());
        let short = self.landscape && self.compact;
        for (i, column) in (0..7).zip(self.l.weekdays.columns(7, self.gap(t))) {
            let name = if short { weekday_initial(i, l10n) } else { weekday_short(i, l10n) };
            cx.line(&name.to_uppercase(), t.section, column, HAlign::Center);
        }
        let picked = if self.landscape { Some(self.shown(history)) } else { self.selected };
        let styles = CellStyles::new(t, self.landscape, self.compact);
        let pages_goal = goal.measure == Measure::Pages && goal.target > 0;
        for (&(day, totals), cell) in calendar.days.iter().zip(&cells[calendar.lead..]) {
            let state = CellState {
                secs: totals.secs,
                pages: totals.pages,
                pages_goal,
                shade: shade(&totals, goal),
                today: day == history.today(),
                future: day > history.today(),
            };
            draw_cell(cx, *cell, day, state, picked == Some(day), &styles);
        }
        let last = cells.last().copied().unwrap_or(self.l.grid);
        let (foot_h, foot_gap) = Self::foot_h(t);
        let foot = Rect::new(self.l.grid.x, last.bottom() + foot_gap, self.l.grid.w, foot_h);
        draw_legend(cx, foot);
        let note = if self.landscape {
            l10n.fmt(
                "stats-calendar-landscape-note",
                &[("duration", short_duration(summary.totals.secs, l10n).into()), ("days", summary.days_read.into())],
            )
        } else {
            l10n.t("stats-calendar-tap-hint").into_owned()
        };
        cx.line(&note, t.caption.gray(INK2), foot, HAlign::Right);
        if self.landscape {
            self.draw_panel(cx, history);
        }
        if let Some(sheet) = &mut self.sheet {
            sheet.draw(cx, history, self.group_by_book);
        }
    }

    fn draw_panel(&mut self, cx: &mut DrawCx, history: &History) {
        let t = cx.theme;
        let l10n = cx.l10n;
        cx.fill(Rect { w: t.hairline, ..self.l.panel }, LINE);
        let day = self.shown(history);
        let (title, sum, toggle_row, list) = self.panel_parts(t);
        cx.line(&day_title(day, l10n), t.heading, title, HAlign::Left);
        let detail = history.day(day);
        if detail.sessions.is_empty() {
            cx.line(&l10n.t("stats-no-sessions"), t.small.gray(INK2), sum, HAlign::Left);
        } else {
            cx.line(&day_summary(&detail, l10n), t.small.gray(INK2), sum, HAlign::Left);
            draw_group_row(cx, toggle_row, &self.group_toggle);
        }
        cx.fill(Rect { y: list.y - t.hairline, h: t.hairline, ..list }, LINE);
        draw_day(cx, list, &detail, self.group_by_book, self.pager.page, self.per_page(t));
        self.pager.draw(cx);
    }
}

fn day_rows(detail: &crate::stats::aggregate::DayDetail, group_by_book: bool) -> usize {
    if group_by_book { detail.by_book().len() } else { detail.sessions.len() }
}

fn draw_group_row(cx: &mut DrawCx, row: Rect, toggle: &Toggle) {
    let t = cx.theme;
    let label_w = (row.w - Toggle::size(t).0 - t.mm(2.0)).max(0);
    cx.line(&cx.l10n.t("stats-group-by-book"), t.small, Rect { w: label_w, ..row }, HAlign::Left);
    toggle.draw(cx);
}

/// `Sun, 29 Nov 2026`.
fn day_title(day: Day, l10n: L10n) -> String {
    let weekday = weekday_short((day.0 - day.monday().0) as usize, l10n);
    l10n.fmt("stats-day-title", &[("weekday", weekday.into()), ("date", long_date(day, l10n).into())])
}

/// `2 h 38 min · 105 pages · 5 sessions`.
fn day_summary(detail: &crate::stats::aggregate::DayDetail, l10n: L10n) -> String {
    let sessions = l10n.count("stats-sessions-count", detail.sessions.len());
    l10n.fmt(
        "stats-day-summary",
        &[
            ("duration", duration(detail.totals.secs, l10n).into()),
            ("pages", pages(detail.totals.pages, l10n).into()),
            ("sessions", sessions.into()),
        ],
    )
}

/// A page of a day's sessions (or grouped books), or that there were none.
fn draw_day(
    cx: &mut DrawCx,
    list: Rect,
    detail: &crate::stats::aggregate::DayDetail,
    group_by_book: bool,
    page: usize,
    per_page: usize,
) {
    let t = cx.theme;
    let l10n = cx.l10n;
    if detail.sessions.is_empty() {
        let note = l10n.t("stats-day-empty");
        cx.paragraph(&note, t.body.gray(INK2), list.inset_xy(t.mm(2.0), 0), HAlign::Center);
        return;
    }
    let untitled = l10n.t("stats-untitled");
    if group_by_book {
        let books = detail.by_book();
        let first = (page * per_page).min(books.len());
        let shown = &books[first..(first + per_page).min(books.len())];
        let row_h = session_h(t);
        for (i, book) in shown.iter().enumerate() {
            let row = Rect::new(list.x, list.y + i as i32 * row_h, list.w, row_h);
            let title = if book.title.is_empty() { &untitled } else { book.title };
            let sub = match book.times {
                Some((start, end)) => format!("{} – {}", start.h24(), end.h24()),
                None => l10n.count("stats-sessions-count", book.sessions as usize),
            };
            super::draw_session_row(cx, row, i > 0, title, &sub, book.totals.secs, book.totals.pages);
        }
        return;
    }
    let first = (page * per_page).min(detail.sessions.len());
    let shown = &detail.sessions[first..(first + per_page).min(detail.sessions.len())];
    super::draw_sessions(cx, list, shown, |e| if e.title.is_empty() { untitled.to_string() } else { e.title.into() });
}

struct CellStyles {
    day: TextStyle,
    mins: TextStyle,
    radius: f32,
}
impl CellStyles {
    fn new(t: &Theme, landscape: bool, compact: bool) -> Self {
        let (day, mins) = match (landscape, compact) {
            (true, true) => (6.5, 5.4),
            (false, true) => (7.2, 5.8),
            _ => (7.5, 6.2),
        };
        Self {
            day: t.small.size(t.pt(day)).weight(Weight::SemiBold),
            mins: t.caption.size(t.pt(mins)),
            radius: t.mm(1.0) as f32,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct CellState {
    pub(super) secs: u64,
    pub(super) pages: u64,
    pub(super) pages_goal: bool,
    pub(super) shade: u8,
    pub(super) today: bool,
    pub(super) future: bool,
}

/// One day: shaded by `shade`, its number over its time read (`35m`,
/// `1h05`), a dot on today, a heavy outline when picked.
fn draw_cell(cx: &mut DrawCx, r: Rect, day: Day, s: CellState, picked: bool, z: &CellStyles) {
    let t = cx.theme;
    let (fill, border, fg) = match s.shade {
        0 => (PAPER, LINE, INK),
        1 => (FILL, LINE, INK),
        2 => (SHADE, INK3, INK),
        _ => (INK_FILL, INK_FILL, PAPER),
    };
    cx.canvas.fill_rounded_rect(r, z.radius, fill);
    cx.canvas.stroke_rounded_rect(r, z.radius, t.hairline as f32, border);
    if picked {
        let width = (t.border as f32 * 1.9).round();
        cx.canvas.stroke_rounded_rect(r, z.radius, width, INK);
        if s.shade == 3 {
            cx.canvas.stroke_rounded_rect(r.inset(width as i32), z.radius, t.border as f32, PAPER);
        }
    }
    let number = crate::clock::civil_from_days(day.0).2.to_string();
    let style = match (s.shade, picked, s.future) {
        (0, _, true) => z.day.weight(Weight::Regular).gray(INK3),
        (0, false, _) => z.day.weight(Weight::Regular).gray(INK2),
        _ => z.day.gray(fg),
    };
    let (day_h, mins_h, gap) = (line_h(z.day), line_h(z.mins), t.mm(0.45));
    let shows_value = s.secs > 0;
    let block = if shows_value { day_h + gap + mins_h } else { day_h };
    let y = r.y + (r.h - block) / 2;
    cx.line(&number, style, Rect::new(r.x, y, r.w, day_h), HAlign::Center);
    if shows_value {
        let value = cell_value(&s, cx.l10n);
        cx.line(&value, z.mins.gray(fg), Rect::new(r.x, y + day_h + gap, r.w, mins_h), HAlign::Center);
    }
    if s.today {
        let d = t.mm(1.1).max(2);
        let inset = t.mm(0.65);
        let dot = Rect::new(r.right() - inset - d, r.y + inset, d, d);
        cx.canvas.fill_rounded_rect(dot, d as f32 / 2.0, fg);
    }
}

/// A read day's value: short pages under a page goal (`25p`, `0p`), else
/// its time.
pub(super) fn cell_value(s: &CellState, l10n: L10n) -> String {
    if s.pages_goal {
        l10n.fmt("stats-compact-pages", &[("pages", short_pages(s.pages, l10n).into())])
    } else {
        cell_time(s.secs, l10n)
    }
}

/// `35m`, `1h05`, `2h`, `<1m`.
fn cell_time(secs: u64, l10n: L10n) -> String {
    let mins = crate::stats::aggregate::mins(secs);
    match (mins / 60, mins % 60) {
        (0, 0) => l10n.t("stats-under-min-short").into_owned(),
        (0, m) => l10n.fmt("stats-compact-min", &[("minutes", m.into())]),
        (h, 0) => l10n.fmt("stats-short-hours", &[("hours", h.into())]),
        (h, m) => l10n.fmt("stats-cell-hours-min", &[("hours", h.into()), ("minutes", format!("{m:02}").into())]),
    }
}

/// `Less □ □ ■ ■ More`, the four shades.
fn draw_legend(cx: &mut DrawCx, r: Rect) {
    let t = cx.theme;
    let l10n = cx.l10n;
    let style = t.caption.gray(INK2);
    let (size, gap) = (t.mm(2.5), t.mm(1.0));
    let mut x = r.x;
    let word = |cx: &mut DrawCx, x: &mut i32, text: &str| {
        let w = cx.text.width(text, style).ceil() as i32;
        cx.line(text, style, Rect { x: *x, w, ..r }, HAlign::Left);
        *x += w + gap;
    };
    word(cx, &mut x, &l10n.t("stats-legend-less"));
    for (fill, border) in [(PAPER, INK3), (FILL, INK3), (SHADE, INK3), (INK_FILL, INK_FILL)] {
        let swatch = Rect::new(x, r.center().y - size / 2, size, size);
        let radius = t.mm(0.45) as f32;
        cx.canvas.fill_rounded_rect(swatch, radius, fill);
        cx.canvas.stroke_rounded_rect(swatch, radius, t.hairline as f32, border);
        x += size + gap;
    }
    word(cx, &mut x, &l10n.t("stats-legend-more"));
}

enum DaySheetEvent {
    None,
    Close,
    Group(bool),
}

/// One day's sessions over the bottom of the screen, as tall as they need
/// up to 3/5 of it, paged past that.
pub(super) struct DaySheet {
    pub(super) day: Day,
    pub(super) sheet: Sheet,
    pub(super) group_toggle: Toggle,
    pub(super) pager: Pager,
    sum: Rect,
    toggle_row: Rect,
    pub(super) list: Rect,
    per_page: usize,
}

impl DaySheet {
    pub(super) fn new(
        t: &Theme,
        screen: Rect,
        day: Day,
        rows: usize,
        has_sessions: bool,
        group_by_book: bool,
        l10n: L10n,
    ) -> Self {
        let row = session_h(t);
        let toggle_h = t.mm(7.0);
        let sum_h = if has_sessions {
            line_h(t.small) + t.mm(1.0) + toggle_h + t.mm(0.8) + t.hairline
        } else {
            line_h(t.small) + t.mm(1.8) + t.hairline
        };
        let (header, pager_h, pad) = (t.mm(13.0), t.mm(7.5), t.mm(3.5));
        let most = screen.h * 3 / 5;
        let fixed = header + sum_h + pad;
        let fits = ((most - fixed) / row).max(1) as usize;
        let (per_page, list_h, pager) = match rows {
            0 => (1, t.mm(18.0), 0),
            n if n <= fits => (n, n as i32 * row, 0),
            _ => {
                let per_page = ((most - fixed - pager_h) / row).max(1) as usize;
                (per_page, per_page as i32 * row, pager_h)
            }
        };
        let sheet = Sheet::open(day_title(day, l10n), fixed + list_h + pager, screen, t);
        let content = sheet.content(t);
        let sum = Rect { h: line_h(t.small), ..content };
        let toggle_row = Rect { y: sum.bottom() + t.mm(1.0), h: toggle_h, ..content };
        let mut group_toggle = Toggle::new(group_by_book);
        group_toggle.place(toggle_row.right(), toggle_row.center().y, t);
        let list = Rect { y: content.y + sum_h, h: list_h, ..content };
        let mut p = Pager::new(rows.div_ceil(per_page));
        p.compact = true;
        p.place(Rect { y: list.bottom(), h: pager_h.max(1), ..content }, t);
        Self { day, sheet, group_toggle, pager: p, sum, toggle_row, list, per_page }
    }

    /// What shows pressed in the day sheet.
    fn visual_state(&self) -> (bool, bool, (usize, usize, bool, bool, bool)) {
        (self.sheet.is_pressed(), self.group_toggle.on, self.pager.visual_state())
    }

    fn on_gesture(&mut self, g: &Gesture, has_sessions: bool) -> DaySheetEvent {
        if has_sessions && let Some(grouped) = self.group_toggle.on_gesture(g) {
            return DaySheetEvent::Group(grouped);
        }
        if let Gesture::Swipe { dir, from, .. } = *g
            && self.sheet.rect().contains(from)
        {
            self.pager.on_swipe(dir);
            return DaySheetEvent::None;
        }
        if self.pager.on_gesture(g).is_some() {
            return DaySheetEvent::None;
        }
        if self.sheet.on_gesture(g) { DaySheetEvent::Close } else { DaySheetEvent::None }
    }

    fn draw(&mut self, cx: &mut DrawCx, history: &History, group_by_book: bool) {
        let t = cx.theme;
        self.sheet.draw(cx);
        let detail = history.day(self.day);
        if !detail.sessions.is_empty() {
            cx.line(&day_summary(&detail, cx.l10n), t.small.gray(INK2), self.sum, HAlign::Left);
            draw_group_row(cx, self.toggle_row, &self.group_toggle);
            cx.fill(Rect { y: self.list.y - t.hairline, h: t.hairline, ..self.list }, LINE);
        }
        draw_day(cx, self.list, &detail, group_by_book, self.pager.page, self.per_page);
        self.pager.draw(cx);
    }
}

#[cfg(test)]
pub(super) fn fit_samples(t: &Theme, screen: Rect, l10n: L10n) -> Vec<crate::ui::fit::Parts> {
    use crate::ui::fit::Parts;
    let mut text = crate::gfx::TextRenderer::new();
    let mut s = super::tests::sample(t, screen, l10n);
    // November 2026 starts on a Sunday: six rows.
    let november = s.history.around(crate::stats::aggregate::Span::Month, Day::parse("2026-11-01").unwrap());
    s.calendar.show(november, None);
    let c = &s.calendar;
    let panel = Rect::new(screen.x + t.margin, t.top_bar, screen.w - 2 * t.margin, screen.h - t.top_bar);
    let cells = c.cells(t, 6);
    let september = Period {
        span: crate::stats::aggregate::Span::Month,
        first: Day::parse("2026-09-01").unwrap(),
        last: Day::parse("2026-09-30").unwrap(),
    };
    let label_w = text.width(&period_label(september, l10n), t.button).ceil() as i32;
    let mut parts = vec![
        Parts::new(
            "Reading stats calendar",
            panel,
            [s.tabs.rect(), c.prev.rect(), c.next.rect()].into_iter().chain(cells.iter().copied()),
        )
        .dense(t.mm(7.0))
        .title(c.l.label, label_w),
    ];
    // Six rows and the legend under them.
    let (foot, gap) = Calendar::foot_h(t);
    parts.push(
        Parts::new("Reading stats calendar grid", panel, [])
            .body(c.l.grid, cells[41].bottom() + gap + foot - c.l.grid.y),
    );
    let z = CellStyles::new(t, c.landscape, c.compact);
    let cell_text = line_h(z.day) + t.mm(0.45) + line_h(z.mins);
    let widest = text.width(&cell_time(10 * 3600 + 59 * 60, l10n), z.mins).max(text.width("30", z.day)).ceil() as i32;
    parts.push(Parts::new("Reading stats calendar day", panel, []).title(cells[0], widest).body(cells[0], cell_text));
    // Under a page goal the cell shows short pages instead: the widest a
    // day can carry, in the same cell.
    let pages_widest = text
        .width(&l10n.fmt("stats-compact-pages", &[("pages", super::short_pages(9_999, l10n).into())]), z.mins)
        .max(
            text.width(&l10n.fmt("stats-compact-pages", &[("pages", super::short_pages(10_000, l10n).into())]), z.mins),
        )
        .ceil() as i32;
    parts.push(
        Parts::new("Reading stats calendar day pages", panel, [])
            .title(cells[0], pages_widest)
            .body(cells[0], cell_text),
    );
    let weekday = (0..7)
        .map(|i| {
            let name = if c.landscape && c.compact { weekday_initial(i, l10n) } else { weekday_short(i, l10n) };
            text.width(&name.to_uppercase(), t.section).ceil() as i32
        })
        .max()
        .unwrap_or(0);
    parts.push(
        Parts::new("Reading stats calendar weekday", panel, []).title(c.l.weekdays.columns(7, c.gap(t))[0], weekday),
    );
    let summary_text = l10n.fmt(
        "stats-day-summary",
        &[
            ("duration", duration(2 * 3600 + 38 * 60, l10n).into()),
            ("pages", pages(105, l10n).into()),
            ("sessions", l10n.count("stats-sessions-count", 5).into()),
        ],
    );
    let heading_text = day_title(Day::parse("2026-09-30").unwrap(), l10n);
    let group_text = l10n.t("stats-group-by-book");
    if c.landscape {
        let (title, sum, toggle_row, list) = c.panel_parts(t);
        let summary = text.width(&summary_text, t.small).ceil() as i32;
        let heading = text.width(&heading_text, t.heading).ceil() as i32;
        let group_label = text.width(&group_text, t.small).ceil() as i32;
        let label_rect = Rect { w: (toggle_row.w - Toggle::size(t).0 - t.mm(2.0)).max(0), ..toggle_row };
        parts.push(
            Parts::new("Reading stats day panel", panel, [c.pager.rect()])
                .dense(t.mm(7.5))
                .title(sum, summary)
                .body(list, session_h(t) * 3),
        );
        parts.push(Parts::new("Reading stats day panel title", panel, []).title(title, heading));
        parts.push(Parts::new("Reading stats day panel group", panel, []).title(label_rect, group_label));
    } else {
        let sheet = DaySheet::new(t, screen, Day::parse("2026-11-29").unwrap(), 40, true, false, l10n);
        let heading = text.width(&heading_text, t.heading).ceil() as i32;
        let title = sheet.sheet.title_rect(t).unwrap();
        let summary = text.width(&summary_text, t.small).ceil() as i32;
        let group_label = text.width(&group_text, t.small).ceil() as i32;
        let label_rect = Rect { w: (sheet.toggle_row.w - Toggle::size(t).0 - t.mm(2.0)).max(0), ..sheet.toggle_row };
        parts.push(
            Parts::new("Reading stats day sheet", sheet.sheet.rect(), [sheet.pager.rect()])
                .dense(t.mm(7.5))
                .title(title, heading)
                .body(sheet.list, session_h(t) * 3),
        );
        parts.push(Parts::new("Reading stats day sheet totals", sheet.sheet.rect(), []).title(sheet.sum, summary));
        parts.push(Parts::new("Reading stats day sheet group", sheet.sheet.rect(), []).title(label_rect, group_label));
    }
    parts
}
