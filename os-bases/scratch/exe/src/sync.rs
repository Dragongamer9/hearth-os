//! What threads wait for, and how they keep out of each other's way.

use std::{sync::{atomic::{AtomicU32, AtomicUsize, Ordering::*}, Arc, Condvar, Mutex}, time::{Duration, Instant}};

use crate::{facts, k32::{self, Thing}, run, win::*};

/// One bell for everything that's waited for: whoever changes something rings it, whoever waits looks again.
static BELL: (Mutex<u64>, Condvar) = (Mutex::new(0), Condvar::new());
pub fn ring() { *BELL.0.lock().unwrap() += 1; BELL.1.notify_all(); }

/// Until something rings, but not longer than that.
pub fn listen(ms: u64) { let b = BELL.0.lock().unwrap(); drop(BELL.1.wait_timeout(b, Duration::from_millis(ms)).unwrap()); }
/// An event, set by who isn't a thread of the program's and has no last error.
pub fn set(h: Handle) { if let Some(Thing::Event { on, .. }) = k32::get(h).as_deref() { *on.lock().unwrap() = true; ring(); } }

pub fn me() -> u32 { run::teb_u32(0x48, None) }

/// Whether it can be had now, and takes it when it's one that's taken.
fn ready(t: &Thing, take: bool) -> bool {
    match t {
        Thing::Event { by_hand, on } => { let mut o = on.lock().unwrap(); let r = *o; if r && take && !by_hand { *o = false; } r }
        Thing::Lock(l) => { let mut l = l.lock().unwrap(); let free = l.1 == 0 || l.0 == me(); if free && take { *l = (me(), l.1 + 1); } free }
        Thing::Count(c) => { let mut c = c.lock().unwrap(); let r = c.0 > 0; if r && take { c.0 -= 1; } r }
        Thing::Thread(t) => t.ended.lock().unwrap().is_some(),
        Thing::Program(p) => p.ended(),
        Thing::Other(o) => o.ready(take),
        Thing::File(f) if f.screen() => crate::console::waiting(),
        _ => true,
    }
}

pub const WAIT_FAILED: u32 = u32::MAX;
pub fn wait(all: &[Handle], every: bool, ms: u32) -> u32 { wait_or(all, every, ms, &|| false) }
/// The same, until something else happened too: that's said as one more than there are. (It's asked with the bell held: it may look, not wait.)
pub fn wait_or(all: &[Handle], every: bool, ms: u32, other: &dyn Fn() -> bool) -> u32 {
    let mut things: Vec<Arc<Thing>> = Vec::new();
    for h in all { match k32::get(*h) { Some(t) => things.push(t), None => { if *h == BAD - 1 { things.push(Arc::new(Thing::Event { by_hand: true, on: Mutex::new(false) })); continue } if *h == BAD { things.push(Arc::new(Thing::Event { by_hand: true, on: Mutex::new(false) })); continue } set_error(err::HANDLE); return WAIT_FAILED } } }
    let until = (ms != u32::MAX).then(|| Instant::now() + Duration::from_millis(ms as u64));
    // (another program ending rings no bell of ours: it's looked at now and then)
    let ask = |t: &Arc<Thing>| match &**t { Thing::Program(_) => Some(Duration::from_millis(5)), Thing::File(f) if f.screen() => Some(Duration::from_millis(15)), Thing::Other(o) => o.again(), _ => None };
    let mut bell = BELL.0.lock().unwrap();
    loop {
        if every && !things.is_empty() { if things.iter().all(|t| ready(t, false)) { for t in &things { ready(t, true); } return 0 } }
        else if let Some(i) = things.iter().position(|t| ready(t, true)) { return i as u32 }
        if other() { return things.len() as u32 }
        let left = until.map(|u| u.saturating_duration_since(Instant::now()));
        if left == Some(Duration::ZERO) { return 258 }
        let nap = things.iter().filter_map(ask).chain(left).min();
        bell = match nap { Some(n) => BELL.1.wait_timeout(bell, n).unwrap().0, None => crate::halt::rests(|| BELL.1.wait(bell).unwrap()) };
    }
}

pub fn nap(a: &AtomicU32, was: u32, ms: Option<u32>) -> bool {
    let t = ms.filter(|m| *m != u32::MAX).map(|m| libc::timespec { tv_sec: (m / 1000) as _, tv_nsec: (m % 1000) as i64 * 1_000_000 });
    let r = crate::halt::rests(|| unsafe { libc::syscall(libc::SYS_futex, a as *const _, libc::FUTEX_WAIT | libc::FUTEX_PRIVATE_FLAG, was, t.as_ref().map_or(std::ptr::null(), |t| t as *const _)) });
    !(r == -1 && std::io::Error::last_os_error().raw_os_error() == Some(libc::ETIMEDOUT))
}
pub fn wake(a: *const AtomicU32, n: i32) { unsafe { libc::syscall(libc::SYS_futex, a, libc::FUTEX_WAKE | libc::FUTEX_PRIVATE_FLAG, n); } }

/// CRITICAL_SECTION as its header shows it: how often (0xc) and who (0x10). Our own word is where its lock count is.
#[repr(C)]
pub struct Section { debug: usize, lock: AtomicU32, times: u32, owner: AtomicUsize, rest: [usize; 2] }

unsafe fn enter(s: *mut Section, only_try: bool) -> bool {
    let s = &mut *s;
    let me = me() as usize;
    if s.owner.load(Relaxed) == me { s.times += 1; return true }
    // (one that's written down ready made begins with -1, as Windows counts: that's free too)
    if s.lock.compare_exchange(0, 1, Acquire, Relaxed).is_err() && s.lock.compare_exchange(u32::MAX, 1, Acquire, Relaxed).is_err() {
        if only_try { return false }
        for _ in 0..100 { if s.lock.load(Relaxed) == 0 { break } std::hint::spin_loop(); }
        while !matches!(s.lock.swap(2, Acquire), 0 | u32::MAX) { nap(&s.lock, 2, None); }
    }
    s.owner.store(me, Relaxed);
    s.times = 1;
    true
}
unsafe fn exit(s: *mut Section) {
    let s = &mut *s;
    s.times = s.times.wrapping_sub(1);
    if s.times != 0 { return }
    s.owner.store(0, Relaxed);
    if s.lock.swap(0, Release) == 2 { wake(&s.lock, 1); }
}
unsafe fn begin(s: *mut Section) { s.write(Section { debug: 0, lock: AtomicU32::new(0), times: 0, owner: AtomicUsize::new(0), rest: [0; 2] }) }

// An SRWLOCK: 0 free, the top bit one that writes, else how many read. The bit below says that somebody may be waiting: who lets go asks Linux to wake them only
// then, because asking costs a hundred times what the lock does. (old/quick.rs has the same for 32 bit programs)
const WRITES: u32 = 1 << 31;
const WAITED: u32 = 1 << 30;
unsafe fn write_lock(l: *const AtomicU32, only_try: bool) -> bool {
    let l = &*l;
    if l.compare_exchange(0, WRITES, Acquire, Relaxed).is_ok() { return true }
    let mut spins = if only_try { 0 } else { 100 };
    loop {
        let v = l.load(Relaxed);
        if v & !WAITED == 0 { if l.compare_exchange(v, v | WRITES, Acquire, Relaxed).is_ok() { return true } continue }
        if only_try { return false }
        if spins > 0 { spins -= 1; std::hint::spin_loop(); continue }
        if v & WAITED != 0 || l.compare_exchange(v, v | WAITED, Relaxed, Relaxed).is_ok() { nap(l, v | WAITED, None); }
    }
}
unsafe fn read_lock(l: *const AtomicU32, only_try: bool) -> bool {
    let l = &*l;
    loop {
        let v = l.load(Relaxed);
        if v & WRITES == 0 { if l.compare_exchange(v, v + 1, Acquire, Relaxed).is_ok() { return true } continue }
        if only_try { return false }
        if v & WAITED != 0 || l.compare_exchange(v, v | WAITED, Relaxed, Relaxed).is_ok() { nap(l, v | WAITED, None); }
    }
}
unsafe fn read_unlock(l: *const AtomicU32) { let l = &*l; if l.fetch_sub(1, Release) == WAITED | 1 && l.compare_exchange(WAITED, 0, Relaxed, Relaxed).is_ok() { wake(l, i32::MAX); } }
unsafe fn write_unlock(l: *const AtomicU32) { if (*l).swap(0, Release) & WAITED != 0 { wake(l, i32::MAX); } }

/// A condition variable counts in twos, and waiting is until it has counted on. Its lowest bit says that somebody waited since it was last woken whole:
/// without it nobody has to be woken. Said while the lock is still held, so no waking is missed.
pub unsafe fn will_wait(c: *const AtomicU32) -> u32 { (*c).fetch_or(1, SeqCst) | 1 }
unsafe fn woken(c: *const AtomicU32, all: bool) {
    let c = &*c;
    let mut v = c.load(SeqCst);
    while v & 1 != 0 {
        let n = if all { v.wrapping_add(2) & !1 } else { v.wrapping_add(2) };
        match c.compare_exchange(v, n, SeqCst, SeqCst) { Ok(_) => { wake(c, if all { i32::MAX } else { 1 }); return } Err(w) => v = w }
    }
}
pub unsafe fn until_woken(c: *const AtomicU32, was: u32, ms: u32) -> i32 { if nap(&*c, was, Some(ms)) { 1 } else { set_error(err::TIMEOUT); 0 } }

fn event(by_hand: bool, on: bool, name: String) -> Handle { k32::named(name, || Thing::Event { by_hand, on: Mutex::new(on) }) }
fn lock(mine: bool, name: String) -> Handle { k32::named(name, || Thing::Lock(Mutex::new(if mine { (me(), 1) } else { (0, 0) }))) }
fn count(n: i32, most: i32, name: String) -> Handle { k32::named(name, || Thing::Count(Mutex::new((n, most)))) }
/// Something that's done once (INIT_ONCE, as long as an address): 0 not yet, 1 somebody is at it, and after that what came of it, with 2 in its two lowest bits.
/// Nothing when it's ours to do now.
unsafe fn once(o: *mut AtomicU32, wait: bool) -> Option<usize> {
    loop {
        match (*o).compare_exchange(0, 1, SeqCst, SeqCst) {
            Ok(_) => return None,
            Err(v) if v & 3 == 2 => return Some(crate::com::word(o as usize) & !3),
            Err(v) => if wait { nap(&*o, v, None); } else { return Some(0) },
        }
    }
}
unsafe fn once_done(o: *mut AtomicU32, with: Option<usize>) { if !crate::old::on() { *(o as *mut u32).add(1) = with.map_or(0, |w| (w as u64 >> 32) as u32); } (*o).store(with.map_or(0, |w| w as u32 & !3 | 2), SeqCst); wake(o, i32::MAX); }

win! {
    fn InitializeCriticalSection(s: *mut Section) { begin(s) }
    fn InitializeCriticalSectionEx(s: *mut Section, spin: u32, flags: u32) -> i32 { begin(s); 1 }
    fn InitializeCriticalSectionAndSpinCount(s: *mut Section, spin: u32) -> i32 { begin(s); 1 }
    fn DeleteCriticalSection(s: *mut Section) { begin(s) }
    fn EnterCriticalSection(s: *mut Section) { enter(s, false); }
    fn TryEnterCriticalSection(s: *mut Section) -> i32 { enter(s, true) as i32 }
    fn LeaveCriticalSection(s: *mut Section) { exit(s) }
    fn InitializeSRWLock(l: *mut usize) { *l = 0 }
    fn AcquireSRWLockExclusive(l: *const AtomicU32) { write_lock(l, false); }
    fn TryAcquireSRWLockExclusive(l: *const AtomicU32) -> u8 { write_lock(l, true) as u8 }
    fn ReleaseSRWLockExclusive(l: *const AtomicU32) { write_unlock(l) }
    fn AcquireSRWLockShared(l: *const AtomicU32) { read_lock(l, false); }
    fn TryAcquireSRWLockShared(l: *const AtomicU32) -> u8 { read_lock(l, true) as u8 }
    fn ReleaseSRWLockShared(l: *const AtomicU32) { read_unlock(l) }
    fn InitializeConditionVariable(c: *mut usize) { *c = 0 }
    fn WakeConditionVariable(c: *const AtomicU32) { woken(c, false) }
    fn WakeAllConditionVariable(c: *const AtomicU32) { woken(c, true) }
    fn SleepConditionVariableCS(c: *const AtomicU32, s: *mut Section, ms: u32) -> i32 { let was = will_wait(c); exit(s); let r = until_woken(c, was, ms); enter(s, false); r }
    fn SleepConditionVariableSRW(c: *const AtomicU32, l: *const AtomicU32, ms: u32, flags: u32) -> i32 {
        let was = will_wait(c);
        if flags & 1 != 0 { read_unlock(l) } else { write_unlock(l) }
        let r = until_woken(c, was, ms);
        if flags & 1 != 0 { read_lock(l, false); } else { write_lock(l, false); }
        r
    }
    fn InitOnceExecuteOnce(o: *mut AtomicU32, f: extern "win64" fn(*mut AtomicU32, usize, *mut usize) -> i32, with: usize, out: *mut usize) -> i32 {
        match once(o, true) {
            Some(had) => { if !out.is_null() { *out = had; } 1 }
            None => { let r = f(o, with, out); once_done(o, (r != 0).then(|| if out.is_null() { 0 } else { crate::com::word(out as usize) })); r }
        }
    }
    fn InitOnceInitialize(o: *mut AtomicU32) { once_done(o, None) }
    // flags: 1 only asks whether it's done, 2 lets several do it at once and the first to be done wins
    fn InitOnceBeginInitialize(o: *mut AtomicU32, f: u32, open: *mut i32, out: *mut usize) -> i32 {
        let done = (*o).load(SeqCst) & 3 == 2;
        if !done && f & 1 != 0 { set_error(31); return 0 }
        if !done && f & 2 != 0 { *open = 1; return 1 }
        match once(o, true) { Some(had) => { *open = 0; if !out.is_null() { *out = had; } } None => *open = 1 }
        1
    }
    fn InitOnceComplete(o: *mut AtomicU32, f: u32, with: usize) -> i32 {
        if f & 4 != 0 { once_done(o, None); return 1 }
        if f & 2 != 0 && once(o, false).is_some() { set_error(31); return 0 }
        once_done(o, Some(with));
        1
    }
    fn WaitOnAddress(a: *const AtomicU32, than: *const u32, size: usize, ms: u32) -> i32 {
        // (Linux waits for four bytes that begin at a whole four: a smaller one is part of them, of a bigger one the first half is looked at)
        let all = (a as usize & !3) as *const AtomicU32;
        let was = (*all).load(SeqCst);
        if libc::memcmp(a as _, than as _, size) != 0 { return 1 }
        // (whoever changes only the second half doesn't change what's waited for: then it's looked at again soon)
        if size == 8 { let t = Instant::now(); loop { nap(&*all, was, Some(2)); if libc::memcmp(a as _, than as _, size) != 0 { return 1 } if ms != u32::MAX && t.elapsed().as_millis() as u32 >= ms { set_error(err::TIMEOUT); return 0 } } }
        until_woken(all, was, ms)
    }
    // (several small ones can share four bytes, so everybody who waits there is woken: who wasn't meant waits again)
    fn WakeByAddressSingle(a: usize) { wake((a & !3) as _, i32::MAX) }
    fn WakeByAddressAll(a: usize) { wake((a & !3) as _, i32::MAX) }
    // (the time is an address here: less than 0 from now on, in tenths of a microsecond)
    fn RtlWaitOnAddress(a: *const AtomicU32, than: *const u32, size: usize, time: *const i64) -> u32 { if WaitOnAddress(a, than, size, if time.is_null() { u32::MAX } else { crate::system::until(time.read_unaligned()).as_millis() as u32 }) != 0 { 0 } else { 0x102 } }
    fn RtlWakeAddressSingle(a: usize) { WakeByAddressSingle(a) }
    fn RtlWakeAddressAll(a: usize) { WakeByAddressAll(a) }
    fn CreateEventW(sec: usize, by_hand: i32, on: i32, name: *const u16) -> Handle { k32::with_sec(event(by_hand != 0, on != 0, wide(name)), sec) }
    fn CreateEventA(sec: usize, by_hand: i32, on: i32, name: *const u8) -> Handle { event(by_hand != 0, on != 0, narrow(name)) }
    fn CreateEventExA(sec: usize, name: *const u8, flags: u32, access: u32) -> Handle { event(flags & 1 != 0, flags & 2 != 0, narrow(name)) }
    fn CreateEventExW(sec: usize, name: *const u16, flags: u32, access: u32) -> Handle { event(flags & 1 != 0, flags & 2 != 0, wide(name)) }
    fn SetEvent(h: Handle) -> i32 { match k32::get(h).as_deref() { Some(Thing::Event { on, .. }) => { *on.lock().unwrap() = true; ring(); 1 } _ => { set_error(err::HANDLE); 0 } } }
    fn ResetEvent(h: Handle) -> i32 { match k32::get(h).as_deref() { Some(Thing::Event { on, .. }) => { *on.lock().unwrap() = false; 1 } _ => { set_error(err::HANDLE); 0 } } }
    fn CreateMutexW(sec: usize, mine: i32, name: *const u16) -> Handle { lock(mine != 0, wide(name)) }
    fn CreateMutexA(sec: usize, mine: i32, name: *const u8) -> Handle { lock(mine != 0, narrow(name)) }
    fn ReleaseMutex(h: Handle) -> i32 { match k32::get(h).as_deref() { Some(Thing::Lock(l)) => { let mut l = l.lock().unwrap(); if l.1 == 0 || l.0 != me() { set_error(facts::ERROR_NOT_OWNER); return 0 } l.1 -= 1; drop(l); ring(); 1 } _ => { set_error(err::HANDLE); 0 } } }
    fn CreateSemaphoreW(sec: usize, n: i32, most: i32, name: *const u16) -> Handle { count(n, most, wide(name)) }
    fn CreateSemaphoreA(sec: usize, n: i32, most: i32, name: *const u8) -> Handle { count(n, most, narrow(name)) }
    fn CreateSemaphoreExW(sec: usize, n: i32, most: i32, name: *const u16, flags: u32, access: u32) -> Handle { count(n, most, wide(name)) }
    fn ReleaseSemaphore(h: Handle, by: i32, was: *mut i32) -> i32 {
        match k32::get(h).as_deref() {
            Some(Thing::Count(c)) => { let mut c = c.lock().unwrap(); if by <= 0 || c.0 as i64 + by as i64 > c.1 as i64 { set_error(facts::ERROR_TOO_MANY_POSTS); return 0 } if !was.is_null() { *was = c.0; } c.0 += by; drop(c); ring(); 1 }
            _ => { set_error(err::HANDLE); 0 }
        }
    }
    fn WaitForSingleObject(h: Handle, ms: u32) -> u32 { wait(&[h], false, ms) }
    fn WaitForSingleObjectEx(h: Handle, ms: u32, alert: i32) -> u32 { if alert != 0 && crate::later::called() { return 192 } wait(&[h], false, ms) }
    fn WaitForMultipleObjects(n: u32, h: *const Handle, every: i32, ms: u32) -> u32 { wait(std::slice::from_raw_parts(h, n as usize), every != 0, ms) }
    fn WaitForMultipleObjectsEx(n: u32, h: *const Handle, every: i32, ms: u32, alert: i32) -> u32 { if alert != 0 && crate::later::called() { return 192 } wait(std::slice::from_raw_parts(h, n as usize), every != 0, ms) }
}
