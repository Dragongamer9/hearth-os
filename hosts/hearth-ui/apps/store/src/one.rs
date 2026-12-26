//! The Hearth Store as the only store on the PC (the owner, Dec 3, 2026: "i want to make our Store the only store on the
//! PC, meaning i want Flatpacks in our store under a Flatpack section and i want an Appimage section as well that seaches
//! the online app image store", then "I like it lets do it"). Mockups docs/mockups/hearth-store-one-store/store-1..9,
//! checklist docs/mockups/checklists/hearth-store-one-store.md.
//!
//! The look: colour by where an app comes from (Hearth ember, Flatpak cobalt, AppImage jade), the page's glow in the
//! colour of where you are, icons on a soft glow, Get in the source's colour, titles in Bricolage Grotesque (bundled,
//! SIL OFL: fonts/). The workings are the library's (hearth_store::flathub, hearth_store::appimagehub); this is the window.

use crate::look::{self, click, tone, z, f, Chip, E, accent, INK};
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

pub const EMBER: Color = look::STORE_ORANGE; // #ff7a2f (the Hearth source's own colour; its buttons take the room's: look::accent)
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
    /// The command doing it now (Pause stops it; Update carries on from what's downloaded).
    pub pid: Arc<Mutex<Option<u32>>>,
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
    /// flatpak is on this PC but didn't answer when asked what's installed: the Store can't tell which Flatpaks are
    /// here, and says so (red flag 18), instead of showing them all as Get.
    pub flat_unknown: bool,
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
    /// Store settings' one-store part (prefs::Sources), read when the Store opens and after each change.
    pub prefs: hearth_store::prefs::Sources,
    /// An AppImage file opened in the Store (--open): offered a place in the Applications folder.
    pub local: Option<std::path::PathBuf>,
    /// An AppImage whose maker published no checksum, waiting for "Get it anyway" (Ask before running one that isn't
    /// signed: asked before it's ever got, so before it can run).
    pub ask: Option<String>,
    /// What happened with Game Mode for each AppImage got here ("In Game Mode", "…the next time Steam is closed").
    pub game_mode: BTreeMap<String, String>,
    /// Work paused (Library's Pause): said as paused, not as failed.
    pub paused: BTreeSet<String>,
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
    /// What flatpak says is installed (None: it didn't answer) and what's waiting to update.
    FlatHave(Option<Vec<fh::Installed>>, Vec<fh::Update>),
    Scope(Scope),
    ScopeMenu,
    FlatGet(String),
    FlatGetTest(String),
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
    HubGetTest(String),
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
    SetSource(&'static str, serde_json::Value),
    CheckEvery,
    HubDir,
    HubDirPicked(Option<std::path::PathBuf>),
    Open(String),
    LocalKeep,
    LocalNo,
    HubGetAnyway(String),
    Hourly,
    Pause(String),
}

fn go(a: &mut App, p: Page) {
    if a.page != p {
        let old = std::mem::replace(&mut a.page, p);
        a.trail.push(old);
    }
}

/// Everything this window looks at, in the background: Flathub's popular list, AppImageHub's list, what's installed.
pub fn start(a: &App) -> Task<Msg> {
    let mut t = vec![have()];
    // a source turned off in Store settings isn't looked up at all
    if a.one.prefs.flathub {
        t.push(Task::perform(hearth_store::net::off(fh::popular), |r| Msg::One(M::FlatPopular(r.unwrap_or_default()))));
    }
    if a.one.prefs.appimagehub {
        t.push(Task::perform(hearth_store::net::off(hub::load), |r| Msg::One(M::HubLoaded(r.unwrap_or_default()))));
    }
    Task::batch(t)
}

fn have() -> Task<Msg> {
    Task::batch([
        Task::perform(hearth_store::net::off(|| (fh::installed_checked(), fh::updates())), |r| {
            let (i, u) = r.unwrap_or((None, Vec::new()));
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
    let pid = Arc::new(Mutex::new(None));
    a.one.work.insert(key.clone(), Work { label, src, prog: prog.clone(), steps: 0, pid: pid.clone() });
    a.one.done.remove(&key);
    let k2 = key.clone();
    Task::perform(
        hearth_store::net::off(move || -> Result<String, String> {
            for cmd in cmds {
                one_cmd(&cmd, &prog, &pid)?;
            }
            Ok(String::new())
        }),
        move |r| Msg::One(M::Done(k2.clone(), r.unwrap_or_else(|| Err("It stopped.".into())))),
    )
}

fn one_cmd(cmd: &[String], prog: &Arc<Mutex<f32>>, pid: &Arc<Mutex<Option<u32>>>) -> Result<(), String> {
            use std::io::Read;
            let mut child = match std::process::Command::new(&cmd[0]).args(&cmd[1..]).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).spawn() {
                Ok(c) => c,
                Err(e) => return Err(format!("{} couldn't start ({e}).", cmd[0])),
            };
            if let Ok(mut g) = pid.lock() {
                *g = Some(child.id());
            }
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
                return Task::batch([update(a, M::Load), all_cats(a)]);
            }
            if s == Src::Flat {
                return all_cats(a);
            }
            if s == Src::Image && a.one.hub.is_empty() && !a.one.hub_loading {
                return update(a, M::Load);
            }
        }
        M::Load => {
            a.one.flat_loading = a.one.prefs.flathub;
            a.one.hub_loading = a.one.prefs.appimagehub;
            return Task::batch([start(a), if a.page == Page::Flatpak { all_cats(a) } else { Task::none() }]);
        }
        M::FlatPopular(l) => {
            a.one.flat_loading = false;
            a.one.flat_tried = true;
            let urls = l.iter().map(|x| x.icon.clone()).collect();
            let first = l.first().map(|x| x.id.clone());
            a.one.flat_pop = l;
            return Task::batch([icons(urls), first.map(|id| flat_info(id)).unwrap_or_else(Task::none)]);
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
            let first = l.first().map(|x| x.id.clone()).filter(|id| !a.one.flat_details.contains_key(id));
            a.one.flat_cats.insert(c, l);
            return Task::batch([icons(urls), first.map(flat_info).unwrap_or_else(Task::none)]);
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
            // never a list kept from before (red flag 18): what flatpak says now, or "can't tell"
            a.one.flat_unknown = i.is_none();
            a.one.flat_have = i.unwrap_or_default();
            a.one.flat_ups = u;
            a.one.last_check = hearth_store::files::now();
            // Update Flatpaks by themselves (Store settings; off unless the person turns it on), never while a game runs
            if a.one.prefs.auto_flatpak && !a.one.flat_ups.is_empty() && !a.one.work.keys().any(|k| k.starts_with("flat-up:")) && !hearth_store::net::game_running() {
                return update(a, M::FlatUpdate(None));
            }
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
        M::FlatGetTest(id) => {
            let scope = a.one.scope.unwrap_or(Scope::Me);
            let name = flat_name(a, &id);
            let Some(cmd) = fh::install_beta_cmd(&id, scope) else { return Task::none() };
            return run_steps(a, format!("flat:{id}"), format!("Getting {name}'s test version"), Src::Flat, vec![fh::add_beta_cmd(scope), cmd]);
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
            let looks = look_hub_updates(a);
            // an AppImage's page opened before the list was here (--page appimage:SLUG): look up its newest now
            if let Page::HubApp(slug) = a.page.clone() {
                a.trail.pop();
                let back = std::mem::replace(&mut a.page, Page::AppImage);
                let _ = back;
                return Task::batch([icons(urls), looks, update(a, M::OpenHub(slug))]);
            }
            return Task::batch([icons(urls), looks]);
        }
        M::HubQuery(q) => {
            a.one.hub_q = q;
            let urls: Vec<String> = hub::search(&a.one.hub, &a.one.hub_q).iter().take(30).map(|x| x.icon.clone()).filter(|u| !a.pics.contains_key(u)).collect();
            return icons(urls);
        }
        M::HubFilter(f) => {
            let look = f == "self" || f == "test";
            a.one.hub_filter = f;
            if look {
                let want: Vec<HubApp> = hub::search(&a.one.hub, &a.one.hub_q).into_iter().filter(|x| !x.github.is_empty() && !a.one.hub_new.contains_key(&x.slug())).take(20).cloned().collect();
                let tasks: Vec<Task<Msg>> = want.into_iter().map(|app| {
                    let slug = app.slug();
                    Task::perform(hearth_store::net::off(move || hub::newest(&app)), move |r| Msg::One(M::HubNewest(slug.clone(), r.flatten())))
                }).collect();
                return Task::batch(tasks);
            }
        }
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
        M::HubGetTest(slug) => {
            // its test version: the same steps, the pre-release's AppImage (its newest stable one stays the update)
            let Some(Some(mut pick)) = a.one.hub_new.get(&slug).cloned() else { return Task::none() };
            let Some(t) = pick.test.take() else { return Task::none() };
            a.one.hub_new.insert(slug.clone(), Some(Pick { test: None, ..*t }));
            let r = update(a, M::HubGet(slug.clone()));
            a.one.hub_new.insert(slug, Some(pick));
            return r;
        }
        M::HubGet(slug) => {
            let (Some(app), Some(Some(pick))) = (a.one.hub.iter().find(|x| x.slug() == slug).cloned(), a.one.hub_new.get(&slug).cloned()) else { return Task::none() };
            if pick.sums_url.is_empty() && a.one.prefs.ask_unchecked && a.one.ask.as_deref() != Some(slug.as_str()) {
                a.one.ask = Some(slug);
                return Task::none();
            }
            a.one.ask = None;
            let key = format!("hub:{slug}");
            if a.one.work.contains_key(&key) {
                return Task::none();
            }
            let prog = Arc::new(Mutex::new(-1.0f32));
            a.one.work.insert(key.clone(), Work { label: format!("Getting {}", app.name), src: Src::Image, prog: prog.clone(), steps: 1, pid: Arc::new(Mutex::new(None)) });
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
        M::HubHave(h) => {
            a.one.hub_have = h;
            return look_hub_updates(a);
        }
        M::Find(s) => {
            a.one.find = s;
        }
        M::FindGo => {
            let w = a.one.find.trim().to_string();
            if w.is_empty() {
                return Task::none();
            }
            if let Some(tg) = hearth_store::opens::target(&w) {
                a.one.find.clear();
                return open_target(a, tg);
            }
            go(a, Page::Find(w.clone()));
            a.one.find_filter.clear();
            a.search = w.clone();
            let hub_urls: Vec<String> = hub::search(&a.one.hub, &w).iter().take(12).map(|x| x.icon.clone()).collect();
            if !a.one.prefs.flathub {
                return icons(hub_urls);
            }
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
            if a.one.paused.remove(&key) {
                a.note = "Paused. Press Update to carry on from what's downloaded.".into();
                a.note_bad = false;
                return have();
            }
            if let (Some(slug), Ok(_)) = (key.strip_prefix("hub:"), &r) {
                let gm = if a.one.prefs.appimage_game_mode { if hearth_store::appimagehub::waiting().iter().any(|s| s == slug) { "Goes into Game Mode the next time Steam is closed" } else { "In Game Mode" } } else { "In your apps" };
                a.one.game_mode.insert(slug.to_string(), gm.to_string());
            }
            // Clear out unused shared parts after each update (Store settings; off unless turned on)
            let clear = key.starts_with("flat-up:") && r.is_ok() && a.one.prefs.clear_unused;
            if !key.starts_with("reach:") {
                a.one.done.insert(key, r);
            } else if let Err(e) = r {
                a.note = e;
                a.note_bad = true;
            }
            if clear {
                return Task::batch([have(), update(a, M::Unused)]);
            }
            return have();
        }
        M::Tick => {}
        M::OpenUrl(u) => {
            if u.starts_with("https://") {
                let _ = std::process::Command::new("xdg-open").arg(u).spawn().map(hearth_ui::run::reap);
            }
        }
        M::FindWord(w) => {
            a.one.find = w;
            return update(a, M::FindGo);
        }
        M::CheckNow => return Task::batch([Task::done(Msg::TryAgain), have()]),
        M::FlatOpen(id) => {
            if fh::valid_id(&id) && std::process::Command::new("flatpak").args(["run", &id]).spawn().map(hearth_ui::run::reap).is_err() {
                a.note = "Flatpak couldn't start it.".into();
                a.note_bad = true;
            }
        }
        M::SetSource(k, v) => match hearth_store::prefs::set_source(k, v) {
            Ok(p) => {
                let flathub_back = p.flathub && !a.one.prefs.flathub;
                let hub_back = p.appimagehub && !a.one.prefs.appimagehub;
                a.one.verified_only = p.verified_only;
                a.one.scope = Some(if p.everyone { Scope::Everyone } else { Scope::Me });
                a.one.prefs = p;
                if flathub_back || hub_back {
                    return update(a, M::Load);
                }
            }
            Err(e) => {
                a.note = e;
                a.note_bad = true;
            }
        },
        M::CheckEvery => {
            let next = match a.one.prefs.check_hours { 0 => 1, 1 => 6, 6 => 24, _ => 0 };
            return update(a, M::SetSource("checkHours", serde_json::json!(next)));
        }
        M::HubDir => return Task::perform(hearth_store::net::off(hearth_store::files::pick_folder), |r| Msg::One(M::HubDirPicked(r.flatten()))),
        M::HubDirPicked(Some(d)) => {
            if d.starts_with(hearth_ui::paths::home()) {
                return update(a, M::SetSource("appimageDir", serde_json::json!(d.display().to_string())));
            }
            a.note = "Pick a folder in your home folder (no password, nothing system-wide).".into();
            a.note_bad = true;
        }
        M::HubDirPicked(None) => {}
        M::Open(s) => {
            if let Some(tg) = hearth_store::opens::target(&s) {
                return open_target(a, tg);
            }
            a.note = format!("The Hearth Store can't open {s}.");
            a.note_bad = true;
        }
        M::LocalKeep => {
            if let Some(f) = a.one.local.take() {
                let r = keep_local(&f, a.one.prefs.appimage_game_mode);
                match r {
                    Ok(words) => a.note = words,
                    Err(e) => {
                        a.note = e;
                        a.note_bad = true;
                    }
                }
                return have();
            }
        }
        M::LocalNo => a.one.local = None,
        M::HubGetAnyway(slug) => {
            a.one.ask = Some(slug.clone());
            return update(a, M::HubGet(slug));
        }
        M::Pause(key) => {
            if let Some(w) = a.one.work.get(&key) {
                if let Some(pid) = w.pid.lock().ok().and_then(|g| *g) {
                    let _ = std::process::Command::new("kill").arg("-TERM").arg(pid.to_string()).status();
                }
                a.one.paused.insert(key);
            }
        }
        M::Hourly => {
            // Look for updates every N hours while the Store is open (Store settings)
            return Task::batch([Task::done(Msg::TryAgain), have()]);
        }
        M::FindFlat(l) => {
            let urls = l.iter().take(12).map(|x| x.icon.clone()).collect();
            a.one.flat_found = l;
            return icons(urls);
        }
    }
    Task::none()
}

/// Every Flathub category's apps, for the counts on the Flatpak page's pills (each looked up once).
fn all_cats(a: &App) -> Task<Msg> {
    if !a.one.prefs.flathub {
        return Task::none();
    }
    Task::batch(fh::CATEGORIES.iter().filter(|(n, _)| !a.one.flat_cats.contains_key(*n)).map(|(n, _)| {
        let c = n.to_string();
        let c2 = c.clone();
        Task::perform(hearth_store::net::off(move || fh::category(&c2)), move |r| Msg::One(M::FlatCatLoaded(c.clone(), r.unwrap_or_default())))
    }))
}

/// An app's details and what it can reach, looked up without opening its page (the pick of the week's size and pictures).
fn flat_info(id: String) -> Task<Msg> {
    let i2 = id.clone();
    Task::perform(hearth_store::net::off(move || (fh::details(&i2), fh::reach_before(&i2))), move |r| {
        let (d, re) = r.unwrap_or_default();
        Msg::One(M::FlatDetails(id.clone(), d, re))
    })
}

/// Opens what a file or link points at.
fn open_target(a: &mut App, tg: hearth_store::opens::Target) -> Task<Msg> {
    use hearth_store::opens::Target;
    match tg {
        Target::Flat(id) => update(a, M::OpenFlat(id)),
        Target::Hub(name) => {
            let slug = hub::slug(&name);
            a.page = Page::AppImage;
            update(a, M::OpenHub(slug))
        }
        Target::File(f) => {
            a.one.local = Some(f);
            a.trail.clear();
            a.page = Page::AppImage;
            Task::none()
        }
    }
}

/// An AppImage file from this PC kept in the Applications folder: copied there (the original stays), made runnable,
/// given a menu entry, and put in Game Mode when that's on.
fn keep_local(f: &std::path::Path, game_mode: bool) -> Result<String, String> {
    let stem = f.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let name: String = stem.split(['-', '_']).take_while(|w| !w.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false) && !w.eq_ignore_ascii_case("x86") && !w.eq_ignore_ascii_case("linux")).collect::<Vec<_>>().join(" ");
    let name = if name.trim().is_empty() { stem.clone() } else { name };
    let app = HubApp { name: name.clone(), ..Default::default() };
    let slug = app.slug();
    if slug.is_empty() {
        return Err("That file's name can't be used.".into());
    }
    std::fs::create_dir_all(hub::folder()).map_err(|e| e.to_string())?;
    let dest = hub::file_for(&slug);
    let tmp = hub::folder().join(format!(".{slug}.AppImage.part"));
    std::fs::copy(f, &tmp).map_err(|e| format!("Couldn't copy it: {e}"))?;
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &dest).map_err(|e| e.to_string())?;
    let entry = hub::desktop_path(&slug);
    let _ = std::fs::create_dir_all(entry.parent().unwrap_or(std::path::Path::new("/")));
    hearth_store::files::write_atomic(&entry, hub::desktop_entry(&app, &dest, std::path::Path::new(""), "").as_bytes()).map_err(|e| e.to_string())?;
    let gm = if game_mode { format!(" {}.", hub::to_game_mode(&name, &slug, &dest, std::path::Path::new(""))) } else { String::new() };
    Ok(format!("{name} is in {} and your apps.{gm}", hearth_store::paths::tilde(&hub::folder())))
}

/// Looks up the newest version of each AppImage from here (so Library shows its update), once each.
fn look_hub_updates(a: &mut App) -> Task<Msg> {
    let mut tasks = Vec::new();
    for (slug, _) in a.one.hub_have.clone() {
        if a.one.hub_new.contains_key(&slug) {
            continue;
        }
        if let Some(app) = a.one.hub.iter().find(|x| x.slug() == slug && !x.github.is_empty()).cloned() {
            tasks.push(Task::perform(hearth_store::net::off(move || hub::newest(&app)), move |r| Msg::One(M::HubNewest(slug.clone(), r.flatten()))));
        }
    }
    Task::batch(tasks)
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
    let mut s = Vec::new();
    if !a.one.work.is_empty() {
        s.push(iced::time::every(std::time::Duration::from_millis(300)).map(|_| Msg::One(M::Tick)));
    }
    if a.one.prefs.check_hours > 0 {
        s.push(iced::time::every(std::time::Duration::from_secs(a.one.prefs.check_hours as u64 * 3600)).map(|_| Msg::One(M::Hourly)));
    }
    iced::Subscription::batch(s)
}

// ------------------------------------------------------------------ the look's pieces

fn title<'a>(s: impl text::IntoFragment<'a>, size: f32, c: Color) -> Text<'a> {
    ts(s, size, c).font(TITLE)
}
fn title2<'a>(s: impl text::IntoFragment<'a>, size: f32, c: Color) -> Text<'a> {
    ts(s, size, c).font(TITLE2)
}

fn glow_box(bg: Color, r: f32, line: Option<(Color, f32)>, glow: Option<(Color, f32)>, glass: Option<(Pal, Color)>) -> impl Fn(&Theme) -> container::Style {
    let (bg, line) = match glass {
        Some((p, ink)) if p.glass_alpha().is_some() => (p.glass_surface(bg, ink), Some((p.glass_rim(), 1.0))),
        _ => (bg, line),
    };
    move |theme| {
        let mut style = look::bx(bg, r, line)(theme);
        if let Some((color, blur_radius)) = glow {
            style.shadow = Shadow { color, offset: Vector::new(0.0, z(6.0)), blur_radius };
        }
        style
    }
}

fn source_surface(p: Pal, tint: Color, ink: Color, radius: f32, line: Option<(Color, f32)>) -> impl Fn(&Theme) -> container::Style {
    glow_box(tint, radius, line, None, Some((p, ink)))
}

fn search_style(p: Pal, accent: Color) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
    move |theme, status| {
        if p.glass_alpha().is_some() {
            let mut style = ui::field_style(p)(theme, status);
            // The enclosing search box paints the glass so the whole row has one surface.
            style.background = Color::TRANSPARENT.into();
            style.border = Border::default();
            style.selection = Pal::a(accent, 0.35);
            return style;
        }
        let tn = tone(&p);
        text_input::Style {
            background: Background::Color(Color::TRANSPARENT), border: Border::default(),
            icon: tn.muted, placeholder: tn.muted, value: tn.text, selection: Pal::a(accent, 0.35),
        }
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
    container(inner).style(glow_box(Color::TRANSPARENT, size * 0.24, None, Some((Pal::a(col, 0.35), size * 0.4)), None)).into()
}

/// A Hearth app's own icon, on its ember glow.
fn hearth_icon<'a>(e: &hearth_store::catalog::Entry, size: f32) -> E<'a, Msg> {
    container(look::app_icon(e, size)).style(glow_box(Color::TRANSPARENT, size * 0.24, None, Some((Pal::a(EMBER, 0.35), size * 0.4)), None)).into()
}

/// The from-badge: a glowing dot and where it's from.
fn from_badge<'a>(src: Src) -> E<'a, Msg> {
    let c = src.colour();
    // its glow all round (no drop), so the dot sits level with the word
    let dot = container(Space::new()).width(Length::Fixed(z(9.0))).height(Length::Fixed(z(9.0))).style(move |_: &Theme| container::Style {
        background: Some(Background::Color(c)),
        border: iced::border::rounded(z(5.0)),
        shadow: Shadow { color: Pal::a(c, 0.8), offset: Vector::new(0.0, 0.0), blur_radius: z(8.0) },
        ..container::Style::default()
    });
    container(row![dot, tm(src.word(), f(14.0), c)].spacing(z(7.0)).align_y(iced::Center)).padding(look::pad(z(3.0), z(4.0), z(3.0), 0.0)).into()
}

/// Flathub's verified tick.
fn tick<'a>() -> E<'a, Msg> {
    container(ui::glyph(G::Check, Color::WHITE, z(10.0), 2.0)).center_x(Length::Fixed(z(18.0))).center_y(Length::Fixed(z(18.0))).style(look::bx(COBALT, z(9.0), None)).into()
}

/// Get in the source's colour with its soft shadow; Update; Installed; or how far it is.
fn get_btn<'a>(p: Pal, col: Color, label: &str, big: bool, m: Option<Msg>) -> E<'a, Msg> {
    let (pv, ph, sz) = if big { (z(15.0), z(34.0), f(19.0)) } else { (z(9.0), z(20.0), f(15.0)) };
    let on = m.is_some();
    let ink = if col == COBALT { Color::WHITE } else { look::ink_on(col) };
    let c = container(tb(label.to_string(), sz, ink).wrapping(text::Wrapping::None))
        .padding(look::pad(pv, ph, pv, ph))
        .style(glow_box(if on { col } else { Pal::a(col, 0.4) }, z(9.0), None, on.then_some((Pal::a(col, 0.4), z(18.0))), Some((p, ink))));
    click(c, m)
}

fn upd_btn<'a>(p: Pal, m: Option<Msg>) -> E<'a, Msg> {
    let c = container(tb("Update", f(14.0), look::ink()).wrapping(text::Wrapping::None)).padding(look::pad(z(6.0), z(14.0), z(6.0), z(14.0))).style(source_surface(p, look::accent(), look::ink(), z(14.0), None));
    click(c, m)
}

/// flatpak didn't answer when asked what's installed: say so, with a button that asks again.
fn flat_unknown_btn<'a>(p: &Pal) -> E<'a, Msg> {
    look::btn(p, "Can't check · Check again", look::B::Normal, false, false, Some(Msg::One(M::CheckNow)))
}

/// The words for it (the app page and Library).
pub const FLAT_UNKNOWN: &str = "Flatpak didn't answer, so the Store can't tell which Flatpaks are on this PC.";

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
        return upd_btn(a.p, Some(Msg::One(M::FlatUpdate(Some(id.to_string())))));
    }
    if a.one.flat_have.iter().any(|h| h.id == id) {
        return installed_chip(&p);
    }
    if a.one.flat_unknown {
        // flatpak didn't answer: it may be here or not, so neither "Installed" nor "Get" (Check again asks again)
        return flat_unknown_btn(&p);
    }
    get_btn(a.p, COBALT, "Get", false, Some(Msg::One(M::FlatGet(id.to_string()))))
}

fn hub_action<'a>(a: &App, app: &HubApp) -> E<'a, Msg> {
    let p = a.p;
    let slug = app.slug();
    if let Some(w) = a.one.work.get(&format!("hub:{slug}")) {
        return working(&p, w);
    }
    if hub_updates(a).iter().any(|(s, _)| *s == slug) {
        return upd_btn(a.p, Some(Msg::One(M::HubGet(slug))));
    }
    if a.one.hub_have.iter().any(|(s, _)| *s == slug) {
        return installed_chip(&p);
    }
    // its newest isn't looked up yet: its page looks it up (Get there)
    get_btn(a.p, JADE, "Get", false, Some(Msg::One(M::OpenHub(slug))))
}

fn hearth_action<'a>(a: &App, e: &hearth_store::catalog::Entry) -> E<'a, Msg> {
    let p = a.p;
    let st = a.state(e);
    match &st {
        State::Ready(..) => upd_btn(a.p, view::primary(e, &st)),
        // a built-in one is "Installed" only when it's really on this PC (red flag 18; looked at live)
        State::BuiltIn if e.here == hearth_store::catalog::Here::Yes => installed_chip(&p),
        State::BuiltIn => look::chip(&p, view::built_word(e), Chip::Built),
        State::UpToDate(_) => installed_chip(&p),
        State::Coming => look::chip(&p, view::coming_word(e), Chip::Coming),
        State::Get(_) => get_btn(a.p, look::accent(), a.get_word(e, "Get"), false, view::primary(e, &st).or(Some(Msg::OpenApp(e.id.clone())))),
    }
}

/// One app as a list shows it: icon, name (with its tick), line, and its button.
fn app_row<'a>(a: &App, ic: E<'a, Msg>, name: String, verified: bool, line: String, end: E<'a, Msg>, open: Msg, tint: Option<Color>, tall: bool) -> E<'a, Msg> {
    let tn = tone(&a.p);
    let mut nm = Row::new().spacing(z(8.0)).align_y(iced::Center).push(t1(name, f(18.0), tn.text).font(Font { weight: Weight::Semibold, ..Font::with_name("Inter") }));
    if verified {
        nm = nm.push(tick());
    }
    // (cut off at its own edge: a long line went on under the button and out of the card on a small window)
    let txt = container(column![nm, t1(line, f(15.0), tn.muted)].spacing(z(3.0))).width(Length::Fill).clip(true);
    let body = mouse_area(row![ic, txt].spacing(z(18.0)).align_y(iced::Center)).on_press(open).interaction(iced::mouse::Interaction::Pointer);
    let r = row![body, end].spacing(z(14.0)).align_y(iced::Center);
    let pad = if tall { z(22.0) } else { z(12.0) };
    let bg = tint.map(|c| Pal::a(c, 0.06)).unwrap_or(tn.card);
    container(r).padding(look::pad(pad, z(20.0), pad, z(20.0))).width(Length::Fill).style(ui::surface(a.p, bg, z(14.0), Some((Pal::a(tn.line, 0.9), 1.0)))).into()
}

fn pill<'a>(p: &Pal, label: &str, count: Option<usize>, on: bool, m: Msg) -> E<'a, Msg> {
    let tn = tone(p);
    let mut r = Row::new().spacing(z(8.0)).align_y(iced::Center).push(tm(label.to_string(), f(16.0), if on { INK } else { Pal::mix(tn.text, tn.muted, 0.15) }));
    if let Some(n) = count {
        r = r.push(t(fmt_count(n), f(16.0), if on { Pal::a(INK, 0.6) } else { tn.muted }));
    }
    click(container(r).padding(look::pad(z(9.0), z(20.0), z(9.0), z(20.0))).style(source_surface(*p, if on { Color::from_rgb8(0xf2, 0xee, 0xe8) } else { Pal::a(Color::WHITE, 0.04) }, if on { INK } else { tn.muted }, z(20.0), Some((tn.line, 1.0)))), Some(m))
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
    // its two parts (view::BLOCKS "front"), and the Store's panes where they were dragged in
    crate::view::studio_values(a);
    let mut items: Vec<(&'static str, E<'a, Msg>)> = vec![("bar", hearth_ui::studio::made(&a.describe, "front", "bar", || top_bar(a))), ("page", page.into())];
    for (id, which) in [("pane:updates", "updates"), ("pane:yours", "yours"), ("pane:new", "new")] {
        if a.describe.wants_pane(which) {
            items.push((id, crate::view::store_pane(a, which)));
        }
    }
    let all = crate::view::page_parts_fill(a, "front", items, |ps| column![ps.take("bar"), ps.take("page")].into());
    container(with_glow(col, all)).width(Length::Fill).height(Length::Fill).style(look::bx(tn.page, 0.0, None)).into()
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
        let item = container(column![container(lab).padding(look::pad(z(10.0), z(20.0), z(8.0), z(20.0))), under]).width(Length::Shrink).style(look::bx(if on { Pal::a(Color::WHITE, 0.07) } else { Color::TRANSPARENT }, z(10.0), None));
        sw = sw.push(click(item, Some(Msg::One(M::Src(s)))));
    }
    // (as wide as its words: the line under each made it share the bar with the search, and at 125 % the names ran into each other)
    let switcher = container(sw).width(Length::Shrink).padding(z(6.0)).style(look::bx(Pal::a(Color::WHITE, 0.03), z(14.0), Some((tn.line, 1.0))));
    let field = text_input("Search every store at once", &a.one.find)
        .id(FIND_ID)
        .on_input(|s| Msg::One(M::Find(s)))
        .on_submit(Msg::One(M::FindGo))
        .size(f(17.0))
        .padding(0.0)
        .style(search_style(a.p, accent()));
    let key = container(t("Ctrl K", f(13.0), tn.muted)).padding(look::pad(1.0, z(8.0), 1.0, z(8.0))).style(look::bx(Color::TRANSPARENT, 4.0, Some((Pal::mix(tn.line, tn.text, 0.12), 1.0))));
    let search = container(row![ui::glyph(G::Search, tn.muted, z(16.0), 1.6), field.width(Length::Fill), key].spacing(z(12.0)).align_y(iced::Center))
        .padding(look::pad(z(13.0), z(18.0), z(13.0), z(18.0)))
        .width(Length::Fill)
        .style(ui::surface(a.p, Pal::a(Color::WHITE, 0.04), z(12.0), Some((tn.line, 1.0))));
    let n = updates_count(a);
    let mut lib = Row::new().spacing(z(10.0)).align_y(iced::Center).push(ui::glyph(G::List, tn.text, z(18.0), 1.6)).push(tm("Library", f(18.0), tn.text));
    if n > 0 {
        lib = lib.push(container(tb(n.to_string(), f(13.0), look::ink())).center_x(Length::Fixed(z(26.0))).center_y(Length::Fixed(z(26.0))).style(look::bx(look::accent(), z(13.0), None)));
    }
    let lib = click(container(lib).padding(look::pad(z(8.0), z(10.0), z(8.0), z(10.0))), Some(Msg::One(M::Library)));
    let gear = click(container(ui::glyph(G::Gear, tn.text, z(18.0), 1.6)).center_x(Length::Fixed(z(48.0))).center_y(Length::Fixed(z(48.0))), Some(Msg::Go(Page::Settings)));
    let editing = a.describe.open || a.describe.studio_editing();
    let edit: E<'a, Msg> = if editing {
        hearth_ui::describe::editing::<Msg>(&p)
    } else {
        click(container(ui::glyph(G::Pencil, tn.muted, z(16.0), 1.6)).center_x(Length::Fixed(z(48.0))).center_y(Length::Fixed(z(48.0))), Some(Msg::EditAt("front", None)))
    };
    let wbtn = |g: G, m: Msg| -> E<'static, Msg> { click(container(ui::glyph(g, tn.muted, 10.0, 1.6)).center_x(Length::Fixed(z(48.0))).center_y(Length::Fixed(z(48.0))), Some(m)) };
    let drag = |e: E<'a, Msg>| -> E<'a, Msg> { mouse_area(e).on_press(Msg::Drag).on_double_click(Msg::Maximize).into() };
    // the whole band moves the window (its empty parts: the gaps and around the controls), not only the name
    let band = container(
        row![
            drag(container(mark).padding(look::pad(0.0, z(18.0), 0.0, 0.0)).into()),
            switcher,
            gap(z(26.0), 1.0),
            search,
            gap(z(36.0), 1.0),
            lib,
            gap(z(30.0), 1.0),
            gear,
            edit,
            gap(z(28.0), 1.0),
            wbtn(G::Minimize, Msg::Minimize),
            wbtn(G::Maximize, Msg::Maximize),
            wbtn(G::Close, Msg::Close),
        ]
        .align_y(iced::Center),
    )
    .padding(look::pad(z(16.0), z(30.0), z(16.0), z(30.0)))
    .width(Length::Fill);
    ui::drag_band(band, Msg::Drag, Msg::Maximize)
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
        .style(search_style(a.p, accent()));
    let big = fring(a, "big-search", z(24.0), container(row![ui::glyph(G::Search, tn.muted, z(22.0), 1.8), field.width(Length::Fill), get_btn(a.p, look::accent(), "Search", true, Some(Msg::One(M::FindGo)))].spacing(z(18.0)).align_y(iced::Center))
        .padding(look::pad(z(12.0), z(12.0), z(12.0), z(32.0)))
        .width(Length::Fixed(z(1024.0)))
        .style(ui::surface(a.p, Pal::a(Color::WHITE, 0.05), z(24.0), Some((Pal::mix(tn.line, tn.text, 0.1), 1.0)))).into());
    let mut sug = Row::new().spacing(z(10.0)).align_y(iced::Center).push(t("People here look for", f(16.0), tn.muted));
    for s in SUGGEST {
        let w = s.to_string();
        let c = container(t(*s, f(16.0), Pal::mix(tn.text, tn.muted, 0.2))).padding(look::pad(z(6.0), z(14.0), z(6.0), z(14.0))).style(look::bx(Pal::a(Color::WHITE, 0.05), z(16.0), None));
        sug = sug.push(click(c, Some(Msg::One(M::FindWord(w)))));
    }
    let ask = column![gap(1.0, z(90.0)), head, gap(1.0, z(36.0)), big, gap(1.0, z(22.0)), sug].align_x(iced::Center).width(Length::Fill);
    let items: Vec<(&'static str, E<'_, Msg>)> = vec![("ask", ask.into()), ("hearth", lane_hearth(a)), ("flatpak", lane_flat(a)), ("appimage", lane_hub(a))];
    crate::view::page_parts_fill(a, "start", items, |ps| {
        let lanes = row![
            container(ps.take("hearth")).width(Length::FillPortion(1)),
            container(ps.take("flatpak")).width(Length::FillPortion(1)),
            container(ps.take("appimage")).width(Length::FillPortion(1))
        ]
        .spacing(z(26.0));
        column![ps.take("ask"), gap(1.0, z(150.0)), lanes].width(Length::Fill).into()
    })
}

fn lane<'a>(a: &App, src: Src, count: String, line: &str, rows: Vec<E<'a, Msg>>) -> E<'a, Msg> {
    let tn = tone(&a.p);
    let c = src.colour();
    let badge = container(tb(src.word().chars().next().unwrap_or('?').to_string(), f(20.0), Color::WHITE)).center_x(Length::Fixed(z(44.0))).center_y(Length::Fixed(z(44.0))).style(look::bx(c, z(10.0), None));
    let head = row![badge, title(src.word(), f(36.0), tn.text), Space::new().width(Length::Fill), t(count, f(16.0), tn.muted)].spacing(z(16.0)).align_y(iced::Center);
    let mut col = Column::new().spacing(z(8.0)).push(head).push(t(line.to_string(), f(16.0), tn.muted)).push(gap(1.0, z(12.0)));
    if rows.is_empty() {
        col = col.push(t(if src == Src::Flat || src == Src::Image { "Looking it up…" } else { "The newest show here once the Store has checked them. Hearth, above, has them all." }, f(15.0), tn.muted));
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

/// Home's Hearth lane: updates first, then ones to get, then installed ones.
fn home_hearth(a: &App) -> Vec<&hearth_store::catalog::Entry> {
    let mut v: Vec<_> = a.cat.apps.iter().filter(|e| !e.test && e.part.is_none() && matches!(a.state(e), State::Ready(..))).collect();
    v.extend(a.cat.apps.iter().filter(|e| !e.test && e.part.is_none() && matches!(a.state(e), State::Get(_))));
    v.extend(a.cat.apps.iter().filter(|e| !e.test && e.part.is_none() && matches!(a.state(e), State::UpToDate(_))));
    v.into_iter().take(3).collect()
}

/// Home's AppImage lane: the mockup's three when AppImageHub has them, else the first ones from GitHub.
fn home_hub(a: &App) -> Vec<&HubApp> {
    let picks = ["Kdenlive", "UltiMaker Cura", "LM Studio"];
    let mut list: Vec<&HubApp> = picks.iter().filter_map(|n| a.one.hub.iter().find(|x| x.name.eq_ignore_ascii_case(n))).collect();
    if list.len() < 3 {
        let more: Vec<&HubApp> = a.one.hub.iter().filter(|x| !x.github.is_empty() && !list.iter().any(|y| y.name == x.name)).take(3 - list.len()).collect();
        list.extend(more);
    }
    list
}

fn lane_hearth(a: &App) -> E<'_, Msg> {
    let n = a.cat.apps.len();
    let rows = home_hearth(a).into_iter().map(|e| {
        let ic = hearth_icon(e, z(56.0));
        fring(a, &format!("h:{}", e.id), z(14.0), app_row(a, ic, e.name.clone(), false, e.card.clone(), hearth_action(a, e), Msg::OpenApp(e.id.clone()), None, false))
    }).collect();
    lane(a, Src::Hearth, format!("{n} apps and parts"), "Made for Hearth by Dragongamer9. Fixes arrive the day they're made.", rows)
}

fn lane_flat(a: &App) -> E<'_, Msg> {
    let rows = a.one.flat_pop.iter().take(3).map(|x| {
        fring(a, &format!("f:{}", x.id), z(14.0), app_row(a, icon(a, &x.icon, &x.name, COBALT, z(56.0)), x.name.clone(), false, x.summary.clone(), flat_action(a, &x.id), Msg::One(M::OpenFlat(x.id.clone())), None, false))
    }).collect::<Vec<_>>();
    let rows = if !a.one.prefs.flathub { vec![offline_row_set(a, "Flathub is off in Store settings.")] } else if rows.is_empty() && a.one.flat_tried { vec![offline_row(a, "Flathub couldn't be reached.")] } else { rows };
    lane(a, Src::Flat, "3,000+ on Flathub".into(), "Sandboxed apps from Flathub. They only reach what you allow.", rows)
}

fn lane_hub(a: &App) -> E<'_, Msg> {
    let rows = home_hub(a).into_iter().map(|x| fring(a, &format!("i:{}", x.slug()), z(14.0), app_row(a, icon(a, &x.icon, &x.name, JADE, z(56.0)), x.name.clone(), false, x.summary.clone(), hub_action(a, x), Msg::One(M::OpenHub(x.slug())), None, false))).collect::<Vec<_>>();
    let rows = if !a.one.prefs.appimagehub { vec![offline_row_set(a, "AppImageHub is off in Store settings.")] } else if rows.is_empty() && a.one.hub_tried { vec![offline_row(a, "AppImageHub couldn't be reached.")] } else { rows };
    lane(a, Src::Image, "Searched online".into(), "One file straight from the people who make it. Runs without installing.", rows)
}

fn offline_row<'a>(a: &App, why: &str) -> E<'a, Msg> {
    let tn = tone(&a.p);
    row![t(why.to_string(), f(15.0), tn.muted), Space::new().width(Length::Fill), look::btn(&a.p, "Try again", look::B::Normal, false, false, Some(Msg::One(M::Load)))].align_y(iced::Center).into()
}

fn offline_row_set<'a>(a: &App, why: &str) -> E<'a, Msg> {
    let tn = tone(&a.p);
    row![t(why.to_string(), f(15.0), tn.muted), Space::new().width(Length::Fill), look::btn(&a.p, "Store settings", look::B::Normal, false, false, Some(Msg::Go(Page::Settings)))].align_y(iced::Center).into()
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
    if !a.one.prefs.flathub {
        return source_off(a, "Flatpak", "Flathub is off in Store settings, so no Flatpaks are shown or looked up.", "flathub");
    }
    let sort = click(container(row![tb(if a.one.flat_sort == "Name" { "By name" } else { "Most installed" }, f(16.0), tn.text), t("▾", f(14.0), tn.text)].spacing(z(6.0))).padding(look::pad(z(9.0), z(16.0), z(9.0), z(16.0))).style(look::bx(Pal::a(Color::WHITE, 0.05), z(8.0), Some((tn.line, 1.0)))), Some(Msg::One(M::Sort)));
    let head = row![
        column![title("Flatpak", f(80.0), tn.text), t("Apps from Flathub, each in a sandbox that only reaches what you allow. They update here with everything else, and parts they share are downloaded once.", f(19.0), tn.muted).width(Length::Fixed(z(960.0)))].spacing(z(14.0)),
        Space::new().width(Length::Fill),
        row![blue_switch(a.p, a.one.verified_only, Msg::One(M::Verified(!a.one.verified_only))), t("Verified makers only", f(18.0), Pal::mix(tn.text, tn.muted, 0.3)), gap(z(18.0), 1.0), sort].spacing(z(14.0)).align_y(iced::Center),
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

fn blue_switch<'a>(p: Pal, on: bool, m: Msg) -> E<'a, Msg> {
    let k = z(22.0);
    let knob_color = if on { Color::from_rgb8(0x14, 0x16, 0x1c) } else { Color::from_rgb8(0xe9, 0xeb, 0xef) };
    let knob = container(Space::new()).width(Length::Fixed(k)).height(Length::Fixed(k)).style(look::bx(knob_color, k / 2.0, None));
    let inner: E<'a, Msg> = if on { row![Space::new().width(Length::Fill), knob].into() } else { row![knob, Space::new().width(Length::Fill)].into() };
    click(container(inner).padding(z(5.0)).width(Length::Fixed(z(56.0))).height(Length::Fixed(z(32.0))).style(source_surface(p, if on { COBALT } else { Color::from_rgb8(0x3a, 0x3f, 0x4a) }, knob_color, z(16.0), None)), Some(m))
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
    let dl = a.one.flat_details.get(&x.id).map(|d| d.download_size).unwrap_or(0);
    let size_line = format!("{}{}{}", if x.free { "Free and open source" } else { "Free" }, if dl > 0 { format!(", {}", size_words(dl)) } else { String::new() }, if x.categories.iter().any(|c| c == "Game") { ". Plays with a controller in Game Mode." } else { "." });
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
    if a.one.work.keys().any(|k| k.contains(id)) || a.one.flat_have.iter().any(|h| h.id == id) || a.one.flat_unknown {
        return flat_action(a, id);
    }
    get_btn(a.p, COBALT, "Get", true, Some(Msg::One(M::FlatGet(id.to_string()))))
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
            row![fring(a, "get", z(9.0), flat_action_big(a, id)), fring(a, "scope", z(9.0), menu)].spacing(z(12.0)).align_y(iced::Center).into()
        }
    };
    let mut get_col = column![get].spacing(z(14.0));
    if installed.is_none() && a.one.flat_unknown {
        get_col = get_col.push(t(FLAT_UNKNOWN, f(15.0), look::WARN));
    }
    if a.one.scope_open {
        let opt = |s: Scope, l: &str, sub: &str| -> E<'a, Msg> {
            click(container(column![tm(l.to_string(), f(17.0), tn.text), t(sub.to_string(), f(14.0), tn.muted)].spacing(2.0)).padding(z(12.0)).width(Length::Fill).style(look::bx(if scope == s { Pal::a(COBALT, 0.18) } else { Color::TRANSPARENT }, z(8.0), None)), Some(Msg::One(M::Scope(s))))
        };
        get_col = get_col.push(container(column![opt(Scope::Me, "For me", "Only your account; no password"), opt(Scope::Everyone, "For everyone on this PC", "Every account; asks for the admin password")].spacing(z(4.0))).padding(z(6.0)).style(look::bx(tn.card, z(10.0), Some((tn.line, 1.0)))));
    }
    if a.one.prefs.flathub_test && installed.is_none() {
        get_col = get_col.push(look::btn(&p, "Get the test version", look::B::Normal, false, false, Some(Msg::One(M::FlatGetTest(id.to_string())))));
    }
    if let Some(Err(e)) = a.one.done.get(&format!("flat:{id}")) {
        get_col = get_col.push(row![t(e.clone(), f(15.0), look::BAD).width(Length::Fill), look::btn(&p, "Try again", look::B::Normal, false, false, Some(Msg::One(M::FlatGet(id.to_string()))))].spacing(z(10.0)).align_y(iced::Center));
    }
    let sizes = d.filter(|d| d.download_size > 0).map(|d| format!("{} to download{}. ", size_words(d.download_size), if d.installed_size > 0 { format!(", {} on disk", size_words(d.installed_size)) } else { String::new() })).unwrap_or_default();
    get_col = get_col.push(t(if installed.is_some() { "It updates here, in Library, with everything else.".to_string() } else { format!("{sizes}The parts it shares with other apps are downloaded once, and only if they aren't on this PC already.") }, f(16.0), tn.muted));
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
            blue_switch(a.p, allowed, Msg::One(M::Reach(id.to_string(), r.off.clone(), !allowed)))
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
        fring(a, "reach", z(6.0), look::btn(&p, if a.one.reach_edit { "Done" } else { "Change what it can reach" }, look::B::Normal, false, false, Some(Msg::One(M::ReachEdit))))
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

/// What's known of an AppImage's newest release (looked up on GitHub, kept 12 hours).
fn hub_pick<'a>(a: &'a App, x: &HubApp) -> Option<&'a Pick> {
    a.one.hub_new.get(&x.slug()).and_then(|p| p.as_ref())
}

fn hub_filtered(a: &App) -> Vec<&HubApp> {
    let found = hub::search(&a.one.hub, &a.one.hub_q);
    match a.one.hub_filter.as_str() {
        "github" => found.into_iter().filter(|x| !x.github.is_empty()).collect(),
        "self" => found.into_iter().filter(|x| hub_pick(a, x).map(|p| p.self_updates).unwrap_or(false)).collect(),
        "test" => found.into_iter().filter(|x| hub_pick(a, x).map(|p| p.test.is_some()).unwrap_or(false)).collect(),
        _ => found,
    }
}

/// How it updates, in words: by itself (its maker's .zsync), Hearth checks its releases, or from its website.
fn hub_how(a: &App, x: &HubApp) -> &'static str {
    if x.github.is_empty() {
        "From its website"
    } else if hub_pick(a, x).map(|p| p.self_updates).unwrap_or(false) {
        "Updates itself"
    } else {
        "Hearth checks for updates"
    }
}

pub fn appimage(a: &App) -> E<'_, Msg> {
    let p = a.p;
    let tn = tone(&p);
    if !a.one.prefs.appimagehub {
        return source_off(a, "AppImage", "AppImageHub is off in Store settings, so it isn't searched.", "appimagehub");
    }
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
        .style(search_style(a.p, JADE));
    let all = hub::search(&a.one.hub, &a.one.hub_q);
    let found_words = if a.one.hub_loading && a.one.hub.is_empty() { "Getting AppImageHub's list…".to_string() } else { format!("{} found online", all.len()) };
    let bx = container(row![ui::glyph(G::Search, JADE, z(20.0), 1.8), field.width(Length::Fill), t(found_words, f(16.0), tn.muted)].spacing(z(16.0)).align_y(iced::Center))
        .padding(look::pad(z(20.0), z(26.0), z(20.0), z(26.0)))
        .style(ui::surface(a.p, Pal::a(JADE, 0.06), z(16.0), Some((Pal::a(JADE, 0.45), 1.0))));
    let gh = all.iter().filter(|x| !x.github.is_empty()).count();
    // "Updates itself" and "Test versions" are known once their releases are looked up (picking the filter looks up
    // the first results); the count is of the ones known so far
    let selfu = all.iter().filter(|x| hub_pick(a, x).map(|p| p.self_updates).unwrap_or(false)).count();
    let tests = all.iter().filter(|x| hub_pick(a, x).map(|p| p.test.is_some()).unwrap_or(false)).count();
    let filters = row![
        pill(&p, "All", Some(all.len()), a.one.hub_filter.is_empty(), Msg::One(M::HubFilter(String::new()))),
        pill(&p, "Updates itself", Some(selfu), a.one.hub_filter == "self", Msg::One(M::HubFilter("self".into()))),
        pill(&p, "Hearth checks for updates", Some(gh), a.one.hub_filter == "github", Msg::One(M::HubFilter("github".into()))),
        pill(&p, "Test versions", Some(tests), a.one.hub_filter == "test", Msg::One(M::HubFilter("test".into()))),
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
        let how = hub_how(a, x).to_string();
        let maker = x.authors.first().cloned().unwrap_or_default();
        let ver = hub_pick(a, x).map(|p| format!("{}, {}", p.version, size_words(p.size))).unwrap_or_default();
        let line = [maker, ver, x.summary.clone()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
        let end = row![t(how, f(14.0), tn.muted), hub_action(a, x)].spacing(z(16.0)).align_y(iced::Center);
        rows = rows.push(fring(a, &format!("i:{}", x.slug()), z(14.0), app_row(a, icon(a, &x.icon, &x.name, JADE, z(56.0)), x.name.clone(), false, line, end.into(), Msg::One(M::OpenHub(x.slug())), None, false)));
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
    let mut top = column![head].spacing(z(18.0));
    if let Some(file) = &a.one.local {
        let name = file.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        top = top.push(
            container(row![ui::glyph(G::Folder, JADE, z(22.0), 1.8), column![tm(format!("Keep {name} in your Applications folder?"), f(18.0), tn.text), t("It's copied there (the file you opened stays), added to your apps and, if that's on, to Game Mode. It isn't sandboxed.", f(15.0), tn.muted)].spacing(2.0).width(Length::Fill), get_btn(a.p, JADE, "Keep it", false, Some(Msg::One(M::LocalKeep))), look::btn(&p, "Not now", look::B::Normal, false, false, Some(Msg::One(M::LocalNo)))].spacing(z(16.0)).align_y(iced::Center))
                .padding(z(22.0))
                .style(look::bx(Pal::a(JADE, 0.08), z(16.0), Some((Pal::a(JADE, 0.45), 1.0)))),
        );
    }
    column![top, gap(1.0, z(26.0)), bx, gap(1.0, z(18.0)), filters, gap(1.0, z(22.0)), row![container(rows).width(Length::FillPortion(17)), container(side).width(Length::FillPortion(7))].spacing(z(30.0))].into()
}

fn source_off<'a>(a: &App, title_: &'static str, why: &'static str, key: &'static str) -> E<'a, Msg> {
    let tn = tone(&a.p);
    column![
        title(title_, f(80.0), tn.text),
        t(why, f(19.0), tn.muted),
        row![get_btn(a.p, look::accent(), "Turn it on", false, Some(Msg::One(M::SetSource(key, serde_json::Value::Bool(true))))), look::btn(&a.p, "Store settings", look::B::Normal, false, false, Some(Msg::Go(Page::Settings)))].spacing(z(12.0)),
    ]
    .spacing(z(18.0))
    .into()
}

// ------------------------------------------------------------------ 5. An AppImage's page

pub fn hub_app<'a>(a: &'a App, slug: &'a str) -> E<'a, Msg> {
    let p = a.p;
    let tn = tone(&p);
    let Some(x) = a.one.hub.iter().find(|x| x.slug() == slug) else {
        return column![back(a, "Back to the results".into()), t("That AppImage isn't in AppImageHub's list any more.", f(18.0), tn.muted)].spacing(z(20.0)).into();
    };
    let pick = a.one.hub_new.get(slug);
    let how = hub_how(a, x);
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
                    (Some(_), true) => upd_btn(a.p, Some(Msg::One(M::HubGet(slug.to_string())))),
                    _ => get_btn(a.p, JADE, "Get", true, Some(Msg::One(M::HubGet(slug.to_string())))),
                };
                let mut c = column![row![btn, t(format!("{}, nothing else to install.", size_words(pk.size)), f(16.0), tn.muted)].spacing(z(16.0)).align_y(iced::Center)].spacing(z(10.0));
                if let Some(tv) = &pk.test {
                    c = c.push(look::btn(&p, format!("Get the test version ({})", tv.version), look::B::Normal, false, false, Some(Msg::One(M::HubGetTest(slug.to_string())))));
                }
                c.into()
            }
        }
    } else {
        column![t("It's downloaded from its maker's website.", f(16.0), tn.muted), get_btn(a.p, JADE, "Open its website", false, Some(Msg::One(M::OpenUrl(x.download.clone()))))].spacing(z(10.0)).into()
    };
    let mut gc = column![fring(a, "get", z(9.0), get)].spacing(z(12.0));
    if a.one.ask.as_deref() == Some(slug) {
        gc = gc.push(column![t("Its maker didn't publish a checksum, so Hearth can't check this download against what they made. Get it anyway?", f(15.0), look::WARN), row![get_btn(a.p, JADE, "Get it anyway", false, Some(Msg::One(M::HubGetAnyway(slug.to_string())))), look::btn(&p, "Not now", look::B::Normal, false, false, Some(Msg::Back))].spacing(z(10.0))].spacing(z(10.0)));
    }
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
        step(4, &a.one.game_mode.get(slug).map(|g| format!("Added to your apps and the menu; {}", g.to_lowercase())).unwrap_or_else(|| if a.one.prefs.appimage_game_mode { "Added to your apps, the menu and Game Mode".to_string() } else { "Added to your apps and the menu".to_string() })),
    ]
    .spacing(z(12.0));
    let ver = pick.and_then(|p| p.as_ref()).map(|p| if p.released.is_empty() { p.version.clone() } else { format!("{}, {}", p.version, view::released(&p.released)) }).unwrap_or_else(|| "—".into());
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
        let mut btns = Row::new().spacing(z(12.0)).push(get_btn(a.p, COBALT, "Get the Flatpak", false, Some(Msg::One(M::OpenFlat(fl.id.clone())))));
        if let Some(h) = twin {
            btns = btns.push(get_btn(a.p, JADE, "Get the AppImage", false, Some(Msg::One(M::OpenHub(h.slug())))));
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
    let fs: Vec<E<Msg>> = flat.iter().take(8).map(|x| fring(a, &format!("f:{}", x.id), z(14.0), app_row(a, icon(a, &x.icon, &x.name, COBALT, z(48.0)), x.name.clone(), x.verified, x.summary.clone(), flat_action(a, &x.id), Msg::One(M::OpenFlat(x.id.clone())), None, false))).collect();
    let is: Vec<E<Msg>> = hubs.iter().take(8).map(|x| fring(a, &format!("i:{}", x.slug()), z(14.0), app_row(a, icon(a, &x.icon, &x.name, JADE, z(48.0)), x.name.clone(), false, x.summary.clone(), hub_action(a, x), Msg::One(M::OpenHub(x.slug())), None, false))).collect();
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

/// The coloured parts of "Space used", in thousandths: none for what takes nothing, a sliver for what takes very little.
pub fn space_shares(v: [f64; 3]) -> [u16; 3] {
    let total: f64 = v.iter().sum();
    v.map(|x| if x <= 0.0 { 0 } else { ((x / total) * 1000.0).round().max(1.0) as u16 })
}

pub fn library<'a>(a: &'a App) -> E<'a, Msg> {
    let p = a.p;
    let tn = tone(&p);
    let hearth_ups = a.ready();
    let parts = a.part_offers();
    let flat_apps: Vec<&fh::Update> = a.one.flat_ups.iter().filter(|u| !u.shared).collect();
    let flat_shared: Vec<&fh::Update> = a.one.flat_ups.iter().filter(|u| u.shared).collect();
    let hub_ups = hub_updates(a);
    let n_up = hearth_ups.len() + parts.len() + a.one.flat_ups.len() + hub_ups.len();
    // Hearth's apps you got here: AppImages, and its own Store apps (Forge, Tailscale...). Built-in ones are under Hearth parts.
    let mine: Vec<&hearth_store::catalog::Entry> = a.cat.apps.iter().filter(|e| a.got(e)).collect();
    let n_apps = mine.len() + a.one.flat_have.len() + a.one.hub_have.len();
    let checked = if a.one.last_check > 0 { format!("checked {}", view::ago_pub(a, a.one.last_check)) } else { "not checked yet".into() };
    let head = row![
        column![title("Library", f(72.0), tn.text), t(format!("{n_apps} apps, {n_up} updates, {checked}."), f(19.0), tn.muted)].spacing(z(10.0)),
        Space::new().width(Length::Fill),
        look::btn(&p, if a.checking { crate::w11::checking_word(a) } else { "Check now" }, look::B::Normal, false, false, (!a.checking).then_some(Msg::One(M::CheckNow))),
        gap(z(12.0), 1.0),
        fring(a, "update-all", z(9.0), get_btn(a.p, look::accent(), &format!("Update all {n_up}"), false, (n_up > 0).then_some(Msg::One(M::UpdateEverything)))),
    ]
    .align_y(iced::Center);
    let lf = a.one.lib_filter.as_str();
    let filters = row![
        pill(&p, "Updates", Some(n_up), lf.is_empty(), Msg::One(M::LibFilter(String::new()))),
        pill(&p, "Everything", Some(n_apps), lf == "all", Msg::One(M::LibFilter("all".into()))),
        pill(&p, "Hearth", Some(mine.len()), lf == "hearth", Msg::One(M::LibFilter("hearth".into()))),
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
    if a.one.flat_unknown && lf != "hearth" && lf != "hub" {
        // flatpak didn't answer: say so first, with Check again (never "no Flatpaks" when it can't tell)
        rows = rows.push(line(Src::Flat, "Flatpak apps".into(), FLAT_UNKNOWN.into(), flat_unknown_btn(&p)));
    }
    if lf.is_empty() {
        for (e, i, r) in &hearth_ups {
            let st = a.state(e);
            rows = rows.push(line(Src::Hearth, e.name.clone(), format!("{} → {}", short(&i.version), short(&r.version)), upd_btn(a.p, view::primary(e, &st))));
        }
        for (e, part) in &parts {
            rows = rows.push(line(Src::Hearth, e.name.clone(), format!("Hearth part, {}", part.version), upd_btn(a.p, Some(Msg::PartUpdate(e.id.clone())))));
        }
        for u in &flat_apps {
            let end = fring(a, &format!("up:{}", u.id), z(14.0), flat_action(a, &u.id));
            rows = rows.push(line(Src::Flat, flat_name(a, &u.id), format!("to {}{}", if u.version.is_empty() { "the newest" } else { u.version.as_str() }, if u.size.is_empty() { String::new() } else { format!(", {}", u.size) }), end));
        }
        if !flat_shared.is_empty() {
            let size: Vec<String> = flat_shared.iter().map(|u| u.size.clone()).filter(|s| !s.is_empty()).collect();
            rows = rows.push(line(Src::Flat, format!("Flatpak shared platforms ({})", flat_shared.len()), format!("Shared by your Flatpaks{}", if size.is_empty() { String::new() } else { format!(": {}", size.join(" + ")) }), upd_btn(a.p, Some(Msg::One(M::FlatUpdate(None))))));
        }
        for (slug, v) in &hub_ups {
            let name = a.one.hub.iter().find(|x| &x.slug() == slug).map(|x| x.name.clone()).unwrap_or_else(|| slug.clone());
            let old = a.one.hub_have.iter().find(|(s, _)| s == slug).map(|(_, v)| v.clone()).unwrap_or_default();
            rows = rows.push(line(Src::Image, name, format!("{old} → {v}"), upd_btn(a.p, Some(Msg::One(M::HubGet(slug.clone()))))));
        }
        if n_up == 0 {
            rows = rows.push(t("Everything's up to date.", f(18.0), tn.muted));
        }
    } else {
        if lf == "all" || lf == "hearth" {
            for &e in &mine {
                let v = a.inst.get(&e.id).map(|i| &i.version).or(a.parts.get(&e.id).map(|h| &h.version)).map(|v| short(v)).unwrap_or_default();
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
        for (k, w) in a.one.work.iter().filter(|(_, w)| !w.label.is_empty()) {
            let pause: E<Msg> = if w.src == Src::Flat { look::btn(&p, "Pause", look::B::Normal, false, false, Some(Msg::One(M::Pause(k.clone())))) } else { Space::new().into() };
            c = c.push(row![t(w.label.clone(), f(16.0), tn.text).width(Length::Fill), working(&p, w), pause].spacing(z(12.0)).align_y(iced::Center));
        }
        if let Some(j) = &a.job {
            c = c.push(row![t(a.entry(&j.id).map(|e| e.name.clone()).unwrap_or_else(|| j.id.clone()), f(16.0), tn.text).width(Length::Fill), look::btn(&p, "Pause", look::B::Normal, false, false, Some(Msg::Cancel))].align_y(iced::Center));
        }
        side = side.push(side_card(a, c.into()));
    }
    // space per store
    let flat_bytes: f64 = a.one.flat_have.iter().map(|h| parse_size(&h.size)).sum();
    let hub_bytes: f64 = a.one.hub_have.iter().map(|(s, _)| std::fs::metadata(hub::file_for(s)).map(|m| m.len() as f64).unwrap_or(0.0)).sum();
    let hearth_bytes: f64 = mine.iter().map(|e| a.inst.get(&e.id).map(|i| i.size).or(e.part.as_ref().map(|p| p.size)).unwrap_or(0) as f64).sum();
    let seg = |c: Color, w: u16| -> E<'a, Msg> { container(Space::new()).width(Length::FillPortion(w)).height(Length::Fixed(z(12.0))).style(look::bx(c, 3.0, None)).into() };
    let shares = space_shares([hearth_bytes, flat_bytes, hub_bytes]);
    let mut bar = Row::new().spacing(2.0);
    for (c, w) in [EMBER, COBALT, JADE].into_iter().zip(shares).filter(|(_, w)| *w > 0) {
        bar = bar.push(seg(c, w));
    }
    if shares == [0; 3] {
        bar = bar.push(seg(tn.line, 1)); // nothing here yet: an empty bar
    }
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
    fn space_used_shows_only_what_takes_space() {
        assert_eq!(space_shares([0.0; 3]), [0; 3], "a new PC: an empty bar, never three equal parts");
        assert_eq!(space_shares([3e9, 1e9, 0.0]), [750, 250, 0]);
        assert_eq!(space_shares([5e9, 1.0, 0.0]), [1000, 1, 0]);
    }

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

// ------------------------------------------------------------------ 8. Store settings

fn set_row<'a>(a: &App, g: G, title_: &str, sub: String, end: E<'a, Msg>, last: bool) -> E<'a, Msg> {
    let tn = tone(&a.p);
    let r = container(row![container(ui::glyph(g, tn.text, z(20.0), 1.6)).center_x(Length::Fixed(z(34.0))), column![tm(title_.to_string(), f(19.0), tn.text), t(sub, f(16.0), tn.muted)].spacing(z(3.0)).width(Length::Fill), end].spacing(z(18.0)).align_y(iced::Center))
        .padding(look::pad(z(16.0), z(24.0), z(16.0), z(22.0)));
    if last { r.into() } else { column![r, ui::hline(tn.line)].into() }
}

fn set_group<'a>(a: &App, title_: &str, rows: Vec<E<'a, Msg>>) -> E<'a, Msg> {
    let tn = tone(&a.p);
    let mut c = Column::new();
    for r in rows {
        c = c.push(r);
    }
    column![container(tm(title_.to_string(), f(17.0), Pal::mix(tn.text, tn.muted, 0.35))).padding(look::pad(0.0, 0.0, 0.0, z(4.0))), container(c).width(Length::Fill).style(look::bx(Pal::a(Color::WHITE, 0.03), z(18.0), Some((tn.line, 1.0))))].spacing(z(12.0)).into()
}

fn sw<'a>(a: &App, on: bool, col: Color, key: &'static str) -> E<'a, Msg> {
    let k = z(22.0);
    let knob_color = if on { Color::from_rgb8(0x14, 0x16, 0x1c) } else { Color::from_rgb8(0xd9, 0xdb, 0xdf) };
    let knob = container(Space::new()).width(Length::Fixed(k)).height(Length::Fixed(k)).style(look::bx(knob_color, k / 2.0, None));
    let inner: E<'a, Msg> = if on { row![Space::new().width(Length::Fill), knob].into() } else { row![knob, Space::new().width(Length::Fill)].into() };
    fring(a, &format!("set:{key}"), z(16.0), click(container(inner).padding(z(5.0)).width(Length::Fixed(z(56.0))).height(Length::Fixed(z(32.0))).style(source_surface(a.p, if on { col } else { Color::from_rgb8(0x3a, 0x3f, 0x4a) }, knob_color, z(16.0), None)), Some(Msg::One(M::SetSource(key, serde_json::Value::Bool(!on))))))
}

fn chooser<'a>(a: &App, label: String, m: Msg) -> E<'a, Msg> {
    let tn = tone(&a.p);
    click(container(row![tb(label, f(17.0), tn.text), t("▾", f(14.0), tn.text)].spacing(z(6.0))).padding(look::pad(z(8.0), z(16.0), z(8.0), z(16.0))).style(look::bx(Pal::a(Color::WHITE, 0.05), z(8.0), Some((tn.line, 1.0)))), Some(m))
}

fn link_chip<'a>(p: Pal, label: &str) -> E<'a, Msg> {
    container(row![ui::glyph(G::Link, JADE, z(14.0), 1.6), tm(label.to_string(), f(16.0), JADE)].spacing(z(8.0)).align_y(iced::Center)).padding(look::pad(z(6.0), z(14.0), z(6.0), z(14.0))).style(source_surface(p, Pal::a(JADE, 0.08), JADE, z(14.0), None)).into()
}

pub fn settings(a: &App) -> E<'_, Msg> {
    let p = a.p;
    let tn = tone(&p);
    let s = &a.one.prefs;
    let sources = set_group(a, "Where apps come from", vec![
        set_row(a, G::Store, "Hearth", "Hearth itself updates from here, so it's always on".into(), look::chip(&p, "Always on", Chip::Ok), false),
        set_row(a, G::Store, "Flathub", if a.one.flat_pop.is_empty() { "Over 3,000 Flatpaks".into() } else { "Over 3,000 Flatpaks".into() }, sw(a, s.flathub, COBALT, "flathub"), false),
        set_row(a, G::Store, "Flathub test versions", "An app's next version, when you pick it on its page".into(), sw(a, s.flathub_test, COBALT, "flathubTest"), false),
        set_row(a, G::Search, "AppImageHub", "Searched online when you look for an AppImage".into(), sw(a, s.appimagehub, JADE, "appimagehub"), false),
        set_row(a, G::Shield, "Only show verified Flatpaks", "Apps whose makers Flathub has checked".into(), sw(a, s.verified_only, COBALT, "verifiedOnly"), true),
    ]);
    let only = column![
        container(tm("The only store on this PC", f(17.0), Pal::mix(tn.text, tn.muted, 0.35))).padding(look::pad(0.0, 0.0, 0.0, z(4.0))),
        container(column![
            t("Everything you install and update goes through here. Other app stores aren't on Hearth, and these open in the Hearth Store:", f(18.0), Pal::mix(tn.text, tn.muted, 0.2)),
            row![link_chip(p, "flathub.org links"), link_chip(p, ".flatpakref files"), link_chip(p, ".AppImage files"), link_chip(p, "appimage.github.io links")].spacing(z(10.0)),
            t("A link pasted into the search at the top opens its app here too.", f(14.0), tn.muted),
        ].spacing(z(18.0)))
        .padding(z(28.0))
        .width(Length::Fill)
        .style(look::bx(Pal::a(Color::WHITE, 0.03), z(18.0), Some((tn.line, 1.0)))),
    ]
    .spacing(z(12.0));
    let every = match s.check_hours { 0 => "Only when it opens".to_string(), 1 => "Every hour".into(), 24 => "Once a day".into(), h => format!("Every {h} hours") };
    let updates = set_group(a, "Updates", vec![
        set_row(a, G::Update, "Look for updates", "When the Store opens, and then".into(), chooser(a, every, Msg::One(M::CheckEvery)), false),
        set_row(a, G::Down, "Update Flatpaks by themselves", if s.auto_flatpak { "On: never while you play".into() } else { "Off: they wait for you to press Update".into() }, sw(a, s.auto_flatpak, COBALT, "autoFlatpak"), false),
        set_row(a, G::Down, "Update AppImages by themselves", if s.auto_appimage { "On: never while you play".into() } else { "Off: they wait for you to press Update".into() }, sw(a, s.auto_appimage, JADE, "autoAppImage"), false),
        set_row(a, G::Close, "Clear out unused shared parts", "After each update".into(), sw(a, s.clear_unused, COBALT, "clearUnused"), true),
    ]);
    let dir = if s.appimage_dir.is_empty() { "Applications, in your home folder".to_string() } else { hearth_store::paths::tilde(std::path::Path::new(&s.appimage_dir)) };
    let images = set_group(a, "AppImages", vec![
        set_row(a, G::Folder, "Keep them in", dir, look::btn(&p, "Change", look::B::Normal, false, false, Some(Msg::One(M::HubDir))), false),
        set_row(a, G::Pad, "Put them in Game Mode", "As non-Steam games, with their icon".into(), sw(a, s.appimage_game_mode, JADE, "appimageGameMode"), false),
        set_row(a, G::Shield, "Ask before running one that isn't signed", "You choose each time (asked before it's got, when its maker published no checksum)".into(), sw(a, s.ask_unchecked, JADE, "askUnchecked"), true),
    ]);
    let flats = set_group(a, "Flatpaks", vec![set_row(a, G::Cog, "Install for", "Just you, or everyone on this PC (asks for the admin password)".into(), fring(a, "set:installForEveryone", z(8.0), chooser(a, if s.everyone { "Everyone".into() } else { "Just me".into() }, Msg::One(M::SetSource("installForEveryone", serde_json::Value::Bool(!s.everyone))))), true)]);
    // Hearth's own apps' settings, as they were (nothing lost)
    let hearth = set_group(a, "Hearth apps", vec![
        set_row(a, G::Clock, "Look for updates every day", "Once a day in the background, and tells you when some are ready".into(), look::switch(&p, a.prefs.daily, false, Some(Msg::SetDaily(!a.prefs.daily))), false),
        set_row(a, G::Grid, "Install updates by themselves", "Only Hearth parts and apps that update themselves anyway; never while you play".into(), look::switch(&p, a.prefs.auto, false, Some(Msg::SetFlag("auto", !a.prefs.auto))), false),
        set_row(a, G::Pulse, "Get test versions", "Test versions (marked TEST) with Get and Remove; your usual version always stays".into(), look::switch(&p, a.prefs.test, false, Some(Msg::SetFlag("test", !a.prefs.test))), false),
        set_row(a, G::Folder, "Where Hearth apps go", hearth_store::paths::tilde(&hearth_store::paths::apps()), look::btn(&p, if a.moving { "Moving…" } else { "Change…" }, look::B::Normal, false, false, (!a.moving).then_some(Msg::AppsDir)), true),
    ]);
    let mut left = column![sources, gap(1.0, z(14.0)), only, gap(1.0, z(14.0)), hearth].spacing(z(14.0));
    if s.unreadable || a.prefs.unreadable {
        left = left.push(t("The Store's settings file couldn't be read, so nothing is written over it (it's left for you to look at).", f(15.0), look::BAD));
    }
    let right = column![updates, gap(1.0, z(14.0)), images, gap(1.0, z(14.0)), flats].spacing(z(14.0));
    column![title("Store settings", f(72.0), tn.text), gap(1.0, z(26.0)), row![container(left).width(Length::FillPortion(1)), container(right).width(Length::FillPortion(1))].spacing(z(30.0))].into()
}

// ------------------------------------------------------------------ 9. With a controller

/// The focus ring in the colour of where you are (mockup store-9), with a margin kept so nothing moves.
fn fring<'a>(a: &App, id: &str, r: f32, inner: E<'a, Msg>) -> E<'a, Msg> {
    let on = a.pad && a.focus == id;
    let col = here_src(a).colour();
    let e: E<'a, Msg> = container(inner)
        .padding(z(5.0))
        .style(move |_: &Theme| container::Style { border: Border { color: if on { col } else { Color::TRANSPARENT }, width: 3.0, radius: (r + z(5.0)).into() }, ..container::Style::default() })
        .into();
    if on { hearth_ui::follow::focused(e) } else { e }
}

fn tg(id: String, row: u16, enter: Option<Msg>) -> view::Target {
    view::Target { id, row, enter }
}

/// What the controller moves between on the new pages, row by row, and what A does on each.
pub fn targets(a: &App) -> Vec<view::Target> {
    let mut v = Vec::new();
    match &a.page {
        Page::Home => {
            v.push(tg("big-search".into(), 0, Some(Msg::One(M::FindGo))));
            let hs = home_hearth(a);
            let hubs = home_hub(a);
            for i in 0..3 {
                if let Some(e) = hs.get(i) {
                    v.push(tg(format!("h:{}", e.id), 1 + i as u16, Some(Msg::OpenApp(e.id.clone()))));
                }
                if let Some(x) = a.one.flat_pop.get(i) {
                    v.push(tg(format!("f:{}", x.id), 1 + i as u16, Some(Msg::One(M::OpenFlat(x.id.clone())))));
                }
                if let Some(x) = hubs.get(i) {
                    v.push(tg(format!("i:{}", x.slug()), 1 + i as u16, Some(Msg::One(M::OpenHub(x.slug())))));
                }
            }
        }
        Page::Flatpak => {
            v.push(tg("cat:Everything".into(), 0, Some(Msg::One(M::FlatCat("Everything".into())))));
            for (n, _) in fh::CATEGORIES {
                v.push(tg(format!("cat:{n}"), 0, Some(Msg::One(M::FlatCat(n.to_string())))));
            }
            for (i, x) in flat_list(a).iter().take(12).enumerate() {
                let enter = if a.one.flat_have.iter().any(|h| h.id == x.id) && !a.one.flat_ups.iter().any(|u| u.id == x.id) { Msg::One(M::OpenFlat(x.id.clone())) } else if a.one.flat_ups.iter().any(|u| u.id == x.id) { Msg::One(M::FlatUpdate(Some(x.id.clone()))) } else if a.one.flat_unknown { Msg::One(M::CheckNow) } else { Msg::One(M::FlatGet(x.id.clone())) };
                v.push(tg(format!("fp:{}", x.id), 1 + (i / 4) as u16, Some(enter)));
            }
        }
        Page::FlatApp(id) => {
            v.push(tg("get".into(), 0, Some(if a.one.flat_have.iter().any(|h| h.id == *id) { Msg::One(M::FlatOpen(id.clone())) } else if a.one.flat_unknown { Msg::One(M::CheckNow) } else { Msg::One(M::FlatGet(id.clone())) })));
            v.push(tg("scope".into(), 0, Some(Msg::One(M::ScopeMenu))));
            v.push(tg("reach".into(), 1, Some(Msg::One(M::ReachEdit))));
        }
        Page::AppImage => {
            for (i, x) in hub_filtered(a).iter().take(30).enumerate() {
                v.push(tg(format!("i:{}", x.slug()), i as u16, Some(Msg::One(M::OpenHub(x.slug())))));
            }
        }
        Page::HubApp(slug) => v.push(tg("get".into(), 0, Some(Msg::One(M::HubGet(slug.clone()))))),
        Page::Find(w) => {
            for (i, x) in a.one.flat_found.iter().take(8).enumerate() {
                v.push(tg(format!("f:{}", x.id), i as u16, Some(Msg::One(M::OpenFlat(x.id.clone())))));
            }
            for (i, x) in hub::search(&a.one.hub, w).iter().take(8).enumerate() {
                v.push(tg(format!("i:{}", x.slug()), i as u16, Some(Msg::One(M::OpenHub(x.slug())))));
            }
        }
        Page::Library => {
            v.push(tg("update-all".into(), 0, Some(Msg::One(M::UpdateEverything))));
            for (i, u) in a.one.flat_ups.iter().filter(|u| !u.shared).enumerate() {
                v.push(tg(format!("up:{}", u.id), 1 + i as u16, Some(Msg::One(M::FlatUpdate(Some(u.id.clone()))))));
            }
        }
        Page::Settings => {
            for (i, k) in ["flathub", "flathubTest", "appimagehub", "verifiedOnly", "autoFlatpak", "autoAppImage", "clearUnused", "appimageGameMode", "askUnchecked", "installForEveryone"].iter().enumerate() {
                let on = setting_on(&a.one.prefs, k);
                v.push(tg(format!("set:{k}"), i as u16, Some(Msg::One(M::SetSource(k, serde_json::Value::Bool(!on))))));
            }
        }
        _ => {}
    }
    v
}

fn setting_on(s: &hearth_store::prefs::Sources, k: &str) -> bool {
    match k {
        "flathub" => s.flathub,
        "flathubTest" => s.flathub_test,
        "appimagehub" => s.appimagehub,
        "verifiedOnly" => s.verified_only,
        "autoFlatpak" => s.auto_flatpak,
        "autoAppImage" => s.auto_appimage,
        "clearUnused" => s.clear_unused,
        "appimageGameMode" => s.appimage_game_mode,
        "askUnchecked" => s.ask_unchecked,
        "installForEveryone" => s.everyone,
        _ => false,
    }
}

/// Is this one of the new window's pages (the controller view draws them its own way)?
pub fn is_one_page(p: &Page) -> bool {
    matches!(p, Page::Home | Page::Flatpak | Page::FlatApp(_) | Page::AppImage | Page::HubApp(_) | Page::Find(_) | Page::Library | Page::Settings)
}

/// X on a card: its page (About it); elsewhere Update all.
pub fn x_action(a: &App) -> Option<Msg> {
    if let Some(id) = a.focus.strip_prefix("fp:").or_else(|| a.focus.strip_prefix("f:")) {
        return Some(Msg::One(M::OpenFlat(id.to_string())));
    }
    if let Some(s) = a.focus.strip_prefix("i:") {
        return Some(Msg::One(M::OpenHub(s.to_string())));
    }
    None
}

/// LB / RB: Everything, Hearth, Flatpak, AppImage.
pub fn src_step(a: &App, d: i32) -> Msg {
    let all = [Src::All, Src::Hearth, Src::Flat, Src::Image];
    let i = all.iter().position(|s| *s == here_src(a)).unwrap_or(0) as i32;
    Msg::One(M::Src(all[((i + d).rem_euclid(4)) as usize]))
}

/// The controller view: the same top bar, the page drawn for a TV (the Flatpak page as big cards, four to a row),
/// and the buttons along the bottom.
pub fn pad_frame(a: &App) -> E<'_, Msg> {
    let p = a.p;
    let tn = tone(&p);
    let body: E<Msg> = match &a.page {
        Page::Flatpak => flatpak_pad(a),
        Page::Settings => settings(a),
        Page::Library => library(a),
        Page::FlatApp(id) => flat_app(a, id),
        Page::AppImage => appimage(a),
        Page::HubApp(s) => hub_app(a, s),
        Page::Find(w) => find(a, w),
        _ => home(a),
    };
    // Looking for updates and every update under way, on top (as with the mouse).
    let body: E<Msg> = match crate::w11::updating_strip(a) {
        Some(strip) => column![container(strip).padding(look::pad(0.0, 0.0, z(16.0), 0.0)), body].into(),
        None => body,
    };
    let first = match &a.page {
        Page::Flatpak | Page::Home => "Get",
        Page::Settings => "Toggle",
        Page::Library => "Update",
        _ => "Select",
    };
    let hints = look::hints(&p, vec![look::hint(&p, "A", first), look::hint(&p, "B", "Back"), look::hint(&p, "X", "About it"), look::hint(&p, "Y", "Search")], vec![look::hint2(&p, "LB", "RB", "Everything, Hearth, Flatpak, AppImage")]);
    let col = here_src(a).colour();
    let page = scrollable(container(body).padding(look::pad(z(20.0), z(56.0), z(40.0), z(56.0))).width(Length::Fill)).height(Length::Fill);
    container(with_glow(col, column![top_bar(a), page, hints].into())).width(Length::Fill).height(Length::Fill).style(look::bx(tn.page, 0.0, None)).into()
}

fn flatpak_pad(a: &App) -> E<'_, Msg> {
    let p = a.p;
    let tn = tone(&p);
    if !a.one.prefs.flathub {
        return source_off(a, "Flatpak", "Flathub is off in Store settings, so no Flatpaks are shown or looked up.", "flathub");
    }
    let cur = if a.one.flat_cat.is_empty() { "Everything" } else { a.one.flat_cat.as_str() };
    let mut head = Row::new().spacing(z(12.0)).align_y(iced::Center).push(title("Flatpak", f(72.0), tn.text)).push(gap(z(30.0), 1.0));
    for n in std::iter::once("Everything").chain(fh::CATEGORIES.iter().map(|(n, _)| *n)) {
        let on = cur == n;
        let c = container(tm(n.to_string(), f(20.0), if on { INK } else { Pal::mix(tn.text, tn.muted, 0.2) })).padding(look::pad(z(12.0), z(24.0), z(12.0), z(24.0))).style(source_surface(a.p, if on { Color::from_rgb8(0xf2, 0xee, 0xe8) } else { Pal::a(Color::WHITE, 0.04) }, if on { INK } else { tn.muted }, z(26.0), Some((tn.line, 1.0))));
        head = head.push(fring(a, &format!("cat:{n}"), z(26.0), click(c, Some(Msg::One(M::FlatCat(n.to_string()))))));
    }
    let list = flat_list(a);
    let mut grid = Column::new().spacing(z(22.0));
    for chunk in list.iter().take(12).collect::<Vec<_>>().chunks(4) {
        let mut r = Row::new().spacing(z(22.0));
        for x in chunk {
            let action: E<Msg> = if let Some(w) = a.one.work.iter().find(|(k, _)| k.ends_with(&format!(":{}", x.id))).map(|(_, w)| w) {
                working(&p, w)
            } else if a.one.flat_ups.iter().any(|u| u.id == x.id) {
                container(tb("Update ready", f(16.0), look::ink())).padding(look::pad(z(8.0), z(18.0), z(8.0), z(18.0))).style(look::bx(look::accent(), z(8.0), None)).into()
            } else if a.one.flat_have.iter().any(|h| h.id == x.id) {
                installed_chip(&p)
            } else if a.one.flat_unknown {
                flat_unknown_btn(&p)
            } else if a.focus == format!("fp:{}", x.id) {
                get_btn(a.p, COBALT, "Get", false, Some(Msg::One(M::FlatGet(x.id.clone()))))
            } else {
                look::btn(&p, "Get", look::B::Normal, false, false, Some(Msg::One(M::FlatGet(x.id.clone()))))
            };
            let card = container(column![icon(a, &x.icon, &x.name, COBALT, z(116.0)), gap(1.0, z(14.0)), title2(x.name.clone(), f(30.0), tn.text), t1(x.summary.clone(), f(17.0), tn.muted), gap(1.0, z(8.0)), action].spacing(z(4.0)))
                .padding(z(30.0))
                .width(Length::Fill)
                .style(look::bx(if a.focus == format!("fp:{}", x.id) { Pal::mix(tn.card, COBALT, 0.12) } else { tn.card }, z(22.0), Some((tn.line, 1.0))));
            r = r.push(container(fring(a, &format!("fp:{}", x.id), z(22.0), click(card, Some(Msg::One(M::OpenFlat(x.id.clone())))))).width(Length::FillPortion(1)));
        }
        for _ in chunk.len()..4 {
            r = r.push(Space::new().width(Length::FillPortion(1)));
        }
        grid = grid.push(r);
    }
    if list.is_empty() {
        grid = grid.push(t(if a.one.flat_tried { "Flathub couldn't be reached, or nothing matches." } else { "Looking it up on Flathub…" }, f(18.0), tn.muted));
    }
    column![head, gap(1.0, z(30.0)), grid].into()
}
