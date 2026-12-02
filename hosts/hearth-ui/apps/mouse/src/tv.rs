//! Hearth Mouse's controller view (the approved board docs/mockups/controller-views/17-mouse.png, checklist
//! docs/mockups/checklists/controller-views.md): DPI, Buttons, Lights and Profiles, drawn with the shared kit
//! (hearth_oss_kit_a::tv). A DPI step picked (A) and changed with ◀ ▶ (by 50; X and ☰ by 400), the report rate and
//! angle snapping, what each button does, each light's effect and colour, the profile in use (Y). It switches on by
//! itself when a controller is used and back with the mouse, touch or keys.

use crate::{rb, App, Msg, STEP_COLOURS};
use hearth_oss_kit_a::pad::Button as P;
use hearth_oss_kit_a::tv::{self, Did, Fit, Frame};
use hearth_oss_kit_a::{commas, rgb, E};
use iced::widget::{column, Column};
use iced::Task;

const NAMES: [&str; 4] = ["DPI", "Buttons", "Lights", "Profiles"];
const LED_MODES: [&str; 4] = ["Off", "Still", "Wave", "Breathing"];

fn rows(a: &App) -> usize {
    let p = a.profile();
    match a.tv_page {
        0 => a.res().len() + 2,
        1 => p.map(|p| p.buttons.len()).unwrap_or(0),
        2 => p.map(|p| p.leds.len()).unwrap_or(0),
        _ => a.mouse().map(|m| m.profiles.len()).unwrap_or(0),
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

fn dpi_by(a: &mut App, f: usize, by: i64) -> Task<Msg> {
    let Some(r) = a.res().get(f).map(|r| (*r).clone()) else { return Task::none() };
    let v = (r.x as i64 + by).max(50) as u32;
    // that step is the one changed (and in use)
    let t0 = if a.cur_step() != f { crate::update(a, Msg::Step(f)) } else { Task::none() };
    let t1 = crate::update(a, Msg::Dpi(v));
    a.dpi_text = format!("{v} DPI");
    Task::batch([t0, t1, crate::update(a, Msg::DpiDone)])
}

fn act(a: &mut App, b: P) -> Task<Msg> {
    let f = a.look.focus;
    let next = b != P::Left;
    if b == P::Y {
        let n = a.mouse().map(|m| m.profiles.len()).unwrap_or(0);
        let cur = a.mouse().and_then(|m| m.profiles.iter().position(|p| p.active)).unwrap_or(0);
        return if n > 1 { crate::update(a, Msg::Profile(tv::turn(cur, n, true))) } else { Task::none() };
    }
    let steps = a.res().len();
    match (a.tv_page, b) {
        (0, P::A) if f < steps => crate::update(a, Msg::Step(f)),
        (0, P::Left | P::Right) if f < steps => dpi_by(a, f, if next { 50 } else { -50 }),
        (0, P::X) if f < steps => dpi_by(a, f, 400),
        (0, P::Menu) if f < steps => dpi_by(a, f, -400),
        (0, P::A | P::Left | P::Right) if f == steps => {
            let Some(pr) = a.profile().cloned() else { return Task::none() };
            if pr.rates.is_empty() {
                return Task::none();
            }
            let i = pr.rates.iter().position(|r| *r == pr.rate).unwrap_or(0);
            crate::update(a, Msg::Rate(pr.rates[tv::turn(i, pr.rates.len(), next)]))
        }
        (0, P::A | P::Left | P::Right) => crate::update(a, Msg::Snap),
        (1, P::A | P::Left | P::Right) => {
            let Some(bt) = a.profile().and_then(|p| p.buttons.get(f).cloned()) else { return Task::none() };
            let opts: Vec<(u32, u32)> = rb::ACTIONS.iter().filter(|(k, _, _)| bt.kinds.is_empty() || bt.kinds.contains(k) || *k == 0).map(|(k, v, _)| (*k, *v)).collect();
            if opts.is_empty() {
                return Task::none();
            }
            let i = opts.iter().position(|(k, v)| *k == bt.kind && *v == bt.value).unwrap_or(0);
            let (k, v) = opts[tv::turn(i, opts.len(), next)];
            crate::update(a, Msg::Action(bt.index, k, v))
        }
        (2, P::Left | P::Right) => {
            let Some(l) = a.profile().and_then(|p| p.leds.get(f).cloned()) else { return Task::none() };
            let modes: Vec<u32> = if l.modes.is_empty() { vec![0, 1, 2, 3] } else { l.modes.clone() };
            let i = modes.iter().position(|m| *m == l.mode).unwrap_or(0);
            crate::update(a, Msg::LedMode(f, modes[tv::turn(i, modes.len(), next)]))
        }
        (2, P::A) => {
            let Some(l) = a.profile().and_then(|p| p.leds.get(f).cloned()) else { return Task::none() };
            let cols: Vec<[u8; 3]> = STEP_COLOURS.iter().map(|c| [(c >> 16) as u8, (c >> 8) as u8, *c as u8]).collect();
            let i = cols.iter().position(|c| *c == l.colour).map(|i| i + 1).unwrap_or(0);
            crate::update(a, Msg::LedColour(f, cols[i % cols.len()]))
        }
        (3, P::A) => crate::update(a, Msg::Profile(f)),
        (_, P::B) => {
            a.tv_page = 0;
            a.look.focus = 0;
            Task::none()
        }
        _ => Task::none(),
    }
}

type Parts<'a> = (E<'a, Msg>, Option<E<'a, Msg>>, Vec<(&'static str, &'static str)>);

fn dpi_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let f = a.look.focus;
    let res = a.res();
    let cur = a.cur_step();
    let mut c = Column::new().push(tv::label(&p, fit, "DPI steps"));
    for (i, r) in res.iter().enumerate() {
        let v = format!("{} DPI{}", commas(r.x as u64), if i == cur { " · in use" } else { "" });
        c = c.push(tv::line(&p, fit, f == i, format!("Step {}", i + 1), if f == i { tv::choice(&p, fit, v) } else { tv::value(&p, fit, v) }));
    }
    let pr = a.profile();
    let rate = pr.map(|p| format!("{} Hz", p.rate)).unwrap_or_default();
    let snap = pr.map(|p| p.snapping).unwrap_or(-1);
    c = c.push(tv::sep(&p, fit, "More"));
    c = c.push(tv::line(&p, fit, f == res.len(), "Report rate", tv::choice(&p, fit, rate)));
    c = c.push(tv::line(&p, fit, f == res.len() + 1, "Angle snapping", if snap < 0 { tv::value(&p, fit, "This mouse can't") } else { tv::on_off::<Msg>(&p, snap > 0) }));
    let right = match res.get(f.min(res.len().saturating_sub(1))) {
        Some(r) if f < res.len() => tv::tiles(vec![tv::tile(&p, fit, true, column![tv::label(&p, fit, &format!("Step {}", f + 1)), tv::big(&p, fit, format!("{} DPI", commas(r.x as u64))), tv::words(&p, fit, "◀ ▶ by 50 · X up by 400 · ☰ down by 400 · A uses it")].spacing(8.0))]),
        _ => tv::tiles(vec![]),
    };
    (tv::list(c), Some(right), vec![("A", "Pick"), ("◀ ▶", "Change"), ("Y", "Profile")])
}

fn buttons_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let mut c = Column::new().push(tv::label(&p, fit, "What each button does"));
    if let Some(pr) = a.profile() {
        for (i, bt) in pr.buttons.iter().enumerate() {
            c = c.push(tv::line(&p, fit, a.look.focus == i, rb::button_name(bt.index), tv::choice(&p, fit, rb::action_words(bt.kind, bt.value))));
        }
    }
    let right = tv::tiles(vec![tv::tile(&p, fit, false, column![tv::label(&p, fit, "More than this"), tv::words(&p, fit, "Keys, macros and per-game buttons are in Hearth Remap.")].spacing(8.0))]);
    (tv::list(c), Some(right), vec![("◀ ▶", "What it does"), ("Y", "Profile")])
}

fn lights_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let mut c = Column::new().push(tv::label(&p, fit, "Lights"));
    if let Some(pr) = a.profile() {
        for (i, l) in pr.leds.iter().enumerate() {
            let name = match l.kind {
                1 => "Logo",
                2 => "Side",
                3 => "Battery",
                4 => "DPI",
                5 => "Wheel",
                _ => "Light",
            };
            c = c.push(tv::line2(&p, fit, a.look.focus == i, format!("{name} {}", l.index + 1), format!("#{:02x}{:02x}{:02x}", l.colour[0], l.colour[1], l.colour[2]), tv::choice(&p, fit, LED_MODES[(l.mode as usize).min(3)])));
        }
    }
    (tv::list(c), None, vec![("◀ ▶", "Effect"), ("A", "Colour"), ("Y", "Profile")])
}

fn profiles_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let mut c = Column::new().push(tv::label(&p, fit, "Profiles on the mouse"));
    if let Some(m) = a.mouse() {
        for (i, pr) in m.profiles.iter().enumerate() {
            let name = if pr.name.is_empty() { format!("Profile {}", pr.index + 1) } else { pr.name.clone() };
            c = c.push(tv::line(&p, fit, a.look.focus == i, name, tv::value(&p, fit, if pr.active { "In use" } else { "A uses it" })));
        }
    }
    (tv::list(c), None, vec![("A", "Use it")])
}

pub fn view(a: &App) -> E<'_, Msg> {
    let p = a.p;
    tv::view(p, move |fit| {
        let (left, right, hints) = match a.tv_page {
            1 => buttons_page(a, fit),
            2 => lights_page(a, fit),
            3 => profiles_page(a, fit),
            _ => dpi_page(a, fit),
        };
        let sub = a.mouse().map(|m| format!("{} · libratbag", m.name)).unwrap_or_else(|| if a.loading { "Looking for your mouse…".into() } else { "No mouse libratbag knows".into() });
        Frame { mark: ("MO", rgb("#5ec8ff"), rgb("#2f4c78")), name: "Hearth Mouse", sub, pages: tv::names(&NAMES), page: a.tv_page, left, right, hints, toast: a.look.toast, said: a.said.clone() }
    })
}
