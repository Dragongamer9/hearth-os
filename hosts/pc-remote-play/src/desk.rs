//! The desktop and laptop pages (boards 1 to 6): the title bar, the sidebar (My PCs with its count, Games, Settings;
//! your Tailscale account, the PC and its state; "From the Hearth Store · open source (GPL-3.0), built on Moonlight's
//! streaming core"), each page, and the controller hints along the bottom.

use crate::look::*;
use crate::{App, Load, Msg, Page, Power, SEARCH_ID};
use iced::widget::{column, container, image, mouse_area, row, scrollable, stack, text_input, Column, Row, Space};
use iced::{Color, Length};
use prp::link::Device;
use prp::stream::What;
use serde_json::json;

pub fn power_color(p: Power) -> Color {
    match p {
        Power::On => OK,
        Power::Sleeping => SLEEP,
        Power::Off => OFF,
    }
}

pub fn power_chip<'a>(p: Power, size: f32) -> E<'a, Msg> {
    match p {
        Power::On => chip("On", Ch::Ok, Some(OK), size),
        Power::Sleeping => chip("Sleeping", Ch::Sleep, Some(SLEEP), size),
        Power::Off => chip("Offline", Ch::Plain, Some(OFF), size),
    }
}

/// "Nvidia PC · RTX 5070", "Laptop · Intel graphics", "Family device · he lets you play on it".
pub fn what_it_is(a: &App, d: &Device) -> String {
    let kind = match d.kind.as_str() {
        "laptop" => "Laptop",
        "handheld" => "Handheld",
        "server" => "Server",
        _ => "PC",
    };
    let gpu = a.remote.get(&d.id).map(|r| r.gpu.clone()).unwrap_or_default();
    let kind = if kind == "PC" { pc_kind(&gpu) } else { kind };
    let mut s = if d.relation == "family" { "Family device · they let you play on it".to_string() } else if gpu.is_empty() { kind.to_string() } else { format!("{kind} · {gpu}") };
    if !d.online && d.last_seen > 0 {
        s.push_str(&format!(" · last seen {}", prp::ago(d.last_seen, prp::now())));
    }
    s
}

// ------------------------------------------------------------------ Edit layout (Blocks)
use hearth_ui::blocks::{bl, PageDef};
use hearth_ui::studio::{tile as ktile, Kit};
pub const BLOCKS: &[PageDef] = &[PageDef { id: "window", title: "PC Remote Play", blocks: &[bl("side", "My PCs, Games, Settings", 0, 0, 3, 11), bl("page", "The page you're on", 3, 0, 9, 11), bl("hints", "Controller hints", 0, 11, 12, 1)] }];
pub const KIT: Kit = Kit {
    name: "Remote Play",
    buttons: &[ktile("play-last", "Play the last game", hearth_ui::ui::G::Pad), ktile("pcs", "My PCs", hearth_ui::ui::G::Display), ktile("games", "Games", hearth_ui::ui::G::Grid), ktile("settings", "Settings", hearth_ui::ui::G::Gear)],
    panes: &[],
    info: &[],
    pane_page: "window",
    bars: &[],
    menus: &[],
};
/// The editor's own colours: this app's (it has one look, the boards').
pub fn pal() -> hearth_ui::Pal {
    let mut p = hearth_ui::theme::load();
    (p.bg, p.text, p.muted, p.line, p.accent, p.panel, p.panel2) = (BG, TX, MUT, LINE, ACC, SIDE, CARD2);
    p
}

// ------------------------------------------------------------------ the frame
fn title_bar<'a>() -> E<'a, Msg> {
    let wb = |g: G, m: Msg| -> E<'a, Msg> { click(container(glyph(g, MUT, 14.0)).center_x(Length::Fixed(24.0)).center_y(Length::Fixed(52.0)), Some(m)) };
    let name = row![app_icon(28.0, 18.0, 8.0), gap(12.0, 1.0), one(t6("Hearth PC Remote Play", 17.0, TX)), gap(8.0, 1.0), one(t("· Hearth", 15.0, MUT))].align_y(iced::Center);
    let drag = mouse_area(container(row![name, fill()].align_y(iced::Center)).center_y(Length::Fixed(51.0)).width(Length::Fill)).on_press(Msg::Drag).on_double_click(Msg::Max);
    let edit = click(container(one(t("✎ Edit layout", 14.0, MUT))).center_y(Length::Fixed(52.0)), Some(Msg::Describe(hearth_ui::arrange::edit_layout())));
    let r = row![gap(20.0, 1.0), drag, edit, gap(28.0, 1.0), wb(G::Min, Msg::Min), gap(24.0, 1.0), wb(G::Max, Msg::Max), gap(24.0, 1.0), wb(G::X, Msg::Close), gap(20.0, 1.0)].align_y(iced::Center);
    column![container(r).height(Length::Fixed(51.0)).width(Length::Fill).style(bx(SIDE, 0.0, None)), hline(LINE)].into()
}

fn nav_item<'a>(g: G, label: &str, on: bool, right: E<'a, Msg>, m: Msg) -> E<'a, Msg> {
    let col = if on { Color::WHITE } else { Color::from_rgb8(0xd5, 0xd8, 0xde) };
    let bar: E<'a, Msg> = if on { container(Space::new()).width(Length::Fixed(3.0)).height(Length::Fixed(24.0)).style(bx(ACC, 2.0, None)).into() } else { gap(3.0, 24.0) };
    let r = row![bar, gap(11.0, 1.0), glyph(g, if on { ACC2 } else { MUT }, 20.0), gap(12.0, 1.0), one(t(label.to_string(), 16.0, col)), fill(), right, gap(14.0, 1.0)].align_y(iced::Center);
    click(container(r).height(Length::Fixed(44.0)).center_y(Length::Fixed(44.0)).width(Length::Fill).style(bx(if on { CARD2 } else { Color::TRANSPARENT }, 9.0, None)), Some(m))
}

fn sidebar<'a>(a: &'a App) -> E<'a, Msg> {
    let n = match &a.devices {
        Load::Ready(_) => a.pcs().len().to_string(),
        _ => String::new(),
    };
    let cur = match a.page {
        Page::Games => 1,
        Page::Settings => 2,
        _ => 0,
    };
    let items = column![
        nav_item(G::Pc, "My PCs", cur == 0, one(t(n, 13.0, OFF)).into(), Msg::Go(Page::Pcs)),
        nav_item(G::Pad, "Games", cur == 1, gap(1.0, 1.0), Msg::Go(Page::Games)),
        nav_item(G::Gear, "Settings", cur == 2, gap(1.0, 1.0), Msg::Go(Page::Settings)),
    ]
    .spacing(4.0);
    // What links your PCs here: Hearth Link (and Tailscale as well when it's on; it isn't needed).
    let acct = match (crate::link_on(a), a.ts.on) {
        (true, true) => format!("Hearth Link · Tailscale too ({})", if a.ts.account.is_empty() { "signed in" } else { &a.ts.account }),
        (true, false) => "Hearth Link is on".to_string(),
        (false, true) => "Hearth Link isn't running here · Tailscale is on".to_string(),
        (false, false) => "Hearth Link isn't running here".to_string(),
    };
    let mut foot = Column::new().spacing(6.0).push(one(t6(acct, 14.0, SOFT2)));
    if let Some(d) = a.picked() {
        let p = a.power(d);
        let w = match p { Power::On => "On", Power::Sleeping => "Sleeping", Power::Off => "Offline" };
        foot = foot.push(row![dotted(power_color(p), 9.0), gap(7.0, 1.0), one(t(format!("{} · {w}", d.name), 14.0, MUT))].align_y(iced::Center));
    }
    foot = foot.push(t("From the Hearth Store · open source (GPL-3.0), built on Moonlight's streaming core", 13.0, MUT).line_height(1.4));
    let col = column![items, vfill(), hline(LINE), container(foot).padding(pad(14.0, 8.0, 0.0, 8.0))];
    row![container(col).padding(pad(18.0, 14.0, 18.0, 14.0)).width(Length::Fixed(329.0)).height(Length::Fill).style(bx(SIDE, 0.0, None)), container(Space::new()).width(Length::Fixed(1.0)).height(Length::Fill).style(bx(LINE, 0.0, None))].into()
}

fn lbrb<'a>() -> E<'a, Msg> {
    hint(&["LB", "RB"], "PCs / Games / Settings", 16.0)
}

fn frame<'a>(a: &'a App, nav: bool, page: E<'a, Msg>, left: Vec<E<'a, Msg>>, right: Vec<E<'a, Msg>>) -> E<'a, Msg> {
    // The page comes up into place each time it opens (motion: 180 ms, OutCubic; at once with Reduce motion).
    let page = hearth_ui::motion::rise(page, a.motion.get("page", 1.0));
    // Edit layout works on the pages with the sidebar (while connecting or streaming there's nothing to arrange)
    let under: E<'a, Msg> = if nav {
        let items: Vec<(&'static str, E<'a, Msg>)> = vec![("side", sidebar(a)), ("page", page), ("hints", hints(left, right, 54.0, 28.0, 28.0, BG))];
        hearth_ui::arrange::parts(&a.describe, &pal(), "window", items, |ps| column![row![ps.take("side"), ps.take("page")].height(Length::Fill), ps.take("hints")].into(), Msg::Describe)
    } else {
        column![container(page).width(Length::Fill).height(Length::Fill), hints(left, right, 54.0, 28.0, 28.0, BG)].into()
    };
    let all: E<'a, Msg> = column![title_bar(), container(under).width(Length::Fill).height(Length::Fill)].into();
    let all = container(all).style(bx(BG, 0.0, None)).width(Length::Fill).height(Length::Fill);
    hearth_ui::ui::edges(all.into(), Msg::Resize)
}

fn h1<'a>(s: &str) -> E<'a, Msg> {
    one(t6(s.to_string(), 34.0, TX)).into()
}

fn sub<'a>(s: &str) -> E<'a, Msg> {
    container(t(s.to_string(), 15.5, MUT).line_height(1.45)).padding(pad(8.0, 0.0, 20.0, 0.0)).into()
}

fn note<'a>(a: &'a App) -> Option<E<'a, Msg>> {
    a.note.as_ref().map(|n| container(row![glyph(G::Data, WARN, 18.0), gap(10.0, 1.0), t(n.clone(), 14.5, Color::from_rgb8(0xff, 0xe0, 0x8a))].align_y(iced::Center)).padding(pad(10.0, 16.0, 10.0, 16.0)).style(bx(QUIET, 10.0, Some((Color::from_rgb8(0x7a, 0x66, 0x33), 1.0)))).into())
}

/// The PC's picture (a screen and a tower, never a real product).
pub fn pc_box<'a>(size: f32) -> E<'a, Msg> {
    container(glyph(G::Pc, SOFT, size * 0.42)).center_x(Length::Fixed(size)).center_y(Length::Fixed(size)).style(bx(CARD2, 16.0, Some((LINE, 1.0)))).into()
}

/// "Nvidia PC", "AMD PC", "PC" from the card's name.
pub fn pc_kind(gpu: &str) -> &'static str {
    let g = gpu.to_ascii_lowercase();
    if g.contains("rtx") || g.contains("gtx") || g.contains("geforce") { "Nvidia PC" } else if g.contains("radeon") || g.contains("rx ") { "AMD PC" } else { "PC" }
}

fn page_pad<'a>(inner: impl Into<E<'a, Msg>>) -> E<'a, Msg> {
    scrollable(container(inner).padding(pad(30.0, 40.0, 30.0, 40.0)).width(Length::Fill)).height(Length::Fill).into()
}

/// A game's art: Steam's picture when there is one, else a tile drawn from its name (never a made-up logo).
pub fn art<'a>(a: &'a App, g: &prp::link::PcGame, w: f32, h: f32, r: f32) -> E<'a, Msg> {
    if let Some(hd) = g.steam_app().and_then(|s| a.art.get(s)) {
        return container(image(hd.clone()).width(Length::Fixed(w)).height(Length::Fixed(h)).content_fit(iced::ContentFit::Cover)).clip(true).style(bx(Color::BLACK, r, None)).into();
    }
    let hue = g.title.bytes().fold(0u32, |x, b| x.wrapping_mul(31).wrapping_add(b as u32)) % 6;
    let (c1, c2) = [((0x2b, 0x1a, 0x3a), (0xd9, 0x78, 0x4a)), ((0x3a, 0x12, 0x12), (0xff, 0x9a, 0x52)), ((0x0d, 0x2a, 0x3a), (0x4f, 0xc0, 0xc8)), ((0x1a, 0x2a, 0x14), (0x9a, 0xd0, 0x6a)), ((0x22, 0x1d, 0x33), (0x9a, 0x8a, 0xff)), ((0x30, 0x24, 0x10), (0xf2, 0xc1, 0x4e))][hue as usize];
    let col = |c: (u8, u8, u8)| Color::from_rgb8(c.0, c.1, c.2);
    let initial: String = g.title.chars().filter(|c| c.is_alphanumeric()).take(1).collect();
    container(one(t7(initial, h * 0.38, Color { a: 0.85, ..col(c2) }))).center_x(Length::Fixed(w)).center_y(Length::Fixed(h)).style(grad(135.0, col(c1), col(c2), r)).into()
}

// ------------------------------------------------------------------ the pages
pub fn view(a: &App) -> E<'_, Msg> {
    match a.page {
        Page::Pcs => pcs(a),
        Page::Games => games(a),
        Page::Connecting => connecting(a),
        Page::Stream => stream_view(a),
        Page::Settings => settings(a),
        Page::Trouble => trouble(a),
    }
}

fn pcs(a: &App) -> E<'_, Msg> {
    let away = a.picked().map(|d| !d.lan).unwrap_or(true);
    let head = row![h1("My PCs"), fill(), chip(&format!("Hearth Link {} · {}", if crate::link_on(a) { "on" } else { "off" }, if away { "away from home" } else { "at home" }), if crate::link_on(a) { Ch::Ok } else { Ch::Warn }, Some(if crate::link_on(a) { OK } else { WARN }), 14.0)].align_y(iced::Center);
    let mut col = Column::new().push(head).push(sub("Your Hearth PCs, linked by Hearth Link. No PIN, no Tailscale, no router settings: the same at home or away."));
    if let Some(n) = note(a) {
        col = col.push(n).push(gap(1.0, 16.0));
    }
    match &a.devices {
        Load::Loading | Load::Idle => return frame(a, true, page_pad(col.push(t("Looking for your PCs…", 16.0, MUT))), vec![], vec![lbrb()]),
        Load::Failed(e) => return frame(a, true, page_pad(col.push(t(e.clone(), 16.0, WARN))), vec![], vec![lbrb()]),
        _ => {}
    }
    let Some(d) = a.picked() else {
        return frame(a, true, page_pad(col.push(t("None of your PCs is paired with this device yet. Pair one in Settings › Your devices, then turn on Settings › Remote play › Use this PC from anywhere on it.", 16.0, MUT))), vec![], vec![lbrb()]);
    };
    let p = a.power(d);
    let r = a.remote.get(&d.id);
    let n_games = a.games_of(&d.id).map(|g| g.len());
    let home = a.want(false, false);
    let mut chips = Row::new().spacing(8.0).align_y(iced::Center).push(power_chip(p, 13.5));
    if p == Power::On {
        let path = if d.lan { "Home network" } else if r.map(|r| r.relay).unwrap_or(false) { "Relay" } else { "Direct" };
        let ms = match a.rtt.get(&d.id) { Some(ms) => format!("{path} · {ms} ms"), None => path.to_string() };
        chips = chips.push(chip(&ms, Ch::Plain, None, 13.5));
        chips = chips.push(chip(&format!("{} {} Hz{}", prp::plan::size_words(home.width, home.height), home.fps, if home.hdr { " · HDR" } else { "" }), Ch::On, None, 13.5));
        if let Some(n) = n_games {
            chips = chips.push(container(one(t(format!("{n} games"), 14.0, MUT))).padding(pad(4.0, 4.0, 4.0, 4.0)));
        }
    }
    let f = |i: usize| a.ring && a.focus == i;
    let lit = |i: usize| a.ring && a.focus == i && a.focus > 0;
    let buttons = row![
        btn("Play", Some(G::Play), B::Primary, true, 17.0, false, Some(Msg::PlayLast)),
        btn("Desktop", Some(G::Desktop), B::Normal, true, 17.0, lit(1), Some(Msg::Play(What::Desktop, false))),
        btn("Steam Big Picture", Some(G::Pad), B::Normal, true, 17.0, lit(2), Some(Msg::Play(What::BigPicture, false))),
    ]
    .spacing(12.0)
    .align_y(iced::Center);
    let last: E<'_, Msg> = match a.last_played() {
        Some(g) => rich1(&format!("Last played: **{}**, {} · Play picks up where you left off.", g.title, prp::ago(g.last_played, prp::now())), 14.5, MUT, SOFT),
        None => t("Play opens the desktop; pick a game in Games.", 14.5, MUT).into(),
    };
    let mut card_col = Column::new().spacing(10.0).push(one(t7(d.name.clone(), 28.0, TX))).push(t(what_it_is(a, d), 15.0, MUT)).push(chips).push(gap(1.0, 6.0));
    if p == Power::On {
        card_col = card_col.push(buttons).push(last);
    } else if p == Power::Sleeping {
        card_col = card_col.push(btn("Wake", Some(G::Power), B::Primary, true, 17.0, f(0), Some(Msg::Wake(d.id.clone()))));
    }
    if r.map(|r| !r.on).unwrap_or(false) {
        card_col = card_col.push(t(format!("Turn on Settings › Remote play › Let my devices play on this PC on {} first.", d.name), 14.5, WARN));
    }
    let card = ring0(a.ring && a.focus == 0, 16.0, CARD, container(row![pc_box(150.0), gap(28.0, 1.0), card_col.width(Length::Fill)].align_y(iced::Center)).padding(26.0).width(Length::Fill)).width(Length::Fill);
    // Your other PCs, and this device.
    let mut others = Column::new().spacing(8.0);
    if !a.me.is_empty() {
        others = others.push(srow(Some(ri(G::Pc, 40.0)), &a.me, Some(t(format!("{} · this device", if a.ally { "Handheld" } else { "Laptop" }), 14.0, MUT).into()), Some(chip("You're on it", Ch::Plain, None, 13.0)), 16.0, CARD, pad(12.0, 18.0, 12.0, 18.0), false));
    }
    for (i, o) in a.pcs().iter().enumerate().filter(|(_, o)| o.id != d.id) {
        let op = a.power(o);
        let end: E<'_, Msg> = match op {
            Power::Sleeping => row![power_chip(op, 13.0), gap(10.0, 1.0), btn("Wake", Some(G::Power), B::Normal, false, 14.0, false, Some(Msg::Wake(o.id.clone())))].align_y(iced::Center).into(),
            Power::Off => power_chip(op, 13.0),
            Power::On => power_chip(op, 13.0),
        };
        let line = if op == Power::Off { "Off at the wall, or not on the internet".to_string() } else { what_it_is(a, o) };
        others = others.push(click(srow(Some(ri(G::Pc, 40.0)), &o.name, Some(t(line, 14.0, MUT).into()), Some(end), 16.0, CARD, pad(12.0, 18.0, 12.0, 18.0), f(3 + i.saturating_sub(1))), Some(Msg::Pick(o.id.clone()))));
    }
    // Right now.
    let w = a.want(away, false);
    let net = if a.net.name.is_empty() { a.net.kind.clone() } else { a.net.name.clone() };
    let rn = |g: G, title: String, line: E<'static, Msg>| -> E<'static, Msg> {
        container(row![container(glyph(g, SOFT, 20.0)).center_x(Length::Fixed(40.0)), column![t(title, 17.0, TX), line].spacing(3.0)].spacing(14.0).align_y(iced::Center)).padding(pad(14.0, 18.0, 14.0, 18.0)).width(Length::Fill).style(bx(CARD2, 12.0, None)).into()
    };
    let speed = a.lines.get(&a.net.name).map(|m| format!(" · about **{m} Mbps** down from the PC")).unwrap_or_default();
    let where_line = if net.is_empty() { "Not on a network".to_string() } else { format!("{net}{}{speed}", if a.net.metered { " · a metered connection" } else { "" }) };
    let right_now = container(column![
        one(t6("Right now", 21.0, TX)),
        t("Picked by itself for this connection: change it in Settings.", 14.5, MUT),
        gap(1.0, 10.0),
        rn(G::Wifi, (if away { "Away from home" } else { "At home" }).to_string(), rich1(&where_line, 14.0, MUT, SOFT)),
        rn(G::Stats, format!("{} · {} fps · up to {} Mbps", prp::plan::size_words(w.width, w.height), w.fps, w.kbps / 1000), rich1(&format!("At home it would be **{} {} · {} Mbps{}**", prp::plan::size_words(home.width, home.height), home.fps, home.kbps / 1000, if home.hdr { " · HDR" } else { "" }), 14.0, MUT, SOFT)),
        rn(G::Lock, "Only your own devices".to_string(), t("Encrypted end to end; nothing is open to the internet", 14.0, MUT).into()),
    ]
    .spacing(8.0))
    .padding(24.0)
    .width(Length::Fixed(560.0))
    .style(bx(CARD, 16.0, None));
    let mut left = column![card, sec("Your other PCs", 22.0), others].width(Length::Fill);
    if let Some(tv) = tv_section(a, 14.0) {
        let kinds: Vec<&str> = a.tvs().iter().map(|d| d.kind.as_str()).collect();
        left = left.push(sec(crate::screens_title(&kinds), 22.0)).push(tv);
    }
    let body = row![left, gap(26.0, 1.0), right_now];
    col = col.push(body);
    frame(a, true, page_pad(col), vec![hint(&["A"], "Play", 16.0), hint(&["X"], "Desktop", 16.0), hint(&["Y"], "Games", 16.0), hint(&["☰"], "Settings", 16.0)], vec![lbrb()])
}

/// "Your TV" on My PCs (docs/HEARTH-STREAM.md, "Playing on the TV"): each of your Hearth TVs and Hearth Truck, with a button to play
/// the picked PC on it and one for this device. A TV that's off says how to bring it in (no button that can't work).
/// `size` is the buttons' text size (the Game Mode pages use bigger).
pub fn tv_section<'a>(a: &'a App, size: f32) -> Option<E<'a, Msg>> {
    let tvs = a.tvs();
    if tvs.is_empty() {
        return None;
    }
    let plays = a.tv_plays();
    let base = a.tv_focus_base();
    let mut col = Column::new().spacing(8.0);
    for tv in tvs {
        let truck = tv.kind == "truck";
        let (line, end): (String, E<'a, Msg>) = if tv.online {
            let mut r = Row::new().spacing(10.0).align_y(iced::Center);
            let mine: Vec<(usize, &crate::TvPlay)> = plays.iter().enumerate().filter(|(_, p)| p.tv == tv.id).collect();
            for (j, p) in &mine {
                let label = if p.pc == a.me_id { "Play this PC".to_string() } else { format!("Play {}", p.pc_name) };
                r = r.push(btn(&label, Some(G::Play), B::Normal, false, size, a.ring && a.focus == base + j, Some(Msg::ToTv((*p).clone()))));
            }
            let line = if mine.is_empty() {
                "Pick one of your PCs that's on, or turn on Settings › This PC › Let my devices play on this PC".to_string()
            } else if truck {
                "Hearth Truck · plays your PCs with Hearth Stream (touch or a controller)".to_string()
            } else {
                "Hearth TV · plays your PCs with Hearth Stream (the remote or a controller)".to_string()
            };
            (line, r.into())
        } else if truck {
            ("Start the truck (or wake its screen) and open Hearth Truck to play your PCs on it".to_string(), power_chip(Power::Off, 13.0))
        } else {
            ("Turn the TV on and open Hearth TV to play your PCs on it".to_string(), power_chip(Power::Off, 13.0))
        };
        let icon = if truck { G::Truck } else { G::Desktop };
        col = col.push(srow(Some(ri(icon, 40.0)), &tv.name, Some(t(line, 14.0, MUT).into()), Some(end), 16.0, CARD, pad(12.0, 18.0, 12.0, 18.0), false));
    }
    Some(col.into())
}

/// A game's tile: its art on top, its name and store under it, on a card (rung when picked).
pub fn tile<'a>(a: &'a App, g: &prp::link::PcGame, w: f32, art_h: f32, on: bool, line: String) -> E<'a, Msg> {
    let body = column![
        art(a, g, w, art_h, 0.0),
        container(column![one(t6(g.title.clone(), 16.0, TX)), one(t(line, 13.5, MUT))].spacing(3.0)).padding(pad(12.0, 14.0, 14.0, 14.0)),
    ];
    ring0(on, 12.0, CARD, container(body).clip(true).style(bx(CARD, 12.0, None))).width(Length::Fixed(w)).into()
}

fn games(a: &App) -> E<'_, Msg> {
    let Some(d) = a.picked() else { return pcs(a) };
    let all = a.games_of(&d.id);
    let count = |s: &str| -> usize {
        let week = prp::now().saturating_sub(7 * 86_400);
        all.map(|l| l.iter().filter(|g| match s { "all" => true, "week" => g.last_played >= week, "retro" => g.store == "retro" || g.store == "beacon", x => g.store == x }).count()).unwrap_or(0)
    };
    let search: E<'_, Msg> = if a.searching || !a.search.is_empty() {
        text_input("Search", &a.search).id(SEARCH_ID).on_input(Msg::Search).width(Length::Fixed(240.0)).padding(9.0).size(15.0).into()
    } else {
        btn("Search", Some(G::Search), B::Normal, false, 15.0, false, Some(Msg::SearchToggle))
    };
    let head = row![h1(&format!("{}'s games", d.name)), fill(), dd(&format!("Sort: {}", if a.sort == "last" { "Last played" } else { "Name" }), 280.0, false, Msg::Sort), gap(12.0, 1.0), search].align_y(iced::Center);
    let mut chips = Row::new().spacing(8.0);
    for (k, l) in [("all", "All"), ("steam", "Steam"), ("epic", "Epic"), ("gog", "GOG"), ("retro", "Retro"), ("week", "Played this week")] {
        let n = count(k);
        if k != "all" && k != "week" && n == 0 {
            continue;
        }
        chips = chips.push(click(chip(&format!("{l} · {n}"), if a.chip == k { Ch::On } else { Ch::Plain }, None, 14.0), Some(Msg::Chip(k.to_string()))));
    }
    let list = a.shown_games();
    let mut grid = Column::new().spacing(16.0);
    let mut r = Row::new().spacing(16.0);
    for (i, g) in list.iter().enumerate() {
        let line = format!("{} · {}", g.store_name(), if g.last_played > 0 { format!("played {}", prp::ago(g.last_played, prp::now())) } else { "new".into() });
        r = r.push(click(tile(a, g, 234.0, 190.0, a.ring && a.focus == i, line), Some(Msg::Focus(i))));
        if (i + 1) % 4 == 0 {
            grid = grid.push(r);
            r = Row::new().spacing(16.0);
        }
    }
    grid = grid.push(r);
    let left: E<'_, Msg> = match a.games.get(&d.id) {
        Some(Load::Loading) | None => t("Asking the PC for its games…", 16.0, MUT).into(),
        Some(Load::Failed(e)) => t(e.clone(), 16.0, WARN).into(),
        _ if list.is_empty() => t("No games here.", 16.0, MUT).into(),
        _ => scrollable(grid).height(Length::Fill).into(),
    };
    let main = container(column![head, gap(1.0, 8.0), chips, gap(1.0, 18.0), left]).padding(pad(30.0, 44.0, 20.0, 44.0)).width(Length::Fill).height(Length::Fill);
    // The panel for the picked game, the whole height on the right.
    let panel: E<'_, Msg> = match list.get(a.focus.min(list.len().saturating_sub(1))) {
        Some(g) => {
            let w = a.want(!d.lan, false);
            let hours = if g.minutes >= 60 { format!("{} h played", g.minutes / 60) } else if g.minutes > 0 { format!("{} min played", g.minutes) } else { "not played yet".into() };
            let dark = a.remote.get(&d.id).map(|r| r.screen_off).unwrap_or(false);
            let row_ = |gl: G, title: String, line: &str| -> E<'_, Msg> { srow(Some(container(glyph(gl, SOFT, 20.0)).center_x(Length::Fixed(40.0)).into()), &title, Some(t(line.to_string(), 14.0, MUT).into()), None, 17.0, CARD, pad(14.0, 18.0, 14.0, 18.0), false) };
            column![
                art(a, g, 520.0, 260.0, 0.0),
                container(column![
                    one(t7(g.title.clone(), 28.0, TX)),
                    t(format!("{} · {hours}{}", g.store_name(), if g.last_played > 0 { format!(" · last played {}", prp::ago(g.last_played, prp::now())) } else { String::new() }), 15.0, MUT),
                    sec("How it plays from here", 14.0),
                    row_(G::Stats, format!("{} · {} fps", prp::plan::size_words(w.width, w.height), w.fps), if d.lan { "Picked for your connection at home" } else { "Picked for your connection away from home" }),
                    row_(G::Pad, "Your controller, as on the PC".into(), "Rumble and motion go both ways"),
                    row_(G::Moon, if dark { "The TV stays dark".into() } else { "The PC's screen stays on".into() }, if dark { "The PC's screen turns off while you play" } else { "Turn on Turn its screen off while I play in Settings on that PC" }),
                    gap(1.0, 6.0),
                    row![btn("Play", Some(G::Play), B::Primary, true, 17.0, false, Some(Msg::Play(What::Game(g.id.clone()), false))), btn("Play at full quality", None, B::Normal, true, 17.0, false, Some(Msg::Play(What::Game(g.id.clone()), true)))].spacing(12.0),
                ]
                .spacing(10.0))
                .padding(pad(20.0, 26.0, 20.0, 26.0)),
            ]
            .width(Length::Fixed(520.0))
            .into()
        }
        None => gap(520.0, 1.0),
    };
    let side = row![container(Space::new()).width(Length::Fixed(1.0)).height(Length::Fill).style(bx(LINE, 0.0, None)), container(panel).height(Length::Fill).style(bx(SIDE, 0.0, None))];
    frame(a, true, row![main, side].height(Length::Fill).into(), vec![hint(&["A"], "Play", 16.0), hint(&["X"], "Full quality", 16.0), hint(&["Y"], "Search", 16.0), hint(&["B"], "Back", 16.0)], vec![lbrb()])
}

/// One step of boards 3 and 6, on its own card: done (a green tick), going (a ring), needs you (!, a yellow edge),
/// or waiting (its number); what's on its right (a button) and under it (progress).
fn step<'a>(n: u8, state: u8, title: String, line: String, end: Option<E<'a, Msg>>, under: Option<E<'a, Msg>>) -> E<'a, Msg> {
    let dim = |c: Color| Color { a: 0.16, ..c };
    let mark: E<'a, Msg> = match state {
        0 => container(glyph(G::Check, OK, 16.0)).center_x(Length::Fixed(38.0)).center_y(Length::Fixed(38.0)).style(bx(dim(OK), 19.0, None)).into(),
        1 => container(Space::new()).width(Length::Fixed(38.0)).height(Length::Fixed(38.0)).style(bx(Color::TRANSPARENT, 19.0, Some((ACC, 3.0)))).into(),
        3 => container(one(t7("!", 17.0, WARN))).center_x(Length::Fixed(38.0)).center_y(Length::Fixed(38.0)).style(bx(dim(WARN), 19.0, None)).into(),
        _ => container(one(t7(n.to_string(), 15.0, MUT))).center_x(Length::Fixed(38.0)).center_y(Length::Fixed(38.0)).style(bx(Color::TRANSPARENT, 19.0, Some((EDGE, 2.0)))).into(),
    };
    let mut c = Column::new().spacing(3.0).push(t(title, 18.0, if state == 2 { MUT } else { TX })).push(t(line, 14.5, MUT));
    if let Some(e) = under {
        c = c.push(gap(1.0, 8.0)).push(e);
    }
    let mut r = Row::new().spacing(18.0).align_y(iced::Center).push(mark).push(c.width(Length::Fill));
    if let Some(e) = end {
        r = r.push(e);
    }
    let line_col = if state == 3 { Some((Color::from_rgb8(0x8a, 0x70, 0x2a), 1.5)) } else { None };
    container(r).padding(pad(18.0, 22.0, 18.0, 22.0)).width(Length::Fill).style(bx(CARD, 12.0, line_col)).into()
}

fn progress<'a>(p: u8) -> E<'a, Msg> {
    let k = (p.min(100) as f32 / 100.0).max(0.02);
    row![
        container(Space::new()).width(Length::FillPortion((k * 1000.0) as u16)).height(Length::Fixed(8.0)).style(bx(ACC, 4.0, None)),
        container(Space::new()).width(Length::FillPortion(((1.0 - k) * 1000.0).max(1.0) as u16)).height(Length::Fixed(8.0)).style(bx(LINE, 4.0, None)),
    ]
    .width(Length::Fill)
    .into()
}

/// A page's heading with the PC's picture beside it (boards 3 and 6).
fn heading<'a>(title: String, line: String) -> E<'a, Msg> {
    row![pc_box(110.0), gap(24.0, 1.0), column![one(t7(title, 34.0, TX)), t(line, 16.0, MUT)].spacing(4.0)].align_y(iced::Center).into()
}

fn connecting(a: &App) -> E<'_, Msg> {
    let Some(c) = &a.conn else { return pcs(a) };
    // How it really goes (asked now, never assumed): Hearth Link's own connection, or straight to the PC's address.
    let path = match (prp::stream::tunneled(), c.lan) {
        (true, true) => "At home · through Hearth Link",
        (true, false) => "Away from home · through Hearth Link, no Tailscale needed",
        (false, true) => "At home · on your home network, straight to the PC",
        (false, false) => "Away from home · over Tailscale, straight to the PC",
    };
    let found_line = match c.found {
        Some((lan, ms)) => if lan { format!("On your home network, {ms} ms") } else { format!("Direct connection, {ms} ms (not through a relay)") },
        None if c.waking => "Waking it first (about 15 seconds)".into(),
        None => "Looking for it".into(),
    };
    let starting = if c.picture.is_some() { 0 } else if c.paired.is_some() { 1 } else { 2 };
    let pic = c.picture.map(|(w, h, f, codec)| format!("{} · {f} fps · {codec}", prp::plan::size_words(w, h))).unwrap_or_else(|| {
        a.ask.as_ref().map(|k| format!("{} · {} fps · {}", prp::plan::size_words(k.want.width, k.want.height), k.want.fps, k.want.codecs.first().map(|c| c.to_uppercase()).unwrap_or_default())).unwrap_or_default()
    });
    let pic = pic.replace("HEVC", "HEVC").replace("H264", "H.264");
    let col = column![
        heading(format!("Starting {} on {}", c.game, c.pc), path.to_string()),
        gap(1.0, 28.0),
        step(1, if c.found.is_some() { 0 } else { 1 }, format!("{} {}", if c.found.is_some() { "Found" } else { "Finding" }, c.pc), found_line, None, None),
        match &c.pin {
            // Hearth Link couldn't hand the PIN over (a PC it isn't paired with yet): type it there, once.
            Some(pin) => step(2, 1, format!("Type {pin} on {}", c.pc), format!("On {}: Settings › Remote play › Type Moonlight's PIN. Once, then never again", c.pc), None, None),
            None => step(2, if c.paired.is_some() { 0 } else if c.found.is_some() { 1 } else { 2 }, "Your own device: no PIN".into(), "Hearth Link knows it's yours and paired the stream by itself".into(), None, None),
        },
        step(3, starting, "Starting the game".into(), if c.game == "Desktop" { "Opening the PC's desktop".into() } else { format!("Steam is opening {} on the PC", c.game) }, None, if starting == 1 { Some(progress(c.starting)) } else { None }),
        step(4, if c.picture.is_some() { 0 } else { 2 }, "Picture on".into(), pic, None, None),
        gap(1.0, 14.0),
        row![btn("Cancel", Some(G::X), B::Normal, false, 15.5, false, Some(Msg::Cancel)), gap(14.0, 1.0), t("If the PC was asleep, Hearth wakes it first (about 15 seconds).", 14.5, MUT)].align_y(iced::Center),
    ]
    .spacing(10.0)
    .max_width(900.0);
    frame(a, true, container(col).center_x(Length::Fill).center_y(Length::Fill).into(), vec![hint(&["B"], "Cancel", 16.0)], vec![])
}

fn stream_view(a: &App) -> E<'_, Msg> {
    let pic: E<'_, Msg> = match (&a.video, a.frame.as_ref().or(a.still.as_ref())) {
        (Some(v), _) => crate::video::widget(v.clone()),
        (None, Some(h)) => image(h.clone()).width(Length::Fill).height(Length::Fill).content_fit(iced::ContentFit::Contain).into(),
        (None, None) => container(Space::new()).width(Length::Fill).height(Length::Fill).style(bx(Color::BLACK, 0.0, None)).into(),
    };
    let picture: E<'_, Msg> = container(pic).width(Length::Fill).height(Length::Fill).style(bx(Color::BLACK, 0.0, None)).into();
    let mut layers: Vec<E<'_, Msg>> = vec![over_picture(picture, a.mouse_on && !a.menu && !a.bar_asked)];
    let s = &a.stats;
    let glass = Color { a: 0.9, ..Color::from_rgb8(0x17, 0x19, 0x1e) };
    if a.bar || a.shows("bar") || a.shows("stats") {
        // The tip, top left: how to get the bar back.
        let tip = container(row![glyph(G::Pad, ACC2, 18.0), column![rich1("Hold **Guide** or press **Ctrl+Alt+Shift+Q** for this bar", 14.5, SOFT, TX), one(t("The bar hides by itself in 3 seconds", 12.5, MUT))].spacing(2.0)].spacing(12.0).align_y(iced::Center))
            .padding(pad(12.0, 18.0, 12.0, 18.0))
            .style(bx(glass, 10.0, Some((LINE, 1.0))));
        layers.push(container(tip).padding(40.0).into());
        // The bar, bottom middle.
        let c = a.conn.as_ref();
        let pcg = c.map(|c| format!("{} · {}", c.pc, c.game)).unwrap_or_default();
        let place = if s.lan { "At home".to_string() } else { format!("Away from home · {}", s.path().to_lowercase()) };
        let sep = || container(Space::new()).width(Length::Fixed(1.0)).height(Length::Fixed(30.0)).style(bx(LINE, 0.0, None));
        // The chip: the latency end to end when it's measured (Hearth Stream), else the round trip.
        let chip = match s.lat.total() { Some(t) => format!("{} ms", prp::stream::ms_words(t)), None => format!("{} ms", s.rtt_ms.unwrap_or(0)) };
        let ms = container(one(t7(chip, 13.5, OK))).padding(pad(3.0, 8.0, 3.0, 8.0)).style(bx(Color { a: 0.18, ..OK }, 6.0, None));
        let q = seg(vec![("Auto".into(), a.prefs.quality == "auto", Msg::Quality("auto")), ("Sharper".into(), a.prefs.quality == "sharper", Msg::Quality("sharper")), ("Smoother".into(), a.prefs.quality == "smoother", Msg::Quality("smoother")), ("Low signal".into(), a.prefs.quality == "low", Msg::Quality("low"))], 14.0, 5.0, 11.0, false);
        let flat = |g: G, l: &str, on: bool, m: Msg| -> E<'_, Msg> { click(container(row![glyph(g, if on { TX } else { SOFT }, 18.0), one(t(l.to_string(), 15.0, if on { TX } else { SOFT }))].spacing(8.0).align_y(iced::Center)).padding(pad(9.0, 12.0, 9.0, 12.0)).style(bx(if on { CARD2 } else { Color::TRANSPARENT }, 8.0, None)), Some(m)) };
        let stats_btn = column![
            if a.shows("stats") || a.stats_on { container(one(t("What the stream is doing", 13.0, INK))).padding(pad(4.0, 10.0, 4.0, 10.0)).style(bx(SOFT, 6.0, None)).into() } else { gap(1.0, 1.0) },
            container(flat(G::Stats, "Stats", a.stats_on || a.shows("stats"), Msg::StatsToggle)).center_y(Length::Fixed(44.0)),
        ]
        .align_x(iced::Center)
        .spacing(6.0);
        let end = click(container(row![glyph(G::Exit, Color::from_rgb8(0xff, 0xb3, 0xb3), 18.0), one(t("End", 15.0, Color::from_rgb8(0xff, 0xb3, 0xb3)))].spacing(8.0).align_y(iced::Center)).padding(pad(9.0, 14.0, 9.0, 14.0)).style(bx(Color::from_rgb8(0x5a, 0x22, 0x22), 8.0, None)), Some(Msg::End));
        // Every part sits in the same 44 px band (the Stats button's label rises above its own).
        fn cy<'a>(e: E<'a, Msg>) -> E<'a, Msg> {
            container(e).center_y(Length::Fixed(44.0)).into()
        }
        let bar = row![
            cy(column![one(t6(pcg, 15.0, TX)), one(t(place, 12.5, MUT))].spacing(2.0).into()),
            cy(sep().into()),
            cy(ms.into()), cy(bars(s.bars(), OK)), cy(one(t(format!("{} {} · {} Mbps · {}", s.size(), s.fps, s.kbps / 1000, s.codec), 14.0, SOFT)).into()),
            cy(sep().into()),
            cy(q),
            cy(sep().into()),
            cy(flat(G::Keyboard, "Keyboard", false, Msg::Keyboard)),
            cy(flat(G::Mouse, "Mouse", false, Msg::MouseToggle)),
            cy(flat(G::Mic, "Mic", a.prefs.mic, Msg::MicToggle)),
            stats_btn,
            cy(click(container(glyph(if a.full { G::Unfull } else { G::Full }, SOFT, 18.0)).padding(9.0), Some(Msg::FullScreen))),
            cy(sep().into()),
            cy(end),
        ]
        .spacing(12.0)
        .align_y(iced::alignment::Vertical::Bottom);
        let barbox = container(bar).padding(pad(12.0, 22.0, 12.0, 22.0)).style(bx(glass, 14.0, Some((LINE, 1.0))));
        layers.push(container(barbox).center_x(Length::Fill).align_bottom(Length::Fill).padding(pad(0.0, 0.0, 26.0, 0.0)).into());
    }
    if a.stats_on || a.shows("stats") {
        let line = |k: &str, v: String| -> E<'_, Msg> { row![one(t(k.to_string(), 15.0, MUT)), fill(), one(t6(v, 15.0, TX))].into() };
        let total = a.ask.as_ref().map(|k| k.want.kbps / 1000).unwrap_or(0);
        let fps_now = s.fps.max(1);
        let st = column![
            sec("Stats", 0.0),
            line("Latency", match s.lat.total() { Some(t) => format!("{} ms end to end", prp::stream::ms_words(t)), None => "Measuring…".to_string() }),
            t(s.lat.stages().unwrap_or_else(|| "Each stage shows once it's measured".to_string()), 13.0, MUT).width(Length::Fill),
            line("Round trip", format!("{} ms", s.rtt_ms.unwrap_or(0))),
            line("Picture", format!("{} × {} · {} fps", s.w, s.h, s.fps)),
            line("Bitrate", format!("{} of {} Mbps", s.kbps / 1000, total)),
            line("Dropped frames", format!("{:.1} %", s.dropped as f32 * 100.0 / (fps_now as f32 * 60.0).max(1.0))),
            line("Decoding", if s.gpu { "Graphics card".to_string() } else { "Processor".to_string() }),
            line("Path", format!("{} ({})", s.path(), if prp::stream::tunneled() { "Hearth Link" } else { "Tailscale" })),
        ]
        .spacing(10.0)
        .width(Length::Fixed(300.0));
        layers.push(container(container(st).padding(18.0).style(bx(glass, 12.0, Some((LINE, 1.0))))).padding(pad(200.0, 30.0, 0.0, 0.0)).align_right(Length::Fill).into());
    }
    stack(layers).width(Length::Fill).height(Length::Fill).into()
}

/// The picture with this device's own pointer hidden over it while the mouse plays the PC: the PC's pointer is
/// already in the picture, so two showed (the owner, Dec 11: "it show my laptops mouse and my connected devices
/// mouse"). It comes back while the guide or the bar he asked for is open (the owner, Dec 24: "the guide honestly would
/// not be bad if my mouse would show up when its open").
pub fn over_picture<'a>(picture: E<'a, Msg>, mouse_plays: bool) -> E<'a, Msg> {
    if !hide_pointer(mouse_plays) {
        return picture;
    }
    mouse_area(picture).interaction(iced::mouse::Interaction::Hidden).into()
}

/// This device's pointer is hidden over the picture exactly when its mouse plays the PC.
pub fn hide_pointer(mouse_plays: bool) -> bool {
    mouse_plays
}

/// A setting's row with its control on the right (board 5).
fn set_row<'a>(a: &'a App, i: usize, g: G, title: &str, line: &str, end: E<'a, Msg>) -> E<'a, Msg> {
    let icon = container(glyph(g, SOFT, 19.0)).center_x(Length::Fixed(38.0)).center_y(Length::Fixed(38.0)).style(bx(CARD2, 9.0, None));
    ring0(a.ring && a.focus == i, 12.0, CARD, container(row![icon, column![t(title.to_string(), 17.0, TX), t(line.to_string(), 14.0, MUT)].spacing(3.0).width(Length::Fill), end].spacing(16.0).align_y(iced::Center)).padding(pad(12.0, 18.0, 12.0, 18.0)).width(Length::Fill)).width(Length::Fill).into()
}

/// A drop-down's choices, open under its row (Picture size, Video format, Sound): the one in use ticked.
fn dd_list<'a>(a: &App, key: &'static str, opts: &[(&'static str, &'static str)], cur: &str) -> E<'a, Msg> {
    let t = a.motion.get(&format!("dd:{key}"), 1.0);
    hearth_ui::motion::open(dd_items(key, opts, cur), t, 12.0 + opts.len() as f32 * 46.0)
}

fn dd_items<'a>(key: &'static str, opts: &[(&'static str, &'static str)], cur: &str) -> E<'a, Msg> {
    let mut c = Column::new().spacing(2.0);
    for (v, l) in opts {
        let on = *v == cur;
        let r = row![one(t(l.to_string(), 15.5, if on { ACC2 } else { TX })), fill(), if on { glyph(G::Check, ACC2, 16.0) } else { gap(16.0, 1.0) }].align_y(iced::Center);
        let val: serde_json::Value = if key == "fps" { json!(v.parse::<u32>().unwrap_or(0)) } else { json!(v) };
        c = c.push(click(container(r).padding(pad(10.0, 16.0, 10.0, 16.0)).width(Length::Fill).style(bx(if on { CARD2 } else { CARD }, 8.0, None)), Some(Msg::Set(key, val))));
    }
    container(c).padding(6.0).width(Length::Fill).style(bx(CARD, 12.0, Some((EDGE, 1.0)))).into()
}

const SIZES: [(&str, &str); 5] = [("screen", "Match this screen"), ("720p", "720p"), ("1080p", "1080p"), ("1440p", "1440p"), ("4k", "4K")];
const CODECS: [(&str, &str); 4] = [("best", "Best both can do"), ("av1", "AV1"), ("hevc", "HEVC"), ("h264", "H.264")];
const SOUNDS: [(&str, &str); 3] = [("device", "This device's"), ("stereo", "Stereo"), ("surround", "Surround (5.1)")];

fn settings(a: &App) -> E<'_, Msg> {
    let p = &a.prefs;
    let segm = |items: &[(&str, &str)], cur: &str, key: &'static str| -> E<'_, Msg> { seg(items.iter().map(|(v, l)| (l.to_string(), cur == *v, Msg::Set(key, json!(v)))).collect(), 15.0, 6.0, 14.0, false) };
    let tog = |on: bool, key: &'static str| toggle(on, 1.0, false, Some(Msg::Set(key, json!(!on))));
    let label = |all: &[(&str, &'static str)], cur: &str| all.iter().find(|(v, _)| *v == cur).map(|x| x.1).unwrap_or(all[0].1);
    let size_l = label(&SIZES, &p.size);
    let codec_l = label(&CODECS, &p.codec);
    let sound_l = label(&SOUNDS, &p.sound);
    let open = |k: &str| a.dd == Some(k);
    let fps = p.fps.to_string();
    let tp = &a.this_pc;
    let mut left = column![
        sec("Picture", 0.0),
        set_row(a, 0, G::Full, "Picture size", "Match this screen: 1920 × 1080 on the laptop, 1280 × 800 on the Ally", dd(size_l, 260.0, false, Msg::Dd(Some("size")))),
    ]
    .spacing(8.0)
    .width(Length::Fill);
    if open("size") {
        left = left.push(dd_list(a, "size", &SIZES, &p.size));
    }
    left = left.push(column![
        set_row(a, 1, G::Stats, "Frame rate", "As high as this screen goes", segm(&[("30", "30"), ("60", "60"), ("120", "120"), ("0", "Screen's")], &fps, "fps")),
        set_row(a, 2, G::Arrows, "Quality", "Auto watches the connection and changes it as it goes; Low signal: 720p at 30 fps and about 1 Mbps, for a weak connection", segm(&[("auto", "Auto"), ("sharper", "Sharper"), ("smoother", "Smoother"), ("low", "Low signal")], &p.quality, "quality")),
        set_row(a, 3, G::Sun, "HDR", "When both screens can", tog(p.hdr, "hdr")),
        set_row(a, 4, G::Bolt, "Video format", "AV1 when both can, else HEVC, else H.264", dd(codec_l, 200.0, false, Msg::Dd(Some("codec")))),
    ].spacing(8.0));
    if open("codec") {
        left = left.push(dd_list(a, "codec", &CODECS, &p.codec));
    }
    // Lowest latency (matching Moonlight), with the latency the last stream really measured.
    let measured = match prp::stream::last_latency() {
        Some(t) => format!("Last stream: {} ms from the PC's screen to yours", prp::stream::ms_words(t)),
        None => "Play something and its latency shows here (and in Stats while it plays)".to_string(),
    };
    left = left.push(set_row(a, 5, G::Bolt, "Lowest latency (match Moonlight)", &format!("At most 1080p, this screen's frame rate, Moonlight's bitrate. {measured}"), tog(p.low_latency, "lowLatency")));
    let left = left.push(column![
        sec("Away from home", 14.0),
        set_row(a, 6, G::Building, "Lower it by itself away from home", "1080p 60 up to 30 Mbps; at home it goes back up", tog(p.away_lower, "awayLower")),
        set_row(a, 7, G::Phone, "Ask first on a phone's hotspot", "An hour can use about 10 GB", tog(p.hotspot_ask, "hotspotAsk")),
    ].spacing(8.0));
    let mut right = column![
        sec("Controls and sound", 0.0),
        set_row(a, 8, G::Pad, "Controller", "Sent as an Xbox controller; rumble and motion both ways", tog(p.controller, "controller")),
        set_row(a, 9, G::Mouse, "Mouse for the desktop", "Auto: moves as on the PC, and holds the mouse while a game has it", segm(&[("auto", "Auto"), ("desktop", "Desktop"), ("games", "Games")], &p.mouse, "mouse")),
        set_row(a, 10, G::Speaker, "Sound", "Stereo here; surround on a surround setup", dd(sound_l, 180.0, false, Msg::Dd(Some("sound")))),
    ]
    .spacing(8.0)
    .width(Length::Fill);
    if open("sound") {
        right = right.push(dd_list(a, "sound", &SOUNDS, &p.sound));
    }
    let right = right.push(column![
        set_row(a, 11, G::Mic, "Send my microphone", "For voice chat in games on the PC", tog(p.mic, "mic")),
        sec("This PC", 14.0),
        set_row(a, 12, G::Remote, "Let my devices play on this PC", &format!("Sunshine, only for your own devices · {}", if !tp.known { "checking" } else if tp.on { "on" } else { "off" }), toggle(tp.on, 1.0, false, Some(Msg::ThisPcSet("on", !tp.on)))),
        set_row(a, 13, G::Moon, "Turn its screen off while I play", "So nobody at home sees your game", toggle(tp.screen_off, 1.0, false, Some(Msg::ThisPcSet("screenOff", !tp.screen_off)))),
        gap(1.0, 6.0),
        t("Saved as you change them. Hearth never changes these by itself.", 14.5, MUT),
    ].spacing(8.0));
    let mut col = Column::new().spacing(10.0).push(h1("Settings"));
    if let Some(n) = note(a) {
        col = col.push(n);
    }
    col = col.push(row![left, right].spacing(28.0));
    frame(a, true, page_pad(col), vec![hint(&["A"], "Change", 16.0), hint(&["B"], "Back", 16.0)], vec![lbrb()])
}

fn trouble(a: &App) -> E<'_, Msg> {
    let Some((name, checks, id)) = &a.trouble else { return pcs(a) };
    let mut col = Column::new().spacing(10.0).push(h1(&crate::trouble_title(a.fail_step, name))).push(t(crate::trouble_line(checks), 16.0, MUT)).push(gap(1.0, 12.0));
    let mut first = true;
    for (i, c) in checks.iter().enumerate() {
        let needs = c.state == 1;
        let end: Option<E<'_, Msg>> = if needs && first && c.title.starts_with("It's asleep") {
            first = false;
            Some(btn("Try waking it", None, B::Normal, false, 15.0, a.ring && a.focus == 0, Some(Msg::Wake(id.clone()))))
        } else if needs && first && c.line.contains("update Hearth Store") {
            first = false;
            Some(btn("Open Hearth Store", None, B::Normal, false, 15.0, a.ring && a.focus == 0, Some(Msg::OpenStore)))
        } else {
            None
        };
        col = col.push(step((i + 1) as u8, match c.state { 0 => 0, 1 => 3, _ => 2 }, c.title.clone(), c.line.clone(), end, None));
    }
    let family = a.pcs().iter().any(|d| &d.id == id && d.relation == "family");
    let mut buttons = Row::new().spacing(12.0).push(btn("Check again", None, B::Primary, false, 15.5, a.ring && a.focus == 1, Some(Msg::CheckAgain))).push(btn("Send logs", None, B::Normal, false, 15.5, a.ring && a.focus == 2, Some(Msg::SendLogs)));
    if family {
        buttons = buttons.push(btn(&format!("Message {}", name.split('\'').next().unwrap_or(name)), None, B::Normal, false, 15.5, false, Some(Msg::Message)));
    }
    col = col.push(gap(1.0, 8.0)).push(buttons);
    if let Some(n) = note(a) {
        col = col.push(gap(1.0, 10.0)).push(n);
    }
    frame(a, true, page_pad(col.max_width(1100.0)), vec![hint(&["A"], "Try", 16.0), hint(&["Y"], "Check again", 16.0), hint(&["X"], "Send logs", 16.0), hint(&["B"], "Back", 16.0)], vec![lbrb()])
}
