//! What a home server still needs after a move from Hearth OS on Debian (moving.rs), done by this Hearth itself at its first starts: the programs that
//! come from the Hearth Store (Podman, restic...), and its switches made true once from the person's own settings, as Settings' "apply" does. The person
//! said yes to it with the move, so no password is asked again. What's left for a person is only said (`state`), each step as it really is.
//!
//! The move leaves a note (`NOTE`); without one this does nothing. Nothing of a person's settings is ever changed here.

use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

use serde_json::{json, Value};

use crate::install::{e2s, R};

pub const NOTE: &str = "/data/system/server-finish.json";
const HELPER: &str = "/usr/libexec/nimbus/hearth-home-server-helper";
const SETTINGS: &str = ".config/nimbus/home-server.json";
/// Without internet it tries again every minute, for this many; then at the next start.
const MINUTES: u32 = 30;

fn read(p: &Path) -> Option<Value> {
    serde_json::from_slice(&std::fs::read(p).ok()?).ok()
}

/// The Store's programs that somebody's home server uses. `tailscale`: this PC has a place in a Tailscale network.
pub fn programs(home: &Path, tailscale: bool) -> Vec<&'static str> {
    let s = read(&home.join(SETTINGS)).unwrap_or_default();
    let some = |k: &str| s[k].as_array().is_some_and(|a| !a.is_empty());
    let on = |k: &str| s[k]["on"] == true;
    let kinds: Vec<&str> = s["backups"].as_array().into_iter().flatten().filter_map(|b| b["target"]["kind"].as_str()).collect();
    let apps = read(&home.join(".config/nimbus/server-apps.json")).is_some_and(|a| a["apps"].as_object().is_some_and(|m| m.values().any(|x| x["on"] == true)));
    let own = ["vaultwarden", "nextcloud", "homeassistant"].iter().any(|n| home.join(format!(".local/state/nimbus/oss-server/{n}.ready")).exists());
    let mut v = Vec::new();
    v.extend(tailscale.then_some("tailscale"));
    v.extend((apps || own || on("voices")).then_some("podman"));
    v.extend(some("syncs").then_some("syncthing"));
    v.extend((some("backups") || on("receive")).then_some("restic"));
    v.extend((kinds.iter().any(|k| *k != "drive") || on("receive")).then_some("rclone"));
    v
}

/// What the move writes down for it.
pub fn note(user: &str, programs: &[&str]) -> Value {
    json!({"user": user, "programs": programs, "failed": {}, "applied": false, "done": false})
}

fn there(id: &str) -> bool {
    Path::new("/data/system/extras").join(id).is_dir() || [format!("/usr/bin/{id}"), format!("/bin/{id}")].iter().any(|p| Path::new(p).exists())
}

fn is_there(note: &Value, there: impl Fn(&str) -> bool) -> (Vec<String>, Vec<String>) {
    note["programs"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).partition(|p| there(p))
}

/// The steps, for a page: each with what it's doing now. "ready" | "getting" | "waits" (with why) | "you" (only a person can).
pub fn steps(note: &Value, have: impl Fn(&str) -> bool, sign_in: bool) -> Value {
    let (ready, missing) = is_there(note, have);
    let mut v: Vec<Value> = ready.iter().map(|p| json!({"id": p, "state": "ready"})).collect();
    v.extend(missing.iter().map(|p| match note["failed"][p].as_str() {
        Some(why) => json!({"id": p, "state": "waits", "why": why}),
        None => json!({"id": p, "state": "getting"}),
    }));
    v.push(match (note["applied"] == true, note["failed"]["server"].as_str()) {
        (_, Some(why)) => json!({"id": "server", "state": "waits", "why": why}),
        (true, _) => json!({"id": "server", "state": "ready"}),
        _ => json!({"id": "server", "state": "getting"}),
    });
    if sign_in {
        v.push(json!({"id": "tailscale-sign-in", "state": "you"}));
    }
    let done = v.iter().all(|s| s["state"] == "ready");
    json!({"steps": v, "done": done})
}

pub fn state() -> Value {
    let Some(note) = read(Path::new(NOTE)) else { return json!({"steps": [], "done": true}) };
    // (Tailscale keeps this PC's name from Debian; only when its maker's server doesn't take it any more somebody has to sign in)
    let sign_in = Command::new("/run/hearth/extras/bin/tailscale").args(["status", "--json"]).stdin(Stdio::null()).output().ok().and_then(|o| serde_json::from_slice::<Value>(&o.stdout).ok()).is_some_and(|j| j["BackendState"] == "NeedsLogin");
    steps(&note, there, sign_in)
}

fn last_line(b: &[u8]) -> String {
    let t = String::from_utf8_lossy(b).into_owned();
    t.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("it didn't say why").trim().trim_start_matches("error: ").chars().take(300).collect()
}

/// The home server's switches made true from the person's settings: read as the person, done by the helper that Settings asks too.
fn apply(user: &str) -> R<()> {
    let passwd = std::fs::read_to_string("/etc/passwd").map_err(e2s)?;
    let l: Vec<&str> = passwd.lines().map(|l| l.split(':').collect::<Vec<_>>()).find(|l| l.len() > 6 && l[0] == user).ok_or("there's no such person")?;
    let (uid, gid, home): (u32, u32, &str) = (l[2].parse().map_err(e2s)?, l[3].parse().map_err(e2s)?, l[5]);
    // Never the defaults (everything off) in place of settings that can't be read.
    match std::fs::read(Path::new(home).join(SETTINGS)) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(format!("the home server's settings can't be read ({e})")),
        Ok(b) => serde_json::from_slice::<Value>(&b).map_err(|_| "the home server's settings can't be read")?,
    };
    let asked = Command::new("/usr/bin/python3").args(["/usr/share/nimbus/desktop/shell/hearth-home-server", "payload"]).uid(uid).gid(gid).env("HOME", home).env("USER", user).current_dir("/").stdin(Stdio::null()).output().map_err(e2s)?;
    if !asked.status.success() {
        return Err(last_line(&asked.stdout));
    }
    let mut c = Command::new(HELPER).arg("apply").env("PKEXEC_UID", uid.to_string()).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(e2s)?;
    std::io::Write::write_all(&mut c.stdin.take().ok_or("it takes nothing")?, &asked.stdout).map_err(e2s)?;
    let o = c.wait_with_output().map_err(e2s)?;
    let said: Value = String::from_utf8_lossy(&o.stdout).lines().rev().find_map(|l| serde_json::from_str(l).ok()).unwrap_or_default();
    if said["ok"] == true { Ok(()) } else { Err(said["error"].as_str().unwrap_or("it didn't say why").to_string()) }
}

/// Goes on with it until all is done, or half an hour has gone by.
pub fn run() -> R<()> {
    let file = Path::new(NOTE);
    let Some(mut note) = read(file) else { return Ok(()) };
    if note["done"] == true {
        return Ok(());
    }
    let keep = |n: &Value| crate::etc::replace(file, &(n.to_string() + "\n"), 0o644).map_err(e2s);
    let user = note["user"].as_str().unwrap_or_default().to_string();
    for minute in 0..=MINUTES {
        if minute > 0 {
            std::thread::sleep(Duration::from_secs(60));
        }
        let was = note.clone();
        let mut new = false;
        for p in is_there(&note, there).1 {
            println!("[hearth-move] the home server needs {p}: getting it");
            let o = Command::new("/bin/hearth-extra").args(["install", &p]).stdin(Stdio::null()).output().map_err(e2s)?;
            if o.status.success() && there(&p) {
                new = true;
                if let Some(f) = note["failed"].as_object_mut() {
                    f.remove(&p);
                }
            } else {
                note["failed"][&p] = last_line(if o.stdout.is_empty() { &o.stderr } else { &o.stdout }).into();
            }
        }
        // (once with what's there: shared folders don't wait for a download; and again when a program came)
        if note["applied"] != true || new {
            match apply(&user) {
                Ok(()) => {
                    note["applied"] = true.into();
                    if let Some(f) = note["failed"].as_object_mut() {
                        f.remove("server");
                    }
                }
                Err(e) => note["failed"]["server"] = e.into(),
            }
        }
        note["done"] = steps(&note, there, false)["done"].clone();
        if note != was {
            keep(&note)?;
            println!("[hearth-move] the home server: {}", steps(&note, there, false));
        }
        if note["done"] == true {
            return Ok(());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_programs_somebody_used_are_got() {
        let d = std::env::temp_dir().join(format!("hearth-finish-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join(".config/nimbus")).unwrap();
        assert!(programs(&d, false).is_empty());
        let set = |v: Value| std::fs::write(d.join(SETTINGS), v.to_string()).unwrap();
        set(json!({"shares": [{"id": "a"}], "syncs": [], "backups": [{"target": {"kind": "drive"}}]}));
        assert_eq!(programs(&d, true), ["tailscale", "restic"]);
        set(json!({"syncs": [{"id": "x"}], "backups": [{"target": {"kind": "cloud"}}], "voices": {"on": true}}));
        assert_eq!(programs(&d, false), ["podman", "syncthing", "restic", "rclone"]);
        set(json!({}));
        std::fs::write(d.join(".config/nimbus/server-apps.json"), r#"{"apps": {"immich": {"on": false}}}"#).unwrap();
        assert!(programs(&d, false).is_empty());
        std::fs::write(d.join(".config/nimbus/server-apps.json"), r#"{"apps": {"immich": {"on": true}}}"#).unwrap();
        assert_eq!(programs(&d, false), ["podman"]);
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_step_is_only_ready_when_it_is() {
        let mut n = note("sam", &["podman", "restic"]);
        let s = steps(&n, |p| p == "restic", false);
        assert_eq!((s["steps"].as_array().unwrap().len(), &s["done"]), (3, &json!(false)));
        assert_eq!(s["steps"][0], json!({"id": "restic", "state": "ready"}));
        assert_eq!(s["steps"][1], json!({"id": "podman", "state": "getting"}));
        n["failed"]["podman"] = "no internet".into();
        n["applied"] = true.into();
        assert_eq!(steps(&n, |p| p == "restic", false)["steps"][1], json!({"id": "podman", "state": "waits", "why": "no internet"}));
        assert_eq!(steps(&n, |_| true, false)["done"], true);
        assert_eq!(steps(&n, |_| true, true)["done"], false);
    }
}
