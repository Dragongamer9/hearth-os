//! Hearth › Rooms (docs/ROOMS.md; mockup docs/mockups/rooms/4-change.png, checklist docs/mockups/checklists/rooms.md
//! part 4), the same page as Mantel's SetRooms.qml: your rooms (Desk, Couch, Away, Game…) with their colour, the one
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
use hearth_ui::ui::{self, t, tb, G};
use iced::widget::{column, container, mouse_area, row, text_input, Column, Row, Space};
use iced::{mouse, Element, Length, Subscription, Task};
use serde_json::{json, Map, Value};

pub const PAGES: &[&str] = &["rooms", "couch-desk-away"];

pub const COLORS: &[&str] = &["#f2b01e", "#ff8a3d", "#e8344e", "#8b5cf6", "#2f6bff", "#14b8c6", "#16b97a"];
const PRESETS: &[(&str, &str, &str, &str)] = &[
    ("Couch", "couch", "TV · controller", "#f2b01e"),
    ("Away", "car", "Phone and laptop", "#16b97a"),
    ("Game", "pad", "Game Mode", "#e8344e"),
    ("Night", "moon", "Quiet and warm", "#8b5cf6"),
];

#[derive(Default)]
pub struct State {
    pub file: Option<Map<String, Value>>,
    pub sel: String,
    pub naming: Option<String>,
    pub time: String,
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
    Time(String),
    TimeDone,
    New,
    Copy,
    Remove,
    WalkIn,
    Accent(String),
    Did(run::Output),
}

impl From<hearth_ui::describe::DMsg> for Msg {
    fn from(d: hearth_ui::describe::DMsg) -> Msg {
        Msg::Arrange(d)
    }
}

fn path() -> std::path::PathBuf {
    hearth_ui::theme::activities_json()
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
                raw: a,
                id,
            }
        })
        .collect();
    if !out.iter().any(|r| r.id == "default") {
        out.push(Room { id: "default".into(), name: "Desk".into(), icon: "display".into(), line: "Mouse and keyboard".into(), reach: "all".into(), auto: json!({}), order: -1.0, ..Default::default() });
    }
    out.sort_by(|a, b| a.order.partial_cmp(&b.order).unwrap_or(std::cmp::Ordering::Equal).then(a.name.cmp(&b.name)));
    out
}

fn current(f: &Map<String, Value>) -> String {
    f.get("current").and_then(Value::as_str).unwrap_or("default").to_string()
}

pub fn open(_sh: &mut Shared, st: &mut State, _page: &'static str) -> Task<Msg> {
    let f = read();
    if st.sel.is_empty() || !rooms(&f).iter().any(|r| r.id == st.sel) {
        st.sel = current(&f);
    }
    st.file = Some(f);
    st.naming = None;
    Task::none()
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

pub fn update(sh: &mut Shared, st: &mut State, m: Msg) -> Task<Msg> {
    match m {
        Msg::Arrange(_) => return Task::none(),
        Msg::Pick(id) => {
            st.sel = id;
            st.naming = None;
        }
        Msg::Set(k, v) => {
            if let Some(r) = picked(st) {
                let mut ch = Map::new();
                ch.insert(k.to_string(), v);
                return put(sh, st, &r.id, ch);
            }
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
                ch.insert("order".into(), json!(all.iter().map(|x| x.order).fold(0.0, f64::max) + 1.0));
                ch.remove("pins");
                let id = new_id();
                st.sel = id.clone();
                return put(sh, st, &id, ch);
            }
        }
        Msg::Remove => {
            if let Some(r) = picked(st).filter(|r| r.id != "default") {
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
        _ => G::Display,
    }
}

fn choice<'a>(p: &hearth_ui::Pal, cur: &str, items: &[(&str, &str)], on: impl Fn(String) -> Msg) -> E<'a, Msg> {
    seg_flat(p, items.iter().map(|(v, l)| (l.to_string(), *v == cur, Some(on(v.to_string())))).collect())
}

pub fn view<'a>(a: &'a App, page: &'static str) -> Option<Element<'a, Msg>> {
    if !PAGES.contains(&page) {
        return None;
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
    list = list.push(
        mouse_area(container(row![ui::glyph(G::Plus, p.muted, 14.0, 2.0), t("New room", sz(16.0), p.muted)].spacing(10.0).align_y(iced::Center)).padding([sz(10.0), sz(14.0)]))
            .on_press(Msg::New)
            .interaction(mouse::Interaction::Pointer),
    );

    let mut right = Column::new().spacing(8.0).width(Length::Fill);
    let name: E<'a, Msg> = match &st.naming {
        Some(n) => text_input("Room name", n).on_input(Msg::Name).on_submit(Msg::NameDone).size(sz(28.0)).width(Length::Fixed(sz(360.0))).into(),
        None => mouse_area(tb(r.name.clone(), sz(44.0), p.text)).on_press(Msg::Name(r.name.clone())).interaction(mouse::Interaction::Text).into(),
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
    let line = if r.line.is_empty() { "Add a line under its name in Mantel's Settings".to_string() } else { r.line.clone() };
    right = right.push(row![column![name, t(line, sz(17.0), p.muted)].spacing(2.0).width(Length::Fill), dots].align_y(iced::alignment::Vertical::Top));

    let opens: Vec<String> = r.raw.get("opens").and_then(Value::as_array).map(|l| l.iter().filter_map(|x| x.as_str().map(|s| s.trim_end_matches(".desktop").to_string())).collect()).unwrap_or_default();
    let opens_sub = if opens.is_empty() { "Nothing: the room's windows are as you left them".to_string() } else { opens.join(", ") };
    right = right.push(srow(&p, G::Pad, "Opens when you walk in", opens_sub, t("Pick them in Mantel's Settings › Rooms", sz(14.0), p.muted).into()));
    let screen_sub = if r.screen.is_empty() { "This PC's main screen, as it is".to_string() } else { r.screen.clone() };
    right = right.push(srow(&p, G::Display, "Picture goes to", screen_sub, pill(&p, "As it is", r.screen.is_empty(), if r.screen.is_empty() { None } else { Some(Msg::Set("screen", json!(""))) })));
    let sink_sub = if r.sink.is_empty() { "Where it is now, at the PC's volume".to_string() } else { format!("{} · volume as you left it here", r.sink) };
    right = right.push(srow(&p, G::Sound, "Sound goes to", sink_sub, pill(&p, "Where it is now", r.sink.is_empty(), if r.sink.is_empty() { None } else { Some(Msg::Set("sink", json!(""))) })));
    let reach_sub = match r.reach.as_str() {
        "family" => "Family only (apps you set to High in Notifications)",
        "none" => "Nobody. Everything waits",
        _ => "Everyone",
    };
    right = right.push(srow(&p, G::Bell, "Who can reach you", reach_sub, choice(&p, &r.reach, &[("all", "Everyone"), ("family", "Family only"), ("none", "Nobody")], |v| Msg::Set("reach", json!(v)))));
    // Fan and power while you're here (Rooms board 8; also from Game Mode's Quick Access): "" = as it is.
    let power = r.raw.get("power").and_then(Value::as_str).filter(|v| ["power-saver", "balanced", "performance"].contains(v)).unwrap_or("");
    let power_sub = match power {
        "power-saver" => "Quiet while you're here",
        "balanced" => "Balanced while you're here",
        "performance" => "Performance while you're here",
        _ => "As it is: this room doesn't change it",
    };
    right = right.push(srow(&p, G::Power, "Fan and power", power_sub, choice(&p, power, &[("", "As it is"), ("power-saver", "Quiet"), ("balanced", "Balanced"), ("performance", "Performance")], |v| Msg::Set("power", json!(v)))));
    right = right.push(srow(&p, G::Moon, "Night light in this room", "Warmer on your Night light times while you're here", switch(&p, r.night, Some(Msg::Set("night", json!(!r.night))))));

    right = right.push(head(&p, "Hearth walks in for you when"));
    let au = r.auto.as_object().cloned().unwrap_or_default();
    let ab = |k: &str| au.get(k).and_then(Value::as_bool).unwrap_or(false);
    let tm = au.get("time").and_then(Value::as_str).unwrap_or("").to_string();
    let with = |k: &str, v: Value| {
        let mut m = au.clone();
        m.insert(k.to_string(), v);
        Value::Object(m)
    };
    right = right.push(srow(&p, G::Pad, "A controller wakes up", "", switch(&p, ab("controller"), Some(Msg::Set("auto", with("controller", json!(!ab("controller"))))))));
    let tv_sub = if r.screen.is_empty() { "When a screen comes on".to_string() } else { format!("When {} comes on", r.screen) };
    right = right.push(srow(&p, G::Display, "The TV turns on", tv_sub, switch(&p, ab("tv"), Some(Msg::Set("auto", with("tv", json!(!ab("tv"))))))));
    let time_ctl: E<'a, Msg> = if tm.is_empty() {
        switch(&p, false, Some(Msg::Set("auto", with("time", json!("21:00")))))
    } else {
        let shown = if st.time.is_empty() { tm.clone() } else { st.time.clone() };
        row![text_input("21:00", &shown).on_input(Msg::Time).on_submit(Msg::TimeDone).width(Length::Fixed(sz(90.0))), switch(&p, true, Some(Msg::Set("auto", with("time", json!("")))))]
            .spacing(12.0)
            .align_y(iced::Center)
            .into()
    };
    let time_sub = if tm.is_empty() { "Off".to_string() } else { format!("At {tm}") };
    right = right.push(srow(&p, G::Clock, "After a time of day", time_sub, time_ctl));

    let is_here = r.id == here;
    let desk = r.id == "default";
    right = right.push(
        row![
            pill(&p, if is_here { "You're here" } else { "Walk in now" }, true, if is_here { None } else { Some(Msg::WalkIn) }),
            pill(&p, "Copy this room", false, Some(Msg::Copy)),
            Space::new().width(Length::Fill),
            pill(&p, if desk { "Desk stays (it's where Hearth starts)" } else { "Remove" }, false, if desk { None } else { Some(Msg::Remove) })
        ]
        .spacing(12.0)
        .align_y(iced::Center),
    );
    col = col.push(row![list, right].spacing(26.0).align_y(iced::alignment::Vertical::Top));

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
    if st.naming.is_some() {
        st.naming = None;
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
    }
}
