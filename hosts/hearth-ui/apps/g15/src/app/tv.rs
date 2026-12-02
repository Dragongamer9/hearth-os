//! G15 Keyboard's controller view (the approved board docs/mockups/controller-views/16-g15.png, checklist
//! docs/mockups/checklists/controller-views.md): G-keys, Screen, Lights and Macros, drawn with the shared kit
//! (hearth_oss_kit_a::tv). What each G-key does (◀ ▶ its kind, A changes it, with the app's own pickers), the next
//! key set (Y), recording a macro (X), the keyboard screen's pages and its lights. It switches on by itself when a
//! controller is used and back with the mouse, touch or keys.

use crate::view::KINDS;
use crate::{App, Dlg, Msg};
use hearth_g15::{actions, config};
use hearth_oss_kit_a::pad::Button as P;
use hearth_oss_kit_a::tv::{self, Did, Fit, Frame};
use hearth_oss_kit_a::{rgb, E};
use iced::widget::{column, Column};
use iced::Task;

const NAMES: [&str; 4] = ["G-keys", "Screen", "Lights", "Macros"];
const LEVELS: [&str; 3] = ["Off", "Low", "High"];
const LIGHTS: [(&str, &str); 2] = [("kbdLight", "Key light"), ("lcdLight", "Screen light")];
const FLAGS: [(&str, &str, bool); 3] = [("lightsOffWhenLocked", "Off when the PC sleeps or locks", false), ("nightDim", "Dim the keys with Night light", false), ("mLights", "Light up the key set's M-key", true)];

/// What a dialog offers (the app's own pickers), drawn on the controller view.
fn dlg_items(a: &App) -> Vec<String> {
    match &a.dlg {
        Some(Dlg::Hearth) => actions::HEARTH_ACTIONS.iter().map(|(_, l)| l.to_string()).collect(),
        Some(Dlg::Apps(v)) => v.iter().map(|x| x.1.clone()).collect(),
        Some(Dlg::Pick(_, v)) => v.iter().map(|x| x.1.clone()).collect(),
        _ => Vec::new(),
    }
}

fn rows(a: &App) -> usize {
    match a.tv_page {
        0 | 3 => 6,
        1 => a.all_pages().len(),
        _ => LIGHTS.len() + FLAGS.len(),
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
    // a picker open: Up / Down, A picks, B closes
    if a.dlg.is_some() {
        let n = dlg_items(a).len();
        let r = match b {
            P::Up => {
                a.dlg_focus = a.dlg_focus.saturating_sub(1);
                hearth_ui::follow::follow()
            }
            P::Down => {
                a.dlg_focus = (a.dlg_focus + 1).min(n.saturating_sub(1));
                hearth_ui::follow::follow()
            }
            P::A => {
                let m = match a.dlg.clone() {
                    Some(Dlg::Hearth) => actions::HEARTH_ACTIONS.get(a.dlg_focus).map(|(k, _)| Msg::HearthAction(*k)),
                    Some(Dlg::Apps(v)) => v.get(a.dlg_focus).map(|(i, n)| Msg::AppPicked(i.clone(), n.clone())),
                    Some(Dlg::Pick(w, v)) => v.get(a.dlg_focus).map(|(k, _)| Msg::Picked(w, k.clone())),
                    _ => Some(Msg::CloseDlg),
                };
                m.map(|m| crate::update(a, m)).unwrap_or(Task::none())
            }
            P::B => crate::update(a, Msg::CloseDlg),
            _ => Task::none(),
        };
        return Task::batch([first, r]);
    }
    let n = rows(a);
    let r = match tv::press(&mut a.look, b, a.tv_page, NAMES.len(), n) {
        Did::Page(i) => {
            a.tv_page = i;
            Task::none()
        }
        Did::Close => crate::update(a, Msg::Close),
        Did::Moved => {
            let t = if a.tv_page == 0 || a.tv_page == 3 { crate::update(a, Msg::PickG(a.look.focus as u8 + 1)) } else { Task::none() };
            Task::batch([t, hearth_ui::follow::follow()])
        }
        Did::Press(b) => act(a, b),
    };
    Task::batch([first, r])
}

fn act(a: &mut App, b: P) -> Task<Msg> {
    let f = a.look.focus;
    let next = b != P::Left;
    match (a.tv_page, b) {
        (0, P::A) => crate::update(a, Msg::Change),
        (0, P::Left | P::Right) => {
            let cur = a.kind();
            let i = KINDS.iter().position(|k| k.0 == cur).unwrap_or(KINDS.len() - 1);
            crate::update(a, Msg::Kind(KINDS[tv::turn(i, KINDS.len(), next)].0))
        }
        (0 | 3, P::X) | (3, P::A) => crate::update(a, if a.recording { Msg::StopRecord } else { Msg::Record }),
        (_, P::Y) => {
            let to = a.set % 3 + 1;
            let t = crate::update(a, Msg::ViewSet(to));
            Task::batch([t, crate::update(a, Msg::UseSet(to))])
        }
        (1, P::A) => match a.all_pages().get(f).cloned() {
            Some(id) => crate::update(a, Msg::TogglePage(id)),
            None => Task::none(),
        },
        (1, P::Left | P::Right) => match a.all_pages().get(f).cloned() {
            Some(id) => crate::update(a, Msg::MovePage(id, if next { 1 } else { -1 })),
            None => Task::none(),
        },
        (2, P::A | P::Left | P::Right) => {
            if f < LIGHTS.len() {
                let k = LIGHTS[f].0;
                let cur = config::light(&a.cfg, k).unwrap_or(2) as usize;
                crate::update(a, Msg::Level(k, tv::turn(cur, 3, next) as u32))
            } else {
                let (k, _, d) = FLAGS[f - LIGHTS.len()];
                let on = config::flag(&a.cfg, k, d);
                crate::update(a, Msg::Flag(k, !on))
            }
        }
        (_, P::B) => {
            if a.recording {
                crate::update(a, Msg::StopRecord)
            } else if a.capturing {
                // stops waiting for keys; what the key did stays
                a.capturing = false;
                a.note.clear();
                Task::none()
            } else {
                a.tv_page = 0;
                a.look.focus = 0;
                Task::none()
            }
        }
        _ => Task::none(),
    }
}

type Parts<'a> = (E<'a, Msg>, Option<E<'a, Msg>>, Vec<(&'static str, &'static str)>);

fn picker<'a>(a: &'a App, fit: Fit) -> Option<E<'a, Msg>> {
    let p = a.p;
    let items = dlg_items(a);
    if a.dlg.is_none() || items.is_empty() {
        return None;
    }
    let mut c = Column::new().push(tv::label(&p, fit, "Pick one · A picks, B closes"));
    for (i, it) in items.iter().enumerate() {
        c = c.push(tv::line(&p, fit, a.dlg_focus == i, it.clone(), tv::value(&p, fit, "")));
    }
    Some(tv::list(c))
}

fn gkeys_page(a: &App, fit: Fit, macros: bool) -> Parts<'_> {
    let p = a.p;
    let mut c = Column::new().push(tv::label(&p, fit, &format!("G-keys · set M{} · {}", a.set, a.set_name(a.set))));
    for g in 1..=6u8 {
        let says = a.says(a.set, g);
        let kind = a.action(a.set, g).and_then(|v| v.get("kind").and_then(|k| k.as_str()).map(str::to_string)).unwrap_or_else(|| "none".into());
        let kname = KINDS.iter().find(|k| k.0 == kind).map(|k| k.1).unwrap_or("Nothing");
        let right = if !macros && a.look.focus == (g - 1) as usize { tv::choice(&p, fit, kname) } else { tv::value(&p, fit, kname) };
        c = c.push(tv::line2(&p, fit, a.look.focus == (g - 1) as usize, format!("G{g}"), says, right));
    }
    let note = if a.recording {
        "Recording: press keys on the keyboard, X stops".to_string()
    } else if a.capturing {
        "Press the key or keys on your keyboard (B stops)".to_string()
    } else if !a.note.is_empty() {
        a.note.clone()
    } else if macros {
        "X records a macro on the G-key you're on".to_string()
    } else {
        "◀ ▶ what it does · A changes it · X records a macro".to_string()
    };
    let next_set = format!("Set M{}", a.set % 3 + 1);
    let screen = a.now.clone().unwrap_or_else(|| a.shot("clock"));
    let right = picker(a, fit).unwrap_or_else(|| {
        tv::tiles(vec![
            tv::tile(&p, fit, true, column![tv::label(&p, fit, "The screen"), crate::view::lcd_pub(screen, if fit.compact { 320.0 } else { 480.0 }, if fit.compact { 86.0 } else { 130.0 }), tv::words(&p, fit, format!("Shows: {}", a.pages_on().iter().map(|id| crate::view::page_title(a, id)).collect::<Vec<_>>().join(", ")))].spacing(10.0)),
            tv::tile(&p, fit, false, column![tv::words(&p, fit, note), tv::buttons(&p, fit, &[("X", if a.recording { "Stop" } else { "Record a macro" }), ("Y", next_set.as_str())], None)].spacing(10.0)),
        ])
    });
    let y: &'static str = match a.set % 3 { 1 => "Set M2", 2 => "Set M3", _ => "Set M1" };
    (tv::list(c), Some(right), vec![("A", "Change"), ("X", "Record a macro"), ("Y", y)])
}

fn screen_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let on = a.pages_on();
    let mut c = Column::new().push(tv::label(&p, fit, "What the keyboard's screen shows"));
    for (i, id) in a.all_pages().iter().enumerate() {
        c = c.push(tv::line(&p, fit, a.look.focus == i, crate::view::page_title(a, id), tv::on_off::<Msg>(&p, on.contains(id))));
    }
    (tv::list(c), None, vec![("A", "Show / hide"), ("◀ ▶", "Move it")])
}

fn lights_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let f = a.look.focus;
    let mut c = Column::new().push(tv::label(&p, fit, "Lights"));
    for (i, (k, name)) in LIGHTS.iter().enumerate() {
        let lv = config::light(&a.cfg, k).unwrap_or(2) as usize;
        c = c.push(tv::line(&p, fit, f == i, *name, tv::choice(&p, fit, LEVELS[lv.min(2)])));
    }
    for (j, (k, name, d)) in FLAGS.iter().enumerate() {
        c = c.push(tv::line(&p, fit, f == LIGHTS.len() + j, *name, tv::on_off::<Msg>(&p, config::flag(&a.cfg, k, *d))));
    }
    (tv::list(c), None, vec![("A", "Change"), ("◀ ▶", "Change")])
}

pub fn view(a: &App) -> E<'_, Msg> {
    let p = a.p;
    tv::view(p, move |fit| {
        let (left, right, hints) = match a.tv_page {
            1 => screen_page(a, fit),
            2 => lights_page(a, fit),
            3 => gkeys_page(a, fit, true),
            _ => gkeys_page(a, fit, false),
        };
        let sub = if a.plugged() { "Logitech G15 · its screen, G-keys and lights".to_string() } else { "Logitech G15 · not plugged in".to_string() };
        Frame { mark: ("G", rgb("#ff9a4d"), rgb("#b04f1e")), name: "G15 Keyboard", sub, pages: tv::names(&NAMES), page: a.tv_page, left, right, hints, toast: a.look.toast, said: String::new() }
    })
}
