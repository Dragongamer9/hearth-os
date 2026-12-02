//! Retro to Steam's controller view (the approved board docs/mockups/controller-views/22-retro-to-steam.png,
//! checklist docs/mockups/checklists/controller-views.md): Games, Art, Consoles and Settings, drawn with the shared
//! kit (hearth_oss_kit_a::tv). Pick a game and its art (◀ ▶ steps through the pictures found), add the new ones to
//! Steam (A, with the app's own "close Steam first?" answered with A), see what would be added (Y), the consoles to
//! include, the Steam user. It switches on by itself when a controller is used and back with the mouse, touch or keys.

use crate::art::Kind;
use crate::{rom, App, Dlg, Msg};
use hearth_oss_kit_a::pad::Button as P;
use hearth_oss_kit_a::tv::{self, Did, Fit, Frame};
use hearth_oss_kit_a::{rgb, E};
use iced::widget::{column, Column, Row};
use iced::{Length, Task};

const NAMES: [&str; 4] = ["Games", "Art", "Consoles", "Settings"];
/// The art the board shows for the game picked: cover, hero, logo (and the rest on Art).
const SHOWN: [Kind; 3] = [Kind::Grid, Kind::Hero, Kind::Logo];

fn rows(a: &App) -> usize {
    match a.tv_page {
        0 => a.shown_games().len(),
        1 => Kind::ALL.len(),
        2 => a.shelves.len(),
        _ => 2,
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
    // its own questions: A says yes (or OK), B closes
    if let Some(d) = a.dlg.clone() {
        let r = match (d, b) {
            (Dlg::CloseSteam(remove), P::A) => crate::update(a, Msg::Go(remove)),
            (Dlg::Users, P::Up | P::Down) => {
                let n = a.users.len();
                let i = a.users.iter().position(|u| u.id == a.user).unwrap_or(0);
                match a.users.get(tv::turn(i, n, b == P::Down)).map(|u| u.id.clone()) {
                    Some(u) => crate::update(a, Msg::User(u)),
                    None => Task::none(),
                }
            }
            (_, P::A | P::B) => crate::update(a, Msg::Close),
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
        Did::Close => crate::update(a, Msg::Quit),
        Did::Moved => {
            let t = if a.tv_page == 0 {
                match a.shown_games().get(a.look.focus).map(|g| rom(g)) {
                    Some(r) => crate::update(a, Msg::Pick(r)),
                    None => Task::none(),
                }
            } else {
                Task::none()
            };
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
        (0, P::A) => crate::update(a, Msg::Add),
        (_, P::Y) => crate::update(a, Msg::Preview),
        (0, P::Left | P::Right) => {
            // the cover: the next picture found
            let r = a.picked.clone();
            crate::update(a, Msg::Cycle(r, Kind::Grid, if next { 1 } else { -1 }))
        }
        (1, P::Left | P::Right | P::A) => {
            let r = a.picked.clone();
            crate::update(a, Msg::Cycle(r, Kind::ALL[f.min(Kind::ALL.len() - 1)], if next { 1 } else { -1 }))
        }
        (2, P::A) => match a.shelves.get(f).map(|s| s.0.id) {
            Some(id) => crate::update(a, Msg::ToggleConsole(id)),
            None => Task::none(),
        },
        (2, P::Right) => crate::update(a, Msg::Console(f)),
        (3, P::A) if f == 0 => crate::update(a, Msg::Open(Dlg::Users)),
        (3, P::A | P::Left | P::Right) => {
            let on = a.picked_game().map(|g| a.shelf_of(g)).unwrap_or(true);
            crate::update(a, Msg::Shelf(!on))
        }
        (_, P::X) => crate::update(a, Msg::Remove),
        (_, P::B) => {
            a.tv_page = 0;
            a.look.focus = 0;
            Task::none()
        }
        _ => Task::none(),
    }
}

type Parts<'a> = (E<'a, Msg>, Option<E<'a, Msg>>, Vec<(&'static str, &'static str)>);

fn art_tile<'a>(a: &'a App, fit: Fit) -> E<'a, Msg> {
    let p = a.p;
    let Some(g) = a.picked_game() else { return tv::tile(&p, fit, false, tv::words(&p, fit, "Pick a game.")) };
    let h = if fit.compact { 120.0 } else { 170.0 };
    let mut r = Row::new().spacing(10.0);
    for k in SHOWN {
        r = r.push(column![crate::view::art_box(a, g, k, Length::Fill, h, None, 12.0, false), tv::words(&p, fit, match k {
            Kind::Grid => "Cover",
            Kind::Hero => "Hero",
            _ => "Logo",
        })]
        .spacing(6.0)
        .width(Length::FillPortion(1)));
    }
    let in_steam = a.in_steam(g);
    tv::tile(&p, fit, true, column![
        tv::label(&p, fit, &a.name_of(g)),
        r,
        tv::buttons(&p, fit, &[("A", if in_steam { "In Steam" } else { "Add to Steam" }), ("Y", "What it adds")], Some(0)),
        tv::words(&p, fit, "◀ ▶ the next cover · A adds every new game here · X takes them out"),
    ]
    .spacing(10.0))
}

fn games_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let (all, _, new, _) = a.counts();
    let mut c = Column::new().push(tv::label(&p, fit, &format!("{all} games found · {new} not in Steam yet")));
    for (i, g) in a.shown_games().iter().enumerate() {
        c = c.push(tv::line2(&p, fit, a.look.focus == i, a.name_of(g), format!("{} · {}", g.system, g.year), tv::value(&p, fit, if a.in_steam(g) { "In Steam" } else { "New" })));
    }
    (tv::list(c), Some(tv::tiles(vec![art_tile(a, fit)])), vec![("A", "Add"), ("Y", "Add all"), ("◀ ▶", "Art")])
}

fn art_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let mut c = Column::new().push(tv::label(&p, fit, "Its art"));
    if let Some(g) = a.picked_game() {
        for (i, k) in Kind::ALL.iter().enumerate() {
            let n = a.cands(g, *k).len();
            let at = a.pick_of(g, *k) + 1;
            c = c.push(tv::line(&p, fit, a.look.focus == i, k.label(), tv::choice(&p, fit, if n == 0 { "none found".to_string() } else { format!("{at} of {n}") })));
        }
    }
    (tv::list(c), Some(tv::tiles(vec![art_tile(a, fit)])), vec![("◀ ▶", "Next picture")])
}

fn consoles_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let mut c = Column::new().push(tv::label(&p, fit, "Consoles"));
    for (i, (s, gs)) in a.shelves.iter().enumerate() {
        c = c.push(tv::line2(&p, fit, a.look.focus == i, s.name, format!("{} games", gs.len()), tv::on_off::<Msg>(&p, !a.off(s.id))));
    }
    (tv::list(c), None, vec![("A", "In or out"), ("▶", "Its games")])
}

fn settings_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let f = a.look.focus;
    let user = a.users.iter().find(|u| u.id == a.user).map(|u| u.name.clone()).unwrap_or_else(|| a.user.clone());
    let shelf = a.picked_game().map(|g| a.shelf_of(g)).unwrap_or(true);
    let c = Column::new()
        .push(tv::label(&p, fit, "Settings"))
        .push(tv::line(&p, fit, f == 0, "Steam user", tv::choice(&p, fit, user)))
        .push(tv::line(&p, fit, f == 1, "The game picked on Steam's Retro shelf", tv::on_off::<Msg>(&p, shelf)));
    (tv::list(c), None, vec![("A", "Change")])
}

pub fn view(a: &App) -> E<'_, Msg> {
    let p = a.p;
    tv::view(p, move |fit| {
        let (left, mut right, hints) = match a.tv_page {
            1 => art_page(a, fit),
            2 => consoles_page(a, fit),
            3 => settings_page(a, fit),
            _ => games_page(a, fit),
        };
        if let Some(d) = &a.dlg {
            let (h, w): (String, String) = match d {
                Dlg::CloseSteam(rm) => ("Close Steam first?".into(), format!("Steam has to be closed while its list of non-Steam games is written. A closes it, {} and opens it again; B cancels.", if *rm { "takes them out" } else { "adds them with their art" })),
                Dlg::Preview(s) => ("What it adds".into(), s.clone()),
                Dlg::Said(h, s) => (h.clone(), s.clone()),
                Dlg::Users => ("Steam user · Up / Down".into(), a.users.iter().map(|u| if u.id == a.user { format!("● {}", u.name) } else { u.name.clone() }).collect::<Vec<_>>().join("\n")),
                _ => ("".into(), "B closes it".into()),
            };
            right = Some(tv::tiles(vec![tv::tile(&p, fit, true, column![tv::label(&p, fit, &h), tv::words(&p, fit, w), tv::buttons(&p, fit, &[("A", "OK"), ("B", "Close")], Some(0))].spacing(10.0))]));
        }
        Frame { mark: ("RS", rgb("#9b8cf0"), rgb("#2a7fb8")), name: "Retro to Steam", sub: "Your emulator games in Steam, with art".into(), pages: tv::names(&NAMES), page: a.tv_page, left, right, hints, toast: a.look.toast, said: a.said.clone() }
    })
}
