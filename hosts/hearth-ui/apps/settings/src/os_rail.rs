//! Hearth Settings dressed as the desktop you picked (theme::os; docs/mockups/whole-themes/mac-2-settings, gnome-2-settings,
//! kde-2-settings): that desktop's own list on the left and its own top. The pages are the same ones, and every one of
//! Settings' sections is in the list too ("All settings"), so nothing is harder to find and the controller's section
//! buttons work as before. Hearth's look and the Windows 11 style keep frame.rs's own list.

use crate::frame::cat_glyph;
use crate::registry::{self, CATEGORIES};
use crate::widgets::*;
use crate::{App, Msg};
use hearth_ui::theme::{self, Os};
use hearth_ui::ui::{self, glyph, t1, tb, G};
use hearth_ui::Pal;
use iced::widget::{container, mouse_area, row, Column, Row, Space};
use iced::{mouse, Color, Element, Length, Padding};

pub const WIDTH: f32 = 262.0;

enum L {
    /// A heading ("" is only a line)
    Head(&'static str),
    /// A page: its id, its name there, its picture, its square's color (the Mac style)
    Go(&'static str, &'static str, G, u32),
}
use L::{Go, Head};

const BLUE: u32 = 0x4f9ff0;
const TEAL: u32 = 0x45c2aa;
const RED: u32 = 0xee6a7c;
const INDIGO: u32 = 0x7c8cf5;
const DARK: u32 = 0x3b3840;
const SKY: u32 = 0x5bb5e0;
const GREEN: u32 = 0x7ac065;
const VIOLET: u32 = 0x9a7bf0;
const SLATE: u32 = 0x9aa7b4;

const MAC: &[L] = &[
    Go("wifi", "Wi-Fi", G::Wifi, BLUE),
    Go("bluetooth", "Bluetooth", G::Bt, BLUE),
    Go("devices", "Your devices", G::Link, TEAL),
    Go("notifications", "Notifications", G::Bell, RED),
    Go("sound", "Sound", G::Sound, RED),
    Go("quick", "Focus", G::Moon, INDIGO),
    Go("appearance", "Appearance", G::Palette, DARK),
    Go("bar-dock", "Desktop and dock", G::Display, DARK),
    Go("display", "Displays", G::Display, BLUE),
    Go("wallpaper-more", "Wallpaper", G::Picture, SKY),
    Go("power", "Battery", G::Power, GREEN),
    Go("signin", "Lock screen", G::Lock, DARK),
    Go("game-mode", "Game Mode", G::Pad, VIOLET),
];
const GNOME: &[L] = &[
    Go("wifi", "Wi-Fi", G::Wifi, 0),
    Go("net-details", "Network", G::Link, 0),
    Go("bluetooth", "Bluetooth", G::Bt, 0),
    Head(""),
    Go("display", "Displays", G::Display, 0),
    Go("sound", "Sound", G::Sound, 0),
    Head(""),
    Go("appearance", "Appearance", G::Picture, 0),
    Go("notifications", "Notifications", G::Bell, 0),
    Go("search", "Search", G::Search, 0),
    Go("windows", "Multitasking", G::Display, 0),
    Head(""),
    Go("game-mode", "Game Mode", G::Pad, 0),
    Go("keyboard", "Keyboard", G::Keyboard, 0),
    Go("users", "Users", G::User, 0),
];
const PLASMA: &[L] = &[
    Head("Input and output"),
    Go("mouse", "Mouse and touchpad", G::Mouse, 0),
    Go("keyboard", "Keyboard", G::Keyboard, 0),
    Go("sound", "Sound", G::Sound, 0),
    Go("display", "Display", G::Display, 0),
    Head("Connected devices"),
    Go("bluetooth", "Bluetooth", G::Bt, 0),
    Go("printers", "Printers", G::Doc, 0),
    Go("link", "Hearth Link", G::Link, 0),
    Head("Appearance and style"),
    Go("wallpaper-more", "Wallpaper", G::Picture, 0),
    Go("themes", "Colors and themes", G::Palette, 0),
    Go("fonts", "Text and fonts", G::Pencil, 0),
    Head("Apps and windows"),
    Go("windows", "Window management", G::Display, 0),
    Go("notifications", "Notifications", G::Bell, 0),
    Head("Hearth"),
    Go("game-mode", "Game Mode", G::Pad, 0),
    Go("hs-overview", "Home server", G::Server, 0),
];

fn of(os: Os) -> Option<&'static [L]> {
    match os {
        Os::Mac => Some(MAC),
        Os::Gnome => Some(GNOME),
        Os::Plasma => Some(PLASMA),
        Os::Hearth | Os::Windows => None,
    }
}
fn rgb(v: u32) -> Color {
    Color::from_rgb8((v >> 16) as u8, (v >> 8) as u8, v as u8)
}
/// A section's square in the Mac style.
fn tint(i: usize) -> u32 {
    [SLATE, BLUE, RED, TEAL, VIOLET, INDIGO, SKY, GREEN][i % 8]
}
/// The page that's lit: the list's own when it's that page, else none of them (the section below is).
fn lit(l: &[L], page: &str) -> Option<usize> {
    l.iter().position(|x| matches!(x, Go(id, ..) if *id == page))
}

fn line<'a>(p: &Pal, os: Os, rail_bg: Color, label: String, g: G, sq: u32, on: bool, ring: bool, msg: Msg) -> Element<'a, Msg> {
    let ink = if on && os == Os::Mac { p.ink } else { p.text };
    let pic: Element<'a, Msg> = if os == Os::Mac {
        container(glyph(g, Color::WHITE, 13.0, 2.0)).center_x(Length::Fixed(22.0)).center_y(Length::Fixed(22.0)).style(ui::boxed(rgb(sq), 6.0, None)).into()
    } else {
        glyph(g, if os == Os::Plasma { Pal::mix(p.text, p.accent, 0.35) } else { p.text }, 16.0, 1.8)
    };
    let bg = match (on, os) {
        (false, _) => Color::TRANSPARENT,
        (_, Os::Mac) => p.accent,
        (_, Os::Plasma) => Pal::mix(rail_bg, p.accent, 0.55),
        _ => Pal::mix(rail_bg, p.text, 0.12),
    };
    let r = row![pic, t1(label, 14.0, ink)].spacing(if os == Os::Mac { 10.0 } else { 14.0 }).align_y(iced::Center);
    mouse_area(container(r).padding(Padding { top: 5.0, right: 10.0, bottom: 5.0, left: if os == Os::Mac { 8.0 } else { 12.0 } }).width(Length::Fill).style(row_style(*p, bg, p.r(if os == Os::Plasma { 4.0 } else { 8.0 }), on && ring)))
        .on_press(msg)
        .interaction(mouse::Interaction::Pointer)
        .into()
}

/// The list on the left; None: frame.rs's own.
pub fn list<'a>(a: &App, rail_bg: Color, ring: bool) -> Option<Column<'a, Msg>> {
    let os = theme::os();
    let l = of(os)?;
    let p = a.sh.p;
    let here = if a.query.is_empty() { lit(l, a.page) } else { None };
    let head = |s: &'static str| -> Element<'a, Msg> {
        if s.is_empty() {
            return container(ui::hline(Pal::a(p.text, 0.1))).padding(Padding { top: 6.0, right: 4.0, bottom: 6.0, left: 4.0 }).into();
        }
        container(t1(s, 12.0, p.muted)).padding(Padding { top: 10.0, right: 0.0, bottom: 3.0, left: 8.0 }).into()
    };
    let mut c = Column::new().spacing(2.0);
    for (i, x) in l.iter().enumerate() {
        c = c.push(match x {
            Head(s) => head(s),
            Go(id, name, g, sq) => line(&p, os, rail_bg, name.to_string(), *g, *sq, here == Some(i), ring, Msg::Go(id)),
        });
    }
    c = c.push(head("All settings"));
    for (i, (id, name, _)) in CATEGORIES.iter().enumerate() {
        let on = here.is_none() && i == a.cat && a.query.is_empty();
        c = c.push(line(&p, os, rail_bg, name.to_string(), cat_glyph(id), tint(i), on, ring, Msg::Cat(i)));
    }
    Some(c)
}

fn page_name(a: &App) -> String {
    if !a.query.is_empty() {
        return "Search".into();
    }
    if let Some(l) = of(theme::os()) {
        if let Some(Go(_, name, ..)) = lit(l, a.page).and_then(|i| l.get(i)) {
            return name.to_string();
        }
    }
    match registry::page(a.page) {
        Some(x) => x.label.to_string(),
        None => CATEGORIES.get(a.cat).map(|c| c.1.to_string()).unwrap_or_else(|| "Settings".into()),
    }
}

/// The page's name over it (Plasma; the Mac style and GNOME have it in the window's top: `bar`). None: the usual one.
pub fn title<'a>(a: &App) -> Option<Element<'a, Msg>> {
    match theme::os() {
        Os::Hearth | Os::Windows => None,
        _ => Some(tb(page_name(a), 23.0, a.sh.p.text).into()),
    }
}

/// The window's top: over the list in its color, over the page in the page's, with that desktop's buttons. None: the
/// usual title bar (and when Describe it moved the bar's pieces or changed the buttons).
pub fn bar<'a>(a: &'a App, rail_bg: Color) -> Option<Element<'a, Msg>> {
    let os = theme::os();
    if !matches!(os, Os::Mac | Os::Gnome) || a.describe.zone("titlebar").is_some() || !a.describe.knob("winbuttons").is_empty() {
        return None;
    }
    let p = a.sh.p;
    const H: f32 = 44.0;
    let (left, right) = ui::frame_buttons(&p, Some(Msg::Minimize), Msg::Maximize, Msg::Close, H, Space::new().into());
    let name = page_name(a);
    let over_list: Element<'a, Msg> = if os == Os::Mac { left } else { container(tb("Settings", 14.0, p.text)).center_x(Length::Fill).into() };
    let over_list = container(over_list).width(Length::Fixed(WIDTH)).height(Length::Fixed(H)).center_y(Length::Fixed(H)).style(ui::boxed(p.glass_surface(rail_bg, p.text), 0.0, None));
    let mut page = Row::new().align_y(iced::Center).height(Length::Fixed(H)).width(Length::Fill);
    if os == Os::Mac {
        let back = container(ui::t("‹", 22.0, p.muted)).padding(Padding { top: 0.0, right: 12.0, bottom: 4.0, left: 22.0 });
        page = page.push(mouse_area(back).on_press(Msg::Back).interaction(mouse::Interaction::Pointer)).push(tb(name, 15.0, p.text)).push(Space::new().width(Length::Fill));
    } else {
        page = page.push(container(tb(name, 14.0, p.text)).center_x(Length::Fill));
    }
    let r = row![over_list, page.push(right)].align_y(iced::Center);
    let r = mouse_area(container(r).width(Length::Fill).height(Length::Fixed(H))).on_right_press(Msg::Describe(hearth_ui::describe::DMsg::Open));
    Some(ui::drag_band(r, Msg::Drag, Msg::Maximize))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_opens_a_page_that_is_there() {
        for l in [MAC, GNOME, PLASMA] {
            let mut n = 0;
            for x in l {
                if let Go(id, name, ..) = x {
                    assert!(registry::page(id).is_some(), "{name} opens {id}, which isn't a page");
                    n += 1;
                }
            }
            assert!(n >= 12);
        }
        assert_eq!(lit(MAC, "bar-dock"), Some(7));
        assert_eq!(lit(MAC, "about"), None);
    }
}
