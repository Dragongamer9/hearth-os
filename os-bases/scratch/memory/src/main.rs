//! brackhorn-memory: the graphics card's memory and the PC's, each lending the other what it isn't using (README.md).
//!
//!   brackhorn-memory status                  what this PC can do, what's on and what's used now, as JSON (anybody)
//!   brackhorn-memory card on GB | off | resume   the PC may use up to GB (2 to 8) of the card's spare memory for what doesn't fit (root)
//!   brackhorn-memory limit GB | off          how much of the PC's memory built-in graphics may use, from the next start (root)
//!   brackhorn-memory games on [GB] | off     your games may use up to GB of the PC's memory when the card is full (yours, no password)
//!   brackhorn-memory game PROGRAM ...        starts a game with that; one with a guard against cheating starts without it, always
//!   brackhorn-memory guard FOLDER            whether a guard against cheating is in there
//!   brackhorn-memory serve | sleep | awake   for the system itself: the service, before and after sleeping

mod card;
mod games;
mod graphics;
mod io;
mod kept;
mod limit;
mod serve;
mod ublk;

use serde_json::json;

/// This thread, and what it starts, never waits for memory to be written out: it may be the one that has to write it.
pub fn flusher() {
    unsafe { libc::prctl(57 /* PR_SET_IO_FLUSHER */, 1 as libc::c_ulong, 0 as libc::c_ulong, 0 as libc::c_ulong, 0 as libc::c_ulong) };
}

/// Wakes the thread that answers the kernel.
pub fn ring(wake: i32) {
    let one = 1u64;
    unsafe { libc::write(wake, &one as *const u64 as *const libc::c_void, 8) };
}

pub type R = Result<serde_json::Value, String>;

fn status() -> serde_json::Value {
    let g = graphics::all();
    json!({"ok": true, "rev": 1, "broken": "", "card": serve::status(&g), "limit": limit::status(&g), "games": games::status(), "nvidiaDriver": graphics::nvidia_driver(), "events": kept::events()})
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let w: Vec<&str> = a.iter().map(String::as_str).collect();
    let root = || if unsafe { libc::geteuid() } == 0 { Ok(()) } else { Err("this needs an administrator".to_string()) };
    let r: R = match w.as_slice() {
        ["status"] => Ok(status()),
        ["card", "on", gb] => root().and_then(|()| serve::on(gb)),
        ["card", "off"] => root().and_then(|()| serve::off()),
        ["card", "resume"] => root().and_then(|()| serve::resume()),
        ["limit", "off"] => root().and_then(|()| limit::off()),
        ["limit", gb] => root().and_then(|()| limit::set(gb)),
        ["games", "on"] => games::set(true, None),
        ["games", "on", gb] => games::set(true, Some(gb)),
        ["games", "off"] => games::set(false, None),
        ["game", rest @ ..] if !rest.is_empty() => games::start(&a[1..]),
        ["guard", d] => Ok(json!({"ok": true, "guard": games::guard(&[std::path::PathBuf::from(d)])})),
        ["serve"] => std::process::exit(serve::serve()),
        ["sleep"] => serve::sleep(),
        ["awake"] => serve::awake(),
        _ => Err("status | card on GB, off, resume | limit GB, off | games on [GB], off | game PROGRAM ... | guard FOLDER".into()),
    };
    match r {
        Ok(v) => println!("{v}"),
        Err(e) => {
            println!("{}", json!({"ok": false, "error": e}));
            std::process::exit(1);
        }
    }
}
