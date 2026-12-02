//! Hearth Studio's controller view (the approved board docs/mockups/controller-views/26-studio.png, checklist
//! docs/mockups/checklists/controller-views.md): Scenes, Sound, Go live and Settings, drawn with the shared kit
//! (hearth_oss_kit_a::tv). Switch scenes (A), each sound's level (◀ ▶) and mute (A), go live, record, pause, save the
//! last 30 s (Y), stop (X), the virtual camera, Studio mode and the transition. ☰ then Y still goes to the next
//! scene. It switches on by itself when a controller is used and back with the mouse, touch or keys.

use crate::{App, Msg};
use hearth_oss_kit_a::pad::Button as P;
use hearth_oss_kit_a::tv::{self, Did, Fit, Frame};
use hearth_oss_kit_a::{rgb, E};
use hearth_ui::ui::tb;
use iced::widget::{column, container, image, row, Column, Space};
use iced::{Length, Task};

const NAMES: [&str; 4] = ["Scenes", "Sound", "Go live", "Settings"];
const LIVE: [&str; 5] = ["Go live", "Record", "Pause the recording", "Save the last 30 s", "Virtual camera"];

fn rows(a: &App) -> usize {
    match a.tv_page {
        0 => a.scenes.len(),
        1 => a.audio.len(),
        2 => LIVE.len(),
        _ => 2,
    }
}

pub fn press(a: &mut App, b: P) -> Task<Msg> {
    // ☰ then Y within a moment: the next scene (as before the controller view)
    match b {
        P::Menu => a.menu_at = Some(std::time::Instant::now()),
        P::Y if a.menu_at.map(|t| t.elapsed().as_millis() < 1500).unwrap_or(false) => {
            a.menu_at = None;
            if let Some(i) = a.scenes.iter().position(|x| *x == a.scene) {
                let next = a.scenes[(i + 1) % a.scenes.len()].clone();
                return crate::update(a, Msg::Scene(next));
            }
        }
        _ => {}
    }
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
        Did::Close => crate::update(a, Msg::Quit),
        Did::Moved => hearth_ui::follow::follow(),
        Did::Press(b) => act(a, b),
    };
    Task::batch([first, r])
}

fn act(a: &mut App, b: P) -> Task<Msg> {
    let f = a.look.focus;
    let next = b != P::Left;
    match (a.tv_page, b) {
        (_, P::Y) => crate::update(a, Msg::Replay),
        (_, P::X) => {
            if a.stream.active {
                crate::update(a, Msg::Stream)
            } else if a.record.active {
                crate::update(a, Msg::Record)
            } else {
                Task::none()
            }
        }
        (0, P::A) => match a.scenes.get(f).cloned() {
            Some(s) => crate::update(a, Msg::Scene(s)),
            None => Task::none(),
        },
        (1, P::A) => match a.audio.get(f).map(|x| (x.name.clone(), x.muted)) {
            Some((n, m)) => crate::update(a, Msg::Mute(n, !m)),
            None => Task::none(),
        },
        (1, P::Left | P::Right) => match a.audio.get(f).map(|x| (x.name.clone(), x.db)) {
            Some((n, db)) => crate::update(a, Msg::Volume(n, (db as f32 + if next { 3.0 } else { -3.0 }).clamp(-60.0, 0.0))),
            None => Task::none(),
        },
        (2, P::A) => match f {
            0 => crate::update(a, Msg::Stream),
            1 => crate::update(a, Msg::Record),
            2 => crate::update(a, Msg::Pause),
            3 => crate::update(a, Msg::Replay),
            _ => crate::update(a, Msg::VirtualCam),
        },
        (3, P::A | P::Left | P::Right) if f == 0 => crate::update(a, Msg::StudioMode),
        (3, P::A | P::Left | P::Right) => {
            let i = a.transitions.iter().position(|t| *t == a.transition).unwrap_or(0);
            match a.transitions.get(tv::turn(i, a.transitions.len(), next)).cloned() {
                Some(t) => crate::update(a, Msg::Transition(t)),
                None => Task::none(),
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

fn viewers<'a>(a: &'a App, fit: Fit) -> E<'a, Msg> {
    let p = a.p;
    let h = if fit.compact { 200.0 } else { 330.0 };
    let pic: E<'a, Msg> = match &a.shot {
        Some(hd) => container(image(hd.clone()).content_fit(iced::ContentFit::Contain).width(Length::Fill).height(Length::Fixed(h))).height(Length::Fixed(h)).clip(true).into(),
        None => container(Space::new()).width(Length::Fill).height(Length::Fixed(h)).style(hearth_ui::ui::boxed(iced::Color::BLACK, p.r(10.0), None)).into(),
    };
    let state = if a.stream.active {
        format!("● LIVE {}", a.stream.timecode.split('.').next().unwrap_or(""))
    } else if a.record.active {
        format!("● REC {}", a.record.timecode.split('.').next().unwrap_or(""))
    } else {
        "Not live".to_string()
    };
    let col = if a.stream.active || a.record.active { hearth_oss_kit_a::RED } else { p.muted };
    tv::tile(&p, fit, true, column![row![tv::label(&p, fit, "What viewers see"), hearth_oss_kit_a::fill(), tb(state, fit.s(15.0), col)].align_y(iced::Center), pic].spacing(10.0))
}

fn sound<'a>(a: &'a App, fit: Fit, sel: bool) -> E<'a, Msg> {
    let p = a.p;
    let mut c = Column::new().spacing(6.0).push(tv::label(&p, fit, "Sound"));
    for (i, x) in a.audio.iter().enumerate() {
        let v = if x.muted { "muted".to_string() } else { format!("{:.0} dB", x.db) };
        c = c.push(tv::line(&p, fit, sel && a.look.focus == i, x.name.clone(), row![tv::meter::<Msg>(&p, if x.muted { 0.0 } else { x.level }), tv::choice::<Msg>(&p, fit, v)].spacing(12.0).width(Length::Fixed(300.0)).align_y(iced::Center)));
    }
    c.into()
}

fn page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let f = a.look.focus;
    match a.tv_page {
        1 => (tv::list(Column::new().push(sound(a, fit, true))), Some(tv::tiles(vec![viewers(a, fit)])), vec![("◀ ▶", "Level"), ("A", "Mute"), ("Y", "Save last 30 s")]),
        2 => {
            let mut c = Column::new().push(tv::label(&p, fit, "Go live and record"));
            let vals = [a.stream.active, a.record.active, a.record.paused, a.replay, a.vcam];
            for (i, w) in LIVE.iter().enumerate() {
                c = c.push(tv::line(&p, fit, f == i, *w, if i == 3 { tv::value(&p, fit, if a.replay { "A saves it" } else { "Replay buffer off" }) } else { tv::on_off::<Msg>(&p, vals[i]) }));
            }
            (tv::list(c), Some(tv::tiles(vec![viewers(a, fit)])), vec![("A", "On / off"), ("Y", "Save last 30 s"), ("X", "Stop")])
        }
        3 => {
            let c = Column::new()
                .push(tv::label(&p, fit, "Settings"))
                .push(tv::line(&p, fit, f == 0, "Studio mode", tv::on_off::<Msg>(&p, a.studio_mode)))
                .push(tv::line(&p, fit, f == 1, "Transition", tv::choice(&p, fit, a.transition.clone())));
            (tv::list(c), Some(tv::tiles(vec![viewers(a, fit)])), vec![("A", "Change"), ("◀ ▶", "Change")])
        }
        _ => {
            let mut c = Column::new().push(tv::label(&p, fit, "Scenes"));
            for (i, s) in a.scenes.iter().enumerate() {
                c = c.push(tv::line(&p, fit, f == i, s.clone(), tv::value(&p, fit, if *s == a.scene { "On air" } else { "" })));
            }
            if a.scenes.is_empty() {
                c = c.push(tv::words(&p, fit, if a.up { "No scenes yet." } else { "OBS isn't running." }));
            }
            // board 26: what viewers see on the left (a lit tile), the scenes and the sound on the right
            let right = tv::tiles(vec![tv::tile(&p, fit, false, c.spacing(8.0)), tv::tile(&p, fit, false, sound(a, fit, false))]);
            (tv::list(Column::new().push(viewers(a, fit))), Some(right), vec![("A", "Switch scene"), ("Y", "Save last 30 s"), ("X", "Stop")])
        }
    }
}

pub fn view(a: &App) -> E<'_, Msg> {
    let p = a.p;
    tv::view(p, move |fit| {
        let (left, right, hints) = page(a, fit);
        Frame { mark: ("ST", rgb("#ff6b6b"), rgb("#b03a5a")), name: "Hearth Studio", sub: "Streaming and recording · OBS underneath".into(), pages: tv::names(&NAMES), page: a.tv_page, left, right, hints, toast: a.look.toast, said: a.said.clone() }
    })
}
