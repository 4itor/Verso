//! Times the bare page while it is on screen and groups the time into
//! sittings, in memory.
//!
//! A *dwell* runs from a bare page reaching the screen to the next page, an
//! overlay or anything else covering it (`pause`), or a barrier (`stop`:
//! sleep, close, quit). Dwells outside `MIN_DWELL..=MAX_DWELL` are dropped.
//! A page counts once, when it is left after a kept dwell or at a barrier,
//! however often an overlay paused it. Pace (`chars`, `timed_secs`) comes
//! only from forward turns onto the next page off a page timed whole since
//! it arrived by a forward turn or jump, like `reader::speed::Sampler`.
//!
//! Durations are monotonic; the wall clock only dates sittings, and a
//! sitting never spans local midnight or a pause over `SESSION_MERGE_GAP`.
use super::{
    CHECKPOINT, CLOCK_SET, Dated, Day, MAX_DWELL, MIN_DWELL, MIN_SESSION_SECS, SESSION_MERGE_GAP, Sitting, Totals, Zone,
};
use crate::reader::speed::Turn;
use std::time::{Duration, Instant};

/// A moment on both clocks.
#[derive(Clone, Copy, Debug)]
pub struct Moment {
    pub mono: Instant,
    /// Unix seconds by the wall clock, which may be unset or jump.
    pub unix: u64,
}
impl Moment {
    pub fn now() -> Self {
        Self { mono: Instant::now(), unix: crate::update::unix_now() }
    }
}

/// A page as laid out: the same number in another layout is another page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PageMark {
    pub generation: u64,
    pub number: usize,
    /// Its text offset, for pace.
    pub offset: Option<u64>,
    /// Book pages this screen counts as read: two for a two-page screen.
    pub pages: u64,
}

struct PageState {
    mark: PageMark,
    /// A dwell on it was kept.
    kept: bool,
    counted: bool,
    /// On screen uninterrupted since it arrived by a forward turn or jump.
    timed: bool,
}

/// The sitting being read.
struct Open {
    key: u64,
    day: Option<Day>,
    offset: i32,
    start: u64,
    end: u64,
    secs: Duration,
    timed: Duration,
    pages: u64,
    chars: u64,
    /// Seconds of the same sitting in its other piece, split off at
    /// midnight: together they decide `MIN_SESSION_SECS`.
    carried: u64,
    /// When its last dwell ended, on the monotonic clock.
    last: Instant,
    /// Handed out by `take` before.
    committed: bool,
    /// Changed since then.
    dirty: bool,
}
impl Open {
    fn long_enough(&self) -> bool {
        self.secs.as_secs() + self.carried >= MIN_SESSION_SECS
    }
    fn snapshot(&self) -> Sitting {
        Sitting {
            key: self.key,
            dated: self.day.map(|day| Dated {
                day,
                start: self.start,
                end: self.end.max(self.start),
                tz_offset_mins: (self.offset / 60) as i16,
            }),
            totals: Totals {
                secs: self.secs.as_secs(),
                pages: self.pages,
                chars: self.chars,
                timed_secs: self.timed.as_secs(),
            },
        }
    }
}

pub struct ReadingTracker {
    zone: Zone,
    page: Option<PageState>,
    /// When the current dwell started; None while paused.
    dwell: Option<Moment>,
    open: Option<Open>,
    /// Sittings ended since the last `take`.
    ended: Vec<Sitting>,
    /// Every sitting ended and kept, written or not, as it ended.
    history: Vec<Sitting>,
    next_key: u64,
    last_checkpoint: Option<Instant>,
}
impl Default for ReadingTracker {
    fn default() -> Self {
        Self::with_zone(crate::clock::utc_offset)
    }
}
impl ReadingTracker {
    pub fn with_zone(zone: Zone) -> Self {
        Self {
            zone,
            page: None,
            dwell: None,
            open: None,
            ended: Vec::new(),
            history: Vec::new(),
            next_key: 0,
            last_checkpoint: None,
        }
    }

    /// The bare page `mark` is on screen, having come by `turn` if it is
    /// new. The same page again resumes it after a pause.
    pub fn show(&mut self, at: Moment, mark: PageMark, turn: Turn) {
        self.last_checkpoint.get_or_insert(at.mono);
        if let Some(page) = &self.page
            && (page.mark.generation, page.mark.number) == (mark.generation, mark.number)
        {
            if self.dwell.is_none() {
                self.dwell = Some(at);
            }
            return;
        }
        let kept = self.end_dwell(at);
        if let Some(page) = self.page.take()
            && let Some(open) = &mut self.open
        {
            if page.kept && !page.counted {
                open.pages += page.mark.pages;
                open.dirty = true;
            }
            // Only off the page just before: two turns can reach the screen
            // in one frame, and one dwell isn't the time for both pages.
            let next = (mark.generation, mark.number) == (page.mark.generation, page.mark.number + 1);
            if let (Turn::Forward, true, true, Some(took), Some(from), Some(to)) =
                (turn, next, page.timed, kept, page.mark.offset, mark.offset)
                && to > from
                && crate::reader::speed::sample_rate(to - from, took).is_some()
            {
                open.chars += to - from;
                open.timed += took;
                open.dirty = true;
            }
        }
        self.page = Some(PageState { mark, kept: false, counted: false, timed: turn != Turn::Back });
        self.dwell = Some(at);
    }

    /// Something covers the page: a menu, sheet, lookup, selection, the Top
    /// Drawer, a prompt or another screen. The page isn't counted yet.
    pub fn pause(&mut self, at: Moment) {
        if self.dwell.is_some() {
            self.end_dwell(at);
            if let Some(page) = &mut self.page {
                page.timed = false;
            }
        }
    }

    /// Sleep, close or quit: the page on screen counts once and the sitting
    /// ends (a later one within `SESSION_MERGE_GAP` joins it in storage).
    pub fn stop(&mut self, at: Moment) {
        self.pause(at);
        if let Some(page) = &mut self.page
            && page.kept
            && !page.counted
        {
            page.counted = true;
            if let Some(open) = &mut self.open {
                open.pages += page.mark.pages;
                open.dirty = true;
            }
        }
        self.end_sitting();
    }

    /// There is something to write and `CHECKPOINT` passed since the last
    /// write.
    pub fn checkpoint_due(&self, now: Instant) -> bool {
        (!self.ended.is_empty() || self.open.as_ref().is_some_and(|o| o.dirty))
            && self.last_checkpoint.is_some_and(|t| now.saturating_duration_since(t) >= CHECKPOINT)
    }

    /// The sittings to write: those ended, and the open one when it grew.
    pub fn take(&mut self, now: Instant) -> Vec<Sitting> {
        self.last_checkpoint = Some(now);
        let mut sittings = std::mem::take(&mut self.ended);
        if let Some(open) = &mut self.open
            && open.dirty
            && open.long_enough()
        {
            open.dirty = false;
            open.committed = true;
            sittings.push(open.snapshot());
        }
        sittings
    }

    /// Everything this tracker timed, written or not: ended sittings and
    /// the open one as it stands unless it is still a glance (the dwell
    /// running now isn't in it).
    pub fn sittings(&self) -> Vec<Sitting> {
        let open = self.open.as_ref().filter(|o| o.long_enough());
        self.history.iter().cloned().chain(open.map(Open::snapshot)).collect()
    }

    /// Ends the dwell; its length when it is kept.
    fn end_dwell(&mut self, at: Moment) -> Option<Duration> {
        let from = self.dwell.take()?;
        let took = at.mono.saturating_duration_since(from.mono);
        if !(MIN_DWELL..=MAX_DWELL).contains(&took) {
            return None;
        }
        self.add(from, at, took);
        if let Some(page) = &mut self.page {
            page.kept = true;
        }
        Some(took)
    }

    /// Adds a kept dwell to the sitting, starting another after a long
    /// pause or on a new local day, and splitting it at midnight.
    fn add(&mut self, from: Moment, to: Moment, took: Duration) {
        let start = from.unix;
        // A wall clock set back during the dwell never ends it before it
        // began, nor one set forward (or whole seconds against `took`'s
        // fraction) after it ended: a piece past midnight is never empty.
        let end = to.unix.clamp(start, start + took.as_secs());
        let offset = (self.zone)(start).unwrap_or(0);
        let day = (start >= CLOCK_SET).then(|| Day::of(start, offset));
        let continues = self
            .open
            .as_ref()
            .is_some_and(|o| o.day == day && from.mono.saturating_duration_since(o.last) <= SESSION_MERGE_GAP);
        if !continues {
            self.begin(day, offset, start, from.mono);
        }
        let open = self.open.as_mut().expect("begun");
        // The offset at the end of the day, not when the sitting began: a
        // daylight saving change between them moves midnight.
        let zone = self.zone;
        let midnight = day.map(|d| {
            let late = d.next().start(open.offset).saturating_sub(1);
            d.next().start(zone(late).unwrap_or(open.offset))
        });
        if let Some(midnight) = midnight.filter(|&m| end > m) {
            let before = Duration::from_secs(midnight.saturating_sub(start)).min(took);
            open.secs += before;
            open.end = midnight;
            open.last = from.mono + before;
            open.dirty = true;
            // The piece before midnight is ended now, so it counts the
            // sitting so far (this dwell's rest too) toward the minimum.
            let after = took - before;
            let so_far = open.secs.as_secs() + open.carried;
            open.carried += after.as_secs();
            let offset = (self.zone)(midnight).unwrap_or(offset);
            self.begin(day.map(Day::next), offset, midnight, from.mono + before);
            let open = self.open.as_mut().expect("begun");
            open.carried = so_far;
            open.secs += after;
            open.end = end;
            open.last = to.mono;
            return;
        }
        open.secs += took;
        open.end = open.end.max(end);
        open.last = to.mono;
        open.dirty = true;
    }

    fn begin(&mut self, day: Option<Day>, offset: i32, start: u64, at: Instant) {
        self.end_sitting();
        self.open = Some(Open {
            key: self.next_key,
            day,
            offset,
            start,
            end: start,
            secs: Duration::ZERO,
            timed: Duration::ZERO,
            pages: 0,
            chars: 0,
            carried: 0,
            last: at,
            committed: false,
            dirty: true,
        });
        self.next_key += 1;
    }

    /// Ends the open sitting: a glance never written is dropped.
    fn end_sitting(&mut self) {
        let Some(open) = self.open.take() else { return };
        let keep = if open.committed { open.dirty } else { open.long_enough() };
        if keep {
            self.ended.push(open.snapshot());
        }
        if open.committed || open.long_enough() {
            self.history.push(open.snapshot());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2026-11-23 10:00:00 UTC.
    const MORNING: u64 = 1_795_428_000;

    fn utc(_: u64) -> Option<i32> {
        Some(0)
    }
    fn plus4(_: u64) -> Option<i32> {
        Some(4 * 3600)
    }

    /// Moments `secs` after a start, on both clocks.
    struct Clock {
        mono: Instant,
        unix: u64,
    }
    impl Clock {
        fn new(unix: u64) -> Self {
            Self { mono: Instant::now(), unix }
        }
        fn at(&self, secs: u64) -> Moment {
            Moment { mono: self.mono + Duration::from_secs(secs), unix: self.unix + secs }
        }
    }
    fn page(number: usize) -> PageMark {
        PageMark { generation: 1, number, offset: Some(number as u64 * 1000), pages: 1 }
    }
    fn totals(sittings: &[Sitting]) -> Totals {
        sittings.iter().fold(Totals::default(), |sum, s| sum.plus(s.totals))
    }
    fn read(clock: &Clock, steps: &[(u64, usize, Turn)]) -> ReadingTracker {
        let mut t = ReadingTracker::with_zone(utc);
        for &(secs, number, turn) in steps {
            t.show(clock.at(secs), page(number), turn);
        }
        t
    }

    #[test]
    fn dwells_under_two_seconds_or_over_five_minutes_are_dropped() {
        let clock = Clock::new(MORNING);
        let mut t = read(&clock, &[(0, 0, Turn::Jump), (1, 1, Turn::Forward), (302, 2, Turn::Forward)]);
        t.stop(clock.at(303));
        assert_eq!(t.take(clock.at(303).mono), vec![], "nothing was read");
        // Exactly at the limits still counts.
        let mut t = read(&clock, &[(0, 0, Turn::Jump), (2, 1, Turn::Forward), (302, 2, Turn::Forward)]);
        t.stop(clock.at(303));
        let sittings = t.take(clock.at(303).mono);
        assert_eq!(sittings.len(), 1);
        assert_eq!((sittings[0].totals.secs, sittings[0].totals.pages), (302, 2));
    }

    #[test]
    fn back_turns_image_pages_and_the_last_page_count_toward_time() {
        let clock = Clock::new(MORNING);
        let image = PageMark { offset: page(4).offset, ..page(5) };
        let mut t = read(&clock, &[(0, 5, Turn::Jump), (30, 4, Turn::Back)]);
        t.show(clock.at(60), image, Turn::Forward);
        // The last page before the menu, and before sleep.
        t.pause(clock.at(90));
        t.show(clock.at(100), image, Turn::Forward);
        t.stop(clock.at(130));
        let sum = totals(&t.take(clock.at(130).mono));
        assert_eq!((sum.secs, sum.pages), (120, 3));
        assert_eq!(sum.chars, 0, "no new text: back, then onto an image");
    }

    #[test]
    fn an_overlay_on_the_same_page_never_counts_it_twice() {
        let clock = Clock::new(MORNING);
        let mut t = read(&clock, &[(0, 0, Turn::Jump)]);
        for (pause, resume) in [(20, 30), (50, 60)] {
            t.pause(clock.at(pause));
            t.show(clock.at(resume), page(0), Turn::Jump);
        }
        t.show(clock.at(90), page(1), Turn::Forward);
        t.pause(clock.at(100));
        t.stop(clock.at(110));
        // Waking on the same page and leaving it doesn't count it again.
        t.show(clock.at(120), page(1), Turn::Jump);
        t.show(clock.at(150), page(2), Turn::Forward);
        t.stop(clock.at(151));
        let sum = totals(&t.take(clock.at(151).mono));
        assert_eq!((sum.secs, sum.pages), (20 + 20 + 30 + 10 + 30, 2));
    }

    #[test]
    fn pace_comes_only_from_forward_turns_off_a_page_read_whole() {
        let clock = Clock::new(MORNING);
        let mut t = read(
            &clock,
            &[
                (0, 0, Turn::Jump),
                (30, 1, Turn::Forward), // 1000 characters in 30 s
                (60, 0, Turn::Back),
                (90, 1, Turn::Forward),  // re-read: off a page reached going back
                (120, 2, Turn::Forward), // 1000 in 30 s
            ],
        );
        t.pause(clock.at(135));
        t.show(clock.at(140), page(2), Turn::Jump);
        t.show(clock.at(150), page(3), Turn::Forward); // interrupted by the menu
        t.show(clock.at(160), page(2), Turn::Back);
        t.show(clock.at(161), page(3), Turn::Forward); // skimmed (< 2 s)
        t.show(clock.at(166), page(4), Turn::Forward); // flipped through (1000 chars in 5 s)
        t.show(clock.at(195), page(6), Turn::Forward); // two turns in one frame
        t.stop(clock.at(196));
        let sum = totals(&t.take(clock.at(196).mono));
        assert_eq!((sum.chars, sum.timed_secs), (2000, 60));
        assert_eq!(sum.secs, 30 * 4 + 15 + 10 + 10 + 5 + 29);
    }

    #[test]
    fn pauses_under_five_minutes_continue_the_sitting_and_longer_ones_start_another() {
        let clock = Clock::new(MORNING);
        let mut t = read(&clock, &[(0, 0, Turn::Jump)]);
        t.pause(clock.at(60));
        t.show(clock.at(60 + 300), page(0), Turn::Jump);
        t.show(clock.at(400), page(1), Turn::Forward);
        t.pause(clock.at(430));
        t.show(clock.at(430 + 301), page(1), Turn::Jump);
        t.show(clock.at(761), page(2), Turn::Forward);
        t.stop(clock.at(762));
        let sittings = t.take(clock.at(762).mono);
        let spans: Vec<_> = sittings
            .iter()
            .map(|s| {
                let d = s.dated.unwrap();
                (d.start - MORNING, d.end - MORNING, s.totals.secs, s.totals.pages)
            })
            .collect();
        assert_eq!(spans, [(0, 430, 60 + 40 + 30, 1), (731, 761, 30, 1)]);
    }

    #[test]
    fn sittings_under_ten_seconds_are_dropped() {
        let clock = Clock::new(MORNING);
        let mut t = read(&clock, &[(0, 0, Turn::Jump)]);
        t.pause(clock.at(9));
        assert_eq!(t.sittings(), vec![], "nor shown live");
        t.stop(clock.at(9));
        assert_eq!(t.take(clock.at(9).mono), vec![]);
        t.show(clock.at(20), page(0), Turn::Jump);
        t.stop(clock.at(30));
        let sittings = t.take(clock.at(30).mono);
        assert_eq!(sittings.iter().map(|s| s.totals.secs).collect::<Vec<_>>(), [10]);
    }

    #[test]
    fn sittings_split_at_local_midnight_across_days_and_years() {
        // 23:58:20 on New Year's Eve, four hours east of UTC.
        let midnight = Day::parse("2027-01-01").unwrap().start(4 * 3600);
        let clock = Clock::new(midnight - 100);
        let mut t = ReadingTracker::with_zone(plus4);
        t.show(clock.at(0), page(0), Turn::Jump);
        t.show(clock.at(60), page(1), Turn::Forward);
        t.show(clock.at(160), page(2), Turn::Forward); // 40 s before midnight, 60 after
        t.stop(clock.at(190));
        let sittings = t.take(clock.at(190).mono);
        let parts: Vec<_> = sittings
            .iter()
            .map(|s| {
                let d = s.dated.unwrap();
                (d.day.to_string(), d.start, d.end, d.tz_offset_mins, s.totals.secs, s.totals.pages)
            })
            .collect();
        assert_eq!(
            parts,
            [
                ("2026-12-31".to_string(), midnight - 100, midnight, 240, 100, 1),
                ("2027-01-01".to_string(), midnight, midnight + 90, 240, 90, 2),
            ]
        );
        // Five seconds before midnight are part of the sitting, not a glance.
        let clock = Clock::new(midnight - 5);
        let mut t = ReadingTracker::with_zone(plus4);
        t.show(clock.at(0), page(0), Turn::Jump);
        t.show(clock.at(60), page(1), Turn::Forward);
        t.stop(clock.at(61));
        let secs: Vec<_> = t.take(clock.at(61).mono).iter().map(|s| s.totals.secs).collect();
        assert_eq!(secs, [5, 55]);
        // The wall clock in whole seconds ends 0.3 s past midnight by the
        // monotonic one: no empty piece on the new day.
        let mono = Instant::now();
        let mut t = ReadingTracker::with_zone(plus4);
        t.show(Moment { mono, unix: midnight - 10 }, page(0), Turn::Jump);
        t.stop(Moment { mono: mono + Duration::from_millis(10_300), unix: midnight + 1 });
        let parts: Vec<_> = t.take(mono).iter().map(|s| (s.dated.unwrap().day.to_string(), s.totals.secs)).collect();
        assert_eq!(parts, [("2026-12-31".to_string(), 10)]);
        // Clocks go back an hour before midnight in a sitting begun before:
        // the day ends an hour later.
        let shifted: Zone = |unix| {
            let change = Day::parse("2027-01-01").unwrap().start(4 * 3600) - 1800;
            Some(if unix < change { 4 * 3600 } else { 3 * 3600 })
        };
        let clock = Clock::new(midnight - 2400);
        let mut t = ReadingTracker::with_zone(shifted);
        t.show(clock.at(0), page(0), Turn::Jump);
        for (i, at) in (200..=6200).step_by(200).enumerate() {
            t.show(clock.at(at), page(i + 1), Turn::Forward);
        }
        t.stop(clock.at(6200));
        let parts: Vec<_> = t
            .take(clock.at(6200).mono)
            .iter()
            .map(|s| s.dated.unwrap())
            .map(|d| (d.day.to_string(), d.start, d.end, d.tz_offset_mins))
            .collect();
        assert_eq!(
            parts,
            [
                ("2026-12-31".to_string(), midnight - 2400, midnight + 3600, 240),
                ("2027-01-01".to_string(), midnight + 3600, midnight + 3800, 180),
            ]
        );
    }

    #[test]
    fn wall_clock_jumps_never_invert_a_sitting_and_an_unset_clock_dates_nothing() {
        let clock = Clock::new(MORNING);
        let mut t = ReadingTracker::with_zone(utc);
        t.show(clock.at(0), page(0), Turn::Jump);
        // Set back 100 s during the first page, then running again.
        let back = |secs: u64| Moment { mono: clock.at(secs).mono, unix: MORNING + secs - 130 };
        t.show(back(30), page(1), Turn::Forward);
        t.show(back(60), page(2), Turn::Forward);
        t.stop(back(61));
        let sittings = t.take(clock.at(61).mono);
        let d = sittings[0].dated.unwrap();
        assert_eq!((d.start, d.end, sittings[0].totals.secs), (MORNING, MORNING, 60));
        // Set a day forward during a page: 30 s on the day it began.
        let mut t = read(&clock, &[(0, 0, Turn::Jump)]);
        t.stop(Moment { mono: clock.at(30).mono, unix: MORNING + 86_400 + 30 });
        let sittings = t.take(clock.at(30).mono);
        let d =
            sittings.iter().map(|s| (s.dated.unwrap().day, s.dated.unwrap().end, s.totals.secs)).collect::<Vec<_>>();
        assert_eq!(d, [(Day::of(MORNING, 0), MORNING + 30, 30)]);
        // Before the clock is set: time and pages, no date.
        let clock = Clock::new(1_000);
        let mut t = read(&clock, &[(0, 0, Turn::Jump), (30, 1, Turn::Forward)]);
        t.stop(clock.at(31));
        let sittings = t.take(clock.at(31).mono);
        assert_eq!((sittings[0].dated, sittings[0].totals.secs), (None, 30));
    }

    #[test]
    fn checkpoints_come_after_ten_minutes_and_resend_only_what_grew() {
        let clock = Clock::new(MORNING);
        let mut t = read(&clock, &[(0, 0, Turn::Jump), (60, 1, Turn::Forward)]);
        assert!(!t.checkpoint_due(clock.at(60).mono));
        t.show(clock.at(120), page(2), Turn::Forward);
        // Not yet ten minutes; then due once reading moves on.
        assert!(!t.checkpoint_due(clock.at(599).mono));
        assert!(t.checkpoint_due(clock.at(600).mono));
        let first = t.take(clock.at(600).mono);
        assert_eq!(first.len(), 1);
        assert!(!t.checkpoint_due(clock.at(1300).mono), "nothing new");
        t.show(clock.at(1300), page(3), Turn::Forward); // stepped away: dropped
        t.show(clock.at(1360), page(4), Turn::Forward);
        assert!(t.checkpoint_due(clock.at(1360).mono));
        t.stop(clock.at(1361));
        // The first sitting didn't grow, so only the new one is sent.
        let later = t.take(clock.at(1361).mono);
        assert_eq!(later.len(), 1);
        assert_ne!(later[0].key, first[0].key);
        assert_eq!((later[0].totals.secs, later[0].totals.pages), (60, 1));
    }
}
