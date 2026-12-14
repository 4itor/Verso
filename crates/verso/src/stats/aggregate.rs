//! Reading statistics summed for the Reading Stats screen: pure functions
//! over the sessions of every `stats/YYYY.json` and the records of
//! `stats/books.json`, loaded once when the screen opens, so switching
//! tabs, periods or months reads nothing from disk.
//!
//! A session belongs to the local day it was recorded on (its `date`) and
//! shows its times in the offset it was read in (`tz_offset_mins`), so
//! travelling never moves past reading to another day or hour. Weeks run
//! Monday to Sunday; a month's weekly bars are its calendar rows, weeks
//! clipped to the month (4 to 6). A book counts as finished in each period
//! one of its finished dates falls in, once per period; a book finished on a
//! day nobody knows (before statistics, or imported) counts only in
//! All-time. Pace comes only from timed forward turns: `chars / timed_secs`.
//!
//! Every view counts minutes the same way, with [`mins`]: rounded to the
//! nearest, so 29 min 50 s is 30 min in the totals, the goal line, the bars,
//! the calendar and its shades, and meets a 30 min goal.
//!
//! The daily goal is one [`Goal`]: a measure (time or screen pages) and a
//! target, from settings (`Goal::from_settings`). Under a page goal the
//! streaks, chart bars and calendar cells count pages (`Measure::amount`);
//! with no goal (target 0) everything is time. "Read" checks stay on time
//! (`secs > 0`), so a day with time but no pages is shade 1 and shows "0 p"
//! under a page goal.
//!
//! The loaded history is fixed while the screen is open, so what a view
//! asks for on every touch is cheap: the Books lists are built once, and a
//! day's sessions are found by binary search.
use super::store::{self, Books, ReadingSession};
use super::{Day, Totals};
use crate::clock::{LocalTime, civil_from_days, days_from_civil};
use crate::store::{GoalKind, Settings};
use std::collections::{BTreeMap, HashMap};
use std::path::Path;

/// Minutes a day needs to keep a streak going when no goal is set.
pub const STREAK_MIN_MINS: u64 = 1;
/// Timed forward turns shorter than this in total give no pace: a few
/// pages can say anything.
pub const MIN_PACE_SECS: u64 = 120;

/// Whole minutes as every view shows them: rounded to the nearest. A time
/// that rounds to 0 shows as `< 1 min`.
pub fn mins(secs: u64) -> u64 {
    (secs + 30) / 60
}

/// What a day is counted in toward the daily goal: minutes, or pages.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Measure {
    #[default]
    Time,
    Pages,
}
impl From<GoalKind> for Measure {
    fn from(kind: GoalKind) -> Self {
        match kind {
            GoalKind::Time => Measure::Time,
            GoalKind::Pages => Measure::Pages,
        }
    }
}
impl Measure {
    /// A day's amount in this measure: minutes as every view shows them, or
    /// screen pages.
    pub fn amount(self, totals: &Totals) -> u64 {
        match self {
            Measure::Time => mins(totals.secs),
            Measure::Pages => totals.pages,
        }
    }

    /// The darkest shade's floor with a goal: 50 minutes, or 80 pages.
    fn shade_floor(self) -> u64 {
        match self {
            Measure::Time => 50,
            Measure::Pages => 80,
        }
    }
}

/// The daily reading goal: a target in one measure. Target 0 is no goal,
/// whatever its measure: then everything shows time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Goal {
    pub measure: Measure,
    pub target: u64,
}
impl Goal {
    /// The goal of one measure at one target: a target of 0 is no goal, in
    /// time. One derivation for settings and for the goal picker's choice.
    pub fn from_kind(measure: Measure, target: u64) -> Self {
        if target > 0 { Goal { measure, target } } else { Goal::default() }
    }

    /// The goal's chosen kind and value from `settings`; a kind whose value
    /// is 0 is no goal, in time.
    pub fn from_settings(settings: &Settings) -> Self {
        let measure = Measure::from(settings.daily_goal_kind);
        let settings_target = match measure {
            Measure::Time => settings.daily_reading_goal_mins,
            Measure::Pages => settings.daily_reading_goal_pages,
        };
        Self::from_kind(measure, u64::from(settings_target))
    }

    /// Whether `totals` reached this goal's target in its measure.
    pub fn met(self, totals: &Totals) -> bool {
        self.target > 0 && self.measure.amount(totals) >= self.target
    }
}

/// How long an Overview period runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Span {
    Week,
    Month,
    Year,
    AllTime,
}

/// A run of local days, both ends included.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Period {
    pub span: Span,
    pub first: Day,
    pub last: Day,
}
impl Period {
    pub fn contains(&self, day: Day) -> bool {
        (self.first..=self.last).contains(&day)
    }
}

/// What a period read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Summary {
    pub totals: Totals,
    /// Days with any reading.
    pub days_read: u32,
    pub books_finished: u32,
}
impl Summary {
    /// The average time on a day read, not on every day of the period.
    pub fn secs_per_reading_day(&self) -> u64 {
        self.totals.secs.checked_div(u64::from(self.days_read)).unwrap_or(0)
    }
}

impl Totals {
    /// Words per minute, taking five characters as a word; None under
    /// `MIN_PACE_SECS` of timed turns, or below one word a minute (a
    /// title page stared at), so callers fall back to another estimate.
    pub fn words_per_min(&self) -> Option<u32> {
        let wpm = (self.timed_secs >= MIN_PACE_SECS).then(|| (self.chars * 12 / self.timed_secs) as u32);
        wpm.filter(|&w| w > 0)
    }
}

/// One bar of a period's chart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bar {
    pub first: Day,
    pub last: Day,
    pub totals: Totals,
}

/// A month (or any period) as a Monday-first calendar grid.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Calendar {
    /// Empty cells before the first day.
    pub lead: usize,
    /// Each day and what it read.
    pub days: Vec<(Day, Totals)>,
}
impl Calendar {
    pub fn rows(&self) -> usize {
        (self.lead + self.days.len()).div_ceil(7)
    }
}

/// How dark a calendar day is: 0 (not read) to 3. With a goal, 2 means it
/// was met, in the goal's measure; without one (target 0, whatever its
/// measure), half an hour of time. A day with time but no pages is shade 1
/// under a page goal: it was read.
pub fn shade(totals: &Totals, goal: Goal) -> u8 {
    if totals.secs == 0 {
        return 0;
    }
    let (measure, light, full) = match goal.target {
        0 => (Measure::Time, 30, 55),
        target => (goal.measure, target, (target * 8 / 5).max(goal.measure.shade_floor())),
    };
    match measure.amount(totals) {
        a if a >= full => 3,
        a if a >= light => 2,
        _ => 1,
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Streaks {
    /// Through today, or through yesterday while today isn't read yet.
    pub current: u32,
    pub longest: u32,
}

/// A session with the name of its book.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry<'a> {
    pub day: Day,
    pub session: &'a ReadingSession,
    /// Empty when no record names the book.
    pub title: &'a str,
}
impl Entry<'_> {
    /// Start and end on the clock where it was read.
    pub fn times(&self) -> (LocalTime, LocalTime) {
        let s = self.session;
        let at = |unix: u64| {
            let secs = (unix as i64 + i64::from(s.tz_offset_mins) * 60).rem_euclid(86_400);
            LocalTime { hour: (secs / 3600) as u8, minute: (secs % 3600 / 60) as u8 }
        };
        (at(s.start), at(s.end.max(s.start)))
    }
}

/// One book's reading on a single day, summed across its sessions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DayBook<'a> {
    pub book_id: &'a str,
    /// Empty when no record names the book.
    pub title: &'a str,
    pub totals: Totals,
    pub sessions: u32,
    /// Start and end of the single session when `sessions == 1`.
    pub times: Option<(LocalTime, LocalTime)>,
}

/// What one day read, its sessions newest first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DayDetail<'a> {
    pub totals: Totals,
    pub sessions: Vec<Entry<'a>>,
}
impl<'a> DayDetail<'a> {
    /// Sessions summed by book, most time first (then title, then id).
    pub fn by_book(&self) -> Vec<DayBook<'a>> {
        let mut by_id: HashMap<&'a str, DayBook<'a>> = HashMap::new();
        for entry in &self.sessions {
            let book = by_id.entry(&entry.session.book_id).or_insert_with(|| DayBook {
                book_id: &entry.session.book_id,
                title: entry.title,
                totals: Totals::default(),
                sessions: 0,
                times: Some(entry.times()),
            });
            book.totals = book.totals.plus(entry.session.totals());
            book.sessions += 1;
            if book.sessions > 1 {
                book.times = None;
            }
        }
        let mut books: Vec<_> = by_id.into_values().collect();
        books.sort_by(|a, b| b.totals.secs.cmp(&a.totals.secs).then((a.title, a.book_id).cmp(&(b.title, b.book_id))));
        books
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filter {
    /// Books read or finished, most time first.
    All,
    /// Books finished, latest finish first.
    Finished,
}

/// A book's line in the Books tab and its Book Stats sheet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BookLine {
    pub id: String,
    /// Empty when no record names the book.
    pub title: String,
    pub authors: String,
    /// Zero for a book finished without time recorded in Verso.
    pub totals: Totals,
    pub sessions: u32,
    pub days_read: u32,
    pub first_read: Option<Day>,
    pub last_read: Option<Day>,
    /// Oldest first; empty when it was finished on a day nobody knows.
    pub finished_dates: Vec<Day>,
    pub finished: bool,
}
impl BookLine {
    fn ever_finished(&self) -> bool {
        self.finished || !self.finished_dates.is_empty()
    }
}

struct Record {
    title: String,
    authors: String,
    finished: bool,
    dates: Vec<Day>,
}

/// Every recorded session and book, ready to sum.
pub struct History {
    today: Day,
    /// Oldest first.
    sessions: Vec<(Day, ReadingSession)>,
    days: BTreeMap<Day, Totals>,
    books: BTreeMap<String, Record>,
    /// The first and the last day read or finished; today without either.
    earliest: Day,
    latest: Day,
    /// Books read or finished, most time first.
    lines: Vec<BookLine>,
    /// Those finished, latest finish first, as indexes into `lines`.
    finished: Vec<usize>,
}

impl History {
    /// Reads every yearly file and `books.json`. `today` is None while the
    /// clock isn't set: the last day read or finished stands for it.
    pub fn load(root: &Path, today: Option<Day>) -> Self {
        let years = std::fs::read_dir(store::dir(root)).into_iter().flatten().flatten().filter_map(|entry| {
            let name = entry.file_name();
            let year = name.to_str()?.strip_suffix(".json")?;
            (year.len() == 4).then(|| year.parse::<i32>().ok()).flatten()
        });
        let sessions = years.flat_map(|year| store::read_year(root, year).sessions);
        Self::new(sessions.collect(), store::read_books(root), today)
    }

    pub fn new(sessions: Vec<ReadingSession>, books: Books, today: Option<Day>) -> Self {
        // A session with no whole second read (an older build split one at
        // midnight that way) reads as nothing: no day read, no untimed book.
        let sessions = sessions.into_iter().filter(|s| s.secs > 0);
        let mut sessions: Vec<_> = sessions.filter_map(|s| Some((Day::parse(&s.date)?, s))).collect();
        sessions.sort_by_key(|(day, s)| (*day, s.start));
        let mut days: BTreeMap<Day, Totals> = BTreeMap::new();
        for (day, s) in &sessions {
            let total = days.entry(*day).or_default();
            *total = total.plus(s.totals());
        }
        let books: BTreeMap<_, _> = books
            .books
            .into_iter()
            .map(|(id, r)| {
                let mut dates: Vec<Day> = r.finished_dates.iter().filter_map(|d| Day::parse(d)).collect();
                // A day twice was two finishes that day: one in the views.
                dates.sort();
                dates.dedup();
                (id, Record { title: r.title, authors: r.authors, finished: r.finished, dates })
            })
            .collect();
        let first = books.values().filter_map(|r| r.dates.first().copied());
        let last = books.values().filter_map(|r| r.dates.last().copied());
        let earliest = sessions.first().map(|(day, _)| *day).into_iter().chain(first).min();
        let latest = sessions.last().map(|(day, _)| *day).into_iter().chain(last).max();
        // An empty history with no clock shows nothing, so any day will do.
        let today = today.or(latest).unwrap_or(Day(0));
        let (earliest, latest) = (earliest.unwrap_or(today).min(today), latest.unwrap_or(today));
        let lines = book_lines(&sessions, &books);
        let mut finished: Vec<usize> = (0..lines.len()).filter(|&i| lines[i].ever_finished()).collect();
        finished.sort_by(|&a, &b| {
            let (a, b) = (&lines[a], &lines[b]);
            b.finished_dates.last().cmp(&a.finished_dates.last()).then((&a.title, &a.id).cmp(&(&b.title, &b.id)))
        });
        Self { today, sessions, days, books, earliest, latest, lines, finished }
    }

    pub fn today(&self) -> Day {
        self.today
    }

    /// What `day` read, all books together.
    pub fn totals_on(&self, day: Day) -> Totals {
        self.days.get(&day).copied().unwrap_or_default()
    }

    /// Nothing read and nothing finished.
    pub fn is_empty(&self) -> bool {
        self.sessions.is_empty() && !self.books.values().any(|r| r.finished || !r.dates.is_empty())
    }

    /// The current period of `span`.
    pub fn period(&self, span: Span) -> Period {
        self.around(span, self.today)
    }

    /// The period of `span` holding `day`.
    pub fn around(&self, span: Span, day: Day) -> Period {
        let year = |y: i32| (Day(days_from_civil(y, 1, 1)), Day(days_from_civil(y, 12, 31)));
        let (first, last) = match span {
            Span::Week => (day.monday(), Day(day.monday().0 + 6)),
            Span::Month => {
                let (y, m, _) = civil_from_days(day.0);
                let next = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
                (Day(days_from_civil(y, m, 1)), Day(days_from_civil(next.0, next.1, 1) - 1))
            }
            Span::Year => year(day.year()),
            // Through a year after today a clock once jumped to, no further:
            // one boot with the clock decades ahead must not widen the chart
            // for good.
            Span::AllTime => {
                let last = self.latest.max(self.today).year().min(self.today.year() + 1);
                (year(self.earliest.year()).0, year(last).1)
            }
        };
        Period { span, first, last }
    }

    /// The period before or after, back to the one holding the first day
    /// read or finished and never past the current one.
    pub fn step(&self, period: Period, forward: bool) -> Option<Period> {
        if period.span == Span::AllTime {
            return None;
        }
        let next = match forward {
            true => self.around(period.span, period.last.next()),
            false => self.around(period.span, Day(period.first.0 - 1)),
        };
        (next.last >= self.earliest && next.first <= self.today).then_some(next)
    }

    fn totals(&self, first: Day, last: Day) -> Totals {
        self.days.range(first..=last).fold(Totals::default(), |total, (_, t)| total.plus(*t))
    }

    pub fn summary(&self, period: Period) -> Summary {
        let mut summary = Summary::default();
        for (_, total) in self.days.range(period.first..=period.last) {
            summary.totals = summary.totals.plus(*total);
            summary.days_read += 1;
        }
        let finished = |r: &&Record| match period.span {
            Span::AllTime => r.finished || !r.dates.is_empty(),
            _ => r.dates.iter().any(|d| period.contains(*d)),
        };
        summary.books_finished = self.books.values().filter(finished).count() as u32;
        summary
    }

    /// Days for a week, calendar rows for a month, months for a year, years
    /// for All-time.
    pub fn bars(&self, period: Period) -> Vec<Bar> {
        let mut ranges = Vec::new();
        match period.span {
            Span::Week => ranges.extend((period.first.0..=period.last.0).map(|d| (Day(d), Day(d)))),
            Span::Month => {
                let mut first = period.first;
                while first <= period.last {
                    let last = Day(first.monday().0 + 6).min(period.last);
                    ranges.push((first, last));
                    first = last.next();
                }
            }
            Span::Year => {
                let y = period.first.year();
                for m in 1..=12 {
                    let month = self.around(Span::Month, Day(days_from_civil(y, m, 1)));
                    ranges.push((month.first, month.last));
                }
            }
            Span::AllTime => {
                for y in period.first.year()..=period.last.year() {
                    let year = self.around(Span::Year, Day(days_from_civil(y, 1, 1)));
                    ranges.push((year.first, year.last));
                }
            }
        }
        ranges.into_iter().map(|(first, last)| Bar { first, last, totals: self.totals(first, last) }).collect()
    }

    /// The period's days as a Monday-first grid.
    pub fn calendar(&self, period: Period) -> Calendar {
        let days = (period.first.0..=period.last.0).map(|d| (Day(d), self.totals(Day(d), Day(d)))).collect();
        Calendar { lead: (period.first.0 - period.first.monday().0) as usize, days }
    }

    pub fn day(&self, day: Day) -> DayDetail<'_> {
        let first = self.sessions.partition_point(|(d, _)| *d < day);
        let last = self.sessions.partition_point(|(d, _)| *d <= day);
        let sessions = self.entries(&self.sessions[first..last]).collect();
        DayDetail { totals: self.days.get(&day).copied().unwrap_or_default(), sessions }
    }

    /// Consecutive days with at least the goal read in its measure, or
    /// `STREAK_MIN_MINS` of time without one.
    pub fn streaks(&self, goal: Goal) -> Streaks {
        let threshold = match goal.target {
            0 => (Measure::Time, STREAK_MIN_MINS),
            _ => (goal.measure, goal.target),
        };
        let met = |total: &Totals| threshold.0.amount(total) >= threshold.1;
        let read = |day: Day| self.days.get(&day).is_some_and(met);
        let mut day = if read(self.today) { self.today } else { Day(self.today.0 - 1) };
        let mut current = 0;
        while read(day) {
            current += 1;
            day = Day(day.0 - 1);
        }
        let (mut longest, mut run, mut previous) = (0, 0, None);
        for (&day, total) in &self.days {
            if !met(total) {
                continue;
            }
            run = if previous == Some(Day(day.0 - 1)) { run + 1 } else { 1 };
            previous = Some(day);
            longest = longest.max(run);
        }
        Streaks { current, longest }
    }

    fn entry<'a>(&'a self, day: Day, session: &'a ReadingSession) -> Entry<'a> {
        Entry { day, session, title: self.books.get(&session.book_id).map_or("", |r| r.title.as_str()) }
    }

    /// `sessions`, newest first.
    fn entries<'a>(&'a self, sessions: &'a [(Day, ReadingSession)]) -> impl Iterator<Item = Entry<'a>> {
        sessions.iter().rev().map(|(day, session)| self.entry(*day, session))
    }

    /// A book's sessions, newest first. The test oracle for
    /// `session_indices` + `sessions_at`, which `BookSheet` caches instead.
    #[cfg(test)]
    pub fn sessions_of(&self, book_id: &str) -> Vec<Entry<'_>> {
        self.entries(&self.sessions).filter(|e| e.session.book_id == book_id).collect()
    }

    /// The indexes into `sessions` of a book's sessions, newest first:
    /// the order `sessions_of` gives them in.
    pub fn session_indices(&self, book_id: &str) -> Vec<usize> {
        (0..self.sessions.len()).rev().filter(|&i| self.sessions[i].1.book_id == book_id).collect()
    }

    /// The entries at `session_indices`, skipping indexes past the end.
    pub fn sessions_at(&self, indices: &[usize]) -> Vec<Entry<'_>> {
        indices.iter().filter_map(|&i| self.sessions.get(i)).map(|(day, session)| self.entry(*day, session)).collect()
    }

    /// The books `filter` lists, in its order.
    pub fn books(&self, filter: Filter) -> Vec<&BookLine> {
        match filter {
            Filter::All => self.lines.iter().collect(),
            Filter::Finished => self.finished.iter().map(|&i| &self.lines[i]).collect(),
        }
    }

    /// A book read or finished.
    pub fn book(&self, id: &str) -> Option<&BookLine> {
        self.lines.iter().find(|b| b.id == id)
    }
}

/// Every book read or finished, most time first.
fn book_lines(sessions: &[(Day, ReadingSession)], books: &BTreeMap<String, Record>) -> Vec<BookLine> {
    let mut lines: HashMap<&str, BookLine> = HashMap::new();
    let line = |id: &str| BookLine {
        id: id.to_owned(),
        title: String::new(),
        authors: String::new(),
        totals: Totals::default(),
        sessions: 0,
        days_read: 0,
        first_read: None,
        last_read: None,
        finished_dates: Vec::new(),
        finished: false,
    };
    for (day, s) in sessions {
        let book = lines.entry(&s.book_id).or_insert_with(|| line(&s.book_id));
        book.totals = book.totals.plus(s.totals());
        book.sessions += 1;
        if book.last_read != Some(*day) {
            book.days_read += 1;
        }
        book.first_read.get_or_insert(*day);
        book.last_read = Some(*day);
    }
    for (id, record) in books {
        let book = lines.entry(id).or_insert_with(|| line(id));
        book.title.clone_from(&record.title);
        book.authors.clone_from(&record.authors);
        book.finished = record.finished;
        book.finished_dates.clone_from(&record.dates);
    }
    let mut lines: Vec<_> = lines.into_values().filter(|b| b.sessions > 0 || b.ever_finished()).collect();
    lines.sort_by(|a, b| b.totals.secs.cmp(&a.totals.secs).then((&a.title, &a.id).cmp(&(&b.title, &b.id))));
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stats::store::BookRecord;

    fn day(text: &str) -> Day {
        Day::parse(text).unwrap()
    }
    /// `mins` of reading in `book` from `hour` UTC on `date`, a page a minute.
    fn session(book: &str, date: &str, hour: u64, mins: u64) -> ReadingSession {
        let start = day(date).start(0) + hour * 3600;
        ReadingSession {
            book_id: book.into(),
            date: date.into(),
            start,
            end: start + mins * 60,
            secs: mins * 60,
            pages: mins,
            chars: mins * 1200,
            timed_secs: mins * 60,
            ..Default::default()
        }
    }
    fn record(title: &str, finished: bool, dates: &[&str]) -> BookRecord {
        BookRecord {
            title: title.into(),
            finished,
            finished_dates: dates.iter().map(|d| d.to_string()).collect(),
            ..Default::default()
        }
    }
    fn history(sessions: Vec<ReadingSession>, books: &[(&str, BookRecord)], today: &str) -> History {
        let books =
            Books { books: books.iter().map(|(id, r)| (id.to_string(), r.clone())).collect(), ..Default::default() };
        History::new(sessions, books, Some(day(today)))
    }
    fn mins(bars: &[Bar]) -> Vec<u64> {
        bars.iter().map(|b| b.totals.secs / 60).collect()
    }
    fn goal(measure: Measure, target: u64) -> Goal {
        Goal { measure, target }
    }
    fn time_goal(target: u64) -> Goal {
        goal(Measure::Time, target)
    }
    fn pages_goal(target: u64) -> Goal {
        goal(Measure::Pages, target)
    }
    fn totals(secs: u64, pages: u64) -> Totals {
        Totals { secs, pages, ..Default::default() }
    }
    fn bounds(p: Period) -> (String, String) {
        (p.first.to_string(), p.last.to_string())
    }

    #[test]
    fn periods_sum_their_days_into_bars_and_step_within_the_history() {
        // Tuesday 1 December 2026; November started on a Sunday.
        let h = history(
            vec![
                session("a", "2025-06-15", 20, 45),
                session("b", "2026-11-01", 9, 20),
                session("b", "2026-11-29", 21, 60),
                session("a", "2026-11-30", 21, 30),
                session("a", "2026-12-01", 8, 10),
                session("b", "2026-12-01", 21, 10),
            ],
            &[],
            "2026-12-01",
        );
        let week = h.period(Span::Week);
        assert_eq!(bounds(week), ("2026-11-30".into(), "2026-12-06".into()));
        let summary = h.summary(week);
        assert_eq!((summary.totals.secs / 60, summary.totals.pages, summary.days_read), (50, 50, 2));
        assert_eq!(summary.secs_per_reading_day(), 25 * 60);
        assert_eq!(mins(&h.bars(week)), [30, 20, 0, 0, 0, 0, 0]);
        assert_eq!(h.step(week, true), None, "never past the current week");
        let before = h.step(week, false).unwrap();
        assert_eq!((bounds(before).0.as_str(), h.summary(before).totals.secs / 60), ("2026-11-23", 60));
        // A month's bars are its calendar rows: Monday to Sunday, clipped.
        let november = h.step(h.period(Span::Month), false).unwrap();
        assert_eq!(bounds(november), ("2026-11-01".into(), "2026-11-30".into()));
        let bars = h.bars(november);
        assert_eq!(mins(&bars), [20, 0, 0, 0, 60, 30]);
        assert_eq!((bars[0].last.to_string(), bars[5].first.to_string()), ("2026-11-01".into(), "2026-11-30".into()));
        assert_eq!(h.bars(h.period(Span::Month)).len(), 5);
        let year = h.period(Span::Year);
        assert_eq!(mins(&h.bars(year)), [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 110, 20]);
        // Back to the period of the first day read, and no further.
        let last_year = h.step(year, false).unwrap();
        assert_eq!((h.summary(last_year).totals.secs / 60, h.step(last_year, false)), (45, None));
        let june = h.around(Span::Month, day("2025-06-15"));
        assert_eq!(h.step(june, false), None);
        assert!(h.step(h.around(Span::Week, day("2025-06-15")), false).is_none());
        let all = h.period(Span::AllTime);
        assert_eq!(bounds(all), ("2025-01-01".into(), "2026-12-31".into()));
        assert_eq!((mins(&h.bars(all)), h.summary(all).days_read, h.step(all, false)), (vec![45, 130], 5, None));
        // A year a clock once jumped to stays in All-time; with the clock
        // unset, the last day read stands for today.
        let ahead = vec![session("a", "2026-11-30", 9, 10), session("a", "2027-02-01", 9, 10)];
        let h2 = History::new(ahead.clone(), Books::default(), Some(day("2026-12-01")));
        let all = h2.period(Span::AllTime);
        assert_eq!((bounds(all).1.as_str(), mins(&h2.bars(all))), ("2027-12-31", vec![10, 10]));
        // A clock decades ahead is not charted.
        let far = vec![session("a", "2026-11-30", 9, 10), session("a", "2090-02-01", 9, 10)];
        let h3 = History::new(far, Books::default(), Some(day("2026-12-01")));
        let all = h3.period(Span::AllTime);
        assert_eq!((bounds(all).1.as_str(), h3.bars(all).len()), ("2027-12-31", 2));
        let h2 = History::new(ahead, Books::default(), None);
        assert_eq!(h2.today(), day("2027-02-01"));
        assert_eq!(h2.summary(h2.period(Span::Month)).totals.secs, 600);
        // The calendar: November's 1st is a Sunday, six rows; its days.
        let calendar = h.calendar(november);
        assert_eq!((calendar.lead, calendar.days.len(), calendar.rows()), (6, 30, 6));
        assert_eq!(
            calendar.days[28],
            (day("2026-11-29"), Totals { secs: 3600, pages: 60, chars: 72_000, timed_secs: 3600 })
        );
        let today = h.day(day("2026-12-01"));
        let books: Vec<_> = today.sessions.iter().map(|e| e.session.book_id.as_str()).collect();
        assert_eq!((today.totals.secs / 60, books), (20, vec!["b", "a"]), "newest first");
        assert_eq!(h.day(day("2026-12-02")), DayDetail::default());
        // Shades: with no goal, half an hour and 55 min; with one, the goal.
        let no_goal = Goal::default();
        let shades: Vec<_> = [0, 29, 30, 55].map(|m| shade(&totals(m * 60, m), no_goal)).into();
        assert_eq!(shades, [0, 1, 2, 3]);
        let shades: Vec<_> = [10, 45, 71, 72].map(|m| shade(&totals(m * 60, m), time_goal(45))).into();
        assert_eq!(shades, [1, 2, 2, 3]);
        assert_eq!(shade(&totals(30, 0), no_goal), 1, "under a minute still shows");
        assert_eq!(shade(&totals(44 * 60 + 30, 45), time_goal(45)), 2, "minutes round as every view shows them");
        // A page goal shades by pages: under, at, 8/5 of it, and a read day
        // with no pages still shows.
        let page_goal = pages_goal(50);
        let shades: Vec<_> = [49, 50, 79, 80].map(|p| shade(&totals(200 * 60, p), page_goal)).into();
        assert_eq!(shades, [1, 2, 2, 3]);
        assert_eq!(
            [79, 80].map(|p| shade(&totals(200 * 60, p), pages_goal(20))),
            [2, 3],
            "with a goal of 20 the floor of 80 overrules 8/5 (32)"
        );
        assert_eq!(shade(&totals(200 * 60, 0), page_goal), 1, "a page stared at for minutes was read");
        assert_eq!(shade(&totals(0, 50), page_goal), 0, "no time, no shade");
        assert_eq!(shade(&totals(30 * 60, 0), pages_goal(0)), 2, "a page kind worth 0 is no goal: time");
    }

    #[test]
    fn pace_is_timed_characters_in_words_per_minute() {
        let pace = |chars, timed_secs| Totals { secs: 9_999, chars, timed_secs, ..Default::default() }.words_per_min();
        assert_eq!(pace(6_000, 300), Some(240));
        assert_eq!(pace(6_000, 0), None, "no timed turns: no pace");
        assert_eq!(pace(1_000, 60), None, "too little timed to tell");
        assert_eq!(pace(10, 180), None, "a title page stared at: no pace rather than 0");
        let h = history(vec![session("a", "2026-11-30", 9, 10)], &[], "2026-12-01");
        assert_eq!(h.summary(h.period(Span::Week)).totals.words_per_min(), Some(240));
    }

    #[test]
    fn the_current_streak_waits_for_today_and_follows_the_goal() {
        let mut sessions =
            ["2026-11-27", "2026-11-28", "2026-11-29", "2026-11-30"].map(|d| session("a", d, 9, 20)).to_vec();
        // Under half a minute: no minute read.
        sessions[1].secs = 29;
        let h = history(sessions.clone(), &[], "2026-12-01");
        // Not read yet today: the streak through yesterday still stands.
        assert_eq!(h.streaks(Goal::default()), Streaks { current: 2, longest: 2 });
        assert_eq!(h.streaks(time_goal(15)), Streaks { current: 2, longest: 2 });
        assert_eq!(h.streaks(time_goal(30)), Streaks::default(), "20 min doesn't meet a 30 min goal");
        sessions.push(session("a", "2026-12-01", 9, 30));
        let h = history(sessions.clone(), &[], "2026-12-01");
        assert_eq!(h.streaks(Goal::default()).current, 3);
        assert_eq!(h.streaks(time_goal(30)), Streaks { current: 1, longest: 1 });
        // Two books on one day add up toward the goal.
        sessions.push(session("b", "2026-11-30", 12, 10));
        assert_eq!(history(sessions, &[], "2026-12-01").streaks(time_goal(30)).current, 2);
        // A day missed before yesterday ends it.
        let h = history(vec![session("a", "2026-11-29", 9, 20)], &[], "2026-12-01");
        assert_eq!(h.streaks(Goal::default()), Streaks { current: 0, longest: 1 });
    }

    #[test]
    fn a_page_goal_streak_counts_only_days_that_met_it_in_pages() {
        // 30 minutes a day, but the pages differ: only days with 25 pages meet it.
        let page_session = |date: &str, pages: u64| {
            let mut s = session("a", date, 9, 30);
            s.pages = pages;
            s
        };
        let h = history(
            vec![page_session("2026-11-29", 30), page_session("2026-11-30", 20), page_session("2026-12-01", 25)],
            &[],
            "2026-12-01",
        );
        assert_eq!(h.streaks(pages_goal(25)), Streaks { current: 1, longest: 1 });
        assert_eq!(h.streaks(pages_goal(20)).current, 3);
        assert_eq!(h.streaks(time_goal(25)).current, 3, "the same days in minutes all meet it");
    }

    #[test]
    fn goal_from_settings_takes_the_chosen_kind_or_none() {
        let from = |kind, mins, pages| {
            Goal::from_settings(&Settings {
                daily_goal_kind: kind,
                daily_reading_goal_mins: mins,
                daily_reading_goal_pages: pages,
                ..Settings::default()
            })
        };
        assert_eq!(from(GoalKind::Time, 30, 50), time_goal(30));
        assert_eq!(from(GoalKind::Pages, 30, 50), pages_goal(50));
        assert_eq!(from(GoalKind::Time, 0, 50), Goal::default(), "a kind worth 0 is no goal, in time");
        assert_eq!(from(GoalKind::Pages, 30, 0), Goal::default());
        // "Met" is the target in the measure, minutes rounded as shown.
        assert!(pages_goal(50).met(&totals(0, 50)));
        assert!(!pages_goal(50).met(&totals(9_999, 49)));
        assert!(time_goal(30).met(&totals(29 * 60 + 30, 0)));
        assert!(!Goal::default().met(&totals(9_999, 9_999)), "no goal is never met");
    }

    #[test]
    fn the_longest_streak_runs_across_years_and_leap_days() {
        let days = ["2024-02-28", "2024-02-29", "2024-03-01", "2025-12-30", "2025-12-31", "2026-01-01", "2026-01-02"];
        let h = history(days.map(|d| session("a", d, 9, 5)).to_vec(), &[], "2026-12-01");
        assert_eq!(h.streaks(Goal::default()), Streaks { current: 0, longest: 4 });
        let h = history(days[..3].iter().map(|d| session("a", d, 9, 5)).collect(), &[], "2026-12-01");
        assert_eq!(h.streaks(Goal::default()).longest, 3, "29 February joins February to March");
    }

    #[test]
    fn finished_books_count_by_their_dates_and_list_with_or_without_time() {
        let h = history(
            vec![
                session("gone", "2026-11-20", 9, 50),
                session("reread", "2025-03-01", 9, 30),
                session("reread", "2026-11-24", 9, 20),
                session("reread", "2026-11-24", 20, 20),
                session("open", "2026-11-25", 9, 90),
                // Empty, from an older build: reads as nothing.
                session("empty", "2026-11-26", 9, 0),
            ],
            &[
                // Its file was deleted; its record keeps the name.
                ("gone", record("Dune", true, &["2026-11-20"])),
                ("reread", record("Emma", true, &["2025-03-01", "2026-11-24"])),
                ("before", record("Earthsea", true, &["2026-10-14"])),
                ("undated", record("Kim", true, &[])),
                ("open", record("Ulysses", false, &[])),
            ],
            "2026-12-01",
        );
        let finished = |span, day: &str| h.summary(h.around(span, Day::parse(day).unwrap())).books_finished;
        assert_eq!(finished(Span::Month, "2026-11-01"), 2);
        assert_eq!(finished(Span::Year, "2026-01-01"), 3);
        assert_eq!(finished(Span::Year, "2025-01-01"), 1, "the re-read's first finish");
        assert_eq!(finished(Span::Week, "2026-11-23"), 1, "two sessions, one finish");
        assert_eq!(finished(Span::AllTime, "2026-01-01"), 4, "once each, with the undated");
        let all: Vec<_> = h
            .books(Filter::All)
            .iter()
            .map(|b| (b.title.as_str(), b.totals.secs / 60, b.sessions, b.days_read))
            .collect();
        assert_eq!(
            all,
            [("Ulysses", 90, 1, 1), ("Emma", 70, 3, 2), ("Dune", 50, 1, 1), ("Earthsea", 0, 0, 0), ("Kim", 0, 0, 0)]
        );
        let list: Vec<_> = h.books(Filter::Finished).iter().map(|b| b.title.as_str()).collect();
        assert_eq!(list, ["Emma", "Dune", "Earthsea", "Kim"], "latest finish first, undated last");
        let emma = &h.books(Filter::Finished)[0];
        assert_eq!((emma.first_read, emma.last_read), (Day::parse("2025-03-01"), Day::parse("2026-11-24")));
        // A book's sessions, newest first, named by its record.
        let sessions: Vec<_> =
            h.sessions_of("reread").iter().map(|e| (e.day.to_string(), e.session.start % 86_400 / 3600)).collect();
        assert_eq!(sessions, [("2026-11-24".into(), 20), ("2026-11-24".into(), 9), ("2025-03-01".into(), 9)]);
        assert_eq!(h.sessions_of("gone")[0].title, "Dune");
        // The earliest finish opens All-time even before any reading.
        let h = history(vec![], &[("before", record("Earthsea", true, &["2024-07-03"]))], "2026-12-01");
        assert_eq!(bounds(h.period(Span::AllTime)).0, "2024-01-01");
        assert!(h.step(h.around(Span::Year, day("2024-07-03")), false).is_none());
        assert!(!h.is_empty());
    }

    #[test]
    fn session_times_show_where_they_were_read() {
        // 21:05-22:02 in Yerevan (+4) and 08:30-08:45 in New York (-5),
        // whatever the zone now.
        let mut yerevan = session("a", "2026-11-24", 0, 57);
        yerevan.start = day("2026-11-24").start(4 * 3600) + 21 * 3600 + 5 * 60;
        yerevan.end = yerevan.start + 57 * 60;
        yerevan.tz_offset_mins = 240;
        let mut new_york = session("a", "2026-11-25", 0, 15);
        new_york.start = day("2026-11-25").start(-5 * 3600) + 8 * 3600 + 30 * 60;
        new_york.end = new_york.start + 15 * 60;
        new_york.tz_offset_mins = -300;
        // Split at local midnight: ends at 00:00.
        let mut late = session("a", "2026-11-26", 0, 10);
        late.start = day("2026-11-27").start(0) - 600;
        late.end = day("2026-11-27").start(0);
        let h = history(vec![yerevan, new_york, late], &[], "2026-12-01");
        let times: Vec<_> =
            h.sessions_of("a").iter().map(|e| e.times()).map(|(s, e)| format!("{}–{}", s.h24(), e.h24())).collect();
        assert_eq!(times, ["23:50–00:00", "08:30–08:45", "21:05–22:02"]);
    }

    #[test]
    fn an_empty_history_has_zeros_and_only_the_current_periods() {
        let dir = tempfile::tempdir().unwrap();
        let h = History::load(dir.path(), Some(day("2026-12-01")));
        assert!(h.is_empty());
        for span in [Span::Week, Span::Month, Span::Year, Span::AllTime] {
            let period = h.period(span);
            assert_eq!(h.summary(period), Summary::default());
            assert!(h.bars(period).iter().all(|b| b.totals == Totals::default()));
            assert_eq!((h.step(period, false), h.step(period, true)), (None, None));
        }
        assert_eq!(h.bars(h.period(Span::AllTime)).len(), 1);
        assert_eq!(h.streaks(Goal::default()), Streaks::default());
        assert_eq!(h.summary(h.period(Span::Week)).secs_per_reading_day(), 0);
        assert!(h.books(Filter::All).is_empty());
    }

    #[test]
    fn load_reads_every_yearly_file() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let stats = store::dir(root);
        std::fs::create_dir_all(&stats).unwrap();
        for (year, date) in [(2025, "2025-03-01"), (2026, "2026-11-24")] {
            let file = store::Year { version: 1, sessions: vec![session("a", date, 9, 10)] };
            crate::store::atomic(&stats.join(format!("{year}.json")), &file).unwrap();
        }
        let books =
            Books { books: [("a".to_string(), record("Emma", true, &["2026-11-24"]))].into(), ..Default::default() };
        crate::store::atomic(&stats.join("books.json"), &books).unwrap();
        let h = History::load(root, Some(day("2026-12-01")));
        assert_eq!(mins(&h.bars(h.period(Span::AllTime))), [10, 10]);
        assert_eq!(h.books(Filter::Finished)[0].title, "Emma");
    }

    #[test]
    fn day_by_book_sums_sessions_and_keeps_single_session_times() {
        let sessions = vec![
            session("a", "2026-12-01", 8, 5),
            session("b", "2026-12-01", 9, 10),
            session("a", "2026-12-01", 12, 15),
        ];
        let h = history(
            sessions,
            &[("a", record("Golden Son", false, &[])), ("b", record("The Hobbit", false, &[]))],
            "2026-12-01",
        );
        let books = h.day(day("2026-12-01")).by_book();
        assert_eq!(books.len(), 2);
        assert_eq!(
            (books[0].title, books[0].sessions, books[0].totals.secs, books[0].totals.pages),
            ("Golden Son", 2, 1200, 20)
        );
        assert_eq!(books[0].times, None);
        assert_eq!(
            (books[1].title, books[1].sessions, books[1].totals.secs, books[1].totals.pages),
            ("The Hobbit", 1, 600, 10)
        );
        let (start, end) = books[1].times.unwrap();
        assert_eq!((start.h24(), end.h24()), ("09:00".to_string(), "09:10".to_string()));
    }
}
