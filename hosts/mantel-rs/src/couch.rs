//! Firehold's Couch in Mantel in Rust (the owner, Dec 2: "merge Mantel and Firehold"; Couch is Mantel's controller
//! and TV mode): the Couch home as docs/mockups/firehold-plasma/01-couch-home.png has it (checklist firehold-plasma.md,
//! board 1), on its own whole-screen layer over the desktop. Opened by the Firehold bar's mode pill,
//! `hearth-mantel couch` and the controller's ≡ + View together; B (or Esc) on the top row goes back to the Desk.
//!
//! What it shows comes from the same places Firehold's did: Hearth's whole library (hearth-firehold, the shell's),
//! the home's cards (cards(): Steam's and Heroic's own download files, the device batteries in /sys, Hearth's and
//! Beacon's progress files, Hearth Link's devices), what's playing (MPRIS on the session bus, busctl), and
//! Firehold's choices (~/.config/nimbus/firehold.json: pins; only read). Read when the Couch opens and every 5 s
//! while something downloads, else once a minute, and only while it's open: nothing runs while you're on the Desk.

use iced::widget::{column, container, image, mouse_area, row, text, Column, Row, Space, Stack};
use iced::{border, font, Alignment, Background, Border, Color, Element, Font, Length, Padding};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::look;
use crate::shell::{Message, Shell};

#[allow(dead_code)]
const M: i64 = 60_000;
const DAY: i64 = 86_400_000;

// The approved mockups' colours (hearth-workspace hearth/mockups/firehold-plasma-more/firehold.html :root).
fn hex(s: &str) -> Color {
    let s = s.trim_start_matches('#');
    let v = |i: usize| u8::from_str_radix(&s[i..i + 2], 16).unwrap_or(0);
    if s.len() == 8 {
        Color::from_rgba8(v(2), v(4), v(6), linear_alpha(v(0) as f32 / 255.0, [v(2), v(4), v(6)]))
    } else {
        Color::from_rgb8(v(0), v(2), v(4))
    }
}
/// The mockup's see-through colours were blended the way a browser blends (in sRGB); iced blends in linear light,
/// where a little white shows far brighter and a dark veil far lighter. The alpha that gives the mockup's result
/// over the Couch's dark background (about 10% grey) instead.
pub fn linear_alpha(a: f32, rgb: [u8; 3]) -> f32 {
    let lin = |x: f32| if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) };
    let c = (rgb[0] as f32 * 0.2126 + rgb[1] as f32 * 0.7152 + rgb[2] as f32 * 0.0722) / 255.0;
    let bg = 0.1f32;
    let want = lin(bg + a * (c - bg));
    let (lb, lc) = (lin(bg), lin(c));
    if (lc - lb).abs() < 1e-4 {
        return a;
    }
    ((want - lb) / (lc - lb)).clamp(0.0, 1.0)
}

struct P;
impl P {
    fn ac() -> Color { hex("#ff7a2f") }
    fn ac2() -> Color { hex("#ffb36b") }
    fn tx() -> Color { hex("#f2ede8") }
    fn mut_() -> Color { hex("#a39d96") }
    fn dim() -> Color { hex("#6f6a66") }
    fn ok() -> Color { hex("#5fd38d") }
    fn warn() -> Color { hex("#ffc65c") }
    fn card() -> Color { hex("#dc1e1a18") }
    fn line() -> Color { hex("#12ffffff") }
    fn pill() -> Color { hex("#12ffffff") }
    fn btn() -> Color { hex("#14ffffff") }
    fn ink() -> Color { hex("#1d0d03") }
}
fn key_color(k: &str) -> Color {
    match k {
        "A" => hex("#5fd38d"),
        "B" => hex("#ff6b6b"),
        "X" => hex("#5bb8ff"),
        "Y" => hex("#ffd35c"),
        _ => hex("#bfb6ad"),
    }
}

#[derive(Debug, Clone, Default)]
pub struct Game {
    pub id: String,
    pub title: String,
    pub source: String,
    pub store: String,
    pub installed: bool,
    pub update: bool,
    pub saves_backed_up: bool,
    pub cloud_saves: bool,
    pub dev_build: bool,
    pub art: String,
    pub last_played: i64,
    pub minutes: i64,
    pub size: String,
    /// the tile's own label when Hearth gives one ("Beacon · Other games")
    pub tag: String,
    /// its filter chip (steam, gog, epic, winapp, emu, yours, other)
    pub kind: String,
}

/// A media app on this PC for Watch and listen (fhp.js MEDIA, in the mockup's order).
#[derive(Debug, Clone, Default)]
pub struct MediaApp {
    pub key: String,
    pub name: String,
    pub c1: String,
    pub c2: String,
    pub id: String,
    pub web: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Media {
    pub bus: String,
    pub app: String,
    pub album: String,
    pub title: String,
    pub pos_us: i64,
    pub len_us: i64,
    pub playing: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Data {
    pub games: Vec<Game>,
    pub cards: Value,
    pub media: Option<Media>,
    pub pins: Vec<String>,
    pub apps: Vec<MediaApp>,
    /// Firehold's own choices (firehold.json): who plays each game, where each one starts
    pub players: Map<String, Value>,
    pub play_on: Map<String, Value>,
    /// the screens (name, "TV" or "Monitor", "Couch" or "Desk")
    pub screens: Vec<(String, String, String)>,
    /// how many games Hearth knows of in all (the library's own count; more than it lists)
    pub all_count: usize,
    pub me: String,
    pub initial: String,
    pub net: String,
}

#[derive(Debug, Default)]
pub struct State {
    pub data: Data,
    pub row: usize,
    pub col: usize,
    pub tab: usize,
    pub loaded: bool,
    pub said: String,
    /// Game options (board 3): the game it's open for, the row the controller is on, Uninstall asking first
    pub options: Option<Game>,
    pub opt_row: usize,
    pub confirm: bool,
    /// Library: its filter chip, the tile the controller is on (None: on the chips), what's typed in its search
    pub lib_filter: String,
    pub lib_cur: Option<usize>,
    pub query: String,
    pub searching: bool,
}

pub const TABS: [&str; 5] = ["Home", "Library", "Apps", "Media", "Store"];

// ---------------------------------------------------------------- the words (fhp.js, firehold.js), as the QML had them

/// "41 MIN AGO", "YESTERDAY" (firehold.js ago).
pub fn ago_caps(t: i64, now: i64) -> String {
    if t <= 0 {
        return String::new();
    }
    let s = ((now - t).max(0)) / 1000;
    match s {
        s if s < 60 => "NOW".into(),
        s if s < 3600 => format!("{} MIN AGO", s / 60),
        s if s < 86400 => format!("{} H AGO", s / 3600),
        s if s < 172_800 => "YESTERDAY".into(),
        s => format!("{} DAYS AGO", s / 86400),
    }
}

/// "41 min ago", "1 h ago", "Yesterday", "3 days", "Last week", "Last month" (fhp.js agoShort).
pub fn ago_short(t: i64, now: i64) -> String {
    if t <= 0 {
        return String::new();
    }
    let s = ((now - t).max(0)) / 1000;
    match s {
        s if s < 60 => "Now".into(),
        s if s < 3600 => format!("{} min ago", s / 60),
        s if s < 86400 => format!("{} h ago", s / 3600),
        s if s < 2 * 86400 => "Yesterday".into(),
        s if s < 7 * 86400 => format!("{} days", s / 86400),
        s if s < 14 * 86400 => "Last week".into(),
        _ => "Last month".into(),
    }
}

fn weekday(t: i64) -> usize {
    use chrono::{Datelike, TimeZone};
    chrono::Local.timestamp_millis_opt(t).single().map(|d| d.weekday().num_days_from_sunday() as usize).unwrap_or(0)
}

/// "today", "Mon", "2 weeks ago" (fhp.js addedWhen).
pub fn added_when(t: i64, now: i64) -> String {
    if t <= 0 {
        return String::new();
    }
    let d = (now - t) / DAY;
    if d < 1 {
        "today".into()
    } else if d < 7 {
        ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"][weekday(t)].into()
    } else if d < 30 {
        format!("{}{}", d / 7, if d < 14 { " week ago" } else { " weeks ago" })
    } else {
        "last month".into()
    }
}

fn hm(min: i64) -> String {
    let m = min.max(0);
    if m < 60 {
        format!("{m} min")
    } else if m % 60 > 0 {
        format!("{} h {} min", m / 60, m % 60)
    } else {
        format!("{} h", m / 60)
    }
}

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or("")
}
fn n(v: &Value, k: &str) -> Option<f64> {
    v.get(k).and_then(Value::as_f64)
}

fn with_campaign(c: &str) -> String {
    if c.to_lowercase().ends_with("campaign") {
        c.to_string()
    } else {
        format!("{c} campaign")
    }
}

/// "Angmar campaign · Chapter 5 of 8: The Fall of Arthedain"; "" for a game that doesn't say (fhp.js chapterLine).
pub fn chapter_line(p: &Value) -> String {
    let mut parts = Vec::new();
    if !s(p, "campaign").is_empty() {
        parts.push(with_campaign(s(p, "campaign")));
    }
    if let Some(ch) = n(p, "chapter").filter(|c| *c > 0.0) {
        let mut t = format!("Chapter {}", ch as i64);
        if let Some(of) = n(p, "of").filter(|o| *o > 0.0) {
            t += &format!(" of {}", of as i64);
        }
        if !s(p, "name").is_empty() {
            t += &format!(": {}", s(p, "name"));
        }
        parts.push(t);
    } else if !s(p, "name").is_empty() {
        parts.push(s(p, "name").to_string());
    }
    parts.join(" · ")
}

/// The mod, the launcher, where it's saved, how it runs (fhp.js detailsLine).
pub fn details_line(g: &Game, p: &Value, storage: bool) -> String {
    let mut parts: Vec<String> = Vec::new();
    for k in ["details", "mod"] {
        if !s(p, k).is_empty() {
            parts.push(s(p, k).to_string());
        }
    }
    if !s(p, "launcher").is_empty() {
        parts.push(format!("through {}", s(p, "launcher")));
    }
    parts.push(
        if g.cloud_saves {
            "saved on this PC and in the cloud"
        } else if g.saves_backed_up && storage {
            "saved on this PC and on Hearth Storage"
        } else if g.saves_backed_up {
            "saved on this PC and backed up"
        } else {
            "saved on this PC"
        }
        .into(),
    );
    parts.push("runs natively, no Game Mode".into());
    parts.join(" · ")
}

fn hours(g: &Game, p: &Value) -> i64 {
    n(p, "hours").map(|h| h as i64).filter(|h| *h > 0).unwrap_or(((g.minutes as f64) / 60.0).round() as i64)
}

/// The game to continue: the one played last (firehold.js continueGame).
pub fn continue_game(games: &[Game]) -> Option<&Game> {
    games.iter().filter(|g| g.installed && g.last_played > 0).max_by_key(|g| g.last_played)
}

/// What you pinned first, then what was played last; the hero's game left out (fhp.js continueRow).
pub fn continue_row<'a>(games: &'a [Game], pins: &[String], skip: &str, n: usize) -> Vec<&'a Game> {
    let list: Vec<&Game> = games.iter().filter(|g| g.id != skip && g.installed).collect();
    let mut out: Vec<&Game> = pins.iter().filter_map(|id| list.iter().find(|g| &g.id == id).copied()).collect();
    let mut played: Vec<&Game> = list.iter().filter(|g| g.last_played > 0 && !out.iter().any(|o| o.id == g.id)).copied().collect();
    played.sort_by(|a, b| b.last_played.cmp(&a.last_played));
    out.extend(played);
    out.truncate(n);
    out
}

/// A Continue playing tile's line (fhp.js continueSub).
pub fn continue_sub(g: &Game, p: &Value, now: i64, me: &str) -> String {
    let when = ago_short(g.last_played, now);
    let low = when.to_lowercase();
    let who = s(p, "who");
    if !who.is_empty() && who != me {
        return format!("{who} played {}", if when.starts_with(|c: char| c.is_ascii_digit()) { when.clone() } else { low });
    }
    let days = if g.last_played > 0 { (now - g.last_played) as f64 / DAY as f64 } else { 0.0 };
    if !s(p, "build").is_empty() {
        let w = if (2.0..7.0).contains(&days) {
            format!("last {}", ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"][weekday(g.last_played)])
        } else {
            low
        };
        return format!("{} · {w}", s(p, "build"));
    }
    if !s(p, "campaign").is_empty() {
        return format!("{} · {low}", with_campaign(s(p, "campaign")));
    }
    let recent = when == "Yesterday" || when.ends_with(" h ago") || when.ends_with(" min ago");
    if g.minutes > 0 && recent {
        return format!("{when} · {}", hm(g.minutes));
    }
    when
}

/// The newest games on this PC, from every store (fhp.js addedRow).
pub fn added_row<'a>(games: &'a [Game], added: &Value, now: i64, n: usize) -> Vec<(&'a Game, i64)> {
    let mut list: Vec<(&Game, i64)> = games.iter().filter_map(|g| added.get(&g.id).and_then(Value::as_i64).filter(|t| now - t < 45 * DAY).map(|t| (g, t))).collect();
    list.sort_by(|a, b| b.1.cmp(&a.1));
    list.truncate(n);
    list
}

pub fn added_sub(g: &Game, p: &Value, t: i64, now: i64) -> String {
    if g.dev_build {
        return format!("Dev build{}", if s(p, "launcher").is_empty() { String::new() } else { format!(" from {}", s(p, "launcher")) });
    }
    if !s(p, "version").is_empty() {
        return format!("Version {}{}", s(p, "version"), if s(p, "launcher").is_empty() { String::new() } else { format!(" · {}", s(p, "launcher")) });
    }
    if !s(p, "note").is_empty() {
        return s(p, "note").to_string();
    }
    let w = added_when(t, now);
    format!("{} · {}", g.store, if w == "today" { "installed today".to_string() } else { format!("added {w}") })
}

/// A tile's corner badge (fhp.js badge); `fresh`: the Recently added row.
pub fn badge(g: &Game, dl: Option<&Value>, added: i64, now: i64, fresh: bool) -> Option<(String, Color)> {
    if fresh && g.dev_build && added > 0 && now - added < 14 * DAY {
        return Some(("DEV".into(), hex("#b9a8ff")));
    }
    if fresh && added > 0 && now - added < 7 * DAY {
        return Some(("NEW".into(), hex("#ffb36b")));
    }
    if let Some(d) = dl.filter(|d| s(d, "state") == "running") {
        return Some((format!("UPDATING {}%", n(d, "percent").unwrap_or(0.0) as i64), hex("#ffb36b")));
    }
    if g.update {
        return Some(("UPDATE READY".into(), hex("#ffb36b")));
    }
    if !g.installed && !g.size.is_empty() {
        return Some((g.size.clone(), hex("#cccccc")));
    }
    if g.cloud_saves {
        return Some(("CLOUD SAVES".into(), hex("#9fd8ff")));
    }
    None
}

pub fn downloads_summary(list: &[Value]) -> String {
    let r = list.iter().filter(|d| s(d, "state") == "running").count();
    let w = list.len() - r;
    [if r > 0 { format!("{r} running") } else { String::new() }, if w > 0 { format!("{w} waiting") } else { String::new() }].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ")
}

pub fn pads_pill(list: &[Value]) -> String {
    list.iter().filter(|c| s(c, "kind") == "pad").map(|c| format!("{}%", n(c, "percent").unwrap_or(0.0) as i64)).collect::<Vec<_>>().join(" · ")
}

pub fn device_label(c: &Value) -> String {
    let pct = n(c, "percent").unwrap_or(0.0) as i64;
    if s(c, "kind") == "pad" {
        let pl = n(c, "player").unwrap_or(1.0) as i64;
        let low = c.get("low") == Some(&json!(true));
        format!("{} · {pct}%{}", if pl == 1 { "You".to_string() } else { format!("Player {pl}") }, if low { " charge soon" } else { "" })
    } else {
        format!("{pct}%")
    }
}

/// 23:10, 1:02:03 (fhp.js clock).
pub fn clock(us: i64) -> String {
    let t = (us.max(0)) / 1_000_000;
    let (h, m, x) = (t / 3600, (t / 60) % 60, t % 60);
    if h > 0 {
        format!("{h}:{m:02}:{x:02}")
    } else {
        format!("{m}:{x:02}")
    }
}

// Watch and listen: the media apps you have, in the mockup's order (fhp.js MEDIA, mediaApps).
const MEDIA: [(&str, &str, &str, &str); 12] = [
    ("jellyfin", "Jellyfin", "#2a3a6a", "#7a4aa0"),
    ("youtube", "YouTube", "#5a1a1a", "#a03a2a"),
    ("plex", "Plex", "#3a3010", "#a08020"),
    ("spotify", "Spotify", "#123a24", "#2a8a4a"),
    ("twitch", "Twitch", "#2a1a4a", "#6a3aa0"),
    ("hearth-photos", "Hearth Photos", "#4a2a18", "#c06a2a"),
    ("moonlight", "Moonlight", "#1a2a3a", "#3a6a8a"),
    ("hearth-tv", "Hearth TV", "#3a1a10", "#ff7a2f"),
    ("kodi", "Kodi", "#14283a", "#2a7aa0"),
    ("vlc", "VLC", "#3a2410", "#c0701a"),
    ("netflix", "Netflix", "#3a0a0a", "#a01a1a"),
    ("haruna", "Haruna", "#2a1a3a", "#6a4a9a"),
];

pub fn media_apps(apps: &[crate::apps::App]) -> Vec<MediaApp> {
    let mut out = Vec::new();
    for (key, name, c1, c2) in MEDIA {
        let flat = key.replace('-', "");
        let found = apps.iter().find(|a| {
            let id = a.id.to_lowercase();
            let n = a.name.to_lowercase();
            id.contains(key) || n == name.to_lowercase() || n.chars().filter(|c| c.is_ascii_lowercase()).collect::<String>() == flat
        });
        if let Some(a) = found {
            let web = a.exec.contains("http://") || a.exec.contains("https://");
            out.push(MediaApp { key: key.into(), name: name.into(), c1: c1.into(), c2: c2.into(), id: a.id.clone(), web });
        }
    }
    out
}

/// The line under a media app (fhp.js mediaSub): what it's playing, the notes Hearth has, "in Firefox".
pub fn media_sub(m: &MediaApp, player: Option<&Media>, notes: &Value) -> String {
    if let Some(p) = player {
        let app = p.app.to_lowercase();
        if app.contains(&m.key.replace('-', "")) || app == m.name.to_lowercase() || p.bus.to_lowercase().contains(&m.key.replace('-', "")) {
            // a show's episode, short ("Band of Brothers · E3"), else the title
            let ep = p.title.split_whitespace().find(|w| w.len() > 1 && w.starts_with('E') && w[1..].chars().all(|c| c.is_ascii_digit()));
            let what = match (p.album.is_empty(), ep) {
                (false, Some(e)) => format!("{} · {e}", p.album),
                (false, None) => format!("{} · {}", p.album, p.title),
                _ => p.title.clone(),
            };
            return format!("{}{}", if p.playing { "" } else { "Paused · " }, what);
        }
    }
    if !s(notes, &m.key).is_empty() {
        return s(notes, &m.key).to_string();
    }
    if m.web {
        return "in Firefox".into();
    }
    match m.key.as_str() {
        "moonlight" => "Stream from the PC".into(),
        "hearth-tv" => "The TV app".into(),
        _ => String::new(),
    }
}

/// A launcher's row (Beacon): what you did last first (played, or came onto this PC), in the library's order else.
pub fn launcher_row<'a>(games: &'a [Game], added: &Value) -> Vec<&'a Game> {
    let mut v: Vec<(usize, &Game)> = games.iter().filter(|g| g.source == "beacon").enumerate().collect();
    let act = |g: &Game| g.last_played.max(added.get(&g.id).and_then(Value::as_i64).unwrap_or(0));
    v.sort_by(|a, b| act(b.1).cmp(&act(a.1)).then(a.0.cmp(&b.0)));
    v.into_iter().map(|x| x.1).collect()
}

/// A Beacon tile's line (Home.qml beaconSub).
pub fn beacon_sub(g: &Game, p: &Value, dl: Option<&Value>, now: i64) -> String {
    if g.update && !s(p, "version").is_empty() {
        let m = if s(p, "mod").is_empty() { String::new() } else { format!("{} · ", s(p, "mod")) };
        let size = if s(p, "size").is_empty() { String::new() } else { format!(" · {}", s(p, "size")) };
        return format!("{m}{} ready{size}", s(p, "version"));
    }
    if !s(p, "campaign").is_empty() {
        if let Some(ch) = n(p, "chapter").filter(|c| *c > 0.0) {
            let c = s(p, "campaign");
            let c = c.strip_suffix(" campaign").unwrap_or(c);
            return format!("{c} · Chapter {}", ch as i64);
        }
    }
    if !g.installed {
        return "Not installed".into();
    }
    if let Some(d) = dl {
        return if s(d, "state") == "running" { format!("Downloading · {}%", n(d, "percent").unwrap_or(0.0) as i64) } else { "Waiting to download".into() };
    }
    if g.last_played > 0 {
        let w = ago_short(g.last_played, now).to_lowercase();
        let w = if w.ends_with(" days") { format!("{w} ago") } else { w };
        return format!("Installed · {w}");
    }
    "Installed".into()
}

/// One of your devices on Hearth Link (fhp.js deviceCard): (title, line, action, button).
pub fn device_card(d: &Value, now: i64) -> (String, String, String, String) {
    let name = if s(d, "name").is_empty() { "Device".to_string() } else { s(d, "name").to_string() };
    let on = |k: &str| d.get(k) == Some(&json!(true));
    let family = on("family");
    let battery = n(d, "battery").map(|b| format!("{}%", b as i64));
    let low = |t: i64| ago_short(t, now).to_lowercase();
    if on("online") && !s(d, "playing").is_empty() {
        let up = hm((n(d, "uptime").unwrap_or(0.0) / 60.0) as i64);
        let up = match up.find(" h ") { Some(i) => up[..i + 2].to_string(), None => up };
        let btn = if family { if name.to_lowercase().contains("dad") { "Help him" } else if name.to_lowercase().contains("mom") || name.to_lowercase().contains("mum") { "Help her" } else { "Help" } } else { "" };
        return (format!("{name} · in {}", s(d, "playing")), format!("Online {up} · Hearth Link{}", if family { ", family" } else { "" }), if family { "help".into() } else { String::new() }, btn.into());
    }
    if on("online") {
        let asleep = s(d, "kind") == "handheld" && s(d, "mode") == "sleep";
        let first = match n(d, "savesAt").filter(|t| *t > 0.0) { Some(t) => format!("Saves sent {}", low(t as i64)), None => format!("Hearth Link{}", if family { ", family" } else { "" }) };
        let sub = [Some(first), battery].into_iter().flatten().collect::<Vec<_>>().join(" · ");
        return (format!("{name}{}", if asleep { " · asleep" } else { " · on" }), sub, if family { "help".into() } else { String::new() }, if family { "Help".into() } else { String::new() });
    }
    let off = if s(d, "kind") == "handheld" { "asleep" } else { "off" };
    let sub = if let Some(b) = n(d, "backupAt").filter(|t| *t > 0.0).map(|t| t as i64) {
        use chrono::{TimeZone, Timelike};
        let evening = chrono::Local.timestamp_millis_opt(b).single().map(|x| x.hour() >= 18).unwrap_or(false);
        format!("Backed up {}", if now - b < 36 * 3_600_000 && evening { "last night".to_string() } else { low(b) })
    } else if let Some(t) = n(d, "savesAt").filter(|t| *t > 0.0).map(|t| t as i64) {
        format!("Saves sent {}{}", low(t), battery.map(|b| format!(" · {b}")).unwrap_or_default())
    } else if let Some(t) = n(d, "lastSeen").filter(|t| *t > 0.0).map(|t| t as i64) {
        format!("Last seen {}", low(t))
    } else {
        "Hearth Link".into()
    };
    let wake = on("wake");
    (format!("{name} · {off}"), sub, if wake { "wake".into() } else { String::new() }, if wake { "Wake".into() } else { String::new() })
}

/// A device's letter: its name without the maker's word (ROG Ally: A).
pub fn device_letter(name: &str) -> String {
    let mut n = name.trim();
    for p in ["the ", "rog ", "asus ", "lenovo ", "steam ", "my "] {
        if n.to_lowercase().starts_with(p) {
            n = &n[p.len()..];
            break;
        }
    }
    n.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_else(|| "?".into())
}

/// A controller at 15% or less, not charging: the TV-style notice.
pub fn low_pad(ctrls: &[Value]) -> Option<&Value> {
    ctrls.iter().find(|c| s(c, "kind") == "pad" && n(c, "percent").unwrap_or(100.0) <= 15.0 && c.get("charging") != Some(&json!(true)))
}

/// Your devices on Hearth Link (hearth-device-status, hearth-link-settings), as Firehold read them; never friends'.
fn hearth_devices() -> Value {
    let st = last_json(&helper("hearth-device-status", &["devices"]));
    let ls = last_json(&helper("hearth-link-settings", &["status"]));
    let rel: HashMap<String, String> = ls.get("paired").and_then(Value::as_array).map(|a| a.iter().map(|p| (s(p, "id").to_string(), s(p, "relation").to_string())).collect()).unwrap_or_default();
    let mut out = Vec::new();
    for d in st.get("devices").and_then(Value::as_array).cloned().unwrap_or_default() {
        if d.get("friend") == Some(&json!(true)) {
            continue;
        }
        let stv = d.get("status").cloned().unwrap_or(Value::Null);
        let id = s(&d, "id").to_string();
        let family = rel.get(&id).map(String::as_str).unwrap_or(s(&d, "relation")) == "family";
        out.push(json!({"id": id, "name": if s(&d, "name").is_empty() { s(&stv, "name") } else { s(&d, "name") }, "online": d.get("online") == Some(&json!(true)),
            "kind": s(&stv, "kind"), "mode": s(&stv, "mode"), "lastSeen": d.get("lastSeen").cloned().unwrap_or(json!(0)),
            "playing": stv.get("playing").map(|p| s(p, "title")).unwrap_or(""), "battery": stv.get("battery").and_then(|b| b.get("percent")).cloned().unwrap_or(Value::Null),
            "uptime": stv.get("uptime").cloned().unwrap_or(json!(0)), "wake": d.get("wake") == Some(&json!(true)), "family": family,
            "savesAt": d.get("savesAt").or(stv.get("savesAt")).cloned().unwrap_or(json!(0)), "backupAt": d.get("backupAt").or(stv.get("backupAt")).cloned().unwrap_or(json!(0))}));
    }
    Value::Array(out)
}

// ---------------------------------------------------------------- reading (off the UI thread)

fn home() -> PathBuf {
    hearth_ui::paths::home()
}
fn read_json(p: &Path) -> Value {
    std::fs::read_to_string(p).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null)
}
fn last_json(t: &str) -> Value {
    t.trim().lines().rev().find_map(|l| serde_json::from_str::<Value>(l).ok()).unwrap_or(Value::Null)
}
fn config_home() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".config"))
}
fn data_home() -> PathBuf {
    std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".local/share"))
}

pub fn games_from(v: &Value) -> Vec<Game> {
    let list = v.get("games").and_then(Value::as_array).cloned().unwrap_or_default();
    list.iter()
        .filter(|g| !s(g, "title").is_empty())
        .map(|g| {
            let b = |k: &str| g.get(k) == Some(&json!(true));
            let art = ["hero", "wide", "cover"].iter().map(|k| s(g, k).trim_start_matches("file://").to_string()).find(|p| !p.is_empty()).unwrap_or_default();
            Game {
                id: s(g, "id").into(),
                title: s(g, "title").into(),
                source: s(g, "source").into(),
                store: s(g, "store").into(),
                installed: b("installed"),
                update: b("update"),
                saves_backed_up: b("savesBackedUp"),
                cloud_saves: b("cloudSaves"),
                dev_build: b("devBuild"),
                art,
                last_played: g.get("lastPlayed").and_then(Value::as_i64).unwrap_or(0),
                minutes: g.get("minutes").and_then(Value::as_i64).unwrap_or(0),
                size: s(g, "size").into(),
                tag: s(g, "tag").into(),
                kind: s(g, "kind").into(),
            }
        })
        .collect()
}

fn helper(name: &str, args: &[&str]) -> String {
    let f = look::shell_file(name);
    std::process::Command::new("python3").arg(f).args(args).stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default()
}

/// Everything the Couch home shows, read now. `fast`: only what changes while you watch (downloads, batteries, media).
pub fn load(fast: bool, before: &Data) -> Data {
    let mut d = before.clone();
    if !fast || d.games.is_empty() {
        let lib = last_json(&helper("hearth-firehold", &["cached"]));
        d.games = games_from(&lib);
        d.all_count = lib.get("counts").and_then(|c| c.get("all")).and_then(Value::as_u64).map(|n| n as usize).unwrap_or(d.games.len());
        for g in d.games.iter().take(24) {
            if !g.art.is_empty() {
                look::preload_image(Path::new(&g.art), 960);
            }
        }
        d.apps = media_apps(&crate::apps::all());
        // Firehold's choices: only read here; written only when you change one in Game options
        let cfg = hearth_ui::settings_file::read_json(&cfg_file());
        d.pins = cfg.get("pins").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect()).unwrap_or_default();
        d.players = cfg.get("players").and_then(Value::as_object).cloned().unwrap_or_default();
        d.play_on = cfg.get("playOn").and_then(Value::as_object).cloned().unwrap_or_default();
        d.screens = screens();
    }
    d.cards = cards(fast, &d.cards);
    let profiles = d.cards.get("profiles").and_then(Value::as_array).cloned().unwrap_or_default();
    d.me = profiles.first().map(|p| s(p, "name").to_string()).unwrap_or_default();
    let sysfx = std::env::var_os("HEARTH_FIREHOLD_SYS_FIXTURE").map(|p| read_json(Path::new(&p))).unwrap_or(Value::Null);
    d.initial = if !s(&sysfx, "initial").is_empty() { s(&sysfx, "initial").to_string() } else { initial_of(&d.me) };
    d.net = if !s(&sysfx, "net").is_empty() { s(&sysfx, "net").to_string() } else { crate::sys::Status::read(false).wifi.map(|_| "Wi-Fi".to_string()).unwrap_or_default() };
    d.media = media();
    d
}

fn initial_of(name: &str) -> String {
    let n = if name.is_empty() { std::env::var("USER").unwrap_or_default() } else { name.to_string() };
    n.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default()
}

/// The home's cards (hearth-firehold-plasma home_cards, in Rust). A stand-in in CI: HEARTH_FIREHOLD_HOME_FIXTURE.
pub fn cards(fast: bool, before: &Value) -> Value {
    if let Some(fx) = std::env::var_os("HEARTH_FIREHOLD_HOME_FIXTURE") {
        return read_json(Path::new(&fx));
    }
    let mut out = if fast { before.as_object().cloned().unwrap_or_default() } else { Map::new() };
    let mut dl = steam_downloads();
    dl.extend(heroic_downloads());
    out.insert("downloads".into(), Value::Array(dl));
    out.insert("osUpdate".into(), json!(Path::new("/run/ostree/staged-deployment").exists()));
    out.insert("controllers".into(), Value::Array(device_batteries()));
    if !fast {
        out.insert("progress".into(), progress());
        out.insert("added".into(), added_times());
        out.insert("profiles".into(), profiles());
        let (also, storage) = also_on();
        out.insert("alsoOn".into(), json!(also));
        out.insert("devices".into(), hearth_devices());
        out.insert("savesToStorage".into(), json!(storage));
    }
    Value::Object(out)
}

fn vdf_values(t: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for l in t.lines() {
        let q: Vec<&str> = l.split('"').collect();
        if q.len() >= 5 && !q[1].is_empty() {
            out.push((q[1].to_string(), q[3].to_string()));
        }
    }
    out
}

fn steam_libraries() -> Vec<PathBuf> {
    let h = home();
    let mut libs = Vec::new();
    for d in [".local/share/Steam", ".steam/steam", ".var/app/com.valvesoftware.Steam/.local/share/Steam"] {
        let Ok(r) = std::fs::canonicalize(h.join(d)) else { continue };
        if !r.join("steamapps").is_dir() {
            continue;
        }
        libs.push(r.join("steamapps"));
        if let Ok(t) = std::fs::read_to_string(r.join("steamapps/libraryfolders.vdf")) {
            for (k, v) in vdf_values(&t) {
                if k == "path" {
                    libs.push(PathBuf::from(v.replace("\\\\", "/")).join("steamapps"));
                }
            }
        }
    }
    let mut seen = Vec::new();
    for l in libs {
        if let Ok(r) = std::fs::canonicalize(&l) {
            if r.is_dir() && !seen.contains(&r) {
                seen.push(r);
            }
        }
    }
    seen
}

fn size_text(b: f64) -> String {
    if b >= 1e9 {
        format!("{:.1} GB", b / 1e9)
    } else {
        format!("{} MB", ((b / 1e6).round() as i64).max(1))
    }
}

fn left_text(secs: f64) -> String {
    let m = ((secs / 60.0).round() as i64).max(1);
    if m < 60 {
        format!("{m} min")
    } else {
        format!("{} h {} min", m / 60, m % 60)
    }
}

fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

/// Steam's downloads from its own files on this PC (each appmanifest's state and byte counts); the time left from
/// the bytes done since the last look (kept in $XDG_RUNTIME_DIR, not a setting).
fn steam_downloads() -> Vec<Value> {
    const INSTALLED: i64 = 4;
    const UPDATE: i64 = 2;
    const RUNNING: i64 = 256;
    const PAUSED: i64 = 512;
    const STARTED: i64 = 1024;
    const DOWNLOADING: i64 = 1_048_576;
    let rates_file = crate::sys::run_dir().join("couch-download-rates.json");
    let before = read_json(&rates_file);
    let now = now_ms() as f64 / 1000.0;
    let mut after = Map::new();
    let mut out = Vec::new();
    for lib in steam_libraries() {
        let Ok(rd) = std::fs::read_dir(&lib) else { continue };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let Some(appid) = name.strip_prefix("appmanifest_").and_then(|x| x.strip_suffix(".acf")) else { continue };
            let Ok(t) = std::fs::read_to_string(e.path()) else { continue };
            let vals: HashMap<String, String> = vdf_values(&t).into_iter().collect();
            let num = |k: &str| vals.get(k).and_then(|v| v.parse::<i64>().ok()).unwrap_or(0);
            let (flags, total, done) = (num("StateFlags"), num("BytesToDownload"), num("BytesDownloaded"));
            if total <= 0 || done >= total || flags & (UPDATE | RUNNING | STARTED | DOWNLOADING | PAUSED) == 0 {
                continue;
            }
            let running = flags & (RUNNING | DOWNLOADING | STARTED) != 0 && flags & PAUSED == 0;
            let mut left = String::new();
            if let Some([t0, d0]) = before.get(appid).and_then(Value::as_array).map(|a| [a.first().and_then(Value::as_f64).unwrap_or(0.0), a.get(1).and_then(Value::as_f64).unwrap_or(0.0)]) {
                if running && now > t0 && done as f64 > d0 {
                    left = format!(" · {}", left_text((total - done) as f64 / ((done as f64 - d0) / (now - t0))));
                }
            }
            if running {
                after.insert(appid.into(), json!([now, done]));
            }
            out.push(json!({"id": format!("steam:{appid}"), "title": vals.get("name").cloned().unwrap_or_else(|| appid.to_string()), "store": "Steam",
                "what": if flags & INSTALLED != 0 { "update" } else { "install" }, "percent": done * 100 / total,
                "state": if running { "running" } else if flags & PAUSED != 0 { "paused" } else { "waiting" },
                "line": format!("Steam · {} of {}{left}", size_text(done as f64), size_text(total as f64))}));
        }
    }
    let _ = std::fs::write(&rates_file, Value::Object(after).to_string());
    out
}

/// Heroic's download list (its own store file).
fn heroic_downloads() -> Vec<Value> {
    let d = read_json(&config_home().join("heroic/store/download-manager.json"));
    let mut out = Vec::new();
    for item in d.get("queue").and_then(Value::as_array).cloned().unwrap_or_default() {
        let p = item.get("params").cloned().unwrap_or(Value::Null);
        let info = p.get("gameInfo").cloned().unwrap_or(Value::Null);
        let title = if !s(&info, "title").is_empty() { s(&info, "title") } else { s(&p, "appName") };
        if title.is_empty() {
            continue;
        }
        let prog = item.get("progress").cloned().unwrap_or(Value::Null);
        let running = s(&item, "status") == "running" || s(&item, "type") == "current";
        let mut line = "Heroic".to_string();
        for k in ["bytes", "eta"] {
            if !s(&prog, k).is_empty() {
                line += &format!(" · {}", s(&prog, k));
            }
        }
        out.push(json!({"id": format!("{}:{}", if s(&p, "runner").is_empty() { "heroic" } else { s(&p, "runner") }, s(&p, "appName")), "title": title, "store": "Heroic",
            "what": if p.get("isUpdate") == Some(&json!(true)) { "update" } else { "install" }, "percent": n(&prog, "percent").map(|x| x as i64).unwrap_or(-1),
            "state": if running { "running" } else { "waiting" }, "line": line}));
    }
    out
}

fn small(p: &Path) -> String {
    std::fs::read_to_string(p).map(|t| t.trim().to_string()).unwrap_or_default()
}

/// Controllers, headsets, mice: the kernel's device batteries (scope Device).
fn device_batteries() -> Vec<Value> {
    let base = std::env::var_os("HEARTH_POWER_SUPPLY").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/sys/class/power_supply"));
    let mut names: Vec<PathBuf> = std::fs::read_dir(&base).map(|r| r.flatten().map(|e| e.path()).collect()).unwrap_or_default();
    names.sort();
    let (mut pads, mut other) = (Vec::new(), Vec::new());
    for p in names {
        if small(&p.join("scope")) != "Device" {
            continue;
        }
        let lvl = small(&p.join("capacity")).parse::<i64>().ok().or_else(|| match small(&p.join("capacity_level")).as_str() {
            "Full" => Some(100),
            "High" => Some(80),
            "Normal" => Some(55),
            "Low" => Some(20),
            "Critical" => Some(5),
            _ => None,
        });
        let Some(lvl) = lvl else { continue };
        let n = p.file_name().map(|x| x.to_string_lossy().into_owned()).unwrap_or_default();
        let model = { let m = small(&p.join("model_name")); if m.is_empty() { n.clone() } else { m } };
        let low = format!("{} {}", n, model).to_lowercase();
        let kind = if low.contains("hidpp") || low.contains("mouse") || low.contains("mx ") {
            "mouse"
        } else if low.contains("keyboard") {
            "keyboard"
        } else if low.contains("headset") || low.contains("headphone") || low.contains("buds") {
            "headset"
        } else {
            "pad"
        };
        let charging = small(&p.join("status")) == "Charging";
        let v = json!({"name": model, "kind": kind, "percent": lvl, "charging": charging, "low": lvl <= 20 && !charging});
        if kind == "pad" { pads.push(v) } else { other.push(v) }
    }
    for (i, d) in pads.iter_mut().enumerate() {
        d["player"] = json!(i + 1);
    }
    pads.extend(other);
    pads
}

/// Where each game is up to, when the game or Beacon says it (hearth-firehold-plasma progress).
fn progress() -> Value {
    let mut out = Map::new();
    if let Ok(rd) = std::fs::read_dir(data_home().join("hearth/progress")) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if let Some(stem) = name.strip_suffix(".json") {
                let v = read_json(&e.path());
                if v.is_object() {
                    out.insert(stem.replacen('_', ":", 1), v);
                }
            }
        }
    }
    let b = data_home().join("beacon");
    let (bp, pt) = (read_json(&b.join("progress.json")), read_json(&b.join("playtime.json")));
    let cfg = read_json(&config_home().join("beacon/config.json"));
    let mods = cfg.get("selected_mod").cloned().unwrap_or(Value::Null);
    let mut slugs: Vec<String> = Vec::new();
    for v in [&bp, &pt, &mods] {
        if let Some(o) = v.as_object() {
            slugs.extend(o.keys().cloned());
        }
    }
    slugs.sort();
    slugs.dedup();
    for slug in slugs {
        if slug.len() > 40 || !slug.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || ":_-".contains(c)) {
            continue;
        }
        let key = format!("beacon:{slug}");
        let mut e = out.get(&key).and_then(Value::as_object).cloned().unwrap_or_default();
        if let Some(o) = bp.get(&slug).and_then(Value::as_object) {
            for (k, v) in o {
                e.entry(k.clone()).or_insert(v.clone());
            }
        }
        if let Some(sec) = pt.get(&slug).and_then(|x| x.get("seconds")).and_then(Value::as_i64) {
            e.entry("hours").or_insert(json!(((sec as f64) / 3600.0).round() as i64));
        }
        if let Some(m) = mods.get(&slug).and_then(Value::as_str).filter(|m| !m.is_empty()) {
            e.entry("mod").or_insert(json!(m));
        }
        e.entry("launcher").or_insert(json!("Beacon"));
        out.insert(key, Value::Object(e));
    }
    Value::Object(out)
}

/// When each Steam game came onto this PC (its manifest's first write): Recently added.
fn added_times() -> Value {
    let mut out = Map::new();
    for lib in steam_libraries() {
        let Ok(rd) = std::fs::read_dir(&lib) else { continue };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let Some(id) = name.strip_prefix("appmanifest_").and_then(|x| x.strip_suffix(".acf")) else { continue };
            if let Ok(m) = e.metadata() {
                let t = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as i64).unwrap_or(0);
                out.insert(format!("steam:{id}"), json!(t));
            }
        }
    }
    Value::Object(out)
}

/// Hearth's profiles (who can be playing), the one in use first.
fn profiles() -> Value {
    let d = read_json(&data_home().join("nimbus/profiles.json"));
    let active = s(&d, "active").to_string();
    let mut list: Vec<Value> = d.get("list").and_then(Value::as_array).cloned().unwrap_or_default().into_iter().filter(|p| !s(p, "id").is_empty()).map(|p| json!({"id": s(&p, "id"), "name": s(&p, "name")})).collect();
    list.sort_by_key(|p| if s(p, "id") == active { 0 } else { 1 });
    Value::Array(list)
}

/// "Also on the ROG Ally · saves in step": your own other handheld, laptop or desktop when Hearth Storage keeps saves
/// in step (hearth-device-status, hearth-link-settings, as Firehold read them).
fn also_on() -> (String, bool) {
    let ls = last_json(&helper("hearth-link-settings", &["status"]));
    let storage = ls.get("storage").cloned().unwrap_or(Value::Null);
    let to_storage = storage.get("backupSaves") == Some(&json!(true));
    if storage.get("savesFollow") != Some(&json!(true)) {
        return (String::new(), to_storage);
    }
    let st = last_json(&helper("hearth-device-status", &["devices"]));
    let name = st.get("devices").and_then(Value::as_array).and_then(|a| {
        a.iter().find(|d| d.get("friend") != Some(&json!(true)) && s(d, "relation") != "family" && ["handheld", "laptop", "desktop"].contains(&d.get("status").map(|x| s(x, "kind")).unwrap_or(""))).map(|d| s(d, "name").to_string())
    });
    (name.unwrap_or_default(), to_storage)
}

/// What's playing (MPRIS, through busctl): the first player that's playing or paused.
pub fn media() -> Option<Media> {
    let names = std::process::Command::new("busctl").args(["--user", "list", "--no-legend", "--acquired"]).output().ok()?;
    let list = String::from_utf8_lossy(&names.stdout);
    for name in list.lines().filter_map(|l| l.split_whitespace().next()).filter(|n| n.starts_with("org.mpris.MediaPlayer2.")) {
        let get = |iface: &str, prop: &str| -> Value {
            std::process::Command::new("busctl")
                .args(["--user", "--json=short", "get-property", name, "/org/mpris/MediaPlayer2", iface, prop])
                .output()
                .ok()
                .and_then(|o| serde_json::from_slice::<Value>(&o.stdout).ok())
                .unwrap_or(Value::Null)
        };
        let status = get("org.mpris.MediaPlayer2.Player", "PlaybackStatus");
        let st = s(&status, "data");
        if st != "Playing" && st != "Paused" {
            continue;
        }
        let md = get("org.mpris.MediaPlayer2.Player", "Metadata");
        let md = md.get("data").cloned().unwrap_or(Value::Null);
        let field = |k: &str| md.get(k).and_then(|v| v.get("data")).cloned().unwrap_or(Value::Null);
        let album = field("xesam:album").as_str().unwrap_or("").to_string();
        let title = field("xesam:title").as_str().unwrap_or("").to_string();
        let len = field("mpris:length").as_i64().unwrap_or(0);
        let pos = get("org.mpris.MediaPlayer2.Player", "Position").get("data").and_then(Value::as_i64).unwrap_or(0);
        let ident = get("org.mpris.MediaPlayer2", "Identity");
        return Some(Media { bus: name.to_string(), app: s(&ident, "data").to_string(), album, title, pos_us: pos, len_us: len, playing: st == "Playing" });
    }
    None
}

pub fn media_do(bus: &str, method: &str) {
    let _ = std::process::Command::new("busctl").args(["--user", "call", bus, "/org/mpris/MediaPlayer2", "org.mpris.MediaPlayer2.Player", method]).stdin(std::process::Stdio::null()).status();
}

/// Plays a game, or opens Hearth's page for it (hearth-firehold, as the QML Firehold did).
pub fn game_do(what: &str, id: &str) {
    let f = look::shell_file("hearth-firehold");
    let _ = std::process::Command::new("python3").arg(f).args([what, id]).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn();
}

fn every(secs: u64, name: &str) -> futures::channel::mpsc::UnboundedReceiver<()> {
    let (tx, rx) = futures::channel::mpsc::unbounded();
    let _ = std::thread::Builder::new().name(name.into()).spawn(move || loop {
        std::thread::sleep(std::time::Duration::from_secs(secs));
        if tx.unbounded_send(()).is_err() {
            return;
        }
    });
    rx
}
/// The Couch's next look at its cards while something downloads (only while it's open: the subscription ends with it).
pub fn every_5s() -> futures::channel::mpsc::UnboundedReceiver<()> {
    every(5, "couch-5s")
}
pub fn every_minute() -> futures::channel::mpsc::UnboundedReceiver<()> {
    every(60, "couch-60s")
}

/// Is something downloading (the Couch looks again every 5 s instead of once a minute)?
pub fn busy(st: &State) -> bool {
    st.data.cards.get("downloads").and_then(Value::as_array).is_some_and(|a| a.iter().any(|d| s(d, "state") == "running"))
}

// ---------------------------------------------------------------- the controller and the keys

/// The rows the focus moves through: the hero's buttons, Continue playing, Recently added.
/// The rows the focus moves through (Home.qml): 0 the hero's buttons, 1 Continue playing, 2 Recently added, 3 Watch
/// and listen, 4 Beacon, 5 Steam, 6 From your Hearth.
pub fn rows(st: &State) -> [usize; 7] {
    let now = now_ms();
    let g = continue_game(&st.data.games);
    let skip = g.map(|g| g.id.clone()).unwrap_or_default();
    let added = st.data.cards.get("added").cloned().unwrap_or(Value::Null);
    [
        if g.is_some() { 4 } else { 1 },
        continue_row(&st.data.games, &st.data.pins, &skip, 5).len(),
        added_row(&st.data.games, &added, now, 5).len(),
        st.data.apps.len().min(8),
        launcher_row(&st.data.games, &added).len().min(6),
        steam_row(&st.data.games).len(),
        devices(&st.data.cards).len(),
    ]
}

fn steam_row(games: &[Game]) -> Vec<&Game> {
    let mut v: Vec<&Game> = games.iter().filter(|g| g.source == "steam" && g.installed).collect();
    v.sort_by(|a, b| b.last_played.cmp(&a.last_played));
    v.truncate(7);
    v
}

fn devices(cards: &Value) -> Vec<Value> {
    cards.get("devices").and_then(Value::as_array).cloned().unwrap_or_default().into_iter().take(3).collect()
}

pub enum Act {
    None,
    Close,
    Play(String),
    Page(String),
    /// a media app (its .desktop id)
    App(String),
    /// in a window on the Desk (Game options' Open in a window)
    Window(String),
    Uninstall(String),
    /// a device's Help or Wake (hearth-device-status, hearth-link-settings)
    Device(String, String),
}

/// The game a tile stands for (rows 0-2, 4 and 5).
pub fn row_game(st: &State, row: usize, col: usize) -> Option<Game> {
    let now = now_ms();
    let g = continue_game(&st.data.games).cloned();
    let skip = g.as_ref().map(|g| g.id.clone()).unwrap_or_default();
    let added = st.data.cards.get("added").cloned().unwrap_or(Value::Null);
    match row {
        0 => g,
        1 => continue_row(&st.data.games, &st.data.pins, &skip, 5).get(col).map(|g| (*g).clone()),
        2 => added_row(&st.data.games, &added, now, 5).get(col).map(|(g, _)| (*g).clone()),
        4 => launcher_row(&st.data.games, &added).get(col).map(|g| (*g).clone()),
        5 => steam_row(&st.data.games).get(col).map(|g| (*g).clone()),
        _ => None,
    }
}

// ---------------------------------------------------------------- Library (board 3's page)

fn heroic(g: &Game) -> bool {
    ["gog", "epic", "amazon"].contains(&g.source.as_str())
}

/// The filter chips with their counts (Library.qml): All, Installed always; the others when they have games.
pub fn lib_chips(d: &Data) -> Vec<(String, String, usize)> {
    let l = &d.games;
    let c = |f: &dyn Fn(&Game) -> bool| l.iter().filter(|g| f(g)).count();
    let v = vec![
        ("all".to_string(), "All".to_string(), d.all_count.max(l.len())),
        ("installed".into(), "Installed".into(), c(&|g| g.installed)),
        ("steam".into(), "Steam".into(), c(&|g| g.source == "steam")),
        ("beacon".into(), "Beacon".into(), c(&|g| g.source == "beacon")),
        ("heroic".into(), "Heroic".into(), c(&heroic)),
        ("winapp".into(), "Windows apps".into(), c(&|g| g.kind == "winapp")),
        ("yours".into(), "Your games".into(), c(&|g| g.kind == "yours")),
        ("emu".into(), "Emulators".into(), c(&|g| g.kind == "emu")),
    ];
    v.into_iter().filter(|x| x.0 == "all" || x.0 == "installed" || x.2 > 0).collect()
}

/// The games under a chip (firehold.js libraryOrder and filterGames): installed first, played last first, then A-Z.
pub fn lib_games<'a>(d: &'a Data, filter: &str, query: &str) -> Vec<&'a Game> {
    let q = query.to_lowercase();
    let mut v: Vec<&Game> = d
        .games
        .iter()
        .filter(|g| match filter {
            "" | "all" => true,
            "installed" => g.installed,
            "beacon" => g.source == "beacon",
            "heroic" => heroic(g),
            k => g.kind == k,
        })
        .filter(|g| q.is_empty() || g.title.to_lowercase().contains(&q))
        .collect();
    v.sort_by(|a, b| {
        let rank = |g: &Game| if g.installed { 0 } else { 1 };
        rank(a).cmp(&rank(b)).then_with(|| if a.installed && b.installed { b.last_played.cmp(&a.last_played) } else { std::cmp::Ordering::Equal }).then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
    });
    v
}

fn lib_tag(g: &Game) -> String {
    if heroic(g) {
        format!("{} · Heroic", g.store)
    } else if g.dev_build {
        format!("{} · dev build", g.store)
    } else if !g.tag.is_empty() && g.tag.starts_with("Beacon") {
        g.tag.clone()
    } else {
        g.store.clone()
    }
}

const LIB_COLS: usize = 6;

/// A press on the Library: the tiles six a row; up from the first row onto the chips, where left and right pick one.
fn lib_press(st: &mut State, k: &str) -> Act {
    let chips = lib_chips(&st.data);
    let filter = if st.lib_filter.is_empty() { "all".to_string() } else { st.lib_filter.clone() };
    let n = lib_games(&st.data, &filter, &st.query).len();
    match (st.lib_cur, k) {
        (None, "left") | (None, "right") => {
            let i = chips.iter().position(|c| c.0 == filter).unwrap_or(0) as i32 + if k == "left" { -1 } else { 1 };
            st.lib_filter = chips[i.clamp(0, chips.len() as i32 - 1) as usize].0.clone();
        }
        (None, "down") | (None, "a") if n > 0 => st.lib_cur = Some(0),
        (Some(c), "left") => st.lib_cur = Some(c.saturating_sub(1)),
        (Some(c), "right") => st.lib_cur = Some((c + 1).min(n.saturating_sub(1))),
        (Some(c), "up") => st.lib_cur = if c < LIB_COLS { None } else { Some(c - LIB_COLS) },
        (Some(c), "down") => st.lib_cur = Some((c + LIB_COLS).min(n.saturating_sub(1))),
        (Some(c), "a") => return lib_games(&st.data, &filter, &st.query).get(c).map(|g| Act::Play(g.id.clone())).unwrap_or(Act::None),
        (Some(c), "x") => {
            if let Some(g) = lib_games(&st.data, &filter, &st.query).get(c).map(|g| (*g).clone()) {
                st.options = Some(g);
                st.opt_row = 0;
                st.confirm = false;
            }
        }
        (_, "y") => st.searching = true,
        (_, "lb") => st.tab = st.tab.saturating_sub(1),
        (_, "rb") => st.tab = (st.tab + 1).min(TABS.len() - 1),
        (_, "b") => {
            if st.searching {
                st.searching = false;
            } else {
                st.tab = 0;
            }
        }
        _ => {}
    }
    Act::None
}

/// Typing in the Library's search (Y): letters and digits, Backspace; Enter or Esc ends it.
pub fn lib_type(st: &mut State, t: &str) {
    match t {
        "\u{8}" => {
            st.query.pop();
        }
        "\n" | "\u{1b}" => st.searching = false,
        _ => {
            if t.chars().all(|c| !c.is_control()) && st.query.chars().count() < 40 {
                st.query.push_str(t);
            }
        }
    }
    st.lib_cur = None;
}

// ---------------------------------------------------------------- Game options (board 3)

pub const OPTS: [&str; 9] = ["play", "playOn", "window", "layout", "pin", "saves", "who", "page", "uninstall"];

fn cfg_file() -> PathBuf {
    config_home().join("nimbus/firehold.json")
}



/// One of Firehold's choices, as you just changed it: merged into firehold.json (atomic, a .bak; red flag 9).
fn set_cfg(key: &str, value: Value) {
    let path = cfg_file();
    let key = key.to_string();
    let _ = std::thread::Builder::new().name("couch-setting".into()).spawn(move || {
        let _ = hearth_ui::settings_file::update_json(&path, |m| {
            if m.get(&key) != Some(&value) {
                m.insert(key, value);
            }
        });
    });
}

/// The screens and their modes: labwc's outputs (wlr-randr); a TV is one Hearth was told is a TV
/// (HEARTH_FIREHOLD_TV_SCREENS) or whose name says so; the rest are monitors on the Desk.
pub fn screens() -> Vec<(String, String, String)> {
    let tv_names = std::env::var("HEARTH_FIREHOLD_TV_SCREENS").unwrap_or_default();
    let mut out = Vec::new();
    if let Some(list) = std::env::var("HEARTH_FIREHOLD_SCREENS").ok().filter(|v| !v.is_empty()) {
        for n in list.split(',') {
            out.push(n.trim().to_string());
        }
    } else if let Ok(o) = std::process::Command::new("wlr-randr").arg("--json").output() {
        let v: Value = serde_json::from_slice(&o.stdout).unwrap_or(Value::Null);
        for x in v.as_array().cloned().unwrap_or_default() {
            if x.get("enabled") != Some(&json!(false)) {
                out.push(format!("{}\t{} {}", s(&x, "name"), s(&x, "make"), s(&x, "model")));
            }
        }
    }
    let mut v: Vec<(String, String, String)> = out
        .into_iter()
        .map(|e| {
            let (name, model) = e.split_once('\t').map(|(a, b)| (a.to_string(), b.to_string())).unwrap_or((e.clone(), String::new()));
            let tv = tv_names.split(',').any(|t| !t.is_empty() && t.trim() == name) || model.to_lowercase().contains(" tv");
            (name, if tv { "TV".to_string() } else { "Monitor".to_string() }, if tv { "Couch".to_string() } else { "Desk".to_string() })
        })
        .collect();
    // the TV first, as the mockup has it
    v.sort_by_key(|x| if x.1 == "TV" { 0 } else { 1 });
    v
}

fn profiles_of(st: &State) -> Vec<(String, String)> {
    st.data.cards.get("profiles").and_then(Value::as_array).map(|a| a.iter().map(|p| (s(p, "id").to_string(), s(p, "name").to_string())).collect()).unwrap_or_default()
}

fn who_index(st: &State, g: &Game) -> usize {
    let ps = profiles_of(st);
    let who = st.data.players.get(&g.id).and_then(Value::as_str).map(str::to_string).or_else(|| ps.first().map(|p| p.0.clone())).unwrap_or_default();
    ps.iter().position(|p| p.0 == who).unwrap_or(0)
}

fn play_on_index(st: &State, g: &Game) -> usize {
    let on = st.data.play_on.get(&g.id).and_then(Value::as_str).unwrap_or("");
    st.data.screens.iter().position(|x| x.0 == on).unwrap_or(0)
}

/// A row's line in Game options (GameOptions.qml sub).
pub fn opt_sub(st: &State, g: &Game, what: &str) -> String {
    let p = st.data.cards.get("progress").and_then(|x| x.get(&g.id)).cloned().unwrap_or(Value::Null);
    match what {
        "play" => "On the screen you're looking at".into(),
        "playOn" => "Starts there in that screen's mode".into(),
        "window" => "On the Desk, next to your other apps".into(),
        "layout" => if !s(&p, "layout").is_empty() { s(&p, "layout").into() } else if g.source == "winapp" { "The game wants a mouse · Hearth's layout for it".into() } else { "Steam Input or Hearth's layout for this game".into() },
        "pin" => "Keeps it at the front of Continue playing".into(),
        "saves" => if !s(&p, "saves").is_empty() { s(&p, "saves").into() } else if g.saves_backed_up { "Backed up by Saved Games".into() } else if g.cloud_saves { "Kept by Steam Cloud".into() } else { "Not backed up yet".into() },
        "who" => {
            let ps = profiles_of(st);
            let i = who_index(st, g);
            match ps.get(i) {
                Some(_) if i == 0 => "Your profile · your own saves and layout".to_string(),
                Some(x) => format!("{}'s profile · {} own saves and layout", x.1, if x.1.to_lowercase() == "dad" { "his" } else if x.1.to_lowercase() == "mom" || x.1.to_lowercase() == "mum" { "her" } else { "their" }),
                None => String::new(),
            }
        }
        "page" => "Saves, screenshots, add-ons, Proton version, files".into(),
        "uninstall" => "Asks first · saves stay on Hearth Storage".into(),
        _ => String::new(),
    }
}

fn opt_title(what: &str) -> &'static str {
    match what {
        "play" => "Play",
        "playOn" => "Play on",
        "window" => "Open in a window",
        "layout" => "Controller layout",
        "pin" => "Pin to Home",
        "saves" => "Saves",
        "who" => "Who's playing",
        "page" => "Game page",
        _ => "Uninstall…",
    }
}

fn set_pin(st: &mut State, g: &Game, on: bool) {
    let mut l: Vec<String> = st.data.pins.iter().filter(|x| **x != g.id).cloned().collect();
    if on {
        l.insert(0, g.id.clone());
    }
    l.truncate(12);
    if l != st.data.pins {
        st.data.pins = l.clone();
        set_cfg("pins", json!(l));
    }
}

fn change(st: &mut State, g: &Game, what: &str, d: i32) {
    match what {
        "playOn" if st.data.screens.len() > 1 => {
            let n = st.data.screens.len() as i32;
            let i = ((play_on_index(st, g) as i32 + d + n) % n) as usize;
            st.data.play_on.insert(g.id.clone(), json!(st.data.screens[i].0));
            set_cfg("playOn", Value::Object(st.data.play_on.clone()));
        }
        "who" => {
            let ps = profiles_of(st);
            if ps.len() > 1 {
                let n = ps.len() as i32;
                let i = ((who_index(st, g) as i32 + d + n) % n) as usize;
                st.data.players.insert(g.id.clone(), json!(ps[i].0));
                set_cfg("players", Value::Object(st.data.players.clone()));
            }
        }
        "pin" => set_pin(st, g, d > 0),
        _ => {}
    }
}

/// A press while Game options is open: it has the controller.
fn options_press(st: &mut State, k: &str) -> Act {
    let Some(g) = st.options.clone() else { return Act::None };
    if st.confirm {
        match k {
            "a" => {
                st.confirm = false;
                st.options = None;
                return Act::Uninstall(g.id);
            }
            "b" => st.confirm = false,
            _ => {}
        }
        return Act::None;
    }
    let what = OPTS[st.opt_row.min(OPTS.len() - 1)];
    match k {
        "up" => st.opt_row = st.opt_row.saturating_sub(1),
        "down" => st.opt_row = (st.opt_row + 1).min(OPTS.len() - 1),
        "left" | "right" => change(st, &g, what, if k == "left" { -1 } else { 1 }),
        "b" | "x" => st.options = None,
        "a" => return options_pick(st, &g, what),
        _ => {}
    }
    Act::None
}

pub fn options_pick(st: &mut State, g: &Game, what: &str) -> Act {
    match what {
        "play" | "playOn" => {
            st.options = None;
            Act::Play(g.id.clone())
        }
        "window" => {
            st.options = None;
            Act::Window(g.id.clone())
        }
        "pin" => {
            let on = !st.data.pins.contains(&g.id);
            set_pin(st, g, on);
            Act::None
        }
        "who" => {
            change(st, g, "who", 1);
            Act::None
        }
        "uninstall" => {
            st.confirm = true;
            Act::None
        }
        _ => {
            st.options = None;
            Act::Page(g.id.clone())
        }
    }
}

/// Uninstall: Steam asks first itself; anything else opens Hearth's game page, where Uninstall asks first.
pub fn uninstall(id: &str) {
    if let Some(app) = id.strip_prefix("steam:").filter(|a| a.chars().all(|c| c.is_ascii_digit())) {
        let _ = std::process::Command::new("steam").arg(format!("steam://uninstall/{app}")).stdin(std::process::Stdio::null()).spawn();
    } else {
        game_do("page", id);
    }
}

/// One press: "up", "down", "left", "right", "a", "b", "x", "y", "lb", "rb".
pub fn press(st: &mut State, k: &str) -> Act {
    if st.options.is_some() {
        return options_press(st, k);
    }
    if st.tab == 1 {
        return lib_press(st, k);
    }
    let r = rows(st);
    match k {
        "up" | "down" => {
            let mut row = st.row as i32;
            loop {
                row += if k == "up" { -1 } else { 1 };
                if row < 0 || row as usize >= r.len() || r[row as usize] > 0 {
                    break;
                }
            }
            if row >= 0 && (row as usize) < r.len() {
                st.row = row as usize;
                st.col = st.col.min(r[st.row].saturating_sub(1));
            }
        }
        "left" => st.col = st.col.saturating_sub(1),
        "right" => st.col = (st.col + 1).min(r[st.row].saturating_sub(1)),
        "lb" => st.tab = st.tab.saturating_sub(1),
        "rb" => st.tab = (st.tab + 1).min(TABS.len() - 1),
        "b" => {
            if st.row > 0 {
                st.row = 0;
                st.col = 0;
            } else {
                return Act::Close;
            }
        }
        "a" => return activate(st, st.row, st.col),
        "x" => {
            if let Some(g) = row_game(st, st.row, st.col) {
                st.options = Some(g);
                st.opt_row = 0;
                st.confirm = false;
            }
        }
        _ => {}
    }
    Act::None
}

pub fn activate(st: &mut State, row: usize, col: usize) -> Act {
    st.row = row;
    st.col = col;
    let now = now_ms();
    let g = continue_game(&st.data.games).cloned();
    let skip = g.as_ref().map(|g| g.id.clone()).unwrap_or_default();
    match row {
        0 => match (&g, col) {
            (Some(g), 0) => Act::Play(g.id.clone()),
            (Some(g), 1) => Act::Window(g.id.clone()),
            (Some(g), 2) => Act::Page(g.id.clone()),
            (Some(g), _) => {
                st.options = Some(g.clone());
                st.opt_row = 0;
                st.confirm = false;
                Act::None
            }
            (None, _) => {
                st.tab = 1;
                Act::None
            }
        },
        1 => continue_row(&st.data.games, &st.data.pins, &skip, 5).get(col).map(|g| Act::Play(g.id.clone())).unwrap_or(Act::None),
        2 => {
            let added = st.data.cards.get("added").cloned().unwrap_or(Value::Null);
            added_row(&st.data.games, &added, now, 5).get(col).map(|(g, _)| if g.installed { Act::Play(g.id.clone()) } else { Act::Page(g.id.clone()) }).unwrap_or(Act::None)
        }
        3 => st.data.apps.get(col).map(|m| Act::App(m.id.clone())).unwrap_or(Act::None),
        4 => {
            let added = st.data.cards.get("added").cloned().unwrap_or(Value::Null);
            launcher_row(&st.data.games, &added).get(col).map(|g| if g.installed { Act::Play(g.id.clone()) } else { Act::Page(g.id.clone()) }).unwrap_or(Act::None)
        }
        5 => steam_row(&st.data.games).get(col).map(|g| Act::Play(g.id.clone())).unwrap_or(Act::None),
        6 => devices(&st.data.cards).get(col).map(|d| { let (_, _, a, _) = device_card(d, now); if a.is_empty() { Act::None } else { Act::Device(a, s(d, "id").to_string()) } }).unwrap_or(Act::None),
        _ => Act::None,
    }
}

/// A device's Help (its remote desktop, then Moonlight) or Wake, as Firehold did.
pub fn device_do(action: &str, id: &str) {
    if id.len() < 16 || !id.chars().all(|c| c.is_ascii_hexdigit()) {
        return;
    }
    let id = id.to_string();
    let action = action.to_string();
    let _ = std::thread::Builder::new().name("couch-device".into()).spawn(move || {
        if action == "wake" {
            let _ = helper("hearth-device-status", &["wake", &id]);
        } else if action == "help" {
            let r = last_json(&helper("hearth-link-settings", &["remote", &id]));
            if r.get("on") == Some(&json!(true)) {
                let _ = std::process::Command::new("sh").args(["-c", "command -v moonlight >/dev/null && exec moonlight || exec flatpak run com.moonlight_stream.Moonlight"]).stdin(std::process::Stdio::null()).spawn();
            }
        }
    });
}

// ---------------------------------------------------------------- drawing (board 1, at 1920 x 1080 and scaled)

fn w(f: Font, weight: font::Weight) -> Font {
    Font { weight, ..f }
}

fn boxed<'a>(e: impl Into<Element<'a, Message>>, bg: Color, r: f32, line: Option<Color>) -> container::Container<'a, Message> {
    container(e).style(move |_| container::Style { background: Some(bg.into()), border: Border { color: line.unwrap_or(Color::TRANSPARENT), width: if line.is_some() { 1.0 } else { 0.0 }, radius: r.into() }, ..Default::default() })
}


/// The game's own art, or the mockup's gradient in its colours (a game Hearth has no picture for).
fn art<'a>(g: &Game, wd: Length, ht: Length, r: f32) -> Element<'a, Message> {
    let inner: Element<'a, Message> = if !g.art.is_empty() && Path::new(&g.art).is_file() {
        image(look::image_handle(Path::new(&g.art))).width(Length::Fill).height(Length::Fill).content_fit(iced::ContentFit::Cover).into()
    } else {
        let h = g.title.bytes().fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
        let c1 = Color::from_rgb8(0x20 + (h % 40) as u8, 0x1c + ((h >> 8) % 30) as u8, 0x2a + ((h >> 16) % 40) as u8);
        let c2 = Color::from_rgb8(0x90 + (h % 90) as u8, 0x50 + ((h >> 5) % 70) as u8, 0x28 + ((h >> 11) % 50) as u8);
        container(Space::new()).width(Length::Fill).height(Length::Fill).style(move |_| container::Style { background: Some(Background::Gradient(iced::Gradient::Linear(iced::gradient::Linear::new(iced::Radians(2.4)).add_stop(0.0, c1).add_stop(1.0, c2)))), ..Default::default() }).into()
    };
    container(inner).width(wd).height(ht).clip(true).style(move |_| container::Style { border: border::rounded(r), ..Default::default() }).into()
}

fn ring<'a>(e: Element<'a, Message>, on: bool, r: f32, k: f32) -> Element<'a, Message> {
    let c = if on { P::ac() } else { Color::TRANSPARENT };
    container(e).padding(4.0 * k).style(move |_| container::Style { border: Border { color: c, width: 3.0 * k, radius: (r + 4.0 * k).into() }, ..Default::default() }).into()
}

fn chip<'a>(l: &look::Look, t: String, size: f32, fg: Color, bg: Color, k: f32) -> Element<'a, Message> {
    boxed(text(t).size(size).color(fg).font(w(l.font, font::Weight::Bold)), bg, 6.0 * k, None).padding(Padding { top: 3.0 * k, bottom: 3.0 * k, left: 8.0 * k, right: 8.0 * k }).into()
}

fn bar<'a>(pct: f64, k: f32, track: Color) -> Element<'a, Message> {
    let p = (pct.clamp(0.0, 100.0) / 100.0) as f32;
    let fill: Element<'a, Message> = if p > 0.0 { boxed(Space::new(), P::ac(), 3.0 * k, None).width(Length::FillPortion(((p * 1000.0) as u16).max(1))).height(Length::Fixed(6.0 * k)).into() } else { Space::new().width(Length::Fixed(0.0)).into() };
    let rest: Element<'a, Message> = if p < 1.0 { Space::new().width(Length::FillPortion((((1.0 - p) * 1000.0) as u16).max(1))).into() } else { Space::new().width(Length::Fixed(0.0)).into() };
    boxed(row![fill, rest], track, 3.0 * k, None).width(Length::Fill).height(Length::Fixed(6.0 * k)).into()
}

fn tile<'a>(s0: &Shell, g: &Game, line: String, badge: Option<(String, Color)>, corner: bool, progress: Option<f64>, on: bool, row_i: usize, col: usize, k: f32) -> Element<'a, Message> {
    tile_sized(s0, g, None, line, badge, corner, progress, on, row_i, col, k, (230.0, 118.0, 18.0, 13.5))
}

/// A tile's store tag (GameTile.qml): Hearth's own, else the store, with " · Heroic" for the stores Heroic runs.
pub fn tile_tag(g: &Game) -> String {
    if !g.tag.is_empty() {
        g.tag.clone()
    } else if ["gog", "epic", "amazon"].contains(&g.source.as_str()) {
        format!("{} · Heroic", g.store)
    } else if g.store.is_empty() {
        g.source.clone()
    } else {
        g.store.clone()
    }
}

/// A game tile of a given size (w, h, the name's size, the line's size); `label`: its own corner label.
#[allow(clippy::too_many_arguments)]
fn tile_sized<'a>(s0: &Shell, g: &Game, label: Option<String>, line: String, badge: Option<(String, Color)>, corner: bool, progress: Option<f64>, on: bool, row_i: usize, col: usize, k: f32, size: (f32, f32, f32, f32)) -> Element<'a, Message> {
    let l = &s0.look;
    let (tw, th) = (size.0 * k, size.1 * k);
    let store = label.unwrap_or_else(|| tile_tag(g));
    let mut layers: Vec<Element<'a, Message>> = vec![art(g, Length::Fixed(tw), Length::Fixed(th), 12.0 * k)];
    layers.push(container(chip(l, store, 12.0 * k, Color::WHITE, hex("#99000000"), k)).padding(10.0 * k).align_bottom(Length::Fill).into());
    if let Some((b, c)) = badge.filter(|_| corner) {
        layers.push(container(chip(l, b, 11.0 * k, c, hex("#b3000000"), k)).padding(10.0 * k).align_right(Length::Fill).into());
    }
    if let Some(pc) = progress.filter(|p| *p >= 0.0) {
        let p = (pc.clamp(0.0, 100.0) / 100.0) as f32;
        let fill: Element<'a, Message> = boxed(Space::new(), P::ac(), 0.0, None).width(Length::Fixed((tw * p).max(1.0))).height(Length::Fixed(4.0 * k)).into();
        layers.push(container(fill).align_bottom(Length::Fill).into());
    }
    let pic = container(Stack::with_children(layers)).width(tw).height(th).clip(true).style(move |_| container::Style { border: border::rounded(12.0 * k), ..Default::default() });
    let body = column![
        ring(pic.into(), on, 12.0 * k, k),
        {
            let mut c = column![text(g.title.clone()).size(size.2 * k).color(P::tx()).font(w(l.font, font::Weight::Semibold))].spacing(2.0 * k).padding(Padding { left: 4.0 * k, ..Padding::ZERO });
            if !line.is_empty() {
                c = c.push(text(line).size(size.3 * k).color(P::mut_()).font(l.font));
            }
            c
        }
    ]
    .spacing(6.0 * k)
    .width(Length::Fixed(tw + 8.0 * k));
    mouse_area(body).on_press(Message::CouchAt(row_i, col)).into()
}

fn head<'a>(l: &look::Look, title: &str, note: String, k: f32) -> Element<'a, Message> {
    row![text(title.to_string()).size(25.0 * k).color(P::tx()).font(w(l.font, font::Weight::Semibold)), Space::new().width(Length::Fill), text(note).size(16.0 * k).color(P::mut_()).font(l.font)].align_y(Alignment::Center).width(Length::Fill).into()
}

fn hint<'a>(l: &look::Look, key: &str, label: &str, k: f32) -> Element<'a, Message> {
    let wide = key.chars().count() > 1;
    let kc = key_color(if wide { "" } else { key });
    let disc = container(text(key.to_string()).size((if wide { 12.0 } else { 15.0 }) * k).color(if wide { P::ink() } else { Color::WHITE }).font(w(l.font, font::Weight::Bold)))
        .center_x(Length::Fixed((if wide { 50.0 } else { 32.0 }) * k))
        .center_y(Length::Fixed(32.0 * k))
        .style(move |_| container::Style { background: Some(kc.into()), border: border::rounded(16.0 * k), ..Default::default() });
    row![disc, text(label.to_string()).size(21.0 * k).color(P::tx()).font(l.font)].spacing(10.0 * k).align_y(Alignment::Center).into()
}

fn pill<'a>(l: &look::Look, lead: Option<(Color, bool)>, t: String, k: f32) -> Element<'a, Message> {
    let mut r = Row::new().spacing(8.0 * k).align_y(Alignment::Center);
    if let Some((c, ring_)) = lead {
        let d = if ring_ { 14.0 } else { 8.0 } * k;
        r = r.push(container(Space::new()).width(d).height(d).style(move |_| container::Style {
            background: if ring_ { None } else { Some(c.into()) },
            border: Border { color: c, width: if ring_ { 2.5 * k } else { 0.0 }, radius: (d / 2.0).into() },
            ..Default::default()
        }));
    }
    r = r.push(text(t).size(17.0 * k).color(P::tx()).font(w(l.font, font::Weight::Semibold)));
    boxed(r, P::pill(), 22.0 * k, None).padding(Padding { top: 9.0 * k, bottom: 9.0 * k, left: 18.0 * k, right: 18.0 * k }).into()
}

pub fn view(s0: &Shell) -> Element<'_, Message> {
    let st = &s0.couch;
    let l = &s0.look;
    let sz = s0.screen_size;
    let k = if sz.width > 0.0 { (sz.width / 1920.0).min(sz.height.max(1.0) / 1080.0).max(0.5) } else { 1.0 };
    let now = now_ms();
    let d = &st.data;
    let cards = &d.cards;
    let prog = cards.get("progress").cloned().unwrap_or(Value::Null);
    let added = cards.get("added").cloned().unwrap_or(Value::Null);
    let downloads = cards.get("downloads").and_then(Value::as_array).cloned().unwrap_or_default();
    let dl_map: HashMap<String, Value> = downloads.iter().map(|x| (s(x, "id").to_string(), x.clone())).collect();
    let ctrls = cards.get("controllers").and_then(Value::as_array).cloned().unwrap_or_default();
    let game = continue_game(&d.games).cloned();
    let gp = game.as_ref().and_then(|g| prog.get(&g.id)).cloned().unwrap_or(Value::Null);
    let sel = |r: usize, c: usize| st.row == r && st.col == c;

    // ---- the top bar
    // Firehold's own tile (Logo.qml): its flame drawn on the accent colour
    let flame_svg = iced::widget::svg::Handle::from_memory(&br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M12 3 C 12 7 7 9 7 14 A 5 5 0 0 0 17 14 C 17 11 15 9.5 14.5 8 C 14 10 13 11 12 11 C 12.5 8 12.5 5 12 3 Z" fill="none" stroke="#2a1206" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"/></svg>"##[..]);
    let flame = container(iced::widget::svg(flame_svg).width(Length::Fixed(26.0 * k)).height(Length::Fixed(26.0 * k))).center_x(Length::Fixed(44.0 * k)).center_y(Length::Fixed(44.0 * k)).style(move |_| container::Style { background: Some(P::ac().into()), border: border::rounded(12.0 * k), ..Default::default() });
    let mut tabs = Row::new().spacing(30.0 * k).align_y(Alignment::Center);
    for (i, t) in TABS.iter().enumerate() {
        let on = st.tab == i;
        let label = text(t.to_string()).size(24.0 * k).color(if on { P::tx() } else { hex("#9a928b") }).font(w(l.font, if on { font::Weight::Semibold } else { font::Weight::Medium }));
        let under: Element<'_, Message> = if on { boxed(Space::new(), P::ac(), 2.0 * k, None).width(Length::Fill).height(3.0 * k).into() } else { Space::new().height(3.0 * k).into() };
        tabs = tabs.push(mouse_area(column![label, under].spacing(6.0 * k).width(Length::Shrink)).on_press(Message::CouchTab(i)));
    }
    let mut right = Row::new().spacing(16.0 * k).align_y(Alignment::Center);
    let running = downloads.iter().filter(|x| s(x, "state") == "running").count();
    if !downloads.is_empty() {
        let n_ = if running > 0 { running } else { downloads.len() };
        right = right.push(pill(l, Some((P::ac(), true)), format!("{n_} download{}", if n_ == 1 { "" } else { "s" }), k));
    }
    let pads = pads_pill(&ctrls);
    if !pads.is_empty() {
        right = right.push(boxed(row![look::icon::<Message>("pad", 18.0 * k, P::tx()), text(pads).size(17.0 * k).color(P::tx()).font(w(l.font, font::Weight::Semibold))].spacing(8.0 * k).align_y(Alignment::Center), P::pill(), 22.0 * k, None).padding(Padding { top: 9.0 * k, bottom: 9.0 * k, left: 18.0 * k, right: 18.0 * k }));
    }
    right = right.push(mouse_area(pill(l, Some((P::ac(), false)), "Couch · on the TV".into(), k)).on_press(Message::CouchClose));
    if !d.net.is_empty() {
        right = right.push(text(d.net.clone()).size(19.0 * k).color(P::mut_()).font(l.font));
    }
    right = right.push(text(s0.clock.clone()).size(24.0 * k).color(P::tx()).font(w(l.font, font::Weight::Bold)));
    let initial = if d.initial.is_empty() { "?".to_string() } else { d.initial.clone() };
    right = right.push(container(text(initial).size(19.0 * k).color(P::tx()).font(w(l.font, font::Weight::Bold))).center_x(Length::Fixed(42.0 * k)).center_y(Length::Fixed(42.0 * k)).style(move |_| container::Style { background: Some(hex("#2a2422").into()), border: border::rounded(21.0 * k), ..Default::default() }));
    let top = row![flame, Space::new().width(34.0 * k), tabs, Space::new().width(Length::Fill), right].align_y(Alignment::Center).height(Length::Fixed(64.0 * k));

    // ---- the hero
    let hero_h = 380.0 * k;
    let hero: Element<'_, Message> = {
        let mut col = Column::new().spacing(0).width(Length::Fixed(1150.0 * k));
        let lead = match &game {
            Some(g) => format!("CONTINUE · {} ON THIS PC", ago_caps(g.last_played, now)),
            None => "WELCOME TO FIREHOLD".into(),
        };
        col = col.push(text(lead).size(19.0 * k).color(P::ac2()).font(w(l.font, font::Weight::Bold)));
        let series = s(&gp, "series").to_string();
        if !series.is_empty() {
            col = col.push(Space::new().height(18.0 * k)).push(text(series).size(23.0 * k).color(hex("#e7d9cc")).font(w(l.font, font::Weight::Semibold)));
        } else {
            col = col.push(Space::new().height(14.0 * k));
        }
        col = col.push(text(game.as_ref().map(|g| g.title.clone()).unwrap_or_else(|| "Your games, all in one place".into())).size(68.0 * k).color(P::tx()).font(w(l.font, font::Weight::ExtraBold)));
        let ch = chapter_line(&gp);
        if !ch.is_empty() {
            col = col.push(Space::new().height(12.0 * k)).push(text(ch).size(22.0 * k).color(hex("#f0e4d8")).font(w(l.font, font::Weight::Bold)));
        }
        col = col.push(Space::new().height(8.0 * k));
        let det = match &game {
            Some(g) => details_line(g, &gp, cards.get("savesToStorage") == Some(&json!(true))),
            None => "Steam, Heroic, Beacon, emulators and your own games".into(),
        };
        col = col.push(text(det).size(18.0 * k).color(hex("#cdbfb2")).font(l.font));
        col = col.push(Space::new().height(24.0 * k));
        let labels: Vec<String> = if game.is_some() { vec!["▶  Continue".into(), "Open in a window".into(), "Game page".into(), "⋯".into()] } else { vec!["Open the Library".into()] };
        let mut btns = Row::new().spacing(14.0 * k).align_y(Alignment::Center);
        for (i, t) in labels.into_iter().enumerate() {
            let primary = i == 0;
            let wide = if t == "⋯" { 22.0 } else { 30.0 } * k;
            let b = boxed(text(t).size(22.0 * k).color(if primary { P::ink() } else { P::tx() }).font(w(l.font, font::Weight::Bold)), if primary { P::ac() } else { P::btn() }, 14.0 * k, None)
                .padding(Padding { left: wide, right: wide, ..Padding::ZERO })
                .center_y(Length::Fixed(60.0 * k));
            btns = btns.push(mouse_area(ring(b.into(), sel(0, i), 14.0 * k, k)).on_press(Message::CouchAt(0, i)));
        }
        col = col.push(btns);
        let text_side = container(col).padding(Padding { top: 40.0 * k, left: 48.0 * k, ..Padding::ZERO });
        // the side panel: where the campaign is, the hours, the other device
        let mut layers: Vec<Element<'_, Message>> = Vec::new();
        let base = container(Space::new()).width(Length::Fill).height(Length::Fill).style(move |_| container::Style { background: Some(Background::Gradient(iced::Gradient::Linear(iced::gradient::Linear::new(iced::Radians(std::f32::consts::FRAC_PI_2)).add_stop(0.0, hex("#2d1a3a")).add_stop(0.55, hex("#6a3022")).add_stop(1.0, hex("#b8582a"))))), ..Default::default() });
        layers.push(base.into());
        if let Some(g) = &game {
            if !g.art.is_empty() && Path::new(&g.art).is_file() {
                let pic = image(look::image_handle(Path::new(&g.art))).width(Length::Fill).height(Length::Fill).content_fit(iced::ContentFit::Cover).opacity(0.55);
                layers.push(row![Space::new().width(Length::FillPortion(2)), container(pic).width(Length::FillPortion(3)).height(Length::Fill).clip(true)].into());
            }
            layers.push(container(Space::new()).width(Length::Fill).height(Length::Fill).style(move |_| container::Style { background: Some(Background::Gradient(iced::Gradient::Linear(iced::gradient::Linear::new(iced::Radians(std::f32::consts::FRAC_PI_2)).add_stop(0.0, hex("#e632203a")).add_stop(0.5, hex("#9932203a")).add_stop(1.0, hex("#0032203a"))))), ..Default::default() }).into());
        }
        layers.push(text_side.into());
        if let (Some(g), Some(pc)) = (&game, n(&gp, "percent")) {
            let hrs = hours(g, &gp);
            let mut pc_col = column![
                text(if s(&gp, "campaign").is_empty() { "Progress".to_string() } else { "Campaign".to_string() }).size(15.0 * k).color(hex("#d9c9bb")).font(l.font),
                row![text(format!("{}% done", pc.round() as i64)).size(17.0 * k).color(P::tx()).font(w(l.font, font::Weight::Bold)), Space::new().width(Length::Fill), text(if hrs > 0 { format!("{hrs} h played") } else { String::new() }).size(14.0 * k).color(hex("#d9c9bb")).font(l.font)].align_y(Alignment::Center),
                Space::new().height(4.0 * k),
                bar(pc, k, hex("#33ffffff")),
            ]
            .spacing(4.0 * k);
            let also = s(cards, "alsoOn");
            if !also.is_empty() {
                pc_col = pc_col.push(Space::new().height(8.0 * k)).push(text(format!("Also on the {also} · saves in step")).size(14.0 * k).color(hex("#d9c9bb")).font(l.font));
            }
            let panel = boxed(pc_col, hex("#8c1e1418"), 16.0 * k, Some(hex("#1fffffff"))).padding(Padding { top: 18.0 * k, bottom: 18.0 * k, left: 20.0 * k, right: 20.0 * k }).width(Length::Fixed(370.0 * k));
            layers.push(container(panel).padding(Padding { right: 36.0 * k, bottom: 30.0 * k, ..Padding::ZERO }).align_right(Length::Fill).align_bottom(Length::Fill).into());
        }
        container(Stack::with_children(layers)).width(Length::Fill).height(Length::Fixed(hero_h)).clip(true).style(move |_| container::Style { border: border::rounded(28.0 * k), ..Default::default() }).into()
    };

    // ---- the rows
    let skip = game.as_ref().map(|g| g.id.clone()).unwrap_or_default();
    let cont = continue_row(&d.games, &d.pins, &skip, 5);
    let mut left = Column::new().spacing(0).width(Length::Fixed(1230.0 * k));
    if !cont.is_empty() {
        left = left.push(head(l, "Continue playing", if cont.len() >= 5 { "RB for more".into() } else { String::new() }, k)).push(Space::new().height(14.0 * k));
        let mut r = Row::new().spacing(12.0 * k);
        for (i, g) in cont.iter().enumerate() {
            let p = prog.get(&g.id).cloned().unwrap_or(Value::Null);
            // board 1: Continue playing's tiles have only their store and their progress (badges are the other rows')
            r = r.push(tile(s0, g, continue_sub(g, &p, now, &d.me), None, false, n(&p, "percent"), sel(1, i), 1, i, k));
        }
        left = left.push(r).push(Space::new().height(20.0 * k));
    }
    let fresh = added_row(&d.games, &added, now, 5);
    if !fresh.is_empty() {
        left = left.push(head(l, "Recently added", "from every store".into(), k)).push(Space::new().height(14.0 * k));
        let mut r = Row::new().spacing(12.0 * k);
        for (i, (g, t)) in fresh.iter().enumerate() {
            let p = prog.get(&g.id).cloned().unwrap_or(Value::Null);
            let b = badge(g, dl_map.get(&g.id), *t, now, true);
            // a Beacon game with a mod picked says so (board 1's "Beacon · mod")
            let label = (g.source == "beacon" && g.tag.is_empty() && !s(&p, "mod").is_empty()).then(|| "Beacon · mod".to_string());
            r = r.push(tile_sized(s0, g, label, added_sub(g, &p, *t, now), b, true, None, sel(2, i), 2, i, k, (230.0, 118.0, 18.0, 13.5)));
        }
        left = left.push(r);
    }

    // ---- the cards on the right
    let card = |e: Element<'static, Message>| -> Element<'static, Message> { boxed(e, P::card(), 20.0 * k, Some(P::line())).padding(Padding { top: 18.0 * k, bottom: 18.0 * k, left: 20.0 * k, right: 20.0 * k }).width(Length::Fill).into() };
    let font_ = l.font;
    let mut side = Column::new().spacing(16.0 * k).width(Length::Fixed(506.0 * k));
    if !downloads.is_empty() || cards.get("osUpdate") == Some(&json!(true)) {
        let mut c = Column::new().spacing(12.0 * k);
        c = c.push(row![text("Downloads and updates").size(19.0 * k).color(P::tx()).font(w(font_, font::Weight::Semibold)), Space::new().width(Length::Fill), text(downloads_summary(&downloads)).size(14.0 * k).color(P::mut_()).font(font_)].align_y(Alignment::Center));
        for x in downloads.iter().filter(|x| s(x, "state") == "running").take(2) {
            let id = s(x, "id").to_string();
            let g = d.games.iter().find(|g| g.id == id).cloned().unwrap_or(Game { title: s(x, "title").into(), ..Default::default() });
            let pct = n(x, "percent").unwrap_or(-1.0);
            let what = s(x, "what").to_string();
            let line = column![
                row![text(format!("{} · {what}", s(x, "title"))).size(16.0 * k).color(P::tx()).font(w(font_, font::Weight::Semibold)), Space::new().width(Length::Fill), text(if pct >= 0.0 { format!("{}%", pct as i64) } else { String::new() }).size(14.0 * k).color(P::mut_()).font(font_)],
                text(s(x, "line").to_string()).size(14.0 * k).color(P::mut_()).font(font_),
                Space::new().height(4.0 * k),
                bar(pct.max(0.0), k, hex("#1fffffff")),
            ]
            .spacing(2.0 * k);
            c = c.push(row![art(&g, Length::Fixed(56.0 * k), Length::Fixed(40.0 * k), 8.0 * k), line].spacing(12.0 * k).align_y(Alignment::Center));
        }
        if cards.get("osUpdate") == Some(&json!(true)) {
            let dot = container(Space::new()).width(8.0 * k).height(8.0 * k).style(move |_| container::Style { background: Some(P::ok().into()), border: border::rounded(4.0 * k), ..Default::default() });
            c = c.push(row![dot, text("Hearth OS update ready · goes in when you restart").size(15.0 * k).color(P::tx()).font(font_)].spacing(9.0 * k).align_y(Alignment::Center));
        }
        side = side.push(card(c.into()));
    }
    let shown_ctrls: Vec<&Value> = ctrls.iter().filter(|c| s(c, "kind") == "pad" || s(c, "kind") == "headset").collect();
    if !shown_ctrls.is_empty() {
        let mut chips = Row::new().spacing(10.0 * k).align_y(Alignment::Center);
        for c in shown_ctrls.iter().take(3) {
            let low = c.get("low") == Some(&json!(true));
            let fg = if low { P::warn() } else { P::tx() };
            let icon = if s(c, "kind") == "pad" { "pad" } else { "vol" };
            chips = chips.push(boxed(row![look::icon::<Message>(icon, 16.0 * k, fg), text(device_label(c)).size(15.0 * k).color(fg).font(w(font_, font::Weight::Semibold))].spacing(7.0 * k).align_y(Alignment::Center), P::pill(), 18.0 * k, None).padding(Padding { top: 8.0 * k, bottom: 8.0 * k, left: 14.0 * k, right: 14.0 * k }));
        }
        side = side.push(card(column![text("Controllers").size(19.0 * k).color(P::tx()).font(w(font_, font::Weight::Semibold)), chips].spacing(14.0 * k).into()));
    }
    if let Some(m) = &d.media {
        let playpic = container(text("▶").size(26.0 * k).color(Color::WHITE).font(font_)).center_x(Length::Fixed(64.0 * k)).center_y(Length::Fixed(64.0 * k)).style(move |_| container::Style { background: Some(Background::Gradient(iced::Gradient::Linear(iced::gradient::Linear::new(iced::Radians(2.4)).add_stop(0.0, hex("#2a3a6a")).add_stop(1.0, hex("#7a4aa0"))))), border: border::rounded(10.0 * k), ..Default::default() });
        let what = if m.album.is_empty() { m.title.clone() } else { format!("{} · {}", m.album, m.title) };
        let pct = if m.len_us > 0 { m.pos_us as f64 * 100.0 / m.len_us as f64 } else { 0.0 };
        // pause, play and skip drawn as shapes (the fonts here have no media signs)
        let blk = |wd: f32, ht: f32| -> Element<'static, Message> { boxed(Space::new(), P::tx(), 1.0 * k, None).width(Length::Fixed(wd * k)).height(Length::Fixed(ht * k)).into() };
        let tri = |sz: f32| -> Element<'static, Message> { text("▶").size(sz * k).color(P::tx()).font(font_).into() };
        let pause_face: Element<'static, Message> = row![blk(4.0, 13.0), blk(4.0, 13.0)].spacing(4.0 * k).into();
        let play_face: Element<'static, Message> = tri(14.0);
        let skip_face: Element<'static, Message> = row![tri(12.0), blk(3.0, 11.0)].spacing(1.0 * k).align_y(Alignment::Center).into();
        let small_btn = move |face: Element<'static, Message>, msg: Message| -> Element<'static, Message> { mouse_area(boxed(face, P::btn(), 8.0 * k, None).center_x(Length::Fixed(40.0 * k)).center_y(Length::Fixed(32.0 * k))).on_press(msg).into() };
        let info = column![
            text(format!("Playing on the TV · {}", m.app)).size(14.0 * k).color(P::mut_()).font(font_),
            text(what).size(17.0 * k).color(P::tx()).font(w(font_, font::Weight::Semibold)),
            Space::new().height(6.0 * k),
            row![container(bar(pct, k, hex("#1fffffff"))).width(Length::Fixed(178.0 * k)), text(format!("{} / {}", clock(m.pos_us), clock(m.len_us))).size(14.0 * k).color(P::mut_()).font(font_)].spacing(12.0 * k).align_y(Alignment::Center),
        ]
        .spacing(2.0 * k)
        .width(Length::Fill);
        let btns = row![small_btn(if m.playing { pause_face } else { play_face }, Message::CouchMedia("PlayPause".into())), small_btn(skip_face, Message::CouchMedia("Next".into()))].spacing(8.0 * k);
        side = side.push(card(row![playpic, info, btns].spacing(14.0 * k).align_y(Alignment::Center).into()));
    }

    let body = row![left, Space::new().width(Length::Fill), side].align_y(Alignment::Start);

    // ---- the button hints (board 1 on the first rows, board 2 further down) and the TV-style notice
    let lower = st.row > 2;
    let mut hints = Row::new().spacing(30.0 * k).align_y(Alignment::Center);
    hints = hints.push(hint(l, "A", if game.is_some() && st.row == 0 && st.col == 0 { "Continue" } else { "Play" }, k)).push(hint(l, "X", "Options", k)).push(hint(l, "Y", "Search", k));
    if !lower {
        hints = hints.push(hint(l, "≡", "Quick Settings", k)).push(hint(l, "⧉", "Everything open", k));
    }
    hints = hints.push(hint(l, "LB RB", "Tabs", k));
    if lower {
        hints = hints.push(hint(l, "B", "Back to top", k));
    }
    let mut foot = Row::new().align_y(Alignment::Center);
    if let Some(lp) = low_pad(&ctrls) {
        let pl = n(lp, "player").unwrap_or(1.0) as i64;
        let who = if pl == 1 { "Your controller is at ".to_string() } else { format!("Player {pl}'s controller is at ") };
        let ico = container(look::icon::<Message>("pad", 20.0 * k, P::warn())).center_x(Length::Fixed(34.0 * k)).center_y(Length::Fixed(34.0 * k)).style(move |_| container::Style { background: Some(hex("#3a3020").into()), border: border::rounded(11.0 * k), ..Default::default() });
        let words = column![text(format!("{who}{}%", n(lp, "percent").unwrap_or(0.0) as i64)).size(16.0 * k).color(P::tx()).font(w(l.font, font::Weight::Bold)), text("Plug it in soon · hold ≡ to see all notifications").size(14.0 * k).color(P::mut_()).font(l.font)].spacing(2.0 * k);
        foot = foot.push(boxed(row![ico, words].spacing(14.0 * k).align_y(Alignment::Center), hex("#231f1d"), 16.0 * k, Some(hex("#17ffffff"))).padding(Padding { top: 0.0, bottom: 0.0, left: 18.0 * k, right: 18.0 * k }).center_y(Length::Fixed(64.0 * k)).width(Length::Fixed(600.0 * k)));
    }
    foot = foot.push(Space::new().width(Length::Fill)).push(hints);

    let pad_ = Padding { top: 32.0 * k, bottom: 22.0 * k, left: 72.0 * k, right: 72.0 * k };
    let mut page = if lower {
        column![top, Space::new().height(28.0 * k), lower_rows(s0, k, now), Space::new().height(Length::Fill), foot].padding(pad_)
    } else {
        column![top, Space::new().height(22.0 * k), hero, Space::new().height(26.0 * k), body, Space::new().height(Length::Fill), foot].padding(pad_)
    };
    if st.tab == 1 {
        page = column![top, Space::new().height(24.0 * k), library_view(s0, k), Space::new().height(Length::Fill), lib_hints(s0, k)].padding(pad_);
    } else if st.tab != 0 {
        page = column![top_only(s0, k), Space::new().height(80.0 * k), container(text(format!("{} opens here next: for now its games are on Home", TABS[st.tab])).size(24.0 * k).color(P::mut_()).font(l.font)).center_x(Length::Fill)].padding(pad_);
    }
    let _ = &st.said;
    let base: Element<'_, Message> = container(page)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |_| container::Style { background: Some(Background::Gradient(iced::Gradient::Linear(iced::gradient::Linear::new(iced::Radians(std::f32::consts::PI)).add_stop(0.0, hex("#1c120d")).add_stop(1.0, hex("#120c0a"))))), ..Default::default() })
        .into();
    match &st.options {
        Some(g) => Stack::with_children(vec![base, options_view(s0, g, k)]).into(),
        None => base,
    }
}

/// Board 3: Game options, a panel on the right over the dimmed Couch.
fn options_view<'a>(s0: &'a Shell, g: &Game, k: f32) -> Element<'a, Message> {
    let st = &s0.couch;
    let l = &s0.look;
    let now = now_ms();
    let p = st.data.cards.get("progress").and_then(|x| x.get(&g.id)).cloned().unwrap_or(Value::Null);
    let store = if !g.tag.is_empty() { g.tag.clone() } else { g.store.clone() };
    let runs = if !s(&p, "runner").is_empty() { format!(" · runs with {}", s(&p, "runner")) } else if g.source == "winapp" { " · runs with Proton".into() } else if g.source == "beacon" { " · through Beacon".into() } else { String::new() };
    let who = s(&p, "who");
    let by = if !who.is_empty() && who != st.data.me { format!(" by {who}") } else { String::new() };
    let last = if g.last_played > 0 { format!("Last played{by} · {} on this PC", ago_short(g.last_played, now).to_lowercase()) } else { "Not played on this PC yet".into() };
    let pic = container(Stack::with_children(vec![art(g, Length::Fixed(220.0 * k), Length::Fixed(124.0 * k), 12.0 * k), container(chip(l, store.clone(), 12.0 * k, Color::WHITE, hex("#99000000"), k)).padding(10.0 * k).align_bottom(Length::Fill).into()])).width(Length::Fixed(220.0 * k)).height(Length::Fixed(124.0 * k)).clip(true).style(move |_| container::Style { border: border::rounded(12.0 * k), ..Default::default() });
    let head = row![pic, column![text(g.title.clone()).size(34.0 * k).color(P::tx()).font(w(l.font, font::Weight::ExtraBold)), text(format!("{store}{runs}")).size(17.0 * k).color(hex("#cdbfb2")).font(l.font), text(last).size(17.0 * k).color(hex("#cdbfb2")).font(l.font)].spacing(2.0 * k)].spacing(20.0 * k).align_y(Alignment::Center);
    let mut list = Column::new().spacing(10.0 * k);
    for (i, what) in OPTS.iter().enumerate() {
        let on = st.opt_row == i;
        let title_c = if *what == "uninstall" { hex("#ff9b9b") } else { P::tx() };
        let words = column![text(opt_title(what)).size(18.0 * k).color(title_c).font(w(l.font, font::Weight::Semibold)), text(opt_sub(st, g, what)).size(15.0 * k).color(P::mut_()).font(l.font)].spacing(3.0 * k).width(Length::Fill);
        let mut r = Row::new().spacing(12.0 * k).align_y(Alignment::Center).push(words);
        let seg = |opts: Vec<String>, at: usize| -> Element<'static, Message> {
            let mut sr = Row::new().spacing(0);
            for (j, o) in opts.into_iter().enumerate() {
                let sel_ = j == at;
                sr = sr.push(boxed(text(o).size(16.0 * k).color(if sel_ { P::ink() } else { hex("#cdbfb2") }).font(w(l.font, font::Weight::Semibold)), if sel_ { P::ac() } else { Color::TRANSPARENT }, 8.0 * k, None).padding(Padding { top: 8.0 * k, bottom: 8.0 * k, left: 16.0 * k, right: 16.0 * k }));
            }
            boxed(sr, hex("#0fffffff"), 10.0 * k, None).padding(4.0 * k).into()
        };
        match *what {
            "play" => r = r.push(container(text("A").size(14.0 * k).color(hex("#111111")).font(w(l.font, font::Weight::ExtraBold))).center_x(Length::Fixed(32.0 * k)).center_y(Length::Fixed(32.0 * k)).style(move |_| container::Style { background: Some(hex("#5fd38d").into()), border: border::rounded(16.0 * k), ..Default::default() })),
            "playOn" if !st.data.screens.is_empty() => r = r.push(seg(st.data.screens.iter().map(|x| format!("{} · {}", x.1, x.2)).collect(), play_on_index(st, g))),
            "who" => {
                let ps = profiles_of(st);
                if !ps.is_empty() {
                    r = r.push(seg(ps.iter().map(|x| x.1.clone()).collect(), who_index(st, g)));
                }
            }
            "pin" => {
                let pinned = st.data.pins.contains(&g.id);
                let knob = container(Space::new()).width(Length::Fixed(22.0 * k)).height(Length::Fixed(22.0 * k)).style(move |_| container::Style { background: Some(Color::WHITE.into()), border: border::rounded(11.0 * k), ..Default::default() });
                let track = if pinned { row![Space::new().width(Length::Fill), knob] } else { row![knob, Space::new().width(Length::Fill)] };
                r = r.push(boxed(track, if pinned { P::ac() } else { hex("#33ffffff") }, 15.0 * k, None).padding(4.0 * k).width(Length::Fixed(52.0 * k)).height(Length::Fixed(30.0 * k)));
            }
            "layout" | "saves" | "page" => r = r.push(text("›").size(22.0 * k).color(P::mut_()).font(l.font)),
            _ => {}
        }
        let card = boxed(r, hex("#0fffffff"), 14.0 * k, None).padding(Padding { top: 14.0 * k, bottom: 14.0 * k, left: 22.0 * k, right: 22.0 * k }).width(Length::Fill);
        list = list.push(mouse_area(ring(card.into(), on, 14.0 * k, k)).on_press(Message::CouchOpt(i)));
    }
    let hints = row![Space::new().width(Length::Fill), hint(l, "A", "Select", k), hint(l, "◀▶", "Change", k), hint(l, "B", "Back", k)].spacing(30.0 * k).align_y(Alignment::Center);
    let panel_col = if !st.confirm {
        column![head, Space::new().height(26.0 * k), list, Space::new().height(Length::Fill), hints].padding(Padding { top: 44.0 * k, bottom: 26.0 * k, left: 44.0 * k, right: 44.0 * k })
    } else {
        column![head, Space::new().height(Length::Fill), container(column![text(format!("Uninstall {}?", g.title)).size(22.0 * k).color(P::tx()).font(w(l.font, font::Weight::Bold)), text("Its saves stay on Hearth Storage. A: Uninstall · B: Keep it").size(16.0 * k).color(P::mut_()).font(l.font)].spacing(8.0 * k).align_x(Alignment::Center)).center_x(Length::Fill), Space::new().height(Length::Fill)].padding(44.0 * k)
    };
    let panel = container(panel_col).width(Length::Fixed(700.0 * k)).height(Length::Fill).style(move |_| container::Style { background: Some(hex("#1a1513").into()), border: Border { color: hex("#12ffffff"), width: 1.0, radius: 0.0.into() }, ..Default::default() });
    let dim = mouse_area(container(Space::new()).width(Length::Fill).height(Length::Fill).style(move |_| container::Style { background: Some(hex("#8c080605").into()), ..Default::default() })).on_press(Message::CouchOptClose);
    Stack::with_children(vec![dim.into(), row![Space::new().width(Length::Fill), mouse_area(panel).on_press(Message::Nothing)].into()]).into()
}

/// The Library: the chips with their counts, the search, the tiles six a row (Library.qml, board 3's page).
fn library_view(s0: &Shell, k: f32) -> Element<'_, Message> {
    let st = &s0.couch;
    let l = &s0.look;
    let d = &st.data;
    let filter = if st.lib_filter.is_empty() { "all".to_string() } else { st.lib_filter.clone() };
    let mut chips = Row::new().spacing(10.0 * k).align_y(Alignment::Center);
    for (key, label, n_) in lib_chips(d) {
        let on = key == filter;
        let face = boxed(text(format!("{label} · {n_}")).size(17.0 * k).color(if on { P::ink() } else { P::tx() }).font(w(l.font, font::Weight::Semibold)), if on { P::ac() } else { P::pill() }, 22.0 * k, None).padding(Padding { top: 9.0 * k, bottom: 9.0 * k, left: 18.0 * k, right: 18.0 * k });
        let face: Element<'_, Message> = if on && st.lib_cur.is_none() { ring(face.into(), true, 22.0 * k, k) } else { face.into() };
        chips = chips.push(mouse_area(face).on_press(Message::CouchFilter(key)));
    }
    let search_text = if st.query.is_empty() && !st.searching { format!("Search {} games", d.all_count.max(d.games.len())) } else { format!("{}{}", st.query, if st.searching { "|" } else { "" }) };
    let search = boxed(row![container(Space::new()).width(Length::Fixed(14.0 * k)).height(Length::Fixed(14.0 * k)).style(move |_| container::Style { border: Border { color: P::dim(), width: 2.0 * k, radius: (7.0 * k).into() }, ..Default::default() }), text(search_text).size(17.0 * k).color(if st.query.is_empty() { P::dim() } else { P::tx() }).font(l.font)].spacing(14.0 * k).align_y(Alignment::Center), hex("#1f1714"), 22.0 * k, Some(if st.searching { P::ac() } else { P::line() }))
        .padding(Padding { top: 0.0, bottom: 0.0, left: 26.0 * k, right: 26.0 * k })
        .center_y(Length::Fixed(44.0 * k))
        .width(Length::Fixed(380.0 * k));
    let mut headrow = Row::new().align_y(Alignment::Center).push(chips).push(Space::new().width(Length::Fill));
    if st.options.is_none() {
        headrow = headrow.push(mouse_area(search).on_press(Message::CouchSearch));
    }
    let games = lib_games(d, &filter, &st.query);
    let mut grid = Column::new().spacing(18.0 * k);
    let cur_row = st.lib_cur.unwrap_or(0) / LIB_COLS;
    let first_row = cur_row.saturating_sub(3);
    for (ri, chunk) in games.chunks(LIB_COLS).enumerate().skip(first_row).take(4) {
        let mut r = Row::new().spacing(18.0 * k);
        for (ci, g) in chunk.iter().enumerate() {
            let i = ri * LIB_COLS + ci;
            let mut layers: Vec<Element<'_, Message>> = vec![art(g, Length::Fixed(248.0 * k), Length::Fixed(140.0 * k), 14.0 * k)];
            layers.push(container(chip(l, lib_tag(g), 12.0 * k, hex("#d9ffffff"), hex("#59000000"), k)).padding(Padding { left: 10.0 * k, bottom: 9.0 * k, ..Padding::ZERO }).align_bottom(Length::Fill).into());
            let status = if g.installed && g.update { "UPDATE READY" } else if !g.installed && !(g.saves_backed_up || g.cloud_saves) { "NOT INSTALLED" } else { "" };
            if !status.is_empty() {
                let c = if status == "NOT INSTALLED" { hex("#cccccc") } else { P::ac2() };
                layers.push(container(chip(l, status.into(), 11.0 * k, c, hex("#73000000"), k)).padding(9.0 * k).align_right(Length::Fill).into());
            }
            let pic = container(Stack::with_children(layers)).width(Length::Fixed(248.0 * k)).height(Length::Fixed(140.0 * k)).clip(true).style(move |_| container::Style { border: border::rounded(14.0 * k), ..Default::default() });
            r = r.push(mouse_area(ring(pic.into(), st.lib_cur == Some(i), 14.0 * k, k)).on_press(Message::CouchLib(i)));
        }
        grid = grid.push(r);
    }
    let mut col = column![headrow, Space::new().height(26.0 * k)];
    if games.is_empty() {
        col = col.push(text(if st.loaded { "No games here" } else { "Reading your games…" }).size(22.0 * k).color(P::dim()).font(l.font));
    } else {
        col = col.push(grid);
    }
    col.into()
}

fn lib_hints(s0: &Shell, k: f32) -> Element<'_, Message> {
    let l = &s0.look;
    if s0.couch.options.is_some() {
        return Space::new().into();
    }
    row![Space::new().width(Length::Fill), hint(l, "A", "Play", k), hint(l, "X", "Game options", k), hint(l, "Y", "Search", k), hint(l, "▲", "Filters", k), hint(l, "LB RB", "Tabs", k)].spacing(30.0 * k).align_y(Alignment::Center).into()
}

/// Board 2: the rows further down the home: Watch and listen, Beacon, Steam, From your Hearth.
fn lower_rows(s0: &Shell, k: f32, now: i64) -> Element<'_, Message> {
    let st = &s0.couch;
    let l = &s0.look;
    let d = &st.data;
    let cards = &d.cards;
    let prog = cards.get("progress").cloned().unwrap_or(Value::Null);
    let added = cards.get("added").cloned().unwrap_or(Value::Null);
    let notes = cards.get("mediaNotes").cloned().unwrap_or(Value::Null);
    let downloads = cards.get("downloads").and_then(Value::as_array).cloned().unwrap_or_default();
    let dl_map: HashMap<String, Value> = downloads.iter().map(|x| (s(x, "id").to_string(), x.clone())).collect();
    let sel = |r: usize, c: usize| st.row == r && st.col == c;
    let mut col = Column::new().width(Length::Fill);

    // Watch and listen
    if !d.apps.is_empty() {
        col = col.push(head(l, "Watch and listen", "opens full screen on the TV · B comes back here".into(), k)).push(Space::new().height(12.0 * k));
        // 16 px between tiles as drawn: the focus ring's own 4 px each side counts towards it
        let mut r = Row::new().spacing(8.0 * k);
        for (i, m) in d.apps.iter().take(8).enumerate() {
            let (c1, c2) = (hex(&m.c1), hex(&m.c2));
            let bg = container(Space::new()).width(Length::Fill).height(Length::Fill).style(move |_| container::Style { background: Some(Background::Gradient(iced::Gradient::Linear(iced::gradient::Linear::new(iced::Radians(2.2)).add_stop(0.0, c1).add_stop(1.0, c2)))), ..Default::default() });
            let blob = |sz: f32, c: Color| container(Space::new()).width(Length::Fixed(sz * k)).height(Length::Fixed(sz * k)).style(move |_| container::Style { background: Some(c.into()), border: border::rounded(sz * k / 2.0), ..Default::default() });
            // the mockup's two soft circles, half outside the tile (top right, bottom left)
            let deco_a = iced::widget::pin(blob(90.0, hex("#12ffffff"))).x(128.0 * k).y(-50.0 * k);
            let deco_b = iced::widget::pin(blob(70.0, hex("#26000000"))).x(-20.0 * k).y(55.0 * k);
            let name = container(text(m.name.clone()).size(22.0 * k).color(P::tx()).font(w(l.font, font::Weight::ExtraBold))).padding(Padding { left: 16.0 * k, ..Padding::ZERO }).center_y(Length::Fill);
            let pic = container(iced::widget::Stack::with_children(vec![bg.into(), deco_a.into(), deco_b.into(), name.into()])).width(Length::Fixed(206.0 * k)).height(Length::Fixed(90.0 * k)).clip(true).style(move |_| container::Style { border: border::rounded(14.0 * k), ..Default::default() });
            let sub = media_sub(m, d.media.as_ref(), &notes);
            let t = column![ring(pic.into(), sel(3, i), 14.0 * k, k), text(sub).size(13.0 * k).color(P::mut_()).font(l.font)].spacing(3.0 * k).width(Length::Fixed(214.0 * k));
            r = r.push(mouse_area(t).on_press(Message::CouchAt(3, i)));
        }
        col = col.push(r).push(Space::new().height(22.0 * k));
    }
    // Beacon
    let beacon = launcher_row(&d.games, &added);
    if !beacon.is_empty() {
        col = col.push(head(l, "Beacon · Battle for Middle-earth and more", format!("{} game{} · Beacon keeps their mods and patches", beacon.len(), if beacon.len() == 1 { "" } else { "s" }), k)).push(Space::new().height(14.0 * k));
        let mut r = Row::new().spacing(12.0 * k).align_y(Alignment::Start);
        for (i, g) in beacon.iter().take(6).enumerate() {
            let p = prog.get(&g.id).cloned().unwrap_or(Value::Null);
            let big = sel(4, i);
            let label = if !g.tag.is_empty() { g.tag.clone() } else if !s(&p, "mod").is_empty() { "Beacon · mod".into() } else { "Beacon".into() };
            let b = badge(g, dl_map.get(&g.id), 0, now, false);
            let size = if big { (330.0, 186.0, 21.0, 15.0) } else { (250.0, 140.0, 17.0, 13.0) };
            r = r.push(tile_sized(s0, g, Some(label), beacon_sub(g, &p, dl_map.get(&g.id), now), b, true, None, big, 4, i, k, size));
        }
        col = col.push(r).push(Space::new().height(18.0 * k));
    }
    // Steam
    let steam = steam_row(&d.games);
    if !steam.is_empty() {
        let all = d.games.iter().filter(|g| g.source == "steam" && g.installed).count();
        col = col.push(head(l, &format!("Steam · {all} installed"), "sorted by last played".into(), k)).push(Space::new().height(14.0 * k));
        let mut r = Row::new().spacing(12.0 * k);
        for (i, g) in steam.iter().enumerate() {
            let b = badge(g, dl_map.get(&g.id), 0, now, false);
            r = r.push(tile_sized(s0, g, None, String::new(), b, true, None, sel(5, i), 5, i, k, (226.0, 127.0, 18.0, 13.0)));
        }
        col = col.push(r).push(Space::new().height(22.0 * k));
    }
    // From your Hearth
    let devs = devices(cards);
    if !devs.is_empty() {
        col = col.push(text("From your Hearth").size(22.0 * k).color(P::tx()).font(w(l.font, font::Weight::Bold))).push(Space::new().height(12.0 * k));
        let mut r = Row::new().spacing(14.0 * k);
        for (i, dv) in devs.iter().enumerate() {
            let (title, sub, _, button) = device_card(dv, now);
            let tone = [hex("#2a3a2a"), hex("#3a2a22"), hex("#2a2a36")][i % 3];
            let letter = container(text(device_letter(s(dv, "name"))).size(16.0 * k).color(if i == 0 { hex("#cceeee") } else { P::tx() }).font(w(l.font, font::Weight::ExtraBold))).center_x(Length::Fixed(40.0 * k)).center_y(Length::Fixed(40.0 * k)).style(move |_| container::Style { background: Some(tone.into()), border: border::rounded(11.0 * k), ..Default::default() });
            let words = column![text(title).size(16.0 * k).color(P::tx()).font(w(l.font, font::Weight::Bold)), text(sub).size(14.0 * k).color(P::mut_()).font(l.font)].spacing(3.0 * k).width(Length::Fill);
            let mut inner = Row::new().spacing(14.0 * k).align_y(Alignment::Center).push(letter).push(words);
            if !button.is_empty() {
                inner = inner.push(boxed(text(button).size(14.0 * k).color(P::tx()).font(w(l.font, font::Weight::Semibold)), hex("#17ffffff"), 10.0 * k, None).padding(Padding { top: 8.0 * k, bottom: 8.0 * k, left: 14.0 * k, right: 14.0 * k }));
            }
            let wd = [470.0, 380.0, 340.0][i.min(2)] * k;
            let cardv = boxed(inner, hex("#db1e1a18"), 18.0 * k, Some(P::line())).padding(Padding { top: 0.0, bottom: 0.0, left: 18.0 * k, right: 18.0 * k }).center_y(Length::Fixed(68.0 * k)).width(Length::Fixed(wd));
            r = r.push(mouse_area(ring(cardv.into(), sel(6, i), 18.0 * k, k)).on_press(Message::CouchAt(6, i)));
        }
        col = col.push(r);
    }
    col.into()
}

fn top_only(s0: &Shell, k: f32) -> Element<'_, Message> {
    let l = &s0.look;
    let st = &s0.couch;
    let mut tabs = Row::new().spacing(30.0 * k).align_y(Alignment::Center);
    for (i, t) in TABS.iter().enumerate() {
        let on = st.tab == i;
        tabs = tabs.push(mouse_area(text(t.to_string()).size(24.0 * k).color(if on { P::tx() } else { hex("#9a928b") }).font(w(l.font, font::Weight::Semibold))).on_press(Message::CouchTab(i)));
    }
    row![tabs, Space::new().width(Length::Fill), mouse_area(pill(l, Some((P::ac(), false)), "Couch · on the TV".into(), k)).on_press(Message::CouchClose)].align_y(Alignment::Center).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn g(id: &str, title: &str, played: i64, installed: bool) -> Game {
        Game { id: id.into(), title: title.into(), installed, last_played: played, store: "Steam".into(), ..Default::default() }
    }

    #[test]
    fn see_through_colours_look_as_drawn() {
        // a little white over the dark background shows as little; a dark veil darkens as much as drawn
        assert!(linear_alpha(0.06, [255, 255, 255]) < 0.03);
        assert!(linear_alpha(0.55, [8, 6, 5]) > 0.55);
        assert_eq!(linear_alpha(1.0, [255, 255, 255]), 1.0);
    }

    #[test]
    fn words_match_firehold() {
        let now = 1_800_000_000_000;
        assert_eq!(ago_caps(now - 41 * M, now), "41 MIN AGO");
        assert_eq!(ago_short(now - 62 * M, now), "1 h ago");
        assert_eq!(ago_short(now - 26 * 60 * M, now), "Yesterday");
        assert_eq!(ago_short(now - 3 * DAY - 60 * M, now), "3 days");
        let p = json!({"series": "The Battle for Middle-earth II", "campaign": "Angmar", "chapter": 5, "of": 8, "name": "The Fall of Arthedain", "percent": 62, "hours": 31, "mod": "Edain 4.8 submod", "launcher": "Beacon"});
        assert_eq!(chapter_line(&p), "Angmar campaign · Chapter 5 of 8: The Fall of Arthedain");
        let rotwk = Game { saves_backed_up: true, ..g("beacon:rotwk", "Rise of the Witch-king", now - 41 * M, true) };
        assert_eq!(details_line(&rotwk, &p, true), "Edain 4.8 submod · through Beacon · saved on this PC and on Hearth Storage · runs natively, no Game Mode");
        assert_eq!(clock(1390 * 1_000_000), "23:10");
        assert_eq!(clock(3520 * 1_000_000), "58:40");
        assert_eq!(device_label(&json!({"kind": "pad", "player": 2, "percent": 18, "low": true})), "Player 2 · 18% charge soon");
        assert_eq!(device_label(&json!({"kind": "pad", "player": 1, "percent": 72})), "You · 72%");
        assert_eq!(pads_pill(&[json!({"kind": "pad", "percent": 72}), json!({"kind": "pad", "percent": 18}), json!({"kind": "headset", "percent": 60})]), "72% · 18%");
        assert_eq!(downloads_summary(&[json!({"state": "running"}), json!({"state": "running"}), json!({"state": "waiting"})]), "2 running · 1 waiting");
    }

    #[test]
    fn rows_follow_firehold() {
        let now = 1_800_000_000_000;
        let games = vec![g("a", "A", now - 41 * M, true), g("b", "B", now - 2 * DAY, true), g("c", "C", now - DAY, true), g("d", "D", 0, true), g("e", "E", now - 5 * DAY, false)];
        assert_eq!(continue_game(&games).unwrap().id, "a");
        let row = continue_row(&games, &["d".to_string()], "a", 5);
        assert_eq!(row.iter().map(|g| g.id.as_str()).collect::<Vec<_>>(), vec!["d", "c", "b"]);
        let added = json!({"b": now - 60 * M, "c": now - 3 * DAY, "e": now - 60 * DAY});
        let fresh = added_row(&games, &added, now, 5);
        assert_eq!(fresh.iter().map(|(g, _)| g.id.as_str()).collect::<Vec<_>>(), vec!["b", "c"]);
        assert_eq!(badge(&games[1], None, now - 60 * M, now, true).unwrap().0, "NEW");
        let p = json!({"who": "Dad"});
        assert_eq!(continue_sub(&g("t", "Trains 2010", now - 62 * M, true), &p, now, "Chris"), "Dad played 1 h ago");
    }

    #[test]
    fn board_2_lines_match_firehold() {
        let now = 1_800_000_000_000;
        let aotr = Game { update: true, installed: true, source: "beacon".into(), ..g("beacon:aotr", "Age of the Ring", 0, true) };
        assert_eq!(beacon_sub(&aotr, &json!({"version": "8.4", "mod": "Witch-king mod", "size": "1.1 GB"}), None, now), "Witch-king mod · 8.4 ready · 1.1 GB");
        assert_eq!(beacon_sub(&g("r", "R", now, true), &json!({"campaign": "Angmar", "chapter": 5}), None, now), "Angmar · Chapter 5");
        assert_eq!(beacon_sub(&g("c", "C", 0, false), &Value::Null, None, now), "Not installed");
        assert_eq!(beacon_sub(&g("b", "B", now - 2 * DAY - 60 * M, true), &Value::Null, None, now), "Installed · 2 days ago");
        let dad = json!({"name": "Dad's PC", "online": true, "playing": "Trains 2010", "uptime": 3700, "family": true});
        assert_eq!(device_card(&dad, now), ("Dad's PC · in Trains 2010".into(), "Online 1 h · Hearth Link, family".into(), "help".into(), "Help him".into()));
        let ally = json!({"name": "ROG Ally", "online": false, "kind": "handheld", "battery": 64, "savesAt": now - 10 * M, "wake": true});
        assert_eq!(device_card(&ally, now), ("ROG Ally · asleep".into(), "Saves sent 10 min ago · 64%".into(), "wake".into(), "Wake".into()));
        assert_eq!(device_letter("ROG Ally"), "A");
        assert_eq!(device_letter("Laptop"), "L");
        let m = MediaApp { key: "jellyfin".into(), name: "Jellyfin".into(), ..Default::default() };
        let p = Media { app: "Jellyfin".into(), album: "Band of Brothers".into(), title: "S1 E3 “Carentan”".into(), playing: true, ..Default::default() };
        assert_eq!(media_sub(&m, Some(&p), &Value::Null), "Band of Brothers · E3");
    }

    #[test]
    fn game_options_open_with_x_and_change_with_left_and_right() {
        let now = now_ms();
        let mut st = State::default();
        st.data.games = vec![g("a", "A", now - 41 * M, true), g("t", "Trains 2010", now - DAY, true)];
        st.data.cards = json!({"profiles": [{"id": "main", "name": "Chris"}, {"id": "dad", "name": "Dad"}]});
        st.data.screens = vec![("HDMI-A-1".into(), "TV".into(), "Couch".into()), ("DP-1".into(), "Monitor".into(), "Desk".into())];
        press(&mut st, "down");
        press(&mut st, "x");
        assert_eq!(st.options.as_ref().map(|g| g.id.as_str()), Some("t"));
        assert_eq!(opt_sub(&st, &st.options.clone().unwrap(), "who"), "Your profile · your own saves and layout");
        for _ in 0..6 {
            press(&mut st, "down");
        }
        assert_eq!(OPTS[st.opt_row], "who");
        st.data.players.insert("t".into(), json!("dad"));
        assert_eq!(opt_sub(&st, &st.options.clone().unwrap(), "who"), "Dad's profile · his own saves and layout");
        press(&mut st, "b");
        assert!(st.options.is_none());
    }

    #[test]
    fn library_chips_count_and_filter_like_firehold() {
        let now = 1_800_000_000_000;
        let mut d = Data::default();
        let mut w_ = g("winapp:t", "Trains 2010", now - DAY, true);
        w_.kind = "winapp".into();
        w_.source = "winapp".into();
        let mut b = g("beacon:r", "Rise of the Witch-king", now - 41 * M, true);
        b.source = "beacon".into();
        let mut e = g("epic:aw2", "Alan Wake 2", 0, false);
        e.source = "epic".into();
        e.store = "Epic".into();
        d.games = vec![w_, b, e];
        d.all_count = 412;
        let chips = lib_chips(&d);
        assert_eq!(chips.iter().map(|c| format!("{} · {}", c.1, c.2)).collect::<Vec<_>>(), vec!["All · 412", "Installed · 2", "Beacon · 1", "Heroic · 1", "Windows apps · 1"]);
        assert_eq!(lib_games(&d, "all", "").iter().map(|g| g.id.as_str()).collect::<Vec<_>>(), vec!["beacon:r", "winapp:t", "epic:aw2"]);
        assert_eq!(lib_games(&d, "heroic", "").len(), 1);
        assert_eq!(lib_games(&d, "all", "trains").len(), 1);
        assert_eq!(lib_tag(&d.games[2]), "Epic · Heroic");
    }

    #[test]
    fn the_focus_moves_between_rows_and_b_goes_back() {
        let now = now_ms();
        let mut st = State::default();
        st.data.games = vec![g("a", "A", now - 41 * M, true), g("b", "B", now - DAY, true), g("c", "C", now - 2 * DAY, true)];
        assert_eq!(rows(&st), [4, 2, 0, 0, 0, 0, 0]);
        press(&mut st, "right");
        press(&mut st, "right");
        assert_eq!((st.row, st.col), (0, 2));
        press(&mut st, "down");
        assert_eq!((st.row, st.col), (1, 1));
        press(&mut st, "down");
        assert_eq!(st.row, 1, "an empty row is skipped");
        assert!(matches!(press(&mut st, "b"), Act::None));
        assert_eq!((st.row, st.col), (0, 0));
        assert!(matches!(press(&mut st, "b"), Act::Close));
        assert!(matches!(press(&mut st, "a"), Act::Play(id) if id == "a"));
    }
}
