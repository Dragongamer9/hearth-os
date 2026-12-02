//! Hearth 3D's controller view (the approved board docs/mockups/controller-views/15-hearth-3d.png, checklist
//! docs/mockups/checklists/controller-views.md): Model, Scene, Materials and Render, drawn with the shared kit
//! (hearth_oss_kit_a::tv). Orbit with the right stick, pick an object (A), move, turn and size it with ◀ ▶, hide it,
//! colour it, render (Y). It switches on by itself when a controller is used and back with the mouse, touch or keys.

use crate::{App, Msg, SWATCHES};
use hearth_oss_kit_a::pad::Button as P;
use hearth_oss_kit_a::tv::{self, Did, Fit, Frame};
use hearth_oss_kit_a::{rgb, E};
use hearth_ui::ui::t;
use iced::widget::{column, container, row, Column, Space};
use iced::{Color, Length, Task};

const NAMES: [&str; 4] = ["Model", "Scene", "Materials", "Render"];
/// The picked object's rows on Model: what ◀ ▶ changes.
const GRABS: [&str; 3] = ["Move", "Turn", "Size"];

fn rows(a: &App) -> usize {
    let n = a.scene.objects.len();
    match a.tv_page {
        0 => n + GRABS.len(),
        1 => n,
        2 => SWATCHES.len(),
        _ => 1,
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
    // the right stick turns the view round, on every page
    let orbit = match b {
        P::RsLeft => Some((-60.0, 0.0)),
        P::RsRight => Some((60.0, 0.0)),
        P::RsUp => Some((0.0, -40.0)),
        P::RsDown => Some((0.0, 40.0)),
        _ => None,
    };
    if let Some((dx, dy)) = orbit {
        return Task::batch([first, crate::update_all(a, Msg::View(crate::view3d::VEvent::Orbit(dx, dy)))]);
    }
    let n = rows(a);
    let r = match tv::press(&mut a.look, b, a.tv_page, NAMES.len(), n) {
        Did::Page(i) => {
            a.tv_page = i;
            Task::none()
        }
        Did::Close => crate::update_all(a, Msg::WClose),
        Did::Moved => hearth_ui::follow::follow(),
        Did::Press(b) => act(a, b),
    };
    Task::batch([first, r])
}

fn act(a: &mut App, b: P) -> Task<Msg> {
    let f = a.look.focus;
    let n = a.scene.objects.len();
    let next = b != P::Left;
    match (a.tv_page, b) {
        (0 | 1, P::A) if f < n => {
            let name = a.scene.objects[f].name.clone();
            crate::update_all(a, Msg::Pick(name))
        }
        (0, P::Left | P::Right) if f >= n => {
            // the picked object: along X, round Z by 15°, 10 % bigger or smaller
            let Some(o) = a.picked_obj().cloned() else { return Task::none() };
            let (r, c, v) = match f - n {
                0 => (0, 0, o.loc[0] + if next { 0.1 } else { -0.1 }),
                1 => (1, 2, o.rot[2] + if next { 15.0 } else { -15.0 }),
                _ => {
                    let k = if next { 1.1 } else { 1.0 / 1.1 };
                    // all three sizes together
                    let t1 = set(a, 2, 0, o.scale[0] * k);
                    let t2 = set(a, 2, 1, o.scale[1] * k);
                    return Task::batch([t1, t2, set(a, 2, 2, o.scale[2] * k)]);
                }
            };
            set(a, r, c, v)
        }
        (1, P::X) if f < n => {
            let name = a.scene.objects[f].name.clone();
            crate::update_all(a, Msg::Hide(name))
        }
        (2, P::A | P::Left | P::Right) => crate::update_all(a, Msg::Colour(f.min(SWATCHES.len() - 1))),
        (_, P::Y) | (3, P::A) => crate::update_all(a, Msg::Render),
        (_, P::X) if a.tv_page != 1 => crate::update_all(a, Msg::Save),
        (_, P::Menu) => crate::update_all(a, Msg::Undo),
        (_, P::B) => {
            a.tv_page = 0;
            a.look.focus = 0;
            Task::none()
        }
        _ => Task::none(),
    }
}

/// A move, turn or size as the X / Y / Z field would take it, then kept (Blender changes it).
fn set(a: &mut App, r: usize, c: usize, v: f32) -> Task<Msg> {
    let s = format!("{}", (v * 100.0).round() / 100.0);
    let _ = crate::update_all(a, Msg::Field(r, c, s));
    crate::update_all(a, Msg::Commit(r, c))
}

type Parts<'a> = (E<'a, Msg>, Option<E<'a, Msg>>, Vec<(&'static str, &'static str)>);

fn view_tile<'a>(a: &'a App, fit: Fit) -> E<'a, Msg> {
    let p = a.p;
    let h = if fit.compact { 380.0 } else { 640.0 };
    tv::tile(&p, fit, false, column![tv::label(&p, fit, "View · orbit with the right stick"), container(crate::viewport(a)).height(Length::Fixed(h)).width(Length::Fill).clip(true)].spacing(10.0))
}

fn objects<'a>(a: &'a App, fit: Fit, sel: bool) -> Column<'a, Msg> {
    let p = a.p;
    let mut c = Column::new().push(tv::label(&p, fit, "Scene"));
    for (i, o) in a.scene.objects.iter().enumerate() {
        let picked = a.picked.iter().any(|x| *x == o.name);
        let state = if o.hidden { "hidden" } else if picked { "picked" } else { "" };
        c = c.push(tv::line2(&p, fit, sel && a.look.focus == i, o.name.clone(), o.kind.to_lowercase(), tv::value(&p, fit, state)));
    }
    c
}

fn model_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let n = a.scene.objects.len();
    // right (board 15): the scene in its own tile (its list scrolls), then the picked object's tile: Move, Turn and
    // Size with the stick that does it, Pick and Render
    let rows_shown = if fit.compact { 4.0 } else { 6.0 };
    let scene = tv::tile(&p, fit, false, iced::widget::scrollable(objects(a, fit, true).spacing(8.0)).height(Length::Fixed(rows_shown * (if fit.compact { 60.0 } else { 66.0 }) + 30.0)));
    let mut tiles = vec![scene];
    if let Some(o) = a.picked_obj() {
        let sticks = ["LS", "LT + LS", "RT + LS"];
        let vals = [format!("{:.2}, {:.2}, {:.2}", o.loc[0], o.loc[1], o.loc[2]), format!("{:.0}°", o.rot[2]), format!("{:.2}", o.scale[0])];
        let mut c = Column::new().spacing(8.0).push(tv::label(&p, fit, &o.name));
        for (j, g) in GRABS.iter().enumerate() {
            c = c.push(tv::line(&p, fit, a.look.focus == n + j, *g, row![t(vals[j].clone(), fit.s(13.0), p.muted), tv::value(&p, fit, sticks[j])].spacing(14.0).align_y(iced::Center)));
        }
        c = c.push(tv::buttons(&p, fit, &[("A", "Pick"), ("Y", "Render")], Some(1)));
        tiles.push(tv::tile(&p, fit, false, c));
    }
    (view_tile(a, fit), Some(tv::tiles(tiles)), vec![("A", "Pick"), ("RS", "Orbit"), ("Y", "Render")])
}

fn scene_page(a: &App, fit: Fit) -> Parts<'_> {
    (tv::list(objects(a, fit, true)), Some(tv::tiles(vec![view_tile(a, fit)])), vec![("A", "Pick"), ("X", "Hide / show"), ("RS", "Orbit")])
}

fn materials_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let mut c = Column::new().push(tv::label(&p, fit, &format!("Colour of {}", a.picked_obj().map(|o| o.name.clone()).unwrap_or_else(|| "the picked object".into()))));
    for (i, s) in SWATCHES.iter().enumerate() {
        let sw: E<'_, Msg> = container(Space::new()).width(Length::Fixed(28.0)).height(Length::Fixed(28.0)).style(hearth_ui::ui::boxed(Color::from_rgb(s[0], s[1], s[2]), 7.0, Some((Color::WHITE, 1.0)))).into();
        c = c.push(tv::item(&p, fit, a.look.focus == i, row![sw, t(format!("Colour {}", i + 1), fit.s(19.0), p.text)].spacing(14.0).align_y(iced::Center)));
    }
    (tv::list(c), Some(tv::tiles(vec![view_tile(a, fit)])), vec![("A", "Use it"), ("RS", "Orbit")])
}

fn render_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let left = tv::list(Column::new().push(tv::tile(&p, fit, true, column![tv::label(&p, fit, "Render"), tv::words(&p, fit, if a.busy { "Blender is rendering…" } else { "A picture of the camera's view, with Blender" }), tv::button(&p, fit, "A", "Render", a.look.focus == 0), tv::words(&p, fit, "X saves the .blend · ☰ undoes the last change")].spacing(10.0))));
    (left, Some(tv::tiles(vec![view_tile(a, fit)])), vec![("A", "Render"), ("X", "Save")])
}

pub fn view(a: &App) -> E<'_, Msg> {
    let p = a.p;
    tv::view(p, move |fit| {
        let (left, right, hints) = match a.tv_page {
            1 => scene_page(a, fit),
            2 => materials_page(a, fit),
            3 => render_page(a, fit),
            _ => model_page(a, fit),
        };
        let file = a.file.as_ref().and_then(|f| f.file_name()).map(|f| f.to_string_lossy().to_string()).unwrap_or_else(|| "A new scene".into());
        Frame { mark: ("3D", rgb("#ff9a4d"), rgb("#5a7fb0")), name: "Hearth 3D", sub: format!("{file} · Blender underneath"), pages: tv::names(&NAMES), page: a.tv_page, left, right, hints, toast: a.look.toast, said: a.said.clone() }
    })
}
