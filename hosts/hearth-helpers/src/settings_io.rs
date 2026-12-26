//! hearth_settings_io in Rust: the one safe way Hearth reads and writes a settings file (docs/SETTINGS-PERSISTENCE.md),
//! with the same rules, file names, lock and words as hearth_settings_io.py and hearth-core's settings_file.rs, so all
//! three can share a file at the same moment:
//!   * atomic: a temporary file beside it, fsync, rename, fsync of the folder; never half a file;
//!   * FILE.bak is the last good version;
//!   * a damaged file is put back from FILE.bak, or kept as FILE.broken-<time>; defaults are never saved over it;
//!   * merge on write, under `.FILE.lock` (flock): two programs changing different keys both keep theirs.
//! Its own JSON (py/json.rs) and not settings_file.rs's serde_json, which sorts the keys and calls a file with a NaN
//! that Python wrote damaged.
//!
//! One thing is stricter than the Python: a file that is there but can't be read (a drive error, permissions) is never
//! replaced. The error is said and nothing is written.
use crate::obj;
use crate::py::{self, json, json::J, path, run};
use std::io::{Error, ErrorKind, Read, Result, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};

pub const USAGE: &str = "usage: hearth_settings_io.py get FILE | merge FILE JSON [--history] | repair FILE | conf-set FILE KEY VALUE | conf-strip FILE KEY REGEX | write FILE < TEXT | notice ID TEXT | history [N] | undo ID";

pub fn sha1(b: &[u8]) -> String { sha1_smol::Sha1::from(b).digest().to_string() }

pub fn state_dir() -> String {
    path::join(&py::env("XDG_STATE_HOME").unwrap_or_else(|| path::joins(&path::expanduser("~"), &[".local", "state"])), "nimbus")
}
/// A line in ~/.local/state/nimbus/settings-events.log (Send logs includes it), and the journal.
pub fn log_event(text: &str) {
    let mut e = std::io::stderr();
    let _ = e.write_all(&py::to_bytes(&format!("hearth-settings: {text}\n")));
    let d = state_dir();
    let _ = std::fs::create_dir_all(py::p(&d));
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(py::p(&path::join(&d, "settings-events.log"))) {
        let _ = f.write_all(&py::to_bytes(&format!("{} {text}\n", py::strftime("%Y-%m-%d %H:%M:%S"))));
    }
}
/// Tells the person once per id: a notification when one can be shown, always the events log.
pub fn notice(id: &str, text: &str) -> bool {
    let d = path::join(&state_dir(), "settings-notified");
    let mark = path::join(&d, &sha1(&py::to_bytes(id))[..16]);
    if path::exists(&mark) { return false; }
    log_event(&format!("notice: {text}"));
    let _ = std::fs::create_dir_all(py::p(&d));
    let _ = std::fs::write(py::p(&mark), py::to_bytes(&format!("{text}\n")));
    if run::has("notify-send") && (py::env("DBUS_SESSION_BUS_ADDRESS").is_some() || py::env("XDG_RUNTIME_DIR").is_some()) {
        let mut c = run::command(&["notify-send", "-a", "Hearth", "Hearth settings", text]);
        c.stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
        // Collected when it ends, so a program that runs all day leaves no zombies.
        if let Ok(mut ch) = c.spawn() { std::thread::spawn(move || ch.wait()); }
    }
    true
}

fn folder(p: &str) -> String { path::dirname(&path::abspath(p)).to_string() }
fn beside(p: &str, name: &str) -> String { path::join(&folder(p), name) }

/// An exclusive lock on `.NAME.lock` beside the file until dropped, shared with the Python and hearth-core writers.
pub struct Lock(#[allow(dead_code)] std::fs::File);
pub fn lock(p: &str) -> Result<Lock> {
    std::fs::create_dir_all(py::p(&folder(p)))?;
    let f = std::fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).mode(0o600)
        .open(py::p(&beside(p, &format!(".{}.lock", path::basename(p)))))?;
    loop {
        // SAFETY: flock on a file we hold open; let go when it's closed.
        if unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX) } == 0 { return Ok(Lock(f)); }
        let e = Error::last_os_error();
        if e.kind() != ErrorKind::Interrupted { return Err(e); }
    }
}

/// All of `data` or nothing: on the drive before it takes the old file's place.
pub fn atomic(p: &str, data: &[u8], mode: Option<u32>) -> Result<()> {
    static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let d = folder(p);
    std::fs::create_dir_all(py::p(&d))?;
    let (mut f, tmp) = loop {
        let n = SEQ.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let t = beside(p, &format!(".{}.{}-{n}.tmp", path::basename(p), std::process::id()));
        match std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(py::p(&t)) {
            Ok(f) => break (f, t),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,       // left by a stopped program that had our number
            Err(e) => return Err(e),
        }
    };
    let r = (|| {
        f.write_all(data)?;
        f.sync_all()?;
        let m = mode.or_else(|| path::stat(p).ok().map(|m| m.mode() & 0o7777)).unwrap_or(0o644);
        std::fs::set_permissions(py::p(&tmp), std::fs::Permissions::from_mode(m))?;
        std::fs::rename(py::p(&tmp), py::p(p))
    })();
    if r.is_err() { let _ = std::fs::remove_file(py::p(&tmp)); }
    path::sync_dir(&d);
    r
}

pub fn valid_json(b: &[u8]) -> bool { json::loads_bytes(b).is_some_and(|v| v.is_obj()) }
pub fn blank(b: &[u8]) -> bool { b.iter().all(|c| c.is_ascii_whitespace() || *c == 0x0b) }
pub fn not_empty(b: &[u8]) -> bool { !blank(b) }
fn valid_text(b: &[u8]) -> bool { std::str::from_utf8(b).is_ok() && !blank(b) }

/// The file's bytes; None when there's no such file. Any other trouble is an error, never "empty".
fn read(p: &str) -> Result<Option<Vec<u8>>> {
    match std::fs::read(py::p(p)) { Ok(b) => Ok(Some(b)), Err(e) if e.kind() == ErrorKind::NotFound => Ok(None), Err(e) => Err(e) }
}
/// Atomic write with FILE.bak (the current file goes there first when it's good). False: it was the same already.
pub fn write_bytes(p: &str, data: &[u8], valid: fn(&[u8]) -> bool) -> Result<bool> {
    let cur = read(p)?;
    if cur.as_deref() == Some(data) { return Ok(false); }
    if let Some(c) = cur.filter(|c| valid(c)) { atomic(&format!("{p}.bak"), &c, Some(0o600))?; }
    atomic(p, data, None)?;
    Ok(true)
}
pub fn write_text(p: &str, t: &str) -> Result<bool> { write_bytes(p, &py::to_bytes(t), valid_text) }
/// `indent` None: on one line (as Hearth Files keeps files.json).
pub fn write_json(p: &str, v: &J, indent: Option<usize>) -> Result<bool> { write_bytes(p, (v.text(indent) + "\n").as_bytes(), valid_json) }

/// The object in the file. Missing or unreadable: {}. Damaged: put back from .bak, or kept aside. Never writes defaults.
pub fn load(p: &str) -> J {
    match read(p) {
        Ok(None) => obj! {},
        Err(e) => { log_event(&format!("could not read {p}: {e} (nothing changed)")); obj! {} }
        Ok(Some(raw)) => match json::loads_bytes(&raw) {
            Some(v @ J::Obj(_)) => v,
            _ => match lock(p) { Ok(_l) => repair(p, raw), Err(_) => obj! {} },
        },
    }
}
/// With the lock held: a damaged file put right.
fn repair(p: &str, raw: Vec<u8>) -> J {
    let raw = std::fs::read(py::p(p)).unwrap_or(raw);          // someone may have fixed it meanwhile
    if let Some(v @ J::Obj(_)) = json::loads_bytes(&raw) { return v; }
    let name = path::basename(p);
    let keep = || { let d = format!("{p}.broken-{}", py::strftime("%Y%m%d-%H%M%S")); let _ = atomic(&d, &raw, Some(0o600)); d };
    if let Some((bak, v)) = std::fs::read(py::p(&format!("{p}.bak"))).ok().and_then(|b| json::loads_bytes(&b).filter(J::is_obj).map(|v| (b, v))) {
        let kept = not_empty(&raw).then(keep);
        if let Err(e) = atomic(p, &bak, None) { log_event(&format!("could not put {p} back: {e}")); return v; }
        notice(&format!("restored:{p}:{}", sha1(&raw)), &format!("Your {name} settings were damaged (probably a power cut) and have been put back from the last good copy."));
        log_event(&format!("restored {p} from {name}.bak{}", kept.map(|k| format!(" (damaged copy kept as {k})")).unwrap_or_default()));
        return v;
    }
    let kept = keep();
    notice(&format!("broken:{p}:{}", sha1(&raw)), &format!("Your {name} settings couldn't be read and there was no good copy to put back. The file is kept as {}; Hearth uses its defaults until you change something.", path::basename(&kept)));
    obj! {}
}
/// Reads the latest file under the lock, lets `change` change it, and writes it when it did.
pub fn update<T>(p: &str, indent: Option<usize>, change: impl FnOnce(&mut J) -> T) -> Result<(J, T)> {
    let _l = lock(p)?;
    let raw = read(p)?;
    let new = raw.is_none();
    let mut v = match raw { None => obj! {}, Some(b) => match json::loads_bytes(&b) { Some(v @ J::Obj(_)) => v, _ => repair(p, b) } };
    let before = v.clone();
    let r = change(&mut v);
    if new || v != before { write_json(p, &v, indent)?; }
    Ok((v, r))
}
/// Sets these top-level keys (null removes one); the rest stays as it is on the drive. With `who`, what really changed
/// goes into the change history (Settings › Home › Changed lately).
pub fn merge(p: &str, changes: &J, who: Option<&str>) -> Result<J> {
    let (v, seen) = update(p, Some(2), |d| {
        let mut seen = Vec::new();
        for (k, v) in changes.items() {
            let old = d.get(k).clone();
            if v.is_null() { d.pop(k); } else { d.set(k, v.clone()); }
            if who.is_some() && old != *v { seen.push((k.clone(), old, v.clone())); }
        }
        seen
    })?;
    if let (Some(who), false) = (who, seen.is_empty()) { history_add(p, &seen, who); }
    Ok(v)
}

const HISTORY_MAX: usize = 200;
fn history_path() -> String { path::join(&state_dir(), "settings-history.json") }
pub fn history_read() -> Vec<J> { load(&history_path()).get("changes").arr().iter().filter(|c| c.is_obj()).cloned().collect() }
fn history_add(p: &str, seen: &[(String, J, J)], who: &str) {
    let r = update(&history_path(), Some(2), |d| {
        let mut items = d.get("changes").arr().to_vec();
        let mut n = d.get("next").i().filter(|n| *n != 0).unwrap_or(1);
        for (k, old, new) in seen {
            items.push(obj! {"id" => n, "file" => p, "key" => k, "from" => old.clone(), "to" => new.clone(), "who" => who, "at" => py::now() as i64});
            n += 1;
        }
        let from = items.len().saturating_sub(HISTORY_MAX);
        d.set("changes", J::Arr(items.split_off(from)));
        d.set("next", n);
    });
    if let Err(e) = r { log_event(&format!("change history not written: {e}")); }
}
/// Puts one change back: "ok", "gone", or "changed" (changed again since: that newer choice stays).
fn undo(id: i64) -> Result<&'static str> {
    let Some(c) = history_read().into_iter().find(|c| c.get("id").i() == Some(id)) else { return Ok("gone") };
    let (f, k) = (c.get("file").s(), c.get("key").s());
    if load(f).get(k) != c.get("to") { return Ok("changed"); }
    merge(f, &J::Obj(vec![(k.to_string(), c.get("from").clone())]), Some("you"))?;
    Ok("ok")
}

/// Is this line KEY=…, with or without `export`?
fn conf_line(l: &str, key: &str) -> bool {
    let l = l.trim_start_matches([' ', '\t']);
    let bare = match l.strip_prefix("export") { Some(r) if r.starts_with([' ', '\t']) => r.trim_start_matches([' ', '\t']), _ => l };
    [l, bare].iter().any(|l| l.strip_prefix(key).is_some_and(|r| r.starts_with('=')))
}
/// KEY=VALUE: the last KEY= line replaced (the shell takes the last), or added at the end.
pub fn conf_set(text: &str, key: &str, value: &str) -> String {
    let line = format!("{key}={value}");
    let mut lines: Vec<&str> = text.strip_suffix('\n').unwrap_or(text).split('\n').collect();
    if text.is_empty() { lines.clear(); }
    match lines.iter().rposition(|l| conf_line(l, key)) { Some(i) => lines[i] = &line, None => lines.push(&line) }
    lines.join("\n") + "\n"
}
/// What the pattern matches taken out of KEY's lines only (its group 1 stays).
pub fn conf_strip(text: &str, key: &str, rx: &regex::Regex) -> String {
    text.split_inclusive('\n').map(|l| if conf_line(l, key) { rx.replace_all(l, |c: &regex::Captures| c.get(1).map(|m| m.as_str().to_string()).unwrap_or_default()).into_owned() } else { l.to_string() }).collect()
}
pub fn update_text(p: &str, change: impl FnOnce(&str) -> String) -> Result<String> {
    let _l = lock(p)?;
    let text = read(p)?.map(|b| py::from_bytes(&b).replace("\r\n", "\n").replace('\r', "\n")).unwrap_or_default();
    let new = change(&text);
    if new != text { write_text(p, &new)?; }
    Ok(new)
}

/// The command line (SettingsWriter.qml, nimbus-session and shell scripts use it).
pub fn main(a: &[String]) -> i32 {
    let a = py::args(a);
    let a: Vec<&str> = a.iter().map(String::as_str).collect();
    let err = |t: &str| { let _ = std::io::stderr().write_all(&py::to_bytes(&format!("{t}\n"))); };
    let done = |r: Result<()>| match r { Ok(()) => 0, Err(e) => { err(&format!("error: {e}")); 1 } };
    let changes = |t: &str| match json::loads(t) { Some(v @ J::Obj(_)) => Ok(v), Some(_) => { err("error: merge takes a JSON object"); Err(2) } None => { err("error: that isn't JSON"); Err(1) } };
    match a[..] {
        ["get", f, ..] => { py::say(&load(f).text(None)); 0 }
        ["merge", f, c] => match changes(c) { Ok(v) => done(merge(f, &v, None).map(drop)), Err(n) => n },
        ["merge", f, c, "--history"] => match changes(c) { Ok(v) => done(merge(f, &v, Some(&py::env("HEARTH_CHANGED_BY").unwrap_or_else(|| "you".into()))).map(drop)), Err(n) => n },
        ["history"] | ["history", _] => {
            let Ok(n) = a.get(1).unwrap_or(&"50").trim().parse::<i64>() else { err("error: history takes a number"); return 1 };
            py::say(&J::Arr(history_read().into_iter().rev().take(n.max(0) as usize).collect()).text(None));
            0
        }
        ["undo", id] => {
            let Ok(id) = id.trim().parse() else { err("error: undo takes a number"); return 1 };
            match undo(id) { Ok(r) => { py::say(r); (r != "ok") as i32 } Err(e) => { err(&format!("error: {e}")); 1 } }
        }
        ["repair", f] => { if path::exists(f) { load(f); py::say("ok"); } else { py::say("missing"); } 0 }
        ["conf-set", f, k, v] => done(update_text(f, |t| conf_set(t, k, v)).map(drop)),
        ["conf-strip", f, k, rx] => {
            let Ok(rx) = regex::Regex::new(rx) else { err("error: that pattern can't be used"); return 1 };
            if path::exists(f) { done(update_text(f, |t| conf_strip(t, k, &rx)).map(drop)) } else { 0 }
        }
        ["write", f] => {
            let mut b = Vec::new();
            // Read to its end before anything is touched: a writer that dies halfway changes nothing.
            if let Err(e) = std::io::stdin().read_to_end(&mut b) { err(&format!("error: {e}")); return 1; }
            done(lock(f).and_then(|_l| write_bytes(f, &b, not_empty)).map(drop))
        }
        ["notice", id, t] => { notice(id, t); 0 }
        _ => { err(USAGE); 2 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp() -> (tempfile::TempDir, String) { let d = tempfile::tempdir().unwrap(); let f = path::join(&py::from_os(d.path().as_os_str()), "desktop.json"); (d, f) }
    fn text(f: &str) -> String { std::fs::read_to_string(f).unwrap() }

    #[test]
    fn a_change_keeps_the_rest_in_order_and_the_last_good_copy() {
        let (_d, f) = tmp();
        std::fs::write(&f, "{\"z\": 1.0, \"a\": NaN, \"big\": 123456789012345678901234567890}").unwrap();
        merge(&f, &json::loads(r#"{"new": "é", "z": null}"#).unwrap(), None).unwrap();
        assert_eq!(text(&f), "{\n  \"a\": NaN,\n  \"big\": 123456789012345678901234567890,\n  \"new\": \"é\"\n}\n");
        assert_eq!(text(&format!("{f}.bak")), "{\"z\": 1.0, \"a\": NaN, \"big\": 123456789012345678901234567890}");
        assert_eq!(path::stat(&format!("{f}.bak")).unwrap().mode() & 0o777, 0o600);
    }

    #[test]
    fn a_file_that_cant_be_read_is_never_replaced() {
        let (_d, f) = tmp();
        std::fs::create_dir(&f).unwrap();           // reading it fails, and not because it isn't there
        assert!(update(&f, None, |d| d.set("a", 1)).is_err());
        assert!(update_text(&f, |t| conf_set(t, "A", "1")).is_err());
        assert!(path::realdir(&f) && !path::lexists(&format!("{f}.bak")));
    }

    #[test]
    fn a_full_drive_leaves_the_old_file_whole() {
        let (_d, f) = tmp();
        write_json(&f, &obj! {"a" => 1}, None).unwrap();
        // The biggest file this thread's process may write is made small: the write fails halfway, as on a full drive.
        // (In a child, so other tests aren't touched.)
        let code = unsafe {
            match libc::fork() {
                0 => {
                    libc::signal(libc::SIGXFSZ, libc::SIG_IGN);
                    let l = libc::rlimit { rlim_cur: 512, rlim_max: 512 };
                    libc::setrlimit(libc::RLIMIT_FSIZE, &l);
                    let bad = atomic(&f, &vec![b'x'; 100_000], None).is_err();
                    libc::_exit(if bad { 7 } else { 1 })
                }
                pid => { let mut s = 0; libc::waitpid(pid, &mut s, 0); libc::WEXITSTATUS(s) }
            }
        };
        assert_eq!(code, 7);
        assert_eq!(text(&f), "{\"a\": 1}\n");
        assert_eq!(path::listdir(path::dirname(&f)).unwrap().iter().filter(|n| n.ends_with(".tmp")).count(), 0);
    }

    #[test]
    fn conf_lines() {
        assert_eq!(conf_set("# a\nexport X=1\nX=2\nXY=3", "X", "9"), "# a\nexport X=1\nX=9\nXY=3\n");
        assert_eq!(conf_set("", "X", "9"), "X=9\n");
        let rx = regex::Regex::new("(^|[ \"])--mode=\\S+").unwrap();
        assert_eq!(conf_strip("A=\"--mode=x b\"\nB=--mode=x\n", "A", &rx), "A=\" b\"\nB=--mode=x\n");
    }
}
