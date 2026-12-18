//! Hearth › Rooms (docs/ROOMS.md; mockups docs/mockups/rooms/4-change.png and the Mantel overhaul's
//! docs/mockups/mantel-overhaul/desk-05-roomset.jpg, checklists rooms.md part 4 and mantel-overhaul.md desk-05), the same
//! page as Mantel's SetRooms.qml (red flag 24): its own desktop, bar and dock, who can reach you, picture and sound, the
//! rules that walk you in, its own look (each group Every room or Just this room, with a live preview), and before them: your rooms (Desk, Couch, Away, Game…) with their colour, the one
//! picked: its colour, what opens when you walk in, where picture and sound go, who can reach you, night light, what
//! makes Hearth walk in for you; New room, Copy this room, Remove; and whose accent the desktop uses.
//!
//! The rooms are Mantel's activities (~/.config/nimbus/activities.json, one key per room "act:<id>"), changed only here
//! and only when you change one: hearth_settings_io merges that one key (atomic, .bak, the change history). "Walk in
//! now" asks Mantel (hearth-mantel-ipc call activities switchTo), never a settings change. The accent choice is
//! desktop.json's roomAccent. (This module was Couch, Desk and Away, Firehold on Plasma's, which went with KDE
//! Plasma on Dec 10, 2026; its old page id opens Rooms.)

use crate::shared::Shared;
use crate::widgets::*;
use crate::App;
use hearth_ui::run;
use crate::cats::net::kit::{chipk, dropdown};
use hearth_ui::ui::{self, t, tb, G};
use hearth_ui::Pal;
use iced::widget::canvas::{self, Frame, Geometry, Path};
use iced::widget::{column, container, mouse_area, row, text_input, Column, Row, Space};
use iced::{mouse, Color, Element, Length, Point, Rectangle, Renderer, Size, Subscription, Task, Theme};
use serde_json::{json, Map, Value};

pub const PAGES: &[&str] = &["rooms", "couch-desk-away"];

pub const COLORS: &[&str] = &["#f2b01e", "#ff8a3d", "#e8344e", "#8b5cf6", "#2f6bff", "#14b8c6", "#16b97a"];
const PRESETS: &[(&str, &str, &str, &str)] = &[
    ("Couch", "couch", "TV · controller", "#f2b01e"),
    ("Away", "car", "Phone and laptop", "#16b97a"),
    ("Game", "pad", "Game Mode", "#e8344e"),
    ("Night", "moon", "Quiet and warm", "#8b5cf6"),
];

// ---- the Mantel overhaul's desk-05 (docs/mockups/mantel-overhaul/desk-05-roomset.jpg), the same parts as SetRooms.qml:
// its own desktop, bar and dock, who can reach you, picture and sound, the rules that walk you in, its own look.

/// Walk-in rules (activities.js RULE_KINDS / RULE_WORDS): each one OFF until you turn it on (red flag 9).
pub const RULE_KINDS: &[(&str, &str)] = &[
    ("controller", "A controller wakes up"),
    ("tv", "The TV turns on"),
    ("game", "You start a game in Game Mode"),
    ("time", "After a time of day"),
    ("wifi", "On a Wi-Fi network"),
    ("power", "Plugged in"),
];

/// Each room's own look (activities.js LOOK_GROUPS): one list, kept in couch_custom.rs (Rooms, fully customizable). A
/// group missing from a room's "look" is Same in every room (the default), so nothing changes until you pick.
pub use super::couch_custom::LOOK_GROUPS;

const ICONS: &[(&str, &str)] = &[("display", "Desk"), ("couch", "Couch"), ("car", "Away"), ("pad", "Game"), ("moon", "Moon"), ("tv", "TV"), ("home", "Home"), ("film", "Film")];
const FONTS: &[(&str, &str)] = &[("", "The look's own"), ("Inter", "Inter"), ("Noto Sans", "Noto Sans"), ("Cantarell", "Cantarell"), ("DejaVu Sans", "DejaVu Sans")];
/// A room's own text size (board 5's "Font and text: Inter · 150 %"): apps opened in the room use it (hearth_ui::ui::
/// text_size reads it); 0 = Accessibility › Text size, the same in every room.
const TEXT_SIZES: &[(f64, &str)] = &[(0.0, "Accessibility's (every room)"), (1.0, "Default"), (1.15, "Larger"), (1.3, "Large"), (1.5, "Largest")];
const SOUNDS: &[(&str, &str)] = &[("", "Sound's own choice"), ("hearth", "Hearth's"), ("freedesktop", "The system's"), ("off", "None")];
const READY: &[(&str, &str)] = &[("desk", "Desk: clock, calendar, PCs, this PC"), ("couch", "Couch: games, music, Remote Play")];

/// One walk-in rule (activities.js rule()).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rule {
    pub id: String,
    pub when: String,
    pub on: bool,
    pub days: Vec<u8>,
    pub from: String,
    pub until: String,
    pub ssid: String,
    pub which: String,
    pub out: bool,
}

fn hm(v: Option<&Value>) -> String {
    v.and_then(Value::as_str).filter(|s| time_ok(s)).unwrap_or("").to_string()
}

fn rule_of(v: &Value, i: usize) -> Option<Rule> {
    let o = v.as_object()?;
    let when = o.get("when").and_then(Value::as_str).filter(|w| RULE_KINDS.iter().any(|k| k.0 == *w))?.to_string();
    let days: Vec<u8> = o.get("days").and_then(Value::as_array).map(|l| l.iter().filter_map(Value::as_u64).filter(|d| *d <= 6).map(|d| d as u8).collect()).unwrap_or_default();
    let until = hm(o.get("until"));
    let out = o.get("out").and_then(Value::as_bool).unwrap_or(matches!(when.as_str(), "game" | "wifi" | "tv" | "power") || (when == "time" && !until.is_empty()));
    let id = o.get("id").and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_string).unwrap_or_else(|| format!("{when}{i}"));
    Some(Rule {
        id,
        on: o.get("on").and_then(Value::as_bool) == Some(true),
        days,
        from: hm(o.get("from")),
        until,
        ssid: o.get("ssid").and_then(Value::as_str).unwrap_or("").to_string(),
        which: o.get("which").and_then(Value::as_str).unwrap_or("").to_string(),
        out,
        when,
    })
}

/// A room's rules, with the 1.18 rooms' three switches (auto: controller, tv, time) read as rules when the room has
/// no rule of that kind of its own (activities.js rules()), so nothing changes for them.
pub fn rules_of(a: &Map<String, Value>) -> Vec<Rule> {
    let mut l: Vec<Rule> = a.get("rules").and_then(Value::as_array).map(|v| v.iter().enumerate().filter_map(|(i, x)| rule_of(x, i)).collect()).unwrap_or_default();
    let has = |l: &Vec<Rule>, k: &str| l.iter().any(|r| r.when == k);
    let au = a.get("auto").and_then(Value::as_object).cloned().unwrap_or_default();
    let old = |k: &str| au.get(k).and_then(Value::as_bool).unwrap_or(false);
    let old_time = hm(au.get("time"));
    if !has(&l, "controller") && old("controller") {
        l.push(Rule { id: "controller".into(), when: "controller".into(), on: true, ..Default::default() });
    }
    if !has(&l, "tv") && old("tv") {
        l.push(Rule { id: "tv".into(), when: "tv".into(), on: true, out: true, ..Default::default() });
    }
    if !has(&l, "time") && !old_time.is_empty() {
        l.push(Rule { id: "time".into(), when: "time".into(), on: true, from: old_time, ..Default::default() });
    }
    l
}

fn rule_json(r: &Rule) -> Value {
    json!({"id": r.id, "when": r.when, "on": r.on, "days": r.days, "from": r.from, "until": r.until, "ssid": r.ssid, "which": r.which, "out": r.out})
}

fn clock12(tm: &str) -> String {
    let h: u32 = tm[..2].parse().unwrap_or(0);
    let m = &tm[3..];
    format!("{}{} {}", if h % 12 == 0 { 12 } else { h % 12 }, if m == "00" { String::new() } else { format!(":{m}") }, if h < 12 { "AM" } else { "PM" })
}

/// A rule's line as desk-05 shows it ("After 7 PM on Fri and Sat", "On the Wi-Fi “Home 5G”"): activities.js ruleWords().
pub fn rule_words(r: &Rule) -> String {
    const DAY: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    let base = RULE_KINDS.iter().find(|k| k.0 == r.when).map(|k| k.1).unwrap_or("");
    match r.when.as_str() {
        "time" => {
            if r.from.is_empty() {
                return base.to_string();
            }
            let mut ds = r.days.clone();
            ds.sort();
            let lead = if ds == [1, 2, 3, 4, 5] { "Weekdays " } else if ds == [0, 6] { "Weekends " } else { "" };
            let d = if !lead.is_empty() || ds.is_empty() || ds.len() == 7 {
                String::new()
            } else {
                format!(" on {}", r.days.iter().map(|x| DAY[*x as usize]).collect::<Vec<_>>().join(if r.days.len() == 2 { " and " } else { ", " }))
            };
            let span = if r.until.is_empty() { format!("{}{}", if lead.is_empty() { "After " } else { "after " }, clock12(&r.from)) } else { format!("{} – {}", clock12(&r.from), clock12(&r.until)) };
            format!("{lead}{span}{d}")
        }
        "wifi" if !r.ssid.is_empty() => format!("On the Wi-Fi “{}”", r.ssid),
        _ => base.to_string(),
    }
}

/// Who comes through with Family only (activities.js throughList / throughWords): people by name, apps (only mentions or all).
pub fn through_of(a: &Map<String, Value>) -> Vec<Value> {
    a.get("through")
        .and_then(Value::as_array)
        .map(|l| {
            l.iter()
                .filter(|e| match e.get("kind").and_then(Value::as_str) {
                    Some("person") => e.get("name").and_then(Value::as_str).map(|n| !n.trim().is_empty()).unwrap_or(false),
                    Some("app") => e.get("id").and_then(Value::as_str).map(|n| !n.trim().is_empty()).unwrap_or(false),
                    _ => false,
                })
                .cloned()
                .collect()
        })
        .unwrap_or_default()
}

pub fn through_words(e: &Value) -> String {
    let s = |k: &str| e.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    if s("kind") == "person" {
        s("name")
    } else {
        let n = if s("name").is_empty() { s("id") } else { s("name") };
        if e.get("mentions").and_then(Value::as_bool) == Some(true) { format!("{n}: only mentions") } else { n }
    }
}

/// "Just this room" for GROUP: the room's look with that group copied from NOW (the values you have), or taken out
/// (activities.js setLookGroup()). Other groups are kept as they are.
pub fn set_look_group(look: &Map<String, Value>, group: &str, own: bool, now: &Map<String, Value>) -> Map<String, Value> {
    super::couch_custom::set_look_group(look, group, own, now)
}

/// The rooms list goes above the room's page instead of beside it from this text size up (130 %).
pub fn stack_rooms(text: f32) -> bool {
    text >= 1.29
}

/// The room's own text size (Msg::TextSize; activities.js setRoomText()): K > 0 makes "Font and text" Just this room
/// (its font starts as what you have now) with that size; 0 takes the size out (Accessibility's, every room), and the
/// group too when nothing else is left in it. Only the room changes, never desktop.json or accessibility.json.
pub fn set_room_text(look: &Map<String, Value>, k: f64, now: &Map<String, Value>) -> Map<String, Value> {
    let mut l = look.clone();
    let mut g = match look.get("text").and_then(Value::as_object) {
        Some(g) => g.clone(),
        None if k > 0.0 => set_look_group(look, "text", true, now).get("text").and_then(Value::as_object).cloned().unwrap_or_default(),
        None => return l,
    };
    if k > 0.0 {
        g.insert("textScale".into(), json!(k));
        l.insert("text".into(), Value::Object(g));
    } else {
        g.remove("textScale");
        l.insert("text".into(), Value::Object(g));
    }
    l
}

/// A room's desktop of blocks, read from blocks.json (the one block format: "b:<room>|desktop|<id>" and
/// "s:<room>|desktop"): its blocks' cells (x, y, w, h on page 0), how many blocks and how many pages.
pub fn desktop_of(blocks: &Map<String, Value>, room: &str) -> (Vec<(f32, f32, f32, f32)>, usize, usize) {
    let pre = format!("b:{room}|desktop|");
    let num = |b: &Value, k: &str, d: f64| b.get(k).and_then(Value::as_f64).unwrap_or(d);
    let mut cells = Vec::new();
    let mut n = 0;
    let mut top_page = 0usize;
    for (k, b) in blocks {
        if !k.starts_with(&pre) || !b.is_object() {
            continue;
        }
        n += 1;
        let pg = num(b, "page", 0.0).max(0.0) as usize;
        top_page = top_page.max(pg);
        if pg == 0 {
            cells.push((num(b, "x", 0.0) as f32, num(b, "y", 0.0) as f32, num(b, "w", 2.0).max(1.0) as f32, num(b, "h", 2.0).max(1.0) as f32));
        }
    }
    let pages = blocks.get(&format!("s:{room}|desktop")).and_then(|s| s.get("pages")).and_then(Value::as_u64).map(|p| p as usize).unwrap_or(1).max(top_page + 1).max(1);
    (cells, n, pages)
}

fn blocks_path() -> std::path::PathBuf {
    let cfg = std::env::var_os("XDG_CONFIG_HOME").map(std::path::PathBuf::from).unwrap_or_else(|| hearth_ui::paths::home().join(".config"));
    cfg.join("nimbus/blocks.json")
}

fn read_blocks() -> Map<String, Value> {
    std::fs::read(blocks_path()).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).and_then(|v| v.as_object().cloned()).unwrap_or_default()
}

/// The apps people can pick (desktop entries, as Mantel's AppEntries: hidden ones left out), by name.
fn desktop_apps() -> Vec<(String, String)> {
    let home = hearth_ui::paths::home();
    let data = std::env::var_os("XDG_DATA_HOME").map(std::path::PathBuf::from).unwrap_or_else(|| home.join(".local/share"));
    let dirs = [
        data.join("applications"),
        data.join("flatpak/exports/share/applications"),
        std::path::PathBuf::from("/var/lib/flatpak/exports/share/applications"),
        std::path::PathBuf::from("/usr/local/share/applications"),
        std::path::PathBuf::from("/usr/share/applications"),
    ];
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for d in dirs {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let id = e.file_name().to_string_lossy().to_string();
            if !id.ends_with(".desktop") || !seen.insert(id.clone()) {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(e.path()) else { continue };
            let mut name = String::new();
            let mut hidden = false;
            let mut in_entry = false;
            for line in text.lines() {
                let l = line.trim();
                if l.starts_with('[') {
                    in_entry = l == "[Desktop Entry]";
                    continue;
                }
                if !in_entry {
                    continue;
                }
                if let Some(v) = l.strip_prefix("Name=") {
                    if name.is_empty() {
                        name = v.trim().to_string();
                    }
                } else if l == "NoDisplay=true" || l == "Hidden=true" {
                    hidden = true;
                }
            }
            if !hidden && !name.is_empty() {
                out.push((id, name));
            }
        }
    }
    out.sort_by(|a, b| a.1.to_lowercase().cmp(&b.1.to_lowercase()));
    out
}

/// A screen as wlr-randr tells it (read live, never remembered).
#[derive(Clone, Debug, Default)]
pub struct Screen {
    pub name: String,
    pub model: String,
    pub w: u32,
    pub h: u32,
    pub scale: f64,
    /// its refresh now (Hz) and every mode it lists (w, h, Hz), largest first (Rooms, fully customizable: Resolution)
    pub r: f64,
    pub modes: Vec<(u32, u32, f64)>,
}

/// wlr-randr --json, then "#@sinks", then pactl's sinks: the screens that are on and the sound outputs.
pub fn parse_probe(out: &str) -> (Vec<Screen>, Vec<(String, String)>) {
    let (a, b) = out.split_once("#@sinks").unwrap_or((out, ""));
    let scr: Vec<Screen> = serde_json::from_str::<Value>(a.trim())
        .ok()
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter(|o| o.get("enabled").and_then(Value::as_bool).unwrap_or(true))
        .map(|o| {
            let cur = o.get("modes").and_then(Value::as_array).and_then(|m| m.iter().find(|x| x.get("current").and_then(Value::as_bool) == Some(true)).cloned()).unwrap_or(Value::Null);
            Screen {
                name: o.get("name").and_then(Value::as_str).unwrap_or("").to_string(),
                model: o.get("model").and_then(Value::as_str).unwrap_or("").to_string(),
                w: cur.get("width").and_then(Value::as_u64).unwrap_or(0) as u32,
                h: cur.get("height").and_then(Value::as_u64).unwrap_or(0) as u32,
                scale: o.get("scale").and_then(Value::as_f64).unwrap_or(1.0),
                r: cur.get("refresh").and_then(Value::as_f64).unwrap_or(60.0),
                modes: {
                    let mut m: Vec<(u32, u32, f64)> = Vec::new();
                    for x in o.get("modes").and_then(Value::as_array).cloned().unwrap_or_default() {
                        let e = (x.get("width").and_then(Value::as_u64).unwrap_or(0) as u32, x.get("height").and_then(Value::as_u64).unwrap_or(0) as u32, (x.get("refresh").and_then(Value::as_f64).unwrap_or(60.0) * 100.0).round() / 100.0);
                        if e.0 > 0 && !m.iter().any(|y| y.0 == e.0 && y.1 == e.1 && (y.2 - e.2).abs() < 0.5) { m.push(e); }
                    }
                    m.sort_by(|a, b| (b.0 * b.1).cmp(&(a.0 * a.1)).then(b.2.partial_cmp(&a.2).unwrap_or(std::cmp::Ordering::Equal)));
                    m
                },
            }
        })
        .filter(|s| !s.name.is_empty())
        .collect();
    let sinks: Vec<(String, String)> = serde_json::from_str::<Value>(b.trim())
        .ok()
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(|s| {
            let n = s.get("name").and_then(Value::as_str)?.to_string();
            let d = s.get("description").and_then(Value::as_str).filter(|d| !d.is_empty()).map(str::to_string).unwrap_or_else(|| n.clone());
            Some((n, d))
        })
        .collect();
    (scr, sinks)
}

/// "4K · text 150 %" (SetRooms.qml resWords).
pub fn res_words(s: &Screen) -> String {
    let lead = if s.w >= 3840 { "4K".to_string() } else if s.w >= 2560 { "1440p".to_string() } else if s.w >= 1920 { "1080p".to_string() } else { format!("{}×{}", s.w, s.h) };
    format!("{lead} · text {} %", (s.scale * 100.0).round() as i64)
}

/// The room's desktop drawn small from its blocks (its live picture in "Its own desktop").
struct Mini {
    cells: Vec<(f32, f32, f32, f32)>,
    tint: Color,
    bg: Color,
    line: Color,
}

impl<M> canvas::Program<M> for Mini {
    type State = ();
    fn draw(&self, _s: &(), renderer: &Renderer, _t: &Theme, bounds: Rectangle, _c: mouse::Cursor) -> Vec<Geometry> {
        let mut f = Frame::new(renderer, bounds.size());
        f.fill(&Path::rectangle(Point::ORIGIN, bounds.size()), self.bg);
        let cols = self.cells.iter().map(|c| c.0 + c.2).fold(17.0f32, f32::max);
        let rows = self.cells.iter().map(|c| c.1 + c.3).fold(9.0f32, f32::max);
        let pad = 8.0;
        let cw = (bounds.width - pad * 2.0) / cols;
        let ch = (bounds.height - pad * 2.0 - 10.0) / rows;
        for c in &self.cells {
            let at = Point::new(pad + c.0 * cw + 1.5, pad + c.1 * ch + 1.5);
            let size = Size::new((c.2 * cw - 3.0).max(2.0), (c.3 * ch - 3.0).max(2.0));
            f.fill(&Path::rectangle(at, size), Color { a: 0.22, ..Color::WHITE });
            f.stroke(&Path::rectangle(at, size), canvas::Stroke::default().with_color(self.line).with_width(1.0));
        }
        // the room's bar along the bottom, in its colour
        let bar = Size::new(bounds.width * 0.5, 5.0);
        f.fill(&Path::rectangle(Point::new((bounds.width - bar.width) / 2.0, bounds.height - 9.0), bar), self.tint);
        vec![f.into_geometry()]
    }
}

/// A small live picture of one look setting in this room (SetRooms.qml's LookSwatch): drawn from its values, never a
/// saved picture.
fn swatch<'a>(p: &hearth_ui::Pal, group: &str, v: &Map<String, Value>) -> E<'a, Msg> {
    let s = |k: &str| v.get(k).map(|x| match x { Value::String(s) => s.clone(), Value::Null => String::new(), o => o.to_string() }).unwrap_or_default();
    let (w, h) = (sz(64.0), sz(42.0));
    let glassy = |a: f32| ui::boxed(Color { a, ..Color::WHITE }, sz(7.0), Some((Color { a: 0.6, ..Color::WHITE }, 1.0)));
    let label = |x: String| -> E<'a, Msg> { container(t(x, sz(10.0), p.text)).center_x(Length::Fill).center_y(Length::Fill).into() };
    let short = |x: String, d: &str| -> String { let x = if x.is_empty() { d.to_string() } else { x }; x.chars().take(6).collect() };
    let mut bg = Pal::mix(p.panel, p.text, 0.08);
    let inner: E<'a, Msg> = match group {
        "mode" => {
            let m = s("mode");
            bg = if m == "light" { Color::from_rgb8(0xf2, 0xf2, 0xf5) } else if m == "dark" { Color::from_rgb8(0x1b, 0x1b, 0x22) } else if m == "sunset" || s("sunset") == "true" { Color::from_rgb8(0xc2, 0x5e, 0x68) } else { p.bg };
            Space::new().into()
        }
        "accent" => {
            bg = hearth_ui::theme::hex(&s("accent")).unwrap_or(p.accent);
            Space::new().into()
        }
        "look" => container(container(t(short(s("look"), "Aa"), sz(10.0), Color::WHITE)).center_x(Length::Fill).center_y(Length::Fill).style(glassy(0.28))).padding(sz(7.0)).into(),
        "glass" => {
            let clear = v.get("glassClear").and_then(Value::as_f64).unwrap_or(60.0) as f32;
            container(container(Space::new()).width(Length::Fill).height(Length::Fill).style(glassy((0.5 - clear / 200.0).max(0.08)))).padding(sz(7.0)).into()
        }
        "bar" => {
            let edge = s("barEdge");
            let strip = |vert: bool| container(Space::new()).width(if vert { Length::Fixed(6.0) } else { Length::Fill }).height(if vert { Length::Fill } else { Length::Fixed(6.0) }).style(ui::boxed(p.accent, 3.0, None));
            let e: E<'a, Msg> = match edge.as_str() {
                "top" => column![strip(false), Space::new().height(Length::Fill)].into(),
                "left" => row![strip(true), Space::new().width(Length::Fill)].into(),
                "right" => row![Space::new().width(Length::Fill), strip(true)].into(),
                _ => column![Space::new().height(Length::Fill), strip(false)].into(),
            };
            container(e).padding(3.0).into()
        }
        "dock" => {
            if s("dockMode") == "off" {
                label("off".into())
            } else {
                column![Space::new().height(Length::Fill), container(container(Space::new()).width(Length::Fixed(34.0)).height(Length::Fixed(8.0)).style(ui::boxed(Color { a: 0.75, ..Color::WHITE }, 4.0, None))).center_x(Length::Fill)]
                    .padding(4.0)
                    .into()
            }
        }
        "wallpaper" => {
            let wp = s("wallpaper");
            let path = wp.trim_start_matches("file://").to_string();
            if path.starts_with('/') && std::path::Path::new(&path).exists() {
                iced::widget::image(path).width(Length::Fill).height(Length::Fill).content_fit(iced::ContentFit::Cover).into()
            } else {
                bg = Pal::mix(p.accent, p.bg, 0.55);
                label(short(wp.trim_start_matches("builtin:").to_string(), "the look's"))
            }
        }
        "appMenu" => label(short(s("appMenu"), "menu")),
        "rightClick" => label(short(s("menuStyle"), "menu")),
        "text" => {
            let pct = v.get("textScale").and_then(Value::as_f64).map(|k| format!(" {}%", (k * 100.0).round())).unwrap_or_default();
            label(format!("{}{pct}", short(s("fontFamily"), "Aa")))
        }
        "sounds" => label(short(s("soundSet"), "♪")),
        _ => Space::new().into(),
    };
    container(inner).width(Length::Fixed(w)).height(Length::Fixed(h)).clip(true).style(ui::boxed(bg, sz(10.0), Some((p.line, 1.0)))).into()
}

#[derive(Default)]
pub struct State {
    pub file: Option<Map<String, Value>>,
    pub sel: String,
    pub naming: Option<String>,
    pub lining: Option<String>,
    pub time: String,
    /// which drop-down is open ("screen", "sink", "ready", "font", "sounds", "rule", "ask", "icon"), "" none
    pub open_dd: &'static str,
    pub adding_bar: bool,
    pub bar_find: String,
    pub adding_through: bool,
    pub person: String,
    /// a rule's time or Wi-Fi name being typed: (rule, "from" | "until" | "ssid", text)
    pub edit: Option<(usize, &'static str, String)>,
    pub sure_remove: bool,
    pub apps: Vec<(String, String)>,
    pub blocks: Map<String, Value>,
    pub screens: Vec<Screen>,
    pub sinks: Vec<(String, String)>,
    pub probed: bool,
    /// Rooms, fully customizable: the four boards' pages (couch_custom.rs)
    pub cu: super::couch_custom::Cu,
}

#[derive(Debug, Clone)]
pub enum Msg {
    /// Arrange this page's parts (Settings' sections as blocks, widgets.rs Secs; main.rs gives it to Describe it)
    Arrange(hearth_ui::describe::DMsg),
    Pick(String),
    /// One key of the picked room.
    Set(&'static str, Value),
    Name(String),
    NameDone,
    Line(String),
    LineDone,
    Time(String),
    TimeDone,
    New,
    Copy,
    Remove,
    WalkIn,
    Accent(String),
    Did(run::Output),
    /// open or close a drop-down, or the "+" lists ("bar", "through")
    Toggle(&'static str),
    BarFind(String),
    OwnPins(bool),
    Person(String),
    PersonDone,
    AddThrough(Value),
    DropThrough(usize),
    Mentions(usize),
    RuleOn(usize, bool),
    RuleEdit(usize, &'static str, String),
    RuleEditDone,
    Day(usize, u8),
    AddRule(&'static str),
    DropRule(usize),
    LookGroup(&'static str, bool),
    LookValue(&'static str, &'static str, String),
    TextSize(f64),
    /// its own desktop: "edit" (Mantel's editor on this room), "copy" (start from Desk's)
    Desk(&'static str),
    Ready(&'static str),
    DeskDid(run::Output),
    BarTv,
    RoomsOff(bool),
    Probed(run::Output),
    Personalization,
    /// Rooms, fully customizable (couch_custom.rs)
    Cu(super::couch_custom::Msg),
}

impl From<hearth_ui::describe::DMsg> for Msg {
    fn from(d: hearth_ui::describe::DMsg) -> Msg {
        Msg::Arrange(d)
    }
}

fn path() -> std::path::PathBuf {
    hearth_ui::theme::activities_json()
}

pub fn read_file() -> Map<String, Value> {
    read()
}

fn read() -> Map<String, Value> {
    std::fs::read(path()).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).and_then(|v| v.as_object().cloned()).unwrap_or_default()
}

/// One room as the page shows it (the same defaults as activities.js parse()).
#[derive(Clone, Default)]
pub struct Room {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub color: String,
    pub line: String,
    pub screen: String,
    pub sink: String,
    pub reach: String,
    pub night: bool,
    pub auto: Value,
    pub order: f64,
    /// its own bar apps (None: the same as Desk's, the taskbar's pins)
    pub pins: Option<Vec<String>>,
    pub through: Vec<Value>,
    pub rules: Vec<Rule>,
    /// "ask" (Ask first) or "tell" (Walk in and tell me)
    pub ask: String,
    pub look: Map<String, Value>,
    /// shown in Quick settings' room list
    pub quick: bool,
    pub raw: Map<String, Value>,
}

fn s_of(v: &Map<String, Value>, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or("").trim().to_string()
}

pub fn rooms(f: &Map<String, Value>) -> Vec<Room> {
    let mut out: Vec<Room> = f
        .iter()
        .filter_map(|(k, v)| Some((k.strip_prefix("act:")?.to_string(), v.as_object()?.clone())))
        .filter(|(id, _)| !id.is_empty())
        .map(|(id, a)| {
            let def = id == "default";
            let name = s_of(&a, "name");
            let color = s_of(&a, "color");
            let icon = s_of(&a, "icon");
            let line = s_of(&a, "line");
            let reach = s_of(&a, "reach");
            let ask = s_of(&a, "ask");
            Room {
                name: if !name.is_empty() { name.clone() } else if def { "Desk".into() } else { "Room".into() },
                icon: if icon.is_empty() { if def { "display".into() } else { "desktops".into() } } else { icon },
                color: if hearth_ui::theme::hex(&color).is_some() { color.to_lowercase() } else { String::new() },
                line: if line.is_empty() && def && name.is_empty() { "Mouse and keyboard".into() } else { line },
                screen: s_of(&a, "screen"),
                sink: s_of(&a, "sink"),
                reach: if ["all", "family", "none"].contains(&reach.as_str()) { reach } else { "all".into() },
                night: a.get("night").and_then(Value::as_bool).unwrap_or(false),
                auto: a.get("auto").cloned().filter(Value::is_object).unwrap_or(json!({})),
                order: a.get("order").and_then(Value::as_f64).unwrap_or(if def { -1.0 } else { 0.0 }),
                pins: a.get("pins").and_then(Value::as_array).map(|l| l.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()),
                through: through_of(&a),
                rules: rules_of(&a),
                ask: if ask == "tell" { ask } else { "ask".into() },
                look: a.get("look").and_then(Value::as_object).cloned().unwrap_or_default(),
                quick: a.get("quick").and_then(Value::as_bool) != Some(false),
                raw: a,
                id,
            }
        })
        .collect();
    if !out.iter().any(|r| r.id == "default") {
        out.push(Room { id: "default".into(), name: "Desk".into(), icon: "display".into(), line: "Mouse and keyboard".into(), reach: "all".into(), auto: json!({}), order: -1.0, ask: "ask".into(), quick: true, ..Default::default() });
    }
    out.sort_by(|a, b| a.order.partial_cmp(&b.order).unwrap_or(std::cmp::Ordering::Equal).then(a.name.cmp(&b.name)));
    out
}

fn current(f: &Map<String, Value>) -> String {
    f.get("current").and_then(Value::as_str).unwrap_or("default").to_string()
}

fn probe() -> Task<Msg> {
    Task::perform(run::spawn(vec!["sh".into(), "-c".into(), "wlr-randr --json 2>/dev/null; echo '#@sinks'; pactl -f json list sinks 2>/dev/null".into()]), Msg::Probed)
}

pub fn open(_sh: &mut Shared, st: &mut State, _page: &'static str) -> Task<Msg> {
    let f = read();
    if st.sel.is_empty() || !rooms(&f).iter().any(|r| r.id == st.sel) {
        st.sel = current(&f);
    }
    st.file = Some(f);
    st.naming = None;
    st.lining = None;
    st.blocks = read_blocks();
    if st.apps.is_empty() {
        st.apps = desktop_apps();
    }
    // HEARTH_ROOMS_VIEW (CI's pictures of the four boards): overview "", room, editor, rules, details; HEARTH_ROOMS_ROOM
    if let Ok(v) = std::env::var("HEARTH_ROOMS_VIEW") {
        st.cu.view = match v.as_str() { "room" => "room", "editor" => "editor", "rules" => "rules", "details" => "details", "every" => { st.cu.every = true; "room" } _ => "" };
    }
    if let Ok(r) = std::env::var("HEARTH_ROOMS_ROOM") { if !r.is_empty() { st.sel = r; } }
    if let Ok(r) = std::env::var("HEARTH_ROOMS_ROW") { if let Some(x) = super::couch_custom::SETTINGS.iter().find(|x| x.0 == r) { st.cu.open_row = x.0; } }
    Task::batch([probe(), super::couch_custom::probe()])
}

fn picked(st: &State) -> Option<Room> {
    let f = st.file.as_ref()?;
    let all = rooms(f);
    all.iter().find(|r| r.id == st.sel).or_else(|| all.first()).cloned()
}

/// Merges `changes` into one room's key (the room's other keys kept).
fn put(sh: &mut Shared, st: &mut State, id: &str, changes: Map<String, Value>) -> Task<Msg> {
    let f = st.file.get_or_insert_with(Map::new);
    let key = format!("act:{id}");
    let mut e = f.get(&key).and_then(Value::as_object).cloned().unwrap_or_default();
    let before = e.clone();
    for (k, v) in changes {
        e.insert(k, v);
    }
    if e == before && f.contains_key(&key) {
        return Task::none(); // unchanged: nothing written
    }
    f.insert(key.clone(), Value::Object(e.clone()));
    let mut ch = Map::new();
    ch.insert(key, Value::Object(e));
    Task::perform(run::spawn(sh.json_cmd(&path(), Value::Object(ch))), Msg::Did)
}

fn set1(sh: &mut Shared, st: &mut State, k: &str, v: Value) -> Task<Msg> {
    match picked(st) {
        Some(r) => {
            let mut ch = Map::new();
            ch.insert(k.to_string(), v);
            put(sh, st, &r.id, ch)
        }
        None => Task::none(),
    }
}

fn set_rules(sh: &mut Shared, st: &mut State, l: Vec<Rule>) -> Task<Msg> {
    set1(sh, st, "rules", Value::Array(l.iter().map(rule_json).collect()))
}

fn new_id() -> String {
    let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    format!("a{n:x}")
}

fn time_ok(tm: &str) -> bool {
    tm.len() == 5
        && tm.as_bytes()[2] == b':'
        && tm[..2].parse::<u32>().map(|h| h < 24).unwrap_or(false)
        && tm[3..].parse::<u32>().map(|m| m < 60).unwrap_or(false)
}

fn app_name(st: &State, id: &str) -> String {
    st.apps.iter().find(|a| a.0 == id).map(|a| a.1.clone()).unwrap_or_else(|| id.trim_end_matches(".desktop").to_string())
}

/// The taskbar's pins (what "Same as Desk" shows): desktop.json's pins, as Mantel's DeskState.
fn desk_pins(sh: &Shared) -> Vec<String> {
    sh.desktop.get("pins").and_then(Value::as_array).map(|l| l.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default()
}

/// What a look group is in this room: its own values ("Just this room"), or every room's (desktop.json).
fn look_vals(sh: &Shared, r: &Room, group: &str) -> (bool, Map<String, Value>) {
    let keys = LOOK_GROUPS.iter().find(|g| g.0 == group).map(|g| g.2).unwrap_or(&[]);
    let own = r.look.get(group).and_then(Value::as_object);
    let mut o = Map::new();
    for k in keys {
        if let Some(v) = own.and_then(|m| m.get(*k)).or_else(|| sh.desktop.get(*k)) {
            o.insert(k.to_string(), v.clone());
        }
    }
    (own.is_some(), o)
}

fn look_words(sh: &Shared, r: &Room, group: &str) -> String {
    let (own, v) = look_vals(sh, r, group);
    if group == "text" {
        let font = v.get("fontFamily").and_then(Value::as_str).filter(|f| !f.is_empty()).unwrap_or("the look's font").to_string();
        let size = v.get("textScale").and_then(Value::as_f64).map(|k| format!("{} %", (k * 100.0).round())).unwrap_or_else(|| "Accessibility's text size".into());
        return format!("{}{font} · {size}", if own { "Just this room: " } else { "Every room: " });
    }
    let keys = LOOK_GROUPS.iter().find(|g| g.0 == group).map(|g| g.2).unwrap_or(&[]);
    let first = keys.iter().filter_map(|k| v.get(*k)).find(|x| !matches!(x, Value::Null | Value::Bool(false)) && x.as_str() != Some("")).map(|x| match x {
        Value::String(s) => s.clone(),
        o => o.to_string(),
    });
    format!("{}{}", if own { "Just this room: " } else { "Every room: " }, first.unwrap_or_else(|| "the look's own".into()))
}

pub fn update(sh: &mut Shared, st: &mut State, m: Msg) -> Task<Msg> {
    match m {
        Msg::Arrange(_) => return Task::none(),
        Msg::Cu(c) => return super::couch_custom::update(sh, st, c),
        Msg::Pick(id) => {
            st.sel = id;
            st.naming = None;
            st.lining = None;
            st.sure_remove = false;
            st.open_dd = "";
            st.edit = None;
        }
        Msg::Set(k, v) => {
            st.open_dd = "";
            return set1(sh, st, k, v);
        }
        Msg::Name(s) => st.naming = Some(s),
        Msg::NameDone => {
            if let (Some(n), Some(r)) = (st.naming.take(), picked(st)) {
                if !n.trim().is_empty() {
                    let mut ch = Map::new();
                    ch.insert("name".into(), json!(n.trim()));
                    return put(sh, st, &r.id, ch);
                }
            }
        }
        Msg::Line(s) => st.lining = Some(s),
        Msg::LineDone => {
            if let Some(n) = st.lining.take() {
                return set1(sh, st, "line", json!(n.trim()));
            }
        }
        Msg::Time(s) => st.time = s,
        Msg::TimeDone => {
            let tm = st.time.trim().to_string();
            if !time_ok(&tm) {
                sh.error = "Type a time like 21:00".into();
            } else if let Some(r) = picked(st) {
                let mut a = r.auto.as_object().cloned().unwrap_or_default();
                a.insert("time".into(), json!(tm));
                let mut ch = Map::new();
                ch.insert("auto".into(), Value::Object(a));
                sh.error.clear();
                return put(sh, st, &r.id, ch);
            }
        }
        Msg::New => {
            let all = rooms(st.file.as_ref().unwrap_or(&Map::new()));
            let taken: Vec<String> = all.iter().map(|r| r.name.to_lowercase()).collect();
            let (n, i, l, c) = PRESETS.iter().find(|p| !taken.contains(&p.0.to_lowercase())).copied().unwrap_or(("Room", "desktops", "", ""));
            let name = if taken.contains(&n.to_lowercase()) { format!("Room {}", all.len() + 1) } else { n.to_string() };
            let order = all.iter().map(|r| r.order).fold(0.0, f64::max) + 1.0;
            let id = new_id();
            st.sel = id.clone();
            let ch = json!({"name": name, "icon": i, "line": l, "color": c, "wallpaper": "", "order": order}).as_object().cloned().unwrap_or_default();
            return put(sh, st, &id, ch);
        }
        Msg::Copy => {
            if let Some(r) = picked(st) {
                let all = rooms(st.file.as_ref().unwrap_or(&Map::new()));
                let mut ch = r.raw.clone();
                ch.insert("name".into(), json!(format!("{} copy", r.name)));
                ch.insert("auto".into(), json!({"controller": false, "tv": false, "time": ""}));
                // a copy's rules are all off until you turn them on (red flag 9: nothing walks you in by itself)
                ch.insert("rules".into(), Value::Array(r.rules.iter().map(|x| rule_json(&Rule { on: false, ..x.clone() })).collect()));
                ch.insert("order".into(), json!(all.iter().map(|x| x.order).fold(0.0, f64::max) + 1.0));
                ch.remove("pins");
                let id = new_id();
                st.sel = id.clone();
                return put(sh, st, &id, ch);
            }
        }
        Msg::Remove => {
            if let Some(r) = picked(st).filter(|r| r.id != "default") {
                // Remove Couch…: it asks once more (desk-05)
                if !st.sure_remove {
                    st.sure_remove = true;
                    return Task::none();
                }
                st.sure_remove = false;
                let f = st.file.get_or_insert_with(Map::new);
                f.remove(&format!("act:{}", r.id));
                st.sel = "default".into();
                let mut ch = Map::new();
                ch.insert(format!("act:{}", r.id), Value::Null);
                if current(f) == r.id {
                    ch.insert("current".into(), json!("default"));
                    run::detached(&["hearth-mantel-ipc", "call", "activities", "switchTo", "default"]);
                }
                return Task::perform(run::spawn(sh.json_cmd(&path(), Value::Object(ch))), Msg::Did);
            }
        }
        Msg::WalkIn => {
            if let Some(r) = picked(st) {
                // Mantel switches (its windows, its apps, sound…) and writes "current" itself.
                run::detached(&["hearth-mantel-ipc", "call", "activities", "switchTo", &r.id]);
                if let Some(f) = st.file.as_mut() {
                    f.insert("current".into(), json!(r.id));
                }
            }
        }
        Msg::Accent(v) => {
            if sh.d_str("roomAccent") != v {
                return Task::perform(run::spawn(sh.desktop_cmd(json!({ "roomAccent": v }))), Msg::Did);
            }
        }
        Msg::Did(o) => {
            sh.result("Couldn't save that", &o);
            st.file = Some(read());
        }
        Msg::Toggle(w) => match w {
            "bar" => {
                st.adding_bar = !st.adding_bar;
                // + on Desk's apps: the room starts its own from them
                if st.adding_bar && picked(st).map(|r| r.pins.is_none()).unwrap_or(false) {
                    let pins = desk_pins(sh);
                    return set1(sh, st, "pins", json!(pins));
                }
            }
            "through" => st.adding_through = !st.adding_through,
            "remove" => st.sure_remove = false,
            _ => st.open_dd = if st.open_dd == w { "" } else { w },
        },
        Msg::BarFind(s) => st.bar_find = s,
        Msg::OwnPins(on) => {
            if !on {
                st.adding_bar = false;
            }
            let v = if on { json!(desk_pins(sh)) } else { Value::Null };
            return set1(sh, st, "pins", v);
        }
        Msg::Person(s) => st.person = s,
        Msg::PersonDone => {
            let n = st.person.trim().to_string();
            if !n.is_empty() {
                st.person.clear();
                return update(sh, st, Msg::AddThrough(json!({"kind": "person", "name": n})));
            }
        }
        Msg::AddThrough(e) => {
            if let Some(r) = picked(st) {
                let who = |x: &Value| x.get("name").or_else(|| x.get("id")).and_then(Value::as_str).unwrap_or("").to_lowercase();
                if r.through.iter().any(|x| x.get("kind") == e.get("kind") && who(x) == who(&e)) {
                    return Task::none();
                }
                let mut l = r.through.clone();
                l.push(e);
                return set1(sh, st, "through", Value::Array(l));
            }
        }
        Msg::DropThrough(i) => {
            if let Some(r) = picked(st) {
                let l: Vec<Value> = r.through.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, x)| x.clone()).collect();
                return set1(sh, st, "through", Value::Array(l));
            }
        }
        Msg::Mentions(i) => {
            if let Some(r) = picked(st) {
                let mut l = r.through.clone();
                if let Some(e) = l.get_mut(i).and_then(Value::as_object_mut).filter(|e| e.get("kind").and_then(Value::as_str) == Some("app")) {
                    let m = e.get("mentions").and_then(Value::as_bool) == Some(true);
                    e.insert("mentions".into(), json!(!m));
                }
                return set1(sh, st, "through", Value::Array(l));
            }
        }
        Msg::RuleOn(i, on) => {
            if let Some(r) = picked(st) {
                let mut l = r.rules.clone();
                if let Some(x) = l.get_mut(i) {
                    x.on = on;
                }
                return set_rules(sh, st, l);
            }
        }
        Msg::RuleEdit(i, which, s) => st.edit = Some((i, which, s)),
        Msg::RuleEditDone => {
            if let (Some((i, which, s)), Some(r)) = (st.edit.take(), picked(st)) {
                let v = s.trim().to_string();
                let mut l = r.rules.clone();
                let Some(x) = l.get_mut(i) else { return Task::none() };
                match which {
                    "ssid" => x.ssid = v,
                    _ => {
                        if !v.is_empty() && !time_ok(&v) {
                            sh.error = "Type a time like 19:00".into();
                            return Task::none();
                        }
                        sh.error.clear();
                        if which == "from" {
                            x.from = v;
                        } else {
                            x.until = v;
                        }
                    }
                }
                return set_rules(sh, st, l);
            }
        }
        Msg::Day(i, d) => {
            if let Some(r) = picked(st) {
                let mut l = r.rules.clone();
                if let Some(x) = l.get_mut(i) {
                    if x.days.contains(&d) {
                        x.days.retain(|y| *y != d);
                    } else {
                        x.days.push(d);
                        x.days.sort();
                    }
                }
                return set_rules(sh, st, l);
            }
        }
        Msg::AddRule(kind) => {
            st.open_dd = "";
            if let Some(r) = picked(st) {
                let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
                let mut x = Rule { id: format!("{kind}{n:x}"), when: kind.to_string(), on: false, out: matches!(kind, "game" | "wifi" | "tv" | "power"), ..Default::default() };
                if kind == "time" {
                    x.from = "19:00".into();
                }
                let mut l = r.rules.clone();
                l.push(x);
                return set_rules(sh, st, l);
            }
        }
        Msg::DropRule(i) => {
            if let Some(r) = picked(st) {
                let l: Vec<Rule> = r.rules.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, x)| x.clone()).collect();
                return set_rules(sh, st, l);
            }
        }
        Msg::LookGroup(group, own) => {
            if let Some(r) = picked(st) {
                let l = set_look_group(&r.look, group, own, &sh.desktop);
                return set1(sh, st, "look", Value::Object(l));
            }
        }
        Msg::LookValue(group, key, v) => {
            st.open_dd = "";
            if let Some(r) = picked(st) {
                if let Some(g) = r.look.get(group).and_then(Value::as_object) {
                    // Just this room: kept in the room (never in desktop.json)
                    let mut g = g.clone();
                    g.insert(key.into(), json!(v));
                    let mut l = r.look.clone();
                    l.insert(group.into(), Value::Object(g));
                    return set1(sh, st, "look", Value::Object(l));
                }
                // Every room: the one setting everywhere (red flag 9: only what you picked)
                let mut ch = Map::new();
                ch.insert(key.into(), json!(v));
                return Task::perform(run::spawn(sh.desktop_cmd(Value::Object(ch))), Msg::Did);
            }
        }
        Msg::TextSize(k) => {
            st.open_dd = "";
            if let Some(r) = picked(st) {
                let l = set_room_text(&r.look, k, &sh.desktop);
                if l != r.look {
                    return set1(sh, st, "look", Value::Object(l));
                }
            }
        }
        Msg::Desk(what) => {
            if let Some(r) = picked(st) {
                let cmd: Vec<String> = match what {
                    "edit" => vec!["hearth-mantel-ipc".into(), "call".into(), "blocks".into(), "editRoom".into(), r.id.clone()],
                    _ => vec!["hearth-mantel-ipc".into(), "call".into(), "blocks".into(), "copy".into(), "default".into(), r.id.clone()],
                };
                return Task::perform(run::spawn(cmd), Msg::DeskDid);
            }
        }
        Msg::Ready(name) => {
            st.open_dd = "";
            if let Some(r) = picked(st) {
                return Task::perform(run::spawn(vec!["hearth-mantel-ipc".into(), "call".into(), "blocks".into(), "ready".into(), r.id.clone(), name.into()]), Msg::DeskDid);
            }
        }
        Msg::DeskDid(o) => {
            sh.result("Mantel didn't answer (the desktop's blocks change in Mantel, so sign in to the desktop first)", &o);
            st.blocks = read_blocks();
        }
        Msg::BarTv => {
            let v = if sh.d_str("barTv") == "big" { "" } else { "big" };
            return Task::perform(run::spawn(sh.desktop_cmd(json!({ "barTv": v }))), Msg::Did);
        }
        Msg::RoomsOff(on) => return Task::perform(run::spawn(sh.desktop_cmd(json!({ "roomsOff": on }))), Msg::Did),
        Msg::Probed(o) => {
            let (s, k) = parse_probe(&o.out);
            st.screens = s;
            st.sinks = k;
            st.probed = true;
        }
        Msg::Personalization => sh.go("appearance"),
    }
    Task::none()
}

fn color_of(p: &hearth_ui::Pal, r: &Room) -> iced::Color {
    hearth_ui::theme::hex(&r.color).unwrap_or(p.accent)
}

fn glyph_for(icon: &str) -> G {
    match icon {
        "couch" | "tv" => G::Display,
        "car" => G::Rocket,
        "pad" => G::Pad,
        "moon" => G::Moon,
        "home" => G::Home,
        "film" => G::Play,
        _ => G::Display,
    }
}

fn choice<'a>(p: &hearth_ui::Pal, cur: &str, items: &[(&str, &str)], on: impl Fn(String) -> Msg) -> E<'a, Msg> {
    seg_flat(p, items.iter().map(|(v, l)| (l.to_string(), *v == cur, Some(on(v.to_string())))).collect())
}

/// A chip with its words and a small button after them (− or ×), both reachable with a controller (pill).
fn chip<'a>(p: &hearth_ui::Pal, words: String, mark: &str, press: Option<Msg>, mark_msg: Msg) -> E<'a, Msg> {
    let pp = *p;
    let w: E<'a, Msg> = match press {
        Some(m) => pill(&pp, words, false, Some(m)),
        None => container(t(words, sz(15.0), pp.text)).padding([sz(4.0), sz(6.0)]).into(),
    };
    container(row![w, pill(&pp, mark.to_string(), false, Some(mark_msg))].spacing(6.0).align_y(iced::Center))
        .padding([sz(6.0), sz(12.0)])
        .style(ui::boxed(Pal::a(pp.text, 0.08), sz(23.0), Some((pp.line, 1.0))))
        .into()
}

pub fn view<'a>(a: &'a App, page: &'static str) -> Option<Element<'a, Msg>> {
    if !PAGES.contains(&page) {
        return None;
    }
    // Rooms, fully customizable: the overview, a room's settings, the editor and switching by itself (couch_custom.rs);
    // this page below is the room's details (its bar apps, who comes through, picture and sound, desktop, look)
    if let Some(e) = super::couch_custom::view(a) {
        return Some(e);
    }
    let p = a.sh.p;
    let st = &a.couch;
    let empty = Map::new();
    let f = st.file.as_ref().unwrap_or(&empty);
    let all = rooms(f);
    let here = current(f);
    let r = picked(st).unwrap_or_default();
    let mut col = crate::widgets::Secs::on(a, 0).spacing(10.0);
    if !a.sh.error.is_empty() {
        col = col.push(note(&p, a.sh.error.clone(), true));
    }

    // ---- your rooms (left) and the one picked (right)
    let mut list = Column::new().spacing(4.0).width(Length::Fixed(sz(230.0)));
    list = list.push(t("HEARTH › ROOMS", sz(13.0), p.muted));
    for x in &all {
        let on = x.id == r.id;
        let c = color_of(&p, x);
        let line = row![
            container(Space::new().width(Length::Fixed(sz(12.0))).height(Length::Fixed(sz(12.0)))).style(ui::boxed(c, sz(6.0), None)),
            ui::glyph(glyph_for(&x.icon), p.text, 16.0, 1.8),
            if on { tb(x.name.clone(), sz(16.0), p.text) } else { t(x.name.clone(), sz(16.0), p.text) },
            Space::new().width(Length::Fill),
            t(if x.id == here { "here" } else { "" }, sz(12.0), p.muted)
        ]
        .spacing(10.0)
        .align_y(iced::Center);
        let bg = if on { hearth_ui::Pal::mix(p.panel, c, 0.22) } else { iced::Color::TRANSPARENT };
        let item = container(line).padding([sz(10.0), sz(14.0)]).width(Length::Fill).style(ui::boxed(bg, p.r(12.0), None));
        list = list.push(mouse_area(item).on_press(Msg::Pick(x.id.clone())).interaction(mouse::Interaction::Pointer));
    }
    list = list.push(pill(&p, "+ New room", false, Some(Msg::New)));
    list = list.push(Space::new().height(Length::Fixed(sz(14.0))));
    let off = a.sh.d_bool("roomsOff", false);
    list = list.push(t("Turn rooms off: one desktop for everything, as before", sz(13.0), p.muted));
    list = list.push(switch(&p, off, Some(Msg::RoomsOff(!off))));

    let mut right = Column::new().spacing(8.0).width(Length::Fill);
    let name: E<'a, Msg> = match &st.naming {
        Some(n) => text_input("Room name", n).on_input(Msg::Name).on_submit(Msg::NameDone).style(hearth_ui::ui::field_style(p)).size(sz(28.0)).width(Length::Fixed(sz(360.0))).into(),
        None => mouse_area(tb(r.name.clone(), sz(44.0), p.text)).on_press(Msg::Name(r.name.clone())).interaction(mouse::Interaction::Text).into(),
    };
    let line_el: E<'a, Msg> = match &st.lining {
        Some(n) => text_input("TV · controller", n).on_input(Msg::Line).on_submit(Msg::LineDone).style(hearth_ui::ui::field_style(p)).size(sz(17.0)).width(Length::Fixed(sz(360.0))).into(),
        None => mouse_area(t(if r.line.is_empty() { "Add a line under its name".to_string() } else { r.line.clone() }, sz(17.0), p.muted)).on_press(Msg::Line(r.line.clone())).interaction(mouse::Interaction::Text).into(),
    };
    let mut dots = Row::new().spacing(10.0).align_y(iced::Center);
    for c in std::iter::once("").chain(COLORS.iter().copied()) {
        let on = r.color == c;
        let fill = hearth_ui::theme::hex(c).unwrap_or(p.accent);
        let d = sz(if on { 40.0 } else { 34.0 });
        let dot = container(if c.is_empty() { tb("A", sz(13.0), p.ink) } else { t("", sz(1.0), p.text) })
            .center_x(Length::Fixed(d))
            .center_y(Length::Fixed(d))
            .style(ui::boxed(fill, d / 2.0, if on { Some((p.text, 3.0)) } else { None }));
        dots = dots.push(mouse_area(dot).on_press(Msg::Set("color", json!(c))).interaction(mouse::Interaction::Pointer));
    }
    right = right.push(row![ui::glyph(glyph_for(&r.icon), p.text, 52.0, 1.6), column![name, line_el].spacing(2.0).width(Length::Fill), dots].spacing(16.0).align_y(iced::alignment::Vertical::Top));

    let opens: Vec<String> = r.raw.get("opens").and_then(Value::as_array).map(|l| l.iter().filter_map(|x| x.as_str().map(|s| app_name(st, s))).collect()).unwrap_or_default();
    let opens_sub = if opens.is_empty() { "Nothing: the room's windows are as you left them".to_string() } else { opens.join(", ") };
    right = right.push(srow(&p, G::Pad, "Opens when you walk in", opens_sub, t("Pick them in Mantel's Settings › Rooms", sz(14.0), p.muted).into()));
    let power = r.raw.get("power").and_then(Value::as_str).filter(|v| ["power-saver", "balanced", "performance"].contains(v)).unwrap_or("");
    let power_sub = match power {
        "power-saver" => "Quiet while you're here",
        "balanced" => "Balanced while you're here",
        "performance" => "Performance while you're here",
        _ => "As it is: this room doesn't change it",
    };
    right = right.push(srow(&p, G::Power, "Fan and power", power_sub, choice(&p, power, &[("", "As it is"), ("power-saver", "Quiet"), ("balanced", "Balanced"), ("performance", "Performance")], |v| Msg::Set("power", json!(v)))));

    // ---- Its own desktop: its live picture, Edit this desktop, Start from Desk's, Ready-made ›, "5 blocks · 1 page"
    right = right.push(head(&p, "Its own desktop"));
    let (cells, nb, np) = desktop_of(&st.blocks, &r.id);
    let mini = canvas::Canvas::new(Mini { cells, tint: color_of(&p, &r), bg: Pal::mix(p.bg, color_of(&p, &r), 0.18), line: Pal::a(p.text, 0.35) }).width(Length::Fixed(sz(300.0))).height(Length::Fixed(sz(169.0)));
    let mut dbtn = Column::new().spacing(8.0).push(button(&p, "Edit this desktop", ui::Kind::Primary, Some(Msg::Desk("edit"))));
    if r.id != "default" {
        dbtn = dbtn.push(button(&p, "Start from Desk's", ui::Kind::Normal, Some(Msg::Desk("copy"))));
    }
    // Ready-made ›: its two desktops as pills (a drop-down was squeezed in this column: pictures, Dec 12)
    let mut ready = Row::new().spacing(8.0).align_y(iced::Center).push(t("Ready-made ›", sz(14.0), p.muted));
    for &(v, l) in READY {
        ready = ready.push(pill(&p, l.split(':').next().unwrap_or(l).to_string(), false, Some(Msg::Ready(v))));
    }
    dbtn = dbtn.push(ready.wrap());
    dbtn = dbtn.push(t(format!("{nb} {} · {np} {}", if nb == 1 { "block" } else { "blocks" }, if np == 1 { "page" } else { "pages" }), sz(13.0), p.muted));
    right = right.push(card(&p, row![mini, dbtn].spacing(18.0).align_y(iced::alignment::Vertical::Top)));

    // ---- Bar and dock: its apps as chips with +, Its own apps / Same as Desk, Bigger icons on the TV
    right = right.push(head(&p, "Bar and dock"));
    let own_pins = r.pins.is_some();
    let bar_apps = r.pins.clone().unwrap_or_else(|| desk_pins(&a.sh));
    let mut chips = Row::new().spacing(10.0).align_y(iced::Center);
    for id in &bar_apps {
        let rest: Vec<String> = bar_apps.iter().filter(|x| *x != id).cloned().collect();
        chips = chips.push(if own_pins { chip(&p, app_name(st, id), "−", None, Msg::Set("pins", json!(rest))) } else { container(t(app_name(st, id), sz(15.0), p.text)).padding([sz(10.0), sz(14.0)]).style(ui::boxed(Pal::a(p.text, 0.08), sz(23.0), Some((p.line, 1.0)))).into() });
    }
    chips = chips.push(pill(&p, "+", false, Some(Msg::Toggle("bar"))));
    let mut bar = Column::new().spacing(10.0).push(chips.wrap());
    if st.adding_bar {
        let q = st.bar_find.to_lowercase();
        let mut found = Row::new().spacing(8.0);
        for (id, n) in st.apps.iter().filter(|(id, n)| !bar_apps.contains(id) && (q.is_empty() || n.to_lowercase().contains(&q))).take(24) {
            let mut l = bar_apps.clone();
            l.push(id.clone());
            found = found.push(pill(&p, format!("+ {n}"), false, Some(Msg::Set("pins", json!(l)))));
        }
        bar = bar.push(field(&p, "Find an app", &st.bar_find, Msg::BarFind)).push(found.wrap());
    }
    let tv_big = a.sh.d_str("barTv") == "big";
    bar = bar.push(
        row![
            pill(&p, "Its own apps", own_pins, Some(Msg::OwnPins(true))),
            pill(&p, "Same as Desk", !own_pins, Some(Msg::OwnPins(false))),
            Space::new().width(Length::Fill),
            pill(&p, format!("Bigger icons on the TV: {}", if tv_big { "on" } else { "off" }), false, Some(Msg::BarTv))
        ]
        .spacing(10.0)
        .align_y(iced::Center),
    );
    right = right.push(card(&p, bar));

    // ---- Who can reach you: Family only lets its people and apps through; everything else waits
    right = right.push(head(&p, "Who can reach you"));
    let (reach_t, reach_sub) = match r.reach.as_str() {
        "family" => ("Family only", "everything else waits ›"),
        "none" => ("Nobody", "everything else waits ›"),
        _ => ("Everyone", "Everything comes through"),
    };
    let mut reach = Column::new().spacing(10.0).push(srow(&p, G::Bell, reach_t, reach_sub, choice(&p, &r.reach, &[("all", "Everyone"), ("family", "Family only"), ("none", "Nobody")], |v| Msg::Set("reach", json!(v)))));
    if r.reach == "family" {
        let mut th = Row::new().spacing(10.0).align_y(iced::Center);
        for (i, e) in r.through.iter().enumerate() {
            let app = e.get("kind").and_then(Value::as_str) == Some("app");
            th = th.push(chip(&p, through_words(e), "×", if app { Some(Msg::Mentions(i)) } else { None }, Msg::DropThrough(i)));
        }
        th = th.push(pill(&p, "+ Person or app", false, Some(Msg::Toggle("through"))));
        reach = reach.push(th.wrap());
        if st.adding_through {
            reach = reach.push(row![field(&p, "A person's name, as their messages show it (Mom)", &st.person, Msg::Person).on_submit(Msg::PersonDone), button(&p, "Add person", ui::Kind::Normal, Some(Msg::PersonDone))].spacing(10.0).align_y(iced::Center));
            reach = reach.push(t("Or an app:", sz(13.0), p.muted));
            let mut ap = Row::new().spacing(8.0);
            for n in std::iter::once("Hearth Helper".to_string()).chain(st.apps.iter().map(|x| x.1.clone())).take(30) {
                ap = ap.push(pill(&p, format!("+ {n}"), false, Some(Msg::AddThrough(json!({"kind": "app", "id": n, "name": n, "mentions": false})))));
            }
            reach = reach.push(ap.wrap());
        }
    }
    reach = reach.push(t(format!("Hearth's own warnings always come through\nWhen you leave {}: “N waited for you” in the notification center", r.name), sz(13.0), p.muted));
    right = right.push(card(&p, reach));

    // ---- Picture and sound: the screen it sends its picture to (read live), its sound, night light
    right = right.push(head(&p, "Picture and sound"));
    let scr = if r.screen.is_empty() { st.screens.first() } else { st.screens.iter().find(|s| s.name == r.screen) };
    let (scr_t, scr_sub, scr_chip, scr_k) = match scr {
        Some(s) => (
            format!("{} ({})", if s.model.is_empty() { s.name.clone() } else { s.model.clone() }, s.name),
            format!("{} · {}", res_words(s), if r.screen.is_empty() { "as it is" } else { "the TV's own picture mode" }),
            "connected now",
            "ok",
        ),
        None if !st.probed => (if r.screen.is_empty() { "This PC's main screen".to_string() } else { r.screen.clone() }, "Checking…".to_string(), "checking", "off"),
        None => (if r.screen.is_empty() { "This PC's main screen".to_string() } else { r.screen.clone() }, "Not connected now: the main screen is used until it is".to_string(), "not connected", "warn"),
    };
    let mut pic = Column::new().spacing(6.0).push(srow(&p, G::Display, scr_t, scr_sub, chipk(&p, scr_chip, scr_k)));
    let mut scr_opts = vec![("As it is".to_string(), r.screen.is_empty(), Msg::Set("screen", json!("")))];
    for s in &st.screens {
        scr_opts.push((format!("{} ({})", if s.model.is_empty() { &s.name } else { &s.model }, s.name), r.screen == s.name, Msg::Set("screen", json!(s.name))));
    }
    let scr_cur = if r.screen.is_empty() { "As it is".to_string() } else { r.screen.clone() };
    pic = pic.push(dropdown(&p, G::Display, "Picture goes to", if r.screen.is_empty() { "This PC's main screen, as it is" } else { "Sends its picture there while you're here" }, scr_cur, st.open_dd == "screen", Msg::Toggle("screen"), scr_opts));
    let sink_name = st.sinks.iter().find(|s| s.0 == r.sink).map(|s| s.1.clone()).unwrap_or_else(|| if r.sink.is_empty() { String::new() } else { format!("{} (not connected now)", r.sink) });
    let left_vol = r.raw.get("vol").and_then(Value::as_f64);
    let sink_sub = if r.sink.is_empty() { "Where it is now, at the PC's volume".to_string() } else { format!("volume as you left it{}", left_vol.map(|v| format!(": {} %", (v * 100.0).round() as i64)).unwrap_or_else(|| " (set once you've been here)".into())) };
    let mut sink_opts = vec![("Where it is now".to_string(), r.sink.is_empty(), Msg::Set("sink", json!("")))];
    for (n, d) in &st.sinks {
        sink_opts.push((d.clone(), r.sink == *n, Msg::Set("sink", json!(n))));
    }
    pic = pic.push(dropdown(&p, G::Sound, if r.sink.is_empty() { "Sound goes to".to_string() } else { format!("Sound to {sink_name}") }, sink_sub, if r.sink.is_empty() { "Where it is now".to_string() } else { sink_name.clone() }, st.open_dd == "sink", Msg::Toggle("sink"), sink_opts));
    let from = a.sh.d_str("nightFrom");
    pic = pic.push(srow(&p, G::Moon, "Night light here", format!("from {} while you're here (your times in Display › Night light)", if from.is_empty() { "21:00".to_string() } else { from }), switch(&p, r.night, Some(Msg::Set("night", json!(!r.night))))));
    right = right.push(card(&p, pic));

    // ---- Walks you in when: each rule a switch (off until you turn it on), + Add a rule, When one matches
    right = right.push(head(&p, "Walks you in when"));
    let mut wk = Column::new().spacing(6.0);
    for (i, x) in r.rules.iter().enumerate() {
        let g = match x.when.as_str() {
            "controller" => G::Pad,
            "tv" => G::Display,
            "game" => G::Play,
            "time" => G::Clock,
            "wifi" => G::Wifi,
            _ => G::Power,
        };
        let sub = match x.when.as_str() {
            "controller" => "Any controller".to_string(),
            "tv" => if r.screen.is_empty() { "Any screen that comes on (pick one in Picture goes to)".to_string() } else { format!("{}{}", r.screen, if r.line.is_empty() { String::new() } else { format!(" · {}", r.line) }) },
            "game" => "walks out when you're done".to_string(),
            "wifi" => "where you are, with no GPS".to_string(),
            "power" => "walks out when it's unplugged".to_string(),
            _ if !x.until.is_empty() => format!("walks out at {}", clock12(&x.until)),
            _ => String::new(),
        };
        let tv_on = x.when == "tv" && !r.screen.is_empty() && st.screens.iter().any(|s| s.name == r.screen);
        let ctl: E<'a, Msg> = if tv_on { row![chipk(&p, "TV is on", "ok"), switch(&p, x.on, Some(Msg::RuleOn(i, !x.on)))].spacing(10.0).align_y(iced::Center).into() } else { switch(&p, x.on, Some(Msg::RuleOn(i, !x.on))) };
        wk = wk.push(srow(&p, g, rule_words(x), sub, ctl));
        if x.when == "time" || x.when == "wifi" {
            let val = |which: &'static str, now: &str| -> String { match &st.edit { Some((j, w, s)) if *j == i && *w == which => s.clone(), _ => now.to_string() } };
            let mut ed = Row::new().spacing(8.0).align_y(iced::Center).push(Space::new().width(Length::Fixed(sz(48.0))));
            if x.when == "time" {
                ed = ed
                    .push(field(&p, "19:00", &val("from", &x.from), move |s| Msg::RuleEdit(i, "from", s)).on_submit(Msg::RuleEditDone).width(Length::Fixed(sz(84.0))))
                    .push(t("until", sz(14.0), p.muted))
                    .push(field(&p, "(stay)", &val("until", &x.until), move |s| Msg::RuleEdit(i, "until", s)).on_submit(Msg::RuleEditDone).width(Length::Fixed(sz(84.0))));
                for (d, l) in ["S", "M", "T", "W", "T", "F", "S"].iter().enumerate() {
                    ed = ed.push(pill(&p, *l, x.days.contains(&(d as u8)), Some(Msg::Day(i, d as u8))));
                }
            } else {
                ed = ed.push(field(&p, "The Wi-Fi's name", &val("ssid", &x.ssid), move |s| Msg::RuleEdit(i, "ssid", s)).on_submit(Msg::RuleEditDone).width(Length::Fixed(sz(240.0))));
            }
            ed = ed.push(pill(&p, "Take this rule out", false, Some(Msg::DropRule(i))));
            wk = wk.push(ed.wrap());
        }
    }
    wk = wk.push(dropdown(&p, G::Plus, "+ Add a rule", "Each one is off until you turn it on", "Pick one", st.open_dd == "rule", Msg::Toggle("rule"), RULE_KINDS.iter().map(|(k, l)| (l.to_string(), false, Msg::AddRule(*k))).collect()));
    wk = wk.push(dropdown(
        &p,
        G::Bell,
        "When one matches",
        "Ask first, or Walk in and tell me (with Undo in the bar). It walks you out to the room you came from when the rule stops.",
        if r.ask == "tell" { "Walk in and tell me" } else { "Ask first" },
        st.open_dd == "ask",
        Msg::Toggle("ask"),
        vec![("Ask first".to_string(), r.ask != "tell", Msg::Set("ask", json!("ask"))), ("Walk in and tell me".to_string(), r.ask == "tell", Msg::Set("ask", json!("tell")))],
    ));
    right = right.push(card(&p, wk));

    // ---- Its own look: each one Same in every room (the default) or Just this room, with a live preview
    right = right.push(head(&p, "Its own look"));
    let mut lk = Column::new().spacing(6.0).push(t("Each one: Same in every room, or Just this room (it starts as what you have now). Walking in changes the look with a ripple of glass; with Reduce motion, a fade.", sz(13.0), p.muted));
    for &(g, gname, _) in LOOK_GROUPS {
        let (own, vals) = look_vals(&a.sh, &r, g);
        lk = lk.push(row![swatch(&p, g, &vals), srow(&p, G::Palette, gname, look_words(&a.sh, &r, g), seg_flat(&p, vec![("Every room".to_string(), !own, Some(Msg::LookGroup(g, false))), ("Just this room".to_string(), own, Some(Msg::LookGroup(g, true)))]))].spacing(12.0).align_y(iced::Center));
    }
    let lv = |group: &str, key: &str| look_vals(&a.sh, &r, group).1.get(key).and_then(Value::as_str).unwrap_or("").to_string();
    let font = lv("font", "fontFamily");
    lk = lk.push(dropdown(&p, G::Doc, "Font", format!("Mantel's own text in {}", r.name), FONTS.iter().find(|x| x.0 == font).map(|x| x.1).unwrap_or(font.as_str()).to_string(), st.open_dd == "font", Msg::Toggle("font"), FONTS.iter().map(|(v, l)| (l.to_string(), *v == font, Msg::LookValue("font", "fontFamily", v.to_string()))).collect()));
    let tk = look_vals(&a.sh, &r, "text").1.get("textScale").and_then(Value::as_f64).unwrap_or(0.0);
    lk = lk.push(dropdown(&p, G::Doc, "Text size", format!("Apps you open in {} use it; Mantel's own text keeps its size", r.name), TEXT_SIZES.iter().find(|x| (x.0 - tk).abs() < 0.01).map(|x| x.1).unwrap_or("Default").to_string(), st.open_dd == "textsize", Msg::Toggle("textsize"), TEXT_SIZES.iter().map(|(v, l)| (l.to_string(), (v - tk).abs() < 0.01, Msg::TextSize(*v))).collect()));
    let snd = lv("sounds", "soundSet");
    lk = lk.push(dropdown(&p, G::Sound, "Sounds", format!("Hearth's, the system's (freedesktop) or none, {}", if r.look.contains_key("sounds") { "just in this room" } else { "in every room" }), SOUNDS.iter().find(|x| x.0 == snd).map(|x| x.1).unwrap_or(snd.as_str()).to_string(), st.open_dd == "sounds", Msg::Toggle("sounds"), SOUNDS.iter().map(|(v, l)| (l.to_string(), *v == snd, Msg::LookValue("sounds", "soundSet", v.to_string()))).collect()));
    lk = lk.push(link_row(&p, G::Palette, "All of Personalization", "The rest of the look, while you're in this room", Msg::Personalization));
    right = right.push(card(&p, lk));

    // ---- This room's own: its icon
    right = right.push(dropdown(&p, G::Palette, "Icon", "", ICONS.iter().find(|x| x.0 == r.icon).map(|x| x.1).unwrap_or("Desk").to_string(), st.open_dd == "icon", Msg::Toggle("icon"), ICONS.iter().map(|(v, l)| (l.to_string(), r.icon == *v, Msg::Set("icon", json!(v)))).collect()));

    let is_here = r.id == here;
    let desk = r.id == "default";
    let remove_label = if desk { "Desk stays (it's where Hearth starts)".to_string() } else if st.sure_remove { format!("Sure? Remove {}", r.name) } else { format!("Remove {}…", r.name) };
    right = right.push(
        row![
            pill(&p, if is_here { "You're here" } else { "Walk in now" }, true, if is_here { None } else { Some(Msg::WalkIn) }),
            pill(&p, "Copy this room", false, Some(Msg::Copy)),
            pill(&p, if r.quick { "Shown in Quick settings ✓" } else { "Show in Quick settings" }, false, Some(Msg::Set("quick", json!(!r.quick)))),
            Space::new().width(Length::Fill),
            pill(&p, remove_label, st.sure_remove, if desk { None } else { Some(Msg::Remove) })
        ]
        .spacing(12.0)
        .align_y(iced::Center),
    );
    // Large text (Accessibility › Text size, or the room's own, 130 % and up): the rooms above the room's page, so the
    // page keeps the whole width (beside the list its rows broke into one word a line at 150 %; red flag 16)
    if stack_rooms(hearth_ui::ui::text_size()) {
        col = col.push(column![list, right].spacing(18.0));
    } else {
        col = col.push(row![list, right].spacing(26.0).align_y(iced::alignment::Vertical::Top));
    }

    col = col.push(head(&p, "The desktop's accent"));
    let acc = if a.sh.d_str("roomAccent") == "own" { "own" } else { "" };
    let acc_sub = if acc == "own" { "Your accent everywhere, whatever room you're in" } else { "Each room's colour; a room with none keeps yours" };
    col = col.push(srow(&p, G::Palette, "Accent", acc_sub, choice(&p, acc, &[("", "Each room's colour"), ("own", "My own accent")], Msg::Accent)));
    Some(col.into())
}

pub fn subscription(_st: &State) -> Subscription<Msg> {
    Subscription::none()
}

pub fn dialog<'a>(_a: &'a App) -> Option<(Element<'a, Msg>, Option<Msg>)> {
    None
}

pub fn back(st: &mut State) -> bool {
    if !st.cu.view.is_empty() {
        st.cu.view = if st.cu.view == "details" { "room" } else { "" };
        st.cu.dd = "";
        return true;
    }
    if st.naming.is_some() || st.lining.is_some() {
        st.naming = None;
        st.lining = None;
        return true;
    }
    if !st.open_dd.is_empty() {
        st.open_dd = "";
        return true;
    }
    if st.sure_remove {
        st.sure_remove = false;
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rooms_read_like_mantels_and_desk_is_always_there() {
        let f: Map<String, Value> = serde_json::from_str(r##"{"current": "c1", "act:c1": {"name": "Couch", "color": "#F2B01E", "order": 1, "reach": "odd"}}"##).unwrap();
        let r = rooms(&f);
        assert_eq!(r.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(), ["Desk", "Couch"]);
        assert_eq!(r[1].color, "#f2b01e");
        assert_eq!(r[1].reach, "all", "an unknown reach reads as Everyone");
        assert_eq!(r[0].line, "Mouse and keyboard");
        assert!(time_ok("21:00") && !time_ok("25:00") && !time_ok("9:00"));
        assert!(r[1].quick && r[1].pins.is_none() && r[1].ask == "ask");
    }

    #[test]
    fn rules_read_like_activities_js_with_the_old_switches() {
        let a: Map<String, Value> = serde_json::from_str(r##"{"auto": {"controller": true, "tv": false, "time": "21:00"},
            "rules": [{"when": "wifi", "on": true, "ssid": "Home 5G"}, {"when": "bogus"}, {"when": "time", "from": "19:00", "days": [5, 6, 9]}]}"##).unwrap();
        let l = rules_of(&a);
        assert_eq!(l.iter().map(|r| r.when.as_str()).collect::<Vec<_>>(), ["wifi", "time", "controller"], "the room's own time rule wins over auto.time");
        assert!(l[0].out, "a Wi-Fi rule walks you out by default");
        assert_eq!(l[1].days, vec![5, 6], "only days 0-6");
        assert!(!l[1].on, "a rule is off unless turned on");
        assert_eq!(rule_words(&l[0]), "On the Wi-Fi “Home 5G”");
        assert_eq!(rule_words(&l[1]), "After 7 PM on Fri and Sat");
        let wk = Rule { when: "time".into(), from: "08:00".into(), until: "18:00".into(), days: vec![1, 2, 3, 4, 5], ..Default::default() };
        assert_eq!(rule_words(&wk), "Weekdays 8 AM – 6 PM");
    }

    #[test]
    fn just_this_room_copies_what_you_have_now_and_every_room_takes_it_out() {
        let now: Map<String, Value> = serde_json::from_str(r##"{"barLayout": "one", "barEdge": "left", "accent": "#ff0000"}"##).unwrap();
        let look = set_look_group(&Map::new(), "bar", true, &now);
        // (Rooms, fully customizable: the layout is its own row, so Bar is its edge, style and size)
        assert_eq!(Value::Object(look.clone()), json!({"bar": {"barEdge": "left"}}));
        let back = set_look_group(&look, "bar", false, &now);
        assert!(back.is_empty(), "Every room: the group is taken out, nothing else changes");
    }

    #[test]
    fn its_own_desktop_counts_blocks_and_pages_from_blocks_json() {
        let b: Map<String, Value> = serde_json::from_str(r##"{"b:couch|desktop|a": {"x": 0, "y": 0, "w": 4, "h": 2}, "b:couch|desktop|b": {"x": 4, "y": 0, "w": 3, "h": 2, "page": 1},
            "b:default|desktop|c": {"x": 0, "y": 0}, "b:couch|lock|d": {}, "s:couch|desktop": {"pages": 1}}"##).unwrap();
        let (cells, n, pages) = desktop_of(&b, "couch");
        assert_eq!((cells.len(), n, pages), (1, 2, 2), "page 0's cells drawn, both blocks counted, a block on page 2 makes 2 pages");
    }

    #[test]
    fn screens_and_sinks_are_read_live() {
        let out = r##"[{"name": "HDMI-A-2", "model": "TCL TV", "enabled": true, "scale": 1.5, "modes": [{"width": 3840, "height": 2160, "current": true}]}, {"name": "eDP-1", "enabled": false}]
#@sinks
[{"name": "alsa_output.hdmi", "description": "TV (HDMI)"}]"##;
        let (s, k) = parse_probe(out);
        assert_eq!(s.len(), 1, "a screen that's off isn't connected");
        assert_eq!(res_words(&s[0]), "4K · text 150 %");
        assert_eq!(k, vec![("alsa_output.hdmi".to_string(), "TV (HDMI)".to_string())]);
        assert_eq!(parse_probe("").0.len(), 0, "nothing to read: nothing connected, no panic");
    }

    #[test]
    fn large_text_puts_the_rooms_above_the_page() {
        assert!(!stack_rooms(1.0) && !stack_rooms(1.15));
        assert!(stack_rooms(1.3) && stack_rooms(1.5));
    }

    #[test]
    fn a_rooms_own_text_size_lives_in_the_room_and_comes_back_out() {
        let now: Map<String, Value> = serde_json::from_value(json!({ "fontFamily": "Inter", "look": "glass" })).unwrap();
        let l = set_room_text(&Map::new(), 1.5, &now);
        // (Rooms, fully customizable: Font and Text size are two rows, so the font isn't copied with the size)
        assert_eq!(l["text"], json!({ "textScale": 1.5 }), "Just this room's text size");
        let back = set_room_text(&l, 0.0, &now);
        assert_eq!(back["text"], json!({}), "the size out");
        assert!(set_room_text(&Map::new(), 0.0, &now).is_empty(), "Accessibility's on a room without its own: nothing written");
    }

    #[test]
    fn look_groups_match_activities_js() {
        let js = include_str!("../../../../../linux/desktop/shell/activities.js");
        for (g, name, keys) in LOOK_GROUPS {
            let want = format!("{{ id: \"{g}\", name: \"{name}\", keys: [{}] }}", keys.iter().map(|k| format!("\"{k}\"")).collect::<Vec<_>>().join(", "));
            assert!(js.contains(&want), "activities.js LOOK_GROUPS has {want}");
        }
    }
}
