//! Talking to Ithil, the owner's own AI app (her API: docs/apps.md in Hearth AI). On this PC with the key she keeps in
//! ~/HearthAI/connect.json (read each time, only ever sent to her in a header: never printed, kept or passed on), else on
//! your other devices as Hearth Link lists them, with no key.

use super::{http, last_json, no, output, text};
use serde_json::{json, Value};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::process::Command;
use std::time::Duration;

const PORT: u16 = 47860;
const APP: &str = "Hearth Side Panel";

pub struct Peer {
    pub name: String,
    pub address: IpAddr,
}
/// Your other devices that Hearth Link reaches right now.
pub fn peers() -> Vec<Peer> {
    let st = match std::env::var_os("HEARTH_NET_FIXTURE") {
        Some(d) => super::json_file(&std::path::PathBuf::from(d).join("net.json")),
        None => output(super::tied("hearth-link").args(["call", "net.status"])).map(|t| last_json(&t)).unwrap_or_default(),
    };
    peers_of(&st)
}
fn peers_of(st: &Value) -> Vec<Peer> {
    if st["running"] != true {
        return Vec::new();
    }
    let list = st["peers"].as_array().cloned().unwrap_or_default();
    list.iter()
        .filter(|p| p["connected"] == true)
        .filter_map(|p| {
            let address: IpAddr = p["address"].as_str()?.parse().ok()?;
            let host = p["host"].as_str().unwrap_or("").split('.').next().unwrap_or("").to_string();
            let name = p["name"].as_str().filter(|n| !n.is_empty()).map(String::from).unwrap_or(host);
            (http::yours(&address) && !name.is_empty()).then_some(Peer { name, address })
        })
        .collect()
}

struct Her {
    at: SocketAddr,
    key: String,
    /// "" on this PC, else the device she's on
    on: String,
    version: String,
}
fn me() -> String {
    std::fs::read_to_string("/proc/sys/kernel/hostname").map(|h| h.trim().chars().filter(|c| c.is_ascii_graphic()).take(40).collect()).ok().filter(|h: &String| !h.is_empty()).unwrap_or_else(|| "A Hearth PC".into())
}
fn connect_file() -> (u16, String) {
    let v = super::json_file(&crate::paths::home().join("HearthAI/connect.json"));
    let port = v["port"].as_u64().and_then(|p| u16::try_from(p).ok()).filter(|p| *p > 0).unwrap_or(PORT);
    (port, v["token"].as_str().unwrap_or("").to_string())
}
fn hello(at: SocketAddr) -> Option<Value> {
    let r = http::ask("GET", at, "/v1/hello", &[("X-Client", me().as_str()), ("X-App", APP)], None, Duration::from_millis(1500), Duration::from_millis(2500)).ok()?;
    let v = r.json();
    (r.status == 200 && v["app"] == "hearth-ai").then_some(v)
}
/// Where she answers: here first, then your other devices (all asked at once). Looked up again each time, never kept.
fn find() -> Option<Her> {
    let (port, key) = connect_file();
    let here = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port);
    if let Some(v) = hello(here) {
        return Some(Her { at: here, key, on: String::new(), version: text(&v, "version") });
    }
    let port = std::env::var("HEARTH_ITHIL_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(PORT);
    let asked: Vec<_> = peers().into_iter().map(|p| std::thread::spawn(move || {
        let at = SocketAddr::new(p.address, port);
        hello(at).filter(|v| v["keyless"] == true).map(|v| Her { at, key: String::new(), on: p.name, version: text(&v, "version") })
    })).collect();
    asked.into_iter().filter_map(|t| t.join().ok().flatten()).next()
}
fn installed() -> bool {
    ["/opt/Hearth AI/hearth-ai", "/usr/bin/hearth-ai", "/usr/local/bin/hearth-ai"].iter().any(|p| super::runs(std::path::Path::new(p))) || super::which("hearth-ai").is_some()
}
pub fn state() -> Value {
    let her = find();
    json!({ "ok": true, "running": her.is_some(), "installed": installed(), "on": her.as_ref().map(|h| h.on.clone()).unwrap_or_default(), "version": her.map(|h| h.version).unwrap_or_default() })
}

fn call(method: &str, path: &str, body: Option<Value>, limit: Duration) -> Result<(Value, String), Value> {
    let off = || json!({ "ok": false, "off": true, "installed": installed(), "error": "Ithil isn't running on any of your devices." });
    let mut her = find().ok_or_else(off)?;
    let body = body.map(|b| b.to_string());
    for again in [false, true] {
        let (who, bearer) = (me(), format!("Bearer {}", her.key));
        let mut h = vec![("X-Client", who.as_str()), ("X-App", APP)];
        if !her.key.is_empty() {
            h.push(("Authorization", bearer.as_str()));
        }
        let r = http::ask(method, her.at, path, &h, body.as_deref().map(str::as_bytes), Duration::from_secs(3), limit).map_err(|f| match f {
            http::Fail::Nobody => off(),
            http::Fail::Slow => no("Ithil is still thinking about it. Ask her again in a minute."),
            http::Fail::Broken => no("Ithil stopped in the middle of her answer. Ask again."),
        })?;
        if r.status == 401 && her.on.is_empty() && !again {
            let key = connect_file().1;      // he may have made a new key since
            if key != her.key {
                her.key = key;
                continue;
            }
        }
        return match r.status {
            200..=299 => Ok((r.json(), her.on)),
            401 => Err(no("Ithil doesn't let this PC in. In Hearth AI: Settings, AI Command Center, let your devices connect.")),
            403 => Err(no("Connecting to Ithil is turned off in Hearth AI's settings.")),
            404 => Err(no("Ithil doesn't know that job any more.")),
            409 => Err(no("Ithil is busy with another job. Ask again when it's done.")),
            _ => Err(no("Ithil couldn't do that. Ask again.")),
        };
    }
    Err(no("Ithil didn't let this PC in."))
}
pub fn talk(v: &Value) -> Value {
    let t = text(v, "text");
    if t.is_empty() {
        return no("Write something first.");
    }
    match call("POST", "/v1/talk", Some(json!({ "text": t })), Duration::from_secs(150)) {
        Ok((r, on)) => match text(&r, "reply") {
            a if !a.is_empty() => json!({ "ok": true, "reply": a, "on": on }),
            _ => no("Ithil had no answer. Ask again."),
        },
        Err(e) => e,
    }
}
pub fn task(v: &Value) -> Value {
    let g = text(v, "goal");
    if g.is_empty() {
        return no("Write what she should do first.");
    }
    match call("POST", "/v1/tasks", Some(json!({ "goal": g })), Duration::from_secs(30)) {
        Ok((r, on)) => match r["taskId"].as_str().map(String::from).or_else(|| r["taskId"].as_u64().map(|n| n.to_string())) {
            Some(id) => json!({ "ok": true, "task": id, "on": on }),
            None => no("Ithil didn't take the job. Ask again."),
        },
        Err(e) => e,
    }
}
pub fn task_state(v: &Value) -> Value {
    let id = text(v, "id");
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return no("That job isn't there.");
    }
    match call("GET", &format!("/v1/tasks/{id}"), None, Duration::from_secs(8)) {
        Ok((r, _)) => json!({ "ok": true, "status": text(&r, "status"), "summary": text(&r, "summary") }),
        Err(e) => e,
    }
}

/// One Hearth Link call; its own plain words when it says no.
pub fn link(cmd: &str, args: &Value, secs: u64) -> Result<Value, String> {
    let o = Command::new("hearth-link").args(["call", cmd, &args.to_string()]).env("HEARTH_LINK_CALL_TIMEOUT", secs.to_string()).stdin(std::process::Stdio::null()).output();
    let o = o.map_err(|_| "Hearth Link isn't on this PC.".to_string())?;
    let v = last_json(&String::from_utf8_lossy(&o.stdout));
    match v["error"].as_str() {
        Some(e) if !o.status.success() || v.as_object().is_some_and(|m| m.len() == 1) => Err(e.to_string()),
        _ if !o.status.success() || !v.is_object() => Err("Hearth Link didn't answer.".into()),
        _ => Ok(v),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_your_connected_devices_on_the_hearth_network() {
        let st = json!({"running": true, "peers": [
            {"name": "chris-hearth", "host": "chris-hearth.hearth", "address": "10.77.0.2", "connected": true},
            {"name": "asleep", "address": "10.77.0.3", "connected": false},
            {"name": "elsewhere", "address": "192.168.1.9", "connected": true},
            {"host": "ally.hearth", "address": "10.77.0.4", "connected": true}]});
        assert_eq!(peers_of(&st).iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["chris-hearth", "ally"]);
        assert!(peers_of(&json!({"running": false, "peers": st["peers"]})).is_empty());
    }
}
