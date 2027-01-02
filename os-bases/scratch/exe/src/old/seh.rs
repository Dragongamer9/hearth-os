//! Errors in a 32 bit program: each function that wants to know of them puts itself at the front of a list on the stack, which begins at fs:[0]. That list is
//! gone through, as Microsoft's "Structured Exception Handling" and the headers (EXCEPTION_RECORD, CONTEXT) describe it.

use std::{arch::asm, sync::atomic::{AtomicU32, Ordering::SeqCst}};

use super::{call, call_with, full, teb, Full, Raw, Regs};
use crate::{run, unwind};

/// EXCEPTION_RECORD.
#[repr(C)]
pub struct Record { pub code: u32, pub flags: u32, pub next: u32, pub at: u32, pub count: u32, pub info: [u32; 15] }
pub const LEAVING: u32 = 2 | 4;

/// CONTEXT, 716 bytes: the registers by where each is, the last 512 as the processor keeps its math registers.
#[repr(C, align(16))]
pub struct Context([u32; 180]);
const EDI: usize = 0x9c;
const ESI: usize = 0xa0;
const EBX: usize = 0xa4;
const EDX: usize = 0xa8;
const ECX: usize = 0xac;
const EAX: usize = 0xb0;
const EBP: usize = 0xb4;
const EIP: usize = 0xb8;
const FLAGS: usize = 0xc0;
const ESP: usize = 0xc4;
const MATHS: usize = 0xcc;
#[repr(C, align(16))]
struct Fx([u32; 128]);

impl Context {
    fn at(&self, o: usize) -> u32 { self.0[o / 4] }
    fn set(&mut self, o: usize, v: u32) { self.0[o / 4] = v }
    unsafe fn new(maths: *const u32) -> Context {
        let mut c = Context([0; 180]);
        c.set(0, 0x1_003f);
        for (o, v) in [(0x8c, 0x2b), (0x90, 0x53), (0x94, 0x2b), (0x98, 0x2b), (0xbc, 0x23), (0xc8, 0x2b)] { c.set(o, v); }
        std::ptr::copy_nonoverlapping(maths, c.0.as_mut_ptr().add(MATHS / 4), 128);
        // (FloatSave says again how its math part is set)
        let m = *maths;
        c.set(0x1c, 0xffff_0000 | m & 0xffff);
        c.set(0x20, 0xffff_0000 | m >> 16);
        c.set(0x24, 0xffff_ffff);
        c
    }
    /// The program as it is once a call of ours that takes `pop` bytes off the stack is over.
    unsafe fn of(r: &Regs, pop: u32) -> Context {
        let mut m = Fx([0; 128]);
        asm!("fxsave [{}]", in(reg) &mut m, options(nostack));
        let mut c = Context::new(m.0.as_ptr());
        for (o, v) in [(EDI, r.edi), (ESI, r.esi), (EBX, r.ebx), (EDX, r.edx), (ECX, r.ecx), (EAX, r.eax), (EBP, r.ebp), (EIP, r.ret), (FLAGS, r.flags), (ESP, r.sp() + pop)] { c.set(o, v); }
        c
    }
    /// For who looks for what went wrong: the registers, and what on the stack is an address in the program.
    unsafe fn say(&self) {
        eprintln!("eip {:#x} esp {:#x} ebp {:#x} eax {:#x} ebx {:#x} ecx {:#x} edx {:#x} esi {:#x} edi {:#x}", self.at(EIP), self.at(ESP), self.at(EBP), self.at(EAX), self.at(EBX), self.at(ECX), self.at(EDX), self.at(ESI), self.at(EDI));
        let mut p = self.at(ESP) & !3;
        let mut n = 0;
        while p < stack().1 && n < 24 {
            let v = *(p as usize as *const u32);
            if let Some(m) = crate::pe::module_at(v as usize) { eprint!(" {:#x}:{:#x}", p, v as usize - m.0); n += 1; }
            p += 4;
        }
        eprintln!();
    }
    /// On with the program, just so.
    unsafe fn go(&self) -> ! {
        let mut m = Fx([0; 128]);
        std::ptr::copy_nonoverlapping(self.0.as_ptr().add(MATHS / 4), m.0.as_mut_ptr(), 128);
        // (a bit that this processor doesn't have would stop it)
        m.0[6] &= 0xffff;
        let maths = self.at(0) & 0x20 != 0;
        full(&Full { edi: self.at(EDI), esi: self.at(ESI), ebp: self.at(EBP), ebx: self.at(EBX), edx: self.at(EDX), ecx: self.at(ECX), eax: self.at(EAX), eip: self.at(EIP), flags: self.at(FLAGS) & 0xcd5 | 0x202, esp: self.at(ESP), fx: if maths { &m as *const Fx as usize } else { 0 } })
    }
}

const REGS: [(usize, i32); 7] = [(EDI, libc::REG_RDI), (ESI, libc::REG_RSI), (EBX, libc::REG_RBX), (EDX, libc::REG_RDX), (ECX, libc::REG_RCX), (EAX, libc::REG_RAX), (EBP, libc::REG_RBP)];
/// A stopped thread's registers (halt.rs), those that are asked for.
pub unsafe fn shown(s: &crate::halt::Seen, to: *mut u32) {
    let want = *to;
    let mut c = Context::new(s.maths.as_ptr());
    let ours = s.regs[libc::REG_CSGSFS as usize] & 0xffff != 0x23;
    for (o, n) in REGS.into_iter().chain([(EIP, libc::REG_RIP), (FLAGS, libc::REG_EFL), (ESP, libc::REG_RSP)]) { c.set(o, s.regs[n as usize] as u32); }
    // (in our own code: half of an address of ours could look like one of the program's)
    if ours { c.set(EIP, super::way_in()); }
    // (the last part is the whole of the math registers, as newer programs ask for them)
    for (bit, from, n) in [(1, EBP, 6), (2, EDI, 6), (4, 0x8c, 4), (8, 0x1c, 28), (16, 4, 6), (32, MATHS, 128)] { if want & bit != 0 { std::ptr::copy_nonoverlapping(c.0.as_ptr().add(from / 4), to.add(from / 4), n); } }
}
/// A thread that gives itself other registers.
pub unsafe fn go_on(c: *const u32) -> ! { (*(c as *const Context)).go() }
pub unsafe fn traps(c: *const u32) -> bool { *c & 16 != 0 && (1..7).any(|i| *c.add(i) != 0) }
pub unsafe fn wanted(c: *const u32, s: &mut crate::halt::Seen) {
    let (want, of) = (*c, |o: usize| *c.add(o / 4) as i64);
    if want & 1 != 0 { for (o, n) in [(EBP, libc::REG_RBP), (EIP, libc::REG_RIP), (ESP, libc::REG_RSP)] { s.regs[n as usize] = of(o); } let f = &mut s.regs[libc::REG_EFL as usize]; *f = *f & !crate::halt::MAY | of(FLAGS) & crate::halt::MAY; }
    if want & 2 != 0 { for (o, n) in &REGS[..6] { s.regs[*n as usize] = of(*o); } }
    if want & 32 != 0 { std::ptr::copy_nonoverlapping(c.add(MATHS / 4), s.maths.as_mut_ptr(), 104); }
}

pub fn first() -> u32 { unsafe { *(teb() as *const u32) } }
pub fn set_first(f: u32) { unsafe { *(teb() as *mut u32) = f } }
fn stack() -> (u32, u32) { unsafe { let t = teb() as *const u32; (*t.add(2), *t.add(1)) } }
fn low<T>(p: *const T) -> u32 { p as usize as u32 }

/// Asks each in turn. True when one put it right and the program goes on where it was.
unsafe fn ask(rec: &mut Record, ctx: &mut Context) -> bool {
    let all = FIRST_WORD.lock().unwrap().clone();
    for f in all { let p = [low(rec), low(ctx)]; if call(f, [low(&p), 0, 0, 0]) == u32::MAX { return true } }
    let (bottom, top) = stack();
    let mut f = first();
    while f != u32::MAX {
        if f < bottom || f > top - 8 || f % 4 != 0 { rec.flags |= 8; return false }
        let mut other = 0u32;
        let said = call(*((f + 4) as usize as *const u32), [low(rec), f, low(ctx), low(&raw mut other)]);
        if said == 0 { return rec.flags & 1 == 0 }
        f = *(f as usize as *const u32);
    }
    false
}

/// Who's asked before everybody on the list.
static FIRST_WORD: std::sync::Mutex<Vec<u32>> = std::sync::Mutex::new(Vec::new());
pub fn first_word(f: u32, first: bool) -> u32 { let mut v = FIRST_WORD.lock().unwrap(); if first { v.insert(0, f) } else { v.push(f) } f }
pub fn no_first_word(f: u32) -> u32 { let mut v = FIRST_WORD.lock().unwrap(); let n = v.len(); v.retain(|x| *x != f); (v.len() < n) as u32 }
static LAST_WORD: AtomicU32 = AtomicU32::new(0);
pub fn last_word(f: u32) -> u32 { LAST_WORD.swap(f, SeqCst) }

/// Nobody took it: the one asked last, and then the program is over.
unsafe fn nobody(rec: &mut Record, ctx: &mut Context) -> ! {
    let f = LAST_WORD.load(SeqCst);
    if f != 0 {
        let p = [low(rec), low(ctx)];
        if call(f, [low(&p), 0, 0, 0]) == u32::MAX { ctx.go() }
    }
    if std::env::var_os("BRACKHORN_EXE_LOG").is_some() { ctx.say(); }
    let mut r = unwind::Record { code: rec.code, flags: rec.flags, next: 0, at: rec.at as u64, count: rec.count, info: [0; 15] };
    for (a, b) in r.info.iter_mut().zip(rec.info) { *a = b as u64; }
    run::stopped(&r, ctx.at(EIP) as usize)
}

/// Every one in the list before `frame` is told to put its things away and taken off. 0: all of them, the thread is ending.
pub unsafe fn unwind_to(frame: u32, rec: *mut Record, r: &Regs) { let mut c = Context::of(r, 0); unwind_in(frame, rec, &mut c) }
pub unsafe fn unwind_in(frame: u32, rec: *mut Record, c: *mut Context) {
    let mut own = Record { code: 0xc000_0027, flags: 0, next: 0, at: (*c).at(EIP), count: 0, info: [0; 15] };
    let rec = if rec.is_null() { &mut own } else { &mut *rec };
    rec.flags |= if frame == 0 { LEAVING } else { 2 };
    let (bottom, top) = stack();
    loop {
        let f = first();
        if f == frame || f == u32::MAX || f < bottom || f > top - 8 { break }
        let mut other = 0u32;
        call(*((f + 4) as usize as *const u32), [low(rec), f, low(c), low(&raw mut other)]);
        set_first(*(f as usize as *const u32));
    }
}

pub fn raw(n: &str) -> Option<(Raw, u32)> {
    Some(match n {
        "RaiseException" => (raise_exception as Raw, 16),
        "RtlUnwind" => (rtl_unwind as Raw, 16),
        "RtlCaptureContext" => (capture as Raw, 4),
        _ => return None,
    })
}
unsafe fn capture(r: &mut Regs) { let c = Context::of(r, 4); std::ptr::copy_nonoverlapping(c.0.as_ptr(), r.arg(0) as usize as *mut u32, 179) }
unsafe fn raise_exception(r: &mut Regs) { let (n, a) = (r.arg(2), r.arg(3) as usize as *const u32); raise(r, r.arg(0), r.arg(1), if a.is_null() { &[] } else { std::slice::from_raw_parts(a, n.min(15) as usize) }, 16) }
/// An error the program throws itself, in a call that takes `pop` bytes off the stack.
pub unsafe fn raise(r: &Regs, code: u32, flags: u32, info: &[u32], pop: u32) {
    let mut c = Context::of(r, pop);
    let mut e = Record { code, flags: flags & 1, next: 0, at: r.ret, count: info.len() as u32, info: [0; 15] };
    e.info[..info.len()].copy_from_slice(info);
    if ask(&mut e, &mut c) { c.go() }
    // (only told to a debugger)
    if code == 0x406d_1388 || code == 0x4001_0006 { return }
    nobody(&mut e, &mut c)
}
unsafe fn rtl_unwind(r: &mut Regs) {
    unwind_to(r.arg(0), r.arg(2) as usize as *mut Record, r);
    r.eax = r.arg(3);
    if r.arg(1) != 0 { r.ret = r.arg(1); }
}

/// The processor stopped something: the program's own code is asked about it as above, in our own it's over. Comes here with Linux' fs (see bh_crash).
/// Gives 1 when everything stays as it was.
pub unsafe extern "C" fn crashed(sig: i32, info: *mut libc::siginfo_t, ctx: *mut libc::c_void) -> u8 {
    let u = &mut *(ctx as *mut libc::ucontext_t);
    if sig == libc::SIGSEGV && crate::shared::touched((*info).si_addr() as usize, u.uc_mcontext.gregs[libc::REG_ERR as usize] & 2 != 0) { return 1 }
    let g = &mut u.uc_mcontext.gregs;
    let (bottom, top) = stack();
    let sp = g[libc::REG_RSP as usize] as u32;
    if g[libc::REG_CSGSFS as usize] & 0xffff != 0x23 { run::crashed(sig, info, ctx); return 0 }
    // (its stack is used up, or isn't one: nobody can be asked there)
    // (programs made with Go have stacks of their own, anywhere, and somebody who's asked first)
    let full = sp < bottom + 8192 && sp as u64 + 65536 > bottom as u64;
    if full || (sp < bottom || sp > top) && FIRST_WORD.lock().unwrap().is_empty() { run::stopped(&unwind::Record { code: if full { 0xc000_00fd } else { 0xc000_0005 }, flags: 0, next: 0, at: 0, count: 2, info: { let mut i = [0; 15]; i[1] = (*info).si_addr() as u64; i } }, g[libc::REG_RIP as usize] as usize) }
    let (trap, addr) = (g[libc::REG_TRAPNO as usize], (*info).si_addr() as usize as u32);
    let mut ip = g[libc::REG_RIP as usize] as u32;
    let mut r = Record { code: 0xc000_0094, flags: 0, next: 0, at: 0, count: 0, info: [0; 15] };
    match sig {
        libc::SIGSEGV | libc::SIGBUS => {
            let err = g[libc::REG_ERR as usize];
            (r.code, r.count) = (0xc000_0005, 2);
            // (reading, writing or running; without a page's address it's told as -1)
            if trap == 14 { r.info[0] = if err & 16 != 0 { 8 } else { (err >> 1 & 1) as u32 }; r.info[1] = addr; } else { r.info[1] = u32::MAX; }
        }
        libc::SIGILL => r.code = 0xc000_001d,
        libc::SIGTRAP => if trap == 3 { r.code = 0x8000_0003; ip -= 1; } else { r.code = 0x8000_0004; },
        // (the old math part and the new one have their own errors; 0 is an ordinary division)
        _ => if trap == 16 || trap == 19 { r.code = 0xc000_0090; },
    }
    r.at = ip;
    let none = [0x0000_037fu32; 128];
    let mut c = Context::new(if u.uc_mcontext.fpregs.is_null() { none.as_ptr() } else { u.uc_mcontext.fpregs as *const u32 });
    for (o, n) in [(EDI, libc::REG_RDI), (ESI, libc::REG_RSI), (EBX, libc::REG_RBX), (EDX, libc::REG_RDX), (ECX, libc::REG_RCX), (EAX, libc::REG_RAX), (EBP, libc::REG_RBP), (FLAGS, libc::REG_EFL), (ESP, libc::REG_RSP)] { c.set(o, g[n as usize] as u32); }
    c.set(EIP, ip);
    // The thread goes on in the one that asks, in 64 bit, with both on its own stack.
    let mut at = (sp as usize - 64) & !15;
    at -= size_of::<Context>();
    let cp = at;
    (at as *mut Context).write(c);
    at -= size_of::<Record>().next_multiple_of(16);
    (at as *mut Record).write(r);
    g[libc::REG_RDI as usize] = at as i64;
    g[libc::REG_RSI as usize] = cp as i64;
    g[libc::REG_RSP as usize] = at as i64 - 8;
    g[libc::REG_RIP as usize] = fault as *const () as i64;
    g[libc::REG_EFL as usize] &= !0x500;
    g[libc::REG_CSGSFS as usize] = g[libc::REG_CSGSFS as usize] & !0xffff | 0x33;
    0
}
unsafe extern "C" fn fault(r: *mut Record, c: *mut Context) -> ! {
    if ask(&mut *r, &mut *c) { (*c).go() }
    nobody(&mut *r, &mut *c)
}

// ---- __try, __except and __finally in C, as Matt Pietrek's "A Crash Course on the Depths of Win32 Structured Exception Handling" (Microsoft Systems Journal,
// January 1997) shows them: in a function's own place in the list are also its table of blocks, and how deep it is in them. Each block: the one around it, who's
// asked, and what's done. These are pieces of that function: they're run with its ebp, 16 further on.
struct Blocks { frame: u32, table: u32, none: u32 }
impl Blocks {
    unsafe fn word(&self, o: i32) -> *mut u32 { self.frame.wrapping_add(o as u32) as usize as *mut u32 }
    unsafe fn block(&self, n: u32) -> [u32; 3] { *((self.table + n * 12) as usize as *const [u32; 3]) }
    fn ebp(&self) -> u32 { self.frame + 16 }
    /// Out of every block up to `to`: what's in their __finally is done.
    unsafe fn out(&self, to: u32) {
        loop {
            let n = *self.word(12);
            if n == self.none || n == to { break }
            let b = self.block(n);
            *self.word(12) = b[0];
            if b[1] == 0 { call_with(b[2], self.ebp(), 0, [0; 2]); }
        }
    }
    unsafe fn handle(&self, rec: *mut Record, ctx: *mut Context) -> u32 {
        if (*rec).flags & LEAVING != 0 { self.out(self.none); return 1 }
        let both = [low(rec), low(ctx)];
        *self.word(-4) = low(&both);
        let mut n = *self.word(12);
        while n != self.none {
            let b = self.block(n);
            if b[1] != 0 {
                let said = call_with(b[1], self.ebp(), 0, [0; 2]) as i32;
                if said < 0 { return 0 }
                if said > 0 {
                    unwind_in(self.frame, rec, ctx);
                    self.out(n);
                    *self.word(12) = b[0];
                    // (it finds its own stack again by itself, from where it was kept)
                    full(&Full { edi: 0, esi: 0, ebp: self.ebp(), ebx: 0, edx: 0, ecx: 0, eax: (*rec).code, eip: b[2], flags: 0x202, esp: *self.word(-8), fx: 0 })
                }
            }
            n = b[0];
        }
        1
    }
}
pub unsafe fn handler3(r: &mut Regs) { let f = r.arg(1); r.eax = Blocks { frame: f, table: *((f + 8) as usize as *const u32), none: u32::MAX }.handle(r.arg(0) as usize as _, r.arg(2) as usize as _) }
/// The newer one: where the table is, is mixed with a number of the program's, and four words come before it.
pub unsafe fn handler4(r: &mut Regs) { let f = r.arg(3); r.eax = Blocks { frame: f, table: (*((f + 8) as usize as *const u32) ^ *(r.arg(0) as usize as *const u32)) + 16, none: -2i32 as u32 }.handle(r.arg(2) as usize as _, r.arg(4) as usize as _) }

