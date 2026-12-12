//! Your own devices, the one way every Hearth app asks for them (docs/TAILSCALE-MOVE.md; the same rules as
//! hosts/linux/desktop/shell/hearth_net.py). The Hearth network (Hearth Link's net.status: a 10.77 address and a
//! `<device>.hearth` name for each of your devices) first; Tailscale's `status --json` only while the PC still has it,
//! for devices the Hearth network doesn't have. Each says where it came from, so the Tailscale half is this file's to
//! delete when Tailscale goes. Never fails: no Hearth Link, no Tailscale, a broken answer give fewer devices.
//! HEARTH_NET_FIXTURE (a folder with net.json and/or tailscale.json) answers instead (tests, CI's pictures).

use serde_json::Value;
use std::net::IpAddr;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Peer {
    pub name: String,
    /// `<device>.hearth`, or Tailscale's MagicDNS name while it's the one that knows it.
    pub host: String,
    pub address: String,
    pub online: bool,
    /// Through a relay (slower) when known; None when not connected or not known.
    pub relay: Option<bool>,
    /// "hearth" or "tailscale".
    pub via: &'static str,
}

fn fixture(name: &str) -> Option<Value> {
    let d = std::env::var_os("HEARTH_NET_FIXTURE")?;
    Some(std::fs::read(std::path::Path::new(&d).join(name)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null))
}

fn json_of(cmd: &[&str]) -> Value {
    let out = std::process::Command::new("timeout")
        .arg("6")
        .args(cmd)
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output();
    out.ok().and_then(|o| serde_json::from_slice::<Value>(&o.stdout).ok()).filter(Value::is_object).unwrap_or(Value::Null)
}

/// Hearth Link's net.status (Null when it isn't running).
pub fn hearth_status() -> Value {
    fixture("net.json").unwrap_or_else(|| json_of(&["hearth-link", "call", "net.status"]))
}

/// Tailscale's own status (Null without it).
pub fn tailscale_status() -> Value {
    fixture("tailscale.json").unwrap_or_else(|| json_of(&["tailscale", "status", "--json"]))
}

/// "chris-hearth.hearth", "chris-hearth.tail1234.ts.net." and "Chris-Hearth" are all "chris-hearth".
pub fn short(name: &str) -> String {
    name.trim().trim_end_matches('.').split('.').next().unwrap_or("").to_lowercase()
}

fn s(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or("").to_string()
}

pub fn from_hearth(st: &Value) -> Vec<Peer> {
    if st.get("running") != Some(&Value::Bool(true)) {
        return Vec::new();
    }
    st.get("peers")
        .and_then(Value::as_array)
        .map(|l| {
            l.iter()
                .filter(|p| p.is_object())
                .map(|p| Peer {
                    name: if s(p, "name").is_empty() { short(&s(p, "host")) } else { s(p, "name") },
                    host: s(p, "host"),
                    address: s(p, "address"),
                    online: p.get("connected") == Some(&Value::Bool(true)),
                    relay: p.get("relay").and_then(Value::as_bool),
                    via: "hearth",
                })
                .collect()
        })
        .unwrap_or_default()
}

pub fn from_tailscale(st: &Value) -> Vec<Peer> {
    if let Some(b) = st.get("BackendState").and_then(Value::as_str) {
        if b != "Running" {
            return Vec::new();
        }
    }
    let me = st.get("Self").and_then(|x| x.get("UserID")).cloned();
    let Some(peers) = st.get("Peer").and_then(Value::as_object) else { return Vec::new() };
    peers
        .values()
        .filter(|p| p.is_object())
        // only your own account's devices, as before
        .filter(|p| me.is_none() || p.get("UserID").is_none() || p.get("UserID") == me.as_ref())
        .map(|p| Peer {
            name: if s(p, "HostName").is_empty() { short(&s(p, "DNSName")) } else { s(p, "HostName") },
            host: s(p, "DNSName").trim_end_matches('.').to_string(),
            address: p.get("TailscaleIPs").and_then(Value::as_array).and_then(|a| a.first()).and_then(Value::as_str).unwrap_or("").to_string(),
            online: p.get("Online") == Some(&Value::Bool(true)),
            relay: None,
            via: "tailscale",
        })
        .collect()
}

/// Merges: the Hearth network's devices, then Tailscale's that it doesn't have (matched by name).
pub fn merge(h: Vec<Peer>, t: Vec<Peer>) -> Vec<Peer> {
    let seen: std::collections::HashSet<String> = h.iter().flat_map(|p| [short(&p.name), short(&p.host)]).filter(|x| !x.is_empty()).collect();
    let mut out = h;
    out.extend(t.into_iter().filter(|p| !seen.contains(&short(&p.name)) && !seen.contains(&short(&p.host))));
    out
}

/// Your other devices.
pub fn peers() -> Vec<Peer> {
    merge(from_hearth(&hearth_status()), from_tailscale(&tailscale_status()))
}

/// An address on one of your own networks: what "Your devices only" lets in (the Hearth network's 10.77.0.0/16 and,
/// while it's there, Tailscale's 100.64.0.0/10 and fd7a:115c:a1e0::/48).
pub fn reach_ok(addr: &str) -> bool {
    let a = addr.trim().trim_start_matches('[').trim_end_matches(']');
    let a = a.split('%').next().unwrap_or("");
    match a.parse::<IpAddr>() {
        Ok(IpAddr::V4(v)) => {
            let o = v.octets();
            (o[0] == 10 && o[1] == 77) || (o[0] == 100 && (64..128).contains(&o[1]))
        }
        Ok(IpAddr::V6(v)) => {
            let g = v.segments();
            g[0] == 0xfd7a && g[1] == 0x115c && g[2] == 0xa1e0
        }
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn ts() -> Value {
        json!({"BackendState": "Running", "Self": {"HostName": "chris-hearth", "UserID": 1}, "Peer": {
            "k1": {"HostName": "dad-hearth", "DNSName": "dad-hearth.tail0e2082.ts.net.", "TailscaleIPs": ["100.1.2.3"], "Online": true, "UserID": 1},
            "k2": {"HostName": "iphone172", "DNSName": "iphone172.tail0e2082.ts.net.", "TailscaleIPs": ["100.1.2.9"], "Online": true, "UserID": 1},
            "k3": {"HostName": "someone-else", "TailscaleIPs": ["100.9.9.9"], "UserID": 2}}})
    }
    fn hearth() -> Value {
        json!({"running": true, "peers": [{"name": "dad-hearth", "host": "dad-hearth.hearth", "address": "10.77.3.4", "connected": true, "relay": false}]})
    }

    #[test]
    fn the_hearth_network_first_tailscale_only_for_the_rest() {
        let p = merge(from_hearth(&hearth()), from_tailscale(&ts()));
        let got: Vec<(&str, &str)> = p.iter().map(|x| (x.name.as_str(), x.via)).collect();
        assert_eq!(got, [("dad-hearth", "hearth"), ("iphone172", "tailscale")]);
        assert_eq!(p[0].relay, Some(false));
    }

    #[test]
    fn broken_answers_give_no_devices() {
        assert!(from_hearth(&json!({"running": "yes", "peers": 5})).is_empty());
        assert!(from_tailscale(&json!({"Peer": 5})).is_empty());
        assert!(from_tailscale(&json!({"BackendState": "Stopped", "Peer": {"a": {}}})).is_empty());
    }

    #[test]
    fn your_devices_only() {
        for a in ["10.77.0.5", "100.72.99.97", "fd7a:115c:a1e0::5", "[fd7a:115c:a1e0::5]"] {
            assert!(reach_ok(a), "{a}");
        }
        for a in ["192.168.1.5", "8.8.8.8", "10.78.0.1", "100.128.0.1", "nonsense", ""] {
            assert!(!reach_ok(a), "{a}");
        }
    }
}
