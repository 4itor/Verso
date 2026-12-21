//! The simulator's stand-in for powerd's auto brightness: a room's lux becomes
//! a light level. Verso on the Kindle drove the light with this until powerd
//! took over (`ambient.rs`).

use std::time::{Duration, Instant};

use crate::platform::LightRange;

/// A room-light bucket by lux, KOReader's `ambientBrightnessLevel` bounds:
/// below 10 dark, below 96 dim, below 192 neutral, below 32768 bright, else
/// dazzling. Listed dark to dazzling; its level is above.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Bucket {
    Dark,
    Dim,
    Neutral,
    Bright,
    Dazzling,
}

impl Bucket {
    /// The bucket `lux` is plainly in, without margin. Names in the log.
    pub fn of(lux: u32) -> Self {
        match lux {
            0..=9 => Self::Dark,
            10..=95 => Self::Dim,
            96..=191 => Self::Neutral,
            192..=32767 => Self::Bright,
            _ => Self::Dazzling,
        }
    }

    /// The fraction of the model's brightness range this bucket aims for.
    /// Dazzling is `0 %`: a frontlight doesn't help in sunlight, and costs
    /// battery (on a Voyage 0 is dim, not off, which is fine). Guesses until
    /// a tester's log shows real readings; one table, easy to change.
    fn fraction(self) -> f32 {
        match self {
            Self::Dark => 0.15,
            Self::Dim => 0.35,
            Self::Neutral => 0.50,
            Self::Bright => 0.70,
            Self::Dazzling => 0.0,
        }
    }

    /// This bucket's target level on a model's range, rounded to the nearest
    /// step.
    pub fn level(self, range: LightRange) -> u8 {
        (self.fraction() * range.brightness as f32).round() as u8
    }

    /// The name in the `ambient:` log lines.
    pub fn name(self) -> &'static str {
        match self {
            Self::Dark => "dark",
            Self::Dim => "dim",
            Self::Neutral => "neutral",
            Self::Bright => "bright",
            Self::Dazzling => "dazzling",
        }
    }
}

/// What a [`Follower`] does on a reading. The level in `Change` is the new one:
/// the app keeps warmth and reminds the hardware (`light_request`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reading {
    /// Nothing changes.
    Same,
    /// Move to this level.
    Change(u8),
}

/// How a [`Follower`] starts again: [`Follower::reset`]. The first real
/// reading after either applies at once (no two-in-a-row wait).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Start {
    /// Auto brightness was switched on.
    On,
    /// The Kindle woke: a 0 within the first 2 s is the stale-wake trap and
    /// is skipped; the first real reading applies at once.
    Wake,
}

/// Turns lux readings into brightness levels: a bucket per reading, a margin
/// past its bound, and two readings in a row to leave a bucket. A change goes
/// straight to the bucket's target: stepping toward it made every Auto tap
/// (each one restarts the follower) and every 5 s poll a visible jump of its
/// own (a PW6 SE tester's report, 2026-12-13). Pure: callers feed it
/// readings and the current level.
#[derive(Clone, Copy, Debug, Default)]
pub struct Follower {
    /// The bucket the level is following; `None` before the first reading.
    bucket: Option<Bucket>,
    /// A bucket the last reading pointed to but one reading hasn't confirmed.
    pending: Option<Bucket>,
    /// On wake, when the 2 s stale-0 window ends.
    wake_skip_until: Option<Instant>,
}

impl Follower {
    /// Starts again: on switching auto on, and on wake.
    pub fn reset(&mut self, start: Start) {
        *self = Self::default();
        if start == Start::Wake {
            self.wake_skip_until = Some(Instant::now() + Duration::from_secs(2));
        }
    }

    /// Whether the next real reading applies at once: before the first
    /// reading (after a reset, or after a wake's stale-0 skip).
    #[cfg(test)]
    pub fn is_fresh(&self) -> bool {
        self.bucket.is_none()
    }

    /// The bucket a `lux` reading belongs to from `current`: a bound is left
    /// only when the reading passes it by 15 % (dim → neutral at 110 lux,
    /// neutral → dim below 82), so light hovering at a bound doesn't toggle.
    fn bucket_at(lux: u32, from: Bucket) -> Bucket {
        let bounds: [u32; 4] = [10, 96, 192, 32768];
        let mut bucket = from;
        while (bucket as usize) < bounds.len() {
            let bound = bounds[bucket as usize];
            if lux >= (bound as f64 * 1.15).round() as u32 {
                bucket = Bucket::ALL[(bucket as usize) + 1];
            } else {
                break;
            }
        }
        while (bucket as usize) > 0 {
            let bound = bounds[(bucket as usize) - 1];
            if (lux as f64) < (bound as f64 * 0.85).round() {
                bucket = Bucket::ALL[(bucket as usize) - 1];
            } else {
                break;
            }
        }
        bucket
    }

    /// Feeds one `lux` reading at `now` with the brightness at `level` on
    /// `range`. `Same` means no change. The first reading after a reset
    /// applies at once; later bucket changes need two readings in a row
    /// pointing the same way (10 s at [`POLL`]), so a hand passing over the
    /// sensor changes nothing. Either way the level goes to the bucket's
    /// target in one change.
    /// On wake a 0 within 2 s of the reset is skipped (the stale-wake trap).
    pub fn reading(&mut self, lux: u32, level: u8, range: LightRange, now: Instant) -> Reading {
        if lux == 0 && self.wake_skip_until.is_some_and(|until| now < until) {
            return Reading::Same;
        }
        self.wake_skip_until = None;
        let plain = Bucket::of(lux);
        let from = self.bucket.unwrap_or(plain);
        let want = if self.bucket.is_none() { plain } else { Self::bucket_at(lux, from) };
        let toward = |bucket: Bucket| -> Reading {
            let target = bucket.level(range);
            if target == level { Reading::Same } else { Reading::Change(target) }
        };
        let apply = |follower: &mut Self, bucket: Bucket| -> Reading {
            follower.bucket = Some(bucket);
            follower.pending = None;
            toward(bucket)
        };
        if self.bucket.is_none() {
            return apply(self, want);
        }
        if want == from {
            self.pending = None;
            // Back at the target if the level was moved from elsewhere.
            return toward(from);
        }
        if self.pending == Some(want) {
            return apply(self, want);
        }
        self.pending = Some(want);
        Reading::Same
    }

    /// The bucket being followed, for the log; `None` before any reading.
    pub fn bucket(&self) -> Option<Bucket> {
        self.bucket
    }
}

impl Bucket {
    const ALL: [Self; 5] = [Self::Dark, Self::Dim, Self::Neutral, Self::Bright, Self::Dazzling];
}

#[cfg(test)]
mod tests {
    use super::*;

    const RANGE24: LightRange = LightRange { brightness: 24, warmth: 24 };

    #[test]
    fn buckets_and_targets_follow_the_tables() {
        // KOReader's `ambientBrightnessLevel` bounds, and the target fraction
        // of each model's range per bucket (15/35/50/70/0 %).
        let cases = [
            (0, Bucket::Dark, 4),
            (9, Bucket::Dark, 4),
            (10, Bucket::Dim, 8),
            (95, Bucket::Dim, 8),
            (96, Bucket::Neutral, 12),
            (191, Bucket::Neutral, 12),
            (192, Bucket::Bright, 17),
            (32767, Bucket::Bright, 17),
            (32768, Bucket::Dazzling, 0),
            (40000, Bucket::Dazzling, 0),
        ];
        for (lux, bucket, level24) in cases {
            assert_eq!(Bucket::of(lux), bucket, "{lux}");
            assert_eq!(bucket.level(RANGE24), level24, "{bucket:?} of 24");
        }
        // A different range scales the same fractions.
        let range10 = LightRange { brightness: 10, warmth: 5 };
        for (bucket, want) in
            [(Bucket::Dark, 2), (Bucket::Dim, 4), (Bucket::Neutral, 5), (Bucket::Bright, 7), (Bucket::Dazzling, 0)]
        {
            assert_eq!(bucket.level(range10), want, "{bucket:?} of 10");
        }
    }

    #[test]
    fn leaving_a_bucket_needs_the_margin() {
        use Bucket::*;
        // 15 % past the bound: dim → neutral at 110 lux, neutral → dim below 82.
        for (from, at) in [(Dim, 109), (Neutral, 82), (Dark, 11), (Dim, 9), (Bright, 163)] {
            assert_eq!(Follower::bucket_at(at, from), from, "{from:?} at {at}");
        }
        for (from, at, to) in
            [(Dim, 110, Neutral), (Neutral, 81, Dim), (Dark, 12, Dim), (Dim, 8, Dark), (Bright, 162, Neutral)]
        {
            assert_eq!(Follower::bucket_at(at, from), to, "{from:?} at {at}");
        }
        // The 32768 bound × 1.15 rounds to 37683.
        assert_eq!(Follower::bucket_at(37682, Bright), Bright);
        assert_eq!(Follower::bucket_at(37683, Bright), Dazzling);
        assert_eq!(Bucket::of(109), Neutral, "plain: 109 is neutral, the margin keeps dim");
    }

    #[test]
    fn the_first_reading_applies_two_confirm_and_changes_go_straight_to_the_target() {
        let now = Instant::now();
        let mut f = Follower::default();
        // First reading applies at once, straight to dark's 4.
        assert_eq!(f.reading(3, 17, RANGE24, now), Reading::Change(4), "17 to 4 in one change");
        assert_eq!(f.reading(3, 4, RANGE24, now), Reading::Same);
        // Moved from elsewhere while the bucket holds: back to its target.
        assert_eq!(f.reading(3, 9, RANGE24, now), Reading::Change(4));
        // One stray reading changes nothing; the second in a row confirms.
        assert_eq!(f.reading(50, 4, RANGE24, now), Reading::Same, "first dim reading: pending only");
        assert_eq!(f.reading(50, 4, RANGE24, now), Reading::Change(8), "second dim reading confirms");
        // Back in the same bucket is no change; then one stray bright
        // reading changes nothing, and a dim reading clears the pending one.
        assert_eq!(f.reading(60, 8, RANGE24, now), Reading::Same);
        assert_eq!(f.reading(1000, 8, RANGE24, now), Reading::Same, "a hand over the sensor");
        assert_eq!(f.reading(60, 8, RANGE24, now), Reading::Same);
        assert_eq!(f.reading(1000, 8, RANGE24, now), Reading::Same, "pending again, not confirmed");
        assert_eq!(f.reading(1000, 8, RANGE24, now), Reading::Change(17), "bright confirms");
        // Reset (switching on, or waking) makes the next reading apply at
        // once; switching on again in the same light changes nothing more.
        f.reset(Start::On);
        assert!(f.is_fresh());
        assert_eq!(f.reading(40000, 17, RANGE24, now), Reading::Change(0), "dazzling at once");
        assert!(!f.is_fresh());
        f.reset(Start::On);
        assert_eq!(f.reading(40000, 0, RANGE24, now), Reading::Same, "another Auto tap: no further step");
    }

    #[test]
    fn a_zero_just_after_wake_is_skipped() {
        let now = Instant::now();
        let mut f = Follower::default();
        f.reset(Start::Wake);
        // 0 within 2 s of waking is the stale-wake trap: skipped, still fresh.
        assert_eq!(f.reading(0, 12, RANGE24, now), Reading::Same);
        assert!(f.is_fresh(), "the skip doesn't consume the start");
        assert_eq!(f.reading(0, 12, RANGE24, now + Duration::from_millis(500)), Reading::Same);
        // The first real reading applies at once.
        assert_eq!(f.reading(50, 12, RANGE24, now + Duration::from_millis(600)), Reading::Change(8), "dim at once");
        // And a 0 after the window is a real dark reading, confirmed twice.
        assert_eq!(f.reading(0, 8, RANGE24, now + Duration::from_secs(3)), Reading::Same, "pending dark");
        assert_eq!(f.reading(0, 8, RANGE24, now + Duration::from_secs(8)), Reading::Change(4), "dark confirms");
    }
}
