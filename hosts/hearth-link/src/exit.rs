//! "Use my home internet" on the Hearth network (the owner, Dec 10, 2026, about Tailscale's exit node: "Build our
//! own"; docs/TAILSCALE-MOVE.md, "Exit node on the Hearth network"). One of your own PCs offers "Let my devices use
//! this PC's internet" (off unless you turn it on); another of your own devices, away from home, picks "Use <PC>'s
//! internet", and then everything it sends to the internet goes, encrypted, over Hearth Link to that PC and out of
//! that PC's own internet. Names (DNS) are asked of that PC too.
//!
//! - **Only your own devices** ("Mine"): the network itself only carries your devices (net.rs), and a PC only passes on
//!   what comes from one of them. Family and friends are not on it.
//! - **Using a PC** (this device): routes moved by root's helper (hearth-net-exit `use on`): a default route through
//!   hearth0 in its own table (7710), picked after every route of the main table but its default one, so this
//!   network, hearth0's own 10.77 and anything close by stay as they were. Kept on the real network: the relays' and
//!   that PC's own real addresses (`keep_list`), or the tunnel would try to carry itself; brought up to date as
//!   Hearth Link's paths change. IPv6 to the internet is blocked while it's on (nothing leaks around the tunnel).
//!   Hearth Link then sends every packet for outside 10.77 to that PC (`route_out`).
//! - **Offering** (the PC at home): forwarding on and an nftables table that passes hearth0's traffic out of this
//!   PC's internet (masquerade), only the answers back in, never from one of your devices to another through here
//!   (hearth-net-exit `offer on`); ip_forward back to what it was when it's off. Hearth Link takes a packet from one
//!   of your devices for outside 10.77 only while it offers (`may_come_in`), and passes the names it's asked on to
//!   this PC's own DNS (`forward_dns`).
//! - **Fails safe** (red flag 2): the device using a PC asks it every 5 seconds whether it still offers. No answer
//!   for 20 seconds (`FAILSAFE_MS`), or "no", or the Hearth network stopping here: its own routes are put back by
//!   itself at once, the page says why, and it goes back to that PC by itself when it answers again (the choice is
//!   the person's and stays: red flag 9). Turning it off always puts them back. Nothing of it survives a restart
//!   (routes, rules, nftables and ip_forward are the kernel's, never written to disk), and at every start Hearth Link
//!   takes away anything an earlier run left (`leftovers`) before anything else.
//! - **Set up once** (like hearth-net-setup): root's helper (hearth-net-exit) and a polkit rule that lets the person
//!   at the PC run exactly that file, put in place with the admin password (`net.exit.setup.script`), outside the
//!   Hearth OS image so updates keep them. Hearth Link carries the helper's text, so it ships as a Hearth Link update
//!   through the Hearth Store (red flag 14).
//!
//! From the UI: net.exit.status, net.exit.find, net.exit.offer {on}, net.exit.use {peer | null}, net.exit.setup.script.
//! Asked of a PC by your other devices: net.exit.hello {using?} → {offering}.

use crate::net::{addr_of_id, ends, MTU};
use crate::node::Node;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

/// Where root's copy of hearth-net-exit lives (beside hearth-net-setup, outside the image).
pub const HELPER: &str = "/var/lib/hearth/net/hearth-net-exit";
/// The rule that lets the person at the PC run it without a password.
pub const RULE: &str = "/etc/polkit-1/rules.d/49-hearth-net-exit.rules";
/// hearth-net-exit, as it's installed (the same text as hosts/hearth-link/system/hearth-net-exit).
pub const HELPER_PY: &str = include_str!("../system/hearth-net-exit");
/// What the helper leaves while this PC offers (root's, in /run: gone after a restart).
pub const MARK: &str = "/run/hearth-net/exit-offer.json";
/// No answer from the PC carrying this device's internet for this long: the device's own routes come back.
pub const FAILSAFE_MS: u64 = 20_000;
/// How often that PC is asked.
pub const HELLO_MS: u64 = 5_000;
/// The helper's rule that moves the traffic (and its first and last priorities).
pub const PRIO_EXIT: u32 = 7750;
const PRIOS: std::ops::Range<u32> = 7700..7800;
const END: &str = "HEARTH_NET_EXIT_END_OF_FILE";

/// Where the helper's mark is ($HEARTH_NET_EXIT_STATE, the folder, as the helper reads it: the e2e test's devices
/// each have their own; through pkexec the helper never sees it, so on a PC it's always /run/hearth-net).
pub fn mark() -> String {
    std::env::var("HEARTH_NET_EXIT_STATE").ok().filter(|p| p.starts_with('/') && !p.contains("..")).map(|d| format!("{d}/exit-offer.json")).unwrap_or_else(|| MARK.into())
}

/// The helper's path ($HEARTH_NET_EXIT_HELPER for the e2e test, which runs as root in its own namespaces).
pub fn helper() -> String {
    std::env::var("HEARTH_NET_EXIT_HELPER").ok().filter(|p| p.starts_with('/') && !p.contains("..")).unwrap_or_else(|| HELPER.into())
}

/// The polkit rule for `helper`: only that file, only from a local active session, only for administrators.
pub fn rule_text(helper: &str) -> String {
    format!(
        "// Hearth: \"Use my home internet\" on the Hearth network (Hearth Link) moves this PC's routes, or lets your\n\
         // devices use this PC's internet, without a password prompt each time. Put here by Settings > Hearth network;\n\
         // taken away there. Only that helper, only from a local active session, only for administrators.\n\
         polkit.addRule(function (action, subject) {{\n\
         \x20   if (action.id == \"org.freedesktop.policykit.exec\" &&\n\
         \x20       action.lookup(\"program\") == \"{helper}\" &&\n\
         \x20       subject.local && subject.active && (subject.isInGroup(\"wheel\") || subject.isInGroup(\"sudo\"))) {{\n\
         \x20       return polkit.Result.YES;\n\
         \x20   }}\n\
         }});\n"
    )
}

/// The script root runs once (bash, on its standard input) to put the helper and its rule in place, each written
/// beside its place and swapped in, owned by root. Nothing is started.
pub fn installer(helper: &str, rule: &str) -> String {
    let dir = |p: &str| std::path::Path::new(p).parent().map(|d| d.to_string_lossy().to_string()).unwrap_or_else(|| "/".into());
    let (hd, rd) = (dir(helper), dir(rule));
    format!(
        "set -eu\numask 022\n\
         mkdir -p '{hd}' '{rd}'\n\
         if [ \"$(id -u)\" = 0 ]; then chown 0:0 '{hd}'; chmod 755 '{hd}'; fi\n\
         cat > '{helper}.new' <<'{END}'\n{HELPER_PY}{END}\n\
         chmod 755 '{helper}.new'\n\
         cat > '{rule}.new' <<'{END}'\n{rule_text}{END}\n\
         chmod 644 '{rule}.new'\n\
         if [ \"$(id -u)\" = 0 ]; then chown 0:0 '{helper}.new' '{rule}.new'; fi\n\
         mv -f '{helper}.new' '{helper}'\n\
         mv -f '{rule}.new' '{rule}'\n\
         sync -f '{helper}' 2>/dev/null || true\n\
         echo hearth-net-exit: set up\n",
        rule_text = rule_text(helper)
    )
}

/// The script that takes it away again: whatever it had in place first (routes back, forwarding back), then the
/// helper and the rule.
pub fn remover(helper: &str, rule: &str) -> String {
    format!("set -u\nif [ -f '{helper}' ]; then python3 '{helper}' use off >/dev/null 2>&1 || true; python3 '{helper}' offer off >/dev/null 2>&1 || true; fi\nrm -f '{helper}' '{helper}.new' '{rule}' '{rule}.new'\necho hearth-net-exit: removed\n")
}

// ------------------------------------------------------------------ what goes where (pure, tested)

/// Hearth's own range, 10.77.0.0/16.
pub fn in_hearth(a: Ipv4Addr) -> bool {
    let o = a.octets();
    o[0] == 10 && o[1] == 77
}

/// Somewhere a packet may be carried to on the internet: not Hearth's own, not this PC, not everyone.
fn outside(a: Ipv4Addr) -> bool {
    !in_hearth(a) && !a.is_loopback() && !a.is_multicast() && !a.is_broadcast() && !a.is_unspecified()
}

/// Where a packet read from hearth0 goes.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Out {
    /// To the one of your devices whose 10.77 address it's for.
    Peer,
    /// To the PC carrying this device's internet.
    Exit,
    Drop,
}

/// `using`: this device sends its internet through another PC; `offering`: this PC carries your devices'.
/// From this device: to one of yours (10.77), or, while using a PC, anything for the internet to that PC. From the
/// internet (only while offering): the answer for one of your devices, to that device. Nothing else.
pub fn route_out(src: Ipv4Addr, dst: Ipv4Addr, me: Ipv4Addr, using: bool, offering: bool) -> Out {
    if src == me {
        if in_hearth(dst) {
            return if dst == me { Out::Drop } else { Out::Peer };
        }
        return if using && outside(dst) { Out::Exit } else { Out::Drop };
    }
    if offering && in_hearth(dst) && dst != me && !in_hearth(src) && !src.is_loopback() {
        return Out::Peer;
    }
    Out::Drop
}

/// A packet from your device `theirs` may come in: its own address to this one's (as always); while this device uses
/// `theirs` for its internet, the internet's answers to this device; while this PC carries `theirs`'s internet,
/// that device's packets for the internet (never for another of your devices: nothing is passed on through here).
pub fn may_come_in(p: &[u8], theirs: Ipv4Addr, me: Ipv4Addr, they_carry_mine: bool, i_carry_theirs: bool) -> bool {
    if p.len() > MTU + 100 {
        return false;
    }
    let Some((src, dst)) = ends(p) else { return false };
    if (src, dst) == (theirs, me) {
        return true;
    }
    if they_carry_mine && dst == me && !in_hearth(src) && !src.is_loopback() && !src.is_unspecified() {
        return true;
    }
    i_carry_theirs && src == theirs && outside(dst)
}

/// The real addresses that must stay on the real network while this device's internet goes through a PC: the
/// relays and that PC's own addresses (else the tunnel would try to carry itself). Never Hearth's own, this PC's
/// own (loopback), "everyone" or multicast; each once; at most 32, in order.
pub fn keep_list(ips: impl IntoIterator<Item = IpAddr>) -> Vec<IpAddr> {
    let mut v: Vec<IpAddr> = Vec::new();
    for ip in ips {
        let ip = match ip {
            IpAddr::V6(a) => a.to_ipv4_mapped().map(IpAddr::V4).unwrap_or(IpAddr::V6(a)),
            a => a,
        };
        let bad = match ip {
            IpAddr::V4(a) => in_hearth(a) || a.is_loopback() || a.is_unspecified() || a.is_multicast() || a.is_broadcast(),
            IpAddr::V6(a) => a.is_loopback() || a.is_unspecified() || a.is_multicast(),
        };
        if !bad && !v.contains(&ip) {
            v.push(ip);
        }
    }
    v.sort();
    v.truncate(32);
    v
}

/// A relay's host and port from its address (https://relay.example.com/ → relay.example.com, 443).
pub fn relay_host(url: &str) -> Option<(String, u16)> {
    let (scheme, rest) = url.split_once("://")?;
    let def = match scheme { "https" => 443, "http" => 80, _ => return None };
    let hostport = rest.split(['/', '?', '#']).next()?;
    if hostport.is_empty() || hostport.contains('@') {
        return None;
    }
    if let Some(r) = hostport.strip_prefix('[') {
        let (h, after) = r.split_once(']')?;
        let port = match after.strip_prefix(':') { Some(p) => p.parse().ok()?, None if after.is_empty() => def, None => return None };
        return Some((h.to_string(), port));
    }
    match hostport.rsplit_once(':') {
        Some((h, p)) => Some((h.to_string(), p.parse().ok()?)),
        None => Some((hostport.to_string(), def)),
    }
}

/// What the fail-safe does now.
#[derive(Debug, PartialEq, Eq, Clone)]
pub enum Watch {
    /// Leave it as it is.
    Keep,
    /// Put this device's own routes back (with why, in words).
    Restore(String),
    /// Send the internet through the PC (it answered just now that it offers).
    Apply,
}

/// The fail-safe: `applied` the routes point at the PC; `last_answer` when it last answered (ms, 0 never);
/// `offering` what it said; `net_running` the Hearth network runs here.
pub fn watch(now: u64, applied: bool, last_answer: u64, offering: Option<bool>, net_running: bool, name: &str) -> Watch {
    if !net_running {
        return if applied { Watch::Restore("the Hearth network stopped on this device".into()) } else { Watch::Keep };
    }
    let fresh = last_answer > 0 && now.saturating_sub(last_answer) <= FAILSAFE_MS;
    if applied {
        if !fresh {
            return Watch::Restore(format!("{name} stopped answering"));
        }
        if offering == Some(false) {
            return Watch::Restore(format!("{name} stopped sharing its internet"));
        }
        return Watch::Keep;
    }
    if fresh && offering == Some(true) { Watch::Apply } else { Watch::Keep }
}

/// `ip rule show`'s lines: any rule of ours (7700-7799) still there.
pub fn leftovers(ip_rules: &str) -> bool {
    ip_rules.lines().filter_map(|l| l.split(':').next()?.trim().parse::<u32>().ok()).any(|p| PRIOS.contains(&p))
}

/// `ip rule show`'s lines: the rule that moves the traffic is there.
pub fn routes_live(ip_rules: &str) -> bool {
    ip_rules.lines().any(|l| l.split(':').next().and_then(|p| p.trim().parse::<u32>().ok()) == Some(PRIO_EXIT) && l.contains("lookup 7710"))
}

/// A DNS question for a .hearth name (Some(true)), for any other name (Some(false)), or not a plain question (None).
pub fn asks_hearth(q: &[u8]) -> Option<bool> {
    if q.len() < 17 || q.len() > 512 || q[2] & 0x80 != 0 || u16::from_be_bytes([q[4], q[5]]) != 1 {
        return None;
    }
    let mut i = 12;
    let mut last = String::new();
    loop {
        let len = *q.get(i)? as usize;
        i += 1;
        if len == 0 {
            break;
        }
        if len > 63 {
            return None;
        }
        last = String::from_utf8_lossy(q.get(i..i + len)?).to_ascii_lowercase();
        i += len;
    }
    q.get(i + 3)?;
    Some(last == "hearth")
}

/// This PC's own DNS from resolv.conf's text: its first name server (port 53), never one of Hearth's own.
pub fn upstream_of(resolv: &str) -> Option<SocketAddr> {
    resolv.lines().filter_map(|l| {
        let mut w = l.split_whitespace();
        (w.next()? == "nameserver").then_some(())?;
        let ip: IpAddr = w.next()?.split('%').next()?.parse().ok()?;
        match ip { IpAddr::V4(a) if in_hearth(a) || a.is_unspecified() => None, _ => Some(SocketAddr::new(ip, 53)) }
    }).next()
}

// ------------------------------------------------------------------ the running state (never saved)

#[derive(Default)]
struct Ex {
    /// This PC's offer is in place (the helper said so).
    offer: bool,
    offer_error: String,
    offer_tried: u64,
    /// Your devices that sent their internet through this PC lately (id → when, ms).
    clients: HashMap<String, u64>,
    /// The routes point at this PC (id, its Hearth address).
    using: Option<(String, Ipv4Addr)>,
    /// What the person sees: "off", "waiting" (picked, not answered yet), "on", "fallback".
    phase: &'static str,
    reason: String,
    since: u64,
    last_answer: u64,
    offering: Option<bool>,
    asked_at: u64,
    keep: Vec<IpAddr>,
    keep_at: u64,
    dns: Option<bool>,
    error: String,
    /// When moving or putting back last failed (tried again after a pause, never in a tight loop).
    apply_failed: u64,
    restore_failed: u64,
}

fn offer_lock() -> &'static tokio::sync::Mutex<()> {
    static L: OnceLock<tokio::sync::Mutex<()>> = OnceLock::new();
    L.get_or_init(|| tokio::sync::Mutex::new(()))
}

fn ex() -> &'static Mutex<Ex> {
    static S: OnceLock<Mutex<Ex>> = OnceLock::new();
    S.get_or_init(|| Mutex::new(Ex { phase: "off", ..Ex::default() }))
}

/// For every packet: (the PC carrying this device's internet, this PC carries your devices').
pub fn modes() -> (Option<(String, Ipv4Addr)>, bool) {
    let e = crate::lock(ex());
    (e.using.clone(), e.offer)
}

/// One of your devices sent its internet through this PC just now.
pub fn client_seen(id: &str) {
    crate::lock(ex()).clients.insert(id.to_string(), crate::now_ms());
}

/// This PC carries your devices' internet now (for the names it passes on).
pub fn offering() -> bool {
    crate::lock(ex()).offer
}

/// Runs the helper: as root (the e2e test) directly, as the person through pkexec (the rule: no password). Only when
/// root's copy is in place and this Hearth Link's own.
fn helper_run(args: &[&str], secs: u64) -> Result<Value, String> {
    let h = helper();
    match crate::net::file_state(&h, 0, HELPER_PY) {
        "ready" => {}
        "old" => return Err("its part on this PC is from another version: set it up again (Settings › Hearth network, your admin password once)".into()),
        _ => return Err("it isn't set up on this PC yet (Settings › Hearth network asks for your admin password once)".into()),
    }
    // SAFETY: getuid has no arguments and can't fail.
    let root = unsafe { libc::getuid() } == 0;
    let last = if root {
        crate::net::run_wait(&h, args, None, secs)?
    } else {
        let mut a = vec![h.as_str()];
        a.extend_from_slice(args);
        crate::net::run_wait("pkexec", &a, None, secs)?
    };
    Ok(serde_json::from_str(&last).unwrap_or(Value::Null))
}

fn ip_rules() -> String {
    std::process::Command::new("ip").args(["-4", "rule", "show"]).stderr(std::process::Stdio::null()).output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default()
}

fn offer_live() -> bool {
    std::path::Path::new(&mark()).exists() && std::fs::read_to_string("/proc/sys/net/ipv4/ip_forward").map(|t| t.trim() == "1").unwrap_or(false)
}

static DNS_BUSY: AtomicUsize = AtomicUsize::new(0);

/// One name asked of this PC by one of your devices using its internet: passed to this PC's own DNS (its own
/// thread, 4 seconds at most, 64 at once at most), the answer sent back as it came.
pub fn forward_dns(sock: &std::net::UdpSocket, q: Vec<u8>, from: SocketAddr) {
    if DNS_BUSY.fetch_add(1, Ordering::SeqCst) >= 64 {
        DNS_BUSY.fetch_sub(1, Ordering::SeqCst);
        return;
    }
    let Ok(back) = sock.try_clone() else {
        DNS_BUSY.fetch_sub(1, Ordering::SeqCst);
        return;
    };
    let up = std::env::var("HEARTH_NET_EXIT_UPSTREAM").ok().and_then(|s| s.parse::<SocketAddr>().ok())
        .or_else(|| upstream_of(&std::fs::read_to_string("/etc/resolv.conf").unwrap_or_default()));
    let spawned = std::thread::Builder::new().name("hearth-net-dns".into()).spawn(move || {
        let r = (|| -> Option<()> {
            let up = up?;
            let s = std::net::UdpSocket::bind(if up.is_ipv4() { "0.0.0.0:0" } else { "[::]:0" }).ok()?;
            s.set_read_timeout(Some(Duration::from_secs(4))).ok()?;
            s.connect(up).ok()?;
            s.send(&q).ok()?;
            let mut buf = vec![0u8; 4096];
            let n = s.recv(&mut buf).ok()?;
            // Only the answer to this question (its number), nothing else that arrived.
            if n >= 12 && buf[..2] == q[..2] {
                let _ = back.send_to(&buf[..n], from);
            }
            Some(())
        })();
        let _ = r;
        DNS_BUSY.fetch_sub(1, Ordering::SeqCst);
    });
    if spawned.is_err() {
        DNS_BUSY.fetch_sub(1, Ordering::SeqCst);
    }
}

impl Node {
    fn exit_peer_name(&self, id: &str) -> String {
        crate::lock(&self.peers).get(id).map(|p| p.name.clone()).unwrap_or_else(|| "That PC".into())
    }

    /// The addresses Hearth Link reaches `id` and the relays by right now, plus the ones it knows of: kept on the
    /// real network while this device's internet goes through `id`.
    async fn exit_keep(self: &Arc<Self>, id: &str) -> Vec<IpAddr> {
        let mut ips: Vec<IpAddr> = Vec::new();
        let mut relays: Vec<String> = self.ep.addr().relay_urls().map(|u| u.to_string()).collect();
        let mut conns = Vec::new();
        if let Some(c) = self.conns.lock().await.get(id).cloned() {
            conns.push(c);
        }
        if let Some(c) = crate::net::conn_of(id) {
            conns.push(c);
        }
        for c in &conns {
            for p in c.paths().iter() {
                match p.remote_addr() {
                    iroh::TransportAddr::Ip(a) => ips.push(a.ip()),
                    iroh::TransportAddr::Relay(u) => relays.push(u.to_string()),
                    #[allow(unreachable_patterns)]
                    _ => {}
                }
            }
        }
        {
            let ps = crate::lock(&self.peers);
            if let Some(p) = ps.get(id) {
                ips.extend(p.addrs.iter().filter_map(|a| a.parse::<SocketAddr>().ok()).map(|a| a.ip()));
                if let Some(r) = p.signed_in.get("relay").and_then(Value::as_str) {
                    relays.push(r.to_string());
                }
            }
        }
        {
            let c = crate::lock(&self.cfg);
            if !c.relay_url.is_empty() {
                relays.push(c.relay_url.clone());
            }
        }
        relays.sort();
        relays.dedup();
        for r in relays {
            if let Some((h, port)) = relay_host(&r) {
                if let Ok(Ok(found)) = tokio::time::timeout(Duration::from_secs(3), tokio::net::lookup_host((h.as_str(), port))).await {
                    ips.extend(found.map(|a| a.ip()));
                }
            }
        }
        keep_list(ips)
    }

    async fn exit_helper(&self, args: Vec<String>, secs: u64) -> Result<Value, String> {
        tokio::task::spawn_blocking(move || {
            let a: Vec<&str> = args.iter().map(String::as_str).collect();
            helper_run(&a, secs)
        })
        .await
        .map_err(|e| e.to_string())?
    }

    /// Sends this device's internet through `id` (which just said it offers).
    async fn exit_apply(self: &Arc<Self>, id: &str) -> Result<(), String> {
        let keep = self.exit_keep(id).await;
        let to = addr_of_id(id);
        let mut args = vec!["use".to_string(), "on".into(), to.to_string(), self.net_addr().to_string()];
        args.extend(keep.iter().map(|k| k.to_string()));
        let r = self.exit_helper(args, 40).await;
        let mut e = crate::lock(ex());
        match r {
            Ok(v) => {
                e.using = Some((id.to_string(), to));
                e.phase = "on";
                e.reason.clear();
                e.error.clear();
                e.since = crate::now_ms();
                e.keep = keep;
                e.keep_at = e.since;
                e.dns = v.get("dns").and_then(Value::as_bool);
                eprintln!("hearth-link: network: this device's internet goes through {} now", id.get(..8).unwrap_or(id));
                Ok(())
            }
            Err(err) => {
                e.error = err.clone();
                e.apply_failed = crate::now_ms();
                Err(err)
            }
        }
    }

    /// This device's own routes back (and the phase it's left in, with why).
    async fn exit_restore(&self, phase: &'static str, reason: String) -> Result<(), String> {
        let applied = crate::lock(ex()).using.is_some();
        let r = if applied || std::path::Path::new(&helper()).exists() {
            self.exit_helper(vec!["use".into(), "off".into(), self.net_addr().to_string()], 40).await.map(|_| ())
        } else {
            Ok(())
        };
        let mut e = crate::lock(ex());
        if r.is_ok() {
            e.using = None;
        }
        e.phase = phase;
        e.reason = reason.clone();
        e.since = crate::now_ms();
        e.dns = None;
        if let Err(err) = &r {
            e.error = format!("This device's own routes couldn't be put back: {err}");
            e.restore_failed = e.since;
        } else if applied {
            eprintln!("hearth-link: network: this device's internet goes the normal way again ({reason})");
        }
        r
    }

    /// One change of the offer at a time (the tick, the switch, Hearth Link stopping): a switch turned off while the
    /// tick was still turning it on found nothing to take away yet, and the tick's "on" landed after it (CI, Dec 11:
    /// B off, yet ip_forward 1 and its table still there).
    async fn exit_offer_set(&self, on: bool) -> Result<(), String> {
        let _one = offer_lock().lock().await;
        self.exit_offer_set_now(on).await
    }

    async fn exit_offer_set_now(&self, on: bool) -> Result<(), String> {
        let r = self.exit_helper(vec!["offer".into(), if on { "on" } else { "off" }.into()], 40).await;
        let mut e = crate::lock(ex());
        match &r {
            Ok(_) => {
                e.offer = on;
                e.offer_error.clear();
            }
            Err(err) => {
                // Tried again in a minute, never in a tight loop.
                e.offer_tried = crate::now_ms();
                e.offer_error = err.clone();
            }
        }
        r.map(|_| ())
    }

    /// Asks `id` whether it offers its internet (4 seconds at most): Some(offering) or None (no answer).
    async fn exit_hello(self: &Arc<Self>, id: &str, using: bool) -> Option<bool> {
        let r = tokio::time::timeout(Duration::from_secs(4), self.request(id, &json!({"op": "net.exit.hello", "using": using}))).await;
        match r {
            Ok(Ok(v)) => v.get("offering").and_then(Value::as_bool),
            _ => None,
        }
    }

    /// Everything of it off (Hearth Link stopping, the network turned off or taken off): routes back, offer off.
    pub async fn exit_down(&self, why: &str) {
        let (using, offer) = {
            let e = crate::lock(ex());
            (e.using.is_some(), e.offer)
        };
        if using {
            let _ = self.exit_restore("fallback", why.to_string()).await;
        }
        if offer {
            let _ = self.exit_offer_set(false).await;
        }
    }

    /// At Hearth Link's start: whatever an earlier run left is taken away first, then the person's choices are
    /// carried out while the network runs (and the fail-safe watches).
    pub fn exit_boot(self: &Arc<Self>) {
        let n = self.clone();
        tokio::spawn(async move {
            let rules = tokio::task::spawn_blocking(ip_rules).await.unwrap_or_default();
            if leftovers(&rules) {
                eprintln!("hearth-link: network: routes of \"Use my home internet\" were left from before; putting this device's own back");
                let _ = n.exit_restore("off", String::new()).await;
            }
            if std::path::Path::new(&mark()).exists() {
                let _ = n.exit_offer_set(false).await;
            }
            loop {
                n.exit_tick().await;
                tokio::time::sleep(Duration::from_secs(1)).await;
            }
        });
    }

    async fn exit_tick(self: &Arc<Self>) {
        let (offer_want, use_want) = {
            let c = crate::lock(&self.cfg);
            (c.exit_offer && c.network, c.exit_use.clone())
        };
        let running = crate::net::is_running();
        let now = crate::now_ms();
        // Offering: in place while it's wanted and the network runs; tried again each minute when it failed.
        {
            // Looked at again under the offer's lock: the switch may have changed it meanwhile.
            let _one = offer_lock().lock().await;
            let offer_want = { let c = crate::lock(&self.cfg); c.exit_offer && c.network } && offer_want;
            let (offer, tried) = {
                let e = crate::lock(ex());
                (e.offer, e.offer_tried)
            };
            if offer_want && running && !offer && now.saturating_sub(tried) > 60_000 {
                let _ = self.exit_offer_set_now(true).await;
            } else if offer && !(offer_want && running) {
                let _ = self.exit_offer_set_now(false).await;
            }
        }
        // Using a PC.
        let mine = !use_want.is_empty() && crate::lock(&self.peers).is_mine(&use_want);
        let applied = crate::lock(ex()).using.clone();
        if !mine {
            if applied.is_some() {
                let why = if use_want.is_empty() { String::new() } else { "that PC isn't one of your devices any more".into() };
                let _ = self.exit_restore(if use_want.is_empty() { "off" } else { "fallback" }, why).await;
            } else if use_want.is_empty() {
                crate::lock(ex()).phase = "off";
            }
            return;
        }
        if let Some((id, _)) = &applied {
            if *id != use_want {
                let _ = self.exit_restore("waiting", String::new()).await;
                return;
            }
        }
        {
            let mut e = crate::lock(ex());
            if e.phase == "off" {
                e.phase = "waiting";
                e.since = now;
            }
        }
        let asked = crate::lock(ex()).asked_at;
        if now.saturating_sub(asked) >= HELLO_MS && running {
            crate::lock(ex()).asked_at = now;
            let said = self.exit_hello(&use_want, true).await;
            let mut e = crate::lock(ex());
            if said.is_some() {
                e.last_answer = crate::now_ms();
                e.offering = said;
            }
        }
        let (last, offering, phase, apply_failed, restore_failed) = {
            let e = crate::lock(ex());
            (e.last_answer, e.offering, e.phase, e.apply_failed, e.restore_failed)
        };
        let name = self.exit_peer_name(&use_want);
        match watch(crate::now_ms(), applied.is_some(), last, offering, running, &name) {
            Watch::Apply => {
                if phase != "on" && now.saturating_sub(apply_failed) > 30_000 {
                    let _ = self.exit_apply(&use_want).await;
                }
            }
            Watch::Restore(why) => {
                if now.saturating_sub(restore_failed) > 10_000 {
                    let _ = self.exit_restore("fallback", why).await;
                }
            }
            Watch::Keep => {
                // The paths Hearth Link uses change (a direct path found, another relay): kept up to date.
                let due = applied.is_some() && now.saturating_sub(crate::lock(ex()).keep_at) > 15_000;
                if due {
                    let keep = self.exit_keep(&use_want).await;
                    let same = crate::lock(ex()).keep == keep;
                    crate::lock(ex()).keep_at = now;
                    if !same {
                        let mut args = vec!["use".to_string(), "keep".into(), addr_of_id(&use_want).to_string(), self.net_addr().to_string()];
                        args.extend(keep.iter().map(|k| k.to_string()));
                        if self.exit_helper(args, 30).await.is_ok() {
                            crate::lock(ex()).keep = keep;
                        }
                    }
                }
            }
        }
    }

    /// net.exit.hello from one of your devices: whether this PC carries your devices' internet now.
    pub(crate) fn exit_answer(&self, peer: &str, req: &Value) -> Value {
        let offering = crate::lock(&self.cfg).exit_offer && crate::net::is_running() && offering();
        if offering && req.get("using").and_then(Value::as_bool) == Some(true) {
            client_seen(peer);
        }
        json!({"offering": offering})
    }

    /// For Settings: both halves, looked up now where they can be (red flag 18).
    pub fn exit_status(&self) -> Value {
        let (offer_on, use_id, net_on) = {
            let c = crate::lock(&self.cfg);
            (c.exit_offer, c.exit_use.clone(), c.network)
        };
        let running = crate::net::is_running();
        let rules = ip_rules();
        let live = routes_live(&rules);
        let e = crate::lock(ex());
        let now = crate::now_ms();
        let hosts = self.net_hosts();
        let host = |id: &str| hosts.iter().find(|(i, _)| i == id).map(|(_, h)| format!("{h}.hearth")).unwrap_or_default();
        let clients: Vec<Value> = e.clients.iter().filter(|(_, at)| now.saturating_sub(**at) < 120_000).map(|(id, at)| json!({"id": id, "name": self.exit_peer_name(id), "host": host(id), "at": at})).collect();
        // What it says is what's really in place: "on" only while the routes are there.
        let state = if use_id.is_empty() { "off" } else if e.phase == "on" && !live { "fallback" } else { e.phase };
        let reason = if state == "fallback" && e.phase == "on" { "its routes went away; Hearth puts them back when the PC answers".to_string() } else { e.reason.clone() };
        let choices: Vec<Value> = crate::lock(&self.peers).mine().map(|p| json!({"id": p.id, "name": p.name, "host": host(&p.id)})).collect();
        let (use_name, use_addr) = if use_id.is_empty() { (String::new(), String::new()) } else { (self.exit_peer_name(&use_id), addr_of_id(&use_id).to_string()) };
        json!({
            "setup": crate::net::file_state(&helper(), 0, HELPER_PY),
            "network": {"on": net_on, "running": running},
            "offer": {"on": offer_on, "running": offer_on && e.offer && offer_live(), "error": e.offer_error, "clients": clients},
            "use": {"peer": use_id, "name": use_name, "host": host(&use_id), "address": use_addr,
                    "state": state, "reason": reason, "since": e.since, "routes": live, "leftover": !live && leftovers(&rules),
                    "dns": e.dns, "lastAnswer": e.last_answer, "error": e.error, "keep": e.keep.len(),
                    "failsafeSeconds": FAILSAFE_MS / 1000},
            "choices": choices,
        })
    }

    fn exit_save(&self, offer: Option<bool>, use_id: Option<String>) -> Result<(), String> {
        let mut c = crate::lock(&self.cfg).clone();
        if let Some(o) = offer {
            c.exit_offer = o;
        }
        if let Some(u) = use_id {
            c.exit_use = u;
        }
        c.save(&self.dir)?;
        *crate::lock(&self.cfg) = c;
        Ok(())
    }

    /// net.exit.*: plain words when something can't be done (red flag 20).
    pub(crate) async fn exit_command(self: &Arc<Self>, cmd: &str, a: &Value) -> Result<Value, String> {
        match cmd {
            "net.exit.status" => Ok(self.exit_status()),
            "net.exit.setup.script" => Ok(json!({"run": ["pkexec", "/bin/bash", "-s"], "script": installer(HELPER, RULE), "remove": remover(HELPER, RULE), "setup": crate::net::file_state(&helper(), 0, HELPER_PY)})),
            "net.exit.find" => {
                let peers: Vec<(String, String)> = crate::lock(&self.peers).mine().map(|p| (p.id.clone(), p.name.clone())).collect();
                let hosts = self.net_hosts();
                let asks: Vec<_> = peers.into_iter().map(|(id, name)| {
                    let n = self.clone();
                    let host = hosts.iter().find(|(i, _)| *i == id).map(|(_, h)| format!("{h}.hearth")).unwrap_or_default();
                    tokio::spawn(async move {
                        let said = n.exit_hello(&id, false).await;
                        json!({"id": id, "name": name, "host": host, "answers": said.is_some(), "offering": said})
                    })
                }).collect();
                let mut devices = Vec::new();
                for h in asks {
                    if let Ok(v) = h.await {
                        devices.push(v);
                    }
                }
                Ok(json!({"devices": devices, "at": crate::now_ms()}))
            }
            "net.exit.offer" => {
                let on = a["on"].as_bool().ok_or("on: true or false")?;
                if !on {
                    // Off is always remembered, then taken away (red flag 2: turning it off always works).
                    let _one = offer_lock().lock().await;
                    self.exit_save(Some(false), None)?;
                    // Taken away whenever this PC has the helper, whatever this run remembers (CI, Dec 11: B off after
                    // a restart left ip_forward 1 and its table): off on a PC that never offered changes nothing.
                    let was = crate::lock(ex()).offer || std::path::Path::new(&mark()).exists() || crate::net::file_state(&helper(), 0, HELPER_PY) == "ready";
                    if was {
                        if let Err(e) = self.exit_offer_set_now(false).await {
                            return Err(format!("It's off, but forwarding couldn't be taken away yet: {e}. Restarting this PC takes it away"));
                        }
                    }
                    return Ok(self.exit_status());
                }
                if !(crate::lock(&self.cfg).network && crate::net::is_running()) {
                    return Err("Turn on the Hearth network on this PC first: your devices reach this PC's internet over it".into());
                }
                let using = crate::lock(ex()).using.is_some() || !crate::lock(&self.cfg).exit_use.is_empty();
                if using {
                    return Err("This PC uses another PC's internet right now: stop that first, then it can share its own".into());
                }
                let _one = offer_lock().lock().await;
                self.exit_offer_set_now(true).await.map_err(|e| format!("This PC's internet couldn't be shared: {e}"))?;
                if let Err(e) = self.exit_save(Some(true), None) {
                    // Not remembered: not left on either.
                    let _ = self.exit_offer_set_now(false).await;
                    return Err(e);
                }
                Ok(self.exit_status())
            }
            "net.exit.use" => {
                let id = a["peer"].as_str().unwrap_or("").to_string();
                if id.is_empty() {
                    self.exit_save(None, Some(String::new()))?;
                    let r = self.exit_restore("off", String::new()).await;
                    crate::lock(ex()).last_answer = 0;
                    return match r {
                        Ok(()) => Ok(self.exit_status()),
                        Err(e) => Err(format!("It's off, but this device's own routes couldn't be put back yet: {e}. Turning the Hearth network off, or restarting, puts them back")),
                    };
                }
                if id == self.me {
                    return Err("This device can't use its own internet through itself".into());
                }
                if !crate::lock(&self.peers).is_mine(&id) {
                    return Err("Only your own devices can carry your internet (paired as Mine in Your devices)".into());
                }
                let name = self.exit_peer_name(&id);
                if !(crate::lock(&self.cfg).network && crate::net::is_running()) {
                    return Err("Turn on the Hearth network on this device first: your internet goes over it".into());
                }
                if crate::lock(&self.cfg).exit_offer {
                    return Err("This PC shares its own internet with your devices: turn that off first".into());
                }
                match crate::net::file_state(&helper(), 0, HELPER_PY) {
                    "ready" => {}
                    _ => return Err("This device isn't set up for it yet: turning it on in Settings › Hearth network asks for your admin password once".into()),
                }
                match self.exit_hello(&id, true).await {
                    Some(true) => {}
                    Some(false) => return Err(format!("{name} isn't sharing its internet. On {name}: Settings › Hearth network › Let my devices use this PC's internet")),
                    None => return Err(format!("{name} isn't answering (it's off, asleep or offline), so your internet stays as it is")),
                }
                {
                    let mut e = crate::lock(ex());
                    e.last_answer = crate::now_ms();
                    e.offering = Some(true);
                }
                let other = crate::lock(ex()).using.as_ref().map(|(u, _)| *u != id).unwrap_or(false);
                if other {
                    let _ = self.exit_restore("waiting", String::new()).await;
                }
                self.exit_apply(&id).await.map_err(|e| format!("Your internet couldn't be moved to {name}: {e}. It stays as it was"))?;
                if let Err(e) = self.exit_save(None, Some(id)) {
                    // Not remembered: not left on either (a setting never says one thing while another is in place).
                    let _ = self.exit_restore("off", String::new()).await;
                    return Err(e);
                }
                Ok(self.exit_status())
            }
            _ => Err(format!("Unknown command: {cmd}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v4(s: &str) -> Ipv4Addr {
        s.parse().unwrap()
    }

    fn packet(src: Ipv4Addr, dst: Ipv4Addr, len: usize) -> Vec<u8> {
        let mut p = vec![0u8; len.max(20)];
        p[0] = 0x45;
        p[12..16].copy_from_slice(&src.octets());
        p[16..20].copy_from_slice(&dst.octets());
        p
    }

    #[test]
    fn this_devices_internet_goes_to_the_pc_only_while_it_uses_one() {
        let me = v4("10.77.41.12");
        let web = v4("93.184.216.34");
        // Off: only your devices, as the Hearth network always did; the internet never into the tunnel.
        assert_eq!(route_out(me, v4("10.77.203.88"), me, false, false), Out::Peer);
        assert_eq!(route_out(me, web, me, false, false), Out::Drop);
        // Using a PC: the internet to it, your devices still directly to themselves.
        assert_eq!(route_out(me, web, me, true, false), Out::Exit);
        assert_eq!(route_out(me, v4("192.168.1.20"), me, true, false), Out::Exit);
        assert_eq!(route_out(me, v4("10.77.203.88"), me, true, false), Out::Peer);
        // Never: this device itself, everyone, multicast, loopback.
        for d in ["10.77.41.12", "255.255.255.255", "224.0.0.251", "127.0.0.1", "0.0.0.0"] {
            assert_eq!(route_out(me, v4(d), me, true, false), Out::Drop, "{d}");
        }
        // Something that isn't from this device's own address: never sent anywhere (unless it's an answer, below).
        assert_eq!(route_out(v4("10.77.9.9"), web, me, true, true), Out::Drop);
    }

    #[test]
    fn the_pc_at_home_sends_the_internets_answers_back_only_while_it_offers() {
        let me = v4("10.77.203.88");
        let laptop = v4("10.77.41.12");
        let web = v4("93.184.216.34");
        assert_eq!(route_out(web, laptop, me, false, true), Out::Peer);
        assert_eq!(route_out(web, laptop, me, false, false), Out::Drop, "not offering: nothing from outside goes to your devices");
        // Never from one of your devices to another through here, never to itself, never from loopback.
        assert_eq!(route_out(v4("10.77.9.9"), laptop, me, false, true), Out::Drop);
        assert_eq!(route_out(web, me, me, false, true), Out::Drop);
        assert_eq!(route_out(v4("127.0.0.1"), laptop, me, false, true), Out::Drop);
    }

    #[test]
    fn what_comes_in_from_one_of_your_devices() {
        let me = v4("10.77.41.12");
        let pc = v4("10.77.203.88");
        let web = v4("93.184.216.34");
        // As always: its address to this one's.
        assert!(may_come_in(&packet(pc, me, 84), pc, me, false, false));
        // The internet's answers through the PC carrying this device's internet, only while it does.
        assert!(may_come_in(&packet(web, me, 84), pc, me, true, false));
        assert!(!may_come_in(&packet(web, me, 84), pc, me, false, false));
        assert!(!may_come_in(&packet(v4("10.77.9.9"), me, 84), pc, me, true, false), "another of your devices can't be spoken for");
        assert!(!may_come_in(&packet(web, v4("10.77.9.9"), 84), pc, me, true, false), "for a third device: nothing passed on");
        // At the PC at home: a device's packets for the internet, only while this PC carries them.
        let (home, laptop) = (pc, me);
        assert!(may_come_in(&packet(laptop, web, 84), laptop, home, false, true));
        assert!(!may_come_in(&packet(laptop, web, 84), laptop, home, false, false));
        assert!(!may_come_in(&packet(laptop, v4("10.77.9.9"), 84), laptop, home, false, true), "never on to another of your devices");
        assert!(!may_come_in(&packet(v4("10.77.9.9"), web, 84), laptop, home, false, true), "only from that device's own address");
        assert!(!may_come_in(&packet(laptop, v4("255.255.255.255"), 84), laptop, home, false, true));
        assert!(!may_come_in(&packet(laptop, v4("127.0.0.1"), 84), laptop, home, false, true));
        assert!(!may_come_in(&packet(laptop, web, 4000), laptop, home, false, true), "bigger than the device carries");
        assert!(!may_come_in(&[0x60; 60], laptop, home, true, true), "not IPv4");
    }

    #[test]
    fn the_tunnels_own_paths_stay_on_the_real_network() {
        let ips: Vec<IpAddr> = ["203.0.113.7", "10.77.9.9", "127.0.0.1", "0.0.0.0", "198.51.100.20", "203.0.113.7", "2001:db8::7", "::1", "ff02::1", "::ffff:192.0.2.5", "224.0.0.1"]
            .iter().map(|s| s.parse().unwrap()).collect();
        let k = keep_list(ips);
        let want: Vec<IpAddr> = ["192.0.2.5", "198.51.100.20", "203.0.113.7", "2001:db8::7"].iter().map(|s| s.parse().unwrap()).collect();
        assert_eq!(k, want, "the relay and the PC once each; never Hearth's own, loopback, everyone or multicast; v4-in-v6 as v4");
        // At most 32 (the helper's own limit).
        let many: Vec<IpAddr> = (1..=60u8).map(|i| IpAddr::V4(Ipv4Addr::new(203, 0, 113, i))).collect();
        assert_eq!(keep_list(many).len(), 32);
        assert!(keep_list(Vec::new()).is_empty());
    }

    #[test]
    fn a_relays_address_gives_its_host() {
        assert_eq!(relay_host("https://use1-1.relay.n0.iroh.iroh.link./"), Some(("use1-1.relay.n0.iroh.iroh.link.".into(), 443)));
        assert_eq!(relay_host("https://relay.example.com:8443/path?x"), Some(("relay.example.com".into(), 8443)));
        assert_eq!(relay_host("http://10.78.0.1:3340"), Some(("10.78.0.1".into(), 3340)));
        assert_eq!(relay_host("https://[2001:db8::1]:444/"), Some(("2001:db8::1".into(), 444)));
        assert_eq!(relay_host("https://[2001:db8::1]/"), Some(("2001:db8::1".into(), 443)));
        for bad in ["relay.example.com", "ftp://x", "https://", "https://user@host/", "https://h:port/"] {
            assert_eq!(relay_host(bad), None, "{bad}");
        }
    }

    #[test]
    fn the_fail_safe_puts_the_devices_own_routes_back_by_itself() {
        let t = 1_000_000u64;
        // Picked, the PC answered just now that it offers: move it.
        assert_eq!(watch(t, false, t - 1000, Some(true), true, "Home PC"), Watch::Apply);
        // Not answered yet, or answered "no": nothing moved.
        assert_eq!(watch(t, false, 0, None, true, "Home PC"), Watch::Keep);
        assert_eq!(watch(t, false, t - 1000, Some(false), true, "Home PC"), Watch::Keep);
        // Answering: kept.
        assert_eq!(watch(t, true, t - 4000, Some(true), true, "Home PC"), Watch::Keep);
        assert_eq!(watch(t, true, t - FAILSAFE_MS, Some(true), true, "Home PC"), Watch::Keep);
        // Silent for longer than the fail-safe: back, and it says why.
        assert_eq!(watch(t, true, t - FAILSAFE_MS - 1, Some(true), true, "Home PC"), Watch::Restore("Home PC stopped answering".into()));
        // It stopped sharing: back at once.
        assert_eq!(watch(t, true, t - 1000, Some(false), true, "Home PC"), Watch::Restore("Home PC stopped sharing its internet".into()));
        // The Hearth network stopped here (the tunnel is gone): back at once, whatever the PC last said.
        assert_eq!(watch(t, true, t - 1000, Some(true), false, "Home PC"), Watch::Restore("the Hearth network stopped on this device".into()));
        assert_eq!(watch(t, false, t - 1000, Some(true), false, "Home PC"), Watch::Keep, "never moved while the network is off");
        // And it goes back by itself once the PC answers again (the choice stays the person's).
        assert_eq!(watch(t + 60_000, false, t + 59_000, Some(true), true, "Home PC"), Watch::Apply);
        // A clock that went backwards never counts as fresh forever: an answer "from the future" is fresh only as
        // a zero gap.
        assert_eq!(watch(t, true, t + 5000, Some(true), true, "Home PC"), Watch::Keep);
    }

    #[test]
    fn leftover_routes_from_before_are_found() {
        let clean = "0:\tfrom all lookup local\n5210:\tfrom all fwmark 0x80000/0xff0000 lookup main\n5270:\tfrom all lookup 52\n32766:\tfrom all lookup main\n32767:\tfrom all lookup default\n";
        assert!(!leftovers(clean));
        assert!(!routes_live(clean));
        let left = format!("{clean}7700:\tfrom all to 203.0.113.7 lookup main\n7740:\tfrom all lookup main suppress_prefixlength 0\n7750:\tfrom all lookup 7710\n");
        assert!(leftovers(&left));
        assert!(routes_live(&left));
        // Only the keep rules left (the traffic itself not moved): still leftovers to clean, not "live".
        let partial = "7700:\tfrom all to 203.0.113.7 lookup main\n32766:\tfrom all lookup main\n";
        assert!(leftovers(partial) && !routes_live(partial));
        assert!(!leftovers("7800:\tfrom all lookup 9\n77:\tfrom all lookup 9\n"));
    }

    fn question(name: &str) -> Vec<u8> {
        let mut q = vec![0x12, 0x34, 0x01, 0x00, 0, 1, 0, 0, 0, 0, 0, 0];
        for l in name.split('.') {
            q.push(l.len() as u8);
            q.extend_from_slice(l.as_bytes());
        }
        q.push(0);
        q.extend_from_slice(&[0, 1, 0, 1]);
        q
    }

    #[test]
    fn hearth_names_are_answered_here_and_the_rest_passed_on() {
        assert_eq!(asks_hearth(&question("laptop.hearth")), Some(true));
        assert_eq!(asks_hearth(&question("Laptop.HEARTH")), Some(true));
        assert_eq!(asks_hearth(&question("example.com")), Some(false));
        assert_eq!(asks_hearth(&question("hearth.example.com")), Some(false));
        let mut answer = question("example.com");
        answer[2] |= 0x80;
        assert_eq!(asks_hearth(&answer), None, "an answer is never passed on");
        let q = question("example.com");
        assert_eq!(asks_hearth(&q[..q.len() - 3]), None, "cut short");
        assert_eq!(asks_hearth(&[]), None);
    }

    #[test]
    fn this_pcs_own_dns_is_found() {
        assert_eq!(upstream_of("# resolv\nnameserver 127.0.0.53\noptions edns0\n"), Some("127.0.0.53:53".parse().unwrap()));
        assert_eq!(upstream_of("nameserver 10.77.3.3\nnameserver 192.168.1.1\n"), Some("192.168.1.1:53".parse().unwrap()), "never one of Hearth's own");
        assert_eq!(upstream_of("nameserver fe80::1%wlan0\n"), Some("[fe80::1]:53".parse().unwrap()));
        assert_eq!(upstream_of("search lan\n"), None);
    }

    #[test]
    fn the_helper_and_its_rule_are_put_in_place_and_taken_away() {
        use std::io::Write;
        let t = tempfile::tempdir().unwrap();
        let helper = t.path().join("var/net/hearth-net-exit");
        let rule = t.path().join("etc/rules.d/49-hearth-net-exit.rules");
        let (h, r) = (helper.to_str().unwrap(), rule.to_str().unwrap());
        // SAFETY: getuid has no arguments and can't fail.
        let me = unsafe { libc::getuid() };
        assert_eq!(crate::net::file_state(h, me, HELPER_PY), "needed");
        let bash = |s: &str| {
            let mut c = std::process::Command::new("bash").arg("-s").stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::null()).spawn().unwrap();
            c.stdin.take().unwrap().write_all(s.as_bytes()).unwrap();
            c.wait().unwrap().success()
        };
        assert!(bash(&installer(h, r)));
        assert_eq!(std::fs::read_to_string(&helper).unwrap(), HELPER_PY);
        assert_eq!(crate::net::file_state(h, me, HELPER_PY), "ready");
        let text = std::fs::read_to_string(&rule).unwrap();
        assert!(text.contains(&format!("action.lookup(\"program\") == \"{h}\"")) && text.contains("subject.local && subject.active"));
        assert_eq!(text.matches("polkit.Result.YES").count(), 1);
        // Another text there (an older Hearth Link's): "old", never run.
        std::fs::write(&helper, "#!/usr/bin/python3\nprint('x')\n").unwrap();
        assert_eq!(crate::net::file_state(h, me, HELPER_PY), "old");
        assert!(bash(&remover(h, r)));
        assert!(!helper.exists() && !rule.exists());
        // The helper is the one in this folder, and installed under its own name beside hearth-net-setup.
        assert!(HELPER_PY.starts_with("#!/usr/bin/python3\n"));
        assert_eq!(std::path::Path::new(HELPER).parent(), std::path::Path::new(crate::net::HELPER).parent());
    }

    #[test]
    fn the_helpers_numbers_are_the_ones_used_here() {
        // The priorities and table the helper uses are the ones leftovers() and routes_live() look for.
        assert!(HELPER_PY.contains("PRIO_KEEP, PRIO_MAIN, PRIO_EXIT = 7700, 7740, 7750"));
        assert!(HELPER_PY.contains("TABLE = '7710'"));
        assert!(HELPER_PY.contains("PRIOS = range(7700, 7800)"));
        assert_eq!(PRIO_EXIT, 7750);
        assert!(HELPER_PY.contains(&format!("STATE_DIR = os.environ.get('HEARTH_NET_EXIT_STATE', '{}')", std::path::Path::new(MARK).parent().unwrap().display())));
        assert!(MARK.ends_with("/exit-offer.json") && HELPER_PY.contains("'exit-offer.json'"));
    }
}
