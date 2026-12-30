//! systemd's timer units (`<name>.timer`), for the Hearth Store's checks, backups and the rest: OnCalendar, OnBootSec,
//! OnStartupSec, OnUnitActiveSec, Persistent and RandomizedDelaySec.

use crate::units;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Timer {
    pub unit: String,
    pub active: bool,
    pub persistent: bool,
    /// Seconds after start (the PC's or the session's), once.
    after_start: Vec<u64>,
    /// Seconds after it last ran.
    after_run: Vec<u64>,
    calendar: Vec<Calendar>,
    delay: u64,
    /// When it last ran, and when it's next (seconds since 1970).
    pub last: u64,
    pub next: Option<u64>,
    /// It ran since this manager started.
    pub ran: bool,
}

/// A local date and time: (year, month 1-12, day 1-31, hour, minute, second, weekday with Monday 0).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Local {
    pub date: (i64, u32, u32),
    pub time: (u32, u32, u32),
    pub weekday: u32,
}

/// The PC's own local time for a moment.
#[allow(deprecated)] // musl's time_t is 64-bit already
pub fn local(unix: u64) -> Local {
    let t = unix as libc::time_t;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    unsafe { libc::localtime_r(&t, &mut tm) };
    Local { date: (tm.tm_year as i64 + 1900, tm.tm_mon as u32 + 1, tm.tm_mday as u32), time: (tm.tm_hour as u32, tm.tm_min as u32, tm.tm_sec as u32), weekday: (tm.tm_wday as u32 + 6) % 7 }
}

/// One OnCalendar= line. Each part is the values it allows; empty: any.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Calendar {
    weekdays: Vec<u32>,
    years: Vec<u32>,
    months: Vec<u32>,
    days: Vec<u32>,
    hours: Vec<u32>,
    minutes: Vec<u32>,
    seconds: Vec<u32>,
}

const DAYS: [&str; 7] = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"];

fn values(text: &str, low: u32, high: u32) -> Result<Vec<u32>, String> {
    if text == "*" {
        return Ok(vec![]);
    }
    let bad = || format!("\"{text}\" isn't a time part");
    let mut v = Vec::new();
    for p in text.split(',') {
        let (range, step) = match p.split_once('/') {
            Some((r, s)) => (r, Some(s.parse::<u32>().map_err(|_| bad())?.max(1))),
            None => (p, None),
        };
        let num = |s: &str| s.split('.').next().unwrap_or("").parse::<u32>().map_err(|_| bad());
        let (a, b) = match range.split_once("..") {
            Some((a, b)) => (num(a)?, num(b)?),
            None if range == "*" => (low, high),
            None => (num(range)?, if step.is_some() { high } else { num(range)? }),
        };
        v.extend((a..=b.min(high)).step_by(step.unwrap_or(1) as usize));
    }
    Ok(v)
}

pub fn calendar(text: &str) -> Result<Calendar, String> {
    let whole = match text.trim() {
        "minutely" => "*-*-* *:*:00",
        "hourly" => "*-*-* *:00:00",
        "daily" | "midnight" => "*-*-* 00:00:00",
        "weekly" => "Mon *-*-* 00:00:00",
        "monthly" => "*-*-01 00:00:00",
        "yearly" | "annually" => "*-01-01 00:00:00",
        "quarterly" => "*-01,04,07,10-01 00:00:00",
        t => t,
    };
    let mut c = Calendar { hours: vec![0], minutes: vec![0], seconds: vec![0], ..Default::default() };
    for part in whole.split_whitespace() {
        if part.starts_with(|ch: char| ch.is_alphabetic()) {
            if matches!(part, "UTC") {
                return Err("times in UTC aren't read here".into());
            }
            for w in part.split(',') {
                let day = |s: &str| DAYS.iter().position(|d| s.to_lowercase().starts_with(d)).ok_or(format!("\"{s}\" isn't a weekday"));
                match w.split_once("..") {
                    Some((a, b)) => {
                        let (a, b) = (day(a)?, day(b)?);
                        let mut i = a;
                        loop {
                            c.weekdays.push(i as u32);
                            if i == b {
                                break;
                            }
                            i = (i + 1) % 7;
                        }
                    }
                    None => c.weekdays.push(day(w)? as u32),
                }
            }
        } else if part.contains(':') {
            let v: Vec<&str> = part.split(':').collect();
            c.hours = values(v[0], 0, 23)?;
            c.minutes = values(v[1], 0, 59)?;
            c.seconds = if v.len() > 2 { values(v[2], 0, 59)? } else { vec![0] };
        } else {
            let v: Vec<&str> = part.split('-').collect();
            let (y, m, d) = match v.as_slice() {
                [y, m, d] => (*y, *m, *d),
                [m, d] => ("*", *m, *d),
                _ => return Err(format!("\"{part}\" isn't a date")),
            };
            c.years = values(y, 1970, 2199)?;
            c.months = values(m, 1, 12)?;
            c.days = values(d, 1, 31)?;
        }
    }
    Ok(c)
}

impl Calendar {
    fn day(&self, l: &Local) -> bool {
        let ok = |v: &Vec<u32>, x: u32| v.is_empty() || v.contains(&x);
        ok(&self.years, l.date.0 as u32) && ok(&self.months, l.date.1) && ok(&self.days, l.date.2) && ok(&self.weekdays, l.weekday)
    }
    /// The first moment after `from` (seconds since 1970) that fits, within two years.
    pub fn next(&self, from: u64, local: &dyn Fn(u64) -> Local) -> Option<u64> {
        let ok = |v: &Vec<u32>, x: u32| v.is_empty() || v.contains(&x);
        let mut t = from + 1;
        let end = from + 2 * 366 * 86400;
        while t < end {
            let l = local(t);
            let (h, m, s) = l.time;
            if !self.day(&l) {
                // to the next midnight (an hour less where the clocks change: it looks again)
                t += (86400 - (h * 3600 + m * 60 + s) as u64).clamp(1, 86400);
            } else if !ok(&self.hours, h) {
                t += (3600 - m * 60 - s) as u64;
            } else if !ok(&self.minutes, m) {
                t += (60 - s) as u64;
            } else if !ok(&self.seconds, s) {
                t += 1;
            } else {
                return Some(t);
            }
        }
        None
    }
}

pub fn parse(name: &str, text: &str) -> Result<Timer, String> {
    let sec = units::sections(text);
    let secs = |k: &str| -> Vec<u64> { sec.all("Timer", k).iter().filter_map(|v| units::span(v)).map(|d| d.as_secs()).collect() };
    let mut t = Timer { unit: sec.one("Timer", "Unit").unwrap_or_else(|| format!("{}.service", name.trim_end_matches(".timer"))), ..Default::default() };
    t.after_start = secs("OnBootSec");
    t.after_start.extend(secs("OnStartupSec"));
    t.after_start.extend(secs("OnActiveSec"));
    t.after_run = secs("OnUnitActiveSec");
    t.after_run.extend(secs("OnUnitInactiveSec"));
    for c in sec.all("Timer", "OnCalendar") {
        t.calendar.push(calendar(&c).map_err(|e| format!("{name}: OnCalendar={c}: {e}"))?);
    }
    t.persistent = matches!(sec.one("Timer", "Persistent").as_deref(), Some("true" | "yes" | "1"));
    t.delay = secs("RandomizedDelaySec").first().copied().unwrap_or(0);
    if t.after_start.is_empty() && t.after_run.is_empty() && t.calendar.is_empty() {
        return Err(format!("{name}: it says no time to run at"));
    }
    Ok(t)
}

impl Timer {
    /// Whether it comes round more than once an hour: then that it did is nothing to write down each time.
    pub fn often(&self) -> bool {
        self.after_run.iter().any(|s| *s < 3600)
    }

    /// Works out when it's next. `up`: seconds since this manager started.
    pub fn plan(&mut self, now: u64, up: u64, local: &dyn Fn(u64) -> Local) {
        let begun = now.saturating_sub(up);
        let mut best: Option<u64> = None;
        let mut take = |t: u64| best = Some(best.map_or(t, |b: u64| b.min(t)));
        if !self.ran {
            for s in &self.after_start {
                take((begun + s).max(now));
            }
        }
        for s in &self.after_run {
            if self.ran {
                take(self.last + s);
            } else if self.after_start.is_empty() && self.calendar.is_empty() {
                take(now + s);
            }
        }
        for c in &self.calendar {
            // One missed while the PC was off runs soon after it starts (Persistent=true).
            let from = if self.persistent && self.last > 0 { self.last.min(now) } else { now };
            if let Some(t) = c.next(from, local) {
                take(if t <= now { now + 30 } else { t });
            }
        }
        // The same delay each time for the same moment, so asking again doesn't move it.
        self.next = best.map(|b| if self.delay > 0 { b + (b.wrapping_mul(2654435761) >> 7) % (self.delay + 1) } else { b });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// UTC, so the tests don't depend on where they run.
    fn utc(t: u64) -> Local {
        let days = (t / 86400) as i64;
        let s = (t % 86400) as u32;
        // civil from days (Howard Hinnant)
        let z = days + 719468;
        let era = z.div_euclid(146097);
        let doe = z.rem_euclid(146097);
        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
        let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
        Local { date: (yoe + era * 400 + i64::from(m <= 2), m, d), time: (s / 3600, s / 60 % 60, s % 60), weekday: ((days + 3).rem_euclid(7)) as u32 }
    }
    // Wednesday, December 23, 2026, 12:00:00 UTC
    const NOW: u64 = 1798027200;

    #[test]
    fn calendars() {
        assert_eq!(utc(NOW), Local { date: (2026, 12, 23), time: (12, 0, 0), weekday: 2 });
        let next = |c: &str| calendar(c).unwrap().next(NOW, &utc).unwrap() - NOW;
        assert_eq!(next("hourly"), 3600);
        assert_eq!(next("daily"), 12 * 3600);
        assert_eq!(next("weekly"), 4 * 86400 + 12 * 3600);
        assert_eq!(next("*-*-* 03:30:00"), 15 * 3600 + 1800);
        assert_eq!(next("*:0/15"), 900);
        assert_eq!(next("Sat..Sun 12:00"), 3 * 86400);
        assert_eq!(next("*-01-01"), 8 * 86400 + 12 * 3600);
        assert!(calendar("whenever").is_err());
        assert!(calendar("25x:00").is_err());
    }

    #[test]
    fn timers_plan_their_next_time() {
        let mut t = parse("a.timer", "[Timer]\nOnBootSec=5min\nOnUnitActiveSec=1h\n").unwrap();
        assert_eq!(t.unit, "a.service");
        t.plan(NOW, 60, &utc);
        assert_eq!(t.next, Some(NOW + 240));
        t.ran = true;
        t.last = NOW;
        t.plan(NOW, 60, &utc);
        assert_eq!(t.next, Some(NOW + 3600));
        // Missed while it was off: soon after starting.
        let mut p = parse("b.timer", "[Timer]\nOnCalendar=daily\nPersistent=true\nUnit=c.service\n").unwrap();
        p.last = NOW - 3 * 86400;
        p.plan(NOW, 5, &utc);
        assert_eq!((p.next, p.unit.as_str()), (Some(NOW + 30), "c.service"));
        assert!(parse("c.timer", "[Timer]\nPersistent=true\n").is_err());
    }
}
