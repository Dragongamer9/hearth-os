//! What more than one program needs. Not every program uses everything.
#![allow(dead_code)]

pub mod busy;
pub mod evdev;
pub mod files;
pub mod json;
pub mod kconfig;
pub mod keys;
pub mod out;
pub mod run;
pub mod uinput;
pub mod value;

/// Reading and saving settings (red flag 9: atomic, .bak, merge on write, never defaults over a damaged file), the
/// same files, lock and rules as hearth_settings_io.py.
pub use hearth_core::settings_file as settings;

/// Python's round(): halves go to the even number.
pub fn py_round(x: f64) -> i64 { x.round_ties_even() as i64 }

/// Python's round(x, places).
pub fn round_to(x: f64, places: usize) -> f64 { format!("{x:.places$}").parse().unwrap_or(x) }

/// An error as Python words it: "[Errno 111] Connection refused".
pub fn os_error(e: &std::io::Error) -> String {
    let s = e.to_string();
    match (e.raw_os_error(), e.kind()) {
        (_, std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock) => "timed out".into(),
        (Some(n), _) => format!("[Errno {n}] {}", s.split(" (os error").next().unwrap_or(&s)),
        _ => s,
    }
}

/// Every folder or file named `<dir>/<start>*`, sorted by name (sorted(glob.glob(...))).
pub fn starting(dir: impl AsRef<std::path::Path>, start: &str) -> Vec<std::path::PathBuf> {
    let mut v: Vec<_> = std::fs::read_dir(dir).into_iter().flatten().flatten().filter(|e| e.file_name().to_string_lossy().starts_with(start)).map(|e| e.path()).collect();
    v.sort();
    v
}

/// text.isdigit() for the numbers in /proc and /sys.
pub fn digits(s: &str) -> bool { !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) }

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

/// "2026-12-26 03:20:00", the clock on the wall (the logs).
pub fn now_text() -> String {
    // SAFETY: localtime_r fills in our own struct; strftime writes at most the buffer's size.
    unsafe {
        let t = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&t, &mut tm);
        let mut b = [0u8; 32];
        let n = libc::strftime(b.as_mut_ptr() as *mut libc::c_char, b.len(), c"%Y-%m-%d %H:%M:%S".as_ptr(), &tm);
        String::from_utf8_lossy(&b[..n]).into_owned()
    }
}
