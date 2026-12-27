//! What the app's window shows, read beside it: its own thread reads the PC every second or two and tells the window
//! only when something it shows has changed. (The window is drawn again for every message it gets, so a message that says
//! "nothing new" cost a whole drawing each time, with nothing happening: red flag 19, no CPU at rest.)

use crate::conf::{Conf, FACES};
use crate::data::{now_secs, Data, Reader};
use crate::warn::{Hot, Watch};
use crate::{room, show};
use futures::channel::mpsc::{unbounded, UnboundedReceiver};
use serde_json::Value;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex, MutexGuard};

/// How often every face is read, for the small pictures (seconds).
const ALL_EVERY: u64 = 30;

/// One look at the PC.
#[derive(Debug, Clone)]
pub struct Look {
    /// later looks have higher numbers: one that waited while the window looked for itself is dropped
    pub seq: u64,
    pub conf: Conf,
    pub data: Data,
    pub hot: Option<Hot>,
    /// what the service says it shows (read_status)
    pub status: Value,
    /// seconds the app has been open on a page that follows the PC
    pub secs: u64,
    /// every face was read, not only the one shown
    pub all: bool,
}

pub struct Live {
    reader: Reader,
    watch: Watch,
    secs: u64,
    all_at: u64,
    seq: u64,
    last: Option<Look>,
    /// what the window shows of the last look
    sig: String,
}

impl Default for Live {
    fn default() -> Self {
        Live { reader: Reader::new(), watch: Watch::default(), secs: 0, all_at: 0, seq: 0, last: None, sig: String::new() }
    }
}

/// The service's word on what shows (only when it's fresh: red flag 18, never an old guess).
pub fn read_status() -> Value {
    if let Some(f) = std::env::var_os("HEARTH_COOLER_STATUS") {
        return std::fs::read_to_string(f).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null);
    }
    let v: Value = std::fs::read_to_string(show::status_file()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null);
    let at = v.get("at").and_then(|x| x.as_i64()).unwrap_or(0);
    if now_secs() * 1000 - at > 6000 {
        return Value::Null;
    }
    v
}

/// The face on the cooler now: what the service says, else the one whose turn it would be.
pub fn turn(status: &Value, c: &Conf, d: &Data, hot: bool, secs: u64) -> String {
    status.get("face").and_then(|f| f.as_str()).map(str::to_string).unwrap_or_else(|| show::pick(c, d, hot, secs).0)
}

fn sig(l: &Look, shows: Option<&str>) -> String {
    let mut data = l.data.clone();
    data.now /= 60;
    let mut status = l.status.clone();
    if let Some(o) = status.as_object_mut() {
        o.remove("at"); // when it was written: not shown
    }
    let face = shows.map(str::to_string).unwrap_or_else(|| turn(&l.status, &l.conf, &l.data, l.hot.is_some(), l.secs));
    // (Ithil's bubble and what she's doing change within a minute)
    format!("{:?}{:?}{:?}{}{}{}{}", l.conf, data, l.hot, status, face, room::says_now(&l.conf, &l.data), room::art_name(&l.conf, &l.data))
}

impl Live {
    /// Reads the PC for the face `shows` (None: the faces taking turns); every face with `all`, when the settings
    /// changed, and every 30 s.
    pub fn look(&mut self, c: &Conf, shows: Option<&str>, all: bool) -> Look {
        let all = all || self.secs >= self.all_at + ALL_EVERY || self.last.as_ref().map(|l| l.conf != *c).unwrap_or(true);
        let shown = match (shows, &self.last) {
            (Some(f), _) => f.to_string(),
            (None, Some(l)) => turn(&l.status, &l.conf, &l.data, l.hot.is_some(), l.secs),
            (None, None) => String::new(),
        };
        let want: Vec<&str> = if all { FACES.iter().map(|f| f.0).collect() } else { vec![shown.as_str(), "clock"] };
        let data = self.reader.read(&want);
        let hot = self.watch.check(c, &data).0;
        if all {
            self.all_at = self.secs;
        }
        self.seq += 1;
        let l = Look { seq: self.seq, conf: c.clone(), data, hot, status: read_status(), secs: self.secs, all };
        self.sig = sig(&l, shows);
        self.last = Some(l.clone());
        l
    }

    /// The next look, `every` seconds on: only when the window has something new to show.
    pub fn next(&mut self, c: &Conf, shows: Option<&str>, every: u64) -> Option<Look> {
        self.secs += every;
        let was = std::mem::take(&mut self.sig);
        let l = self.look(c, shows, false);
        (self.sig != was).then_some(l)
    }

    /// The window shows something of its own now: the next look is told whatever it says.
    pub fn forget(&mut self) {
        self.sig.clear();
    }
}

/// The reader the window and its thread share.
pub type Shared = Arc<Mutex<Live>>;

pub fn lock(s: &Shared) -> MutexGuard<'_, Live> {
    s.lock().unwrap_or_else(|p| p.into_inner())
}

/// What the window follows: another face or pace is another feed.
pub struct Feed {
    pub shows: Option<String>,
    pub every: u64,
    pub live: Shared,
}

impl Hash for Feed {
    fn hash<H: Hasher>(&self, h: &mut H) {
        self.shows.hash(h);
        self.every.hash(h);
    }
}

/// The looks with something new, for as long as the page is open (Subscription::run_with).
pub fn looks(f: &Feed) -> UnboundedReceiver<Look> {
    let (tx, rx) = unbounded();
    let (shows, every, live) = (f.shows.clone(), f.every, f.live.clone());
    let _ = std::thread::Builder::new().name("cooler-live".into()).spawn(move || loop {
        std::thread::sleep(std::time::Duration::from_secs(every));
        if tx.is_closed() {
            return;
        }
        let new = lock(&live).next(&Conf::load(), shows.as_deref(), every);
        if let Some(l) = new {
            if tx.unbounded_send(l).is_err() {
                return;
            }
        }
    });
    rx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_is_told_only_when_something_it_shows_changed() {
        let d = tempfile::tempdir().unwrap();
        let (fix, st) = (d.path().join("fix.json"), d.path().join("status.json"));
        let write = |cpu: f64, now: i64, face: &str, at: i64| {
            std::fs::write(&fix, format!("{{\"cpu\": {cpu}, \"gpu\": 55.0, \"now\": {now}, \"offsetMin\": 0, \"ithilAt\": 0}}")).unwrap();
            std::fs::write(&st, format!("{{\"face\": \"{face}\", \"at\": {at}}}")).unwrap();
        };
        std::env::set_var("HEARTH_COOLER_FIXTURE", &fix);
        std::env::set_var("HEARTH_COOLER_STATUS", &st);
        let mut c = Conf::default();
        let mut l = Live::default();
        write(42.0, 1796554380, "temps", 1000);
        assert!(l.look(&c, None, false).all, "the first look reads every face");
        // a minute at rest, the small pictures' time in it, the service writing its file again: nothing to draw
        for i in 0..30 {
            write(42.0, 1796554380 + i, "temps", 2000 + i);
            assert!(l.next(&c, None, 2).is_none(), "told with nothing new, look {i}");
        }
        write(43.0, 1796554380, "temps", 1000);
        assert_eq!(l.next(&c, None, 2).and_then(|x| x.data.cpu_t), Some(43.0), "a temperature");
        write(43.0, 1796554380, "clock", 1000);
        assert!(l.next(&c, None, 2).is_some(), "the next face");
        write(43.0, 1796554440, "clock", 1000);
        assert!(l.next(&c, None, 2).is_some(), "the next minute");
        assert!(l.next(&c, None, 2).is_none());
        c.unit_f = !c.unit_f;
        assert!(l.next(&c, None, 2).map(|x| x.all).unwrap_or(false), "a setting changed somewhere else: every face is read");
        l.forget();
        assert!(l.next(&c, None, 2).is_some(), "asked to say it whatever it is");
        let a = l.look(&c, Some("temps"), false).seq;
        assert!(l.look(&c, Some("temps"), false).seq > a);
        std::env::remove_var("HEARTH_COOLER_FIXTURE");
        std::env::remove_var("HEARTH_COOLER_STATUS");
    }
}
