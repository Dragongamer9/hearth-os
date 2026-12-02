//! Resource Monitor's controller view (the approved board docs/mockups/controller-views/19-resmon.png, checklist
//! docs/mockups/checklists/controller-views.md): Your PC, Processor, Memory, Disk, Network and Graphics, drawn with
//! the shared kit (hearth_oss_kit_a::tv). Right now (processor, memory, graphics, disk) and what's using the most,
//! sorted by what the page is about (Y changes it); the program picked can be ended (X, then A to say yes). It
//! switches on by itself when a controller is used and back with the mouse, touch or keys.

use crate::{arr, f, gid_of, s, App, Msg, Tab};
use hearth_oss_kit_a::pad::Button as P;
use hearth_oss_kit_a::tv::{self, Did, Fit, Frame};
use hearth_oss_kit_a::{rgb, E};
use iced::widget::{column, Column};
use iced::Task;
use serde_json::Value;

const NAMES: [&str; 6] = ["Your PC", "Processor", "Memory", "Disk", "Network", "Graphics"];
const TABS: [Tab; 6] = [Tab::Pc, Tab::Cpu, Tab::Memory, Tab::Disk, Tab::Network, Tab::Gpu];
const SORTS: [&str; 3] = ["processor", "memory", "name"];

fn page(a: &App) -> usize {
    TABS.iter().position(|t| *t == a.tab).unwrap_or(0)
}

/// The programs, the most first, by what the page is about (or Y's pick).
fn top(a: &App) -> Vec<&Value> {
    let mut v: Vec<&Value> = a.groups().iter().collect();
    let by = match (a.tv_sort, a.tab) {
        (0, Tab::Memory) | (1, _) => "mem",
        (2, _) => "",
        _ => "cpu",
    };
    if by.is_empty() {
        v.sort_by(|x, y| s(x, "name").to_lowercase().cmp(&s(y, "name").to_lowercase()));
    } else {
        v.sort_by(|x, y| f(y, by).partial_cmp(&f(x, by)).unwrap_or(std::cmp::Ordering::Equal));
    }
    v
}

pub fn press(a: &mut App, b: P) -> Task<Msg> {
    let mut first = Task::none();
    if a.look.pressed() {
        first = tv::after(6, Msg::ToastOff);
    }
    if !a.look.on {
        return first;
    }
    // asked whether to end a program: A says yes, B no
    if a.ask_end.is_some() {
        let r = match b {
            P::A => crate::update(a, Msg::EndYes),
            P::B | P::X => crate::update(a, Msg::EndNo),
            _ => Task::none(),
        };
        return Task::batch([first, r]);
    }
    let n = top(a).len();
    let pg = page(a);
    let r = match tv::press(&mut a.look, b, pg, NAMES.len(), n) {
        Did::Page(i) => crate::update(a, Msg::Tab(TABS[i])),
        Did::Close => crate::update(a, Msg::Close),
        Did::Moved => hearth_ui::follow::follow(),
        Did::Press(b) => act(a, b),
    };
    Task::batch([first, r])
}

fn act(a: &mut App, b: P) -> Task<Msg> {
    let gid = top(a).get(a.look.focus).map(|g| gid_of(g));
    match b {
        P::X => match gid.and_then(|g| a.prog_of(&g)) {
            Some(pr) => {
                a.ask_end = Some(pr);
                Task::none()
            }
            None => Task::none(),
        },
        P::Y => {
            a.tv_sort = (a.tv_sort + 1) % SORTS.len();
            a.look.focus = 0;
            Task::none()
        }
        P::A => match gid {
            // its details: the Processor page with it picked
            Some(g) => {
                let i = a.look.focus;
                let t = if a.tab == Tab::Pc { crate::update(a, Msg::Tab(Tab::Cpu)) } else { Task::none() };
                let table = format!("{:?}", a.tab).to_lowercase();
                Task::batch([t, crate::update(a, Msg::Pick(table, i, g))])
            }
            None => Task::none(),
        },
        P::Menu => crate::update(a, Msg::Pause),
        P::B => {
            a.look.focus = 0;
            crate::update(a, Msg::Tab(Tab::Pc))
        }
        _ => Task::none(),
    }
}

fn pct(v: f64) -> String {
    format!("{:.0}%", v.max(0.0))
}

pub fn view(a: &App) -> E<'_, Msg> {
    let p = a.p;
    tv::view(p, move |fit: Fit| {
        let d = a.sample.as_deref().cloned().unwrap_or(Value::Null);
        let cpu = f(d.get("cpu").unwrap_or(&Value::Null), "total");
        let mb = d.get("memBar").cloned().unwrap_or(Value::Null);
        let mem = if f(&mb, "total") > 0.0 { 100.0 * f(&mb, "inUse") / f(&mb, "total") } else { 0.0 };
        let gpu = arr(&d, "gpus").first().map(|g| f(g, "busy")).unwrap_or(0.0);
        let disk = arr(&d, "disks").iter().map(|x| f(x, "active")).fold(0.0, f64::max);
        let now = tv::tile(
            &p,
            fit,
            true,
            column![
                tv::label(&p, fit, if a.paused { "Right now · paused (☰ goes on)" } else { "Right now" }),
                tv::kv(&p, fit, "Processor", pct(cpu)),
                tv::meter(&p, (cpu / 100.0) as f32),
                tv::kv(&p, fit, "Memory", pct(mem)),
                tv::meter(&p, (mem / 100.0) as f32),
                tv::kv(&p, fit, "Graphics", pct(gpu)),
                tv::meter(&p, (gpu / 100.0) as f32),
                tv::kv(&p, fit, "Disk", pct(disk)),
                tv::meter(&p, (disk / 100.0) as f32),
            ]
            .spacing(8.0),
        );
        let progs = top(a);
        // board 19: right now on the left (a lit tile), what's using the most on the right with End task under it
        let mut c = Column::new().spacing(8.0).push(tv::label(&p, fit, &format!("Using the most · by {}", SORTS[a.tv_sort])));
        for (i, g) in progs.iter().enumerate().take(60) {
            let v = format!("{:.1}% · {:.0} MB", f(g, "cpu"), f(g, "mem") / 1048576.0);
            c = c.push(tv::line(&p, fit, a.look.focus == i, s(g, "name").to_string(), tv::value(&p, fit, v)));
        }
        let right = match &a.ask_end {
            Some(pr) => tv::tiles(vec![tv::tile(&p, fit, true, column![tv::label(&p, fit, "End it?"), tv::big(&p, fit, pr.name.clone()), tv::words(&p, fit, "Anything not saved in it is lost."), tv::buttons(&p, fit, &[("A", "End task"), ("B", "Keep it")], Some(0))].spacing(10.0))]),
            None => tv::tiles(vec![tv::tile(&p, fit, false, c.push(tv::buttons(&p, fit, &[("X", "End task")], None)).push(tv::words(&p, fit, a.toast.clone())))]),
        };
        Frame { mark: ("RE", rgb("#5ec8ff"), rgb("#3a55a0")), name: "Resource Monitor", sub: "What this device is doing".into(), pages: tv::names(&NAMES), page: page(a), left: tv::list(Column::new().push(now)), right: Some(right), hints: vec![("A", "Details"), ("X", "End task"), ("Y", "Sort")], toast: a.look.toast, said: a.err.clone() }
    })
}
