//! C++ that throws, as Microsoft's compilers write it down for 32 bit: each function with a try has a table of its blocks and of what has to be put away where.
//! (The tables are also described in LLVM's sources, which make the same.)

use super::{call_with, full, seh::{self, Context, Record, LEAVING}, Full, Raw, Regs};

const CPP: u32 = 0xe06d_7363;
const MAGIC: u32 = 0x1993_0520;

unsafe fn at(p: u32) -> u32 { (p as usize as *const u32).read_unaligned() }
unsafe fn put(p: u32, v: u32) { (p as usize as *mut u32).write_unaligned(v) }

pub fn raw(n: &str) -> Option<(Raw, u32)> {
    Some(match n {
        "_CxxThrowException" => (throw as Raw, 8),
        "__CxxFrameHandler" | "__CxxFrameHandler2" | "__CxxFrameHandler3" => (handler as Raw, 0),
        // (the types a program has are there for as long as it runs: nothing to put away)
        "??1type_info@@UAE@XZ" => ((|_| {}) as Raw, 0),
        _ => return None,
    })
}

// What's being dealt with in each thread, and how far down the stack that is: `throw;` throws the nearest again. The last of each: it was thrown again.
// `states`: the catch's own, and `esp`: where the function's stack was, for when it's left by another error.
#[derive(Clone)]
struct Now { stack: usize, object: u32, info: u32, again: bool, frame: u32, states: (i32, i32), esp: u32 }
thread_local! { static NOW: std::cell::RefCell<Vec<Now>> = const { std::cell::RefCell::new(Vec::new()) }; }

unsafe fn throw(r: &mut Regs) {
    let (mut object, mut info) = (r.arg(0), r.arg(1));
    if info == 0 {
        let here = r as *const Regs as usize;
        NOW.with(|n| if let Some(x) = n.borrow_mut().iter_mut().filter(|x| x.stack > here).min_by_key(|x| x.stack) { (object, info, x.again) = (x.object, x.info, true); });
        if info == 0 { eprintln!("the program throws an error again, but there is none"); crate::run::end(3) }
    }
    seh::raise(r, CPP, 1, &[MAGIC, object, info], 8);
}

/// A function's table: 0 what it is, 4 how many states, 8 what to put away in each, 12 how many try blocks, 16 those, 32 how strict.
/// The function itself is in the list with 12 bytes: the next, who's asked, its state; its ebp is right after.
struct Function { frame: u32, table: u32 }
impl Function {
    fn ebp(&self) -> u32 { self.frame + 12 }
    unsafe fn state(&self) -> i32 { at(self.frame + 8) as i32 }
    unsafe fn set_state(&self, s: i32) { put(self.frame + 8, s as u32) }
    /// Puts away what came after a state.
    unsafe fn back_to(&self, to: i32) {
        loop {
            let s = self.state();
            if s == to || s < 0 || s as u32 >= at(self.table + 4) { break }
            let e = at(self.table + 8) + s as u32 * 8;
            self.set_state(at(e) as i32);
            let f = at(e + 4);
            if f != 0 { call_with(f, self.ebp(), 0, [0; 2]); }
        }
    }
}

/// PMD: where in an object the part of another class is.
unsafe fn part(object: u32, pmd: u32) -> u32 {
    let (to, table, inside) = (at(pmd), at(pmd + 4) as i32, at(pmd + 8));
    let mut p = object.wrapping_add(to);
    if table >= 0 { let t = object.wrapping_add(table as u32); p = p.wrapping_add(table as u32).wrapping_add(at(at(t).wrapping_add(inside))); }
    p
}
unsafe fn same_class(a: u32, b: u32) -> bool { a == b || libc::strcmp((a + 8) as usize as _, (b + 8) as usize as _) == 0 }

/// The way an error thrown can be taken by a `catch`: what it's taken as, or 0 for one that takes all.
unsafe fn fits(catch: u32, info: u32) -> Option<u32> {
    let (how, class) = (at(catch), at(catch + 4));
    if class == 0 || *((class + 8) as usize as *const u8) == 0 { return Some(0) }
    if info == 0 { return None }
    let list = at(info + 12);
    for i in 0..at(list) {
        let c = at(list + 4 + i * 4);
        if !same_class(at(c + 4), class) { continue }
        // (only by reference, or only as const or volatile)
        if at(c) & 2 != 0 && how & 8 == 0 || at(info) & 1 != 0 && how & 1 == 0 || at(info) & 2 != 0 && how & 2 == 0 { continue }
        return Some(c);
    }
    None
}
/// The error where the `catch` has its name for it: itself (by reference), or a copy.
unsafe fn give(f: &Function, catch: u32, as_what: u32, object: u32) {
    let to = at(catch + 8);
    if to == 0 || as_what == 0 || object == 0 { return }
    let to = f.ebp().wrapping_add(to);
    let (kind, pmd, size, copy) = (at(as_what), as_what + 8, at(as_what + 20), at(as_what + 24));
    if at(catch) & 8 != 0 { put(to, part(object, pmd)); }
    else if kind & 1 != 0 { std::ptr::copy(object as usize as *const u8, to as usize as *mut u8, size as usize); if size == 4 && at(to) != 0 { put(to, part(at(to), pmd)); } }
    else if copy == 0 { std::ptr::copy(part(object, pmd) as usize as *const u8, to as usize as *mut u8, size as usize); }
    else { call_with(copy, 0, to, [part(object, pmd), 1]); }
}

/// Who's asked for every function with a try or something to put away. Its table comes in eax.
unsafe fn handler(r: &mut Regs) {
    let f = Function { frame: r.arg(1), table: r.eax };
    let (rec, ctx) = (r.arg(0) as usize as *mut Record, r.arg(2) as usize as *mut Context);
    r.eax = 1;
    if at(f.table) & 0x1fff_ffff < MAGIC || at(f.table) & 0x1fff_ffff > MAGIC + 2 { return }
    if (*rec).flags & LEAVING != 0 { f.back_to(-1); return }
    let cpp = (*rec).code == CPP && (*rec).count >= 3;
    let (object, info) = if cpp { ((*rec).info[1], (*rec).info[2]) } else { (0, 0) };
    // (what the processor stops a program for is only a C++ error to `catch (...)`, and only when it was made that way)
    if !cpp && at(f.table) & 0x1fff_ffff >= MAGIC + 2 && at(f.table + 32) & 1 != 0 { return }
    let s = f.state();
    for i in 0..at(f.table + 12) {
        let t = at(f.table + 16) + i * 20;
        if s < at(t) as i32 || s > at(t + 4) as i32 { continue }
        for k in 0..at(t + 12) {
            let catch = at(t + 16) + k * 16;
            let Some(as_what) = fits(catch, info) else { continue };
            give(&f, catch, as_what, object);
            seh::unwind_in(f.frame, rec, ctx);
            f.back_to(at(t) as i32);
            f.set_state(at(t + 4) as i32 + 1);
            let mark = 0usize;
            let stack = &mark as *const usize as usize;
            // The catch is a piece of the function, and says where that goes on. (while it runs it keeps its own stack where the function's was)
            let (mut esp, mut left) = (at(f.frame - 4), Vec::new());
            NOW.with(|n| {
                let mut n = n.borrow_mut();
                n.retain(|x| x.stack > stack);
                // (catches of the same function that this error left: every one it isn't inside of)
                while let Some(x) = n.last().filter(|x| x.frame == f.frame && !(at(t) as i32 > x.states.0 && at(t + 4) as i32 <= x.states.1)).cloned() { esp = x.esp; n.pop(); if !x.again && x.object != object { left.push(x); } }
                n.push(Now { stack, object, info, again: false, frame: f.frame, states: (at(t + 4) as i32, at(t + 8) as i32), esp });
            });
            for x in left { if x.info != 0 && at(x.info + 4) != 0 { call_with(at(x.info + 4), 0, x.object, [0; 2]); } }
            let on = call_with(at(catch + 12), f.ebp(), 0, [0; 2]);
            put(f.frame - 4, esp);
            let again = NOW.with(|n| { let mut n = n.borrow_mut(); let a = n.iter().any(|x| x.stack == stack && x.again); n.retain(|x| x.stack > stack); a });
            let end = if info == 0 || again { 0 } else { at(info + 4) };
            if end != 0 && object != 0 { call_with(end, 0, object, [0; 2]); }
            full(&Full { edi: 0, esi: 0, ebp: f.ebp(), ebx: 0, edx: 0, ecx: 0, eax: on, eip: on, flags: 0x202, esp, fx: 0 })
        }
    }
}
