//! Reading Stats: the statistics files summed up for reading, in three tabs
//! under one top bar: Overview (a period's totals, the streaks, the daily
//! goal and a bar chart), Calendar (a month of days shaded by time read — or
//! by pages, under a page goal — and a day's sessions) and Books (every book
//! read or finished, and one book's sessions).
//!
//! Everything is read once, when the screen opens, the day changes under
//! it, or a screen opened over it (Settings, Wi-Fi transfer) closes
//! (`stats::aggregate::History`), with the ids that still have a reading
//! state, on a short-lived thread that wakes the UI when it is done
//! (`on_background` takes it in): opening shows the tabs over an empty body
//! until it arrives, and a reload keeps showing the old figures until the
//! new ones replace them. Switching tabs, periods, months or pages, or
//! picking a goal, reads nothing from disk. Each change redraws the
//! whole scene and `FrameDiff` refreshes only what changed, with `Ui`;
//! nothing here forces a refresh. A goal picked is saved at once — each kind
//! to its own field, switching kind to `daily_goal_kind` — or, while a
//! stepper side is held, when it lifts. The Day and Book Stats
//! sheets take the touches while they are open.
//!
//! A book's Reset button asks first, then resets its statistics on a
//! short-lived thread (`start_reset`, which Settings uses to reset every
//! book's) and reads the files again once it is done.

mod books;
mod calendar;
mod overview;

use std::borrow::Cow;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::Instant;

use crate::geom::Rect;
use crate::gfx::{HAlign, Icon, TextStyle, Weight};
use crate::i18n::L10n;
use crate::platform::Waker;
use crate::screens::books::ConfirmDelete;
use crate::screens::{Action, EventCx, RelayoutState, Screen, format};
use crate::stats::Day;
use crate::stats::aggregate::{Entry, Filter, History, Period, Span, mins};
use crate::stats::store::Books;
use crate::store::{BookStateIds, GoalKind, Store};
use crate::ui::gesture::Gesture;
use crate::ui::theme::{INK2, INK3, LINE, Theme};
use crate::ui::widget::DrawCx;
use crate::ui::widgets::{Segmented, TopBar};
use books::BooksTab;
use calendar::Calendar;
use overview::{GoalPick, Overview};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Overview,
    Calendar,
    Books,
}
impl Tab {
    const ALL: [Tab; 3] = [Tab::Overview, Tab::Calendar, Tab::Books];
    fn labels(l10n: L10n) -> [Cow<'static, str>; 3] {
        [l10n.t("stats-tab-overview"), l10n.t("stats-tab-calendar"), l10n.t("stats-tab-books")]
    }
}

/// What an open Reading Stats screen shows, kept across a turn of the
/// display.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resume {
    pub tab: Tab,
    pub period: Period,
    pub goal_picker: bool,
    /// The Calendar's month, its day picked, and whether that day's sheet
    /// is open (portrait).
    pub month: Period,
    pub day: Option<Day>,
    pub day_sheet: bool,
    pub filter: Filter,
    /// The first book on the Books page shown.
    pub first_book: usize,
    /// The book whose Book Stats sheet is open.
    pub book: Option<String>,
}

/// What a read brings: the history, and the ids that have a reading state
/// (a book deleted in Verso has none).
type Loaded = (History, BookStateIds);

/// The history being read on its own thread.
struct Loading {
    rx: Receiver<Loaded>,
    /// The day it was asked for; None while the clock isn't set.
    today: Option<Day>,
    /// The opening read: there is nothing to show before it, and the
    /// widgets are built from it. Else a reload under the old figures.
    opening: bool,
    /// What the opening read puts back, after a turn of the display.
    restore: Option<Resume>,
}

pub struct StatsScreen {
    store: Store,
    l10n: L10n,
    /// Called by the reading thread once its history is sent.
    waker: Waker,
    history: History,
    loading: Option<Loading>,
    /// The day the history was loaded on; None while the clock isn't set.
    today: Option<Day>,
    top_bar: TopBar,
    tabs: Segmented,
    tab: Tab,
    /// Everything under the tabs.
    body: Rect,
    overview: Overview,
    calendar: Calendar,
    books: BooksTab,
    /// "Reset reading stats?" for a book, by id.
    confirm: Option<ConfirmDelete<String>>,
    /// A reset running on its thread.
    resetting: Option<Receiver<anyhow::Result<()>>>,
}

/// Resets the statistics of `book`, or of every book, on a thread of its
/// own that wakes the UI with the outcome; None when there is no thread.
pub(crate) fn start_reset(store: &Store, book: Option<String>, waker: &Waker) -> Option<Receiver<anyhow::Result<()>>> {
    let (tx, rx) = mpsc::channel();
    let (store, waker) = (store.clone(), waker.clone());
    let spawned = std::thread::Builder::new().name("verso-stats-reset".into()).spawn(move || {
        let result = store.reset_stats(book.as_deref());
        if tx.send(result).is_ok() {
            waker.wake();
        }
    });
    match spawned {
        Ok(_) => Some(rx),
        Err(e) => {
            log::error!("resetting reading stats: {e}");
            None
        }
    }
}

/// Takes in a reset's outcome once it is here: a toast either way. Whether
/// it ended.
pub(crate) fn reset_ended(resetting: &mut Option<Receiver<anyhow::Result<()>>>, cx: &mut EventCx) -> bool {
    let Some(rx) = resetting else { return false };
    let result = match rx.try_recv() {
        Ok(result) => result,
        Err(TryRecvError::Empty) => return false,
        Err(TryRecvError::Disconnected) => Err(anyhow::anyhow!("the reset thread ended without a result")),
    };
    *resetting = None;
    match result {
        Ok(()) => cx.toast(cx.l10n.t("stats-reset-done"), None),
        Err(e) => {
            log::error!("resetting reading stats: {e:#}");
            cx.toast(cx.l10n.t("stats-reset-error"), None);
        }
    }
    true
}

impl StatsScreen {
    pub fn new(t: &Theme, screen: Rect, store: Store, waker: Waker) -> Self {
        Self::open(t, screen, store, waker, None)
    }

    /// As it was before the display turned.
    pub fn resume(t: &Theme, screen: Rect, store: Store, waker: Waker, resume: &Resume) -> Self {
        Self::open(t, screen, store, waker, Some(resume.clone()))
    }

    /// Laid out over no history at all, which is being read.
    fn open(t: &Theme, screen: Rect, store: Store, waker: Waker, restore: Option<Resume>) -> Self {
        let today = Day::today();
        let l10n = store.l10n();
        let empty = (History::new(Vec::new(), Books::default(), today), BookStateIds::default());
        let mut s = Self::with_history_l10n(t, screen, store, waker, empty, today, l10n);
        s.start_loading(today, true, restore.clone());
        if s.loading.is_none() {
            // No thread to read in: read here, once.
            s = Self::load(t, screen, s.store.clone(), s.waker.clone(), today);
            if let Some(resume) = &restore {
                s.restore(t, resume);
            }
        }
        s
    }

    /// Puts back what a screen showed once its history is here.
    fn restore(&mut self, t: &Theme, resume: &Resume) {
        self.set_tab(resume.tab);
        self.overview.show(resume.period);
        self.overview.picker = resume.goal_picker;
        self.calendar.show(resume.month, resume.day);
        if resume.day_sheet
            && let Some(day) = resume.day
        {
            self.calendar.open_day(t, day, &self.history, self.l10n);
        }
        self.books.set_filter(resume.filter, &self.history);
        self.books.show_first(resume.first_book, &self.history);
        if let Some(id) = &resume.book {
            self.books.open_book(t, id, &self.history, self.l10n);
        }
    }

    /// Reads the files in a thread of their own; `loading` stays empty when
    /// there is none.
    fn start_loading(&mut self, today: Option<Day>, opening: bool, restore: Option<Resume>) {
        let (tx, rx) = mpsc::channel();
        let (store, waker) = (self.store.clone(), self.waker.clone());
        let started = Instant::now();
        let spawned = std::thread::Builder::new().name("verso-stats".into()).spawn(move || {
            let loaded = read(&store, today);
            log::debug!("reading stats loaded in {:?}", started.elapsed());
            // The screen may be gone, or have asked again.
            if tx.send(loaded).is_ok() {
                waker.wake();
            }
        });
        match spawned {
            Ok(_) => self.loading = Some(Loading { rx, today, opening, restore }),
            Err(e) => log::error!("reading stats: {e}"),
        }
    }

    /// Takes the history in from its thread, waiting for it when `block`
    /// (tests). Whether the screen changed.
    fn poll(&mut self, t: &Theme, screen: Rect, block: bool) -> bool {
        let Some(loading) = &self.loading else { return false };
        let received = match block {
            true => loading.rx.recv().map_err(|_| TryRecvError::Disconnected),
            false => loading.rx.try_recv(),
        };
        match received {
            Ok(loaded) => {
                let Some(loading) = self.loading.take() else { return false };
                if loading.opening {
                    let (store, waker, l10n) = (self.store.clone(), self.waker.clone(), self.l10n);
                    let fresh = Self::with_history_l10n(t, screen, store, waker, loaded, loading.today, l10n);
                    *self = fresh;
                    if let Some(resume) = &loading.restore {
                        self.restore(t, resume);
                    }
                } else {
                    self.reloaded(loaded, loading.today);
                }
                true
            }
            Err(TryRecvError::Empty) => false,
            Err(TryRecvError::Disconnected) => {
                log::error!("reading stats: the thread ended without the history");
                // Shows what there is: nothing, or the figures from before.
                self.loading = None;
                true
            }
        }
    }

    fn with_history(t: &Theme, screen: Rect, store: Store, waker: Waker, loaded: Loaded, today: Option<Day>) -> Self {
        let l10n = store.l10n();
        Self::with_history_l10n(t, screen, store, waker, loaded, today, l10n)
    }

    fn with_history_l10n(
        t: &Theme,
        screen: Rect,
        store: Store,
        waker: Waker,
        loaded: Loaded,
        today: Option<Day>,
        l10n: L10n,
    ) -> Self {
        let (history, kept) = loaded;
        let settings = store.settings();
        let group_by_book = settings.stats_group_by_book;
        let tab_labels = Tab::labels(l10n);
        let tab_refs = tab_labels.each_ref().map(Cow::as_ref);
        let mut s = Self {
            overview: Overview::new(t, history.period(Span::Week), &settings, l10n),
            calendar: Calendar::new(history.period(Span::Month), group_by_book),
            books: BooksTab::new(kept, l10n),
            store,
            l10n,
            waker,
            history,
            loading: None,
            today,
            top_bar: TopBar::new(l10n.t("stats-title"), true),
            tabs: Segmented::texts(&tab_refs, 0),
            tab: Tab::Overview,
            body: Rect::default(),
            confirm: None,
            resetting: None,
        };
        s.place(t, screen);
        s.books.set_filter(Filter::All, &s.history);
        s
    }

    /// Read in on the spot: the opening read without a thread, and tests.
    fn load(t: &Theme, screen: Rect, store: Store, waker: Waker, today: Option<Day>) -> Self {
        let loaded = read(&store, today);
        Self::with_history(t, screen, store, waker, loaded, today)
    }

    #[cfg(test)]
    fn load_l10n(t: &Theme, screen: Rect, store: Store, waker: Waker, today: Option<Day>, l10n: L10n) -> Self {
        let loaded = read(&store, today);
        Self::with_history_l10n(t, screen, store, waker, loaded, today, l10n)
    }

    /// Still waiting for the first read: nothing to show yet.
    fn opening(&self) -> bool {
        self.loading.as_ref().is_some_and(|l| l.opening)
    }

    fn place(&mut self, t: &Theme, screen: Rect) {
        self.top_bar.place(screen, t);
        let compact = compact(t, screen);
        let top = t.top_bar + t.mm(if compact { 2.0 } else { 2.6 });
        let tabs = Rect::new(screen.x + t.margin, top, screen.w - 2 * t.margin, t.mm(if compact { 7.8 } else { 8.5 }));
        self.tabs.place(tabs);
        let body_y = tabs.bottom() + t.mm(if compact { 1.8 } else { 2.6 });
        self.body = Rect::new(tabs.x, body_y, tabs.w, screen.bottom() - t.mm(3.2) - body_y);
        self.overview.place(t, self.body, screen);
        self.calendar.place(t, self.body, screen);
        self.books.place(t, self.body, screen);
    }

    fn set_tab(&mut self, tab: Tab) {
        self.tab = tab;
        self.tabs.selected = Tab::ALL.iter().position(|&t| t == tab).unwrap_or(0);
    }

    /// Asks for the files again. Not while the opening read is still out:
    /// it brings the same.
    fn reload(&mut self) {
        if !self.opening() {
            self.start_loading(Day::today(), false, None);
        }
    }

    /// The files read again, keeping what each tab shows; after midnight,
    /// back to the current periods: "today" moved.
    fn reloaded(&mut self, (history, kept): Loaded, today: Option<Day>) {
        self.history = history;
        let settings = self.store.settings();
        self.overview.set_goal(&settings, self.l10n);
        self.calendar.sync_group_by_book(settings.stats_group_by_book);
        if today != self.today {
            self.today = today;
            self.overview.show(self.history.period(self.overview.period.span));
            self.calendar.show(self.history.period(Span::Month), None);
            self.books.set_filter(self.books.filter, &self.history);
        }
        self.books.reload(&self.history, kept);
    }

    fn save_goal(&mut self, pick: GoalPick, cx: &mut EventCx) {
        // Each kind saves only its own field; switching kind saves the kind.
        let saved = match pick {
            GoalPick::Kind(kind) => self.store.update_settings(|s| s.daily_goal_kind = kind),
            GoalPick::Value(value) => match self.overview.kind() {
                GoalKind::Time => self.store.update_settings(|s| s.daily_reading_goal_mins = value),
                GoalKind::Pages => self.store.update_settings(|s| s.daily_reading_goal_pages = value),
            },
        };
        if let Err(e) = saved {
            log::error!("saving the daily reading goal: {e:#}");
            cx.toast(cx.l10n.t("stats-save-goal-error"), None);
        }
    }

    /// Asks before resetting the statistics of book `id`.
    fn ask_reset(&mut self, id: String, cx: &mut EventCx) {
        let Some(book) = self.history.book(&id) else { return };
        let name = books::title(book, cx.l10n).into_owned();
        let message = cx.l10n.fmt("stats-reset-book-message", &[("title", crate::gfx::isolate_bidi(&name).into())]);
        self.confirm = Some(ConfirmDelete::with_action(
            cx.theme,
            cx.screen,
            id,
            cx.l10n.t("stats-reset-book-title"),
            message,
            cx.l10n.t("stats-reset"),
            Icon::Trash,
            cx.l10n,
        ));
    }

    fn save_group_by_book(&mut self, grouped: bool, cx: &mut EventCx) {
        if let Err(e) = self.store.update_settings(|s| s.stats_group_by_book = grouped) {
            log::error!("saving stats_group_by_book: {e:#}");
            cx.toast(cx.l10n.t("stats-save-setting-error"), None);
        }
    }
}

impl Screen for StatsScreen {
    fn allows_top_drawer(&self) -> bool {
        true
    }

    fn can_auto_turn(&self) -> bool {
        true
    }

    fn relayout_state(&self, state: &mut RelayoutState) {
        state.in_stats = Some(Resume {
            tab: self.tab,
            period: self.overview.period,
            goal_picker: self.overview.picker,
            month: self.calendar.month,
            day: self.calendar.selected,
            day_sheet: self.calendar.sheet.is_some(),
            filter: self.books.filter,
            first_book: self.books.first_shown(),
            book: self.books.sheet.as_ref().map(|s| s.id.clone()),
        });
    }

    fn draw(&mut self, cx: &mut DrawCx) {
        self.top_bar.draw(cx);
        self.tabs.draw(cx);
        if self.opening() {
            return;
        }
        if self.history.is_empty() {
            draw_empty(cx, self.body);
            return;
        }
        match self.tab {
            Tab::Overview => self.overview.draw(cx, &self.history),
            Tab::Calendar => self.calendar.draw(cx, &self.history, self.overview.goal()),
            Tab::Books => self.books.draw(cx, &self.history),
        }
        if let Some(confirm) = &self.confirm {
            confirm.draw(cx);
        }
    }

    fn on_gesture(&mut self, g: Gesture, cx: &mut EventCx) -> Action {
        let before = self.visual_state();
        let action = self.gesture(g, cx);
        if !matches!(g, Gesture::Move(_)) || !matches!(action, Action::None) || self.visual_state() != before {
            cx.redraw();
        }
        action
    }

    fn on_key(&mut self, key: crate::platform::KeyAction, cx: &mut EventCx) -> Action {
        if self.history.is_empty() || self.opening() || self.confirm.is_some() {
            return Action::None;
        }
        let moved = match self.tab {
            Tab::Overview => false,
            Tab::Calendar => self.calendar.on_key(key, &self.history),
            Tab::Books => self.books.on_key(key),
        };
        if moved {
            cx.redraw();
        }
        Action::None
    }

    fn deadline(&self) -> Option<Instant> {
        self.overview.deadline()
    }

    fn on_tick(&mut self, cx: &mut EventCx) -> Action {
        if self.overview.on_tick(cx.now, cx.l10n) {
            cx.redraw();
        }
        Action::None
    }

    /// The reading thread woke the UI: its history may be here.
    fn on_background(&mut self, cx: &mut EventCx) {
        if reset_ended(&mut self.resetting, cx) {
            self.reload();
        }
        if self.poll(cx.theme, cx.screen, false) {
            cx.redraw();
        }
    }

    fn busy(&self) -> bool {
        self.loading.is_some() || self.resetting.is_some()
    }

    fn on_wake(&mut self, _now: std::time::Instant) {
        if Day::today() != self.today {
            self.reload();
        }
    }

    /// Settings (a KOReader import, the goal) or Wi-Fi transfer (a book
    /// deleted) may have changed what it shows.
    fn on_return(&mut self, cx: &mut EventCx) {
        // A read that finished under the screen on top woke only that one.
        self.poll(cx.theme, cx.screen, false);
        self.reload();
        cx.redraw();
    }
}

impl StatsScreen {
    /// What shows pressed or open: the back arrow, the tabs, the reset
    /// confirmation and each tab's controls.
    #[allow(clippy::type_complexity)]
    fn visual_state(
        &self,
    ) -> (
        bool,
        usize,
        Option<([bool; 3], bool)>,
        (usize, bool, bool, bool, usize, Option<crate::ui::widgets::Step>, bool, bool),
        (bool, bool, bool, (usize, usize, bool, bool, bool), Option<(bool, bool, (usize, usize, bool, bool, bool))>),
        (
            usize,
            (usize, usize, bool, bool, bool),
            Option<usize>,
            bool,
            Option<(bool, (usize, usize, bool, bool, bool), bool)>,
        ),
    ) {
        (
            self.top_bar.is_pressed(),
            self.tabs.visual_state(),
            self.confirm.as_ref().map(|c| c.visual_state()),
            self.overview.visual_state(),
            self.calendar.visual_state(),
            self.books.visual_state(),
        )
    }

    fn gesture(&mut self, g: Gesture, cx: &mut EventCx) -> Action {
        let empty = self.history.is_empty() || self.opening();
        if let Some(confirm) = &mut self.confirm {
            match confirm.on_gesture(&g) {
                Some(true) => {
                    let id = self.confirm.take().map(|c| c.target);
                    self.books.sheet = None;
                    self.resetting = start_reset(&self.store, id, &self.waker);
                }
                Some(false) => self.confirm = None,
                None => {}
            }
            return Action::None;
        }
        // An open sheet takes every touch.
        match self.tab {
            Tab::Calendar if self.calendar.sheet.is_some() => {
                if let Some(grouped) = self.calendar.on_gesture(&g, cx.theme, &self.history, cx.l10n) {
                    self.save_group_by_book(grouped, cx);
                }
                return Action::None;
            }
            Tab::Books if self.books.sheet.is_some() => {
                if let Some(id) = self.books.on_gesture(&g, cx.theme, &self.history, cx.l10n) {
                    self.ask_reset(id, cx);
                }
                return Action::None;
            }
            _ => {}
        }
        if self.top_bar.on_gesture(&g) {
            return Action::Pop;
        }
        // The tap that picks a tab is only that.
        if let Some(i) = self.tabs.on_gesture(&g) {
            self.tab = Tab::ALL[i];
            return Action::None;
        }
        match self.tab {
            _ if empty => {}
            Tab::Overview => {
                if let Some(pick) = self.overview.on_gesture(&g, &self.history, cx.l10n) {
                    self.save_goal(pick, cx);
                }
            }
            Tab::Calendar => {
                if let Some(grouped) = self.calendar.on_gesture(&g, cx.theme, &self.history, cx.l10n) {
                    self.save_group_by_book(grouped, cx);
                }
            }
            Tab::Books => {
                self.books.on_gesture(&g, cx.theme, &self.history, cx.l10n);
            }
        }
        Action::None
    }
}

/// The history and the ids with a reading state, from disk.
fn read(store: &Store, today: Option<Day>) -> Loaded {
    (History::load(&store.root(), today), store.saved_book_ids())
}

/// A 6" screen in either orientation: tighter spacing and type.
fn compact(t: &Theme, screen: Rect) -> bool {
    screen.w < t.mm(100.0) || screen.h < t.mm(100.0)
}

/// Before anything was read or finished.
fn draw_empty(cx: &mut DrawCx, body: Rect) {
    let t = cx.theme;
    let icon = t.mm(10.0);
    let text_w = body.w.min(t.mm(66.0));
    let heading = t.heading.line_height().round() as i32;
    let note = cx.l10n.t("stats-empty-note");
    let note_h = cx.text.measure(&note, t.body, Some(text_w as f32)).1.ceil() as i32;
    let gap = t.mm(2.2);
    let mut y = body.y + (body.h - icon - heading - note_h - 2 * gap) / 2;
    cx.icon(Icon::BarChart, Rect::new(body.x, y, body.w, icon), icon, INK3);
    y += icon + gap;
    cx.line(&cx.l10n.t("stats-empty-title"), t.heading, Rect::new(body.x, y, body.w, heading), HAlign::Center);
    y += heading + gap;
    cx.paragraph(&note, t.body.gray(INK2), Rect::new(body.center().x - text_w / 2, y, text_w, note_h), HAlign::Center);
}

/// `6 h 12 min`, `45 min`, `< 1 min`, `0 min`.
fn duration(secs: u64, l10n: L10n) -> String {
    if secs == 0 {
        return l10n.t("stats-zero-mins").into_owned();
    }
    let m = mins(secs);
    match (m / 60, m % 60) {
        (0, 0) => l10n.t("duration-under-min").into_owned(),
        (0, m) => l10n.fmt("duration-min", &[("minutes", m.into())]),
        (h, 0) => l10n.fmt("duration-hours", &[("hours", h.into())]),
        (h, m) => l10n.fmt("duration-hours-min", &[("hours", h.into()), ("minutes", m.into())]),
    }
}

/// Home's card: `< 1 min`, `38 min`, `4h 10m`, `2h`.
pub fn short_duration(secs: u64, l10n: L10n) -> String {
    let m = mins(secs);
    match (m / 60, m % 60) {
        (0, 0) if secs > 0 => l10n.t("duration-under-min").into_owned(),
        (0, m) => l10n.fmt("duration-min", &[("minutes", m.into())]),
        (h, 0) => l10n.fmt("stats-short-hours", &[("hours", h.into())]),
        (h, m) => l10n.fmt("stats-short-hours-min", &[("hours", h.into()), ("minutes", m.into())]),
    }
}

/// A page count where room is short: grouped below ten thousand (`980`,
/// `1,250`), then thousands (`3.4k` from 10,000 up; an exact thousand is
/// `10k`, not `10.0k`).
pub fn short_pages(pages: u64, l10n: L10n) -> String {
    if pages >= 10_000 {
        let thousands = format::decimal(pages as f64 / 1_000.0, 1, l10n);
        let thousands = match thousands.strip_suffix(&format!("{}0", l10n.t("decimal-separator"))) {
            Some(whole) => whole.to_owned(),
            None => thousands,
        };
        l10n.fmt("stats-short-kpages", &[("thousands", thousands.into())])
    } else {
        grouped(pages, l10n)
    }
}

/// `45m`, `1h`, `1h 15m`: where room is short.
pub fn short_mins(mins: u64, l10n: L10n) -> String {
    match (mins / 60, mins % 60) {
        (0, m) => l10n.fmt("stats-compact-min", &[("minutes", m.into())]),
        (h, 0) => l10n.fmt("stats-short-hours", &[("hours", h.into())]),
        (h, m) => l10n.fmt("stats-short-hours-min", &[("hours", h.into()), ("minutes", m.into())]),
    }
}

/// `11,020`.
pub fn grouped(n: u64, l10n: L10n) -> String {
    let sep = l10n.t("stats-thousands-sep");
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push_str(&sep);
        }
        out.push(c);
    }
    out
}

fn days(n: u32, l10n: L10n) -> String {
    l10n.count("stats-days", n as usize)
}

fn pages(n: u64, l10n: L10n) -> String {
    l10n.fmt("stats-pages", &[("count", n.into()), ("formatted", grouped(n, l10n).into())])
}

/// `29 Nov 2026`.
pub fn long_date(day: Day, l10n: L10n) -> String {
    let (y, m, d) = crate::clock::civil_from_days(day.0);
    format::date_ymd(y, m, d, l10n)
}

/// `29 Nov`, with the year when it isn't this one: `3 Mar 2025`.
fn short_date(day: Day, today: Day, l10n: L10n) -> String {
    let (y, m, d) = crate::clock::civil_from_days(day.0);
    format::date_short_or_year(y, m, d, today.year(), l10n)
}

/// One line of text in a single line's height.
fn line_h(style: TextStyle) -> i32 {
    (style.size * 1.2).round() as i32
}

/// Pieces of one line in different styles, left to right.
fn runs(cx: &mut DrawCx, r: Rect, parts: &[(&str, TextStyle)]) {
    let mut x = r.x;
    for &(text, style) in parts {
        let w = cx.text.width(text, style).ceil() as i32;
        cx.line(text, style, Rect::new(x, r.y, (r.right() - x).max(0), r.h), HAlign::Left);
        x += w;
    }
}

/// How tall one session's row is.
fn session_h(t: &Theme) -> i32 {
    2 * t.mm(1.45) + line_h(t.body) + t.mm(0.45) + line_h(t.small)
}

/// One session or grouped-book row: `title` over `sub` on the left, time
/// over pages on the right, optional hairline divider at the top.
fn draw_session_row(cx: &mut DrawCx, row: Rect, divider: bool, title: &str, sub: &str, secs: u64, pages_n: u64) {
    let t = cx.theme;
    let bold = t.body.weight(Weight::SemiBold);
    if divider {
        cx.fill(Rect { h: t.hairline, ..row }, LINE);
    }
    let inner = row.inset_xy(0, t.mm(1.45));
    let (top, rest) = inner.split_top(line_h(t.body));
    let bottom = Rect { y: rest.y + t.mm(0.45), h: line_h(t.small), ..rest };
    let time = duration(secs, cx.l10n);
    let read = pages(pages_n, cx.l10n);
    let right_w = (cx.text.width(&time, bold).max(cx.text.width(&read, t.caption)).ceil() as i32).min(row.w / 2);
    let left_w = row.w - right_w - t.mm(2.2);
    cx.line(title, bold, Rect { w: left_w, ..top }, HAlign::Left);
    cx.line(sub, t.small.gray(INK2), Rect { w: left_w, ..bottom }, HAlign::Left);
    cx.line(&time, bold, top, HAlign::Right);
    cx.line(
        &read,
        t.caption.gray(INK2),
        Rect { y: top.bottom() + t.mm(0.35), h: line_h(t.caption), ..top },
        HAlign::Right,
    );
}

/// A page of sessions in rows of `session_h`: `title` names each one
/// (the book, or the day), over its start and end; its time over its
/// pages on the right. Dividers between rows.
fn draw_sessions(cx: &mut DrawCx, r: Rect, sessions: &[Entry], title: impl Fn(&Entry) -> String) {
    let row_h = session_h(cx.theme);
    for (i, entry) in sessions.iter().enumerate() {
        let row = Rect::new(r.x, r.y + i as i32 * row_h, r.w, row_h);
        let (start, end) = entry.times();
        let sub = format!("{} – {}", start.h24(), end.h24());
        draw_session_row(cx, row, i > 0, &title(entry), &sub, entry.session.secs, entry.session.pages);
    }
}

#[cfg(test)]
pub(super) fn fit_samples(
    t: &Theme,
    screen: Rect,
    _text: &mut crate::gfx::TextRenderer,
    l10n: L10n,
) -> Vec<crate::ui::fit::Parts> {
    let mut parts = overview::fit_samples(t, screen, l10n);
    parts.extend(calendar::fit_samples(t, screen, l10n));
    parts.extend(books::fit_samples(t, screen, l10n));
    parts
}

#[cfg(test)]
mod tests;
