//! hearth-people: makes a person's account, for the first start's page and the installer.
//!
//!   hearth-people first            (stdin: {"name": "chris", "full": "Chris", "password": "...", "mode": "auto|start|always"})
//!                                  the first account of this PC, an administrator. Refused once there's one: that's
//!                                  Settings' to do then, with an administrator's password.
//!   hearth-people first --disk DIR the same on a disk being filled: DIR is its data partition's /etc folder
//!   hearth-people add              (stdin: {"name", "full", "password", "admin"}) another one, for Settings (hearth-admin, which has
//!                                  asked for an administrator's password): the same groups and folders as the first, theirs alone
//!   hearth-people list             who has an account (JSON)
//!   hearth-people signin           how signing in goes (JSON)
//!   hearth-people signin-from-mark what Settings' switch says (/etc/nimbus/no-autologin) into signin.json
//!
//! Answers with JSON: {"ok": true, "user": "chris"} or {"error": "why, in plain words"}.

use std::io::Read;
use std::os::fd::{AsFd, AsRawFd};
use std::path::{Path, PathBuf};
use std::process::exit;
use std::time::{Duration, Instant};

use hearth_init::accounts::{self, New, SignIn};
use hearth_init::layout;
use serde_json::{json, Value};

fn answer(v: Value, code: i32) -> ! {
    println!("{v}");
    exit(code)
}

fn own(p: &Path, uid: u32, gid: u32) {
    let _ = std::os::unix::fs::lchown(p, Some(uid), Some(gid));
    if std::fs::symlink_metadata(p).is_ok_and(|m| m.is_dir()) {
        for e in std::fs::read_dir(p).into_iter().flatten().flatten() {
            own(&e.path(), uid, gid);
        }
    }
}

const NOTHING_CAME: &str = "What you typed didn't arrive. Try again.";

/// What was typed: one line on stdin (whoever sends it needn't close it). Nothing there, or half of it, is said as that: it was called
/// "Type a name for the account." with the name typed (Dec 26, 2026, a slow PC).
fn asked() -> Value {
    // (the file itself: std's stdin keeps a buffer that poll knows nothing of)
    let stdin = std::io::stdin().as_fd().try_clone_to_owned().map(std::fs::File::from).ok();
    match stdin.and_then(|f| typed(f, Duration::from_secs(20))) {
        Some(v) => v,
        None => answer(json!({"error": NOTHING_CAME, "lost": true}), 1),
    }
}

fn note(t: &str) {
    let p = if unsafe { libc::geteuid() } == 0 { "/run/hearth/people.log".to_string() } else { std::env::var("XDG_RUNTIME_DIR").unwrap_or("/tmp".into()) + "/people.log" };
    if let Ok(mut f) = std::fs::OpenOptions::new().append(true).create(true).open(p) {
        let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis();
        let _ = std::io::Write::write_all(&mut f, format!("{n} {} {t}\n", std::process::id()).as_bytes());
    }
}
fn typed(mut from: impl Read + AsRawFd, limit: Duration) -> Option<Value> {
    let begun = Instant::now();
    let (mut t, mut b) = (Vec::new(), [0u8; 4096]);
    while !t.contains(&b'\n') && t.len() < 64 << 10 {
        let mut p = libc::pollfd { fd: from.as_raw_fd(), events: libc::POLLIN, revents: 0 };
        let left = limit.saturating_sub(begun.elapsed()).as_millis() as i32;
        let r = unsafe { libc::poll(&mut p, 1, left) };
        note(&format!("poll {r} revents {} errno {} fd0 {:?}", p.revents, std::io::Error::last_os_error(), std::fs::read_link("/proc/self/fd/0")));
        if r < 1 {
            break;
        }
        let got = from.read(&mut b);
        note(&format!("read {got:?}"));
        match got {
            Ok(n) if n > 0 => t.extend_from_slice(&b[..n]),
            _ => break,
        }
    }
    serde_json::from_slice::<Value>(t.split(|c| *c == b'\n').next()?).ok().filter(Value::is_object)
}

/// Another person on a PC that has one: useradd made an account with none of the groups for graphics, sound and printing,
/// none of the folders, and the setting that starts Game Mode (Dec 24, 2026).
fn add(etc: &Path, users: &Path) -> ! {
    let v = asked();
    let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
    let new = New { name: s("name"), full: s("full").trim().to_string(), password: s("password"), admin: v["admin"] == json!(true) };
    let home = users.join(&new.name);
    if new.password.is_empty() {
        answer(json!({"error": "The password is missing."}), 1);
    }
    if accounts::name_problem(&new.name).is_none() && std::fs::symlink_metadata(&home).is_ok() {
        // (somebody's files from before, under another number: never handed to a new person)
        answer(json!({"error": format!("There's already a folder called {} in Users. Pick another name, or move that folder first.", new.name)}), 1);
    }
    let p = match accounts::add(etc, &new) {
        Ok(p) => p,
        Err(e) => answer(json!({"error": e}), 1),
    };
    let _ = std::fs::create_dir_all(&home);
    let _ = std::fs::set_permissions(&home, std::os::unix::fs::PermissionsExt::from_mode(0o700));
    let said = layout::person_folders(&home);
    own(&home, p.uid, p.gid);
    unsafe { libc::sync() };
    answer(json!({"ok": true, "user": p.name, "said": said}), 0)
}

fn first(etc: &Path, users: &Path) -> ! {
    if let Some(p) = accounts::people(etc).first() {
        answer(json!({"error": format!("This PC already has an account ({}).", p.name)}), 1);
    }
    let v = asked();
    let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
    let mut mode = s("mode");
    if !["auto", "start", "always"].contains(&mode.as_str()) {
        mode = "start".into();
    }
    let new = New { name: s("name"), full: s("full").trim().to_string(), password: s("password"), admin: true };
    // (the first page and the installer never send one without a name: then it isn't the person's to put right)
    if new.name.is_empty() {
        answer(json!({"error": NOTHING_CAME, "lost": true}), 1);
    }
    let p = match accounts::add(etc, &new) {
        Ok(p) => p,
        Err(e) => answer(json!({"error": e}), 1),
    };
    let home = users.join(&p.name);
    // The folder made for the stand-in is theirs now.
    let was = users.join(accounts::STAND_IN);
    if was.is_dir() && !home.exists() {
        let _ = std::fs::rename(&was, &home);
    }
    let _ = std::fs::create_dir_all(&home);
    let said = layout::person_folders(&home);
    if mode == "always" {
        layout::lock_on_wake(&home);
    }
    own(&home, p.uid, p.gid);
    let _ = std::fs::set_permissions(&home, std::os::unix::fs::PermissionsExt::from_mode(0o700));
    for d in ["apps", "games"] {
        // Program Files and Games belong to the PC's first person.
        if let Some(d) = users.parent().map(|u| u.join(d)).filter(|d| d.is_dir()) {
            let _ = std::os::unix::fs::chown(&d, Some(p.uid), Some(p.gid));
        }
    }
    if let Err(e) = accounts::set_sign_in(etc, &SignIn { mode, user: p.name.clone() }) {
        // The account is there; the login screen asks, which is the safe way round.
        eprintln!("couldn't keep how signing in goes: {e}");
    }
    unsafe { libc::sync() };
    answer(json!({"ok": true, "user": p.name, "said": said}), 0)
}

/// The first start's page runs as the greeter's account, which may change nothing: hearth-login, which runs as root, has a
/// socket only the greeter can open, and only while this PC has no account.
fn through_login() -> ! {
    use std::io::{BufRead, BufReader, Write};
    let t = asked().to_string();
    let r = std::os::unix::net::UnixStream::connect(accounts::FIRST_SOCKET).and_then(|mut s| {
        s.set_read_timeout(Some(std::time::Duration::from_secs(60)))?;
        s.write_all(format!("{t}\n").as_bytes())?;
        let mut l = String::new();
        BufReader::new(s).read_line(&mut l)?;
        Ok(l)
    });
    match r.ok().and_then(|l| serde_json::from_str::<Value>(&l).ok()) {
        Some(v) => {
            let code = i32::from(v["ok"] != json!(true));
            answer(v, code)
        }
        None => answer(json!({"error": "The account couldn't be made here. Restart the PC and try again."}), 1),
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let etc = Path::new("/etc");
    let w: Vec<&str> = a.iter().map(String::as_str).collect();
    match w.as_slice() {
        ["first"] if unsafe { libc::geteuid() } != 0 => through_login(),
        ["first"] => first(etc, Path::new("/data/home")),
        ["first", "--disk", dir] => {
            // DIR: <data>/system/etc/upper; the people's folders are at <data>/home
            let etc = PathBuf::from(dir);
            let users = etc.ancestors().nth(3).map(|d| d.join("home")).unwrap_or_else(|| "/nowhere".into());
            first(&etc, &users)
        }
        ["add"] if unsafe { libc::geteuid() } == 0 => add(etc, Path::new("/data/home")),
        ["list"] => answer(Value::Array(accounts::people(etc).iter().map(|p| json!({"name": p.name, "full": p.full, "uid": p.uid, "admin": accounts::group("wheel").is_some_and(|w| p.groups.contains(&w))})).collect()), 0),
        ["signin"] => match accounts::sign_in(etc) {
            Some(s) => answer(json!({"mode": s.mode, "user": s.user}), 0),
            None => answer(json!({"mode": "start", "user": ""}), 0),
        },
        ["signin-from-mark"] => {
            let now = accounts::sign_in(etc).unwrap_or(SignIn { mode: "start".into(), user: String::new() });
            let ask = Path::new("/etc/nimbus/no-autologin").exists();
            let mode = match (ask, now.mode.as_str()) {
                (false, _) => "auto".to_string(),
                (true, "auto") => "start".into(),
                (true, m) => m.into(),
            };
            let user = Some(now.user).filter(|u| !u.is_empty()).or_else(|| accounts::people(etc).first().map(|p| p.name.clone())).unwrap_or_default();
            match accounts::set_sign_in(etc, &SignIn { mode: mode.clone(), user }) {
                Ok(()) => answer(json!({"ok": true, "mode": mode}), 0),
                Err(e) => answer(json!({"error": format!("Couldn't keep it: {e}")}), 1),
            }
        }
        _ => {
            eprintln!("usage: hearth-people first [--disk ETC] | add | list | signin | signin-from-mark");
            exit(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::os::unix::net::UnixStream;

    #[test]
    fn what_was_typed_is_one_line_and_nothing_is_not_a_name() {
        let short = Duration::from_millis(200);
        // (sent in two pieces, and not closed after)
        let (mut a, b) = UnixStream::pair().unwrap();
        a.write_all(b"{\"name\": \"sam\", ").unwrap();
        let mut a2 = a.try_clone().unwrap();
        let later = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(50));
            a2.write_all(b"\"password\": \"x\"}\nmore").unwrap();
        });
        assert_eq!(typed(b, Duration::from_secs(5)).unwrap()["name"], "sam");
        later.join().unwrap();
        // Closed without a line's end: that's all of it.
        let (mut a, b) = UnixStream::pair().unwrap();
        a.write_all(b"{\"name\": \"sam\"}").unwrap();
        drop(a);
        assert_eq!(typed(b, short).unwrap()["name"], "sam");
        // Nothing, half of it, and nobody there.
        let (a, b) = UnixStream::pair().unwrap();
        drop(a);
        assert!(typed(b, short).is_none());
        let (mut a, b) = UnixStream::pair().unwrap();
        a.write_all(b"{\"name\": \"sa").unwrap();
        drop(a);
        assert!(typed(b, short).is_none());
        let (_a, b) = UnixStream::pair().unwrap();
        assert!(typed(b, short).is_none());
    }
}
