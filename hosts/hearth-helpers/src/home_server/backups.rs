//! Backups, backups from your other Hearth devices, share links and the drop-off folder.

use super::settings::*;
use super::shares::{by_id, long_enough};
use super::system::*;
use crate::common::py::*;
use serde_json::{json, Value};

const GONE: &str = "That backup isn't there anymore";
fn job(id: &str) -> Res<Obj> { rows(&load(), "backups").find(|j| s_of(j.get("id")) == id).cloned().ok_or(Fail(GONE.into())) }

pub fn set(id: &str, key: &str, raw: &str) -> Res<bool> {
    job(id)?;
    let keep = [("keepDaily", "daily", 60), ("keepWeekly", "weekly", 52), ("keepMonthly", "monthly", 120)].into_iter().find(|k| k.0 == key);
    let v: Value = match key {
        "on" => on_off(raw)?.into(),
        "every" => if ["hourly", "daily", "weekly"].contains(&raw) { raw.into() } else { return fail("hourly, daily or weekly") },
        "at" => if clock(raw) { raw.into() } else { return fail("a time like 03:00") },
        "day" => digits(raw, 1).filter(|d| *d < 7).ok_or(Fail("0 (Monday) to 6 (Sunday)".into()))?.into(),
        "name" => { need_helper()?; if name_problem(raw).is_err() { return fail("letters, digits, spaces, - or _"); } raw.into() }
        _ => { let Some(k) = keep else { return fail("Unknown backup setting") }; digits(raw, 3).filter(|n| *n <= k.2).ok_or(Fail(format!("a number from 0 to {}", k.2)))?.into() }
    };
    change_list("backups", |jobs| {
        let Some(j) = jobs.iter_mut().find(|j| s_of(j.get("id")) == id) else { return Ok(false) };
        if let Some(k) = keep {
            let mut m = obj_or_empty(j.get("keep"));
            if m.get(k.1).is_some_and(|x| py_eq(x, &v)) { return Ok(false); }
            m.insert(k.1.into(), v);
            j.insert("keep".into(), m.into());
            return Ok(true);
        }
        let d: Value = match key { "on" => true.into(), "day" => 6.into(), _ => Value::Null };
        if py_eq(j.get(key).unwrap_or(&d), &v) { return Ok(false); }
        j.insert(key.into(), v);
        Ok(true)
    })
}
pub fn share(id: &str, sid: &str, on: bool) -> Res<bool> {
    job(id)?;
    by_id(sid, &load())?;
    change_list("backups", |jobs| {
        let Some(j) = jobs.iter_mut().find(|j| s_of(j.get("id")) == id) else { return Ok(false) };
        let mut cur = list(j.get("shares")).to_vec();
        if cur.iter().any(|x| x == sid) == on { return Ok(false); }
        if !on && cur.len() <= 1 { return fail("A backup needs at least one folder (or remove the backup)"); }
        if on { cur.push(sid.into()); } else { cur.retain(|x| x != sid); }
        j.insert("shares".into(), cur.into());
        Ok(true)
    })
}
/// Its new password goes straight to the root helper; it's never in your settings.
pub fn password(id: &str, pw: &str) -> Res<Value> {
    job(id)?;
    long_enough(pw)?;
    root(&["backup-secret", id], &dumps(&json!({"password": pw})))?;
    Ok(json!({"set": true}))
}
/// The job goes, and its password and keys with it. What it backed up stays where it is.
pub fn remove(id: &str) -> Res<Obj> {
    let j = job(id)?;
    change_list("backups", |jobs| { jobs.retain(|x| s_of(x.get("id")) != id); Ok(true) })?;
    let _ = root(&["backup-forget", id], "");
    Ok(obj_or_empty(Some(&json!({"removed": j.get("name"), "backupKept": true}))))
}
/// Each backup with how it went last and whether it's running now.
pub fn state(data: &Obj) -> Vec<Obj> {
    let st = peek(&backup_state());
    let units = ask(&["systemctl", "list-units", "--state=active", "--no-legend", "--plain", "hearth-home-server-backup*"], 5.0).map(|o| o.out).unwrap_or_default();
    rows(data, "backups").cloned().map(|mut j| {
        let id = s_of(j.get("id")).to_string();
        let s = obj_or_empty(st.get("jobs").and_then(|v| v.get(&id)));
        let mut q: Obj = ["last", "lastOk", "checked", "count", "waiting", "pending"].iter().map(|k| (k.to_string(), s.get(*k).cloned().unwrap_or_default())).collect();
        q.insert("running".into(), (units.contains(&format!("hearth-home-server-backup-now-{id}")) || units.contains("hearth-home-server-backup.service")).into());
        j.insert("state".into(), q.into());
        j
    }).collect()
}
/// Where a backup can go: folders on drives that aren't the system drive, and your Hearth devices.
pub fn targets() -> Value {
    let mut out = Vec::new();
    for d in root(&["drives"], "").map(|r| list(r.get("drives")).to_vec()).unwrap_or_default() {
        if truthy(d.get("system")) { continue; }
        for m in list(d.get("mounts")).iter().filter_map(Value::as_str).filter(|m| !m.is_empty() && *m != "[SWAP]") {
            let p = join(m, "Hearth backups");
            if target_ok(&p) { out.push(json!({"kind": "drive", "path": p, "label": format!("{} ({})", s_of(d.get("model")), s_of(d.get("sizeText"))),
                "free": d.get("total").and_then(Value::as_i64).unwrap_or(0) - d.get("used").and_then(Value::as_i64).unwrap_or(0)})); }
        }
    }
    json!({"drives": out, "devices": my_devices()})
}
/// A backup folder on a drive that isn't the system drive (it may not be there yet: its drive must). The root helper's
/// target_problem; it checks again before anything is written.
fn target_ok(path: &str) -> bool {
    let mut probe = path.to_string();
    while !exists(&probe) { probe = dirname(&probe); }
    let Some(rel) = inside(path, &probe) else { return false };
    let real = if rel == "." { realpath(path) } else { join(&realpath(&probe), &rel) };
    drive_target(&real, &probe, &user())
}

// ---- backups from your other Hearth devices

fn receive_change(f: impl FnOnce(&mut Obj) -> bool) -> Res<()> {
    change(|d| { let mut rc = obj_or_empty(d.get("receive")); if f(&mut rc) { d.insert("receive".into(), rc.into()); } Ok(()) }).map(|_| ())
}
pub fn receive_path(path: &str) -> Res<bool> {
    need_helper()?;
    let real = path_problem(path, &user(), &home()).map_err(|e| Fail(cap(&e.0)))?;
    if s_of(g(&load(), "receive", "path")) == real { return Ok(false); }
    receive_change(|rc| { rc.insert("path".into(), real.into()); true })?;
    Ok(true)
}
pub fn receive_add(name: &str) -> Res<Value> {
    let mut n = String::new();
    for c in name.to_lowercase().chars() { if c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' { n.push(c); } else if !n.ends_with('\u{0}') { n.push('\u{0}'); } }
    let n = cut(n.replace('\u{0}', "-").trim_matches('-'), 30);
    let n = if n.is_empty() { "device".into() } else { n };
    let r = root(&["receive-add", &n], "")?;
    let (u, code) = (get_or(&r, "user", ""), get_or(&r, "code", ""));
    receive_change(|rc| {
        let mut devs = list(rc.get("devices")).to_vec();
        devs.push(json!({"user": u, "name": n, "at": now_ms()}));
        rc.insert("devices".into(), devs.into());
        true
    })?;
    Ok(json!({"user": u, "code": code}))
}
pub fn receive_remove(u: &str) -> Res<Value> {
    root(&["receive-remove", u], "")?;
    receive_change(|rc| {
        let all = list(rc.get("devices"));
        let left: Vec<Value> = all.iter().filter(|d| d.is_object() && s_of(d.get("user")) != u).cloned().collect();
        let less = left.len() != all.len();
        if less { rc.insert("devices".into(), left.into()); }
        less
    })?;
    Ok(json!({"removed": u, "filesKept": true}))
}
pub fn alert_peer(name: &str, on: bool) -> Res<bool> {
    let b = name.as_bytes();
    if b.is_empty() || b.len() > 253 || !b[0].is_ascii_alphanumeric() || !b.iter().all(|c| c.is_ascii_alphanumeric() || b".-".contains(c)) { return fail("That isn't one of your devices"); }
    let has = |d: &Obj| list(g(d, "alerts", "peers")).iter().any(|p| p == name);
    if has(&load()) == on { return Ok(false); }
    let mut did = false;
    change(|d| {
        if has(d) == on { return Ok(()); }
        let mut a = obj_or_empty(d.get("alerts"));
        let mut peers: Vec<Value> = list(a.get("peers")).iter().filter(|p| p.is_string()).cloned().collect();
        if on { peers.push(name.into()); } else { peers.retain(|p| p != name); }
        a.insert("peers".into(), peers.into());
        d.insert("alerts".into(), a.into());
        did = true;
        Ok(())
    })?;
    Ok(did)
}
