//! Hearth › Routines (docs/mockups/checklists/mantel-rise.md): how many are on, each with its switch, and Open Routines,
//! where they're made and changed (Mantel's RoutinesWindow.qml). They're in ~/.local/share/nimbus/routines.json, read
//! here as it is now and changed through hearth_settings_io (merged, atomic, a .bak: red flag 9); Mantel watches the file,
//! so a change here is in place at once. A file that can't be read says so and is never written over.

use crate::shared::Shared;
use crate::widgets::*;
use crate::App;
use hearth_ui::run;
use hearth_ui::ui::{Kind, G};
use iced::widget::Column;
use iced::{Element, Subscription, Task};
use serde_json::{json, Value};

pub const PAGES: &[&str] = &["routines"];

#[derive(Debug, Clone, Default, PartialEq)]
pub enum Mine {
    #[default]
    NotRead,
    /// It's there and can't be read
    Broken,
    /// The list as it is (what this version doesn't know in it is kept)
    List(Vec<Value>),
}

#[derive(Default)]
pub struct State {
    pub mine: Mine,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Read(Mine),
    Turn(String, bool),
    Saved(run::Output),
    Open,
    Opened(run::Output),
}

fn path() -> std::path::PathBuf {
    hearth_ui::paths::home().join(".local/share/nimbus/routines.json")
}
fn read_at(p: &std::path::Path) -> Mine {
    match std::fs::read(p) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Mine::List(Vec::new()),
        Err(_) => Mine::Broken,
        Ok(b) => match serde_json::from_slice::<Value>(&b) {
            Ok(v) if v.is_object() => Mine::List(v["list"].as_array().cloned().unwrap_or_default()),
            _ => Mine::Broken,
        },
    }
}
/// The list with that one on or off; None: it isn't there any more.
fn turned(l: &[Value], id: &str, on: bool) -> Option<Vec<Value>> {
    let mut l = l.to_vec();
    l.iter_mut().find(|r| r["id"] == id)?.as_object_mut()?.insert("on".into(), json!(on));
    Some(l)
}

/// When it runs, in rise-routines.js's words.
fn when(w: &Value) -> String {
    let v = |d: &str| w["v"].as_str().filter(|s| !s.is_empty()).map(String::from).unwrap_or_else(|| d.into());
    match w["k"].as_str().unwrap_or("") {
        "unplugged" => "The charger is unplugged".into(),
        "plugged" => "The charger is plugged in".into(),
        "battery" => format!("Battery under {}%", w["v"].as_i64().unwrap_or(20)),
        "headphones" => "Headphones connect".into(),
        "controller" => "A controller connects".into(),
        "game" => "A game starts".into(),
        "app" => match w["v"].as_str().filter(|s| !s.is_empty()) {
            Some(a) => format!("{} opens", app_name(a)),
            None => "An app opens".into(),
        },
        "time" => v("A time of day"),
        "phone" => "My phone leaves".into(),
        "wifi" => w["v"].as_str().filter(|s| !s.is_empty()).map(|s| format!("On the Wi-Fi {s}")).unwrap_or_else(|| "A place, by its Wi-Fi".into()),
        "print" => "A 3D print finishes".into(),
        "signin" => "I sign in".into(),
        _ => "Something this version doesn't know".into(),
    }
}
/// "hearth-files" → "Files", "org.mozilla.firefox" → "Firefox"
fn app_name(id: &str) -> String {
    let s = id.trim_end_matches(".desktop").rsplit('.').next().unwrap_or(id).trim_start_matches("hearth-").trim_end_matches("-app").replace('-', " ");
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}
fn is_on(r: &Value) -> bool {
    r["on"].as_bool().unwrap_or(false)
}

pub fn open(_sh: &mut Shared, _st: &mut State, _page: &'static str) -> Task<Msg> {
    Task::perform(async { read_at(&path()) }, Msg::Read)
}

pub fn update(sh: &mut Shared, st: &mut State, m: Msg) -> Task<Msg> {
    match m {
        Msg::Read(l) => st.mine = l,
        Msg::Turn(id, on) => {
            // read again first: Mantel may have changed it since the page opened
            st.mine = read_at(&path());
            let Mine::List(l) = &st.mine else { return Task::none() };
            let Some(l) = turned(l, &id, on) else {
                sh.error = "That routine isn't there any more.".into();
                return Task::none();
            };
            let cmd = sh.json_cmd(&path(), json!({ "list": l }));
            st.mine = Mine::List(l);
            return Task::perform(run::spawn(cmd), Msg::Saved);
        }
        Msg::Saved(o) => {
            sh.result("That routine couldn't be changed", &o);
            return Task::perform(async { read_at(&path()) }, Msg::Read);
        }
        Msg::Open => return Task::perform(run::spawn(["hearth-mantel-ipc", "call", "routines", "open"].map(String::from).to_vec()), Msg::Opened),
        Msg::Opened(o) if !o.ok => sh.error = "Routines couldn't open: they're part of the desktop. Update Mantel in the Hearth Store, then try again on the desktop.".into(),
        Msg::Opened(_) => {}
    }
    Task::none()
}

pub fn view<'a>(a: &'a App, _page: &'static str) -> Option<Element<'a, Msg>> {
    let p = a.sh.p;
    let go = || btn(&p, "Open Routines", Kind::Primary, false, Some(Msg::Open));
    let mut c = Column::new().spacing(4.0);
    let l = match &a.routines.mine {
        Mine::NotRead => return Some(note(&p, "Reading your routines…", false)),
        Mine::Broken => {
            return Some(srow(&p, G::Clock, "Your routines can't be read", "None run, and nothing is saved over them. Hearth puts the last good copy back when Routines opens.", go()));
        }
        Mine::List(l) => l,
    };
    let on = l.iter().filter(|r| is_on(r)).count();
    let title = match (l.len(), on) {
        (0, _) => "No routines yet".to_string(),
        (_, 1) => "1 routine is on".to_string(),
        (_, n) => format!("{n} routines are on"),
    };
    c = c.push(srow(&p, G::Clock, title, "Your PC does these by itself when something happens, and puts things back after", go()));
    if !l.is_empty() {
        c = c.push(head(&p, "Your routines"));
    }
    for r in l {
        let w = when(&r["when"]);
        let name = r["name"].as_str().filter(|n| !n.is_empty()).unwrap_or(&w).to_string();
        let sub = if name == w { String::new() } else { w };
        let (id, o) = (r["id"].as_str().unwrap_or("").to_string(), is_on(r));
        c = c.push(srow(&p, G::Clock, name, sub, switch(&p, o, Some(Msg::Turn(id, !o)))));
    }
    Some(c.into())
}

pub fn subscription(_st: &State) -> Subscription<Msg> {
    Subscription::none()
}
pub fn dialog<'a>(_a: &'a App) -> Option<(Element<'a, Msg>, Option<Msg>)> {
    None
}
pub fn back(_st: &mut State) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_switch_changes_only_its_routine() {
        let l = vec![json!({"id": "r1", "on": true, "when": {"k": "unplugged"}, "then": [], "new": 1}), json!({"id": "r2", "when": {"k": "app", "v": "hearth-files"}, "then": []})];
        let t = turned(&l, "r1", false).unwrap();
        assert_eq!(t[0], json!({"id": "r1", "on": false, "when": {"k": "unplugged"}, "then": [], "new": 1}), "what isn't known here stays");
        assert_eq!(t[1], l[1]);
        assert!(turned(&l, "r9", true).is_none());
        assert_eq!(when(&l[1]["when"]), "Files opens");
        assert_eq!(app_name("org.mozilla.firefox"), "Firefox");
    }

    #[test]
    fn a_broken_file_is_never_an_empty_list() {
        let f = std::env::temp_dir().join(format!("hearth-routines-{}.json", std::process::id()));
        assert_eq!(read_at(&f), Mine::List(vec![]));
        std::fs::write(&f, "{\"list\": [").unwrap();
        assert_eq!(read_at(&f), Mine::Broken);
        std::fs::write(&f, r#"{"list": [{"id": "r1"}]}"#).unwrap();
        assert_eq!(read_at(&f), Mine::List(vec![json!({"id": "r1"})]));
        let _ = std::fs::remove_file(&f);
    }
}
