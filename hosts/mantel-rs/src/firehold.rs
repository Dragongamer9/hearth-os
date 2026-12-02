//! Firehold merged into Mantel (the owner, Dec 2: "merge Mantel and Firehold", "Let's do it"). Firehold's Desk is a
//! desktop layout like the others (hosts/linux/desktop/layouts/firehold.json, picked in Settings › Appearance ›
//! Desktop layout; hearth-layout carries it too, so it's offered before the image has the file). With it, Mantel in
//! Rust draws Firehold's Desk bar as docs/mockups/firehold-plasma/11-desk-bar-app-menus.png has it: the app in front
//! (its icon and name) and its menus on the left, "Thu Nov 19 · 10:22 PM" in the middle, the mode pill and the status
//! on the right, no flame or Game Mode button in the bar (the dock's Hearth button and the Super key open the app
//! menu). Firehold's Couch, Away, Quick Settings and notification cards come next as Mantel's own
//! (docs/mockups/checklists/firehold-plasma.md).

/// Firehold's Desk layout is the one in use.
pub fn is(d: &crate::desk::Desk) -> bool {
    d.layout == "firehold"
}

/// The middle of Firehold's bar: "Thu Nov 19 · 10:22 PM".
pub fn clock_words(time: &str) -> String {
    format!("{} · {time}", chrono::Local::now().format("%a %b %-d"))
}
