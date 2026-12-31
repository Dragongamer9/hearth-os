//! The Store on Brackhorn Desktop, in the style of that desktop's own apps (the owner, Dec 30, 2026: "Let's make our store in the same style
//! as thier apps"; boards 49 to 56, approved the same evening). This file is what it knows and does; theirs_ui.rs draws it. The workings are
//! the ones the Store had: one.rs (Flatpak, AppImage), main.rs (our own apps, the system). On the desktop from before, the Store looks as it did.

use crate::one;
use crate::view::{self, Target};
use crate::{App, JobKind, Msg, Page, State};
use hearth_store::appimagehub::{self as hub, HubApp, Pick};
use hearth_store::catalog::{Entry, Here, Kind};
use hearth_store::flathub::{self as fh, FlatApp, Scope};
use hearth_store::lately::{self, Done};
use hearth_store::parts;
use hearth_ui::Pal;
use iced::{Color, Task};
use std::collections::{BTreeMap, BTreeSet};

/// This is Brackhorn Desktop (or a picture of it is asked for).
pub fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        std::env::var("HEARTH_STORE_LOOK").map(|v| v == "brackhorn").unwrap_or(false) || std::env::var("XDG_CURRENT_DESKTOP").map(|d| d.split(':').any(|x| x.eq_ignore_ascii_case("brackhorn"))).unwrap_or(false)
    })
}

/// The desktop's own colors (it writes them for its apps), else the ones on the boards.
pub fn pal(p: Pal) -> Pal {
    if !on() {
        return p;
    }
    let f = std::env::var_os("XDG_STATE_HOME").map(std::path::PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| hearth_ui::paths::home().join(".local/state")).join("brackhorn/colors.json");
    let v: serde_json::Value = std::fs::read(f).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    colors(p, &v)
}

fn colors(p: Pal, v: &serde_json::Value) -> Pal {
    let get = |k: &str, d: &str| v[k].as_str().and_then(hearth_ui::theme::hex).or_else(|| hearth_ui::theme::hex(d)).unwrap_or(Color::BLACK);
    let (back, text, soft) = (get("surface", "#1f1f21"), get("on_surface", "#ececee"), get("on_surface_variant", "#a3a3a8"));
    let (accent, ink) = (get("primary_container", "#f7630c"), get("on_primary_container", "#1b0b02"));
    let up = |k: f32| Pal::mix(back, text, k);
    Pal {
        bg: back, bg2: up(0.035), panel: up(0.065), panel2: up(0.10), panel3: up(0.16), line: up(0.09), text, muted: soft, accent, ink, flame: accent, room: Some(accent), corner: 12.0, window_corner: 12.0,
        dark: back.r + back.g + back.b < 1.5, ..p
    }
}

/// Where an app comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum From {
    Ours,
    Flat,
    Image,
    /// In our list, made by somebody else.
    Other,
}

/// An app, whichever of the places it's from.
#[derive(Clone, Copy)]
pub enum Of<'a> {
    Ours(&'a Entry),
    Flat(&'a FlatApp),
    Hub(&'a HubApp),
}

impl<'a> Of<'a> {
    pub fn key(self) -> String {
        match self {
            Of::Ours(e) => format!("h:{}", e.id),
            Of::Flat(x) => format!("f:{}", x.id),
            Of::Hub(x) => format!("i:{}", x.slug()),
        }
    }
    pub fn name(self) -> &'a str {
        match self {
            Of::Ours(e) => if e.short.is_empty() { &e.name } else { &e.short },
            Of::Flat(x) => &x.name,
            Of::Hub(x) => &x.name,
        }
    }
    pub fn line(self) -> &'a str {
        match self {
            Of::Ours(e) => if e.card.is_empty() { &e.tagline } else { &e.card },
            Of::Flat(x) => &x.summary,
            Of::Hub(x) => &x.summary,
        }
    }
    pub fn from(self) -> From {
        match self {
            Of::Ours(e) if ours(e) => From::Ours,
            Of::Ours(_) => From::Other,
            Of::Flat(_) => From::Flat,
            Of::Hub(_) => From::Image,
        }
    }
    /// The small word that says where it's from.
    pub fn tag(self) -> String {
        match self {
            Of::Ours(e) if ours(e) => "Made by us".into(),
            Of::Ours(e) if e.kind == Kind::Steam => "From Valve".into(),
            Of::Ours(e) => format!("By {}", e.author),
            Of::Flat(_) => "Flatpak".into(),
            Of::Hub(_) => "AppImage".into(),
        }
    }
    /// Its makers were checked by Flathub.
    pub fn checked(self) -> bool {
        matches!(self, Of::Flat(x) if x.verified)
    }
    pub fn page(self) -> Msg {
        match self {
            Of::Ours(e) => Msg::OpenApp(e.id.clone()),
            Of::Flat(x) => Msg::One(one::M::OpenFlat(x.id.clone())),
            Of::Hub(x) => Msg::One(one::M::OpenHub(x.slug())),
        }
    }
}

pub fn ours(e: &Entry) -> bool {
    e.kind != Kind::Steam && e.author == "Dragongamer9"
}

/// Ours that this desktop has its own of (os-bases/scratch/apps/their-apps.py), and parts of the desktop from before: they aren't offered here.
const THEIRS: &[&str] = &["files", "settings", "terminal", "text-editor", "photos", "player", "calculator", "recorder", "capture", "task-manager", "resmon", "mantel", "desktop-layouts", "looks", "sounds", "game-mode", "hearth-core", "recovery", "part-hearth-session",
    "part-hearth-boot-checks", "accessibility", "colour-filter", "file-chooser", "controller", "ai-engines", "home-server-helper", "storage-helper", "ai-share-helper", "steam-engine", "welcome", "part-hearth-store-app", "decky-hearth-sync", "decky-hearth-link", "decky-hearth-music", "test-mantel"];

/// It's shown in the lists: not one of those, and not something that can't be here.
pub fn shown(e: &Entry) -> bool {
    !e.test && !THEIRS.contains(&e.id.as_str()) && e.cant.is_empty() && !(e.kind == Kind::BuiltIn && e.here == Here::No)
}

/// A test version this desktop can use.
pub fn a_test(e: &Entry) -> bool {
    e.test && !THEIRS.contains(&e.id.as_str()) && e.decky.is_empty()
}

/// The categories on the left (Flathub's and AppImageHub's names for the same are in their own files).
pub fn category(e: &Entry) -> &'static str {
    let id = e.id.as_str();
    let has = |l: &[&str]| l.iter().any(|x| id.contains(x));
    if has(&["beacon", "remote-play", "capture-card", "saves", "mods", "gamestore", "controller-lab", "game-fixer", "proton", "retro", "overlay", "steam", "bottles"]) {
        "Games"
    } else if has(&["wordcraft", "deckcraft", "gridcraft", "pdfcraft", "notes", "write", "sheets", "slides", "calendar", "contacts", "documents", "ideas", "printers", "reader", "listen"]) {
        "Work"
    } else if has(&["craft", "imagine", "beat-maker", "forge", "part-hearth-3d", "cad", "paint", "camera", "voice"]) {
        "Make things"
    } else if has(&["browser", "connect", "nearby", "network-tools", "cloud", "hearth-link", "share-screen", "tailscale", "syncthing"]) {
        "Internet"
    } else if has(&["theater", "jellyfin"]) {
        "Watch and listen"
    } else if has(&["maps", "weather"]) {
        "Learn"
    } else if has(&["podman", "logs"]) {
        "For developers"
    } else {
        "Tools"
    }
}

/// A category's apps from every place, before any pill.
fn everything<'a>(a: &'a App, cat: &str) -> Vec<Of<'a>> {
    let all = cat.is_empty();
    let mine = a.cat.apps.iter().filter(|e| shown(e) && (all || category(e) == cat)).map(Of::Ours);
    let flats: Vec<&FlatApp> = if !a.one.prefs.flathub {
        Vec::new()
    } else if all {
        a.one.flat_pop.iter().collect()
    } else {
        a.one.flat_cats.get(cat).map(|v| v.iter().collect()).unwrap_or_default()
    };
    let hubs: Vec<&HubApp> = if !a.one.prefs.appimagehub { Vec::new() } else if all { a.one.hub.iter().collect() } else { hub::in_category(&a.one.hub, cat) };
    let checked = a.one.prefs.verified_only;
    mine.chain(flats.into_iter().filter(|x| !checked || x.verified).map(Of::Flat)).chain(hubs.into_iter().map(Of::Hub)).collect()
}

/// They take turns, so no place hides the others: two from Flathub, one of ours, one more from Flathub, one AppImage.
pub fn take_turns<T>(ours: Vec<T>, flats: Vec<T>, hubs: Vec<T>) -> Vec<T> {
    let mut out = Vec::with_capacity(ours.len() + flats.len() + hubs.len());
    let (mut o, mut f, mut h) = (ours.into_iter(), flats.into_iter(), hubs.into_iter());
    loop {
        let n = out.len();
        out.extend(f.by_ref().take(2));
        out.extend(o.next());
        out.extend(f.next());
        out.extend(h.next());
        if out.len() == n {
            return out;
        }
    }
}

/// The same app from both places is one app in the lists (its page has the other way to get it).
fn twin(a: &str, b: &str) -> bool {
    let n = |s: &str| s.to_lowercase().replace("games launcher", "").replace(' ', "");
    n(a) == n(b)
}

/// What a category's page lists now: its pill, its order.
pub fn listed<'a>(a: &'a App, cat: &str) -> Vec<Of<'a>> {
    let all = everything(a, cat);
    let pill = a.th.pill.as_str();
    let of = |f: From| all.iter().copied().filter(|x| x.from() == f || (f == From::Ours && x.from() == From::Other && pill != "ours")).collect::<Vec<_>>();
    let mut v = match pill {
        "ours" => of(From::Ours),
        "flat" => of(From::Flat),
        "image" => of(From::Image),
        "checked" => all.iter().copied().filter(|x| x.checked() || x.from() == From::Ours).collect(),
        _ => {
            let flats = of(From::Flat);
            let hubs = of(From::Image).into_iter().filter(|h| !flats.iter().any(|f| twin(f.name(), h.name()))).collect();
            take_turns(of(From::Ours), flats, hubs)
        }
    };
    if a.th.sort == BY_NAME {
        v.sort_by_key(|x| x.name().to_lowercase());
    }
    v
}

pub const BY_WANTED: &str = "Most installed";
pub const BY_NAME: &str = "By name";
pub const BIGGEST: &str = "Biggest first";
pub const LATEST: &str = "Used lately";

/// How many apps a category has: Flathub says how many it has in all, not only the ones fetched so far.
pub fn how_many(a: &App, cat: &str) -> u64 {
    let v = listed(a, cat);
    let here = v.iter().filter(|x| x.from() == From::Flat).count() as u64;
    let whole = matches!(a.th.pill.as_str(), "" | "flat") && !a.one.prefs.verified_only;
    v.len() as u64 - here + if whole { a.th.totals.get(cat).copied().unwrap_or(here).max(here) } else { here }
}

/// What's found for a word: the best one, and the others. The Flatpak is best when it comes both ways.
pub fn found<'a>(a: &'a App, word: &str) -> Vec<Of<'a>> {
    let w = word.trim().to_lowercase();
    let mine: Vec<Of> = a.cat.apps.iter().filter(|e| shown(e) && [&e.name, &e.card, &e.about].iter().any(|t| t.to_lowercase().contains(&w))).map(Of::Ours).collect();
    let flats: Vec<Of> = if a.one.prefs.flathub { a.one.flat_found.iter().filter(|x| !a.one.prefs.verified_only || x.verified).map(Of::Flat).collect() } else { Vec::new() };
    let hubs: Vec<Of> = if a.one.prefs.appimagehub { hub::search(&a.one.hub, word).into_iter().take(40).filter(|h| !flats.iter().any(|f| twin(f.name(), &h.name))).map(Of::Hub).collect() } else { Vec::new() };
    let mut v = take_turns(mine, flats, hubs);
    // the one called just that comes first, then one that begins with it
    v.sort_by_key(|x| {
        let n = x.name().to_lowercase();
        if n == w { 0 } else if n.starts_with(&w) { 1 } else { 2 }
    });
    v
}

/// The other way an app comes, if there is one.
pub fn other_way<'a>(a: &'a App, x: Of<'a>) -> Option<Of<'a>> {
    match x {
        Of::Flat(f) if a.one.prefs.appimagehub => a.one.hub.iter().find(|h| twin(&h.name, &f.name)).map(Of::Hub),
        Of::Hub(h) if a.one.prefs.flathub => one::all_flat(a).into_iter().find(|f| twin(&f.name, &h.name)).map(Of::Flat),
        _ => None,
    }
}

/// What an app's button is now. The page, the lists and a controller all ask this one.
#[derive(Debug, Clone)]
pub enum Act {
    /// A button: its word, whether it's the colored one, what it does (nothing: it can't now).
    Do(String, bool, Option<Msg>),
    /// Nothing to press: a word.
    Word(String),
    /// It's being done: how far (nothing: it can't say).
    Busy(Option<f32>),
}

pub fn act(a: &App, x: Of) -> Act {
    match x {
        Of::Ours(e) => {
            if let Some(r) = running_one(a, &x.key()) {
                return Act::Busy(r.far);
            }
            if e.test {
                let have = a.have_of(e).is_some();
                return Act::Do(if have { "Back to the usual".into() } else { "Try it".into() }, !have, if have { Some(Msg::PartRemove(e.id.clone())) } else { (!a.offline()).then(|| Msg::PartGet(e.id.clone())) });
            }
            if a.part_offer(e).is_some() {
                return Act::Do("Update".into(), true, (!a.offline()).then(|| Msg::PartUpdate(e.id.clone())));
            }
            let st = a.state(e);
            match &st {
                State::Coming => match view::coming_button(a, e) {
                    (w, Some(m)) => Act::Do(w.into(), false, Some(m)),
                    (w, None) => Act::Word(if w == "Coming" { "Not out yet".into() } else { w.into() }),
                },
                State::Get(_) => Act::Do(a.get_word(e, "Get").into(), true, if a.offline() { None } else { view::primary(e, &st) }),
                State::Ready(..) => Act::Do(view::open_label(e, &st).into(), true, if a.offline() && !e.self_updates { None } else { view::primary(e, &st) }),
                State::BuiltIn => match view::built_button(e) {
                    Some((w, m)) => Act::Do(w.into(), false, Some(m)),
                    None => Act::Word("In the system".into()),
                },
                State::UpToDate(_) => Act::Do(view::open_label(e, &st).into(), false, view::primary(e, &st)),
            }
        }
        Of::Flat(f) => {
            if let Some(r) = running_one(a, &x.key()) {
                Act::Busy(r.far)
            } else if a.one.flat_ups.iter().any(|u| u.id == f.id) {
                Act::Do("Update".into(), true, Some(Msg::One(one::M::FlatUpdate(Some(f.id.clone())))))
            } else if a.one.flat_have.iter().any(|h| h.id == f.id) {
                Act::Do("Open".into(), false, Some(Msg::One(one::M::FlatOpen(f.id.clone()))))
            } else if a.one.flat_unknown {
                Act::Do("Look again".into(), false, Some(Msg::One(one::M::CheckNow)))
            } else {
                Act::Do("Get".into(), true, Some(Msg::One(one::M::FlatGet(f.id.clone()))))
            }
        }
        Of::Hub(h) => {
            let s = h.slug();
            if let Some(r) = running_one(a, &x.key()) {
                Act::Busy(r.far)
            } else if a.th.want.contains(&s) {
                Act::Busy(None)
            } else if one::hub_updates(a).iter().any(|(u, _)| *u == s) {
                Act::Do("Update".into(), true, Some(Msg::One(one::M::HubGet(s))))
            } else if a.one.hub_have.iter().any(|(u, _)| *u == s) {
                Act::Do("Open".into(), false, Some(Msg::Th(M::HubOpen(s))))
            } else if h.github.is_empty() {
                Act::Do("Its website".into(), false, h.download.starts_with("https://").then(|| Msg::One(one::M::OpenUrl(h.download.clone()))))
            } else if matches!(a.one.hub_new.get(&s), Some(None)) {
                Act::Word("Not for this PC".into())
            } else {
                Act::Do("Get".into(), true, Some(Msg::Th(M::HubGet(s))))
            }
        }
    }
}

/// Something being put in, updated or taken off now.
#[derive(Debug, Clone)]
pub struct Running {
    pub key: String,
    pub name: String,
    pub what: String,
    pub far: Option<f32>,
    pub pause: Option<Msg>,
    pub stop: Option<Msg>,
}

/// An app's key ("f:ID") for a piece of one.rs's work ("flat:ID", "flat-up:ID:user", "hub:SLUG").
fn app_of(work: &str) -> String {
    let (kind, rest) = work.split_once(':').unwrap_or((work, ""));
    match kind {
        "flat" | "flat-rm" | "flat-back" | "flat-mend" => format!("f:{rest}"),
        "flat-up" => format!("f:{}", rest.rsplit_once(':').map(|(i, _)| i).unwrap_or(rest)),
        "hub" => format!("i:{rest}"),
        _ => work.to_string(),
    }
}

pub fn running(a: &App) -> Vec<Running> {
    let mut v = Vec::new();
    let amount = |got: u64, all: u64| if all > 0 { format!("{} of {}.", hearth_store::mb(got, false).trim_end_matches(" MB"), hearth_store::mb(all, false)) } else { "Downloading.".into() };
    if let Some(g) = a.sys_prog().filter(|g| g.end.is_none()) {
        v.push(Running { key: "system".into(), name: "The system".into(), what: amount(g.done, g.total), far: Some(if g.total > 0 { g.done as f32 / g.total as f32 } else { g.pct / 100.0 }), pause: (!g.paused).then_some(Msg::SysPause), stop: None });
    }
    if let Some(j) = a.job.as_ref().filter(|j| !j.done() && j.error.is_empty()) {
        let e = a.entry(&j.id);
        let (what, far) = match j.step {
            0 => (amount(j.got, j.total), (j.total > 0).then(|| j.got as f32 / j.total as f32)),
            1 => ("Checking the download.".into(), None),
            _ => ("Putting it in place.".into(), None),
        };
        v.push(Running { key: format!("h:{}", j.id), name: e.map(|e| Of::Ours(e).name().to_string()).unwrap_or_else(|| j.id.clone()), what, far, pause: None, stop: j.can_cancel().then_some(Msg::Cancel) });
    }
    for id in &a.part_busy {
        let Some(e) = a.entry(id) else { continue };
        let size = a.part_offer(e).or(e.part.clone()).map(|p| p.size).unwrap_or(0);
        let got = a.part_got.get(id).copied();
        let steam = a.steam_far.lock().map(|g| g.clone()).unwrap_or_default();
        let (what, far) = match parts::fraction(got, size) {
            _ if e.kind == Kind::Steam => (if steam.1.is_empty() { "Starting.".to_string() } else { format!("{}.", steam.1) }, Some(steam.0)),
            Some(f) if f < 0.999 => (amount(got.unwrap_or(0), size), Some(f)),
            Some(_) => ("Putting it in place.".into(), None),
            None => ("Starting.".into(), None),
        };
        v.push(Running { key: format!("h:{id}"), name: Of::Ours(e).name().to_string(), what, far, pause: None, stop: None });
    }
    for (k, w) in a.one.work.iter().filter(|(_, w)| !w.label.is_empty()) {
        let far = w.prog.lock().map(|g| *g).unwrap_or(-1.0);
        let flat = w.src == one::Src::Flat && !k.starts_with("flat-rm") && !k.starts_with("unused");
        v.push(Running {
            key: app_of(k), name: w.label.clone(), what: if far >= 0.0 { format!("{} %", (far * 100.0).round() as u32) } else { "Working on it.".into() }, far: (far >= 0.0).then_some(far),
            pause: flat.then(|| Msg::One(one::M::Pause(k.clone()))), stop: flat.then(|| Msg::Th(M::Stop(k.clone()))),
        });
    }
    v
}

fn running_one(a: &App, key: &str) -> Option<Running> {
    running(a).into_iter().find(|r| r.key == key)
}

/// An update that waits: one line on the Updates page.
#[derive(Debug, Clone)]
pub struct Waiting {
    pub key: String,
    pub name: String,
    pub sub: String,
    pub tag: String,
    /// It has words to show under "What's new".
    pub news: bool,
    pub word: &'static str,
    pub go: Option<Msg>,
    pub restart: bool,
}

/// Every update that's ready, the system's first. What's under way isn't here (it's above, with how far it is).
pub fn waiting(a: &App) -> Vec<Waiting> {
    let mut v = Vec::new();
    let on = !a.offline();
    let busy: BTreeSet<String> = running(a).into_iter().map(|r| r.key).collect();
    if let Some(s) = &a.sys {
        if s.staged.is_some() {
            v.push(Waiting { key: "system".into(), name: "The system".into(), sub: "Downloaded. It's used after your next restart; nothing restarts by itself.".into(), tag: "The system".into(), news: true, word: "Restart now", go: Some(Msg::SysRestart), restart: true });
        } else if let Some(n) = &s.available {
            let day = n.day();
            v.push(Waiting { key: "system".into(), name: "The system".into(), sub: if day.is_empty() { "A newer one is out. It needs a restart.".into() } else { format!("The one from {day}. It needs a restart.") }, tag: "The system".into(), news: true, word: "Update", go: on.then_some(Msg::SysGet), restart: true });
        }
    }
    let size = |n: u64| if n > 0 { format!(", {}", hearth_store::mb(n, false)) } else { String::new() };
    let first = |n: &[String], or: String| n.first().cloned().unwrap_or(or);
    for (e, p) in a.part_offers() {
        if THEIRS.contains(&e.id.as_str()) && !a.parts.contains_key(&e.id) {
            continue; // the desktop has its own of it, and nobody got ours
        }
        let x = Of::Ours(&e);
        v.push(Waiting { key: x.key(), name: x.name().into(), sub: first(&p.notes, format!("{} to {}{}", a.part_version(&e), p.version, size(p.size))), tag: x.tag(), news: !p.notes.is_empty(), word: "Update", go: on.then(|| Msg::PartUpdate(e.id.clone())), restart: false });
    }
    for e in a.cat.apps.iter().filter(|e| !e.decky.is_empty() && !THEIRS.contains(&e.id.as_str())) {
        if let Some(n) = a.decky_offer(e) {
            v.push(Waiting { key: format!("h:{}", e.id), name: e.short.clone(), sub: format!("{n}, used the next time Game Mode opens"), tag: Of::Ours(e).tag(), news: false, word: "Update", go: (on && !a.decky_busy).then_some(Msg::DeckyUpdate), restart: false });
        }
    }
    for (e, i, r) in a.ready() {
        let x = Of::Ours(&e);
        let st = State::Ready(i.clone(), r.clone());
        v.push(Waiting { key: x.key(), name: x.name().into(), sub: first(&r.notes, format!("{} to {}{}", hearth_store::short_version(&i.version), hearth_store::short_version(&r.version), size(r.size))), tag: x.tag(), news: !r.notes.is_empty(), word: view::open_label(&e, &st), go: view::primary(&e, &st).filter(|_| on || e.self_updates), restart: false });
    }
    for u in a.one.flat_ups.iter().filter(|u| !u.shared) {
        let old = a.one.flat_have.iter().find(|h| h.id == u.id).map(|h| h.version.clone()).unwrap_or_default();
        let vers = if old.is_empty() || old == u.version { u.version.clone() } else { format!("{old} to {}", u.version) };
        let sub: Vec<String> = [vers, u.size.clone()].into_iter().filter(|s| !s.is_empty()).collect();
        v.push(Waiting { key: format!("f:{}", u.id), name: one::flat_name(a, &u.id), sub: sub.join(", "), tag: "Flatpak".into(), news: true, word: "Update", go: Some(Msg::One(one::M::FlatUpdate(Some(u.id.clone())))), restart: false });
    }
    for (slug, new) in one::hub_updates(a) {
        let old = a.one.hub_have.iter().find(|(s, _)| *s == slug).map(|(_, v)| v.clone()).unwrap_or_default();
        let p = a.one.hub_new.get(&slug).and_then(|p| p.as_ref());
        v.push(Waiting { key: format!("i:{slug}"), name: hub_name(a, &slug), sub: format!("{old} to {new}{}", size(p.map(|p| p.size).unwrap_or(0))), tag: "AppImage".into(), news: p.is_some_and(|p| !p.notes.is_empty()), word: "Update", go: Some(Msg::One(one::M::HubGet(slug))), restart: false });
    }
    let shared: Vec<&fh::Update> = a.one.flat_ups.iter().filter(|u| u.shared).collect();
    if !shared.is_empty() {
        let total: f64 = shared.iter().map(|u| one::parse_size(&u.size)).sum();
        v.push(Waiting { key: "f:shared".into(), name: "Shared parts".into(), sub: format!("{} that your Flatpaks use{}", if shared.len() == 1 { "One".into() } else { shared.len().to_string() }, size(total as u64)), tag: "Flatpak".into(), news: false, word: "Update", go: Some(Msg::Th(M::Shared)), restart: false });
    }
    v.retain(|w| !busy.contains(&w.key) && !(busy.contains("f:all") && w.key.starts_with("f:")));
    v
}

pub fn hub_name(a: &App, slug: &str) -> String {
    a.one.hub.iter().find(|x| x.slug() == slug).map(|x| x.name.clone()).unwrap_or_else(|| slug.replace('-', " "))
}

/// What's new in it, when that's known.
pub fn news(a: &App, key: &str) -> Vec<String> {
    let lines = |t: &str| t.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_string).collect::<Vec<_>>();
    match key.split_once(':') {
        Some(("h", id)) => a.entry(id).map(|e| match a.part_offer(e).or(e.part.clone()) {
            Some(p) => p.notes,
            None => a.seen.rel_of(e).map(|r| r.notes).unwrap_or_default(),
        }).unwrap_or_default(),
        Some(("f", id)) => a.one.flat_details.get(id).map(|d| lines(&d.notes)).unwrap_or_default(),
        Some(("i", s)) => a.one.hub_new.get(s).and_then(|p| p.as_ref()).map(|p| lines(&p.notes)).unwrap_or_default(),
        _ => a.cat.system.as_ref().filter(|s| a.sys.as_ref().and_then(|x| x.available.as_ref().or(x.staged.as_ref())).is_some_and(|v| v.timestamp.starts_with(&s.date) && !s.date.is_empty())).map(|s| {
            let mut v: Vec<String> = if s.fixes.is_empty() { Vec::new() } else { vec![format!("{}.", s.fixes)] };
            v.extend(s.changes.iter().take(8).cloned());
            v
        }).unwrap_or_default(),
    }
}

/// An app on this PC.
#[derive(Debug, Clone)]
pub struct Mine {
    pub key: String,
    pub name: String,
    pub bytes: f64,
    pub from: From,
    pub tag: String,
    pub used: i64,
    /// What's wrong with it, if something is.
    pub wrong: &'static str,
    pub icon: String,
}

pub fn mine(a: &App) -> Vec<Mine> {
    let mut v: Vec<Mine> = Vec::new();
    for e in a.cat.apps.iter().filter(|e| !e.test && (a.got(e) || a.broken_copy(e)) && !(THEIRS.contains(&e.id.as_str()) && !a.got(e))) {
        let x = Of::Ours(e);
        let bytes = a.inst.get(&e.id).map(|i| i.size).or(e.part.as_ref().map(|p| p.size)).unwrap_or(0) as f64;
        v.push(Mine { key: x.key(), name: x.name().into(), bytes, from: x.from(), tag: x.tag(), used: a.th.used_of(&[&e.id, &e.program()]), wrong: if a.broken_copy(e) { "Its files are gone." } else { "" }, icon: String::new() });
    }
    let pics: BTreeMap<String, String> = one::all_flat(a).into_iter().map(|x| (x.id.clone(), x.icon.clone())).collect();
    for h in &a.one.flat_have {
        let name = if h.name.is_empty() { one::flat_name(a, &h.id) } else { h.name.clone() };
        v.push(Mine { key: format!("f:{}", h.id), name, bytes: one::parse_size(&h.size), from: From::Flat, tag: "Flatpak".into(), used: a.th.used_of(&[&h.id]), wrong: "", icon: pics.get(&h.id).cloned().unwrap_or_default() });
    }
    let hubs = a.one.hub_have.iter().map(|(s, _)| (s, "")).chain(a.th.look.lost.iter().map(|s| (s, "Its menu entry is gone.")));
    for (s, wrong) in hubs {
        let icon = a.one.hub.iter().find(|x| x.slug() == *s).map(|x| x.icon.clone()).unwrap_or_default();
        v.push(Mine { key: format!("i:{s}"), name: hub_name(a, s), bytes: a.th.look.sizes.get(s).copied().unwrap_or(0.0), from: From::Image, tag: "AppImage".into(), used: a.th.used_of(&[&format!("hearth-appimage-{s}")]), wrong, icon });
    }
    // what's wrong first: it's what somebody came for
    match a.th.mine_sort.as_str() {
        BY_NAME => v.sort_by_key(|m| (m.wrong.is_empty(), m.name.to_lowercase())),
        LATEST => v.sort_by_key(|m| (m.wrong.is_empty(), -m.used, m.name.to_lowercase())),
        _ => v.sort_by(|x, y| x.wrong.is_empty().cmp(&y.wrong.is_empty()).then(y.bytes.total_cmp(&x.bytes)).then(x.name.cmp(&y.name))),
    }
    v
}

pub fn mine_pill(m: &Mine, pill: &str) -> bool {
    match pill {
        "ours" => m.from == From::Ours,
        "flat" => m.from == From::Flat,
        "image" => m.from == From::Image,
        "others" => m.from == From::Other,
        _ => true,
    }
}

/// Which apps have a version before to go back to, and which it is.
pub fn can_go_back(a: &App) -> Vec<(String, String, String)> {
    mine(a).into_iter().filter_map(|m| a.th.look.before.get(&m.key).map(|v| (m.key, m.name, v.clone()))).collect()
}

/// What's looked at on this PC besides the lists (never a guess: it's looked at again after every change).
#[derive(Debug, Clone, Default)]
pub struct Look {
    pub lately: Vec<Done>,
    /// Shared parts and what they take, and the ones no app uses.
    pub shared: Vec<(String, String)>,
    pub unused: Vec<String>,
    pub lost: Vec<String>,
    pub sizes: BTreeMap<String, f64>,
    pub before: BTreeMap<String, String>,
    pub used: BTreeMap<String, i64>,
    pub done: bool,
}

#[derive(Debug, Default)]
pub struct Th {
    pub pill: String,
    pub sort: String,
    pub mine_sort: String,
    pub mine_pill: String,
    pub find_pill: String,
    /// How many of a category are drawn, and Flathub's own counts and pages.
    pub most: usize,
    pub totals: BTreeMap<String, u64>,
    pub pages: BTreeMap<String, u32>,
    pub getting: BTreeSet<String>,
    pub news: BTreeSet<String>,
    /// AppImages asked for before their newest version was looked up.
    pub want: BTreeSet<String>,
    /// Flatpaks' builds from before an update that's running.
    pub noted: BTreeMap<String, Done>,
    pub note_ready: bool,
    /// What a part of ours was on before the update that's running.
    pub from: BTreeMap<String, String>,
    pub look: Look,
    /// How many apps are side by side in the lists, as last drawn (up and down go by it).
    pub cols: std::cell::Cell<usize>,
}

impl Th {
    fn used_of(&self, ids: &[&str]) -> i64 {
        ids.iter().filter_map(|i| self.look.used.get(*i)).copied().max().unwrap_or(0)
    }
}

/// How many more apps "Show more" shows.
pub const STEP: usize = 45;

#[derive(Debug, Clone)]
pub enum M {
    /// A page from the left side: nothing to go back to.
    Side(Page),
    Cat(String, u32, Vec<FlatApp>, u64),
    More,
    Pill(String),
    MinePill(String),
    FindPill(String),
    Sort(String),
    MineSort(String),
    News(String),
    Newest(String, Option<fh::Details>),
    Noted(Option<String>, Vec<Done>),
    Shared,
    Stop(String),
    PutBack(String),
    PutBackDone(String, String, Result<String, String>),
    Mend(String),
    HubOpen(String),
    HubGet(String),
    HubNewest(String, Option<Pick>),
    Folder(String),
    PickFile,
    Picked(Option<std::path::PathBuf>),
    Looked(Look),
    /// "Update by themselves": our apps, Flatpaks and AppImages alike.
    ByThemselves(bool),
    Every(String),
    Scope(String),
    Report(String),
    /// An app's page, by its key.
    Open(String),
    /// Looked at again.
    Look,
}

fn look() -> Look {
    let slugs: Vec<String> = hub::installed().into_iter().map(|(s, _)| s).collect();
    let lost = hub::lost_entries();
    let lately = lately::list();
    let mut before = BTreeMap::new();
    for s in &slugs {
        if let Some(v) = hub::before(s) {
            before.insert(format!("i:{s}"), v);
        }
    }
    let flats = fh::installed();
    for d in lately.iter().filter(|d| d.key.starts_with("f:") && !d.commit.is_empty() && !d.from.is_empty()) {
        if flats.iter().any(|f| d.key[2..] == f.id && f.version != d.from) {
            before.insert(d.key.clone(), d.from.clone());
        }
    }
    for e in hearth_store::catalog::load().apps.iter().filter(|e| !e.test) {
        if let Some(v) = e.part.as_ref().filter(|p| !p.system).and_then(|p| parts::before(&p.id)) {
            before.insert(format!("h:{}", e.id), v);
        }
    }
    if let Some(f) = hearth_store::paths::fixture() {
        if let Some(m) = std::fs::read(f.join("before.json")).ok().and_then(|b| serde_json::from_slice::<BTreeMap<String, String>>(&b).ok()) {
            before.extend(m);
        }
    }
    let used = match hearth_store::paths::fixture() {
        Some(f) => f.join("opened.json"),
        None => std::env::var_os("XDG_STATE_HOME").map(std::path::PathBuf::from).unwrap_or_else(|| hearth_ui::paths::home().join(".local/state")).join("brackhorn/opened.json"),
    };
    let used = std::fs::read(used).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let sizes = slugs.iter().chain(&lost).map(|s| (s.clone(), std::fs::metadata(hub::installed_file(s)).map(|m| m.len() as f64).unwrap_or(0.0))).collect();
    Look { lately, shared: fh::shared_here(), unused: fh::unused(), lost, sizes, before, used, done: true }
}

pub fn look_again() -> Task<Msg> {
    if !on() {
        return Task::none();
    }
    Task::perform(hearth_store::net::off(look), |l| Msg::Th(M::Looked(l.unwrap_or_default())))
}

/// What a page needs from the internet, asked for when it opens.
fn fetch(a: &mut App, cat: &str, page: u32) -> Task<Msg> {
    let key = format!("{cat} {page}");
    if !a.one.prefs.flathub || a.th.pages.get(cat).copied().unwrap_or(0) >= page || !a.th.getting.insert(key) {
        return Task::none();
    }
    let c = cat.to_string();
    let c2 = c.clone();
    Task::perform(hearth_store::net::off(move || fh::category_page(&c2, page)), move |r| {
        let (l, n) = r.unwrap_or_default();
        Msg::Th(M::Cat(c.clone(), page, l, n))
    })
}

/// The pictures of what's listed now that aren't here yet.
fn pictures(a: &App) -> Task<Msg> {
    let v = match &a.page {
        Page::Cat(c) => listed(a, c),
        Page::Find(w) => found(a, w),
        _ => Vec::new(),
    };
    let urls = v.into_iter().take(a.th.most.max(STEP)).filter_map(|x| match x {
        Of::Flat(f) => Some(f.icon.clone()),
        Of::Hub(h) => Some(h.icon.clone()),
        Of::Ours(_) => None,
    }).filter(|u| !u.is_empty() && !a.pics.contains_key(u)).collect();
    one::icons(urls)
}

/// Something of ours was updated: it's one of "Done lately".
pub fn note(key: String, name: String, from: String, to: String) {
    if on() && from != to {
        lately::add(Done { key, name, from, to, at: hearth_store::files::now(), ..Default::default() });
    }
}

/// Before Flatpaks are updated: which build each is, so it can come back. True: it's being looked up, and the update follows.
pub fn before_flat_update(a: &mut App, id: &Option<String>) -> Option<Task<Msg>> {
    if !on() || std::mem::take(&mut a.th.note_ready) {
        return None;
    }
    let want: Vec<(String, String, String, String, Scope)> = a.one.flat_ups.iter().filter(|u| !u.shared && id.as_ref().map(|i| *i == u.id).unwrap_or(true)).map(|u| {
        let old = a.one.flat_have.iter().find(|h| h.id == u.id).map(|h| h.version.clone()).unwrap_or_default();
        (u.id.clone(), one::flat_name(a, &u.id), old, u.version.clone(), if u.installation == "system" { Scope::Everyone } else { Scope::Me })
    }).collect();
    let id = id.clone();
    Some(Task::perform(
        hearth_store::net::off(move || want.into_iter().map(|(i, name, from, to, s)| Done { key: format!("f:{i}"), name, from, to, at: 0, commit: fh::commit_of(&i, s).unwrap_or_default(), system: s == Scope::Everyone }).collect::<Vec<_>>()),
        move |r| Msg::Th(M::Noted(id.clone(), r.unwrap_or_default())),
    ))
}

/// A piece of one.rs's work ended.
pub fn after_work(a: &mut App, key: &str, ok: bool, hub_was: &str) {
    if !on() || !ok {
        return;
    }
    let app = app_of(key);
    if key.starts_with("flat-up:") {
        let done: Vec<String> = a.th.noted.keys().filter(|k| app == "f:all" || **k == app).cloned().collect();
        for k in done {
            if let Some(mut d) = a.th.noted.remove(&k) {
                d.at = hearth_store::files::now();
                lately::add(d);
            }
        }
    } else if key.starts_with("flat-rm:") {
        lately::forget(&app);
    } else if let Some(slug) = key.strip_prefix("hub:") {
        let to = a.one.hub_new.get(slug).and_then(|p| p.as_ref()).map(|p| p.version.clone()).unwrap_or_default();
        if !hub_was.is_empty() {
            note(app, hub_name(a, slug), hub_was.to_string(), to);
        }
    }
}

fn go_back(a: &mut App, key: String) -> Task<Msg> {
    let name = mine(a).into_iter().find(|m| m.key == key).map(|m| m.name).unwrap_or_else(|| key[2..].to_string());
    let done = |k: String, n: String| move |r: Option<Result<String, String>>| Msg::Th(M::PutBackDone(k.clone(), n.clone(), r.unwrap_or_else(|| Err("It stopped, and nothing changed.".into()))));
    match key.split_once(':') {
        Some(("f", id)) => {
            let Some(d) = a.th.look.lately.iter().find(|d| d.key == key).cloned() else { return Task::none() };
            match fh::back_cmd(id, &d.commit, if d.system { Scope::Everyone } else { Scope::Me }) {
                Some(cmd) => one::run_cmd(a, format!("flat-back:{id}"), format!("Putting {name} {} back", d.from), one::Src::Flat, cmd),
                None => Task::none(),
            }
        }
        Some(("i", s)) => {
            let s = s.to_string();
            Task::perform(hearth_store::net::off(move || hub::back(&s)), done(key.clone(), name))
        }
        Some(("h", id)) => {
            let Some(pid) = a.entry(id).and_then(|e| e.part.as_ref()).map(|p| p.id.clone()) else { return Task::none() };
            Task::perform(hearth_store::net::off(move || { let v = parts::before(&pid).unwrap_or_default(); parts::back(&pid).map(|_| v) }), done(key.clone(), name))
        }
        _ => Task::none(),
    }
}

fn mend(a: &mut App, key: String) -> Task<Msg> {
    match key.split_once(':') {
        Some(("h", id)) => crate::update(a, Msg::Go(Page::Repair(id.to_string()))),
        Some(("f", id)) => {
            let Some(h) = a.one.flat_have.iter().find(|h| h.id == id).cloned() else { return Task::none() };
            let scope = if h.installation == "system" { Scope::Everyone } else { Scope::Me };
            let name = if h.name.is_empty() { h.id.clone() } else { h.name.clone() };
            match fh::mend_cmd(id, &h.origin, scope) {
                Some(cmd) => {
                    a.say(format!("Putting {name}'s files in again. What you made in it stays."), false);
                    one::run_cmd(a, format!("flat-mend:{id}"), format!("Mending {name}"), one::Src::Flat, cmd)
                }
                None => Task::none(),
            }
        }
        Some(("i", s)) => {
            let app = a.one.hub.iter().find(|x| x.slug() == s).cloned();
            let (s, name) = (s.to_string(), hub_name(a, s));
            if a.th.look.lost.iter().any(|l| *l == s) {
                match hub::mend_entry(&s, app.as_ref()) {
                    Ok(()) => a.say(format!("{name} is in the menu again."), false),
                    Err(e) => a.say(e, true),
                }
                return Task::batch([one::have(), look_again()]);
            }
            // its file again, from its maker
            update(a, M::HubGet(s))
        }
        _ => Task::none(),
    }
}

pub fn update(a: &mut App, m: M) -> Task<Msg> {
    match m {
        M::Side(p) => {
            let t = a.go(p.clone());
            a.trail.clear();
            a.one.find.clear();
            a.one.find_open = false;
            a.th.most = STEP;
            a.th.pill.clear();
            a.th.news.clear();
            let f = match &p {
                Page::Cat(c) => {
                    let c = c.clone();
                    fetch(a, &c, 1)
                }
                Page::Updates | Page::Yours => Task::batch([one::have(), look_again()]),
                _ => Task::none(),
            };
            return Task::batch([t, f, pictures(a), top()]);
        }
        M::Cat(c, page, l, total) => {
            a.th.getting.remove(&format!("{c} {page}"));
            a.one.flat_tried = true;
            if l.is_empty() && page == 1 {
                return Task::none(); // (not reached: the page says so, and asks again when it's opened again)
            }
            a.th.pages.insert(c.clone(), page);
            a.th.totals.insert(c.clone(), total);
            let into = if c.is_empty() { &mut a.one.flat_pop } else { a.one.flat_cats.entry(c).or_default() };
            for x in l {
                if !into.iter().any(|y| y.id == x.id) {
                    into.push(x);
                }
            }
            return pictures(a);
        }
        M::More => {
            a.th.most += STEP;
            let mut t = vec![pictures(a)];
            if let Page::Cat(c) = a.page.clone() {
                if listed(a, &c).len() < a.th.most + STEP {
                    let next = a.th.pages.get(&c).copied().unwrap_or(0) + 1;
                    t.push(fetch(a, &c, next));
                }
            }
            return Task::batch(t);
        }
        M::Pill(p) => {
            a.th.pill = p;
            a.th.most = STEP;
            return pictures(a);
        }
        M::MinePill(p) => a.th.mine_pill = p,
        M::FindPill(p) => a.th.find_pill = p,
        M::Sort(s) => {
            a.th.sort = s;
            return pictures(a);
        }
        M::MineSort(s) => a.th.mine_sort = s,
        M::News(key) => {
            if !a.th.news.remove(&key) {
                a.th.news.insert(key.clone());
                if let Some(id) = key.strip_prefix("f:").filter(|i| !a.one.flat_details.contains_key(*i)).map(str::to_string) {
                    let i2 = id.clone();
                    return Task::perform(hearth_store::net::off(move || fh::details(&i2)), move |d| Msg::Th(M::Newest(id.clone(), d.flatten())));
                }
            }
        }
        M::Newest(id, d) => {
            a.one.flat_details.insert(id, d.unwrap_or_default());
        }
        M::Noted(id, l) => {
            for d in l {
                a.th.noted.insert(d.key.clone(), d);
            }
            a.th.note_ready = true;
            return one::update(a, one::M::FlatUpdate(id));
        }
        M::Shared => {
            // each shared part by its own name, for whoever has it: updating "everything" would take the apps along
            let l: Vec<(String, String)> = a.one.flat_ups.iter().filter(|u| u.shared).map(|u| (u.id.clone(), u.installation.clone())).collect();
            let cmds: Vec<Vec<String>> = l.iter().filter_map(|(i, inst)| fh::update_cmd(Some(i), if inst == "system" { Scope::Everyone } else { Scope::Me })).collect();
            if !cmds.is_empty() {
                return one::run_steps(a, "flat-up:shared:user".into(), "Shared parts".into(), one::Src::Flat, cmds);
            }
        }
        M::Stop(key) => {
            let t = one::update(a, one::M::Pause(key.clone()));
            a.one.paused.remove(&key);
            a.one.stopped.insert(key);
            return t;
        }
        M::PutBack(key) => return go_back(a, key),
        M::PutBackDone(key, name, r) => {
            match r {
                Ok(v) => {
                    lately::forget(&key);
                    a.say(format!("{name} {v} is back. The newer one waits under Updates."), false);
                }
                Err(e) => a.say(e, true),
            }
            a.read_installed();
            return Task::batch([one::have(), look_again()]);
        }
        M::Mend(key) => return mend(a, key),
        M::HubOpen(s) => {
            if !hub::open(&s) {
                a.say(format!("{} couldn't start. Mend it puts its file in again.", hub_name(a, &s)), true);
            }
        }
        M::HubGet(s) => {
            if a.one.hub_new.contains_key(&s) {
                let t = one::update(a, one::M::HubGet(s.clone()));
                if a.one.ask.as_deref() == Some(s.as_str()) && a.page != Page::HubApp(s.clone()) {
                    // its maker published nothing to check it against: asked on its page
                    return Task::batch([t, one::update(a, one::M::OpenHub(s))]);
                }
                return t;
            }
            if let Some(app) = a.one.hub.iter().find(|x| x.slug() == s).cloned() {
                a.th.want.insert(s.clone());
                return Task::perform(hearth_store::net::off(move || hub::newest(&app)), move |r| Msg::Th(M::HubNewest(s.clone(), r.flatten())));
            }
        }
        M::HubNewest(s, p) => {
            a.th.want.remove(&s);
            let there = p.is_some();
            a.one.hub_new.insert(s.clone(), p);
            if there {
                return update(a, M::HubGet(s));
            }
            a.say(format!("{} has no AppImage for this PC, or its maker's page couldn't be reached.", hub_name(a, &s)), true);
        }
        M::Folder(key) => match key.split_once(':') {
            Some(("h", id)) => return crate::update(a, Msg::ShowFiles(id.to_string())),
            Some(("i", _)) => hearth_ui::run::detached(&["xdg-open", &hub::folder().to_string_lossy()]),
            Some(("f", id)) if fh::valid_id(id) => {
                let d = hearth_ui::paths::home().join(".var/app").join(id);
                if d.is_dir() {
                    hearth_ui::run::detached(&["xdg-open", &d.to_string_lossy()]);
                } else {
                    a.say("It hasn't kept anything on this PC yet.", false);
                }
            }
            _ => {}
        },
        M::PickFile => return Task::perform(hearth_store::net::off(|| hearth_ui::pick::open("An app's file", &["*.AppImage", "*.appimage", "*.flatpakref"]).path()), |r| Msg::Th(M::Picked(r.flatten()))),
        M::Picked(Some(f)) => {
            let f = f.display().to_string();
            return one::update(a, one::M::Open(f));
        }
        M::Picked(None) => {}
        M::Looked(l) => a.th.look = l,
        M::Look => return look_again(),
        M::ByThemselves(on) => {
            let v = serde_json::Value::Bool(on);
            return Task::batch([crate::update(a, Msg::SetFlag("auto", on)), one::update(a, one::M::SetSource("autoFlatpak", v.clone())), one::update(a, one::M::SetSource("autoAppImage", v))]);
        }
        M::Every(w) => {
            let h = EVERY.iter().find(|(_, n)| *n == w).map(|(h, _)| *h).unwrap_or(6);
            return one::update(a, one::M::SetSource("checkHours", serde_json::json!(h)));
        }
        M::Scope(w) => return one::update(a, one::M::Scope(if w == FOR_ALL { Scope::Everyone } else { Scope::Me })),
        M::Report(name) => {
            let _ = name;
            return crate::update(a, Msg::OpenSettings("help".into()));
        }
        M::Open(key) => return page_of(a, &key),
    }
    Task::none()
}

pub const EVERY: [(u32, &str); 4] = [(1, "Every hour"), (6, "Every 6 hours"), (24, "Once a day"), (0, "When it opens")];
pub const FOR_ME: &str = "For me";
pub const FOR_ALL: &str = "For everyone";

/// What "More" opens for an app that's here: each one's id, its words, and what it does.
pub fn more(a: &App, key: &str, page: bool) -> Vec<(String, String, Msg)> {
    let mut v = Vec::new();
    if page {
        v.push((format!("page:{key}"), "Its page".to_string(), M::Open(key.into())));
    }
    v.push((format!("mend:{key}"), "Check it and mend it".into(), M::Mend(key.into())));
    v.push((format!("files:{key}"), "Show its files".into(), M::Folder(key.into())));
    if let Some(b) = a.th.look.before.get(key) {
        v.push((format!("back:{key}"), format!("Put {b} back"), M::PutBack(key.into())));
    }
    v.into_iter().map(|(i, w, m)| (i, w, Msg::Th(m))).collect()
}

pub fn page_of(a: &mut App, key: &str) -> Task<Msg> {
    match key.split_once(':') {
        Some(("h", id)) => a.go(Page::App(id.to_string())),
        Some(("f", id)) => one::update(a, one::M::OpenFlat(id.to_string())),
        Some(("i", s)) => one::update(a, one::M::OpenHub(s.to_string())),
        _ => Task::none(),
    }
}

pub fn remove(a: &App, key: &str) -> Option<Msg> {
    let (k, id) = key.split_once(':')?;
    Some(match k {
        "h" => Msg::AskUninstall(a.entry(id)?.id.clone()),
        "f" => Msg::One(one::M::FlatRemove(id.to_string())),
        _ => Msg::One(one::M::HubRemove(id.to_string())),
    })
}

/// The page begins at its top.
pub const PAGE_ID: &str = "their-page";
fn top() -> Task<Msg> {
    iced::widget::operation::snap_to(PAGE_ID, iced::widget::scrollable::RelativeOffset::START)
}

/// The left side, in its order (board 49).
pub fn side() -> Vec<Page> {
    let mut v = vec![Page::Home];
    v.extend(fh::CATEGORIES.iter().map(|(n, _)| Page::Cat(n.to_string())));
    v.extend([Page::Apps, Page::Tests, Page::Updates, Page::Yours, Page::Settings]);
    v
}

/// Which of them a page belongs to.
pub fn side_of(a: &App) -> Option<Page> {
    let from = |p: &Page| side().contains(p).then(|| p.clone());
    let own = match &a.page {
        Page::Library | Page::Work | Page::System => Some(Page::Updates),
        Page::BuiltIn => Some(Page::Apps),
        p => from(p),
    };
    own.or_else(|| a.trail.iter().rev().find_map(from))
}

/// The features on the front page: one of ours, and one from Flathub; others each week.
pub fn features(a: &App) -> (Option<Of<'_>>, Option<Of<'_>>) {
    let week = (a.now / 604_800) as usize;
    let pick = |n: usize| if n == 0 { 0 } else { week % n };
    let mut mine: Vec<&Entry> = a.cat.apps.iter().filter(|e| shown(e) && ours(e) && matches!(a.state(e), State::Get(_)) && (!e.hero.is_empty() || !e.card.is_empty())).collect();
    if mine.is_empty() {
        mine = a.cat.apps.iter().filter(|e| shown(e) && ours(e) && a.got(e)).collect();
    }
    let flats: Vec<&FlatApp> = a.one.flat_pop.iter().filter(|x| x.verified).take(12).collect();
    (mine.get(pick(mine.len())).copied().map(Of::Ours), flats.get(pick(flats.len())).copied().map(Of::Flat))
}

pub fn wanted(a: &App) -> Vec<Of<'_>> {
    let (one, two) = features(a);
    let not: Vec<String> = [one, two].into_iter().flatten().map(|x| x.key()).collect();
    take_turns_of(everything(a, "")).into_iter().filter(|x| !not.contains(&x.key())).take(6).collect()
}

fn take_turns_of(v: Vec<Of<'_>>) -> Vec<Of<'_>> {
    let of = |f: &dyn Fn(From) -> bool| v.iter().copied().filter(|x| f(x.from())).collect::<Vec<_>>();
    let flats = of(&|f| f == From::Flat);
    let hubs = of(&|f| f == From::Image).into_iter().filter(|x| matches!(x, Of::Hub(h) if !h.github.is_empty()) && !flats.iter().any(|f| twin(f.name(), x.name()))).collect();
    take_turns(of(&|f| f == From::Ours), flats, hubs)
}

/// The app of a page.
pub fn page_app(a: &App) -> Option<Of<'_>> {
    match &a.page {
        Page::App(id) => a.entry(id).map(Of::Ours),
        Page::FlatApp(id) => one::all_flat(a).into_iter().find(|x| x.id == *id).map(Of::Flat),
        Page::HubApp(s) => a.one.hub.iter().find(|x| x.slug() == *s).map(Of::Hub),
        _ => None,
    }
}

// ------------------------------------------------------------------ keys and a controller

/// What the keys and a controller move between: the left side beside every row, then the page's own, row by row; Enter does what a click does.
pub fn targets(a: &App) -> Vec<Target> {
    let mut rows: Vec<Vec<(String, Option<Msg>)>> = Vec::new();
    let act_msg = |x: Of| match act(a, x) {
        Act::Do(_, _, Some(m)) => Some(m),
        _ => Some(x.page()),
    };
    let grid = |rows: &mut Vec<Vec<(String, Option<Msg>)>>, v: Vec<Of>| {
        for r in v.chunks(a.th.cols.get().max(1)) {
            rows.push(r.iter().map(|x| (format!("app:{}", x.key()), Some(x.page()))).collect());
        }
    };
    let pill = |k: &str, m: fn(String) -> M, all: &[&str]| all.iter().map(|p| (format!("{k}:{p}"), Some(Msg::Th(m(p.to_string()))))).collect::<Vec<_>>();
    let one_ = |id: &str, m: Option<Msg>| (id.to_string(), m);
    match &a.page {
        Page::Home => {
            let (x, y) = features(a);
            rows.push([x, y].into_iter().flatten().map(|x| (format!("feature:{}", x.key()), act_msg(x))).collect());
            for w in waiting(a).into_iter().take(2) {
                rows.push(vec![(format!("up:{}", w.key), w.go)]);
            }
            rows.push(vec![one_("see-updates", Some(Msg::Th(M::Side(Page::Updates))))]);
            grid(&mut rows, wanted(a));
            rows.push(vec![one_("see-more", Some(Msg::Th(M::Side(Page::Cat(String::new())))))]);
        }
        Page::Cat(c) => {
            rows.push(vec![one_("sort", Some(Msg::Th(M::Sort(if a.th.sort == BY_NAME { BY_WANTED } else { BY_NAME }.into()))))]);
            rows.push(pill("pill", M::Pill, &["", "ours", "flat", "image", "checked"]));
            let v = listed(a, c);
            let more = v.len() > a.th.most;
            grid(&mut rows, v.into_iter().take(a.th.most).collect());
            if more {
                rows.push(vec![one_("more", Some(Msg::Th(M::More)))]);
            }
        }
        Page::Apps | Page::BuiltIn => grid(&mut rows, our_own(a)),
        Page::Tests => {
            rows.push(vec![one_("tests", Some(Msg::SetFlag("test", !a.prefs.test)))]);
            for e in a.cat.apps.iter().filter(|e| e.test && a.prefs.test && a_test(e)) {
                rows.push(vec![(format!("news:h:{}", e.id), Some(Msg::Th(M::News(format!("h:{}", e.id))))), (format!("act:h:{}", e.id), act_msg(Of::Ours(e)))]);
            }
            grid(&mut rows, our_own(a));
        }
        Page::Find(w) => {
            rows.push(pill("find", M::FindPill, &["", "ours", "flat", "image"]));
            let v = found(a, w);
            if let Some(b) = v.first() {
                rows.push(vec![(format!("feature:{}", b.key()), act_msg(*b))]);
            }
            grid(&mut rows, v.into_iter().skip(1).collect());
            rows.push(vec![one_("pick-file", Some(Msg::Th(M::PickFile)))]);
        }
        Page::Updates | Page::Library | Page::System => {
            rows.push(vec![one_("look-again", Some(Msg::One(one::M::CheckNow))), one_("update-all", Some(Msg::One(one::M::UpdateEverything)))]);
            for r in running(a) {
                rows.push([("pause", r.pause), ("stop", r.stop)].into_iter().filter(|(_, m)| m.is_some()).map(|(k, m)| (format!("{k}:{}", r.key), m)).collect());
            }
            if fh::held_words(&a.one.flat_held).is_some() {
                rows.push(vec![one_("held", Some(Msg::OpenHearthUpdates))]);
            }
            for w in waiting(a) {
                let mut r = Vec::new();
                if w.news {
                    r.push((format!("news:{}", w.key), Some(Msg::Th(M::News(w.key.clone())))));
                }
                r.push((format!("up:{}", w.key), w.go));
                rows.push(r);
            }
            for d in a.th.look.lately.iter().take(5).filter(|d| a.th.look.before.contains_key(&d.key)) {
                rows.push(vec![(format!("back:{}", d.key), Some(Msg::Th(M::PutBack(d.key.clone()))))]);
            }
        }
        Page::Yours => {
            rows.push(vec![one_("mine-sort", Some(Msg::Th(M::MineSort(match a.th.mine_sort.as_str() { BY_NAME => LATEST, LATEST => BIGGEST, _ => BY_NAME }.into()))))]);
            rows.push(pill("mine", M::MinePill, &["", "ours", "flat", "image", "others"]));
            for m in mine(a).into_iter().filter(|m| mine_pill(m, &a.th.mine_pill)) {
                rows.push(vec![(format!("open:{}", m.key), if m.wrong.is_empty() { open(a, &m.key) } else { Some(Msg::Th(M::Mend(m.key.clone()))) }), (format!("more:{}", m.key), Some(Msg::Th(M::News(format!("more:{}", m.key))))), (format!("rm:{}", m.key), remove(a, &m.key))]);
                if a.th.news.contains(&format!("more:{}", m.key)) {
                    rows.push(more(a, &m.key, true).into_iter().map(|(id, _, m)| (id, Some(m))).collect());
                }
            }
            if !a.th.look.unused.is_empty() {
                rows.push(vec![one_("clear", Some(Msg::One(one::M::Unused)))]);
            }
        }
        Page::Settings => {
            let s = &a.one.prefs;
            let set = |k: &'static str, on: bool| (format!("set:{k}"), Some(Msg::One(one::M::SetSource(k, serde_json::Value::Bool(!on)))));
            let auto = by_themselves(a);
            rows.extend([
                vec![set("flathub", s.flathub)], vec![set("flathubTest", s.flathub_test)], vec![set("appimagehub", s.appimagehub)], vec![set("verifiedOnly", s.verified_only)], vec![one_("set:test", Some(Msg::SetFlag("test", !a.prefs.test)))],
                vec![one_("set:every", Some(Msg::One(one::M::CheckEvery)))], vec![one_("set:auto", Some(Msg::Th(M::ByThemselves(!auto))))], vec![one_("set:system", Some(Msg::SysAuto(!a.sys_auto)))], vec![set("clearUnused", s.clear_unused)], vec![one_("set:notify", Some(Msg::SetFlag("notify", !a.prefs.notify)))],
                vec![one_("set:metered", Some(Msg::SetFlag("metered", !a.prefs.metered)))], vec![set("installForEveryone", s.everyone)], vec![set("appimageGameMode", s.appimage_game_mode)], vec![one_("set:dir", Some(Msg::One(one::M::HubDir)))],
                vec![one_("set:apps", Some(Msg::AppsDir))], vec![set("askUnchecked", s.ask_unchecked)],
            ]);
        }
        Page::App(id) if special(a, id) => return view::old_targets(a),
        Page::App(_) | Page::FlatApp(_) | Page::HubApp(_) => {
            rows.push(vec![one_("back", Some(Msg::Back))]);
            if let Some(x) = page_app(a) {
                let k = x.key();
                let mut r = Vec::new();
                if matches!(x, Of::Flat(f) if !a.one.flat_have.iter().any(|h| h.id == f.id)) {
                    r.push(one_("scope", Some(Msg::Th(M::Scope(if a.one.scope == Some(Scope::Everyone) { FOR_ME } else { FOR_ALL }.into())))));
                }
                r.push((format!("act:{k}"), act_msg(x)));
                let here = mine(a).iter().any(|m| m.key == k);
                if here {
                    r.push((format!("more:{k}"), Some(Msg::Th(M::News(format!("more:{k}"))))));
                    r.push((format!("rm:{k}"), remove(a, &k)));
                }
                rows.push(r);
                if here && a.th.news.contains(&format!("more:{k}")) {
                    rows.push(more(a, &k, false).into_iter().map(|(id, _, m)| (id, Some(m))).collect());
                }
                if let Of::Hub(h) = x {
                    if a.one.ask.as_deref() == Some(h.slug().as_str()) {
                        rows.push(vec![one_("anyway", Some(Msg::One(one::M::HubGetAnyway(h.slug()))))]);
                    }
                }
                if matches!(x, Of::Flat(_)) {
                    rows.push(vec![one_("reach", Some(Msg::One(one::M::ReachEdit)))]);
                }
                if let Some(o) = other_way(a, x) {
                    rows.push(vec![one_("other", Some(o.page()))]);
                }
            }
        }
        _ => return view::old_targets(a),
    }
    with_side(rows.into_iter().filter(|r| !r.is_empty()).collect())
}

/// The left side's own item at the start of each row, so Left goes to it and Right comes back.
fn with_side(rows: Vec<Vec<(String, Option<Msg>)>>) -> Vec<Target> {
    let s = side();
    let mut out = Vec::new();
    for i in 0..rows.len().max(s.len()) {
        if let Some(p) = s.get(i) {
            out.push(Target { id: side_id(p), row: i as u16, enter: Some(Msg::Th(M::Side(p.clone()))) });
        }
        for (id, m) in rows.get(i).into_iter().flatten() {
            out.push(Target { id: id.clone(), row: i as u16, enter: m.clone() });
        }
    }
    out
}

pub fn side_id(p: &Page) -> String {
    format!("side:{p:?}")
}

/// The first thing on the page itself.
pub fn first(v: &[Target]) -> String {
    v.iter().find(|t| !t.id.starts_with("side:")).or(v.first()).map(|t| t.id.clone()).unwrap_or_default()
}

/// LB and RB: the page before or after, down the left side.
pub fn step(a: &App, d: i32) -> Msg {
    let s = side();
    let i = side_of(a).and_then(|p| s.iter().position(|x| *x == p)).unwrap_or(0) as i32;
    Msg::Th(M::Side(s[(i + d).rem_euclid(s.len() as i32) as usize].clone()))
}

pub fn open(a: &App, key: &str) -> Option<Msg> {
    match key.split_once(':')? {
        ("h", id) => a.entry(id).map(|_| Msg::Launch(id.to_string())),
        ("f", id) => Some(Msg::One(one::M::FlatOpen(id.to_string()))),
        (_, s) => Some(Msg::Th(M::HubOpen(s.to_string()))),
    }
}

pub fn by_themselves(a: &App) -> bool {
    a.prefs.auto && a.one.prefs.auto_flatpak && a.one.prefs.auto_appimage
}

pub fn our_own(a: &App) -> Vec<Of<'_>> {
    let mut v: Vec<Of> = a.cat.apps.iter().filter(|e| shown(e) && ours(e)).map(Of::Ours).collect();
    v.sort_by_key(|x| (matches!(x, Of::Ours(e) if e.kind == Kind::BuiltIn), x.name().to_lowercase()));
    v
}

/// Parts with a page of their own to set them up (signing in, the boot check): it stays as it was.
pub fn special(a: &App, id: &str) -> bool {
    a.entry(id).and_then(|e| e.part.as_ref()).is_some_and(|p| p.id == "hearth-session" || p.id == crate::boot_checks::PART)
}

/// JobKind is main.rs's; a page here never opens its own window for it.
pub fn stays(kind: JobKind) -> bool {
    on() && kind != JobKind::Repair
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_place_hides_the_others() {
        assert_eq!(take_turns(vec!["o1", "o2"], vec!["f1", "f2", "f3", "f4"], vec!["i1"]), ["f1", "f2", "o1", "f3", "i1", "f4", "o2"]);
        assert_eq!(take_turns(vec!["o1"], vec![], vec![]), ["o1"]);
    }

    #[test]
    fn the_same_app_from_two_places_is_one() {
        assert!(twin("Heroic", "Heroic Games Launcher") && twin("OBS Studio", "obs studio") && !twin("Krita", "Kdenlive"));
    }

    #[test]
    fn work_is_shown_on_its_own_app() {
        for (w, k) in [("flat:org.a.B", "f:org.a.B"), ("flat-up:org.a.B:user", "f:org.a.B"), ("flat-back:org.a.B", "f:org.a.B"), ("hub:cura", "i:cura"), ("flat-up:all:system", "f:all")] {
            assert_eq!(app_of(w), k);
        }
    }

    #[test]
    fn the_colors_are_the_desktops_or_the_boards() {
        let p = colors(hearth_ui::theme::load(), &serde_json::Value::Null);
        assert_eq!((p.bg, p.accent), (hearth_ui::theme::hex("#1f1f21").unwrap(), hearth_ui::theme::hex("#f7630c").unwrap()));
        assert_eq!(colors(p, &serde_json::json!({"primary_container": "#3366ff"})).accent, hearth_ui::theme::hex("#3366ff").unwrap());
    }

    #[test]
    fn every_row_can_be_reached_and_the_page_comes_first() {
        let rows = (0..20).map(|i| vec![(format!("r{i}"), None)]).collect();
        let v = with_side(rows);
        assert_eq!(first(&v), "r0");
        assert_eq!(v.iter().filter(|t| t.id.starts_with("side:")).count(), side().len());
        assert!((0..20).all(|i| v.iter().any(|t| t.id == format!("r{i}") && t.row == i)));
        assert!(v.windows(2).all(|w| w[0].row <= w[1].row), "row by row");
    }
}
