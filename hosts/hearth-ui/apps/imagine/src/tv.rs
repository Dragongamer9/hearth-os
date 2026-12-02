//! Hearth Imagine's controller view (the approved board docs/mockups/controller-views/05-imagine.png, checklist
//! docs/mockups/checklists/controller-views.md): Make, Pictures, Queue and Models, drawn with the shared kit
//! (hearth_oss_kit_a::tv). Type what you want with the on-screen keyboard (Y), pick the model, the size and how
//! many with ◀ ▶, make them (A), save the one you're on (X). It switches on by itself when a controller is used and
//! back with the mouse, touch or keys.

use crate::{comfy, App, Msg};
use hearth_oss_kit_a::pad::Button as P;
use hearth_oss_kit_a::tv::{self, Did, Fit, Frame};
use hearth_oss_kit_a::{rgb, E};
use hearth_ui::ui::tb;
use iced::widget::text::Wrapping;
use iced::widget::{column, container, image, text_input, Column, Row, Space};
use iced::{Length, Task};
use serde_json::Value;

const NAMES: [&str; 4] = ["Make", "Pictures", "Queue", "Models"];
/// The words field, so the on-screen keyboard types into it.
pub const WORDS: &str = "imagine-tv-words";

fn rows(a: &App) -> usize {
    match a.tv_page {
        0 => 4,
        1 => a.earlier.len(),
        2 => a.waiting.len(),
        _ => a.models.len(),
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
            Task::none()
        }
        Did::Close => crate::update(a, Msg::Close),
        Did::Moved => hearth_ui::follow::follow(),
        Did::Press(b) => act(a, b),
    };
    Task::batch([first, r])
}

fn act(a: &mut App, b: P) -> Task<Msg> {
    let f = a.look.focus;
    let next = b != P::Left;
    match (a.tv_page, b) {
        (0, P::A) if f == 0 => type_words(),
        (0, P::A) => crate::update(a, Msg::Make),
        (0, P::Y) => {
            a.look.focus = 0;
            type_words()
        }
        (0, P::Left | P::Right) => match f {
            1 => {
                let cur = a.model();
                let i = a.models.iter().position(|m| *m == cur).unwrap_or(0);
                match a.models.get(tv::turn(i, a.models.len(), next)).cloned() {
                    Some(m) => crate::update(a, Msg::Model(m)),
                    None => Task::none(),
                }
            }
            2 => {
                let cur = a.size().0;
                let i = comfy::SIZES.iter().position(|s| s.0 == cur).unwrap_or(0);
                crate::update(a, Msg::Size(comfy::SIZES[tv::turn(i, comfy::SIZES.len(), next)].0))
            }
            3 => {
                let n = (a.count() as i64 + if next { 1 } else { -1 }).clamp(1, 8) as u32;
                crate::update(a, Msg::Count(n))
            }
            _ => {
                // the picture the controller is on, just made
                let n = a.pics.len();
                if n > 0 {
                    a.sel = tv::turn(a.sel.min(n - 1), n, next);
                }
                Task::none()
            }
        },
        (0, P::X) => crate::update(a, Msg::SaveTv),
        (0, P::Menu) => crate::update(a, Msg::MoreLike),
        (1, P::A) => {
            // that picture's words and settings back in Make
            let words = a.earlier.get(f).and_then(|e| e.0.get("prompt").and_then(Value::as_str).map(str::to_string));
            if let Some(w) = words {
                a.prompt = iced::widget::text_editor::Content::with_text(&w);
            }
            a.tv_page = 0;
            a.look.focus = 0;
            Task::none()
        }
        (3, P::A) => match a.models.get(f).cloned() {
            Some(m) => crate::update(a, Msg::Model(m)),
            None => Task::none(),
        },
        (_, P::B) => {
            a.tv_page = 0;
            a.look.focus = 0;
            Task::none()
        }
        _ => Task::none(),
    }
}

fn type_words() -> Task<Msg> {
    hearth_ui::run::open_keyboard();
    Task::batch([iced::widget::operation::focus(WORDS), hearth_ui::follow::follow()])
}

type Parts<'a> = (E<'a, Msg>, Option<E<'a, Msg>>, Vec<(&'static str, &'static str)>);

fn pic<'a>(a: &'a App, fit: Fit, h: Option<&'a iced::widget::image::Handle>, height: f32, sel: bool, label: String) -> E<'a, Msg> {
    let p = a.p;
    let inner: E<'a, Msg> = match h {
        Some(hd) => image(hd.clone()).content_fit(iced::ContentFit::Cover).width(Length::Fill).height(Length::Fixed(height)).into(),
        None => container(Space::new()).width(Length::Fill).height(Length::Fixed(height)).style(hearth_ui::ui::boxed(hearth_ui::Pal::mix(p.panel, p.accent, 0.1), 0.0, None)).into(),
    };
    let lab = container(tb(label, fit.s(15.0), p.text).wrapping(Wrapping::None)).width(Length::Fill).height(Length::Fixed(height)).align_y(iced::alignment::Vertical::Bottom).padding(12.0);
    let c: E<'a, Msg> = container(iced::widget::stack![inner, lab]).clip(true).width(Length::FillPortion(1)).style(hearth_ui::ui::boxed(p.panel, p.r(14.0), Some((if sel { p.accent } else { p.line }, if sel { 3.0 } else { 1.0 })))).into();
    if sel {
        hearth_ui::follow::focused(c)
    } else {
        c
    }
}

fn grid<'a>(a: &'a App, fit: Fit, items: Vec<(Option<&'a iced::widget::image::Handle>, String)>, sel: Option<usize>) -> E<'a, Msg> {
    let mut c = Column::new().spacing(12.0);
    let h = if fit.compact { 120.0 } else { 180.0 };
    for (ci, pair) in items.chunks(2).enumerate() {
        let mut r = Row::new().spacing(12.0);
        for (j, (hd, l)) in pair.iter().enumerate() {
            r = r.push(pic(a, fit, *hd, h, sel == Some(ci * 2 + j), l.clone()));
        }
        if pair.len() == 1 {
            r = r.push(Space::new().width(Length::FillPortion(1)));
        }
        c = c.push(r);
    }
    c.into()
}

fn make_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let f = a.look.focus;
    let words = a.prompt.text();
    let field = text_input("A lighthouse in a storm, at dusk", words.trim_end()).id(WORDS).on_input(Msg::WordsTv).on_submit(Msg::Make).size(fit.s(18.0)).padding(14.0);
    let (sz, w, h) = a.size();
    let n = a.count();
    let make = format!("Make {n}");
    let say = column![
        tv::label(&p, fit, "Say what you want"),
        tv::item(&p, fit, f == 0, field),
        tv::line(&p, fit, f == 1, "Model", tv::choice(&p, fit, a.model())),
        tv::line(&p, fit, f == 2, "Size", tv::choice(&p, fit, format!("{sz} · {w} × {h}"))),
        tv::line(&p, fit, f == 3, "How many", tv::choice(&p, fit, n.to_string())),
        tv::buttons(&p, fit, &[("A", make.as_str()), ("Y", "Type")], Some(0)),
    ]
    .spacing(8.0);
    let left = tv::list(Column::new().push(tv::tile(&p, fit, true, say)));
    let items: Vec<(Option<&iced::widget::image::Handle>, String)> = a
        .pics
        .iter()
        .map(|x| match &x.done {
            Some((_, hd, _)) => (Some(hd), String::new()),
            None if !x.failed.is_empty() => (None, "Didn't work".to_string()),
            None => (None, format!("Step {} of {}", x.step.0, x.step.1.max(1))),
        })
        .collect();
    let mut made = Column::new().spacing(12.0).push(tv::label(&p, fit, "Just made"));
    if items.is_empty() {
        made = made.push(tv::words(&p, fit, "Your pictures show here as they're made."));
    } else {
        made = made.push(grid(a, fit, items, Some(a.sel)));
        made = made.push(tv::words(&p, fit, "◀ ▶ on the pictures (from How many) · X saves it · ☰ more like it"));
    }
    (left, Some(tv::tiles(vec![tv::tile(&p, fit, false, made)])), vec![("A", "Make"), ("Y", "Type"), ("X", "Save")])
}

fn pictures_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let items: Vec<(Option<&iced::widget::image::Handle>, String)> = a.earlier.iter().map(|(v, h)| (h.as_ref(), hearth_ui::ui::fit(v.get("prompt").and_then(Value::as_str).unwrap_or(""), 28))).collect();
    let mut c = Column::new().push(tv::label(&p, fit, "Earlier pictures"));
    if items.is_empty() {
        c = c.push(tv::words(&p, fit, "Nothing made yet."));
    } else {
        c = c.push(grid(a, fit, items, Some(a.look.focus)));
    }
    (tv::list(c), None, vec![("A", "Make it again")])
}

fn queue_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let mut c = Column::new().push(tv::label(&p, fit, "Waiting in ComfyUI"));
    for (i, (title, _)) in a.waiting.iter().enumerate() {
        c = c.push(tv::line(&p, fit, a.look.focus == i, title.clone(), tv::value(&p, fit, if i == 0 { "now" } else { "waiting" })));
    }
    if a.waiting.is_empty() {
        c = c.push(tv::words(&p, fit, "Nothing waiting."));
    }
    (tv::list(c), None, vec![])
}

fn models_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let using = a.model();
    let mut c = Column::new().push(tv::label(&p, fit, "Models on the Nvidia PC"));
    for (i, m) in a.models.iter().enumerate() {
        c = c.push(tv::line(&p, fit, a.look.focus == i, m.clone(), tv::value(&p, fit, if *m == using { "In use" } else { "A uses it" })));
    }
    if a.models.is_empty() {
        c = c.push(tv::words(&p, fit, "No models found on ComfyUI yet."));
    }
    let right = tv::tiles(vec![tv::tile(&p, fit, false, column![tv::label(&p, fit, "The graphics card"), tv::big(&p, fit, if a.card.is_empty() { "Looking…".to_string() } else { a.card.clone() }), tv::words(&p, fit, format!("{:.0} GB", a.vram))].spacing(8.0))]);
    (tv::list(c), Some(right), vec![("A", "Use it")])
}

pub fn view(a: &App) -> E<'_, Msg> {
    let p = a.p;
    tv::view(p, move |fit| {
        let (left, right, hints) = match a.tv_page {
            1 => pictures_page(a, fit),
            2 => queue_page(a, fit),
            3 => models_page(a, fit),
            _ => make_page(a, fit),
        };
        let sub = if a.card.is_empty() { "Pictures from words · ComfyUI".to_string() } else { format!("Pictures from words · ComfyUI on {}", a.card) };
        Frame { mark: ("IM", rgb("#c58af0"), rgb("#7a3fb8")), name: "Hearth Imagine", sub, pages: tv::names(&NAMES), page: a.tv_page, left, right, hints, toast: a.look.toast, said: a.said.clone() }
    })
}
