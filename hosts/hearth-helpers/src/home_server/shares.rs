//! Shared folders, the people who may open them, snapshots of them.

use super::settings::*;
use super::system::*;
use crate::common::py::*;
use serde_json::{json, Value};
use std::collections::HashSet;

const GONE: &str = "That share isn't there anymore";

pub fn is_id(s: &str) -> bool { (6..=32).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) }

/// A share's name made from a folder's: only what Samba takes, never one that's in use.
fn clean_name(text: &str, used: &HashSet<String>) -> String {
    let plain: String = text.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { ' ' }).collect();
    let one = plain.split(' ').filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ");
    let mut n = cut(one.trim_matches([' ', '-', '_']), 40).trim().to_string();
    if n.is_empty() { n = "Shared".into(); }
    let (base, mut i) = (n.clone(), 2);
    while used.contains(&n.to_lowercase()) || ["global", "homes", "printers"].contains(&n.to_lowercase().as_str()) {
        n = format!("{} {i}", cut(&base, 36));
        i += 1;
    }
    n
}

/// Share a folder, a whole data drive, your whole Home or the system drive. Every share starts read only; Home and the
/// system drive need the confirmations Settings asked for.
pub fn add(path: &str, name: Option<&str>, confirm: &[&str]) -> Res<Obj> {
    need_helper()?;
    let (user, home) = (user(), home());
    let (real, whole) = share_path_problem(path, &user, &home).map_err(|e| Fail(cap(&e.0)))?;
    let need = whole.needs();
    if !need.iter().all(|n| confirm.contains(n)) {
        return fail(format!("Sharing {} needs your confirmation", match whole { Whole::Drive => "the whole drive", Whole::Home => "your whole Home", _ => "the system drive" }));
    }
    if let Some(n) = name { name_problem(n)?; }
    let mut added = Obj::new();
    change_list("shares", |shares| {
        if shares.iter().any(|s| realpath(s_of(s.get("path"))) == real) { return fail("That folder is already shared"); }
        let mut used: HashSet<String> = shares.iter().map(|s| s_of(s.get("name")).to_lowercase()).collect();
        used.extend(storage_share_names());
        let from = match whole { Whole::Home => "Home", Whole::System => "System drive", _ => basename(&real) };
        let n = name.map(String::from).unwrap_or_else(|| clean_name(from, &used));
        if used.contains(&n.to_lowercase()) { return fail(format!("There's already a share called \"{n}\"")); }
        added = obj_or_empty(Some(&json!({"id": hex_token(6)?, "name": n, "path": real, "on": true, "write": false, "reach": "home",
            "recycle": whole != Whole::System, "snapshots": false, "users": [user]})));
        if whole != Whole::Folder {
            added.insert("whole".into(), whole.id().into());
            if !need.is_empty() { added.insert("confirm".into(), json!(need)); }
        }
        shares.push(added.clone());
        Ok(true)
    })?;
    Ok(added)
}

/// One share setting. Read & write for your whole Home needs its second confirmation; the system drive is never writable.
pub fn set(id: &str, key: &str, raw: &str, confirm: Option<&str>) -> Res<bool> {
    if !is_id(id) { return fail("That isn't a share"); }
    let v: Value = match key {
        "on" | "write" | "recycle" | "snapshots" => on_off(raw)?.into(),
        "reach" => if ["home", "tailscale"].contains(&raw) { raw.into() } else { return fail("home or tailscale") },
        "name" => { need_helper()?; name_problem(raw)?; raw.into() }
        _ => return fail("Unknown share setting"),
    };
    let mut found = false;
    let changed = change_list("shares", |shares| {
        let Some(i) = shares.iter().position(|s| s_of(s.get("id")) == id) else { return Ok(false) };
        found = true;
        let d: Value = match key { "on" | "recycle" => true.into(), "write" | "snapshots" => false.into(), "reach" => "home".into(), _ => Value::Null };
        if py_eq(shares[i].get(key).unwrap_or(&d), &v) { return Ok(false); }
        if key == "name" && shares.iter().any(|o| s_of(o.get("id")) != id && s_of(o.get("name")).to_lowercase() == raw.to_lowercase()) {
            return fail(format!("There's already a share called \"{raw}\""));
        }
        let s = &mut shares[i];
        let whole = s_of(s.get("whole")).to_string();
        if key == "write" && raw == "on" && whole == "system" {
            return fail("The system drive is only ever shared read only: writing system files over the network can stop the PC from starting");
        }
        if key == "write" && whole == "home" {
            let mut c: std::collections::BTreeSet<String> = list(s.get("confirm")).iter().filter_map(Value::as_str).map(String::from).collect();
            if raw == "on" {
                if confirm != Some("home-write") { return fail("Read & write for your whole Home needs a second confirmation"); }
                c.extend(["home".to_string(), "home-write".to_string()]);
            } else { c.remove("home-write"); }
            s.insert("confirm".into(), json!(c));
        }
        s.insert(key.into(), v);
        Ok(true)
    })?;
    if !found { return fail(GONE); }
    Ok(changed)
}

/// Stops sharing it; its files are never touched.
pub fn remove(id: &str) -> Res<Obj> {
    let mut gone = None;
    change_list("shares", |shares| {
        gone = shares.iter().find(|s| s_of(s.get("id")) == id).cloned();
        shares.retain(|s| s_of(s.get("id")) != id);
        Ok(gone.is_some())
    })?;
    gone.ok_or(Fail(GONE.into()))
}
pub fn by_id(id: &str, data: &Obj) -> Res<Obj> { rows(data, "shares").find(|s| s_of(s.get("id")) == id).cloned().ok_or(Fail(GONE.into())) }

/// Folders you might share: Home's, and the drives' own.
pub fn candidates() -> Res<Value> {
    need_helper()?;
    let (user, home) = (user(), home());
    let bases = [format!("/run/media/{user}"), format!("/media/{user}"), "/var/mnt".to_string(), "/mnt".to_string()];
    let mut out = Vec::new();
    let mut take = |p: &str, drive: bool| if path_problem(p, &user, &home).is_ok() { out.push(json!({"path": p, "name": basename(p), "drive": drive})); };
    let folders = |b: &str| names(b).unwrap_or_default().into_iter().filter(|n| !n.starts_with('.')).map(|n| join(b, &n)).filter(|p| is_dir(p)).collect::<Vec<_>>();
    for p in folders(&home) { take(&p, false); }
    for b in &bases { for p in folders(b) { take(&p, true); for sub in folders(&p).iter().take(20) { take(sub, true); } } }
    out.truncate(80);
    let mut drives = Vec::new();
    for b in &bases { for n in names(b).unwrap_or_default().into_iter().filter(|n| !n.starts_with('.')) {
        let real = realpath(&join(b, &n));
        if is_drive_root(&real, &user) { drives.push(json!({"path": real, "name": n})); }
    } }
    drives.truncate(20);
    Ok(json!({"candidates": out, "drives": drives, "home": home}))
}

pub fn snapshots(id: &str) -> Res<Value> {
    let s = by_id(id, &load())?;
    need_helper()?;
    let info = match snap_info(s_of(s.get("path"))) { Ok(i) => i, Err(why) => return Ok(json!({"ok": false, "why": why.0, "snapshots": []})) };
    // In the folder's own order for two of the same minute, newest first.
    let mut found: Vec<(String, i64)> = std::fs::read_dir(&info.store).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned())
        .filter_map(|n| { let t = snap_name(&n)?.1; Some((n, t.unwrap_or(0))) }).collect();
    found.sort_by_key(|x| std::cmp::Reverse(x.1));
    Ok(json!({"ok": true, "snapshots": found.iter().map(|(n, t)| json!({"name": n, "kind": n.split('-').next(), "at": t * 1000,
        "path": format!("{}/{n}/{}", info.store, info.rel)})).collect::<Vec<_>>()}))
}

// ---- people: Samba-only accounts, no login

fn person_name(n: &str) -> bool {
    let b = n.as_bytes();
    (2..=24).contains(&b.len()) && b[0].is_ascii_lowercase() && b.iter().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || b"_-".contains(c))
}
fn person(name: &str, data: &Obj) -> Res<Obj> { rows(data, "people").find(|p| s_of(p.get("name")) == name).cloned().ok_or(Fail("That person isn't there anymore".into())) }
/// Whether each person's account is on this PC (after a reinstall it isn't: set their password again).
pub fn accounts(data: &Obj) -> Vec<Obj> {
    rows(data, "people").cloned().map(|mut p| {
        let there = account_by_name(s_of(p.get("name"))).is_some_and(|a| a.gecos == "Hearth home server person (sharing only)");
        p.insert("account".into(), there.into());
        p
    }).collect()
}
pub fn long_enough(pw: &str) -> Res<()> { if pw.chars().count() < 8 { fail("Use at least 8 characters") } else { Ok(()) } }

pub fn person_add(name: &str, pw: &str) -> Res<Obj> {
    if !person_name(name) { return fail("A name is 2 to 24 small letters, digits, - or _, starting with a letter (like sam or mia-k)"); }
    if name == user() { return fail("That's you"); }
    if accounts(&load()).iter().any(|p| s_of(p.get("name")) == name && truthy(p.get("account"))) { return fail(format!("{name} is already here")); }
    long_enough(pw)?;
    root(&["person-add"], &dumps(&json!({"name": name, "password": pw})))?;
    change_list("people", |people| {
        match people.iter_mut().find(|p| s_of(p.get("name")) == name) {
            Some(p) => { p.insert("pwSet".into(), now_ms().into()); }   // set up again (after a reinstall): their access stays
            None => people.push(obj_or_empty(Some(&json!({"name": name, "pwSet": now_ms(), "folder": "", "quotaGb": 0})))),
        }
        Ok(true)
    })?;
    Ok(obj_or_empty(Some(&json!({"person": name}))))
}
pub fn person_password(name: &str, pw: &str) -> Res<Value> {
    person(name, &load())?;
    long_enough(pw)?;
    root(&["person-password"], &dumps(&json!({"name": name, "password": pw})))?;
    change_list("people", |people| Ok(people.iter_mut().find(|p| s_of(p.get("name")) == name).map(|p| p.insert("pwSet".into(), now_ms().into())).is_some()))?;
    Ok(json!({"set": true}))
}
/// They can't open anything anymore; their folder and everything they saved stay where they are.
pub fn person_remove(name: &str) -> Res<Obj> {
    let p = person(name, &load())?;
    root(&["person-remove", name], "")?;
    change(|d| {
        let left: Vec<Value> = rows(d, "people").filter(|p| s_of(p.get("name")) != name).cloned().map(Value::from).collect();
        d.insert("people".into(), left.into());
        for s in d.get_mut("shares").and_then(Value::as_array_mut).into_iter().flatten() {
            if let Some(m) = s.get_mut("people").and_then(Value::as_object_mut) { m.shift_remove(name); }
        }
        Ok(())
    })?;
    Ok(obj_or_empty(Some(&json!({"removed": name, "filesKept": true, "folder": s_of(p.get("folder"))}))))
}
/// What one person may do with one share: no access, read, or read & write (only on a read & write share).
pub fn person_access(name: &str, id: &str, acc: &str) -> Res<bool> {
    let data = load();
    person(name, &data)?;
    if !["none", "read", "write"].contains(&acc) { return fail("none, read or write"); }
    let s = by_id(id, &data)?;
    if acc == "write" && !truthy(s.get("write")) { return fail(format!("\"{}\" is read only: make it read & write first (Shared folders)", s_of(s.get("name")))); }
    change_list("shares", |shares| {
        let Some(s) = shares.iter_mut().find(|s| s_of(s.get("id")) == id) else { return Ok(false) };
        let mut m = obj_or_empty(s.get("people"));
        if m.get(name).and_then(Value::as_str).unwrap_or("none") == acc { return Ok(false); }
        if acc == "none" { m.shift_remove(name); } else { m.insert(name.into(), acc.into()); }
        s.insert("people".into(), m.into());
        Ok(true)
    })
}
/// Their own folder, shared with only them and you. Off: not shared anymore; the folder and its files stay.
pub fn person_folder(name: &str, on: bool, base: Option<&str>, gb: Option<i64>) -> Res<Obj> {
    let p = person(name, &load())?;
    let mut r = Obj::new();
    if on {
        let mut req = obj_or_empty(Some(&json!({"name": name, "quotaGb": gb.map(Value::from).unwrap_or_else(|| get_or(&p, "quotaGb", 0))})));
        if let Some(b) = base.filter(|b| !b.is_empty()) { req.insert("base".into(), b.into()); }
        r = root(&["person-folder"], &dumps(&req.into()))?;
    }
    let folder = s_of(r.get("folder")).to_string();
    change_list("people", |people| {
        let Some(x) = people.iter_mut().find(|p| s_of(p.get("name")) == name) else { return Ok(false) };
        if s_of(x.get("folder")) == folder && gb.is_none_or(|g| num(x.get("quotaGb")) == g as f64) { return Ok(false); }
        x.insert("folder".into(), folder.clone().into());
        if let Some(g) = gb { x.insert("quotaGb".into(), g.into()); }
        Ok(true)
    })?;
    Ok(obj_or_empty(Some(&json!({"folder": folder, "quota": get_or(&r, "quota", ""), "note": get_or(&r, "note", "")}))))
}
pub fn person_quota(name: &str, raw: &str) -> Res<Obj> {
    let gb = digits(raw, 6).filter(|g| *g <= 100000).ok_or(Fail("A number of GB (0 for no limit)".into()))?;
    let p = person(name, &load())?;
    let folder = s_of(p.get("folder"));
    if !folder.is_empty() { return person_folder(name, true, Some(&dirname(&dirname(folder))), Some(gb)); }
    change_list("people", |people| {
        let Some(x) = people.iter_mut().find(|p| s_of(p.get("name")) == name && num(p.get("quotaGb")) != gb as f64) else { return Ok(false) };
        x.insert("quotaGb".into(), gb.into());
        Ok(true)
    })?;
    Ok(obj_or_empty(Some(&json!({"quotaGb": gb, "note": "Saved: it applies when their own folder is on"}))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shares_name_is_made_safe_and_never_doubled() {
        let used: HashSet<String> = ["games".to_string(), "games 2".to_string()].into();
        for (from, want) in [("Games", "Games 3"), ("My  phötos!", "My ph tos"), ("--x__", "x"), ("€", "Shared"), ("homes", "homes 2"), ("[global]", "global 2")] {
            assert_eq!(clean_name(from, &used), want);
        }
        assert_eq!(clean_name(&"a".repeat(60), &used).len(), 40);
    }
}
