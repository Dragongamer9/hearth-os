//! Your Tailscale devices are yours (the owner, Nov 30, 2026: "need to have All PC connected together with tailscale
//! all be able to remote connect to automaticly without requiring a pin"; asked: only devices signed in to Tailscale
//! with the same account; Hearth Link pairing, Remote play and Remote desktop). docs/HEARTH-LINK.md "Your Tailscale
//! devices".
//!
//! **Who counts**: a device Tailscale itself says is signed in with this device's own Tailscale account
//! (`tailscale whois` of the address the connection came from, which Tailscale's WireGuard proves; the same user id
//! as this device's in `tailscale status`). A device someone shared with you, a tagged server (it has no user), or
//! anything not on Tailscale is never trusted this way: it pairs with a code as before.
//!
//! **What happens**: every minute (not while a game runs), each Hearth device on your account that isn't paired yet is
//! asked over Tailscale (TCP 47742, bound to this device's Tailscale addresses only) for its Hearth Link id; both
//! sides check the other with Tailscale, and each adds the other as one of your devices, as pairing with a code would
//! (sync, game copies, Your devices; family.rs then tells your other devices). The exchange runs inside Tailscale's
//! encrypted connection, so the ids can't be swapped on the way.
//!
//! **Never by itself**: a device you removed stays removed (pair it with a code to have it back); a device already
//! paired as a family member's or a friend's stays that (a family PC signed in with your Tailscale account is never
//! made yours); and the switch, Settings › Hearth Link › "Pair my Tailscale devices by themselves" (config.json
//! `tailscale`, on unless turned off), stops it on this device. The person is told on screen when it pairs one.
//!
//! Remote play between your devices then needs no PIN (`peer.play`, node.rs): Hearth makes one, gives it to Moonlight
//! here and sends it to that PC's remote desktop over Hearth Link (family.remote.pin), never on screen or in a log.

use crate::node::Node;
use serde_json::{json, Value};
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

pub const PORT: u16 = 47742;
const EVERY: Duration = Duration::from_secs(60);
const WAIT: Duration = Duration::from_secs(5);

/// `tailscale` on this device ($HEARTH_TAILSCALE for tests).
fn tailscale() -> Option<String> {
    if let Ok(p) = std::env::var("HEARTH_TAILSCALE") { if !p.is_empty() { return Some(p); } }
    crate::moonlight::which("tailscale")
}

fn run_json(args: &[&str]) -> Option<Value> {
    let ts = tailscale()?;
    let mut child = std::process::Command::new(ts).args(args).stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null()).spawn().ok()?;
    // Read while it runs: `tailscale status --json` can be bigger than a pipe holds, and waiting for it to finish
    // first left both waiting until the time ran out (so your devices were never paired again by themselves).
    let mut out = child.stdout.take()?;
    let reader = std::thread::spawn(move || { use std::io::Read; let mut b = Vec::new(); let _ = out.read_to_end(&mut b); b });
    let t = std::time::Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if t.elapsed() > WAIT => { let _ = child.kill(); let _ = child.wait(); let _ = reader.join(); return None; }
            Ok(None) => std::thread::sleep(Duration::from_millis(50)),
            Err(_) => { let _ = child.kill(); let _ = child.wait(); let _ = reader.join(); return None; }
        }
    }
    serde_json::from_slice(&reader.join().ok()?).ok()
}

/// A Tailscale address (100.64.0.0/10, fd7a:115c:a1e0::/48).
pub fn is_tailnet(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => { let o = v.octets(); o[0] == 100 && (o[1] & 0xc0) == 64 }
        IpAddr::V6(v) => { let s = v.segments(); s[0] == 0xfd7a && s[1] == 0x115c && s[2] == 0xa1e0 }
    }
}

/// This device on Tailscale: its user's id and its addresses (Tailscale running and signed in).
#[derive(Debug, Clone, PartialEq)]
pub struct Me { pub user: String, pub ips: Vec<IpAddr>, pub host: String }

/// Another device of the same user that Tailscale says is online: its name and addresses.
#[derive(Debug, Clone, PartialEq)]
pub struct Mate { pub host: String, pub ips: Vec<IpAddr> }

fn user_id(v: &Value) -> String {
    match v { Value::Number(n) => n.to_string(), Value::String(s) => s.clone(), _ => String::new() }
}

fn ips(v: &Value) -> Vec<IpAddr> {
    v.as_array().map(|a| a.iter().filter_map(|x| x.as_str()?.parse().ok()).filter(|ip: &IpAddr| is_tailnet(*ip)).collect()).unwrap_or_default()
}

/// From `tailscale status --json`: this device and the online devices signed in with the same account (no tagged
/// ones: a tag replaces the user, and shared-in devices have another user).
pub fn from_status(st: &Value) -> Option<(Me, Vec<Mate>)> {
    if st["BackendState"].as_str() != Some("Running") { return None; }
    let me = &st["Self"];
    let user = user_id(&me["UserID"]);
    if user.is_empty() || user == "0" { return None; }
    if me["Tags"].as_array().map(|t| !t.is_empty()).unwrap_or(false) { return None; }
    let my_ips = ips(&me["TailscaleIPs"]);
    if my_ips.is_empty() { return None; }
    let mut mates = Vec::new();
    if let Some(peers) = st["Peer"].as_object() {
        for p in peers.values() {
            if user_id(&p["UserID"]) != user { continue; }
            if p["Tags"].as_array().map(|t| !t.is_empty()).unwrap_or(false) { continue; }
            if p["Online"] != true { continue; }
            if p["ShareeNode"] == true { continue; }
            let a = ips(&p["TailscaleIPs"]);
            if a.is_empty() { continue; }
            mates.push(Mate { host: p["HostName"].as_str().unwrap_or("").to_string(), ips: a });
        }
    }
    Some((Me { user, ips: my_ips, host: me["HostName"].as_str().unwrap_or("").to_lowercase() }, mates))
}

/// Every device on your Tailscale account but this one, online or not, for the one list of your devices (the owner,
/// Dec 3, 2026: "Both link and Tail scale need to be connected cant have them 2 diffrent things"): its Tailscale name,
/// addresses, system and whether it's on.
pub fn everyone(st: &Value) -> Vec<Value> {
    let user = user_id(&st["Self"]["UserID"]);
    let mut v: Vec<Value> = st["Peer"].as_object().map(|m| m.values()
        .filter(|p| !user.is_empty() && user_id(&p["UserID"]) == user && !p["Tags"].as_array().map(|t| !t.is_empty()).unwrap_or(false) && p["ShareeNode"] != true)
        .map(|p| json!({"host": p["HostName"].as_str().unwrap_or("").to_lowercase(), "os": p["OS"].as_str().unwrap_or(""),
                        "online": p["Online"] == true, "ips": ips(&p["TailscaleIPs"]).iter().map(|i| i.to_string()).collect::<Vec<_>>()}))
        .collect()).unwrap_or_default();
    v.sort_by(|a, b| a["host"].as_str().cmp(&b["host"].as_str()));
    v
}

/// What a device is to this one when pairing by itself: this device's own choice for it first ("mine", "family",
/// "friend"); else what the other device chose for this one (it marked this one family: this one is the family member's
/// device, the other helps on it, so here the other is a "helper"; friend: friend); else yours. Returns the relation and
/// the family side ("member": it's a family member's device, this one helps on it; "helper": it helps on this one).
pub fn pick(mine: Option<&str>, theirs_for_me: Option<&str>) -> (crate::state::Rel, &'static str) {
    use crate::state::Rel;
    match (mine, theirs_for_me) {
        (Some("family"), _) => (Rel::Family, "member"),
        (Some("friend"), _) => (Rel::Friend, ""),
        (Some("mine"), _) => (Rel::Mine, ""),
        (_, Some("family")) => (Rel::Family, "helper"),
        (_, Some("friend")) => (Rel::Friend, ""),
        _ => (Rel::Mine, ""),
    }
}

/// From `tailscale whois --json IP`: the user that address belongs to (empty for a tagged device).
pub fn user_of_whois(v: &Value) -> String {
    if v["Node"]["Tags"].as_array().map(|t| !t.is_empty()).unwrap_or(false) { return String::new(); }
    user_id(&v["UserProfile"]["ID"])
}

async fn status() -> Option<(Me, Vec<Mate>, Vec<Value>)> {
    tokio::task::spawn_blocking(|| run_json(&["status", "--json"]).and_then(|v| from_status(&v).map(|(m, ms)| (m, ms, everyone(&v))))).await.ok().flatten()
}

async fn whois(ip: IpAddr) -> String {
    tokio::task::spawn_blocking(move || run_json(&["whois", "--json", &ip.to_string()]).map(|v| user_of_whois(&v)).unwrap_or_default()).await.unwrap_or_default()
}

/// What one side says about itself.
pub fn hello(n: &Node, host: &str) -> Value {
    let relay = n.ep.addr().relay_urls().next().map(|r| r.to_string());
    let kinds: serde_json::Map<String, Value> = crate::lock(&n.cfg).kinds.iter().filter(|(_, r)| *r != "mine").map(|(h, r)| (h.clone(), json!(r))).collect();
    json!({"v": 1, "hearth": "tailnet", "id": n.me, "name": n.name(), "kind": n.kind, "edition": n.edition, "port": n.port, "relay": relay,
           "host": host, "kinds": kinds})
}

/// Whether the other side's hello is a Hearth device's we may add: a valid id that isn't this device's, not removed,
/// not paired already (whatever it is to this device, it stays that).
pub fn may_add(n: &Node, v: &Value) -> Option<(String, String)> {
    if v["hearth"].as_str() != Some("tailnet") { return None; }
    let id = v["id"].as_str()?.to_string();
    if id == n.me || id.parse::<iroh::PublicKey>().is_err() { return None; }
    let ps = crate::lock(&n.peers);
    if ps.get(&id).is_some() || ps.removed.iter().any(|r| r.id == id) { return None; }
    let name: String = v["name"].as_str().unwrap_or("").trim().chars().filter(|c| !c.is_control()).take(40).collect();
    Some((id, if name.is_empty() { "A Hearth device".into() } else { name }))
}

fn on(n: &Node) -> bool { crate::lock(&n.cfg).tailscale }

/// How long one of your devices has to be unheard from before a new identity at its Tailscale address is taken as
/// that device come back (a reinstall, a lost identity file), not a second device.
pub const STALE_MS: u64 = 10 * 60 * 1000;

/// One of your own devices that has gone quiet at this Tailscale address (or with this name) while a device with a new
/// identity answers there, proven by Tailscale to be on your account: that device came back with a new identity
/// (the owner, Dec 3, 2026: "that should not happen"). Its old pairing is the one to replace; only yours, never a
/// family member's or a friend's, and never one heard from in the last ten minutes.
pub fn came_back(list: &[crate::state::Peer], new_id: &str, ip: IpAddr, name: &str, now: u64) -> Option<String> {
    let norm = |s: &str| s.to_lowercase().chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>();
    list.iter()
        .filter(|p| p.id != new_id && p.mine() && now.saturating_sub(p.last_seen) > STALE_MS)
        .find(|p| p.addrs.iter().filter_map(|a| a.parse::<SocketAddr>().ok()).any(|a| a.ip() == ip) || (!name.is_empty() && norm(&p.name) == norm(name)))
        .map(|p| p.id.clone())
}

impl Node {
    /// Adds a device Tailscale proved is on your account, as one of yours (its Tailscale address remembered so Hearth
    /// Link reaches it straight over Tailscale), and tells the person.
    fn tailnet_add(self: &Arc<Self>, id: &str, name: &str, ip: IpAddr, v: &Value, my_host: &str) {
        // The same device with a new identity: its old, dead pairing goes (not as "removed": it's the same device).
        let old = { let ps = crate::lock(&self.peers); came_back(&ps.list, id, ip, name, crate::now_ms()) };
        if let Some(old) = &old {
            crate::lock(&self.peers).remove(old);
            eprintln!("hearth-link: tailscale: {name} came back with a new identity: its old pairing ({old}) replaced");
        }
        let relay = v["relay"].as_str().filter(|r| crate::state::valid_relay_url(r)).map(str::to_string);
        // Yours, a family member's or a friend's: the person's choice here, else the other device's choice for this one.
        let their_host = v["host"].as_str().map(str::to_lowercase).unwrap_or_default();
        let mine = { let c = crate::lock(&self.cfg); c.kinds.get(&their_host).or_else(|| c.kinds.get(&name.to_lowercase())).cloned() };
        let theirs = v["kinds"][my_host].as_str().map(str::to_string);
        let (rel, side) = pick(mine.as_deref(), theirs.as_deref());
        self.add_peer(id, name, relay, rel, side);
        {
            let mut ps = crate::lock(&self.peers);
            if let Some(p) = ps.get_mut(id) {
                let port = v["port"].as_u64().filter(|p| *p > 0 && *p < 65536).unwrap_or(crate::QUIC_PORT as u64) as u16;
                let a = SocketAddr::new(ip, port).to_string();
                if !p.addrs.contains(&a) { p.addrs.insert(0, a); }
                if let Some(k) = v["kind"].as_str().filter(|k| crate::discovery::KINDS.contains(k)) { p.kind = k.to_string(); }
            }
            let _ = ps.save();
        }
        eprintln!("hearth-link: tailscale: paired with {name} (signed in to Tailscale with your account)");
        let what = match (rel, side) {
            (crate::state::Rel::Family, "member") => "as a family member's device: you can help on it, nothing of yours goes onto it",
            (crate::state::Rel::Family, _) => "as a family member's device that helps on this one",
            (crate::state::Rel::Friend, _) => "as a friend's device, for copying games only",
            _ => "as one of your devices",
        };
        if old.is_some() {
            notify(&format!("{name} is connected again"), &format!("It came back with a new identity, so Hearth paired it again by itself, {what}."));
        } else {
            notify(&format!("Paired with {name}"), &format!("It's on your Tailscale account, so Hearth paired it by itself, {what}. Settings › Your devices can change that."));
        }
        self.family_after_pairing(id);
        let (n, id) = (self.clone(), id.to_string());
        tokio::spawn(async move { tokio::time::sleep(Duration::from_secs(1)).await; let _ = n.sync_with(&id).await; });
    }

    /// Pairs your Tailscale devices now, not at the next minute (PC Remote Play asks before playing a PC Hearth Link
    /// hasn't paired yet, so nobody types a PIN: the owner, Dec 3, 2026, "the entire goal is not to type any pins").
    /// The same checks as the round: your account (proven by Tailscale), your Mine / Family / Friend choice.
    pub async fn tailnet_now(self: &Arc<Self>) -> Vec<Value> {
        if on(self) {
            if let Some((me, mates, all)) = status().await {
                *crate::lock(&self.tailnet_seen) = all;
                self.tailnet_round(&me, &mates).await;
            }
        }
        self.tailnet_list()
    }

    /// The listener (on this device's Tailscale addresses only) and the minute-by-minute round.
    pub fn tailnet_start(self: &Arc<Self>) {
        let n = self.clone();
        tokio::spawn(async move {
            let mut bound: Vec<(IpAddr, tokio::task::JoinHandle<()>)> = Vec::new();
            loop {
                if on(&n) && !crate::game_running() {
                    if let Some((me, mates, all)) = status().await {
                        *crate::lock(&n.tailnet_seen) = all;
                        // listen on each of this device's Tailscale addresses (again when they change)
                        bound.retain(|(ip, h)| me.ips.contains(ip) && !h.is_finished());
                        for ip in &me.ips {
                            if bound.iter().any(|(b, _)| b == ip) { continue; }
                            match tokio::net::TcpListener::bind(SocketAddr::new(*ip, PORT)).await {
                                Ok(l) => { let n2 = n.clone(); let (u, h) = (me.user.clone(), me.host.clone()); bound.push((*ip, tokio::spawn(async move { n2.tailnet_listen(l, u, h).await }))); }
                                Err(e) => eprintln!("hearth-link: tailscale: can't listen on {ip}:{PORT}: {e}"),
                            }
                        }
                        n.tailnet_round(&me, &mates).await;
                    }
                }
                tokio::time::sleep(EVERY).await;
            }
        });
    }

    async fn tailnet_listen(self: Arc<Self>, l: tokio::net::TcpListener, user: String, host: String) {
        loop {
            let Ok((s, from)) = l.accept().await else { return };
            let (n, u, h) = (self.clone(), user.clone(), host.clone());
            tokio::spawn(async move { let _ = tokio::time::timeout(WAIT * 2, n.tailnet_answer(s, from, u, h)).await; });
        }
    }

    /// A device asked: only when this device's switch is on and Tailscale says it's on the same account.
    async fn tailnet_answer(self: Arc<Self>, s: tokio::net::TcpStream, from: SocketAddr, user: String, host: String) {
        if !on(&self) || !is_tailnet(from.ip()) { return; }
        if whois(from.ip()).await != user { eprintln!("hearth-link: tailscale: {} isn't on your Tailscale account: not paired", from.ip()); return; }
        let (r, mut w) = s.into_split();
        let mut line = String::new();
        if BufReader::new(r.take(4096)).read_line(&mut line).await.is_err() { return; }
        let Ok(v) = serde_json::from_str::<Value>(&line) else { return };
        let mut out = serde_json::to_vec(&hello(&self, &host)).unwrap_or_default();
        out.push(b'\n');
        if w.write_all(&out).await.is_err() { return; }
        if let Some((id, name)) = may_add(&self, &v) { self.tailnet_add(&id, &name, from.ip(), &v, &host); }
    }

    /// Asks each online device of your account that isn't paired yet.
    async fn tailnet_round(self: &Arc<Self>, me: &Me, mates: &[Mate]) {
        // addresses of devices already paired, so they aren't asked every minute
        // (a device gone quiet for ten minutes is asked again: it may have come back with a new identity)
        let now = crate::now_ms();
        let known: Vec<IpAddr> = crate::lock(&self.peers).list.iter().filter(|p| now.saturating_sub(p.last_seen) <= STALE_MS)
            .flat_map(|p| p.addrs.iter().filter_map(|a| a.parse::<SocketAddr>().ok().map(|s| s.ip()))).collect();
        for m in mates {
            let Some(ip) = m.ips.iter().find(|ip| ip.is_ipv4()).or(m.ips.first()).copied() else { continue };
            if known.contains(&ip) || me.ips.contains(&ip) { continue; }
            let n = self.clone();
            let (user, host) = (me.user.clone(), me.host.clone());
            let _ = tokio::time::timeout(WAIT * 2, async move {
                let Ok(Ok(s)) = tokio::time::timeout(WAIT, tokio::net::TcpStream::connect(SocketAddr::new(ip, PORT))).await else { return };
                if whois(ip).await != user { return; }
                let (r, mut w) = s.into_split();
                let mut out = serde_json::to_vec(&hello(&n, &host)).unwrap_or_default();
                out.push(b'\n');
                if w.write_all(&out).await.is_err() { return; }
                let mut line = String::new();
                if BufReader::new(r.take(4096)).read_line(&mut line).await.is_err() { return; }
                let Ok(v) = serde_json::from_str::<Value>(&line) else { return };
                if let Some((id, name)) = may_add(&n, &v) { n.tailnet_add(&id, &name, ip, &v, &host); }
            }).await;
        }
    }
}

use tokio::io::AsyncReadExt as _;

fn notify(title: &str, body: &str) {
    if let Some(ns) = crate::moonlight::which("notify-send") {
        let _ = std::process::Command::new(ns).args(["-a", "Hearth", title, body]).stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().map(hearth_core::procs::detach);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn st() -> Value {
        json!({"BackendState": "Running",
            "Self": {"UserID": 111, "TailscaleIPs": ["100.64.20.24", "fd7a:115c:a1e0::1"], "HostName": "nvidia-pc"},
            "Peer": {
                "a": {"UserID": 111, "Online": true, "HostName": "laptop", "TailscaleIPs": ["100.64.20.25"]},
                "b": {"UserID": 111, "Online": false, "HostName": "ally", "TailscaleIPs": ["100.64.20.26"]},
                "c": {"UserID": 222, "Online": true, "HostName": "dads-pc", "TailscaleIPs": ["100.64.20.27"]},
                "d": {"UserID": 111, "Online": true, "HostName": "server", "Tags": ["tag:server"], "TailscaleIPs": ["100.64.20.28"]},
                "e": {"UserID": 111, "Online": true, "HostName": "shared", "ShareeNode": true, "TailscaleIPs": ["100.64.20.29"]}
            }})
    }

    #[test]
    fn only_online_untagged_devices_of_the_same_account() {
        let (me, mates) = from_status(&st()).unwrap();
        assert_eq!(me.user, "111");
        assert_eq!(me.ips.len(), 2);
        assert_eq!(mates.iter().map(|m| m.host.as_str()).collect::<Vec<_>>(), vec!["laptop"]);
    }

    #[test]
    fn not_running_or_tagged_here_is_nothing() {
        let mut s = st(); s["BackendState"] = json!("NeedsLogin");
        assert!(from_status(&s).is_none());
        let mut s = st(); s["Self"]["Tags"] = json!(["tag:x"]);
        assert!(from_status(&s).is_none());
    }

    #[test]
    fn whois_user_and_tagged() {
        assert_eq!(user_of_whois(&json!({"UserProfile": {"ID": 111}, "Node": {}})), "111");
        assert_eq!(user_of_whois(&json!({"UserProfile": {"ID": 111}, "Node": {"Tags": ["tag:a"]}})), "");
    }

    #[test]
    fn your_choice_for_a_device_wins_whatever_account_it_is_on() {
        use crate::state::Rel;
        // Dad's PC on your Tailscale account, marked family here: a family member's device you help on
        assert_eq!(pick(Some("family"), None), (Rel::Family, "member"));
        // on Dad's PC: you marked it family, so your device is the family member who helps there, never "his"
        assert_eq!(pick(None, Some("family")), (Rel::Family, "helper"));
        // a friend's device stays a friend's, both ways
        assert_eq!(pick(Some("friend"), None), (Rel::Friend, ""));
        assert_eq!(pick(None, Some("friend")), (Rel::Friend, ""));
        // this device's own choice beats the other's
        assert_eq!(pick(Some("mine"), Some("family")), (Rel::Mine, ""));
        // nothing chosen: yours, as before
        assert_eq!(pick(None, None), (Rel::Mine, ""));
    }

    #[test]
    fn every_device_on_the_account_is_listed() {
        let st = json!({"BackendState": "Running", "Self": {"UserID": 7, "HostName": "chris-hearth-laptop", "TailscaleIPs": ["100.64.20.15"]},
            "Peer": {"a": {"UserID": 7, "HostName": "chris-hearth", "OS": "linux", "Online": true, "TailscaleIPs": ["100.64.20.11"]},
                     "b": {"UserID": 7, "HostName": "chris-hearth-legiongo", "OS": "linux", "Online": false, "TailscaleIPs": ["100.64.20.19"]},
                     "c": {"UserID": 7, "HostName": "iPhone172", "OS": "iOS", "Online": true, "TailscaleIPs": ["100.64.20.13"]},
                     "d": {"UserID": 9, "HostName": "someone-else", "Online": true, "TailscaleIPs": ["100.1.1.1"]}}});
        let all = everyone(&st);
        assert_eq!(all.len(), 3, "offline ones too, not another account's");
        assert_eq!(all[0]["host"], "chris-hearth");
        assert_eq!(all[1]["online"], false);
        assert_eq!(all[2]["host"], "iphone172");
        assert_eq!(from_status(&st).unwrap().0.host, "chris-hearth-laptop");
    }

    #[test]
    fn a_big_tailscale_answer_is_read_whole() {
        // bigger than a pipe holds (64 KB): came back as nothing before
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("tailscale");
        std::fs::write(&f, "#!/bin/sh\nprintf '{\"BackendState\":\"Running\",\"Pad\":\"'\nyes x | head -c 300000 | tr -d '\\n'\nprintf '\"}'\n").unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o755)).unwrap();
        std::env::set_var("HEARTH_TAILSCALE", &f);
        let v = run_json(&["status", "--json"]).expect("read whole");
        assert_eq!(v["BackendState"], "Running");
        assert!(v["Pad"].as_str().unwrap().len() > 100_000);
        std::env::remove_var("HEARTH_TAILSCALE");
    }

    #[test]
    fn a_device_that_came_back_with_a_new_identity_replaces_its_dead_pairing() {
        use crate::state::{Peer, Rel};
        let now = 100 * 60 * 1000;
        let ip: IpAddr = "100.64.20.11".parse().unwrap();
        let mut old = Peer { id: "old".into(), name: "chris-hearth".into(), last_seen: 1, addrs: vec!["100.64.20.11:47740".into()], ..Default::default() };
        old.set_rel(Rel::Mine, "");
        // quiet for a long time, same address: replaced
        assert_eq!(came_back(&[old.clone()], "new", ip, "chris-hearth", now).as_deref(), Some("old"));
        // same name, different address: replaced too
        assert_eq!(came_back(&[old.clone()], "new", "100.1.2.3".parse().unwrap(), "Chris-Hearth", now).as_deref(), Some("old"));
        // heard from a minute ago: a second device, not the same one
        let mut live = old.clone(); live.last_seen = now - 60_000;
        assert_eq!(came_back(&[live], "new", ip, "chris-hearth", now), None);
        // a family member's or a friend's device is never replaced
        let mut fam = old.clone(); fam.set_rel(Rel::Family, "theirs");
        assert_eq!(came_back(&[fam], "new", ip, "chris-hearth", now), None);
        // the device itself (same id): nothing to replace
        assert_eq!(came_back(&[old], "old", ip, "chris-hearth", now), None);
    }

    #[test]
    fn tailnet_addresses() {
        assert!(is_tailnet("100.64.0.1".parse().unwrap()));
        assert!(is_tailnet("100.127.255.254".parse().unwrap()));
        assert!(!is_tailnet("100.128.0.1".parse().unwrap()));
        assert!(!is_tailnet("192.168.1.2".parse().unwrap()));
        assert!(is_tailnet("fd7a:115c:a1e0::5".parse().unwrap()));
    }
}
