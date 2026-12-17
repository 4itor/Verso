//! Touchscreen events to touches, everything but the device file
//! (`eink/input.rs`). A SYN_REPORT ends each batch of changes. Panels report
//! fingers in one of three ways (`Protocol`):
//!
//! - **Protocol B** (nearly every Kindle, most Kobos): each finger lives in a
//!   numbered slot and has a tracking id, which becomes -1 when it lifts.
//! - **Snow** (some Basic 3s, the Kobos KOReader names `snow_protocol`): no
//!   slots; every batch names its fingers by tracking id, which a later
//!   finger may have again. It never becomes -1: BTN_TOUCH = 0 says that the
//!   last finger lifted. Newer revisions of snow Kobos ship protocol B
//!   panels, so a -1 tracking id switches the decoder to protocol B for good.
//! - **Phoenix** (the Nia; KOReader's `handleTouchEvPhoenix`): multitouch
//!   protocol A. Each finger comes as its tracking id, then its axes;
//!   ABS_MT_TOUCH_MAJOR = 0 lifts it, and BTN_TOUCH = 0 lifts them all.
//!
//! Raw axes become panel pixels through FBInk's per-model flags
//! (`Mapping::swap_axes`, `mirror_x`, `mirror_y`): the axes are swapped
//! first, then mirrored in panel pixels, like KOReader's
//! `adjustABS_SwitchAxesAndMirrorX`.
//!
//! A finger that comes down in one of the model's `ColdSpot`s is ignored
//! until it lifts.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use crate::geom::Point;
use crate::platform::{Event, Orientation, Touch, TouchPhase};

// Event types and codes from <linux/input-event-codes.h>.
const EV_SYN: u16 = 0x00;
const EV_KEY: u16 = 0x01;
const EV_ABS: u16 = 0x03;
const SYN_REPORT: u16 = 0;
const SYN_DROPPED: u16 = 3;
pub const BTN_TOUCH: u16 = 0x14a;
pub const ABS_MT_SLOT: u16 = 0x2f;
pub const ABS_MT_POSITION_X: u16 = 0x35;
pub const ABS_MT_POSITION_Y: u16 = 0x36;
const ABS_MT_TOUCH_MAJOR: u16 = 0x30;
pub const ABS_MT_TRACKING_ID: u16 = 0x39;

pub const MAX_SLOTS: usize = 10;

#[derive(Clone, Copy)]
struct Slot {
    /// Tracking id the kernel reports; -1 when no finger.
    id: i32,
    /// Last raw coordinate seen for this slot, or seeded via `EVIOCGMTSLOTS`.
    /// `None` until known (kernels before 3.6 lack `EVIOCGMTSLOTS`), so a
    /// suppressed axis on the first tap never fires a phantom tap at 0.
    x: Option<i32>,
    y: Option<i32>,
    /// What we last told the app about this slot.
    reported_id: i32,
    reported: Point,
    /// The tracking id of a finger that came down in a cold spot; -1 when none.
    ignored_id: i32,
    changed: bool,
}

/// A circle in panel pixels (portrait, whatever the orientation) where a
/// finger coming down is ignored: the edge next to the Voyage's page sensors,
/// which a thumb pressing them brushes. The centers lie off the screen, so
/// only a sliver of each circle is on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ColdSpot {
    pub x: i32,
    pub y: i32,
    pub r: i32,
}

impl ColdSpot {
    fn contains(&self, p: Point) -> bool {
        let (dx, dy) = (i64::from(self.x - p.x), i64::from(self.y - p.y));
        dx * dx + dy * dy < i64::from(self.r) * i64::from(self.r)
    }
}

/// How the panel reports its fingers (the module comment).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Protocol {
    MtB,
    Snow,
    Phoenix,
}

impl Protocol {
    /// For a panel whose protocol no profile names: protocol B when it has
    /// slots, else snow, which turns into protocol B if the panel says so.
    pub fn from_slots(slotted: bool) -> Self {
        if slotted { Self::MtB } else { Self::Snow }
    }
}

/// Raw-to-screen coordinate mapping.
pub struct Mapping {
    /// The panel's native (portrait) size.
    pub width: u32,
    pub height: u32,
    pub swap_axes: bool,
    pub mirror_x: bool,
    pub mirror_y: bool,
    pub orientation: Orientation,
    /// Where a finger coming down is ignored (`ColdSpot`).
    pub cold_spots: &'static [ColdSpot],
}

impl Mapping {
    /// Panel pixel → app screen pixel; the inverse of the display's rotation
    /// (`Canvas::copy_gray_oriented`).
    fn rotate(&self, p: Point) -> Point {
        let (cw, ch) = self.orientation.screen_size(self.width, self.height);
        let r = self.orientation.panel_to_canvas(crate::geom::Rect::new(p.x, p.y, 1, 1), cw as i32, ch as i32);
        Point::new(r.x, r.y)
    }
}

pub struct Decoder {
    pub map: Mapping,
    pub x_range: (i32, i32),
    pub y_range: (i32, i32),
    pub protocol: Protocol,
    slots: [Slot; MAX_SLOTS],
    slot: usize,
    /// After SYN_DROPPED, ignore everything up to the next SYN_REPORT.
    dropping: bool,
    /// Snow: fingers held through a `reset`, ignored until they lift.
    held: bool,
}

impl Decoder {
    pub fn new(map: Mapping, x_range: (i32, i32), y_range: (i32, i32), protocol: Protocol) -> Self {
        let empty = Slot {
            id: -1,
            x: None,
            y: None,
            reported_id: -1,
            reported: Point::default(),
            ignored_id: -1,
            changed: false,
        };
        Self { map, x_range, y_range, protocol, slots: [empty; MAX_SLOTS], slot: 0, dropping: false, held: false }
    }

    /// The kernel's value of a position axis for each slot.
    pub fn set_positions(&mut self, axis: u16, values: &[i32]) {
        for (slot, value) in self.slots.iter_mut().zip(values) {
            if axis == ABS_MT_POSITION_X {
                slot.x = Some(*value);
            } else {
                slot.y = Some(*value);
            }
        }
    }

    /// Forgets every finger. Those still held count again once they lifted.
    /// `slot`: the kernel's current one; `held`: its BTN_TOUCH.
    pub fn reset(&mut self, slot: i32, held: bool) {
        for slot in &mut self.slots {
            slot.id = -1;
            slot.reported_id = -1;
            slot.ignored_id = -1;
            slot.changed = false;
        }
        self.slot = slot_index(slot);
        self.dropping = false;
        self.held = held && self.protocol == Protocol::Snow;
    }

    /// Takes one event and queues touches at the end of a batch. True after
    /// lost events: the caller reads the kernel's state and calls `reset`.
    pub fn handle(&mut self, kind: u16, code: u16, value: i32, now: Instant, out: &mut VecDeque<Event>) -> bool {
        match (kind, code) {
            (EV_SYN, SYN_DROPPED) => {
                log::warn!("touch events dropped; resetting");
                self.dropping = true;
            }
            (EV_SYN, SYN_REPORT) if self.dropping => {
                // We lost track: lift every finger we reported.
                for slot in &self.slots {
                    if slot.reported_id >= 0 {
                        out.push_back(touch(slot.reported_id, TouchPhase::Up, slot.reported, now));
                    }
                }
                return true;
            }
            (EV_SYN, SYN_REPORT) => self.flush(now, out),
            _ if self.dropping => {}
            (EV_KEY, BTN_TOUCH) if self.protocol != Protocol::MtB && value == 0 => {
                self.held = false;
                for slot in &mut self.slots {
                    slot.changed |= slot.id >= 0;
                    slot.id = -1;
                }
            }
            _ if self.held => {}
            (EV_ABS, ABS_MT_SLOT) => self.slot = slot_index(value),
            (EV_ABS, ABS_MT_TRACKING_ID) => {
                if value >= 0 && self.protocol != Protocol::MtB {
                    self.slot = self.slot_of(value);
                } else if value < 0 && self.protocol == Protocol::Snow {
                    log::warn!("touch: the panel lifts by tracking id; reading it as protocol B from now on");
                    self.protocol = Protocol::MtB;
                }
                self.slots[self.slot].id = value;
                self.slots[self.slot].changed = true;
            }
            (EV_ABS, ABS_MT_TOUCH_MAJOR) if self.protocol == Protocol::Phoenix && value == 0 => {
                self.slots[self.slot].id = -1;
                self.slots[self.slot].changed = true;
            }
            (EV_ABS, ABS_MT_POSITION_X) => {
                self.slots[self.slot].x = Some(value);
                self.slots[self.slot].changed = true;
            }
            (EV_ABS, ABS_MT_POSITION_Y) => {
                self.slots[self.slot].y = Some(value);
                self.slots[self.slot].changed = true;
            }
            _ => {}
        }
        false
    }

    /// Snow and phoenix: the finger's slot, or a free one for a new finger.
    fn slot_of(&self, id: i32) -> usize {
        let find = |id| self.slots.iter().position(|s| s.id == id);
        find(id).or_else(|| find(-1)).unwrap_or(MAX_SLOTS - 1)
    }

    /// End of a batch: report what changed in each slot.
    fn flush(&mut self, now: Instant, out: &mut VecDeque<Event>) {
        for i in 0..MAX_SLOTS {
            let s = self.slots[i];
            if !s.changed {
                continue;
            }
            let slot = &mut self.slots[i];
            slot.changed = false;
            // A finger lifted, or replaced by another in the same batch.
            if slot.reported_id >= 0 && slot.reported_id != s.id {
                out.push_back(touch(slot.reported_id, TouchPhase::Up, slot.reported, now));
                slot.reported_id = -1;
            }
            if s.id != s.ignored_id {
                slot.ignored_id = -1;
            }
            if s.id >= 0 && s.id != s.ignored_id {
                let (Some(raw_x), Some(raw_y)) = (s.x, s.y) else { continue };
                let panel = self.to_panel(raw_x, raw_y);
                let slot = &mut self.slots[i];
                if slot.reported_id < 0 && self.map.cold_spots.iter().any(|spot| spot.contains(panel)) {
                    slot.ignored_id = s.id;
                    continue;
                }
                let pos = self.map.rotate(panel);
                if slot.reported_id < 0 {
                    out.push_back(touch(s.id, TouchPhase::Down, pos, now));
                } else if pos != slot.reported {
                    out.push_back(touch(s.id, TouchPhase::Move, pos, now));
                }
                slot.reported_id = s.id;
                slot.reported = pos;
            }
        }
    }

    /// The fingers it holds, for the log: each slot with a finger, one
    /// reported to the app, or one ignored.
    pub fn contacts(&self) -> String {
        let mut parts: Vec<String> = (self.slots.iter().enumerate())
            .filter(|(_, s)| s.id >= 0 || s.reported_id >= 0 || s.ignored_id >= 0)
            .map(|(i, s)| format!("slot {i} id {} reported {} ignored {}", s.id, s.reported_id, s.ignored_id))
            .collect();
        if self.held {
            parts.push("held".into());
        }
        if self.dropping {
            parts.push("dropping".into());
        }
        if parts.is_empty() { "no contacts".into() } else { parts.join(", ") }
    }

    /// Raw coordinates to a panel pixel (portrait, before the orientation).
    fn to_panel(&self, raw_x: i32, raw_y: i32) -> Point {
        let (mut rx, mut ry, mut xr, mut yr) = (raw_x, raw_y, self.x_range, self.y_range);
        if self.map.swap_axes {
            (rx, ry, xr, yr) = (ry, rx, yr, xr);
        }
        let mut x = scale_axis(rx, xr, self.map.width);
        let mut y = scale_axis(ry, yr, self.map.height);
        if self.map.mirror_x {
            x = self.map.width as i32 - 1 - x;
        }
        if self.map.mirror_y {
            y = self.map.height as i32 - 1 - y;
        }
        Point::new(x, y)
    }
}

/// A gap between two reads of raw events longer than this is a pause.
const WAKE_PAUSE: Duration = Duration::from_secs(3);
/// The trace keeps this many of the longest pauses.
const WAKE_PAUSES: usize = 3;
/// Contacts this soon after a pause are counted with it.
const AFTER_PAUSE: Duration = Duration::from_secs(2);

/// What the panel sent from a wake to the next sleep and which touches came
/// out of it, logged as one line when the trace ends (and so far, for a
/// problem report). A PW6 with an `fts_ts` panel saw no touch for up to 70 s
/// after a wake, or a shorter stall that passed by itself.
///
/// The line tells the layers apart:
/// - **Contacts in, downs out:** the decoder dropped contacts.
/// - **The longest pauses** between raw events (from the wake on), each with
///   the touch interrupts during it and the contacts in the 2 s after it. A
///   reading pause has no interrupts. Interrupts with no events mean the
///   driver swallowed them; a stall with neither, then taps right after it,
///   means the panel sensed nothing. The count includes the interrupt of the
///   batch that ended the pause.
/// - **The closest two contacts** by the kernel's timestamps: under about
///   50 ms, closer than a finger can tap, means the driver held taps and let
///   them go at once. (The kernel stamps an event when the driver reports it,
///   so a late read by Verso shows as the UI-busy warning instead.)
pub struct WakeTrace {
    since: Instant,
    /// The kernel's contact state at the wake (`TouchInput::resync`).
    kernel: String,
    events: u32,
    /// Raw `ABS_MT_TRACKING_ID` values: a contact (>= 0) or a lift.
    contacts: u32,
    lifts: u32,
    first_event: Option<Duration>,
    downs: u32,
    ups: u32,
    /// When the first Down came out, and how many contacts had come in by then.
    first_down: Option<(Duration, u32)>,
    /// The touch interrupt count at the wake, last read, and at the last
    /// lift (or the wake); `None` when it can't be read.
    irqs_at_wake: Option<u64>,
    irqs_now: Option<u64>,
    irqs_at_rest: Option<u64>,
    /// When raw events were last read, after `since` (the wake at first).
    last_read: Duration,
    /// The latest pause, still counting the contacts after it.
    pause: Option<Pause>,
    /// The longest earlier pauses, longest first, and how many there were.
    longest: Vec<Pause>,
    pauses: u32,
    /// A lift came in this batch: the interrupt count is read after it.
    lifted: bool,
    /// The kernel's timestamp of the last contact, and the least time between two.
    last_contact: Option<Duration>,
    closest_contacts: Option<Duration>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Pause {
    /// When it began, after the wake, and how long it was.
    at: Duration,
    long: Duration,
    irqs: Option<u64>,
    /// Contacts in the `AFTER_PAUSE` after it.
    after: u32,
}

impl WakeTrace {
    pub fn new(since: Instant, kernel: String, irqs: Option<u64>) -> Self {
        Self {
            since,
            kernel,
            events: 0,
            contacts: 0,
            lifts: 0,
            first_event: None,
            downs: 0,
            ups: 0,
            first_down: None,
            irqs_at_wake: irqs,
            irqs_now: irqs,
            irqs_at_rest: irqs,
            last_read: Duration::ZERO,
            pause: None,
            longest: Vec::new(),
            pauses: 0,
            lifted: false,
            last_contact: None,
            closest_contacts: None,
        }
    }

    /// Whether a batch read at `now` ends a pause: then the caller reads the
    /// interrupt count for `batch`.
    pub fn pausing(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.since).saturating_sub(self.last_read) > WAKE_PAUSE
    }

    /// A batch of raw events read at `now`; `irqs`, read when it ends a pause.
    pub fn batch(&mut self, now: Instant, irqs: Option<u64>) {
        let at = now.saturating_duration_since(self.since);
        let last = std::mem::replace(&mut self.last_read, at);
        self.lifted = false;
        if at.saturating_sub(last) <= WAKE_PAUSE {
            return;
        }
        self.irqs_now = irqs.or(self.irqs_now);
        let during = irqs.zip(self.irqs_at_rest).map(|(now, rest)| now.saturating_sub(rest));
        let pause = Pause { at: last, long: at - last, irqs: during, after: 0 };
        if let Some(done) = self.pause.replace(pause) {
            self.keep(done);
        }
        self.pauses += 1;
    }

    fn keep(&mut self, pause: Pause) {
        self.longest.push(pause);
        self.longest.sort_by_key(|p| std::cmp::Reverse(p.long));
        self.longest.truncate(WAKE_PAUSES);
    }

    /// A raw event from the panel in the current batch; `stamp` is the
    /// kernel's timestamp of it.
    pub fn note(&mut self, kind: u16, code: u16, value: i32, stamp: Duration) {
        self.events += 1;
        self.first_event.get_or_insert(self.last_read);
        if (kind, code) == (EV_ABS, ABS_MT_TRACKING_ID) {
            if value >= 0 {
                self.contacts += 1;
                if let Some(pause) = &mut self.pause
                    && self.last_read <= pause.at + pause.long + AFTER_PAUSE
                {
                    pause.after += 1;
                }
                if let Some(last) = self.last_contact.replace(stamp) {
                    let apart = stamp.saturating_sub(last);
                    self.closest_contacts = Some(self.closest_contacts.map_or(apart, |c| c.min(apart)));
                }
            } else {
                self.lifts += 1;
                self.lifted = true;
            }
        }
    }

    /// Whether the batch had a lift: then the caller reads the interrupt
    /// count for `at_rest`.
    pub fn lifted(&self) -> bool {
        self.lifted
    }

    /// The interrupt count after a lift, when the panel should go quiet.
    pub fn at_rest(&mut self, irqs: Option<u64>) {
        if irqs.is_some() {
            self.irqs_at_rest = irqs;
            self.irqs_now = irqs;
        }
    }

    /// An event the decoder queued.
    pub fn out(&mut self, event: &Event) {
        let Event::Touch(t) = event else { return };
        match t.phase {
            TouchPhase::Down => {
                self.downs += 1;
                let at = t.time.saturating_duration_since(self.since);
                self.first_down.get_or_insert((at, self.contacts));
            }
            TouchPhase::Up => self.ups += 1,
            TouchPhase::Move => {}
        }
    }

    /// The log line: `why` it was written, the decoder's state then, and
    /// the interrupt count `irqs` read for it.
    pub fn summary(&self, why: &str, decoder: &Decoder, now: Instant, irqs: Option<u64>) -> String {
        let secs = |d: Duration| format!("+{:.1} s", d.as_secs_f32());
        let first_event = self.first_event.map_or_else(String::new, |d| format!(" from {}", secs(d)));
        let first_down = match self.first_down {
            Some((at, contacts)) => format!("first at {} after {contacts} contact(s)", secs(at)),
            None => "none".into(),
        };
        let count = |n: Option<u64>| n.map_or_else(|| "?".into(), |n| n.to_string());
        let interrupts =
            count(irqs.or(self.irqs_now).zip(self.irqs_at_wake).map(|(now, wake)| now.saturating_sub(wake)));
        // A trailing pause, still going when the line is written.
        let since = now.saturating_duration_since(self.since);
        let open = (since.saturating_sub(self.last_read) > WAKE_PAUSE).then(|| Pause {
            at: self.last_read,
            long: since - self.last_read,
            irqs: irqs.zip(self.irqs_at_rest).map(|(now, rest)| now.saturating_sub(rest)),
            after: 0,
        });
        let mut longest = self.longest.clone();
        longest.extend(self.pause.iter().chain(open.iter()).copied());
        longest.sort_by_key(|p| std::cmp::Reverse(p.long));
        longest.truncate(WAKE_PAUSES);
        let mut pauses: Vec<_> = longest
            .iter()
            .map(|p| {
                format!(
                    "{} for {:.1} s ({} interrupts, {} contacts after)",
                    secs(p.at),
                    p.long.as_secs_f32(),
                    count(p.irqs),
                    p.after
                )
            })
            .collect();
        let total = self.pauses as usize + open.iter().count();
        if total > pauses.len() {
            pauses.push(format!("{} shorter", total - pauses.len()));
        }
        let pauses = if pauses.is_empty() { "none".into() } else { pauses.join(", ") };
        let closest = self.closest_contacts.map_or_else(|| "-".into(), |d| format!("{} ms", d.as_millis()));
        format!(
            "touch after wake ({why}, {:.1} s): {} events{first_event}, {} contacts, {} lifts; out {} downs ({first_down}), {} ups; {interrupts} interrupts; longest pauses: {pauses}; closest contacts {closest} apart; kernel at wake: {}; decoder now: {}",
            since.as_secs_f32(),
            self.events,
            self.contacts,
            self.lifts,
            self.downs,
            self.ups,
            self.kernel,
            decoder.contacts(),
        )
    }
}

/// The `/proc/interrupts` line whose name (its last field) has one of
/// `names` in it (`fts_ts`, or the driver's name).
pub fn interrupt_line<'a>(table: &'a str, names: &[&str]) -> Option<&'a str> {
    let named = |last: &str| names.iter().any(|name| !name.is_empty() && last.contains(name));
    table.lines().skip(1).find(|line| line.split_whitespace().last().is_some_and(named))
}

/// An interrupt's count over every CPU, from its `/proc/interrupts` line.
pub fn interrupt_count(line: &str) -> Option<u64> {
    let (_, counts) = line.split_once(':')?;
    counts.split_whitespace().map_while(|n| n.parse::<u64>().ok()).reduce(|a, b| a + b)
}

fn slot_index(value: i32) -> usize {
    (value.max(0) as usize).min(MAX_SLOTS - 1)
}

/// Maps a raw evdev coordinate in `lo..=hi` onto `0..size`, clamping out-of-range
/// values and returning `0` for degenerate (`hi <= lo`) or empty (`size == 0`) ranges.
fn scale_axis(v: i32, (lo, hi): (i32, i32), size: u32) -> i32 {
    if hi <= lo || size == 0 {
        return 0;
    }
    let span = i64::from(hi) - i64::from(lo);
    let clamped = (i64::from(v) - i64::from(lo)).clamp(0, span);
    ((i128::from(clamped) * i128::from(size - 1)) / i128::from(span)) as i32
}

fn touch(id: i32, phase: TouchPhase, pos: Point, time: Instant) -> Event {
    Event::Touch(Touch { id, phase, pos, time })
}

#[cfg(test)]
mod tests {
    use super::*;
    use TouchPhase::*;

    const X: u16 = ABS_MT_POSITION_X;
    const Y: u16 = ABS_MT_POSITION_Y;
    const ID: u16 = ABS_MT_TRACKING_ID;
    const SYN: (u16, u16, i32) = (EV_SYN, SYN_REPORT, 0);
    const LIFT: [(u16, u16, i32); 2] = [(EV_KEY, BTN_TOUCH, 0), SYN];

    fn decoder(protocol: Protocol) -> Decoder {
        let map = Mapping {
            width: 600,
            height: 800,
            swap_axes: false,
            mirror_x: false,
            mirror_y: false,
            orientation: Orientation::Portrait,
            cold_spots: &[],
        };
        Decoder::new(map, (0, 599), (0, 799), protocol)
    }

    fn feed(d: &mut Decoder, events: &[(u16, u16, i32)]) -> Vec<(i32, TouchPhase, i32, i32)> {
        let mut out = VecDeque::new();
        for &(kind, code, value) in events {
            assert!(!d.handle(kind, code, value, Instant::now(), &mut out));
        }
        let touches = out.into_iter().map(|e| match e {
            Event::Touch(t) => (t.id, t.phase, t.pos.x, t.pos.y),
            e => panic!("{e:?}"),
        });
        touches.collect()
    }

    /// A finger as a snow panel reports it, in every batch.
    fn finger(id: i32, x: i32, y: i32) -> [(u16, u16, i32); 3] {
        [(EV_ABS, ID, id), (EV_ABS, X, x), (EV_ABS, Y, y)]
    }

    fn down(id: i32, x: i32, y: i32) -> Vec<(u16, u16, i32)> {
        [&[(EV_KEY, BTN_TOUCH, 1)], &finger(id, x, y)[..], &[SYN]].concat()
    }

    #[test]
    fn the_touch_interrupt_is_found_by_name_and_counted_over_every_cpu() {
        let table = "           CPU0       CPU1\n 29:     120005          0  mt-eint 105 Level     bd71828\n263:       4211         17  mt-eint 2 Edge      fts_ts\nIPI0:          0          0  CPU wakeup interrupts\n";
        let line = interrupt_line(table, &["fts_ts", "fts"]).unwrap();
        assert!(line.starts_with("263:"));
        assert_eq!(interrupt_count(line), Some(4228));
        assert_eq!(interrupt_line(table, &["pt_mt"]), None);
    }

    #[test]
    fn the_wake_trace_counts_contacts_in_and_touches_out() {
        let mut d = decoder(Protocol::MtB);
        let since = Instant::now();
        let mut trace = WakeTrace::new(since, "slot 0, BTN_TOUCH up, ids none".into(), Some(100));
        let tap = |id| [(EV_ABS, ID, id), (EV_ABS, X, 10), (EV_ABS, Y, 20), SYN, (EV_ABS, ID, -1), SYN];
        let mut out = VecDeque::new();
        // (read, kernel stamp, interrupts then) in ms: a tap at once; a 5 s
        // reading pause; then 11 s in which the panel interrupted 14 times
        // but sent nothing, and three taps the driver let go 2 ms apart.
        let taps = [(0, 0, 101, 7), (5_000, 5_000, 102, 8), (16_000, 16_000, 117, 9), (16_000, 16_002, 117, 10)];
        for (read, stamp, irqs, id) in taps {
            let now = since + Duration::from_millis(read);
            trace.batch(now, trace.pausing(now).then_some(irqs));
            for (kind, code, value) in tap(id) {
                trace.note(kind, code, value, Duration::from_millis(1_000_000 + stamp));
                let before = out.len();
                d.handle(kind, code, value, now, &mut out);
                out.range(before..).for_each(|e| trace.out(e));
            }
            assert!(trace.lifted());
            trace.at_rest(Some(irqs));
        }
        assert_eq!(
            trace.summary("sleep", &d, since + Duration::from_secs(20), Some(118)),
            "touch after wake (sleep, 20.0 s): 24 events from +0.0 s, 4 contacts, 4 lifts; out 4 downs (first at +0.0 s after 1 contact(s)), 4 ups; 18 interrupts; longest pauses: +5.0 s for 11.0 s (15 interrupts, 2 contacts after), +0.0 s for 5.0 s (1 interrupts, 1 contacts after), +16.0 s for 4.0 s (1 interrupts, 0 contacts after); closest contacts 2 ms apart; kernel at wake: slot 0, BTN_TOUCH up, ids none; decoder now: no contacts"
        );
    }

    #[test]
    fn a_touch_lands_on_the_canvas_pixel_drawn_under_it_in_every_orientation() {
        use crate::geom::Rect;
        use crate::gfx::{Canvas, RotateScratch};
        // A 6x4 panel whose touch axes are its pixels.
        let (w, h) = (6u32, 4u32);
        for orientation in Orientation::ALL {
            let (cw, ch) = orientation.screen_size(w, h);
            let map = Mapping {
                width: w,
                height: h,
                swap_axes: false,
                mirror_x: false,
                mirror_y: false,
                orientation,
                cold_spots: &[],
            };
            let mut d = Decoder::new(map, (0, w as i32 - 1), (0, h as i32 - 1), Protocol::Snow);
            for (x, y) in [(0, 0), (cw - 1, 0), (1, ch - 1), (cw - 2, ch - 2)] {
                // Draw one black canvas pixel and find it on the panel.
                let mut c = Canvas::new(cw, ch);
                c.fill(255);
                c.fill_rect(Rect::new(x as i32, y as i32, 1, 1), 0);
                let mut panel = vec![255u8; (w * h) as usize];
                c.copy_gray_oriented(
                    c.bounds(),
                    orientation,
                    &mut panel,
                    w as usize,
                    &mut RotateScratch::default(),
                    false,
                );
                let at = panel.iter().position(|&v| v == 0).unwrap() as i32;
                let (px, py) = (at % w as i32, at / w as i32);
                assert_eq!(feed(&mut d, &down(0, px, py)), [(0, Down, x as i32, y as i32)], "{orientation:?}");
                assert_eq!(feed(&mut d, &LIFT).len(), 1);
            }
        }
    }

    #[test]
    fn snow_fingers_go_by_tracking_id_and_lift_on_btn_touch() {
        let mut d = decoder(Protocol::Snow);
        // Two taps with the same id.
        for (x, y) in [(100, 200), (300, 400)] {
            assert_eq!(feed(&mut d, &down(0, x, y)), [(0, Down, x, y)]);
            assert_eq!(feed(&mut d, &[&finger(0, x + 1, y)[..], &[SYN]].concat()), [(0, Move, x + 1, y)]);
            assert_eq!(feed(&mut d, &LIFT), [(0, Up, x + 1, y)]);
        }
        // Two fingers in one batch.
        assert_eq!(feed(&mut d, &down(3, 10, 20)), [(3, Down, 10, 20)]);
        let both = [&finger(3, 10, 20)[..], &finger(4, 50, 60), &[SYN]].concat();
        assert_eq!(feed(&mut d, &both), [(4, Down, 50, 60)]);
        assert_eq!(feed(&mut d, &LIFT), [(3, Up, 10, 20), (4, Up, 50, 60)]);
        // Held while Verso takes the screen back: ignored until it lifts.
        d.reset(0, true);
        assert_eq!(feed(&mut d, &[&finger(0, 10, 20)[..], &[SYN]].concat()), []);
        assert_eq!(feed(&mut d, &LIFT), []);
        assert_eq!(feed(&mut d, &down(0, 10, 20)), [(0, Down, 10, 20)]);
    }

    #[test]
    fn with_slots_fingers_lift_on_their_tracking_id_alone() {
        let mut d = decoder(Protocol::MtB);
        let slot = |n| (EV_ABS, ABS_MT_SLOT, n);
        let tap = [&[slot(0)], &finger(7, 100, 200)[..], &[slot(1)], &finger(8, 300, 400), &[SYN]].concat();
        assert_eq!(feed(&mut d, &tap), [(7, Down, 100, 200), (8, Down, 300, 400)]);
        assert_eq!(feed(&mut d, &LIFT), [], "BTN_TOUCH says nothing about a slot");
        assert_eq!(feed(&mut d, &[slot(0), (EV_ABS, ID, -1), SYN]), [(7, Up, 100, 200)]);
        // evdev leaves out an axis that didn't change.
        assert_eq!(feed(&mut d, &[(EV_ABS, ID, 9), (EV_ABS, X, 110), SYN]), [(9, Down, 110, 200)]);
    }

    #[test]
    fn a_snow_panel_that_lifts_by_tracking_id_is_read_as_protocol_b_from_then_on() {
        // A newer revision of a snow Kobo, with a protocol B panel.
        let mut d = decoder(Protocol::Snow);
        let slot = |n| (EV_ABS, ABS_MT_SLOT, n);
        assert_eq!(feed(&mut d, &[&[slot(0)], &finger(40, 100, 200)[..], &[SYN]].concat()), [(40, Down, 100, 200)]);
        assert_eq!(feed(&mut d, &[(EV_ABS, ID, -1), SYN]), [(40, Up, 100, 200)]);
        assert_eq!(d.protocol, Protocol::MtB);
        // Slots, not tracking ids, place the fingers now, and BTN_TOUCH = 0
        // lifts nothing.
        let two = [&[slot(0)], &finger(41, 10, 20)[..], &[slot(1)], &finger(42, 30, 40), &[SYN]].concat();
        assert_eq!(feed(&mut d, &two), [(41, Down, 10, 20), (42, Down, 30, 40)]);
        assert_eq!(feed(&mut d, &LIFT), []);
        assert_eq!(feed(&mut d, &[slot(1), (EV_ABS, X, 35), SYN]), [(42, Move, 35, 40)]);
        assert_eq!(feed(&mut d, &[slot(0), (EV_ABS, ID, -1), slot(1), (EV_ABS, ID, -1), SYN]).len(), 2);
    }

    #[test]
    fn phoenix_fingers_lift_on_touch_major_zero_or_all_on_btn_touch() {
        // The sequences KOReader's handleTouchEvPhoenix documents (the Nia).
        const MAJOR: u16 = ABS_MT_TOUCH_MAJOR;
        const MT_SYNC: (u16, u16, i32) = (EV_SYN, 2, 0); // SYN_MT_REPORT
        let contact =
            |id, major, x, y| [(EV_ABS, ID, id), (EV_ABS, MAJOR, major), (EV_ABS, X, x), (EV_ABS, Y, y), MT_SYNC];
        let mut d = decoder(Protocol::Phoenix);
        assert_eq!(feed(&mut d, &[&contact(0, 1, 100, 200)[..], &[SYN]].concat()), [(0, Down, 100, 200)]);
        let both = [&contact(0, 1, 100, 210)[..], &contact(1, 1, 300, 400), &[SYN]].concat();
        assert_eq!(feed(&mut d, &both), [(0, Move, 100, 210), (1, Down, 300, 400)]);
        // Finger 0 up (repeating its last position), finger 1 held.
        let up = [&contact(0, 0, 100, 210)[..], &contact(1, 1, 300, 400), &[SYN]].concat();
        assert_eq!(feed(&mut d, &up), [(0, Up, 100, 210)]);
        // A new finger gets a free slot again; then the last fingers lift
        // together.
        assert_eq!(
            feed(&mut d, &[&contact(0, 1, 50, 60)[..], &contact(1, 1, 300, 400), &[SYN]].concat()),
            [(0, Down, 50, 60)]
        );
        assert_eq!(feed(&mut d, &LIFT), [(0, Up, 50, 60), (1, Up, 300, 400)]);
    }

    #[test]
    fn fbink_axis_flags_swap_then_mirror_in_panel_pixels() {
        // A 600x800 panel and one raw point. With the axes swapped, raw x runs
        // along the panel's height, so the ranges swap too.
        let (raw_x, raw_y) = (100, 200);
        for (swap, mirror_x, mirror_y, panel) in [
            (false, false, false, (100, 200)),
            (false, true, false, (499, 200)),
            (false, false, true, (100, 599)),
            (true, false, false, (200, 100)),
            // Most Kobos (FBInk's default for NTX boards).
            (true, true, false, (399, 100)),
            // The Elipsa 2E and the Libra Colour.
            (true, false, true, (200, 699)),
        ] {
            let mut d = decoder(Protocol::MtB);
            (d.map.swap_axes, d.map.mirror_x, d.map.mirror_y) = (swap, mirror_x, mirror_y);
            if swap {
                (d.x_range, d.y_range) = ((0, 799), (0, 599));
            }
            let tap = [(EV_ABS, ID, 1), (EV_ABS, X, raw_x), (EV_ABS, Y, raw_y), SYN];
            assert_eq!(feed(&mut d, &tap), [(1, Down, panel.0, panel.1)], "swap={swap} x={mirror_x} y={mirror_y}");
        }
    }

    #[test]
    fn a_finger_coming_down_in_a_cold_spot_is_ignored_until_it_lifts() {
        // The Voyage's spots on a 600x800 panel, in landscape: they are in
        // panel pixels, so turning the device doesn't move them.
        let mut d = decoder(Protocol::MtB);
        d.map.cold_spots = &[ColdSpot { x: 650, y: 400, r: 80 }];
        d.map.orientation = Orientation::Landscape;
        let lift = [(EV_ABS, ID, -1), SYN];
        // Next to the sensor: no Down, Move or Up, even when it slides out.
        assert_eq!(feed(&mut d, &[(EV_ABS, ID, 1), (EV_ABS, X, 590), (EV_ABS, Y, 400), SYN]), []);
        assert_eq!(feed(&mut d, &[(EV_ABS, X, 300), SYN]), []);
        assert_eq!(feed(&mut d, &lift), []);
        // Far from it, or sliding into it, the finger counts.
        assert_eq!(feed(&mut d, &[(EV_ABS, ID, 2), (EV_ABS, X, 560), (EV_ABS, Y, 400), SYN]), [(2, Down, 399, 560)]);
        assert_eq!(feed(&mut d, &[(EV_ABS, X, 590), SYN]), [(2, Move, 399, 590)]);
        assert_eq!(feed(&mut d, &lift), [(2, Up, 399, 590)]);
        // Without spots (every other model), the same touch counts.
        d.map.cold_spots = &[];
        assert_eq!(feed(&mut d, &[(EV_ABS, ID, 3), (EV_ABS, X, 590), SYN]), [(3, Down, 399, 590)]);
    }

    #[test]
    fn unseeded_slot_waits_for_both_axes_before_reporting() {
        // Kernels before 3.6 lack EVIOCGMTSLOTS: if the first tap omits an
        // unchanged axis, don't fire a phantom tap at 0 on that axis.
        let mut d = decoder(Protocol::MtB);
        assert_eq!(feed(&mut d, &[(EV_ABS, ID, 1), (EV_ABS, Y, 200), SYN]), []);
        assert_eq!(feed(&mut d, &[(EV_ABS, ID, -1), SYN]), []);
        // Once the missing axis arrives, the finger reports normally.
        assert_eq!(feed(&mut d, &[(EV_ABS, ID, 2), (EV_ABS, X, 150), SYN]), [(2, Down, 150, 200)]);
        assert_eq!(feed(&mut d, &[(EV_ABS, ID, -1), SYN]), [(2, Up, 150, 200)]);
    }

    #[test]
    fn scales_clamps_and_handles_degenerate_axis_ranges() {
        // Normal scaling across a typical touch axis range.
        assert_eq!(scale_axis(0, (0, 4095), 1236), 0);
        assert_eq!(scale_axis(4095, (0, 4095), 1236), 1235);
        assert_eq!(scale_axis(500, (0, 1000), 101), 50);
        assert_eq!(scale_axis(250, (100, 400), 301), 150);

        // Out-of-range values clamp cleanly to the screen bounds.
        assert_eq!(scale_axis(-50, (0, 1000), 101), 0);
        assert_eq!(scale_axis(2000, (0, 1000), 101), 100);

        // Degenerate/inverted ranges, empty screen, and extreme i32 bounds never panic or overflow.
        assert_eq!(scale_axis(10, (100, 100), 1000), 0);
        assert_eq!(scale_axis(10, (100, 50), 1000), 0);
        assert_eq!(scale_axis(500, (0, 1000), 0), 0);
        assert_eq!(scale_axis(500, (0, 1000), 1), 0);
        assert_eq!(scale_axis(0, (i32::MIN, i32::MAX), 1001), 500);
        assert_eq!(scale_axis(i32::MAX, (i32::MIN, i32::MAX), 1001), 1000);
        assert_eq!(scale_axis(i32::MIN, (i32::MIN, i32::MAX), 1001), 0);
    }
}
