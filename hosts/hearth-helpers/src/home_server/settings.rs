//! home-server.json: your choices, with the defaults filled in when it's read and only what you change written.

use crate::common::py::*;
use crate::common::settings as sf;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub fn config_home() -> PathBuf { env_or("XDG_CONFIG_HOME", || PathBuf::from(home()).join(".config")) }
pub fn state_home() -> PathBuf { env_or("XDG_STATE_HOME", || PathBuf::from(home()).join(".local/state")) }
pub fn runtime_dir() -> PathBuf { env_or("XDG_RUNTIME_DIR", std::env::temp_dir) }
pub fn settings_path() -> PathBuf { config_home().join("nimbus/home-server.json") }
fn state(name: &str) -> PathBuf { state_home().join("nimbus").join(name) }
pub fn applied_path() -> PathBuf { state("home-server-applied.json") }
pub fn seen_path() -> PathBuf { state("home-server-seen.json") }
pub fn links_path() -> PathBuf { state("home-server-links.json") }
pub fn web_path() -> PathBuf { state("home-server-web.json") }
pub fn recycled_path() -> PathBuf { state("home-server-recycled.json") }
pub fn home_ai_path() -> PathBuf { state("home-ai.json") }
fn at(env: &str, d: &str) -> PathBuf { env_or(env, || d.into()) }
pub fn backup_state() -> PathBuf { at("HEARTH_HOME_SERVER_BACKUP_STATE", "/var/lib/hearth/home-server-backups.json") }
pub fn alert_state() -> PathBuf { at("HEARTH_HOME_SERVER_ALERT_STATE", "/var/lib/hearth/home-server-alerts.json") }
pub fn services_state() -> PathBuf { at("HEARTH_HOME_SERVER_SERVICES_STATE", "/run/hearth/home-server-services.json") }
pub fn seen_sys() -> PathBuf { at("HEARTH_HOME_SERVER_SEEN_SYS", "/var/lib/hearth/home-server-seen.json") }
pub fn guard_state() -> PathBuf { at("HEARTH_HOME_SERVER_GUARD_STATE", "/var/lib/hearth/home-server-guard.json") }

/// A state file as it is ({} when missing or damaged): never repaired, never written.
pub fn peek(p: &Path) -> Obj {
    std::fs::read(p).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).and_then(|v| v.as_object().cloned()).unwrap_or_default()
}

pub fn defaults() -> Obj {
    obj_or_empty(Some(&json!({
        "lightMode": true, "shares": [], "tsOnly": false, "tsBoot": false, "exitNode": false, "taildropReceive": false,
        "wakeFromAway": false, "snapshots": false, "keep": {"hourly": 24, "daily": 14, "weekly": 8}, "showHidden": false,
        "ccDays": 30, "setupDone": false, "showAdult": false, "smbPasswordSet": 0,
        "people": [], "backups": [], "receive": {"on": false, "path": "", "devices": []}, "syncs": [],
        "alerts": {"on": false, "smart": true, "full": true, "fullPct": 90, "backup": true, "mirror": true, "tailscale": false, "peers": []},
        "power": {"sleepIdle": 0, "keepAwake": false, "spinDown": 0, "schedule": false, "sleepAt": "01:00", "wakeAt": "07:00", "ups": false,
                  "night": false, "nightAt": "03:30", "history": false},
        "media": {"on": false, "reach": "home", "pause": false},
        "ai": {"on": false, "unload": true, "pause": false, "small": null},
        "web": {"on": false, "reach": "tailscale"}, "dropoff": {"on": false, "path": ""}, "links": [],
        "guard": {"on": false, "limit": 1000}, "pictures": {"on": false, "pause": true}, "voices": {"on": false, "pause": false},
        "studio": {"on": false, "pause": true}, "colibri": {"on": false, "pause": true}
    })))
}

pub fn load() -> Obj {
    let mut m = sf::read(&settings_path()).map().unwrap_or_default();
    sf::with_defaults(&mut m, &defaults());
    m
}

const BOOL_KEYS: [&str; 10] = ["lightMode", "tsOnly", "tsBoot", "exitNode", "taildropReceive", "wakeFromAway", "snapshots", "showHidden", "setupDone", "showAdult"];
const KEEP: [(&str, &str, i64); 3] = [("keepHourly", "hourly", 168), ("keepDaily", "daily", 90), ("keepWeekly", "weekly", 104)];

enum Kind { Bool, Time, Ints(&'static [i64]), Words(&'static [&'static str]) }
use Kind::*;
/// Settings inside a group: KEY -> (group, its key, what it takes). Only that key is written.
const NESTED: &[(&str, &str, &str, Kind)] = &[
    ("alertsOn", "alerts", "on", Bool), ("alertSmart", "alerts", "smart", Bool), ("alertFull", "alerts", "full", Bool),
    ("alertFullPct", "alerts", "fullPct", Ints(&[80, 85, 90, 95])), ("alertBackup", "alerts", "backup", Bool),
    ("alertMirror", "alerts", "mirror", Bool), ("alertTailscale", "alerts", "tailscale", Bool),
    ("sleepIdle", "power", "sleepIdle", Ints(&[0, 30, 60, 120, 240])), ("keepAwake", "power", "keepAwake", Bool),
    ("spinDown", "power", "spinDown", Ints(&[0, 10, 20, 30, 60])), ("schedule", "power", "schedule", Bool),
    ("sleepAt", "power", "sleepAt", Time), ("wakeAt", "power", "wakeAt", Time), ("ups", "power", "ups", Bool),
    ("night", "power", "night", Bool), ("nightAt", "power", "nightAt", Words(&["02:30", "03:30", "04:30", "05:30"])),
    ("powerHistory", "power", "history", Bool), ("receiveOn", "receive", "on", Bool),
    ("mediaOn", "media", "on", Bool), ("mediaReach", "media", "reach", Words(&["home", "tailscale"])), ("mediaPause", "media", "pause", Bool),
    ("aiOn", "ai", "on", Bool), ("aiUnload", "ai", "unload", Bool), ("aiPause", "ai", "pause", Bool), ("aiSmall", "ai", "small", Bool),
    ("aiSmallModel", "ai", "smallModel", Words(&["qwen3:14b", "huihui_ai/qwen3-abliterated:14b"])),
    ("webOn", "web", "on", Bool), ("webReach", "web", "reach", Words(&["home", "tailscale"])),
    ("guardOn", "guard", "on", Bool), ("guardLimit", "guard", "limit", Ints(&[500, 1000, 5000])),
    ("picturesOn", "pictures", "on", Bool), ("picturesPause", "pictures", "pause", Bool),
    ("voicesOn", "voices", "on", Bool), ("voicesPause", "voices", "pause", Bool),
    ("studioOn", "studio", "on", Bool), ("studioPause", "studio", "pause", Bool),
    ("colibriOn", "colibri", "on", Bool), ("colibriPause", "colibri", "pause", Bool),
];
fn nested(key: &str) -> Option<&'static (&'static str, &'static str, &'static str, Kind)> { NESTED.iter().find(|n| n.0 == key) }

/// Whether changing KEY asks the root helper to apply everything again.
pub fn applies(key: &str) -> bool { ["lightMode", "tsOnly", "tsBoot", "snapshots"].contains(&key) || KEEP.iter().any(|k| k.0 == key) || nested(key).is_some() }

pub fn on_off(raw: &str) -> Res<bool> { match raw { "on" => Ok(true), "off" => Ok(false), _ => fail("on or off") } }
/// 1 to `digits` plain digits, as a number.
pub fn digits(raw: &str, digits: usize) -> Option<i64> {
    if raw.is_empty() || raw.len() > digits || !raw.bytes().all(|b| b.is_ascii_digit()) { return None; }
    raw.parse().ok()
}
/// HH:MM on a 24-hour clock.
pub fn clock(raw: &str) -> bool {
    let b = raw.as_bytes();
    b.len() == 5 && b[2] == b':' && [0, 1, 3, 4].iter().all(|&i| b[i].is_ascii_digit()) && &raw[..2] < "24" && b[3] < b'6'
}

pub fn value(key: &str, data: &Obj) -> Value {
    if let Some(k) = KEEP.iter().find(|k| k.0 == key) { return data.get("keep").and_then(|v| v.get(k.1)).cloned().unwrap_or_default(); }
    if let Some(n) = nested(key) { return data.get(n.1).and_then(|v| v.get(n.2)).cloned().unwrap_or_default(); }
    data.get(key).cloned().unwrap_or_default()
}

fn parse(key: &str, raw: &str) -> Res<Value> {
    if BOOL_KEYS.contains(&key) { return on_off(raw).map(Value::from); }
    if let Some(k) = KEEP.iter().find(|k| k.0 == key) {
        return match digits(raw, 3) { Some(n) if n <= k.2 => Ok(n.into()), _ => fail(format!("a number from 0 to {}", k.2)) };
    }
    if key == "ccDays" { return match digits(raw, 3) { Some(n) if (1..=365).contains(&n) => Ok(n.into()), _ => fail("1 to 365 days") }; }
    let Some(n) = nested(key) else { return fail("Unknown setting") };
    match &n.3 {
        Bool => on_off(raw).map(Value::from),
        Time => if clock(raw) { Ok(raw.into()) } else { fail("a time like 07:00") },
        Words(w) => if w.contains(&raw) { Ok(raw.into()) } else { fail(format!("one of {}", w.join(", "))) },
        Ints(w) => match digits(raw, 4) {
            Some(v) if w.contains(&v) => Ok(v.into()),
            _ => fail(format!("one of {}", w.iter().map(i64::to_string).collect::<Vec<_>>().join(", "))),
        },
    }
}

/// Saves one setting, only when it's different from what you have now (a default counts as what you have).
pub fn set_key(key: &str, raw: &str) -> Res<bool> {
    let v = parse(key, raw)?;
    if py_eq(&value(key, &load()), &v) { return Ok(false); }
    change(|d| {
        if let Some(n) = nested(key) {
            let mut g = obj_or_empty(d.get(n.1));
            g.insert(n.2.into(), v);
            d.insert(n.1.into(), g.into());
        } else if let Some(k) = KEEP.iter().find(|k| k.0 == key) {
            let mut g = obj_or_empty(defaults().get("keep"));
            g.extend(obj_or_empty(d.get("keep")));
            g.insert(k.1.into(), v);
            d.insert("keep".into(), g.into());
        } else { d.insert(key.into(), v); }
        Ok(())
    })
}

/// Changes home-server.json under its lock. When `f` refuses, nothing is written.
pub fn change(f: impl FnOnce(&mut Obj) -> Res<()>) -> Res<bool> {
    let (_, r) = sf::update_json(&settings_path(), |m| {
        let before = m.clone();
        let r = f(m);
        if r.is_err() { *m = before; }
        r
    })?;
    r.map(|_| true)
}
/// Changes one of its lists (shares, people, backups, links): `f` gets the latest rows; `false` leaves the file as it is.
pub fn change_list(key: &str, f: impl FnOnce(&mut Vec<Obj>) -> Res<bool>) -> Res<bool> {
    let mut did = false;
    change(|d| {
        let mut rows: Vec<Obj> = list(d.get(key)).iter().filter_map(Value::as_object).cloned().collect();
        did = f(&mut rows)?;
        if did { d.insert(key.into(), rows.into_iter().map(Value::from).collect()); }
        Ok(())
    })?;
    Ok(did)
}
pub fn rows<'a>(data: &'a Obj, key: &str) -> impl Iterator<Item = &'a Obj> { list(data.get(key)).iter().filter_map(Value::as_object) }
/// A group's value (`data["ai"]["on"]`).
pub fn g<'a>(data: &'a Obj, group: &str, key: &str) -> Option<&'a Value> { data.get(group).and_then(|v| v.get(key)) }
/// A row that's on (being on is what a missing "on" means).
pub fn is_on(row: &Obj) -> bool { row.get("on") != Some(&Value::Bool(false)) }

/// A 0600 state file (link tokens, password hashes): never the settings file. It's private from its first byte.
pub fn secret_write(path: &Path, data: &Obj) -> Res<()> {
    use std::os::unix::fs::PermissionsExt;
    if !path.exists() {
        use std::os::unix::fs::OpenOptionsExt;
        if let Some(d) = path.parent() { std::fs::create_dir_all(d)?; }
        std::fs::OpenOptions::new().write(true).create(true).truncate(false).mode(0o600).open(path)?;
    }
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
    sf::write_json(path, &Value::Object(data.clone()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_setting_takes_only_what_it_should() {
        for (k, good) in [("lightMode", "on"), ("keepHourly", "168"), ("ccDays", "365"), ("alertFullPct", "95"), ("sleepAt", "23:59"), ("nightAt", "04:30"), ("webReach", "home")] {
            assert!(parse(k, good).is_ok(), "{k}");
        }
        for (k, bad) in [("lightMode", "true"), ("keepHourly", "169"), ("keepHourly", "-1"), ("ccDays", "0"), ("ccDays", ""), ("alertFullPct", "94"), ("sleepAt", "24:00"),
                         ("sleepAt", "7:00"), ("sleepAt", "07:60"), ("nightAt", "04:00"), ("webReach", "internet"), ("shares", "on"), ("keep", "on")] {
            assert!(parse(k, bad).is_err(), "{k} {bad}");
        }
    }
}
