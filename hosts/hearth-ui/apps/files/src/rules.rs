//! Tidy a folder with rules (rustyfiles board 7; the owner, Dec 2, 2026: "Fold it into our file manager"): for a
//! folder, rules that say what happens to what lands in it. If a file's kind, name, size or age matches, it's moved to a
//! folder, moved into a folder made from a pattern ({year}, {month}, {kind}, {ext}), renamed, or put in the Trash.
//!
//! - A run shows every step first, item by item, and changes nothing before Apply; nothing is deleted for good (the
//!   Trash is the freedesktop one, so it can be emptied or put back) and nothing is written over (a name already
//!   there is skipped). One Undo (Ctrl+Z, or the note's Undo) takes the whole run back.
//! - The rules are settings: ~/.config/hearth/files/rules.json, one entry per folder, written only when you change
//!   them, through settings_file (atomic, a .bak kept, merged, never defaults over a file that didn't read).
//! - "Run by themselves" is off until you turn it on. On, a systemd user path unit in your home folder
//!   (hearth-files-rules@<folder>.path) runs them when something lands in the folder (`hearth-files-app --run-rules
//!   <folder>`), Files open or not; off, it's taken away. No password, nothing on the system.

use crate::app::{App, Msg, Op, Overlay};
use hearth_ui::ui::{self, btn, t1, tb, ts, Kind};
use iced::widget::{column, container, row, scrollable, text_input, Column, Space};
use iced::{Element, Length, Task};
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

pub const KINDS: [&str; 7] = ["Picture", "Video", "Music", "Document", "Archive", "Installer", "Any"];
pub const THENS: [&str; 4] = ["Move to", "Move into", "Rename to", "Move to the Trash"];

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Rule {
    pub name: String,
    pub on: bool,
    /// "" or one of KINDS
    pub kind: String,
    /// extensions without the dot, any of them
    pub ends: Vec<String>,
    /// the name has this (any case)
    pub has: String,
    pub older_days: u64,
    pub bigger_mb: u64,
    /// 0 move to, 1 move into (a pattern), 2 rename to (a pattern), 3 the Trash
    pub then: usize,
    pub to: String,
}

impl Rule {
    pub fn from(v: &Value) -> Rule {
        let s = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        Rule {
            name: s("name"),
            on: v.get("on").and_then(Value::as_bool).unwrap_or(false),
            kind: s("kind"),
            ends: v.get("ends").and_then(Value::as_array).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default(),
            has: s("has"),
            older_days: v.get("olderDays").and_then(Value::as_u64).unwrap_or(0),
            bigger_mb: v.get("biggerMb").and_then(Value::as_u64).unwrap_or(0),
            then: v.get("then").and_then(Value::as_u64).unwrap_or(0).min(3) as usize,
            to: s("to"),
        }
    }
    pub fn json(&self) -> Value {
        json!({"name": self.name, "on": self.on, "kind": self.kind, "ends": self.ends, "has": self.has, "olderDays": self.older_days, "biggerMb": self.bigger_mb, "then": self.then, "to": self.to})
    }
    /// "If Kind is Picture" / "If Name ends in .deb, .AppImage or .exe · older than 30 days"
    pub fn if_words(&self) -> String {
        let mut w: Vec<String> = Vec::new();
        if !self.kind.is_empty() && self.kind != "Any" {
            w.push(format!("Kind is {}", self.kind));
        }
        if !self.ends.is_empty() {
            let e: Vec<String> = self.ends.iter().map(|x| format!(".{x}")).collect();
            w.push(format!("Name ends in {}", or_list(&e)));
        }
        if !self.has.is_empty() {
            w.push(format!("Name has “{}”", self.has));
        }
        if self.older_days > 0 {
            w.push(format!("older than {} days", self.older_days));
        }
        if self.bigger_mb > 0 {
            w.push(format!("bigger than {} MB", self.bigger_mb));
        }
        if w.is_empty() {
            "If anything".into()
        } else {
            format!("If {}", w.join(" · "))
        }
    }
    pub fn then_words(&self) -> String {
        match self.then {
            0 => format!("Then Move to {}", self.to),
            1 => format!("Then Move into {}", self.to),
            2 => format!("Then Rename to {}", self.to),
            _ => "Then Move to the Trash".into(),
        }
    }
}

fn or_list(v: &[String]) -> String {
    match v.len() {
        0 => String::new(),
        1 => v[0].clone(),
        n => format!("{} or {}", v[..n - 1].join(", "), v[n - 1]),
    }
}

pub fn kind_of(ext: &str) -> &'static str {
    match ext.to_lowercase().as_str() {
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "heic" | "avif" | "svg" | "tif" | "tiff" => "Picture",
        "mp4" | "mkv" | "webm" | "mov" | "avi" | "m4v" => "Video",
        "mp3" | "flac" | "ogg" | "wav" | "m4a" | "opus" => "Music",
        "pdf" | "doc" | "docx" | "odt" | "txt" | "md" | "xlsx" | "ods" | "pptx" | "csv" | "rtf" | "epub" => "Document",
        "zip" | "7z" | "rar" | "tar" | "gz" | "xz" | "zst" | "bz2" | "iso" => "Archive",
        "deb" | "rpm" | "appimage" | "exe" | "msi" | "flatpakref" | "run" => "Installer",
        _ => "",
    }
}

/// One file as the rules see it.
#[derive(Debug, Clone)]
pub struct Item {
    pub path: String,
    pub name: String,
    pub size: u64,
    /// seconds since it was last changed
    pub age: u64,
    pub mtime: i64,
}

pub fn ext_of(name: &str) -> String {
    Path::new(name).extension().map(|e| e.to_string_lossy().to_string()).unwrap_or_default()
}

pub fn matches(r: &Rule, it: &Item) -> bool {
    let ext = ext_of(&it.name);
    if !r.kind.is_empty() && r.kind != "Any" && kind_of(&ext) != r.kind {
        return false;
    }
    if !r.ends.is_empty() && !r.ends.iter().any(|e| e.trim_start_matches('.').eq_ignore_ascii_case(&ext)) {
        return false;
    }
    if !r.has.is_empty() && !it.name.to_lowercase().contains(&r.has.to_lowercase()) {
        return false;
    }
    if r.older_days > 0 && it.age < r.older_days * 86400 {
        return false;
    }
    if r.bigger_mb > 0 && it.size < r.bigger_mb * 1024 * 1024 {
        return false;
    }
    true
}

fn home() -> String {
    hearth_ui::paths::home().to_string_lossy().to_string()
}

fn expand(p: &str) -> String {
    match p.strip_prefix("~/") {
        Some(r) => format!("{}/{r}", home()),
        None if p == "~" => home(),
        None => p.to_string(),
    }
}

/// {year}, {month}, {day}, {kind}, {ext}, {name} (without its extension) from the file.
pub fn fill(pattern: &str, it: &Item) -> String {
    let l = hearth_ui::time::local(it.mtime);
    let ext = ext_of(&it.name);
    let stem = Path::new(&it.name).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let kind = match kind_of(&ext) {
        "" => "Other",
        k => k,
    };
    pattern
        .replace("{year}", &format!("{:04}", l.year))
        .replace("{month}", &format!("{:02}", l.mon + 1))
        .replace("{day}", &format!("{:02}", l.day))
        .replace("{kind}", kind)
        .replace("{ext}", &ext)
        .replace("{name}", &stem)
}

/// One step of a run: the file, where it goes, and the words for it.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub from: String,
    pub to: String,
    pub words: String,
    pub trash: bool,
}

/// "Pictures › From downloads" from home.
fn where_words(dir: &str) -> String {
    let h = home();
    let d = dir.strip_prefix(&h).unwrap_or(dir).trim_start_matches('/');
    d.split('/').filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" › ")
}

fn trash_dir() -> PathBuf {
    std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| hearth_ui::paths::home().join(".local/share")).join("Trash")
}

/// What a run would do now: for each file at the top of the folder, the first rule that's on and matches. Nothing is
/// written over: a name that's already where it would go is left where it is.
pub fn plan(rules: &[Rule], items: &[Item]) -> Vec<Step> {
    let mut out: Vec<Step> = Vec::new();
    for it in items {
        let Some(r) = rules.iter().find(|r| r.on && matches(r, it)) else { continue };
        let parent = Path::new(&it.path).parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
        let (to, words, trash) = match r.then {
            0 | 1 => {
                let dir = expand(&fill(&r.to, it));
                if dir.is_empty() || dir == parent {
                    continue;
                }
                (format!("{dir}/{}", it.name), where_words(&dir), false)
            }
            2 => {
                let mut n = fill(&r.to, it);
                let ext = ext_of(&it.name);
                if !ext.is_empty() && !n.to_lowercase().ends_with(&format!(".{}", ext.to_lowercase())) {
                    n = format!("{n}.{ext}");
                }
                if n.is_empty() || n.contains('/') || n == it.name {
                    continue;
                }
                (format!("{parent}/{n}"), format!("renamed {n}"), false)
            }
            _ => {
                let to = trash_dir().join("files").join(&it.name).to_string_lossy().to_string();
                (to, format!("Trash ({} days old)", it.age / 86400), true)
            }
        };
        if std::fs::symlink_metadata(&to).is_ok() || out.iter().any(|s| s.to == to) {
            continue;
        }
        out.push(Step { from: it.path.clone(), to, words, trash });
    }
    out
}

/// The files at the top of `dir` (not folders, not hidden ones).
pub fn items_of(dir: &str) -> Vec<Item> {
    let now = std::time::SystemTime::now();
    let mut v: Vec<Item> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            let m = e.metadata().ok()?;
            if name.starts_with('.') || !m.is_file() || name.ends_with(".part") || name.ends_with(".crdownload") {
                return None;
            }
            let mt = m.modified().ok()?;
            Some(Item {
                path: e.path().to_string_lossy().to_string(),
                name,
                size: m.len(),
                age: now.duration_since(mt).map(|d| d.as_secs()).unwrap_or(0),
                mtime: mt.duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0),
            })
        })
        .collect();
    v.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    v
}

/// Does the run: moves and renames (rename(2), never over anything), the Trash the freedesktop way (its .trashinfo
/// written first). Returns what moved (for one Undo) and how many were skipped.
pub fn apply(steps: &[Step]) -> (Vec<(String, String)>, usize) {
    let mut done = Vec::new();
    let mut skipped = 0;
    for s in steps {
        let to = Path::new(&s.to);
        if std::fs::symlink_metadata(&s.from).is_err() || std::fs::symlink_metadata(to).is_ok() {
            skipped += 1;
            continue;
        }
        if let Some(d) = to.parent() {
            if std::fs::create_dir_all(d).is_err() {
                skipped += 1;
                continue;
            }
        }
        if s.trash {
            let info = trash_dir().join("info");
            let _ = std::fs::create_dir_all(&info);
            let name = to.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let when = {
                let l = hearth_ui::time::local(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0));
                format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}", l.year, l.mon + 1, l.day, l.hour, l.min, l.sec)
            };
            let body = format!("[Trash Info]\nPath={}\nDeletionDate={when}\n", pct(&s.from));
            if std::fs::write(info.join(format!("{name}.trashinfo")), body).is_err() {
                skipped += 1;
                continue;
            }
        }
        if std::fs::rename(&s.from, to).is_ok() {
            done.push((s.from.clone(), s.to.clone()));
        } else {
            skipped += 1;
        }
    }
    (done, skipped)
}

/// A path as the Trash's info files write it (percent-encoded, slashes kept).
fn pct(p: &str) -> String {
    p.bytes().map(|b| if b.is_ascii_alphanumeric() || b"/-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// After an Undo put something back out of the Trash: its .trashinfo goes too.
pub fn untrash_info(moves: &[(String, String)]) {
    let files = trash_dir().join("files");
    for (_, to) in moves {
        let t = Path::new(to);
        if t.parent() == Some(files.as_path()) && std::fs::symlink_metadata(t).is_err() {
            if let Some(n) = t.file_name() {
                let _ = std::fs::remove_file(trash_dir().join("info").join(format!("{}.trashinfo", n.to_string_lossy())));
            }
        }
    }
}

// ------------------------------------------------------------------ the rules kept (settings)

pub fn file() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| hearth_ui::paths::home().join(".config")).join("hearth/files/rules.json")
}

/// A folder's rules and whether they run by themselves.
pub fn load(dir: &str) -> (Vec<Rule>, bool) {
    let v = hearth_ui::settings_file::read_json(&file());
    let f = v.get(dir).cloned().unwrap_or(Value::Null);
    (f.get("rules").and_then(Value::as_array).map(|a| a.iter().map(Rule::from).collect()).unwrap_or_default(), f.get("auto").and_then(Value::as_bool).unwrap_or(false))
}

/// Written only when you change them (merged with the other folders' entries).
pub fn save(dir: &str, rules: &[Rule], auto: bool) -> Result<(), String> {
    let f = file();
    if let Some(d) = f.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let entry = json!({"rules": rules.iter().map(Rule::json).collect::<Vec<_>>(), "auto": auto});
    let d = dir.to_string();
    hearth_ui::settings_file::update_json(&f, move |m: &mut Map<String, Value>| {
        m.insert(d, entry);
    })
    .map(|_| ())
    .map_err(|e| e.to_string())
}

/// systemd's escaping of a path for a unit's instance name.
fn unit_name(dir: &str) -> String {
    let o = std::process::Command::new("systemd-escape").args(["--path", dir]).output();
    let esc = o.ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    format!("hearth-files-rules@{esc}")
}

/// Run by themselves: the user path unit on (watching the folder) or off.
pub fn set_auto(dir: &str, on: bool) -> Result<(), String> {
    let units = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| hearth_ui::paths::home().join(".config")).join("systemd/user");
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let name = unit_name(dir);
    if name.ends_with('@') {
        return Err("systemd-escape isn't here".into());
    }
    let sc = |args: &[&str]| std::process::Command::new("systemctl").arg("--user").args(args).status().map(|s| s.success()).unwrap_or(false);
    if on {
        std::fs::create_dir_all(&units).map_err(|e| e.to_string())?;
        // a Store update moves the program: the units point at Files' launcher when there is one
        let launcher = ["/usr/bin/hearth-files-app", "/usr/local/bin/hearth-files-app"].iter().find(|p| Path::new(p).exists()).map(|p| p.to_string()).unwrap_or_else(|| exe.to_string_lossy().to_string());
        std::fs::write(units.join("hearth-files-rules@.path"), "[Unit]\nDescription=Hearth Files: rules for %I\n\n[Path]\nPathChanged=%I\nTriggerLimitIntervalSec=10\nTriggerLimitBurst=5\n\n[Install]\nWantedBy=default.target\n").map_err(|e| e.to_string())?;
        std::fs::write(units.join("hearth-files-rules@.service"), format!("[Unit]\nDescription=Hearth Files: rules for %I\n\n[Service]\nType=oneshot\n# a moment for a download to finish writing\nExecStartPre=/bin/sleep 3\nExecStart={launcher} --run-rules %I\nNice=10\n")).map_err(|e| e.to_string())?;
        sc(&["daemon-reload"]);
        if !sc(&["enable", "--now", &format!("{name}.path")]) {
            return Err("systemd didn't start watching it".into());
        }
    } else {
        sc(&["disable", "--now", &format!("{name}.path")]);
    }
    Ok(())
}

/// `hearth-files-app --run-rules DIR`: the folder's rules, done (only when they run by themselves).
pub fn run_cli(dir: &str) -> i32 {
    let (rules, auto) = load(dir);
    if !auto {
        return 0;
    }
    let steps = plan(&rules, &items_of(dir));
    let (done, _) = apply(&steps);
    if !done.is_empty() {
        let _ = std::process::Command::new("notify-send").args(["-a", "Hearth Files", &format!("Rules for {}", base(dir)), &format!("{} tidied. Open the folder in Files to see where they went.", done.len())]).status();
    }
    0
}

fn base(dir: &str) -> String {
    Path::new(dir).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| dir.to_string())
}

// ------------------------------------------------------------------ the dialog

#[derive(Debug, Clone, Default)]
pub struct Rules {
    pub dir: String,
    pub rules: Vec<Rule>,
    pub auto: bool,
    pub steps: Vec<Step>,
    /// the new rule being made (None: the list)
    pub new: Option<Rule>,
    pub ends_text: String,
    pub older_text: String,
    pub said: String,
}

#[derive(Debug, Clone)]
pub enum RuMsg {
    Open(String),
    Toggle(usize),
    Remove(usize),
    Auto,
    AutoDone(Result<(), String>),
    NewRule,
    Name(String),
    Kind(usize),
    Ends(String),
    Has(String),
    Older(String),
    Then(usize),
    To(String),
    SaveNew,
    CancelNew,
    Apply,
    Close,
}

fn replan(r: &mut Rules) {
    r.steps = plan(&r.rules, &items_of(&r.dir));
}

fn keep(a: &mut App) {
    if let Some(r) = a.rules.as_ref() {
        if let Err(e) = save(&r.dir, &r.rules, r.auto) {
            if let Some(r) = a.rules.as_mut() {
                r.said = format!("Couldn't keep the rules: {e}");
            }
        }
    }
}

pub fn update(a: &mut App, m: RuMsg) -> Task<Msg> {
    let rm = |m| Msg::Rules(m);
    match m {
        RuMsg::Open(dir) => {
            let (rules, auto) = load(&dir);
            let mut r = Rules { dir, rules, auto, ..Default::default() };
            replan(&mut r);
            a.rules = Some(r);
            a.overlay = Some(Overlay::Rules);
        }
        RuMsg::Close => {
            a.rules = None;
            a.overlay = None;
        }
        RuMsg::Toggle(i) => {
            if let Some(r) = a.rules.as_mut() {
                if let Some(x) = r.rules.get_mut(i) {
                    x.on = !x.on;
                }
                replan(r);
            }
            keep(a);
        }
        RuMsg::Remove(i) => {
            if let Some(r) = a.rules.as_mut() {
                if i < r.rules.len() {
                    r.rules.remove(i);
                }
                replan(r);
            }
            keep(a);
        }
        RuMsg::Auto => {
            let Some(r) = a.rules.as_mut() else { return Task::none() };
            r.auto = !r.auto;
            let (dir, on) = (r.dir.clone(), r.auto);
            keep(a);
            return Task::perform(async move { set_auto(&dir, on) }, move |x| rm(RuMsg::AutoDone(x)));
        }
        RuMsg::AutoDone(x) => {
            if let (Err(e), Some(r)) = (x, a.rules.as_mut()) {
                // it couldn't watch the folder: the switch goes back off, and you're told
                r.auto = false;
                r.said = format!("They can't run by themselves here: {e}");
                keep(a);
            }
        }
        RuMsg::NewRule => {
            if let Some(r) = a.rules.as_mut() {
                r.new = Some(Rule { name: String::new(), on: true, kind: "Picture".into(), then: 0, to: "~/Pictures".into(), ..Default::default() });
                r.ends_text.clear();
                r.older_text.clear();
            }
        }
        RuMsg::CancelNew => {
            if let Some(r) = a.rules.as_mut() {
                r.new = None;
            }
        }
        RuMsg::Name(s) => edit(a, |n| n.name = s),
        RuMsg::Kind(k) => edit(a, |n| n.kind = KINDS[k.min(KINDS.len() - 1)].to_string()),
        RuMsg::Ends(s) => {
            if let Some(r) = a.rules.as_mut() {
                r.ends_text = s.clone();
            }
            edit(a, |n| n.ends = s.split(|c: char| c == ',' || c.is_whitespace()).map(|x| x.trim().trim_start_matches('.').to_string()).filter(|x| !x.is_empty() && x != "or").collect())
        }
        RuMsg::Has(s) => edit(a, |n| n.has = s),
        RuMsg::Older(s) => {
            if let Some(r) = a.rules.as_mut() {
                r.older_text = s.clone();
            }
            edit(a, |n| n.older_days = s.trim().parse().unwrap_or(0))
        }
        RuMsg::Then(t) => edit(a, |n| {
            n.then = t.min(3);
            if n.then == 1 && !n.to.contains('{') {
                n.to = "~/Videos/{year}-{month}".into();
            }
            if n.then == 2 {
                n.to = "{year}-{month}-{day} {name}".into();
            }
        }),
        RuMsg::To(s) => edit(a, |n| n.to = s),
        RuMsg::SaveNew => {
            if let Some(r) = a.rules.as_mut() {
                if let Some(mut n) = r.new.take() {
                    if n.name.trim().is_empty() {
                        n.name = format!("{} {}", n.if_words().trim_start_matches("If "), n.then_words().to_lowercase().trim_start_matches("then ").to_string());
                    }
                    r.rules.push(n);
                    replan(r);
                }
            }
            keep(a);
        }
        RuMsg::Apply => {
            let Some(r) = a.rules.as_ref() else { return Task::none() };
            let (done, skipped) = apply(&r.steps);
            let n = done.len();
            if n > 0 {
                a.push_undo(Op::Sort { moves: done });
            }
            a.rules = None;
            a.overlay = None;
            let msg = format!("{n} tidied{}. Ctrl+Z puts them back.", if skipped > 0 { format!(", {skipped} left where they were") } else { String::new() });
            let say = a.say(&msg, false);
            return Task::batch([a.reload(), say]);
        }
    }
    Task::none()
}

fn edit(a: &mut App, f: impl FnOnce(&mut Rule)) {
    if let Some(n) = a.rules.as_mut().and_then(|r| r.new.as_mut()) {
        f(n);
    }
}

fn switch<'a>(p: &hearth_ui::Pal, on: bool, m: Msg) -> Element<'a, Msg> {
    crate::search_all::switch(p, on, m)
}

fn card<'a>(p: &hearth_ui::Pal, c: Column<'a, Msg>, lit: bool) -> Element<'a, Msg> {
    container(c.spacing(3.0))
        .padding(14.0)
        .width(Length::Fill)
        .style(ui::boxed(if lit { hearth_ui::Pal::mix(p.panel, p.accent, 0.14) } else { hearth_ui::Pal::mix(p.panel, p.text, 0.03) }, p.r(10.0), Some((if lit { p.accent } else { p.line }, 1.0))))
        .into()
}

pub fn dialog(a: &App) -> Element<'_, Msg> {
    let p = a.p;
    let Some(r) = a.rules.as_ref() else { return Space::new().into() };
    let rm = |m| Msg::Rules(m);
    let mut left = Column::new().spacing(10.0).width(Length::Fixed(540.0)).push(ts(format!("Rules for {}", base(&r.dir)), 22.0, p.text));
    for (i, x) in r.rules.iter().enumerate() {
        let head = row![tb(x.name.clone(), 15.0, p.text), Space::new().width(Length::Fill), btn(&p, "✕", Kind::Normal, false, Some(rm(RuMsg::Remove(i)))), switch(&p, x.on, rm(RuMsg::Toggle(i)))].spacing(10.0).align_y(iced::Center);
        left = left.push(card(&p, column![head, t1(x.if_words(), 13.5, p.muted), t1(x.then_words(), 13.5, p.muted)], i == 0 && x.on));
    }
    match &r.new {
        None => left = left.push(btn(&p, "+ New rule", Kind::Normal, false, Some(rm(RuMsg::NewRule)))),
        Some(n) => {
            let chips = |items: &[&'static str], at: usize, mk: fn(usize) -> RuMsg| -> Element<'static, Msg> {
                let mut rw = iced::widget::Row::new().spacing(6.0);
                for (k, s) in items.iter().enumerate() {
                    rw = rw.push(btn(&p, *s, if k == at { Kind::Primary } else { Kind::Normal }, false, Some(Msg::Rules(mk(k)))));
                }
                rw.wrap().into()
            };
            let kind_at = KINDS.iter().position(|k| *k == n.kind).unwrap_or(KINDS.len() - 1);
            let field = |ph: &str, v: &str, f: fn(String) -> RuMsg| text_input(ph, v).on_input(move |s| Msg::Rules(f(s))).size(14.0).padding(8.0);
            let c = column![
                tb("A new rule", 15.0, p.text),
                field("Its name (or leave it: it's named from what it does)", &n.name, RuMsg::Name),
                t1("If Kind is", 13.0, p.muted),
                chips(&KINDS, kind_at, RuMsg::Kind),
                row![field("Name ends in (deb, AppImage, exe)", &r.ends_text, RuMsg::Ends), field("Name has", &n.has, RuMsg::Has), field("Older than (days)", &r.older_text, RuMsg::Older)].spacing(8.0),
                t1("Then", 13.0, p.muted),
                chips(&THENS, n.then, RuMsg::Then),
                if n.then < 3 { Element::from(field(if n.then == 2 { "The new name: {year}-{month}-{day} {name}" } else { "The folder: ~/Pictures, or ~/Videos/{year}-{month}" }, &n.to, RuMsg::To)) } else { Element::from(Space::new()) },
                row![Space::new().width(Length::Fill), btn(&p, "Cancel", Kind::Normal, false, Some(rm(RuMsg::CancelNew))), btn(&p, "Add the rule", Kind::Primary, false, Some(rm(RuMsg::SaveNew)))].spacing(8.0),
            ];
            left = left.push(card(&p, c.spacing(8.0), false));
        }
    }
    left = left.push(Space::new().height(Length::Fill));
    let auto = row![column![tb("Run by themselves", 15.0, p.text), t1(format!("Every time something lands in {}", base(&r.dir)), 13.5, p.muted)].spacing(3.0), Space::new().width(Length::Fill), switch(&p, r.auto, rm(RuMsg::Auto))].align_y(iced::Center);
    left = left.push(card(&p, column![auto], false));

    let mut list = Column::new().spacing(8.0);
    for s in r.steps.iter().take(300) {
        let name = Path::new(&s.from).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        list = list.push(row![container(t1(name, 14.0, p.text)).width(Length::FillPortion(1)).clip(true), container(t1(format!("→ {}", s.words), 14.0, p.text)).width(Length::FillPortion(1)).clip(true)].spacing(10.0));
    }
    if r.steps.is_empty() {
        list = list.push(t1(if r.rules.iter().any(|x| x.on) { "Nothing here matches a rule that's on." } else { "Turn a rule on, or make one, to see what it would do." }, 14.0, p.muted));
    }
    let n = r.steps.len();
    let right = column![
        t1("What a run would do now (nothing has changed yet)", 14.0, p.muted),
        scrollable(list).height(Length::Fill),
        t1("Nothing is deleted for good and nothing is written over.", 13.5, p.muted),
        t1(r.said.clone(), 13.0, p.danger),
        row![Space::new().width(Length::Fill), btn(&p, "Close", Kind::Normal, false, Some(rm(RuMsg::Close))), btn(&p, format!("Apply {n} change{}", if n == 1 { "" } else { "s" }), Kind::Primary, false, if n > 0 { Some(rm(RuMsg::Apply)) } else { None })].spacing(10.0),
    ]
    .spacing(12.0)
    .width(Length::Fill);
    container(row![left, right].spacing(26.0)).padding(26.0).width(Length::Fixed(1300.0)).height(Length::Fixed(780.0)).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn it(name: &str, days: u64) -> Item {
        Item { path: format!("/nowhere/Downloads/{name}"), name: name.into(), size: 1000, age: days * 86400, mtime: 1_764_000_000 }
    }

    #[test]
    fn rules_match_and_plan() {
        let pics = Rule { name: "Pictures".into(), on: true, kind: "Picture".into(), then: 0, to: "/nowhere/Pictures/From downloads".into(), ..Default::default() };
        let old = Rule { name: "Old installers".into(), on: true, ends: vec!["deb".into(), "AppImage".into(), "exe".into()], older_days: 30, then: 3, ..Default::default() };
        let vids = Rule { name: "Videos by month".into(), on: false, kind: "Video".into(), then: 1, to: "/nowhere/Videos/{year}-{month}".into(), ..Default::default() };
        let items = vec![it("Night Express.png", 1), it("hearth-1.17.deb", 40), it("hearth-1.18.deb", 2), it("clip.mp4", 5)];
        let s = plan(&[pics.clone(), old.clone(), vids.clone()], &items);
        assert_eq!(s.len(), 2);
        assert_eq!(s[0].words, "nowhere › Pictures › From downloads");
        assert!(s[1].trash && s[1].words == "Trash (40 days old)");
        assert_eq!(old.if_words(), "If Name ends in .deb, .AppImage or .exe · older than 30 days");
        assert_eq!(vids.then_words(), "Then Move into /nowhere/Videos/{year}-{month}");
        // the video rule on: a folder from the pattern
        let mut v2 = vids.clone();
        v2.on = true;
        let s = plan(&[v2], &items);
        assert!(s[0].to.starts_with("/nowhere/Videos/20") && s[0].to.ends_with("/clip.mp4"));
        // kept as settings and read back the same
        assert_eq!(Rule::from(&old.json()), old);
    }

    #[test]
    fn a_run_moves_and_undo_puts_back() {
        let d = std::env::temp_dir().join(format!("hearth-rules-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("a.png"), b"x").unwrap();
        std::fs::write(d.join("b.txt"), b"y").unwrap();
        let r = Rule { name: "p".into(), on: true, kind: "Picture".into(), then: 0, to: d.join("Pics").to_string_lossy().to_string(), ..Default::default() };
        let steps = plan(&[r], &items_of(&d.to_string_lossy()));
        assert_eq!(steps.len(), 1);
        let (done, skipped) = apply(&steps);
        assert_eq!((done.len(), skipped), (1, 0));
        assert!(d.join("Pics/a.png").exists() && !d.join("a.png").exists() && d.join("b.txt").exists());
        assert_eq!(crate::sortdl::swap(&done, true), 1);
        assert!(d.join("a.png").exists());
        let _ = std::fs::remove_dir_all(&d);
    }
}
