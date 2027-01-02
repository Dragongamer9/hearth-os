//! The Hearth network (the owner, Dec 5, 2026: "we have had nothing but problems with Tailscale is there a way we can
//! make our own version and intigrate it into Hearth Link?", then "do it"): every one of your own Hearth devices has
//! a private address that works from any of your other devices, at home or away, carried over Hearth Link's own
//! connections (iroh: QUIC, each device's key pinned at pairing, direct or hole punched, the relay when nothing else
//! works). File shares, remote desktop and any other program then work between your PCs with no Tailscale.
//!
//! - **Addresses**: 10.77.x.y, worked out from each device's Hearth Link id (`addr_of_id`), so a device's address
//!   never changes and nothing has to hand them out.
//! - **The device**: a virtual network device (TUN, `hearth0`) made for you by root once per start
//!   (hearth-net-setup: three `ip` commands, nothing left running as root). Hearth Link, as you, opens it and moves
//!   its packets: one that leaves for another of your devices goes to that device in a QUIC datagram (its own
//!   protocol, ALPN `hearth/link-net/1`), and one that arrives is written back to it.
//! - **Who is on it**: your own devices only (Mine). A connection for it from anything else is closed at once, and a
//!   packet is only taken when it is from that device's own address to this device's own address: nothing else gets
//!   in through it, and nothing is passed on to a third device.
//! - **Off until you turn it on** (config.json `network`, false unless turned on; `net.set`). Only the 10.77.0.0/16
//!   range is ever routed here: your internet traffic, your home network and DNS are never touched. The PC never
//!   needs it to start or sign in: if the device isn't there, Hearth Link says so and carries on.
//! - **Small packets**: the device's size limit is 1,100 bytes so each packet fits one datagram on any path.
//!
//! - **Setting it up, once** (`setup`): the device needs root, and Hearth Link is a Store app in your home folder,
//!   which root must never run. So the first time, with an administrator's password (asked once, by `net.setup`),
//!   two small files are put in place, owned by root: hearth-net-setup itself in /var/lib/hearth/net, and a rule
//!   (/etc/polkit-1/rules.d/49-hearth-net.rules) that lets the person signed in at the PC run exactly that file
//!   without being asked again. Both are outside the Hearth OS image, so updates keep them. From then on Hearth Link
//!   has the device made at each start by itself. `net.setup.remove` takes both away again (the password once more).
//!   What `net.status` says about it ("setup": ready / needed / old) is looked up each time, never remembered.
//!
//! - **Names** (`.hearth`): every device of yours also has a name, its own name in small letters with dashes and
//!   `.hearth` after it ("Chris's Hearth" is chris-s-hearth.hearth). While the network runs, Hearth Link answers
//!   those names on this PC's own Hearth address (UDP port 5354), and hearth-net-setup tells systemd-resolved to ask
//!   there for names ending in .hearth and nothing else. Two devices with the same name: the second (by id) gets -2.
//!
//! - **Checking it** (`net.check`): each of your devices is asked (over Hearth Link's own connection, so a device
//!   with the network off still answers): whether it answers, how fast, direct or through a relay, whether its
//!   network runs, and what it offers over it (its Hearth Storage, Remote play & desktop, its home server's
//!   folders). `net.status` also says, for each device the network is connected to, direct or relay.
//!
//! - **On by itself** (Config::network_auto; the owner, Dec 11: "all need to just auto connect"): once it's set up on
//!   a device it starts there by itself at every start (no switch to find); where it isn't set up yet and your own
//!   devices are paired, a notification asks once (a week later at the earliest) to set it up with the admin password
//!   one time. A device that had it set up and turned off keeps it off; turning it off always wins.
//! - **Wake from away** (`net.wake {peer, wait?}`): the wake-up goes out here and through every other device of yours
//!   that answers (`net.wake.help`, on its own network), so one at home wakes the PC asleep there. Each device's
//!   network cards are learned while it's on (net.info, kept in wake.json).
//!
//! From the UI: net.status, net.set {on}, net.auto {on}, net.wake, net.setup, net.setup.script, net.setup.remove, net.check.
//! Settings runs the one-time setup itself (it is in your session, so the password box can show): `net.setup.script`
//! gives it the script and the command to give it to.

use crate::node::Node;
use bytes::Bytes;
use iroh::endpoint::{Connection, VarInt};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::io::{Read, Write};
use std::net::Ipv4Addr;
use std::os::fd::AsRawFd;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

/// The network's own QUIC protocol (answered only for your own devices, and only while it's on: node.rs on_conn).
pub const ALPN: &[u8] = b"hearth/link-net/1";
/// The biggest packet the device carries (hearth-net-setup gives the device the same limit).
pub const MTU: usize = 1100;

/// Where root's copy of hearth-net-setup lives (outside the image, so Hearth OS updates keep it).
pub const HELPER: &str = "/var/lib/hearth/net/hearth-net-setup";
/// The rule that lets the person at the PC run it without a password.
pub const RULE: &str = "/etc/polkit-1/rules.d/49-hearth-net.rules";
/// hearth-net-setup, as it's installed (the same text as hosts/hearth-link/system/hearth-net-setup).
pub const SETUP_SH: &str = include_str!("../system/hearth-net-setup");
const END: &str = "HEARTH_NET_END_OF_FILE";

/// The polkit rule for `helper`: only that file, only from a local active session, only for administrators (wheel
/// or sudo), like Hearth's other helpers (49-hearth-link.rules). The helper itself only works for the account that
/// asked ($PKEXEC_UID) and only with one of Hearth's own addresses.
pub fn rule_text(helper: &str) -> String {
    format!(
        "// Hearth: the Hearth network (Hearth Link) has its device (hearth0) made at each start without a password\n\
         // prompt, which a handheld couldn't answer. Put here by Settings > Hearth network > Set up; taken away by\n\
         // Remove there. Only that helper, only from a local active session, only for administrators.\n\
         polkit.addRule(function (action, subject) {{\n\
         \x20   if (action.id == \"org.freedesktop.policykit.exec\" &&\n\
         \x20       action.lookup(\"program\") == \"{helper}\" &&\n\
         \x20       subject.local && subject.active && (subject.isInGroup(\"wheel\") || subject.isInGroup(\"sudo\"))) {{\n\
         \x20       return polkit.Result.YES;\n\
         \x20   }}\n\
         }});\n"
    )
}

/// The script root runs once (bash, on its standard input) to put the helper and its rule in place: each written
/// beside its place and swapped in, owned by root, writable by no one else. Nothing is started and nothing that the
/// PC needs to start is touched.
pub fn installer(helper: &str, rule: &str) -> String {
    let dir = |p: &str| std::path::Path::new(p).parent().map(|d| d.to_string_lossy().to_string()).unwrap_or_else(|| "/".into());
    let (hd, rd) = (dir(helper), dir(rule));
    format!(
        "set -eu\numask 022\n\
         mkdir -p '{hd}' '{rd}'\n\
         if [ \"$(id -u)\" = 0 ]; then chown 0:0 '{hd}'; chmod 755 '{hd}'; fi\n\
         cat > '{helper}.new' <<'{END}'\n{SETUP_SH}{END}\n\
         chmod 755 '{helper}.new'\n\
         cat > '{rule}.new' <<'{END}'\n{rule_text}{END}\n\
         chmod 644 '{rule}.new'\n\
         if [ \"$(id -u)\" = 0 ]; then chown 0:0 '{helper}.new' '{rule}.new'; fi\n\
         mv -f '{helper}.new' '{helper}'\n\
         mv -f '{rule}.new' '{rule}'\n\
         sync -f '{helper}' 2>/dev/null || true\n\
         echo hearth-net: set up\n",
        rule_text = rule_text(helper)
    )
}

/// The script that takes it all away again: the device, the helper and the rule.
pub fn remover(helper: &str, rule: &str, dev: &str) -> String {
    format!("set -u\nip link del '{dev}' 2>/dev/null || true\nrm -f '{helper}' '{helper}.new' '{rule}' '{rule}.new'\nrmdir \"$(dirname '{helper}')\" 2>/dev/null || true\necho hearth-net: removed\n")
}

/// Whether root's helper is in place, looked up now: "ready" (there, the same text as this Hearth Link's, owned by
/// `owner` (root) and writable by no one else, in a folder that's the same), "old" (there but another version or not
/// safely owned: set up again) or "needed" (not there).
pub fn setup_state(helper: &str, owner: u32) -> &'static str {
    file_state(helper, owner, SETUP_SH)
}

/// Whether root's copy of a helper whose text should be `text` is in place: "ready", "old" or "needed" (as
/// `setup_state`; exit.rs's hearth-net-exit is looked up the same way).
pub fn file_state(helper: &str, owner: u32, text: &str) -> &'static str {
    use std::os::unix::fs::MetadataExt;
    let p = std::path::Path::new(helper);
    let Ok(m) = std::fs::symlink_metadata(p) else { return "needed" };
    let safe = |m: &std::fs::Metadata| m.uid() == owner && m.mode() & 0o022 == 0;
    let folder = p.parent().and_then(|d| std::fs::symlink_metadata(d).ok()).map(|d| d.is_dir() && safe(&d)).unwrap_or(false);
    if m.is_file() && safe(&m) && folder && std::fs::read_to_string(p).map(|t| t == text).unwrap_or(false) { "ready" } else { "old" }
}

/// Runs `program args` and waits at most `secs` (then it's stopped): its last line, or why it didn't work.
pub(crate) fn run_wait(program: &str, args: &[&str], input: Option<&str>, secs: u64) -> Result<String, String> {
    use std::process::Stdio;
    let mut c = std::process::Command::new(program).args(args)
        .stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() }).stdout(Stdio::piped()).stderr(Stdio::piped())
        .spawn().map_err(|e| format!("{program} couldn't start ({e})"))?;
    if let (Some(mut i), Some(t)) = (c.stdin.take(), input) {
        let t = t.to_string();
        std::thread::spawn(move || { let _ = i.write_all(t.as_bytes()); });
    }
    let end = std::time::Instant::now() + Duration::from_secs(secs);
    loop {
        match c.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if std::time::Instant::now() >= end => {
                let _ = c.kill();
                let _ = c.wait();
                return Err("it took too long and was stopped".into());
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(100)),
            Err(e) => return Err(e.to_string()),
        }
    }
    let o = c.wait_with_output().map_err(|e| e.to_string())?;
    let last = |b: &[u8]| String::from_utf8_lossy(b).lines().last().unwrap_or("").trim().to_string();
    if o.status.success() {
        Ok(last(&o.stdout))
    } else {
        // pkexec: 126 = not allowed or the password box was closed, 127 = no way to ask.
        Err(match o.status.code() {
            Some(126) => "the administrator's password wasn't given".into(),
            Some(127) if last(&o.stderr).is_empty() => "there was no way to ask for the administrator's password here".into(),
            _ => { let e = last(&o.stderr); if e.is_empty() { "it didn't work".into() } else { ["hearth-net-setup: ", "hearth-net-exit: ", "brackhorn-net-setup: ", "brackhorn-net-exit: "].iter().fold(e, |e, n| e.replace(n, "")) } }
        })
    }
}

/// The connection goes through a relay (no direct path picked).
fn relayed(conn: &Connection) -> bool {
    !conn.paths().iter().any(|p| p.is_selected() && matches!(p.remote_addr(), iroh::TransportAddr::Ip(_)))
}

/// What this PC offers your other devices over the network, looked up now: its Hearth Storage (files), Remote play &
/// desktop, and its home server's shared folders. null where it can't tell.
fn offers(storage_on: bool) -> Value {
    let remote = crate::family::run_timed(&crate::family::remote_helper(), &["status"], 12).ok().and_then(|v| v["on"].as_bool());
    let home = match std::fs::read_to_string("/etc/hearth/home-server.json") {
        Ok(t) => serde_json::from_str::<Value>(&t).ok().map(|v| v["shares"].as_array().map(|l| !l.is_empty()).unwrap_or(false)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(false),
        Err(_) => None,
    };
    json!({"files": storage_on, "remote": remote, "homeServer": home})
}

/// Another network on this PC that already uses 10.77 (a VPN, the home router's range), from `ip -4 -o addr show`'s
/// lines ("3: wlan0    inet 10.77.1.5/24 …"): its device's name. The Hearth network's own device doesn't count.
pub fn clash_in(ip_out: &str, dev: &str) -> Option<String> {
    ip_out.lines().find_map(|l| {
        let mut w = l.split_whitespace();
        let name = w.nth(1)?;
        let addr = w.skip_while(|x| *x != "inet").nth(1)?;
        (name != dev && addr.starts_with("10.77.")).then(|| name.to_string())
    })
}

/// Looked up now (None too when `ip` can't be asked: then nothing is claimed).
fn clash(dev: &str) -> Option<String> {
    let o = std::process::Command::new("ip").args(["-4", "-o", "addr", "show"]).stderr(std::process::Stdio::null()).output().ok()?;
    clash_in(&String::from_utf8_lossy(&o.stdout), dev)
}

/// The device is there and this account's own.
fn device_mine(dev: &str) -> bool {
    // SAFETY: getuid has no arguments and can't fail.
    let me = unsafe { libc::getuid() };
    std::fs::read_to_string(std::path::Path::new("/sys/class/net").join(dev).join("owner")).ok().and_then(|o| o.trim().parse::<i64>().ok()).map(|o| o == me as i64).unwrap_or(false)
}

/// The port the .hearth names are answered on (hearth-net-setup points systemd-resolved at it).
pub const DNS_PORT: u16 = 5354;

/// A device's name as the first part of its .hearth name: small letters, digits and dashes, 40 at most ("pc" when
/// nothing is left).
pub fn slug(name: &str) -> String {
    let mut s = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            s.push(c.to_ascii_lowercase());
        } else if !s.is_empty() && !s.ends_with('-') {
            s.push('-');
        }
    }
    let s: String = s.trim_end_matches('-').chars().take(40).collect();
    let s = s.trim_end_matches('-').to_string();
    if s.is_empty() { "pc".into() } else { s }
}

/// Every device's .hearth name (without ".hearth") from (id, name): the same on each of your devices, since it only
/// depends on ids and names. The same name twice: in id order, the later ones get -2, -3.
pub fn host_names(devices: &[(String, String)]) -> Vec<(String, String)> {
    let mut d: Vec<&(String, String)> = devices.iter().collect();
    d.sort_by(|a, b| a.0.cmp(&b.0));
    let mut used: HashSet<String> = HashSet::new();
    let mut out = Vec::new();
    for (id, name) in d {
        let base = slug(name);
        let mut host = base.clone();
        let mut n = 2;
        while !used.insert(host.clone()) {
            host = format!("{base}-{n}");
            n += 1;
        }
        out.push((id.clone(), host));
    }
    out
}

/// The answer to one DNS question about a .hearth name, or None for something that isn't a plain question (never
/// answered). `find` gives the address of a name (without ".hearth", small letters). A name of yours: its address
/// for an address question (A), nothing for other kinds; a name nobody has: "no such name".
pub fn dns_answer(q: &[u8], find: &dyn Fn(&str) -> Option<Ipv4Addr>) -> Option<Vec<u8>> {
    // Header (12 bytes): a question (not an answer), a standard query, exactly one question.
    if q.len() < 17 || q.len() > 512 || q[2] & 0x80 != 0 || (q[2] >> 3) & 0x0f != 0 || u16::from_be_bytes([q[4], q[5]]) != 1 {
        return None;
    }
    let mut i = 12;
    let mut labels: Vec<String> = Vec::new();
    loop {
        let len = *q.get(i)? as usize;
        i += 1;
        if len == 0 {
            break;
        }
        // (No compressed names in a question.)
        if len > 63 || labels.len() >= 8 {
            return None;
        }
        labels.push(String::from_utf8_lossy(q.get(i..i + len)?).to_ascii_lowercase());
        i += len;
    }
    let qtype = u16::from_be_bytes([*q.get(i)?, *q.get(i + 1)?]);
    let qclass = u16::from_be_bytes([*q.get(i + 2)?, *q.get(i + 3)?]);
    let end = i + 4;
    let addr = if labels.len() == 2 && labels[1] == "hearth" && qclass == 1 { find(&labels[0]) } else { None };
    let mut r = Vec::with_capacity(end + 16);
    r.extend_from_slice(&q[..2]);
    // An answer, authoritative, recursion as asked; "no such name" (3) when it's nobody's.
    r.push(0x84 | (q[2] & 0x01));
    r.push(if addr.is_some() { 0 } else { 3 });
    let answers: u16 = if addr.is_some() && qtype == 1 { 1 } else { 0 };
    r.extend_from_slice(&[0, 1]);
    r.extend_from_slice(&answers.to_be_bytes());
    r.extend_from_slice(&[0, 0, 0, 0]);
    r.extend_from_slice(&q[12..end]);
    if let (Some(a), 1) = (addr, answers) {
        // The name again (a pointer to the question), A, IN, 30 seconds, 4 bytes.
        r.extend_from_slice(&[0xc0, 12, 0, 1, 0, 1, 0, 0, 0, 30, 0, 4]);
        r.extend_from_slice(&a.octets());
    }
    Some(r)
}

/// The device's name ($HEARTH_NET_DEVICE for tests).
pub fn device() -> String {
    std::env::var("HEARTH_NET_DEVICE").ok().filter(|d| !d.is_empty() && d.len() <= 15 && d.chars().all(|c| c.is_ascii_alphanumeric())).unwrap_or_else(|| "hearth0".into())
}

/// A device's address on the Hearth network, from its Hearth Link id: 10.77.x.y (y is never 0 or 255).
pub fn addr_of_id(id: &str) -> Ipv4Addr {
    let h = blake3::hash(format!("hearth-net:{id}").as_bytes());
    let b = h.as_bytes();
    Ipv4Addr::new(10, 77, b[0], 1 + b[1] % 254)
}

/// An IPv4 packet's sender and receiver (None: not IPv4, or cut short).
pub fn ends(p: &[u8]) -> Option<(Ipv4Addr, Ipv4Addr)> {
    if p.len() < 20 || p[0] >> 4 != 4 {
        return None;
    }
    Some((Ipv4Addr::new(p[12], p[13], p[14], p[15]), Ipv4Addr::new(p[16], p[17], p[18], p[19])))
}

/// A packet from `theirs` may come in: only from that device's own address, only to this device's own address.
pub fn may_come_in(p: &[u8], theirs: Ipv4Addr, me: Ipv4Addr) -> bool {
    p.len() <= MTU + 100 && ends(p) == Some((theirs, me))
}

/// net_boot's loop runs once at a time.
static NET_BOOTING: AtomicBool = AtomicBool::new(false);

/// What "on by itself" starts as on a device that never chose (Config::network_auto None): off only where the network
/// was set up and is off (the person turned it off), on everywhere else.
pub fn auto_default(network_on: bool, setup: &str) -> bool {
    network_on || setup != "ready"
}

/// The setup question again after a week at the earliest (`last` and `now` in milliseconds).
pub fn ask_due(last_ms: u64, now_ms: u64) -> bool {
    now_ms.saturating_sub(last_ms) >= 7 * 24 * 3600 * 1000
}

struct Net {
    stop: AtomicBool,
    to_tun: std::sync::mpsc::Sender<Vec<u8>>,
    conns: Mutex<HashMap<String, Connection>>,
    dialing: Mutex<HashSet<String>>,
    sent: AtomicU64,
    got: AtomicU64,
    /// The .hearth names are being answered.
    names: AtomicBool,
}

fn slot() -> &'static Mutex<Option<Arc<Net>>> {
    static S: OnceLock<Mutex<Option<Arc<Net>>>> = OnceLock::new();
    S.get_or_init(|| Mutex::new(None))
}

fn running() -> Option<Arc<Net>> {
    crate::lock(slot()).clone()
}

/// The network runs on this device now.
pub fn is_running() -> bool {
    running().is_some()
}

/// The network's open connection to one of your devices (exit.rs: its paths stay on the real network).
pub(crate) fn conn_of(id: &str) -> Option<Connection> {
    running().and_then(|n| crate::lock(&n.conns).get(id).filter(|c| c.close_reason().is_none()).cloned())
}

/// Opens the network's device (made by root for this user): whole IP packets, no extra header.
fn open_tun(name: &str) -> std::io::Result<std::fs::File> {
    #[repr(C)]
    struct IfReq {
        name: [u8; 16],
        flags: libc::c_short,
        pad: [u8; 22],
    }
    const TUNSETIFF: libc::c_ulong = 0x4004_54ca;
    let f = std::fs::OpenOptions::new().read(true).write(true).open("/dev/net/tun")?;
    let mut r = IfReq { name: [0; 16], flags: (libc::IFF_TUN | libc::IFF_NO_PI) as libc::c_short, pad: [0; 22] };
    let n = name.as_bytes();
    let len = n.len().min(15);
    r.name[..len].copy_from_slice(&n[..len]);
    // SAFETY: TUNSETIFF reads and writes one ifreq (40 bytes), which `r` is.
    if unsafe { libc::ioctl(f.as_raw_fd(), TUNSETIFF as _, &mut r as *mut IfReq) } < 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(f)
}

/// The device's packets, one at a time, handed to Hearth Link's own threads. Waits in poll (no CPU while nothing
/// moves) and looks twice a second whether the network was turned off.
fn read_loop(mut f: std::fs::File, net: Arc<Net>, tx: tokio::sync::mpsc::Sender<Vec<u8>>) {
    let fd = f.as_raw_fd();
    let mut buf = vec![0u8; 2048];
    while !net.stop.load(Ordering::Relaxed) {
        let mut p = libc::pollfd { fd, events: libc::POLLIN, revents: 0 };
        // SAFETY: one pollfd, which `p` is.
        let r = unsafe { libc::poll(&mut p, 1, 500) };
        if r < 0 {
            std::thread::sleep(Duration::from_millis(100));
            continue;
        }
        if r == 0 {
            continue;
        }
        if p.revents & (libc::POLLERR | libc::POLLHUP | libc::POLLNVAL) != 0 {
            break;
        }
        match f.read(&mut buf) {
            // (Full: dropped, as any network drops a packet it has no room for.)
            Ok(n) if n > 0 => {
                let _ = tx.try_send(buf[..n].to_vec());
            }
            Ok(_) => {}
            Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::Interrupted) => {}
            Err(_) => break,
        }
    }
}

impl Node {
    /// This device's own address on the Hearth network.
    pub fn net_addr(&self) -> Ipv4Addr {
        addr_of_id(&self.me)
    }

    /// Starts moving packets (the device must be there: hearth-net-setup). Nothing happens when it already runs.
    pub fn net_start(self: &Arc<Self>) -> Result<(), String> {
        if running().is_some() {
            return Ok(());
        }
        let dev = device();
        // The device is made by root for you (hearth-net-setup), never here: without it, it says so and nothing starts.
        if !std::path::Path::new("/sys/class/net").join(&dev).exists() {
            return Err(format!("The Hearth network isn't set up on this PC yet (its device, {dev}, isn't there)"));
        }
        let tun = open_tun(&dev).map_err(|e| format!("The Hearth network isn't set up on this PC yet ({dev}: {e})"))?;
        let mut tun_w = tun.try_clone().map_err(|e| e.to_string())?;
        let (to_tun, from_peers) = std::sync::mpsc::channel::<Vec<u8>>();
        let (tx, mut rx) = tokio::sync::mpsc::channel::<Vec<u8>>(1024);
        let net = Arc::new(Net { stop: AtomicBool::new(false), to_tun, conns: Mutex::new(HashMap::new()), dialing: Mutex::new(HashSet::new()), sent: AtomicU64::new(0), got: AtomicU64::new(0), names: AtomicBool::new(false) });
        let n2 = net.clone();
        std::thread::Builder::new().name("hearth-net-read".into()).spawn(move || read_loop(tun, n2, tx)).map_err(|e| e.to_string())?;
        // Ends by itself once the network is off and its last connection has closed (nothing sends to it any more).
        std::thread::Builder::new().name("hearth-net-write".into()).spawn(move || { for p in from_peers { let _ = tun_w.write(&p); } }).map_err(|e| e.to_string())?;
        *crate::lock(slot()) = Some(net.clone());
        self.net_names_serve(net.clone());
        let node = self.clone();
        tokio::spawn(async move {
            while let Some(p) = rx.recv().await {
                node.net_out(&net, p);
            }
        });
        eprintln!("hearth-link: network: on, this device is {} ({dev})", self.net_addr());
        Ok(())
    }

    /// Your devices' .hearth names (id, name without ".hearth"), this one included.
    pub fn net_hosts(&self) -> Vec<(String, String)> {
        let mut list: Vec<(String, String)> = crate::lock(&self.peers).mine().map(|p| (p.id.clone(), p.name.clone())).collect();
        list.push((self.me.clone(), self.name()));
        host_names(&list)
    }

    /// Answers the .hearth names on this PC's own Hearth address while the network runs (its own thread, asleep
    /// until asked; it ends when the network is turned off). Not being able to listen only means no names.
    fn net_names_serve(self: &Arc<Self>, net: Arc<Net>) {
        let node = self.clone();
        let at = std::net::SocketAddr::from((self.net_addr(), DNS_PORT));
        let _ = std::thread::Builder::new().name("hearth-net-names".into()).spawn(move || {
            // The address can be a moment behind the device: a few tries.
            let mut sock = None;
            for _ in 0..20 {
                if net.stop.load(Ordering::Relaxed) {
                    return;
                }
                match std::net::UdpSocket::bind(at) {
                    Ok(s) => {
                        sock = Some(s);
                        break;
                    }
                    Err(_) => std::thread::sleep(Duration::from_millis(500)),
                }
            }
            let Some(sock) = sock else {
                eprintln!("hearth-link: network: the .hearth names aren't answered ({at} couldn't be listened on)");
                return;
            };
            let _ = sock.set_read_timeout(Some(Duration::from_secs(2)));
            net.names.store(true, Ordering::Relaxed);
            let mut buf = [0u8; 600];
            while !net.stop.load(Ordering::Relaxed) {
                let Ok((n, from)) = sock.recv_from(&mut buf) else { continue };
                // While this PC carries your devices' internet ("Use my home internet", exit.rs), a name that
                // isn't .hearth, asked by one of your own devices (never this one), goes on to this PC's own DNS.
                if crate::exit::asks_hearth(&buf[..n]) == Some(false) && crate::exit::offering() {
                    let theirs = match from.ip() { std::net::IpAddr::V4(a) => Some(a), _ => None };
                    let mine = theirs.map(|a| a != node.net_addr() && crate::lock(&node.peers).mine().any(|p| addr_of_id(&p.id) == a)).unwrap_or(false);
                    if mine {
                        crate::exit::forward_dns(&sock, buf[..n].to_vec(), from);
                    }
                    continue;
                }
                let hosts = node.net_hosts();
                let find = |name: &str| hosts.iter().find(|(_, h)| h == name).map(|(id, _)| addr_of_id(id));
                if let Some(r) = dns_answer(&buf[..n], &find) {
                    let _ = sock.send_to(&r, from);
                }
            }
            net.names.store(false, Ordering::Relaxed);
        });
    }

    /// Stops it: every connection of the network closed, the device left alone.
    pub fn net_stop(&self) {
        if let Some(net) = crate::lock(slot()).take() {
            net.stop.store(true, Ordering::Relaxed);
            for (_, c) in crate::lock(&net.conns).drain() {
                c.close(VarInt::from_u32(0), b"off");
            }
            eprintln!("hearth-link: network: off");
        }
    }

    /// Has root's helper make the device for this account (no password: the rule put in place by `net.setup`).
    /// Nothing is run unless the helper is in place and safely root's; a device that's already this account's is
    /// left as it is.
    pub fn net_device_up(&self) -> Result<(), String> {
        let dev = device();
        if device_mine(&dev) {
            return Ok(());
        }
        match setup_state(HELPER, 0) {
            "ready" => {}
            "old" => return Err("The Hearth network needs setting up again on this PC (its helper is from another version)".into()),
            _ => return Err("The Hearth network isn't set up on this PC yet".into()),
        }
        // SAFETY: getuid has no arguments and can't fail.
        let uid = unsafe { libc::getuid() }.to_string();
        let addr = self.net_addr().to_string();
        run_wait("pkexec", &[HELPER, "up", &uid, &addr], None, 60).map(|_| ()).map_err(|e| format!("The Hearth network's device couldn't be made: {e}"))
    }

    /// net.setup: the administrator's password once, then the helper and its rule are in place and the device is made.
    fn net_setup(&self) -> Result<(), String> {
        run_wait("pkexec", &["/bin/bash", "-s"], Some(&installer(HELPER, RULE)), 180).map_err(|e| format!("Setting up the Hearth network didn't work: {e}"))?;
        if setup_state(HELPER, 0) != "ready" {
            return Err("Setting up the Hearth network didn't work: its helper isn't in place".into());
        }
        self.net_device_up()
    }

    /// Once, the first time this Hearth Link runs with "on by itself" (Config::network_auto None): a PC that already
    /// had the network set up and turned off keeps it off (that was the person's choice, red flag 9); every other
    /// device gets it on by itself. Written once so it never flips later.
    fn net_auto_decide(&self) {
        let mut c = crate::lock(&self.cfg).clone();
        if c.network_auto.is_some() || c.unreadable {
            return;
        }
        c.network_auto = Some(auto_default(c.network, setup_state(HELPER, 0)));
        if c.save(&self.dir).is_ok() {
            *crate::lock(&self.cfg) = c;
        }
    }

    /// At Hearth Link's start, and whenever it's turned on (or on by itself): its device is made (when set up) and it
    /// starts now, or as soon as the device is there. Stops trying when it's turned off. "On by itself" never asks for
    /// a password here: until the network is set up on this PC, it only waits (and asks the person once, below).
    pub fn net_boot(self: &Arc<Self>) {
        self.net_auto_decide();
        let n = self.clone();
        if NET_BOOTING.swap(true, Ordering::SeqCst) {
            return;
        }
        tokio::spawn(async move {
            let mut said = false;
            let mut round = 0u32;
            while crate::lock(&n.cfg).network_wanted() && running().is_none() {
                // The device: asked for now and then every 5 minutes (never a password box: without the rule, the
                // helper isn't there and nothing is run).
                if round % 20 == 0 && std::env::var_os("HEARTH_NET_NO_SETUP").is_none() {
                    let n2 = n.clone();
                    let _ = tokio::task::spawn_blocking(move || n2.net_device_up()).await;
                }
                round += 1;
                match n.net_start() {
                    Ok(()) => {
                        let c = crate::lock(&n.cfg).clone();
                        if !c.network {
                            eprintln!("hearth-link: network: on by itself (it's set up on this device)");
                        }
                    }
                    Err(e) => {
                        if !said {
                            eprintln!("hearth-link: network: {e}; trying again by itself");
                            said = true;
                        }
                        // Not set up yet and on by itself: the person is asked once (a notification), never a password
                        // box out of nowhere.
                        // (Not waited for: the question stays on screen until it's answered.)
                        if round % 4 == 1 {
                            let n2 = n.clone();
                            drop(tokio::task::spawn_blocking(move || n2.net_ask_setup()));
                        }
                    }
                }
                // Set up: every 15 seconds; not set up yet: every minute (nothing to wait for but the person).
                let ready = setup_state(HELPER, 0) == "ready" || device_mine(&device());
                tokio::time::sleep(Duration::from_secs(if ready { 15 } else { 60 })).await;
            }
            NET_BOOTING.store(false, Ordering::SeqCst);
        });
    }

    /// "On by itself" on a device where it isn't set up yet, with your own devices paired: a notification asks once
    /// (again after a week at the earliest) with "Set it up" (the admin password once, then it's on) and "Not now".
    /// Nothing is asked without a screen to ask on, in tests, or when it was turned off.
    fn net_ask_setup(self: &Arc<Self>) {
        let c = crate::lock(&self.cfg).clone();
        if c.network || c.network_auto != Some(true) || setup_state(HELPER, 0) != "needed" || std::env::var_os("HEARTH_NET_NO_SETUP").is_some() {
            return;
        }
        if crate::lock(&self.peers).mine().next().is_none() {
            return;
        }
        let f = self.dir.join("net-asked.json");
        let last = std::fs::read(&f).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).and_then(|v| v["at"].as_u64()).unwrap_or(0);
        if !ask_due(last, crate::now_ms()) {
            return;
        }
        let Some(ns) = crate::moonlight::which("notify-send") else { return };
        if std::env::var_os("WAYLAND_DISPLAY").is_none() && std::env::var_os("DISPLAY").is_none() {
            return;
        }
        let _ = crate::write_atomic(&f, json!({"at": crate::now_ms()}).to_string().as_bytes());
        let out = std::process::Command::new(ns)
            .args(["--wait", "-a", "Hearth", "-A", "setup=Set it up", "-A", "later=Not now", "Your devices can connect by themselves",
                   "Set up the Hearth network on this PC once (it asks for your admin password one time) and your devices, server and AI find each other by name from then on."])
            .stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).output();
        if out.map(|o| String::from_utf8_lossy(&o.stdout).trim() == "setup").unwrap_or(false) {
            match self.net_setup().and_then(|_| self.net_start()) {
                Ok(()) => eprintln!("hearth-link: network: set up and on (asked once)"),
                Err(e) => eprintln!("hearth-link: network: setting it up from the question didn't work: {e}"),
            }
        }
    }

    /// Your devices' network cards, learned while they're on (net.info), so one asleep can be woken from away.
    fn net_wake_file(&self) -> std::path::PathBuf {
        self.dir.join("wake.json")
    }

    pub(crate) fn net_learn_macs(&self, id: &str, info: &Value) {
        let macs: Vec<String> = info["macs"].as_array().into_iter().flatten().filter_map(|m| m.as_str().filter(|m| crate::storage::valid_mac(m)).map(str::to_string)).take(4).collect();
        if macs.is_empty() {
            return;
        }
        let f = self.net_wake_file();
        let mut all: Value = std::fs::read(&f).ok().and_then(|b| serde_json::from_slice(&b).ok()).filter(Value::is_object).unwrap_or_else(|| json!({}));
        if all[id] == json!(macs) {
            return;
        }
        all[id] = json!(macs);
        let _ = crate::write_atomic(&f, all.to_string().as_bytes());
    }

    /// What this device knows of `id`'s network cards: learned on the Hearth network, said by a family member's
    /// device, or Hearth Storage's.
    pub(crate) fn net_macs_of(&self, id: &str) -> Vec<String> {
        let all: Value = std::fs::read(self.net_wake_file()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null);
        let mut macs: Vec<String> = all[id].as_array().into_iter().flatten().filter_map(|m| m.as_str().map(str::to_string)).collect();
        if let Some(p) = crate::lock(&self.peers).get(id) {
            for m in &p.macs {
                if !macs.contains(m) {
                    macs.push(m.clone());
                }
            }
        }
        if macs.is_empty() {
            macs = self.st().servers.get(id).and_then(|v| v["macs"].as_array().cloned()).unwrap_or_default().iter().filter_map(|m| m.as_str().map(str::to_string)).collect();
        }
        macs.retain(|m| crate::storage::valid_mac(m));
        macs.truncate(4);
        macs
    }

    /// Every few minutes, the cards of your devices that are connected (so waking from away works later).
    pub fn net_learn_boot(self: &Arc<Self>) {
        let n = self.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_secs(90)).await;
            loop {
                let ids: Vec<String> = {
                    let conns = n.conns.lock().await;
                    let ps = crate::lock(&n.peers);
                    ps.mine().filter(|p| conns.get(&p.id).map(|c| c.close_reason().is_none()).unwrap_or(false)).map(|p| p.id.clone()).collect()
                };
                for id in ids {
                    if let Ok(Ok(v)) = tokio::time::timeout(Duration::from_secs(6), n.request(&id, &json!({"op": "net.info"}))).await {
                        n.net_learn_macs(&id, &v);
                    }
                }
                tokio::time::sleep(Duration::from_secs(600)).await;
            }
        });
    }

    /// Wake from away (`net.wake {peer, wait?}`): the wake-up is sent here and, by every other device of yours that
    /// answers, on its own network, so a device at home wakes the PC asleep there while you're away. No Tailscale.
    pub(crate) async fn net_wake(self: &Arc<Self>, a: &Value) -> Result<Value, String> {
        let (id, name) = self.mine_by(a["peer"].as_str().unwrap_or("")).ok_or("Only your own devices can be woken from here")?;
        let macs = self.net_macs_of(&id);
        if macs.is_empty() {
            return Err(format!("This device doesn't know how to wake {name} yet: it learns that the next time both are on"));
        }
        let mut sent = crate::storage::wake(&macs);
        let others: Vec<(String, String)> = crate::lock(&self.peers).mine().filter(|p| p.id != id).map(|p| (p.id.clone(), p.name.clone())).collect();
        let asks: Vec<_> = others
            .into_iter()
            .map(|(oid, oname)| {
                let (n, m) = (self.clone(), macs.clone());
                tokio::spawn(async move {
                    match tokio::time::timeout(Duration::from_secs(8), n.request(&oid, &json!({"op": "net.wake.help", "macs": m}))).await {
                        Ok(Ok(v)) => Some((oname, v["sent"].as_u64().unwrap_or(0) as usize)),
                        _ => None,
                    }
                })
            })
            .collect();
        let mut helpers = Vec::new();
        for h in asks {
            if let Ok(Some((who, n))) = h.await {
                sent += n;
                helpers.push(who);
            }
        }
        let mut out = json!({"peer": id, "name": name, "sent": sent, "helpers": helpers, "awake": false});
        if a["wait"] == true {
            let t = std::time::Instant::now();
            while t.elapsed() < Duration::from_secs(90) {
                tokio::time::sleep(Duration::from_secs(5)).await;
                if let Ok(Ok(_)) = tokio::time::timeout(Duration::from_secs(6), self.request(&id, &json!({"op": "ping"}))).await {
                    out["awake"] = json!(true);
                    break;
                }
            }
            if out["awake"] != true {
                return Err(format!("{name} didn't wake up. If it's set to wake from the network (Settings › Home server › Wake from away), try again in a minute"));
            }
        }
        Ok(out)
    }

    /// A packet leaving this device: to the one of your own devices whose address it's for; while this device uses
    /// a PC's internet, anything for the internet to that PC; while this PC carries your devices' internet, the
    /// internet's answers to the device they're for (exit.rs `route_out`). Anything else is dropped: only your devices
    /// are on this network.
    fn net_out(self: &Arc<Self>, net: &Arc<Net>, p: Vec<u8>) {
        let Some((src, dst)) = ends(&p) else { return };
        if p.len() > MTU + 100 {
            return;
        }
        let (using, offering) = crate::exit::modes();
        let id = match crate::exit::route_out(src, dst, self.net_addr(), using.is_some(), offering) {
            crate::exit::Out::Peer => crate::lock(&self.peers).mine().find(|x| addr_of_id(&x.id) == dst).map(|x| x.id.clone()),
            crate::exit::Out::Exit => using.map(|(id, _)| id),
            crate::exit::Out::Drop => None,
        };
        let Some(id) = id else { return };
        let conn = crate::lock(&net.conns).get(&id).filter(|c| c.close_reason().is_none()).cloned();
        match conn {
            Some(c) => {
                if c.send_datagram(Bytes::from(p)).is_ok() {
                    net.sent.fetch_add(1, Ordering::Relaxed);
                }
            }
            // Not connected yet: this packet is dropped while the connection is made (the program sends again, as on
            // any network while a path comes up).
            None => self.net_dial(net, id),
        }
    }

    fn net_dial(self: &Arc<Self>, net: &Arc<Net>, id: String) {
        if !crate::lock(&net.dialing).insert(id.clone()) {
            return;
        }
        let (node, net) = (self.clone(), net.clone());
        tokio::spawn(async move {
            let made: Result<Connection, String> = async {
                let addr = node.addr_of(&id, None)?;
                match tokio::time::timeout(Duration::from_secs(15), node.ep.connect(addr, ALPN)).await {
                    Ok(Ok(c)) => Ok(c),
                    Ok(Err(e)) => Err(e.to_string()),
                    Err(_) => Err("it didn't answer".to_string()),
                }
            }
            .await;
            match made {
                Ok(c) => node.net_serve(net.clone(), c, id.clone()),
                Err(e) => {
                    eprintln!("hearth-link: network: couldn't reach {}: {e}", id.get(..8).unwrap_or(&id));
                    // (Not asked again at once for every packet.)
                    tokio::time::sleep(Duration::from_secs(3)).await;
                }
            }
            crate::lock(&net.dialing).remove(&id);
        });
    }

    /// One of your devices' connection for the network: kept for what this device sends it, and its packets taken.
    fn net_serve(self: &Arc<Self>, net: Arc<Net>, conn: Connection, id: String) {
        if conn.max_datagram_size().is_none() {
            conn.close(VarInt::from_u32(0), b"no datagrams");
            return;
        }
        crate::lock(&net.conns).insert(id.clone(), conn.clone());
        let (me, theirs) = (self.net_addr(), addr_of_id(&id));
        tokio::spawn(async move {
            let mut seen = 0u64;
            while let Ok(d) = conn.read_datagram().await {
                if net.stop.load(Ordering::Relaxed) {
                    break;
                }
                // "Use my home internet" (exit.rs): this device's internet through `id`, or `id`'s through this PC.
                let (using, offering) = crate::exit::modes();
                let carries_mine = using.as_ref().map(|(u, _)| *u == id).unwrap_or(false);
                if may_come_in(&d, theirs, me) || crate::exit::may_come_in(&d, theirs, me, carries_mine, offering) {
                    if offering && ends(&d).map(|(_, dst)| dst != me).unwrap_or(false) {
                        let now = crate::now_ms();
                        if now.saturating_sub(seen) > 5_000 {
                            seen = now;
                            crate::exit::client_seen(&id);
                        }
                    }
                    net.got.fetch_add(1, Ordering::Relaxed);
                    let _ = net.to_tun.send(d.to_vec());
                }
            }
            let mut cs = crate::lock(&net.conns);
            if cs.get(&id).map(|c| c.close_reason().is_some()).unwrap_or(false) {
                cs.remove(&id);
            }
        });
    }

    /// A connection for the network from another device: only one of your own, and only while the network is on here.
    pub(crate) async fn net_in(self: Arc<Self>, conn: Connection) {
        let remote = conn.remote_id().to_string();
        let mine = crate::lock(&self.peers).is_mine(&remote);
        match running() {
            Some(net) if mine => self.net_serve(net, conn, remote),
            _ => conn.close(VarInt::from_u32(403), b"not on the network"),
        }
    }

    /// What one of your own devices may ask about this one's network (net.info): only your own devices.
    pub(crate) async fn net_answer(self: Arc<Self>, peer: &str, op: &str, req: &Value) -> Result<Value, String> {
        if !crate::lock(&self.peers).is_mine(peer) {
            return Err("Only your own devices are on the Hearth network".into());
        }
        if op.starts_with("net.cert.") {
            return self.cert_answer(peer, op, req).await;
        }
        match op {
            "net.exit.hello" => Ok(self.exit_answer(peer, req)),
            // Wake from away: one of your devices at home sends the wake-up on its own network for the PC asleep there.
            "net.wake.help" => {
                let macs: Vec<String> = req["macs"].as_array().into_iter().flatten().filter_map(|m| m.as_str().filter(|m| crate::storage::valid_mac(m)).map(str::to_string)).take(4).collect();
                if macs.is_empty() {
                    return Err("No network card to wake".into());
                }
                Ok(json!({"sent": crate::storage::wake(&macs)}))
            }
            "net.info" => {
                let storage_on = self.st().server;
                let off = tokio::task::spawn_blocking(move || offers(storage_on)).await.map_err(|e| e.to_string())?;
                let macs: Vec<String> = crate::storage::nics().into_iter().map(|n| n.1).take(4).collect();
                Ok(json!({"on": crate::lock(&self.cfg).network || running().is_some(), "running": running().is_some(), "address": self.net_addr().to_string(), "offers": off, "macs": macs}))
            }
            _ => Err(format!("Unknown request: {op}")),
        }
    }

    /// Check the network: every device of yours asked at once (8 seconds each at most). For each: whether it
    /// answers, how fast (the middle of three asks, in milliseconds), direct or through a relay, whether its network
    /// runs, and what it offers.
    pub async fn net_check(self: &Arc<Self>) -> Value {
        let hosts = self.net_hosts();
        let peers: Vec<(String, String)> = crate::lock(&self.peers).mine().map(|p| (p.id.clone(), p.name.clone())).collect();
        let asks: Vec<_> = peers
            .into_iter()
            .map(|(id, name)| {
                let me = self.clone();
                let host = hosts.iter().find(|(i, _)| *i == id).map(|(_, h)| format!("{h}.hearth")).unwrap_or_default();
                tokio::spawn(async move {
                    let base = json!({"id": id, "name": name, "host": host, "address": addr_of_id(&id).to_string()});
                    let asked = tokio::time::timeout(Duration::from_secs(8), async {
                        // The first ask may have to connect: not timed.
                        let info = me.request(&id, &json!({"op": "net.info"})).await;
                        me.request(&id, &json!({"op": "ping"})).await?;
                        let mut ms = Vec::new();
                        for _ in 0..3 {
                            let t = std::time::Instant::now();
                            me.request(&id, &json!({"op": "ping"})).await?;
                            ms.push(t.elapsed().as_secs_f64() * 1000.0);
                        }
                        ms.sort_by(|a, b| a.total_cmp(b));
                        let relay = me.connect(&id).await.map(|c| relayed(&c))?;
                        if let Ok(i) = &info { me.net_learn_macs(&id, i); }
                        Ok::<_, String>((info.ok(), ms[1], relay))
                    })
                    .await;
                    let mut v = base;
                    match asked {
                        Ok(Ok((info, ms, relay))) => {
                            v["answers"] = json!(true);
                            v["ms"] = json!((ms * 10.0).round() / 10.0);
                            v["relay"] = json!(relay);
                            // (A device with an older Hearth Link answers but can't say: null, never a guess.)
                            v["network"] = info.as_ref().map(|i| i["running"].clone()).unwrap_or(Value::Null);
                            v["offers"] = info.map(|i| i["offers"].clone()).unwrap_or(Value::Null);
                        }
                        _ => v["answers"] = json!(false),
                    }
                    v
                })
            })
            .collect();
        let mut devices = Vec::new();
        for h in asks {
            if let Ok(v) = h.await {
                devices.push(v);
            }
        }
        json!({"devices": devices, "at": crate::now_ms(), "me": self.net_status()})
    }

    /// For Settings: on or not, really running or not, whether the device is there, this device's address, and your
    /// devices with theirs.
    pub fn net_status(&self) -> Value {
        let cfg = crate::lock(&self.cfg).clone();
        let net = running();
        // On: turned on, or running by itself (the real state, red flag 18: "on by itself" that can't start yet is
        // shown as that, not as on).
        let on = cfg.network || (cfg.network_wanted() && net.is_some());
        let list: Vec<(String, String)> = crate::lock(&self.peers).mine().map(|p| (p.id.clone(), p.name.clone())).collect();
        let hosts = self.net_hosts();
        let host = |id: &str| hosts.iter().find(|(i, _)| i == id).map(|(_, h)| format!("{h}.hearth")).unwrap_or_default();
        let peers: Vec<Value> = list
            .into_iter()
            .map(|(id, name)| {
                let conn = net.as_ref().and_then(|n| crate::lock(&n.conns).get(&id).filter(|c| c.close_reason().is_none()).cloned());
                // Direct or through a relay: only known while it's connected (null otherwise, never a guess).
                let relay = conn.as_ref().map(|c| json!(relayed(c))).unwrap_or(Value::Null);
                json!({"id": id, "name": name, "host": host(&id), "address": addr_of_id(&id).to_string(), "connected": conn.is_some(), "relay": relay, "canWake": !self.net_macs_of(&id).is_empty()})
            })
            .collect();
        // Only looked for while it's on but not running (the page's "What Hearth checked").
        let other = if on && net.is_none() { clash(&device()) } else { None };
        json!({"on": on, "auto": cfg.network_auto != Some(false), "onByItself": !cfg.network && on, "running": net.is_some(), "clash": other, "setup": setup_state(HELPER, 0), "device": std::path::Path::new("/sys/class/net").join(device()).exists(), "name": device(), "kind": self.kind,
               "address": self.net_addr().to_string(), "host": host(&self.me), "names": net.as_ref().map(|n| n.names.load(Ordering::Relaxed)).unwrap_or(false),
               "namesPort": DNS_PORT, "range": "10.77.0.0/16", "mtu": MTU, "peers": peers,
               "sent": net.as_ref().map(|n| n.sent.load(Ordering::Relaxed)).unwrap_or(0), "got": net.as_ref().map(|n| n.got.load(Ordering::Relaxed)).unwrap_or(0)})
    }

    /// net.status, net.set {on}. Turning it on is only remembered once it really started (a setting never says on
    /// while nothing runs); turning it off always is.
    pub(crate) async fn net_command(self: &Arc<Self>, cmd: &str, a: &Value) -> Result<Value, String> {
        if cmd.starts_with("net.cert.") {
            return self.cert_command(cmd, a).await;
        }
        match cmd {
            c if c.starts_with("net.exit.") => self.exit_command(c, a).await,
            "net.status" => Ok(self.net_status()),
            "net.check" => Ok(self.net_check().await),
            // For Settings to run itself (`run` with `script` on its standard input), then net.set {on}.
            // Taking it off takes "Use my home internet"'s part off too (its routes back first, while hearth0 is there).
            "net.setup.script" => Ok(json!({"run": ["pkexec", "/bin/bash", "-s"], "script": installer(HELPER, RULE), "remove": format!("{}{}", crate::exit::remover(crate::exit::HELPER, crate::exit::RULE), remover(HELPER, RULE, &device())), "setup": setup_state(HELPER, 0)})),
            "net.set" => {
                let on = a["on"].as_bool().ok_or("on: true or false")?;
                if on {
                    if std::env::var_os("HEARTH_NET_NO_SETUP").is_none() {
                        // Its own error only matters when the device then isn't there: net_start says what's missing.
                        let n = self.clone();
                        let _ = tokio::task::spawn_blocking(move || n.net_device_up()).await;
                    }
                    self.net_start()?;
                } else {
                    // This device's own routes back (and this PC's offer off) before the tunnel goes (red flag 2).
                    self.exit_down("the Hearth network was turned off").await;
                    self.net_stop();
                }
                // The person's choice is "on by itself" too from now on: off stays off, on comes back by itself.
                let mut c = crate::lock(&self.cfg).clone();
                if c.network != on || c.network_auto != Some(on) {
                    c.network = on;
                    c.network_auto = Some(on);
                    c.save(&self.dir)?;
                    *crate::lock(&self.cfg) = c;
                }
                Ok(self.net_status())
            }
            // "Turn on by itself" (Settings › Hearth network): on, it starts as soon as it's set up here.
            "net.auto" => {
                let on = a["on"].as_bool().ok_or("on: true or false")?;
                let mut c = crate::lock(&self.cfg).clone();
                if c.network_auto != Some(on) {
                    c.network_auto = Some(on);
                    c.save(&self.dir)?;
                    *crate::lock(&self.cfg) = c;
                }
                if on {
                    self.net_boot();
                }
                Ok(self.net_status())
            }
            "net.wake" => self.net_wake(a).await,
            "net.setup" => {
                let n = self.clone();
                tokio::task::spawn_blocking(move || n.net_setup()).await.map_err(|e| e.to_string())??;
                self.net_boot();
                Ok(self.net_status())
            }
            "net.setup.remove" => {
                // Off first (and remembered), so nothing keeps trying to start it.
                self.exit_down("the Hearth network was taken off this device").await;
                self.net_stop();
                let mut c = crate::lock(&self.cfg).clone();
                if c.network || c.network_auto != Some(false) {
                    c.network = false;
                    c.network_auto = Some(false);
                    c.save(&self.dir)?;
                    *crate::lock(&self.cfg) = c;
                }
                let script = format!("{}{}", crate::exit::remover(crate::exit::HELPER, crate::exit::RULE), remover(HELPER, RULE, &device()));
                tokio::task::spawn_blocking(move || run_wait("pkexec", &["/bin/bash", "-s"], Some(&script), 60)).await.map_err(|e| e.to_string())?.map_err(|e| format!("Removing the Hearth network's setup didn't work: {e}"))?;
                Ok(self.net_status())
            }
            _ => Err(format!("Unknown command: {cmd}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An IPv4 packet with nothing in it but its two addresses.
    fn packet(src: Ipv4Addr, dst: Ipv4Addr, len: usize) -> Vec<u8> {
        let mut p = vec![0u8; len.max(20)];
        p[0] = 0x45;
        p[12..16].copy_from_slice(&src.octets());
        p[16..20].copy_from_slice(&dst.octets());
        p
    }

    #[test]
    fn every_device_has_one_address_of_its_own_that_never_changes() {
        let a = "cab63f49c89425c7c8f275f8cc169886d5816b0388166fe0f1e5e98e75eb1290";
        let b = "cc12c36e2bc96362fea342a55295f1869af85edbe05d3121f7f4c84e5e2cff92";
        assert_eq!(addr_of_id(a), addr_of_id(a), "the same every time");
        assert_ne!(addr_of_id(a), addr_of_id(b));
        for id in [a, b, "x", ""] {
            let o = addr_of_id(id).octets();
            assert_eq!((o[0], o[1]), (10, 77), "only Hearth's own range");
            assert!(o[3] != 0 && o[3] != 255, "never the range's own or everyone's address: {o:?}");
        }
        // Many devices: no two alike here (65,024 addresses for a handful of devices).
        let all: HashSet<Ipv4Addr> = (0..200).map(|i| addr_of_id(&format!("device-{i}"))).collect();
        assert!(all.len() >= 199);
    }

    #[test]
    fn only_that_devices_own_address_to_this_one_comes_in() {
        let (me, theirs, other) = (Ipv4Addr::new(10, 77, 1, 2), Ipv4Addr::new(10, 77, 3, 4), Ipv4Addr::new(10, 77, 5, 6));
        assert!(may_come_in(&packet(theirs, me, 84), theirs, me));
        assert!(!may_come_in(&packet(other, me, 84), theirs, me), "another device's address: it can't speak for it");
        assert!(!may_come_in(&packet(theirs, other, 84), theirs, me), "for a third device: nothing is passed on");
        assert!(!may_come_in(&packet(Ipv4Addr::new(192, 168, 1, 9), me, 84), theirs, me), "from outside the network");
        assert!(!may_come_in(&packet(theirs, me, 4000), theirs, me), "bigger than the device carries");
        assert!(!may_come_in(&[0x60; 60], theirs, me), "not IPv4");
        assert!(!may_come_in(&[0x45; 10], theirs, me), "cut short");
        assert_eq!(ends(&packet(theirs, me, 20)), Some((theirs, me)));
    }

    #[test]
    fn the_devices_name_is_never_taken_from_something_odd() {
        std::env::set_var("HEARTH_NET_DEVICE", "../etc");
        assert_eq!(device(), "hearth0");
        std::env::set_var("HEARTH_NET_DEVICE", "hnA");
        assert_eq!(device(), "hnA");
        std::env::remove_var("HEARTH_NET_DEVICE");
        assert_eq!(device(), "hearth0");
    }

    /// bash with `script` on its standard input, as root's one-time setup runs it.
    fn bash(script: &str) -> bool {
        use std::process::Stdio;
        let mut c = std::process::Command::new("bash").arg("-s").stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::inherit()).spawn().unwrap();
        c.stdin.take().unwrap().write_all(script.as_bytes()).unwrap();
        c.wait().unwrap().success()
    }

    #[test]
    fn setting_up_puts_the_helper_and_its_rule_in_place_and_removing_takes_them_away() {
        use std::os::unix::fs::PermissionsExt;
        let t = tempfile::tempdir().unwrap();
        let helper = t.path().join("var/net/hearth-net-setup");
        let rule = t.path().join("etc/rules.d/49-hearth-net.rules");
        let (h, r) = (helper.to_str().unwrap(), rule.to_str().unwrap());
        // SAFETY: getuid has no arguments and can't fail.
        let me = unsafe { libc::getuid() };
        assert_eq!(setup_state(h, me), "needed");
        assert!(bash(&installer(h, r)));
        // Exactly this Hearth Link's helper, runnable, writable only by its owner.
        assert_eq!(std::fs::read_to_string(&helper).unwrap(), SETUP_SH);
        assert_eq!(std::fs::metadata(&helper).unwrap().permissions().mode() & 0o777, 0o755);
        assert_eq!(setup_state(h, me), "ready");
        // The rule lets through that one file and nothing else.
        let text = std::fs::read_to_string(&rule).unwrap();
        assert_eq!(text, rule_text(h));
        assert!(text.contains(&format!("action.lookup(\"program\") == \"{h}\"")) && text.contains("subject.local && subject.active"));
        assert_eq!(text.matches("polkit.Result.YES").count(), 1);
        // Someone else's helper is never "ready": not another owner's, not one others can change, not another text.
        assert_eq!(setup_state(h, me.wrapping_add(1)), "old");
        std::fs::set_permissions(&helper, std::fs::Permissions::from_mode(0o775)).unwrap();
        assert_eq!(setup_state(h, me), "old");
        std::fs::set_permissions(&helper, std::fs::Permissions::from_mode(0o755)).unwrap();
        std::fs::set_permissions(helper.parent().unwrap(), std::fs::Permissions::from_mode(0o777)).unwrap();
        assert_eq!(setup_state(h, me), "old");
        std::fs::set_permissions(helper.parent().unwrap(), std::fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(setup_state(h, me), "ready");
        std::fs::write(&helper, "#!/bin/bash\nid\n").unwrap();
        assert_eq!(setup_state(h, me), "old");
        // Set up again: back to this version's.
        assert!(bash(&installer(h, r)));
        assert_eq!(setup_state(h, me), "ready");
        // Removed: both gone, and it says so.
        assert!(bash(&remover(h, r, "hnNotThere")));
        assert!(!helper.exists() && !rule.exists());
        assert_eq!(setup_state(h, me), "needed");
    }

    /// The CI's build machine lost its connection after every run with the .hearth names (Dec 6, 2026): the helper
    /// ran resolvectl inside a test network namespace, where the device's number is another device's outside.
    #[test]
    fn another_network_on_10_77_is_found_and_hearths_own_device_is_not() {
        let out = "1: lo    inet 127.0.0.1/8 scope host lo\\       valid_lft forever\n2: wlan0    inet 192.168.1.20/24 brd 192.168.1.255 scope global wlan0\n5: hearth0    inet 10.77.41.12/16 scope global hearth0\n";
        assert_eq!(clash_in(out, "hearth0"), None);
        let vpn = format!("{out}7: tun0    inet 10.77.3.1/24 scope global tun0\n");
        assert_eq!(clash_in(&vpn, "hearth0"), Some("tun0".to_string()));
        // 10.7.7.x and 110.77.x aren't 10.77.
        assert_eq!(clash_in("3: eth0    inet 10.7.7.1/24 scope global eth0\n4: eth1    inet 110.77.0.1/24 scope global eth1\n", "hearth0"), None);
        assert_eq!(clash_in("", "hearth0"), None);
        // The helper refuses in the same case, before it makes anything.
        let at = SETUP_SH.find("ip tuntap add").unwrap();
        assert!(SETUP_SH[..at].contains("already uses 10.77") && SETUP_SH[..at].contains("exit 3"));
    }

    #[test]
    fn the_names_are_only_set_up_in_the_pcs_own_network_namespace() {
        let at = SETUP_SH.find("resolvectl dns").expect("the helper sets the names up");
        let guard = SETUP_SH[..at].rfind("/proc/1/ns/net").expect("only after checking the namespace");
        assert!(SETUP_SH[guard..at].contains("/proc/self/ns/net") && !SETUP_SH[guard..at].contains("\n    fi"));
    }

    #[test]
    fn the_helper_only_takes_hearths_own_addresses_for_the_account_that_asked() {
        let t = tempfile::tempdir().unwrap();
        let f = t.path().join("hearth-net-setup");
        std::fs::write(&f, SETUP_SH).unwrap();
        let run = |args: &[&str], pk: Option<&str>| {
            let mut c = std::process::Command::new("bash");
            c.arg(&f).args(args).env_remove("PKEXEC_UID").stderr(std::process::Stdio::null());
            if let Some(u) = pk { c.env("PKEXEC_UID", u); }
            c.status().unwrap().code()
        };
        // Refused before anything is touched (exit 2): no address of Hearth's, an odd user, someone else's account.
        assert_eq!(run(&["up", "1000", "192.168.1.5"], None), Some(2));
        assert_eq!(run(&["up", "1000", "10.77.1.0"], None), Some(2));
        assert_eq!(run(&["up", "1000", "10.77.300.4"], None), Some(2));
        assert_eq!(run(&["up", "1000; reboot", "10.77.1.4"], None), Some(2));
        assert_eq!(run(&["up", "1000", "10.77.1.4"], Some("1001")), Some(2));
        assert_eq!(run(&["anything"], None), Some(2));
    }

    /// One DNS question for `name` of kind `qtype`, as a resolver sends it.
    fn question(name: &str, qtype: u16) -> Vec<u8> {
        let mut q = vec![0x12, 0x34, 0x01, 0x00, 0, 1, 0, 0, 0, 0, 0, 0];
        for l in name.split('.') {
            q.push(l.len() as u8);
            q.extend_from_slice(l.as_bytes());
        }
        q.push(0);
        q.extend_from_slice(&qtype.to_be_bytes());
        q.extend_from_slice(&[0, 1]);
        q
    }

    #[test]
    fn names_are_plain_the_same_everywhere_and_never_shared() {
        assert_eq!(slug("Chris's Hearth"), "chris-s-hearth");
        assert_eq!(slug("  ROG Ally!! "), "rog-ally");
        assert_eq!(slug("éé"), "pc");
        assert_eq!(slug(&"a".repeat(80)).len(), 40);
        let d = vec![("bb".to_string(), "Laptop".to_string()), ("aa".to_string(), "laptop".to_string()), ("cc".to_string(), "Nvidia PC".to_string())];
        let h = host_names(&d);
        assert_eq!(h, vec![("aa".to_string(), "laptop".to_string()), ("bb".to_string(), "laptop-2".to_string()), ("cc".to_string(), "nvidia-pc".to_string())]);
        // Whatever order a device knows them in.
        let mut back = d.clone();
        back.reverse();
        assert_eq!(host_names(&back), h);
    }

    #[test]
    fn a_hearth_name_is_answered_with_its_address_and_nothing_else_is() {
        let ip = Ipv4Addr::new(10, 77, 3, 9);
        let find = |n: &str| (n == "laptop").then_some(ip);
        // Its address, with the question repeated and the asker's own number.
        let r = dns_answer(&question("Laptop.Hearth", 1), &find).unwrap();
        assert_eq!(&r[..2], &[0x12, 0x34]);
        assert_eq!(r[3] & 0x0f, 0);
        assert_eq!(u16::from_be_bytes([r[6], r[7]]), 1);
        assert_eq!(&r[r.len() - 4..], &ip.octets());
        // Another kind of question about it (IPv6): no error, no answer.
        let r = dns_answer(&question("laptop.hearth", 28), &find).unwrap();
        assert_eq!((r[3] & 0x0f, u16::from_be_bytes([r[6], r[7]])), (0, 0));
        // Nobody's name, a name under one of yours, and a name that isn't .hearth: no such name, never an address.
        for n in ["desk.hearth", "x.laptop.hearth", "laptop.com", "hearth"] {
            let r = dns_answer(&question(n, 1), &find).unwrap();
            assert_eq!((r[3] & 0x0f, u16::from_be_bytes([r[6], r[7]])), (3, 0), "{n}");
        }
        // Not a question, cut short, or more than one question: never answered.
        let mut a = question("laptop.hearth", 1);
        a[2] |= 0x80;
        assert!(dns_answer(&a, &find).is_none());
        let q = question("laptop.hearth", 1);
        assert!(dns_answer(&q[..q.len() - 3], &find).is_none());
        let mut two = question("laptop.hearth", 1);
        two[5] = 2;
        assert!(dns_answer(&two, &find).is_none());
        assert!(dns_answer(&[], &find).is_none());
    }

    #[test]
    fn on_by_itself_starts_on_except_where_it_was_set_up_and_turned_off() {
        assert!(auto_default(false, "needed"));
        assert!(auto_default(false, "old"));
        assert!(auto_default(true, "ready"));
        assert!(!auto_default(false, "ready"));
        let mut c = crate::state::Config::default();
        assert!(!c.network_wanted());
        c.network_auto = Some(true);
        assert!(c.network_wanted());
        c.network_auto = Some(false);
        assert!(!c.network_wanted());
        c.network = true;
        assert!(c.network_wanted());
    }

    #[test]
    fn the_setup_question_comes_again_after_a_week_in_milliseconds() {
        let day = 24 * 3600 * 1000u64;
        assert!(ask_due(0, 1_796_500_000_000));
        assert!(!ask_due(1_796_500_000_000, 1_796_500_000_000 + 6 * day));
        assert!(ask_due(1_796_500_000_000, 1_796_500_000_000 + 7 * day));
        // (seconds read as milliseconds would ask again every 10 minutes: never)
        assert!(!ask_due(1_796_500_000_000, 1_796_500_000_000 + 604_800));
    }
}
