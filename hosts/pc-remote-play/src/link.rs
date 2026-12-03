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

/// One request to the running service and its answer.
pub fn call(cmd: &str, args: Value, timeout_s: u64) -> Result<Value, String> {
    if let Some(f) = fixture() {
        let key = match cmd { "peer.remote" => format!("remote:{}", args["id"].as_str().unwrap_or("")), c => c.to_string() };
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
            last_seen: p["lastSeen"].as_u64().unwrap_or(0),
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
}

pub fn remote(id: &str) -> Result<Remote, String> {
    let v = call("peer.remote", json!({"id": id}), 25)?;
    let host = v["host"].as_str().unwrap_or("").to_string();
    if !host.is_empty() && !host.chars().all(|c| c.is_ascii_alphanumeric() || ".-:".contains(c)) {
        return Err("That PC gave an address that isn't one".into());
    }
    Ok(Remote { on: v["on"] == true, running: v["running"] == true, host, tailscale: v["tailscale"] == true })
}

/// The PIN this app made, to that PC's Sunshine (it accepts it once our pairing request is waiting there).
pub fn send_pin(id: &str, pin: &str, from: &str) -> Result<(), String> {
    call("peer.remote.pin", json!({"id": id, "pin": pin, "name": from}), 35).map(|_| ())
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
}
