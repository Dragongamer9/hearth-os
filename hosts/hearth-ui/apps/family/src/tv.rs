//! Family and friends' controller view (the approved board docs/mockups/controller-views/27-family.png, checklist
//! docs/mockups/checklists/controller-views.md): Friends' PCs, Who can connect, Time limits and Settings, drawn with
//! the shared kit (hearth_oss_kit_a::tv). Connect to a friend's PC (A), disconnect (X), add one with a code (typed
//! with the on-screen keyboard), who can connect to this PC (asks or always), what they get, how long, removing
//! them, sharing on or off: Hearth Link's own calls (moonlight.*), the same as Settings › Gaming › Family and friends.
//! It switches on by itself when a controller is used and back with the mouse, touch or keys.

use crate::{gs, link, App, Mode, Msg};
use hearth_oss_kit_a::pad::Button as P;
use hearth_oss_kit_a::tv::{self, Did, Fit, Frame};
use hearth_oss_kit_a::{rgb, E};
use iced::widget::{column, text_input, Column};
use iced::Task;
use serde_json::{json, Value};

const NAMES: [&str; 4] = ["Friends' PCs", "Who can connect", "Time limits", "Settings"];
const LIMITS: [u64; 5] = [0, 30, 60, 120, 180];
/// The code field (Add with a code), so the on-screen keyboard types into it.
pub const CODE: &str = "family-tv-code";

fn gb(v: &Value, k: &str) -> bool {
    v.get(k).and_then(Value::as_bool).unwrap_or(false)
}
fn gn(v: &Value, k: &str) -> u64 {
    v.get(k).and_then(Value::as_u64).unwrap_or(0)
}

pub fn people(a: &App) -> Vec<Value> {
    a.share.get("people").and_then(Value::as_array).cloned().unwrap_or_default()
}

fn limit_word(m: u64) -> String {
    match m {
        0 => "No limit".into(),
        30 => "30 min".into(),
        m => format!("{} h", m / 60),
    }
}

fn rows(a: &App) -> usize {
    match a.tv_page {
        0 => a.friends().len() + 1,
        1 | 2 => people(a).len(),
        _ => 1,
    }
}

pub fn press(a: &mut App, b: P) -> Task<Msg> {
    let mut first = Task::none();
    if a.mode != Mode::Friends {
        return first;
    }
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
            if i > 0 && a.share.is_null() {
                load_share()
            } else {
                Task::none()
            }
        }
        Did::Close => crate::update(a, Msg::Close),
        Did::Moved => hearth_ui::follow::follow(),
        Did::Press(b) => act(a, b),
    };
    Task::batch([first, r])
}

/// Who can connect to this PC (hearth-link call moonlight.share.status).
pub fn load_share() -> Task<Msg> {
    link("moonlight.share.status", Value::Null).map(|m| match m {
        Msg::Did(_, o) | Msg::Got(o) => Msg::Share(o),
        m => m,
    })
}

fn person(a: &App, f: usize) -> Option<(String, Value)> {
    people(a).get(f).map(|p| (gs(p, "id"), p.clone()))
}

fn set_person(id: String, k: &str, v: Value) -> Task<Msg> {
    let mut args = json!({"id": id});
    args[k] = v;
    Task::batch([link("moonlight.share.person", args), load_share()])
}

fn act(a: &mut App, b: P) -> Task<Msg> {
    let f = a.look.focus;
    let next = b != P::Left;
    let fr = a.friends();
    match (a.tv_page, b) {
        (0, P::A) if f < fr.len() => {
            let (id, name) = (gs(&fr[f], "id"), gs(&fr[f], "name"));
            crate::update(a, Msg::Connect(id, name))
        }
        (0, P::A) => {
            hearth_ui::run::open_keyboard();
            iced::widget::operation::focus(CODE)
        }
        (0, P::X) => crate::update(a, Msg::Disconnect),
        (0, P::Menu) if f < fr.len() => {
            let (id, name) = (gs(&fr[f], "id"), gs(&fr[f], "name"));
            crate::update(a, Msg::Remove(id, name))
        }
        (_, P::Y) => {
            a.tv_page = 2;
            a.look.focus = 0;
            if a.share.is_null() {
                load_share()
            } else {
                Task::none()
            }
        }
        (1, P::A | P::Left | P::Right) => match person(a, f) {
            Some((id, p)) => set_person(id, "always", json!(!gb(&p, "always"))),
            None => Task::none(),
        },
        (1, P::X) => match person(a, f) {
            Some((id, p)) => set_person(id, "what", json!(if gs(&p, "what") == "games" { "desktop" } else { "games" })),
            None => Task::none(),
        },
        (1, P::Menu) => match person(a, f) {
            Some((id, _)) => Task::batch([link("moonlight.share.remove", json!({"id": id})), load_share()]),
            None => Task::none(),
        },
        (2, P::A | P::Left | P::Right) => match person(a, f) {
            Some((id, p)) => {
                let i = LIMITS.iter().position(|m| *m == gn(&p, "limitMinutes")).unwrap_or(0);
                set_person(id, "limitMinutes", json!(LIMITS[tv::turn(i, LIMITS.len(), next)]))
            }
            None => Task::none(),
        },
        (3, P::A | P::Left | P::Right) => {
            let on = gb(&a.share, "on");
            Task::batch([link("moonlight.share.set", json!({"on": !on})), load_share()])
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

fn friends_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let fr = a.friends();
    let mut c = Column::new().push(tv::label(&p, fit, "PCs that let you connect"));
    for (i, x) in fr.iter().enumerate() {
        let sub = format!("{} · {}", if gb(x, "online") { "Online" } else { "Offline" }, if gs(x, "what") == "games" { "Games" } else { "Whole desktop" });
        c = c.push(tv::line2(&p, fit, a.look.focus == i, gs(x, "name"), sub, tv::value(&p, fit, if x.get("ask").and_then(Value::as_bool) == Some(true) { "Asks first" } else { "" })));
    }
    let field = text_input("A code from their PC", &a.code).id(CODE).on_input(Msg::Code).on_submit(Msg::Join).size(fit.s(18.0)).padding(12.0);
    c = c.push(tv::item(&p, fit, a.look.focus == fr.len(), field));
    // board 27: the PCs and who's connected now on the left; the picked PC's card on the right (its screen, what you
    // may do on it, Ask before connecting, Connect)
    let conn = a.data.get("connected").filter(|c| !c.is_null()).map(|c| gs(c, "name"));
    let now = tv::tile(&p, fit, false, column![tv::label(&p, fit, "Connected now"), tv::words(&p, fit, match &conn { Some(n) => format!("To {n} · X disconnects"), None => "Nobody is connected to this PC".into() })].spacing(8.0));
    let left = tv::list(Column::new().spacing(16.0).push(tv::tile(&p, fit, false, c.spacing(8.0))).push(now));
    let right = fr.get(a.look.focus).map(|x| {
        let ask = x.get("ask").and_then(Value::as_bool) == Some(true);
        let online = gb(x, "online");
        let g = iced::gradient::Linear::new(iced::Radians(2.4)).add_stop(0.0, rgb("#2f6fd6")).add_stop(1.0, rgb("#16306e"));
        let screen = iced::widget::container(iced::widget::Space::new()).width(iced::Length::Fill).height(iced::Length::Fixed(if fit.compact { 90.0 } else { 140.0 })).style(move |_: &iced::Theme| iced::widget::container::Style {
            background: Some(if online { iced::Background::Gradient(iced::Gradient::Linear(g)) } else { iced::Background::Color(hearth_ui::Pal::mix(p.panel, iced::Color::BLACK, 0.3)) }),
            border: iced::Border { radius: 12.0.into(), ..Default::default() },
            ..Default::default()
        });
        let what = if gs(x, "what") == "games" { "Games only" } else { "Whole desktop" };
        tv::tiles(vec![tv::tile(&p, fit, false, column![
            tv::label(&p, fit, &gs(x, "name")),
            screen,
            tv::big(&p, fit, gs(x, "name")),
            tv::words(&p, fit, format!("{what} · {}", if online { "online" } else { "offline" })),
            tv::line(&p, fit, false, "Ask before connecting", tv::on_off::<Msg>(&p, ask)),
            tv::buttons(&p, fit, &[("A", "Connect"), ("X", "Disconnect")], Some(0)),
            tv::words(&p, fit, "☰ removes it"),
        ].spacing(10.0))])
    });
    (left, right, vec![("A", "Connect"), ("X", "Disconnect"), ("Y", "Limits")])
}

fn people_page(a: &App, fit: Fit, limits: bool) -> Parts<'_> {
    let p = a.p;
    let ps = people(a);
    let mut c = Column::new().push(tv::label(&p, fit, if limits { "Time limits" } else { "Who can connect to this PC" }));
    for (i, x) in ps.iter().enumerate() {
        let right = if limits { tv::choice(&p, fit, limit_word(gn(x, "limitMinutes"))) } else { tv::choice(&p, fit, if gb(x, "always") { "Always allow" } else { "Ask every time" }) };
        let sub = format!("{} · {}", if gb(x, "online") { "Online" } else { "Offline" }, if gs(x, "what") == "games" { "Games only" } else { "Whole desktop" });
        c = c.push(tv::line2(&p, fit, a.look.focus == i, gs(x, "name"), sub, right));
    }
    if ps.is_empty() {
        c = c.push(tv::words(&p, fit, if a.share.is_null() { "Asking Hearth Link…" } else { "Nobody yet: add someone in Settings › Gaming › Family and friends, with a code." }));
    }
    let hints = if limits { vec![("◀ ▶", "Limit")] } else { vec![("A", "Ask / always"), ("X", "Desktop / games"), ("☰", "Remove")] };
    (tv::list(c), None, hints)
}

fn settings_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let c = Column::new().push(tv::label(&p, fit, "Settings")).push(tv::line2(&p, fit, true, "Let family and friends connect to this PC", "Off: nobody can connect, and anyone connected is disconnected", tv::on_off::<Msg>(&p, gb(&a.share, "on"))));
    (tv::list(c), None, vec![("A", "On / off")])
}

pub fn view(a: &App) -> E<'_, Msg> {
    let p = a.p;
    tv::view(p, move |fit| {
        let (left, right, hints) = match a.tv_page {
            1 => people_page(a, fit, false),
            2 => people_page(a, fit, true),
            3 => settings_page(a, fit),
            _ => friends_page(a, fit),
        };
        Frame { mark: ("♥", rgb("#ff6a8a"), rgb("#b03a5a")), name: "Family and friends", sub: "Who can connect to this PC, and for how long".into(), pages: tv::names(&NAMES), page: a.tv_page, left, right, hints, toast: a.look.toast, said: a.said.0.clone() }
    })
}
