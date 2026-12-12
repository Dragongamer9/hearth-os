//! Trivet without its window (docs/TRIVET.md): its settings (settings.rs), the three sites and their page readers
//! (sites.rs), the words of a job's messages and how answers are read (protocol.rs), the jobs and what happens next
//! (jobs.rs), a job's git branch (git.rs) and the house rules from CLAUDE.md (rules.rs). Tested by `cargo test`.

#[path = "../../hearth-apptheme/appfile.rs"]
pub mod appfile;
pub mod git;
pub mod jobs;
pub mod protocol;
pub mod rules;
pub mod settings;
pub mod sites;

/// Milliseconds since 1970 (what every time in Trivet's files is).
pub fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

/// The home folder ($HOME).
pub fn home() -> std::path::PathBuf {
    std::env::var_os("HOME").map(std::path::PathBuf::from).unwrap_or_else(|| std::path::PathBuf::from("/tmp"))
}

/// ~/.config (XDG_CONFIG_HOME when it's set).
pub fn config_dir() -> std::path::PathBuf {
    std::env::var_os("XDG_CONFIG_HOME").map(std::path::PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| home().join(".config"))
}

/// ~/.local/share/hearth-trivet: the jobs, the three web profiles, the jobs' working folders.
pub fn data_dir() -> std::path::PathBuf {
    let base = std::env::var_os("XDG_DATA_HOME").map(std::path::PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| home().join(".local/share"));
    base.join("hearth-trivet")
}

/// A time as the mockups show it: "9:02 pm".
pub fn clock(ms: i64) -> String {
    use chrono::TimeZone;
    match chrono::Local.timestamp_millis_opt(ms).single() {
        Some(t) => t.format("%-I:%M %P").to_string(),
        None => String::new(),
    }
}

/// "Dec 11, 9:40 pm"
pub fn day_clock(ms: i64) -> String {
    use chrono::TimeZone;
    match chrono::Local.timestamp_millis_opt(ms).single() {
        Some(t) => t.format("%b %-d, %-I:%M %P").to_string(),
        None => String::new(),
    }
}
