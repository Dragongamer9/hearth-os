//! Handing a line in. Nobody ever waits for the log: a line goes to the keeper's socket, and when it can't be taken at once (the keeper
//! isn't there yet, is busy or was stopped) into a small file in memory, which the keeper puts in the log as soon as it's back. That file
//! is held to a size; what doesn't fit is let go.

use crate::line::{Event, Level};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::os::unix::net::UnixDatagram;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Instant;

/// The most that waits in memory for the keeper, for each account.
const WAITS: u64 = 512 << 10;

fn run() -> &'static Path {
    static R: OnceLock<PathBuf> = OnceLock::new();
    // (HEARTH_LOG_RUN: the tests' own place)
    R.get_or_init(|| std::env::var_os("HEARTH_LOG_RUN").map(PathBuf::from).unwrap_or_else(|| crate::RUN.into()))
}

fn socket() -> Option<&'static UnixDatagram> {
    static S: OnceLock<Option<UnixDatagram>> = OnceLock::new();
    S.get_or_init(|| UnixDatagram::unbound().and_then(|s| s.set_nonblocking(true).map(|()| s)).ok()).as_ref()
}

/// Puts it in by itself, wherever `run` is.
pub fn event_to(run: &Path, e: &Event) {
    let w = e.wire();
    if socket().is_some_and(|s| s.send_to(w.as_bytes(), run.join("in")).is_ok()) {
        return;
    }
    let f = run.join("waiting").join(format!("{}.jsonl", e.uid));
    if std::fs::metadata(&f).is_ok_and(|m| m.len() > WAITS) {
        return;
    }
    // (one write: lines of two programs never mix)
    if let Ok(mut o) = std::fs::OpenOptions::new().create(true).append(true).mode(0o600).custom_flags(libc::O_NOFOLLOW).open(&f) {
        let _ = o.write_all((w + "\n").as_bytes());
    }
}

pub fn event(e: Event) {
    event_to(run(), &e);
}

pub fn say(part: &str, level: Level, what: &str) {
    event(Event::new(part, level, what));
}

/// A program that's running: its end is a line too, and what stopped it when it broke.
pub struct Begun {
    part: String,
    since: Instant,
    how: String,
}

/// The first thing a program of Hearth does.
pub fn begin(part: &str, what: &str) -> Begun {
    say(part, Level::Info, if what.is_empty() { "starts" } else { what });
    let (name, before) = (part.to_string(), std::panic::take_hook());
    std::panic::set_hook(Box::new(move |p| {
        let why = p.payload().downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| p.payload().downcast_ref::<String>().cloned()).unwrap_or_default();
        let at = p.location().map(|l| format!(" at {}:{}", l.file(), l.line())).unwrap_or_default();
        say(&name, Level::Crash, &format!("it broke: {why}{at}"));
        before(p);
    }));
    Begun { part: part.into(), since: Instant::now(), how: String::new() }
}

impl Begun {
    /// How it's about to end, when that isn't simply being done.
    pub fn ends(&mut self, how: &str) {
        self.how = how.into();
    }
}

impl Drop for Begun {
    fn drop(&mut self) {
        let level = if self.how.is_empty() { Level::Info } else { Level::Error };
        event(Event::new(&self.part, level, "ends").ended(&self.how).took(self.since.elapsed().as_millis() as u64));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_a_keeper_lines_wait_and_never_too_many() {
        let d = std::env::temp_dir().join(format!("hearth-log-send-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        // nowhere to put it at all: nothing happens
        event_to(&d, &Event::new("a", Level::Info, "one"));
        std::fs::create_dir_all(d.join("waiting")).unwrap();
        let e = Event::new("a", Level::Info, &"x".repeat(1900));
        let begun = Instant::now();
        for _ in 0..1000 {
            event_to(&d, &e);
        }
        assert!(begun.elapsed().as_secs() < 5);
        let f = d.join("waiting").join(format!("{}.jsonl", e.uid));
        let n = std::fs::metadata(&f).unwrap().len();
        assert!(n > WAITS / 2 && n < WAITS + 4096, "{n}");
        assert!(std::fs::read_to_string(&f).unwrap().lines().all(|l| Event::from_wire(l).is_some()));
        std::fs::remove_dir_all(&d).unwrap();
    }
}
