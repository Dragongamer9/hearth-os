//! hearth_drive_letters in Rust: drive letters that stay the same (docs/HEARTH-FILES.md "Drive letters"), the same
//! letters inside Windows apps' prefixes, and the C:\ names of Hearth (C:). The rules are the Python file's: C: is
//! always Hearth and never stored; a drive keeps its letter for good; only "Change drive letter…" changes one; the file
//! is written only when something new is seen, never because it was looked at. In a prefix only links Hearth made and
//! empty folders are ever changed.
use super::base::*;
use crate::obj;
use crate::py::{self, json::{self, J}, path::*};
use crate::settings_io as hs;

const LETTERS: &str = "DEFGHIJKLMNOPQRSTUVWXY";
const USER_FOLDERS: [(&str, &str); 7] = [("DESKTOP", "Desktop"), ("DOCUMENTS", "Documents"), ("DOWNLOAD", "Downloads"), ("PICTURES", "Pictures"), ("MUSIC", "Music"), ("VIDEOS", "Videos"), ("SAVED", "Saved Games")];
const C: &str = "hearth:c";

fn my_home() -> String { py::env("HOME").unwrap_or_else(|| expanduser("~")) }
pub fn state_file() -> String { joins(&config_dir(), &["hearth", "drive-letters.json"]) }

/// The drives a state file holds: {key: {letter, name, path, kind…}}, only the ones that make sense.
fn drives(d: &J) -> J {
    J::Obj(d.get("drives").items().iter().filter_map(|(k, v)| {
        let l = v.get("letter").s().to_uppercase();
        (l.chars().count() == 1 && LETTERS.contains(&l)).then(|| (k.clone(), v.clone().with("letter", l)))
    }).collect())
}
/// Missing: {}. Damaged: put back from .bak; with no good .bak it's kept aside and the letters start again.
pub fn load() -> J {
    let p = state_file();
    let Ok(raw) = std::fs::read(py::p(&p)) else { return obj! {} };
    if let Some(d) = json::loads_bytes(&raw).filter(|d| d.is_obj()) { return drives(&d); }
    let d = hs::load(&p);
    if std::fs::read(py::p(&p)).is_ok_and(|b| !hs::valid_json(&b)) {
        let kept = listdir(dirname(&p)).unwrap_or_default().iter().any(|n| n.starts_with(&format!("{}.broken-", basename(&p))));
        let _ = if kept { std::fs::remove_file(py::p(&p)) } else { std::fs::rename(py::p(&p), py::p(&format!("{p}.broken-{}", py::strftime("%Y%m%d-%H%M%S")))) };
        hs::log_event(&format!("drive letters: {p} could not be read; kept aside, letters start again"));
    }
    drives(&d)
}
/// Changed under the lock; an error in `change` leaves the file as it was.
fn write(change: impl FnOnce(&mut J) -> Res<()>) -> Res {
    let (d, r) = hs::update(&state_file(), Some(2), |d| {
        let mut all = drives(d);
        change(&mut all)?;
        d.set("drives", all);
        if !d.has("version") { d.set("version", 1); }
        Ok::<(), Bad>(())
    })?;
    r?;
    Ok(drives(&d))
}
fn free(d: &J) -> Option<String> { LETTERS.chars().map(String::from).find(|l| !d.items().iter().any(|(_, v)| v.get("letter").s() == l)) }

pub struct Seen { pub key: String, pub name: String, pub path: String, pub kind: String }
/// Letters for these drives, in this order. Written only for one seen the first time or mounted somewhere else.
pub fn assign(seen: &[Seen]) -> Vec<(String, Option<String>)> {
    let seen: Vec<&Seen> = seen.iter().filter(|s| !s.key.is_empty() && s.key != "system").collect();
    let mut all = load();
    let todo: Vec<&Seen> = seen.iter().copied().filter(|s| !all.has(&s.key) || (!s.path.is_empty() && all.get(&s.key).get("path").s() != s.path)).collect();
    if !todo.is_empty() && (free(&all).is_some() || todo.iter().any(|s| all.has(&s.key))) {
        let r = write(|d| {
            for s in &todo {
                if d.has(&s.key) {
                    if !s.path.is_empty() { let v = d.get(&s.key).clone().with("path", &s.path); d.set(&s.key, v); }
                    continue;
                }
                let Some(l) = free(d) else { continue };
                d.set(&s.key, obj! {"letter" => l, "name" => &s.name, "path" => &s.path, "kind" => &s.kind, "since" => py::now() as i64});
            }
            Ok(())
        });
        if let Ok(d) = r { all = d; }          // a home that can't be written: the letters just aren't kept this time
    }
    seen.iter().map(|s| (s.key.clone(), all.get(&s.key).get("letter").str().map(String::from))).collect()
}
/// "Change drive letter…"
pub fn set_letter(key: &str, letter: &str) -> Res {
    let l = letter.trim().trim_end_matches(':').to_uppercase();
    if key == "system" || l == "C" { return fail("C: is always Hearth, the drive Hearth runs from"); }
    if l.chars().count() != 1 || !LETTERS.contains(&l) { return fail("Pick a letter from D: to Y: (Z: is how Windows apps see the whole system)"); }
    if key.is_empty() || key.chars().count() > 600 { return fail("Not a drive"); }
    load();                                    // a damaged file is put right first
    let d = write(|d| {
        if let Some((_, v)) = d.items().iter().find(|(k, v)| k != key && v.get("letter").s() == l) {
            let n = v.get("name").s();
            return fail(format!("{l}: is already used by {}", if n.is_empty() { "another drive" } else { n }));
        }
        let v = if d.get(key).truthy() { d.get(key).clone() } else { obj! {"name" => "", "path" => "", "kind" => "", "since" => py::now() as i64} };
        d.set(key, v.with("letter", &l).with("user", true));
        Ok(())
    })?;
    Ok(d.get(key).clone())
}

fn symlink(to: &str, at: &str) -> std::io::Result<()> { std::os::unix::fs::symlink(py::p(to), py::p(at)) }
/// The lettered drives as d:, e:… in a Wine prefix, and its users' Documents, Desktop… as your own folders.
fn map_prefix(prefix: &str, dry: bool) -> std::io::Result<J> {
    let prefix = abspath(prefix);
    let (dos, marker) = (join(&prefix, "dosdevices"), join(&prefix, ".hearth-drives.json"));
    let made = std::fs::read(py::p(&marker)).ok().and_then(|b| json::loads_bytes(&b)).unwrap_or(J::Null);
    let part = |k: &str| if made.get(k).is_obj() { made.get(k).clone() } else { obj! {} };
    let (made_links, made_folders) = (part("links"), part("folders"));
    let mut want: Vec<(String, String)> = load().items().iter().filter(|(_, v)| v.get("path").s().starts_with('/'))
        .map(|(_, v)| (v.get("letter").s().to_lowercase() + ":", v.get("path").s().to_string())).collect();
    want.sort();
    let (mut out_d, mut out_f, mut kept) = (obj! {}, obj! {}, Vec::<String>::new());
    let (mut links, mut folders) = (made_links.clone(), made_folders.clone());
    // Only a prefix that has been started once (Proton makes dosdevices then): a new app gets its letters next time.
    if isdir(&dos) {
        for (name, target) in made_links.items() {
            if want.iter().any(|w| w.0 == *name) || name.contains('/') { continue; }
            let p = join(&dos, name);
            if !dry && readlink(&p).is_ok_and(|t| t == target.s()) { std::fs::remove_file(py::p(&p))?; }
            links.pop(name);
            out_d.set(name, J::Null);
        }
        for (name, target) in &want {
            let p = join(&dos, name);
            if lexists(&p) {
                let now = readlink(&p).ok();
                if now.is_none() || made_links.get(name).str() != now.as_deref() {
                    if now.as_ref() != Some(target) { kept.push(name.clone()); }        // Wine's or yours: left alone
                    continue;
                }
                if now.as_ref() == Some(target) { links.set(name, target); out_d.set(name, target); continue; }
                if !dry { std::fs::remove_file(py::p(&p))?; }
            }
            if !dry { symlink(target, &p)?; }
            links.set(name, target);
            out_d.set(name, target);
        }
    }
    let users = joins(&prefix, &["drive_c", "users"]);
    for u in listdir(&users).unwrap_or_default() {
        if u.to_lowercase() == "public" || !isdir(&join(&users, &u)) { continue; }
        for (key, win) in USER_FOLDERS {
            let real = user_dir(key).unwrap_or_else(|| join(&my_home(), win));
            if key == "SAVED" && !dry { std::fs::create_dir_all(py::p(&real))?; }       // every Windows game's Saved Games is yours
            if !isdir(&real) || realpath(&real) == realpath(&my_home()) { continue; }
            let (p, rel) = (joins(&users, &[&u, win]), format!("{u}/{win}"));
            if let Ok(now) = readlink(&p) {
                if now != real {
                    if made_folders.get(&rel).str() != Some(now.as_str()) { continue; }   // someone else's link: left alone
                    if !dry { std::fs::remove_file(py::p(&p))?; symlink(&real, &p)?; }
                }
                folders.set(&rel, &real);
                out_f.set(&rel, &real);
                continue;
            }
            if lexists(&p) {
                // Files in it: nothing is moved. (remove_dir takes an empty folder only, so nothing slips in between.)
                if !(realdir(&p) && listdir(&p).is_ok_and(|l| l.is_empty())) { kept.push(rel); continue; }
                if !dry { std::fs::remove_dir(py::p(&p))?; }
            }
            if !dry { std::fs::create_dir_all(py::p(dirname(&p)))?; symlink(&real, &p)?; }
            folders.set(&rel, &real);
            out_f.set(&rel, &real);
        }
    }
    if !dry && (links != made_links || folders != made_folders) { hs::write_json(&marker, &obj! {"links" => links, "folders" => folders}, Some(2))?; }
    Ok(obj! {"drives" => out_d, "folders" => out_f, "kept" => kept})
}
/// The "path" lines of Steam's libraryfolders.vdf.
pub fn vdf_paths(root: &str) -> Vec<String> {
    let Ok(b) = std::fs::read(py::p(&joins(root, &["steamapps", "libraryfolders.vdf"]))) else { return vec![] };
    let Ok(rx) = regex::Regex::new(r#""path"\s+"((?:[^"\\]|\\.)*)""#) else { return vec![] };
    rx.captures_iter(&py::lossy(&b)).map(|m| m[1].replace("\\\\", "\\")).collect()
}
pub fn steam_roots() -> Vec<String> {
    let h = my_home();
    vec![joins(&h, &[".local", "share", "Steam"]), joins(&h, &[".steam", "steam"]), joins(&h, &[".var", "app", "com.valvesoftware.Steam", ".local", "share", "Steam"])]
}
/// The same for every Steam game's prefix, at each sign-in.
fn map_steam(dry: bool) -> J {
    let (mut done, mut seen) = (obj! {}, Vec::new());
    for lib in steam_roots().into_iter().flat_map(|r| { let more = vdf_paths(&r); std::iter::once(r).chain(more) }) {
        let c = joins(&lib, &["steamapps", "compatdata"]);
        for id in sorted(listdir(&c).unwrap_or_default()) {
            let pfx = joins(&c, &[&id, "pfx"]);
            let real = realpath(&pfx);
            if id.starts_with('.') || !lexists(&pfx) || seen.contains(&real) || !isdir(&join(&real, "drive_c")) { continue; }
            seen.push(real);
            let r = map_prefix(&pfx, dry).unwrap_or_else(|e| obj! {"error" => py::strerror(code(&e))});
            done.set(&pfx, r);
        }
    }
    let changed = done.items().iter().filter(|(_, r)| r.get("folders").truthy() || r.get("drives").truthy()).count();
    obj! {"prefixes" => done.items().len(), "changed" => changed, "detail" => done}
}

/// (home, user, the folder home folders are in): what the C:\ names stand for.
fn context() -> (String, String, String) {
    let h = my_home();
    let h = match h.trim_end_matches('/') { "" => "/".to_string(), t => t.to_string() };
    let or = |s: &str, d: &str| if s.is_empty() { d.to_string() } else { s.to_string() };
    (h.clone(), or(basename(&h), "you"), or(dirname(&h), "/"))
}
/// 'root', 'pf', 'x86', 'appdata' or '': the view's own pages.
fn c_page(p: &str) -> &'static str {
    let Some(r) = p.strip_prefix(C) else { return "" };
    let s: Vec<String> = r.split('/').filter(|x| !x.is_empty()).map(str::to_lowercase).collect();
    match s.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => "root",
        ["program files"] => "pf",
        ["program files (x86)"] => "x86",
        ["users", u, "appdata"] if u == context().1.to_lowercase() => "appdata",
        _ => "",
    }
}
/// What a C:\ path stands for: {path} or {error}; None when it isn't one.
fn from_c(text: &str) -> Option<J> {
    let rest = text.trim().strip_prefix(['C', 'c'])?.strip_prefix(':')?;
    if !rest.is_empty() && !rest.starts_with(['\\', '/']) { return None; }
    let mut segs: Vec<&str> = Vec::new();
    for s in rest.split(['\\', '/']) { match s { "" | "." => {} ".." => { segs.pop(); } s => segs.push(s) } }
    let (h, u, users) = context();
    let at = |root: &str, s: &[&str]| {
        let (r, j) = (root.trim_end_matches('/'), s.join("/"));
        let p = if j.is_empty() { r.to_string() } else { format!("{r}/{j}") };
        obj! {"path" => if p.is_empty() { "/".to_string() } else { p }}
    };
    let err = |t: String| obj! {"error" => t};
    let low: Vec<String> = segs.iter().map(|s| s.to_lowercase()).collect();
    let low: Vec<&str> = low.iter().map(String::as_str).collect();
    Some(match low[..] {
        [] => obj! {"path" => C},
        [pf @ ("program files" | "program files (x86)"), ..] => {
            let name = if pf == "program files" { "Program Files" } else { "Program Files (x86)" };
            if segs.len() == 1 { obj! {"path" => format!("{C}/{name}")} } else { err(format!("There's no “{}” in {name}", segs[1])) }
        }
        ["programdata", ..] => at("/var/lib", &segs[1..]),
        ["windows", ..] => at("/usr", &segs[1..]),
        ["users"] => obj! {"path" => users},
        ["users", who, ..] if who == u.to_lowercase() => match low[2..] {
            ["appdata"] => obj! {"path" => format!("{C}/Users/{u}/AppData")},
            ["appdata", "roaming", ..] => at(&format!("{h}/.config"), &segs[4..]),
            ["appdata", "local", "temp", ..] => at(&format!("{h}/.cache"), &segs[5..]),
            ["appdata", "local", ..] => at(&format!("{h}/.local/share"), &segs[4..]),
            ["appdata", ..] => err("AppData has Roaming and Local (Local\\Temp too)".into()),
            _ => at(&h, &segs[2..]),
        },
        ["users", ..] => at(&users, &segs[1..]),
        _ => obj! {"path" => format!("/{}", segs.join("/"))},
    })
}
/// Why nothing can be put here, or "" (real folders reached through the C: view work as always).
pub fn view_refusal(p: &str) -> String {
    if p.starts_with(C) {
        return match c_page(p) {
            pg @ ("pf" | "x86") => format!("You can't put files straight into {}. To add an app, install it, and it shows up here by itself.", if pg == "x86" { "Program Files (x86)" } else { "Program Files" }),
            "appdata" => "You can't put files straight into AppData: open Roaming or Local first.".into(),
            "root" => "You can't put files straight into Hearth (C:). Open a folder in it first (your own folder is in Users).".into(),
            _ => "That's a name for another folder: open it first.".into(),
        };
    }
    let p = if p.is_empty() { String::new() } else { abspath(p) };
    if under(&p, "/usr") { return "Windows (C:\\Windows) is Hearth itself: look only. Each update replaces it all at once.".into(); }
    if under(&p, "/var/lib") { return "ProgramData (C:\\ProgramData) is look only: what apps keep there is changed by the apps themselves.".into(); }
    String::new()
}

const USAGE: &str = "usage: hearth_drive_letters.py show | map-prefix PREFIX | map-steam [--dry-run] | c-path TEXT";
pub fn main(a: &[String]) -> i32 {
    let a = py::args(a);
    let a: Vec<&str> = a.iter().map(String::as_str).collect();
    let r = match a[..] {
        ["show"] => Ok(obj! {"letters" => load(), "file" => state_file()}),
        ["map-prefix", p] => map_prefix(p, false),
        ["map-steam"] => Ok(map_steam(false)),
        ["map-steam", "--dry-run"] => Ok(map_steam(true)),
        ["c-path", t] => Ok(from_c(t).unwrap_or_else(|| obj! {"error" => "That isn't a C:\\ path"})),
        _ => { eprintln!("{USAGE}"); return 2; }
    };
    match r { Ok(v) => { py::say(&v.dumps()); 0 } Err(e) => { py::say(&format!("error: {}", py::strerror(code(&e)))); 1 } }
}
