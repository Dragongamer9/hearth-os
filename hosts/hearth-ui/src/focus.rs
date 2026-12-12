//! Whether this app's window is the one in front (the owner, Dec 1, 2026: "every app that has a controller mode can't
//! be moving or controlling a background controller app, only needs to control the app it's on").
//!
//! Hearth's apps read the controller themselves (each app's pad.rs), so without this every open one reacted to every
//! press. An app adds `watch()` to its subscriptions; its controller reader passes a press on only while `in_front()`.
//! It starts as in front (a window that never hears about focus, as in some full-screen sessions, still works).

//!
//! A game in front (the owner, Dec 11, 2026: Mods' A / B / X / Y / LB / RB acted behind NEFARAM): Desktop Mode's
//! controller helper (hosts/linux/desktop/shell/hearth-pad, game_reason: the one rule for "a game is in front") writes
//! $XDG_RUNTIME_DIR/hearth/game-front.json; while it says a game is in front no Hearth app acts on a press, even one
//! whose window never heard it lost the focus. A file whose helper is gone counts as no game (the real state only).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

static IN_FRONT: AtomicBool = AtomicBool::new(true);

/// This app's window is the one in front, and no game is.
pub fn in_front() -> bool {
    IN_FRONT.load(Ordering::Relaxed) && !game_in_front()
}

/// Where hearth-pad says whether a game is in front.
pub fn game_front_file() -> PathBuf {
    let run = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/tmp"));
    run.join("hearth").join("game-front.json")
}

/// A game is in front now (hearth-pad's game-front.json says so, and the helper that wrote it is still running).
pub fn game_in_front() -> bool {
    game_in_front_at(&game_front_file(), Path::new("/proc"))
}

/// The same with the places given (tests): `proc` stands for /proc.
pub fn game_in_front_at(file: &Path, proc: &Path) -> bool {
    let Ok(b) = std::fs::read(file) else { return false };
    let Ok(v) = serde_json::from_slice::<serde_json::Value>(&b) else { return false };
    if v["game"] != serde_json::Value::Bool(true) {
        return false;
    }
    match v["pid"].as_u64() {
        Some(pid) if pid > 0 => proc.join(pid.to_string()).exists(),
        _ => false,
    }
}

/// Keeps `in_front()` up to date from the window's own focus events; sends no messages.
pub fn watch<M: Send + 'static>() -> iced::Subscription<M> {
    iced::event::listen_with(|e, _, _| {
        match e {
            iced::Event::Window(iced::window::Event::Focused) => IN_FRONT.store(true, Ordering::Relaxed),
            iced::Event::Window(iced::window::Event::Unfocused) => IN_FRONT.store(false, Ordering::Relaxed),
            _ => {}
        }
        None
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_game_in_front_stops_every_app_acting_on_the_controller() {
        let t = tempfile::tempdir().unwrap();
        let (f, proc) = (t.path().join("game-front.json"), t.path().join("proc"));
        std::fs::create_dir_all(proc.join("4242")).unwrap();
        // nothing said: no game
        assert!(!game_in_front_at(&f, &proc));
        std::fs::write(&f, br#"{"game": true, "app": "skyrimse.exe", "why": "a Windows game (Wine / Proton)", "pid": 4242}"#).unwrap();
        assert!(game_in_front_at(&f, &proc));
        // the helper that said it is gone: not believed
        std::fs::write(&f, br#"{"game": true, "app": "skyrimse.exe", "pid": 999999}"#).unwrap();
        assert!(!game_in_front_at(&f, &proc));
        // the game left the front
        std::fs::write(&f, br#"{"game": false, "app": "", "pid": 4242}"#).unwrap();
        assert!(!game_in_front_at(&f, &proc));
        // a broken file is no game (never locks the controller out)
        std::fs::write(&f, b"{\"game\": tr").unwrap();
        assert!(!game_in_front_at(&f, &proc));
    }
}
