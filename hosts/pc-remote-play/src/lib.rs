//! Hearth PC Remote Play's workings, apart from its window (so `cargo test` checks them without a screen):
//!
//! * [`link`]: your PCs, through Hearth Link (which of them let your devices play, Wake, and the PIN hand-off);
//! * [`host`] (with the `stream` feature): a PC's Sunshine through Moonlight's client: pairing with no PIN to type,
//!   its games and their art; and [`plan`]: what a stream asks for from your choices and where you are;
//! * [`stream`]: the stream itself (Moonlight's core, the picture decoded on the graphics card), or CI's stand-in;
//! * [`input`] and [`spad`]: the controller while you play; [`prefs`]: your choices (red flag 9).
//!
//! Nothing here writes a PIN, a key or a password to a log.

pub mod input;
pub mod link;
pub mod pairing;
pub mod plan;
pub mod prefs;
pub mod spad;
pub mod stream;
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
}
