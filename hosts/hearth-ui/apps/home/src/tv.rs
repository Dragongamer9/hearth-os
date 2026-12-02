//! Hearth Home's controller view (the approved board docs/mockups/controller-views/12-home.png, checklist
//! docs/mockups/checklists/controller-views.md): Rooms, Climate, Cameras, Energy and Scenes, drawn with the shared
//! kit (hearth_oss_kit_a::tv). A light on or off (A), dimmer or brighter (◀ ▶), the next room (X), the thermostat
//! cooler or warmer, a scene, every light off. It switches on by itself when a controller is used and back with the
//! mouse, touch or keys.

use crate::{ha, App, Msg};
use hearth_oss_kit_a::pad::Button as P;
use hearth_oss_kit_a::tv::{self, Did, Fit, Frame};
use hearth_oss_kit_a::{rgb, E};
use iced::widget::{column, container, image, Column, Row, Space};
use iced::{Length, Task};
use serde_json::Value;

const NAMES: [&str; 5] = ["Rooms", "Climate", "Cameras", "Energy", "Scenes"];
const MODES: [(&str, &str); 4] = [("heat", "Heat"), ("cool", "Cool"), ("auto", "Auto"), ("off", "Off")];

fn pct(s: &Value) -> u32 {
    if ha::state(s) != "on" {
        return 0;
    }
    ha::attr(s, "brightness").and_then(Value::as_f64).map(|b| (b / 255.0 * 100.0).round() as u32).unwrap_or(100)
}

fn rows(a: &App) -> usize {
    match a.tv_page {
        0 => a.lights_in(&a.room).len(),
        1 => 2,
        2 => 0,
        3 => a.plugs().len(),
        _ => a.of("scene").len() + 1,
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
    let next = b != P::Left;
    match (a.tv_page, b) {
        (0, P::A) => match a.lights_in(&a.room).get(f) {
            Some(l) => {
                let id = ha::id(l).to_string();
                crate::update(a, Msg::Toggle(id))
            }
            None => Task::none(),
        },
        (0, P::Left | P::Right) => match a.lights_in(&a.room).get(f) {
            Some(l) => {
                let id = ha::id(l).to_string();
                let to = (pct(l) as i32 + if next { 10 } else { -10 }).clamp(0, 100) as u32;
                crate::update(a, Msg::DimTv(id, to))
            }
            None => Task::none(),
        },
        (0, P::X) => {
            // the next room
            let rooms: Vec<String> = a.world.areas.iter().map(|x| x.0.clone()).collect();
            let i = rooms.iter().position(|r| *r == a.room).unwrap_or(0);
            a.look.focus = 0;
            match rooms.get(tv::turn(i, rooms.len(), true)).cloned() {
                Some(r) => crate::update(a, Msg::Room(r)),
                None => Task::none(),
            }
        }
        (1, P::Left | P::Right) if f == 0 => crate::update(a, Msg::Temp(if next { 1.0 } else { -1.0 })),
        (1, P::A | P::Left | P::Right) => {
            let cur = a.of("climate").first().map(|c| ha::state(c).to_string()).unwrap_or_default();
            let i = MODES.iter().position(|m| m.0 == cur).unwrap_or(0);
            crate::update(a, Msg::Mode(MODES[tv::turn(i, MODES.len(), next)].0))
        }
        (3, P::A) => match a.plugs().get(f) {
            Some(pl) => {
                let id = ha::id(pl).to_string();
                crate::update(a, Msg::Toggle(id))
            }
            None => Task::none(),
        },
        (4, P::A) => {
            let sc = a.of("scene");
            match sc.get(f) {
                Some(s) => {
                    let id = ha::id(s).to_string();
                    crate::update(a, Msg::Scene(id))
                }
                None => crate::update(a, Msg::AllOff),
            }
        }
        (_, P::Y) => crate::update(a, Msg::AllOff),
        (_, P::B) => {
            a.tv_page = 0;
            a.look.focus = 0;
            Task::none()
        }
        _ => Task::none(),
    }
}

type Parts<'a> = (E<'a, Msg>, Option<E<'a, Msg>>, Vec<(&'static str, &'static str)>);

fn thermostat<'a>(a: &'a App, fit: Fit) -> E<'a, Msg> {
    let p = a.p;
    let c = a.of("climate").first().cloned();
    let Some(c) = c else { return tv::tile(&p, fit, false, column![tv::label(&p, fit, "Thermostat"), tv::words(&p, fit, "No thermostat in Home Assistant.")].spacing(8.0)) };
    let target = ha::attr(&c, "temperature").and_then(Value::as_f64).unwrap_or(0.0);
    let inside = ha::attr(&c, "current_temperature").and_then(Value::as_f64).unwrap_or(0.0);
    let mode = ha::state(&c);
    let doing = match mode {
        "heat" => "heating",
        "cool" => "cooling",
        "off" => "off",
        _ => "keeping",
    };
    tv::tile(&p, fit, false, column![tv::label(&p, fit, "Thermostat"), tv::big(&p, fit, format!("{:.0}°", target)), tv::words(&p, fit, format!("{doing} to {:.0}° · inside {:.0}°", target, inside)), tv::buttons(&p, fit, &[("◀", "Cooler"), ("▶", "Warmer")], None)].spacing(8.0))
}

fn rooms_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let mut c = Column::new().push(tv::label(&p, fit, &a.room_name(&a.room)));
    let lights = a.lights_in(&a.room);
    for (i, l) in lights.iter().enumerate() {
        let on = ha::state(l) == "on";
        c = c.push(tv::line2(&p, fit, a.look.focus == i, ha::name(l), if on { format!("{}%", pct(l)) } else { "Off".into() }, tv::on_off::<Msg>(&p, on)));
    }
    if lights.is_empty() {
        c = c.push(tv::words(&p, fit, "No lights in this room: X goes to the next one."));
    }
    // left (board 12): the room's lights in a lit tile, the scenes under it; right: the thermostat
    let mut scenes = Column::new().spacing(8.0).push(tv::label(&p, fit, "Scenes"));
    for s in a.of("scene").iter().take(4) {
        scenes = scenes.push(tv::line(&p, fit, false, ha::name(s), tv::value(&p, fit, "Scenes page runs it")));
    }
    let left = tv::list(Column::new().spacing(16.0).push(tv::tile(&p, fit, true, c.spacing(8.0))).push(tv::tile(&p, fit, false, scenes)));
    let right = tv::tiles(vec![thermostat(a, fit)]);
    (left, Some(right), vec![("A", "On / off"), ("◀ ▶", "Dim"), ("X", "Room")])
}

fn climate_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let f = a.look.focus;
    let c = a.of("climate").first().cloned();
    let target = c.as_ref().and_then(|c| ha::attr(c, "temperature")).and_then(Value::as_f64).unwrap_or(0.0);
    let mode = c.as_ref().map(|c| ha::state(c).to_string()).unwrap_or_default();
    let col = Column::new()
        .push(tv::line(&p, fit, f == 0, "Keep it at", tv::choice(&p, fit, format!("{:.0}°", target))))
        .push(tv::line(&p, fit, f == 1, "Mode", tv::choice(&p, fit, MODES.iter().find(|m| m.0 == mode).map(|m| m.1).unwrap_or("Off"))));
    (tv::list(col), Some(tv::tiles(vec![thermostat(a, fit)])), vec![("◀ ▶", "Change")])
}

fn cameras_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let mut r = Row::new().spacing(12.0);
    for cam in a.cameras() {
        let id = ha::id(&cam).to_string();
        let h = if fit.compact { 220.0 } else { 340.0 };
        let pic: E<'_, Msg> = match a.cams.get(&id) {
            Some(hd) => container(image(hd.clone()).content_fit(iced::ContentFit::Cover).width(Length::Fill).height(Length::Fixed(h))).height(Length::Fixed(h)).clip(true).into(),
            None => container(Space::new()).width(Length::Fill).height(Length::Fixed(h)).style(hearth_ui::ui::boxed(p.panel, p.r(12.0), None)).into(),
        };
        r = r.push(container(column![pic, tv::words(&p, fit, ha::name(&cam))].spacing(8.0)).width(Length::FillPortion(1)));
    }
    (tv::list(Column::new().push(tv::label(&p, fit, "Cameras")).push(r)), None, vec![])
}

fn energy_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let mut c = Column::new().push(tv::label(&p, fit, "Plugs"));
    for (i, pl) in a.plugs().iter().enumerate() {
        let on = ha::state(pl) == "on";
        let w = a.watts(pl).map(|w| format!("{w:.0} W")).unwrap_or_default();
        c = c.push(tv::line2(&p, fit, a.look.focus == i, ha::name(pl), w, tv::on_off::<Msg>(&p, on)));
    }
    let today: f64 = a.world.energy.iter().sum();
    let right = tv::tiles(vec![tv::tile(&p, fit, true, column![tv::label(&p, fit, "Today"), tv::big(&p, fit, format!("{today:.1} kWh"))].spacing(8.0))]);
    (tv::list(c), Some(right), vec![("A", "On / off")])
}

fn scenes_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let sc = a.of("scene");
    let mut c = Column::new().push(tv::label(&p, fit, "Scenes"));
    for (i, s) in sc.iter().enumerate() {
        c = c.push(tv::line(&p, fit, a.look.focus == i, ha::name(s), tv::value(&p, fit, "A")));
    }
    c = c.push(tv::line(&p, fit, a.look.focus == sc.len(), "Every light off", tv::value(&p, fit, "A or Y")));
    (tv::list(c), None, vec![("A", "Start it"), ("Y", "All off")])
}

pub fn view(a: &App) -> E<'_, Msg> {
    let p = a.p;
    tv::view(p, move |fit| {
        let (left, right, hints) = match a.tv_page {
            1 => climate_page(a, fit),
            2 => cameras_page(a, fit),
            3 => energy_page(a, fit),
            4 => scenes_page(a, fit),
            _ => rooms_page(a, fit),
        };
        Frame { mark: ("HO", rgb("#ffd36b"), rgb("#c08a1e")), name: "Hearth Home", sub: "Your smart home · Home Assistant".into(), pages: tv::names(&NAMES), page: a.tv_page, left, right, hints, toast: a.look.toast, said: a.said.clone() }
    })
}
