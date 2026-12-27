//! Your other PCs' settings from this one (the owner, Dec 5, 2026: "i want to be able to change every one of my devices
//! settings from my anyone of my devices pc"; approved mockups docs/mockups/settings-other-pcs, checklist
//! docs/mockups/checklists/settings-other-pcs.md). The PC picker under your name (X on a controller) lists this PC and
//! each of your PCs from Hearth Link; picking one points the whole app at it (hearth_ui::run::set_target): every
//! program Settings runs and every settings file it reads is that PC's, through Hearth Link (remote_settings.rs
//! there). The orange line over each page says whose settings these are, with Back to this laptop. An asleep PC shows
//! what it had when it was last on, greyed, with Wake it; a family member's PC waits for their OK on each change; a
//! change made shows "Saved on <PC>" with Undo (when it went through the change history). Update all Hearth apps runs
//! the Hearth Store's Update all here and on all your PCs (apps.rs in Hearth Link), with a bar for each app.

use crate::{App, Msg};
use hearth_ui::run::{self, Target};
use hearth_ui::ui::{self, t, t1, tb, G};
use hearth_ui::Pal;
use iced::widget::{column, container, mouse_area, row, Column, Space};
use iced::{mouse, Color, Element, Length, Padding, Subscription, Task};
use serde_json::{json, Value};

#[derive(Debug, Clone, PartialEq)]
pub struct Pc {
    pub id: String,
    pub name: String,
    pub online: bool,
    /// "mine" or "family" (friends' devices never show: they can't be changed from here)
    pub relation: String,
    pub kind: String,
    pub can_wake: bool,
    pub last_seen: u64,
}

#[derive(Default)]
pub struct St {
    pub list: Vec<Pc>,
    pub me: String,
    pub read: bool,
    pub link_ok: bool,
    pub open: bool,
    pub focus: usize,
    /// "Let my other PCs change this laptop's settings" (Hearth Link's remoteSettings).
    pub remote_ok: bool,
    pub toast: Option<run::Done>,
    pub updates: Value,
    pub changes: Vec<Value>,
    /// Family members' helpers this PC always allows to change its settings (Hearth Link's id, name).
    pub always: Vec<(String, String)>,
    pub msg: String,
    pub waking: bool,
    pub show_changes: bool,
}

#[derive(Debug, Clone)]
pub enum M {
    Read(run::Output),
    Open(bool),
    /// None: this PC; Some(i): the list's PC.
    Pick(Option<usize>),
    Wake,
    /// Wake one of your PCs from Your devices.
    WakeId(String),
    Woke(run::Output),
    ShowChanges(bool),
    Tick,
    UpdateAll,
    Stop,
    Updates(run::Output),
    Changes(run::Output),
    /// Stop always allowing a family member's helper (its Hearth Link id).
    StopAllow(String),
    Stopped(run::Output),
    RemoteOk(bool),
    Did(run::Output),
    Undo,
    Undone(run::Output),
    ToastOff,
    /// Make one of your PCs a family member's or a friend's (hearth-link-settings make-family / make-friend ID).
    Kind(String, &'static str),
    /// A click on an asleep PC's greyed settings: nothing (they can't be changed until it's on).
    Nothing,
}

/// Whether the picked PC is a family member's (for the words on a row while a change waits for their OK).
static FAMILY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Your PCs that Settings can change, from Hearth Link's status (paired devices that are yours or a family member's
/// you help on; not friends', not phones).
pub fn pcs_of(v: &Value) -> Vec<Pc> {
    let mut out: Vec<Pc> = v["peers"]
        .as_array()
        .map(|a| a.as_slice())
        .unwrap_or(&[])
        .iter()
        .filter(|p| {
            let rel = p["relation"].as_str().unwrap_or("mine");
            rel == "mine" || (rel == "family" && matches!(p["familySide"].as_str().unwrap_or(""), "member" | "both" | ""))
        })
        .filter(|p| !matches!(p["kind"].as_str().unwrap_or(""), "android" | "phone" | "tablet-android"))
        .map(|p| Pc {
            id: p["id"].as_str().unwrap_or("").to_string(),
            name: p["name"].as_str().unwrap_or("").to_string(),
            online: p["online"] == true,
            relation: p["relation"].as_str().unwrap_or("mine").to_string(),
            kind: p["kind"].as_str().unwrap_or("").to_string(),
            can_wake: p["canWake"] == true,
            last_seen: p["lastSeen"].as_u64().unwrap_or(0),
        })
        .filter(|p| !p.id.is_empty())
        .collect();
    out.sort_by(|a, b| (a.relation != "mine", a.name.to_lowercase()).cmp(&(b.relation != "mine", b.name.to_lowercase())));
    out
}

pub fn read() -> Task<Msg> {
    Task::batch([
        Task::perform(run::spawn_here(run::link_call("status", &json!({}))), |o| Msg::Pcs(M::Read(o))),
        changes(),
        Task::perform(run::spawn_here(run::link_call("apps.status", &json!({}))), |o| Msg::Pcs(M::Updates(o))),
    ])
}

fn changes() -> Task<Msg> {
    Task::perform(run::spawn_here(run::link_call("settings.changes", &json!({}))), |o| Msg::Pcs(M::Changes(o)))
}

/// The PC being changed now (None: this one), as the list has it.
pub fn picked(a: &App) -> Option<Pc> {
    let t = run::target()?;
    Some(a.pcs.list.iter().find(|p| p.id == t.id).cloned().unwrap_or(Pc { id: t.id, name: t.name, online: true, relation: "mine".into(), kind: String::new(), can_wake: false, last_seen: 0 }))
}

fn glyph_of(kind: &str) -> G {
    match kind {
        "handheld" | "deck" => G::Pad,
        "tv" => G::Display,
        "laptop" => G::Display,
        _ => G::Display,
    }
}

/// What kind of Hearth device it is, in words (boards 1 and 3: "Hearth handheld", "Hearth TV").
fn kind_words(kind: &str) -> &'static str {
    match kind {
        "handheld" | "deck" => "Hearth handheld",
        "tv" => "Hearth TV",
        "laptop" => "Hearth laptop",
        _ => "Hearth PC",
    }
}

/// An app's own mark in Update all's list (board 7), the Store's bag for the rest.
fn app_glyph(id: &str) -> G {
    match id {
        "hearth-settings-app" => G::Gear,
        "mantel" | "mantel-rust" => G::Display,
        "hearth-pc-remote-play" => G::Pad,
        "hearth-files-app" => G::Folder,
        "hearth-link" => G::Link,
        "hearth-notes-app" => G::Doc,
        "hearth-task-manager" => G::Tasks,
        _ => G::Store,
    }
}

fn when(ms: u64) -> String {
    if ms == 0 {
        return String::new();
    }
    let secs = (ms / 1000) as i64;
    let now = hearth_ui::time::now();
    let d = (now - secs).max(0);
    if d < 90 {
        "just now".into()
    } else if d < 3600 {
        format!("{} min ago", d / 60)
    } else {
        let tm = hearth_ui::time::local(secs);
        let (h, m) = (tm.hour, tm.min);
        let (h12, ap) = (if h % 12 == 0 { 12 } else { h % 12 }, if h < 12 { "am" } else { "pm" });
        if d < 86_400 { format!("today at {h12}:{m:02} {ap}") } else { format!("on {}/{} at {h12}:{m:02} {ap}", tm.mon + 1, tm.day) }
    }
}

/// Points Settings at a PC (None: this one) and opens the page again there.
fn go_to(a: &mut App, pc: Option<Pc>) -> Task<Msg> {
    a.pcs.open = false;
    a.pcs.toast = None;
    a.pcs.waking = false;
    run::set_target(pc.as_ref().map(|p| Target { id: p.id.clone(), name: p.name.clone() }));
    run::clear_row_note();
    FAMILY.store(pc.as_ref().map(|p| p.relation == "family").unwrap_or(false), std::sync::atomic::Ordering::Relaxed);
    a.sh.desktop = crate::shared::read_desktop();
    a.sh.error.clear();
    a.sh.note.clear();
    let page = a.page;
    let mut t = vec![a.open(page), Task::perform(run::spawn(crate::data::sh(crate::data::INFO)), Msg::Info)];
    // An asleep PC: woken at once (picking it says it wakes it).
    if let Some(p) = pc {
        if !p.online && p.can_wake {
            t.push(Task::done(Msg::Pcs(M::Wake)));
        }
    }
    Task::batch(t)
}

pub fn update(a: &mut App, m: M) -> Task<Msg> {
    match m {
        M::Read(o) => {
            a.pcs.read = true;
            a.pcs.link_ok = o.ok;
            if let Some(v) = o.json() {
                let v = if v.get("peers").is_some() { v } else { v["data"].clone() };
                a.pcs.list = pcs_of(&v);
                a.pcs.me = v["me"]["name"].as_str().unwrap_or("").to_string();
                a.pcs.remote_ok = v["settings"]["remoteSettings"].as_bool().unwrap_or(true);
                FAMILY.store(picked(a).map(|p| p.relation == "family").unwrap_or(false), std::sync::atomic::Ordering::Relaxed);
                // Opened with `--pc ID`: the PC's own name once the list has it (the words on its rows use it).
                if let (Some(t), Some(pc)) = (run::target(), picked(a)) {
                    if t.name != pc.name && a.pcs.list.iter().any(|x| x.id == t.id) {
                        run::set_target(Some(Target { id: t.id, name: pc.name }));
                    }
                }
            }
        }
        M::Open(on) => {
            a.pcs.open = on;
            if on {
                a.pcs.focus = run::target().and_then(|t| a.pcs.list.iter().position(|p| p.id == t.id).map(|i| i + 1)).unwrap_or(0);
                return read();
            }
        }
        M::Pick(None) => return go_to(a, None),
        M::Pick(Some(i)) => {
            let pc = a.pcs.list.get(i).cloned();
            return go_to(a, pc);
        }
        M::Wake => {
            let Some(p) = picked(a) else { return Task::none() };
            a.pcs.waking = true;
            return Task::perform(run::spawn_here(run::link_call("peer.wake", &json!({"id": p.id}))), |o| Msg::Pcs(M::Woke(o)));
        }
        M::WakeId(id) => return Task::perform(run::spawn_here(run::link_call("peer.wake", &json!({"id": id}))), |o| Msg::Pcs(M::Woke(o))),
        M::ShowChanges(on) => {
            a.pcs.show_changes = on;
            if on {
                return changes();
            }
        }
        M::Woke(o) => {
            if !o.ok {
                a.pcs.waking = false;
                a.pcs.msg = format!("Couldn't wake it: {}", o.why());
            }
        }
        M::Tick => {
            if let Some(d) = run::take_done() {
                a.pcs.toast = Some(d);
                a.sh.desktop = crate::shared::read_desktop();
                return Task::perform(run::after(6000), |_| Msg::Pcs(M::ToastOff));
            }
            // An asleep PC answering again: its page read again, live.
            if a.pcs.waking && run::stale_since() == 0 {
                a.pcs.waking = false;
            }
            let mut t = vec![read()];
            if busy(&a.pcs.updates) {
                t.push(Task::perform(run::spawn_here(run::link_call("apps.status", &json!({}))), |o| Msg::Pcs(M::Updates(o))));
            }
            if run::stale_since() > 0 && picked(a).map(|p| p.online).unwrap_or(false) {
                let page = a.page;
                t.push(a.open(page));
            }
            return Task::batch(t);
        }
        M::UpdateAll => {
            a.pcs.updates = json!({"devices": [], "starting": true});
            return Task::perform(run::spawn_here(run::link_call("apps.update", &json!({}))), |o| Msg::Pcs(M::Updates(o)));
        }
        M::Stop => return Task::perform(run::spawn_here(run::link_call("apps.cancel", &json!({}))), |o| Msg::Pcs(M::Updates(o))),
        M::Updates(o) => {
            if let Some(v) = o.json().filter(|v| v.get("devices").is_some()) {
                // nothing ran on any PC yet: just the button
                let ran = v["devices"].as_array().map(|d| d.iter().any(|x| !matches!(x["state"].as_str(), None | Some("idle" | "offline" | "unsupported")))).unwrap_or(false);
                a.pcs.updates = if ran || a.pcs.updates["starting"] == true { v } else { json!({}) };
            } else if !o.ok {
                a.pcs.updates = json!({"error": o.why()});
            }
        }
        M::Changes(o) => {
            a.pcs.changes = o.json().and_then(|v| v["changes"].as_array().cloned()).unwrap_or_default();
            a.pcs.always = o.json().and_then(|v| v["always"].as_array().cloned()).unwrap_or_default().iter()
                .filter_map(|x| Some((x["id"].as_str()?.to_string(), x["name"].as_str().unwrap_or("").to_string()))).collect();
        }
        M::StopAllow(id) => {
            return Task::perform(run::spawn_here(run::link_call("settings.allow.stop", &json!({"peer": id}))), |o| Msg::Pcs(M::Stopped(o)));
        }
        M::Stopped(o) => {
            if !o.ok {
                a.pcs.msg = format!("Couldn't stop allowing: {}", o.why());
            }
            // What Hearth Link has now, read again (never a guess).
            return changes();
        }
        M::RemoteOk(on) => {
            a.pcs.remote_ok = on;
            return Task::perform(run::spawn_here(run::link_call("settings.set", &json!({"remoteSettings": on}))), |o| Msg::Pcs(M::Did(o)));
        }
        M::Kind(id, kind) => {
            let mut cmd = vec!["python3".to_string(), run::shell_helper("hearth-link-settings")];
            cmd.extend(crate::cats::link::kind_args(&id, kind));
            if kind == "mine" {
                a.pcs.msg = "To make it yours again: unpair it, then pair again and pick My device on both.".into();
            }
            return Task::perform(run::spawn_here(cmd), |o| Msg::Pcs(M::Did(o)));
        }
        M::Nothing => {}
        M::Did(o) => {
            if !o.ok {
                a.pcs.msg = format!("Couldn't change that: {}", o.why());
            }
            return read();
        }
        M::Undo => {
            // This change, by its own number in that PC's change history, and no other: it used to put back whatever
            // was newest there when Undo was pressed (the review of Dec 5, 2026).
            let id = a.pcs.toast.as_ref().and_then(|d| d.undo_id);
            a.pcs.toast = None;
            let Some(id) = id else {
                a.pcs.msg = "Couldn't put it back: that change isn't in that PC's change history. Change the setting back by hand.".into();
                return Task::none();
            };
            return Task::perform(run::spawn(vec!["python3".into(), crate::shared::io_helper(), "undo".into(), id.to_string()]), |o| Msg::Pcs(M::Undone(o)));
        }
        M::Undone(o) => {
            // (Putting it back isn't a new "Saved on …".)
            let _ = run::take_done();
            a.pcs.msg = if o.ok { "Put back".into() } else { format!("Couldn't put it back: {}", o.why()) };
            a.sh.desktop = crate::shared::read_desktop();
            let page = a.page;
            return a.open(page);
        }
        M::ToastOff => a.pcs.toast = None,
    }
    Task::none()
}

fn busy(u: &Value) -> bool {
    u["starting"] == true || u["devices"].as_array().map(|d| d.iter().any(|x| matches!(x["state"].as_str(), Some("running" | "waking")))).unwrap_or(false)
}

pub fn subscription(a: &App) -> Subscription<Msg> {
    // Only while something can change: another PC picked (its OK, its answer, a change made), Update all going.
    if run::target().is_some() || busy(&a.pcs.updates) || run::pending().is_some() {
        iced::time::every(std::time::Duration::from_millis(if run::pending().is_some() { 400 } else { 2000 })).map(|_| Msg::Pcs(M::Tick))
    } else {
        Subscription::none()
    }
}

// ------------------------------------------------------------------ what's drawn

/// The words on a setting's own row after it was changed on the picked PC from here: (words, 0 waiting, 1 changed,
/// 2 failed). "Waiting for the OK on <PC>: <what>" while a family member's PC waits; "Changed from this PC just now"
/// after (settings-other-pcs boards 5 and 6). HEARTH_PCS_ROW names the row for CI's pictures.
pub fn row_line(title: &str) -> Option<(String, u8)> {
    let t = run::target()?;
    let note = run::row_note(title).or_else(|| {
        let row = std::env::var("HEARTH_PCS_ROW").ok().filter(|r| r == title)?;
        let pending = std::env::var("HEARTH_PCS_PENDING").ok().filter(|x| !x.is_empty());
        let saved = std::env::var("HEARTH_PCS_SAVED").ok().filter(|x| !x.is_empty());
        let what = pending.clone().or(saved)?;
        Some(run::RowNote { row, what, at: hearth_ui::time::now() as u64 * 1000, pending: pending.is_some(), ok: true })
    })?;
    let what = note.what.strip_prefix("change ").unwrap_or(&note.what).to_string();
    if note.pending {
        return Some((if FAMILY.load(std::sync::atomic::Ordering::Relaxed) { format!("Waiting for their OK on {}: {what}", t.name) } else { format!("Changing it on {}…", t.name) }, 0));
    }
    let ago = (hearth_ui::time::now() - (note.at / 1000) as i64).max(0);
    if !note.ok {
        return Some((format!("Couldn't change it on {}: try again", t.name), 2));
    }
    match ago {
        0..=59 => Some(("Changed from this PC just now".into(), 1)),
        60..=599 => Some((format!("Changed from this PC {} min ago", ago / 60), 1)),
        _ => None,
    }
}

/// The picked PC is asleep: its last-known settings are drawn greyed and can't be pressed.
pub fn asleep(a: &App) -> bool {
    match picked(a) {
        Some(pc) => run::stale_since() > 0 || !pc.online,
        None => false,
    }
}

/// Something going on (a still mark: nothing moves at rest).
fn working<'a>(p: &Pal) -> Element<'a, Msg> {
    ui::glyph(G::Sync, p.accent, 16.0, 2.0)
}

fn btn<'a>(p: &Pal, label: &'a str, primary: bool, m: Option<Msg>) -> Element<'a, Msg> {
    crate::widgets::btn(p, label, if primary { ui::Kind::Primary } else { ui::Kind::Normal }, false, m)
}

fn chip<'a>(p: &Pal, label: &'a str, kind: u8) -> Element<'a, Msg> {
    let (bg, fg) = match kind {
        0 => (Pal::a(p.good, 0.18), p.good),
        1 => (Pal::mix(p.panel2, p.text, 0.1), p.muted),
        _ => (Color::from_rgb8(0x3a, 0x30, 0x48), Color::from_rgb8(0xc9, 0xb2, 0xff)),
    };
    container(t1(label, 12.0, fg)).padding(Padding { top: 3.0, right: 10.0, bottom: 3.0, left: 10.0 }).style(crate::widgets::accent_surface(*p, bg, fg, 11.0, None)).into()
}

/// The PC picker under your name: this laptop, or the PC being changed (orange).
pub fn picker(a: &App) -> Element<'_, Msg> {
    let p = a.sh.p;
    let (name, line, there) = match picked(a) {
        Some(pc) => (pc.name, "Changing its settings from here".to_string(), true),
        None => ("This PC".to_string(), a.sh.info.host.clone(), false),
    };
    let r = row![
        ui::glyph(G::Display, if there { p.accent } else { p.muted }, 16.0, 1.8),
        column![tb(name, 14.0, p.text), t(line, 12.0, p.muted)].spacing(1.0).width(Length::Fill),
        ui::glyph(G::Down, p.muted, 14.0, 2.0)
    ]
    .spacing(10.0)
    .align_y(iced::Center);
    let bg = if there { Color { a: 1.0, ..Pal::mix(p.panel, p.accent, 0.18) } } else { Pal::mix(p.panel, p.bg, 0.2) };
    let border = if there || a.pcs.open { Some((p.accent, 1.5)) } else { None };
    mouse_area(container(r).padding(Padding { top: 9.0, right: 12.0, bottom: 9.0, left: 12.0 }).width(Length::Fill).style(crate::widgets::surface(p.to_owned(), bg, p.r(10.0), border)))
        .on_press(Msg::Pcs(M::Open(!a.pcs.open)))
        .interaction(mouse::Interaction::Pointer)
        .into()
}

/// The PC picker's list (over the page): "Change the settings of", this PC, then each of yours.
pub fn popup(a: &App) -> Option<Element<'_, Msg>> {
    if !a.pcs.open {
        return None;
    }
    let p = a.sh.p;
    let cur = run::target().map(|t| t.id);
    let opt = |i: usize, g: G, name: String, line: String, chipw: Element<'static, Msg>, on: bool, m: Msg| -> Element<'static, Msg> {
        let focused = a.pcs.focus == i;
        let mut r = row![ui::glyph(g, p.text, 18.0, 1.8), column![t1(name, 14.0, p.text), t(line, 12.0, p.muted)].spacing(2.0).width(Length::Fill), chipw].spacing(12.0).align_y(iced::Center);
        if on {
            r = r.push(ui::glyph(G::Check, p.text, 14.0, 2.4));
        }
        let bg = if on { Pal::mix(p.panel, p.text, 0.08) } else { Color::TRANSPARENT };
        mouse_area(container(r).padding(Padding { top: 10.0, right: 12.0, bottom: 10.0, left: 12.0 }).width(Length::Fill).style(crate::widgets::surface(p.to_owned(), bg, 8.0, if focused { Some((p.accent, 2.0)) } else { None })))
            .on_press(m)
            .interaction(mouse::Interaction::Pointer)
            .into()
    };
    let mut c = Column::new().spacing(2.0).push(container(t("Change the settings of", 12.0, p.muted)).padding(Padding { top: 8.0, right: 12.0, bottom: 4.0, left: 12.0 }));
    c = c.push(opt(0, G::Display, "This PC".into(), format!("{} · you are here", a.sh.info.host.clone()), chip(&p, "On", 0), cur.is_none(), Msg::Pcs(M::Pick(None))));
    for (i, pc) in a.pcs.list.iter().enumerate() {
        let line = match (pc.online, pc.relation.as_str()) {
            (_, "family") => "Family: they say OK on their PC first".to_string(),
            (true, _) => format!("{} · on", kind_words(&pc.kind)),
            (false, _) if pc.can_wake => format!("Asleep since {}: picking it wakes it", when(pc.last_seen)),
            (false, _) => format!("Off since {}", when(pc.last_seen)),
        };
        let ch = if !pc.online { chip(&p, "Asleep", 1) } else if pc.relation == "family" { chip(&p, "On", 2) } else { chip(&p, "On", 0) };
        c = c.push(opt(i + 1, glyph_of(&pc.kind), pc.name.clone(), line, ch, cur.as_deref() == Some(pc.id.as_str()), Msg::Pcs(M::Pick(Some(i)))));
    }
    if a.pcs.read && a.pcs.list.is_empty() {
        c = c.push(container(t(if a.pcs.link_ok { "None of your other PCs are paired yet: pair them in Your devices" } else { "Hearth Link isn't running, so your other PCs can't be reached" }, 13.0, p.muted)).padding(12.0));
    }
    Some(container(c).padding(8.0).width(Length::Fixed(380.0)).style(crate::widgets::surface(p.to_owned(), p.panel, 12.0, Some((Pal::a(p.text, 0.12), 1.0)))).into())
}

/// The line over every page while another PC is picked (orange), asleep (grey, Wake it) or a family member's.
pub fn banner(a: &App) -> Option<Element<'_, Msg>> {
    let pc = picked(a)?;
    let p = a.sh.p;
    let back = btn(&p, "Back to this PC", false, Some(Msg::Pcs(M::Pick(None))));
    let stale = run::stale_since();
    if stale > 0 || !pc.online {
        let since = if stale > 1 { when(stale) } else { when(pc.last_seen) };
        let words = column![
            tb(format!("{} is asleep", pc.name), 14.0, p.text),
            t(if since.is_empty() { "So its settings can't be changed right now.".to_string() } else { format!("So its settings can't be changed right now. Below is what it had when it was last on ({since}).") }, 13.0, p.muted)
        ]
        .spacing(2.0)
        .width(Length::Fill);
        let wake = btn(&p, "Wake it", true, if pc.can_wake && !a.pcs.waking { Some(Msg::Pcs(M::Wake)) } else { None });
        let mut c = Column::new().spacing(8.0).push(
            container(row![ui::glyph(G::Moon, p.muted, 18.0, 1.8), words, wake, back].spacing(14.0).align_y(iced::Center)).padding(Padding { top: 12.0, right: 18.0, bottom: 12.0, left: 18.0 }).width(Length::Fill).style(crate::widgets::surface(p.to_owned(), p.panel, p.r(10.0), None)),
        );
        if a.pcs.waking {
            c = c.push(crate::widgets::srow(&p, G::Wifi, "Waking it over your home network", "It wakes in about 10 seconds when it's plugged in; then its settings open here by themselves", working(&p)));
        } else if !pc.can_wake {
            c = c.push(t("This PC can't be woken from the network: turn it on, and its settings open here by themselves.", 13.0, p.muted));
        }
        return Some(c.into());
    }
    let family = pc.relation == "family";
    let line = if family {
        format!("You're changing {}'s settings. It's a family member's PC, so they say OK on their screen before each change. Nothing of yours goes onto it.", pc.name)
    } else {
        format!("You're changing {}'s settings from this PC. Each change is saved on {} at once, kept there, and shows in its change history.", pc.name, pc.name)
    };
    let tone = Color { a: 1.0, ..Pal::mix(p.bg, p.accent, 0.22) };
    let mut c = Column::new().spacing(8.0).push(
        container(row![ui::glyph(if family { G::Home } else { G::Display }, p.accent, 18.0, 1.8), container(t(line, 13.5, Pal::mix(p.text, p.accent, 0.25))).width(Length::Fill), back].spacing(14.0).align_y(iced::Center))
            .padding(Padding { top: 12.0, right: 18.0, bottom: 12.0, left: 18.0 })
            .width(Length::Fill)
            .style(crate::widgets::surface(p.to_owned(), tone, p.r(10.0), None)),
    );
    // HEARTH_PCS_PENDING: a change waiting, for CI's pictures (as if one were running)
    if let Some(w) = run::pending().or_else(|| std::env::var("HEARTH_PCS_PENDING").ok().filter(|x| !x.is_empty())) {
        // The words go on the setting's own row (widgets::pc_note); here only when it isn't known which row it was.
        let on_row = std::env::var("HEARTH_PCS_ROW").map(|r| !r.is_empty()).unwrap_or(false) || run::pending_row().is_some();
        if !on_row {
            let who = if family { format!("Waiting for the OK on {}: {w}", pc.name) } else { format!("Changing it on {}: {w}", pc.name) };
            c = c.push(crate::widgets::srow(&p, G::Clock, who, if family { "They see it on their PC: Allow, Not now, or Always allow" } else { "" }, working(&p)));
        }
        if family {
            c = c.push(column![
                tb("What they see on their PC", 15.0, p.text),
                crate::widgets::srow(&p, G::Users, format!("\"{} wants to {w} on this PC\"", if a.sh.info.real.is_empty() { "You".to_string() } else { a.sh.info.real.clone() }), "Allow · Not now · Always allow (until they turn it off)", row![chip(&p, "Allow", 0), chip(&p, "Not now", 1)].spacing(8.0).align_y(iced::Center).into()),
            ].spacing(8.0));
        }
    }
    if !a.pcs.msg.is_empty() {
        c = c.push(t(a.pcs.msg.clone(), 13.0, p.muted));
    }
    Some(c.into())
}

/// "Saved on <PC>" with Undo, at the bottom right for a few seconds after a change there.
pub fn toast(a: &App) -> Option<Element<'_, Msg>> {
    // HEARTH_PCS_SAVED: "Saved on …" for CI's pictures (as if a change had just been made)
    let shown;
    let d = match a.pcs.toast.as_ref() {
        Some(d) => d,
        None => {
            let w = std::env::var("HEARTH_PCS_SAVED").ok().filter(|x| !x.is_empty())?;
            shown = run::Done { what: w, at: 0, ok: true, undo: true, why: String::new(), undo_id: None };
            &shown
        }
    };
    let pc = picked(a)?;
    let p = a.sh.p;
    let words = if d.ok { format!("✓ Saved on {}: {}", pc.name, d.what) } else { format!("Couldn't {} on {}: {}", d.what, pc.name, d.why) };
    let mut r = row![t1(words, 14.0, if d.ok { Color::from_rgb8(0xd8, 0xf5, 0xe3) } else { p.text })].spacing(14.0).align_y(iced::Center);
    if d.ok && d.undo {
        r = r.push(btn(&p, "Undo", false, Some(Msg::Pcs(M::Undo))));
    }
    let bg = if d.ok { Color::from_rgb8(0x2f, 0x4a, 0x3a) } else { p.panel };
    Some(container(container(r).padding(Padding { top: 12.0, right: 18.0, bottom: 12.0, left: 18.0 }).style(crate::widgets::surface(p, bg, 10.0, None))).align_right(Length::Fill).align_bottom(Length::Fill).padding(Padding { top: 0.0, right: 40.0, bottom: 66.0, left: 0.0 }).into())
}

/// The crumb's " · <PC>" while another PC is picked.
pub fn crumb_suffix(a: &App) -> Option<String> {
    picked(a).map(|p| format!(" · {}", p.name))
}

// ------------------------------------------------------------------ Your devices and Updates

/// Your devices' rows: change any of your PCs from here, Update all Hearth apps, each PC with Settings (and Wake), the
/// switch that lets your other PCs change this one, and what was changed here from elsewhere.
pub fn devices_rows(a: &App) -> Vec<Element<'_, Msg>> {
    let p = a.sh.p;
    let mut v: Vec<Element<'_, Msg>> = Vec::new();
    if run::target().is_some() {
        return v;
    }
    v.push(crate::widgets::srow(&p, G::Check, "Change any of your PCs from here", "Every Hearth PC of yours: its Settings, as if you were sitting at it. Pick one below, or use the PC picker at the top left (X).", Space::new().into()));
    let ready = a.pcs.list.iter().filter(|x| x.relation == "mine").count();
    v.push(crate::widgets::srow(&p, G::Update, "Hearth apps on all your PCs", format!("This PC and your {ready} other PC{}: the asleep ones are woken first", if ready == 1 { "" } else { "s" }), btn(&p, "Update all Hearth apps", true, if busy(&a.pcs.updates) { None } else { Some(Msg::Pcs(M::UpdateAll)) })));
    v.push(crate::widgets::head(&p, "Your PCs"));
    v.push(crate::widgets::srow(&p, G::Display, format!("{} · this PC", a.sh.info.host.clone()), "Hearth · you are here · always yours", row![chip(&p, "On", 0), kind_seg(&p, None)].spacing(10.0).align_y(iced::Center).into()));
    for (i, pc) in a.pcs.list.iter().enumerate() {
        let state = if pc.online { "on" } else if pc.last_seen > 0 { "asleep" } else { "not seen yet" };
        let what = kind_words(&pc.kind);
        let line = if pc.relation == "family" { format!("{what} · a family member's: they say OK on their PC before a change") } else { format!("{what} · paired · {state}{}", if !pc.online && pc.last_seen > 0 { format!(" since {}", when(pc.last_seen)) } else { String::new() }) };
        let mut right = row![chip(&p, if pc.online { "On" } else { "Asleep" }, if pc.relation == "family" { 2 } else if pc.online { 0 } else { 1 })].spacing(10.0).align_y(iced::Center);
        if !pc.online && pc.can_wake {
            let id = pc.id.clone();
            right = right.push(btn(&p, "Wake", false, Some(Msg::Pcs(M::WakeId(id)))));
        }
        right = right.push(btn(&p, "Settings", true, Some(Msg::Pcs(M::Pick(Some(i))))));
        right = right.push(kind_seg(&p, Some(pc)));
        v.push(crate::widgets::srow(&p, glyph_of(&pc.kind), pc.name.clone(), line, right.into()));
    }
    if !a.pcs.msg.is_empty() {
        v.push(t(a.pcs.msg.clone(), 13.0, p.muted).into());
    }
    v.push(crate::widgets::head(&p, "Changing settings on your other PCs"));
    v.push(crate::widgets::srow(&p, G::Shield, "Let my other PCs change this PC's settings", "Only your own devices (Mine). Family and friends never can.", crate::widgets::switch(&p, a.pcs.remote_ok, Some(Msg::Pcs(M::RemoteOk(!a.pcs.remote_ok))))));
    for (id, name) in &a.pcs.always {
        let who = if name.is_empty() { "A family member's PC".to_string() } else { name.clone() };
        v.push(crate::widgets::srow(&p, G::Shield, format!("{who} is always allowed to change this PC's settings"), "You picked Always allow when they asked. They still ask before looking.", btn(&p, "Stop allowing", false, Some(Msg::Pcs(M::StopAllow(id.clone()))))));
    }
    let n_today = a.pcs.changes.iter().filter(|c| hearth_ui::time::now() - (c["at"].as_u64().unwrap_or(0) / 1000) as i64 <= 86_400).count();
    let last_from = a.pcs.changes.first().and_then(|c| c["from"].as_str()).unwrap_or("").to_string();
    let val = if a.pcs.changes.is_empty() { "none yet".to_string() } else { format!("{n_today} today{}", if last_from.is_empty() { String::new() } else { format!(" · from {last_from}") }) };
    v.push(crate::widgets::link_row(&p, G::Clock, "Changes made from another PC", format!("What was changed here from elsewhere, and from which PC · {val}"), Msg::Pcs(M::ShowChanges(true))));
    if a.pcs.show_changes {
        for c in a.pcs.changes.iter().take(20) {
            v.push(crate::widgets::srow(&p, G::Clock, c["what"].as_str().unwrap_or("").to_string(), format!("From {} · {}", c["from"].as_str().unwrap_or(""), when(c["at"].as_u64().unwrap_or(0))), Space::new().into()));
        }
    }
    v
}

/// Mine / Family / Friend on a PC's own row (board 1; None: this PC, always yours). Mine on a family member's PC
/// says how it becomes yours again (pairing again on both, which hearth-link-settings make-mine says).
fn kind_seg<'a>(p: &Pal, pc: Option<&Pc>) -> Element<'a, Msg> {
    let Some(pc) = pc else {
        return crate::widgets::seg(p, vec![("Mine".to_string(), true, None), ("Family".to_string(), false, None), ("Friend".to_string(), false, None)]);
    };
    let to = |k: &'static str| Some(Msg::Pcs(M::Kind(pc.id.clone(), k)));
    crate::widgets::seg(p, vec![
        ("Mine".to_string(), pc.relation == "mine", if pc.relation == "mine" { None } else { to("mine") }),
        ("Family".to_string(), pc.relation == "family", if pc.relation == "family" { None } else { to("family") }),
        ("Friend".to_string(), false, to("friend")),
    ])
}

/// Updates: Update all Hearth apps (here and on all your PCs) with each PC's apps and their bars, Stop.
pub fn updates_rows(a: &App) -> Vec<Element<'_, Msg>> {
    let p = a.sh.p;
    let mut v: Vec<Element<'_, Msg>> = Vec::new();
    let u = &a.pcs.updates;
    let devices = u["devices"].as_array().cloned().unwrap_or_default();
    if devices.is_empty() && u["starting"] != true {
        v.push(crate::widgets::srow(&p, G::Update, "Update all Hearth apps", "On this PC and all your other PCs at once: nothing restarts by itself", btn(&p, "Update all Hearth apps", true, Some(Msg::Pcs(M::UpdateAll)))));
        if let Some(e) = u["error"].as_str() {
            v.push(t(format!("Couldn't start it: {e}"), 13.0, p.muted).into());
        }
        return v;
    }
    let all: Vec<&Value> = devices.iter().flat_map(|d| d["apps"].as_array().map(|x| x.iter().collect::<Vec<_>>()).unwrap_or_default()).collect();
    let done = all.iter().filter(|x| matches!(x["state"].as_str(), Some("done" | "skipped" | "error"))).count();
    let going = busy(u);
    let head_line = if going { format!("{done} of {} done on this PC and your other PCs · nothing restarts by itself", all.len()) } else { format!("{done} of {} done · nothing restarted by itself: each uses its new version from its next start", all.len()) };
    v.push(crate::widgets::srow(&p, G::Update, if going { "Updating all Hearth apps" } else { "Hearth apps updated" }, head_line, if going { btn(&p, "Stop", false, Some(Msg::Pcs(M::Stop))) } else { btn(&p, "Update all again", false, Some(Msg::Pcs(M::UpdateAll))) }));
    for d in &devices {
        let name = if d["me"] == true { "This PC".to_string() } else { d["name"].as_str().unwrap_or("").to_string() };
        v.push(crate::widgets::head(&p, name.clone()));
        match d["state"].as_str() {
            Some("waking") => v.push(crate::widgets::srow(&p, G::Moon, "Waking it to update", "Its Hearth apps update once it's on", working(&p))),
            Some("offline") => v.push(crate::widgets::srow(&p, G::Moon, "Asleep or off", "It can't be woken from the network: its apps update when you turn it on and press Update all again", Space::new().into())),
            Some("unsupported") => v.push(crate::widgets::srow(&p, G::Info, "Needs a newer Hearth Link", "Update Hearth Link on it in the Hearth Store once, then this works there too", Space::new().into())),
            _ => {}
        }
        let apps = d["apps"].as_array().cloned().unwrap_or_default();
        if apps.is_empty() && matches!(d["state"].as_str(), Some("done")) {
            v.push(crate::widgets::srow(&p, G::Check, "Everything is up to date", "", chip(&p, "Done", 0)));
        }
        if apps.is_empty() && d["state"] == "error" {
            let why = d["error"].as_str().unwrap_or("Check that it's online and press Update all again").to_string();
            v.push(crate::widgets::srow(&p, G::Info, "Couldn't look for updates", why, chip(&p, "Didn't update", 1)));
        }
        for x in apps {
            let st = x["state"].as_str().unwrap_or("");
            let pct = x["pct"].as_f64().unwrap_or(0.0);
            let line = match (x["from"].as_str(), x["to"].as_str()) {
                (Some(f), Some(t_)) if st != "done" => format!("{f} → {t_}"),
                (_, Some(t_)) => format!("{t_}{}", x["note"].as_str().map(|n| format!(" · {n}")).unwrap_or_default()),
                _ => x["note"].as_str().unwrap_or("").to_string(),
            };
            let right: Element<'_, Msg> = match st {
                "done" => chip(&p, "Done", 0),
                "skipped" => chip(&p, "In the Store", 1),
                "error" => chip(&p, "Didn't update", 1),
                _ => row![
                    t1(match st { "downloading" => "Downloading", "installing" => "Installing", _ => "Waiting" }, 13.0, p.muted),
                    Element::from(container(ui::bar(vec![(((pct / 100.0) as f32).clamp(0.0, 1.0), p.accent)], Pal::mix(p.panel, p.text, 0.12), 6.0, 3.0)).width(Length::Fixed(160.0))),
                    t1(format!("{pct:.0}%"), 13.0, p.text)
                ]
                .spacing(12.0)
                .align_y(iced::Center)
                .into(),
            };
            let sub = if st == "error" { x["note"].as_str().unwrap_or("").to_string() } else { line };
            v.push(crate::widgets::srow(&p, app_glyph(x["app"].as_str().unwrap_or("")), x["name"].as_str().unwrap_or("").to_string(), sub, right));
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn your_pcs_and_family_members_pcs_are_listed_not_friends() {
        let v = json!({"name": "chris-hearth-laptop", "peers": [
            {"id": "a", "name": "chris-hearth", "online": true, "relation": "mine", "canWake": true, "lastSeen": 5},
            {"id": "b", "name": "dad-hearth", "online": true, "relation": "family", "familySide": "member"},
            {"id": "c", "name": "jake-pc", "online": true, "relation": "friend"},
            {"id": "d", "name": "chris-hearth-legiongo", "online": false, "relation": "mine", "canWake": true, "kind": "handheld"},
            {"id": "e", "name": "aunts-pc", "online": true, "relation": "family", "familySide": "helper"}
        ]});
        let l = pcs_of(&v);
        let names: Vec<&str> = l.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["chris-hearth", "chris-hearth-legiongo", "dad-hearth"], "yours first, then family PCs you help on; never friends' or ones that help on yours");
        assert!(!l[1].online && l[1].can_wake);
    }

    #[test]
    fn update_all_is_going_while_any_pc_is() {
        assert!(busy(&json!({"starting": true})));
        assert!(busy(&json!({"devices": [{"state": "done"}, {"state": "waking"}]})));
        assert!(!busy(&json!({"devices": [{"state": "done"}, {"state": "offline"}]})));
    }
}
