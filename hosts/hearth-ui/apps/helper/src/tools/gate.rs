//! Whether the helper may change this PC at all. Off until the person turns it on (`hearth-helper allow on`, and the
//! switch in Settings › Hearth Helper once that page is built). With it on, an AI app still asks in its own window
//! before each change, every change is written in the journal first, and Undo takes it back. Kept in
//! ~/.config/nimbus/helper.json through settings_file (red flag 9); a file that can't be read means "not allowed".

use hearth_ui::settings_file as sf;
use serde_json::{json, Value};
use std::path::PathBuf;

/// What an AI is told when changes are off.
pub const HOW_TO_ALLOW: &str = "Hearth Helper isn't allowed to change this PC yet, so nothing was changed. The person can turn it on with: hearth-helper allow on";

pub fn file() -> PathBuf {
    hearth_ui::paths::home().join(".config/nimbus/helper.json")
}

pub fn changes_allowed() -> bool {
    match sf::read(&file()) {
        sf::Read::Ok(m) | sf::Read::Restored(m) => m.get("changes").and_then(Value::as_bool).unwrap_or(false),
        sf::Read::Missing | sf::Read::Unreadable => false,
    }
}

pub fn allow_changes(on: bool) -> std::io::Result<()> {
    let p = file();
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d)?;
    }
    sf::update_json(&p, |m| {
        m.insert("changes".into(), json!(on));
    })?;
    // the desktop knows at once: what an AI is doing stops, or may go on again
    super::desk::allowed(on);
    Ok(())
}

/// What the person wants to be asked on the screen first (Settings, AI): "ask_changes" (off until chosen: the AI's own
/// app asks) and "ask_power" (on until it's turned off). A file that can't be read means ask.
pub fn asks(what: &str) -> bool {
    match sf::read(&file()) {
        sf::Read::Ok(m) | sf::Read::Restored(m) => m.get(what).and_then(Value::as_bool).unwrap_or(what == "ask_power"),
        sf::Read::Missing => what == "ask_power",
        sf::Read::Unreadable => true,
    }
}

pub fn set_asks(what: &str, on: bool) -> std::io::Result<()> {
    let p = file();
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d)?;
    }
    sf::update_json(&p, |m| {
        m.insert(what.into(), json!(on));
    })?;
    Ok(())
}
