//! Dates and times in words, in local time (libc's localtime_r; no time-zone database is carried).

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const LONG_MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tm {
    pub year: i32,
    /// 0-11
    pub mon: usize,
    pub day: i32,
    pub hour: i32,
    pub min: i32,
    pub sec: i32,
    /// 0 = Sunday
    pub wday: usize,
}

pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

pub fn local(ts: i64) -> Tm {
    unsafe {
        let t: libc::time_t = ts as libc::time_t;
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&t, &mut tm);
        Tm {
            year: tm.tm_year + 1900,
            mon: tm.tm_mon.clamp(0, 11) as usize,
            day: tm.tm_mday,
            hour: tm.tm_hour,
            min: tm.tm_min,
            sec: tm.tm_sec,
            wday: tm.tm_wday.clamp(0, 6) as usize,
        }
    }
}

fn same_day(a: Tm, b: Tm) -> bool {
    a.year == b.year && a.mon == b.mon && a.day == b.day
}

/// The person's 24-hour clock (Settings › Date & time, desktop.json `clock24`), looked at again every 2 seconds.
fn clock24() -> bool {
    use std::sync::Mutex;
    use std::time::{Duration, Instant};
    static SEEN: Mutex<Option<(Instant, bool)>> = Mutex::new(None);
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, on)) = seen.filter(|(at, _)| at.elapsed() < Duration::from_secs(2)) {
        return on;
    }
    let on = std::fs::read(crate::theme::desktop_json()).ok().map(|b| wants24(&b)).unwrap_or(false);
    *seen = Some((Instant::now(), on));
    on
}

fn wants24(desktop: &[u8]) -> bool {
    serde_json::from_slice::<serde_json::Value>(desktop).ok().and_then(|v| v.get("clock24")?.as_bool()).unwrap_or(false)
}

/// 3:42 PM, or 15:42 with the 24-hour clock
pub fn clock(ts: i64) -> String {
    let t = local(ts);
    clock_at(t.hour, t.min)
}

/// The same for an hour (0-23) and a minute that are known already.
pub fn clock_at(hour: i32, min: i32) -> String {
    clock_as(hour, min, clock24())
}

fn clock_as(hour: i32, min: i32, h24: bool) -> String {
    if h24 {
        return format!("{hour:02}:{min:02}");
    }
    let h = if hour % 12 == 0 { 12 } else { hour % 12 };
    format!("{}:{:02} {}", h, min, if hour < 12 { "AM" } else { "PM" })
}

/// Nov 12
pub fn day(ts: i64) -> String {
    let t = local(ts);
    format!("{} {}", MONTHS[t.mon], t.day)
}

/// Today, 3:42 PM · Yesterday, 9:10 AM · Nov 12, 3:42 PM
pub fn when(ts: i64) -> String {
    if ts <= 0 {
        return String::new();
    }
    let t = local(ts);
    let n = local(now());
    let y = local(now() - 86_400);
    let d = if same_day(t, n) {
        "Today".to_string()
    } else if same_day(t, y) {
        "Yesterday".to_string()
    } else {
        day(ts)
    };
    format!("{d}, {}", clock(ts))
}

/// Wednesday, November 18, 2026 at 3:42 PM
pub fn long(ts: i64) -> String {
    let t = local(ts);
    format!("{}, {} {}, {} at {}", DAYS[t.wday], LONG_MONTHS[t.mon], t.day, t.year, clock(ts))
}

/// "2026-11-18" → (2026, 10, 18)
pub fn parse_date(s: &str) -> Option<(i32, usize, i32)> {
    let mut it = s.split('-');
    let y = it.next()?.parse().ok()?;
    let m: usize = it.next()?.parse().ok()?;
    let d = it.next()?.parse().ok()?;
    if !(1..=12).contains(&m) {
        return None;
    }
    Some((y, m - 1, d))
}

pub fn month(m: usize) -> &'static str {
    MONTHS[m.min(11)]
}

/// A duration in words: 1:02:03 (CPU time), 12 s, 3 min.
pub fn hms(secs: f64) -> String {
    let s = secs.max(0.0) as u64;
    format!("{}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn twelve_and_twenty_four_hours() {
        assert_eq!(clock_as(0, 38, false), "12:38 AM");
        assert_eq!(clock_as(12, 5, false), "12:05 PM");
        assert_eq!(clock_as(21, 40, false), "9:40 PM");
        assert_eq!(clock_as(0, 38, true), "00:38");
        assert_eq!(clock_as(21, 40, true), "21:40");
    }

    #[test]
    fn the_setting_or_12_hours() {
        assert!(wants24(br#"{"clock24": true}"#));
        assert!(!wants24(br#"{"clock24": false}"#) && !wants24(b"{}") && !wants24(b"{ broken"));
    }
}
