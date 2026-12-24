//! The ROG Ally's Game Mode pages (boards g1, g2 and g3, 1280 × 800): the top bar with LB PCs / Games / Settings RB and
//! the PC with its round trip, the PC's card with Play, Desktop and Steam Big Picture and your other PCs under it, the
//! games grid with its store chips, and the quick menu over the stream (hold Guide). Connecting, Settings and Can't reach
//! are the desktop's pages, full screen.

use crate::desk::{pc_box, pc_kind, power_chip, tile};
use crate::look::*;
use crate::{App, Load, Msg, Page, Power};
use iced::widget::{column, container, image, row, scrollable, stack, Column, Row, Space};
use iced::{Color, Length};
use prp::stream::What;

fn top<'a>(a: &'a App, on: Option<usize>) -> E<'a, Msg> {
    let mut r = Row::new().align_y(iced::Center).push(app_icon(36.0, 22.0, 9.0)).push(gap(12.0, 1.0)).push(one(t6("PC Remote Play", 20.0, TX))).push(gap(36.0, 1.0));
    if let Some(on) = on {
        r = r.push(hint(&["LB"], "", 14.0)).push(gap(8.0, 1.0));
        for (i, (l, p)) in [("PCs", Page::Pcs), ("Games", Page::Games), ("Settings", Page::Settings)].iter().enumerate() {
            let lit = i == on;
            let label = container(one(t(l.to_string(), 17.0, if lit { TX } else { SOFT }))).padding(pad(5.0, 14.0, 5.0, 14.0)).style(bx(if lit { CARD2 } else { Color::TRANSPARENT }, 8.0, None));
            let under: E<'a, Msg> = container(Space::new()).width(Length::Fill).height(Length::Fixed(3.0)).style(bx(if lit { ACC } else { Color::TRANSPARENT }, 2.0, None)).into();
            r = r.push(click(column![label, under].width(Length::Shrink), Some(Msg::Go(*p))));
        }
        r = r.push(gap(8.0, 1.0)).push(hint(&["RB"], "", 14.0));
    }
    r = r.push(fill());
    if let Some(d) = a.picked() {
        let ms = a.stats.rtt_ms.or(a.rtt.get(&d.id).copied()).map(|m| format!(" · {m} ms")).unwrap_or_default();
        r = r.push(one(t(format!("{}{ms}", d.name), 16.0, MUT)));
    }
    container(r).padding(pad(0.0, 26.0, 0.0, 26.0)).center_y(Length::Fixed(64.0)).width(Length::Fill).style(bx(SIDE, 0.0, None)).into()
}

fn page<'a>(a: &'a App, on: Option<usize>, body: E<'a, Msg>, left: Vec<E<'a, Msg>>, right: Vec<E<'a, Msg>>) -> E<'a, Msg> {
    let body = hearth_ui::motion::rise(body, a.motion.get("page", 1.0));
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
            let gpu = a.remote.get(&d.id).map(|r| r.gpu.clone()).unwrap_or_default();
            let w = a.want(!d.lan, false);
            let mut chips = Row::new().spacing(8.0).align_y(iced::Center).push(power_chip(p, 14.0));
            if p == Power::On {
                let path = if d.lan { "Home network" } else { "Direct" };
                let ms = match a.rtt.get(&d.id) { Some(ms) => format!("{path} · {ms} ms"), None => path.to_string() };
                chips = chips.push(chip(&ms, Ch::Plain, None, 14.0)).push(chip(&format!("{} · {} fps", prp::plan::size_words(w.width, w.height), w.fps), Ch::On, None, 14.0));
            }
            let mut c = Column::new().spacing(9.0).push(one(t7(d.name.clone(), 30.0, TX))).push(t(format!("{}{last}", pc_kind(&gpu)), 16.0, MUT)).push(chips).push(gap(1.0, 4.0));
            if p == Power::On {
                c = c.push(row![
                    btn("Play", None, B::Primary, true, 18.0, false, Some(Msg::PlayLast)),
                    btn("Desktop", None, B::Normal, true, 18.0, f(1), Some(Msg::Play(What::Desktop, false))),
                    btn("Steam Big Picture", None, B::Normal, true, 18.0, f(2), Some(Msg::Play(What::BigPicture, false))),
                ].spacing(12.0));
            } else if p == Power::Sleeping {
                c = c.push(btn("Wake", Some(G::Power), B::Primary, true, 18.0, false, Some(Msg::Wake(d.id.clone()))));
            }
            let card = ring0(f(0), 16.0, CARD, container(row![pc_box(110.0), gap(26.0, 1.0), c.width(Length::Fill)].align_y(iced::Center)).padding(24.0).width(Length::Fill)).width(Length::Fill);
            let mut others = Column::new().spacing(12.0);
            for (i, o) in a.pcs().iter().enumerate().filter(|(_, o)| o.id != d.id) {
                let op = a.power(o);
                let ogpu = a.remote.get(&o.id).map(|r| r.gpu.clone()).unwrap_or_default();
                let line = match op {
                    Power::Sleeping => "Sleeping · Wake first".to_string(),
                    Power::On => if ogpu.is_empty() { "On".to_string() } else { format!("On · {ogpu}") },
                    Power::Off => "Off at the wall, or not on the internet".into(),
                };
                others = others.push(click(ring0(f(3 + i.saturating_sub(1)), 14.0, CARD, srow(Some(ri(G::Pc, 40.0)), &o.name, Some(t(line, 16.0, MUT).into()), Some(power_chip(op, 14.0)), 20.0, Color::TRANSPARENT, pad(14.0, 18.0, 14.0, 18.0), false)), Some(Msg::Pick(o.id.clone()))));
            }
            let mut list = column![card, gap(1.0, 14.0), others];
            if let Some(tv) = crate::desk::tv_section(a, 16.0) {
                list = list.push(gap(1.0, 14.0)).push(tv);
            }
            scrollable(list).height(Length::Fill).into()
        }
        (Load::Failed(e), _) => t(e.clone(), 16.0, WARN).into(),
        (Load::Ready(_), None) => t("None of your PCs is paired with this device yet.", 16.0, MUT).into(),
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
        chips = chips.push(click(chip(&label, if a.chip == k { Ch::On } else { Ch::Plain }, None, 14.5), Some(Msg::Chip(k.to_string()))));
    }
    let list = a.shown_games();
    let mut grid = Column::new().spacing(12.0);
    let mut r = Row::new().spacing(12.0);
    for (i, g) in list.iter().enumerate() {
        let line = format!("{} · {}", g.store_name(), if g.last_played > 0 { format!("played {}", prp::ago(g.last_played, prp::now())) } else { "new".into() });
        r = r.push(click(tile(a, g, 298.0, 150.0, a.ring && a.focus == i, line), Some(Msg::Play(What::Game(g.id.clone()), false))));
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
    let pic: E<'_, Msg> = match (&a.video, a.frame.as_ref().or(a.still.as_ref())) {
        (Some(v), _) => crate::video::widget(v.clone()),
        (None, Some(h)) => image(h.clone()).width(Length::Fill).height(Length::Fill).content_fit(iced::ContentFit::Contain).into(),
        (None, None) => Space::new().width(Length::Fill).height(Length::Fill).into(),
    };
    let s = &a.stats;
    // The latency end to end when it's measured (Hearth Stream), and the round trip.
    let lat = s.lat.total().map(|t| format!("{} ms latency · ", prp::stream::ms_words(t))).unwrap_or_default();
    let info = format!("{lat}{} ms round trip · {} {} · {} Mbps · {}", s.rtt_ms.unwrap_or(0), s.size(), s.fps, s.kbps / 1000, s.path().to_lowercase());
    let picture: E<'_, Msg> = container(pic).width(Length::Fill).height(Length::Fill).style(bx(Color::BLACK, 0.0, None)).into();
    let mut layers: Vec<E<'_, Msg>> = vec![crate::desk::over_picture(picture, a.mouse_on && !a.menu && !a.bar_asked)];
    if a.stats_on && !a.menu {
        let mut lines = column![one(t(info.clone(), 14.0, TX))].spacing(3.0);
        if let Some(st) = s.lat.stages() {
            lines = lines.push(one(t(st, 12.5, MUT)));
        }
        layers.push(container(container(lines).padding(pad(6.0, 12.0, 6.0, 12.0)).style(bx(Color { a: 0.75, ..Color::BLACK }, 8.0, None))).padding(14.0).into());
    }
    if !(a.menu || a.shows("menu")) {
        return stack(layers).width(Length::Fill).height(Length::Fill).into();
    }
    // The quick menu (hold Guide): the picture on the left, the menu on the right, the hints along the bottom.
    let c = a.conn.as_ref();
    let f = |i: usize| a.menu_focus == i;
    let head = column![one(t6(c.map(|c| format!("{} · {}", c.pc, c.game)).unwrap_or_default(), 22.0, TX)), one(t(info, 15.5, MUT))].spacing(4.0);
    let q = seg(vec![("Auto".into(), a.prefs.quality == "auto", Msg::Quality("auto")), ("Sharper".into(), a.prefs.quality == "sharper", Msg::Quality("sharper")), ("Smoother".into(), a.prefs.quality == "smoother", Msg::Quality("smoother")), ("Low signal".into(), a.prefs.quality == "low", Msg::Quality("low"))], 15.0, 6.0, 14.0, false);
    let item = |i: usize, g: G, l: &str, end: Option<E<'static, Msg>>, bg: Color, m: Option<Msg>| -> E<'static, Msg> {
        let r = row![container(glyph(g, SOFT, 20.0)).center_x(Length::Fixed(40.0)), one(t(l.to_string(), 19.0, TX)), fill()].spacing(14.0).align_y(iced::Center);
        let r = match end { Some(e) => r.push(e), None => r };
        click(ring0(f(i), 12.0, bg, container(r).padding(pad(14.0, 18.0, 14.0, 14.0)).width(Length::Fill)).width(Length::Fill), m)
    };
    let panel = column![
        head,
        gap(1.0, 8.0),
        item(0, G::Arrows, "Quality", Some(q), CARD, None),
        item(1, G::Keyboard, "Keyboard", None, CARD, Some(Msg::Keyboard)),
        item(2, G::Mouse, "Touch as a mouse", Some(toggle(a.touch_mouse, 1.0, false, None)), CARD, Some(Msg::TouchToggle)),
        item(3, G::Stats, "Stats on screen", Some(toggle(a.stats_on, 1.0, false, None)), CARD, Some(Msg::StatsToggle)),
        item(4, G::Exit, "End (the game keeps running on the PC)", None, Color::from_rgb8(0x3a, 0x1d, 0x1d), Some(Msg::End)),
    ]
    .spacing(10.0);
    let side = container(panel).padding(pad(22.0, 24.0, 22.0, 24.0)).width(Length::Fixed(520.0)).height(Length::Fill).style(bx(Color { a: 0.97, ..SIDE }, 0.0, None));
    layers.push(container(side).align_right(Length::Fill).height(Length::Fill).into());
    let body: E<'_, Msg> = stack(layers).width(Length::Fill).height(Length::Fill).into();
    let guide = row![one(t("Hold", 16.0, SOFT)), gap(8.0, 1.0), hint(&["Guide"], "", 14.0), one(t("for this menu", 16.0, SOFT))].align_y(iced::Center);
    column![body, hints(vec![hint(&["A"], "Change", 15.0), hint(&["B"], "Back to the game", 15.0)], vec![guide.into()], 56.0, 22.0, 22.0, BG)].into()
}
