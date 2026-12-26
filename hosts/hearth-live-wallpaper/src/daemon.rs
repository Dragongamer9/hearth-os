//! The one process that decides. It draws nothing and opens no wallpaper itself: it starts a player per screen in its
//! box, pauses them, and takes a wallpaper that keeps failing away, so the normal wallpaper shows (Mantel's own stays
//! underneath all the time: a player's surface is above it on the same background layer, so a crash only uncovers it).
//!
//! It's asked over a socket in the session's own folder, a JSON object a line, an answer a line (docs/LIVE-WALLPAPERS.md
//! lists them): state, play, stop, list, favorite, set, options, pause, retry, add, remove, restack, quit, and hold,
//! which lasts as long as its connection stays open.
use crate::cover::{self, Screens, Seen};
use crate::library::{Item, Library, clean_options, plain};
use crate::settings::Settings;
use crate::turns::{List, Turns};
use crate::{paths, sandbox, settings_file as sf, sys};
use frame_audio::OtherAudioMonitor;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashMap};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant, SystemTime};

const MAX_ASK: u64 = 256 * 1024;
const START: Duration = Duration::from_secs(60);
const SILENT: Duration = Duration::from_secs(30);
/// Two failures this close together and the wallpaper steps aside.
const CLOSE: Duration = Duration::from_secs(600);
/// More memory than this and a wallpaper steps aside (a game needs it more).
const MAX_MEMORY: u64 = 3 << 30;

enum Ev { Ask(Value, Sender<Value>), Hold(u64, Option<String>), Player(u64, Value), PlayerEnded(u64), Seen(Seen), Still(String, Value) }

struct Player {
    id: u64, item: Item, spec: Value, child: Child, input: Option<ChildStdin>, ready: bool, started: Instant, heard: Instant, told_pause: bool, told_sound: Value,
    stats: Value, notes: Vec<Value>, loaded: Value, error: Option<String>, boxed: bool,
}
impl Player {
    fn tell(&mut self, v: &Value) { if let Some(i) = &mut self.input { let _ = writeln!(i, "{v}"); let _ = i.flush(); } }
}
impl Drop for Player {
    fn drop(&mut self) {
        // Its input closing asks it to stop; it gets a moment, then it's ended (bwrap takes everything in the box along).
        self.input = None;
        for _ in 0..25 { if matches!(self.child.try_wait(), Ok(Some(_))) { return; } std::thread::sleep(Duration::from_millis(20)); }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
#[derive(Default)]
struct Screen { now: Option<Player>, next: Option<Player>, failed: Vec<Instant>, retry_at: Option<Instant> }

struct Daemon {
    tx: Sender<Ev>, settings: Settings, screens: Screens, sees_windows: bool, each: BTreeMap<String, Screen>, aside: Map<String, Value>, holds: HashMap<u64, String>,
    paused: bool, battery: bool, count: u64, stills: HashMap<String, Value>, told: Value, idle_since: Instant, memory_at: Instant, problems: BTreeMap<String, String>,
    turns: BTreeMap<String, Turns>, others: Option<OtherAudioMonitor>, others_heard: bool, again: u64,
}

/// The words for why a wallpaper is still.
fn why(code: &str) -> &'static str {
    match code {
        "you" => "You paused it.", "locked" => "The screen is locked.", "off" => "The screen is off.", "idle" => "Nobody has used the PC for a while.",
        "game" => "A game is running.", "fullscreen" => "A game or full-screen window is covering it.", "maximized" => "A window covers the whole screen.", "battery" => "The PC is running on battery.",
        _ => "Hearth is holding it still.",
    }
}
/// The person's switches for pausing.
#[derive(Clone, Copy)]
pub struct Rules { pub games: bool, pub covered: bool, pub battery: bool }
/// Why this screen's wallpaper is paused, the most important first. Locked and off always pause: nobody can see it.
pub fn pause_reason(you: bool, holds: &[&str], cover: Option<&'static str>, on_battery: bool, r: Rules) -> Option<&'static str> {
    if you { return Some("you"); }
    for h in ["locked", "off", "idle"] { if holds.contains(&h) { return Some(h); } }
    if holds.contains(&"game") && r.games { return Some("game"); }
    if holds.iter().any(|h| *h != "game") { return Some("held"); }
    match cover {
        Some("off") => return Some("off"),
        // A full-screen window is a game as far as the compositor can tell; it covers the whole screen too.
        Some("fullscreen") if r.games || r.covered => return Some("fullscreen"),
        Some(c) if c != "fullscreen" && r.covered => return Some(c),
        _ => {}
    }
    (on_battery && r.battery).then_some("battery")
}

impl Daemon {
    fn save_aside(&self) {
        let p = paths::state();
        if let Some(d) = p.parent() { let _ = std::fs::create_dir_all(d); }
        let _ = sf::write_json(&p, &json!({"stepped_aside": self.aside}));
    }
    /// What this screen plays now: its list's turn, else the one chosen.
    fn wanted(&self, screen: &str) -> Option<String> { self.turns.get(screen).and_then(|t| t.current().map(String::from)).or_else(|| self.settings.wanted(screen)) }
    fn spec(&self, screen: &str, it: &Item, assets: Option<&PathBuf>) -> Value {
        let mut o = it.preset.clone();
        o.extend(self.settings.options(&it.id));
        let of = |k: &str| self.settings.of(&it.id, k);
        json!({"type": it.kind, "file": it.file, "base": it.base, "screen": screen, "assets": assets.filter(|_| it.kind == "scene"), "options": o, "fps": self.settings.get("fps"), "scale": of("scale"),
               "speed": of("speed"), "mouse": of("mouse"), "network": it.kind == "web" && self.settings.online(&it.id), "again": self.again})
    }
    fn start(&mut self, item: Item, spec: Value) -> Result<Player, String> {
        let runtime = paths::runtime_root().ok_or("There's no desktop session here.")?;
        let me = std::env::current_exe().map_err(|e| e.to_string())?;
        let boxed = sandbox::works();
        if !boxed && item.kind == "web" { return Err("Web wallpapers only play inside a sandbox, and this PC can't make one (it needs the package bubblewrap).".into()); }
        let mut cmd = if boxed {
            let cache = paths::cache().join("box").join(paths::key(&item.path));
            paths::private_dir(&cache).map_err(|e| e.to_string())?;
            let mut read = vec![item.base.clone()];
            if let Some(a) = spec["assets"].as_str() { read.push(a.into()); }
            let mut c = Command::new("bwrap");
            c.args(sandbox::args(&sandbox::Cage { home: &paths::home(), runtime: &runtime, program: &me, read, cache: &cache, network: spec["network"] == json!(true), wayland: std::env::var("WAYLAND_DISPLAY").ok() })).arg(&me);
            c
        } else { Command::new(&me) };
        let mut child = cmd.arg("player").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::inherit()).spawn().map_err(|e| format!("The player couldn't start: {e}"))?;
        self.count += 1;
        let (id, tx) = (self.count, self.tx.clone());
        if let Some(out) = child.stdout.take() {
            std::thread::spawn(move || {
                // What a player says is as strange as its wallpaper: nothing endless is kept.
                let mut r = BufReader::new(out);
                loop {
                    let mut l = Vec::new();
                    match r.by_ref().take(MAX_ASK).read_until(b'\n', &mut l) { Ok(0) | Err(_) => break, Ok(_) => {} }
                    if let Some(v) = l.strip_prefix(b"HLW ").and_then(|j| serde_json::from_slice(j).ok()) && tx.send(Ev::Player(id, v)).is_err() { return; }
                }
                let _ = tx.send(Ev::PlayerEnded(id));
            });
        }
        let input = child.stdin.take();
        // It starts silent, and is told to be heard once it shows (settle), so two are never heard at once.
        let sound = json!({"volume": 0, "sound": false});
        let mut first = spec.clone();
        first["volume"] = json!(0);
        first["sound"] = json!(false);
        let mut p = Player { id, item, spec, child, input, ready: false, started: Instant::now(), heard: Instant::now(), told_pause: false, told_sound: sound, stats: Value::Null, notes: vec![], loaded: Value::Null, error: None, boxed };
        p.tell(&first);
        Ok(p)
    }
    fn failed(&mut self, screen: &str, item: &Item, reason: &str, for_good: bool) {
        eprintln!("hearth-live-wallpaper: {} on {screen}: {reason}", item.id);
        let s = self.each.entry(screen.into()).or_default();
        s.failed.retain(|t| t.elapsed() < CLOSE);
        s.failed.push(Instant::now());
        if s.failed.len() < 2 && !for_good { s.retry_at = Some(Instant::now() + Duration::from_secs(2)); return; }
        *s = Screen::default();
        let told = self.aside.insert(item.id.clone(), json!({"why": reason, "title": item.title, "when": chrono::Local::now().to_rfc3339()})).is_some();
        self.save_aside();
        if !told {
            let text = format!("“{}” stopped working, so your normal wallpaper is showing. {}", item.title, plain(reason, 200));
            std::thread::spawn(move || { let _ = Command::new("notify-send").args(["-a", "Live wallpapers", "Live wallpaper", &text]).stdout(Stdio::null()).stderr(Stdio::null()).status(); });
        }
    }
    /// Makes every screen play what it should.
    fn arrange(&mut self) {
        let (now, names): (_, Vec<String>) = (SystemTime::now(), self.screens.keys().cloned().collect());
        self.each.retain(|k, _| self.screens.contains_key(k));
        self.turns.retain(|k, _| self.screens.contains_key(k) && self.settings.list(k).is_some());
        for n in &names { if let Some(l) = self.settings.list(n) { self.turns.entry(n.clone()).or_insert_with(|| Turns::new(l.clone(), now)).follow(&l, now); } }
        let mut lib = None;
        self.problems.clear();
        for n in names {
            let Some(want) = self.wanted(&n).filter(|id| !self.aside.contains_key(id)) else { self.each.insert(n, Screen::default()); continue };
            let lib = lib.get_or_insert_with(|| Library::new(&paths::home()));
            let item = match lib.find(&want).and_then(|i| match &i.why_not { Some(w) => Err(w.clone()), None => Ok(i) }) {
                Ok(i) => i,
                Err(e) => { self.each.insert(n.clone(), Screen::default()); self.problems.insert(n, e); continue; }
            };
            let spec = self.spec(&n, &item, lib.assets.as_ref());
            let s = self.each.entry(n.clone()).or_default();
            if s.retry_at.is_some_and(|t| t > Instant::now()) { continue; }
            s.retry_at = None;
            if s.next.as_ref().or(s.now.as_ref()).is_some_and(|p| p.spec == spec) { continue; }
            // A web page takes new options as it runs; the others start again and take over when they show a picture.
            if s.next.is_none() && let Some(p) = s.now.as_mut().filter(|p| p.item.kind == "web" && same_but_options(&p.spec, &spec)) {
                let of = |v: &Value| v["options"].as_object().cloned().unwrap_or_default();
                let (was, is) = (of(&p.spec), of(&spec));
                // The ones that changed, and the ones put back to what its maker chose.
                let mut new: Map<String, Value> = item.options.iter().filter_map(|o| Some((o["name"].as_str()?.to_string(), o["default"].clone()))).filter(|(k, _)| was.contains_key(k) && !is.contains_key(k)).collect();
                new.extend(is.into_iter().filter(|(k, v)| was.get(k) != Some(v)));
                p.tell(&json!({"cmd": "options", "values": new}));
                p.spec = spec;
                continue;
            }
            s.next = None;
            match self.start(item.clone(), spec) { Ok(p) => self.each.entry(n).or_default().next = Some(p), Err(e) => self.failed(&n, &item, &e, true) }
        }
        self.settle();
    }
    fn on(&self, k: &str) -> bool { self.settings.get(k) == json!(true) }
    fn reason(&self, screen: &str) -> Option<&'static str> {
        let h: Vec<&str> = self.holds.values().map(String::as_str).collect();
        pause_reason(self.paused, &h, self.screens.get(screen).copied().flatten(), self.battery, Rules { games: self.on("pause_in_games"), covered: self.on("pause_when_covered"), battery: self.on("pause_on_battery") })
    }
    /// Tells each player whether to move and be heard. One is heard at a time: the first that isn't paused.
    fn settle(&mut self) {
        let reasons: HashMap<String, bool> = self.each.keys().map(|n| (n.clone(), self.reason(n).is_some())).collect();
        let wants_sound = self.each.iter().any(|(n, s)| !reasons[n] && s.now.as_ref().is_some_and(|p| p.item.kind != "picture" && self.settings.of(&p.item.id, "sound") == json!(true)));
        // Listening for other programs' sound costs a little: only while a wallpaper could be heard.
        if wants_sound && self.on("quiet_for_others") { if self.others.is_none() { self.others = Some(OtherAudioMonitor::start_ignoring(vec!["hearth-live-wallpaper".into()])); } }
        else { self.others = None; self.others_heard = false; }
        let mut heard = self.others_heard;
        for (n, s) in &mut self.each {
            let Some(p) = s.now.as_mut().filter(|p| p.ready) else { continue };
            let pause = reasons[n];
            let on = !pause && !heard && p.item.kind != "picture" && self.settings.of(&p.item.id, "sound") == json!(true);
            heard |= on;
            let sound = json!({"volume": self.settings.of(&p.item.id, "volume"), "sound": on});
            if sound != p.told_sound { let mut m = sound.clone(); m["cmd"] = json!("sound"); p.tell(&m); p.told_sound = sound; }
            if pause != p.told_pause { p.tell(&json!({"cmd": "pause", "on": pause})); p.told_pause = pause; p.heard = Instant::now(); p.stats = Value::Null; }
        }
        self.publish();
    }
    fn still(&self, p: &Player) -> Value { self.stills.get(&still_key(&p.item, &p.spec)).cloned().unwrap_or(Value::Null) }
    /// The file Mantel watches (paths::shown): which screens show a live wallpaper, its color and still picture.
    fn publish(&mut self) {
        let mut m = Map::new();
        for (n, s) in &self.each {
            if let Some(p) = s.now.as_ref().filter(|p| p.ready) {
                let st = self.still(p);
                let color = if self.settings.of(&p.item.id, "colors") == json!(true) { st["color"].clone() } else { Value::Null };
                m.insert(n.clone(), json!({"id": p.item.id, "title": p.item.title, "type": p.item.kind, "color": color, "still": st["path"], "paused": self.reason(n)}));
            }
        }
        let v = json!({"pid": std::process::id(), "screens": m});
        if v == self.told { return; }
        if let (Some(to), Some(d)) = (paths::shown(), paths::runtime()) {
            let t = d.join("shown.tmp");
            if std::fs::write(&t, format!("{v}\n")).and_then(|()| std::fs::rename(&t, to)).is_ok() { self.told = v; }
        }
    }
    fn picture(&mut self, item: &Item, spec: &Value) {
        let key = still_key(item, spec);
        if self.stills.contains_key(&key) { return; }
        let dir = paths::cache().join("stills");
        let (png, about) = (dir.join(format!("{key}.png")), dir.join(format!("{key}.json")));
        let kept = std::fs::read(&about).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).filter(|v| v["color"].is_string());
        if let Some(mut v) = kept { v["path"] = if png.is_file() { json!(png) } else { Value::Null }; self.stills.insert(key, v); return; }
        if !sandbox::works() { return; }
        self.stills.insert(key.clone(), Value::Null);
        let (tx, item, spec) = (self.tx.clone(), item.clone(), spec.clone());
        std::thread::spawn(move || {
            // Not while the wallpaper itself is still settling in.
            std::thread::sleep(Duration::from_secs(4));
            if let Some(mut v) = make_picture(&item, &spec) {
                let _ = paths::private_dir(&dir);
                let from = paths::cache().join("box").join(paths::key(&item.path)).join("still.png");
                v["path"] = if v["picture"] == json!(true) && std::fs::rename(&from, &png).is_ok() { json!(png) } else { Value::Null };
                let _ = std::fs::write(&about, v.to_string());
                tidy(&dir);
                let _ = tx.send(Ev::Still(key, v));
            }
        });
    }
    /// Which screen a player is on, and whether it's still waiting to take over.
    fn player(&self, id: u64) -> Option<(String, bool)> {
        let is = |p: &Option<Player>| p.as_ref().is_some_and(|p| p.id == id);
        self.each.iter().find_map(|(n, s)| if is(&s.now) { Some((n.clone(), false)) } else { is(&s.next).then(|| (n.clone(), true)) })
    }
    fn heard(&mut self, id: u64, v: Value) {
        let Some((n, next)) = self.player(id) else { return };
        let Some(s) = self.each.get_mut(&n) else { return };
        let Some(p) = (if next { s.next.as_mut() } else { s.now.as_mut() }) else { return };
        p.heard = Instant::now();
        match v["ev"].as_str() {
            Some("ready") => {
                p.ready = true;
                let (item, spec) = (p.item.clone(), p.spec.clone());
                if next { s.now = s.next.take(); }   // the new one shows: the old one goes
                self.picture(&item, &spec);
                self.settle();
            }
            Some("stats") => p.stats = v,
            Some("loaded") => p.loaded = v,
            Some("note") => if p.notes.len() < 10 { p.notes.push(json!(plain(v["text"].as_str().unwrap_or(""), 300))) },
            Some("gone") => p.error = Some(String::new()),
            Some("error") => p.error = Some(plain(v["text"].as_str().unwrap_or("It stopped."), 400)),
            _ => {}
        }
    }
    fn ended(&mut self, id: u64) {
        let Some((n, next)) = self.player(id) else { return };
        let Some(s) = self.each.get_mut(&n) else { return };
        let Some(p) = (if next { s.next.take() } else { s.now.take() }) else { return };
        let (item, e) = (p.item.clone(), p.error.clone());
        drop(p);
        // (an empty reason: its screen went, which the watcher tells)
        if e.as_deref() != Some("") { self.failed(&n, &item, e.as_deref().unwrap_or("The player stopped without a word."), false); }
        self.publish();
    }
    fn look_after(&mut self) {
        let battery = sys::on_battery();
        let others = self.others.as_ref().is_some_and(OtherAudioMonitor::is_other_app_playing);
        let mut settle = battery != self.battery || others != self.others_heard;
        (self.battery, self.others_heard) = (battery, others);
        let now = SystemTime::now();
        // A list waits while nobody can see it: the next one is there when they're back.
        let seen: Vec<String> = self.turns.keys().filter(|n| self.reason(n).is_none_or(|r| r == "battery")).cloned().collect();
        let mut change = seen.iter().fold(false, |c, n| self.turns.get_mut(n).is_some_and(|t| t.tick(now)) || c);
        let mut bad = Vec::new();
        let measure = self.memory_at.elapsed() >= Duration::from_secs(15);
        if measure { self.memory_at = Instant::now(); }
        for (n, s) in &self.each {
            change |= s.retry_at.is_some_and(|t| t <= Instant::now());
            for p in s.now.iter().chain(&s.next) {
                let why = if !p.ready && p.started.elapsed() > START { "It took over a minute to show anything." }
                    else if p.ready && !p.told_pause && p.item.kind != "picture" && p.heard.elapsed() > SILENT { "It stopped answering." }
                    else if measure && !p.told_pause && sys::usage(p.child.id()).memory > MAX_MEMORY { "It used more than 3 GB of memory." } else { continue };
                bad.push((n.clone(), p.id, p.item.clone(), why));
            }
        }
        for (n, id, item, why) in bad {
            if let Some(s) = self.each.get_mut(&n) { if s.now.as_ref().is_some_and(|p| p.id == id) { s.now = None; } if s.next.as_ref().is_some_and(|p| p.id == id) { s.next = None; } }
            self.failed(&n, &item, why, false);
            settle = true;
        }
        if change { self.arrange(); } else if settle { self.settle(); }
    }
    fn state(&self) -> Value {
        let mut m = Map::new();
        for n in self.screens.keys() {
            let s = self.each.get(n);
            let want = self.wanted(n);
            let mut v = json!({"wanted": want, "playing": false});
            if let Some(p) = s.and_then(|s| s.now.as_ref()).filter(|p| p.ready) {
                let (u, r, st) = (sys::usage(p.child.id()), self.reason(n), self.still(p));
                v = json!({"wanted": want, "playing": true, "id": p.item.id, "title": p.item.title, "type": p.item.kind, "paused": r, "paused_why": r.map(why), "fps": p.stats["fps"], "stats": p.stats,
                    "loaded": p.loaded, "memory": u.memory, "cpu_seconds": u.cpu, "gpu_seconds": u.gpu, "sandboxed": p.boxed, "network": p.spec["network"], "sound": p.told_sound["sound"], "notes": p.notes,
                    "missing": p.item.missing, "color": st["color"], "still": st["path"]});
            }
            else if let Some(a) = want.as_ref().and_then(|w| self.aside.get(w)) { v["stepped_aside"] = a.clone(); }
            else if let Some(e) = self.problems.get(n) { v["problem"] = json!(e); }
            v["starting"] = json!(s.is_some_and(|s| s.next.is_some()));
            if let (Some(t), Some(l)) = (self.turns.get(n), self.settings.list(n)) { v["list"] = json!({"items": l.items, "minutes": l.minutes, "shuffle": l.shuffle, "coming": t.coming().iter().map(|(i, w)| json!({"id": i, "at": w})).collect::<Vec<_>>()}); }
            m.insert(n.clone(), v);
        }
        json!({"ok": true, "running": true, "screens": m, "settings": self.settings.json(), "favorites": self.settings.favorites(), "settings_unreadable": self.settings.unreadable, "paused_by_you": self.paused,
               "on_battery": self.battery, "others_playing": self.others_heard, "sees_windows": self.sees_windows, "stepped_aside": self.aside, "sandbox": sandbox::works()})
    }
    fn forgive(&mut self, id: Option<&str>) {
        let had = self.aside.len();
        match id { Some(i) => { self.aside.remove(i); } None => self.aside.clear() }
        if self.aside.len() != had { self.save_aside(); }
        for s in self.each.values_mut() { s.failed.clear(); s.retry_at = None; }
    }
    fn ask(&mut self, a: &Value) -> Result<Value, String> {
        let id = a["id"].as_str();
        let screen = a["screen"].as_str().filter(|s| !s.is_empty());
        if let Some(n) = screen.filter(|n| !self.screens.contains_key(*n)) { return Err(format!("There's no screen called {}.", plain(n, 40))); }
        let find = |i: Option<&str>| Library::new(&paths::home()).find(i.ok_or("Which wallpaper?")?);
        let playable = |i: Option<&str>| find(i).and_then(|it| match it.why_not { Some(w) => Err(w), None => Ok(it) });
        match a["do"].as_str().unwrap_or("") {
            "state" => return Ok(self.state()),
            "play" => { let it = playable(id)?; self.settings.play(screen, Some(&it.id))?; self.forgive(Some(&it.id)); self.paused = false; }
            "stop" => self.settings.play(screen, None)?,
            "list" => {
                let n = screen.ok_or("Which screen?")?;
                match a["items"].as_array() {
                    None => self.settings.set_list(n, None)?,
                    Some(v) => {
                        let mut items = Vec::new();
                        for i in v { let it = playable(i.as_str())?; items.push(it.id); }
                        for i in &items { self.forgive(Some(i)); }
                        self.settings.set_list(n, Some(&List { items, minutes: a["minutes"].as_u64().unwrap_or(30), shuffle: a["shuffle"].as_bool().unwrap_or(false) }))?;
                    }
                }
            }
            "favorite" => { let i = find(id)?.id; self.settings.favorite(&i, a["on"].as_bool().ok_or("On or off?")?)?; return Ok(json!({"ok": true})); }
            "retry" => self.forgive(None),
            "set" => { let v = a["values"].as_object().ok_or("What should change?")?; let i = match id { Some(_) => Some(find(id)?.id), None => None }; self.settings.set(i.as_deref(), v)?; }
            "options" => {
                let it = find(id)?;
                match &a["values"] { Value::Null => self.settings.set_options(&it.id, None)?, Value::Object(v) => { let v = clean_options(&it, v)?; self.settings.set_options(&it.id, Some(&v))?; } _ => return Err("What should change?".into()) }
            }
            "pause" => { self.paused = a["on"].as_bool().ok_or("On or off?")?; self.settle(); return Ok(json!({"ok": true})); }
            "add" => { let it = find(a["path"].as_str())?; self.settings.add(&it.id, true)?; return Ok(json!({"ok": true, "wallpaper": it.json()})); }
            "remove" => { self.settings.add(a["path"].as_str().ok_or("Which one?")?, false)?; return Ok(json!({"ok": true})); }
            // Mantel started again: its wallpaper is a new surface, above ours. New players go above it.
            "restack" => self.again += 1,
            x => return Err(format!("The player doesn't know how to do {}.", plain(x, 40))),
        }
        self.arrange();
        Ok(json!({"ok": true}))
    }
}
fn same_but_options(a: &Value, b: &Value) -> bool { let mut c = a.clone(); c["options"] = b["options"].clone(); &c == b }
fn still_key(i: &Item, spec: &Value) -> String {
    let when = i.file.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
    paths::hash(format!("{}|{when}|{}", i.path.display(), spec["options"]).as_bytes())
}
/// The newest 60 pictures are kept (each has two files).
fn tidy(dir: &std::path::Path) {
    let mut v: Vec<_> = std::fs::read_dir(dir).into_iter().flatten().flatten().filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path()))).collect();
    v.sort();
    for (_, p) in v.iter().rev().skip(120) { let _ = std::fs::remove_file(p); }
}
fn make_picture(item: &Item, spec: &Value) -> Option<Value> {
    let (runtime, me) = (paths::runtime_root()?, std::env::current_exe().ok()?);
    let cache = paths::cache().join("box").join(paths::key(&item.path));
    paths::private_dir(&cache).ok()?;
    let mut read = vec![item.base.clone()];
    read.extend(item.preview.clone());
    if let Some(a) = spec["assets"].as_str() { read.push(a.into()); }
    let mut c = Command::new("bwrap").args(sandbox::args(&sandbox::Cage { home: &paths::home(), runtime: &runtime, program: &me, read, cache: &cache, network: false, wayland: None })).arg(&me).arg("still")
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let ask = json!({"type": item.kind, "file": item.file, "preview": item.preview, "assets": spec["assets"], "options": spec["options"], "out": cache.join("still.png")});
    if let Some(mut i) = c.stdin.take() { let _ = writeln!(i, "{ask}"); }
    let out = c.stdout.take();
    let reader = std::thread::spawn(move || { let mut s = Vec::new(); if let Some(o) = out { let _ = o.take(MAX_ASK).read_to_end(&mut s); } String::from_utf8_lossy(&s).into_owned() });
    let t = Instant::now();
    while matches!(c.try_wait(), Ok(None)) { if t.elapsed() > Duration::from_secs(90) { let _ = c.kill(); } std::thread::sleep(Duration::from_millis(100)); }
    let _ = c.wait();
    reader.join().ok()?.lines().filter_map(|l| serde_json::from_str::<Value>(l.strip_prefix("HLW ")?).ok()).find(|v| v["ev"] == json!("still"))
}

/// One connection: questions answered in turn, or a hold that lasts as long as it does.
fn serve(c: UnixStream, n: u64, tx: &Sender<Ev>) {
    let Ok(mut w) = c.try_clone() else { return };
    let mut r = BufReader::new(c);
    loop {
        let mut l = String::new();
        match r.by_ref().take(MAX_ASK).read_line(&mut l) { Ok(0) | Err(_) => return, Ok(_) => {} }
        if !l.ends_with('\n') { return; }
        let v: Value = match serde_json::from_str(&l) { Ok(v) => v, Err(_) => { let _ = writeln!(w, "{}", json!({"ok": false, "error": "That isn't JSON."})); return; } };
        if v["do"] == json!("hold") {
            let _ = tx.send(Ev::Hold(n, Some(plain(v["why"].as_str().unwrap_or("held"), 40))));
            let _ = writeln!(w, "{}", json!({"ok": true}));
            let mut b = [0u8; 64];
            while matches!(r.read(&mut b), Ok(x) if x > 0) {}
            let _ = tx.send(Ev::Hold(n, None));
            return;
        }
        let (a, b) = channel();
        if tx.send(Ev::Ask(v, a)).is_err() { return; }
        let Ok(answer) = b.recv() else { return };
        if writeln!(w, "{answer}").is_err() { return; }
    }
}

/// Runs until nothing is to be played, or the desktop goes.
pub fn run() -> Result<(), String> {
    use std::os::fd::AsRawFd;
    let dir = paths::runtime().ok_or("There's no desktop session here (XDG_RUNTIME_DIR isn't set).")?;
    paths::private_dir(&dir).map_err(|e| e.to_string())?;
    let lock = std::fs::File::create(dir.join("lock")).map_err(|e| e.to_string())?;
    // SAFETY: flock on a file this process owns and keeps open until it ends.
    if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 { return Ok(()); }   // one is running already
    let (tx, rx): (Sender<Ev>, Receiver<Ev>) = channel();
    let (st, sr) = channel();
    std::thread::spawn(move || cover::watch(st));
    // The screens first: a question asked at once is answered knowing them.
    let first = sr.recv_timeout(Duration::from_secs(10)).map_err(|_| "The desktop didn't answer.")?;
    let sock = dir.join("socket");
    let _ = std::fs::remove_file(&sock);
    let listener = UnixListener::bind(&sock).map_err(|e| e.to_string())?;
    let t = tx.clone();
    std::thread::spawn(move || for (n, c) in listener.incoming().flatten().enumerate() { let t = t.clone(); std::thread::spawn(move || serve(c, n as u64, &t)); });
    let t = tx.clone();
    std::thread::spawn(move || for s in std::iter::once(first).chain(sr) { if t.send(Ev::Seen(s)).is_err() { return; } });
    let aside = sf::read_json(&paths::state())["stepped_aside"].as_object().cloned().unwrap_or_default();
    let mut d = Daemon { tx, settings: Settings::load(paths::settings()), screens: Screens::new(), sees_windows: false, each: BTreeMap::new(), aside, holds: HashMap::new(), paused: false, battery: sys::on_battery(),
        count: 0, stills: HashMap::new(), told: Value::Null, idle_since: Instant::now(), memory_at: Instant::now(), problems: BTreeMap::new(), turns: BTreeMap::new(), others: None, others_heard: false, again: 0 };
    let mut looked = Instant::now();
    let r = loop {
        let busy = d.others.is_some() || d.each.values().any(|s| s.next.is_some() || s.retry_at.is_some());
        let every = Duration::from_secs(if busy { 1 } else { 5 });
        match rx.recv_timeout(every.saturating_sub(looked.elapsed())) {
            Ok(Ev::Ask(v, a)) => {
                if v["do"] == json!("quit") { let _ = a.send(json!({"ok": true})); std::thread::sleep(Duration::from_millis(100)); break Ok(()); }
                let _ = a.send(d.ask(&v).unwrap_or_else(|e| json!({"ok": false, "error": e})));
            }
            Ok(Ev::Hold(n, w)) => { match w { Some(w) => { d.holds.insert(n, w); } None => { d.holds.remove(&n); } } d.settle(); }
            Ok(Ev::Player(id, v)) => d.heard(id, v),
            Ok(Ev::PlayerEnded(id)) => d.ended(id),
            Ok(Ev::Still(k, v)) => { d.stills.insert(k, v); d.publish(); }
            Ok(Ev::Seen(Seen::Screens { screens, can_see_windows })) => {
                let same = screens.keys().eq(d.screens.keys());
                d.screens = screens;
                d.sees_windows = can_see_windows;
                if same { d.settle(); } else { d.arrange(); }
            }
            Ok(Ev::Seen(Seen::Gone(e))) => break Err(format!("The desktop went away ({e}).")),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break Ok(()),
        }
        if looked.elapsed() >= every { looked = Instant::now(); d.look_after(); }
        if d.settings.anything() { d.idle_since = Instant::now(); }
        // Nothing chosen: no process stays behind.
        if d.idle_since.elapsed() > Duration::from_secs(60) { break Ok(()); }
    };
    d.each.clear();
    if let Some(f) = paths::shown() { let _ = std::fs::remove_file(f); }
    let _ = std::fs::remove_file(&sock);
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    const ALL: Rules = Rules { games: true, covered: true, battery: true };
    #[test]
    fn pausing_follows_the_switches() {
        let p = |h: &[&str], c, b| pause_reason(false, h, c, b, ALL);
        assert_eq!(p(&[], None, false), None);
        assert_eq!(p(&[], Some("fullscreen"), true), Some("fullscreen"));
        assert_eq!(p(&["idle", "locked"], None, false), Some("locked"));
        assert_eq!(p(&["game"], None, false), Some("game"));
        assert_eq!(p(&["something new"], None, false), Some("held"));
        assert_eq!(p(&[], None, true), Some("battery"));
        assert_eq!(pause_reason(false, &[], None, true, Rules { battery: false, ..ALL }), None, "kept moving on battery when chosen");
        assert_eq!(pause_reason(false, &["game"], None, false, Rules { games: false, ..ALL }), None);
        assert_eq!(pause_reason(false, &[], Some("maximized"), false, Rules { covered: false, ..ALL }), None);
        assert_eq!(pause_reason(false, &[], Some("fullscreen"), false, Rules { covered: false, ..ALL }), Some("fullscreen"));
        let none = Rules { games: false, covered: false, battery: false };
        assert_eq!(pause_reason(false, &[], Some("fullscreen"), true, none), None);
        assert_eq!(pause_reason(false, &[], Some("off"), false, none), Some("off"), "a screen that's off always pauses");
        assert_eq!(pause_reason(false, &["locked"], None, false, none), Some("locked"));
        assert_eq!(pause_reason(true, &["locked"], None, true, ALL), Some("you"));
    }
    #[test]
    fn a_web_page_only_starts_again_when_more_than_its_options_changed() {
        let a = json!({"fps": 30, "options": {"x": 1}});
        assert!(same_but_options(&a, &json!({"fps": 30, "options": {}})));
        assert!(!same_but_options(&a, &json!({"fps": 60, "options": {"x": 1}})));
    }
}
