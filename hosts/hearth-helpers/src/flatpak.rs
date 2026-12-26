//! hearth-flatpak: Flatpak and Bazaar for Settings › Apps and Mantel: what's installed, taking an app out, opening Bazaar,
//! and whether your own Flatpak folder can be used.

use crate::common::files::access;
use crate::common::py::*;
use crate::{out, switch};
use serde_json::{json, Value};
use std::os::unix::fs::MetadataExt;
use std::path::Path;

const REPAIR: &str = "pkexec /usr/libexec/nimbus/hearth-admin home-repair";
const BAZAAR: &str = "io.github.kolunmi.Bazaar";
/// What callers that open Bazaar themselves run (this program opens it without a shell).
const BAZAAR_CMD: &str = "if command -v bazaar >/dev/null 2>&1; then setsid -f bazaar >/dev/null 2>&1; elif flatpak info io.github.kolunmi.Bazaar >/dev/null 2>&1; \
    then setsid -f flatpak run io.github.kolunmi.Bazaar >/dev/null 2>&1; else exit 3; fi";
const NOT_YET: &str = "Bazaar isn't installed yet. Hearth OS installs it for everyone when the PC is online (a few minutes after \
    the first start or an update; it keeps trying every 15 minutes).";
const COLUMNS: [&str; 6] = ["id", "name", "version", "installation", "size", "origin"];

pub fn run(args: &[String]) -> i32 {
    let r = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["status"] => Ok(status()),
        ["installed"] => {
            let mut a = installed();
            a.sort_by_key(|r| Some(s_of(r.get("name"))).filter(|n| !n.is_empty()).unwrap_or(s_of(r.get("id"))).to_lowercase());
            Ok(json!({"apps": a}))
        }
        ["remove", id] => remove(id, false),
        ["remove", id, "--delete-data"] => remove(id, true),
        ["open-bazaar"] => open_bazaar(),
        _ => { out!("usage: hearth-flatpak status | installed | remove ID [--delete-data] | open-bazaar"); return 2; }
    };
    match r { Ok(v) => { out!("{}", dumps(&v)); 0 } Err(e) => { out!("error: {}", e.0); 1 } }
}

/// An app's id: three parts or more of letters, digits, - and _.
fn is_app(id: &str) -> bool {
    id.len() <= 255 && id.split('.').count() >= 3 && id.split('.').all(|p| !p.is_empty() && p.bytes().all(|c| c.is_ascii_alphanumeric() || b"_-".contains(&c)))
}
fn flatpak(args: &[&str], secs: f64) -> Res<Done> {
    let mut c = vec!["flatpak"];
    c.extend(args);
    run_with(&c, secs, Some(b""), &[("LC_ALL", "C")]).map_err(|e| Fail(e.to_string()))
}
/// What it printed, when it went well.
fn said(args: &[&str]) -> Option<String> { flatpak(args, 120.0).ok().filter(Done::ok).map(|d| d.out) }

fn installed() -> Vec<Obj> {
    let gap = regex::Regex::new(r"\s{2,}").expect("a fixed pattern");
    said(&["list", "--app", "--columns=application,name,version,installation,size,origin"]).unwrap_or_default().lines().filter(|l| !l.trim().is_empty()).filter_map(|l| {
        let mut f: Vec<&str> = l.split('\t').collect();
        if f.len() == 1 { f = gap.split(l.trim()).collect(); }
        let row: Obj = COLUMNS.iter().enumerate().map(|(i, n)| (n.to_string(), f.get(i).map_or("", |x| x.trim()).into())).collect();
        is_app(s_of(row.get("id"))).then_some(row)
    }).collect()
}
fn find(id: &str) -> Option<Obj> { installed().into_iter().rev().find(|r| s_of(r.get("id")) == id) }

fn remove(id: &str, data: bool) -> Res<Value> {
    if !is_app(id) { return fail("not an app id"); }
    let Some(have) = find(id) else { return fail("it isn't installed") };
    let place = s_of(have.get("installation"));
    let inst = if place == "system" { "--system" } else { "--user" };
    // The progress is seen as it happens; from here nothing may be done a second time.
    crate::common::out::release();
    switch::done_once();
    out!("progress: 10 Removing");
    let mut c = vec!["uninstall", inst, "-y", "--noninteractive"];
    if data { c.push("--delete-data"); }
    c.push(id);
    let r = flatpak(&c, 600.0).map_err(|e| Fail(format!("couldn't remove it ({})", e.0)))?;
    if !r.ok() && find(id).is_some() {
        let t = if r.err.is_empty() { &r.out } else { &r.err };
        let last = t.trim().lines().last().unwrap_or("flatpak uninstall failed");
        let why = if last.get(..6).is_some_and(|p| p.eq_ignore_ascii_case("error:")) { last[6..].trim_start() } else { last };
        return fail(format!("couldn't remove it ({why})"));
    }
    if data {
        // --delete-data needs a newer flatpak: the app's own folder otherwise (only ~/.var/app/<id>, never more).
        let d = Path::new(&home()).join(".var/app").join(id);
        if std::fs::symlink_metadata(&d).is_ok_and(|m| m.is_dir()) { let _ = std::fs::remove_dir_all(&d); }
    }
    out!("progress: 80 Tidying up");
    let _ = flatpak(&["uninstall", inst, "--unused", "-y", "--noninteractive"], 600.0);
    out!("progress: 100 Removed");
    Ok(json!({"ok": true, "id": id, "installed": false, "installation": place}))
}

// ---- your own Flatpak folder

fn data_home() -> String { text(&env_or("XDG_DATA_HOME", || format!("{}/.local/share", home()).into())) }
fn owner(uid: u32) -> String { account_by_uid(uid).map(|a| a.name).unwrap_or_else(|| format!("an account that no longer exists (id {uid})")) }

/// The folders your own Flatpak writes to that aren't yours or can't be written. None: everything is fine.
fn problems(cache: bool) -> Vec<(String, String, u32)> {
    let data = data_home();
    let fp = format!("{data}/flatpak");
    let is_there = |p: &str| std::fs::symlink_metadata(p).is_ok();
    let writable = |p: &str| access(p, libc::W_OK | libc::X_OK);
    let mut look = Vec::new();
    if is_there(&fp) { look.push(fp.clone()); }
    look.push(data);
    if cache { look.push(text(&env_or("XDG_CACHE_HOME", || format!("{}/.cache", home()).into()))); }
    if std::fs::symlink_metadata(&fp).is_ok_and(|m| m.is_dir()) {
        look.extend(["repo", "appstream", "repo/tmp", "repo/objects", "repo/refs/remotes"].iter().map(|s| format!("{fp}/{s}")).filter(|p| is_there(p)));
    }
    let mut out: Vec<(String, String, u32)> = Vec::new();
    for p in look {
        let bad = match std::fs::symlink_metadata(&p) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                // Not made yet: the nearest folder above it must be writable.
                let mut up = dirname(&p);
                while !up.is_empty() && !exists(&up) { up = dirname(&up); }
                if up.is_empty() || writable(&up) { continue; }
                let Ok(m) = std::fs::metadata(&up) else { continue };
                (up, m.uid())
            }
            Err(_) => continue,
            Ok(m) if m.is_symlink() || (m.uid() == uid() && writable(&p)) => continue,
            Ok(m) => (p, m.uid()),
        };
        if !out.iter().any(|o| o.0 == bad.0) { out.push((bad.0, owner(bad.1), bad.1)); }
    }
    out
}
fn problem_text(p: &[(String, String, u32)]) -> String {
    let Some((path, owner, uid)) = p.first() else { return String::new() };
    let more = if p.len() > 1 { format!(" (and {} more)", p.len() - 1) } else { String::new() };
    format!("Your own Flatpak folder can't be used: {} belongs to {}, not you{more}, so apps can't be installed for you alone. \
             Hearth fixes this when the PC starts; to fix it now, run in a terminal: {REPAIR}", path.replacen(&home(), "~", 1), if *uid == 0 { "root" } else { owner })
}

// ---- Bazaar

/// "package" (the system's), "system" or "user" (a Flatpak), or "" when Bazaar isn't installed.
fn bazaar_where() -> &'static str {
    let there = |d: &str| exists(&format!("{d}/{BAZAAR}.desktop"));
    if (there("/usr/share/applications") || there("/usr/local/share/applications")) && which("bazaar").is_some() { return "package"; }
    if is_dir(&format!("/var/lib/flatpak/app/{BAZAAR}")) { return "system"; }
    if is_dir(&format!("{}/flatpak/app/{BAZAAR}", data_home())) { "user" } else { "" }
}
fn open_bazaar() -> Res<Value> {
    if bazaar_where().is_empty() { return fail(NOT_YET); }
    let c: &[&str] = if which("bazaar").is_some() { &["bazaar"] } else if said(&["info", BAZAAR]).is_some() { &["flatpak", "run", BAZAAR] } else { return fail(NOT_YET) };
    detach(&c.iter().map(|s| s.to_string()).collect::<Vec<_>>()).map_err(|e| Fail(format!("couldn't open Bazaar ({e})")))?;
    Ok(json!({"ok": true, "opened": BAZAAR}))
}

fn status() -> Value {
    let have = which("flatpak").is_some();
    let flathub = |inst: &str| have && said(&["remotes", inst, "--columns=name"]).is_some_and(|t| t.split_whitespace().any(|r| r == "flathub"));
    let (user, system) = (flathub("--user"), flathub("--system"));
    let (bad, place) = (problems(true), bazaar_where());
    let version = if have { said(&["--version"]).unwrap_or_default().trim().to_string() } else { String::new() };
    let setup = std::fs::read("/var/lib/hearth/flatpak-setup.json").ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).filter(Value::is_object);
    json!({"flatpak": have, "version": version, "flathub": user || system, "userRemote": user, "systemRemote": system, "userWritable": bad.is_empty(),
        "userProblems": bad.iter().map(|(p, o, u)| json!({"path": p, "owner": o, "uid": u})).collect::<Vec<_>>(), "userProblem": problem_text(&bad), "repair": REPAIR,
        "installTo": if problems(false).is_empty() { "user" } else if system { "system" } else { "" }, "bazaar": !place.is_empty(), "bazaarId": BAZAAR,
        "bazaarInstallation": place, "bazaarCommand": BAZAAR_CMD, "bazaarMissing": if place.is_empty() { NOT_YET } else { "" }, "setup": setup, "time": now_f() as i64})
}
