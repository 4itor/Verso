//! Reading Stats' Overview tab: a period (Week, Month, Year or All-time,
//! stepped with ‹ ›), its totals in a 2×2 box, the streaks, the daily goal
//! with today's progress and an inline picker, and a grayscale bar chart of
//! the period (days, the month's calendar rows, months or years). Portrait
//! stacks them; landscape puts the chart to the right of the rest.
//!
//! The goal area is as tall as the picker, so opening it never moves the
//! chart. The picker is a Time · Pages switch over a stepper: minutes from
//! Off to 8 hours in 15 minute steps, pages from Off to 1,000 on a coarser
//! grid; a value saved off its grid steps to the grid's next one. A tap saves
//! at once — switching kind saves it at once too — and a held side repeats on
//! screen and saves when the finger lifts, as each save is a synced write.
//! The switch shows the chosen kind even when its value is Off, so the
//! Overview keeps the selection with both values and derives the effective
//! goal through the same function as `Goal::from_settings`.

use std::borrow::Cow;
use std::time::Instant;

use super::{compact, days, duration, grouped, line_h, runs, short_mins, short_pages};
use crate::clock::civil_from_days;
use crate::geom::Rect;
use crate::gfx::{Family, HAlign, Icon, TextStyle, Weight};
use crate::i18n::L10n;
use crate::platform::RefreshMode;
use crate::screens::format;
use crate::stats::Day;
use crate::stats::aggregate::{Bar, Goal, History, Measure, Period, Span, mins};
use crate::store::{GoalKind, MAX_DAILY_GOAL_MINS, MAX_DAILY_GOAL_PAGES, Settings};
use crate::ui::gesture::Gesture;
use crate::ui::theme::{FILL, INK, INK_FILL, INK2, LINE, PAPER, Theme};
use crate::ui::widget::{DrawCx, Press, PressEvent};
use crate::ui::widgets::{IconButton, Segmented, SideLabel, Step, Stepper};

const SPANS: [Span; 4] = [Span::Week, Span::Month, Span::Year, Span::AllTime];
const WEEKDAY_INITIAL_KEYS: [&str; 7] = [
    "weekday-initial-1",
    "weekday-initial-2",
    "weekday-initial-3",
    "weekday-initial-4",
    "weekday-initial-5",
    "weekday-initial-6",
    "weekday-initial-7",
];

fn span_labels(l10n: L10n) -> [Cow<'static, str>; 4] {
    [l10n.t("stats-span-week"), l10n.t("stats-span-month"), l10n.t("stats-span-year"), l10n.t("stats-span-all-time")]
}
/// The goal picker's step, in minutes.
const GOAL_STEP: u32 = 15;
/// Where the page goal's steps widen: 5 up to 50, 10 up to 200, 50 beyond.
const PAGE_GOAL_GRID: [u32; 3] = [50, 200, MAX_DAILY_GOAL_PAGES];
/// Where everything goes; see `Overview::place`.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Layout {
    label: Rect,
    kpis: Rect,
    pub(super) streak: Rect,
    /// Today's progress and the Goal button, or the picker.
    goal: Rect,
    pub(super) pill: Rect,
    pub(super) done: Rect,
    pub(super) chart: Rect,
}

/// What a tap on the goal picker saves: the kind switched to, or the value
/// stepped to in the kind it shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GoalPick {
    Kind(GoalKind),
    Value(u32),
}

pub struct Overview {
    pub period: Period,
    /// The kind the picker shows; kept even when its value is Off, which the
    /// effective `Goal` alone cannot say.
    kind: GoalKind,
    /// Each kind's kept value; stepping one never touches the other.
    mins: u32,
    pages: u32,
    /// The goal picker shows in place of today's progress.
    pub picker: bool,
    pub(super) spans: Segmented,
    /// The picker's Time · Pages switch.
    pub(super) kinds: Segmented,
    pub(super) prev: IconButton,
    pub(super) next: IconButton,
    pill: Press,
    done: Press,
    pub(super) goals: Stepper,
    /// The goal changed while a side was held: saved once it lifts.
    unsaved: bool,
    pub(super) l: Layout,
    compact: bool,
    landscape: bool,
}

impl Overview {
    pub fn new(t: &Theme, period: Period, settings: &Settings, l10n: L10n) -> Self {
        let sign = |text: &str| SideLabel { text: text.into(), style: t.heading };
        let labels = span_labels(l10n);
        let label_refs = labels.each_ref().map(Cow::as_ref);
        let kind_labels = [l10n.t("stats-goal-kind-time"), l10n.t("stats-goal-kind-pages")];
        let kind_refs = kind_labels.each_ref().map(Cow::as_ref);
        let mut s = Self {
            period,
            kind: GoalKind::Time,
            mins: 0,
            pages: 0,
            picker: false,
            spans: Segmented::texts(&label_refs, 0),
            kinds: Segmented::texts(&kind_refs, 0),
            prev: IconButton::new(Icon::ChevronLeft),
            next: IconButton::new(Icon::ChevronRight),
            pill: Press::default(),
            done: Press::default(),
            goals: Stepper::new(sign("−"), sign("+"), ""),
            unsaved: false,
            l: Layout::default(),
            compact: false,
            landscape: false,
        };
        s.set_goal(settings, l10n);
        s.show(period);
        s
    }

    /// The kind the picker (and the goal) shows.
    pub fn kind(&self) -> GoalKind {
        self.kind
    }

    /// The chosen kind's value, and the effective goal through the one
    /// derivation `Goal::from_settings` uses: a kind worth 0 is no goal, in
    /// time, whatever the switch shows.
    pub fn goal(&self) -> Goal {
        let (measure, target) = match self.kind {
            GoalKind::Time => (Measure::Time, self.mins),
            GoalKind::Pages => (Measure::Pages, self.pages),
        };
        Goal::from_kind(measure, u64::from(target))
    }

    /// The value the stepper edits: the chosen kind's own.
    fn value(&self) -> u32 {
        match self.kind {
            GoalKind::Time => self.mins,
            GoalKind::Pages => self.pages,
        }
    }

    /// Takes the whole goal from `settings`, the switch's selection included.
    pub fn set_goal(&mut self, settings: &Settings, l10n: L10n) {
        self.kind = settings.daily_goal_kind;
        self.mins = settings.daily_reading_goal_mins;
        self.pages = settings.daily_reading_goal_pages;
        self.kinds.selected = match self.kind {
            GoalKind::Time => 0,
            GoalKind::Pages => 1,
        };
        self.sync_goals(l10n);
    }

    /// The picker shows the chosen kind's value and greys out a side at its
    /// limit.
    fn sync_goals(&mut self, l10n: L10n) {
        let value = self.value();
        self.goals.value = goal_label(self.kind, value, l10n);
        self.goals.can_less = value > 0;
        self.goals.can_more = value < max_goal(self.kind);
    }

    fn step_goal(&mut self, step: Step, l10n: L10n) {
        let stepped = stepped_goal(self.kind, self.value(), step);
        match self.kind {
            GoalKind::Time => self.mins = stepped,
            GoalKind::Pages => self.pages = stepped,
        }
        self.sync_goals(l10n);
    }

    /// When a held side of the picker repeats next.
    pub fn deadline(&self) -> Option<Instant> {
        self.goals.deadline()
    }

    /// Repeats a held side of the picker; true when the goal changed. It is
    /// saved when the finger lifts.
    pub fn on_tick(&mut self, now: Instant, l10n: L10n) -> bool {
        let Some(step) = self.goals.on_tick(now) else { return false };
        self.step_goal(step, l10n);
        self.unsaved = true;
        true
    }

    /// Shows `period`, its span selected.
    pub fn show(&mut self, period: Period) {
        self.period = period;
        self.spans.selected = SPANS.iter().position(|&s| s == period.span).unwrap_or(0);
    }

    /// Lays the tab out in `area`, under the tabs of `screen`.
    pub fn place(&mut self, t: &Theme, area: Rect, screen: Rect) {
        self.compact = compact(t, screen);
        self.landscape = screen.w > screen.h;
        let z = Sizes::new(t, self.compact);
        let (left, chart) = if self.landscape {
            // Wider on a 6" Kindle, so the totals' labels show whole.
            let w = area.w * if self.compact { 55 } else { 47 } / 100;
            let gap = t.mm(4.5);
            (Rect { w, ..area }, Rect::new(area.x + w + gap, area.y, area.w - w - gap, area.h))
        } else {
            (area, Rect::default())
        };
        let mut y = left.y;
        let mut row = |h: i32, gap: i32| {
            let r = Rect::new(left.x, y, left.w, h);
            y += h + gap;
            r
        };
        self.spans.place(row(z.seg_h, z.gap));
        let nav = row(z.nav_h, z.gap);
        let kpis = row(z.kpis_h(t), z.gap);
        let streak = row(t.small.line_height().round() as i32, t.mm(if self.compact { 0.5 } else { 1.5 }));
        let goal = row(z.picker_h(t), z.gap);
        let chart = if self.landscape { chart } else { Rect::new(left.x, y, left.w, area.bottom() - y) };
        self.prev.place(Rect { w: z.nav_h, ..nav });
        self.next.place(Rect { x: nav.right() - z.nav_h, w: z.nav_h, ..nav });
        self.prev.size = Some(t.mm(4.4));
        self.next.size = Some(t.mm(4.4));
        let pill_w = z.pill_w;
        let header = Rect { h: z.header_h, ..goal };
        let inner = t.mm(if self.compact { 0.8 } else { 1.1 });
        let kind = Rect::new(goal.x, header.bottom() + inner, goal.w, z.seg_h);
        self.kinds.place(kind);
        self.goals.place(Rect::new(goal.x, kind.bottom() + inner, goal.w, z.seg_h), t.mm(16.0).max(t.target));
        self.l = Layout {
            label: nav.inset_xy(z.nav_h, 0),
            kpis,
            streak,
            goal,
            pill: Rect::new(goal.right() - pill_w, goal.center().y - z.pill_h / 2, pill_w, z.pill_h),
            done: Rect { x: goal.right() - t.mm(14.0), w: t.mm(14.0), ..header },
            chart,
        };
    }

    /// The arrows go only as far as the history does.
    fn sync(&mut self, history: &History) {
        self.prev.enabled = history.step(self.period, false).is_some();
        self.next.enabled = history.step(self.period, true).is_some();
    }

    /// What shows pressed or picked in the overview and the goal picker.
    pub fn visual_state(&self) -> (usize, bool, bool, bool, usize, Option<Step>, bool, bool) {
        (
            self.spans.selected,
            self.prev.is_pressed(),
            self.next.is_pressed(),
            self.picker,
            self.kinds.selected,
            self.goals.pressed(),
            self.pill.is_down(),
            self.done.is_down(),
        )
    }

    /// What a tap on the picker saves, when one does.
    pub fn on_gesture(&mut self, g: &Gesture, history: &History, l10n: L10n) -> Option<GoalPick> {
        self.sync(history);
        let goal = self.picked(g, history, l10n);
        self.sync(history);
        goal
    }

    fn picked(&mut self, g: &Gesture, history: &History, l10n: L10n) -> Option<GoalPick> {
        if let Some(i) = self.spans.on_gesture(g) {
            self.period = history.period(SPANS[i]);
        }
        if self.prev.on_gesture(g)
            && let Some(p) = history.step(self.period, false)
        {
            self.period = p;
        }
        if self.next.on_gesture(g)
            && let Some(p) = history.step(self.period, true)
        {
            self.period = p;
        }
        if !self.picker {
            if self.pill.on_gesture(g, self.l.pill) == Some(PressEvent::Tap) {
                self.picker = true;
            }
            return None;
        }
        self.sync_goals(l10n);
        if self.done.on_gesture(g, self.l.done) == Some(PressEvent::Tap) {
            self.picker = false;
        }
        // Switching kind saves it at once, like a tap on the stepper.
        if let Some(i) = self.kinds.on_gesture(g) {
            self.kind = if i == 0 { GoalKind::Time } else { GoalKind::Pages };
            self.sync_goals(l10n);
            return Some(GoalPick::Kind(self.kind));
        }
        if let Some(step) = self.goals.on_gesture(g) {
            self.step_goal(step, l10n);
            self.unsaved = true;
        }
        // Not while a side is held: it repeats.
        if !self.unsaved || self.goals.pressed().is_some() {
            return None;
        }
        self.unsaved = false;
        Some(GoalPick::Value(self.value()))
    }

    pub fn draw(&mut self, cx: &mut DrawCx, history: &History) {
        let t = cx.theme;
        let l10n = cx.l10n;
        let z = Sizes::new(t, self.compact);
        self.sync(history);
        self.spans.draw(cx);
        self.prev.draw(cx);
        self.next.draw(cx);
        cx.line(&period_label(self.period, l10n), t.button, self.l.label, HAlign::Center);
        let summary = history.summary(self.period);
        let pages = grouped(summary.totals.pages, l10n);
        let cells = [
            (duration(summary.totals.secs, l10n), l10n.t("stats-kpi-time-read")),
            (duration(summary.secs_per_reading_day(), l10n), l10n.t("stats-kpi-avg-day")),
            (pages, l10n.t("stats-kpi-pages-read")),
            (summary.books_finished.to_string(), l10n.t("stats-kpi-books-finished")),
        ];
        draw_kpis(cx, self.l.kpis, &cells, &z);
        let goal = self.goal();
        let streaks = history.streaks(goal);
        draw_streaks(cx, self.l.streak, streaks.current, streaks.longest);
        if self.picker {
            self.sync_goals(l10n);
            self.draw_picker(cx, &z);
        } else {
            self.draw_goal(cx, goal, history.totals_on(history.today()));
        }
        let chart = Chart {
            bars: history.bars(self.period),
            span: self.period.span,
            today: history.today(),
            goal,
            days_read: summary.days_read,
            landscape: self.landscape,
        };
        chart.draw(cx, self.l.chart, &z);
    }

    /// Today against the goal, or that there is none, and the Goal button.
    fn draw_goal(&self, cx: &mut DrawCx, goal: Goal, today: crate::stats::Totals) {
        let t = cx.theme;
        let l10n = cx.l10n;
        let r = self.l.goal;
        let text_w = self.l.pill.x - r.x - t.mm(1.0);
        let line_h = t.small.line_height().round() as i32;
        if goal.target == 0 {
            let line = Rect::new(r.x, r.center().y - line_h / 2, text_w, line_h);
            runs(
                cx,
                line,
                &[
                    (&l10n.t("stats-daily-goal-label"), t.small.gray(INK2)),
                    (" ", t.small),
                    (&l10n.t("switch-off"), t.small),
                ],
            );
        } else {
            // Pages keep the grouped count whole; minutes shrink to the
            // short form where the line is narrow, as before.
            let done = goal.measure.amount(&today);
            let bar_h = t.mm(1.6);
            let gap = t.mm(1.1);
            let y = r.center().y - (line_h + gap + bar_h) / 2;
            let rest = if goal.met(&today) {
                format!(" · {}", l10n.t("stats-goal-met"))
            } else {
                format!(" · {}", goal_left(goal.measure, goal.target.saturating_sub(done), l10n))
            };
            let (long, short) = match goal.measure {
                Measure::Time => (
                    l10n.fmt(
                        "stats-goal-today-progress",
                        &[
                            ("done", duration(done * 60, l10n).into()),
                            ("goal", duration(goal.target * 60, l10n).into()),
                        ],
                    ),
                    l10n.fmt(
                        "stats-goal-today-progress",
                        &[("done", short_mins(done, l10n).into()), ("goal", short_mins(goal.target, l10n).into())],
                    ),
                ),
                Measure::Pages => {
                    // The noun follows the goal: "1 / 50 pages".
                    let text = l10n.fmt(
                        "stats-goal-pages-today-progress",
                        &[
                            ("count", goal.target.into()),
                            ("done", grouped(done, l10n).into()),
                            ("goal", grouped(goal.target, l10n).into()),
                        ],
                    );
                    (text.clone(), text)
                }
            };
            let semibold = t.small.weight(Weight::SemiBold);
            // Where the line is narrow, short units come first, then what's
            // left gives way.
            let fits = |cx: &mut DrawCx, bold: &str, rest: &str| {
                cx.text.width(bold, semibold).ceil() + cx.text.width(rest, t.small).ceil() <= text_w as f32
            };
            let (bold, rest) = [(&long, rest.as_str()), (&short, rest.as_str())]
                .into_iter()
                .find(|&(bold, rest)| fits(cx, bold, rest))
                .unwrap_or((&short, ""));
            runs(cx, Rect::new(r.x, y, text_w, line_h), &[(bold, semibold), (rest, t.small.gray(INK2))]);
            let bar = Rect::new(r.x, y + line_h + gap, text_w, bar_h);
            let radius = bar_h as f32 / 2.0;
            cx.canvas.fill_rounded_rect(bar, radius, FILL);
            let filled = (i64::from(bar.w) * done.min(goal.target) as i64 / goal.target as i64) as i32;
            if filled > 0 {
                cx.canvas.fill_rounded_rect(Rect { w: filled.max(bar_h), ..bar }, radius, INK_FILL);
            }
            cx.canvas.stroke_rounded_rect(bar, radius, t.hairline as f32, LINE);
        }
        let label = if goal.target == 0 {
            l10n.t("stats-set-goal").into_owned()
        } else {
            match goal.measure {
                Measure::Time => l10n.fmt("stats-goal-pill", &[("goal", short_mins(goal.target, l10n).into())]),
                Measure::Pages => l10n.fmt(
                    "stats-goal-pages-pill",
                    &[("count", goal.target.into()), ("goal", grouped(goal.target, l10n).into())],
                ),
            }
        };
        pill(cx, self.l.pill, &label, self.pill.is_down());
    }

    fn draw_picker(&self, cx: &mut DrawCx, z: &Sizes) {
        let header = Rect { h: z.header_h, ..self.l.goal };
        cx.section_label(&cx.l10n.t("stats-daily-goal-heading"), Rect { w: self.l.done.x - header.x, ..header });
        pill(cx, self.l.done, &cx.l10n.t("action-done"), self.done.is_down());
        self.kinds.draw(cx);
        self.goals.draw(cx);
    }
}

/// Sizes that depend on the screen: 6" Kindles get tighter ones.
pub(super) struct Sizes {
    pub(super) seg_h: i32,
    pub(super) nav_h: i32,
    compact: bool,
    gap: i32,
    pill_h: i32,
    /// The picker's label row, with its Done button.
    header_h: i32,
    kpi_pad: i32,
    kpi_inset: i32,
    pill_w: i32,
    pub(super) kpi_value: TextStyle,
    bar_value: TextStyle,
    bar_label: TextStyle,
}

impl Sizes {
    pub(super) fn new(t: &Theme, compact: bool) -> Self {
        let pick = |small: f32, large: f32| if compact { small } else { large };
        Self {
            seg_h: t.mm(pick(7.2, 7.8)),
            nav_h: t.mm(pick(7.6, 8.8)),
            compact,
            gap: t.mm(pick(1.6, 2.4)),
            pill_h: t.mm(6.8),
            header_h: t.mm(6.8),
            kpi_pad: t.mm(pick(1.2, 2.1)),
            kpi_inset: t.mm(pick(1.8, 2.4)),
            // Room for the longest pill, "Goal: 1,000 pages".
            pill_w: t.mm(pick(25.8, 26.5)),
            kpi_value: TextStyle::new(t.pt(pick(9.8, 11.0)), Weight::SemiBold, Family::Sans),
            bar_value: t.caption.size(t.pt(pick(5.6, 6.2))).gray(INK2),
            bar_label: t.caption.size(t.pt(pick(5.8, 6.4))).gray(INK2),
        }
    }

    fn kpi_cell_h(&self, t: &Theme) -> i32 {
        2 * self.kpi_pad + line_h(self.kpi_value) + t.mm(0.45) + line_h(t.section)
    }

    pub(super) fn kpis_h(&self, t: &Theme) -> i32 {
        2 * self.kpi_cell_h(t)
    }

    fn picker_h(&self, t: &Theme) -> i32 {
        // Header, the switch, the stepper.
        self.header_h + 2 * (t.mm(if self.compact { 0.8 } else { 1.1 }) + self.seg_h)
    }
}

/// The longest goal of a kind.
fn max_goal(kind: GoalKind) -> u32 {
    match kind {
        GoalKind::Time => MAX_DAILY_GOAL_MINS,
        GoalKind::Pages => MAX_DAILY_GOAL_PAGES,
    }
}

/// The picker's value: `Off`, `45 min`, `1 h`, `1 h 15 min`, or `50 pages`,
/// `1,000 pages`.
pub(super) fn goal_label(kind: GoalKind, goal: u32, l10n: L10n) -> String {
    if goal == 0 {
        return l10n.t("switch-off").into_owned();
    }
    match kind {
        GoalKind::Time => duration(u64::from(goal) * 60, l10n),
        GoalKind::Pages => l10n.fmt(
            "stats-goal-pages-label",
            &[("count", goal.into()), ("formatted", grouped(u64::from(goal), l10n).into())],
        ),
    }
}

/// What is still left of the goal: `15 min left`, `18 pages left`.
fn goal_left(measure: Measure, left: u64, l10n: L10n) -> String {
    match measure {
        Measure::Time => l10n.fmt("stats-goal-left", &[("duration", duration(left * 60, l10n).into())]),
        Measure::Pages => {
            l10n.fmt("stats-goal-pages-left", &[("count", left.into()), ("formatted", grouped(left, l10n).into())])
        }
    }
}

/// The goal a step of the picker leads to, in the kind it shows: the grid's
/// next value that way, from Off to the most. The page grid is 5 up to 50,
/// 10 up to 200, then 50.
pub(super) fn stepped_goal(kind: GoalKind, goal: u32, step: Step) -> u32 {
    let goal = goal.min(max_goal(kind));
    match (kind, step) {
        (GoalKind::Time, Step::Less) => goal.saturating_sub(1) / GOAL_STEP * GOAL_STEP,
        (GoalKind::Time, Step::More) => (goal / GOAL_STEP * GOAL_STEP + GOAL_STEP).min(MAX_DAILY_GOAL_MINS),
        (GoalKind::Pages, Step::Less) => {
            let step_at = |at: u32| match at {
                0..=50 => 5,
                51..=200 => 10,
                _ => 50,
            };
            let below = goal.saturating_sub(1);
            below / step_at(below) * step_at(below)
        }
        (GoalKind::Pages, Step::More) => {
            let steps = [5, 10, 50];
            let from = PAGE_GOAL_GRID.iter().position(|&top| goal < top).unwrap_or(PAGE_GOAL_GRID.len() - 1);
            let step = steps[from.min(steps.len() - 1)];
            (goal / step * step + step).min(MAX_DAILY_GOAL_PAGES)
        }
    }
}

/// A small outlined button, filled while pressed.
fn pill(cx: &mut DrawCx, r: Rect, label: &str, pressed: bool) {
    let t = cx.theme;
    let fg = if pressed {
        cx.canvas.fill_rounded_rect(r, t.radius, INK_FILL);
        cx.hint(r, RefreshMode::Fast);
        PAPER
    } else {
        cx.canvas.stroke_rounded_rect(r, t.radius, t.border as f32, INK);
        INK
    };
    cx.line(label, t.small.weight(Weight::SemiBold).gray(fg), r.inset_xy(t.mm(1.5), 0), HAlign::Center);
}

/// Four totals in a 2×2 box: values over their labels.
pub(super) fn draw_kpis(cx: &mut DrawCx, r: Rect, cells: &[(String, Cow<'static, str>); 4], z: &Sizes) {
    let t = cx.theme;
    let top = r.split_top(r.h / 2).0;
    let line = t.hairline;
    cx.fill(Rect::new(r.x + line, top.bottom(), r.w - 2 * line, line), LINE);
    cx.fill(Rect::new(r.center().x, r.y + line, line, r.h - 2 * line), LINE);
    cx.canvas.stroke_rounded_rect(r, t.radius, line as f32, INK);
    for (&inner, (value, label)) in kpi_cells(r, z).iter().zip(cells) {
        let value_h = line_h(z.kpi_value);
        cx.line(value, z.kpi_value, Rect { h: value_h, ..inner }, HAlign::Left);
        let label_y = inner.y + value_h + t.mm(0.45);
        cx.section_label(label, Rect { y: label_y, h: inner.bottom() - label_y, ..inner });
    }
}

/// The text area of each of the 2×2 cells at `r`.
pub(super) fn kpi_cells(r: Rect, z: &Sizes) -> [Rect; 4] {
    let (top, bottom) = r.split_top(r.h / 2);
    let [(a, b), (c, d)] = [top.split_left(top.w / 2), bottom.split_left(bottom.w / 2)];
    [a, b, c, d].map(|cell| cell.inset_xy(z.kpi_inset, z.kpi_pad))
}

/// `Streak: 6 days` on the left, `Longest: 18 days` on the right.
fn draw_streaks(cx: &mut DrawCx, r: Rect, current: u32, longest: u32) {
    let t = cx.theme;
    let l10n = cx.l10n;
    let (label, value) = (t.small.gray(INK2), t.small.weight(Weight::SemiBold));
    runs(cx, r, &[(&l10n.t("stats-streak-label"), label), (" ", label), (&days(current, l10n), value)]);
    let longest_lbl = l10n.t("stats-longest-label");
    let longest = days(longest, l10n);
    let w = cx.text.width(&longest_lbl, label).ceil() as i32
        + cx.text.width(" ", label).ceil() as i32
        + cx.text.width(&longest, value).ceil() as i32;
    runs(cx, Rect { x: r.right() - w, w, ..r }, &[(&longest_lbl, label), (" ", label), (&longest, value)]);
}

/// `30 Nov – 6 Dec 2026`, `29 Dec – 4 Jan 2026`, `November 2026`, `2026`,
/// `2024 – 2026`.
pub fn period_label(p: Period, l10n: L10n) -> String {
    let (y1, m1, d1) = civil_from_days(p.first.0);
    let (y2, m2, d2) = civil_from_days(p.last.0);
    match p.span {
        // One year, even across New Year: the week ends in it.
        Span::Week => l10n.fmt(
            "stats-period-week",
            &[
                ("d1", d1.into()),
                ("m1", format::short_month(m1, l10n).into()),
                ("d2", d2.into()),
                ("m2", format::short_month(m2, l10n).into()),
                ("year", y2.into()),
            ],
        ),
        Span::Month => {
            l10n.fmt("stats-period-month", &[("month", format::long_month(m1, l10n).into()), ("year", y1.into())])
        }
        Span::Year => y1.to_string(),
        Span::AllTime if y1 == y2 => y1.to_string(),
        Span::AllTime => l10n.fmt("stats-period-range", &[("y1", y1.into()), ("y2", y2.into())]),
    }
}

/// A period's bar chart.
pub(super) struct Chart {
    pub(super) bars: Vec<Bar>,
    pub(super) span: Span,
    pub(super) today: Day,
    pub(super) goal: Goal,
    pub(super) days_read: u32,
    pub(super) landscape: bool,
}

impl Chart {
    fn title(&self, l10n: L10n) -> Cow<'static, str> {
        l10n.t(match self.span {
            Span::Week => "stats-chart-daily",
            Span::Month => "stats-chart-weekly",
            Span::Year => "stats-chart-monthly",
            Span::AllTime => "stats-chart-yearly",
        })
    }

    /// The measure the bars and values show: the goal's when a page goal is
    /// set, time otherwise (no goal, or a minutes goal).
    pub(super) fn measure(&self) -> Measure {
        if self.goal.measure == Measure::Pages && self.goal.target > 0 { Measure::Pages } else { Measure::Time }
    }

    /// The dashed goal line shows on a week's days, in the goal's measure.
    pub(super) fn goal_line(&self) -> Option<u64> {
        (self.span == Span::Week && self.goal.target > 0).then_some(self.goal.target)
    }

    fn label(&self, bar: &Bar, l10n: L10n) -> String {
        let (_, month, first) = civil_from_days(bar.first.0);
        let (_, _, last) = civil_from_days(bar.last.0);
        match self.span {
            Span::Week => l10n.t(WEEKDAY_INITIAL_KEYS[(bar.first.0 - bar.first.monday().0) as usize]).into_owned(),
            Span::Month if first == last => first.to_string(),
            Span::Month => format!("{first}–{last}"),
            Span::Year => format::month_initial(month, l10n),
            Span::AllTime => bar.first.year().to_string(),
        }
    }

    /// A bar's value in the chart's measure: minutes under an hour; hours
    /// and minutes for days and weeks, whole hours for months and years —
    /// or short page counts under a page goal.
    pub(super) fn value(&self, totals: &crate::stats::Totals, l10n: L10n) -> String {
        match self.measure() {
            Measure::Pages => short_pages(totals.pages, l10n),
            Measure::Time => match mins(totals.secs) {
                0 => l10n.t("stats-under-min-short").into_owned(),
                m if m >= 60 && matches!(self.span, Span::Year | Span::AllTime) => {
                    l10n.fmt("stats-short-hours", &[("hours", ((m + 30) / 60).into())])
                }
                m => short_mins(m, l10n),
            },
        }
    }

    fn draw(&self, cx: &mut DrawCx, r: Rect, z: &Sizes) {
        let t = cx.theme;
        let l10n = cx.l10n;
        let inner = if self.landscape {
            cx.fill(Rect { w: t.hairline, ..r }, LINE);
            Rect::new(r.x + t.mm(4.0), r.y, r.w - t.mm(4.0), r.h)
        } else {
            cx.fill(Rect { h: t.hairline, ..r }, LINE);
            Rect::new(r.x, r.y + t.mm(1.4), r.w, r.h - t.mm(1.4))
        };
        let header = Rect { h: line_h(t.section).max(line_h(t.caption)), ..inner };
        let title = self.title(l10n);
        cx.section_label(&title, header);
        // The meta gives way, the goal first, where the chart is narrow.
        let days_read = days(self.days_read, l10n);
        let read = l10n.fmt("stats-chart-days-read", &[("days", days_read.as_str().into())]);
        let goal = self.goal_line().map(|goal| match self.goal.measure {
            Measure::Time => l10n.fmt(
                "stats-chart-days-read-goal",
                &[("days", days_read.as_str().into()), ("goal", short_mins(goal, l10n).into())],
            ),
            Measure::Pages => l10n.fmt(
                "stats-chart-pages-goal",
                &[
                    ("days", days_read.as_str().into()),
                    ("count", goal.into()),
                    ("goal", short_pages(goal, l10n).into()),
                ],
            ),
        });
        let room = header.w - t.mm(2.0) - cx.text.width(&title.to_uppercase(), t.section).ceil() as i32;
        let meta = goal.into_iter().chain([read]).find(|m| cx.text.width(m, t.caption) <= room as f32);
        if let Some(meta) = meta {
            cx.line(&meta, t.caption.gray(INK2), header, HAlign::Right);
        }
        let label_h = line_h(z.bar_label);
        let plot_y = header.bottom() + t.mm(1.0);
        let baseline = inner.bottom() - label_h - t.mm(1.1);
        // Room above the tallest bar for its value.
        let bars_top = plot_y + t.mm(3.0);
        let bars_h = (baseline - bars_top).max(1);
        let measure = self.measure();
        let goal_amount = self.goal_line();
        let most = self.bars.iter().map(|b| measure.amount(&b.totals)).max().unwrap_or(0).max(goal_amount.unwrap_or(0));
        let scale = (most * 115 / 100).max(1);
        let height = |amount: u64| (amount * bars_h as u64 / scale) as i32;
        let gap = t.mm(if self.bars.len() >= 10 { 0.9 } else { 1.8 });
        let columns = Rect::new(inner.x, plot_y, inner.w, baseline - plot_y).columns(self.bars.len(), gap);
        let value_h = line_h(z.bar_value);
        // Drawn over the goal line. Where neighbours would touch (twelve
        // months on a small screen are narrow) the current bar's value and
        // then the tallest bars' show.
        let mut values: Vec<(bool, u64, String, TextStyle, Rect)> = Vec::new();
        for (bar, col) in self.bars.iter().zip(&columns) {
            let current = (bar.first..=bar.last).contains(&self.today);
            let w = col.w.min(t.mm(9.5));
            let x = col.center().x - w / 2;
            let amount = measure.amount(&bar.totals);
            // A bar with no amount in the chart's measure is the hairline; a
            // read day with 0 pages still gets one under a page goal, and
            // its "0" value shows.
            if bar.totals.secs == 0 {
                cx.fill(Rect::new(x, baseline - t.hairline, w, t.hairline), LINE);
            } else if measure == Measure::Pages && amount == 0 {
                cx.fill(Rect::new(x, baseline - t.hairline, w, t.hairline), LINE);
                let style = if current { z.bar_value.gray(INK).weight(Weight::SemiBold) } else { z.bar_value };
                let text = self.value(&bar.totals, l10n);
                let text_w = cx.text.width(&text, style).ceil() as i32;
                let value = Rect::new(
                    col.center().x - text_w / 2,
                    baseline - t.hairline - t.mm(0.6) - value_h,
                    text_w,
                    value_h,
                );
                values.push((current, amount, text, style, value));
            } else {
                let h = height(amount).max(bars_h * 4 / 100).max(1);
                let rect = Rect::new(x, baseline - h, w, h);
                let under_goal = goal_amount.is_some_and(|goal| amount < goal);
                let gray = if under_goal { INK2 } else { INK_FILL };
                let radius = t.mm(0.5).min(h);
                cx.canvas.fill_rounded_rect(rect, radius as f32, gray);
                cx.fill(Rect { y: rect.bottom() - radius, h: radius, ..rect }, gray);
                let style = if current { z.bar_value.gray(INK).weight(Weight::SemiBold) } else { z.bar_value };
                let text = self.value(&bar.totals, l10n);
                let text_w = cx.text.width(&text, style).ceil() as i32;
                let value = Rect::new(col.center().x - text_w / 2, rect.y - t.mm(0.6) - value_h, text_w, value_h);
                values.push((current, amount, text, style, value));
            }
            let style = if current { z.bar_label.gray(INK).weight(Weight::SemiBold) } else { z.bar_label };
            let label = Rect::new(col.x, baseline + t.mm(1.1), col.w, label_h);
            cx.line(&self.label(bar, l10n), style, label, HAlign::Center);
        }
        cx.fill(Rect::new(inner.x, baseline, inner.w, t.hairline), INK);
        if let Some(goal) = goal_amount {
            let y = baseline - height(goal) - t.border / 2;
            let (dash, space) = (t.mm(1.2), t.mm(0.8));
            let mut x = inner.x;
            while x < inner.right() {
                cx.fill(Rect::new(x, y, dash.min(inner.right() - x), t.border), INK2);
                x += dash + space;
            }
        }
        values.sort_by_key(|&(current, secs, ..)| std::cmp::Reverse((current, secs)));
        let mut shown: Vec<(String, TextStyle, Rect)> = Vec::new();
        for (_, _, text, style, r) in values {
            let room = r.inset_xy(-t.mm(0.4), 0);
            if shown.iter().all(|(_, _, other)| room.intersect(other).is_none()) {
                shown.push((text, style, r));
            }
        }
        for (_, _, r) in &shown {
            cx.fill(r.inset_xy(-t.mm(0.4), 0), PAPER);
        }
        for (text, style, r) in shown {
            // A pixel to spare: a rect as wide as the text may cut its end.
            cx.line(&text, style, r.inset_xy(-1, 0), HAlign::Center);
        }
    }
}

#[cfg(test)]
pub(super) fn fit_samples(t: &Theme, screen: Rect, l10n: L10n) -> Vec<crate::ui::fit::Parts> {
    use crate::ui::fit::Parts;
    let mut text = crate::gfx::TextRenderer::new();
    let s = super::tests::sample(t, screen, l10n);
    let o = &s.overview;
    let panel = Rect::new(screen.x + t.margin, t.top_bar, screen.w - 2 * t.margin, screen.h - t.top_bar);
    let z = Sizes::new(t, o.compact);
    // The widest label a week can have.
    let week =
        Period { span: Span::Week, first: Day::parse("2025-12-29").unwrap(), last: Day::parse("2026-01-04").unwrap() };
    let label_w = text.width(&period_label(week, l10n), t.button).ceil() as i32;
    let closed = Parts::new(
        "Reading stats overview",
        panel,
        [s.tabs.rect(), o.spans.rect(), o.prev.rect(), o.next.rect(), o.l.pill],
    )
    .dense(z.pill_h)
    .title(o.l.label, label_w)
    .body(o.l.kpis, z.kpis_h(t))
    .body(o.l.chart, t.mm(if o.landscape { 40.0 } else { 20.0 }));
    let picker = Parts::new(
        "Reading stats goal picker",
        panel,
        [s.tabs.rect(), o.spans.rect(), o.prev.rect(), o.next.rect(), o.l.done, o.kinds.rect(), o.goals.rect()],
    )
    .dense(z.pill_h.min(z.seg_h));
    // Text that must show whole: totals and their labels, today's progress,
    // the Goal button.
    let mut parts = vec![closed, picker];
    for (label, seg) in [l10n.t("stats-goal-kind-time"), l10n.t("stats-goal-kind-pages")].iter().zip(o.kinds.segments())
    {
        parts.push(
            Parts::new("Reading stats goal switch", panel, []).title(seg, text.width(label, t.button).ceil() as i32),
        );
    }
    let cells = kpi_cells(o.l.kpis, &z);
    for (cell, label) in cells.iter().zip([
        l10n.t("stats-kpi-time-read"),
        l10n.t("stats-kpi-avg-day"),
        l10n.t("stats-kpi-pages-read"),
        l10n.t("stats-kpi-books-finished"),
    ]) {
        let needed = text.width(&label.to_uppercase(), t.section).ceil() as i32;
        parts.push(Parts::new("Reading stats total label", panel, []).title(*cell, needed));
        let value = text.width(&duration(999 * 3600 + 59 * 60, l10n), z.kpi_value).ceil() as i32;
        parts.push(Parts::new("Reading stats total", panel, []).title(*cell, value));
    }
    let semibold = t.small.weight(Weight::SemiBold);
    // The long units and what's left may give way; the rest fits any goal.
    let today_text = l10n.fmt(
        "stats-goal-today-progress",
        &[("done", short_mins(7 * 60 + 44, l10n).into()), ("goal", short_mins(7 * 60 + 45, l10n).into())],
    );
    let today = text.width(&today_text, semibold);
    // The longest a page goal's progress can run: 999 of 1,000 pages.
    let pages_text = l10n.fmt(
        "stats-goal-pages-today-progress",
        &[("count", 1000_usize.into()), ("done", grouped(999, l10n).into()), ("goal", grouped(1000, l10n).into())],
    );
    let today = today.max(text.width(&pages_text, semibold));
    let line = Rect { w: o.l.pill.x - o.l.goal.x - t.mm(1.0), ..o.l.goal };
    parts.push(Parts::new("Reading stats today", panel, []).title(line, today.ceil() as i32));
    let goal_text = l10n.fmt("stats-goal-pill", &[("goal", short_mins(7 * 60 + 45, l10n).into())]);
    let goal = text.width(&goal_text, semibold).max(text.width(&l10n.t("stats-set-goal"), semibold)).ceil() as i32;
    let pages_pill =
        l10n.fmt("stats-goal-pages-pill", &[("count", 1000_usize.into()), ("goal", grouped(1000, l10n).into())]);
    let pages_goal = text.width(&pages_pill, semibold).ceil() as i32;
    let (_, value, _) = o.goals.parts();
    let longest = text
        .width(&goal_label(GoalKind::Time, 7 * 60 + 45, l10n), t.button)
        .max(text.width(&goal_label(GoalKind::Pages, MAX_DAILY_GOAL_PAGES, l10n), t.button))
        .ceil() as i32;
    parts.push(Parts::new("Reading stats goal picker value", panel, []).title(value, longest));
    parts.push(Parts::new("Reading stats goal button", panel, []).title(o.l.pill.inset_xy(t.mm(1.5), 0), goal));
    parts.push(
        Parts::new("Reading stats page goal button", panel, []).title(o.l.pill.inset_xy(t.mm(1.5), 0), pages_goal),
    );
    // The chart meta with a page goal: the days-read text, the goal and the
    // section title it shares the header with.
    let chart_days = super::days(365, l10n);
    let meta_pages = l10n.fmt(
        "stats-chart-pages-goal",
        &[("days", chart_days.as_str().into()), ("goal", super::short_pages(1000, l10n).into())],
    );
    let meta_time = l10n.fmt(
        "stats-chart-days-read-goal",
        &[("days", chart_days.as_str().into()), ("goal", short_mins(480, l10n).into())],
    );
    let meta_read = l10n.fmt("stats-chart-days-read", &[("days", chart_days.as_str().into())]);
    // The meta gives way where the chart is narrow, so each form only has
    // to fit its own line; the title sharing the header is checked with the
    // overview part.
    let meta_w =
        [meta_pages, meta_time, meta_read].iter().map(|m| text.width(m, t.caption).ceil() as i32).max().unwrap_or(0);
    parts.push(Parts::new("Reading stats chart meta", panel, []).title(o.l.chart, meta_w));
    // The widest short page value a bar can carry, against one Month-span
    // column (the narrowest): a value wider than its column overlaps its
    // neighbours' and is dropped, current bar first — a silent loss. The
    // current bar's own value is drawn centred on its column widened by
    // 1 px either side, so that much is taken as fitting.
    let bar_pages = text.width(&super::short_pages(9_999, l10n), z.bar_value).ceil() as i32;
    let bar_kpages = text.width(&super::short_pages(10_000, l10n), z.bar_value).ceil() as i32;
    let month_gap = t.mm(1.8);
    let month_col = o.l.chart.column(6, month_gap, 0);
    parts.push(
        Parts::new("Reading stats chart bar pages value", panel, []).title(month_col, bar_pages.max(bar_kpages) - 2),
    );
    parts
}
