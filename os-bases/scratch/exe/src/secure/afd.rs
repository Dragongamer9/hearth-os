//! Waiting for many sockets at once, the way programs made with Rust's tokio, libuv and others do it: they open "\Device\Afd" and ask it to say at a port
//! when something happens. No page of Microsoft's has it; how it's asked is as in mio (src/sys/windows/afd.rs, MIT, Copyright (c) 2014 Carl Lerche and others).
use std::{os::fd::AsRawFd, path::PathBuf, sync::{atomic::{AtomicI32, Ordering::SeqCst}, Arc, Mutex}, time::{Duration, Instant}};

use super::room::{self, Is};
use crate::{facts::*, file::Open, k32::{self, Thing}, later::{self, Port}, sync, win::*};

const ASK: u32 = 0x0001_2024;
const READ: u32 = 1;
const SEND: u32 = 4;
const ENDED: u32 = 8;
const BROKEN: u32 = 0x10;
const CLOSED: u32 = 0x20;
const CONNECTED: u32 = 0x40;
const COME: u32 = 0x80;
const FAILED: u32 = 0x100;
const NAME: &str = "\\Device\\Afd";

struct Wait { state: usize, with: usize, port: Option<(Arc<Port>, usize)>, event: Handle, to: usize, all: Vec<(Handle, u32)>, until: Option<Instant> }
static WAITS: Mutex<Vec<Wait>> = Mutex::new(Vec::new());
static BELL: AtomicI32 = AtomicI32::new(-1);
// (the addresses in these are the program's own memory, which stays where it is until it's been told)
unsafe impl Send for Wait {}

/// Where each one's part is: behind the time and two numbers of 4 bytes.
fn one(i: usize) -> (usize, usize) { let n = room::word() + 8; (16 + i * n, n) }
unsafe fn over(w: Wait, status: u32, said: &[(usize, u32)]) {
    for (k, (i, what)) in said.iter().enumerate() { let at = w.to + one(k).0; room::set(at, w.all[*i].0); *((at + room::word()) as *mut u32) = *what; *((at + room::word() + 4) as *mut u32) = 0; }
    *((w.to + 8) as *mut u32) = said.len() as u32;
    room::set(w.state + room::word(), 16 + said.len() * one(0).1);
    std::sync::atomic::fence(SeqCst);
    (w.state as *mut u32).write_volatile(status);
    if w.event != 0 { sync::set(w.event); }
    sync::ring();
    if let Some((p, key)) = w.port { p.say(16, key, w.with, 0); }
}
fn ring() { let b = BELL.load(SeqCst); if b >= 0 { let one = 1u64; unsafe { libc::write(b, &raw const one as _, 8); } } }
/// Something happened with a socket, in the words that are used here. Nothing but what's asked for counts, apart from its end.
fn words(fd: i32, got: i16, want: u32) -> u32 {
    let has = |b: i16| got & b != 0;
    let opt = |o: i32| { let (mut v, mut n) = (0i32, 4u32); unsafe { libc::getsockopt(fd, libc::SOL_SOCKET, o, &raw mut v as _, &mut n); } v };
    let mut w = 0;
    if has(libc::POLLIN) { w |= if opt(libc::SO_ACCEPTCONN) != 0 { COME } else { READ }; }
    if has(libc::POLLOUT) { w |= SEND | CONNECTED; }
    if has(libc::POLLRDHUP) { w |= ENDED; }
    if has(libc::POLLERR | libc::POLLHUP) {
        // (one that never came through isn't connected to anybody. What went wrong is left for the program to ask)
        let mut a = [0u8; 128];
        let mut n = 128u32;
        let there = unsafe { libc::getpeername(fd, a.as_mut_ptr() as _, &mut n) } == 0;
        w = if there { w | if has(libc::POLLERR) { BROKEN } else { ENDED } } else { FAILED };
    }
    w & (want | BROKEN | FAILED)
}
fn look() {
    loop {
        let (mut p, mut who) = (vec![libc::pollfd { fd: BELL.load(SeqCst), events: libc::POLLIN, revents: 0 }], Vec::new());
        let mut next: Option<Instant> = None;
        {
            let mut all = WAITS.lock().unwrap();
            let mut i = 0;
            while i < all.len() {
                let w = &all[i];
                let fds: Vec<Option<i32>> = w.all.iter().map(|(h, _)| match k32::get(*h).as_deref() { Some(Thing::File(f)) => Some(f.file.as_raw_fd()), _ => None }).collect();
                if let Some(k) = fds.iter().position(Option::is_none) { let w = all.swap_remove(i); unsafe { over(w, 0, &[(k, CLOSED)]) } continue }
                if w.until.is_some_and(|u| u <= Instant::now()) { let w = all.swap_remove(i); unsafe { over(w, STATUS_TIMEOUT, &[]) } continue }
                if let Some(u) = w.until { next = Some(next.map_or(u, |n| n.min(u))); }
                for (k, fd) in fds.iter().enumerate() {
                    let want = w.all[k].1;
                    let events = if want & (READ | COME) != 0 { libc::POLLIN } else { 0 } | if want & (SEND | CONNECTED) != 0 { libc::POLLOUT } else { 0 } | if want & ENDED != 0 { libc::POLLRDHUP } else { 0 };
                    p.push(libc::pollfd { fd: fd.unwrap(), events, revents: 0 });
                    who.push((w.state, k, want));
                }
                i += 1;
            }
        }
        let ms = next.map_or(-1, |n| n.saturating_duration_since(Instant::now()).as_millis().min(60_000) as i32 + 1);
        if unsafe { libc::poll(p.as_mut_ptr(), p.len() as u64, ms) } <= 0 { continue }
        if p[0].revents != 0 { let mut b = 0u64; unsafe { libc::read(p[0].fd, &raw mut b as _, 8); } }
        for (x, (state, k, want)) in p[1..].iter().zip(&who) {
            if x.revents == 0 { continue }
            let what = if x.revents & libc::POLLNVAL != 0 { CLOSED } else { words(x.fd, x.revents, *want) };
            // (an end nobody asked about would be found again and again: a short rest then)
            if what == 0 { std::thread::sleep(Duration::from_millis(5)); continue }
            let w = { let mut all = WAITS.lock().unwrap(); all.iter().position(|w| w.state == *state).map(|i| all.swap_remove(i)) };
            if let Some(w) = w { unsafe { over(w, 0, &[(*k, what)]) } }
        }
    }
}
/// A socket is being closed: who waits for it hears that at once, and the other side, too.
pub fn closing(h: Handle) {
    let gone: Vec<(Wait, usize)> = { let mut all = WAITS.lock().unwrap(); let mut v = Vec::new(); let mut i = 0; while i < all.len() { match all[i].all.iter().position(|x| x.0 == h) { Some(k) => v.push((all.swap_remove(i), k)), None => i += 1 } } v };
    if gone.is_empty() { return }
    ring();
    for (w, k) in gone { unsafe { over(w, 0, &[(k, CLOSED)]) } }
}

win! {
    fn NtCreateFile(to: *mut Handle, access: u32, what: usize, state: usize, size: usize, attrs: u32, share: u32, how: u32, options: u32, ea: usize, n: u32) -> u32 {
        // (OBJECT_ATTRIBUTES: how long, a folder, and the name as a UNICODE_STRING)
        let name = Is(room::get(what + 2 * room::word()), "UNICODE_STRING");
        let t = String::from_utf16_lossy(std::slice::from_raw_parts(name.word("Buffer") as *const u16, name.two("Length") as usize / 2));
        // (files have their own functions, which go by another way)
        if !t.get(..NAME.len()).is_some_and(|n| n.eq_ignore_ascii_case(NAME)) { return STATUS_NOT_SUPPORTED as u32 }
        let Ok(nothing) = std::fs::File::open("/dev/null") else { return STATUS_NO_MEMORY as u32 };
        *to = k32::add(Thing::File(Open::of(nothing, PathBuf::from(NAME))));
        if state != 0 { *(state as *mut u32) = 0; }
        0
    }
    fn NtDeviceIoControlFile(h: Handle, event: Handle, call: usize, with: usize, state: usize, what: u32, from: usize, n: u32, to: usize, room_: u32) -> u32 {
        let t = k32::get(h);
        let Some(Thing::File(f)) = t.as_deref() else { return STATUS_INVALID_HANDLE as u32 };
        if what != ASK || f.path.as_os_str() != NAME || call != 0 { return STATUS_NOT_SUPPORTED as u32 }
        let count = *((from + 8) as *const u32) as usize;
        if count == 0 || count > 64 || (n as usize) < one(count).0 || (room_ as usize) < one(count).0 { return STATUS_INVALID_PARAMETER as u32 }
        let time = (from as *const i64).read_unaligned();
        let until = if time == i64::MAX { None } else { Some(Instant::now() + crate::system::until(time)) };
        let all: Vec<(Handle, u32)> = (0..count).map(|i| { let at = from + one(i).0; (room::get(at), *((at + room::word()) as *const u32)) }).collect();
        if all.iter().any(|x| !matches!(k32::get(x.0).as_deref(), Some(Thing::File(_)))) { return STATUS_INVALID_HANDLE as u32 }
        (state as *mut u32).write_volatile(STATUS_PENDING);
        if event != 0 { sync::ResetEvent(event); }
        let port = f.port.lock().unwrap().clone().filter(|_| with != 0);
        static BEGUN: std::sync::Once = std::sync::Once::new();
        BEGUN.call_once(|| { BELL.store(libc::eventfd(0, libc::EFD_CLOEXEC | libc::EFD_NONBLOCK), SeqCst); std::thread::spawn(look); });
        WAITS.lock().unwrap().push(Wait { state, with, port, event, to, all, until });
        ring();
        STATUS_PENDING
    }
    fn NtCancelIoFileEx(h: Handle, state: usize, to: usize) -> u32 {
        let w = { let mut all = WAITS.lock().unwrap(); all.iter().position(|w| w.state == state).map(|i| all.swap_remove(i)) };
        let r = match w { Some(w) => { ring(); over(w, STATUS_CANCELLED, &[]); 0 } None if later::CancelIoEx(h, state as _) != 0 => 0, None => STATUS_NOT_FOUND as u32 };
        if to != 0 { *(to as *mut u32) = r; room::set(to + room::word(), 0); }
        r
    }
    // (that an event isn't set when a port says it anyway: nothing anybody waits for. Nothing said at the port at all isn't here)
    fn SetFileCompletionNotificationModes(h: Handle, how: u8) -> i32 { if how as u32 & !FILE_SKIP_SET_EVENT_ON_HANDLE != 0 { set_error(ERROR_NOT_SUPPORTED); return 0 } if k32::get(h).is_none() { set_error(ERROR_INVALID_HANDLE); return 0 } 1 }
}
