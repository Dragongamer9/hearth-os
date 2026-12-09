//! Asking the person, on the PC itself: a yes/no window of Hearth's own (`hearth-helper ask`, the bin's ask.rs) that
//! shows exactly what is about to be run. It is the one guard the owner kept when the helper's other limits came off
//! (Dec 8, 2026): anything that touches how this PC starts (the boot menu, the kernel, the system image), can wipe a
//! disk, or would delete the whole home folder or the system is only run after a Yes here. The AI can't answer it:
//! while a window of this kind is open (or the admin password window is), the helper's own click, typing, key and
//! window tools refuse ([`open`]). No desktop to ask on (Game Mode, a remote shell) means nobody was asked, and that
//! is a No.

use serde_json::json;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// The window's exit codes. Anything else (it crashed, it was killed) is "couldn't ask", never a yes.
pub const YES: i32 = 10;
pub const NO: i32 = 11;
/// The window itself saying nobody answered in time.
pub const NOBODY: i32 = 12;

/// How long the person has to answer.
pub const WAIT: Duration = Duration::from_secs(180);

pub fn dir() -> PathBuf {
    hearth_ui::paths::home().join(".local/state/nimbus/helper/asking")
}

fn alive(pid: i32) -> bool {
    // SAFETY: signal 0 only asks whether the process is there.
    pid > 1 && unsafe { libc::kill(pid, 0) } == 0
}

/// Is the person being asked something right now (by any copy of the helper)? Each waiting question leaves
/// `<pid>.waiting` here, holding the pid of the window (or of pkexec); one whose process is gone is cleared.
pub fn open() -> bool {
    let Ok(d) = std::fs::read_dir(dir()) else { return false };
    let mut any = false;
    for e in d.flatten() {
        let p = e.path();
        if p.extension().map(|x| x != "waiting").unwrap_or(true) {
            continue;
        }
        let pid: i32 = std::fs::read_to_string(&p).unwrap_or_default().trim().parse().unwrap_or(0);
        if alive(pid) {
            any = true;
        } else {
            let _ = std::fs::remove_file(&p);
        }
    }
    any
}

/// What the screen tools say while a question is open.
pub const ONLY_THE_PERSON: &str = "Hearth is asking the person something on the PC right now (a yes/no or the admin password). Only they can answer it, so the helper isn't clicking or typing until they have.";

/// Marks a question as open for as long as `pid` lives; the returned file is removed when the answer is in.
pub fn mark(pid: u32) -> PathBuf {
    let d = dir();
    let _ = std::fs::create_dir_all(&d);
    let f = d.join(format!("{pid}.waiting"));
    let _ = std::fs::write(&f, pid.to_string());
    f
}

#[cfg(test)]
pub static TEST_ANSWER: std::sync::Mutex<Option<bool>> = std::sync::Mutex::new(None);

/// Asks the person yes or no, on the PC. `what` is one plain line ("This changes how the PC starts."), `detail` is
/// exactly what would be run. Ok(true) only for a pressed Yes.
pub fn person(what: &str, detail: &str, ai: &str) -> Result<bool, String> {
    #[cfg(test)]
    {
        let _ = (what, detail, ai);
        return (*TEST_ANSWER.lock().unwrap()).ok_or_else(|| "nobody could be asked (a test with no answer set)".to_string());
    }
    #[cfg(not(test))]
    {
        let env = super::session::env();
        let shown = |k: &str| std::env::var(k).map(|v| !v.trim().is_empty()).unwrap_or(false) || env.iter().any(|(n, _)| n == k);
        if !shown("WAYLAND_DISPLAY") && !shown("DISPLAY") {
            return Err("This needs a yes from the person on the PC itself, and there's no desktop to ask on right now (Game Mode, or nobody signed in). Nothing was run. In Desktop Mode it can be asked.".into());
        }
        let d = dir();
        std::fs::create_dir_all(&d).map_err(|e| format!("the question couldn't be written down ({e}), so nobody was asked and nothing was run"))?;
        let file = d.join(format!("ask-{}-{}.json", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|t| t.as_millis()).unwrap_or(0)));
        std::fs::write(&file, json!({"what": what, "detail": detail, "ai": ai, "seconds": WAIT.as_secs()}).to_string()).map_err(|e| format!("the question couldn't be written down ({e}), so nobody was asked and nothing was run"))?;
        let me = std::env::current_exe().map_err(|e| format!("the helper couldn't find itself to open the question ({e}); nothing was run"))?;
        let mut child = Command::new(me).arg("ask").arg(&file).envs(env).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|e| format!("the question's window couldn't open ({e}); nothing was run"))?;
        let waiting = mark(child.id());
        let started = Instant::now();
        let code = loop {
            match child.try_wait() {
                Ok(Some(s)) => break s.code(),
                Ok(None) => {}
                Err(_) => break None,
            }
            if started.elapsed() > WAIT + Duration::from_secs(5) {
                let _ = child.kill();
                let _ = child.wait();
                break Some(-1);
            }
            std::thread::sleep(Duration::from_millis(100));
        };
        let _ = std::fs::remove_file(&waiting);
        let _ = std::fs::remove_file(&file);
        match code {
            Some(YES) => Ok(true),
            Some(NO) => Ok(false),
            Some(-1) | Some(NOBODY) => Err(format!("Nobody answered the question on the PC within {} minutes, so nothing was run. Ask the person to be at the PC and try again.", WAIT.as_secs() / 60)),
            _ => Err("The question's window closed without an answer, so nothing was run.".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_question_is_open_only_while_its_window_lives() {
        let home = std::env::temp_dir().join(format!("hearth-helper-ask-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        std::env::set_var("HOME", &home);
        assert!(!open(), "nothing asked yet");
        let f = mark(std::process::id());
        assert!(open(), "this process is alive, so its question is open");
        std::fs::remove_file(&f).unwrap();
        assert!(!open());
        // one left behind by a window that is gone: cleared, not believed
        std::fs::write(dir().join("999999999.waiting"), "999999999").unwrap();
        assert!(!open());
        assert!(!dir().join("999999999.waiting").exists());
    }
}
