//! Hearth Forge's Liquid Glass look (the owner, Dec 20, 2026: "i like the liquid glass aproach", "lets do it"; boards
//! docs/mockups/forge-liquid-glass, checklist docs/mockups/checklists/forge-liquid-glass.md): the model fills the window
//! behind everything, and every control floats over it on glass: the top bar (the icon, the name, Make · Rig · Animate ·
//! Models, the PC that makes the models, the window's buttons), the kind tabs, the left panel (how to make it), the
//! right panel (where it goes), the view bar over the model and the cards under it. Models and Settings: a side list
//! and one big glass panel. The glass follows Glass on or off, Reduce see-through, light or dark and the accent
//! (hearth_ui::theme::panel_glass, ui::float_panel); a narrow window shows one panel at a time (its tabs over it).
//!
//! A panel takes every click on its empty parts for itself, so clicking or dragging on glass never turns the model
//! under it; the model turns wherever no glass is.

use crate::{k, App, Msg};
use hearth_oss::w;
use hearth_ui::keynav;
use hearth_ui::ui::{self, t, tb};
use hearth_ui::Pal;
use iced::widget::{column, container, mouse_area, row, scrollable, Column, Row, Space};
use iced::{mouse, Background, Color, Element, Length, Padding, Theme};
use serde_json::Value;

pub type E<'a> = Element<'a, Msg>;

/// The space between the panels and round the window's edge.
pub const GAP: f32 = 14.0;
/// Narrower than this (a handheld at 200 %, a window half a screen wide): one panel at a time.
pub const COMPACT_W: f32 = 1000.0;

/// One page in the look: the model behind (None: the soft room alone), and what floats over it.
pub struct Page<'a> {
    pub stage: Option<E<'a>>,
    pub body: Body<'a>,
    pub credit: (&'static str, &'static str),
}

pub enum Body<'a> {
    /// The make pages, Rig and Animate: a left panel, the middle over the model, a right panel; their names for the
    /// narrow window's tabs.
    Three { left: E<'a>, middle: E<'a>, right: E<'a>, names: [&'static str; 3] },
    /// Models, Made, Waiting, Settings: the side list and one big glass panel.
    Two { side: E<'a>, main: E<'a>, names: [&'static str; 2] },
    /// Laid out already (the Make page, by Edit layout): as it is.
    One(E<'a>),
    /// Laid out already, one panel at a time in a narrow window: with the tabs that pick it.
    Tabbed(E<'a>, Vec<&'static str>),
}

/// The window is narrow now (one panel at a time).
pub fn compact(a: &App) -> bool {
    a.size.width < COMPACT_W
}

/// In a narrow window only panel `i` of `n` shows: the others' controls are no stops while they're made (the keys
/// never land on something out of sight). Call with `n` 0 to end it.
pub fn only(a: &App, i: usize, n: usize) {
    let shown = match (n, i) {
        (0, _) => true,
        // three panels show as four tabs: the left, the model, its details (the cards under it), the right
        (3, 0) => a.pane == 0,
        (3, 1) => a.pane == 1 || a.pane == 2,
        (3, _) => a.pane >= 3,
        _ => a.pane.min(n - 1) == i,
    };
    keynav::hidden(n > 0 && compact(a) && !shown);
}

/// Inside the middle in a narrow window: the model's tab (1: the view bar and what's over the model) or its details'
/// tab (2: the cards under it); the other one's controls are no stops while they're made.
pub fn part(a: &App, which: usize) {
    if compact(a) && (a.pane == 1 || a.pane == 2) {
        keynav::hidden(a.pane != which);
    }
}

/// The three panels' tabs in a narrow window.
pub fn three_names(left: &'static str, right: &'static str) -> Vec<&'static str> {
    vec![left, "The model", "Details", right]
}

/// How a picture fills its tile: Cover on the graphics card; drawn by the CPU (tiny-skia doesn't clip a covering
/// picture to its tile, so it spilled over the text round it) `cpu` instead (Contain for photos, Fill for texture maps).
pub fn cover(cpu: iced::ContentFit) -> iced::ContentFit {
    if hearth_ui::app::gpu_started() {
        iced::ContentFit::Cover
    } else {
        cpu
    }
}

/// A panel's glass (or solid, with Glass off or Reduce see-through), taking the clicks on its empty parts.
pub fn panel<'a>(a: &App, inner: impl Into<E<'a>>, pad: f32, radius: f32) -> container::Container<'a, Msg> {
    container(inner).padding(pad).style(ui::float_panel(a.p, a.glass, radius))
}

/// Clicks, drags and scrolling on `el`'s empty parts stay there (never reach the model under it).
pub fn shield<'a>(el: impl Into<E<'a>>) -> E<'a> {
    mouse_area(el).on_press(Msg::Nothing).interaction(mouse::Interaction::Idle).into()
}

/// A side panel: its body scrolls when it's taller than the window (its id: the keys keep the focus in sight), with
/// what stays at its foot (the page's big button) under it.
pub fn side<'a>(a: &App, id: &'static str, width: f32, body: E<'a>, foot: Option<E<'a>>) -> E<'a> {
    side_raw(a, width, scroll_foot(id, body, foot))
}

/// A body that scrolls with its foot pinned under it (a side panel's inside).
pub fn scroll_foot<'a>(id: &'static str, body: E<'a>, foot: Option<E<'a>>) -> E<'a> {
    let mut c = Column::new().push(scrollable(container(body).padding(Padding { top: 0.0, right: 10.0, bottom: 0.0, left: 0.0 })).id(id).height(Length::Fill));
    if let Some(f) = foot {
        c = c.push(container(f).padding(Padding { top: 10.0, right: 10.0, bottom: 0.0, left: 0.0 }));
    }
    c.height(Length::Fill).into()
}

/// A side panel around what's already made (its own scrolling inside).
pub fn side_raw<'a>(a: &App, width: f32, inner: E<'a>) -> E<'a> {
    let w = if compact(a) { Length::Fill } else { Length::Fixed(side_w(a, width)) };
    shield(panel(a, inner, 0.0, a.p.r(24.0)).padding(Padding { top: 20.0, right: 10.0, bottom: 20.0, left: 20.0 }).width(w).height(Length::Fill))
}

/// The middle over the model: the view bar, `over` (the note, the model's card and its state, laid over the model
/// itself: see [`over`]) and the cards under it (each part glass; the model shows and turns everywhere between them).
pub fn middle<'a>(a: &App, tools: E<'a>, over: E<'a>, below: Option<E<'a>>, stage: Option<E<'a>>) -> E<'a> {
    keynav::hidden(false);
    // drawn by the CPU, the model sits between the view bar and the cards (see split_stage)
    let over: E<'a> = match stage {
        Some(st) => container(iced::widget::stack![container(st).width(Length::Fill).height(Length::Fill), over]).clip(true).width(Length::Fill).height(Length::Fill).into(),
        None => over,
    };
    if compact(a) && a.pane == 2 {
        // a narrow window's Details tab: the cards under the model, the model still behind them
        let b: E<'a> = below.unwrap_or_else(|| Space::new().into());
        return column![shield(panel(a, b, 10.0, a.p.r(22.0)).width(Length::Fill)), Space::new().height(Length::Fill)].height(Length::Fill).into();
    }
    if compact(a) {
        return column![shield(panel(a, tools, 6.0, a.p.r(18.0)).width(Length::Fill)), container(over).width(Length::Fill).height(Length::Fill)].height(Length::Fill).into();
    }
    let mut c = column![shield(panel(a, tools, 6.0, a.p.r(18.0)).width(Length::Fill)), container(over).width(Length::Fill).height(Length::Fill)];
    if let Some(b) = below {
        c = c.push(shield(panel(a, b, 10.0, a.p.r(22.0)).width(Length::Fill)));
    }
    c.width(Length::Fill).height(Length::Fill).into()
}

/// What lies over the model: `top` (the note and the model's card) and `bottom` (its state, a switch), the model
/// between them. On a light look the bottom line sits on glass, so it reads over the dark room.
pub fn over<'a>(a: &App, top: E<'a>, bottom: E<'a>) -> E<'a> {
    let bottom: E<'a> = if a.p.dark { shield(container(bottom).padding(Padding { top: 0.0, right: 6.0, bottom: 0.0, left: 6.0 })) } else { shield(panel(a, bottom, 8.0, a.p.r(14.0))) };
    column![container(top).padding(Padding { top: 10.0, right: 0.0, bottom: 0.0, left: 0.0 }), Space::new().height(Length::Fill), container(bottom).padding(Padding { top: 0.0, right: 0.0, bottom: 10.0, left: 0.0 })].width(Length::Fill).height(Length::Fill).into()
}

/// The view bar's controls: the views first, the tools at its right end, as the boards have it; where the middle is
/// too narrow for one line (a laptop at 150 %), they wrap onto a second line instead of being cut off.
pub fn tools<'a>(a: &App, first: E<'a>, rest: Vec<E<'a>>) -> E<'a> {
    let wide = a.size.width >= 1500.0;
    let mut r = Row::new().spacing(8.0).push(first);
    if wide {
        r = r.push(Space::new().width(Length::Fill));
        for e in rest {
            r = r.push(e);
        }
        r.align_y(iced::Alignment::Start).into()
    } else {
        for e in rest {
            r = r.push(e);
        }
        r.wrap().vertical_spacing(6.0).into()
    }
}

/// A side panel's width: a little narrower on a smaller window (a laptop at 150 %), so the model keeps its room.
pub fn side_w(a: &App, w: f32) -> f32 {
    if a.size.width < 1500.0 {
        (w * 0.84).round()
    } else {
        w
    }
}

/// Where the model is drawn: behind the whole window on the graphics card (the boards), or, drawn by the CPU, in the
/// middle between the view bar and the cards (tiny-skia draws a picture or the model's lines over glass laid on top of
/// them, so there the glass never lies over the model). Returns (behind the window, in the middle).
pub fn split_stage<'a>(stage: E<'a>) -> (Option<E<'a>>, Option<E<'a>>) {
    if hearth_ui::app::gpu_started() {
        (Some(stage), None)
    } else {
        (None, Some(stage))
    }
}

/// A small glass note over the model (Drag to turn it…).
pub fn note<'a>(a: &App, s: impl Into<String>) -> E<'a> {
    shield(panel(a, t(s.into(), 13.0, a.p.text), 0.0, a.p.r(16.0)).padding(Padding { top: 8.0, right: 14.0, bottom: 8.0, left: 14.0 }))
}

/// The drop area for a photo, and the words box beside it (a dashed-looking glass well).
pub fn drop_box(p: &Pal) -> impl Fn(&Theme) -> container::Style {
    let p = *p;
    move |_| container::Style {
        background: Some(Background::Color(Pal::a(p.accent, 0.06))),
        border: iced::Border { color: Pal::a(p.accent, 0.45), width: 1.5, radius: p.r(14.0).into() },
        ..container::Style::default()
    }
}

/// The model's card over the model (its name and numbers).
pub fn card<'a>(a: &App, inner: impl Into<E<'a>>, width: f32) -> E<'a> {
    shield(panel(a, inner, 14.0, a.p.r(16.0)).width(Length::Fixed(width)))
}

/// A card inside the bottom panel (Its materials, Ready it for, In the game…): as tall as the panel.
pub fn inner_card<'a>(p: &Pal, inner: impl Into<E<'a>>) -> E<'a> {
    container(inner_card_fit(p, inner)).height(Length::Fill).into()
}

/// A card in a page that scrolls (Settings): as tall as what's in it (never Fill inside a scrollable).
pub fn inner_card_fit<'a>(p: &Pal, inner: impl Into<E<'a>>) -> E<'a> {
    let p = *p;
    container(inner)
        .padding(14.0)
        .width(Length::Fill)
        .style(move |_: &Theme| container::Style {
            background: Some(Background::Color(Pal::a(p.text, if p.dark { 0.04 } else { 0.05 }))),
            border: iced::Border { color: Pal::a(p.text, 0.10), width: 1.0, radius: p.r(16.0).into() },
            ..container::Style::default()
        })
        .into()
}

/// The PC that makes the models, live from the service (red flag 18: what it says now, never a saved guess).
pub fn host(a: &App) -> String {
    // found by itself on the Hearth network: that PC's .hearth name
    if let Some(f) = a.found.as_ref().filter(|f| !f.is_empty()) {
        return f.clone();
    }
    if let Some(h) = a.status.get("host").and_then(Value::as_str).filter(|h| !h.is_empty()) {
        return h.to_string();
    }
    let h = a.base.trim_start_matches("http://").trim_start_matches("https://").split([':', '/']).next().unwrap_or("").to_string();
    if h.is_empty() || h == "127.0.0.1" || h == "localhost" || h == "::1" {
        a.here.clone()
    } else {
        h
    }
}

/// The top bar's state of the PC: its name, its card and memory, and what it's doing (green), or why it can't make.
pub fn status_pill<'a>(a: &App) -> E<'a> {
    let p = a.p;
    let (dot, words) = match a.up {
        Some(true) => {
            let doing = if a.status.get("running").map(|r| !r.is_null()).unwrap_or(false) {
                "making"
            } else if a.status.get("playing").and_then(Value::as_bool) == Some(true) {
                "waiting while you play"
            } else {
                "ready"
            };
            let card = a.card();
            let what = if card.is_empty() { format!("{} · Hearth Forge is on · {doing}", host(a)) } else { format!("{} · {card} · {} GB · {doing}", host(a), a.vram_gb()) };
            (w::green(), what)
        }
        Some(false) if a.finding => (p.muted, "Looking on your devices…".to_string()),
        Some(false) => (w::yellow(), "Nvidia PC not reachable".to_string()),
        None => (p.muted, "Looking for the Nvidia PC…".to_string()),
    };
    let r = row![container(Space::new()).width(Length::Fixed(8.0)).height(Length::Fixed(8.0)).style(ui::boxed(dot, 4.0, None)), t(words, 13.0, p.text).wrapping(iced::widget::text::Wrapping::None)].spacing(8.0).align_y(iced::Center);
    container(r)
        .padding(Padding { top: 7.0, right: 14.0, bottom: 7.0, left: 12.0 })
        .style(move |_: &Theme| container::Style {
            background: Some(Background::Color(Pal::mix(Color { a: 1.0, ..p.panel }, dot, 0.12))),
            border: iced::Border { color: Pal::mix(p.line, dot, 0.55), width: 1.0, radius: 999.0.into() },
            ..container::Style::default()
        })
        .into()
}

/// The PC's state in a narrow window's top bar: its colour and a word (ready, making, not reachable).
pub fn status_dot<'a>(a: &App) -> E<'a> {
    let p = a.p;
    let (dot, word) = match a.up {
        Some(true) if a.status.get("running").map(|r| !r.is_null()).unwrap_or(false) => (w::green(), "making"),
        Some(true) if a.status.get("playing").and_then(Value::as_bool) == Some(true) => (w::green(), "waits while you play"),
        Some(true) => (w::green(), "ready"),
        Some(false) if a.finding => (p.muted, "looking…"),
        Some(false) => (w::yellow(), "PC not reachable"),
        None => (p.muted, "looking…"),
    };
    row![container(Space::new()).width(Length::Fixed(8.0)).height(Length::Fixed(8.0)).style(ui::boxed(dot, 4.0, None)), t(word, 12.0, p.text).wrapping(iced::widget::text::Wrapping::None)].spacing(6.0).align_y(iced::Center).into()
}

/// Make · Rig · Animate · Models (the page switch in the top bar).
pub fn page_switch<'a>(a: &App, size: f32) -> E<'a> {
    let on = |x: &str| match a.page {
        "rig" | "rigged" => x == "rig",
        "animate" => x == "animate",
        "models" | "made" | "waiting" | "settings" => x == "models",
        _ => x == "make",
    };
    let p = a.p;
    container(k::pills(&p, vec![("Make".into(), on("make"), Msg::Page("make")), ("Rig".into(), on("rig"), Msg::Page("rig")), ("Animate".into(), on("animate"), Msg::Page("animate")), ("Models".into(), on("models"), Msg::Page("models"))], size))
        .padding(3.0)
        .style(move |_: &Theme| ui::glass_track(&p))
        .into()
}

/// The kind tabs: Make a model · Characters · Clothing · Weapons & items · Monsters · All models.
pub fn kind_tabs<'a>(a: &App) -> E<'a> {
    let p = a.p;
    let mut items: Vec<(String, bool, Msg)> = vec![("Make a model".into(), matches!(a.page, "make" | "rig" | "animate" | "rigged"), Msg::Page("make"))];
    for (key, l) in crate::gen::GENS {
        items.push((l.to_string(), a.page == key, Msg::Page(key)));
    }
    items.push(("All models".into(), matches!(a.page, "models" | "made" | "waiting" | "settings"), Msg::Page("models")));
    shield(panel(a, k::pills(&p, items, 13.0), 5.0, 999.0))
}

/// The narrow window's tabs: which panel shows.
fn pane_tabs<'a>(a: &App, names: &[&'static str]) -> E<'a> {
    let p = a.p;
    let items: Vec<(String, bool, Msg)> = names.iter().enumerate().map(|(i, n)| (n.to_string(), a.pane == i, Msg::Pane(i))).collect();
    shield(panel(a, k::pills(&p, items, 13.0), 5.0, 999.0))
}

/// The credit every board ends with, small at the bottom right.
fn credit<'a>(p: &Pal, bold: &str, after: &str) -> E<'a> {
    container(row![t("Hearth Forge · ", 11.0, p.muted), tb(bold.to_string(), 11.0, Pal::mix(p.muted, p.text, 0.4)), t(after.to_string(), 11.0, p.muted)].align_y(iced::Center).wrap())
        .padding(Padding { top: 2.0, right: 8.0, bottom: 0.0, left: 8.0 })
        .width(Length::Fill)
        .align_x(iced::alignment::Horizontal::Right)
        .into()
}

/// The room behind everything: the model's own viewport, or (pages without a model) a soft dark room in the look's
/// colours (see-through on Firebox when the window is).
fn backdrop<'a>(a: &App, stage: Option<E<'a>>) -> E<'a> {
    let p = a.p;
    let top = Pal::mix(p.bg, p.panel, 0.35);
    let bottom = Pal::mix(p.bg, if p.dark { Color::BLACK } else { Color::WHITE }, 0.25);
    let lin = iced::gradient::Linear::new(iced::Radians(std::f32::consts::PI)).add_stop(0.0, top).add_stop(1.0, bottom);
    let inner: E<'a> = stage.unwrap_or_else(|| Space::new().width(Length::Fill).height(Length::Fill).into());
    container(inner)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |_: &Theme| container::Style { background: Some(Background::Gradient(iced::Gradient::Linear(lin))), ..container::Style::default() })
        .into()
}

/// The whole window: the model behind, the glass over it.
pub fn window<'a>(a: &'a App, bar: E<'a>, tabs: E<'a>, pg: Page<'a>) -> E<'a> {
    let p = a.p;
    let narrow = compact(a);
    let tabs_row = row![tabs].spacing(10.0).align_y(iced::Center);
    let body: E<'a> = match pg.body {
        Body::Three { left, middle, right, names } if narrow => {
            let shown = match a.pane.min(3) {
                0 => left,
                1 | 2 => middle,
                _ => right,
            };
            column![pane_tabs(a, &three_names(names[0], names[2])), shown].spacing(8.0).height(Length::Fill).into()
        }
        Body::Three { left, middle, right, .. } => row![left, middle, right].spacing(GAP).height(Length::Fill).into(),
        Body::Two { side, main, names } if narrow => {
            let shown = if a.pane == 0 { side } else { main };
            column![pane_tabs(a, &names), shown].spacing(10.0).height(Length::Fill).into()
        }
        Body::Two { side, main, .. } => row![side, main].spacing(GAP).height(Length::Fill).into(),
        Body::One(e) => e,
        Body::Tabbed(e, names) => column![pane_tabs(a, &names), e].spacing(10.0).height(Length::Fill).into(),
    };
    let body = hearth_ui::motion::rise(body, a.motion.get("page", 1.0));
    let credit_el: E<'a> = if narrow { Space::new().into() } else { credit(&p, pg.credit.0, pg.credit.1) };
    let tabs_el: E<'a> = if narrow {
        // one line that scrolls sideways (a handheld): the tabs never take two lines of its little height
        scrollable(tabs_row).direction(scrollable::Direction::Horizontal(scrollable::Scrollbar::new().width(2.0).scroller_width(2.0))).width(Length::Fill).into()
    } else {
        container(tabs_row.wrap()).width(Length::Fill).into()
    };
    let fg = column![bar, tabs_el, body, credit_el]
        .spacing(if narrow { 8.0 } else { 12.0 })
        .padding(Padding { top: GAP, right: GAP + 2.0, bottom: 6.0, left: GAP + 2.0 });
    let all = container(iced::widget::stack![backdrop(a, pg.stage), fg]).clip(true).width(Length::Fill).height(Length::Fill).style(ui::boxed(Color::TRANSPARENT, p.window_corner, Some((p.line, 1.0))));
    ui::edges(all.into(), Msg::Resize)
}

/// The top bar: the window's own title bar in a long pill of glass (Describe it, dragging and the window's buttons
/// work as in every Hearth app).
pub fn top_bar<'a>(a: &'a App) -> E<'a> {
    let p = a.p;
    let narrow = compact(a);
    let middle: E<'a> = if narrow {
        container(row![page_switch(a, 12.0), Space::new().width(Length::Fill), status_dot(a)].spacing(8.0).align_y(iced::Center)).width(Length::FillPortion(30)).into()
    } else {
        container(row![page_switch(a, 14.0), Space::new().width(Length::Fill), status_pill(a)].spacing(10.0).align_y(iced::Center)).width(Length::FillPortion(30)).into()
    };
    let msgs = ui::TitleMsgs { drag: Msg::Drag, maximize: Msg::Max, minimize: Some(Msg::Min), close: Msg::Close };
    let bar = hearth_ui::describe::title_bar_glass(&p, &a.describe, w::mark("HF", "or", 32.0), if narrow { "" } else { "Hearth Forge" }, Some(middle), msgs, Msg::Describe(hearth_ui::describe::DMsg::Open), a.glass);
    panel(a, bar, 0.0, 999.0).padding(Padding { top: 8.0, right: 10.0, bottom: 8.0, left: 4.0 }).width(Length::Fill).into()
}

/// Keys and the controller: the stops of this view start here (the focus ring, if someone's using the keys).
pub fn keys_begin(a: &App) {
    keynav::begin(a.focus, a.p.accent);
    keynav::group("forge-top");
}
