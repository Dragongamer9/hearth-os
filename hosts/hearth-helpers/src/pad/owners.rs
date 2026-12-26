//! Who has the controller: the window in front when it reads it itself (docs/CONTROLLER-FOCUS.md), or when it's a game.

use super::note;
use crate::common::{json::dumps, value};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

const DESKTOP_RESCAN: f64 = 30.0;   // s: .desktop files are looked through again at most this often
/// Hearth's own windows are never "a game", even full screen.
const HEARTH_APPS: [&str; 7] = ["hearth", "io.github.dragongamer9", "nimbus", "org.hearth", "quickshell", "org.quickshell", "mantel"];
const WINE_APPS: [&str; 5] = ["proton", "steam_proton", "umu-run", "gamescope", "wine"];

/// The buttons these apps read themselves, so the helper leaves them alone there (each press has one owner).
const READS_ITSELF: [&str; 11] = ["a", "b", "x", "y", "lb", "rb", "up", "down", "left", "right", "menu"];
/// Apps whose tabs LB / RB switch (Ctrl+Page Up / Down, their own shortcut).
const TAB_APPS: [&str; 7] = ["hearth-g15-app", "hearth-tasks", "hearth-files", "hearth-file-chooser", "hearth-capture", "hearth-resmon", "hearth-retro"];

#[derive(PartialEq)]
pub enum Has { App, Tabs, Helper }

/// Who has this button over the window in front.
pub fn button_owner(app: &str, button: &str) -> Has {
    let a = app_key(app);
    let reads = match a.as_str() {
        "hearth-settings" | "hearth-store" => READS_ITSELF.contains(&button),
        "hearth-notes" => READS_ITSELF.contains(&button) || button == "lt" || button == "rt",
        _ => false,
    };
    if reads { Has::App } else if (button == "lb" || button == "rb") && TAB_APPS.contains(&a.as_str()) { Has::Tabs } else { Has::Helper }
}

/// A window's app id or a .desktop id, compared without case and without ".desktop".
pub fn app_key(app: &str) -> String {
    let a = app.trim().to_lowercase();
    a.strip_suffix(".desktop").map(String::from).unwrap_or(a)
}

pub fn runtime_hearth() -> PathBuf {
    // SAFETY: only asks who we are.
    crate::common::files::runtime_dir().unwrap_or_else(|| PathBuf::from(format!("/run/user/{}", unsafe { libc::getuid() }))).join("hearth")
}

/// What Mods says is playing now (game-running/<pid>.json): the window names each game can have. A file whose process
/// is gone counts for nothing.
fn games_running() -> HashSet<String> {
    let mut names = HashSet::new();
    let Ok(rd) = std::fs::read_dir(runtime_hearth().join("game-running")) else { return names };
    for e in rd.flatten() {
        if !e.file_name().to_string_lossy().ends_with(".json") { continue; }
        let Some(d) = std::fs::read(e.path()).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()) else { continue };
        let alive = value::number(&d["pid"]).is_some_and(|p| p > 0.0 && Path::new(&format!("/proc/{}", p as i64)).exists());
        if !alive { continue; }
        names.extend(d["names"].as_array().into_iter().flatten().filter_map(Value::as_str).filter(|s| !s.is_empty()).map(str::to_lowercase));
    }
    names
}

/// Why the window in front is a game, in a few words ("" when it isn't).
pub fn game_reason(app: &str, fullscreen: bool) -> &'static str {
    let a = app_key(app);
    let hearth = HEARTH_APPS.iter().any(|p| a.strip_prefix(p).is_some_and(|r| r.is_empty() || r.starts_with(['.', '-', '_'])));
    if a.is_empty() || hearth { return ""; }
    if a.starts_with("steam_app_") { return "a Steam game"; }
    if a.ends_with(".exe") || a.starts_with("wine") || WINE_APPS.contains(&a.as_str()) { return "a Windows game (Wine / Proton)"; }
    let running = games_running();
    if running.contains(&a) || running.contains(&format!("{a}.exe")) { return "a game Mods started"; }
    if fullscreen { "a full-screen app" } else { "" }
}

/// game-front.json, which Hearth's Rust apps read before they act on a press. A file whose helper is gone counts as no game.
pub fn write_game_front(why: &str, app: &str) {
    let path = runtime_hearth().join("game-front.json");
    let data = json!({"game": !why.is_empty(), "app": if why.is_empty() { "" } else { app }, "why": why, "pid": std::process::id()});
    let r = private_dir(&runtime_hearth()).and_then(|_| {
        let tmp = path.with_file_name(format!("game-front.json.{}.tmp", std::process::id()));
        std::fs::write(&tmp, dumps(&data))?;
        std::fs::rename(&tmp, &path)
    });
    if let Err(e) = r { note(&format!("game in front: couldn't say so to Hearth's apps ({e})")); }
}

/// The folder, made for this person only when it isn't there yet.
pub fn private_dir(d: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(d)
}

fn desktop_dirs() -> Vec<PathBuf> {
    let home = std::env::var_os("XDG_DATA_HOME").filter(|d| !d.is_empty()).map(PathBuf::from).unwrap_or_else(|| crate::common::files::home().join(".local/share"));
    let sys = std::env::var("XDG_DATA_DIRS").ok().filter(|d| !d.is_empty()).unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    std::iter::once(home).chain(sys.split(':').filter(|d| !d.is_empty()).map(PathBuf::from)).map(|d| d.join("applications")).collect()
}

/// The ids a .desktop file with X-Hearth-Controller=true gives its windows: its own name and its StartupWMClass.
fn desktop_ids(path: &Path) -> Vec<String> {
    let Ok(b) = std::fs::read(path) else { return Vec::new() };
    let t = String::from_utf8_lossy(&b);
    if !t.contains("X-Hearth-Controller") { return Vec::new(); }
    let (mut ids, mut on, mut ours) = (Vec::new(), false, false);
    for l in t.lines().map(str::trim) {
        if l.starts_with('[') { ours = l == "[Desktop Entry]"; continue; }
        let Some((k, v)) = l.split_once('=').filter(|_| ours).map(|(k, v)| (k.trim(), v.trim())) else { continue };
        if k == "X-Hearth-Controller" { on = ["true", "1", "yes"].contains(&v.to_lowercase().as_str()); }
        if k == "StartupWMClass" && !v.is_empty() { ids.push(app_key(v)); }
    }
    if !on { return Vec::new(); }
    ids.push(app_key(&path.file_name().unwrap_or_default().to_string_lossy()));
    ids
}

/// Three ways a window says it reads the controller itself; any one is enough: the shared list (controller-apps.json), the
/// .desktop key, and a claim over the helper's socket (held while that connection stays open).
pub struct Owners { listed: HashSet<String>, desktop: HashSet<String>, claims: HashMap<String, HashSet<String>>, scanned: Option<f64>, dirs: Option<Vec<PathBuf>> }

impl Owners {
    /// `dirs`: where .desktop files are (None: the usual places).
    pub fn new(list: &Path, dirs: Option<Vec<PathBuf>>) -> Owners {
        let listed = match std::fs::read(list).map_err(|e| e.to_string()).and_then(|b| serde_json::from_slice::<Value>(&b).map_err(|e| e.to_string())) {
            Ok(d) if d.is_object() => d["apps"].as_array().into_iter().flatten()
                .map(|a| app_key(&value::text(if a.is_object() { &a["id"] } else { a }))).filter(|a| !a.is_empty()).collect(),
            r => {
                note(&format!("controller apps list unreadable ({}): only .desktop files and claims count", r.err().unwrap_or_else(|| "not a list".into())));
                HashSet::new()
            }
        };
        Owners { listed, desktop: HashSet::new(), claims: HashMap::new(), scanned: None, dirs }
    }
    pub fn counts(&mut self, now: f64) -> (usize, usize) { self.scan(now); (self.listed.len(), self.desktop.len()) }
    fn scan(&mut self, now: f64) {
        if self.scanned.is_some_and(|t| now - t < DESKTOP_RESCAN) { return; }
        self.scanned = Some(now);
        self.desktop = self.dirs.clone().unwrap_or_else(desktop_dirs).iter().inspect(|_| crate::common::busy::again()).filter_map(|d| std::fs::read_dir(d).ok()).flat_map(|d| d.flatten())
            .map(|e| e.path()).filter(|p| p.to_string_lossy().ends_with(".desktop")).flat_map(|p| desktop_ids(&p)).collect();
    }
    pub fn claim(&mut self, app: &str, who: &str) {
        let a = app_key(app);
        if !a.is_empty() { self.claims.entry(a).or_default().insert(who.into()); }
    }
    pub fn unclaim(&mut self, app: &str, who: &str) {
        let a = app_key(app);
        if let Some(s) = self.claims.get_mut(&a) { s.remove(who); if s.is_empty() { self.claims.remove(&a); } }
    }
    /// Everything that connection claimed.
    pub fn drop_all(&mut self, who: &str) { self.claims.retain(|_, s| { s.remove(who); !s.is_empty() }); }
    pub fn owns(&mut self, app: &str, now: f64) -> bool {
        let a = app_key(app);
        if a.is_empty() { return false; }
        if self.listed.contains(&a) || self.claims.contains_key(&a) { return true; }
        self.scan(now);
        self.desktop.contains(&a)
    }
}
