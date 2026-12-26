//! The Store's top bar at every width (red flag 16; the owner's rule, Dec 3, 2026: every app fits every screen at any
//! scale). At 150 % on a 1280 x 800 screen its four tabs were piled on each other. Every text is measured, plan() gives
//! each thing in the bar its own width, and top_bar() draws exactly that, so nothing can lie on anything else:
//!   1. everything on one row, the search box taking what's left
//!   2. the search box as its icon (pressed, or Ctrl K: the box on a row of its own)
//!   3. the tabs on a full-width row of their own, the search box back beside the name when it fits, else its icon
//!   4. narrower still: no name, no "Library" word, and the tabs as one button that opens the four under it
//! LB and RB step through the tabs in every one of them.

use crate::look::{self, accent, click, f, tone, z, E};
use crate::one::{here_src, search_style, updates_count, Src, FIND_ID, M, TITLE2};
use crate::{App, Msg, Page};
use hearth_ui::ui::{self, t, tb, tm, G};
use hearth_ui::theme::WinBtn;
use hearth_ui::Pal;
use iced::font::Weight;
use iced::widget::text::Wrapping;
use iced::widget::{column, container, row, text_input, Column, Row, Space};
use iced::{Color, Length};

pub const TABS: [Src; 4] = [Src::All, Src::Hearth, Src::Flat, Src::Image];
const HINT: &str = "Search every store at once";

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum It {
    /// The Store's mark, with its name or without.
    Mark(bool),
    Tabs,
    /// The tabs as one button.
    Menu,
    /// One of the four under that button.
    Pick(usize),
    Search,
    FindIcon,
    Library(bool),
    Gear,
    Edit,
    Minimize,
    Maximize,
    Close,
    Gap,
}

/// How wide each thing must be for all of its text to show.
#[derive(Debug, Clone)]
pub struct Need {
    title: f32,
    tab: [f32; 4],
    menu: f32,
    hint: f32,
    key: f32,
    library: f32,
    badge: f32,
    edit: f32,
}

fn side() -> f32 { z(30.0) }
fn button() -> f32 { z(48.0) }
fn tab_gap() -> f32 { z(4.0) }
/// The frame round the tabs, both sides.
fn tabs_edge() -> f32 { 2.0 * z(6.0) + 2.0 }

impl Need {
    /// `wide(text, size, weight, title font)`: how wide a text is drawn.
    pub fn new(updates: usize, editing: bool, wide: &dyn Fn(&str, f32, Weight, bool) -> f32) -> Need {
        let tab = TABS.map(|s| wide(s.word(), f(18.0), Weight::Medium, false) + if s == Src::All { 0.0 } else { z(19.0) } + 2.0 * z(20.0));
        Need {
            title: wide("Hearth Store", f(24.0), Weight::Bold, true),
            menu: tab.iter().copied().fold(0.0, f32::max) + z(14.0) + wide("▾", f(18.0), Weight::Medium, false),
            tab,
            hint: wide(HINT, f(17.0), Weight::Normal, false) + z(16.0) + z(12.0) + 2.0 * z(18.0) + 4.0,
            key: z(12.0) + wide("Ctrl K", f(13.0), Weight::Normal, false) + 2.0 * z(8.0) + 2.0,
            library: wide("Library", f(18.0), Weight::Medium, false),
            badge: if updates == 0 { 0.0 } else { (wide(&updates.to_string(), f(13.0), Weight::Bold, false) + z(10.0)).max(z(26.0)) },
            edit: if editing { wide("EDITING", 12.0, Weight::Normal, false) + 22.0 } else { button() },
        }
    }

    fn measured(updates: usize, editing: bool) -> Need {
        Need::new(updates, editing, &|s, size, w, title| ui::text_width(s, size, if title { TITLE2 } else { ui::weight(w) }))
    }

    /// The narrowest `it` can be with nothing in it cut off.
    fn of(&self, it: It) -> f32 {
        match it {
            It::Mark(name) => z(44.0) + if name { z(14.0) + self.title } else { 0.0 },
            It::Tabs => self.tab.iter().sum::<f32>() + 3.0 * tab_gap() + tabs_edge(),
            It::Menu | It::Pick(_) => self.menu,
            It::Search => self.hint,
            It::Library(word) => 2.0 * z(10.0) + z(18.0) + if word { z(10.0) + self.library } else { 0.0 } + if self.badge > 0.0 { z(10.0) + self.badge } else { 0.0 },
            It::Edit => self.edit,
            It::FindIcon | It::Gear | It::Minimize | It::Maximize | It::Close => button(),
            It::Gap => 0.0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Plan {
    /// Row by row, each thing and its width.
    pub rows: Vec<Vec<(It, f32)>>,
    pub tab: [f32; 4],
}

impl Plan {
    pub fn has(&self, it: It) -> bool {
        self.rows.iter().flatten().any(|(x, _)| *x == it)
    }
}

/// Where everything goes in a bar `width` wide.
pub fn plan(width: f32, n: &Need, menu_open: bool, find_open: bool) -> Plan {
    let avail = (width - 2.0 * side()).max(0.0);
    let g = |w: f32| (It::Gap, z(w));
    let need = |it: It| (it, n.of(it));
    // the first row; `tabs`: they're on it too; what's left over goes to the search box, else to the space before Library
    let first = |name: bool, tabs: bool, search: bool, word: bool| -> (Vec<(It, f32)>, f32) {
        let mut r = vec![need(It::Mark(name)), g(18.0)];
        if tabs {
            r.extend([need(It::Tabs), g(26.0)]);
        }
        let grows = if search { r.push(need(It::Search)); r.len() - 1 } else { r.push((It::Gap, 0.0)); r.push(need(It::FindIcon)); r.len() - 2 };
        r.extend([g(24.0), need(It::Library(word)), g(20.0), need(It::Gear), need(It::Edit), g(20.0), need(It::Minimize), need(It::Maximize), need(It::Close)]);
        let left = avail - r.iter().map(|(_, w)| w).sum::<f32>();
        r[grows].1 += left.max(0.0);
        (r, left)
    };
    let mut tab = n.tab;
    let ways = [(true, true, true, true), (true, true, false, true), (true, false, true, true), (true, false, false, true), (false, false, false, true), (false, false, false, false)];
    let (name, tabs, search, word) = ways.into_iter().find(|(a, b, c, d)| first(*a, *b, *c, *d).1 >= 0.0).unwrap_or(ways[5]);
    let mut rows = vec![first(name, tabs, search, word).0];
    if !tabs {
        let spare = avail - n.of(It::Tabs);
        if spare >= 0.0 {
            tab = tab.map(|w| w + spare / 4.0);
            rows.push(vec![(It::Tabs, avail)]);
        } else {
            rows.push(vec![(It::Menu, avail)]);
            if menu_open {
                rows.extend((0..TABS.len()).map(|i| vec![(It::Pick(i), avail)]));
            }
        }
    }
    if find_open && !search {
        rows.push(vec![(It::Search, avail)]);
    }
    Plan { rows, tab }
}

fn tab_label<'a>(a: &App, s: Src, on: bool) -> Row<'a, Msg> {
    let tn = tone(&a.p);
    let mut lab = Row::new().spacing(z(9.0)).align_y(iced::Center);
    if s != Src::All {
        lab = lab.push(container(Space::new()).width(Length::Fixed(z(10.0))).height(Length::Fixed(z(10.0))).style(look::bx(s.colour(), z(5.0), None)));
    }
    lab.push(tm(s.word(), f(18.0), if on { tn.text } else { Pal::mix(tn.text, tn.muted, 0.35) }).wrapping(Wrapping::None))
}

fn thing<'a>(a: &'a App, it: It, w: f32, pl: &Plan, n: &Need) -> E<'a, Msg> {
    let p = a.p;
    let tn = tone(&p);
    let here = here_src(a);
    let square = |g: G, c: Color, size: f32, m: Msg| -> E<'a, Msg> { click(container(ui::glyph(g, c, size, 1.6)).center_x(Length::Fixed(button())).center_y(Length::Fixed(button())), Some(m)) };
    let boxed = || look::bx(Pal::a(Color::WHITE, 0.03), z(14.0), Some((tn.line, 1.0)));
    match it {
        It::Mark(name) => {
            let mut r = row![look::mark(z(44.0))].spacing(z(14.0)).align_y(iced::Center);
            if name {
                r = r.push(tb("Hearth Store", f(24.0), tn.text).font(TITLE2).wrapping(Wrapping::None));
            }
            r.into()
        }
        It::Tabs => {
            let mut sw = Row::new().spacing(tab_gap()).align_y(iced::Center);
            for (s, w) in TABS.into_iter().zip(pl.tab) {
                let on = s == here;
                let under = container(Space::new()).width(Length::Fill).height(Length::Fixed(2.0)).style(look::bx(if on { s.colour() } else { Color::TRANSPARENT }, 1.0, None));
                let lab = container(tab_label(a, s, on)).center_x(Length::Fill).padding(look::pad(z(10.0), 0.0, z(8.0), 0.0));
                let item = container(column![lab, under]).width(Length::Fixed(w)).style(look::bx(if on { Pal::a(Color::WHITE, 0.07) } else { Color::TRANSPARENT }, z(10.0), None));
                sw = sw.push(click(item, Some(Msg::One(M::Src(s)))));
            }
            container(sw).padding(z(6.0) + 1.0).style(boxed()).into()
        }
        It::Menu => {
            let r = row![tab_label(a, here, true), Space::new().width(Length::Fill), tm(if a.one.src_open { "▴" } else { "▾" }, f(18.0), tn.muted)].align_y(iced::Center);
            click(container(r).padding(look::pad(z(12.0), z(20.0), z(12.0), z(20.0))).width(Length::Fill).style(boxed()), Some(Msg::One(M::SrcMenu)))
        }
        It::Pick(i) => {
            let on = TABS[i] == here;
            click(container(tab_label(a, TABS[i], on)).padding(look::pad(z(12.0), z(20.0), z(12.0), z(20.0))).width(Length::Fill).style(look::bx(Pal::a(Color::WHITE, if on { 0.07 } else { 0.03 }), z(10.0), None)), Some(Msg::One(M::Src(TABS[i]))))
        }
        It::Search => {
            let field = text_input(HINT, &a.one.find).id(FIND_ID).on_input(|s| Msg::One(M::Find(s))).on_submit(Msg::One(M::FindGo)).size(f(17.0)).padding(0.0).style(search_style(p, accent()));
            let mut r = row![ui::glyph(G::Search, tn.muted, z(16.0), 1.6), field.width(Length::Fill)].spacing(z(12.0)).align_y(iced::Center);
            if w >= n.hint + n.key {
                r = r.push(container(t("Ctrl K", f(13.0), tn.muted).wrapping(Wrapping::None)).padding(look::pad(1.0, z(8.0), 1.0, z(8.0))).style(look::bx(Color::TRANSPARENT, 4.0, Some((Pal::mix(tn.line, tn.text, 0.12), 1.0)))));
            }
            container(r).padding(look::pad(z(13.0), z(18.0), z(13.0), z(18.0))).width(Length::Fill).style(ui::surface(p, Pal::a(Color::WHITE, 0.04), z(12.0), Some((tn.line, 1.0)))).into()
        }
        It::FindIcon => square(G::Search, if a.one.find_open { accent() } else { tn.text }, z(18.0), Msg::One(M::FindOpen)),
        It::Library(word) => {
            let ups = updates_count(a);
            let mut lib = Row::new().spacing(z(10.0)).align_y(iced::Center).push(ui::glyph(G::List, tn.text, z(18.0), 1.6));
            if word {
                lib = lib.push(tm("Library", f(18.0), tn.text).wrapping(Wrapping::None));
            }
            if ups > 0 {
                lib = lib.push(container(tb(ups.to_string(), f(13.0), look::ink()).wrapping(Wrapping::None)).center_x(Length::Fixed(n.badge)).center_y(Length::Fixed(z(26.0))).style(look::bx(accent(), z(13.0), None)));
            }
            click(container(lib).padding(look::pad(z(8.0), z(10.0), z(8.0), z(10.0))), Some(Msg::One(M::Library)))
        }
        It::Gear => square(G::Gear, tn.text, z(18.0), Msg::Go(Page::Settings)),
        It::Edit if editing(a) => hearth_ui::describe::editing::<Msg>(&p),
        It::Edit => square(G::Pencil, tn.muted, z(16.0), Msg::EditAt("front", None)),
        // the window's buttons as the desktop you picked draws them (theme::os)
        It::Minimize => ui::frame_button(&p, WinBtn::Minimize, Msg::Minimize, button()).unwrap_or_else(|| square(G::Minimize, tn.muted, 10.0, Msg::Minimize)),
        It::Maximize => ui::frame_button(&p, WinBtn::Maximize, Msg::Maximize, button()).unwrap_or_else(|| square(G::Maximize, tn.muted, 10.0, Msg::Maximize)),
        It::Close => ui::frame_button(&p, WinBtn::Close, Msg::Close, button()).unwrap_or_else(|| square(G::Close, tn.muted, 10.0, Msg::Close)),
        It::Gap => Space::new().into(),
    }
}

fn editing(a: &App) -> bool {
    a.describe.open || a.describe.studio_editing()
}

pub fn top_bar<'a>(a: &'a App) -> E<'a, Msg> {
    ui::by_width(move |width| {
        let n = Need::measured(updates_count(a), editing(a));
        let pl = plan(width, &n, a.one.src_open, a.one.find_open);
        a.one.find_icon.set(pl.has(It::FindIcon));
        let mut c = Column::new().spacing(z(10.0));
        for r in &pl.rows {
            let mut line = Row::new().align_y(iced::Center);
            for (it, w) in r {
                line = line.push(container(thing(a, *it, *w, &pl, &n)).width(Length::Fixed(*w)));
            }
            c = c.push(line);
        }
        // the whole band moves the window (its empty parts: the gaps and around the controls), not only the name
        let band = container(c).padding(look::pad(z(16.0), side(), z(16.0), side())).width(Length::Fill);
        ui::drag_band(band, Msg::Drag, Msg::Maximize)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The texts as really drawn (Hearth's fonts), times Settings › Accessibility › Text size.
    fn need(ups: usize, editing: bool, text: f32) -> Need {
        iced::advanced::graphics::text::font_system().write().unwrap().load_font(std::borrow::Cow::Borrowed(crate::one::FONT_B));
        Need::new(ups, editing, &|s, size, w, title| ui::text_width(s, size * text, if title { TITLE2 } else { ui::weight(w) }))
    }

    /// Every thing's box on a row: they follow each other, inside the bar, none narrower than what's in it.
    fn check(width: f32, n: &Need, menu_open: bool, find_open: bool) -> Plan {
        let pl = plan(width, n, menu_open, find_open);
        let what = format!("{width} wide, menu {menu_open}, find {find_open}: {pl:?}");
        for r in &pl.rows {
            let mut x = side();
            for (it, w) in r {
                assert!(*w + 0.01 >= n.of(*it), "{it:?} is cut off or over the next one: {what}");
                x += w;
            }
            assert!(x <= width - side() + 0.1, "a row runs over the edge: {what}");
        }
        if pl.has(It::Tabs) {
            let all = pl.tab.iter().sum::<f32>() + 3.0 * tab_gap() + tabs_edge();
            let room = pl.rows.iter().flatten().find(|(i, _)| *i == It::Tabs).unwrap().1;
            assert!(all <= room + 0.1, "the tabs are wider than their frame: {what}");
            assert!(pl.tab.iter().zip(n.tab).all(|(w, need)| *w + 0.01 >= need), "a tab is cut off: {what}");
        } else {
            assert!(pl.has(It::Menu), "no way to the tabs: {what}");
            assert!(!menu_open || (0..4).all(|i| pl.has(It::Pick(i))), "a tab is missing: {what}");
        }
        for it in [It::Gear, It::Edit, It::Minimize, It::Maximize, It::Close] {
            assert!(pl.rows[0].iter().any(|(i, _)| *i == it), "{it:?} is gone: {what}");
        }
        assert!(pl.has(It::Library(true)) || pl.has(It::Library(false)), "Library is gone: {what}");
        assert!(pl.has(It::Search) || pl.has(It::FindIcon), "no search: {what}");
        assert!(!find_open || pl.has(It::Search), "the search box didn't open: {what}");
        pl
    }

    #[test]
    fn the_texts_are_measured() {
        let n = need(0, false, 1.0);
        assert!(n.title > 40.0 && n.library > 20.0 && n.hint > 100.0, "{n:?}");
        assert!(n.tab[3] > n.tab[1], "AppImage is longer than Hearth: {n:?}");
        assert!(need(0, false, 1.5).title > n.title * 1.3);
    }

    /// 1280 x 800 and 1280 x 720 screens at 100, 125, 150 and 200 %, at every text size, with and without updates.
    #[test]
    fn the_bar_fits_at_every_scale() {
        for px in [1280.0f32, 1366.0, 1920.0] {
            for scale in [1.0f32, 1.25, 1.5, 2.0] {
                for text in [1.0f32, 1.15, 1.3, 1.5] {
                    for (ups, editing) in [(0, false), (7, false), (128, true)] {
                        let n = need(ups, editing, text);
                        for (menu, find) in [(false, false), (true, false), (false, true), (true, true)] {
                            check(px / scale, &n, menu, find);
                        }
                    }
                }
            }
        }
        let n = need(1, false, 1.0);
        assert_eq!(check(1280.0, &n, false, false).rows.len(), 1, "one row at 100 %");
        assert!(check(1280.0, &n, false, false).has(It::Search));
        assert_eq!(check(640.0, &n, false, false).rows.len(), 2, "the tabs on their own row at 200 %");
        assert!(check(640.0, &n, false, false).has(It::Tabs));
    }

    #[test]
    fn no_width_in_between_breaks_it() {
        for (ups, text) in [(0, 1.0), (12, 1.5)] {
            let n = need(ups, false, text);
            for w in 400..1700 {
                check(w as f32, &n, true, true);
            }
        }
    }
}
