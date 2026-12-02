//! System Restore's controller view (the approved board docs/mockups/controller-views/21-system-restore.png,
//! checklist docs/mockups/checklists/controller-views.md): Restore points and Settings, drawn with the shared kit
//! (hearth_oss_kit_a::tv). Pick a point, see what changes (X), restore (A, then its own question: ◀ ▶ and A), make a
//! point now (Y). It never restarts by itself: Restart now is a button you press. It switches on by itself when a
//! controller is used and back with the mouse, touch or keys.

use crate::{n, point_name, s, App, Msg, Phase};
use hearth_oss_kit_a::pad::Button as P;
use hearth_oss_kit_a::tv::{self, Did, Fit, Frame};
use hearth_oss_kit_a::{rgb, E};
use hearth_ui::time;
use iced::widget::{column, Column};
use iced::Task;

const NAMES: [&str; 2] = ["Restore points", "Settings"];

fn asking(a: &App) -> bool {
    matches!(a.phase, Phase::Confirm | Phase::Changes | Phase::Done)
}

pub fn press(a: &mut App, b: P) -> Task<Msg> {
    let mut first = Task::none();
    if a.look.pressed() {
        first = tv::after(6, Msg::ToastOff);
    }
    if !a.look.on {
        return first;
    }
    // its own question (Restore? · What changes · Done): ◀ ▶ between its buttons, A presses one, B cancels
    if asking(a) {
        let bs = a.dlg_buttons();
        let r = match b {
            P::Left => {
                a.dlg = a.dlg.saturating_sub(1);
                Task::none()
            }
            P::Right => {
                a.dlg = (a.dlg + 1).min(bs.len().saturating_sub(1));
                Task::none()
            }
            P::A => match bs.get(a.dlg).copied() {
                Some(x) => crate::update(a, Msg::Dlg(x)),
                None => Task::none(),
            },
            P::B => crate::update(a, Msg::Dlg("cancel")),
            _ => Task::none(),
        };
        return Task::batch([first, r]);
    }
    if a.phase == Phase::Working {
        return first;
    }
    let n = if a.tv_page == 0 { a.points().len() } else { 1 };
    let r = match tv::press(&mut a.look, b, a.tv_page, NAMES.len(), n) {
        Did::Page(i) => {
            a.tv_page = i;
            Task::none()
        }
        Did::Close => crate::update(a, Msg::Close),
        Did::Moved => {
            let t = if a.tv_page == 0 { crate::update(a, Msg::Pick(a.look.focus)) } else { Task::none() };
            Task::batch([t, hearth_ui::follow::follow()])
        }
        Did::Press(b) => match (a.tv_page, b) {
            (0, P::A) => {
                a.dlg = 0;
                crate::update(a, Msg::AskRestore)
            }
            (0, P::X) => {
                a.dlg = 0;
                crate::update(a, Msg::SeeChanges)
            }
            (_, P::Y) => crate::update(a, Msg::MakePoint),
            (1, P::A | P::Left | P::Right) => crate::update(a, Msg::ToggleOlder),
            (_, P::B) => {
                a.tv_page = 0;
                Task::none()
            }
            _ => Task::none(),
        },
    };
    Task::batch([first, r])
}

pub fn view(a: &App) -> E<'_, Msg> {
    let p = a.p;
    tv::view(p, move |fit: Fit| {
        let pts = a.points();
        let (left, right, hints): (E<'_, Msg>, Option<E<'_, Msg>>, Vec<(&str, &str)>) = if a.tv_page == 1 {
            let c = Column::new().push(tv::label(&p, fit, "Settings")).push(tv::line(&p, fit, true, "Show older restore points", tv::on_off::<Msg>(&p, a.show_older)));
            (tv::list(c), None, vec![("A", "On / off")])
        } else {
            let mut c = Column::new().push(tv::label(&p, fit, "Restore points"));
            for (i, pt) in pts.iter().enumerate() {
                let when = time::when(n(pt, "created"));
                let now = i == 0 && s(pt, "kind") == "now";
                c = c.push(tv::line2(&p, fit, a.look.focus == i, point_name(pt), when, tv::value(&p, fit, if now { "Running now" } else { "" })));
            }
            if pts.is_empty() {
                c = c.push(tv::words(&p, fit, if a.phase == Phase::Loading { "Looking…" } else { "No restore points yet: Y makes one." }));
            }
            let cur = a.cur();
            let ch = cur.as_ref().map(|c| n(c, "changed")).unwrap_or(0);
            let mut w = column![tv::label(&p, fit, "What will change")].spacing(8.0);
            if a.version_goes_back() {
                let to = cur.as_ref().map(|c| s(c.get("plan").unwrap_or(&serde_json::Value::Null), "to")).unwrap_or_default();
                w = w.push(tv::kv(&p, fit, "Hearth", format!("back to {to}")));
            }
            w = w.push(tv::kv(&p, fit, "Settings changed since", ch.to_string()));
            w = w.push(tv::kv(&p, fit, "Your files", "stay"));
            w = w.push(tv::kv(&p, fit, "Apps you installed", "stay"));
            w = w.push(tv::buttons(&p, fit, &[("A", "Restore"), ("Y", "Make one now")], Some(0)));
            w = w.push(tv::words(&p, fit, "X shows the settings that go back"));
            let mut tiles = vec![tv::tile(&p, fit, true, w)];
            if asking(a) || a.phase == Phase::Working {
                let mut q = Column::new().spacing(8.0).push(tv::label(&p, fit, match a.phase {
                    Phase::Confirm => "Restore to this point?",
                    Phase::Changes => "Settings that go back",
                    Phase::Working => "Working… don't turn the PC off",
                    _ => "Done",
                }));
                if a.phase == Phase::Changes {
                    for c in a.change_list.iter().take(if fit.compact { 6 } else { 12 }) {
                        q = q.push(tv::kv(&p, fit, s(c, "key"), format!("{} → {}", s(c, "now"), s(c, "then"))));
                    }
                } else if a.phase == Phase::Done {
                    q = q.push(tv::words(&p, fit, a.done.clone()));
                }
                let bs = a.dlg_buttons();
                let labels: Vec<String> = bs
                    .iter()
                    .map(|b| match *b {
                        "go" => a.go_label().to_string(),
                        "settings" => "Only the settings".to_string(),
                        "restart" => "Restart now".to_string(),
                        "ok" => "OK".to_string(),
                        _ => "Cancel".to_string(),
                    })
                    .collect();
                for (i, l) in labels.into_iter().enumerate() {
                    q = q.push(tv::button(&p, fit, if a.dlg == i { "A" } else { "◀▶" }, &l, a.dlg == i));
                }
                tiles.insert(0, tv::tile(&p, fit, true, q));
            }
            (tv::list(c), Some(tv::tiles(tiles)), vec![("A", "Restore"), ("Y", "Make one"), ("X", "See changes")])
        };
        Frame { mark: ("SR", rgb("#ffd36b"), rgb("#b06a1e")), name: "System Restore", sub: "Go back to how things were".into(), pages: tv::names(&NAMES), page: a.tv_page, left, right, hints, toast: a.look.toast, said: a.error.clone() }
    })
}
