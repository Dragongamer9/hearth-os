//! Errors a program throws and catches: what Microsoft's "x64 exception handling" describes. Every function in a program has a note of what it
//! put on the stack; with those notes the functions that are waiting are gone through, and each is asked whether the error is its own.

use std::{arch::global_asm, sync::{atomic::{AtomicUsize, Ordering::SeqCst}, Mutex}};

use crate::{pe, run};

/// CONTEXT: every register. Only ours to read and change by where each is.
#[repr(C, align(16))]
#[derive(Clone)]
pub struct Context(pub [u64; 154]);
const RSP: usize = 0x98;
const RIP: usize = 0xf8;
impl Context {
    pub fn empty() -> Self { let mut c = Context([0; 154]); c.0[6] = 0x10_000b; c }
    pub fn at(&self, o: usize) -> u64 { self.0[o / 8] }
    pub fn set(&mut self, o: usize, v: u64) { self.0[o / 8] = v }
    fn reg(&self, n: usize) -> u64 { self.at(0x78 + n * 8) }
    fn set_reg(&mut self, n: usize, v: u64) { self.set(0x78 + n * 8, v) }
}

#[repr(C)]
pub struct Record { pub code: u32, pub flags: u32, pub next: usize, pub at: u64, pub count: u32, pub info: [u64; 15] }

#[repr(C)]
pub struct Dispatch { pub pc: u64, pub base: u64, pub function: u64, pub frame: u64, pub target: u64, pub context: *mut Context, handler: u64, pub data: u64, history: usize, scope: u32, fill: u32 }

type Handler = extern "win64" fn(*mut Record, u64, *mut Context, *mut Dispatch) -> i32;

/// Notes a program made itself while running: where they are, how many, and what they count from.
static MADE: Mutex<Vec<(usize, usize, usize)>> = Mutex::new(Vec::new());

/// The note of the function an address is in: begins, ends, what it put on the stack (each counted from the program's beginning).
unsafe fn function(pc: u64) -> Option<(u64, *const [u32; 3])> {
    let (base, table, n) = pe::notes(pc as usize).or_else(|| MADE.lock().unwrap().iter().find(|m| (0..m.1).any(|i| { let f = *(m.0 as *const [u32; 3]).add(i); pc >= m.2 as u64 + f[0] as u64 && pc < m.2 as u64 + f[1] as u64 })).map(|m| (m.2, m.0, m.1)))?;
    let (at, t) = ((pc - base as u64) as u32, table as *const [u32; 3]);
    let (mut a, mut b) = (0, n);
    while a < b {
        let m = (a + b) / 2;
        let f = *t.add(m);
        if at < f[0] { b = m } else if at >= f[1] { a = m + 1 } else { return Some((base as u64, t.add(m))) }
    }
    None
}

pub unsafe fn u8_at(a: u64) -> u8 { *(a as *const u8) }
unsafe fn u16_at(a: u64) -> u16 { (a as *const u16).read_unaligned() }
pub unsafe fn u32_at(a: u64) -> u32 { (a as *const u32).read_unaligned() }
pub unsafe fn u64_at(a: u64) -> u64 { (a as *const u64).read_unaligned() }

/// Goes from a function to who called it: the registers as they were there. Gives its frame, and who handles errors in it (of that kind).
unsafe fn up(base: u64, pc: u64, f: *const [u32; 3], c: &mut Context, kind: u8) -> (u64, u64, u64) {
    let mut f = *f;
    let (mut handler, mut data, mut frame, mut first) = (0, 0, 0, true);
    loop {
        // (an odd one is another function's whole note)
        while f[2] & 1 != 0 { f = *((base + (f[2] & !1) as u64) as *const [u32; 3]); }
        let u = base + f[2] as u64;
        let (flags, count, fr) = (u8_at(u) >> 3, u8_at(u + 2) as u64, u8_at(u + 3));
        let into = if first { pc.wrapping_sub(base + f[0] as u64) } else { u64::MAX };
        let code = |i: u64| u16_at(u + 4 + i * 2);
        if first {
            let mut set = fr & 15 != 0;
            // (not yet set, when it's still at its beginning)
            if set && into < u8_at(u + 1) as u64 { set = (0..count).any(|i| code(i) >> 8 & 15 == 3 && (code(i) & 0xff) as u64 <= into); }
            frame = if set { c.reg((fr & 15) as usize) - (fr >> 4) as u64 * 16 } else { c.at(RSP) };
        }
        let mut machine = false;
        let mut i = 0;
        while i < count {
            let v = code(i);
            let (when, op, info) = ((v & 0xff) as u64, v >> 8 & 15, (v >> 12) as u64);
            let takes = match op { 1 => if info == 0 { 2 } else { 3 }, 4 | 8 | 6 => 2, 5 | 9 => 3, _ => 1 };
            let more = |k: u64| code(i + k) as u64;
            if when <= into {
                let sp = c.at(RSP);
                match op {
                    0 => { c.set_reg(info as usize, u64_at(sp)); c.set(RSP, sp + 8); }
                    1 => c.set(RSP, sp + if info == 0 { more(1) * 8 } else { more(1) | more(2) << 16 }),
                    2 => c.set(RSP, sp + info * 8 + 8),
                    3 => c.set(RSP, c.reg((fr & 15) as usize) - (fr >> 4) as u64 * 16),
                    4 => c.set_reg(info as usize, u64_at(frame + more(1) * 8)),
                    5 => c.set_reg(info as usize, u64_at(frame + (more(1) | more(2) << 16))),
                    8 | 9 => { let a = frame + if op == 8 { more(1) * 16 } else { more(1) | more(2) << 16 }; for k in 0..2 { c.set(0x1a0 + info as usize * 16 + k * 8, u64_at(a + k as u64 * 8)); } }
                    10 => { let a = sp + info * 8; c.set(RIP, u64_at(a)); c.set(RSP, u64_at(a + 24)); machine = true; }
                    _ => {}
                }
            }
            i += takes;
        }
        let after = u + 4 + (count + 1) / 2 * 4;
        if first && flags & kind != 0 && flags & 4 == 0 && into >= u8_at(u + 1) as u64 { handler = base + u32_at(after) as u64; data = after + 4; }
        if flags & 4 != 0 { f = *(after as *const [u32; 3]); first = false; continue }
        if !machine { let sp = c.at(RSP); c.set(RIP, u64_at(sp)); c.set(RSP, sp + 8); }
        return (handler, data, frame);
    }
}

fn stack() -> (u64, u64) { unsafe { (*((run::teb() + 0x10) as *const u64), *((run::teb() + 8) as *const u64)) } }
fn good(c: &Context) -> bool { let (low, high) = stack(); let s = c.at(RSP); s >= low && s + 8 <= high && s % 8 == 0 }

// While a handler is asked, what's between it and the program is our own code, which has no notes. So each time the registers of the place that's
// asked about are kept here, with how far down the stack that was: who comes to our code from inside goes on from there.
thread_local! { static ASKED: std::cell::RefCell<Vec<(u64, Box<Context>)>> = const { std::cell::RefCell::new(Vec::new()) }; }
/// The program goes on there; what was deeper on the stack is over.
pub unsafe fn go_on(c: *const Context) -> ! { resume(c) }
unsafe fn resume(c: *const Context) -> ! { let sp = (*c).at(RSP); ASKED.with(|a| a.borrow_mut().retain(|x| x.0 >= sp)); brackhorn_restore(c) }
unsafe fn asking(h: Handler, r: *mut Record, frame: u64, c: *mut Context, d: *mut Dispatch) -> i32 {
    let here = &d as *const _ as u64;
    ASKED.with(|a| { let mut a = a.borrow_mut(); a.retain(|x| x.0 > here); a.push((here, Box::new((*c).clone()))); });
    let said = h(r, frame, c, d);
    ASKED.with(|a| a.borrow_mut().retain(|x| x.0 > here));
    said
}
/// Past our own code to the program outside it; false when there's none.
unsafe fn outward(c: &mut Context) -> bool {
    let sp = c.at(RSP);
    let Some(x) = ASKED.with(|a| a.borrow().iter().filter(|x| x.0 > sp).min_by_key(|x| x.0).cloned()) else { return false };
    let next = *x.1;
    if next.at(RSP) <= sp { return false }
    *c = next;
    true
}

/// STATUS_UNWIND_CONSOLIDATE: the function in the error's first number is called when everybody between has put their things away.
pub const CATCH: u32 = 0x8000_0029;

/// Who's asked before everybody else.
static FIRST_WORD: Mutex<Vec<usize>> = Mutex::new(Vec::new());
pub fn first_word(f: usize, first: bool) -> usize { let mut v = FIRST_WORD.lock().unwrap(); if first { v.insert(0, f) } else { v.push(f) } f }
pub fn no_first_word(f: usize) -> bool { let mut v = FIRST_WORD.lock().unwrap(); let n = v.len(); v.retain(|x| *x != f); v.len() < n }
unsafe fn before(rec: &mut Record, ctx: &mut Context) {
    let all = FIRST_WORD.lock().unwrap().clone();
    for f in all { let mut p = [rec as *mut Record as usize, ctx as *mut Context as usize]; let f: extern "win64" fn(*mut [usize; 2]) -> i32 = std::mem::transmute(f); if f(&mut p) == -1 { resume(ctx) } }
}

static LAST_WORD: AtomicUsize = AtomicUsize::new(0);
pub fn last_word(f: usize) -> usize { LAST_WORD.swap(f, SeqCst) }

/// Asks everybody that's waiting, from the innermost. Comes back only when nobody takes it.
pub unsafe fn ask(rec: &mut Record, ctx: &mut Context) {
    before(rec, ctx);
    let mut c = ctx.clone();
    while good(&c) {
        let pc = c.at(RIP);
        let Some((base, f)) = function(pc) else {
            // (one without a note put nothing on the stack; outside the program there's nobody left to ask)
            if pe::module_at(pc as usize).is_none() { if outward(&mut c) { continue } break }
            let sp = c.at(RSP);
            c.set(RIP, u64_at(sp));
            c.set(RSP, sp + 8);
            continue;
        };
        let (handler, data, frame) = up(base, pc, f, &mut c, 1);
        if handler == 0 { continue }
        let mut d = Dispatch { pc, base, function: f as u64, frame, target: 0, context: ctx, handler, data, history: 0, scope: 0, fill: 0 };
        let h: Handler = std::mem::transmute(handler as usize);
        if asking(h, rec, frame, ctx, &mut d) == 0 && rec.flags & 1 == 0 { resume(ctx) }
    }
}

pub unsafe fn nobody(rec: &mut Record, ctx: &mut Context) -> ! {
    let f = LAST_WORD.load(SeqCst);
    if f != 0 {
        let mut p = [rec as *mut Record as usize, ctx as *mut Context as usize];
        let f: extern "win64" fn(*mut [usize; 2]) -> i32 = std::mem::transmute(f);
        if f(&mut p) == -1 { resume(ctx) }
    }
    run::stopped(rec, ctx.at(RIP) as usize)
}

/// RaiseException, with the registers of who called it.
unsafe extern "win64" fn raise(code: u32, flags: u32, n: u32, args: *const u64, ctx: *mut Context) {
    let mut r = Record { code, flags: flags & 1, next: 0, at: (*ctx).at(RIP), count: 0, info: [0; 15] };
    if !args.is_null() { r.count = n.min(15); std::ptr::copy_nonoverlapping(args, r.info.as_mut_ptr(), r.count as usize); }
    ask(&mut r, &mut *ctx);
    // (only told to a debugger)
    if code == 0x406d_1388 || code == 0x4001_0006 { return }
    nobody(&mut r, &mut *ctx)
}

/// What the processor stopped the program for: the same, and it begins where the program was.
pub unsafe extern "win64" fn fault(r: *mut Record, c: *mut Context) -> ! { ask(&mut *r, &mut *c); nobody(&mut *r, &mut *c) }

/// RtlUnwindEx: everybody between here and `frame` is told to put their things away, then the program goes on there.
unsafe extern "win64" fn leave(frame: u64, target: u64, rec: *mut Record, value: u64, user: *mut Context, _history: usize, own: *mut Context) -> ! {
    let mut made = Record { code: 0xc000_0027, flags: 0, next: 0, at: (*own).at(RIP), count: 0, info: [0; 15] };
    let rec = if rec.is_null() { &mut made } else { &mut *rec };
    rec.flags |= 2 | if frame == 0 { 4 } else { 0 };
    let c = if user.is_null() { &mut *own } else { *user = (*own).clone(); &mut *user };
    while good(c) {
        let pc = c.at(RIP);
        let mut outside = c.clone();
        let Some((base, f)) = function(pc) else {
            if pe::module_at(pc as usize).is_none() { if outward(c) { continue } break }
            let sp = c.at(RSP);
            c.set(RIP, u64_at(sp));
            c.set(RSP, sp + 8);
            continue;
        };
        let (handler, data, at) = up(base, pc, f, &mut outside, 2);
        if at == frame { rec.flags |= 0x20; }
        if handler != 0 {
            c.set(0x78, value);
            let mut d = Dispatch { pc, base, function: f as u64, frame: at, target, context: c, handler, data, history: 0, scope: 0, fill: 0 };
            let h: Handler = std::mem::transmute(handler as usize);
            asking(h, rec, at, c, &mut d);
            rec.flags &= !0x60;
        }
        if at == frame {
            // (a whole catch is run first: it says itself where the program goes on. What it throws goes out from here, past what's done with.)
            let mut target = target;
            if rec.code == CATCH && rec.count > 0 {
                let f: extern "win64" fn(*mut Record) -> u64 = std::mem::transmute(rec.info[0] as usize);
                let here = &target as *const _ as u64;
                ASKED.with(|a| { let mut a = a.borrow_mut(); a.retain(|x| x.0 > here); a.push((here, Box::new(c.clone()))); });
                target = f(rec);
            }
            c.set(0x78, value);
            c.set(RIP, target);
            resume(c);
        }
        *c = outside;
    }
    run::stopped(rec, (*c).at(RIP) as usize)
}

/// __try, __except and __finally in C.
unsafe extern "win64" fn c_handler(rec: *mut Record, frame: u64, ctx: *mut Context, d: *mut Dispatch) -> i32 {
    let d = &mut *d;
    let at = (d.pc - d.base) as u32;
    let n = u32_at(d.data);
    while d.scope < n {
        let e = *((d.data + 4 + d.scope as u64 * 16) as *const [u32; 4]);
        d.scope += 1;
        if at < e[0] || at >= e[1] { continue }
        if (*rec).flags & 6 == 0 {
            if e[3] == 0 { continue }
            let said = if e[2] == 1 { 1 } else { let mut p = [rec as usize, ctx as usize]; let f: extern "win64" fn(*mut [usize; 2], u64) -> i32 = std::mem::transmute((d.base + e[2] as u64) as usize); f(&mut p, frame) };
            if said < 0 { return 0 }
            if said > 0 { let code = (*rec).code as u64; brackhorn_unwind(frame, d.base + e[3] as u64, rec, code, std::ptr::null_mut(), 0) }
        } else if e[3] == 0 {
            // (when it goes on inside the same block, that isn't left)
            let to = d.target.wrapping_sub(d.base) as u32;
            if (*rec).flags & 0x20 != 0 && to >= e[0] && to < e[1] { return 1 }
            let f: extern "win64" fn(u8, u64) = std::mem::transmute((d.base + e[2] as u64) as usize);
            f(1, frame);
        } else if (*rec).flags & 0x20 != 0 && d.target == d.base + e[3] as u64 { return 1 }
    }
    1
}

// Each register into a CONTEXT at `{at}` from the stack pointer. `{top}`: where the return address is.
macro_rules! registers { ($at:literal, $top:literal) => { concat!(
    "mov [", $at, "+0x78], rax\nmov [", $at, "+0x80], rcx\nmov [", $at, "+0x88], rdx\nmov [", $at, "+0x90], rbx\nmov [", $at, "+0xa0], rbp\nmov [", $at, "+0xa8], rsi\nmov [", $at, "+0xb0], rdi\n",
    "mov [", $at, "+0xb8], r8\nmov [", $at, "+0xc0], r9\nmov [", $at, "+0xc8], r10\nmov [", $at, "+0xd0], r11\nmov [", $at, "+0xd8], r12\nmov [", $at, "+0xe0], r13\nmov [", $at, "+0xe8], r14\nmov [", $at, "+0xf0], r15\n",
    "mov dword ptr [", $at, "+0x30], 0x10000b\nstmxcsr [", $at, "+0x34]\nstmxcsr [", $at, "+0x118]\n",
    "movups [", $at, "+0x1a0], xmm0\nmovups [", $at, "+0x1b0], xmm1\nmovups [", $at, "+0x1c0], xmm2\nmovups [", $at, "+0x1d0], xmm3\nmovups [", $at, "+0x1e0], xmm4\nmovups [", $at, "+0x1f0], xmm5\nmovups [", $at, "+0x200], xmm6\nmovups [", $at, "+0x210], xmm7\n",
    "movups [", $at, "+0x220], xmm8\nmovups [", $at, "+0x230], xmm9\nmovups [", $at, "+0x240], xmm10\nmovups [", $at, "+0x250], xmm11\nmovups [", $at, "+0x260], xmm12\nmovups [", $at, "+0x270], xmm13\nmovups [", $at, "+0x280], xmm14\nmovups [", $at, "+0x290], xmm15\n",
    "mov rax, [", $top, "]\nmov [", $at, "+0xf8], rax\nlea rax, [", $top, "+8]\nmov [", $at, "+0x98], rax\n") } }
global_asm!(
    ".globl brackhorn_capture", "brackhorn_capture:", registers!("rcx", "rsp"), "mov rax, [rcx+0x78]", "ret",
    ".globl brackhorn_raise", "brackhorn_raise:", "sub rsp, 0x508", registers!("rsp+0x30", "rsp+0x508"), "lea rax, [rsp+0x30]", "mov [rsp+0x20], rax", "call {raise}", "add rsp, 0x508", "ret",
    ".globl brackhorn_unwind", "brackhorn_unwind:", "sub rsp, 0x518", registers!("rsp+0x40", "rsp+0x518"), "mov rax, [rsp+0x540]", "mov [rsp+0x20], rax", "mov qword ptr [rsp+0x28], 0", "lea rax, [rsp+0x40]", "mov [rsp+0x30], rax", "call {leave}", "ud2",
    ".globl brackhorn_unwind_plain", "brackhorn_unwind_plain:", "sub rsp, 0x518", registers!("rsp+0x40", "rsp+0x518"), "mov qword ptr [rsp+0x20], 0", "mov qword ptr [rsp+0x28], 0", "lea rax, [rsp+0x40]", "mov [rsp+0x30], rax", "call {leave}", "ud2",
    ".globl brackhorn_throw", "brackhorn_throw:", "sub rsp, 0x508", registers!("rsp+0x30", "rsp+0x508"), "lea r8, [rsp+0x30]", "call {throw}", "ud2",
    ".globl brackhorn_restore", "brackhorn_restore:", "ldmxcsr [rcx+0x34]",
    "movups xmm0, [rcx+0x1a0]", "movups xmm1, [rcx+0x1b0]", "movups xmm2, [rcx+0x1c0]", "movups xmm3, [rcx+0x1d0]", "movups xmm4, [rcx+0x1e0]", "movups xmm5, [rcx+0x1f0]", "movups xmm6, [rcx+0x200]", "movups xmm7, [rcx+0x210]",
    "movups xmm8, [rcx+0x220]", "movups xmm9, [rcx+0x230]", "movups xmm10, [rcx+0x240]", "movups xmm11, [rcx+0x250]", "movups xmm12, [rcx+0x260]", "movups xmm13, [rcx+0x270]", "movups xmm14, [rcx+0x280]", "movups xmm15, [rcx+0x290]",
    "mov rax, [rcx+0x78]", "mov rdx, [rcx+0x88]", "mov rbx, [rcx+0x90]", "mov rbp, [rcx+0xa0]", "mov rsi, [rcx+0xa8]", "mov rdi, [rcx+0xb0]", "mov r8, [rcx+0xb8]", "mov r9, [rcx+0xc0]", "mov r10, [rcx+0xc8]", "mov r11, [rcx+0xd0]",
    "mov r12, [rcx+0xd8]", "mov r13, [rcx+0xe0]", "mov r14, [rcx+0xe8]", "mov r15, [rcx+0xf0]",
    "mov rsp, [rcx+0x98]", "push qword ptr [rcx+0xf8]", "mov rcx, [rcx+0x80]", "ret",
    ".globl brackhorn_fault", "brackhorn_fault:", "and rsp, -16", "sub rsp, 32", "call {fault}", "ud2",
    raise = sym raise, leave = sym leave, fault = sym fault, throw = sym crate::cpp::throw,
);
extern "win64" {
    fn brackhorn_restore(c: *const Context) -> !;
    pub fn brackhorn_unwind(frame: u64, target: u64, r: *mut Record, value: u64, c: *mut Context, h: usize) -> !;
}
extern "C" { fn brackhorn_capture(); fn brackhorn_raise(); fn brackhorn_unwind_plain(); fn brackhorn_throw(); pub fn brackhorn_fault(); }

pub fn find(n: &str) -> Option<usize> {
    Some(match n {
        "RaiseException" => brackhorn_raise as *const () as usize,
        "RtlUnwindEx" => brackhorn_unwind as *const () as usize,
        "RtlUnwind" => brackhorn_unwind_plain as *const () as usize,
        "_CxxThrowException" => brackhorn_throw as *const () as usize,
        "RtlCaptureContext" => brackhorn_capture as *const () as usize,
        "RtlRestoreContext" => brackhorn_restore as *const () as usize,
        "__C_specific_handler" => c_handler as *const () as usize,
        _ => return rest::find(n),
    })
}
mod rest {
    use super::*;
    win! {
        fn RtlLookupFunctionEntry(pc: u64, base: *mut u64, h: usize) -> usize { match function(pc) { Some((b, f)) => { *base = b; f as usize } None => { *base = pe::module_at(pc as usize).map_or(0, |m| m.0 as u64); 0 } } }
        fn RtlVirtualUnwind(kind: u32, base: u64, pc: u64, f: *const [u32; 3], c: *mut Context, data: *mut u64, frame: *mut u64, x: usize) -> u64 { let (h, d, fr) = up(base, pc, f, &mut *c, kind as u8); *data = d; *frame = fr; h }
        fn RtlPcToFileHeader(pc: usize, base: *mut usize) -> usize { let b = pe::module_at(pc).map_or(0, |m| m.0); *base = b; b }
        fn RtlAddFunctionTable(t: usize, n: u32, base: usize) -> u8 { MADE.lock().unwrap().push((t, n as usize, base)); 1 }
        fn RtlDeleteFunctionTable(t: usize) -> u8 { MADE.lock().unwrap().retain(|m| m.0 != t); 1 }
        fn SetUnhandledExceptionFilter(f: usize) -> usize { last_word(f) }
    }
}
