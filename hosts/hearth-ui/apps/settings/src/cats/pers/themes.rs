//! Themes (docs/mockups/checklists/whole-themes.md; Mantel's SetThemes.qml is the same page): pick one and the whole
//! desktop looks and works that way. hosts/hearth-layout's library does the switching (theme.rs: what was there is kept
//! first, merged, atomic, .bak), off the window's thread. A switch is a try: Mantel asks "Keep this theme?" on the
//! desktop, and this page asks too, so there's always something that puts it back when nobody answers. Opening the page
//! writes nothing.

use super::layout::Mini;
use super::{kit, Msg};
use crate::widgets::*;
use crate::App;
use hearth_layout::{apply, theme};
use hearth_ui::run;
use hearth_ui::ui::{self, t, ts, G};
use hearth_ui::Pal;
use iced::widget::{column, container, mouse_area, row, Canvas, Column, Row};
use iced::{mouse, Color, Element, Length, Subscription, Task};
use serde_json::Value;

type E<'a> = Element<'a, Msg>;

#[derive(Debug, Clone)]
pub enum TMsg {
    Read(Value),
    Pics,
    Pick(String),
    Part(String, bool),
    Find(String),
    /// one from the Hearth Store (its app there)
    Get(String),
    Naming(bool),
    /// Make your own, from another page (own.rs Edit)
    NameIt,
    Name(String),
    Save,
    Use,
    Keep,
    Back,
    Remove,
    Tick,
    Did(Result<(), String>),
}

#[derive(Default)]
pub struct Th {
    /// theme.rs status(): the themes, the parts, the one in use and the one being tried
    pub v: Value,
    pub picked: String,
    /// parts left out of the switch besides Colors and wallpaper, which starts off (yours stay)
    pub off: Vec<String>,
    pub colors: bool,
    pub find: String,
    pub naming: bool,
    pub name: String,
    pub msg: String,
    pub left: u64,
    pub busy: bool,
}

/// Does something with the library on a thread of its own.
fn job(f: impl FnOnce() -> Result<(), String> + Send + 'static) -> Task<Msg> {
    let (tx, rx) = futures::channel::oneshot::channel();
    let _ = std::thread::Builder::new().name("hearth-settings-themes".into()).spawn(move || {
        let r = f();
        if r.is_ok() {
            apply::window_buttons();
        }
        let _ = tx.send(r);
    });
    Task::perform(async move { rx.await.unwrap_or_else(|_| Err("It stopped. Try again.".into())) }, |r| Msg::Th(TMsg::Did(r)))
}
fn read() -> Task<Msg> {
    let (tx, rx) = futures::channel::oneshot::channel();
    let _ = std::thread::Builder::new().name("hearth-settings-themes".into()).spawn(move || {
        let _ = tx.send(theme::status());
    });
    Task::perform(async move { rx.await.unwrap_or(Value::Null) }, |v| Msg::Th(TMsg::Read(v)))
}

pub fn open(st: &mut Th) -> Task<Msg> {
    st.msg.clear();
    st.naming = false;
    read()
}

fn list(st: &Th) -> Vec<&Value> {
    st.v["themes"].as_array().map(|a| a.iter().collect()).unwrap_or_default()
}
fn id_of(v: &Value) -> &str {
    v["id"].as_str().unwrap_or("")
}
fn yes(v: &Value, k: &str) -> bool {
    v[k].as_bool().unwrap_or(false)
}
fn named(st: &Th, id: &str) -> String {
    list(st).into_iter().find(|t| id_of(t) == id).and_then(|t| t["name"].as_str()).unwrap_or("your desktop").to_string()
}
/// The one picked, else the first that isn't in use.
fn picked(st: &Th) -> Option<&Value> {
    let l = list(st);
    l.iter().find(|t| id_of(t) == st.picked).or_else(|| l.iter().find(|t| !yes(t, "inUse"))).copied()
}
/// One you've used before (and your own desktop) comes back whole, as you left it.
fn going_home(v: &Value) -> bool {
    id_of(v) == theme::OWN || yes(v, "usedBefore")
}
fn has(v: &Value, part: &str) -> bool {
    v["groups"].as_array().map(|g| g.iter().any(|x| x == part)).unwrap_or(false)
}
fn is_on(st: &Th, v: &Value, part: &str) -> bool {
    has(v, part) && if part == "colors" { st.colors } else { !st.off.iter().any(|x| x == part) }
}
fn parts(st: &Th, v: &Value) -> Vec<String> {
    theme::GROUPS.iter().map(|g| g.0).filter(|g| is_on(st, v, g)).map(String::from).collect()
}
fn picture(v: &Value) -> String {
    if yes(v, "mine") {
        String::new()
    } else {
        run::shell_helper(&format!("images/themes/{}.jpg", id_of(v)))
    }
}

pub fn update(st: &mut Th, m: TMsg) -> Task<Msg> {
    match m {
        TMsg::Read(v) => {
            if v.is_object() {
                if let Some(e) = v["problem"].as_str().filter(|e| !e.is_empty()) {
                    st.msg = e.to_string();
                }
                st.left = v["trying"]["left"].as_u64().unwrap_or(0);
                st.v = v;
                if let Some(f) = crate::pics::load(list(st).iter().map(|t| (picture(t), crate::pics::THEME)).collect()) {
                    return Task::perform(f, |_| Msg::Th(TMsg::Pics));
                }
            } else {
                st.msg = "Your themes couldn't be read. Close Settings and open it again.".into();
            }
        }
        TMsg::Pics => {}
        TMsg::Pick(id) => st.picked = id,
        TMsg::Part(g, on) => {
            if g == "colors" {
                st.colors = on;
            } else if on {
                st.off.retain(|x| *x != g);
            } else {
                st.off.push(g);
            }
        }
        TMsg::Find(s) => st.find = s,
        TMsg::Get(id) => run::detached(&["hearth-store-app", "--app", id.as_str()]),
        TMsg::Naming(on) => st.naming = on,
        TMsg::NameIt => return Task::done(Msg::Go("themes")).chain(Task::done(Msg::Th(TMsg::Naming(true)))),
        TMsg::Name(s) => st.name = s,
        TMsg::Save => {
            let n = st.name.trim().to_string();
            if n.is_empty() {
                st.msg = "Give it a name first.".into();
                return Task::none();
            }
            st.naming = false;
            st.name.clear();
            return start(st, move || theme::save(&n).map(|_| ()));
        }
        TMsg::Use => {
            let Some(v) = picked(st) else { return Task::none() };
            let (id, p) = (id_of(v).to_string(), if going_home(v) { Vec::new() } else { parts(st, v) });
            return start(st, move || theme::switch(&id, &p));
        }
        TMsg::Keep => return start(st, || theme::keep().map(|_| ())),
        TMsg::Back => return start(st, theme::back),
        TMsg::Remove => {
            let Some(id) = picked(st).map(|v| id_of(v).to_string()) else { return Task::none() };
            st.picked.clear();
            return start(st, move || theme::remove(&id));
        }
        // the countdown: read again each second (it may have been answered on the desktop), and put back when it's over
        TMsg::Tick => {
            if st.busy {
                return Task::none();
            }
            st.left = st.left.saturating_sub(1);
            if st.left == 0 {
                return start(st, || theme::settle(false).map(|_| ()));
            }
            return read();
        }
        TMsg::Did(r) => {
            st.busy = false;
            match r {
                Ok(()) => st.msg.clear(),
                Err(e) => st.msg = e,
            }
            return read();
        }
    }
    Task::none()
}
fn start(st: &mut Th, f: impl FnOnce() -> Result<(), String> + Send + 'static) -> Task<Msg> {
    if st.busy {
        return Task::none();
    }
    st.busy = true;
    job(f)
}

pub fn subscription(st: &Th) -> Subscription<Msg> {
    // only while one is being tried: nothing runs at rest
    if st.v["trying"].is_object() {
        iced::time::every(std::time::Duration::from_secs(1)).map(|_| Msg::Th(TMsg::Tick))
    } else {
        Subscription::none()
    }
}

// ---------------------------------------------------------------- the page
fn face<'a>(p: &Pal, v: &Value, w: f32) -> E<'a> {
    let h = w * 9.0 / 16.0;
    match crate::pics::get(&picture(v), crate::pics::THEME) {
        Some(pic) => crate::pics::tile(pic, w, h),
        None => match serde_json::from_value(v["layout"].clone()) {
            Ok(lay) => Canvas::new(Mini { lay, p: *p }).width(Length::Fixed(w)).height(Length::Fixed(h)).into(),
            Err(_) => container(t("", 1.0, p.muted)).width(Length::Fixed(w)).height(Length::Fixed(h)).style(ui::boxed(p.panel2, p.r(8.0), None)).into(),
        },
    }
}

fn card_of<'a>(p: &Pal, st: &Th, v: &Value) -> E<'a> {
    let w = sz(218.0); // two beside the picked one at the window's first size
    let id = id_of(v).to_string();
    let on = picked(st).map(|x| id_of(x) == id).unwrap_or(false);
    let pic = container(face(p, v, w)).padding(4.0).style(ui::boxed(Color::TRANSPARENT, p.r(10.0), Some((if on { p.accent } else { p.line }, if on { 3.0 } else { 1.0 }))));
    let about = v["about"].as_str().filter(|s| !s.is_empty()).unwrap_or("Yours").to_string();
    let words = column![ts(v["name"].as_str().unwrap_or("").to_string(), sz(15.0), p.text), t(about, sz(12.5), p.muted)].spacing(2.0).width(Length::Fill);
    let go = Some(Msg::Th(TMsg::Pick(id.clone())));
    let b = if yes(v, "inUse") {
        btn(p, "In use", ui::Kind::Primary, false, go)
    } else {
        btn(p, if on { "Picked" } else { "Pick" }, ui::Kind::Normal, false, go)
    };
    let c = column![pic, row![words, b].spacing(8.0).align_y(iced::Center)].spacing(9.0).width(Length::Fixed(w + 8.0));
    mouse_area(c).on_press(Msg::Th(TMsg::Pick(id))).interaction(mouse::Interaction::Pointer).into()
}

fn side<'a>(p: &Pal, st: &Th, v: &Value) -> E<'a> {
    let home = going_home(v);
    let mut c = Column::new().spacing(10.0).push(ts(v["name"].as_str().unwrap_or("").to_string(), sz(21.0), p.text)).push(face(p, v, sz(320.0)));
    if !home {
        c = c.push(ts("What switches", sz(15.0), p.text));
        for (g, name) in theme::GROUPS {
            let (can, on) = (has(v, g), is_on(st, v, g));
            let msg = if can { Some(Msg::Th(TMsg::Part(g.to_string(), !on))) } else { None };
            let mut words = Column::new().spacing(1.0).width(Length::Fill).push(t(*name, sz(14.0), if can { p.text } else { p.muted }));
            if !can {
                words = words.push(t("Not ready in this theme yet", sz(12.0), p.muted));
            }
            c = c.push(row![words, switch(p, on, msg)].spacing(12.0).align_y(iced::Center));
        }
    }
    let trying = st.v["trying"].is_object();
    let none = !home && parts(st, v).is_empty();
    let (label, can) = if yes(v, "inUse") {
        ("In use", false)
    } else if trying {
        ("Answer the question first", false)
    } else if none {
        ("Pick something to switch", false)
    } else {
        ("Switch to this theme", !st.busy)
    };
    c = c.push(btn(p, label, ui::Kind::Primary, false, if can { Some(Msg::Th(TMsg::Use)) } else { None }));
    if yes(v, "mine") && !yes(v, "inUse") && !trying {
        c = c.push(btn(p, "Delete this theme", ui::Kind::Normal, false, Some(Msg::Th(TMsg::Remove))));
    }
    c = c.push(t(
        if home { "Everything goes back to how you left it here. Your open apps stay open." } else { "Your open apps stay open. Hearth keeps your own setup, so switching back puts everything where it was." },
        sz(12.5),
        p.muted,
    ));
    if let Some(by) = v["credit"].as_str().filter(|s| !s.is_empty()) {
        c = c.push(t(by.to_string(), sz(11.5), p.muted));
    }
    container(c).padding(18.0).width(Length::Fixed(sz(320.0) + 36.0)).style(ui::boxed(p.panel, p.r(14.0), Some((p.line, 1.0)))).into()
}

/// More in the Hearth Store: each opens there to Get; one that isn't in the Store's list yet is dim, and says so.
fn more<'a>(p: &Pal, st: &Th) -> Option<E<'a>> {
    let l: Vec<&Value> = st.v["more"].as_array()?.iter().filter(|m| !yes(m, "have")).collect();
    if l.is_empty() {
        return None;
    }
    let mut r = Row::new().spacing(10.0);
    for m in &l {
        let go = yes(m, "inStore").then(|| Msg::Th(TMsg::Get(m["app"].as_str().unwrap_or("").to_string())));
        r = r.push(btn(p, m["name"].as_str().unwrap_or("").to_string(), ui::Kind::Normal, false, go));
    }
    let mut c = Column::new().spacing(12.0).push(ts("More in the Hearth Store", sz(15.0), p.text)).push(r.wrap().vertical_spacing(10.0));
    if l.iter().any(|m| !yes(m, "inStore")) {
        c = c.push(t("The dim ones aren't in the Hearth Store on this PC yet. Open the Store to look for new things.", sz(12.5), p.muted));
    }
    Some(c.into())
}

pub fn page(a: &App) -> E<'_> {
    let p = a.sh.p;
    let st = &a.pers.th;
    // The themes' looks, and the question on the desktop, are Mantel's: one from before them can't show either.
    if !std::path::Path::new(&run::shell_helper("Themes.qml")).is_file() {
        return srow(&p, G::Palette, "Themes need the newest Mantel", "Update Mantel in the Hearth Store, then come back here.", btn(&p, "See updates", ui::Kind::Primary, false, Some(Msg::Go("updates"))));
    }
    if !st.v.is_object() {
        return if st.msg.is_empty() { t("Reading your themes…", sz(14.0), p.muted).into() } else { kit::said(&p, &st.msg, true) };
    }
    let mut c = Column::new().spacing(16.0);
    if st.v["trying"].is_object() {
        let from = named(st, st.v["trying"]["from"].as_str().unwrap_or(""));
        c = c.push(srow(
            &p,
            G::Palette,
            "Keep this theme?",
            format!("It goes back to {from} by itself in {} seconds if you don't answer.", st.left),
            row![btn(&p, "Go back", ui::Kind::Normal, false, Some(Msg::Th(TMsg::Back))), btn(&p, "Keep it", ui::Kind::Primary, false, Some(Msg::Th(TMsg::Keep)))].spacing(10.0).into(),
        ));
    }
    c = c.push(
        row![field(&p, "Find a theme", &st.find, |s| Msg::Th(TMsg::Find(s))), btn(&p, "+ Make your own", ui::Kind::Normal, false, Some(Msg::Th(TMsg::Naming(!st.naming))))].spacing(12.0).align_y(iced::Center),
    );
    if st.naming {
        c = c.push(
            row![
                field(&p, "A name for your desktop as it is now", &st.name, |s| Msg::Th(TMsg::Name(s))).on_submit(Msg::Th(TMsg::Save)),
                btn(&p, "Save", ui::Kind::Primary, false, Some(Msg::Th(TMsg::Save))),
                btn(&p, "Cancel", ui::Kind::Normal, false, Some(Msg::Th(TMsg::Naming(false))))
            ]
            .spacing(10.0)
            .align_y(iced::Center),
        );
    }
    if !st.msg.is_empty() {
        c = c.push(kit::said(&p, &st.msg, true));
    }
    let find = st.find.trim().to_lowercase();
    let mut g = Row::new().spacing(16.0);
    let mut n = 0;
    for v in list(st) {
        if find.is_empty() || format!("{} {}", v["name"].as_str().unwrap_or(""), v["about"].as_str().unwrap_or("")).to_lowercase().contains(&find) {
            g = g.push(card_of(&p, st, v));
            n += 1;
        }
    }
    let cards: E<'_> = if n == 0 { t("No theme is called that.", sz(14.0), p.muted).into() } else { g.wrap().vertical_spacing(20.0).into() };
    let cards: E<'_> = match more(&p, st).filter(|_| find.is_empty()) {
        Some(m) => column![cards, m].spacing(26.0).into(),
        None => cards,
    };
    let mut both = Row::new().spacing(22.0).push(container(cards).width(Length::Fill));
    if let Some(v) = picked(st) {
        both = both.push(side(&p, st, v));
    }
    c.push(both).into()
}
