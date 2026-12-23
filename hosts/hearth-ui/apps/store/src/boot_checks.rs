//! Store › Boot checks (the hearth-boot-checks part; the owner chose the Store route, Dec 12, 2026): the fixed
//! hearth-etc-guard put in front of the image's own one, from /etc, with the admin password once. The same one-time
//! hearth-admin install as Session › Set up sign-in (main.rs signin_*): the part's .deb through `hearth-admin
//! deb-install`, which every 1.18 image has, kept across updates by hearth-unlock. Before asking for the password the
//! Store runs the part's own dry runs (hearth-boot-checks-setup.py check) and stops if anything is unexpected; the
//! package's postinst runs them again as administrator. Undo ("Put back the built-in boot check") removes the package.
//! Everything shown is read live from /etc and the image (red flag 18); it's used from the next restart, and nothing
//! here restarts the PC (red flag 14).

use hearth_store::parts;
use std::path::{Path, PathBuf};

pub const PART: &str = "hearth-boot-checks";
const PACKAGE: &str = "hearth-boot-checks";
const WRAPPER: &str = "/etc/systemd/system-generators/hearth-etc-guard";
const LOGIC: &str = "/etc/hearth/boot-checks/hearth-etc-guard";
const BUILTIN: &str = "/usr/lib/systemd/system-generators/hearth-etc-guard";
const STATUS: &str = "/var/lib/hearth/boot-checks/status.json";
const INSTALLED_SETUP: &str = "/usr/libexec/hearth-boot-checks/hearth-boot-checks-setup.py";
const MARK: &str = "# hearth-boot-checks: the Store's boot check";
/// A start with Firebox counts as good for the automatic fallback (the image's own hearth-boot-guard may not know it).
const GOOD: &str = "/etc/systemd/system/hearth-boot-good-firebox.service";
const GOOD_FILE: &str = "hearth-boot-good-firebox.service";
const GUARD: &str = "/usr/libexec/nimbus/hearth-boot-guard";
const DEB: &str = "hearth-boot-checks.deb";
const SETUP: &str = "hearth-boot-checks-setup.py";

/// `# hearth-etc-guard-version: N` in a generator (the 1.18.0 one has none).
pub fn version_of(text: &str) -> Option<u32> {
    text.lines().find_map(|l| l.strip_prefix("# hearth-etc-guard-version: ")).and_then(|v| v.trim().parse().ok())
}

/// The Store copy's folder, when it holds the package.
pub fn copy() -> Option<PathBuf> {
    parts::copy_dir(PART).filter(|d| d.join(DEB).is_file() && d.join(SETUP).is_file())
}

fn ours_version() -> Option<u32> {
    copy().and_then(|d| std::fs::read_to_string(d.join("hearth-etc-guard")).ok()).and_then(|t| version_of(&t))
}

/// This Hearth OS's automatic fallback is there and doesn't know Firebox.
fn good_needed() -> bool {
    std::fs::read_to_string(GUARD).is_ok_and(|t| !t.contains("firebox"))
}

/// The image has both fixes: nothing for the Store to add.
pub fn built_in() -> bool {
    check_built_in() && !good_needed()
}

/// The image's own check already has the fix (as new as the Store's copy, or version 2 when there's no copy).
fn check_built_in() -> bool {
    let have = std::fs::read_to_string(BUILTIN).ok().and_then(|t| version_of(&t));
    matches!(have, Some(h) if h >= ours_version().unwrap_or(2))
}

/// Ours is in /etc now (read live).
pub fn on() -> bool {
    (std::fs::read_to_string(WRAPPER).is_ok_and(|t| t.contains(MARK)) && Path::new(LOGIC).is_file())
        || (check_built_in() && Path::new(GOOD).is_file())
}

/// Something that isn't ours is at the wrapper's place: Hearth leaves it alone.
pub fn foreign() -> bool {
    std::fs::symlink_metadata(WRAPPER).is_ok() && !std::fs::read_to_string(WRAPPER).is_ok_and(|t| t.contains(MARK))
}

/// The copy in /etc is older than the Store's (an update was downloaded since it was turned on).
pub fn outdated() -> bool {
    let new = copy().and_then(|d| std::fs::read(d.join(GOOD_FILE)).ok());
    if good_needed() && new.is_some() && std::fs::read(GOOD).ok() != new {
        return true;
    }
    match (std::fs::read(LOGIC), copy().and_then(|d| std::fs::read(d.join("hearth-etc-guard")).ok())) {
        (Ok(a), Some(b)) => a != b,
        _ => false,
    }
}

/// Written since this start: it's used from the next restart, not yet now.
pub fn waiting_for_restart() -> bool {
    let Ok(m) = std::fs::metadata(WRAPPER).and_then(|m| m.modified()) else { return false };
    let since = m.duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    boot_time().is_some_and(|b| since >= b)
}

fn boot_time() -> Option<u64> {
    std::fs::read_to_string("/proc/stat").ok()?.lines().find_map(|l| l.strip_prefix("btime ")).and_then(|v| v.trim().parse().ok())
}

/// The package's own installer is on this PC (the layer of packages you added is mounted).
fn package_here() -> bool {
    Path::new(INSTALLED_SETUP).is_file()
}

/// The last thing the installer said (on, off, refused, retired) and its words.
pub fn status() -> Option<(String, String)> {
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(STATUS).ok()?).ok()?;
    let s = v.get("state")?.as_str()?.to_string();
    let m = v.get("message").and_then(|m| m.as_str()).unwrap_or("").to_string();
    let when = v.get("when").and_then(|w| w.as_str()).unwrap_or("");
    let day = when.split('T').next().unwrap_or("");
    Some((s, if day.is_empty() { m } else { format!("{m} ({day})") }))
}

/// Where the focus goes back to on the card: its main button.
pub fn focus_after() -> &'static str {
    if on() { "boot-off" } else { "boot-on" }
}

/// The part's dry runs, as you: a made-up system, the fallback, and this PC's own /etc.
pub fn check_command(copy: &Path) -> std::process::Command {
    let mut cmd = std::process::Command::new("/usr/bin/python3");
    cmd.arg("-I").arg(copy.join(SETUP)).arg("check").arg("--payload").arg(copy);
    cmd
}

/// The one-time install (on) or Put back the built-in boot check (off), through the existing hearth-admin commands.
pub fn admin_command(enable: bool, deb: Option<&Path>) -> Result<std::process::Command, String> {
    let mut cmd = std::process::Command::new("pkexec");
    cmd.arg("/usr/libexec/nimbus/hearth-admin");
    if enable {
        let deb = deb.ok_or("Get Boot checks in the Store first.")?;
        cmd.arg("deb-install").arg(deb);
    } else {
        cmd.args(["deb-remove", PACKAGE]);
    }
    Ok(cmd)
}

fn first_words(out: &std::process::Output) -> Option<String> {
    let stderr = String::from_utf8_lossy(&out.stderr);
    stderr.lines().rev().map(str::trim).find(|l| !l.is_empty()).map(str::to_string)
}

fn dry_run(copy: &Path) -> Result<(), String> {
    let out = check_command(copy).output().map_err(|_| "Hearth couldn't run the boot check's test runs. Try again.")?;
    if out.status.success() {
        return Ok(());
    }
    Err(first_words(&out).map(|w| format!("{w} Nothing was changed.")).unwrap_or_else(|| "The boot check's test runs didn't pass. Nothing was changed.".into()))
}

/// Turn it on (true) or put the built-in one back (false); Ok(on) once /etc really is that way.
pub fn change(enable: bool) -> Result<bool, String> {
    if crate::signin_locked() {
        return Err(crate::SIGNIN_LOCKED.into());
    }
    if enable {
        let dir = copy().ok_or("Get Boot checks in the Store first.")?;
        dry_run(&dir)?;
        crate::run_signin_command(admin_command(true, Some(&dir.join(DEB)))?)?;
        if !on() || outdated() {
            // The package installed, but its own checks (as administrator) said no: their words are in the status.
            return Err(status().map(|(_, m)| m).unwrap_or_else(|| "The boot check couldn't be verified in /etc. The built-in one is used.".into()));
        }
        Ok(true)
    } else {
        if !package_here() {
            // Its installer isn't here (put back by hand, or the package list was reset): install then remove it,
            // which takes our files away.
            let dir = copy().ok_or("Get Boot checks in the Store first: it's needed to take the boot check off.")?;
            crate::run_signin_command(admin_command(true, Some(&dir.join(DEB)))?)?;
        }
        crate::run_signin_command(admin_command(false, None)?)?;
        if on() {
            return Err("The Store's boot check is still in /etc. Try again.".into());
        }
        Ok(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_lines() {
        assert_eq!(version_of("#!/bin/sh\n# hearth-etc-guard-version: 2\n"), Some(2));
        assert_eq!(version_of("#!/bin/sh\n# Hearth OS 1.18.0\n"), None);
    }

    #[test]
    fn admin_commands_are_the_existing_package_ones() {
        let deb = Path::new("/home/c/.local/share/hearth/parts/hearth-boot-checks/1.18.1/hearth-boot-checks.deb");
        let cmd = admin_command(true, Some(deb)).unwrap();
        assert_eq!(cmd.get_program(), "pkexec");
        let args: Vec<_> = cmd.get_args().map(|a| a.to_str().unwrap()).collect();
        assert_eq!(args, ["/usr/libexec/nimbus/hearth-admin", "deb-install", deb.to_str().unwrap()]);
        let cmd = admin_command(false, None).unwrap();
        let args: Vec<_> = cmd.get_args().map(|a| a.to_str().unwrap()).collect();
        assert_eq!(args, ["/usr/libexec/nimbus/hearth-admin", "deb-remove", "hearth-boot-checks"]);
        assert!(admin_command(true, None).is_err(), "never installs without the Store's copy");
    }

    #[test]
    fn the_dry_run_runs_as_you_from_the_stores_copy() {
        let cmd = check_command(Path::new("/c/1.18.1"));
        assert_eq!(cmd.get_program(), "/usr/bin/python3");
        let args: Vec<_> = cmd.get_args().map(|a| a.to_str().unwrap()).collect();
        assert_eq!(args, ["-I", "/c/1.18.1/hearth-boot-checks-setup.py", "check", "--payload", "/c/1.18.1"]);
    }
}
