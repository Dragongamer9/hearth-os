//! Hearth Overlay's controller view (the approved board docs/mockups/controller-views/23-overlay.png, checklist
//! docs/mockups/checklists/controller-views.md): What shows, Where, Look, Limit and Keys, drawn with the shared kit
//! (hearth_oss_kit_a::tv). Each number on or off, where it sits, its size and see-through, the frame-rate limit, the
//! key that shows it; X for one game, Y to place it in a game. It switches on by itself when a controller is used and
//! back with the mouse, touch or keys.

use crate::{conf, env_file, App, Msg, KEYS, LIMITS, PLACES, SHOWS, START};
use hearth_oss_kit_a::pad::Button as P;
use hearth_oss_kit_a::tv::{self, Did, Fit, Frame};
use hearth_oss_kit_a::{rgb, E};
use hearth_ui::ui::tb;
use iced::widget::{column, container, Column};
use iced::Task;

const NAMES: [&str; 5] = ["What shows", "Where", "Look", "Limit", "Keys"];

fn places() -> Vec<usize> {
    (0..PLACES.len()).filter(|i| !PLACES[*i].0.is_empty()).collect()
}

fn rows(a: &App) -> usize {
    match a.tv_page {
        0 => 2 + SHOWS.len(),
        1 => places().len(),
        2 => 3,
        3 => LIMITS.len() + 1,
        _ => KEYS.len(),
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
        Did::Moved => hearth_ui::follow::follow(),
        Did::Press(b) => act(a, b),
    };
    Task::batch([first, r])
}

fn act(a: &mut App, b: P) -> Task<Msg> {
    let f = a.look.focus;
    let next = b != P::Left;
    match (a.tv_page, b) {
        (_, P::Y) => crate::update(a, Msg::PlaceInGame),
        (_, P::X) => {
            // all games, then each game with its own
            let mut tabs: Vec<Option<String>> = vec![None];
            tabs.extend(a.files.iter().cloned().map(Some));
            let i = tabs.iter().position(|t| *t == a.tab).unwrap_or(0);
            let to = tabs[tv::turn(i, tabs.len(), true)].clone();
            crate::update(a, Msg::Tab(to))
        }
        (0, P::A | P::Left | P::Right) if f == 0 => crate::update(a, Msg::OnOff),
        (0, P::A | P::Left | P::Right) if f == 1 => {
            let i = a.which_start().unwrap_or(0);
            crate::update(a, Msg::Start(tv::turn(i, 5, next)))
        }
        (0, P::A | P::Left | P::Right) => crate::update(a, Msg::Show((f - 2).min(SHOWS.len() - 1))),
        (1, P::A) => match places().get(f) {
            Some(i) => crate::update(a, Msg::Place(*i)),
            None => Task::none(),
        },
        (2, P::Left | P::Right | P::A) => match f {
            0 => {
                let t = crate::update(a, Msg::Size((a.size + if next { 1.0 } else { -1.0 }).clamp(8.0, 40.0)));
                Task::batch([t, crate::update(a, Msg::Saved)])
            }
            1 => {
                let t = crate::update(a, Msg::See((a.see + if next { 10.0 } else { -10.0 }).clamp(0.0, 100.0)));
                Task::batch([t, crate::update(a, Msg::Saved)])
            }
            _ => {
                let one = conf::on(&a.text, "horizontal");
                crate::update(a, Msg::OneLine(!one))
            }
        },
        (3, P::A) if f < LIMITS.len() => crate::update(a, Msg::Limit(LIMITS[f])),
        (3, P::A | P::Left | P::Right) => crate::update(a, Msg::Pacing),
        (4, P::A) => match KEYS.get(f) {
            Some((k, _)) => crate::update(a, Msg::Key(k)),
            None => Task::none(),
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

fn preview<'a>(a: &'a App, fit: Fit) -> E<'a, Msg> {
    let p = a.p;
    // what it would show, with numbers from a running game (as the keyboard-and-mouse view's own preview)
    let mut lines: Vec<&str> = Vec::new();
    let all = [
        (0, "60 FPS · 16.6 ms"),
        (2, "GPU 74% 71°C 140 W"),
        (3, "CPU 23% 64°C 4.2 GHz"),
        (4, "VRAM 5.1 GB · RAM 9.8 GB"),
        (8, "BAT 78% 14 W · 2:10 left"),
        (9, "21:04"),
    ];
    for (i, l) in all {
        if a.show_on(i) {
            lines.push(l);
        }
    }
    let box_ = container(tb(if lines.is_empty() { "Nothing shows".to_string() } else { lines.join("\n") }, fit.s(16.0), rgb("#9be36b"))).padding(14.0).style(hearth_ui::ui::boxed(iced::Color::from_rgba(0.0, 0.0, 0.0, 1.0 - a.see / 100.0 * 0.9), 8.0, None));
    let place = PLACES.iter().find(|x| Some(x.0.to_string()) == conf::get(&a.text, "position")).map(|x| x.1).unwrap_or("Top left");
    tv::tile(&p, fit, true, column![tv::label(&p, fit, "Preview"), box_, tv::words(&p, fit, format!("{place} · {:.0} pt · Y places it in a game", a.size))].spacing(10.0))
}

fn page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let f = a.look.focus;
    let scope = match &a.tab {
        Some(t) => a.name_of(t),
        None => "All games".into(),
    };
    let mut c = Column::new();
    let hints;
    match a.tv_page {
        0 => {
            let on = if a.tab.is_some() { !conf::on(&a.text, "no_display") } else { env_file().exists() };
            c = c.push(tv::label(&p, fit, &format!("What shows · {scope}")));
            c = c.push(tv::line(&p, fit, f == 0, "On", tv::on_off::<Msg>(&p, on)));
            c = c.push(tv::line(&p, fit, f == 1, "Start from", tv::choice(&p, fit, a.which_start().map(|i| START[i]).unwrap_or("My own…"))));
            for (i, (name, _)) in SHOWS.iter().enumerate() {
                c = c.push(tv::line(&p, fit, f == 2 + i, *name, tv::on_off::<Msg>(&p, a.show_on(i))));
            }
            hints = vec![("A", "On / off"), ("Y", "Preview in a game"), ("X", "For one game")];
        }
        1 => {
            let now = conf::get(&a.text, "position").unwrap_or_else(|| "top-left".into());
            c = c.push(tv::label(&p, fit, &format!("Where · {scope}")));
            for (j, i) in places().iter().enumerate() {
                c = c.push(tv::line(&p, fit, f == j, PLACES[*i].1, tv::value(&p, fit, if PLACES[*i].0 == now { "Here" } else { "" })));
            }
            hints = vec![("A", "Put it here"), ("Y", "Place in a game")];
        }
        2 => {
            c = c.push(tv::label(&p, fit, &format!("Look · {scope}")))
                .push(tv::line(&p, fit, f == 0, "Size", tv::choice(&p, fit, format!("{:.0} pt", a.size))))
                .push(tv::line(&p, fit, f == 1, "See-through", tv::choice(&p, fit, format!("{:.0}%", a.see))))
                .push(tv::line(&p, fit, f == 2, "On one line", tv::on_off::<Msg>(&p, conf::on(&a.text, "horizontal"))));
            hints = vec![("◀ ▶", "Change")];
        }
        3 => {
            let lim = conf::get(&a.text, "fps_limit").and_then(|x| x.parse::<u32>().ok()).unwrap_or(0);
            c = c.push(tv::label(&p, fit, &format!("Frame-rate limit · {scope}")));
            for (i, v) in LIMITS.iter().enumerate() {
                c = c.push(tv::line(&p, fit, f == i, if *v == 0 { "No limit".to_string() } else { format!("{v} FPS") }, tv::value(&p, fit, if *v == lim { "In use" } else { "" })));
            }
            let early = conf::get(&a.text, "fps_limit_method").as_deref() == Some("early");
            c = c.push(tv::line(&p, fit, f == LIMITS.len(), "Smoother (less lag when off)", tv::on_off::<Msg>(&p, early)));
            hints = vec![("A", "Use it")];
        }
        _ => {
            let now = conf::get(&a.text, "toggle_hud").unwrap_or_else(|| "Shift_R+F12".into());
            c = c.push(tv::label(&p, fit, "The key that shows or hides it"));
            for (i, (k, w)) in KEYS.iter().enumerate() {
                c = c.push(tv::line(&p, fit, f == i, *w, tv::value(&p, fit, if *k == now { "In use" } else { "" })));
            }
            hints = vec![("A", "Use it")];
        }
    }
    (tv::list(c), Some(tv::tiles(vec![preview(a, fit)])), hints)
}

pub fn view(a: &App) -> E<'_, Msg> {
    let p = a.p;
    tv::view(p, move |fit| {
        let (left, right, hints) = page(a, fit);
        Frame { mark: ("OV", rgb("#9be36b"), rgb("#2a8f4e")), name: "Hearth Overlay", sub: "The numbers over your games".into(), pages: tv::names(&NAMES), page: a.tv_page, left, right, hints, toast: a.look.toast, said: a.said.clone() }
    })
}
