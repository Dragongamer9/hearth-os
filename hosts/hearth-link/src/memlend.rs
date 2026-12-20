//! Hearth Memory over Hearth Link (board 3 of docs/mockups/hearth-memory, checklist docs/mockups/checklists/hearth-memory.md):
//! your own devices keeping each other's caches, and lending memory for them.
//!
//! What goes over the network: only caches that can be lost and remade, never a running program's memory (a Wi-Fi drop
//! would freeze the device): shader caches (Steam's per-game shadercache folders, Mesa's and Nvidia's own), Hearth's
//! download cache, and AI model files (Ollama's). They travel with Hearth Link's own copy engine (xfer.rs): only your
//! own devices (`Rel::Mine`, checked on both sides), end to end encrypted, only changed files sent.
//!
//! The lender ("This device lends memory", Hearth Memory's ~/.config/nimbus/memory.json `lend`, `lendGb`) keeps them in
//! its RAM (/dev/shm/hearth-lent-<uid>, a memory file system), up to the amount you picked, and only while it's plugged
//! in and no game is running on it. A game starting on it takes that memory back first: everything lent is let go at
//! once (it can all be remade) and the devices that kept caches there are told by their next look.
//!
//! The device that keeps its caches there ("This device keeps caches on others", `cachesOnOthers`; on the device picked
//! in "Send heavy work to", `sendTo`, else the first of yours that lends) offers them every few hours when no game is
//! running, never over mobile data or a hotspot unless you said Ask and pressed Send now (`mobile`). When one of its
//! caches is gone (cleared, or a game reinstalled) it comes back from the lender instead of being remade; if the link
//! is down it's made again on the device itself, as always. Devices with the same graphics also get each other's
//! shader caches for games they have, overnight (1 to 5 AM) or while the lender is idle: a new game's shaders built
//! once, on whichever device played it first.
//!
//! Between devices: memory.info, memory.offer {what, size, gpu, paths}, memory.held, memory.shared {gpu}.
//! From the app: memory.status, memory.send.now, memory.back.
//! Copies: memcache:<what> (from the device, into the lender's RAM), memlent:<what>:<i> and memlent:shared:<dev>:<i>
//! (from the lender, back into the device's own cache folder).

use crate::node::Node;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

pub const KINDS: &[(&str, &str)] = &[("shader", "Shader caches"), ("downloads", "Texture and download caches"), ("models", "AI model files")];
/// Where a cache may be put back on a device (relative to its home folder): nothing else is ever written.
pub const ALLOWED: &[&str] = &[".local/share/Steam/steamapps/shadercache/", ".steam/steam/steamapps/shadercache/", ".cache/mesa_shader_cache", ".cache/nvidia/", ".cache/hearth/", ".ollama/models"];
const OFFER_EVERY_MS: u64 = 6 * 3600 * 1000;
const BACK_EVERY: Duration = Duration::from_secs(600);
const GB: u64 = 1 << 30;

#[derive(Default)]
struct Mem {
    events: Vec<Value>,
    last_offer: u64,
    send_now: bool,
    link: Option<(Instant, Value)>,
    last_back: Option<Instant>,
    last_shared: Option<Instant>,
    took_back: bool,
    /// this module started the local AI address (Ithil's model sent to the keeper), so it stops it too
    ai_ours: bool,
    /// the last "time here vs there" for Ithil's model
    compare: Value,
}

fn mem() -> &'static Mutex<Mem> {
    static M: OnceLock<Mutex<Mem>> = OnceLock::new();
    M.get_or_init(|| Mutex::new(Mem::default()))
}

fn event(title: impl Into<String>, line: impl Into<String>) {
    let mut m = crate::lock(mem());
    m.events.insert(0, json!({"at": crate::now_ms(), "title": title.into(), "line": line.into()}));
    m.events.truncate(12);
}

/// Hearth Memory's own settings (only read here; the app writes them). A file that can't be read: everything off.
pub fn settings(home: &Path) -> Value {
    let base = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".config"));
    std::fs::read(base.join("nimbus/memory.json")).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).filter(Value::is_object).unwrap_or_else(|| json!({}))
}

fn on(s: &Value, k: &str) -> bool {
    s["on"] == true && s[k] == true
}

/// Where this device keeps what it lends: RAM (a memory file system), never the drive.
pub fn lent_root() -> PathBuf {
    if let Some(p) = std::env::var_os("HEARTH_LINK_LENT_DIR") {
        return PathBuf::from(p);
    }
    PathBuf::from(format!("/dev/shm/hearth-lent-{}", unsafe { libc::getuid() }))
}

/// A device's folder name in the lent memory: the start of its id.
pub fn dev_key(id: &str) -> String {
    id.chars().filter(|c| c.is_ascii_alphanumeric()).take(12).collect()
}

/// The size of a folder (links not followed).
pub fn dir_size(p: &Path) -> u64 {
    let mut n = 0;
    let mut stack = vec![p.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let Ok(md) = e.path().symlink_metadata() else { continue };
            if md.is_dir() {
                stack.push(e.path());
            } else if md.is_file() {
                n += md.len();
            }
        }
    }
    n
}

/// A path relative to home that a cache may be put back at: relative, no "..", under one of ALLOWED.
pub fn safe_rel(rel: &str) -> bool {
    let p = Path::new(rel);
    !rel.is_empty() && p.is_relative() && p.components().all(|c| matches!(c, std::path::Component::Normal(_))) && ALLOWED.iter().any(|a| rel.starts_with(a) || format!("{rel}/") == *a)
}

/// This device's caches of one kind, as folders relative to home.
pub fn cache_paths(home: &Path, what: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut push = |rel: String| {
        if home.join(&rel).is_dir() && safe_rel(&rel) && !out.contains(&rel) {
            out.push(rel);
        }
    };
    match what {
        "shader" => {
            for lib in [".local/share/Steam/steamapps/shadercache", ".steam/steam/steamapps/shadercache"] {
                let mut ids: Vec<String> = std::fs::read_dir(home.join(lib)).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| n.chars().all(|c| c.is_ascii_digit())).collect();
                ids.sort();
                for id in ids {
                    push(format!("{lib}/{id}"));
                }
            }
            push(".cache/mesa_shader_cache".into());
            push(".cache/mesa_shader_cache_db".into());
            push(".cache/nvidia/GLCache".into());
        }
        "downloads" => push(".cache/hearth/debs".into()),
        "models" => push(".ollama/models".into()),
        _ => {}
    }
    out
}

/// The graphics this device has ("vendor:device" of its first graphics), so caches only go to the same graphics.
pub fn gpu_key(sys: &Path) -> String {
    let mut cards: Vec<PathBuf> = std::fs::read_dir(sys.join("class/drm")).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.file_name().map(|n| { let n = n.to_string_lossy(); n.starts_with("card") && !n.contains('-') }).unwrap_or(false)).collect();
    cards.sort();
    for c in cards {
        let r = |f: &str| std::fs::read_to_string(c.join("device").join(f)).map(|s| s.trim().to_string()).unwrap_or_default();
        let (v, d) = (r("vendor"), r("device"));
        if !v.is_empty() && !d.is_empty() {
            return format!("{v}:{d}");
        }
    }
    String::new()
}

/// Plugged in (a device with no battery always is).
pub fn plugged(sys: &Path) -> bool {
    let b = crate::health::battery(&sys.join("class/power_supply"));
    b.is_null() || b["charging"] == true || ac_online(&sys.join("class/power_supply"))
}

fn ac_online(dir: &Path) -> bool {
    std::fs::read_dir(dir).into_iter().flatten().flatten().any(|e| {
        let r = |f: &str| std::fs::read_to_string(e.path().join(f)).map(|s| s.trim().to_string()).unwrap_or_default();
        r("type") == "Mains" && r("online") == "1"
    })
}

/// On mobile data or a hotspot (NetworkManager says the connection is metered).
pub fn metered() -> bool {
    let o = std::process::Command::new("busctl").args(["get-property", "org.freedesktop.NetworkManager", "/org/freedesktop/NetworkManager", "org.freedesktop.NetworkManager", "Metered"]).output();
    o.ok().map(|o| { let s = String::from_utf8_lossy(&o.stdout); s.trim() == "u 1" || s.trim() == "u 3" }).unwrap_or(false)
}

/// The local hour (0..23).
fn local_hour() -> u32 {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as libc::time_t).unwrap_or(0);
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    unsafe { libc::localtime_r(&t, &mut tm) };
    tm.tm_hour as u32
}

pub fn overnight(hour: u32) -> bool {
    (1..5).contains(&hour)
}

/// Why this device can't lend right now ("" when it can).
pub fn lend_why(s: &Value, plugged: bool, playing: bool) -> &'static str {
    if !on(s, "lend") {
        "off"
    } else if !plugged {
        "not plugged in"
    } else if playing {
        "a game is running"
    } else {
        ""
    }
}

fn sys_dir() -> PathBuf {
    std::env::var_os("HEARTH_SYS").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/sys"))
}

/// What's held for one device: [(what, size, at, gpu, paths)].
pub fn held(dev: &Path) -> Vec<Value> {
    let mut out = Vec::new();
    for (w, _) in KINDS {
        let v: Value = std::fs::read(dev.join(w).join("held.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null);
        if v.is_object() {
            out.push(json!({"what": w, "size": v["size"], "at": v["at"], "gpu": v["gpu"], "paths": v["paths"]}));
        }
    }
    out
}

impl Node {
    fn mine(&self, peer: &str) -> bool {
        crate::lock(&self.peers).is_mine(peer)
    }

    /// The device that keeps this one's caches: the one picked in Send heavy work to (by its name), else none.
    fn keeper(&self, s: &Value) -> Option<(String, String)> {
        let want = s["sendTo"].as_str().unwrap_or("").to_lowercase();
        let ps = crate::lock(&self.peers);
        let found = ps.mine().find(|p| !want.is_empty() && (p.name.to_lowercase() == want || p.id == want)).map(|p| (p.id.clone(), p.name.clone()));
        found
    }

    /// Requests from paired devices (only your own).
    pub async fn memory_answer(self: Arc<Self>, peer: &str, op: &str, req: &Value) -> Result<Value, String> {
        if !self.mine(peer) {
            return Err("That's only for your own devices".into());
        }
        let s = settings(&self.home);
        let sys = sys_dir();
        let root = lent_root();
        match op {
            "memory.info" => {
                let why = lend_why(&s, plugged(&sys), crate::game_running());
                let used = { let r = root.clone(); tokio::task::spawn_blocking(move || dir_size(&r)).await.unwrap_or(0) };
                Ok(json!({"lends": why.is_empty(), "why": why, "gb": s["lendGb"].as_u64().unwrap_or(4), "used": used, "name": self.name()}))
            }
            "memory.offer" => {
                let why = lend_why(&s, plugged(&sys), crate::game_running());
                if !why.is_empty() {
                    return Err(format!("{} doesn't lend memory right now: {why}", self.name()));
                }
                let what = req["what"].as_str().filter(|w| KINDS.iter().any(|k| k.0 == *w)).ok_or("Lend memory for what?")?.to_string();
                let paths: Vec<String> = req["paths"].as_array().cloned().unwrap_or_default().iter().filter_map(|p| p.as_str().map(str::to_string)).filter(|p| safe_rel(p)).collect();
                if paths.is_empty() {
                    return Err("Nothing to keep".into());
                }
                let size = req["size"].as_u64().unwrap_or(0);
                let cap = s["lendGb"].as_u64().unwrap_or(4).clamp(1, 64) * GB;
                let place = root.join(dev_key(peer)).join(&what);
                let (r2, p2) = (root.clone(), place.clone());
                let (used, mine_now) = tokio::task::spawn_blocking(move || (dir_size(&r2), dir_size(&p2))).await.unwrap_or((0, 0));
                if used.saturating_sub(mine_now) + size > cap {
                    return Err(format!("{} lends up to {} GB and has {} left", self.name(), cap / GB, crate::human_bytes(cap.saturating_sub(used))));
                }
                if let Some(free) = crate::free_space(&root) {
                    if size > free + mine_now {
                        return Err(format!("{} has only {} of memory free for it", self.name(), crate::human_bytes(free)));
                    }
                }
                std::fs::create_dir_all(&place).map_err(|e| format!("{}: {e}", place.display()))?;
                let name = crate::lock(&self.peers).get(peer).map(|p| p.name.clone()).unwrap_or_default();
                let title = KINDS.iter().find(|k| k.0 == what).map(|k| k.1).unwrap_or("Caches");
                let gid = format!("memcache:{what}");
                crate::lock(&self.jobs).retain(|j| !(j.peer == peer && j.game_id == gid && matches!(j.state().as_str(), "error" | "done" | "cancelled")));
                if crate::lock(&self.jobs).iter().any(|j| j.peer == peer && j.game_id == gid) {
                    return Ok(json!({"accepted": true, "already": true}));
                }
                self.start_job(peer, &json!({"id": gid, "title": format!("{title} from {name}"), "store": "memcache"}), place, false)?;
                Ok(json!({"accepted": true}))
            }
            "memory.held" => {
                let d = root.join(dev_key(peer));
                Ok(json!({"held": tokio::task::spawn_blocking(move || held(&d)).await.unwrap_or_default()}))
            }
            "memory.shared" => {
                // Shader caches other devices with the same graphics left here (never the asker's own)
                let gpu = req["gpu"].as_str().unwrap_or("").to_string();
                if gpu.is_empty() {
                    return Ok(json!({"shared": []}));
                }
                let me = dev_key(peer);
                let r = root.clone();
                let list = tokio::task::spawn_blocking(move || {
                    let mut out = Vec::new();
                    for e in std::fs::read_dir(&r).into_iter().flatten().flatten() {
                        let dev = e.file_name().to_string_lossy().to_string();
                        if dev == me {
                            continue;
                        }
                        for h in held(&e.path()) {
                            if h["what"] != "shader" || h["gpu"] != gpu.as_str() {
                                continue;
                            }
                            for (i, p) in h["paths"].as_array().cloned().unwrap_or_default().iter().enumerate() {
                                if p.as_str().map(|p| p.contains("/shadercache/")).unwrap_or(false) {
                                    out.push(json!({"dev": dev, "i": i, "path": p}));
                                }
                            }
                        }
                    }
                    out
                }).await.unwrap_or_default();
                Ok(json!({"shared": list}))
            }
            _ => Err(format!("Unknown request: {op}")),
        }
    }

    /// A copy asks for something of Hearth Memory's: memcache:<what> (this device's own caches, only to its keeper),
    /// memlent:<what>:<i> and memlent:shared:<dev>:<i> (from the lent memory, only back to its own device, or to one with
    /// the same graphics).
    pub(crate) fn memory_find(&self, peer: &str, id: &str) -> Result<crate::games::LocalGame, String> {
        if !self.mine(peer) {
            return Err("That's only for your own devices".into());
        }
        let s = settings(&self.home);
        let one = |dir: PathBuf, path: String, title: &str| crate::games::LocalGame {
            id: id.to_string(),
            title: title.to_string(),
            store: "memback",
            size: 0,
            roots: vec![crate::games::Root { kind: "install", path: dir, skip: vec![] }],
            meta: json!({"paths": [path]}),
        };
        if let Some(what) = id.strip_prefix("memcache:") {
            if !on(&s, "cachesOnOthers") || self.keeper(&s).map(|k| k.0) != Some(peer.to_string()) {
                return Err("This device doesn't keep its caches on that device".into());
            }
            let paths = cache_paths(&self.home, what);
            if paths.is_empty() {
                return Err("No caches of that kind on this device".into());
            }
            return Ok(crate::games::LocalGame {
                id: id.to_string(),
                title: KINDS.iter().find(|k| k.0 == what).map(|k| k.1).unwrap_or("Caches").to_string(),
                store: "memcache",
                size: 0,
                roots: paths.iter().map(|p| crate::games::Root { kind: "install", path: self.home.join(p), skip: vec![] }).collect(),
                meta: json!({"paths": paths, "gpu": gpu_key(&sys_dir()), "what": what}),
            });
        }
        let rest = id.strip_prefix("memlent:").ok_or("Not something of Hearth Memory's")?;
        let parts: Vec<&str> = rest.split(':').collect();
        let root = lent_root();
        let (dev, what, i) = match parts.as_slice() {
            ["shared", dev, i] => {
                // only to a device that left shader caches here itself, with the same graphics
                let mine = held(&root.join(dev_key(peer))).into_iter().find(|h| h["what"] == "shader").map(|h| h["gpu"].clone());
                let theirs = held(&root.join(dev_key(dev))).into_iter().find(|h| h["what"] == "shader").map(|h| h["gpu"].clone());
                if mine.is_none() || mine != theirs {
                    return Err("Shader caches only go to a device with the same graphics".into());
                }
                (dev_key(dev), "shader".to_string(), i.parse::<usize>().map_err(|_| "Which one?")?)
            }
            [what, i] => (dev_key(peer), what.to_string(), i.parse::<usize>().map_err(|_| "Which one?")?),
            _ => return Err("Which cache?".into()),
        };
        let d = root.join(&dev).join(&what);
        let h: Value = std::fs::read(d.join("held.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).ok_or("This device doesn't keep that anymore (a game here took its memory back)")?;
        let path = h["paths"][i].as_str().filter(|p| safe_rel(p)).ok_or("That cache isn't kept here")?.to_string();
        let dir = d.join(format!("r{i}"));
        if !dir.is_dir() {
            return Err("That cache isn't kept here anymore".into());
        }
        Ok(one(dir, path, "Caches back"))
    }

    /// From the app: memory.status (what this device lends and keeps elsewhere, the link, what happened),
    /// memory.send.now (send the caches now, also on mobile data when you said Ask), memory.back (check for caches to
    /// bring back now).
    pub async fn memory_command(self: &Arc<Self>, cmd: &str, _a: &Value) -> Result<Value, String> {
        match cmd {
            "memory.status" => Ok(self.memory_status().await),
            "memory.send.now" => {
                crate::lock(mem()).send_now = true;
                let n = self.clone();
                tokio::spawn(async move { n.memory_offer_all(true).await });
                Ok(json!({"ok": true}))
            }
            "memory.ai.retry" => {
                let s = settings(&self.home);
                self.memory_ai(&s, true).await?;
                Ok(json!({"ok": true}))
            }
            "memory.ai.compare" => {
                let v = self.memory_ai_compare().await?;
                Ok(json!({"ok": true, "compare": v}))
            }
            "memory.back" => {
                crate::lock(mem()).last_back = None;
                let n = self.clone();
                tokio::spawn(async move { n.memory_bring_back().await });
                Ok(json!({"ok": true}))
            }
            _ => Err(format!("Unknown command: {cmd}")),
        }
    }

    async fn memory_status(self: &Arc<Self>) -> Value {
        let s = settings(&self.home);
        let sys = sys_dir();
        let root = lent_root();
        let playing = crate::game_running();
        let pl = plugged(&sys);
        let (r2, me_home) = (root.clone(), self.home.clone());
        let (lent_list, used, mine) = tokio::task::spawn_blocking(move || {
            let mut list = Vec::new();
            for e in std::fs::read_dir(&r2).into_iter().flatten().flatten() {
                for h in held(&e.path()) {
                    list.push(json!({"dev": e.file_name().to_string_lossy(), "what": h["what"], "size": h["size"], "at": h["at"]}));
                }
            }
            let mine: Vec<Value> = KINDS.iter().map(|(w, n)| { let ps = cache_paths(&me_home, w); json!({"what": w, "name": n, "size": ps.iter().map(|p| dir_size(&me_home.join(p))).sum::<u64>()}) }).collect();
            (list, dir_size(&r2), mine)
        }).await.unwrap_or_default();
        let names: std::collections::HashMap<String, String> = crate::lock(&self.peers).mine().map(|p| (dev_key(&p.id), p.name.clone())).collect();
        let lent_list: Vec<Value> = lent_list.into_iter().map(|mut v| { v["name"] = json!(names.get(v["dev"].as_str().unwrap_or("")).cloned().unwrap_or_else(|| "a device of yours".into())); v }).collect();
        let keeper = self.keeper(&s);
        let mut keep = json!({"on": on(&s, "cachesOnOthers"), "to": keeper.as_ref().map(|k| k.0.clone()), "toName": keeper.as_ref().map(|k| k.1.clone()), "mine": mine, "metered": metered(), "held": [], "online": false});
        let mut link = Value::Null;
        if let Some((id, _)) = &keeper {
            if let Ok(Ok(h)) = tokio::time::timeout(Duration::from_secs(4), self.request(id, &json!({"op": "memory.held"}))).await {
                keep["held"] = h["held"].clone();
                keep["online"] = json!(true);
                if let Ok(Ok(i)) = tokio::time::timeout(Duration::from_secs(4), self.request(id, &json!({"op": "memory.info"}))).await {
                    keep["lender"] = i;
                }
            }
            link = self.memory_link(id).await;
        }
        let m = crate::lock(mem());
        json!({
            "supported": true,
            "lend": {"on": on(&s, "lend"), "gb": s["lendGb"].as_u64().unwrap_or(4), "used": used, "plugged": pl, "playing": playing, "why": lend_why(&s, pl, playing), "held": lent_list},
            "keep": keep,
            "link": link,
            "gpu": gpu_key(&sys),
            "events": m.events.clone(),
            "ai": {"wanted": on(&s, "ithilThere") && keeper.is_some(), "using": keeper.as_ref().map(|k| crate::ai::using_server() == Some(k.0.clone())).unwrap_or(false),
                   "routes": crate::ai::routes_json(), "compare": m.compare.clone(), "model": ithil_model(&self.home)},
            "lastOffer": m.last_offer,
        })
    }

    /// The link to the keeper now: round trip (three pings) and speed (Hearth Link's own home-network test, at most
    /// every 30 minutes and never while a game runs).
    async fn memory_link(self: &Arc<Self>, id: &str) -> Value {
        let mut rtt = Vec::new();
        for _ in 0..3 {
            let t = Instant::now();
            if matches!(tokio::time::timeout(Duration::from_secs(3), self.request(id, &json!({"op": "ping"}))).await, Ok(Ok(_))) {
                rtt.push(t.elapsed().as_secs_f64() * 1000.0);
            }
        }
        if rtt.is_empty() {
            return json!({"online": false});
        }
        rtt.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let cached = crate::lock(mem()).link.clone().filter(|(t, v)| t.elapsed() < Duration::from_secs(1800) && v["peer"] == id);
        let speed = match cached {
            Some((_, v)) => v,
            None if !crate::game_running() => {
                let v = self.bench_command("bench.net", &json!({"peer": id})).await.map(|mut v| { v["peer"] = json!(id); v }).unwrap_or(Value::Null);
                if v.is_object() {
                    crate::lock(mem()).link = Some((Instant::now(), v.clone()));
                }
                v
            }
            None => Value::Null,
        };
        let route = crate::lock(&self.peers).get(id).map(|p| p.name.clone()).unwrap_or_default();
        json!({"online": true, "to": route, "rttMs": (rtt[rtt.len() / 2] * 10.0).round() / 10.0, "downMbit": speed["download"], "upMbit": speed["upload"]})
    }

    /// Offers this device's caches to its keeper (each kind that has any).
    async fn memory_offer_all(self: &Arc<Self>, now: bool) {
        let s = settings(&self.home);
        let Some((id, name)) = self.keeper(&s) else { return };
        if !on(&s, "cachesOnOthers") || crate::game_running() {
            return;
        }
        if metered() && !(now && s["mobile"] == "ask") {
            return;
        }
        let home = self.home.clone();
        let gpu = gpu_key(&sys_dir());
        let mut sent = 0;
        for (w, label) in KINDS {
            let (h, w2) = (home.clone(), w.to_string());
            let (paths, size) = tokio::task::spawn_blocking(move || { let p = cache_paths(&h, &w2); let n = p.iter().map(|x| dir_size(&h.join(x))).sum::<u64>(); (p, n) }).await.unwrap_or_default();
            if paths.is_empty() {
                continue;
            }
            match tokio::time::timeout(Duration::from_secs(20), self.request(&id, &json!({"op": "memory.offer", "what": w, "size": size, "gpu": gpu, "paths": paths}))).await {
                Ok(Ok(_)) => sent += 1,
                Ok(Err(e)) => event(format!("{label} not kept on {name}"), e),
                Err(_) => {}
            }
        }
        let mut m = crate::lock(mem());
        m.last_offer = crate::now_ms();
        m.send_now = false;
        drop(m);
        if sent > 0 {
            eprintln!("hearth-link: memory: offered {sent} kinds of caches to {name}");
        }
    }

    /// Caches this device lost (cleared, or a game reinstalled) come back from the keeper; with the same graphics,
    /// shader caches another of your devices built for a game you have here come too (overnight, or now when asked).
    async fn memory_bring_back(self: &Arc<Self>) {
        let s = settings(&self.home);
        let Some((id, name)) = self.keeper(&s) else { return };
        if !on(&s, "cachesOnOthers") || crate::game_running() || (metered() && s["mobile"] != "ask") {
            return;
        }
        crate::lock(mem()).last_back = Some(Instant::now());
        let Ok(Ok(h)) = tokio::time::timeout(Duration::from_secs(8), self.request(&id, &json!({"op": "memory.held"}))).await else { return };
        let mut started = 0;
        for item in h["held"].as_array().cloned().unwrap_or_default() {
            let what = item["what"].as_str().unwrap_or("").to_string();
            for (i, p) in item["paths"].as_array().cloned().unwrap_or_default().iter().enumerate() {
                let Some(rel) = p.as_str().filter(|p| safe_rel(p)) else { continue };
                let place = self.home.join(rel);
                // only what's gone, and only where its game (its parent folder) is still here
                if place.exists() || !place.parent().map(Path::is_dir).unwrap_or(false) || started >= 4 {
                    continue;
                }
                if self.start_job(&id, &json!({"id": format!("memlent:{what}:{i}"), "title": format!("Caches back from {name}"), "store": "memback", "meta": {"paths": [rel]}}), place, false).is_ok() {
                    started += 1;
                }
            }
        }
        if started > 0 {
            event(format!("Caches came back from {name}"), format!("{started} cache folders this device had lost came back over Hearth Link instead of being made again."));
        }
        // the same graphics: shader caches for games installed here that have none yet
        let night = overnight(local_hour());
        let due = crate::lock(mem()).last_shared.map(|t| t.elapsed() > Duration::from_secs(6 * 3600)).unwrap_or(true);
        if !(night && due) {
            return;
        }
        crate::lock(mem()).last_shared = Some(Instant::now());
        let gpu = gpu_key(&sys_dir());
        let Ok(Ok(sh)) = tokio::time::timeout(Duration::from_secs(8), self.request(&id, &json!({"op": "memory.shared", "gpu": gpu}))).await else { return };
        let mut got = 0;
        for x in sh["shared"].as_array().cloned().unwrap_or_default() {
            let Some(rel) = x["path"].as_str().filter(|p| safe_rel(p)) else { continue };
            let place = self.home.join(rel);
            let appid = rel.rsplit('/').next().unwrap_or("");
            let lib = place.parent().and_then(Path::parent).map(Path::to_path_buf).unwrap_or_default();
            if place.exists() || !lib.join(format!("appmanifest_{appid}.acf")).is_file() || got >= 8 {
                continue;
            }
            let gid = format!("memlent:shared:{}:{}", x["dev"].as_str().unwrap_or(""), x["i"].as_u64().unwrap_or(0));
            if self.start_job(&id, &json!({"id": gid, "title": format!("Shader caches from {name}"), "store": "memback", "meta": {"paths": [rel]}}), place, false).is_ok() {
                got += 1;
            }
        }
        if got > 0 {
            event("Shader caches for new games", format!("{got} games got shader caches another of your devices with the same graphics built, kept on {name} overnight."));
        }
    }

    /// Ithil's model work sent to the keeper (Send heavy work to, "Ithil's model too"): this device's local AI address
    /// (Hearth Link's ai.rs, 127.0.0.1:11435, which Hearth's AI engines list points Ithil at) passes her requests
    /// there; this device keeps the conversation. When it can't get there, ai.rs answers here if this device has a
    /// model server, else says she can't be reached. Kept up by memory_loop; only stopped when this started it.
    pub(crate) async fn memory_ai(self: &Arc<Self>, s: &Value, force: bool) -> Result<(), String> {
        let want = if on(s, "ithilThere") { self.keeper(s) } else { None };
        let now = crate::ai::using_server();
        match want {
            Some((id, name)) => {
                if force || now.as_deref() != Some(id.as_str()) {
                    let port = self.ai_listen(&id).await?;
                    crate::lock(mem()).ai_ours = true;
                    eprintln!("hearth-link: memory: Ithil's model work goes to {name} (127.0.0.1:{port})");
                }
            }
            None => {
                let ours = crate::lock(mem()).ai_ours;
                if ours && now.is_some() {
                    let _ = self.ai_command("ai.stop", &json!({})).await;
                    crate::lock(mem()).ai_ours = false;
                }
            }
        }
        Ok(())
    }

    /// Time here vs there for Ithil's model: one short answer from the keeper (through its shared AI) and one from
    /// this device's own model server, when it has her model. Only when you press Compare.
    async fn memory_ai_compare(self: &Arc<Self>) -> Result<Value, String> {
        let s = settings(&self.home);
        let (id, name) = self.keeper(&s).ok_or("Pick a device in Send heavy work to first")?;
        let model = ithil_model(&self.home);
        if model.is_empty() {
            return Err("Ithil hasn't picked her model on this device (her app's settings)".into());
        }
        let body = json!({"model": model, "prompt": "Say hello in one short sentence.", "stream": false, "options": {"num_predict": 24}}).to_string();
        let secs = |b: &str, wall: f64| serde_json::from_str::<Value>(b).ok().and_then(|v| v["total_duration"].as_f64()).map(|ns| ns / 1e9).unwrap_or(wall);
        let t = Instant::now();
        let req = json!({"op": "ai.http", "method": "POST", "path": "/api/generate", "ctype": "application/json", "body": body});
        let (there, there_why) = match tokio::time::timeout(Duration::from_secs(600), self.request(&id, &req)).await {
            Ok(Ok(v)) if v["status"] == 200 => (Some(secs(v["body"].as_str().unwrap_or(""), t.elapsed().as_secs_f64())), String::new()),
            Ok(Ok(v)) => (None, v["body"].as_str().unwrap_or("it didn't answer").chars().take(160).collect()),
            Ok(Err(e)) => (None, e),
            Err(_) => (None, "it took too long".into()),
        };
        let t = Instant::now();
        let (here, here_why) = match crate::ai::backend_call(crate::ai::DEFAULT_BACKEND, "POST", "/api/generate", "application/json", body.as_bytes()).await {
            Ok((200, _, b)) => (Some(secs(&String::from_utf8_lossy(&b), t.elapsed().as_secs_f64())), String::new()),
            Ok((_, _, b)) => (None, String::from_utf8_lossy(&b).chars().take(160).collect()),
            Err(_) => (None, "no model server on this device".into()),
        };
        let v = json!({"model": model, "to": name, "thereS": there, "hereS": here, "thereWhy": there_why, "hereWhy": here_why, "at": crate::now_ms()});
        crate::lock(mem()).compare = v.clone();
        Ok(v)
    }

    /// The lender: a game starting takes its memory back first (everything lent is let go); lending stops on battery.
    /// The keeper side: caches offered every few hours, lost ones brought back.
    pub async fn memory_loop(self: Arc<Self>) {
        loop {
            tokio::time::sleep(Duration::from_secs(20)).await;
            let s = settings(&self.home);
            let root = lent_root();
            let playing = crate::game_running();
            let why = lend_why(&s, plugged(&sys_dir()), playing);
            if !why.is_empty() && root.is_dir() {
                // nothing lent may stay while this device needs its memory (or lending was turned off)
                for j in crate::lock(&self.jobs).iter().filter(|j| j.store == "memcache") {
                    j.cancel.store(true, std::sync::atomic::Ordering::SeqCst);
                }
                let r = root.clone();
                let gone = tokio::task::spawn_blocking(move || { let n = dir_size(&r); let _ = std::fs::remove_dir_all(&r); n }).await.unwrap_or(0);
                let mut m = crate::lock(mem());
                if !m.took_back {
                    drop(m);
                    let line = format!("{} it was keeping for your other devices was let go{}. They're remade there, or sent again later.", crate::human_bytes(gone), if why == "a game is running" { " before the game needed it" } else { "" });
                    event(if why == "a game is running" { "A game started: this device took its memory back first" } else { "This device stopped lending memory" }, line);
                    m = crate::lock(mem());
                    m.took_back = true;
                }
                drop(m);
            } else if why.is_empty() {
                crate::lock(mem()).took_back = false;
            }
            if let Err(e) = self.memory_ai(&s, false).await {
                eprintln!("hearth-link: memory: Ithil's model work: {e}");
            }
            if playing || !on(&s, "cachesOnOthers") {
                continue;
            }
            let (last, now_wanted, back_due) = { let m = crate::lock(mem()); (m.last_offer, m.send_now, m.last_back.map(|t| t.elapsed() > BACK_EVERY).unwrap_or(true)) };
            if now_wanted || crate::now_ms().saturating_sub(last) > OFFER_EVERY_MS {
                self.memory_offer_all(now_wanted).await;
            }
            if back_due {
                self.memory_bring_back().await;
            }
        }
    }
}

/// Ithil's model, from her own settings (her app's ~/HearthAI/settings.json, `chatModel`; only read).
pub fn ithil_model(home: &Path) -> String {
    let dir = std::env::var_os("HEARTH_AI_HOME").map(PathBuf::from).unwrap_or_else(|| home.join("HearthAI"));
    std::fs::read(dir.join("settings.json")).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).and_then(|v| v["chatModel"].as_str().map(str::to_string)).unwrap_or_default()
}

/// Where a copy of Hearth Memory's goes: the lender keeps each folder as r<i>; a cache coming back goes to its own
/// place in the device's home (checked: only ALLOWED places).
pub fn destinations(kind: &str, game: &Value, roots: &[Value], place: &Path) -> Option<Result<Vec<Option<PathBuf>>, String>> {
    match kind {
        "memcache" => Some(Ok((0..roots.len()).map(|i| Some(place.join(format!("r{i}")))).collect())),
        "memback" => Some((|| -> Result<Vec<Option<PathBuf>>, String> {
            let rel = game["meta"]["paths"][0].as_str().filter(|p| safe_rel(p)).ok_or("That cache can't be put there")?;
            if roots.len() != 1 || !place.ends_with(rel) {
                return Err("That cache can't be put there".to_string());
            }
            Ok(vec![Some(place.to_path_buf())])
        })()),
        _ => None,
    }
}

/// After a copy: the lender notes what it keeps (held.json, written last: a copy that didn't finish isn't offered back).
pub fn finalize(kind: &str, manifest: &Value, place: &Path) -> Option<Result<String, String>> {
    match kind {
        "memcache" => {
            let g = &manifest["game"];
            Some(crate::write_atomic(&place.join("held.json"), json!({"paths": g["meta"]["paths"], "gpu": g["meta"]["gpu"], "what": g["meta"]["what"], "size": manifest["size"], "at": crate::now_ms()}).to_string().as_bytes()).map(|_| "Kept in this device's memory".to_string()))
        }
        "memback" => Some(Ok("Cache back".to_string())),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_cache_places_are_ever_written() {
        assert!(safe_rel(".local/share/Steam/steamapps/shadercache/1245620"));
        assert!(safe_rel(".ollama/models"));
        assert!(safe_rel(".cache/hearth/debs"));
        for bad in ["", "/etc/passwd", ".local/share/Steam/steamapps/shadercache/../../../.bashrc", ".config/nimbus/memory.json", ".local/share/Steam/steamapps/compatdata/1/pfx", "Documents"] {
            assert!(!safe_rel(bad), "{bad}");
        }
    }

    #[test]
    fn lending_rules() {
        let s = json!({"on": true, "lend": true});
        assert_eq!(lend_why(&s, true, false), "");
        assert_eq!(lend_why(&s, false, false), "not plugged in");
        assert_eq!(lend_why(&s, true, true), "a game is running");
        assert_eq!(lend_why(&json!({"on": false, "lend": true}), true, false), "off");
        assert!(overnight(2) && !overnight(5) && !overnight(23));
    }

    #[test]
    fn caches_found_and_measured() {
        let d = tempfile::tempdir().unwrap();
        let sc = d.path().join(".local/share/Steam/steamapps/shadercache/570");
        std::fs::create_dir_all(&sc).unwrap();
        std::fs::write(sc.join("fozpipelinesv6"), vec![0u8; 1000]).unwrap();
        std::fs::create_dir_all(d.path().join(".ollama/models/blobs")).unwrap();
        std::fs::write(d.path().join(".ollama/models/blobs/sha"), vec![0u8; 50]).unwrap();
        assert_eq!(cache_paths(d.path(), "shader"), vec![".local/share/Steam/steamapps/shadercache/570".to_string()]);
        assert_eq!(cache_paths(d.path(), "models"), vec![".ollama/models".to_string()]);
        assert!(cache_paths(d.path(), "downloads").is_empty());
        assert_eq!(dir_size(&sc), 1000);
    }

    #[test]
    fn where_copies_go() {
        let place = Path::new("/home/x/.local/share/Steam/steamapps/shadercache/570");
        let g = json!({"meta": {"paths": [".local/share/Steam/steamapps/shadercache/570"]}});
        assert_eq!(destinations("memback", &g, &[json!({})], place).unwrap().unwrap(), vec![Some(place.to_path_buf())]);
        let bad = json!({"meta": {"paths": ["../../etc"]}});
        assert!(destinations("memback", &bad, &[json!({})], place).unwrap().is_err());
        let lent = Path::new("/dev/shm/hearth-lent-1000/abc/shader");
        assert_eq!(destinations("memcache", &json!({}), &[json!({}), json!({})], lent).unwrap().unwrap()[1], Some(lent.join("r1")));
        assert!(destinations("archive", &json!({}), &[], lent).is_none());
    }

    #[test]
    fn what_is_held() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join("shader")).unwrap();
        std::fs::write(d.path().join("shader/held.json"), json!({"paths": ["a"], "gpu": "0x1002:0x15bf", "size": 5}).to_string()).unwrap();
        let h = held(d.path());
        assert_eq!(h.len(), 1);
        assert_eq!(h[0]["gpu"], "0x1002:0x15bf");
        assert_eq!(dev_key("ab-cd:ef0123456789xyz"), "abcdef012345");
    }
}
