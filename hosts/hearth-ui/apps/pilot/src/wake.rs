//! The wake word (board "Settings" › Talk with › Wake word; off unless you turn it on): say "Pilot" or "Hey Pilot"
//! and it listens, or "Pilot, open Steam" and it does it. While it's on, the bar keeps the microphone open and checks
//! how loud it is four times a second; only when someone speaks is that bit written down, on this PC, by the quick
//! hearing model, to see if it starts with the wake word. Nothing heard is kept or sent anywhere: the short bits are
//! deleted at once, and the recording starts again every minute. It's quiet while Hearth Pilot is listening, working
//! or asking, and while the setting is off nothing is opened at all.
//!
//! So it's there after you sign in, turning it on adds ~/.config/autostart/hearth-pilot.desktop (which Desktop Mode
//! starts with your other startup apps, and Task Manager › Startup lists); turning it off takes that away.

use crate::engine::{self, Engine};
use crate::voice;
use std::io::Read;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Below this, nobody's talking (as the engine's own).
const QUIET: f32 = 0.06;

/// The words after the wake word, if what was heard starts with it ("" when it was said alone). Whisper writes it
/// many ways ("Hey, Pilot.", "OK pilot", "pilot open steam"), so the start is read loosely; "autopilot" and
/// "the pilot" aren't it.
pub fn rest(heard: &str) -> Option<String> {
    let words: Vec<&str> = heard.split_whitespace().collect();
    let plain = |w: &str| w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
    let at = match words.first().map(|w| plain(w)).as_deref() {
        Some("pilot") => 0,
        Some("hey" | "hi" | "ok" | "okay" | "hello") if words.get(1).map(|w| plain(w)).as_deref() == Some("pilot") => 1,
        _ => return None,
    };
    let after = words[at + 1..].join(" ");
    Some(after.trim_start_matches(|c: char| !c.is_alphanumeric()).trim_end_matches(['.', '!']).trim().to_string())
}

fn autostart_file() -> PathBuf {
    hearth_ui::paths::home().join(".config/autostart/hearth-pilot.desktop")
}

/// The startup file for this copy of Hearth Pilot (the Store's in your home folder, or the built-in one).
pub fn autostart_text(exe: &str) -> String {
    format!(
        "[Desktop Entry]\nType=Application\nName=Hearth Pilot wake word\nComment=Listens for \u{201c}Pilot\u{201d} (Settings \u{203a} Hearth Pilot \u{203a} Talk with)\nExec=\"{exe}\" bar\nIcon=hearth-pilot\nTerminal=false\nNoDisplay=true\nX-Hearth-Pilot=wake\n"
    )
}

/// Makes the startup file match the setting. Only a file Hearth Pilot wrote is ever taken away.
pub fn sync_autostart(on: bool) -> Result<(), String> {
    let f = autostart_file();
    if on {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let want = autostart_text(&exe.to_string_lossy());
        if std::fs::read_to_string(&f).ok().as_deref() == Some(want.as_str()) {
            return Ok(());
        }
        let dir = f.parent().unwrap_or(&f).to_path_buf();
        std::fs::create_dir_all(&dir).map_err(|e| format!("couldn't make the startup folder: {e}"))?;
        let tmp = f.with_extension("desktop.tmp");
        std::fs::write(&tmp, want).and_then(|_| std::fs::rename(&tmp, &f)).map_err(|e| format!("couldn't add Hearth Pilot to startup: {e}"))
    } else {
        match std::fs::read_to_string(&f) {
            Ok(t) if t.contains("X-Hearth-Pilot=wake") => std::fs::remove_file(&f).map_err(|e| format!("couldn't take Hearth Pilot out of startup: {e}")),
            _ => Ok(()),
        }
    }
}

/// `hearth-pilot wake-sync`: after the setting changed (either Settings app), the startup file follows it and, when
/// it's on, the bar is started so it listens now, not only after you next sign in.
pub fn sync(on: Option<bool>) -> Result<(), String> {
    let on = on.unwrap_or_else(|| crate::prefs::load().wake_word);
    sync_autostart(on)?;
    if on {
        crate::link::send(&crate::link::Cmd::Wake)?;
    }
    Ok(())
}

/// Starts the listener (in the bar). It does nothing while the setting is off.
pub fn watch() {
    let _ = std::thread::Builder::new().name("pilot-wake".into()).spawn(|| loop {
        let p = crate::prefs::load();
        if !p.wake_word {
            std::thread::sleep(Duration::from_secs(2));
            continue;
        }
        if voice::missing("quick").is_some() && voice::missing(&p.hearing).is_some() {
            std::thread::sleep(Duration::from_secs(10));
            continue;
        }
        let e = engine::get();
        if !e.idle() {
            std::thread::sleep(Duration::from_millis(400));
            continue;
        }
        listen(&e);
    });
}

/// One minute of listening (or less: the setting went off, it's busy, or it heard the wake word).
fn listen(e: &Arc<Engine>) {
    let Ok(rec) = voice::start_named("wake") else {
        std::thread::sleep(Duration::from_secs(10));
        return;
    };
    let file = rec.file.clone();
    let clip = file.with_extension("clip.wav");
    let began = Instant::now();
    let mut all: Vec<u8> = Vec::new();
    let mut f = None;
    let mut speech: Option<(usize, Instant)> = None;
    let mut quiet = Instant::now();
    let mut found: Option<String> = None;
    let mut checked = Instant::now();
    while began.elapsed() < Duration::from_secs(60) {
        std::thread::sleep(Duration::from_millis(250));
        if checked.elapsed() > Duration::from_secs(2) {
            checked = Instant::now();
            if !crate::prefs::load().wake_word {
                break;
            }
        }
        if !e.idle() {
            break;
        }
        if f.is_none() {
            f = std::fs::File::open(&file).ok();
        }
        if let Some(h) = f.as_mut() {
            let _ = h.read_to_end(&mut all);
        }
        let pcm = voice::samples(&all);
        let level = voice::level(pcm);
        let now = pcm.len();
        match speech {
            None if level > QUIET => {
                // from a little before it got loud, so the first sound isn't cut
                speech = Some((now.saturating_sub(3200 * 4), Instant::now()));
                quiet = Instant::now();
            }
            Some((from, since)) => {
                if level > QUIET {
                    quiet = Instant::now();
                }
                let ended = quiet.elapsed() > Duration::from_millis(700) || since.elapsed() > Duration::from_secs(6);
                if ended {
                    speech = None;
                    // half a second at least; long speech is cut to its first 6 seconds
                    let part = &pcm[from.min(now)..now];
                    if part.len() >= 16000 {
                        if std::fs::write(&clip, voice::wav(part)).is_ok() {
                            let heard = voice::hear(&clip, "quick", true).unwrap_or_default();
                            let _ = std::fs::remove_file(&clip);
                            if let Some(r) = rest(&heard) {
                                found = Some(r);
                                break;
                            }
                        }
                    }
                }
            }
            None => {}
        }
    }
    let f = voice::stop(rec);
    let _ = std::fs::remove_file(f);
    let _ = std::fs::remove_file(&clip);
    if let Some(r) = found {
        if e.idle() {
            e.woke(r);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wake_word_is_read_loosely_but_only_at_the_start() {
        assert_eq!(rest("Pilot."), Some(String::new()));
        assert_eq!(rest("Hey, Pilot."), Some(String::new()));
        assert_eq!(rest("OK pilot, open Steam."), Some("open Steam".into()));
        assert_eq!(rest("pilot open the downloads folder"), Some("open the downloads folder".into()));
        assert_eq!(rest("Hello Pilot, what's on my screen?"), Some("what's on my screen?".into()));
        assert_eq!(rest("the pilot said hello"), None);
        assert_eq!(rest("autopilot is on"), None);
        assert_eq!(rest("hey there"), None);
        assert_eq!(rest(""), None);
    }

    #[test]
    fn the_startup_file_runs_this_copy_and_is_marked_as_ours() {
        let t = autostart_text("/home/a/.local/share/nimbus/apps/hearth-pilot");
        assert!(t.contains("Exec=\"/home/a/.local/share/nimbus/apps/hearth-pilot\" bar"));
        assert!(t.contains("X-Hearth-Pilot=wake"));
        assert!(t.starts_with("[Desktop Entry]\nType=Application\n"));
    }
}
