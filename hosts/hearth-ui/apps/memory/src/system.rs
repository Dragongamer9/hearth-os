//! Hearth Memory's root half (system/hearth-memory-root), shipped inside this Store app: the card tier (the RAM
//! borrowing the graphics card's spare memory), the graphics limit (a start-up setting with the old one kept in the boot
//! menu) and their safety rules all run as root, so they come as a small package Hearth Memory makes itself
//! (hearth-memory-system) and installs once with the administrator's password (`hearth-admin deb-install`, kept across
//! Hearth OS updates by hearth-unlock; red flag 14). After that its commands run through pkexec without a prompt
//! (49-hearth-memory-system.rules). A newer copy inside an app update says so and is put in place the same way.
//!
//! Everything shown comes from its `status`, read live (red flag 18); before it's installed the app's own copy answers
//! `status` (it only reads), so the page can say what this device can do before anything is installed.

#[path = "../../oss-kit/debs.rs"]
#[allow(dead_code)]
mod debs;

use serde_json::Value;
use std::path::{Path, PathBuf};

pub const ROOT_BIN: &str = "/usr/libexec/hearth-memory/hearth-memory-root";
/// The package's own revision (not a Hearth version: it only tells an older installed copy from this one).
pub const REV: &str = "1";
const SCRIPT: &str = include_str!("../system/hearth-memory-root");
const POSTINST: &str = include_str!("../system/postinst.sh");

/// (where on the system, what, mode)
pub fn files() -> Vec<(&'static str, String, u32)> {
    vec![
        (ROOT_BIN, SCRIPT.to_string(), 0o755),
        ("/usr/lib/systemd/system/hearth-memory-card.service", include_str!("../system/hearth-memory-card.service").to_string(), 0o644),
        ("/usr/lib/systemd/system/hearth-memory-boot.service", include_str!("../system/hearth-memory-boot.service").to_string(), 0o644),
        ("/usr/lib/systemd/system/hearth-memory-boot-entry.service", include_str!("../system/hearth-memory-boot-entry.service").to_string(), 0o644),
        ("/usr/lib/systemd/system/hearth-memory-boot-entry.path", include_str!("../system/hearth-memory-boot-entry.path").to_string(), 0o644),
        ("/usr/lib/systemd/system-sleep/hearth-memory", include_str!("../system/hearth-memory-sleep").to_string(), 0o755),
        ("/usr/share/polkit-1/rules.d/49-hearth-memory-system.rules", include_str!("../system/49-hearth-memory-system.rules").to_string(), 0o644),
    ]
}

fn root_bin() -> PathBuf {
    std::env::var_os("HEARTH_MEMORY_ROOT").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(ROOT_BIN))
}

/// The helper is on the system (checked live).
pub fn installed() -> bool {
    root_bin().is_file()
}

/// The helper on the system is older than this app's copy.
pub fn outdated() -> bool {
    std::fs::read_to_string(root_bin()).map(|t| t != SCRIPT).unwrap_or(false)
}

/// Installs (or updates) the helper: asks for the administrator's password once.
pub fn install() -> Result<(), String> {
    let deb = debs::build("hearth-memory-system", REV, "Hearth Memory: the RAM and the graphics card lending each other memory (root helper)", &files(), POSTINST)?;
    debs::install(&deb)
}

/// What this device can do and what's on, live. Before the helper is installed, the app's own copy answers.
pub fn status() -> Value {
    let bin = if installed() { root_bin() } else { own_copy() };
    let o = hearth_ui::run::blocking_here(&["python3".into(), "-I".into(), bin.to_string_lossy().to_string(), "status".into()]);
    o.json().filter(|v| v["ok"] == true).unwrap_or_else(|| serde_json::json!({"ok": false, "error": o.why()}))
}

fn own_copy() -> PathBuf {
    let d = crate::look::state_dir();
    let p = d.join("hearth-memory-root-status");
    if std::fs::read_to_string(&p).map(|t| t != SCRIPT).unwrap_or(true) {
        let _ = std::fs::create_dir_all(&d);
        let _ = hearth_ui::settings_file::write_text(&p, SCRIPT);
    }
    p
}

/// One of the helper's commands, as root (pkexec; no prompt for the person at the device, red flag 14's one-time
/// password was at install). Ok(its JSON) or Err(what went wrong, in words).
pub fn run(args: &[&str]) -> Result<Value, String> {
    if !installed() {
        return Err("Hearth Memory's helper isn't installed yet".into());
    }
    let mut cmd = vec!["pkexec".to_string(), root_bin().to_string_lossy().to_string()];
    cmd.extend(args.iter().map(|s| s.to_string()));
    let o = hearth_ui::run::blocking_here(&cmd);
    match o.json() {
        Some(v) if v["ok"] == true => Ok(v),
        Some(v) => Err(v["error"].as_str().unwrap_or("it didn't work").to_string()),
        None if o.code == 126 || o.code == 127 => Err("the administrator's password wasn't given".into()),
        None => Err(if o.why().is_empty() { "Hearth Memory's helper didn't answer".into() } else { o.why() }),
    }
}

#[allow(dead_code)]
pub fn exists(p: &str) -> bool {
    Path::new(p).exists()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_package_has_everything_the_helper_needs() {
        let f = files();
        let paths: Vec<&str> = f.iter().map(|x| x.0).collect();
        for p in [ROOT_BIN, "/usr/lib/systemd/system/hearth-memory-card.service", "/usr/lib/systemd/system-sleep/hearth-memory", "/usr/share/polkit-1/rules.d/49-hearth-memory-system.rules"] {
            assert!(paths.contains(&p), "{p}");
        }
        // the helper and the sleep hook run; the rest are read
        assert!(f.iter().filter(|x| x.2 == 0o755).count() == 2);
        assert!(SCRIPT.contains(&format!("REV = {REV}")), "the package's revision is the helper's");
        assert!(!POSTINST.contains("reboot"));
    }
}
