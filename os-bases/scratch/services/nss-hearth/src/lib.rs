//! libnss_hearth.so.2: every program that looks up a name on the home network (printer.local) gets it by multicast DNS, asked
//! right then (../../hearth-sys/src/mdns.rs). Only names of two parts that end in .local, and what a
//! network of its own answers for (Hearth Link's .hearth names); everything else goes on to the next
//! in /etc/nsswitch.conf ("hosts: files hearth [NOTFOUND=return] dns": a .local name is never sent out to the internet).

#[allow(dead_code)]
#[path = "../../hearth-sys/src/mdns.rs"]
mod mdns;

use libc::{c_char, c_int, size_t};
use std::ffi::CStr;
use std::net::IpAddr;
use std::time::Duration;

const TRYAGAIN: c_int = -2;
const UNAVAIL: c_int = -1;
const NOTFOUND: c_int = 0;
const SUCCESS: c_int = 1;
const HOST_NOT_FOUND: c_int = 1;
const NETDB_INTERNAL: c_int = -1;

/// Is it ours to answer?
fn ours(name: &str) -> bool {
    let n = name.trim_end_matches('.');
    n.len() > 6 && n.len() < 254 && n.to_ascii_lowercase().ends_with(".local") && n.matches('.').count() == 1 && !n.starts_with('.')
}

fn find(name: *const c_char, kinds: &[u16]) -> Result<(String, Vec<IpAddr>), c_int> {
    let name = unsafe { CStr::from_ptr(name) }.to_str().map_err(|_| UNAVAIL)?.to_string();
    if !ours(&name) {
        // A name another of this PC's networks answers for (Hearth Link's .hearth): only that one is asked.
        let server = std::panic::catch_unwind(|| mdns::server_for(&name, &mdns::routes())).ok().flatten().ok_or(UNAVAIL)?;
        let a = std::panic::catch_unwind(|| mdns::ask_server(server, &name, kinds, Duration::from_secs(4))).ok().flatten().unwrap_or_default();
        return if a.is_empty() { Err(NOTFOUND) } else { Ok((name, a)) };
    }
    let a = std::panic::catch_unwind(|| mdns::lookup(&name, kinds, Duration::from_millis(3000))).unwrap_or_default();
    if a.is_empty() { Err(NOTFOUND) } else { Ok((name, a)) }
}

/// Hands out pieces of the caller's buffer, each at a place good for a pointer.
struct Room {
    at: *mut u8,
    left: usize,
}
impl Room {
    unsafe fn take(&mut self, size: usize) -> Option<*mut u8> {
        let skip = self.at.align_offset(16);
        let all = skip.checked_add(size)?;
        if all > self.left {
            return None;
        }
        let p = self.at.add(skip);
        (self.at, self.left) = (self.at.add(all), self.left - all);
        Some(p)
    }
    unsafe fn text(&mut self, s: &str) -> Option<*mut c_char> {
        let p = self.take(s.len() + 1)?;
        std::ptr::copy_nonoverlapping(s.as_ptr(), p, s.len());
        *p.add(s.len()) = 0;
        Some(p.cast())
    }
}

fn octets(a: &IpAddr) -> Vec<u8> {
    match a {
        IpAddr::V4(a) => a.octets().to_vec(),
        IpAddr::V6(a) => a.octets().to_vec(),
    }
}

/// glibc's struct gaih_addrtuple.
#[repr(C)]
pub struct Tuple {
    next: *mut Tuple,
    name: *mut c_char,
    family: c_int,
    addr: [u32; 4],
    scopeid: u32,
}

unsafe fn small(err: *mut c_int, h: *mut c_int) -> c_int {
    *err = libc::ERANGE;
    *h = NETDB_INTERNAL;
    TRYAGAIN
}

unsafe fn sorry(status: c_int, err: *mut c_int, h: *mut c_int) -> c_int {
    *err = libc::ENOENT;
    *h = HOST_NOT_FOUND;
    status
}

/// # Safety
/// Called by the C library, with its own promises about each pointer.
#[no_mangle]
pub unsafe extern "C" fn _nss_hearth_gethostbyname4_r(name: *const c_char, pat: *mut *mut Tuple, buffer: *mut c_char, len: size_t, err: *mut c_int, h: *mut c_int, ttl: *mut i32) -> c_int {
    let (name, all) = match find(name, &[mdns::A, mdns::AAAA]) {
        Ok(x) => x,
        Err(s) => return sorry(s, err, h),
    };
    let mut room = Room { at: buffer.cast(), left: len };
    let Some(text) = room.text(&name) else { return small(err, h) };
    let mut link = pat;
    for (i, a) in all.iter().enumerate() {
        // The first may already be there (the caller's own).
        let t = if i == 0 && !(*pat).is_null() { *pat } else {
            match room.take(std::mem::size_of::<Tuple>()) {
                Some(p) => p.cast::<Tuple>(),
                None => return small(err, h),
            }
        };
        let mut addr = [0u32; 4];
        let o = octets(a);
        std::ptr::copy_nonoverlapping(o.as_ptr(), addr.as_mut_ptr().cast(), o.len());
        t.write(Tuple { next: std::ptr::null_mut(), name: text, family: if a.is_ipv4() { libc::AF_INET } else { libc::AF_INET6 }, addr, scopeid: 0 });
        *link = t;
        link = std::ptr::addr_of_mut!((*t).next);
    }
    if !ttl.is_null() {
        *ttl = 60;
    }
    SUCCESS
}

/// # Safety
/// As above.
#[no_mangle]
pub unsafe extern "C" fn _nss_hearth_gethostbyname2_r(name: *const c_char, af: c_int, host: *mut libc::hostent, buffer: *mut c_char, len: size_t, err: *mut c_int, h: *mut c_int) -> c_int {
    let kind = match af {
        libc::AF_INET => mdns::A,
        libc::AF_INET6 => mdns::AAAA,
        _ => return sorry(UNAVAIL, err, h),
    };
    let (name, all) = match find(name, &[kind]) {
        Ok(x) => x,
        Err(s) => return sorry(s, err, h),
    };
    let mut room = Room { at: buffer.cast(), left: len };
    let one = std::mem::size_of::<*mut c_char>();
    let (Some(text), Some(aliases), Some(list)) = (room.text(&name), room.take(one), room.take(one * (all.len() + 1))) else { return small(err, h) };
    let (aliases, list) = (aliases.cast::<*mut c_char>(), list.cast::<*mut c_char>());
    *aliases = std::ptr::null_mut();
    for (i, a) in all.iter().enumerate() {
        let o = octets(a);
        let Some(p) = room.take(o.len()) else { return small(err, h) };
        std::ptr::copy_nonoverlapping(o.as_ptr(), p, o.len());
        *list.add(i) = p.cast();
    }
    *list.add(all.len()) = std::ptr::null_mut();
    host.write(libc::hostent { h_name: text, h_aliases: aliases, h_addrtype: af, h_length: if af == libc::AF_INET { 4 } else { 16 }, h_addr_list: list });
    SUCCESS
}

/// # Safety
/// As above.
#[no_mangle]
pub unsafe extern "C" fn _nss_hearth_gethostbyname_r(name: *const c_char, host: *mut libc::hostent, buffer: *mut c_char, len: size_t, err: *mut c_int, h: *mut c_int) -> c_int {
    _nss_hearth_gethostbyname2_r(name, libc::AF_INET, host, buffer, len, err, h)
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_home_names_are_ours() {
        assert!(ours("printer.local") && ours("PC-2.LOCAL."));
        for no in ["example.com", "local", ".local", "a.b.local", "localhost", "x.local.evil.com"] {
            assert!(!ours(no), "{no}");
        }
    }

    #[test]
    fn a_small_buffer_is_said_not_overrun() {
        let mut b = [0u8; 40];
        let mut r = Room { at: b.as_mut_ptr(), left: b.len() };
        unsafe {
            assert!(r.text("0123456789").is_some());
            assert!(r.take(64).is_none());
        }
    }
}
