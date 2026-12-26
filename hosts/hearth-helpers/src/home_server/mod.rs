//! hearth-home-server: Settings › Home server (docs/HOME-SERVER.md). The same commands, JSON lines, files and exit codes
//! as the Python one. What isn't here yet (installing AI pictures and voices and their services, folder sync, signing in
//! to Tailscale, cleaning up files and so on) goes to the Python one before anything is read, written or run.
//!
//! Nothing here stops, removes or changes a server app or a container: those commands are all still the Python one's.

mod backups;
mod settings;
mod shares;
mod status;
mod system;
mod web;

use crate::common::py::*;
use crate::common::settings as sf;
use serde_json::{json, Value};
use settings::*;
use system::*;

/// Switches that start or stop one of your own AI services: still the Python one's.
const APP_SWITCHES: [&str; 4] = ["picturesOn", "voicesOn", "studioOn", "colibriOn"];

// What Server mode (server_mode/) uses of it.
pub use settings::{clock, config_home, digits, load, on_off, peek, state_home};
pub use status::quick;
pub use system::{root_helper, unit_active};

pub fn run(args: &[String]) -> i32 {
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    let stdin = std::env::var("HEARTH_INPUT").unwrap_or_default();
    match answer(&a, &stdin) {
        None => crate::switch::python_has_it("hearth-home-server"),
        Some(Ok(v)) => { crate::out!("{}", dumps(&v)); 0 }
        Some(Err(e)) => { crate::out!("error: {}", e.0); 1 }
    }
}

/// The answer to a command, or None for one that's still the Python one's.
fn answer(a: &[&str], stdin: &str) -> Option<Res<Value>> {
    let first = stdin.split('\n').next().unwrap_or("");
    let changed = |r: Res<bool>| r.and_then(|c| { let mut v = json!({"changed": c}); if c { v["applied"] = apply_now()?.into(); } Ok(v) });
    let applied = |r: Res<Obj>| r.and_then(|mut m| { m.insert("applied".into(), apply_now()?.into()); Ok(Value::from(m)) });
    let obj = |r: Res<Obj>| r.map(Value::from);
    let share = |p: &str, n: Option<&str>, c: &[&str]| applied(shares::add(p, n, c).map(|s| obj_or_empty(Some(&json!({"share": s})))));
    Some(match a {
        ["status"] => Ok(status::status()),
        ["quick"] => Ok(status::quick()),
        ["set", k, _] if APP_SWITCHES.contains(k) => return None,
        ["set", k, v] => set(k, v),
        ["quick-set", "lightMode", v @ ("on" | "off")] => set_key("lightMode", v).map(|c| json!({"changed": c})),
        ["resume", v @ ("on" | "off")] => resume(*v == "on"),
        ["seen", k] => status::mark_seen(k, ""),
        ["seen", k, d] => status::mark_seen(k, d),
        ["apply"] => obj(apply_now()),
        ["candidates"] => shares::candidates(),
        ["share-add", p] => share(p, None, &[]),
        ["share-add", p, n] => share(p, Some(n), &[]),
        ["share-whole", "drive", p, c @ ..] => share(p, None, c),
        ["share-whole", "home", c @ ..] if !c.is_empty() => share(&home(), None, c),
        ["share-whole", "system", c @ ..] if !c.is_empty() => share("/", None, c),
        ["share-set", id, k, v] => changed(shares::set(id, k, v, None)),
        ["share-set", id, k, v, c] => changed(shares::set(id, k, v, Some(c))),
        ["share-remove", id] => applied(shares::remove(id).map(|s| obj_or_empty(Some(&json!({"removed": s, "filesKept": true}))))),
        ["snapshots", id] => shares::snapshots(id),
        ["smb-password"] => smb_password(first),
        ["drives"] => obj(root(&["drives"], "")),
        ["format-plan", dev] => obj(root(&["format-plan", dev], "")),
        ["format"] => obj(root(&["format"], stdin)),
        ["ts-status"] => obj(ts_status()),
        ["ts-start"] => obj(root(&["tailscale", "start"], "")),
        ["ts-logout"] => ts(&["logout"], 20.0).map(|o| json!({"signedOut": o.code == 0})),
        ["ts-ping"] => ts_ping(),
        ["person-add", n] => applied(shares::person_add(n, first)),
        ["person-password", n] => shares::person_password(n, first),
        ["person-remove", n] => applied(shares::person_remove(n)),
        ["person-access", n, id, acc] => changed(shares::person_access(n, id, acc)),
        ["person-folder", n, v @ ("on" | "off")] => applied(shares::person_folder(n, *v == "on", None, None)),
        ["person-folder", n, v @ ("on" | "off"), base] => applied(shares::person_folder(n, *v == "on", Some(base), None)),
        ["person-quota", n, gb] => obj(shares::person_quota(n, gb)),
        ["backup-set", id, k, v] => changed(backups::set(id, k, v)),
        ["backup-share", id, sid, v @ ("on" | "off")] => changed(backups::share(id, sid, *v == "on")),
        ["backup-password", id] => backups::password(id, first),
        ["backup-remove", id] => applied(backups::remove(id)),
        ["backup-now", id] => obj(root(&["backup-now", id], "")),
        ["backup-snapshots", id] => obj(root(&["backup-snapshots", id], "")),
        ["backup-restore", id, snap, path] => obj(root(&["backup-restore"], &dumps(&json!({"id": id, "snapshot": snap, "path": path})))),
        ["backup-targets"] => Ok(backups::targets()),
        ["receive-path", p] => backups::receive_path(p).and_then(|c| {
            let mut v = json!({"changed": c});
            if c && truthy(g(&load(), "receive", "on")) { v["applied"] = apply_now()?.into(); }
            Ok(v)
        }),
        ["receive-add", n] => backups::receive_add(n),
        ["receive-remove", u] => backups::receive_remove(u),
        ["alerts-test"] => obj(root(&["alerts", "test"], "")),
        ["alert-peer", n, v @ ("on" | "off")] => changed(backups::alert_peer(n, *v == "on")),
        ["ups-status"] => obj(root(&["ups-status"], "")),
        ["svc-fix", n @ ("ollama" | "jellyfin")] => obj(root(&["app-fix", n], "")),
        ["svc-log", n @ ("ollama" | "jellyfin" | "kokoro")] => svc_log(n),
        ["web-password"] => web::password(first),
        ["link-add"] => match serde_json::from_str(if stdin.is_empty() { "{}" } else { stdin }) { Ok(v) => obj(web::link_add(&v)), Err(e) => fail(e.to_string()) },
        ["link-remove", id] => obj(web::link_remove(id)),
        ["dropoff", v @ ("on" | "off")] => web::dropoff(None, Some(*v == "on")).map(|c| json!({"changed": c})),
        ["dropoff-path", p] => web::dropoff(Some(p), None).map(|c| json!({"changed": c})),
        ["guard-reset"] => root(&["guard-reset"], "").and_then(|_| Ok(json!({"reset": true, "applied": apply_now()?}))),
        _ => return None,
    })
}

/// Your sharing password goes straight to the root helper; only when you set it is kept.
fn smb_password(pw: &str) -> Res<Value> {
    shares::long_enough(pw)?;
    root(&["smb-password"], &format!("{pw}\n"))?;
    sf::merge_json(&settings_path(), &obj_or_empty(Some(&json!({"smbPasswordSet": now_ms()}))))?;
    Ok(json!({"set": true}))
}

/// What the root helper is asked to make true (it checks all of it again); never a password.
fn apply_payload(data: &Obj) -> Value {
    let yes = |v: Option<&Value>| v == Some(&Value::Bool(true));
    let path_of = |id: &Value| rows(data, "shares").filter(|s| s.get("id") == Some(id)).last().map(|s| s_of(s.get("path"))).filter(|p| !p.is_empty());
    let jobs: Vec<Obj> = rows(data, "backups").map(|j| {
        let mut b: Obj = ["id", "name", "target", "every", "at", "day", "keep", "on"].iter().filter_map(|k| Some((k.to_string(), j.get(*k).filter(|v| !v.is_null())?.clone()))).collect();
        b.insert("paths".into(), list(j.get("shares")).iter().filter_map(path_of).map(Value::from).collect());
        b
    }).collect();
    let people: Vec<Value> = rows(data, "people").map(|p| json!({"name": p.get("name"), "folder": s_of(p.get("folder"))})).collect();
    let mode = peek(&config_home().join("nimbus/server-mode.json"));
    // The small AI model while you play: your choice, or (not chosen yet) on when Server mode is on.
    let mut ai = obj_or_empty(data.get("ai"));
    if !ai.get("small").is_some_and(Value::is_boolean) { ai.insert("small".into(), yes(mode.get("on")).into()); }
    let shares: Vec<&Obj> = rows(data, "shares").filter(|s| is_on(s)).collect();
    json!({"shares": shares, "tsOnly": data["tsOnly"], "tsBoot": data["tsBoot"], "snapshots": data["snapshots"], "keep": data["keep"], "lightMode": data["lightMode"],
        "people": people, "backups": jobs, "receive": {"on": yes(g(data, "receive", "on")), "path": s_of(g(data, "receive", "path"))},
        "alerts": data.get("alerts"), "power": data.get("power"), "media": data.get("media"), "ai": ai, "guard": data.get("guard"),
        "pictures": data.get("pictures"), "voices": data.get("voices"), "studio": data.get("studio"), "colibri": data.get("colibri"),
        "serverWeb": yes(mode.get("web").and_then(|w| w.get("on")))})
}
/// Makes the system match your settings. What happened is kept in a state file, never in your settings.
fn apply_now() -> Res<Obj> {
    let r = root(&["apply"], &dumps(&apply_payload(&load())));
    let state = match &r { Ok(v) => json!({"ok": true, "at": now_ms(), "result": v}), Err(e) => json!({"ok": false, "at": now_ms(), "error": e.0}) };
    let _ = sf::write_json(&applied_path(), &state);
    r
}

fn set(key: &str, raw: &str) -> Res<Value> {
    let changed = set_key(key, raw)?;
    let mut v = json!({"changed": changed});
    if changed { v["applied"] = side_effect(key, raw == "on")?.into(); }
    Ok(v)
}
/// What a switch does besides saving it.
fn side_effect(key: &str, on: bool) -> Res<Obj> {
    match key {
        "exitNode" => {
            root(&["exit-node", if on { "on" } else { "off" }], "")?;
            let o = ts(&["set", if on { "--advertise-exit-node=true" } else { "--advertise-exit-node=false" }], 10.0)?;
            if o.code != 0 { return fail(format!("Tailscale didn't take it: {}", cut(o.err.trim().lines().last().unwrap_or("sign in first"), 200))); }
        }
        "taildropReceive" => { cmd(&["systemctl", "--user", if on { "enable" } else { "disable" }, "--now", "hearth-taildrop.service"], 30.0); }
        "wakeFromAway" if on => {
            let mut notes = Vec::new();
            for (iface, _) in wired_cards() { let n = get_or(&root(&["wol", &iface], "")?, "note", ""); if truthy(Some(&n)) { notes.push(n); } }
            return Ok(obj_or_empty(Some(&json!({"notes": notes}))));
        }
        "webOn" | "webReach" => return Ok(web::apply()),
        _ if applies(key) => return apply_now(),
        _ => {}
    }
    Ok(Obj::new())
}

/// The service's last lines for Show log: read as you when the log lets you, else through the root helper. AI voices is
/// your own user service, so its log is yours.
fn svc_log(name: &str) -> Res<Value> {
    let (mine, unit) = (name == "kokoro", format!("hearth-{name}.service"));
    let mut c = vec!["journalctl"];
    if mine { c.push("--user"); }
    c.extend(["-u", &unit, "-n", "40", "--no-pager", "-o", "short-iso"]);
    let mut lines: Vec<String> = Vec::new();
    if let Some(o) = ask(&c, 15.0) {
        lines = o.out.lines().filter(|l| !l.trim().is_empty() && !l.starts_with("-- No entries")).map(|l| cut(l, 300)).collect();
        if o.code == 0 && !lines.iter().all(|l| l.starts_with("Hint:") || l.starts_with("No journal files")) {
            return Ok(json!({"app": name, "lines": lines.split_off(lines.len().saturating_sub(40))}));
        }
    }
    let nothing = json!(["Nothing in the log yet"]);
    if mine { return Ok(json!({"app": name, "lines": if lines.is_empty() { nothing } else { json!(lines) }})); }
    let r = root(&["app-log", name], "")?;
    Ok(json!({"app": name, "lines": r.get("lines").filter(|l| truthy(Some(l))).cloned().unwrap_or(nothing)}))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A command that touches a server app, a container, an install or a sign-in is never answered here.
    #[test]
    fn what_isnt_moved_goes_to_the_python_one_untouched() {
        for c in ["set voicesOn off", "set picturesOn on", "set studioOn on", "set colibriOn off", "ai-run kokoro", "ai-run comfyui", "voices-install", "voices-remove",
                  "voices-takeover", "voices-giveback", "svc-fix kokoro", "pictures-install", "pictures-remove", "pictures-remove models sure really-sure", "video-remove",
                  "ltx-remove", "studio-remove", "app-install ollama", "app-remove jellyfin", "ai", "ai-pull x", "ai-remove x", "services", "home-ai", "sync-status",
                  "sync-remove x", "ts-login", "ts-signin", "ts-send a", "restore a b", "restore-copy a b", "backup-add", "files-recycle", "fix ts-only", "studio-key", "", "nonsense",
                  "status extra", "share-whole home", "share-whole nonsense x"] {
            let a: Vec<&str> = c.split_whitespace().collect();
            assert!(answer(&a, "").is_none(), "{c}");
        }
    }
}
