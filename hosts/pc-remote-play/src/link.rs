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
        // Hearth Link says its times in milliseconds (lastSeen); the app works in seconds.
        Some(n) if n > 100_000_000_000 => (n / 1000) as u64,
        Some(n) => n as u64,
        None => 0,
    }
}

/// One request to the running service and its answer.
pub fn call(cmd: &str, args: Value, timeout_s: u64) -> Result<Value, String> {
    if let Some(f) = fixture() {
        let id = args["id"].as_str().or(args["peer"].as_str()).unwrap_or("");
        let key = match cmd { "peer.remote" => format!("remote:{id}"), "games" => format!("games:{id}"), c => c.to_string() };
        if matches!(cmd, "peer.wake" | "peer.launch" | "peer.remote.pin" | "peer.note" | "tv.send") {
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
    /// This device's own Hearth Link id (to play this PC on your TV).
    pub me_id: String,
    pub devices: Vec<Device>,
}

pub fn status() -> Result<Status, String> {
    let v = call("status", json!({}), 8)?;
    Ok(parse_status(&v))
}

/// A device's name in Hearth Link ("Nvidia PC"), if it knows it.
pub fn name_of(id: &str) -> Option<String> {
    status().ok()?.devices.into_iter().find(|d| d.id == id).map(|d| d.name)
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
    Status { me: v["me"]["name"].as_str().unwrap_or("").to_string(), me_id: v["me"]["id"].as_str().unwrap_or("").to_string(), devices }
}

/// One of your devices on Tailscale (`tailscale status --json`): signed in with this device's own account.
#[derive(Debug, Clone, PartialEq)]
pub struct TsPeer {
    pub host: String,
    /// Its MagicDNS name (without the dot at the end), else its first Tailscale address.
    pub addr: String,
    pub online: bool,
    pub os: String,
    pub last_seen: u64,
}

/// Tailscale here: on, the account ("name@") and your other devices on it (only your own account's).
pub fn parse_tailscale(v: &Value) -> (bool, String, Vec<TsPeer>) {
    let on = v["BackendState"] == "Running";
    let uid = v["Self"]["UserID"].as_u64().unwrap_or(0);
    let login = v["User"][uid.to_string()]["LoginName"].as_str().unwrap_or("");
    let account = login.split('@').next().filter(|s| !s.is_empty()).map(|s| format!("{s}@")).unwrap_or_default();
    let mut peers = Vec::new();
    if let Some(m) = v["Peer"].as_object() {
        for p in m.values() {
            if uid == 0 || p["UserID"].as_u64() != Some(uid) {
                continue; // shared with you or a tagged server: not one of yours
            }
            let host = p["HostName"].as_str().unwrap_or("").to_string();
            let dns = p["DNSName"].as_str().unwrap_or("").trim_end_matches('.').to_string();
            let ip = p["TailscaleIPs"].as_array().and_then(|a| a.first()).and_then(|x| x.as_str()).unwrap_or("").to_string();
            let addr = if dns.is_empty() { ip } else { dns };
            if host.is_empty() || addr.is_empty() {
                continue;
            }
            let seen = p["LastSeen"].as_str().and_then(rfc3339_secs).unwrap_or(0);
            peers.push(TsPeer { host, addr, online: p["Online"] == true, os: p["OS"].as_str().unwrap_or("").to_string(), last_seen: seen });
        }
    }
    peers.sort_by(|a, b| a.host.to_lowercase().cmp(&b.host.to_lowercase()));
    (on, account, peers)
}

/// "2026-12-03T21:00:05Z" → seconds since 1970 (UTC; Tailscale's own format), or None.
fn rfc3339_secs(s: &str) -> Option<u64> {
    let (d, t) = s.split_once('T')?;
    let mut dp = d.split('-').map(|x| x.parse::<i64>().ok());
    let (y, mo, da) = (dp.next()??, dp.next()??, dp.next()??);
    let t: String = t.chars().take(8).collect();
    let mut tp = t.split(':').map(|x| x.parse::<i64>().ok());
    let (h, mi, se) = (tp.next()??, tp.next()??, tp.next()??);
    if y < 2000 {
        return None;
    }
    // days from civil (Howard Hinnant's algorithm)
    let yy = if mo <= 2 { y - 1 } else { y };
    let era = yy.div_euclid(400);
    let yoe = yy - era * 400;
    let doy = (153 * (mo + if mo > 2 { -3 } else { 9 }) + 2) / 5 + da - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some((days * 86_400 + h * 3600 + mi * 60 + se) as u64)
}

fn same_name(a: &str, b: &str) -> bool {
    let n = |s: &str| s.to_lowercase().chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>();
    !a.is_empty() && n(a) == n(b)
}

/// Your devices: Hearth Link's, with Tailscale's own word on whether each is on (Hearth Link marks one online only
/// after it heard from it in the last minute), and your Tailscale devices Hearth Link hasn't paired yet (computers
/// only; their id is "ts:<address>"). This device itself is left out.
pub fn merge_tailscale(mut devices: Vec<Device>, ts: &[TsPeer], me: &str) -> Vec<Device> {
    for d in devices.iter_mut() {
        if let Some(p) = ts.iter().find(|p| same_name(&p.host, &d.name) || same_name(p.addr.split('.').next().unwrap_or(""), &d.name)) {
            d.online |= p.online;
            if d.last_seen == 0 || p.last_seen > d.last_seen {
                d.last_seen = d.last_seen.max(p.last_seen);
            }
        }
    }
    for p in ts {
        let phone = matches!(p.os.to_lowercase().as_str(), "android" | "ios" | "tvos");
        let known = devices.iter().any(|d| same_name(&p.host, &d.name) || same_name(p.addr.split('.').next().unwrap_or(""), &d.name));
        if phone || known || same_name(&p.host, me) {
            continue;
        }
        devices.push(Device {
            id: format!("ts:{}", p.addr),
            name: p.host.clone(),
            online: p.online,
            lan: false,
            relation: "mine".into(),
            kind: if p.os.eq_ignore_ascii_case("windows") { "windows".into() } else { "pc".into() },
            can_wake: false,
            last_seen: if p.online { crate::now() } else { p.last_seen },
        });
    }
    devices
}

/// A PC answered (its remote play status or a Tailscale ping): it's on, seen now; and when Hearth Link's name for it
/// didn't match its Tailscale name, the Tailscale-only copy of it (id "ts:<its address>") is folded into it.
pub fn answered(mut devices: Vec<Device>, id: &str, host: &str, now: u64) -> Vec<Device> {
    if let Some(d) = devices.iter_mut().find(|d| d.id == id) {
        d.online = true;
        d.last_seen = now;
    }
    let h = host.split(':').next().unwrap_or("").trim_end_matches('.').to_lowercase();
    if !h.is_empty() && !id.starts_with("ts:") {
        devices.retain(|d| d.id.strip_prefix("ts:").map(|a| a.trim_end_matches('.').to_lowercase() != h).unwrap_or(true));
    }
    devices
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
    // A Tailscale device Hearth Link hasn't paired yet: its address is all there is (its Sunshine is asked directly).
    if let Some(addr) = id.strip_prefix("ts:") {
        return Ok(Remote { on: true, running: true, host: addr.to_string(), tailscale: true, ..Remote::default() });
    }
    let v = call("peer.remote", json!({"id": id}), 25)?;
    let host = v["host"].as_str().unwrap_or("").to_string();
    if !host.is_empty() && !host.chars().all(|c| c.is_ascii_alphanumeric() || ".-:".contains(c)) {
        return Err("That PC gave an address that isn't one".into());
    }
    Ok(Remote { on: v["on"] == true, running: v["running"] == true, host, tailscale: v["tailscale"] == true, relay: v["relay"] == true, gpu: v["gpu"].as_str().unwrap_or("").to_string(), screen_off: v["screenOff"] == true })
}

/// Hearth Link's own connection to one of your PCs, opened for this app (moonlight.app.connect): its remote play is
/// then at the address this gives, on this device itself. No Tailscale and no router port, the same at home and away
/// (the owner, Dec 5, 2026: "hearth link already links my devices, can we piggyback on that for the pc remoteplay").
pub fn tunnel(id: &str) -> Result<Remote, String> {
    tunnel_kind(id, false)
}

/// The same connection for Hearth Stream (docs/HEARTH-STREAM.md): that PC starts Hearth's own streaming host instead
/// of Sunshine, on Hearth Stream's ports. No PIN and no pairing step: Hearth Link already knows the device.
pub fn tunnel_stream(id: &str) -> Result<Remote, String> {
    tunnel_kind(id, true)
}

/// That PC can't do Hearth Stream yet (it doesn't have it, or its Hearth Link is older): play the old way (Sunshine).
pub fn no_stream_there(e: &str) -> bool {
    ["doesn't have Hearth Stream", "Unknown request", "Unknown command", "needs a Hearth OS update"].iter().any(|w| e.contains(w))
}

fn tunnel_kind(id: &str, stream: bool) -> Result<Remote, String> {
    let ask = || call("moonlight.app.connect", json!({"id": id, "kind": if stream { "stream" } else { "sunshine" }}), 200);
    let v = match ask() {
        // A session left open (the app closed without ending it): ended, and asked once more.
        Err(e) if e.contains("connected to another one already") => {
            tunnel_close();
            ask()?
        }
        r => r?,
    };
    let host = v["host"].as_str().unwrap_or("").to_string();
    if host.is_empty() {
        return Err("Hearth Link didn't say where the connection is".into());
    }
    Ok(Remote { on: true, running: true, host, relay: v["relay"] == true, ..Remote::default() })
}

/// Ends the connection `tunnel` opened (nothing happens when there's none).
pub fn tunnel_close() {
    let _ = call("moonlight.disconnect", json!({}), 10);
}

/// Hearth Link can't open its own connection for this app here or there (an older Hearth Link on either PC, or the
/// ports are taken): the PC is then reached the old way, at the address it gives. Anything else it says is shown.
pub fn tunnel_unavailable(e: &str) -> bool {
    ["Unknown command", "isn't in the fixture", "isn't letting anyone connect right now", "hasn't added this PC", "hasn't let this PC connect",
     "needs a Hearth OS update", "using Remote play's ports", "isn't running on this device"].iter().any(|w| e.contains(w))
}

/// Asks Hearth Link to pair your Tailscale devices now (tailnet.now) and gives the Hearth Link id of the one at `addr`
/// (its MagicDNS name or Tailscale address), when it's a Hearth device and is paired: then remote play needs no PIN.
pub fn pair_now(addr: &str) -> Option<String> {
    let v = call("tailnet.now", json!({}), 30).ok()?;
    paired_id(&v, addr)
}

/// tailnet.now, answered as is (to tell an old Hearth Link from one that simply hasn't paired the PC).
pub fn tailnet_now() -> Result<Value, String> {
    call("tailnet.now", json!({}), 30)
}

/// Whether the Hearth Link running here is too old to pair your Tailscale devices on request (it answers "Unknown
/// command" to tailnet.now: 1.18.0, the one built into Hearth OS). The owner's Dec 5 case: the Store's newer copy was
/// installed but never started, so PC Remote Play waited 75 seconds for a pairing that couldn't happen.
pub fn too_old_for_tailscale(answer: &Result<Value, String>) -> bool {
    matches!(answer, Err(e) if e.contains("Unknown command") || e.contains("Unknown request"))
}

/// The message for it, with what to do (no terminal: Hearth Store's update restarts Hearth Link with its new copy).
pub const OLD_LINK: &str = "Hearth Link on this device is an older version that can't pair your Tailscale PCs. Update Hearth Store (Updates), open it once, and Hearth Link restarts with its update; then Try again.";

/// tailnet.now's answer: the paired id of the device at `addr`.
pub fn paired_id(v: &Value, addr: &str) -> Option<String> {
    let host = addr.split('.').next().unwrap_or("").to_lowercase();
    v["tailnet"].as_array()?.iter()
        .find(|d| d["host"].as_str() == Some(host.as_str()) || d["ips"].as_array().map(|a| a.iter().any(|x| x.as_str() == Some(addr))).unwrap_or(false))
        .and_then(|d| d["paired"]["id"].as_str().map(str::to_string))
}

/// Whether two addresses name the same machine: "chris-hearth.tail1234.ts.net.", "chris-hearth.tail1234.ts.net:47989"
/// and "chris-hearth" all do (ports, a trailing dot and letter case aside; a bare name matches its first label).
pub fn same_host(a: &str, b: &str) -> bool {
    let clean = |s: &str| {
        let s = s.trim().to_lowercase();
        // an IPv6 address in brackets keeps its colons; otherwise ":port" goes
        let s = if s.starts_with('[') { s.split(']').next().unwrap_or("").trim_start_matches('[').to_string() } else { s.split(':').next().unwrap_or("").to_string() };
        s.trim_end_matches('.').to_string()
    };
    let (a, b) = (clean(a), clean(b));
    if a.is_empty() || b.is_empty() {
        return false;
    }
    let first = |s: &str| s.split('.').next().unwrap_or("").to_string();
    let ip = |s: &str| s.parse::<std::net::IpAddr>().is_ok();
    a == b || (!ip(&a) && !ip(&b) && (!a.contains('.') || !b.contains('.')) && first(&a) == first(&b))
}

/// Your own PC, as Hearth Link knows it, behind a Tailscale-only entry ("ts:<address>"): its Hearth Link id, so the
/// PIN goes over Hearth Link instead of being shown (the owner, Dec 5: "the Hearth PC remote play keeps asking me for
/// a moonlight pin": his Nvidia PC was picked under its Tailscale name before Hearth Link had answered for it).
pub fn hearth_link_id_for(ts_addr: &str) -> Option<String> {
    let s = status().ok()?;
    // The Tailscale name's addresses too (MagicDNS), for a PC whose remote play gives its number instead of its name.
    let ips: Vec<std::net::IpAddr> = std::net::ToSocketAddrs::to_socket_addrs(&(ts_addr.trim_end_matches('.'), 47989u16)).map(|a| a.map(|x| x.ip()).collect()).unwrap_or_default();
    let mine = |d: &&Device| !d.id.starts_with("ts:") && d.relation == "mine";
    // Its name first (no network), then what each of your PCs' remote play says its address is.
    if let Some(d) = s.devices.iter().filter(mine).find(|d| same_name(&d.name, ts_addr.split('.').next().unwrap_or(""))) {
        return Some(d.id.clone());
    }
    s.devices.iter().filter(mine).find_map(|d| {
        let v = call("peer.remote", json!({"id": d.id}), 25).ok()?;
        let named = ["host", "name", "ip"].iter().filter_map(|k| v[*k].as_str()).any(|a| {
            same_host(a, ts_addr) || a.parse::<std::net::IpAddr>().is_ok_and(|ip| ips.contains(&ip))
        });
        named.then(|| d.id.clone())
    })
}

/// How Hearth Link knows a device: "mine", "family" or "friend" (None when it doesn't know it).
pub fn relation_of(id: &str) -> Option<String> {
    status().ok()?.devices.into_iter().find(|d| d.id == id).map(|d| d.relation)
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
    if id.starts_with("ts:") {
        return Err("Its games show once Hearth Link pairs with it (by itself, within a minute of Hearth Link being on there). Desktop and Steam Big Picture work now.".into());
    }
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

/// Your Hearth TV plays one of your PCs (docs/HEARTH-STREAM.md, "Playing on the TV"): Hearth Link sends the TV
/// `tv.play {kind: "stream", stream: {pc}}` and Hearth TV opens its Hearth Stream player for that PC. `pc` is a PC's
/// Hearth Link id, or this device's own. The TV then asks that PC itself, the same way this app does.
/// Hearth Truck (`truck`) takes the same `tv.send` and plays the PC on the truck's screen.
pub fn play_on_tv(tv: &str, tv_name: &str, pc: &str, truck: bool) -> Result<(), String> {
    call("tv.send", json!({"peer": tv, "stream": {"pc": pc}}), 45).map(|_| ()).map_err(|e| if truck { truck_words(&e, tv_name) } else { tv_words(&e, tv_name) })
}

/// What went wrong sending a PC to the truck, in words that say what to do.
pub fn truck_words(e: &str, truck: &str) -> String {
    if e.contains("isn't a Hearth TV") || e.contains("doesn't know what to do with that") {
        format!("{truck} needs Hearth Truck's update to play your PCs: on the truck's screen, open Settings › Updates, then Try again")
    } else if e.contains("didn't answer") {
        format!("{truck} didn't answer: start the truck (or wake its screen) and open Hearth Truck, then Try again")
    } else {
        tv_words(e, truck)
    }
}

/// What went wrong sending a PC to the TV, in words that say what to do (an older Hearth TV or Hearth Link).
pub fn tv_words(e: &str, tv: &str) -> String {
    if e.contains("doesn't know what to do with that") {
        format!("{tv} needs Hearth TV's update to play your PCs: on the TV, open Settings › About › Check for updates, then Try again")
    } else if e.contains("isn't a web link") || e.contains("Unknown command") {
        "Hearth Link on this device needs its update to send a PC to the TV: open Hearth Store › Updates, then Try again".into()
    } else {
        e.to_string()
    }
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
    fn an_old_hearth_link_is_told_apart_from_one_that_hasnt_paired_the_pc() {
        // The owner, Dec 5: the built-in Hearth Link 1.18.0 kept running and has no tailnet.now.
        assert!(too_old_for_tailscale(&Err("Unknown command: tailnet.now".into())));
        assert!(!too_old_for_tailscale(&Err("Hearth Link isn't running on this device".into())));
        assert!(!too_old_for_tailscale(&Ok(json!({"tailnet": []}))));
        assert!(OLD_LINK.contains("Hearth Store"), "it says what to do, no terminal");
    }

    #[test]
    fn an_older_hearth_link_means_the_old_way_and_a_real_no_is_shown() {
        assert!(tunnel_unavailable("Unknown command: moonlight.app.connect"), "this device's Hearth Link is older");
        assert!(tunnel_unavailable("chris-hearth isn't letting anyone connect right now"), "that PC's Hearth Link is older");
        assert!(tunnel_unavailable("Something else on this PC is using Remote play's ports, so the connection couldn't be opened here"));
        assert!(!tunnel_unavailable("Turn on Settings › Remote play › Use this PC from anywhere on chris-hearth first"));
        assert!(!tunnel_unavailable("chris-hearth didn't answer"));
        assert!(!tunnel_unavailable("Someone is playing on this PC right now, so it can't play on another PC at the same time"));
    }

    #[test]
    fn sending_a_pc_to_the_tv_says_what_to_do_when_either_end_is_older() {
        // An older Hearth TV (its Hearth Link doesn't know "stream" yet).
        let w = tv_words("Couldn't send it to Living room TV: The TV doesn't know what to do with that", "Living room TV");
        assert!(w.starts_with("Living room TV needs Hearth TV's update") && w.contains("Check for updates"), "{w}");
        // An older Hearth Link here reads a stream as a link.
        assert!(tv_words("That isn't a web link (it has to start with https://)", "TV").contains("Hearth Store"));
        assert!(tv_words("Unknown command: tv.send", "TV").contains("Hearth Store"));
        // Anything else is said as it is (Hearth Link's own words are plain already).
        assert_eq!(tv_words("Living room TV didn't answer (is it on?)", "Living room TV"), "Living room TV didn't answer (is it on?)");
    }

    #[test]
    fn sending_a_pc_to_the_truck_says_what_to_do() {
        // An older Hearth Link on the truck's screen (it doesn't take "truck" yet) or an older Hearth Truck.
        let w = truck_words("Couldn't send it to Truck: Truck isn't a Hearth TV", "Truck");
        assert!(w.starts_with("Truck needs Hearth Truck's update") && w.contains("Settings › Updates"), "{w}");
        assert!(truck_words("Truck didn't answer (is it on?)", "Truck").contains("start the truck"));
        // An older Hearth Link here: its own words.
        assert!(truck_words("Unknown command: tv.send", "Truck").contains("Hearth Store"));
        assert_eq!(truck_words("That isn't one of your paired devices", "Truck"), "That isn't one of your paired devices");
    }

    #[test]
    fn this_devices_own_id_is_read_for_playing_it_on_the_tv() {
        let s = parse_status(&json!({"me": {"id": "abc", "name": "Nvidia PC"}, "peers": [
            {"id": "tv1", "name": "Living room TV", "online": true, "relation": "mine", "kind": "tv"}]}));
        assert_eq!((s.me_id.as_str(), s.me.as_str()), ("abc", "Nvidia PC"));
        assert_eq!(s.devices[0].kind, "tv");
        assert_eq!(parse_status(&json!({})).me_id, "");
    }

    #[test]
    fn the_same_pc_under_its_tailscale_names() {
        assert!(same_host("chris-hearth.tail1234.ts.net.", "chris-hearth.tail1234.ts.net:47989"));
        assert!(same_host("CHRIS-HEARTH", "chris-hearth.tail1234.ts.net"));
        assert!(same_host("100.64.0.2:47989", "100.64.0.2"));
        assert!(!same_host("100.64.0.2", "100.64.0.3"));
        assert!(!same_host("chris-hearth.tail1.ts.net", "chris-ally.tail1.ts.net"));
        assert!(!same_host("", "chris-hearth"));
    }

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
    fn a_tailscale_only_pc_is_paired_first_not_asked_for_a_pin() {
        // The owner, Dec 3: "the entire goal is not to type any pins"
        let v = json!({"tailnet": [
            {"host": "chris-hearth", "ips": ["100.72.99.97"], "paired": {"id": "nv"}},
            {"host": "dad-hearth", "ips": ["100.76.68.83"], "paired": {"id": "dad", "relation": "family"}},
            {"host": "iphone172", "ips": ["100.78.75.63"], "paired": null}]});
        assert_eq!(paired_id(&v, "dad-hearth.tail1234.ts.net").as_deref(), Some("dad"));
        assert_eq!(paired_id(&v, "100.72.99.97").as_deref(), Some("nv"));
        assert_eq!(paired_id(&v, "iphone172.tail1234.ts.net"), None, "no Hearth on it: nothing to pair");
    }

    #[test]
    fn a_pc_that_answers_is_on_and_not_listed_twice() {
        // The owner, Dec 3: "on my nvidia pc its still showing its sleeping": Hearth Link calls it "Nvidia PC",
        // Tailscale "chris-hearth", so the names never matched and it showed asleep (and a second time, on).
        let hl = Device { id: "pc1".into(), name: "Nvidia PC".into(), online: false, lan: false, relation: "mine".into(), kind: "pc".into(), can_wake: true, last_seen: 5 };
        let ts = vec![TsPeer { host: "chris-hearth".into(), addr: "chris-hearth.tail1234.ts.net".into(), online: true, os: "linux".into(), last_seen: 0 }];
        let all = merge_tailscale(vec![hl], &ts, "laptop");
        assert_eq!(all.len(), 2, "before it answers: two entries");
        let all = answered(all, "pc1", "chris-hearth.tail1234.ts.net:47989", 1000);
        assert_eq!(all.len(), 1, "the Tailscale copy is folded into it");
        assert!(all[0].online && all[0].last_seen == 1000 && all[0].name == "Nvidia PC");
        // no address: only marked on
        let one = vec![Device { id: "pc2".into(), name: "Ally".into(), online: false, lan: false, relation: "mine".into(), kind: "pc".into(), can_wake: false, last_seen: 0 }];
        assert!(answered(one, "pc2", "", 7)[0].online);
    }

    #[test]
    fn tailscale_says_whats_on_and_adds_the_rest() {
        let v = json!({"BackendState": "Running", "Self": {"UserID": 7}, "User": {"7": {"LoginName": "game305.cl@gmail.com"}},
            "Peer": {
                "a": {"HostName": "chris-hearth", "DNSName": "chris-hearth.tail1.ts.net.", "Online": true, "UserID": 7, "OS": "linux", "TailscaleIPs": ["100.64.0.2"]},
                "b": {"HostName": "chris-ally", "DNSName": "chris-ally.tail1.ts.net.", "Online": true, "UserID": 7, "OS": "linux", "LastSeen": "2026-12-03T21:00:05Z"},
                "c": {"HostName": "Pixel-9", "DNSName": "pixel-9.tail1.ts.net.", "Online": true, "UserID": 7, "OS": "android"},
                "d": {"HostName": "friends-pc", "DNSName": "friends-pc.tail1.ts.net.", "Online": true, "UserID": 9, "OS": "windows"}}});
        let (on, acct, peers) = parse_tailscale(&v);
        assert!(on);
        assert_eq!(acct, "game305.cl@");
        assert_eq!(peers.len(), 3, "the friend's shared device isn't yours");
        let hearth = vec![Device { id: "pc1".into(), name: "chris-hearth".into(), online: false, lan: false, relation: "mine".into(), kind: "pc".into(), can_wake: true, last_seen: 5 }];
        let all = merge_tailscale(hearth, &peers, "chris-hearth-laptop");
        assert_eq!(all.len(), 2, "the PC, and the Ally Hearth Link hasn't paired yet (no phone)");
        assert!(all[0].online, "Tailscale says it's on even if Hearth Link didn't hear from it this minute");
        assert_eq!(all[1].id, "ts:chris-ally.tail1.ts.net");
        assert_eq!(rfc3339_secs("1970-01-02T00:00:01Z"), None);
        assert_eq!(rfc3339_secs("2026-12-03T21:00:05Z"), Some(1_796_331_605));
        assert_eq!(when(&json!(1_796_331_605_000u64)), 1_796_331_605, "Hearth Link's milliseconds");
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
