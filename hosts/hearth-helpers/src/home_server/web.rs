//! Files on the web: your web password, share links and the drop-off folder, and the small server's switch.

use super::settings::*;
use super::system::*;
use crate::common::py::*;
use serde_json::{json, Value};

pub const UNIT: &str = "hearth-home-server-web.service";
const DAY_MS: i64 = 86_400_000;

/// The web server runs while Files on the web, a share link or the drop-off folder is on.
pub fn needed(data: &Obj) -> bool {
    let now = now_ms() as f64;
    truthy(g(data, "web", "on")) || truthy(g(data, "dropoff", "on"))
        || rows(data, "links").any(|l| l.get("on").is_none_or(|v| truthy(Some(v))) && (!truthy(l.get("expires")) || num(l.get("expires")) > now))
}
/// Your own web server (a user service) on or off to match. It reads your settings as it serves.
pub fn apply() -> Obj {
    let on = needed(&load());
    cmd(&["systemctl", "--user", if on { "enable" } else { "disable" }, "--now", UNIT], 30.0);
    if on { cmd(&["systemctl", "--user", "restart", UNIT], 30.0); }
    obj_or_empty(Some(&json!({"web": if on { "on" } else { "off" }})))
}
/// Only a password's hash is ever kept: PBKDF2-SHA256, 200,000 rounds, its own salt (hearth-home-server-web checks it).
fn pw_hash(pw: &str) -> Res<String> {
    let salt = random(16)?;
    let mut key = [0u8; 32];
    pbkdf2::pbkdf2_hmac::<sha2::Sha256>(pw.as_bytes(), &salt, 200_000, &mut key);
    let hex = |b: &[u8]| b.iter().map(|x| format!("{x:02x}")).collect::<String>();
    Ok(format!("pbkdf2-sha256$200000${}${}", hex(&salt), hex(&key)))
}
pub fn password(pw: &str) -> Res<Value> {
    super::shares::long_enough(pw)?;
    secret_write(&web_path(), &obj_or_empty(Some(&json!({"hash": pw_hash(pw)?, "at": now_ms()}))))?;
    Ok(json!({"set": true}))
}
/// secrets.token_urlsafe(18): 24 characters nobody can guess.
fn token() -> Res<String> {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut t = String::new();
    for c in random(18)?.chunks(3) {
        let bits = (c[0] as usize) << 16 | (c[1] as usize) << 8 | c[2] as usize;
        for s in [18, 12, 6, 0] { t.push(A[bits >> s & 63] as char); }
    }
    Ok(t)
}
/// The path is in a share that's on, and never through a hidden folder.
fn in_a_share(real: &str, data: &Obj) -> bool {
    for s in rows(data, "shares").filter(|s| is_on(s) && truthy(s.get("path"))) {
        if let Some(rel) = inside(real, &realpath(s_of(s.get("path")))) { return rel == "." || !rel.split('/').any(|p| p.starts_with('.')); }
    }
    false
}
/// A share link to a file or folder inside one of your shares. Its secret part and its password's hash stay in a private
/// state file, never in home-server.json.
pub fn link_add(req: &Value) -> Res<Obj> {
    let Some(req) = req.as_object() else { return fail("The request must be a JSON object") };
    let path = realpath(s_of(req.get("path")));
    if s_of(req.get("path")).is_empty() || !exists(&path) || !in_a_share(&path, &load()) { return fail("Pick a file or folder inside one of your shared folders"); }
    let days = req.get("days").map_or(Some(7), Value::as_i64).filter(|d| [1, 7, 30, 0].contains(d)).ok_or(Fail("1, 7 or 30 days, or 0 for until you stop it".into()))?;
    let max = req.get("max").map_or(Some(0), Value::as_i64).filter(|m| (0..=1000).contains(m)).ok_or(Fail("Most downloads: 0 (no limit) to 1000".into()))?;
    let who = cut(&s_of(req.get("for")).chars().filter(|c| *c >= ' ' && !"<>\"\\".contains(*c)).collect::<String>(), 40);
    let pw = s_of(req.get("password"));
    if !pw.is_empty() && pw.chars().count() < 6 { return fail("A link's password needs at least 6 characters"); }
    let (id, token, now) = (hex_token(6)?, token()?, now_ms());
    let label = Some(basename(&path)).filter(|b| !b.is_empty()).unwrap_or(&path);
    let mut item = obj_or_empty(Some(&json!({"id": id, "path": path, "label": label, "for": who, "at": now,
        "expires": if days > 0 { now + days * DAY_MS } else { 0 }, "pw": !pw.is_empty(), "max": max, "on": true})));
    let hash = if pw.is_empty() { String::new() } else { pw_hash(pw)? };
    let mut sec = peek(&links_path());
    sec.insert(id, json!({"token": token, "hash": hash, "count": 0}));
    secret_write(&links_path(), &sec)?;
    change_list("links", |l| { l.push(item.clone()); Ok(true) })?;
    item.insert("token".into(), token.into());
    item.extend(apply());
    Ok(item)
}
pub fn link_remove(id: &str) -> Res<Obj> {
    let mut gone = None;
    change_list("links", |l| {
        gone = l.iter().find(|x| s_of(x.get("id")) == id).cloned();
        l.retain(|x| s_of(x.get("id")) != id);
        Ok(gone.is_some())
    })?;
    let Some(gone) = gone else { return fail("That link isn't there anymore") };
    let mut sec = peek(&links_path());
    if sec.shift_remove(id).is_some() { secret_write(&links_path(), &sec)?; }
    let mut r = obj_or_empty(Some(&json!({"removed": gone.get("label"), "filesKept": true})));
    r.extend(apply());
    Ok(r)
}
/// The drop-off folder: friends add files (through a link), they can't see or delete anything.
pub fn dropoff(path: Option<&str>, on: Option<bool>) -> Res<bool> {
    let cur = obj_or_empty(load().get("dropoff"));
    let mut new = cur.clone();
    if let Some(p) = path {
        need_helper()?;
        new.insert("path".into(), path_problem(p, &user(), &home()).map_err(|e| Fail(cap(&e.0)))?.into());
    }
    if let Some(on) = on {
        new.insert("on".into(), on.into());
        if on && !truthy(new.get("path")) {
            let p = join(&home(), "Drop-off");
            std::fs::create_dir_all(&p)?;
            new.insert("path".into(), p.into());
        }
    }
    if new == cur { return Ok(false); }
    change(|d| {
        let mut m = obj_or_empty(d.get("dropoff"));
        for k in ["path", "on"] { if new.get(k) != cur.get(k) { m.insert(k.into(), new.get(k).cloned().unwrap_or_default()); } }
        d.insert("dropoff".into(), m.into());
        Ok(())
    })?;
    let mut sec = peek(&links_path());
    if on == Some(true) && !truthy(sec.get("dropoff")) {
        sec.insert("dropoff".into(), json!({"token": token()?}));
        secret_write(&links_path(), &sec)?;
    }
    apply();
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_password_is_kept_only_as_its_hash() {
        let h = pw_hash("a made-up test word").unwrap();
        let p: Vec<&str> = h.split('$').collect();
        assert_eq!((p[0], p[1], p[2].len(), p[3].len()), ("pbkdf2-sha256", "200000", 32, 64));
        assert!(!h.contains("made-up"));
        assert_ne!(h, pw_hash("a made-up test word").unwrap());
        let t = token().unwrap();
        assert!(t.len() == 24 && t != token().unwrap());
    }

    #[test]
    fn links_only_reach_inside_a_share_thats_on() {
        let d = tempfile::tempdir().unwrap();
        let base = realpath(&text(d.path()));
        let data = |on: bool| obj_or_empty(Some(&json!({"shares": [{"path": base, "on": on}]})));
        assert!(in_a_share(&join(&base, "a/b"), &data(true)) && in_a_share(&base, &data(true)));
        assert!(!in_a_share(&join(&base, "a/.b/c"), &data(true)));
        assert!(!in_a_share(&join(&base, "a"), &data(false)));
        assert!(!in_a_share("/etc/passwd", &data(true)));
    }
}
