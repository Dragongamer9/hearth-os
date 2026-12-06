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
        let t = format!("{}\n{}", self.err, self.out);
        t.trim().lines().last().unwrap_or("").trim_start_matches("error: ").to_string()
    }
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
}
static LAST_DONE: std::sync::Mutex<Option<Done>> = std::sync::Mutex::new(None);
thread_local! {
    static UNDO: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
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
        *LAST_DONE.lock().unwrap_or_else(|p| p.into_inner()) = Some(Done { what: what.to_string(), at: now_ms(), ok: why.is_empty(), undo: UNDO.with(|u| u.get()), why });
    }
    WHAT.with(|w| w.borrow_mut().clear());
    r
}

/// A program of a change on the picked PC ended (Settings' runners tell it): kept for "Saved on …".
pub fn note_result(cmd: &[String], o: &Output) {
    if WHAT.with(|w| w.borrow().is_empty()) {
        return;
    }
    if cmd.iter().any(|w| w == "--history") {
        UNDO.with(|u| u.set(true));
    }
    if !o.ok {
        FAILED.with(|x| *x.borrow_mut() = o.why());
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

/// Hearth Link's program (the Hearth Store's copy when there is one: `hearth-part run`).
fn link_cmd() -> Vec<String> {
    if let Ok(b) = std::env::var("HEARTH_LINK_BIN") {
        return vec![b];
    }
    let part = std::env::var("HEARTH_PART").unwrap_or_else(|_| "/usr/libexec/hearth/hearth-part".into());
    if std::path::Path::new(&part).exists() {
        vec![part, "run".into(), "hearth-link".into(), "/usr/bin/hearth-link".into()]
    } else {
        vec!["/usr/bin/hearth-link".into()]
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
            return remote_read(cmd, &t);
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

/// Starts a program and doesn't wait (opening a folder, rebooting).
pub fn detached(cmd: &[&str]) {
    if let Some((p, a)) = cmd.split_first() {
        let _ = Command::new(p).args(a).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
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

/// Where Mantel's helpers are: $HEARTH_SHELL_DIR, else the image's shell folder.
pub fn shell_dir() -> std::path::PathBuf {
    std::env::var_os("HEARTH_SHELL_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from("/usr/share/nimbus/desktop/shell"))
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
