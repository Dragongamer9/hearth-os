//! The network (ws2_32): Windows' sockets are Linux's with other numbers for the same things. A socket is a file like the others here, so it can be
//! read and written as one too.

use std::{fs::File, net::{Ipv4Addr, Ipv6Addr}, os::fd::{AsRawFd, FromRawFd, RawFd}, sync::Mutex, time::Duration};

use crate::{facts, file::Open, k32::{self, Thing}, later, sync, win::*};

const BAD_ARG: u32 = facts::WSAEINVAL;
const NO_SOCKET: u32 = facts::WSAENOTSOCK;
const NOT_NOW: u32 = facts::WSAEWOULDBLOCK;

/// A 32 bit program's addresses and sockets are 4 bytes.
fn old() -> bool { crate::old::on() }
unsafe fn long_at(p: usize, i: usize) -> usize { if old() { *(p as *const u32).add(i) as i32 as isize as usize } else { *(p as *const usize).add(i) } }
unsafe fn set_long(p: usize, i: usize, v: usize) { if old() { *(p as *mut u32).add(i) = v as u32 } else { *(p as *mut usize).add(i) = v } }

fn said() -> u32 {
    match std::io::Error::last_os_error().raw_os_error().unwrap_or(0) {
        libc::EINTR => facts::WSAEINTR, libc::EBADF => facts::WSAENOTSOCK, libc::EACCES | libc::EPERM => facts::WSAEACCES, libc::EFAULT => facts::WSAEFAULT, libc::EINVAL => BAD_ARG, libc::EMFILE | libc::ENFILE => facts::WSAEMFILE, libc::EAGAIN => NOT_NOW, libc::EINPROGRESS => NOT_NOW, libc::EALREADY => facts::WSAEALREADY, libc::ENOTSOCK => NO_SOCKET,
        libc::EDESTADDRREQ => facts::WSAEDESTADDRREQ, libc::EMSGSIZE => facts::WSAEMSGSIZE, libc::EPROTOTYPE => facts::WSAEPROTOTYPE, libc::ENOPROTOOPT => facts::WSAENOPROTOOPT, libc::EPROTONOSUPPORT => facts::WSAEPROTONOSUPPORT, libc::ESOCKTNOSUPPORT => facts::WSAESOCKTNOSUPPORT, libc::EOPNOTSUPP => facts::WSAEOPNOTSUPP, libc::EAFNOSUPPORT => facts::WSAEAFNOSUPPORT, libc::EADDRINUSE => facts::WSAEADDRINUSE, libc::EADDRNOTAVAIL => facts::WSAEADDRNOTAVAIL,
        libc::ENETDOWN => facts::WSAENETDOWN, libc::ENETUNREACH => facts::WSAENETUNREACH, libc::ENETRESET => facts::WSAENETRESET, libc::ECONNABORTED => facts::WSAECONNABORTED, libc::ECONNRESET | libc::EPIPE => facts::WSAECONNRESET, libc::ENOBUFS | libc::ENOMEM => facts::WSAENOBUFS, libc::EISCONN => facts::WSAEISCONN, libc::ENOTCONN => facts::WSAENOTCONN, libc::ESHUTDOWN => facts::WSAESHUTDOWN, libc::ETIMEDOUT => facts::WSAETIMEDOUT, libc::ECONNREFUSED => facts::WSAECONNREFUSED, libc::EHOSTDOWN => facts::WSAEHOSTDOWN, libc::EHOSTUNREACH => facts::WSAEHOSTUNREACH, _ => BAD_ARG,
    }
}
fn fd(s: Handle) -> Option<RawFd> { match k32::get(s).as_deref() { Some(Thing::File(f)) => Some(f.file.as_raw_fd()), _ => { set_error(NO_SOCKET); None } } }
/// -1 with the reason kept, or what it says.
fn or_bad(r: isize) -> i32 { if r < 0 { set_error(said()); -1 } else { r as i32 } }
fn family(f: i32) -> i32 { if f == 23 { libc::AF_INET6 } else { f } }
fn family_back(f: i32) -> i32 { if f == libc::AF_INET6 { 23 } else { f } }

/// An address is the same but for the number of its family.
unsafe fn to_linux(a: *const u8, n: i32) -> Option<([u8; 128], u32)> { if a.is_null() || !(2..=128).contains(&n) { set_error(facts::WSAEFAULT); return None } let mut b = [0u8; 128]; std::ptr::copy_nonoverlapping(a, b.as_mut_ptr(), n as usize); let f = family(u16::from_le_bytes([b[0], b[1]]) as i32) as u16; b[..2].copy_from_slice(&f.to_le_bytes()); Some((b, n as u32)) }
unsafe fn to_windows(b: &[u8; 128], n: u32, a: *mut u8, room: *mut i32) -> bool { if a.is_null() || room.is_null() { return true } if (*room as u32) < n { set_error(facts::WSAEFAULT); return false } let mut b = *b; if n >= 2 { let f = family_back(u16::from_le_bytes([b[0], b[1]]) as i32) as u16; b[..2].copy_from_slice(&f.to_le_bytes()); } std::ptr::copy_nonoverlapping(b.as_ptr(), a, n as usize); *room = n as i32; true }
fn in_words(b: &[u8; 128], port: bool) -> Option<String> {
    let p = u16::from_be_bytes([b[2], b[3]]);
    match u16::from_le_bytes([b[0], b[1]]) as i32 { libc::AF_INET => { let a = Ipv4Addr::new(b[4], b[5], b[6], b[7]); Some(if port && p != 0 { format!("{a}:{p}") } else { a.to_string() }) } libc::AF_INET6 => { let a = Ipv6Addr::from(<[u8; 16]>::try_from(&b[8..24]).ok()?); Some(if port && p != 0 { format!("[{a}]:{p}") } else { a.to_string() }) } _ => None }
}

/// Which setting: Windows' two numbers to Linux'. None for one there's nothing like.
/// Until one of them has something, or the time is over: also when the thread was stopped meanwhile.
fn poll(p: &mut [libc::pollfd], ms: i32) -> i32 {
    let end = std::time::Instant::now() + std::time::Duration::from_millis(ms.max(0) as u64);
    loop {
        let left = if ms < 0 { -1 } else { end.saturating_duration_since(std::time::Instant::now()).as_millis() as i32 };
        let r = unsafe { libc::poll(p.as_mut_ptr(), p.len() as _, left) };
        if r >= 0 || std::io::Error::last_os_error().kind() != std::io::ErrorKind::Interrupted { return r }
    }
}
fn setting(level: i32, name: i32) -> Option<(i32, i32)> {
    // (the numbers of the protocols are the internet's own, the same everywhere)
    const IP: u32 = libc::IPPROTO_IP as u32;
    const TCP: u32 = libc::IPPROTO_TCP as u32;
    const IPV6: u32 = libc::IPPROTO_IPV6 as u32;
    Some(match (level as u32, name as u32) {
        (facts::SOL_SOCKET, facts::SO_REUSEADDR) => (libc::SOL_SOCKET, libc::SO_REUSEADDR), (facts::SOL_SOCKET, facts::SO_KEEPALIVE) => (libc::SOL_SOCKET, libc::SO_KEEPALIVE), (facts::SOL_SOCKET, facts::SO_BROADCAST) => (libc::SOL_SOCKET, libc::SO_BROADCAST), (facts::SOL_SOCKET, facts::SO_LINGER) => (libc::SOL_SOCKET, libc::SO_LINGER), (facts::SOL_SOCKET, facts::SO_OOBINLINE) => (libc::SOL_SOCKET, libc::SO_OOBINLINE),
        (facts::SOL_SOCKET, facts::SO_SNDBUF) => (libc::SOL_SOCKET, libc::SO_SNDBUF), (facts::SOL_SOCKET, facts::SO_RCVBUF) => (libc::SOL_SOCKET, libc::SO_RCVBUF), (facts::SOL_SOCKET, facts::SO_SNDTIMEO) => (libc::SOL_SOCKET, libc::SO_SNDTIMEO), (facts::SOL_SOCKET, facts::SO_RCVTIMEO) => (libc::SOL_SOCKET, libc::SO_RCVTIMEO), (facts::SOL_SOCKET, facts::SO_ERROR) => (libc::SOL_SOCKET, libc::SO_ERROR), (facts::SOL_SOCKET, facts::SO_TYPE) => (libc::SOL_SOCKET, libc::SO_TYPE), (facts::SOL_SOCKET, facts::SO_ACCEPTCONN) => (libc::SOL_SOCKET, libc::SO_ACCEPTCONN),
        (TCP, facts::TCP_NODELAY) => (libc::IPPROTO_TCP, libc::TCP_NODELAY), (TCP, facts::TCP_KEEPIDLE) => (libc::IPPROTO_TCP, libc::TCP_KEEPIDLE), (TCP, facts::TCP_KEEPCNT) => (libc::IPPROTO_TCP, libc::TCP_KEEPCNT), (TCP, facts::TCP_KEEPINTVL) => (libc::IPPROTO_TCP, libc::TCP_KEEPINTVL),
        (IP, facts::IP_TOS) => (libc::IPPROTO_IP, libc::IP_TOS), (IP, facts::IP_TTL) => (libc::IPPROTO_IP, libc::IP_TTL), (IP, facts::IP_MULTICAST_IF) => (libc::IPPROTO_IP, libc::IP_MULTICAST_IF), (IP, facts::IP_MULTICAST_TTL) => (libc::IPPROTO_IP, libc::IP_MULTICAST_TTL), (IP, facts::IP_MULTICAST_LOOP) => (libc::IPPROTO_IP, libc::IP_MULTICAST_LOOP), (IP, facts::IP_ADD_MEMBERSHIP) => (libc::IPPROTO_IP, libc::IP_ADD_MEMBERSHIP), (IP, facts::IP_DROP_MEMBERSHIP) => (libc::IPPROTO_IP, libc::IP_DROP_MEMBERSHIP),
        (IPV6, facts::IPV6_UNICAST_HOPS) => (libc::IPPROTO_IPV6, libc::IPV6_UNICAST_HOPS), (IPV6, facts::IPV6_V6ONLY) => (libc::IPPROTO_IPV6, libc::IPV6_V6ONLY), (IPV6, facts::IPV6_MULTICAST_HOPS) => (libc::IPPROTO_IPV6, libc::IPV6_MULTICAST_HOPS), (IPV6, facts::IPV6_MULTICAST_LOOP) => (libc::IPPROTO_IPV6, libc::IPV6_MULTICAST_LOOP), (IPV6, facts::IPV6_ADD_MEMBERSHIP) => (libc::IPPROTO_IPV6, libc::IPV6_ADD_MEMBERSHIP), (IPV6, facts::IPV6_DROP_MEMBERSHIP) => (libc::IPPROTO_IPV6, libc::IPV6_DROP_MEMBERSHIP),
        _ => return None,
    })
}
unsafe fn new(f: i32, kind: i32, proto: i32, later: bool) -> Handle { let s = libc::socket(family(f), kind | libc::SOCK_CLOEXEC, proto); if s < 0 { set_error(said()); return BAD } give(s, later) }
unsafe fn give(s: RawFd, later: bool) -> Handle { let h = k32::add(Thing::File(Open::of(File::from_raw_fd(s), Default::default()).but(|o| o.later = later))); k32::leave_to(h, true); h }
fn flags(f: i32) -> i32 { (if f & 1 != 0 { libc::MSG_OOB } else { 0 }) | if f & 2 != 0 { libc::MSG_PEEK } else { 0 } | if f & 4 != 0 { libc::MSG_DONTROUTE } else { 0 } | if f & 8 != 0 { libc::MSG_WAITALL } else { 0 } | libc::MSG_NOSIGNAL }

// ---- events for sockets (WSAEventSelect): one thread of ours looks at all of them, and says each thing once until the program has done something about it
const READ: u32 = facts::FD_READ;
const WRITE: u32 = facts::FD_WRITE;
const COME: u32 = facts::FD_ACCEPT;
const THERE: u32 = facts::FD_CONNECT;
const GONE: u32 = facts::FD_CLOSE;
/// `to`: a window that wants it as a message instead (WSAAsyncSelect).
struct Look { socket: Handle, event: Handle, to: Option<(Handle, u32)>, want: u32, had: u32, said: u32, errors: [i32; 10], listens: bool, joined: bool }
static LOOKS: Mutex<Vec<Look>> = Mutex::new(Vec::new());
/// The program has read, written or taken somebody: that can be said again.
fn again(s: Handle, what: u32) { if let Ok(mut l) = LOOKS.lock() { for x in l.iter_mut().filter(|x| x.socket == s) { x.had &= !what; } } }
fn looker() {
    loop {
        {
            let mut all = LOOKS.lock().unwrap();
            all.retain(|l| k32::get(l.socket).is_some());
            if all.is_empty() { drop(all); std::thread::sleep(Duration::from_millis(20)); continue }
            for l in all.iter_mut() {
                let t = k32::get(l.socket);
                let Some(Thing::File(f)) = t.as_deref() else { continue };
                let s = f.file.as_raw_fd();
                let mut p = libc::pollfd { fd: s, events: libc::POLLIN | libc::POLLOUT | libc::POLLRDHUP, revents: 0 };
                unsafe { libc::poll(&mut p, 1, 0); }
                let r = p.revents;
                let mut now = 0;
                let mut error = 0;
                if !l.joined && !l.listens && r & (libc::POLLOUT | libc::POLLERR | libc::POLLHUP) != 0 { let (mut e, mut n) = (0i32, 4u32); unsafe { libc::getsockopt(s, libc::SOL_SOCKET, libc::SO_ERROR, &mut e as *mut _ as _, &mut n); } let (mut a, mut k) = ([0u8; 128], 128u32); let on = unsafe { libc::getpeername(s, a.as_mut_ptr() as _, &mut k) } == 0; if e != 0 || on { now |= THERE; l.joined = e == 0; if e != 0 { error = match e { libc::ECONNREFUSED => 10061, libc::ETIMEDOUT => 10060, libc::ENETUNREACH => 10051, libc::EHOSTUNREACH => 10065, _ => 10054 }; } } }
                if r & libc::POLLIN != 0 { now |= if l.listens { COME } else { READ }; }
                if l.joined && r & libc::POLLOUT != 0 { now |= WRITE; }
                if l.joined && r & (libc::POLLRDHUP | libc::POLLHUP | libc::POLLERR) != 0 { let mut b = [0u8]; if unsafe { libc::recv(s, b.as_mut_ptr() as _, 1, libc::MSG_PEEK | libc::MSG_DONTWAIT) } <= 0 { now = now & !READ | GONE; } }
                let fresh = now & l.want & !l.had;
                if fresh == 0 { continue }
                l.had |= fresh;
                l.said |= fresh;
                if fresh & THERE != 0 { l.errors[4] = error; }
                match l.to { Some((h, m)) => for bit in (0..10).map(|i| 1u32 << i).filter(|b| fresh & b != 0) { if crate::user::exists(h) { crate::user::msg::post(h, m, l.socket, (bit | if bit == THERE { error as u32 } else { 0 } << 16) as isize); } }, None => { sync::set(l.event); } }
            }
        }
        std::thread::sleep(Duration::from_millis(4));
    }
}

/// From now on what happens to a socket is said, one way or the other.
unsafe fn look_at(s: Handle, event: Handle, to: Option<(Handle, u32)>, want: u32) -> i32 {
    let Some(d) = fd(s) else { return -1 };
    let f = libc::fcntl(d, libc::F_GETFL);
    libc::fcntl(d, libc::F_SETFL, f | libc::O_NONBLOCK);
    let mut all = LOOKS.lock().unwrap();
    all.retain(|l| l.socket != s);
    if want == 0 { return 0 }
    let (mut listens, mut n) = (0i32, 4u32);
    libc::getsockopt(d, libc::SOL_SOCKET, libc::SO_ACCEPTCONN, &mut listens as *mut _ as _, &mut n);
    let (mut a, mut k) = ([0u8; 128], 128u32);
    let joined = libc::getpeername(d, a.as_mut_ptr() as _, &mut k) == 0;
    all.push(Look { socket: s, event, to, want, had: 0, said: 0, errors: [0; 10], listens: listens != 0, joined });
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| { std::thread::spawn(looker); });
    0
}

/// What was asked about a name, in the way Windows keeps it (addrinfo), each piece in memory of its own.
unsafe fn info(a: &libc::addrinfo, name: usize, next: usize) -> usize {
    let p = libc::calloc(1, 48) as usize;
    for (o, v) in [(0, a.ai_flags & 7), (4, family_back(a.ai_family)), (8, a.ai_socktype), (12, a.ai_protocol)] { *((p + o) as *mut i32) = v; }
    // (from 16 on: how long the address is, the name, the address, the next one)
    set_long(p + 16, 0, a.ai_addrlen as usize);
    set_long(p + 16, 1, name);
    let d = libc::calloc(1, 128) as *mut u8;
    std::ptr::copy_nonoverlapping(a.ai_addr as *const u8, d, a.ai_addrlen as usize);
    *(d as *mut u16) = family_back(*(d as *const u16) as i32) as u16;
    set_long(p + 16, 2, d as usize);
    set_long(p + 16, 3, next);
    p
}
fn gai(e: i32) -> i32 { match e { libc::EAI_AGAIN => 11002, libc::EAI_BADFLAGS => 10022, libc::EAI_FAIL => 11003, libc::EAI_FAMILY => 10047, libc::EAI_MEMORY => 8, libc::EAI_SERVICE => 10109, libc::EAI_SOCKTYPE => 10044, _ => 11001 } }
unsafe fn ask(node: Option<String>, service: Option<String>, hints: *const i32, to: *mut usize, wide_ones: bool) -> i32 {
    *to = 0;
    let c = |t: Option<String>| t.and_then(|t| std::ffi::CString::new(t).ok());
    let (n, s) = (c(node), c(service));
    let mut h: libc::addrinfo = std::mem::zeroed();
    if !hints.is_null() { h.ai_flags = *hints & 7 | if *hints & 8 != 0 { libc::AI_NUMERICSERV } else { 0 } | if *hints & 0x400 != 0 { libc::AI_ADDRCONFIG } else { 0 } | if *hints & 0x800 != 0 { libc::AI_V4MAPPED } else { 0 }; h.ai_family = family(*hints.add(1)); h.ai_socktype = *hints.add(2); h.ai_protocol = *hints.add(3); }
    let mut r = std::ptr::null_mut();
    let e = libc::getaddrinfo(n.as_ref().map_or(std::ptr::null(), |n| n.as_ptr()), s.as_ref().map_or(std::ptr::null(), |n| n.as_ptr()), &h, &mut r);
    if e != 0 { let e = gai(e); set_error(e as u32); return e }
    let mut all = Vec::new();
    let mut p = r;
    while !p.is_null() { if matches!((*p).ai_family, libc::AF_INET | libc::AF_INET6) { all.push(p); } p = (*p).ai_next; }
    let mut next = 0;
    for a in all.into_iter().rev() { let name = if (*a).ai_canonname.is_null() { 0 } else if wide_ones { let t = narrow((*a).ai_canonname as _); let m = libc::malloc(t.len() * 2 + 2) as *mut u16; put(&w(&t), m, t.len() + 1); m as usize } else { libc::strdup((*a).ai_canonname) as usize }; next = info(&*a, name, next); }
    libc::freeaddrinfo(r);
    *to = next;
    0
}
/// (addresses are never below 0)
unsafe fn address(p: usize, i: usize) -> usize { long_at(p + 16, i) & if old() { u32::MAX as usize } else { usize::MAX } }
unsafe fn let_go(mut p: usize) { while p != 0 { let next = address(p, 3); for i in [1, 2] { libc::free(address(p, i) as _); } libc::free(p as _); p = next; } }
/// A HOSTENT, kept for the thread until it asks again.
unsafe fn host(name: &str, family: i32, all: Vec<Vec<u8>>) -> usize {
    thread_local! { static H: std::cell::RefCell<Vec<Box<[usize]>>> = const { std::cell::RefCell::new(Vec::new()) }; }
    let keep = |b: &[u8]| { let mut v = vec![0usize; b.len() / 8 + 1]; std::ptr::copy_nonoverlapping(b.as_ptr(), v.as_mut_ptr() as *mut u8, b.len()); v.into_boxed_slice() };
    H.with(|h| {
        let mut h = h.borrow_mut();
        h.clear();
        let mut list = Vec::new();
        let size = all.first().map_or(4, Vec::len);
        for a in &all { let b = keep(a); list.push(b.as_ptr() as usize); h.push(b); }
        list.push(0);
        let pack = |v: Vec<usize>| if old() { v.chunks(2).map(|c| c[0] & 0xffff_ffff | c.get(1).map_or(0, |h| h << 32)).collect::<Vec<usize>>().into_boxed_slice() } else { v.into_boxed_slice() };
        let (list, none, n) = (pack(list), vec![0usize].into_boxed_slice(), keep(name.as_bytes()));
        let e = pack(vec![n.as_ptr() as usize, none.as_ptr() as usize, (family_back(family) as u16 as usize) | size << 16, list.as_ptr() as usize]);
        let p = e.as_ptr() as usize;
        h.extend([list, none, n, e]);
        p
    })
}
unsafe fn names(a: *const u8, n: i32, flags: i32) -> Result<(String, String), i32> {
    let (b, n) = to_linux(a, n).ok_or(10014)?;
    let (mut h, mut s) = ([0u8; 1025], [0u8; 32]);
    let f = (if flags & 1 != 0 { libc::NI_NOFQDN } else { 0 }) | if flags & 2 != 0 { libc::NI_NUMERICHOST } else { 0 } | if flags & 4 != 0 { libc::NI_NAMEREQD } else { 0 } | if flags & 8 != 0 { libc::NI_NUMERICSERV } else { 0 } | if flags & 16 != 0 { libc::NI_DGRAM } else { 0 };
    let e = libc::getnameinfo(b.as_ptr() as _, n, h.as_mut_ptr() as _, 1025, s.as_mut_ptr() as _, 32, f);
    if e != 0 { let e = gai(e); set_error(e as u32); return Err(e) }
    Ok((narrow(h.as_ptr()), narrow(s.as_ptr())))
}
/// The sockets a program asks about (fd_set: how many, then each), and which of them it's true for.
unsafe fn set_of(p: usize) -> Vec<Handle> { if p == 0 { return Vec::new() } (0..(*(p as *const u32)).min(4096) as usize).map(|i| long_at(p, 1 + i)).collect() }
unsafe fn back(p: usize, v: &[Handle]) { if p == 0 { return } *(p as *mut u32) = v.len() as u32; for (i, h) in v.iter().enumerate() { set_long(p, 1 + i, *h); } }
/// WSABUF: how long, where.
unsafe fn pieces(b: usize, n: u32) -> Vec<libc::iovec> { (0..n as usize).map(|i| { let (len, at) = (long_at(b, i * 2), long_at(b, i * 2 + 1)); libc::iovec { iov_base: if old() { at as u32 as usize } else { at } as _, iov_len: len as u32 as usize } }).collect() }

unsafe fn receive(s: Handle, b: usize, n: u32, got: *mut u32, f: *mut u32, from: *mut u8, room: *mut i32, o: *mut later::Over) -> i32 {
    let Some(d) = fd(s) else { return -1 };
    let fl = flags(if f.is_null() { 0 } else { *f as i32 });
    let iov = pieces(b, n);
    let go = move |d: RawFd, fl: i32| -> (isize, [u8; 128], u32) { let mut a = [0u8; 128]; let mut m: libc::msghdr = std::mem::zeroed(); m.msg_name = a.as_mut_ptr() as _; m.msg_namelen = 128; m.msg_iov = iov.as_ptr() as _; m.msg_iovlen = iov.len(); let r = libc::recvmsg(d, &mut m, fl); (r, a, m.msg_namelen) };
    let r = go(d, fl | if o.is_null() { 0 } else { libc::MSG_DONTWAIT });
    if r.0 < 0 && !o.is_null() && said() == NOT_NOW {
        let t = k32::get(s);
        let Some(Thing::File(open)) = t.as_deref() else { return -1 };
        let all: Vec<(usize, usize)> = pieces(b, n).iter().map(|v| (v.iov_base as usize, v.iov_len)).collect();
        let (t, from, room) = (t.clone(), from as usize, room as usize);
        let e = later::begin(open, o, move |stop| {
            let Some(Thing::File(f)) = t.as_deref() else { return Err(NO_SOCKET) };
            later::until(&f.file, libc::POLLIN, stop)?;
            let v: Vec<libc::iovec> = all.iter().map(|x| libc::iovec { iov_base: x.0 as _, iov_len: x.1 }).collect();
            let mut a = [0u8; 128];
            let mut m: libc::msghdr = std::mem::zeroed();
            (m.msg_name, m.msg_namelen, m.msg_iov, m.msg_iovlen) = (a.as_mut_ptr() as _, 128, v.as_ptr() as _, v.len());
            let r = libc::recvmsg(f.file.as_raw_fd(), &mut m, fl);
            if r < 0 { return Err(said()) }
            to_windows(&a, m.msg_namelen, from as _, room as _);
            Ok(r as usize)
        });
        if let Err(e) = e { set_error(e); }
        return -1;
    }
    again(s, READ);
    if r.0 < 0 { set_error(said()); return -1 }
    if !got.is_null() { *got = r.0 as u32; }
    if !f.is_null() { *f = 0; }
    to_windows(&r.1, r.2, from, room);
    if !o.is_null() { let p = match k32::get(s).as_deref() { Some(Thing::File(f)) => f.port.lock().unwrap().clone(), _ => None }; later::done(o, Ok(r.0 as usize), p); }
    0
}

win! {
    fn WSAStartup(v: u16, d: *mut u8) -> i32 { let text = if old() { 4 } else { 16 }; std::ptr::write_bytes(d, 0, if old() { 400 } else { 408 }); *(d as *mut u16) = v; *(d.add(2) as *mut u16) = 0x202; put(b"WinSock 2.0", d.add(text), 257); put(b"Running", d.add(text + 257), 129); 0 }
    fn WSACleanup() -> i32 { 0 }
    fn WSAGetLastError() -> u32 { last_error() }
    fn WSASetLastError(e: u32) { set_error(e) }
    fn htonl(v: u32) -> u32 { v.swap_bytes() }
    fn ntohl(v: u32) -> u32 { v.swap_bytes() }
    fn htons(v: u16) -> u16 { v.swap_bytes() }
    fn ntohs(v: u16) -> u16 { v.swap_bytes() }
    fn socket(f: i32, k: i32, p: i32) -> Handle { new(f, k, p, true) }
    fn WSASocketA(f: i32, k: i32, p: i32, i: usize, g: u32, how: u32) -> Handle { let s = new(f, k, p, how & 1 != 0); if s != BAD && how & 0x80 != 0 { k32::leave_to(s, false); } s }
    fn WSASocketW(f: i32, k: i32, p: i32, i: usize, g: u32, how: u32) -> Handle { WSASocketA(f, k, p, i, g, how) }
    fn closesocket(s: Handle) -> i32 { if fd(s).is_none() { return -1 } LOOKS.lock().unwrap().retain(|l| l.socket != s); crate::secure::afd::closing(s); k32::close(s); 0 }
    fn bind(s: Handle, a: *const u8, n: i32) -> i32 { let (Some(d), Some((b, n))) = (fd(s), to_linux(a, n)) else { return -1 }; or_bad(libc::bind(d, b.as_ptr() as _, n) as isize) }
    fn listen(s: Handle, n: i32) -> i32 { let Some(d) = fd(s) else { return -1 }; for l in LOOKS.lock().unwrap().iter_mut().filter(|l| l.socket == s) { l.listens = true; } or_bad(libc::listen(d, if n == i32::MAX { 4096 } else { n }) as isize) }
    fn accept(s: Handle, a: *mut u8, n: *mut i32) -> Handle { let Some(d) = fd(s) else { return BAD }; let (mut b, mut k) = ([0u8; 128], 128u32); let c = libc::accept4(d, b.as_mut_ptr() as _, &mut k, libc::SOCK_CLOEXEC); again(s, COME); if c < 0 { set_error(said()); return BAD } to_windows(&b, k, a, n); give(c, true) }
    fn connect(s: Handle, a: *const u8, n: i32) -> i32 { let (Some(d), Some((b, n))) = (fd(s), to_linux(a, n)) else { return -1 }; or_bad(libc::connect(d, b.as_ptr() as _, n) as isize) }
    fn WSAConnect(s: Handle, a: *const u8, n: i32, x: usize, y: usize, z: usize, q: usize) -> i32 { connect(s, a, n) }
    fn shutdown(s: Handle, how: i32) -> i32 { let Some(d) = fd(s) else { return -1 }; or_bad(libc::shutdown(d, how) as isize) }
    fn send(s: Handle, p: usize, n: i32, f: i32) -> i32 { let Some(d) = fd(s) else { return -1 }; let r = or_bad(libc::send(d, p as _, n as usize, flags(f))); if r < 0 && last_error() == NOT_NOW { again(s, WRITE); } r }
    fn recv(s: Handle, p: usize, n: i32, f: i32) -> i32 { let Some(d) = fd(s) else { return -1 }; let r = or_bad(libc::recv(d, p as _, n as usize, flags(f))); again(s, READ); r }
    fn sendto(s: Handle, p: usize, n: i32, f: i32, a: *const u8, k: i32) -> i32 { if a.is_null() { return send(s, p, n, f) } let (Some(d), Some((b, k))) = (fd(s), to_linux(a, k)) else { return -1 }; or_bad(libc::sendto(d, p as _, n as usize, flags(f), b.as_ptr() as _, k)) }
    fn recvfrom(s: Handle, p: usize, n: i32, f: i32, a: *mut u8, k: *mut i32) -> i32 { let Some(d) = fd(s) else { return -1 }; let (mut b, mut m) = ([0u8; 128], 128u32); let r = or_bad(libc::recvfrom(d, p as _, n as usize, flags(f), b.as_mut_ptr() as _, &mut m)); again(s, READ); if r >= 0 { to_windows(&b, m, a, k); } r }
    fn WSASend(s: Handle, b: usize, n: u32, sent: *mut u32, f: u32, o: *mut later::Over, c: usize) -> i32 { WSASendTo(s, b, n, sent, f, std::ptr::null(), 0, o, c) }
    fn WSASendTo(s: Handle, b: usize, n: u32, sent: *mut u32, f: u32, a: *const u8, k: i32, o: *mut later::Over, c: usize) -> i32 {
        if c != 0 { set_error(facts::WSAEOPNOTSUPP); return -1 }
        let Some(d) = fd(s) else { return -1 };
        let v = pieces(b, n);
        let mut m: libc::msghdr = std::mem::zeroed();
        (m.msg_iov, m.msg_iovlen) = (v.as_ptr() as _, v.len());
        let to = if a.is_null() { None } else { match to_linux(a, k) { Some(t) => Some(t), None => return -1 } };
        if let Some((t, k)) = &to { m.msg_name = t.as_ptr() as _; m.msg_namelen = *k; }
        let r = libc::sendmsg(d, &m, flags(f as i32));
        if r < 0 { set_error(said()); if said() == NOT_NOW { again(s, WRITE); } return -1 }
        if !sent.is_null() { *sent = r as u32; }
        if !o.is_null() { let p = match k32::get(s).as_deref() { Some(Thing::File(f)) => f.port.lock().unwrap().clone(), _ => None }; later::done(o, Ok(r as usize), p); }
        0
    }
    fn WSARecv(s: Handle, b: usize, n: u32, got: *mut u32, f: *mut u32, o: *mut later::Over, c: usize) -> i32 { if c != 0 { set_error(facts::WSAEOPNOTSUPP); return -1 } receive(s, b, n, got, f, std::ptr::null_mut(), std::ptr::null_mut(), o) }
    fn WSARecvFrom(s: Handle, b: usize, n: u32, got: *mut u32, f: *mut u32, a: *mut u8, k: *mut i32, o: *mut later::Over, c: usize) -> i32 { if c != 0 { set_error(facts::WSAEOPNOTSUPP); return -1 } receive(s, b, n, got, f, a, k, o) }
    fn WSAGetOverlappedResult(s: Handle, o: *mut later::Over, n: *mut u32, wait: i32, f: *mut u32) -> i32 { if !f.is_null() { *f = 0; } later::GetOverlappedResult(s, o, n, wait) }
    fn getsockname(s: Handle, a: *mut u8, n: *mut i32) -> i32 { let Some(d) = fd(s) else { return -1 }; let (mut b, mut k) = ([0u8; 128], 128u32); if or_bad(libc::getsockname(d, b.as_mut_ptr() as _, &mut k) as isize) < 0 { return -1 } if to_windows(&b, k, a, n) { 0 } else { -1 } }
    fn getpeername(s: Handle, a: *mut u8, n: *mut i32) -> i32 { let Some(d) = fd(s) else { return -1 }; let (mut b, mut k) = ([0u8; 128], 128u32); if or_bad(libc::getpeername(d, b.as_mut_ptr() as _, &mut k) as isize) < 0 { return -1 } if to_windows(&b, k, a, n) { 0 } else { -1 } }
    fn setsockopt(s: Handle, level: i32, name: i32, v: *const u8, n: i32) -> i32 {
        let Some(d) = fd(s) else { return -1 };
        // (only one may have a port: that's how Linux is anyway)
        if (level, name) == (0xffff, !4) { return 0 }
        let Some((l, o)) = setting(level, name) else { set_error(facts::WSAENOPROTOOPT); return -1 };
        let mut b = [0u8; 64];
        let n = (n.max(0) as usize).min(64);
        std::ptr::copy_nonoverlapping(v, b.as_mut_ptr(), n);
        let whole = i32::from_le_bytes([b[0], b[1], b[2], b[3]]);
        let (p, k): (Vec<u8>, usize) = match (level, name) {
            (0xffff, 0x80) => { let a = [u16::from_le_bytes([b[0], b[1]]) as i32, u16::from_le_bytes([b[2], b[3]]) as i32]; (a.iter().flat_map(|v| v.to_le_bytes()).collect(), 8) }
            (0xffff, 0x1005 | 0x1006) => ([(whole / 1000) as i64, (whole % 1000) as i64 * 1000].iter().flat_map(|v| v.to_le_bytes()).collect(), 16),
            _ => (b.to_vec(), n.max(4)),
        };
        or_bad(libc::setsockopt(d, l, o, p.as_ptr() as _, k as u32) as isize)
    }
    fn getsockopt(s: Handle, level: i32, name: i32, v: *mut u8, n: *mut i32) -> i32 {
        let Some(d) = fd(s) else { return -1 };
        let Some((l, o)) = setting(level, name) else { set_error(facts::WSAENOPROTOOPT); return -1 };
        let mut b = [0u8; 64];
        let mut k = 64;
        if or_bad(libc::getsockopt(d, l, o, b.as_mut_ptr() as _, &mut k) as isize) < 0 { return -1 }
        let eight = |o: usize| i64::from_le_bytes(b[o..o + 8].try_into().unwrap());
        let first = i32::from_le_bytes([b[0], b[1], b[2], b[3]]);
        let out: Vec<u8> = match (level, name) { (0xffff, 0x80) => [b[0], b[1], b[4], b[5]].into(), (0xffff, 0x1005 | 0x1006) => ((eight(0) * 1000 + eight(8) / 1000) as i32).to_le_bytes().into(), (0xffff, 0x1007) if first != 0 => { *libc::__errno_location() = first; (said() as i32).to_le_bytes().into() } _ => b[..k as usize].into() };
        if (*n as usize) < out.len() && *n < 1 { set_error(facts::WSAEFAULT); return -1 }
        let m = out.len().min(*n as usize);
        std::ptr::copy_nonoverlapping(out.as_ptr(), v, m);
        *n = m as i32;
        0
    }
    fn ioctlsocket(s: Handle, what: u32, v: *mut u32) -> i32 { let Some(d) = fd(s) else { return -1 }; match what { 0x8004_667e => { let f = libc::fcntl(d, libc::F_GETFL); or_bad(libc::fcntl(d, libc::F_SETFL, if *v != 0 { f | libc::O_NONBLOCK } else { f & !libc::O_NONBLOCK }) as isize) } 0x4004_667f => { let mut n = 0i32; let r = or_bad(libc::ioctl(d, libc::FIONREAD, &mut n) as isize); *v = n as u32; r } _ => { set_error(BAD_ARG); -1 } } }
    fn WSAIoctl(s: Handle, what: u32, from: *mut u32, n: u32, to: usize, room: u32, got: *mut u32, o: usize, c: usize) -> i32 { if !got.is_null() { *got = 0; } if matches!(what, 0x8004_667e) { return ioctlsocket(s, what, from) } if what == facts::SIO_BASE_HANDLE && to != 0 && room as usize >= if old() { 4 } else { 8 } { if fd(s).is_none() { return -1 } set_long(to, 0, s); if !got.is_null() { *got = if old() { 4 } else { 8 }; } return 0 } set_error(facts::WSAEOPNOTSUPP); -1 }
    fn select(n: i32, r: usize, wr: usize, e: usize, t: *const [i32; 2]) -> i32 {
        let all = [(set_of(r), libc::POLLIN | libc::POLLRDHUP), (set_of(wr), libc::POLLOUT), (set_of(e), libc::POLLPRI)];
        let mut p = Vec::new();
        for (v, what) in &all { for s in v { let Some(d) = fd(*s) else { return -1 }; p.push(libc::pollfd { fd: d, events: *what, revents: 0 }); } }
        if p.is_empty() { set_error(BAD_ARG); return -1 }
        let ms = if t.is_null() { -1 } else { ((*t)[0] as i64 * 1000 + ((*t)[1] as i64 + 999) / 1000).clamp(0, i32::MAX as i64) as i32 };
        if poll(&mut p, ms) < 0 { set_error(said()); return -1 }
        let (mut i, mut count, mut out) = (0, 0, Vec::new());
        for (k, (v, _)) in all.iter().enumerate() { let mut yes = Vec::new(); for s in v { let r = p[i].revents; i += 1; if match k { 0 => r & (libc::POLLIN | libc::POLLRDHUP | libc::POLLHUP | libc::POLLERR), 1 => if r & libc::POLLERR != 0 { 0 } else { r & libc::POLLOUT }, _ => r & (libc::POLLPRI | libc::POLLERR) } != 0 { yes.push(*s); } } count += yes.len() as i32; out.push(yes); }
        for (p, v) in [r, wr, e].into_iter().zip(&out) { back(p, v); }
        count
    }
    fn __WSAFDIsSet(s: Handle, p: usize) -> i32 { set_of(p).contains(&s) as i32 }
    fn WSAPoll(p: *mut u8, n: u32, ms: i32) -> i32 {
        // (WSAPOLLFD: the socket, what's wanted, what's there)
        let (mut v, long) = (Vec::new(), if old() { 4 } else { 8 });
        for i in 0..n as usize { let q = p.add(i * long * 2); let want = *(q.add(long) as *const u16); let d = match k32::get(long_at(q as usize, 0)).as_deref() { Some(Thing::File(f)) => f.file.as_raw_fd(), _ => -1 }; v.push(libc::pollfd { fd: d, events: if want & 0x300 != 0 { libc::POLLIN } else { 0 } | if want & 0x10 != 0 { libc::POLLOUT } else { 0 }, revents: 0 }); }
        let r = or_bad(poll(&mut v, ms) as isize);
        for (i, x) in v.iter().enumerate() { *(p.add(i * long * 2 + long + 2) as *mut u16) = if x.fd < 0 { 4 } else { (if x.revents & libc::POLLIN != 0 { 0x100 } else { 0 }) | if x.revents & libc::POLLOUT != 0 { 0x10 } else { 0 } | if x.revents & libc::POLLERR != 0 { 1 } else { 0 } | if x.revents & libc::POLLHUP != 0 { 2 } else { 0 } }; }
        r
    }

    fn WSACreateEvent() -> Handle { sync::CreateEventW(0, 1, 0, std::ptr::null()) }
    fn WSACloseEvent(h: Handle) -> i32 { k32::CloseHandle(h) }
    fn WSASetEvent(h: Handle) -> i32 { sync::SetEvent(h) }
    fn WSAResetEvent(h: Handle) -> i32 { sync::ResetEvent(h) }
    fn WSAWaitForMultipleEvents(n: u32, h: *const Handle, every: i32, ms: u32, alert: i32) -> u32 { sync::WaitForMultipleObjectsEx(n, h, every, ms, alert) }
    fn WSAEventSelect(s: Handle, event: Handle, want: u32) -> i32 { look_at(s, event, None, if event == 0 { 0 } else { want }) }
    fn WSAAsyncSelect(s: Handle, h: Handle, m: u32, want: i32) -> i32 { look_at(s, 0, Some((h, m)), want as u32) }
    fn WSAEnumNetworkEvents(s: Handle, event: Handle, to: *mut i32) -> i32 { if fd(s).is_none() { return -1 } let mut all = LOOKS.lock().unwrap(); std::ptr::write_bytes(to, 0, 11); if let Some(l) = all.iter_mut().find(|l| l.socket == s) { *to = l.said as i32; for (i, e) in l.errors.iter().enumerate() { *to.add(1 + i) = *e; } l.said = 0; l.errors = [0; 10]; } if event != 0 { sync::ResetEvent(event); } 0 }

    fn getaddrinfo(n: *const u8, s: *const u8, h: *const i32, to: *mut usize) -> i32 { ask((!n.is_null()).then(|| narrow(n)), (!s.is_null()).then(|| narrow(s)), h, to, false) }
    fn GetAddrInfoW(n: *const u16, s: *const u16, h: *const i32, to: *mut usize) -> i32 { ask((!n.is_null()).then(|| wide(n)), (!s.is_null()).then(|| wide(s)), h, to, true) }
    fn freeaddrinfo(p: usize) { let_go(p) }
    fn FreeAddrInfoW(p: usize) { let_go(p) }
    fn getnameinfo(a: *const u8, n: i32, h: *mut u8, hn: u32, s: *mut u8, sn: u32, f: i32) -> i32 { match names(a, n, f) { Ok((x, y)) => { if !h.is_null() && put(x.as_bytes(), h, hn as usize) as usize > x.len() || !s.is_null() && put(y.as_bytes(), s, sn as usize) as usize > y.len() { return 122 } 0 } Err(e) => e } }
    fn GetNameInfoW(a: *const u8, n: i32, h: *mut u16, hn: u32, s: *mut u16, sn: u32, f: i32) -> i32 { match names(a, n, f) { Ok((x, y)) => { let (x, y) = (w(&x), w(&y)); if !h.is_null() && put(&x, h, hn as usize) as usize > x.len() || !s.is_null() && put(&y, s, sn as usize) as usize > y.len() { return 122 } 0 } Err(e) => e } }
    fn gethostname(to: *mut u8, n: i32) -> i32 { let t = std::fs::read_to_string("/proc/sys/kernel/hostname").unwrap_or_default(); if put(t.trim().as_bytes(), to, n as usize) as usize > t.trim().len() { set_error(facts::WSAEFAULT); return -1 } 0 }
    fn gethostbyname(n: *const u8) -> usize { let mut p = 0; let h = [0, 2, 1, 0]; let name = narrow(n); if ask(Some(name.clone()), None, h.as_ptr(), &mut p, false) != 0 { return 0 } let (mut q, mut all) = (p, Vec::new()); while q != 0 { let a = address(q, 2) as *const u8; all.push(std::slice::from_raw_parts(a.add(4), 4).to_vec()); q = address(q, 3); } let_go(p); host(&name, libc::AF_INET, all) }
    fn gethostbyaddr(a: *const u8, n: i32, f: i32) -> usize { let b = std::slice::from_raw_parts(a, n as usize).to_vec(); let mut s = [0u8; 28]; s[0] = f as u8; let at = if f == 2 { 4 } else { 8 }; if at + b.len() > 28 { set_error(facts::WSAEFAULT); return 0 } s[at..at + b.len()].copy_from_slice(&b); match names(s.as_ptr(), if f == 2 { 16 } else { 28 }, 4) { Ok((h, _)) => host(&h, family(f), vec![b]), Err(_) => { set_error(facts::WSAHOST_NOT_FOUND); 0 } } }
    fn inet_addr(t: *const u8) -> u32 { let t = narrow(t);
        // (also the old ways to say one: fewer parts, and numbers in hex)
        let p: Vec<u32> = match t.trim().split('.').map(|n| if let Some(h) = n.strip_prefix("0x") { u32::from_str_radix(h, 16).ok() } else if n.len() > 1 && n.starts_with('0') { u32::from_str_radix(n, 8).ok() } else { n.parse().ok() }).collect() { Some(p) => p, None => return u32::MAX };
        let Some((last, first)) = p.split_last() else { return u32::MAX };
        if first.len() > 3 || first.iter().any(|n| *n > 255) || (*last as u64) >> (32 - first.len() * 8) != 0 { return u32::MAX }
        first.iter().enumerate().fold(*last, |a, (i, n)| a | n << (24 - i * 8)).to_be() }
    fn inet_ntoa(a: u32) -> *mut u8 { thread_local! { static B: std::cell::Cell<[u8; 16]> = const { std::cell::Cell::new([0; 16]) }; } B.with(|b| { let p = b.as_ptr() as *mut u8; put(Ipv4Addr::from(a.to_le_bytes()).to_string().as_bytes(), p, 16); p }) }
    fn inet_pton(f: i32, t: *const u8, to: *mut u8) -> i32 { match f { 2 => match narrow(t).parse::<Ipv4Addr>() { Ok(a) => { std::ptr::copy_nonoverlapping(a.octets().as_ptr(), to, 4); 1 } Err(_) => 0 }, 23 => match narrow(t).parse::<Ipv6Addr>() { Ok(a) => { std::ptr::copy_nonoverlapping(a.octets().as_ptr(), to, 16); 1 } Err(_) => 0 }, _ => { set_error(facts::WSAEAFNOSUPPORT); -1 } } }
    fn inet_ntop(f: i32, a: *const u8, to: *mut u8, n: usize) -> *mut u8 { let t = match f { 2 => Ipv4Addr::from(*(a as *const [u8; 4])).to_string(), 23 => Ipv6Addr::from(*(a as *const [u8; 16])).to_string(), _ => { set_error(facts::WSAEAFNOSUPPORT); return std::ptr::null_mut() } }; if t.len() >= n { set_error(BAD_ARG); return std::ptr::null_mut() } put(t.as_bytes(), to, n); to }
    fn WSAAddressToStringA(a: *const u8, n: u32, i: usize, to: *mut u8, room: *mut u32) -> i32 { let Some(t) = to_linux(a, n as i32).and_then(|(b, _)| in_words(&b, true)) else { set_error(BAD_ARG); return -1 }; let had = *room as usize; *room = t.len() as u32 + 1; if t.len() >= had { set_error(facts::WSAEFAULT); return -1 } put(t.as_bytes(), to, had); 0 }
    fn WSAAddressToStringW(a: *const u8, n: u32, i: usize, to: *mut u16, room: *mut u32) -> i32 { let Some(t) = to_linux(a, n as i32).and_then(|(b, _)| in_words(&b, true)) else { set_error(BAD_ARG); return -1 }; let had = *room as usize; *room = t.len() as u32 + 1; if t.len() >= had { set_error(facts::WSAEFAULT); return -1 } put(&w(&t), to, had); 0 }
}
