//! The ROG Ally's Game Mode pages (boards g1, g2 and g3, 1280 × 800): the top bar with LB PCs / Games / Settings RB and
//! the PC with its round trip, the PC's card with Play, Desktop and Steam Big Picture and your other PCs under it, the
//! games grid with its store chips, and the quick menu over the stream (hold Guide). Connecting, Settings and Can't reach
//! are the desktop's pages, full screen.

use crate::desk::{art, power_chip, what_it_is};
use crate::look::*;
use crate::{App, Load, Msg, Page, Power};
use iced::widget::{column, container, image, row, scrollable, stack, Column, Row, Space};
use iced::{Color, Length};
use prp::stream::What;

fn top<'a>(a: &'a App, on: Option<usize>) -> E<'a, Msg> {
    let mut r = Row::new().align_y(iced::Center).push(app_icon(30.0, 19.0, 8.0)).push(gap(10.0, 1.0)).push(one(t6("PC Remote Play", 17.0, TX))).push(gap(26.0, 1.0));
    if let Some(on) = on {
        r = r.push(hint(&["LB"], "", 14.0)).push(gap(8.0, 1.0));
        for (i, (l, p)) in [("PCs", Page::Pcs), ("Games", Page::Games), ("Settings", Page::Settings)].iter().enumerate() {
            let lit = i == on;
            r = r.push(click(container(one(t(l.to_string(), 15.0, if lit { INK } else { SOFT }))).padding(pad(5.0, 14.0, 5.0, 14.0)).style(bx(if lit { ACC } else { Color::TRANSPARENT }, 16.0, None)), Some(Msg::Go(*p))));
        }
        r = r.push(gap(8.0, 1.0)).push(hint(&["RB"], "", 14.0));
    }
    r = r.push(fill());
    if let Some(d) = a.picked() {
        let ms = a.stats.rtt_ms.map(|m| format!(" · {m} ms")).unwrap_or_default();
        r = r.push(one(t(format!("{}{ms}", d.name), 14.0, MUT)));
    }
    container(r).padding(pad(0.0, 22.0, 0.0, 22.0)).center_y(Length::Fixed(58.0)).width(Length::Fill).style(bx(SIDE, 0.0, None)).into()
}

fn page<'a>(a: &'a App, on: Option<usize>, body: E<'a, Msg>, left: Vec<E<'a, Msg>>, right: Vec<E<'a, Msg>>) -> E<'a, Msg> {
    container(column![top(a, on), hline(LINE), container(body).padding(pad(18.0, 22.0, 12.0, 22.0)).width(Length::Fill).height(Length::Fill), hints(left, right, 50.0, 22.0, 22.0, BG)]).width(Length::Fill).height(Length::Fill).style(bx(BG, 0.0, None)).into()
}

pub fn view(a: &App) -> E<'_, Msg> {
    match a.page {
        Page::Pcs => pcs(a),
        Page::Games => games(a),
        Page::Stream => stream(a),
        _ => crate::desk::view(a),
    }
}

fn pcs(a: &App) -> E<'_, Msg> {
    let body: E<'_, Msg> = match (&a.devices, a.picked()) {
        (Load::Ready(_), Some(d)) => {
            let p = a.power(d);
            let f = |i: usize| a.ring && a.focus == i;
            let last = a.last_played().map(|g| format!(" · last played {}", g.title)).unwrap_or_default();
            let w = a.want(!d.lan, false);
            let mut chips = Row::new().spacing(8.0).push(power_chip(p, 13.0));
            if p == Power::On {
                chips = chips.push(chip(if d.lan { "Home network" } else { "Direct" }, Ch::Plain, None, 13.0)).push(chip(&format!("{} · {} fps", prp::plan::size_words(w.width, w.height), w.fps), Ch::Plain, None, 13.0));
            }
            let mut c = Column::new().spacing(8.0).push(one(t7(d.name.clone(), 24.0, TX))).push(t(format!("{}{last}", what_it_is(a, d)), 14.0, MUT)).push(chips).push(gap(1.0, 4.0));
            if p == Power::On {
                c = c.push(row![
                    btn("Play", Some(G::Play), B::Primary, true, 16.0, f(0), Some(Msg::PlayLast)),
                    btn("Desktop", Some(G::Desktop), B::Normal, true, 16.0, f(1), Some(Msg::Play(What::Desktop, false))),
                    btn("Steam Big Picture", Some(G::Pad), B::Normal, true, 16.0, f(2), Some(Msg::Play(What::BigPicture, false))),
                ].spacing(10.0));
            } else if p == Power::Sleeping {
                c = c.push(btn("Wake", Some(G::Power), B::Primary, true, 16.0, f(0), Some(Msg::Wake(d.id.clone()))));
            }
            let card = container(row![console_box(130.0, 104.0, 12.0, crate::desk::power_color(p)), gap(20.0, 1.0), c.width(Length::Fill)].align_y(iced::Center)).padding(20.0).width(Length::Fill).style(bx(CARD, 14.0, None));
            let mut others = Column::new().spacing(8.0);
            for (i, o) in a.pcs().iter().enumerate().filter(|(_, o)| o.id != d.id) {
                let op = a.power(o);
                let line = match op {
                    Power::Sleeping => "Sleeping · Wake first".to_string(),
                    Power::On => what_it_is(a, o),
                    Power::Off => "Off at the wall, or not on the internet".into(),
                };
                others = others.push(click(srow(Some(ri(G::Pc, 38.0)), &o.name, Some(t(line, 13.5, MUT).into()), Some(power_chip(op, 12.5)), 15.5, CARD, pad(10.0, 16.0, 10.0, 16.0), f(3 + i.saturating_sub(1))), Some(Msg::Pick(o.id.clone()))));
            }
            if !a.me.is_empty() {
                others = others.push(srow(Some(ri(G::Pc, 38.0)), &a.me, Some(t("This device", 13.5, MUT).into()), Some(chip("You're on it", Ch::On, None, 12.5)), 15.5, CARD, pad(10.0, 16.0, 10.0, 16.0), false));
            }
            scrollable(column![card, gap(1.0, 14.0), others]).height(Length::Fill).into()
        }
        (Load::Failed(e), _) => t(e.clone(), 16.0, WARN).into(),
        (Load::Ready(_), None) => t("None of your PCs is on Tailscale yet.", 16.0, MUT).into(),
        _ => t("Looking for your PCs…", 16.0, MUT).into(),
    };
    page(a, Some(0), body, vec![hint(&["A"], "Play", 15.0), hint(&["X"], "Desktop", 15.0), hint(&["Y"], "Wake", 15.0)], vec![hint(&["B"], "Back", 15.0)])
}

fn games(a: &App) -> E<'_, Msg> {
    let Some(d) = a.picked() else { return pcs(a) };
    let all = a.games_of(&d.id);
    let week = prp::now().saturating_sub(7 * 86_400);
    let count = |s: &str| all.map(|l| l.iter().filter(|g| match s { "all" => true, "week" => g.last_played >= week, x => g.store == x }).count()).unwrap_or(0);
    let mut chips = Row::new().spacing(8.0);
    for (k, l) in [("all", "All"), ("steam", "Steam"), ("epic", "Epic"), ("gog", "GOG"), ("week", "Played this week")] {
        let label = if k == "all" { format!("{l} · {}", count(k)) } else { l.to_string() };
        if k != "all" && k != "week" && count(k) == 0 {
            continue;
        }
        chips = chips.push(click(chip(&label, if a.chip == k { Ch::On } else { Ch::Plain }, None, 13.5), Some(Msg::Chip(k.to_string()))));
    }
    let list = a.shown_games();
    let mut grid = Column::new().spacing(12.0);
    let mut r = Row::new().spacing(12.0);
    for (i, g) in list.iter().enumerate() {
        let tile = column![art(a, g, 284.0, 133.0, 10.0), one(t6(g.title.clone(), 14.5, TX)), one(t(g.store_name().to_string(), 12.5, MUT))].spacing(5.0).width(Length::Fixed(284.0));
        r = r.push(click(ring(a.ring && a.focus == i, 12.0, tile), Some(Msg::Play(What::Game(g.id.clone()), false))));
        if (i + 1) % 4 == 0 {
            grid = grid.push(r);
            r = Row::new().spacing(12.0);
        }
    }
    grid = grid.push(r);
    let body: E<'_, Msg> = match a.games.get(&d.id) {
        Some(Load::Failed(e)) => t(e.clone(), 15.0, WARN).into(),
        Some(Load::Ready(_)) => column![chips, gap(1.0, 12.0), scrollable(grid).height(Length::Fill)].into(),
        _ => t("Asking the PC for its games…", 15.0, MUT).into(),
    };
    page(a, Some(1), body, vec![hint(&["A"], "Play", 15.0), hint(&["X"], "Full quality", 15.0), hint(&["Y"], "Search", 15.0)], vec![hint(&["B"], "Back", 15.0)])
}

fn stream(a: &App) -> E<'_, Msg> {
    let pic: E<'_, Msg> = match a.frame.as_ref().or(a.still.as_ref()) {
        Some(h) => image(h.clone()).width(Length::Fill).height(Length::Fill).content_fit(iced::ContentFit::Contain).into(),
        None => Space::new().width(Length::Fill).height(Length::Fill).into(),
    };
    let mut layers: Vec<E<'_, Msg>> = vec![container(pic).width(Length::Fill).height(Length::Fill).style(bx(Color::BLACK, 0.0, None)).into()];
    let s = &a.stats;
    if a.stats_on {
        let line = format!("{} ms · {} {} · {} Mbps · {}", s.rtt_ms.unwrap_or(0), s.size(), s.fps, s.kbps / 1000, s.path().to_lowercase());
        layers.push(container(container(one(t(line, 13.0, TX))).padding(pad(6.0, 12.0, 6.0, 12.0)).style(bx(Color { a: 0.75, ..Color::BLACK }, 8.0, None))).padding(14.0).into());
    }
    if a.menu || a.shows("menu") {
        let c = a.conn.as_ref();
        let f = |i: usize| a.menu_focus == i;
        let head = column![one(t6(c.map(|c| format!("{} · {}", c.pc, c.game)).unwrap_or_default(), 17.0, TX)), one(t(format!("{} ms · {} {} · {} Mbps · {}", s.rtt_ms.unwrap_or(0), s.size(), s.fps, s.kbps / 1000, s.path().to_lowercase()), 13.5, MUT))].spacing(3.0);
        let q = seg(vec![("Auto".into(), a.prefs.quality == "auto", Msg::Quality("auto")), ("Sharper".into(), a.prefs.quality == "sharper", Msg::Quality("sharper")), ("Smoother".into(), a.prefs.quality == "smoother", Msg::Quality("smoother"))], 14.0, 6.0, 14.0, f(0));
        let row_ = |i: usize, g: G, l: &str, end: Option<E<'static, Msg>>, m: Msg| -> E<'_, Msg> { click(srow(Some(ri(g, 36.0)), l, None, end, 15.5, CARD, pad(9.0, 14.0, 9.0, 14.0), f(i)), Some(m)) };
        let panel = column![
            head,
            gap(1.0, 12.0),
            sec("Quality", 0.0),
            q,
            gap(1.0, 8.0),
            row_(1, G::Keyboard, "Keyboard", None, Msg::Keyboard),
            row_(2, G::Mouse, "Touch as a mouse", Some(toggle(a.touch_mouse, 0.9, false, None)), Msg::TouchToggle),
            row_(3, G::Stats, "Stats on screen", Some(toggle(a.stats_on, 0.9, false, None)), Msg::StatsToggle),
            click(srow(Some(ri(G::Power, 36.0)), "End (the game keeps running on the PC)", None, None, 15.5, Color::from_rgb8(0x3a, 0x1d, 0x1d), pad(9.0, 14.0, 9.0, 14.0), f(4)), Some(Msg::End)),
            vfill(),
            row![hint(&["A"], "Change", 14.0), fill(), hint(&["B"], "Back to the game", 14.0)],
            one(t("Hold Guide for this menu", 12.5, MUT)),
        ]
        .spacing(8.0);
        layers.push(container(container(panel).padding(20.0).width(Length::Fixed(420.0)).height(Length::Fill).style(bx(Color { a: 0.96, ..SIDE }, 0.0, None))).align_right(Length::Fill).height(Length::Fill).into());
    }
    stack(layers).width(Length::Fill).height(Length::Fill).into()
}
