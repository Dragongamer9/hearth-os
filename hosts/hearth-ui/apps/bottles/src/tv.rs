//! Hearth Bottles' controller view (the approved board docs/mockups/controller-views/07-bottles.png, checklist
//! docs/mockups/checklists/controller-views.md): Bottles, Running, Get a program and Settings, drawn with the shared
//! kit (hearth_oss_kit_a::tv). It switches on by itself when a controller is used and back with the mouse, touch or
//! keys.

use crate::{pretty_runner, runner_dirs, App, Msg, WINDOWS};
use hearth_oss_kit_a::pad::Button as P;
use hearth_oss_kit_a::tv::{self, Did, Fit, Frame};
use hearth_oss_kit_a::{rgb, E};
use iced::widget::{column, Column};
use iced::Task;
use serde_json::Value;

const NAMES: [&str; 4] = ["Bottles", "Running", "Get a program", "Settings"];
const GRAPHICS: [&str; 3] = ["DXVK", "VKD3D", "OpenGL"];
/// The switches on Settings: name, what they change.
const SWITCHES: [(&str, &str); 8] = [
    ("Sharper fonts", "hearth_sharp_fonts"),
    ("Fit to my screen scale", "hearth_fit_scale"),
    ("Snapshot before each install", "versioning_automatic"),
    ("Can see my home folder", "home"),
    ("Internet", "net"),
    ("Controller and USB", "hearth_devices"),
    ("Apps menu", "show:menu"),
    ("Files' Open with", "show:files"),
];

fn runners() -> Vec<String> {
    let mut rs: Vec<String> = runner_dirs().iter().filter_map(|d| std::fs::read_dir(d).ok()).flat_map(|r| r.flatten().map(|e| e.file_name().to_string_lossy().to_string())).collect();
    rs.sort();
    rs.dedup();
    rs
}

fn progs_n(a: &App) -> usize {
    a.bottle().map(|b| b.progs.len()).unwrap_or(0)
}

fn rows(a: &App) -> usize {
    match a.tv_page {
        0 => a.bottles.len() + progs_n(a),
        1 => a.procs.len(),
        2 => a.installers.len(),
        _ => 3 + SWITCHES.len(),
    }
}

pub fn press(a: &mut App, b: P) -> Task<Msg> {
    let mut first = Task::none();
    if a.look.pressed() {
        first = tv::after(6, Msg::ToastOff);
    }
    if !a.look.on {
        return first;
    }
    // a pop-up open (asked from the controller view): B or A closes it
    if a.pop.is_some() && matches!(b, P::B) {
        return Task::batch([first, crate::update(a, Msg::Close)]);
    }
    let n = rows(a);
    let r = match tv::press(&mut a.look, b, a.tv_page, NAMES.len(), n) {
        Did::Page(i) => {
            a.tv_page = i;
            Task::none()
        }
        Did::Close => crate::update(a, Msg::WClose),
        Did::Moved => {
            // a bottle the controller is on is picked (its programs show)
            let pick = if a.tv_page == 0 { a.bottles.get(a.look.focus).map(|b| b.name.clone()) } else { None };
            let t = match pick {
                Some(name) if name != a.pick => crate::update(a, Msg::Pick(name)),
                _ => Task::none(),
            };
            Task::batch([t, hearth_ui::follow::follow()])
        }
        Did::Press(b) => act(a, b),
    };
    Task::batch([first, r])
}

fn act(a: &mut App, b: P) -> Task<Msg> {
    let f = a.look.focus;
    let nb = a.bottles.len();
    match (a.tv_page, b) {
        (0, P::A) if f < nb => {
            // straight to its programs
            let name = a.bottles[f].name.clone();
            let t = crate::update(a, Msg::Pick(name));
            if progs_n(a) > 0 {
                a.look.focus = nb;
            }
            Task::batch([t, hearth_ui::follow::follow()])
        }
        (0, P::A) => match a.bottle().and_then(|bt| bt.progs.get(f - nb)).map(|pg| pg.name.clone()) {
            Some(n) => crate::update(a, Msg::Run(n)),
            None => Task::none(),
        },
        (0, P::Y) => crate::update(a, Msg::Snapshot),
        (0, P::X) => {
            a.tv_page = 3;
            a.look.focus = 0;
            Task::none()
        }
        (0, P::Menu) => crate::update(a, Msg::RunProgram),
        (1, P::X) | (1, P::A) => match a.procs.get(f).map(|p| p.pid) {
            Some(pid) => crate::update(a, Msg::Stop(pid)),
            None => Task::none(),
        },
        (1, P::Y) => crate::update(a, Msg::StopAll),
        (2, P::A) if f < a.installers.len() => crate::update(a, Msg::GetProgram(f)),
        (3, P::A | P::Left | P::Right) => setting(a, f, b != P::Left),
        (_, P::B) => {
            a.tv_page = 0;
            a.look.focus = 0;
            Task::none()
        }
        _ => Task::none(),
    }
}

fn setting(a: &mut App, f: usize, next: bool) -> Task<Msg> {
    let Some(bt) = a.bottle().cloned() else { return Task::none() };
    match f {
        0 => {
            let rs = runners();
            let cur = bt.get(&["Runner"]).unwrap_or_default();
            let i = rs.iter().position(|r| *r == cur).unwrap_or(0);
            match rs.get(tv::turn(i, rs.len(), next)).cloned() {
                Some(r) => crate::update(a, Msg::Runner(r)),
                None => Task::none(),
            }
        }
        1 => {
            let cur = bt.get(&["Windows"]).unwrap_or_default();
            let i = WINDOWS.iter().position(|w| w.0 == cur).unwrap_or(1);
            crate::update(a, Msg::Windows(WINDOWS[tv::turn(i, WINDOWS.len(), next)].0))
        }
        2 => {
            let gi = graphics(&bt);
            crate::update(a, Msg::Graphics(tv::turn(gi, 3, next) as u8))
        }
        k => match SWITCHES[(k - 3).min(SWITCHES.len() - 1)].1 {
            "home" => crate::update(a, Msg::Home),
            "net" => crate::update(a, Msg::Net),
            "show:menu" => crate::update(a, Msg::Shows("menu")),
            "show:files" => crate::update(a, Msg::Shows("files")),
            key => crate::update(a, Msg::Param(key)),
        },
    }
}

fn graphics(b: &crate::Bottle) -> usize {
    if !b.flag(&["Parameters", "dxvk"]) {
        2
    } else if b.flag(&["Parameters", "vkd3d"]) {
        1
    } else {
        0
    }
}

fn switch_on(a: &App, b: &crate::Bottle, key: &str) -> bool {
    match key {
        "home" => !b.flag(&["Parameters", "sandbox"]) && b.get(&["Parameters", "sandbox"]).is_some(),
        "net" => b.get(&["Sandbox", "share_net"]).map(|v| v == "true").unwrap_or(true),
        "hearth_devices" => b.get(&["Parameters", "hearth_devices"]).map(|v| v == "true").unwrap_or(true),
        k if k.starts_with("show:") => a.note(&format!("/shows/{}/{}", b.name, &k[5..])).and_then(Value::as_bool).unwrap_or(true),
        k => b.flag(&["Parameters", k]),
    }
}

type Parts<'a> = (E<'a, Msg>, Option<E<'a, Msg>>, Vec<(&'static str, &'static str)>);

fn bottles_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let f = a.look.focus;
    let mut c = Column::new().push(tv::label(&p, fit, "Your bottles"));
    for (i, b) in a.bottles.iter().enumerate() {
        let on = b.name == a.pick;
        c = c.push(tv::line2(&p, fit, f == i, b.name.clone(), format!("{} · {} · {}", b.kind(), b.runner(), hearth_oss_kit_a::size_words(b.size)), tv::value(&p, fit, if on { "picked" } else { "" })));
    }
    if a.bottles.is_empty() {
        c = c.push(tv::words(&p, fit, "No bottles yet: make one on the keyboard-and-mouse view, or Get a program."));
    }
    // right (board 07): what's in the picked bottle, its programs (A starts one), then Start it, Snapshot, Settings
    let mut r = Column::new().spacing(8.0);
    match a.bottle() {
        Some(bt) => {
            r = r.push(tv::label(&p, fit, &format!("In {}", bt.name)));
            for (j, pg) in bt.progs.iter().enumerate() {
                r = r.push(tv::line(&p, fit, f == a.bottles.len() + j, pg.name.clone(), tv::value(&p, fit, pg.exe.clone())));
            }
            if bt.progs.is_empty() {
                r = r.push(tv::words(&p, fit, "No programs in it yet: ☰ runs a program's .exe in it."));
            }
            r = r.push(tv::words(&p, fit, format!("{} programs · {}", bt.progs.len(), bt.runner())));
        }
        None => r = r.push(tv::label(&p, fit, "A bottle")),
    }
    r = r.push(tv::buttons(&p, fit, &[("A", "Start it"), ("Y", "Snapshot"), ("X", "Settings")], Some(0)));
    let right = tv::tiles(vec![tv::tile(&p, fit, false, r)]);
    (tv::list(c), Some(right), vec![("A", "Start"), ("Y", "Snapshot"), ("X", "Settings")])
}

fn running_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let mut c = Column::new().push(tv::label(&p, fit, "Running now"));
    for (i, pr) in a.procs.iter().enumerate() {
        c = c.push(tv::line(&p, fit, a.look.focus == i, pr.words.clone(), tv::value(&p, fit, format!("{:.0}% · {}", pr.cpu, hearth_oss_kit_a::size_words(pr.mem)))));
    }
    if a.procs.is_empty() {
        c = c.push(tv::words(&p, fit, "Nothing running in a bottle."));
    }
    (tv::list(c), None, vec![("X", "Stop it"), ("Y", "Stop all")])
}

fn get_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let mut c = Column::new().push(tv::label(&p, fit, "Installers checked by the community"));
    for (i, x) in a.installers.iter().enumerate() {
        c = c.push(tv::line2(&p, fit, a.look.focus == i, x["name"].as_str().unwrap_or("").to_string(), x["description"].as_str().unwrap_or("").to_string(), tv::value(&p, fit, x["category"].as_str().unwrap_or(""))));
    }
    if a.installers.is_empty() {
        c = c.push(tv::words(&p, fit, "Looking for installers…"));
    }
    let right = match &a.installing {
        Some((name, _)) => Some(tv::tiles(vec![tv::tile(&p, fit, true, column![tv::label(&p, fit, "Getting"), tv::big(&p, fit, name.clone()), tv::words(&p, fit, if a.install_done { "Done: it's in the bottle's programs" } else { "Step by step, in the picked bottle" })].spacing(8.0))])),
        None => None,
    };
    (tv::list(c), right, vec![("A", "Get it")])
}

fn settings_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let f = a.look.focus;
    let Some(b) = a.bottle() else {
        return (tv::list(Column::new().push(tv::words(&p, fit, "Pick a bottle first (Bottles)."))), None, vec![]);
    };
    let win = WINDOWS.iter().find(|w| Some(w.0.to_string()) == b.get(&["Windows"])).map(|w| w.1).unwrap_or("Windows 10");
    let mut c = Column::new()
        .push(tv::label(&p, fit, &format!("{}'s settings", b.name)))
        .push(tv::line(&p, fit, f == 0, "Runner", tv::choice(&p, fit, pretty_runner(&b.get(&["Runner"]).unwrap_or_default()))))
        .push(tv::line(&p, fit, f == 1, "Acts like", tv::choice(&p, fit, win)))
        .push(tv::line(&p, fit, f == 2, "Graphics", tv::choice(&p, fit, GRAPHICS[graphics(b)])));
    for (i, (name, key)) in SWITCHES.iter().enumerate() {
        c = c.push(tv::line(&p, fit, f == 3 + i, *name, tv::on_off(&p, switch_on(a, b, key))));
    }
    (tv::list(c), None, vec![("A", "Change"), ("◀ ▶", "Change")])
}

pub fn view(a: &App) -> E<'_, Msg> {
    let p = a.p;
    tv::view(p, move |fit| {
        let (left, right, hints) = match a.tv_page {
            1 => running_page(a, fit),
            2 => get_page(a, fit),
            3 => settings_page(a, fit),
            _ => bottles_page(a, fit),
        };
        Frame { mark: ("BO", rgb("#d89a5e"), rgb("#8a5a2e")), name: "Hearth Bottles", sub: "Windows apps, each in its own bottle".into(), pages: tv::names(&NAMES), page: a.tv_page, left, right, hints, toast: a.look.toast, said: a.said.clone() }
    })
}
