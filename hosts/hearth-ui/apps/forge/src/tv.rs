//! Hearth Forge's controller view (the approved board docs/mockups/controller-views/01-forge.png, checklist
//! docs/mockups/checklists/controller-views.md): Make, Your models, Engines and Settings, drawn with the shared kit
//! (hearth_oss_kit_a::tv). It switches on by itself when a controller is used and back with the mouse, touch or keys;
//! everything the mouse view does on these pages the controller does too.

use crate::{forge, App, Msg};
use hearth_oss_kit_a::pad::Button as P;
use hearth_oss_kit_a::tv::{self, Did, Fit, Frame};
use hearth_oss_kit_a::{rgb, E};
use hearth_ui::ui::{t, tb};
use iced::widget::text::Wrapping;
use iced::widget::{column, container, image, row, text_input, Column, Row, Space};
use iced::{Length, Task};
use serde_json::{json, Value};

pub const PAGES: [(&str, &str); 4] = [("make", "Make"), ("made", "Your models"), ("models", "Engines"), ("settings", "Settings")];
const NAMES: [&str; 4] = ["Make", "Your models", "Engines", "Settings"];
/// The words field, so the on-screen keyboard types into it.
pub const WORDS: &str = "forge-tv-words";

/// The settings the controller changes: key, name, default, choices.
const SETS: [(&str, &str, &str, &[(&str, &str)]); 6] = [
    ("mode", "Make it from", "photo", &[("photo", "A photo"), ("photos", "A few photos"), ("words", "Words")]),
    ("detail", "Detail", "high", &[("draft", "Draft"), ("good", "Good"), ("high", "High"), ("highest", "Highest")]),
    ("textures", "Textures", "pbr", &[("none", "None"), ("colour", "Colour"), ("pbr", "Real materials (PBR)")]),
    ("texsize", "Texture size", "2k", &[("1k", "1K"), ("2k", "2K"), ("4k", "4K")]),
    ("game", "Ready for a game on", "laptop", &[("phone", "Phone · 5K faces"), ("laptop", "Laptop · 15K"), ("pc", "PC · 50K"), ("all", "Keep all")]),
    ("texpx", "Its textures", "1024", &[("1024", "1024 px"), ("2048", "2048 px"), ("keep", "Keep")]),
];
const TOGGLES: [(&str, &str); 3] = [("solid", "Make it solid (to print)"), ("flat", "Flat bottom"), ("hollow", "Hollow, 2 mm walls")];

fn page_i(a: &App) -> usize {
    PAGES.iter().position(|x| x.0 == a.page).unwrap_or(0)
}

fn done(a: &App) -> Vec<&Value> {
    a.made.iter().filter(|m| m.pointer("/done/ok").and_then(Value::as_bool) == Some(true)).collect()
}

fn id_of(v: &Value) -> String {
    v.get("id").and_then(Value::as_str).unwrap_or("").to_string()
}

fn title_of(v: &Value) -> String {
    v.get("title").and_then(Value::as_str).unwrap_or("A model").to_string()
}

/// How many rows the controller moves between on this page.
fn rows(a: &App) -> usize {
    match a.page {
        "make" => done(a).len().min(4),
        "made" => done(a).len(),
        "models" => a.cat.models.len(),
        _ => SETS.len() + TOGGLES.len(),
    }
}

pub fn press(a: &mut App, b: P) -> Task<Msg> {
    let mut first = Task::none();
    if a.look.pressed() {
        first = crate::after_toast();
    }
    if !a.look.on {
        return first;
    }
    let n = rows(a);
    let pi = page_i(a);
    let r = match tv::press(&mut a.look, b, pi, PAGES.len(), n) {
        Did::Page(i) => crate::update(a, Msg::Page(PAGES[i].0)),
        Did::Close => crate::update(a, Msg::Close),
        Did::Moved => hearth_ui::follow::follow(),
        Did::Press(b) => act(a, b),
    };
    Task::batch([first, r])
}

fn act(a: &mut App, b: P) -> Task<Msg> {
    let f = a.look.focus;
    let picked: Option<String> = done(a).get(f).map(|v| id_of(v));
    let engine: Option<String> = a.cat.models.get(f).map(|m| m.id.clone());
    match (a.page, b) {
        ("make", P::A) => crate::update(a, Msg::Make),
        ("make", P::X) => crate::update(a, Msg::TakeOne),
        ("make", P::Y) => {
            let mode = crate::update(a, Msg::Mode("words"));
            hearth_ui::run::open_keyboard();
            Task::batch([mode, iced::widget::operation::focus(WORDS)])
        }
        ("make", P::Left | P::Right) => match picked {
            Some(id) => crate::update(a, Msg::Open(id)),
            None => Task::none(),
        },
        ("made", P::A) => match picked {
            Some(id) => {
                let o = crate::update(a, Msg::Open(id));
                Task::batch([o, crate::update(a, Msg::Page("make"))])
            }
            None => Task::none(),
        },
        ("made", P::X | P::Y) => match picked {
            Some(id) => {
                let o = crate::update(a, Msg::Open(id));
                Task::batch([o, crate::update(a, Msg::Send(if b == P::X { "hearth3d" } else { "godot" }))])
            }
            None => Task::none(),
        },
        ("models", P::A) => match engine {
            Some(id) if a.installed(&id) => crate::update(a, Msg::Set("model", json!(id))),
            Some(id) => crate::update(a, Msg::Get(id)),
            None => Task::none(),
        },
        ("models", P::Y) => crate::update(a, Msg::GetBest),
        ("settings", P::A | P::Left | P::Right) => {
            if f < SETS.len() {
                let (k, _, d, opts) = SETS[f];
                let cur = a.pref(k, d);
                let i = opts.iter().position(|o| o.0 == cur).unwrap_or(0);
                let next = tv::turn(i, opts.len(), b != P::Left);
                crate::update(a, Msg::Set(k, json!(opts[next].0)))
            } else if let Some((k, _)) = TOGGLES.get(f - SETS.len()) {
                let on = a.prefs.b(k, false);
                crate::update(a, Msg::Set(k, json!(!on)))
            } else {
                Task::none()
            }
        }
        (_, P::B) => {
            if a.page == "make" {
                Task::none()
            } else {
                a.look.focus = 0;
                crate::update(a, Msg::Page("make"))
            }
        }
        _ => Task::none(),
    }
}

fn thumb<'a>(a: &'a App, fit: Fit, id: &str, h: f32, sel: bool, name: String) -> E<'a, Msg> {
    let p = a.p;
    let inner: E<'a, Msg> = match a.thumb(id) {
        Some(hd) => image(hd.clone()).content_fit(iced::ContentFit::Cover).width(Length::Fill).height(Length::Fixed(h)).into(),
        None => container(Space::new()).width(Length::Fill).height(Length::Fixed(h)).style(hearth_ui::ui::boxed(hearth_ui::Pal::mix(p.panel, p.accent, 0.12), 0.0, None)).into(),
    };
    let lab = container(tb(name, fit.s(17.0), p.text).wrapping(Wrapping::None)).width(Length::Fill).height(Length::Fixed(h)).align_y(iced::alignment::Vertical::Bottom).padding(14.0);
    let c: E<'a, Msg> = container(iced::widget::stack![inner, lab]).clip(true).width(Length::FillPortion(1)).style(hearth_ui::ui::boxed(p.panel, p.r(14.0), Some((if sel { p.accent } else { p.line }, if sel { 3.0 } else { 1.0 })))).into();
    if sel {
        hearth_ui::follow::focused(c)
    } else {
        c
    }
}

fn step_row<'a>(a: &'a App, fit: Fit, name: &str, v: String, tag: &str, now: bool) -> E<'a, Msg> {
    let p = a.p;
    let tag_c = if now { p.accent } else { p.muted };
    tv::line(&p, fit, false, name, row![t(v, fit.s(16.0), p.muted), container(tb(tag.to_uppercase(), fit.s(12.0), tag_c)).padding(hearth_oss_kit_a::pad(3.0, 8.0, 3.0, 8.0)).style(hearth_ui::ui::boxed(hearth_ui::Pal::mix(p.panel, tag_c, 0.15), 6.0, None))].spacing(12.0).align_y(iced::Center))
}

fn make_page(a: &App, fit: Fit) -> (E<'_, Msg>, Option<E<'_, Msg>>, Vec<(&'static str, &'static str)>) {
    let p = a.p;
    let shown = a.shown().cloned();
    let sid = shown.as_ref().map(id_of).unwrap_or_default();
    let title = shown.as_ref().map(title_of).unwrap_or_else(|| "Your next model".into());
    let mode = a.pref("mode", "photo");
    let from = match mode.as_str() {
        "words" => "From your words",
        "photos" => "From your photos",
        _ => "From your photo",
    };
    let m = a.model();
    let card = a.card();
    let sub = format!("{from} · {}{}", m.name, if card.is_empty() { String::new() } else { format!(" · on the {}", card.replace("RTX ", "")) });
    let pic_h = if fit.compact { 170.0 } else { 300.0 };
    let pic: E<'_, Msg> = match a.thumb(&sid) {
        // Contain, centred on the panel's colour: a covering picture drew past its box, over the Make it button
        Some(h) => container(image(h.clone()).content_fit(iced::ContentFit::Contain).width(Length::Fill).height(Length::Fixed(pic_h)))
            .width(Length::Fill)
            .height(Length::Fixed(pic_h))
            .center_x(Length::Fill)
            .style(hearth_ui::ui::boxed(hearth_ui::Pal::mix(p.panel, p.accent, 0.06), p.r(12.0), None))
            .into(),
        None => container(Space::new()).width(Length::Fill).height(Length::Fixed(pic_h)).style(hearth_ui::ui::boxed(hearth_ui::Pal::mix(p.panel, p.accent, 0.1), p.r(12.0), None)).into(),
    };
    let words_now = a.words.text();
    let words: E<'_, Msg> = if mode == "words" {
        text_input("A knight's helmet, rusty, with a brass crest", words_now.trim_end()).id(WORDS).on_input(Msg::WordsTyped).on_submit(Msg::Make).size(fit.s(18.0)).padding(12.0).into()
    } else {
        Space::new().height(Length::Fixed(0.0)).into()
    };
    let make = tv::tile(&p, fit, true, column![tv::label(&p, fit, "Make a model"), pic, tv::big(&p, fit, title), tv::words(&p, fit, sub), words, tv::buttons(&p, fit, &[("A", "Make it"), ("X", "Take a photo"), ("Y", "Type words")], Some(0))].spacing(10.0));
    // while it's made: the shape, the textures, ready for Hearth Engine
    let run = a.status.get("running").cloned().unwrap_or(Value::Null);
    let stage = run.get("stage").and_then(Value::as_str).unwrap_or("").to_lowercase();
    let pct = run.get("progress").and_then(Value::as_f64).unwrap_or(0.0).round();
    let busy = !run.is_null();
    let tex = stage.contains("textur");
    let shape_done = busy && (tex || stage.contains("ready") || stage.contains("export"));
    let ready = stage.contains("ready") || stage.contains("export");
    let steps = tv::tile(&p, fit, false, column![
        tv::label(&p, fit, "While it's made"),
        step_row(a, fit, "Shape", if shape_done { "done".into() } else if busy { format!("{pct}%") } else { String::new() }, if shape_done { "done" } else if busy { "now" } else { "next" }, busy && !shape_done),
        step_row(a, fit, "Textures", if tex { format!("{pct}%") } else if ready { "done".into() } else { "next".into() }, if tex { "now" } else if ready { "done" } else { "next" }, tex),
        step_row(a, fit, "Ready for Hearth Engine", if ready { format!("{pct}%") } else { "next".into() }, if ready { "now" } else { "next" }, ready),
    ]
    .spacing(8.0));
    let left = tv::list(Column::new().push(make).push(steps));
    // your models, two by two
    let ds = done(a);
    let mut grid = Column::new().spacing(12.0).push(tv::label(&p, fit, "Your models"));
    for (ci, pair) in ds.iter().take(4).collect::<Vec<_>>().chunks(2).enumerate() {
        let mut r = Row::new().spacing(12.0);
        for (j, it) in pair.iter().enumerate() {
            let i = ci * 2 + j;
            r = r.push(thumb(a, fit, &id_of(it), if fit.compact { 120.0 } else { 180.0 }, a.look.focus == i, title_of(it)));
        }
        if pair.len() == 1 {
            r = r.push(Space::new().width(Length::FillPortion(1)));
        }
        grid = grid.push(r);
    }
    if ds.is_empty() {
        grid = grid.push(tv::words(&p, fit, "The models you make show here."));
    }
    let right = tv::tiles(vec![tv::tile(&p, fit, false, grid)]);
    (left, Some(right), vec![("A", "Make it"), ("X", "Photo"), ("Y", "Words")])
}

fn made_page(a: &App, fit: Fit) -> (E<'_, Msg>, Option<E<'_, Msg>>, Vec<(&'static str, &'static str)>) {
    let p = a.p;
    let ds = done(a);
    let mut c = Column::new();
    for (i, it) in ds.iter().enumerate() {
        let secs = it.pointer("/done/secs").and_then(Value::as_u64).map(forge::min_s).unwrap_or_default();
        let model = it.pointer("/done/model").and_then(Value::as_str).unwrap_or("");
        c = c.push(tv::line2(&p, fit, a.look.focus == i, title_of(it), format!("{model}{}{secs}", if secs.is_empty() { "" } else { " · made in " }), tv::value(&p, fit, "")));
    }
    if ds.is_empty() {
        c = c.push(tv::words(&p, fit, "Nothing made yet: LB goes back to Make."));
    }
    let sel = ds.get(a.look.focus).map(|v| id_of(v)).unwrap_or_default();
    let right = tv::tiles(vec![
        tv::tile(&p, fit, true, column![tv::label(&p, fit, "This model"), thumb(a, fit, &sel, if fit.compact { 150.0 } else { 220.0 }, false, ds.get(a.look.focus).map(|v| title_of(v)).unwrap_or_default()), tv::button(&p, fit, "A", "Open it", true)].spacing(10.0)),
        tv::tile(&p, fit, false, column![tv::label(&p, fit, "Send it to"), tv::kv(&p, fit, "Hearth 3D", "X"), tv::kv(&p, fit, "Godot (Gravesleep)", "Y")].spacing(8.0)),
    ]);
    (tv::list(c), Some(right), vec![("A", "Open"), ("X", "To Hearth 3D"), ("Y", "To Godot")])
}

fn engines_page(a: &App, fit: Fit) -> (E<'_, Msg>, Option<E<'_, Msg>>, Vec<(&'static str, &'static str)>) {
    let p = a.p;
    let using = a.model().id.clone();
    let mut c = Column::new();
    for (i, m) in a.cat.models.iter().enumerate() {
        let on = m.id == using;
        let state = if on { "In use".to_string() } else if a.installed(&m.id) { "On this PC · A uses it".into() } else { format!("{} · A gets it", m.memory) };
        c = c.push(tv::line2(&p, fit, a.look.focus == i, m.name.clone(), format!("{} · {}", m.maker, m.fit_words), t(state, fit.s(16.0), if on { p.accent } else { p.muted })));
    }
    let gpu = a.card();
    let right = tv::tiles(vec![
        tv::tile(&p, fit, true, column![tv::label(&p, fit, "The graphics card"), tv::big(&p, fit, if gpu.is_empty() { "Looking…".to_string() } else { gpu }), tv::words(&p, fit, format!("{} GB for the engines", a.vram_gb()))].spacing(8.0)),
        tv::tile(&p, fit, false, column![tv::label(&p, fit, "The best for this PC"), tv::button(&p, fit, "Y", "Get the best 4", false)].spacing(10.0)),
    ]);
    (tv::list(c), Some(right), vec![("A", "Use / Get"), ("Y", "Get the best 4")])
}

fn settings_page(a: &App, fit: Fit) -> (E<'_, Msg>, Option<E<'_, Msg>>, Vec<(&'static str, &'static str)>) {
    let p = a.p;
    let mut c = Column::new();
    for (i, (k, name, d, opts)) in SETS.iter().enumerate() {
        let cur = a.pref(k, d);
        let l = opts.iter().find(|o| o.0 == cur).map(|o| o.1).unwrap_or(opts[0].1);
        c = c.push(tv::line(&p, fit, a.look.focus == i, *name, tv::choice(&p, fit, l)));
    }
    for (j, (k, name)) in TOGGLES.iter().enumerate() {
        c = c.push(tv::line(&p, fit, a.look.focus == SETS.len() + j, *name, tv::on_off(&p, a.prefs.b(k, false))));
    }
    let right = tv::tiles(vec![tv::tile(&p, fit, false, column![tv::label(&p, fit, "Kept"), tv::words(&p, fit, "Every model is kept in ~/Hearth/Forge with its photo, words and settings. Your settings change only when you change them.")].spacing(8.0))]);
    (tv::list(c), Some(right), vec![("A", "Change"), ("◀ ▶", "Change")])
}

pub fn view(a: &App) -> E<'_, Msg> {
    let p = a.p;
    tv::view(p, move |fit| {
        let (left, right, hints) = match a.page {
            "made" => made_page(a, fit),
            "models" => engines_page(a, fit),
            "settings" => settings_page(a, fit),
            _ => make_page(a, fit),
        };
        let card = a.card();
        let sub = if card.is_empty() { "3D models from a photo or a few words".to_string() } else { format!("3D models from a photo or a few words · on {}", card) };
        Frame { mark: ("FO", rgb("#ff9a4d"), rgb("#e0602a")), name: "Hearth Forge", sub, pages: tv::names(&NAMES), page: page_i(a), left, right, hints, toast: a.look.toast, said: a.said.split('\u{1}').next().unwrap_or("").to_string() }
    })
}
