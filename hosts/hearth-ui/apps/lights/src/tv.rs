//! Hearth Lights' controller view (the approved board docs/mockups/controller-views/06-lights.png, checklist
//! docs/mockups/checklists/controller-views.md): All, each part (keyboard, mouse, case…) and Profiles, drawn with the
//! shared kit (hearth_oss_kit_a::tv). Effect, speed, brightness and colour with ◀ ▶, a part picked with A, turned off
//! with X. It switches on by itself when a controller is used and back with the mouse, touch or keys.

use crate::{fx, App, Msg, SWATCHES};
use hearth_oss_kit_a::pad::Button as P;
use hearth_oss_kit_a::tv::{self, Did, Fit, Frame};
use hearth_oss_kit_a::{rgb, E};
use hearth_ui::ui::t;
use iced::widget::{column, container, row, Column, Space};
use iced::{Color, Length, Task};

/// The pages: All, each part, Profiles.
fn names(a: &App) -> Vec<String> {
    let mut v = vec!["All".to_string()];
    v.extend(a.groups.iter().map(|g| g.label.clone()));
    v.push("Profiles".into());
    v
}

fn page(a: &App) -> usize {
    if a.tv_profiles {
        return a.groups.len() + 1;
    }
    a.groups.iter().position(|g| g.key == a.picked).map(|i| i + 1).unwrap_or(0)
}

const LOOK_ROWS: usize = 4;

fn rows(a: &App) -> usize {
    let pg = page(a);
    if pg == a.groups.len() + 1 {
        a.ch.profiles.len()
    } else if pg == 0 {
        LOOK_ROWS + a.groups.len()
    } else {
        LOOK_ROWS
    }
}

pub fn press(a: &mut App, b: P) -> Task<Msg> {
    let mut first = Task::none();
    if a.look_tv.pressed() {
        first = tv::after(6, Msg::ToastOff);
    }
    if !a.look_tv.on {
        return first;
    }
    let n = rows(a);
    let pages = a.groups.len() + 2;
    let pg = page(a);
    let r = match tv::press(&mut a.look_tv, b, pg, pages, n) {
        Did::Page(i) => go(a, i),
        Did::Close => crate::update(a, Msg::Close),
        Did::Moved => hearth_ui::follow::follow(),
        Did::Press(b) => act(a, b),
    };
    Task::batch([first, r])
}

fn go(a: &mut App, i: usize) -> Task<Msg> {
    a.tv_profiles = i == a.groups.len() + 1;
    let key = if i >= 1 && i <= a.groups.len() { a.groups[i - 1].key.clone() } else { String::new() };
    if a.picked != key {
        // Pick toggles: picking the one that's picked goes back to All
        let m = if key.is_empty() { a.picked.clone() } else { key };
        return crate::update(a, Msg::Pick(m));
    }
    Task::none()
}

fn step_u8(v: u8, next: bool) -> u8 {
    (v as i32 + if next { 10 } else { -10 }).clamp(0, 100) as u8
}

fn act(a: &mut App, b: P) -> Task<Msg> {
    let f = a.look_tv.focus;
    let pg = page(a);
    if pg == a.groups.len() + 1 {
        return match b {
            P::A => match a.ch.profiles.get(f).map(|p| p.id.clone()) {
                Some(id) => {
                    a.tv_profiles = false;
                    a.look_tv.focus = 0;
                    crate::update(a, Msg::Profile(id))
                }
                None => Task::none(),
            },
            P::Y => crate::update(a, Msg::NewProfile),
            P::X => crate::update(a, Msg::AllOff),
            P::B => go(a, 0),
            _ => Task::none(),
        };
    }
    let lk = a.look();
    match b {
        P::Left | P::Right | P::A if f < LOOK_ROWS => {
            let next = b != P::Left;
            match f {
                0 => {
                    let i = fx::EFFECTS.iter().position(|e| e.0 == lk.effect).unwrap_or(0);
                    crate::update(a, Msg::Effect(fx::EFFECTS[tv::turn(i, fx::EFFECTS.len(), next)].0))
                }
                1 => {
                    let t1 = crate::update(a, Msg::Speed(step_u8(lk.speed, next)));
                    Task::batch([t1, crate::update(a, Msg::Released)])
                }
                2 => {
                    let t1 = crate::update(a, Msg::Bright(step_u8(lk.brightness, next)));
                    Task::batch([t1, crate::update(a, Msg::Released)])
                }
                _ => {
                    let i = SWATCHES.iter().position(|s| *s == lk.colour).unwrap_or(0);
                    crate::update(a, Msg::Wheel(SWATCHES[tv::turn(i, SWATCHES.len(), next)]))
                }
            }
        }
        // a part on All: A picks it (its own page), X turns it off or on
        P::A => {
            let i = f - LOOK_ROWS + 1;
            go(a, i)
        }
        P::X if pg == 0 && f >= LOOK_ROWS => match a.groups.get(f - LOOK_ROWS).map(|g| g.key.clone()) {
            Some(k) => crate::update(a, Msg::Toggle(k)),
            None => Task::none(),
        },
        P::X if pg > 0 => {
            let k = a.picked.clone();
            crate::update(a, Msg::Toggle(k))
        }
        P::X => crate::update(a, Msg::AllOff),
        P::Y => crate::update(a, Msg::LookAgain),
        P::B => go(a, 0),
        _ => Task::none(),
    }
}

fn swatch<'a>(c: [u8; 3]) -> E<'a, Msg> {
    container(Space::new()).width(Length::Fixed(22.0)).height(Length::Fixed(22.0)).style(hearth_ui::ui::boxed(Color::from_rgb8(c[0], c[1], c[2]), 6.0, Some((Color::WHITE, 1.5)))).into()
}

type Parts<'a> = (E<'a, Msg>, Option<E<'a, Msg>>, Vec<(&'static str, &'static str)>);

/// The effect as a strip of light (board 06: the rainbow bar over Effect, Speed, Brightness).
fn strip<'a>(effect: &str, c: [u8; 3], bright: u8, h: f32) -> E<'a, Msg> {
    let k = (bright.max(15) as f32) / 100.0;
    let dim = |r: u8, g: u8, b: u8| Color::from_rgb(r as f32 / 255.0 * k, g as f32 / 255.0 * k, b as f32 / 255.0 * k);
    let e = effect.to_lowercase();
    let mut g = iced::gradient::Linear::new(iced::Radians(std::f32::consts::FRAC_PI_2));
    if e.contains("rainbow") || e.contains("spectrum") || e.contains("cycle") {
        for (i, (r, gg, b)) in [(255, 64, 96), (255, 150, 60), (250, 220, 90), (80, 200, 110), (60, 150, 255), (140, 100, 255)].iter().enumerate() {
            g = g.add_stop(i as f32 / 5.0, dim(*r, *gg, *b));
        }
    } else if e.contains("wave") || e.contains("breath") || e.contains("pulse") {
        g = g.add_stop(0.0, dim(c[0] / 4, c[1] / 4, c[2] / 4)).add_stop(0.5, dim(c[0], c[1], c[2])).add_stop(1.0, dim(c[0] / 4, c[1] / 4, c[2] / 4));
    } else {
        g = g.add_stop(0.0, dim(c[0], c[1], c[2])).add_stop(1.0, dim(c[0], c[1], c[2]));
    }
    container(Space::new())
        .width(Length::Fill)
        .height(Length::Fixed(h))
        .style(move |_: &iced::Theme| container::Style { background: Some(iced::Background::Gradient(iced::Gradient::Linear(g))), border: iced::Border { radius: 12.0.into(), ..Default::default() }, ..Default::default() })
        .into()
}

fn look_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let f = a.look_tv.focus;
    let lk = a.look();
    let pg = page(a);
    let title = if pg == 0 { "Everything".to_string() } else { a.groups[pg - 1].label.clone() };
    let eff = fx::EFFECTS.iter().find(|e| e.0 == lk.effect).map(|e| e.1).unwrap_or("Still");
    // left (board 06): the lit tile with the effect as a strip of light, then Effect, Speed, Brightness (and Colour)
    let look = column![
        tv::label(&p, fit, &title),
        strip(eff, lk.colour, if a.ch.all_off { 15 } else { lk.brightness }, if fit.compact { 54.0 } else { 78.0 }),
        tv::line(&p, fit, f == 0, "Effect", tv::choice(&p, fit, eff)),
        tv::line(&p, fit, f == 1, "Speed", tv::choice(&p, fit, format!("{}%", lk.speed))),
        tv::line(&p, fit, f == 2, "Brightness", tv::choice(&p, fit, format!("{}%", lk.brightness))),
        tv::line(&p, fit, f == 3, "Colour", row![t("◀", fit.s(17.0), p.accent), swatch(lk.colour), t(format!("{} ▶", fx::rgb_hex(lk.colour)), fit.s(17.0), p.accent)].spacing(8.0).align_y(iced::Center)),
    ]
    .spacing(8.0);
    let left = tv::list(Column::new().push(tv::tile(&p, fit, true, look)));
    // right (board 06): the parts, each with its colour, what it is, and on or off
    let right = if pg == 0 {
        let mut c = Column::new().spacing(8.0).push(tv::label(&p, fit, "Parts"));
        for (i, g) in a.groups.iter().enumerate() {
            let off = a.ch.all_off || a.is_off(g);
            let name = row![swatch(g.dot), t(g.label.clone(), fit.s(17.0), p.text)].spacing(12.0).align_y(iced::Center);
            c = c.push(tv::item(&p, fit, f == LOOK_ROWS + i, row![name, Space::new().width(Length::Fill), t(g.sub.clone(), fit.s(13.0), p.muted), tv::on_off::<Msg>(&p, !off)].spacing(12.0).align_y(iced::Center)));
        }
        if a.groups.is_empty() {
            c = c.push(tv::words(&p, fit, "No lights seen yet: Y looks again."));
        }
        tv::tiles(vec![tv::tile(&p, fit, false, c)])
    } else {
        let state = if a.ch.all_off { "All off · X turns them on" } else { "On" };
        let prof = a.ch.profiles.iter().find(|x| x.id == a.ch.current).map(|x| x.name.clone()).unwrap_or_default();
        tv::tiles(vec![tv::tile(&p, fit, false, column![tv::label(&p, fit, "Now"), tv::big(&p, fit, eff), tv::words(&p, fit, format!("{} · profile {}", state, prof))].spacing(8.0))])
    };
    (left, Some(right), vec![("A", "Pick"), ("◀ ▶", "Change"), ("X", "Off")])
}

fn profiles_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let mut c = Column::new().push(tv::label(&p, fit, "Profiles"));
    for (i, pf) in a.ch.profiles.iter().enumerate() {
        let on = pf.id == a.ch.current;
        c = c.push(tv::line2(&p, fit, a.look_tv.focus == i, pf.name.clone(), pf.when_words(), tv::value(&p, fit, if on { "In use" } else { "" })));
    }
    (tv::list(c), None, vec![("A", "Use it"), ("Y", "New profile"), ("X", "All off")])
}

pub fn view(a: &App) -> E<'_, Msg> {
    let p = a.p;
    tv::view(p, move |fit| {
        let (left, right, hints) = if page(a) == a.groups.len() + 1 { profiles_page(a, fit) } else { look_page(a, fit) };
        Frame { mark: ("LT", rgb("#ff8a3d"), rgb("#b04fc8")), name: "Hearth Lights", sub: "Every RGB light in the PC · OpenRGB".into(), pages: names(a), page: page(a), left, right, hints, toast: a.look_tv.toast, said: String::new() }
    })
}
