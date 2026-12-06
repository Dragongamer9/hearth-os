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
//! From the UI: net.status, net.set {on}.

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

struct Net {
    stop: AtomicBool,
    to_tun: std::sync::mpsc::Sender<Vec<u8>>,
    conns: Mutex<HashMap<String, Connection>>,
    dialing: Mutex<HashSet<String>>,
    sent: AtomicU64,
    got: AtomicU64,
}

fn slot() -> &'static Mutex<Option<Arc<Net>>> {
    static S: OnceLock<Mutex<Option<Arc<Net>>>> = OnceLock::new();
    S.get_or_init(|| Mutex::new(None))
}

fn running() -> Option<Arc<Net>> {
    crate::lock(slot()).clone()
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
        let net = Arc::new(Net { stop: AtomicBool::new(false), to_tun, conns: Mutex::new(HashMap::new()), dialing: Mutex::new(HashSet::new()), sent: AtomicU64::new(0), got: AtomicU64::new(0) });
        let n2 = net.clone();
        std::thread::Builder::new().name("hearth-net-read".into()).spawn(move || read_loop(tun, n2, tx)).map_err(|e| e.to_string())?;
        // Ends by itself once the network is off and its last connection has closed (nothing sends to it any more).
        std::thread::Builder::new().name("hearth-net-write".into()).spawn(move || { for p in from_peers { let _ = tun_w.write(&p); } }).map_err(|e| e.to_string())?;
        *crate::lock(slot()) = Some(net.clone());
        let node = self.clone();
        tokio::spawn(async move {
            while let Some(p) = rx.recv().await {
                node.net_out(&net, p);
            }
        });
        eprintln!("hearth-link: network: on, this device is {} ({dev})", self.net_addr());
        Ok(())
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

    /// At Hearth Link's start, when the network is on: started now, or as soon as its device is there (root makes it
    /// once per start, which can be a moment after Hearth Link). Stops trying when it's turned off.
    pub fn net_boot(self: &Arc<Self>) {
        let n = self.clone();
        tokio::spawn(async move {
            let mut said = false;
            while crate::lock(&n.cfg).network && running().is_none() {
                if let Err(e) = n.net_start() {
                    if !said {
                        eprintln!("hearth-link: network: {e}; trying again every 15 seconds");
                        said = true;
                    }
                }
                tokio::time::sleep(Duration::from_secs(15)).await;
            }
        });
    }

    /// A packet leaving this device: to the one of your own devices whose address it's for (anything else is dropped:
    /// only your devices are on this network).
    fn net_out(self: &Arc<Self>, net: &Arc<Net>, p: Vec<u8>) {
        let Some((src, dst)) = ends(&p) else { return };
        if src != self.net_addr() || p.len() > MTU + 100 {
            return;
        }
        let Some(id) = crate::lock(&self.peers).mine().find(|x| addr_of_id(&x.id) == dst).map(|x| x.id.clone()) else { return };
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
            while let Ok(d) = conn.read_datagram().await {
                if net.stop.load(Ordering::Relaxed) {
                    break;
                }
                if may_come_in(&d, theirs, me) {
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

    /// For Settings: on or not, really running or not, whether the device is there, this device's address, and your
    /// devices with theirs.
    pub fn net_status(&self) -> Value {
        let on = crate::lock(&self.cfg).network;
        let net = running();
        let list: Vec<(String, String)> = crate::lock(&self.peers).mine().map(|p| (p.id.clone(), p.name.clone())).collect();
        let peers: Vec<Value> = list
            .into_iter()
            .map(|(id, name)| {
                let connected = net.as_ref().map(|n| crate::lock(&n.conns).get(&id).map(|c| c.close_reason().is_none()).unwrap_or(false)).unwrap_or(false);
                json!({"id": id, "name": name, "address": addr_of_id(&id).to_string(), "connected": connected})
            })
            .collect();
        json!({"on": on, "running": net.is_some(), "device": std::path::Path::new("/sys/class/net").join(device()).exists(), "name": device(),
               "address": self.net_addr().to_string(), "range": "10.77.0.0/16", "mtu": MTU, "peers": peers,
               "sent": net.as_ref().map(|n| n.sent.load(Ordering::Relaxed)).unwrap_or(0), "got": net.as_ref().map(|n| n.got.load(Ordering::Relaxed)).unwrap_or(0)})
    }

    /// net.status, net.set {on}. Turning it on is only remembered once it really started (a setting never says on
    /// while nothing runs); turning it off always is.
    pub(crate) fn net_command(self: &Arc<Self>, cmd: &str, a: &Value) -> Result<Value, String> {
        match cmd {
            "net.status" => Ok(self.net_status()),
            "net.set" => {
                let on = a["on"].as_bool().ok_or("on: true or false")?;
                if on {
                    self.net_start()?;
                } else {
                    self.net_stop();
                }
                let mut c = crate::lock(&self.cfg).clone();
                if c.network != on {
                    c.network = on;
                    c.save(&self.dir)?;
                    *crate::lock(&self.cfg) = c;
                }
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
}
