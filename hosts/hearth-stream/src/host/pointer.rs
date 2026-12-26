//! Whether a game has the mouse on this PC now, for the player's Auto ("Mouse for the desktop"; the owner, Dec 24:
//! "the auto switch on the mouse dosnt work for desktop and game"). A game that looks around with the mouse hides the
//! pointer: its window is the active X window (Steam's games and Proton's run on Xwayland) and the pointer is an empty
//! picture. A Wayland window in front can't be asked, so it's "can't tell" and the player goes by what was started.
//! Never starts Xwayland itself: it only looks once one is running.

use hearth_stream::proto::Msg;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use x11rb::connection::Connection;
use x11rb::protocol::xfixes::ConnectionExt as _;
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _};

/// Some(true): a game has the mouse; Some(false): the pointer shows; None: can't tell.
pub fn taken(active: u32, pixels: &[u32]) -> Option<bool> {
    if active == 0 {
        return None;
    }
    Some(pixels.iter().all(|p| p >> 24 == 0))
}

/// What to say next: a game taking the mouse at once, letting it go only when it lasts (a loading screen blinks).
pub fn settle(said: Option<bool>, seen: Option<bool>, times: u32) -> bool {
    said != seen && (seen == Some(true) || times >= 3)
}

fn xwayland_runs() -> bool {
    std::fs::read_dir("/proc").map(|d| d.flatten().any(|e| std::fs::read_to_string(e.path().join("comm")).map(|c| c.trim() == "Xwayland").unwrap_or(false))).unwrap_or(false)
}

fn connect() -> Option<(x11rb::rust_connection::RustConnection, usize)> {
    if !xwayland_runs() {
        return None;
    }
    let mut names: Vec<String> = std::env::var("DISPLAY").ok().into_iter().collect();
    names.extend((0..6).filter(|n| std::path::Path::new(&format!("/tmp/.X11-unix/X{n}")).exists()).map(|n| format!(":{n}")));
    names.iter().find_map(|n| x11rb::connect(Some(n)).ok())
}

/// Tells the player each time it changes, until `stop`.
pub fn watch(stop: Arc<AtomicBool>, mut say: impl FnMut(Msg) + Send + 'static) {
    let _ = std::thread::Builder::new().name("hearth-stream-pointer".into()).spawn(move || {
        let (mut said, mut seen, mut times) = (None, None, 0u32);
        while !stop.load(Ordering::Relaxed) {
            let Some((c, n)) = connect() else {
                std::thread::sleep(Duration::from_secs(3));
                continue;
            };
            let root = c.setup().roots[n].root;
            let atom = c.intern_atom(false, b"_NET_ACTIVE_WINDOW").ok().and_then(|r| r.reply().ok()).map(|r| r.atom).unwrap_or(0);
            let _ = c.xfixes_query_version(4, 0).map(|r| r.reply());
            while !stop.load(Ordering::Relaxed) {
                let active = c.get_property(false, root, atom, AtomEnum::WINDOW, 0, 1).ok().and_then(|r| r.reply().ok()).and_then(|r| r.value32().and_then(|mut v| v.next()));
                let Some(cur) = c.xfixes_get_cursor_image().ok().and_then(|r| r.reply().ok()) else { break };
                let now = taken(active.unwrap_or(0), &cur.cursor_image);
                times = if now == seen { times + 1 } else { 1 };
                seen = now;
                if settle(said, seen, times) {
                    said = seen;
                    say(Msg::Pointer { game: said });
                }
                std::thread::sleep(Duration::from_millis(200));
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_game_has_the_mouse_when_its_window_hides_the_pointer() {
        assert_eq!(taken(0x200001, &[0, 0, 0, 0]), Some(true));
        assert_eq!(taken(0x200001, &[0, 0xff00_0000]), Some(false));
        // a Wayland window in front: X can't say
        assert_eq!(taken(0, &[0, 0]), None);
    }

    #[test]
    fn it_takes_at_once_and_lets_go_when_it_lasts() {
        assert!(settle(None, Some(true), 1));
        assert!(!settle(Some(true), Some(false), 1));
        assert!(settle(Some(true), Some(false), 3));
        assert!(!settle(Some(true), Some(true), 9));
    }
}
