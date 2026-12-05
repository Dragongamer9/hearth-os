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

/// Runs `f` with `what` as the change being made (programs started on this thread inside it carry it).
pub fn changing<R>(what: &str, f: impl FnOnce() -> R) -> R {
    WHAT.with(|w| *w.borrow_mut() = what.to_string());
    let r = f();
    WHAT.with(|w| w.borrow_mut().clear());
    r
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
    }
}
