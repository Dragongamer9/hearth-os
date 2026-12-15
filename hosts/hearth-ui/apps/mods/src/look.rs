//! The Mod Manager in Hearth Mods' look (docs/mockups/mods-hearth-look, checklist mods-hearth-look.md; the owner, Nov
//! 30: "I want the mod manager to look like Hearth mods", "Restyle, keep features"): Hearth Mods' rail of sections with
//! LB RB and the game covers, its big page headings, the wide game-art cards, a game's hero with its cover, the mod
//! ladder's rows, and the controller hints along the bottom. Every page keeps everything it had.

use crate::{back, nav, pages, App, Msg, Page, SECTIONS};
use hearth_oss_kit_a::{self as k, Ch, Sz, E};
use hearth_ui::ui::{self, t, tb, G};
use hearth_ui::Pal;
use iced::widget::text::Wrapping;
use iced::widget::{column, container, image, row, stack, Column, Row, Space};
use iced::{Color, Length, Theme};

/// Each section's icon in the rail.
fn icon(pg: Page) -> G {
    match pg {
        Page::Every | Page::Game => G::Grid,
        Page::Find => G::Search,
        Page::Conversions => G::Sync,
        Page::Downloads => G::Down,
        Page::Updates => G::Update,
        Page::Crashes => G::Shield,
        Page::Describe => G::Pencil,
        Page::Modlists => G::List,
        Page::Organizer => G::Columns,
        Page::Accounts => G::User,
        Page::Settings => G::Gear,
    }
}

/// The short names the rail shows under each icon.
fn short(pg: Page) -> &'static str {
    match pg {
        Page::Every | Page::Game => "Every game",
        Page::Find => "Find mods",
        Page::Conversions => "Conversions",
        Page::Downloads => "Downloads",
        Page::Updates => "Updates",
        Page::Crashes => "Crashes",
        Page::Describe => "Describe it",
        Page::Modlists => "Modlists",
        Page::Organizer => "Organizer",
        Page::Accounts => "Accounts",
        Page::Settings => "Settings",
    }
}

/// A game's own picture from the library's art cache (cover, hero, header), when it's a file on this device.
pub fn art(g: &back::Game, kind: &str) -> Option<image::Handle> {
    let v = g.lib["art"][kind].as_str().or_else(|| g.lib[kind].as_str())?;
    let p = std::path::Path::new(v.strip_prefix("file://").unwrap_or(v));
    p.is_file().then(|| image::Handle::from_path(p))
}

/// A picture tile: the game's art, or its colours with its initial.
pub fn tile<'a>(p: &Pal, g: &back::Game, kind: &str, w: Length, h: f32, r: f32, initial: f32) -> E<'a, Msg> {
    let inner: E<'a, Msg> = match art(g, kind).or_else(|| art(g, if kind == "cover" { "hero" } else { "cover" })) {
        Some(hd) => image(hd).content_fit(iced::ContentFit::Cover).width(Length::Fill).height(Length::Fixed(h)).into(),
        None => {
            let (x, y) = pages::colours(&g.title);
            let gr = iced::gradient::Linear::new(iced::Degrees(160.0)).add_stop(0.0, x).add_stop(1.0, y);
            let ini = g.title.trim_start_matches("The ").chars().next().map(|c| c.to_string()).unwrap_or_default();
            container(tb(ini, initial, Pal::a(p.text, 0.18)))
                .center_x(Length::Fill)
                .center_y(Length::Fixed(h))
                .style(move |_: &Theme| container::Style { background: Some(iced::Background::Gradient(iced::Gradient::Linear(gr))), ..container::Style::default() })
                .into()
        }
    };
    container(inner).width(w).height(Length::Fixed(h)).clip(true).style(ui::boxed(Color::TRANSPARENT, r, None)).into()
}


/// The rail: the mark, LB RB, every section (its icon over its name, a count, the picked one lit with its ember bar),
/// a search, and on a game's page the games' covers under them.
pub fn rail(a: &App) -> E<'_, Msg> {
    let p = a.p;
    let ember = p.accent;
    let counts = |pg: Page| -> usize {
        match pg {
            Page::Downloads => a.downloads["items"].as_array().map(|i| i.iter().filter(|x| x["state"] != "done").count() + a.waiting.len()).unwrap_or(0),
            Page::Updates => a.updates["updates"].as_array().map(|u| u.len()).unwrap_or(0),
            Page::Crashes => a.detail.crashes.len(),
            Page::Organizer => a.instances["instances"].as_array().map(|i| i.len()).unwrap_or(0),
            Page::Conversions => a.conv.running(),
            _ => 0,
        }
    };
    let bump = |s: &str| -> E<'_, Msg> { container(t(s.to_string(), 9.0, p.muted)).padding(k::pad(1.0, 5.0, 1.0, 5.0)).style(hearth_oss_kit_a::glass_box(&p, p.muted, p.panel2, 4.0, None)).into() };
    let mut c = Column::new().spacing(2.0).align_x(iced::Center).push(k::gap(1.0, 6.0)).push(hearth_oss_kit_a::mark::<Msg>("MM", k::rgb("#ffb36b"), k::rgb("#ff7a2e"), 26.0)).push(k::gap(1.0, 8.0)).push(row![bump("LB"), bump("RB")].spacing(4.0)).push(k::gap(1.0, 6.0));
    for (pg, _) in SECTIONS {
        let on = a.page == *pg || (*pg == Page::Every && a.page == Page::Game);
        let n = counts(*pg);
        let col = if on { p.text } else { p.muted };
        let inner = column![ui::glyph(icon(*pg), col, 20.0, 1.8), t(short(*pg), 10.5, col).wrapping(Wrapping::None)].spacing(3.0).align_x(iced::Center);
        let badge: E<'_, Msg> = if n > 0 {
            container(tb(n.to_string(), 9.0, p.ink)).padding(k::pad(1.0, 4.0, 1.0, 4.0)).style(hearth_oss_kit_a::glass_box(&p, p.ink, if *pg == Page::Crashes { k::RED } else { ember }, 8.0, None)).into()
        } else {
            k::gap(1.0, 1.0)
        };
        let body = stack![container(inner).center_x(Length::Fill).padding(k::pad(7.0, 2.0, 6.0, 2.0)), container(badge).width(Length::Fill).align_x(iced::Right).padding(k::pad(3.0, 8.0, 0.0, 0.0))];
        let bar: E<'_, Msg> = container(Space::new()).width(Length::Fixed(3.0)).height(Length::Fixed(26.0)).style(ui::boxed(if on { ember } else { Color::TRANSPARENT }, 2.0, None)).into();
        let cell = container(row![bar, container(body).width(Length::Fill).style(hearth_oss_kit_a::glass_box(&p, p.text, if on { Pal::mix(p.bg, ember, 0.14) } else { Color::TRANSPARENT }, p.r(10.0), None))].align_y(iced::Center)).width(Length::Fill);
        c = c.push(nav::click(cell, Some(Msg::Go(*pg))));
    }
    c = c.push(k::gap(1.0, 4.0)).push(nav::click(container(column![ui::glyph(G::Search, p.muted, 16.0, 1.8), t("Search", 10.0, p.muted)].spacing(2.0).align_x(iced::Center)).center_x(Length::Fill).padding(4.0), Some(Msg::FindPop("search"))));
    if a.page == Page::Game {
        c = c.push(k::gap(1.0, 8.0)).push(ui::hline(p.line)).push(k::gap(1.0, 8.0));
        let mut covers = Column::new().spacing(8.0);
        for g in a.games.iter().filter(|g| g.mods > 0 || g.inst.is_some()).take(12) {
            let on = g.key == a.pick;
            let pip: E<'_, Msg> = if g.mods > 0 {
                container(container(tb(g.mods.to_string(), 8.0, p.ink)).padding(k::pad(1.0, 4.0, 1.0, 4.0)).style(hearth_oss_kit_a::glass_box(&p, p.ink, ember, 7.0, None))).width(Length::Fixed(68.0)).height(Length::Fixed(100.0)).align_x(iced::Right).align_y(iced::Bottom).padding(4.0).into()
            } else {
                k::gap(1.0, 1.0)
            };
            let tl = stack![tile(&p, g, "cover", Length::Fixed(68.0), 100.0, p.r(8.0), 22.0), pip];
            let framed = container(tl).style(ui::boxed(Color::TRANSPARENT, p.r(9.0), if on { Some((ember, 2.0)) } else { None })).padding(2.0);
            covers = covers.push(nav::click(container(framed).width(Length::Fill).align_x(iced::Center), Some(Msg::PickGame(g.key.clone()))));
        }
        c = c.push(iced::widget::scrollable(covers).height(Length::Fill));
    }
    container(c).width(Length::Fixed(94.0)).height(Length::Fill).padding(k::pad(6.0, 6.0, 6.0, 6.0)).style(hearth_oss_kit_a::glass_box(&p, p.text, Pal::mix(p.bg, Color::BLACK, 0.18), 0.0, None)).into()
}

/// The controller hints along the bottom, as each page has them, and the page's own words on the right.
pub fn hints<'a>(a: &'a App, right: &'a str) -> E<'a, Msg> {
    let p = a.p;
    let list: Vec<(&str, &str)> = match a.page {
        Page::Game => vec![("A", "Choose"), ("B", "Every game"), ("Y", "Add mods"), ("X", "Fix it"), ("☰", "Play modded"), ("LB RB", "Sections")],
        Page::Every => vec![("A", "Open"), ("X", "Check every game"), ("Y", "+ Add a game"), ("LB RB", "Sections")],
        _ => vec![("A", "Choose"), ("B", "Back"), ("LB RB", "Sections")],
    };
    let mut r = Row::new().spacing(18.0).align_y(iced::Center);
    for (key, what) in list {
        let b = container(tb(key.to_string(), 9.0, p.text)).padding(k::pad(1.0, 5.0, 1.0, 5.0)).style(ui::boxed(Color::TRANSPARENT, 9.0, Some((p.muted, 1.2))));
        r = r.push(row![b, t(what.to_string(), 12.0, p.muted)].spacing(6.0).align_y(iced::Center));
    }
    let r = r.push(k::fill()).push(t(right.to_string(), 11.0, p.muted).wrapping(Wrapping::None));
    container(r).padding(k::pad(7.0, 22.0, 7.0, 22.0)).width(Length::Fill).style(hearth_oss_kit_a::glass_box(&p, p.text, Pal::mix(p.bg, Color::BLACK, 0.1), 0.0, None)).into()
}

/// A page's heading in Hearth Mods' way: a big title, its line, the page's buttons on the right.
pub fn top<'a>(p: &Pal, title: &str, line: String, right: Vec<E<'a, Msg>>) -> E<'a, Msg> {
    let mut r = Row::new().spacing(10.0).align_y(iced::Center).push(column![tb(title.to_string(), 30.0, p.text), t(line, 13.0, p.muted)].spacing(4.0)).push(k::fill());
    for x in right {
        r = r.push(x);
    }
    container(r).padding(k::pad(16.0, 24.0, 12.0, 24.0)).width(Length::Fill).into()
}

/// A game's wide art card (Every game): its art, its title, N of M on, where it's from, its framework line.
pub fn gcard<'a>(a: &'a App, g: &'a back::Game, m: Msg) -> E<'a, Msg> {
    let p = a.p;
    let on = g.key == a.pick;
    let src = g.lib["source"].as_str().unwrap_or(if g.inst.is_some() && g.lib.is_null() { "Organizer" } else { "Steam" }).to_string();
    let pill: E<'a, Msg> = if g.beacon {
        t("Mods managed in Beacon", 12.0, p.muted).into()
    } else if g.mods > 0 {
        container(tb(format!("{} of {} on", g.on, g.mods), 10.0, Pal::mix(p.accent, p.text, 0.3))).padding(k::pad(2.0, 7.0, 2.0, 7.0)).style(hearth_oss_kit_a::glass_box(&p, p.text, Pal::mix(p.panel, p.accent, 0.22), 9.0, None)).into()
    } else {
        t("No mods yet", 12.0, p.muted).into()
    };
    let words = column![
        tb(ui::fit(&g.title, 34), 17.0, Color::WHITE).wrapping(Wrapping::None),
        row![pill, t(src, 10.0, p.muted)].spacing(8.0).align_y(iced::Center),
        container(pages::fw_line(a, g)).padding(k::pad(1.0, 0.0, 0.0, 0.0)),
    ]
    .spacing(3.0);
    let shade = iced::gradient::Linear::new(iced::Degrees(180.0)).add_stop(0.35, Color::TRANSPARENT).add_stop(1.0, Pal::a(p.bg, 0.94));
    let veil = container(Space::new()).width(Length::Fill).height(Length::Fill).style(move |_: &Theme| container::Style { background: Some(iced::Background::Gradient(iced::Gradient::Linear(shade))), ..container::Style::default() });
    let mut flag = Row::new();
    if g.beacon {
        flag = flag.push(k::fill()).push(k::tag::<Msg>(&p, "Beacon", hearth_oss_kit_a::Tag::Dk));
    } else if g.inst.is_some() {
        flag = flag.push(k::fill()).push(k::tag::<Msg>(&p, "Organizer", hearth_oss_kit_a::Tag::Dk));
    }
    let card = stack![tile(&p, g, "hero", Length::Fill, 150.0, p.r(12.0), 44.0), veil, container(column![flag, k::fill(), words]).padding(k::pad(10.0, 14.0, 12.0, 14.0)).height(Length::Fixed(150.0))];
    let framed = container(card).width(Length::FillPortion(1)).height(Length::Fixed(150.0)).clip(true).style(hearth_oss_kit_a::glass_box(&p, p.text, p.panel2, p.r(12.0), Some((if on { p.accent } else { p.line }, if on { 2.5 } else { 1.0 }))));
    nav::click(framed, Some(m))
}

/// A shelf of game cards with its heading ("Modded 4").
pub fn shelf<'a>(a: &'a App, title: &str, games: Vec<&'a back::Game>) -> E<'a, Msg> {
    let p = a.p;
    let mut c = Column::new().spacing(10.0).push(row![tb(title.to_string(), 15.0, p.text), t(games.len().to_string(), 13.0, p.muted)].spacing(8.0).align_y(iced::Center));
    for chunk in games.chunks(4) {
        let mut r = Row::new().spacing(14.0);
        for g in chunk {
            // a game with no mods yet sets them up (a Hearth Mod Organizer instance), as Found by themselves did
            let m = if g.mods == 0 && g.inst.is_none() && !g.beacon { Msg::SetUp(g.key.clone()) } else { Msg::PickGame(g.key.clone()) };
            r = r.push(gcard(a, g, m));
        }
        for _ in chunk.len()..4 {
            r = r.push(Space::new().width(Length::FillPortion(1)));
        }
        c = c.push(r);
    }
    c.into()
}

/// A card in Hearth Mods' way: the panel, its rounded corners, its line.
pub fn card<'a>(p: &Pal, inner: impl Into<E<'a, Msg>>) -> E<'a, Msg> {
    container(inner).padding(k::pad(12.0, 15.0, 12.0, 15.0)).width(Length::Fill).style(hearth_oss_kit_a::glass_box(&p, p.text, Pal::a(p.panel, 0.94), p.r(12.0), Some((p.line, 1.0)))).into()
}

/// A game's hero: its art behind, its cover, ‹ Every game, the pills, its title, the readout, the buttons, Starts.
pub fn hero<'a>(a: &'a App, pills: Vec<E<'a, Msg>>, readout: Vec<E<'a, Msg>>, buttons: E<'a, Msg>, starts: E<'a, Msg>) -> E<'a, Msg> {
    let p = a.p;
    let Some(g) = a.game() else { return k::mu(&p, "No games yet.", 13.0) };
    let back = nav::click(row![t("‹", 13.0, p.muted), t("Every game", 12.0, p.muted)].spacing(5.0).align_y(iced::Center), Some(Msg::Go(Page::Every)));
    let mut pr = Row::new().spacing(6.0);
    for x in pills {
        pr = pr.push(x);
    }
    let mut ro = Row::new().spacing(14.0).align_y(iced::Center);
    for x in readout {
        ro = ro.push(x);
    }
    let words = column![back, pr, tb(g.title.clone(), 34.0, p.text).wrapping(Wrapping::None), ro, k::gap(1.0, 6.0), buttons, k::gap(1.0, 4.0), starts].spacing(4.0);
    let cover = container(tile(&p, g, "cover", Length::Fixed(132.0), 198.0, p.r(10.0), 40.0)).style(ui::boxed(Color::TRANSPARENT, p.r(10.0), Some((Pal::a(Color::BLACK, 0.3), 1.0))));
    let front = container(row![cover, words].spacing(18.0).align_y(iced::alignment::Vertical::Bottom)).padding(k::pad(14.0, 24.0, 14.0, 24.0)).width(Length::Fill);
    let shade = iced::gradient::Linear::new(iced::Degrees(90.0)).add_stop(0.0, Pal::a(p.bg, 0.92)).add_stop(0.55, Pal::a(p.bg, 0.6)).add_stop(1.0, Pal::a(p.bg, 0.15));
    let veil = container(Space::new()).width(Length::Fill).height(Length::Fill).style(move |_: &Theme| container::Style { background: Some(iced::Background::Gradient(iced::Gradient::Linear(shade))), ..container::Style::default() });
    let bg = tile(&p, g, "hero", Length::Fill, 228.0, 0.0, 0.1);
    container(stack![bg, veil, front]).width(Length::Fill).height(Length::Fixed(228.0)).clip(true).into()
}

/// A readout item: a bold number and its words.
pub fn ro<'a>(p: &Pal, bold: String, words: &str) -> E<'a, Msg> {
    row![tb(bold, 13.0, p.text), t(words.to_string(), 13.0, p.muted)].spacing(4.0).into()
}

pub fn pill<'a>(p: &Pal, s: String, warm: bool) -> E<'a, Msg> {
    let (bg, fg) = if warm { (Pal::mix(p.panel, p.accent, 0.22), Pal::mix(p.accent, p.text, 0.3)) } else { (p.panel2, p.muted) };
    container(tb(s, 10.0, fg)).padding(k::pad(2.0, 8.0, 2.0, 8.0)).style(hearth_oss_kit_a::glass_box(&p, fg, bg, 9.0, None)).into()
}

/// Hearth Mods' big buttons (Play modded in ember, the others plain).
pub fn big<'a>(p: &Pal, label: &str, acc: bool, m: Msg) -> E<'a, Msg> {
    nav::chip(p, label.to_string(), if acc { Ch::Acc } else { Ch::Plain }, Sz::Lg, Some(m))
}

#[test]
fn mods_card_stays_solid_when_glass_is_off() {
    let mut p = hearth_ui::theme::load();
    p.bg.a = 1.0;
    p.panel.a = 1.0;
    let style = hearth_oss_kit_a::glass_box(&p, p.text, p.panel, 10.0, None)(&iced::Theme::Dark);
    assert_eq!(style.background, Some(iced::Background::Color(p.panel)));
    assert_eq!(style.border.width, 0.0);
}
