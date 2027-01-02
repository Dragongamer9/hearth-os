//! Rooms, fully customizable (the owner, Dec 18, 2026: "Rooms needs to be fully customizable"; approved boards
//! docs/mockups/rooms-fully-custom, checklist docs/mockups/checklists/rooms-fully-custom.md): the same four pages as
//! Mantel's RoomsOverview.qml, RoomSettings.qml, RoomEditor.qml and RoomRules.qml (red flag 24), over the same file
//! (activities.js's model, kept in step by hosts/linux/test/test_rooms_fully_custom.py):
//!   1. a room's settings: all 44, each Every room or the room's own (its colour bar, ↺), filter, find, Reset room, and
//!      the answer to remember for "Just in Couch or In every room";
//!   2. the room editor: name, line, 28 icons, own picture or letters, any colour, where it shows, its place in the
//!      list (Super+N), Duplicate, Export (a .hearthroom file, a device, a share code; what goes in), Import, ready-made;
//!   3. switching by itself: one ordered list of rules for every room, When / And also / Then / When it stops, Never
//!      switch while, Try now, Pause for 1 hour, today's timeline;
//!   4. the overview: Every room and each room's card, reorder, its ··· menu, New room, Import, Export all, and what's
//!      different between rooms.
//! Writing: one room's key, "rules" or "switching" merged into activities.json (hearth_settings_io: atomic, .bak), only
//! when you change something. What needs the desktop running (walking in, trying a rule, a room from or to another
//! device, duplicating with its blocks) asks Mantel (hearth-mantel-ipc call activities …) and says so when it isn't open.

use super::couch::{rooms, Msg as CM, Room, State};
use crate::cats::net::kit::dropdown;
use crate::shared::Shared;
use crate::widgets::*;
use crate::App;
use hearth_ui::run;
use hearth_ui::ui::{self, t, tb, G};
use hearth_ui::Pal;
use iced::widget::{column, container, mouse_area, row, text_input, Column, Row, Space};
use iced::{mouse, Color, Element, Length, Task};
use serde_json::{json, Map, Value};

// ------------------------------------------------------------------------------------------------ the model
/// Each group of Settings keys a room can have as its own (activities.js LOOK_GROUPS; same ids, names and keys).
pub const LOOK_GROUPS: &[(&str, &str, &[&str])] = &[
    ("look", "Look", &["look", "subTheme"]),
    ("mode", "Mode", &["mode", "sunset", "sunsetLight", "sunsetDark"]),
    ("accent", "Accent", &["accent", "roomAccent"]),
    ("wallpaper", "Wallpaper", &["wallpaper"]),
    ("layout", "Layout", &["barLayout", "layout"]),
    ("glass", "Glass", &["glassMaterial", "panelGlass", "glassClear", "glassTint", "glassBlur", "reduceSeeThrough", "fireboxQuality"]),
    ("bar", "Bar", &["barEdge", "barStyle", "barSize"]),
    ("autohide", "Auto-hide bar and dock", &["dockMode"]),
    ("dock", "Dock", &["dockFloat", "dockStyle"]),
    ("dockIcons", "Dock icons", &["dockIconSize", "dockGrow"]),
    ("barClock", "Bar clock and status", &["clockAt", "clock24", "statusPill", "barScreens", "barTv"]),
    ("appMenu", "App menu", &["appMenu", "menuTiles"]),
    ("rightClick", "Right-click menu", &["menuStyle"]),
    ("frames", "Window buttons and frames", &["windowButtons", "frameTint"]),
    ("quick", "Quick settings", &["quickHidden"]),
    ("font", "Font", &["fontFamily"]),
    ("text", "Text size", &["textScale"]),
    ("sounds", "System sounds", &["soundSet"]),
    ("night", "Night light", &["nightLight", "nightTemp", "nightMode", "nightFrom", "nightTo"]),
    ("sleep", "Screen off and sleep", &["screenOffMinutes", "sleepMinutes", "screenOffBattery", "sleepBattery"]),
    ("lock", "Lock when it wakes", &["lockOnWake"]),
    ("controller", "Controller", &["pointerSpeed"]),
];

pub const SECTIONS: &[(&str, &str)] = &[
    ("look", "Look and desktop"), ("bar", "Bar and dock"), ("menus", "Menus and windows"), ("text", "Text, icons and pointer"),
    ("sound", "Sound"), ("reach", "Who can reach you"), ("display", "Display"), ("power", "Power and sleep"),
    ("keys", "Controller and keys"), ("apps", "Apps and network"),
];

/// Board 1's 44 rows (activities.js SETTINGS): (id, section, name, kind, group or field, its page).
pub const SETTINGS: &[(&str, &str, &str, &str, &str, &str)] = &[
    ("look", "look", "Look", "group", "look", "appearance"),
    ("mode", "look", "Light or dark", "group", "mode", "appearance"),
    ("accent", "look", "Accent", "group", "accent", "appearance"),
    ("wallpaper", "look", "Wallpaper", "group", "wallpaper", "appearance"),
    ("layout", "look", "Layout", "group", "layout", "desktop-layout"),
    ("glass", "look", "Glass", "group", "glass", "glass"),
    ("blocks", "look", "Desktop blocks", "blocks", "", ""),
    ("bar", "bar", "Bar", "group", "bar", "bar-dock"),
    ("autohide", "bar", "Auto-hide bar and dock", "group", "autohide", "bar-dock"),
    ("dock", "bar", "Dock", "group", "dock", "bar-dock"),
    ("dockIcons", "bar", "Dock icons", "group", "dockIcons", "bar-dock"),
    ("pins", "bar", "Bar and dock apps", "field", "pins", ""),
    ("barClock", "bar", "Bar clock and status", "group", "barClock", "bar-dock"),
    ("appMenu", "menus", "App menu", "group", "appMenu", "bar-dock"),
    ("rightClick", "menus", "Right-click menu", "group", "rightClick", "appearance"),
    ("frames", "menus", "Window buttons and frames", "group", "frames", "desktop-layout"),
    ("windows", "menus", "Windows", "field", "windows", ""),
    ("quick", "menus", "Quick settings", "group", "quick", "quick"),
    ("font", "text", "Font", "group", "font", "fonts"),
    ("text", "text", "Text size", "group", "text", "accessibility"),
    ("icons", "text", "Icon theme", "pc", "icons", ""),
    ("cursor", "text", "Pointer", "pc", "cursor", ""),
    ("sink", "sound", "Sound output", "field", "sink", ""),
    ("mic", "sound", "Microphone", "pc", "mic", ""),
    ("sounds", "sound", "System sounds", "group", "sounds", "sounds"),
    ("notify", "sound", "Notification sounds", "pc", "notify", ""),
    ("reach", "reach", "Focus", "field", "reach", ""),
    ("waited", "reach", "What waited", "pc", "waited", ""),
    ("screen", "display", "Picture goes to", "field", "screen", ""),
    ("display", "display", "Resolution", "pc", "display", ""),
    ("scale", "display", "Scale", "pc", "scale", ""),
    ("night", "display", "Night light", "group", "night", "display"),
    ("power", "power", "Fan and power", "field", "power", ""),
    ("sleep", "power", "Screen off and sleep", "group", "sleep", "power"),
    ("lock", "power", "Lock when it wakes", "group", "lock", "signin"),
    ("controller", "keys", "Controller", "pc", "controller", "controller"),
    ("shortcuts", "keys", "Shortcuts", "pc", "shortcuts", ""),
    ("kbd", "keys", "Keyboard layout", "pc", "kbd", ""),
    ("opens", "apps", "Opens when you walk in", "field", "opens", ""),
    ("startup", "apps", "Starts with Hearth here", "pc", "startup", ""),
    ("defaults", "apps", "Default apps", "pc", "defaults", ""),
    ("recent", "apps", "Recent files", "field", "recent", ""),
    ("vpn", "apps", "VPN", "pc", "vpn", ""),
    ("gameMode", "apps", "Game Mode", "pc", "gameMode", ""),
];

/// The editor's 28 icons, in board 2's order (activities.js ROOM_ICONS).
pub const ROOM_ICONS: &[&str] = &["display", "couch", "pad", "moon", "car", "tv", "home", "doc", "film", "palette", "globe", "chat", "rocket", "leaf",
    "headphones", "books", "coffee", "bed", "dumbbell", "music", "flask", "baby", "wrench", "plane", "tent", "mic", "cam", "star"];
pub const SWATCHES: &[&str] = &["#f2b01e", "#ff8a3d", "#e8344e", "#ff5fa2", "#8b5cf6", "#2f6bff", "#14b8c6", "#16b97a", "#8cc63f", "#a0785a", "#8a94a6", "#ffffff"];
pub const EXPORT_PARTS: &[(&str, &str, bool)] = &[
    ("settings", "Settings and look", true), ("wallpaper", "Wallpaper picture", true), ("blocks", "Desktop blocks", true), ("apps", "Bar and dock apps", true),
    ("rules", "Walk-in rules", true), ("shortcuts", "Shortcuts", true), ("people", "People in Who can reach you", false), ("places", "Wi-Fi names and places", false),
];
pub const READY: &[&str] = &["Work", "Study", "Stream", "Kids", "Night"];
const STARTS: &[(&str, &str, &str, &str, &str)] = &[
    ("Work", "doc", "Mouse and keyboard · quiet", "#2f6bff", "family"), ("Study", "leaf", "Focus", "#16b97a", "none"),
    ("Stream", "film", "Going live", "#8b5cf6", "none"), ("Kids", "home", "Their own apps", "#14b8c6", "family"), ("Night", "moon", "Quiet and warm", "#8b5cf6", "family"),
];
/// Switching by itself: the When kinds (activities.js G_KINDS / G_WORDS).
pub const G_KINDS: &[(&str, &str)] = &[
    ("time", "Time and days"), ("place", "A place"), ("wifi", "A Wi-Fi network"), ("screen", "A screen turns on or plugs in"),
    ("controller", "A controller connects"), ("device", "A device connects"), ("app", "An app or game opens"),
    ("power", "Plugged in or on battery"), ("dock", "Docked or lid closed"),
];
pub const THEN: &[(&str, &str)] = &[("ask", "Ask first"), ("tell", "Walk in and tell me"), ("just", "Just walk in")];
pub const PC_FIELDS: &[&str] = &["display", "scale", "mic", "notify", "cursor", "icons", "kbd", "shortcuts", "controller", "startup", "defaults", "vpn", "gameMode", "waited"];

pub fn glyph_of(icon: &str) -> G {
    match icon {
        "display" => G::Display, "couch" => G::Couch, "pad" => G::Pad, "moon" => G::Moon, "car" => G::Car, "tv" => G::Tv, "home" => G::Home,
        "doc" => G::Doc, "film" => G::Play, "palette" => G::Palette, "globe" => G::Globe, "chat" => G::Chat, "rocket" => G::Rocket, "leaf" => G::Leaf,
        "headphones" => G::Headphones, "books" => G::Books, "coffee" => G::Coffee, "bed" => G::Bed, "dumbbell" => G::Dumbbell, "music" => G::Music,
        "flask" => G::Flask, "baby" => G::Baby, "wrench" => G::Wrench, "plane" => G::Plane, "tent" => G::Tent, "mic" => G::Mic, "cam" => G::Camera,
        "star" => G::Star, _ => G::Display,
    }
}
fn row_glyph(id: &str) -> G {
    match id {
        "look" | "accent" => G::Palette, "mode" | "night" | "reach" => G::Moon, "wallpaper" => G::Picture, "layout" | "frames" => G::Columns,
        "glass" => G::Asterisk, "blocks" | "appMenu" | "icons" => G::Grid, "bar" => G::Menu, "autohide" => G::Info, "dock" | "pins" => G::Link,
        "dockIcons" => G::Search, "barClock" | "recent" => G::Clock, "rightClick" | "cursor" => G::Mouse, "windows" => G::Folder, "quick" => G::Power,
        "font" | "text" => G::Doc, "sink" | "sounds" => G::Sound, "mic" => G::Mic, "notify" | "waited" => G::Bell, "screen" => G::Tv,
        "display" | "scale" => G::Display, "power" | "sleep" => G::Power, "lock" => G::Shield, "controller" | "gameMode" => G::Pad,
        "shortcuts" => G::Keyboard, "kbd" => G::Globe, "opens" => G::Rocket, "startup" => G::Update, "defaults" => G::Store, "vpn" => G::Shield,
        _ => G::Gear,
    }
}

fn obj(v: Option<&Value>) -> Map<String, Value> {
    v.and_then(Value::as_object).cloned().unwrap_or_default()
}
fn group_keys(g: &str) -> &'static [&'static str] {
    LOOK_GROUPS.iter().find(|x| x.0 == g).map(|x| x.2).unwrap_or(&[])
}
fn group_of_key(k: &str) -> &'static str {
    LOOK_GROUPS.iter().find(|x| x.2.contains(&k)).map(|x| x.0).unwrap_or("")
}

/// Is GROUP the room's own (activities.js groupOwn): its entry, one of its keys kept under another group's entry
/// (rooms made before Dec 18), or Night light's 1.18 switch.
pub fn group_own(raw: &Map<String, Value>, group: &str) -> bool {
    let look = obj(raw.get("look"));
    if look.get(group).map(Value::is_object).unwrap_or(false) {
        return true;
    }
    let keys = group_keys(group);
    if look.values().filter_map(Value::as_object).any(|m| keys.iter().any(|k| m.contains_key(*k))) {
        return true;
    }
    group == "night" && raw.get("night").and_then(Value::as_bool) == Some(true)
}

/// The room's own values, flat (activities.js lookOver).
pub fn look_over(raw: &Map<String, Value>) -> Map<String, Value> {
    let mut o = Map::new();
    if raw.get("night").and_then(Value::as_bool) == Some(true) {
        o.insert("nightLight".into(), json!(true));
    }
    for g in obj(raw.get("look")).values().filter_map(Value::as_object) {
        for (k, v) in g {
            if !group_of_key(k).is_empty() && !v.is_null() && !v.is_object() {
                o.insert(k.clone(), v.clone());
            }
        }
    }
    o
}

/// "Just this room" for GROUP (activities.js setLookGroup): copied from NOW, or taken out with its older keys.
pub fn set_look_group(look: &Map<String, Value>, group: &str, own: bool, now: &Map<String, Value>) -> Map<String, Value> {
    let keys = group_keys(group);
    let mut o = Map::new();
    for (g, v) in look {
        if g == group {
            continue;
        }
        match v.as_object() {
            Some(m) => {
                let rest: Map<String, Value> = m.iter().filter(|(k, _)| !keys.contains(&k.as_str())).map(|(k, v)| (k.clone(), v.clone())).collect();
                if !rest.is_empty() || m.is_empty() {
                    o.insert(g.clone(), Value::Object(rest));
                }
            }
            None => {
                o.insert(g.clone(), v.clone());
            }
        }
    }
    if own && !keys.is_empty() {
        let v: Map<String, Value> = keys.iter().filter_map(|k| now.get(*k).map(|x| (k.to_string(), x.clone()))).collect();
        o.insert(group.to_string(), Value::Object(v));
    }
    o
}

fn has(raw: &Map<String, Value>, k: &str) -> bool {
    raw.get(k).map(|v| !v.is_null()).unwrap_or(false)
}

/// Is setting ID the room's own (activities.js rowOwn)?
pub fn row_own(raw: &Map<String, Value>, room: &str, id: &str) -> bool {
    let Some(s) = SETTINGS.iter().find(|s| s.0 == id) else { return false };
    let str_of = |k: &str| raw.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    match s.3 {
        "group" => group_own(raw, s.4),
        "blocks" => raw.get("ownBlocks").and_then(Value::as_bool) != Some(false) && room != "default",
        "pc" => has(raw, s.4) || (id == "controller" && group_own(raw, "controller")),
        _ => match s.4 {
            "opens" => raw.get("opens").and_then(Value::as_array).map(|l| !l.is_empty()).unwrap_or(false),
            "pins" => has(raw, "pins"),
            "reach" => has(raw, "reach") || raw.get("through").and_then(Value::as_array).map(|l| !l.is_empty()).unwrap_or(false),
            "recent" => has(raw, "recent"),
            "windows" => str_of("windows") == "every",
            f => !str_of(f).is_empty(),
        },
    }
}

pub fn own_count(raw: &Map<String, Value>, room: &str) -> usize {
    SETTINGS.iter().filter(|s| row_own(raw, room, s.0)).count()
}

/// Make setting ID the room's own (copying what every room has now, so nothing changes) or every room's again (↺).
/// DESK: desktop.json's values; LIVE: what the PC has now ({display, scale, sink, screen, …}). → the room's changes.
pub fn set_own(raw: &Map<String, Value>, id: &str, own: bool, desk: &Map<String, Value>, live: &Map<String, Value>) -> Map<String, Value> {
    let mut ch = Map::new();
    let Some(s) = SETTINGS.iter().find(|s| s.0 == id) else { return ch };
    match s.3 {
        "group" => {
            ch.insert("look".into(), Value::Object(set_look_group(&obj(raw.get("look")), s.4, own, desk)));
            if s.4 == "night" && !own && raw.get("night").and_then(Value::as_bool) == Some(true) {
                ch.insert("night".into(), json!(false));
            }
        }
        "blocks" => {
            ch.insert("ownBlocks".into(), json!(own));
        }
        "pc" => {
            let v = if own { live.get(s.4).cloned().filter(|v| !v.is_null()).unwrap_or_else(|| pc_start(s.4)) } else { Value::Null };
            ch.insert(s.4.into(), v);
        }
        _ => match s.4 {
            "pins" => {
                ch.insert("pins".into(), if own { live.get("pins").cloned().unwrap_or(json!([])) } else { Value::Null });
            }
            "reach" => {
                if own {
                    ch.insert("reach".into(), raw.get("reach").cloned().unwrap_or(json!("all")));
                } else {
                    ch.insert("reach".into(), Value::Null);
                    ch.insert("through".into(), json!([]));
                }
            }
            "recent" => {
                ch.insert("recent".into(), if own { raw.get("recent").cloned().unwrap_or(json!("own")) } else { Value::Null });
            }
            "opens" => {
                ch.insert("opens".into(), json!([]));
            }
            "windows" => {
                ch.insert("windows".into(), json!(if own { "every" } else { "" }));
            }
            f => {
                ch.insert(f.into(), if own { live.get(f).cloned().unwrap_or(json!("")) } else { json!("") });
            }
        },
    }
    ch
}

pub fn pc_start(field: &str) -> Value {
    match field {
        "scale" => json!(100),
        "notify" => json!({"sound": "on", "gamesQuiet": false}),
        "cursor" => json!({"theme": "", "size": 24}),
        "kbd" => json!({"layouts": [{"layout": "us", "variant": ""}]}),
        "shortcuts" | "startup" => json!([]),
        "controller" => json!({"mode": "mouse"}),
        "defaults" => json!({}),
        "vpn" => json!({"on": false, "name": ""}),
        "gameMode" => json!("ask"),
        "waited" => json!("leave"),
        _ => Value::Null,
    }
}

/// Reset room (activities.js resetRoom): every setting back to every room's; name, icon, colour, line, rules stay.
pub fn reset_room(room: &str) -> Map<String, Value> {
    let mut ch = Map::new();
    for (k, v) in [("look", json!({})), ("night", json!(false)), ("ownBlocks", json!(room == "default")), ("pins", Value::Null), ("windows", json!("")),
                   ("sink", json!("")), ("reach", Value::Null), ("through", json!([])), ("screen", json!("")), ("power", json!("")), ("opens", json!([])),
                   ("recent", Value::Null)] {
        ch.insert(k.into(), v);
    }
    for f in PC_FIELDS {
        ch.insert(f.to_string(), Value::Null);
    }
    ch
}

fn cap(s: &str) -> String {
    if s == "hearth" { return "Hearth".into(); }      // (a saved word: what it's called now is put in with the other names)
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}
fn vs(v: &Map<String, Value>, k: &str) -> String {
    v.get(k).map(|x| match x { Value::String(s) => s.clone(), Value::Null => String::new(), o => o.to_string() }).unwrap_or_default()
}
fn clock12(tm: &str) -> String {
    let h: u32 = tm.get(..2).and_then(|x| x.parse().ok()).unwrap_or(0);
    let m = tm.get(3..).unwrap_or("00");
    format!("{}{} {}", if h % 12 == 0 { 12 } else { h % 12 }, if m == "00" { String::new() } else { format!(":{m}") }, if h < 12 { "AM" } else { "PM" })
}
fn minw(v: Option<&Value>) -> String {
    match v.and_then(Value::as_f64) { Some(m) if m > 0.0 => if m >= 60.0 { format!("{} h", m / 60.0) } else { format!("{m} min") }, _ => "never".into() }
}

/// The words under a row (activities.js rowWords, the same words). SET: Settings values (every room's, the room's own on
/// top); NAMES: app ids and screens and sinks to their names.
pub fn row_words(raw: &Map<String, Value>, room: &str, name: &str, id: &str, set: &Map<String, Value>, names: &Map<String, Value>) -> String {
    let own = row_own(raw, room, id);
    let nm = |x: &str| names.get(x).and_then(Value::as_str).map(str::to_string).unwrap_or_else(|| x.trim_end_matches(".desktop").to_string());
    let list = |l: Vec<String>, none: &str| if l.is_empty() { cap(none) } else if l.len() <= 2 { l.join(", ") } else { format!("{} +{}", l[..2].join(", "), l.len() - 2) };
    let arr = |k: &str| raw.get(k).and_then(Value::as_array).map(|l| l.iter().filter_map(|x| x.as_str().map(|s| nm(s))).collect::<Vec<_>>()).unwrap_or_default();
    let pc = |k: &str| raw.get(k).cloned().unwrap_or(Value::Null);
    let b = |k: &str| set.get(k).and_then(Value::as_bool).unwrap_or(false);
    match id {
        "look" => format!("{}{}", cap(&vs(set, "look")).if_empty("Hearth"), if vs(set, "subTheme").is_empty() { String::new() } else { format!(" · {}", cap(&vs(set, "subTheme"))) }),
        "mode" => if b("sunset") { "Light by day, dark at night".into() } else { cap(&vs(set, "mode")).if_empty("Dark") },
        "accent" => { let c = vs(raw, "color"); if !c.is_empty() && vs(set, "roomAccent") != "own" { format!("{name}'s {}", color_name(&c)) } else if !vs(set, "accent").is_empty() { color_name(&vs(set, "accent")) } else { "The look's own".into() } }
        "wallpaper" => wall_words(&vs(set, "wallpaper")),
        "layout" => if vs(set, "barLayout") == "liquid" { "Liquid Glass".into() } else { cap(&vs(set, "barLayout")).if_empty("Classic") },
        "glass" => format!("{}{}", if vs(set, "glassMaterial") == "on" { "On" } else { "Off" }, set.get("glassBlur").and_then(Value::as_f64).map(|x| format!(" · blur {x}")).unwrap_or_default()),
        "blocks" => if own { "Its own".into() } else { "Desk's".into() },
        "bar" => format!("{} · {}{}", cap(&vs(set, "barEdge")).if_empty("Bottom"), cap(&vs(set, "barStyle")).if_empty("Medium"), set.get("barSize").and_then(Value::as_f64).map(|x| format!(", {x} px")).unwrap_or_default()),
        "autohide" => if ["autohide", "hide"].contains(&vs(set, "dockMode").as_str()) { "Hides for windows".into() } else { "Always shown".into() },
        "dock" => if b("dockFloat") { "Floating".into() } else { "Along the edge".into() },
        "dockIcons" => format!("{} px{}", set.get("dockIconSize").and_then(Value::as_f64).unwrap_or(48.0), if b("dockGrow") { " · grow under the pointer" } else { "" }),
        "pins" => if own { list(arr("pins"), "nothing pinned") } else { "The taskbar's".into() },
        "barClock" => format!("{}{}", if b("clock24") { "24-hour" } else { "One line" }, if b("statusPill") { " · status pill" } else { "" }),
        "appMenu" => cap(&vs(set, "appMenu")).if_empty("Centred"),
        "rightClick" => cap(&vs(set, "menuStyle")).if_empty("Hearth"),
        "frames" => if vs(set, "windowButtons").starts_with("close,") { "Left".into() } else { "Right".into() },
        "windows" => if vs(raw, "windows") == "every" { "Every room's".into() } else { "Only this room's".into() },
        "quick" => if own { "Its own tiles".into() } else { "Every room's tiles".into() },
        "font" => vs(set, "fontFamily").if_empty("The look's"),
        "text" => format!("{} %", (set.get("textScale").and_then(Value::as_f64).unwrap_or(1.0) * 100.0).round()),
        "icons" => pc("icons").as_str().map(str::to_string).filter(|s| !s.is_empty()).unwrap_or_else(|| "Hearth's".into()),
        "cursor" => match pc("cursor").as_object() { Some(c) => format!("{} · {}", c.get("theme").and_then(Value::as_str).filter(|s| !s.is_empty()).unwrap_or("The PC's"), match c.get("size").and_then(Value::as_u64).unwrap_or(24) { s if s >= 40 => "Large", s if s >= 30 => "Medium", _ => "Small" }), None => "The PC's".into() },
        "sink" => if own { nm(&vs(raw, "sink")) } else { "As it is".into() },
        "mic" => pc("mic").as_str().map(|s| nm(s)).unwrap_or_else(|| "As it is".into()),
        "sounds" => cap(&vs(set, "soundSet")).if_empty("Hearth"),
        "notify" => match pc("notify").as_object() { Some(n) => format!("{}{}", match n.get("sound").and_then(Value::as_str).unwrap_or("on") { "soft" => "Soft", "off" => "Off", _ => "On" }, if n.get("gamesQuiet").and_then(Value::as_bool) == Some(true) { " · games quiet" } else { "" }), None => "On".into() },
        "reach" => match vs(raw, "reach").as_str() { "family" => "Family only".into(), "none" => "Nobody".into(), _ => "Everyone".into() },
        "waited" => if pc("waited").as_str() == Some("centre") { "In the notification centre".into() } else { "Shown when you leave".into() },
        "screen" => if own { nm(&vs(raw, "screen")) } else { "Every screen".into() },
        "display" => match pc("display").as_object() { Some(d) => format!("{} × {} · {} Hz", d.get("w").and_then(Value::as_u64).unwrap_or(0), d.get("h").and_then(Value::as_u64).unwrap_or(0), d.get("r").and_then(Value::as_f64).unwrap_or(60.0).round()), None => "As the screen is".into() },
        "scale" => format!("{} %", pc("scale").as_f64().unwrap_or(100.0)),
        "night" => if !b("nightLight") { "Off".into() } else { format!("From {} · warm {} K", clock12(&vs(set, "nightFrom").if_empty("19:30")), set.get("nightTemp").and_then(Value::as_f64).unwrap_or(3700.0)) },
        "power" => match vs(raw, "power").as_str() { "power-saver" => "Quiet".into(), "performance" => "Performance".into(), _ => "Balanced".into() },
        "sleep" => format!("{} · {}", minw(set.get("screenOffMinutes")), minw(set.get("sleepMinutes"))),
        "lock" => if b("lockOnWake") { "On".into() } else { "Off".into() },
        "controller" => match pc("controller").get("mode").and_then(Value::as_str).unwrap_or("mouse") { "steam" => "Steam layout".into(), "off" => "Off".into(), _ => "Drives the mouse".into() },
        "shortcuts" => match pc("shortcuts").as_array() { Some(l) if !l.is_empty() => format!("{} opens {}{}", keys_words(l[0].get("keys").and_then(Value::as_str).unwrap_or("")), nm(l[0].get("app").and_then(Value::as_str).unwrap_or("")), if l.len() > 1 { format!(" · +{}", l.len() - 1) } else { String::new() }), _ => "Every room's".into() },
        "kbd" => pc("kbd").get("layouts").and_then(Value::as_array).map(|l| l.iter().filter_map(|x| x.get("layout").and_then(Value::as_str)).map(str::to_uppercase).collect::<Vec<_>>().join(", ")).filter(|s| !s.is_empty()).unwrap_or_else(|| "The PC's".into()),
        "opens" => if own { list(arr("opens"), "nothing") } else { "Nothing".into() },
        "startup" => if has(raw, "startup") { list(arr("startup"), "nothing") } else { "Every room's".into() },
        "defaults" => match pc("defaults").as_object() { Some(d) if !d.is_empty() => { let (k, v) = d.iter().next().unwrap(); format!("{}: {}{}", cap(k), nm(v.as_str().unwrap_or("")), if d.len() > 1 { format!(" · +{}", d.len() - 1) } else { String::new() }) } _ => "The PC's".into() },
        "recent" => match vs(raw, "recent").as_str() { "all" => "Shared with every activity".into(), "off" => "Don't remember".into(), _ => "Its own list".into() },
        "vpn" => match pc("vpn").as_object() { Some(v) if v.get("on").and_then(Value::as_bool) == Some(true) => v.get("name").and_then(Value::as_str).unwrap_or("On").to_string(), Some(_) => format!("Off in {name}"), None => "As it is".into() },
        "gameMode" => match pc("gameMode").as_str() { Some("ask") => "Asks to open when you walk in".into(), Some("open") => "Opens when you walk in".into(), _ => "Stays closed".into() },
        _ => String::new(),
    }
}

trait IfEmpty {
    fn if_empty(self, d: &str) -> String;
}
impl IfEmpty for String {
    fn if_empty(self, d: &str) -> String {
        if self.is_empty() { d.to_string() } else { self }
    }
}
fn wall_words(w: &str) -> String {
    if w.is_empty() { return "The look's own".into(); }
    if let Some(a) = w.strip_prefix("anim:") { return format!("{}, moving", cap(a)); }
    if let Some(a) = w.strip_prefix("builtin:") { return cap(&a.replace(['-', '_'], " ")); }
    w.rsplit('/').next().unwrap_or(w).split('.').next().unwrap_or(w).to_string()
}
pub fn color_name(c: &str) -> String {
    let i = SWATCHES.iter().position(|s| s.eq_ignore_ascii_case(c));
    i.map(|i| ["yellow", "orange", "red", "pink", "purple", "blue", "teal", "green", "lime", "brown", "grey", "white"][i].to_string()).unwrap_or_else(|| c.to_uppercase())
}
/// labwc's "W-g" → "Super+G" (activities.js keysWords)
pub fn keys_words(k: &str) -> String {
    let mut p: Vec<&str> = k.split('-').collect();
    let key = p.pop().unwrap_or("");
    let mut out: Vec<String> = p.iter().map(|m| match *m { "W" => "Super", "C" => "Ctrl", "A" => "Alt", "S" => "Shift", o => o }.to_string()).collect();
    out.push(if key.len() == 1 { key.to_uppercase() } else { key.to_string() });
    out.join("+")
}
/// "Super+G" → "W-g" (activities.js keysFrom); "" when it isn't keys.
pub fn keys_from(w: &str) -> String {
    let parts: Vec<&str> = w.split('+').map(str::trim).filter(|x| !x.is_empty()).collect();
    if parts.len() < 2 { return String::new(); }
    let mut mods: Vec<&str> = Vec::new();
    for x in &parts[..parts.len() - 1] {
        let m = match x.to_lowercase().as_str() { "super" | "win" => "W", "ctrl" | "control" => "C", "alt" => "A", "shift" => "S", _ => return String::new() };
        if mods.contains(&m) { return String::new(); }
        mods.push(m);
    }
    let key = parts[parts.len() - 1];
    if !key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') { return String::new(); }
    format!("{}-{}", mods.join("-"), if key.len() == 1 { key.to_lowercase() } else { key.to_string() })
}
pub fn hex_color(t: &str) -> String {
    let s = t.trim().trim_start_matches('#').to_lowercase();
    let s = if s.len() == 3 { s.chars().flat_map(|c| [c, c]).collect() } else { s };
    if s.len() == 6 && s.chars().all(|c| c.is_ascii_hexdigit()) { format!("#{s}") } else { String::new() }
}
pub fn letters_for(name: &str) -> String {
    let w: Vec<&str> = name.split_whitespace().collect();
    let l: String = if w.len() > 1 { w.iter().take(2).filter_map(|x| x.chars().next()).collect() } else { w.first().map(|x| x.chars().take(2).collect()).unwrap_or_else(|| "R".into()) };
    l.to_uppercase()
}
pub fn file_name(name: &str) -> String {
    let mut s = String::new();
    for c in name.to_lowercase().chars() {
        if c.is_ascii_alphanumeric() { s.push(c) } else if !s.ends_with('-') { s.push('-') }
    }
    let s = s.trim_matches('-').to_string();
    format!("{}.hearthroom", if s.is_empty() { "room".into() } else { s })
}

// ---- the share code: "HR1:" and the .hearthroom as base64 (activities.js shareCode)
const B64: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
pub fn share_code(v: &Value) -> String {
    let b = v.to_string().into_bytes();
    let mut o = String::from("HR1:");
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        o.push(B64[(n >> 18 & 63) as usize] as char);
        o.push(B64[(n >> 12 & 63) as usize] as char);
        o.push(if c.len() > 1 { B64[(n >> 6 & 63) as usize] as char } else { '=' });
        o.push(if c.len() > 2 { B64[(n & 63) as usize] as char } else { '=' });
    }
    o
}
pub fn read_share_code(code: &str) -> Option<Value> {
    let s: Vec<u8> = code.trim().strip_prefix("HR1:")?.bytes().filter(|c| B64.contains(c)).collect();
    let mut out = Vec::new();
    for c in s.chunks(4) {
        let idx = |i: usize| c.get(i).and_then(|x| B64.iter().position(|b| b == x)).unwrap_or(0) as u32;
        let n = idx(0) << 18 | idx(1) << 12 | idx(2) << 6 | idx(3);
        out.push((n >> 16 & 255) as u8);
        if c.len() > 2 { out.push((n >> 8 & 255) as u8); }
        if c.len() > 3 { out.push((n & 255) as u8); }
    }
    serde_json::from_slice(&out).ok()
}

// ---- the one rule list (activities.js gRule / globalRules / ruleJson / condWords)
pub fn g_rule(v: &Value, i: usize) -> Option<Map<String, Value>> {
    let o = v.as_object()?;
    let when = o.get("when").and_then(Value::as_str)?;
    if !G_KINDS.iter().any(|k| k.0 == when) { return None; }
    let mut r = o.clone();
    if r.get("id").and_then(Value::as_str).map(|s| s.is_empty()).unwrap_or(true) { r.insert("id".into(), json!(format!("r{i}"))); }
    let then = o.get("then").and_then(Value::as_str).filter(|t| THEN.iter().any(|x| x.0 == *t)).unwrap_or("ask");
    r.insert("then".into(), json!(then));
    r.insert("on".into(), json!(o.get("on").and_then(Value::as_bool) == Some(true)));
    if !r.get("out").map(Value::is_boolean).unwrap_or(false) {
        let until = o.get("until").and_then(Value::as_str).unwrap_or("");
        r.insert("out".into(), json!(["app", "wifi", "screen", "power", "dock", "device", "controller"].contains(&when) || (when == "time" && !until.is_empty())));
    }
    if !r.get("also").map(Value::is_array).unwrap_or(false) { r.insert("also".into(), json!([])); }
    Some(r)
}
/// The list, or (before it was ever saved) each room's older rules in the rooms' order.
pub fn global_rules(f: &Map<String, Value>, all: &[Room]) -> Vec<Map<String, Value>> {
    if let Some(l) = f.get("rules").and_then(Value::as_array) {
        return l.iter().enumerate().filter_map(|(i, v)| g_rule(v, i)).filter(|r| all.iter().any(|x| Some(x.id.as_str()) == r.get("room").and_then(Value::as_str))).collect();
    }
    let mut out = Vec::new();
    for room in all {
        for x in &room.rules {
            let when = match x.when.as_str() { "tv" => "screen", "game" => "app", w => w };
            let v = json!({"id": format!("{}-{}", room.id, x.when), "room": room.id, "on": x.on, "when": when, "days": x.days, "from": x.from, "until": x.until,
                           "ssid": x.ssid, "screen": if x.when == "tv" { room.screen.clone() } else { String::new() }, "plugged": true,
                           "then": if room.ask == "tell" { "tell" } else { "ask" }});
            if let Some(g) = g_rule(&v, out.len()) { out.push(g); }
        }
    }
    out
}
pub fn cond_words(c: &Map<String, Value>) -> String {
    let s = |k: &str| c.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    match s("when").as_str() {
        "time" => {
            let days: Vec<i64> = c.get("days").and_then(Value::as_array).map(|l| l.iter().filter_map(Value::as_i64).collect()).unwrap_or_default();
            let lead = if days == [1, 2, 3, 4, 5] { "Weekdays " } else if days == [0, 6] { "Weekends " } else { "" };
            let from = s("from");
            if from.is_empty() { return "Time and days".into(); }
            if s("until").is_empty() { format!("{lead}{}{}", if lead.is_empty() { "After " } else { "after " }, clock12(&from)) } else { format!("{lead}{} – {}", clock12(&from), clock12(&s("until"))) }
        }
        "place" => format!("At {}", cap(&s("place")).if_empty("a place")),
        "wifi" => format!("{}{}”", if c.get("off").and_then(Value::as_bool) == Some(true) { "Off the Wi-Fi “" } else { "On the Wi-Fi “" }, s("ssid").if_empty("…")),
        "screen" => format!("{}{}", s("screen").if_empty("A screen"), if s("how") == "plugged" { " is plugged in" } else { " turns on" }),
        "controller" => format!("{} connects", s("which").if_empty("A controller")),
        "device" => format!("{} connects", s("device").if_empty("A device")),
        "app" => if s("app").is_empty() { "You start a game in Game Mode".into() } else { format!("{} opens", s("app").trim_end_matches(".desktop")) },
        "power" => if c.get("plugged").and_then(Value::as_bool) == Some(false) { "On battery".into() } else { "Plugged in".into() },
        "dock" => if s("how") == "lid" { "The lid is closed".into() } else { "Docked".into() },
        _ => String::new(),
    }
}
pub fn then_line(r: &Map<String, Value>) -> String {
    let a = match r.get("then").and_then(Value::as_str).unwrap_or("ask") { "tell" => "walks in and tells you", "just" => "just walks in", _ => "asks first" };
    let out = r.get("out").and_then(Value::as_bool) == Some(true);
    format!("{a}{}", if out { if r.get("when").and_then(Value::as_str) == Some("screen") { " · back out when it's off" } else { " · back out after" } } else { "" })
}
pub fn move_rule(l: &[Map<String, Value>], i: usize, j: usize) -> Vec<Map<String, Value>> {
    let mut v = l.to_vec();
    if i < v.len() {
        let x = v.remove(i);
        v.insert(j.min(v.len()), x);
    }
    v
}
/// Today's timeline from the time rules (activities.js timeline): [(room, from minute, until minute)].
pub fn timeline(rules: &[Map<String, Value>], base: &str, day: i64, on: bool) -> Vec<(String, u32, u32)> {
    let mins = |t: &str| -> i64 { if t.len() == 5 { t[..2].parse::<i64>().unwrap_or(-1) * 60 + t[3..].parse::<i64>().unwrap_or(0) } else { -1 } };
    let mut segs: Vec<(String, u32, u32)> = Vec::new();
    let mut m = 0i64;
    while m < 1440 {
        let mut who = base.to_string();
        if on {
            for r in rules {
                if r.get("on").and_then(Value::as_bool) != Some(true) || r.get("when").and_then(Value::as_str) != Some("time") { continue; }
                let days: Vec<i64> = r.get("days").and_then(Value::as_array).map(|l| l.iter().filter_map(Value::as_i64).collect()).unwrap_or_default();
                if !days.is_empty() && !days.contains(&day) { continue; }
                let f = mins(r.get("from").and_then(Value::as_str).unwrap_or(""));
                let u = mins(r.get("until").and_then(Value::as_str).unwrap_or(""));
                if f < 0 { continue; }
                let inn = if u < 0 { m >= f } else if f <= u { m >= f && m < u } else { m >= f || m < u };
                if inn { who = r.get("room").and_then(Value::as_str).unwrap_or(base).to_string(); break; }
            }
        }
        if segs.last().map(|l| l.0 == who).unwrap_or(false) {
            if let Some(l) = segs.last_mut() { l.2 = (m + 15) as u32; }
        } else {
            segs.push((who, m as u32, (m + 15) as u32));
        }
        m += 15;
    }
    segs
}

// ------------------------------------------------------------------------------------------------ state and messages
#[derive(Default)]
pub struct Cu {
    /// "" overview, "room", "editor", "rules", "details" (the room's older page in couch.rs)
    pub view: &'static str,
    pub every: bool,
    pub filter: &'static str,
    pub find: String,
    pub open_row: &'static str,
    pub sure_reset: bool,
    pub dup: &'static str,
    pub ticks: Vec<(&'static str, bool)>,
    pub hex: String,
    pub code: String,
    pub importing: bool,
    pub sending: bool,
    pub sel_rule: usize,
    pub adding: bool,
    pub ready: bool,
    pub also_open: bool,
    pub tried: String,
    pub menu: String,
    pub show_all: bool,
    pub new_open: bool,
    pub sure_remove: String,
    pub note: String,
    pub peers: Vec<(String, String)>,
    pub naming: Option<String>,
    pub lining: Option<String>,
    pub keys: String,
    pub key_app: String,
    pub dd: &'static str,
    pub live: Map<String, Value>,
    pub themes: (Vec<String>, Vec<String>),
    pub kinds: Vec<Value>,
    pub vpns: Vec<String>,
    pub sources: Vec<(String, String)>,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Show(&'static str),
    Open(String),
    Own(&'static str, bool),
    Reset,
    Filter(&'static str),
    Find(String),
    Row(&'static str),
    Set(&'static str, Value),
    Go(&'static str),
    WalkIn(String),
    Dd(&'static str),
    Name(String),
    NameDone,
    Line(String),
    LineDone,
    Hex(String),
    HexDone,
    ColorOn(&'static str),
    Move(String, i64),
    DupMode(&'static str),
    Duplicate,
    Tick(&'static str),
    SaveFile,
    CopyCode,
    Send(String),
    Importing,
    ImportFile,
    /// Your own picture…: the file chooser, then the room's "pic"
    Pic,
    Code(String),
    CodeDone,
    From(&'static str),
    Remove(String),
    Keys(String),
    KeyApp(String),
    AddKey,
    DropKey(usize),
    Sel(usize),
    RuleOn(usize),
    RuleMove(usize, i64),
    RuleSet(&'static str, Value),
    AddRule(&'static str),
    Ready(&'static str),
    AddAlso(&'static str),
    DropAlso(usize),
    Never(&'static str),
    Switching(bool),
    Pause(bool),
    Try,
    Menu(String),
    /// the ··· menu: a room's editor ("editor") or its duplicate ("dup")
    Sel2(String, &'static str),
    ShowAll,
    NewOpen,
    ExportAll,
    Done(run::Output),
    Said(&'static str, run::Output),
    Probed(run::Output),
}

fn cm(m: Msg) -> CM {
    CM::Cu(m)
}

fn path() -> std::path::PathBuf {
    hearth_ui::theme::activities_json()
}

fn file(st: &State) -> Map<String, Value> {
    st.file.clone().unwrap_or_default()
}

fn raw_of(st: &State, id: &str) -> Map<String, Value> {
    st.file.as_ref().and_then(|f| f.get(&format!("act:{id}"))).and_then(Value::as_object).cloned().unwrap_or_default()
}

/// One top-level key (a room's, "rules", "switching") merged into activities.json; only when it changed.
fn write_key(sh: &mut Shared, st: &mut State, key: String, v: Value) -> Task<CM> {
    let f = st.file.get_or_insert_with(Map::new);
    if f.get(&key) == Some(&v) {
        return Task::none();
    }
    f.insert(key.clone(), v.clone());
    let mut ch = Map::new();
    ch.insert(key, v);
    Task::perform(run::spawn(sh.json_cmd(&path(), Value::Object(ch))), |o| cm(Msg::Done(o)))
}
fn put(sh: &mut Shared, st: &mut State, id: &str, changes: Map<String, Value>) -> Task<CM> {
    let mut e = raw_of(st, id);
    for (k, v) in changes {
        if v.is_null() { e.remove(&k); } else { e.insert(k, v); }
    }
    write_key(sh, st, format!("act:{id}"), Value::Object(e))
}
fn rules_now(st: &State) -> Vec<Map<String, Value>> {
    let f = file(st);
    global_rules(&f, &rooms(&f))
}
fn set_rules(sh: &mut Shared, st: &mut State, l: Vec<Map<String, Value>>) -> Task<CM> {
    write_key(sh, st, "rules".into(), Value::Array(l.into_iter().map(Value::Object).collect()))
}
fn switching(st: &State) -> Map<String, Value> {
    obj(st.file.as_ref().and_then(|f| f.get("switching")))
}
fn set_switching(sh: &mut Shared, st: &mut State, k: &str, v: Value) -> Task<CM> {
    let mut s = switching(st);
    s.insert(k.into(), v);
    write_key(sh, st, "switching".into(), Value::Object(s))
}
fn ipc(args: &[&str]) -> Vec<String> {
    let mut v = vec!["hearth-mantel-ipc".to_string(), "call".into(), "activities".into()];
    v.extend(args.iter().map(|s| s.to_string()));
    v
}
fn picked_id(st: &State) -> String {
    let f = file(st);
    let all = rooms(&f);
    all.iter().find(|r| r.id == st.sel).or_else(|| all.first()).map(|r| r.id.clone()).unwrap_or_else(|| "default".into())
}

/// What every room has (desktop.json's values).
fn desk_vals(sh: &Shared) -> Map<String, Value> {
    sh.desktop.clone()
}

/// The PC read live when the pages open (themes, default apps, VPNs, microphones; screens come from couch.rs's probe).
pub fn probe() -> Task<CM> {
    let sh = run::shell_dir();
    let s = sh.display().to_string();
    let cmd = format!("python3 '{s}/hearth-lookset' status 2>/dev/null; echo '#@'; python3 '{s}/hearth-system' defaults 2>/dev/null; echo '#@'; nmcli -t -f NAME,TYPE connection show 2>/dev/null | awk -F: '$2==\"vpn\"||$2==\"wireguard\"{{print $1}}'; echo '#@'; pactl -f json list sources 2>/dev/null; echo '#@'; python3 '{s}/hearth-link-settings' status 2>/dev/null");
    Task::perform(run::spawn(vec!["sh".into(), "-c".into(), cmd]), |o| cm(Msg::Probed(o)))
}

fn live_pc(st: &State, raw: &Map<String, Value>) -> Map<String, Value> {
    let mut o = st.cu.live.clone();
    let scr = raw.get("screen").and_then(Value::as_str).unwrap_or("");
    if let Some(s) = st.screens.iter().find(|x| x.name == scr).or_else(|| st.screens.first()) {
        if s.w > 0 { o.insert("display".into(), json!({"w": s.w, "h": s.h, "r": (s.r * 100.0).round() / 100.0})); }
        o.insert("scale".into(), json!((s.scale * 100.0).round() as i64));
        o.insert("screen".into(), json!(s.name));
    }
    if let Some(s) = st.sinks.first() { o.insert("sink".into(), json!(s.0)); }
    o.insert("power".into(), json!("balanced"));
    o
}

pub fn update(sh: &mut Shared, st: &mut State, m: Msg) -> Task<CM> {
    let id = picked_id(st);
    match m {
        Msg::Show(v) => { st.cu.view = v; st.cu.dd = ""; st.cu.menu.clear(); }
        Msg::Open(r) => {
            st.cu.every = r.is_empty();
            if !r.is_empty() { st.sel = r; }
            st.cu.view = "room";
            st.cu.open_row = "";
            st.cu.menu.clear();
        }
        Msg::Own(row, own) => {
            if st.cu.every { return Task::none(); }
            let raw = raw_of(st, &id);
            let live = live_pc(st, &raw);
            let ch = set_own(&raw, row, own, &desk_vals(sh), &live);
            if own { st.cu.open_row = row; }
            return put(sh, st, &id, ch);
        }
        Msg::Reset => {
            if !st.cu.sure_reset { st.cu.sure_reset = true; return Task::none(); }
            st.cu.sure_reset = false;
            return put(sh, st, &id.clone(), reset_room(&id));
        }
        Msg::Filter(f) => st.cu.filter = f,
        Msg::Find(s) => st.cu.find = s,
        Msg::Row(r) => { st.cu.open_row = if st.cu.open_row == r { "" } else { r }; st.cu.dd = ""; }
        Msg::Set(k, v) => {
            st.cu.dd = "";
            let mut ch = Map::new();
            ch.insert(k.into(), v);
            return put(sh, st, &id, ch);
        }
        Msg::Go(page) => sh.go(page),
        Msg::WalkIn(r) => return Task::perform(run::spawn(ipc(&["switchTo", &r])), |o| cm(Msg::Said("walk", o))),
        Msg::Dd(d) => st.cu.dd = if st.cu.dd == d { "" } else { d },
        Msg::Name(s) => st.cu.naming = Some(s),
        Msg::NameDone => {
            if let Some(n) = st.cu.naming.take().filter(|n| !n.trim().is_empty()) {
                let mut ch = Map::new();
                ch.insert("name".into(), json!(n.trim()));
                return put(sh, st, &id, ch);
            }
        }
        Msg::Line(s) => st.cu.lining = Some(s),
        Msg::LineDone => {
            if let Some(n) = st.cu.lining.take() {
                let mut ch = Map::new();
                ch.insert("line".into(), json!(n.trim()));
                return put(sh, st, &id, ch);
            }
        }
        Msg::Hex(s) => st.cu.hex = s,
        Msg::HexDone => {
            let c = hex_color(&st.cu.hex);
            if c.is_empty() { st.cu.note = "A colour is six hex digits, like #F2B01E".into(); return Task::none(); }
            let mut ch = Map::new();
            ch.insert("color".into(), json!(c));
            return put(sh, st, &id, ch);
        }
        Msg::ColorOn(k) => {
            let raw = raw_of(st, &id);
            let mut o = obj(raw.get("colorOn"));
            let cur = o.get(k).and_then(Value::as_bool).unwrap_or(k != "frames");
            o.insert(k.into(), json!(!cur));
            let mut ch = Map::new();
            ch.insert("colorOn".into(), Value::Object(o));
            return put(sh, st, &id, ch);
        }
        Msg::Move(r, d) => {
            // a new order: Desk first, the room one place earlier (-1) or later (+1); only rooms whose place changed are written
            let f = file(st);
            let mut ids: Vec<String> = rooms(&f).into_iter().map(|x| x.id).filter(|x| x != "default").collect();
            if let Some(i) = ids.iter().position(|x| *x == r) {
                let j = (i as i64 + d).clamp(0, ids.len() as i64 - 1) as usize;
                let x = ids.remove(i);
                ids.insert(j, x);
            }
            let mut tasks = Vec::new();
            for (n, rid) in ids.iter().enumerate() {
                let raw = raw_of(st, rid);
                if raw.get("order").and_then(Value::as_f64) != Some((n + 1) as f64) {
                    let mut ch = Map::new();
                    ch.insert("order".into(), json!(n + 1));
                    tasks.push(put(sh, st, rid, ch));
                }
            }
            return Task::batch(tasks);
        }
        Msg::DupMode(d) => st.cu.dup = d,
        Msg::Duplicate => {
            let mode = if st.cu.dup.is_empty() { "all" } else { st.cu.dup };
            return Task::perform(run::spawn(ipc(&["duplicate", &id, mode])), |o| cm(Msg::Said("dup", o)));
        }
        Msg::Tick(k) => {
            let cur = tick(&st.cu, k);
            st.cu.ticks.retain(|x| x.0 != k);
            st.cu.ticks.push((k, !cur));
        }
        Msg::SaveFile => {
            let name = rooms(&file(st)).into_iter().find(|r| r.id == id).map(|r| r.name).unwrap_or_default();
            let dest = hearth_ui::paths::home().join("Documents/Hearth rooms").join(file_name(&name));
            let ticks = ticks_json(&st.cu).to_string();
            let cmd = format!("mkdir -p \"$(dirname \"$1\")\" && out=$(hearth-mantel-ipc call activities exportRoomWith \"$2\" \"$3\") && [ -n \"$out\" ] && printf '%s' \"$out\" > \"$1.tmp\" && mv \"$1.tmp\" \"$1\" && echo \"$1\"");
            return Task::perform(run::spawn(vec!["sh".into(), "-c".into(), cmd, "sh".into(), dest.display().to_string(), id, ticks]), |o| cm(Msg::Said("save", o)));
        }
        Msg::CopyCode => {
            let ticks = ticks_json(&st.cu).to_string();
            return Task::perform(run::spawn(ipc(&["exportRoomWith", &id, &ticks])), |o| cm(Msg::Said("code", o)));
        }
        Msg::Send(peer) => {
            st.cu.sending = true;
            let ticks = ticks_json(&st.cu).to_string();
            let cmd = "out=$(hearth-mantel-ipc call activities exportRoomWith \"$1\" \"$2\") && [ -n \"$out\" ] && hearth-link on \"$3\" --what \"Add a room\" -- hearth-mantel-ipc call activities importRoom \"$out\"".to_string();
            return Task::perform(run::spawn(vec!["sh".into(), "-c".into(), cmd, "sh".into(), id, ticks, peer]), |o| cm(Msg::Said("send", o)));
        }
        Msg::Importing => st.cu.importing = !st.cu.importing,
        Msg::Pic => {
            let cmd = "if command -v kdialog >/dev/null; then kdialog --title 'A picture for the room' --getopenfilename \"$HOME/Pictures\" 'image/jpeg image/png image/webp'; elif command -v zenity >/dev/null; then zenity --file-selection --title='A picture for the room' --filename=\"$HOME/Pictures/\"; else exit 3; fi".to_string();
            return Task::perform(run::spawn(vec!["sh".into(), "-c".into(), cmd]), |o| cm(Msg::Said("pic", o)));
        }
        Msg::ImportFile => {
            let cmd = "if command -v kdialog >/dev/null; then f=$(kdialog --title 'Import a room' --getopenfilename \"$HOME/Documents\" '*.hearthroom'); elif command -v zenity >/dev/null; then f=$(zenity --file-selection --title='Import a room' --filename=\"$HOME/Documents/\"); else exit 3; fi; [ -n \"$f\" ] || exit 4; hearth-mantel-ipc call activities importRoom \"$(cat \"$f\")\"".to_string();
            return Task::perform(run::spawn(vec!["sh".into(), "-c".into(), cmd]), |o| cm(Msg::Said("import", o)));
        }
        Msg::Code(s) => st.cu.code = s,
        Msg::CodeDone => match read_share_code(&st.cu.code) {
            Some(v) => return Task::perform(run::spawn(ipc(&["importRoom", &v.to_string()])), |o| cm(Msg::Said("import", o))),
            None => st.cu.note = "That share code didn't read: copy it again, all of it".into(),
        },
        Msg::From(name) => {
            if let Some(s) = STARTS.iter().find(|s| s.0 == name) {
                let f = file(st);
                let all = rooms(&f);
                let mut n = s.0.to_string();
                let mut k = 2;
                while all.iter().any(|r| r.name.eq_ignore_ascii_case(&n)) { n = format!("{} {k}", s.0); k += 1; }
                let nid = format!("a{:x}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0));
                let mut ch = Map::new();
                for (k2, v) in [("name", json!(n)), ("icon", json!(s.1)), ("line", json!(s.2)), ("color", json!(s.3)), ("reach", json!(s.4)), ("order", json!(all.len() + 1))] { ch.insert(k2.into(), v); }
                st.sel = nid.clone();
                st.cu.view = "editor";
                return put(sh, st, &nid, ch);
            }
        }
        Msg::Remove(r) => {
            if r == "default" { return Task::none(); }
            if st.cu.sure_remove != r { st.cu.sure_remove = r; return Task::none(); }
            st.cu.sure_remove.clear();
            st.cu.menu.clear();
            st.cu.view = "";
            return Task::perform(run::spawn(vec!["sh".into(), "-c".into(), "hearth-mantel-ipc call activities remove \"$1\" || python3 \"$2/hearth_settings_io.py\" merge \"$3\" \"{\\\"act:$1\\\": null}\"".into(), "sh".into(), r, run::shell_dir().display().to_string(), path().display().to_string()]), |o| cm(Msg::Said("remove", o)));
        }
        Msg::Keys(s) => st.cu.keys = s,
        Msg::KeyApp(s) => { st.cu.key_app = s; st.cu.dd = ""; }
        Msg::AddKey => {
            let k = keys_from(&st.cu.keys);
            if k.is_empty() || st.cu.key_app.is_empty() { st.cu.note = "Type keys like Super+G and pick the app it opens".into(); return Task::none(); }
            let raw = raw_of(st, &id);
            let mut l: Vec<Value> = raw.get("shortcuts").and_then(Value::as_array).cloned().unwrap_or_default().into_iter().filter(|x| x.get("keys").and_then(Value::as_str) != Some(k.as_str())).collect();
            l.push(json!({"keys": k, "app": st.cu.key_app}));
            let mut ch = Map::new();
            ch.insert("shortcuts".into(), Value::Array(l));
            return put(sh, st, &id, ch);
        }
        Msg::DropKey(i) => {
            let raw = raw_of(st, &id);
            let mut l = raw.get("shortcuts").and_then(Value::as_array).cloned().unwrap_or_default();
            if i < l.len() { l.remove(i); }
            let mut ch = Map::new();
            ch.insert("shortcuts".into(), Value::Array(l));
            return put(sh, st, &id, ch);
        }
        Msg::Sel(i) => {
            if st.cu.sel_rule == i {
                let mut l = rules_now(st);
                if let Some(r) = l.get_mut(i) { let on = r.get("on").and_then(Value::as_bool) == Some(true); r.insert("on".into(), json!(!on)); }
                return set_rules(sh, st, l);
            }
            st.cu.sel_rule = i;
            st.cu.tried.clear();
        }
        Msg::RuleOn(i) => {
            let mut l = rules_now(st);
            if let Some(r) = l.get_mut(i) { let on = r.get("on").and_then(Value::as_bool) == Some(true); r.insert("on".into(), json!(!on)); }
            return set_rules(sh, st, l);
        }
        Msg::RuleMove(i, d) => {
            let l = rules_now(st);
            let j = (i as i64 + d).clamp(0, l.len().saturating_sub(1) as i64) as usize;
            st.cu.sel_rule = j;
            return set_rules(sh, st, move_rule(&l, i, j));
        }
        Msg::RuleSet(k, v) => {
            let mut l = rules_now(st);
            let i = st.cu.sel_rule.min(l.len().saturating_sub(1));
            if let Some(r) = l.get_mut(i) { r.insert(k.into(), v); }
            st.cu.dd = "";
            return set_rules(sh, st, l);
        }
        Msg::AddRule(kind) => {
            let f = file(st);
            let all = rooms(&f);
            let room = all.get(1).or_else(|| all.first()).map(|r| r.id.clone()).unwrap_or_else(|| "default".into());
            let mut l = rules_now(st);
            let mut v = json!({"id": format!("r{:x}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0)), "room": room, "when": kind, "on": false, "then": "ask"});
            if kind == "time" { v["from"] = json!("19:00"); v["days"] = json!([]); }
            if let Some(g) = g_rule(&v, l.len()) { l.push(g); }
            st.cu.sel_rule = l.len() - 1;
            st.cu.adding = false;
            return set_rules(sh, st, l);
        }
        Msg::Ready(kind) => {
            let f = file(st);
            let all = rooms(&f);
            let named = |n: &str| all.iter().find(|r| r.name.eq_ignore_ascii_case(n)).or_else(|| all.get(1)).map(|r| r.id.clone()).unwrap_or_else(|| "default".into());
            let v = match kind {
                "game" => json!({"room": named("game"), "when": "app", "app": "", "then": "just", "out": true}),
                "tv" => json!({"room": named("couch"), "when": "screen", "screen": "", "how": "on", "then": "ask", "out": true}),
                "away" => json!({"room": named("away"), "when": "wifi", "ssid": "", "off": true, "also": [{"when": "power", "plugged": false}], "then": "tell", "out": true}),
                _ => json!({"room": named("night"), "when": "time", "days": [0, 1, 2, 3, 4, 5, 6], "from": "22:30", "until": "07:00", "then": "ask", "out": true}),
            };
            let mut l = rules_now(st);
            if let Some(mut g) = g_rule(&v, l.len()) { g.insert("id".into(), json!(format!("r{kind}{}", l.len()))); g.insert("on".into(), json!(false)); l.push(g); }
            st.cu.sel_rule = l.len() - 1;
            st.cu.ready = false;
            return set_rules(sh, st, l);
        }
        Msg::AddAlso(kind) => {
            let mut l = rules_now(st);
            let i = st.cu.sel_rule.min(l.len().saturating_sub(1));
            if let Some(r) = l.get_mut(i) {
                let mut a = r.get("also").and_then(Value::as_array).cloned().unwrap_or_default();
                a.push(match kind { "time" => json!({"when": "time", "from": "17:00"}), "power" => json!({"when": "power", "plugged": false}), "place" => json!({"when": "place", "place": "Home"}), k => json!({"when": k}) });
                r.insert("also".into(), Value::Array(a));
            }
            st.cu.also_open = false;
            return set_rules(sh, st, l);
        }
        Msg::DropAlso(j) => {
            let mut l = rules_now(st);
            let i = st.cu.sel_rule.min(l.len().saturating_sub(1));
            if let Some(r) = l.get_mut(i) {
                let mut a = r.get("also").and_then(Value::as_array).cloned().unwrap_or_default();
                if j < a.len() { a.remove(j); }
                r.insert("also".into(), Value::Array(a));
            }
            return set_rules(sh, st, l);
        }
        Msg::Never(k) => {
            let mut n = obj(switching(st).get("never"));
            let cur = n.get(k).and_then(Value::as_bool).unwrap_or(k != "fullscreen");
            n.insert(k.into(), json!(!cur));
            return set_switching(sh, st, "never", Value::Object(n));
        }
        Msg::Switching(on) => return set_switching(sh, st, "on", json!(on)),
        Msg::Pause(on) => {
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
            return set_switching(sh, st, "pausedUntil", json!(if on { now + 3_600_000 } else { 0 }));
        }
        Msg::Try => {
            let l = rules_now(st);
            if let Some(r) = l.get(st.cu.sel_rule.min(l.len().saturating_sub(1))) {
                let rid = r.get("id").and_then(Value::as_str).unwrap_or("").to_string();
                return Task::perform(run::spawn(ipc(&["tryRule", &rid])), |o| cm(Msg::Said("try", o)));
            }
        }
        Msg::Menu(r) => st.cu.menu = if st.cu.menu == r { String::new() } else { r },
        Msg::Sel2(r, what) => {
            st.sel = r.clone();
            st.cu.menu.clear();
            st.cu.every = false;
            if what == "dup" {
                return Task::perform(run::spawn(ipc(&["duplicate", &r, "all"])), |o| cm(Msg::Said("dup", o)));
            }
            st.cu.view = "editor";
        }
        Msg::ShowAll => st.cu.show_all = !st.cu.show_all,
        Msg::NewOpen => st.cu.new_open = !st.cu.new_open,
        Msg::ExportAll => {
            let dest = hearth_ui::paths::home().join("Documents/Hearth rooms/my-rooms.hearthroom");
            let cmd = "mkdir -p \"$(dirname \"$1\")\" && out=$(hearth-mantel-ipc call activities exportAll) && [ -n \"$out\" ] && printf '%s' \"$out\" > \"$1.tmp\" && mv \"$1.tmp\" \"$1\" && echo \"$1\"".to_string();
            return Task::perform(run::spawn(vec!["sh".into(), "-c".into(), cmd, "sh".into(), dest.display().to_string()]), |o| cm(Msg::Said("all", o)));
        }
        Msg::Done(o) => {
            sh.result("Couldn't save that", &o);
            st.file = Some(super::couch::read_file());
        }
        Msg::Said(what, o) => {
            st.cu.sending = false;
            let out = o.out.trim().to_string();
            let off = "the desktop (Mantel) isn't open: try again from Desktop Mode";
            st.cu.note = match what {
                "walk" => if o.ok { "Walked in".into() } else { format!("Couldn't walk in: {off}") },
                "dup" => if o.ok && !out.is_empty() { st.sel = out.trim_matches('"').to_string(); st.cu.view = "editor"; "Made a copy (its rules are off until you turn them on)".into() } else { format!("Couldn't duplicate: {off}") },
                "save" | "all" => if o.ok && !out.is_empty() { format!("Saved as {out}") } else { format!("Couldn't save the file: {off}") },
                "code" => if o.ok && !out.is_empty() { match serde_json::from_str::<Value>(&out) { Ok(v) => { let c = share_code(&v); let _ = std::process::Command::new("wl-copy").arg(&c).spawn(); "The share code is copied: paste it into Import a room on the other PC".into() } Err(_) => format!("Couldn't make the share code: {off}") } } else { format!("Couldn't make the share code: {off}") },
                "send" => if o.ok { "Sent: it's on that device now".into() } else { format!("Couldn't send it: {}. Try again when that device is on Mantel", o.err.trim().lines().last().unwrap_or("it didn't answer")) },
                "import" => match serde_json::from_str::<Value>(&out) { Ok(v) if v.get("error").is_none() && o.ok => { st.cu.importing = false; format!("{} came in · its rules are off until you turn them on", v.get("name").and_then(Value::as_str).unwrap_or("The room")) } Ok(v) => v.get("error").and_then(Value::as_str).unwrap_or("That isn't a Hearth room").to_string(), Err(_) => if o.code == 3 { "There's no file chooser on this PC: paste a share code instead".into() } else if o.code == 4 { String::new() } else { format!("Couldn't bring the room in: {off}") } },
                "try" => if o.ok { out.trim_matches('"').to_string() } else { format!("Couldn't try it now: {off}") },
                "remove" => if o.ok { "Removed".into() } else { "Couldn't remove it: try again".into() },
                "pic" => {
                    if o.code == 3 { "There's no file chooser on this PC to pick a picture with".into() }
                    else if o.ok && !out.is_empty() {
                        let id = picked_id(st);
                        let mut e = raw_of(st, &id);
                        e.insert("pic".into(), json!(out));
                        e.remove("letters");
                        st.file.get_or_insert_with(Map::new).insert(format!("act:{id}"), Value::Object(e.clone()));
                        let mut ch = Map::new();
                        ch.insert(format!("act:{id}"), Value::Object(e));
                        return Task::perform(run::spawn(sh.json_cmd(&path(), Value::Object(ch))), |o| cm(Msg::Done(o)));
                    } else { String::new() }
                }
                _ => String::new(),
            };
            if what == "try" { st.cu.tried = st.cu.note.clone(); }
            st.file = Some(super::couch::read_file());
        }
        Msg::Probed(o) => {
            let parts: Vec<&str> = o.out.split("#@").collect();
            if let Some(v) = parts.first().and_then(|x| serde_json::from_str::<Value>(x.trim()).ok()) {
                let ids = |k: &str| -> Vec<String> { v.get(k).and_then(Value::as_array).map(|l| l.iter().filter_map(|x| x.get("id").and_then(Value::as_str).map(str::to_string)).collect::<Vec<String>>()).unwrap_or_default() };
                st.cu.themes = (ids("cursors"), ids("icons"));
                if let Some(e) = v.get("effective").and_then(Value::as_object) {
                    st.cu.live.insert("cursor".into(), json!({"theme": e.get("cursor").cloned().unwrap_or(json!("")), "size": e.get("cursorSize").cloned().unwrap_or(json!(24))}));
                    if let Some(i) = e.get("icons").and_then(Value::as_str).filter(|s| !s.is_empty()) { st.cu.live.insert("icons".into(), json!(i)); }
                }
            }
            st.cu.kinds = parts.get(1).and_then(|x| serde_json::from_str::<Value>(x.trim()).ok()).and_then(|v| v.get("kinds").and_then(Value::as_array).cloned()).unwrap_or_default();
            st.cu.vpns = parts.get(2).map(|x| x.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_string).collect()).unwrap_or_default();
            st.cu.sources = parts.get(3).and_then(|x| serde_json::from_str::<Value>(x.trim()).ok()).and_then(|v| v.as_array().cloned()).unwrap_or_default().iter()
                .filter_map(|s| { let n = s.get("name").and_then(Value::as_str)?; if n.ends_with(".monitor") { return None; } Some((n.to_string(), s.get("description").and_then(Value::as_str).unwrap_or(n).to_string())) }).collect();
            st.cu.peers = parts.get(4).and_then(|x| serde_json::from_str::<Value>(x.trim()).ok()).and_then(|v| v.get("peers").and_then(Value::as_array).cloned()).unwrap_or_default().iter()
                .filter(|p| p.get("relation").and_then(Value::as_str).map(|r| r == "mine").unwrap_or(true))
                .filter_map(|p| Some((p.get("id").and_then(Value::as_str)?.to_string(), p.get("name").and_then(Value::as_str).unwrap_or("A device").to_string()))).collect();
            if let Some(src) = st.cu.sources.first() { st.cu.live.insert("mic".into(), json!(src.0)); }
            st.cu.live.insert("kbd".into(), pc_start("kbd"));
        }
    }
    Task::none()
}

fn tick(cu: &Cu, k: &str) -> bool {
    cu.ticks.iter().rev().find(|x| x.0 == k).map(|x| x.1).unwrap_or_else(|| EXPORT_PARTS.iter().find(|x| x.0 == k).map(|x| x.2).unwrap_or(false))
}
fn ticks_json(cu: &Cu) -> Value {
    Value::Object(EXPORT_PARTS.iter().map(|x| (x.0.to_string(), json!(tick(cu, x.0)))).collect())
}

// ------------------------------------------------------------------------------------------------ the pages
fn tint(p: &Pal, r: &Room) -> Color {
    hearth_ui::theme::hex(&r.color).unwrap_or(p.accent)
}
fn mark<'a>(p: &Pal, r: &Room, size: f32) -> E<'a, CM> {
    let c = tint(p, r);
    let letters = r.raw.get("letters").and_then(Value::as_str).unwrap_or("").to_string();
    let pic = r.raw.get("pic").and_then(Value::as_str).unwrap_or("").to_string();
    let inner: E<'a, CM> = if !pic.is_empty() && std::path::Path::new(&pic).is_file() {
        iced::widget::image(iced::widget::image::Handle::from_path(pic)).width(Length::Fixed(sz(size - 4.0))).height(Length::Fixed(sz(size - 4.0))).into()
    } else if !letters.is_empty() { tb(letters, sz(size * 0.4), p.text).into() } else { ui::glyph(glyph_of(&r.icon), p.text, size * 0.6, 1.8) };
    container(inner).center_x(Length::Fixed(sz(size))).center_y(Length::Fixed(sz(size))).style(ui::boxed(Pal::mix(p.panel, c, 0.3), sz(size * 0.28), None)).into()
}
fn caption<'a>(p: &Pal, s: &str) -> E<'a, CM> {
    t(s.to_uppercase(), sz(12.0), p.muted).into()
}
fn chip_on<'a>(p: &Pal, label: impl Into<String>, on: bool, msg: Option<CM>) -> E<'a, CM> {
    pill(p, label, on, msg)
}
fn section_card<'a>(p: &Pal, inner: Column<'a, CM>) -> E<'a, CM> {
    container(inner).padding(sz(12.0)).width(Length::Fixed(sz(430.0))).style(ui::boxed(p.panel, p.r(18.0), Some((p.line, 1.0)))).into()
}

/// Settings › Hearth › Rooms when the view is one of the four boards (couch.rs view() calls it; None: its own page).
pub fn view<'a>(a: &'a App) -> Option<Element<'a, CM>> {
    let st = &a.couch;
    match st.cu.view {
        "details" => None,
        "room" => Some(room_page(a)),
        "editor" => Some(editor(a)),
        "rules" => Some(rules_page(a)),
        _ => Some(overview(a)),
    }
}

fn back_row<'a>(a: &'a App) -> E<'a, CM> {
    let p = a.sh.p;
    let st = &a.couch;
    let mut r = Row::new().spacing(8.0).push(pill(&p, "‹ Rooms", false, Some(cm(Msg::Show("")))));
    if st.cu.view == "room" && !st.cu.every {
        r = r.push(pill(&p, "More for this room: who comes through, its look, its desktop ›", false, Some(cm(Msg::Show("details")))));
    }
    r.into()
}

fn names_of(st: &State) -> Map<String, Value> {
    let mut o: Map<String, Value> = st.apps.iter().map(|(i, n)| (i.clone(), json!(n))).collect();
    for s in &st.screens { o.insert(s.name.clone(), json!(format!("{} ({})", if s.model.is_empty() { &s.name } else { &s.model }, s.name))); }
    for (n, d) in &st.sinks { o.insert(n.clone(), json!(d)); }
    for (n, d) in &st.cu.sources { o.insert(n.clone(), json!(d)); }
    o
}

// ---- board 1
fn room_page<'a>(a: &'a App) -> Element<'a, CM> {
    let p = a.sh.p;
    let st = &a.couch;
    let f = st.file.clone().unwrap_or_default();
    let all = rooms(&f);
    let every = st.cu.every;
    let r = all.iter().find(|x| x.id == st.sel).cloned().unwrap_or_default();
    let rn = if every { "Every room".to_string() } else { r.name.clone() };
    let c = tint(&p, &r);
    let own_n = if every { 0 } else { own_count(&r.raw, &r.id) };
    let mut col = crate::widgets::Secs::on(a, 0).spacing(12.0);
    col = col.push(back_row(a));
    // the room tabs
    let mut tabs = Row::new().spacing(8.0).push(chip_on(&p, "Every room", every, Some(cm(Msg::Open(String::new())))));
    for x in &all {
        let n = own_count(&x.raw, &x.id);
        tabs = tabs.push(chip_on(&p, format!("{}{}", x.name, if n > 0 && !x.color.is_empty() { " •" } else { "" }), !every && x.id == r.id, Some(cm(Msg::Open(x.id.clone())))));
    }
    tabs = tabs.push(pill(&p, "+ New room", false, Some(cm(Msg::From("Work")))));
    let mut top = Row::new().spacing(8.0).align_y(iced::Center).push(tabs.wrap());
    if !every {
        top = top.push(pill(&p, format!("Edit {rn}…"), false, Some(cm(Msg::Show("editor")))));
        top = top.push(button(&p, "Walk in now", ui::Kind::Primary, Some(cm(Msg::WalkIn(r.id.clone())))));
    }
    col = col.push(top);
    let head_mark: E<'a, CM> = if every { container(ui::glyph(G::Gear, p.text, 34.0, 1.8)).into() } else { mark(&p, &r, 56.0) };
    let sub = if every { "What rooms share: a change here reaches every room that doesn't have it as its own.".to_string() } else { format!("{}every setting can be the same as every room, or {rn}'s own", if r.line.is_empty() { String::new() } else { format!("{} · ", r.line) }) };
    let mut hdr = Row::new().spacing(16.0).align_y(iced::Center).push(head_mark).push(column![tb(rn.clone(), sz(34.0), p.text), t(sub, sz(15.0), p.muted)].spacing(2.0).width(Length::Fill));
    if !every {
        hdr = hdr.push(container(column![tb(format!("{own_n} of {} settings are {rn}'s own", SETTINGS.len()), sz(16.0), p.text), t(format!("{} follow every room · change one there, it changes here", SETTINGS.len() - own_n), sz(13.0), p.muted)].spacing(2.0))
            .padding(sz(12.0)).style(ui::boxed(p.panel, p.r(16.0), Some((c, 1.0)))));
    }
    col = col.push(hdr);
    // find, filter, legend, reset
    let mut fr = Row::new().spacing(10.0).align_y(iced::Center).push(field(&p, &format!("Find a setting in {rn}"), &st.cu.find, |s| cm(Msg::Find(s))).width(Length::Fixed(sz(320.0))));
    if !every {
        let fl = if st.cu.filter.is_empty() { "all" } else { st.cu.filter };
        fr = fr.push(seg_flat(&p, vec![
            (format!("All {}", SETTINGS.len()), fl == "all", Some(cm(Msg::Filter("all")))),
            (format!("{rn}'s own {own_n}"), fl == "own", Some(cm(Msg::Filter("own")))),
            (format!("Every room's {}", SETTINGS.len() - own_n), fl == "every", Some(cm(Msg::Filter("every")))),
        ]));
        fr = fr.push(Space::new().width(Length::Fill));
        fr = fr.push(container(Space::new().width(Length::Fixed(3.0)).height(Length::Fixed(sz(18.0)))).style(ui::boxed(c, 2.0, None)));
        fr = fr.push(tb(format!("{rn}'s own"), sz(13.0), p.text)).push(t("↺ back to every room's", sz(13.0), p.muted));
        if own_n > 0 {
            fr = fr.push(pill(&p, if st.cu.sure_reset { "Press again: every setting back to every room's".to_string() } else { format!("↺ Reset {rn}…") }, st.cu.sure_reset, Some(cm(Msg::Reset))));
        }
    }
    col = col.push(fr);
    if !st.cu.note.is_empty() { col = col.push(note(&p, st.cu.note.clone(), false)); }
    // the sections
    let desk = &a.sh.desktop;
    let mut set = desk.clone();
    if !every { for (k, v) in look_over(&r.raw) { set.insert(k, v); } }
    let names = names_of(st);
    let q = st.cu.find.to_lowercase();
    let fl = if every { "all" } else if st.cu.filter.is_empty() { "all" } else { st.cu.filter };
    let mut cards = Row::new().spacing(14.0);
    let groups: &[&[&str]] = &[&["look", "bar"], &["menus", "text", "sound", "reach"], &["display", "power", "keys", "apps"]];
    for (gi, g) in groups.iter().enumerate() {
        let mut cc = Column::new().spacing(2.0);
        for sec in g.iter() {
            let rows: Vec<_> = SETTINGS.iter().filter(|s| s.1 == *sec).filter(|s| {
                let o = !every && row_own(&r.raw, &r.id, s.0);
                (fl == "all" || (fl == "own") == o) && (q.is_empty() || s.2.to_lowercase().contains(&q))
            }).collect();
            if rows.is_empty() { continue; }
            let sec_name = SECTIONS.iter().find(|x| x.0 == *sec).map(|x| x.1).unwrap_or("");
            let n_own = if every { 0 } else { SETTINGS.iter().filter(|s| s.1 == *sec && row_own(&r.raw, &r.id, s.0)).count() };
            let n_all = SETTINGS.iter().filter(|s| s.1 == *sec).count();
            cc = cc.push(row![caption(&p, sec_name), Space::new().width(Length::Fill), t(if every { String::new() } else { format!("{n_own} of {n_all} {rn}'s own") }, sz(12.0), p.muted)].align_y(iced::Center));
            for s in rows {
                cc = cc.push(setting_row(a, &r, every, s, &set, &names));
            }
        }
        if gi == 0 && !every {
            let ans = r.raw.get("askAnswer").and_then(Value::as_str) == Some("here");
            let dont = r.raw.get("dontAsk").and_then(Value::as_bool) == Some(true);
            cc = cc.push(container(column![
                tb(format!("Changing a setting anywhere while you're in {rn}"), sz(15.0), p.text),
                t("Settings and Mantel ask once, on that setting: keep the change", sz(13.0), p.muted),
                row![chip_on(&p, format!("Just in {rn}"), ans, Some(cm(Msg::Set("askAnswer", json!("here"))))), chip_on(&p, "In every room", !ans, Some(cm(Msg::Set("askAnswer", json!("every"))))),
                     chip_on(&p, format!("{} Don't ask again", if dont { "☑" } else { "☐" }), dont, Some(cm(Msg::Set("dontAsk", json!(!dont)))))].spacing(8.0),
                t(format!("A setting that's {rn}'s own is changed in {rn} only, without asking. Nothing changes by itself: walking out puts every room's values back."), sz(12.0), p.muted),
            ].spacing(8.0)).padding(sz(14.0)).style(ui::boxed(Pal::mix(p.panel, c, 0.1), p.r(16.0), Some((c, 1.0)))));
        }
        cards = cards.push(section_card(&p, cc));
    }
    col = col.push(cards.wrap());
    col.into()
}

fn setting_row<'a>(a: &'a App, r: &Room, every: bool, s: &(&'static str, &'static str, &'static str, &'static str, &'static str, &'static str), set: &Map<String, Value>, names: &Map<String, Value>) -> E<'a, CM> {
    let p = a.sh.p;
    let st = &a.couch;
    let own = !every && row_own(&r.raw, &r.id, s.0);
    let c = tint(&p, r);
    let empty = Map::new();
    let words = row_words(if every { &empty } else { &r.raw }, if every { "" } else { &r.id }, &r.name, s.0, set, names);
    let line = format!("{words}{}", if !every && !own { " · every room's" } else { "" });
    let bar: E<'a, CM> = container(Space::new().width(Length::Fixed(3.0)).height(Length::Fixed(sz(34.0)))).style(ui::boxed(if own { c } else { Color::TRANSPARENT }, 2.0, None)).into();
    let mut rw = Row::new().spacing(10.0).align_y(iced::Center)
        .push(bar)
        .push(ui::glyph(row_glyph(s.0), if own { c } else { p.text }, 18.0, 1.8))
        .push(column![tb(s.2, sz(15.0), p.text), t(line, sz(12.0), p.muted)].spacing(0.0).width(Length::Fill));
    if !every {
        rw = rw.push(seg_flat(&p, vec![
            ("Every room".to_string(), !own, if s.0 == "blocks" && r.id == "default" { None } else { Some(cm(Msg::Own(s.0, false))) }),
            (r.name.clone(), own, Some(cm(Msg::Own(s.0, true)))),
        ]));
        rw = rw.push(if own { pill(&p, "↺", false, Some(cm(Msg::Own(s.0, false)))) } else { Space::new().width(Length::Fixed(sz(28.0))).into() });
    }
    let open_msg = if every { if s.5.is_empty() { cm(Msg::Row(s.0)) } else { cm(Msg::Go(s.5)) } } else { cm(Msg::Row(s.0)) };
    let bg = if st.cu.open_row == s.0 { Pal::mix(p.panel, c, 0.14) } else if own { Pal::mix(p.panel, c, 0.07) } else { Color::TRANSPARENT };
    let head: E<'a, CM> = mouse_area(container(rw).padding([sz(6.0), sz(6.0)]).width(Length::Fill).style(ui::boxed(bg, p.r(10.0), None))).on_press(open_msg).interaction(mouse::Interaction::Pointer).into();
    if st.cu.open_row == s.0 && !every {
        column![head, row_editor(a, r, s)].spacing(4.0).into()
    } else {
        head
    }
}

fn opts(l: Vec<(String, String)>, cur: &str, on: impl Fn(String) -> CM) -> Vec<(String, bool, CM)> {
    l.into_iter().map(|(v, label)| (label, v == cur, on(v))).collect()
}

/// What a row is changed with (RoomRowEditor.qml)
fn row_editor<'a>(a: &'a App, r: &Room, s: &(&'static str, &'static str, &'static str, &'static str, &'static str, &'static str)) -> E<'a, CM> {
    let p = a.sh.p;
    let st = &a.couch;
    let raw = &r.raw;
    let here = a.couch.file.as_ref().and_then(|f| f.get("current")).and_then(Value::as_str).unwrap_or("default") == r.id;
    let pcv = |k: &str| raw.get(k).cloned().unwrap_or(Value::Null);
    let cur_s = |k: &str| raw.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let mut col = Column::new().spacing(6.0).padding([0.0, sz(14.0)]);
    let id = s.0;
    let choice = |items: &[(&'static str, &'static str)], cur: String, key: &'static str| -> E<'a, CM> {
        seg_flat(&p, items.iter().map(|(v, l)| (l.to_string(), *v == cur, Some(cm(Msg::Set(key, json!(v)))))).collect())
    };
    match id {
        "windows" => col = col.push(choice(&[("", "This room"), ("every", "Every room")], cur_s("windows"), "windows")),
        "recent" => col = col.push(choice(&[("own", "Its own list"), ("all", "Shared with every activity"), ("off", "Don't remember")], cur_s("recent").if_empty("own"), "recent")),
        "reach" => col = col.push(choice(&[("all", "Everyone"), ("family", "Family only"), ("none", "Nobody")], cur_s("reach").if_empty("all"), "reach")),
        "power" => col = col.push(choice(&[("power-saver", "Quiet"), ("balanced", "Balanced"), ("performance", "Performance")], cur_s("power").if_empty("balanced"), "power")),
        "gameMode" => col = col.push(choice(&[("ask", "Asks to open"), ("open", "Opens"), ("off", "Stays closed")], cur_s("gameMode").if_empty("off"), "gameMode")),
        "waited" => col = col.push(choice(&[("leave", "Shown when you leave"), ("centre", "Only in the centre")], cur_s("waited").if_empty("leave"), "waited")),
        "controller" => {
            let m = pcv("controller").get("mode").and_then(Value::as_str).unwrap_or("mouse").to_string();
            col = col.push(seg_flat(&p, [("mouse", "Drives the mouse"), ("steam", "Steam layout"), ("off", "Off")].iter().map(|(v, l)| (l.to_string(), *v == m, Some(cm(Msg::Set("controller", json!({"mode": v})))))).collect()));
            col = col.push(pill(&p, "Pointer speed: Settings › Controller ›", false, Some(cm(Msg::Go("controller")))));
        }
        "text" => {
            let k = look_over(raw).get("textScale").and_then(Value::as_f64).unwrap_or(1.0);
            let mut sizes = Vec::new();
            for (v, l) in [(1.0, "Default"), (1.15, "Larger"), (1.3, "Large"), (1.5, "Largest")] {
                let look = super::couch::set_room_text(&obj(raw.get("look")), v, &a.sh.desktop);
                sizes.push((format!("{l} ({} %)", (v * 100.0f64).round()), (k - v).abs() < 0.01, Some(cm(Msg::Set("look", Value::Object(look))))));
            }
            col = col.push(seg_flat(&p, sizes));
        }
        "notify" => {
            let n = obj(raw.get("notify"));
            let snd = n.get("sound").and_then(Value::as_str).unwrap_or("on").to_string();
            let gq = n.get("gamesQuiet").and_then(Value::as_bool) == Some(true);
            col = col.push(seg_flat(&p, [("on", "On"), ("soft", "Soft"), ("off", "Off")].iter().map(|(v, l)| (l.to_string(), *v == snd, Some(cm(Msg::Set("notify", json!({"sound": v, "gamesQuiet": gq})))))).collect()));
            col = col.push(row![t("Quiet while a game is in front", sz(14.0), p.text), switch(&p, gq, Some(cm(Msg::Set("notify", json!({"sound": snd, "gamesQuiet": !gq})))))].spacing(10.0).align_y(iced::Center));
        }
        "sink" => col = col.push(dropdown(&p, G::Sound, "Sound output", "", names_of(st).get(&cur_s("sink")).and_then(Value::as_str).unwrap_or("Pick one").to_string(), st.cu.dd == "sink", cm(Msg::Dd("sink")), opts(st.sinks.clone(), &cur_s("sink"), |v| cm(Msg::Set("sink", json!(v)))))),
        "mic" => col = col.push(if st.cu.sources.is_empty() { note(&p, "No microphone is connected", false) } else { dropdown(&p, G::Mic, "Microphone", "", cur_s("mic").if_empty("Pick one"), st.cu.dd == "mic", cm(Msg::Dd("mic")), opts(st.cu.sources.clone(), &cur_s("mic"), |v| cm(Msg::Set("mic", json!(v))))) }),
        "screen" => col = col.push(dropdown(&p, G::Tv, "Picture goes to", "", cur_s("screen").if_empty("Pick one"), st.cu.dd == "screen", cm(Msg::Dd("screen")), opts(st.screens.iter().map(|x| (x.name.clone(), format!("{} ({})", if x.model.is_empty() { &x.name } else { &x.model }, x.name))).collect(), &cur_s("screen"), |v| cm(Msg::Set("screen", json!(v)))))),
        "display" => {
            let scr = st.screens.iter().find(|x| x.name == cur_s("screen")).or_else(|| st.screens.first());
            let modes: Vec<(String, String)> = scr.map(|x| x.modes.iter().map(|m| (format!("{}x{}@{}", m.0, m.1, m.2), format!("{} × {} · {} Hz", m.0, m.1, m.2.round()))).collect()).unwrap_or_default();
            let d = obj(raw.get("display"));
            let cur = format!("{}x{}@{}", d.get("w").and_then(Value::as_u64).unwrap_or(0), d.get("h").and_then(Value::as_u64).unwrap_or(0), d.get("r").and_then(Value::as_f64).unwrap_or(0.0));
            col = col.push(dropdown(&p, G::Display, "Resolution and refresh", "", row_words(raw, &r.id, &r.name, "display", &Map::new(), &Map::new()), st.cu.dd == "display", cm(Msg::Dd("display")), opts(modes, &cur, |v| {
                let mut it = v.split(['x', '@']);
                let w: u64 = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
                let h: u64 = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
                let rr: f64 = it.next().and_then(|x| x.parse().ok()).unwrap_or(60.0);
                cm(Msg::Set("display", json!({"w": w, "h": h, "r": rr})))
            })));
            col = col.push(t("When you walk in, the screen changes and asks you to keep it; it goes back by itself after 15 seconds, so it's never left black.", sz(12.0), p.muted));
        }
        "scale" => {
            let cur = raw.get("scale").and_then(Value::as_i64).unwrap_or(100);
            col = col.push(seg_flat(&p, [100, 125, 150, 175, 200, 250, 300].iter().map(|v| (format!("{v} %"), *v == cur, Some(cm(Msg::Set("scale", json!(v)))))).collect()));
        }
        "icons" => col = col.push(dropdown(&p, G::Grid, "Icon theme", "", cur_s("icons").if_empty("Pick one"), st.cu.dd == "icons", cm(Msg::Dd("icons")), opts(st.cu.themes.1.iter().map(|x| (x.clone(), x.clone())).collect(), &cur_s("icons"), |v| cm(Msg::Set("icons", json!(v)))))),
        "cursor" => {
            let c = obj(raw.get("cursor"));
            let th = c.get("theme").and_then(Value::as_str).unwrap_or("").to_string();
            let size = c.get("size").and_then(Value::as_u64).unwrap_or(24);
            let th2 = th.clone();
            col = col.push(dropdown(&p, G::Mouse, "Pointer", "", th.clone().if_empty("Pick one"), st.cu.dd == "cursor", cm(Msg::Dd("cursor")), opts(st.cu.themes.0.iter().map(|x| (x.clone(), x.clone())).collect(), &th, move |v| cm(Msg::Set("cursor", json!({"theme": v, "size": size}))))));
            col = col.push(seg_flat(&p, [(24, "Small"), (32, "Medium"), (48, "Large"), (64, "Largest")].iter().map(|(v, l)| (l.to_string(), *v == size, Some(cm(Msg::Set("cursor", json!({"theme": th2, "size": v})))))).collect()));
        }
        "kbd" => {
            let cur = pcv("kbd").get("layouts").and_then(Value::as_array).and_then(|l| l.first()).and_then(|x| x.get("layout")).and_then(Value::as_str).unwrap_or("").to_string();
            let l: Vec<(String, String)> = ["us", "gb", "ca", "de", "fr", "es", "it", "pt", "br", "nl", "se", "no", "dk", "fi", "pl", "cz", "hu", "ru", "ua", "tr", "jp", "kr"].iter().map(|x| (x.to_string(), x.to_uppercase())).collect();
            col = col.push(dropdown(&p, G::Globe, "Keyboard layout", "", cur.to_uppercase().if_empty("Pick one"), st.cu.dd == "kbd", cm(Msg::Dd("kbd")), opts(l, &cur, |v| cm(Msg::Set("kbd", json!({"layouts": [{"layout": v, "variant": ""}]}))))));
        }
        "vpn" => {
            if st.cu.vpns.is_empty() {
                col = col.push(row![t("There's no VPN on this PC yet: add one in Network & internet › VPN.", sz(13.0), p.muted), pill(&p, "Open VPN ›", false, Some(cm(Msg::Go("vpn"))))].spacing(10.0));
            } else {
                let cur = pcv("vpn");
                let cur_name = if cur.get("on").and_then(Value::as_bool) == Some(true) { cur.get("name").and_then(Value::as_str).unwrap_or("").to_string() } else { String::new() };
                let mut l = vec![(String::new(), "Every VPN off".to_string())];
                l.extend(st.cu.vpns.iter().map(|x| (x.clone(), x.clone())));
                col = col.push(dropdown(&p, G::Shield, "VPN", "", if cur_name.is_empty() { "Every VPN off".into() } else { cur_name.clone() }, st.cu.dd == "vpn", cm(Msg::Dd("vpn")), opts(l, &cur_name, |v| cm(Msg::Set("vpn", json!({"on": !v.is_empty(), "name": v}))))));
            }
        }
        "defaults" => {
            let d = obj(raw.get("defaults"));
            for k in st.cu.kinds.iter().filter(|k| ["browser", "video", "music", "image", "files", "text", "email", "terminal"].contains(&k.get("kind").and_then(Value::as_str).unwrap_or(""))) {
                let kind = k.get("kind").and_then(Value::as_str).unwrap_or("").to_string();
                let label = k.get("label").and_then(Value::as_str).unwrap_or(&kind).to_string();
                let cur = d.get(&kind).and_then(Value::as_str).unwrap_or("").to_string();
                let mut l = vec![(String::new(), format!("Every room's ({})", k.get("currentName").and_then(Value::as_str).unwrap_or("none")))];
                l.extend(k.get("options").and_then(Value::as_array).cloned().unwrap_or_default().iter().filter_map(|o| Some((o.get("id").and_then(Value::as_str)?.to_string(), o.get("name").and_then(Value::as_str).unwrap_or("").to_string()))));
                let d2 = d.clone();
                let kind2 = kind.clone();
                let ddk: &'static str = match kind.as_str() { "browser" => "def-browser", "video" => "def-video", "music" => "def-music", "image" => "def-image", "files" => "def-files", "text" => "def-text", "email" => "def-email", _ => "def-terminal" };
                col = col.push(dropdown(&p, G::Store, label, "", names_of(st).get(&cur).and_then(Value::as_str).map(str::to_string).unwrap_or_else(|| if cur.is_empty() { "Every room's".into() } else { cur.clone() }), st.cu.dd == ddk, cm(Msg::Dd(ddk)), opts(l, &cur, move |v| {
                    let mut n = d2.clone();
                    if v.is_empty() { n.remove(&kind2); } else { n.insert(kind2.clone(), json!(v)); }
                    cm(Msg::Set("defaults", if n.is_empty() { Value::Null } else { Value::Object(n) }))
                })));
            }
            if st.cu.kinds.is_empty() { col = col.push(note(&p, "Hearth couldn't read the default apps yet: open this page again", false)); }
        }
        "shortcuts" => {
            let l = raw.get("shortcuts").and_then(Value::as_array).cloned().unwrap_or_default();
            for (i, x) in l.iter().enumerate() {
                let w = format!("{} opens {}", keys_words(x.get("keys").and_then(Value::as_str).unwrap_or("")), names_of(st).get(x.get("app").and_then(Value::as_str).unwrap_or("")).and_then(Value::as_str).unwrap_or(x.get("app").and_then(Value::as_str).unwrap_or("")));
                col = col.push(row![t(w, sz(14.0), p.text), Space::new().width(Length::Fill), pill(&p, "Remove", false, Some(cm(Msg::DropKey(i))))].align_y(iced::Center));
            }
            let apps: Vec<(String, String)> = st.apps.clone();
            col = col.push(row![field(&p, "Super+G", &st.cu.keys, |s| cm(Msg::Keys(s))).width(Length::Fixed(sz(170.0))),
                dropdown(&p, G::Rocket, "opens", "", names_of(st).get(&st.cu.key_app).and_then(Value::as_str).unwrap_or("Pick an app").to_string(), st.cu.dd == "keyapp", cm(Msg::Dd("keyapp")), opts(apps, &st.cu.key_app, |v| cm(Msg::KeyApp(v)))),
                pill(&p, "Add", true, if keys_from(&st.cu.keys).is_empty() || st.cu.key_app.is_empty() { None } else { Some(cm(Msg::AddKey)) })].spacing(8.0));
        }
        "pins" | "opens" | "startup" => {
            let ids: Vec<String> = raw.get(id).and_then(Value::as_array).map(|l| l.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default();
            let mut chips = Row::new().spacing(6.0);
            for (i, x) in ids.iter().enumerate() {
                let rest: Vec<Value> = ids.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, v)| json!(v)).collect();
                chips = chips.push(pill(&p, format!("{}  ×", names_of(st).get(x).and_then(Value::as_str).unwrap_or(x)), false, Some(cm(Msg::Set(id, Value::Array(rest))))));
            }
            col = col.push(chips.wrap());
            let ids2 = ids.clone();
            col = col.push(dropdown(&p, G::Plus, "Add an app", "", "Pick one".to_string(), st.cu.dd == id, cm(Msg::Dd(id)), opts(st.apps.clone(), "", move |v| { let mut l: Vec<Value> = ids2.iter().map(|x| json!(x)).collect(); if !ids2.contains(&v) { l.push(json!(v)); } cm(Msg::Set(id, Value::Array(l))) })));
        }
        "blocks" => {
            col = col.push(t(if row_own(raw, &r.id, "blocks") { format!("{} has its own desktop blocks.", r.name) } else { format!("{} shows Desk's desktop blocks.", r.name) }, sz(13.0), p.muted));
            col = col.push(pill(&p, if here { format!("Edit {}'s desktop", r.name) } else { format!("Walk into {} and edit its desktop", r.name) }, true, Some(CM::Desk("edit"))));
        }
        _ => {
            // Mantel's own settings: on their page while you're in the room
            col = col.push(t(if row_own(raw, &r.id, id) { format!("Changed on its page while you're in {}: the change stays {}'s own.", r.name, r.name) } else { format!("Make it {}'s own above (it starts as every room's, so nothing changes), then change it on its page while you're in {}.", r.name, r.name) }, sz(13.0), p.muted));
            let msg = if here { cm(Msg::Go(s.5)) } else { cm(Msg::WalkIn(r.id.clone())) };
            col = col.push(pill(&p, if here { "Change it in Settings ›".to_string() } else { format!("Walk into {} first, then change it ›", r.name) }, true, Some(msg)));
        }
    }
    col.into()
}

// ---- board 2
fn editor<'a>(a: &'a App) -> Element<'a, CM> {
    let p = a.sh.p;
    let st = &a.couch;
    let f = st.file.clone().unwrap_or_default();
    let all = rooms(&f);
    let r = all.iter().find(|x| x.id == st.sel).cloned().unwrap_or_default();
    let rn = r.name.clone();
    let c = tint(&p, &r);
    let color_on = obj(r.raw.get("colorOn"));
    let on_k = |k: &str| color_on.get(k).and_then(Value::as_bool).unwrap_or(k != "frames");
    let mut col = crate::widgets::Secs::on(a, 0).spacing(12.0);
    col = col.push(back_row(a));
    col = col.push(row![ui::glyph(G::Pencil, p.text, 22.0, 1.8), tb(format!("Edit room · {rn}"), sz(26.0), p.text), Space::new().width(Length::Fill), t("Changes save as you make them", sz(14.0), p.muted)].spacing(10.0).align_y(iced::Center));
    // left: how it looks, place, where it shows
    let rules = global_rules(&f, &all);
    let mine: Vec<String> = rules.iter().filter(|x| x.get("room").and_then(Value::as_str) == Some(r.id.as_str()) && x.get("on").and_then(Value::as_bool) == Some(true)).map(|x| cond_words(x).to_lowercase()).collect();
    let preview = container(column![
        row![Space::new().width(Length::Fixed(sz(90.0))).height(Length::Fixed(sz(60.0))), Space::new().width(Length::Fill)],
        container(Space::new().width(Length::Fixed(sz(60.0))).height(Length::Fixed(sz(12.0)))).style(ui::boxed(if on_k("bar") { c } else { Pal::a(p.text, 0.6) }, sz(6.0), None)),
    ].spacing(sz(80.0)).padding(sz(20.0))).width(Length::Fixed(sz(420.0))).style(ui::boxed(Pal::mix(p.bg, c, 0.55), p.r(18.0), None));
    let card_prev = container(column![
        row![mark(&p, &r, 26.0), tb(rn.clone(), sz(18.0), p.text)].spacing(8.0).align_y(iced::Center),
        t(format!("{}in Where are you?", if r.line.is_empty() { String::new() } else { format!("{} · ", r.line) }), sz(13.0), p.muted),
        t(if mine.is_empty() { "No rules walk you in yet".to_string() } else { format!("Walks in: {}", mine.join(" · ")) }, sz(12.0), p.muted),
    ].spacing(2.0)).padding(sz(12.0)).width(Length::Fixed(sz(420.0))).style(ui::boxed(p.panel, p.r(16.0), Some((if on_k("bar") { c } else { p.line }, 2.0))));
    let mut place = Row::new().spacing(6.0);
    for (i, x) in all.iter().enumerate() { place = place.push(chip_on(&p, format!("{}", i + 1), x.id == r.id, None)); }
    let pos = all.iter().position(|x| x.id == r.id).unwrap_or(0);
    let super_words = if r.id == "default" { "Desk is always first: it's where Hearth starts".to_string() } else if pos < 9 { format!("Super+{} walks into {rn} · or drag it in Rooms", pos + 1) } else { "Past 9: no Super key".into() };
    let left = column![
        caption(&p, "How it looks"), preview, card_prev,
        row![t("In the bar", sz(14.0), p.text), chip_on(&p, format!("{rn} ⌄"), true, None)].spacing(10.0).align_y(iced::Center),
        caption(&p, "Place in the list"), place,
        row![pill(&p, "◀ Earlier", false, if r.id == "default" || pos <= 1 { None } else { Some(cm(Msg::Move(r.id.clone(), -1))) }), pill(&p, "Later ▶", false, if r.id == "default" || pos + 1 >= all.len() { None } else { Some(cm(Msg::Move(r.id.clone(), 1))) }), t(super_words, sz(13.0), p.muted)].spacing(10.0).align_y(iced::Center),
        caption(&p, "Where it shows"),
        srow(&p, G::Power, "In Quick settings' rooms", "", switch(&p, r.quick, Some(cm(Msg::Set("quick", json!(!r.quick)))))),
        srow(&p, G::Display, "In Where are you?", "", { let v = r.raw.get("inSwitcher").and_then(Value::as_bool) != Some(false); switch(&p, v, Some(cm(Msg::Set("inSwitcher", json!(!v))))) }),
        srow(&p, G::Grid, "In the app menu's In this room", "", { let v = r.raw.get("inMenu").and_then(Value::as_bool) != Some(false); switch(&p, v, Some(cm(Msg::Set("inMenu", json!(!v))))) }),
    ].spacing(10.0).width(Length::Fixed(sz(440.0)));
    // right: name, line, icon, colour, copy and share
    let name_el: E<'a, CM> = text_input("Room name", st.cu.naming.as_deref().unwrap_or(&rn)).on_input(|s| cm(Msg::Name(s))).on_submit(cm(Msg::NameDone)).style(hearth_ui::ui::field_style(p)).size(sz(17.0)).into();
    let line_el: E<'a, CM> = text_input("TV and controller", st.cu.lining.as_deref().unwrap_or(&r.line)).on_input(|s| cm(Msg::Line(s))).on_submit(cm(Msg::LineDone)).style(hearth_ui::ui::field_style(p)).size(sz(17.0)).into();
    let mut icons = Row::new().spacing(6.0);
    let letters = r.raw.get("letters").and_then(Value::as_str).unwrap_or("").to_string();
    for ic in ROOM_ICONS {
        let on = r.icon == *ic && letters.is_empty();
        let b = container(ui::glyph(glyph_of(ic), p.text, 22.0, 1.8)).center_x(Length::Fixed(sz(42.0))).center_y(Length::Fixed(sz(42.0))).style(ui::boxed(if on { Pal::mix(p.panel, c, 0.3) } else { Pal::a(p.text, 0.06) }, sz(12.0), if on { Some((c, 2.0)) } else { None }));
        icons = icons.push(mouse_area(b).on_press(cm(Msg::Set("icon", json!(ic)))).interaction(mouse::Interaction::Pointer));
    }
    let mut swatches = Row::new().spacing(8.0).align_y(iced::Center);
    for sw in SWATCHES {
        let on = r.color.eq_ignore_ascii_case(sw);
        let d = sz(32.0);
        let dot = container(Space::new()).width(Length::Fixed(d)).height(Length::Fixed(d)).style(ui::boxed(hearth_ui::theme::hex(sw).unwrap_or(p.accent), d / 2.0, Some((if on { p.text } else { Pal::a(p.text, 0.2) }, if on { 3.0 } else { 1.0 }))));
        swatches = swatches.push(mouse_area(dot).on_press(cm(Msg::Set("color", json!(sw)))).interaction(mouse::Interaction::Pointer));
    }
    swatches = swatches.push(text_input(if r.color.is_empty() { "#RRGGBB" } else { &r.color }, &st.cu.hex).on_input(|s| cm(Msg::Hex(s))).on_submit(cm(Msg::HexDone)).style(hearth_ui::ui::field_style(p)).size(sz(14.0)).width(Length::Fixed(sz(120.0))));
    swatches = swatches.push(chip_on(&p, "The look's own accent", r.color.is_empty(), Some(cm(Msg::Set("color", json!(""))))));
    let dup = if st.cu.dup.is_empty() { "all" } else { st.cu.dup };
    let mut ticks = Row::new().spacing(6.0);
    for (k, l, _) in EXPORT_PARTS { ticks = ticks.push(chip_on(&p, format!("{} {l}", if tick(&st.cu, k) { "☑" } else { "☐" }), tick(&st.cu, k), Some(cm(Msg::Tick(k))))); }
    let mut peers = Row::new().spacing(6.0);
    for (pid, pn) in &st.cu.peers { peers = peers.push(pill(&p, format!("Send to {pn}"), false, if st.cu.sending { None } else { Some(cm(Msg::Send(pid.clone()))) })); }
    if st.cu.peers.is_empty() { peers = peers.push(t("None of your devices are paired yet", sz(13.0), p.muted)).push(pill(&p, "Your devices ›", false, Some(cm(Msg::Go("link"))))); }
    let mut ready = Row::new().spacing(6.0).push(t("Or start from:", sz(14.0), p.text));
    for n in READY { ready = ready.push(pill(&p, *n, false, Some(cm(Msg::From(n))))); }
    let mut share = column![
        caption(&p, "Copy and share"),
        row![tb("Duplicate", sz(15.0), p.text), seg_flat(&p, vec![("Everything".to_string(), dup == "all", Some(cm(Msg::DupMode("all")))), ("Only its settings".to_string(), dup == "settings", Some(cm(Msg::DupMode("settings")))), ("An empty room".to_string(), dup == "empty", Some(cm(Msg::DupMode("empty"))))]), button(&p, format!("Duplicate {rn}"), ui::Kind::Normal, Some(cm(Msg::Duplicate)))].spacing(10.0).align_y(iced::Center),
        row![tb("Export or share", sz(15.0), p.text), t("what goes in:", sz(13.0), p.muted)].spacing(8.0),
        ticks.wrap(),
        t("People and places stay on this PC unless you tick them. Apps it uses that the other PC lacks: Get them from the Hearth Store there.", sz(12.0), p.muted),
        row![pill(&p, format!("Save as a file… {}", file_name(&rn)), false, Some(cm(Msg::SaveFile))), pill(&p, "Copy share code", false, Some(cm(Msg::CopyCode)))].spacing(8.0),
        peers.wrap(),
        row![tb("Bring a room in:", sz(15.0), p.text), pill(&p, "Import a room…", st.cu.importing, Some(cm(Msg::Importing))), t("from a file, a share code or one of your devices", sz(13.0), p.muted)].spacing(10.0).align_y(iced::Center),
    ].spacing(10.0);
    if st.cu.importing {
        share = share.push(row![pill(&p, "A file…", false, Some(cm(Msg::ImportFile))), field(&p, "Paste a share code (HR1:…)", &st.cu.code, |s| cm(Msg::Code(s))), pill(&p, "Bring it in", true, if st.cu.code.trim().starts_with("HR1:") { Some(cm(Msg::CodeDone)) } else { None })].spacing(8.0).align_y(iced::Center));
    }
    share = share.push(ready.wrap());
    let right = column![
        row![column![caption(&p, "Name"), name_el].spacing(4.0).width(Length::Fill), column![caption(&p, "Its line"), line_el].spacing(4.0).width(Length::Fill)].spacing(14.0),
        caption(&p, "Icon"), icons.wrap(),
        row![pill(&p, if r.raw.get("pic").and_then(Value::as_str).map(|x| !x.is_empty()).unwrap_or(false) { "Your own picture ✓" } else { "Your own picture…" }, false, Some(cm(Msg::Pic))), chip_on(&p, format!("Letters: {}", if letters.is_empty() { letters_for(&rn) } else { letters.clone() }), !letters.is_empty(), Some(cm(Msg::Set("letters", if letters.is_empty() { json!(letters_for(&rn)) } else { Value::Null }))))].spacing(8.0),
        caption(&p, "Colour"), swatches.wrap(),
        row![t(format!("{rn}'s colour shows on:"), sz(13.0), p.text),
             chip_on(&p, format!("{} the accent while you're in it", if on_k("accent") { "☑" } else { "☐" }), on_k("accent"), Some(cm(Msg::ColorOn("accent")))),
             chip_on(&p, format!("{} the bar and Where are you?", if on_k("bar") { "☑" } else { "☐" }), on_k("bar"), Some(cm(Msg::ColorOn("bar")))),
             chip_on(&p, format!("{} window frames", if on_k("frames") { "☑" } else { "☐" }), on_k("frames"), Some(cm(Msg::ColorOn("frames"))))].spacing(8.0).wrap(),
        container(share).padding(sz(14.0)).style(ui::boxed(p.panel, p.r(18.0), Some((p.line, 1.0)))),
    ].spacing(10.0).width(Length::Fill);
    col = col.push(row![left, right].spacing(26.0).wrap());
    if !st.cu.note.is_empty() { col = col.push(note(&p, st.cu.note.clone(), false)); }
    let rm_label = if r.id == "default" { "Desk can't go: it's where Hearth starts".to_string() } else if st.cu.sure_remove == r.id { format!("Press again to remove {rn}") } else { format!("Remove {rn}…") };
    col = col.push(row![pill(&p, rm_label, st.cu.sure_remove == r.id, if r.id == "default" { None } else { Some(cm(Msg::Remove(r.id.clone()))) }), t("asks once more · Desk can't go: it's where Hearth starts", sz(13.0), p.muted), Space::new().width(Length::Fill),
        pill(&p, format!("Open {rn}'s settings ›"), false, Some(cm(Msg::Show("room")))), button(&p, "Done", ui::Kind::Primary, Some(cm(Msg::Show(""))))].spacing(10.0).align_y(iced::Center));
    col.into()
}

// ---- board 3
fn rules_page<'a>(a: &'a App) -> Element<'a, CM> {
    let p = a.sh.p;
    let st = &a.couch;
    let f = st.file.clone().unwrap_or_default();
    let all = rooms(&f);
    let rules = global_rules(&f, &all);
    let sw = obj(f.get("switching"));
    let sw_on = sw.get("on").and_then(Value::as_bool) != Some(false);
    let now_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
    let paused = sw.get("pausedUntil").and_then(Value::as_u64).map(|x| x > now_ms).unwrap_or(false);
    let never = obj(sw.get("never"));
    let nv = |k: &str| never.get(k).and_then(Value::as_bool).unwrap_or(k != "fullscreen");
    let mut col = crate::widgets::Secs::on(a, 0).spacing(12.0);
    col = col.push(back_row(a));
    col = col.push(row![
        column![tb("Rooms › Switching by itself", sz(30.0), p.text), t("Rules that walk you into a room, and back out. Nothing switches unless you turned that rule on.", sz(15.0), p.muted)].spacing(2.0).width(Length::Fill),
        column![row![t("Switch rooms by itself", sz(15.0), p.text), switch(&p, sw_on, Some(cm(Msg::Switching(!sw_on))))].spacing(10.0).align_y(iced::Center),
                pill(&p, if paused { "Paused for 1 hour · Resume" } else { "Pause for 1 hour" }, paused, Some(cm(Msg::Pause(!paused))))].spacing(6.0),
    ].align_y(iced::Center));
    let sel = st.cu.sel_rule.min(rules.len().saturating_sub(1));
    let mut list = Column::new().spacing(8.0).width(Length::Fixed(sz(560.0)));
    list = list.push(row![caption(&p, "Rules · the higher one wins"), Space::new().width(Length::Fill), t("◀ ▶ on a rule move it", sz(12.0), p.muted)]);
    for (i, r) in rules.iter().enumerate() {
        let rm = all.iter().find(|x| Some(x.id.as_str()) == r.get("room").and_then(Value::as_str)).cloned().unwrap_or_default();
        let c = tint(&p, &rm);
        let on = r.get("on").and_then(Value::as_bool) == Some(true);
        let line = row![
            pill(&p, "▲", false, if i > 0 { Some(cm(Msg::RuleMove(i, -1))) } else { None }),
            pill(&p, "▼", false, if i + 1 < rules.len() { Some(cm(Msg::RuleMove(i, 1))) } else { None }),
            t(format!("{}", i + 1), sz(14.0), p.muted),
            container(Space::new().width(Length::Fixed(3.0)).height(Length::Fixed(sz(34.0)))).style(ui::boxed(c, 2.0, None)),
            mark(&p, &rm, 26.0),
            column![t(format!("{}  · {}", rm.name, cond_words(r)), sz(15.0), p.text), t(then_line(r), sz(12.0), p.muted)].spacing(0.0).width(Length::Fill),
            switch(&p, on, Some(cm(Msg::RuleOn(i)))),
        ].spacing(8.0).align_y(iced::Center);
        let bg = if i == sel { Pal::mix(p.panel, c, 0.14) } else { p.panel };
        list = list.push(mouse_area(container(line).padding(sz(8.0)).style(ui::boxed(bg, p.r(14.0), Some((if i == sel { c } else { p.line }, if i == sel { 2.0 } else { 1.0 }))))).on_press(cm(Msg::Sel(i))).interaction(mouse::Interaction::Pointer));
    }
    if rules.is_empty() { list = list.push(t("No rules yet: add one, or start from a ready-made one.", sz(14.0), p.muted)); }
    list = list.push(row![pill(&p, "+ Add a rule", st.cu.adding, Some(cm(Msg::Dd("addrule")))), pill(&p, "Ready-made: Game, TV, Away, Bedtime ⌄", st.cu.dd == "ready", Some(cm(Msg::Dd("ready"))))].spacing(10.0));
    if st.cu.dd == "addrule" {
        let mut r = Row::new().spacing(6.0);
        for (k, l) in G_KINDS { r = r.push(pill(&p, *l, false, Some(cm(Msg::AddRule(k))))); }
        list = list.push(r.wrap());
    }
    if st.cu.dd == "ready" {
        list = list.push(row![pill(&p, "Game: a game starts", false, Some(cm(Msg::Ready("game")))), pill(&p, "TV: a screen turns on", false, Some(cm(Msg::Ready("tv")))), pill(&p, "Away: off home Wi-Fi, on battery", false, Some(cm(Msg::Ready("away")))), pill(&p, "Bedtime: 10:30 PM – 7 AM", false, Some(cm(Msg::Ready("bedtime"))))].spacing(6.0).wrap());
    }
    let mut det = Column::new().spacing(10.0).width(Length::Fill);
    if let Some(r) = rules.get(sel) {
        let rm = all.iter().find(|x| Some(x.id.as_str()) == r.get("room").and_then(Value::as_str)).cloned().unwrap_or_default();
        let when = r.get("when").and_then(Value::as_str).unwrap_or("").to_string();
        det = det.push(row![mark(&p, &rm, 30.0), tb(format!("Rule {} · walks you into {}", sel + 1, rm.name), sz(20.0), p.text), Space::new().width(Length::Fill), button(&p, "Try now", ui::Kind::Normal, Some(cm(Msg::Try)))].spacing(10.0).align_y(iced::Center));
        det = det.push(caption(&p, "When"));
        let mut kinds = Row::new().spacing(8.0);
        for (k, l) in G_KINDS { kinds = kinds.push(chip_on(&p, *l, when == *k, Some(cm(Msg::RuleSet("when", json!(k)))))); }
        det = det.push(kinds.wrap());
        // its details
        let s = |k: &str| r.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        let detail: E<'a, CM> = match when.as_str() {
            "screen" => row![dropdown(&p, G::Display, "Which screen", "", s("screen").if_empty("Any new screen"), st.cu.dd == "rscreen", cm(Msg::Dd("rscreen")),
                    opts(std::iter::once((String::new(), "Any new screen".to_string())).chain(st.screens.iter().map(|x| (x.name.clone(), format!("{} on {}", if x.model.is_empty() { &x.name } else { &x.model }, x.name)))).collect(), &s("screen"), |v| cm(Msg::RuleSet("screen", json!(v))))),
                seg_flat(&p, vec![("turns on".to_string(), s("how") != "plugged", Some(cm(Msg::RuleSet("how", json!("on"))))), ("is plugged in".to_string(), s("how") == "plugged", Some(cm(Msg::RuleSet("how", json!("plugged")))))])].spacing(10.0).into(),
            "time" => {
                let days: Vec<i64> = r.get("days").and_then(Value::as_array).map(|l| l.iter().filter_map(Value::as_i64).collect()).unwrap_or_default();
                let mut d = Row::new().spacing(4.0);
                for (i, w) in ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"].iter().enumerate() {
                    let on = days.is_empty() || days.contains(&(i as i64));
                    let mut nd: Vec<i64> = if days.is_empty() { (0..7).collect() } else { days.clone() };
                    if on { nd.retain(|x| *x != i as i64); } else { nd.push(i as i64); nd.sort(); }
                    d = d.push(chip_on(&p, *w, on, Some(cm(Msg::RuleSet("days", json!(if nd.len() == 7 { vec![] } else { nd })))) ));
                }
                let times: Vec<(String, String)> = (0..48).map(|i| { let tm = format!("{:02}:{:02}", i / 2, (i % 2) * 30); (tm.clone(), clock12(&tm)) }).collect();
                let mut until = vec![(String::new(), "(midnight)".to_string())];
                until.extend(times.clone());
                column![d.wrap(), row![dropdown(&p, G::Clock, "From", "", clock12(&s("from").if_empty("19:00")), st.cu.dd == "from", cm(Msg::Dd("from")), opts(times, &s("from"), |v| cm(Msg::RuleSet("from", json!(v))))),
                                     dropdown(&p, G::Clock, "Until", "", if s("until").is_empty() { "(midnight)".into() } else { clock12(&s("until")) }, st.cu.dd == "until", cm(Msg::Dd("until")), opts(until, &s("until"), |v| cm(Msg::RuleSet("until", json!(v)))))].spacing(10.0)].spacing(6.0).into()
            }
            "wifi" => row![field(&p, "The network's name", &s("ssid"), |v| cm(Msg::RuleSet("ssid", json!(v)))), seg_flat(&p, vec![("on it".to_string(), r.get("off").and_then(Value::as_bool) != Some(true), Some(cm(Msg::RuleSet("off", json!(false))))), ("off it".to_string(), r.get("off").and_then(Value::as_bool) == Some(true), Some(cm(Msg::RuleSet("off", json!(true)))))])].spacing(10.0).into(),
            "place" => column![field(&p, "Home", &s("place"), |v| cm(Msg::RuleSet("place", json!(v)))), t("A place is the Wi-Fi networks you add to it in Mantel's Settings (from your Wi-Fi and your devices, never GPS).", sz(12.0), p.muted)].spacing(4.0).into(),
            "controller" => field(&p, "Any controller (or its name)", &s("which"), |v| cm(Msg::RuleSet("which", json!(v)))).into(),
            "device" => field(&p, "The device's name (Bluetooth or USB)", &s("device"), |v| cm(Msg::RuleSet("device", json!(v)))).into(),
            "app" => dropdown(&p, G::Rocket, "Which app", "", names_of(st).get(&s("app")).and_then(Value::as_str).map(str::to_string).unwrap_or_else(|| if s("app").is_empty() { "Any game".into() } else { s("app") }), st.cu.dd == "rapp", cm(Msg::Dd("rapp")),
                opts(std::iter::once((String::new(), "Any game".to_string())).chain(st.apps.iter().cloned()).collect(), &s("app"), |v| cm(Msg::RuleSet("app", json!(v))))),
            "power" => seg_flat(&p, vec![("Plugged in".to_string(), r.get("plugged").and_then(Value::as_bool) != Some(false), Some(cm(Msg::RuleSet("plugged", json!(true))))), ("On battery".to_string(), r.get("plugged").and_then(Value::as_bool) == Some(false), Some(cm(Msg::RuleSet("plugged", json!(false)))))]),
            "dock" => seg_flat(&p, vec![("Docked".to_string(), s("how") != "lid", Some(cm(Msg::RuleSet("how", json!("docked"))))), ("Lid closed".to_string(), s("how") == "lid", Some(cm(Msg::RuleSet("how", json!("lid")))))]),
            _ => Space::new().into(),
        };
        det = det.push(detail);
        det = det.push(caption(&p, "And also (all must be true)"));
        let mut also = Row::new().spacing(6.0);
        for (j, x) in r.get("also").and_then(Value::as_array).cloned().unwrap_or_default().iter().enumerate() {
            let w = x.as_object().map(cond_words).unwrap_or_default();
            also = also.push(pill(&p, format!("{w}  ×"), true, Some(cm(Msg::DropAlso(j)))));
        }
        also = also.push(pill(&p, "+ Time, day, place, Wi-Fi, device…", st.cu.dd == "also", Some(cm(Msg::Dd("also")))));
        det = det.push(also.wrap());
        if st.cu.dd == "also" {
            let mut r2 = Row::new().spacing(6.0);
            for k in ["time", "place", "wifi", "device", "power"] { r2 = r2.push(pill(&p, G_KINDS.iter().find(|x| x.0 == k).map(|x| x.1).unwrap_or(k), false, Some(cm(Msg::AddAlso(k))))); }
            det = det.push(r2.wrap());
        }
        det = det.push(caption(&p, "Then"));
        let then = s("then").if_empty("ask");
        det = det.push(row![t("Walk into", sz(15.0), p.text),
            dropdown(&p, G::Home, "", "", rm.name.clone(), st.cu.dd == "rroom", cm(Msg::Dd("rroom")), opts(all.iter().map(|x| (x.id.clone(), x.name.clone())).collect(), &rm.id, |v| cm(Msg::RuleSet("room", json!(v))))),
            seg_flat(&p, THEN.iter().map(|(v, l)| (l.to_string(), then == *v, Some(cm(Msg::RuleSet("then", json!(v)))))).collect())].spacing(10.0).align_y(iced::Center));
        let out = r.get("out").and_then(Value::as_bool) == Some(true);
        det = det.push(row![t("When it stops", sz(15.0), p.text), seg_flat(&p, vec![("Walk back to where I was".to_string(), out, Some(cm(Msg::RuleSet("out", json!(true))))), (format!("Stay in {}", rm.name), !out, Some(cm(Msg::RuleSet("out", json!(false)))))])].spacing(10.0).align_y(iced::Center));
        det = det.push(caption(&p, "Never switch while"));
        det = det.push(row![
            chip_on(&p, format!("{} a game is running", if nv("game") { "☑" } else { "☐" }), nv("game"), Some(cm(Msg::Never("game")))),
            chip_on(&p, format!("{} you're in a call or sharing the screen", if nv("call") { "☑" } else { "☐" }), nv("call"), Some(cm(Msg::Never("call")))),
            chip_on(&p, format!("{} you're typing", if nv("typing") { "☑" } else { "☐" }), nv("typing"), Some(cm(Msg::Never("typing")))),
            chip_on(&p, format!("{} a video is full screen", if nv("fullscreen") { "☑" } else { "☐" }), nv("fullscreen"), Some(cm(Msg::Never("fullscreen")))),
        ].spacing(8.0).wrap());
        det = det.push(note(&p, if st.cu.tried.is_empty() { "Right now: press Try now to see what this rule would do".to_string() } else { st.cu.tried.clone() }, false));
    }
    col = col.push(row![list, container(det).padding(sz(16.0)).style(ui::boxed(p.panel, p.r(20.0), Some((p.line, 1.0))))].spacing(20.0).wrap());
    // today's timeline
    let day = {
        let secs = now_ms / 1000;
        ((secs / 86400 + 4) % 7) as i64 // (1970-01-01 was a Thursday)
    };
    let segs = timeline(&rules, "default", day, sw_on);
    let mut bar = Row::new().spacing(2.0);
    for (room, a0, b0) in &segs {
        let rm = all.iter().find(|x| &x.id == room).cloned().unwrap_or_default();
        bar = bar.push(container(t(rm.name.clone(), sz(12.0), Color::WHITE)).padding([sz(8.0), sz(6.0)]).width(Length::FillPortion((b0 - a0).max(1) as u16)).style(ui::boxed(tint(&p, &rm), sz(8.0), None)));
    }
    let mut hours = Row::new();
    for h in ["12 AM", "3 AM", "6 AM", "9 AM", "12 PM", "3 PM", "6 PM", "9 PM", "12 AM"] { hours = hours.push(container(t(h, sz(11.0), p.muted)).width(Length::Fill)); }
    col = col.push(container(column![row![caption(&p, "Today with these rules"), Space::new().width(Length::Fill), t("Place comes from your Wi-Fi and your devices, never GPS", sz(12.0), p.muted)], bar, hours].spacing(6.0)).padding(sz(14.0)).style(ui::boxed(p.panel, p.r(18.0), Some((p.line, 1.0)))));
    col.into()
}

// ---- board 4
fn overview<'a>(a: &'a App) -> Element<'a, CM> {
    let p = a.sh.p;
    let st = &a.couch;
    let f = st.file.clone().unwrap_or_default();
    let all = rooms(&f);
    let here = f.get("current").and_then(Value::as_str).unwrap_or("default").to_string();
    let rules = global_rules(&f, &all);
    let on_n = rules.iter().filter(|r| r.get("on").and_then(Value::as_bool) == Some(true)).count();
    let mut col = crate::widgets::Secs::on(a, 0).spacing(14.0);
    col = col.push(row![
        column![tb("Rooms", sz(32.0), p.text), t("Each room is its own desktop and its own settings. Anything a room doesn't make its own follows Every room.", sz(15.0), p.muted)].spacing(2.0).width(Length::Fill),
        column![row![pill(&p, "Export all…", false, Some(cm(Msg::ExportAll))), pill(&p, "Import…", false, Some(cm(Msg::Show("editor")))), button(&p, "+ New room ⌄", ui::Kind::Primary, Some(cm(Msg::NewOpen)))].spacing(8.0),
                pill(&p, format!("Switching by itself: {on_n} rule{} on ›", if on_n == 1 { "" } else { "s" }), false, Some(cm(Msg::Show("rules"))))].spacing(6.0),
    ].align_y(iced::Center));
    if st.cu.new_open {
        let mut r = Row::new().spacing(6.0);
        for n in READY { r = r.push(pill(&p, *n, false, Some(cm(Msg::From(n))))); }
        col = col.push(r.wrap());
    }
    let mut cards = Row::new().spacing(16.0);
    cards = cards.push(mouse_area(container(column![ui::glyph(G::Gear, p.accent, 30.0, 1.8), tb("Every room", sz(20.0), p.text),
        t("What rooms share: a change here reaches every room that doesn't have it as its own.", sz(12.0), p.muted),
        tb(format!("{} settings · {on_n} rules on", SETTINGS.len()), sz(13.0), p.text), pill(&p, "Open Every room ›", false, Some(cm(Msg::Open(String::new()))))].spacing(6.0))
        .padding(sz(16.0)).width(Length::Fixed(sz(220.0))).height(Length::Fixed(sz(268.0))).style(ui::boxed(p.panel, p.r(18.0), Some((Pal::a(p.text, 0.25), 2.0))))).on_press(cm(Msg::Open(String::new()))));
    for (i, r) in all.iter().enumerate() {
        let c = tint(&p, r);
        let n = own_count(&r.raw, &r.id);
        let rl = rules.iter().filter(|x| x.get("room").and_then(Value::as_str) == Some(r.id.as_str())).count();
        let top = container(row![if r.id == here { pill(&p, "You're here", true, None) } else { Space::new().into() }, Space::new().width(Length::Fill), pill(&p, "···", st.cu.menu == r.id, Some(cm(Msg::Menu(r.id.clone()))))])
            .padding(sz(6.0)).height(Length::Fixed(sz(112.0))).style(ui::boxed(Pal::mix(p.bg, c, 0.6), p.r(12.0), None));
        let mut cc = column![top,
            row![container(Space::new().width(Length::Fixed(sz(10.0))).height(Length::Fixed(sz(10.0)))).style(ui::boxed(c, sz(5.0), None)), mark(&p, r, 22.0), tb(r.name.clone(), sz(17.0), p.text), Space::new().width(Length::Fill), t(if i < 9 { format!("Super+{}", i + 1) } else { String::new() }, sz(11.0), p.text)].spacing(6.0).align_y(iced::Center),
            t(r.line.clone(), sz(13.0), p.muted),
            t(format!("{n} own setting{} · {rl} rule{}", if n == 1 { "" } else { "s" }, if rl == 1 { "" } else { "s" }), sz(12.0), p.muted),
        ].spacing(4.0);
        if r.id != "default" {
            cc = cc.push(row![pill(&p, "◀", false, if i > 1 { Some(cm(Msg::Move(r.id.clone(), -1))) } else { None }), Space::new().width(Length::Fill), pill(&p, "▶", false, if i + 1 < all.len() { Some(cm(Msg::Move(r.id.clone(), 1))) } else { None })]);
        }
        if st.cu.menu == r.id {
            let rm = if st.cu.sure_remove == r.id { format!("Press again to remove {}", r.name) } else { format!("Remove {}…", r.name) };
            cc = cc.push(column![
                pill(&p, "Edit room…", false, Some(cm(Msg::Sel2(r.id.clone(), "editor")))),
                pill(&p, "Its settings", false, Some(cm(Msg::Open(r.id.clone())))),
                pill(&p, "Walk in now", false, if r.id == here { None } else { Some(cm(Msg::WalkIn(r.id.clone()))) }),
                pill(&p, "Duplicate", false, Some(cm(Msg::Sel2(r.id.clone(), "dup")))),
                pill(&p, "Export or share…", false, Some(cm(Msg::Sel2(r.id.clone(), "editor")))),
                pill(&p, "Earlier in the list", false, if r.id == "default" || i <= 1 { None } else { Some(cm(Msg::Move(r.id.clone(), -1))) }),
                pill(&p, "Later in the list", false, if r.id == "default" || i + 1 >= all.len() { None } else { Some(cm(Msg::Move(r.id.clone(), 1))) }),
                pill(&p, rm, st.cu.sure_remove == r.id, if r.id == "default" { None } else { Some(cm(Msg::Remove(r.id.clone()))) }),
            ].spacing(4.0));
        }
        let border = if r.id == here { (c, 3.0) } else { (p.line, 1.0) };
        cards = cards.push(mouse_area(container(cc).padding(sz(10.0)).width(Length::Fixed(sz(220.0))).style(ui::boxed(p.panel, p.r(18.0), Some(border)))).on_press(cm(Msg::Open(r.id.clone()))));
    }
    col = col.push(cards.wrap());
    col = col.push(t(format!("◀ ▶ on a room move it (Super+1–{} follow)", all.len().min(9)), sz(13.0), p.muted));
    if !st.cu.note.is_empty() { col = col.push(note(&p, st.cu.note.clone(), false)); }
    // what's different between rooms
    let diff: Vec<_> = SETTINGS.iter().filter(|s| st.cu.show_all || all.iter().any(|r| row_own(&r.raw, &r.id, s.0))).collect();
    let n_diff = SETTINGS.iter().filter(|s| all.iter().any(|r| row_own(&r.raw, &r.id, s.0))).count();
    let mut tbl = Column::new().spacing(2.0);
    tbl = tbl.push(row![caption(&p, "What's different between rooms"), t(format!("{n_diff} of {} settings that at least one room has as its own", SETTINGS.len()), sz(12.0), p.muted), Space::new().width(Length::Fill),
        pill(&p, if st.cu.show_all { "Only what's different".to_string() } else { format!("Show all {}", SETTINGS.len()) }, st.cu.show_all, Some(cm(Msg::ShowAll)))].spacing(10.0).align_y(iced::Center));
    let cw = sz(150.0);
    let mut hdr = Row::new().push(Space::new().width(Length::Fixed(sz(180.0)))).push(container(tb("Every room", sz(14.0), p.text)).width(Length::Fixed(cw)));
    for r in &all { hdr = hdr.push(container(tb(r.name.clone(), sz(14.0), p.text)).width(Length::Fixed(cw))); }
    tbl = tbl.push(hdr);
    let names = names_of(st);
    for s in diff {
        let mut rw = Row::new().push(container(t(s.2, sz(14.0), p.text)).width(Length::Fixed(sz(180.0))));
        rw = rw.push(container(t(row_words(&Map::new(), "", "", s.0, &a.sh.desktop, &names), sz(13.0), p.text)).width(Length::Fixed(cw)));
        for r in &all {
            let own = row_own(&r.raw, &r.id, s.0);
            let mut set = a.sh.desktop.clone();
            for (k, v) in look_over(&r.raw) { set.insert(k, v); }
            let w = if own { row_words(&r.raw, &r.id, &r.name, s.0, &set, &names) } else { "same".into() };
            rw = rw.push(container(t(w, sz(13.0), if own { p.text } else { p.muted })).padding([sz(4.0), sz(6.0)]).width(Length::Fixed(cw)).style(ui::boxed(if own { Pal::mix(p.panel, tint(&p, r), 0.18) } else { Color::TRANSPARENT }, sz(4.0), None)));
        }
        tbl = tbl.push(rw);
    }
    col = col.push(container(iced::widget::scrollable(tbl).direction(iced::widget::scrollable::Direction::Horizontal(iced::widget::scrollable::Scrollbar::default()))).padding(sz(14.0)).style(ui::boxed(p.panel, p.r(18.0), Some((p.line, 1.0)))));
    col.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forty_four_rows_in_ten_sections_as_activities_js() {
        assert_eq!(SETTINGS.len(), 44);
        let js = include_str!("../../../../../linux/desktop/shell/activities.js");
        for s in SETTINGS {
            assert!(js.contains(&format!("{{ id: \"{}\", sec: \"{}\", name: \"{}\"", s.0, s.1, s.2)), "activities.js SETTINGS has {}", s.0);
        }
        for (id, name) in SECTIONS {
            assert!(js.contains(&format!("{{ id: \"{id}\", name: \"{name}\" }}")), "{id}");
        }
        for ic in ROOM_ICONS {
            assert!(js.contains(&format!("\"{ic}\"")), "{ic}");
        }
        assert_eq!(ROOM_ICONS.len(), 28);
    }

    #[test]
    fn a_rooms_own_and_every_rooms() {
        let raw: Map<String, Value> = serde_json::from_value(json!({"name": "Couch", "look": {"bar": {"barLayout": "liquid", "barEdge": "left"}}, "display": {"w": 3840, "h": 2160, "r": 120}, "night": true})).unwrap();
        assert!(row_own(&raw, "couch", "layout"), "a key kept under the old Bar group still counts");
        assert!(row_own(&raw, "couch", "bar") && row_own(&raw, "couch", "night") && row_own(&raw, "couch", "display"));
        assert!(!row_own(&raw, "couch", "vpn") && !row_own(&raw, "default", "blocks"));
        let desk: Map<String, Value> = serde_json::from_value(json!({"barLayout": "classic", "layout": ""})).unwrap();
        let ch = set_own(&raw, "layout", false, &desk, &Map::new());
        assert_eq!(ch["look"], json!({"bar": {"barEdge": "left"}}), "↺ takes the layout out, wherever it was kept");
        let ch = set_own(&raw, "vpn", true, &desk, &Map::new());
        assert_eq!(ch["vpn"], json!({"on": false, "name": ""}));
        assert!(reset_room("couch").get("display").map(Value::is_null).unwrap_or(false));
    }

    #[test]
    fn share_codes_keys_colours_and_file_names() {
        let v = json!({"hearthroom": 1, "room": {"name": "Café ☕"}});
        assert_eq!(read_share_code(&share_code(&v)), Some(v));
        assert_eq!(read_share_code("nope"), None);
        assert_eq!(keys_from("Super+G"), "W-g");
        assert_eq!(keys_from("Ctrl+Alt+T"), "C-A-t");
        assert_eq!(keys_from("G"), "");
        assert_eq!(keys_words("W-S-Return"), "Super+Shift+Return");
        assert_eq!(hex_color("fb1"), "#ffbb11");
        assert_eq!(hex_color("zz"), "");
        assert_eq!(file_name("Couch"), "couch.hearthroom");
        assert_eq!(letters_for("Game room"), "GR");
    }

    #[test]
    fn the_one_rule_list_and_todays_timeline() {
        let f: Map<String, Value> = serde_json::from_value(json!({
            "act:default": {"name": "Desk"}, "act:night": {"name": "Night", "order": 2},
            "rules": [{"id": "n", "room": "night", "on": true, "when": "time", "from": "22:30", "until": "07:00"}, {"id": "x", "room": "gone", "when": "time"}]
        })).unwrap();
        let all = rooms(&f);
        let l = global_rules(&f, &all);
        assert_eq!(l.len(), 1, "a rule for a room that's gone is left out");
        assert_eq!(cond_words(&l[0]), "10:30 PM – 7 AM");
        assert_eq!(then_line(&l[0]), "asks first · back out after");
        let segs = timeline(&l, "default", 3, true);
        assert_eq!(segs.first().map(|s| s.0.as_str()), Some("night"));
        assert!(segs.iter().any(|s| s.0 == "default" && s.1 == 7 * 60));
        assert!(timeline(&l, "default", 3, false).iter().all(|s| s.0 == "default"), "switching off: nothing moves");
        assert_eq!(move_rule(&[l[0].clone(), Map::new()], 0, 1)[1], l[0]);
    }
}
