//! hearth-cleanup-app: Hearth Cleanup, a Hearth Store app that frees space on the whole PC (the approved boards
//! docs/mockups/hearth-cleanup, checklist docs/mockups/checklists/hearth-cleanup.md). What fills each drive, a list
//! first (caches that rebuild themselves, the Trash, what removed apps and games left behind with their saves kept,
//! bigger things you decide on), big and old files, copies of the same file, cleaning by itself when space runs low,
//! and a controller view it switches to by itself when a controller is used (board 04), back with the mouse or touch.
//!
//! Your things go to the Trash first (clean.rs); never the Hearth OS you can go back to, saves or settings. Opening it
//! writes none of your settings (only its own notes: the last look, a daily record of how full the drive is).
//! Settings › Storage keeps cleaning up games (docs/STORAGE.md); moving games uses the same mover (Hearth's core).
//! Made of blocks: each part of each page is a block (Edit layout).
//!
//!   --page overview|clean|big|settings   that page
//!   --controller / --mouse               the controller view, or the other, whatever is used (pictures)
//!   --auto                               the daily look (the user timer): notices, and cleaning by itself when on

mod clean;
mod pad;
mod scan;
mod view;

use hearth_ui::app::{self, win};
use iced::keyboard::{key::Named, Event as KEvent, Key};
use iced::{Element, Subscription, Task};
use scan::{Group, Scan};
use serde_json::{json, Value};
use std::collections::BTreeSet;

pub const APP: &str = "cleanup";

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Page {
    Overview,
    Clean,
    Big,
    Settings,
}
pub const PAGES: [(Page, &str); 4] = [(Page::Overview, "Overview"), (Page::Clean, "Clean up"), (Page::Big, "Big and old files"), (Page::Settings, "Settings")];

#[derive(Debug, Clone, PartialEq)]
pub enum Pop {
    /// Move picked… / Move to: which drive
    MoveTo(Vec<String>),
    /// sure? (Clean up N GB) for the controller's Y
    Sure,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Describe(hearth_ui::describe::DMsg),
    Theme,
    Look,
    Looked(Box<Scan>),
    Go(Page),
    Drive(usize),
    Tick(String),
    TickGroup(Group),
    Clean,
    Cleaned(String, u64, Vec<String>),
    KeepSaves(String),
    LookInside,
    BigTab(u8),
    BigTick(String),
    Show(String),
    MoveTo(Vec<String>, String),
    MovePicked,
    TrashPicked,
    Dup(usize),
    PutBack,
    Idea(usize),
    Set(&'static str, Value),
    Unleave(String),
    LeaveOut,
    Picked(Option<String>),
    Pop(Pop),
    Close,
    Pad(pad::Button),
    Key(KEvent),
    Pointer,
    ToastOff,
    Drag,
    Max,
    Min,
    WClose,
    Resize(iced::window::Direction),
}

pub struct App {
    pub describe: hearth_ui::describe::Describe,
    pub p: hearth_ui::Pal,
    pub page: Page,
    pub scan: Option<Scan>,
    pub looking: bool,
    pub busy: bool,
    pub picked: BTreeSet<String>,
    pub drive: usize,
    pub big_tab: u8,
    pub big_picked: BTreeSet<String>,
    pub set: Value,
    pub said: String,
    pub pop: Option<Pop>,
    /// the controller view (board 04)
    pub pad: bool,
    pub pad_fixed: bool,
    pub focus: usize,
    pub toast: bool,
}

impl App {
    fn new() -> (App, Task<Msg>) {
        let page = match app::arg("--page").as_deref() {
            Some("clean") => Page::Clean,
            Some("big") => Page::Big,
            Some("settings") => Page::Settings,
            _ => Page::Overview,
        };
        let forced = if app::flag("--controller") { Some(true) } else if app::flag("--mouse") { Some(false) } else { None };
        // the last look at once (scan.json), then a fresh one when it's older than 30 minutes
        let cached: Option<Scan> = if std::env::var_os("HEARTH_CLEANUP_FIXTURE").is_some() { Some(scan::look()) } else { std::fs::read_to_string(scan::own_dir().join("scan.json")).ok().and_then(|t| serde_json::from_str(&t).ok()) };
        let fresh = cached.as_ref().map(|s| scan::now().saturating_sub(s.when) < 1800).unwrap_or(false);
        let mut a = App {
            describe: hearth_ui::describe::Describe::new(APP, "Hearth Cleanup").with_pages(view::BLOCKS).with_kit(&view::KIT),
            p: hearth_ui::theme::load(),
            page,
            scan: None,
            looking: !fresh,
            busy: false,
            picked: BTreeSet::new(),
            drive: 0,
            big_tab: 0,
            big_picked: BTreeSet::new(),
            set: scan::settings(),
            said: String::new(),
            pop: None,
            pad: forced.unwrap_or(false),
            pad_fixed: forced.is_some(),
            focus: 0,
            toast: false,
        };
        if let Some(s) = cached {
            a.took(s);
        }
        pad::PAD_LOOK.store(a.pad, std::sync::atomic::Ordering::Relaxed);
        if app::flag("--controller") && std::env::var_os("HEARTH_CLEANUP_TOAST").is_some() {
            a.toast = true;
        }
        let mut t = vec![];
        if !fresh {
            t.push(look_task());
        }
        // the daily look's timer (notices; cleaning by itself only when that's on): the app's own user timer
        if std::env::var_os("HEARTH_CLEANUP_FIXTURE").is_none() {
            std::thread::spawn(|| {
                let _ = timer(true);
            });
        }
        (a, Task::batch(t))
    }

    /// A new look: Hearth's own ticks (caches yes, saves no, bigger things never); the big files not opened in a year
    /// that are in Downloads ticked (installers, ISOs).
    fn took(&mut self, s: Scan) {
        self.picked = s.items.iter().filter(|i| i.ticked).map(|i| i.id.clone()).collect();
        let year = scan::now().saturating_sub(365 * 86_400);
        self.big_picked = s.big.iter().filter(|b| b.opened < year && !b.is_dir && b.path.contains("/Downloads/")).map(|b| b.path.clone()).collect();
        self.scan = Some(s);
    }

    pub fn set_str(&self, k: &str, d: &str) -> String {
        self.set.get(k).and_then(Value::as_str).unwrap_or(d).to_string()
    }
    pub fn set_u64(&self, k: &str, d: u64) -> u64 {
        self.set.get(k).and_then(Value::as_u64).unwrap_or(d)
    }
    pub fn set_bool(&self, k: &str, d: bool) -> bool {
        self.set.get(k).and_then(Value::as_bool).unwrap_or(d)
    }

    pub fn picked_size(&self) -> u64 {
        self.scan.as_ref().map(|s| s.items.iter().filter(|i| self.picked.contains(&i.id)).map(|i| i.size).sum()).unwrap_or(0)
    }
    pub fn all_size(&self) -> u64 {
        self.scan.as_ref().map(|s| s.items.iter().map(|i| i.size).sum()).unwrap_or(0)
    }
    /// What "Clean up N GB safely" means on the Overview: Hearth's own ticks.
    pub fn safe_size(&self) -> u64 {
        self.scan.as_ref().map(|s| s.items.iter().filter(|i| i.ticked).map(|i| i.size).sum()).unwrap_or(0)
    }
    pub fn shown_big(&self) -> Vec<scan::Big> {
        let Some(s) = &self.scan else { return Vec::new() };
        let year = scan::now().saturating_sub(365 * 86_400);
        let mut v: Vec<scan::Big> = match self.big_tab {
            0 => s.big.iter().filter(|b| b.opened < year).cloned().collect(),
            2 => s.big.iter().filter(|b| b.path.contains("/Downloads/")).cloned().collect(),
            _ => s.big.clone(),
        };
        v.truncate(60);
        v
    }
}

/// Any work off the window's thread.
pub fn work<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> impl std::future::Future<Output = T> + Send + 'static {
    let (tx, rx) = futures::channel::oneshot::channel();
    let _ = std::thread::Builder::new().name("cleanup-work".into()).spawn(move || {
        let _ = tx.send(f());
    });
    async move { rx.await.expect("Hearth Cleanup's work stopped") }
}

fn look_task() -> Task<Msg> {
    Task::perform(work(scan::look), |s| Msg::Looked(Box::new(s)))
}

/// A few seconds, then `m` (the controller view's notice).
fn after(secs: u64, m: Msg) -> Task<Msg> {
    let (tx, rx) = futures::channel::oneshot::channel::<()>();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(secs));
        let _ = tx.send(());
    });
    Task::perform(async move { rx.await.ok() }, move |_| m.clone())
}

fn save(a: &mut App, k: &'static str, v: Value) {
    let mut m = serde_json::Map::new();
    m.insert(k.to_string(), v);
    if let Err(e) = hearth_oss_kit_a::save_settings(APP, m) {
        a.said = format!("Couldn't save that: {e}");
    }
    a.set = scan::settings();
}

fn update(a: &mut App, m: Msg) -> Task<Msg> {
    match m {
        Msg::Describe(dm) => {
            if let Some(m) = hearth_ui::studio::act(&dm).and_then(view::block_action) {
                return update(a, m);
            }
            return a.describe.update(dm).map(Msg::Describe);
        }
        Msg::Theme => a.p = hearth_ui::theme::load(),
        Msg::Look => {
            if !a.looking {
                a.looking = true;
                return look_task();
            }
        }
        Msg::Looked(s) => {
            a.looking = false;
            if std::env::var_os("HEARTH_CLEANUP_FIXTURE").is_none() {
                let _ = std::fs::create_dir_all(scan::own_dir());
                let _ = hearth_ui::settings_file::write_text(&scan::own_dir().join("scan.json"), &serde_json::to_string(&*s).unwrap_or_default());
            }
            a.took(*s);
        }
        Msg::Go(p) => {
            a.page = p;
            a.focus = 0;
            a.pop = None;
        }
        Msg::Drive(i) => a.drive = i,
        Msg::Tick(id) => {
            if !a.picked.remove(&id) {
                a.picked.insert(id);
            }
        }
        Msg::TickGroup(g) => {
            let ids: Vec<String> = a.scan.as_ref().map(|s| s.items.iter().filter(|i| i.group == g).map(|i| i.id.clone()).collect()).unwrap_or_default();
            let all = ids.iter().all(|i| a.picked.contains(i));
            for i in ids {
                if all {
                    a.picked.remove(&i);
                } else {
                    a.picked.insert(i);
                }
            }
        }
        Msg::Clean => {
            if a.busy {
                return Task::none();
            }
            a.pop = None;
            if std::env::var_os("HEARTH_CLEANUP_FIXTURE").is_some() {
                a.said = "(A picture: nothing is cleaned here.)".into();
                return Task::none();
            }
            if a.set_bool("notGaming", true) && scan::game_running() {
                a.said = "A game is running: Hearth Cleanup waits until it closes.".into();
                return Task::none();
            }
            let items: Vec<scan::Item> = a.scan.as_ref().map(|s| s.items.iter().filter(|i| a.picked.contains(&i.id)).cloned().collect()).unwrap_or_default();
            if items.is_empty() {
                return Task::none();
            }
            a.busy = true;
            a.said = "Cleaning up…".into();
            let days = a.set_u64("trashDays", 7);
            return Task::perform(
                work(move || {
                    let d = clean::clean(&items, days);
                    clean::note_last(&d, false, days);
                    d
                }),
                |d| Msg::Cleaned(if d.problems.is_empty() { String::new() } else { d.problems.join(" · ") }, d.freed + d.in_trash, d.trashed),
            );
        }
        Msg::Cleaned(problems, freed, trashed) => {
            a.busy = false;
            a.said = if problems.is_empty() {
                format!("Freed {}{}.", hearth_oss_kit_a::size_words(freed), if trashed.is_empty() { String::new() } else { format!(" · {} thing{} in the Trash for {} days (Put them back on Overview's Last time)", trashed.len(), if trashed.len() == 1 { "" } else { "s" }, a.set_u64("trashDays", 7)) })
            } else {
                format!("Freed {}. Some didn't go: {}", hearth_oss_kit_a::size_words(freed), hearth_ui::ui::fit(&problems, 220))
            };
            a.looking = true;
            return look_task();
        }
        Msg::KeepSaves(id) => {
            let Some(it) = a.scan.as_ref().and_then(|s| s.items.iter().find(|i| i.id == id).cloned()) else { return Task::none() };
            match clean::keep_saves(&it) {
                Ok(to) => {
                    a.said = format!("The saves are in {} now; the prefix can go.", hearth_oss_kit_a::tilde(&to));
                    a.picked.insert(id.clone());
                    if let Some(s) = a.scan.as_mut() {
                        if let Some(i) = s.items.iter_mut().find(|i| i.id == id) {
                            i.saves.clear();
                            i.label = i.label.replace(" · has saves", " · saves kept");
                        }
                    }
                }
                Err(e) => a.said = format!("Couldn't keep the saves: {e}"),
            }
        }
        Msg::LookInside => {
            let t = scan::trash_dir().join("files");
            open_folder(&t.to_string_lossy());
        }
        Msg::BigTab(t) => a.big_tab = t,
        Msg::BigTick(p) => {
            if !a.big_picked.remove(&p) {
                a.big_picked.insert(p);
            }
        }
        Msg::Show(p) => {
            let path = std::path::Path::new(&p);
            let dir = if path.is_dir() { path.to_path_buf() } else { path.parent().map(|x| x.to_path_buf()).unwrap_or_default() };
            open_folder(&dir.to_string_lossy());
        }
        Msg::MoveTo(paths, mount) => {
            a.pop = None;
            if std::env::var_os("HEARTH_CLEANUP_FIXTURE").is_some() {
                return Task::none();
            }
            a.busy = true;
            a.said = "Moving…".into();
            return Task::perform(work(move || clean::move_to(&paths, &mount)), |d| Msg::Cleaned(d.problems.join(" · "), d.freed, Vec::new()));
        }
        Msg::MovePicked => {
            let v: Vec<String> = a.big_picked.iter().cloned().collect();
            if !v.is_empty() {
                a.pop = Some(Pop::MoveTo(v));
            }
        }
        Msg::TrashPicked => {
            if std::env::var_os("HEARTH_CLEANUP_FIXTURE").is_some() || a.big_picked.is_empty() {
                return Task::none();
            }
            let v: Vec<String> = a.big_picked.iter().cloned().collect();
            a.big_picked.clear();
            let days = a.set_u64("trashDays", 7);
            return Task::perform(
                work(move || {
                    let mut d = clean::Done::default();
                    for p in &v {
                        let size = scan::size_of(std::path::Path::new(p), &[]);
                        match clean::to_trash(std::path::Path::new(p)) {
                            Ok(n) => {
                                d.trashed.push(n);
                                d.in_trash += size;
                            }
                            Err(e) => d.problems.push(e),
                        }
                    }
                    clean::note_last(&d, false, days);
                    d
                }),
                |d| Msg::Cleaned(d.problems.join(" · "), d.in_trash, d.trashed),
            );
        }
        Msg::Dup(i) => {
            let Some(d) = a.scan.as_ref().and_then(|s| s.dups.get(i).cloned()) else { return Task::none() };
            if std::env::var_os("HEARTH_CLEANUP_FIXTURE").is_some() {
                return Task::none();
            }
            let days = a.set_u64("trashDays", 7);
            return Task::perform(
                work(move || {
                    let r = clean::dup_go(&d.keep, &d.others, d.link);
                    if !r.trashed.is_empty() {
                        clean::note_last(&r, false, days);
                    }
                    r
                }),
                |d| Msg::Cleaned(d.problems.join(" · "), d.freed + d.in_trash, d.trashed),
            );
        }
        Msg::PutBack => {
            let Some(last) = a.scan.as_ref().and_then(|s| s.last.clone()) else { return Task::none() };
            if std::env::var_os("HEARTH_CLEANUP_FIXTURE").is_some() {
                return Task::none();
            }
            let problems = clean::put_back(&last.trashed);
            a.said = if problems.is_empty() { "They're back where they were.".into() } else { problems.join(" · ") };
            let _ = std::fs::remove_file(scan::own_dir().join("last.json"));
            a.looking = true;
            return look_task();
        }
        Msg::Idea(i) => {
            let Some(idea) = a.scan.as_ref().and_then(|s| s.ideas.get(i).cloned()) else { return Task::none() };
            if std::env::var_os("HEARTH_CLEANUP_FIXTURE").is_some() {
                return Task::none();
            }
            if let Some(mount) = idea.what.strip_prefix("games:") {
                // Settings › Storage's own mover, through Hearth's core (one game at a time, a journal, nothing lost)
                let (ids, mount) = (idea.ids.clone(), mount.to_string());
                a.busy = true;
                a.said = format!("Moving {} game{}…", ids.len(), if ids.len() == 1 { "" } else { "s" });
                return Task::perform(
                    work(move || {
                        let mut problems = Vec::new();
                        for id in ids {
                            let o = hearth_ui::run::blocking(&["nimbus".into(), "--settings-call".into(), "diskspace.move".into(), json!({"id": id, "to": mount}).to_string()]);
                            if !o.ok {
                                problems.push(o.why());
                            }
                        }
                        problems
                    }),
                    move |pr| Msg::Cleaned(pr.join(" · "), idea.frees, Vec::new()),
                );
            }
            // a folder: which drive
            a.pop = Some(Pop::MoveTo(idea.ids.clone()));
        }
        Msg::Set(k, v) => {
            save(a, k, v);
            if k == "auto" || k == "often" {
                std::thread::spawn(|| {
                    let _ = timer(true);
                });
            }
        }
        Msg::Unleave(p) => {
            let mut v: Vec<Value> = a.set.get("leaveOut").and_then(Value::as_array).cloned().unwrap_or_default();
            v.retain(|x| x.as_str() != Some(p.as_str()));
            save(a, "leaveOut", Value::Array(v));
        }
        Msg::LeaveOut => {
            return Task::perform(pick_folder(), Msg::Picked);
        }
        Msg::Picked(Some(p)) => {
            let p = hearth_oss_kit_a::tilde(std::path::Path::new(&p));
            let mut v: Vec<Value> = a.set.get("leaveOut").and_then(Value::as_array).cloned().unwrap_or_default();
            if !v.iter().any(|x| x.as_str() == Some(p.as_str())) {
                v.push(json!(p));
                save(a, "leaveOut", Value::Array(v));
            }
        }
        Msg::Picked(None) => {}
        Msg::Pop(p) => a.pop = Some(p),
        Msg::Close => a.pop = None,
        Msg::Pad(b) => return view::pad_press(a, b),
        Msg::Key(ev) => return key(a, ev),
        Msg::Pointer => {
            if a.pad && !a.pad_fixed && pad::desk_in_use() {
                return set_look(a, false);
            }
        }
        Msg::ToastOff => a.toast = false,
        Msg::Drag => return win::drag(),
        Msg::Max => return win::toggle_maximize(),
        Msg::Min => return win::minimize(),
        Msg::WClose => return win::close(),
        Msg::Resize(d) => return win::resize(d),
    }
    Task::none()
}

pub fn set_look(a: &mut App, pad_on: bool) -> Task<Msg> {
    // The owner, Dec 5, 2026: "remove the controller look from all the apps they just suck". A controller still moves
    // around the normal look (red flag 21); it never switches to the controller look any more.
    let _ = pad_on;
    let pad_on = false;
    if a.pad == pad_on {
        return Task::none();
    }
    a.pad = pad_on;
    pad::PAD_LOOK.store(pad_on, std::sync::atomic::Ordering::Relaxed);
    if pad_on {
        a.focus = 0;
        a.toast = true;
        return after(6, Msg::ToastOff);
    }
    a.toast = false;
    Task::none()
}

fn key(a: &mut App, ev: KEvent) -> Task<Msg> {
    let KEvent::KeyPressed { key, modifiers, .. } = ev else { return Task::none() };
    if let Some(dm) = hearth_ui::arrange::arrange_key(&a.describe, &key, modifiers) {
        return a.describe.update(dm).map(Msg::Describe);
    }
    let mut t = Task::none();
    if a.pad && !a.pad_fixed && pad::desk_in_use() {
        t = set_look(a, false);
    }
    match key.as_ref() {
        Key::Named(Named::Escape) => {
            if a.pop.is_some() {
                a.pop = None;
            }
        }
        Key::Named(Named::F5) => return update(a, Msg::Look),
        _ => {}
    }
    t
}

fn open_folder(p: &str) {
    if std::env::var_os("HEARTH_CLEANUP_FIXTURE").is_some() {
        return;
    }
    let files = ["hearth-files-app", "xdg-open"];
    for f in files {
        if std::process::Command::new(f).arg(p).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().is_ok() {
            return;
        }
    }
}

/// Hearth's Open window for a folder (hearth-file-chooser; zenity where it isn't).
fn pick_folder() -> impl std::future::Future<Output = Option<String>> + Send + 'static {
    work(|| {
        let o = hearth_ui::run::blocking(&["zenity".into(), "--file-selection".into(), "--directory".into(), "--title=Leave a folder out".into()]);
        let s = o.out.trim().to_string();
        (o.ok && !s.is_empty()).then_some(s)
    })
}

// ------------------------------------------------------------------ the daily look (--auto)

fn unit_dir() -> std::path::PathBuf {
    std::env::var_os("XDG_CONFIG_HOME").map(std::path::PathBuf::from).unwrap_or_else(|| scan::home().join(".config")).join("systemd/user")
}

/// The app's own user timer: once a day (and an hour after signing in), `--auto`. It only notices how full the drive
/// is unless Clean caches and the Trash is on. The Store's command (~/.local/bin) starts it, so an update keeps it.
fn timer(on: bool) -> Result<(), String> {
    let (svc, tmr) = (unit_dir().join("hearth-cleanup.service"), unit_dir().join("hearth-cleanup.timer"));
    let ctl = |x: &[&str]| {
        let _ = std::process::Command::new("systemctl").arg("--user").args(x).output();
    };
    if !on {
        ctl(&["disable", "--now", "hearth-cleanup.timer"]);
        let _ = std::fs::remove_file(&tmr);
        let _ = std::fs::remove_file(&svc);
        return Ok(());
    }
    let store_cmd = scan::home().join(".local/bin/hearth-cleanup-app");
    let exe = if store_cmd.exists() { store_cmd } else { std::env::current_exe().map_err(|e| e.to_string())? };
    let s = format!("# Hearth Cleanup's daily look (made by Hearth Cleanup): how full the drive is, and cleaning by itself only when that's on\n[Unit]\nDescription=Hearth Cleanup: the daily look\nConditionPathExists={0}\n\n[Service]\nType=oneshot\nNice=19\nIOSchedulingClass=idle\nExecStart={0} --auto\n", exe.display());
    let t = "[Unit]\nDescription=Hearth Cleanup: once a day\n\n[Timer]\nOnBootSec=1h\nOnUnitActiveSec=1d\nRandomizedDelaySec=20min\nPersistent=true\n\n[Install]\nWantedBy=timers.target\n";
    if std::fs::read_to_string(&svc).ok().as_deref() == Some(s.as_str()) && tmr.exists() {
        return Ok(());
    }
    std::fs::create_dir_all(unit_dir()).map_err(|e| e.to_string())?;
    hearth_ui::settings_file::write_text(&svc, &s).map_err(|e| e.to_string())?;
    hearth_ui::settings_file::write_text(&tmr, t).map_err(|e| e.to_string())?;
    ctl(&["daemon-reload"]);
    ctl(&["enable", "--now", "hearth-cleanup.timer"]);
    Ok(())
}

fn notify(title: &str, body: &str) {
    let _ = std::process::Command::new("notify-send").args(["-a", "Hearth Cleanup", "-i", "hearth-cleanup", title, body]).status();
}

/// The low space notice, with its button (Clean up N GB): pressed, Hearth Cleanup opens on its list.
fn notify_clean(title: &str, body: &str, button: &str) {
    let o = std::process::Command::new("notify-send").args(["-a", "Hearth Cleanup", "-i", "hearth-cleanup", "-t", "600000", "-w", "-A", &format!("clean={button}"), title, body]).output();
    let pressed = o.map(|o| String::from_utf8_lossy(&o.stdout).trim() == "clean").unwrap_or(false);
    if pressed {
        let me = std::env::current_exe().unwrap_or_else(|_| "hearth-cleanup-app".into());
        let _ = std::process::Command::new(me).args(["--page", "clean"]).spawn();
    }
}

/// --auto: the daily look. Notices: a week before the drive is full, and at 95%. Cleaning by itself (only when on, never
/// while a game runs): caches that rebuild themselves and what's been in the Trash longer than its days.
fn auto() -> i32 {
    let set = scan::settings();
    let s = scan::look();
    let _ = std::fs::create_dir_all(scan::own_dir());
    let _ = hearth_ui::settings_file::write_text(&scan::own_dir().join("scan.json"), &serde_json::to_string(&s).unwrap_or_default());
    let Some(this) = s.drives.iter().find(|d| d.name == "This PC").cloned() else { return 0 };
    let notes_f = scan::own_dir().join("noticed.json");
    let mut noticed: Value = std::fs::read_to_string(&notes_f).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(json!({}));
    let today = scan::now() / 86_400;
    let safe: u64 = s.items.iter().filter(|i| i.ticked).map(|i| i.size).sum();
    // the notice waits for its button, so it comes last
    let mut pending: Option<(String, String, String)> = None;
    if this.pct() >= 95 && noticed["full95"].as_u64() != Some(today) {
        pending = Some((format!("{} is {}% full", this.name, this.pct()), format!("Hearth Cleanup can free {} safely.", hearth_oss_kit_a::size_words(safe)), format!("Clean up {}", hearth_oss_kit_a::size_words(safe))));
        noticed["full95"] = json!(today);
    } else if s.days_left > 0 && s.days_left <= 7 && noticed["week"].as_u64().map(|d| d + 7 <= today).unwrap_or(true) {
        pending = Some((format!("{} fills up in about {} day{}", this.name, s.days_left, if s.days_left == 1 { "" } else { "s" }), "Hearth Cleanup can make room.".to_string(), format!("Clean up {}", hearth_oss_kit_a::size_words(safe))));
        noticed["week"] = json!(today);
    }
    let on = set["auto"].as_bool().unwrap_or(false);
    let low_pct = set["lowPct"].as_u64().unwrap_or(15);
    let weekly = set["often"].as_str() == Some("weekly");
    let last_auto = noticed["lastAuto"].as_u64().unwrap_or(0);
    let free_pct = if this.total == 0 { 100 } else { 100 * this.free / this.total };
    let due = if weekly { last_auto + 7 <= today } else { free_pct < low_pct };
    if on && due && !(set["notGaming"].as_bool().unwrap_or(true) && scan::game_running()) {
        let days = set["trashDays"].as_u64().unwrap_or(7);
        let items: Vec<scan::Item> = s.items.iter().filter(|i| i.ticked && i.group == Group::Caches && !matches!(i.how, scan::How::Run { admin: true, .. })).cloned().collect();
        let mut d = clean::clean(&items, days);
        if days > 0 && set["trashDays"].as_u64() != Some(0) {
            d.freed += clean::empty_trash(Some(days));
        }
        clean::note_last(&d, true, days);
        noticed["lastAuto"] = json!(today);
        if d.freed > 0 {
            notify("Hearth Cleanup freed space by itself", &format!("{} of caches and old things in the Trash.", hearth_oss_kit_a::size_words(d.freed)));
        }
    }
    let _ = hearth_ui::settings_file::write_text(&notes_f, &noticed.to_string());
    if let Some((t, b, k)) = pending {
        notify_clean(&t, &b, &k);
    }
    0
}

fn subscription(_a: &App) -> Subscription<Msg> {
    Subscription::batch([
        Subscription::run(hearth_ui::theme::watch).map(|_| Msg::Theme),
        iced::keyboard::listen().map(Msg::Key),
        Subscription::run(pad::presses).map(Msg::Pad),
        hearth_ui::focus::watch(),
        iced::event::listen_with(|e, _, _| match e {
            iced::Event::Mouse(iced::mouse::Event::CursorMoved { .. }) | iced::Event::Mouse(iced::mouse::Event::ButtonPressed(_)) | iced::Event::Touch(_) => Some(Msg::Pointer),
            _ => None,
        }),
    ])
}

fn shown(a: &App) -> Element<'_, Msg> {
    // tells Hearth Pilot what's on the window (hearth_ui::appmap)
    hearth_ui::appmap::mapped(shown_unmapped(a))
}

fn shown_unmapped(a: &App) -> Element<'_, Msg> {
    view::view(a)
}

fn main() -> iced::Result {
    if app::handle_cli("hearth-cleanup-app", "Hearth Cleanup: see what fills your drives and free space safely.\n  --page overview|clean|big|settings\n  --controller / --mouse   the controller view, or the other, whatever is used\n  --auto                   the daily look (the user timer): notices, and cleaning by itself when that's on") {
        return Ok(());
    }
    if app::flag("--auto") {
        std::process::exit(auto());
    }
    iced::application(App::new, update, shown)
        .title(|_: &App| "Hearth Cleanup".to_string())
        .subscription(subscription)
        .theme(|a: &App| app::iced_theme(&a.p))
        .window(app::window("hearth-cleanup", (1400.0, 900.0), (980.0, 640.0)))
        .default_font(app::INTER)
        .run()
}
