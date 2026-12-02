//! Hearth Shield's controller view (the approved board docs/mockups/controller-views/11-shield.png, checklist
//! docs/mockups/checklists/controller-views.md): Today, Devices, Asked and Lists, drawn with the shared kit
//! (hearth_oss_kit_a::tv). Pause it, turn it off, block or not for each device, allow or block what was asked, turn
//! lists on and off. It switches on by itself when a controller is used and back with the mouse, touch or keys.

use crate::{App, Msg};
use hearth_oss_kit_a::pad::Button as P;
use hearth_oss_kit_a::tv::{self, Did, Fit, Frame};
use hearth_oss_kit_a::{commas, rgb, E};
use iced::widget::{column, Column};
use iced::Task;

const NAMES: [&str; 4] = ["Today", "Devices", "Asked", "Lists"];

fn rows(a: &App) -> usize {
    match a.tv_page {
        0 => a.d.top.len(),
        1 => a.d.devices.len(),
        2 => a.d.log.len(),
        _ => a.d.lists.len() + 1,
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

fn act(a: &mut App, b: P) -> Task<Msg> {
    let f = a.look.focus;
    match (a.tv_page, b) {
        (0, P::A) => crate::update(a, Msg::Pause),
        (0, P::X) => {
            let on = a.d.on;
            crate::update(a, Msg::TurnOn(!on))
        }
        (_, P::Y) if a.tv_page != 3 => {
            a.tv_page = 3;
            a.look.focus = 0;
            Task::none()
        }
        (1, P::A | P::X | P::Menu) => match a.d.devices.get(f).map(|d| d.id.clone()) {
            Some(id) => crate::update(a, Msg::DevRule(id, if b == P::A { "on" } else if b == P::X { "off" } else { "pause" })),
            None => Task::none(),
        },
        (2, P::A) => match a.d.log.get(f).cloned() {
            Some(q) if q.blocked => crate::update(a, Msg::Allow(q.domain)),
            Some(q) => crate::update(a, Msg::Block(q.domain)),
            None => Task::none(),
        },
        (3, P::A | P::Left | P::Right) => {
            if f < a.d.lists.len() {
                let l = a.d.lists[f].clone();
                crate::update(a, Msg::List(l.id, !l.on))
            } else {
                let s = a.d.safe;
                crate::update(a, Msg::Safe(!s))
            }
        }
        (_, P::B) => {
            a.tv_page = 0;
            a.look.focus = 0;
            Task::none()
        }
        _ => Task::none(),
    }
}

type Parts<'a> = (E<'a, Msg>, Option<E<'a, Msg>>, Vec<(&'static str, &'static str)>);

fn pct(a: u64, b: u64) -> u64 {
    if b == 0 {
        0
    } else {
        100 * a / b
    }
}

fn today_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let d = &a.d;
    let paused = a.paused_left() > 0;
    let state = if !d.on { "Off: nothing is blocked".to_string() } else if paused { format!("Paused · {} min left", (a.paused_left() + 59) / 60) } else { "On".to_string() };
    let today = tv::tile(
        &p,
        fit,
        true,
        column![
            tv::label(&p, fit, "Today"),
            tv::big(&p, fit, format!("{} asked", commas(d.asked))),
            tv::words(&p, fit, format!("{} blocked · {}% · {state}", commas(d.blocked), pct(d.blocked, d.asked))),
            tv::meter(&p, pct(d.blocked, d.asked) as f32 / 100.0),
            tv::buttons(&p, fit, &[("A", if paused { "Block again" } else { "Pause 5 min" }), ("X", if d.on { "Turn off" } else { "Turn on" })], Some(0)),
        ]
        .spacing(10.0),
    );
    let mut top = Column::new().push(tv::label(&p, fit, "Blocked the most"));
    for (i, (dom, who, n)) in d.top.iter().enumerate() {
        top = top.push(tv::line2(&p, fit, a.look.focus == i, dom.clone(), who.clone(), tv::value(&p, fit, commas(*n))));
    }
    let left = tv::list(Column::new().push(today).push(top));
    let mut devs = Column::new().spacing(8.0).push(tv::label(&p, fit, "Devices"));
    for dv in d.devices.iter().take(6) {
        devs = devs.push(tv::kv(&p, fit, dv.name.clone(), dv.state.clone()));
    }
    (left, Some(tv::tiles(vec![tv::tile(&p, fit, false, devs)])), vec![("A", "Pause"), ("X", "Off"), ("Y", "Rules")])
}

fn devices_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let mut c = Column::new().push(tv::label(&p, fit, "Devices at home"));
    for (i, dv) in a.d.devices.iter().enumerate() {
        c = c.push(tv::line2(&p, fit, a.look.focus == i, dv.name.clone(), format!("{} · {} asked · {} blocked", dv.about, commas(dv.asked), commas(dv.blocked)), tv::value(&p, fit, dv.state.clone())));
    }
    if a.d.devices.is_empty() {
        c = c.push(tv::words(&p, fit, "No devices seen yet."));
    }
    let right = tv::tiles(vec![tv::tile(&p, fit, true, column![tv::label(&p, fit, "For this device"), tv::kv(&p, fit, "Block for it", "A"), tv::kv(&p, fit, "Don't block for it", "X"), tv::kv(&p, fit, "Pause it for an hour", "☰")].spacing(8.0))]);
    (tv::list(c), Some(right), vec![("A", "Block"), ("X", "Off"), ("Y", "Rules")])
}

fn asked_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let mut c = Column::new().push(tv::label(&p, fit, "Asked lately"));
    for (i, q) in a.d.log.iter().enumerate() {
        c = c.push(tv::line2(&p, fit, a.look.focus == i, q.domain.clone(), format!("{} · {}", q.at, q.who), tv::value(&p, fit, if q.blocked { "Blocked · A allows it" } else { "Let through · A blocks it" })));
    }
    if a.d.log.is_empty() {
        c = c.push(tv::words(&p, fit, "Nothing asked yet."));
    }
    (tv::list(c), None, vec![("A", "Allow / block"), ("Y", "Rules")])
}

fn lists_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let mut c = Column::new().push(tv::label(&p, fit, "Block lists"));
    for (i, l) in a.d.lists.iter().enumerate() {
        c = c.push(tv::line2(&p, fit, a.look.focus == i, l.label.clone(), format!("{} addresses", commas(l.count)), tv::on_off::<Msg>(&p, l.on)));
    }
    c = c.push(tv::sep(&p, fit, "Family"));
    c = c.push(tv::line(&p, fit, a.look.focus == a.d.lists.len(), "Safe search everywhere", tv::on_off::<Msg>(&p, a.d.safe)));
    let mut rules = Column::new().spacing(6.0).push(tv::label(&p, fit, "Always allowed"));
    for x in a.d.allow.iter().take(5) {
        rules = rules.push(tv::words(&p, fit, x.clone()));
    }
    rules = rules.push(tv::label(&p, fit, "Always blocked"));
    for x in a.d.block.iter().take(5) {
        rules = rules.push(tv::words(&p, fit, x.clone()));
    }
    (tv::list(c), Some(tv::tiles(vec![tv::tile(&p, fit, false, rules)])), vec![("A", "On / off")])
}

pub fn view(a: &App) -> E<'_, Msg> {
    let p = a.p;
    tv::view(p, move |fit| {
        let (left, right, hints) = match a.tv_page {
            1 => devices_page(a, fit),
            2 => asked_page(a, fit),
            3 => lists_page(a, fit),
            _ => today_page(a, fit),
        };
        Frame { mark: ("SH", rgb("#6ad18a"), rgb("#2a8f4e")), name: "Hearth Shield", sub: "Ads and trackers blocked for every device at home".into(), pages: tv::names(&NAMES), page: a.tv_page, left, right, hints, toast: a.look.toast, said: a.said.clone() }
    })
}
