//! hearth_net.py: your own devices, on the Hearth network first (Hearth Link's net.status), then Tailscale's while the
//! PC still has it. Never an error: no Hearth Link, no Tailscale or a broken answer means fewer devices. Reads only.

use super::py::*;
use serde_json::{json, Value};
use std::net::IpAddr;

const TIMEOUT: f64 = 6.0;

fn fixture(name: &str) -> Option<Obj> {
    let d = std::env::var("HEARTH_NET_FIXTURE").ok().filter(|d| !d.is_empty())?;
    Some(std::fs::read_to_string(join(&d, name)).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).and_then(|v| v.as_object().cloned()).unwrap_or_default())
}
fn json_of(args: &[&str]) -> Obj {
    let Some(o) = ask(args, TIMEOUT) else { return Obj::new() };
    serde_json::from_str::<Value>(&o.out).ok().and_then(|v| v.as_object().cloned()).unwrap_or_default()
}
/// Hearth Link's net.status ({} when it isn't running or the network is off).
pub fn hearth_status() -> Obj {
    if let Some(f) = fixture("net.json") { return f; }
    if which("hearth-link").is_none() { return Obj::new(); }
    json_of(&["hearth-link", "call", "net.status"])
}
pub fn tailscale_status() -> Obj {
    if let Some(f) = fixture("tailscale.json") { return f; }
    if which("tailscale").is_none() { return Obj::new(); }
    json_of(&["tailscale", "status", "--json"])
}
/// Python's str(v or ''): text as it is, numbers written out.
fn st(v: Option<&Value>) -> String {
    match v { Some(Value::String(s)) => s.clone(), Some(v) if truthy(Some(v)) => dumps(v), _ => String::new() }
}
/// 'chris-hearth.hearth', 'chris-hearth.tail1234.ts.net.' and 'Chris-Hearth' are all 'chris-hearth'.
pub fn short(name: &str) -> String { name.trim().trim_end_matches('.').split('.').next().unwrap_or("").to_lowercase() }
fn is_true(v: Option<&Value>) -> bool { v == Some(&Value::Bool(true)) }

fn from_hearth(s: &Obj) -> Vec<Obj> {
    if !is_true(s.get("running")) { return vec![]; }
    list(s.get("peers")).iter().filter_map(Value::as_object).map(|p| {
        let name = Some(st(p.get("name"))).filter(|n| !n.is_empty()).unwrap_or_else(|| short(&st(p.get("host"))));
        let relay = p.get("relay").filter(|r| r.is_boolean()).cloned().unwrap_or(Value::Null);
        obj_or_empty(Some(&json!({"name": name, "host": st(p.get("host")), "address": st(p.get("address")), "online": is_true(p.get("connected")), "relay": relay, "via": "hearth"})))
    }).collect()
}
fn from_tailscale(s: &Obj) -> Vec<Obj> {
    if !matches!(s.get("BackendState"), None | Some(Value::Null)) && s_of(s.get("BackendState")) != "Running" { return vec![]; }
    let me = s.get("Self").and_then(Value::as_object).and_then(|m| m.get("UserID")).filter(|v| !v.is_null());
    let Some(peers) = s.get("Peer").and_then(Value::as_object) else { return vec![] };
    peers.values().filter_map(Value::as_object).filter(|p| {
        // Only your own account's devices.
        match (me, p.get("UserID").filter(|v| !v.is_null())) { (Some(a), Some(b)) => py_eq(a, b), _ => true }
    }).map(|p| {
        let name = Some(st(p.get("HostName"))).filter(|n| !n.is_empty()).unwrap_or_else(|| short(&st(p.get("DNSName"))));
        obj_or_empty(Some(&json!({"name": name, "host": st(p.get("DNSName")).trim_end_matches('.'), "address": st(list(p.get("TailscaleIPs")).first()),
            "online": is_true(p.get("Online")), "relay": null, "via": "tailscale", "os": st(p.get("OS")).to_lowercase()})))
    }).collect()
}
/// Your other devices: the Hearth network's, then Tailscale's that the Hearth network doesn't have (by name).
pub fn peers() -> Vec<Obj> {
    let mut h = from_hearth(&hearth_status());
    let mut seen: std::collections::HashSet<String> = h.iter().map(|p| short(s_of(p.get("name")))).collect();
    seen.extend(h.iter().filter(|p| truthy(p.get("host"))).map(|p| short(s_of(p.get("host")))));
    let t = from_tailscale(&tailscale_status());
    h.extend(t.into_iter().filter(|p| !seen.contains(&short(s_of(p.get("name")))) && !seen.contains(&short(s_of(p.get("host"))))));
    h
}
pub fn me() -> Obj {
    let s = hearth_status();
    if is_true(s.get("running")) {
        return obj_or_empty(Some(&json!({"name": short(&st(s.get("host"))), "host": st(s.get("host")), "address": st(s.get("address")), "via": "hearth"})));
    }
    let t = tailscale_status();
    let Some(me) = t.get("Self").and_then(Value::as_object).filter(|m| !m.is_empty() && s_of(t.get("BackendState")) == "Running") else { return Obj::new() };
    obj_or_empty(Some(&json!({"name": st(me.get("HostName")), "host": st(me.get("DNSName")).trim_end_matches('.'), "address": st(list(me.get("TailscaleIPs")).first()), "via": "tailscale"})))
}
/// This PC's own Hearth network address, or "" when the network isn't running here.
pub fn hearth_ip4() -> String {
    let s = hearth_status();
    let ip = st(s.get("address"));
    if is_true(s.get("running")) && matches!(ip.parse::<IpAddr>(), Ok(IpAddr::V4(a)) if a.octets()[..2] == [10, 77]) { ip } else { String::new() }
}
/// This PC's .hearth name while the Hearth network runs here, or "".
pub fn hearth_host() -> String { let s = hearth_status(); if is_true(s.get("running")) { st(s.get("host")).trim_end_matches('.').to_lowercase() } else { String::new() } }
/// This PC on the Hearth network: (its .hearth name, its 10.77 address), or two empty texts.
pub fn hearth_me() -> (String, String) {
    let s = hearth_status();
    if !is_true(s.get("running")) { return Default::default(); }
    let ip = st(s.get("address"));
    let host = st(s.get("host")).trim_end_matches('.').to_lowercase();
    let mine = matches!(ip.parse::<IpAddr>(), Ok(IpAddr::V4(a)) if a.octets()[..2] == [10, 77]);
    if host.is_empty() || !mine { return Default::default(); }
    (host, ip)
}
/// An address on one of your own networks (what "Your devices only" lets in): the Hearth network and Tailscale's.
pub fn reach_ok(addr: &str) -> bool {
    match addr.split('%').next().unwrap_or("").trim_matches(|c| c == '[' || c == ']').parse::<IpAddr>() {
        Ok(IpAddr::V4(a)) => { let o = a.octets(); (o[0] == 10 && o[1] == 77) || (o[0] == 100 && (64..128).contains(&o[1])) }
        Ok(IpAddr::V6(a)) => a.segments()[..3] == [0xfd7a, 0x115c, 0xa1e0],
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_your_own_networks_are_let_in() {
        for a in ["10.77.0.1", "100.64.0.1", "100.127.255.255", "[fd7a:115c:a1e0::1]", "fd7a:115c:a1e0::1%tailscale0"] { assert!(reach_ok(a), "{a}"); }
        for a in ["10.78.0.1", "192.168.1.5", "100.128.0.1", "100.63.255.255", "127.0.0.1", "::1", "::ffff:10.77.0.1", "fd7a:115c:a1e1::1", "", "10.77.0.1.evil.com", "8.8.8.8"] { assert!(!reach_ok(a), "{a}"); }
    }

    #[test]
    fn devices_come_from_the_hearth_network_first_and_only_your_own_account() {
        let h = obj_or_empty(Some(&json!({"running": true, "peers": [{"name": "Laptop", "host": "laptop.hearth", "address": "10.77.0.2", "connected": true, "relay": false}]})));
        assert_eq!(from_hearth(&h)[0]["online"], json!(true));
        let t = obj_or_empty(Some(&json!({"BackendState": "Running", "Self": {"UserID": 1}, "Peer": {"a": {"HostName": "x", "UserID": 2}, "b": {"HostName": "y", "UserID": 1, "DNSName": "y.ts.net.", "OS": "Linux"}}})));
        let got = from_tailscale(&t);
        assert_eq!(got.len(), 1);
        assert_eq!((s_of(got[0].get("host")), s_of(got[0].get("os"))), ("y.ts.net", "linux"));
        assert!(from_tailscale(&obj_or_empty(Some(&json!({"BackendState": "Stopped", "Peer": {"b": {}}})))).is_empty());
    }
}
