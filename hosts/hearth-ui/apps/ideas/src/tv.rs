//! Hearth Ideas' controller view (the approved board docs/mockups/controller-views/13-ideas.png, checklist
//! docs/mockups/checklists/controller-views.md): Inbox, On the roadmap, Being built and Shipped, drawn with the shared
//! kit (hearth_oss_kit_a::tv). Send an idea to the AI team (A), put it on the roadmap (X), keep it for later (Y). It
//! switches on by itself when a controller is used and back with the mouse, touch or keys.

use crate::data::{self, Idea, State};
use crate::{App, Msg};
use hearth_oss_kit_a::pad::Button as P;
use hearth_oss_kit_a::tv::{self, Did, Fit, Frame};
use hearth_oss_kit_a::{rgb, E};
use iced::widget::{column, Column};
use iced::Task;

const NAMES: [&str; 4] = ["Inbox", "On the roadmap", "Being built", "Shipped"];

fn shown(a: &App) -> Vec<&Idea> {
    a.ideas
        .iter()
        .filter(|i| match a.tv_page {
            0 => i.state == State::New,
            1 => i.state == State::Later,
            2 => matches!(i.state, State::Building | State::Ready),
            _ => i.state == State::Shipped,
        })
        .collect()
}

pub fn press(a: &mut App, b: P) -> Task<Msg> {
    let mut first = Task::none();
    if a.look.pressed() {
        first = tv::after(6, Msg::ToastOff);
    }
    if !a.look.on {
        return first;
    }
    let n = shown(a).len();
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
    let Some(n) = shown(a).get(a.look.focus).map(|i| i.number) else {
        if b == P::B {
            a.tv_page = 0;
        }
        return Task::none();
    };
    match b {
        P::A if a.tv_page == 2 => crate::update(a, Msg::OpenCc(n)),
        P::A => crate::update(a, Msg::BuildIt(n)),
        P::X => crate::update(a, Msg::Accept(n)),
        P::Y => crate::update(a, Msg::Set(n, State::Later)),
        P::Menu => crate::update(a, Msg::Set(n, State::No)),
        P::B => {
            a.tv_page = 0;
            a.look.focus = 0;
            Task::none()
        }
        _ => Task::none(),
    }
}

pub fn view(a: &App) -> E<'_, Msg> {
    let p = a.p;
    tv::view(p, move |fit: Fit| {
        let list = shown(a);
        let name = NAMES[a.tv_page];
        let mut c = Column::new().push(tv::label(&p, fit, &format!("{name} · {}", list.len())));
        for (i, it) in list.iter().enumerate() {
            let more = if it.count > 1 { format!(" · {} asked", it.count) } else { String::new() };
            c = c.push(tv::line2(&p, fit, a.look.focus == i, data::title_of(it), format!("{}{more}", it.app), tv::value(&p, fit, format!("#{}", it.number))));
        }
        if list.is_empty() {
            c = c.push(tv::words(&p, fit, if a.loading { "Getting the ideas…" } else { "Nothing here." }));
        }
        let right = list.get(a.look.focus).map(|it| {
            let others = it.count.saturating_sub(1);
            let when = if it.updated.is_empty() || it.updated == it.created { it.created.clone() } else { format!("{} – {}", it.created, it.updated) };
            let more = if others > 0 { format!(" · and {others} more saying the same, {when}") } else { format!(" · {when}") };
            let a_label = if a.tv_page == 2 { "Open it in the Command Center" } else { "Build it with my AI team" };
            tv::tiles(vec![tv::tile(
                &p,
                fit,
                true,
                column![tv::label(&p, fit, &data::title_of(it)), tv::words(&p, fit, format!("\u{201c}{}\u{201d}{more}", it.first.words.trim())), tv::button(&p, fit, "A", a_label, true), tv::buttons(&p, fit, &[("X", "Roadmap"), ("Y", "Later")], None), tv::words(&p, fit, "☰ says no to it")].spacing(10.0),
            )])
        });
        let hints = if a.tv_page == 2 { vec![("A", "Open it"), ("X", "Roadmap"), ("Y", "Later")] } else { vec![("A", "Build it"), ("X", "Roadmap"), ("Y", "Later")] };
        Frame { mark: ("ID", rgb("#ffd36b"), rgb("#e0602a")), name: "Hearth Ideas", sub: "Ideas people sent from Describe it".into(), pages: tv::names(&NAMES), page: a.tv_page, left: tv::list(c), right, hints, toast: a.look.toast, said: a.said.clone() }
    })
}
