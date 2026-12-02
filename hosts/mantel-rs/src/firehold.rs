//! Firehold's look on Mantel in Rust (a test; the owner, Dec 2: "Firehold look on Mantel"). Settings › System › Your
//! desktop's "Firehold" picks Mantel in Rust and writes ~/.config/hearth/mantel-look.json {"look": "firehold"}; read
//! once at the start (a new pick opens the next time Desktop Mode starts). The first step is Firehold's Desk bar
//! (docs/mockups/firehold-plasma/11-desk-bar-app-menus.png): one full-width bar along the top with the app in front,
//! its menus, the date and time in the middle, the mode pill and the status on the right, and the dock below. Couch,
//! Away, Quick Settings and the notification cards come next (docs/mockups/checklists/firehold-plasma.md).

use std::sync::OnceLock;

fn file() -> std::path::PathBuf {
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from).unwrap_or_default();
    home.join(".config/hearth/mantel-look.json")
}

/// Firehold's look is picked (read once; a broken file reads as not picked and is never written here).
pub fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        if let Ok(v) = std::env::var("HEARTH_MANTEL_LOOK") {
            return v == "firehold";
        }
        std::fs::read(file())
            .ok()
            .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
            .and_then(|v| v.get("look").and_then(|x| x.as_str()).map(|x| x == "firehold"))
            .unwrap_or(false)
    })
}

/// Firehold's Desk bar, in place of the layout's: along the top, the app in front and its menus on the left, the clock
/// in the middle, the mode pill and the status on the right; the floating dock below.
pub fn desk(d: &mut crate::desk::Desk) {
    d.edge = "top".into();
    d.dock = true;
    d.apps_in_bar = false;
    d.start = ["appname", "appmenus"].iter().map(|s| s.to_string()).collect();
    d.centre.clear();
    d.end = ["mode", "network", "volume", "battery", "notifications"].iter().map(|s| s.to_string()).collect();
    d.game_at = "start".into();
    d.clock_at.clear();
    d.panels.clear();
    d.layout = "firehold".into();
    d.status_pill = false;
}

/// The middle of Firehold's bar: "Thu Nov 19 · 10:22 PM".
pub fn clock_words(time: &str) -> String {
    format!("{} · {time}", chrono::Local::now().format("%a %b %-d"))
}
