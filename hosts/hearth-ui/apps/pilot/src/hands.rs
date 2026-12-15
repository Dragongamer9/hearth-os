//! Stopping Hearth Pilot with your own hands (board "Talk": "Esc twice or move your mouse to stop"; checklist lines
//! 25 and 26). Firebox sees every key and every move of a real mouse or touchpad (its hearth-windows.c): while a job
//! runs Hearth Pilot leaves a mark, `$XDG_RUNTIME_DIR/hearth-pilot-working`, and Firebox writes
//! `$XDG_RUNTIME_DIR/hearth-pilot-stop` ({"why":"esc"|"mouse","at":ms}) when Esc is pressed twice or the mouse moves.
//! Nothing is taken from the apps. Hearth Pilot's own pointer and keys are virtual, so they never stop it.
//!
//! Without Firebox (stock labwc, Game Mode) Esc stops it while the bar listens or asks, and in a game touching the
//! controller takes over (pad.rs), as before.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// when the job now running started (ms since 1970), 0 when none
static SINCE: AtomicU64 = AtomicU64::new(0);

fn run_dir() -> PathBuf {
    std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/tmp"))
}

fn mark() -> PathBuf {
    run_dir().join("hearth-pilot-working")
}

fn stop_file() -> PathBuf {
    run_dir().join("hearth-pilot-stop")
}

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// What Firebox wrote, if it was written after `since`: "esc" or "mouse".
pub fn read_stop(text: &str, since: u64) -> Option<&'static str> {
    let v: serde_json::Value = serde_json::from_str(text.trim()).ok()?;
    let at = v.get("at").and_then(serde_json::Value::as_u64)?;
    if since == 0 || at < since {
        return None;
    }
    match v.get("why").and_then(serde_json::Value::as_str)? {
        "esc" => Some("esc"),
        "mouse" => Some("mouse"),
        _ => None,
    }
}

/// The words for a job your hands stopped.
pub fn words(why: &str) -> &'static str {
    match why {
        "esc" => "Stopped: you pressed Esc twice.",
        _ => "Stopped: you moved the mouse, so it's yours.",
    }
}

/// Why the job now running was stopped by hand, if it was.
pub fn stopped_by() -> Option<&'static str> {
    let since = SINCE.load(Ordering::SeqCst);
    read_stop(&std::fs::read_to_string(stop_file()).ok()?, since)
}

/// A job starts: the mark is left and the stop file is watched (ten times a second, only while the job runs) and
/// `stop` set when Firebox says your hands moved.
pub fn start(stop: Arc<AtomicBool>) {
    let since = now_ms();
    SINCE.store(since, Ordering::SeqCst);
    let _ = std::fs::write(mark(), std::process::id().to_string());
    std::thread::spawn(move || {
        while SINCE.load(Ordering::SeqCst) == since {
            if stopped_by().is_some() {
                stop.store(true, Ordering::SeqCst);
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    });
}

/// The job ended: the mark goes, so Firebox stops looking.
pub fn end() {
    SINCE.store(0, Ordering::SeqCst);
    let _ = std::fs::remove_file(mark());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_stop_written_during_this_job_counts() {
        assert_eq!(read_stop(r#"{"why":"esc","at":2000}"#, 1000), Some("esc"));
        assert_eq!(read_stop(r#"{"why":"mouse","at":2000}"#, 1000), Some("mouse"));
        assert_eq!(read_stop(r#"{"why":"mouse","at":500}"#, 1000), None, "from an earlier job");
        assert_eq!(read_stop(r#"{"why":"esc","at":2000}"#, 0), None, "no job running");
        assert_eq!(read_stop(r#"{"why":"other","at":2000}"#, 1000), None);
        assert_eq!(read_stop("{half", 1000), None);
        assert!(words("esc").contains("Esc twice"));
        assert!(words("mouse").contains("moved the mouse"));
    }
}
