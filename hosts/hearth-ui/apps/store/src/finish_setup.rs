//! `hearth-store-app --finish-setup`: Mantel runs it a moment after you sign in, so nobody has to find "Set up sign-in…"
//! (the owner, Dec 24, 2026, about an HP Chromebook whose speakers and mic waited for that button: "Should not have to do
//! this, it should auto do it"). When the Store's Session isn't used yet, or this PC's sound or touch needs setting up, it
//! says so, brings up the password window by itself, and restarts the PC a minute later ("it dosnt re open its self. Need to
//! do this automatically", the same evening). The restart is always said first, has Not now, and waits while a game runs.
//!
//! It asks once per Session version: Cancel means not now, and the Store's button stays. Someone who undid it is never
//! asked (signin-owner-off), and neither is a locked system. The password stays: this puts a package on the system.
//! Prints one word for Mantel: nothing, done, no.

use crate::signin_live::Fit;
use std::path::PathBuf;

const OWNER_OFF: &str = "/etc/hearth/signin-owner-off";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    Nothing,
    /// The password window, once.
    Ask,
    /// Everything is in; the speakers start with the next restart (said once).
    SayRestart,
}

/// What there is to do. `waits`: the Store's Session isn't used yet. `package`: Session's sign-in package is here.
pub fn act(waits: bool, package: bool, f: Fit, off: bool, locked: bool, asked: bool, told: bool) -> Act {
    let hardware = (f.sound_needed && !f.sound_on) || (f.touch_needed && !f.touch_on);
    if (waits || hardware) && package && !off && !locked && !asked {
        return Act::Ask;
    }
    if f.sound_on && !f.sound_now && !told {
        return Act::SayRestart;
    }
    Act::Nothing
}

/// Before the password window: what it's for.
pub fn why(f: Fit) -> String {
    let what = match (f.sound_needed && !f.sound_on, f.touch_needed && !f.touch_on) {
        (true, true) => "This PC's speakers, microphone and touchscreen need one more step",
        (true, false) => "This PC's speakers and microphone need one more step",
        (false, true) => "This PC's touchscreen needs one more step",
        _ => "The newer Game Mode and Desktop Mode need one more step",
    };
    format!("{what}. Enter your password once and Hearth does the rest, then restarts.")
}

fn state_dir() -> Option<PathBuf> {
    std::env::var_os("XDG_STATE_HOME").map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state")))
        .map(|d| d.join("hearth"))
}

fn is_marked(name: &str, value: &str) -> bool {
    state_dir().is_some_and(|d| std::fs::read_to_string(d.join(name)).is_ok_and(|t| t.trim() == value))
}

/// False when it couldn't be written: then nothing is asked, so a full or read-only home never asks at every sign-in.
fn mark(name: &str, value: &str) -> bool {
    let Some(d) = state_dir() else { return false };
    let tmp = d.join(format!("{name}.tmp"));
    std::fs::create_dir_all(&d).is_ok() && std::fs::write(&tmp, value).is_ok() && std::fs::rename(&tmp, d.join(name)).is_ok()
}

fn notice(title: &str, body: &str) {
    crate::run::detached(&["notify-send", "-a", "Hearth", "-i", "dialog-information", title, body]);
}

/// Restarts in a minute, said on screen with Restart now and Not now. Only the minute running out (timeout's 124) or
/// Restart now restarts: Not now, closing the notice, or no notices at all never do.
pub const COUNTDOWN: &str = r#"said=$(timeout 60 notify-send -a Hearth -i dialog-information -u critical -A now='Restart now' -A later='Not now' -w "$1" "$2"); code=$?
[ "$said" = later ] && exit 0
if [ "$said" = now ] || [ "$code" = 124 ]; then exec systemctl reboot; fi"#;

pub fn restart_soon() {
    mark("sound-restart-told", "1");
    if crate::net::game_running() {
        notice("Restart when you're done playing", "Hearth is set up. It all works after a restart.");
        return;
    }
    crate::run::detached(&["sh", "-c", COUNTDOWN, "sh", "Restarting in 1 minute", "Hearth is set up, and it all works after a restart. Save your work, or press Not now."]);
}

pub fn run() -> i32 {
    let dir = crate::parts::copy_dir("hearth-session");
    let version = dir.as_ref().and_then(|d| d.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let f = crate::signin_live::fit(dir);
    let off = std::path::Path::new(OWNER_OFF).exists();
    let told = is_marked("sound-restart-told", "1");
    match act(crate::signin_waits(), crate::signin_package().is_some(), f, off, crate::signin_locked(), is_marked("signin-asked", &version), told) {
        Act::Nothing => println!("nothing"),
        Act::SayRestart => {
            restart_soon();
            println!("done");
        }
        Act::Ask => {
            if !mark("signin-asked", &version) {
                println!("nothing");
                return 0;
            }
            notice("Hearth is finishing setup", &why(f));
            match crate::signin_change(true) {
                Ok(_) => {
                    restart_soon();
                    println!("done");
                }
                Err(e) => {
                    eprintln!("hearth-store: finish setup: {e}");
                    println!("no");
                }
            }
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    const BLOOG: Fit = Fit { sound_needed: true, sound_on: false, sound_now: false, touch_needed: true, touch_on: false };

    /// The HP Chromebook of Dec 24, 2026: Session was there all day, and nobody had pressed the button.
    #[test]
    fn it_asks_by_itself_once() {
        assert_eq!(act(true, true, BLOOG, false, false, false, false), Act::Ask);
        assert_eq!(act(true, true, BLOOG, false, false, true, false), Act::Nothing, "asked already: Cancel means not now");
        assert_eq!(act(true, true, Fit::default(), false, false, false, false), Act::Ask, "an ordinary PC too");
        assert_eq!(act(false, true, BLOOG, false, false, false, false), Act::Ask, "signs in the new way, but no sound yet");
    }

    #[test]
    fn it_never_asks_for_nothing_or_against_a_choice() {
        assert_eq!(act(false, true, Fit::default(), false, false, false, false), Act::Nothing);
        assert_eq!(act(true, true, BLOOG, true, false, false, false), Act::Nothing, "undone by its owner");
        assert_eq!(act(true, true, BLOOG, false, true, false, false), Act::Nothing, "a locked system");
        assert_eq!(act(true, false, BLOOG, false, false, false, false), Act::Nothing, "no Session here");
    }

    #[test]
    fn the_restart_is_said_once() {
        let on = Fit { sound_on: true, sound_now: false, touch_on: true, ..BLOOG };
        assert_eq!(act(false, true, on, false, false, true, false), Act::SayRestart);
        assert_eq!(act(false, true, on, false, false, true, true), Act::Nothing);
        assert_eq!(act(false, true, Fit { sound_now: true, ..on }, false, false, true, false), Act::Nothing, "it plays already");
    }

    #[test]
    fn the_words_say_what_its_for() {
        assert!(why(BLOOG).contains("microphone"));
        assert!(!why(Fit::default()).contains("speakers"));
    }

    /// The countdown as sh runs it, with pretend notices: only the minute running out or Restart now restarts.
    #[test]
    fn only_the_minute_or_restart_now_restarts() {
        let d = std::env::temp_dir().join(format!("hearth-countdown-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let put = |n: &str, t: &str| {
            use std::os::unix::fs::PermissionsExt;
            std::fs::write(d.join(n), format!("#!/bin/sh\n{t}\n")).unwrap();
            std::fs::set_permissions(d.join(n), std::fs::Permissions::from_mode(0o755)).unwrap();
        };
        put("systemctl", "echo \"$@\"");
        for (answer, restarts) in [("echo now", true), ("exit 124", true), ("echo later", false), ("exit 0", false), ("exit 1", false)] {
            put("timeout", answer);
            let path = format!("{}:/usr/bin:/bin", d.display());
            let o = std::process::Command::new("sh").args(["-c", COUNTDOWN, "sh", "a", "b"]).env("PATH", path).output().unwrap();
            assert_eq!(String::from_utf8_lossy(&o.stdout).trim() == "reboot", restarts, "{answer}");
        }
        let _ = std::fs::remove_dir_all(&d);
    }
}
