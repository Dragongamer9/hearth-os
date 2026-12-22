//! Board 2: every model Hearth Forge can use (what each makes, the memory it needs, whether it fits your graphics
//! card, its licence, installed or Get), the side with its pages and what to show, Tripo3D online with your key;
//! and the side's other pages: Made, Waiting and Settings.

use crate::forge::{self, Model};
use crate::{cap, lately_tile, ordinal, waiting, App, Msg};
use hearth_oss::w::{self, Sz, Tg};
use hearth_ui::ui::{self, t, tb};
use hearth_ui::Pal;
use iced::widget::text::Wrapping;
use iced::widget::{column, container, mouse_area, row, scrollable, Column, Row, Space};
use iced::{mouse, Color, Element, Length, Padding};
use serde_json::Value;

/// A tag as the table writes it (its own words, not in capitals).
fn ftag<'a>(p: &Pal, label: &str, k: Tg) -> Element<'a, Msg> {
    let (bg, fg, line) = match k {
        Tg::Ok => (Pal::mix(p.panel, w::green(), 0.16), w::green(), Pal::mix(p.panel, w::green(), 0.35)),
        Tg::Warn => (Pal::mix(p.panel, w::yellow(), 0.14), w::yellow(), Pal::mix(p.panel, w::yellow(), 0.32)),
        Tg::Bad => (Pal::mix(p.panel, w::red(), 0.16), w::red(), Pal::mix(p.panel, w::red(), 0.35)),
        _ => (p.panel2, p.muted, p.line),
    };
    container(tb(label.to_string(), 10.5, fg).wrapping(Wrapping::None)).padding(Padding { top: 3.0, right: 8.0, bottom: 3.0, left: 8.0 }).style(hearth_oss_kit_a::glass_box(&p, fg, bg, 6.0, Some((line, 1.0)))).into()
}

fn fit_kind(m: &Model) -> Tg {
    match m.fit.as_str() {
        "ok" => Tg::Ok,
        "warn" => Tg::Warn,
        "bad" => Tg::Bad,
        _ => Tg::Dk,
    }
}
fn fits(m: &Model) -> bool {
    matches!(m.fit.as_str(), "ok" | "warn")
}

/// The side's rows (the board's .nav: its name, its count, lit when it's the one open).
fn nav<'a>(p: &Pal, label: &str, count: String, on: bool, m: Msg) -> Element<'a, Msg> {
    let p = *p;
    let r = row![t(label.to_string(), 13.0, p.text).wrapping(Wrapping::None), Space::new().width(Length::Fill), t(count, 12.0, p.muted)].align_y(iced::Center);
    let inner = container(r).padding(Padding { top: 0.0, right: 12.0, bottom: 0.0, left: 12.0 }).center_y(Length::Fixed(36.0)).width(Length::Fill).style(move |_: &iced::Theme| container::Style {
        background: on.then(|| iced::Background::Color(Pal::a(p.text, if p.dark { 0.10 } else { 0.08 }))),
        border: iced::Border { radius: p.r(10.0).into(), ..iced::Border::default() },
        ..container::Style::default()
    });
    crate::k::click(inner, m, p.r(10.0))
}

pub fn shown_models(a: &App) -> Vec<&Model> {
    let show = a.pref("show", "every");
    let q = a.search.trim().to_lowercase();
    let mut v: Vec<&Model> = a
        .cat
        .models
        .iter()
        .filter(|m| match show.as_str() {
            "fit" => fits(m),
            "installed" => a.installed(&m.id),
            "pbr" => m.pbr,
            "free" => m.free_for_paid,
            _ => true,
        })
        .filter(|m| q.is_empty() || format!("{} {} {} {}", m.name, m.maker, m.makes, m.licence).to_lowercase().contains(&q))
        .collect();
    match a.pref("sort", "fits").as_str() {
        "name" => v.sort_by_key(|m| m.name.to_lowercase()),
        "maker" => v.sort_by_key(|m| m.maker.to_lowercase()),
        "installed" => v.sort_by_key(|m| !a.installed(&m.id)),
        _ => {}
    }
    v
}

pub fn side(a: &App) -> Element<'_, Msg> {
    let p = a.p;
    hearth_ui::keynav::group("forge-left");
    let n = a.cat.models.len();
    let pg = a.page;
    let nav_c = column![
        nav(&p, "Make a model", String::new(), pg == "make", Msg::Page("make")),
        nav(&p, "Models", n.to_string(), pg == "models", Msg::Page("models")),
        nav(&p, "Made", a.made.iter().filter(|m| m.pointer("/done/ok").and_then(Value::as_bool) == Some(true)).count().to_string(), pg == "made", Msg::Page("made")),
        nav(&p, "Waiting", waiting(a).len().to_string(), pg == "waiting", Msg::Page("waiting")),
        nav(&p, "Settings", String::new(), pg == "settings", Msg::Page("settings")),
    ]
    .spacing(2.0);
    let show = a.pref("show", "every");
    let count = |f: &dyn Fn(&Model) -> bool| a.cat.models.iter().filter(|m| f(m)).count().to_string();
    let show_c = column![
        container(cap(&p, "Show")).padding(Padding { top: 8.0, right: 0.0, bottom: 0.0, left: 0.0 }),
        nav(&p, "Every model", n.to_string(), pg == "models" && show == "every", Msg::Show("every")),
        nav(&p, &format!("Fit my {} GB", a.vram_gb()), count(&|m| fits(m)), pg == "models" && show == "fit", Msg::Show("fit")),
        nav(&p, "Installed", count(&|m| a.installed(&m.id)), pg == "models" && show == "installed", Msg::Show("installed")),
        nav(&p, "Real materials (PBR)", count(&|m| m.pbr), pg == "models" && show == "pbr", Msg::Show("pbr")),
        nav(&p, "Free for paid work", count(&|m| m.free_for_paid), pg == "models" && show == "free", Msg::Show("free")),
    ]
    .spacing(2.0);
    let credits = match a.tripo {
        Some(b) => format!(" {} credits left.", forge::commas(b)),
        None => " No key yet (Settings).".into(),
    };
    let online = column![
        container(cap(&p, "Online (your key)")).padding(Padding { top: 8.0, right: 0.0, bottom: 0.0, left: 0.0 }),
        container(column![
            tb("Tripo3D", 12.0, p.text),
            ui::gap(1.0, 4.0),
            t(format!("tripo3d.ai with your own key, kept in the system's password store. Each model shows its cost before it's made.{credits}"), 12.0, p.text).line_height(1.5),
            ui::gap(1.0, 8.0),
            row![t("Use it", 13.0, p.text), crate::k::sw(&p, a.prefs.b("tripoOn", false), Some(Msg::TripoUse))].spacing(10.0).align_y(iced::Center),
        ])
        .padding(14.0)
        .style(hearth_oss_kit_a::glass_box(&p, p.text, Pal::a(p.text, 0.05), p.r(14.0), Some((Pal::a(p.text, 0.12), 1.0)))),
    ];
    let k = a.status.get("kept").cloned().unwrap_or(Value::Null);
    let kept_words = match (k.get("used").and_then(Value::as_u64), k.get("free").and_then(Value::as_f64)) {
        (Some(u), Some(f)) => format!("Models are kept in ~/Hearth/Forge/models · {} used · {} free", gb(u as f64), gb(f)),
        _ => "Models are kept in ~/Hearth/Forge/models on the Nvidia PC".into(),
    };
    let kept = container(t(kept_words, 12.0, p.muted).line_height(1.6)).padding(Padding { top: 16.0, right: 0.0, bottom: 0.0, left: 0.0 });
    let body = hearth_ui::arrange::parts(
        &a.describe,
        &p,
        "mside",
        vec![("nav", nav_c.into()), ("show", show_c.into()), ("online", online.into()), ("kept", kept.into())],
        |ps| crate::glass::scroll_foot("forge-left", column![ps.take("nav"), ps.take("show")].into(), Some(column![ps.take("online"), ps.take("kept")].into())),
        Msg::Describe,
    );
    crate::glass::side_raw(a, 260.0, body)
}

fn gb(b: f64) -> String {
    format!("{:.0} GB", b / 1e9)
}

/// The right-hand column for a model: INSTALLED · DEFAULT, INSTALLED, how far its Get is, or Get.
fn state_cell<'a>(a: &'a App, m: &Model) -> Element<'a, Msg> {
    let p = a.p;
    let st = a.mstate(&m.id);
    let getting = st.get("getting").cloned().unwrap_or(Value::Null);
    if getting.get("busy").and_then(Value::as_bool).unwrap_or(false) {
        return ftag(&p, &format!("{} %", getting.get("progress").and_then(Value::as_f64).unwrap_or(0.0).round()), Tg::Warn);
    }
    if a.installed(&m.id) {
        let is_default = a.model().id == m.id;
        let tag = w::tag(&p, if is_default { "Installed · default" } else { "Installed" }, Tg::Ok);
        return if is_default { tag } else { crate::k::click(tag, Msg::PickModel(m.id.clone()), 6.0) };
    }
    let err = getting.get("error").and_then(Value::as_str).unwrap_or("");
    let chip = container(t("Get", 11.5, if a.up == Some(true) && m.no_source.is_empty() { p.text } else { p.muted })).padding(Padding { top: 0.0, right: 10.0, bottom: 0.0, left: 10.0 }).center_y(Length::Fixed(22.0)).style(hearth_oss_kit_a::glass_box(&p, p.text, p.panel2, p.r(8.0), Some((p.line, 1.0))));
    let chip: Element<'_, Msg> = if a.up == Some(true) && m.no_source.is_empty() { crate::k::click(chip, Msg::Get(m.id.clone()), p.r(8.0)) } else { chip.into() };
    if err.is_empty() {
        chip
    } else {
        // what went wrong and what fixes it are on the line under the model (problem_row)
        row![ftag(&p, "Didn't get", Tg::Bad), chip].spacing(6.0).align_y(iced::Center).into()
    }
}

/// Under a model whose Get stopped: what went wrong, in the helper's plain words, and the buttons that fix it (red
/// flag 20): a gated model's page and Settings for your Hugging Face key; Get the build tools for a part Hearth hasn't
/// prebuilt (with how far that is); Try again always.
pub fn problem_row<'a>(a: &'a App, m: &Model) -> Option<Element<'a, Msg>> {
    let p = a.p;
    let getting = a.mstate(&m.id).get("getting").cloned().unwrap_or(Value::Null);
    let err = getting.get("error").and_then(Value::as_str).unwrap_or("").to_string();
    if err.is_empty() || getting.get("busy").and_then(Value::as_bool).unwrap_or(false) {
        return None;
    }
    let fix = getting.get("fix").cloned().unwrap_or(Value::Null);
    let mut buttons = Row::new().spacing(8.0).align_y(iced::Center);
    match fix.get("kind").and_then(Value::as_str).unwrap_or("") {
        "gated" => {
            let page = fix.get("page").and_then(Value::as_str).unwrap_or("").to_string();
            let can = page.starts_with("https://huggingface.co/");
            buttons = buttons.push(w::chip(&p, "Open the page", false, Sz::Sm, can.then(|| Msg::OpenLink(page))));
            buttons = buttons.push(w::chip(&p, if fix.get("key").and_then(Value::as_bool).unwrap_or(false) { "Change your key" } else { "Add your key" }, false, Sz::Sm, Some(Msg::Page("settings"))));
        }
        "buildTools" => {
            let bt = a.status.get("buildTools").cloned().unwrap_or(Value::Null);
            if bt.get("busy").and_then(Value::as_bool).unwrap_or(false) {
                buttons = buttons.push(t(format!("Getting the build tools: {}", bt.get("step").and_then(Value::as_str).unwrap_or("starting")), 12.0, p.muted));
            } else if bt.get("ready").and_then(Value::as_bool).unwrap_or(false) {
                buttons = buttons.push(ftag(&p, "Build tools ready", Tg::Ok));
            } else {
                let e = bt.get("error").and_then(Value::as_str).unwrap_or("");
                if !e.is_empty() {
                    buttons = buttons.push(t(ui::fit(e, 90), 12.0, w::red()));
                }
                buttons = buttons.push(w::chip(&p, if e.is_empty() { "Get the build tools" } else { "Try the build tools again" }, false, Sz::Sm, (a.up == Some(true)).then_some(Msg::BuildTools)));
            }
        }
        _ => {}
    }
    buttons = buttons.push(w::chip(&p, "Try again", false, Sz::Sm, (a.up == Some(true) && m.no_source.is_empty()).then(|| Msg::Get(m.id.clone()))));
    let body = column![t(err, 12.0, w::red()), buttons].spacing(6.0);
    Some(container(body).padding(Padding { top: 4.0, right: 10.0, bottom: 8.0, left: 20.0 }).width(Length::Fill).into())
}

const COLS: [f32; 5] = [225.0, 300.0, 226.0, 330.0, 0.0];

pub fn table(a: &App) -> Element<'_, Msg> {
    let p = a.p;
    let cell = |e: Element<'static, Msg>, i: usize| -> Element<'static, Msg> {
        let c = container(e).padding(Padding { top: 0.0, right: 10.0, bottom: 0.0, left: 10.0 });
        if COLS[i] > 0.0 { c.width(Length::Fixed(COLS[i])).into() } else { c.width(Length::Fill).into() }
    };
    let vram = a.vram_gb();
    let mut head = Row::new().align_y(iced::Center);
    for (i, h) in ["Model", "Makes", "Memory it needs", &format!("On your {vram} GB"), "Licence"].iter().enumerate() {
        head = head.push(cell(tb(h.to_uppercase(), 11.0, p.muted).wrapping(Wrapping::None).into(), i));
    }
    head = head.push(Space::new().width(Length::Fixed(150.0)));
    let mut c = Column::new().push(container(head).padding(Padding { top: 6.0, right: 0.0, bottom: 6.0, left: 0.0 })).push(ui::hline(p.line));
    let list = shown_models(a);
    for (gid, label) in &a.cat.groups {
        let rows: Vec<&&Model> = list.iter().filter(|m| &m.group == gid).collect();
        if rows.is_empty() {
            continue;
        }
        c = c.push(container(tb(label.to_uppercase(), 11.0, p.muted)).padding(Padding { top: 10.0, right: 10.0, bottom: 4.0, left: 10.0 })).push(ui::hline(p.line));
        for m in rows {
            let on = a.model().id == m.id;
            let name = row![tb(m.name.clone(), 12.5, p.text).wrapping(Wrapping::None), t(format!(" · {}", m.maker), 12.0, p.muted).wrapping(Wrapping::None)].align_y(iced::Center);
            let mut r = Row::new().align_y(iced::Center).height(Length::Fixed(29.0));
            r = r.push(cell(name.into(), 0));
            r = r.push(cell(t(m.makes.clone(), 12.5, p.text).into(), 1));
            r = r.push(cell(t(m.memory.clone(), 12.5, p.text).wrapping(Wrapping::None).into(), 2));
            r = r.push(cell(ftag(&p, &m.fit_words, fit_kind(m)), 3));
            r = r.push(cell(t(m.licence.clone(), 12.5, p.muted).into(), 4));
            r = r.push(container(state_cell(a, m)).width(Length::Fixed(150.0)).align_x(iced::alignment::Horizontal::Right).padding(Padding { top: 0.0, right: 10.0, bottom: 0.0, left: 0.0 }));
            let bg = if on { Pal::mix(p.panel, p.accent, 0.10) } else { Color::TRANSPARENT };
            c = c.push(container(r).style(hearth_oss_kit_a::glass_box(&p, p.text, bg, 0.0, None)).width(Length::Fill));
            if let Some(pr) = problem_row(a, m) {
                c = c.push(pr);
            }
        }
    }
    if list.is_empty() {
        c = c.push(container(t("No model is like that.", 12.0, p.muted)).padding(12.0));
    }
    scrollable(c).id("forge-main").height(Length::Fill).into()
}

pub fn main(a: &App) -> Element<'_, Msg> {
    let p = a.p;
    hearth_ui::keynav::group("forge-main");
    let body: Element<'_, Msg> = match a.page {
        "made" => made(a),
        "waiting" => waiting_page(a),
        "settings" => settings(a),
        _ => {
            let sort = a.pref("sort", "fits");
            let sort_words = match sort.as_str() {
                "name" => "By name",
                "maker" => "By maker",
                "installed" => "Installed first",
                _ => "Fits first",
            };
            let mut sort_c = Column::new().push(crate::k::chip(&p, format!("Sort: {sort_words} ▾"), false, Sz::Sm, Some(Msg::Menu("sort"))));
            if a.menu == Some("sort") {
                sort_c = sort_c.push(crate::k::menu(&p, [("fits", "Fits first"), ("name", "By name"), ("maker", "By maker"), ("installed", "Installed first")].iter().map(|(k, l)| (l.to_string(), sort == *k, Msg::Sort(k))).collect(), 160.0));
            }
            let head = row![
                w::h2(&p, "Every model Hearth Forge can use"),
                Space::new().width(Length::Fill),
                container(crate::k::input(w::input(&p, "⌕ Find a model", &a.search, 13.0, Msg::Search).padding(8.0), "forge-search")).width(Length::Fixed(280.0)),
                sort_c,
                crate::k::chip(&p, "Get the best 4 for my PC", true, Sz::Sm, (a.up == Some(true)).then_some(Msg::GetBest)),
            ]
            .spacing(10.0)
            .align_y(iced::Center);
            let mut about = column![t(
                format!("Each runs on your Nvidia PC. \"Fits\" is for your {}'s {} GB; a model too big here can run on a bigger PC of yours over Hearth Link. Each has its own licence, shown here.", if a.card().is_empty() { "RTX 5070".to_string() } else { a.card() }, a.vram_gb()),
                12.0,
                p.muted
            )];
            if !a.said.is_empty() {
                about = about.push(t(a.said.split('\u{1}').next().unwrap_or("").to_string(), 12.0, p.text));
            }
            hearth_ui::arrange::parts(
                &a.describe,
                &p,
                "mlist",
                vec![("head", head.into()), ("about", container(about.spacing(4.0)).padding(Padding { top: 6.0, right: 0.0, bottom: 4.0, left: 0.0 }).into()), ("table", table(a))],
                |ps| column![ps.take("head"), ps.take("about"), ps.take("table")].into(),
                Msg::Describe,
            )
        }
    };
    crate::glass::shield(crate::glass::panel(a, body, 0.0, p.r(24.0)).padding(Padding { top: 18.0, right: 18.0, bottom: 16.0, left: 18.0 }).width(Length::Fill).height(Length::Fill))
}

/// Board Models (and Made, Waiting, Settings) in the Liquid Glass look: the side list and one big glass panel.
pub fn page(a: &App) -> crate::glass::Page<'_> {
    let narrow = crate::glass::compact(a);
    let pane = a.pane;
    let body = hearth_ui::arrange::parts(
        &a.describe,
        &a.p,
        "models",
        vec![("side", { crate::glass::only(a, 0, 2); side(a) }), ("list", { crate::glass::only(a, 1, 2); let m = main(a); crate::glass::only(a, 0, 0); m }), ("credit", Space::new().into())],
        move |ps| {
            let (sd, ls) = (ps.take("side"), ps.take("list"));
            let _ = ps.take("credit");
            if narrow {
                if pane == 0 { sd } else { ls }
            } else {
                row![sd, ls].spacing(crate::glass::GAP).height(Length::Fill).into()
            }
        },
        Msg::Describe,
    );
    let title = match a.page {
        "made" => "Made",
        "waiting" => "Waiting",
        "settings" => "Settings",
        _ => "Models",
    };
    let credit = if a.page == "settings" { ("each model credited with its own licence", "") } else { ("each model credited with its own licence", " · numbers are each maker's own") };
    crate::glass::Page { stage: None, body: if narrow { crate::glass::Body::Tabbed(body, vec!["Pages", title]) } else { crate::glass::Body::One(body) }, credit }
}

fn made(a: &App) -> Element<'_, Msg> {
    let p = a.p;
    let mut c = Column::new().spacing(10.0).push(w::h2(&p, "Every model made")).push(t("Kept in ~/Hearth/Forge, each with its photo, words and settings. Open one to see it turn and send it on.", 12.0, p.muted));
    let all: Vec<&Value> = a.made.iter().collect();
    for chunk in all.chunks(6) {
        let mut r = Row::new().spacing(10.0);
        for it in chunk {
            let model = it.pointer("/done/model").or_else(|| it.pointer("/ask/model")).and_then(Value::as_str).unwrap_or("").to_string();
            let state = match it.pointer("/done/ok").and_then(Value::as_bool) {
                Some(true) => model,
                Some(false) => "stopped".into(),
                None => "waiting".into(),
            };
            r = r.push(container(column![lately_tile(a, it), t(state, 11.0, p.muted)].spacing(4.0)).width(Length::FillPortion(1)));
        }
        for _ in chunk.len()..6 {
            r = r.push(Space::new().width(Length::FillPortion(1)));
        }
        c = c.push(r);
    }
    if a.made.is_empty() {
        c = c.push(t("Nothing made yet.", 12.0, p.muted));
    }
    scrollable(c).id("forge-main").height(Length::Fill).into()
}

fn waiting_page(a: &App) -> Element<'_, Msg> {
    let p = a.p;
    let mut c = Column::new().spacing(8.0).push(w::h2(&p, "Waiting"));
    if let Some(r) = a.status.get("running").filter(|r| !r.is_null()) {
        let id = r.get("id").and_then(Value::as_str).unwrap_or("").to_string();
        let title = a.item(&id).and_then(|i| i.get("title")).and_then(Value::as_str).unwrap_or(&id).to_string();
        c = c.push(w::card2(&p, row![column![tb(title, 13.0, p.text), t(format!("{} · {} %", r.get("stage").and_then(Value::as_str).unwrap_or(""), r.get("progress").and_then(Value::as_f64).unwrap_or(0.0).round()), 12.0, p.muted)], Space::new().width(Length::Fill), crate::k::chip(&p, "Stop", false, Sz::Sm, Some(Msg::Stop(id)))].align_y(iced::Center)));
    }
    let ws = waiting(a);
    for (i, (title, id)) in ws.iter().enumerate() {
        c = c.push(w::card2(&p, row![t(title.clone(), 13.0, p.text), Space::new().width(Length::Fill), t(ordinal(i), 12.0, p.muted), crate::k::chip(&p, "Take it out", false, Sz::Sm, Some(Msg::Stop(id.clone())))].spacing(10.0).align_y(iced::Center)));
    }
    if ws.is_empty() && a.status.get("running").map(|r| r.is_null()).unwrap_or(true) {
        c = c.push(t("Nothing is being made.", 12.0, p.muted));
    }
    scrollable(c).id("forge-main").height(Length::Fill).into()
}

fn key_row<'a>(a: &'a App, k: &'static str, label: &str, hint: &str) -> Element<'a, Msg> {
    let p = a.p;
    let v = a.keys.get(k).cloned().unwrap_or_default();
    column![
        tb(label.to_string(), 14.0, p.text),
        t(hint.to_string(), 12.0, p.text),
        row![crate::k::input(w::secret_input(&p, "Paste it here", &v, move |s| Msg::KeyEdit(k, s), Msg::KeySave(k)).width(Length::Fill).padding(8.0), if k == "tripo3d" { "forge-key-tripo" } else { "forge-key-hf" }), crate::k::chip(&p, "Keep it", !v.trim().is_empty(), Sz::Sm, (!v.trim().is_empty()).then_some(Msg::KeySave(k)))].spacing(8.0).align_y(iced::Center),
    ]
    .spacing(4.0)
    .into()
}

fn settings(a: &App) -> Element<'_, Msg> {
    let p = a.p;
    let l = &a.local;
    let on = l.get("on").and_then(Value::as_bool).unwrap_or(false);
    let here = l.get("nvidia").and_then(Value::as_bool).unwrap_or(false);
    let mut c = Column::new().spacing(14.0).push(w::h2(&p, "Settings"));
    // where models are made: the PC found by itself, or another one typed in (Use another PC…)
    let editing = a.server_edit.is_some();
    let srv = a.server_edit.clone().unwrap_or_else(|| if a.up == Some(true) { format!("{} · found by itself", crate::glass::host(a)) } else { a.base.clone() });
    let field = crate::k::input(w::input(&p, "http://nvidia-pc:8191", &srv, 13.0, Msg::Server).on_submit(Msg::ServerDone).width(Length::Fixed(380.0)).padding(8.0), "forge-server-settings");
    let mut svc = column![
        tb("Where models are made", 14.0, p.text),
        t("Hearth Forge's own service on your Nvidia PC (port 8191, this PC and your Tailscale devices only), found by itself on the Hearth network. From another device, type that PC's name; a model too big for one PC is made on a bigger PC of yours the same way.", 12.0, p.text),
        row![field, if editing { crate::k::chip(&p, "Use it", true, Sz::Sm, Some(Msg::ServerDone)) } else { crate::k::chip(&p, "Use another PC…", false, Sz::Sm, Some(Msg::EditServer)) }].spacing(8.0).align_y(iced::Center),
    ]
    .spacing(6.0);
    if here {
        svc = svc.push(if on {
            row![t("On this PC: on (it starts a minute after you sign in, and waits while you play)", 12.0, p.text), crate::k::chip(&p, "Turn it off", false, Sz::Sm, Some(Msg::TurnOff))].spacing(10.0).align_y(iced::Center)
        } else {
            row![t("On this PC: not set up.", 12.0, p.text), crate::k::chip(&p, "Set up Hearth Forge on this PC", true, Sz::Sm, Some(Msg::SetUp))].spacing(10.0).align_y(iced::Center)
        });
    }
    c = c.push(crate::glass::inner_card_fit(&p, svc));
    c = c.push(row![
        crate::glass::inner_card_fit(&p, key_row(a, "tripo3d", "Your Tripo3D key", "From tripo3d.ai. Kept in the system's password store; Hearth Forge reads it only to ask Tripo3D, and never writes it anywhere.")),
        crate::glass::inner_card_fit(&p, key_row(a, "huggingface", "Your Hugging Face key (only for models that ask for it)", "Stable Fast 3D, SPAR3D and Meta's models ask you to accept their licence on huggingface.co first; then Get uses this key. Kept in the password store.")),
    ]
    .spacing(14.0));
    c = c.push(row![
        crate::glass::inner_card_fit(&p, folder(a, "godotProject", "Gravesleep's Godot project", "Its folder (with project.godot). Send to Godot puts the .glb in its assets/forge.")),
        crate::glass::inner_card_fit(&p, folder(a, "o3deProject", "Noclip Protocol's O3DE project", "Its folder (with project.json). Send to O3DE puts the .fbx in its Assets/Forge.")),
    ]
    .spacing(14.0));
    // Make › Monsters by AI (the owner, Dec 21, 2026): which model makes them and which rigger rigs them, and whether
    // the Nvidia PC has them (checked live from its status; said so when it can't be asked)
    let have = |id: &str, name: &str| -> String {
        if a.up != Some(true) {
            format!("{name}: can't tell (the Nvidia PC isn't reachable)")
        } else if a.installed(id) {
            format!("{name} ✓")
        } else {
            format!("{name}: not got yet (All models › Get)")
        }
    };
    let mm = a.pref("monsterModel", "hunyuan3d-2.1");
    let mr = a.pref("monsterRigger", "unirig");
    let mon = column![
        tb("Monsters made by AI", 14.0, p.text),
        t("Make › Monsters: its settings become a detailed concept picture (Hearth Imagine's picture model), then a full-detail model with real textures (PBR), rigged and given its moves on the Nvidia PC. Quick sketch on the Monsters tab makes them from parts instead.", 12.0, p.text),
        row![t("Made with", 12.0, p.text).width(Length::Fixed(90.0)), crate::segp(a, "monsterModel", "hunyuan3d-2.1", &[("hunyuan3d-2.1", "Hunyuan3D 2.1"), ("trellis-2", "TRELLIS.2")])].spacing(8.0).align_y(iced::Center),
        row![t("Rigged by", 12.0, p.text).width(Length::Fixed(90.0)), crate::segp(a, "monsterRigger", "unirig", &[("unirig", "UniRig"), ("puppeteer", "Puppeteer")])].spacing(8.0).align_y(iced::Center),
        t(format!("{} · {}{}", have(mm.as_str(), if mm == "trellis-2" { "TRELLIS.2" } else { "Hunyuan3D 2.1" }), have(mr.as_str(), if mr == "puppeteer" { "Puppeteer" } else { "UniRig" }),
                  if mm == "trellis-2" { String::new() } else { format!(" · {}", have("hunyuan3d-2", "Hunyuan3D 2.0 (paints its textures)")) }), 12.0, p.muted),
    ]
    .spacing(6.0);
    c = c.push(crate::glass::inner_card_fit(&p, mon));
    c = c.push(t(if l.get("blender").and_then(Value::as_bool).unwrap_or(false) { "Blender is here: saving .obj .fbx .stl .usdz, fewer faces and printing work." } else { "Saving .obj .fbx .stl .usdz, fewer faces and printing use Blender: Hearth 3D gets it for you." }, 12.0, p.muted));
    if !a.said.is_empty() {
        c = c.push(t(a.said.split('\u{1}').next().unwrap_or("").to_string(), 12.0, p.text));
    }
    scrollable(container(c).padding(Padding { top: 0.0, right: 10.0, bottom: 0.0, left: 0.0 })).id("forge-main").height(Length::Fill).into()
}

fn folder<'a>(a: &'a App, k: &'static str, label: &str, hint: &str) -> Element<'a, Msg> {
    let p = a.p;
    let v = a.pref(k, "");
    let id = if k == "godotProject" { "forge-folder-godot" } else { "forge-folder-o3de" };
    column![tb(label.to_string(), 14.0, p.text), t(hint.to_string(), 12.0, p.text), crate::k::input(w::input(&p, "found by itself", &v, 13.0, move |s| Msg::Folder(k, s)).width(Length::Fill).padding(8.0), id)].spacing(6.0).into()
}
