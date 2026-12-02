//! Hearth Cloud's controller view (the approved board docs/mockups/controller-views/10-cloud.png, checklist
//! docs/mockups/checklists/controller-views.md): Recent, Files, Calendar, Contacts and Shared, drawn with the shared
//! kit (hearth_oss_kit_a::tv). Open a file, share it with a link, search with the on-screen keyboard, copy or stop a
//! share. It switches on by itself when a controller is used and back with the mouse, touch or keys.

use crate::{App, Msg};
use hearth_oss_kit_a::pad::Button as P;
use hearth_oss_kit_a::tv::{self, Did, Fit, Frame};
use hearth_oss_kit_a::{rgb, E};
use iced::widget::{column, text_input, Column};
use iced::Task;

const NAMES: [&str; 5] = ["Recent", "Files", "Calendar", "Contacts", "Shared"];
const NAVS: [&str; 5] = ["home", "files", "calendar", "contacts", "shared"];
/// The search field, so the on-screen keyboard types into it.
pub const SEARCH: &str = "cloud-tv-search";

pub fn page(a: &App) -> usize {
    NAVS.iter().position(|n| *n == a.nav).unwrap_or(0)
}

fn rows(a: &App) -> usize {
    match page(a) {
        0 => 1 + a.recent().len(),
        1 => a.d.folder.len(),
        2 => a.d.events.len(),
        3 => a.d.contacts.len(),
        _ => a.d.shares.len(),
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
    if a.acct.is_none() {
        let r = match b {
            P::A => crate::update(a, Msg::SignIn),
            P::View => crate::update(a, Msg::Close),
            _ => Task::none(),
        };
        return Task::batch([first, r]);
    }
    let n = rows(a);
    let pg = page(a);
    let r = match tv::press(&mut a.look, b, pg, NAMES.len(), n) {
        Did::Page(i) => crate::update(a, Msg::Nav(NAVS[i])),
        Did::Close => crate::update(a, Msg::Close),
        Did::Moved => hearth_ui::follow::follow(),
        Did::Press(b) => act(a, b),
    };
    Task::batch([first, r])
}

fn act(a: &mut App, b: P) -> Task<Msg> {
    let f = a.look.focus;
    match (page(a), b) {
        (0, P::A) if f == 0 => search(),
        (0, P::Y) => {
            a.look.focus = 0;
            Task::batch([search(), hearth_ui::follow::follow()])
        }
        (0, P::A) => crate::update(a, Msg::Open(f - 1)),
        (0, P::X) if f > 0 => crate::update(a, Msg::Link(f - 1)),
        (0, P::Menu) => crate::update(a, Msg::Upload),
        (4, P::A) => crate::update(a, Msg::CopyLink(f)),
        (4, P::X) => {
            // asks first: X, then X again
            if a.tv_confirm == Some(f) {
                a.tv_confirm = None;
                crate::update(a, Msg::Unshare(f))
            } else {
                a.tv_confirm = Some(f);
                Task::none()
            }
        }
        (4, P::Y) => crate::update(a, Msg::CanChange(f)),
        (_, P::B) => {
            if !a.q.is_empty() {
                crate::update(a, Msg::Search(String::new()))
            } else {
                a.look.focus = 0;
                crate::update(a, Msg::Nav("home"))
            }
        }
        _ => Task::none(),
    }
}

fn search() -> Task<Msg> {
    hearth_ui::run::open_keyboard();
    iced::widget::operation::focus(SEARCH)
}

type Parts<'a> = (E<'a, Msg>, Option<E<'a, Msg>>, Vec<(&'static str, &'static str)>);

fn space<'a>(a: &'a App, fit: Fit) -> E<'a, Msg> {
    let p = a.p;
    let gb = |b: u64| hearth_oss_kit_a::size_words(b);
    let frac = if a.d.total > 0 { a.d.used as f32 / a.d.total as f32 } else { 0.0 };
    tv::tile(&p, fit, false, column![tv::label(&p, fit, "Space"), tv::big(&p, fit, format!("{} of {} used", gb(a.d.used), gb(a.d.total))), tv::meter(&p, frac)].spacing(8.0))
}

fn recent_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let f = a.look.focus;
    let mut c = Column::new().push(tv::label(&p, fit, "Search · Y for the keyboard"));
    c = c.push(tv::item(&p, fit, f == 0, text_input("Search your cloud", &a.q).id(SEARCH).on_input(Msg::Search).size(fit.s(18.0)).padding(14.0)));
    c = c.push(tv::sep(&p, fit, "Recent files"));
    for (i, e) in a.recent().iter().enumerate() {
        let from = if e.from.is_empty() { String::new() } else { format!(" · {}", e.from) };
        c = c.push(tv::line2(&p, fit, f == i + 1, e.name.clone(), format!("{}{from}", hearth_ui::time::when(e.modified)), tv::value(&p, fit, hearth_oss_kit_a::size_words(e.size))));
    }
    let mut today = Column::new().spacing(8.0).push(tv::label(&p, fit, "Today"));
    for e in a.today() {
        today = today.push(tv::kv(&p, fit, e.title.clone(), if e.all_day { "all day".to_string() } else { hearth_ui::time::clock(e.start) }));
    }
    if a.today().is_empty() {
        today = today.push(tv::words(&p, fit, "Nothing today."));
    }
    let right = tv::tiles(vec![tv::tile(&p, fit, true, today), space(a, fit), tv::tile(&p, fit, false, column![tv::words(&p, fit, "A opens it · X shares it with a link (on the clipboard, with its password) · ☰ uploads")].spacing(6.0))]);
    (tv::list(c), Some(right), vec![("A", "Open"), ("X", "Share"), ("Y", "Search")])
}

fn files_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let mut c = Column::new().push(tv::label(&p, fit, "Files"));
    for (i, e) in a.d.folder.iter().enumerate() {
        c = c.push(tv::line(&p, fit, a.look.focus == i, if e.dir { format!("{}/", e.name) } else { e.name.clone() }, tv::value(&p, fit, if e.dir { String::new() } else { hearth_oss_kit_a::size_words(e.size) })));
    }
    (tv::list(c), Some(tv::tiles(vec![space(a, fit)])), vec![])
}

fn calendar_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let mut c = Column::new().push(tv::label(&p, fit, "Calendar"));
    for (i, e) in a.d.events.iter().enumerate() {
        c = c.push(tv::line2(&p, fit, a.look.focus == i, e.title.clone(), format!("{} {}", hearth_ui::time::day(e.start), if e.all_day { "all day".to_string() } else { hearth_ui::time::clock(e.start) }), tv::value(&p, fit, e.place.clone())));
    }
    if a.d.events.is_empty() {
        c = c.push(tv::words(&p, fit, "Nothing coming up."));
    }
    (tv::list(c), None, vec![])
}

fn contacts_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let mut c = Column::new().push(tv::label(&p, fit, "Contacts"));
    for (i, x) in a.d.contacts.iter().enumerate() {
        c = c.push(tv::line2(&p, fit, a.look.focus == i, x.name.clone(), x.sub(), tv::value(&p, fit, x.groups.join(", "))));
    }
    (tv::list(c), None, vec![])
}

fn shared_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let f = a.look.focus;
    let mut c = Column::new().push(tv::label(&p, fit, "Shared with others"));
    for (i, s) in a.d.shares.iter().enumerate() {
        let with = if s.kind == 3 { format!("a link{}", if s.expires.is_empty() { String::new() } else { format!(" · ends {}", s.expires) }) } else { format!("with {}", s.with) };
        c = c.push(tv::line2(&p, fit, f == i, s.name.clone(), with, tv::value(&p, fit, if s.can_change { "can change" } else { "can see" })));
    }
    if a.d.shares.is_empty() {
        c = c.push(tv::words(&p, fit, "Nothing shared."));
    }
    let ask = a.tv_confirm == Some(f);
    let right = tv::tiles(vec![tv::tile(&p, fit, true, column![tv::label(&p, fit, "This share"), tv::buttons(&p, fit, &[("A", "Copy the link"), ("X", if ask { "X again stops it" } else { "Stop sharing" })], Some(0)), tv::words(&p, fit, "Y: can change, or only see")].spacing(10.0))]);
    (tv::list(c), Some(right), vec![("A", "Copy link"), ("X", "Stop"), ("Y", "Can change")])
}

fn signed_out(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let left = tv::list(Column::new().push(tv::tile(&p, fit, true, column![tv::label(&p, fit, "Your own cloud"), tv::big(&p, fit, "Not signed in"), tv::words(&p, fit, "A signs in to your Nextcloud (in the browser, once)"), tv::button(&p, fit, "A", "Sign in", true)].spacing(10.0))));
    (left, None, vec![("A", "Sign in")])
}

pub fn view(a: &App) -> E<'_, Msg> {
    let p = a.p;
    tv::view(p, move |fit| {
        let (left, right, hints) = if a.acct.is_none() {
            signed_out(a, fit)
        } else {
            match page(a) {
                1 => files_page(a, fit),
                2 => calendar_page(a, fit),
                3 => contacts_page(a, fit),
                4 => shared_page(a, fit),
                _ => recent_page(a, fit),
            }
        };
        let host = a.acct.as_ref().map(|x| x.base.replace("https://", "").replace("http://", "")).unwrap_or_default();
        let sub = if host.is_empty() { "Your own cloud · Nextcloud".to_string() } else { format!("Your own cloud on {} · Nextcloud", host.split([':', '/']).next().unwrap_or("")) };
        Frame { mark: ("CL", rgb("#5ec8ff"), rgb("#2a7fb8")), name: "Hearth Cloud", sub, pages: tv::names(&NAMES), page: page(a), left, right, hints, toast: a.look.toast, said: a.said.clone() }
    })
}
