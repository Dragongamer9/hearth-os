//! The log asked for the way journalctl asks (hearth-ctl): which start, since when, how serious, whose, which part. So the Logs app, Send logs
//! and every helper that asks journalctl have times and earlier starts.

use crate::line::{read, Level, Line};
use crate::read::{moment, text};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// One start of the PC, by what the log has of it. `index`: 0 is this one, -1 the one before.
#[derive(Debug, Clone, PartialEq)]
pub struct Start {
    pub index: i64,
    pub id: String,
    /// In ms since 1970.
    pub first: u64,
    pub last: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Rec {
    pub at: u64,
    pub level: Level,
    pub part: String,
    pub pid: u32,
    pub uid: u32,
    pub words: String,
}

#[derive(Debug, Clone, Default)]
pub struct Asked {
    /// None: every start.
    pub start: Option<i64>,
    /// Seconds since 1970; 0: no limit.
    pub since: u64,
    pub until: u64,
    /// As journalctl counts: 0 the worst, 7 everything.
    pub most: Option<u8>,
    pub parts: Vec<String>,
    /// These services: what they say, and what the service manager says of them.
    pub units: Vec<String>,
    /// Only this account's.
    pub uid: Option<u32>,
    pub grep: String,
    /// The newest so many.
    pub lines: usize,
}

pub fn priority(l: Level) -> u8 {
    match l {
        Level::Crash => 2,
        Level::Error => 3,
        Level::Warn => 4,
        Level::Info => 6,
    }
}

fn all(base: &Path) -> Vec<(u32, u32, PathBuf)> {
    let mut v = crate::keep::pieces(base);
    v.dedup_by_key(|x| (x.0, x.1));
    v
}

fn time(l: &str) -> Option<u64> {
    read(l).and_then(|r| moment(r.when))
}

/// The starts there's something of, the oldest first (the newest `most` of them).
pub fn starts(base: &Path, most: usize) -> Vec<Start> {
    let p = all(base);
    let mut n: Vec<u32> = p.iter().map(|x| x.0).collect();
    n.dedup();
    let newest = n.len() as i64 - 1;
    n.iter().enumerate().skip(n.len().saturating_sub(most)).filter_map(|(i, s)| {
        let mine: Vec<&PathBuf> = p.iter().filter(|x| x.0 == *s).map(|x| &x.2).collect();
        let (a, b) = (text(mine.first()?), text(mine.last()?));
        Some(Start { index: i as i64 - newest, id: format!("{s:032x}"), first: a.lines().find_map(time)?, last: b.lines().rev().find_map(time)? })
    }).collect()
}

impl Asked {
    fn wants(&self, r: &Line, at: u64) -> bool {
        // (by the name it has now or had before)
        let part = |n: &str| r.part == crate::names::new(n.trim_end_matches(".service"));
        // ("services" is the service manager: "started wifi (process 12)", "wifi stopped (…)")
        let about = |n: &str| r.part == "services" && r.what.split([' ', ':']).any(|w| w == n.trim_end_matches(".service"));
        self.most.is_none_or(|m| priority(r.level) <= m)
            && (self.since == 0 || at / 1000 >= self.since)
            && (self.until == 0 || at / 1000 <= self.until)
            && self.uid.is_none_or(|u| r.uid == u)
            && (self.parts.is_empty() || self.parts.iter().any(|p| part(p)))
            && (self.units.is_empty() || self.units.iter().any(|u| part(u) || about(u)))
            && (self.grep.is_empty() || r.what.to_lowercase().contains(&self.grep) || r.ended.to_lowercase().contains(&self.grep))
    }

    /// The pieces to look in, the newest first. None: nothing is left of that start.
    fn pieces(&self, base: &Path) -> Option<Vec<PathBuf>> {
        let p = all(base);
        let mut n: Vec<u32> = p.iter().map(|x| x.0).collect();
        n.dedup();
        let one = match self.start {
            Some(i) => Some(*n.get(usize::try_from(n.len() as i64 - 1 + i).ok()?)?),
            None => None,
        };
        Some(p.into_iter().rev().filter(|x| one.is_none_or(|s| s == x.0)).map(|x| x.2).collect())
    }
}

/// What was asked for, the oldest first. None: nothing is left of the start that was asked for.
pub fn find(base: &Path, a: &Asked) -> Option<Vec<Rec>> {
    let mut out: Vec<Rec> = Vec::new();
    for p in a.pieces(base)? {
        let t = text(&p);
        let mut oldest = u64::MAX;
        for l in t.lines().rev() {
            let Some((r, at)) = read(l).and_then(|r| moment(r.when).map(|at| (r, at))) else { continue };
            oldest = oldest.min(at);
            if a.wants(&r, at) {
                out.push(Rec { at, level: r.level, part: r.part.to_string(), pid: r.pid, uid: r.uid, words: r.words() });
                if out.len() >= a.lines {
                    break;
                }
            }
        }
        // (a clock that was put right makes a piece older than it is: a day more is looked at)
        if out.len() >= a.lines || (a.since > 0 && oldest / 1000 + 86400 < a.since) {
            break;
        }
    }
    out.reverse();
    Some(out)
}

/// Which parts said something.
pub fn parts(base: &Path, a: &Asked) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for p in a.pieces(base).unwrap_or_default() {
        for r in text(&p).lines().filter_map(read).filter(|r| a.wants(r, u64::MAX)) {
            if !out.contains(&*r.part) {
                out.insert(r.part.to_string());
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::line::Event;

    #[test]
    fn asked_as_journalctl_is() {
        let d = std::env::temp_dir().join(format!("hearth-log-journal-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let line = |at: u64, part: &str, uid, level, what: &str| Event { at, uid, pid: 7, ..Event::new(part, level, what) }.line() + "\n";
        let t = 1_798_000_000_000u64;
        std::fs::write(d.join("00004-001.log"), line(t, "kernel", 0, Level::Error, "an old fault") + &line(t + 5000, "wifi", 0, Level::Info, "joined")).unwrap();
        std::fs::write(d.join("00006-001.log"), line(t + 100_000, "services", 0, Level::Info, "started wifi (process 12)") + "half\n" + &line(t + 101_000, "wifi", 0, Level::Warn, "failed to join")).unwrap();
        std::fs::write(d.join("00006-002.log"), line(t + 200_000, "mantel", 1000, Level::Info, "a notice")).unwrap();
        let s = starts(&d, 50);
        assert_eq!(s.iter().map(|x| (x.index, x.first, x.last)).collect::<Vec<_>>(), [(-1, t, t + 5000), (0, t + 100_000, t + 200_000)]);
        assert_eq!(s[1].id.len(), 32);
        let ask = |a: Asked| find(&d, &Asked { lines: if a.lines == 0 { 100 } else { a.lines }, ..a }).map(|v| v.into_iter().map(|r| r.words).collect::<Vec<_>>());
        assert_eq!(ask(Asked::default()).unwrap().len(), 5);
        assert_eq!(ask(Asked { start: Some(-1), ..Default::default() }).unwrap(), ["an old fault", "joined"]);
        assert_eq!(ask(Asked { start: Some(-2), ..Default::default() }), None);
        assert_eq!(ask(Asked { units: vec!["wifi.service".into()], start: Some(0), ..Default::default() }).unwrap(), ["started wifi (process 12)", "failed to join"]);
        assert_eq!(ask(Asked { most: Some(3), ..Default::default() }).unwrap(), ["an old fault"]);
        assert_eq!(ask(Asked { uid: Some(1000), ..Default::default() }).unwrap(), ["a notice"]);
        assert_eq!(ask(Asked { since: t / 1000 + 101, ..Default::default() }).unwrap(), ["failed to join", "a notice"]);
        assert_eq!(ask(Asked { lines: 1, ..Default::default() }).unwrap(), ["a notice"]);
        assert_eq!(ask(Asked { grep: "join".into(), parts: vec!["wifi".into()], ..Default::default() }).unwrap(), ["joined", "failed to join"]);
        // a line from before, and either name for it
        std::fs::write(d.join("00006-003.log"), line(t + 300_000, "hearth-sys", 0, Level::Info, "new") + &line(t + 300_001, "hearth-sys", 0, Level::Info, "old").replace("brackhorn-sys", "hearth-sys")).unwrap();
        for n in ["hearth-sys", "brackhorn-sys.service"] {
            assert_eq!(ask(Asked { parts: vec![n.into()], ..Default::default() }).unwrap(), ["new", "old"]);
        }
        assert!(find(&d, &Asked { lines: 1, ..Default::default() }).unwrap()[0].part == "brackhorn-sys");
        std::fs::remove_file(d.join("00006-003.log")).unwrap();
        assert_eq!(parts(&d, &Asked { start: Some(0), ..Default::default() }).into_iter().collect::<Vec<_>>(), ["mantel", "services", "wifi"]);
        std::fs::remove_dir_all(&d).unwrap();
        assert!(starts(&d, 5).is_empty());
    }
}
