//! A program that stays must never hang holding a key or a controller. It says `busy()` when it wakes up with work and
//! `idle()` before it waits again; more than STUCK_S in between and the kernel ends it (SIGALRM), and the keeper starts the
//! Python one (switch.rs). Costs nothing while idle, and the PC's sleep doesn't count.

use std::sync::atomic::{AtomicBool, Ordering};

pub const STUCK_S: u32 = 5;
static ON: AtomicBool = AtomicBool::new(false);

// SAFETY (all): alarm only sets a timer.
pub fn busy() { ON.store(true, Ordering::Relaxed); unsafe { libc::alarm(STUCK_S); } }
pub fn idle() { ON.store(false, Ordering::Relaxed); unsafe { libc::alarm(0); } }
/// Still at it: a long job made of many parts says so between them (nothing when it isn't being timed).
pub fn again() { if ON.load(Ordering::Relaxed) { busy(); } }
/// Waiting for someone else (a full pipe nobody reads yet) isn't being stuck.
pub fn not_ours<T>(f: impl FnOnce() -> T) -> T {
    let was = ON.load(Ordering::Relaxed);
    if was { idle(); }
    let r = f();
    if was { busy(); }
    r
}
