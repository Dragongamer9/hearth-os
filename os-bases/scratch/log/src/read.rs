//! Finding things in the log again: for Send logs (what went wrong first, then the last minutes, or the minutes around the time somebody
//! gives, then all of it), and for looking by hand (`hearth-log show`).

use crate::keep::pieces;
use crate::line::{read, Level};
use std::io::Read;
use std::path::Path;

/// A piece's text, packed or not. One that's damaged gives what can be read of it.
pub fn text(p: &Path) -> String {
    let mut b = Vec::new();
    let packed = std::path::PathBuf::from(format!("{}.gz", p.display()));
    // (packed just now, between looking and reading)
    let p = if p.exists() { p } else { packed.as_path() };
    if let Ok(f) = std::fs::File::open(p) {
        // (a packed one that says it's enormous isn't believed)
        let _ = if p.extension().is_some_and(|x| x == "gz") { flate2::read::GzDecoder::new(f).take(64 << 20).read_to_end(&mut b) } else { f.take(64 << 20).read_to_end(&mut b) };
    }
    String::from_utf8_lossy(&b).into_owned()
}

/// "2026-12-29 17:40:03.123 -0600" in ms since 1970.
pub fn moment(when: &str) -> Option<u64> {
    let n = |a: usize, b: usize| when.get(a..b)?.parse::<i64>().ok();
    let (y, mo, d, h, mi, s, ms) = (n(0, 4)?, n(5, 7)?, n(8, 10)?, n(11, 13)?, n(14, 16)?, n(17, 19)?, n(20, 23)?);
    let zone = when.get(24..29).map_or(Some(0), |z| Some((z[1..3].parse::<i64>().ok()? * 60 + z[3..5].parse::<i64>().ok()?) * if z.starts_with('-') { -1 } else { 1 }))?;
    // Days of a date (Howard Hinnant's way).
    let (y2, m2) = if mo <= 2 { (y - 1, mo + 9) } else { (y, mo - 3) };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + (153 * m2 + 2) / 5 + d - 1;
    let days = era * 146097 + doe - 719468;
    u64::try_from(((days * 24 + h) * 60 + mi - zone) * 60_000 + s * 1000 + ms).ok()
}

/// The newest lines, oldest first, up to about `most` bytes, and what start each piece belongs to.
pub fn newest(base: &Path, most: usize) -> Vec<(u32, String)> {
    let (mut out, mut sum) = (Vec::new(), 0);
    let mut all = pieces(base);
    // (one that's being packed is there twice for a moment: once is enough)
    all.dedup_by_key(|x| (x.0, x.1));
    for (start, _, p) in all.into_iter().rev() {
        let t = text(&p);
        sum += t.len();
        out.push((start, t));
        if sum >= most {
            break;
        }
    }
    out.reverse();
    out
}

/// When something happened, by the words of whoever tells of it: "it froze at 9:30 pm", "around 21:30", "10 minutes ago". The last such time before
/// `now` (ms since 1970); `clock`: now's hour and minute here.
pub fn when(words: &str, now: u64, clock: (u32, u32)) -> Option<u64> {
    let t = words.to_ascii_lowercase().replace("a.m.", "am").replace("p.m.", "pm");
    let re = |r: &str| regex_lite::Regex::new(r).ok();
    let ago = |h: u32, m: u32| {
        let back = (clock.0 * 60 + clock.1 + 24 * 60 - (h * 60 + m)) % (24 * 60);
        now.checked_sub(back as u64 * 60_000)
    };
    if let Some(c) = re(r"\b(\d+|an?|half an|a few|few)\s+(min|minute|hour|hr)s?\s+ago\b")?.captures(&t) {
        let n = match &c[1] {
            "half an" => return now.checked_sub(30 * 60_000),
            "a" | "an" => 1,
            "a few" | "few" => 5,
            n => n.parse::<u64>().ok()?,
        };
        return now.checked_sub(n.checked_mul(if c[2].starts_with('h') { 3_600_000 } else { 60_000 })?);
    }
    if let Some(c) = re(r"\b(\d{1,2})(?::(\d{2}))?\s?(am|pm)\b")?.captures(&t) {
        let (h, m) = (c[1].parse::<u32>().ok()?, c.get(2).map_or(Some(0), |m| m.as_str().parse().ok())?);
        return if (1..=12).contains(&h) && m < 60 { ago(h % 12 + if &c[3] == "pm" { 12 } else { 0 }, m) } else { None };
    }
    let c = re(r"\b([01]?\d|2[0-3]):([0-5]\d)\b")?.captures(&t)?;
    let (h, m) = (c[1].parse::<u32>().ok()?, c[2].parse::<u32>().ok()?);
    // "at 9:30": this morning's or last night's, whichever was last
    let one = ago(h, m)?;
    if (1..12).contains(&h) && !c[1].starts_with('0') { Some(one.max(ago(h + 12, m)?)) } else { Some(one) }
}

pub fn now_here() -> (u64, (u32, u32)) {
    let (now, _) = crate::now();
    let tm = unsafe {
        let t = (now / 1000) as libc::time_t;
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&t, &mut tm);
        tm
    };
    (now, (tm.tm_hour as u32, tm.tm_min as u32))
}

fn capped(lines: &[&str], most: usize, newest_kept: bool) -> String {
    let mut sum = 0;
    let fits = |l: &&&str| {
        sum += l.len() + 1;
        sum <= most
    };
    let mut v: Vec<&str> = if newest_kept { lines.iter().rev().take_while(fits).copied().collect() } else { lines.iter().take_while(fits).copied().collect() };
    if newest_kept {
        v.reverse();
    }
    let left = lines.len() - v.len();
    let note = if left > 0 { format!("[… {left} more lines not shown here …]\n") } else { String::new() };
    if newest_kept { note + &v.join("\n") } else { v.join("\n") + "\n" + &note }
}

/// The parts of a report, in the order somebody looking for a fault wants them. `at`: the moment it happened, when that's known. `most`: bytes of the
/// last part, everything.
pub fn report(base: &Path, at: Option<u64>, most: usize) -> Vec<(String, String)> {
    let all = newest(base, 24 << 20);
    let lines: Vec<(u32, &str)> = all.iter().flat_map(|(n, t)| t.lines().map(move |l| (*n, l))).collect();
    if lines.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let near = |a: u64, before: u64, after: u64| -> Vec<&str> {
        let mut on = false;
        lines.iter().filter(|(_, l)| {
            // (a line without a time, half of one after a power cut, goes with the one before it)
            if let Some(m) = read(l).and_then(|r| moment(r.when)) {
                on = m + before >= a && m <= a + after;
            }
            on
        }).map(|x| x.1).collect()
    };
    if let Some(a) = at {
        let v = near(a, 10 * 60_000, 5 * 60_000);
        out.push(("The minutes around the time you gave".to_string(), if v.is_empty() { "Nothing was written then: the PC was off or asleep.".into() } else { capped(&v, 120_000, true) }));
    }
    // What went wrong, the newest first; the start it was in when it isn't this one.
    let this = lines.last().map_or(0, |x| x.0);
    let wrong = |least: Level, most: Level| -> Vec<String> {
        lines.iter().rev().filter(|(_, l)| read(l).is_some_and(|r| r.level >= least && r.level <= most)).map(|(n, l)| if *n == this { l.to_string() } else { format!("({} start{} ago) {l}", this - n, if this - n == 1 { "" } else { "s" }) }).collect()
    };
    let (errors, warnings) = (wrong(Level::Error, Level::Crash), wrong(Level::Warn, Level::Warn));
    let list = |v: &[String], most: usize| capped(&v.iter().map(String::as_str).collect::<Vec<_>>(), most, false);
    out.push(("What went wrong, the newest first".to_string(), if errors.is_empty() { "Nothing in this log is an error.".into() } else { list(&errors, 60_000) }));
    if at.is_none() {
        // (the last line's own time: the log may be read from another PC, or days later)
        if let Some(a) = lines.iter().rev().find_map(|(_, l)| read(l).and_then(|r| moment(r.when))) {
            out.push(("The last minutes".to_string(), capped(&near(a, 10 * 60_000, 0), 90_000, true)));
        }
    }
    if !warnings.is_empty() {
        out.push(("What may be wrong, the newest first".to_string(), list(&warnings, 40_000)));
    }
    out.push(("Hearth log: everything, the newest last".to_string(), capped(&lines.iter().map(|x| x.1).collect::<Vec<_>>(), most, true)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::line::Event;

    #[test]
    fn a_time_in_somebodys_words() {
        let min = 60_000;
        let now = 1_798_000_000_000u64;
        // it's 21:45
        let w = |t: &str| when(t, now, (21, 45)).map(|x| (now - x) / min);
        assert_eq!(w("the screen froze at 9:30 pm"), Some(15));
        assert_eq!(w("froze 21:30"), Some(15));
        assert_eq!(w("it was about 9:30"), Some(15));
        assert_eq!(w("sound stopped at 9 am"), Some(12 * 60 + 45));
        assert_eq!(w("10 minutes ago"), Some(10));
        assert_eq!(w("an hour ago"), Some(60));
        assert_eq!(w("half an hour ago"), Some(30));
        assert_eq!(w("last night 11 p.m."), Some(22 * 60 + 45));
        assert_eq!(w("the 3 games don't start"), None);
        assert_eq!(w(""), None);
    }

    #[test]
    fn a_lines_time_is_understood() {
        let mut e = Event::new("a", Level::Info, "b");
        e.at = 1_798_000_000_123;
        assert_eq!(moment(read(&e.line()).unwrap().when), Some(e.at));
        assert_eq!(moment("1970-01-01 01:00:00.000 +0100"), Some(0));
        assert_eq!(moment("2024-02-29 00:00:00.000 -0600"), Some(1_709_186_400_000));
        assert_eq!(moment("rubbish"), None);
    }

    #[test]
    fn what_went_wrong_comes_first_and_the_time_given_is_found() {
        let d = std::env::temp_dir().join(format!("hearth-log-read-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let line = |at: u64, level, what: &str| Event { at, ..Event::new("part", level, what) }.line() + "\n";
        let t0 = 1_798_000_000_000u64;
        std::fs::write(d.join("00001-001.log"), line(t0, Level::Error, "an old error") + &line(t0 + 1000, Level::Info, "long ago")).unwrap();
        let hour = 3_600_000;
        std::fs::write(d.join("00002-001.log"), line(t0 + 5 * hour, Level::Info, "at five") + "half a li\n" + &line(t0 + 9 * hour, Level::Warn, "a warning") + &line(t0 + 9 * hour, Level::Crash, "the new one")).unwrap();
        let r = report(&d, None, 100_000);
        assert_eq!(r.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), ["What went wrong, the newest first", "The last minutes", "What may be wrong, the newest first", "Hearth log: everything, the newest last"]);
        assert!(r[0].1.find("the new one").unwrap() < r[0].1.find("(1 start ago)").unwrap());
        assert!(r[1].1.contains("the new one") && !r[1].1.contains("at five"));
        assert!(r[3].1.contains("half a li") && r[3].1.contains("long ago"));
        let r = report(&d, Some(t0 + 5 * hour + 60_000), 100_000);
        assert!(r[0].0.starts_with("The minutes around") && r[0].1.contains("at five") && r[0].1.contains("half a li") && !r[0].1.contains("the new one"), "{}", r[0].1);
        assert!(report(&d, Some(t0 + 3 * hour), 1000)[0].1.contains("the PC was off"));
        std::fs::remove_dir_all(&d).unwrap();
        assert!(report(&d, None, 1000).is_empty());
    }
}
