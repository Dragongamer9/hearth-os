//! What more than one program needs. Not every program uses everything.
#![allow(dead_code)]

pub mod busy;
pub mod evdev;
pub mod files;
pub mod http;
pub mod json;
pub mod net;
pub mod out;
pub mod py;
pub mod run;

/// Reading and saving settings (red flag 9: atomic, .bak, merge on write, never defaults over a damaged file), the
/// same files, lock and rules as hearth_settings_io.py.
pub use hearth_core::settings_file as settings;

/// Python's round(): halves go to the even number.
pub fn py_round(x: f64) -> i64 { x.round_ties_even() as i64 }

/// Seconds since the PC started, not counting sleep (Python's time.monotonic()).
pub fn monotonic() -> f64 {
    // SAFETY: fills in a plain struct.
    let t = unsafe {
        let mut t: libc::timespec = std::mem::zeroed();
        libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut t);
        t
    };
    t.tv_sec as f64 + t.tv_nsec as f64 / 1e9
}
