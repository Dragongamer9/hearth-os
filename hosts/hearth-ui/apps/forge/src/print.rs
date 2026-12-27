//! Send it to › your 3D printers (docs/PRINTERS.md): each network printer of yours (Settings › Hearth › 3D printers)
//! gets its own line next to Hearth CAD's, with its live state. Choosing it makes the model's STL (the same
//! print options as Hearth CAD's: solid, flat bottom, hollow), slices it with OrcaSlicer's own command line and the
//! printer's own OrcaSlicer profiles, and shows a summary (time, filament, size in inches, which printer). Only Print
//! on that summary uploads it and starts it. The work is hearth_ui::printers' helper; nothing here keeps a state.

use crate::{forge, k, App, Msg};
use hearth_oss::w::{self, Sz};
use hearth_ui::printers;
use hearth_ui::run;
use hearth_ui::ui::{self, t};
use iced::widget::{column, container, row, Column, Space};
use iced::{Element, Length, Padding, Task};
use serde_json::Value;

#[derive(Debug, Clone)]
pub enum PMsg {
    List(Value),
    /// Gravesleep and Noclip Protocol: their projects are on this PC
    Games(Option<(bool, bool)>),
    States(Value),
    Poll,
    Prepare(String),
    Sliced(Value),
    Go,
    Printed(Value),
    Close,
    GetOrca,
    Settings,
}

#[derive(Default)]
pub struct PState {
    pub list: Vec<Value>,
    pub gravesleep: bool,
    pub noclip: bool,
    pub live: std::collections::HashMap<String, Value>,
    /// what's under way, in words ("Slicing for the Adventurer 5M…")
    pub doing: String,
    /// the summary waiting for Print, or what went wrong (with its own buttons)
    pub job: Option<Value>,
    pub printer: String,
}

pub fn load() -> Task<Msg> {
    Task::perform(printers::call(printers::args(&["list"]), None), |v| Msg::Print(PMsg::List(v)))
}

/// Looked for once at the start, and again when a project's folder is chosen.
pub fn games(godot: String, o3de: String) -> Task<Msg> {
    Task::perform(crate::forge::bg(move || crate::forge::games_here(&godot, &o3de)), |v| Msg::Print(PMsg::Games(v)))
}

fn poll() -> Task<Msg> {
    Task::perform(printers::call(printers::args(&["states"]), None), |v| Msg::Print(PMsg::States(v)))
}

/// Asked again every 15 s only while a network printer is on the list (no printers, no timer).
pub fn ticking(a: &App) -> bool {
    a.pr.list.iter().any(|p| p.get("kind").and_then(Value::as_str) == Some("flashforge-5m"))
}

pub fn update(a: &mut App, m: PMsg) -> Task<Msg> {
    match m {
        PMsg::Games(v) => (a.pr.gravesleep, a.pr.noclip) = v.unwrap_or_default(),
        PMsg::List(v) => {
            a.pr.list = v.get("printers").and_then(Value::as_array).cloned().unwrap_or_default();
            if ticking(a) {
                return poll();
            }
        }
        PMsg::States(v) => {
            for s in v.get("printers").and_then(Value::as_array).cloned().unwrap_or_default() {
                if let Some(id) = s.get("id").and_then(Value::as_str) {
                    a.pr.live.insert(id.to_string(), s.clone());
                }
            }
        }
        PMsg::Poll => return poll(),
        PMsg::Prepare(id) => return prepare(a, id),
        PMsg::Sliced(v) => {
            a.pr.doing.clear();
            a.pr.job = Some(v);
        }
        PMsg::Go => {
            let Some(job) = a.pr.job.as_ref().and_then(|j| j.get("job")).and_then(Value::as_str).map(str::to_string) else { return Task::none() };
            a.pr.doing = format!("Sending it to the {}…", name_of(a, &a.pr.printer));
            a.pr.job = None;
            return Task::perform(printers::call(printers::args(&["print", a.pr.printer.as_str(), job.as_str()]), None), |v| Msg::Print(PMsg::Printed(v)));
        }
        PMsg::Printed(v) => {
            a.pr.doing.clear();
            if v.get("ok").and_then(Value::as_bool) == Some(true) {
                if let Some(s) = v.get("state") {
                    a.pr.live.insert(a.pr.printer.clone(), s.clone());
                }
                a.said = format!("Printing on the {}: {}.", name_of(a, &a.pr.printer), v.get("sent").and_then(Value::as_str).unwrap_or(""));
            } else {
                a.pr.job = Some(v);
            }
        }
        PMsg::Close => {
            a.pr.job = None;
            a.pr.doing.clear();
        }
        PMsg::GetOrca => run::detached(&["sh", "-c", &format!("PATH=\"$HOME/.local/bin:$PATH\"; exec hearth-store-app --page {}", printers::ORCA_STORE)]),
        PMsg::Settings => run::detached(&["sh", "-c", "PATH=\"$HOME/.local/bin:$PATH\"; exec hearth-settings-app --page printers3d"]),
    }
    Task::none()
}

fn name_of(a: &App, id: &str) -> String {
    a.pr.list.iter().find(|p| p.get("id").and_then(Value::as_str) == Some(id)).and_then(|p| p.get("name").and_then(Value::as_str)).unwrap_or("printer").to_string()
}

/// The STL (Hearth CAD's print options), then OrcaSlicer: the summary comes back for Print.
fn prepare(a: &mut App, id: String) -> Task<Msg> {
    let Some(it) = a.shown().cloned() else {
        a.said = "Make a model first.".into();
        return Task::none();
    };
    let mid = it.get("id").and_then(Value::as_str).unwrap_or("").to_string();
    let height = forge::real_size_m(it.pointer("/ask/realSize").and_then(Value::as_str).unwrap_or(""));
    let (solid, flat, hollow) = (a.prefs.b("solid", false), a.prefs.b("flat", false), a.prefs.b("hollow", false));
    let base = a.base.clone();
    a.pr.printer = id.clone();
    a.pr.job = None;
    a.pr.doing = format!("Slicing it for the {} with OrcaSlicer…", name_of(a, &id));
    Task::perform(
        forge::bg(move || -> Value {
            let d = match forge::ensure_local(&base, &mid) {
                Ok(d) => d,
                Err(e) => return serde_json::json!({"ok": false, "why": "export", "error": e}),
            };
            let out = d.join("exports").join(format!("{mid}.stl"));
            let mut args: Vec<String> = vec!["export".into(), d.to_string_lossy().into(), "stl".into(), out.to_string_lossy().into()];
            if solid {
                args.push("--solid".into());
            }
            if flat {
                args.push("--flat".into());
            }
            if hollow {
                args.extend(["--hollow".into(), "2".into()]);
            }
            if height > 0.0 {
                args.extend(["--height".into(), format!("{height}")]);
            }
            let refs: Vec<&str> = args.iter().map(String::as_str).collect();
            let o = run::blocking(&forge::helper_argv(&refs));
            if !o.ok {
                let e = o.json().and_then(|j| j.get("error").and_then(Value::as_str).map(str::to_string)).unwrap_or_else(|| o.why());
                return serde_json::json!({"ok": false, "why": "export", "error": format!("The STL couldn't be made: {e}")});
            }
            let stl = out.to_string_lossy().to_string();
            printers::blocking(&["slice", stl.as_str(), "--printer", id.as_str()], None)
        }),
        |v| Msg::Print(PMsg::Sliced(v.unwrap_or_else(|| serde_json::json!({"ok": false, "error": "It stopped."})))),
    )
}

fn line<'a>(a: &App, p: &Value) -> Element<'a, Msg> {
    let pal = a.p;
    let id = p.get("id").and_then(Value::as_str).unwrap_or("").to_string();
    let name = p.get("name").and_then(Value::as_str).unwrap_or("Printer").to_string();
    let live = a.pr.live.get(&id);
    let (sub, bad) = match live {
        None => ("Looking at it…".to_string(), false),
        Some(s) => (printers::line(s), s.get("ok").and_then(Value::as_bool) != Some(true)),
    };
    // as Send it to's other rows draw (k::target): its name in bold, "print it ›", and under it what it's doing now;
    // a stop for the keys and the controller (red flag 21)
    let head = iced::widget::Row::new()
        .push(hearth_ui::ui::tb(name, 14.0, pal.text))
        .push(Space::new().width(Length::Fill).height(Length::Fixed(1.0)))
        .push(t("print it ›", 13.0, pal.muted))
        .spacing(8.0)
        .align_y(iced::Center);
    let body = column![head, t(sub, 12.0, if bad { pal.danger } else { pal.muted })].spacing(3.0);
    let c = container(body).padding(Padding { top: 10.0, right: 14.0, bottom: 10.0, left: 14.0 }).width(Length::Fill).style(move |_: &iced::Theme| container::Style {
        background: Some(iced::Background::Color(hearth_ui::Pal::a(pal.text, if pal.dark { 0.05 } else { 0.06 }))),
        border: iced::Border { color: hearth_ui::Pal::a(pal.text, 0.12), width: 1.0, radius: pal.r(12.0).into() },
        ..container::Style::default()
    });
    k::click(c, Msg::Print(PMsg::Prepare(id)), pal.r(12.0))
}

/// Hearth CAD's line: with the name of your printer it's for, when you have one Hearth can't talk to.
pub fn cad_label(list: &[Value]) -> String {
    match list.iter().find(|p| p.get("kind").and_then(Value::as_str) == Some("chiron")).and_then(|p| p.get("name").and_then(Value::as_str)) {
        Some(n) => format!("Hearth CAD · {n}"),
        None => "Hearth CAD".into(),
    }
}

/// The lines for "Send it to": every network printer, after Hearth CAD's line.
pub fn targets(a: &App) -> Vec<Element<'_, Msg>> {
    a.pr.list.iter().filter(|p| p.get("kind").and_then(Value::as_str) == Some("flashforge-5m")).map(|p| line(a, p)).collect()
}

/// Under the targets: what's under way, the summary with Print, or what went wrong with a way on.
pub fn panel(a: &App) -> Option<Element<'_, Msg>> {
    let p = a.p;
    if !a.pr.doing.is_empty() {
        return Some(t(a.pr.doing.clone(), 12.0, p.muted).into());
    }
    let j = a.pr.job.as_ref()?;
    let mut c = Column::new().spacing(6.0);
    if j.get("ok").and_then(Value::as_bool) == Some(true) {
        c = c.push(w::cap(&p, "Ready to print"));
        for (k, v) in printers::summary(j) {
            c = c.push(row![container(t(k, 12.0, p.muted)).width(Length::Fixed(70.0)), t(v, 12.0, p.text)].spacing(8.0));
        }
        let fits = j.get("fits").and_then(Value::as_bool) != Some(false);
        let busy = a.pr.live.get(&a.pr.printer).map(printers::busy).unwrap_or(false);
        let mut buttons = row![k::chip(&p, "Print", true, Sz::Md, (fits && !busy).then_some(Msg::Print(PMsg::Go))), k::chip_x(&p, "Not now", false, true, Sz::Md, Some(Msg::Print(PMsg::Close)))].spacing(8.0);
        if !fits {
            buttons = buttons.push(t("Too big for the bed: change Real size, then try again.", 12.0, p.danger));
        } else if busy {
            buttons = buttons.push(t("The printer is busy with another job.", 12.0, p.danger));
        }
        c = c.push(ui::gap(1.0, 4.0)).push(buttons);
    } else {
        c = c.push(t(j.get("error").and_then(Value::as_str).unwrap_or("That didn't work.").to_string(), 12.0, p.danger));
        let why = j.get("why").and_then(Value::as_str).unwrap_or("");
        let mut buttons = iced::widget::Row::new().spacing(8.0);
        if why == "no-slicer" || why == "no-profile" {
            buttons = buttons.push(k::chip(&p, "Get OrcaSlicer", true, Sz::Md, Some(Msg::Print(PMsg::GetOrca))));
        }
        if matches!(why, "no-code" | "wrong-code" | "wrong-serial" | "lan-mode") {
            buttons = buttons.push(k::chip(&p, "Open 3D printers settings", true, Sz::Md, Some(Msg::Print(PMsg::Settings))));
        }
        buttons = buttons.push(k::chip_x(&p, "Try again", false, true, Sz::Md, Some(Msg::Print(PMsg::Prepare(a.pr.printer.clone())))));
        buttons = buttons.push(k::chip_x(&p, "Not now", false, true, Sz::Md, Some(Msg::Print(PMsg::Close))));
        c = c.push(buttons);
    }
    Some(container(c).padding(10.0).width(Length::Fill).style(hearth_oss_kit_a::glass_box(&p, p.text, p.panel, p.r(10.0), Some((p.line, 1.0)))).into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_game_is_named_only_where_its_project_is() {
        let d = std::env::temp_dir().join(format!("forge-games-{}", std::process::id()));
        std::fs::create_dir_all(d.join("mine")).unwrap();
        std::fs::create_dir_all(d.join("his")).unwrap();
        std::fs::write(d.join("mine/project.godot"), "config/name=\"My game\"").unwrap();
        std::fs::write(d.join("his/project.godot"), "config/name=\"Gravesleep\"").unwrap();
        let (mine, his) = (d.join("mine"), d.join("his"));
        assert_eq!(crate::forge::games_here(&mine.to_string_lossy(), &mine.to_string_lossy()), (false, false));
        assert_eq!(crate::forge::games_here(&his.to_string_lossy(), &mine.to_string_lossy()), (true, false));
        assert_eq!((crate::forge::called(&mine), crate::forge::called(&his)), ("your Godot project", "Gravesleep"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn hearth_cad_has_your_printers_name_and_nobody_elses() {
        assert_eq!(cad_label(&[]), "Hearth CAD");
        assert_eq!(cad_label(&[json!({"id": "ff5m-a", "kind": "flashforge-5m", "name": "Garage 5M"})]), "Hearth CAD");
        assert_eq!(cad_label(&[json!({"id": "stl-ender-3", "kind": "chiron", "name": "Ender 3"})]), "Hearth CAD · Ender 3");
    }
}
