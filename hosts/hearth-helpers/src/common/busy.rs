//! A program that stays must never hang holding a key or a controller. It says `busy()` when it wakes up with work and
//! `idle()` before it waits again; more than STUCK_S in between and the kernel ends it (SIGALRM), and the keeper starts the
//! Python one (switch.rs). Costs nothing while idle, and the PC's sleep doesn't count.

pub const STUCK_S: u32 = 5;

// SAFETY (both): alarm only sets a timer.
pub fn busy() { unsafe { libc::alarm(STUCK_S); } }
pub fn idle() { unsafe { libc::alarm(0); } }
