//! What Verso did with each touch from a wake to the next sleep, for
//! problem reports: one line per wake with each gesture, when it came, where,
//! and what followed it (a page turn, another frame, or nothing) and how
//! soon the frame went out. Next to the panel's own trace (`WakeTrace` in
//! `platform/touch.rs`) it tells a tap Verso never got from one it got and
//! did nothing with. A PW6 with an `fts_ts` panel stalled after wakes and
//! the log couldn't tell which.
//!
//! "Turn" and "drawn" are the first frame after the gesture, so a frame
//! drawn for something else just then is counted as its answer. The time is
//! until the frame was handed to the display, not until the panel showed it.

use std::fmt::Write;
use std::time::{Duration, Instant};

use crate::geom::Point;
use crate::ui::gesture::Gesture;

/// Gestures kept per wake; later ones are only counted.
const KEEP: usize = 40;

#[derive(Default)]
pub struct TouchTimeline {
    /// The wake, while one is traced.
    since: Option<Instant>,
    entries: Vec<Entry>,
    more: u32,
}

struct Entry {
    at: Instant,
    kind: &'static str,
    pos: Point,
    answer: Option<Answer>,
}

#[derive(Clone, Copy)]
enum Answer {
    Turn(Duration),
    Drawn(Duration),
}

impl TouchTimeline {
    pub fn wake(&mut self, now: Instant) {
        *self = Self { since: Some(now), ..Self::default() };
    }

    /// The line so far, and stops; `None` when no wake was traced.
    pub fn end(&mut self, why: &str, now: Instant) -> Option<String> {
        let line = self.summary(why, now);
        self.since = None;
        line
    }

    /// A gesture that ends a touch (or a long press).
    pub fn gesture(&mut self, g: &Gesture, now: Instant) {
        if self.since.is_none() {
            return;
        }
        let (kind, pos) = match *g {
            Gesture::Tap(p) => ("tap", p),
            Gesture::LongPress(p) => ("hold", p),
            Gesture::Swipe { from, .. } => ("swipe", from),
            Gesture::Cancel(p) => ("drag", p),
            Gesture::Down(_) | Gesture::Move(_) | Gesture::End(_) => return,
        };
        if self.entries.len() >= KEEP {
            self.more += 1;
            return;
        }
        self.entries.push(Entry { at: now, kind, pos, answer: None });
    }

    /// A frame went to the display; `turned`: it turned the page.
    pub fn presented(&mut self, turned: bool, now: Instant) {
        let Some(last) = self.entries.last_mut().filter(|e| e.answer.is_none()) else { return };
        let after = now.saturating_duration_since(last.at);
        last.answer = Some(if turned { Answer::Turn(after) } else { Answer::Drawn(after) });
    }

    /// The log line: `why` it was written.
    pub fn summary(&self, why: &str, now: Instant) -> Option<String> {
        let since = self.since?;
        let mut line = format!(
            "touches after wake ({why}, {:.1} s): {} gestures",
            now.saturating_duration_since(since).as_secs_f32(),
            self.entries.len() + self.more as usize
        );
        let mut slowest = Duration::ZERO;
        for (i, e) in self.entries.iter().enumerate() {
            let at = e.at.saturating_duration_since(since).as_secs_f32();
            let _ = write!(line, "{} +{at:.1} {} {},{} ", if i == 0 { ":" } else { "," }, e.kind, e.pos.x, e.pos.y);
            match e.answer {
                Some(Answer::Turn(d)) => {
                    slowest = slowest.max(d);
                    let _ = write!(line, "turn {} ms", d.as_millis());
                }
                Some(Answer::Drawn(d)) => {
                    slowest = slowest.max(d);
                    let _ = write!(line, "drawn {} ms", d.as_millis());
                }
                None => line.push_str("nothing"),
            }
        }
        if self.more > 0 {
            let _ = write!(line, " ({} more)", self.more);
        }
        if !self.entries.is_empty() {
            let _ = write!(line, "; slowest frame {} ms", slowest.as_millis());
        }
        Some(line)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::gesture::Direction;

    #[test]
    fn each_gesture_shows_the_frame_that_answered_it_or_nothing() {
        let wake = Instant::now();
        let ms = |n| wake + Duration::from_millis(n);
        let mut timeline = TouchTimeline::default();
        timeline.gesture(&Gesture::Tap(Point::new(1, 1)), ms(0)); // before any wake: not traced
        timeline.wake(wake);
        timeline.gesture(&Gesture::Down(Point::new(1100, 800)), ms(3_400));
        timeline.gesture(&Gesture::Tap(Point::new(1100, 800)), ms(3_500));
        timeline.presented(true, ms(3_540));
        timeline.presented(false, ms(3_900)); // a later frame answers nothing new
        timeline.gesture(&Gesture::Tap(Point::new(1100, 800)), ms(5_000));
        let swipe = Gesture::Swipe { dir: Direction::Up, from: Point::new(600, 1600), to: Point::new(600, 900) };
        timeline.gesture(&swipe, ms(9_000));
        timeline.presented(false, ms(9_120));
        assert_eq!(
            timeline.end("sleep", ms(12_000)).as_deref(),
            Some(
                "touches after wake (sleep, 12.0 s): 3 gestures: +3.5 tap 1100,800 turn 40 ms, +5.0 tap 1100,800 nothing, +9.0 swipe 600,1600 drawn 120 ms; slowest frame 120 ms"
            )
        );
        assert_eq!(timeline.summary("report", ms(13_000)), None);
    }
}
