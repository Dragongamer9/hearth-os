//! Hearth Passwords' controller view (the approved board docs/mockups/controller-views/03-passwords.png, checklist
//! docs/mockups/checklists/controller-views.md): All, Logins, Cards, Notes and Settings, drawn with the shared kit
//! (hearth_oss_kit_a::tv). Search with the on-screen keyboard (Y), copy the password, the user name or the 2-step
//! code, show it, unlock and lock the vault. It switches on by itself when a controller is used and back with the
//! mouse, touch or keys.

use crate::{vault, App, Msg};
use hearth_oss_kit_a::pad::Button as P;
use hearth_oss_kit_a::tv::{self, Did, Fit, Frame};
use hearth_oss_kit_a::{rgb, E};
use hearth_ui::ui::{t, tb};
use iced::widget::text::Wrapping;
use iced::widget::{column, row, text_input, Column};
use iced::Task;

const NAMES: [&str; 5] = ["All", "Logins", "Cards", "Notes", "Settings"];
const NAVS: [&str; 4] = ["all", "logins", "cards", "notes"];
/// The search field and the password field, so the on-screen keyboard types into them.
pub const SEARCH: &str = "passwords-tv-search";
pub const UNLOCK: &str = "passwords-tv-unlock";
const SETS: [(&str, &str, bool); 3] = [("fillBrowsers", "Fill in by itself in browsers", false), ("fillAsk", "Ask before filling", true), ("fillApps", "Also for apps (Hearth AI, Store)", true)];
const DOES: [&str; 4] = ["Make a password", "Check for leaked passwords", "Back up the vault", "Lock the vault"];

pub fn page(a: &App) -> usize {
    if a.tv_settings {
        return 4;
    }
    NAVS.iter().position(|n| *n == a.nav).unwrap_or(0)
}

fn rows(a: &App) -> usize {
    if !a.open_ok {
        return 1;
    }
    if page(a) == 4 {
        return SETS.len() + DOES.len();
    }
    1 + a.shown().len()
}

/// The item the controller is on (row 0 is the search).
fn sel_id(a: &App) -> Option<String> {
    if a.look.focus == 0 {
        return None;
    }
    a.shown().get(a.look.focus - 1).map(|i| i.id.clone())
}

pub fn press(a: &mut App, b: P) -> Task<Msg> {
    let mut first = Task::none();
    if a.look.pressed() {
        first = tv::after(6, Msg::ToastOff);
    }
    if !a.look.on {
        return first;
    }
    if !a.open_ok {
        let r = match b {
            P::A => crate::update(a, Msg::Unlock),
            P::Y => {
                hearth_ui::run::open_keyboard();
                iced::widget::operation::focus(UNLOCK)
            }
            P::View => crate::update(a, Msg::Close),
            _ => Task::none(),
        };
        return Task::batch([first, r]);
    }
    let n = rows(a);
    let pg = page(a);
    let r = match tv::press(&mut a.look, b, pg, NAMES.len(), n) {
        Did::Page(i) => {
            a.tv_settings = i == 4;
            if i < 4 {
                crate::update(a, Msg::Nav(NAVS[i].to_string()))
            } else {
                Task::none()
            }
        }
        Did::Close => crate::update(a, Msg::Close),
        Did::Moved => {
            // the item the controller is on shows on the right
            let pick = if page(a) < 4 { sel_id(a).map(|id| crate::update(a, Msg::Pick(id))) } else { None };
            Task::batch([pick.unwrap_or(Task::none()), hearth_ui::follow::follow()])
        }
        Did::Press(b) => act(a, b),
    };
    Task::batch([first, r])
}

fn act(a: &mut App, b: P) -> Task<Msg> {
    let f = a.look.focus;
    if page(a) == 4 {
        return match b {
            P::A | P::Left | P::Right if f < SETS.len() => crate::update(a, Msg::Fill(SETS[f].0)),
            P::A => match f - SETS.len() {
                0 => crate::update(a, Msg::Maker),
                1 => crate::update(a, Msg::Leaks),
                2 => crate::update(a, Msg::Backup),
                _ => crate::update(a, Msg::Lock),
            },
            P::B => {
                a.tv_settings = false;
                a.look.focus = 0;
                Task::none()
            }
            _ => Task::none(),
        };
    }
    match b {
        P::Y => {
            a.look.focus = 0;
            hearth_ui::run::open_keyboard();
            Task::batch([iced::widget::operation::focus(SEARCH), hearth_ui::follow::follow()])
        }
        P::A if f == 0 => {
            hearth_ui::run::open_keyboard();
            iced::widget::operation::focus(SEARCH)
        }
        P::A => crate::update(a, Msg::Copy("password")),
        P::X => crate::update(a, Msg::ShowPw),
        P::Left => crate::update(a, Msg::Copy("user")),
        P::Right => crate::update(a, Msg::Copy("code")),
        P::Menu => crate::update(a, Msg::OpenSite),
        P::B => {
            if !a.q.is_empty() {
                crate::update(a, Msg::Search(String::new()))
            } else {
                a.look.focus = 0;
                hearth_ui::follow::follow()
            }
        }
        _ => Task::none(),
    }
}

type Parts<'a> = (E<'a, Msg>, Option<E<'a, Msg>>, Vec<(&'static str, &'static str)>);

fn list_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let mut c = Column::new();
    c = c.push(tv::label(&p, fit, "Search · type, or Y for the keyboard"));
    let search = text_input("Search the vault", &a.q).id(SEARCH).on_input(Msg::Search).size(fit.s(18.0)).padding(14.0);
    c = c.push(tv::item(&p, fit, a.look.focus == 0, search));
    let shown = a.shown();
    for (i, it) in shown.iter().enumerate() {
        let mark = hearth_oss_kit_a::mark::<Msg>(&it.letters(), rgb("#5a7fb0"), rgb("#2f4c78"), if fit.compact { 30.0 } else { 36.0 });
        c = c.push(tv::item(&p, fit, a.look.focus == i + 1, row![mark, column![t(it.name.clone(), fit.s(19.0), p.text).wrapping(Wrapping::None), t(it.sub(), fit.s(13.0), p.muted).wrapping(Wrapping::None)].spacing(2.0)].spacing(14.0).align_y(iced::Center)));
    }
    if shown.is_empty() {
        c = c.push(tv::words(&p, fit, "Nothing here."));
    }
    let right = match a.item() {
        Some(i) => {
            let pw = if a.show_pw { i.password.clone() } else { "•".repeat(i.password.chars().count().clamp(8, 16)) };
            // board 03: the login's name big, its site and when it changed, then its fields
            let host = i.uri.split("://").nth(1).unwrap_or(&i.uri).split('/').next().unwrap_or("").to_string();
            let mut d = column![tv::label(&p, fit, &i.name), tv::big(&p, fit, i.name.clone()), tv::words(&p, fit, if host.is_empty() { i.sub() } else { host }), tv::kv(&p, fit, "Username", if i.user.is_empty() { "—".to_string() } else { i.user.clone() }), tv::kv(&p, fit, "Password", pw)].spacing(10.0);
            if let Some((code, left, _)) = vault::totp_now(&i.totp, a.now as u64) {
                d = d.push(row![t("Two-step code", fit.s(17.0), p.text), hearth_oss_kit_a::fill(), tb(format!("{} {}", &code[..code.len() / 2], &code[code.len() / 2..]), fit.s(22.0), p.accent), t(format!("  {left} s"), fit.s(14.0), p.muted)].align_y(iced::Center));
            }
            if !i.uri.is_empty() {
                d = d.push(tv::kv(&p, fit, "Site", i.uri.clone()));
            }
            d = d.push(tv::buttons(&p, fit, &[("A", "Copy password"), ("X", if a.show_pw { "Hide" } else { "Show" })], Some(0)));
            d = d.push(tv::words(&p, fit, "◀ copies the user name · ▶ the 2-step code · ☰ opens the site"));
            tv::tiles(vec![tv::tile(&p, fit, true, d)])
        }
        None => tv::tiles(vec![tv::tile(&p, fit, false, column![tv::label(&p, fit, "Pick one"), tv::words(&p, fit, "Its user name, password and 2-step code show here.")].spacing(8.0))]),
    };
    (tv::list(c), Some(right), vec![("A", "Copy"), ("X", "Show"), ("Y", "Search")])
}

fn settings_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let f = a.look.focus;
    let mut c = Column::new();
    for (i, (k, name, d)) in SETS.iter().enumerate() {
        c = c.push(tv::line(&p, fit, f == i, *name, tv::on_off(&p, a.prefs.b(k, *d))));
    }
    c = c.push(tv::sep(&p, fit, "The vault"));
    for (j, name) in DOES.iter().enumerate() {
        let v = match j {
            1 => a.leaks.map(|n| if n == 0 { "none found".to_string() } else { format!("{n} found") }).unwrap_or_default(),
            _ => String::new(),
        };
        c = c.push(tv::line(&p, fit, f == SETS.len() + j, *name, tv::value(&p, fit, v)));
    }
    let right = tv::tiles(vec![tv::tile(&p, fit, false, column![tv::label(&p, fit, "Your vault"), tv::words(&p, fit, format!("{} items · on your own server (Vaultwarden)", a.items.len())), tv::words(&p, fit, "Your choices are kept and never change by themselves.")].spacing(8.0))]);
    (tv::list(c), Some(right), vec![("A", "Change")])
}

fn lock_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let field = text_input("The vault's password", &a.pw).id(UNLOCK).secure(true).on_input(Msg::Password).on_submit(Msg::Unlock).size(fit.s(18.0)).padding(14.0);
    let left = tv::list(Column::new().push(tv::tile(
        &p,
        fit,
        true,
        column![
            tv::label(&p, fit, "Unlock your vault"),
            tv::big(&p, fit, if a.busy { "Unlocking…".to_string() } else { "Locked".to_string() }),
            tv::words(&p, fit, if a.email.is_empty() { "Sign in on the keyboard-and-mouse view first".to_string() } else { a.email.clone() }),
            tv::item(&p, fit, true, field),
            tv::buttons(&p, fit, &[("A", "Unlock"), ("Y", "Keyboard")], Some(0)),
        ]
        .spacing(12.0),
    )));
    (left, None, vec![("A", "Unlock"), ("Y", "Keyboard")])
}

pub fn view(a: &App) -> E<'_, Msg> {
    let p = a.p;
    tv::view(p, move |fit| {
        let (left, right, hints) = if !a.open_ok {
            lock_page(a, fit)
        } else if page(a) == 4 {
            settings_page(a, fit)
        } else {
            list_page(a, fit)
        };
        let sub = if !a.open_ok { "Your vault on your own server · locked".to_string() } else if a.offline { "Your vault · the copy on this PC".to_string() } else { "Your vault on your own server · unlocked".to_string() };
        Frame { mark: ("PW", rgb("#6f8fd8"), rgb("#3a55a0")), name: "Hearth Passwords", sub, pages: tv::names(&NAMES), page: page(a), left, right, hints, toast: a.look.toast, said: a.said.clone() }
    })
}
