//! The Hearth Store as the only store on the PC (the owner, Dec 3, 2026: "i want to make our Store the only store on the
//! PC, meaning i want Flatpacks in our store under a Flatpack section and i want an Appimage section as well that seaches
//! the online app image store", then "I like it lets do it"). Mockups docs/mockups/hearth-store-one-store/store-1..9,
//! checklist docs/mockups/checklists/hearth-store-one-store.md.
//!
//! The look: colour by where an app comes from (Hearth ember, Flatpak cobalt, AppImage jade), the page's glow in the
//! colour of where you are, icons on a soft glow, Get in the source's colour, titles in Bricolage Grotesque (bundled,
//! SIL OFL: fonts/). The workings are the library's (hearth_store::flathub, hearth_store::appimagehub); this is the window.

use crate::look::{self, click, tone, z, f, Chip, E, ORANGE, INK};
use crate::view;
use crate::{App, Msg, Page, State};
use hearth_store::appimagehub::{self as hub, HubApp, Pick};
use hearth_store::flathub::{self as fh, Details, FlatApp, Reach, Scope};
use hearth_ui::ui::{self, gap, t, t1, tb, tm, ts, G};
use hearth_ui::Pal;
use iced::font::{Family, Weight};
use iced::widget::{column, container, image, mouse_area, row, scrollable, stack, text, text_input, Column, Row, Space, Text};
use iced::{Background, Border, Color, Font, Length, Shadow, Task, Theme, Vector};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

pub const EMBER: Color = ORANGE; // #ff7a2f
pub const COBALT: Color = Color { r: 0.431, g: 0.545, b: 1.0, a: 1.0 }; // #6e8bff
pub const JADE: Color = Color { r: 0.204, g: 0.839, b: 0.651, a: 1.0 }; // #34d6a6
pub const OK_GREEN: Color = Color { r: 0.204, g: 0.839, b: 0.459, a: 1.0 };

/// Bricolage Grotesque, bundled (fonts/, SIL OFL): ExtraBold for the big titles, Bold for the smaller ones.
pub const TITLE: Font = Font { family: Family::Name("Bricolage Grotesque"), weight: Weight::ExtraBold, ..Font::DEFAULT };
pub const TITLE2: Font = Font { family: Family::Name("Bricolage Grotesque"), weight: Weight::Bold, ..Font::DEFAULT };
pub const FONT_XB: &[u8] = include_bytes!("../fonts/BricolageGrotesque-ExtraBold.ttf");
pub const FONT_B: &[u8] = include_bytes!("../fonts/BricolageGrotesque-Bold.ttf");

pub const FIND_ID: &str = "one-find";
pub const BIG_FIND_ID: &str = "one-big-find";
pub const HUB_FIND_ID: &str = "one-hub-find";

/// Where you are in the switcher.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Src {
    #[default]
    All,
    Hearth,
    Flat,
    Image,
}

impl Src {
    pub fn colour(self) -> Color {
        match self {
            Src::All | Src::Hearth => EMBER,
            Src::Flat => COBALT,
            Src::Image => JADE,
        }
    }
    pub fn word(self) -> &'static str {
        match self {
            Src::All => "Everything",
            Src::Hearth => "Hearth",
            Src::Flat => "Flatpak",
            Src::Image => "AppImage",
        }
    }
}

/// Something being installed, updated or removed: what it says and how far it is (0..1, or below 0 while it can't tell).
#[derive(Debug, Clone)]
pub struct Work {
    pub label: String,
    pub src: Src,
    pub prog: Arc<Mutex<f32>>,
    pub steps: u8,
}

#[derive(Debug, Default)]
pub struct One {
    pub src: Src,
    pub flat_pop: Vec<FlatApp>,
    pub flat_cats: BTreeMap<String, Vec<FlatApp>>,
    pub flat_cat: String,
    pub flat_sort: String,
    pub verified_only: bool,
    pub flat_loading: bool,
    pub flat_tried: bool,
    pub flat_found: Vec<FlatApp>,
    pub flat_details: BTreeMap<String, Details>,
    pub flat_reach: BTreeMap<String, Vec<Reach>>,
    /// Permissions taken away here (app id → the override options in force), so a change shows at once.
    pub flat_off: BTreeMap<String, BTreeSet<String>>,
    pub flat_have: Vec<fh::Installed>,
    pub flat_ups: Vec<fh::Update>,
    pub reach_edit: bool,
    pub scope: Option<Scope>,
    pub scope_open: bool,
    pub hub: Vec<HubApp>,
    pub hub_loading: bool,
    pub hub_tried: bool,
    pub hub_q: String,
    pub hub_filter: String,
    pub hub_new: BTreeMap<String, Option<Pick>>,
    pub hub_have: Vec<(String, String)>,
    pub find: String,
    pub find_filter: String,
    pub lib_filter: String,
    pub work: BTreeMap<String, Work>,
    pub done: BTreeMap<String, Result<String, String>>,
    pub last_check: i64,
}

#[derive(Debug, Clone)]
pub enum M {
    Src(Src),
    Load,
    FlatPopular(Vec<FlatApp>),
    FlatCat(String),
    FlatCatLoaded(String, Vec<FlatApp>),
    Verified(bool),
    Sort,
    OpenFlat(String),
    FlatDetails(String, Option<Details>, Vec<Reach>),
    FlatHave(Vec<fh::Installed>, Vec<fh::Update>),
    Scope(Scope),
    ScopeMenu,
    FlatGet(String),
    FlatUpdate(Option<String>),
    FlatRemove(String),
    Unused,
    ReachEdit,
    Reach(String, String, bool),
    HubLoaded(Vec<HubApp>),
    HubQuery(String),
    HubFilter(String),
    OpenHub(String),
    HubNewest(String, Option<Pick>),
    HubGet(String),
    HubRemove(String),
    HubHave(Vec<(String, String)>),
    Find(String),
    FindGo,
    FindFilter(String),
    LibFilter(String),
    Library,
    UpdateEverything,
    Done(String, Result<String, String>),
    FindFlat(Vec<FlatApp>),
    FindWord(String),
    CheckNow,
    FlatOpen(String),
    Tick,
    OpenUrl(String),
}

fn go(a: &mut App, p: Page) {
    if a.page != p {
        let old = std::mem::replace(&mut a.page, p);
        a.trail.push(old);
    }
}

/// Everything this window looks at, in the background: Flathub's popular list, AppImageHub's list, what's installed.
pub fn start() -> Task<Msg> {
    Task::batch([
        Task::perform(hearth_store::net::off(fh::popular), |r| Msg::One(M::FlatPopular(r.unwrap_or_default()))),
        Task::perform(hearth_store::net::off(hub::load), |r| Msg::One(M::HubLoaded(r.unwrap_or_default()))),
        have(),
    ])
}

fn have() -> Task<Msg> {
    Task::batch([
        Task::perform(hearth_store::net::off(|| (fh::installed(), fh::updates())), |r| {
            let (i, u) = r.unwrap_or_default();
            Msg::One(M::FlatHave(i, u))
        }),
        Task::perform(hearth_store::net::off(hub::installed), |r| Msg::One(M::HubHave(r.unwrap_or_default()))),
    ])
}

/// Icons for a list: downloaded once into the Store's cache, then shown (Msg::Pictures keeps them).
fn icons(urls: Vec<String>) -> Task<Msg> {
    let urls: Vec<String> = urls.into_iter().filter(|u| u.starts_with("https://")).take(60).collect();
    if urls.is_empty() {
        return Task::none();
    }
    Task::perform(
        hearth_store::net::off(move || {
            let dir = hearth_store::paths::cache().join("icons");
            let _ = std::fs::create_dir_all(&dir);
            let mut out = Vec::new();
            for u in urls {
                let name: String = u.chars().map(|c| if c.is_ascii_alphanumeric() || c == '.' { c } else { '_' }).collect();
                let name: String = name.chars().rev().take(120).collect::<String>().chars().rev().collect();
                let p = dir.join(name);
                if !p.exists() {
                    if let Ok(b) = hearth_store::net::fetch(&u, 3_000_000, 20) {
                        let _ = hearth_store::files::write_atomic(&p, &b);
                    }
                }
                if p.exists() {
                    out.push((u, p.to_string_lossy().to_string()));
                }
            }
            out
        }),
        |r| Msg::Pictures(String::new(), r.unwrap_or_default()),
    )
}

/// Runs a command and follows its progress lines (flatpak's "45%"), then says how it went.
fn run_cmd(a: &mut App, key: String, label: String, src: Src, cmd: Vec<String>) -> Task<Msg> {
    run_steps(a, key, label, src, vec![cmd])
}

/// Runs commands one after the other (stopping at the first that fails), following their progress.
fn run_steps(a: &mut App, key: String, label: String, src: Src, cmds: Vec<Vec<String>>) -> Task<Msg> {
    if a.one.work.contains_key(&key) {
        return Task::none();
    }
    let prog = Arc::new(Mutex::new(-1.0f32));
    a.one.work.insert(key.clone(), Work { label, src, prog: prog.clone(), steps: 0 });
    a.one.done.remove(&key);
    let k2 = key.clone();
    Task::perform(
        hearth_store::net::off(move || -> Result<String, String> {
            for cmd in cmds {
                one_cmd(&cmd, &prog)?;
            }
            Ok(String::new())
        }),
        move |r| Msg::One(M::Done(k2.clone(), r.unwrap_or_else(|| Err("It stopped.".into())))),
    )
}

fn one_cmd(cmd: &[String], prog: &Arc<Mutex<f32>>) -> Result<(), String> {
            use std::io::Read;
            let mut child = match std::process::Command::new(&cmd[0]).args(&cmd[1..]).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).spawn() {
                Ok(c) => c,
                Err(e) => return Err(format!("{} couldn't start ({e}).", cmd[0])),
            };
            let mut err = String::new();
            let stderr = child.stderr.take();
            let errs = std::thread::spawn(move || {
                let mut s = String::new();
                if let Some(mut e) = stderr {
                    let _ = e.read_to_string(&mut s);
                }
                s
            });
            if let Some(mut out) = child.stdout.take() {
                let mut buf = [0u8; 512];
                let mut line = String::new();
                while let Ok(n) = out.read(&mut buf) {
                    if n == 0 {
                        break;
                    }
                    for ch in String::from_utf8_lossy(&buf[..n]).chars() {
                        if ch == '\r' || ch == '\n' {
                            if let Some(p) = fh::progress_of(&line) {
                                if let Ok(mut g) = prog.lock() {
                                    *g = p;
                                }
                            }
                            line.clear();
                        } else {
                            line.push(ch);
                        }
                    }
                }
            }
            let ok = child.wait().map(|s| s.success()).unwrap_or(false);
            err.push_str(&errs.join().unwrap_or_default());
            if ok {
                Ok(())
            } else {
                let last = err.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("it stopped").trim().trim_start_matches("error: ").to_string();
                Err(plain_error(&last))
            }
}

/// flatpak's own errors in plain words (red flag 20), else its line as it is.
pub fn plain_error(e: &str) -> String {
    let l = e.to_lowercase();
    if l.contains("not authorized") || l.contains("authentication") || l.contains("dismissed") {
        "The admin password wasn't given, so nothing changed. Try again, or get it for you only.".into()
    } else if l.contains("could not resolve") || l.contains("unable to connect") || l.contains("timeout") || l.contains("network") {
        "This PC couldn't reach Flathub. Check the internet and try again.".into()
    } else if l.contains("no space") {
        "There isn't enough space on this PC. Free some up in Library and try again.".into()
    } else if l.contains("no remote refs") || l.contains("nothing matches") {
        "Flathub doesn't have that app any more.".into()
    } else {
        e.to_string()
    }
}

pub fn update(a: &mut App, m: M) -> Task<Msg> {
    match m {
        M::Src(s) => {
            a.one.src = s;
            let p = match s {
                Src::All => Page::Home,
                Src::Hearth => Page::Apps,
                Src::Flat => Page::Flatpak,
                Src::Image => Page::AppImage,
            };
            a.trail.clear();
            a.page = p;
            if s == Src::Flat && a.one.flat_pop.is_empty() && !a.one.flat_loading {
                return update(a, M::Load);
            }
            if s == Src::Image && a.one.hub.is_empty() && !a.one.hub_loading {
                return update(a, M::Load);
            }
        }
        M::Load => {
            a.one.flat_loading = true;
            a.one.hub_loading = true;
            return start();
        }
        M::FlatPopular(l) => {
            a.one.flat_loading = false;
            a.one.flat_tried = true;
            let urls = l.iter().map(|x| x.icon.clone()).collect();
            a.one.flat_pop = l;
            return icons(urls);
        }
        M::FlatCat(c) => {
            a.one.flat_cat = c.clone();
            if c != "Everything" && !a.one.flat_cats.contains_key(&c) {
                let c2 = c.clone();
                return Task::perform(hearth_store::net::off(move || fh::category(&c2)), move |r| Msg::One(M::FlatCatLoaded(c.clone(), r.unwrap_or_default())));
            }
        }
        M::FlatCatLoaded(c, l) => {
            let urls = l.iter().map(|x| x.icon.clone()).collect();
            a.one.flat_cats.insert(c, l);
            return icons(urls);
        }
        M::Verified(v) => a.one.verified_only = v,
        M::Sort => a.one.flat_sort = if a.one.flat_sort == "Name" { String::new() } else { "Name".into() },
        M::OpenFlat(id) => {
            go(a, Page::FlatApp(id.clone()));
            a.one.reach_edit = false;
            a.one.scope_open = false;
            if !a.one.flat_details.contains_key(&id) {
                let i2 = id.clone();
                return Task::perform(hearth_store::net::off(move || (fh::details(&i2), fh::reach_before(&i2))), move |r| {
                    let (d, re) = r.unwrap_or_default();
                    Msg::One(M::FlatDetails(id.clone(), d, re))
                });
            }
        }
        M::FlatDetails(id, d, re) => {
            let shots = d.as_ref().map(|d| d.screenshots.clone()).unwrap_or_default();
            a.one.flat_details.insert(id.clone(), d.unwrap_or_default());
            a.one.flat_reach.insert(id, re);
            return icons(shots);
        }
        M::FlatHave(i, u) => {
            a.one.flat_have = i;
            a.one.flat_ups = u;
            a.one.last_check = hearth_store::files::now();
        }
        M::Scope(s) => {
            a.one.scope = Some(s);
            a.one.scope_open = false;
        }
        M::ScopeMenu => a.one.scope_open = !a.one.scope_open,
        M::FlatGet(id) => {
            let scope = a.one.scope.unwrap_or(Scope::Me);
            let name = flat_name(a, &id);
            let Some(cmd) = fh::install_cmd(&id, scope) else { return Task::none() };
            // Flathub added for you (or for everyone) first if it isn't there yet, then the app, one after the other.
            let mut steps = vec![fh::add_remote_cmd(scope)];
            steps.push(cmd);
            return run_steps(a, format!("flat:{id}"), format!("Getting {name}"), Src::Flat, steps);
        }
        M::FlatUpdate(id) => {
            let installs: BTreeSet<String> = match &id {
                Some(i) => a.one.flat_ups.iter().filter(|u| &u.id == i).map(|u| u.installation.clone()).collect(),
                None => a.one.flat_ups.iter().map(|u| u.installation.clone()).collect(),
            };
            let mut tasks = Vec::new();
            for inst in installs {
                let scope = if inst == "system" { Scope::Everyone } else { Scope::Me };
                if let Some(cmd) = fh::update_cmd(id.as_deref(), scope) {
                    let key = format!("flat-up:{}:{inst}", id.clone().unwrap_or_else(|| "all".into()));
                    let label = match &id { Some(i) => format!("Updating {}", flat_name(a, i)), None => "Updating your Flatpaks".into() };
                    tasks.push(run_cmd(a, key, label, Src::Flat, cmd));
                }
            }
            return Task::batch(tasks);
        }
        M::FlatRemove(id) => {
            let scope = if a.one.flat_have.iter().any(|h| h.id == id && h.installation == "system") { Scope::Everyone } else { Scope::Me };
            if let Some(cmd) = fh::uninstall_cmd(&id, scope, false) {
                let name = flat_name(a, &id);
                return run_cmd(a, format!("flat-rm:{id}"), format!("Removing {name}"), Src::Flat, cmd);
            }
        }
        M::Unused => {
            let t1 = run_cmd(a, "unused:user".into(), "Freeing unused shared parts".into(), Src::Flat, fh::unused_cmd(Scope::Me));
            return t1;
        }
        M::ReachEdit => a.one.reach_edit = !a.one.reach_edit,
        M::Reach(id, off, allow) => {
            if let Some(cmd) = fh::override_cmd(&id, &off, allow) {
                let set = a.one.flat_off.entry(id.clone()).or_default();
                if allow { set.remove(&off); } else { set.insert(off.clone()); }
                return run_cmd(a, format!("reach:{id}:{off}"), String::new(), Src::Flat, cmd);
            }
        }
        M::HubLoaded(l) => {
            a.one.hub_loading = false;
            a.one.hub_tried = true;
            let urls = l.iter().take(40).map(|x| x.icon.clone()).collect();
            a.one.hub = l;
            // an AppImage's page opened before the list was here (--page appimage:SLUG): look up its newest now
            if let Page::HubApp(slug) = a.page.clone() {
                a.trail.pop();
                let back = std::mem::replace(&mut a.page, Page::AppImage);
                let _ = back;
                return Task::batch([icons(urls), update(a, M::OpenHub(slug))]);
            }
            return icons(urls);
        }
        M::HubQuery(q) => {
            a.one.hub_q = q;
            let urls: Vec<String> = hub::search(&a.one.hub, &a.one.hub_q).iter().take(30).map(|x| x.icon.clone()).filter(|u| !a.pics.contains_key(u)).collect();
            return icons(urls);
        }
        M::HubFilter(f) => a.one.hub_filter = f,
        M::OpenHub(slug) => {
            go(a, Page::HubApp(slug.clone()));
            if let Some(app) = a.one.hub.iter().find(|x| x.slug() == slug).cloned() {
                let mut tasks = vec![icons(app.screenshots.clone())];
                if !a.one.hub_new.contains_key(&slug) && !app.github.is_empty() {
                    tasks.push(Task::perform(hearth_store::net::off(move || hub::newest(&app)), move |r| Msg::One(M::HubNewest(slug.clone(), r.flatten()))));
                }
                return Task::batch(tasks);
            }
        }
        M::HubNewest(s, p) => {
            a.one.hub_new.insert(s, p);
        }
        M::HubGet(slug) => {
            let (Some(app), Some(Some(pick))) = (a.one.hub.iter().find(|x| x.slug() == slug).cloned(), a.one.hub_new.get(&slug).cloned()) else { return Task::none() };
            let key = format!("hub:{slug}");
            if a.one.work.contains_key(&key) {
                return Task::none();
            }
            let prog = Arc::new(Mutex::new(-1.0f32));
            a.one.work.insert(key.clone(), Work { label: format!("Getting {}", app.name), src: Src::Image, prog: prog.clone(), steps: 1 });
            return Task::perform(
                hearth_store::net::off(move || hub::install(&app, &pick, &hearth_store::net::Cancel::default()).map(|p| hearth_store::paths::tilde(&p))),
                move |r| Msg::One(M::Done(key.clone(), r.unwrap_or_else(|| Err("It stopped.".into())))),
            );
        }
        M::HubRemove(slug) => {
            let r = hub::remove(&slug).map(|_| String::new());
            a.one.done.insert(format!("hub-rm:{slug}"), r);
            return have();
        }
        M::HubHave(h) => a.one.hub_have = h,
        M::Find(s) => {
            a.one.find = s;
        }
        M::FindGo => {
            let w = a.one.find.trim().to_string();
            if w.is_empty() {
                return Task::none();
            }
            go(a, Page::Find(w.clone()));
            a.one.find_filter.clear();
            a.search = w.clone();
            let hub_urls: Vec<String> = hub::search(&a.one.hub, &w).iter().take(12).map(|x| x.icon.clone()).collect();
            return Task::batch([
                icons(hub_urls),
                Task::perform(hearth_store::net::off(move || fh::search(&w)), |r| Msg::One(M::FindFlat(r.unwrap_or_default()))),
            ]);
        }
        M::FindFilter(f) => a.one.find_filter = f,
        M::LibFilter(f) => a.one.lib_filter = f,
        M::Library => {
            go(a, Page::Library);
            return have();
        }
        M::UpdateEverything => {
            let mut tasks = vec![update(a, M::FlatUpdate(None))];
            tasks.push(Task::done(Msg::UpdateAll));
            for (slug, _) in hub_updates(a) {
                tasks.push(update(a, M::HubGet(slug)));
            }
            return Task::batch(tasks);
        }
        M::Done(key, r) => {
            a.one.work.remove(&key);
            if !key.starts_with("reach:") {
                a.one.done.insert(key, r);
            } else if let Err(e) = r {
                a.note = e;
                a.note_bad = true;
            }
            return have();
        }
        M::Tick => {}
        M::OpenUrl(u) => {
            if u.starts_with("https://") {
                let _ = std::process::Command::new("xdg-open").arg(u).spawn();
            }
        }
        M::FindWord(w) => {
            a.one.find = w;
            return update(a, M::FindGo);
        }
        M::CheckNow => return Task::batch([Task::done(Msg::TryAgain), have()]),
        M::FlatOpen(id) => {
            if fh::valid_id(&id) && std::process::Command::new("flatpak").args(["run", &id]).spawn().is_err() {
                a.note = "Flatpak couldn't start it.".into();
                a.note_bad = true;
            }
        }
        M::FindFlat(l) => {
            let urls = l.iter().take(12).map(|x| x.icon.clone()).collect();
            a.one.flat_found = l;
            return icons(urls);
        }
    }
    Task::none()
}

fn flat_name(a: &App, id: &str) -> String {
    all_flat(a).into_iter().find(|x| x.id == id).map(|x| x.name.clone()).or_else(|| a.one.flat_have.iter().find(|h| h.id == id).map(|h| h.name.clone())).unwrap_or_else(|| id.to_string())
}

fn all_flat(a: &App) -> Vec<&FlatApp> {
    let mut v: Vec<&FlatApp> = a.one.flat_pop.iter().chain(a.one.flat_cats.values().flatten()).chain(a.one.flat_found.iter()).collect();
    v.sort_by(|x, y| x.id.cmp(&y.id));
    v.dedup_by(|x, y| x.id == y.id);
    v
}

/// The AppImages from here with a newer one out (only those whose newest was looked up).
fn hub_updates(a: &App) -> Vec<(String, String)> {
    a.one.hub_have.iter().filter_map(|(slug, v)| match a.one.hub_new.get(slug) {
        Some(Some(p)) if !v.is_empty() && p.version != *v => Some((slug.clone(), p.version.clone())),
        _ => None,
    }).collect()
}

/// How many things want updating, every store together (the Library's count).
pub fn updates_count(a: &App) -> usize {
    a.ready().len() + a.part_offers().len() + a.one.flat_ups.len() + hub_updates(a).len()
}

pub fn subscription(a: &App) -> iced::Subscription<Msg> {
    if a.one.work.is_empty() {
        iced::Subscription::none()
    } else {
        iced::time::every(std::time::Duration::from_millis(300)).map(|_| Msg::One(M::Tick))
    }
}

// ------------------------------------------------------------------ the look's pieces

fn title<'a>(s: impl text::IntoFragment<'a>, size: f32, c: Color) -> Text<'a> {
    ts(s, size, c).font(TITLE)
}
fn title2<'a>(s: impl text::IntoFragment<'a>, size: f32, c: Color) -> Text<'a> {
    ts(s, size, c).font(TITLE2)
}

fn glow_box(bg: Color, r: f32, line: Option<(Color, f32)>, glow: Option<(Color, f32)>) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        text_color: None,
        background: Some(Background::Color(bg)),
        border: match line {
            Some((c, w)) => Border { color: c, width: w, radius: r.into() },
            None => iced::border::rounded(r),
        },
        shadow: match glow {
            Some((c, b)) => Shadow { color: c, offset: Vector::new(0.0, z(6.0)), blur_radius: b },
            None => Shadow::default(),
        },
        snap: true,
    }
}

/// Two letters for an app with no icon yet ("Heroic Games Launcher" → "He", "RetroArch" → "RA").
pub fn initials(name: &str) -> String {
    let w: Vec<&str> = name.split_whitespace().collect();
    let first = w.first().copied().unwrap_or("?");
    let caps: String = first.chars().filter(|c| c.is_uppercase()).take(2).collect();
    if caps.chars().count() == 2 {
        return caps;
    }
    let mut c = first.chars();
    let a = c.next().map(|x| x.to_uppercase().to_string()).unwrap_or_default();
    let b = c.next().map(|x| x.to_lowercase().to_string()).unwrap_or_default();
    format!("{a}{b}")
}

/// An app's icon on a soft glow in its source's colour: its picture when it's here, else its letters.
fn icon<'a>(a: &App, url: &str, name: &str, col: Color, size: f32) -> E<'a, Msg> {
    let inner: E<'a, Msg> = match a.pics.get(url) {
        Some(h) => image(h.clone()).width(Length::Fixed(size)).height(Length::Fixed(size)).into(),
        None => container(tb(initials(name), size * 0.36, Color::WHITE))
            .center_x(Length::Fixed(size))
            .center_y(Length::Fixed(size))
            .style(look::grad(135.0, Pal::mix(col, Color::WHITE, 0.18), Pal::mix(col, Color::BLACK, 0.18), size * 0.24, None))
            .into(),
    };
    container(inner).style(glow_box(Color::TRANSPARENT, size * 0.24, None, Some((Pal::a(col, 0.35), size * 0.4)))).into()
}

/// A Hearth app's own icon, on its ember glow.
fn hearth_icon<'a>(e: &hearth_store::catalog::Entry, size: f32) -> E<'a, Msg> {
    container(look::app_icon(e, size)).style(glow_box(Color::TRANSPARENT, size * 0.24, None, Some((Pal::a(EMBER, 0.35), size * 0.4)))).into()
}

/// The from-badge: a glowing dot and where it's from.
fn from_badge<'a>(src: Src) -> E<'a, Msg> {
    let c = src.colour();
    let dot = container(Space::new()).width(Length::Fixed(z(9.0))).height(Length::Fixed(z(9.0))).style(glow_box(c, z(5.0), None, Some((Pal::a(c, 0.8), z(8.0)))));
    container(row![dot, tm(src.word(), f(14.0), c)].spacing(z(7.0)).align_y(iced::Center)).padding(look::pad(z(3.0), z(4.0), z(3.0), 0.0)).into()
}

/// Flathub's verified tick.
fn tick<'a>() -> E<'a, Msg> {
    container(ui::glyph(G::Check, Color::WHITE, z(10.0), 2.0)).center_x(Length::Fixed(z(18.0))).center_y(Length::Fixed(z(18.0))).style(look::bx(COBALT, z(9.0), None)).into()
}

/// Get in the source's colour with its soft shadow; Update; Installed; or how far it is.
fn get_btn<'a>(col: Color, label: &str, big: bool, m: Option<Msg>) -> E<'a, Msg> {
    let (pv, ph, sz) = if big { (z(15.0), z(34.0), f(19.0)) } else { (z(9.0), z(20.0), f(15.0)) };
    let on = m.is_some();
    let c = container(tb(label.to_string(), sz, if col == COBALT { Color::WHITE } else { INK }).wrapping(text::Wrapping::None))
        .padding(look::pad(pv, ph, pv, ph))
        .style(glow_box(if on { col } else { Pal::a(col, 0.4) }, z(9.0), None, on.then_some((Pal::a(col, 0.4), z(18.0)))));
    click(c, m)
}

fn upd_btn<'a>(m: Option<Msg>) -> E<'a, Msg> {
    let c = container(tb("Update", f(14.0), INK).wrapping(text::Wrapping::None)).padding(look::pad(z(6.0), z(14.0), z(6.0), z(14.0))).style(look::bx(EMBER, z(14.0), None));
    click(c, m)
}

fn installed_chip<'a>(p: &Pal) -> E<'a, Msg> {
    look::chip(p, "Installed", Chip::Ok)
}

fn working<'a>(p: &Pal, w: &Work) -> E<'a, Msg> {
    let v = w.prog.lock().map(|g| *g).unwrap_or(-1.0);
    let tn = tone(p);
    let words = if v < 0.0 { "Working…".to_string() } else { format!("{}%", (v * 100.0).round() as u32) };
    let bar_w = z(90.0);
    let fill = container(Space::new()).width(Length::Fixed(bar_w * v.clamp(0.04, 1.0))).height(Length::Fixed(z(5.0))).style(look::bx(w.src.colour(), 3.0, None));
    column![t(words, f(13.0), tn.muted), container(fill).width(Length::Fixed(bar_w)).style(look::bx(tn.card2, 3.0, None))].spacing(z(4.0)).align_x(iced::Right).into()
}

fn flat_action<'a>(a: &App, id: &str) -> E<'a, Msg> {
    let p = a.p;
    if let Some(w) = a.one.work.iter().find(|(k, _)| k.ends_with(&format!(":{id}")) || k.contains(&format!(":{id}:"))).map(|(_, w)| w) {
        return working(&p, w);
    }
    if a.one.flat_ups.iter().any(|u| u.id == id) {
        return upd_btn(Some(Msg::One(M::FlatUpdate(Some(id.to_string())))));
    }
    if a.one.flat_have.iter().any(|h| h.id == id) {
        return installed_chip(&p);
    }
    get_btn(COBALT, "Get", false, Some(Msg::One(M::FlatGet(id.to_string()))))
}

fn hub_action<'a>(a: &App, app: &HubApp) -> E<'a, Msg> {
    let p = a.p;
    let slug = app.slug();
    if let Some(w) = a.one.work.get(&format!("hub:{slug}")) {
        return working(&p, w);
    }
    if hub_updates(a).iter().any(|(s, _)| *s == slug) {
        return upd_btn(Some(Msg::One(M::HubGet(slug))));
    }
    if a.one.hub_have.iter().any(|(s, _)| *s == slug) {
        return installed_chip(&p);
    }
    // its newest isn't looked up yet: its page looks it up (Get there)
    get_btn(JADE, "Get", false, Some(Msg::One(M::OpenHub(slug))))
}

fn hearth_action<'a>(a: &App, e: &hearth_store::catalog::Entry) -> E<'a, Msg> {
    let p = a.p;
    let st = a.state(e);
    match &st {
        State::Ready(..) => upd_btn(view::primary(e, &st)),
        State::UpToDate(_) | State::BuiltIn => installed_chip(&p),
        State::Coming => look::chip(&p, "Coming", Chip::Coming),
        State::Get(_) => get_btn(EMBER, "Get", false, view::primary(e, &st).or(Some(Msg::OpenApp(e.id.clone())))),
    }
}

/// One app as a list shows it: icon, name (with its tick), line, and its button.
fn app_row<'a>(a: &App, ic: E<'a, Msg>, name: String, verified: bool, line: String, end: E<'a, Msg>, open: Msg, tint: Option<Color>, tall: bool) -> E<'a, Msg> {
    let tn = tone(&a.p);
    let mut nm = Row::new().spacing(z(8.0)).align_y(iced::Center).push(t1(name, f(18.0), tn.text).font(Font { weight: Weight::Semibold, ..Font::with_name("Inter") }));
    if verified {
        nm = nm.push(tick());
    }
    let txt = column![nm, t1(line, f(15.0), tn.muted)].spacing(z(3.0)).width(Length::Fill);
    let body = mouse_area(row![ic, txt].spacing(z(18.0)).align_y(iced::Center)).on_press(open).interaction(iced::mouse::Interaction::Pointer);
    let r = row![body, end].spacing(z(14.0)).align_y(iced::Center);
    let pad = if tall { z(22.0) } else { z(12.0) };
    let bg = tint.map(|c| Pal::a(c, 0.06)).unwrap_or(tn.card);
    container(r).padding(look::pad(pad, z(20.0), pad, z(20.0))).width(Length::Fill).style(look::bx(bg, z(14.0), Some((Pal::a(tn.line, 0.9), 1.0)))).into()
}

fn pill<'a>(p: &Pal, label: &str, count: Option<usize>, on: bool, m: Msg) -> E<'a, Msg> {
    let tn = tone(p);
    let mut r = Row::new().spacing(z(8.0)).align_y(iced::Center).push(tm(label.to_string(), f(16.0), if on { INK } else { Pal::mix(tn.text, tn.muted, 0.15) }));
    if let Some(n) = count {
        r = r.push(t(fmt_count(n), f(16.0), if on { Pal::a(INK, 0.6) } else { tn.muted }));
    }
    click(container(r).padding(look::pad(z(9.0), z(20.0), z(9.0), z(20.0))).style(look::bx(if on { Color::from_rgb8(0xf2, 0xee, 0xe8) } else { Pal::a(Color::WHITE, 0.04) }, z(20.0), Some((tn.line, 1.0)))), Some(m))
}

fn fmt_count(n: usize) -> String {
    if n >= 1000 { format!("{},{:03}", n / 1000, n % 1000) } else { n.to_string() }
}

/// The page's glow at the top in the colour of where you are.
fn with_glow<'a>(col: Color, body: E<'a, Msg>) -> E<'a, Msg> {
    let glow = container(Space::new()).width(Length::Fill).height(Length::Fixed(z(380.0))).style(look::grad(180.0, Pal::a(col, 0.16), Pal::a(col, 0.0), 0.0, None));
    stack![column![glow, Space::new().height(Length::Fill)], body].into()
}

// ------------------------------------------------------------------ the frame

pub fn frame<'a>(a: &'a App, body: E<'a, Msg>) -> E<'a, Msg> {
    let tn = tone(&a.p);
    let col = here_src(a).colour();
    let page = scrollable(container(body).padding(look::pad(z(20.0), z(56.0), z(40.0), z(56.0))).width(Length::Fill)).height(Length::Fill);
    let all = column![top_bar(a), page];
    container(with_glow(col, all.into())).width(Length::Fill).height(Length::Fill).style(look::bx(tn.page, 0.0, None)).into()
}

/// Where a page lives in the switcher.
pub fn here_src(a: &App) -> Src {
    match &a.page {
        Page::Flatpak | Page::FlatApp(_) => Src::Flat,
        Page::AppImage | Page::HubApp(_) => Src::Image,
        Page::Apps | Page::App(_) | Page::Tests | Page::BuiltIn => Src::Hearth,
        _ => Src::All,
    }
}

fn top_bar<'a>(a: &'a App) -> E<'a, Msg> {
    let p = a.p;
    let tn = tone(&p);
    let here = here_src(a);
    let mark = row![look::mark(z(44.0)), title2("Hearth Store", f(24.0), tn.text)].spacing(z(14.0)).align_y(iced::Center);
    let mut sw = Row::new().spacing(z(4.0)).align_y(iced::Center);
    for s in [Src::All, Src::Hearth, Src::Flat, Src::Image] {
        let on = s == here;
        let mut lab = Row::new().spacing(z(9.0)).align_y(iced::Center);
        if s != Src::All {
            lab = lab.push(container(Space::new()).width(Length::Fixed(z(10.0))).height(Length::Fixed(z(10.0))).style(look::bx(s.colour(), z(5.0), None)));
        }
        lab = lab.push(tm(s.word(), f(18.0), if on { tn.text } else { Pal::mix(tn.text, tn.muted, 0.35) }));
        let under = container(Space::new()).width(Length::Fill).height(Length::Fixed(2.0)).style(look::bx(if on { s.colour() } else { Color::TRANSPARENT }, 1.0, None));
        let item = container(column![container(lab).padding(look::pad(z(10.0), z(20.0), z(8.0), z(20.0))), under]).style(look::bx(if on { Pal::a(Color::WHITE, 0.07) } else { Color::TRANSPARENT }, z(10.0), None));
        sw = sw.push(click(item, Some(Msg::One(M::Src(s)))));
    }
    let switcher = container(sw).padding(z(6.0)).style(look::bx(Pal::a(Color::WHITE, 0.03), z(14.0), Some((tn.line, 1.0))));
    let field = text_input("Search every store at once", &a.one.find)
        .id(FIND_ID)
        .on_input(|s| Msg::One(M::Find(s)))
        .on_submit(Msg::One(M::FindGo))
        .size(f(17.0))
        .padding(0.0)
        .style(move |_t: &Theme, _s| text_input::Style { background: Background::Color(Color::TRANSPARENT), border: Border::default(), icon: tn.muted, placeholder: tn.muted, value: tn.text, selection: Pal::a(ORANGE, 0.35) });
    let key = container(t("Ctrl K", f(13.0), tn.muted)).padding(look::pad(1.0, z(8.0), 1.0, z(8.0))).style(look::bx(Color::TRANSPARENT, 4.0, Some((Pal::mix(tn.line, tn.text, 0.12), 1.0))));
    let search = container(row![ui::glyph(G::Search, tn.muted, z(16.0), 1.6), field.width(Length::Fill), key].spacing(z(12.0)).align_y(iced::Center))
        .padding(look::pad(z(13.0), z(18.0), z(13.0), z(18.0)))
        .width(Length::Fill)
        .style(look::bx(Pal::a(Color::WHITE, 0.04), z(12.0), Some((tn.line, 1.0))));
    let n = updates_count(a);
    let mut lib = Row::new().spacing(z(10.0)).align_y(iced::Center).push(ui::glyph(G::List, tn.text, z(18.0), 1.6)).push(tm("Library", f(18.0), tn.text));
    if n > 0 {
        lib = lib.push(container(tb(n.to_string(), f(13.0), INK)).center_x(Length::Fixed(z(26.0))).center_y(Length::Fixed(z(26.0))).style(look::bx(EMBER, z(13.0), None)));
    }
    let lib = click(container(lib).padding(look::pad(z(8.0), z(10.0), z(8.0), z(10.0))), Some(Msg::One(M::Library)));
    let gear = click(container(ui::glyph(G::Gear, tn.text, z(18.0), 1.6)).center_x(Length::Fixed(z(48.0))).center_y(Length::Fixed(z(48.0))), Some(Msg::Go(Page::Settings)));
    let wbtn = |g: G, m: Msg| -> E<'static, Msg> { click(container(ui::glyph(g, tn.muted, 10.0, 1.6)).center_x(Length::Fixed(z(48.0))).center_y(Length::Fixed(z(48.0))), Some(m)) };
    let drag = |e: E<'a, Msg>| -> E<'a, Msg> { mouse_area(e).on_press(Msg::Drag).on_double_click(Msg::Maximize).into() };
    container(
        row![
            drag(container(mark).padding(look::pad(0.0, z(18.0), 0.0, 0.0)).into()),
            switcher,
            gap(z(26.0), 1.0),
            search,
            gap(z(36.0), 1.0),
            lib,
            gap(z(30.0), 1.0),
            gear,
            gap(z(40.0), 1.0),
            wbtn(G::Minimize, Msg::Minimize),
            wbtn(G::Maximize, Msg::Maximize),
            wbtn(G::Close, Msg::Close),
        ]
        .align_y(iced::Center),
    )
    .padding(look::pad(z(16.0), z(30.0), z(16.0), z(30.0)))
    .width(Length::Fill)
    .into()
}

// ------------------------------------------------------------------ 1. Home

const SUGGEST: &[&str] = &["Minecraft", "Discord", "OBS Studio", "Heroic", "a 3D printer slicer"];

pub fn home(a: &App) -> E<'_, Msg> {
    let p = a.p;
    let tn = tone(&p);
    let head = column![
        title("What do you want on this PC?", f(80.0), tn.text),
        t("Hearth's own apps, every Flatpak on Flathub and the AppImages on AppImageHub, searched together. Get it with one button; every update comes back here.", f(21.0), tn.muted)
            .align_x(iced::alignment::Horizontal::Center)
            .width(Length::Fixed(z(980.0))),
    ]
    .spacing(z(22.0))
    .align_x(iced::Center);
    let field = text_input("Try a game launcher, a video editor, a browser…", &a.one.find)
        .id(BIG_FIND_ID)
        .on_input(|s| Msg::One(M::Find(s)))
        .on_submit(Msg::One(M::FindGo))
        .size(f(24.0))
        .padding(0.0)
        .style(move |_t: &Theme, _s| text_input::Style { background: Background::Color(Color::TRANSPARENT), border: Border::default(), icon: tn.muted, placeholder: tn.muted, value: tn.text, selection: Pal::a(ORANGE, 0.35) });
    let big = container(row![ui::glyph(G::Search, tn.muted, z(22.0), 1.8), field.width(Length::Fill), get_btn(EMBER, "Search", true, Some(Msg::One(M::FindGo)))].spacing(z(18.0)).align_y(iced::Center))
        .padding(look::pad(z(12.0), z(12.0), z(12.0), z(32.0)))
        .width(Length::Fixed(z(1024.0)))
        .style(look::bx(Pal::a(Color::WHITE, 0.05), z(24.0), Some((Pal::mix(tn.line, tn.text, 0.1), 1.0))));
    let mut sug = Row::new().spacing(z(10.0)).align_y(iced::Center).push(t("People here look for", f(16.0), tn.muted));
    for s in SUGGEST {
        let w = s.to_string();
        let c = container(t(*s, f(16.0), Pal::mix(tn.text, tn.muted, 0.2))).padding(look::pad(z(6.0), z(14.0), z(6.0), z(14.0))).style(look::bx(Pal::a(Color::WHITE, 0.05), z(16.0), None));
        sug = sug.push(click(c, Some(Msg::One(M::FindWord(w)))));
    }
    let lanes = row![lane_hearth(a), lane_flat(a), lane_hub(a)].spacing(z(26.0));
    column![gap(1.0, z(90.0)), head, gap(1.0, z(36.0)), big, gap(1.0, z(22.0)), sug, gap(1.0, z(150.0)), lanes].align_x(iced::Center).width(Length::Fill).into()
}

fn lane<'a>(a: &App, src: Src, count: String, line: &str, rows: Vec<E<'a, Msg>>) -> E<'a, Msg> {
    let tn = tone(&a.p);
    let c = src.colour();
    let badge = container(tb(src.word().chars().next().unwrap_or('?').to_string(), f(20.0), Color::WHITE)).center_x(Length::Fixed(z(44.0))).center_y(Length::Fixed(z(44.0))).style(look::bx(c, z(10.0), None));
    let head = row![badge, title(src.word(), f(36.0), tn.text), Space::new().width(Length::Fill), t(count, f(16.0), tn.muted)].spacing(z(16.0)).align_y(iced::Center);
    let mut col = Column::new().spacing(z(8.0)).push(head).push(t(line.to_string(), f(16.0), tn.muted)).push(gap(1.0, z(12.0)));
    if rows.is_empty() {
        col = col.push(t(if src == Src::Flat || src == Src::Image { "Looking it up…" } else { "Nothing here yet." }, f(15.0), tn.muted));
    }
    for r in rows {
        col = col.push(r);
    }
    container(col)
        .padding(z(28.0))
        .width(Length::FillPortion(1))
        .style(look::grad(160.0, Pal::a(c, 0.12), Pal::a(c, 0.03), z(20.0), Some((Pal::a(c, 0.35), 1.0))))
        .into()
}

fn lane_hearth(a: &App) -> E<'_, Msg> {
    let n = a.cat.apps.len();
    let picks: Vec<&hearth_store::catalog::Entry> = {
        let mut v: Vec<_> = a.cat.apps.iter().filter(|e| !e.test && e.part.is_none() && matches!(a.state(e), State::Ready(..))).collect();
        v.extend(a.cat.apps.iter().filter(|e| !e.test && e.part.is_none() && matches!(a.state(e), State::Get(_))));
        v.extend(a.cat.apps.iter().filter(|e| !e.test && e.part.is_none() && matches!(a.state(e), State::UpToDate(_))));
        v.into_iter().take(3).collect()
    };
    let rows = picks.into_iter().map(|e| {
        let ic = hearth_icon(e, z(56.0));
        app_row(a, ic, e.name.clone(), false, e.card.clone(), hearth_action(a, e), Msg::OpenApp(e.id.clone()), None, false)
    }).collect();
    lane(a, Src::Hearth, format!("{n} apps and parts"), "Made for Hearth by Dragongamer9. Fixes arrive the day they're made.", rows)
}

fn lane_flat(a: &App) -> E<'_, Msg> {
    let rows = a.one.flat_pop.iter().filter(|x| x.categories.iter().any(|c| c == "Game") || true).take(3).map(|x| {
        app_row(a, icon(a, &x.icon, &x.name, COBALT, z(56.0)), x.name.clone(), false, x.summary.clone(), flat_action(a, &x.id), Msg::One(M::OpenFlat(x.id.clone())), None, false)
    }).collect::<Vec<_>>();
    let rows = if rows.is_empty() && a.one.flat_tried { vec![offline_row(a, "Flathub couldn't be reached.")] } else { rows };
    lane(a, Src::Flat, "3,000+ on Flathub".into(), "Sandboxed apps from Flathub. They only reach what you allow.", rows)
}

fn lane_hub(a: &App) -> E<'_, Msg> {
    let picks = ["Kdenlive", "UltiMaker Cura", "LM Studio"];
    let mut list: Vec<&HubApp> = picks.iter().filter_map(|n| a.one.hub.iter().find(|x| x.name.eq_ignore_ascii_case(n))).collect();
    if list.len() < 3 {
        list.extend(a.one.hub.iter().filter(|x| !x.github.is_empty()).take(3 - list.len()));
    }
    let rows = list.into_iter().map(|x| app_row(a, icon(a, &x.icon, &x.name, JADE, z(56.0)), x.name.clone(), false, x.summary.clone(), hub_action(a, x), Msg::One(M::OpenHub(x.slug())), None, false)).collect::<Vec<_>>();
    let rows = if rows.is_empty() && a.one.hub_tried { vec![offline_row(a, "AppImageHub couldn't be reached.")] } else { rows };
    lane(a, Src::Image, "Searched online".into(), "One file straight from the people who make it. Runs without installing.", rows)
}

fn offline_row<'a>(a: &App, why: &str) -> E<'a, Msg> {
    let tn = tone(&a.p);
    row![t(why.to_string(), f(15.0), tn.muted), Space::new().width(Length::Fill), look::btn(&a.p, "Try again", look::B::Normal, false, false, Some(Msg::One(M::Load)))].align_y(iced::Center).into()
}

// ------------------------------------------------------------------ 2. Flatpak

fn flat_list(a: &App) -> Vec<&FlatApp> {
    let src: Vec<&FlatApp> = if a.one.flat_cat.is_empty() || a.one.flat_cat == "Everything" { a.one.flat_pop.iter().collect() } else { a.one.flat_cats.get(&a.one.flat_cat).map(|v| v.iter().collect()).unwrap_or_default() };
    let mut v: Vec<&FlatApp> = src.into_iter().filter(|x| !a.one.verified_only || x.verified).collect();
    if a.one.flat_sort == "Name" {
        v.sort_by_key(|x| x.name.to_lowercase());
    }
    v
}

pub fn flatpak(a: &App) -> E<'_, Msg> {
    let p = a.p;
    let tn = tone(&p);
    let sort = click(container(row![tb(if a.one.flat_sort == "Name" { "By name" } else { "Most installed" }, f(16.0), tn.text), t("▾", f(14.0), tn.text)].spacing(z(6.0))).padding(look::pad(z(9.0), z(16.0), z(9.0), z(16.0))).style(look::bx(Pal::a(Color::WHITE, 0.05), z(8.0), Some((tn.line, 1.0)))), Some(Msg::One(M::Sort)));
    let head = row![
        column![title("Flatpak", f(80.0), tn.text), t("Apps from Flathub, each in a sandbox that only reaches what you allow. They update here with everything else, and parts they share are downloaded once.", f(19.0), tn.muted).width(Length::Fixed(z(960.0)))].spacing(z(14.0)),
        Space::new().width(Length::Fill),
        row![blue_switch(a.one.verified_only, Msg::One(M::Verified(!a.one.verified_only))), t("Verified makers only", f(18.0), Pal::mix(tn.text, tn.muted, 0.3)), gap(z(18.0), 1.0), sort].spacing(z(14.0)).align_y(iced::Center),
    ]
    .align_y(iced::Bottom);
    let mut cats = Row::new().spacing(z(10.0));
    let cur = if a.one.flat_cat.is_empty() { "Everything" } else { a.one.flat_cat.as_str() };
    cats = cats.push(pill(&p, "Everything", (!a.one.flat_pop.is_empty()).then_some(a.one.flat_pop.len()), cur == "Everything", Msg::One(M::FlatCat("Everything".into()))));
    for (n, _) in fh::CATEGORIES {
        cats = cats.push(pill(&p, n, a.one.flat_cats.get(*n).map(|v| v.len()), cur == *n, Msg::One(M::FlatCat(n.to_string()))));
    }
    let list = flat_list(a);
    let body: E<Msg> = if list.is_empty() {
        if a.one.flat_tried && !a.one.flat_loading && (cur == "Everything" || a.one.flat_cats.contains_key(cur)) {
            column![t("Flathub couldn't be reached, or nothing matches.", f(18.0), tn.muted), look::btn(&p, "Try again", look::B::Normal, false, false, Some(Msg::One(M::Load)))].spacing(z(14.0)).into()
        } else {
            t("Looking it up on Flathub…", f(18.0), tn.muted).into()
        }
    } else {
        let pick = list[0];
        let rest: Vec<&FlatApp> = list.iter().skip(1).take(10).copied().collect();
        let mut grid = Column::new().spacing(z(18.0));
        for pair in rest.chunks(2) {
            let mut r = Row::new().spacing(z(18.0));
            for x in pair {
                r = r.push(container(app_row(a, icon(a, &x.icon, &x.name, COBALT, z(70.0)), x.name.clone(), x.verified, x.summary.clone(), flat_action(a, &x.id), Msg::One(M::OpenFlat(x.id.clone())), None, true)).width(Length::FillPortion(1)));
            }
            if pair.len() == 1 {
                r = r.push(Space::new().width(Length::FillPortion(1)));
            }
            grid = grid.push(r);
        }
        if list.len() > 11 {
            grid = grid.push(t(format!("And {} more: search for one at the top.", list.len() - 11), f(16.0), tn.muted));
        }
        row![container(pick_card(a, pick)).width(Length::FillPortion(11)), container(grid).width(Length::FillPortion(20))].spacing(z(22.0)).into()
    };
    column![head, gap(1.0, z(36.0)), cats, gap(1.0, z(26.0)), body].into()
}

fn blue_switch<'a>(on: bool, m: Msg) -> E<'a, Msg> {
    let k = z(22.0);
    let knob = container(Space::new()).width(Length::Fixed(k)).height(Length::Fixed(k)).style(look::bx(if on { Color::from_rgb8(0x14, 0x16, 0x1c) } else { Color::from_rgb8(0xe9, 0xeb, 0xef) }, k / 2.0, None));
    let inner: E<'a, Msg> = if on { row![Space::new().width(Length::Fill), knob].into() } else { row![knob, Space::new().width(Length::Fill)].into() };
    click(container(inner).padding(z(5.0)).width(Length::Fixed(z(56.0))).height(Length::Fixed(z(32.0))).style(look::bx(if on { COBALT } else { Color::from_rgb8(0x3a, 0x3f, 0x4a) }, z(16.0), None)), Some(m))
}

fn pick_card<'a>(a: &'a App, x: &'a FlatApp) -> E<'a, Msg> {
    let tn = tone(&a.p);
    let shots = a.one.flat_details.get(&x.id).map(|d| d.screenshots.clone()).unwrap_or_default();
    let mut pics = Row::new().spacing(z(14.0));
    for i in 0..2 {
        let cell: E<Msg> = match shots.get(i).and_then(|u| a.pics.get(u)) {
            Some(h) => image(h.clone()).width(Length::Fill).height(Length::Fixed(z(260.0))).content_fit(iced::ContentFit::Cover).into(),
            None => container(Space::new()).width(Length::Fill).height(Length::Fixed(z(260.0))).style(look::bx(Pal::a(Color::WHITE, 0.04), z(14.0), Some((tn.line, 1.0)))).into(),
        };
        pics = pics.push(container(cell).width(Length::FillPortion(1)));
    }
    let mut nm = Row::new().spacing(z(10.0)).align_y(iced::Center).push(title(x.name.clone(), f(44.0), tn.text));
    if x.verified {
        nm = nm.push(tick());
    }
    let size_line = format!("{}{}", if x.free { "Free and open source" } else { "Free" }, if x.categories.iter().any(|c| c == "Game") { ". Plays with a controller in Game Mode." } else { "." });
    let c = column![
        t("The pick this week", f(17.0), tn.muted),
        row![icon(a, &x.icon, &x.name, COBALT, z(114.0)), column![nm, t(x.summary.clone(), f(19.0), tn.muted)].spacing(z(10.0))].spacing(z(26.0)).align_y(iced::Center),
        pics,
        row![flat_action_big(a, &x.id), t(size_line, f(17.0), tn.muted)].spacing(z(18.0)).align_y(iced::Center),
    ]
    .spacing(z(28.0));
    click(container(c).padding(z(34.0)).width(Length::Fill).style(look::grad(160.0, Pal::a(COBALT, 0.14), Pal::a(COBALT, 0.03), z(20.0), Some((Pal::a(COBALT, 0.35), 1.0)))), Some(Msg::One(M::OpenFlat(x.id.clone()))))
}

fn flat_action_big<'a>(a: &App, id: &str) -> E<'a, Msg> {
    if a.one.work.keys().any(|k| k.contains(id)) || a.one.flat_have.iter().any(|h| h.id == id) {
        return flat_action(a, id);
    }
    get_btn(COBALT, "Get", true, Some(Msg::One(M::FlatGet(id.to_string()))))
}

// ------------------------------------------------------------------ 3. A Flatpak's page

fn back<'a>(a: &App, label: String) -> E<'a, Msg> {
    let tn = tone(&a.p);
    click(row![t("‹", f(22.0), tn.muted), t(label, f(18.0), tn.muted)].spacing(z(10.0)).align_y(iced::Center), Some(Msg::Back))
}

fn side_card<'a>(a: &App, inner: E<'a, Msg>) -> E<'a, Msg> {
    let tn = tone(&a.p);
    container(inner).padding(z(28.0)).width(Length::Fill).style(look::bx(Pal::a(Color::WHITE, 0.03), z(20.0), Some((tn.line, 1.0)))).into()
}

fn reach_glyph(what: &str) -> G {
    match what {
        "The internet" => G::Wifi,
        "Controllers and devices" => G::Pad,
        "Graphics card" => G::Display,
        "Sound and microphone" => G::Sound,
        _ => G::Folder,
    }
}

pub fn flat_app<'a>(a: &'a App, id: &'a str) -> E<'a, Msg> {
    let p = a.p;
    let tn = tone(&p);
    let x = all_flat(a).into_iter().find(|x| x.id == id).cloned().unwrap_or_else(|| FlatApp { id: id.to_string(), name: flat_name(a, id), ..Default::default() });
    let d = a.one.flat_details.get(id);
    let cat = x.categories.first().and_then(|c| fh::CATEGORIES.iter().find(|(_, fc)| fc.contains(&c.as_str())).map(|(n, _)| *n)).unwrap_or("Everything");
    let mut by = Row::new().spacing(z(8.0)).align_y(iced::Center);
    if !x.developer.is_empty() {
        by = by.push(t(format!("by {}", x.developer), f(19.0), tn.muted));
    }
    if x.verified {
        by = by.push(tick()).push(t("verified on Flathub", f(19.0), COBALT));
    }
    let mut chips = Row::new().spacing(z(10.0)).align_y(iced::Center).push(from_badge(Src::Flat));
    if x.free {
        chips = chips.push(look::chip(&p, "Free and open source", Chip::Built));
    } else if !x.license.is_empty() {
        chips = chips.push(look::chip(&p, x.license.clone(), Chip::Built));
    }
    if x.categories.iter().any(|c| c == "Game") {
        chips = chips.push(look::chip(&p, "Works with a controller", Chip::Built));
    }
    let head = row![icon(a, &x.icon, &x.name, COBALT, z(150.0)), column![title(x.name.clone(), f(64.0), tn.text), by, chips].spacing(z(12.0))].spacing(z(32.0)).align_y(iced::Center);
    let shots = d.map(|d| d.screenshots.clone()).unwrap_or_default();
    let mut pics = Row::new().spacing(z(16.0));
    for i in 0..3 {
        let cell: E<Msg> = match shots.get(i).and_then(|u| a.pics.get(u)) {
            Some(h) => image(h.clone()).width(Length::Fill).height(Length::Fixed(z(262.0))).content_fit(iced::ContentFit::Cover).into(),
            None => container(t(if d.is_some() && shots.len() <= i { "" } else { "…" }, f(14.0), tn.muted)).center_x(Length::Fill).center_y(Length::Fixed(z(262.0))).style(look::bx(Pal::a(Color::WHITE, 0.03), z(14.0), Some((tn.line, 1.0)))).into(),
        };
        pics = pics.push(container(cell).width(Length::FillPortion(1)));
    }
    let about = d.map(|d| d.description.clone()).filter(|s| !s.is_empty()).unwrap_or_else(|| if d.is_some() { x.summary.clone() } else { "Looking it up on Flathub…".into() });
    let mut left = column![head, gap(1.0, z(20.0)), pics, gap(1.0, z(14.0)), title2("About it", f(30.0), tn.text), t(about, f(19.0), Pal::mix(tn.text, tn.muted, 0.3))].spacing(z(14.0));
    // the same app as an AppImage, when AppImageHub has it
    if let Some(h) = a.one.hub.iter().find(|h| h.name.eq_ignore_ascii_case(&x.name) || (!h.github.is_empty() && x.name.to_lowercase().starts_with(&h.name.to_lowercase()))) {
        let ver = a.one.hub_new.get(&h.slug()).and_then(|p| p.as_ref()).map(|p| format!("Version {}, {}, not sandboxed", p.version, size_words(p.size))).unwrap_or_else(|| "One file, not sandboxed".into());
        left = left.push(gap(1.0, z(10.0))).push(
            container(row![icon(a, &h.icon, &h.name, JADE, z(50.0)), column![tm("Also comes as an AppImage", f(18.0), tn.text), t(ver, f(16.0), tn.muted)].width(Length::Fill), look::btn(&p, "See the AppImage", look::B::Normal, false, false, Some(Msg::One(M::OpenHub(h.slug()))))].spacing(z(18.0)).align_y(iced::Center))
                .padding(z(22.0))
                .style(look::bx(Pal::a(Color::WHITE, 0.03), z(16.0), Some((tn.line, 1.0)))),
        );
    }
    // Get, For me / For everyone on this PC
    let installed = a.one.flat_have.iter().find(|h| h.id == id);
    let scope = a.one.scope.unwrap_or(Scope::Me);
    let scope_word = if scope == Scope::Me { "For me" } else { "For everyone" };
    let get: E<Msg> = match installed {
        Some(h) => row![flat_action(a, id), look::btn(&p, "Open", look::B::Normal, false, false, Some(Msg::One(M::FlatOpen(id.to_string())))), look::btn(&p, "Remove", look::B::Danger, false, false, Some(Msg::One(M::FlatRemove(id.to_string()))))]
            .spacing(z(12.0))
            .align_y(iced::Center)
            .push(t(if h.installation == "system" { "For everyone on this PC" } else { "For you" }, f(15.0), tn.muted))
            .into(),
        None => {
            let menu = click(container(row![tb(scope_word, f(19.0), tn.text), t("▾", f(15.0), tn.text)].spacing(z(6.0))).padding(look::pad(z(14.0), z(20.0), z(14.0), z(20.0))).style(look::bx(Pal::a(Color::WHITE, 0.05), z(9.0), Some((tn.line, 1.0)))), Some(Msg::One(M::ScopeMenu)));
            row![flat_action_big(a, id), menu].spacing(z(12.0)).align_y(iced::Center).into()
        }
    };
    let mut get_col = column![get].spacing(z(14.0));
    if a.one.scope_open {
        let opt = |s: Scope, l: &str, sub: &str| -> E<'a, Msg> {
            click(container(column![tm(l.to_string(), f(17.0), tn.text), t(sub.to_string(), f(14.0), tn.muted)].spacing(2.0)).padding(z(12.0)).width(Length::Fill).style(look::bx(if scope == s { Pal::a(COBALT, 0.18) } else { Color::TRANSPARENT }, z(8.0), None)), Some(Msg::One(M::Scope(s))))
        };
        get_col = get_col.push(container(column![opt(Scope::Me, "For me", "Only your account; no password"), opt(Scope::Everyone, "For everyone on this PC", "Every account; asks for the admin password")].spacing(z(4.0))).padding(z(6.0)).style(look::bx(tn.card, z(10.0), Some((tn.line, 1.0)))));
    }
    if let Some(Err(e)) = a.one.done.get(&format!("flat:{id}")) {
        get_col = get_col.push(row![t(e.clone(), f(15.0), look::BAD).width(Length::Fill), look::btn(&p, "Try again", look::B::Normal, false, false, Some(Msg::One(M::FlatGet(id.to_string()))))].spacing(z(10.0)).align_y(iced::Center));
    }
    get_col = get_col.push(t(if installed.is_some() { "It updates here, in Library, with everything else.".to_string() } else { "The parts it shares with other apps are downloaded once, and only if they aren't on this PC already.".to_string() }, f(16.0), tn.muted));
    // what it can reach
    let reach = a.one.flat_reach.get(id).cloned().unwrap_or_default();
    let off = a.one.flat_off.get(id).cloned().unwrap_or_default();
    let mut rc = Column::new().spacing(0.0).push(title2("What it can reach", f(26.0), tn.text)).push(gap(1.0, z(10.0)));
    if reach.is_empty() {
        rc = rc.push(t(if a.one.flat_reach.contains_key(id) { "Flathub didn't say; it's sandboxed." } else { "Looking it up…" }, f(16.0), tn.muted));
    }
    for r in &reach {
        let taken = off.contains(&r.off);
        let allowed = r.allowed && !taken;
        let state: E<Msg> = if a.one.reach_edit && !r.off.is_empty() && installed.is_some() {
            blue_switch(allowed, Msg::One(M::Reach(id.to_string(), r.off.clone(), !allowed)))
        } else if r.what == "Sound and microphone" && allowed {
            look::chip(&p, "Asks", Chip::Plain)
        } else if allowed {
            look::chip(&p, "Allowed", Chip::Ok)
        } else {
            look::chip(&p, "No", Chip::Plain)
        };
        rc = rc.push(ui::hline(tn.line)).push(
            container(row![ui::glyph(reach_glyph(r.what), tn.muted, z(20.0), 1.6), column![tm(r.what, f(18.0), tn.text), t(r.why.clone(), f(15.0), tn.muted)].spacing(2.0).width(Length::Fill), state].spacing(z(18.0)).align_y(iced::Center))
                .padding(look::pad(z(12.0), 0.0, z(12.0), 0.0)),
        );
    }
    let change: E<Msg> = if installed.is_some() {
        look::btn(&p, if a.one.reach_edit { "Done" } else { "Change what it can reach" }, look::B::Normal, false, false, Some(Msg::One(M::ReachEdit)))
    } else {
        t("Once it's here you can change what it can reach.", f(15.0), tn.muted).into()
    };
    rc = rc.push(gap(1.0, z(14.0))).push(change);
    // facts
    let ver = d.map(|d| if d.released > 0 { format!("{}, {}", d.version, view::ago_pub(a, d.released as i64)) } else { d.version.clone() }).unwrap_or_default();
    let facts = column![
        look::kv(&p, "Version", if ver.is_empty() { "…".to_string() } else { ver }, None, false),
        look::kv(&p, "Updates", "Here, with your other apps", None, false),
        look::kv(&p, "Licence", if x.license.is_empty() { "—".to_string() } else { x.license.clone() }, None, false),
        look::kv(&p, "On Flathub", id.to_string(), None, true),
    ];
    let right = column![side_card(a, get_col.into()), side_card(a, rc.into()), side_card(a, facts.into())].spacing(z(22.0));
    column![back(a, format!("Flatpak, {cat}")), gap(1.0, z(14.0)), row![container(left).width(Length::FillPortion(17)), container(right).width(Length::FillPortion(7))].spacing(z(34.0))].into()
}

pub fn size_words(n: u64) -> String {
    match n {
        0 => "size unknown".into(),
        n if n >= 1_000_000_000 => format!("{:.1} GB", n as f64 / 1e9),
        n => format!("{} MB", (n as f64 / 1e6).round().max(1.0) as u64),
    }
}

// ------------------------------------------------------------------ 4. AppImage

fn hub_filtered(a: &App) -> Vec<&HubApp> {
    let found = hub::search(&a.one.hub, &a.one.hub_q);
    match a.one.hub_filter.as_str() {
        "github" => found.into_iter().filter(|x| !x.github.is_empty()).collect(),
        "site" => found.into_iter().filter(|x| x.github.is_empty()).collect(),
        _ => found,
    }
}

pub fn appimage(a: &App) -> E<'_, Msg> {
    let p = a.p;
    let tn = tone(&p);
    let head = column![
        title("AppImage", f(80.0), tn.text),
        t("One file that runs without installing, searched online on AppImageHub. Each is checked against what its maker published, saved in your Applications folder, and added to your apps and Game Mode.", f(19.0), tn.muted).width(Length::Fixed(z(1100.0))),
    ]
    .spacing(z(14.0));
    let field = text_input("Search AppImageHub", &a.one.hub_q)
        .id(HUB_FIND_ID)
        .on_input(|s| Msg::One(M::HubQuery(s)))
        .size(f(22.0))
        .padding(0.0)
        .style(move |_t: &Theme, _s| text_input::Style { background: Background::Color(Color::TRANSPARENT), border: Border::default(), icon: tn.muted, placeholder: tn.muted, value: tn.text, selection: Pal::a(JADE, 0.35) });
    let all = hub::search(&a.one.hub, &a.one.hub_q);
    let found_words = if a.one.hub_loading && a.one.hub.is_empty() { "Getting AppImageHub's list…".to_string() } else { format!("{} found online", all.len()) };
    let bx = container(row![ui::glyph(G::Search, JADE, z(20.0), 1.8), field.width(Length::Fill), t(found_words, f(16.0), tn.muted)].spacing(z(16.0)).align_y(iced::Center))
        .padding(look::pad(z(20.0), z(26.0), z(20.0), z(26.0)))
        .style(look::bx(Pal::a(JADE, 0.06), z(16.0), Some((Pal::a(JADE, 0.45), 1.0))));
    let gh = all.iter().filter(|x| !x.github.is_empty()).count();
    let filters = row![
        pill(&p, "All", Some(all.len()), a.one.hub_filter.is_empty(), Msg::One(M::HubFilter(String::new()))),
        pill(&p, "Hearth checks for updates", Some(gh), a.one.hub_filter == "github", Msg::One(M::HubFilter("github".into()))),
        pill(&p, "From the maker's website", Some(all.len() - gh), a.one.hub_filter == "site", Msg::One(M::HubFilter("site".into()))),
    ]
    .spacing(z(10.0));
    let list = hub_filtered(a);
    let mut rows = Column::new().spacing(z(12.0));
    if list.is_empty() {
        rows = rows.push(if a.one.hub_tried && a.one.hub.is_empty() {
            offline_row(a, "AppImageHub couldn't be reached.")
        } else {
            t(if a.one.hub.is_empty() { "Getting the list…" } else { "Nothing matches. Try other words." }, f(17.0), tn.muted).into()
        });
    }
    for x in list.iter().take(30) {
        let how = if x.github.is_empty() { "From its website".to_string() } else { "Hearth checks for updates".to_string() };
        let maker = x.authors.first().cloned().unwrap_or_default();
        let line = [maker, x.summary.clone()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
        let end = row![t(how, f(14.0), tn.muted), hub_action(a, x)].spacing(z(16.0)).align_y(iced::Center);
        rows = rows.push(app_row(a, icon(a, &x.icon, &x.name, JADE, z(56.0)), x.name.clone(), false, line, end.into(), Msg::One(M::OpenHub(x.slug())), None, false));
    }
    // the ones that are Flatpaks too
    let both: Vec<&FlatApp> = list.iter().take(30).filter_map(|h| a.one.flat_pop.iter().find(|f| f.name.eq_ignore_ascii_case(&h.name))).take(3).collect();
    let mut side = Column::new().spacing(z(18.0));
    if !both.is_empty() {
        let names = both.iter().map(|f| f.name.clone()).collect::<Vec<_>>().join(", ");
        side = side.push(side_card(a, column![tm(format!("{names} {} Flatpaks too", if both.len() == 1 { "is" } else { "are" }), f(18.0), tn.text), t("A Flatpak runs in a sandbox and only reaches what you allow.", f(15.0), tn.muted), look::btn(&p, "Show the Flatpaks", look::B::Normal, false, false, Some(Msg::One(M::FindWord(a.one.hub_q.clone()))))].spacing(z(10.0)).into()));
    }
    side = side.push(side_card(a, column![
        title2("Before you get one", f(24.0), tn.text),
        t("• It isn't sandboxed: it can reach what you can.", f(16.0), tn.muted),
        t("• It's checked against what its maker published (their checksum) before it's saved.", f(16.0), tn.muted),
        t("• It comes straight from its maker; Hearth doesn't change it.", f(16.0), tn.muted),
    ].spacing(z(10.0)).into()));
    column![head, gap(1.0, z(26.0)), bx, gap(1.0, z(18.0)), filters, gap(1.0, z(22.0)), row![container(rows).width(Length::FillPortion(17)), container(side).width(Length::FillPortion(7))].spacing(z(30.0))].into()
}

// ------------------------------------------------------------------ 5. An AppImage's page

pub fn hub_app<'a>(a: &'a App, slug: &'a str) -> E<'a, Msg> {
    let p = a.p;
    let tn = tone(&p);
    let Some(x) = a.one.hub.iter().find(|x| x.slug() == slug) else {
        return column![back(a, "Back to the results".into()), t("That AppImage isn't in AppImageHub's list any more.", f(18.0), tn.muted)].spacing(z(20.0)).into();
    };
    let pick = a.one.hub_new.get(slug);
    let how = if x.github.is_empty() { "From its website" } else { "Hearth checks for updates" };
    let mut chips = Row::new().spacing(z(10.0)).align_y(iced::Center).push(from_badge(Src::Image));
    if !x.license.is_empty() {
        chips = chips.push(look::chip(&p, x.license.clone(), Chip::Built));
    }
    chips = chips.push(look::chip(&p, how, Chip::Built));
    let maker = x.authors.first().map(|m| format!("by {m}")).unwrap_or_default();
    let head = row![icon(a, &x.icon, &x.name, JADE, z(150.0)), column![title(x.name.clone(), f(64.0), tn.text), t(maker, f(19.0), tn.muted), chips].spacing(z(12.0))].spacing(z(32.0)).align_y(iced::Center);
    let flat = a.one.flat_pop.iter().chain(a.one.flat_found.iter()).find(|f| f.name.eq_ignore_ascii_case(&x.name));
    let mut warn = Row::new().spacing(z(16.0)).align_y(iced::Center).push(t("⚠", f(20.0), look::WARN)).push(column![tm("Not sandboxed", f(18.0), tn.text), t("An AppImage can reach everything you can.", f(15.0), tn.muted)].width(Length::Fill));
    if let Some(fl) = flat {
        warn = warn.push(look::btn(&p, "Get the Flatpak instead", look::B::Normal, false, false, Some(Msg::One(M::OpenFlat(fl.id.clone())))));
    }
    let mut pics = Row::new().spacing(z(16.0));
    for i in 0..3 {
        let cell: E<Msg> = match x.screenshots.get(i).and_then(|u| a.pics.get(u)) {
            Some(h) => image(h.clone()).width(Length::Fill).height(Length::Fixed(z(262.0))).content_fit(iced::ContentFit::Cover).into(),
            None => container(Space::new()).width(Length::Fill).height(Length::Fixed(z(262.0))).style(look::bx(Pal::a(Color::WHITE, 0.03), z(14.0), Some((tn.line, 1.0)))).into(),
        };
        pics = pics.push(container(cell).width(Length::FillPortion(1)));
    }
    let left = column![
        head,
        container(warn).padding(z(20.0)).style(look::bx(Pal::a(look::WARN, 0.06), z(14.0), Some((Pal::a(look::WARN, 0.35), 1.0)))),
        pics,
        title2("About it", f(30.0), tn.text),
        t(if x.summary.is_empty() { "AppImageHub has no description for it.".to_string() } else { x.summary.clone() }, f(19.0), Pal::mix(tn.text, tn.muted, 0.3)),
    ]
    .spacing(z(22.0));
    let key = format!("hub:{slug}");
    let have = a.one.hub_have.iter().find(|(s, _)| s == slug);
    let get: E<Msg> = if let Some(w) = a.one.work.get(&key) {
        working(&p, w)
    } else if !x.github.is_empty() {
        match pick {
            None => t("Looking up its newest version…", f(17.0), tn.muted).into(),
            Some(None) => column![t("Its maker hasn't published an AppImage for this PC.", f(16.0), tn.muted), look::btn(&p, "Open its page", look::B::Normal, false, false, Some(Msg::One(M::OpenUrl(format!("https://github.com/{}/releases", x.github)))))].spacing(z(10.0)).into(),
            Some(Some(pk)) => {
                let up = have.map(|(_, v)| v != &pk.version).unwrap_or(false);
                let btn: E<Msg> = match (have, up) {
                    (Some(_), false) => row![installed_chip(&p), look::btn(&p, "Remove", look::B::Danger, false, false, Some(Msg::One(M::HubRemove(slug.to_string()))))].spacing(z(12.0)).align_y(iced::Center).into(),
                    (Some(_), true) => upd_btn(Some(Msg::One(M::HubGet(slug.to_string())))),
                    _ => get_btn(JADE, "Get", true, Some(Msg::One(M::HubGet(slug.to_string())))),
                };
                row![btn, t(format!("{}, nothing else to install.", size_words(pk.size)), f(16.0), tn.muted)].spacing(z(16.0)).align_y(iced::Center).into()
            }
        }
    } else {
        column![t("It's downloaded from its maker's website.", f(16.0), tn.muted), get_btn(JADE, "Open its website", false, Some(Msg::One(M::OpenUrl(x.download.clone()))))].spacing(z(10.0)).into()
    };
    let mut gc = column![get].spacing(z(12.0));
    if let Some(Err(e)) = a.one.done.get(&key) {
        gc = gc.push(row![t(e.clone(), f(15.0), look::BAD).width(Length::Fill), look::btn(&p, "Try again", look::B::Normal, false, false, Some(Msg::One(M::HubGet(slug.to_string()))))].spacing(z(10.0)).align_y(iced::Center));
    }
    // what happens when you get it: each step ticked as it happens
    let done = matches!(a.one.done.get(&key), Some(Ok(_))) || have.is_some();
    let going = a.one.work.contains_key(&key);
    let step = |n: u8, l: &str| -> E<'a, Msg> {
        let (c, g) = if done { (OK_GREEN, "✓") } else if going && n == 1 { (JADE, "•") } else { (tn.muted, "○") };
        row![t(g, f(17.0), c), t(l.to_string(), f(16.0), if done { tn.text } else { tn.muted })].spacing(z(12.0)).into()
    };
    let steps = column![
        title2("What happens when you get it", f(22.0), tn.text),
        step(1, "Downloaded from its maker"),
        step(2, "Checked against its maker's checksum"),
        step(3, "Saved in your Applications folder"),
        step(4, "Added to your apps, the menu and Game Mode"),
    ]
    .spacing(z(12.0));
    let ver = pick.and_then(|p| p.as_ref()).map(|p| p.version.clone()).unwrap_or_else(|| "—".into());
    let facts = column![
        look::kv(&p, "Version", ver, None, false),
        look::kv(&p, "Updates", if x.github.is_empty() { "From its website" } else { "In Library, with everything else" }, None, false),
        look::kv(&p, "Removing it", "The file goes; your projects stay", None, false),
        look::kv(&p, "Listed at", "appimage.github.io", None, true),
    ];
    let right = column![side_card(a, gc.into()), side_card(a, steps.into()), side_card(a, facts.into())].spacing(z(22.0));
    column![back(a, "Back to the results".into()), gap(1.0, z(14.0)), row![container(left).width(Length::FillPortion(17)), container(right).width(Length::FillPortion(7))].spacing(z(34.0))].into()
}

// ------------------------------------------------------------------ 6. One search, three stores

pub fn find<'a>(a: &'a App, word: &'a str) -> E<'a, Msg> {
    let p = a.p;
    let tn = tone(&p);
    let w = word.to_lowercase();
    let hearth: Vec<&hearth_store::catalog::Entry> = a.cat.apps.iter().filter(|e| !e.test && (e.name.to_lowercase().contains(&w) || e.card.to_lowercase().contains(&w) || e.id.contains(&w))).collect();
    let flat: Vec<&FlatApp> = a.one.flat_found.iter().collect();
    let hubs: Vec<&HubApp> = hub::search(&a.one.hub, word).into_iter().take(20).collect();
    let total = hearth.len() + flat.len() + hubs.len();
    let head = column![title(format!("“{word}”"), f(64.0), tn.text), t(format!("{total} across the three stores"), f(19.0), tn.muted)].spacing(z(10.0));
    let f_ = a.one.find_filter.as_str();
    let filters = row![
        pill(&p, "All", Some(total), f_.is_empty(), Msg::One(M::FindFilter(String::new()))),
        pill(&p, "Hearth", Some(hearth.len()), f_ == "hearth", Msg::One(M::FindFilter("hearth".into()))),
        pill(&p, "Flatpak", Some(flat.len()), f_ == "flat", Msg::One(M::FindFilter("flat".into()))),
        pill(&p, "AppImage", Some(hubs.len()), f_ == "hub", Msg::One(M::FindFilter("hub".into()))),
    ]
    .spacing(z(10.0));
    // best match: the Flatpak first when it comes both ways
    let best: Option<E<Msg>> = flat.first().map(|fl| {
        let twin = hubs.iter().find(|h| h.name.eq_ignore_ascii_case(&fl.name)).copied();
        let why = if twin.is_some() { "It comes both ways; the Flatpak is first because it's sandboxed and updates with everything else." } else { "The closest match on Flathub." };
        let mut btns = Row::new().spacing(z(12.0)).push(get_btn(COBALT, "Get the Flatpak", false, Some(Msg::One(M::OpenFlat(fl.id.clone())))));
        if let Some(h) = twin {
            btns = btns.push(get_btn(JADE, "Get the AppImage", false, Some(Msg::One(M::OpenHub(h.slug())))));
        }
        container(row![icon(a, &fl.icon, &fl.name, COBALT, z(96.0)), column![t("Best match", f(16.0), tn.muted), title(fl.name.clone(), f(40.0), tn.text), t(fl.summary.clone(), f(17.0), tn.muted), t(why, f(15.0), tn.muted), btns].spacing(z(8.0))].spacing(z(26.0)).align_y(iced::Center))
            .padding(z(28.0))
            .width(Length::Fill)
            .style(look::grad(160.0, Pal::a(COBALT, 0.12), Pal::a(COBALT, 0.02), z(20.0), Some((Pal::a(COBALT, 0.35), 1.0))))
            .into()
    });
    let colm = |src: Src, n: usize, items: Vec<E<'a, Msg>>, none: &str| -> E<'a, Msg> {
        let mut c = Column::new().spacing(z(12.0)).push(row![from_badge(src), Space::new().width(Length::Fill), t(n.to_string(), f(15.0), tn.muted)].align_y(iced::Center));
        if items.is_empty() {
            c = c.push(t(none.to_string(), f(16.0), tn.muted));
        }
        for i in items {
            c = c.push(i);
        }
        container(c).width(Length::FillPortion(1)).into()
    };
    let hs: Vec<E<Msg>> = hearth.iter().take(8).map(|e| app_row(a, hearth_icon(e, z(48.0)), e.name.clone(), false, e.card.clone(), hearth_action(a, e), Msg::OpenApp(e.id.clone()), None, false)).collect();
    let fs: Vec<E<Msg>> = flat.iter().take(8).map(|x| app_row(a, icon(a, &x.icon, &x.name, COBALT, z(48.0)), x.name.clone(), x.verified, x.summary.clone(), flat_action(a, &x.id), Msg::One(M::OpenFlat(x.id.clone())), None, false)).collect();
    let is: Vec<E<Msg>> = hubs.iter().take(8).map(|x| app_row(a, icon(a, &x.icon, &x.name, JADE, z(48.0)), x.name.clone(), false, x.summary.clone(), hub_action(a, x), Msg::One(M::OpenHub(x.slug())), None, false)).collect();
    let cols: E<Msg> = match f_ {
        "hearth" => colm(Src::Hearth, hearth.len(), hs, "Nothing else from Hearth matches"),
        "flat" => colm(Src::Flat, flat.len(), fs, "Nothing on Flathub matches"),
        "hub" => colm(Src::Image, hubs.len(), is, "Nothing on AppImageHub matches"),
        _ => row![colm(Src::Hearth, hearth.len(), hs, "Nothing else from Hearth matches"), colm(Src::Flat, flat.len(), fs, "Looking on Flathub…"), colm(Src::Image, hubs.len(), is, "Nothing on AppImageHub matches")].spacing(z(24.0)).into(),
    };
    let mut c = column![head, gap(1.0, z(8.0)), filters].spacing(z(18.0));
    if let Some(b) = best {
        if f_.is_empty() {
            c = c.push(b);
        }
    }
    c.push(cols).into()
}


// ------------------------------------------------------------------ 7. Library

pub fn library<'a>(a: &'a App) -> E<'a, Msg> {
    let p = a.p;
    let tn = tone(&p);
    let hearth_ups = a.ready();
    let parts = a.part_offers();
    let flat_apps: Vec<&fh::Update> = a.one.flat_ups.iter().filter(|u| !u.shared).collect();
    let flat_shared: Vec<&fh::Update> = a.one.flat_ups.iter().filter(|u| u.shared).collect();
    let hub_ups = hub_updates(a);
    let n_up = hearth_ups.len() + parts.len() + a.one.flat_ups.len() + hub_ups.len();
    let n_apps = a.inst.len() + a.one.flat_have.len() + a.one.hub_have.len();
    let checked = if a.one.last_check > 0 { format!("checked {}", view::ago_pub(a, a.one.last_check)) } else { "not checked yet".into() };
    let head = row![
        column![title("Library", f(72.0), tn.text), t(format!("{n_apps} apps, {n_up} updates, {checked}."), f(19.0), tn.muted)].spacing(z(10.0)),
        Space::new().width(Length::Fill),
        look::btn(&p, "Check now", look::B::Normal, false, false, Some(Msg::One(M::CheckNow))),
        gap(z(12.0), 1.0),
        get_btn(EMBER, &format!("Update all {n_up}"), false, (n_up > 0).then_some(Msg::One(M::UpdateEverything))),
    ]
    .align_y(iced::Center);
    let lf = a.one.lib_filter.as_str();
    let filters = row![
        pill(&p, "Updates", Some(n_up), lf.is_empty(), Msg::One(M::LibFilter(String::new()))),
        pill(&p, "Everything", Some(n_apps), lf == "all", Msg::One(M::LibFilter("all".into()))),
        pill(&p, "Hearth", Some(a.inst.len()), lf == "hearth", Msg::One(M::LibFilter("hearth".into()))),
        pill(&p, "Flatpak", Some(a.one.flat_have.len()), lf == "flat", Msg::One(M::LibFilter("flat".into()))),
        pill(&p, "AppImage", Some(a.one.hub_have.len()), lf == "hub", Msg::One(M::LibFilter("hub".into()))),
    ]
    .spacing(z(10.0));
    let mut rows = Column::new().spacing(z(10.0));
    let line = |src: Src, name: String, what: String, end: E<'a, Msg>| -> E<'a, Msg> {
        container(row![container(Space::new()).width(Length::Fixed(z(4.0))).height(Length::Fixed(z(40.0))).style(look::bx(src.colour(), 2.0, None)), column![tm(name, f(18.0), tn.text), t(what, f(15.0), tn.muted)].spacing(2.0).width(Length::Fill), from_badge(src), end].spacing(z(18.0)).align_y(iced::Center))
            .padding(look::pad(z(14.0), z(20.0), z(14.0), z(16.0)))
            .style(look::bx(tn.card, z(12.0), Some((tn.line, 1.0))))
            .into()
    };
    if lf.is_empty() {
        for (e, i, r) in &hearth_ups {
            let st = a.state(e);
            rows = rows.push(line(Src::Hearth, e.name.clone(), format!("{} → {}", short(&i.version), short(&r.version)), upd_btn(view::primary(e, &st))));
        }
        for (e, part) in &parts {
            rows = rows.push(line(Src::Hearth, e.name.clone(), format!("Hearth part, {}", part.version), upd_btn(Some(Msg::PartUpdate(e.id.clone())))));
        }
        for u in &flat_apps {
            let end = flat_action(a, &u.id);
            rows = rows.push(line(Src::Flat, flat_name(a, &u.id), format!("to {}{}", if u.version.is_empty() { "the newest" } else { u.version.as_str() }, if u.size.is_empty() { String::new() } else { format!(", {}", u.size) }), end));
        }
        if !flat_shared.is_empty() {
            let size: Vec<String> = flat_shared.iter().map(|u| u.size.clone()).filter(|s| !s.is_empty()).collect();
            rows = rows.push(line(Src::Flat, format!("Flatpak shared platforms ({})", flat_shared.len()), format!("Shared by your Flatpaks{}", if size.is_empty() { String::new() } else { format!(": {}", size.join(" + ")) }), upd_btn(Some(Msg::One(M::FlatUpdate(None))))));
        }
        for (slug, v) in &hub_ups {
            let name = a.one.hub.iter().find(|x| &x.slug() == slug).map(|x| x.name.clone()).unwrap_or_else(|| slug.clone());
            let old = a.one.hub_have.iter().find(|(s, _)| s == slug).map(|(_, v)| v.clone()).unwrap_or_default();
            rows = rows.push(line(Src::Image, name, format!("{old} → {v}"), upd_btn(Some(Msg::One(M::HubGet(slug.clone()))))));
        }
        if n_up == 0 {
            rows = rows.push(t("Everything's up to date.", f(18.0), tn.muted));
        }
    } else {
        if lf == "all" || lf == "hearth" {
            for e in a.cat.apps.iter().filter(|e| a.inst.contains_key(&e.id)) {
                let v = a.inst.get(&e.id).map(|i| short(&i.version)).unwrap_or_default();
                rows = rows.push(line(Src::Hearth, e.name.clone(), v, hearth_action(a, e)));
            }
        }
        if lf == "all" || lf == "flat" {
            for h in &a.one.flat_have {
                let end: E<Msg> = row![flat_action(a, &h.id), look::btn(&p, "Remove", look::B::Normal, false, false, Some(Msg::One(M::FlatRemove(h.id.clone()))))].spacing(z(10.0)).align_y(iced::Center).into();
                rows = rows.push(line(Src::Flat, if h.name.is_empty() { h.id.clone() } else { h.name.clone() }, format!("{}{}{}", h.version, if h.installation == "system" { ", for everyone" } else { ", for you" }, if h.size.is_empty() { String::new() } else { format!(", {}", h.size) }), end));
            }
        }
        if lf == "all" || lf == "hub" {
            for (slug, v) in &a.one.hub_have {
                let name = a.one.hub.iter().find(|x| &x.slug() == slug).map(|x| x.name.clone()).unwrap_or_else(|| slug.clone());
                let end: E<Msg> = look::btn(&p, "Remove", look::B::Normal, false, false, Some(Msg::One(M::HubRemove(slug.clone()))));
                rows = rows.push(line(Src::Image, name, format!("{v}, in ~/Applications"), end));
            }
        }
    }
    // what's updating now
    let mut side = Column::new().spacing(z(18.0));
    if !a.one.work.is_empty() || a.job.is_some() {
        let mut c = Column::new().spacing(z(12.0)).push(title2("Updating now", f(22.0), tn.text));
        for w in a.one.work.values().filter(|w| !w.label.is_empty()) {
            c = c.push(row![t(w.label.clone(), f(16.0), tn.text).width(Length::Fill), working(&p, w)].align_y(iced::Center));
        }
        if let Some(j) = &a.job {
            c = c.push(row![t(a.entry(&j.id).map(|e| e.name.clone()).unwrap_or_else(|| j.id.clone()), f(16.0), tn.text).width(Length::Fill), look::btn(&p, "Pause", look::B::Normal, false, false, Some(Msg::Cancel))].align_y(iced::Center));
        }
        side = side.push(side_card(a, c.into()));
    }
    // space per store
    let flat_bytes: f64 = a.one.flat_have.iter().map(|h| parse_size(&h.size)).sum();
    let hub_bytes: f64 = a.one.hub_have.iter().map(|(s, _)| std::fs::metadata(hub::file_for(s)).map(|m| m.len() as f64).unwrap_or(0.0)).sum();
    let hearth_bytes: f64 = a.inst.values().map(|i| i.size as f64).sum();
    let total = (flat_bytes + hub_bytes + hearth_bytes).max(1.0);
    let seg = |c: Color, v: f64| -> E<'a, Msg> { container(Space::new()).width(Length::FillPortion(((v / total) * 1000.0).round().max(1.0) as u16)).height(Length::Fixed(z(12.0))).style(look::bx(c, 3.0, None)).into() };
    let bar = row![seg(EMBER, hearth_bytes), seg(COBALT, flat_bytes), seg(JADE, hub_bytes)].spacing(2.0);
    let gb = |v: f64| if v >= 1e9 { format!("{:.1} GB", v / 1e9) } else { format!("{} MB", (v / 1e6).round() as u64) };
    side = side.push(side_card(a, column![
        title2("Space used", f(22.0), tn.text),
        bar,
        row![from_badge(Src::Hearth), Space::new().width(Length::Fill), t(gb(hearth_bytes), f(15.0), tn.muted)].align_y(iced::Center),
        row![from_badge(Src::Flat), Space::new().width(Length::Fill), t(gb(flat_bytes), f(15.0), tn.muted)].align_y(iced::Center),
        row![from_badge(Src::Image), Space::new().width(Length::Fill), t(gb(hub_bytes), f(15.0), tn.muted)].align_y(iced::Center),
        look::btn(&p, "Free unused shared parts", look::B::Normal, false, false, Some(Msg::One(M::Unused))),
    ].spacing(z(12.0)).into()));
    side = side.push(side_card(a, t("Flatpaks and AppImages you had before are listed here too, with their updates. Nothing was moved.", f(15.0), tn.muted).into()));
    column![head, gap(1.0, z(26.0)), filters, gap(1.0, z(22.0)), row![container(rows).width(Length::FillPortion(17)), container(side).width(Length::FillPortion(7))].spacing(z(30.0))].into()
}


fn short(v: &str) -> String {
    v.trim_start_matches('v').to_string()
}

/// flatpak's sizes ("420.3 MB", "1.2 GB", "64 kB") as bytes.
pub fn parse_size(s: &str) -> f64 {
    let mut it = s.split_whitespace();
    let n: f64 = it.next().and_then(|x| x.replace(',', "").parse().ok()).unwrap_or(0.0);
    match it.next().unwrap_or("").to_lowercase().as_str() {
        "kb" => n * 1e3,
        "mb" => n * 1e6,
        "gb" => n * 1e9,
        "bytes" | "b" => n,
        _ => 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_and_sizes() {
        assert_eq!(initials("Heroic Games Launcher"), "He");
        assert_eq!(initials("RetroArch"), "RA");
        assert_eq!(initials("OBS Studio"), "OB");
        assert_eq!(parse_size("420.5 MB"), 420.5e6);
        assert_eq!(parse_size("1.2 GB"), 1.2e9);
        assert_eq!(size_words(46_000_000), "46 MB");
        assert_eq!(fmt_count(3104), "3,104");
    }

    #[test]
    fn flatpaks_errors_are_plain() {
        assert!(plain_error("error: Not authorized").contains("admin password"));
        assert!(plain_error("Could not resolve host: dl.flathub.org").contains("couldn't reach Flathub"));
    }
}
