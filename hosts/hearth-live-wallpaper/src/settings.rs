//! ~/.config/nimbus/live-wallpaper.json, through settings_file.rs (red flag 9): atomic, .bak, merged under a lock, never
//! defaults over a file that couldn't be read. Only the person's own choices are written here. A wallpaper that failed
//! is remembered in the state file instead, so the choice stays.
//!
//! {"all": id, "screens": {"DP-1": id or null}, "added": [paths], "volume": 0-100, "sound": bool, "fps": 10-240,
//!  "pause_in_games", "pause_when_covered", "pause_on_battery", "quiet_for_others", "web_online": bool, "favorites": [ids],
//!  "lists": {"DP-1": {"items": [ids], "minutes", "shuffle"}},
//!  "wallpapers": {id: {"options": {}, "volume", "sound", "scale", "speed", "network", "mouse", "colors"}}}
use crate::settings_file as sf;
use crate::turns::List;
use serde_json::{Map, Value, json};
use std::path::PathBuf;

pub struct Settings { path: PathBuf, pub map: Map<String, Value>, pub unreadable: bool }

pub fn default(key: &str) -> Value {
    match key {
        "volume" => json!(50), "sound" => json!(false), "fps" => json!(30),
        "pause_on_battery" | "pause_when_covered" | "pause_in_games" | "quiet_for_others" | "mouse" | "colors" => json!(true),
        "scale" => json!("fill"), "speed" => json!(1.0), "network" | "web_online" => json!(false),
        _ => Value::Null,
    }
}
/// The value when it's one this setting can have.
fn valid(key: &str, v: &Value) -> bool {
    match key {
        "volume" => v.as_u64().is_some_and(|n| n <= 100),
        "fps" => v.as_u64().is_some_and(|n| (10..=240).contains(&n)),
        "sound" | "pause_on_battery" | "pause_when_covered" | "pause_in_games" | "quiet_for_others" | "web_online" | "network" | "mouse" | "colors" => v.is_boolean(),
        "scale" => v.as_str().is_some_and(|s| ["fill", "fit", "stretch", "center"].contains(&s)),
        "speed" => v.as_f64().is_some_and(|s| (0.25..=2.0).contains(&s)),
        _ => false,
    }
}
pub const GENERAL: [&str; 9] = ["volume", "sound", "fps", "scale", "pause_on_battery", "pause_when_covered", "pause_in_games", "quiet_for_others", "web_online"];
pub const PER_WALLPAPER: [&str; 7] = ["volume", "sound", "scale", "speed", "network", "mouse", "colors"];
const MAX_LIST: usize = 500;

impl Settings {
    pub fn load(path: PathBuf) -> Self {
        let r = sf::read(&path);
        let unreadable = r == sf::Read::Unreadable;
        Self { path, map: r.map().unwrap_or_default(), unreadable }
    }
    fn change(&mut self, f: impl FnOnce(&mut Map<String, Value>)) -> Result<(), String> {
        let (m, ()) = sf::update_json(&self.path, f).map_err(|e| format!("Hearth couldn't save that ({e}). Nothing was changed."))?;
        self.map = m;
        self.unreadable = false;
        Ok(())
    }
    pub fn get(&self, key: &str) -> Value { self.map.get(key).filter(|v| valid(key, v)).cloned().unwrap_or_else(|| default(key)) }
    fn own(&self, id: &str) -> Option<&Map<String, Value>> { self.map.get("wallpapers")?.get(id)?.as_object() }
    /// A wallpaper's own value, else the general one.
    pub fn of(&self, id: &str, key: &str) -> Value { self.own(id).and_then(|m| m.get(key)).filter(|v| valid(key, v)).cloned().unwrap_or_else(|| self.get(key)) }
    pub fn options(&self, id: &str) -> Map<String, Value> { self.own(id).and_then(|m| m.get("options")).and_then(Value::as_object).cloned().unwrap_or_default() }
    /// Whether a web wallpaper may go online: its own switch, else the one for all of them.
    pub fn online(&self, id: &str) -> bool { self.own(id).and_then(|m| m.get("network")).and_then(Value::as_bool).unwrap_or_else(|| self.get("web_online") == json!(true)) }
    pub fn favorites(&self) -> Vec<String> { self.strings("favorites") }
    pub fn favorite(&mut self, id: &str, on: bool) -> Result<(), String> {
        let mut l = self.favorites();
        l.retain(|x| x != id);
        if on { l.push(id.into()); }
        self.change(|m| { m.insert("favorites".into(), json!(l)); })
    }
    /// A screen's own list, when it has one with something in it.
    pub fn list(&self, screen: &str) -> Option<List> {
        let l = self.map.get("lists")?.get(screen)?;
        let items: Vec<String> = l.get("items")?.as_array()?.iter().filter_map(|v| v.as_str().map(String::from)).take(MAX_LIST).collect();
        (!items.is_empty()).then(|| List { items, minutes: l["minutes"].as_u64().filter(|m| (1..=10_080).contains(m)).unwrap_or(30), shuffle: l["shuffle"].as_bool().unwrap_or(false) })
    }
    /// None: this screen has no list any more. The wallpaper it had before comes back.
    pub fn set_list(&mut self, screen: &str, list: Option<&List>) -> Result<(), String> {
        if let Some(l) = list {
            if l.items.is_empty() || l.items.len() > MAX_LIST { return Err("A list needs at least one wallpaper, and at most 500.".into()); }
            if !(1..=10_080).contains(&l.minutes) { return Err("A list changes every minute at the most, and every week at the least.".into()); }
        }
        self.change(|m| {
            if !m.get("lists").is_some_and(Value::is_object) { m.insert("lists".into(), json!({})); }
            if let Some(o) = m.get_mut("lists").and_then(Value::as_object_mut) {
                match list { Some(l) => { o.insert(screen.into(), json!({"items": l.items, "minutes": l.minutes, "shuffle": l.shuffle})); } None => { o.remove(screen); } }
            }
        })
    }
    pub fn added(&self) -> Vec<String> { self.strings("added") }
    fn strings(&self, key: &str) -> Vec<String> { self.map.get(key).and_then(Value::as_array).map(|a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect()).unwrap_or_default() }
    /// What this screen should play: its own (null: nothing on this one), else the one for every screen.
    pub fn wanted(&self, screen: &str) -> Option<String> {
        match self.map.get("screens").and_then(|s| s.get(screen)) {
            Some(Value::String(s)) if !s.is_empty() => Some(s.clone()),
            Some(Value::Null) => None,
            _ => self.map.get("all").and_then(Value::as_str).filter(|s| !s.is_empty()).map(String::from),
        }
    }
    pub fn anything(&self) -> bool {
        self.map.get("lists").and_then(Value::as_object).is_some_and(|m| !m.is_empty()) || self.map.get("all").and_then(Value::as_str).is_some_and(|s| !s.is_empty()) || self.map.get("screens").and_then(Value::as_object).is_some_and(|m| m.values().any(Value::is_string))
    }
    /// Choosing one for a screen ends that screen's list; for every screen, all of them.
    pub fn play(&mut self, screen: Option<&str>, id: Option<&str>) -> Result<(), String> {
        self.change(|m| match screen {
            Some(s) => {
                if let Some(l) = m.get_mut("lists").and_then(Value::as_object_mut) { l.remove(s); }
                if !m.get("screens").is_some_and(Value::is_object) { m.insert("screens".into(), json!({})); }
                m["screens"][s] = id.map(Value::from).unwrap_or(Value::Null);
            }
            None => { m.remove("screens"); m.remove("lists"); match id { Some(i) => { m.insert("all".into(), json!(i)); } None => { m.remove("all"); } } }
        })
    }
    pub fn add(&mut self, id: &str, there: bool) -> Result<(), String> {
        let mut l = self.added();
        l.retain(|x| x != id);
        if there { l.push(id.into()); }
        self.change(|m| { m.insert("added".into(), json!(l)); })
    }
    /// Changes settings (`id` None) or one wallpaper's own. Null goes back to the default. Everything is checked first.
    pub fn set(&mut self, id: Option<&str>, values: &Map<String, Value>) -> Result<(), String> {
        let known: &[&str] = if id.is_some() { &PER_WALLPAPER } else { &GENERAL };
        for (k, v) in values {
            if !known.contains(&k.as_str()) { return Err(format!("There's no setting called {}.", crate::library::plain(k, 60))); }
            if !v.is_null() && !valid(k, v) { return Err(format!("{k} can't be {}.", crate::library::plain(&v.to_string(), 60))); }
        }
        self.change(|m| {
            let to = match id { None => Some(m), Some(i) => own_mut(m, i) };
            if let Some(to) = to { for (k, v) in values { if v.is_null() { to.remove(k); } else { to.insert(k.clone(), v.clone()); } } }
        })
    }
    /// `values` were checked against the wallpaper (library::clean_options). Null puts them all back.
    pub fn set_options(&mut self, id: &str, values: Option<&Map<String, Value>>) -> Result<(), String> {
        self.change(|m| if let Some(o) = own_mut(m, id) {
            match values {
                None => { o.remove("options"); }
                Some(v) => { let mut have = o.get("options").and_then(Value::as_object).cloned().unwrap_or_default(); have.extend(v.clone()); o.insert("options".into(), Value::Object(have)); }
            }
        })
    }
    pub fn json(&self) -> Value { Value::Object(GENERAL.iter().map(|k| (k.to_string(), self.get(k))).collect()) }
}
fn own_mut<'a>(m: &'a mut Map<String, Value>, id: &str) -> Option<&'a mut Map<String, Value>> {
    if !m.get("wallpapers").is_some_and(Value::is_object) { m.insert("wallpapers".into(), json!({})); }
    let w = m.get_mut("wallpapers")?.as_object_mut()?;
    if !w.get(id).is_some_and(Value::is_object) { w.insert(id.into(), json!({})); }
    w.get_mut(id)?.as_object_mut()
}
