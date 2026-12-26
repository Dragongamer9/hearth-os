//! Hearth Files dressed as the desktop you picked (theme::os; docs/mockups/whole-themes, mantel-rise, android-style):
//! that desktop's own list on the left, its line icons and folders, where you are, the new Hearth look's and the Android
//! style's Home with folders as cards, and what a Mac's preview says. Hearth's own look keeps view.rs's.
//!
//! The list holds the same places as Hearth's own (App::build_nav), in that desktop's order and words; what its picture
//! doesn't show (what you pinned, briefcases, Network, the Linux folders) comes after, so nothing is out of reach.

use crate::app::{App, Msg, NavItem, View, Zone};
use crate::drive::{self, Crumb};
use crate::icons::{ico, Ic};
use crate::model::{self, base, Entry, HOME_PAGE, THIS_PC};
use hearth_ui::desk::{self, Fill};
use hearth_ui::theme::{self, Os};
use hearth_ui::ui::{self, gap, hline, t1, tb, tm};
use hearth_ui::Pal;
use iced::widget::{column, container, mouse_area, responsive, row, scrollable, text_input, Column, Row, Space};
use iced::{mouse, Color, Element, Length, Padding, Size};
use serde_json::Value;

type El<'a> = Element<'a, Msg>;

fn pad(t: f32, r: f32, b: f32, l: f32) -> Padding {
    Padding { top: t, right: r, bottom: b, left: l }
}
fn sv(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or("").to_string()
}

/// This desktop has its own list, icons and bars.
pub fn on() -> bool {
    theme::os() != Os::Hearth
}

// ------------------------------------------------------------------ the list on the left
/// The groups of a desktop's list: a heading ("" none, "-" a line) and what's in it, by kind.
fn groups(os: Os) -> &'static [(&'static str, &'static [&'static str])] {
    match os {
        Os::Hearth => &[],
        Os::Windows => &[("", &["start", "gallery", "desktop", "downloads", "documents", "pictures", "music", "games", "thispc", "drive", "device"])],
        Os::Mac => &[("Favorites", &["desktop", "documents", "downloads", "games", "pictures"]), ("Places", &["drive", "device"]), ("Tags", &["tag"])],
        Os::Gnome => &[("", &["home", "recent", "trash"]), ("-", &["documents", "music", "pictures", "downloads", "games"]), ("-", &["drive", "device"])],
        Os::Plasma => &[("Places", &["home", "desktop", "documents", "downloads", "games", "trash"]), ("Remote", &["device"]), ("Devices", &["drive"])],
        Os::Rise | Os::Android => &[("", &["start", "desktop", "downloads", "documents", "pictures", "games", "drive", "device"])],
    }
}

/// What a place is, for `groups`: Hearth's own kinds under the names the desktops use.
fn slot(q: &NavItem) -> String {
    match (q.id.as_str(), q.kind.as_str()) {
        ("thispc", _) => "thispc".into(),
        ("trash", _) => "trash".into(),
        (_, "tag") => "tag".into(),
        _ if q.section == "pc" && q.raw.get("section").and_then(Value::as_str) == Some("drives") => "drive".into(),
        _ if q.raw.get("section").and_then(Value::as_str) == Some("devices") && q.raw.get("child") != Some(&Value::Bool(true)) => "device".into(),
        _ => q.kind.clone(),
    }
}

/// Hearth's own list (App::build_nav's, everything unfolded that a desktop shows flat) in this desktop's order. The
/// folders inside This PC and Network stay behind their own arrows.
pub fn arrange(os: Os, all: Vec<NavItem>, home: &str) -> Vec<NavItem> {
    let mut rest: Vec<Option<NavItem>> = all.into_iter().map(Some).collect();
    let mut out: Vec<NavItem> = Vec::new();
    let plain = |id: &str, label: &str, path: &str| NavItem { id: id.into(), label: label.into(), path: path.into(), kind: id.into(), ..Default::default() };
    for (heading, kinds) in groups(os) {
        for k in *kinds {
            let mut got: Vec<NavItem> = match *k {
                "home" => vec![plain("home", "Home", home)],
                "recent" => vec![plain("recent", "Recent", HOME_PAGE)],
                "gallery" => rest.iter().flatten().find(|q| slot(q) == "pictures").map(|q| plain("gallery", "Gallery", &q.path)).into_iter().collect(),
                "drive" => rest.iter_mut().filter(|q| q.as_ref().is_some_and(|q| slot(q) == "drive")).filter_map(Option::take).map(|mut q| {
                    if sv(&q.raw, "key") == "system" {
                        q.label = "Hearth drive".into();
                        if os != Os::Windows {
                            q.path = sv(&q.raw, "path");
                        }
                    }
                    q.tree.clear();
                    q
                }).collect(),
                k => rest.iter_mut().filter(|q| q.as_ref().is_some_and(|q| slot(q) == k)).filter_map(Option::take).collect(),
            };
            for q in &mut got {
                q.section = heading.to_string();
                q.depth = 0;
                q.pinned = false;
                if k == &"thispc" {
                    q.tree.clear();
                }
            }
            out.append(&mut got);
        }
    }
    // what's left: yours first (videos, pins, briefcases), then Network and Linux; Home once, and the drive's own folders
    // are inside it
    for mut q in rest.into_iter().flatten() {
        if matches!(q.id.as_str(), "start" | "thispc" | "c-users" | "c-pf" | "c-apps") {
            continue;
        }
        q.pinned = false;
        if q.section == "pc" {
            q.section = "~".into();
            out.push(q);
        } else {
            // beside your other folders, not after the drives
            let at = out.iter().rposition(|x| matches!(slot(x).as_str(), "desktop" | "documents" | "downloads" | "games" | "pictures" | "music" | "videos" | "folder" | "bookmark" | "briefcase")).map(|i| i + 1).unwrap_or(out.len());
            q.section = at.checked_sub(1).and_then(|i| out.get(i)).map(|x| x.section.clone()).unwrap_or_default();
            out.insert(at, q);
        }
    }
    out
}

/// How wide the list is: as you dragged it, else as the desktop's own.
pub fn side_w(a: &App) -> f32 {
    if a.prefs.get("navWidth").and_then(Value::as_f64).is_some() || a.show.split(',').any(|x| x == "widenav") {
        return a.nav_w;
    }
    let small = a.win.0 < 820.0;
    match theme::os() {
        Os::Hearth => a.nav_w,
        Os::Rise | Os::Android => if small { 188.0 } else { 236.0 },
        Os::Windows => if small { 176.0 } else { 219.0 },
        Os::Mac => if small { 176.0 } else { 213.0 },
        _ => if small { 172.0 } else { 200.0 },
    }
}

pub fn place_line(q: &NavItem) -> &'static str {
    match slot(q).as_str() {
        "start" | "home" => "home",
        "recent" => "clock",
        "gallery" | "pictures" => "image",
        "desktop" => "display",
        "downloads" => "download",
        "documents" => "file",
        "music" => "music",
        "videos" => "film",
        "games" => "pad",
        "thispc" => "display",
        "trash" => "trash",
        "tag" => "tag",
        "drive" => if q.raw.get("removable") == Some(&Value::Bool(true)) { "archive" } else { "drive" },
        "device" => match q.kind.as_str() {
            "phone" => "phone",
            "server" | "storage" => "server",
            _ if sv(&q.raw, "form") == "handheld" => "pad",
            _ => "share",
        },
        "network" => "globe",
        "linux" => "prompt",
        "briefcase" => "bc-briefcase",
        _ => "folder",
    }
}

/// The Windows 11 style colors its icons a little, a Mac all in the accent, the rest none.
fn place_tint(p: &Pal, os: Os, q: &NavItem) -> Color {
    let c = |r, g, b| {
        let c = Color::from_rgb8(r, g, b);
        if p.dark { c } else { Pal::mix(c, Color::BLACK, 0.34) }
    };
    match os {
        Os::Mac => p.accent,
        Os::Windows => match slot(q).as_str() {
            "start" => c(0xff, 0xa0, 0x5c),
            "gallery" | "pictures" => c(0x5f, 0xb8, 0xe6),
            "desktop" | "thispc" => c(0x62, 0xa0, 0xf2),
            "downloads" => c(0x84, 0xc6, 0x6e),
            "music" => c(0xf2, 0x70, 0x80),
            "games" => c(0x9d, 0x80, 0xf2),
            "device" => c(0x46, 0xc4, 0xac),
            _ => p.muted,
        },
        _ => p.text,
    }
}

/// How tall a row is.
fn row_h(os: Os) -> f32 {
    match os {
        Os::Rise | Os::Android => 50.0,
        Os::Windows => 33.0,
        Os::Mac => 31.0,
        Os::Gnome => 34.0,
        _ => 29.0,
    }
}

/// One line of the list: `here` the folder you're in, `lit` where the controller or the keys are, `over` something is
/// being dropped on it.
pub fn place<'a>(a: &'a App, q: &NavItem, here: bool, lit: bool, over: bool, arrow: Option<El<'a>>) -> El<'a> {
    let (p, os, h) = (a.p, theme::os(), row_h(theme::os()));
    let shaped = desk::shaped();
    let on = here || over;
    let ink = match os {
        Os::Rise | Os::Android if here => p.ink,
        Os::Plasma if here => p.ink,
        _ => p.text,
    };
    let tint = if ink == p.ink { p.ink } else if q.kind == "tag" && os != Os::Mac { crate::extras::tag_color(&q.label) } else { place_tint(&p, os, q) };
    let size = if shaped { 21.0 } else { 17.0 };
    let label = if shaped || (here && os == Os::Mac) { tm(q.label.clone(), if shaped { 16.0 } else { 14.0 }, ink) } else { t1(q.label.clone(), 14.0, ink) }.wrapping(iced::widget::text::Wrapping::None);
    let mut r = Row::new().align_y(iced::Center).push(gap(q.depth as f32 * 12.0, 1.0)).push(desk::icon(place_line(q), tint, size, 1.9)).push(gap(if shaped { 15.0 } else { 11.0 }, 1.0)).push(container(label).width(Length::Fill).clip(true));
    let n = if q.kind == "trash" { q.raw.get("count").and_then(Value::as_u64).filter(|n| *n > 0).map(|n| n.to_string()) } else { None };
    if let Some(n) = n.or_else(|| (q.id == "linux").then(|| q.sub.clone()).filter(|s| !s.is_empty())) {
        r = r.push(t1(n, 12.0, if ink == p.ink { p.ink } else { p.muted }));
    }
    if let Some(x) = arrow {
        r = r.push(x);
    }
    let radius = match os {
        Os::Rise | Os::Android => h / 2.0,
        Os::Windows => 4.0,
        Os::Plasma => 3.0,
        _ => 6.0,
    };
    let bg = match os {
        _ if !on => Color::TRANSPARENT,
        Os::Plasma => p.accent,
        _ => Pal::a(p.text, if os == Os::Mac { 0.14 } else { 0.15 }),
    };
    let left = if shaped { 19.0 } else if os == Os::Windows { 12.0 } else { 10.0 };
    let cell = container(r).padding(pad(0.0, 8.0, 0.0, left)).width(Length::Fill).height(Length::Fixed(h)).center_y(Length::Fixed(h));
    let ring = (lit || over).then_some((if ink == p.ink { p.text } else { p.accent }, 1.5));
    let cell: El = if shaped && here { cell.style(Fill::On.boxed(&p, radius)).into() } else { cell.style(ui::boxed(if bg.a > 0.0 && bg.a < 1.0 { bg } else { bg }, radius, ring)).into() };
    if here && os == Os::Windows {
        let mark = container(Space::new()).width(Length::Fixed(3.0)).height(Length::Fixed(16.0)).style(ui::boxed(p.accent, 1.5, None));
        return iced::widget::stack![cell, container(mark).height(Length::Fixed(h)).center_y(Length::Fixed(h))].into();
    }
    cell
}

/// What stands before a row that starts another group.
pub fn head<'a>(p: &Pal, first: bool, section: &str) -> Option<El<'a>> {
    match (theme::os(), section) {
        (_, "") => None,
        (Os::Mac | Os::Plasma, s) if s != "-" && s != "~" => Some(container(if theme::os() == Os::Mac { tm(s.to_string(), 12.0, p.muted) } else { t1(s.to_string(), 13.0, p.muted) }).padding(pad(if first { 2.0 } else { 13.0 }, 0.0, 5.0, 10.0)).into()),
        _ if first => None,
        _ => Some(container(hline::<Msg>(Pal::a(p.text, 0.1))).padding(pad(6.0, 6.0, 6.0, 6.0)).into()),
    }
}

// ------------------------------------------------------------------ where you are
/// Your own name, from the account; the home folder's when there is none.
pub fn you(home: &str) -> String {
    static N: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    N.get_or_init(|| {
        let user = std::env::var("USER").unwrap_or_default();
        let t = std::fs::read_to_string("/etc/passwd").unwrap_or_default();
        t.lines().find(|l| l.split(':').next() == Some(user.as_str())).and_then(|l| l.split(':').nth(4)).and_then(|g| g.split(',').next()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).unwrap_or_else(|| base(home))
    })
    .clone()
}

/// The place of yours a path is in, the deepest one (Documents for ~/Documents/Iron Horizon).
pub fn place_of(a: &App, path: &str) -> Option<(String, String)> {
    a.raw_places
        .iter()
        .filter(|q| sv(q, "section") == "places" && sv(q, "path").len() > 1 && sv(q, "path") != a.home && model::under(path, &sv(q, "path")))
        .max_by_key(|q| sv(q, "path").len())
        .map(|q| (sv(q, "label"), sv(q, "path")))
}

/// The address as this desktop writes it; None: view.rs's own.
pub fn crumbs(a: &App) -> Option<Vec<Crumb>> {
    let os = theme::os();
    if !on() || a.picking() || a.addr_linux() || a.in_trash() || !a.path.starts_with('/') || !model::under(&a.path, &a.home) {
        return None;
    }
    let (label, from) = match place_of(a, &a.path).filter(|_| matches!(os, Os::Plasma | Os::Mac)) {
        Some(x) => x,
        None => (if os == Os::Windows { you(&a.home) } else { "Home".into() }, a.home.clone()),
    };
    let mut at = from.clone();
    let mut out = vec![Crumb { label, path: from.clone() }];
    for part in a.path.get(from.len()..).unwrap_or("").split('/').filter(|s| !s.is_empty()) {
        at = format!("{at}/{part}");
        out.push(Crumb { label: part.into(), path: at.clone() });
    }
    Some(out)
}
/// The icon the address starts with.
pub fn lead(a: &App) -> &'static str {
    match theme::os() {
        Os::Windows if !a.on_home() => "display",
        Os::Plasma => a.places.iter().filter(|q| q.path.len() > 1 && model::under(&a.path, &q.path)).max_by_key(|q| q.path.len()).map(place_line).unwrap_or("home"),
        _ if a.in_trash() => "trash",
        _ if a.path == THIS_PC || drive::is_c_path(&a.path) => "display",
        _ => "home",
    }
}

// ------------------------------------------------------------------ files
fn three_d(name: &str) -> bool {
    let n = name.to_lowercase();
    [".glb", ".gltf", ".stl", ".obj", ".3mf", ".fbx", ".step", ".stp", ".blend"].iter().any(|x| n.ends_with(x))
}
/// A file's line icon.
pub fn file_line(e: &Entry) -> &'static str {
    match model::kind_of(e) {
        "folder" => "folder",
        "image" => "image",
        "video" => "film",
        "audio" => "music",
        "archive" => "archive",
        "app" => "window",
        "disc" => "contrast",
        _ if three_d(&e.name) => "cube",
        _ => "file",
    }
}
/// What kind of file it is in a word or two, as the Windows 11 and Mac styles' lists say it.
pub fn kind_word(e: &Entry) -> String {
    if e.cv.is_some() {
        return model::kind_name(e);
    }
    let low = e.name.to_lowercase();
    match model::kind_of(e) {
        "folder" => "Folder".into(),
        "image" => "Picture".into(),
        "video" => "Video".into(),
        "audio" => "Sound".into(),
        "archive" => "Archive".into(),
        _ if three_d(&e.name) => "3D model".into(),
        _ if low.ends_with(".md") => "Markdown".into(),
        _ if low.ends_with(".pdf") => "PDF".into(),
        "doc" => "Document".into(),
        "text" => "Text".into(),
        _ => model::kind_name(e),
    }
}
/// 12/25/2026 5:12 PM (25/12/2026 17:12 where that's how it's written).
pub fn stamp(ts: i64) -> String {
    if ts <= 0 {
        return String::new();
    }
    let t = hearth_ui::time::local(ts);
    static US: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let us = *US.get_or_init(|| us_dates(["LC_ALL", "LC_TIME", "LANG"].iter().filter_map(|k| std::env::var(k).ok()).find(|v| !v.is_empty()).as_deref()));
    if us {
        format!("{}/{}/{} {}", t.mon + 1, t.day, t.year, hearth_ui::time::clock(ts))
    } else {
        format!("{:02}/{:02}/{} {:02}:{:02}", t.day, t.mon + 1, t.year, t.hour, t.min)
    }
}
pub fn us_dates(locale: Option<&str>) -> bool {
    locale.map(|l| l.starts_with("en_US") || l.starts_with('C') || l == "POSIX").unwrap_or(true)
}

/// The picture on a folder, by its name.
fn emblem(name: &str) -> &'static str {
    match name.to_lowercase().as_str() {
        "desktop" => "display",
        "documents" => "doc",
        "downloads" | "to print" => "download",
        "games" => "pad",
        "music" => "music",
        "pictures" | "photos" | "screenshots" => "image",
        "videos" => "play",
        "mods" | "models" | "made lately" => "cube",
        "saves" | "saved games" | "public" | "shared" => "share",
        "notes" => "doc",
        "books" => "books",
        "truck" => "drive",
        _ => "folder",
    }
}
/// What a file or folder looks like in the grid of GNOME, KDE, the new Hearth look and the Android style, in a `w` x `h`
/// box; None: view.rs's own.
pub fn grid_icon<'a>(a: &'a App, e: &Entry, w: f32, h: f32) -> Option<El<'a>> {
    let p = a.p;
    let os = theme::os();
    if !matches!(os, Os::Gnome | Os::Plasma | Os::Rise | Os::Android) || e.briefcase.is_object() || e.cv.as_ref().is_some_and(|c| c.lock) {
        return None;
    }
    if e.dir {
        return Some(if desk::shaped() { desk::tile(&p, emblem(&e.name), Fill::Raised, h) } else { desk::folder(&p, emblem(&e.name), w, h) });
    }
    if desk::shaped() {
        return Some(desk::tile(&p, file_line(e), if three_d(&e.name) { Fill::Second } else { Fill::Card }, h));
    }
    // a sheet of paper with what it is
    let line = file_line(e);
    let c = match line {
        "cube" => Color::from_rgb8(0xe0, 0x6a, 0x30),
        "image" => Color::from_rgb8(0x3f, 0x9c, 0x72),
        "music" | "film" => Color::from_rgb8(0x8a, 0x62, 0xc8),
        _ => Color::from_rgb8(0x3f, 0x8c, 0xd2),
    };
    let sheet = container(desk::icon::<Msg>(line, c, h * 0.46, 1.9)).center_x(Length::Fixed(h * 0.94)).center_y(Length::Fixed(h)).style(ui::boxed(Color::WHITE, 4.0, Some((Color::from_rgb8(0xd4, 0xd8, 0xdc), 1.0))));
    Some(container(sheet).center_x(Length::Fixed(w)).into())
}

/// The Windows 11 style's and a Mac's small icons in a list.
pub fn list_icon<'a>(p: &Pal, e: &Entry, size: f32, ink: Color) -> Option<El<'a>> {
    match theme::os() {
        Os::Hearth => None,
        _ if e.briefcase.is_object() => None,
        Os::Windows if e.dir => Some(desk::folder_small(size + 3.0)),
        Os::Windows => Some(desk::icon(file_line(e), if ink == p.ink { ink } else if p.dark { Color::from_rgb8(0x9f, 0xc0, 0xf4) } else { Color::from_rgb8(0x2f, 0x66, 0xb0) }, size + 1.0, 1.9)),
        _ => Some(desk::icon(file_line(e), ink, size + 1.0, 1.9)),
    }
}

// ------------------------------------------------------------------ Home in the new Hearth look and the Android style
/// A folder on Home: its name, where it is, its picture, how much is in it, when something in it last changed.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Card {
    pub label: String,
    pub path: String,
    pub kind: String,
    pub say: String,
    pub at: i64,
}

fn group_digits(n: usize) -> String {
    let s = n.to_string();
    let mut o = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            o.push(',');
        }
        o.push(c);
    }
    o
}

/// How many files are in a folder and all it holds, how big they are and the newest change; None when it's more than
/// this looks through (it never keeps a drive busy for a number).
fn measure(dir: &str) -> (Option<(usize, u64)>, i64) {
    const MOST: usize = 60_000;
    let (mut n, mut size, mut at, mut seen) = (0usize, 0u64, 0i64, 0usize);
    let mut todo = vec![std::path::PathBuf::from(dir)];
    let start = std::time::Instant::now();
    while let Some(d) = todo.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            if e.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            seen += 1;
            if seen > MOST || start.elapsed().as_millis() > 2500 {
                return (None, at);
            }
            let Ok(m) = std::fs::symlink_metadata(e.path()) else { continue };
            use std::os::unix::fs::MetadataExt;
            if m.is_dir() {
                todo.push(e.path());
            } else if m.is_file() {
                n += 1;
                at = at.max(m.mtime());
                size += m.len();
            }
        }
    }
    (Some((n, size)), at)
}

/// The eight folders on Home: Games and Pictures, what you pinned, your saves, the folders in Documents you changed
/// last, then Music, Videos and the rest of your folders.
pub fn cards(quick: Vec<(String, String, String)>, docs: Option<String>) -> Vec<Card> {
    let known = |k: &str| quick.iter().filter(|q| q.2 == k).cloned().collect::<Vec<_>>();
    let mut list = known("games");
    list.extend(known("pictures"));
    list.extend(quick.iter().filter(|q| !matches!(q.2.as_str(), "games" | "pictures" | "music" | "videos" | "desktop" | "documents" | "downloads")).cloned());
    if let Some(d) = docs {
        let mut own: Vec<(i64, (String, String, String))> = std::fs::read_dir(&d)
            .map(|rd| rd.flatten().filter(|e| e.path().is_dir() && !e.file_name().to_string_lossy().starts_with('.')).map(|e| {
                use std::os::unix::fs::MetadataExt;
                (e.metadata().map(|m| m.mtime()).unwrap_or(0), (e.file_name().to_string_lossy().to_string(), e.path().to_string_lossy().to_string(), "folder".to_string()))
            }).collect())
            .unwrap_or_default();
        own.sort_by(|a, b| b.0.cmp(&a.0));
        list.extend(own.into_iter().map(|x| x.1).take(4));
    }
    for k in ["music", "videos", "downloads", "documents", "desktop"] {
        list.extend(known(k));
    }
    let mut out: Vec<Card> = Vec::new();
    for (label, path, kind) in list {
        if out.len() == 8 {
            break;
        }
        if path.is_empty() || out.iter().any(|c| c.path == path) || !std::path::Path::new(&path).is_dir() {
            continue;
        }
        let (got, at) = measure(&path);
        let say = match got {
            Some((_, size)) if kind == "games" && size > 0 => model::fmt_space(size),
            Some((n, _)) => group_digits(n),
            None => String::new(),
        };
        out.push(Card { label, path, kind, say, at });
    }
    out
}

/// Reads the cards on a thread of its own.
pub fn read_cards(a: &App) -> iced::Task<Msg> {
    if !desk::shaped() || a.picking() {
        return iced::Task::none();
    }
    let quick: Vec<(String, String, String)> = a.quick_access().iter().map(|q| (q.label.clone(), q.path.clone(), q.kind.clone())).collect();
    let docs = a.raw_places.iter().find(|q| sv(q, "kind") == "documents").map(|q| sv(q, "path"));
    let (tx, rx) = futures::channel::oneshot::channel();
    let _ = std::thread::Builder::new().name("hearth-files-cards".into()).spawn(move || {
        let _ = tx.send(cards(quick, docs));
    });
    iced::Task::perform(async move { rx.await.unwrap_or_default() }, Msg::Cards)
}

/// The two folders that changed last are the lit ones.
pub fn lit_cards(l: &[Card]) -> Vec<usize> {
    let mut v: Vec<usize> = (0..l.len()).filter(|i| l[*i].at > 0).collect();
    v.sort_by_key(|i| std::cmp::Reverse(l[*i].at));
    v.truncate(2);
    v
}

/// 12 min ago, 1 hour ago, Yesterday, Dec 3.
pub fn ago(ts: i64, now: i64) -> String {
    if ts <= 0 {
        return String::new();
    }
    let s = (now - ts).max(0);
    let (t, n, y) = (hearth_ui::time::local(ts), hearth_ui::time::local(now), hearth_ui::time::local(now - 86_400));
    let same = |a: &hearth_ui::time::Tm, b: &hearth_ui::time::Tm| a.year == b.year && a.mon == b.mon && a.day == b.day;
    if s < 60 {
        "Just now".into()
    } else if s < 3600 {
        format!("{} min ago", s / 60)
    } else if same(&t, &n) {
        format!("{} ago", model::plural((s / 3600) as usize, "hour", "hours"))
    } else if same(&t, &y) {
        "Yesterday".into()
    } else if t.year == n.year {
        hearth_ui::time::day(ts)
    } else {
        format!("{}, {}", hearth_ui::time::day(ts), t.year)
    }
}

fn card_h() -> f32 {
    150.0
}
/// Where Recent's first row is on that page (App::home_top).
pub fn home_top(a: &App) -> f32 {
    let per = per_row(a.area.get().0);
    a.cards.len().div_ceil(per) as f32 * (card_h() + 12.0) + 52.0
}
fn per_row(w: f32) -> usize {
    ((w / 215.0).floor() as usize).clamp(2, 4)
}

pub fn home_page(a: &App) -> El<'_> {
    let p = a.p;
    responsive(move |size: Size| {
        a.area.set((size.width, size.height));
        a.cols.set(1);
        let per = per_row(size.width);
        let w = ((size.width - 20.0 - 12.0 * (per as f32 - 1.0)) / per as f32).floor();
        let lit = lit_cards(&a.cards);
        let mut col = Column::new().spacing(12.0).padding(pad(0.0, 20.0, 20.0, 0.0));
        for (r, chunk) in a.cards.chunks(per).enumerate() {
            let mut line = Row::new().spacing(12.0);
            for (i, c) in chunk.iter().enumerate() {
                let n = r * per + i;
                let on = lit.contains(&n);
                // (every third of the others in the second color, as the boards mix them)
                let fill = if on { Fill::On } else if n % 5 == 2 { Fill::Second } else { Fill::Raised };
                let pic = match c.kind.as_str() {
                    "games" => "pad",
                    "pictures" => "image",
                    "music" => "music",
                    "videos" => "film",
                    "downloads" => "download",
                    "documents" => "file",
                    "desktop" => "display",
                    _ => emblem(&c.label),
                };
                let foot = row![container(tm(c.label.clone(), 15.0, p.text).wrapping(iced::widget::text::Wrapping::None)).width(Length::Fill).clip(true), t1(c.say.clone(), 14.0, p.muted)].spacing(8.0).align_y(iced::Center);
                let inner = column![desk::tile(&p, pic, fill, 52.0), Space::new().height(Length::Fill), foot];
                let bx = container(inner).padding(pad(17.0, 20.0, 15.0, 20.0)).width(Length::Fixed(w)).height(Length::Fixed(card_h()));
                let back = if on { Fill::Raised } else { Fill::Card };
                line = line.push(mouse_area(bx.style(back.boxed(&p, p.r(9.0)))).on_press(Msg::Quick(c.path.clone())).on_middle_press(Msg::QuickMiddle(c.path.clone())).interaction(mouse::Interaction::Pointer));
            }
            col = col.push(line);
        }
        let mut list = Column::new().spacing(2.0).push(container(tb("Recent", 20.0, p.text).font(desk::wide())).padding(pad(0.0, 0.0, 6.0, 12.0)));
        if a.entries.is_empty() {
            list = list.push(container(t1(if a.query.is_empty() { "Files you open show up here." } else { "No recent file matches." }, 14.0, p.muted)).padding(pad(6.0, 0.0, 8.0, 12.0)));
        }
        let now = hearth_ui::time::now();
        for (i, e) in a.entries.iter().enumerate() {
            let sel = a.marked.contains(&e.path) || (a.marked.is_empty() && i == a.cur && a.has_focus_sel());
            let opened = model::parse_iso(&e.opened);
            let r = row![desk::icon(file_line(e), p.text, 20.0, 1.9), container(tm(model::shown_name(e, a.show_ext), 15.0, p.text).wrapping(iced::widget::text::Wrapping::None)).width(Length::Fill).clip(true), t1(ago(if opened > 0 { opened } else { e.mtime }, now), 14.0, p.muted)]
                .spacing(15.0)
                .align_y(iced::Center)
                .padding(pad(0.0, 12.0, 0.0, 12.0));
            let bg = if sel { Pal::a(p.text, 0.1) } else { Color::TRANSPARENT };
            let bx = container(r).width(Length::Fill).height(Length::Fixed(44.0)).center_y(Length::Fixed(44.0)).style(ui::boxed(bg, 16.0, None));
            list = list.push(mouse_area(bx).on_press(Msg::Press(i)).on_right_press(Msg::Right(i)).on_middle_press(Msg::Middle(i)));
        }
        col = col.push(container(list).padding(pad(16.0, 10.0, 10.0, 10.0)).width(Length::Fill).style(Fill::Card.boxed(&p, p.r(9.0))));
        scrollable(mouse_area(col).on_press(Msg::BgPress)).id(crate::app::SCROLL_ID).on_scroll(|v| Msg::Scrolled(v.absolute_offset().y)).height(Length::Fill).width(Length::Fill).into()
    })
    .into()
}

/// The top row of those two looks: the app's mark and name over the list, the search over the page, the window's buttons.
pub fn shaped_bar(a: &App) -> El<'_> {
    let p = a.p;
    let place = if a.found.is_some() { format!("Found “{}”", a.found_query) } else if a.on_home() || a.on_this_pc() { "Search this PC".into() } else { format!("Search {}", a.title_of(&a.path)) };
    let field = text_input(&place, &a.search_text).id(crate::app::SEARCH_ID).on_input(Msg::SearchText).on_submit(Msg::SearchGo).size(15.0).padding(pad(6.0, 6.0, 6.0, 0.0)).style(move |_: &iced::Theme, _| text_input::Style {
        background: iced::Background::Color(Color::TRANSPARENT),
        border: iced::Border::default(),
        icon: p.muted,
        placeholder: p.muted,
        value: p.text,
        selection: Pal::a(p.accent, 0.35),
    });
    let mut s = Row::new().spacing(13.0).align_y(iced::Center).push(desk::icon("search", p.text, 20.0, 1.9)).push(field);
    if !a.search_text.is_empty() || a.found.is_some() {
        s = s.push(mouse_area(container(ico::<Msg>(Ic::Close, p.muted, 14.0)).padding(6.0)).on_press(Msg::SearchClear).interaction(mouse::Interaction::Pointer));
    }
    let search = container(s).padding(pad(0.0, 14.0, 0.0, 20.0)).width(Length::Fill).height(Length::Fixed(50.0)).center_y(Length::Fixed(50.0)).style(Fill::Card.boxed(&p, 25.0));
    let small = a.win.0 < 820.0;
    let mut name = Row::new().spacing(13.0).align_y(iced::Center).push(desk::tile(&p, "folder", Fill::On, 50.0));
    if !small {
        name = name.push(tb("Files", 25.0, p.text).font(desk::wide()));
    }
    let name = container(name).width(Length::Fixed(if small { 70.0 } else { side_w(a) }));
    let (left, right) = ui::frame_buttons(&p, Some(Msg::Minimize), Msg::Maximize, Msg::Close, 60.0, Space::new().into());
    let r = row![left, name, search, gap(8.0, 1.0), right].align_y(iced::Center);
    ui::drag_band(container(r).padding(pad(15.0, 12.0, 10.0, 20.0)).width(Length::Fill), Msg::Drag, Msg::Maximize)
}

/// Those two looks' row over an open folder: back, forward, where you are, how it's shown, the folder's menu.
pub const FOLDER_ROW: &[&str] = &["back", "forward", "address", "sortdl", "views", "new", "more"];

// ------------------------------------------------------------------ a Mac's preview, and what a 3D model holds
/// A 3D model's size (in the file's own meters) and how many points it has, from a .glb's own description.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Model3d {
    pub w: f32,
    pub h: f32,
    pub points: u64,
}
pub fn model3d(path: &str) -> Option<Model3d> {
    use std::io::Read;
    if !path.to_lowercase().ends_with(".glb") {
        return None;
    }
    let mut f = std::fs::File::open(path).ok()?;
    let mut head = [0u8; 20];
    f.read_exact(&mut head).ok()?;
    let word = |i: usize| u32::from_le_bytes([head[i], head[i + 1], head[i + 2], head[i + 3]]);
    // "glTF", then the first piece: its length and "JSON"
    if &head[0..4] != b"glTF" || &head[16..20] != b"JSON" || word(12) > 32 * 1024 * 1024 {
        return None;
    }
    let mut j = vec![0u8; word(12) as usize];
    f.read_exact(&mut j).ok()?;
    model3d_of(&serde_json::from_slice(&j).ok()?)
}
fn model3d_of(v: &Value) -> Option<Model3d> {
    let acc = v.get("accessors")?.as_array()?;
    let (mut lo, mut hi, mut n) = ([f64::MAX; 3], [f64::MIN; 3], 0u64);
    let mut seen = std::collections::HashSet::new();
    for pr in v.get("meshes")?.as_array()?.iter().filter_map(|m| m.get("primitives")?.as_array()).flatten() {
        let Some(i) = pr.get("attributes").and_then(|a| a.get("POSITION")).and_then(Value::as_u64) else { continue };
        if !seen.insert(i) {
            continue;
        }
        let Some(x) = acc.get(i as usize) else { continue };
        n += x.get("count").and_then(Value::as_u64).unwrap_or(0);
        for (k, out, least) in [("min", &mut lo, true), ("max", &mut hi, false)] {
            for (o, q) in out.iter_mut().zip(x.get(k).and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_f64)) {
                *o = if least { o.min(q) } else { o.max(q) };
            }
        }
    }
    (n > 0 && lo[0] <= hi[0]).then(|| Model3d { w: (hi[0] - lo[0]) as f32, h: (hi[1] - lo[1]) as f32, points: n })
}
/// 11.8 × 6.9 in; feet for something bigger than a person.
pub fn inches(w: f32, h: f32) -> String {
    let (a, b) = (w * 39.3701, h * 39.3701);
    if a.max(b) >= 96.0 { format!("{:.1} × {:.1} ft", a / 12.0, b / 12.0) } else { format!("{a:.1} × {b:.1} in") }
}

/// The file that's picked, big, with its name and what's known of it: a Mac's last column.
pub fn preview(a: &App) -> Option<El<'_>> {
    let p = a.p;
    let e = a.current().filter(|e| !e.dir && a.has_focus_sel() && a.marked.len() < 2)?;
    let th = a.thumbs.get(&e.path);
    let pic: El = match th.and_then(|t| t.1.as_ref()) {
        Some(h) => iced::widget::Image::<iced::widget::image::Handle>::new(h.clone()).width(Length::Fixed(190.0)).height(Length::Fixed(170.0)).content_fit(iced::ContentFit::Cover).border_radius(p.r(9.0)).into(),
        None => container(desk::icon::<Msg>(file_line(e), p.accent, 72.0, 1.5)).center_x(Length::Fixed(190.0)).center_y(Length::Fixed(170.0)).style(ui::boxed(Pal::mix(p.bg, p.accent, 0.12), p.r(9.0), None)).into(),
    };
    let mut rows: Vec<(&str, String)> = vec![("Made", model::fmt_date(e.mtime, true))];
    match (&a.model3d, th.filter(|t| t.2 > 0)) {
        (Some((path, Some(m))), _) if *path == e.path => {
            rows.push(("Size", inches(m.w, m.h)));
            rows.push(("Points", group_digits(m.points as usize)));
        }
        (_, Some(t)) => rows.push(("Size", format!("{} × {}", t.2, t.3))),
        _ => {}
    }
    if !e.tags.is_empty() {
        rows.push(("Tags", e.tags.join(", ")));
    }
    let mut c = Column::new().align_x(iced::Center).push(pic).push(gap(1.0, 13.0)).push(tb(ui::fit(&e.name, 34), 17.0, p.text)).push(gap(1.0, 10.0)).push(t1(format!("{}, {}", kind_word(e), model::fmt_size(e.size)), 14.5, p.muted)).push(gap(1.0, 16.0));
    let n = rows.len();
    for (i, (k, v)) in rows.into_iter().enumerate() {
        c = c.push(container(row![t1(k, 13.0, p.muted), Space::new().width(Length::Fill), t1(v, 13.0, p.text)]).padding(pad(6.0, 0.0, 6.0, 0.0)));
        if i + 1 < n {
            c = c.push(hline::<Msg>(p.line));
        }
    }
    Some(container(scrollable(c.padding(pad(22.0, 22.0, 22.0, 22.0)).width(Length::Fill))).width(Length::Fill).height(Length::Fill).into())
}

// ------------------------------------------------------------------ KDE: the path over each pane, how big the icons are
/// The bar over a pane: its place's icon, then the folders, the last one bold.
pub fn pane_head<'a>(a: &'a App) -> El<'a> {
    let p = a.p;
    container(crate::view::address_plain(a)).padding(pad(0.0, 8.0, 0.0, 6.0)).width(Length::Fill).height(Length::Fixed(34.0)).center_y(Length::Fixed(34.0)).style(ui::boxed(Pal::mix(p.bg, p.panel, 0.6), 0.0, None)).into()
}
/// The other pane's: the same words for a path that isn't the folder you're in.
pub fn path_words(a: &App, path: &str) -> (&'static str, Vec<String>) {
    let best = a.places.iter().filter(|q| q.path.len() > 1 && q.path.starts_with('/') && model::under(path, &q.path)).max_by_key(|q| q.path.len());
    match best {
        Some(q) => {
            let mut v = vec![q.label.clone()];
            v.extend(path.get(q.path.len()..).unwrap_or("").split('/').filter(|s| !s.is_empty()).map(String::from));
            (place_line(q), v)
        }
        None => ("drive", path.split('/').filter(|s| !s.is_empty()).map(String::from).collect()),
    }
}

/// The sizes the slider goes through.
const SIZES: [View; 4] = [View::Small, View::Grid, View::Large, View::XLarge];
pub fn size_slider(a: &App) -> Option<El<'_>> {
    let p = a.p;
    let at = SIZES.iter().position(|v| *v == a.shown_view())?;
    let s = iced::widget::slider(0..=3u8, at as u8, |v| Msg::SetView(SIZES[(v as usize).min(3)])).width(Length::Fixed(120.0)).height(18.0).style(move |_: &iced::Theme, _| iced::widget::slider::Style {
        rail: iced::widget::slider::Rail { backgrounds: (p.accent.into(), Pal::mix(p.panel, p.text, 0.18).into()), width: 5.0, border: iced::border::rounded(2.5) },
        handle: iced::widget::slider::Handle { shape: iced::widget::slider::HandleShape::Circle { radius: 7.0 }, background: Color::WHITE.into(), border_width: 1.0, border_color: Pal::mix(p.panel, p.text, 0.4) },
    });
    Some(s.into())
}
/// 4 folders, 4 files (7.1 MB)
pub fn counts(l: &[Entry]) -> String {
    let (d, f) = (l.iter().filter(|e| e.dir).count(), l.iter().filter(|e| !e.dir).count());
    let size: u64 = l.iter().filter(|e| !e.dir).map(|e| e.size).sum();
    let mut v = Vec::new();
    if d > 0 {
        v.push(model::plural(d, "folder", "folders"));
    }
    if f > 0 || d == 0 {
        v.push(format!("{} ({})", model::plural(f, "file", "files"), model::fmt_size(size)));
    }
    v.join(", ")
}

/// A press on a round or plain icon button of these bars.
pub fn press<'a>(a: &App, name: &'static str, lit: bool, msg: Msg) -> El<'a> {
    let p = a.p;
    let bg = if lit { Pal::a(p.text, 0.12) } else { Color::TRANSPARENT };
    let (s, r) = if desk::shaped() { (40.0, 20.0) } else { (31.0, 6.0) };
    let bx = container(desk::icon::<Msg>(name, p.text, if desk::shaped() { 19.0 } else { 17.0 }, 1.9)).center_x(Length::Fixed(s)).center_y(Length::Fixed(s.min(34.0).max(if desk::shaped() { 40.0 } else { 28.0 })));
    let bx = if desk::shaped() { bx.style(Fill::Card.boxed(&p, r)) } else { bx.style(ui::boxed(bg, r, None)) };
    mouse_area(bx).on_press(msg).interaction(mouse::Interaction::Pointer).into()
}

/// Keys and the controller go through the list's rows as before (App::place_index): which one they're on.
pub fn at(a: &App, i: usize) -> bool {
    a.zone == Zone::Places && a.place_index == i
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn item(id: &str, kind: &str, section: &str, raw: Value) -> NavItem {
        NavItem { id: id.into(), label: id.into(), path: format!("/home/me/{id}"), kind: kind.into(), section: section.into(), raw, ..Default::default() }
    }
    fn all() -> Vec<NavItem> {
        let f = |k: &str| item(k, k, "folders", json!({ "section": "places" }));
        vec![
            item("start", "start", "start", Value::Null), item("trash", "trash", "start", Value::Null),
            f("desktop"), f("downloads"), f("documents"), f("pictures"), f("music"), f("videos"), f("games"),
            item("Truck", "bookmark", "folders", json!({ "section": "bookmarks" })),
            item("tag:Print this", "tag", "folders", json!({ "tag": "Print this" })),
            item("thispc", "thispc", "pc", Value::Null),
            item("sys", "system", "pc", json!({ "section": "drives", "key": "system", "path": "/" })), item("c-users", "folder", "pc", Value::Null),
            item("netroot", "network", "pc", Value::Null),
            item("chris-hearth", "device", "pc", json!({ "section": "devices" })),
            item("linux", "linux", "pc", Value::Null),
        ]
    }
    fn ids(os: Os) -> Vec<String> {
        arrange(os, all(), "/home/me").iter().map(|q| q.id.clone()).collect()
    }

    #[test]
    fn each_desktops_list_as_drawn_and_nothing_lost() {
        assert_eq!(ids(Os::Windows)[..11], ["start", "gallery", "desktop", "downloads", "documents", "pictures", "music", "games", "videos", "Truck", "tag:Print this"].map(String::from));
        assert_eq!(ids(Os::Mac)[..5], ["desktop", "documents", "downloads", "games", "pictures"].map(String::from));
        assert_eq!(ids(Os::Gnome)[..3], ["home", "recent", "trash"].map(String::from));
        assert_eq!(ids(Os::Plasma)[..5], ["home", "desktop", "documents", "downloads", "games"].map(String::from));
        for os in [Os::Windows, Os::Mac, Os::Gnome, Os::Plasma, Os::Rise, Os::Android] {
            let l = ids(os);
            for q in ["desktop", "videos", "Truck", "sys", "chris-hearth", "netroot", "linux"] {
                assert_eq!(l.iter().filter(|x| *x == q).count(), 1, "{q} in {os:?}: {l:?}");
            }
            assert!(!l.iter().any(|x| x == "c-users"), "inside the drive");
        }
        let mac = arrange(Os::Mac, all(), "/home/me");
        assert_eq!(mac.iter().find(|q| q.id == "sys").map(|q| (q.label.as_str(), q.path.as_str(), q.section.as_str())), Some(("Hearth drive", "/", "Places")));
        assert_eq!(mac.iter().find(|q| q.kind == "tag").map(|q| q.section.as_str()), Some("Tags"));
    }

    #[test]
    fn words() {
        assert_eq!(group_digits(2318), "2,318");
        assert_eq!(group_digits(86), "86");
        assert_eq!(inches(0.3, 0.175), "11.8 × 6.9 in");
        let now = 1_766_700_000;
        assert_eq!(ago(now - 720, now), "12 min ago");
        assert_eq!(ago(now - 20, now), "Just now");
        assert!(us_dates(Some("en_US.UTF-8")) && us_dates(None) && !us_dates(Some("de_DE.UTF-8")));
        let e = |n: &str| Entry { name: n.into(), size: 10, ..Default::default() };
        assert_eq!((kind_word(&e("a.glb")).as_str(), file_line(&e("a.glb"))), ("3D model", "cube"));
        assert_eq!(counts(&[Entry { dir: true, ..Default::default() }, e("a.txt")]), "1 folder, 1 file (10 bytes)");
        for n in ["Desktop", "Games", "Mods", "Truck", "Anything"] {
            assert!(desk::has_icon(emblem(n)));
        }
    }

    #[test]
    fn a_models_size_and_points() {
        let v = json!({ "meshes": [{ "primitives": [{ "attributes": { "POSITION": 0 } }, { "attributes": { "POSITION": 1 } }, { "attributes": { "POSITION": 0 } }] }],
            "accessors": [{ "count": 100, "min": [-0.1, 0.0, 0.0], "max": [0.2, 0.1, 0.0] }, { "count": 20, "min": [0.0, 0.0, 0.0], "max": [0.1, 0.175, 0.0] }] });
        let m = model3d_of(&v).unwrap();
        assert_eq!(m.points, 120, "a piece used twice counts once");
        assert_eq!(inches(m.w, m.h), "11.8 × 6.9 in");
        assert_eq!(model3d_of(&json!({ "meshes": [] , "accessors": []})), None);
    }

    #[test]
    fn homes_cards() {
        let d = std::env::temp_dir().join(format!("hearth-files-cards-{}", std::process::id()));
        let at = |n: &str| d.join(n).to_string_lossy().to_string();
        for n in ["Games", "Pictures", "Documents/Iron Horizon", "Music"] {
            std::fs::create_dir_all(d.join(n)).unwrap();
        }
        std::fs::write(d.join("Pictures/a.png"), "x").unwrap();
        let quick = ["Music", "Pictures", "Games", "Documents"].map(|n| (n.to_string(), at(n), n.to_lowercase())).to_vec();
        let c = cards(quick, Some(at("Documents")));
        assert_eq!(c.iter().map(|x| x.label.as_str()).collect::<Vec<_>>(), ["Games", "Pictures", "Iron Horizon", "Music", "Documents"]);
        assert_eq!(c[1].say, "1");
        assert_eq!(lit_cards(&c).len(), 1, "only what has something in it is lit: {c:?}");
        let _ = std::fs::remove_dir_all(d);
    }
}
