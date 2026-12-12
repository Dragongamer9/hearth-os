//! Lining up the host's clock with the player's, so each frame can be timed from the moment the PC read its screen to
//! the moment it's on this one (Stats › Latency). The host stamps every picture datagram with its own clock when the
//! frame went into the encoder (media.rs header bytes 18..26) and answers each Ping with its clock (Pong `us`). The
//! player keeps the answer with the shortest round trip, as NTP does: the host's clock is then known to within half
//! that round trip (well under a millisecond at home).

/// Microseconds since 1970 on this PC's clock.
pub fn now_us() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_micros() as u64).unwrap_or(0)
}

/// The host's clock minus this one's, from the best Ping/Pong so far.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Offset {
    /// Host minus player, in microseconds (None until a host that tells its clock has answered).
    pub us: Option<i64>,
    /// The round trip that measured it (the shortest one seen).
    pub rtt_us: u64,
    /// Answers since the best one: an old best is let go after a while, so a clock that drifted is caught up.
    age: u32,
}

impl Offset {
    pub const fn new() -> Offset {
        Offset { us: None, rtt_us: 0, age: 0 }
    }

    /// One Ping/Pong: sent at `sent_us` and answered at `got_us` (this clock), the host's clock `host_us` when it
    /// answered.
    pub fn add(&mut self, sent_us: u64, got_us: u64, host_us: u64) {
        let rtt = got_us.saturating_sub(sent_us);
        self.age += 1;
        if self.us.is_none() || rtt <= self.rtt_us || self.age > 30 {
            let mid = sent_us as i64 + rtt as i64 / 2;
            self.us = Some(host_us as i64 - mid);
            self.rtt_us = rtt;
            self.age = 0;
        }
    }

    /// A time on the host's clock as this one's.
    pub fn to_local(&self, host_us: u64) -> Option<u64> {
        self.us.map(|o| (host_us as i64 - o).max(0) as u64)
    }
}

/// Running sums for one stage: averaged and cleared once a second.
#[derive(Debug, Default)]
pub struct Stage {
    sum: std::sync::atomic::AtomicU64,
    n: std::sync::atomic::AtomicU32,
}

impl Stage {
    pub const fn new() -> Stage {
        Stage { sum: std::sync::atomic::AtomicU64::new(0), n: std::sync::atomic::AtomicU32::new(0) }
    }
    pub fn add(&self, us: u64) {
        use std::sync::atomic::Ordering::Relaxed;
        // Anything over 5 seconds is a stall, not a frame's time (a sleeping PC, a paused stream): not counted.
        if us < 5_000_000 {
            self.sum.fetch_add(us, Relaxed);
            self.n.fetch_add(1, Relaxed);
        }
    }
    /// The average since the last call (microseconds) and how many, then starts again.
    pub fn take(&self) -> (u32, u32) {
        use std::sync::atomic::Ordering::Relaxed;
        let (s, n) = (self.sum.swap(0, Relaxed), self.n.swap(0, Relaxed));
        if n == 0 { (0, 0) } else { ((s / n as u64).min(u32::MAX as u64) as u32, n) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shortest_round_trip_sets_the_offset() {
        let mut o = Offset::default();
        assert_eq!(o.to_local(1000), None, "an old host never tells its clock");
        // The host is 5 s ahead; a 2 ms round trip, then a 0.4 ms one, then a slow 30 ms one (kept out).
        o.add(1_000_000, 1_002_000, 6_001_000);
        assert_eq!(o.us, Some(5_000_000));
        o.add(2_000_000, 2_000_400, 7_000_250);
        assert_eq!((o.us, o.rtt_us), (Some(5_000_050), 400));
        o.add(3_000_000, 3_030_000, 8_029_000);
        assert_eq!(o.us, Some(5_000_050), "a slow answer doesn't move it");
        assert_eq!(o.to_local(10_000_050), Some(5_000_000));
    }

    #[test]
    fn an_old_best_is_let_go() {
        let mut o = Offset::default();
        o.add(0, 100, 1_000_050);
        for i in 1..=31u64 {
            o.add(i * 1_000_000, i * 1_000_000 + 900, i * 1_000_000 + 2_000_450);
        }
        assert_eq!(o.us, Some(2_000_000), "after 30 answers the clock is measured again");
    }

    #[test]
    fn stages_average_and_start_again() {
        let s = Stage::new();
        s.add(1000);
        s.add(3000);
        s.add(10_000_000); // a stall
        assert_eq!(s.take(), (2000, 2));
        assert_eq!(s.take(), (0, 0));
    }
}
