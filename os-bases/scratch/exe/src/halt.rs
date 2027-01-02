//! SuspendThread, and looking at a stopped thread's registers: what programs that clean up their own memory (Go, Mono, Boehm's) do with all their threads.
//!
//! A thread is stopped by a signal, and waits in there until it may go on. But it isn't left just anywhere: in the middle of our own code, or of Linux'
//! libraries, it may hold a lock that everybody else needs, and the program would stand still. So it stops only in the program's own code, or where it
//! waits for something and holds nothing. Anywhere else it goes on, and is asked again a moment later: that code is never long.
use std::{cell::{Cell, RefCell}, sync::{atomic::{AtomicBool, AtomicPtr, AtomicU32, AtomicUsize, Ordering::SeqCst}, Arc, Mutex, Weak}, time::{Duration, Instant}};

use crate::{facts::*, k32::{self, Thing, Thread}, old, win::*};

#[derive(Default)]
pub struct Halt {
    /// How often it was told to stop, less how often to go on.
    count: AtomicU32,
    /// It stands: what it was doing is at `at`.
    stands: AtomicU32,
    at: AtomicUsize,
    /// It was in our own code: its registers are ours, not the program's.
    ours: AtomicBool,
    /// It was asked and couldn't stop there.
    not_now: AtomicU32,
}
impl Halt { pub fn new(stopped: bool) -> Halt { Halt { count: AtomicU32::new(stopped as u32), ..Halt::default() } } }

thread_local! {
    static ME: Cell<*const Halt> = const { Cell::new(std::ptr::null()) };
    static MINE: RefCell<Option<Arc<Thread>>> = const { RefCell::new(None) };
    /// It waits for something and holds nothing of ours.
    static RESTS: Cell<bool> = const { Cell::new(false) };
    /// It stops itself: wherever that is.
    static HERE: Cell<bool> = const { Cell::new(false) };
    /// Only a look at its own registers: where they go.
    static LOOK: Cell<usize> = const { Cell::new(0) };
}
static ALL: Mutex<Vec<Weak<Thread>>> = Mutex::new(Vec::new());

/// Around a wait without an end, in which a thread may be stopped.
pub fn rests<T>(f: impl FnOnce() -> T) -> T { let was = RESTS.with(|r| r.replace(true)); let r = f(); RESTS.with(|r| r.set(was)); r }
/// A thread of the program's begins: from now on it can be stopped. One that was made standing stands here.
pub fn begins(t: &Arc<Thread>) {
    MINE.with(|m| *m.borrow_mut() = Some(t.clone()));
    ME.with(|m| m.set(&t.halt));
    { let mut a = ALL.lock().unwrap(); a.retain(|t| t.strong_count() > 0); a.push(Arc::downgrade(t)); }
    if t.halt.count.load(SeqCst) > 0 { here(); }
}
pub fn ends() { ME.with(|m| m.set(std::ptr::null())); MINE.with(|m| m.borrow_mut().take()); }
/// The thread that asks: also the first one, which nobody made.
pub fn mine() -> Arc<Thread> {
    if let Some(t) = MINE.with(|m| m.borrow().clone()) { return t }
    let t = Arc::new(Thread { ended: Mutex::new(None), id: AtomicU32::new(crate::sync::me()), halt: Halt::default() });
    begins(&t);
    t
}
fn here() { HERE.with(|h| h.set(true)); call(unsafe { libc::syscall(libc::SYS_gettid) } as u32); HERE.with(|h| h.set(false)); }

/// On the way back to the program: one that was told to stop and couldn't in the middle of our code stands here.
pub fn door() { let m = ME.with(|m| m.get()); if !m.is_null() && unsafe { (*m).count.load(SeqCst) } > 0 { here(); } }

fn number() -> i32 { libc::SIGRTMIN() + 8 }
fn call(id: u32) -> bool { unsafe { libc::syscall(libc::SYS_tgkill, libc::getpid(), id as i32, number()) == 0 } }
pub unsafe fn set_up() {
    let mut a: libc::sigaction = std::mem::zeroed();
    a.sa_sigaction = if old::on() { old::halt_entry() } else { halted as *const () as usize };
    // (what was being waited for goes on by itself afterwards, and it stands on a stack beside the program's, which is left as it is)
    a.sa_flags = libc::SA_SIGINFO | libc::SA_ONSTACK | libc::SA_RESTART;
    libc::sigaction(number(), &a, std::ptr::null_mut());
}
/// 32 bit threads get no signals but those that stop them.
pub unsafe fn let_in(m: *mut libc::sigset_t) { libc::sigdelset(m, number()); }

fn wait(a: &AtomicU32, was: u32, ms: i64) { let t = libc::timespec { tv_sec: 0, tv_nsec: ms * 1_000_000 }; unsafe { libc::syscall(libc::SYS_futex, a as *const _, libc::FUTEX_WAIT | libc::FUTEX_PRIVATE_FLAG, was, if ms < 0 { std::ptr::null() } else { &raw const t }); } }

/// Where Linux' own code is: ours and its libraries'. Made anew when a library has come; what's read by a stopped thread is never given back.
static LINUX: AtomicPtr<Vec<(usize, usize)>> = AtomicPtr::new(std::ptr::null_mut());
fn look_around() {
    unsafe extern "C" fn first(i: *mut libc::dl_phdr_info, _: usize, n: *mut libc::c_void) -> i32 { *(n as *mut u64) = (*i).dlpi_adds + 1; 1 }
    static SEEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let mut n = 0u64;
    unsafe { libc::dl_iterate_phdr(Some(first), &raw mut n as _); }
    if SEEN.load(SeqCst) == n { return }
    let me = std::env::current_exe().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    let v: Vec<(usize, usize)> = std::fs::read_to_string("/proc/self/maps").unwrap_or_default().lines().filter_map(|l| {
        let (at, rest) = l.split_once(' ')?;
        let name = rest.split_whitespace().nth(4).unwrap_or("");
        let (a, b) = at.split_once('-')?;
        (rest.as_bytes().get(2) == Some(&b'x') && (name.contains(".so") || name.starts_with("[v") || !me.is_empty() && rest.contains(me.as_str()))).then_some((usize::from_str_radix(a, 16).ok()?, usize::from_str_radix(b, 16).ok()?))
    }).collect();
    LINUX.store(Box::into_raw(Box::new(v)), SeqCst);
    SEEN.store(n, SeqCst);
}

/// (nothing in here may ask for memory or a lock: the thread could be in the middle of just that)
pub unsafe extern "C" fn halted(_: i32, _: *mut libc::siginfo_t, ctx: *mut libc::c_void) {
    let look = LOOK.with(|l| l.replace(0));
    let g = &(*(ctx as *const libc::ucontext_t)).uc_mcontext.gregs;
    if look != 0 { copy(ctx as *const libc::ucontext_t, look as *mut Seen); return }
    let me = ME.with(|m| m.get());
    if me.is_null() { return }
    let (h, errno) = (&*me, *libc::__errno_location());
    if h.count.load(SeqCst) == 0 { return }
    let ip = g[libc::REG_RIP as usize] as usize;
    let all = LINUX.load(SeqCst);
    let ours = if old::on() { g[libc::REG_CSGSFS as usize] & 0xffff != 0x23 || old::between(ip) } else { all.is_null() || (&*all).iter().any(|r| ip >= r.0 && ip < r.1) };
    if ours && !HERE.with(|h| h.get()) && !(!old::between(ip) && waits(g, ip, RESTS.with(|r| r.get()))) {
        h.not_now.fetch_add(1, SeqCst);
        crate::sync::wake(&h.not_now, i32::MAX);
        *libc::__errno_location() = errno;
        return
    }
    h.at.store(ctx as usize, SeqCst);
    h.ours.store(ours, SeqCst);
    loop {
        h.stands.store(1, SeqCst);
        crate::sync::wake(&h.stands, i32::MAX);
        loop { let n = h.count.load(SeqCst); if n == 0 { break } wait(&h.count, n, -1); }
        h.stands.store(0, SeqCst);
        // (told to stop again before it had gone on: who asked may have seen it standing)
        if h.count.load(SeqCst) == 0 { break }
    }
    *libc::__errno_location() = errno;
}
/// Whether it was waiting in Linux when the signal came. Linux then leaves it right at the call, to be made again, or right after it, interrupted.
unsafe fn waits(g: &[i64; 23], ip: usize, rests: bool) -> bool {
    const CALL: [u8; 2] = [0x0f, 0x05];
    let (a, at) = (g[libc::REG_RAX as usize], |p: usize| *(p as *const [u8; 2]) == CALL);
    if a == -(libc::EINTR as i64) { return at(ip - 2) }
    // (a lock of ours is waited for by the same call as the program's: only where it's said that nothing is held)
    at(ip) && (matches!(a, libc::SYS_read | libc::SYS_readv | libc::SYS_recvfrom | libc::SYS_recvmsg | libc::SYS_accept | libc::SYS_accept4 | libc::SYS_connect | libc::SYS_wait4) || a == libc::SYS_futex && rests)
}

/// Stops it, and comes back when it stands. Gives how often it had been told before.
fn stop(t: &Thread) -> Result<u32, u32> {
    look_around();
    let h = &t.halt;
    let was = h.count.fetch_add(1, SeqCst);
    let id = t.id.load(SeqCst);
    if id == crate::sync::me() { here(); return Ok(was) }
    let (end, mut pause) = (Instant::now() + Duration::from_secs(3), 0);
    loop {
        let n = h.not_now.load(SeqCst);
        if h.stands.load(SeqCst) == 1 { return Ok(was) }
        if t.ended.lock().unwrap().is_some() || !call(id) || Instant::now() > end { go_on(h); return Err(ERROR_ACCESS_DENIED) }
        // (either it stands, or it says that it can't just now)
        let asked = Instant::now();
        while h.stands.load(SeqCst) == 0 && h.not_now.load(SeqCst) == n && asked.elapsed() < Duration::from_millis(20) { wait(&h.stands, 0, 1); }
        if h.stands.load(SeqCst) == 0 { if pause > 3 { std::thread::sleep(Duration::from_micros(20 << pause.min(4))); } else { std::thread::yield_now(); } pause += 1; }
    }
}
fn go_on(h: &Halt) -> u32 { let was = h.count.fetch_update(SeqCst, SeqCst, |n| n.checked_sub(1)).unwrap_or(0); if was == 1 { crate::sync::wake(&h.count, i32::MAX); } was }
pub fn resume(t: &Thread) -> u32 { go_on(&t.halt) }

/// A thread's registers, as Linux has them.
#[repr(C, align(16))]
pub struct Seen { pub regs: [i64; 23], pub maths: [u32; 128] }
unsafe fn copy(u: *const libc::ucontext_t, to: *mut Seen) {
    (*to).regs = (*u).uc_mcontext.gregs;
    // (behind the registers themselves, 416 bytes, Linux keeps notes of its own)
    let f = (*u).uc_mcontext.fpregs as *const u32;
    if !f.is_null() { std::ptr::copy_nonoverlapping(f, &raw mut (*to).maths as *mut u32, 104); }
}
fn thread(h: Handle) -> Option<Arc<Thing>> { if h == BAD - 1 { return Some(Arc::new(Thing::Thread(mine()))) } let t = k32::get(h); if t.is_none() { set_error(err::HANDLE); } t }
pub unsafe fn seen(h: Handle) -> Option<Seen> {
    let t = thread(h)?;
    let Thing::Thread(t) = &*t else { set_error(ERROR_NOT_SUPPORTED); return None };
    let mut s = Seen { regs: [0; 23], maths: [0; 128] };
    if t.id.load(SeqCst) == crate::sync::me() { LOOK.with(|l| l.set(&raw mut s as usize)); call(crate::sync::me()); return Some(s) }
    // (one that's running is stopped for the look: what it says would be nothing otherwise)
    if let Err(e) = stop(t) { set_error(e); return None }
    copy(t.halt.at.load(SeqCst) as *const libc::ucontext_t, &mut s);
    go_on(&t.halt);
    Some(s)
}
/// Other registers for it, from when it goes on. `f` says what changes.
pub unsafe fn change(h: Handle, f: impl FnOnce(&mut Seen)) -> i32 {
    let Some(t) = thread(h) else { return 0 };
    let Thing::Thread(t) = &*t else { set_error(ERROR_NOT_SUPPORTED); return 0 };
    if t.id.load(SeqCst) == crate::sync::me() { set_error(ERROR_NOT_SUPPORTED); return 0 }
    if let Err(e) = stop(t) { set_error(e); return 0 }
    let u = t.halt.at.load(SeqCst) as *mut libc::ucontext_t;
    let ours = t.halt.ours.load(SeqCst);
    let mut s = Seen { regs: [0; 23], maths: [0; 128] };
    copy(u, &mut s);
    let was = s.regs;
    f(&mut s);
    // (in the middle of our own code there's nothing of the program's to change, and torn out of it, it would leave things half done)
    let ok = !ours || was == s.regs;
    if ok && !ours {
        (*u).uc_mcontext.gregs = s.regs;
        // (a bit in there that this processor doesn't have would end us)
        s.maths[6] &= 0xffff;
        let f = (*u).uc_mcontext.fpregs as *mut u32;
        if !f.is_null() { std::ptr::copy_nonoverlapping(s.maths.as_ptr(), f, 104); }
    }
    go_on(&t.halt);
    if !ok { set_error(ERROR_NOT_SUPPORTED); }
    ok as i32
}

// ---- CONTEXT for 64 bit: where each register is, and which part of it was asked for
pub const WHOLE: &[(usize, i32)] = &[(0x78, libc::REG_RAX), (0x80, libc::REG_RCX), (0x88, libc::REG_RDX), (0x90, libc::REG_RBX), (0xa0, libc::REG_RBP), (0xa8, libc::REG_RSI), (0xb0, libc::REG_RDI), (0xb8, libc::REG_R8), (0xc0, libc::REG_R9), (0xc8, libc::REG_R10), (0xd0, libc::REG_R11), (0xd8, libc::REG_R12), (0xe0, libc::REG_R13), (0xe8, libc::REG_R14), (0xf0, libc::REG_R15)];
const FLAGS: usize = 0x30;
const RSP: usize = 0x98;
const RIP: usize = 0xf8;
/// What a program may change of the flags.
pub const MAY: i64 = 0xcd5;

win! {
    fn SuspendThread(h: Handle) -> u32 {
        let Some(t) = thread(h) else { return u32::MAX };
        match &*t { Thing::Thread(t) => stop(t).unwrap_or_else(|e| { set_error(e); u32::MAX }), Thing::Program(p) => p.hold(), _ => { set_error(err::HANDLE); u32::MAX } }
    }
    fn OpenThread(access: u32, inherit: i32, id: u32) -> Handle {
        if id == crate::sync::me() { return k32::add(Thing::Thread(mine())) }
        let t = ALL.lock().unwrap().iter().filter_map(Weak::upgrade).find(|t| t.id.load(SeqCst) == id && t.ended.lock().unwrap().is_none());
        match t { Some(t) => k32::add(Thing::Thread(t)), None => { set_error(ERROR_INVALID_PARAMETER); 0 } }
    }
    fn GetThreadContext(h: Handle, c: *mut u8) -> i32 {
        let Some(s) = seen(h) else { return 0 };
        let want = *(c.add(FLAGS) as *const u32);
        let put = |o: usize, v: i64| (c.add(o) as *mut i64).write_unaligned(v);
        let two = |o: usize, v: u16| (c.add(o) as *mut u16).write_unaligned(v);
        let r = |n: i32| s.regs[n as usize];
        // (segments are the same for everybody here, and there are no traps of the processor's to show)
        if want & 1 != 0 { put(RIP, r(libc::REG_RIP)); put(RSP, r(libc::REG_RSP)); (c.add(0x44) as *mut u32).write_unaligned(r(libc::REG_EFL) as u32); two(0x38, 0x33); two(0x42, 0x2b); }
        if want & 2 != 0 { for (o, n) in WHOLE { put(*o, r(*n)); } }
        if want & 4 != 0 { for (o, v) in [(0x3a, 0x2b), (0x3c, 0x2b), (0x3e, 0x53), (0x40, 0x2b)] { two(o, v); } }
        if want & 8 != 0 { std::ptr::copy_nonoverlapping(s.maths.as_ptr() as *const u8, c.add(0x100), 512); (c.add(0x34) as *mut u32).write_unaligned(s.maths[6]); }
        if want & 16 != 0 { for i in 0..6 { put(0x48 + i * 8, 0); } }
        1
    }
    fn SetThreadContext(h: Handle, c: *const u8) -> i32 {
        let want = *(c.add(FLAGS) as *const u32);
        let of = |o: usize| (c.add(o) as *const i64).read_unaligned();
        // (stopping where memory is touched isn't here: better said than never done)
        if want & 16 != 0 && (0..6).any(|i| of(0x48 + i * 8) != 0) { set_error(ERROR_NOT_SUPPORTED); return 0 }
        change(h, |s| {
            if want & 1 != 0 { s.regs[libc::REG_RIP as usize] = of(RIP); s.regs[libc::REG_RSP as usize] = of(RSP); let f = &mut s.regs[libc::REG_EFL as usize]; *f = *f & !MAY | of(0x40) >> 32 & MAY; }
            if want & 2 != 0 { for (o, n) in WHOLE { s.regs[*n as usize] = of(*o); } }
            if want & 8 != 0 { std::ptr::copy_nonoverlapping(c.add(0x100), s.maths.as_mut_ptr() as *mut u8, 416); }
        })
    }
}
