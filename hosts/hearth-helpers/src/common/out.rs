//! Printing. Use `out!` / `out_raw!` (never println!, which crashes when whoever asked has gone): a program that does one thing
//! has its output held back until it's done, so the Python one can answer instead if it crashes; a program that stays
//! prints each line at once.

use std::io::Write;
use std::sync::Mutex;

static HELD: Mutex<Option<Vec<u8>>> = Mutex::new(None);

pub fn hold() { *HELD.lock().unwrap_or_else(|e| e.into_inner()) = Some(Vec::new()); }

pub fn write(b: &[u8]) {
    let mut h = HELD.lock().unwrap_or_else(|e| e.into_inner());
    match h.as_mut() {
        Some(v) => v.extend_from_slice(b),
        None => now(b),
    }
}

fn now(b: &[u8]) {
    let mut o = std::io::stdout().lock();
    // Nobody reads any more: stop, as Python does (exit code 1).
    if super::busy::not_ours(|| o.write_all(b).and_then(|_| o.flush())).is_err() { std::process::exit(1); }
}

/// Lets out what was held, and prints straight away from now on (before a long wait, or running another program in
/// this one's place). After this a crash can no longer be answered by the Python one without printing twice.
pub fn release() {
    let v = HELD.lock().unwrap_or_else(|e| e.into_inner()).take();
    if let Some(v) = v.filter(|v| !v.is_empty()) { now(&v); }
}

pub fn finish(code: i32) -> ! {
    release();
    std::process::exit(code)
}

/// "error: …" on stderr and exit code 1: Python's `raise SystemExit('error: …')`.
pub fn fail(text: &str) -> ! {
    release();
    eprintln!("{text}");
    std::process::exit(1)
}

#[macro_export]
macro_rules! out { ($($t:tt)*) => { $crate::common::out::write(format!("{}\n", format_args!($($t)*)).as_bytes()) } }
#[macro_export]
macro_rules! out_raw { ($($t:tt)*) => { $crate::common::out::write(format!($($t)*).as_bytes()) } }
