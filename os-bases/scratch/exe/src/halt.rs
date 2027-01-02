//! SuspendThread, and looking at a stopped thread's registers: what programs that clean up their own memory (Go, Mono, Boehm's) do with all their threads.
//!
//! A thread is stopped by a signal, and waits in there until it may go on. But it isn't left just anywhere: in the middle of our own code, or of Linux'
//! libraries, it may hold a lock that everybody else needs, and the program would stand still. So it stops only in the program's own code, or where it
//! waits for something and holds nothing. Anywhere else it goes on, and is asked again a moment later: that code is never long.
//!
//! One that calls us all the time would hardly ever be found in its own code. A 32 bit thread stands at the door when it goes back (`door`). A 64 bit one has no
//! door: the processor tells us after each of its steps where it is, until it's back in the program's code (`stepped`).
use std::{cell::{Cell, RefCell}, sync::{atomic::{AtomicBool, AtomicPtr, AtomicU32, AtomicU64, AtomicUsize, Ordering::SeqCst}, Arc, Mutex, Weak}, time::{Duration, Instant}};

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
    /// How often it answered: that it stands, or that it can't just there.
    answers: AtomicU32,
    /// It should go step by step when it can't stop, and how many steps it still may.
    slowly: AtomicBool,
    steps: AtomicU32,
    /// It's to end when it goes on: with what, and 1 above that.
    over: AtomicU64,
}
impl Halt { pub fn new(stopped: bool) -> Halt { if stopped { old::asked(1); } Halt { count: AtomicU32::new(stopped as u32), ..Halt::default() } } }

thread_local! {
    static ME: Cell<*const Halt> = const { Cell::new(std::ptr::null()) };
    static MINE: RefCell<Option<Arc<Thread>>> = const { RefCell::new(None) };
    /// It waits for something and holds nothing of ours.
    static RESTS: Cell<bool> = const { Cell::new(false) };
    /// It stops itself: wherever that is.
    static HERE: Cell<bool> = const { Cell::new(false) };
    /// Only a look at its own registers: where they go.
    static LOOK: Cell<usize> = const { Cell::new(0) };
    static KILLED: Cell<Option<u32>> = const { Cell::new(None) };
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
/// What another thread ended this one with, if one did.
pub fn killed() -> Option<u32> { KILLED.with(|k| k.get()) }
fn here() { HERE.with(|h| h.set(true)); call(unsafe { libc::syscall(libc::SYS_gettid) } as u32); HERE.with(|h| h.set(false)); }

/// On the way back to the program: one that was told to stop and couldn't in the middle of our code stands here.
pub fn door() { let m = ME.with(|m| m.get()); if !m.is_null() && unsafe { (*m).count.load(SeqCst) } > 0 { here(); } }
/// The same for the short ways of 32 bit programs (old/quick.rs).
pub extern "win64" fn quick_door() { door() }

fn number() -> i32 { libc::SIGRTMIN() + 8 }
fn call(id: u32) -> bool { unsafe { libc::syscall(libc::SYS_tgkill, libc::getpid(), id as i32, number()) == 0 } }
pub unsafe fn set_up() {
    let mut a: libc::sigaction = std::mem::zeroed();
    a.sa_sigaction = if old::on() { old::halt_entry() } else { halted as *const () as usize };
    // (what was being waited for goes on by itself afterwards, and it stands on a stack beside the program's, which is left as it is)
    a.sa_flags = libc::SA_SIGINFO | libc::SA_ONSTACK | libc::SA_RESTART;
    libc::sigaction(number(), &a, std::ptr::null_mut());
    if !old::on() { a.sa_sigaction = stepped as *const () as usize; libc::sigaction(libc::SIGTRAP, &a, std::ptr::null_mut()); }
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
    // (64 bit code in a 32 bit program is never the program's)
    let ours = if old::on() { g[libc::REG_CSGSFS as usize] & 0xffff != 0x23 || old::between(ip) } else { all.is_null() || (&*all).iter().any(|r| ip >= r.0 && ip < r.1) };
    if ours && !HERE.with(|h| h.get()) && !(!old::between(ip) && waits(g, ip, RESTS.with(|r| r.get()))) {
        let u = &mut *(ctx as *mut libc::ucontext_t);
        if !old::on() && h.slowly.load(SeqCst) && may_step(u) {
            // (already on its way: no need to begin again)
            if u.uc_mcontext.gregs[libc::REG_EFL as usize] & STEP == 0 { h.steps.store(STEPS, SeqCst); u.uc_mcontext.gregs[libc::REG_EFL as usize] |= STEP; }
        } else { answer(h); }
        *libc::__errno_location() = errno;
        return
    }
    stand(h, ctx, ours);
    *libc::__errno_location() = errno;
}
unsafe fn answer(h: &Halt) { h.answers.fetch_add(1, SeqCst); crate::sync::wake(&h.answers, i32::MAX); }
unsafe fn stand(h: &Halt, ctx: *mut libc::c_void, ours: bool) {
    // (the steps are ours, not for who looks)
    if !old::on() { (*(ctx as *mut libc::ucontext_t)).uc_mcontext.gregs[libc::REG_EFL as usize] &= !STEP; }
    h.at.store(ctx as usize, SeqCst);
    h.ours.store(ours, SeqCst);
    loop {
        h.stands.store(1, SeqCst);
        answer(h);
        loop { let n = h.count.load(SeqCst); if n == 0 { break } wait(&h.count, n, -1); }
        h.stands.store(0, SeqCst);
        // (told to stop again before it had gone on: who asked may have seen it standing)
        if h.count.load(SeqCst) == 0 { break }
    }
    let over = h.over.load(SeqCst);
    if over != 0 {
        // (out of the signal and of everything around it at once. It stood where it holds nothing, and the signal is for the next one to hear again)
        KILLED.with(|k| k.set(Some(over as u32)));
        if crate::run::way_out() != 0 {
            libc::pthread_sigmask(libc::SIG_SETMASK, &(*(ctx as *const libc::ucontext_t)).uc_sigmask, std::ptr::null_mut());
            RESTS.with(|r| r.set(false));
            HERE.with(|r| r.set(false));
            crate::run::leave(over as u32)
        }
    }
}
/// The processor's own flag for telling after each step, and after how many it's given up (some of our work, like drawing, is millions long).
const STEP: i64 = 0x100;
const STEPS: u32 = 20_000;
/// Linux ends a program that takes a step while it lets no signals in: so never up to there, and not into a new thread or program, which would go on stepping.
unsafe fn may_step(u: &libc::ucontext_t) -> bool {
    let g = &u.uc_mcontext.gregs;
    if libc::sigismember(&u.uc_sigmask, libc::SIGTRAP) != 0 { return false }
    !(*(g[libc::REG_RIP as usize] as *const [u8; 2]) == [0x0f, 0x05] && matches!(g[libc::REG_RAX as usize], libc::SYS_rt_sigprocmask | libc::SYS_clone | libc::SYS_clone3 | libc::SYS_fork | libc::SYS_vfork | libc::SYS_execve | libc::SYS_exit | libc::SYS_exit_group))
}
unsafe extern "C" fn stepped(_: i32, info: *mut libc::siginfo_t, ctx: *mut libc::c_void) {
    let u = &mut *(ctx as *mut libc::ucontext_t);
    // (a stop that's written in the program itself: nobody looks, so it ends as it always did)
    if (*info).si_code != 2 { libc::signal(libc::SIGTRAP, libc::SIG_DFL); libc::raise(libc::SIGTRAP); return }
    let me = ME.with(|m| m.get());
    let over = |u: &mut libc::ucontext_t| u.uc_mcontext.gregs[libc::REG_EFL as usize] &= !STEP;
    if me.is_null() { over(u); return }
    let (h, errno) = (&*me, *libc::__errno_location());
    let ip = u.uc_mcontext.gregs[libc::REG_RIP as usize] as usize;
    if h.count.load(SeqCst) == 0 { over(u); return }
    let all = LINUX.load(SeqCst);
    if !all.is_null() && !(&*all).iter().any(|r| ip >= r.0 && ip < r.1) { over(u); stand(h, ctx, false); }
    else if h.steps.fetch_sub(1, SeqCst) <= 1 || !may_step(u) { over(u); answer(h); }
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
    old::asked(1);
    let id = t.id.load(SeqCst);
    if id == crate::sync::me() { here(); return Ok(was) }
    let (end, mut pause) = (Instant::now() + Duration::from_secs(3), 0);
    h.slowly.store(false, SeqCst);
    loop {
        let n = h.answers.load(SeqCst);
        if h.stands.load(SeqCst) == 1 { return Ok(was) }
        if t.ended.lock().unwrap().is_some() || !call(id) || Instant::now() > end { go_on(h); return Err(ERROR_ACCESS_DENIED) }
        // (either it stands, or it says that it can't just now)
        let asked = Instant::now();
        while h.stands.load(SeqCst) == 0 && h.answers.load(SeqCst) == n && asked.elapsed() < Duration::from_millis(100) { wait(&h.answers, n, 5); }
        if h.stands.load(SeqCst) == 0 { if pause > 3 { std::thread::sleep(Duration::from_micros(20 << pause.min(4))); } else { std::thread::yield_now(); } pause += 1; if pause == 6 { h.slowly.store(true, SeqCst); } }
    }
}
fn go_on(h: &Halt) -> u32 { let was = h.count.fetch_update(SeqCst, SeqCst, |n| n.checked_sub(1)).unwrap_or(0); if was > 0 { old::asked(-1); } if was == 1 { crate::sync::wake(&h.count, i32::MAX); } was }
pub fn resume(t: &Thread) -> u32 { go_on(&t.halt) }

/// A thread's registers, as Linux has them.
#[repr(C, align(16))]
pub struct Seen { pub regs: [i64; 23], pub maths: [u32; 128], pub ours: bool }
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
    let mut s = Seen { regs: [0; 23], maths: [0; 128], ours: false };
    if t.id.load(SeqCst) == crate::sync::me() { LOOK.with(|l| l.set(&raw mut s as usize)); call(crate::sync::me()); return Some(s) }
    // (one that's running is stopped for the look: what it says would be nothing otherwise)
    if let Err(e) = stop(t) { set_error(e); return None }
    copy(t.halt.at.load(SeqCst) as *const libc::ucontext_t, &mut s);
    s.ours = t.halt.ours.load(SeqCst);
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
    let mut s = Seen { regs: [0; 23], maths: [0; 128], ours: false };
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
        // (CONTEXT_EXCEPTION_REQUEST: who asks, .NET above all, wants to know whether it's in the middle of something of the system's, where its registers say little)
        if want & 0x4000_0000 != 0 { *(c.add(FLAGS) as *mut u32) = want & !0x1800_0000 | 0x8000_0000 | if s.ours { 0x1000_0000 } else { 0 }; }
        1
    }
    fn TerminateThread(h: Handle, code: u32) -> i32 {
        let Some(t) = thread(h) else { return 0 };
        let Thing::Thread(t) = &*t else { set_error(err::HANDLE); return 0 };
        if t.id.load(SeqCst) == crate::sync::me() { KILLED.with(|k| k.set(Some(code))); crate::run::leave(code) }
        if t.ended.lock().unwrap().is_some() { return 1 }
        if let Err(e) = stop(t) { if t.ended.lock().unwrap().is_some() { return 1 } set_error(e); return 0 }
        t.halt.over.store(1 << 32 | code as u64, SeqCst);
        // (however often others told it to stop: it doesn't matter to one that's ending)
        while go_on(&t.halt) > 1 {}
        1
    }
    fn SetThreadContext(h: Handle, c: *const u8) -> i32 {
        let want = *(c.add(FLAGS) as *const u32);
        if h == BAD - 1 { crate::unwind::go_on(c as *const crate::unwind::Context) }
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
