//! The service: one iroh endpoint (this device's key, ALPNs for pairing and for everything else), the paired devices,
//! the copies coming here, and the answers to other devices and to the UI.
//!
//! Requests from a paired device (one stream each, wire.rs):
//!   hello {name, signedIn}            names and which stores each side is signed in to (never any sign-in itself)
//!   games                             the games this device can send
//!   manifest {game, prefix}           a game's file list (xfer.rs)
//!   hashes {game, items}              chunk hashes of files, to send only what differs
//!   chunks {game, items, z}           the chunks themselves
//!   sync {fields, play, rev, got}     Hearth data (sync.rs); the answer is this device's
//!   offer {game}                      "I'd like to send you this game" (accepted here, then pulled)
//!   unpair                            the other device unpaired: forget it here too
//!   storage.*, archive.*, backup.*    Hearth Storage (storage.rs)
//!   cache.*, updates.*                Hearth Storage's game and update caches (cache.rs)
//!   handoff.*                         "Continue on this device" (handoff.rs)
//!   input.layouts                     this device's controller layouts (inputs.rs)
//!   update.*                          update every device at once (fleet.rs)
//!   ai.*                              local AI over Hearth Link (ai.rs)
//!   tv.play, tv.read                  Send to TV (tv.rs)
//! A connection from a device that isn't paired is closed at once (except pairing, while a code is showing).
//!
//! Pairing (pair.rs) logs every step to the journal ("hearth-link: pairing: ..."), never a code.

use crate::state::{Config, Peers, Relay};
use crate::sync::{Sources, SyncState};
use crate::wire;
use crate::xfer::Job;
use iroh::endpoint::{presets, Connection, QuicTransportConfig, VarInt};
use iroh::{Endpoint, EndpointAddr, RelayMode, TransportAddr};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct Found { pub id: String, pub name: String, pub addr: SocketAddr, pub pairing: bool, pub at: u64, pub kind: String, pub edition: String }

#[derive(Debug, Clone)]
pub struct Offer { pub id: String, pub peer: String, pub game: Value, pub at: u64 }

/// What this device is sending right now (per peer and game): bytes and when the last chunk went.
#[derive(Debug, Clone, Default)]
pub struct Sending { pub title: String, pub bytes: u64, pub at: u64, pub streams: u32 }

pub struct Node {
    pub ep: Endpoint,
    pub me: String,
    pub dir: PathBuf,
    pub home: PathBuf,
    pub port: u16,
    pub cfg: Mutex<Config>,
    pub peers: Mutex<Peers>,
    pub found: Mutex<HashMap<String, Found>>,
    /// The codes on screen (pair.rs).
    pub pairing: Mutex<Option<crate::pair::Pairing>>,
    /// A pairing attempt is running here (they're taken one at a time, so wrong tries can't pile up in parallel).
    pub pair_busy: AtomicBool,
    /// What just happened with pairing, for this device's screen: {state: checking|wrong|paired|locked|expired, name, ...}.
    pub pair_event: Mutex<Option<Value>>,
    /// This device pairing with another (pair.join running): {state: looking|found|connecting|checking, name}.
    pub joining: Mutex<Option<Value>>,
    /// Bumped whenever the short code changes: its publisher stops when it no longer matches.
    pub net_gen: AtomicU64,
    pub kind: String,
    pub edition: String,
    pub jobs: Mutex<Vec<Arc<Job>>>,
    pub offers: Mutex<Vec<Offer>>,
    pub conns: tokio::sync::Mutex<HashMap<String, Connection>>,
    /// One dial at a time for each device (never one for all of them: `connect`).
    pub dialing: Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>,
    pub remote_games: Mutex<HashMap<String, (u64, Value)>>,
    pub game_cache: Mutex<HashMap<String, (Instant, Arc<crate::games::LocalGame>)>>,
    pub sync: Mutex<SyncState>,
    pub sync_info: Mutex<HashMap<String, Value>>,
    /// Every device on this device's Tailscale account, as Tailscale last listed them (tailnet.rs, each minute).
    pub tailnet_seen: Mutex<Vec<Value>>,
    pub src: Sources,
    pub sending: Mutex<HashMap<String, Sending>>,
    pub sent_bytes: AtomicU64,
    pub announce_now: tokio::sync::Notify,
    /// Hearth Storage: this device as a home server, or using one (storage.rs).
    pub storage: crate::storage::Storage,
    /// Family and friends with Moonlight (moonlight.rs): who's connected to this PC, or this PC to another.
    pub moon: crate::moonlight::Moon,
}

/// Says no to a pairing connection, in words the other device shows (a close reason doesn't reach it): pairing
/// isn't open, another device is pairing, the code ran out.
async fn refuse(conn: Connection, why: String) {
    let r = tokio::time::timeout(Duration::from_secs(5), async {
        let (mut s, mut r) = conn.accept_bi().await.map_err(|e| e.to_string())?;
        let _ = wire::read_msg(&mut r).await;
        wire::write_msg(&mut s, &json!({"error": why})).await?;
        let _ = s.finish();
        Ok::<(), String>(())
    }).await;
    if matches!(r, Ok(Ok(()))) { let _ = tokio::time::timeout(Duration::from_secs(2), conn.closed()).await; }
    conn.close(VarInt::from_u32(403), b"pairing refused");
}

fn transport() -> QuicTransportConfig {
    // HEARTH_LINK_TUNING=default: iroh's own settings (to compare).
    if std::env::var("HEARTH_LINK_TUNING").as_deref() == Ok("default") { return QuicTransportConfig::builder().max_concurrent_bidi_streams(VarInt::from_u32(256)).build(); }
    // Throughput comes from many streams side by side (16 by default), each with a 2 MiB window: 16 × 2 MiB in
    // flight fills 2.5 Gbit/s up to ~100 ms away. Not bigger per stream: QUIC's reassembly (noq) closes the
    // connection when one stream's buffer has more than 1024 gaps (lost packets), and 2 MiB is at most ~870 of
    // them at the smallest packet size; 32 MiB windows did hit that on a lossy moment.
    QuicTransportConfig::builder()
        .stream_receive_window(VarInt::from_u32(2 << 20))
        .receive_window(VarInt::from_u32(96 << 20))
        .send_window(96 << 20)
        .max_concurrent_bidi_streams(VarInt::from_u32(256))
        .max_concurrent_uni_streams(VarInt::from_u32(16))
        .build()
}

/// The relay setting as iroh's: $HEARTH_LINK_RELAY (a URL, or "off") overrides it (tests).
fn relay_mode(cfg: &Config) -> (RelayMode, bool) {
    if let Ok(r) = std::env::var("HEARTH_LINK_RELAY") {
        if r == "off" { return (RelayMode::Disabled, false); }
        if let Ok(u) = r.parse::<iroh::RelayUrl>() { return (RelayMode::custom([u]), false); }
    }
    match cfg.relay {
        Relay::Default => (RelayMode::Default, true),
        Relay::Custom => match cfg.relay_url.parse::<iroh::RelayUrl>() { Ok(u) => (RelayMode::custom([u]), true), Err(_) => (RelayMode::Default, true) },
        Relay::Off => (RelayMode::Disabled, false),
    }
}

async fn bind(key: iroh::SecretKey, cfg: &Config, port: u16) -> Result<Endpoint, String> {
    let (mode, lookup) = relay_mode(cfg);
    let b = if lookup && std::env::var_os("HEARTH_LINK_NO_DNS").is_none() { Endpoint::builder(presets::N0) } else { Endpoint::builder(presets::Minimal) };
    let b = b.secret_key(key).alpns(vec![crate::ALPN_PAIR.to_vec(), crate::ALPN_LINK.to_vec(), crate::moonlight::ALPN.to_vec(), crate::net::ALPN.to_vec()]).transport_config(transport()).relay_mode(mode);
    let b = b.bind_addr(SocketAddr::from(([0, 0, 0, 0], port))).map_err(|e| e.to_string())?;
    b.bind().await.map_err(|e| e.to_string())
}

fn signed_in_here(home: &std::path::Path) -> Value {
    // Only whether: these are file checks, nothing of a sign-in is read or sent.
    let steam = hearth_core::steam::steam_path(home).map(|s| s.join("config/loginusers.vdf").exists()).unwrap_or(false);
    json!({"steam": steam, "epic": hearth_core::stores::signed_in("epic"), "gog": hearth_core::stores::signed_in("gog"), "xbox": hearth_core::stores::signed_in("xbox")})
}

fn store_name(s: &str) -> &'static str { match s { "steam" => "Steam", "epic" => "Epic Games", "gog" => "GOG", "xbox" => "Xbox", _ => "a store" } }

impl Node {
    pub async fn start() -> Result<Arc<Node>, String> {
        let dir = crate::home_dir();
        std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let key = crate::state::load_or_make_key(&dir)?;
        let cfg = Config::load(&dir);
        let want = std::env::var("HEARTH_LINK_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(crate::QUIC_PORT);
        let ep = match bind(key.clone(), &cfg, want).await { Ok(e) => e, Err(_) => bind(key.clone(), &cfg, 0).await? };
        let port = ep.bound_sockets().iter().find(|a| a.is_ipv4()).map(|a| a.port()).unwrap_or(want);
        let me = ep.id().to_string();
        let mut jobs = Vec::new();
        for e in std::fs::read_dir(dir.join("transfers")).into_iter().flatten().flatten() {
            if let Some(j) = Job::load(&e.path()) { jobs.push(Arc::new(j)); }
        }
        let node = Arc::new(Node {
            ep, me, port, home: hearth_core::paths::home(), cfg: Mutex::new(cfg), peers: Mutex::new(Peers::load(&dir)),
            found: Mutex::new(HashMap::new()), pairing: Mutex::new(None), pair_busy: AtomicBool::new(false), pair_event: Mutex::new(None),
            joining: Mutex::new(None), net_gen: AtomicU64::new(0), kind: crate::discovery::device_kind(), edition: crate::discovery::edition(),
            jobs: Mutex::new(jobs), offers: Mutex::new(Vec::new()),
            conns: tokio::sync::Mutex::new(HashMap::new()), dialing: Mutex::new(HashMap::new()), remote_games: Mutex::new(HashMap::new()), game_cache: Mutex::new(HashMap::new()),
            sync: Mutex::new(SyncState::load(&dir)), sync_info: Mutex::new(HashMap::new()), tailnet_seen: Mutex::new(Vec::new()), src: Sources::here(),
            sending: Mutex::new(HashMap::new()), sent_bytes: AtomicU64::new(0), announce_now: tokio::sync::Notify::new(),
            storage: crate::storage::Storage::load(&dir), moon: Default::default(), dir,
        });
        eprintln!("hearth-link: {} ({}, {} {}) on UDP {}", node.name(), node.me, node.kind, node.edition, node.port);
        Ok(node)
    }

    pub fn name(&self) -> String { crate::lock(&self.cfg).display_name() }
    fn key_bytes(&self) -> [u8; 32] { *self.ep.id().as_bytes() }

    /// Runs everything in the background: incoming connections, the network announcements, sync, resuming copies.
    pub fn spawn_all(self: &Arc<Self>) {
        let n = self.clone(); tokio::spawn(async move { n.accept_loop().await });
        let n = self.clone(); tokio::spawn(async move { n.discovery_loop().await });
        let n = self.clone(); tokio::spawn(async move { n.sync_loop().await });
        let n = self.clone(); tokio::spawn(async move { n.clipboard_loop().await });
        self.storage_start();
        self.status_start();
        self.family_start();
        self.tailnet_start();
        self.net_boot();
        self.net_learn_boot();
        self.exit_boot();
        self.cert_boot();
        // The firewall (Anatase has firewalld): our two UDP ports, to the local network only (hearth-link-firewall;
        // Hearth's polkit rule lets it run without a prompt). Over the internet nothing needs opening: hole
        // punching starts from both sides.
        const FW: &str = "/usr/libexec/nimbus/hearth-link-firewall";
        if std::path::Path::new(FW).exists() && std::env::var_os("HEARTH_LINK_NO_FIREWALL").is_none() {
            std::thread::spawn(|| {
                // That rule is for administrators only. Anybody else was asked for an administrator's password every time they
                // signed in: nothing is asked for them (it's open already where an administrator of this PC has signed in).
                let groups = std::process::Command::new("id").arg("-nG").output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
                if !may_open_firewall(&groups) { eprintln!("hearth-link: firewall: left as it is (not an administrator)"); return; }
                let r = std::process::Command::new("pkexec").args([FW, "open", "hearth"]).stdin(std::process::Stdio::null()).output();
                if let Ok(o) = r { eprintln!("hearth-link: firewall: {}", String::from_utf8_lossy(&o.stdout).trim()); }
            });
        }
        // Copies that were running when the service stopped carry on.
        let n = self.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_secs(2)).await;
            let list: Vec<Arc<Job>> = crate::lock(&n.jobs).iter().filter(|j| j.state() == "interrupted").cloned().collect();
            for j in list { n.clone().spawn_job(j); }
        });
    }

    // ------------------------------------------------------------------ connections

    pub(crate) fn addr_of(&self, id: &str, relay: Option<&str>) -> Result<EndpointAddr, String> {
        let pk: iroh::PublicKey = id.parse().map_err(|_| "That isn't a Hearth device's id".to_string())?;
        let mut addrs: Vec<TransportAddr> = Vec::new();
        if let Some(f) = crate::lock(&self.found).get(id) { addrs.push(TransportAddr::Ip(f.addr)); }
        if let Some(p) = crate::lock(&self.peers).get(id) {
            for a in &p.addrs { if let Ok(sa) = a.parse::<SocketAddr>() { let t = TransportAddr::Ip(sa); if !addrs.contains(&t) { addrs.push(t); } } }
            if let Some(r) = p.signed_in.get("relay").and_then(Value::as_str).and_then(|r| r.parse::<iroh::RelayUrl>().ok()) { addrs.push(TransportAddr::Relay(r)); }
        }
        if let Some(r) = relay.and_then(|r| r.parse::<iroh::RelayUrl>().ok()) { addrs.push(TransportAddr::Relay(r)); }
        Ok(EndpointAddr::from_parts(pk, addrs))
    }

    async fn open_conn(&self, id: &str) -> Option<Connection> {
        self.conns.lock().await.get(id).filter(|c| c.close_reason().is_none()).cloned()
    }

    /// Before something a person waits for: a connection kept from before that no longer carries anything (the network
    /// changed, the other device slept) is set aside after 4 seconds, not after QUIC's own half minute. Not closed: a copy
    /// still going over it carries on if it can.
    pub(crate) async fn fresh_conn(&self, id: &str) {
        let Some(c) = self.open_conn(id).await else { return };
        // Any answer will do, a refusal too.
        if tokio::time::timeout(Duration::from_secs(4), wire::request(&c, &json!({"op": "moonlight.hello"}))).await.is_ok() { return; }
        let mut conns = self.conns.lock().await;
        if conns.get(id).map(|m| m.stable_id() == c.stable_id()).unwrap_or(false) { conns.remove(id); }
    }

    /// A connection to a paired device (reused while it's open).
    pub async fn connect(self: &Arc<Self>, id: &str) -> Result<Connection, String> {
        if let Some(c) = self.open_conn(id).await { return Ok(c); }
        // Only this device's dial waits here. The list of connections was held for the whole dial before, so one device
        // that's off or asleep (20 seconds until it's given up) held up every request to every other one: Play took up
        // to 26 seconds with a sleeping handheld on the list.
        let gate = crate::lock(&self.dialing).entry(id.to_string()).or_default().clone();
        let _one = gate.lock().await;
        if let Some(c) = self.open_conn(id).await { return Ok(c); }
        let addr = self.addr_of(id, None)?;
        let name = crate::lock(&self.peers).get(id).map(|p| p.name.clone()).unwrap_or_else(|| "the other device".into());
        let c = match tokio::time::timeout(Duration::from_secs(20), self.ep.connect(addr, crate::ALPN_LINK)).await {
            Ok(Ok(c)) => c,
            Ok(Err(e)) => return Err(format!("Can't reach {name}: {e}")),
            Err(_) => return Err(format!("Can't reach {name} (it's off, asleep or offline)")),
        };
        self.conns.lock().await.insert(id.to_string(), c.clone());
        // Who it is, and what it's signed in to.
        let n = self.clone(); let c2 = c.clone(); let id2 = id.to_string();
        tokio::spawn(async move { let _ = n.hello(&id2, &c2).await; });
        Ok(c)
    }

    /// One request to a paired device; a connection that turns out to be dead (the other device restarted) is
    /// made again once.
    pub async fn request(self: &Arc<Self>, id: &str, req: &Value) -> Result<Value, String> {
        // Nothing goes to a friend's or a family member's device that it isn't let have (family.rs may_ask).
        {
            let op = req["op"].as_str().unwrap_or("");
            let ps = crate::lock(&self.peers);
            if let Some(p) = ps.get(id) { if !crate::family::may_ask(p, op) { return Err(crate::family::refusal(Some(p), op)); } }
        }
        let c = self.connect(id).await?;
        match wire::request(&c, req).await {
            Err(e) if e.starts_with("connection:") && !e.contains("not paired") => {
                // Only the dead one: another request may have made a new connection meanwhile, and closing that
                // would break its request ("connection lost").
                let replaced = c.close_reason().is_some() && self.conns.lock().await.get(id).map(|m| m.close_reason().is_none()).unwrap_or(false);
                if !replaced { self.drop_conn(id).await; }
                let c = self.connect(id).await?;
                wire::request(&c, req).await
            }
            r => r,
        }
    }

    /// The one list of your devices (the owner, Dec 3, 2026: "Both link and Tail scale need to be connected"): every
    /// device on your Tailscale account, each with its Hearth Link pairing when it has one (by its Tailscale address or
    /// its name) and what you chose it to be (mine, family, friend); a device with no Hearth on it shows as just that.
    pub fn tailnet_list(&self) -> Vec<Value> {
        let seen = crate::lock(&self.tailnet_seen).clone();
        let kinds = crate::lock(&self.cfg).kinds.clone();
        let ps = crate::lock(&self.peers);
        let norm = |s: &str| s.to_lowercase().chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>();
        seen.into_iter().map(|mut d| {
            let host = d["host"].as_str().unwrap_or("").to_string();
            let ips: Vec<String> = d["ips"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default();
            let peer = ps.list.iter().find(|p| p.addrs.iter().any(|a| ips.iter().any(|ip| a.starts_with(&format!("{ip}:")) || a.starts_with(&format!("[{ip}]:")))))
                .or_else(|| ps.list.iter().find(|p| norm(&p.name) == norm(&host)));
            d["paired"] = match peer { Some(p) => json!({"id": p.id, "name": p.name, "relation": p.rel().as_str(), "familySide": p.family_side}), None => Value::Null };
            d["kind"] = kinds.get(&host).map(|k| json!(k)).unwrap_or(Value::Null);
            d
        }).collect()
    }

    /// Unpairs a device: forgotten here at once (Remove always works, even for a device that can never answer again:
    /// the owner, Dec 3, "not letting me remove it"), then told in the background if it answers within 15 seconds.
    pub async fn unpair_device(self: &Arc<Self>, id: &str) {
        // One of yours: remembered, so your other devices drop it too (family.rs).
        crate::lock(&self.peers).remove_and_remember(id);
        let (n, id) = (self.clone(), id.to_string());
        tokio::spawn(async move {
            // it's no longer paired here, so the request goes over the connection we may still hold, if any
            let _ = tokio::time::timeout(Duration::from_secs(15), n.request(&id, &json!({"op": "unpair"}))).await;
            n.drop_conn(&id).await;
            n.family_round(None).await;
        });
    }

    pub async fn drop_conn(&self, id: &str) {
        if let Some(c) = self.conns.lock().await.remove(id) { c.close(VarInt::from_u32(0), b"again"); }
    }

    async fn hello(self: &Arc<Self>, id: &str, c: &Connection) -> Result<(), String> {
        let relay = self.ep.addr().relay_urls().next().map(|u| u.to_string());
        let si = if crate::lock(&self.peers).is_mine(id) { signed_in_here(&self.home) } else { json!({}) };
        let r = wire::request(c, &json!({"op": "hello", "name": self.name(), "signedIn": si, "relay": relay, "kind": self.kind, "family": self.family_hello(id)})).await;
        match r {
            Ok(v) => { self.take_hello(id, &v); Ok(()) }
            Err(e) => { self.check_unpaired(id, &e); Err(e) }
        }
    }

    fn take_hello(&self, id: &str, v: &Value) {
        let mut ps = crate::lock(&self.peers);
        if let Some(p) = ps.get_mut(id) {
            if let Some(n) = v["name"].as_str() { p.name = n.chars().filter(|c| !c.is_control()).take(40).collect(); }
            // A friend's device: only its relay is kept (what it's signed in to isn't used for anything).
            let mut si = if p.mine() { v["signedIn"].clone() } else { json!({}) };
            if !si.is_object() { si = json!({}); }
            if let Some(r) = v["relay"].as_str().filter(|r| crate::state::valid_relay_url(r)) { si["relay"] = json!(r); }
            p.signed_in = si;
            if let Some(k) = v["kind"].as_str().filter(|k| crate::discovery::KINDS.contains(k)) { p.kind = k.to_string(); }
            // A family device: what it lets this one have, and (a family member's device to the people who help on
            // it) its network cards, to wake it.
            if p.family() {
                if v["family"]["shares"].is_object() { p.their_shares = crate::family::take_shares(&v["family"]["shares"]); }
                if p.i_help() {
                    if let Some(m) = v["family"]["macs"].as_array() {
                        p.macs = m.iter().filter_map(|m| m.as_str().filter(|m| crate::storage::valid_mac(m)).map(str::to_string)).take(4).collect();
                    }
                }
            }
            p.last_seen = crate::now_ms();
        }
        let _ = ps.save();
    }

    /// What this device says about itself to a family device in hello: its switches toward it, and its network cards
    /// when it's the family member's device (so the people who help on it can wake it).
    fn family_hello(&self, id: &str) -> Value {
        let ps = crate::lock(&self.peers);
        match ps.get(id) {
            Some(p) if p.family() => {
                let macs: Vec<String> = if p.helps_me() { crate::storage::nics().into_iter().map(|n| n.1).take(4).collect() } else { Vec::new() };
                json!({"shares": crate::family::shares_for(p), "macs": macs})
            }
            _ => Value::Null,
        }
    }

    pub(crate) fn add_peer(&self, id: &str, name: &str, relay: Option<String>, rel: crate::state::Rel, side: &str) {
        let mut ps = crate::lock(&self.peers);
        ps.add_paired_as(id, name, rel, side);
        if let (Some(r), Some(p)) = (relay, ps.get_mut(id)) { if !p.signed_in.is_object() { p.signed_in = json!({}); } p.signed_in["relay"] = json!(r); }
        let _ = ps.save();
    }

    /// The other device said it isn't paired with this one anymore (it unpaired while this one was away).
    fn check_unpaired(&self, id: &str, err: &str) {
        if err.contains("not paired") {
            let mut ps = crate::lock(&self.peers);
            // Told about it by another of your devices and never reached yet: it just hasn't heard about this one
            // yet (it will from your other devices), so it's kept.
            if ps.get(id).map(|p| p.introduced_by.is_some() && p.last_seen == 0).unwrap_or(false) { return; }
            eprintln!("hearth-link: {id} unpaired this device");
            ps.remove(id);
        }
    }

    async fn accept_loop(self: Arc<Self>) {
        while let Some(inc) = self.ep.accept().await {
            let n = self.clone();
            tokio::spawn(async move {
                let Ok(conn) = inc.await else { return };
                n.on_conn(conn).await;
            });
        }
    }

    async fn on_conn(self: Arc<Self>, conn: Connection) {
        let remote = conn.remote_id().to_string();
        let alpn = conn.alpn().to_vec();
        if alpn == crate::ALPN_PAIR { return self.host_pair(conn).await; }
        // Moonlight's tunnel: only from a paired device this PC said yes to just now (moonlight.rs).
        if alpn == crate::moonlight::ALPN { return self.moon_tunnel_in(conn).await; }
        // The Hearth network: only your own devices, only while it's on here (net.rs).
        if alpn == crate::net::ALPN { return self.net_in(conn).await; }
        if alpn != crate::ALPN_LINK || !crate::lock(&self.peers).is_paired(&remote) {
            conn.close(VarInt::from_u32(403), b"not paired");
            return;
        }
        let direct = conn.paths().iter().find(|p| p.is_selected()).and_then(|p| match p.remote_addr() { TransportAddr::Ip(a) => Some(*a), _ => None });
        crate::lock(&self.peers).seen(&remote, direct);
        loop {
            let (s, r) = match conn.accept_bi().await { Ok(x) => x, Err(e) => { eprintln!("hearth-link: connection from {remote} ended: {e:?}"); break; } };
            // Hearth Storage answers away from home only when asked to: whether this request came over the local
            // network (a direct path to a local address), checked per request since the path can change.
            let local = conn.paths().iter().find(|p| p.is_selected()).map(|p| match p.remote_addr() { TransportAddr::Ip(a) => crate::discovery::is_local(a.ip()), _ => false }).unwrap_or(false);
            self.storage_local(&remote, local);
            let n = self.clone(); let id = remote.clone();
            tokio::spawn(async move { n.on_stream(id, s, r).await });
        }
    }

    fn set_event(&self, v: Value) {
        let mut v = v;
        v["at"] = json!(crate::now_ms());
        *crate::lock(&self.pair_event) = Some(v);
    }

    /// Pairing ended (paired, stopped, too many tries): the short code's record says so, so a device that looks it
    /// up is told at once.
    fn end_pairing(self: &Arc<Self>) {
        let was = crate::lock(&self.pairing).take();
        self.announce_now.notify_one();
        if let Some((code, until)) = was.and_then(|p| p.net) {
            self.net_gen.fetch_add(1, Ordering::SeqCst);
            if until <= crate::now_ms() { return; }
            let n = self.clone();
            tokio::spawn(async move {
                match crate::lookup::publish(&n.ep, &code, &json!({"v": 1, "gone": true})).await {
                    Ok(_) => eprintln!("hearth-link: pairing: short code withdrawn"),
                    Err(e) => eprintln!("hearth-link: pairing: couldn't withdraw the short code ({e}); it runs out by itself"),
                }
            });
        }
    }

    async fn host_pair(self: Arc<Self>, conn: Connection) {
        let remote = conn.remote_id().to_string();
        let short = remote.get(..8).unwrap_or("").to_string();
        if crate::lock(&self.pairing).is_none() {
            eprintln!("hearth-link: pairing: {short} tried, but pairing isn't open here");
            return refuse(conn, format!("Pairing isn't open on {}: select Pair a device on it first", self.name())).await;
        }
        if self.pair_busy.swap(true, Ordering::SeqCst) {
            eprintln!("hearth-link: pairing: {short} tried while another device was pairing: asked to wait");
            return refuse(conn, format!("{} is pairing with another device right now. Try again in a moment", self.name())).await;
        }
        let pairing = crate::lock(&self.pairing).clone().filter(|x| x.open());
        let Some(pairing) = pairing else {
            self.pair_busy.store(false, Ordering::SeqCst);
            eprintln!("hearth-link: pairing: {short} tried, but the code expired");
            return refuse(conn, format!("That code expired. Get a new one on {}", self.name())).await;
        };
        eprintln!("hearth-link: pairing: {short} connected");
        let relay = self.ep.addr().relay_urls().next().map(|u| u.to_string());
        let left_if_wrong = crate::pair::MAX_TRIES.saturating_sub(pairing.tries + 1);
        let me = self.clone();
        let short2 = short.clone();
        let seen = move |j: &crate::pair::Joiner| {
            eprintln!("hearth-link: pairing: found {} ({short2}), checking the code", j.name);
            me.set_event(json!({"state": "checking", "name": j.name, "kind": j.kind}));
        };
        let r = tokio::time::timeout(Duration::from_secs(30), crate::pair::host(&conn, &self.key_bytes(), &self.name(), relay, &pairing, left_if_wrong, seen)).await;
        self.after_pair_attempt(remote, short, pairing.choice, r);
        // The next attempt is taken only now, with the tries counted.
        self.pair_busy.store(false, Ordering::SeqCst);
    }

    fn after_pair_attempt(self: &Arc<Self>, remote: String, short: String, here: crate::state::Rel, r: Result<Result<crate::pair::Joiner, (crate::pair::HostFail, crate::pair::Joiner)>, tokio::time::error::Elapsed>) {
        let left_if_wrong = crate::lock(&self.pairing).as_ref().map(|p| crate::pair::MAX_TRIES.saturating_sub(p.tries + 1)).unwrap_or(0);
        use crate::pair::HostFail;
        match r {
            Ok(Ok(j)) => {
                let (mut rel, side) = crate::pair::relation(here, j.choice);
                let mut side = side.to_string();
                // Family and friends' "Add a person" (moonlight.rs): a device that's paired already (Dad's PC, one of
                // yours) keeps whose it is; a new one is a friend's.
                let invite = crate::lock(&self.moon.invite).map(|u| u > crate::now_ms()).unwrap_or(false);
                if invite { if let Some(p) = crate::lock(&self.peers).get(&remote) { rel = p.rel(); side = p.family_side.clone(); } }
                let friend = rel == crate::state::Rel::Friend;
                self.add_peer(&remote, &j.name, j.relay.clone(), rel, &side);
                if invite { self.moon_after_pairing(&remote, &j.name); }
                self.end_pairing();
                self.set_event(json!({"state": "paired", "name": j.name, "id": remote, "friend": friend, "relation": rel.as_str(), "familySide": side}));
                eprintln!("hearth-link: pairing: paired with {} ({remote}){}", j.name, rel_words(rel, &side));
                self.family_after_pairing(&remote);
                let n = self.clone();
                tokio::spawn(async move { tokio::time::sleep(Duration::from_secs(1)).await; let _ = n.sync_with(&remote).await; });
            }
            Ok(Err((HostFail::Wrong, j))) => {
                let locked = {
                    let mut p = crate::lock(&self.pairing);
                    match p.as_mut() { Some(x) => { x.tries += 1; x.tries >= crate::pair::MAX_TRIES } None => false }
                };
                if locked {
                    eprintln!("hearth-link: pairing: wrong code from {}: {} wrong codes, pairing stopped", j.name, crate::pair::MAX_TRIES);
                    self.end_pairing();
                    self.set_event(json!({"state": "locked", "name": j.name}));
                } else {
                    eprintln!("hearth-link: pairing: wrong code from {} ({left_if_wrong} {} left)", j.name, if left_if_wrong == 1 { "try" } else { "tries" });
                    self.set_event(json!({"state": "wrong", "name": j.name, "triesLeft": left_if_wrong}));
                }
            }
            Ok(Err((HostFail::Expired, j))) => {
                eprintln!("hearth-link: pairing: {} typed a code that expired", j.name);
                self.set_event(json!({"state": "expired", "name": j.name}));
            }
            Ok(Err((HostFail::Other, j))) => {
                eprintln!("hearth-link: pairing: {} went away before it finished", if j.name.is_empty() { short.as_str() } else { j.name.as_str() });
            }
            Err(_) => eprintln!("hearth-link: pairing: {short} took too long"),
        }
    }

    async fn on_stream(self: Arc<Self>, peer: String, mut s: iroh::endpoint::SendStream, mut r: iroh::endpoint::RecvStream) {
        let req = match wire::read_msg(&mut r).await { Ok(v) => v, Err(_) => return };
        let op = req["op"].as_str().unwrap_or("").to_string();
        // A friend's device only gets what makes sense between two people, a family member's device what its switches
        // let through (family.rs), checked before anything runs.
        let refused: Option<String> = {
            let ps = crate::lock(&self.peers);
            let r = match ps.get(&peer) { Some(p) if crate::family::allowed(p, &op) => None, p => Some(crate::family::refusal(p, &op)) };
            r
        };
        if let Some(why) = refused {
            let _ = wire::write_msg(&mut s, &json!({"error": why})).await;
            let _ = s.finish();
            return;
        }
        if op == "chunks" {
            if let Err(e) = self.serve_chunks(&peer, &req, &mut s).await {
                eprintln!("hearth-link: sending chunks: {e}");
                let _ = s.write_all(&wire::control_frame(wire::T_ERROR, &e)).await;
            }
            let _ = s.finish();
            let _ = tokio::time::timeout(Duration::from_secs(30), s.stopped()).await;
            return;
        }
        if op == "files.put" {
            self.files_receive(&peer, &req, &mut s, &mut r).await;
            return;
        }
        if op == "tv.read" {
            if let Err(e) = self.tv_serve_read(&peer, &req, &mut s).await {
                let _ = s.write_all(&wire::control_frame(wire::T_ERROR, &e)).await;
            }
            let _ = s.finish();
            let _ = tokio::time::timeout(Duration::from_secs(30), s.stopped()).await;
            return;
        }
        if op == "storage.read" || op == "updates.read" {
            if let Err(e) = self.storage_serve_read(&peer, &req, &mut s).await {
                let _ = s.write_all(&wire::control_frame(wire::T_ERROR, &e)).await;
            }
            let _ = s.finish();
            let _ = tokio::time::timeout(Duration::from_secs(30), s.stopped()).await;
            return;
        }
        let reply = match self.clone().answer(&peer, &op, &req).await { Ok(v) => v, Err(e) => json!({"error": e}) };
        let _ = wire::write_msg(&mut s, &reply).await;
        let _ = s.finish();
        let _ = tokio::time::timeout(Duration::from_secs(30), s.stopped()).await;
    }

    /// A game of this device by id, kept for a minute (a copy asks for its files many times). Hearth Storage's
    /// archived games, shared folders and backups (storage.rs) are checked for `peer` every time instead.
    pub(crate) async fn local_game(self: &Arc<Self>, peer: &str, id: &str) -> Result<Arc<crate::games::LocalGame>, String> {
        if crate::storage::is_special(id) {
            // Archived games, shared folders and backups are only for your own devices, and a family member's device
            // while its switch for that is on.
            let what = crate::family::switch_of_item(id);
            if !crate::lock(&self.peers).get(peer).map(|p| p.lets(what)).unwrap_or(false) { return Err("That's only for your own devices".into()); }
            let (n, p, i) = (self.clone(), peer.to_string(), id.to_string());
            return tokio::task::spawn_blocking(move || n.storage_find(&p, &i)).await.map_err(|e| e.to_string())?.map(Arc::new);
        }
        if let Some((t, g)) = crate::lock(&self.game_cache).get(id) { if t.elapsed() < Duration::from_secs(60) { return Ok(g.clone()); } }
        let (home, id2) = (self.home.clone(), id.to_string());
        let g = tokio::task::spawn_blocking(move || crate::games::find(&home, &id2)).await.map_err(|e| e.to_string())?
            .ok_or("That game isn't on this device anymore")?;
        let g = Arc::new(g);
        crate::lock(&self.game_cache).insert(id.to_string(), (Instant::now(), g.clone()));
        Ok(g)
    }

    /// Games go between this device and that one. (The switch is for your own; a friend's device is paired for nothing else.)
    fn copies_with(&self, peer: &str) -> bool { crate::lock(&self.cfg).copies || !crate::lock(&self.peers).is_mine(peer) }

    async fn serve_chunks(self: &Arc<Self>, peer: &str, req: &Value, s: &mut iroh::endpoint::SendStream) -> Result<(), String> {
        let gid = req["game"].as_str().unwrap_or("");
        let game = self.local_game(peer, gid).await?;
        let roots = crate::xfer::root_paths(&game, req["prefix"] == true);
        let items = crate::xfer::parse_items(req)?;
        let z = req["z"] == true;
        let (tx, mut rx) = tokio::sync::mpsc::channel::<bytes::Bytes>(6);
        tokio::task::spawn_blocking(move || crate::xfer::produce(roots, items, z, tx));
        let key = format!("{peer}|{gid}");
        { let mut m = crate::lock(&self.sending); let e = m.entry(key.clone()).or_default(); e.title = game.title.clone(); e.streams += 1; }
        let mut result = Ok(());
        while let Some(b) = rx.recv().await {
            let n = b.len() as u64;
            if let Err(e) = s.write_chunk(b).await { result = Err(e.to_string()); break; }
            self.sent_bytes.fetch_add(n, Ordering::Relaxed);
            let mut m = crate::lock(&self.sending);
            if let Some(e) = m.get_mut(&key) { e.bytes += n; e.at = crate::now_ms(); }
        }
        { let mut m = crate::lock(&self.sending); if let Some(e) = m.get_mut(&key) { e.streams = e.streams.saturating_sub(1); } }
        result
    }

    async fn answer(self: Arc<Self>, peer: &str, op: &str, req: &Value) -> Result<Value, String> {
        match op {
            "hello" => {
                self.take_hello(peer, req);
                let relay = self.ep.addr().relay_urls().next().map(|u| u.to_string());
                let si = if crate::lock(&self.peers).is_mine(peer) { signed_in_here(&self.home) } else { json!({}) };
                Ok(json!({"name": self.name(), "signedIn": si, "relay": relay, "kind": self.kind, "family": self.family_hello(peer)}))
            }
            "games" => {
                if !self.copies_with(peer) { return Ok(json!({"games": []})); }
                let home = self.home.clone();
                let list = tokio::task::spawn_blocking(move || {
                    let mut l = crate::games::list(&home);
                    l.extend(crate::games::list_beacon(&home));
                    l.iter().map(|g| g.to_json()).collect::<Vec<_>>()
                }).await.map_err(|e| e.to_string())?;
                Ok(json!({"games": list}))
            }
            "manifest" => {
                if !self.copies_with(peer) && !crate::storage::is_special(req["game"].as_str().unwrap_or("")) { return Err(format!("{} keeps its games to itself: on it, turn on Settings › Your devices › Games", self.name())); }
                let game = self.local_game(peer, req["game"].as_str().unwrap_or("")).await?;
                let prefix = req["prefix"] == true;
                let mut m = tokio::task::spawn_blocking(move || crate::xfer::manifest_for(&game, prefix)).await.map_err(|e| e.to_string())??;
                // An archived game goes back as the store's own game (its controller layout, its id in the library).
                if let Some(orig) = m["game"]["meta"]["archivedId"].as_str().map(str::to_string) { m["game"]["id"] = json!(orig); }
                Ok(m)
            }
            "hashes" => {
                let game = self.local_game(peer, req["game"].as_str().unwrap_or("")).await?;
                let roots = crate::xfer::root_paths(&game, req["prefix"] == true);
                let req = req.clone();
                tokio::task::spawn_blocking(move || crate::xfer::hash_files(&roots, &req)).await.map_err(|e| e.to_string())?
            }
            "sync" => {
                if crate::game_running() { return Err("playing".into()); }
                if !crate::lock(&self.cfg).sync { return Err("Sync is off on the other device".into()); }
                let n = self.clone(); let peer2 = peer.to_string(); let req = req.clone();
                tokio::task::spawn_blocking(move || n.sync_answer(&peer2, &req)).await.map_err(|e| e.to_string())?
            }
            "offer" => {
                let game = req["game"].clone();
                if game["id"].as_str().is_none() { return Err("No game".into()); }
                let always = crate::lock(&self.cfg).always_accept || crate::lock(&self.peers).get(peer).map(|p| p.always_accept).unwrap_or(false);
                let id = crate::hex(&crate::random_bytes::<8>());
                if always {
                    let store = game["store"].as_str().unwrap_or("");
                    let place = crate::games::check_place(&self.home, store, None)?;
                    self.start_job(peer, &game, place, game["hasPrefix"] == true)?;
                    return Ok(json!({"accepted": true}));
                }
                let mut o = crate::lock(&self.offers);
                o.retain(|x| !(x.peer == peer && x.game["id"] == game["id"]));
                o.push(Offer { id, peer: peer.to_string(), game, at: crate::now_ms() });
                Ok(json!({"accepted": false, "waiting": true}))
            }
            "unpair" => { crate::lock(&self.peers).remove(peer); self.conns.lock().await.remove(peer); Ok(json!({"ok": true})) }
            "ping" => Ok(json!({"ok": true})),
            "family.sync" => self.clone().family_answer(peer, req).await,
            o if o.starts_with("moonlight.") => self.clone().moon_answer(peer, op, req).await,
            o if o.starts_with("family.") => self.clone().family_request(peer, op, req).await,
            "theater.exchange" => self.theater_exchange(peer, req),
            o if o.starts_with("saves.") => self.clone().saves_answer(peer, op, req).await,
            o if o.starts_with("device.") || o.starts_with("devices.") => self.clone().health_answer(peer, op, req).await,
            o if o.starts_with("bench.") => self.clone().bench_answer(peer, op, req).await,
            o if o.starts_with("net.") => self.clone().net_answer(peer, op, req).await,
            o if o.starts_with("handoff.") => self.clone().handoff_answer(peer, op, req).await,
            o if o.starts_with("input.") => self.clone().inputs_answer(peer, op, req).await,
            o if o.starts_with("update.") => self.clone().fleet_answer(peer, op, req).await,
            o if o.starts_with("ai.") => self.clone().ai_answer(peer, op, req).await,
            o if o.starts_with("tv.") => self.clone().tv_answer(peer, op, req).await,
            o if o.starts_with("clip.") => self.clone().clipboard_answer(peer, op, req).await,
            "settings.run" => self.clone().remote_settings_answer(peer, req).await,
            o if o.starts_with("apps.") => self.clone().apps_answer(o).await,
            o if o.starts_with("status.") => self.clone().status_answer(peer, op, req).await,
            o if o.starts_with("decky.") => self.clone().decky_answer(peer, op, req).await,
            o if o.starts_with("memory.") => self.clone().memory_answer(peer, op, req).await,
            o if o.starts_with("storage.") || o.starts_with("archive.") || o.starts_with("backup.") || o.starts_with("cache.") || o.starts_with("updates.") => self.clone().storage_answer(peer, op, req).await,
            _ => Err(format!("Unknown request: {op}")),
        }
    }

    // ------------------------------------------------------------------ sync

    fn sync_answer(&self, peer: &str, req: &Value) -> Result<Value, String> {
        // A family member's device: only the library (favorites, hidden, collections, play time), never settings.
        let family = crate::lock(&self.peers).get(peer).map(|p| p.family()).unwrap_or(false);
        let mut req = req.clone();
        if family { crate::sync::library_only(&mut req); }
        let req = &req;
        let mut s = crate::lock(&self.sync);
        s.scan(&self.me, &self.src);
        let (c, g) = s.merge(&self.me, req);
        s.apply(&self.me, &self.src, &c, &g)?;
        if let Some(r) = req["rev"].as_u64() { s.got.insert(peer.to_string(), r); }
        if let Some(a) = req["got"].as_u64() { s.ack.insert(peer.to_string(), a); }
        let mut out = s.outgoing(peer);
        // Not back what it just sent.
        if let (Some(mine), Some(theirs)) = (out["fields"].as_object_mut(), req["fields"].as_object()) {
            mine.retain(|k, f| theirs.get(k).map(|t| t["t"] != f["t"] || t["d"] != f["d"]).unwrap_or(true));
        }
        if family { crate::sync::library_only(&mut out); }
        s.save(&self.dir)?;
        crate::lock(&self.sync_info).insert(peer.to_string(), json!({"at": crate::now_ms(), "got": c.len(), "playGrew": g.len()}));
        Ok(out)
    }

    pub async fn sync_with(self: &Arc<Self>, peer: &str) -> Result<Value, String> {
        if !crate::lock(&self.cfg).sync { return Err("Sync is off".into()); }
        let family = match crate::lock(&self.peers).get(peer) {
            Some(p) if p.mine() => false,
            // A family member's device: the library only, while its switch is on.
            Some(p) if p.family() && p.lets("library") => true,
            Some(p) if p.family() => return Err("The library syncs with a family member's device only when they turn on Share my game library on it".into()),
            _ => return Err("Settings and the library only sync between your own devices".into()),
        };
        let n = self.clone(); let p = peer.to_string();
        let mut req = tokio::task::spawn_blocking(move || {
            let mut s = crate::lock(&n.sync);
            s.scan(&n.me, &n.src);
            let out = s.outgoing(&p);
            let _ = s.save(&n.dir);
            out
        }).await.map_err(|e| e.to_string())?;
        req["op"] = json!("sync");
        if family { crate::sync::library_only(&mut req); }
        let resp = match self.request(peer, &req).await { Ok(v) => v, Err(e) => { self.check_unpaired(peer, &e); return Err(e.trim_start_matches("connection: ").to_string()); } };
        let n = self.clone(); let p = peer.to_string();
        let mut resp = resp;
        if family { crate::sync::library_only(&mut resp); }
        tokio::task::spawn_blocking(move || {
            let mut s = crate::lock(&n.sync);
            let (c, g) = s.merge(&n.me, &resp);
            s.apply(&n.me, &n.src, &c, &g)?;
            if let Some(r) = resp["rev"].as_u64() { s.got.insert(p.clone(), r); }
            if let Some(a) = resp["got"].as_u64() { s.ack.insert(p.clone(), a); }
            s.save(&n.dir)?;
            let info = json!({"at": crate::now_ms(), "got": c.len(), "playGrew": g.len()});
            crate::lock(&n.sync_info).insert(p, info.clone());
            Ok::<Value, String>(info)
        }).await.map_err(|e| e.to_string())?
    }

    async fn sync_loop(self: Arc<Self>) {
        let mut last_full: Option<Instant> = None;
        loop {
            tokio::time::sleep(Duration::from_secs(30)).await;
            if !crate::lock(&self.cfg).sync || crate::game_running() { continue; }
            let changed = { let n = self.clone(); tokio::task::spawn_blocking(move || { let mut s = crate::lock(&n.sync); let c = s.scan(&n.me, &n.src); let _ = s.save(&n.dir); c }).await.unwrap_or(false) };
            if !changed && last_full.map(|t| t.elapsed() < Duration::from_secs(300)).unwrap_or(false) { continue; }
            last_full = Some(Instant::now());
            let ids: Vec<String> = crate::lock(&self.peers).letting("library").map(|p| p.id.clone()).collect();
            for id in ids { if let Err(e) = self.sync_with(&id).await { eprintln!("hearth-link: sync with {id}: {e}"); } }
        }
    }

    // ------------------------------------------------------------------ the network announcements

    async fn discovery_loop(self: Arc<Self>) {
        let port = std::env::var("HEARTH_LINK_DISCOVERY_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(crate::DISCOVERY_PORT);
        let sock = match crate::discovery::socket(port) { Ok(s) => s, Err(e) => { eprintln!("hearth-link: no network announcements: {e}"); return; } };
        let mut next = Instant::now();
        loop {
            // Only the 6-digit code is for this network; a short code alone (pairing from elsewhere) isn't announced.
            let pairing = crate::lock(&self.pairing).as_ref().map(|p| p.open() && p.lan_code().is_some()).unwrap_or(false);
            if Instant::now() >= next {
                let a = crate::discovery::Announce { id: self.me.clone(), name: self.name(), port: self.port, pairing, kind: self.kind.clone(), edition: self.edition.clone() };
                let bytes = crate::discovery::encode(&a);
                for t in crate::discovery::targets() { let _ = sock.send_to(&bytes, SocketAddr::from((t, port))).await; }
                next = Instant::now() + if pairing { Duration::from_secs(2) } else { Duration::from_secs(15) };
            }
            let wait = next.saturating_duration_since(Instant::now());
            tokio::select! {
                r = async { let mut b = vec![0u8; 2048]; sock.recv_from(&mut b).await.map(|(n, f)| { b.truncate(n); (b, f) }) } => {
                    let Ok((data, from)) = r else { continue };
                    if !crate::discovery::is_local(from.ip()) { continue; }
                    let Some(a) = crate::discovery::decode(&data) else { continue };
                    if a.id == self.me { continue; }
                    let addr = SocketAddr::new(from.ip(), a.port);
                    let was = crate::lock(&self.found).insert(a.id.clone(), Found { id: a.id.clone(), name: a.name.clone(), addr, pairing: a.pairing, at: crate::now_ms(), kind: a.kind.clone(), edition: a.edition.clone() });
                    if a.pairing && !was.as_ref().map(|w| w.pairing).unwrap_or(false) { eprintln!("hearth-link: pairing: {} on this network is showing a code", a.name); }
                    let paired = crate::lock(&self.peers).is_paired(&a.id);
                    if paired {
                        crate::lock(&self.peers).seen(&a.id, Some(addr));
                        // Back on the network after a while: catch up.
                        if was.map(|w| crate::now_ms() - w.at > 120_000).unwrap_or(true) {
                            let n = self.clone(); let id = a.id.clone();
                            tokio::spawn(async move { if !crate::game_running() { let _ = n.sync_with(&id).await; } });
                        }
                    }
                }
                _ = tokio::time::sleep(wait) => {}
                _ = self.announce_now.notified() => { next = Instant::now(); }
            }
        }
    }

    // ------------------------------------------------------------------ copies

    pub fn start_job(self: &Arc<Self>, peer: &str, game: &Value, place: PathBuf, prefix: bool) -> Result<Arc<Job>, String> {
        let gid = game["id"].as_str().ok_or("No game")?.to_string();
        // Hearth Storage's copies (backups, archives) come from several devices with the same ids: per device.
        let per_device = crate::storage::is_special(&gid) || game["store"] == "archive" || game["store"] == "cache";
        if crate::lock(&self.jobs).iter().any(|j| j.game_id == gid && (j.peer == peer || !per_device) && !matches!(j.state().as_str(), "done" | "cancelled" | "error")) {
            return Err("That game is already being copied".into());
        }
        let id = crate::hex(&crate::random_bytes::<8>());
        let job = Arc::new(Job::new(self.dir.join("transfers").join(&id), id, peer.to_string(), gid, game["title"].as_str().unwrap_or("Game").to_string(),
                                    game["store"].as_str().unwrap_or("").to_string(), place, prefix));
        job.save()?;
        crate::lock(&self.jobs).push(job.clone());
        self.clone().spawn_job(job.clone());
        Ok(job)
    }

    /// Runs a copy; while the other device can't be reached it waits and tries again.
    fn spawn_job(self: Arc<Self>, job: Arc<Job>) {
        tokio::spawn(async move {
            loop {
                if job.stop.load(Ordering::SeqCst) || job.cancel.load(Ordering::SeqCst) { break; }
                match self.connect(&job.peer).await {
                    Ok(conn) => {
                        let (streams, compress) = { let c = crate::lock(&self.cfg); (c.streams, c.compress != "off") };
                        let r = crate::xfer::run(job.clone(), conn, self.home.clone(), streams, compress).await;
                        if let Err(e) = &r { eprintln!("hearth-link: copy of {}: {e}", job.title); }
                        // The connection dropped in the middle: wait for it and carry on.
                        let lost = matches!(&r, Err(e) if e.starts_with("The connection broke") || e.starts_with("connection:"));
                        if !lost { break; }
                        self.drop_conn(&job.peer).await;
                        *crate::lock(&job.error) = None;
                        job.set_state("waiting");
                    }
                    Err(e) => { *crate::lock(&job.note) = Some(e); if job.state() != "waiting" { job.set_state("waiting"); } }
                }
                tokio::time::sleep(Duration::from_secs(10)).await;
            }
            if job.state() == "done" { self.storage_job_done(&job).await; }
        });
    }

    fn job(&self, id: &str) -> Result<Arc<Job>, String> { crate::lock(&self.jobs).iter().find(|j| j.id == id).cloned().ok_or_else(|| "No such copy".into()) }

    // ------------------------------------------------------------------ the UI's requests

    pub fn status(&self) -> Value {
        let now = crate::now_ms();
        let found = crate::lock(&self.found).clone();
        let names: HashMap<String, String> = crate::lock(&self.peers).list.iter().map(|p| (p.id.clone(), p.name.clone())).collect();
        let peers: Vec<Value> = crate::lock(&self.peers).list.iter().map(|p| {
            // On this network: heard announcing itself here lately (discovery); otherwise online means over the internet.
            let lan = found.get(&p.id).map(|f| now.saturating_sub(f.at) < 60_000).unwrap_or(false);
            let online = lan || now.saturating_sub(p.last_seen) < 60_000;
            let by = p.introduced_by.as_ref().and_then(|b| names.get(b).cloned());
            json!({"id": p.id, "name": p.name, "pairedAt": p.paired_at, "lastSeen": p.last_seen, "online": online, "lan": lan, "alwaysAccept": p.always_accept,
                   "signedIn": p.signed_in, "sync": crate::lock(&self.sync_info).get(&p.id), "friend": p.rel() == crate::state::Rel::Friend, "introducedBy": by,
                   "relation": p.rel().as_str(), "familySide": p.family_side, "shares": crate::family::shares_for(p), "theirShares": p.their_shares,
                   "canWake": !p.macs.is_empty(),
                   "kind": if p.kind.is_empty() { found.get(&p.id).map(|f| f.kind.clone()).unwrap_or_default() } else { p.kind.clone() }})
        }).collect();
        let paired: Vec<String> = crate::lock(&self.peers).list.iter().map(|p| p.id.clone()).collect();
        // Devices showing a code first (the ones to pick), then by name. A device that stopped announcing a code is
        // only taken as stopped after two missed announcements (they come every 2 s while pairing).
        let mut nearby: Vec<Value> = found.values().filter(|f| !paired.contains(&f.id) && now - f.at < 60_000)
            .map(|f| json!({"id": f.id, "name": f.name, "pairing": f.pairing && now - f.at < 7_000, "addr": f.addr.to_string(), "kind": f.kind, "edition": f.edition})).collect();
        nearby.sort_by(|a, b| (b["pairing"] == true).cmp(&(a["pairing"] == true)).then_with(|| a["name"].as_str().cmp(&b["name"].as_str())));
        let event = crate::lock(&self.pair_event).clone().filter(|e| now.saturating_sub(e["at"].as_u64().unwrap_or(0)) < 60_000);
        let here = signed_in_here(&self.home);
        let mut hints = Vec::new();
        for st in ["steam", "epic", "gog", "xbox"] {
            if here[st] == true { continue; }
            if let Some(p) = crate::lock(&self.peers).mine().find(|p| p.signed_in[st] == true) {
                hints.push(json!({"store": st, "name": store_name(st), "on": p.name, "text": format!("You're signed in to {} on {}: sign in once on this device too", store_name(st), p.name)}));
            }
        }
        let sending: Vec<Value> = crate::lock(&self.sending).iter().filter(|(_, s)| now - s.at < 10_000).map(|(k, s)| {
            let peer = k.split('|').next().unwrap_or("");
            let name = crate::lock(&self.peers).get(peer).map(|p| p.name.clone()).unwrap_or_default();
            json!({"to": name, "title": s.title, "bytes": s.bytes})
        }).collect();
        let relay = self.ep.addr().relay_urls().next().map(|u| u.to_string());
        let offers: Vec<Value> = crate::lock(&self.offers).iter().map(|o| {
            let name = crate::lock(&self.peers).get(&o.peer).map(|p| p.name.clone()).unwrap_or_default();
            json!({"id": o.id, "peer": o.peer, "from": name, "game": o.game, "at": o.at})
        }).collect();
        // Backups and archives other devices put here are on Hearth Storage's page (storage_status), not here.
        let jobs: Vec<Value> = crate::lock(&self.jobs).iter().filter(|j| j.store != "archive" && j.store != "backup" && j.store != "cache" && j.store != "memcache" && j.store != "memback").map(|j| {
            let mut v = j.to_json();
            v["from"] = json!(crate::lock(&self.peers).get(&j.peer).map(|p| p.name.clone()).unwrap_or_default());
            v
        }).collect();
        json!({
            "me": {"id": self.me, "name": self.name(), "port": self.port, "relay": relay, "ticket": self.ticket(), "kind": self.kind, "edition": self.edition},
            "settings": crate::lock(&self.cfg).to_json(),
            "tailnet": self.tailnet_list(),
            "pairing": crate::pair::status_json(&crate::lock(&self.pairing)),
            "pairEvent": event, "joining": crate::lock(&self.joining).clone(), "shortCodes": !crate::lookup::relays().is_empty(),
            "peers": peers, "nearby": nearby, "transfers": jobs, "offers": offers, "sending": sending,
            "signInHints": hints, "sync": crate::lock(&self.sync).summary(), "playing": crate::game_running(),
            "storage": self.storage_status(),
        })
    }

    /// What another device needs to pair with this one from somewhere else: its id, and its relay.
    pub fn ticket(&self) -> String {
        match self.ep.addr().relay_urls().next() { Some(u) => format!("{}@{}", self.me, u), None => self.me.clone() }
    }

    fn set_joining(&self, state: &str, name: &str) { *crate::lock(&self.joining) = Some(json!({"state": state, "name": name, "at": crate::now_ms()})); }

    /// This device's addresses on its networks (for the short code's record: the other device may be on one of them).
    fn local_addrs(&self) -> Vec<String> {
        let mut v: Vec<String> = if_addrs::get_if_addrs().unwrap_or_default().into_iter()
            .filter(|i| !i.is_loopback() && matches!(i.addr, if_addrs::IfAddr::V4(_)))
            .map(|i| SocketAddr::new(i.ip(), self.port).to_string()).collect();
        v.truncate(4);
        v
    }

    /// Makes a short code, publishes where to find this device under it (lookup.rs) and keeps it there while it
    /// shows; withdrawn when it's used, stopped or runs out.
    async fn open_short_code(self: &Arc<Self>, lifetime: u64) -> Result<(), String> {
        let relay = self.ep.addr().relay_urls().next().map(|u| u.to_string());
        if relay.is_none() && crate::lock(&self.cfg).relay == Relay::Off && std::env::var_os("HEARTH_LINK_PKARR").is_none() {
            return Err("The relay is off on this device, so it can only pair on this network: use the 6-digit code, or turn the relay on (Settings › Hearth Link › Relay)".into());
        }
        let code = crate::shortcode::new_code();
        let until = crate::now_ms() + lifetime;
        let content = crate::lookup::content(&self.me, &self.name(), &self.kind, relay, self.local_addrs());
        eprintln!("hearth-link: pairing: publishing a short code ({} s)", lifetime / 1000);
        let n = crate::lookup::publish(&self.ep, &code, &content).await.map_err(|e| {
            eprintln!("hearth-link: pairing: couldn't publish the short code: {e}");
            "Couldn't reach the internet to make a code. Check this device's connection (on the same network, the 6-digit code works without it)".to_string()
        })?;
        eprintln!("hearth-link: pairing: short code published on {n} of {} lookup services", crate::lookup::relays().len());
        let gen = self.net_gen.fetch_add(1, Ordering::SeqCst) + 1;
        let old = {
            let mut p = crate::lock(&self.pairing);
            let x = p.get_or_insert_with(|| crate::pair::Pairing::new(crate::pair::CODE_LIFETIME_MS));
            x.net.replace((code.clone(), until))
        };
        // A short code asked for again: the one before stops working.
        if let Some((old, _)) = old { let n = self.clone(); tokio::spawn(async move { let _ = crate::lookup::publish(&n.ep, &old, &json!({"v": 1, "gone": true})).await; }); }
        let n = self.clone();
        tokio::spawn(async move {
            let mut last = Instant::now();
            loop {
                tokio::time::sleep(Duration::from_secs(2)).await;
                if n.net_gen.load(Ordering::SeqCst) != gen { return; }
                if crate::now_ms() >= until {
                    eprintln!("hearth-link: pairing: the short code ran out");
                    let still_lan = {
                        let mut p = crate::lock(&n.pairing);
                        let lan = p.as_ref().map(|x| x.lan_code().is_some()).unwrap_or(false);
                        if lan { if let Some(x) = p.as_mut() { x.net = None; } }
                        lan
                    };
                    n.net_gen.fetch_add(1, Ordering::SeqCst);
                    if !still_lan { crate::lock(&n.pairing).take(); n.announce_now.notify_one(); n.set_event(json!({"state": "expired"})); }
                    let _ = crate::lookup::publish(&n.ep, &code, &json!({"v": 1, "gone": true})).await;
                    return;
                }
                // Published again every 2 minutes (a relay may drop a record sooner than the code runs out).
                if last.elapsed() > Duration::from_secs(120) {
                    last = Instant::now();
                    if let Err(e) = crate::lookup::publish(&n.ep, &code, &content).await { eprintln!("hearth-link: pairing: publishing the short code again: {e}"); }
                }
            }
        });
        self.announce_now.notify_one();
        Ok(())
    }

    /// Pairs with another device: {id, code} (picked on this network, or its long link, and its 6-digit code) or
    /// {code} alone (a short code: the device is looked up from it).
    pub(crate) async fn join(self: &Arc<Self>, a: &Value) -> Result<Value, String> {
        let typed = a["code"].as_str().unwrap_or("").to_string();
        let target = a["id"].as_str().map(str::trim).unwrap_or("").to_string();
        let (id, relay, code, with, addrs, name) = if target.is_empty() {
            let code = crate::shortcode::parse(&typed)?;
            eprintln!("hearth-link: pairing: looking up a short code");
            self.set_joining("looking", "");
            let rec = crate::lookup::resolve(&self.ep, &code).await?;
            if rec["gone"] == true { return Err("That code was used, stopped or ran out. Get a new one on the other device".into()); }
            let id = rec["id"].as_str().ok_or("No device is showing that code")?.to_string();
            let name: String = rec["name"].as_str().unwrap_or("the other device").chars().filter(|c| !c.is_control()).take(40).collect();
            eprintln!("hearth-link: pairing: the code is {name}'s ({})", id.get(..8).unwrap_or(""));
            self.set_joining("found", &name);
            let addrs: Vec<SocketAddr> = rec["addrs"].as_array().into_iter().flatten().filter_map(|x| x.as_str()?.parse().ok()).collect();
            (id, rec["relay"].as_str().filter(|r| crate::state::valid_relay_url(r)).map(str::to_string), code, "net", addrs, name)
        } else {
            let code = crate::pair::clean_code(&typed).ok_or_else(|| {
                if crate::shortcode::looks_like(&typed) { "That's a code for pairing from somewhere else: use Enter a code instead".to_string() } else { "The code is 6 digits".to_string() }
            })?;
            let (id, relay) = match target.split_once('@') { Some((i, r)) => (i.trim().to_string(), Some(r.trim().to_string())), None => (target.clone(), None) };
            let name = crate::lock(&self.found).get(&id).map(|f| f.name.clone()).unwrap_or_else(|| "the other device".into());
            (id, relay, code, "lan", Vec::new(), name)
        };
        if id == self.me { return Err("That's this device".into()); }
        let mut addr = self.addr_of(&id, relay.as_deref())?;
        for x in addrs { if !x.ip().is_unspecified() && !x.ip().is_loopback() { addr = addr.with_ip_addr(x); } }
        self.set_joining("connecting", &name);
        eprintln!("hearth-link: pairing: connecting to {name} ({})", id.get(..8).unwrap_or(""));
        let conn = match tokio::time::timeout(Duration::from_secs(25), self.ep.connect(addr, crate::ALPN_PAIR)).await {
            Ok(Ok(c)) => c,
            Ok(Err(e)) => {
                let e = e.to_string();
                if e.contains("busy") { return Err(format!("{name} is pairing with another device right now. Try again in a moment")); }
                if e.contains("expired") { return Err("That code expired. Get a new one on the other device".into()); }
                if e.contains("pairing isn't open") { return Err(format!("Pairing isn't open on {name}: select Pair a device on it first")); }
                return Err(format!("Couldn't reach {name}: {e}"));
            }
            Err(_) => return Err(format!("Couldn't reach {name} (it's off, asleep, or its network blocks it)")),
        };
        self.set_joining("checking", &name);
        eprintln!("hearth-link: pairing: connected, checking the code");
        let mine = self.ep.addr().relay_urls().next().map(|u| u.to_string());
        let here = choice_arg(a).unwrap_or(crate::state::Rel::Mine);
        let r = tokio::time::timeout(Duration::from_secs(30), crate::pair::join(&conn, &self.key_bytes(), &self.name(), mine, &code, with, here)).await
            .map_err(|_| format!("{name} didn't answer"))?;
        conn.close(VarInt::from_u32(0), b"done");
        // The other device's own words (wrong code, not open, busy, expired) pass through; a connection that just
        // ended (Hearth Link as in 0.6.5 closes it when pairing isn't open there) is said plainly.
        let (host_name, their_relay, there) = r.map_err(|e| {
            if e.starts_with("reading") || e.contains("connection lost") || e.contains("closed") { format!("{name} ended the pairing: pairing may not be open on it (or the code expired). Select Pair a device on it and try again") }
            else { e }
        })?;
        let (mut rel, side) = crate::pair::relation(here, there);
        let mut side = side.to_string();
        // {keep: true} (Family and friends' Add with a code): a device paired already keeps whose it is.
        if a["keep"] == true { if let Some(p) = crate::lock(&self.peers).get(&id) { rel = p.rel(); side = p.family_side.clone(); } }
        let friend = rel == crate::state::Rel::Friend;
        self.add_peer(&id, &host_name, their_relay.or(relay.filter(|r| crate::state::valid_relay_url(r))), rel, &side);
        let n = self.clone(); let id2 = id.clone();
        tokio::spawn(async move { let _ = n.sync_with(&id2).await; });
        self.family_after_pairing(&id);
        Ok(json!({"id": id, "name": host_name, "friend": friend, "relation": rel.as_str(), "familySide": side}))
    }

    /// pair.open (also Family and friends' Add a person, moonlight.rs).
    pub(crate) async fn pair_open(self: &Arc<Self>, a: &Value) -> Result<Value, String> {
                // {internet: true}: also a short code for a device somewhere else. {seconds}: a shorter time (tests).
                let secs = a["seconds"].as_u64().map(|x| x.clamp(2, 600) * 1000);
                let fresh = {
                    let mut p = crate::lock(&self.pairing);
                    let keep = p.as_ref().map(|x| x.open() && x.lan_code().is_some()).unwrap_or(false);
                    if !keep { *p = Some(crate::pair::Pairing::new(secs.unwrap_or(crate::pair::CODE_LIFETIME_MS).min(crate::pair::CODE_LIFETIME_MS))); }
                    // My device (the default) or A friend's device: what the other device is told when it pairs.
                    // Asking for a short code as well keeps what was picked.
                    if let Some(x) = p.as_mut() { if let Some(c) = choice_arg(a) { x.choice = c; } }
                    !keep
                };
                if fresh {
                    *crate::lock(&self.pair_event) = None;
                    eprintln!("hearth-link: pairing: open (6-digit code, {} s), announced on this network", secs.unwrap_or(crate::pair::CODE_LIFETIME_MS).min(crate::pair::CODE_LIFETIME_MS) / 1000);
                }
                self.announce_now.notify_one();
                if a["internet"] == true {
                    self.open_short_code(secs.unwrap_or(crate::pair::NET_CODE_LIFETIME_MS).min(crate::pair::NET_CODE_LIFETIME_MS)).await?;
                }
                Ok(crate::pair::status_json(&crate::lock(&self.pairing)))
    }

    /// pair.close.
    pub(crate) fn pair_close(self: &Arc<Self>) {
        if crate::lock(&self.pairing).is_some() { eprintln!("hearth-link: pairing: stopped on this device"); }
        *crate::lock(&self.moon.invite) = None;
        self.end_pairing();
        *crate::lock(&self.pair_event) = None;
    }

    /// pair.join, with its journal lines (never the code).
    pub(crate) async fn pair_join(self: &Arc<Self>, a: &Value) -> Result<Value, String> {
                let r = self.join(a).await;
                *crate::lock(&self.joining) = None;
                match &r {
                    Ok(v) => eprintln!("hearth-link: pairing: paired with {} ({})", v["name"].as_str().unwrap_or(""), v["id"].as_str().unwrap_or("")),
                    // Never the code itself: a mistyped one is only said to be mistyped.
                    Err(e) if e.starts_with("That code doesn't look right") => eprintln!("hearth-link: pairing: didn't pair: the short code was mistyped"),
                    Err(e) => eprintln!("hearth-link: pairing: didn't pair: {e}"),
                }
                r
    }

    pub async fn command(self: &Arc<Self>, cmd: &str, a: &Value) -> Result<Value, String> {
        let s = |k: &str| a[k].as_str().filter(|x| !x.is_empty()).map(str::to_string).ok_or(format!("Missing '{k}'"));
        match cmd {
            "status" => Ok(self.status()),
            "pair.open" => self.pair_open(a).await,
            "pair.close" => { self.pair_close(); Ok(Value::Null) }
            "pair.check" => {
                // A short code as typed: Ok({code: formatted}) or why it can't be one (nothing goes over the network).
                let c = crate::shortcode::parse(a["code"].as_str().unwrap_or(""))?;
                Ok(json!({"code": crate::shortcode::format(&c)}))
            }
            "pair.join" => self.pair_join(a).await,
            "unpair" => {
                let id = s("id")?;
                self.unpair_device(&id).await;
                Ok(Value::Null)
            }
            "peer.set" => {
                let id = s("id")?;
                let mut ps = crate::lock(&self.peers);
                let p = ps.get_mut(&id).ok_or("Not a paired device")?;
                if let Some(b) = a["alwaysAccept"].as_bool() { p.always_accept = b; }
                // Whose it is: {relation: mine|family|friend} ({friend: true} as before). Making one of yours a
                // family member's or a friend's device stops sharing with it at once (and it's told, so it stops
                // too). Going up to My device needs both devices to agree: pairing again, picking My device on both.
                use crate::state::Rel;
                let want = a["relation"].as_str().and_then(Rel::parse).or(match a["friend"].as_bool() { Some(true) => Some(Rel::Friend), Some(false) => Some(Rel::Mine), None => None });
                let mut told = None;
                if let Some(w) = want {
                    let cur = p.rel();
                    match (cur, w) {
                        (c, w) if c == w => {}
                        (_, Rel::Mine) => return Err("To make it one of your devices, pair with it again and pick My device on both".into()),
                        // Stamped now, so your other devices take it from this one's list (family.rs merge).
                        (Rel::Mine, Rel::Family) | (Rel::Friend, Rel::Family) => { p.set_rel(Rel::Family, "member"); p.introduced_by = None; p.paired_at = crate::now_ms(); told = Some(Rel::Family); }
                        (_, Rel::Friend) => { p.set_rel(Rel::Friend, ""); p.introduced_by = None; told = Some(Rel::Friend); }
                        _ => {}
                    }
                }
                // A family device's switches on this device (family.rs set_shares: the four only on the family
                // member's own device).
                let shares_changed = if a["shares"].is_object() { crate::family::set_shares(p, &a["shares"])? } else { false };
                ps.save()?;
                drop(ps);
                if let Some(r) = told {
                    self.family_tell_relation(&id, r);
                    if r == Rel::Family { let n = self.clone(); tokio::spawn(async move { n.family_round(None).await; }); }
                }
                if shares_changed { self.family_tell_shares(&id); }
                Ok(Value::Null)
            }
            "tailnet.now" => Ok(json!({"tailnet": self.tailnet_now().await})),
            "tailnet.kind" => {
                // One of your Tailscale devices is yours, a family member's or a friend's: remembered for pairing by
                // itself, and a paired one of yours is made a family member's or a friend's at once (going up to yours
                // needs pairing again on both devices, as before).
                let host = s("host")?.to_lowercase();
                let rel = s("relation")?;
                {
                    let mut c = crate::lock(&self.cfg);
                    c.apply(&json!({"tailscaleKind": {"host": host, "relation": rel}}))?;
                    c.save(&self.dir)?;
                }
                let paired = self.tailnet_list().into_iter().find(|d| d["host"] == host.as_str()).and_then(|d| d["paired"]["id"].as_str().map(str::to_string));
                if let Some(id) = paired {
                    let cur = crate::lock(&self.peers).get(&id).map(|p| p.rel().as_str().to_string()).unwrap_or_default();
                    // the same path as Settings' "Make it a family member's / friend's device": the device is told and
                    // your other devices follow; up to yours stays a choice for pairing again
                    if cur != rel && rel != "mine" {
                        Box::pin(self.command("peer.set", &json!({"id": id, "relation": rel}))).await?;
                    }
                }
                Ok(json!({"tailnet": self.tailnet_list()}))
            }
            "settings.remote" => self.remote_settings_call(a).await,
            "settings.changes" => Ok(crate::remote_settings::changes(&self.dir)),
            // Stop allowing a family member's helper to change this PC's settings without asking.
            "settings.allow.stop" => {
                let peer = a["peer"].as_str().filter(|x| !x.is_empty()).ok_or_else(|| "Missing 'peer'".to_string())?;
                crate::remote_settings::always_stop(&self.dir, peer).map(|had| json!({"stopped": had}))
            }
            "settings.set" => {
                let before = { let c = crate::lock(&self.cfg); (c.relay.clone(), c.relay_url.clone()) };
                let mut c = crate::lock(&self.cfg).clone();
                c.apply(a)?;
                c.save(&self.dir)?;
                let restart = (c.relay.clone(), c.relay_url.clone()) != before;
                *crate::lock(&self.cfg) = c;
                self.announce_now.notify_one();
                if restart {
                    // A new relay setting needs a new endpoint: the service restarts (systemd starts it again).
                    tokio::spawn(async { tokio::time::sleep(Duration::from_millis(500)).await; std::process::exit(75); });
                }
                Ok(json!({"restarting": restart}))
            }
            "games" => {
                let peer = s("peer")?;
                if !crate::lock(&self.peers).is_paired(&peer) { return Err("Not a paired device".into()); }
                if a["refresh"] != true {
                    if let Some((t, v)) = crate::lock(&self.remote_games).get(&peer) { if crate::now_ms() - t < 30_000 { return Ok(v.clone()); } }
                }
                let v = match tokio::time::timeout(Duration::from_secs(40), self.request(&peer, &json!({"op": "games"}))).await {
                    Ok(Ok(v)) => v, Ok(Err(e)) => { self.check_unpaired(&peer, &e); return Err(e); } Err(_) => return Err("The other device took too long to answer".into()),
                };
                crate::lock(&self.remote_games).insert(peer, (crate::now_ms(), v.clone()));
                Ok(v)
            }
            "local.games" => {
                let home = self.home.clone();
                let v = tokio::task::spawn_blocking(move || { let mut l = crate::games::list(&home); l.extend(crate::games::list_beacon(&home)); l.iter().map(|g| g.to_json()).collect::<Vec<_>>() })
                    .await.map_err(|e| e.to_string())?;
                Ok(json!({"games": v}))
            }
            "places" => Ok(json!({"places": crate::games::places(&self.home, a["store"].as_str().unwrap_or(""))})),
            "get" => {
                let peer = s("peer")?;
                if !crate::lock(&self.peers).is_paired(&peer) { return Err("Not a paired device".into()); }
                let gid = s("game")?;
                if !self.copies_with(&peer) && !crate::storage::is_special(&gid) { return Err("Turn on Settings › Your devices › Games first".into()); }
                // The game as the other device listed it.
                let listed = crate::lock(&self.remote_games).get(&peer).and_then(|(_, v)| v["games"].as_array().and_then(|l| l.iter().find(|g| g["id"] == gid.as_str()).cloned()));
                let game = match listed { Some(g) => g, None => json!({"id": gid, "title": a["title"].as_str().unwrap_or(&gid), "store": gid.split(':').next().unwrap_or("")}) };
                let store = game["store"].as_str().unwrap_or("").to_string();
                let place = crate::games::check_place(&self.home, &store, a["place"].as_str())?;
                let size = game["size"].as_u64().unwrap_or(0);
                if size > 0 { if let Some(free) = crate::free_space(&place) { if size > free { return Err(format!("Not enough space there: it needs {} and {} is free", crate::human_bytes(size), crate::human_bytes(free))); } } }
                let job = self.start_job(&peer, &game, place, a["prefix"] != false)?;
                Ok(job.to_json())
            }
            "send" => {
                let peer = s("peer")?;
                if !crate::lock(&self.peers).is_paired(&peer) { return Err("Not a paired device".into()); }
                let game = self.local_game(&self.me, &s("game")?).await?;
                self.request(&peer, &json!({"op": "offer", "game": game.to_json()})).await
            }
            "offer.accept" => {
                let id = s("id")?;
                let o = { let mut l = crate::lock(&self.offers); let i = l.iter().position(|x| x.id == id).ok_or("That offer isn't there anymore")?; l.remove(i) };
                let store = o.game["store"].as_str().unwrap_or("").to_string();
                let place = crate::games::check_place(&self.home, &store, a["place"].as_str())?;
                let job = self.start_job(&o.peer, &o.game, place, a["prefix"] != false && o.game["hasPrefix"] == true)?;
                Ok(job.to_json())
            }
            "offer.decline" => { let id = s("id")?; crate::lock(&self.offers).retain(|x| x.id != id); Ok(Value::Null) }
            "transfer.pause" => { let j = self.job(&s("id")?)?; j.stop.store(true, Ordering::SeqCst); if !j.running.load(Ordering::SeqCst) { j.set_state("paused"); } Ok(Value::Null) }
            "transfer.resume" => {
                let j = self.job(&s("id")?)?;
                if j.running.load(Ordering::SeqCst) { return Ok(j.to_json()); }
                j.stop.store(false, Ordering::SeqCst); j.cancel.store(false, Ordering::SeqCst);
                j.set_state("waiting");
                self.clone().spawn_job(j.clone());
                Ok(j.to_json())
            }
            "transfer.cancel" => {
                let j = self.job(&s("id")?)?;
                j.cancel.store(true, Ordering::SeqCst); j.stop.store(true, Ordering::SeqCst);
                if !j.running.load(Ordering::SeqCst) {
                    let j2 = j.clone();
                    tokio::task::spawn_blocking(move || { crate::xfer::Job::cancel_now(&j2) }).await.map_err(|e| e.to_string())?;
                }
                Ok(Value::Null)
            }
            "transfer.clear" => { crate::lock(&self.jobs).retain(|j| !matches!(j.state().as_str(), "done" | "cancelled")); Ok(Value::Null) }
            "theater.now" => self.theater_pass().await,
            "sync.now" => {
                let ids: Vec<String> = match a["peer"].as_str() { Some(p) => vec![p.to_string()], None => crate::lock(&self.peers).mine().map(|p| p.id.clone()).collect() };
                let mut out = serde_json::Map::new();
                for id in ids {
                    let r = self.sync_with(&id).await;
                    out.insert(id, match r { Ok(v) => v, Err(e) => json!({"error": e}) });
                }
                Ok(Value::Object(out))
            }
            "ticket" => Ok(json!({"ticket": self.ticket()})),
            "peer.wake" | "peer.remote" | "peer.remote.pin" | "peer.play" | "peer.launch" | "peer.note" => self.family_command(cmd, a).await,
            c if c.starts_with("moonlight.") => self.moon_command(c, a).await,
            c if c.starts_with("storage.") => self.storage_command(c, a).await,
            c if c.starts_with("bench.") => self.bench_command(c, a).await,
            c if c.starts_with("handoff.") => self.handoff_command(c, a).await,
            c if c.starts_with("input.") => self.inputs_command(c, a).await,
            c if c.starts_with("fleet.") => self.fleet_command(c, a).await,
            c if c.starts_with("apps.") => self.apps_command(c, a).await,
            c if c.starts_with("net.") => self.net_command(c, a).await,
            c if c.starts_with("files.") => self.files_command(c, a).await,
            c if c.starts_with("ai.") => self.ai_command(c, a).await,
            c if c.starts_with("tv.") => self.tv_command(c, a).await,
            c if c.starts_with("status.") => self.status_command(c, a).await,
            c if c.starts_with("decky.") => self.decky_command(c, a).await,
            c if c.starts_with("memory.") => self.memory_command(c, a).await,
            _ => Err(format!("Unknown command: {cmd}")),
        }
    }

    /// The service is stopping: copies pause (their journals flushed) so they resume next time.
    pub async fn shutdown(&self) {
        let jobs: Vec<Arc<Job>> = crate::lock(&self.jobs).iter().filter(|j| j.running.load(Ordering::SeqCst)).cloned().collect();
        for j in &jobs { j.stop.store(true, Ordering::SeqCst); }
        for _ in 0..50 { if !jobs.iter().any(|j| j.running.load(Ordering::SeqCst)) { break; } tokio::time::sleep(Duration::from_millis(100)).await; }
        // Paused by the service stopping, not by the person: they carry on next time.
        for j in &jobs { if j.state() == "paused" && !j.cancel.load(Ordering::SeqCst) { *crate::lock(&j.state) = "copying".into(); let _ = j.save(); } }
        // "Use my home internet": this device's own routes back, this PC's offer off (they come back at the next start).
        self.exit_down("Hearth Link stopped").await;
        self.ep.close().await;
    }
}

/// "My device", "A family member's device" or "A friend's device" from a UI call: {as: mine|family|friend}, or
/// {mine: bool} as before.
fn choice_arg(a: &Value) -> Option<crate::state::Rel> {
    a["as"].as_str().and_then(crate::state::Rel::parse).or(match a["mine"].as_bool() { Some(true) => Some(crate::state::Rel::Mine), Some(false) => Some(crate::state::Rel::Friend), None => None })
}

/// For the journal.
fn rel_words(r: crate::state::Rel, side: &str) -> &'static str {
    match (r, side) {
        (crate::state::Rel::Friend, _) => " as a friend's device",
        (crate::state::Rel::Family, "member") => " as a family member's device (this one helps on it)",
        (crate::state::Rel::Family, "helper") => " as a family member's device (it helps on this one)",
        (crate::state::Rel::Family, _) => " as a family member's device (each helps on the other)",
        _ => "",
    }
}

/// Whether Hearth's polkit rule (49-hearth-link.rules: wheel) lets this person open the firewall without being asked.
fn may_open_firewall(groups: &str) -> bool {
    groups.split_whitespace().any(|g| g == "wheel")
}

#[cfg(test)]
mod firewall_tests {
    #[test]
    fn only_administrators_ask_for_the_firewall() {
        assert!(super::may_open_firewall("chris lp wheel audio\n"));
        assert!(!super::may_open_firewall("dana audio video") && !super::may_open_firewall("") && !super::may_open_firewall("bigwheel"));
    }
}
