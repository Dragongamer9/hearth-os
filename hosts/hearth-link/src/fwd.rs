//! The Hearth network for devices that can't have a network device of their own (a Hearth TV: Android lets an app
//! make one only as a VPN, and the TV may have Tailscale there already). The owner, Dec 10, 2026: "it needs the update
//! with the Hearth Network / link since we getting rid of tail scale".
//!
//! Instead of a private address, such a device asks for one of your PCs' services by the PC's Hearth Link id or its
//! .hearth name and gets a local address for it (`net.forward {peer | host, port}` → `http://127.0.0.1:<port>`, on
//! this device only). Each connection to that local address is carried to the PC on a stream of Hearth Link's own
//! connection (iroh: QUIC with TLS 1.3, each device's key pinned at pairing, direct or hole punched, the relay when
//! nothing else works) and the PC connects it to that service on its own 127.0.0.1. Home or away, no Tailscale, no
//! router port.
//!
//! - **Only your own devices** (Mine): a friend's or family member's device is refused, on both ends.
//! - **Only the services that are for it** (`PORTS`): the PC's media servers (Jellyfin and Plex). Nothing else on the
//!   PC can be reached this way.
//! - **Only this device**: the local address listens on 127.0.0.1, never on the TV's network.
//! - A PC with an older Hearth Link answers "Unknown request": the TV then uses the address it had before (the home
//!   network, or Tailscale while that's still there), and says so.
//! - `net.media {peer}` (between devices): which of `PORTS` answer on that PC right now (looked at each time, never
//!   remembered).
//!
//! Between devices: net.tcp {port} (a stream: one answer message, then the connection's bytes both ways),
//! net.media. From the UI: net.forward, net.forwards, net.pcs.

use crate::node::Node;
use iroh::endpoint::{RecvStream, SendStream};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::net::Ipv4Addr;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

/// The services a device may reach on one of your PCs this way, and what they are.
pub const PORTS: &[(u16, &str)] = &[(8096, "Jellyfin"), (32400, "Plex")];

pub fn allowed_port(p: u64) -> bool { PORTS.iter().any(|(x, _)| *x as u64 == p) }
pub fn port_name(p: u16) -> &'static str { PORTS.iter().find(|(x, _)| *x == p).map(|(_, n)| *n).unwrap_or("") }

/// A .hearth name ("living-room-pc.hearth", any case, with or without ".hearth") as the part `host_names` gives.
pub fn host_part(h: &str) -> Option<String> {
    let h = h.trim().trim_end_matches('.').to_ascii_lowercase();
    let h = h.strip_suffix(".hearth").unwrap_or(&h).to_string();
    (!h.is_empty() && h.len() <= 64 && h.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')).then_some(h)
}

/// The local addresses made so far: (PC id, port) → local port. Each stays while Hearth Link runs.
fn forwards() -> &'static Mutex<HashMap<(String, u16), u16>> {
    static F: OnceLock<Mutex<HashMap<(String, u16), u16>>> = OnceLock::new();
    F.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Bytes both ways between a TCP connection and a Hearth Link stream until either side ends.
async fn pump(t: tokio::net::TcpStream, mut s: SendStream, mut r: RecvStream) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let _ = t.set_nodelay(true);
    let (mut tr, mut tw) = t.into_split();
    let up = async move {
        let mut b = vec![0u8; 32 << 10];
        loop {
            match tr.read(&mut b).await { Ok(0) | Err(_) => break, Ok(n) => if s.write_all(&b[..n]).await.is_err() { break } }
        }
        let _ = s.finish();
    };
    let down = async move {
        let mut b = vec![0u8; 32 << 10];
        loop {
            match r.read(&mut b).await { Ok(Some(n)) => if tw.write_all(&b[..n]).await.is_err() { break }, _ => break }
        }
        let _ = tw.shutdown().await;
    };
    tokio::join!(up, down);
}

/// Whether something answers on this device's own 127.0.0.1:`port` (a second at most).
async fn listening(port: u16) -> bool {
    matches!(tokio::time::timeout(Duration::from_secs(1), tokio::net::TcpStream::connect((Ipv4Addr::LOCALHOST, port))).await, Ok(Ok(_)))
}

impl Node {
    /// On the PC: one stream asking for one of `PORTS` (net.tcp). Answers {ok} and carries the bytes, or {error}.
    pub(crate) async fn fwd_serve(self: Arc<Self>, peer: &str, req: &Value, mut s: SendStream, r: RecvStream) {
        let port = req["port"].as_u64().unwrap_or(0);
        let refuse = if !crate::lock(&self.peers).is_mine(peer) {
            Some("Only your own devices can reach this PC through the Hearth network".to_string())
        } else if !allowed_port(port) {
            Some("That isn't something this PC offers to your TV".to_string())
        } else {
            None
        };
        if let Some(e) = refuse {
            let _ = crate::wire::write_msg(&mut s, &json!({"error": e})).await;
            let _ = s.finish();
            return;
        }
        let port = port as u16;
        match tokio::time::timeout(Duration::from_secs(5), tokio::net::TcpStream::connect((Ipv4Addr::LOCALHOST, port))).await {
            Ok(Ok(t)) => {
                if crate::wire::write_msg(&mut s, &json!({"ok": true})).await.is_err() { return; }
                pump(t, s, r).await;
            }
            _ => {
                let e = format!("{} isn't running on {}", port_name(port), self.name());
                let _ = crate::wire::write_msg(&mut s, &json!({"error": e})).await;
                let _ = s.finish();
            }
        }
    }

    /// On the PC: which of `PORTS` answer right now (net.media; your own devices only).
    pub(crate) async fn fwd_media(self: Arc<Self>, peer: &str) -> Result<Value, String> {
        if !crate::lock(&self.peers).is_mine(peer) { return Err("Only your own devices are on the Hearth network".into()); }
        let mut out = Vec::new();
        for (p, n) in PORTS {
            if listening(*p).await { out.push(json!({"port": p, "name": n})); }
        }
        Ok(json!({"media": out, "name": self.name()}))
    }

    /// A PC of yours by its id or its .hearth name.
    fn fwd_find(&self, a: &Value) -> Result<(String, String), String> {
        let mine: Vec<(String, String)> = crate::lock(&self.peers).mine().map(|p| (p.id.clone(), p.name.clone())).collect();
        if let Some(id) = a["peer"].as_str().filter(|s| !s.is_empty()) {
            return mine.into_iter().find(|(i, _)| i == id).ok_or_else(|| "That PC isn't one of your paired devices anymore. Pair it again in Settings › Hearth Link".to_string());
        }
        let want = a["host"].as_str().and_then(host_part).ok_or("Which PC? (its Hearth Link id or its .hearth name)")?;
        let id = self.net_hosts().into_iter().find(|(_, h)| *h == want).map(|(i, _)| i)
            .ok_or_else(|| format!("No device of yours is called {want}.hearth"))?;
        mine.into_iter().find(|(i, _)| *i == id).ok_or_else(|| format!("{want}.hearth is this device"))
    }

    /// On the TV: a local address for one of a PC's `PORTS` (made once, then the same one while Hearth Link runs).
    async fn fwd_open(self: &Arc<Self>, id: &str, port: u16) -> Result<u16, String> {
        if let Some(p) = crate::lock(forwards()).get(&(id.to_string(), port)) { return Ok(*p); }
        let l = tokio::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.map_err(|e| format!("Couldn't open a local address: {e}"))?;
        let local = l.local_addr().map_err(|e| e.to_string())?.port();
        {
            let mut f = crate::lock(forwards());
            // Another ask made one meanwhile: use that one (this listener is dropped).
            if let Some(p) = f.get(&(id.to_string(), port)) { return Ok(*p); }
            f.insert((id.to_string(), port), local);
        }
        let (n, id2) = (self.clone(), id.to_string());
        tokio::spawn(async move {
            loop {
                let Ok((t, _)) = l.accept().await else { tokio::time::sleep(Duration::from_millis(200)).await; continue };
                let (n, id) = (n.clone(), id2.clone());
                tokio::spawn(async move {
                    let open = async {
                        let c = n.connect(&id).await?;
                        let (mut s, mut r) = match c.open_bi().await {
                            Ok(x) => x,
                            // A connection that died (the PC restarted): once more on a new one.
                            Err(_) => { n.drop_conn(&id).await; n.connect(&id).await?.open_bi().await.map_err(|e| e.to_string())? }
                        };
                        crate::wire::write_msg(&mut s, &json!({"op": "net.tcp", "port": port})).await?;
                        let v = crate::wire::read_msg(&mut r).await?;
                        if let Some(e) = v["error"].as_str() { return Err(e.to_string()); }
                        Ok::<_, String>((s, r))
                    };
                    match tokio::time::timeout(Duration::from_secs(25), open).await {
                        Ok(Ok((s, r))) => pump(t, s, r).await,
                        Ok(Err(e)) => eprintln!("hearth-link: network: {} on {}: {e}", port_name(port), id.get(..8).unwrap_or("")),
                        Err(_) => eprintln!("hearth-link: network: {} on {} didn't answer", port_name(port), id.get(..8).unwrap_or("")),
                    }
                });
            }
        });
        Ok(local)
    }

    /// net.forward {peer | host, port}, net.forwards, net.pcs (for the UI).
    pub(crate) async fn fwd_command(self: &Arc<Self>, cmd: &str, a: &Value) -> Result<Value, String> {
        match cmd {
            "net.forward" => {
                let port = a["port"].as_u64().unwrap_or(0);
                if !allowed_port(port) { return Err("Only a PC's media server (Jellyfin or Plex) can be reached this way".into()); }
                let (id, name) = self.fwd_find(a)?;
                // Asked first, so an older Hearth Link on the PC ("Unknown request") or a server that's off is said
                // now, in plain words, instead of as a page that doesn't load.
                let asked = tokio::time::timeout(Duration::from_secs(20), self.request(&id, &json!({"op": "net.media"}))).await;
                match asked {
                    Ok(Ok(v)) => {
                        let on = v["media"].as_array().map(|l| l.iter().any(|m| m["port"].as_u64() == Some(port))).unwrap_or(false);
                        if !on { return Err(format!("{} isn't running on {name}. Start it there, then try again", port_name(port as u16))); }
                    }
                    Ok(Err(e)) if e.contains("Unknown request") => return Err(format!("older: {name} has an older Hearth Link. Update Hearth Link on it from the Hearth Store")),
                    Ok(Err(e)) => return Err(e),
                    Err(_) => return Err(format!("{name} didn't answer (is it on?)")),
                }
                let local = self.fwd_open(&id, port as u16).await?;
                let host = self.net_hosts().into_iter().find(|(i, _)| *i == id).map(|(_, h)| format!("{h}.hearth")).unwrap_or_default();
                Ok(json!({"url": format!("http://127.0.0.1:{local}"), "port": local, "peer": id, "name": name, "host": host, "what": port_name(port as u16)}))
            }
            "net.forwards" => {
                let f = crate::lock(forwards());
                Ok(json!(f.iter().map(|((id, p), l)| json!({"peer": id, "port": p, "local": l})).collect::<Vec<_>>()))
            }
            "net.pcs" => {
                // Your own devices with their .hearth names, and (asked now, 8 seconds each at most) whether each
                // answers, how, and the media servers it has running.
                let hosts = self.net_hosts();
                let list: Vec<(String, String, String)> = crate::lock(&self.peers).mine().map(|p| (p.id.clone(), p.name.clone(), p.kind.clone())).collect();
                let asks: Vec<_> = list.into_iter().map(|(id, name, kind)| {
                    let me = self.clone();
                    let host = hosts.iter().find(|(i, _)| *i == id).map(|(_, h)| format!("{h}.hearth")).unwrap_or_default();
                    tokio::spawn(async move {
                        let t = std::time::Instant::now();
                        let asked = tokio::time::timeout(Duration::from_secs(8), me.request(&id, &json!({"op": "net.media"}))).await;
                        let mut v = json!({"id": id, "name": name, "kind": kind, "host": host});
                        match asked {
                            Ok(Ok(m)) => {
                                v["answers"] = json!(true);
                                v["ms"] = json!(t.elapsed().as_millis() as u64);
                                v["media"] = m["media"].clone();
                                v["relay"] = me.connect(&id).await.map(|c| json!(crate::net::relayed(&c))).unwrap_or(Value::Null);
                            }
                            // An older Hearth Link answers, but can't say what it has (null, never a guess).
                            Ok(Err(e)) if e.contains("Unknown request") => { v["answers"] = json!(true); v["media"] = Value::Null; v["older"] = json!(true); }
                            _ => v["answers"] = json!(false),
                        }
                        v
                    })
                }).collect();
                let mut out = Vec::new();
                for h in asks { if let Ok(v) = h.await { out.push(v); } }
                Ok(json!({"pcs": out, "at": crate::now_ms()}))
            }
            _ => Err(format!("Unknown command: {cmd}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_media_ports() {
        assert!(allowed_port(8096));
        assert!(allowed_port(32400));
        for p in [0, 22, 80, 443, 5354, 47984, 8097, 65536 + 8096] { assert!(!allowed_port(p), "{p}"); }
        assert_eq!(port_name(8096), "Jellyfin");
        assert_eq!(port_name(32400), "Plex");
        assert_eq!(port_name(22), "");
    }

    #[test]
    fn hearth_names() {
        assert_eq!(host_part("Living-Room-PC.hearth").as_deref(), Some("living-room-pc"));
        assert_eq!(host_part("nvidia-pc.hearth.").as_deref(), Some("nvidia-pc"));
        assert_eq!(host_part("nvidia-pc").as_deref(), Some("nvidia-pc"));
        for bad in ["", ".hearth", "a b.hearth", "x.y.hearth", "evil/..", "p_c.hearth", "pc.hearth/x"] { assert_eq!(host_part(bad), None, "{bad:?}"); }
    }
}
