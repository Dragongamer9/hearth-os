//! Task Manager's controller view (the approved board docs/mockups/controller-views/25-task-manager.png, checklist
//! docs/mockups/checklists/controller-views.md): Processes, Performance, Startup apps and Services, drawn with the
//! shared kit (hearth_oss_kit_a::tv). End a task (X), its details (A), every other action from its own menu (☰: the
//! same menu as a right-click: efficiency mode, priority, cores, keep running, open file location, start / stop a
//! service, a startup app on or off…), its questions answered with A and B, sorted with Y. It switches on by itself
//! when a controller is used and back with the mouse, touch or keys.

use crate::sample::Group;
use crate::{App, Msg, Page};
use hearth_oss_kit_a::pad::Button as P;
use hearth_oss_kit_a::tv::{self, Did, Fit, Frame};
use hearth_oss_kit_a::{rgb, size_words, E};
use iced::widget::{column, Column};
use iced::Task;

const NAMES: [&str; 4] = ["Processes", "Performance", "Startup apps", "Services"];
const PAGES: [Page; 4] = [Page::Processes, Page::Performance, Page::Startup, Page::Services];
const SORTS: [&str; 3] = ["processor", "memory", "name"];

fn page(a: &App) -> usize {
    PAGES.iter().position(|p| *p == a.page).unwrap_or(0)
}

/// The programs, apps first, then by the sort picked.
fn groups(a: &App) -> Vec<&Group> {
    let Some(s) = a.sample.as_ref() else { return vec![] };
    let mut v: Vec<&Group> = s.groups.iter().collect();
    let rank = |g: &Group| match g.kind.as_str() {
        "game" | "app" => 0,
        "background" => 1,
        _ => 2,
    };
    match a.tv_sort {
        1 => v.sort_by(|x, y| rank(x).cmp(&rank(y)).then(y.mem.cmp(&x.mem))),
        2 => v.sort_by(|x, y| rank(x).cmp(&rank(y)).then(x.name.to_lowercase().cmp(&y.name.to_lowercase()))),
        _ => v.sort_by(|x, y| rank(x).cmp(&rank(y)).then(y.cpu.partial_cmp(&x.cpu).unwrap_or(std::cmp::Ordering::Equal))),
    }
    v
}

fn keys(a: &App) -> Vec<String> {
    match a.page {
        Page::Processes => groups(a).iter().map(|g| g.id.clone()).collect(),
        Page::Startup | Page::Services => crate::pages::list_rows(a).into_iter().map(|r| r.0).collect(),
        _ => vec![],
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
    // its question (end it? · it isn't answering…): A yes, B no
    if a.sheet.is_some() {
        let r = match b {
            P::A => crate::update(a, Msg::SheetOk),
            P::X => crate::update(a, Msg::SheetForce),
            P::B => crate::update(a, Msg::CloseSheet),
            _ => Task::none(),
        };
        return Task::batch([first, r]);
    }
    // its menu: the D-pad moves, A picks, B closes
    if let Some(m) = &a.menu {
        let ok: Vec<usize> = (0..m.items.len()).filter(|i| m.items[*i].enabled && m.items[*i].act.is_some()).collect();
        let pos = ok.iter().position(|i| *i == a.tv_menu).unwrap_or(0);
        let r = match b {
            P::Up | P::Down if !ok.is_empty() => {
                a.tv_menu = ok[if b == P::Up { pos.saturating_sub(1) } else { (pos + 1).min(ok.len() - 1) }];
                hearth_ui::follow::follow()
            }
            P::A => {
                let i = a.tv_menu;
                crate::update(a, Msg::MenuPick(i))
            }
            P::B | P::Menu => crate::update(a, Msg::CloseMenu),
            _ => Task::none(),
        };
        return Task::batch([first, r]);
    }
    let ks = keys(a);
    let pg = page(a);
    let r = match tv::press(&mut a.look, b, pg, NAMES.len(), ks.len()) {
        Did::Page(i) => crate::update(a, Msg::Page(PAGES[i])),
        Did::Close => crate::update(a, Msg::Close),
        Did::Moved => {
            if let Some(k) = ks.get(a.look.focus) {
                a.sel = Some(k.clone());
            }
            hearth_ui::follow::follow()
        }
        Did::Press(b) => {
            let k = ks.get(a.look.focus).cloned();
            match (b, k) {
                (P::X, Some(k)) if a.page == Page::Processes => {
                    a.sel = Some(k);
                    crate::update(a, Msg::TopEnd)
                }
                (P::A | P::Menu, Some(k)) => {
                    // its menu (on Processes A goes straight to its details)
                    if b == P::A && a.page == Page::Processes {
                        // board 25: A goes to the app (its window to the front); its details when it has no window
                        if let Some(g) = groups(a).get(a.look.focus).filter(|g| g.kind == "app" || g.kind == "game") {
                            let (d, e, n, kk) = (g.desktop.clone(), g.exe.clone(), g.name.clone(), k.clone());
                            return Task::batch([first, Task::perform(async move { crate::goto::go(&d, &e, &n) }, move |r| Msg::Went(kk.clone(), r))]);
                        }
                        a.sel = Some(k.clone());
                        let t = crate::update(a, Msg::RowMenu(k));
                        let i = a.menu.as_ref().and_then(|m| m.items.iter().position(|it| it.label == "Go to details"));
                        return match i {
                            Some(i) => Task::batch([first, t, crate::update(a, Msg::MenuPick(i))]),
                            None => Task::batch([first, t]),
                        };
                    }
                    let t = crate::update(a, Msg::RowMenu(k));
                    a.tv_menu = a.menu.as_ref().and_then(|m| m.items.iter().position(|it| it.enabled && it.act.is_some())).unwrap_or(0);
                    t
                }
                (P::Y, _) => {
                    a.tv_sort = (a.tv_sort + 1) % SORTS.len();
                    a.look.focus = 0;
                    Task::none()
                }
                (P::B, _) => {
                    a.look.focus = 0;
                    crate::update(a, Msg::Page(Page::Processes))
                }
                _ => Task::none(),
            }
        }
    };
    Task::batch([first, r])
}

type Parts<'a> = (E<'a, Msg>, Option<E<'a, Msg>>, Vec<(&'static str, &'static str)>);

fn processes(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let gs = groups(a);
    let apps = gs.iter().filter(|g| matches!(g.kind.as_str(), "app" | "game")).count();
    let mut c = Column::new().push(tv::label(&p, fit, &format!("Apps · {apps} · by {}", SORTS[a.tv_sort])));
    let mut last = "";
    for (i, g) in gs.iter().enumerate() {
        let kind = match g.kind.as_str() {
            "app" | "game" => "",
            "background" => "Background",
            _ => "Hearth and the system",
        };
        if !kind.is_empty() && kind != last {
            c = c.push(tv::sep(&p, fit, kind));
            last = kind;
        }
        c = c.push(tv::line(&p, fit, a.look.focus == i, g.name.clone(), tv::value(&p, fit, format!("{:.1}% · {}", g.cpu, size_words(g.mem)))));
    }
    let right = gs.get(a.look.focus).map(|g| {
        let up = a.sample.as_ref().map(|s| s.uptime).unwrap_or(0);
        tv::tiles(vec![tv::tile(
            &p,
            fit,
            true,
            column![
                tv::label(&p, fit, &g.name),
                tv::kv(&p, fit, "Processor", format!("{:.1}%", g.cpu)),
                tv::kv(&p, fit, "Memory", size_words(g.mem)),
                tv::kv(&p, fit, "Graphics", format!("{:.0}%", g.gpu)),
                tv::kv(&p, fit, "Processes", g.pids.len().to_string()),
                tv::kv(&p, fit, "PC on for", hearth_ui::time::hms(up as f64)),
                tv::buttons(&p, fit, &[("X", "End task"), ("A", if g.kind == "app" || g.kind == "game" { "Go to it" } else { "Go to details" })], Some(1)),
                tv::words(&p, fit, "☰ its menu: efficiency mode, priority, keep running, open file location…"),
            ]
            .spacing(8.0),
        )])
    });
    (tv::list(c), right, vec![("A", "Go to it"), ("X", "End task"), ("Y", "Sort")])
}

fn performance(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let Some(s) = a.sample.as_ref() else { return (tv::list(Column::new().push(tv::words(&p, fit, "Reading…"))), None, vec![]) };
    let mem = if s.mem.total > 0 { 100.0 * s.mem.used as f32 / s.mem.total as f32 } else { 0.0 };
    let mut c = Column::new()
        .push(tv::tile(&p, fit, true, column![tv::label(&p, fit, &format!("Processor · {}", s.cpu.name)), tv::big(&p, fit, format!("{:.0}%", s.cpu.total)), tv::meter(&p, s.cpu.total / 100.0)].spacing(8.0)))
        .push(tv::tile(&p, fit, false, column![tv::label(&p, fit, "Memory"), tv::big(&p, fit, format!("{} of {}", size_words(s.mem.used), size_words(s.mem.total))), tv::meter(&p, mem / 100.0)].spacing(8.0)));
    for g in &s.gpus {
        let busy = g.busy.unwrap_or(0.0);
        c = c.push(tv::tile(&p, fit, false, column![tv::label(&p, fit, &format!("Graphics · {}", g.name)), tv::big(&p, fit, format!("{:.0}%{}", busy, g.temp.map(|t| format!(" · {t:.0}°C")).unwrap_or_default())), tv::meter(&p, busy / 100.0)].spacing(8.0)));
    }
    (tv::list(c), None, vec![])
}

fn list_page<'a>(a: &'a App, fit: Fit, title: &str) -> Parts<'a> {
    let p = a.p;
    let rows = crate::pages::list_rows(a);
    let mut c = Column::new().push(tv::label(&p, fit, &format!("{title} · {}", rows.len())));
    for (i, (_, cells, _)) in rows.iter().enumerate() {
        let name = cells.first().map(|x| x.text.clone()).unwrap_or_default();
        let sub: Vec<String> = cells.iter().skip(1).map(|x| x.text.clone()).filter(|x| !x.is_empty()).take(3).collect();
        c = c.push(tv::line2(&p, fit, a.look.focus == i, name, sub.join(" · "), tv::value(&p, fit, "")));
    }
    (tv::list(c), None, vec![("A", "Its menu")])
}

pub fn view(a: &App) -> E<'_, Msg> {
    let p = a.p;
    tv::view(p, move |fit| {
        let (left, mut right, hints) = match a.page {
            Page::Performance => performance(a, fit),
            Page::Startup => list_page(a, fit, "Startup apps"),
            Page::Services => list_page(a, fit, "Services"),
            _ => processes(a, fit),
        };
        if let Some(sh) = &a.sheet {
            right = Some(tv::tiles(vec![tv::tile(&p, fit, true, column![tv::label(&p, fit, &sh.title), tv::words(&p, fit, sh.text.clone()), tv::buttons(&p, fit, &[("A", "OK"), ("B", "Cancel")], Some(0)), tv::words(&p, fit, "X: end it now (if it isn't answering)")].spacing(10.0))]));
        } else if let Some(m) = &a.menu {
            let mut c = Column::new().spacing(4.0).push(tv::label(&p, fit, &m.title));
            for (i, it) in m.items.iter().enumerate() {
                if it.label.is_empty() {
                    continue;
                }
                let lab = if it.checked { format!("✓ {}", it.label) } else { it.label.clone() };
                c = c.push(tv::line(&p, fit, a.tv_menu == i, lab, tv::value(&p, fit, if it.enabled { "" } else { "can't now" })));
            }
            right = Some(tv::list(c.push(tv::words(&p, fit, "A picks · B closes"))));
        }
        Frame { mark: ("TM", rgb("#5ec8ff"), rgb("#3a55a0")), name: "Task Manager", sub: "What's running".into(), pages: tv::names(&NAMES), page: page(a), left, right, hints, toast: a.look.toast, said: a.note.clone() }
    })
}
