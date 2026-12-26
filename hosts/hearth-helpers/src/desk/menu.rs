//! hearth-menu: the app menu editor. Your own copy of an app's entry in ~/.local/share/applications, marked
//! X-Hearth-Edited; the system's file is never touched, and "Put back" removes only a copy Hearth made.
use super::*;
use crate::files::{base::data_home, desktop};
use crate::obj;
use crate::py::path::*;
use crate::settings_io as hs;

const MARK: &str = "X-Hearth-Edited";
const CATEGORIES: [(&str, &str); 11] = [("AudioVideo", "Music and video"), ("Development", "Programming"), ("Education", "Learning"), ("Game", "Games"), ("Graphics", "Graphics"), ("Network", "Internet"),
    ("Office", "Office"), ("Science", "Science"), ("Settings", "Settings"), ("System", "System"), ("Utility", "Accessories")];
fn category(c: &str) -> bool { CATEGORIES.iter().any(|x| x.0 == c) }
fn apps_dir() -> String { join(&data_home(), "applications") }
/// Every byte kept: what isn't UTF-8 in somebody's entry goes back as it was.
fn read(f: &str) -> String { std::fs::read(py::p(f)).map(|b| py::from_bytes(&b)).unwrap_or_default() }
fn marked(t: &str) -> bool { t.contains("X-Hearth-Edited=true") }

fn list() -> J {
    let mine = apps_dir() + "/";
    let mut out: Vec<J> = desktop::entries().iter().filter_map(|(id, a)| {
        let f = &a.f;
        let yes = |k: &str| f.s(k).to_lowercase() == "true";
        if f.get("Type").unwrap_or("Application") != "Application" || f.s("Exec").is_empty() || yes("Hidden") { return None; }
        let yours = a.file.starts_with(&mine) && marked(&read(&a.file));
        Some(obj! {"id" => id, "name" => f.get("Name").unwrap_or(&id[..id.len() - 8]), "comment" => f.s("Comment"), "icon" => f.s("Icon"), "exec" => f.s("Exec"),
            "category" => f.s("Categories").split(';').find(|c| category(c)).unwrap_or(""), "terminal" => yes("Terminal"), "hidden" => yes("NoDisplay"), "yours" => yours, "own" => yours && id.starts_with("hearth-menu-")})
    }).collect();
    out.sort_by_key(|a| a.get("name").s().to_lowercase());
    obj! {"apps" => out, "categories" => CATEGORIES.iter().map(|(k, v)| obj! {"id" => *k, "label" => *v}).collect::<Vec<J>>()}
}
/// Sets `key` in [Desktop Entry] (None takes it out). `all`: its translations go too, so the new words show in every language.
fn put(text: &str, key: &str, value: Option<&str>, all: bool) -> String {
    const MAIN: &str = "[Desktop Entry]";
    let new = value.map(|v| format!("{key}={v}"));
    let (mut out, mut sec, mut done) = (Vec::<String>::new(), None::<String>, new.is_none());
    for l in text.lines() {
        let s = l.trim();
        if s.starts_with('[') {
            if sec.as_deref() == Some(MAIN) && !done {
                while out.last().is_some_and(|l| l.trim().is_empty()) { out.pop(); }
                out.extend([new.clone().unwrap_or_default(), String::new()]);
                done = true;
            }
            sec = Some(s.into());
        } else if let (Some(MAIN), Some((k, _))) = (sec.as_deref(), s.split_once('=')) {
            let k = k.trim();
            if k == key { if !done { out.push(new.clone().unwrap_or_default()); done = true; } continue; }
            if all && k.strip_prefix(key).is_some_and(|r| r.starts_with('[') && r.ends_with(']') && r.len() > 2) { continue; }
        }
        out.push(l.into());
    }
    if let (false, Some(n)) = (done, new) {
        if sec.is_none() { out.insert(0, MAIN.into()); }
        match out.iter().position(|l| l.trim() == MAIN) { Some(i) if sec.as_deref().is_some_and(|s| s != MAIN) => out.insert(i + 1, n), _ => out.push(n) }
    }
    out.join("\n").trim_end_matches('\n').to_string() + "\n"
}
/// What the page sent, checked.
fn clean(r: &J, new: bool) -> Res {
    if !r.is_obj() { return no("bad input"); }
    let mut o = obj! {};
    for (k, v) in r.items() {
        match k.as_str() {
            "name" | "comment" | "icon" | "exec" => {
                let t = match v { J::Null => String::new(), J::Str(s) => s.trim().to_string(), v => v.dumps() };
                if t.chars().any(|c| (c as u32) < 32 || c == '\x7f') || t.chars().count() > if k == "exec" { 2000 } else { 200 } { return no(format!("{k} must be one line")); }
                if t.is_empty() && (k == "name" || k == "exec") { return no(if new { "an app needs a name and a command".to_string() } else { format!("{k} can't be empty") }); }
                o.set(k, t);
            }
            "category" => { if !v.str().is_some_and(|c| c.is_empty() || category(c)) { return no("not a menu category"); } o.set(k, v.clone()); }
            "terminal" | "hidden" => o.set(k, v.truthy()),
            k => return no(format!("unknown field {k}")),
        }
    }
    Ok(o)
}
fn apply(mut t: String, c: &J, mark: bool) -> String {
    for (k, key) in [("name", "Name"), ("comment", "Comment"), ("icon", "Icon"), ("exec", "Exec")] {
        if let Some(v) = c.get(k).str() { t = put(&t, key, Some(v).filter(|v| !v.is_empty()), k == "name" || k == "comment"); }
    }
    if let Some(cat) = c.get("category").str() {
        let old = t.lines().find_map(|l| l.strip_prefix("Categories=")).unwrap_or("").to_string();
        let v: Vec<&str> = std::iter::once(cat).filter(|c| !c.is_empty()).chain(old.split(';').filter(|x| !x.is_empty() && !category(x))).collect();
        t = put(&t, "Categories", Some(&(v.join(";") + ";")), false);
    }
    if c.has("terminal") { t = put(&t, "Terminal", Some(if c.get("terminal").truthy() { "true" } else { "false" }), false); }
    if c.has("hidden") { t = put(&t, "NoDisplay", c.get("hidden").truthy().then_some("true"), false); }
    if mark { put(&t, MARK, Some("true"), false) } else { t }
}
fn save(id: &str, r: Res) -> Res {
    if !app_id(id) { return no("not an app"); }
    let ents = desktop::entries();
    let r = r?;
    let Some(a) = ents.get(id) else { return no("that app isn't installed") };
    let c = clean(&r, false)?;
    let t = read(&a.file);
    // Your own entry that Hearth didn't make stays yours: changed in place, never marked (so Put back can't delete it).
    let yours = realpath(&a.file).starts_with(&(realpath(&apps_dir()) + "/")) && !marked(&t);
    let dest = if yours { a.file.clone() } else { join(&apps_dir(), id) };
    hs::write_text(&dest, &apply(t, &c, !yours))?;
    Ok(obj! {"ok" => true, "id" => id})
}
fn new(r: Res) -> Res {
    let mut c = clean(&r?, true)?;
    if !c.has("name") || !c.has("exec") { return no("an app needs a name and a command"); }
    let base = slug(c.get("name").s(), "app");
    let id = (1..).map(|i| if i == 1 { format!("hearth-menu-{base}.desktop") } else { format!("hearth-menu-{base}-{i}.desktop") }).find(|n| !lexists(&join(&apps_dir(), n))).unwrap_or_default();
    if !c.has("category") { c.set("category", "Utility"); }
    hs::write_text(&join(&apps_dir(), &id), &apply("[Desktop Entry]\nType=Application\n".into(), &c, true))?;
    Ok(obj! {"ok" => true, "id" => id})
}
fn reset(id: &str) -> Res {
    if !app_id(id) { return no("not an app"); }
    let f = join(&apps_dir(), id);
    if !isfile(&f) || !marked(&read(&f)) { return no("there's no change of Hearth's to put back for that app"); }
    std::fs::remove_file(py::p(&f))?;
    Ok(obj! {"ok" => true})
}
pub fn main(a: &[String]) -> i32 {
    let a = py::args(a);
    let a: Vec<&str> = a.iter().map(String::as_str).collect();
    answer(match a[..] {
        ["list", ..] => Some(Ok(list())),
        ["save", id] => Some(save(id, input_json())),
        ["new", ..] => Some(new(input_json())),
        ["reset", id] => Some(reset(id)),
        _ => None,
    })
}
