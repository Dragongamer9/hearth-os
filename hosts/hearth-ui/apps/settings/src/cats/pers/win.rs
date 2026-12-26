//! Personalization's front page in the taskbar theme (docs/mockups/whole-themes/windows11-3-yours.webp): the screen as
//! it is now, six sets to use (a wallpaper with dark or light), then Background, Colors with the accents, Lock screen,
//! Start, Taskbar, Fonts and pointer. Every one is the same setting as elsewhere (desktop.json, through
//! hearth_settings_io); opening the page writes nothing. The wallpapers are Hearth's own drawings.

use super::kit::{self, Ic};
use crate::cats::sections::Msg;
use crate::nav;
use crate::pics::{self, Cut};
use crate::shared::Shared;
use crate::widgets::*;
use crate::App;
use hearth_ui::ui::{self, tb, G};
use hearth_ui::Pal;
use iced::widget::{column, container, mouse_area, row, stack, Column, Row, Space};
use iced::{mouse, Color, Element, Length, Padding};
use serde_json::{json, Value};

type E<'a> = Element<'a, Msg>;

/// The six sets: the wallpaper, and dark or light. The first is the theme's own.
const SETS: &[(&str, &str, &str)] = &[
    ("cabin-heather", "dark", "Heather, dark"),
    ("cabin-lake", "light", "Lake, light"),
    ("cabin-lake", "dark", "Lake, dark"),
    ("cabin-ember", "dark", "Sunset, dark"),
    ("cabin-pine", "dark", "Pine, dark"),
    ("cabin-ember", "light", "Sunset, light"),
];
/// The accent squares, as in the picture.
const ACCENTS: &[(&str, &str)] = &[
    ("#e6b33c", "Gold"),
    ("#ff9a56", "Orange"),
    ("#ea6e5b", "Coral"),
    ("#e0567f", "Rose"),
    ("#c264c8", "Orchid"),
    ("#8e74e8", "Violet"),
    ("#5a8bec", "Blue"),
    ("#3aa5c8", "Teal"),
    ("#3dae8c", "Green"),
    ("#74ad4c", "Leaf"),
    ("#8c919d", "Gray"),
];
/// The folders that can be by Start's power button (Mantel's start-pins.js PLACES).
const PLACES: &[(&str, &str)] = &[
    ("files", "Files"),
    ("settings", "Settings"),
    ("documents", "Documents"),
    ("downloads", "Downloads"),
    ("pictures", "Pictures"),
    ("music", "Music"),
    ("videos", "Videos"),
];
const SET: Cut = Cut { w: 156, h: 64, round: false, fit: false };

fn wall_file(name: &str) -> String {
    hearth_ui::run::shell_helper(&format!("images/wallpapers/{name}.jpg"))
}
/// The wallpaper that's on now: the one picked, else the theme's own.
fn wall_now(sh: &Shared) -> String {
    let w = sh.d_str("wallpaper");
    if w.is_empty() {
        wall_file(SETS[0].0)
    } else {
        super::looks::plasma_wall(sh, &w)
    }
}
/// The pictures the page shows (read once, off the window's thread).
pub fn pictures(sh: &Shared) -> Vec<(String, Cut)> {
    let mut l: Vec<(String, Cut)> = SETS.iter().map(|s| (wall_file(s.0), SET)).collect();
    l.push((wall_now(sh), pics::THEME));
    l
}
pub fn is_on(sh: &Shared) -> bool {
    sh.d_str("theme") == "windows11"
}
fn light(sh: &Shared) -> bool {
    sh.d_str("mode") == "light"
}
/// Which set is on: its wallpaper and its dark or light.
pub fn set_on(wallpaper: &str, light: bool) -> Option<usize> {
    let w = if wallpaper.is_empty() { SETS[0].0 } else { wallpaper.strip_prefix("builtin:").unwrap_or("") };
    SETS.iter().position(|s| s.0 == w && (s.1 == "light") == light)
}
pub fn set_changes(i: usize) -> Value {
    let s = SETS[i.min(SETS.len() - 1)];
    json!({ "wallpaper": if i == 0 { String::new() } else { format!("builtin:{}", s.0) }, "mode": s.1, "sunset": false })
}
/// desktop.json "startMenu" with the folder ID by the power button, or without it.
pub fn with_place(start: &Value, id: &str, on: bool) -> Value {
    let mut o = start.as_object().cloned().unwrap_or_default();
    let now = places(start);
    let next: Vec<&str> = PLACES.iter().map(|p| p.0).filter(|p| if *p == id { on } else { now.iter().any(|n| n == p) }).collect();
    o.insert("places".into(), json!(next));
    Value::Object(o)
}
fn places(start: &Value) -> Vec<String> {
    match start.get("places").and_then(Value::as_array) {
        Some(a) => a.iter().filter_map(Value::as_str).map(String::from).collect(),
        None => vec!["files".into(), "settings".into()],
    }
}
fn with(start: &Value, k: &str, v: Value) -> Value {
    let mut o = start.as_object().cloned().unwrap_or_default();
    o.insert(k.into(), v);
    Value::Object(o)
}
fn hex(s: &str) -> Color {
    let n = u32::from_str_radix(s.trim_start_matches('#'), 16).unwrap_or(0xff9a56);
    Color::from_rgb8((n >> 16) as u8, (n >> 8) as u8, n as u8)
}
fn picture<'a>(p: &Pal, path: &str, cut: Cut, w: f32, h: f32) -> E<'a> {
    match pics::get(path, cut) {
        Some(x) => pics::tile(x, w, h),
        None => container(Space::new()).width(Length::Fixed(w)).height(Length::Fixed(h)).style(ui::boxed(p.panel2, 0.0, None)).into(),
    }
}

/// The screen as it is now: the wallpaper, Start's sheet and the line under the app in front, in your colours.
fn screen<'a>(p: &Pal, sh: &Shared) -> E<'a> {
    let (w, h) = (318.0, 174.0);
    let sheet = container(Space::new()).width(Length::Fixed(112.0)).height(Length::Fixed(119.0)).style(ui::boxed(Pal::a(p.panel, 0.95), 4.0, None));
    let line = container(Space::new()).width(Length::Fixed(80.0)).height(Length::Fixed(5.0)).style(ui::boxed(p.accent, 2.5, None));
    let bar = container(line).center_x(Length::Fill).center_y(Length::Fixed(11.0)).style(ui::boxed(Pal::a(p.panel, 0.9), 0.0, None));
    let over = container(column![sheet, Space::new().height(Length::Fixed(1.0)), bar].align_x(iced::Center)).width(Length::Fixed(w)).height(Length::Fixed(h)).align_y(iced::alignment::Vertical::Bottom);
    container(stack![picture(p, &wall_now(sh), pics::THEME, w, h), over]).padding(6.0).style(ui::boxed(Color::from_rgb(0.05, 0.05, 0.07), p.r(9.0), None)).into()
}
fn sets<'a>(p: &Pal, sh: &Shared) -> E<'a> {
    let on = set_on(&sh.d_str("wallpaper"), light(sh));
    let mut c = Column::new().spacing(8.0).push(tb("Pick a set to use", sz(15.0), p.text));
    for r in 0..2 {
        let mut line = Row::new().spacing(8.0);
        for i in r * 3..r * 3 + 3 {
            let s = SETS[i];
            let chip = container(Space::new()).width(Length::Fixed(34.0)).height(Length::Fixed(22.0)).style(ui::boxed(if s.1 == "light" { Color::from_rgb(0.97, 0.97, 0.98) } else { Color::from_rgb(0.13, 0.12, 0.16) }, 3.0, None));
            let at = container(chip).padding(8.0).width(Length::Fixed(156.0)).height(Length::Fixed(64.0)).align_x(iced::alignment::Horizontal::Right).align_y(iced::alignment::Vertical::Bottom);
            let x = container(stack![picture(p, &wall_file(s.0), SET, 156.0, 64.0), at]).padding(3.0).style(ui::boxed(Color::TRANSPARENT, p.r(7.0), Some((if on == Some(i) { p.accent } else { Color::TRANSPARENT }, 2.0))));
            line = line.push(press(p, s.2, on == Some(i), x.into(), Msg::Set(set_changes(i))));
        }
        c = c.push(line);
    }
    c.into()
}
/// Something to press that isn't a button's shape: the pointer, the keyboard and the controller all reach it.
fn press<'a>(p: &Pal, name: &'static str, on: bool, inner: E<'a>, msg: Msg) -> E<'a> {
    let slot = nav::control(nav::Kind::Press, vec![act(msg.clone())], Vec::new(), Vec::new(), name.to_string(), if on { "Picked".into() } else { String::new() });
    let (accent, r) = (p.accent, p.r(9.0));
    container(mouse_area(inner).on_press(msg).interaction(mouse::Interaction::Pointer))
        .id(nav::slot_id(slot))
        .style(move |_: &iced::Theme| {
            let lit = nav::slot_lit(slot);
            container::Style {
                border: iced::Border { color: if lit { accent } else { Color::TRANSPARENT }, width: if lit { 2.0 } else { 0.0 }, radius: r.into() },
                ..container::Style::default()
            }
        })
        .into()
}
fn colors<'a>(p: &Pal, sh: &Shared) -> E<'a> {
    let lt = light(sh);
    let mode = kit::choice(p, &[("Dark", false), ("Light", true)], &lt, |l| Msg::Set(json!({ "mode": if l { "light" } else { "dark" }, "sunset": false })));
    let cur = sh.d_str("accent").to_lowercase();
    let mut r = Row::new().spacing(7.0);
    for &(c, name) in ACCENTS {
        // with none picked, the theme's own orange is the one that's on
        let on = cur == c || (cur.is_empty() && c == "#ff9a56");
        let mark: E<'a> = if on { ui::glyph(G::Check, Color::WHITE, 16.0, 2.2) } else { Space::new().into() };
        let sw = container(mark).center_x(Length::Fixed(42.0)).center_y(Length::Fixed(42.0)).style(ui::boxed(hex(c), 4.0, None));
        let sq = container(sw).padding(3.0).style(ui::boxed(Color::TRANSPARENT, 6.0, Some((if on { p.text } else { Color::TRANSPARENT }, 2.0))));
        r = r.push(press(p, name, on, sq.into(), Msg::Set(json!({ "accent": c, "accentFrom": "" }))));
    }
    column![kit::irow(p, Ic::G(G::Palette), "Colors", "Mode, see-through, accent", mode), container(r.wrap().vertical_spacing(7.0)).padding(Padding { top: 0.0, right: 16.0, bottom: 4.0, left: 48.0 })].spacing(8.0).into()
}

pub fn page<'a>(a: &'a App, start_open: bool) -> E<'a> {
    let p = a.sh.p;
    let sh = &a.sh;
    let start = sh.desktop.get("startMenu").cloned().unwrap_or(json!({}));
    let more = start.get("pins").and_then(Value::as_str) == Some("more");
    // beside each other, or one under the other on a small window
    let wide = row![screen(&p, sh), sets(&p, sh)].spacing(18.0).wrap().vertical_spacing(18.0);
    let mut c = Column::new().spacing(5.0).push(wide).push(Space::new().height(Length::Fixed(12.0)));
    if !a.sections.msg.is_empty() {
        c = c.push(kit::said(&p, &a.sections.msg, true));
    }
    c = c
        .push(kit::ilink(&p, Ic::Image, "Background", "Picture, solid color, slideshow", "", Msg::Go("appearance")))
        .push(colors(&p, sh))
        .push(kit::ilink(&p, Ic::Lock, "Lock screen", "Picture, what shows on it", "", Msg::Mantel(&["screen", "editLock"])))
        .push(kit::ilink(&p, Ic::G(G::Grid), "Start", "Pinned, recommended, folders by the power button", if start_open { "Open" } else { "" }, Msg::StartOpen));
    if start_open {
        let mut l = Column::new().spacing(5.0).push(kit::irow(
            &p,
            Ic::G(G::Grid),
            "Show more pins",
            "Five rows of pins instead of Recommended",
            switch(&p, more, Some(Msg::Set(json!({ "startMenu": with(&start, "pins", json!(if more { "" } else { "more" })) })))),
        ));
        let now = places(&start);
        for &(id, name) in PLACES {
            let on = now.iter().any(|x| x == id);
            l = l.push(kit::irow(&p, Ic::G(if id == "settings" { G::Gear } else { G::Folder }), name, "By the power button", switch(&p, on, Some(Msg::Set(json!({ "startMenu": with_place(&start, id, !on) }))))));
        }
        c = c.push(kit::indent(l));
    }
    c.push(kit::ilink(&p, Ic::Window, "Taskbar", "Where it sits, what's on it", "", Msg::Go("bar-dock")))
        .push(kit::ilink(&p, Ic::Edit, "Fonts and pointer", "For Hearth and your apps", "", Msg::Go("fonts")))
        .push(kit::ilink(&p, Ic::Sparkle, "Themes", "The whole desktop: Windows 11 style, Mac style, GNOME, KDE Plasma or your own", "", Msg::Go("themes")))
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_set_thats_on() {
        assert_eq!(set_on("", false), Some(0), "nothing picked: the theme's own");
        assert_eq!(set_on("builtin:cabin-lake", true), Some(1));
        assert_eq!(set_on("builtin:cabin-lake", false), Some(2));
        assert_eq!(set_on("/home/me/a.jpg", false), None, "your own picture is no set");
        for i in 0..SETS.len() {
            let v = set_changes(i);
            assert_eq!(set_on(v["wallpaper"].as_str().unwrap(), v["mode"] == "light"), Some(i));
        }
    }
    #[test]
    fn folders_by_the_power_button_keep_the_rest() {
        let s = json!({ "folders": [1], "pins": "more" });
        let v = with_place(&s, "music", true);
        assert_eq!(v["places"], json!(["files", "settings", "music"]));
        assert_eq!((v["folders"].clone(), v["pins"].clone()), (json!([1]), json!("more")));
        assert_eq!(with_place(&v, "files", false)["places"], json!(["settings", "music"]));
    }
}
