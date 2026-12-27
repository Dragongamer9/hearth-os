//! The page each whole theme has of its own (docs/mockups/whole-themes): the Windows 11 style's Taskbar, the Mac style's
//! Desktop and dock, GNOME's Appearance and KDE's Global theme. They change the same settings as everywhere else
//! (desktop.json, bar.json's items, windows.json, files.json), in that desktop's words and order; opening one writes
//! nothing. Hearth's own pages for the same things stay below them ("More": frame.rs).

use super::kit::{self, dropdown_of_row as dropdown, pick_dialog};
use super::{save, Msg};
use crate::nav;
use crate::pics::{self, Cut};
use crate::shared::Shared;
use crate::widgets::*;
use crate::App;
use hearth_ui::desk;
use hearth_ui::run;
use hearth_ui::theme::{self, Os};
use hearth_ui::ui::{self, glyph, t, tm, ts, G};
use hearth_ui::Pal;
use iced::widget::{column, container, mouse_area, row, stack, Column, Row, Space};
use iced::{mouse, Color, Element, Length, Padding, Task};
use serde_json::{json, Value};

type E<'a> = Element<'a, Msg>;

#[derive(Debug, Clone)]
pub enum OMsg {
    /// an item of the bar shown or not; the middle ones to the middle or the start
    Item(&'static str, bool),
    Middle(bool),
    ClickOpens(bool),
    /// a slider while it moves, and saved once it's let go
    Slide(&'static str, f32),
    Slid,
    Did(run::Output),
    Add,
    Added(Option<hearth_ui::pick::Picked>),
    AddDone(Result<String, String>),
}

#[derive(Default)]
pub struct Own {
    pub bar: Option<Value>,
    pub files: Option<Value>,
    slide: Option<(&'static str, f32)>,
}

/// This page is the theme's own for the desktop Settings is dressed as.
pub fn is(page: &str) -> bool {
    // another of your PCs picked: Hearth's own page (this PC's theme says nothing about that one's)
    run::target().is_none() && matches!((theme::os(), page), (Os::Windows | Os::Mac, "bar-dock") | (Os::Gnome | Os::Plasma, "appearance"))
}
/// Its name there.
pub fn title(page: &str) -> Option<&'static str> {
    is(page).then(|| match theme::os() {
        Os::Windows => "Taskbar",
        Os::Mac => "Desktop and dock",
        Os::Gnome => "Appearance",
        _ => "Global theme",
    })
}

fn bar_file() -> std::path::PathBuf {
    std::env::var_os("XDG_CONFIG_HOME").map(std::path::PathBuf::from).unwrap_or_else(|| hearth_ui::paths::home().join(".config")).join("nimbus/bar.json")
}
fn files_file() -> std::path::PathBuf {
    bar_file().with_file_name("files.json")
}
fn read(p: std::path::PathBuf) -> Value {
    std::fs::read(p).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null)
}
fn wall_file(n: &str) -> String {
    run::shell_helper(&format!("images/wallpapers/{n}.jpg"))
}

const CARD: Cut = Cut { w: 268, h: 150, round: false, fit: false };
const STYLE: Cut = Cut { w: 240, h: 150, round: false, fit: false };
const SMALL: Cut = Cut { w: 145, h: 84, round: false, fit: false };
const GNOME_WALLS: [&str; 4] = ["cabin-pine", "cabin-lake", "cabin-ember", "cabin-heather"];

pub fn open(st: &mut Own, page: &str) -> Task<Msg> {
    if !is(page) {
        return Task::none();
    }
    st.slide = None;
    st.bar = Some(read(bar_file()));
    st.files = Some(read(files_file()));
    let want: Vec<(String, Cut)> = match theme::os() {
        Os::Gnome => GNOME_WALLS.iter().map(|w| (wall_file(w), SMALL)).chain(GNOME_WALLS.iter().map(|w| (wall_file(w), STYLE))).collect(),
        Os::Plasma => GLOBAL.iter().map(|g| (wall_file(g.wall), CARD)).collect(),
        _ => Vec::new(),
    };
    let win = if matches!(theme::os(), Os::Mac | Os::Plasma) { Task::perform(kit::run_in(kit::job("hearth-system", &["windows"]), String::new()), Msg::Win) } else { Task::none() };
    match pics::load(want) {
        Some(f) => Task::batch([win, Task::perform(f, |_| Msg::Pics)]),
        None => win,
    }
}

// ------------------------------------------------------------------ the bar's items (bar.json "items", as BarLayout.qml keeps them)
const ZONES: [&str; 4] = ["start", "centre", "end", "hidden"];
fn zone_of(bar: &Value, id: &str) -> Option<&'static str> {
    ZONES.into_iter().find(|z| bar["items"][*z].as_array().is_some_and(|l| l.iter().any(|x| x == id)))
}
fn shown(bar: &Value, id: &str) -> bool {
    zone_of(bar, id).is_some_and(|z| z != "hidden")
}
/// "items" with `id` in `zone` (at its start when `first`), everything else where it is.
fn moved(bar: &Value, id: &str, zone: &str, first: bool) -> Value {
    let mut o = serde_json::Map::new();
    for z in ZONES {
        let mut l: Vec<Value> = bar["items"][z].as_array().cloned().unwrap_or_default();
        l.retain(|x| x != id);
        if z == zone {
            if first { l.insert(0, json!(id)) } else { l.push(json!(id)) }
        }
        o.insert(z.into(), Value::Array(l));
    }
    Value::Object(o)
}
/// Where an item goes when it's shown again: as the theme has it.
fn home_of(bar: &Value, id: &str) -> (&'static str, bool) {
    match id {
        "weather" => ("start", true),
        "showdesktop" => ("end", false),
        _ => (if middle(bar) { "centre" } else { "start" }, false),
    }
}
/// The Start button and your apps are in the middle.
fn middle(bar: &Value) -> bool {
    zone_of(bar, "menu") != Some("start")
}
fn to_middle(bar: &Value, on: bool) -> Value {
    let mut b = bar.clone();
    let (from, to) = if on { ("start", "centre") } else { ("centre", "start") };
    for id in bar["items"][from].as_array().cloned().unwrap_or_default().iter().filter_map(Value::as_str) {
        if id != "weather" {
            b["items"] = moved(&b, id, to, false);
        }
    }
    b["items"].clone()
}

pub fn update(sh: &mut Shared, st: &mut Own, m: OMsg) -> Task<Msg> {
    let put = |sh: &mut Shared, st: &mut Own, items: Value| {
        // (with nothing read there, nothing is saved over it)
        if st.bar.as_ref().map(|b| b["items"].is_object()) != Some(true) {
            sh.error = "The bar's items couldn't be read, so nothing was changed. Right-click the bar and pick its settings.".into();
            return Task::none();
        }
        if let Some(b) = st.bar.as_mut() {
            b["items"] = items.clone();
        }
        let cmd = sh.json_cmd(&bar_file(), json!({ "items": items }));
        Task::perform(run::spawn(cmd), |o| Msg::Own(OMsg::Did(o)))
    };
    match m {
        OMsg::Item(id, on) => {
            let b = st.bar.clone().unwrap_or(Value::Null);
            let (z, first) = if on { home_of(&b, id) } else { ("hidden", false) };
            return put(sh, st, moved(&b, id, z, first));
        }
        OMsg::Middle(on) => {
            let b = st.bar.clone().unwrap_or(Value::Null);
            return put(sh, st, to_middle(&b, on));
        }
        OMsg::ClickOpens(on) => {
            let mut v = st.files.take().filter(Value::is_object).unwrap_or(json!({}));
            v["clickOpens"] = json!(on);
            st.files = Some(v);
            let cmd = sh.json_cmd(&files_file(), json!({ "clickOpens": on }));
            return Task::perform(run::spawn(cmd), |o| Msg::Own(OMsg::Did(o)));
        }
        OMsg::Slide(k, v) => st.slide = Some((k, v)),
        OMsg::Slid => {
            let Some((k, v)) = st.slide.take() else { return Task::none() };
            return save(sh, match k {
                "size" => json!({ "dockIconSize": v.round() as i64 }),
                "grow" => json!({ "dockGrow": v >= 5.0, "dockGrowBy": (v.round() as i64).clamp(5, 100) }),
                _ => json!({ "windowAnimations": SPEEDS[(v.round() as usize).min(3)] }),
            });
        }
        OMsg::Did(o) => sh.result("That couldn't be saved", &o),
        OMsg::Add => {
            return Task::perform(hearth_ui::pick::off(|| hearth_ui::pick::open("Add a theme from a file", &["*.json"])), |p| Msg::Own(OMsg::Added(p)));
        }
        OMsg::Added(Some(hearth_ui::pick::Picked::NoPicker)) => sh.error = "There's no window to pick a file with on this PC. Install Hearth Files from the Hearth Store, then try again.".into(),
        OMsg::Added(Some(hearth_ui::pick::Picked::Path(p))) => {
            let r = std::fs::read_to_string(&p).map_err(|_| "That file can't be read.".to_string()).and_then(|s| hearth_layout::theme::add(&s));
            return Task::done(Msg::Own(OMsg::AddDone(r)));
        }
        OMsg::Added(_) => {}
        OMsg::AddDone(Ok(name)) => {
            sh.note = format!("{name} is in your themes now.");
            sh.go("themes");
        }
        OMsg::AddDone(Err(e)) => sh.error = e,
    }
    Task::none()
}

// ------------------------------------------------------------------ rows in one box
fn line<'a>(p: &Pal, title: &str, sub: &str, control: E<'a>) -> E<'a> {
    let r = nav::item(title, sub, false);
    let mut w = Column::new().spacing(2.0).push(tm(title.to_string(), 15.0, p.text));
    if !sub.is_empty() {
        w = w.push(t(sub.to_string(), 13.0, p.muted));
    }
    let bx = container(row![w.width(Length::Fill), control].spacing(16.0).align_y(iced::Center)).id(r.key).padding(Padding { top: 9.0, right: 16.0, bottom: 9.0, left: 18.0 }).width(Length::Fill).center_y(Length::Fixed(58.0)).style(row_style(*p, Color::TRANSPARENT, p.r(6.0), r.lit));
    ring(p, r.lit, 6.0, bx)
}
/// Several of them in one card with lines between.
fn group<'a>(p: &Pal, rows: Vec<E<'a>>) -> E<'a> {
    let n = rows.len();
    let mut c = Column::new();
    for (i, r) in rows.into_iter().enumerate() {
        c = c.push(r);
        if i + 1 < n {
            c = c.push(ui::hline(Pal::a(p.text, 0.1)));
        }
    }
    let bg = if theme::os() == Os::Mac { Pal::mix(p.bg, p.text, 0.055) } else { p.panel };
    let edge = matches!(theme::os(), Os::Windows | Os::Plasma).then(|| (Pal::a(p.text, 0.1), 1.0));
    container(c).width(Length::Fill).style(surface(*p, bg, p.r(8.0), edge)).into()
}
/// The Windows 11 style's own card for one thing: its icon, its name, the line under it.
fn one<'a>(p: &Pal, icon: &'static str, title: &str, sub: &str, control: E<'a>) -> E<'a> {
    let r = nav::item(title, sub, false);
    let w = column![tm(title.to_string(), 14.5, p.text), t(sub.to_string(), 13.0, p.muted)].spacing(1.0).width(Length::Fill);
    let bx = container(row![desk::icon(icon, p.text, 20.0, 1.8), w, control].spacing(14.0).align_y(iced::Center)).id(r.key).padding(Padding { top: 9.0, right: 16.0, bottom: 9.0, left: 16.0 }).width(Length::Fill).center_y(Length::Fixed(58.0)).style(row_style(*p, p.panel, p.r(6.0), r.lit));
    ring(p, r.lit, 6.0, bx)
}
fn label<'a>(p: &Pal, s: &str) -> E<'a> {
    container(ts(s.to_string(), 14.5, p.text)).padding(Padding { top: 8.0, right: 0.0, bottom: 6.0, left: 0.0 }).into()
}
fn sw<'a>(p: &Pal, on: bool, k: &'static str) -> E<'a> {
    switch(p, on, Some(Msg::Set(json!({ k: !on }))))
}
fn named(l: &[(&'static str, &'static str)], v: &str) -> &'static str {
    l.iter().find(|x| x.0 == v).or(l.first()).map(|x| x.1).unwrap_or("")
}
fn slide_of<'a>(p: &Pal, st: &Own, k: &'static str, now: f32, lo: f32, hi: f32, step: f32, ends: Option<(&'static str, &'static str)>) -> E<'a> {
    let v = st.slide.filter(|s| s.0 == k).map(|s| s.1).unwrap_or(now);
    let s = slider_f32(v, lo..=hi, step, move |x| Msg::Own(OMsg::Slide(k, x)), Msg::Own(OMsg::Slid));
    match ends {
        Some((a, b)) => row![t(a, 14.0, p.muted), s, t(b, 14.0, p.muted)].spacing(10.0).align_y(iced::Center).into(),
        None => s,
    }
}
/// Something to press that isn't a button's shape, reached by keys and the controller too.
fn press<'a>(p: &Pal, name: String, on: bool, inner: E<'a>, msg: Msg) -> E<'a> {
    let slot = nav::control(nav::Kind::Press, vec![act(msg.clone())], Vec::new(), Vec::new(), name, if on { "Picked".into() } else { String::new() });
    nav::flush(); // a place of its own now: the next row would take it for its own control, and A there would press this
    let c = p.text;
    container(mouse_area(inner).on_press(msg).interaction(mouse::Interaction::Pointer))
        .id(nav::slot_id(slot))
        .style(move |_: &iced::Theme| {
            let lit = nav::slot_lit(slot);
            container::Style { border: iced::Border { color: if lit { c } else { Color::TRANSPARENT }, width: if lit { 2.0 } else { 0.0 }, radius: 10.0.into() }, ..container::Style::default() }
        })
        .into()
}
fn picture<'a>(p: &Pal, wall: &str, cut: Cut) -> E<'a> {
    let (w, h) = (cut.w as f32, cut.h as f32);
    match pics::get(&wall_file(wall), cut) {
        Some(x) => pics::tile(x, w, h),
        None => container(Space::new()).width(Length::Fixed(w)).height(Length::Fixed(h)).style(ui::boxed(p.panel2, 4.0, None)).into(),
    }
}
fn at<'a>(x: f32, y: f32, w: f32, h: f32, c: Color, r: f32) -> E<'a> {
    iced::widget::pin(container(Space::new()).width(Length::Fixed(w)).height(Length::Fixed(h)).style(ui::boxed(c, r, None))).x(x).y(y).into()
}

// ------------------------------------------------------------------ the pages
const SIDES: &[(&str, &str)] = &[("", "Bottom"), ("left", "Left"), ("right", "Right")];
const MINIMIZE: &[(&str, &str)] = &[("pour", "Pour into the dock"), ("shrink", "Shrink")];
const DOUBLE: &[(&str, &str)] = &[("max", "Fill the screen"), ("iconify", "Minimize"), ("none", "Nothing")];
const CORNERS: &[(&str, &str)] = &[("tl", "Top left"), ("tr", "Top right"), ("bl", "Bottom left"), ("br", "Bottom right")];
const DOES: &[(&str, &str, &str)] = &[("", "Nothing", ""), ("windows", "Every window", "shows every window"), ("note", "A quick note", "opens a quick note"), ("desktop", "The desktop", "shows the desktop"), ("menu", "The app menu", "opens the app menu"), ("lock", "Lock the screen", "locks the screen")];
/// Slow to off, as the slider goes from left to right: slow, normal, fast, off (none at all is the fastest)
const SPEEDS: [&str; 4] = ["slow", "normal", "fast", "off"];

/// "Top left shows every window, bottom right opens a quick note"
fn corners_line(v: &Value) -> String {
    let l: Vec<String> = CORNERS.iter().filter_map(|(k, name)| DOES.iter().find(|d| !d.0.is_empty() && v[*k] == d.0).map(|d| format!("{} {}", name.to_lowercase(), d.2))).collect();
    let s = l.join(", ");
    match s.chars().next() {
        Some(c) => c.to_uppercase().collect::<String>() + &s[c.len_utf8()..],
        None => "Push the pointer into a corner and it does something".into(),
    }
}

fn taskbar<'a>(a: &'a App) -> E<'a> {
    let (p, sh, st) = (a.sh.p, &a.sh, &a.pers.own);
    let nothing = Value::Null;
    let bar = st.bar.as_ref().unwrap_or(&nothing);
    let item = |id: &'static str| switch(&p, shown(bar, id), Some(Msg::Own(OMsg::Item(id, !shown(bar, id)))));
    let hide = sh.d_str("dockMode") == "autohide";
    let grouped = sh.d_bool("taskGroup", true);
    column![
        label(&p, "Taskbar items"),
        one(&p, "search", "Search", "Show or hide the search box", item("search")),
        one(&p, "display", "Task view", "Every window and desktop", item("taskview")),
        one(&p, "moon", "Weather", "At the left end", item("weather")),
        Space::new().height(Length::Fixed(6.0)),
        label(&p, "Taskbar behavior"),
        group(&p, vec![
            line(&p, "Where the icons sit", "", dropdown(&p, if middle(bar) { "Center" } else { "Left" }, Some(Msg::Open("own-middle")))),
            line(&p, "Hide the taskbar by itself", "", switch(&p, hide, Some(Msg::Set(json!({ "dockMode": if hide { "" } else { "autohide" } }))))),
            line(&p, "Badges on app icons", "", sw(&p, sh.d_bool("taskBadges", true), "taskBadges")),
            line(&p, "Group windows of the same app", "", dropdown(&p, if grouped { "Always" } else { "Never" }, Some(Msg::Open("own-group")))),
            line(&p, "Show the desktop from the far corner", "", item("showdesktop")),
        ]),
    ]
    .spacing(5.0)
    .into()
}

fn dock<'a>(a: &'a App) -> E<'a> {
    let (p, sh, st) = (a.sh.p, &a.sh, &a.pers.own);
    let win = a.pers.win.as_ref();
    let snap = win.and_then(|w| w["snapEdges"].as_bool()).unwrap_or(true);
    let double = win.and_then(|w| w["titleDouble"].as_str()).unwrap_or("max").to_string();
    let grow = if sh.d_bool("dockGrow", true) { sh.d_num("dockGrowBy", 60.0) as f32 } else { 0.0 };
    let min = { let m = sh.d_str("minimizeWith"); if m.is_empty() { "pour".to_string() } else { m } };
    let hide = sh.d_str("dockMode") == "autohide";
    let corners = sh.desktop.get("hotCorners").cloned().unwrap_or(Value::Null);
    column![
        group(&p, vec![
            line(&p, "Size", "", slide_of(&p, st, "size", sh.d_num("dockIconSize", 58.0) as f32, 28.0, 96.0, 2.0, Some(("Small", "Large")))),
            line(&p, "Grow under the pointer", "", slide_of(&p, st, "grow", grow, 0.0, 100.0, 5.0, Some(("Off", "Max")))),
            line(&p, "Where it sits", "", dropdown(&p, named(SIDES, &sh.d_str("dockSide")), Some(Msg::Open("own-side")))),
            line(&p, "Minimize windows with", "", dropdown(&p, named(MINIMIZE, &min), Some(Msg::Open("own-minimize")))),
        ]),
        group(&p, vec![
            line(&p, "Hide the dock by itself", "", switch(&p, hide, Some(Msg::Set(json!({ "dockMode": if hide { "" } else { "autohide" } }))))),
            line(&p, "Dots for open apps", "", sw(&p, sh.d_bool("dockDots", true), "dockDots")),
            line(&p, "Recent apps in the dock", "", sw(&p, sh.d_bool("dockRecents", true), "dockRecents")),
        ]),
        group(&p, vec![
            line(&p, "Double-click a title bar to", "", dropdown(&p, named(DOUBLE, &double), win.is_some().then_some(Msg::Open("own-double")))),
            line(&p, "Drag a window to the edge to tile it", "", switch(&p, snap, win.is_some().then(|| Msg::WinSet(json!({ "snapEdges": !snap }))))),
            line(&p, "Corners of the screen", &corners_line(&corners), dropdown(&p, "Set up", Some(Msg::Open("own-corners")))),
        ]),
    ]
    .spacing(15.0)
    .into()
}

/// GNOME's nine accents.
const GNOME_ACCENTS: [(&str, &str); 9] = [("#4f86dc", "Blue"), ("#3f93a0", "Teal"), ("#3f8f69", "Green"), ("#c08a2a", "Yellow"), ("#dd6a30", "Orange"), ("#d84f5b", "Red"), ("#c75f97", "Pink"), ("#8c5fba", "Purple"), ("#6f8396", "Slate")];
fn hex(s: &str) -> Color {
    theme::hex(s).unwrap_or(Color::WHITE)
}
fn wall_name(sh: &Shared) -> String {
    let w = sh.d_str("wallpaper");
    match w.strip_prefix("builtin:") {
        Some(b) => b.to_string(),
        None if w.is_empty() => if theme::os() == Os::Gnome { "cabin-pine".into() } else { "cabin-lake".into() },
        None => String::new(),
    }
}

fn appearance<'a>(a: &'a App) -> E<'a> {
    let (p, sh) = (a.sh.p, &a.sh);
    let light = sh.d_str("mode") == "light";
    let now = wall_name(sh);
    let show = GNOME_WALLS.iter().find(|w| **w == now).copied().unwrap_or(GNOME_WALLS[0]);
    let style = |name: &'static str, lt: bool| -> E<'a> {
        let (back, front) = if lt { (hex("#fafafb"), hex("#e4e4e8")) } else { (hex("#2e2e32"), hex("#1d1d20")) };
        let pic = stack![picture(&p, show, STYLE), at(22.0, 34.0, 128.0, 86.0, back, 7.0), at(116.0, 58.0, 104.0, 72.0, front, 7.0)];
        let on = light == lt;
        let bx = container(pic).padding(4.0).style(ui::boxed(Color::TRANSPARENT, 13.0, Some((if on { p.accent } else { Color::TRANSPARENT }, 3.0))));
        press(&p, name.to_string(), on, column![bx, t(name, 14.5, p.text)].spacing(8.0).align_x(iced::Center).into(), Msg::Set(json!({ "mode": if lt { "light" } else { "dark" }, "sunset": false })))
    };
    let box_ = |inner: E<'a>| -> E<'a> { container(inner).center_x(Length::Fill).padding(14.0).style(surface(p, p.panel, 12.0, None)).into() };
    let cur = sh.d_str("accent").to_lowercase();
    let mut dots = Row::new().align_y(iced::Center);
    for (i, (c, name)) in GNOME_ACCENTS.iter().enumerate() {
        let on = cur == *c || (cur.is_empty() && *name == "Green");
        let mark: E<'a> = if on { glyph(G::Check, Color::WHITE, 15.0, 2.6) } else { Space::new().into() };
        let dot = container(mark).center_x(Length::Fixed(38.0)).center_y(Length::Fixed(38.0)).style(ui::boxed(hex(c), 19.0, None));
        let r = container(dot).padding(4.0).style(ui::boxed(Color::TRANSPARENT, 25.0, Some((if on { hex(c) } else { Color::TRANSPARENT }, 3.0))));
        if i > 0 {
            dots = dots.push(Space::new().width(Length::Fill));
        }
        dots = dots.push(press(&p, name.to_string(), on, r.into(), Msg::Set(json!({ "accent": if *name == "Green" { "" } else { *c }, "accentFrom": "" }))));
    }
    let mut walls = Row::new().spacing(11.0);
    for (i, w) in GNOME_WALLS.iter().enumerate() {
        let on = now == *w;
        let bx = container(picture(&p, w, SMALL)).padding(3.0).style(ui::boxed(Color::TRANSPARENT, 9.0, Some((if on { p.accent } else { Color::TRANSPARENT }, 2.0))));
        walls = walls.push(press(&p, format!("Background {}", i + 1), on, bx.into(), Msg::Set(json!({ "wallpaper": if i == 0 { String::new() } else { format!("builtin:{w}") } }))));
    }
    let c = column![
        label(&p, "Style"),
        box_(row![style("Default", true), style("Dark", false)].spacing(18.0).wrap().vertical_spacing(12.0).into()),
        Space::new().height(Length::Fixed(6.0)),
        label(&p, "Accent color"),
        box_(dots.width(Length::Fill).into()),
        Space::new().height(Length::Fixed(6.0)),
        label(&p, "Background"),
        box_(walls.wrap().vertical_spacing(11.0).into()),
        container(button(&p, "Add a picture…", ui::Kind::Normal, Some(Msg::Choose(super::For::Wall)))).align_right(Length::Fill)
    ]
    .spacing(5.0)
    .max_width(660.0);
    container(c).center_x(Length::Fill).into()
}

/// KDE's Global themes: a wallpaper, dark or light and the look's own set of colors (palettes.json "_plasma" subThemes).
struct Global {
    name: &'static str,
    wall: &'static str,
    mode: &'static str,
    sub: &'static str,
    /// the window's two colors in its picture, and the panel's
    side: &'static str,
    page: &'static str,
    panel: &'static str,
}
const GLOBAL: [Global; 6] = [
    Global { name: "Breeze", wall: "cabin-lake", mode: "light", sub: "", side: "#e3e7ec", page: "#ffffff", panel: "#e6eaf0" },
    Global { name: "Breeze Dark", wall: "cabin-lake", mode: "dark", sub: "", side: "#1b1e20", page: "#2a2e32", panel: "#1f2326" },
    Global { name: "Breeze Twilight", wall: "cabin-heather", mode: "light", sub: "twilight", side: "#2a2e32", page: "#ffffff", panel: "#2a2e32" },
    Global { name: "Hearth", wall: "cabin-ember", mode: "dark", sub: "hearth", side: "#0d0806", page: "#241712", panel: "#120b08" },
    Global { name: "Pine", wall: "cabin-pine", mode: "dark", sub: "pine", side: "#050d0a", page: "#13241d", panel: "#081510" },
    Global { name: "Heather", wall: "cabin-heather", mode: "dark", sub: "heather", side: "#0d0614", page: "#21122f", panel: "#120a1c" },
];
fn global_on(wall: &str, mode: &str, sub: &str) -> Option<usize> {
    let (mode, sub) = (if mode == "light" { "light" } else { "dark" }, if sub == "breeze" { "" } else { sub });
    GLOBAL.iter().position(|g| g.wall == wall && g.mode == mode && g.sub == sub)
}
fn global_set(g: &Global) -> Value {
    json!({ "look": "_plasma", "mode": g.mode, "sunset": false, "subTheme": g.sub, "accent": "", "accentFrom": "", "wallpaper": if g.wall == "cabin-lake" { String::new() } else { format!("builtin:{}", g.wall) } })
}

fn global<'a>(a: &'a App) -> E<'a> {
    let (p, sh, st) = (a.sh.p, &a.sh, &a.pers.own);
    let on = global_on(&wall_name(sh), &sh.d_str("mode"), &sh.d_str("subTheme"));
    let mut cards = Row::new().spacing(14.0);
    for (i, g) in GLOBAL.iter().enumerate() {
        let lit = on == Some(i);
        let pic = stack![picture(&p, g.wall, CARD), at(34.0, 24.0, 150.0, 86.0, hex(g.page), 5.0), at(34.0, 24.0, 44.0, 86.0, hex(g.side), 5.0), at(5.0, 132.0, 258.0, 13.0, hex(g.panel), 2.0)];
        let mark: E<'a> = if lit { glyph(G::Check, p.accent, 15.0, 2.4) } else { Space::new().into() };
        let name = row![container(t(g.name, 14.5, p.text)).width(Length::Fill), mark].align_y(iced::Center);
        let bx = container(column![pic, name].spacing(9.0).width(Length::Fixed(CARD.w as f32))).padding(Padding { top: 9.0, right: 9.0, bottom: 10.0, left: 9.0 }).style(surface(p, p.panel2, 7.0, Some((if lit { p.accent } else { Pal::a(p.text, 0.14) }, if lit { 2.0 } else { 1.0 }))));
        cards = cards.push(press(&p, g.name.to_string(), lit, bx.into(), Msg::Set(global_set(g))));
    }
    let opens = st.files.as_ref().and_then(|f| f["clickOpens"].as_bool()).unwrap_or(false);
    let speed = SPEEDS.iter().position(|s| *s == sh.d_str("windowAnimations")).unwrap_or(1) as f32;
    let win = a.pers.win.as_ref();
    let paste = win.and_then(|w| w["middlePaste"].as_bool()).unwrap_or(true);
    column![
        cards.wrap().vertical_spacing(14.0),
        group(&p, vec![
            line(&p, "Clicking files", if opens { "Opens them; hold Ctrl to pick" } else { "Selects them; double-click opens" }, dropdown(&p, if opens { "Opens" } else { "Selects" }, Some(Msg::Open("own-click")))),
            line(&p, "Animation speed", "", slide_of(&p, st, "speed", speed, 0.0, 3.0, 1.0, None)),
            line(&p, "Middle-click pastes what you selected", "", switch(&p, paste, win.is_some().then(|| Msg::WinSet(json!({ "middlePaste": !paste }))))),
        ]),
    ]
    .spacing(14.0)
    .into()
}

/// Get new and Edit beside KDE's title.
pub fn title_buttons<'a>(a: &App) -> Option<Element<'a, crate::Msg>> {
    if theme::os() != Os::Plasma || a.page != "appearance" || !a.query.is_empty() {
        return None;
    }
    let p = a.sh.p;
    let b = |icon: Option<&'static str>, label: &'static str, id: &'static str| -> Element<'a, crate::Msg> {
        let mut r = Row::new().spacing(9.0).align_y(iced::Center);
        if let Some(i) = icon {
            r = r.push(desk::icon(i, p.text, 16.0, 1.9));
        }
        r = r.push(ui::t1(label, 14.0, p.text)).push(glyph(G::Down, p.text, 11.0, 2.4));
        mouse_area(container(r).padding(Padding { top: 6.0, right: 12.0, bottom: 6.0, left: 13.0 }).style(ui::boxed(Pal::mix(p.panel, p.text, 0.12), 5.0, None))).on_press(crate::Msg::Pers(Msg::Open(id))).interaction(mouse::Interaction::Pointer).into()
    };
    Some(row![b(Some("download"), "Get new", "own-get"), b(None, "Edit", "own-edit")].spacing(9.0).into())
}

pub fn page<'a>(a: &'a App, id: &str) -> Option<E<'a>> {
    if !is(id) {
        return None;
    }
    let body = match theme::os() {
        Os::Windows => taskbar(a),
        Os::Mac => dock(a),
        Os::Gnome => appearance(a),
        _ => global(a),
    };
    // KDE's two buttons are in the title; keys and the controller find them here
    Some(if theme::os() == Os::Plasma && nav::shown() {
        column![body, row![button(&a.sh.p, "Get new…", ui::Kind::Normal, Some(Msg::Open("own-get"))), button(&a.sh.p, "Edit…", ui::Kind::Normal, Some(Msg::Open("own-edit")))].spacing(8.0)].spacing(12.0).into()
    } else {
        body
    })
}

/// The lists these pages open.
pub fn dialog<'a>(a: &'a App, id: &str) -> Option<E<'a>> {
    let (p, sh) = (a.sh.p, &a.sh);
    let s = |k: &str| sh.d_str(k);
    let of = |title: &str, l: &[(&'static str, &'static str)], cur: &str, m: &dyn Fn(&'static str) -> Msg| pick_dialog(&p, title, l.iter().map(|(v, n)| (n.to_string(), String::new(), *v == cur, m(*v))).collect(), Msg::Close);
    Some(match id {
        "own-middle" => {
            let mid = middle(a.pers.own.bar.as_ref().unwrap_or(&Value::Null));
            pick_dialog(&p, "Where the icons sit", vec![("Center".into(), String::new(), mid, Msg::Own(OMsg::Middle(true))), ("Left".into(), String::new(), !mid, Msg::Own(OMsg::Middle(false)))], Msg::Close)
        }
        "own-group" => {
            let on = sh.d_bool("taskGroup", true);
            pick_dialog(&p, "Group windows of the same app", vec![("Always".into(), "One button for an app, however many windows it has".into(), on, Msg::Set(json!({ "taskGroup": true }))), ("Never".into(), "A button for each window".into(), !on, Msg::Set(json!({ "taskGroup": false })))], Msg::Close)
        }
        "own-side" => of("Where it sits", SIDES, &s("dockSide"), &|v| Msg::Set(json!({ "dockSide": v }))),
        "own-minimize" => of("Minimize windows with", MINIMIZE, if s("minimizeWith") == "shrink" { "shrink" } else { "pour" }, &|v| Msg::Set(json!({ "minimizeWith": v }))),
        "own-double" => of("Double-click a title bar to", DOUBLE, a.pers.win.as_ref().and_then(|w| w["titleDouble"].as_str()).unwrap_or("max"), &|v| Msg::WinSet(json!({ "titleDouble": v }))),
        "own-corners" => {
            let now = sh.desktop.get("hotCorners").cloned().unwrap_or(json!({}));
            let items = CORNERS.iter().map(|(k, name)| (name.to_string(), DOES.iter().find(|d| now[*k] == d.0).map(|d| d.1).unwrap_or("Nothing").to_string(), false, Msg::Open(match *k { "tl" => "own-corner-tl", "tr" => "own-corner-tr", "bl" => "own-corner-bl", _ => "own-corner-br" }))).collect();
            pick_dialog(&p, "Corners of the screen", items, Msg::Close)
        }
        id if id.starts_with("own-corner-") => {
            let k = &id["own-corner-".len()..];
            let now = sh.desktop.get("hotCorners").and_then(Value::as_object).cloned().unwrap_or_default();
            let cur = now.get(k).and_then(Value::as_str).unwrap_or("").to_string();
            let name = CORNERS.iter().find(|c| c.0 == k).map(|c| c.1).unwrap_or("Corner");
            pick_dialog(&p, name, DOES.iter().map(|(v, n, _)| {
                let mut m = now.clone();
                m.insert(k.to_string(), json!(v));
                (n.to_string(), String::new(), *v == cur, Msg::Set(json!({ "hotCorners": m })))
            }).collect(), Msg::Open("own-corners"))
        }
        "own-click" => {
            let on = a.pers.own.files.as_ref().and_then(|f| f["clickOpens"].as_bool()).unwrap_or(false);
            pick_dialog(&p, "Clicking files", vec![("Selects them".into(), "Double-click opens".into(), !on, Msg::Own(OMsg::ClickOpens(false))), ("Opens them".into(), "Hold Ctrl to pick without opening".into(), on, Msg::Own(OMsg::ClickOpens(true)))], Msg::Close)
        }
        "own-get" => pick_dialog(&p, "Get new themes", vec![("From the Hearth Store".into(), "Hyprland, Niri, Cinnamon, COSMIC and more".into(), false, Msg::Go("themes")), ("From a file…".into(), "A theme someone gave you".into(), false, Msg::Own(OMsg::Add))], Msg::Close),
        "own-edit" => pick_dialog(&p, "Edit this theme", vec![
            ("Edit Mode".into(), "Widgets, panels and desktops, on the desktop itself".into(), false, Msg::Mantel(&["blocks", "edit"])),
            ("Colors, accent and wallpaper".into(), String::new(), false, Msg::Go("glass")),
            ("Text and fonts".into(), String::new(), false, Msg::Go("fonts")),
            ("Keep it as a theme of yours…".into(), "With a name you pick".into(), false, Msg::Th(super::themes::TMsg::NameIt)),
        ], Msg::Close),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bar() -> Value {
        json!({ "items": { "start": ["weather"], "centre": ["menu", "search", "taskview"], "end": ["tray", "showdesktop"], "hidden": [] } })
    }

    #[test]
    fn items_come_back_where_the_theme_has_them() {
        let mut b = bar();
        for id in ["search", "weather", "showdesktop"] {
            b["items"] = moved(&b, id, "hidden", false);
            assert!(!shown(&b, id));
            let (z, f) = home_of(&b, id);
            b["items"] = moved(&b, id, z, f);
            assert!(shown(&b, id));
        }
        assert_eq!(b["items"]["start"], json!(["weather"]));
        assert_eq!(b["items"]["end"], json!(["tray", "showdesktop"]));
        assert_eq!(b["items"]["hidden"], json!([]));
    }

    #[test]
    fn the_icons_to_the_left_and_back() {
        let mut b = bar();
        assert!(middle(&b));
        b["items"] = to_middle(&b, false);
        assert!(!middle(&b));
        assert_eq!(b["items"]["start"], json!(["weather", "menu", "search", "taskview"]));
        b["items"] = to_middle(&b, true);
        assert_eq!(b["items"], bar()["items"], "the weather stays at its end");
    }

    #[test]
    fn corners_in_words() {
        assert_eq!(corners_line(&json!({ "tl": "windows", "br": "note" })), "Top left shows every window, bottom right opens a quick note");
        assert_eq!(corners_line(&Value::Null), "Push the pointer into a corner and it does something");
    }

    #[test]
    fn every_global_theme_is_found_again() {
        let pal = theme::palette_map();
        for (i, g) in GLOBAL.iter().enumerate() {
            let v = global_set(g);
            let w = v["wallpaper"].as_str().unwrap().trim_start_matches("builtin:");
            assert_eq!(global_on(if w.is_empty() { "cabin-lake" } else { w }, v["mode"].as_str().unwrap(), v["subTheme"].as_str().unwrap()), Some(i));
            if !g.sub.is_empty() {
                assert!(pal["_plasma"]["subThemes"].as_array().unwrap().iter().any(|s| s["id"] == g.sub), "{} has its colors", g.name);
            }
        }
    }
}
