//! Running a program off the window's thread: Hearth's helpers (hearth-tasks, hearth_restore.py,
//! hearth_reliability.py) do the work, the apps only show it. Each run is one short-lived thread; nothing polls.

use serde_json::Value;
use std::future::Future;
use std::process::{Command, Stdio};

/// What a program printed (stdout, stderr) and whether it ended well.
#[derive(Debug, Clone)]
pub struct Output {
    pub ok: bool,
    pub code: i32,
    pub out: String,
    pub err: String,
}

impl Output {
    /// Its stdout as JSON (the last JSON line, for helpers that print notes first).
    pub fn json(&self) -> Option<Value> {
        if let Ok(v) = serde_json::from_str::<Value>(self.out.trim()) {
            return Some(v);
        }
        self.out.lines().rev().find_map(|l| serde_json::from_str::<Value>(l.trim()).ok())
    }
    /// A short reason to show when it failed.
    pub fn why(&self) -> String {
        let t = plain(&format!("{}\n{}", self.err, self.out));
        t.trim().lines().last().unwrap_or("").trim_start_matches("error: ").to_string()
    }
}

/// What a program printed, without what's only for a terminal (colours, a spinner that's drawn over itself): a page showed
/// NetworkManager's as a row of empty boxes. One line for each thing said, no empty ones.
pub fn plain(text: &str) -> String {
    let mut out = String::new();
    let mut it = text.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '\x1b' => {
                if it.peek() == Some(&'[') {
                    it.next();
                    // up to the letter that ends it
                    while it.next().is_some_and(|x| !('@'..='~').contains(&x)) {}
                } else {
                    it.next();
                }
            }
            '\r' | '\n' => out.push('\n'),
            '\t' => out.push(' '),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out.lines().map(str::trim_end).filter(|l| !l.trim().is_empty()).collect::<Vec<_>>().join("\n")
}

// ------------------------------------------------------------------ another PC (the Settings app's PC picker)

/// The PC this app is changing: another of your PCs (its Hearth Link id and name), or None for this one. Set by the
/// Settings app's PC picker (the owner, Dec 5, 2026: "i want to be able to change every one of my devices settings
/// from my anyone of my devices pc"); every program then runs there, through Hearth Link (`hearth-link on`,
/// remote_settings.rs), and every settings file is read there.
#[derive(Debug, Clone, PartialEq)]
pub struct Target {
    pub id: String,
    pub name: String,
}

static TARGET: std::sync::Mutex<Option<Target>> = std::sync::Mutex::new(None);

pub fn set_target(t: Option<Target>) {
    *TARGET.lock().unwrap_or_else(|p| p.into_inner()) = t;
}

pub fn target() -> Option<Target> {
    TARGET.lock().unwrap_or_else(|p| p.into_inner()).clone()
}

thread_local! {
    /// What the change being made is, in words ("change Night light"), for the other PC's history and for the person
    /// at a family member's PC to allow. Empty while only reading.
    static WHAT: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
}

/// A change being made on the picked PC now (its words), for "Waiting for …'s OK" on a family member's PC.
static PENDING: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
/// The last change made on the picked PC: its words, when (ms), whether it worked, whether Undo can put it back (it
/// went through the change history).
#[derive(Debug, Clone, PartialEq)]
pub struct Done {
    pub what: String,
    pub at: u64,
    pub ok: bool,
    pub undo: bool,
    pub why: String,
    /// The change's own number in that PC's change history: Undo puts back this one and no other.
    pub undo_id: Option<u64>,
}
static LAST_DONE: std::sync::Mutex<Option<Done>> = std::sync::Mutex::new(None);
thread_local! {
    static UNDO: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The change-history helper a change went through (`python3 <helper>`), to ask it which change that was.
    static HIST: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
    static FAILED: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
}

pub fn pending() -> Option<String> {
    PENDING.lock().unwrap_or_else(|p| p.into_inner()).clone()
}

/// Which row a change on the picked PC was made from (its title), for the words on that row itself: "Waiting for
/// the OK on …" while it goes, "Changed from this PC just now" after (settings-other-pcs boards 5 and 6).
#[derive(Debug, Clone, PartialEq)]
pub struct RowNote {
    pub row: String,
    pub what: String,
    pub at: u64,
    pub pending: bool,
    pub ok: bool,
}
static ROW_NOTE: std::sync::Mutex<Option<RowNote>> = std::sync::Mutex::new(None);
/// The app's focused row's title (the Settings app sets it: the mouse and the controller both move the focus).
static ROW_SOURCE: std::sync::OnceLock<fn() -> Option<String>> = std::sync::OnceLock::new();

pub fn set_row_source(f: fn() -> Option<String>) {
    let _ = ROW_SOURCE.set(f);
}
/// The note for the row with this title, if the last change on the picked PC was made from it.
pub fn row_note(title: &str) -> Option<RowNote> {
    let n = ROW_NOTE.lock().unwrap_or_else(|p| p.into_inner());
    n.as_ref().filter(|x| !title.is_empty() && x.row == title).cloned()
}
/// The row a change being made now was made from (None: none going, or no row was focused).
pub fn pending_row() -> Option<String> {
    let n = ROW_NOTE.lock().unwrap_or_else(|p| p.into_inner());
    n.as_ref().filter(|x| x.pending && !x.row.is_empty()).map(|x| x.row.clone())
}
/// Forgets the row's note (another PC picked).
pub fn clear_row_note() {
    *ROW_NOTE.lock().unwrap_or_else(|p| p.into_inner()) = None;
}
/// The last change on the picked PC (taken: shown once).
pub fn take_done() -> Option<Done> {
    LAST_DONE.lock().unwrap_or_else(|p| p.into_inner()).take()
}

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// Runs `f` with `what` as the change being made (programs started on this thread inside it carry it).
pub fn changing<R>(what: &str, f: impl FnOnce() -> R) -> R {
    let remote = target().is_some() && !what.is_empty();
    WHAT.with(|w| *w.borrow_mut() = what.to_string());
    UNDO.with(|u| u.set(false));
    HIST.with(|h| h.borrow_mut().clear());
    FAILED.with(|x| x.borrow_mut().clear());
    let row = if remote { ROW_SOURCE.get().and_then(|f| f()).unwrap_or_default() } else { String::new() };
    if remote {
        *PENDING.lock().unwrap_or_else(|p| p.into_inner()) = Some(what.to_string());
        *ROW_NOTE.lock().unwrap_or_else(|p| p.into_inner()) = Some(RowNote { row: row.clone(), what: what.to_string(), at: now_ms(), pending: true, ok: true });
    }
    let r = f();
    if remote {
        *PENDING.lock().unwrap_or_else(|p| p.into_inner()) = None;
        let why = FAILED.with(|x| x.borrow().clone());
        *ROW_NOTE.lock().unwrap_or_else(|p| p.into_inner()) = Some(RowNote { row, what: what.to_string(), at: now_ms(), pending: false, ok: why.is_empty() });
        // Which change it was, asked at once (Undo used to look up "the newest change" only when pressed, so a
        // change made on that PC in between was the one put back). Undo is offered only when this is known.
        WHAT.with(|w| w.borrow_mut().clear());
        let helper = HIST.with(|h| h.borrow().clone());
        let undo_id = if why.is_empty() && UNDO.with(|u| u.get()) && helper.len() == 2 {
            let o = blocking_here(&wrap(&[helper[0].clone(), helper[1].clone(), "history".into(), "1".into()], false));
            if o.ok { newest_change(&o.out) } else { None }
        } else {
            None
        };
        *LAST_DONE.lock().unwrap_or_else(|p| p.into_inner()) = Some(Done { what: what.to_string(), at: now_ms(), ok: why.is_empty(), undo: undo_id.is_some(), why, undo_id });
    }
    WHAT.with(|w| w.borrow_mut().clear());
    r
}

/// A program of a change on the picked PC ended (Settings' runners tell it): kept for "Saved on …".
pub fn note_result(cmd: &[String], o: &Output) {
    if WHAT.with(|w| w.borrow().is_empty()) {
        return;
    }
    if cmd.iter().any(|w| w == "--history") && o.ok {
        UNDO.with(|u| u.set(true));
        if let Some(helper) = cmd.iter().find(|w| w.ends_with("hearth_settings_io.py")) {
            HIST.with(|h| *h.borrow_mut() = vec!["python3".to_string(), helper.clone()]);
        }
    }
    if !o.ok {
        FAILED.with(|x| *x.borrow_mut() = o.why());
    }
}

/// The newest change's number in `history 1`'s answer (a list, or {"changes": [...]}).
pub fn newest_change(out: &str) -> Option<u64> {
    let v: Value = serde_json::from_str(out.trim()).ok()?;
    let list = if v.is_array() { &v } else { &v["changes"] };
    list.get(0)?.get("id")?.as_u64()
}

/// What a program a page runs does, told from the program itself.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    /// It only reads: on a picked PC its answer is kept, and shown again while that PC is asleep.
    Read,
    /// It changes something: never answered from what was kept; on a picked PC it's a change with its row's words.
    Change,
    /// Can't tell: run as it is, and never answered from what was kept.
    Unknown,
}

const READ_SUBS: &[&str] = &["status", "get", "list", "show", "info", "read", "current", "outputs", "input", "pointer", "keyboard",
    "keyboard-layouts", "shortcuts", "details", "devices", "search", "history", "state", "check", "lists", "files", "page", "pages"];
const CHANGE_SUBS: &[&str] = &["set", "merge", "write", "add", "remove", "delete", "apply", "enable", "disable", "undo", "connect", "disconnect",
    "forget", "pair", "unpair", "trust", "rename", "reset", "toggle", "install", "uninstall", "save", "restore", "allow", "deny", "block",
    "unblock", "on", "off", "conf-set", "conf-strip", "create", "clear"];
const READ_PROGS: &[&str] = &["cat", "kreadconfig6", "kreadconfig5", "ls", "stat", "test", "which", "id", "uname", "lsblk", "lspci", "lsusb",
    "wpctl", "pactl", "nmcli", "bluetoothctl", "tailscale", "hostnamectl", "localectl", "timedatectl", "upower"];
// (Looking for networks or devices again isn't a change: a page does it by itself while it's open.)
const CHANGE_VERBS: &[&str] = &["set", "set-default", "set-volume", "set-mute", "set-sink-volume", "set-sink-mute", "set-source-volume",
    "set-source-mute", "set-default-sink", "set-default-source", "modify", "up", "down", "connect", "disconnect", "remove", "delete", "add",
    "pair", "trust", "untrust", "block", "unblock", "power", "on", "off", "import",
    "login", "logout", "switch", "set-hostname", "set-timezone", "set-locale", "set-keymap", "set-x11-keymap", "set-ntp",
    "set-time", "--set"];

/// Reading, changing or not known (the Settings app's own programs; in doubt, not known). The other PC decides for
/// itself what a family member's helper may do (Hearth Link's remote_settings.rs): this only decides what may be
/// answered from what was kept and which rows get "Saved on …".
pub fn kind_of(cmd: &[String]) -> Kind {
    fn base(w: &str) -> &str {
        w.rsplit('/').next().unwrap_or(w)
    }
    let mut w: Vec<&str> = cmd.iter().map(String::as_str).collect();
    loop {
        match w.first().copied().map(base) {
            None => return Kind::Unknown,
            Some("python3") if w.get(1).map(|x| x.starts_with('-')).unwrap_or(true) => return Kind::Unknown,
            Some("timeout" | "python3" | "nice") => {
                w.remove(0);
                while w.first().map(|x| x.starts_with('-') || (!x.is_empty() && x.chars().all(|c| c.is_ascii_digit()))).unwrap_or(false) {
                    w.remove(0);
                }
            }
            _ => break,
        }
    }
    let prog = base(w[0]);
    let sub = w.get(1).copied().unwrap_or("");
    if prog == "pkexec" {
        return Kind::Change;
    }
    if prog == "sh" || prog == "bash" {
        let script = w.get(2).copied().map(str::trim_start).unwrap_or("");
        let first = script.split_whitespace().next().unwrap_or("");
        let reads = ["grep", "cat", "ls", "test", "[", "command", "printf", "echo", "for", "awk", "head", "find", "stat"].contains(&first)
            && ![">", "rm ", "mv ", "cp ", " -i", "tee ", "-delete", "-exec", "system("].iter().any(|x| script.contains(*x));
        return if reads { Kind::Read } else { Kind::Unknown };
    }
    if READ_PROGS.contains(&prog) {
        return if w.iter().skip(1).any(|x| CHANGE_VERBS.contains(x)) { Kind::Change } else { Kind::Read };
    }
    if READ_SUBS.contains(&sub) || sub.ends_with("-status") || sub.ends_with("-list") || sub.ends_with("-info") || sub.starts_with("get-") || sub.starts_with("list-") || sub.starts_with("show-") {
        return Kind::Read;
    }
    if CHANGE_SUBS.contains(&sub) || sub.starts_with("set-") || sub.ends_with("-set") || sub.ends_with("-on") || sub.ends_with("-off") {
        return Kind::Change;
    }
    Kind::Unknown
}

/// The words for a change a page didn't put into words itself: its focused row ("change Night light").
fn row_words() -> String {
    match ROW_SOURCE.get().and_then(|f| f()).filter(|t| !t.trim().is_empty()) {
        Some(t) => format!("change {}", t.trim()),
        None => "change a setting".into(),
    }
}

/// Runs a program here, on this PC, whatever PC is picked (Hearth Link itself, the PC picker's own reads).
pub fn blocking_here(cmd: &[String]) -> Output {
    if cmd.is_empty() {
        return Output { ok: false, code: -1, out: String::new(), err: "nothing to run".into() };
    }
    match Command::new(&cmd[0]).args(&cmd[1..]).stdin(Stdio::null()).output() {
        Ok(o) => Output { ok: o.status.success(), code: o.status.code().unwrap_or(-1), out: String::from_utf8_lossy(&o.stdout).to_string(), err: String::from_utf8_lossy(&o.stderr).to_string() },
        Err(e) => Output { ok: false, code: -1, out: String::new(), err: format!("{}: {e}", cmd[0]) },
    }
}

/// `blocking_here` on its own thread.
pub fn spawn_here(cmd: Vec<String>) -> impl Future<Output = Output> + Send + 'static {
    let (tx, rx) = futures::channel::oneshot::channel();
    let _ = std::thread::Builder::new().name("hearth-ui-run".into()).spawn(move || {
        let _ = tx.send(blocking_here(&cmd));
    });
    async move { rx.await.unwrap_or(Output { ok: false, code: -1, out: String::new(), err: "it stopped".into() }) }
}

/// `hearth-link call <command> <json>` here (the Hearth Store's copy when there is one).
pub fn link_call(command: &str, args: &Value) -> Vec<String> {
    let mut c = link_cmd();
    c.push("call".into());
    c.push(command.into());
    c.push(args.to_string());
    c
}

// What each program read on a picked PC last gave (per PC), so an asleep PC still shows what it had when it was last
// on (the page says it's asleep and since when). Kept in ~/.cache/hearth/settings-pcs/<id>.json, at most 600 answers.
static SEEN: std::sync::Mutex<Option<(String, serde_json::Map<String, Value>)>> = std::sync::Mutex::new(None);
static STALE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn seen_file(id: &str) -> std::path::PathBuf {
    let base = std::env::var_os("XDG_CACHE_HOME").map(std::path::PathBuf::from).unwrap_or_else(|| std::path::PathBuf::from(home()).join(".cache"));
    base.join("hearth").join("settings-pcs").join(format!("{}.json", id.chars().filter(|c| c.is_ascii_alphanumeric()).take(80).collect::<String>()))
}

fn with_seen<R>(id: &str, f: impl FnOnce(&mut serde_json::Map<String, Value>) -> R) -> R {
    let mut g = SEEN.lock().unwrap_or_else(|p| p.into_inner());
    if g.as_ref().map(|(i, _)| i != id).unwrap_or(true) {
        let m = std::fs::read(seen_file(id)).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).and_then(|v| v.as_object().cloned()).unwrap_or_default();
        *g = Some((id.to_string(), m));
    }
    f(&mut g.as_mut().expect("seen").1)
}

/// The picked PC couldn't be reached and what it last said is shown instead: since when (ms; 0: it's answering).
pub fn stale_since() -> u64 {
    STALE.load(std::sync::atomic::Ordering::Relaxed)
}

/// Hearth Link's words when the other PC isn't there (asleep, off, no network).
pub fn unreachable(o: &Output) -> bool {
    let t = format!("{} {}", o.err, o.out).to_lowercase();
    ["didn't answer", "couldn't connect", "connection", "timed out", "isn't online", "not reachable", "no route"].iter().any(|w| t.contains(w)) && o.code != 0
}

/// A program that only reads, run on the picked PC: its answer, kept; when the PC can't be reached, the kept one.
fn remote_read(cmd: &[String], t: &Target) -> Output {
    let key = cmd.join("\u{1f}");
    let o = blocking_here(&wrap(cmd, false));
    if o.ok {
        STALE.store(0, std::sync::atomic::Ordering::Relaxed);
        with_seen(&t.id, |m| {
            m.insert(key, serde_json::json!({"out": o.out, "at": now_ms()}));
            if m.len() > 600 {
                let k = m.keys().next().cloned().unwrap_or_default();
                m.remove(&k);
            }
            let f = seen_file(&t.id);
            if let Some(d) = f.parent() {
                let _ = std::fs::create_dir_all(d);
            }
            let tmp = f.with_extension("json.tmp");
            if std::fs::write(&tmp, serde_json::to_vec(&Value::Object(m.clone())).unwrap_or_default()).is_ok() {
                let _ = std::fs::rename(tmp, f);
            }
        });
        return o;
    }
    if unreachable(&o) {
        if let Some((out, at)) = with_seen(&t.id, |m| m.get(&key).map(|v| (v["out"].as_str().unwrap_or("").to_string(), v["at"].as_u64().unwrap_or(0)))) {
            let _ = STALE.compare_exchange(0, at.max(1), std::sync::atomic::Ordering::Relaxed, std::sync::atomic::Ordering::Relaxed);
            return Output { ok: true, code: 0, out, err: String::new() };
        }
        STALE.compare_exchange(0, 1, std::sync::atomic::Ordering::Relaxed, std::sync::atomic::Ordering::Relaxed).ok();
    }
    o
}

fn home() -> String {
    std::env::var("HOME").unwrap_or_default()
}

/// One word of a program, with this PC's home folder and Mantel's helpers folder made into @HOME@ and @SHELL@, which
/// the other PC turns into its own (its home, its own copy of Mantel's helpers).
pub fn portable(word: &str, home: &str, shell: &str) -> String {
    let mut w = word.to_string();
    if !shell.is_empty() {
        w = w.replace(shell, "@SHELL@");
    }
    if !home.is_empty() && home != "/" {
        w = w.replace(&format!("{home}/"), "@HOME@/");
        if w == home {
            w = "@HOME@".into();
        }
    }
    w
}

/// Hearth Link's program (the Hearth Store's copy when there is one). Asked with `hearth-part path`, never `hearth-part
/// run`: `run` is for starting the service, and counts a quick non-zero exit as the update not starting. A command
/// on another PC that simply failed (that PC asleep, a program that said no) marked Hearth Link's update as broken
/// twice and put the built-in one back (the owner, Dec 10: "the hearth link update stopped working").
fn link_cmd() -> Vec<String> {
    if let Ok(b) = std::env::var("HEARTH_LINK_BIN") {
        return vec![b];
    }
    let part = std::env::var("HEARTH_PART").unwrap_or_else(|_| "/usr/libexec/hearth/hearth-part".into());
    vec![link_program(&part, "/usr/bin/hearth-link")]
}

/// The Store's Hearth Link when hearth-part picks it, else the built-in one (whatever goes wrong asking).
pub fn link_program(part: &str, builtin: &str) -> String {
    if !std::path::Path::new(part).exists() {
        return builtin.into();
    }
    let out = std::process::Command::new(part).args(["path", "hearth-link", builtin]).stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).output();
    match out {
        Ok(o) if o.status.success() => {
            let p = String::from_utf8_lossy(&o.stdout).trim().to_string();
            if !p.is_empty() && std::path::Path::new(&p).is_file() { p } else { builtin.into() }
        }
        _ => builtin.into(),
    }
}

/// The program to start for `cmd`: itself on this PC, or `hearth-link on <PC> -- cmd` while another PC is picked.
/// `input_env`: the program takes its secret from HEARTH_INPUT (sent along to the other PC that way).
pub fn wrap(cmd: &[String], input_env: bool) -> Vec<String> {
    let Some(t) = target() else { return cmd.to_vec() };
    let (h, sh) = (home(), shell_dir().to_string_lossy().to_string());
    let mut c = link_cmd();
    c.push("on".into());
    c.push(t.id);
    let what = WHAT.with(|w| w.borrow().clone());
    if !what.is_empty() {
        c.push("--what".into());
        c.push(what);
    }
    if input_env {
        c.push("--input-env".into());
    }
    c.push("--secs".into());
    c.push("600".into());
    c.push("--".into());
    c.extend(cmd.iter().map(|w| portable(w, &h, &sh)));
    c
}

/// A Command for `cmd` (see `wrap`): every program an app starts to read or change a setting goes through here.
pub fn command(cmd: &[String], input_env: bool) -> Command {
    let w = wrap(cmd, input_env);
    let mut c = Command::new(&w[0]);
    c.args(&w[1..]);
    c
}

/// A settings file's text: this PC's, or the picked PC's (the same file in its home or system).
pub fn read_text(path: &std::path::Path) -> Option<String> {
    if target().is_none() {
        return std::fs::read_to_string(path).ok();
    }
    let o = blocking(&["cat".to_string(), path.to_string_lossy().to_string()]);
    o.ok.then_some(o.out)
}

/// A settings file as JSON (settings_file::read_json here: its .bak when damaged); Null when it's missing or bad.
pub fn read_json(path: &std::path::Path) -> Value {
    if target().is_none() {
        return crate::settings_file::read_json(path);
    }
    read_text(path).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null)
}

pub fn blocking(cmd: &[String]) -> Output {
    if cmd.is_empty() {
        return Output { ok: false, code: -1, out: String::new(), err: "nothing to run".into() };
    }
    if let Some(t) = target() {
        if WHAT.with(|w| w.borrow().is_empty()) {
            // Not put into words by its page: told from the program. Only one that only reads is kept and answered
            // from what was kept while that PC is asleep. A change used to be kept too, so the same change made again
            // on a PC that had just gone to sleep came back as done (the review of Dec 5, 2026). A change is made
            // with its row's words, so it shows "Saved on …" and the person at a family member's PC is asked by name.
            return match kind_of(cmd) {
                Kind::Read => remote_read(cmd, &t),
                Kind::Change => changing(&row_words(), || {
                    let o = blocking_here(&wrap(cmd, false));
                    note_result(cmd, &o);
                    o
                }),
                Kind::Unknown => {
                    let o = blocking_here(&wrap(cmd, false));
                    if o.ok {
                        STALE.store(0, std::sync::atomic::Ordering::Relaxed);
                    }
                    o
                }
            };
        }
        let o = blocking_here(&wrap(cmd, false));
        note_result(cmd, &o);
        return o;
    }
    match command(cmd, false).stdin(Stdio::null()).output() {
        Ok(o) => Output {
            ok: o.status.success(),
            code: o.status.code().unwrap_or(-1),
            out: String::from_utf8_lossy(&o.stdout).to_string(),
            err: String::from_utf8_lossy(&o.stderr).to_string(),
        },
        Err(e) => Output { ok: false, code: -1, out: String::new(), err: format!("{}: {e}", cmd[0]) },
    }
}

/// Runs `cmd` on its own thread; the future is ready when it ended.
pub fn spawn(cmd: Vec<String>) -> impl Future<Output = Output> + Send + 'static {
    let (tx, rx) = futures::channel::oneshot::channel();
    let _ = std::thread::Builder::new().name("hearth-ui-run".into()).spawn(move || {
        let _ = tx.send(blocking(&cmd));
    });
    async move { rx.await.unwrap_or(Output { ok: false, code: -1, out: String::new(), err: "it stopped".into() }) }
}

/// A program that was started and isn't waited for: collected on its own thread when it ends. Dropping a `Child` doesn't
/// do that, so each one stayed behind as a zombie until the app closed (the owner's laptop, Dec 2026).
pub fn reap(mut child: std::process::Child) {
    let _ = std::thread::Builder::new().name("hearth-ui-reap".into()).stack_size(64 * 1024).spawn(move || {
        let _ = child.wait();
    });
}

/// A program that goes on by itself: in a group of its own, so whoever ends the app that opened it (and what's left in that app's
/// group) doesn't take half of this one along. The Command Center opened as the Store was closed said "failed to start" (Dec 26).
pub fn on_its_own(c: &mut Command) -> &mut Command {
    std::os::unix::process::CommandExt::process_group(c, 0)
}

/// Starts a program and doesn't wait (opening a folder, rebooting).
pub fn detached(cmd: &[&str]) {
    if let Some((p, a)) = cmd.split_first() {
        let _ = on_its_own(Command::new(p).args(a)).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map(reap);
    }
}

/// Opens the on-screen keyboard: Mantel's (Desktop Mode), else Steam's when the app runs in Game Mode's gamescope.
pub fn open_keyboard() {
    detached(&["sh", "-c", "command -v hearth-mantel-ipc >/dev/null 2>&1 && hearth-mantel-ipc call keyboard open && exit 0; quickshell ipc -p /usr/share/nimbus/desktop/shell call keyboard open 2>/dev/null && exit 0; [ -n \"$GAMESCOPE_WAYLAND_DISPLAY\" ] && exec steam steam://open/keyboard"]);
}

/// What's on the clipboard as text, by wl-paste (for when iced's own read comes back empty).
pub fn paste_text() -> impl Future<Output = Option<String>> + Send + 'static {
    let o = spawn(args(&["sh", "-c", "wl-paste --no-newline --type text 2>/dev/null || wl-paste --no-newline 2>/dev/null || xclip -o -selection clipboard 2>/dev/null"]));
    async move { let o = o.await; if o.ok && !o.out.trim().is_empty() { Some(o.out) } else { None } }
}

pub fn args(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

/// Where Mantel's helpers are: $HEARTH_SHELL_DIR, else the Mantel running now (its autostart writes the folder it
/// started, the Hearth Store's copy when there is one, to $XDG_RUNTIME_DIR/hearth-mantel-shell), else the image's shell
/// folder. Red flag 13: the Store's Mantel 1.18.25's hearth-your-desktop knows Firebox, the image's 1.18.0 one doesn't,
/// and Settings asking the image's greyed out Use Firebox on the owner's laptop (Dec 12).
pub fn shell_dir() -> std::path::PathBuf {
    if let Some(d) = std::env::var_os("HEARTH_SHELL_DIR") {
        return std::path::PathBuf::from(d);
    }
    running_shell(std::env::var_os("XDG_RUNTIME_DIR").map(std::path::PathBuf::from)).unwrap_or_else(|| std::path::PathBuf::from("/usr/share/nimbus/desktop/shell"))
}

/// The Mantel shell folder this sign-in runs ($XDG_RUNTIME_DIR/hearth-mantel-shell), only if it's really Mantel's.
pub fn running_shell(run: Option<std::path::PathBuf>) -> Option<std::path::PathBuf> {
    let s = std::fs::read_to_string(run?.join("hearth-mantel-shell")).ok()?;
    let d = std::path::PathBuf::from(s.trim());
    (d.is_absolute() && d.join("shell.qml").is_file() && d.join("hearth-your-desktop").is_file()).then_some(d)
}

pub fn shell_helper(name: &str) -> String {
    shell_dir().join(name).to_string_lossy().to_string()
}

/// Ready after `ms` milliseconds (a short wait before a restart; one sleeping thread).
pub fn after(ms: u64) -> impl Future<Output = ()> + Send + 'static {
    let (tx, rx) = futures::channel::oneshot::channel::<()>();
    let _ = std::thread::Builder::new().name("hearth-ui-wait".into()).stack_size(64 * 1024).spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(ms));
        let _ = tx.send(());
    });
    async move {
        let _ = rx.await;
    }
}

#[cfg(test)]
mod target_tests {
    use super::*;

    #[test]
    fn helpers_come_from_the_mantel_running_now() {
        let t = tempfile::tempdir().unwrap();
        let shell = t.path().join("parts/mantel/1.18.26/shell");
        std::fs::create_dir_all(&shell).unwrap();
        assert_eq!(running_shell(Some(t.path().to_path_buf())), None, "nothing written: the image's");
        std::fs::write(t.path().join("hearth-mantel-shell"), format!("{}\n", shell.display())).unwrap();
        assert_eq!(running_shell(Some(t.path().to_path_buf())), None, "not Mantel's folder");
        std::fs::write(shell.join("shell.qml"), "").unwrap();
        std::fs::write(shell.join("hearth-your-desktop"), "").unwrap();
        assert_eq!(running_shell(Some(t.path().to_path_buf())), Some(shell));
        std::fs::write(t.path().join("hearth-mantel-shell"), "relative/shell").unwrap();
        assert_eq!(running_shell(Some(t.path().to_path_buf())), None);
        assert_eq!(running_shell(None), None);
    }

    #[test]
    fn programs_run_on_the_picked_pc_with_its_own_folders() {
        assert_eq!(portable("/home/chris/.config/nimbus/desktop.json", "/home/chris", "/usr/share/nimbus/desktop/shell"), "@HOME@/.config/nimbus/desktop.json");
        assert_eq!(portable("/usr/share/nimbus/desktop/shell/hearth-vnc", "/home/chris", "/usr/share/nimbus/desktop/shell"), "@SHELL@/hearth-vnc");
        assert_eq!(portable("/home/chris", "/home/chris", ""), "@HOME@");
        assert_eq!(portable("/home/christina/x", "/home/chris", ""), "/home/christina/x", "only the whole folder");
        assert_eq!(portable("on", "/", ""), "on");
        // Not picked: as it was.
        set_target(None);
        let c = args(&["python3", "x"]);
        assert_eq!(wrap(&c, false), c);
        // Picked: through Hearth Link, with what's being changed.
        std::env::set_var("HEARTH_LINK_BIN", "hearth-link");
        set_target(Some(Target { id: "abc".into(), name: "chris-hearth".into() }));
        let w = changing("change Night light", || wrap(&c, true));
        assert_eq!(w[..4], ["hearth-link", "on", "abc", "--what"]);
        assert!(w.contains(&"change Night light".to_string()) && w.contains(&"--input-env".to_string()));
        assert_eq!(&w[w.len() - 3..], &["--", "python3", "x"]);
        assert!(!wrap(&c, false).contains(&"--what".to_string()), "a read says nothing is changed");
        set_target(None);
        // Hearth Link's words when the PC is asleep.
        assert!(unreachable(&Output { ok: false, code: 1, out: String::new(), err: "chris-hearth didn't answer".into() }));
        assert!(!unreachable(&Output { ok: false, code: 1, out: String::new(), err: "permission denied".into() }));
        // One test: the picked PC is shared by the whole app.
        a_change_on_another_pc_is_noted_on_the_row_it_was_made_from();
    }

    #[test]
    fn reading_and_changing_are_told_from_the_program() {
        let k = |x: &[&str]| kind_of(&args(x));
        assert_eq!(k(&["cat", "/home/chris/.config/nimbus/session.conf"]), Kind::Read);
        assert_eq!(k(&["python3", "/usr/share/nimbus/desktop/shell/hearth-vnc", "status"]), Kind::Read);
        assert_eq!(k(&["timeout", "-k", "5", "25", "python3", "/x/hearth-system", "outputs"]), Kind::Read);
        assert_eq!(k(&["python3", "/x/hearth-link-settings", "ai-status"]), Kind::Read);
        assert_eq!(k(&["wpctl", "get-volume", "@DEFAULT_AUDIO_SINK@"]), Kind::Read);
        assert_eq!(k(&["sh", "-c", "grep -h x file | head -1"]), Kind::Read);
        // Changes: never answered from what was kept.
        assert_eq!(k(&["python3", "/x/hearth-vnc", "set", "on", "on"]), Kind::Change);
        assert_eq!(k(&["python3", "/x/hearth_settings_io.py", "merge", "/h/desktop.json", "{}", "--history"]), Kind::Change);
        assert_eq!(k(&["python3", "/x/hearth-home-server", "set", "aiOn", "on"]), Kind::Change);
        assert_eq!(k(&["wpctl", "set-volume", "@DEFAULT_AUDIO_SINK@", "0.50"]), Kind::Change);
        assert_eq!(k(&["nmcli", "radio", "wifi", "off"]), Kind::Change);
        assert_eq!(k(&["pkexec", "/usr/libexec/nimbus/hearth-admin", "hostname", "x"]), Kind::Change);
        assert_eq!(k(&["timeout", "600", "pkexec", "/usr/libexec/nimbus/hearth-admin"]), Kind::Change);
        // In doubt: not known (run as it is, never answered from what was kept).
        assert_eq!(k(&["sh", "-c", "echo 1 > /sys/x"]), Kind::Unknown);
        assert_eq!(k(&["sh", "-c", "id=$(python3 x history 1) && python3 x undo \"$id\""]), Kind::Unknown);
        assert_eq!(k(&["python3", "-c", "print(1)"]), Kind::Unknown);
        assert_eq!(k(&["brightnessctl", "-q", "-c", "backlight", "set", "40%"]), Kind::Unknown);
        assert_eq!(k(&["nimbus", "--send-logs", "x"]), Kind::Unknown);
        assert_eq!(k(&[]), Kind::Unknown);
        // The change Undo puts back is the one history names, in either shape of its answer.
        assert_eq!(newest_change("[{\"id\": 41, \"key\": \"mode\"}]"), Some(41));
        assert_eq!(newest_change("{\"changes\": [{\"id\": 7}]}"), Some(7));
        assert_eq!(newest_change("[]"), None);
        assert_eq!(newest_change("not json"), None);
    }

    fn a_change_on_another_pc_is_noted_on_the_row_it_was_made_from() {
        set_row_source(|| Some("Night light".into()));
        set_target(Some(Target { id: "abc".into(), name: "chris-hearth".into() }));
        let seen = changing("change Night light", || row_note("Night light"));
        assert!(seen.as_ref().map(|n| n.pending) == Some(true), "while it goes: waiting on that row");
        assert!(pending_row().is_none(), "done now");
        let n = row_note("Night light").expect("after: changed on that row");
        assert!(!n.pending && n.ok && n.what == "change Night light");
        assert!(row_note("Sound").is_none(), "only that row");
        clear_row_note();
        assert!(row_note("Night light").is_none());
        set_target(None);
        changing("change Night light", || ());
        assert!(row_note("Night light").is_none(), "on this PC nothing is noted");
    }
}

#[cfg(test)]
mod link_program_tests {
    /// The owner's Dec 10 bug: one-off Hearth Link commands went through `hearth-part run`, which marks the Store's
    /// copy as broken when a command fails quickly. They must ask `hearth-part path` and run the program directly.
    #[test]
    fn one_off_commands_never_go_through_hearth_part_run() {
        let src = include_str!("run.rs");
        let body = src.split("fn link_cmd()").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(!body.contains("\"run\""), "link_cmd must not use hearth-part run");
        let d = std::env::temp_dir().join(format!("hl-part-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let store = d.join("hearth-link");
        std::fs::write(&store, "").unwrap();
        let part = d.join("hearth-part");
        std::fs::write(&part, format!("#!/bin/sh\n[ \"$1\" = path ] && echo {}\n", store.display())).unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&part, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(super::link_program(part.to_str().unwrap(), "/usr/bin/hearth-link"), store.to_string_lossy());
        assert_eq!(super::link_program("/nonexistent/hearth-part", "/usr/bin/hearth-link"), "/usr/bin/hearth-link");
        let _ = std::fs::remove_dir_all(&d);
    }
}

#[cfg(test)]
mod on_its_own_tests {
    #[test]
    fn an_opened_program_isnt_in_this_ones_group() {
        let d = std::env::temp_dir().join(format!("hearth-own-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("group");
        super::detached(&["sh", "-c", "cut -d' ' -f1,5 /proc/$$/stat > \"$0.new\"; mv \"$0.new\" \"$0\"", f.to_str().unwrap()]);
        let said = (0..100).find_map(|_| {
            std::thread::sleep(std::time::Duration::from_millis(50));
            std::fs::read_to_string(&f).ok()
        });
        let _ = std::fs::remove_dir_all(&d);
        let said = said.expect("it ran");
        let (pid, group) = said.trim().split_once(' ').unwrap();
        assert_eq!(pid, group, "it leads a group of its own");
    }
}
