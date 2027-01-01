//! This device's key (its identity: other devices pin it at pairing), its name and Hearth Link's settings, and the
//! devices it's paired with. All in Hearth Link's folder (lib.rs home_dir): identity.key (0600), config.json,
//! peers.json.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// The device's secret key: made once, kept readable only by this user, never replaced by itself (the owner, Dec 3,
/// 2026: a PC came back with a new identity after power cuts and its pairings went dead, "that should not happen").
/// * a file that can't be read right now (an error other than "not there") is left alone: Err, and the service tries
///   again, so a slow or briefly unreadable disk never costs the device its identity;
/// * a broken file (cut short by a power cut) comes back from its copy, identity.key.bak;
/// * only when neither is there (a new device), or both are broken, is a new key made; a broken file is kept aside
///   (identity.key.broken-<time>) and a new identity on a device that had pairings is logged.
pub fn load_or_make_key(dir: &Path) -> Result<iroh::SecretKey, String> {
    let f = dir.join("identity.key");
    let bak = dir.join("identity.key.bak");
    match read_key(&f) {
        Ok(Some(k)) => {
            if !matches!(read_key(&bak), Ok(Some(b)) if b == k) {
                let _ = write_key(dir, &bak, &k);
            }
            return Ok(iroh::SecretKey::from_bytes(&k));
        }
        Ok(None) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(format!("{}: {e} (this device's identity is kept; Hearth Link tries again)", f.display())),
    }
    if let Ok(Some(k)) = read_key(&bak) {
        eprintln!("hearth-link: identity.key was broken: put back from its copy (this device keeps its identity)");
        write_key(dir, &f, &k)?;
        return Ok(iroh::SecretKey::from_bytes(&k));
    }
    if f.exists() {
        let _ = std::fs::rename(&f, dir.join(format!("identity.key.broken-{}", crate::now_ms())));
    }
    if Peers::load(dir).list.iter().any(|_| true) {
        eprintln!("hearth-link: this device's identity was lost (no readable identity.key or copy): a new one is made; your Tailscale devices pair again by themselves, others need pairing again");
    }
    let k = crate::random_bytes::<32>();
    write_key(dir, &f, &k)?;
    let _ = write_key(dir, &bak, &k);
    Ok(iroh::SecretKey::from_bytes(&k))
}

/// The key in `f`: Some (32 bytes), None (there but the wrong size), or the read error.
fn read_key(f: &Path) -> std::io::Result<Option<[u8; 32]>> {
    let b = std::fs::read(f)?;
    if b.len() != 32 {
        return Ok(None);
    }
    let mut k = [0u8; 32];
    k.copy_from_slice(&b);
    Ok(Some(k))
}

/// Writes a key file all at once (0600, written out to the disk, then renamed into place and the folder synced).
fn write_key(dir: &Path, f: &Path, k: &[u8; 32]) -> Result<(), String> {
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700));
    let tmp = dir.join(format!(".{}.tmp", f.file_name().and_then(|n| n.to_str()).unwrap_or("key")));
    let _ = std::fs::remove_file(&tmp);
    {
        use std::io::Write;
        let mut o = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&tmp).map_err(|e| e.to_string())?;
        o.write_all(k).map_err(|e| e.to_string())?;
        o.sync_all().map_err(|e| e.to_string())?;
    }
    std::fs::rename(&tmp, f).map_err(|e| e.to_string())?;
    if let Ok(d) = std::fs::File::open(dir) {
        let _ = d.sync_all();
    }
    Ok(())
}

/// The relay setting: n0's public relays (default), your own, or none (same network only).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Relay { Default, Custom, Off }

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Config {
    /// The name other devices see ("Living room PC"); the computer's name when empty.
    pub name: String,
    pub relay: Relay,
    /// Your own relay (https://relay.example.com), for Relay::Custom.
    pub relay_url: String,
    /// Copies sent from any paired device start without asking.
    pub always_accept: bool,
    /// Keep Hearth data in sync with paired devices.
    pub sync: bool,
    /// Compression: "auto" (per chunk, only where it helps), "off".
    pub compress: String,
    /// Parallel streams for a copy.
    pub streams: usize,
    /// Share the clipboard's text with your own devices (clipboard.rs); off until the person turns it on.
    pub clipboard: bool,
    /// Pair this device's Tailscale devices by themselves: the ones signed in with the same Tailscale account
    /// (tailnet.rs). On unless turned off; turning it off pairs nothing more (what's paired stays).
    pub tailscale: bool,
    /// What each of your Tailscale devices is to this one, chosen by the person, by its Tailscale name (lowercase):
    /// "mine", "family" (a family member's device: this one helps on it, nothing of yours goes onto it) or "friend".
    /// Pairing by itself uses it, whatever Tailscale account the device is signed in to (the owner, Dec 3, 2026:
    /// "need to be able to move them to the friends or family", "even if im signed into thiers"); never changed by itself.
    pub kinds: std::collections::BTreeMap<String, String>,
    /// Your other devices (yours only; a family member's who helps here asks first, each time) may change this PC's
    /// settings from their Settings app (remote_settings.rs; the owner, Dec 5, 2026: "i want to be able to change every
    /// one of my devices settings from my anyone of my devices pc"). On unless turned off.
    pub remote_settings: bool,
    /// The Hearth network (net.rs): a private address for each of your own devices, carried over Hearth Link. Off
    /// until you turn it on.
    pub network: bool,
    /// The Hearth network turns on by itself on this device once it's set up here (the owner, Dec 11, 2026: "all need
    /// to just auto connect"). None until decided once (net.rs `net_auto_decide`: a PC that had it set up and turned
    /// off keeps it off); turning the network off (net.set) makes it Some(false), turning it on Some(true). Only the
    /// person changes it after that.
    pub network_auto: Option<bool>,
    /// "Receive files from my devices" (files.rs): on unless turned off. Only your own devices can send.
    pub files_receive: bool,
    /// Each file that comes is asked about first (files.rs): off unless turned on.
    pub files_ask: bool,
    /// Your own devices get a game from this one, and this one from them, instead of downloading it: on unless turned off.
    pub copies: bool,
    /// "Let my devices use this PC's internet" (exit.rs): off until you turn it on.
    pub exit_offer: bool,
    /// "Use <PC>'s internet" (exit.rs): the id of your own PC this device sends its internet through, "" for none.
    /// Kept as you chose it: when that PC stops answering, this device's own routes come back by themselves and it
    /// goes back to that PC when it answers again (the page says so); only you change it.
    pub exit_use: String,
    /// config.json was there but couldn't be read (and had no good .bak): these are defaults, so saving writes only
    /// what the person changes and never defaults over their file (red flag 9; settings_file.rs keeps it aside).
    #[serde(skip)]
    pub unreadable: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config { name: String::new(), relay: Relay::Default, relay_url: String::new(), always_accept: false, sync: true, compress: "auto".into(), streams: 16, clipboard: false, tailscale: true, kinds: Default::default(), remote_settings: true, network: false, network_auto: None, files_receive: true, files_ask: false, copies: true, exit_offer: false, exit_use: String::new(), unreadable: false }
    }
}

impl Config {
    /// Red flag 9 (settings never change by themselves), through hearth-core's settings_file.rs: a damaged file is put
    /// back from config.json.bak; one that can't be read at all leaves Config marked `unreadable` (defaults shown,
    /// nothing written over it).
    pub fn load(dir: &Path) -> Config {
        use hearth_core::settings_file::{read, Read};
        match read(&dir.join("config.json")) {
            Read::Ok(m) | Read::Restored(m) => match serde_json::from_value::<Config>(Value::Object(m)) {
                Ok(c) => c,
                Err(e) => {
                    hearth_core::settings_file::log_event(&format!("Hearth Link: config.json has a value it can't use ({e}); nothing is written over it"));
                    Config { unreadable: true, ..Config::default() }
                }
            },
            Read::Missing => Config::default(),
            Read::Unreadable => Config { unreadable: true, ..Config::default() },
        }
    }
    /// Atomic, with config.json.bak, merged under the lock with what's on disk (other keys stay). After a file that
    /// couldn't be read, only what the person changed (what differs from the defaults) is written, never the defaults.
    pub fn save(&self, dir: &Path) -> Result<(), String> {
        let Ok(Value::Object(mine)) = serde_json::to_value(self) else { return Err("Couldn't save Hearth Link's settings".into()) };
        let changed: serde_json::Map<String, Value> = if self.unreadable {
            let Ok(Value::Object(def)) = serde_json::to_value(Config::default()) else { return Err("Couldn't save Hearth Link's settings".into()) };
            mine.into_iter().filter(|(k, v)| def.get(k) != Some(v)).collect()
        } else {
            mine
        };
        if changed.is_empty() {
            return Ok(());
        }
        hearth_core::settings_file::merge_json(&dir.join("config.json"), &changed).map(|_| ()).map_err(|e| format!("Couldn't save Hearth Link's settings: {e}"))
    }
    /// The Hearth network should run here: turned on, or on by itself (network_auto) and not turned off.
    pub fn network_wanted(&self) -> bool {
        self.network || self.network_auto == Some(true)
    }
    pub fn display_name(&self) -> String {
        let n = self.name.trim();
        if !n.is_empty() { return n.chars().take(40).collect(); }
        hostname()
    }
    /// Changes from the UI, checked.
    pub fn apply(&mut self, a: &Value) -> Result<(), String> {
        if let Some(n) = a.get("name").and_then(Value::as_str) {
            let n: String = n.trim().chars().filter(|c| !c.is_control()).take(40).collect();
            self.name = n;
        }
        if let Some(r) = a.get("relay").and_then(Value::as_str) {
            self.relay = match r { "default" => Relay::Default, "custom" => Relay::Custom, "off" => Relay::Off, _ => return Err("Unknown relay choice".into()) };
        }
        if let Some(u) = a.get("relayUrl").and_then(Value::as_str) {
            let u = u.trim();
            if !u.is_empty() && !valid_relay_url(u) { return Err("A relay's address starts with https:// (or http:// on your own network)".into()); }
            self.relay_url = u.to_string();
        }
        if self.relay == Relay::Custom && self.relay_url.is_empty() { return Err("Enter your relay's address first".into()); }
        if let Some(b) = a.get("alwaysAccept").and_then(Value::as_bool) { self.always_accept = b; }
        if let Some(b) = a.get("sync").and_then(Value::as_bool) { self.sync = b; }
        if let Some(b) = a.get("filesAsk").and_then(Value::as_bool) { self.files_ask = b; }
        if let Some(b) = a.get("copies").and_then(Value::as_bool) { self.copies = b; }
        if let Some(b) = a.get("clipboard").and_then(Value::as_bool) { self.clipboard = b; }
        if let Some(b) = a.get("tailscale").and_then(Value::as_bool) { self.tailscale = b; }
        if let Some(b) = a.get("remoteSettings").and_then(Value::as_bool) { self.remote_settings = b; }
        if let Some(k) = a.get("tailscaleKind") {
            let host = k["host"].as_str().map(|h| h.trim().to_lowercase()).filter(|h| !h.is_empty() && h.len() <= 63 && h.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
                .ok_or("That isn't a Tailscale device's name")?;
            match k["relation"].as_str() {
                Some(r @ ("mine" | "family" | "friend")) => { self.kinds.insert(host, r.to_string()); }
                _ => return Err("A device is yours, a family member's or a friend's".into()),
            }
        }
        if let Some(c) = a.get("compress").and_then(Value::as_str) {
            if c != "auto" && c != "off" { return Err("Compression is auto or off".into()); }
            self.compress = c.into();
        }
        if let Some(s) = a.get("streams").and_then(Value::as_u64) { self.streams = (s as usize).clamp(1, 32); }
        Ok(())
    }
    pub fn to_json(&self) -> Value {
        json!({"name": self.display_name(), "customName": self.name, "relay": self.relay, "relayUrl": self.relay_url, "alwaysAccept": self.always_accept,
               "sync": self.sync, "compress": self.compress, "streams": self.streams, "clipboard": self.clipboard, "tailscale": self.tailscale, "tailscaleKinds": self.kinds, "remoteSettings": self.remote_settings, "network": self.network, "networkAuto": self.network_auto != Some(false), "filesReceive": self.files_receive, "filesAsk": self.files_ask, "copies": self.copies})
    }
}

pub fn valid_relay_url(u: &str) -> bool {
    (u.starts_with("https://") || u.starts_with("http://")) && u.len() < 300 && !u.chars().any(|c| c.is_whitespace() || c.is_control())
        && u.parse::<iroh::RelayUrl>().is_ok()
}

pub fn hostname() -> String {
    let mut buf = [0u8; 256];
    let r = unsafe { libc::gethostname(buf.as_mut_ptr() as *mut libc::c_char, buf.len()) };
    let n = if r == 0 { String::from_utf8_lossy(&buf[..buf.iter().position(|b| *b == 0).unwrap_or(buf.len())]).to_string() } else { String::new() };
    let n = n.trim().to_string();
    if n.is_empty() || n == "localhost" { "Hearth".into() } else { n.chars().take(40).collect() }
}

/// A paired device.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Peer {
    /// Its key (hex): the only thing that can be this device.
    pub id: String,
    pub name: String,
    pub paired_at: u64,
    pub last_seen: u64,
    /// Where it was last reached directly ("192.168.1.20:47740").
    pub addrs: Vec<String>,
    /// Copies it sends start without asking.
    pub always_accept: bool,
    /// What it said about itself the last time: stores it's signed in to.
    pub signed_in: Value,
    /// A friend's device (pairing: either side picked "A friend's device"): paired with this device only, and only
    /// for what makes sense between two people (game copies, seeing it online). Missing in peers.json from before
    /// this: false, since every device paired before was the owner's own.
    pub friend: bool,
    /// One of your devices that told this one about it (family.rs), instead of pairing with a code.
    pub introduced_by: Option<String>,
    /// What it said it is in hello (handheld, laptop, desktop, tablet, tv): a TV gets Send to TV (tv.rs).
    pub kind: String,
    /// Whose it is (family.rs): "mine", "family" or "friend". Missing in peers.json from before family devices:
    /// read from `friend` as before. `friend` is still written (true for a family member's device too), so an older
    /// Hearth reads a family device as a friend's: the safe side.
    pub relation: String,
    /// For a family member's device: "member" (it's a family member's device, this one helps on it), "helper" (it's
    /// a device of someone who helps on this one) or "both" (each picked the other as family).
    pub family_side: String,
    /// What this device lets that family device have (switches on this device only; family.rs).
    pub shares: Shares,
    /// What that family device said it lets this one have (shown only: what counts is checked on its side).
    pub their_shares: Shares,
    /// A family member's device's network cards, so your devices can wake it (it says them in hello).
    pub macs: Vec<String>,
    /// That PC lets this one connect with Moonlight (moonlight.rs; it said so): "desktop" or "games", empty if not.
    pub moonlight: String,
}

/// Whose a paired device is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Rel { #[default] Mine, Family, Friend }

impl Rel {
    pub fn as_str(self) -> &'static str { match self { Rel::Mine => "mine", Rel::Family => "family", Rel::Friend => "friend" } }
    pub fn parse(s: &str) -> Option<Rel> { match s { "mine" => Some(Rel::Mine), "family" => Some(Rel::Family), "friend" => Some(Rel::Friend), _ => None } }
}

/// A family member's device's switches, per device of the person who helps on it (family.rs). All off by default,
/// except its status (`None`: shared with the people who help on it, not the other way round).
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Shares {
    pub status: Option<bool>,
    /// Share my game library (favorites, hidden games, collections, play time; never settings).
    pub library: bool,
    /// Back up my saves (and saves follow it) on that person's Hearth Storage.
    pub saves: bool,
    /// Use Hearth Storage (shared folders, the game archive, the download and update caches).
    pub storage: bool,
    /// Back up this PC (saves and screenshots) to that person's Hearth Storage.
    pub backup: bool,
}

impl Shares {
    pub fn get(&self, what: &str) -> bool {
        match what { "library" => self.library, "saves" => self.saves, "storage" => self.storage, "backup" => self.backup, "status" => self.status == Some(true), _ => false }
    }
}

impl Peer {
    pub fn rel(&self) -> Rel {
        match (self.relation.as_str(), self.friend) {
            // `friend` set with "mine" (an older Hearth made it a friend's device): a friend's, the safe side.
            ("mine", false) => Rel::Mine,
            ("family", _) => Rel::Family,
            ("", false) => Rel::Mine,
            _ => Rel::Friend,
        }
    }
    pub fn mine(&self) -> bool { self.rel() == Rel::Mine }
    pub fn family(&self) -> bool { self.rel() == Rel::Family }
    /// Sets whose it is (and `friend` for older Hearth: true unless it's yours).
    pub fn set_rel(&mut self, r: Rel, side: &str) {
        self.relation = r.as_str().to_string();
        self.friend = r != Rel::Mine;
        self.family_side = if r == Rel::Family { side.to_string() } else { String::new() };
        if r != Rel::Mine { if let Some(relay) = self.signed_in.get("relay").cloned() { self.signed_in = json!({"relay": relay}); } else { self.signed_in = json!({}); } }
        if r != Rel::Family { self.shares = Shares::default(); self.their_shares = Shares::default(); self.macs.clear(); }
    }
    /// A family member's device this one helps on (it shows in Your devices; wake it, remote desktop).
    pub fn i_help(&self) -> bool { self.family() && matches!(self.family_side.as_str(), "member" | "both" | "") }
    /// A device of someone who helps on this one (this is the family member's device to it).
    pub fn helps_me(&self) -> bool { self.family() && matches!(self.family_side.as_str(), "helper" | "both") }
    /// This device lets it see its status: your own devices (Settings' own switch decides), a family device per its
    /// switch (on by default only toward the people who help on this one).
    pub fn status_shared(&self) -> bool {
        match self.rel() { Rel::Mine => true, Rel::Friend => false, Rel::Family => self.shares.status.unwrap_or(self.family_side == "helper") }
    }
    /// A kind of sharing (library, saves, storage, backup) is on between this device and that family device: the
    /// family member's own switch decides (on this device when it's the family member's, as it said otherwise).
    pub fn lets(&self, what: &str) -> bool {
        if !self.family() { return self.mine(); }
        (self.helps_me() && self.shares.get(what)) || (self.i_help() && self.their_shares.get(what))
    }
}

/// A device of yours that was removed (on this device or another of yours), so the others drop it too and nobody
/// adds it back from an older list. Pairing with it again (a newer pairedAt) wins.
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Removed { pub id: String, pub at: u64 }

pub struct Peers { pub file: PathBuf, pub list: Vec<Peer>, pub removed: Vec<Removed> }

impl Peers {
    /// Your paired devices. A peers.json that's there but can't be read comes back from its copy (peers.json.bak);
    /// if neither reads, the broken file is kept aside (peers.json.broken-<time>) before anything is saved over it
    /// (red flag 9: never save an empty list over a file that failed to read).
    pub fn load(dir: &Path) -> Peers {
        let file = dir.join("peers.json");
        let parse = |p: &Path| std::fs::read(p).ok().and_then(|b| serde_json::from_slice::<Vec<Peer>>(&b).ok());
        let list = match parse(&file) {
            Some(l) => l,
            None if file.exists() => match parse(&file.with_file_name("peers.json.bak")) {
                Some(l) => { eprintln!("hearth-link: peers.json couldn't be read: your paired devices came back from its copy"); l }
                None => { let _ = std::fs::rename(&file, dir.join(format!("peers.json.broken-{}", crate::now_ms()))); Vec::new() }
            },
            None => Vec::new(),
        };
        let removed = std::fs::read(dir.join("removed-devices.json")).ok().and_then(|b| serde_json::from_slice::<Vec<Removed>>(&b).ok()).unwrap_or_default();
        Peers { file, list, removed }
    }
    pub fn save(&self) -> Result<(), String> {
        let b = serde_json::to_string_pretty(&self.list).unwrap();
        crate::write_atomic(&self.file, b.as_bytes())?;
        let _ = crate::write_atomic(&self.file.with_file_name("peers.json.bak"), b.as_bytes());
        let rf = self.file.with_file_name("removed-devices.json");
        if !self.removed.is_empty() || rf.exists() { crate::write_atomic(&rf, serde_json::to_string_pretty(&self.removed).unwrap().as_bytes())?; }
        Ok(())
    }
    /// Your own devices (not friends'): the only ones anything personal goes to or comes from.
    pub fn mine(&self) -> impl Iterator<Item = &Peer> { self.list.iter().filter(|p| p.mine()) }
    pub fn is_mine(&self, id: &str) -> bool { self.get(id).map(Peer::mine).unwrap_or(false) }
    /// That device may be asked `op` by this one (family.rs may_ask): checked before any request goes out.
    pub fn may_ask(&self, id: &str, op: &str) -> bool { self.get(id).map(|p| crate::family::may_ask(p, op)).unwrap_or(false) }
    /// Your devices and the family devices this one shares `what` with (library, saves, storage, backup).
    pub fn letting<'a>(&'a self, what: &'a str) -> impl Iterator<Item = &'a Peer> + 'a { self.list.iter().filter(move |p| p.lets(what)) }
    /// Paired with a code (pairing), as one of your devices or a friend's. Pairing again clears a removal.
    pub fn add_paired(&mut self, id: &str, name: &str, friend: bool) {
        self.add_paired_as(id, name, if friend { Rel::Friend } else { Rel::Mine }, "");
    }
    /// Paired with a code as `r` (family: `side`, as pair.rs worked it out). Pairing again starts its switches over.
    pub fn add_paired_as(&mut self, id: &str, name: &str, r: Rel, side: &str) {
        self.add(id, name);
        if let Some(p) = self.get_mut(id) {
            p.set_rel(r, side);
            if r == Rel::Family { p.shares = Shares::default(); p.their_shares = Shares::default(); }
            p.introduced_by = None; p.paired_at = crate::now_ms();
        }
        self.removed.retain(|r| r.id != id);
        let _ = self.save();
    }
    /// Removing one of your devices is remembered, so your other devices drop it too (family.rs).
    pub fn remove_and_remember(&mut self, id: &str) -> bool {
        // Yours, or a family member's device your devices share: the others drop it too.
        let mine = self.get(id).map(|p| p.mine() || p.i_help()).unwrap_or(false);
        let changed = self.remove(id);
        if changed && mine { crate::family::remember_removed(&mut self.removed, id, crate::now_ms()); let _ = self.save(); }
        changed
    }
    pub fn get(&self, id: &str) -> Option<&Peer> { self.list.iter().find(|p| p.id == id) }
    pub fn get_mut(&mut self, id: &str) -> Option<&mut Peer> { self.list.iter_mut().find(|p| p.id == id) }
    pub fn is_paired(&self, id: &str) -> bool { self.get(id).is_some() }
    pub fn add(&mut self, id: &str, name: &str) {
        let name: String = name.chars().filter(|c| !c.is_control()).take(40).collect();
        if let Some(p) = self.get_mut(id) { p.name = name; p.last_seen = crate::now_ms(); }
        else { self.list.push(Peer { id: id.to_string(), name, paired_at: crate::now_ms(), last_seen: crate::now_ms(), ..Default::default() }); }
        let _ = self.save();
    }
    pub fn remove(&mut self, id: &str) -> bool {
        let n = self.list.len();
        self.list.retain(|p| p.id != id);
        let changed = self.list.len() != n;
        if changed { let _ = self.save(); }
        changed
    }
    pub fn seen(&mut self, id: &str, addr: Option<std::net::SocketAddr>) {
        if let Some(p) = self.get_mut(id) {
            p.last_seen = crate::now_ms();
            if let Some(a) = addr {
                let s = a.to_string();
                p.addrs.retain(|x| x != &s);
                p.addrs.insert(0, s);
                p.addrs.truncate(4);
            }
        }
    }
}

#[cfg(test)]
mod config_file {
    use super::*;

    #[test]
    fn saving_keeps_a_bak_and_the_keys_it_does_not_know() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("config.json");
        std::fs::write(&p, r#"{"name": "Den", "sync": false, "fromNewer": 7}"#).unwrap();
        let mut c = Config::load(d.path());
        assert_eq!((c.name.as_str(), c.sync, c.unreadable), ("Den", false, false));
        c.apply(&json!({"alwaysAccept": true})).unwrap();
        c.save(d.path()).unwrap();
        let v: Value = serde_json::from_slice(&std::fs::read(&p).unwrap()).unwrap();
        assert_eq!((v["alwaysAccept"].as_bool(), v["sync"].as_bool(), v["fromNewer"].as_i64()), (Some(true), Some(false), Some(7)));
        let bak: Value = serde_json::from_slice(&std::fs::read(d.path().join("config.json.bak")).unwrap()).unwrap();
        assert_eq!(bak["name"], "Den", "the copy before is kept as config.json.bak");
    }

    #[test]
    fn a_damaged_file_comes_back_from_its_bak() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("config.json"), b"{\"name\": \"De").unwrap();
        std::fs::write(d.path().join("config.json.bak"), br#"{"name": "Den", "clipboard": true}"#).unwrap();
        let c = Config::load(d.path());
        assert_eq!((c.name.as_str(), c.clipboard, c.unreadable), ("Den", true, false));
    }

    #[test]
    fn defaults_never_go_over_a_file_that_could_not_be_read() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("config.json");
        std::fs::write(&p, b"{not json, and no bak").unwrap();
        let mut c = Config::load(d.path());
        assert!(c.unreadable);
        // Saving with nothing changed writes nothing at all.
        c.save(d.path()).unwrap();
        assert_eq!(std::fs::read(&p).unwrap(), b"{not json, and no bak");
        // The person changes one thing: only that is written (the damaged file is kept aside), no defaults.
        c.apply(&json!({"clipboard": true})).unwrap();
        c.save(d.path()).unwrap();
        let v: Value = serde_json::from_slice(&std::fs::read(&p).unwrap()).unwrap();
        assert_eq!(v, json!({"clipboard": true}));
        assert!(std::fs::read_dir(d.path()).unwrap().any(|e| e.unwrap().file_name().to_string_lossy().starts_with("config.json.broken-")));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_key_is_made_once_and_kept_private() {
        use std::os::unix::fs::PermissionsExt;
        let d = tempfile::tempdir().unwrap();
        let a = load_or_make_key(d.path()).unwrap();
        let b = load_or_make_key(d.path()).unwrap();
        assert_eq!(a.public(), b.public());
        let mode = std::fs::metadata(d.path().join("identity.key")).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
    }
    #[test]
    fn the_identity_is_never_lost_by_itself() {
        // The owner, Dec 3: the PC came back with a new identity and its pairings went dead.
        let d = tempfile::tempdir().unwrap();
        let a = load_or_make_key(d.path()).unwrap();
        assert!(d.path().join("identity.key.bak").exists(), "a copy is kept");
        // cut short by a power cut: back from its copy
        std::fs::write(d.path().join("identity.key"), b"").unwrap();
        assert_eq!(load_or_make_key(d.path()).unwrap().public(), a.public());
        // the copy itself missing: made again from the key
        std::fs::remove_file(d.path().join("identity.key.bak")).unwrap();
        assert_eq!(load_or_make_key(d.path()).unwrap().public(), a.public());
        assert!(d.path().join("identity.key.bak").exists());
        // unreadable right now (here: a folder in its place): an error, and nothing is written over it
        let e = tempfile::tempdir().unwrap();
        std::fs::create_dir(e.path().join("identity.key")).unwrap();
        assert!(load_or_make_key(e.path()).is_err());
        assert!(e.path().join("identity.key").is_dir(), "left alone");
    }
    #[test]
    fn paired_devices_are_never_saved_over_by_an_empty_list() {
        let d = tempfile::tempdir().unwrap();
        let mut p = Peers::load(d.path());
        p.add("ab", "Deck");
        std::fs::write(d.path().join("peers.json"), b"{not json").unwrap();
        let q = Peers::load(d.path());
        assert_eq!(q.list.len(), 1, "back from peers.json.bak");
        std::fs::write(d.path().join("peers.json"), b"{not json").unwrap();
        std::fs::write(d.path().join("peers.json.bak"), b"also broken").unwrap();
        let r = Peers::load(d.path());
        assert!(r.list.is_empty());
        assert!(std::fs::read_dir(d.path()).unwrap().any(|e| e.unwrap().file_name().to_string_lossy().starts_with("peers.json.broken-")), "kept aside");
    }
    #[test]
    fn settings_are_checked() {
        let mut c = Config::default();
        assert!(c.apply(&json!({"relay": "custom"})).is_err());
        assert!(c.apply(&json!({"relay": "custom", "relayUrl": "ftp://x"})).is_err());
        c.apply(&json!({"relay": "custom", "relayUrl": "https://relay.example.com"})).unwrap();
        assert_eq!(c.relay, Relay::Custom);
        c.apply(&json!({"name": "  Living\u{7} room  ", "streams": 99})).unwrap();
        assert_eq!(c.name, "Living room");
        assert_eq!(c.streams, 32);
        assert!(c.apply(&json!({"compress": "max"})).is_err());
    }
    #[test]
    fn peers_are_kept() {
        let d = tempfile::tempdir().unwrap();
        let mut p = Peers::load(d.path());
        p.add("ab", "Deck");
        p.seen("ab", Some("10.0.0.2:47740".parse().unwrap()));
        let q = Peers::load(d.path());
        assert!(q.is_paired("ab"));
        assert_eq!(q.get("ab").unwrap().name, "Deck");
        let mut q = q;
        assert!(q.remove("ab"));
        assert!(!Peers::load(d.path()).is_paired("ab"));
    }
    #[test]
    fn devices_paired_before_friends_existed_are_yours() {
        let p: Vec<Peer> = serde_json::from_str(r#"[{"id":"ab","name":"Deck","pairedAt":1,"lastSeen":2,"addrs":[],"alwaysAccept":false,"signedIn":{}}]"#).unwrap();
        assert!(p[0].mine());
        assert!(!p[0].friend);
        assert_eq!(p[0].introduced_by, None);
    }
    #[test]
    fn friends_and_removals_are_kept() {
        let d = tempfile::tempdir().unwrap();
        let mut p = Peers::load(d.path());
        p.add_paired("me1", "Ally", false);
        p.add_paired("fr1", "Sam's Deck", true);
        assert!(p.is_mine("me1"));
        assert!(!p.is_mine("fr1"));
        assert!(p.is_paired("fr1"));
        assert_eq!(p.mine().count(), 1);
        // Removing a friend's device isn't passed on; removing yours is.
        assert!(p.remove_and_remember("fr1"));
        assert!(p.removed.is_empty());
        assert!(p.remove_and_remember("me1"));
        assert_eq!(p.removed.len(), 1);
        let q = Peers::load(d.path());
        assert_eq!(q.removed[0].id, "me1");
        // Pairing again clears it.
        let mut q = q;
        q.add_paired("me1", "Ally", false);
        assert!(Peers::load(d.path()).removed.is_empty());
    }
}
