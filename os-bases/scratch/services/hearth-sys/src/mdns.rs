//! Names on the home network (.local) and what's there to use (printers, shared folders): multicast DNS (RFC 6762) and DNS
//! service discovery (RFC 6763), asked only when somebody wants to know. Nothing of it runs in between, and this PC announces
//! nothing. Questions go out from port 5353 and the answers come to the group, which the firewall lets in; nothing else is
//! needed. Only std and libc: the C library's name lookup (nss-hearth) uses this file too.

use std::collections::{BTreeMap, BTreeSet};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

pub const PORT: u16 = 5353;
const GROUP: Ipv4Addr = Ipv4Addr::new(224, 0, 0, 251);
pub const A: u16 = 1;
pub const PTR: u16 = 12;
pub const TXT: u16 = 16;
pub const AAAA: u16 = 28;
pub const SRV: u16 = 33;

#[derive(Clone, Debug, PartialEq)]
pub enum Data {
    Addr(IpAddr),
    Name(String),
    Srv(u16, String),
    Txt(Vec<(String, String)>),
    Other,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Record {
    /// Labels joined by '.', a dot or backslash inside one written \. and \\ (a printer's name often has dots).
    pub name: String,
    pub kind: u16,
    pub data: Data,
}

fn escape(label: &[u8]) -> String {
    String::from_utf8_lossy(label).replace('\\', "\\\\").replace('.', "\\.")
}

fn labels(name: &str) -> Vec<String> {
    let (mut out, mut cur, mut it) = (Vec::new(), String::new(), name.trim_end_matches('.').chars());
    while let Some(c) = it.next() {
        match c {
            '\\' => cur.extend(it.next()),
            '.' => out.push(std::mem::take(&mut cur)),
            c => cur.push(c),
        }
    }
    out.push(cur);
    out
}

/// The first label of a service's full name, as people wrote it ("Office Printer").
pub fn instance(full: &str) -> String {
    labels(full).into_iter().next().unwrap_or_default()
}

fn put_name(b: &mut Vec<u8>, name: &str) {
    for l in labels(name).iter().filter(|l| !l.is_empty()) {
        let l = &l.as_bytes()[..l.len().min(63)];
        b.push(l.len() as u8);
        b.extend_from_slice(l);
    }
    b.push(0);
}

/// One message with questions.
pub fn question(asks: &[(String, u16)]) -> Vec<u8> {
    let mut b = vec![0, 0, 0, 0, 0, asks.len() as u8, 0, 0, 0, 0, 0, 0];
    for (n, k) in asks {
        put_name(&mut b, n);
        b.extend_from_slice(&k.to_be_bytes());
        b.extend_from_slice(&1u16.to_be_bytes());
    }
    b
}

fn u16_at(b: &[u8], i: usize) -> Option<u16> {
    Some(u16::from_be_bytes([*b.get(i)?, *b.get(i + 1)?]))
}

/// A name in a message (with DNS's pointers to earlier ones), and where the message goes on. Pointers only lead back, so a
/// made-up message can't send this round in circles.
fn name_at(b: &[u8], mut i: usize) -> Option<(String, usize)> {
    let (mut out, mut next, mut limit, mut size) = (Vec::new(), None, i, 0);
    loop {
        let n = *b.get(i)? as usize;
        match n {
            0 => return Some((out.join("."), next.unwrap_or(i + 1))),
            _ if n & 0xC0 == 0xC0 => {
                let to = (n & 0x3F) << 8 | *b.get(i + 1)? as usize;
                next.get_or_insert(i + 2);
                if to >= limit {
                    return None;
                }
                (i, limit) = (to, to);
            }
            _ if n & 0xC0 != 0 => return None,
            _ => {
                size += n + 1;
                if size > 255 {
                    return None;
                }
                out.push(escape(b.get(i + 1..i + 1 + n)?));
                i += n + 1;
            }
        }
    }
}

/// The records of an answer (none when it isn't one, or it's damaged).
pub fn answers(b: &[u8]) -> Vec<Record> {
    let read = || -> Option<Vec<Record>> {
        if u16_at(b, 2)? & 0x8000 == 0 {
            return None;
        }
        let mut i = 12;
        for _ in 0..u16_at(b, 4)? {
            i = name_at(b, i)?.1 + 4;
        }
        let count = u16_at(b, 6)? as usize + u16_at(b, 8)? as usize + u16_at(b, 10)? as usize;
        let mut out = Vec::new();
        for _ in 0..count.min(512) {
            let Some((name, at)) = name_at(b, i) else { break };
            let (Some(kind), Some(len)) = (u16_at(b, at), u16_at(b, at + 8)) else { break };
            let start = at + 10;
            let Some(d) = b.get(start..start + len as usize) else { break };
            let data = match (kind, d.len()) {
                (A, 4) => Data::Addr(Ipv4Addr::new(d[0], d[1], d[2], d[3]).into()),
                (AAAA, 16) => Data::Addr(Ipv6Addr::from(<[u8; 16]>::try_from(d).unwrap_or_default()).into()),
                (PTR, _) => name_at(b, start).map(|n| Data::Name(n.0)).unwrap_or(Data::Other),
                (SRV, 7..) => name_at(b, start + 6).map(|n| Data::Srv(u16::from_be_bytes([d[4], d[5]]), n.0)).unwrap_or(Data::Other),
                (TXT, _) => {
                    let (mut v, mut j) = (Vec::new(), 0);
                    while j < d.len() {
                        let n = d[j] as usize;
                        let Some(s) = d.get(j + 1..j + 1 + n) else { break };
                        let s = String::from_utf8_lossy(s);
                        let (k, val) = s.split_once('=').unwrap_or((&s, ""));
                        if !k.is_empty() {
                            v.push((k.to_string(), val.to_string()));
                        }
                        j += n + 1;
                    }
                    Data::Txt(v)
                }
                _ => Data::Other,
            };
            out.push(Record { name, kind, data });
            i = start + len as usize;
        }
        Some(out)
    };
    read().unwrap_or_default()
}

/// This PC's own IPv4 addresses on networks that carry multicast (not lo, not Tailscale's tunnel): (interface number, address).
fn interfaces() -> Vec<(String, u32, Ipv4Addr)> {
    let mut out = Vec::new();
    unsafe {
        let mut list: *mut libc::ifaddrs = std::ptr::null_mut();
        if libc::getifaddrs(&mut list) != 0 {
            return out;
        }
        let mut p = list;
        while !p.is_null() {
            let i = &*p;
            let f = i.ifa_flags as i32;
            if !i.ifa_addr.is_null() && (*i.ifa_addr).sa_family as i32 == libc::AF_INET && f & libc::IFF_UP != 0 && f & libc::IFF_MULTICAST != 0 && f & libc::IFF_LOOPBACK == 0 && f & libc::IFF_POINTOPOINT == 0 {
                let a = &*(i.ifa_addr as *const libc::sockaddr_in);
                let name = std::ffi::CStr::from_ptr(i.ifa_name).to_string_lossy().to_string();
                out.push((name, libc::if_nametoindex(i.ifa_name), Ipv4Addr::from(u32::from_be(a.sin_addr.s_addr))));
            }
            p = i.ifa_next;
        }
        libc::freeifaddrs(list);
    }
    out
}

/// A socket on port 5353, shared with any other program that has it, in the group on every network.
fn socket() -> std::io::Result<(UdpSocket, Vec<(String, u32, Ipv4Addr)>)> {
    use std::os::fd::{AsRawFd, FromRawFd};
    unsafe {
        let fd = libc::socket(libc::AF_INET, libc::SOCK_DGRAM | libc::SOCK_CLOEXEC, 0);
        if fd < 0 {
            return Err(std::io::Error::last_os_error());
        }
        let s = UdpSocket::from_raw_fd(fd);
        let on: libc::c_int = 1;
        for o in [libc::SO_REUSEADDR, libc::SO_REUSEPORT] {
            libc::setsockopt(fd, libc::SOL_SOCKET, o, (&on as *const libc::c_int).cast(), 4);
        }
        let mut a: libc::sockaddr_in = std::mem::zeroed();
        a.sin_family = libc::AF_INET as _;
        a.sin_port = PORT.to_be();
        if libc::bind(fd, (&a as *const libc::sockaddr_in).cast(), std::mem::size_of::<libc::sockaddr_in>() as _) != 0 {
            return Err(std::io::Error::last_os_error());
        }
        let all = interfaces();
        for (_, n, addr) in &all {
            let m = libc::ip_mreqn { imr_multiaddr: libc::in_addr { s_addr: u32::from(GROUP).to_be() }, imr_address: libc::in_addr { s_addr: u32::from(*addr).to_be() }, imr_ifindex: *n as _ };
            libc::setsockopt(s.as_raw_fd(), libc::IPPROTO_IP, libc::IP_ADD_MEMBERSHIP, (&m as *const libc::ip_mreqn).cast(), std::mem::size_of_val(&m) as _);
        }
        s.set_multicast_ttl_v4(255)?;
        s.set_multicast_loop_v4(true)?;
        Ok((s, all))
    }
}

fn send(s: &UdpSocket, all: &[(String, u32, Ipv4Addr)], message: &[u8]) {
    use std::os::fd::AsRawFd;
    for (_, n, _) in all {
        let m = libc::ip_mreqn { imr_multiaddr: libc::in_addr { s_addr: 0 }, imr_address: libc::in_addr { s_addr: 0 }, imr_ifindex: *n as _ };
        unsafe { libc::setsockopt(s.as_raw_fd(), libc::IPPROTO_IP, libc::IP_MULTICAST_IF, (&m as *const libc::ip_mreqn).cast(), std::mem::size_of_val(&m) as _) };
        let _ = s.send_to(message, SocketAddr::from((GROUP, PORT)));
    }
}

/// Asks, and gives every answer to `take` until it's satisfied (true) or the time is over. Asked again after 1, then 3
/// seconds, in case a message was lost. `more`: what to ask next, from what's known (a printer's address once it's named).
fn ask(time: Duration, mut more: impl FnMut() -> Vec<(String, u16)>, mut take: impl FnMut(Record) -> bool) -> std::io::Result<()> {
    let (s, all) = socket()?;
    let (start, mut next, mut gap) = (Instant::now(), Instant::now(), Duration::from_secs(1));
    let mut asked: Vec<(String, u16)> = Vec::new();
    let mut b = vec![0u8; 9000];
    while start.elapsed() < time {
        let want = more();
        if Instant::now() >= next || want.iter().any(|w| !asked.contains(w)) {
            for some in want.chunks(8) {
                send(&s, &all, &question(some));
            }
            asked = want;
            next = Instant::now() + gap;
            gap *= 2;
        }
        let left = time.saturating_sub(start.elapsed()).min(next.saturating_duration_since(Instant::now())).max(Duration::from_millis(10));
        s.set_read_timeout(Some(left))?;
        let Ok((n, from)) = s.recv_from(&mut b) else { continue };
        // RFC 6762, 11: answers come from port 5353.
        if from.port() != PORT {
            continue;
        }
        for r in answers(&b[..n]) {
            if take(r) {
                return Ok(());
            }
        }
    }
    Ok(())
}

/// The addresses of a .local name. Waits a moment after the first for the other kind (IPv4 and IPv6).
pub fn lookup(host: &str, want: &[u16], time: Duration) -> Vec<IpAddr> {
    let host = host.trim_end_matches('.').to_string();
    let mut out: BTreeSet<IpAddr> = BTreeSet::new();
    let asks: Vec<(String, u16)> = want.iter().map(|k| (host.clone(), *k)).collect();
    let _ = ask(time, || asks.clone(), |r| {
        if let (true, Data::Addr(a)) = (r.name.eq_ignore_ascii_case(&host), r.data) {
            // An IPv6 address that only means something with its network's number can't be handed on.
            let link_only = matches!(a, IpAddr::V6(v) if v.segments()[0] & 0xffc0 == 0xfe80);
            if want.contains(&if a.is_ipv4() { A } else { AAAA }) && !link_only {
                out.insert(a);
            }
        }
        !out.is_empty()
    });
    out.into_iter().collect()
}

/// Names a network of its own answers for (Hearth Link's .hearth, or every name through another PC): a file for each device,
/// "server ADDRESS:PORT" and "names ~hearth ~.", written by root's `resolvectl dns/domain DEVICE ...` and gone with the device.
pub const ROUTES: &str = "/run/hearth/names";

#[derive(Clone, Debug, PartialEq)]
pub struct Route {
    pub device: String,
    pub server: Option<SocketAddr>,
    pub names: Vec<String>,
}

pub fn route(device: &str, text: &str) -> Route {
    let word = |k: &str| text.lines().find_map(|l| l.strip_prefix(k)).unwrap_or("").trim().to_string();
    Route { device: device.into(), server: word("server ").parse().ok(), names: word("names ").split_whitespace().map(str::to_string).collect() }
}

pub fn routes() -> Vec<Route> {
    std::fs::read_dir(ROUTES).into_iter().flatten().flatten().filter_map(|e| {
        let d = e.file_name().to_string_lossy().to_string();
        std::path::Path::new("/sys/class/net").join(&d).exists().then(|| route(&d, &std::fs::read_to_string(e.path()).unwrap_or_default()))
    }).collect()
}

/// Who answers for a name: the longest ending that fits ("~." fits every name).
pub fn server_for(name: &str, routes: &[Route]) -> Option<SocketAddr> {
    let n = format!(".{}", name.trim_end_matches('.').to_ascii_lowercase());
    routes.iter().flat_map(|r| r.names.iter().map(move |d| (r.server, d.trim_start_matches('~').trim_matches('.').to_ascii_lowercase()))).filter_map(|(s, d)| Some((s?, d)))
        .filter(|(_, d)| d.is_empty() || n.ends_with(&format!(".{d}"))).max_by_key(|(_, d)| d.len()).map(|(s, _)| s)
}

/// Asks one names server (plain DNS). None: it didn't answer.
pub fn ask_server(server: SocketAddr, host: &str, kinds: &[u16], time: Duration) -> Option<Vec<IpAddr>> {
    let s = UdpSocket::bind(if server.is_ipv4() { "0.0.0.0:0" } else { "[::]:0" }).ok()?;
    s.connect(server).ok()?;
    s.set_read_timeout(Some(Duration::from_millis(700))).ok()?;
    let (start, mut out, mut left) = (Instant::now(), None, kinds.to_vec());
    let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(1) ^ std::process::id() << 7;
    let mut b = vec![0u8; 4096];
    while start.elapsed() < time && !left.is_empty() {
        for k in &left {
            let mut q = question(&[(host.to_string(), *k)]);
            q[..2].copy_from_slice(&((seed as u16) ^ *k).to_be_bytes());
            q[2] = 1; // it may ask others for the answer
            let _ = s.send(&q);
        }
        while let Ok(n) = s.recv(&mut b) {
            let id = u16_at(&b[..n], 0).unwrap_or(0);
            let Some(i) = left.iter().position(|k| (seed as u16) ^ *k == id) else { continue };
            let k = left.remove(i);
            let found = out.get_or_insert_with(Vec::new);
            found.extend(answers(&b[..n]).into_iter().filter(|r| r.kind == k).filter_map(|r| if let Data::Addr(a) = r.data { Some(a) } else { None }));
            if left.is_empty() {
                break;
            }
        }
    }
    out
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Service {
    /// The full name ("Office Printer._ipp._tcp.local").
    pub full: String,
    pub kind: String,
    pub host: String,
    pub port: u16,
    pub txt: BTreeMap<String, String>,
    pub addrs: BTreeSet<IpAddr>,
}

/// Puts records together into services.
#[derive(Default)]
pub struct Found {
    services: BTreeMap<String, Service>,
    hosts: BTreeMap<String, BTreeSet<IpAddr>>,
}

impl Found {
    pub fn add(&mut self, r: Record, kinds: &[&str]) {
        match r.data {
            Data::Name(full) => {
                if let Some(k) = kinds.iter().find(|k| r.name.eq_ignore_ascii_case(&format!("{k}.local"))) {
                    if self.services.len() < 256 {
                        self.services.entry(full.clone()).or_insert(Service { full, kind: k.to_string(), ..Default::default() });
                    }
                }
            }
            Data::Srv(port, host) => {
                if let Some(s) = self.services.get_mut(&r.name) {
                    (s.port, s.host) = (port, host);
                }
            }
            Data::Txt(t) => {
                if let Some(s) = self.services.get_mut(&r.name) {
                    s.txt = t.into_iter().collect();
                }
            }
            Data::Addr(a) if self.hosts.len() < 1024 => {
                self.hosts.entry(r.name.to_lowercase()).or_default().insert(a);
            }
            _ => {}
        }
    }
    /// What isn't known yet.
    pub fn missing(&self, kinds: &[&str]) -> Vec<(String, u16)> {
        let mut v: Vec<(String, u16)> = kinds.iter().map(|k| (format!("{k}.local"), PTR)).collect();
        for s in self.services.values() {
            if s.host.is_empty() {
                v.extend([(s.full.clone(), SRV), (s.full.clone(), TXT)]);
            } else if !self.hosts.contains_key(&s.host.to_lowercase()) {
                v.push((s.host.clone(), A));
            }
        }
        v
    }
    pub fn all(self) -> Vec<Service> {
        let hosts = self.hosts;
        self.services.into_values().filter(|s| !s.host.is_empty()).map(|mut s| {
            s.addrs = hosts.get(&s.host.to_lowercase()).cloned().unwrap_or_default();
            s
        }).collect()
    }
}

/// Everything of these kinds ("_ipp._tcp") on the home network, in `time`.
pub fn browse(kinds: &[&str], time: Duration) -> std::io::Result<Vec<Service>> {
    let found = std::cell::RefCell::new(Found::default());
    ask(time, || found.borrow().missing(kinds), |r| {
        found.borrow_mut().add(r, kinds);
        false
    })?;
    Ok(found.into_inner().all())
}

/// A name in the C locale way avahi-browse -p writes it: \DDD for what isn't a plain letter, number or one of -_.
fn plain(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_".contains(&b) { (b as char).to_string() } else { format!("\\{b:03}") }).collect()
}

/// `avahi-browse -rtp TYPE`: one line for each address (what Files reads to find other computers' shared folders).
pub fn avahi_browse(args: &[String]) -> Result<(), String> {
    let kind = args.iter().find(|a| a.starts_with('_')).ok_or("avahi-browse -rtp TYPE (like _smb._tcp)")?;
    for s in browse(&[kind], Duration::from_secs(3)).map_err(|e| e.to_string())? {
        let txt: String = s.txt.iter().map(|(k, v)| format!(" \"{k}={v}\"")).collect();
        for a in &s.addrs {
            println!("=;*;{};{};{};local;{};{a};{};{}", if a.is_ipv4() { "IPv4" } else { "IPv6" }, plain(&instance(&s.full)), s.kind, s.host, s.port, txt.trim());
        }
    }
    Ok(())
}

/// A network printer the way CUPS wants it (a backend's list: class uri "make and model" "info" "device-id"), when it can
/// be used without a driver: it says which paper formats it takes (pdl) and has an ipp place (rp).
pub fn printer_line(s: &Service) -> Option<String> {
    let t = |k: &str| s.txt.iter().find(|(n, _)| n.eq_ignore_ascii_case(k)).map(|(_, v)| v.as_str()).unwrap_or("");
    let clean = |x: &str| x.chars().map(|c| if c == '"' || c == '\\' || c.is_control() { ' ' } else { c }).collect::<String>().trim().to_string();
    let driverless = ["image/urf", "image/pwg-raster", "application/pdf", "image/jpeg"].iter().any(|f| t("pdl").contains(f)) || !t("URF").is_empty();
    let host = s.host.trim_end_matches('.');
    if !driverless || !host.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b)) || s.port == 0 {
        return None;
    }
    let rp = if t("rp").is_empty() { "ipp/print" } else { t("rp").trim_start_matches('/') };
    let rp: String = rp.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_./".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
    let info = clean(&instance(&s.full));
    let model = [t("ty"), t("product").trim_matches(['(', ')'])].into_iter().map(clean).find(|m| !m.is_empty()).unwrap_or(info.clone());
    let (mfg, mdl) = (clean(t("usb_MFG")), clean(t("usb_MDL")));
    let id = if mfg.is_empty() || mdl.is_empty() { model.split_once(' ').map(|(a, b)| format!("MFG:{a};MDL:{b};CMD:PWGRaster;")).unwrap_or_default() } else { format!("MFG:{mfg};MDL:{mdl};CMD:PWGRaster;") };
    let place = clean(t("note"));
    Some(format!("network {}://{host}:{}/{rp} \"{model}\" \"{info}\" \"{id}\" \"{place}\"", if s.kind.starts_with("_ipps") { "ipps" } else { "ipp" }, s.port))
}

/// Printers on a USB cable, as CUPS wants them, from the list usb-printers keeps ([{"name":"HP DeskJet","maker":"HP","model":"DeskJet","port":60000}]).
/// Read by hand: this file is also in the C library's name lookup, which has no JSON.
pub fn usb_printers(list: &str) -> Vec<String> {
    let clean = |x: &str| x.chars().map(|c| if c == '"' || c == '\\' || c == ';' || c == ':' || c.is_control() { ' ' } else { c }).collect::<String>().trim().to_string();
    let word = |o: &str, k: &str| -> String {
        let Some(rest) = o.split_once(&format!("\"{k}\":")).map(|x| x.1) else { return String::new() };
        let Some(r) = rest.strip_prefix('"') else { return rest.split([',', '}']).next().unwrap_or("").trim().to_string() };
        let (mut out, mut it) = (String::new(), r.chars());
        while let Some(c) = it.next() {
            match c {
                '"' => break,
                '\\' => out.extend(it.next()),
                c => out.push(c),
            }
        }
        out
    };
    list.split_inclusive('}').filter(|o| o.contains("\"port\":")).filter_map(|o| {
        let port: u16 = word(o, "port").parse().ok()?;
        let (name, maker, model) = (clean(&word(o, "name")), clean(&word(o, "maker")), clean(&word(o, "model")));
        Some(format!("direct ipp://localhost:{port}/ipp/print \"{name}\" \"{name} (USB)\" \"MFG:{};MDL:{};CMD:PWGRaster;\" \"\"", if maker.is_empty() { "USB" } else { &maker }, if model.is_empty() { "Printer" } else { &model }))
    }).collect()
}

/// CUPS's own helper asks every backend for its printers: this one's are the network's. One that has both kinds of place is
/// listed once, with the safer.
pub fn cups_backend(args: &[String]) -> Result<(), String> {
    if !args.is_empty() {
        return Err("this only finds printers; ipp prints".into());
    }
    // On a USB cable first (programs/handy: usb-printers gives each a door on this PC).
    usb_printers(&std::fs::read_to_string("/run/hearth/usb-printers.json").unwrap_or_default()).iter().for_each(|l| println!("{l}"));
    let mut seen = BTreeSet::new();
    let mut all = browse(&["_ipps._tcp", "_ipp._tcp"], Duration::from_secs(4)).map_err(|e| e.to_string())?;
    all.sort_by_key(|s| !s.kind.starts_with("_ipps"));
    for s in all {
        if let Some(l) = printer_line(&s) {
            if seen.insert(instance(&s.full)) {
                println!("{l}");
            }
        }
    }
    Ok(())
}

/// What a PC that shares folders says about itself: the answers to one message's questions, for `host` (without .local).
fn about_me(b: &[u8], host: &str, me: &[Ipv4Addr]) -> Vec<(String, u16, Vec<u8>)> {
    let (mine, kind, all) = (format!("{host}.local"), "_smb._tcp.local", "_services._dns-sd._udp.local");
    let full = format!("{}.{kind}", escape(host.as_bytes()));
    let mut out = Vec::new();
    if b.len() < 12 || b[2] & 0x80 != 0 {
        return out;
    }
    let mut i = 12;
    let name = |n: &str| {
        let mut d = Vec::new();
        put_name(&mut d, n);
        d
    };
    let srv = || {
        let mut d = vec![0, 0, 0, 0];
        d.extend(445u16.to_be_bytes());
        put_name(&mut d, &mine);
        d
    };
    for _ in 0..u16_at(b, 4).unwrap_or(0).min(64) {
        let Some((q, at)) = name_at(b, i) else { break };
        i = at + 4;
        let any = u16_at(b, at) == Some(255);
        let k = |want: u16| any || u16_at(b, at) == Some(want);
        if k(PTR) && q.eq_ignore_ascii_case(kind) {
            out.push((q, PTR, name(&full)));
            // The rest comes along, so nobody has to ask again.
            out.push((full.clone(), SRV, srv()));
            out.push((full.clone(), TXT, vec![0]));
            me.iter().for_each(|a| out.push((mine.clone(), A, a.octets().to_vec())));
        } else if k(PTR) && q.eq_ignore_ascii_case(all) {
            out.push((q, PTR, name(kind)));
        } else if q.eq_ignore_ascii_case(&full) {
            if k(SRV) {
                out.push((full.clone(), SRV, srv()));
            }
            if k(TXT) {
                out.push((full.clone(), TXT, vec![0]));
            }
        } else if k(A) && q.eq_ignore_ascii_case(&mine) {
            me.iter().for_each(|a| out.push((mine.clone(), A, a.octets().to_vec())));
        }
    }
    out
}

fn reply(records: Vec<(String, u16, Vec<u8>)>) -> Vec<u8> {
    let mut out = vec![0, 0, 0x84, 0, 0, 0, 0, records.len() as u8, 0, 0, 0, 0];
    for (q, k, d) in records {
        put_name(&mut out, &q);
        out.extend(k.to_be_bytes());
        out.extend([0, 1, 0, 0, 0, 120]);
        out.extend((d.len() as u16).to_be_bytes());
        out.extend(d);
    }
    out
}

/// `hearth-sys share-name PIDFILE`: while this PC shares folders, its name (NAME.local) and that it shares are answered on the home
/// network, so other PCs, Macs and phones find it. Ends when the program in PIDFILE (Samba) has ended; nothing else runs it.
pub fn share_name(args: &[String]) -> Result<(), String> {
    let [pid] = args else { return Err("share-name PIDFILE".into()) };
    let sharing = || std::fs::read_to_string(pid).ok().and_then(|p| p.trim().parse::<u32>().ok()).is_some_and(|p| std::path::Path::new(&format!("/proc/{p}")).exists());
    let begun = Instant::now();
    while !sharing() {
        if begun.elapsed() > Duration::from_secs(30) {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    let mut b = vec![0u8; 9000];
    while sharing() {
        // Made anew when the networks change (another address, a cable plugged in).
        let (s, all) = socket().map_err(|e| e.to_string())?;
        let known: Vec<_> = all.iter().map(|x| (x.1, x.2)).collect();
        s.set_read_timeout(Some(Duration::from_secs(20))).map_err(|e| e.to_string())?;
        let me: Vec<Ipv4Addr> = all.iter().map(|x| x.2).collect();
        let mut looked = Instant::now();
        loop {
            if looked.elapsed() > Duration::from_secs(20) {
                looked = Instant::now();
                if !sharing() || interfaces().iter().map(|x| (x.1, x.2)).collect::<Vec<_>>() != known {
                    break;
                }
            }
            let Ok((n, from)) = s.recv_from(&mut b) else { continue };
            let host = std::fs::read_to_string("/proc/sys/kernel/hostname").unwrap_or_default().trim().split('.').next().unwrap_or("").to_string();
            let records = about_me(&b[..n], &host, &me);
            if host.is_empty() || records.is_empty() {
                continue;
            }
            // Somebody asking from a port of their own gets the answer there too (RFC 6762, 6.7).
            if from.port() != PORT {
                let mut m = reply(records.clone());
                m[..2].copy_from_slice(&b[..2]);
                let _ = s.send_to(&m, from);
            }
            send(&s, &all, &reply(records));
        }
    }
    Ok(())
}

/// For the checks only: answers for a pretend printer (NAME PORT) until it's ended, as a real one's own announcing does; with a third
/// word (_uscan._tcp) for a pretend scanner.
pub fn pretend(args: &[String]) -> Result<(), String> {
    let (name, port, scans) = match args {
        [n, p] => (n, p, false),
        [n, p, k] => (n, p, k == "_uscan._tcp"),
        _ => return Err("pretend-printer NAME PORT [_uscan._tcp]".into()),
    };
    let port: u16 = port.parse().map_err(|_| "a port")?;
    let (s, all) = socket().map_err(|e| e.to_string())?;
    let me = all.first().ok_or("no network")?.2;
    let kind = if scans { "_uscan._tcp.local" } else { "_ipp._tcp.local" };
    let (host, full) = (if scans { "street-scanner.local" } else { "street-printer.local" }, format!("{}.{kind}", escape(name.as_bytes())));
    let mut b = vec![0u8; 9000];
    loop {
        let (n, _) = s.recv_from(&mut b).map_err(|e| e.to_string())?;
        if n < 12 || b[2] & 0x80 != 0 {
            continue;
        }
        let mut i = 12;
        let mut records: Vec<(String, u16, Vec<u8>)> = Vec::new();
        for _ in 0..u16_at(&b, 4).unwrap_or(0) {
            let Some((q, at)) = name_at(&b[..n], i) else { break };
            i = at + 4;
            let kind_asked = u16_at(&b[..n], at).unwrap_or(0);
            let mut d = Vec::new();
            match kind_asked {
                PTR if q.eq_ignore_ascii_case(kind) => put_name(&mut d, &full),
                SRV if q == full => {
                    d.extend([0, 0, 0, 0]);
                    d.extend(port.to_be_bytes());
                    put_name(&mut d, host);
                }
                TXT if q == full => {
                    let t: &[&str] = if scans { &["txtvers=1", "rs=eSCL", "ty=Pretend Scan 3", "pdl=image/jpeg"] } else { &["txtvers=1", "rp=ipp/print", "ty=Pretend Office 9", "pdl=application/pdf,image/pwg-raster,image/urf", "note=Den"] };
                    for t in t {
                        d.push(t.len() as u8);
                        d.extend(t.bytes());
                    }
                }
                A if q.eq_ignore_ascii_case(host) => d.extend(me.octets()),
                _ => continue,
            }
            records.push((q, kind_asked, d));
        }
        if !records.is_empty() {
            send(&s, &all, &reply(records));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(name: &str, kind: u16, d: &[u8]) -> Vec<u8> {
        let mut b = Vec::new();
        put_name(&mut b, name);
        b.extend(kind.to_be_bytes());
        b.extend([0, 1, 0, 0, 0, 120]);
        b.extend((d.len() as u16).to_be_bytes());
        b.extend(d);
        b
    }
    fn message(records: &[Vec<u8>]) -> Vec<u8> {
        let mut b = vec![0, 0, 0x84, 0, 0, 0, 0, records.len() as u8, 0, 0, 0, 0];
        records.iter().for_each(|r| b.extend(r));
        b
    }

    #[test]
    fn a_printer_with_dots_in_its_name() {
        let full = "HP LaserJet 4\\.0 (Den)._ipp._tcp.local";
        let mut p = Vec::new();
        put_name(&mut p, full);
        let mut srv = vec![0, 0, 0, 0, 2, 119];
        put_name(&mut srv, "HP123.local");
        let txt: Vec<u8> = ["rp=ipp/print", "ty=HP LaserJet 4.0", "pdl=application/pdf,image/urf", "Color=T"].iter().flat_map(|t| std::iter::once(t.len() as u8).chain(t.bytes())).collect();
        let m = message(&[record("_ipp._tcp.local", PTR, &p), record(full, SRV, &srv), record(full, TXT, &txt), record("hp123.local", A, &[192, 168, 1, 9])]);
        let mut f = Found::default();
        for r in answers(&m) {
            f.add(r, &["_ipp._tcp"]);
        }
        assert_eq!(f.missing(&["_ipp._tcp"]).len(), 1, "only the list itself is asked again");
        let all = f.all();
        assert_eq!(all.len(), 1);
        assert_eq!((instance(&all[0].full).as_str(), all[0].port), ("HP LaserJet 4.0 (Den)", 631));
        assert_eq!(all[0].addrs.iter().next().unwrap().to_string(), "192.168.1.9");
        assert_eq!(printer_line(&all[0]).unwrap(), "network ipp://HP123.local:631/ipp/print \"HP LaserJet 4.0\" \"HP LaserJet 4.0 (Den)\" \"MFG:HP;MDL:LaserJet 4.0;CMD:PWGRaster;\" \"\"");
    }

    #[test]
    fn a_network_answers_for_its_own_names() {
        let r = [route("hearth0", "server 10.77.0.3:5354\nnames ~hearth\n"), route("exit0", "server 10.77.0.9:5354\nnames ~.\n"), route("half0", "names ~x\n")];
        assert_eq!(server_for("desk.hearth", &r).unwrap().to_string(), "10.77.0.3:5354");
        assert_eq!(server_for("example.com", &r).unwrap().to_string(), "10.77.0.9:5354");
        assert!(server_for("example.com", &r[..1]).is_none() && server_for("nothearth", &r[..1]).is_none() && server_for("a.x", &r[2..]).is_none());
        // A server of our own that knows one name.
        let s = UdpSocket::bind("127.0.0.1:0").unwrap();
        let at = s.local_addr().unwrap();
        let t = std::thread::spawn(move || {
            let mut b = [0u8; 512];
            let (_, from) = s.recv_from(&mut b).unwrap();
            let mut m = message(&[record("desk.hearth", A, &[10, 77, 0, 4])]);
            m[..2].copy_from_slice(&b[..2]);
            s.send_to(&m, from).unwrap();
        });
        assert_eq!(ask_server(at, "desk.hearth", &[A], Duration::from_secs(3)).unwrap(), ["10.77.0.4".parse::<IpAddr>().unwrap()]);
        t.join().unwrap();
    }

    #[test]
    fn made_up_messages_do_no_harm() {
        // A name that points at itself, one that points ahead, one cut off, a length past the end.
        for tail in [&[0xC0u8, 12][..], &[0xC0, 14, 0], &[5, b'a'], &[0, 0, 1, 0, 1, 0, 0, 0, 1, 255, 255]] {
            let mut b = vec![0, 0, 0x84, 0, 0, 0, 0, 1, 0, 0, 0, 0];
            b.extend(tail);
            assert!(answers(&b).is_empty(), "{tail:?}");
        }
        assert!(answers(&[]).is_empty() && answers(&[0; 5]).is_empty());
        assert!(answers(&question(&[("a.local".into(), A)])).is_empty(), "a question isn't an answer");
        let mut s = Service { host: "x.local/$(reboot)".into(), port: 631, kind: "_ipp._tcp".into(), ..Default::default() };
        s.txt.insert("pdl".into(), "image/urf".into());
        assert!(printer_line(&s).is_none(), "a host name that isn't one");
        s.host = "x.local".into();
        s.txt.insert("ty".into(), "Evil\" \"x\n".into());
        assert_eq!(printer_line(&s).unwrap().lines().count(), 1);
        assert!(!printer_line(&s).unwrap().contains("Evil\""));
    }

    #[test]
    fn a_printer_on_a_cable() {
        let l = usb_printers(r#"[{"maker":"HP","model":"DeskJet \"3700\"","name":"HP DeskJet \"3700\"","port":60000},{"maker":"","model":"Printer","name":"Printer","port":60001}]"#);
        assert_eq!(l[0], "direct ipp://localhost:60000/ipp/print \"HP DeskJet  3700\" \"HP DeskJet  3700 (USB)\" \"MFG:HP;MDL:DeskJet  3700;CMD:PWGRaster;\" \"\"");
        assert_eq!(l.len(), 2);
        assert!(usb_printers("").is_empty() && usb_printers("[]").is_empty() && usb_printers("[{\"port\":\"x").is_empty());
    }

    #[test]
    fn a_pc_that_shares_is_found() {
        let me = [Ipv4Addr::new(192, 168, 1, 7)];
        let ask = |n: &str, k: u16| about_me(&question(&[(n.into(), k)]), "Living-Room", &me);
        let mut f = Found::default();
        for r in answers(&reply(ask("_smb._tcp.local", PTR))) {
            f.add(r, &["_smb._tcp"]);
        }
        let all = f.all();
        assert_eq!((all.len(), all[0].host.as_str(), all[0].port), (1, "Living-Room.local", 445));
        assert_eq!(all[0].addrs.iter().next().unwrap().to_string(), "192.168.1.7");
        assert_eq!(ask("living-room.local", A).len(), 1);
        assert!(ask("other.local", A).is_empty() && ask("_ipp._tcp.local", PTR).is_empty() && about_me(&[0; 5], "x", &me).is_empty());
        assert!(about_me(&reply(ask("_smb._tcp.local", PTR)), "Living-Room", &me).is_empty(), "an answer isn't a question");
    }

    #[test]
    fn names_as_avahi_writes_them() {
        assert_eq!(plain("NAS (Den)"), "NAS\\032\\040Den\\041");
        assert_eq!(labels("a\\.b.c.local"), ["a.b", "c", "local"]);
    }
}
