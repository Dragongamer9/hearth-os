//! A screen's own list that changes by itself: what's next, and when.
use std::time::{Duration, SystemTime};

#[derive(Debug, Clone, PartialEq, Default)]
pub struct List { pub items: Vec<String>, pub minutes: u64, pub shuffle: bool }

#[derive(Debug, Clone)]
pub struct Turns { list: List, order: Vec<usize>, at: usize, pub next: SystemTime, seed: u64 }
impl Turns {
    pub fn new(list: List, now: SystemTime) -> Self {
        let seed = now.duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1) | 1;
        let mut t = Self { order: (0..list.items.len()).collect(), at: 0, next: now + Duration::from_secs(list.minutes.max(1) * 60), list, seed };
        t.mix(None);
        t
    }
    /// A new order, never starting with the one that just played.
    fn mix(&mut self, last: Option<usize>) {
        if !self.list.shuffle { return; }
        for i in (1..self.order.len()).rev() {
            self.seed ^= self.seed << 13; self.seed ^= self.seed >> 7; self.seed ^= self.seed << 17;
            self.order.swap(i, (self.seed % (i as u64 + 1)) as usize);
        }
        if self.order.len() > 1 && last.is_some() && self.order.first().copied() == last { self.order.rotate_left(1); }
    }
    /// The same list with something changed: what plays now stays when it's still in it.
    pub fn follow(&mut self, list: &List, now: SystemTime) {
        if &self.list == list { return; }
        let playing = self.current().map(String::from);
        let kept = (self.list.minutes == list.minutes).then_some(self.next);
        *self = Self::new(list.clone(), now);
        if let Some(i) = playing.and_then(|p| self.order.iter().position(|&o| self.list.items[o] == p)) { self.order.swap(0, i); if let Some(k) = kept { self.next = k; } }
    }
    pub fn current(&self) -> Option<&str> { self.order.get(self.at).map(|&i| self.list.items[i].as_str()) }
    /// Moves on when it's time (once, however long the PC slept). True when it did.
    pub fn tick(&mut self, now: SystemTime) -> bool {
        // (the clock was set back: not left waiting for hours)
        let gap = Duration::from_secs(self.list.minutes.max(1) * 60);
        if self.next.duration_since(now).is_ok_and(|d| d > gap) { self.next = now + gap; }
        if now < self.next || self.order.is_empty() { return false; }
        self.next = now + gap;
        self.at += 1;
        if self.at >= self.order.len() { let last = self.order.last().copied(); self.at = 0; self.mix(last); }
        self.order.len() > 1
    }
    /// What plays and what comes after, with when each starts (seconds since 1970), for this round.
    pub fn coming(&self) -> Vec<(String, Option<u64>)> {
        let n = self.next.duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        self.order[self.at..].iter().enumerate().map(|(i, &o)| (self.list.items[o].clone(), (i > 0).then(|| n + (i as u64 - 1) * self.list.minutes.max(1) * 60))).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn at(s: u64) -> SystemTime { SystemTime::UNIX_EPOCH + Duration::from_secs(s) }
    fn list(n: usize, shuffle: bool) -> List { List { items: (0..n).map(|i| i.to_string()).collect(), minutes: 30, shuffle } }
    #[test]
    fn it_changes_on_time_and_starts_over() {
        let mut t = Turns::new(list(3, false), at(0));
        assert_eq!(t.coming(), [("0".to_string(), None), ("1".into(), Some(1800)), ("2".into(), Some(3600))]);
        assert!(!t.tick(at(1799)));
        assert!(t.tick(at(1800)));
        assert_eq!(t.current(), Some("1"));
        assert!(t.tick(at(90_000)), "after a long sleep it moves on once");
        assert_eq!((t.current(), t.next), (Some("2"), at(91_800)));
        t.tick(at(91_800));
        assert_eq!(t.current(), Some("0"));
        assert!(!Turns::new(List::default(), at(0)).tick(at(9_999_999)));
    }
    #[test]
    fn mixed_up_every_one_gets_its_turn_and_none_twice_in_a_row() {
        let mut t = Turns::new(list(5, true), at(7));
        let (mut now, mut last) = (7, None);
        for _ in 0..6 {
            let mut seen = Vec::new();
            for _ in 0..5 { let c = t.current().unwrap().to_string(); assert_ne!(Some(&c), last.as_ref()); last = Some(c.clone()); seen.push(c); now += 1800; t.tick(at(now)); }
            seen.sort();
            assert_eq!(seen, ["0", "1", "2", "3", "4"]);
        }
    }
    #[test]
    fn changing_the_list_keeps_what_plays() {
        let mut t = Turns::new(list(3, false), at(0));
        t.tick(at(1800));
        let mut l = list(4, false);
        t.follow(&l, at(2000));
        assert_eq!((t.current(), t.next), (Some("1"), at(3600)));
        l.items.remove(1);
        t.follow(&l, at(2100));
        assert_eq!(t.current(), Some("0"));
    }
}
