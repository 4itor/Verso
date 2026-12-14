use super::overview::period_label;
use super::*;
use crate::geom::Point;
use crate::gfx::{Canvas, IconRenderer, TextRenderer};
use crate::platform::{RefreshMode, Update};
use crate::stats::aggregate::{Filter, Span};
use crate::stats::store::{self as files, ReadingSession, Year};
use crate::ui::damage::{FrameDiff, plan};
use crate::ui::theme::PAPER;

const PORTRAIT: Rect = Rect::new(0, 0, 1272, 1696);

/// A waker for screens whose reads the test takes in itself.
fn no_wake() -> Waker {
    Waker::new(|| {})
}

fn day(text: &str) -> Day {
    Day::parse(text).unwrap()
}

/// A Reading Stats screen over sessions of `(date, minutes)` on Tuesday
/// 1 December 2026, and its data folder.
fn screen_with(sessions: &[(&str, u64)], t: &Theme, screen: Rect) -> (tempfile::TempDir, StatsScreen) {
    let sessions: Vec<_> = sessions.iter().map(|&(date, mins)| ("a", date, mins)).collect();
    screen_of(&sessions, &[], t, screen)
}

/// The same over sessions of `(book, date, minutes)` and `books.json`
/// records of `(book, title, finished dates)`; books whose title starts
/// with "Gone" have no reading state, as if deleted in Verso.
fn screen_of(
    sessions: &[(&str, &str, u64)],
    records: &[(&str, &str, &[&str])],
    t: &Theme,
    screen: Rect,
) -> (tempfile::TempDir, StatsScreen) {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::at(dir.path().to_path_buf());
    write_files(&store, sessions, records);
    let s = StatsScreen::load(t, screen, store, no_wake(), Some(day("2026-12-01")));
    (dir, s)
}

/// The statistics files and reading states `screen_of` reads.
fn write_files(store: &Store, sessions: &[(&str, &str, u64)], records: &[(&str, &str, &[&str])]) {
    let dir = store.root();
    let mut books = files::Books::default();
    for &(id, title, dates) in records {
        let finished_dates = dates.iter().map(|d| d.to_string()).collect();
        let record = files::BookRecord {
            title: title.into(),
            finished: !dates.is_empty(),
            finished_dates,
            ..Default::default()
        };
        books.books.insert(id.into(), record);
        if !title.starts_with("Gone") {
            store.save_book(id, &Default::default()).unwrap();
        }
    }
    std::fs::create_dir_all(files::dir(&dir)).unwrap();
    crate::store::atomic(&files::dir(&dir).join("books.json"), &books).unwrap();
    let mut years: std::collections::BTreeMap<i32, Year> = Default::default();
    for (i, &(book, date, mins)) in sessions.iter().enumerate() {
        let start = day(date).start(0) + 9 * 3600 + i as u64 * 60;
        let session = ReadingSession {
            id: i as u64,
            book_id: book.into(),
            date: date.into(),
            start,
            end: start + mins * 60,
            secs: mins * 60,
            pages: mins,
            ..Default::default()
        };
        years.entry(day(date).year()).or_default().sessions.push(session);
    }
    for (year, file) in years {
        crate::store::atomic(&files::dir(&dir).join(format!("{year}.json")), &file).unwrap();
    }
}

/// An empty screen laid out for `screen`, for fit checks: nothing is ever
/// read or written in its folder.
pub(super) fn sample(t: &Theme, screen: Rect, l10n: L10n) -> StatsScreen {
    let store = Store::at(std::env::temp_dir().join("verso-stats-fit-never-written"));
    StatsScreen::load_l10n(t, screen, store, no_wake(), Some(day("2026-12-01")), l10n)
}

fn tap(s: &mut StatsScreen, at: impl FnOnce(&StatsScreen) -> Point, t: &Theme, screen: Rect) -> Action {
    let p = at(s);
    gesture(s, Gesture::Down(p), t, screen);
    gesture(s, Gesture::Tap(p), t, screen)
}

fn gesture(s: &mut StatsScreen, g: Gesture, t: &Theme, screen: Rect) -> Action {
    with_cx(t, screen, |cx| s.on_gesture(g, cx))
}

fn key(s: &mut StatsScreen, key: crate::platform::KeyAction, t: &Theme, screen: Rect) {
    with_cx(t, screen, |cx| s.on_key(key, cx));
}

fn with_cx(t: &Theme, screen: Rect, f: impl FnOnce(&mut EventCx) -> Action) -> Action {
    let mut cx = EventCx {
        theme: t,
        screen,
        now: std::time::Instant::now(),
        toast: &mut None,
        forced: &mut Vec::new(),
        needs_redraw: &mut false,
        swipe: &mut None,
        battery: None,
        dark: false,
        l10n: L10n::default(),
    };
    f(&mut cx)
}

fn swipe_left(s: &mut StatsScreen, from: Point, t: &Theme, screen: Rect) {
    let to = Point::new(from.x - 300, from.y);
    gesture(s, Gesture::Down(from), t, screen);
    gesture(s, Gesture::Swipe { dir: crate::ui::gesture::Direction::Left, from, to }, t, screen);
}

/// The Calendar's cell for `date`, in the month it shows.
fn cell(s: &StatsScreen, date: &str, t: &Theme) -> Point {
    let calendar = s.history.calendar(s.calendar.month);
    let i = calendar.days.iter().position(|&(d, _)| d == day(date)).unwrap();
    s.calendar.cells(t, calendar.rows())[calendar.lead + i].center()
}

/// The `i`th of `n` segments of a segmented control at `r`.
fn segment(r: Rect, n: usize, i: usize) -> Point {
    r.columns(n, 0)[i].center()
}

struct Frame {
    canvas: Canvas,
    text: TextRenderer,
    icons: IconRenderer,
    hints: Vec<Update>,
}
impl Frame {
    fn new(screen: Rect) -> Self {
        let canvas = Canvas::new(screen.w as u32, screen.h as u32);
        Self { canvas, text: TextRenderer::new(), icons: IconRenderer::default(), hints: Vec::new() }
    }
    fn draw(&mut self, s: &mut StatsScreen, t: &Theme) {
        self.canvas.fill(PAPER);
        self.hints.clear();
        s.draw(&mut DrawCx::english(&mut self.canvas, &mut self.text, &mut self.icons, t, &mut self.hints));
    }
    /// The pixels of `r`.
    fn pixels(&self, r: Rect) -> Vec<u8> {
        let w = self.canvas.width() as usize;
        let gray = self.canvas.gray_data();
        (r.y..r.bottom()).flat_map(|y| (r.x..r.right()).map(move |x| gray[y as usize * w + x as usize])).collect()
    }
}

#[test]
fn periods_step_back_to_the_first_day_read_and_never_past_today() {
    let t = Theme::for_dpi(300);
    let (_dir, mut s) = screen_with(&[("2025-06-15", 45), ("2026-11-29", 60), ("2026-12-01", 20)], &t, PORTRAIT);
    let shown = |s: &StatsScreen| period_label(s.overview.period, L10n::default());
    assert_eq!(shown(&s), "30 Nov – 6 Dec 2026", "opens on this week");
    let (prev, next) = (s.overview.prev.rect().center(), s.overview.next.rect().center());
    tap(&mut s, |_| next, &t, PORTRAIT);
    assert_eq!(shown(&s), "30 Nov – 6 Dec 2026", "never past the current week");
    tap(&mut s, |_| prev, &t, PORTRAIT);
    assert_eq!(shown(&s), "23 Nov – 29 Nov 2026");
    let spans = s.overview.spans.rect();
    tap(&mut s, |_| segment(spans, 4, 1), &t, PORTRAIT);
    assert_eq!(shown(&s), "December 2026", "a span opens on its current period");
    tap(&mut s, |_| segment(spans, 4, 2), &t, PORTRAIT);
    tap(&mut s, |_| prev, &t, PORTRAIT);
    assert_eq!(shown(&s), "2025");
    tap(&mut s, |_| prev, &t, PORTRAIT);
    assert_eq!(shown(&s), "2025", "nothing before the first year read");
    assert!(!s.overview.prev.enabled && s.overview.next.enabled);
    tap(&mut s, |_| segment(spans, 4, 3), &t, PORTRAIT);
    assert_eq!(shown(&s), "2025 – 2026");
    assert!(!s.overview.prev.enabled && !s.overview.next.enabled, "All-time doesn't step");
    let new_year =
        Period { span: crate::stats::aggregate::Span::Week, first: day("2025-12-29"), last: day("2026-01-04") };
    assert_eq!(period_label(new_year, L10n::default()), "29 Dec – 4 Jan 2026");
}

#[test]
fn a_goal_picked_inline_is_saved_and_shows_at_once() {
    let t = Theme::for_dpi(300);
    let days = ["2026-11-27", "2026-11-28", "2026-11-29", "2026-11-30", "2026-12-01"];
    let (dir, mut s) = screen_with(&days.map(|d| (d, 20)), &t, PORTRAIT);
    let mut frame = Frame::new(PORTRAIT);
    frame.draw(&mut s, &t);
    let (streak, chart) = (s.overview.l.streak, s.overview.l.chart);
    let before = (frame.pixels(streak), frame.pixels(chart));
    tap(&mut s, |s| s.overview.l.pill.center(), &t, PORTRAIT);
    assert!(s.overview.picker);
    frame.draw(&mut s, &t);
    assert_eq!(frame.pixels(chart), before.1, "opening the picker moves nothing below it");
    let more = |s: &StatsScreen| s.overview.goals.parts().2.center();
    tap(&mut s, more, &t, PORTRAIT);
    tap(&mut s, more, &t, PORTRAIT);
    assert_eq!((s.overview.goal().target, s.overview.goals.value.as_str()), (30, "30 min"));
    let saved = Store::at(dir.path().to_path_buf()).settings().daily_reading_goal_mins;
    assert_eq!(saved, 30, "saved to settings.json");
    // 20 minutes a day no longer keeps a streak, and the week shows the goal.
    assert_eq!(s.history.streaks(s.overview.goal()).current, 0);
    frame.draw(&mut s, &t);
    assert_ne!(frame.pixels(streak), before.0);
    assert_ne!(frame.pixels(chart), before.1);
    // Holding a side repeats on screen and saves once it lifts.
    let saved = || Store::at(dir.path().to_path_buf()).settings().daily_reading_goal_mins;
    let p = more(&s);
    gesture(&mut s, Gesture::Down(p), &t, PORTRAIT);
    gesture(&mut s, Gesture::LongPress(p), &t, PORTRAIT);
    let at = s.deadline().expect("the held side repeats");
    let tick = |s: &mut StatsScreen, now| {
        with_cx(&t, PORTRAIT, |cx| {
            cx.now = now;
            s.on_tick(cx)
        })
    };
    tick(&mut s, at);
    assert_eq!((s.overview.goal().target, s.overview.goals.value.as_str(), saved()), (60, "1 h", 30));
    gesture(&mut s, Gesture::End(p), &t, PORTRAIT);
    assert_eq!((saved(), s.deadline()), (60, None));
    tap(&mut s, |s| s.overview.l.done.center(), &t, PORTRAIT);
    assert!(!s.overview.picker);
    // A new screen opens with the saved goal.
    let reopened =
        StatsScreen::load(&t, PORTRAIT, Store::at(dir.path().to_path_buf()), no_wake(), Some(day("2026-12-01")));
    assert_eq!(reopened.overview.goal().target, 60);
}

#[test]
fn the_goal_steps_by_15_minutes_from_off_to_8_hours() {
    use super::overview::{goal_label, stepped_goal};
    use crate::store::GoalKind;
    use crate::ui::widgets::Step::{Less, More};
    let steps = [(0, More), (15, Less), (60, More), (465, More), (480, More), (20, More), (20, Less), (999, Less)];
    assert_eq!(steps.map(|(goal, step)| stepped_goal(GoalKind::Time, goal, step)), [15, 0, 75, 480, 480, 30, 15, 465]);
    assert_eq!(
        [0, 45, 60, 75, 480].map(|m| goal_label(GoalKind::Time, m, L10n::default())),
        ["Off", "45 min", "1 h", "1 h 15 min", "8 h"]
    );
}

#[test]
fn the_page_goal_steps_on_its_grid_from_off_to_a_thousand() {
    use super::overview::{goal_label, stepped_goal};
    use crate::store::GoalKind;
    use crate::ui::widgets::Step::{Less, More};
    // 5 up to 50, 10 up to 200, 50 beyond; ends and off-grid values step to
    // the grid's next one that way.
    let steps = [
        (0, More),
        (5, More),
        (50, More),
        (60, More),
        (200, More),
        (250, Less),
        (1000, More),
        (1050, Less),
        (5, Less),
        (55, More),
        (55, Less),
        (7, More),
        (7, Less),
        (1, Less),
        (2, Less),
    ];
    assert_eq!(
        steps.map(|(goal, step)| stepped_goal(GoalKind::Pages, goal, step)),
        [5, 10, 60, 70, 250, 200, 1000, 950, 0, 60, 50, 10, 5, 0, 0]
    );
    assert_eq!(
        [0, 1, 50, 1000].map(|p| goal_label(GoalKind::Pages, p, L10n::default())),
        ["Off", "1 page", "50 pages", "1,000 pages"]
    );
}

#[test]
fn switching_the_goal_kind_saves_it_and_shows_that_kinds_kept_value() {
    use crate::stats::aggregate::{Goal, Measure};
    use crate::store::GoalKind;
    let t = Theme::for_dpi(300);
    let (dir, mut s) = screen_with(&[("2026-12-01", 20)], &t, PORTRAIT);
    s.store
        .update_settings(|x| {
            x.daily_reading_goal_mins = 45;
            x.daily_reading_goal_pages = 50;
        })
        .unwrap();
    s.overview.set_goal(&s.store.settings(), L10n::default());
    tap(&mut s, |s| s.overview.l.pill.center(), &t, PORTRAIT);
    let saved = || {
        let s = Store::at(dir.path().to_path_buf()).settings();
        (s.daily_goal_kind, s.daily_reading_goal_mins, s.daily_reading_goal_pages)
    };
    let pages = |s: &StatsScreen| segment(s.overview.kinds.rect(), 2, 1);
    let time = |s: &StatsScreen| segment(s.overview.kinds.rect(), 2, 0);
    let more = |s: &StatsScreen| s.overview.goals.parts().2.center();
    // To Pages: the kind is saved at once, its kept value shows, and the
    // minutes goal stands until a page is stepped.
    tap(&mut s, pages, &t, PORTRAIT);
    assert_eq!(
        (s.overview.kind(), s.overview.goals.value.as_str(), s.overview.goal(), saved()),
        (GoalKind::Pages, "50 pages", Goal { measure: Measure::Pages, target: 50 }, (GoalKind::Pages, 45, 50))
    );
    // Stepping pages saves only the page goal.
    tap(&mut s, more, &t, PORTRAIT);
    assert_eq!(
        (s.overview.goals.value.as_str(), saved()),
        ("60 pages", (GoalKind::Pages, 45, 60)),
        "a page step never writes the minutes goal"
    );
    // Back to Time: its kept 45 minutes show again, untouched.
    tap(&mut s, time, &t, PORTRAIT);
    assert_eq!(
        (s.overview.kind(), s.overview.goals.value.as_str(), s.overview.goal(), saved()),
        (GoalKind::Time, "45 min", Goal { measure: Measure::Time, target: 45 }, (GoalKind::Time, 45, 60))
    );
    // Holding + on minutes saves minutes only, on lift.
    let p = more(&s);
    gesture(&mut s, Gesture::Down(p), &t, PORTRAIT);
    gesture(&mut s, Gesture::LongPress(p), &t, PORTRAIT);
    let at = s.deadline().expect("the held side repeats");
    with_cx(&t, PORTRAIT, |cx| {
        cx.now = at;
        s.on_tick(cx)
    });
    assert_eq!((s.overview.goals.value.as_str(), saved()), ("1 h 15 min", (GoalKind::Time, 45, 60)));
    gesture(&mut s, Gesture::End(p), &t, PORTRAIT);
    assert_eq!(saved(), (GoalKind::Time, 75, 60), "a minute step never writes the page goal");
}

#[test]
fn turning_the_display_keeps_what_each_tab_shows() {
    let t = Theme::for_dpi(300);
    let (dir, mut s) = screen_with(&[("2025-06-15", 45), ("2026-12-01", 20)], &t, PORTRAIT);
    tap(&mut s, |s| segment(s.overview.spans.rect(), 4, 2), &t, PORTRAIT);
    tap(&mut s, |s| s.overview.prev.rect().center(), &t, PORTRAIT);
    tap(&mut s, |s| s.overview.l.pill.center(), &t, PORTRAIT);
    tap(&mut s, |s| segment(s.tabs.rect(), 3, 1), &t, PORTRAIT);
    let june = s.history.around(Span::Month, day("2025-06-01"));
    s.calendar.show(june, Some(day("2025-06-15")));
    s.books.open_book(&t, "a", &s.history, L10n::default());
    let mut state = RelayoutState::default();
    s.relayout_state(&mut state);
    let resume = state.in_stats.clone().unwrap();
    assert_eq!(
        (resume.tab, period_label(resume.period, L10n::default()), resume.goal_picker),
        (Tab::Calendar, "2025".into(), true)
    );
    assert_eq!((resume.month, resume.day, resume.book.as_deref()), (june, Some(day("2025-06-15")), Some("a")));
    assert!(s.can_auto_turn());
    let landscape = Rect::new(0, 0, 1696, 1272);
    let mut turned = StatsScreen::resume(&t, landscape, Store::at(dir.path().to_path_buf()), no_wake(), &resume);
    assert!(turned.opening() && turned.busy(), "the tabs show over an empty body until the files are read");
    assert!(turned.poll(&t, landscape, true));
    let mut again = RelayoutState::default();
    turned.relayout_state(&mut again);
    assert_eq!(again, state);
    assert_eq!(turned.tabs.selected, 1);
    assert_eq!(turned.overview.spans.selected, 2);
    assert!(turned.books.sheet.is_some(), "the Book Stats sheet opens again");
}

#[test]
fn tab_and_period_taps_refresh_only_what_changed_with_ui() {
    let t = Theme::for_dpi(300);
    let (_dir, mut s) = screen_with(&[("2026-11-03", 50), ("2026-11-30", 30), ("2026-12-01", 20)], &t, PORTRAIT);
    let mut frame = Frame::new(PORTRAIT);
    frame.draw(&mut s, &t);
    let mut diff = FrameDiff::new(&frame.canvas);
    diff.commit_full(&frame.canvas);
    let mut after_tap = |s: &mut StatsScreen, at: &dyn Fn(&StatsScreen) -> Point| {
        tap(s, at, &t, PORTRAIT);
        frame.draw(s, &t);
        let tiles = diff.changed(&frame.canvas);
        diff.commit(&frame.canvas, &tiles);
        plan(&tiles, PORTRAIT, &frame.hints, RefreshMode::Ui, &[])
    };
    let bar = s.top_bar.rect();
    let tabs = s.tabs.rect();
    // Year: the selector, the label, the totals and the chart; not the bars above.
    let updates = after_tap(&mut s, &|s| segment(s.overview.spans.rect(), 4, 2));
    assert!(!updates.is_empty());
    for u in &updates {
        assert_eq!(u.mode, RefreshMode::Ui, "{u:?}");
        assert!(u.rect.intersect(&bar).is_none() && u.rect.intersect(&tabs).is_none(), "{u:?}");
    }
    // The previous year: the same, minus the selector.
    let spans = s.overview.spans.rect();
    let updates = after_tap(&mut s, &|s| s.overview.prev.rect().center());
    assert!(updates.iter().all(|u| u.mode == RefreshMode::Ui && u.rect.intersect(&spans).is_none()), "{updates:?}");
    // A tab: below the top bar only.
    let updates = after_tap(&mut s, &|_| segment(tabs, 3, 1));
    assert!(updates.iter().any(|u| u.rect.intersect(&tabs).is_some()));
    assert!(updates.iter().all(|u| u.mode == RefreshMode::Ui && u.rect.intersect(&bar).is_none()), "{updates:?}");
    // A day's sheet, and back: under the tabs only.
    for _ in 0..2 {
        let updates = after_tap(&mut s, &|s| cell(s, "2026-12-01", &t));
        assert!(!updates.is_empty());
        for u in &updates {
            assert!(u.mode == RefreshMode::Ui && u.rect.y >= tabs.bottom(), "{u:?}");
        }
    }
}

#[test]
fn calendar_days_open_their_sessions_and_days_to_come_stay_shut() {
    let t = Theme::for_dpi(300);
    let read = [("2026-11-26", 30), ("2026-11-26", 20), ("2026-11-30", 15)];
    let (_dir, mut s) = screen_with(&read, &t, PORTRAIT);
    tap(&mut s, |s| segment(s.tabs.rect(), 3, 1), &t, PORTRAIT);
    assert_eq!(period_label(s.calendar.month, L10n::default()), "December 2026");
    tap(&mut s, |s| s.calendar.prev.rect().center(), &t, PORTRAIT);
    assert_eq!(s.history.calendar(s.calendar.month).rows(), 6, "November 2026 starts on a Sunday");
    // A day read opens its sheet: both sessions on one page.
    tap(&mut s, |s| cell(s, "2026-11-26", &t), &t, PORTRAIT);
    let sheet = s.calendar.sheet.as_ref().expect("the day's sheet");
    assert_eq!((sheet.day, sheet.pager.pages), (day("2026-11-26"), 1));
    assert_eq!(s.history.day(sheet.day).sessions.len(), 2);
    // The sheet takes every touch: a tap on the tabs only closes it.
    tap(&mut s, |s| segment(s.tabs.rect(), 3, 2), &t, PORTRAIT);
    assert!(s.calendar.sheet.is_none());
    assert_eq!(s.tab, Tab::Calendar);
    // A day without reading opens empty; days to come don't open.
    tap(&mut s, |s| cell(s, "2026-11-27", &t), &t, PORTRAIT);
    assert_eq!(s.calendar.sheet.as_ref().map(|d| d.day), Some(day("2026-11-27")));
    s.calendar.sheet = None;
    let from = cell(&s, "2026-11-27", &t);
    swipe_left(&mut s, from, &t, PORTRAIT);
    assert_eq!(period_label(s.calendar.month, L10n::default()), "December 2026", "a swipe on the grid steps the month");
    // So do page buttons, but under a day's sheet they only page it.
    key(&mut s, crate::platform::KeyAction::PagePrev, &t, PORTRAIT);
    assert_eq!(period_label(s.calendar.month, L10n::default()), "November 2026");
    tap(&mut s, |s| cell(s, "2026-11-27", &t), &t, PORTRAIT);
    key(&mut s, crate::platform::KeyAction::PageNext, &t, PORTRAIT);
    assert_eq!(period_label(s.calendar.month, L10n::default()), "November 2026");
    assert!(s.calendar.sheet.is_some());
    s.calendar.sheet = None;
    key(&mut s, crate::platform::KeyAction::PageNext, &t, PORTRAIT);
    assert_eq!(period_label(s.calendar.month, L10n::default()), "December 2026");
    tap(&mut s, |s| cell(s, "2026-12-05", &t), &t, PORTRAIT);
    assert!(s.calendar.sheet.is_none() && s.calendar.selected.is_none());
    // Held sideways the day shows beside the grid: today, a month's last
    // day read, then the day tapped, without a sheet.
    let landscape = Rect::new(0, 0, 1696, 1272);
    let (_dir, mut s) = screen_with(&read, &t, landscape);
    tap(&mut s, |s| segment(s.tabs.rect(), 3, 1), &t, landscape);
    assert_eq!(s.calendar.shown(&s.history), day("2026-12-01"));
    tap(&mut s, |s| s.calendar.prev.rect().center(), &t, landscape);
    assert_eq!(s.calendar.shown(&s.history), day("2026-11-30"));
    tap(&mut s, |s| cell(s, "2026-11-26", &t), &t, landscape);
    assert_eq!((s.calendar.shown(&s.history), s.calendar.sheet.is_none()), (day("2026-11-26"), true));
}

#[test]
fn books_tag_those_deleted_in_verso_and_say_when_no_time_was_recorded() {
    let t = Theme::for_dpi(300);
    let records: [(&str, &str, &[&str]); 3] =
        [("a", "Emma", &[]), ("gone", "Gone to Sea", &["2026-11-20"]), ("kim", "Kim", &["2026-10-14"])];
    let (_dir, mut s) = screen_of(&[("a", "2026-11-24", 90), ("gone", "2026-11-20", 60)], &records, &t, PORTRAIT);
    tap(&mut s, |s| segment(s.tabs.rect(), 3, 2), &t, PORTRAIT);
    let today = s.history.today();
    let all = s.history.books(Filter::All);
    let sides: Vec<_> = all.iter().map(|b| super::books::right_side(b, Filter::All, today, L10n::default())).collect();
    let pair = |a: &str, b: &str| (a.to_owned(), b.to_owned());
    assert_eq!(sides, [pair("1h 30m", "Reading"), pair("1h", "Finished"), pair("Finished", "No time logged")]);
    let again = crate::stats::aggregate::BookLine { finished: false, ..all[1].clone() };
    assert_eq!(
        super::books::right_side(&again, Filter::All, today, L10n::default()).1,
        "Reading again",
        "a re-read left unfinished"
    );
    let kept: Vec<_> = ["a", "gone", "kim"].map(|id| s.books.is_kept(id)).into();
    assert_eq!(kept, [true, false, true], "a book deleted in Verso has no reading state");
    // Finished: latest finish first, by date.
    tap(&mut s, |s| segment(s.books.filters.rect(), 2, 1), &t, PORTRAIT);
    assert_eq!(s.books.filter, Filter::Finished);
    let finished = s.history.books(Filter::Finished);
    let sides: Vec<_> =
        finished.iter().map(|b| super::books::right_side(b, Filter::Finished, today, L10n::default())).collect();
    assert_eq!(sides, [pair("20 Nov", "1h"), pair("14 Oct", "No time logged")]);
    tap(&mut s, |s| Point::new(PORTRAIT.center().x, s.books.l.list.y + s.books.row_h / 2), &t, PORTRAIT);
    assert_eq!(s.books.sheet.as_ref().map(|b| b.id.as_str()), Some("gone"));
}

#[test]
fn returning_over_the_screen_reads_the_files_again() {
    let t = Theme::for_dpi(300);
    let records: [(&str, &str, &[&str]); 1] = [("a", "Emma", &[])];
    let (_dir, mut s) = screen_of(&[("a", "2026-12-01", 20)], &records, &t, PORTRAIT);
    tap(&mut s, |s| segment(s.tabs.rect(), 3, 2), &t, PORTRAIT);
    s.books.open_book(&t, "a", &s.history, L10n::default());
    assert!(s.books.is_kept("a"));
    // Over it, Settings sets a page goal and imports a day; Wi-Fi transfer deletes the book.
    s.store
        .update_settings(|x| {
            x.daily_goal_kind = crate::store::GoalKind::Pages;
            x.daily_reading_goal_mins = 30;
            x.daily_reading_goal_pages = 25;
        })
        .unwrap();
    write_files(&s.store, &[("a", "2026-11-30", 40), ("a", "2026-12-01", 20)], &records);
    s.store.remove_book("a").unwrap();
    let (woke_tx, woke) = std::sync::mpsc::channel();
    s.waker = Waker::new(move || {
        let _ = woke_tx.send(());
    });
    let mut cx_needs = false;
    let mut cx = EventCx {
        theme: &t,
        screen: PORTRAIT,
        now: std::time::Instant::now(),
        toast: &mut None,
        forced: &mut Vec::new(),
        needs_redraw: &mut cx_needs,
        swipe: &mut None,
        battery: None,
        dark: false,
        l10n: L10n::default(),
    };
    s.on_return(&mut cx);
    assert!(s.busy(), "read on a thread of its own");
    assert_eq!(s.history.book("a").unwrap().totals.secs, 1200, "the old figures stay until it arrives");
    woke.recv_timeout(std::time::Duration::from_secs(10)).expect("the thread wakes the UI when done");
    s.on_background(&mut cx);
    assert!(!s.busy());
    assert_eq!(
        (
            s.history.book("a").unwrap().totals.secs,
            s.overview.kind(),
            s.overview.goal(),
            s.overview.goals.value.as_str()
        ),
        (
            3600,
            crate::store::GoalKind::Pages,
            crate::stats::aggregate::Goal { measure: crate::stats::aggregate::Measure::Pages, target: 25 },
            "25 pages"
        ),
        "the kind changed under the screen shows on return"
    );
    assert_eq!((s.tab, s.books.sheet.as_ref().map(|b| b.id.as_str())), (Tab::Books, Some("a")), "what it showed stays");
    assert!(!s.books.is_kept("a"), "the book deleted shows as Removed");
}

#[test]
fn a_reload_under_a_held_row_drops_the_press() {
    let t = Theme::for_dpi(300);
    let records: [(&str, &str, &[&str]); 2] = [("a", "Emma", &[]), ("b", "Kim", &[])];
    let (_dir, mut s) = screen_of(&[("a", "2026-12-01", 20), ("b", "2026-11-30", 10)], &records, &t, PORTRAIT);
    tap(&mut s, |s| segment(s.tabs.rect(), 3, 2), &t, PORTRAIT);
    let second = Point::new(PORTRAIT.center().x, s.books.l.list.y + s.books.row_h * 3 / 2);
    gesture(&mut s, Gesture::Down(second), &t, PORTRAIT);
    // The second book goes while the row is held.
    write_files(&s.store, &[("a", "2026-12-01", 20)], &records[..1]);
    let today = s.today;
    s.reloaded(read(&s.store, today), today);
    assert_eq!(s.history.books(Filter::All).len(), 1);
    gesture(&mut s, Gesture::Tap(second), &t, PORTRAIT);
    assert!(s.books.sheet.is_none(), "the lift opens nothing");
}

#[test]
fn a_book_sheet_caches_its_books_session_indexes() {
    let t = Theme::for_dpi(300);
    let records: [(&str, &str, &[&str]); 2] = [("a", "Emma", &[]), ("b", "Kim", &[])];
    let sessions = [("a", "2026-11-26", 30), ("b", "2026-11-26", 20), ("a", "2026-11-30", 15)];
    let (_dir, mut s) = screen_of(&sessions, &records, &t, PORTRAIT);
    s.books.open_book(&t, "a", &s.history, L10n::default());
    let sheet = s.books.sheet.as_ref().unwrap();
    assert_eq!(s.history.sessions_at(&sheet.sessions), s.history.sessions_of("a"));
    // The files change under the open sheet; the reload that keeps it open
    // refreshes the indexes it cached.
    write_files(
        &s.store,
        &[("b", "2026-11-26", 20), ("a", "2026-11-26", 30), ("a", "2026-11-30", 15), ("a", "2026-12-01", 10)],
        &records,
    );
    let today = s.today;
    s.reloaded(read(&s.store, today), today);
    let sheet = s.books.sheet.as_ref().unwrap();
    assert_eq!(sheet.id, "a");
    assert_eq!(s.history.sessions_at(&sheet.sessions), s.history.sessions_of("a"));
}

#[test]
fn a_books_sessions_page_in_its_sheet() {
    let t = Theme::for_dpi(300);
    let days: Vec<String> = (1..=20).map(|d| format!("2026-11-{d:02}")).collect();
    let sessions: Vec<_> = days.iter().map(|d| ("a", d.as_str(), 20)).collect();
    let (_dir, mut s) = screen_of(&sessions, &[("a", "Emma", &[])], &t, PORTRAIT);
    tap(&mut s, |s| segment(s.tabs.rect(), 3, 2), &t, PORTRAIT);
    tap(&mut s, |s| Point::new(PORTRAIT.center().x, s.books.l.list.y + s.books.row_h / 2), &t, PORTRAIT);
    let pages = s.books.sheet.as_ref().unwrap().pager.pages;
    assert!(pages > 1, "twenty sessions don't fit one page");
    let mut frame = Frame::new(PORTRAIT);
    frame.draw(&mut s, &t);
    let list = s.books.sheet.as_ref().unwrap().l.list;
    let first = frame.pixels(list);
    for page in 1..pages + 1 {
        swipe_left(&mut s, list.center(), &t, PORTRAIT);
        assert_eq!(s.books.sheet.as_ref().unwrap().pager.page, page.min(pages - 1), "swipes stop on the last page");
    }
    frame.draw(&mut s, &t);
    assert_ne!(frame.pixels(list), first);
    // Without time recorded, a short sheet says so.
    let (_dir, mut s) = screen_of(&[], &[("kim", "Kim", &["2026-10-14"])], &t, PORTRAIT);
    s.books.open_book(&t, "kim", &s.history, L10n::default());
    let sheet = s.books.sheet.as_ref().unwrap();
    assert!(sheet.sheet.rect().h < PORTRAIT.h / 3 && sheet.pager.pages == 1);
    frame.draw(&mut s, &t);
}

#[test]
fn a_books_reset_asks_then_forgets_only_its_sessions_and_reads_again() {
    let t = Theme::for_dpi(300);
    let records: [(&str, &str, &[&str]); 2] = [("a", "Emma", &[]), ("b", "Persuasion", &[])];
    let sessions = [("a", "2026-12-01", 20), ("b", "2026-12-01", 30), ("a", "2026-11-30", 10)];
    let (_dir, mut s) = screen_of(&sessions, &records, &t, PORTRAIT);
    let (woke_tx, woke) = std::sync::mpsc::channel();
    s.waker = Waker::new(move || {
        let _ = woke_tx.send(());
    });
    tap(&mut s, |s| segment(s.tabs.rect(), 3, 2), &t, PORTRAIT);
    s.books.open_book(&t, "a", &s.history, L10n::default());
    let reset = |s: &StatsScreen| s.books.sheet.as_ref().unwrap().reset.as_ref().unwrap().rect().center();
    tap(&mut s, reset, &t, PORTRAIT);
    assert!(s.confirm.is_some(), "asks first");
    tap(&mut s, |s| s.confirm.as_ref().unwrap().cancel.rect().center(), &t, PORTRAIT);
    assert!(s.confirm.is_none() && s.books.sheet.is_some() && !s.busy(), "Cancel keeps everything");
    tap(&mut s, reset, &t, PORTRAIT);
    tap(&mut s, |s| s.confirm.as_ref().unwrap().delete.rect().center(), &t, PORTRAIT);
    assert!(s.confirm.is_none() && s.books.sheet.is_none() && s.busy(), "resets on a thread of its own");
    // The reset wakes the UI, then the read it starts does.
    for _ in 0..2 {
        woke.recv_timeout(std::time::Duration::from_secs(10)).expect("the thread wakes the UI when done");
        with_cx(&t, PORTRAIT, |cx| {
            s.on_background(cx);
            Action::None
        });
    }
    assert!(!s.busy());
    let left = |id| s.history.book(id).map(|b| b.totals.secs);
    assert_eq!((left("a").unwrap_or(0), left("b")), (0, Some(1800)), "only that book's time is gone");
    let text = std::fs::read(files::dir(&s.store.root()).join("2026.json")).unwrap();
    let year: Year = serde_json::from_slice(&text).unwrap();
    assert_eq!(year.sessions.iter().map(|x| x.book_id.as_str()).collect::<Vec<_>>(), ["b"]);
}

#[test]
fn group_by_book_toggle_persists_and_merges_day_rows() {
    let t = Theme::for_dpi(300);
    let records: [(&str, &str, &[&str]); 2] = [("a", "Golden Son", &[]), ("b", "The Hobbit", &[])];
    let sessions = [
        ("a", "2026-12-01", 4),
        ("a", "2026-12-01", 1),
        ("a", "2026-12-01", 1),
        ("b", "2026-12-01", 1),
        ("a", "2026-12-01", 1),
    ];
    let (_dir, mut s) = screen_of(&sessions, &records, &t, PORTRAIT);
    tap(&mut s, |s| segment(s.tabs.rect(), 3, 1), &t, PORTRAIT);
    tap(&mut s, |s| cell(s, "2026-12-01", &t), &t, PORTRAIT);
    let unmerged_h = s.calendar.sheet.as_ref().unwrap().sheet.rect().h;
    assert!(!s.calendar.group_by_book);
    // Tapping the toggle merges 5 sessions into 2 books, shrinks the sheet, and persists.
    tap(&mut s, |s| s.calendar.sheet.as_ref().unwrap().group_toggle.rect().center(), &t, PORTRAIT);
    assert!(s.calendar.group_by_book);
    assert!(s.store.settings().stats_group_by_book);
    assert!(s.calendar.sheet.as_ref().unwrap().sheet.rect().h < unmerged_h);
    // Reopening the screen remembers the preference and works in landscape too.
    let landscape = Rect::new(0, 0, PORTRAIT.h, PORTRAIT.w);
    let mut s2 = StatsScreen::load(&t, landscape, s.store.clone(), no_wake(), Some(day("2026-12-01")));
    assert!(s2.calendar.group_by_book);
    tap(&mut s2, |s| segment(s.tabs.rect(), 3, 1), &t, landscape);
    tap(&mut s2, |s| s.calendar.group_toggle.rect().center(), &t, landscape);
    assert!(!s2.calendar.group_by_book);
    assert!(!s2.store.settings().stats_group_by_book);
}

#[test]
fn short_page_values_group_below_ten_thousand_and_abbreviate_above() {
    use super::short_pages;
    let values: Vec<_> =
        [0, 1, 980, 1_250, 9_999, 10_000, 3_400, 12_345].iter().map(|&n| short_pages(n, L10n::default())).collect();
    assert_eq!(values, ["0", "1", "980", "1,250", "9,999", "10k", "3,400", "12.3k"]);
}

#[test]
fn the_chart_and_calendar_follow_a_page_goal_and_stay_in_time_without_one() {
    use crate::stats::Totals;
    use crate::stats::aggregate::{Bar, Goal, Measure, Span};
    let totals = |secs: u64, pages: u64| Totals { secs, pages, ..Default::default() };
    let bar = |d: &str, secs: u64, pages: u64| Bar { first: day(d), last: day(d), totals: totals(secs, pages) };
    let chart = |goal: Goal, bars: Vec<Bar>| super::overview::Chart {
        bars,
        span: Span::Week,
        today: day("2026-12-01"),
        goal,
        days_read: 2,
        landscape: false,
    };
    let l10n = L10n::default();
    // A week: a day read in pages, one read with time but no pages, one
    // unread. Under a page goal the bars count pages.
    let bars = vec![bar("2026-11-30", 30 * 60, 25), bar("2026-12-01", 60 * 60, 0), bar("2026-12-02", 0, 0)];
    let page_goal = Goal { measure: Measure::Pages, target: 50 };
    let c = chart(page_goal, bars.clone());
    assert_eq!(c.measure(), Measure::Pages);
    assert_eq!(c.goal_line(), Some(50));
    assert_eq!([c.value(&bars[0].totals, l10n).as_str(), c.value(&bars[1].totals, l10n).as_str()], ["25", "0"]);
    // Without a goal (and with a minutes goal) everything stays in time.
    let c = chart(Goal::default(), bars.clone());
    assert_eq!(c.measure(), Measure::Time);
    assert_eq!(c.goal_line(), None, "no goal, no line");
    assert_eq!(c.value(&bars[0].totals, l10n).as_str(), "30m");
    let c = chart(Goal { measure: Measure::Time, target: 30 }, bars.clone());
    assert_eq!((c.measure(), c.goal_line()), (Measure::Time, Some(30)));
    assert_eq!(c.value(&bars[1].totals, l10n).as_str(), "1h");
    // A page kind worth 0 is no goal: time, no line.
    let c = chart(Goal { measure: Measure::Pages, target: 0 }, bars.clone());
    assert_eq!((c.measure(), c.goal_line()), (Measure::Time, None));
    // The line shows only on a week.
    let mut c = chart(page_goal, bars.clone());
    c.span = Span::Year;
    assert_eq!(c.goal_line(), None, "no goal line on a year");
    assert_eq!(c.value(&bars[0].totals, l10n).as_str(), "25", "still pages every span");
    // The calendar's values follow the same rule, staying on time
    // (`secs > 0`) for whether a cell shows a value at all.
    let state = |secs: u64, pages: u64, goal: Goal| super::calendar::CellState {
        secs,
        pages,
        pages_goal: goal.measure == Measure::Pages && goal.target > 0,
        shade: crate::stats::aggregate::shade(&totals(secs, pages), goal),
        today: false,
        future: false,
    };
    let cell = |s: super::calendar::CellState| (super::calendar::cell_value(&s, l10n), s.shade);
    assert_eq!(cell(state(30 * 60, 25, page_goal)), ("25p".into(), 1), "pages under the goal shade light");
    assert_eq!(cell(state(60 * 60, 0, page_goal)), ("0p".into(), 1), "read with no pages still shows 0p");
    assert_eq!(cell(state(30 * 60, 25, Goal::default())), ("30m".into(), 2), "no goal: time and its shades");
}
