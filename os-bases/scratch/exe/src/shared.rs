//! The page at 0x7ffe0000, which every program on Windows can read: what time it is, which Windows this is, what the processor can. Most programs ask a function.
//! Those made with Go (and some of Microsoft's own code) look here, many thousand times a second, so what's in it has to be right all the time. (KUSER_SHARED_DATA on
//! learn.microsoft.com says what's in it and in which order; its first part has been where it is since Windows NT, because programs have the numbers in them.)
//!
//! Somebody has to keep the time in it right, and a thread that does it all day long for nobody would cost power. So the page is closed until somebody looks: the
//! processor stops them, the time is written, the page is opened (`touched`), and from then on the thread writes it every millisecond. After fifty of those it's
//! closed again, to see whether anybody still looks. A program that waits for something costs nothing that way.
use std::sync::atomic::{fence, AtomicBool, AtomicU32, AtomicUsize, Ordering::*};

use crate::win::*;

pub const AT: usize = 0x7ffe_0000;
const SIZE: usize = 4096;
/// Where we write it: the same page, always open.
static OURS: AtomicUsize = AtomicUsize::new(0);
static OPEN: AtomicU32 = AtomicU32::new(0);
static WRITING: AtomicBool = AtomicBool::new(false);

const TICK_BY: usize = 0x04;
const AWAKE: usize = 0x08;
const TIME: usize = 0x14;
const ZONE: usize = 0x20;
const ROOT: usize = 0x30;
const ZONE_KIND: usize = 0x240;
const BUILD: usize = 0x260;
const CAN: usize = 0x274;
const TICKS: usize = 0x320;

unsafe fn put32(at: usize, v: u32) { (at as *mut u32).write_volatile(v) }
/// KSYSTEM_TIME: who reads it takes the second half first and the one behind it last, and looks again when they differ. So it's written the other way round.
unsafe fn time(at: usize, v: u64) { put32(at + 8, (v >> 32) as u32); fence(SeqCst); put32(at, v as u32); fence(SeqCst); put32(at + 4, (v >> 32) as u32); }
fn clock(c: i32) -> u64 { let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 }; unsafe { libc::clock_gettime(c, &mut t); } t.tv_sec as u64 * 10_000_000 + t.tv_nsec as u64 / 100 }
/// (one at a time, or somebody could write a time over a later one. Nothing in here may ask for memory: it's also done where the processor stopped somebody)
unsafe fn write() {
    while WRITING.swap(true, Acquire) { std::hint::spin_loop(); }
    let p = OURS.load(Relaxed);
    let awake = clock(libc::CLOCK_BOOTTIME);
    time(p + AWAKE, awake);
    time(p + TIME, clock(libc::CLOCK_REALTIME) + crate::k32::TO_1970);
    // (64 ticks a second, as the number beside it says)
    time(p + TICKS, awake / 156_250);
    WRITING.store(false, Release);
}

/// The page is made; closed.
pub unsafe fn set_up() {
    let f = libc::memfd_create(c"shared".as_ptr(), libc::MFD_CLOEXEC);
    if f < 0 || libc::ftruncate(f, SIZE as i64) != 0 { return }
    let p = libc::mmap(std::ptr::null_mut(), SIZE, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_SHARED, f, 0);
    let q = libc::mmap(AT as _, SIZE, libc::PROT_NONE, libc::MAP_SHARED | libc::MAP_FIXED_NOREPLACE, f, 0);
    libc::close(f);
    if p == libc::MAP_FAILED || q as usize != AT { return }
    let p = p as usize;
    put32(p + TICK_BY, 0x0fa0_0000);
    let mut z = [0u8; 172];
    let kind = crate::system::zone(None, z.as_mut_ptr());
    let by = { let (a, s) = (i32::from_le_bytes(z[..4].try_into().unwrap()), i32::from_le_bytes(z[168..172].try_into().unwrap())); (a + if kind == 2 { s } else { 0 }) as i64 * 600_000_000 };
    time(p + ZONE, by as u64);
    put32(p + ZONE_KIND, kind);
    // (the kinds of machine code this PC takes: only 64 bit x86)
    put32(p + 0x2c, 0x8664 << 16 | 0x8664);
    put(&w("C:\\Windows"), (p + ROOT) as *mut u16, 260);
    for (i, v) in [22631, 1, 1 | 9 << 16, 10, 0].into_iter().enumerate() { put32(p + BUILD + i * 4, v); }
    for n in 0..64 { *((p + CAN + n) as *mut u8) = crate::k32::IsProcessorFeaturePresent(n as u32) as u8; }
    *((p + 0x300) as *mut i64) = 10_000_000;
    OURS.store(p, SeqCst);
    let _ = std::thread::Builder::new().stack_size(64 << 10).spawn(|| unsafe {
        // (none of the program's signals are for this one)
        let mut all: libc::sigset_t = std::mem::zeroed();
        libc::sigfillset(&mut all);
        libc::pthread_sigmask(libc::SIG_BLOCK, &all, std::ptr::null_mut());
        loop {
            while OPEN.load(SeqCst) == 0 { libc::syscall(libc::SYS_futex, &raw const OPEN, libc::FUTEX_WAIT | libc::FUTEX_PRIVATE_FLAG, 0u32, std::ptr::null::<libc::timespec>()); }
            for _ in 0..50 { let t = libc::timespec { tv_sec: 0, tv_nsec: 950_000 }; libc::nanosleep(&t, std::ptr::null_mut()); write(); }
            // (in this order: who's stopped from here on finds it closed and opens it again)
            OPEN.store(0, SeqCst);
            libc::mprotect(AT as _, SIZE, libc::PROT_NONE);
        }
    });
}

/// The processor stopped somebody at this address: if they only looked at the page, it's open now, and they go on as if nothing had been.
pub unsafe fn touched(at: usize, wrote: bool) -> bool {
    if at & !(SIZE - 1) != AT || wrote || OURS.load(Relaxed) == 0 { return false }
    let e = *libc::__errno_location();
    write();
    let ok = libc::mprotect(AT as _, SIZE, libc::PROT_READ) == 0;
    OPEN.store(1, SeqCst);
    libc::syscall(libc::SYS_futex, &raw const OPEN, libc::FUTEX_WAKE | libc::FUTEX_PRIVATE_FLAG, 1);
    *libc::__errno_location() = e;
    ok
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_is_read_back_whole() {
        let mut p = [0u32; 3];
        unsafe { time(p.as_mut_ptr() as usize, 0x1234_5678_9abc_def0); }
        assert_eq!(p, [0x9abc_def0, 0x1234_5678, 0x1234_5678]);
    }
    #[test]
    fn a_wrong_address_isnt_ours() { unsafe { assert!(!touched(0x1000, false) && !touched(AT + 5000, false)); } }
}
