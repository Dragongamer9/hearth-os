//! `hearth-store-app --update-all`: Update all Hearth apps with no window (the owner, Dec 5, 2026: "i also want a button
//! that updates all the hearth apps"; mockup docs/mockups/settings-other-pcs/settings-7-updates.png). Hearth Link
//! runs it on each of your PCs (apps.rs there) when you press Update all Hearth apps in Settings, on this PC or for all
//! of them. The same quick updates as the Store's Update all: the newest signed list, each Hearth app's own copy in
//! your home folder (hearth-part checks its SHA-256), the main or test version as you chose in the Store. Apps that
//! need the admin password (system parts) are left for the Store on that PC, and nothing restarts by itself: an app
//! running now uses its new version from its next start, Mantel and services from the next sign-in or restart.
//!
//! One JSON line per change, for Hearth Link and Settings' bars:
//!   {"app": ID, "name": NAME, "from": V, "to": V, "state": "waiting|downloading|installing|done|error|skipped", "pct": N, "note": TEXT}
//! and last {"done": true, "updated": N, "failed": N}, with "restorePoint": whether one could be made first, and "error": TEXT when the list couldn't be looked at and nothing was updated.

use crate::{catalog, check, parts, App};
use serde_json::json;
use std::io::Write;

fn say(v: serde_json::Value) {
    let mut o = std::io::stdout().lock();
    let _ = writeln!(o, "{v}");
    let _ = o.flush();
}

/// `hearth-store-app --updates-list [--ask]`: what's ready to update and how updates are set, as one JSON line, for Settings › Updates. --ask looks
/// for the newest signed list first (else what's here is what was seen last).
///   {"updates": [{"id", "name", "from", "to", "note", "system"}], "auto": BOOL, "restorePoint": BOOL, "checked": SECONDS, "error": TEXT}
pub fn list() -> i32 {
    let (mut a, _) = App::new();
    let mut error = String::new();
    if hearth_ui::app::flag("--ask") {
        match check::ask_catalog(&a.cat) {
            Ok(true) => a.cat = catalog::load(),
            Ok(false) => {}
            Err(why) => error = why.into(),
        }
    }
    a.read_installed();
    let mut offers = a.part_offers();
    offers.sort_by_key(|(e, _)| order(&e.id));
    let updates: Vec<_> = offers.iter().map(|(e, p)| {
        let from = a.parts.get(&e.id).filter(|h| !h.missing).map(|h| h.version.clone()).unwrap_or_default();
        json!({"id": e.id, "name": e.name, "from": from, "to": p.version, "note": p.notes.first().cloned().unwrap_or_default(), "system": p.system})
    }).collect();
    let prefs = crate::prefs::load();
    let mut v = json!({"updates": updates, "auto": prefs.auto, "restorePoint": prefs.restore});
    if !error.is_empty() {
        v["error"] = error.into();
    }
    say(v);
    0
}

/// `hearth-store-app --set-updates auto|restore on|off`: the two switches of Settings › Updates, the Store's own settings.
pub fn set() -> i32 {
    let args: Vec<String> = std::env::args().collect();
    let at = args.iter().position(|a| a == "--set-updates").unwrap_or(0);
    let (key, on) = (args.get(at + 1).map(String::as_str).unwrap_or(""), args.get(at + 2).map(String::as_str).unwrap_or(""));
    if !matches!(key, "auto" | "restore") || !matches!(on, "on" | "off") {
        say(json!({"error": "nothing changed"}));
        return 2;
    }
    match crate::prefs::set(key, on == "on") {
        Ok(p) => {
            say(json!({"auto": p.auto, "restorePoint": p.restore}));
            0
        }
        Err(why) => {
            say(json!({"error": why}));
            1
        }
    }
}

/// A restore point before anything is installed ("Save a restore point first"). One that can't be made is said, and stops nothing.
fn restore_point() -> Option<bool> {
    if crate::paths::fixture().is_some() || !crate::prefs::load().restore {
        return None;
    }
    let made = std::process::Command::new("timeout").args(["60", "python3"]).arg(hearth_ui::run::shell_helper("hearth_restore.py")).args(["snapshot", "--kind", "update"])
        .stdin(std::process::Stdio::null()).output();
    Some(made.is_ok_and(|o| o.status.success()))
}

/// Hearth Link last (it's what carries this report), Mantel and the Store just before it.
pub fn order(id: &str) -> u8 {
    match id {
        "hearth-link" => 3,
        "hearth-store-app" => 2,
        "mantel" | "mantel-rust" => 1,
        _ => 0,
    }
}

pub fn run() -> i32 {
    let (mut a, _) = App::new();
    let mut unasked = None;
    // (asked again when nobody answers: "nothing to update" off an old list isn't true)
    for wait in [0, 3, 8] {
        std::thread::sleep(std::time::Duration::from_secs(wait));
        match check::ask_catalog(&a.cat) {
            Ok(newer) => {
                unasked = None;
                if newer {
                    a.cat = catalog::load();
                }
                break;
            }
            Err(why) => unasked = Some(why),
        }
    }
    a.read_installed();
    let mut offers = a.part_offers();
    offers.sort_by_key(|(e, _)| order(&e.id));
    // (--only ID: that one alone, for its own Update button in Settings)
    if let Some(id) = hearth_ui::app::arg("--only") {
        offers.retain(|(e, _)| e.id == id);
    }
    let point = if offers.iter().any(|(_, p)| !p.system) { restore_point() } else { None };
    for (e, p) in &offers {
        let from = a.parts.get(&e.id).filter(|h| !h.missing).map(|h| h.version.clone()).unwrap_or_else(|| "built in".into());
        say(json!({"app": e.id, "name": e.name, "from": from, "to": p.version, "state": "waiting", "pct": 0}));
    }
    let (mut updated, mut failed) = (0, 0);
    for (e, p) in offers {
        if p.system {
            say(json!({"app": e.id, "name": e.name, "to": p.version, "state": "skipped", "note": "Needs the admin password: update it in the Hearth Store on that PC"}));
            continue;
        }
        let (stop, id, size) = (std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)), e.id.clone(), p.size);
        let (stop2, pid, name) = (stop.clone(), p.id.clone(), e.name.clone());
        let watcher = std::thread::spawn(move || {
            let mut last = -1i64;
            while !stop2.load(std::sync::atomic::Ordering::Relaxed) {
                if let Some(f) = parts::fraction(parts::downloaded(&pid), size) {
                    let pct = (f * 100.0).round() as i64;
                    if pct != last {
                        last = pct;
                        say(json!({"app": id, "name": name, "state": if pct >= 100 { "installing" } else { "downloading" }, "pct": pct}));
                    }
                }
                std::thread::sleep(std::time::Duration::from_millis(400));
            }
        });
        say(json!({"app": e.id, "name": e.name, "state": "downloading", "pct": 0}));
        let r = parts::install_quiet(&p, e.test);
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
        let _ = watcher.join();
        match r {
            Ok(()) => {
                updated += 1;
                let note = match e.id.as_str() {
                    "mantel" | "mantel-rust" => "Used from your next sign-in",
                    "hearth-session" if crate::signin_waits() => "Installed, not used yet: press Set up sign-in… once on its Store page",
                    "hearth-link" | "hearth-session" => "Used after the next restart",
                    "hearth-boot-checks" => "Downloaded: turn it on on its Store page (then used from the next restart)",
                    _ => "Used from its next start",
                };
                say(json!({"app": e.id, "name": e.name, "to": p.version, "state": "done", "pct": 100, "note": note}));
            }
            Err(why) => {
                failed += 1;
                say(json!({"app": e.id, "name": e.name, "to": p.version, "state": "error", "note": why}));
            }
        }
    }
    let mut last = last(updated, failed, unasked);
    if let Some(made) = point {
        last["restorePoint"] = made.into();
    }
    say(last.clone());
    if failed > 0 || last.get("error").is_some() { 1 } else { 0 }
}

/// The last line. The list couldn't be looked at (why) and nothing was updated: that isn't "nothing to update", and it says so.
fn last(updated: u32, failed: u32, unasked: Option<&str>) -> serde_json::Value {
    let mut v = json!({"done": true, "updated": updated, "failed": failed});
    if let (Some(why), 0, 0) = (unasked, updated, failed) {
        v["error"] = why.into();
    }
    v
}

#[cfg(test)]
mod tests {
    #[test]
    fn an_unanswered_look_isnt_nothing_to_update() {
        let why = Some(crate::check::OFFLINE);
        assert!(super::last(0, 0, why)["error"].as_str().unwrap().contains("online"));
        for (u, f, why) in [(0, 0, None), (2, 0, why), (0, 1, why)] {
            assert!(super::last(u, f, why).get("error").is_none());
        }
    }

    #[test]
    fn hearth_link_goes_last() {
        let mut v = vec!["hearth-link", "hearth-files-app", "mantel", "hearth-store-app", "hearth-notes-app"];
        v.sort_by_key(|x| super::order(x));
        assert_eq!(v, ["hearth-files-app", "hearth-notes-app", "mantel", "hearth-store-app", "hearth-link"]);
    }
}
