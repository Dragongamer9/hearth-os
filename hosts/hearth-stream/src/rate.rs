//! How much picture the PC sends, from what the player says arrived each second (Msg::Stats): less as soon as pictures
//! are lost, and back up quickly once they aren't. Before (Dec 2026) every second with even one lost picture took a
//! fifth off, and only 30 clean seconds in a row put a tenth back: one bad patch left a stream at 800 to 1,000 kbps, and
//! getting from there to 12,000 took about 14 minutes.

/// Never under this (Low signal asks for about 1,000).
pub const FLOOR: u32 = 500;
/// Clean seconds before each step up.
const CLEAN: u32 = 5;

#[derive(Debug, Clone)]
pub struct Rate {
    now: u32,
    max: u32,
    clean: u32,
    /// Steps up in a row: each is bigger (10, 20, 40, then 50 %), until pictures are lost again.
    steps: u32,
    /// A cut takes about a second to show in what the player says: nothing more is cut for that long.
    settle: bool,
}

impl Rate {
    pub fn new(max: u32) -> Rate {
        let max = max.max(FLOOR);
        Rate { now: max, max, clean: 0, steps: 0, settle: false }
    }
    pub fn now(&self) -> u32 {
        self.now
    }
    /// One second's pictures: shown (`frames`) and lost. The new rate, when it changed.
    pub fn second(&mut self, frames: u32, lost: u32) -> Option<u32> {
        let settling = std::mem::take(&mut self.settle);
        let was = self.now;
        if lost == 0 {
            // Nothing arriving at all isn't a clean second.
            if frames > 0 {
                self.clean += 1;
            }
            if self.clean >= CLEAN && self.now < self.max {
                self.clean = 0;
                let pct = [110, 120, 140].get(self.steps as usize).copied().unwrap_or(150);
                self.steps += 1;
                self.now = (self.now as u64 * pct / 100).min(self.max as u64) as u32;
            }
        } else if lost as u64 * 20 <= frames as u64 + lost as u64 {
            // One in twenty or fewer: Wi-Fi's own now and then, which a smaller picture doesn't change.
        } else {
            self.clean = 0;
            self.steps = 0;
            if !settling {
                self.now = (self.now * 4 / 5).max(FLOOR);
                self.settle = true;
            }
        }
        (self.now != was).then_some(self.now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bad(r: &mut Rate, n: u32) {
        for _ in 0..n {
            r.second(40, 20);
        }
    }

    #[test]
    fn it_climbs_back_within_a_minute() {
        let mut r = Rate::new(12_000);
        bad(&mut r, 60);
        assert_eq!(r.now(), FLOOR, "a bad minute");
        let mut s = 0;
        while r.now() < 12_000 {
            r.second(60, 0);
            s += 1;
            assert!(s <= 60, "still at {} kbps after a clean minute", r.now());
        }
    }

    #[test]
    fn one_lost_picture_now_and_then_costs_nothing_and_does_not_stop_the_climb() {
        let mut r = Rate::new(12_000);
        assert_eq!(r.second(59, 1), None);
        assert_eq!(r.second(29, 1), None, "at 30 a second too");
        bad(&mut r, 20);
        let low = r.now();
        for i in 0..80 {
            r.second(59, u32::from(i % 4 == 0));
        }
        assert!(r.now() > low * 5, "{low} -> {}", r.now());
    }

    #[test]
    fn losing_pictures_cuts_at_once_then_waits_to_see_it() {
        let mut r = Rate::new(10_000);
        assert_eq!(r.second(50, 10), Some(8_000));
        assert_eq!(r.second(50, 10), None);
        assert_eq!(r.second(50, 10), Some(6_400));
    }

    #[test]
    fn nothing_arriving_is_not_clean_and_the_top_is_what_was_asked() {
        let mut r = Rate::new(10_000);
        bad(&mut r, 1);
        for _ in 0..30 {
            assert_eq!(r.second(0, 0), None);
        }
        for _ in 0..200 {
            r.second(60, 0);
        }
        assert_eq!(r.now(), 10_000);
        assert_eq!(Rate::new(100).now(), FLOOR);
    }
}
