//! Controllers as Linux has them (evdev): found, plugged in and out, read, and shaken. `xinput.rs` and `dinput.rs` show them to programs.
//! Whoever sits at the PC may read game controllers without being root; keyboards and mice nobody may read this way, and we don't try.

use std::{collections::VecDeque, fs::File, io::Write, os::{fd::AsRawFd, unix::fs::{MetadataExt, OpenOptionsExt}}, sync::{Arc, Mutex}, time::{Duration, Instant}};

mod dinput;
pub mod heard;
mod joy;
pub mod xinput;

use crate::com::{Guid, Maker};

#[cfg(test)]
pub fn tables() -> Vec<(&'static [&'static str], &'static crate::com::Table)> { dinput::tables() }
pub fn class(c: &Guid) -> Option<Maker> { dinput::class(c) }
pub fn find(name: &str) -> Option<usize> { xinput::find(name).or_else(|| dinput::find(name)).or_else(|| joy::find(name)) }
pub fn sig(name: &str) -> Option<crate::win::Sig> { xinput::sig(name).or_else(|| dinput::sig(name)).or_else(|| joy::sig(name)) }

/// How far an axis goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Axis { pub code: u16, pub least: i32, pub most: i32 }
/// What's pressed and where every axis is.
#[derive(Clone)]
pub struct State { keys: [u64; 12], pub axes: [i32; 64] }
impl Default for State { fn default() -> Self { State { keys: [0; 12], axes: [0; 64] } } }
impl State {
    pub fn down(&self, key: u16) -> bool { self.keys.get(key as usize / 64).is_some_and(|k| k >> (key % 64) & 1 != 0) }
    /// One thing Linux says happened. False: it lost some, and everything has to be asked for again.
    pub fn take(&mut self, kind: u16, code: u16, value: i32) -> bool {
        match kind {
            1 => if let Some(k) = self.keys.get_mut(code as usize / 64) { let b = 1 << (code % 64); if value != 0 { *k |= b } else { *k &= !b } },
            3 => if let Some(a) = self.axes.get_mut(code as usize) { *a = value; },
            0 if code == 3 => return false,
            _ => {}
        }
        true
    }
}

/// One change: how many there were before it, when (ms), and what Linux said.
#[derive(Clone, Copy)]
pub struct Change { pub n: u64, pub when: u32, pub kind: u16, pub code: u16, pub value: i32 }
pub struct Inner { log: VecDeque<Change>, told: u64, file: File, pub state: State, effect: i16, shaken: (u16, u16), pub changes: u32, pub gone: bool }
pub struct Pad { pub path: String, pub name: String, pub bus: u16, pub vendor: u16, pub product: u16, pub keys: Vec<u16>, pub axes: Vec<Axis>, pub shakes: bool, pub gamepad: bool, pub slot: usize, pub number: usize, sys: String, inner: Mutex<Inner> }

fn ask(read: bool, n: u32, size: usize) -> libc::c_ulong { ((if read { 2u32 } else { 1 }) << 30 | (size as u32) << 16 | 0x45 << 8 | n) as libc::c_ulong }
unsafe fn bits(fd: i32, n: u32) -> [u8; 96] { let mut b = [0u8; 96]; libc::ioctl(fd, ask(true, n, 96), b.as_mut_ptr()); b }
fn listed(b: &[u8]) -> impl Iterator<Item = u16> + '_ { (0..b.len() as u16 * 8).filter(|i| b[*i as usize / 8] >> (i % 8) & 1 != 0) }

enum Found { Pad(Box<Pad>), Other, Refused }
impl Pad {
    fn open(name: &str) -> Found {
        let path = format!("/dev/input/{name}");
        let open = |write| std::fs::OpenOptions::new().read(true).write(write).custom_flags(libc::O_NONBLOCK | libc::O_CLOEXEC).open(&path);
        let (file, writes) = match open(true) { Ok(f) => (f, true), Err(_) => match open(false) { Ok(f) => (f, false), Err(_) => return Found::Refused } };
        let fd = file.as_raw_fd();
        unsafe {
            let keys: Vec<u16> = listed(&bits(fd, 0x21)).collect();
            let has = |k: u16| keys.contains(&k);
            let codes: Vec<u16> = listed(&bits(fd, 0x23)[..8]).collect();
            let gamepad = has(0x130) && codes.contains(&0);
            if !gamepad && !(codes.contains(&0) && (0x120..0x130).any(has)) { return Found::Other }
            let (mut id, mut name) = ([0u16; 4], [0u8; 256]);
            libc::ioctl(fd, ask(true, 2, 8), id.as_mut_ptr());
            libc::ioctl(fd, ask(true, 6, 255), name.as_mut_ptr());
            let mut state = State::default();
            let axes = codes.into_iter().map(|c| { let mut a = [0i32; 6]; libc::ioctl(fd, ask(true, 0x40 + c as u32, 24), a.as_mut_ptr()); state.axes[c as usize] = a[0]; Axis { code: c, least: a[1], most: a[2] } }).collect();
            let shakes = writes && listed(&bits(fd, 0x35)).any(|e| e == 0x50);
            let p = Pad { sys: format!("/sys/class/input/{}/device/device", path.rsplit('/').next().unwrap_or("")), path, name: String::from_utf8_lossy(&name[..name.iter().position(|c| *c == 0).unwrap_or(0)]).into_owned(), bus: id[0], vendor: id[1], product: id[2], keys: keys.into_iter().filter(|k| *k >= 0x100).collect(), axes, shakes, gamepad, slot: usize::MAX, number: 0, inner: Mutex::new(Inner { log: VecDeque::new(), told: 0, file, state, effect: -1, shaken: (0, 0), changes: 1, gone: false }) };
            p.again(&mut p.inner.lock().unwrap());
            Found::Pad(Box::new(p))
        }
    }
    /// Asks for all of it anew.
    unsafe fn again(&self, i: &mut Inner) {
        let fd = i.file.as_raw_fd();
        libc::ioctl(fd, ask(true, 0x18, 96), i.state.keys.as_mut_ptr());
        for a in &self.axes { let mut v = [0i32; 6]; if libc::ioctl(fd, ask(true, 0x40 + a.code as u32, 24), v.as_mut_ptr()) >= 0 { i.state.axes[a.code as usize] = v[0]; } }
    }
    /// Everything since the change numbered `from`, as far as it's still known, and the number the next one gets. Several can read along this way.
    pub fn since(&self, from: u64) -> (Vec<Change>, u64) { let i = self.inner.lock().unwrap(); (i.log.iter().filter(|c| c.n >= from).copied().collect(), i.told) }
    /// How it is now, and how often it has changed. None: it's unplugged.
    pub fn now(&self) -> Option<(State, u32)> {
        let mut i = self.inner.lock().unwrap();
        if i.gone { return None }
        #[repr(C)]
        #[derive(Clone, Copy)]
        struct Event { time: [i64; 2], kind: u16, code: u16, value: i32 }
        let mut b = [Event { time: [0; 2], kind: 0, code: 0, value: 0 }; 64];
        loop {
            let n = unsafe { libc::read(i.file.as_raw_fd(), b.as_mut_ptr() as _, size_of_val(&b)) };
            if n <= 0 { if n < 0 && std::io::Error::last_os_error().raw_os_error() == Some(libc::ENODEV) { i.gone = true; return None } break }
            for e in &b[..n as usize / size_of::<Event>()] {
                if !i.state.take(e.kind, e.code, e.value) { unsafe { self.again(&mut i); } }
                if matches!(e.kind, 1 | 3) { i.changes = i.changes.wrapping_add(1); let c = Change { n: i.told, when: unsafe { crate::k32::GetTickCount() }, kind: e.kind, code: e.code, value: e.value }; i.told += 1; if i.log.len() >= 1024 { i.log.pop_front(); } i.log.push_back(c); }
            }
        }
        Some((i.state.clone(), i.changes))
    }
    /// Shakes it: the heavy motor and the light one. It goes on until it's told otherwise, and ends with the program.
    pub fn shake(&self, strong: u16, weak: u16) -> bool {
        let mut i = self.inner.lock().unwrap();
        if i.gone { return false }
        if !self.shakes || i.shaken == (strong, weak) { return true }
        let mut e = [0u16; 24];
        (e[0], e[1], e[8], e[9]) = (0x50, i.effect as u16, strong, weak);
        if unsafe { libc::ioctl(i.file.as_raw_fd(), ask(false, 0x80, 48), e.as_mut_ptr()) } < 0 { return std::io::Error::last_os_error().raw_os_error() != Some(libc::ENODEV) }
        i.effect = e[1] as i16;
        i.shaken = (strong, weak);
        let mut b = [0u8; 24];
        b[16..18].copy_from_slice(&0x15u16.to_le_bytes());
        b[18..20].copy_from_slice(&e[1].to_le_bytes());
        b[20] = (strong | weak != 0) as u8;
        (&i.file).write_all(&b).is_ok()
    }
    /// How full its battery is, out of 100. None: it's on a wire.
    pub fn battery(&self) -> Option<u8> {
        for d in std::fs::read_dir(format!("{}/power_supply", self.sys)).ok()?.flatten() {
            let read = |f: &str| std::fs::read_to_string(d.path().join(f)).ok().map(|t| t.trim().to_string());
            if let Some(n) = read("capacity").and_then(|t| t.parse().ok()) { return Some(n) }
            if let Some(l) = read("capacity_level") { return Some(match l.as_str() { "Critical" => 3, "Low" => 20, "High" => 80, "Full" => 100, _ => 50 }) }
        }
        None
    }
}

#[cfg(test)]
impl Pad {
    fn test(vendor: u16, axes: Vec<Axis>) -> Pad { Pad { path: String::new(), name: "test".into(), bus: 3, vendor, product: 1, keys: Vec::new(), axes, shakes: false, gamepad: true, slot: 0, number: 0, sys: String::new(), inner: Mutex::new(Inner { log: VecDeque::new(), told: 0, file: File::open("/dev/null").unwrap(), state: State::default(), effect: -1, shaken: (0, 0), changes: 0, gone: false }) } }
}

struct Known { all: Vec<Arc<Pad>>, others: Vec<(String, i64, i64)>, looked: Option<Instant> }
static KNOWN: Mutex<Known> = Mutex::new(Known { all: Vec::new(), others: Vec::new(), looked: None });

/// The controllers there are. New ones are looked for once a second while a program asks.
pub fn all() -> Vec<Arc<Pad>> {
    let mut k = KNOWN.lock().unwrap();
    k.all.retain(|p| !p.inner.lock().unwrap().gone);
    if k.looked.is_none_or(|t| t.elapsed() > Duration::from_secs(1)) {
        k.looked = Some(Instant::now());
        let there: Vec<(String, i64, i64)> = std::fs::read_dir("/dev/input").into_iter().flatten().flatten().filter_map(|e| { let n = e.file_name().into_string().ok()?; let m = n.starts_with("event").then(|| e.metadata().ok())??; Some((n, m.ctime(), m.ctime_nsec())) }).collect();
        // (one that left while nobody asked, and another that has its name now)
        let was = k.all.clone();
        for p in &was { if p.now().is_none() { k.all.retain(|x| !Arc::ptr_eq(x, p)); } }
        k.others.retain(|o| there.contains(o));
        let mut new: Vec<_> = there.into_iter().filter(|t| !k.others.contains(t) && !k.all.iter().any(|p| p.path.ends_with(&format!("/{}", t.0)))).collect();
        new.sort_by_key(|t| t.0[5..].parse::<u32>().unwrap_or(0));
        for t in new {
            match Pad::open(&t.0) {
                // (it may still be given to whoever sits here: the system does that a moment after it's plugged in)
                Found::Refused => {}
                Found::Other => k.others.push(t),
                Found::Pad(mut p) => { if p.gamepad { p.slot = (0..).find(|s| !k.all.iter().any(|x| x.slot == *s)).unwrap_or(usize::MAX); } p.number = (0..).find(|s| !k.all.iter().any(|x| x.number == *s)).unwrap_or(usize::MAX); k.all.push(Arc::from(p)); }
            }
        }
    }
    k.all.clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_happens_to_a_controller_is_followed() {
        let mut s = State::default();
        assert!(s.take(1, 0x130, 1) && s.take(3, 1, -500) && s.take(1, 0xffff, 1) && s.take(3, 99, 1));
        assert!(s.down(0x130) && !s.down(0x131) && s.axes[1] == -500);
        s.take(1, 0x130, 0);
        assert!(!s.down(0x130) && !s.take(0, 3, 0));
        assert_eq!(listed(&[0b101, 1]).collect::<Vec<_>>(), [0, 2, 8]);
        // Linux' own numbers for these, from its header
        assert_eq!((ask(true, 2, 8), ask(false, 0x80, 48)), (0x8008_4502, 0x4030_4580));
    }
}
