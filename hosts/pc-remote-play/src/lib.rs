//! Hearth PC Remote Play's workings, apart from its window (so `cargo test` checks them without a screen):
//!
//! * [`link`]: your PCs, through Hearth Link (which of them let your devices play, Wake, and the PIN hand-off);
//! * [`host`] (with the `stream` feature): a PC's Sunshine through Moonlight's client: pairing with no PIN to type,
//!   its games and their art; and [`plan`]: what a stream asks for from your choices and where you are;
//! * [`stream`]: the stream itself (Moonlight's core, the picture decoded on the graphics card), or CI's stand-in;
//! * [`input`] and [`spad`]: the controller while you play; [`prefs`]: your choices (red flag 9).
//!
//! Nothing here writes a PIN, a key or a password to a log.

pub mod grab;
pub mod input;
pub mod link;
pub mod pairing;
pub mod plan;
pub mod prefs;
pub mod reply;
pub mod spad;
pub mod stream;
#[cfg(feature = "stream")]
pub mod client;
#[cfg(feature = "stream")]
pub mod host;

/// The home folder.
pub fn home() -> std::path::PathBuf {
    std::env::var_os("HOME").map(std::path::PathBuf::from).unwrap_or_else(|| std::path::PathBuf::from("/tmp"))
}

/// CI's stand-in (HEARTH_PRP_FIXTURE: a JSON file of Hearth Link's answers and the games), or None (the real ones).
pub fn fixture() -> Option<std::path::PathBuf> {
    std::env::var_os("HEARTH_PRP_FIXTURE").filter(|s| !s.is_empty()).map(std::path::PathBuf::from)
}

/// Random bytes from the kernel.
pub fn random(n: usize) -> Vec<u8> {
    let mut v = vec![0u8; n];
    let _ = getrandom::getrandom(&mut v);
    v
}

/// Seconds since 1970.
pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// A line for the log (stderr).
pub fn log(s: &str) {
    eprintln!("hearth-pc-remote-play: {s}");
    // Into Hearth's own log too (the "Hearth log" part of Send logs). The owner's Dec 7 report said only "couldn't
    // reach chris-hearth": the step that failed and why were written to nowhere he could send.
    log_to(&hearth_log(), s);
}

/// Hearth's log file (~/.local/share/nimbus/bridge.log), the one Send logs reads.
pub fn hearth_log() -> std::path::PathBuf {
    let data = std::env::var_os("XDG_DATA_HOME").map(std::path::PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share"));
    data.join("nimbus/bridge.log")
}

/// One line added to `file` in the log's own form ("<time in ms> [remote-play] …"), in one write so lines from
/// other programs aren't cut. A log that can't be written never stops the app.
pub fn log_to(file: &std::path::Path, s: &str) {
    use std::io::Write;
    if fixture().is_some() || s.is_empty() {
        return;
    }
    let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    let line = format!("{ms} [remote-play] {}\n", s.replace('\n', " "));
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(file) {
        let _ = f.write_all(line.as_bytes());
    }
}

/// "just now", "5 min ago", "2 hours ago", "yesterday", "3 days ago".
pub fn ago(then: u64, now: u64) -> String {
    if then == 0 {
        return "never".into();
    }
    let d = now.saturating_sub(then);
    match d {
        0..=89 => "just now".into(),
        90..=3599 => format!("{} min ago", d / 60),
        3600..=7199 => "an hour ago".into(),
        7200..=86_399 => format!("{} hours ago", d / 3600),
        86_400..=172_799 => "yesterday".into(),
        _ => format!("{} days ago", d / 86_400),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_in_words() {
        assert_eq!(ago(0, 100), "never");
        assert_eq!(ago(1000, 1030), "just now");
        assert_eq!(ago(1000, 1000 + 300), "5 min ago");
        assert_eq!(ago(1000, 1000 + 3 * 3600), "3 hours ago");
        assert_eq!(ago(1000, 1000 + 90_000), "yesterday");
        assert_eq!(ago(1000, 1000 + 4 * 86_400), "4 days ago");
    }

    /// The owner, Dec 7, 2026: his log said only "couldn't reach chris-hearth". The failed step and why now go into
    /// Hearth's own log, one whole line each, after what's already there.
    #[test]
    fn what_went_wrong_goes_into_hearths_log() {
        if fixture().is_some() {
            return;
        }
        let t = tempfile::tempdir().unwrap();
        let f = t.path().join("bridge.log");
        std::fs::write(&f, "1 [rust] before\n").unwrap();
        log_to(&f, "couldn't play on chris-hearth at step 2: it didn't\nanswer");
        log_to(&f, "");
        let text = std::fs::read_to_string(&f).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0], "1 [rust] before");
        assert!(lines[1].ends_with(" [remote-play] couldn't play on chris-hearth at step 2: it didn't answer"), "{}", lines[1]);
        assert!(lines[1].split(' ').next().unwrap().parse::<u128>().unwrap() > 1_700_000_000_000);
        // A folder that isn't there: nothing is written and nothing breaks.
        log_to(&t.path().join("none/bridge.log"), "x");
    }
}
