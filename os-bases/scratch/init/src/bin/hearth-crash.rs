//! hearth-crash: the kernel starts this when a program crashes (kernel.core_pattern, devices/sysctl.conf), as root:
//!
//!   hearth-crash PID UID SIGNAL TIME NAME       (what was in the program's memory comes on stdin and isn't kept)
//!
//! It writes one line for the person whose program it was (/var/lib/hearth/crashes/UID.jsonl, only theirs to read, the
//! newest 100), which `journalctl MESSAGE_ID=...` (hearth-ctl) gives to Reliability history as Debian's journal does. When it was an
//! app with an entry in the app menu it says so on their screen, once in five minutes at most for the same app.

use std::io::Write;
use std::os::unix::fs::{chown, DirBuilderExt, OpenOptionsExt};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::{json, Value};

const KEPT: &str = "/var/lib/hearth/crashes";
/// systemd-coredump's own number for "a program crashed", which Reliability history asks for.
const ID: &str = "fc2e22bc6ee647b6b90729ab34a250b1";
const MOST: usize = 100;

fn signal(n: u32) -> String {
    match n {
        3 => "SIGQUIT".into(),
        4 => "SIGILL".into(),
        5 => "SIGTRAP".into(),
        6 => "SIGABRT".into(),
        7 => "SIGBUS".into(),
        8 => "SIGFPE".into(),
        11 => "SIGSEGV".into(),
        31 => "SIGSYS".into(),
        n => format!("signal {n}"),
    }
}

fn base(p: &str) -> &str {
    p.rsplit('/').next().unwrap_or(p)
}

/// The app's name in the menu, when a .desktop entry starts this program: the one whose words are all in how it was started, the
/// longest first (Hearth's tools are one program with an entry each).
fn app_name(entries: &[String], exe: &str, args: &[String]) -> Option<String> {
    let mut best: Option<(usize, String)> = None;
    for e in entries {
        let main = e.split("\n[").next().unwrap_or("");      // (its actions come after)
        let get = |k: &str| main.lines().find_map(|l| l.strip_prefix(k)).map(str::trim);
        if get("NoDisplay=").is_some_and(|v| v.eq_ignore_ascii_case("true")) {
            continue;
        }
        let (Some(name), Some(exec)) = (get("Name="), get("Exec=")) else { continue };
        let mut w = exec.split_whitespace().map(|x| x.trim_matches('"')).filter(|x| !x.starts_with('%'));
        let Some(first) = w.next() else { continue };
        if base(first) != base(exe) && args.first().is_none_or(|a| base(a) != base(first)) {
            continue;
        }
        let rest: Vec<&str> = w.collect();
        if rest.iter().all(|x| args.iter().any(|a| a == x)) && best.as_ref().is_none_or(|b| rest.len() > b.0) {
            best = Some((rest.len(), name.to_string()));
        }
    }
    best.map(|b| b.1)
}

fn record(pid: u32, uid: u32, sig: u32, time: u64, comm: &str, exe: &str) -> Value {
    json!({
        "MESSAGE_ID": ID, "__REALTIME_TIMESTAMP": (time * 1_000_000).to_string(), "PRIORITY": "2", "SYSLOG_IDENTIFIER": "hearth-crash", "_UID": uid.to_string(),
        "COREDUMP_COMM": comm, "COREDUMP_EXE": exe, "COREDUMP_SIGNAL": sig.to_string(), "COREDUMP_SIGNAL_NAME": signal(sig),
        "MESSAGE": format!("Process {pid} ({comm}) of user {uid} crashed."),
    })
}

/// The lines with this one added, and whether the same program crashed less than five minutes before.
fn added(old: &str, new: &Value) -> (String, bool) {
    let mut l: Vec<String> = old.lines().filter(|x| x.starts_with('{')).map(str::to_string).collect();
    let us = |v: &Value| v["__REALTIME_TIMESTAMP"].as_str().and_then(|t| t.parse::<u64>().ok()).unwrap_or(0);
    let again = l.iter().rev().filter_map(|x| serde_json::from_str::<Value>(x).ok()).any(|v| v["COREDUMP_EXE"] == new["COREDUMP_EXE"] && us(new).saturating_sub(us(&v)) < 300_000_000);
    l.push(new.to_string());
    let from = l.len().saturating_sub(MOST);
    (l[from..].join("\n") + "\n", again)
}

fn keep(dir: &Path, uid: u32, gid: u32, new: &Value) -> std::io::Result<bool> {
    std::fs::DirBuilder::new().recursive(true).mode(0o711).create(dir)?;
    let f = dir.join(format!("{uid}.jsonl"));
    let (text, again) = added(&std::fs::read_to_string(&f).unwrap_or_default(), new);
    let tmp = dir.join(format!(".{uid}.{}", std::process::id()));
    let mut o = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&tmp)?;
    o.write_all(text.as_bytes())?;
    chown(&tmp, Some(uid), Some(gid))?;
    std::fs::rename(&tmp, &f)?;
    Ok(again)
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let n = |i: usize| a.get(i).and_then(|x| x.parse::<u64>().ok());
    let (Some(pid), Some(uid), Some(sig), Some(time)) = (n(0), n(1), n(2), n(3)) else {
        eprintln!("usage: hearth-crash PID UID SIGNAL TIME NAME (the kernel starts this)");
        std::process::exit(2);
    };
    let (pid, uid, sig) = (pid as u32, uid as u32, sig as u32);
    let comm = a[4..].join(" ");
    // The program is still there while the kernel is writing to our stdin, which nobody reads.
    let exe = std::fs::read_link(format!("/proc/{pid}/exe")).map(|p| p.to_string_lossy().trim_end_matches(" (deleted)").to_string()).unwrap_or_default();
    let args: Vec<String> = std::fs::read(format!("/proc/{pid}/cmdline")).unwrap_or_default().split(|b| *b == 0).filter(|x| !x.is_empty()).map(|x| String::from_utf8_lossy(x).into_owned()).collect();
    let new = record(pid, uid, sig, time, &comm, &exe);
    println!("{}", new["MESSAGE"].as_str().unwrap_or_default());
    // In the log by the program's own name, with which of Hearth's tools it was, and never its other words.
    let tool = args.iter().position(|a| a == "--app").and_then(|n| args.get(n + 1)).map(|t| format!(" --app {t}")).unwrap_or_default();
    hearth_log::event(hearth_log::Event { pid, uid, ..hearth_log::Event::new(&comm, hearth_log::Level::Crash, &format!("{exe}{tool} crashed")) }.ended(&signal(sig)));
    if uid < 1000 {
        return;
    }
    let me = hearth_init::accounts::lookup(&uid.to_string());
    let gid = me.as_ref().map_or(uid, |m| m.gid);
    let again = keep(Path::new(KEPT), uid, gid, &new).unwrap_or(false);
    let runtime = format!("/run/user/{uid}");
    if again || sig == 3 || !Path::new(&runtime).join("bus").exists() {
        return;
    }
    let mut dirs = vec![PathBuf::from("/usr/share/applications")];
    if let Some(m) = &me {
        dirs.push(Path::new(&m.home).join(".local/share/applications"));
    }
    let entries: Vec<String> = dirs.iter().filter_map(|d| std::fs::read_dir(d).ok()).flatten().flatten().map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "desktop") && p.metadata().is_ok_and(|m| m.is_file() && m.len() < 256 << 10)).filter_map(|p| std::fs::read_to_string(p).ok()).collect();
    let Some(name) = app_name(&entries, &exe, &args) else { return };
    let _ = Command::new("/usr/bin/notify-send")
        .args(["-a", &name, "-i", "dialog-warning", "--", &format!("{name} stopped working"), "It closed by itself. What wasn't saved in it may be lost. You can open it again from the app menu."])
        .env_clear().env("PATH", "/usr/bin:/bin").env("XDG_RUNTIME_DIR", &runtime).env("DBUS_SESSION_BUS_ADDRESS", format!("unix:path={runtime}/bus")).env("LANG", "en_US.UTF-8")
        .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).uid(uid).gid(gid).spawn();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_app_is_called_as_in_the_menu() {
        let e: Vec<String> = [
            "[Desktop Entry]\nName=Text\nExec=hearth-text %F\n[Desktop Action new]\nName=New window\nExec=hearth-text --new",
            "[Desktop Entry]\nName=Logs\nExec=/usr/bin/hearth-tools --app logs",
            "[Desktop Entry]\nName=System Info\nExec=/usr/bin/hearth-tools --app info",
            "[Desktop Entry]\nName=Hidden\nNoDisplay=true\nExec=hearth-pad",
        ].map(String::from).to_vec();
        let args = |s: &str| s.split(' ').map(String::from).collect::<Vec<_>>();
        assert_eq!(app_name(&e, "/usr/bin/hearth-text", &args("hearth-text /home/sam/a.txt")).as_deref(), Some("Text"));
        assert_eq!(app_name(&e, "/bin/hearth-tools", &args("/usr/bin/hearth-tools --app logs")).as_deref(), Some("Logs"));
        assert_eq!(app_name(&e, "/bin/hearth-pad", &args("hearth-pad")), None);
        assert_eq!(app_name(&e, "/usr/bin/quickshell", &args("quickshell -p x")), None);
    }

    #[test]
    fn crashes_are_kept_and_said_once() {
        let a = record(7, 1000, 6, 1_700_000_000, "hearth-text", "/usr/bin/hearth-text");
        let (one, again) = added("", &a);
        assert!(!again && one.contains("SIGABRT") && one.contains("\"1700000000000000\""));
        let (_, again) = added(&one, &record(8, 1000, 11, 1_700_000_030, "hearth-text", "/usr/bin/hearth-text"));
        assert!(again);
        let (_, again) = added(&one, &record(8, 1000, 11, 1_700_000_400, "hearth-text", "/usr/bin/hearth-text"));
        assert!(!again);
        let many = (0..150).fold(String::new(), |t, n| added(&t, &record(n, 1000, 11, 1_700_000_000 + n as u64 * 100, "x", "/x")).0);
        assert_eq!(many.lines().count(), MOST);
    }
}
