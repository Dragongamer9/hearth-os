//! What starts next, kept on the EFI partition (`\hearth\state` and `\hearth\state.bak`) and read and written by
//! hearth-boot (the boot loader), hearth-init and hearth-update alike.
//!
//! What can be started is an *entry*, a folder in `\hearth`: `a` and `b` are the two system slots as they are, and
//! `g1`, `g2`... are a slot with updates from the Hearth Store on top (hearth-init's layers.rs). The state says:
//!
//! ```text
//! good=g4         the main one: it has started properly before
//! before=a        the one before it: what a main one that stops starting goes back to
//! trying=g5       an update being tried...
//! tries=1         ...with this many starts left
//! failed=g3       an update that didn't start
//! starts=0        starts of the main one that haven't been confirmed yet
//! menu=1          show the start menu next time (Settings' "Restart into the start menu")
//! seq=17          goes up with every write
//! sum=1a2b3c4d    CRC-32 of the lines above it
//! ```
//!
//! **A power cut can't lose it.** Both files are always exactly 512 bytes, one disk sector, and are written over in
//! place, so a write never moves the file or touches the file system's tables. The backup is written first and the
//! main one after it, each with its sum: whichever is whole and newest counts, so one of the two always does.

#![no_std]
extern crate alloc;

use alloc::format;
use alloc::string::{String, ToString};

/// The size of each state file: one disk sector.
pub const SIZE: usize = 512;
/// Starts of the main one that may go unconfirmed before the one before it is started instead.
pub const PATIENCE: u32 = 2;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    pub good: String,
    pub before: Option<String>,
    pub trying: Option<String>,
    pub tries: u32,
    pub failed: Option<String>,
    pub starts: u32,
    pub menu: bool,
    pub seq: u32,
}

/// Whether this can be an entry's name: a, b, or g and a number.
pub fn is_entry(v: &str) -> bool {
    v == "a" || v == "b" || (v.len() >= 2 && v.len() <= 9 && v.starts_with('g') && v[1..].bytes().all(|c| c.is_ascii_digit()))
}

pub fn crc32(data: &[u8]) -> u32 {
    let mut c = !0u32;
    for b in data {
        c ^= *b as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { (c >> 1) ^ 0xEDB8_8320 } else { c >> 1 };
        }
    }
    !c
}

/// Why this one was picked, for the screen and the log.
#[derive(Clone, Debug, PartialEq)]
pub enum Why {
    /// The main one, as usual.
    Main,
    /// An update's try, with this many left after it.
    Try(u32),
    /// An update that was tried didn't start: the main one again.
    FellBack(String),
    /// The main one didn't start this many times: the one before it.
    OneBefore(String),
    /// The main one keeps not starting and there's none before it.
    KeepsFailing,
}

impl State {
    pub fn new(good: &str) -> State {
        State { good: good.into(), ..State::default() }
    }

    /// Reads one copy. None when it's damaged (its sum doesn't fit) or says nothing.
    pub fn parse(text: &str) -> Option<State> {
        let mut s = State::default();
        let (mut summed, mut at) = (false, 0);
        for raw in text.split_inclusive('\n') {
            let line = raw.trim();
            if let Some((k, v)) = line.split_once('=') {
                let v = v.trim();
                let entry = || is_entry(v).then(|| v.to_string());
                match k.trim() {
                    "good" => s.good = entry().unwrap_or_default(),
                    "before" => s.before = entry(),
                    "trying" => s.trying = entry(),
                    "failed" => s.failed = entry(),
                    "tries" => s.tries = v.parse().unwrap_or(0),
                    "starts" => s.starts = v.parse().unwrap_or(0),
                    "menu" => s.menu = v == "1",
                    "seq" => s.seq = v.parse().unwrap_or(0),
                    "sum" => {
                        if u32::from_str_radix(v, 16).ok()? != crc32(&text.as_bytes()[..at]) {
                            return None;
                        }
                        summed = true;
                    }
                    _ => {}
                }
            }
            at += raw.len();
        }
        // One written by Hearth always has its sum; one without (made by hand, or by disk.sh) has no number either.
        (!s.good.is_empty() && (summed || s.seq == 0)).then_some(s)
    }

    /// The newer of the two copies that can be read.
    pub fn pick(main: Option<State>, backup: Option<State>) -> Option<State> {
        match (main, backup) {
            (Some(m), Some(b)) => Some(if b.seq > m.seq { b } else { m }),
            (m, b) => m.or(b),
        }
    }

    fn lines(&self) -> String {
        let mut t = format!("good={}\n", self.good);
        for (k, v) in [("before", &self.before), ("trying", &self.trying), ("failed", &self.failed)] {
            if let Some(v) = v {
                t += &format!("{k}={v}\n");
            }
        }
        if self.trying.is_some() {
            t += &format!("tries={}\n", self.tries);
        }
        if self.starts > 0 {
            t += &format!("starts={}\n", self.starts);
        }
        if self.menu {
            t += "menu=1\n";
        }
        t
    }

    /// The state in words, for people and logs.
    pub fn text(&self) -> String {
        self.lines()
    }

    /// The file's bytes for the next write: numbered one higher, summed, exactly SIZE long.
    pub fn sealed(&mut self) -> [u8; SIZE] {
        self.seq = self.seq.wrapping_add(1).max(1);
        let mut t = self.lines();
        t += &format!("seq={}\n", self.seq);
        t += &format!("sum={:08x}\n", crc32(t.as_bytes()));
        let mut out = [b' '; SIZE];
        out[SIZE - 1] = b'\n';
        let n = t.len().min(SIZE - 1);
        out[..n].copy_from_slice(&t.as_bytes()[..n]);
        out
    }

    /// Which entry to start now, and what that changes in the state (to be written before starting it, so a start
    /// that hangs is counted too).
    pub fn choose(&mut self) -> (String, Why) {
        self.menu = false;
        let mut why = Why::Main;
        if let Some(t) = self.trying.clone() {
            if self.tries > 0 {
                self.tries -= 1;
                return (t, Why::Try(self.tries));
            }
            self.failed = Some(t.clone());
            self.trying = None;
            self.starts = 0;
            why = Why::FellBack(t);
        }
        if self.starts >= PATIENCE {
            match self.before.take().filter(|b| *b != self.good) {
                Some(b) => {
                    let bad = core::mem::replace(&mut self.good, b);
                    self.failed = Some(bad.clone());
                    self.starts = 0;
                    why = Why::OneBefore(bad);
                }
                None => why = Why::KeepsFailing,
            }
        }
        self.starts = self.starts.saturating_add(1);
        (self.good.clone(), why)
    }

    /// `entry` has started properly. True when that changes the state.
    pub fn started(&mut self, entry: &str) -> bool {
        let was = self.clone();
        if self.trying.as_deref() == Some(entry) {
            if self.good != entry {
                self.before = Some(core::mem::replace(&mut self.good, entry.into()));
            }
            self.trying = None;
            self.tries = 0;
            self.failed = None;
        }
        self.starts = 0;
        *self != was
    }

    /// Asks for `entry` to be tried once at the next start.
    pub fn try_next(&mut self, entry: &str) {
        self.trying = Some(entry.into());
        self.tries = 1;
        self.failed = None;
    }

    /// The entries that must stay on the disk.
    pub fn needed(&self) -> alloc::vec::Vec<String> {
        [Some(&self.good), self.before.as_ref(), self.trying.as_ref()].into_iter().flatten().cloned().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(b: &[u8]) -> &str {
        core::str::from_utf8(b).unwrap()
    }

    #[test]
    fn what_is_written_is_read_back() {
        let mut s = State { good: "g12".into(), before: Some("a".into()), trying: Some("g13".into()), tries: 1, failed: None, starts: 1, menu: true, seq: 4 };
        let b = s.sealed();
        assert_eq!(s.seq, 5);
        assert_eq!(State::parse(text(&b)), Some(s));
    }

    #[test]
    fn a_damaged_copy_is_never_believed() {
        let mut s = State::new("a");
        let whole = s.sealed();
        for i in 0..40 {
            let mut b = whole;
            b[i] ^= 1;
            if let Ok(t) = core::str::from_utf8(&b) {
                assert_ne!(State::parse(t).map(|x| x.good == "b"), Some(true), "byte {i}");
            }
        }
        // cut off at any place: either refused, or it says the same
        for n in 0..SIZE {
            if let Some(got) = State::parse(text(&whole[..n])) {
                assert_eq!(got.good, "a");
            }
        }
        assert_eq!(State::parse("good=../x\n"), None);
        assert_eq!(State::parse("garbage"), None);
        assert_eq!(State::parse("good=b\n").unwrap().good, "b", "one made by disk.sh has no sum");
        assert_eq!(State::parse("good=b\nseq=3\n"), None, "a numbered one without its sum was cut off");
    }

    #[test]
    fn the_newest_whole_copy_counts() {
        let mut s = State::new("a");
        let old = s.sealed();
        s.try_next("b");
        let new = s.sealed();
        // the power went after the backup was written
        let p = State::pick(State::parse(text(&old)), State::parse(text(&new))).unwrap();
        assert_eq!(p.trying.as_deref(), Some("b"));
        // ... or while it was
        assert_eq!(State::pick(State::parse(text(&old)), None).unwrap().trying, None);
        assert_eq!(State::pick(None, State::parse(text(&new))).unwrap().seq, 2);
        assert_eq!(State::pick(None, None), None);
    }

    #[test]
    fn an_update_gets_one_try_and_then_falls_back() {
        let mut s = State::new("a");
        s.try_next("g1");
        assert_eq!(s.choose(), ("g1".into(), Why::Try(0)));
        assert_eq!(s.choose(), ("a".into(), Why::FellBack("g1".into())));
        assert_eq!((s.failed.as_deref(), s.trying.as_deref()), (Some("g1"), None));
        assert!(s.started("a"));
        assert_eq!(s.choose(), ("a".into(), Why::Main));
    }

    #[test]
    fn a_good_update_is_kept_and_the_one_before_too() {
        let mut s = State::new("a");
        s.try_next("g1");
        s.choose();
        assert!(s.started("g1"));
        assert_eq!((s.good.as_str(), s.before.as_deref(), s.starts), ("g1", Some("a"), 0));
        assert!(!s.started("g1"), "nothing to write the next time");
        assert_eq!(s.needed(), ["g1", "a"]);
    }

    #[test]
    fn a_main_one_that_stops_starting_goes_back_to_the_one_before() {
        let mut s = State { before: Some("a".into()), ..State::new("g1") };
        assert_eq!(s.choose(), ("g1".into(), Why::Main));
        assert_eq!(s.choose(), ("g1".into(), Why::Main));
        assert_eq!(s.choose(), ("a".into(), Why::OneBefore("g1".into())));
        assert_eq!((s.good.as_str(), s.before.clone(), s.failed.as_deref()), ("a", None, Some("g1")));
        // and with none before it, it keeps being started
        s.choose();
        assert_eq!(s.choose(), ("a".into(), Why::KeepsFailing));
        // one good start clears the count
        s.started("a");
        assert_eq!(s.choose(), ("a".into(), Why::Main));
    }

    #[test]
    fn starting_another_one_from_the_menu_changes_nothing_kept() {
        let mut s = State { before: Some("a".into()), starts: 1, ..State::new("g1") };
        s.started("b");
        assert_eq!((s.good.as_str(), s.before.as_deref(), s.starts), ("g1", Some("a"), 0));
    }
}
