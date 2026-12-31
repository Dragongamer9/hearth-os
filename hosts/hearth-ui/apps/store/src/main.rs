//! The Hearth Store (hearth-store-app), Hearth OS 1.16, Fedora edition: the owner's own apps that aren't part of
//! Hearth OS, installed as AppImages in your home folder, updated, checked and repaired, uninstalled; the apps built
//! into Hearth shown as "Built in". Built exactly to the approved mockups (docs/mockups/hearth-store, checklist
//! docs/mockups/checklists/hearth-store.md) and the plan in docs/HEARTH-STORE.md.
//!
//! Light at rest: nothing polls. It looks for updates when it opens (at most every 15 minutes) and the daily check is a
//! separate small run from a user timer (`--check`, hearth-store-check.timer). A download's progress is read only while
//! it runs; the controller look's clock wakes once a minute. Opening it writes none of your settings.
//!
//! Mouse, keyboard and controller: arrows / the D-pad move the focus, Enter / A presses, Esc / B goes back, Ctrl+F / Y
//! searches (on an app or update: what's new), X updates all, Ctrl+Page Up / Down and LB / RB change pages, ☰ opens
//! an app's ⋯ menu.

mod boot_checks;
mod finish_setup;
mod look;
mod one;
mod pad;
mod bar;
mod signin_live;
mod theirs;
mod theirs_ui;
mod update_all;
mod view;
mod w11;

use hearth_store::catalog::{self, Catalog, Entry, Kind};
use hearth_store::check;
use hearth_store::deb;
use hearth_store::files::{self, Check, Installed};
use hearth_store::net::{self, Cancel, Fail};
use hearth_store::parts;
use hearth_store::prefs::{self, Prefs};
use hearth_store::release::{self, Rel, Seen};
use hearth_store::steam;
use hearth_store::system::{self, SysState};
use std::sync::{Arc, Mutex};
use hearth_store::{app_newer, paths};
use hearth_ui::app::{self, win};
use hearth_ui::run;
use hearth_ui::Pal;
use iced::keyboard::{key::Named, Event as KEvent, Key};
use iced::widget::{image, operation};
use iced::{Subscription, Task};
use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

pub const SEARCH_ID: &str = "store-search";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Page {
    Home,
    /// The Windows 11 Store's rail (store-win11): every app with filter pills, and the test versions.
    Apps,
    Tests,
    Yours,
    Updates,
    BuiltIn,
    Settings,
    /// Library › Hearth OS (store-everything/store-2): the system underneath and its updates.
    System,
    App(String),
    Work,
    Repair(String),
    /// The Store as the only store on the PC (hearth-store-one-store): Flathub's apps, one of them, AppImageHub's,
    /// one of them, one search across the three stores, and the Library with every store's updates.
    Flatpak,
    FlatApp(String),
    AppImage,
    HubApp(String),
    Find(String),
    Library,
    /// A category from every place together (theirs.rs; "": all of them).
    Cat(String),
}

/// The pages in the sidebar (and LB / RB's order).
pub const PAGES: [Page; 5] = [Page::Home, Page::Yours, Page::Updates, Page::BuiltIn, Page::Settings];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobKind {
    Install,
    Update,
    Repair,
}

/// An install, update or repair that's running (or just ended).
#[derive(Debug, Clone)]
pub struct Job {
    pub id: String,
    pub kind: JobKind,
    /// 0 download, 1 check, 2 close the app, 3 put it in place, 4 the menu entry (and open it again), 5 done.
    pub step: u8,
    pub got: u64,
    pub total: u64,
    pub t0: Instant,
    pub from: String,
    pub rel: Rel,
    pub cancel: Cancel,
    pub error: String,
    pub was_running: bool,
    /// The old version was kept (.previous) until the new one has started.
    pub kept: bool,
    pub details: bool,
    /// CI's still picture of a download under way (--demo-progress, only with HEARTH_STORE_FIXTURE).
    pub demo: Option<f32>,
}

impl Job {
    pub fn done(&self) -> bool {
        self.step >= 5
    }
    /// Cancel works until the new version is put in place.
    pub fn can_cancel(&self) -> bool {
        self.step < 3 && self.error.is_empty()
    }
}

#[derive(Debug, Clone)]
pub struct Repair {
    pub id: String,
    pub check: Option<Check>,
    pub fixing: bool,
    pub said: String,
    pub got: u64,
    pub cancel: Cancel,
    pub every_file: bool,
}

#[derive(Debug, Clone)]
pub struct Uninst {
    pub id: String,
    pub keep: bool,
    pub size: Option<u64>,
    pub focus: u8,
}

#[derive(Debug, Clone)]
pub enum Msg {
    /// Describe it and its blocks (hearth_ui::describe, hearth_ui::blocks; every Hearth app has them)
    Describe(hearth_ui::describe::DMsg),
    /// The new window's pages and their work (one.rs).
    One(one::M),
    /// The Store in the style of Brackhorn Desktop's own apps (theirs.rs).
    Th(theirs::M),
    /// Edit layout right there (a right-click on a part, Store settings' Edit layout): Arrange on this block page, with
    /// this part picked
    EditAt(&'static str, Option<&'static str>),
    Theme,
    Key(KEvent),
    Pad(pad::Button),
    Drag,
    Maximize,
    Minimize,
    Close,
    Resize(iced::window::Direction),
    Go(Page),
    Back,
    Focus(String),
    OpenApp(String),
    Launch(String),
    Start(String, JobKind),
    Metered(String, JobKind, bool),
    UpdateAll,
    /// A frame of the looking/updating animation, and the quick updates' download sizes.
    Spin,
    Cancel,
    Downloaded(Result<(), Fail>),
    Tick,
    Verified(Result<(), String>),
    Closed(bool),
    Placed(Result<bool, String>),
    Started(bool),
    RepairOpen(String),
    RepairChecked(Check),
    RepairNow,
    Repaired(Result<String, String>),
    EveryFile,
    AskUninstall(String),
    DataSize(u64),
    DlgKeep,
    DlgCancel,
    DlgUninstall,
    Uninstalled(String, Result<usize, String>),
    Menu,
    ShowFiles(String),
    ReleasePage(String),
    ToggleNew(String),
    Search(String),
    SearchFocus,
    SetDaily(bool),
    SetFlag(&'static str, bool),
    OpenFlathub,
    OpenFolder,
    OpenHearthUpdates,
    /// A page of Settings (hearth-settings-app --page <id>): a built-in part's own page (Hearth Link: "link").
    OpenSettings(String),
    TryAgain,
    Checked(Box<Seen>, bool),
    Reconciled(String, Option<Installed>),
    Pictures(String, Vec<(String, String)>),
    Clock,
    Details,
    /// Quick updates (parts.rs): update, back to the built-in one, try a copy that failed again, and when it's done.
    PartUpdate(String),
    /// The "Session isn't used yet" card's button, and `--show signin`: Session's page with the question open.
    SigninOpen,
    FitSeen(signin_live::Fit),
    SigninAsk,
    SigninCancel,
    SigninConfirm,
    SigninDone(Result<bool, String>),
    /// The sign-in helper is older than the Session update's: put the new one in (the same admin step as Set up).
    SigninUpdate,
    /// The Store's Session stopped twice at sign-in: let the next sign-in try it again (the crash guard goes).
    SigninRetry,
    /// Store › Boot checks (boot_checks.rs): turn the fixed boot check on, or put the built-in one back.
    BootAsk(bool),
    BootCancel,
    BootConfirm,
    BootDone(Result<bool, String>),
    /// Get a test version (Mantel in Rust): it isn't an update to anything built in.
    PartGet(String),
    PartRemove(String),
    PartRetry(String),
    PartDone(String, Result<String, String>),
    /// An update put in (with how long Mantel's desktop took to come back), then PartDone
    PartUpdated(String, Result<(String, Option<u64>), String>),
    /// Apps' filter pills, Library's Apps / Hearth parts / Tests (store-win11)
    Filter(String),
    LibTab(String),
    /// Settings › Where apps go › Change…: pick a folder, then every app moves there.
    AppsDir,
    AppsDirPicked(Option<std::path::PathBuf>),
    AppsDirMoved(Result<String, String>),
    /// The system underneath (Library › Hearth OS, store-everything): look, Get it now, Pause, the switch, restart.
    SysLook(bool),
    SysSeen(Option<SysState>),
    SysGet,
    SysPause,
    SysAuto(bool),
    SysAutoDone(Result<bool, String>),
    SysLater,
    SysRestart,
    /// Hearth parts' filter pills (store-1)
    PartsFilter(String),
    /// Steam from Valve (steam.rs): get it, how it went, and what this PC misses for it.
    SteamGet,
    SteamDone(Result<String, String>),
    SteamMissing(Vec<String>),
    /// Decky plugins: what's there and newer (hearth-decky), and getting them
    DeckySeen(BTreeMap<String, (String, String)>),
    DeckyUpdate,
    DeckyDone(Result<(), String>),
    /// System parts: hearth-system-part's status
    SysParts(BTreeMap<String, parts::Have>),
    Noop,
}

/// A system update downloading (hearth-admin update, read line by line on its own thread).
#[derive(Debug, Clone, Default)]
pub struct SysProg {
    pub pct: f32,
    pub done: u64,
    pub total: u64,
    pub desc: String,
    /// Some when it ended: Ok (staged, or nothing new), Err (what went wrong / paused)
    pub end: Option<Result<(), String>>,
    pub paused: bool,
    /// CI's still picture (only with the pretend world)
    pub demo: bool,
}

/// An update done in this window (Library, updating: "Mantel 1.18.1 · Installed · your desktop came back…").
#[derive(Debug, Clone)]
pub struct DoneNow {
    pub id: String,
    pub title: String,
    pub line: String,
}

pub struct App {
    pub describe: hearth_ui::describe::Describe,
    pub p: Pal,
    pub cat: Catalog,
    pub seen: Seen,
    pub prefs: Prefs,
    pub inst: BTreeMap<String, Installed>,
    /// AppImages the Store installed whose file isn't on this PC any more (its record is, its file isn't): not
    /// installed (red flag 18); they need repair, which gets the file again.
    pub lost: BTreeSet<String>,
    pub checking: bool,
    pub page: Page,
    pub trail: Vec<Page>,
    pub focus: String,
    pub menu: bool,
    pub menu_at: usize,
    pub dlg: Option<Uninst>,
    pub signin_confirm: Option<bool>,
    pub signin_busy: bool,
    /// What a Chromebook's speakers and touchscreen need (hearth-machine-fit status), looked at when the Store opens.
    pub fit: signin_live::Fit,
    pub boot_confirm: Option<bool>,
    pub boot_busy: bool,
    pub shown_new: BTreeSet<String>,
    pub hidden_new: BTreeSet<String>,
    pub job: Option<Job>,
    pub repair: Option<Repair>,
    pub search: String,
    pub pad: bool,
    pub pad_fixed: bool,
    pub note: String,
    pub note_bad: bool,
    pub hearth: String,
    pub edition: String,
    pub now: i64,
    /// Pictures on this PC (cache): url → its picture.
    pub pics: BTreeMap<String, image::Handle>,
    /// The apps are being moved to another folder (Settings › Where apps go).
    pub moving: bool,
    /// Built-in apps that are here (their program exists).
    pub here: BTreeSet<String>,
    /// Update all is going through the updates one after another.
    pub all: bool,
    /// Quick updates being installed: bytes downloaded so far, by the entry's id (the bars in every page's head).
    pub part_got: BTreeMap<String, u64>,
    /// The looking-for-updates and putting-in-place animation (0..1, round and round), while there's something to show.
    pub spin: f32,
    /// Quick updates installed in your home folder (by the entry's id), and the ones being worked on.
    pub parts: BTreeMap<String, parts::Have>,
    pub part_busy: BTreeSet<String>,
    /// Apps' filter ("" all) and Library's list ("" apps), store-win11
    pub filter: String,
    pub lib_tab: String,
    /// The system underneath (bootc's view through hearth-admin), its download, and whether it downloads by itself.
    pub sys: Option<SysState>,
    pub sys_looking: bool,
    pub sys_job: Option<Arc<Mutex<SysProg>>>,
    pub sys_auto: bool,
    pub sys_base: String,
    /// Later on "ready for your next restart" (until the Store opens again)
    pub sys_later: bool,
    pub done_now: Vec<DoneNow>,
    pub parts_filter: String,
    pub decky: BTreeMap<String, (String, String)>,
    pub decky_busy: bool,
    pub sys_parts: BTreeMap<String, parts::Have>,
    /// Versions hearth-part found can't run on this PC (part → version): not offered again.
    pub refused: BTreeMap<String, String>,
    /// Flatpak and AppImage: what's on Flathub and AppImageHub, what's here, what's being done (one.rs).
    pub one: one::One,
    pub th: theirs::Th,
    /// Steam's Get: how far it is, whether the last try failed, and what this PC misses for it.
    pub steam_far: steam::Far,
    pub steam_failed: bool,
    pub steam_missing: Vec<String>,
}

/// Where an app is: what its buttons say and do.
#[derive(Debug, Clone, PartialEq)]
pub enum State {
    BuiltIn,
    Coming,
    /// Not installed, a release to install (or offline: what was seen).
    Get(Rel),
    UpToDate(Installed),
    /// Installed and a newer release (Update; for an app that updates itself: Open to update).
    Ready(Installed, Rel),
}

/// A Store app (one of Hearth's apps that isn't in this Hearth OS) on this PC: Get until its Store copy is here, then
/// installed (Open), with Update when a newer copy for this Hearth OS is out. Not made for this Hearth OS: coming.
pub fn store_state(p: &catalog::Part, have: Option<&parts::Have>, hearth: &str) -> State {
    let rel = Rel { version: p.version.clone(), url: p.url.clone(), size: p.size, sha256: p.sha256.clone(), notes: p.notes.clone(), ..Default::default() };
    // A part.json whose program is gone isn't installed (red flag 18): Repair (a Get) puts it back.
    match have.filter(|h| !h.missing) {
        None if parts::fits(&p.os, hearth) => State::Get(rel),
        None => State::Coming,
        Some(h) => {
            let i = Installed { version: h.version.clone(), size: p.size, when: h.installed, ..Default::default() };
            match parts::store_offer(p, Some(h), hearth) {
                Some(_) => State::Ready(i, rel),
                None => State::UpToDate(i),
            }
        }
    }
}

fn this_pc() -> (String, String) {
    hearth_store::this_pc()
}

/// The built-in entries really on this PC (looked at by catalog::look_here).
fn here_ids(apps: &[Entry]) -> BTreeSet<String> {
    apps.iter().filter(|e| e.kind == Kind::BuiltIn && e.here == catalog::Here::Yes).map(|e| e.id.clone()).collect()
}

fn which(cmd: &str) -> bool {
    let first = cmd.split_whitespace().next().unwrap_or("");
    if first.is_empty() {
        return false;
    }
    if first.contains('/') {
        return std::path::Path::new(first).exists();
    }
    std::env::var_os("PATH").map(|p| std::env::split_paths(&p).any(|d| d.join(first).is_file())).unwrap_or(false)
}

fn page_of(s: &str) -> Page {
    match s {
        "yours" | "your-apps" => Page::Yours,
        "updates" | "library" => Page::Updates,
        "apps" => Page::Apps,
        "tests" => Page::Tests,
        "built-in" | "builtin" | "parts" | "hearth-parts" => Page::BuiltIn,
        "system" | "hearth-os" | "library-hearth-os" => Page::System,
        "settings" => Page::Settings,
        "work" | "updating" => Page::Work,
        x if x.starts_with("app:") => Page::App(x[4..].to_string()),
        x if x.starts_with("repair:") => Page::Repair(x[7..].to_string()),
        "flatpak" => Page::Flatpak,
        "appimage" => Page::AppImage,
        "store-library" => Page::Library,
        x if x.starts_with("cat:") => Page::Cat(x[4..].to_string()),
        x if x.starts_with("flatpak:") => Page::FlatApp(x[8..].to_string()),
        x if x.starts_with("appimage:") => Page::HubApp(x[9..].to_string()),
        x if x.starts_with("find:") => Page::Find(x[5..].to_string()),
        _ => Page::Home,
    }
}

impl App {
    fn new() -> (App, Task<Msg>) {
        let cat = catalog::load();
        let (hearth, edition) = this_pc();
        // Each built-in one that's really on this PC, looked at live (catalog::look_here; read_installed looks again).
        let here = here_ids(&cat.apps);
        let mut a = App {
            describe: hearth_ui::describe::Describe::new("store", "Hearth Store").with_pages(view::BLOCKS).with_kit(&view::KIT),
            p: theirs::pal(hearth_ui::theme::load()),
            seen: release::read_seen(),
            prefs: prefs::load(),
            inst: BTreeMap::new(),
            lost: BTreeSet::new(),
            checking: false,
            page: Page::Home,
            trail: Vec::new(),
            focus: String::new(),
            menu: false,
            menu_at: 0,
            dlg: None,
            signin_confirm: None,
            signin_busy: false,
            fit: signin_live::Fit::default(),
            boot_confirm: None,
            boot_busy: false,
            shown_new: BTreeSet::new(),
            hidden_new: BTreeSet::new(),
            job: None,
            repair: None,
            search: String::new(),
            pad: false,
            pad_fixed: app::flag("--controller") || app::flag("--mouse"),
            note: String::new(),
            note_bad: false,
            hearth,
            edition,
            now: files::now(),
            pics: BTreeMap::new(),
            moving: false,
            here,
            all: false,
            part_got: BTreeMap::new(),
            spin: 0.0,
            parts: BTreeMap::new(),
            part_busy: BTreeSet::new(),
            filter: String::new(),
            lib_tab: String::new(),
            sys: None,
            sys_looking: false,
            sys_job: None,
            sys_auto: system::auto_on(),
            sys_base: system::base_name(),
            sys_later: false,
            done_now: Vec::new(),
            parts_filter: String::new(),
            decky: BTreeMap::new(),
            decky_busy: false,
            sys_parts: parts::system_status(),
            refused: BTreeMap::new(),
            th: theirs::Th { most: theirs::STEP, ..Default::default() },
            one: one::One { flat_held: Some(Vec::new()), ..Default::default() },
            steam_far: Default::default(),
            steam_failed: false,
            steam_missing: Vec::new(),
            cat,
        };
        pad::PAD_LOOK.store(a.pad, std::sync::atomic::Ordering::Relaxed);
        a.read_installed();
        let mut tasks = vec![a.reconcile(), look_fit(), Task::done(Msg::SysLook(false)), Task::perform(net::off(parts::decky_status), |m| Msg::DeckySeen(m.unwrap_or_default()))];
        // Flathub's and AppImageHub's lists and what's installed from them, in the background (one.rs)
        a.one.prefs = prefs::sources();
        a.one.verified_only = a.one.prefs.verified_only;
        a.one.scope = Some(if a.one.prefs.everyone { hearth_store::flathub::Scope::Everyone } else { hearth_store::flathub::Scope::Me });
        a.one.flat_loading = a.one.prefs.flathub;
        a.one.hub_loading = a.one.prefs.appimagehub;
        tasks.push(one::start(&a));
        tasks.push(theirs::look_again());
        // The only store on this PC: Flatpak and AppImage files open here; AppImages waiting for Game Mode go in now
        // if Steam is closed (not in CI's pretend world).
        if paths::fixture().is_none() {
            let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_else(|_| "hearth-store-app".into());
            tasks.push(Task::perform(net::off(move || {
                let _ = hearth_store::opens::register(&exe);
                hearth_store::appimagehub::add_waiting();
            }), |_| Msg::Clock));
        }
        if let Some(o) = app::arg("--open") {
            tasks.push(one::update(&mut a, one::M::Open(o)));
        }
        // CI's pictures of updating (only with the pretend world): a system download under way, parts just done.
        if paths::fixture().is_some() {
            if let Some(x) = app::arg("--demo-system") {
                let n: Vec<u64> = x.split(':').filter_map(|s| s.parse().ok()).collect();
                let (got, total) = (n.first().copied().unwrap_or(148) * 1_000_000, n.get(1).copied().unwrap_or(214) * 1_000_000);
                a.sys_job = Some(Arc::new(Mutex::new(SysProg { pct: 100.0 * got as f32 / total.max(1) as f32, done: got, total, desc: "Downloading what changed".into(), demo: true, ..Default::default() })));
            }
            if let Some(x) = app::arg("--demo-done") {
                for id in x.split(',') {
                    if let Some(e) = a.cat.apps.iter().find(|e| e.id == id).cloned() {
                        let v = e.part.as_ref().map(|p| p.version.clone()).unwrap_or_default();
                        a.done_now.push(DoneNow { id: e.id.clone(), title: format!("{} {v}", e.short), line: done_line(&e, Some(2)) });
                    }
                }
            }
        }
        if let Some(pg) = app::arg("--page") {
            let pg = page_of(&pg);
            match pg.clone() {
                Page::FlatApp(id) => tasks.push(one::update(&mut a, one::M::OpenFlat(id))),
                Page::Find(w) => tasks.push(one::update(&mut a, one::M::FindWord(w))),
                Page::Library => tasks.push(one::update(&mut a, one::M::Library)),
                Page::Cat(_) => tasks.push(theirs::update(&mut a, theirs::M::Side(pg.clone()))),
                _ => {}
            }
            tasks.push(a.go(pg));
        } else {
            a.focus = view::first_target(&a);
        }
        // The check when the Store opens: at most every 15 minutes (what was seen is shown meanwhile).
        if a.now - a.seen.checked > 15 * 60 || paths::fixture().is_some() {
            tasks.push(a.check_now());
        }
        if let Some(id) = app::arg("--app") {
            tasks.push(a.go(Page::App(id)));
        }
        match app::arg("--show").as_deref() {
            Some("menu") => {
                a.menu = true;
                a.menu_at = 0;
            }
            Some("find") => a.one.find_open = true,
            Some("signin") => tasks.push(update(&mut a, Msg::SigninOpen)),
            Some(x) if x.starts_with("uninstall:") => tasks.push(update(&mut a, Msg::AskUninstall(x[10..].to_string()))),
            _ => {}
        }
        // CI's picture of a download under way (only with the pretend world).
        if let (Some(id), Some(pct)) = (app::arg("--demo-progress-app"), app::arg("--demo-progress")) {
            if paths::fixture().is_some() {
                a.demo_job(&id, pct.parse().unwrap_or(62.0) / 100.0);
            }
        }
        // CI's picture of looking for updates with two quick updates under way (only with the pretend world).
        if app::flag("--demo-updating") && paths::fixture().is_some() {
            a.checking = true;
            a.spin = 0.45;
            let ids: Vec<(String, u64)> = a.cat.apps.iter().filter_map(|e| e.part.as_ref().map(|p| (e.id.clone(), p.size))).take(2).collect();
            for (k, (id, size)) in ids.into_iter().enumerate() {
                a.part_busy.insert(id.clone());
                if k == 0 {
                    a.part_got.insert(id, size * 2 / 5);
                }
            }
        }
        if let Some(fx) = app::arg("--focus") {
            a.focus = fx;
        }
        if app::flag("--expand-all") {
            for e in &a.cat.apps {
                a.shown_new.insert(e.id.clone());
            }
        }
        (a, Task::batch(tasks))
    }

    pub fn entry(&self, id: &str) -> Option<&Entry> {
        self.cat.apps.iter().find(|e| e.id == id)
    }

    pub fn offline(&self) -> bool {
        self.seen.offline
    }

    pub fn state(&self, e: &Entry) -> State {
        match e.kind {
            Kind::BuiltIn => State::BuiltIn,
            Kind::Coming => State::Coming,
            // (a copy that can't run here, found out when it was tried: said on its page, never a Get that fails again)
            Kind::Store if !e.cant.is_empty() && !self.got(e) => State::Coming,
            Kind::Steam => match self.inst.get(&e.id) {
                Some(i) => State::UpToDate(i.clone()),
                None => State::Get(steam::offer()),
            },
            Kind::Store => match e.part.as_ref() {
                Some(p) => store_state(p, self.parts.get(&e.id), &self.hearth),
                None => State::Coming,
            },
            Kind::Install => {
                let rel = self.seen.rel_of(e);
                match (self.inst.get(&e.id), rel) {
                    (Some(i), Some(r)) if app_newer(&r.version, &i.version, &e.old_numbers_up_to) => State::Ready(i.clone(), r),
                    (Some(i), _) => State::UpToDate(i.clone()),
                    (None, Some(r)) if parts::also().not_yet.get(&e.id).is_some_and(|(v, _)| !hearth_store::newer(&r.version, v)) => State::Coming,
                    (None, Some(r)) => State::Get(r),
                    (None, None) => State::Coming,
                }
            }
        }
    }

    /// Updates ready (the sidebar's count, Update all).
    pub fn ready(&self) -> Vec<(Entry, Installed, Rel)> {
        self.cat.apps.iter().filter_map(|e| match self.state(e) {
            State::Ready(i, r) => Some((e.clone(), i, r)),
            _ => None,
        }).collect()
    }

    /// A quick update to offer for this entry (made for this Hearth OS, newer than what runs).
    pub fn part_offer(&self, e: &Entry) -> Option<catalog::Part> {
        // A Store app's update is its own (state: Update), never a quick update to something built in.
        // Nor one for what can't work on this Hearth (its page says why).
        if e.kind == Kind::Store || !e.cant.is_empty() {
            return None;
        }
        e.part.as_ref().filter(|p| self.refused.get(&p.id) != Some(&p.version)).and_then(|p| {
            if p.system {
                // A system part: what hearth-system-part has (made for this Hearth OS), else the built-in one.
                let h = self.sys_parts.get(&p.id).filter(|h| !h.os.is_empty()).map(|h| parts::Have { os: self.hearth.clone(), ..h.clone() });
                if e.test {
                    return parts::test_offer(p, h.as_ref(), &self.hearth).cloned();
                }
                return parts::offer(p, h.as_ref(), &self.hearth).cloned();
            }
            if e.test { parts::test_offer(p, self.parts.get(&e.id), &self.hearth).cloned() } else { parts::offer(p, self.parts.get(&e.id), &self.hearth).cloned() }
        })
    }

    /// It's on this PC: an app the Store installed (an AppImage, or a Store app's copy whose program is really there:
    /// a part.json alone isn't an app).
    pub fn got(&self, e: &Entry) -> bool {
        self.inst.contains_key(&e.id) || (e.kind == Kind::Store && self.parts.get(&e.id).map(|h| !h.missing).unwrap_or(false))
    }

    /// A Store app whose part.json is here but whose program isn't, or an AppImage whose record is here but whose
    /// file isn't: not installed, it needs repair (Repair gets it again).
    pub fn broken_copy(&self, e: &Entry) -> bool {
        (e.kind == Kind::Store && self.parts.get(&e.id).map(|h| h.missing).unwrap_or(false)) || (e.kind == Kind::Install && self.lost.contains(&e.id))
    }

    /// The word on its Get button: Repair when what's left of it is here but it can't run.
    pub fn get_word(&self, e: &Entry, plain: &'static str) -> &'static str {
        if e.kind == Kind::Steam && self.steam_failed {
            "Try again"
        } else if self.broken_copy(e) {
            "Repair"
        } else {
            plain
        }
    }

    /// The version of a Hearth part in use now (the Hearth parts page): the Store's copy, the system part, the Decky
    /// plugin's, or what it comes with; else the Hearth OS it came with.
    pub fn part_version(&self, e: &Entry) -> String {
        if !e.decky.is_empty() {
            if let Some((v, _)) = self.decky.get(&e.decky).filter(|(v, _)| !v.is_empty()) {
                return v.clone();
            }
        }
        if let Some(p) = &e.part {
            if p.system {
                if let Some(h) = self.sys_parts.get(&p.id).filter(|h| !h.os.is_empty() && !h.gave_up()) {
                    return h.version.clone();
                }
            } else {
                let v = parts::running(self.parts.get(&e.id), &self.hearth);
                return if v == self.hearth { parts::built_in(&p.id, &self.hearth) } else { v };
            }
        }
        if !e.with.is_empty() && e.with != "system" {
            if let Some(c) = self.cat.apps.iter().find(|x| x.id == e.with || x.part.as_ref().map(|p| p.id == e.with).unwrap_or(false)) {
                if c.id != e.id {
                    return self.part_version(c);
                }
            }
        }
        self.hearth.clone()
    }

    /// What's installed of an entry's part: the system part's (root-owned) or the copy in your home folder.
    pub fn have_of(&self, e: &Entry) -> Option<parts::Have> {
        match e.part.as_ref() {
            Some(p) if p.system => self.sys_parts.get(&p.id).cloned(),
            _ => self.parts.get(&e.id).cloned(),
        }
    }

    /// A Decky plugin's newer version on offer (after a look).
    pub fn decky_offer(&self, e: &Entry) -> Option<String> {
        self.decky.get(&e.decky).map(|(_, n)| n.clone()).filter(|n| !n.is_empty())
    }

    /// Every update ready on the Hearth parts page (quick updates and Decky plugins).
    pub fn parts_ready(&self) -> usize {
        self.part_offers().len() + self.cat.apps.iter().filter(|e| !e.decky.is_empty() && self.decky_offer(e).is_some()).count()
    }

    pub fn sys_prog(&self) -> Option<SysProg> {
        self.sys_job.as_ref().and_then(|j| j.lock().ok().map(|g| g.clone()))
    }

    /// Every quick update ready (Updates, Update all, the sidebar's count).
    pub fn part_offers(&self) -> Vec<(Entry, catalog::Part)> {
        self.cat.apps.iter().filter_map(|e| self.part_offer(e).map(|p| (e.clone(), p))).collect()
    }

    fn read_installed(&mut self) {
        // Built-in ones: looked at again (the owner, Dec 10: "IF AN APP ISNT INSTALLED ON THE PC IS SHOULD NOT SHOW ITS
        // INSTALLED").
        catalog::look_here(&mut self.cat.apps);
        self.here = here_ids(&self.cat.apps);
        self.sys_parts = parts::system_status();
        self.parts.clear();
        for e in self.cat.apps.iter() {
            let have = e.part.as_ref().and_then(|p| if p.system && e.kind == Kind::Store { self.sys_parts.get(&p.id).map(|h| parts::Have { missing: h.os.is_empty(), os: p.os.clone(), ..h.clone() }) } else { parts::have(&p.id) });
            if let Some(h) = have {
                self.parts.insert(e.id.clone(), h);
            }
        }
        self.refused.clear();
        for e in self.cat.apps.iter_mut() {
            let Some(p) = e.part.as_ref() else { continue };
            let no = parts::refused(&p.id).filter(|(v, _)| *v == p.version);
            if e.kind == Kind::Store {
                e.cant = no.as_ref().map(|(v, why)| format!("{} {v} can't run on this Hearth: {why}. The next version is offered when it's out.", e.name)).unwrap_or_default();
            }
            if let Some((v, _)) = no {
                self.refused.insert(p.id.clone(), v);
            }
        }
        self.inst.clear();
        self.lost.clear();
        if self.cat.apps.iter().any(|e| e.kind == Kind::Steam) {
            if let Some(i) = steam::installed() {
                self.inst.insert(steam::ID.into(), i);
            }
        }
        for e in self.cat.apps.iter().filter(|e| e.kind == Kind::Install) {
            // installed only when its file is really here, not only the Store's record of it
            match files::installed_here(e) {
                Ok(i) => {
                    self.inst.insert(e.id.clone(), i);
                }
                Err(true) => {
                    self.lost.insert(e.id.clone());
                }
                Err(false) => {}
            }
        }
    }

    /// Apps that update themselves: when their file changed, which version is it now? (Read once, off the window's
    /// thread, and recorded, so the Store just shows the new version.) Also: the version kept from before an update
    /// goes once the new one is running.
    fn reconcile(&self) -> Task<Msg> {
        let mut tasks = Vec::new();
        for e in self.cat.apps.iter().filter(|e| e.kind == Kind::Install) {
            let Some(i) = self.inst.get(&e.id).cloned() else { continue };
            if i.deb {
                // A .deb whose old AppImage stayed (it hadn't opened yet when it was installed): it goes once it's open.
                if deb::old_here(e) {
                    let e2 = e.clone();
                    tasks.push(Task::perform(net::off(move || deb::drop_old(&e2)), |_| Msg::Tick));
                }
                continue;
            }
            if files::previous_file(e).exists() {
                let e2 = e.clone();
                tasks.push(Task::perform(net::off(move || {
                    if !files::running(&e2).is_empty() {
                        files::drop_previous(&e2);
                    }
                }), |_| Msg::Tick));
            }
            if !files::changed_since(e, &i) {
                continue;
            }
            let (e2, rel) = (e.clone(), self.seen.rel_of(e));
            let id = e.id.clone();
            tasks.push(Task::perform(
                net::off(move || {
                    let h = files::sha256_file(&files::app_file(&e2)).ok()?;
                    match rel {
                        Some(r) if r.sha256.eq_ignore_ascii_case(&h) => files::record(&e2, &r.version, &h, r.size, &r.url, &r.page).ok(),
                        _ => None,
                    }
                }),
                move |r| Msg::Reconciled(id.clone(), r.flatten()),
            ));
        }
        Task::batch(tasks)
    }

    fn check_now(&mut self) -> Task<Msg> {
        if self.checking {
            return Task::none();
        }
        self.checking = true;
        let cat = self.cat.clone();
        let test = self.prefs.test;
        let ago = paths::fixture().and_then(|f| std::fs::read_to_string(f.join("checked-ago")).ok()).and_then(|s| s.trim().parse::<i64>().ok());
        Task::perform(
            net::off(move || {
                let refreshed = check::refresh_catalog(&cat);
                let cat = if refreshed { catalog::load() } else { cat };
                let mut s = check::check_all(&cat, test);
                if let (Some(a), false) = (ago, s.offline) {
                    s.checked = files::now() - a;
                }
                let _ = release::write_seen(&s);
                (s, refreshed)
            }),
            |r| match r {
                Some((s, refreshed)) => Msg::Checked(Box::new(s), refreshed),
                None => Msg::Checked(Box::new(release::read_seen()), false),
            },
        )
    }

    pub fn go(&mut self, pg: Page) -> Task<Msg> {
        if pg != self.page {
            self.signin_confirm = None;
            self.boot_confirm = None;
        }
        self.menu = false;
        // Library's "done" rows are for the visit they happened in.
        if self.page == Page::Updates && pg != Page::Updates {
            self.done_now.clear();
        }
        if self.page != pg && !matches!(self.page, Page::Work) {
            self.trail.push(self.page.clone());
            if self.trail.len() > 20 {
                self.trail.remove(0);
            }
        }
        if PAGES.contains(&pg) {
            self.trail.clear();
        }
        self.page = pg.clone();
        self.note.clear();
        self.focus = view::first_target(self);
        match pg {
            Page::App(id) if self.entry(&id).is_some_and(|e| e.kind == Kind::Steam) => {
                // Looked at again each time its page opens: Steam can come and go without the Store.
                self.read_installed();
                Task::perform(net::off(steam::missing), |m| Msg::SteamMissing(m.unwrap_or_default()))
            }
            Page::App(id) => self.load_pictures(&id),
            Page::Repair(id) => update(self, Msg::RepairOpen(id)),
            _ => Task::none(),
        }
    }

    fn load_pictures(&mut self, id: &str) -> Task<Msg> {
        let Some(e) = self.entry(id).cloned() else { return Task::none() };
        if e.pictures.is_empty() {
            return Task::none();
        }
        let offline = self.offline();
        let id = id.to_string();
        Task::perform(
            net::off(move || {
                let dir = paths::pictures();
                let _ = std::fs::create_dir_all(&dir);
                let mut out = Vec::new();
                for (n, url) in e.pictures.iter().enumerate().take(3) {
                    let ext = if url.ends_with(".jpg") || url.ends_with(".jpeg") { "jpg" } else if url.ends_with(".webp") { "webp" } else { "png" };
                    let p = dir.join(format!("{}-{}.{ext}", e.id, n + 1));
                    if !p.exists() && !offline {
                        if let Ok(b) = net::fetch(url, 8_000_000, 30) {
                            let _ = files::write_atomic(&p, &b);
                        }
                    }
                    if p.exists() {
                        out.push((url.clone(), p.to_string_lossy().to_string()));
                    }
                }
                out
            }),
            move |r| Msg::Pictures(id.clone(), r.unwrap_or_default()),
        )
    }

    fn back(&mut self) -> Task<Msg> {
        if self.signin_confirm.take().is_some() {
            self.focus = "signin-action".into();
            return Task::none();
        }
        if self.boot_confirm.take().is_some() {
            self.focus = boot_checks::focus_after().into();
            return Task::none();
        }
        if self.menu {
            self.menu = false;
            return Task::none();
        }
        if self.dlg.is_some() {
            self.dlg = None;
            return Task::none();
        }
        let to = match &self.page {
            Page::Work => self.job.as_ref().map(|j| if j.kind == JobKind::Update { Page::Updates } else { Page::App(j.id.clone()) }).unwrap_or(Page::Home),
            Page::Repair(id) => Page::App(id.clone()),
            Page::App(id) => self.trail.pop().unwrap_or(if self.inst.contains_key(id) { Page::Yours } else { Page::Home }),
            _ => self.trail.pop().unwrap_or(Page::Home),
        };
        let keep = self.trail.clone();
        let t = self.go(to);
        self.trail = keep;
        t
    }

    fn say(&mut self, s: impl Into<String>, bad: bool) {
        self.note = s.into();
        self.note_bad = bad;
    }

    fn demo_job(&mut self, id: &str, frac: f32) {
        let Some(e) = self.entry(id).cloned() else { return };
        let rel = self.seen.rel_of(&e).unwrap_or_default();
        let total = rel.size.max(1);
        let from = self.inst.get(id).map(|i| i.version.clone()).unwrap_or_default();
        self.job = Some(Job {
            id: e.id.clone(),
            kind: if from.is_empty() { JobKind::Install } else { JobKind::Update },
            step: 0,
            got: (total as f32 * frac) as u64,
            total,
            t0: Instant::now(),
            from,
            rel,
            cancel: Cancel::default(),
            error: String::new(),
            was_running: false,
            kept: false,
            details: false,
            demo: Some(frac),
        });
        self.trail = vec![Page::Updates];
        self.page = Page::Work;
        self.focus = "cancel".into();
    }

    // ------------------------------------------------------------------ install / update
    fn start(&mut self, id: &str, kind: JobKind) -> Task<Msg> {
        if self.job.as_ref().map(|j| !j.done() && j.error.is_empty()).unwrap_or(false) {
            self.say("Another app is installing; this one can start when it's done.", true);
            return Task::none();
        }
        let Some(e) = self.entry(id).cloned() else { return Task::none() };
        // A Store app: Get and its updates install its Store copy (hearth-part, as a quick update does).
        if e.kind == Kind::Store {
            return Task::done(Msg::PartGet(id.to_string()));
        }
        if e.kind == Kind::Steam {
            return Task::done(Msg::SteamGet);
        }
        let Some(rel) = self.seen.rel_of(&e) else {
            self.say(format!("{} has no release to install yet.", e.name), true);
            return Task::none();
        };
        if self.offline() {
            self.say("You're offline: installing and updates wait until you're back online.", true);
            return Task::none();
        }
        if rel.sha256.len() != 64 {
            self.say(format!("{} {}'s release has no SHA-256 list, so the Store won't install it.", e.name, rel.version), true);
            return Task::none();
        }
        if e.deb.is_some() && signin_locked() {
            self.say(SIGNIN_LOCKED, true);
            return Task::none();
        }
        let from = self.inst.get(id).map(|i| i.version.clone()).unwrap_or_default();
        self.job = Some(Job {
            id: id.to_string(),
            kind,
            step: 0,
            got: 0,
            total: rel.size,
            t0: Instant::now(),
            from,
            rel: rel.clone(),
            cancel: Cancel::default(),
            error: String::new(),
            was_running: false,
            kept: false,
            details: false,
            demo: None,
        });
        // Update all stays on the page you're on (every update's bar is in the page's head); one app's own Update
        // opens its progress page.
        if !self.all && !theirs::stays(kind) {
            if self.page != Page::Work {
                self.trail.push(self.page.clone());
            }
            self.page = Page::Work;
            self.focus = "cancel".into();
        }
        let c = self.job.as_ref().map(|j| j.cancel.clone()).unwrap_or_default();
        let dest = files::part_file(&e);
        let url = rel.url.clone();
        Task::batch([Task::perform(net::off(move || net::download(&url, &dest, &c)), |r| Msg::Downloaded(r.unwrap_or(Err(Fail::Other("it stopped".into()))))), tick()])
    }

    fn job_entry(&self) -> Option<(Job, Entry)> {
        let j = self.job.clone()?;
        let e = self.entry(&j.id)?.clone();
        Some((j, e))
    }

    fn job_fail(&mut self, why: String) {
        self.all = false;
        if theirs::on() {
            let name = self.job_entry().map(|(_, e)| e.name).unwrap_or_default();
            self.say(format!("{name}: {why}"), true);
        }
        if let Some(j) = self.job.as_mut() {
            j.error = why;
        }
        self.focus = "back".into();
    }
}

/// The line under an update done in this window (store-everything/store-3).
pub fn done_line(e: &Entry, secs: Option<u64>) -> String {
    let pid = e.part.as_ref().map(|p| p.id.as_str()).unwrap_or("");
    if pid == "hearth-session" {
        // Red flag 14: an update that needs signing out says so, before (its page, "Updating…") and after; nothing
        // signs you out by itself.
        if signin_waits() {
            "Installed, not used yet · press Set up sign-in… once".into()
        } else {
            "Installed · used from your next sign-in; nothing signs you out".into()
        }
    } else if pid == boot_checks::PART {
        // Red flag 14: used from the next restart, after it's turned on (or updated) on its page; nothing restarts.
        "Downloaded · turn it on (or update it) on its Store page; used from your next restart".into()
    } else if pid == "mantel" || pid == "mantel-rust" {
        match secs {
            Some(s) => format!("Installed · your desktop came back in {s} s with the new one"),
            None => "Installed · your desktop starts again with the new one".into(),
        }
    } else if !e.decky.is_empty() {
        "Downloaded · Steam's Game Mode uses it from Decky's next start".into()
    } else if pid == "hearth-home-server-helper" {
        // system-parts.json: hearth-system-part runs hearth-home-server-services.service again with it
        "Installed · the home server's services started again with it".into()
    } else if e.part.as_ref().map(|p| p.system).unwrap_or(false) {
        "Installed · used from its next job, no restart".into()
    } else if pid == "hearth-store-app" {
        "Installed · used when you open the Store again".into()
    } else {
        "Installed · it opens with the new one next time".into()
    }
}

fn tick() -> Task<Msg> {
    Task::perform(run::after(400), |_| Msg::Tick)
}

fn clock() -> Task<Msg> {
    let s = (hearth_ui::time::now().rem_euclid(60)) as u64;
    Task::perform(run::after((60 - s) * 1000 + 50), |_| Msg::Clock)
}

fn detached(cmd: &str) {
    let parts: Vec<&str> = cmd.split_whitespace().collect();
    run::detached(&parts);
}

const SIGNIN_SELECTION: &str = "/etc/sddm.conf.d/zzzzz-hearth-signin.conf";
const SIGNIN_PACKAGE: &str = "hearth-signin-bootstrap";
const SIGNIN_NATIVE: &str = "/usr/libexec/nimbus/hearth-signin-setup.py";

const SIGNIN_STATUS: &str = "/var/lib/hearth/signin/status.json";

/// What the sign-in installer last said (hearth-signin-setup.py's status.json): its state and words. The package's
/// scripts never fail (a half-configured package makes hearth-unlock start without your packages), so a refusal during
/// the package install is only told here.
pub fn signin_status_from(text: &str) -> Option<(String, String)> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    let state = v.get("state")?.as_str()?.to_string();
    let message = v.get("message").and_then(|m| m.as_str()).unwrap_or("").trim().to_string();
    if message.is_empty() {
        return None;
    }
    Some((state, message))
}

pub fn signin_status() -> Option<(String, String)> {
    signin_status_from(&std::fs::read_to_string(SIGNIN_STATUS).ok()?)
}

/// The installer's own reason when it refused, else the plain fallback line.
fn signin_reason(fallback: &str) -> String {
    match signin_status() {
        Some((state, message)) if state == "refused" => message,
        _ => fallback.to_string(),
    }
}

pub fn signin_enabled() -> bool {
    std::fs::read_to_string(SIGNIN_SELECTION).is_ok_and(|s| s == "[Autologin]\nSession=hearth-signin.desktop\n")
}

fn signin_package() -> Option<std::path::PathBuf> {
    parts::copy_dir("hearth-session")
        .map(|p| p.join("hearth-signin-bootstrap.deb"))
        .filter(|p| p.is_file())
}

pub fn signin_installed() -> bool {
    std::path::Path::new("/usr/local/libexec/hearth/hearth-signin-setup.py").is_file()
}

/// The live sign-in facts the Session page shows, read again at most every 2 s (a page draws far more often than
/// that; red flag 19's no CPU at rest).
#[derive(Clone)]
struct SigninFacts {
    outdated: bool,
    blocked: bool,
    /// All good, and the card's line.
    line: (bool, String),
    /// The Store's Session is here and nothing uses it until Set up sign-in… (signin_live::waits).
    waits: bool,
}
static SIGNIN_FACTS: Mutex<Option<(std::time::Instant, SigninFacts)>> = Mutex::new(None);

/// Something just changed (an install, Set up sign-in): the next draw reads it again.
fn signin_look_again() {
    *SIGNIN_FACTS.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

fn look_fit() -> Task<Msg> {
    Task::perform(net::off(|| signin_live::fit(parts::copy_dir("hearth-session"))), |f| Msg::FitSeen(f.unwrap_or_default()))
}

fn signin_facts() -> SigninFacts {
    let mut c = SIGNIN_FACTS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((at, v)) = c.as_ref() {
        if at.elapsed() < std::time::Duration::from_secs(2) {
            return v.clone();
        }
    }
    let blocked = signin_live::blocked();
    let (now, next) = (signin_live::now(), signin_live::next());
    let v = SigninFacts {
        outdated: signin_installed() && signin_live::outdated(parts::copy_dir("hearth-session").as_deref()),
        blocked,
        line: signin_live::summary(&now, signin_live::helper_note().as_deref(), &next, blocked),
        waits: signin_live::waits(signin_package().is_some(), signin_installed(), &now, &next, signin_live::hands_over()),
    };
    *c = Some((std::time::Instant::now(), v.clone()));
    v
}

/// The installed sign-in helper is older than the Session update's (red flag 18: compared live, file to file).
pub fn signin_outdated() -> bool {
    signin_facts().outdated
}

/// The Store's Session stopped twice at sign-in, so the sign-in helper uses the built-in one (its crash guard).
pub fn signin_blocked() -> bool {
    signin_facts().blocked
}

/// This sign-in and the next, read live (signin_live.rs): (all good, the plain line for the card).
pub fn signin_live_line() -> (bool, String) {
    signin_facts().line
}

/// The Store's Session is on this PC, and signing in doesn't use it until Set up sign-in… is pressed once.
pub fn signin_waits() -> bool {
    signin_facts().waits
}

pub fn signin_available() -> bool {
    signin_installed() || signin_package().is_some()
}

pub const SIGNIN_LOCKED: &str =
    "The system is locked. Open Updates & Recovery in Settings and turn on Unlocked system first.";

fn signin_writable(mountinfo: &str) -> bool {
    // Match the same live /usr mount that hearth-unlock requires for deb-install.
    mountinfo.lines().any(|line| {
        let Some((left, right)) = line.split_once(" - ") else { return false };
        let mut filesystem = right.split_whitespace();
        left.split_whitespace().nth(4) == Some("/usr")
            && filesystem.next() == Some("overlay")
            && filesystem.next() == Some("hearth-usr")
    })
}

pub fn signin_locked() -> bool {
    std::path::Path::new("/usr/bin/hearth-unlock").is_file()
        && !std::fs::read_to_string("/proc/self/mountinfo").is_ok_and(|mountinfo| signin_writable(&mountinfo))
}

fn signin_command(
    enable: bool,
    native: bool,
    bootstrapped: bool,
    deb: Option<&std::path::Path>,
) -> Result<std::process::Command, String> {
    let mut cmd = std::process::Command::new("pkexec");
    cmd.arg("/usr/libexec/nimbus/hearth-admin");
    match (enable, native, bootstrapped) {
        (false, _, true) => { cmd.args(["deb-remove", SIGNIN_PACKAGE]); }
        (_, true, _) => { cmd.args(["signin-session", if enable { "install" } else { "undo" }]); }
        (true, false, _) => {
            let deb = deb.ok_or("Get the Session update in the Store first.")?;
            cmd.arg("deb-install").arg(deb);
        }
        (false, false, false) => return Err("Hearth could not find the sign-in installer. Get the Session update and try again.".into()),
    }
    Ok(cmd)
}

fn run_signin_command(mut cmd: std::process::Command) -> Result<(), String> {
    let out = cmd.output().map_err(|_| "Hearth couldn't open the administrator prompt.")?;
    if !out.status.success() {
        if matches!(out.status.code(), Some(126 | 127)) {
            return Err("Administrator approval is needed to change sign-in.".into());
        }
        let stdout = String::from_utf8_lossy(&out.stdout);
        let stderr = String::from_utf8_lossy(&out.stderr);
        let detail = stdout.lines().rev().find_map(|line| line.strip_prefix("error: "))
            .or_else(|| stderr.lines().rev().find(|line| !line.trim().is_empty()));
        return Err(detail.unwrap_or("Hearth couldn't change how this PC signs in. Try again.").into());
    }
    Ok(())
}

fn signin_change(enable: bool) -> Result<bool, String> {
    if signin_locked() {
        return Err(SIGNIN_LOCKED.into());
    }
    let native = std::path::Path::new(SIGNIN_NATIVE).is_file();
    let bootstrapped = std::path::Path::new("/usr/libexec/hearth-signin-bootstrap/hearth-signin-setup.py").is_file();
    run_signin_command(signin_command(enable, native, bootstrapped, signin_package().as_deref())?)?;
    if enable && !native && !signin_enabled() {
        // Package configure cannot override Undo. Only this confirmed Store action can.
        let mut cmd = std::process::Command::new("pkexec");
        cmd.arg("/usr/libexec/hearth-signin-bootstrap/hearth-signin-enable");
        run_signin_command(cmd)?;
    }
    if (enable && !signin_enabled()) || (!enable && signin_installed()) {
        return Err(signin_reason("The sign-in selection couldn't be verified. Check it here before signing out."));
    }
    Ok(enable)
}

pub fn update(a: &mut App, m: Msg) -> Task<Msg> {
    match m {
        Msg::Describe(dm) => {
            // one of the Store's buttons dragged in (drag and drop), pressed
            if let Some(m) = hearth_ui::studio::act(&dm).and_then(view::block_action) {
                return update(a, m);
            }
            // Arrange's page chips go to that page too, so what's arranged is what you see
            let go = match &dm {
                hearth_ui::describe::DMsg::Arrange(Some(pg)) => match *pg {
                    "home" => Some(Page::Home),
                    "apps" => Some(Page::Apps),
                    "library" => Some(Page::Updates),
                    "parts" => Some(Page::BuiltIn),
                    "system" => Some(Page::System),
                    "tests" => Some(Page::Tests),
                    "settings" => Some(Page::Settings),
                    _ => None,
                },
                _ => None,
            };
            let t = a.describe.update(dm).map(Msg::Describe);
            return match go {
                Some(pg) if pg != a.page => Task::batch([t, a.go(pg)]),
                _ => t,
            };
        }
        Msg::EditAt(page, pick) => return hearth_ui::arrange::edit_at(&mut a.describe, page, pick).map(Msg::Describe),
        Msg::Theme => a.p = theirs::pal(hearth_ui::theme::load()),
        Msg::One(m) => return one::update(a, m),
        Msg::Th(m) => return theirs::update(a, m),
        Msg::Key(ev) => return key(a, ev),
        Msg::Pad(b) => return pad_press(a, b),
        Msg::Drag => return win::drag(),
        Msg::Maximize => return win::toggle_maximize(),
        Msg::Minimize => return win::minimize(),
        Msg::Close => return win::close(),
        Msg::Resize(d) => return win::resize(d),
        // A Store app's Check and repair: its Store copy got again (checked against the signed list).
        Msg::Go(Page::Repair(id)) if a.entry(&id).map(|e| e.kind == Kind::Store).unwrap_or(false) => {
            a.menu = false;
            return update(a, Msg::PartGet(id));
        }
        // Steam's Check and repair: Valve's files put in again (games, saves and sign-in stay).
        Msg::Go(Page::Repair(id)) if a.entry(&id).is_some_and(|e| e.kind == Kind::Steam) => {
            a.menu = false;
            return update(a, Msg::SteamGet);
        }
        Msg::Go(pg) => return a.go(pg),
        Msg::Back => return a.back(),
        Msg::Focus(id) => a.focus = id,
        Msg::OpenApp(id) => return a.go(Page::App(id)),
        Msg::Launch(id) => {
            let Some(e) = a.entry(&id).cloned() else { return Task::none() };
            if e.kind == Kind::Store {
                match e.part.as_ref() {
                    // a program for the whole PC has no window of its own: its page in Settings
                    Some(p) if a.got(&e) && p.system && e.open.is_empty() => return update(a, Msg::OpenSettings(e.settings.clone())),
                    Some(p) if a.got(&e) && p.system => detached(&e.open),
                    Some(p) if a.got(&e) => {
                        if !parts::store_launch(p) {
                            a.say(format!("{} couldn't start. Check and repair can put it right.", e.name), true);
                        }
                    }
                    _ if a.broken_copy(&e) => a.say(format!("{}'s files aren't on this PC any more: Repair puts them back.", e.name), true),
                    _ => a.say(format!("{} isn't on this PC yet: Get it here.", e.name), true),
                }
            } else if e.kind == Kind::BuiltIn {
                // What it really is on this PC (catalog::act): its program, its own Settings page (a service with no
                // window, like Hearth Link), or Hearth OS updates when it isn't here. Never "Open" that fails.
                match catalog::act(&e) {
                    // A built-in app whose program is in /usr/bin itself (Theater, Calculator, Clock…): its start, so its Store copy runs.
                    catalog::Act::Open if parts::app_open_command(&e.open).is_some() => {
                        let c = parts::app_open_command(&e.open).unwrap_or_default();
                        let args: Vec<&str> = c.iter().map(String::as_str).collect();
                        run::detached(&args);
                    }
                    catalog::Act::Open if which(&e.open) => detached(&e.open),
                    catalog::Act::Open => {
                        // gone since the Store looked: look again, and say so
                        a.read_installed();
                        a.say(format!("{} isn't on this PC any more. Hearth OS updates (Settings › Updates & recovery) bring it back.", e.name), true);
                    }
                    catalog::Act::Settings(pg) => return update(a, Msg::OpenSettings(pg)),
                    catalog::Act::Updates => return update(a, Msg::OpenSettings("updates".into())),
                    catalog::Act::Nothing => a.say(format!("{} has no window of its own: it works in the background, as part of Hearth OS.", e.name), false),
                }
            } else if e.kind == Kind::Steam {
                a.read_installed();
                if !a.got(&e) {
                    a.say("Steam isn't on this PC any more: get it here.", true);
                } else if steam::open() {
                    a.say("Opening Steam… The first time, it downloads the rest of itself before its window comes.", false);
                } else {
                    a.say("Steam couldn't start. Check and repair files (⋯) puts it right.", true);
                }
            } else if a.inst.contains_key(&id) {
                if !files::start(&e) {
                    a.say(format!("{} couldn't start. Check and repair can put it right.", e.name), true);
                }
            } else if a.broken_copy(&e) {
                a.say(format!("{}'s file isn't on this PC any more: Repair puts it back.", e.name), true);
            } else {
                a.say(format!("{} isn't on this PC yet: Get it here.", e.name), true);
            }
        }
        Msg::FitSeen(f) => a.fit = f,
        Msg::SigninOpen => {
            let Some(id) = a.cat.apps.iter().find(|e| !e.test && e.part.as_ref().is_some_and(|p| p.id == "hearth-session")).map(|e| e.id.clone()) else {
                a.say("Session isn't in the Store's list right now: look for updates, then try again.", true);
                return Task::none();
            };
            let t = a.go(Page::App(id));
            if !a.signin_busy && signin_available() && !signin_installed() && !signin_locked() {
                a.signin_confirm = Some(true);
                a.focus = "signin-confirm".into();
            }
            return t;
        }
        Msg::SigninAsk => {
            if !a.signin_busy && signin_available() && !signin_locked() {
                a.signin_confirm = Some(!signin_installed());
                a.focus = "signin-cancel".into();
            }
        }
        Msg::SigninCancel => {
            a.signin_confirm = None;
            a.focus = "signin-action".into();
        }
        Msg::SigninConfirm => {
            let Some(enable) = a.signin_confirm.take() else { return Task::none() };
            if a.signin_busy || signin_installed() == enable {
                return Task::none();
            }
            a.signin_busy = true;
            return Task::perform(net::off(move || signin_change(enable)), |r| {
                Msg::SigninDone(r.unwrap_or_else(|| Err("The sign-in change stopped. Check this page before signing out.".into())))
            });
        }
        Msg::SigninUpdate => {
            if a.signin_busy || signin_locked() || !signin_installed() || !signin_outdated() {
                return Task::none();
            }
            a.signin_busy = true;
            return Task::perform(net::off(move || signin_change(true)), |r| {
                Msg::SigninDone(r.unwrap_or_else(|| Err("The sign-in change stopped. Check this page before signing out.".into())))
            });
        }
        Msg::SigninRetry => match signin_live::retry() {
            Ok(()) => a.say("The next sign-in tries the Store's Session again (the built-in one if it can't start). Sign out and back in when you're ready.", false),
            Err(why) => a.say(why, true),
        },
        Msg::SigninDone(result) => {
            a.signin_busy = false;
            signin_look_again();
            if matches!(&a.page, Page::App(id) if a.entry(id).and_then(|e| e.part.as_ref()).is_some_and(|p| p.id == "hearth-session")) {
                a.focus = if signin_locked() { "signin-unlock" } else { "signin-action" }.into();
            }
            match result {
                Ok(true) => {
                    a.say("All set. This PC restarts in a minute to start using it; press Not now to wait.", false);
                    if paths::fixture().is_none() {
                        finish_setup::restart_soon();
                    }
                }
                Ok(false) => a.say("Your previous sign-in setup will be used the next time you sign in.", false),
                Err(why) => a.say(why, true),
            }
            return look_fit();
        }
        Msg::BootAsk(enable) => {
            let can = if enable { boot_checks::copy().is_some() && !boot_checks::built_in() && !boot_checks::foreign() } else { boot_checks::on() };
            if !a.boot_busy && !signin_locked() && can {
                a.boot_confirm = Some(enable);
                a.focus = "boot-cancel".into();
            }
        }
        Msg::BootCancel => {
            a.boot_confirm = None;
            a.focus = boot_checks::focus_after().into();
        }
        Msg::BootConfirm => {
            let Some(enable) = a.boot_confirm.take() else { return Task::none() };
            if a.boot_busy {
                return Task::none();
            }
            a.boot_busy = true;
            return Task::perform(net::off(move || boot_checks::change(enable)), |r| {
                Msg::BootDone(r.unwrap_or_else(|| Err("The boot check change stopped. Check this page before restarting.".into())))
            });
        }
        Msg::BootDone(result) => {
            a.boot_busy = false;
            a.focus = if signin_locked() { "boot-unlock" } else { boot_checks::focus_after() }.into();
            match result {
                Ok(true) => a.say("The fixed boot check is set up. It's used from your next restart; nothing restarts by itself.", false),
                Ok(false) => a.say("The built-in boot check is used from your next restart; nothing restarts by itself.", false),
                Err(why) => a.say(why, true),
            }
        }
        Msg::PartUpdate(id) => {
            let Some(e) = a.entry(&id).cloned() else { return Task::none() };
            let Some(pt) = a.part_offer(&e) else { return Task::none() };
            if a.offline() || !a.part_busy.insert(id.clone()) {
                return Task::none();
            }
            if pt.id == "hearth-session" {
                a.say(format!("Updating {} to {}… It's used from your next sign-in; nothing signs you out.", e.name, pt.version), false);
            } else if pt.id == boot_checks::PART {
                a.say(format!("Downloading {} {}… It changes nothing until you turn it on below, and then from your next restart.", e.name, pt.version), false);
            } else {
                a.say(format!("Updating {} to {}…", e.name, pt.version), false);
            }
            let done = if pt.id == "hearth-session" {
                format!("{} {} is on this PC: it's used from your next sign-in; nothing signs you out.", e.name, pt.version)
            } else if pt.id == boot_checks::PART {
                format!("{} {} was downloaded. Turn it on (or update it) below; it's used from your next restart.", e.name, pt.version)
            } else if pt.id == "mantel" {
                format!("{} is on {}: your desktop restarts with it in a moment.", e.name, pt.version)
            } else if pt.id == "hearth-store-app" {
                format!("The Hearth Store is on {}: close it and open it again to use it.", pt.version)
            } else {
                format!("{} is on {}: it opens with it next time.", e.name, pt.version)
            };
            let test = e.test;
            a.th.from.insert(id.clone(), a.part_version(&e));
            return Task::perform(net::off(move || parts::install_channel(&pt, test).map(|secs| (done, secs))), move |r| Msg::PartUpdated(id.clone(), r.unwrap_or_else(|| Err("The update stopped; nothing changed.".into()))));
        }
        Msg::PartUpdated(id, r) => {
            match r {
                Ok((said, secs)) => {
                    if let Some(e) = a.entry(&id).cloned() {
                        a.part_busy.remove(&id);
                        a.read_installed();
                        let v = a.part_version(&e);
                        system::add_history(&format!("{} {v}", e.short), files::now());
                        if let Some(was) = a.th.from.remove(&id) {
                            theirs::note(format!("h:{id}"), e.short.clone(), was, v.clone());
                        }
                        a.done_now.retain(|d| d.id != id);
                        signin_look_again();
                        a.done_now.push(DoneNow { id: id.clone(), title: format!("{} {v}", e.short), line: done_line(&e, secs) });
                    }
                    return Task::batch([update(a, Msg::PartDone(id, Ok(said))), theirs::look_again()]);
                }
                Err(s) => return update(a, Msg::PartDone(id, Err(s))),
            }
        }
        Msg::PartGet(id) => {
            let Some(e) = a.entry(&id).cloned() else { return Task::none() };
            let store = e.kind == Kind::Store;
            let Some(pt) = e.part.clone().filter(|p| (e.test || store) && parts::test_fits(p, &a.hearth)) else {
                if store {
                    a.say(format!("{} isn't made for {} yet.", e.name, hearth_store::os_words(&a.hearth)), true);
                }
                return Task::none();
            };
            if a.offline() {
                a.say("You're offline: installing and updates wait until you're back online.", true);
                return Task::none();
            }
            if !a.part_busy.insert(id.clone()) {
                return Task::none();
            }
            a.say(format!("Getting {} {}…", e.name, pt.version), false);
            if store {
                // Its Store copy (checked against the signed list's SHA-256, made for this Hearth OS), then its menu
                // entry, icon and command, so it's in Mantel's menus.
                let had = a.parts.get(&id).map(|h| !h.missing).unwrap_or(false);
                let done = if pt.system { format!("{} {} is on this PC, for everyone here.", e.name, pt.version) } else if had { format!("{} is on {}: it opens with it next time.", e.name, pt.version) } else { format!("{} {} is installed: open it here or from the app menu.", e.name, pt.version) };
                let e2 = e.clone();
                return Task::perform(
                    net::off(move || {
                        parts::install_channel(&pt, false)?;
                        system::add_history(&format!("{} {}", e2.short, pt.version), files::now());
                        Ok::<String, String>(match parts::store_menu(&e2) {
                            Ok(()) => done,
                            Err(x) => format!("{done} (Its menu entry couldn't be written: {x}.)"),
                        })
                    }),
                    move |r| Msg::PartDone(id.clone(), r.unwrap_or_else(|| Err("It didn't install; nothing changed.".into()))),
                );
            }
            let done = if pt.id == "mantel-rust" {
                format!("{} {} is in: your desktop restarts with it in a moment. Remove it here to go back.", e.name, pt.version)
            } else {
                format!("{} {} is in.", e.name, pt.version)
            };
            return Task::perform(net::off(move || parts::install_channel(&pt, true).map(|_| done)), move |r| Msg::PartDone(id.clone(), r.unwrap_or_else(|| Err("It didn't install; nothing changed.".into()))));
        }
        Msg::SteamGet => {
            if a.entry(steam::ID).is_none() || !a.part_busy.insert(steam::ID.into()) {
                return Task::none();
            }
            a.steam_failed = false;
            a.note.clear();
            let far = steam::Far::default();
            a.steam_far = far.clone();
            let had = a.inst.contains_key(steam::ID);
            return Task::perform(
                net::off(move || {
                    steam::get(&far)?;
                    system::add_history("Steam", files::now());
                    Ok::<String, String>(if had { "Steam's own files are in place again. Your games, saves and sign-in weren't touched." } else { "Steam is here: open it here or from the app menu. It downloads the rest of itself the first time, then you sign in to it." }.to_string())
                }),
                |r| Msg::SteamDone(r.unwrap_or_else(|| Err("It stopped before it was done. Try again.".into()))),
            );
        }
        Msg::SteamDone(r) => {
            a.part_busy.remove(steam::ID);
            a.read_installed();
            a.steam_failed = r.is_err();
            match r {
                Ok(s) => a.say(s, false),
                Err(s) => a.say(s, true),
            }
        }
        Msg::SteamMissing(m) => a.steam_missing = m,
        Msg::PartRemove(id) => {
            let Some(e) = a.entry(&id).cloned() else { return Task::none() };
            let Some(pid) = e.part.as_ref().map(|p| p.id.clone()) else { return Task::none() };
            let system = e.part.as_ref().map(|p| p.system).unwrap_or(false);
            if !a.part_busy.insert(id.clone()) {
                return Task::none();
            }
            if system {
                let done = format!("{} is back to the usual one.", e.name);
                return Task::perform(net::off(move || parts::system_cmd("system-part-remove", &pid).map(|_| done)), move |r| Msg::PartDone(id.clone(), r.unwrap_or_else(|| Err("Nothing changed.".into()))));
            }
            let done = if e.test {
                format!("{} is removed (it's in the Trash): the usual one is back.", e.name)
            } else {
                format!("{} is back to the one built into Hearth OS. Its update is in the Trash.", e.name)
            };
            return Task::perform(net::off(move || parts::remove(&pid).map(|_| done)), move |r| Msg::PartDone(id.clone(), r.unwrap_or_else(|| Err("Nothing changed.".into()))));
        }
        Msg::PartRetry(id) => {
            let Some(e) = a.entry(&id).cloned() else { return Task::none() };
            let Some(pid) = e.part.as_ref().map(|p| p.id.clone()) else { return Task::none() };
            if !a.part_busy.insert(id.clone()) {
                return Task::none();
            }
            let done = format!("{} tries its update again the next time it starts.", e.name);
            if e.part.as_ref().map(|p| p.system).unwrap_or(false) {
                return Task::perform(net::off(move || parts::system_cmd("system-part-retry", &pid).map(|_| done)), move |r| Msg::PartDone(id.clone(), r.unwrap_or_else(|| Err("Nothing changed.".into()))));
            }
            return Task::perform(net::off(move || parts::retry(&pid).map(|_| done)), move |r| Msg::PartDone(id.clone(), r.unwrap_or_else(|| Err("Nothing changed.".into()))));
        }
        Msg::Filter(c) => {
            a.filter = if c == "All" { String::new() } else { c };
        }
        Msg::LibTab(t) => a.lib_tab = t,
        Msg::PartsFilter(c) => a.parts_filter = if c == "all" { String::new() } else { c },
        Msg::SysLook(check) => {
            if a.sys_looking {
                return Task::none();
            }
            a.sys_looking = true;
            return Task::perform(net::off(move || system::status(check)), |r| Msg::SysSeen(r.flatten()));
        }
        Msg::SysSeen(s) => {
            a.sys_looking = false;
            if s.is_some() {
                a.sys = s;
            }
            a.sys_auto = system::auto_on();
        }
        Msg::SysGet => {
            if a.sys_job.as_ref().map(|j| j.lock().map(|g| g.end.is_none()).unwrap_or(false)).unwrap_or(false) {
                return Task::none();
            }
            let prog = Arc::new(Mutex::new(SysProg { desc: "Starting".into(), ..Default::default() }));
            a.sys_job = Some(prog.clone());
            a.sys_later = false;
            std::thread::Builder::new()
                .name("hearth-store-system".into())
                .spawn(move || {
                    use std::io::BufRead;
                    let child = std::process::Command::new("pkexec").args([system::ADMIN, "update"]).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null()).spawn();
                    let mut child = match child {
                        Ok(c) => c,
                        Err(e) => {
                            if let Ok(mut g) = prog.lock() {
                                g.end = Some(Err(format!("The system update couldn't start ({e}).")));
                            }
                            return;
                        }
                    };
                    let mut err = String::new();
                    if let Some(out) = child.stdout.take() {
                        for l in std::io::BufReader::new(out).lines().map_while(Result::ok) {
                            if let Some(x) = l.strip_prefix("error: ") {
                                err = x.to_string();
                            }
                            if let Some(s) = system::parse_line(&l) {
                                if let Ok(mut g) = prog.lock() {
                                    if let Some(p) = s.pct {
                                        g.pct = p;
                                    }
                                    if s.total > 0 {
                                        g.done = s.done;
                                        g.total = s.total;
                                    }
                                    if !s.desc.is_empty() {
                                        g.desc = s.desc;
                                    }
                                }
                            }
                        }
                    }
                    let ok = child.wait().map(|s| s.success()).unwrap_or(false);
                    if let Ok(mut g) = prog.lock() {
                        g.end = Some(if ok { Ok(()) } else if g.paused { Err("Paused: Get it now carries on from where it stopped.".into()) } else if err.is_empty() { Err("The system update stopped; nothing changed.".into()) } else { Err(format!("{err}; nothing changed.")) });
                    }
                })
                .ok();
            return tick();
        }
        Msg::SysPause => {
            if let Some(j) = &a.sys_job {
                if let Ok(mut g) = j.lock() {
                    if g.demo {
                        return Task::none();
                    }
                    g.paused = true;
                }
                return Task::perform(net::off(|| net::run_short(30, &["pkexec", system::ADMIN, "update-pause"])), |_| Msg::Noop);
            }
        }
        Msg::SysAuto(on) => {
            if paths::fixture().is_some() {
                return Task::none();
            }
            let w = if on { "on" } else { "off" };
            return Task::perform(
                net::off(move || -> Result<bool, String> {
                    let o = std::process::Command::new("pkexec").args([system::ADMIN, "auto-update", w]).stdin(std::process::Stdio::null()).output().map_err(|e| e.to_string())?;
                    let s = String::from_utf8_lossy(&o.stdout).to_string();
                    if o.status.success() { Ok(s.contains("\"auto\": true")) } else { Err(s.lines().rev().find_map(|l| l.strip_prefix("error: ")).unwrap_or("it needs an administrator").to_string()) }
                }),
                |r| Msg::SysAutoDone(r.unwrap_or_else(|| Err("nothing changed".into()))),
            );
        }
        Msg::SysAutoDone(r) => match r {
            Ok(on) => a.sys_auto = on,
            Err(e) => {
                a.sys_auto = system::auto_on();
                a.say(format!("The switch stayed as it was ({e})."), true);
            }
        },
        Msg::SysLater => a.sys_later = true,
        Msg::SysRestart => {
            // Only when you press it: nothing ever restarts by itself.
            if paths::fixture().is_none() {
                run::detached(&["systemctl", "reboot"]);
            }
        }
        Msg::DeckySeen(m) => a.decky = m,
        Msg::DeckyUpdate => {
            if a.decky_busy || paths::fixture().is_some() {
                return Task::none();
            }
            a.decky_busy = true;
            a.say("Getting the newer Hearth plugins for Steam's Game Mode…", false);
            return Task::perform(net::off(parts::decky_update), |r| Msg::DeckyDone(r.unwrap_or_else(|| Err("Nothing changed.".into()))));
        }
        Msg::DeckyDone(r) => {
            a.decky_busy = false;
            match r {
                Ok(()) => {
                    let offered: Vec<Entry> = a.cat.apps.iter().filter(|e| !e.decky.is_empty() && a.decky_offer(e).is_some()).cloned().collect();
                    for e in offered {
                        let v = a.decky_offer(&e).unwrap_or_default();
                        system::add_history(&format!("{} {v}", e.short), files::now());
                        a.done_now.push(DoneNow { id: e.id.clone(), title: format!("{} {v}", e.short), line: done_line(&e, None) });
                    }
                    a.say("The Hearth plugins are downloaded: Steam's Game Mode uses them from Decky's next start.", false);
                }
                Err(s) => a.say(s, true),
            }
            return Task::perform(net::off(parts::decky_status), |m| Msg::DeckySeen(m.unwrap_or_default()));
        }
        Msg::SysParts(m) => a.sys_parts = m,
        Msg::Noop => {}
        Msg::PartDone(id, r) => {
            a.part_busy.remove(&id);
            a.read_installed();
            signin_look_again();
            let session = a.entry(&id).and_then(|e| e.part.as_ref()).is_some_and(|p| p.id == "hearth-session");
            match r {
                // You just got Session here: its one-time setup follows by itself (the password window). Cancel leaves the button.
                Ok(_) if session && signin_waits() && !signin_locked() && !a.signin_busy => {
                    a.say("Session is on this PC. Enter your password once to finish setting it up.", false);
                    a.signin_busy = true;
                    let set = Task::perform(net::off(|| signin_change(true)), |r| {
                        Msg::SigninDone(r.unwrap_or_else(|| Err("The sign-in change stopped. Check this page before signing out.".into())))
                    });
                    return Task::batch([look_fit(), set]);
                }
                Ok(s) => a.say(s, false),
                Err(s) => a.say(s, true),
            }
            if session {
                return look_fit();
            }
        }
        Msg::Start(id, kind) => {
            if a.moving {
                return Task::none();
            }
            if a.prefs.metered {
                return a.start(&id, kind);
            }
            return Task::perform(net::off(net::metered), move |m| Msg::Metered(id.clone(), kind, m.unwrap_or(false)));
        }
        Msg::Metered(id, kind, metered) => {
            if metered {
                a.say("This connection is metered (a phone hotspot?). Turn on \"Download on metered connections\" in Store settings to download anyway.", true);
                return Task::none();
            }
            return a.start(&id, kind);
        }
        Msg::UpdateAll => {
            // Quick updates all at once (each is small and goes in its own folder); then apps that update themselves
            // are opened instead (their own updater), and the others one after another.
            let offers = a.part_offers();
            let mut tasks: Vec<Task<Msg>> = offers.iter().map(|(e, _)| update(a, Msg::PartUpdate(e.id.clone()))).collect();
            if a.cat.apps.iter().any(|e| !e.decky.is_empty() && a.decky_offer(e).is_some()) {
                tasks.push(update(a, Msg::DeckyUpdate));
            }
            let ready = a.ready();
            if let Some((e, _, _)) = ready.iter().find(|(e, _, _)| !e.self_updates) {
                a.all = true;
                tasks.push(update(a, Msg::Start(e.id.clone(), JobKind::Update)));
                return Task::batch(tasks);
            }
            if !tasks.is_empty() {
                return Task::batch(tasks);
            }
            if ready.is_empty() {
                a.say("Everything is up to date.", false);
            } else {
                a.say("The apps that update themselves update when you open them (Open to update).", false);
            }
        }
        Msg::Cancel => {
            if let Some(j) = a.job.as_mut() {
                if j.can_cancel() {
                    j.cancel.cancel();
                    if j.demo.is_some() {
                        a.job = None;
                        return a.back();
                    }
                }
            }
            if let Some(r) = a.repair.as_ref() {
                if r.fixing {
                    r.cancel.cancel();
                }
            }
        }
        Msg::Spin => {
            a.spin = (a.spin + 0.033 / 1.4).fract();
            // The quick updates' downloads, read a few times a second (not every frame).
            if (a.spin * 100.0) as u32 % 5 == 0 || hearth_ui::motion::reduced() {
                let busy: Vec<String> = a.part_busy.iter().cloned().collect();
                a.part_got.retain(|id, _| busy.contains(id));
                for id in busy {
                    let pid = a.entry(&id).and_then(|e| e.part.as_ref().map(|p| p.id.clone()));
                    if let Some(got) = pid.and_then(|pid| parts::downloaded(&pid)) {
                        a.part_got.insert(id, got);
                    }
                }
            }
        }
        Msg::Tick => {
            let mut more = false;
            if let Some((j, e)) = a.job_entry() {
                if j.step == 0 && j.demo.is_none() && j.error.is_empty() {
                    let got = std::fs::metadata(files::part_file(&e)).map(|m| m.len()).unwrap_or(0);
                    if let Some(j) = a.job.as_mut() {
                        j.got = got;
                    }
                    more = true;
                }
            }
            if let Some(r) = a.repair.as_mut() {
                if r.fixing {
                    if let Some(e) = a.cat.apps.iter().find(|e| e.id == r.id) {
                        r.got = std::fs::metadata(files::part_file(e)).map(|m| m.len()).unwrap_or(0);
                    }
                    more = true;
                }
            }
            let ended = a.sys_prog().and_then(|g| if g.demo { None } else { Some(g.end.clone()) });
            match ended {
                Some(None) => more = true,
                Some(Some(r)) => {
                    a.sys_job = None;
                    match r {
                        Ok(()) => {
                            let word = system::base_word(&a.sys_base);
                            let day = a.sys.as_ref().and_then(|s| s.available.as_ref()).map(|v| v.day()).unwrap_or_default();
                            system::add_history(&format!("{word} updates{}", if day.is_empty() { String::new() } else { format!(" · {day}") }), files::now());
                        }
                        Err(e) => a.say(e, true),
                    }
                    return update(a, Msg::SysLook(false));
                }
                None => {}
            }
            if more {
                return tick();
            }
        }
        Msg::Downloaded(r) => {
            let Some((j, e)) = a.job_entry() else { return Task::none() };
            match r {
                Ok(()) => {
                    if let Some(j) = a.job.as_mut() {
                        j.step = 1;
                        j.got = j.total;
                    }
                    let (p, sha) = (files::part_file(&e), j.rel.sha256.clone());
                    return Task::perform(net::off(move || files::check_download(&p, &sha)), |r| Msg::Verified(r.unwrap_or(Err("it stopped".into()))));
                }
                Err(Fail::Other(s)) if s == "Cancelled" => {
                    a.job = None;
                    a.say(format!("Cancelled. {} wasn't changed.", e.name), false);
                    return a.back();
                }
                Err(f) => a.job_fail(format!("The download stopped: {} Nothing was changed.", f.words())),
            }
        }
        Msg::Verified(r) => {
            let Some((j, e)) = a.job_entry() else { return Task::none() };
            match r {
                Err(s) => a.job_fail(s),
                Ok(()) => {
                    if j.cancel.cancelled() {
                        let _ = std::fs::remove_file(files::part_file(&e));
                        a.job = None;
                        return a.back();
                    }
                    let running = !files::running(&e).is_empty();
                    if let Some(j) = a.job.as_mut() {
                        j.step = 2;
                        j.was_running = running;
                    }
                    if running {
                        let e2 = e.clone();
                        return Task::perform(net::off(move || files::close(&e2, 20)), |r| Msg::Closed(r.unwrap_or(false)));
                    }
                    return update(a, Msg::Closed(true));
                }
            }
        }
        Msg::Closed(ok) => {
            let Some((_, e)) = a.job_entry() else { return Task::none() };
            if !ok {
                let _ = std::fs::remove_file(files::part_file(&e));
                a.job_fail(format!("{} didn't close, so nothing was changed. Close it and try again.", e.name));
                return Task::none();
            }
            if let Some(j) = a.job.as_mut() {
                j.step = 3;
            }
            let Some(j) = a.job.clone() else { return Task::none() };
            let e2 = e.clone();
            return Task::perform(
                net::off(move || -> Result<bool, String> {
                    if e2.deb.is_some() {
                        return deb::install(&e2, &j.rel);
                    }
                    let kept = files::put_in_place(&e2, &files::part_file(&e2)).map_err(|x| format!("Couldn't put it in place ({x}). The version before is still there."))?;
                    files::record(&e2, &j.rel.version, &j.rel.sha256, j.rel.size, &j.rel.url, &j.rel.page).map_err(|x| x.to_string())?;
                    files::write_menu(&e2).map_err(|x| format!("Installed, but its menu entry couldn't be written ({x}). Check and repair can write it."))?;
                    Ok(kept)
                }),
                |r| Msg::Placed(r.unwrap_or(Err("it stopped".into()))),
            );
        }
        Msg::Placed(r) => {
            let Some((j, e)) = a.job_entry() else { return Task::none() };
            a.read_installed();
            match r {
                Err(s) => a.job_fail(s),
                Ok(kept) => {
                    if let Some(j) = a.job.as_mut() {
                        j.step = 4;
                        j.kept = kept;
                    }
                    // A .deb taking over from its AppImage is opened to see that it works: only then does the old one go.
                    if j.was_running || (e.deb.is_some() && kept) {
                        files::start(&e);
                        // It has started fine when it's still running after 8 s: then the version before goes.
                        let e2 = e.clone();
                        return Task::perform(
                            async move {
                                run::after(8000).await;
                                net::off(move || {
                                    if e2.deb.is_some() {
                                        return if deb::old_here(&e2) { deb::drop_old(&e2) } else { !files::running(&e2).is_empty() };
                                    }
                                    let ok = !files::running(&e2).is_empty();
                                    if ok {
                                        files::drop_previous(&e2);
                                    }
                                    ok
                                })
                                .await
                                .unwrap_or(false)
                            },
                            Msg::Started,
                        );
                    }
                    return update(a, Msg::Started(false));
                }
            }
        }
        Msg::Started(ok) => {
            let kept = a.job.as_ref().map(|j| j.kept).unwrap_or(false);
            if let Some(j) = a.job.as_mut() {
                j.step = 5;
                // the one from before went once the new one stayed open
                j.kept = kept && !ok;
            }
            if let Some((_, e)) = a.job_entry().filter(|(_, e)| kept && !ok && e.deb.is_some()) {
                a.say(format!("{} is installed, but it didn't stay open. The version from before is still here: open {} again, and the old one goes once it works.", e.name, e.name), true);
            }
            if theirs::on() {
                if let Some((j, e)) = a.job_entry() {
                    if a.note.is_empty() || !a.note_bad {
                        a.say(format!("{} is on this PC.", e.name), false);
                    }
                    if !j.from.is_empty() {
                        theirs::note(format!("h:{}", e.id), e.short.clone(), j.from.clone(), j.rel.version.clone());
                    }
                }
            } else {
                a.focus = "open".into();
            }
            // Update all: the next one.
            if a.all {
                let done = a.job.as_ref().map(|j| j.id.clone()).unwrap_or_default();
                match a.ready().into_iter().find(|(e, _, _)| !e.self_updates && e.id != done) {
                    Some((e, _, _)) => return update(a, Msg::Start(e.id, JobKind::Update)),
                    None => a.all = false,
                }
            }
        }
        Msg::RepairOpen(id) => {
            let Some(e) = a.entry(&id).cloned() else { return Task::none() };
            let sha = a.inst.get(&id).map(|i| i.sha256.clone()).unwrap_or_default();
            a.repair = Some(Repair { id: id.clone(), check: None, fixing: false, said: String::new(), got: 0, cancel: Cancel::default(), every_file: false });
            a.focus = "repair-now".into();
            return Task::perform(net::off(move || files::check(&e, &sha)), |c| Msg::RepairChecked(c.unwrap_or_default()));
        }
        Msg::RepairChecked(c) => {
            if let Some(r) = a.repair.as_mut() {
                r.check = Some(c);
            }
        }
        Msg::RepairNow => {
            let Some(r) = a.repair.clone() else { return Task::none() };
            let Some(c) = r.check.clone() else { return Task::none() };
            let Some(e) = a.entry(&r.id).cloned() else { return Task::none() };
            let Some(i) = a.inst.get(&r.id).cloned() else { return Task::none() };
            if c.wrong.is_empty() {
                a.repair = None;
                return a.back();
            }
            if c.needs_download() && a.offline() {
                a.say("You're offline: the repair downloads the same version again, so it waits until you're back online.", true);
                return Task::none();
            }
            if i.deb && signin_locked() {
                a.say(SIGNIN_LOCKED, true);
                return Task::none();
            }
            if let Some(r) = a.repair.as_mut() {
                r.fixing = true;
                r.said.clear();
            }
            let cancel = r.cancel.clone();
            let need = c.needs_download();
            let t = Task::perform(
                net::off(move || -> Result<String, String> {
                    if need {
                        if i.url.is_empty() || i.sha256.len() != 64 {
                            return Err("The Store doesn't know where this version came from, so it can't download it again. Uninstall it and install it again.".into());
                        }
                        let part = files::part_file(&e);
                        net::download(&i.url, &part, &cancel).map_err(|f| format!("The download stopped: {} Nothing was changed.", f.words()))?;
                        files::check_download(&part, &i.sha256)?;
                        if e.deb.is_some() && i.deb {
                            let rel = Rel { version: i.version.clone(), url: i.url.clone(), size: i.size, sha256: i.sha256.clone(), page: i.page.clone(), ..Default::default() };
                            if !files::close(&e, 20) {
                                let _ = std::fs::remove_file(&part);
                                return Err(format!("{} didn't close, so nothing was changed. Close it and try again.", e.name));
                            }
                            deb::install(&e, &rel)?;
                            return Ok(format!("{} {} is put back as it was released. Its settings weren't touched.", e.name, i.version));
                        }
                        files::put_in_place(&e, &part).map_err(|x| x.to_string())?;
                        files::drop_previous(&e);
                        files::record(&e, &i.version, &i.sha256, i.size, &i.url, &i.page).map_err(|x| x.to_string())?;
                    }
                    files::fix_local(&e).map_err(|x| x.to_string())?;
                    Ok(format!("{} {} is put back as it was released. Its settings weren't touched.", e.name, i.version))
                }),
                |r| Msg::Repaired(r.unwrap_or(Err("it stopped".into()))),
            );
            return if need { Task::batch([t, tick()]) } else { t };
        }
        Msg::Repaired(r) => {
            a.read_installed();
            let id = a.repair.as_ref().map(|r| r.id.clone()).unwrap_or_default();
            match r {
                Ok(s) => {
                    a.repair = None;
                    let t = a.go(Page::App(id));
                    a.say(s, false);
                    return t;
                }
                Err(s) => {
                    if let Some(r) = a.repair.as_mut() {
                        r.fixing = false;
                        r.said = s;
                    }
                }
            }
        }
        Msg::EveryFile => {
            if let Some(r) = a.repair.as_mut() {
                r.every_file = !r.every_file;
            }
        }
        Msg::AskUninstall(id) => {
            let Some(e) = a.entry(&id).cloned() else { return Task::none() };
            a.menu = false;
            if !matches!(a.page, Page::App(_)) {
                a.trail.push(a.page.clone());
                a.page = Page::App(id.clone());
            }
            let focus = u8::from(id == steam::ID); // (nothing to switch there)
            a.dlg = Some(Uninst { id, keep: true, size: None, focus });
            return Task::perform(net::off(move || files::data_size(&e)), |s| Msg::DataSize(s.unwrap_or(0)));
        }
        Msg::DataSize(n) => {
            if let Some(d) = a.dlg.as_mut() {
                d.size = Some(n);
            }
        }
        // (Steam's games and saves always stay: its switch only says so)
        Msg::DlgKeep if a.dlg.as_ref().is_some_and(|d| d.id == steam::ID) => {}
        Msg::DlgKeep => {
            if let Some(d) = a.dlg.as_mut() {
                d.keep = !d.keep;
            }
        }
        Msg::DlgCancel => a.dlg = None,
        Msg::DlgUninstall => {
            let Some(d) = a.dlg.take() else { return Task::none() };
            let Some(e) = a.entry(&d.id).cloned() else { return Task::none() };
            let id = d.id.clone();
            if a.inst.get(&id).map(|i| i.deb).unwrap_or(false) && signin_locked() {
                a.say(SIGNIN_LOCKED, true);
                return Task::none();
            }
            if e.kind == Kind::Store {
                return Task::perform(net::off(move || parts::store_uninstall(&e, d.keep).map(|v| v.len())), move |r| Msg::Uninstalled(id.clone(), r.unwrap_or(Err("it stopped".into()))));
            }
            if e.kind == Kind::Steam {
                return Task::perform(net::off(|| steam::remove().map(|_| 0usize)), move |r| Msg::Uninstalled(id.clone(), r.unwrap_or(Err("it stopped".into()))));
            }
            return Task::perform(
                net::off(move || {
                    let _ = files::close(&e, 15);
                    files::uninstall(&e, d.keep).map(|v| v.len()).map_err(|x| x.to_string())
                }),
                move |r| Msg::Uninstalled(id.clone(), r.unwrap_or(Err("it stopped".into()))),
            );
        }
        Msg::Uninstalled(id, r) => {
            a.read_installed();
            let name = a.entry(&id).map(|e| e.name.clone()).unwrap_or_default();
            let t = if theirs::on() { Task::batch([one::have(), theirs::look_again()]) } else { a.go(Page::Home) };
            match r {
                Ok(0) => a.say(format!("{name} was uninstalled. Its settings and data are still in your home folder."), false),
                Ok(_) => a.say(format!("{name} was uninstalled, and its settings and data are in the Trash."), false),
                Err(s) if a.inst.get(&id).map(|i| i.deb).unwrap_or(false) => a.say(format!("{name} wasn't uninstalled: {s}"), true),
                Err(s) => a.say(format!("{name} couldn't be uninstalled completely: {s}"), true),
            }
            return t;
        }
        Msg::Menu => {
            a.menu = !a.menu;
            a.menu_at = 0;
        }
        Msg::ShowFiles(id) => {
            a.menu = false;
            let store = a.entry(&id).filter(|e| e.kind == Kind::Store).and_then(|e| e.part.as_ref()).and_then(|p| if p.system { Some(std::path::Path::new("/data/system/extras").join(&p.id)) } else { parts::copy_dir(&p.id) });
            let system = a.entry(&id).filter(|_| a.inst.get(&id).map(|i| i.deb).unwrap_or(false)).and_then(|e| e.deb.as_ref()).and_then(|d| deb::program(d).parent().map(|p| p.to_path_buf()));
            let d = store.or(system).unwrap_or_else(|| if id == steam::ID { steam::folder() } else { paths::app_dir(&id) });
            run::detached(&["xdg-open", &d.to_string_lossy()]);
        }
        Msg::ReleasePage(id) => {
            a.menu = false;
            let page = a.inst.get(&id).map(|i| i.page.clone()).filter(|p| !p.is_empty()).or_else(|| a.entry(&id).and_then(|e| a.seen.rel_of(e)).map(|r| r.page).filter(|p| !p.is_empty()));
            let gh = a.entry(&id).map(|e| e.github.clone()).unwrap_or_default();
            // A Store app's release is its part's (…/releases/download/<tag>/<file> → …/releases/tag/<tag>).
            let part_page = a.entry(&id).filter(|e| e.kind == Kind::Store).and_then(|e| e.part.as_ref()).and_then(|p| {
                let (base, rest) = p.url.split_once("/releases/download/")?;
                Some(format!("{base}/releases/tag/{}", rest.split('/').next()?))
            });
            let page = page.or_else(|| (id == steam::ID).then(|| "https://store.steampowered.com/about/".to_string()));
            let url = part_page.or(page).unwrap_or_else(|| format!("https://github.com/{gh}/releases"));
            if url.starts_with("https://") {
                run::detached(&["xdg-open", &url]);
            }
        }
        Msg::ToggleNew(id) => {
            if view::new_shown(a, &id) {
                a.shown_new.remove(&id);
                a.hidden_new.insert(id);
            } else {
                a.hidden_new.remove(&id);
                a.shown_new.insert(id);
            }
        }
        Msg::Search(s) => {
            a.search = s;
            if a.page != Page::Home {
                a.page = Page::Home;
                a.trail.clear();
            }
        }
        Msg::SearchFocus => {
            if theirs::on() {
                a.one.find_open = true;
                return operation::focus(one::FIND_ID);
            }
            // (a narrow bar has only the icon: its box opens first)
            a.one.find_open = a.one.find_icon.get();
            return operation::focus(one::FIND_ID);
        }
        Msg::SetDaily(on) => return set_pref(a, "daily", on),
        Msg::SetFlag(k, on) => return set_pref(a, k, on),
        // Flathub's apps are the Store's own Flatpak section (Settings' App store page came out, Dec 22, 2026)
        Msg::OpenFlathub => return update(a, Msg::Go(Page::Flatpak)),
        Msg::OpenFolder => {
            let d = paths::apps();
            let _ = std::fs::create_dir_all(&d);
            run::detached(&["xdg-open", &d.to_string_lossy()]);
        }
        Msg::OpenHearthUpdates => return update(a, Msg::OpenSettings("updates".into())),
        Msg::OpenSettings(pg) => {
            if which("hearth-settings-app") {
                run::detached(&["hearth-settings-app", "--page", pg.as_str()]);
            } else {
                a.say("Settings isn't on this PC, so that page can't open. Hearth OS updates bring it back.", true);
            }
        }
        Msg::TryAgain => {
            let decky = Task::perform(net::off(|| {
                if paths::fixture().is_none() && std::path::Path::new(parts::DECKY).exists() {
                    let _ = net::run_short(120, &[parts::DECKY, "plugins-check"]);
                }
                parts::decky_status()
            }), |m| Msg::DeckySeen(m.unwrap_or_default()));
            return Task::batch([a.check_now(), update(a, Msg::SysLook(true)), decky]);
        }
        Msg::AppsDir => {
            if a.job.is_some() || !a.part_busy.is_empty() || a.moving {
                a.say("Wait for the install or update to finish, then move your apps.", true);
                return Task::none();
            }
            return Task::perform(net::off(files::pick_folder), |r| Msg::AppsDirPicked(r.flatten()));
        }
        Msg::AppsDirPicked(Some(dir)) => {
            a.moving = true;
            a.say(format!("Moving your apps to {}…", paths::tilde(&dir)), false);
            let apps = a.cat.apps.clone();
            return Task::perform(net::off(move || files::move_apps(&apps, &dir)), |r| Msg::AppsDirMoved(r.unwrap_or_else(|| Err("The move stopped; everything is where it was.".into()))));
        }
        Msg::AppsDirPicked(None) => {}
        Msg::AppsDirMoved(r) => {
            a.moving = false;
            match r {
                Ok(s) => a.say(s, false),
                Err(s) => a.say(s, true),
            }
            a.read_installed();
        }
        Msg::Checked(s, refreshed) => {
            a.checking = false;
            a.seen = *s;
            a.now = files::now();
            if refreshed {
                a.cat = catalog::load();
                a.read_installed();
            }
            if a.focus.is_empty() || !view::targets(a).iter().any(|t| t.id == a.focus) {
                a.focus = view::first_target(a);
            }
            // "Install updates by themselves" (store-w11-6, off unless turned on): Hearth parts only, never test
            // versions, never while a game runs.
            let mut tasks = vec![a.reconcile()];
            if a.prefs.auto && !a.offline() && !net::game_running() {
                // (never system parts: they ask for the admin password, so only when you press Update)
                for (e, _) in a.part_offers().into_iter().filter(|(e, p)| !e.test && !p.system && !a.part_busy.contains(&e.id)) {
                    tasks.push(Task::done(Msg::PartUpdate(e.id.clone())));
                }
            }
            return Task::batch(tasks);
        }
        Msg::Reconciled(id, i) => {
            if let Some(i) = i {
                a.inst.insert(id, i);
            }
        }
        Msg::Pictures(_, list) => {
            for (url, path) in list {
                a.pics.entry(url).or_insert_with(|| image::Handle::from_path(path));
            }
        }
        Msg::Clock => {
            a.now = files::now();
            if a.pad {
                return clock();
            }
        }
        Msg::Details => {
            if let Some(j) = a.job.as_mut() {
                j.details = !j.details;
            }
        }
    }
    Task::none()
}

fn set_pref(a: &mut App, k: &'static str, on: bool) -> Task<Msg> {
    match prefs::set(k, on) {
        Ok(p) => {
            let test_changed = p.test != a.prefs.test;
            a.prefs = p;
            if test_changed {
                // test versions show or hide with it
                a.cat = catalog::load();
                a.read_installed();
                return a.check_now();
            }
        }
        Err(s) => a.say(s, true),
    }
    Task::none()
}

// ------------------------------------------------------------------ keys and the controller
fn move_focus(a: &mut App, dir: (i32, i32)) {
    let ts = view::targets(a);
    if ts.is_empty() {
        return;
    }
    let cur = ts.iter().position(|t| t.id == a.focus);
    let Some(ci) = cur else {
        a.focus = ts[0].id.clone();
        return;
    };
    let (row, col) = (ts[ci].row, ts.iter().filter(|t| t.row == ts[ci].row).position(|t| t.id == a.focus).unwrap_or(0));
    let next = match dir {
        (dx, 0) => {
            let same: Vec<&view::Target> = ts.iter().filter(|t| t.row == row).collect();
            let ni = col as i32 + dx;
            if ni >= 0 && (ni as usize) < same.len() {
                Some(same[ni as usize].id.clone())
            } else {
                None
            }
        }
        (0, dy) => {
            let rows: Vec<u16> = {
                let mut r: Vec<u16> = ts.iter().map(|t| t.row).collect();
                r.dedup();
                r
            };
            let ri = rows.iter().position(|r| *r == row).unwrap_or(0) as i32 + dy;
            if ri >= 0 && (ri as usize) < rows.len() {
                let nr = rows[ri as usize];
                let same: Vec<&view::Target> = ts.iter().filter(|t| t.row == nr).collect();
                Some(same[col.min(same.len() - 1)].id.clone())
            } else {
                None
            }
        }
        _ => None,
    };
    if let Some(n) = next {
        a.focus = n;
    }
}

fn press_focused(a: &mut App) -> Task<Msg> {
    if let Some(t) = view::targets(a).into_iter().find(|t| t.id == a.focus) {
        if let Some(m) = t.enter {
            return update(a, m);
        }
    }
    Task::none()
}

fn page_step(a: &mut App, d: i32) -> Task<Msg> {
    let i = PAGES.iter().position(|p| *p == a.page).unwrap_or(0) as i32;
    let n = PAGES.len() as i32;
    let to = PAGES[((i + d).rem_euclid(n)) as usize].clone();
    a.go(to)
}

/// Y: search on the lists; what's new on an app or an update; every file on the repair page.
fn y_action(a: &mut App) -> Task<Msg> {
    match a.page.clone() {
        Page::Repair(_) => update(a, Msg::EveryFile),
        Page::Updates => {
            let id = a.focus.strip_prefix("upd-").map(str::to_string);
            match id {
                Some(id) => update(a, Msg::ToggleNew(id)),
                None => update(a, Msg::SearchFocus),
            }
        }
        Page::Home if a.pad => match view::featured(a) {
            Some((e, _)) => a.go(Page::App(e.id)),
            None => Task::none(),
        },
        _ => update(a, Msg::SearchFocus),
    }
}

fn menu_items(a: &App) -> Vec<Msg> {
    match &a.page {
        Page::App(id) => vec![Msg::Go(Page::Repair(id.clone())), Msg::ShowFiles(id.clone()), Msg::ReleasePage(id.clone()), Msg::AskUninstall(id.clone())],
        _ => Vec::new(),
    }
}

fn dlg_key(a: &mut App, k: &str) -> Task<Msg> {
    let Some(d) = a.dlg.as_mut() else { return Task::none() };
    match k {
        "up" if d.id != steam::ID => d.focus = 0,
        "down" => d.focus = if d.focus == 0 { 2 } else { d.focus },
        "left" if d.focus > 1 => d.focus = 1,
        "right" if d.focus >= 1 => d.focus = 2,
        "enter" => {
            let f = d.focus;
            return update(a, match f { 0 => Msg::DlgKeep, 1 => Msg::DlgCancel, _ => Msg::DlgUninstall });
        }
        _ => {}
    }
    Task::none()
}

fn menu_key(a: &mut App, k: &str) -> Task<Msg> {
    let items = menu_items(a);
    match k {
        "up" => a.menu_at = a.menu_at.saturating_sub(1),
        "down" => a.menu_at = (a.menu_at + 1).min(items.len().saturating_sub(1)),
        "enter" => {
            if let Some(m) = items.get(a.menu_at).cloned() {
                a.menu = false;
                return update(a, m);
            }
        }
        _ => {}
    }
    Task::none()
}

fn nav(a: &mut App, k: &str) -> Task<Msg> {
    if a.dlg.is_some() {
        return dlg_key(a, k);
    }
    if a.menu {
        return menu_key(a, k);
    }
    a.one.keyed = true;
    match k {
        "up" => move_focus(a, (0, -1)),
        "down" => move_focus(a, (0, 1)),
        "left" => move_focus(a, (-1, 0)),
        "right" => move_focus(a, (1, 0)),
        "enter" => return press_focused(a),
        _ => return Task::none(),
    }
    // the page scrolls with the controller
    hearth_ui::follow::follow()
}

fn key(a: &mut App, ev: KEvent) -> Task<Msg> {
    let KEvent::KeyPressed { key, modifiers, .. } = ev else { return Task::none() };
    // Arranging: Esc keeps it and leaves, Ctrl+Z undoes
    if let Some(dm) = hearth_ui::arrange::arrange_key(&a.describe, &key, modifiers) {
        return a.describe.update(dm).map(Msg::Describe);
    }
    if a.pad && !a.pad_fixed && pad::desk_in_use() {
        set_look(a, false);
    }
    let ctrl = modifiers.control();
    match key.as_ref() {
        Key::Named(Named::PageUp) if ctrl => page_step(a, -1),
        Key::Named(Named::PageDown) if ctrl => page_step(a, 1),
        // (the box itself says Ctrl K)
        Key::Character("f" | "k") if ctrl => update(a, Msg::SearchFocus),
        Key::Named(Named::Escape) => {
            if a.one.src_open || (a.one.find_open && a.one.find_icon.get()) {
                a.one.src_open = false;
                a.one.find_open = false;
                return Task::none();
            }
            if !a.search.is_empty() {
                a.search.clear();
                return Task::none();
            }
            a.back()
        }
        Key::Named(Named::ArrowUp) => nav(a, "up"),
        Key::Named(Named::ArrowDown) => nav(a, "down"),
        Key::Named(Named::ArrowLeft) => nav(a, "left"),
        Key::Named(Named::ArrowRight) => nav(a, "right"),
        Key::Named(Named::Enter) => nav(a, "enter"),
        Key::Named(Named::ContextMenu) => update(a, Msg::Menu),
        _ => Task::none(),
    }
}

fn set_look(a: &mut App, pad_on: bool) {
    // The owner, Dec 5, 2026: "remove the controller look from all the apps they just suck". A controller still moves
    // around the normal look (red flag 21); it never switches to the controller look any more.
    let _ = pad_on;
    let pad_on = false;
    if a.pad != pad_on {
        a.pad = pad_on;
        pad::PAD_LOOK.store(pad_on, std::sync::atomic::Ordering::Relaxed);
    }
}

fn pad_press(a: &mut App, b: pad::Button) -> Task<Msg> {
    use pad::Button as P;
    pad::ctrl_used();
    if !a.pad && !a.pad_fixed {
        // The first press starts at the page's first button. (It did that at every press, so a controller never got further than the second.)
        if !view::targets(a).iter().any(|t| t.id == a.focus) {
            a.focus = view::first_target(a);
        }
    }
    match b {
        P::Up => nav(a, "up"),
        P::Down => nav(a, "down"),
        P::Left => nav(a, "left"),
        P::Right => nav(a, "right"),
        P::A => nav(a, "enter"),
        P::B => a.back(),
        P::X => {
            if a.dlg.is_some() {
                update(a, Msg::DlgUninstall)
            } else if let Some(m) = one::x_action(a) {
                update(a, m)
            } else {
                update(a, Msg::UpdateAll)
            }
        }
        P::Y => y_action(a),
        P::Lb if theirs::on() => { let m = theirs::step(a, -1); update(a, m) }
        P::Rb if theirs::on() => { let m = theirs::step(a, 1); update(a, m) }
        P::Lb if one::is_one_page(&a.page) || matches!(a.page, Page::Apps) => { let m = one::src_step(a, -1); update(a, m) }
        P::Rb if one::is_one_page(&a.page) || matches!(a.page, Page::Apps) => { let m = one::src_step(a, 1); update(a, m) }
        P::Lb => page_step(a, -1),
        P::Rb => page_step(a, 1),
        P::Menu => {
            if matches!(a.page, Page::App(_)) {
                update(a, Msg::Menu)
            } else if a.page == Page::Work {
                update(a, Msg::Details)
            } else if a.pad && a.page == Page::Home {
                match view::featured(a) {
                    Some((e, _)) => {
                        let t = a.go(Page::App(e.id));
                        a.menu = true;
                        t
                    }
                    None => Task::none(),
                }
            } else {
                Task::none()
            }
        }
        // ⧉ closes the Store from its controller view (the owner, Dec 1: "need a button that closes them")
        P::View => update(a, Msg::Close),
    }
}

fn subscription(_a: &App) -> Subscription<Msg> {
    Subscription::batch([
        Subscription::run(hearth_ui::theme::watch).map(|_| Msg::Theme),
        iced::keyboard::listen().map(Msg::Key),
        Subscription::run(pad::presses).map(Msg::Pad),
        hearth_ui::focus::watch(),
        one::subscription(_a),
        // Frames only while it's looking for updates or updating something (no CPU at rest).
        if _a.checking || !_a.part_busy.is_empty() {
            iced::time::every(std::time::Duration::from_millis(if hearth_ui::motion::reduced() { 500 } else { 33 })).map(|_| Msg::Spin)
        } else {
            Subscription::none()
        },
    ])
}

fn main() -> iced::Result {
    if app::handle_cli(
        "hearth-store-app",
        "Hearth Store: Dragongamer9's apps for Hearth OS, installed, updated, repaired and uninstalled.\n  --check                 the daily look for updates (the user timer), no window\n  --update-all            Update all Hearth apps, no window: a JSON line per change (Hearth Link runs it); --only ID: that app alone\n  --updates-list [--ask]  what's ready to update, one JSON line (Settings reads it)\n  --set-updates auto|restore on|off   the switches of Settings, Updates\n  --finish-setup          what a PC still needs after an update, asked for once with the password window (Mantel runs it)\n  --page home|yours|updates|built-in|settings|app:ID|repair:ID\n  --app ID                then an app's page, from the page --page opened (its back goes there)\n  --show menu|uninstall:ID   open with the ⋯ menu or the uninstall dialog (pictures)\n  --controller / --mouse  the controller look, or the other, whatever is used",
    ) {
        return Ok(());
    }
    if app::flag("--updates-list") {
        std::process::exit(update_all::list());
    }
    if app::flag("--set-updates") {
        std::process::exit(update_all::set());
    }
    // Archived apps' copies (Mantel in Rust) out of the way, whatever started the Store (its window, the daily check,
    // Hearth Link's Update all): Desktop Mode then never starts them again.
    if paths::fixture().is_none() {
        for id in parts::retire_archived() {
            println!("hearth-store: {id} is archived; its copy was moved to ~/.local/share/hearth/parts-archived");
        }
    }
    // A service part's Store copy (Hearth Link) is what runs, also for copies installed before this fix.
    if paths::fixture().is_none() {
        if app::flag("--update-all") {
            // Started by Hearth Link: never restart it under its own update (and nothing restarts by itself there).
            parts::use_store_copies_quiet();
        } else {
            for id in parts::use_store_copies() {
                println!("hearth-store: {id} now starts the Hearth Store's copy (restarted once)");
            }
        }
    }
    if app::flag("--finish-setup") {
        std::process::exit(finish_setup::run());
    }
    // What this PC still needs, by itself, without waiting for Mantel's own update to ask: the first look after signing in
    // (the timer's --check, Desktop Mode only) and whenever the Store opens. Once per Session version (finish_setup.rs).
    if app::flag("--check") && finish_setup::on_the_desktop() {
        finish_setup::run();
    }
    if app::flag("--check") {
        std::process::exit(check::daily());
    }
    if app::flag("--update-all") {
        std::process::exit(update_all::run());
    }
    if finish_setup::on_the_desktop() && app::arg("--show").is_none() {
        std::thread::spawn(finish_setup::run);
    }
    iced::application(App::new, update, view::shown)
        .title("Hearth Store")
        .subscription(subscription)
        .theme(|a: &App| app::iced_theme(&a.p))
        .window(app::window("hearth-store", (1280.0, 800.0), (960.0, 620.0)))
        .default_font(app::INTER)
        .font(one::FONT_XB)
        .font(one::FONT_B)
        .run()
}

#[cfg(test)]
mod store_app_tests {
    use super::*;

    #[test]
    fn signin_buttons_use_the_admin_command_for_setup_and_undo() {
        for (enable, action) in [(true, "install"), (false, "undo")] {
            let cmd = signin_command(enable, true, false, None).unwrap();
            assert_eq!(cmd.get_program(), "pkexec");
            let args: Vec<_> = cmd.get_args().map(|arg| arg.to_str().unwrap()).collect();
            assert_eq!(args, ["/usr/libexec/nimbus/hearth-admin", "signin-session", action]);
        }
    }

    #[test]
    fn signin_buttons_use_the_existing_package_commands_on_older_images() {
        let package = std::path::Path::new("/tmp/Session update/hearth-signin-bootstrap.deb");
        let cmd = signin_command(true, false, false, Some(package)).unwrap();
        assert_eq!(cmd.get_program(), "pkexec");
        let args: Vec<_> = cmd.get_args().map(|arg| arg.to_str().unwrap()).collect();
        assert_eq!(args, ["/usr/libexec/nimbus/hearth-admin", "deb-install", package.to_str().unwrap()]);

        let cmd = signin_command(false, true, true, None).unwrap();
        let args: Vec<_> = cmd.get_args().map(|arg| arg.to_str().unwrap()).collect();
        assert_eq!(args, ["/usr/libexec/nimbus/hearth-admin", "deb-remove", "hearth-signin-bootstrap"]);
    }

    #[test]
    fn signin_shows_the_installers_reason() {
        let refused = r#"{"state": "refused", "message": "Sign-in wasn't set up: A later SDDM drop-in takes priority: zzzzzz.conf Your sign-in setup wasn't changed.", "when": "2026-12-17T22:00:00-06:00"}"#;
        let (state, message) = signin_status_from(refused).unwrap();
        assert_eq!(state, "refused");
        assert!(message.contains("A later SDDM drop-in takes priority"));
        assert!(signin_status_from("not json").is_none(), "a broken file is no reason to show");
        assert!(signin_status_from(r#"{"state": "refused", "message": ""}"#).is_none());
    }

    #[test]
    fn signin_uses_the_live_hearth_writable_layer() {
        assert!(signin_writable("42 30 0:59 / /usr rw - overlay hearth-usr rw"));
        assert!(!signin_writable("42 30 0:59 / /usr ro - ext4 /dev/root ro"));
        assert!(!signin_writable("42 30 0:59 / / rw - overlay hearth-usr rw"));
        assert!(!signin_writable("42 30 0:59 / /usr rw - overlay unrelated rw"));
    }

    fn forge() -> catalog::Part {
        catalog::Part { id: "hearth-forge-app".into(), version: "1.18.1".into(), os: "1.18".into(), path: "hearth-forge-app".into(), url: "https://x/y".into(), sha256: "0".repeat(64), size: 9, notes: vec!["first".into()], missing: vec![], system: false }
    }

    #[test]
    fn not_in_the_image_and_not_got_is_get() {
        assert!(matches!(store_state(&forge(), None, "1.18"), State::Get(r) if r.version == "1.18.1" && r.sha256.len() == 64));
        assert_eq!(store_state(&forge(), None, "1.17"), State::Coming, "not made for this Hearth OS");
    }

    #[test]
    fn got_is_installed_and_opens() {
        let h = parts::Have { version: "1.18.1".into(), os: "1.18".into(), installed: 5, ..Default::default() };
        assert!(matches!(store_state(&forge(), Some(&h), "1.18"), State::UpToDate(i) if i.version == "1.18.1"));
        let old = parts::Have { version: "1.18.0".into(), os: "1.18".into(), ..Default::default() };
        assert!(matches!(store_state(&forge(), Some(&old), "1.18"), State::Ready(i, r) if i.version == "1.18.0" && r.version == "1.18.1"));
        let e = Entry::from_json(&serde_json::json!({"id": "forge", "name": "Hearth Forge", "kind": "app"}), false).unwrap();
        assert_eq!(view::open_label(&e, &store_state(&forge(), Some(&h), "1.18")), "Open");
        assert!(matches!(view::primary(&e, &store_state(&forge(), None, "1.18")), Some(Msg::Start(_, JobKind::Install))));
    }

    /// The owner, Dec 10, 2026: "IF AN APP ISNT INSTALLED ON THE PC IS SHOULD NOT SHOW ITS INSTALLED". A Store app whose
    /// part.json is there but whose program isn't: Get (which puts it back), never "Installed" / Open.
    #[test]
    fn a_store_app_whose_program_is_gone_is_get_again() {
        let broken = parts::Have { version: "1.18.1".into(), os: "1.18".into(), installed: 5, missing: true, ..Default::default() };
        let st = store_state(&forge(), Some(&broken), "1.18");
        assert!(matches!(st, State::Get(ref r) if r.version == "1.18.1"), "{st:?}");
        let e = Entry::from_json(&serde_json::json!({"id": "forge", "name": "Hearth Forge", "kind": "app"}), false).unwrap();
        assert_eq!(view::open_label(&e, &st), "Install");
        assert!(matches!(view::primary(&e, &st), Some(Msg::Start(_, JobKind::Install))), "Get puts it back (a Store app's Start is PartGet)");
    }

    /// Built-in entries' buttons say and do what's true on this PC (red flags 17 and 18).
    #[test]
    fn built_in_buttons_are_what_is_really_on_this_pc() {
        use hearth_store::catalog::Here;
        let link = Entry::from_json(&serde_json::json!({"id": "hearth-link", "name": "Hearth Link", "kind": "builtin", "partId": "hearth-link",
            "part": {"id": "hearth-link", "version": "1.18.6", "os": "1.18", "path": "hearth-link", "url": "https://x/y", "sha256": "0".repeat(64)}}), false).unwrap();
        // The screenshot: Hearth Link on this PC, a service with no window. Its button is Settings (Settings › Hearth ›
        // Your devices), never an "Open" that says it isn't on this PC.
        let here = Entry { here: Here::Yes, ..link.clone() };
        assert_eq!(view::open_label(&here, &State::BuiltIn), "Settings");
        assert!(matches!(view::primary(&here, &State::BuiltIn), Some(Msg::Launch(ref id)) if id == "hearth-link"));
        assert_eq!(catalog::act(&here), catalog::Act::Settings("link".into()));
        assert_eq!(view::built_word(&here), "Built in");
        // Not on this PC: it says so, and its button opens Hearth OS updates.
        let gone = Entry { here: Here::No, ..link.clone() };
        assert_eq!(view::built_word(&gone), "Not on this PC");
        assert_eq!(view::open_label(&gone, &State::BuiltIn), "Hearth OS updates");
        assert_eq!(catalog::act(&gone), catalog::Act::Updates);
        // An app with a window: Open only when its program is here.
        let cal = Entry::from_json(&serde_json::json!({"id": "calendar", "name": "Calendar", "kind": "builtin", "open": "hearth-calendar"}), false).unwrap();
        assert_eq!(view::open_label(&Entry { here: Here::Yes, ..cal.clone() }, &State::BuiltIn), "Open");
        assert_eq!(view::open_label(&Entry { here: Here::No, ..cal.clone() }, &State::BuiltIn), "Hearth OS updates");
        assert_eq!(view::built_word(&Entry { here: Here::No, ..cal.clone() }), "Not on this PC");
        // Nothing to open and no Settings page: no button at all, and it says it can't tell.
        let odd = Entry::from_json(&serde_json::json!({"id": "something", "name": "Something", "kind": "builtin"}), false).unwrap();
        assert!(view::primary(&odd, &State::BuiltIn).is_none());
        assert!(view::built_button(&odd).is_none());
        assert_eq!(view::built_word(&odd), "Built in · can't check");
    }
}
