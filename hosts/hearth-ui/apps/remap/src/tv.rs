//! Hearth Remap's controller view (the approved board docs/mockups/controller-views/18-remap.png, checklist
//! docs/mockups/checklists/controller-views.md): Devices, Profiles and Running, drawn with the shared kit
//! (hearth_oss_kit_a::tv). Pick a device, change what each of its buttons does (A: a key typed with the on-screen
//! keyboard, a click, the pointer, a macro), find a button by pressing it (X), the profile in use (Y), pause or test
//! it. It switches on by itself when a controller is used and back with the mouse, touch or keys.

use crate::ir::{self, Ctl, Out};
use crate::{App, Msg};
use hearth_oss_kit_a::pad::Button as P;
use hearth_oss_kit_a::tv::{self, Did, Fit, Frame};
use hearth_oss_kit_a::{rgb, E};
use iced::widget::{column, text_input, Column};
use iced::Task;
use serde_json::Value;

const NAMES: [&str; 3] = ["Devices", "Profiles", "Running"];
/// The key field while changing a button, so the on-screen keyboard types into it.
pub const KEY: &str = "remap-tv-key";

/// What a button can do, as the editor offers it: (words, what).
fn offers(a: &App, c: Ctl) -> Vec<(String, Option<Out>)> {
    let stick = matches!(c, Ctl::LeftStick | Ctl::RightStick);
    let mut v: Vec<(String, Option<Out>)> = vec![("A key (type it, Y for the keyboard)".into(), None)];
    if stick {
        v.push(("Mouse pointer".into(), Some(Out::Pointer)));
        v.push(("Arrow keys".into(), Some(Out::Arrows)));
    } else {
        v.push(("Left click".into(), Some(Out::Click("left"))));
        v.push(("Right click".into(), Some(Out::Click("right"))));
    }
    if !stick && c != Ctl::Dpad {
        for m in &a.macros {
            v.push((format!("Macro: {}", m.name), Some(Out::Macro(m.id.clone()))));
        }
    }
    v
}

fn rows(a: &App) -> usize {
    if let Some(c) = a.editing {
        return offers(a, c).len();
    }
    match a.tv_page {
        0 => a.devs.len() + a.changes.len(),
        1 => a.presets.len(),
        _ => 3,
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
    // finding a button: the press is the one being found (Msg::Pressed picks it), not an action here
    if a.tv_find || a.tv_found_at.map(|t| t.elapsed().as_millis() < 400).unwrap_or(false) {
        return first;
    }
    if a.editing.is_some() {
        return Task::batch([first, editing(a, b)]);
    }
    let n = rows(a);
    let r = match tv::press(&mut a.look, b, a.tv_page, NAMES.len(), n) {
        Did::Page(i) => {
            a.tv_page = i;
            Task::none()
        }
        Did::Close => crate::update(a, Msg::Close),
        Did::Moved => hearth_ui::follow::follow(),
        Did::Press(b) => act(a, b),
    };
    Task::batch([first, r])
}

fn editing(a: &mut App, b: P) -> Task<Msg> {
    let Some(c) = a.editing else { return Task::none() };
    let opts = offers(a, c);
    match b {
        P::Up => {
            a.tv_opt = a.tv_opt.saturating_sub(1);
            hearth_ui::follow::follow()
        }
        P::Down => {
            a.tv_opt = (a.tv_opt + 1).min(opts.len().saturating_sub(1));
            hearth_ui::follow::follow()
        }
        P::Y => {
            a.tv_opt = 0;
            hearth_ui::run::open_keyboard();
            iced::widget::operation::focus(KEY)
        }
        P::A => match opts.get(a.tv_opt).cloned() {
            Some((_, Some(o))) => crate::update(a, Msg::EditTo(o)),
            Some((_, None)) if !a.edit_text.trim().is_empty() => crate::update(a, Msg::EditDone),
            Some((_, None)) => {
                hearth_ui::run::open_keyboard();
                iced::widget::operation::focus(KEY)
            }
            None => Task::none(),
        },
        P::B => crate::update(a, Msg::EditCancel),
        _ => Task::none(),
    }
}

fn act(a: &mut App, b: P) -> Task<Msg> {
    let f = a.look.focus;
    let nd = a.devs.len();
    match (a.tv_page, b) {
        (0, P::A) if f < nd => {
            let d = a.devs[f].name.clone();
            crate::update(a, Msg::Device(d))
        }
        (0, P::A) => match a.changes.get(f - nd).map(|c| ir::ctl_id(c.ctl)) {
            Some(id) => {
                a.tv_opt = 0;
                crate::update(a, Msg::Edit(id))
            }
            None => Task::none(),
        },
        (0, P::X) => {
            // the next button pressed on the device is the one picked (and changed)
            a.tv_find = true;
            a.said = "Press the button to find it…".into();
            Task::none()
        }
        (_, P::Y) => {
            let i = a.presets.iter().position(|p| *p == a.preset).unwrap_or(0);
            match a.presets.get(tv::turn(i, a.presets.len(), true)).cloned() {
                Some(p) => crate::update(a, Msg::Profile(p)),
                None => Task::none(),
            }
        }
        (1, P::A) => match a.presets.get(f).cloned() {
            Some(p) => crate::update(a, Msg::Profile(p)),
            None => Task::none(),
        },
        (2, P::A) => match f {
            0 => crate::update(a, Msg::Pause),
            1 => crate::update(a, Msg::Test),
            _ => crate::update(a, Msg::StartService),
        },
        (_, P::B) => {
            a.tv_page = 0;
            a.look.focus = 0;
            Task::none()
        }
        _ => Task::none(),
    }
}

type Parts<'a> = (E<'a, Msg>, Option<E<'a, Msg>>, Vec<(&'static str, &'static str)>);

fn devices_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let f = a.look.focus;
    let mut c = Column::new().push(tv::label(&p, fit, "Devices"));
    for (i, d) in a.devs.iter().enumerate() {
        c = c.push(tv::line2(&p, fit, f == i, d.name.clone(), d.sub.clone(), tv::value(&p, fit, if d.name == a.dev { "picked" } else { "" })));
    }
    // right (board 18): the picked device's buttons for this profile, then Change it and Press to find
    let mut m = Column::new().spacing(8.0).push(tv::label(&p, fit, &format!("{} · for {}", a.dev, a.preset)));
    for (j, ch) in a.changes.iter().enumerate() {
        let what = ir::out_words(&ch.out, |id| a.macro_name(id));
        let here = a.picked == Some(ch.ctl);
        m = m.push(tv::line(&p, fit, f == a.devs.len() + j || (here && a.tv_find), ir::ctl_name(ch.ctl), tv::value(&p, fit, format!("→ {what}"))));
    }
    if a.changes.is_empty() {
        m = m.push(tv::words(&p, fit, "Nothing changed for this device in this profile: X and a press finds a button."));
    }
    let right = match a.editing {
        Some(ctl) => {
            let mut o = Column::new().spacing(6.0).push(tv::label(&p, fit, &format!("{} does", ir::ctl_name(ctl))));
            for (i, (w, _)) in offers(a, ctl).iter().enumerate() {
                if i == 0 {
                    let field = text_input("a key or combination, like Shift or Ctrl + 1", &a.edit_text).id(KEY).on_input(Msg::EditText).on_submit(Msg::EditDone).size(fit.s(17.0)).padding(12.0);
                    o = o.push(tv::item(&p, fit, a.tv_opt == 0, field));
                } else {
                    o = o.push(tv::line(&p, fit, a.tv_opt == i, w.clone(), tv::value(&p, fit, "")));
                }
            }
            o = o.push(tv::words(&p, fit, "A uses it · B leaves it as it was"));
            tv::tiles(vec![tv::tile(&p, fit, true, o)])
        }
        None => tv::tiles(vec![tv::tile(&p, fit, false, m.push(tv::buttons(&p, fit, &[("A", "Change it"), ("X", "Press to find")], Some(0))).push(tv::words(&p, fit, if a.tv_find { "Press it on the device now".to_string() } else { a.said.clone() })))]),
    };
    let hints = if a.editing.is_some() { vec![("A", "Use it"), ("Y", "Keyboard")] } else { vec![("A", "Change"), ("X", "Find a key"), ("Y", "Profile")] };
    (tv::list(c), Some(right), hints)
}

fn profiles_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let mut c = Column::new().push(tv::label(&p, fit, &format!("Profiles for {}", a.dev)));
    for (i, pr) in a.presets.iter().enumerate() {
        c = c.push(tv::line(&p, fit, a.look.focus == i, pr.clone(), tv::value(&p, fit, if *pr == a.preset { "In use" } else { "" })));
    }
    (tv::list(c), None, vec![("A", "Use it"), ("Y", "Next profile")])
}

fn running_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let f = a.look.focus;
    let paused = a.settings.get("paused").and_then(Value::as_bool).unwrap_or(false);
    let c = Column::new()
        .push(tv::label(&p, fit, "Running"))
        .push(tv::line(&p, fit, f == 0, "Remapping is on", tv::on_off::<Msg>(&p, !paused)))
        .push(tv::line(&p, fit, f == 1, "Try this profile now", tv::value(&p, fit, "A")))
        .push(tv::line(&p, fit, f == 2, "Start Input Remapper", tv::value(&p, fit, if a.running { "Running" } else { "A starts it" })));
    let right = tv::tiles(vec![tv::tile(&p, fit, false, column![tv::label(&p, fit, "Now"), tv::words(&p, fit, if a.on.is_empty() { "No profile is on.".to_string() } else { a.on.clone() })].spacing(8.0))]);
    (tv::list(c), Some(right), vec![("A", "Change")])
}

pub fn view(a: &App) -> E<'_, Msg> {
    let p = a.p;
    tv::view(p, move |fit| {
        let (left, right, hints) = match a.tv_page {
            1 => profiles_page(a, fit),
            2 => running_page(a, fit),
            _ => devices_page(a, fit),
        };
        Frame { mark: ("RM", rgb("#9be36b"), rgb("#3e8f2e")), name: "Hearth Remap", sub: "Any key, mouse or controller button, your way".into(), pages: tv::names(&NAMES), page: a.tv_page, left, right, hints, toast: a.look.toast, said: String::new() }
    })
}
