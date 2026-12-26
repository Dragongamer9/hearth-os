//! Hearth Live Wallpaper (docs/LIVE-WALLPAPERS.md). The parts:
//!
//! * [`library`]: what Steam already downloaded, and the videos the person added
//! * [`settings`]: what plays where, and each wallpaper's options (red flag 9)
//! * [`daemon`]: the one process that decides: a player per screen, pausing, stepping aside
//! * [`turns`]: a screen's list that changes by itself
//! * [`cover`]: which screens are covered by a window, or off
//! * [`sandbox`]: the box every player runs in (no network, no home folder)
//! * [`worker`]: a player, inside its box: a video, a scene or a web page
//! * [`still`]: a still picture of a wallpaper and its main color, made in the same box
pub mod cover;
pub mod daemon;
pub mod library;
pub mod paths;
pub mod sandbox;
pub mod settings;
#[allow(dead_code)]
#[path = "../../hearth-core/src/settings_file.rs"]
pub mod settings_file;
pub mod still;
pub mod sys;
pub mod turns;
pub mod worker;

#[cfg(test)]
mod admin {
    /// hearth-core's, for settings_file.rs's own test.
    pub fn write_start_mode(text: &str, mode: &str) -> String {
        let line = format!("NIMBUS_START_MODE={mode}");
        if text.lines().any(|l| l.trim_start().starts_with("NIMBUS_START_MODE=")) {
            let mut out: Vec<String> = text
                .lines()
                .map(|l| if l.trim_start().starts_with("NIMBUS_START_MODE=") { line.clone() } else { l.to_string() })
                .collect();
            out.push(String::new());
            out.join("\n")
        } else {
            format!("{}{}{line}\n", text, if !text.is_empty() && !text.ends_with('\n') { "\n" } else { "" })
        }
    }
}
