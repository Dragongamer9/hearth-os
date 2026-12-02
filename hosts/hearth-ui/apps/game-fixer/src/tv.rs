//! Hearth Game Fixer's controller view (the approved board docs/mockups/controller-views/09-game-fixer.png,
//! checklist docs/mockups/checklists/controller-views.md): Games, Fixes, Logs and Settings, drawn with the shared kit
//! (hearth_oss_kit_a::tv). Play a game, turn each fix on or off, read and send its logs, change what it runs with. It
//! switches on by itself when a controller is used and back with the mouse, touch or keys.

use crate::{graphics_of, lutris, overlay_of, screen_of, App, Msg};
use hearth_oss_kit_a::pad::Button as P;
use hearth_oss_kit_a::tv::{self, Did, Fit, Frame};
use hearth_oss_kit_a::{rgb, E};
use hearth_ui::ui::t;
use iced::widget::{column, Column};
use iced::Task;

const NAMES: [&str; 4] = ["Games", "Fixes", "Logs", "Settings"];
const GRAPHICS: [&str; 3] = ["DXVK", "OpenGL", "WineD3D"];
const SCREEN: [&str; 3] = ["Window", "Full screen", "Gamescope"];
const OVERLAY: [&str; 3] = ["Off", "FPS", "Full"];

fn fixes(a: &App) -> Vec<(lutris::Fix, bool)> {
    match a.game() {
        Some(g) => lutris::fixes_of(g).into_iter().map(|f| {
            let on = lutris::fix_on(g, &f);
            (f, on)
        }).collect(),
        None => Vec::new(),
    }
}

fn rows(a: &App) -> usize {
    match a.tv_page {
        0 => a.games.len(),
        1 => fixes(a).len(),
        2 => 2,
        _ => 4,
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
        Did::Close => crate::update(a, Msg::WClose),
        Did::Moved => {
            // the game the controller is on is picked (its fixes show on the right)
            let pick = if a.tv_page == 0 { a.games.get(a.look.focus).map(|g| g.slug.clone()) } else { None };
            let t = pick.map(|s| crate::update(a, Msg::Pick(s))).unwrap_or(Task::none());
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
        (0, P::A) => crate::update(a, Msg::Play),
        (1, P::A | P::Left | P::Right) => match fixes(a).get(f).cloned() {
            Some((fx, on)) => crate::update(a, Msg::Fix(fx.id, !on)),
            None => Task::none(),
        },
        (1, P::Menu) | (0, P::Menu) => crate::update(a, Msg::Play),
        (_, P::X) if a.tv_page != 2 => {
            a.tv_page = 2;
            a.look.focus = 0;
            Task::none()
        }
        (2, P::A | P::Left | P::Right) if f == 0 => crate::update(a, Msg::LogTab(if a.log_tab == 0 { 1 } else { 0 })),
        (2, P::A) => crate::update(a, Msg::SendLogs),
        (2, P::X) => crate::update(a, Msg::CopyLog),
        (_, P::Y) if a.tv_page != 3 => {
            a.tv_page = 3;
            a.look.focus = 0;
            Task::none()
        }
        (3, P::A | P::Left | P::Right) => {
            let Some(g) = a.game().cloned() else { return Task::none() };
            match f {
                0 => {
                    let cur = g.runs_with();
                    let i = a.wines.iter().position(|w| lutris::pretty(w) == cur).unwrap_or(0);
                    match a.wines.get(tv::turn(i, a.wines.len(), next)).cloned() {
                        Some(w) => crate::update(a, Msg::RunsWith(w)),
                        None => Task::none(),
                    }
                }
                1 => crate::update(a, Msg::Graphics(tv::turn(graphics_of(&g) as usize, 3, next) as u8)),
                2 => crate::update(a, Msg::Screen(tv::turn(screen_of(&g) as usize, 3, next) as u8)),
                _ => crate::update(a, Msg::Overlay(tv::turn(overlay_of(&g) as usize, 3, next) as u8)),
            }
        }
        (_, P::B) => {
            a.tv_page = 0;
            a.look.focus = a.games.iter().position(|g| Some(g.slug.as_str()) == a.game().map(|x| x.slug.as_str())).unwrap_or(0);
            hearth_ui::follow::follow()
        }
        _ => Task::none(),
    }
}

type Parts<'a> = (E<'a, Msg>, Option<E<'a, Msg>>, Vec<(&'static str, &'static str)>);

fn fixes_tile<'a>(a: &'a App, fit: Fit, sel: Option<usize>) -> E<'a, Msg> {
    let p = a.p;
    let name = a.game().map(|g| g.name.clone()).unwrap_or_default();
    let mut c = Column::new().spacing(6.0).push(tv::label(&p, fit, &format!("{name} · fixes")));
    let fx = fixes(a);
    for (i, (f, on)) in fx.iter().enumerate() {
        c = c.push(tv::line2(&p, fit, sel == Some(i), f.name.clone(), f.about.clone(), tv::on_off::<Msg>(&p, *on)));
    }
    if fx.is_empty() {
        c = c.push(tv::words(&p, fit, "No fixes for it: it runs as it is."));
    }
    c.into()
}

fn games_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let mut c = Column::new().push(tv::label(&p, fit, "Games"));
    for (i, g) in a.games.iter().enumerate() {
        let playing = a.running.as_deref() == Some(g.slug.as_str());
        c = c.push(tv::line2(&p, fit, a.look.focus == i, g.name.clone(), format!("{} · {:.0} h played", g.runs_with(), g.playtime), tv::value(&p, fit, if playing { "Playing" } else { "" })));
    }
    if a.games.is_empty() {
        c = c.push(tv::words(&p, fit, if a.loading { "Looking for your games…" } else { "No games in Lutris yet." }));
    }
    let right = tv::tiles(vec![tv::tile(&p, fit, true, column![fixes_tile(a, fit, None), tv::buttons(&p, fit, &[("A", "Play"), ("X", "Logs")], Some(0))].spacing(10.0))]);
    (tv::list(c), Some(right), vec![("A", "Play / on-off"), ("X", "Logs"), ("Y", "Settings")])
}

fn fixes_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let left = tv::list(Column::new().push(fixes_tile(a, fit, Some(a.look.focus))));
    let right = tv::tiles(vec![tv::tile(&p, fit, false, column![tv::label(&p, fit, "Each fix"), tv::words(&p, fit, "Turned off and back on whenever you like; Hearth keeps your own changes."), tv::button(&p, fit, "☰", "Play", false)].spacing(10.0))]);
    (left, Some(right), vec![("A", "On / off"), ("X", "Logs"), ("Y", "Settings")])
}

fn logs_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let f = a.look.focus;
    let which = if a.log_tab == 0 { "The game's last start" } else { "Lutris' own" };
    let c = Column::new()
        .push(tv::line(&p, fit, f == 0, "The log", tv::choice(&p, fit, which)))
        .push(tv::line(&p, fit, f == 1, "Send these logs to Hearth", tv::value(&p, fit, "A")));
    let log = a.logs.get(a.log_tab as usize).cloned().unwrap_or_default();
    let tail: Vec<&str> = log.lines().rev().take(if fit.compact { 12 } else { 20 }).collect::<Vec<_>>().into_iter().rev().collect();
    let right = tv::tiles(vec![tv::tile(&p, fit, false, column![tv::label(&p, fit, "Its last lines"), t(if tail.is_empty() { "Nothing yet: play it once.".to_string() } else { tail.join("\n") }, fit.s(13.0), p.muted)].spacing(8.0))]);
    (tv::list(c), Some(right), vec![("A", "Send"), ("X", "Copy"), ("◀ ▶", "Which log")])
}

fn settings_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let f = a.look.focus;
    let Some(g) = a.game() else { return (tv::list(Column::new().push(tv::words(&p, fit, "Pick a game first."))), None, vec![]) };
    let c = Column::new()
        .push(tv::label(&p, fit, &format!("{}'s settings", g.name)))
        .push(tv::line(&p, fit, f == 0, "Runs with", tv::choice(&p, fit, g.runs_with())))
        .push(tv::line(&p, fit, f == 1, "Graphics", tv::choice(&p, fit, GRAPHICS[(graphics_of(g) as usize).min(2)])))
        .push(tv::line(&p, fit, f == 2, "Screen", tv::choice(&p, fit, SCREEN[(screen_of(g) as usize).min(2)])))
        .push(tv::line(&p, fit, f == 3, "Overlay in this game", tv::choice(&p, fit, OVERLAY[(overlay_of(g) as usize).min(2)])));
    (tv::list(c), None, vec![("A", "Change"), ("◀ ▶", "Change")])
}

pub fn view(a: &App) -> E<'_, Msg> {
    let p = a.p;
    tv::view(p, move |fit| {
        let (left, right, hints) = match a.tv_page {
            1 => fixes_page(a, fit),
            2 => logs_page(a, fit),
            3 => settings_page(a, fit),
            _ => games_page(a, fit),
        };
        Frame { mark: ("GF", rgb("#f0b45e"), rgb("#b06a1e")), name: "Hearth Game Fixer", sub: "Any Windows game, with the community's fixes · Lutris".into(), pages: tv::names(&NAMES), page: a.tv_page, left, right, hints, toast: a.look.toast, said: a.said.clone() }
    })
}
