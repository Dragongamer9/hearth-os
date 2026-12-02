//! Hearth Shield's controller view (the approved board docs/mockups/controller-views/11-shield.png, checklist
//! docs/mockups/checklists/controller-views.md): Today, Devices, Asked and Lists, drawn with the shared kit
//! (hearth_oss_kit_a::tv). Pause it, turn it off, block or not for each device, allow or block what was asked, turn
//! lists on and off. It switches on by itself when a controller is used and back with the mouse, touch or keys.

use crate::{App, Msg};
use hearth_oss_kit_a::pad::Button as P;
use hearth_oss_kit_a::tv::{self, Did, Fit, Frame};
use hearth_oss_kit_a::{commas, rgb, E};
use iced::widget::{column, container, row, Column, Row, Space};
use iced::{Length, Task};

const NAMES: [&str; 4] = ["Today", "Devices", "Asked", "Lists"];

fn rows(a: &App) -> usize {
    match a.tv_page {
        0 => a.d.devices.len(),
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
        (0, P::Left) => {
            a.tv_today = true;
            Task::none()
        }
        (0, P::Right) => {
            a.tv_today = false;
            Task::none()
        }
        (0, P::A) if a.tv_today || a.d.devices.is_empty() => crate::update(a, Msg::Pause),
        // A Pick (board 11): the device opens on Devices, picked
        (0, P::A) => {
            a.tv_page = 1;
            Task::none()
        }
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

/// The day by the hour (board 11): a bar for each hour, the newest lit.
fn hours<'a>(a: &App, fit: Fit) -> E<'a, Msg> {
    let p = a.p;
    let h = if fit.compact { 64.0 } else { 110.0 };
    let hs = &a.d.hours;
    let max = hs.iter().map(|(x, b)| x + b).max().unwrap_or(0).max(1) as f32;
    let mut r = Row::new().spacing(5.0).align_y(iced::Alignment::End).height(Length::Fixed(h));
    for (i, (x, b)) in hs.iter().enumerate() {
        let v = (*x + *b) as f32 / max;
        let last = i + 1 == hs.len();
        let c = if last { p.accent } else { hearth_ui::Pal::mix(p.panel, p.text, 0.10) };
        r = r.push(container(Space::new()).width(Length::Fill).height(Length::Fixed((v * h).max(4.0))).style(hearth_ui::ui::boxed(c, 3.0, None)));
    }
    if hs.is_empty() {
        return tv::words(&p, fit, "The day's hours show here once Shield has counted a few.");
    }
    r.into()
}

fn today_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let d = &a.d;
    let paused = a.paused_left() > 0;
    let state = if !d.on { " · off: nothing is blocked".to_string() } else if paused { format!(" · paused, {} min left", (a.paused_left() + 59) / 60) } else { String::new() };
    let green = iced::Color::from_rgb8(0x6b, 0xd3, 0x8a);
    let num = |n: String, sub: String, c: iced::Color| column![hearth_ui::ui::tb(n, fit.s(34.0), c), hearth_ui::ui::t(sub, fit.s(13.0), p.muted)].spacing(0.0);
    // left (board 11): today, asked and blocked, the day by the hour, Pause and Turn off
    let side = a.tv_today || d.devices.is_empty();
    let today = tv::tile(
        &p,
        fit,
        side,
        column![
            tv::label(&p, fit, "Today"),
            row![num(commas(d.asked), "asked".into(), p.text), num(commas(d.blocked), format!("blocked · {}%{state}", pct(d.blocked, d.asked)), green)].spacing(36.0),
            hours(a, fit),
            tv::buttons(&p, fit, &[("A", if paused { "Block again" } else { "Pause 10 min" }), ("X", if d.on { "Turn off" } else { "Turn on" })], None),
        ]
        .spacing(14.0),
    );
    let left = tv::list(Column::new().push(today));
    // right (board 11): every device, what it asked and how much of it was blocked
    let mut devs = Column::new().spacing(8.0).push(tv::label(&p, fit, "Devices"));
    for (i, dv) in d.devices.iter().enumerate() {
        devs = devs.push(tv::line(&p, fit, !side && a.look.focus == i, dv.name.clone(), tv::value(&p, fit, format!("{} · {}%", commas(dv.asked), pct(dv.blocked, dv.asked)))));
    }
    if d.devices.is_empty() {
        devs = devs.push(tv::words(&p, fit, "No devices seen yet."));
    }
    (left, Some(tv::tiles(vec![tv::tile(&p, fit, false, devs)])), vec![("A", if side { "Pause" } else { "Pick" }), ("X", "Off"), ("Y", "Rules")])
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
