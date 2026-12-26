//! The side panel's work (docs/mockups: mantel-rise and android-style, board 9; Mantel draws it: SidePanel.qml and Side*.qml).
//! `hearth-layout side VERB …`; what you wrote comes on standard input as JSON, never on a command line. One JSON line out
//! (the ones that go on for a while: one line each time something changed). Nothing here stays running by itself: what goes
//! on for a while ends when its standard input closes, so closing the panel (or Mantel stopping) ends it.
//!
//!   ready                      what this PC has: the AI engine, hearing, voices, reading text off the screen
//!   ithil-state                is Ithil running, here or on one of your devices ([`ithil`])
//!   ithil-talk {text}          · ithil-task {goal} · ithil-task-state {id}
//!   drive                      what's filling this drive ([`drive`])
//!   devices                    your PCs Hearth Link reaches now
//!   move {paths, to}           files to one of them; each goes away here only once it's checked over there
//!   quiet-song                 a quiet one from your Music folder
//!   translate {text, from, to} by the AI engine on this PC ([`talk`])
//!   hear LANG                  listens until "stop" on standard input ([`voice`]) · say {text, lang}
//!   phone-tools · phone-get · phone-pair {address, code} · phone-connect {address} · phone-done      ([`phone`])
//!   phone-screen SERIAL · phone-sound SERIAL · phone-mic SERIAL · phone-big SERIAL TITLE

pub mod drive;
pub mod http;
pub mod ithil;
pub mod phone;
pub mod talk;
pub mod voice;

use serde_json::{json, Value};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};

pub fn run(args: &[String]) -> i32 {
    let arg = |i: usize| args.get(i).cloned().unwrap_or_default();
    let v = match arg(0).as_str() {
        "ready" => talk::ready(),
        "ithil-state" => ithil::state(),
        "ithil-talk" => ithil::talk(&input()),
        "ithil-task" => ithil::task(&input()),
        "ithil-task-state" => ithil::task_state(&input()),
        "drive" => drive::look(),
        "devices" => json!({ "ok": true, "devices": ithil::peers().into_iter().map(|p| p.name).collect::<Vec<_>>() }),
        "move" => drive::send(&input()),
        "quiet-song" => drive::quiet_song(),
        "translate" => talk::translate(&input()),
        "hear" => voice::hear(&arg(1)),
        "say" => voice::say(&input()),
        "phone-tools" => phone::tools(),
        "phone-get" => phone::get(),
        "phone-pair" => phone::pair(&input()),
        "phone-connect" => phone::connect(&input()),
        "phone-done" => phone::done(),
        "phone-screen" => phone::screen(&arg(1)),
        "phone-sound" => phone::sound(&arg(1), false),
        "phone-mic" => phone::sound(&arg(1), true),
        "phone-big" => phone::big(&arg(1), &arg(2)),
        _ => {
            eprintln!("hearth-layout side ready | ithil-state | ithil-talk | drive | move | translate | hear | say | phone-tools …");
            return 2;
        }
    };
    line(&v);
    i32::from(v["ok"] == false)
}

/// One line out, at once (nobody reading any more isn't an error).
pub fn line(v: &Value) {
    let mut o = std::io::stdout().lock();
    let _ = writeln!(o, "{v}");
    let _ = o.flush();
}
pub fn no(why: impl Into<String>) -> Value {
    json!({ "ok": false, "error": why.into() })
}
fn input() -> Value {
    let mut t = String::new();
    let _ = std::io::stdin().take(1 << 20).read_to_string(&mut t);
    serde_json::from_str(&t).unwrap_or(Value::Null)
}
pub fn text(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or("").trim().to_string()
}

/// Mantel's own folder (its helpers): the Store's copy when that's the one running.
pub fn shell_dir() -> PathBuf {
    std::env::var_os("HEARTH_SHELL_DIR").map(PathBuf::from).unwrap_or_else(|| {
        std::env::var_os("NIMBUS_SHARE").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/usr/share/nimbus")).join("desktop/shell")
    })
}
pub fn data_dir() -> PathBuf {
    std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| crate::paths::home().join(".local/share"))
}
/// This session's own folder in memory, only yours (0700).
pub fn run_dir() -> PathBuf {
    use std::os::unix::fs::DirBuilderExt;
    let base = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(format!("/run/user/{}", unsafe { libc::getuid() })));
    let d = base.join("hearth-side");
    let _ = std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&d);
    d
}
pub fn which(name: &str) -> Option<PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).map(|d| d.join(name)).find(|p| runs(p))
}
pub fn runs(p: &std::path::Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(p).map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0).unwrap_or(false)
}
/// A program that ends when this one does, however this one ends.
pub fn tied(p: impl AsRef<std::ffi::OsStr>) -> Command {
    use std::os::unix::process::CommandExt;
    let mut c = Command::new(p);
    c.stdin(Stdio::null());
    unsafe {
        c.pre_exec(|| {
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
            Ok(())
        });
    }
    c
}
/// Its output as text, "" when it can't be run or says no.
pub fn output(c: &mut Command) -> Option<String> {
    c.stderr(Stdio::null()).output().ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
}
/// Another program's file, only read (never repaired or locked: it isn't ours).
pub fn json_file(p: &std::path::Path) -> Value {
    std::fs::read_to_string(p).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null)
}
/// The last line that is JSON.
pub fn last_json(t: &str) -> Value {
    t.lines().rev().find_map(|l| serde_json::from_str(l.trim()).ok()).unwrap_or(Value::Null)
}
