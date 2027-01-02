//! The one log of Hearth from scratch (os-bases/scratch/LOGS.md). Everything that happens is a line in it: when, since the start, how
//! serious, which part, what, how it ended and how long it took.
//!
//!   say, event       from any program of Hearth: never waits, never fails (send.rs)
//!   clean            takes out what may never be written (clean.rs)
//!   keep             the one program that writes it: `hearth-log keep`, a program of ../init (keep.rs)
//!   follow           other programs' output files, as they grow (follow.rs)
//!   names            what a program is called in it (names.rs)
//!   read, journal    find things in it again, for Send logs and Logs, and as journalctl asks (read.rs, journal.rs)

pub mod clean;
pub mod follow;
pub mod journal;
pub mod keep;
pub mod line;
pub mod names;
pub mod read;
pub mod send;

pub use clean::clean;
pub use line::{level_of, Event, Level};
pub use send::{begin, event, say, Begun};

/// Where it's kept, across starts and both system slots.
pub const BASE: &str = "/data/system/log/hearth";
/// Where programs hand their lines in, and where lines wait while nobody keeps them.
pub const RUN: &str = "/run/hearth/log";

/// Milliseconds since 1970, and since the PC was started (sleeping counts).
pub fn now() -> (u64, u64) {
    let at = |c| unsafe {
        let mut t: libc::timespec = std::mem::zeroed();
        libc::clock_gettime(c, &mut t);
        t.tv_sec as u64 * 1000 + t.tv_nsec as u64 / 1_000_000
    };
    (at(libc::CLOCK_REALTIME), at(libc::CLOCK_BOOTTIME))
}
