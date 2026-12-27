//! Hearth › 3D printers (red flag 24: its own section; docs/PRINTERS.md): your 3D printers, the same list Hearth Forge
//! sends to and Hearth Layout's Live block shows. Add one (found on this network, or by its address) with its serial
//! number and check code, see each one's live state and camera, pause, resume or cancel (Cancel asks first), its light,
//! rename it, remove it (asks first), pick the default, and how models are sliced for it (OrcaSlicer's own profiles).
//! Same as SetPrinters3D.qml. Everything is done by hearth_ui::printers' helper: the list is written only through
//! hearth_settings_io (red flag 9), the check code goes on its stdin to the system's password store, and every state
//! here is read live, with when (red flag 18). Opening the page writes nothing.

use crate::shared::Shared;
use crate::widgets::*;
use crate::App;
use hearth_ui::printers;
use hearth_ui::run;
use hearth_ui::ui::{t, Kind, G};
use iced::widget::{column, container, image, row, Column};
use iced::{Element, Length, Subscription, Task};
use serde_json::{json, Value};
use std::collections::HashMap;

pub const PAGES: &[&str] = &["printers3d"];
const LIVE_FOR: u64 = 300;

#[derive(Default)]
pub struct State {
    pub list: Value,
    pub live: HashMap<String, Value>,
    pub found: Option<Value>,
    pub finding: bool,
    /// the add form: address, serial, name, check code (the code only lives here until Pair sends it)
    pub adding: Option<[String; 4]>,
    pub pairing: bool,
    pub renaming: Option<(String, String)>,
    pub confirm: Option<(String, &'static str)>,
    pub said: String,
    pub busy: Option<String>,
    pub orca: Option<bool>,
    pub live_until: Option<std::time::Instant>,
    /// the name of a printer of another make, being typed
    pub other: String,
}

#[derive(Debug, Clone)]
pub enum Msg {
    List(Value),
    Live(String, Value),
    Tick,
    LookAgain,
    Find,
    Found(Value),
    Add(Option<Value>),
    Field(usize, String),
    Pair,
    Paired(Value),
    CloseAdd,
    Rename(String, String),
    RenameText(String),
    RenameSave,
    Ask(String, &'static str),
    NoAsk,
    Do(String, &'static str),
    Done(String, Value),
    Saved(Value),
    Other(String),
    AddOther,
    OtherAdded(Value),
    Set(&'static str, String),
    Orca(Value),
    GetOrca,
    Block(String),
    Blocked(String, run::Output),
}

fn call(args: &[&str]) -> impl std::future::Future<Output = Value> + Send + 'static {
    printers::call(printers::args(args), None)
}

fn read_all() -> Task<Msg> {
    Task::batch([Task::perform(call(&["list"]), Msg::List), Task::perform(call(&["orca"]), Msg::Orca)])
}

fn network(list: &Value) -> Vec<Value> {
    list.get("printers").and_then(Value::as_array).map(|a| a.iter().filter(|p| p.get("kind").and_then(Value::as_str) == Some("flashforge-5m")).cloned().collect()).unwrap_or_default()
}

fn look(list: &Value) -> Task<Msg> {
    Task::batch(network(list).into_iter().filter_map(|p| p.get("id").and_then(Value::as_str).map(str::to_string)).map(|id| {
        let id2 = id.clone();
        Task::perform(call(&["state", id.as_str(), "--camera"]), move |v| Msg::Live(id2.clone(), v))
    }))
}

pub fn open(_sh: &mut Shared, st: &mut State, _page: &'static str) -> Task<Msg> {
    st.confirm = None;
    st.said.clear();
    st.live_until = Some(std::time::Instant::now() + std::time::Duration::from_secs(LIVE_FOR));
    read_all()
}

pub fn update(_sh: &mut Shared, st: &mut State, m: Msg) -> Task<Msg> {
    match m {
        Msg::List(v) => {
            if v.get("ok").and_then(Value::as_bool) != Some(true) {
                st.said = v.get("error").and_then(Value::as_str).unwrap_or("Couldn't read your printers.").to_string();
            }
            st.list = v;
            return look(&st.list);
        }
        Msg::Live(id, v) => {
            st.live.insert(id, v);
        }
        Msg::Tick => {
            if st.live_until.is_some_and(|u| std::time::Instant::now() > u) {
                st.live_until = None;
                return Task::none();
            }
            return look(&st.list);
        }
        Msg::LookAgain => {
            st.live_until = Some(std::time::Instant::now() + std::time::Duration::from_secs(LIVE_FOR));
            return read_all();
        }
        Msg::Find => {
            st.finding = true;
            st.found = None;
            return Task::perform(call(&["find", "--wait", "3"]), Msg::Found);
        }
        Msg::Found(v) => {
            st.finding = false;
            st.found = Some(v);
        }
        Msg::Add(from) => {
            let f = from.unwrap_or(Value::Null);
            let s = |k: &str| f.get(k).and_then(Value::as_str).unwrap_or("").to_string();
            st.adding = Some([s("ip"), s("serial"), String::new(), String::new()]);
            st.said.clear();
        }
        Msg::Field(i, v) => {
            if let Some(a) = st.adding.as_mut() {
                a[i] = v;
            }
        }
        Msg::Pair => {
            let Some(a) = st.adding.clone() else { return Task::none() };
            st.pairing = true;
            st.said.clear();
            return Task::perform(printers::call(printers::args(&["pair", "--ip", a[0].as_str(), "--serial", a[1].as_str(), "--name", a[2].as_str()]), Some(a[3].clone())), Msg::Paired);
        }
        Msg::Paired(v) => {
            st.pairing = false;
            if v.get("ok").and_then(Value::as_bool) == Some(true) {
                st.adding = None;
                st.found = None;
                st.said = format!("Added {}.", v.pointer("/printer/name").and_then(Value::as_str).unwrap_or("the printer"));
                return read_all();
            }
            // the code stays in the form (not saved anywhere) so it can be fixed and tried again
            st.said = v.get("error").and_then(Value::as_str).unwrap_or("It couldn't be added.").to_string();
        }
        Msg::CloseAdd => {
            st.adding = None;
            st.said.clear();
        }
        Msg::Other(s) => st.other = s,
        Msg::AddOther => return Task::perform(call(&["add-other", st.other.as_str()]), Msg::OtherAdded),
        Msg::OtherAdded(v) => {
            if v.get("ok").and_then(Value::as_bool) == Some(true) {
                st.other.clear();
            }
            return Task::done(Msg::Saved(v));
        }
        Msg::Rename(id, name) => st.renaming = Some((id, name)),
        Msg::RenameText(s) => {
            if let Some(r) = st.renaming.as_mut() {
                r.1 = s;
            }
        }
        Msg::RenameSave => {
            if let Some((id, name)) = st.renaming.take() {
                return Task::perform(call(&["rename", id.as_str(), name.as_str()]), Msg::Saved);
            }
        }
        Msg::Ask(id, what) => st.confirm = Some((id, what)),
        Msg::NoAsk => st.confirm = None,
        Msg::Do(id, what) => {
            st.confirm = None;
            if what == "remove" {
                return Task::perform(call(&["remove", id.as_str()]), Msg::Saved);
            }
            if what == "default" {
                return Task::perform(call(&["default", id.as_str()]), Msg::Saved);
            }
            st.busy = Some(id.clone());
            let id2 = id.clone();
            return Task::perform(call(&["control", id.as_str(), what]), move |v| Msg::Done(id2.clone(), v));
        }
        Msg::Done(id, v) => {
            st.busy = None;
            if v.get("ok").and_then(Value::as_bool) == Some(true) {
                if let Some(s) = v.get("state") {
                    st.live.insert(id, s.clone());
                }
                st.said = if v.get("took").and_then(Value::as_bool) == Some(false) { "The printer got it but hasn't changed yet: it shows what it's doing now.".into() } else { String::new() };
            } else {
                st.said = v.get("error").and_then(Value::as_str).unwrap_or("That didn't work.").to_string();
            }
        }
        Msg::Saved(v) => {
            st.said = if v.get("ok").and_then(Value::as_bool) == Some(true) { String::new() } else { v.get("error").and_then(Value::as_str).unwrap_or("Couldn't save that.").to_string() };
            return read_all();
        }
        Msg::Set(k, v) => return Task::perform(call(&["set", k, v.as_str()]), Msg::Saved),
        Msg::Orca(v) => st.orca = Some(v.get("ok").and_then(Value::as_bool) == Some(true)),
        Msg::GetOrca => run::detached(&["sh", "-c", &format!("PATH=\"$HOME/.local/bin:$PATH\"; exec hearth-store-app --page {}", printers::ORCA_STORE)]),
        Msg::Block(id) => {
            let name = network(&st.list).iter().find(|p| p["id"] == id.as_str()).and_then(|p| p["name"].as_str()).unwrap_or("3D printer").to_string();
            let block = block_for(&id, &name);
            let bid = block["id"].as_str().unwrap_or("").to_string();
            // Mantel's own hearth-layout first (the Store's Mantel knows printer blocks), else the system's
            let shell = run::shell_dir().to_string_lossy().to_string();
            let cmd = vec!["sh".to_string(), "-c".into(), "l=\"$1/../bin/hearth-layout\"; [ -x \"$l\" ] || l=hearth-layout; \"$l\" keep-block \"$2\" && \"$l\" block-allow \"$3\" always".into(), "sh".into(), shell, block.to_string(), bid];
            return Task::perform(run::spawn(cmd), move |o| Msg::Blocked(name.clone(), o));
        }
        Msg::Blocked(name, o) => {
            st.said = if o.ok { format!("A Live block for the {name} is in your blocks: add it with Edit layout or Describe it.") } else { format!("The block couldn't be made: {}", o.why()) };
        }
    }
    Task::none()
}

/// Hearth Layout's Live block for one printer: its camera and how far the print is (made.rs, reach "printer").
pub fn block_for(id: &str, name: &str) -> Value {
    let bid: String = format!("printer-{}", id).chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').take(40).collect::<String>().to_lowercase();
    json!({"format": 1, "id": bid, "name": format!("{} camera", name.chars().take(40).collect::<String>()), "asked": "My 3D printer's camera and how far the print is",
           "by": "Settings › 3D printers", "reach": {"kind": "printer", "value": id, "what": "your 3D printer"},
           "shows": {"title": "{file} · {progress}%", "lines": ["{stateText} · layer {layer} of {layers}", "{leftText} left"], "progress": "progress",
                     "picture": "camera", "chip": format!("Live · {}", name.chars().take(40).collect::<String>())}, "every": 10})
}

fn ago(v: &Value) -> String {
    let at = v.get("checkedAt").and_then(Value::as_i64).unwrap_or(0);
    if at == 0 {
        return String::new();
    }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0);
    let s = (now - at) / 1000;
    if s < 60 { "checked just now".into() } else { format!("checked {} min ago", s / 60) }
}

fn printer_card<'a>(a: &'a App, pr: &Value, default: &str) -> Element<'a, Msg> {
    let p = a.sh.p;
    let st = &a.printers3d;
    let id = pr["id"].as_str().unwrap_or("").to_string();
    let name = pr["name"].as_str().unwrap_or("Printer").to_string();
    let net = pr["kind"] == "flashforge-5m";
    let mut c = Column::new().spacing(6.0);
    // name, rename
    let title: Element<'a, Msg> = match &st.renaming {
        Some((rid, text)) if *rid == id => row![field(&p, "Its name", text, Msg::RenameText).on_submit(Msg::RenameSave).width(Length::Fixed(sz(260.0))), button(&p, "Save", Kind::Primary, Some(Msg::RenameSave)), button(&p, "Cancel", Kind::Normal, Some(Msg::Rename(String::new(), String::new())))].spacing(6.0).align_y(iced::Center).into(),
        _ => {
            let what = if net { format!("{} · {} · serial {}", pr["model"].as_str().unwrap_or("Adventurer 5M"), pr["ip"].as_str().unwrap_or(""), pr["serial"].as_str().unwrap_or("")) } else { "Hearth Forge saves an STL for it; Hearth CAD prints it".into() };
            srow(&p, G::Grid, name.clone(), what, row![button(&p, "Rename", Kind::Normal, Some(Msg::Rename(id.clone(), name.clone())))].spacing(6.0).into())
        }
    };
    c = c.push(title);
    // live
    if net {
        let live = st.live.get(&id);
        let (line, bad) = match live {
            None => ("Looking at it…".to_string(), false),
            Some(v) => (printers::line(v), v.get("ok").and_then(Value::as_bool) != Some(true)),
        };
        let when = live.map(ago).unwrap_or_default();
        let retry: Element<'a, Msg> = if bad { button(&p, "Try again", Kind::Normal, Some(Msg::LookAgain)) } else { t(when, sz(12.0), p.muted).into() };
        c = c.push(srow(&p, G::Info, if bad { "Can't reach it right now".to_string() } else { "Right now".to_string() }, line, retry));
        if let Some(v) = live.filter(|v| v["ok"] == true) {
            let file = v["file"].as_str().unwrap_or("");
            if !file.is_empty() {
                c = c.push(fact(&p, "File", file.to_string()));
            }
            c = c.push(fact(&p, "Nozzle", format!("{} · aiming for {}", printers::temp(v["nozzle"].as_f64()), printers::temp(v["nozzleTarget"].as_f64()))));
            c = c.push(fact(&p, "Bed", format!("{} · aiming for {}", printers::temp(v["bed"].as_f64()), printers::temp(v["bedTarget"].as_f64()))));
            match v["cameraFile"].as_str().filter(|f| !f.is_empty()) {
                Some(f) => c = c.push(container(image(image::Handle::from_path(f)).width(Length::Fixed(sz(360.0)))).padding(4.0)),
                None => c = c.push(fact(&p, "Camera", if v["camera"].as_str().unwrap_or("").is_empty() { "None fitted (the 5M comes without one)".to_string() } else { "It didn't send a picture this time".to_string() })),
            }
            let busy = st.busy.as_deref() == Some(id.as_str());
            let job = printers::busy(v);
            let paused = v["state"] == "paused";
            let light = v["light"] == true;
            let mut btns = iced::widget::Row::new().spacing(6.0);
            btns = btns.push(button(&p, if paused { "Resume" } else { "Pause" }, Kind::Normal, (job && !busy).then(|| Msg::Do(id.clone(), if paused { "resume" } else { "pause" }))));
            let cancel: Element<'a, Msg> = match &st.confirm {
                Some((cid, "cancel")) if *cid == id => row![t("Cancel this print? It can't be picked up again.", sz(13.0), p.text), button(&p, "Keep printing", Kind::Normal, Some(Msg::NoAsk)), button(&p, "Cancel the print", Kind::Danger, Some(Msg::Do(id.clone(), "cancel")))].spacing(6.0).align_y(iced::Center).into(),
                _ => button(&p, "Cancel print…", Kind::Danger, (job && !busy).then(|| Msg::Ask(id.clone(), "cancel"))),
            };
            btns = btns.push(cancel);
            btns = btns.push(button(&p, if light { "Light off" } else { "Light on" }, Kind::Normal, (!busy).then(|| Msg::Do(id.clone(), if light { "light-off" } else { "light-on" }))));
            let sub = if job { "Pause, resume or cancel what it's printing" } else { "Pause and Cancel work while it prints" };
            c = c.push(srow(&p, G::Stop, "The print", sub, btns.into()));
        }
        c = c.push(srow(&p, G::Grid, "On your desktop", "A Live block with its camera and how far the print is", button(&p, "Make a Live block", Kind::Normal, Some(Msg::Block(id.clone())))));
    } else {
        c = c.push(srow(&p, G::Info, "Right now", "Hearth can't see this printer's state: it prints from Hearth CAD's STL", Column::<Msg>::new().into()));
    }
    // default, remove
    let is_default = default == id;
    let remove: Element<'a, Msg> = match &st.confirm {
        Some((cid, "remove")) if *cid == id => row![button(&p, "Keep it", Kind::Normal, Some(Msg::NoAsk)), button(&p, "Remove it", Kind::Danger, Some(Msg::Do(id.clone(), "remove")))].spacing(6.0).into(),
        _ => button(&p, "Remove…", Kind::Danger, Some(Msg::Ask(id.clone(), "remove"))),
    };
    // the default and Remove each on their own row, so neither is squeezed at 150 % (red flag 16)
    let make: Element<'a, Msg> = if is_default { Column::<Msg>::new().into() } else { button(&p, "Make it the default", Kind::Normal, Some(Msg::Do(id.clone(), "default"))) };
    c = c.push(srow(&p, G::Check, if is_default { "Your default printer" } else { "Default printer" }, if is_default { "Hearth Forge offers it first" } else { "Hearth Forge offers the default first" }, make));
    c = c.push(srow(&p, G::Close, "Remove this printer", if net { "Its check code is cleared from this PC too" } else { "Hearth Forge stops offering it" }, remove));
    card(&p, c)
}

pub fn view<'a>(a: &'a App, page: &'static str) -> Option<Element<'a, Msg>> {
    if page != "printers3d" {
        return None;
    }
    let p = a.sh.p;
    let st = &a.printers3d;
    let mut c = Column::new().spacing(8.0);
    if st.list.is_null() {
        return Some(c.push(note(&p, "Looking at your printers…", false)).into());
    }
    let default = st.list["default"].as_str().unwrap_or("").to_string();
    c = c.push(head(&p, "Your printers"));
    if st.list["printers"].as_array().is_none_or(|l| l.is_empty()) {
        c = c.push(srow(&p, G::Info, "No printers yet", "Add yours below: Find looks for a Flashforge 5M on your network, and any other make is added by typing its name", Column::<Msg>::new().into()));
    }
    for pr in st.list["printers"].as_array().cloned().unwrap_or_default().iter() {
        c = c.push(printer_card(a, pr, &default));
    }
    if st.live_until.is_none() && !network(&st.list).is_empty() {
        c = c.push(srow(&p, G::Update, "Not watching now", "It watched for 5 minutes. Look again to see what they're doing now", button(&p, "Look again", Kind::Normal, Some(Msg::LookAgain))));
    }
    // add
    c = c.push(head(&p, "Add a printer"));
    c = c.push(note(&p, "On the printer's screen: Settings › Network › turn on LAN-only mode. Its address, serial number and check code are on that same page.", false));
    c = c.push(srow(&p, G::Search, "Find printers on this network", if st.finding { "Looking for 3 seconds…" } else { "Flashforge Adventurer 5M and 5M Pro" },
        row![button(&p, "Find", Kind::Primary, (!st.finding).then_some(Msg::Find)), button(&p, "Add by address", Kind::Normal, Some(Msg::Add(None)))].spacing(6.0).into()));
    c = c.push(srow(&p, G::Grid, "Another make", "Hearth Forge saves an STL for it, to print from Hearth CAD or your own slicer",
        row![field(&p, "Its name", &st.other, Msg::Other).on_submit(Msg::AddOther).width(Length::Fixed(sz(200.0))), button(&p, "Add", Kind::Normal, (!st.other.trim().is_empty()).then_some(Msg::AddOther))].spacing(6.0).align_y(iced::Center).into()));
    if let Some(f) = &st.found {
        let list = f["found"].as_array().cloned().unwrap_or_default();
        if f["ok"] != true {
            c = c.push(srow(&p, G::Info, "Couldn't look", f["error"].as_str().unwrap_or("").to_string(), button(&p, "Try again", Kind::Normal, Some(Msg::Find))));
        } else if list.is_empty() {
            c = c.push(srow(&p, G::Info, "None answered", "Is it on, on the same Wi-Fi, and in LAN-only mode? You can also add it by its address.", button(&p, "Try again", Kind::Normal, Some(Msg::Find))));
        }
        for x in list {
            let sub = format!("{} · {} · serial {}", x["model"].as_str().unwrap_or(""), x["ip"].as_str().unwrap_or(""), x["serial"].as_str().unwrap_or("—"));
            let ctl: Element<'a, Msg> = if x["added"] == true {
                t("Already yours", sz(13.0), p.muted).into()
            } else if x["canPair"] == true {
                button(&p, "Add", Kind::Primary, Some(Msg::Add(Some(x.clone()))))
            } else {
                t("Hearth can't pair this model yet", sz(13.0), p.muted).into()
            };
            c = c.push(srow(&p, G::Grid, x["name"].as_str().unwrap_or("Printer").to_string(), sub, ctl));
        }
    }
    if let Some(f) = &st.adding {
        let form = column![
            srow(&p, G::Globe, "Address", "Settings › Network on the printer: four numbers like 192.168.1.50", field(&p, "192.168.1.50", &f[0], |s| Msg::Field(0, s)).width(Length::Fixed(sz(240.0))).into()),
            srow(&p, G::Info, "Serial number", "Settings › Network on the printer", field(&p, "SN…", &f[1], |s| Msg::Field(1, s)).width(Length::Fixed(sz(240.0))).into()),
            srow(&p, G::Grid, "Name", "What Hearth calls it (it can be changed)", field(&p, "Flashforge Adventurer 5M", &f[2], |s| Msg::Field(2, s)).width(Length::Fixed(sz(240.0))).into()),
            srow(&p, G::Shield, "Check code", "Settings › Network on the printer. Kept in this PC's password store, never in a file", field(&p, "", &f[3], |s| Msg::Field(3, s)).secure(true).on_submit(Msg::Pair).width(Length::Fixed(sz(240.0))).into()),
            row![button(&p, if st.pairing { "Checking with the printer…" } else { "Pair" }, Kind::Primary, (!st.pairing && !f[0].trim().is_empty() && !f[1].trim().is_empty() && !f[3].trim().is_empty()).then_some(Msg::Pair)), button(&p, "Cancel", Kind::Normal, Some(Msg::CloseAdd))].spacing(6.0),
        ]
        .spacing(6.0);
        c = c.push(card(&p, form));
    }
    // slicing
    c = c.push(head(&p, "Slicing for your printers"));
    c = c.push(match st.orca {
        None => srow(&p, G::Info, "OrcaSlicer", "Looking for it…", Column::<Msg>::new().into()),
        Some(true) => srow(&p, G::Check, "OrcaSlicer", "On this PC: Hearth Forge slices with it and the printer's own profiles", Column::<Msg>::new().into()),
        Some(false) => srow(&p, G::Store, "OrcaSlicer isn't on this PC", "It's free in the Hearth Store. Hearth Forge needs it to print on a network printer", button(&p, "Get it", Kind::Primary, Some(Msg::GetOrca))),
    });
    let fil = st.list["filament"].as_str().unwrap_or("Flashforge PLA Basic").to_string();
    let q = st.list["quality"].as_str().unwrap_or("0.20mm Standard").to_string();
    let fils: Vec<String> = st.list["filaments"].as_array().cloned().unwrap_or_default().iter().filter_map(|x| x.as_str().map(str::to_string)).collect();
    let fi = fils.iter().position(|x| *x == fil).unwrap_or(0);
    let prev = (fi > 0).then(|| Msg::Set("filament", fils[fi - 1].clone()));
    let next = fils.get(fi + 1).map(|x| Msg::Set("filament", x.clone()));
    c = c.push(srow(&p, G::List, "Filament", "OrcaSlicer's own profile for it", stepper(&p, fil.replace("Flashforge ", ""), prev, next)));
    let qs: Vec<(String, bool, Option<Msg>)> = st.list["qualities"].as_array().cloned().unwrap_or_default().iter().filter_map(|x| x.as_str().map(str::to_string)).map(|x| (x.replace("mm", " mm"), x == q, Some(Msg::Set("quality", x)))).collect();
    c = c.push(srow(&p, G::Grid, "Layers", "Finer looks smoother and takes longer", seg(&p, qs)));
    let level = st.list["levelFirst"] == true;
    c = c.push(srow(&p, G::Check, "Level the bed before each print", "Adds a few minutes at the start", switch(&p, level, Some(Msg::Set("levelFirst", (!level).to_string())))));
    if !st.said.is_empty() {
        c = c.push(row![t(st.said.clone(), sz(13.0), p.danger)]);
    }
    Some(c.into())
}

pub fn subscription(st: &State) -> Subscription<Msg> {
    // live while you look (5 minutes from opening, or Look again), only when you have a network printer
    if st.live_until.is_some() && !network(&st.list).is_empty() {
        return iced::time::every(std::time::Duration::from_secs(10)).map(|_| Msg::Tick);
    }
    Subscription::none()
}

pub fn dialog<'a>(_a: &'a App) -> Option<(Element<'a, Msg>, Option<Msg>)> {
    None
}

pub fn back(st: &mut State) -> bool {
    if st.adding.is_some() || st.confirm.is_some() || st.renaming.is_some() {
        st.adding = None;
        st.confirm = None;
        st.renaming = None;
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_live_block_is_one_hearth_layout_accepts() {
        let b = block_for("ff5m-snmomc9900123", "Adventurer 5M");
        assert_eq!(b["id"], "printer-ff5m-snmomc9900123");
        assert_eq!(b["reach"]["kind"], "printer");
        assert_eq!(b["shows"]["picture"], "camera");
        assert_eq!(b["shows"]["chip"], "Live · Adventurer 5M");
    }
    #[test]
    fn only_network_printers_are_watched() {
        let l = json!({"printers": [{"id": "chiron", "kind": "chiron"}, {"id": "ff5m-a", "kind": "flashforge-5m"}]});
        assert_eq!(network(&l).len(), 1);
    }
}
