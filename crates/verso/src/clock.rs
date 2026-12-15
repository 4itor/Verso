//! Local wall-clock time for the reader's clock items and Settings.
//!
//! The C library reads the time zone from `TZ` or `/etc/localtime`. On the
//! Kindle `/etc/localtime` links to `/var/local/system/tz`, which the Kindle's
//! time zone setting writes (measured). The zone is read once, so a change
//! made while Verso runs shows after the next start.
//!
//! That file is TZif with an empty POSIX footer. glibc then keeps the last
//! transition's offset; musl applies the footer after the last transition,
//! so a static musl build would show UTC. On musl, such a file is read here
//! (`Zone`) and every conversion goes through `local_tm`.

// `libc` marks `time_t` deprecated on 32-bit musl while its `time`,
// `gmtime_r` and `localtime_r` bindings still take it.
#[allow(deprecated)]
pub(crate) type TimeT = libc::time_t;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocalTime {
    pub hour: u8,
    pub minute: u8,
}
impl LocalTime {
    pub fn now() -> Option<Self> {
        // SAFETY: time(NULL) only returns the current time.
        let tm = local_tm(unsafe { libc::time(std::ptr::null_mut()) })?;
        Some(Self { hour: tm.tm_hour.clamp(0, 23) as u8, minute: tm.tm_min.clamp(0, 59) as u8 })
    }
    /// `14:41`, `09:05`.
    pub fn h24(self) -> String {
        format!("{:02}:{:02}", self.hour, self.minute)
    }
    /// `2:41 PM`, `12:05 AM`, worded by `l10n`.
    pub fn h12(self, l10n: crate::i18n::L10n) -> String {
        let hour = match self.hour % 12 {
            0 => 12,
            h => h,
        };
        let time = format!("{hour}:{:02}", self.minute);
        l10n.fmt(if self.hour < 12 { "clock-am" } else { "clock-pm" }, &[("time", time.into())])
    }
}

/// A moment in local time, for saying when something happened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocalDateTime {
    pub year: i32,
    /// 1–12.
    pub month: u8,
    pub day: u8,
    pub time: LocalTime,
    pub second: u8,
}
impl LocalDateTime {
    pub fn now() -> Option<Self> {
        let unix = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
        Self::at(unix)
    }
    /// `unix` seconds in the local time zone.
    pub fn at(unix: u64) -> Option<Self> {
        let tm = local_tm(TimeT::try_from(unix).ok()?)?;
        Some(Self {
            year: tm.tm_year + 1900,
            month: (tm.tm_mon + 1).clamp(1, 12) as u8,
            day: tm.tm_mday.clamp(1, 31) as u8,
            time: LocalTime { hour: tm.tm_hour.clamp(0, 23) as u8, minute: tm.tm_min.clamp(0, 59) as u8 },
            second: tm.tm_sec.clamp(0, 59) as u8,
        })
    }
    /// `2026-11-15 03:08:00`, matching KOReader's local timestamp format.
    pub fn timestamp(self) -> String {
        format!(
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
            self.year, self.month, self.day, self.time.hour, self.time.minute, self.second
        )
    }
    /// `2026-11-15 03-08-00`: a timestamp for a file name, since FAT can't
    /// store the colons in `timestamp()`.
    pub fn file_stamp(self) -> String {
        format!(
            "{:04}-{:02}-{:02} {:02}-{:02}-{:02}",
            self.year, self.month, self.day, self.time.hour, self.time.minute, self.second
        )
    }
    pub fn days(self) -> i64 {
        days_from_civil(self.year, self.month, self.day)
    }
    /// The start of a KOReader date, `2026-11-23`, in the local time zone:
    /// Unix seconds at local midnight. None for anything else, including
    /// dates that don't exist.
    pub fn midnight(date: &str) -> Option<u64> {
        let mut parts = date.split('-');
        let year: i32 = parts.next()?.parse().ok()?;
        let month: i32 = parts.next()?.parse().ok()?;
        let day: i32 = parts.next()?.parse().ok()?;
        if parts.next().is_some() || !(1970..=9999).contains(&year) {
            return None;
        }
        local_unix(year, u8::try_from(month).ok()?, u8::try_from(day).ok()?, 0, 0, 0)
    }
}

/// Unix seconds for a local date-time, or None when the date or time is
/// impossible (31 February, 24:00).
fn local_unix(year: i32, month: u8, day: u8, hour: u8, minute: u8, second: u8) -> Option<u64> {
    if !(1970..=9999).contains(&year)
        || !(1..=12).contains(&month)
        || !(1..=days_in_month(year, month)).contains(&day)
        || hour >= 24
        || minute >= 60
        || second >= 60
    {
        return None;
    }
    #[cfg(target_env = "musl")]
    if let Some(zone) = Zone::system() {
        let utc = days_from_civil(year, month, day) * 86_400
            + i64::from(hour) * 3_600
            + i64::from(minute) * 60
            + i64::from(second);
        // The offset at the local moment, not at UTC midnight.
        let t = utc - i64::from(zone.offset(utc - i64::from(zone.offset(utc))));
        return u64::try_from(t).ok();
    }
    // SAFETY: mktime only reads and normalizes the tm we pass.
    unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        tm.tm_year = year - 1900;
        tm.tm_mon = i32::from(month) - 1;
        tm.tm_mday = i32::from(day);
        tm.tm_hour = i32::from(hour);
        tm.tm_min = i32::from(minute);
        tm.tm_sec = i32::from(second);
        tm.tm_isdst = -1;
        let t = libc::mktime(&mut tm);
        // Only the date is compared: where clocks go forward at midnight,
        // mktime moves the missing hour and the day is still the one asked for.
        let same = tm.tm_year == year - 1900 && tm.tm_mon == i32::from(month) - 1 && tm.tm_mday == i32::from(day);
        (same && t >= 0).then_some(t as u64)
    }
}

/// `t` in the local time zone.
fn local_tm(t: TimeT) -> Option<libc::tm> {
    // SAFETY: localtime_r and gmtime_r only write the tm we pass; null means failure.
    unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        #[cfg(target_env = "musl")]
        if let Some(zone) = Zone::system() {
            let t = t.checked_add(TimeT::from(zone.offset(i64::from(t))))?;
            return (!libc::gmtime_r(&t, &mut tm).is_null()).then_some(tm);
        }
        (!libc::localtime_r(&t, &mut tm).is_null()).then_some(tm)
    }
}

/// UTC offsets from a TZif file (RFC 8536) that has no POSIX footer: the
/// offset of the last transition at or before a moment, else of type 0.
#[cfg_attr(not(target_env = "musl"), allow(dead_code))]
struct Zone {
    /// Transition times, ascending, with the index into `offsets`.
    transitions: Vec<(i64, usize)>,
    offsets: Vec<i32>,
}
#[cfg_attr(not(target_env = "musl"), allow(dead_code))]
impl Zone {
    /// The system zone when the C library would get it wrong: `TZ` unset and
    /// `/etc/localtime` footerless. Read once.
    fn system() -> Option<&'static Zone> {
        static ZONE: std::sync::OnceLock<Option<Zone>> = std::sync::OnceLock::new();
        ZONE.get_or_init(|| {
            if std::env::var_os("TZ").is_some() {
                return None;
            }
            Zone::footerless(&std::fs::read("/etc/localtime").ok()?)
        })
        .as_ref()
    }

    /// None unless `data` is TZif whose footer is missing (version 1) or
    /// empty; the C library handles a footer correctly.
    fn footerless(data: &[u8]) -> Option<Zone> {
        fn counts(d: &[u8]) -> Option<(u8, [usize; 6])> {
            (d.get(..4)? == b"TZif").then_some(())?;
            let mut c = [0; 6];
            for (i, n) in c.iter_mut().enumerate() {
                *n = u32::from_be_bytes(d.get(20 + 4 * i..24 + 4 * i)?.try_into().ok()?) as usize;
            }
            Some((d[4], c))
        }
        // isutcnt, isstdcnt, leapcnt, timecnt, typecnt, charcnt.
        let len =
            |c: [usize; 6], time: usize| 44 + c[3] * (time + 1) + c[4] * 6 + c[5] + c[2] * (time + 4) + c[1] + c[0];
        let (version, c) = counts(data)?;
        let (body, c, time) = if version >= b'2' {
            let second = data.get(len(c, 4)..)?;
            let (_, c) = counts(second)?;
            let footer = second.get(len(c, 8)..)?;
            footer.iter().all(|&b| b == b'\n').then_some(())?;
            (second, c, 8)
        } else {
            (data, c, 4)
        };
        let body = body.get(44..len(c, time))?;
        let (times, rest) = body.split_at(c[3] * time);
        let (indices, rest) = rest.split_at(c[3]);
        let offsets: Vec<i32> =
            rest[..c[4] * 6].as_chunks::<6>().0.iter().map(|t| i32::from_be_bytes([t[0], t[1], t[2], t[3]])).collect();
        let transitions = times
            .chunks_exact(time)
            .zip(indices)
            .map(|(t, &i)| {
                let at = match time {
                    8 => i64::from_be_bytes(t.try_into().ok()?),
                    _ => i64::from(i32::from_be_bytes(t.try_into().ok()?)),
                };
                (usize::from(i) < offsets.len()).then_some((at, usize::from(i)))
            })
            .collect::<Option<Vec<_>>>()?;
        (!offsets.is_empty()).then_some(Zone { transitions, offsets })
    }

    fn offset(&self, t: i64) -> i32 {
        match self.transitions.partition_point(|&(at, _)| at <= t) {
            0 => self.offsets[0],
            i => self.offsets[self.transitions[i - 1].1],
        }
    }
}

/// The local time zone's offset from UTC at `unix`, in seconds.
pub fn utc_offset(unix: u64) -> Option<i32> {
    let t = LocalDateTime::at(unix)?;
    let local =
        t.days() * 86_400 + i64::from(t.time.hour) * 3_600 + i64::from(t.time.minute) * 60 + i64::from(t.second);
    i32::try_from(local - i64::try_from(unix).ok()?).ok()
}

/// Days since 1970-01-01 for a civil calendar date (Howard Hinnant's
/// `days_from_civil`).
pub(crate) fn days_from_civil(year: i32, month: u8, day: u8) -> i64 {
    let (m, d) = (i64::from(month), i64::from(day));
    let y = i64::from(year) - i64::from(m <= 2);
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}

/// The civil date `(year, month, day)` of a count of days since 1970-01-01
/// (Howard Hinnant's `civil_from_days`).
pub(crate) fn civil_from_days(days: i64) -> (i32, u8, u8) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u8;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u8;
    ((yoe + era * 400 + i64::from(month <= 2)) as i32, month, day)
}

fn days_in_month(year: i32, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
            if leap { 29 } else { 28 }
        }
        _ => 0,
    }
}

fn digits(s: &str) -> Option<u32> {
    s.bytes().all(|b| b.is_ascii_digit()).then(|| s.parse().ok()).flatten()
}

/// Parses `YYYY-MM-DD HH:MM:SS UTC` to Unix seconds. Returns `None` for any
/// other shape or an impossible calendar date.
pub fn parse_utc(text: &str) -> Option<u64> {
    let s = text.strip_suffix(" UTC")?;
    let b = s.as_bytes();
    if b.len() != 19 || b[4] != b'-' || b[7] != b'-' || b[10] != b' ' || b[13] != b':' || b[16] != b':' {
        return None;
    }
    let year = digits(&s[0..4])? as i32;
    let month = digits(&s[5..7])? as u8;
    let day = digits(&s[8..10])? as u8;
    let hour = digits(&s[11..13])? as u8;
    let minute = digits(&s[14..16])? as u8;
    let second = digits(&s[17..19])? as u8;
    if !(1970..=9999).contains(&year)
        || !(1..=12).contains(&month)
        || !(1..=days_in_month(year, month)).contains(&day)
        || hour >= 24
        || minute >= 60
        || second >= 60
    {
        return None;
    }
    let days = days_from_civil(year, month, day);
    u64::try_from(days * 86_400 + i64::from(hour) * 3_600 + i64::from(minute) * 60 + i64::from(second)).ok()
}

/// Parses `YYYY-MM-DD HH:MM:SS` as local time to Unix seconds (KOReader's
/// zone-less timestamps). Returns `None` for any other shape or an
/// impossible date or time.
pub fn parse_local(text: &str) -> Option<u64> {
    let b = text.as_bytes();
    if b.len() != 19 || b[4] != b'-' || b[7] != b'-' || b[10] != b' ' || b[13] != b':' || b[16] != b':' {
        return None;
    }
    let year = digits(&text[0..4])? as i32;
    let month = digits(&text[5..7])? as u8;
    let day = digits(&text[8..10])? as u8;
    let hour = digits(&text[11..13])? as u8;
    let minute = digits(&text[14..16])? as u8;
    let second = digits(&text[17..19])? as u8;
    local_unix(year, month, day, hour, minute, second)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_days_and_reads_local_dates() {
        let at = |year, month, day, hour, minute| LocalDateTime {
            year,
            month,
            day,
            time: LocalTime { hour, minute },
            second: 0,
        };
        assert_eq!(at(1970, 1, 1, 0, 0).days(), 0);
        assert_eq!(at(2000, 3, 1, 0, 0).days(), 11_017);
        for days in [-1, 0, 59, 11_016, 11_017, 20_000, 2_932_896] {
            let (year, month, day) = civil_from_days(days);
            assert_eq!(days_from_civil(year, month, day), days);
        }
        assert_eq!(civil_from_days(11_016), (2000, 2, 29));
        // KOReader's dates, as local midnight.
        let midnight = LocalDateTime::midnight("2026-11-23").unwrap();
        assert_eq!(LocalDateTime::at(midnight), Some(at(2026, 11, 23, 0, 0)));
        assert_eq!(LocalDateTime::at(midnight - 1).map(|t| t.day), Some(22));
        for bad in ["", "2026-11", "2026-02-31", "2026-13-01", "2026-11-23-1", "23 Nov 2026", "1900-01-01"] {
            assert_eq!(LocalDateTime::midnight(bad), None, "{bad}");
        }
        let local = LocalDateTime::at(1_800_000_000).unwrap();
        assert!(local.year == 2027 && local.month == 1, "{local:?}");
    }

    #[test]
    fn parse_local_reads_zone_less_times_and_rejects_impossible_ones() {
        // Round-tripped through local time, so the zone it runs in doesn't matter.
        for text in ["2026-11-20 08:00:00", "2026-01-15 12:30:45", "2027-06-15 23:59:59", "1970-01-01 12:00:00"] {
            let unix = parse_local(text).unwrap();
            assert_eq!(LocalDateTime::at(unix).map(|t| t.timestamp()).as_deref(), Some(text), "{text}");
        }
        for bad in [
            "",
            "2026-11-20",
            "2026-11-20 08:00:00 UTC",
            "2026-02-31 08:00:00",
            "2026-11-20 24:00:00",
            "2026-11-20 08:60:00",
            "2026-11-20 08:00:60",
            "1900-01-01 08:00:00",
            "20 Nov 2026 08:00:00",
        ] {
            assert_eq!(parse_local(bad), None, "{bad}");
        }
    }

    #[test]
    fn formats_both_clocks() {
        let at = |hour, minute| LocalTime { hour, minute };
        let en = crate::i18n::L10n::english();
        assert_eq!(at(14, 41).h24(), "14:41");
        assert_eq!(at(9, 5).h24(), "09:05");
        assert_eq!(at(0, 0).h24(), "00:00");
        assert_eq!(at(14, 41).h12(en), "2:41 PM");
        assert_eq!(at(0, 5).h12(en), "12:05 AM");
        assert_eq!(at(12, 0).h12(en), "12:00 PM");
        assert_eq!(at(11, 59).h12(en), "11:59 AM");
        assert_eq!(at(23, 9).h12(en), "11:09 PM");
    }

    #[test]
    fn the_local_time_is_available() {
        assert!(LocalTime::now().is_some());
    }

    /// TZif v2 like the Kindle's: a version-1 block, then 64-bit
    /// transitions to +5 at 1000 and +4 at 2000 (type 0 is +3), then `footer`.
    fn tzif(footer: &[u8]) -> Vec<u8> {
        let header = |counts: [u32; 6]| {
            let mut h = b"TZif2".to_vec();
            h.resize(20, 0);
            counts.iter().for_each(|c| h.extend(c.to_be_bytes()));
            h
        };
        let mut f = header([0, 0, 0, 0, 1, 1]);
        f.extend([0, 0, 0, 0, 0, 0, 0]);
        f.extend(header([0, 0, 0, 2, 3, 1]));
        f.extend(1000i64.to_be_bytes());
        f.extend(2000i64.to_be_bytes());
        f.extend([1, 2]);
        for offset in [3 * 3600i32, 5 * 3600, 4 * 3600] {
            f.extend(offset.to_be_bytes());
            f.extend([0, 0]);
        }
        f.push(0);
        f.extend(footer);
        f
    }

    #[test]
    fn a_footerless_zone_keeps_the_last_offset() {
        let zone = Zone::footerless(&tzif(b"\n\n")).unwrap();
        let hours: Vec<_> = [0, 1000, 1999, 2000, 4_000_000_000].map(|t| zone.offset(t) / 3600).into();
        assert_eq!(hours, [3, 5, 5, 4, 4]);
        // A real footer is the C library's to apply; garbage is no zone.
        assert!(Zone::footerless(&tzif(b"\n<+04>-4\n")).is_none());
        assert!(Zone::footerless(&tzif(b"\n\n")[..60]).is_none());
    }
}
