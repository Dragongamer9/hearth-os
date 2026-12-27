//! The Mod Manager's pages, one per board (docs/mockups/mod-manager): a game's mods (01), Add mods (02), Find mods
//! (03), Updates and going back (04), Crashes (05), Describe it (06), the controller view (07) and Every game (08),
//! with Modlists, Organizer instances, Accounts and Settings as Hearth Mods had them. Each card is a block.

use crate::{back, logic, more, now, pad, sources, App, Msg, Page};
use hearth_oss_kit_a::{self as k, Ch, Sz, Tag, E};
use hearth_ui::ui::{self, t, tb};
use hearth_ui::Pal;
use iced::widget::text::Wrapping;
use iced::widget::{column, container, mouse_area, row, scrollable, stack, Column, Row, Space};
use iced::{Color, Length, Task, Theme};
use serde_json::{json, Value};

const MONO: iced::Font = iced::Font::with_name("DejaVu Sans Mono");

fn s(v: &Value) -> String {
    match v {
        Value::String(x) => x.clone(),
        Value::Null => String::new(),
        o => o.to_string(),
    }
}
/// A plugin's missing masters as (master, why): the organizer's {"master", "why"} objects (a plain name counts as
/// "missing").
pub fn missing_of(p: &Value) -> Vec<(String, String)> {
    p["missing"].as_array().map(|a| a.iter().filter_map(|x| match x {
        Value::String(m) => Some((m.clone(), "missing".to_string())),
        Value::Object(_) => x["master"].as_str().map(|m| (m.to_string(), x["why"].as_str().unwrap_or("missing").to_string())),
        _ => None,
    }).collect()).unwrap_or_default()
}
fn n(v: &Value) -> u64 {
    v.as_u64().unwrap_or(0)
}
fn gap<'a>(h: f32) -> E<'a, Msg> {
    k::gap(1.0, h)
}
fn commas(x: u64) -> String {
    k::commas(x)
}

/// A game's picture: its colours (art isn't drawn in the side, as on the boards).
pub fn colours(title: &str) -> (Color, Color) {
    let l = title.to_lowercase();
    let pick = |a: &str, b: &str| (k::rgb(a), k::rgb(b));
    if l.contains("skyrim") {
        pick("#5a6a86", "#1d2333")
    } else if l.contains("fallout") {
        pick("#6a7a3a", "#1e2614")
    } else if l.contains("cyberpunk") {
        pick("#d8b83a", "#6a1d4a")
    } else if l.contains("baldur") {
        pick("#8a3a6a", "#2a0d24")
    } else if l.contains("stardew") {
        pick("#5aa84a", "#1d3a14")
    } else if l.contains("valheim") {
        pick("#3a5a86", "#0d1a2a")
    } else if l.contains("minecraft") {
        pick("#4a8a3a", "#1a3a14")
    } else if l.contains("middle-earth") || l.contains("bfme") {
        pick("#8a7a4a", "#2a2414")
    } else {
        let h = title.bytes().fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32));
        let pal = [("#3a6aa8", "#0d1424"), ("#c8a050", "#3a2a10"), ("#a85a3a", "#2a120a"), ("#7a4aa8", "#1a0d2a")];
        let (x, y) = pal[(h as usize) % pal.len()];
        pick(x, y)
    }
}

/// Where a Wabbajack list's own picture is kept (fetched by main.rs modlist_pictures), without its ending: the file is
/// <this>.png / .jpg / .webp / .gif, named by what the picture really is (iced reads a picture by its file's ending, and
/// tiny-skia stops the whole app on one it can't read).
pub fn modlist_pic_base(l: &Value) -> std::path::PathBuf {
    let id = s(&l["id"]);
    let id = if id.is_empty() { s(&l["title"]) } else { id };
    let safe: String = id.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    back::own_dir().join("modlist-pictures").join(safe)
}

pub const PIC_KINDS: [&str; 4] = ["png", "jpg", "webp", "gif"];

/// The ending a picture's first bytes say it is (None: not a picture iced can draw).
pub fn pic_kind(head: &[u8]) -> Option<&'static str> {
    if head.starts_with(&[0x89, b'P', b'N', b'G']) {
        Some("png")
    } else if head.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("jpg")
    } else if head.starts_with(b"GIF8") {
        Some("gif")
    } else if head.starts_with(b"RIFF") && head.get(8..12) == Some(&b"WEBP"[..]) {
        Some("webp")
    } else {
        None
    }
}

/// The list's picture on disk, when there is one and it really is the picture its ending says.
pub fn modlist_pic_file(l: &Value) -> Option<std::path::PathBuf> {
    let base = modlist_pic_base(l);
    PIC_KINDS.iter().map(|k| base.with_extension(k)).find(|f| {
        use std::io::Read;
        let mut head = [0u8; 12];
        let ok = std::fs::File::open(f).and_then(|mut x| x.read_exact(&mut head)).is_ok();
        ok && pic_kind(&head).map(|k| f.extension().map(|e| e == k).unwrap_or(false)).unwrap_or(false)
    })
}

/// The picture's address: the small one when the gallery has it, else the large one.
pub fn modlist_pic_url(l: &Value) -> String {
    [&l["thumb"], &l["image"]].iter().filter_map(|v| v.as_str()).find(|u| u.starts_with("https://")).unwrap_or("").to_string()
}

/// A Wabbajack list's own picture, or its game's colours until the picture is here (and for lists marked NSFW,
/// which Wabbajack's own gallery hides too).
pub fn modlist_pic<'a>(l: &Value, w: f32, h: f32, r: f32) -> E<'a, Msg> {
    // the whole picture, never cropped: iced's software renderer doesn't clip pictures, so a cropped one spilled over
    // the page. h <= 0: as tall as the picture is for the card's width (Wabbajack's own gallery shows it whole).
    if let (false, Some(f)) = (l["nsfw"] == true, modlist_pic_file(l)) {
        let wl = if w <= 0.0 { Length::Fill } else { Length::Fixed(w) };
        let hl = if h <= 0.0 { Length::Shrink } else { Length::Fixed(h) };
        let img = iced::widget::image(iced::widget::image::Handle::from_path(f)).width(Length::Fill).height(hl).content_fit(iced::ContentFit::Contain);
        return container(img).width(wl).height(hl).center_x(wl).style(move |_: &Theme| container::Style { background: Some(iced::Background::Color(Color::from_rgb8(0x10, 0x0d, 0x0b))), border: iced::Border { radius: r.into(), ..iced::Border::default() }, ..container::Style::default() }).into();
    }
    banner(&s(&l["game"]), w, if h <= 0.0 { 150.0 } else { h }, r)
}

pub fn thumb<'a>(title: &str, s: f32) -> E<'a, Msg> {
    banner(title, s, s, 5.0)
}

fn banner<'a>(title: &str, w: f32, h: f32, r: f32) -> E<'a, Msg> {
    let (x, y) = colours(title);
    let gr = iced::gradient::Linear::new(iced::Degrees(150.0)).add_stop(0.0, x).add_stop(1.0, y);
    let wl = if w <= 0.0 { Length::Fill } else { Length::Fixed(w) };
    container(Space::new()).width(wl).height(Length::Fixed(h)).style(move |_: &Theme| container::Style { background: Some(iced::Background::Gradient(iced::Gradient::Linear(gr))), border: iced::Border { radius: r.into(), ..iced::Border::default() }, ..container::Style::default() }).into()
}

/// A source's tag (NEXUS MODS, THUNDERSTORE, CURSEFORGE, MOD.IO, HOME SERVER, YOURS…).
pub fn src_tag<'a>(p: &Pal, src: &str) -> E<'a, Msg> {
    let (label, kind) = match src {
        "nexus" | "Nexus Mods" => ("Nexus Mods", Tag::Acc),
        "thunderstore" | "Thunderstore" => ("Thunderstore", Tag::Bl),
        "curseforge" | "CurseForge" => ("CurseForge", Tag::Bad),
        "modio" | "mod.io" => ("mod.io", Tag::Ok),
        "modrinth" | "Modrinth" => ("Modrinth", Tag::Ok),
        "home" | "Home server" => ("Home server", Tag::Dk),
        "profile" | "Your profile" => ("Your profile", Tag::Dk),
        "skse" => ("SKSE's own site", Tag::Dk),
        "loverslab" | "LoversLab" => ("LoversLab", Tag::Bl),
        "" | "yours" => ("Yours", Tag::Dk),
        _ => ("Elsewhere", Tag::Dk),
    };
    k::tag(p, label, kind)
}

fn mod_source(m: &Value) -> &'static str {
    if m["nexusId"].as_u64().is_some() {
        "nexus"
    } else {
        let f = m["installedFrom"].as_str().unwrap_or("").to_lowercase();
        if f.contains("thunderstore") {
            "thunderstore"
        } else if f.contains("curseforge") {
            "curseforge"
        } else if f.contains("mod.io") || f.contains("modio") {
            "modio"
        } else {
            "yours"
        }
    }
}

fn heading<'a>(p: &Pal, title: impl Into<String>, right: E<'a, Msg>) -> E<'a, Msg> {
    row![k::h2::<Msg>(p, title), k::fill(), right].spacing(8.0).align_y(iced::Center).into()
}

fn none<'a>() -> E<'a, Msg> {
    Space::new().width(Length::Shrink).height(Length::Shrink).into()
}

fn kvl<'a>(p: &Pal, l: impl Into<String>, r: impl Into<String>, c: Color) -> E<'a, Msg> {
    row![t(l.into(), 12.0, p.text).wrapping(Wrapping::None), k::fill(), t(r.into(), 12.0, c).wrapping(Wrapping::None)].spacing(8.0).into()
}

fn box_note<'a>(p: &Pal, title: impl Into<String>, words: impl Into<String>, c: Color) -> E<'a, Msg> {
    container(column![tb(title.into(), 12.0, p.text), k::para(p.muted, words.into(), 11.0)].spacing(3.0)).padding(10.0).width(Length::Fill).style(hearth_oss_kit_a::glass_box(&p, p.text, Pal::mix(p.panel, c, 0.12), p.r(9.0), Some((Pal::mix(p.line, c, 0.5), 1.0)))).into()
}

/// The page that's open, made of its blocks.
pub fn page(a: &App) -> E<'_, Msg> {
    let body: E<'_, Msg> = match a.page {
        Page::Game => game_page(a),
        Page::Downloads => install_page(a),
        Page::Find => find_page(a),
        Page::Updates => updates_page(a),
        Page::Crashes => crash_page(a),
        Page::Describe => describe_page(a),
        Page::Every => every_page(a),
        Page::Conversions => crate::conv::page(a),
        Page::Modlists => modlists_page(a),
        Page::Organizer => organizer_page(a),
        Page::Accounts => accounts_page(a),
        Page::Settings => settings_page(a),
    };
    let mut c = Column::new().push(container(body).height(Length::Fill));
    if !a.said.is_empty() {
        c = c.push(container(k::said(&a.p, &a.said)).padding(k::pad(0.0, 16.0, 6.0, 16.0)));
        if a.restart {
            c = c.push(container(crate::nav::chip(&a.p, "Restart Mods", Ch::Acc, Sz::Sm, Some(Msg::RestartMods))).padding(k::pad(0.0, 16.0, 6.0, 16.0)));
        }
    }
    c.into()
}

// ================================================================== board 1: a game's mods

pub fn health(a: &App) -> (Vec<(Color, String, String, &'static str)>, usize, usize) {
    let mut v: Vec<(Color, String, String, &'static str)> = Vec::new();
    let plugins = a.plugins();
    // Each missing master with why (the organizer's {"master", "why"}): "missing" (not in any mod), "inactive" (off,
    // Fix it turns it on), "loadsAfter" (on, but loads after the plugin: a light or master plugin needing a regular
    // one loads first whatever the order). The owner, Dec 11, 2026: "which is off" for Deep Chanterelle.esp, which was
    // on, and Fix it did nothing (it read the masters as plain names and found none).
    let all: Vec<(String, String, String)> = plugins.iter().filter(|p| p["active"] == true)
        .flat_map(|p| missing_of(p).into_iter().map(move |(m, why)| (s(&p["name"]), m, why))).collect();
    let pick = |w: &str| -> Vec<&(String, String, String)> { all.iter().filter(|x| x.2 == w).collect() };
    let (gone, off, after) = (pick("missing"), pick("inactive"), pick("loadsAfter"));
    let say = |xs: &[&(String, String, String)]| -> (String, String) {
        let names: Vec<String> = xs.iter().map(|x| x.0.clone()).collect::<std::collections::BTreeSet<_>>().into_iter().take(2).collect();
        let masters: Vec<String> = xs.iter().map(|x| x.1.clone()).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
        (names.join(" and "), masters.join(", "))
    };
    if !off.is_empty() {
        let (n, m) = say(&off);
        v.push((k::RED, format!("{} plugin{} need{} a master that's off", off.len(), if off.len() == 1 { "" } else { "s" }, if off.len() == 1 { "s" } else { "" }), format!("{n} need {m}, which is off. Fix it turns it back on."), "fix"));
    }
    if !gone.is_empty() {
        let (n, m) = say(&gone);
        v.push((k::RED, format!("{} plugin{} miss a master", gone.len(), if gone.len() == 1 { "" } else { "s" }), format!("{n} need {m}, which isn't in any of your mods: get it from the mod's page (its requirements)."), ""));
    }
    if !after.is_empty() {
        let (n, m) = say(&after);
        v.push((k::YELLOW, format!("{} plugin{} load{} before a master", after.len(), if after.len() == 1 { "" } else { "s" }, if after.len() == 1 { "s" } else { "" }),
            format!("{n} loads before {m}, which it needs. A light or master plugin (.esl, .esm) always loads with the masters, so moving it can't change this; most work anyway. If the game crashes at start, try the mod without it."), ""));
    }
    let (have, need) = &a.detail.ext;
    if !need.is_empty() {
        let (m, n2) = &need[0];
        let more = if need.len() > 1 { format!(" (and {} more)", need.len() - 1) } else { String::new() };
        v.push((k::YELLOW, format!("{} mod{} need{} a newer SKSE", need.len(), if need.len() == 1 { "" } else { "s" }, if need.len() == 1 { "s" } else { "" }), format!("{m} needs SKSE {n2}{more}; you have {have}. Hearth puts the new loader in the layer, not in the game folder."), "skse"));
    }
    for w in logic::masterlist_warnings(&logic::plugins_of(&a.detail.s), &a.detail.rules).into_iter().take(2) {
        v.push((k::YELLOW, "LOOT's masterlist has a note".into(), w, ""));
    }
    let losers: Vec<String> = a.mods().iter().filter(|m| m["kind"] == "mod" && m["enabled"] == true && n(&m["files"]) > 0 && n(&m["conflicts"]["winning"]) == 0 && n(&m["conflicts"]["losing"]) > 0).map(|m| s(&m["name"])).collect();
    if !losers.is_empty() {
        v.push((k::BLUE, format!("{} mod{} fully lose every file", losers.len(), if losers.len() == 1 { "" } else { "s" }), "They do nothing as placed. Turn them off, or move them down.".into(), "show"));
    }
    for w in a.detail.s["warnings"].as_array().cloned().unwrap_or_default() {
        let w = s(&w);
        if w.contains("Match my screen") {
            // the owner's Tuxborn test (Dec 8, 2026): the list's 2560x1440 on a 3840x2160 screen
            v.push((k::YELLOW, "The game won't fill this screen".into(), w, "screen"));
        } else if !w.contains("masters that are missing") {
            v.push((k::YELLOW, w, String::new(), ""));
        }
    }
    let fix = v.iter().filter(|x| x.0 == k::RED).count() + v.iter().filter(|x| x.0 == k::YELLOW).count();
    let look = v.iter().filter(|x| x.0 == k::BLUE).count();
    (v, fix, look)
}

fn hero(a: &App) -> E<'_, Msg> {
    let p = a.p;
    let Some(g) = a.game().cloned() else { return k::mu(&p, "No games yet.", 13.0) };
    let (_, fix, _) = health(a);
    let mut pills: Vec<E<'_, Msg>> = Vec::new();
    if a.detail.organizer {
        pills.push(crate::look::pill(&p, "Hearth Mod Organizer · works like Mod Organizer 2".into(), false));
    }
    if fix > 0 {
        pills.push(crate::look::pill(&p, format!("{fix} thing{} to fix", if fix == 1 { "" } else { "s" }), true));
    }
    let mods = a.mods();
    let total = mods.iter().filter(|m| m["kind"] == "mod").count();
    let on = mods.iter().filter(|m| m["kind"] == "mod" && m["enabled"] == true).count();
    let pl = a.plugins().len();
    let ext = a.detail.s["executables"].as_array().and_then(|e| e.iter().find(|x| x["extender"] == true)).map(|x| if a.detail.ext.0.is_empty() { s(&x["title"]) } else { format!("{} {}", s(&x["title"]), a.detail.ext.0) }).unwrap_or_default();
    let since = a.detail.s["deployed"]["since"].as_i64().or(a.detail.s["deployedAt"].as_i64()).map(|t| format!("mods went in {}", hearth_ui::time::when(if t > 10_000_000_000 { t / 1000 } else { t }))).unwrap_or_default();
    let proton = a.detail.s["proton"].as_str().map(str::to_string).or_else(|| g.lib["proton"].as_str().map(str::to_string)).unwrap_or_default();
    let mut readout: Vec<E<'_, Msg>> = vec![row![tb(total.to_string(), 13.0, p.text), t("mods ·", 13.0, p.muted), tb(on.to_string(), 13.0, p.text), t("on", 13.0, p.muted)].spacing(4.0).into()];
    if pl > 0 {
        readout.push(t(format!("{pl} plugins"), 13.0, p.muted).into());
    }
    if !ext.is_empty() {
        readout.push(t(ext, 13.0, p.muted).into());
    }
    if !proton.is_empty() {
        readout.push(t(proton, 13.0, p.muted).into());
    }
    let profiles: Vec<Value> = a.detail.s["profiles"].as_array().cloned().unwrap_or_default();
    let next = profiles.iter().map(|x| s(&x["name"])).find(|x| *x != a.profile());
    readout.push(row![t("Profile", 13.0, p.muted), crate::nav::click(tb(format!("{} ▾", a.profile()), 13.0, p.text), next.map(Msg::Profile))].spacing(5.0).into());
    if !since.is_empty() {
        readout.push(t(since, 13.0, p.muted).into());
    }
    let btns: E<'_, Msg> = row![
        crate::look::big(&p, "▶ Play modded", true, Msg::Play),
        crate::look::big(&p, "+ Add mods", false, Msg::Go(Page::Downloads)),
        crate::look::big(&p, "Browse Nexus", false, Msg::Go(Page::Find)),
        crate::look::big(&p, "Add to Steam", false, Msg::AddSteam),
        crate::look::big(&p, "⋯", false, Msg::More)
    ]
    .spacing(8.0)
    .align_y(iced::Center)
    .into();
    let mut starts = Row::new().spacing(6.0).align_y(iced::Center);
    let exes: Vec<Value> = a.detail.s["executables"].as_array().cloned().unwrap_or_default();
    if !exes.is_empty() {
        starts = starts.push(t("Starts", 12.0, p.muted));
        for x in exes.iter().take(6) {
            let nm = s(&x["title"]);
            starts = starts.push(crate::nav::chip(&p, nm.clone(), if nm == a.starts { Ch::Acc } else { Ch::Ghost }, Sz::Sm, Some(Msg::Starts(nm))));
        }
    }
    crate::look::hero(a, pills, readout, btns, starts.into())
}

/// The mods shown under the filter: (row or separator, folded away?).
pub fn shown_mods(a: &App) -> Vec<Value> {
    let q = a.filter_text.to_lowercase();
    let ups: Vec<String> = a.updates["updates"].as_array().cloned().unwrap_or_default().iter().map(|u| s(&u["mod"]).to_lowercase()).collect();
    let mut out = Vec::new();
    let mut sep = String::new();
    // MO2's modlist.txt is highest priority first; the ladder shows lowest first ("lower wins")
    let mut mods = a.mods();
    mods.sort_by_key(|m| m["priority"].as_i64().unwrap_or(0));
    for m in mods {
        let kind = m["kind"].as_str().unwrap_or("mod");
        if kind == "separator" {
            sep = s(&m["name"]);
            out.push(m);
            continue;
        }
        if kind == "unmanaged" {
            continue;
        }
        if a.folded.contains(&sep) {
            continue;
        }
        let name = s(&m["name"]).to_lowercase();
        if !q.is_empty() && !name.contains(&q) {
            continue;
        }
        let ok = match a.filter {
            1 => m["enabled"] == true,
            2 => m["enabled"] == false,
            3 => n(&m["conflicts"]["losing"]) > 0 || !m["conflicts"]["winsOver"].as_array().map(|x| x.is_empty()).unwrap_or(true),
            4 => ups.contains(&name),
            5 => n(&m["conflicts"]["winning"]) == 0 && n(&m["conflicts"]["losing"]) > 0,
            _ => true,
        };
        if ok {
            out.push(m);
        }
    }
    out
}

fn ladder(a: &App, big: bool) -> E<'static, Msg> {
    let p = a.p;
    let fs = if big { 18.0 } else { 14.0 };
    // Hearth Mods' rows: a handle, the place in a ring, the switch, the name over its version, where it's from
    let rh = if big { 50.0 } else { 44.0 };
    let mods = a.mods();
    let all: Vec<&Value> = mods.iter().filter(|m| m["kind"] == "mod").collect();
    let picked = mods.iter().find(|m| m["id"].as_str() == Some(a.picked.as_str())).cloned().unwrap_or(Value::Null);
    let beats: Vec<String> = picked["conflicts"]["winsOver"].as_array().cloned().unwrap_or_default().iter().map(s).collect();
    let beaten: Vec<String> = picked["conflicts"]["losesTo"].as_array().cloned().unwrap_or_default().iter().map(s).collect();
    let ups = a.updates["updates"].as_array().cloned().unwrap_or_default();
    let mut list = Column::new().spacing(if big { 6.0 } else { 5.0 });
    let shown = shown_mods(a);
    // the separators' counts
    let mut counts: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    let mut cur = String::new();
    let mut sorted = mods.clone();
    sorted.sort_by_key(|m| m["priority"].as_i64().unwrap_or(0));
    for m in &sorted {
        if m["kind"] == "separator" {
            cur = s(&m["name"]);
        } else if m["kind"] == "mod" {
            *counts.entry(cur.clone()).or_default() += 1;
        }
    }
    for m in shown {
        let name = s(&m["name"]);
        if m["kind"] == "separator" {
            let folded = a.folded.contains(&name);
            let c = counts.get(&name).copied().unwrap_or(0);
            let sep = row![t(format!("{} {}", if folded { "▸" } else { "▾" }, name), if big { 13.0 } else { 13.0 }, p.text).font(iced::Font { weight: iced::font::Weight::Bold, ..app_font() }), t(c.to_string(), 11.0, p.muted), container(ui::hline(p.line)).width(Length::Fill).padding(k::pad(0.0, 0.0, 0.0, 6.0))].spacing(8.0).align_y(iced::Center);
            list = list.push(crate::nav::click(container(sep).padding(k::pad(if big { 14.0 } else { 7.0 }, 4.0, 3.0, 8.0)), Some(Msg::Fold(name))));
            continue;
        }
        let id = s(&m["id"]);
        let on = m["enabled"] == true;
        let prio = m["priority"].as_i64().unwrap_or(0);
        let is_pick = id == a.picked;
        let lifted = a.lifted.as_ref().map(|l| l.0 == id).unwrap_or(false);
        let up = ups.iter().find(|u| s(&u["mod"]).eq_ignore_ascii_case(&name));
        let (mark, mc): (String, Color) = if lifted {
            ("picked up".into(), p.accent)
        } else if is_pick {
            ("PICKED".into(), p.accent)
        } else if beats.contains(&name) {
            (format!("+ {}", commas(n(&picked["conflicts"]["winning"]).min(n(&m["files"])))), k::GREEN)
        } else if beaten.contains(&name) {
            (format!("− {}", commas(n(&m["conflicts"]["winning"]))), k::RED)
        } else if up.is_some() {
            ("UPDATE".into(), k::BLUE)
        } else if m["plugins"].as_array().map(|pl| pl.iter().any(|x| a.plugins().iter().any(|q| q["name"] == *x && q["active"] == true && q["missing"].as_array().map(|mm| !mm.is_empty()).unwrap_or(false)))).unwrap_or(false) {
            ("NEEDS A FIX".into(), k::YELLOW)
        } else {
            (String::new(), p.muted)
        };
        let ver = s(&m["version"]);
        let handle = mouse_area(container(t("⋮⋮", fs - 2.0, p.muted)).width(Length::Fixed(22.0))).on_press(Msg::Lift(id.clone()));
        let namec = if on { p.text } else { p.muted };
        let r: E<'static, Msg> = if big {
            let right = if let Some(u) = up { format!("{} → {} ready", s(&u["from"]), s(&u["to"])) } else if lifted { format!("{ver} · picked up") } else { ver.clone() };
            row![handle, k::switch(&p, on, Some(Msg::Toggle(id.clone(), !on))), container(t(prio.to_string(), 14.0, p.muted)).width(Length::Fixed(44.0)).align_x(iced::Right), t(name.clone(), fs, namec).wrapping(Wrapping::None), k::fill(), t(right, 14.0, if up.is_some() { k::BLUE } else { p.muted })].spacing(14.0).align_y(iced::Center).into()
        } else {
            let ring = container(t(prio.to_string(), 11.0, p.muted)).center_x(Length::Fixed(30.0)).center_y(Length::Fixed(24.0)).style(ui::boxed(Color::TRANSPARENT, 12.0, Some((p.line, 1.2))));
            let flag: E<'static, Msg> = if mark.is_empty() {
                k::gap(1.0, 1.0)
            } else {
                container(t(mark, 10.5, mc).font(iced::Font { weight: iced::font::Weight::Bold, ..app_font() })).padding(k::pad(2.0, 7.0, 2.0, 7.0)).style(hearth_oss_kit_a::glass_box(&p, p.text, Pal::mix(p.panel, mc, 0.16), 6.0, None)).into()
            };
            row![
                handle,
                ring,
                k::switch(&p, on, Some(Msg::Toggle(id.clone(), !on))),
                column![t(ui::fit(&name, 44), fs, namec).wrapping(Wrapping::None), t(ver.clone(), 11.0, p.muted).wrapping(Wrapping::None)].spacing(1.0).width(Length::Fill),
                src_tag(&p, mod_source(&m)),
                flag,
            ]
            .spacing(10.0)
            .align_y(iced::Center)
            .into()
        };
        let bg = if lifted || is_pick {
            Pal::mix(p.panel, p.accent, 0.16)
        } else if beats.contains(&name) {
            Pal::mix(p.panel, k::GREEN, 0.07)
        } else if beaten.contains(&name) {
            Pal::mix(p.panel, k::RED, 0.08)
        } else {
            p.panel
        };
        let line = if lifted || is_pick { Some((p.accent, if big { 2.0 } else { 1.5 })) } else { None };
        let cell = container(r).padding(k::pad(0.0, 8.0, 0.0, 6.0)).height(Length::Fixed(rh)).center_y(Length::Fixed(rh)).width(Length::Fill).style(hearth_oss_kit_a::glass_box(&p, p.text, bg, p.r(if big { 10.0 } else { 4.0 }), line));
        let cell: E<'_, Msg> = mouse_area(cell).on_release(Msg::DropOn(prio)).on_press(Msg::Pick(id.clone())).into();
        // the list scrolls to the mod the controller is on (hearth_ui::follow)
        list = list.push(if (is_pick || lifted) && a.nav_on { hearth_ui::follow::focused(cell) } else { cell });
    }
    if all.is_empty() {
        list = list.push(k::mu(&p, if a.detail.organizer { "No mods in this profile yet: + Add mods, or Find mods." } else { "No mods for this game yet: + Add mods, or Find mods. (Every game › Set up mods gives it a Hearth Mod Organizer instance: separators, plugins, profiles.)" }, 12.0));
    }
    scrollable(list).height(Length::Fill).into()
}

fn mods_card(a: &App) -> E<'static, Msg> {
    let p = a.p;
    let mods = a.mods();
    let total = mods.iter().filter(|m| m["kind"] == "mod").count();
    let archives = a.detail.s["archives"].as_array().map(|x| x.len()).unwrap_or(0);
    let ow = mods.iter().find(|m| m["kind"] == "overwrite").map(|m| n(&m["files"])).unwrap_or(0);
    let conflicts = mods.iter().filter(|m| m["kind"] == "mod" && (n(&m["conflicts"]["losing"]) > 0 || m["conflicts"]["winsOver"].as_array().map(|x| !x.is_empty()).unwrap_or(false))).count();
    let ups = a.updates["updates"].as_array().map(|u| u.iter().filter(|x| s(&x["game"]) == a.game().map(|g| g.title.clone()).unwrap_or_default()).count()).unwrap_or(0);
    let head = row![
        k::h2::<Msg>(&p, "Mods"),
        k::gap(10.0, 1.0),
        k::tabs(&p, vec![(format!("Mods {total}"), a.tab == 0, Msg::Tab(0)), (format!("Plugins {}", a.plugins().len()), a.tab == 1, Msg::Tab(1)), (format!("Archives {archives}"), a.tab == 2, Msg::Tab(2)), (format!("Overwrite {ow}"), a.tab == 3, Msg::Tab(3))]),
        k::fill(),
        k::mu1::<Msg>(&p, "lower wins", 11.0)
    ]
    .align_y(iced::Center);
    let filters = row![
        container(crate::nav::field(k::input(&p, &format!("⌕ Filter {total} mods"), &a.filter_text, Msg::FilterText), "mods-filter", "Filter")).width(Length::Fill),
        crate::nav::seg(&p, vec![("All".into(), a.filter == 0, Msg::Filter(0)), ("On".into(), a.filter == 1, Msg::Filter(1)), ("Off".into(), a.filter == 2, Msg::Filter(2)), (format!("Conflicts {conflicts}"), a.filter == 3, Msg::Filter(3)), (format!("Updates {ups}"), a.filter == 4, Msg::Filter(4))])
    ]
    .spacing(8.0)
    .align_y(iced::Center);
    let cols = row![k::gap(70.0, 1.0), container(k::cap::<Msg>(&p, "#   Mod")).width(Length::FillPortion(6)), container(k::cap::<Msg>(&p, "Version")).width(Length::FillPortion(1)), container(k::cap::<Msg>(&p, "From")).width(Length::FillPortion(2)), container(k::cap::<Msg>(&p, "Conflicts")).width(Length::FillPortion(2))].spacing(8.0);
    let body: E<'static, Msg> = match a.tab {
        1 => plugins_list(a, true),
        2 => {
            let mut c = Column::new().spacing(3.0);
            for x in a.detail.s["archives"].as_array().cloned().unwrap_or_default() {
                c = c.push(kvl(&p, s(&x["name"]), s(&x["mod"]), p.muted));
            }
            scrollable(c).height(Length::Fill).into()
        }
        3 => k::para(p.muted, format!("{ow} files the game wrote while it ran (its own folder stays as it was). Move them into a mod of their own from the old page's Overwrite, or leave them here."), 12.0),
        _ => {
            // Hearth Mods' rows say what each column is themselves: the line about lower wins goes on top
            let _ = cols;
            column![k::mu1::<Msg>(&p, "Lower in the list wins when two mods have the same file. Drag a handle, or press A on a mod, to move it.", 11.0), ladder(a, false)].spacing(6.0).into()
        }
    };
    let foot = row![k::mu1::<Msg>(&p, "Drag by ⋮⋮ · controller: A picks up, ↑↓ moves, A drops", 11.0), k::fill(), k::tag(&p, "+ beats the picked mod", Tag::Ok), k::tag(&p, "− beats it", Tag::Bad)].spacing(6.0).align_y(iced::Center);
    k::card(&p, column![head, gap(10.0), filters, gap(8.0), container(body).height(Length::Fill), gap(6.0), foot])
}

fn health_card(a: &App) -> E<'static, Msg> {
    let p = a.p;
    let (v, fix, look) = health(a);
    let mut c = Column::new().spacing(8.0).push(heading(&p, "Health", k::tag(&p, format!("{fix} to fix · {look} to look at"), if fix > 0 { Tag::Warn } else { Tag::Ok })));
    if v.is_empty() {
        c = c.push(box_note(&p, "All healthy", "No missing masters, nothing that loses every file, nothing the masterlist warns about.", k::GREEN));
    }
    for (col, title, words, act) in v.into_iter().take(4) {
        let btn: E<'static, Msg> = match act {
            "fix" => crate::nav::chip(&p, "Fix it", Ch::Acc, Sz::Sm, Some(Msg::FixMasters)),
            "show" => crate::nav::click(t("Show them", 11.0, p.accent), Some(Msg::ShowLosers)),
            "skse" => crate::nav::chip(&p, "Update SKSE", Ch::Plain, Sz::Sm, Some(Msg::UpdateExt)),
            "screen" => row![crate::nav::chip(&p, "Match my screen", Ch::Acc, Sz::Sm, Some(Msg::Screen("match"))), crate::nav::chip(&p, "Keep the list's", Ch::Plain, Sz::Sm, Some(Msg::Screen("keep")))].spacing(6.0).into(),
            _ => none(),
        };
        let inner = column![row![k::dot(col, 8.0), tb(title, 12.0, p.text), k::fill(), btn].spacing(8.0).align_y(iced::Center), k::para(p.muted, words, 11.0)].spacing(4.0);
        c = c.push(container(inner).padding(10.0).width(Length::Fill).style(hearth_oss_kit_a::glass_box(&p, p.text, Pal::mix(p.panel, col, 0.08), p.r(9.0), Some((Pal::mix(p.line, col, 0.6), 1.0)))));
    }
    k::card(&p, scrollable(c).height(Length::Fill))
}

fn plugins_list(a: &App, long: bool) -> E<'static, Msg> {
    let p = a.p;
    let mut c = Column::new().spacing(1.0).push(row![container(k::cap::<Msg>(&p, "Idx")).width(Length::Fixed(52.0)), container(k::cap::<Msg>(&p, "Plugin")).width(Length::FillPortion(5)), container(k::cap::<Msg>(&p, "Kind")).width(Length::FillPortion(2)), container(k::cap::<Msg>(&p, "Masters")).width(Length::FillPortion(3))].spacing(6.0));
    let (mut full, mut light) = (0u32, 0u32);
    let list = a.plugins();
    for x in list.iter().take(if long { 400 } else { 9 }) {
        let active = x["active"] == true;
        let is_light = x["light"] == true;
        let idx = if !active {
            "—".to_string()
        } else if is_light {
            light += 1;
            format!("FE:{:03X}", light - 1)
        } else {
            full += 1;
            format!("{:02X}", full - 1)
        };
        let name = s(&x["name"]);
        let lower = name.to_lowercase();
        let kind = if !active { "off" } else if lower.ends_with(".esm") { "ESM" } else if lower.ends_with(".esl") { "ESL" } else if is_light { "ESL" } else if x["master"] == true { "ESM-flag" } else { "ESP" };
        let missing: Vec<String> = missing_of(x).into_iter().map(|(m, _)| m).collect();
        let masters: Vec<String> = x["masters"].as_array().cloned().unwrap_or_default().iter().map(|m| s(m).trim_end_matches(".esm").trim_end_matches(".esp").to_string()).collect();
        let mtext = if !missing.is_empty() { format!("{} off", missing.join(", ")) } else if masters.is_empty() { "—".into() } else if masters.len() > 2 { format!("{} masters", masters.len()) } else { masters.join(", ") };
        let r = row![
            container(t(idx, 10.5, p.muted).font(MONO)).width(Length::Fixed(52.0)),
            container(crate::nav::click(t(ui::fit(&name, 24), 12.0, if active { p.text } else { p.muted }).wrapping(Wrapping::None), Some(Msg::PluginToggle(name.clone(), !active)))).width(Length::FillPortion(5)),
            container(k::tag::<Msg>(&p, kind, if kind == "off" { Tag::Dk } else if kind == "ESL" { Tag::Ok } else { Tag::Dk })).width(Length::FillPortion(2)),
            container(t(ui::fit(&mtext, 22), 11.0, if missing.is_empty() { p.muted } else { k::RED }).wrapping(Wrapping::None)).width(Length::FillPortion(3)),
        ]
        .spacing(6.0)
        .align_y(iced::Center);
        c = c.push(container(r).padding(k::pad(3.0, 0.0, 3.0, 0.0)));
    }
    let l = list.iter().filter(|x| x["light"] == true).count();
    c = c.push(gap(4.0)).push(k::mu(&p, format!("{} plugins · {l} light (FE) · masters always first", list.len()), 11.0));
    if long {
        scrollable(c).height(Length::Fill).into()
    } else {
        c.into()
    }
}

fn plugins_card(a: &App) -> E<'static, Msg> {
    let p = a.p;
    k::card(&p, column![heading(&p, "Plugins · load order", crate::nav::chip(&p, "Sort", Ch::Acc, Sz::Sm, Some(Msg::Sort))), gap(8.0), plugins_list(a, false)])
}

fn sort_card(a: &App) -> E<'static, Msg> {
    let p = a.p;
    let src = if a.detail.masterlist.is_empty() { "the plugins' own masters".to_string() } else { a.detail.masterlist.clone() };
    let mut c = Column::new().spacing(6.0).push(heading(&p, "Sort · what it would change", k::mu1(&p, src, 11.0)));
    match &a.sort {
        None => c = c.push(k::mu(&p, "Sort shows here what it would move and why, before anything moves. Your own order wins wherever nothing says otherwise.", 11.0)),
        Some((order, moves)) => {
            for m in moves.iter().take(4) {
                c = c.push(kvl(&p, format!("↓ {} after {}", ui::fit(&m.plugin, 26), ui::fit(&m.other, 18)), m.why.clone(), p.muted));
            }
            let kept = order.len().saturating_sub(moves.len());
            c = c.push(kvl(&p, format!("= {kept} others kept where you put them"), "your order wins", p.muted));
            c = c.push(row![crate::nav::chip(&p, format!("Apply {} move{}", moves.len(), if moves.len() == 1 { "" } else { "s" }), Ch::Acc, Sz::Md, (!moves.is_empty()).then_some(Msg::ApplySort)), crate::nav::chip(&p, "Not now", Ch::Plain, Sz::Md, Some(Msg::NotNow)), k::fill(), k::mu1::<Msg>(&p, "a snapshot is made first", 11.0)].spacing(8.0).align_y(iced::Center));
        }
    }
    k::card_fit(&p, c)
}

fn lens_card(a: &App) -> E<'static, Msg> {
    let p = a.p;
    let mods = a.mods();
    let m = mods.iter().find(|m| m["id"].as_str() == Some(a.picked.as_str())).cloned().unwrap_or(Value::Null);
    let name = s(&m["name"]);
    let files: Vec<Value> = a.lens["files"].as_array().cloned().unwrap_or_default();
    let wins = files.iter().filter(|f| f["status"] == "wins").count();
    let loses = files.iter().filter(|f| f["status"] == "loses").count();
    let alone = files.iter().filter(|f| f["status"] == "alone").count();
    let mut c = Column::new().spacing(5.0).push(heading(&p, format!("Conflict lens · {}", ui::fit(&name, 24)), crate::nav::seg(&p, vec![("Files".into(), a.lens_tab == 0, Msg::LensTab(0)), ("Mods".into(), a.lens_tab == 1, Msg::LensTab(1))])));
    c = c.push(row![k::tag::<Msg>(&p, format!("Wins {} files", commas(wins as u64)), Tag::Ok), k::tag::<Msg>(&p, format!("Loses {}", commas(loses as u64)), Tag::Bad), k::tag::<Msg>(&p, format!("Alone {}", commas(alone as u64)), Tag::Dk)].spacing(6.0));
    // by mod: whom it beats and loses to, with file counts
    let mut by: std::collections::BTreeMap<(bool, String), usize> = std::collections::BTreeMap::new();
    for f in &files {
        if f["status"] == "wins" {
            for o in f["over"].as_array().cloned().unwrap_or_default() {
                *by.entry((true, s(&o))).or_default() += 1;
            }
        } else if f["status"] == "loses" {
            *by.entry((false, s(&f["to"]))).or_default() += 1;
        }
    }
    let mut pairs: Vec<((bool, String), usize)> = by.into_iter().collect();
    pairs.sort_by(|x, y| y.0 .0.cmp(&x.0 .0).then(y.1.cmp(&x.1)));
    for ((win, other), cnt) in pairs.iter().take(4) {
        c = c.push(row![k::tag::<Msg>(&p, if *win { "+" } else { "−" }, if *win { Tag::Ok } else { Tag::Bad }), t(format!("{} {}", if *win { "beats" } else { "loses to" }, other), 12.0, p.text), k::fill(), t(format!("{} files", commas(*cnt as u64)), 11.0, p.muted)].spacing(8.0).align_y(iced::Center));
    }
    if a.lens_tab == 0 {
        c = c.push(gap(4.0)).push(k::cap(&p, "File by file"));
        for f in files.iter().filter(|f| f["status"] != "alone").take(5).chain(files.iter().filter(|f| f["status"] == "alone").take(1)) {
            let (col, what) = match f["status"].as_str().unwrap_or("") {
                "wins" => (k::GREEN, format!("wins over {}", f["over"].as_array().map(|o| if o.len() == 1 { s(&o[0]) } else { format!("{} mods", o.len()) }).unwrap_or_default())),
                "loses" => (k::RED, format!("loses to {}", ui::fit(&s(&f["to"]), 16))),
                "hidden" => (p.muted, "hidden".into()),
                _ => (p.muted, "alone".into()),
            };
            let path = s(&f["path"]);
            c = c.push(row![crate::nav::click(t(ui::fit(&path, 44), 11.0, col).font(MONO).wrapping(Wrapping::None), Some(Msg::HideFile(path.clone()))), k::fill(), t(what, 11.0, p.muted).wrapping(Wrapping::None)].spacing(8.0));
        }
        c = c.push(crate::nav::click(t(format!("All {} files ›", commas(files.len() as u64)), 11.0, p.accent), Some(Msg::Filter(3))));
    }
    c = c.push(gap(4.0)).push(k::cap(&p, "Change who wins"));
    let first_loss = pairs.iter().find(|x| !x.0 .0).map(|x| x.0 .1.clone());
    let mut btns = Row::new().spacing(6.0);
    if let Some(o) = first_loss.clone() {
        btns = btns.push(crate::nav::chip(&p, format!("Move below {}", ui::fit(&o, 20)), Ch::Plain, Sz::Md, Some(Msg::MoveBelow(o))));
    }
    let first_file = files.iter().find(|f| f["status"] == "wins").map(|f| s(&f["path"]));
    btns = btns.push(crate::nav::chip(&p, "Hide one file in this mod", Ch::Plain, Sz::Md, first_file.map(Msg::HideFile)));
    let can_patch = a.detail.organizer && a.inst()["plugins"] == true;
    c = c.push(btns).push(crate::nav::chip(&p, "Make a patch with the winners", Ch::Plain, Sz::Md, can_patch.then_some(Msg::MakePatch))).push(k::mu(&p, "Hiding renames nothing in the game · undo any time", 11.0));
    if name.is_empty() {
        return k::card(&p, column![k::h2::<Msg>(&p, "Conflict lens"), k::mu(&p, "Pick a mod in the list: what it wins and loses, file by file.", 12.0)].spacing(8.0));
    }
    k::card(&p, scrollable(c).height(Length::Fill))
}

fn profiles_card(a: &App) -> E<'static, Msg> {
    let p = a.p;
    let mut c = Column::new().spacing(5.0).push(heading(&p, "Profiles", crate::nav::click(t("+ New from this one", 11.0, p.accent), Some(Msg::ProfileNew))));
    for x in a.detail.s["profiles"].as_array().cloned().unwrap_or_default() {
        let on = x["active"] == true;
        let words = format!("{} · {}", if x["localSaves"] == true { "own saves" } else { "shared saves" }, if x["localInis"] == true { "own INIs" } else { "shared INIs" });
        c = c.push(crate::nav::click(row![k::dot(if on { k::GREEN } else { p.muted }, 7.0), t(s(&x["name"]), 12.0, if on { p.text } else { p.muted }), k::fill(), k::mu1::<Msg>(&p, words, 11.0)].spacing(8.0).align_y(iced::Center), Some(Msg::Profile(s(&x["name"])))));
    }
    k::card_fit(&p, c)
}

fn folder_card(a: &App) -> E<'static, Msg> {
    let p = a.p;
    let g = a.game().map(|g| g.short()).unwrap_or_default();
    let dep = &a.detail.s["deployed"];
    let mode = dep["mode"].as_str().unwrap_or("overlay");
    let words = if mode == "overlay" || dep.is_null() { format!("While {g} runs the mods are a layer over its folder; when it closes the layer goes away. Steam's checks always pass.") } else { format!("{g}'s mods are linked in while it runs (no fuse-overlayfs here); every game file they replace is set aside and put back after.") };
    let ow = a.mods().iter().find(|m| m["kind"] == "overwrite").map(|m| n(&m["files"])).unwrap_or(0);
    let modes: Vec<(String, bool, Msg)> = if a.detail.organizer {
        let links = a.detail.s["deployMode"] == "links";
        vec![("A layer".into(), !links, Msg::DeployMode("overlay")), ("Links".into(), links, Msg::DeployMode("links"))]
    } else {
        let m = a.detail.s["deploy"].as_str().unwrap_or("hardlink");
        vec![("Links".into(), m == "hardlink", Msg::DeployMode("hardlink")), ("Copies".into(), m == "copy", Msg::DeployMode("copy")), ("A layer".into(), m == "overlay", Msg::DeployMode("overlay"))]
    };
    let modes = row![t("Mods go in as", 12.0, p.text), k::fill(), crate::nav::seg(&p, modes)].align_y(iced::Center);
    k::card_fit(&p, column![heading(&p, "The game folder", k::tag(&p, "Never touched", Tag::Ok)), k::para(p.muted, words, 11.0), kvl(&p, "Game files changed", "0", k::GREEN), kvl(&p, "Written by the game last time", format!("{ow} files → Overwrite"), p.muted), modes].spacing(6.0))
}

fn game_page(a: &App) -> E<'_, Msg> {
    let p = a.p;
    if a.game().is_none() {
        return container(k::mu(&p, if a.loading { "Looking for your games…" } else { "No moddable games found yet: Every game › + Add a game." }, 13.0)).padding(40.0).into();
    }
    let items: Vec<(&'static str, E<'_, Msg>)> = vec![("hero", hero(a)), ("ladder", mods_card(a)), ("health", health_card(a)), ("lens", lens_card(a)), ("plugins", plugins_card(a)), ("sort", sort_card(a)), ("profiles", profiles_card(a)), ("folder", folder_card(a))];
    hearth_ui::arrange::parts(
        &a.describe,
        &p,
        "game",
        items,
        move |ps| {
            let mid = column![container(ps.take("health")).height(Length::FillPortion(4)), container(ps.take("lens")).height(Length::FillPortion(5))].spacing(12.0).width(Length::FillPortion(4));
            let right = column![ps.take("plugins"), ps.take("sort"), ps.take("profiles"), ps.take("folder")].spacing(12.0).width(Length::FillPortion(4));
            let cards = row![container(ps.take("ladder")).width(Length::FillPortion(6)).height(Length::Fill), mid, scrollable(right).height(Length::Fill).width(Length::FillPortion(4))].spacing(12.0).height(Length::Fill);
            column![ps.take("hero"), ui::hline(p.line), container(cards).padding(k::pad(12.0, 16.0, 8.0, 16.0)).height(Length::Fill)].into()
        },
        Msg::Describe,
    )
}

fn app_font() -> iced::Font {
    hearth_ui::app::font()
}

// ================================================================== board 2: Add mods

fn install_page(a: &App) -> E<'_, Msg> {
    let p = a.p;
    let g = a.game().map(|g| g.short()).unwrap_or_default();
    let drop = container(column![tb("Drop an archive or a folder", 15.0, p.text), k::mu(&p, ".7z · .zip · .rar · .fomod · a mod's folder", 11.0)].spacing(4.0).align_x(iced::Center)).center_x(Length::Fill).center_y(Length::Fixed(150.0)).style(hearth_oss_kit_a::glass_box(&p, p.text, Pal::mix(p.panel, p.accent, 0.05), p.r(10.0), Some((Pal::mix(p.line, p.accent, 0.5), 1.0))));
    let mut add = column![heading(&p, "Add mods", k::mu1(&p, format!("to {g}"), 11.0)), drop, row![crate::nav::chip(&p, "Choose a file…", Ch::Plain, Sz::Md, Some(Msg::PickFile)), container(crate::nav::field(k::input(&p, "Paste a mod's address", &a.addr, Msg::Addr).on_submit(Msg::AddrGo), "mods-addr", "Paste a mod's address")).width(Length::Fill)].spacing(8.0)].spacing(10.0);
    if !a.ll.is_null() {
        add = add.push(loverslab_box(a));
    }
    let add = k::card_fit(&p, add);
    // From links: the download queue (nxm links from "Mod Manager Download")
    let mut links = Column::new().spacing(8.0).push(heading(&p, "From links", k::tag(&p, "nxm links on", Tag::Ok))).push(k::para(p.muted, "\"Mod Manager Download\" on a Nexus Mods page comes straight here, with the mod's page remembered for updates.", 11.0));
    for i in a.downloads["items"].as_array().cloned().unwrap_or_default().into_iter().take(5) {
        let st = s(&i["state"]);
        let failed = st == "failed";
        let right: E<'static, Msg> = if st == "done" {
            k::tag(&p, "Ready", Tag::Ok)
        } else if st == "downloading" || st == "paused" {
            let frac = n(&i["done"]) as f32 / n(&i["size"]).max(1) as f32;
            row![k::bar(&p, frac, 5.0, Length::Fixed(140.0)), k::mu1::<Msg>(&p, format!("{}%", (frac * 100.0) as u32), 11.0)].spacing(6.0).align_y(iced::Center).into()
        } else {
            k::mu1(&p, st, 11.0)
        };
        let src = if s(&i["source"]) == "loverslab" { "loverslab" } else if s(&i["domain"]).is_empty() { "yours" } else { "nexus" };
        links = links.push(row![src_tag(&p, src), t(ui::fit(&s(&i["name"]), 26), 12.0, p.text), k::fill(), right].spacing(8.0).align_y(iced::Center));
        // a download that stopped says why, with a way on (red flag 20)
        if failed {
            let err = s(&i["error"]);
            let mut fix = Row::new().spacing(6.0).push(crate::nav::chip(&p, "Try again", Ch::Acc, Sz::Sm, Some(Msg::DlRetry(s(&i["id"])))));
            if err == hearth_gaming::loverslab::SIGN_IN {
                fix = fix.push(crate::nav::chip(&p, "Sign in to LoversLab", Ch::Plain, Sz::Sm, Some(Msg::Go(Page::Accounts))));
            }
            if !s(&i["page"]).is_empty() {
                fix = fix.push(crate::nav::chip(&p, "Open its page", Ch::Plain, Sz::Sm, Some(Msg::Open(s(&i["page"])))));
            }
            links = links.push(k::mu(&p, if err.is_empty() { "It stopped.".to_string() } else { ui::fit(&err, 140) }, 11.0)).push(fix);
        }
    }
    let links = k::card_fit(&p, links);
    let mut wait = Column::new().spacing(6.0).push(heading(&p, "Waiting to go in", crate::nav::click(t(format!("Install all {}", a.waiting.len()), 11.0, p.accent), (!a.waiting.is_empty()).then_some(Msg::InstallAll))));
    for w in a.waiting.iter().take(6) {
        let name = std::path::Path::new(w).file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
        wait = wait.push(row![column![t(name, 12.0, p.text), k::mu(&p, "an archive · what's inside is read when it goes in", 10.0)], k::fill(), crate::nav::chip(&p, "Install", Ch::Plain, Sz::Sm, Some(Msg::Install(w.clone())))].align_y(iced::Center));
    }
    if a.waiting.is_empty() {
        wait = wait.push(k::mu(&p, "Nothing waiting. Finished downloads wait here.", 11.0));
    }
    wait = wait.push(k::mu(&p, "Your answers are kept: installing again asks only what's new.", 11.0));
    let server = match sources::home_server() {
        Some(d) => box_note(&p, "Archives kept on your home server", format!("Each file is downloaded once into {}; the Ally and the laptop take it from there (a file already there is never downloaded again).", k::tilde(&d)), k::GREEN),
        None => box_note(&p, "Archives kept on your home server", "Set up Hearth's home server (Settings › Home server) and every file is downloaded once; your other devices take it from there.", p.muted),
    };
    let wait = k::card(&p, column![wait, k::fill(), server].spacing(8.0));
    let items: Vec<(&'static str, E<'_, Msg>)> = vec![("add", add), ("links", links), ("waiting", wait), ("installer", installer(a)), ("before", before_card(a)), ("where", where_card(a)), ("already", already_card(a))];
    hearth_ui::arrange::parts(
        &a.describe,
        &p,
        "install",
        items,
        |ps| {
            let l = column![ps.take("add"), ps.take("links"), container(ps.take("waiting")).height(Length::Fill)].spacing(12.0).width(Length::FillPortion(3));
            let r = column![ps.take("before"), ps.take("where"), container(ps.take("already")).height(Length::Fill)].spacing(12.0).width(Length::FillPortion(3));
            container(row![l, container(ps.take("installer")).width(Length::FillPortion(6)).height(Length::Fill), r].spacing(14.0)).padding(k::pad(14.0, 16.0, 8.0, 16.0)).into()
        },
        Msg::Describe,
    )
}

fn installer(a: &App) -> E<'static, Msg> {
    let p = a.p;
    let f = &a.fomod["fomod"];
    if f.is_null() {
        return k::card(&p, column![k::h2::<Msg>(&p, "The installer"), k::para(p.muted, "A mod with a FOMOD installer asks its questions here, in Hearth, with the author's own pictures and words, big enough for the TV. BAIN packages and plain archives go straight in.", 12.0)].spacing(8.0));
    }
    let steps: Vec<Value> = f["steps"].as_array().cloned().unwrap_or_default();
    let ev = &a.fomod["evaluation"];
    let si = a.fomod_step.min(steps.len().saturating_sub(1));
    let mut sl = Column::new().spacing(4.0).push(k::cap(&p, "Steps"));
    for (i, st) in steps.iter().enumerate() {
        if ev["steps"][i]["visible"] == false {
            continue;
        }
        let (mk, bg) = if i < si { ("✓".to_string(), k::GREEN) } else { ((i + 1).to_string(), if i == si { p.accent } else { p.muted }) };
        let r = row![container(tb(mk, 10.0, if i == si { p.ink } else { bg })).center_x(Length::Fixed(20.0)).center_y(Length::Fixed(20.0)).style(hearth_oss_kit_a::glass_box(&p, p.text, if i == si { p.accent } else { Color::TRANSPARENT }, 10.0, Some((bg, 1.0)))), t(s(&st["name"]), 12.0, p.text)].spacing(8.0).align_y(iced::Center);
        sl = sl.push(crate::nav::click(container(r).padding(6.0).width(Length::Fill).style(hearth_oss_kit_a::glass_box(&p, p.text, if i == si { Pal::mix(p.panel, p.accent, 0.1) } else { Color::TRANSPARENT }, p.r(7.0), None)), Some(Msg::FomodStep(i))));
    }
    sl = sl.push(gap(10.0)).push(k::cap(&p, "From last time")).push(k::para(p.muted, "Choices you make now are kept with the mod.", 11.0)).push(gap(6.0)).push(k::cap(&p, "Also reads")).push(k::para(p.muted, "FOMOD steps and pictures · BAIN packages · plain archives", 11.0));
    let st = steps.get(si).cloned().unwrap_or(Value::Null);
    let mut body = Column::new().spacing(10.0);
    for (gi, g) in st["groups"].as_array().cloned().unwrap_or_default().iter().enumerate() {
        // the installer's group kind (FOMOD's own word: "type")
        let kind = if s(&g["type"]).is_empty() { s(&g["kind"]) } else { s(&g["type"]) };
        let one = kind.contains("Exactly") || kind.contains("AtMost");
        body = body.push(heading(&p, s(&g["name"]), k::mu1(&p, if one { "pick one" } else { "ticked for you · change any" }, 11.0)));
        let sel: Vec<usize> = ev["choices"][si][gi].as_array().cloned().unwrap_or_default().iter().filter_map(|x| x.as_u64().map(|v| v as usize)).collect();
        let types: Vec<String> = ev["steps"][si]["groups"][gi]["types"].as_array().cloned().unwrap_or_default().iter().map(s).collect();
        let plugins = g["plugins"].as_array().cloned().unwrap_or_default();
        let pictures = plugins.iter().any(|x| !s(&x["imagePath"]).is_empty());
        if pictures && one {
            let mut r = Row::new().spacing(10.0);
            for (pi, pl) in plugins.iter().enumerate().take(4) {
                let on = sel.contains(&pi);
                let tp = types.get(pi).cloned().unwrap_or_default();
                let img: E<'static, Msg> = {
                    let ip = s(&pl["imagePath"]);
                    if !ip.is_empty() && std::path::Path::new(&ip).is_file() {
                        iced::widget::image(iced::widget::image::Handle::from_path(ip)).width(Length::Fill).height(Length::Fixed(150.0)).content_fit(iced::ContentFit::Cover).into()
                    } else {
                        banner(&s(&pl["name"]), 0.0, 150.0, 8.0)
                    }
                };
                let mut col = Column::new().push(img).spacing(6.0);
                if tp == "Recommended" {
                    col = col.push(k::tag(&p, "Suggested", Tag::Ok));
                }
                col = col.push(row![tb(if on { "◉" } else { "○" }, 14.0, if on { p.accent } else { p.muted }), tb(s(&pl["name"]), 15.0, p.text)].spacing(6.0)).push(k::para(p.muted, ui::fit(&s(&pl["description"]), 90), 11.0));
                let usable = tp != "NotUsable";
                r = r.push(crate::nav::click(container(col).padding(8.0).width(Length::FillPortion(1)).style(hearth_oss_kit_a::glass_box(&p, p.text, p.panel2, p.r(10.0), Some((if on { p.accent } else { p.line }, if on { 2.0 } else { 1.0 })))), usable.then_some(Msg::FomodPick(si, gi, pi))));
            }
            body = body.push(r);
        } else {
            for (pi, pl) in plugins.iter().enumerate() {
                let on = sel.contains(&pi);
                let tp = types.get(pi).cloned().unwrap_or_default();
                let usable = tp != "NotUsable";
                let state: E<'static, Msg> = if !usable { k::tag(&p, "Not usable", Tag::Dk) } else if tp == "Recommended" || tp == "Required" { k::tag(&p, "Found", Tag::Ok) } else { none() };
                let words = if usable { ui::fit(&s(&pl["description"]), 70) } else { format!("greyed: {}", ui::fit(&s(&pl["description"]), 60)) };
                let r = row![k::check::<Msg>(&p, on, "", Msg::FomodPick(si, gi, pi)), column![t(s(&pl["name"]), 13.0, if usable { p.text } else { p.muted }), k::mu(&p, words, 11.0)].width(Length::Fill), state].spacing(8.0).align_y(iced::Center);
                body = body.push(crate::nav::click(r, usable.then_some(Msg::FomodPick(si, gi, pi))));
            }
        }
    }
    let errs: Vec<String> = ev["errors"].as_array().cloned().unwrap_or_default().iter().map(s).collect();
    if !errs.is_empty() {
        body = body.push(k::said(&p, &errs.join(" ")));
    }
    body = body.push(box_note(&p, "Picture from the installer", "every choice shows the author's own picture and words, big enough for the TV", k::BLUE));
    let last = si + 1 >= steps.len();
    let nav = row![crate::nav::chip(&p, "‹ Back", Ch::Plain, Sz::Lg, (si > 0).then_some(Msg::FomodBack)), k::mu1::<Msg>(&p, "B back · A choose · RB next step", 11.0), k::fill(), crate::nav::chip(&p, "Cancel", Ch::Plain, Sz::Lg, Some(Msg::FomodCancel)), crate::nav::chip(&p, if last { "Install" } else { "Next ›" }, Ch::Acc, Sz::Lg, Some(Msg::FomodNext))].spacing(10.0).align_y(iced::Center);
    let info = &f["info"];
    let head = container(column![row![k::tag::<Msg>(&p, "Installer (FOMOD) · done in Hearth", Tag::Dk), src_tag(&p, "nexus")].spacing(6.0), row![tb(format!("{} {}", s(&a.fomod["name"]), s(&info["version"])), 26.0, p.text), k::fill(), crate::nav::chip(&p, "Mod page", Ch::Plain, Sz::Md, (!s(&info["website"]).is_empty()).then(|| Msg::Open(s(&info["website"])))), crate::nav::chip(&p, "Read me", Ch::Plain, Sz::Md, Some(Msg::ReadMe))].align_y(iced::Center).spacing(8.0), k::mu(&p, format!("by {} · {}", if s(&info["author"]).is_empty() { "its author".into() } else { s(&info["author"]) }, ui::fit(&s(&info["description"]), 70)), 11.0)].spacing(6.0))
        .padding(16.0)
        .width(Length::Fill)
        .style(hearth_oss_kit_a::glass_box(&p, p.text, Pal::mix(p.panel, k::rgb("#c8803a"), 0.18), p.r(10.0), None));
    k::card(&p, column![head, gap(10.0), row![container(sl).width(Length::Fixed(180.0)), ui::vline(p.line), container(scrollable(body)).width(Length::Fill).height(Length::Fill)].spacing(12.0).height(Length::Fill), gap(8.0), nav])
}

fn before_card(a: &App) -> E<'static, Msg> {
    let p = a.p;
    let b = a.before.clone().unwrap_or_default();
    let known = a.before.is_some();
    let tile = |l: &str, v: String, c: Color| -> E<'static, Msg> { container(column![k::cap::<Msg>(&p, l.to_string()), tb(v, 20.0, c)].spacing(2.0)).padding(10.0).width(Length::Fill).style(hearth_oss_kit_a::glass_box(&p, p.text, p.panel2, p.r(8.0), Some((p.line, 1.0)))).into() };
    let num = |x: usize| if known { commas(x as u64) } else { "—".to_string() };
    let mut c = Column::new().spacing(8.0).push(heading(&p, "Before it goes in", k::mu1(&p, "with your choices so far", 11.0))).push(row![tile("Files", num(b.files), p.text), tile("New", num(b.new), k::GREEN), tile("Overwrites", num(b.over), k::YELLOW)].spacing(8.0));
    c = c.push(k::cap(&p, "It will win over"));
    for (m, n2) in b.wins.iter().take(3) {
        c = c.push(row![k::tag::<Msg>(&p, "+", Tag::Ok), t(ui::fit(m, 30), 12.0, p.text), k::fill(), t(format!("{} files", commas(*n2 as u64)), 11.0, p.muted)].spacing(8.0).align_y(iced::Center));
    }
    if b.wins.is_empty() {
        c = c.push(k::mu(&p, if known { "nothing: every file is new" } else { "worked out when the installer opens" }, 11.0));
    }
    c = c.push(k::cap(&p, "It will lose to"));
    for (m, n2) in b.loses.iter().take(2) {
        c = c.push(row![k::tag::<Msg>(&p, "−", Tag::Bad), t(ui::fit(m, 30), 12.0, p.text), k::fill(), t(format!("{} files", commas(*n2 as u64)), 11.0, p.muted)].spacing(8.0).align_y(iced::Center));
    }
    if b.loses.is_empty() {
        c = c.push(k::mu(&p, "nothing: it goes in at the bottom, so it wins", 11.0));
    }
    c = c.push(k::cap(&p, "The game folder")).push(kvl(&p, "Game files changed", "none · the layer only", k::GREEN));
    k::card_fit(&p, c)
}

fn where_card(a: &App) -> E<'static, Msg> {
    let p = a.p;
    let pl: Vec<String> = a.fomod["evaluation"]["files"].as_array().cloned().unwrap_or_default().iter().map(|f| s(&f["destination"])).filter(|d| d.to_lowercase().ends_with(".esp") || d.to_lowercase().ends_with(".esm") || d.to_lowercase().ends_with(".esl")).collect();
    let free = hearth_gaming::wabbajack::free_space(&a.mods_dir());
    let b = a.before.clone().unwrap_or_default();
    let missing = b.needs.iter().filter(|x| !x.1).count();
    let needs = if b.needs.is_empty() { "nothing else".to_string() } else { b.needs.iter().map(|(n2, ok)| format!("{} {}", n2.trim_end_matches(".esm").trim_end_matches(".esp"), if *ok { "✓" } else { "✗ missing" })).collect::<Vec<_>>().join(" · ") };
    let space = format!("{}{}", if b.size > 0 { format!("{} unpacked · ", k::size_words(b.size)) } else { String::new() }, free.map(|f| format!("{} free", k::size_words(f))).unwrap_or_default());
    k::card_fit(&p, column![k::h2::<Msg>(&p, "Where it goes"), kvl(&p, "In the list", if a.if_in == 0 { "at the bottom (it wins); move it after" } else { "where the old one is" }, p.muted), kvl(&p, "Plugins added", if pl.is_empty() { "none".into() } else { pl.join(" + ") }, p.muted), kvl(&p, "Load order", format!("placed by Sort's rules · {missing} missing masters"), p.muted), kvl(&p, "Needs", ui::fit(&needs, 46), if missing > 0 { k::RED } else { k::GREEN }), kvl(&p, "Space", space, p.muted)].spacing(6.0))
}

fn already_card(a: &App) -> E<'static, Msg> {
    let p = a.p;
    let opt = |i: u8, title: &str, words: &str| -> E<'static, Msg> { crate::nav::click(row![tb(if a.if_in == i { "◉" } else { "○" }, 14.0, if a.if_in == i { p.accent } else { p.muted }), column![t(title.to_string(), 13.0, p.text), k::mu(&p, words.to_string(), 11.0)]].spacing(8.0), Some(Msg::IfIn(i))) };
    k::card(&p, column![k::h2::<Msg>(&p, "If the mod is already in"), opt(0, "Install as a new version", "the old one stays, off, until you remove it"), opt(1, "Replace it", "a snapshot is made first · the old one is kept as a version"), opt(2, "Merge the files in", "its new files go into the old one's folder; its place stays"), gap(6.0), k::cap(&p, "Safe either way"), k::para(p.muted, "A snapshot of the whole setup is made before it goes in. Removing it later takes every file back out; Updates & going back can return to tonight's setup in one step.", 11.0)].spacing(8.0))
}

// ================================================================== board 3: Find mods

pub fn shown_hits(a: &App) -> Vec<sources::Hit> {
    let src = match a.find_src {
        1 => "nexus",
        2 => "thunderstore",
        3 => "curseforge",
        4 => "modio",
        _ => "",
    };
    let mut v: Vec<sources::Hit> = a.hits.iter().filter(|h| src.is_empty() || h.source == src).filter(|h| a.find_game.is_empty() || h.game == a.find_game).filter(|h| !a.find_flags[1] || !h.adult).filter(|h| !a.find_flags[0] || !h.check.starts_with("! needs")).filter(|h| !a.find_flags[2] || fits_ally(h)).cloned().collect();
    match a.find_order {
        1 => v.sort_by(|x, y| y.downloads.cmp(&x.downloads)),
        2 => v.sort_by(|x, y| y.updated.cmp(&x.updated)),
        3 => v.sort_by(|x, y| x.name.to_lowercase().cmp(&y.name.to_lowercase())),
        _ => {}
    }
    v
}

pub const ORDERS: [&str; 4] = ["Most endorsed", "Most downloaded", "Newest", "By name"];

/// Fits the Ally: no 4K / 8K texture packs, ENB presets or "ultra" packs, and nothing that measured under 50 fps there
/// (its own words, and the Ally's numbers when there are some).
pub fn fits_ally(h: &sources::Hit) -> bool {
    let t = format!("{} {}", h.name, h.summary).to_lowercase();
    let heavy = ["4k", "8k", "2048x", "4096", "enb", "ultra", "high poly", "hd textures", "16k", "raytrac", "path trac", "parallax"];
    !heavy.iter().any(|w| t.contains(w)) || t.contains("2k") || t.contains("handheld") || t.contains("performance") || t.contains("steam deck")
}

fn find_page(a: &App) -> E<'_, Msg> {
    let p = a.p;
    let total: usize = a.counts.iter().filter_map(|c| c.1.as_ref().ok()).sum();
    let search = row![container(row![crate::nav::field(k::input(&p, "⌕ Search every source", &a.find_q, Msg::FindQ).on_submit(Msg::FindGo), "mods-find", "Search every source"), k::mu1::<Msg>(&p, format!("one search across every source · for all {} of your games", a.games.len()), 11.0)].spacing(10.0).align_y(iced::Center)).width(Length::Fill), k::field(&p, format!("{} ▾", if a.find_game.is_empty() { "All your games".to_string() } else { ui::fit(&a.find_game, 18) }), 170.0, Some(Msg::FindPop("games"))), k::field(&p, format!("{} ▾", ORDERS[a.find_order as usize % 4]), 170.0, Some(Msg::FindPop("order")))].spacing(10.0).align_y(iced::Center);
    let mut tabs = vec![(format!("All sources · {}", commas(total as u64)), a.find_src == 0, Msg::FindSrc(0))];
    for (i, (id, label)) in sources::SOURCES.iter().enumerate() {
        let c = a.counts.iter().find(|c| c.0 == *id).map(|c| match &c.1 {
            Ok(n) => commas(*n as u64),
            Err(_) => "key".into(),
        });
        tabs.push((format!("{} {}", label, c.unwrap_or_default()), a.find_src == (i as u8 + 1), Msg::FindSrc(i as u8 + 1)));
    }
    let flags = row![
        crate::nav::chip(&p, "Works with my mods", if a.find_flags[0] { Ch::Acc } else { Ch::Plain }, Sz::Md, Some(Msg::FindFlag(0))),
        crate::nav::chip(&p, "Hide adult mods", if a.find_flags[1] { Ch::Acc } else { Ch::Plain }, Sz::Md, Some(Msg::FindFlag(1))),
        crate::nav::chip(&p, "Fits the Ally", if a.find_flags[2] { Ch::Acc } else { Ch::Plain }, Sz::Md, Some(Msg::FindFlag(2)))
    ]
    .spacing(6.0);
    let head = column![search, row![k::tabs(&p, tabs), k::fill(), flags].align_y(iced::Center)].spacing(10.0);
    let hits = shown_hits(a);
    let mut grid = Column::new().spacing(10.0);
    for pair in hits.chunks(2).take(6).enumerate() {
        let mut r = Row::new().spacing(10.0);
        for (j, h) in pair.1.iter().enumerate() {
            let i = pair.0 * 2 + j;
            let on = i == a.find_pick;
            let stat = if h.endorsed > 0 { format!("{} endorsed · {} downloads", commas(h.endorsed), commas(h.downloads)) } else { format!("{} downloads", commas(h.downloads)) };
            let cc = if h.check.starts_with('!') { k::YELLOW } else { k::GREEN };
            let inner = row![banner(&h.game, 110.0, 80.0, 7.0), column![row![src_tag(&p, h.source), t(h.game.clone(), 11.0, p.muted)].spacing(6.0).align_y(iced::Center), tb(ui::fit(&h.name, 40), 14.0, p.text), k::mu(&p, stat, 11.0), t(format!("{} {}", if cc == k::GREEN { "✓" } else { "" }, ui::fit(&h.check, 60)), 11.0, cc)].spacing(3.0)].spacing(12.0).align_y(iced::Center);
            r = r.push(crate::nav::click(container(inner).padding(10.0).width(Length::FillPortion(1)).style(hearth_oss_kit_a::glass_box(&p, p.text, p.panel, p.r(10.0), Some((if on { p.accent } else { p.line }, if on { 2.0 } else { 1.0 })))), Some(Msg::FindPick(i))));
        }
        if pair.1.len() == 1 {
            r = r.push(Space::new().width(Length::FillPortion(1)));
        }
        grid = grid.push(r);
    }
    if hits.is_empty() {
        let mut why = Column::new().spacing(4.0).push(k::mu(&p, if a.find_q.is_empty() { "Type what you're looking for: every source is asked at once, for all your games." } else { "Nothing found yet." }, 12.0));
        for (id, r) in &a.counts {
            if let Err(e) = r {
                why = why.push(row![src_tag(&p, id), k::mu1::<Msg>(&p, e.clone(), 11.0)].spacing(6.0));
            }
        }
        grid = grid.push(why);
    }
    // whole sets: Wabbajack's gallery (Nexus Collections, Thunderstore packs and CurseForge modpacks show with their source when found)
    let lists = a.sets["lists"].as_array().or(a.sets.as_array()).cloned().unwrap_or_default();
    let mut sets = Row::new().spacing(10.0);
    // the four kinds (sets.rs): Nexus Collection, Wabbajack list, Thunderstore pack, CurseForge modpack
    for (i, c) in a.wsets.iter().enumerate() {
        let card = column![
            stack![if c["kind"] == "wabbajack" { modlist_pic(&c, 0.0, 100.0, 8.0) } else { banner(&s(&c["game"]), 0.0, 100.0, 8.0) }, container(k::tag::<Msg>(&p, s(&c["label"]), Tag::Dk)).padding(8.0)],
            tb(ui::fit(&s(&c["title"]), 26), 15.0, p.text),
            k::mu(&p, [s(&c["game"]), s(&c["size"])].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · "), 11.0),
            k::mu(&p, s(&c["have"]), 11.0),
            crate::nav::chip(&p, s(&c["install"]), Ch::Acc, Sz::Md, Some(Msg::WSetInstall(i)))
        ]
        .spacing(5.0);
        sets = sets.push(container(card).padding(8.0).width(Length::FillPortion(1)).style(hearth_oss_kit_a::glass_box(&p, p.text, p.panel2, p.r(10.0), Some((p.line, 1.0)))));
    }
    if a.sets_pending {
        sets = sets.push(column![k::mu(&p, "A set is going in", 11.0), crate::nav::chip(&p, "Next file ›", Ch::Plain, Sz::Md, Some(Msg::SetNext))].spacing(4.0));
    }
    for (i, l) in lists.iter().take(if a.wsets.is_empty() { 4 } else { 0 }).enumerate() {
        let title = s(&l["title"]);
        let card = column![
            stack![modlist_pic(l, 0.0, 100.0, 8.0), container(k::tag::<Msg>(&p, "Wabbajack list", Tag::Dk)).padding(8.0)],
            tb(ui::fit(&title, 26), 15.0, p.text),
            k::mu(&p, format!("{} · {}", s(&l["game"]), s(&l["size"])), 11.0),
            crate::nav::chip(&p, "Install the list", Ch::Acc, Sz::Md, Some(Msg::SetInstall(i)))
        ]
        .spacing(5.0);
        sets = sets.push(container(card).padding(8.0).width(Length::FillPortion(1)).style(hearth_oss_kit_a::glass_box(&p, p.text, p.panel2, p.r(10.0), Some((p.line, 1.0)))));
    }
    let sets = k::card(&p, column![row![tb("Whole sets, installed in one go", 15.0, p.text), k::mu1::<Msg>(&p, "collections, modlists and modpacks · each goes into a new profile, your others stay as they are", 11.0), k::fill(), crate::nav::click(t("All sets ›", 11.0, p.accent), Some(Msg::Go(Page::Modlists)))].spacing(10.0).align_y(iced::Center), gap(8.0), sets]);
    let items: Vec<(&'static str, E<'_, Msg>)> = vec![("search", head.into()), ("results", scrollable(grid).height(Length::Fill).into()), ("sets", sets), ("picked", picked_card(a, &hits))];
    hearth_ui::arrange::parts(
        &a.describe,
        &p,
        "find",
        items,
        |ps| container(column![ps.take("search"), row![column![container(ps.take("results")).height(Length::FillPortion(3)), container(ps.take("sets")).height(Length::FillPortion(2))].spacing(12.0).width(Length::FillPortion(8)), container(ps.take("picked")).width(Length::FillPortion(4))].spacing(14.0).height(Length::Fill)].spacing(12.0)).padding(k::pad(14.0, 16.0, 8.0, 16.0)).into(),
        Msg::Describe,
    )
}

/// Another result doing the same job: the same game and the same kind (Nexus Mods' category when known), with the
/// same main words in its name (a map, a weather, a lighting mod…).
pub fn same_job(hits: &[sources::Hit], h: &sources::Hit) -> Option<String> {
    const STOP: &[&str] = &["the", "and", "for", "mod", "mods", "of", "a", "se", "ae", "sse", "skyrim", "fallout", "edition", "special", "patch", "fix", "fixes", "with", "-", "·"];
    let words = |n: &str| -> Vec<String> { n.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| w.len() > 2 && !STOP.contains(w)).map(str::to_string).collect() };
    let mine = words(&h.name);
    hits.iter().filter(|x| x.name != h.name && x.game == h.game && (h.category.is_empty() || x.category.is_empty() || x.category == h.category)).find(|x| {
        let w = words(&x.name);
        let shared = w.iter().filter(|z| mine.contains(z)).count();
        shared >= 1 && (shared * 2 >= mine.len().min(w.len()).max(1))
    }).map(|x| x.name.clone())
}

fn picked_card(a: &App, hits: &[sources::Hit]) -> E<'static, Msg> {
    let p = a.p;
    let Some(h) = hits.get(a.find_pick).cloned() else {
        return k::card(&p, column![k::h2::<Msg>(&p, "The picked mod"), k::mu(&p, "Pick a result: what it needs, whether it works with your mods, and which file.", 12.0)].spacing(8.0));
    };
    let stat = |l: &str, v: String| -> E<'static, Msg> { column![k::cap::<Msg>(&p, l.to_string()), tb(v, 16.0, p.text)].spacing(1.0).into() };
    let top = stack![banner(&h.game, 0.0, 160.0, 10.0), container(column![row![src_tag(&p, h.source), k::tag::<Msg>(&p, h.game.clone(), Tag::Dk)].spacing(6.0), tb(ui::fit(&h.name, 30), 24.0, Color::WHITE)].spacing(6.0)).padding(16.0).align_y(iced::alignment::Vertical::Bottom).height(Length::Fixed(160.0))];
    let mut c = Column::new().spacing(8.0).push(top).push(row![stat("Endorsed", commas(h.endorsed)), stat("Downloads", commas(h.downloads)), stat("Version", h.version.clone()), stat("Updated", h.updated.clone())].spacing(18.0)).push(k::para(p.muted, ui::fit(&h.summary, 200), 11.0));
    c = c.push(k::cap(&p, "Needs · pulled in by themselves"));
    let mine: Vec<String> = a.mods().iter().filter_map(|m| m["name"].as_str().map(|x| x.to_lowercase())).collect();
    if h.needs.is_empty() {
        c = c.push(k::mu(&p, if h.preview.is_empty() && h.source == "nexus" { "Reading its page's requirements…" } else { "Nothing else." }, 11.0));
    }
    for nd in &h.needs {
        let l = nd.to_lowercase();
        let have = mine.iter().any(|m| m.contains(&l) || (l.contains(m.as_str()) && m.len() > 4));
        c = c.push(kvl(&p, nd.clone(), if have { "you have it" } else { "gets it too" }, if have { p.muted } else { k::BLUE }));
    }
    c = c.push(k::cap(&p, "Works with your other mods?"));
    let total = a.mods().iter().filter(|m| m["kind"] == "mod").count();
    let files_words = if h.clash.is_empty() { "No missing requirements.".to_string() } else { format!("No missing requirements · {}.", h.clash) };
    c = c.push(if h.check.starts_with('!') { box_note(&p, "Not yet", h.check.clone(), k::YELLOW) } else { box_note(&p, format!("Yes, checked against your {total} mods"), files_words, k::GREEN) });
    if let Some(o) = same_job(hits, &h) {
        c = c.push(box_note(&p, "One to choose", format!("{o} (in results) does the same job: have one or the other."), k::YELLOW));
    }
    let also = crate::sync::with_game(&a.devices, &h.game);
    if !also.is_empty() {
        let names = also.iter().filter_map(|d| d["name"].as_str()).map(|n| format!("the {}", n.trim_start_matches("the "))).collect::<Vec<_>>().join(", ");
        c = c.push(row![k::mu1::<Msg>(&p, format!("Also on: {names} ({} there too) ·", crate::sync::short(&h.game)), 11.0), crate::nav::click(t(" Add there as well", 11.0, p.accent), Some(Msg::AlsoAdd))].align_y(iced::Center));
    }
    if !h.files.is_empty() {
        c = c.push(k::cap(&p, "Which file")).push(crate::nav::seg(&p, h.files.iter().enumerate().take(4).map(|(i, f)| (ui::fit(&f.0, 22), i == a.find_file, Msg::FindFile(i))).collect()));
    }
    let more_mods = h.needs.iter().filter(|nd| { let l = nd.to_lowercase(); !mine.iter().any(|m| m.contains(&l) || (l.contains(m.as_str()) && m.len() > 4)) }).count();
    let install_words = if more_mods == 0 { "Install".to_string() } else { format!("Install · {more_mods} more mod{} with it", if more_mods == 1 { "" } else { "s" }) };
    c = c.push(k::fill()).push(row![crate::nav::chip(&p, install_words, Ch::Acc, Sz::Lg, Some(Msg::FindInstall)), crate::nav::chip(&p, "Endorse", Ch::Plain, Sz::Lg, (h.source == "nexus").then_some(Msg::Endorse)), crate::nav::chip(&p, "Page", Ch::Plain, Sz::Lg, Some(Msg::Open(h.page.clone())))].spacing(8.0));
    c = c.push(k::mu(&p, "Free account: one click on \"Mod Manager Download\" · Premium: straight in", 11.0));
    k::card(&p, scrollable(c).height(Length::Fill))
}

// ================================================================== board 4: Updates and going back

pub fn snap_name(s: &logic::Snap) -> String {
    if !s.name.is_empty() {
        s.name.clone()
    } else {
        format!("{}'s setup", hearth_ui::time::when(s.at).split(',').next().unwrap_or(""))
    }
}

fn updates_page(a: &App) -> E<'_, Msg> {
    let p = a.p;
    let checked = a.updates["checked"].as_i64().map(|t| format!("checked {}", hearth_ui::time::when(t))).unwrap_or_else(|| "not checked yet".into());
    let banner_ = container(row![k::dot(k::GREEN, 8.0), tb("Nothing updates by itself.", 13.0, p.text), t("Hearth checks every mod's page each night and tells you; you pick what goes in, and a snapshot is made first.", 12.0, p.muted), k::fill(), k::mu1::<Msg>(&p, checked, 11.0), crate::nav::chip(&p, "Check now", Ch::Plain, Sz::Md, Some(Msg::CheckNow))].spacing(10.0).align_y(iced::Center))
        .padding(12.0)
        .width(Length::Fill)
        .style(hearth_oss_kit_a::glass_box(&p, p.text, Pal::mix(p.panel, k::GREEN, 0.08), p.r(10.0), Some((Pal::mix(p.line, k::GREEN, 0.4), 1.0))));
    let items: Vec<(&'static str, E<'_, Msg>)> = vec![("banner", banner_.into()), ("updates", updates_card(a)), ("snapshots", snaps_card(a)), ("saves", saves_card(a)), ("how", how_card(a))];
    hearth_ui::arrange::parts(
        &a.describe,
        &p,
        "updates",
        items,
        |ps| container(column![ps.take("banner"), row![container(ps.take("updates")).width(Length::FillPortion(4)), container(ps.take("snapshots")).width(Length::FillPortion(4)), column![ps.take("saves"), container(ps.take("how")).height(Length::Fill)].spacing(12.0).width(Length::FillPortion(4))].spacing(14.0).height(Length::Fill)].spacing(12.0)).padding(k::pad(14.0, 16.0, 8.0, 16.0)).into(),
        Msg::Describe,
    )
}

fn updates_card(a: &App) -> E<'static, Msg> {
    let p = a.p;
    let all: Vec<Value> = a.updates["updates"].as_array().cloned().unwrap_or_default();
    let game = a.game().map(|g| g.title.clone()).unwrap_or_default();
    let pinned: Vec<String> = a.settings["pinned"].as_array().cloned().unwrap_or_default().iter().map(s).collect();
    let this: Vec<&Value> = all.iter().filter(|u| s(&u["game"]) == game).collect();
    let shown: Vec<Value> = match a.upd_tab {
        0 => this.iter().map(|x| (*x).clone()).collect(),
        2 => Vec::new(),
        _ => all.clone(),
    };
    let picked = all.iter().filter(|u| u["picked"] == true).count();
    let mut c = Column::new().spacing(6.0).push(row![k::h2::<Msg>(&p, format!("Updates · {}", all.len())), k::gap(8.0, 1.0), k::tabs(&p, vec![(format!("This game {}", this.len()), a.upd_tab == 0, Msg::UpdTab(0)), (format!("All games {}", all.len()), a.upd_tab == 1, Msg::UpdTab(1)), (format!("Pinned {}", pinned.len()), a.upd_tab == 2, Msg::UpdTab(2))]), k::fill(), crate::nav::chip(&p, format!("Update {picked} picked"), Ch::Acc, Sz::Sm, (picked > 0).then_some(Msg::UpdateApply))].spacing(6.0).align_y(iced::Center));
    let pick = if a.upd_pick.is_empty() { shown.first().map(|u| s(&u["id"])).unwrap_or_default() } else { a.upd_pick.clone() };
    for u in &shown {
        let id = s(&u["id"]);
        let tag = match s(&u["tag"]).as_str() {
            "crash" => k::tag::<Msg>(&p, "Fixes your crash", Tag::Bad),
            "new-game" => k::tag::<Msg>(&p, "New game best", Tag::Warn),
            _ => k::tag::<Msg>(&p, "Safe", Tag::Ok),
        };
        let other = if s(&u["game"]) != game { format!(" · {}", s(&u["game"])) } else { String::new() };
        let size = u["size"].as_u64().map(|b| format!(" · {}", k::size_words(b))).unwrap_or_default();
        let r = row![k::check::<Msg>(&p, u["picked"] == true, "", Msg::UpdTick(id.clone())), column![row![tb(s(&u["mod"]), 13.0, p.text), k::mu1::<Msg>(&p, other, 11.0)], row![t(format!("{} → ", s(&u["from"])), 11.0, p.muted), t(s(&u["to"]), 11.0, k::GREEN), k::mu1::<Msg>(&p, format!("{size} · {}", s(&u["date"]).chars().take(10).collect::<String>()), 11.0)]].width(Length::Fill), src_tag(&p, &s(&u["source"])), tag].spacing(8.0).align_y(iced::Center);
        let on = id == pick;
        c = c.push(crate::nav::click(container(r).padding(7.0).width(Length::Fill).style(hearth_oss_kit_a::glass_box(&p, p.text, if on { Pal::mix(p.panel, p.accent, 0.12) } else { Color::TRANSPARENT }, p.r(8.0), None)), Some(Msg::UpdPick(id.clone()))));
        if on {
            let mut log = Column::new().spacing(3.0);
            for l in u["changelog"].as_array().cloned().unwrap_or_default().iter().take(5) {
                log = log.push(t(format!("• {}", s(l)), 12.0, p.text));
            }
            if u["changelog"].as_array().map(|x| x.is_empty()).unwrap_or(true) {
                log = log.push(k::mu(&p, "Its author wrote no changelog for this version.", 11.0));
            }
            c = c.push(k::cap(&p, "What changed (its author's changelog)")).push(container(log).padding(10.0).width(Length::Fill).style(hearth_oss_kit_a::glass_box(&p, p.text, p.bg, p.r(8.0), Some((p.line, 1.0)))));
        }
    }
    // A newer Fallout 34 than the one converted (Whole-game conversions; nothing updates by itself)
    for u in crate::conv::updates().into_iter().filter(|_| a.upd_tab != 2) {
        let r = row![column![tb(s(&u["name"]), 13.0, p.text), row![t(format!("{} → ", s(&u["from"])), 11.0, p.muted), t(s(&u["to"]), 11.0, k::GREEN), k::mu1::<Msg>(&p, " · only what changed is converted again", 11.0)]].width(Length::Fill), k::tag::<Msg>(&p, "Whole-game conversion", Tag::Bl), crate::nav::chip(&p, "Update", Ch::Acc, Sz::Sm, Some(Msg::Conv(crate::conv::Act::Start("f34"))))].spacing(8.0).align_y(iced::Center);
        c = c.push(container(r).padding(7.0).width(Length::Fill));
    }
    if shown.is_empty() && crate::conv::updates().is_empty() {
        c = c.push(k::mu(&p, if a.upd_tab == 2 { "Nothing pinned." } else { "Nothing new on the mods' pages. Check now asks again." }, 12.0));
    }
    for gone in a.updates["gone"].as_array().cloned().unwrap_or_default().iter().take(1) {
        c = c.push(k::cap(&p, "Gone from its site")).push(box_note(&p, format!("{} was taken down", s(&gone["mod"])), "Your copy stays on the home server, so this setup and its snapshots still work.", k::BLUE)).push(crate::nav::click(t("Find one like it ›", 11.0, p.accent), Some(Msg::FindLike(s(&gone["mod"])))));
    }
    let devs = crate::sync::with_game(&a.devices, &game);
    if !devs.is_empty() {
        c = c.push(k::cap(&p, "Same updates on your other devices"));
        for x in devs.iter().take(3) {
            let prof = x["games"].as_array().and_then(|g| g.iter().find(|y| y["title"].as_str() == Some(game.as_str()))).map(|y| s(&y["profile"])).unwrap_or_default();
            let theirs: Vec<String> = x["updates"].as_array().cloned().unwrap_or_default().iter().filter(|u| s(&u["game"]) == game).map(|u| s(&u["mod"])).collect();
            let words = if x["state"] == "away" { "away: gets them when it's back".to_string() } else if theirs.is_empty() { "up to date there".to_string() } else { format!("waiting there too: {}", theirs.join(", ")) };
            c = c.push(kvl(&p, format!("{} · {}", s(&x["name"]), prof), ui::fit(&words, 40), p.muted));
        }
    }
    if !pinned.is_empty() {
        c = c.push(row![k::mu1::<Msg>(&p, format!("Pinned and never offered: {}", pinned.join(", ")), 11.0), crate::nav::click(t(" · Change", 11.0, p.accent), Some(Msg::UpdTab(2)))]);
    }
    k::card(&p, scrollable(c).height(Length::Fill))
}

fn snaps_card(a: &App) -> E<'static, Msg> {
    let p = a.p;
    let mut c = Column::new().spacing(4.0).push(row![k::h2::<Msg>(&p, "Snapshots"), k::mu1::<Msg>(&p, "the whole setup, before every change", 11.0), k::fill(), crate::nav::click(t("+ Take one now", 11.0, p.accent), Some(Msg::TakeSnap))].spacing(8.0).align_y(iced::Center));
    let snaps = &a.detail.snaps;
    for (i, sn) in snaps.iter().enumerate().take(8) {
        let on = i == a.snap_pick;
        let dot = container(Space::new()).width(Length::Fixed(12.0)).height(Length::Fixed(12.0)).style(ui::boxed(if i == 0 { k::GREEN } else if on { p.accent } else { p.bg }, 6.0, Some((if on || i == 0 { Color::TRANSPARENT } else { p.muted }, 1.5))));
        let when = hearth_ui::time::when(sn.at);
        let title = if sn.name.is_empty() { when } else { format!("{when} · {}", sn.name) };
        let words = format!("{} · {} mods · {}", sn.why, sn.mods, sn.profile);
        let r = row![dot, column![tb(title, 13.0, p.text), k::mu(&p, words, 11.0)].spacing(1.0)].spacing(12.0).align_y(iced::Center);
        c = c.push(crate::nav::click(container(r).padding(8.0).width(Length::Fill).style(hearth_oss_kit_a::glass_box(&p, p.text, if on { Pal::mix(p.panel, p.accent, 0.12) } else { Color::TRANSPARENT }, p.r(8.0), on.then_some((Pal::mix(p.line, p.accent, 0.5), 1.0)))), Some(Msg::SnapPick(i))));
    }
    if snaps.is_empty() {
        c = c.push(k::mu(&p, if a.detail.organizer { "No snapshots yet: one is made before every change, or + Take one now." } else { "Snapshots are kept for games with a Hearth Mod Organizer instance." }, 12.0));
    }
    let mut go: Option<String> = None;
    if let Some(sn) = snaps.get(a.snap_pick).filter(|_| a.snap_pick > 0) {
        let name = snap_name(sn);
        let mut d = Column::new().spacing(4.0).push(k::cap(&p, format!("Going back to {name} changes")));
        for (l, r) in logic::diff(sn, &a.profile_dir(), &a.mods_dir()) {
            d = d.push(kvl(&p, l, r, p.muted));
        }
        let since = a.detail.saves.iter().filter(|x| x.2 as i64 > sn.at).count();
        d = d.push(kvl(&p, "Saves made since", format!("{since}, kept"), p.muted));
        c = c.push(gap(6.0)).push(container(d).padding(12.0).width(Length::Fill).style(hearth_oss_kit_a::glass_box(&p, p.text, p.panel2, p.r(9.0), Some((p.line, 1.0)))));
        go = Some(name);
    }
    c = c.push(k::fill());
    if let Some(name) = go {
        c = c.push(container(crate::nav::chip(&p, format!("↶ Go back to {name}"), Ch::Acc, Sz::Lg, Some(Msg::GoBack))).center_x(Length::Fill)).push(container(k::mu(&p, "Tonight's setup becomes a snapshot too, so you can come forward again", 11.0)).center_x(Length::Fill));
    }
    k::card(&p, scrollable(c).height(Length::Fill))
}

fn saves_card(a: &App) -> E<'static, Msg> {
    let p = a.p;
    let on: Vec<String> = a.plugins().iter().filter(|x| x["active"] == true).map(|x| s(&x["name"]).to_lowercase()).collect();
    let mut c = Column::new().spacing(6.0).push(heading(&p, "Saves that need a mod", k::mu1(&p, format!("{} · {}", a.profile(), a.detail.saves.len()), 11.0))).push(k::para(p.muted, "Each save remembers the mods it was made with. Going back or turning a mod off shows which saves it would break.", 11.0));
    let mut needing = None;
    for (_, sv, mt) in a.detail.saves.iter().take(4) {
        let missing: Vec<&String> = sv.plugins.iter().filter(|x| !on.contains(&x.to_lowercase())).collect();
        let tag = if let Some(m) = missing.first() {
            needing = Some(m.trim_end_matches(".esp").trim_end_matches(".esm").to_string());
            k::tag::<Msg>(&p, format!("Needs {}", m.trim_end_matches(".esp").trim_end_matches(".esm")), Tag::Warn)
        } else {
            k::tag::<Msg>(&p, "Works now", Tag::Ok)
        };
        c = c.push(row![banner(&sv.place, 60.0, 34.0, 5.0), column![tb(sv.place.clone(), 12.0, p.text), k::mu(&p, format!("{} · level {}", hearth_ui::time::when(*mt as i64), sv.level), 10.0)].width(Length::Fill), tag].spacing(10.0).align_y(iced::Center));
    }
    if a.detail.saves.is_empty() {
        c = c.push(k::mu(&p, "No saves in this profile yet.", 11.0));
    }
    if let Some(m) = needing {
        c = c.push(box_note(&p, format!("Loading a marked save without {m}: Hearth asks first"), format!("and offers to turn {m} on for that start only."), k::YELLOW));
    }
    k::card_fit(&p, c)
}

fn how_card(a: &App) -> E<'static, Msg> {
    let p = a.p;
    let every = match a.settings["checkUpdates"].as_str().unwrap_or("night") {
        "never" => 0,
        "open" => 2,
        _ => 1,
    };
    let sw = |label: &str, key: &'static str, d: bool| -> E<'static, Msg> {
        let on = a.setting(key, d);
        crate::nav::click(row![t(label.to_string(), 12.0, p.text), k::fill(), k::switch(&p, on, Some(Msg::Setting(key, !on)))].align_y(iced::Center), Some(Msg::Setting(key, !on)))
    };
    let mut c = Column::new().spacing(8.0).push(k::h2::<Msg>(&p, "How updates work"));
    c = c.push(row![t("Check for updates", 12.0, p.text), k::fill(), crate::nav::seg(&p, vec![("Never".into(), every == 0, Msg::CheckEvery(0)), ("Every night".into(), every == 1, Msg::CheckEvery(1)), ("When I open it".into(), every == 2, Msg::CheckEvery(2))])].align_y(iced::Center));
    c = c.push(sw("Install updates by themselves", "autoInstall", false)).push(sw("Tell me on the Ally and the TV", "tellDevices", true));
    let days = a.settings["keepSnapshots"].as_u64().unwrap_or(60);
    c = c.push(row![t("Keep snapshots", 12.0, p.text), k::fill(), crate::nav::seg(&p, vec![("30 days".into(), days == 30, Msg::KeepSnaps(0)), ("60 days".into(), days == 60, Msg::KeepSnaps(1)), ("90 days".into(), days == 90, Msg::KeepSnaps(2))]), k::mu1::<Msg>(&p, " · up to 20 GB", 11.0)].align_y(iced::Center)).push(sw("Old versions kept on the home server", "keepOld", true));
    c = c.push(k::para(p.muted, "Snapshots are tiny: they note what's on and where; mod files are kept once.", 11.0));
    c = c.push(k::cap(&p, "Or go back one mod only"));
    let mods = a.mods();
    for (m, vs) in a.detail.versions.iter().take(4) {
        let now_v = mods.iter().find(|x| s(&x["id"]) == *m).map(|x| s(&x["version"])).unwrap_or_default();
        let mut seg = vec![(format!("{} now", if now_v.is_empty() { "this".to_string() } else { now_v }), true, Msg::Tick)];
        for (f, v) in vs.iter().take(3) {
            seg.push((if v.is_empty() { f.clone() } else { v.clone() }, false, Msg::UseVersion(m.clone(), f.clone())));
        }
        c = c.push(row![tb(ui::fit(m, 22), 12.0, p.text), k::mu1::<Msg>(&p, " · versions kept", 11.0), k::fill(), crate::nav::seg(&p, seg)].align_y(iced::Center));
    }
    if a.detail.versions.is_empty() {
        c = c.push(k::mu(&p, "Each mod's older versions are kept when an update replaces it (Replace it, Update): then one mod can go back alone.", 11.0));
    }
    k::card(&p, scrollable(c).height(Length::Fill))
}

// ================================================================== board 5: Crashes

fn crash_page(a: &App) -> E<'_, Msg> {
    let p = a.p;
    let Some((file, c, at)) = a.detail.crashes.get(a.crash_pick).cloned() else {
        return container(column![k::h1::<Msg>(&p, "No crashes"), k::para(p.muted, "When a game crashes, its crash log (Crash Logger SSE / F4SE, .NET Script Framework) is read here in plain words, with what probably did it and fixes you can try in one tap. Settings › When a game crashes can get Crash Logger for the games that need it.", 13.0)].spacing(10.0).max_width(640.0)).padding(40.0).into();
    };
    let mods_dir = a.mods_dir();
    let suspects: Vec<(String, String)> = c.suspects.iter().map(|m| (m.clone(), logic::mod_with_file(&mods_dir, m).unwrap_or_else(|| m.trim_end_matches(".dll").to_string()))).collect();
    let first = suspects.first().map(|x| x.1.clone()).unwrap_or_else(|| "the game itself".into());
    let ups = a.updates["updates"].as_array().cloned().unwrap_or_default();
    let fix = ups.iter().find(|u| s(&u["mod"]).eq_ignore_ascii_case(&first)).cloned();
    let objects = c.objects.first().cloned().unwrap_or_default();
    let place = if objects.to_lowercase().contains("menu") { format!("{}'s menu", first) } else { first.clone() };
    let title = match &fix {
        Some(u) => format!("Crashed in {place}: update {} to {}", s(&u["mod"]), s(&u["to"])),
        None => format!("Crashed in {place}"),
    };
    let ver = a.mods().iter().find(|m| s(&m["name"]).eq_ignore_ascii_case(&first)).map(|m| s(&m["version"])).unwrap_or_default();
    let play = more::play_before(at as i64);
    let into_play = match &play {
        Some(pl) => format!("{} min into play · {}", ((at as i64 - pl["at"].as_i64().unwrap_or(0)) / 60).max(0), pl["profile"].as_str().unwrap_or("")),
        None => a.profile(),
    };
    let mut words = format!("{} {} while {}. The crash log points at {first} {ver}", a.game().map(|g| g.short()).unwrap_or_default(), logic::exception_words(&c.exception), if objects.is_empty() { "it ran".into() } else { format!("{} was open", objects) });
    if let Some(u) = &fix {
        words.push_str(&format!(", and its own changelog for {} is out.", s(&u["to"])));
    } else {
        words.push('.');
    }
    let head = container(column![
        row![k::tag::<Msg>(&p, format!("Crashed {}", hearth_ui::time::when(at as i64)), Tag::Bad), k::tag::<Msg>(&p, into_play, Tag::Dk), k::tag::<Msg>(&p, "Crash log read", Tag::Dk)].spacing(6.0),
        row![column![tb(title, 28.0, p.text), k::para(p.muted, words, 13.0)].spacing(6.0).width(Length::Fill), crate::nav::chip(&p, if fix.is_some() { "Update and play" } else { "Test start without it" }, Ch::Acc, Sz::Lg, Some(Msg::FixStep(if fix.is_some() { 1 } else { 2 }))), crate::nav::chip(&p, "Send logs", Ch::Plain, Sz::Lg, Some(Msg::SendLogs))].spacing(10.0).align_y(iced::Center)
    ]
    .spacing(8.0))
    .padding(16.0)
    .width(Length::Fill)
    .style(hearth_oss_kit_a::glass_box(&p, p.text, Pal::mix(p.panel, k::RED, 0.12), p.r(12.0), Some((Pal::mix(p.line, k::RED, 0.4), 1.0))));
    let step = |i: u8, title: String, words: &str, btn: &str| -> E<'static, Msg> {
        let r = row![container(tb(i.to_string(), 11.0, if i == 1 { p.ink } else { p.text })).center_x(Length::Fixed(24.0)).center_y(Length::Fixed(24.0)).style(hearth_oss_kit_a::glass_box(&p, p.text, if i == 1 { p.accent } else { p.panel2 }, 12.0, None)), column![tb(title, 13.0, p.text), k::mu(&p, words.to_string(), 11.0)].width(Length::Fill), crate::nav::chip(&p, btn.to_string(), if i == 1 { Ch::Acc } else { Ch::Plain }, Sz::Sm, Some(Msg::FixStep(i)))].spacing(10.0).align_y(iced::Center);
        container(r).padding(10.0).width(Length::Fill).style(hearth_oss_kit_a::glass_box(&p, p.text, p.panel2, p.r(9.0), Some((if i == 1 { p.accent } else { p.line }, 1.0)))).into()
    };
    let last_good = a.detail.snaps.iter().find(|x| !x.crashed && x.at < at as i64).map(snap_name).unwrap_or_else(|| "the last setup".into());
    let fixc = k::card_fit(
        &p,
        column![
            heading(&p, "Fix it in one tap", k::mu1(&p, "a snapshot comes first", 11.0)),
            step(1, fix.as_ref().map(|u| format!("Update {} to {}", s(&u["mod"]), s(&u["to"]))).unwrap_or_else(|| format!("Look for an update to {first}")), "fixes this crash, says its changelog", "Do it"),
            step(2, format!("Turn {first} off for one test start"), "to the main menu and your last save, then back on", "Try"),
            step(3, format!("Go back to {last_good}"), "the last one that never crashed", "Go back"),
            step(4, "Find it by halves".into(), "turns half of tonight's changes off each start until it's found", "Start")
        ]
        .spacing(8.0),
    );
    let mut which = Column::new().spacing(6.0).push(k::h2::<Msg>(&p, "Which mod probably did it"));
    for (i, (_, m)) in suspects.iter().enumerate().take(3) {
        let (w, frac, col) = match i {
            0 => ("very likely", 0.85, k::RED),
            1 => ("maybe", 0.45, k::YELLOW),
            _ => ("unlikely", 0.1, p.muted),
        };
        let why = if i == 0 { "named on the crash line".to_string() } else { "in the call stack".to_string() };
        which = which.push(row![tb(m.clone(), 13.0, p.text), k::fill(), t(w, 12.0, col)]).push(k::bar(&p, frac, 5.0, Length::Fill)).push(k::mu(&p, why, 11.0));
    }
    if suspects.is_empty() {
        which = which.push(k::mu(&p, "The log names no mod's code: it stopped in the game's own. Find it by halves narrows it down.", 11.0));
    }
    let others = more::others_had(&c, &a.devices);
    which = which.push(gap(6.0)).push(k::cap(&p, "Others had it too"));
    if others.is_empty() {
        which = which.push(k::mu(&p, "Not on Hearth's known crashes list, and none of your other devices had this one.", 11.0));
    }
    for o in others.into_iter().take(2) {
        which = which.push(k::para(p.muted, o, 11.0));
    }
    let which = k::card(&p, scrollable(which).height(Length::Fill));
    // the log
    let mut lines = Column::new().spacing(2.0);
    let (pname, ptext) = a.detail.proton.clone();
    let other: Vec<String> = match a.crash_tab {
        1 if ptext.is_empty() => vec!["Proton's own log isn't there: it's only written when asked for. Press \"Write a debug log next start\" above, start the game again, and it's read here.".into()],
        1 => ptext.lines().map(str::to_string).collect(),
        2 => more::what_ran(&play, &c),
        _ => Vec::new(),
    };
    let shown: Vec<(usize, String)> = if a.crash_tab == 0 { c.lines.iter().cloned().enumerate().take(90).collect() } else { other.into_iter().enumerate().map(|(i, l)| (usize::MAX - i, l)).collect() };
    for (i, l) in shown {
        let mk = c.marked.contains(&i);
        let col = if l.contains("Unhandled") { k::RED } else if mk { k::YELLOW } else { k::rgb("#cfc5bc") };
        lines = lines.push(container(t(l, 11.0, col).font(MONO).wrapping(Wrapping::None)).style(hearth_oss_kit_a::glass_box(&p, p.text, if mk { Pal::mix(p.bg, k::YELLOW, 0.12) } else { Color::TRANSPARENT }, 2.0, None)));
    }
    let what = box_note(&p, "What happened", format!("{} {} inside {}.", a.game().map(|g| g.short()).unwrap_or_default(), logic::exception_words(&c.exception), if suspects.is_empty() { if c.at.is_empty() { first.clone() } else { c.at.clone() } } else { format!("{first}'s code") }), p.muted);
    let nc = more::not_cause(&c);
    let not_cause = box_note(&p, "Not the cause", if nc.is_empty() { "The log doesn't say how memory and the graphics card were doing.".to_string() } else { nc.join(" ") }, k::GREEN);
    let logc = k::card(
        &p,
        column![
            row![k::h2::<Msg>(&p, "The crash log"), k::gap(8.0, 1.0), k::tabs(&p, vec![("Crash Logger's log".into(), a.crash_tab == 0, Msg::CrashTab(0)), ("Proton's log".into(), a.crash_tab == 1, Msg::CrashTab(1)), ("What ran".into(), a.crash_tab == 2, Msg::CrashTab(2))]), k::fill(), { let on = hearth_gaming::launch::debug_log_wanted(); crate::nav::chip(&p, if on { "Debug log: on for the next start" } else { "Write a debug log next start" }, if on { Ch::Acc } else { Ch::Plain }, Sz::Sm, Some(Msg::DebugLog(!on))) }, crate::nav::chip(&p, "Copy", Ch::Plain, Sz::Sm, Some(Msg::CopyLog))].spacing(6.0).align_y(iced::Center),
            row![container(what).width(Length::FillPortion(1)), container(not_cause).width(Length::FillPortion(1))].spacing(8.0),
            container(scrollable(lines).height(Length::Fill).direction(scrollable::Direction::Both { vertical: scrollable::Scrollbar::default(), horizontal: scrollable::Scrollbar::default() })).padding(10.0).height(Length::Fill).width(Length::Fill).style(hearth_oss_kit_a::glass_box(&p, p.text, p.bg, p.r(8.0), Some((p.line, 1.0)))),
            k::mu(&p, match a.crash_tab { 1 => format!("Proton's own log · {pname}"), 2 => "What ran in that start: the program, the profile, the script extender's plugins".to_string(), _ => format!("Read from the log {} writes · lines that matter are marked · {}", if c.logger.is_empty() { "the crash logger" } else { "Crash Logger" }, file.file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_default()) }, 11.0)
        ]
        .spacing(8.0),
    );
    let week = now() - 7 * 86400;
    let fx = more::fixes();
    let mine_n = a.detail.crashes.iter().filter(|x| x.2 as i64 > week).count();
    let theirs: Vec<(String, Value)> = a.devices.iter().flat_map(|d| d["crashes"].as_array().cloned().unwrap_or_default().into_iter().map(move |x| (s(&d["name"]), x))).filter(|(_, x)| x["at"].as_i64().unwrap_or(0) > week).collect();
    let mut lately = Column::new().spacing(6.0).push(heading(&p, "Crashes lately", k::mu1(&p, format!("this week · {}", mine_n + theirs.len()), 11.0)));
    let here = crate::sync::here();
    for (i, (f, cc, t2)) in a.detail.crashes.iter().enumerate().take(3) {
        let m = cc.suspects.first().map(|x| x.trim_end_matches(".dll").to_string()).unwrap_or_else(|| "the game".into());
        let fixed = fx[f.to_string_lossy().as_ref()]["state"] == "fixed";
        let ready = !fixed && ups.iter().any(|u| cc.suspects.iter().any(|x| logic::mod_with_file(&mods_dir, x).map(|mm| mm.eq_ignore_ascii_case(&s(&u["mod"]))).unwrap_or(false)));
        let (tg, kind) = if fixed { ("Fixed", Tag::Ok) } else if ready { ("Fix ready", Tag::Warn) } else { ("Seen", Tag::Dk) };
        lately = lately.push(crate::nav::click(row![k::dot(if i == 0 && !fixed { k::RED } else { p.muted }, 7.0), column![tb(format!("{} · {}", hearth_ui::time::when(*t2 as i64), m), 12.0, p.text), k::mu(&p, format!("{} · the {here}", a.game().map(|g| g.short()).unwrap_or_default()), 10.0)].width(Length::Fill), k::tag::<Msg>(&p, tg, kind)].spacing(8.0).align_y(iced::Center), Some(Msg::CrashPick(i))));
    }
    for (dn, x) in theirs.iter().take(2) {
        lately = lately.push(row![k::dot(p.muted, 7.0), column![tb(format!("{} · {}", hearth_ui::time::when(x["at"].as_i64().unwrap_or(0)), if s(&x["what"]).is_empty() { s(&x["module"]) } else { s(&x["what"]) }), 12.0, p.text), k::mu(&p, format!("{} · the {dn}", crate::sync::short(&s(&x["game"]))), 10.0)].width(Length::Fill), k::tag::<Msg>(&p, if x["fixed"] == true { "Fixed" } else { "Seen" }, if x["fixed"] == true { Tag::Ok } else { Tag::Dk })].spacing(8.0).align_y(iced::Center));
    }
    let lately = k::card_fit(&p, lately);
    let send = k::card_fit(&p, column![k::h2::<Msg>(&p, "Send logs"), k::para(p.muted, "Sends this crash log, Proton's log, the mod list and load order, so it can be looked at. Nothing else from the PC.", 11.0), crate::nav::field(k::input(&p, "Note: what you were doing", &a.note, Msg::Note), "mods-note", "Note"), crate::nav::chip(&p, "Send logs", Ch::Acc, Sz::Lg, Some(Msg::SendLogs))].spacing(8.0));
    let sw = |label: &str, key: &'static str, d: bool| -> E<'static, Msg> {
        let on = a.setting(key, d);
        crate::nav::click(row![t(label.to_string(), 12.0, p.text), k::fill(), k::switch(&p, on, Some(Msg::Setting(key, !on)))].align_y(iced::Center), Some(Msg::Setting(key, !on)))
    };
    let kind = a.inst()["game"].as_str().unwrap_or("").to_string();
    let get_logger: E<'static, Msg> = match more::crash_logger_page(&kind) {
        Some((_, _, name)) if a.detail.crash_logger => k::mu(&p, format!("{name} is in"), 11.0),
        Some((_, _, name)) if a.setting("getCrashLogger", true) => row![k::mu1::<Msg>(&p, format!("{name} isn't in yet ·"), 11.0), crate::nav::click(t(" Get it", 11.0, p.accent), Some(Msg::GetCrashLogger))].into(),
        _ => none(),
    };
    let when = k::card(&p, column![k::h2::<Msg>(&p, "When a game crashes"), sw("Read the crash log and tell me", "readCrash", true), sw("Show it in Game Mode too", "crashGameMode", true), sw("Get Crash Logger for games that need it", "getCrashLogger", true), get_logger, sw("Fix things by itself", "autoFix", false), k::mu(&p, "Off: every fix waits for you", 11.0), k::cap(&p, "After a fix"), k::para(p.muted, "A test start: the game starts with the mods for 60 seconds; still running and no new crash log → you're told it's fixed.", 11.0), crate::nav::chip(&p, if a.testing { "Testing… 60 seconds" } else { "Test start now" }, Ch::Plain, Sz::Md, (!a.testing).then_some(Msg::TestStart))].spacing(8.0));
    let items: Vec<(&'static str, E<'_, Msg>)> = vec![("head", head.into()), ("fix", fixc), ("which", which), ("log", logc), ("lately", lately), ("send", send), ("when", when)];
    hearth_ui::arrange::parts(
        &a.describe,
        &p,
        "crashes",
        items,
        |ps| container(column![ps.take("head"), row![column![ps.take("fix"), container(ps.take("which")).height(Length::Fill)].spacing(12.0).width(Length::FillPortion(3)), container(ps.take("log")).width(Length::FillPortion(5)), column![ps.take("lately"), ps.take("send"), container(ps.take("when")).height(Length::Fill)].spacing(12.0).width(Length::FillPortion(3))].spacing(14.0).height(Length::Fill)].spacing(12.0)).padding(k::pad(14.0, 16.0, 8.0, 16.0)).into(),
        Msg::Describe,
    )
}

/// Board 5's one-tap fixes (a snapshot first).
pub fn fix_step(a: &mut App, i: u8) -> Task<Msg> {
    let Some((_, c, _)) = a.detail.crashes.get(a.crash_pick).cloned() else { return Task::none() };
    let mods_dir = a.mods_dir();
    let first = c.suspects.first().and_then(|m| logic::mod_with_file(&mods_dir, m));
    match i {
        1 => {
            if let Some(m) = &first {
                if let Some(u) = a.updates["updates"].as_array().and_then(|x| x.iter().find(|u| s(&u["mod"]).eq_ignore_ascii_case(m))).map(|u| s(&u["id"])) {
                    if let Some(list) = a.updates["updates"].as_array_mut() {
                        for x in list.iter_mut() {
                            x["picked"] = json!(s(&x["id"]) == u);
                        }
                    }
                    return Task::done(Msg::UpdateApply);
                }
            }
            Task::done(Msg::CheckNow)
        }
        2 => {
            let Some(m) = first else {
                a.said = "The log names no mod to turn off.".into();
                return Task::none();
            };
            if !a.snapshot(&format!("before a test start without {m}")) {
                return Task::none();
            }
            a.said = format!("{m} is off for this start; turn it back on in Mods after.");
            Task::batch([Task::done(Msg::Toggle(m, false)), Task::done(Msg::Play)])
        }
        3 => {
            if let Some(i) = a.detail.snaps.iter().position(|x| !x.crashed) {
                a.snap_pick = i;
                a.page = Page::Updates;
            }
            Task::none()
        }
        _ => {
            // by halves: tonight's changes (since the last snapshot) half off, then a start
            let Some(sn) = a.detail.snaps.first().cloned() else {
                a.said = "There's no earlier snapshot to compare with yet.".into();
                return Task::none();
            };
            let then = std::fs::read_to_string(sn.dir.join("modlist.txt")).unwrap_or_default();
            let now_l = std::fs::read_to_string(a.profile_dir().join("modlist.txt")).unwrap_or_default();
            let new: Vec<String> = now_l.lines().filter(|l| l.starts_with('+') && !then.lines().any(|x| x == *l)).map(|l| l[1..].to_string()).collect();
            if new.is_empty() {
                a.said = "Nothing changed since the last snapshot: Go back finds older ones.".into();
                return Task::none();
            }
            if !a.snapshot("before finding it by halves") {
                return Task::none();
            }
            let half: Vec<String> = new.iter().take(new.len().div_ceil(2)).cloned().collect();
            a.said = format!("Half of tonight's changes are off ({}). Start the game: if it still crashes, it's in the other half.", half.join(", "));
            let mut t: Vec<Task<Msg>> = half.into_iter().map(|m| Task::done(Msg::Toggle(m, false))).collect();
            t.push(Task::done(Msg::Play));
            Task::batch(t)
        }
    }
}

// ================================================================== board 6: Describe it

fn describe_page(a: &App) -> E<'_, Msg> {
    let p = a.p;
    let dev = a.settings["describeFor"].as_str().unwrap_or("the ROG Ally").to_string();
    let mut talk = Column::new().spacing(10.0).push(heading(&p, "Say what you want", k::mu1(&p, format!("for {} · {dev}", a.game().map(|g| g.short()).unwrap_or_default()), 11.0)));
    for x in a.talk["talk"].as_array().cloned().unwrap_or_default() {
        if let Some(y) = x["you"].as_str() {
            talk = talk.push(row![k::fill(), container(t(y.to_string(), 13.0, p.text)).padding(12.0).max_width(420.0).style(hearth_oss_kit_a::glass_box(&p, p.text, Pal::mix(p.panel2, p.accent, 0.15), p.r(10.0), Some((Pal::mix(p.line, p.accent, 0.4), 1.0))))]);
        } else if let Some(r) = x["ai"].as_str() {
            talk = talk.push(container(column![k::para(p.text, r.to_string(), 13.0), k::mu(&p, "Nothing is installed until you say.", 11.0)].spacing(8.0)).padding(12.0).max_width(440.0).style(hearth_oss_kit_a::glass_box(&p, p.text, p.panel2, p.r(10.0), Some((p.line, 1.0)))));
        }
    }
    if a.asking {
        talk = talk.push(k::mu(&p, "Hearth AI is thinking (on the Nvidia PC)…", 12.0));
    }
    let chips = row![crate::nav::chip(&p, "Lighter, 70 fps", Ch::Plain, Sz::Md, Some(Msg::Suggest("Lighter, 70 fps".into()))), crate::nav::chip(&p, "No grass mods", Ch::Plain, Sz::Md, Some(Msg::Suggest("No grass mods".into()))), crate::nav::chip(&p, "Only free sources", Ch::Plain, Sz::Md, Some(Msg::Suggest("Only free sources".into())))].spacing(6.0);
    let say = k::card(
        &p,
        column![
            scrollable(talk).height(Length::Fill),
            chips,
            crate::nav::chip(&p, "Explain the order", Ch::Plain, Sz::Md, Some(Msg::Suggest("Explain the order".into()))),
            k::cap(&p, "You can also ask"),
            k::mu(&p, "\"Why does Skyrim stutter in Riften?\"", 11.0),
            k::mu(&p, "\"Make Fallout 4 run on the Ally\"", 11.0),
            k::mu(&p, "\"Give my Valheim the mods my server uses\"", 11.0),
            row![container(crate::nav::field(k::input(&p, "Tell it more…", &a.ask, Msg::AskText).on_submit(Msg::Ask), "mods-ask", "Tell it more")).width(Length::Fill), crate::nav::chip(&p, "Speak", Ch::Plain, Sz::Md, Some(Msg::Speak)), crate::nav::chip(&p, "Send", Ch::Acc, Sz::Md, Some(Msg::Ask))].spacing(6.0).align_y(iced::Center),
            k::mu(&p, "Hearth AI on the Nvidia PC · reads mod pages, your setup and the Ally's numbers · nothing leaves home", 11.0)
        ]
        .spacing(8.0),
    );
    let set = &a.talk["set"];
    let groups = set["groups"].as_array().cloned().unwrap_or_default();
    let count: usize = groups.iter().map(|g| g["mods"].as_array().map(|m| m.len()).unwrap_or(0)).sum();
    let mut sc = Column::new().spacing(4.0).push(heading(&p, format!("The proposed set · {count} mods"), row![k::tag::<Msg>(&p, "Not installed", Tag::Warn), k::mu1::<Msg>(&p, "in this order · lower wins", 11.0)].spacing(8.0).into()));
    sc = sc.push(row![container(k::cap::<Msg>(&p, "#  Mod")).width(Length::FillPortion(6)), container(k::cap::<Msg>(&p, "From")).width(Length::FillPortion(2)), container(k::cap::<Msg>(&p, "Ally fps")).width(Length::FillPortion(1)), container(k::cap::<Msg>(&p, "Size")).width(Length::FillPortion(1))].spacing(6.0));
    let mut i = 0;
    let mut fps = 0i64;
    for g in &groups {
        sc = sc.push(t(s(&g["name"]).to_uppercase(), 11.0, p.accent));
        for m in g["mods"].as_array().cloned().unwrap_or_default() {
            i += 1;
            let f = m["fps"].as_i64().unwrap_or(0);
            fps += f;
            sc = sc.push(row![container(t(format!("{i:>2}  {}", s(&m["name"])), 12.0, p.text).wrapping(Wrapping::None)).width(Length::FillPortion(6)), container(src_tag(&p, &s(&m["source"]))).width(Length::FillPortion(2)), container(t(if f > 0 { format!("+{f}") } else if f < 0 { format!("−{}", -f) } else { "0".into() }, 12.0, if f < 0 { k::RED } else { k::GREEN })).width(Length::FillPortion(1)), container(t(s(&m["size"]), 11.0, p.muted)).width(Length::FillPortion(1))].spacing(6.0).align_y(iced::Center));
        }
    }
    if groups.is_empty() {
        sc = sc.push(k::mu(&p, "Say what you want on the left: Hearth AI proposes a set of mods, in their order, with what each costs on the device. Nothing is installed until you say.", 12.0));
    } else {
        let mut why = Column::new().spacing(3.0).push(k::cap(&p, "Why this order"));
        for w in set["why"].as_array().cloned().unwrap_or_default() {
            why = why.push(t(s(&w), 12.0, p.text));
        }
        sc = sc.push(gap(6.0)).push(container(why).padding(12.0).width(Length::Fill).style(hearth_oss_kit_a::glass_box(&p, p.text, p.panel2, p.r(9.0), Some((p.line, 1.0)))));
        let all: Vec<Value> = groups.iter().flat_map(|g| g["mods"].as_array().cloned().unwrap_or_default()).collect();
        let size: f64 = all.iter().map(|m| size_of(&s(&m["size"]))).sum();
        let home = all.iter().filter(|m| s(&m["source"]).eq_ignore_ascii_case("Home server")).count();
        let nexus = all.iter().filter(|m| s(&m["source"]).eq_ignore_ascii_case("Nexus Mods")).count();
        let fps_w = if fps < 0 { format!("−{} fps", -fps) } else { format!("+{fps} fps") };
        sc = sc.push(k::fill()).push(row![k::mu1::<Msg>(&p, format!("All in: {fps_w} · {} · {nexus} from Nexus Mods, {home} already on the home server", k::size_words(size as u64)), 11.0), k::fill(), crate::nav::click(t("Every file it changes ›", 11.0, p.accent), Some(Msg::SetFiles))]);
    }
    let set_card = k::card(&p, scrollable(sc).height(Length::Fill));
    let devname = dev.trim_start_matches("the ").to_string();
    let rec = a.devices.iter().find(|d| s(&d["name"]).eq_ignore_ascii_case(&devname)).cloned().unwrap_or(Value::Null);
    let m = if rec["measured"].is_object() { rec["measured"].clone() } else { Value::Null };
    let mut ally = Column::new().spacing(5.0).push(heading(&p, format!("On the {devname}"), k::mu1(&p, s(&m["settings"]), 11.0)));
    for pl in m["places"].as_array().cloned().unwrap_or_default() {
        let f = pl["fps"].as_f64().unwrap_or(0.0);
        let bar = stack![k::bar(&p, (f / 90.0) as f32, 8.0, Length::Fill), row![Space::new().width(Length::FillPortion(60)), container(Space::new()).width(Length::Fixed(2.0)).height(Length::Fixed(10.0)).style(ui::boxed(Color::WHITE, 0.0, None)), Space::new().width(Length::FillPortion(30))]];
        ally = ally.push(row![container(t(s(&pl["name"]), 12.0, p.text)).width(Length::Fixed(110.0)), bar, tb(format!("{f:.0} fps"), 12.0, p.text)].spacing(8.0).align_y(iced::Center));
    }
    if m["places"].as_array().map(|x| x.is_empty()).unwrap_or(true) {
        ally = ally.push(k::mu(&p, format!("Not measured on the {devname} yet: Measure it first asks it to log fps (MangoHud) for 60 seconds the next time it plays, and the numbers come back here."), 11.0));
    } else {
        let first = m["places"][0].clone();
        ally = ally.push(k::mu(&p, format!("white line: 60 fps · now, without the set: {} in {} · measured {} (MangoHud)", first["fps"], s(&first["name"]), hearth_ui::time::when(m["at"].as_i64().unwrap_or(0))), 11.0));
    }
    if let Some(mem) = rec["memory"].as_object() {
        ally = ally.push(kvl(&p, format!("Memory (of {} shared)", k::size_words(mem.get("total").and_then(|x| x.as_u64()).unwrap_or(0))), format!("{} · {}", k::size_words(mem.get("used").and_then(|x| x.as_u64()).unwrap_or(0)), if mem.get("used").and_then(|x| x.as_u64()).unwrap_or(0) * 10 < mem.get("total").and_then(|x| x.as_u64()).unwrap_or(1) * 9 { "fine" } else { "tight" }), p.muted));
    }
    if let Some(free) = rec["free"].as_u64() {
        ally = ally.push(kvl(&p, format!("Space on the {devname}"), format!("{} free", k::size_words(free)), p.muted));
    }
    ally = ally.push(crate::nav::chip(&p, format!("Measure it on the {devname} first"), Ch::Plain, Sz::Md, Some(Msg::Measure)));
    let ally = k::card_fit(&p, ally);
    let pic = |f: &std::path::Path, fallback: &str| -> E<'static, Msg> {
        if f.is_file() {
            iced::widget::image(iced::widget::image::Handle::from_path(f)).width(Length::Fill).height(Length::Fixed(130.0)).content_fit(iced::ContentFit::Cover).into()
        } else {
            banner(fallback, 0.0, 130.0, 8.0)
        }
    };
    let pics = back::own_dir().join("pictures");
    let looks = k::card_fit(&p, column![heading(&p, "How it looks", k::mu1(&p, "from the mods' pages", 11.0)), row![stack![pic(&pics.join("now.jpg"), &a.game().map(|g| g.title.clone()).unwrap_or_default()), container(k::tag::<Msg>(&p, "Now", Tag::Dk)).padding(8.0)], stack![pic(&pics.join("set.jpg"), "valheim"), container(k::tag::<Msg>(&p, "With the set", Tag::Dk)).padding(8.0)]].spacing(8.0)].spacing(8.0));
    let profile = s(&set["profile"]);
    let go = k::card(
        &p,
        column![
            box_note(&p, "Where Hearth AI runs", "On the Nvidia PC (Colibri). From the Ally it asks the PC over Hearth Link; with the PC off, Describe it waits.", p.muted),
            box_note(&p, "Nothing installed until you say.", format!("It goes into a new profile{}. A snapshot comes first.", if profile.is_empty() { String::new() } else { format!(", \"{profile}\"") }), k::GREEN),
            k::fill(),
            crate::nav::chip(&p, format!("Install the {count} mods"), Ch::Acc, Sz::Lg, (count > 0).then_some(Msg::InstallSet)),
            row![crate::nav::chip(&p, "Change something", Ch::Plain, Sz::Lg, Some(Msg::Suggest("Change something: ".into()))), crate::nav::chip(&p, "Save for later", Ch::Plain, Sz::Lg, Some(Msg::SaveLater))].spacing(8.0)
        ]
        .spacing(10.0),
    );
    let items: Vec<(&'static str, E<'_, Msg>)> = vec![("say", say), ("set", set_card), ("ally", ally), ("looks", looks), ("go", go)];
    hearth_ui::arrange::parts(
        &a.describe,
        &p,
        "describe",
        items,
        |ps| container(row![container(ps.take("say")).width(Length::FillPortion(4)), container(ps.take("set")).width(Length::FillPortion(5)), column![ps.take("ally"), ps.take("looks"), container(ps.take("go")).height(Length::Fill)].spacing(12.0).width(Length::FillPortion(4))].spacing(14.0)).padding(k::pad(14.0, 16.0, 8.0, 16.0)).into(),
        Msg::Describe,
    )
}

/// "3.8 GB", "420 MB" in bytes.
fn size_of(w: &str) -> f64 {
    let w = w.trim().replace(',', ".");
    let n: f64 = w.split_whitespace().next().and_then(|x| x.parse().ok()).unwrap_or(0.0);
    match w.split_whitespace().nth(1).unwrap_or("").to_uppercase().as_str() {
        "TB" => n * 1_099_511_627_776.0,
        "GB" => n * 1_073_741_824.0,
        "MB" => n * 1_048_576.0,
        "KB" => n * 1024.0,
        _ => 0.0,
    }
}

/// Install the set: a snapshot, a new profile from this one, then each mod found on Nexus Mods queued (nothing
/// before this press).
pub fn install_set(a: &mut App) -> Task<Msg> {
    let profile = { let x = s(&a.talk["set"]["profile"]); if x.is_empty() { "Described".to_string() } else { x } };
    if !a.snapshot("before Describe it's set went in") {
        return Task::none();
    }
    let from = a.profile();
    let names: Vec<String> = a.talk["set"]["groups"].as_array().cloned().unwrap_or_default().iter().flat_map(|g| g["mods"].as_array().cloned().unwrap_or_default()).map(|m| s(&m["name"])).collect();
    a.find_q = names.first().cloned().unwrap_or_default();
    a.said = format!("A new profile \"{profile}\" is made from {from}; Find mods looks up each of the {} mods to download.", names.len());
    let t1 = a_org(a, &["profile-create", &profile, "--from", &from]);
    Task::batch([t1, Task::done(Msg::Go(Page::Find)), Task::done(Msg::FindGo)])
}

fn a_org(a: &App, args: &[&str]) -> Task<Msg> {
    let Some(id) = a.inst_id() else { return Task::none() };
    let mut v = vec![id];
    v.extend(args.iter().map(|x| x.to_string()));
    Task::perform(back::organizer(v), Msg::Said)
}

// ================================================================== board 8: Every game

fn every_page(a: &App) -> E<'_, Msg> {
    let p = a.p;
    let hidden: Vec<String> = a.settings["hidden"].as_array().cloned().unwrap_or_default().iter().map(s).collect();
    let games: Vec<&back::Game> = a.games.iter().filter(|g| !hidden.contains(&g.key)).collect();
    let modded: Vec<&&back::Game> = games.iter().filter(|g| g.mods > 0 || g.inst.is_some() || g.beacon).collect();
    let total: usize = modded.iter().map(|g| g.mods).sum();
    let insts = a.instances["instances"].as_array().map(|x| x.len()).unwrap_or(0);
    let head = crate::look::top(&p, "Every game, one place", format!("{} games · {} mods · {insts} organizer instances · each game modded the way its players do it", modded.len(), commas(total as u64)), vec![crate::nav::chip(&p, "Check every game", Ch::Plain, Sz::Lg, Some(Msg::CheckAll)), crate::nav::chip(&p, "+ Add a game", Ch::Acc, Sz::Lg, Some(Msg::Go(Page::Organizer)))]);
    // Hearth Mods' library: the games as wide art cards in groups
    let shelf_mod: Vec<&back::Game> = games.iter().copied().filter(|g| (g.mods > 0 || g.inst.is_some()) && !g.beacon).collect();
    let shelf_ready: Vec<&back::Game> = games.iter().copied().filter(|g| g.mods == 0 && g.inst.is_none() && !g.beacon).collect();
    let shelf_beacon: Vec<&back::Game> = games.iter().copied().filter(|g| g.beacon).collect();
    let mut shelves = Column::new().spacing(18.0);
    for (title, list) in [("Modded", shelf_mod), ("Ready for mods", shelf_ready), ("In Beacon", shelf_beacon)] {
        if !list.is_empty() {
            shelves = shelves.push(crate::look::shelf(a, title, list));
        }
    }
    let ups = a.updates["updates"].as_array().cloned().unwrap_or_default();
    let mut grid = Column::new().spacing(12.0);
    for chunk in modded.chunks(4).take(3) {
        let mut r = Row::new().spacing(12.0);
        for g in chunk {
            let u = ups.iter().filter(|x| s(&x["game"]) == g.title).count();
            let (state, kind) = if u > 0 { ("Updates", Tag::Bl) } else if g.dot == 1 { ("Needs a look", Tag::Warn) } else { ("Healthy", Tag::Ok) };
            let health = if u > 0 { (k::BLUE, format!("{u} updates")) } else if g.dot == 1 { (k::YELLOW, "needs a look".to_string()) } else { (k::GREEN, "healthy".to_string()) };
            let top = stack![banner(&g.title, 0.0, 100.0, 10.0), container(column![k::tag::<Msg>(&p, state, kind), k::fill(), tb(ui::fit(&g.title, 26), 16.0, Color::WHITE)]).padding(12.0).height(Length::Fixed(100.0))];
            let mut devs = Row::new().spacing(4.0).push(k::tag::<Msg>(&p, crate::sync::kind(), Tag::Dk));
            for d in crate::sync::with_game(&a.devices, &g.title).into_iter().take(3) {
                devs = devs.push(k::tag::<Msg>(&p, crate::sync::tag_of(d), Tag::Dk));
            }
            let card = column![
                top,
                container(column![row![tb(format!("{} mods", g.mods), 16.0, p.text), k::fill(), devs].align_y(iced::Center), row![k::dot(health.0, 7.0), t(health.1, 11.0, p.muted)].spacing(6.0).align_y(iced::Center), fw_line(a, g), row![crate::nav::chip(&p, "▶ Play modded", Ch::Acc, Sz::Md, Some(Msg::PickGame(g.key.clone()))), crate::nav::chip(&p, "Mods", Ch::Plain, Sz::Md, Some(Msg::PickGame(g.key.clone())))].spacing(6.0)].spacing(5.0)).padding(12.0)
            ];
            let on = g.key == a.pick;
            r = r.push(container(card).width(Length::FillPortion(1)).style(hearth_oss_kit_a::glass_box(&p, p.text, p.panel, p.r(12.0), Some((if on { p.accent } else { p.line }, if on { 2.0 } else { 1.0 })))));
        }
        for _ in chunk.len()..4 {
            r = r.push(Space::new().width(Length::FillPortion(1)));
        }
        grid = grid.push(r);
    }
    if modded.is_empty() {
        grid = grid.push(k::mu(&p, if a.loading { "Looking for your games…" } else { "No modded games yet. Found by themselves (below) lists the moddable games on this PC." }, 13.0));
    }
    let mut found = Column::new().spacing(6.0).push(heading(&p, "Found by themselves", k::mu1(&p, "moddable games on your devices", 11.0)));
    for g in games.iter().filter(|g| g.mods == 0 && g.inst.is_none() && !g.beacon).take(4) {
        let lib = &g.lib;
        let kind = hearth_gaming::organizer::kinds::KINDS.iter().find(|k2| Some(k2.steam) == lib["steamApp"].as_u64()).map(|k2| format!("works like {}'s", k2.names[0])).unwrap_or_else(|| "mods into its folder".into());
        found = found.push(row![thumb(&g.title, 30.0), column![tb(g.title.clone(), 12.0, p.text), k::mu(&p, format!("{} · {kind}", s(&lib["source"])), 10.0)].width(Length::Fill), crate::nav::chip(&p, "Set up mods", Ch::Plain, Sz::Sm, Some(Msg::SetUp(g.key.clone())))].spacing(8.0).align_y(iced::Center));
    }
    found = found.push(row![k::mu1::<Msg>(&p, "Scans Steam, Heroic, Lutris, Hearth's library and Beacon each start ·", 11.0), crate::nav::click(t(" Not a game? Hide it", 11.0, p.accent), games.iter().find(|g| g.mods == 0).map(|g| Msg::HideGame(g.key.clone())))]);
    found = found.push(container(row![hearth_oss_kit_a::mark::<Msg>("MM", k::rgb("#ffb36b"), k::rgb("#ff7a2e"), 18.0), tb("Updates in the Hearth Store", 12.0, p.text), k::mu1::<Msg>(&p, "· Mod Manager is its own Store app · up to date", 11.0)].spacing(8.0).align_y(iced::Center)).padding(10.0).width(Length::Fill).style(hearth_oss_kit_a::glass_box(&p, p.text, p.panel2, p.r(8.0), Some((p.line, 1.0)))));
    let found = k::card(&p, found);
    let mut dev = Column::new().spacing(4.0).push(heading(&p, "On your other devices", k::mu1(&p, "same mods, each download once", 11.0)));
    dev = dev.push(row![container(k::cap::<Msg>(&p, "Device")).width(Length::FillPortion(2)), container(k::cap::<Msg>(&p, "Games modded")).width(Length::FillPortion(3)), container(k::cap::<Msg>(&p, "Profile")).width(Length::FillPortion(2)), container(k::cap::<Msg>(&p, "State")).width(Length::FillPortion(1))].spacing(6.0));
    let here = crate::sync::here();
    dev = dev.push(row![container(tb(format!("{here} · here"), 12.0, p.text)).width(Length::FillPortion(2)), container(t(format!("all {}", modded.len()), 12.0, p.text)).width(Length::FillPortion(3)), container(t(a.profile(), 12.0, p.muted)).width(Length::FillPortion(2)), container(k::dot(k::GREEN, 7.0)).width(Length::FillPortion(1))].spacing(6.0));
    for x in a.devices.iter() {
        let st = s(&x["state"]);
        let prof = x["games"].as_array().and_then(|g| g.first()).map(|g| s(&g["profile"])).unwrap_or_default();
        dev = dev.push(row![container(tb(s(&x["name"]), 12.0, p.text)).width(Length::FillPortion(2)), container(t(ui::fit(&s(&x["gamesWords"]), 30), 12.0, p.text)).width(Length::FillPortion(3)), container(t(prof, 12.0, p.muted)).width(Length::FillPortion(2)), container(row![k::dot(if st == "away" { p.muted } else if st.is_empty() { k::GREEN } else { k::YELLOW }, 7.0), t(st, 11.0, p.muted)].spacing(4.0)).width(Length::FillPortion(1))].spacing(6.0));
    }
    if a.devices.is_empty() {
        dev = dev.push(k::mu(&p, if crate::sync::root().is_some() { "None of your other devices has opened the Mod Manager yet: they show here once they have." } else { "Your devices meet in your home server's Mods folder: set up Hearth's home server (Settings › Home server)." }, 11.0));
    }
    dev = dev.push(gap(6.0)).push(row![t("Send a game's mods to a device", 12.0, p.text), k::fill(), crate::nav::chip(&p, "Choose…", Ch::Plain, Sz::Sm, (!a.devices.is_empty()).then_some(Msg::FindPop("send")))].align_y(iced::Center)).push(k::mu(&p, "Saves made with mods go along with the profile · settings stay each device's own", 11.0));
    let dev = k::card_fit(&p, dev);
    let srv = sources::home_server();
    let kept = a.server.0;
    let tile = |l: &str, v: String, sub: &str, c: Color| -> E<'static, Msg> { container(column![k::cap::<Msg>(&p, l.to_string()), tb(v, 22.0, c), k::mu(&p, sub.to_string(), 11.0)].spacing(2.0)).padding(10.0).width(Length::Fill).style(hearth_oss_kit_a::glass_box(&p, p.text, p.panel2, p.r(8.0), Some((p.line, 1.0)))).into() };
    let saved = back::read_own("server.json")["savedThisMonth"].as_u64().unwrap_or(0);
    let server = k::card_fit(&p, column![k::h2::<Msg>(&p, "Kept on your home server"), row![tile("Mod files", if srv.is_some() { k::size_words(kept) } else { "—".into() }, "every version kept", p.text), tile("Saved this month", k::size_words(saved), "not downloaded twice", k::GREEN)].spacing(8.0), k::mu(&p, if srv.is_some() { "Taken-down mods stay here · in Backups each night" } else { "Set up Hearth's home server and each mod file is downloaded once for every device." }, 11.0)].spacing(8.0));
    let has = |id: &str| a.keys.iter().find(|x| x.0 == id).map(|x| x.1).unwrap_or(false);
    let acct = |src: &str, words: String, ok: bool| -> E<'static, Msg> { row![src_tag(&p, src), t(words, 12.0, p.text), k::fill(), k::dot(if ok { k::GREEN } else { k::YELLOW }, 8.0)].spacing(8.0).align_y(iced::Center).into() };
    let nexus_name = hearth_gaming::nexus::account().map(|x| format!("{} · {}", x.name, if x.premium { "premium" } else { "free" })).unwrap_or_else(|| "not signed in".into());
    let accounts = k::card_fit(
        &p,
        column![
            heading(&p, "Accounts", crate::nav::click(t("Manage", 11.0, p.accent), Some(Msg::Go(Page::Accounts)))),
            acct("nexus", nexus_name, has("nexus")),
            acct("modio", if has("modio") { "key kept in the keyring".into() } else { "no key yet".into() }, has("modio")),
            acct("curseforge", if has("curseforge") { "a key from the keyring".into() } else { "Hearth's own app key (applying)".into() }, has("curseforge")),
            acct("thunderstore", "no account needed".into(), true),
            k::mu(&p, "and LoversLab, MEGA, Google for modlists", 11.0)
        ]
        .spacing(8.0),
    );
    let _ = (grid, found);
    if games.is_empty() {
        shelves = shelves.push(k::mu(&p, if a.loading { "Looking for your games…" } else { "No moddable games yet: + Add a game." }, 13.0));
    }
    let tail = row![k::mu1::<Msg>(&p, "Scans Steam, Heroic, Lutris, Hearth's library and Beacon each start ·", 11.0), crate::nav::click(t(" Not a game? Hide it", 11.0, p.accent), games.iter().find(|g| g.mods == 0).map(|g| Msg::HideGame(g.key.clone())))];
    let items: Vec<(&'static str, E<'_, Msg>)> = vec![("head", head), ("cards", column![shelves, tail, row![container(dev).width(Length::FillPortion(5)), container(server).width(Length::FillPortion(3)), container(accounts).width(Length::FillPortion(3))].spacing(14.0)].spacing(14.0).into())];
    hearth_ui::arrange::parts(
        &a.describe,
        &p,
        "every",
        items,
        |ps| column![ps.take("head"), scrollable(container(ps.take("cards")).padding(k::pad(0.0, 24.0, 16.0, 24.0))).height(Length::Fill)].into(),
        Msg::Describe,
    )
}

// ================================================================== Hearth Mods' other pages

fn modlists_page(a: &App) -> E<'_, Msg> {
    let p = a.p;
    let mut c = Column::new().spacing(10.0).push(k::h1::<Msg>(&p, "Modlists & collections")).push(k::mu(&p, "Wabbajack lists through jackify-engine (GPL-3); each installs into a new instance. Nexus Collections and Thunderstore packs install the same way, into a new profile.", 12.0));
    let lists = a.modlists["gallery"]["lists"].as_array().or(a.modlists["gallery"].as_array()).cloned().unwrap_or_default();
    let by_id = |t: &str| lists.iter().find(|l| s(&l["title"]) == t).cloned().unwrap_or(Value::Null);
    for j in a.modlists["jobs"].as_array().cloned().unwrap_or_default() {
        let (done, all) = (j["step"][0].as_u64().or(j["count"][0].as_u64()).unwrap_or(0), j["step"][1].as_u64().or(j["count"][1].as_u64()).unwrap_or(0));
        let frac = if all > 0 { done as f32 / all as f32 } else { 0.0 };
        let words = match s(&j["state"]).as_str() {
            "manual" => format!("waiting for {} files you fetch by hand", j["manual"].as_array().map(|m| m.len()).unwrap_or(0)),
            "done" => "installed".into(),
            "failed" => format!("stopped: {}", s(&j["error"])),
            _ => format!("{} · {}", s(&j["phase"]), s(&j["status"])),
        };
        // the list's own picture beside its progress (the gallery's, when the job's list is in it)
        let pic_of = by_id(&s(&j["title"]));
        let pic = if pic_of.is_null() { thumb(&s(&j["game"]), 64.0) } else { modlist_pic(&pic_of, 112.0, 64.0, 8.0) };
        c = c.push(k::card_fit(&p, row![pic, column![row![tb(s(&j["title"]), 13.0, p.text), k::fill(), k::mu1::<Msg>(&p, if all > 0 { format!("{}%", (frac * 100.0) as u32) } else { String::new() }, 11.0)], k::bar(&p, frac, 6.0, Length::Fill), k::mu(&p, ui::fit(&words, 120), 11.0)].spacing(6.0).width(Length::Fill)].spacing(12.0).align_y(iced::Center)));
    }
    // the gallery as cards with each list's own picture, three to a row
    let mut grid = Column::new().spacing(12.0);
    let mut line = Row::new().spacing(12.0);
    let mut in_line = 0;
    for (i, l) in lists.iter().enumerate().take(60) {
        let size = l["download"].as_f64().map(|b| format!("{} to download", ui::bytes(b))).unwrap_or_default();
        let mut tags = Row::new().spacing(6.0);
        if l["official"] == true { tags = tags.push(k::tag::<Msg>(&p, "Official", Tag::Ok)); }
        if l["nsfw"] == true { tags = tags.push(k::tag::<Msg>(&p, "NSFW", Tag::Warn)); }
        if l["down"] == true { tags = tags.push(k::tag::<Msg>(&p, "Down for now", Tag::Warn)); }
        let game = if s(&l["gameName"]).is_empty() { s(&l["game"]) } else { s(&l["gameName"]) };
        let card = column![
            stack![modlist_pic(l, 0.0, 0.0, 8.0), container(tags).padding(8.0)],
            tb(ui::fit(&s(&l["title"]), 34), 15.0, p.text),
            k::mu(&p, [game, s(&l["author"]), s(&l["version"])].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · "), 11.0),
            k::mu(&p, ui::fit(&s(&l["description"]), 110), 11.0),
            row![k::mu1::<Msg>(&p, size, 11.0), k::fill(), crate::nav::chip(&p, "Install the list", Ch::Acc, Sz::Sm, Some(Msg::SetInstall(i)))].align_y(iced::Center)
        ]
        .spacing(6.0);
        line = line.push(container(card).padding(8.0).width(Length::FillPortion(1)).style(hearth_oss_kit_a::glass_box(&p, p.text, p.panel2, p.r(10.0), Some((p.line, 1.0)))));
        in_line += 1;
        if in_line == 3 {
            grid = grid.push(std::mem::replace(&mut line, Row::new().spacing(12.0)));
            in_line = 0;
        }
    }
    if in_line > 0 {
        for _ in in_line..3 { line = line.push(Space::new().width(Length::FillPortion(1))); }
        grid = grid.push(line);
    }
    c = c.push(grid);
    if lists.is_empty() {
        c = c.push(k::mu(&p, "The gallery comes from the Wabbajack engine (Settings › Get the Wabbajack engine).", 12.0));
    }
    container(scrollable(c)).padding(20.0).into()
}

fn organizer_page(a: &App) -> E<'_, Msg> {
    let p = a.p;
    let mut c = Column::new().spacing(8.0).push(k::h1::<Msg>(&p, "Organizer instances")).push(k::mu(&p, "Hearth Mod Organizer: works like Mod Organizer 2 and reads and writes its files, so an instance opens in both.", 12.0));
    for i in a.instances["instances"].as_array().cloned().unwrap_or_default() {
        let key = if s(&i["libraryId"]).is_empty() { format!("instance:{}", s(&i["id"])) } else { s(&i["libraryId"]) };
        c = c.push(row![thumb(&s(&i["title"]), 28.0), column![tb(s(&i["title"]), 13.0, p.text), k::mu(&p, format!("{} mods · {} on · {}", n(&i["mods"]), n(&i["modsOn"]), s(&i["dir"])), 11.0)].width(Length::Fill), crate::nav::chip(&p, "Open", Ch::Plain, Sz::Sm, Some(Msg::PickGame(key)))].spacing(10.0).align_y(iced::Center));
    }
    c = c.push(gap(10.0)).push(k::cap(&p, "Make one for a game"));
    for g in a.games.iter().filter(|g| g.inst.is_none() && !g.beacon).take(12) {
        c = c.push(row![t(g.title.clone(), 12.0, p.text), k::fill(), crate::nav::chip(&p, "Set up mods", Ch::Plain, Sz::Sm, Some(Msg::SetUp(g.key.clone())))].align_y(iced::Center));
    }
    container(scrollable(c)).padding(20.0).into()
}

fn accounts_page(a: &App) -> E<'_, Msg> {
    let p = a.p;
    let has = |id: &str| a.keys.iter().find(|x| x.0 == id).map(|x| x.1).unwrap_or(false);
    let mut c = Column::new().spacing(14.0);
    let mut first: Vec<E<'_, Msg>> = Vec::new();
    let rows: [(&'static str, &str, &str); 4] = [
        ("nexus", "Nexus Mods", "Your own personal API key (Nexus › Settings › API keys), kept readable by you only, as Hearth Mods always did."),
        ("modio", "mod.io", "mod.io's public API: your API key from mod.io › My account › API access, kept in the keyring."),
        ("curseforge", "CurseForge", "CurseForge's API needs a key Hearth applies for (console.curseforge.com). Until it comes, a key you type here is kept in the keyring and used."),
        ("thunderstore", "Thunderstore", "No account needed."),
    ];
    for (id, name, words) in rows {
        let mut r = Column::new().spacing(6.0).push(row![src_tag(&p, id), tb(name.to_string(), 14.0, p.text), k::fill(), k::tag::<Msg>(&p, if has(id) || id == "thunderstore" { "Ready" } else { "Not yet" }, if has(id) || id == "thunderstore" { Tag::Ok } else { Tag::Warn })].spacing(8.0).align_y(iced::Center)).push(k::para(p.muted, words.to_string(), 12.0));
        if id != "thunderstore" {
            if id == "nexus" {
                // Nexus Mods gives each person their key on its own page: Sign in with Nexus opens it in your browser
                r = r.push(row![crate::nav::chip(&p, "Paste the key", Ch::Acc, Sz::Md, Some(Msg::PasteKey(id))), crate::nav::chip(&p, if has(id) { "Change the key" } else { "Type the key" }, Ch::Plain, Sz::Md, Some(Msg::KeyFor(id))), crate::nav::chip(&p, "Sign in with Nexus", Ch::Plain, Sz::Md, Some(Msg::Open("https://next.nexusmods.com/settings/api-keys".into())))].spacing(8.0));
                if a.key_for == id {
                    r = r.push(row![container(crate::nav::field(hearth_oss::w::secret_input(&p, "Paste the key", &a.key_text, Msg::KeyText, Msg::SaveKey), "mods-key", "Paste the key")).width(Length::Fill), crate::nav::chip(&p, "Paste", Ch::Plain, Sz::Md, Some(Msg::PasteKey(id))), crate::nav::chip(&p, "Keep it", Ch::Acc, Sz::Md, Some(Msg::SaveKey))].spacing(8.0));
                }
            } else if a.key_for == id {
                r = r.push(row![container(crate::nav::field(hearth_oss::w::secret_input(&p, "Paste the key", &a.key_text, Msg::KeyText, Msg::SaveKey), "mods-key", "Paste the key")).width(Length::Fill), crate::nav::chip(&p, "Paste", Ch::Plain, Sz::Md, Some(Msg::PasteKey(id))), crate::nav::chip(&p, "Keep it", Ch::Acc, Sz::Md, Some(Msg::SaveKey))].spacing(8.0));
            } else {
                r = r.push(row![crate::nav::chip(&p, "Paste the key", Ch::Acc, Sz::Md, Some(Msg::PasteKey(id))), crate::nav::chip(&p, if has(id) { "Change the key" } else { "Type the key" }, Ch::Plain, Sz::Md, Some(Msg::KeyFor(id)))].spacing(8.0));
            }
        }
        first.push(crate::look::card(&p, r));
    }
    c = c.push(pairs(first));
    c = c.push(row![tb("For modlists (Wabbajack)", 15.0, p.text), t("3", 13.0, p.muted)].spacing(8.0));
    let mut second: Vec<E<'_, Msg>> = Vec::new();
    for (id, name, words) in [("loverslab", "LoversLab", ""), ("google", "Google", "Some modlists take files from Google Drive: sign in with Google in your browser; only its answer is kept."), ("mega", "MEGA", "Some modlists take files from MEGA: sign in with your MEGA email and password (used once; only MEGA's answer is kept), or use MEGA anonymously with no account.")] {
        let st = a.accounts.as_array().and_then(|l| l.iter().find(|x| x["id"] == id)).cloned().unwrap_or(Value::Null);
        if id == "loverslab" {
            second.push(crate::look::card(&p, loverslab_card(a, &st)));
            continue;
        }
        let signed = st["signedIn"] == true;
        // MEGA without an account: its engine gets MEGA's anonymous login (public links, MEGA's own daily limit)
        let anon = id == "mega" && !signed && a.setting("megaAnonymous", false);
        let (tag_t, tag_k) = if signed { ("Signed in", Tag::Ok) } else if anon { ("Anonymous", Tag::Ok) } else { ("Not yet", Tag::Warn) };
        let mut r = Column::new().spacing(6.0).push(row![tb(name.to_string(), 14.0, p.text), k::fill(), k::tag::<Msg>(&p, tag_t, tag_k)].spacing(8.0).align_y(iced::Center)).push(k::para(p.muted, words.to_string(), 12.0));
        if let Some(e) = st["error"].as_str().or(st["pending"].as_str()).filter(|e| !e.is_empty() && *e != "done") {
            r = r.push(k::mu(&p, e.to_string(), 11.0));
        }
        let pid: &'static str = match id { "loverslab" => "loverslab", "mega" => "mega", _ => "google" };
        if signed {
            r = r.push(crate::nav::chip(&p, "Sign out", Ch::Plain, Sz::Md, Some(Msg::SignOut(pid))));
        } else if id == "mega" {
            r = r.push(row![container(crate::nav::field(k::input(&p, "MEGA email", &a.mega.0, Msg::MegaEmail), "mods-mega-email", "MEGA email")).width(Length::Fill), container(crate::nav::field(hearth_oss::w::secret_input(&p, "MEGA password", &a.mega.1, Msg::MegaPass, Msg::MegaGo), "mods-mega-pass", "MEGA password")).width(Length::Fill), crate::nav::chip(&p, "Sign in", Ch::Acc, Sz::Md, Some(Msg::MegaGo))].spacing(8.0));
            r = r.push(row![
                k::mu(&p, if anon { "Using MEGA anonymously: no account, public links only, with MEGA's own daily download limit." } else { "Or use MEGA anonymously: no account needed (public links, MEGA's own daily limit)." }, 11.0),
                k::fill(),
                crate::nav::chip(&p, if anon { "Stop using it anonymously" } else { "Use MEGA anonymously" }, if anon { Ch::Plain } else { Ch::Acc }, Sz::Md, Some(Msg::Setting("megaAnonymous", !anon)))
            ].spacing(8.0).align_y(iced::Center));
        } else {
            r = r.push(crate::nav::chip(&p, format!("Sign in to {name}"), Ch::Plain, Sz::Md, Some(Msg::SignIn(pid))));
        }
        second.push(crate::look::card(&p, r));
    }
    // LoversLab and Google side by side, MEGA under them
    c = c.push(pairs(second));
    column![crate::look::top(&p, "Accounts", "Where your mods come from. Each sign-in is kept for you only (the system's password store); nothing is ever sent anywhere else.".into(), vec![]), scrollable(container(c).padding(k::pad(0.0, 24.0, 16.0, 24.0))).height(Length::Fill)].into()
}

/// LoversLab in Accounts: signed in (Hearth downloads its files by itself), or the two ways to sign in: here with your
/// name and password (sent to LoversLab once, never kept), or the sign-in Hearth Browser already has.
fn loverslab_card<'a>(a: &'a App, st: &Value) -> Column<'a, Msg> {
    let p = a.p;
    let site = &st["site"];
    let on = site["signedIn"] == true;
    let expired = site["expired"] == true;
    // signed in only through LoversLab's API for the Wabbajack engine (Hearth's own OAuth client)
    let engine = st["signedIn"] == true && !on;
    // red flag 18: "Signed in" only once LoversLab itself said so; until then "Checking", and "Can't check" says why
    let checked = s(&site["checked"]);
    let (tag_t, tag_k) = if on && checked == "ok" { ("Signed in", Tag::Ok) } else if on && checked == "unsure" { ("Can't check", Tag::Warn) } else if on { ("Checking…", Tag::Dk) } else if engine { ("Signed in", Tag::Ok) } else if expired { ("Sign in again", Tag::Warn) } else { ("Not yet", Tag::Warn) };
    let mut r = Column::new().spacing(6.0).push(row![src_tag(&p, "loverslab"), tb("LoversLab", 14.0, p.text), k::fill(), k::tag::<Msg>(&p, tag_t, tag_k)].spacing(8.0).align_y(iced::Center));
    if on {
        let who = s(&site["name"]);
        let how = if s(&site["how"]) == "browser" { "taken from Hearth Browser" } else { "signed in here" };
        r = r.push(k::para(p.muted, format!("Signed in{} ({how}). LoversLab files download by themselves: paste a file page's address in Add mods, and modlists fetch theirs. Only LoversLab's sign-in is kept, readable by you only.", if who.is_empty() { String::new() } else { format!(" as {who}") }), 12.0));
        let check = match checked.as_str() {
            "ok" => format!("LoversLab said this sign-in works ({}).", hearth_ui::time::when((n(&site["checkedAt"]) / 1000) as i64)),
            "unsure" => format!("Hearth couldn't check the sign-in with LoversLab just now: {}", s(&site["unsure"])),
            _ if a.ll_checking => "Checking the sign-in with LoversLab…".to_string(),
            _ => "The sign-in hasn't been checked with LoversLab yet.".to_string(),
        };
        let can_check = !a.ll_checking;
        return r.push(k::para(p.muted, check, 11.0)).push(row![
            crate::nav::chip(&p, "Sign out", Ch::Plain, Sz::Md, Some(Msg::SignOut("loverslab"))),
            crate::nav::chip(&p, if a.ll_checking { "Checking…" } else { "Check again" }, Ch::Plain, Sz::Md, can_check.then_some(Msg::LlCheck))
        ].spacing(8.0));
    }
    let words = if expired {
        "Your LoversLab sign-in ran out. Sign in again and its files download by themselves again."
    } else {
        "Sign in once and LoversLab files download by themselves, here and for modlists, like Nexus Premium. Your password goes to LoversLab once and is never kept; only LoversLab's sign-in is kept, readable by you only."
    };
    r = r.push(k::para(p.muted, words, 12.0));
    // One field a line and the two ways in on their own line, so nothing runs out of the card on a handheld's
    // narrow column (CI picture mods-07e-handheld-accounts). Sign in with a field empty says what's missing.
    r = r.push(container(crate::nav::field(k::input(&p, "LoversLab name or email", &a.ll_sign.0, Msg::LlName), "mods-ll-name", "LoversLab name or email")).width(Length::Fill));
    r = r.push(container(crate::nav::field(hearth_oss::w::secret_input(&p, "LoversLab password", &a.ll_sign.1, Msg::LlPass, Msg::LlGo), "mods-ll-pass", "LoversLab password")).width(Length::Fill));
    r = r.push(row![crate::nav::chip(&p, "Sign in", Ch::Acc, Sz::Md, Some(Msg::LlGo)), crate::nav::chip(&p, "Use Hearth Browser's sign-in", Ch::Plain, Sz::Md, Some(Msg::LlBrowser))].spacing(8.0).align_y(iced::Center));
    r = r.push(k::para(p.muted, "Use Hearth Browser's sign-in when you're signed in on loverslab.com there, or your account uses two-step sign-in.", 11.0));
    if site["waiting"] == true {
        r = r.push(k::mu(&p, "Waiting for you to sign in to LoversLab in Hearth Browser (keep \"Remember me\" ticked); it's taken by itself.", 11.0));
    }
    let problem = [s(&site["problem"]), a.ll_said.clone()].into_iter().find(|x| !x.is_empty()).unwrap_or_default();
    if !problem.is_empty() {
        r = r.push(k::said(&p, &problem));
    }
    if engine {
        r = r.push(k::mu(&p, "Signed in for the Wabbajack engine only: sign in here too and Hearth downloads LoversLab files itself.", 11.0));
    } else if st["registered"] == true {
        r = r.push(crate::nav::chip(&p, "Also sign in for the Wabbajack engine", Ch::Plain, Sz::Md, Some(Msg::SignIn("loverslab"))));
    }
    r
}

/// What a pasted LoversLab file page offers (Add mods): its files to download, the files kept elsewhere, or why not,
/// each with a button that does it.
fn loverslab_box<'a>(a: &'a App) -> E<'a, Msg> {
    let p = a.p;
    let ll = &a.ll;
    let page = s(&ll["page"]);
    let open_page = crate::nav::chip(&p, "Open the page", Ch::Plain, Sz::Sm, (!page.is_empty()).then(|| Msg::Open(page.clone())));
    let mut c = Column::new().spacing(6.0).push(row![src_tag(&p, "loverslab"), tb(if s(&ll["title"]).is_empty() { "LoversLab".to_string() } else { ui::fit(&s(&ll["title"]), 40) }, 13.0, p.text), k::fill(), crate::nav::chip(&p, "Close", Ch::Plain, Sz::Sm, Some(Msg::LlClear))].spacing(8.0).align_y(iced::Center));
    if ll["looking"] == true {
        c = c.push(k::mu(&p, "Reading the page with your LoversLab sign-in…", 11.0));
    } else if ll["signedOut"] == true || s(&ll["error"]) == hearth_gaming::loverslab::SIGN_IN {
        c = c.push(k::para(p.muted, "Sign in to LoversLab once (Accounts) and its files download here by themselves.", 11.0)).push(row![crate::nav::chip(&p, "Sign in to LoversLab", Ch::Acc, Sz::Sm, Some(Msg::Go(Page::Accounts))), open_page].spacing(6.0));
    } else if !s(&ll["error"]).is_empty() {
        c = c.push(k::said(&p, &s(&ll["error"]))).push(row![crate::nav::chip(&p, "Try again", Ch::Acc, Sz::Sm, Some(Msg::AddrGo)), open_page].spacing(6.0));
    } else {
        let files = ll["files"].as_array().cloned().unwrap_or_default();
        if files.len() > 1 {
            c = c.push(k::mu(&p, format!("{} files: choose the one you want.", files.len()), 11.0));
        }
        for f in files.iter().take(12) {
            let id = n(&f["id"]);
            let getting = ll["getting"].as_u64() == Some(id);
            c = c.push(row![column![t(ui::fit(&s(&f["name"]), 40), 12.0, p.text), k::mu(&p, s(&f["size"]), 10.0)].width(Length::Fill), crate::nav::chip(&p, if getting { "Starting…" } else { "Download" }, Ch::Acc, Sz::Sm, (!getting).then_some(Msg::LlGet(id)))].spacing(8.0).align_y(iced::Center));
        }
        for o in ll["offsite"].as_array().cloned().unwrap_or_default().iter().take(6) {
            let site = s(&o["site"]);
            c = c.push(row![k::mu(&p, format!("Kept on {site}, not on LoversLab: it opens in your browser."), 11.0), k::fill(), crate::nav::chip(&p, format!("Open on {site}"), Ch::Plain, Sz::Sm, Some(Msg::Open(s(&o["url"]))))].spacing(8.0).align_y(iced::Center));
        }
        if files.is_empty() && ll["offsite"].as_array().map(|x| x.is_empty()).unwrap_or(true) {
            c = c.push(k::mu(&p, "This page has no files to download.", 11.0)).push(open_page);
        }
    }
    container(c).padding(10.0).width(Length::Fill).style(hearth_oss_kit_a::glass_box(&p, p.text, p.panel2, p.r(8.0), Some((p.line, 1.0)))).into()
}

/// Cards two to a row (Accounts).
fn pairs(cards: Vec<E<'_, Msg>>) -> E<'_, Msg> {
    let mut c = Column::new().spacing(14.0);
    let mut it = cards.into_iter();
    while let Some(x) = it.next() {
        let y: E<'_, Msg> = it.next().unwrap_or_else(|| Space::new().width(Length::Fill).into());
        c = c.push(row![container(x).width(Length::FillPortion(1)), container(y).width(Length::FillPortion(1))].spacing(14.0));
    }
    c.into()
}

fn settings_page(a: &App) -> E<'_, Msg> {
    let p = a.p;
    let sw = |label: &str, key: &'static str, d: bool| -> E<'static, Msg> {
        let on = a.setting(key, d);
        crate::nav::click(row![t(label.to_string(), 13.0, p.text), k::fill(), k::switch(&p, on, Some(Msg::Setting(key, !on)))].align_y(iced::Center), Some(Msg::Setting(key, !on)))
    };
    let c = column![
        k::h1::<Msg>(&p, "Settings"),
        k::card_fit(&p, column![k::h2::<Msg>(&p, "Mods"), sw("Show adult mods in Find mods", "adult", false), sw("Tell me on the Ally and the TV", "tellDevices", true), sw("Old versions kept on the home server", "keepOld", true)].spacing(10.0)),
        k::card_fit(&p, column![k::h2::<Msg>(&p, "When a game crashes"), sw("Read the crash log and tell me", "readCrash", true), sw("Get Crash Logger for games that need it", "getCrashLogger", true), sw("Fix things by itself", "autoFix", false)].spacing(10.0)),
        k::card_fit(&p, column![k::h2::<Msg>(&p, "Wabbajack"), k::para(p.muted, "jackify-engine (GPL-3) installs Wabbajack lists. Hearth OS has it built in; otherwise Modlists & collections fetches it.", 12.0)].spacing(8.0)),
    ]
    .spacing(12.0);
    container(scrollable(c)).padding(20.0).max_width(900.0).into()
}

// ================================================================== board 7: the controller view (Game Mode, TV, Ally)

/// The controller view (board 7), sized for the screen it's on (the owner, Dec 1: the layout broke on the Legion Go S):
/// a TV or monitor gets board 7 as drawn, side column and all; a smaller screen drops the side column; a handheld
/// (under 1400 wide: a 1920x1080 handheld at Hearth's 150% is 1280x720) gets the board's own handheld picture: the list, then Play modded and Health in a narrow column,
/// with the conflict lens only while a mod is carried.
/// The controller view's pages in its tab bar's order (LB / RB go through them).
pub const TV_ORDER: &[Page] = &[Page::Game, Page::Find, Page::Updates, Page::Crashes, Page::Describe, Page::Downloads, Page::Modlists, Page::Conversions, Page::Organizer, Page::Accounts, Page::Settings, Page::Every];

pub fn tv(a: &App) -> iced::Element<'_, Msg> {
    iced::widget::responsive(move |sz| tv_at(a, sz.width, sz.height)).into()
}

fn tv_at(a: &App, w: f32, h: f32) -> iced::Element<'_, Msg> {
    let p = a.p;
    let wide = w >= 1700.0;
    let compact = w < 1400.0 || h < 800.0;
    let mid_w = if wide { 460.0 } else if compact { 300.0 } else { 400.0 };
    let g = a.game().cloned().unwrap_or_default();
    let tabs: Vec<(String, bool, Msg)> = vec![
        ("Mods".into(), a.page == Page::Game, Msg::Go(Page::Game)),
        ("Plugins".into(), a.tab == 1 && a.page == Page::Game, Msg::Tab(1)),
        ("Find".into(), a.page == Page::Find, Msg::Go(Page::Find)),
        (format!("Updates {}", a.updates["updates"].as_array().map(|u| u.len()).unwrap_or(0)), a.page == Page::Updates, Msg::Go(Page::Updates)),
        (format!("Crashes {}", a.detail.crashes.len()), a.page == Page::Crashes, Msg::Go(Page::Crashes)),
        ("Describe it".into(), a.page == Page::Describe, Msg::Go(Page::Describe)),
        // everything the desktop's sidebar has (the owner, Dec 1: the controller view does all the mouse one does)
        ("Downloads".into(), a.page == Page::Downloads, Msg::Go(Page::Downloads)),
        ("Modlists".into(), a.page == Page::Modlists, Msg::Go(Page::Modlists)),
        ("Conversions".into(), a.page == Page::Conversions, Msg::Go(Page::Conversions)),
        ("Organizer".into(), a.page == Page::Organizer, Msg::Go(Page::Organizer)),
        ("Accounts".into(), a.page == Page::Accounts, Msg::Go(Page::Accounts)),
        ("Settings".into(), a.page == Page::Settings, Msg::Go(Page::Settings)),
        ("Every game".into(), a.page == Page::Every, Msg::Go(Page::Every)),
    ];
    // as many tabs as fit, the page you're on among them (LB / RB go through every page)
    let show = if w >= 1700.0 { 9 } else if w >= 1400.0 { 7 } else { 5 };
    let cur = tabs.iter().position(|x| x.1).unwrap_or(0);
    let from = cur.saturating_sub(show / 2).min(tabs.len().saturating_sub(show));
    let tabs: Vec<(String, bool, Msg)> = tabs.into_iter().skip(from).take(show).collect();
    let pill = |s2: &str| -> E<'static, Msg> { container(tb(s2.to_string(), 12.0, p.bg)).padding(k::pad(4.0, 8.0, 4.0, 8.0)).style(ui::boxed(p.text, 6.0, None)).into() };
    let (tab_sz, tab_pad, tab_gap) = if compact { (15.0, 10.0, 6.0) } else if wide { (18.0, 16.0, 18.0) } else { (16.0, 12.0, 10.0) };
    let mut tabrow = Row::new().spacing(tab_gap).align_y(iced::Center).push(pill("LB"));
    for (l, on, m) in tabs {
        tabrow = tabrow.push(crate::nav::click(container(t(l, tab_sz, if on { p.ink } else { p.muted })).padding(k::pad(7.0, tab_pad, 7.0, tab_pad)).style(hearth_oss_kit_a::glass_box(&p, p.ink, if on { p.accent } else { Color::TRANSPARENT }, 10.0, None)), Some(m)));
    }
    tabrow = tabrow.push(pill("RB"));
    let where_ = if compact { format!("{} · {} mods", a.profile(), g.mods) } else { format!("Mods · {} · {} mods · on the TV", a.profile(), g.mods) };
    let head = row![hearth_oss_kit_a::mark::<Msg>("MM", k::rgb("#ffb36b"), k::rgb("#ff7a2e"), if compact { 28.0 } else { 34.0 }), column![tb(ui::fit(&g.title, if compact { 22 } else { 40 }), if compact { 22.0 } else { 30.0 }, p.text), t(where_, if compact { 12.0 } else { 14.0 }, p.muted)], k::fill(), tabrow].spacing(if compact { 10.0 } else { 14.0 }).align_y(iced::Center);
    let body: E<'_, Msg> = if a.page == Page::Game || a.page == Page::Every {
        ladder(a, !compact)
    } else {
        page(a)
    };
    let (_, fix, _) = health(a);
    let (hv, _, _) = health(a);
    let mut hc = Column::new().spacing(8.0).push(k::cap(&p, format!("Health · {fix} to fix")));
    for (c, title, _, _) in hv.iter().take(3) {
        hc = hc.push(row![k::dot(*c, 10.0), t(title.clone(), 16.0, p.text)].spacing(10.0).align_y(iced::Center));
    }
    hc = hc.push(row![pill("Y"), t("Fix both", 14.0, p.text)].spacing(8.0).align_y(iced::Center));
    let play = container(column![k::cap::<Msg>(&p, "Ready to play"), tb("Play modded", 26.0, p.text), k::para(p.muted, "Starts with the script extender · the mods are a layer over the game while it runs", 13.0), crate::nav::click(container(tb("▶  Play modded", 18.0, p.ink)).center_x(Length::Fill).center_y(Length::Fixed(52.0)).style(hearth_oss_kit_a::glass_box(&p, p.ink, p.accent, 12.0, None)), Some(Msg::Play))].spacing(8.0)).padding(18.0).style(hearth_oss_kit_a::glass_box(&p, p.text, Pal::mix(p.panel, p.accent, 0.08), 14.0, Some((p.accent, 1.5))));
    let picked = a.mods().iter().find(|m| m["id"].as_str() == Some(a.picked.as_str())).cloned().unwrap_or(Value::Null);
    let moving = container(column![
        k::cap::<Msg>(&p, format!("Moving {}", s(&picked["name"]))),
        t(format!("Now at {} · wins {} files · loses {}", n(&picked["priority"]), commas(n(&picked["conflicts"]["winning"])), commas(n(&picked["conflicts"]["losing"]))), 16.0, p.text),
        t(move_line(a, &picked), 14.0, p.muted),
        t(format!("beats {}", picked["conflicts"]["winsOver"].as_array().map(|x| x.iter().take(2).map(s).collect::<Vec<_>>().join(", ")).unwrap_or_default()), 14.0, k::GREEN),
        t(format!("loses to {}", picked["conflicts"]["losesTo"].as_array().map(|x| x.iter().take(2).map(s).collect::<Vec<_>>().join(", ")).unwrap_or_default()), 14.0, k::RED),
        k::fill(),
        k::mu(&p, "↑ ↓ to move · A to drop · B puts it back · the conflict lens follows as it moves", 12.0),
        row![k::mu1::<Msg>(&p, "Made of blocks · hold Y to", 12.0), crate::nav::click(t(" Edit layout", 12.0, p.accent), Some(Msg::Describe(hearth_ui::arrange::edit_layout())))]
    ]
    .spacing(8.0))
    .padding(18.0)
    .height(Length::Fill)
    .style(hearth_oss_kit_a::glass_box(&p, p.text, p.panel, 14.0, Some((p.line, 1.0))));
    let health_box = container(hc).padding(18.0).width(Length::Fill).style(hearth_oss_kit_a::glass_box(&p, p.text, p.panel, 14.0, Some((p.line, 1.0))));
    // a handheld: the conflict lens only while a mod is carried (in Health's place), as the board's handheld picture
    let mid = if compact {
        if a.lifted.is_some() { column![play, moving] } else { column![play, health_box] }
    } else {
        column![play, health_box, moving]
    }
    .spacing(14.0)
    .width(Length::Fixed(mid_w));
    let hint = |b: &str, w: &str| -> E<'static, Msg> { row![container(tb(b.to_string(), 13.0, p.bg)).center_x(Length::Fixed(28.0)).center_y(Length::Fixed(28.0)).style(hearth_oss_kit_a::glass_box(&p, p.text, if b == "A" { p.accent } else { p.text }, 14.0, None)), t(w.to_string(), 15.0, p.text)].spacing(8.0).align_y(iced::Center).into() };
    let lifted = a.lifted.is_some();
    let hints = row![hint("A", if lifted { "Drop here" } else { "Pick up" }), hint("B", if lifted { "Put it back" } else { "Back" }), hint("X", "On / off"), hint("Y", "More"), hint("≡", "Play modded"), hint("⧉", "Profiles")].spacing(if compact { 14.0 } else { 26.0 });
    let qa = back::read_own("devices.json");
    let side = column![
        k::cap::<Msg>(&p, "The same on the ROG Ally"),
        tb("Same lists, sized for the screen", 20.0, p.text),
        k::para(p.muted, format!("Mods, plugins, Find, Updates and Crashes all work with the buttons. Its own profile ({}) and the same mod files from the home server.", qa["devices"][0]["profile"].as_str().unwrap_or("Vanilla+")), 13.0),
        gap(10.0),
        container(column![k::cap::<Msg>(&p, "Quick Access on the Ally · Mods"), downloads_mini(a)].spacing(8.0)).padding(16.0).width(Length::Fill).style(hearth_oss_kit_a::glass_box(&p, p.text, p.panel, 12.0, Some((p.line, 1.0)))),
        container(column![k::cap::<Msg>(&p, "Typing, when it's needed"), k::para(p.text, "Find mods and Describe it use Hearth's on-screen keyboard, or your voice. Nothing asks for a file path in Game Mode.", 13.0), kvl(&p, "Adult mods", if a.setting("adult", false) { "shown" } else { "hidden unless shown" }, p.muted), kvl(&p, "Desktop's Mods window", "⋯ › Open on the desktop", p.muted)].spacing(8.0)).padding(16.0).width(Length::Fill).style(hearth_oss_kit_a::glass_box(&p, p.muted, p.panel, 12.0, Some((p.line, 1.0)))),
        container(column![k::cap::<Msg>(&p, "In Steam's Game Mode too"), k::para(p.text, format!("\"{} (Modded)\" sits in the Steam library with its art (Add to Steam, through Hearth Sync). Play starts it with the mods.", g.title), 13.0)].spacing(8.0)).padding(16.0).width(Length::Fill).style(hearth_oss_kit_a::glass_box(&p, p.text, p.panel, 12.0, Some((p.line, 1.0)))),
    ]
    .spacing(14.0)
    .width(Length::Fixed(460.0));
    let edge = if compact { 18.0 } else { 40.0 };
    let main = column![head, gap(if compact { 10.0 } else { 16.0 }), row![container(body).width(Length::Fill).height(Length::Fill), mid].spacing(if compact { 14.0 } else { 24.0 }).height(Length::Fill), gap(10.0), hints].padding(k::pad(if compact { 16.0 } else { 30.0 }, edge, if compact { 12.0 } else { 20.0 }, edge));
    // the side column ("The same on the ROG Ally", Quick Access, typing, Steam's Game Mode) where there's room for it
    let all: E<'_, Msg> = if wide {
        row![container(main).width(Length::Fill), container(side).padding(30.0).height(Length::Fill).style(hearth_oss_kit_a::glass_box(&p, p.text, Pal::mix(p.bg, Color::BLACK, 0.2), 0.0, None))].into()
    } else {
        container(main).width(Length::Fill).into()
    };
    container(all).width(Length::Fill).height(Length::Fill).style(ui::boxed(p.bg, 0.0, None)).into()
}

/// While a mod is carried: what one more step would do (the next mod it conflicts with, above or below).
fn move_line(a: &App, picked: &Value) -> String {
    let prio = picked["priority"].as_i64().unwrap_or(0);
    let files: Vec<Value> = a.lens["files"].as_array().cloned().unwrap_or_default();
    let mods = a.mods();
    let conflicting: Vec<&Value> = mods.iter().filter(|m| m["kind"] == "mod" && m["enabled"] == true && m["id"] != picked["id"]).collect();
    let near = |up: bool| -> Option<(String, usize)> {
        let mut c: Vec<&&Value> = conflicting.iter().filter(|m| if up { m["priority"].as_i64().unwrap_or(0) < prio } else { m["priority"].as_i64().unwrap_or(0) > prio }).collect();
        c.sort_by_key(|m| (m["priority"].as_i64().unwrap_or(0) - prio).abs());
        for m in c {
            let n2 = s(&m["name"]);
            let cnt = if up { files.iter().filter(|f| f["status"] == "wins" && f["over"].as_array().map(|o| o.iter().any(|x| s(x) == n2)).unwrap_or(false)).count() } else { files.iter().filter(|f| f["status"] == "loses" && s(&f["to"]) == n2).count() };
            if cnt > 0 {
                return Some((n2, cnt));
            }
        }
        None
    };
    let first = |n: &str| ui::fit(n, 26);
    let mut v = Vec::new();
    if let Some((m, c)) = near(false) {
        v.push(format!("Below {}: would win {} more files", first(&m), commas(c as u64)));
    }
    if let Some((m, c)) = near(true) {
        v.push(format!("Above {}: would lose {} more files", first(&m), commas(c as u64)));
    }
    v.join(" · ")
}

fn downloads_mini(a: &App) -> E<'static, Msg> {
    let p = a.p;
    let mut c = Column::new().spacing(6.0);
    let mut any = false;
    for j in a.modlists["jobs"].as_array().cloned().unwrap_or_default().iter().filter(|j| j["state"] == "manual").take(1) {
        any = true;
        let n2 = j["manual"].as_array().map(|m| m.len()).unwrap_or(0);
        c = c.push(row![t(format!("{} modlist", s(&j["title"])), 13.0, p.text), k::fill(), t(format!("{n2} file{} to fetch", if n2 == 1 { "" } else { "s" }), 13.0, k::YELLOW)]);
    }
    for i in a.downloads["items"].as_array().cloned().unwrap_or_default().into_iter().filter(|i| i["state"] != "done").take(3) {
        let frac = n(&i["done"]) as f32 / n(&i["size"]).max(1) as f32;
        any = true;
        c = c.push(kvl(&p, s(&i["name"]), format!("{}% · {}", (frac * 100.0) as u32, if sources::home_server().is_some() { "from the home server" } else { "downloading" }), p.muted)).push(k::bar(&p, frac, 5.0, Length::Fill));
    }
    for u in a.updates["updates"].as_array().cloned().unwrap_or_default().iter().take(1) {
        any = true;
        c = c.push(row![t(format!("{} {}", s(&u["mod"]), s(&u["to"])), 13.0, p.text), k::fill(), t("Update", 13.0, p.accent)]);
    }
    if !a.detail.crashes.is_empty() {
        any = true;
        c = c.push(kvl(&p, "Crash on the PC", "fix ready", p.muted));
    }
    if !any {
        c = c.push(k::mu(&p, "Nothing downloading.", 12.0));
    }
    c.into()
}

/// The controller (board 7): LB / RB pages, ↑↓ through the list, A picks a mod up and drops it, B puts it back,
/// X on/off, Y more, Menu Play modded, View profiles.
pub fn pad(a: &mut App, b: pad::Button) -> Task<Msg> {
    use pad::Button as B;
    const ORDER: &[Page] = &[Page::Game, Page::Find, Page::Updates, Page::Crashes, Page::Describe, Page::Every];
    let at = ORDER.iter().position(|x| *x == a.page).unwrap_or(0);
    let shown: Vec<Value> = shown_mods(a).into_iter().filter(|m| m["kind"] == "mod").collect();
    let i = shown.iter().position(|m| m["id"].as_str() == Some(a.picked.as_str())).unwrap_or(0);
    match b {
        B::Lb => Task::done(Msg::Go(ORDER[(at + ORDER.len() - 1) % ORDER.len()])),
        B::Rb => Task::done(Msg::Go(ORDER[(at + 1) % ORDER.len()])),
        B::Up | B::Down if a.page == Page::Game => {
            let d: i64 = if b == B::Up { -1 } else { 1 };
            if a.lifted.is_some() {
                return Task::done(Msg::MoveBy(d));
            }
            let j = (i as i64 + d).clamp(0, shown.len().saturating_sub(1) as i64) as usize;
            shown.get(j).map(|m| Task::done(Msg::Pick(s(&m["id"])))).unwrap_or(Task::none())
        }
        B::A if a.page == Page::Game => {
            if a.lifted.is_some() {
                a.lifted = None;
                a.said = "Dropped. A snapshot was made before it moved.".into();
                let _ = a.snapshot("before a mod moved (controller)");
                Task::done(Msg::Reload)
            } else {
                Task::done(Msg::Lift(a.picked.clone()))
            }
        }
        B::B => {
            if a.lifted.is_some() {
                Task::done(Msg::PutBack)
            } else {
                Task::done(Msg::Go(Page::Every))
            }
        }
        B::X if a.page == Page::Game => {
            let on = shown.get(i).map(|m| m["enabled"] == true).unwrap_or(false);
            Task::done(Msg::Toggle(a.picked.clone(), !on))
        }
        B::Y => Task::done(Msg::FixMasters),
        B::Menu => Task::done(Msg::Play),
        B::View => {
            let next = a.detail.s["profiles"].as_array().and_then(|x| x.iter().find(|p| p["active"] != true)).map(|p| s(&p["name"]));
            next.map(|n2| Task::done(Msg::Profile(n2))).unwrap_or(Task::none())
        }
        _ => Task::none(),
    }
}

/// One of Mod Manager's own panes (its blocks window).
pub fn studio_pane<'a>(a: &'a App, which: &str) -> E<'a, Msg> {
    match which {
        "ladder" => ladder(a, false),
        "health" => health_card(a),
        _ => updates_card(a),
    }
}

#[allow(dead_code)]
fn unused() -> i64 {
    now()
}

/// Describe it › Every file it changes: what the proposed set would do to what the game sees now.
pub fn set_files_view(a: &App) -> E<'_, Msg> {
    let p = a.p;
    let v = &a.set_files;
    let mut c = Column::new().spacing(6.0).push(k::h2::<Msg>(&p, "Every file it changes")).push(k::mu(&p, "From each mod's Nexus page, before anything is installed · lower in the list wins", 11.0));
    for m in v["mods"].as_array().cloned().unwrap_or_default() {
        let words = if m["found"] != true {
            "not found on Nexus Mods by that name".to_string()
        } else if m["noList"] == true {
            "its page doesn't list its files".to_string()
        } else {
            let over: Vec<String> = m["over"].as_object().map(|o| o.iter().map(|(k2, n)| format!("{k2} ({n})")).collect()).unwrap_or_default();
            format!("{} files · {} new · {} of the game's own replaced{}", m["files"].as_u64().unwrap_or(0), m["new"].as_u64().unwrap_or(0), m["game"].as_u64().unwrap_or(0), if over.is_empty() { String::new() } else { format!(" · wins over {}", over.join(", ")) })
        };
        c = c.push(row![container(tb(s(&m["name"]), 12.5, p.text)).width(Length::FillPortion(2)), container(k::mu1::<Msg>(&p, words, 11.5)).width(Length::FillPortion(5))].spacing(8.0));
    }
    let mut list = Column::new().spacing(2.0);
    for f in v["files"].as_array().cloned().unwrap_or_default().iter().take(600) {
        let ch = s(&f["change"]);
        let col = if ch == "new" { k::GREEN } else if ch.starts_with("replaces") { k::YELLOW } else { p.muted };
        list = list.push(row![container(t(s(&f["path"]), 11.0, p.text).wrapping(Wrapping::None)).width(Length::FillPortion(5)).clip(true), container(t(s(&f["mod"]), 11.0, p.muted).wrapping(Wrapping::None)).width(Length::FillPortion(2)).clip(true), container(t(ch, 11.0, col).wrapping(Wrapping::None)).width(Length::FillPortion(2)).clip(true)].spacing(8.0));
    }
    c = c.push(k::cap::<Msg>(&p, "Files")).push(scrollable(list).height(Length::Fixed(380.0)));
    container(c).padding(18.0).width(Length::Fixed(980.0)).style(hearth_oss_kit_a::glass_box(&p, p.text, p.panel, p.r(14.0), Some((p.line, 1.0)))).into()
}

/// How a game's mods go in, with its own loader's state (frameworks.rs) and Get … when it isn't in yet.
pub fn fw_line<'a>(a: &'a App, g: &back::Game) -> E<'a, Msg> {
    let p = a.p;
    let f = &a.fw[g.key.as_str()];
    if f.is_null() {
        return k::mu(&p, g.how(), 11.0);
    }
    let words = format!("{} · {}", g.how(), s(&f["words"]));
    if f["in"] == true {
        return row![k::dot(k::GREEN, 6.0), k::mu1::<Msg>(&p, words, 11.0)].spacing(6.0).align_y(iced::Center).into();
    }
    let label = match f["fw"].as_str().unwrap_or("") {
        "fabric" => "Set up Fabric".to_string(),
        "beacon" => "Get Edain".to_string(),
        _ => format!("Get {}", s(&f["name"])),
    };
    row![container(k::mu1::<Msg>(&p, words, 11.0)).width(Length::Fill), crate::nav::chip(&p, label, Ch::Plain, Sz::Sm, Some(Msg::GetFw(g.key.clone())))].spacing(6.0).align_y(iced::Center).into()
}

#[cfg(test)]
mod masters_tests {
    use super::missing_of;
    use serde_json::json;

    /// The owner's NEFARAM, Dec 11, 2026: ChanterelleENBPatch.esl (light) needs Deep Chanterelle.esp, which is on but
    /// loads after it. Health said "which is off" and Fix it did nothing: the masters are {"master", "why"} objects.
    #[test]
    fn masters_are_read_with_why() {
        let p = json!({"name": "ChanterelleENBPatch.esl", "missing": [{"master": "Deep Chanterelle.esp", "why": "loadsAfter"}]});
        assert_eq!(missing_of(&p), vec![("Deep Chanterelle.esp".to_string(), "loadsAfter".to_string())]);
        let off = json!({"missing": [{"master": "Off.esp", "why": "inactive"}, "Old.esm"]});
        assert_eq!(missing_of(&off), vec![("Off.esp".to_string(), "inactive".to_string()), ("Old.esm".to_string(), "missing".to_string())]);
        assert!(missing_of(&json!({})).is_empty());
    }
}
