//! Whole themes (docs/mockups/checklists/whole-themes.md; the owner, Dec 25, 2026: "instead of layouts we have why not
//! have them entire and I mean entire themes"): pick one and the whole desktop looks and works that way.
//!
//! A theme is a layout (layout.rs) and the look's own settings, in groups the person can leave out. Switching is a
//! try: what was there is kept first, and it goes back by itself unless the person keeps it, after a crash or a restart
//! too (`settle` at Mantel's start). Each theme remembers how it was left, so going back puts everything where it was.
//! Everything goes through settings_file.rs (merged, atomic, .bak, never saved over a file that couldn't be read).

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::path::PathBuf;

use crate::layout::{self, Layout};
use crate::{apply, paths, settings_file as sf};

/// How long a new theme waits for "Keep it" (seconds).
pub const TRY: u64 = 20;
/// The theme everyone has before they pick one: their own desktop, as it is.
pub const OWN: &str = "hearth";

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Text,
    Switch,
    Number,
    One(&'static [&'static str]),
}

/// The desktop.json keys a theme may set besides its layout's, the group each is in, and what it may be.
const LOOK_KEYS: &[(&str, &str, Kind)] = &[
    ("dockGrow", "windows", Kind::Switch),
    ("dockIconSize", "windows", Kind::Number),
    ("deskClock", "windows", Kind::Text),
    ("fontFamily", "type", Kind::Text),
    ("soundSet", "sounds", Kind::One(&["", "hearth", "soft", "glass", "freedesktop", "off"])),
    // each whole theme's own app icons (theme-icons.js), keyboard shortcuts (hearth-system) and lock screen (Lock.qml)
    ("iconSet", "type", Kind::One(&["", "rise", "android", "windows11", "macos", "gnome", "plasma"])),
    // how every Hearth app draws its window (hearth_ui theme::os)
    ("appSet", "apps", Kind::One(&["", "rise", "android", "windows11", "macos", "gnome", "plasma"])),
    ("lockSet", "lock", Kind::One(&["", "rise", "android", "windows11", "macos", "gnome", "plasma"])),
    ("keySet", "shortcuts", Kind::One(&["", "rise", "android", "windows11", "macos", "gnome", "plasma"])),
    ("look", "colors", Kind::Text),
    ("mode", "colors", Kind::One(&["dark", "light"])),
    ("accent", "colors", Kind::Text),
    ("accentFrom", "colors", Kind::Text),
    ("subTheme", "colors", Kind::Text),
    ("wallpaper", "colors", Kind::Text),
    ("glassMaterial", "colors", Kind::One(&["", "on", "off"])),
    ("frameTint", "colors", Kind::Number),
];

/// What a theme can switch, in the page's order: (id, name).
pub const GROUPS: &[(&str, &str)] = &[
    ("windows", "Taskbar, menus and windows"),
    ("apps", "Files, Settings and every Hearth app"),
    ("shortcuts", "Keyboard shortcuts"),
    ("type", "Icons, pointer and fonts"),
    ("sounds", "Sounds and animations"),
    ("lock", "Lock screen"),
    ("colors", "Colors and wallpaper"),
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Theme {
    pub format: u32,
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub about: String,
    pub layout: Layout,
    /// the look's own settings (LOOK_KEYS)
    #[serde(default)]
    pub look: Map<String, Value>,
}

/// Hearth's own themes, each with its layout. In the program, so a Mantel from the Store brings its themes with it.
const BUILT_IN: &[&str] = &[
    include_str!("../themes/hearth.json"),
    include_str!("../themes/rise.json"),
    include_str!("../themes/android.json"),
    include_str!("../themes/windows11.json"),
    include_str!("../themes/macos.json"),
    include_str!("../themes/gnome.json"),
    include_str!("../themes/plasma.json"),
];

/// More whole themes people Get in the Hearth Store (themes/store has their files; whole-themes.md "More in the Hearth
/// Store"): (id, name). Each is a Store part called theme-<id> with its theme.json in it.
pub const MORE: &[(&str, &str)] = &[
    ("hyprland", "Hyprland"),
    ("niri", "Niri"),
    ("cinnamon", "Cinnamon"),
    ("cosmic", "COSMIC"),
    ("elementary", "elementary"),
    ("sway", "Sway"),
    ("early2000s", "Early 2000s PC"),
    ("late2000s", "Late 2000s glass"),
];

/// Where the Store puts the parts it installs (hosts/hearth-ui/apps/store parts.rs).
fn parts_dir() -> PathBuf {
    std::env::var_os("HEARTH_PARTS").map(PathBuf::from).unwrap_or_else(|| paths::home().join(".local/share/hearth/parts"))
}
/// The theme the Store installed as `theme-<id>`: the copy its part.json names.
fn from_store(id: &str) -> Option<Theme> {
    let d = parts_dir().join(format!("theme-{id}"));
    let p: Value = serde_json::from_str(&std::fs::read_to_string(d.join("part.json")).ok()?).ok()?;
    let v = p["version"].as_str().filter(|v| !v.is_empty() && !v.contains('/') && !v.starts_with('.'))?;
    let t: Theme = serde_json::from_str(&std::fs::read_to_string(d.join(v).join("theme.json")).ok()?).ok()?;
    (t.id == id && check(&t).is_empty()).then_some(t)
}
/// The Store's list, as this PC last read it, has this theme (a chip that leads nowhere is never pressable).
fn store_has(id: &str) -> bool {
    let cache = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| paths::home().join(".cache"));
    let lists = [cache.join("hearth/hearth-store/catalog.json"), PathBuf::from("/usr/share/hearth/store/catalog.json")];
    let want = format!("theme-{id}");
    lists.iter().any(|f| {
        let v: Value = std::fs::read(f).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null);
        v["apps"].as_array().is_some_and(|a| a.iter().any(|e| e["id"] == want.as_str()))
    })
}

fn dir() -> PathBuf {
    paths::layouts_dir().with_file_name("themes")
}
fn state_path() -> PathBuf {
    dir().join("state.json")
}
fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn fits(kind: Kind, v: &Value) -> bool {
    match kind {
        Kind::Text => v.as_str().map(|s| s.len() <= 1024).unwrap_or(false),
        Kind::Switch => v.is_boolean(),
        Kind::Number => v.as_i64().map(|n| (0..=100).contains(&n)).unwrap_or(false),
        Kind::One(all) => v.as_str().map(|s| all.contains(&s)).unwrap_or(false),
    }
}

/// Is this theme usable? The reasons if not.
pub fn check(t: &Theme) -> Vec<String> {
    let mut e = Vec::new();
    if t.format != 1 {
        e.push("It's made for a newer Hearth OS.".to_string());
    }
    if !crate::is_slug(&t.id) || t.id == "state" {
        e.push("Its id isn't a short name.".to_string());
    }
    if t.name.trim().is_empty() {
        e.push("It has no name.".to_string());
    }
    for (k, v) in &t.look {
        match LOOK_KEYS.iter().find(|(n, _, _)| n == k) {
            None => e.push(format!("A theme can't change \"{k}\".")),
            Some((_, _, kind)) if !fits(*kind, v) => e.push(format!("\"{k}\" can't be {v}.")),
            _ => {}
        }
    }
    e.extend(layout::check(&t.layout));
    e
}

fn built_in() -> Vec<Theme> {
    BUILT_IN.iter().filter_map(|t| serde_json::from_str(t).ok()).collect()
}

/// Every theme: Hearth's, those from the Hearth Store, then yours (a file of yours that can't be used is left out). A theme of yours never takes
/// the place of one of Hearth's.
pub fn all() -> Vec<(Theme, bool)> {
    let mut out: Vec<(Theme, bool)> = built_in().into_iter().map(|t| (t, false)).collect();
    out.extend(MORE.iter().filter_map(|(id, _)| from_store(id)).map(|t| (t, false)));
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir()).map(|r| r.flatten().map(|e| e.path()).collect()).unwrap_or_default();
    files.sort();
    for f in files {
        if f.extension().and_then(|x| x.to_str()) != Some("json") || f == state_path() {
            continue;
        }
        let t: Option<Theme> = std::fs::read_to_string(&f).ok().and_then(|s| serde_json::from_str(&s).ok());
        if let Some(t) = t {
            if check(&t).is_empty() && !out.iter().any(|(o, _)| o.id == t.id) {
                out.push((t, true));
            }
        }
    }
    out
}

/// The groups this theme has something for (the rest are still being built, and the page says so).
pub fn groups_of(t: &Theme) -> Vec<&'static str> {
    GROUPS.iter().map(|(g, _)| *g).filter(|g| *g == "windows" || LOOK_KEYS.iter().any(|(k, kg, _)| kg == g && t.look.contains_key(*k))).collect()
}

/// Everything a theme can change, as it is now: a layout's snapshot and the look's keys (null = not set).
fn snapshot() -> Value {
    let d = sf::read_json(&paths::desktop_json());
    let mut s = apply::snapshot();
    let look: Map<String, Value> = LOOK_KEYS.iter().map(|(k, _, _)| ((*k).to_string(), d.get(*k).cloned().unwrap_or(Value::Null))).collect();
    s["look"] = Value::Object(look);
    // the bar's own look too (thickness, corners, length: bar.json "bar"), so a theme's bar isn't drawn with yours
    s["barLook"] = sf::read_json(&paths::bar_json()).get("bar").cloned().unwrap_or(Value::Null);
    s
}

/// Puts the parts of a snapshot that are in GROUPS back. `theme` in desktop.json tells Mantel a whole theme changed, so
/// a key that's gone from the file goes back to its default there too.
fn put(s: &Value, groups: &[&str], id: &str) -> std::io::Result<()> {
    let look = s.get("look").and_then(Value::as_object).cloned().unwrap_or_default();
    if groups.contains(&"windows") {
        apply::restore(s)?;
        sf::update_json(&paths::bar_json(), |m| match s.get("barLook") {
            Some(v) if v.is_object() => {
                m.insert("bar".into(), v.clone());
            }
            _ => {
                m.remove("bar");
            }
        })?;
    }
    sf::update_json(&paths::desktop_json(), |m| {
        for (k, g, _) in LOOK_KEYS {
            if !groups.contains(g) {
                continue;
            }
            match look.get(*k) {
                Some(v) if !v.is_null() => {
                    m.insert((*k).into(), v.clone());
                }
                _ => {
                    m.remove(*k);
                }
            }
        }
        m.insert("theme".into(), Value::String(id.into()));
    })?;
    Ok(())
}

fn state() -> Result<Map<String, Value>, String> {
    match sf::read(&state_path()) {
        sf::Read::Ok(m) | sf::Read::Restored(m) => Ok(m),
        sf::Read::Missing => Ok(Map::new()),
        sf::Read::Unreadable => Err("Your themes' file couldn't be read, so nothing was changed.".into()),
    }
}
fn save_state(m: Map<String, Value>) -> Result<(), String> {
    std::fs::create_dir_all(dir()).map_err(|e| e.to_string())?;
    sf::write_json(&state_path(), &Value::Object(m)).map(|_| ()).map_err(|e| format!("Couldn't keep what's there now ({e}); nothing changed."))
}

/// The theme in use ("hearth" until one is kept).
pub fn current() -> String {
    state().ok().and_then(|m| m.get("theme").and_then(Value::as_str).map(String::from)).unwrap_or_else(|| OWN.into())
}

/// Try a theme: what's there now is kept first, then GROUPS of it are put in place (none given: all it has). It goes
/// back by itself unless `keep` comes within TRY seconds.
pub fn switch(id: &str, groups: &[String]) -> Result<(), String> {
    let (t, _) = all().into_iter().find(|(t, _)| t.id == id).ok_or_else(|| format!("There's no theme called \"{id}\"."))?;
    let bad = check(&t);
    if !bad.is_empty() {
        return Err(bad.join(" "));
    }
    // another one was still being tried: that one goes back first, so "back" always means your own desktop
    if state()?.contains_key("trying") {
        back()?;
    }
    let mut st = state()?;
    let from = current();
    if from == t.id {
        return Err(format!("{} is already in use.", t.name));
    }
    let kept = st.get("kept").and_then(|k| k.get(&t.id)).cloned();
    // One you've used before comes back as you left it, all of it when it's your own desktop.
    let have: Vec<&str> = if kept.is_some() || t.id == OWN { GROUPS.iter().map(|g| g.0).collect() } else { groups_of(&t) };
    let on: Vec<&str> = have.into_iter().filter(|g| groups.is_empty() || (t.id == OWN) || groups.iter().any(|x| x == g)).collect();
    if on.is_empty() {
        return Err("Pick at least one thing to switch.".into());
    }
    let target = kept.unwrap_or_else(|| {
        let mut s = apply::target(&t.layout);
        s["look"] = Value::Object(t.look.clone());
        s
    });
    let before = snapshot();
    st.insert("trying".into(), json!({ "to": t.id, "from": from, "until": now() + TRY, "before": before }));
    save_state(st)?;
    if let Err(e) = put(&target, &on, &t.id) {
        let _ = back();
        return Err(format!("Couldn't switch ({e}); your desktop is as it was."));
    }
    sf::log_event(&format!("theme {} being tried (from {from})", t.id));
    Ok(())
}

/// Keep the theme being tried. How the last one was left is remembered.
pub fn keep() -> Result<String, String> {
    let mut st = state()?;
    let Some(tr) = st.remove("trying") else { return Err("No new theme is waiting.".into()) };
    let (to, from) = (tr["to"].as_str().unwrap_or(OWN).to_string(), tr["from"].as_str().unwrap_or(OWN).to_string());
    let mut kept = st.get("kept").and_then(Value::as_object).cloned().unwrap_or_default();
    kept.insert(from, tr["before"].clone());
    st.insert("kept".into(), Value::Object(kept));
    st.insert("theme".into(), Value::String(to.clone()));
    save_state(st)?;
    sf::log_event(&format!("theme {to} kept"));
    Ok(to)
}

/// Put back what was there before the theme being tried.
pub fn back() -> Result<(), String> {
    let mut st = state()?;
    let Some(tr) = st.get("trying").cloned() else { return Err("No new theme is waiting.".into()) };
    let from = tr["from"].as_str().unwrap_or(OWN).to_string();
    let every: Vec<&str> = GROUPS.iter().map(|g| g.0).collect();
    put(&tr["before"], &every, &from).map_err(|e| format!("Couldn't put it back yet ({e})."))?;
    st.remove("trying");
    save_state(st)?;
    sf::log_event(&format!("theme: back to {from}"));
    Ok(())
}

/// Seconds left to keep the theme being tried (never more than TRY, whatever the clock did).
fn left(tr: &Value) -> u64 {
    tr["until"].as_u64().unwrap_or(0).saturating_sub(now()).min(TRY)
}

/// A theme nobody kept goes back: when its time is up, or at once when Mantel just started (`start`: it crashed, the PC
/// restarted or was turned off while trying). True when something was put back.
pub fn settle(start: bool) -> Result<bool, String> {
    match state()?.get("trying") {
        Some(tr) if start || left(tr) == 0 => back().map(|_| true),
        _ => Ok(false),
    }
}

/// Today's desktop as a theme of yours (Make your own).
pub fn save(name: &str) -> Result<String, String> {
    let name: String = name.trim().chars().take(60).collect();
    let slug: Vec<String> = name.to_lowercase().split(|c: char| !c.is_ascii_alphanumeric()).filter(|s| !s.is_empty()).map(String::from).collect();
    let id: String = format!("my-{}", slug.join("-")).chars().take(44).collect();
    if slug.is_empty() {
        return Err("Give it a name with some letters or digits.".into());
    }
    if all().iter().any(|(t, _)| t.id == id) {
        return Err(format!("You already have a theme called {name}."));
    }
    let look = snapshot()["look"].as_object().cloned().unwrap_or_default().into_iter().filter(|(k, v)| LOOK_KEYS.iter().any(|(n, _, kind)| n == k && fits(*kind, v))).collect();
    let t = Theme { format: 1, id: id.clone(), name: name.clone(), about: String::new(), layout: apply::today(&id, &name), look };
    let bad = check(&t);
    if !bad.is_empty() {
        return Err(bad.join(" "));
    }
    std::fs::create_dir_all(dir()).map_err(|e| e.to_string())?;
    sf::write_json(&dir().join(format!("{id}.json")), &serde_json::to_value(&t).unwrap()).map_err(|e| e.to_string())?;
    Ok(id)
}

/// A theme from a file (Get new › From a file): checked, then one of yours. Its name.
pub fn add(text: &str) -> Result<String, String> {
    let t: Theme = serde_json::from_str(text).map_err(|_| "That isn't a Hearth theme.".to_string())?;
    let bad = check(&t);
    if !bad.is_empty() {
        return Err(format!("That theme can't be used. {}", bad.join(" ")));
    }
    if all().iter().any(|(o, _)| o.id == t.id) {
        return Err(format!("You already have {}.", t.name));
    }
    std::fs::create_dir_all(dir()).map_err(|e| e.to_string())?;
    sf::write_json(&dir().join(format!("{}.json", t.id)), &serde_json::to_value(&t).unwrap()).map_err(|e| e.to_string())?;
    Ok(t.name)
}

/// Delete a theme of yours (never one in use or being tried, never one of Hearth's).
pub fn remove(id: &str) -> Result<(), String> {
    let (t, mine) = all().into_iter().find(|(t, _)| t.id == id).ok_or("There's no such theme.")?;
    if !mine {
        let store = MORE.iter().any(|m| m.0 == id);
        return Err(format!("{} {}", t.name, if store { "is from the Hearth Store. Remove it there." } else { "comes with Hearth." }));
    }
    let mut st = state()?;
    if current() == id || st.get("trying").map(|x| x["to"] == id).unwrap_or(false) {
        return Err(format!("{} is in use. Switch to another theme first.", t.name));
    }
    std::fs::remove_file(dir().join(format!("{id}.json"))).map_err(|e| e.to_string())?;
    if let Some(k) = st.get_mut("kept").and_then(Value::as_object_mut) {
        if k.remove(id).is_some() {
            save_state(st)?;
        }
    }
    Ok(())
}

/// What a theme uses or follows that others made, and its license: said on the Themes page while it's picked.
fn credit(id: &str) -> &'static str {
    match id {
        "gnome" => "Pointer and icons: Adwaita by the GNOME Project (LGPL 3 or CC BY-SA 3.0). Font: Inter by Rasmus Andersson (OFL). Sounds: the freedesktop sound theme.",
        "plasma" => "Pointer and icons: Breeze by KDE (LGPL and GPL). Font: Noto Sans by Google (OFL). Sounds: the freedesktop sound theme.",
        "windows11" => "Drawn by Hearth. Font: Noto Sans by Google (OFL).",
        "macos" => "Drawn by Hearth. Font: Inter by Rasmus Andersson (OFL).",
        "android" => "After ii-p3drovfx by P3DROVFX, github.com/P3DROVFX/ii-p3drovfx (GPL 3.0). Drawn and written by Hearth.",
        _ => "",
    }
}

/// What the Themes page shows.
pub fn status() -> Value {
    let st = state();
    let m = st.clone().unwrap_or_default();
    let cur = current();
    let themes: Vec<Value> = all()
        .into_iter()
        .map(|(t, mine)| {
            let has = groups_of(&t);
            let used = m.get("kept").and_then(|k| k.get(&t.id)).is_some();
            json!({ "id": t.id, "name": t.name, "about": t.about, "credit": credit(&t.id), "mine": mine, "inUse": t.id == cur, "usedBefore": used, "groups": has, "layout": t.layout, "look": t.look })
        })
        .collect();
    let trying = m.get("trying").map(|t| json!({ "to": t["to"], "from": t["from"], "left": left(t) })).unwrap_or(Value::Null);
    let groups: Vec<Value> = GROUPS.iter().map(|(id, n)| json!({ "id": id, "name": n })).collect();
    let more: Vec<Value> = MORE.iter().map(|(id, n)| json!({ "id": id, "name": n, "app": format!("theme-{id}"), "have": themes.iter().any(|t| t["id"] == *id), "inStore": store_has(id) })).collect();
    json!({ "theme": cur, "trying": trying, "groups": groups, "themes": themes, "more": more, "problem": st.err().unwrap_or_default() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    static ENV: Mutex<()> = Mutex::new(());

    fn home(desktop: &str) -> (tempfile::TempDir, std::sync::MutexGuard<'static, ()>) {
        let g = ENV.lock().unwrap_or_else(|e| e.into_inner());
        let d = tempfile::tempdir().unwrap();
        std::env::set_var("HOME", d.path());
        std::env::remove_var("XDG_CONFIG_HOME");
        std::env::remove_var("XDG_DATA_HOME");
        std::env::set_var("XDG_STATE_HOME", d.path().join("state"));
        std::fs::create_dir_all(paths::desktop_json().parent().unwrap()).unwrap();
        std::fs::write(paths::desktop_json(), desktop).unwrap();
        (d, g)
    }
    fn desk() -> Value {
        sf::read_json(&paths::desktop_json())
    }
    /// desktop.json without the marker of which theme it is
    fn plain() -> Value {
        let mut v = desk();
        v.as_object_mut().unwrap().remove("theme");
        v
    }
    const MINE: &str = r#"{"look":"steam","mode":"dark","accent":"","wallpaper":"/home/me/cat.png","barLayout":"split","nightLight":true,"dockIconSize":40}"#;

    #[test]
    fn every_built_in_theme_can_be_used() {
        assert_eq!(built_in().len(), BUILT_IN.len(), "a built-in theme's file can't be read");
        for t in built_in() {
            assert!(check(&t).is_empty(), "{}: {:?}", t.id, check(&t));
        }
    }

    #[test]
    fn the_stores_themes_can_be_used_and_only_once_theyre_here() {
        let (d, _g) = home(MINE);
        std::env::remove_var("HEARTH_PARTS");
        std::env::set_var("XDG_CACHE_HOME", d.path().join("cache"));
        assert_eq!(all().len(), BUILT_IN.len(), "none of them is there before you Get it");
        for (id, name) in MORE {
            let f = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("themes/store/{id}.json"));
            let text = std::fs::read_to_string(f).unwrap();
            let t: Theme = serde_json::from_str(&text).unwrap();
            assert!(check(&t).is_empty(), "{id}: {:?}", check(&t));
            assert_eq!((t.id.as_str(), t.name.as_str()), (*id, *name));
            let part = d.path().join(format!(".local/share/hearth/parts/theme-{id}"));
            std::fs::create_dir_all(part.join("1.18.1")).unwrap();
            std::fs::write(part.join("part.json"), r#"{"version":"1.18.1"}"#).unwrap();
            std::fs::write(part.join("1.18.1/theme.json"), text).unwrap();
            switch(id, &[]).unwrap();
            assert_eq!(desk()["look"], format!("_{id}").as_str());
            assert!(settle(true).unwrap());
            assert_eq!(plain(), serde_json::from_str::<Value>(MINE).unwrap(), "{id}: back exactly");
            assert!(remove(id).unwrap_err().contains("Hearth Store"));
        }
        let s = status();
        assert!(s["more"].as_array().unwrap().iter().all(|m| m["have"] == true && m["inStore"] == false));
        let list = d.path().join("cache/hearth/hearth-store");
        std::fs::create_dir_all(&list).unwrap();
        std::fs::write(list.join("catalog.json"), r#"{"apps":[{"id":"theme-niri"}]}"#).unwrap();
        assert!(store_has("niri") && !store_has("sway"));
        std::env::remove_var("XDG_CACHE_HOME");
    }

    #[test]
    fn a_theme_from_a_file() {
        let (_d, _g) = home(MINE);
        assert!(add("not a theme").is_err());
        assert!(add(BUILT_IN[3]).unwrap_err().contains("already have"));
        let mine = BUILT_IN[3].replacen("\"windows11\"", "\"cousins\"", 1);
        add(&mine).unwrap();
        assert!(all().iter().any(|(t, m)| t.id == "cousins" && *m));
        assert!(add(&mine).is_err(), "never over one you have");
        assert!(add(&BUILT_IN[3].replacen("\"windows11\"", "\"x\"", 1).replacen("\"look\": {", "\"look\": {\"password\": \"x\",", 1)).is_err());
        remove("cousins").unwrap();
    }

    #[test]
    fn a_theme_nobody_keeps_goes_back_exactly() {
        let (_d, _g) = home(MINE);
        let was: Value = serde_json::from_str(MINE).unwrap();
        for t in built_in().into_iter().filter(|t| t.id != OWN) {
            switch(&t.id, &[]).unwrap();
            assert_eq!(desk()["layout"], t.layout.id.as_str());
            assert_eq!(desk()["nightLight"], true, "what a theme doesn't own stays");
            assert!(!settle(false).unwrap(), "it waits its time");
            assert!(settle(true).unwrap(), "Mantel started again while it was tried: back");
            assert_eq!(plain(), was, "{}", t.id);
            assert_eq!(current(), OWN);
        }
        assert!(!settle(true).unwrap(), "nothing left to put back");
    }

    #[test]
    fn time_running_out_puts_it_back_and_a_wrong_clock_never_waits_longer() {
        let (_d, _g) = home(MINE);
        switch("windows11", &[]).unwrap();
        let mut st = state().unwrap();
        st["trying"]["until"] = json!(now() + 90_000);
        assert_eq!(left(&st["trying"]), TRY);
        st["trying"]["until"] = json!(now().saturating_sub(1));
        save_state(st).unwrap();
        assert!(settle(false).unwrap());
        assert_eq!(plain(), serde_json::from_str::<Value>(MINE).unwrap());
    }

    #[test]
    fn keeping_one_and_coming_back_puts_everything_where_it_was() {
        let (_d, _g) = home(MINE);
        let was: Value = serde_json::from_str(MINE).unwrap();
        switch("macos", &[]).unwrap();
        assert_eq!(keep().unwrap(), "macos");
        assert_eq!(current(), "macos");
        // changed while on it: remembered for that theme only
        sf::merge_json(&paths::desktop_json(), json!({ "dockIconSize": 60 }).as_object().unwrap()).unwrap();
        switch(OWN, &[]).unwrap();
        keep().unwrap();
        assert_eq!(plain(), was, "your own desktop, as you left it");
        switch("macos", &[]).unwrap();
        assert_eq!(desk()["dockIconSize"], 60, "and that theme as you left it");
    }

    #[test]
    fn your_bars_own_look_waits_for_you() {
        let (_d, _g) = home(MINE);
        std::fs::create_dir_all(paths::bar_json().parent().unwrap()).unwrap();
        std::fs::write(paths::bar_json(), r#"{"bar":{"thick":70,"len":"fit"},"clockZones":["Europe/Paris"]}"#).unwrap();
        let was = sf::read_json(&paths::bar_json());
        switch("windows11", &[]).unwrap();
        let b = sf::read_json(&paths::bar_json());
        assert!(b.get("bar").is_none(), "the theme's bar isn't drawn with your thickness");
        assert_eq!(b["clockZones"][0], "Europe/Paris");
        back().unwrap();
        assert_eq!(sf::read_json(&paths::bar_json()), was);
    }

    #[test]
    fn only_the_groups_you_pick_change() {
        let (_d, _g) = home(MINE);
        switch("windows11", &["windows".into()]).unwrap();
        let d = desk();
        assert_eq!(d["layout"], "windows11");
        assert_eq!(d["look"], "steam", "colors were left out");
        assert_eq!(d["wallpaper"], "/home/me/cat.png");
        assert!(switch("macos", &["nothing-like-it".into()]).is_err(), "nothing it has was picked");
    }

    #[test]
    fn picking_another_while_trying_still_goes_back_to_yours() {
        let (_d, _g) = home(MINE);
        switch("windows11", &[]).unwrap();
        switch("gnome", &[]).unwrap();
        back().unwrap();
        assert_eq!(plain(), serde_json::from_str::<Value>(MINE).unwrap());
        assert!(back().is_err());
    }

    #[test]
    fn a_broken_state_file_changes_nothing() {
        let (_d, _g) = home(MINE);
        std::fs::create_dir_all(dir()).unwrap();
        std::fs::write(state_path(), "{ half").unwrap();
        assert!(switch("gnome", &[]).is_err());
        assert_eq!(desk(), serde_json::from_str::<Value>(MINE).unwrap());
    }

    #[test]
    fn your_own_themes() {
        let (_d, _g) = home(MINE);
        let id = save("Couch night!").unwrap();
        assert_eq!(id, "my-couch-night");
        assert!(save("Couch night").is_err(), "never over one you have");
        switch("windows11", &[]).unwrap();
        keep().unwrap();
        switch(&id, &[]).unwrap();
        keep().unwrap();
        assert_eq!(desk()["dockIconSize"], 40);
        assert_eq!(desk()["wallpaper"], "/home/me/cat.png");
        assert!(remove(&id).is_err(), "in use");
        assert!(remove("windows11").is_err(), "Hearth's");
        switch(OWN, &[]).unwrap();
        keep().unwrap();
        remove(&id).unwrap();
        assert!(!all().iter().any(|(t, _)| t.id == id));
    }

    #[test]
    fn a_theme_cant_touch_anything_else() {
        let mut t = built_in().remove(1);
        t.look.insert("gameModeOff".into(), json!(true));
        t.look.insert("mode".into(), json!("purple"));
        assert_eq!(check(&t).len(), 2);
    }
}
