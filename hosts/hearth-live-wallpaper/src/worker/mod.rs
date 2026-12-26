//! A player: one wallpaper on one screen, in its box (sandbox.rs). It's told what to do on its standard input and tells
//! how it's doing on its standard output, a JSON object a line, the lines starting with "HLW " (a library may print too).
//!
//! In: the wallpaper first ({"type", "file", "base", "screen", "assets", "options", "fps", "scale", "speed", "volume",
//! "sound", "paused"}), then {"cmd": "pause", "on"}, {"cmd": "sound", "volume", "sound"}, {"cmd": "options", "values"}.
//! The input closing means stop. Out: {"ev": "ready"}, {"ev": "stats", ..}, {"ev": "note", "text"}, {"ev": "gone"},
//! {"ev": "error", "text"}.
mod scene;
mod video;
mod web;

use frame_desktop_host::{DesktopHost, DesktopHostConfig, PausePolicy};
use serde_json::{Map, Value, json};
use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

pub fn tell(v: Value) {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "HLW {v}");
    let _ = out.flush();
}

pub struct Spec {
    pub kind: String, pub file: PathBuf, pub base: PathBuf, pub screen: String, pub assets: Option<PathBuf>, pub options: Map<String, Value>,
    pub fps: u32, pub scale: String, pub speed: f32, pub volume: u8, pub sound: bool, pub paused: bool, pub mouse: bool,
}
impl Spec {
    fn read(v: &Value) -> Result<Self, String> {
        let s = |k: &str| v[k].as_str().map(String::from).ok_or_else(|| format!("no {k}"));
        Ok(Self {
            kind: s("type")?, file: s("file")?.into(), base: s("base")?.into(), screen: s("screen")?, assets: v["assets"].as_str().map(PathBuf::from),
            options: v["options"].as_object().cloned().unwrap_or_default(), fps: v["fps"].as_u64().unwrap_or(30).clamp(10, 240) as u32,
            scale: s("scale").unwrap_or_else(|_| "fill".into()), speed: v["speed"].as_f64().unwrap_or(1.0).clamp(0.25, 2.0) as f32,
            volume: v["volume"].as_u64().unwrap_or(50).min(100) as u8, sound: v["sound"].as_bool().unwrap_or(false), paused: v["paused"].as_bool().unwrap_or(false), mouse: v["mouse"].as_bool().unwrap_or(true),
        })
    }
}

/// What the player was last told.
pub struct Told { rx: Receiver<Option<Value>>, pub paused: bool, pub volume: u8, pub sound: bool, pub options: Option<Map<String, Value>>, pub stop: bool }
impl Told {
    fn take(&mut self, m: Option<Value>) {
        let Some(m) = m else { self.stop = true; return };
        match m["cmd"].as_str() {
            Some("pause") => self.paused = m["on"].as_bool().unwrap_or(self.paused),
            Some("sound") => { self.volume = m["volume"].as_u64().unwrap_or(0).min(100) as u8; self.sound = m["sound"].as_bool().unwrap_or(false); }
            Some("options") => self.options = m["values"].as_object().cloned(),
            Some("stop") => self.stop = true,
            _ => {}
        }
    }
    pub fn now(&mut self) { while let Ok(m) = self.rx.try_recv() { self.take(m); } }
    /// Sleeps until told something, at most `t`.
    pub fn wait(&mut self, t: Duration) {
        match self.rx.recv_timeout(t) { Ok(m) => self.take(m), Err(RecvTimeoutError::Disconnected) => self.stop = true, Err(RecvTimeoutError::Timeout) => {} }
        self.now();
    }
}

/// Every two seconds: how many pictures were drawn and how long each took.
pub struct Meter { since: Instant, drawn: u32, total: Duration, worst: Duration }
impl Default for Meter { fn default() -> Self { Self { since: Instant::now(), drawn: 0, total: Duration::ZERO, worst: Duration::ZERO } } }
impl Meter {
    pub fn drew(&mut self, took: Duration) { self.drawn += 1; self.total += took; self.worst = self.worst.max(took); }
    pub fn beat(&mut self, extra: impl FnOnce() -> Value) {
        let t = self.since.elapsed();
        if t < Duration::from_secs(2) { return; }
        let mut v = json!({"ev": "stats", "fps": null});
        if self.drawn > 0 {
            let ms = |d: Duration| (d.as_secs_f64() * 100_000.0).round() / 100.0;
            v["fps"] = json!((f64::from(self.drawn) / t.as_secs_f64() * 10.0).round() / 10.0);
            v["frame_ms"] = json!(ms(self.total / self.drawn));
            v["frame_ms_worst"] = json!(ms(self.worst));
        }
        if let (Some(v), Value::Object(e)) = (v.as_object_mut(), extra()) { v.extend(e); }
        tell(v);
        *self = Self::default();
    }
}

fn host(screen: &str) -> Result<DesktopHost, String> {
    // Pausing is decided outside the box (daemon.rs), where the windows, the lock and the battery are known.
    DesktopHost::new(DesktopHostConfig { pause_policy: PausePolicy::disabled(), enable_raw_mouse_input: false, target_monitor: Some(screen.into()), start_hidden: true, ..DesktopHostConfig::default() })
        .map_err(|e| format!("The wallpaper couldn't get a place on the screen {screen}: {e}"))
}

/// Runs a player until it's told to stop. The exit code: 0 stopped or its screen went, 1 it failed (said why).
pub fn run() -> i32 {
    std::panic::set_hook(Box::new(|p| tell(json!({"ev": "error", "text": format!("The player crashed: {p}")}))));
    // SAFETY: plain system calls on this process; a player is the first thing to go when memory runs out, before a game.
    unsafe { libc::nice(5); }
    let _ = std::fs::write("/proc/self/oom_score_adj", "900");
    let mut first = String::new();
    let spec = match std::io::stdin().lock().read_line(&mut first).map_err(|e| e.to_string()).and_then(|_| serde_json::from_str::<Value>(&first).map_err(|e| e.to_string())).and_then(|v| Spec::read(&v)) {
        Ok(s) => s,
        Err(e) => { tell(json!({"ev": "error", "text": format!("The player wasn't told what to play ({e}).")})); return 1; }
    };
    if spec.kind == "web" {
        // SAFETY: nothing has started a thread yet.
        unsafe { frame_web::isolate_audio_streams(); }
    }
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for l in std::io::stdin().lock().lines() { let Ok(l) = l else { break }; if let Ok(v) = serde_json::from_str(&l) && tx.send(Some(v)).is_err() { return; } }
        let _ = tx.send(None);
    });
    let mut told = Told { rx, paused: spec.paused, volume: spec.volume, sound: spec.sound, options: None, stop: false };
    let r = match spec.kind.as_str() { "video" | "picture" => video::run(&spec, &mut told), "scene" => scene::run(&spec, &mut told), "web" => web::run(&spec, &mut told), k => Err(format!("Hearth can't play {k}.")) };
    match r { Ok(()) => 0, Err(e) => { tell(json!({"ev": "error", "text": e})); 1 } }
}
