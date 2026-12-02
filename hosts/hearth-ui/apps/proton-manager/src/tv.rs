//! Proton Manager's controller view (the approved board docs/mockups/controller-views/08-proton-manager.png,
//! checklist docs/mockups/checklists/controller-views.md): On this device, Get more and Per game, drawn with the
//! shared kit (hearth_oss_kit_a::tv). Removing asks first (X, then X again). It switches on by itself when a
//! controller is used and back with the mouse, touch or keys.

use crate::{App, Msg, FAMILIES};
use hearth_oss_kit_a::pad::Button as P;
use hearth_oss_kit_a::tv::{self, Did, Fit, Frame};
use hearth_oss_kit_a::{rgb, E};
use iced::widget::{column, Column};
use iced::Task;

const NAMES: [&str; 3] = ["On this device", "Get more", "Per game"];

/// Every version to get, family by family: (family, its index there).
fn gets(a: &App) -> Vec<(usize, usize)> {
    let mut v = Vec::new();
    for (f, rs) in a.rels.iter().enumerate() {
        for i in 0..rs.len().min(6) {
            v.push((f, i));
        }
    }
    v
}

fn used_by(a: &App, id: &str) -> usize {
    a.scan.uses.iter().find(|u| u.0 == id).map(|u| u.1).unwrap_or(0)
}

fn rows(a: &App) -> usize {
    match a.tv_page {
        0 => a.scan.vers.len(),
        1 => gets(a).len(),
        _ => a.scan.picks.len(),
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
    if b != P::X {
        a.tv_confirm = None;
    }
    let n = rows(a);
    let r = match tv::press(&mut a.look, b, a.tv_page, NAMES.len(), n) {
        Did::Page(i) => {
            a.tv_page = i;
            // the versions to get, looked for when you come to Get more
            if i == 1 && a.rels.iter().all(|r| r.is_empty()) {
                crate::update(a, Msg::CheckAll)
            } else {
                Task::none()
            }
        }
        Did::Close => crate::update(a, Msg::WClose),
        Did::Moved => hearth_ui::follow::follow(),
        Did::Press(b) => act(a, b),
    };
    Task::batch([first, r])
}

fn act(a: &mut App, b: P) -> Task<Msg> {
    let f = a.look.focus;
    match (a.tv_page, b) {
        (0, P::A) => match a.scan.vers.get(f).map(|v| v.id.clone()) {
            Some(id) => crate::update(a, Msg::MakeDefault(id)),
            None => Task::none(),
        },
        (0, P::X) => {
            let Some(v) = a.scan.vers.get(f).cloned() else { return Task::none() };
            if !v.yours && v.valve.is_none() {
                a.said = format!("{} isn't in a folder of yours: it stays.", v.name);
                return Task::none();
            }
            if a.tv_confirm.as_deref() == Some(v.id.as_str()) {
                a.tv_confirm = None;
                crate::update(a, Msg::Remove(v.id))
            } else {
                a.tv_confirm = Some(v.id);
                Task::none()
            }
        }
        (0 | 1, P::Y) | (1, P::A) => {
            if a.tv_page == 0 {
                a.tv_page = 1;
                a.look.focus = 0;
                return if a.rels.iter().all(|r| r.is_empty()) { crate::update(a, Msg::CheckAll) } else { Task::none() };
            }
            match gets(a).get(f).copied() {
                Some((fam, i)) => crate::update(a, Msg::Get(fam, i)),
                None => Task::none(),
            }
        }
        (1, P::X) => crate::update(a, Msg::CheckAll),
        (1, P::Menu) => crate::update(a, if a.dl.as_ref().map(|d| d.paused).unwrap_or(false) { Msg::Resume } else { Msg::Pause }),
        (2, P::A | P::Left | P::Right) => {
            let Some(pk) = a.scan.picks.get(f).cloned() else { return Task::none() };
            // its own pick: Use default, then each version on this device
            let mut ids: Vec<Option<String>> = vec![None];
            ids.extend(a.scan.vers.iter().map(|v| Some(v.id.clone())));
            let cur = a.scan.vers.iter().position(|v| v.name == pk.runs || v.id == pk.runs).map(|i| i + 1).unwrap_or(0);
            let next = ids[tv::turn(cur, ids.len(), b != P::Left)].clone();
            crate::update(a, Msg::SetPick(pk.key, next))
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

fn device_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let f = a.look.focus;
    let def = a.default();
    let mut c = Column::new().push(tv::label(&p, fit, "On this device"));
    for (i, v) in a.scan.vers.iter().enumerate() {
        let n = used_by(a, &v.id);
        let tag = if v.id == def { "Default".to_string() } else if n > 0 { format!("{n} games") } else { String::new() };
        c = c.push(tv::line2(&p, fit, f == i, v.name.clone(), format!("{} · {}", v.source, hearth_oss_kit_a::size_words(v.size)), tv::value(&p, fit, tag)));
    }
    if a.scan.vers.is_empty() {
        c = c.push(tv::words(&p, fit, if a.scanning { "Looking…" } else { "None found: Y gets one." }));
    }
    let right = match a.scan.vers.get(f) {
        Some(v) => {
            let n = used_by(a, &v.id);
            let games: Vec<String> = a.scan.picks.iter().filter(|pk| pk.runs == v.name || pk.runs == v.id).take(3).map(|pk| pk.name.clone()).collect();
            let used = if n == 0 { "No game uses it yet.".to_string() } else if games.is_empty() { format!("Used by {n} games.") } else { format!("Used by {n} games, including {}.", games.join(", ")) };
            let ask = a.tv_confirm.as_deref() == Some(v.id.as_str());
            Some(tv::tile(
                &p,
                fit,
                true,
                column![
                    tv::label(&p, fit, &v.name),
                    tv::words(&p, fit, format!("{}. {used}", v.source)),
                    tv::buttons(&p, fit, &[("A", if v.id == def { "The default" } else { "Make default" }), ("X", if ask { "X again removes it" } else { "Remove" })], Some(0)),
                ]
                .spacing(10.0),
            ))
        }
        None => None,
    };
    // under it (board 08): Get more, the newest of each kind not on this device yet (Y opens the Get more page)
    let mut more = Column::new().spacing(8.0).push(tv::label(&p, fit, "Get more"));
    let mut n = 0;
    for (fam, rs) in a.rels.iter().enumerate() {
        if let Some(rel) = rs.iter().find(|rel| !a.scan.vers.iter().any(|v| v.name == rel.name || v.id == rel.tag)) {
            more = more.push(tv::line(&p, fit, false, rel.name.clone(), tv::value(&p, fit, format!("{} · {} · GET", FAMILIES[fam].tab, rel.day))));
            n += 1;
        }
        if n == 3 {
            break;
        }
    }
    if n == 0 {
        more = more.push(tv::words(&p, fit, if a.rels.iter().all(|r| r.is_empty()) { "Looking for new versions…" } else { "You have the newest of each." }));
    }
    let right = tv::tiles(right.into_iter().chain([tv::tile(&p, fit, false, more)]).collect());
    (tv::list(c), Some(right), vec![("A", "Pick"), ("X", "Remove"), ("Y", "Get")])
}

fn get_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let f = a.look.focus;
    let mut c = Column::new().push(tv::label(&p, fit, "Get more"));
    let mut last = usize::MAX;
    for (i, (fam, r)) in gets(a).into_iter().enumerate() {
        if fam != last {
            c = c.push(tv::sep(&p, fit, FAMILIES[fam].tab));
            last = fam;
        }
        let rel = &a.rels[fam][r];
        let have = a.scan.vers.iter().any(|v| v.name == rel.name || v.id == rel.tag);
        c = c.push(tv::line2(&p, fit, f == i, rel.name.clone(), format!("{} · {}", rel.day, hearth_oss_kit_a::size_words(rel.size)), tv::value(&p, fit, if have { "On this device" } else { "A gets it" })));
    }
    if a.rels.iter().all(|r| r.is_empty()) {
        c = c.push(tv::words(&p, fit, "Looking for new versions… (X looks again)"));
    }
    let right = a.dl.as_ref().map(|d| {
        tv::tiles(vec![tv::tile(&p, fit, true, column![tv::label(&p, fit, "Getting"), tv::big(&p, fit, d.name.clone()), tv::meter(&p, if d.size > 0 { d.got as f32 / d.size as f32 } else { 0.0 }), tv::words(&p, fit, if d.paused { "Paused · ☰ goes on" } else { "☰ pauses" })].spacing(10.0))])
    });
    (tv::list(c), right, vec![("A", "Get it"), ("X", "Look again")])
}

fn games_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let mut c = Column::new().push(tv::label(&p, fit, "Games with their own pick"));
    for (i, pk) in a.scan.picks.iter().enumerate() {
        c = c.push(tv::line2(&p, fit, a.look.focus == i, pk.name.clone(), format!("{} · {}", pk.from, pk.why), tv::choice(&p, fit, pk.runs.clone())));
    }
    if a.scan.picks.is_empty() {
        c = c.push(tv::words(&p, fit, "Every game uses the default."));
    }
    (tv::list(c), None, vec![("◀ ▶", "Its version")])
}

pub fn view(a: &App) -> E<'_, Msg> {
    let p = a.p;
    tv::view(p, move |fit| {
        let (left, right, hints) = match a.tv_page {
            1 => get_page(a, fit),
            2 => games_page(a, fit),
            _ => device_page(a, fit),
        };
        Frame { mark: ("PM", rgb("#9b8cf0"), rgb("#5a48b8")), name: "Proton Manager", sub: "What runs your Windows games".into(), pages: tv::names(&NAMES), page: a.tv_page, left, right, hints, toast: a.look.toast, said: a.said.clone() }
    })
}
