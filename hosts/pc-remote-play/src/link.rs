//! Hearth Link, the app's way to your PCs (docs/HEARTH-LINK.md): the devices you've paired (your Tailscale devices are
//! paired by themselves), whether each lets your devices play on it (its Sunshine: `peer.remote`), Wake, and the no-PIN
//! hand-off (`peer.remote.pin`: the PIN this app makes goes to that PC's Sunshine over Hearth Link, never shown or
//! logged). One JSON line per request on Hearth Link's own socket (ipc.rs), the same as `hearth-link call`.
//! For CI's pictures, HEARTH_PRP_FIXTURE answers instead (tests/fixtures/link.json).

use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::time::Duration;

fn socket() -> PathBuf {
    if let Some(p) = std::env::var_os("HEARTH_LINK_SOCKET") { return PathBuf::from(p); }
    let run = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join(format!("hearth-link-{}", unsafe { libc::getuid() })));
    run.join("hearth-link").join("link.sock")
}

fn fixture() -> Option<Value> {
    let p = std::env::var_os("HEARTH_PRP_FIXTURE")?;
    serde_json::from_slice(&std::fs::read(p).ok()?).ok()
}

/// A time in seconds since 1970; CI's fixture says "so long ago" as a negative number.
fn when(v: &Value) -> u64 {
    match v.as_i64() {
        Some(n) if n < 0 => crate::now().saturating_sub(n.unsigned_abs()),
        Some(n) => n as u64,
        None => 0,
    }
}

/// One request to the running service and its answer.
pub fn call(cmd: &str, args: Value, timeout_s: u64) -> Result<Value, String> {
    if let Some(f) = fixture() {
        let id = args["id"].as_str().or(args["peer"].as_str()).unwrap_or("");
        let key = match cmd { "peer.remote" => format!("remote:{id}"), "games" => format!("games:{id}"), c => c.to_string() };
        if matches!(cmd, "peer.wake" | "peer.launch" | "peer.remote.pin" | "peer.note") {
            return Ok(json!({"ok": true}));
        }
        return f.get("link").and_then(|l| l.get(&key)).cloned().ok_or_else(|| format!("{cmd} isn't in the fixture"));
    }
    let mut s = std::os::unix::net::UnixStream::connect(socket()).map_err(|_| "Hearth Link isn't running on this device".to_string())?;
    s.set_read_timeout(Some(Duration::from_secs(timeout_s))).ok();
    let req = json!({"id": 1, "cmd": cmd, "args": args}).to_string() + "\n";
    s.write_all(req.as_bytes()).map_err(|e| e.to_string())?;
    let mut r = BufReader::new(s);
    let mut line = String::new();
    if r.read_line(&mut line).map_err(|e| e.to_string())? == 0 { return Err("Hearth Link closed the connection".into()); }
    let v: Value = serde_json::from_str(&line).map_err(|e| e.to_string())?;
    if v["ok"] == true { Ok(v["data"].clone()) } else { Err(v["error"].as_str().unwrap_or("error").to_string()) }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub online: bool,
    /// On this network now (else over the internet).
    pub lan: bool,
    /// "mine", "family" or "friend".
    pub relation: String,
    /// "pc", "laptop", "handheld", "tv", …
    pub kind: String,
    pub can_wake: bool,
    pub last_seen: u64,
}

#[derive(Debug, Clone, Default)]
pub struct Status {
    pub me: String,
    pub devices: Vec<Device>,
}

pub fn status() -> Result<Status, String> {
    let v = call("status", json!({}), 8)?;
    Ok(parse_status(&v))
}

pub fn parse_status(v: &Value) -> Status {
    let devices = v["peers"].as_array().map(|a| a.iter().filter_map(|p| {
        let rel = p["relation"].as_str().unwrap_or(if p["friend"] == true { "friend" } else { "mine" }).to_string();
        Some(Device {
            id: p["id"].as_str()?.to_string(),
            name: p["name"].as_str().unwrap_or("A PC").to_string(),
            online: p["online"] == true,
            lan: p["lan"] == true,
            relation: rel,
            kind: p["kind"].as_str().unwrap_or("").to_string(),
            can_wake: p["canWake"] == true,
            last_seen: when(&p["lastSeen"]),
        })
    }).collect()).unwrap_or_default();
    Status { me: v["me"]["name"].as_str().unwrap_or("").to_string(), devices }
}

/// A PC's remote play (its Sunshine): on, running, and the address to reach it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Remote {
    pub on: bool,
    pub running: bool,
    pub host: String,
    pub tailscale: bool,
    /// Tailscale couldn't connect the two directly (it goes through a relay: slower).
    pub relay: bool,
    /// The PC's own name for itself and its graphics card, when it says ("RTX 5070").
    pub gpu: String,
    /// That PC turns its screen off while your own device plays (its Settings › This PC).
    pub screen_off: bool,
}

pub fn remote(id: &str) -> Result<Remote, String> {
    let v = call("peer.remote", json!({"id": id}), 25)?;
    let host = v["host"].as_str().unwrap_or("").to_string();
    if !host.is_empty() && !host.chars().all(|c| c.is_ascii_alphanumeric() || ".-:".contains(c)) {
        return Err("That PC gave an address that isn't one".into());
    }
    Ok(Remote { on: v["on"] == true, running: v["running"] == true, host, tailscale: v["tailscale"] == true, relay: v["relay"] == true, gpu: v["gpu"].as_str().unwrap_or("").to_string(), screen_off: v["screenOff"] == true })
}

/// The PIN this app made, to that PC's Sunshine (it accepts it once our pairing request is waiting there).
pub fn send_pin(id: &str, pin: &str, from: &str) -> Result<(), String> {
    call("peer.remote.pin", json!({"id": id, "pin": pin, "name": from}), 35).map(|_| ())
}

/// One of a PC's installed games (Hearth Link's list: Steam, Epic, GOG, Beacon…), with its play time.
#[derive(Debug, Clone, PartialEq)]
pub struct PcGame {
    /// "steam:620", "epic:…", "gog:…".
    pub id: String,
    pub title: String,
    /// "steam", "epic", "gog", "beacon", "xodus".
    pub store: String,
    pub minutes: u64,
    pub last_played: u64,
}

impl PcGame {
    /// Steam's app id, for its art.
    pub fn steam_app(&self) -> Option<&str> {
        self.id.strip_prefix("steam:").filter(|a| !a.is_empty() && a.chars().all(|c| c.is_ascii_digit()))
    }
    /// "Steam", "Epic", "GOG", "Retro"…
    pub fn store_name(&self) -> &'static str {
        store_name(&self.store)
    }
}

pub fn store_name(s: &str) -> &'static str {
    match s {
        "steam" => "Steam",
        "epic" => "Epic",
        "gog" => "GOG",
        "beacon" => "Beacon",
        "xodus" => "Xbox",
        "retro" | "emulator" => "Retro",
        _ => "Other",
    }
}

/// A PC's installed games, most recently played first (its own devices only: Hearth Link says no otherwise).
pub fn games(id: &str, refresh: bool) -> Result<Vec<PcGame>, String> {
    let v = call("games", json!({"peer": id, "refresh": refresh}), 45)?;
    Ok(parse_games(&v))
}

pub fn parse_games(v: &Value) -> Vec<PcGame> {
    let mut l: Vec<PcGame> = v["games"].as_array().map(|a| a.iter().filter_map(|g| Some(PcGame {
        id: g["id"].as_str()?.to_string(),
        title: g["title"].as_str().unwrap_or("A game").to_string(),
        store: g["store"].as_str().unwrap_or("").to_string(),
        minutes: g["minutes"].as_u64().unwrap_or(0),
        last_played: when(&g["lastPlayed"]),
    })).collect()).unwrap_or_default();
    l.sort_by(|a, b| b.last_played.cmp(&a.last_played).then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase())));
    l
}

/// Starts one of that PC's games there (the stream then shows it).
pub fn launch(id: &str, game: &str) -> Result<(), String> {
    call("peer.launch", json!({"id": id, "game": game}), 65).map(|_| ())
}

/// A short note to a family member's devices ("Message Dad").
pub fn note(id: &str, text: &str) -> Result<(), String> {
    call("peer.note", json!({"id": id, "text": text}), 30).map(|_| ())
}

pub fn wake(id: &str) -> Result<(), String> {
    call("peer.wake", json!({"id": id}), 15).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn devices_from_status() {
        let v = json!({"me": {"name": "chris-hearth-laptop"}, "peers": [
            {"id": "a1", "name": "chris-hearth", "online": true, "lan": false, "relation": "mine", "kind": "pc", "canWake": true, "lastSeen": 5},
            {"id": "b2", "name": "Dad's PC", "online": false, "relation": "family", "kind": "pc"},
            {"name": "no id"}]});
        let s = parse_status(&v);
        assert_eq!(s.me, "chris-hearth-laptop");
        assert_eq!(s.devices.len(), 2);
        assert!(s.devices[0].online && s.devices[0].can_wake && s.devices[0].relation == "mine");
        assert_eq!(s.devices[1].relation, "family");
    }

    #[test]
    fn a_pcs_games_newest_first() {
        let v = json!({"games": [
            {"id": "steam:620", "title": "Portal 2", "store": "steam", "minutes": 600, "lastPlayed": 100},
            {"id": "epic:abc", "title": "Tidewatch", "store": "epic"},
            {"id": "steam:440", "title": "Lanternfall", "store": "steam", "minutes": 1860, "lastPlayed": 900},
            {"title": "no id"}]});
        let g = parse_games(&v);
        assert_eq!(g.iter().map(|x| x.title.as_str()).collect::<Vec<_>>(), ["Lanternfall", "Portal 2", "Tidewatch"]);
        assert_eq!(g[0].steam_app(), Some("440"));
        assert_eq!(g[2].store_name(), "Epic");
        assert_eq!(g[2].steam_app(), None);
    }
}
