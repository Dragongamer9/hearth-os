//! Store › Session › "Session updates at sign-in", read live (red flag 18): which session THIS sign-in really runs (the
//! Store's or the one built into Hearth OS, from the running nimbus-session's own command line), why the sign-in helper
//! chose the built-in one when it did ($XDG_RUNTIME_DIR/hearth-signin-now, written by hearth-signin-start at every
//! sign-in), what the login screen (SDDM) starts at the next sign-in (its settings read the way SDDM reads them, and
//! that entry's command), and whether the installed sign-in helper is older than the Session update's.
//!
//! The owner's NVIDIA PC (Dec 20, 2026): after Set up sign-in the card said sign-in was set up, while every sign-in in
//! his log was still the built-in session ("desktop mode: Hearth Classic", no Firebox), and nothing said why.

use std::path::{Path, PathBuf};

/// The sign-in helper Set up sign-in installs (hearth-signin-setup.py's STARTER).
pub const STARTER: &str = "/usr/local/libexec/hearth/hearth-signin-start";
const FIT: &str = "/usr/libexec/hearth-signin-bootstrap/hearth-machine-fit";
/// The crash guard the helper keeps (blocked: the built-in session until the Store has another Session or you retry).
pub fn guard_file() -> Option<PathBuf> {
    let state = std::env::var_os("XDG_STATE_HOME").map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state")))?;
    Some(state.join("hearth/signin-crash"))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Now {
    /// The Store's Session (its version, from its folder name).
    Store(String),
    /// The session built into Hearth OS.
    BuiltIn,
    /// No Hearth session found running as you (or /proc couldn't be read).
    Unknown,
}

/// What a nimbus-session process's command line says it is: the Store's copy lives in
/// ~/.local/share/hearth/parts/hearth-session/<version>/nimbus-session; the built-in one is /usr/bin/nimbus-session.
pub fn kind_of(args: &[String]) -> Option<Now> {
    for a in args.iter().take(3) {
        if let Some(i) = a.find("/parts/hearth-session/") {
            let rest = &a[i + "/parts/hearth-session/".len()..];
            let v = rest.split('/').next().unwrap_or("").to_string();
            return Some(Now::Store(v));
        }
    }
    for a in args.iter().take(3) {
        if a.ends_with("/nimbus-session") {
            return Some(Now::BuiltIn);
        }
    }
    None
}

/// The session this sign-in runs, from /proc (your processes named nimbus-session). The Store's wins when both show
/// (the built-in one hands over to it on newer images, and is gone after that).
pub fn now() -> Now {
    now_in(Path::new("/proc"), uid())
}

fn uid() -> u32 {
    std::fs::metadata("/proc/self").map(|m| std::os::unix::fs::MetadataExt::uid(&m)).unwrap_or(u32::MAX)
}

pub fn now_in(proc_dir: &Path, me: u32) -> Now {
    let Ok(rd) = std::fs::read_dir(proc_dir) else { return Now::Unknown };
    let mut found = Now::Unknown;
    for ent in rd.flatten() {
        let name = ent.file_name();
        if !name.to_string_lossy().bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        let d = ent.path();
        let mine = std::fs::metadata(&d).map(|m| std::os::unix::fs::MetadataExt::uid(&m) == me).unwrap_or(false);
        if !mine || std::fs::read_to_string(d.join("comm")).map(|c| c.trim() != "nimbus-session").unwrap_or(true) {
            continue;
        }
        let Ok(raw) = std::fs::read(d.join("cmdline")) else { continue };
        let args: Vec<String> = raw.split(|b| *b == 0).filter(|s| !s.is_empty()).map(|s| String::from_utf8_lossy(s).into_owned()).collect();
        match kind_of(&args) {
            Some(Now::Store(v)) => return Now::Store(v),
            Some(Now::BuiltIn) => found = Now::BuiltIn,
            _ => {}
        }
    }
    found
}

/// Why the sign-in helper used the built-in session this sign-in (its note, "builtin <why>"), if it did.
pub fn helper_note() -> Option<String> {
    let run = std::env::var_os("XDG_RUNTIME_DIR")?;
    note_from(&std::fs::read_to_string(PathBuf::from(run).join("hearth-signin-now")).ok()?)
}

pub fn note_from(text: &str) -> Option<String> {
    let line = text.lines().next()?.trim();
    line.strip_prefix("builtin ").map(|w| w.trim().to_string()).filter(|w| !w.is_empty())
}

/// The crash guard blocks the Store's Session ("blocked …").
pub fn blocked() -> bool {
    guard_file().and_then(|p| std::fs::read_to_string(p).ok()).is_some_and(|t| t.starts_with("blocked"))
}

/// Lets the next sign-in try the Store's Session again (the guard is yours, in your home folder; no password).
pub fn retry() -> Result<(), String> {
    let Some(p) = guard_file() else { return Err("Hearth couldn't find your home folder.".into()) };
    match std::fs::remove_file(&p) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(_) => Err("Hearth couldn't clear the sign-in's crash guard. Try again.".into()),
    }
}

/// SDDM's [Autologin] Session as SDDM reads it: /usr/lib/sddm/sddm.conf.d, then /etc/sddm.conf.d (each in name order,
/// a later file wins), then /etc/sddm.conf over all of them. `files` are (name, text) in that order.
pub fn autologin_session(files: &[(String, String)]) -> Option<String> {
    let mut session = None;
    for (_, text) in files {
        let mut section = String::new();
        for line in text.lines() {
            let l = line.trim();
            if l.starts_with('[') && l.ends_with(']') {
                section = l[1..l.len() - 1].to_string();
            } else if section == "Autologin" && !l.starts_with('#') && !l.starts_with(';') {
                if let Some((k, v)) = l.split_once('=') {
                    if k.trim() == "Session" {
                        session = Some(v.trim().to_string());
                    }
                }
            }
        }
    }
    session.filter(|s| !s.is_empty())
}

fn sddm_files(root: &Path) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for dir in ["usr/lib/sddm/sddm.conf.d", "etc/sddm.conf.d"] {
        let mut names: Vec<PathBuf> = std::fs::read_dir(root.join(dir)).map(|rd| rd.flatten().map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "conf")).collect()).unwrap_or_default();
        names.sort();
        for p in names {
            if let Ok(t) = std::fs::read_to_string(&p) {
                out.push((p.to_string_lossy().into_owned(), t));
            }
        }
    }
    if let Ok(t) = std::fs::read_to_string(root.join("etc/sddm.conf")) {
        out.push(("/etc/sddm.conf".into(), t));
    }
    out
}

/// The Exec line of a login entry, looked up where SDDM looks for Wayland ones.
fn entry_exec(root: &Path, session: &str) -> Option<String> {
    let name = if session.ends_with(".desktop") { session.to_string() } else { format!("{session}.desktop") };
    for dir in ["usr/local/share/wayland-sessions", "usr/share/wayland-sessions"] {
        if let Ok(t) = std::fs::read_to_string(root.join(dir).join(&name)) {
            return t.lines().find_map(|l| l.strip_prefix("Exec=")).map(|s| s.trim().to_string());
        }
    }
    None
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Next {
    /// The next sign-in goes through the sign-in helper (the Store's Session, with the built-in one as its fallback).
    Helper,
    /// The next sign-in starts something else: the entry SDDM picks, and what it runs.
    Other(String),
    /// Signing in isn't automatic, or Hearth couldn't tell.
    Unknown,
}

pub fn next() -> Next {
    next_in(Path::new("/"))
}

pub fn next_in(root: &Path) -> Next {
    let Some(session) = autologin_session(&sddm_files(root)) else { return Next::Unknown };
    match entry_exec(root, &session) {
        Some(exec) if exec.contains("hearth-signin-start") => Next::Helper,
        Some(exec) => Next::Other(format!("{session} ({exec})")),
        None => Next::Other(format!("{session}, which isn't on this PC")),
    }
}

/// The Store's Session is on this PC and nothing will use it until "Set up sign-in…" is pressed once: not this sign-in, not
/// the next. (An HP Chromebook, Dec 24, 2026: Session 1.18.14 was got, never used, and nothing said so.)
pub fn waits(package_here: bool, set_up: bool, now: &Now, next: &Next, hands_over: bool) -> bool {
    package_here && !set_up && !hands_over && !matches!(now, Now::Store(_)) && !matches!(next, Next::Helper)
}

/// A newer Hearth OS's own session starts the Store's by itself (nimbus-session's session_part), so nothing to set up.
pub fn hands_over() -> bool {
    std::fs::read("/usr/bin/nimbus-session").is_ok_and(|t| hands_over_in(&String::from_utf8_lossy(&t)))
}
fn hands_over_in(text: &str) -> bool {
    text.lines().any(|l| l.starts_with("session_part \"$@\""))
}

/// What a Chromebook's speakers and touchscreen need, as the Session's own hearth-machine-fit sees this PC now.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Fit {
    pub sound_needed: bool,
    pub sound_on: bool,
    pub sound_now: bool,
    pub touch_needed: bool,
    pub touch_on: bool,
    /// Plugging the charger in or out crashes this Linux on this Chromebook, and nothing keeps that out yet.
    pub charger_needed: bool,
    pub charger_on: bool,
}

pub fn fit_from(text: &str) -> Fit {
    let v: serde_json::Value = serde_json::from_str(text).unwrap_or_default();
    let b = |a: &str, k: &str| v[a][k] == true;
    Fit { sound_needed: b("sound", "needed"), sound_on: b("sound", "on"), sound_now: b("sound", "now"), touch_needed: b("touch", "needed"), touch_on: b("touch", "on"), charger_needed: b("charger", "needed"), charger_on: b("charger", "on") }
}

pub fn fit(part_dir: Option<PathBuf>) -> Fit {
    let Some(f) = part_dir.map(|d| d.join("hearth-machine-fit")).filter(|f| f.is_file()) else { return Fit::default() };
    let mut c = std::process::Command::new("python3");
    c.arg("-I").arg(f).arg("status").stdin(std::process::Stdio::null());
    c.output().map(|o| fit_from(&String::from_utf8_lossy(&o.stdout))).unwrap_or_default()
}

/// The line about them, if there's something to say. `button`: what puts them in on this PC now, if anything does.
pub fn fit_line(f: Fit, button: Option<&str>) -> Option<String> {
    if f.sound_on && !f.sound_now {
        return Some("This Chromebook's speakers are set up: they work once you restart this PC.".into());
    }
    let b = button?;
    match (f.sound_needed && !f.sound_on, f.touch_needed && !f.touch_on) {
        (true, true) => Some(format!("{b} also sets up this Chromebook's speakers (from the next restart) and asks its touchscreen to answer again.")),
        (true, false) => Some(format!("{b} also sets up this Chromebook's speakers, from the next restart.")),
        (false, true) => Some(format!("{b} also asks this Chromebook's touchscreen to answer again.")),
        _ => None,
    }
}

/// The installed sign-in package is older than the one in the Session update (Update sign-in… puts the new one in).
pub fn outdated(part_dir: Option<&Path>) -> bool {
    outdated_in(part_dir, Path::new(STARTER), Path::new(FIT))
}
/// The starter, and the program that fits Hearth's system parts to this PC (hearth-machine-fit): one the update has and
/// this PC doesn't is older too.
fn outdated_in(part_dir: Option<&Path>, starter: &Path, fit: &Path) -> bool {
    let Some(d) = part_dir else { return false };
    let (Ok(ours), Ok(have)) = (std::fs::read(d.join("hearth-signin-start")), std::fs::read(starter)) else { return false };
    ours != have || std::fs::read(d.join("hearth-machine-fit")).is_ok_and(|new| std::fs::read(fit).map_or(true, |old| old != new))
}

/// One plain line for the card: this sign-in, and the next one.
pub fn summary(now: &Now, note: Option<&str>, next: &Next, blocked: bool) -> (bool, String) {
    let this = match now {
        Now::Store(v) if v.is_empty() => "This sign-in uses the Store's Session.".to_string(),
        Now::Store(v) => format!("This sign-in uses the Store's Session ({v})."),
        Now::BuiltIn => match note {
            Some(why) => format!("This sign-in uses the session built into Hearth OS: {why}."),
            None => "This sign-in uses the session built into Hearth OS.".to_string(),
        },
        Now::Unknown => "Hearth couldn't tell which session this sign-in uses.".to_string(),
    };
    let next_line = match next {
        Next::Helper if blocked => " The next sign-in uses the built-in one too: the Store's Session stopped right after starting twice. Try it again below.".to_string(),
        Next::Helper => " The next sign-in uses the Store's Session (the built-in one if it can't start).".to_string(),
        Next::Other(what) => format!(" The login screen starts {what} next time, not the Store's Session: press Set up sign-in… again."),
        Next::Unknown => " Hearth couldn't tell what the next sign-in starts.".to_string(),
    };
    let good = matches!(now, Now::Store(_)) && matches!(next, Next::Helper) && !blocked;
    (good, this + &next_line)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn the_running_session_is_told_by_its_command_line() {
        // The starter runs the Store's copy through its #!/bin/sh line; the image's is /usr/bin/nimbus-session.
        assert_eq!(kind_of(&s(&["/bin/sh", "/home/c/.local/share/hearth/parts/hearth-session/1.18.9/nimbus-session"])), Some(Now::Store("1.18.9".into())));
        assert_eq!(kind_of(&s(&["sh", "/home/c/.local/share/hearth/parts/hearth-session/1.18.9/nimbus-session", "--x"])), Some(Now::Store("1.18.9".into())));
        assert_eq!(kind_of(&s(&["/bin/sh", "/usr/bin/nimbus-session"])), Some(Now::BuiltIn));
        assert_eq!(kind_of(&s(&["/bin/sh", "/usr/bin/other"])), None);
    }

    /// The HP Chromebook of Dec 24, 2026: Session got from the Store, sign-in never set up.
    #[test]
    fn a_session_nothing_uses_waits_for_set_up() {
        let old = Next::Other("nimbus.desktop (/usr/bin/nimbus-session)".into());
        assert!(waits(true, false, &Now::BuiltIn, &old, false));
        assert!(waits(true, false, &Now::BuiltIn, &Next::Unknown, false), "signing in by hand too");
        assert!(!waits(false, false, &Now::BuiltIn, &old, false), "not got: nothing to set up");
        assert!(!waits(true, true, &Now::BuiltIn, &Next::Helper, false), "set up: used from the next sign-in");
        assert!(!waits(true, false, &Now::Store("1.18.14".into()), &old, false), "it's what runs");
        assert!(!waits(true, false, &Now::BuiltIn, &old, true), "this Hearth OS starts the Store's by itself");
        assert!(hands_over_in("x\nsession_part \"$@\"   # the Store's copy\n"));
        assert!(!hands_over_in("#!/bin/sh\n# session_part \"$@\"\n"));
    }

    #[test]
    fn a_chromebooks_speakers_are_said_before_and_after() {
        let before = fit_from(r#"{"sound": {"needed": true, "on": false, "now": false}, "touch": {"needed": true, "on": false}}"#);
        let l = fit_line(before, Some("Set up sign-in…")).unwrap();
        assert!(l.contains("speakers") && l.contains("restart") && l.contains("touchscreen"), "{l}");
        assert_eq!(fit_line(before, None), None);
        let after = Fit { sound_on: true, ..before };
        assert!(fit_line(after, None).unwrap().contains("restart this PC"));
        assert_eq!(fit_line(Fit { sound_now: true, touch_on: true, ..after }, Some("x")), None);
        assert_eq!(fit_line(fit_from("not json"), Some("x")), None);
    }

    #[test]
    fn a_newer_machine_fit_asks_for_the_sign_in_update() {
        let t = tempfile::tempdir().unwrap();
        let (part, starter, fit) = (t.path().join("part"), t.path().join("starter"), t.path().join("fit"));
        std::fs::create_dir(&part).unwrap();
        std::fs::write(part.join("hearth-signin-start"), "a").unwrap();
        std::fs::write(&starter, "a").unwrap();
        assert!(!outdated_in(Some(&part), &starter, &fit), "an older update without it");
        std::fs::write(part.join("hearth-machine-fit"), "1").unwrap();
        assert!(outdated_in(Some(&part), &starter, &fit), "not on this PC yet");
        std::fs::write(&fit, "1").unwrap();
        assert!(!outdated_in(Some(&part), &starter, &fit));
        std::fs::write(&fit, "0").unwrap();
        assert!(outdated_in(Some(&part), &starter, &fit));
    }

    #[test]
    fn the_running_session_is_read_from_proc() {
        let t = tempfile::tempdir().unwrap();
        let me = std::fs::metadata(t.path()).map(|m| std::os::unix::fs::MetadataExt::uid(&m)).unwrap();
        let p = t.path().join("100");
        std::fs::create_dir(&p).unwrap();
        std::fs::write(p.join("comm"), "nimbus-session\n").unwrap();
        std::fs::write(p.join("cmdline"), b"/bin/sh\0/usr/bin/nimbus-session\0").unwrap();
        assert_eq!(now_in(t.path(), me), Now::BuiltIn);
        let q = t.path().join("200");
        std::fs::create_dir(&q).unwrap();
        std::fs::write(q.join("comm"), "nimbus-session\n").unwrap();
        std::fs::write(q.join("cmdline"), b"/bin/sh\0/h/.local/share/hearth/parts/hearth-session/1.18.9/nimbus-session\0").unwrap();
        assert_eq!(now_in(t.path(), me), Now::Store("1.18.9".into()));
        assert_eq!(now_in(t.path(), me + 1), Now::Unknown, "someone else's session isn't yours");
    }

    #[test]
    fn sddm_reads_the_later_file_and_etc_sddm_conf_last() {
        let f = |n: &str, t: &str| (n.to_string(), t.to_string());
        let files = vec![
            f("zzz-nimbus-autologin.conf", "[Autologin]\nUser=chris\nSession=nimbus.desktop\nRelogin=true\n"),
            f("zzzzz-hearth-signin.conf", "[Autologin]\nSession=hearth-signin.desktop\n"),
        ];
        assert_eq!(autologin_session(&files).as_deref(), Some("hearth-signin.desktop"));
        let mut more = files.clone();
        more.push(f("/etc/sddm.conf", "[General]\nSession=x\n[Autologin]\nSession=plasma.desktop\n"));
        assert_eq!(autologin_session(&more).as_deref(), Some("plasma.desktop"));
    }

    #[test]
    fn the_next_sign_in_follows_the_entry_sddm_picks() {
        let t = tempfile::tempdir().unwrap();
        let r = t.path();
        std::fs::create_dir_all(r.join("etc/sddm.conf.d")).unwrap();
        std::fs::create_dir_all(r.join("usr/local/share/wayland-sessions")).unwrap();
        std::fs::create_dir_all(r.join("usr/share/wayland-sessions")).unwrap();
        std::fs::write(r.join("etc/sddm.conf.d/zzz-nimbus-autologin.conf"), "[Autologin]\nUser=c\nSession=nimbus.desktop\n").unwrap();
        std::fs::write(r.join("usr/share/wayland-sessions/nimbus.desktop"), "[Desktop Entry]\nExec=/usr/bin/nimbus-session\n").unwrap();
        assert!(matches!(next_in(r), Next::Other(_)));
        // Set up sign-in: its entry, and the image's "Hearth" entry, both go through the sign-in helper.
        std::fs::write(r.join("etc/sddm.conf.d/zzzzz-hearth-signin.conf"), "[Autologin]\nSession=hearth-signin.desktop\n").unwrap();
        std::fs::write(r.join("usr/local/share/wayland-sessions/hearth-signin.desktop"), format!("[Desktop Entry]\nExec={STARTER}\n")).unwrap();
        assert_eq!(next_in(r), Next::Helper);
        std::fs::remove_file(r.join("etc/sddm.conf.d/zzzzz-hearth-signin.conf")).unwrap();
        std::fs::write(r.join("usr/share/wayland-sessions/nimbus.desktop"), format!("[Desktop Entry]\nExec={STARTER}\n")).unwrap();
        assert_eq!(next_in(r), Next::Helper);
    }

    #[test]
    fn the_card_says_what_really_runs() {
        let (good, line) = summary(&Now::BuiltIn, Some("the Store's Session stopped right after starting twice"), &Next::Helper, true);
        assert!(!good);
        assert!(line.contains("built into Hearth OS: the Store's Session stopped"));
        assert!(line.contains("Try it again"));
        let (good, line) = summary(&Now::Store("1.18.9".into()), None, &Next::Helper, false);
        assert!(good, "{line}");
        assert!(line.contains("Store's Session (1.18.9)"));
        let (good, line) = summary(&Now::BuiltIn, None, &Next::Other("nimbus.desktop (/usr/bin/nimbus-session)".into()), false);
        assert!(!good);
        assert!(line.contains("Set up sign-in… again"));
        assert_eq!(note_from("builtin the Store's Session isn't installed\n").as_deref(), Some("the Store's Session isn't installed"));
        assert_eq!(note_from("store /x/nimbus-session\n"), None);
    }
}
