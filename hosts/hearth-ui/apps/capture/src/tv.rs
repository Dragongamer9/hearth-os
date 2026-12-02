//! Capture's controller view (the approved board docs/mockups/controller-views/02-capture.png, checklist
//! docs/mockups/checklists/controller-views.md): Take, Recent, Record and Settings, drawn with the shared kit
//! (hearth_oss_kit_a::tv). It switches on by itself when a controller is used and back with the mouse, touch or keys.

use crate::{App, Msg, MODES};
use hearth_oss_kit_a::pad::Button as P;
use hearth_oss_kit_a::tv::{self, Did, Fit, Frame};
use hearth_oss_kit_a::{rgb, E};
use hearth_ui::ui::tb;
use iced::widget::text::Wrapping;
use iced::widget::{column, container, image, Column, Row, Space};
use iced::{Length, Task};
use serde_json::Value;

const NAMES: [&str; 4] = ["Take", "Recent", "Record", "Settings"];
const TAKE: [(&str, &str, &str); 5] = [
    ("area", "An area", "draw a box with the stick"),
    ("window", "The window in front", "the one you used last"),
    ("screen", "This screen", ""),
    ("all", "Every screen", "all of them at once"),
    ("scroll", "A scrolling capture", "the page scrolls by itself"),
];
const DELAYS: [i64; 4] = [0, 3, 5, 10];

fn delay_words(d: i64) -> String {
    if d == 0 {
        "No wait".into()
    } else {
        format!("{d} s")
    }
}

/// After it's taken: open the editor (on unless you turn it off), copy it (off unless you turn it on).
pub fn open_editor(a: &App) -> bool {
    a.prefs.get("openEditor").and_then(Value::as_bool) != Some(false)
}
pub fn copy_after(a: &App) -> bool {
    a.prefs.get("copyAfter").and_then(Value::as_bool) == Some(true)
}

fn name_of(path: &str) -> String {
    let n = std::path::Path::new(path).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let n = n.replace(['-', '_'], " ");
    let clip = path.ends_with(".mp4") || path.ends_with(".webm") || path.ends_with(".mkv");
    if clip {
        "Clip".into()
    } else if n.to_lowercase().starts_with("screenshot") || n.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false) {
        "Screenshot".into()
    } else {
        n
    }
}

fn rows(a: &App) -> usize {
    match a.tv_page {
        0 => TAKE.len() + 3,
        1 => a.recent.len(),
        2 => 1,
        _ => 5,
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
    let n = rows(a);
    let r = match tv::press(&mut a.look, b, a.tv_page, NAMES.len(), n) {
        Did::Page(i) => {
            a.tv_page = i;
            if i == 1 {
                a.load_recent_now()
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

fn step_delay(a: &mut App, next: bool) -> Task<Msg> {
    let i = DELAYS.iter().position(|d| *d == a.delay()).unwrap_or(0);
    crate::update(a, Msg::SetDelay(DELAYS[tv::turn(i, DELAYS.len(), next)]))
}

fn toggle(a: &mut App, k: &str, now: bool) -> Task<Msg> {
    a.set_pref_pub(k, Value::from(!now));
    Task::none()
}

fn act(a: &mut App, b: P) -> Task<Msg> {
    let f = a.look.focus;
    let sel_recent = a.recent.get(if a.tv_page == 1 { f } else { 0 }).map(|i| i.path.clone());
    match (a.tv_page, b) {
        (0, P::A) if f < TAKE.len() => crate::update(a, Msg::TakeMode(TAKE[f].0)),
        (0, P::A | P::Left | P::Right) if f >= TAKE.len() => match f - TAKE.len() {
            0 => toggle(a, "openEditor", open_editor(a)),
            1 => toggle(a, "copyAfter", copy_after(a)),
            _ => step_delay(a, b != P::Left),
        },
        (0 | 2, P::Y) | (2, P::A) => crate::update(a, Msg::Record),
        (0, P::X) | (1, P::A) => match sel_recent {
            Some(p) => crate::update(a, Msg::RecentEdit(p)),
            None => Task::none(),
        },
        (1, P::X) => match sel_recent {
            Some(p) => crate::update(a, Msg::RecentCopy(p)),
            None => Task::none(),
        },
        (1, P::Y) => match sel_recent {
            Some(p) => crate::update(a, Msg::RecentFolder(p)),
            None => Task::none(),
        },
        (1, P::Menu) => match sel_recent {
            Some(p) => crate::update(a, Msg::RecentForget(p)),
            None => Task::none(),
        },
        (3, P::A | P::Left | P::Right) => match f {
            0 => step_delay(a, b != P::Left),
            1 => crate::update(a, Msg::TogglePointer),
            2 => crate::update(a, Msg::ToggleScrollAuto),
            3 => toggle(a, "openEditor", open_editor(a)),
            _ => toggle(a, "copyAfter", copy_after(a)),
        },
        (_, P::B) => {
            a.look.focus = 0;
            a.tv_page = 0;
            Task::none()
        }
        _ => Task::none(),
    }
}

fn thumb<'a>(a: &'a App, fit: Fit, path: &str, h: f32, sel: bool, label: String) -> E<'a, Msg> {
    let p = a.p;
    let inner: E<'a, Msg> = match a.thumbs.get(path) {
        Some(hd) => image(hd.clone()).content_fit(iced::ContentFit::Cover).width(Length::Fill).height(Length::Fixed(h)).into(),
        None => container(Space::new()).width(Length::Fill).height(Length::Fixed(h)).style(hearth_ui::ui::boxed(hearth_ui::Pal::mix(p.panel, p.accent, 0.1), 0.0, None)).into(),
    };
    let lab = container(tb(label, fit.s(17.0), p.text).wrapping(Wrapping::None)).width(Length::Fill).height(Length::Fixed(h)).align_y(iced::alignment::Vertical::Bottom).padding(14.0);
    let c: E<'a, Msg> = container(iced::widget::stack![inner, lab]).clip(true).width(Length::FillPortion(1)).style(hearth_ui::ui::boxed(p.panel, p.r(14.0), Some((if sel { p.accent } else { p.line }, if sel { 3.0 } else { 1.0 })))).into();
    if sel {
        hearth_ui::follow::focused(c)
    } else {
        c
    }
}

fn recent_grid(a: &App, fit: Fit, sel: Option<usize>) -> E<'_, Msg> {
    let p = a.p;
    let mut grid = Column::new().spacing(12.0).push(tv::label(&p, fit, "Recent"));
    let items: Vec<_> = a.recent.iter().take(4).collect();
    for (ci, pair) in items.chunks(2).enumerate() {
        let mut r = Row::new().spacing(12.0);
        for (j, it) in pair.iter().enumerate() {
            let label = format!("{} · {}", name_of(&it.path), hearth_ui::time::clock(it.time));
            r = r.push(thumb(a, fit, &it.path, if fit.compact { 110.0 } else { 170.0 }, sel == Some(ci * 2 + j), label));
        }
        if pair.len() == 1 {
            r = r.push(Space::new().width(Length::FillPortion(1)));
        }
        grid = grid.push(r);
    }
    if items.is_empty() {
        grid = grid.push(tv::words(&p, fit, "Your screenshots and clips show here."));
    }
    tv::tile(&p, fit, false, grid)
}

type Parts<'a> = (E<'a, Msg>, Option<E<'a, Msg>>, Vec<(&'static str, &'static str)>);

fn take_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let f = a.look.focus;
    let mut shots = Column::new().spacing(6.0).push(tv::label(&p, fit, "Take a screenshot"));
    for (i, (_, name, sub)) in TAKE.iter().enumerate() {
        shots = shots.push(tv::line(&p, fit, f == i, *name, tv::value(&p, fit, *sub)));
    }
    let n = TAKE.len();
    let after = column![
        tv::label(&p, fit, "After it's taken"),
        tv::line(&p, fit, f == n, "Open the editor", tv::on_off(&p, open_editor(a))),
        tv::line(&p, fit, f == n + 1, "Copy it", tv::on_off(&p, copy_after(a))),
        tv::line(&p, fit, f == n + 2, "Wait before taking", tv::choice(&p, fit, delay_words(a.delay()))),
    ]
    .spacing(6.0);
    let left = tv::list(Column::new().push(tv::tile(&p, fit, false, shots)).push(tv::tile(&p, fit, false, after)));
    (left, Some(tv::tiles(vec![recent_grid(a, fit, None)])), vec![("A", "Take it"), ("Y", "Record"), ("X", "Open")])
}

fn recent_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let mut c = Column::new();
    for (i, it) in a.recent.iter().enumerate() {
        c = c.push(tv::line2(&p, fit, a.look.focus == i, name_of(&it.path), format!("{} · {} × {}", hearth_ui::time::when(it.time), it.w, it.h), tv::value(&p, fit, "")));
    }
    if a.recent.is_empty() {
        c = c.push(tv::words(&p, fit, "Nothing taken yet: LB goes back to Take."));
    }
    let sel = a.recent.get(a.look.focus).map(|i| i.path.clone()).unwrap_or_default();
    let right = tv::tiles(vec![tv::tile(&p, fit, true, column![tv::label(&p, fit, "This one"), thumb(a, fit, &sel, if fit.compact { 150.0 } else { 240.0 }, false, name_of(&sel)), tv::buttons(&p, fit, &[("A", "Open"), ("X", "Copy")], Some(0)), tv::words(&p, fit, "Y opens its folder · ☰ forgets it (the file stays)")].spacing(10.0))]);
    (tv::list(c), Some(right), vec![("A", "Open"), ("X", "Copy"), ("Y", "Folder"), ("☰", "Forget")])
}

fn record_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let has = a.has_recorder();
    let left = tv::list(Column::new().push(tv::tile(
        &p,
        fit,
        true,
        column![
            tv::label(&p, fit, "Record the screen"),
            tv::big(&p, fit, if has { "Hearth Recorder" } else { "No recorder yet" }),
            tv::words(&p, fit, if has { "Records the screen with its sound; the same button stops it" } else { "Get Hearth Recorder in the Hearth Store to record clips" }),
            tv::button(&p, fit, "A", "Record", a.look.focus == 0),
        ]
        .spacing(10.0),
    )));
    (left, Some(tv::tiles(vec![recent_grid(a, fit, None)])), vec![("A", "Record")])
}

fn settings_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let f = a.look.focus;
    let c = Column::new()
        .push(tv::line(&p, fit, f == 0, "Wait before taking", tv::choice(&p, fit, delay_words(a.delay()))))
        .push(tv::line(&p, fit, f == 1, "Show the pointer", tv::on_off(&p, a.pointer())))
        .push(tv::line(&p, fit, f == 2, "A scrolling capture scrolls by itself", tv::on_off(&p, a.scroll_auto())))
        .push(tv::line2(&p, fit, f == 3, "Open the editor after it's taken", "Off: straight to Recent (an area still opens it, to cut it out)", tv::on_off(&p, open_editor(a))))
        .push(tv::line(&p, fit, f == 4, "Copy it after it's taken", tv::on_off(&p, copy_after(a))));
    let right = tv::tiles(vec![tv::tile(&p, fit, false, column![tv::label(&p, fit, "Kept"), tv::words(&p, fit, "Your choices are kept and never change by themselves.")].spacing(8.0))]);
    (tv::list(c), Some(right), vec![("A", "Change"), ("◀ ▶", "Change")])
}

pub fn view(a: &App) -> E<'_, Msg> {
    let p = a.p;
    let _ = MODES;
    tv::view(p, move |fit| {
        let (left, right, hints) = match a.tv_page {
            1 => recent_page(a, fit),
            2 => record_page(a, fit),
            3 => settings_page(a, fit),
            _ => take_page(a, fit),
        };
        Frame { mark: ("CA", rgb("#7fb2e0"), rgb("#3d6fa3")), name: "Capture", sub: "Screenshots and clips".into(), pages: tv::names(&NAMES), page: a.tv_page, left, right, hints, toast: a.look.toast, said: a.error.clone() }
    })
}
