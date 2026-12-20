//! Hearth Memory's window: This PC (board 01, a graphics card with its own memory; board 02, shared memory), Your
//! devices (board 03), Settings, and the controller view (board 04). Each part of each page is a block (Edit layout).

use crate::look::{self, gbw, Kind, Look, GB};
use crate::{App, Msg, Page, PAGES};
use hearth_oss_kit_a::{self as k, Ch, Sz, Tag, E};
use hearth_ui::ui::{self, t, tb, TitleMsgs, G};
use hearth_ui::Pal;
use iced::widget::text::Wrapping;
use iced::widget::{column, container, row, scrollable, stack, Column, Row, Space};
use iced::{Background, Border, Color, Length, Task, Theme};
use serde_json::json;

const ORANGE: Color = Color { r: 1.0, g: 0.553, b: 0.243, a: 1.0 };
const SAND: Color = Color { r: 0.48, g: 0.42, b: 0.38, a: 1.0 };
const INK: Color = Color { r: 0.106, g: 0.059, b: 0.024, a: 1.0 };

fn glass_tint(p: &Pal, tint: Color) -> Color {
    if tint.a == 0.0 { tint } else { p.glass_surface(tint, p.text) }
}

fn glass_ink(p: &Pal, tint: Color) -> Color {
    if tint.a == 0.0 { tint } else { p.glass_surface(tint, p.ink) }
}

fn rim(p: &Pal, line: Option<(Color, f32)>) -> Option<(Color, f32)> {
    match line {
        Some((c, w)) if c == p.line && p.glass_alpha().is_some() => Some((p.glass_rim(), w)),
        other => other,
    }
}

fn pane(p: Pal, tint: Color, radius: f32, line: Option<(Color, f32)>) -> impl Fn(&Theme) -> container::Style {
    ui::boxed(glass_tint(&p, tint), radius, rim(&p, line))
}

fn g1(b: u64) -> String {
    let v = b as f64 / GB as f64;
    if v >= 100.0 { format!("{v:.0}") } else { format!("{v:.1}") }
}

fn portion(x: u64, total: u64) -> u16 {
    ((x as f64 / total.max(1) as f64) * 1000.0).round().clamp(1.0, 65_000.0) as u16
}

fn cap<'a>(p: &Pal, s: &str) -> E<'a, Msg> {
    container(k::cap::<Msg>(p, s)).padding(k::pad(16.0, 0.0, 8.0, 0.0)).into()
}

fn line_row<'a>(p: &Pal, inner: impl Into<E<'a, Msg>>) -> E<'a, Msg> {
    column![container(inner).padding(k::pad(9.0, 0.0, 9.0, 0.0)).width(Length::Fill), ui::hline(Pal::mix(p.line, p.bg, 0.4))].into()
}

fn key_dot<'a>(p: &Pal, c: Color, s: String) -> E<'a, Msg> {
    row![container(Space::new()).width(Length::Fixed(9.0)).height(Length::Fixed(9.0)).style(ui::boxed(c, 2.0, None)), t(s, 12.0, p.muted).wrapping(Wrapping::None)].spacing(6.0).align_y(iced::Center).into()
}

fn safe_line<'a>(p: &Pal, s: &str) -> E<'a, Msg> {
    line_row(p, row![k::dot::<Msg>(k::GREEN, 8.0), k::para(p.text, s.to_string(), 13.0)].spacing(12.0).align_y(iced::Center))
}

fn panel<'a>(p: &Pal, inner: impl Into<E<'a, Msg>>) -> E<'a, Msg> {
    container(inner).padding(k::pad(16.0, 18.0, 16.0, 18.0)).width(Length::Fill).style(pane(*p, p.panel2, p.r(12.0), Some((p.line, 1.0)))).into()
}

/// A labelled bar of parts: each part as wide as its size, its words on it when it fits.
fn stack_bar<'a>(p: &Pal, parts: Vec<(String, u64, Color)>, total: u64, h: f32) -> E<'a, Msg> {
    let mut r = Row::new();
    let used: u64 = parts.iter().map(|x| x.1).sum();
    for (label, size, c) in parts {
        if size == 0 {
            continue;
        }
        let fits = !label.is_empty() && (size as f64 / total.max(1) as f64) > 0.07;
        let fg = if c == SAND { Pal::a(Color::WHITE, 0.75) } else { INK };
        let inner: E<'a, Msg> = if fits { tb(label, 11.0, fg).wrapping(Wrapping::None).into() } else { Space::new().into() };
        r = r.push(container(inner).center_x(Length::FillPortion(portion(size, total))).center_y(Length::Fixed(h)).clip(true).style(ui::boxed(c, 0.0, None)));
    }
    if total > used {
        r = r.push(Space::new().width(Length::FillPortion(portion(total - used, total))).height(Length::Fixed(h)));
    }
    container(r).width(Length::Fill).height(Length::Fixed(h)).clip(true).style(pane(*p, Pal::mix(p.bg, Color::BLACK, 0.25), p.r(8.0), Some((p.line, 1.0)))).into()
}

fn on_tag<'a>(a: &App) -> E<'a, Msg> {
    let on = a.on();
    k::click(k::tag::<Msg>(&a.p, if on { "ON" } else { "OFF" }, if on { Tag::Ok } else { Tag::Dk }), Some(Msg::Set("on", json!(!on))))
}

/// A switch for one of the settings: shown off while Hearth Memory itself is off.
fn sw<'a>(a: &App, key: &'static str, d: bool) -> E<'a, Msg> {
    let v = a.b(key, d);
    k::switch(&a.p, v, Some(Msg::Set(key, json!(!v))))
}

/// A switch that can't work on this device: greyed, off, pressing it does nothing (red flag 17; its why is said
/// under it).
fn sw_off<'a>(a: &App) -> E<'a, Msg> {
    let mut q = a.p;
    q.accent = Pal::mix(q.line, q.panel, 0.3);
    q.line = Pal::mix(q.line, q.panel, 0.5);
    k::switch::<Msg>(&q, false, None)
}

/// The item the controller is on, ringed (red flag 21: focus always visible), only after a controller was used.
fn ring<'a>(a: &App, key: &str, e: E<'a, Msg>) -> E<'a, Msg> {
    if !a.ring || focus_key(a).as_deref() != Some(key) {
        return e;
    }
    let p = a.p;
    hearth_ui::follow::focused(container(e).padding(k::pad(2.0, 8.0, 2.0, 8.0)).width(Length::Fill).style(ui::boxed(Pal::mix(p.panel2, p.accent, 0.10), p.r(8.0), Some((p.accent, 2.0)))))
}

/// The key of the item the controller is on.
pub fn focus_key(a: &App) -> Option<String> {
    targets(a).get(a.focus).map(|t| match t {
        Target::Limit => "limit".to_string(),
        Target::Game(exe, _) => format!("game:{exe}"),
        Target::Set(k, _) => k.to_string(),
    })
}

/// The helper isn't on this device yet, or an older one is: the card to set it up (the administrator's password,
/// once). Nothing turns on by itself.
fn setup_card(a: &App, l: &Look) -> E<'static, Msg> {
    let p = a.p;
    let useful = l.sys["card"]["supported"] == true || l.sys["limit"]["supported"] == true;
    if (l.sys_installed && !l.sys_outdated && l.card_paused().is_empty()) || (!useful && l.card_paused().is_empty()) {
        // installed and current, or nothing on this device needs it
        return Space::new().height(Length::Fixed(0.0)).into();
    }
    let (title, line, btn, m) = if !l.card_paused().is_empty() {
        ("RAM stopped borrowing from the card".to_string(), format!("It turned itself off: {} What was on the card went to the drive first. Your setting is as you left it.", l.card_paused()), "Turn back on", Msg::Resume)
    } else if l.sys_outdated {
        ("Hearth Memory's helper has an update".to_string(), "This version of Hearth Memory comes with a newer helper. Put it in place with the administrator's password.".to_string(), "Update helper", Msg::Install)
    } else {
        ("Set up Hearth Memory on this device".to_string(), "Borrowing between the card and the RAM, and the graphics limit, need Hearth Memory's helper on the system: installed once with the administrator's password. Nothing turns on until you turn it on.".to_string(), "Set up", Msg::Install)
    };
    container(row![column![tb(title, 14.0, p.text), k::para(p.muted, line, 12.0)].spacing(6.0).width(Length::Fill), k::chip(&p, btn, Ch::Acc, Sz::Md, Some(m))].spacing(16.0).align_y(iced::Center))
        .padding(k::pad(14.0, 18.0, 14.0, 18.0))
        .width(Length::Fill)
        .style(ui::boxed(glass_tint(&p, Pal::mix(p.panel2, p.accent, 0.06)), p.r(12.0), Some((Pal::mix(p.line, p.accent, 0.45), 1.0))))
        .into()
}

fn gb_seg<'a>(a: &App, key: &'static str, d: u64, opts: &[u64]) -> E<'a, Msg> {
    let v = a.n(key, d);
    k::seg(&a.p, opts.iter().map(|x| (format!("{x} GB"), v == *x, Msg::Set(key, json!(x)))).collect())
}

fn device_colours(d: &look::Device) -> (Color, Color) {
    if d.own_card {
        (k::rgb("#9be36b"), k::rgb("#4f9a3a"))
    } else if d.ram <= 8 * GB {
        (k::rgb("#5ec8ff"), k::rgb("#2f7fd6"))
    } else if d.name.contains("Legion") {
        (k::rgb("#ff8a7a"), k::rgb("#d6473f"))
    } else {
        (k::rgb("#ff7a7a"), k::rgb("#c94a5a"))
    }
}

fn dev_mark<'a>(d: &look::Device, size: f32) -> E<'a, Msg> {
    let (a, b) = device_colours(d);
    k::mark::<Msg>(&d.letters, a, b, size)
}

// ------------------------------------------------------------------ the left: your devices, what this has, how fast

fn devices_side(a: &App, l: &Look) -> E<'static, Msg> {
    let p = a.p;
    let mut c = Column::new().push(k::cap::<Msg>(&p, "Your devices")).push(k::gap(1.0, 8.0));
    for d in &l.devices {
        let body = row![dev_mark(d, 30.0), column![tb(d.name.clone(), 13.0, p.text).wrapping(Wrapping::None), t(d.sub.clone(), 11.0, p.muted).wrapping(Wrapping::None)].spacing(2.0)].spacing(10.0).align_y(iced::Center);
        c = c.push(k::side_row(&p, body, d.this, 52.0, if d.this { Msg::Go(Page::This) } else { Msg::Go(Page::Devices) }));
    }
    if l.kind == Kind::Card {
        c = c.push(cap(&p, "What this PC has"));
        c = c.push(k::para(p.muted, "A graphics card with its own memory, joined to the PC by its slot. Hearth lets each side borrow the other's spare memory. Borrowed memory is slower than the side's own, so it's used as overflow, never first.", 12.0));
        c = c.push(cap(&p, "How fast"));
        for s in &l.speeds {
            c = c.push(line_row(&p, row![t(s.what.clone(), 13.0, p.text), k::fill(), tb(s.how.clone(), 13.0, p.text)].align_y(iced::Center)));
        }
    } else {
        let gpu = l.shared.as_ref().map(|s| s.gpu.clone()).unwrap_or_default();
        c = c.push(cap(&p, "What this device has"));
        c = c.push(k::para(p.muted, format!("One memory for both. The processor and the {gpu} already use the same {}. Linux only lets graphics take part of it, and the BIOS sets aside a small slice that games mistake for \"the VRAM\". Hearth lifts both limits.", gbw(l.ram.total)), 12.0));
    }
    k::side(&p, scrollable(c), 300.0)
}

// ------------------------------------------------------------------ This PC: a graphics card with its own memory (board 01)

fn ram_box(a: &App, l: &Look) -> E<'static, Msg> {
    let p = a.p;
    let r = &l.ram;
    let parts = vec![(format!("Apps {}", g1(r.apps)), r.apps, k::GREEN), (String::new(), r.cache, k::YELLOW), (String::new(), r.lent, k::BLUE)];
    let keys = column![
        row![key_dot(&p, k::GREEN, "Apps and games".into()), key_dot(&p, k::YELLOW, format!("File cache {}", g1(r.cache))), key_dot(&p, k::BLUE, if l.card.as_ref().map(|c| c.knows_overflow).unwrap_or(true) { format!("Lent to the card {}", g1(r.lent)) } else { "Lent to the card (Nvidia doesn't say)".into() })].spacing(14.0),
        key_dot(&p, Pal::mix(p.bg, Color::BLACK, 0.25), format!("Free {}", g1(r.free))),
    ]
    .spacing(10.0);
    panel(&p, column![k::cap::<Msg>(&p, "The PC's RAM"), row![tb(gbw(r.total), 28.0, p.text), k::fill(), t(format!("{} GB in use", g1(r.total.saturating_sub(r.free + r.cache))), 12.0, p.muted)].align_y(iced::Alignment::End), stack_bar(&p, parts, r.total, 32.0), keys].spacing(12.0))
}

fn card_box(a: &App, l: &Look) -> E<'static, Msg> {
    let p = a.p;
    let Some(c) = l.card.clone() else { return Space::new().into() };
    let game = if l.running.is_empty() { format!("Games {}", g1(c.games)) } else { format!("{} · {}", l.running, g1(c.games)) };
    let parts = vec![(game, c.games, k::PINK), (String::new(), c.desktop, k::GREEN), (format!("RAM {}", g1(c.lent)), c.lent, ORANGE)];
    let keys = row![key_dot(&p, k::PINK, "Games".into()), key_dot(&p, k::GREEN, format!("Desktop {}", g1(c.desktop))), key_dot(&p, ORANGE, "Lent to the RAM".into())].spacing(14.0);
    panel(&p, column![k::cap::<Msg>(&p, &format!("The {}'s memory", c.name)), row![tb(gbw(c.total), 28.0, p.text), k::fill(), t(format!("{} GB in use", g1(c.used + c.lent)), 12.0, p.muted)].align_y(iced::Alignment::End), stack_bar(&p, parts, c.total, 32.0), keys].spacing(12.0))
}

fn flow_pill<'a>(p: &Pal, s: String, c: Color) -> E<'a, Msg> {
    container(tb(s, 12.5, c).wrapping(Wrapping::None)).padding(k::pad(8.0, 12.0, 8.0, 12.0)).style(ui::boxed(glass_tint(p, Pal::mix(p.panel, c, 0.1)), p.r(8.0), Some((Pal::mix(p.line, c, 0.6), 1.0)))).into()
}

fn middle(a: &App, l: &Look) -> E<'static, Msg> {
    let p = a.p;
    let known = l.card.as_ref().map(|c| c.knows_overflow).unwrap_or(false);
    column![
        flow_pill(&p, format!("RAM overflow → card · {} GB", g1(l.ram_to_card)), ORANGE),
        tb("⇄", 22.0, p.muted),
        flow_pill(&p, if known { format!("card overflow → RAM · {} GB", g1(l.card_to_ram)) } else { "card overflow → RAM".into() }, k::BLUE),
        container(t(if l.slot.is_empty() { "Moved through the card's slot".to_string() } else { format!("Moved through the card's slot\nat up to {} GB/s", (l.slot.parse::<f64>().unwrap_or(0.0)).round()) }, 12.0, p.muted)).center_x(Length::Fill),
    ]
    .spacing(12.0)
    .align_x(iced::Center)
    .width(Length::Fixed(230.0))
    .into()
}

fn history_graph(a: &App) -> E<'static, Msg> {
    let p = a.p;
    let a_vals: Vec<f32> = a.history.iter().map(|x| x.0).collect();
    let b_vals: Vec<f32> = a.history.iter().map(|x| x.1).collect();
    let max = a_vals.iter().chain(b_vals.iter()).copied().fold(1.0f32, f32::max) * 1.25;
    let g = |v: Vec<f32>, c: Color| ui::graph::<Msg>(ui::Graph { values: v, dashed: vec![], max, min: 0.0, color: c, grid: Color::TRANSPARENT, fill: false, width: 2.0, centred: false, gridlines: vec![] }, Length::Fill, Length::Fill);
    let lines: E<'static, Msg> = if a.history.len() < 2 { container(k::mu::<Msg>(&p, "Drawn as it happens: a point every 5 seconds while Hearth Memory is open.", 12.0)).center(Length::Fill).into() } else { stack![g(a_vals, ORANGE), g(b_vals, k::BLUE)].into() };
    panel(
        &p,
        column![
            row![k::h2::<Msg>(&p, "The last 10 minutes"), k::fill(), k::mu::<Msg>(&p, "memory moved each way", 12.0)].align_y(iced::Center),
            container(lines).height(Length::Fixed(150.0)).width(Length::Fill),
            row![key_dot(&p, ORANGE, "RAM overflow kept on the card".into()), key_dot(&p, k::BLUE, "Game textures kept in RAM".into())].spacing(16.0),
        ]
        .spacing(12.0),
    )
}

fn events(a: &App, l: &Look) -> E<'static, Msg> {
    let p = a.p;
    if l.events.is_empty() {
        return panel(&p, column![tb("Nothing to tell yet", 13.0, p.text), k::mu::<Msg>(&p, "When a game wants more than the card has, or a model doesn't fit, what Hearth did is told here.", 12.0)].spacing(6.0));
    }
    let mut r = Row::new().spacing(14.0);
    for e in l.events.iter().take(2) {
        r = r.push(container(panel(&p, column![tb(e.title.clone(), 13.0, p.text), k::para(p.muted, e.line.clone(), 12.5)].spacing(8.0))).width(Length::FillPortion(1)));
    }
    r.into()
}

fn borrowing(a: &App) -> Column<'static, Msg> {
    let p = a.p;
    let l = a.look.clone().unwrap_or_default();
    let mut c = Column::new().spacing(4.0).push(k::h2::<Msg>(&p, "Borrowing"));
    // RAM may borrow from the card: the helper's card tier
    let card_why = l.card_why();
    if card_why.is_empty() {
        c = c.push(ring(a, "ramFromCard", k::kv(&p, "RAM may borrow from the card", sw(a, "ramFromCard", false))));
        c = c.push(k::kv(&p, "Up to", gb_seg(a, "ramFromCardGb", 4, &[2, 4, 6, 8])));
        let now = if l.helper.on { format!(" Now: {} of the RAM's overflow is on the card.", gbw(l.ram_to_card)) } else if !l.helper.note.is_empty() { format!(" {}.", l.helper.note) } else { String::new() };
        c = c.push(k::para(p.muted, format!("Only memory the card isn't using, never more than half of it. Faster than swapping to the SSD; compressed memory still comes first.{now}"), 12.0));
    } else {
        c = c.push(ring(a, "ramFromCard", k::kv(&p, "RAM may borrow from the card", sw_off(a))));
        c = c.push(k::para(p.muted, card_why, 12.0));
    }
    c = c.push(k::gap(1.0, 6.0));
    // Games may borrow RAM: a Radeon card's overflow limit (a start-up setting); Nvidia's and Intel's drivers decide
    if a.games_limit_here() {
        c = c.push(ring(a, "gamesBorrow", k::kv(&p, "Games may borrow RAM", sw(a, "gamesBorrow", false))));
        c = c.push(k::kv(&p, "Up to", gb_seg(a, "gamesBorrowGb", 8, &[4, 8, 12])));
        c = c.push(k::para(p.muted, "When a game runs out of graphics memory, the textures it uses least go to RAM instead of it stuttering or closing. Used from the next start; off is Linux's own amount.", 12.0));
    } else {
        let why = match l.nvidia_driver.split('.').next().and_then(|x| x.parse::<u32>().ok()) {
            Some(v) if v >= 595 => format!("Nvidia's driver ({}) lends RAM to games by itself when the card is full; Hearth can't set how much.", l.nvidia_driver),
            Some(_) => format!("Nvidia's driver {} doesn't lend RAM to games: 595 or newer does it by itself (Settings › Apps › Drivers).", l.nvidia_driver),
            None => l.limit_why(),
        };
        c = c.push(ring(a, "gamesBorrow", k::kv(&p, "Games may borrow RAM", sw_off(a))));
        c = c.push(k::para(p.muted, why, 12.0));
    }
    c = c.push(k::gap(1.0, 6.0));
    c = c.push(ring(a, "aiBoth", k::kv(&p, "AI models may use both", sw(a, "aiBoth", true))));
    c = c.push(k::para(p.muted, "Ithil, Forge and Colibri split models too big for the card: part on the card, the rest in RAM. Off: Forge keeps each model whole on the card (faster when it fits); Ollama and Colibri always split by themselves.", 12.0));
    c
}

fn safe_card(a: &App) -> Column<'static, Msg> {
    let p = a.p;
    let mut c = Column::new().push(cap(&p, "Keeping it safe"));
    for s in ["A game starts: the card gets its memory back first", "Never more than half the card's spare memory", "Graphics driver hiccup: RAM overflow goes to the SSD at once, and you're told", "Turns itself off if anything looks wrong, tells you why, one tap to turn it back on"] {
        c = c.push(safe_line(&p, s));
    }
    c = c.push(cap(&p, "A Hearth Store app"));
    c.push(k::para(p.muted, "Off until you turn it on. Needs no restart on this PC.", 12.0))
}

fn card_page<'a>(a: &'a App, l: &Look) -> E<'a, Msg> {
    let p = a.p;
    let card_total = l.card.as_ref().map(|c| c.total).unwrap_or(0);
    let card_name = l.card.as_ref().map(|c| c.name.clone()).unwrap_or_default();
    let head = row![
        k::h1::<Msg>(&p, format!("One pool: {}", gbw(l.ram.total + card_total))),
        on_tag(a),
        k::fill(),
        k::mu::<Msg>(&p, format!("{} of RAM and {} on the {card_name}, each lending the other what it isn't using", gbw(l.ram.total), gbw(card_total)), 12.0),
    ]
    .spacing(12.0)
    .align_y(iced::Center);
    let three = row![container(ram_box(a, l)).width(Length::FillPortion(1)), middle(a, l), container(card_box(a, l)).width(Length::FillPortion(1))].spacing(18.0).align_y(iced::Center);
    let right = column![borrowing(a), safe_card(a)];
    hearth_ui::arrange::parts(
        &a.describe,
        &p,
        "card",
        vec![
            ("devices", devices_side(a, l)),
            ("head", head.into()),
            ("setup", setup_card(a, l)),
            ("restart", if a.restart_due() && !a.later { restart_card(a, l) } else { Space::new().height(Length::Fixed(0.0)).into() }),
            ("pool", three.into()),
            ("graph", history_graph(a)),
            ("events", events(a, l)),
            ("right", container(scrollable(right)).padding(k::pad(18.0, 20.0, 16.0, 20.0)).width(Length::Fixed(380.0)).height(Length::Fill).into()),
            ("said", k::said(&p, &a.said)),
        ],
        |ps| {
            let mid = scrollable(column![ps.take("head"), ps.take("setup"), ps.take("pool"), ps.take("graph"), ps.take("events"), ps.take("restart"), ps.take("said")].spacing(18.0).padding(k::pad(20.0, 26.0, 16.0, 26.0)));
            row![ps.take("devices"), container(mid).width(Length::Fill).height(Length::Fill), ui::vline(p.line), ps.take("right")].height(Length::Fill).into()
        },
        Msg::Describe,
    )
}

// ------------------------------------------------------------------ This PC: shared memory (board 02)

fn shared_bar(a: &App, l: &Look, h: f32, big: bool) -> E<'static, Msg> {
    let p = a.p;
    let s = l.shared.clone().unwrap_or_default();
    let gfx = s.graphics.saturating_sub(s.bios.min(s.graphics));
    let parts = vec![
        (if big { "BIOS".into() } else { format!("BIOS {}", g1(s.bios).trim_end_matches(".0")) }, s.bios, SAND),
        (format!("Graphics {} GB", g1(gfx)), gfx, k::PINK),
        (format!("Game and apps {}{}", g1(s.processor), if big { "" } else { " GB" }), s.processor, k::GREEN),
        (if big { String::new() } else { "Cache".into() }, s.cache, k::YELLOW),
    ];
    stack_bar(&p, parts, l.ram.total.max(s.bios + s.graphics + s.processor + s.cache), h)
}

fn ticks_row<'a>(p: &Pal, lo: u64, hi: u64, linux: u64, size: f32) -> E<'a, Msg> {
    let mut r = Row::new().align_y(iced::Center);
    let mut v = lo;
    let mut first = true;
    while v <= hi {
        if !first {
            r = r.push(k::fill());
        }
        let label = if v == lo { format!("{v} GB") } else if v == linux { format!("{v} (Linux's own limit)") } else { v.to_string() };
        r = r.push(t(label, size, p.muted).wrapping(Wrapping::None));
        first = false;
        v += 2;
    }
    r.width(Length::Fill).into()
}

fn limit_slider(a: &App, lo: u64, hi: u64) -> E<'static, Msg> {
    use iced::widget::slider as sl;
    let p = a.p;
    let v = a.limit_gb().clamp(lo, hi) as f32;
    sl(lo as f32..=hi as f32, v, Msg::Limit)
        .step(1.0)
        .width(Length::Fill)
        .on_release(Msg::LimitDone)
        .style(move |_: &Theme, _| sl::Style {
            rail: sl::Rail { backgrounds: (Background::Color(p.accent), Background::Color(Pal::mix(p.line, p.bg, 0.2))), width: 6.0, border: Border { color: Color::TRANSPARENT, width: 0.0, radius: 3.0.into() } },
            handle: sl::Handle { shape: sl::HandleShape::Circle { radius: 11.0 }, background: Background::Color(Color::from_rgb8(0xf6, 0xf3, 0xef)), border_width: 0.0, border_color: Color::TRANSPARENT },
        })
        .into()
}

fn limit_lo(a: &App) -> u64 {
    if a.limit_max() <= 6 { 2 } else { 4 }
}

fn linux_gb(l: &Look) -> u64 {
    l.shared.as_ref().map(|s| (s.linux_limit as f64 / GB as f64).round() as u64).unwrap_or(8)
}

fn restart_card(a: &App, l: &Look) -> E<'static, Msg> {
    let p = a.p;
    let set = l.sys["limit"]["gb"].as_u64().unwrap_or(0);
    let head = if set == 0 { "Linux's own limit is used again after a restart".to_string() } else if l.kind == Kind::Shared { format!("A new limit ({} GB) is used after a restart", set + a.bios_gb()) } else { format!("Games may borrow up to {set} GB after a restart") };
    let why = "The limit is a start-up setting. The old setting stays in the boot menu as \"Hearth OS (memory as before)\", and if the new one doesn't start, the next start goes back to it by itself. Hearth never restarts on its own.";
    container(
        column![
            row![k::tag::<Msg>(&p, "RESTART", Tag::Warn), tb(head, 15.0, p.text)].spacing(14.0).align_y(iced::Center),
            k::para(p.muted, why, 12.5),
            // on their own line, so they're never cut off at 150 % or on a narrow window (red flag 16)
            row![k::fill(), k::chip(&p, "Later", Ch::Plain, Sz::Md, Some(Msg::Later)), k::chip(&p, "Restart now", Ch::Acc, Sz::Md, Some(Msg::Restart))].spacing(10.0).align_y(iced::Center),
        ]
        .spacing(10.0),
    )
    .padding(k::pad(16.0, 18.0, 16.0, 18.0))
    .width(Length::Fill)
    .style(ui::boxed(glass_tint(&p, Pal::mix(p.panel2, p.accent, 0.06)), p.r(12.0), Some((Pal::mix(p.line, p.accent, 0.45), 1.0))))
    .into()
}

fn game_tag<'a>(p: &Pal, g: &look::Game) -> E<'a, Msg> {
    if g.fine && !g.fixed {
        return k::tag::<Msg>(p, "AS IS", Tag::Dk);
    }
    k::click(k::tag::<Msg>(p, if g.fixed { "FIXED" } else { "FIX" }, if g.fixed { Tag::Ok } else { Tag::Dk }), Some(Msg::Game(g.exe.clone(), !g.fixed)))
}

fn games_list(a: &App, l: &Look) -> E<'static, Msg> {
    let p = a.p;
    let mut c = Column::new().push(container(k::cap::<Msg>(&p, "Games are told the real amount")).padding(k::pad(4.0, 0.0, 6.0, 0.0)));
    for g in l.games.iter().take(12) {
        let (fa, fb) = match g.letters.chars().next().unwrap_or('A') {
            'A'..='H' => (k::rgb("#ffd36b"), k::rgb("#ff9a3c")),
            'I'..='P' => (k::rgb("#9be36b"), k::rgb("#4f9a3a")),
            _ => (k::rgb("#5ec8ff"), k::rgb("#2f7fd6")),
        };
        let what = if g.fine && !g.fixed { "already fine".to_string() } else { format!("{} · {}", g.before, g.now) };
        c = c.push(ring(a, &format!("game:{}", g.exe), line_row(&p, row![k::mark::<Msg>(&g.letters, fa, fb, 30.0), t(g.name.clone(), 13.5, p.text), k::fill(), t(what, 12.5, p.muted), game_tag(&p, g)].spacing(12.0).align_y(iced::Center))));
    }
    if l.games.is_empty() {
        c = c.push(k::mu::<Msg>(&p, "No Steam games found on this device yet.", 12.0));
    }
    c.into()
}

fn every_device(a: &App, l: &Look) -> Column<'static, Msg> {
    let p = a.p;
    let mut c = Column::new().spacing(2.0).push(k::h2::<Msg>(&p, "The same on every device"));
    // this device first, then the other shared-memory ones, then those with a card
    let mut order: Vec<&look::Device> = l.devices.iter().collect();
    order.sort_by_key(|d| (!d.this, d.own_card));
    for d in order {
        c = c.push(line_row(&p, row![tb(d.name.clone(), 13.0, p.text), k::fill(), t(d.every.clone(), 12.0, p.muted)].align_y(iced::Center)));
    }
    c = c.push(container(k::para(p.muted, "Hearth Memory works out what each device has: built-in AMD or Intel graphics, an Nvidia, AMD or Intel card, or both.", 12.0)).padding(k::pad(8.0, 0.0, 0.0, 0.0)));
    c = c.push(cap(&p, "In Game Mode"));
    c = c.push(k::para(p.muted, "Quick settings › Performance shows the same limit, and how much graphics is using right now.", 12.0));
    c = c.push(cap(&p, "Keeping it safe"));
    for s in ["The processor always keeps 4 GB, so the desktop never freezes", "The old start-up setting stays one boot-menu entry away", "Turning it off puts everything back after a restart"] {
        c = c.push(safe_line(&p, s));
    }
    c
}

fn shared_page<'a>(a: &'a App, l: &Look) -> E<'a, Msg> {
    let p = a.p;
    let head = row![k::h1::<Msg>(&p, format!("{}, shared by the processor and the graphics", gbw(l.ram.total))), on_tag(a)].spacing(14.0).align_y(iced::Center);
    let s = l.shared.clone().unwrap_or_default();
    let now = panel(
        &p,
        column![
            row![k::cap::<Msg>(&p, "Right now"), k::fill(), k::mu::<Msg>(&p, if l.running.is_empty() { "No game is running".to_string() } else { format!("{} is running", l.running) }, 12.0)].align_y(iced::Center),
            shared_bar(a, l, 40.0, false),
            row![key_dot(&p, SAND, "Set aside by the BIOS".into()), key_dot(&p, k::PINK, "Graphics".into()), key_dot(&p, k::GREEN, "Processor".into()), key_dot(&p, k::YELLOW, "File cache".into()), key_dot(&p, Pal::mix(p.bg, Color::BLACK, 0.25), format!("Free {}", g1(s.free)))].spacing(14.0),
        ]
        .spacing(12.0),
    );
    let (lo, hi) = (limit_lo(a), a.limit_max());
    // no built-in AMD graphics found (it reports its limit; others don't): nothing to set, said plainly
    let why = l.limit_why();
    let limit = if s.limit == 0 || !why.is_empty() {
        let why = if why.is_empty() { "This device's graphics don't say how much of the shared memory they may use, so there's nothing to set here.".to_string() } else { why };
        panel(&p, column![row![tb("Graphics may use up to", 16.0, p.text), k::fill(), tb(format!("{} GB now", a.limit_now()), 18.0, p.muted)].align_y(iced::Center), k::para(p.muted, format!("{why} Everything else on this page still works."), 12.5)].spacing(8.0))
    } else { panel(
        &p,
        column![
            row![tb("Graphics may use up to", 16.0, p.text), k::fill(), tb(format!("{} GB", a.limit_gb()), 26.0, p.accent)].align_y(iced::Center),
            limit_slider(a, lo, hi),
            ticks_row(&p, lo, hi, linux_gb(l), 11.0),
            k::para(p.muted, "Hearth always keeps at least 4 GB for the processor, and less is given to graphics on devices with 8 GB or less. When the game closes, graphics gives the memory back by itself.", 12.0),
        ]
        .spacing(10.0),
    ) };
    let restart: E<'static, Msg> = if a.restart_due() && !a.later { restart_card(a, l) } else { Space::new().height(Length::Fixed(0.0)).into() };
    hearth_ui::arrange::parts(
        &a.describe,
        &p,
        "shared",
        vec![
            ("devices", devices_side(a, l)),
            ("head", head.into()),
            ("setup", setup_card(a, l)),
            ("now", now),
            ("limit", ring(a, "limit", limit)),
            ("restart", restart),
            ("games", games_list(a, l)),
            ("right", container(scrollable(every_device(a, l))).padding(k::pad(18.0, 20.0, 16.0, 20.0)).width(Length::Fixed(380.0)).height(Length::Fill).into()),
            ("said", k::said(&p, &a.said)),
        ],
        |ps| {
            let mid = scrollable(column![ps.take("head"), ps.take("setup"), ps.take("now"), ps.take("limit"), ps.take("restart"), ps.take("games"), ps.take("said")].spacing(16.0).padding(k::pad(20.0, 26.0, 16.0, 26.0)));
            row![ps.take("devices"), container(mid).width(Length::Fill).height(Length::Fill), ui::vline(p.line), ps.take("right")].height(Length::Fill).into()
        },
        Msg::Describe,
    )
}

// ------------------------------------------------------------------ Your devices (board 03)

fn device_card(a: &App, d: &look::Device) -> E<'static, Msg> {
    let p = a.p;
    let sub = if d.this { format!("this device{}", if d.link.is_empty() { String::new() } else { format!(" · {}", d.link) }) } else { [d.link.clone(), d.role.clone()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ") };
    let tag: E<'static, Msg> = match d.doing.as_str() {
        "LENDING" => k::tag::<Msg>(&p, "LENDING", Tag::Ok),
        "BORROWING" => k::tag::<Msg>(&p, "BORROWING", Tag::Dk),
        _ => Space::new().into(),
    };
    let own = d.ram_used.saturating_sub(d.lent);
    let parts = if d.lent > 0 { vec![(format!("Its own {}", g1(own).trim_end_matches(".0")), own, k::GREEN), (format!("Lent {}", g1(d.lent).trim_end_matches(".0")), d.lent, ORANGE)] } else { vec![(format!("In use {} of {}", g1(d.ram_used), gbw(d.ram)), d.ram_used, k::GREEN)] };
    let lit = d.this;
    container(
        column![
            row![dev_mark(d, 38.0), column![tb(d.name.clone(), 13.5, p.text), t(if sub.is_empty() { d.sub.clone() } else { sub }, 11.5, p.muted).wrapping(Wrapping::None)].spacing(2.0), k::fill(), tag].spacing(12.0).align_y(iced::Center),
            stack_bar(&p, parts, d.ram, 30.0),
            k::mu::<Msg>(&p, if d.note.is_empty() { (if d.online || d.this { "" } else { "offline now · its last numbers" }).to_string() } else { d.note.clone() }, 12.0),
        ]
        .spacing(12.0),
    )
    .padding(k::pad(16.0, 16.0, 16.0, 16.0))
    .width(Length::FillPortion(1))
    .style(ui::boxed(glass_tint(&p, if lit { Pal::mix(p.panel2, p.accent, 0.05) } else { p.panel2 }), p.r(12.0), if lit { Some((Pal::mix(p.line, p.accent, 0.55), 1.0)) } else { rim(&p, Some((p.line, 1.0))) }))
    .into()
}

fn network_card(a: &App, l: &Look) -> E<'static, Msg> {
    let p = a.p;
    let mut left = Column::new().spacing(8.0);
    let items = if l.net.is_empty() {
        vec![
            look::NetItem { name: "Shader caches".into(), size: String::new(), ok: true },
            look::NetItem { name: "Texture and download caches".into(), size: String::new(), ok: true },
            look::NetItem { name: "AI model files (Ithil, Forge)".into(), size: String::new(), ok: true },
            look::NetItem { name: "Running programs' memory".into(), size: "never: Wi-Fi drops would freeze the device".into(), ok: false },
        ]
    } else {
        l.net.clone()
    };
    for n in items {
        left = left.push(
            container(row![k::dot::<Msg>(if n.ok { k::GREEN } else { k::RED }, 8.0), t(n.name, 13.0, p.text), k::fill(), t(n.size, 12.0, p.muted).wrapping(Wrapping::None)].spacing(12.0).align_y(iced::Center))
                .padding(k::pad(10.0, 14.0, 10.0, 14.0))
                .width(Length::Fill)
                .style(pane(p, Pal::mix(p.panel2, Color::BLACK, 0.12), p.r(8.0), Some((p.line, 1.0)))),
        );
    }
    let mut right = Column::new();
    match &l.link_now {
        Some(n) => {
            right = right.push(k::cap::<Msg>(&p, &format!("The link to {} now", n.to)));
            for (w, v) in [("Speed", &n.speed), ("Round trip", &n.rtt), ("Faster than", &n.faster), ("Slower than", &n.slower)] {
                right = right.push(line_row(&p, row![t(w, 13.0, p.text), k::fill(), tb(v.clone(), 13.0, p.text)].align_y(iced::Center)));
            }
            right = right.push(container(k::mu::<Msg>(&p, "If the link drops, those caches are made again from the device itself. Nothing waits for the network.", 12.0)).padding(k::pad(8.0, 0.0, 0.0, 0.0)));
        }
        None => {
            right = right.push(k::cap::<Msg>(&p, "The link now"));
            right = right.push(k::para(p.muted, "No other device of yours is keeping caches for this one yet. Turn on \"This device keeps caches on others\" and pick the strong PC. If the link drops, the caches are made again from the device itself; nothing waits for the network.", 12.0));
        }
    }
    panel(
        &p,
        column![
            row![k::h2::<Msg>(&p, "What goes over the network"), k::fill(), k::mu::<Msg>(&p, "only what can be lost and remade", 12.0)].align_y(iced::Center),
            row![container(left).width(Length::FillPortion(1)), container(right).width(Length::FillPortion(1))].spacing(22.0),
        ]
        .spacing(12.0),
    )
}

fn heavy_card(a: &App, l: &Look) -> E<'static, Msg> {
    let p = a.p;
    let mut c = Column::new().push(row![k::h2::<Msg>(&p, "Send the heavy work instead"), k::fill(), k::mu::<Msg>(&p, "usually faster than sending memory: the work goes to the strong PC, only the result comes back", 12.0)].align_y(iced::Center));
    let mut heavy = l.heavy.clone();
    let to = a.s("sendTo", "");
    if heavy.is_empty() && a.on() && !to.is_empty() {
        heavy.insert(0, look::Heavy { letters: "FO".into(), name: "Hearth Forge".into(), line: format!("its models are made on {to} whenever it answers; this device if not"), tag: "FIRST".into() });
    }
    // Ithil: her model work sent through Hearth Link (live from its memory.status), with Compare and Try again
    let mut ithil: Option<(String, String, bool)> = None;
    if a.on() && !to.is_empty() && a.b("ithilThere", false) && l.hl["ai"].is_object() {
        ithil = Some(crate::link::ithil_row(&l.hl["ai"], &to));
    }
    if heavy.is_empty() {
        let why = if !a.on() { "Hearth Memory is off." } else { "Nothing is sent yet." };
        c = c.push(container(k::para(p.muted, format!("{why} Pick a device in \"Send heavy work to\": Hearth Forge then makes its models there, and only the model comes back."), 12.0)).padding(k::pad(8.0, 0.0, 0.0, 0.0)));
    }
    for h in &heavy {
        let (fa, fb) = match h.letters.as_str() {
            "FO" => (k::rgb("#ffb36b"), k::rgb("#ff7a3c")),
            "IT" => (k::rgb("#ff9be3"), k::rgb("#c94aa8")),
            _ => (k::rgb("#bdb2a6"), k::rgb("#7d7268")),
        };
        let tag = if h.tag == "TONIGHT" { k::tag::<Msg>(&p, "TONIGHT", Tag::Dk) } else { k::tag::<Msg>(&p, &h.tag, Tag::Ok) };
        c = c.push(line_row(&p, row![k::mark::<Msg>(&h.letters, fa, fb, 30.0), t(h.name.clone(), 13.5, p.text), k::fill(), t(h.line.clone(), 12.5, p.muted), tag].spacing(12.0).align_y(iced::Center)));
    }
    if let Some((line, tg, down)) = ithil {
        let tag = match tg.as_str() { "SENT" => k::tag::<Msg>(&p, "SENT", Tag::Ok), "HERE" => k::tag::<Msg>(&p, "HERE", Tag::Warn), _ => k::tag::<Msg>(&p, &tg, Tag::Dk) };
        let act: E<'static, Msg> = if down { k::chip(&p, "Try again", Ch::Acc, Sz::Sm, Some(Msg::LinkCall("memory.ai.retry"))) } else { k::chip(&p, "Compare", Ch::Plain, Sz::Sm, Some(Msg::LinkCall("memory.ai.compare"))) };
        c = c.push(line_row(&p, row![k::mark::<Msg>("IT", k::rgb("#ff9be3"), k::rgb("#c94aa8"), 30.0), t("Ithil · answering you", 13.5, p.text), k::fill(), t(line, 12.5, p.muted), act, tag].spacing(12.0).align_y(iced::Center)));
    }
    panel(&p, c.spacing(6.0))
}

fn lending(a: &App, l: &Look) -> Column<'static, Msg> {
    let p = a.p;
    let send = a.s("sendTo", "");
    let send_name = l.devices.iter().find(|d| d.id == send || d.name == send).map(|d| d.name.clone()).unwrap_or_else(|| if send.is_empty() { "Nowhere".into() } else { send.clone() });
    let mut c = Column::new().spacing(4.0).push(k::h2::<Msg>(&p, "Lending and borrowing"));
    // Hearth Link carries them (its memlend.rs); without its answer they're greyed and say why (red flag 17)
    let link = l.hl.is_object() || crate::fixture();
    c = c.push(ring(a, "cachesOnOthers", k::kv(&p, "This device keeps caches on others", if link { sw(a, "cachesOnOthers", false) } else { sw_off(a) })));
    c = c.push(ring(a, "lend", k::kv(&p, "This device lends memory", if link { sw(a, "lend", false) } else { sw_off(a) })));
    if link {
        c = c.push(k::kv(&p, "Lend up to", gb_seg(a, "lendGb", 4, &[2, 4, 8])));
        let why = l.hl["lend"]["why"].as_str().unwrap_or("");
        c = c.push(k::para(p.muted, if why.is_empty() || why == "off" { "A device lends only while it's plugged in and not playing a game, and keeps what it lends in its RAM.".to_string() } else { format!("Not lending right now: {why}. A device lends only while it's plugged in and not playing a game.") }, 12.0));
    } else {
        c = c.push(k::para(p.muted, NET_LATER, 12.0));
    }
    c = c.push(k::gap(1.0, 6.0));
    c = c.push(ring(a, "sendTo", k::kv(&p, "Send heavy work to", k::field(&p, format!("{send_name} ▾"), 120.0, Some(Msg::Pick("sendTo"))))));
    c = c.push(ring(a, "ithilThere", k::kv(&p, "Ithil's model too", if link { sw(a, "ithilThere", false) } else { sw_off(a) })));
    c = c.push(k::para(p.muted, "Her model runs on that device over the Hearth network (it shares its AI: Settings › Hearth Link › Local AI); this device keeps the conversation, and answers itself when it can't be reached.", 12.0));
    if link {
        let mobile = a.s("mobile", "never");
        c = c.push(k::kv(&p, "Over mobile data or hotspot", k::seg(&p, vec![("Never".into(), mobile == "never", Msg::Set("mobile", json!("never"))), ("Ask".into(), mobile == "ask", Msg::Set("mobile", json!("ask")))])));
        if l.hl["keep"]["metered"] == true && a.b("cachesOnOthers", false) {
            c = c.push(if mobile == "ask" {
                k::kv(&p, "On mobile data now: caches wait", k::chip(&p, "Send now", Ch::Acc, Sz::Sm, Some(Msg::LinkCall("memory.send.now"))))
            } else {
                k::para(p.muted, "On mobile data now: caches wait until you're on Wi-Fi or wired (Never).", 12.0)
            });
        }
    } else {
        c = c.push(k::kv(&p, "Over mobile data or hotspot", k::mu::<Msg>(&p, "Never (nothing is carried without Hearth Link)", 12.0)));
    }
    c = c.push(cap(&p, "How fast each way is"));
    for s in &l.lan {
        c = c.push(line_row(&p, row![t(s.what.clone(), 13.0, p.text), k::fill(), tb(s.how.clone(), 13.0, p.text)].align_y(iced::Center)));
    }
    c = c.push(cap(&p, "Keeping it safe"));
    for s in ["Only your own devices, end to end encrypted (Hearth Link)", "A device that leaves takes nothing that can't be remade", "A game starting on the lender takes its memory back first"] {
        c = c.push(safe_line(&p, s));
    }
    c
}

/// Said where the network parts would be (red flag 17: greyed, with why).
pub const NET_LATER: &str = "Hearth Link isn't answering on this device (it isn't running, or it needs its update from the Hearth Store), so keeping caches on your other devices and lending memory to them are off. Sending the heavy work to Hearth Forge still works.";

fn devices_page<'a>(a: &'a App, l: &Look) -> E<'a, Msg> {
    let p = a.p;
    let head = row![k::h1::<Msg>(&p, format!("{}, with the help of your other devices", l.device)), k::fill(), k::mu::<Msg>(&p, "Only your own devices (Hearth Link, your Tailscale account)", 12.0)].spacing(12.0).align_y(iced::Center);
    let mut cards = Row::new().spacing(16.0);
    // this device first, then the ones lending or borrowing, then the rest
    let mut order: Vec<&look::Device> = l.devices.iter().collect();
    order.sort_by_key(|d| (!d.this, d.doing.is_empty(), !d.online));
    for d in order.into_iter().take(3) {
        cards = cards.push(device_card(a, d));
    }
    if l.devices.len() < 2 {
        cards = cards.push(container(panel(&p, k::para(p.muted, "Pair your other devices with Hearth Link (Settings › Hearth Link) and they show up here.", 12.5))).width(Length::FillPortion(2)));
    }
    hearth_ui::arrange::parts(
        &a.describe,
        &p,
        "devices",
        vec![
            ("head", head.into()),
            ("cards", cards.into()),
            ("network", network_card(a, l)),
            ("heavy", heavy_card(a, l)),
            ("right", container(scrollable(lending(a, l))).padding(k::pad(18.0, 20.0, 16.0, 20.0)).width(Length::Fixed(400.0)).height(Length::Fill).into()),
            ("said", k::said(&p, &a.said)),
        ],
        |ps| {
            let mid = scrollable(column![ps.take("head"), ps.take("cards"), ps.take("network"), ps.take("heavy"), ps.take("said")].spacing(18.0).padding(k::pad(20.0, 26.0, 16.0, 26.0)));
            row![container(mid).width(Length::Fill).height(Length::Fill), ui::vline(p.line), ps.take("right")].height(Length::Fill).into()
        },
        Msg::Describe,
    )
}

// ------------------------------------------------------------------ Settings

fn settings_page<'a>(a: &'a App, l: &Look) -> E<'a, Msg> {
    let p = a.p;
    let mut c = Column::new().spacing(4.0).push(setup_card(a, l)).push(k::h2::<Msg>(&p, "Hearth Memory")).push(ring(a, "on", k::kv(&p, "On", k::switch(&p, a.on(), Some(Msg::Set("on", json!(!a.on()))))))).push(k::para(p.muted, "Off until you turn it on. Off puts everything back (a new graphics limit after a restart).", 12.0));
    c = c.push(k::gap(1.0, 12.0));
    if l.kind == Kind::Card {
        c = c.push(borrowing(a));
    } else {
        c = c.push(k::h2::<Msg>(&p, "Graphics may use up to"));
        c = c.push(ring(a, "limit", row![limit_slider(a, limit_lo(a), a.limit_max()), tb(format!("{} GB", a.limit_gb()), 18.0, p.accent)].spacing(14.0).align_y(iced::Center).into()));
        c = c.push(ticks_row(&p, limit_lo(a), a.limit_max(), linux_gb(l), 11.0));
    }
    c = c.push(k::gap(1.0, 12.0));
    c = c.push(lending(a, l));
    hearth_ui::arrange::parts(&a.describe, &p, "settings", vec![("settings", container(c).max_width(640.0).into()), ("said", k::said(&p, &a.said))], |ps| scrollable(column![ps.take("settings"), ps.take("said")].spacing(12.0).padding(k::pad(20.0, 28.0, 20.0, 28.0))).height(Length::Fill).into(), Msg::Describe)
}

// ------------------------------------------------------------------ the controller view (board 04)

/// What the controller moves between: the limit (◀ ▶), each game, then the heavy-work switch; on a PC with a card,
/// the borrowing switches.
#[derive(Debug, Clone, PartialEq)]
enum Target {
    Limit,
    Game(String, bool),
    Set(&'static str, bool),
}

fn targets(a: &App) -> Vec<Target> {
    let Some(l) = &a.look else { return Vec::new() };
    match a.page {
        Page::This if l.kind == Kind::Shared => {
            let mut v = vec![Target::Limit];
            v.extend(l.games.iter().take(12).map(|g| Target::Game(g.exe.clone(), !g.fixed)));
            v
        }
        Page::This => vec![Target::Set("ramFromCard", !a.b("ramFromCard", false)), Target::Set("gamesBorrow", !a.b("gamesBorrow", false)), Target::Set("aiBoth", !a.b("aiBoth", true))],
        Page::Devices => vec![Target::Set("cachesOnOthers", !a.b("cachesOnOthers", false)), Target::Set("lend", !a.b("lend", false)), Target::Set("sendTo", false), Target::Set("ithilThere", !a.b("ithilThere", false))],
        Page::Settings => {
            let mut v = vec![Target::Set("on", !a.on())];
            if l.kind == Kind::Shared {
                v.push(Target::Limit);
            } else {
                v.extend([Target::Set("ramFromCard", !a.b("ramFromCard", false)), Target::Set("gamesBorrow", !a.b("gamesBorrow", false)), Target::Set("aiBoth", !a.b("aiBoth", true))]);
            }
            v.extend([Target::Set("cachesOnOthers", !a.b("cachesOnOthers", false)), Target::Set("lend", !a.b("lend", false)), Target::Set("sendTo", false)]);
            v
        }
    }
}

pub fn pad_press(a: &mut App, b: crate::pad::Button) -> Task<Msg> {
    use crate::pad::Button as P;
    crate::pad::ctrl_used();
    // The owner, Dec 5: no separate controller look; the controller works the normal look (red flag 21), its item ringed.
    let t = Task::none();
    a.ring = true;
    let tg = targets(a);
    let n = tg.len();
    let r = match b {
        P::Up => {
            a.focus = a.focus.saturating_sub(1);
            hearth_ui::follow::follow()
        }
        P::Down => {
            if n > 0 {
                a.focus = (a.focus + 1).min(n - 1);
            }
            hearth_ui::follow::follow()
        }
        P::Lb | P::Rb => {
            let i = PAGES.iter().position(|x| x.0 == a.page).unwrap_or(0) as i32 + if b == P::Rb { 1 } else { -1 };
            crate::update(a, Msg::Go(PAGES[i.rem_euclid(PAGES.len() as i32) as usize].0))
        }
        P::B if a.pick.is_some() => crate::update(a, Msg::Close),
        P::B => crate::update(a, Msg::Go(Page::This)),
        P::Left | P::Right if tg.get(a.focus) == Some(&Target::Limit) => {
            let v = (a.limit_gb() as i64 + if b == P::Right { 1 } else { -1 }).clamp(limit_lo(a) as i64, a.limit_max() as i64);
            a.later = false;
            a.limit_drag = Some(v as f32);
            crate::update(a, Msg::LimitDone)
        }
        // ◀ ▶ on a switch with sizes: its "Up to"
        P::Left | P::Right if matches!(tg.get(a.focus), Some(Target::Set("ramFromCard" | "gamesBorrow" | "lend", _))) => {
            let (key, opts, d): (&'static str, &[u64], u64) = match tg.get(a.focus) {
                Some(Target::Set("ramFromCard", _)) => ("ramFromCardGb", &[2, 4, 6, 8], 4),
                Some(Target::Set("gamesBorrow", _)) => ("gamesBorrowGb", &[4, 8, 12], 8),
                _ => ("lendGb", &[2, 4, 8], 4),
            };
            let i = opts.iter().position(|x| *x == a.n(key, d)).unwrap_or(0) as i64 + if b == P::Right { 1 } else { -1 };
            crate::update(a, Msg::Set(key, json!(opts[i.clamp(0, opts.len() as i64 - 1) as usize])))
        }
        P::Left | P::Right if matches!(tg.get(a.focus), Some(Target::Set("sendTo", _))) => crate::update(a, Msg::Pick("sendTo")),
        P::A => match tg.get(a.focus).cloned() {
            Some(Target::Game(exe, on)) => crate::update(a, Msg::Game(exe, on)),
            Some(Target::Set("sendTo", _)) => crate::update(a, Msg::Pick("sendTo")),
            // greyed without Hearth Link's answer: a press does nothing there either
            Some(Target::Set("cachesOnOthers" | "lend" | "ithilThere", _)) if !(a.look.as_ref().map(|l| l.hl.is_object()).unwrap_or(false) || crate::fixture()) => Task::none(),
            Some(Target::Set(k, v)) => crate::update(a, Msg::Set(k, json!(v))),
            _ => Task::none(),
        },
        // ⧉ closes the app from its controller view (the owner, Dec 1: "need a button that closes them")
        P::View => crate::update(a, Msg::WClose),
        P::Y => crate::update(a, Msg::Restart),
        P::X => crate::update(a, Msg::Set("on", json!(false))),
        _ => Task::none(),
    };
    Task::batch([t, r])
}

fn tile<'a>(p: &Pal, lit: bool, inner: impl Into<E<'a, Msg>>) -> E<'a, Msg> {
    let bg = if lit { Pal::mix(p.panel, p.accent, 0.14) } else { p.panel };
    let fill = if lit { glass_ink(p, bg) } else { glass_tint(p, bg) };
    container(inner).padding(22.0).width(Length::Fill).style(ui::boxed(fill, p.r(18.0), if lit { Some((p.accent, 2.0)) } else { rim(p, Some((p.line, 1.0))) })).into()
}

/// A tile the controller is on (the page scrolls to it).
fn tile_sel<'a>(p: &Pal, sel: bool, inner: impl Into<E<'a, Msg>>) -> E<'a, Msg> {
    let t = tile(p, sel, inner);
    if sel { hearth_ui::follow::focused(t) } else { t }
}

fn lbl<'a>(p: &Pal, s: &str) -> E<'a, Msg> {
    tb(s.to_uppercase(), 13.0, p.muted).into()
}

fn btn_hint<'a>(p: &Pal, b: &str, w: &str, acc: bool) -> E<'a, Msg> {
    let bg = if acc { p.accent } else { k::rgb("#f1e9e2") };
    let d = if b.chars().count() > 1 { container(tb(b.to_string(), 12.0, p.ink)).padding(k::pad(4.0, 8.0, 4.0, 8.0)).style(ui::boxed(glass_ink(p, bg), 7.0, None)) } else { container(tb(b.to_string(), 13.0, p.ink)).center_x(Length::Fixed(28.0)).center_y(Length::Fixed(28.0)).style(ui::boxed(glass_ink(p, bg), 14.0, None)) };
    row![d, t(w.to_string(), 15.0, p.text)].spacing(8.0).align_y(iced::Center).into()
}

fn big_row<'a>(p: &Pal, sel: bool, inner: impl Into<E<'a, Msg>>) -> E<'a, Msg> {
    let bg = if sel { Pal::mix(p.panel, p.accent, 0.16) } else { Pal::mix(p.panel, Color::BLACK, 0.12) };
    let fill = if sel { glass_ink(p, bg) } else { glass_tint(p, bg) };
    let r: E<'a, Msg> = container(inner).padding(k::pad(0.0, 20.0, 0.0, 20.0)).center_y(Length::Fixed(58.0)).width(Length::Fill).style(ui::boxed(fill, p.r(12.0), if sel { Some((p.accent, 2.5)) } else { None })).into();
    // the page scrolls to the item the controller is on (hearth_ui::follow)
    if sel { hearth_ui::follow::focused(r) } else { r }
}

/// The controller view's page, which scrolls with the controller.
pub const PAD_PAGE: &str = "memory-pad-page";

fn pad_view(a: &App) -> E<'static, Msg> {
    let p = a.p;
    let l = a.look.clone().unwrap_or_default();
    let shared = l.kind == Kind::Shared;
    let mut tabs = Row::new().spacing(4.0).align_y(iced::Center).push(btn_hint(&p, "LB", "", false));
    for (pg, name) in PAGES {
        let name = if pg == Page::This { "This device" } else { name };
        let on = pg == a.page;
        tabs = tabs.push(container(if on { tb(name, 17.0, p.ink) } else { t(name, 17.0, p.muted) }).padding(k::pad(9.0, 18.0, 9.0, 18.0)).style(ui::boxed(if on { glass_ink(&p, p.accent) } else { Color::TRANSPARENT }, p.r(12.0), None)));
    }
    tabs = tabs.push(btn_hint(&p, "RB", "", false));
    let what = if shared { format!("{} · {} shared by the processor and the graphics", l.device, gbw(l.ram.total)) } else { format!("{} · {} of RAM and {} on the card", l.device, gbw(l.ram.total), l.card.as_ref().map(|c| gbw(c.total)).unwrap_or_default()) };
    let head = row![k::mark::<Msg>("HM", k::rgb("#9b8cff"), k::rgb("#5b4bd6"), 44.0), column![tb("Hearth Memory", 30.0, p.text), t(what, 15.0, p.muted)].spacing(2.0), k::fill(), tabs].spacing(16.0).align_y(iced::Center);
    let toast: E<'static, Msg> = if a.toast {
        container(row![btn_hint(&p, "A", "", true), t("A controller was found: Hearth Memory switched to its controller view · the mouse or touch switches back", 15.0, p.text)].spacing(4.0).align_y(iced::Center)).padding(k::pad(12.0, 18.0, 12.0, 18.0)).style(ui::boxed(glass_tint(&p, Pal::mix(p.panel, p.accent, 0.12)), p.r(14.0), Some((Pal::mix(p.line, p.accent, 0.4), 1.0)))).into()
    } else {
        Space::new().height(Length::Fixed(1.0)).into()
    };
    let tg = targets(a);
    let sel = |x: &Target| tg.get(a.focus) == Some(x);
    let free = l.shared.as_ref().map(|s| s.free).unwrap_or(l.ram.free);
    let mut left = Column::new().spacing(18.0);
    let mut right = Column::new().spacing(18.0);
    let hints: Vec<(&str, &str, bool)>;
    match a.page {
        Page::This if shared => {
            left = left.push(tile(&p, false, column![row![lbl(&p, &if l.running.is_empty() { "Right now".to_string() } else { format!("Right now · {}", l.running) }), k::fill(), on_tag(a)].align_y(iced::Center), shared_bar(a, &l, 46.0, true), t(format!("{} GB free · the processor always keeps 4 GB", g1(free)), 15.0, p.muted)].spacing(12.0)));
            let (lo, hi) = (limit_lo(a), a.limit_max());
            left = left.push(tile_sel(&p, sel(&Target::Limit), column![row![lbl(&p, "Graphics may use up to"), k::fill(), tb(format!("{} GB", a.limit_gb()), 44.0, p.accent)].align_y(iced::Center), limit_slider(a, lo, hi), ticks_row(&p, lo, hi, linux_gb(&l), 15.0), t("◀ ▶ to change · used after a restart · the old setting stays in the boot menu", 15.0, p.muted)].spacing(12.0)));
            let mut games = Column::new().spacing(8.0).push(lbl(&p, "Games told the real amount"));
            for g in l.games.iter().take(6) {
                let target = Target::Game(g.exe.clone(), !g.fixed);
                let what = if g.fine && !g.fixed { "already fine".to_string() } else { format!("{} · {}", g.before, g.now) };
                games = games.push(big_row(&p, sel(&target), row![t(g.name.clone(), 19.0, p.text), k::fill(), t(what, 16.0, p.muted), game_tag(&p, g)].spacing(14.0).align_y(iced::Center)));
            }
            left = left.push(tile(&p, false, games));
            if a.restart_due() {
                right = right.push(tile(&p, true, column![lbl(&p, "Needs a restart"), tb(format!("{} GB is used after a restart", a.limit_gb()), 26.0, p.text), t("Hearth never restarts by itself. If it won't start, the next start goes back to the old setting.", 15.0, p.muted), big_button(&p, "Restart now")].spacing(10.0)));
            }
        }
        Page::This => {
            left = left.push(tile(&p, false, column![lbl(&p, "The PC's RAM"), stack_bar(&p, vec![(format!("Apps {}", g1(l.ram.apps)), l.ram.apps, k::GREEN), (String::new(), l.ram.cache, k::YELLOW), (String::new(), l.ram.lent, k::BLUE)], l.ram.total, 46.0), t(format!("{} GB free", g1(l.ram.free)), 15.0, p.muted)].spacing(12.0)));
            if let Some(c) = &l.card {
                left = left.push(tile(&p, false, column![lbl(&p, &format!("The {}'s memory", c.name)), stack_bar(&p, vec![(format!("Games {}", g1(c.games)), c.games, k::PINK), (String::new(), c.desktop, k::GREEN), (format!("RAM {}", g1(c.lent)), c.lent, ORANGE)], c.total, 46.0)].spacing(12.0)));
            }
            let mut sw_rows = Column::new().spacing(8.0).push(lbl(&p, "Borrowing"));
            for (k_, label, d) in [("ramFromCard", "RAM may borrow from the card", false), ("gamesBorrow", "Games may borrow RAM", true), ("aiBoth", "AI models may use both", true)] {
                let on = a.b(k_, d);
                sw_rows = sw_rows.push(big_row(&p, sel(&Target::Set(k_, !on)), row![t(label, 19.0, p.text), k::fill(), k::switch::<Msg>(&p, on, None)].align_y(iced::Center)));
            }
            left = left.push(tile(&p, false, sw_rows));
        }
        Page::Devices | Page::Settings => {
            let mut rows = Column::new().spacing(8.0).push(lbl(&p, if a.page == Page::Devices { "Lending and borrowing" } else { "Hearth Memory" }));
            let items: Vec<(&'static str, &str, bool)> = if a.page == Page::Devices { vec![("cachesOnOthers", "This device keeps caches on others", false), ("lend", "This device lends memory", false), ("heavySent", "Heavy work sent to the strong PC", true)] } else { vec![("on", "On", false)] };
            for (k_, label, d) in items {
                let on = a.b(k_, d);
                rows = rows.push(big_row(&p, sel(&Target::Set(k_, !on)), row![t(label, 19.0, p.text), k::fill(), k::switch::<Msg>(&p, on, None)].align_y(iced::Center)));
            }
            left = left.push(tile(&p, false, rows));
        }
    }
    let other = l.devices.iter().find(|d| !d.this).map(|d| d.name.clone()).unwrap_or_else(|| "another device".into());
    let mut yd = Column::new().spacing(10.0).push(lbl(&p, "Your devices"));
    let kept = l.devices.iter().find(|d| d.this).map(|d| d.note.clone()).unwrap_or_default();
    let kept_size = kept.rsplit(": ").next().unwrap_or("").to_string();
    yd = yd.push(container(row![t(format!("Caches kept on {other}"), 19.0, p.text), k::fill(), t(if kept_size.is_empty() { "none yet".into() } else { kept_size }, 16.0, p.muted)].align_y(iced::Center)).padding(k::pad(16.0, 20.0, 16.0, 20.0)).style(pane(p, Pal::mix(p.panel, Color::BLACK, 0.12), p.r(12.0), None)));
    let hs = a.b("heavySent", true);
    let heavy_sel = sel(&Target::Set("heavySent", !hs));
    let heavy_bg = if heavy_sel { Pal::mix(p.panel, p.accent, 0.16) } else { Pal::mix(p.panel, Color::BLACK, 0.12) };
    yd = yd.push(container(row![t(format!("Heavy work sent to {other}"), 19.0, p.text), k::fill(), k::switch::<Msg>(&p, hs, None)].align_y(iced::Center)).padding(k::pad(16.0, 20.0, 16.0, 20.0)).style(ui::boxed(if heavy_sel { glass_ink(&p, heavy_bg) } else { glass_tint(&p, heavy_bg) }, p.r(12.0), if heavy_sel { Some((p.accent, 2.5)) } else { None })));
    right = right.push(tile(&p, false, yd));
    let mut safe = Column::new().spacing(10.0).push(lbl(&p, "Keeping it safe"));
    for s in ["The desktop always keeps 4 GB", "Turns itself off if anything looks wrong", "Running programs never go over Wi-Fi"] {
        safe = safe.push(row![k::dot::<Msg>(k::GREEN, 10.0), t(s, 17.0, p.text)].spacing(10.0).align_y(iced::Center));
    }
    right = right.push(container(tile(&p, false, safe)).height(Length::Fill));
    hints = vec![("A", "Select", true), ("B", "Back", false), ("◀▶", "Change", false), ("Y", "Restart now", false), ("X", "Turn off", false), ("LB RB", "Pages", false), ("⧉", "Close", false)];
    let mut hint_row = Row::new().spacing(22.0).align_y(iced::Center);
    for (b, w, acc) in hints {
        hint_row = hint_row.push(btn_hint(&p, b, w, acc));
    }
    let foot = container(hint_row).padding(k::pad(0.0, 40.0, 0.0, 40.0)).center_y(Length::Fixed(64.0)).width(Length::Fill).style(pane(p, Pal::mix(p.bg, Color::BLACK, 0.5), 0.0, None));
    let credit = container(row![k::fill(), t("Hearth Memory · ", 10.0, p.muted), tb("the controller view, on a handheld or a TV: switches by itself when a controller is used", 10.0, p.muted), t(" · in Game Mode too", 10.0, p.muted)]).padding(k::pad(0.0, 24.0, 4.0, 24.0));
    let said: E<'static, Msg> = if a.said.is_empty() { Space::new().height(Length::Fixed(0.0)).into() } else { container(k::said(&p, &a.said)).padding(k::pad(0.0, 48.0, 8.0, 48.0)).into() };
    let body = column![
        container(head).padding(k::pad(30.0, 48.0, 0.0, 48.0)),
        container(row![k::fill(), toast]).padding(k::pad(12.0, 48.0, 0.0, 48.0)),
        row![container(scrollable(left).id(iced::widget::Id::new(PAD_PAGE))).width(Length::FillPortion(11)).height(Length::Fill), container(right).width(Length::FillPortion(7)).height(Length::Fill)].spacing(32.0).padding(k::pad(16.0, 48.0, 12.0, 48.0)).height(Length::Fill),
        said,
        credit,
        foot,
    ];
    container(body).width(Length::Fill).height(Length::Fill).style(ui::boxed(p.bg, 0.0, None)).into()
}

fn big_button<'a>(p: &Pal, label: &str) -> E<'a, Msg> {
    container(row![btn_hint(p, "Y", "", false), tb(label.to_string(), 18.0, p.ink)].spacing(4.0).align_y(iced::Center)).center_x(Length::Fill).center_y(Length::Fixed(54.0)).style(ui::boxed(glass_ink(p, p.accent), p.r(12.0), None)).into()
}

// ------------------------------------------------------------------ the window

fn pick_box(a: &App) -> Option<E<'static, Msg>> {
    let p = a.p;
    let l = a.look.as_ref()?;
    match a.pick? {
        "sendTo" => {
            let cur = a.s("sendTo", "");
            let mut opts: Vec<(String, bool, Msg)> = vec![("Nowhere (do it here)".into(), cur.is_empty(), Msg::Set("sendTo", json!("")))];
            // by its name: Hearth Forge finds it by name on the Hearth network
            opts.extend(l.devices.iter().filter(|d| !d.this).map(|d| (d.name.clone(), d.id == cur || d.name == cur, Msg::Set("sendTo", json!(d.name.clone())))));
            Some(k::chooser(&p, "Send heavy work to", opts, Msg::Close))
        }
        _ => None,
    }
}

pub fn view(a: &App) -> E<'_, Msg> {
    let p = a.p;
    studio_values(a);
    let Some(l) = a.look.clone() else {
        let bar = bar(a, "· Looking at this device's memory…".into());
        let body: E<'_, Msg> = container(k::mu::<Msg>(&p, "Looking…", 14.0)).center(Length::Fill).into();
        return k::window(&p, &a.describe, bar, body, ("Hearth Memory", "the RAM and the graphics memory, lending each other what they aren't using"), Msg::Resize, Msg::Describe);
    };
    if a.pad {
        let v = pad_view(a);
        return match pick_box(a) {
            Some(d) => ui::dialog(v, d, Some(Msg::Close)),
            None => v,
        };
    }
    let body = match a.page {
        Page::This if l.kind == Kind::Card => card_page(a, &l),
        Page::This => shared_page(a, &l),
        Page::Devices => devices_page(a, &l),
        Page::Settings => settings_page(a, &l),
    };
    let mut body = hearth_ui::arrange::parts(&a.describe, &p, "window", vec![("body", body)], |ps| ps.take("body"), Msg::Describe);
    if let Some(d) = pick_box(a) {
        body = ui::dialog(body, d, Some(Msg::Close));
    }
    let line = match (a.page, l.kind) {
        (Page::This, Kind::Card) => "· The RAM and the graphics card's memory, borrowing from each other".to_string(),
        (Page::This, Kind::Shared) => format!("· {}", l.device),
        (Page::Devices, _) => "· Your devices lending each other memory and work, through Hearth Link".to_string(),
        (Page::Settings, _) => format!("· {} · Settings", l.device),
    };
    let credit = match (a.page, l.kind) {
        (Page::This, Kind::Card) => ("Hearth Memory", "the RAM and the graphics card's memory as one pool, each lending the other"),
        (Page::This, Kind::Shared) => ("Hearth Memory", "handhelds and built-in graphics: the graphics may use far more of the shared memory, and games see it"),
        _ => ("Hearth Memory", "your devices keep caches on each other and send the heavy work to the strong PC · over Hearth Link, Wi-Fi or wired"),
    };
    k::window(&p, &a.describe, bar(a, line), body, credit, Msg::Resize, Msg::Describe)
}

fn bar(a: &App, line: String) -> k::Bar<'static, Msg> {
    let p = a.p;
    let tabs = k::seg(&p, PAGES.iter().map(|(pg, n)| (n.to_string(), *pg == a.page, Msg::Go(*pg))).collect());
    k::Bar {
        letters: "HM",
        from: k::rgb("#9b8cff"),
        to: k::rgb("#5b4bd6"),
        title: "Hearth Memory",
        line,
        middle: None,
        right: vec![tabs],
        msgs: TitleMsgs { drag: Msg::Drag, maximize: Msg::Max, minimize: Some(Msg::Min), close: Msg::WClose },
        open: Msg::Describe(hearth_ui::describe::DMsg::Open),
    }
}

// ------------------------------------------------------------------ made of blocks

use hearth_ui::blocks::{bl, bls, PageDef};
pub const BLOCKS: &[PageDef] = &[
    PageDef { id: "window", title: "Hearth Memory", blocks: &[bls("body", "The page", 0, 0, 12, 12)] },
    PageDef {
        id: "card",
        title: "This PC (a graphics card)",
        blocks: &[bl("devices", "Your devices, what this PC has, how fast", 0, 0, 3, 12), bl("head", "One pool", 3, 0, 6, 1), bl("pool", "The RAM, what moves, the card", 3, 1, 6, 3), bl("graph", "The last 10 minutes", 3, 4, 6, 4), bl("events", "What happened", 3, 8, 6, 2), bl("right", "Borrowing, keeping it safe", 9, 0, 3, 12), bl("said", "What happened just now", 3, 11, 6, 1), bl("setup", "Set up", 3, 1, 6, 1), bl("restart", "Restart", 3, 10, 6, 1)],
    },
    PageDef {
        id: "shared",
        title: "This device (shared memory)",
        blocks: &[bl("devices", "Your devices, what this device has", 0, 0, 3, 12), bl("head", "Shared memory", 3, 0, 6, 1), bl("now", "Right now", 3, 1, 6, 2), bl("limit", "Graphics may use up to", 3, 3, 6, 2), bl("restart", "Restart", 3, 5, 6, 2), bl("games", "Games told the real amount", 3, 7, 6, 4), bl("right", "Every device, Game Mode, keeping it safe", 9, 0, 3, 12), bl("said", "What happened just now", 3, 11, 6, 1), bl("setup", "Set up", 3, 1, 6, 1)],
    },
    PageDef { id: "devices", title: "Your devices", blocks: &[bl("head", "With the help of your devices", 0, 0, 8, 1), bl("cards", "Each device", 0, 1, 8, 3), bl("network", "What goes over the network", 0, 4, 8, 4), bl("heavy", "Send the heavy work instead", 0, 8, 8, 3), bl("right", "Lending and borrowing", 8, 0, 4, 12), bl("said", "What happened just now", 0, 11, 8, 1)] },
    PageDef { id: "settings", title: "Settings", blocks: &[bl("settings", "Settings", 0, 0, 12, 11), bl("said", "What happened just now", 0, 11, 12, 1)] },
];

use hearth_ui::studio::{tile as stile, Kit};
pub const KIT: Kit = Kit {
    name: "Hearth Memory",
    buttons: &[stile("this", "This PC", G::Grid), stile("devices", "Your devices", G::List), stile("settings", "Settings", G::Cog), stile("restart", "Restart now", G::Update)],
    panes: &[],
    info: &[stile("free", "Free memory", G::Pulse), stile("graphics", "Graphics may use", G::Pulse)],
    pane_page: "window",
    bars: &[],
    menus: &[],
};

pub fn block_action(id: &str) -> Option<Msg> {
    Some(match id {
        "this" => Msg::Go(Page::This),
        "devices" => Msg::Go(Page::Devices),
        "settings" => Msg::Go(Page::Settings),
        "restart" => Msg::Restart,
        _ => return None,
    })
}

fn studio_values(a: &App) {
    let free = a.look.as_ref().map(|l| gbw(l.ram.free)).unwrap_or_default();
    a.describe.values(vec![("free", free), ("graphics", format!("{} GB", a.limit_gb()))]);
}

#[test]
fn memory_card_stays_solid_when_glass_is_off() {
    let mut p = hearth_ui::theme::load();
    p.bg.a = 1.0;
    p.panel.a = 1.0;
    let style = pane(p, p.panel, 12.0, Some((p.line, 1.0)))(&iced::Theme::Dark);
    assert_eq!(style.background, Some(iced::Background::Color(p.panel)));
    assert_eq!(style.border.color, p.line);
    assert_eq!(style.border.width, 1.0);
}
