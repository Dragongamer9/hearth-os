//! Errors of C++ programs made with Microsoft's compiler (vcruntime140): which catch takes one, what's put away on the way there, and asking an
//! object what it is. How a program says these things is what its compiler writes beside each function: LLVM's sources, which write the same, and
//! Microsoft's own "Making C++ Exception Handling Smaller on x64" describe it.

use std::{arch::global_asm, cell::{Cell, RefCell}, sync::atomic::{AtomicUsize, Ordering::SeqCst}};

use crate::{pe, run, unwind::{self, brackhorn_unwind, u32_at, u64_at, u8_at, Context, Dispatch, Record, CATCH}, win::*};

const THROWN: u32 = 0xe06d_7363;
const MAGIC: u64 = 0x1993_0520;

// ---- what's written beside a function, the older way and the newer, as one thing
/// What's put away when a state is left, and the state after that.
struct Act { to: i32, kind: u32, code: u32, at: u32 }
struct Hand { how: u32, kind: u32, into: u32, code: u32, parent: u32, on: [u64; 2], ways: usize }
struct Try { low: i32, high: i32, last: i32, hands: Vec<Hand> }
struct Notes { acts: Vec<Act>, tries: Vec<Try>, places: Vec<(u32, i32)>, only_cpp: bool, nothing_out: bool, catch_of: Option<u32> }

impl Notes {
    /// FuncInfo, as __CxxFrameHandler3 reads it.
    unsafe fn old(d: &Dispatch) -> Notes {
        let base = d.base;
        let p = base + u32_at(d.data) as u64;
        let f = |i: u64| u32_at(p + i * 4);
        let at = |rva: u32, i: u64, size: u64| base + rva as u64 + i * size;
        let magic = f(0) & 0x1fff_ffff;
        let acts = (0..f(1) as u64).map(|i| { let e = at(f(2), i, 8); let code = u32_at(e + 4); Act { to: u32_at(e) as i32, kind: if code == 0 { 0 } else { 3 }, code, at: 0 } }).collect();
        let tries = (0..f(3) as u64).map(|i| {
            let t = at(f(4), i, 20);
            let n = |k: u64| u32_at(t + k * 4);
            let hands = (0..n(3) as u64).map(|j| { let h = at(n(4), j, 20); let n = |k: u64| u32_at(h + k * 4); Hand { how: n(0), kind: n(1), into: n(2), code: n(3), parent: n(4), on: [0; 2], ways: 0 } }).collect();
            Try { low: n(0) as i32, high: n(1) as i32, last: n(2) as i32, hands }
        }).collect();
        let places = (0..f(5) as u64).map(|i| { let e = at(f(6), i, 8); (u32_at(e), u32_at(e + 4) as i32) }).collect();
        let flags = if magic >= 0x1993_0522 { f(9) } else { 0 };
        Notes { acts, tries, places, only_cpp: flags & 1 != 0, nothing_out: flags & 4 != 0, catch_of: None }
    }

    /// FuncInfo4, as __CxxFrameHandler4 reads it: the same, in as few bytes as it can be.
    unsafe fn new(d: &Dispatch) -> Notes {
        let base = d.base;
        let begins = *(d.function as *const u32);
        let mut p = base + u32_at(d.data) as u64;
        let head = u8_at(p);
        p += 1;
        if head & 4 != 0 { small(&mut p); }
        let acts_at = if head & 8 != 0 { four(&mut p) } else { 0 };
        let tries_at = if head & 16 != 0 { four(&mut p) } else { 0 };
        let mut places_at = four(&mut p);
        let catch_of = (head & 1 != 0).then(|| small(&mut p));
        if head & 2 != 0 {
            // (a function in several pieces: each has its own list)
            let mut q = base + places_at as u64;
            let n = small(&mut q);
            places_at = 0;
            for _ in 0..n { let (from, list) = (four(&mut q), four(&mut q)); if from == begins { places_at = list; } }
        }
        let mut places = Vec::new();
        if places_at != 0 { let mut q = base + places_at as u64; let n = small(&mut q); let mut at = begins; for _ in 0..n { at = at.wrapping_add(small(&mut q)); places.push((at, small(&mut q) as i32 - 1)); } }
        let mut acts: Vec<Act> = Vec::new();
        if acts_at != 0 {
            let mut q = base + acts_at as u64;
            let n = small(&mut q);
            let mut begins = Vec::new();
            for _ in 0..n {
                let me = q;
                let v = small(&mut q);
                let (kind, back) = (v & 3, (v >> 2) as u64);
                let to = begins.iter().position(|b| *b == me - back).map_or(-1, |i| i as i32);
                let code = if kind != 0 { four(&mut q) } else { 0 };
                let at = if kind == 1 || kind == 2 { small(&mut q) } else { 0 };
                begins.push(me);
                acts.push(Act { to, kind, code, at });
            }
        }
        let mut tries = Vec::new();
        if tries_at != 0 {
            let mut q = base + tries_at as u64;
            for _ in 0..small(&mut q) {
                let (low, high, last) = (small(&mut q) as i32, small(&mut q) as i32, small(&mut q) as i32);
                let mut h = base + four(&mut q) as u64;
                let hands = (0..small(&mut h)).map(|_| {
                    let b = u8_at(h);
                    h += 1;
                    let how = if b & 1 != 0 { small(&mut h) } else { 0 };
                    let kind = if b & 2 != 0 { four(&mut h) } else { 0 };
                    let into = if b & 4 != 0 { small(&mut h) } else { 0 };
                    let code = four(&mut h);
                    let ways = (b >> 4 & 3) as usize;
                    let mut on = [0; 2];
                    for o in on.iter_mut().take(ways) { *o = if b & 8 != 0 { base + four(&mut h) as u64 } else { base + begins as u64 + small(&mut h) as u64 }; }
                    Hand { how, kind, into, code, parent: 0, on, ways: ways.min(2) }
                }).collect();
                tries.push(Try { low, high, last, hands });
            }
        }
        Notes { acts, tries, places, only_cpp: head & 32 != 0, nothing_out: head & 64 != 0, catch_of }
    }

    fn state(&self, at: u32) -> i32 { self.places.iter().take_while(|p| p.0 <= at).last().map_or(-1, |p| p.1) }
}
unsafe fn four(p: &mut u64) -> u32 { let v = u32_at(*p); *p += 4; v }
/// A number in one to five bytes: how many is said by the lowest bits.
unsafe fn small(p: &mut u64) -> u32 {
    let b = u8_at(*p) as u32;
    let n = (b.trailing_ones() as u64).min(4);
    let mut v = 0u64;
    for i in 0..=n { v |= (u8_at(*p + i) as u64) << (i * 8); }
    *p += n + 1;
    (v >> if n == 4 { 8 } else { n + 1 }) as u32
}

// ---- what's caught in this thread, the innermost last
/// `done`: left already by another error; it's still known where its function was.
struct Caught { done: bool, deep: u64, record: Box<Record>, context: Box<Context>, frame: u64, state: i32 }
thread_local! {
    static CAUGHT: RefCell<Vec<Caught>> = const { RefCell::new(Vec::new()) };
    static NOW: Cell<[usize; 2]> = const { Cell::new([0; 2]) };
    static THROWING: Cell<i32> = const { Cell::new(0) };
    static ON_ITS_WAY: Cell<u64> = const { Cell::new(0) };
}
fn now() { let v = CAUGHT.with(|c| c.borrow().iter().rev().find(|x| !x.done).map_or([0; 2], |x| [&*x.record as *const _ as usize, &*x.context as *const _ as usize])); NOW.with(|n| n.set(v)); }
fn is_cpp(r: &Record) -> bool { r.code == THROWN && r.count >= 4 && r.info[0] >> 4 == MAGIC >> 4 && r.info[2] != 0 }
/// One is done with: what was thrown is taken away, unless somebody else still has it.
unsafe fn over(r: Record) {
    now();
    let what = r.info[1];
    if !is_cpp(&r) || what == ON_ITS_WAY.with(Cell::get) || CAUGHT.with(|c| c.borrow().iter().any(|x| !x.done && is_cpp(&x.record) && x.record.info[1] == what)) { return }
    let away = u32_at(r.info[2] + 4);
    if away != 0 { let f: extern "win64" fn(u64) = std::mem::transmute((r.info[3] + away as u64) as usize); f(what); }
}

/// What a catch is run with, when everything between is put away.
struct Catch { real: u64, frame: u64, low: i32, state: i32, code: u64, on: [u64; 2], ways: usize, record: *const Record, context: *const Context }
unsafe extern "win64" fn catch(r: *mut Record) -> u64 {
    let c = &*((*r).info[1] as *const Catch);
    let deep = &c as *const _ as u64;
    ON_ITS_WAY.with(|o| o.set(0));
    let record = Box::new(Record { next: 0, ..std::ptr::read(c.record) });
    CAUGHT.with(|a| { let mut a = a.borrow_mut(); a.retain(|x| x.deep > deep); a.push(Caught { done: false, deep, record, context: Box::new((*c.context).clone()), frame: c.frame, state: c.state }); });
    now();
    let f: extern "win64" fn(u64, u64) -> u64 = std::mem::transmute(c.code as usize);
    let to = f(c.real, c.real);
    // (everything caught deeper than the function that goes on is over with it)
    let x = CAUGHT.with(|a| { let mut a = a.borrow_mut(); let x = a.iter().position(|x| x.deep == deep && !x.done).map(|i| a.remove(i).record); a.retain(|x| x.deep > c.frame); x });
    if let Some(x) = x { over(*x); }
    if c.ways > 0 && to < 2 { c.on[to as usize] } else { to }
}

/// Where what was thrown has the part that's asked for (PMD: how far in, and through which table).
unsafe fn part(p: u64, pmd: u64) -> u64 {
    let (m, v, i) = (u32_at(pmd) as i32 as i64, u32_at(pmd + 4) as i32, u32_at(pmd + 8) as i32 as i64);
    let mut r = (p as i64 + m) as u64;
    if v >= 0 { r = (r as i64 + v as i64) as u64; r = (r as i64 + u32_at((u64_at(p.wrapping_add(v as u64)) as i64 + i) as u64) as i32 as i64) as u64; }
    r
}
unsafe fn same(a: u64, b: u64) -> bool { a == b || libc::strcmp((a + 16) as _, (b + 16) as _) == 0 }

/// Whether this catch is for it, and the kind it's caught as.
unsafe fn takes(h: &Hand, r: &Record, base: u64) -> Option<u64> {
    let any = h.kind == 0 || u8_at(base + h.kind as u64 + 16) == 0;
    if !is_cpp(r) { return any.then_some(0) }
    let (info, from) = (r.info[2], r.info[3]);
    let list = from + u32_at(info + 12) as u64;
    let n = u32_at(list);
    if any { return Some(if n > 0 { from + u32_at(list + 4) as u64 } else { 0 }) }
    let how = u32_at(info);
    (0..n as u64).map(|i| from + u32_at(list + 4 + i * 4) as u64).find(|k| {
        let p = u32_at(*k);
        same(base + h.kind as u64, from + u32_at(k + 4) as u64) && !(p & 2 != 0 && h.how & 8 == 0) && !(how & 1 != 0 && h.how & 1 == 0) && !(how & 2 != 0 && h.how & 2 == 0) && !(how & 4 != 0 && h.how & 4 == 0)
    })
}
/// What was thrown, into the catch's own variable.
unsafe fn give(h: &Hand, r: &Record, kind: u64, real: u64) {
    if h.into == 0 || h.kind == 0 || kind == 0 { return }
    let (to, what, pmd) = ((real + h.into as u64) as *mut u64, r.info[1], kind + 8);
    let (flags, size, copy) = (u32_at(kind), u32_at(kind + 20) as usize, u32_at(kind + 24));
    if h.how & 8 != 0 { *to = part(what, pmd); return }
    if flags & 1 != 0 { std::ptr::copy_nonoverlapping(what as *const u8, to as *mut u8, size); if size == 8 && *to != 0 { *to = part(*to, pmd); } return }
    let from = part(what, pmd);
    if copy == 0 { std::ptr::copy_nonoverlapping(from as *const u8, to as *mut u8, size); return }
    let f: extern "win64" fn(u64, u64, i32) = std::mem::transmute((r.info[3] + copy as u64) as usize);
    f(to as u64, from, 1);
}

unsafe fn handle(n: Notes, rec: *mut Record, frame: u64, ctx: *mut Context, d: &Dispatch) -> i32 {
    let rec = &mut *rec;
    let (base, begins) = (d.base, *(d.function as *const u32));
    // A catch is a function of its own that works in the frame of the one it's written in.
    let (mut real, mut own) = (frame, None);
    if let Some(at) = n.catch_of { real = u64_at(frame + at as u64); own = Some((-1, i32::MAX)); }
    for t in &n.tries { if let Some(h) = t.hands.iter().find(|h| h.parent != 0 && h.code == begins) { real = u64_at(frame + h.parent as u64); own = Some((t.high, t.last)); } }
    // While one of its catches runs, a function is where that one is, not where it once called somebody.
    let state = CAUGHT.with(|c| c.borrow().iter().rev().find(|x| x.frame == frame).map(|x| x.state)).unwrap_or_else(|| n.state((d.pc - base) as u32));
    if rec.flags & 6 != 0 {
        let here = rec.flags & 0x20 != 0;
        let catches = rec.code == CATCH && rec.info[0] == catch as *const () as u64;
        let floor = own.map_or(-1, |o| o.0);
        let to = if here && catches { (*(rec.info[1] as *const Catch)).low } else if here { if rec.code == CATCH { return 1 } n.state(d.target.wrapping_sub(base) as u32) } else { floor };
        let mut s = state;
        while s >= 0 && s != to && s > floor {
            let Some(a) = n.acts.get(s as usize) else { break };
            s = a.to;
            if a.kind == 0 { continue }
            let f: extern "win64" fn(u64, u64) = std::mem::transmute((base + a.code as u64) as usize);
            match a.kind { 1 => f(real + a.at as u64, real), 2 => f(u64_at(real + a.at as u64), real), _ => f(real, real) }
        }
        // (left by an error of its own: what it had caught is done with too)
        if own.is_some() && !here { let x = CAUGHT.with(|c| { let mut c = c.borrow_mut(); let x = c.iter_mut().filter(|x| x.deep > frame && !x.done).min_by_key(|x| x.deep)?; x.done = true; Some(std::ptr::read(&*x.record)) }); if let Some(x) = x { over(x); } }
        return 1;
    }
    let cpp = is_cpp(rec);
    if !cpp {
        let f = TRANSLATE.load(SeqCst);
        if f != 0 && !n.tries.is_empty() && rec.code != 0x8000_0003 { let p = [rec as *mut Record as usize, ctx as usize]; let f: extern "win64" fn(u32, *const [usize; 2]) = std::mem::transmute(f); f(rec.code, &p); }
    }
    if cpp || !n.only_cpp {
        for t in &n.tries {
            if state < t.low || state > t.high || own.is_some_and(|o| n.catch_of.is_none() && !(t.low > o.0 && t.high <= o.1)) { continue }
            for h in &t.hands {
                let Some(kind) = takes(h, rec, base) else { continue };
                if cpp { give(h, rec, kind, real); THROWING.with(|n| n.set((n.get() - 1).max(0))); ON_ITS_WAY.with(|o| o.set(rec.info[1])); }
                let c = Catch { real, frame, low: t.low, state: t.high + 1, code: base + h.code as u64, on: h.on, ways: h.ways, record: rec, context: ctx };
                let mut r = Record { code: CATCH, flags: 0, next: 0, at: rec.at, count: 15, info: [0; 15] };
                r.info[0] = catch as *const () as u64;
                r.info[1] = &c as *const Catch as u64;
                brackhorn_unwind(frame, base + h.code as u64, &mut r, 0, std::ptr::null_mut(), 0)
            }
        }
    }
    if cpp && n.nothing_out { end() }
    1
}
unsafe extern "win64" fn old_way(r: *mut Record, frame: u64, c: *mut Context, d: *mut Dispatch) -> i32 { handle(Notes::old(&*d), r, frame, c, &*d) }
unsafe extern "win64" fn new_way(r: *mut Record, frame: u64, c: *mut Context, d: *mut Dispatch) -> i32 { handle(Notes::new(&*d), r, frame, c, &*d) }

/// _CxxThrowException, with the registers of who called it. Nothing to throw means what's caught just now, once more.
pub unsafe extern "win64" fn throw(what: u64, info: u64, ctx: *mut Context) -> ! {
    let info = if what == 0 && info == 0 { match CAUGHT.with(|c| c.borrow().iter().rev().find(|x| !x.done).map(|x| x.record.info)) { Some(i) => i, None => end() } } else {
        let mut i = [0; 15];
        i[..4].copy_from_slice(&[MAGIC, what, info, pe::module_at(info as usize).map_or(OUR_BASE.load(SeqCst) as u64, |m| m.0 as u64)]);
        i
    };
    THROWING.with(|n| n.set(n.get() + 1));
    let mut r = Record { code: THROWN, flags: 1, next: 0, at: (*ctx).at(0xf8), count: 4, info };
    unwind::ask(&mut r, &mut *ctx);
    unwind::nobody(&mut r, &mut *ctx)
}
/// What was thrown, in words, when nobody took it.
pub unsafe fn said(r: &Record) -> Option<String> {
    if !is_cpp(r) { return None }
    let list = r.info[3] + u32_at(r.info[2] + 12) as u64;
    let k = |i: u64| r.info[3] + u32_at(list + 4 + i * 4) as u64;
    let name = |k: u64| narrow((r.info[3] + u32_at(k + 4) as u64 + 16) as _);
    let n = u32_at(list) as u64;
    if n == 0 { return None }
    let what = (0..n).find(|i| name(k(*i)) == ".?AVexception@std@@").map(|i| { let o = part(r.info[1], k(i) + 8); let f: extern "win64" fn(u64) -> *const u8 = std::mem::transmute(u64_at(u64_at(o) + 8) as usize); narrow(f(o)) });
    Some(format!("it threw {}{}", plain(&name(k(0))), what.map_or(String::new(), |w| format!(": {w}"))))
}

static TRANSLATE: AtomicUsize = AtomicUsize::new(0);
static AT_THE_END: AtomicUsize = AtomicUsize::new(0);
fn end() -> ! { let f = AT_THE_END.load(SeqCst); if f != 0 { let f: extern "win64" fn() = unsafe { std::mem::transmute(f) }; f(); } crate::crt::flush_all(); run::end(3) }

// ---- asking an object what it is: before its table is where that's written (RTTICompleteObjectLocator)
struct Kind { col: u64, base: u64 }
impl Kind {
    unsafe fn of(p: u64) -> Kind { let col = u64_at(u64_at(p) - 8); let base = if u32_at(col) == 1 { col - u32_at(col + 20) as u64 } else { pe::module_at(col as usize).map_or(0, |m| m.0 as u64) }; Kind { col, base } }
    unsafe fn whole(&self, p: u64) -> u64 { let (o, c) = (u32_at(self.col + 4) as u64, u32_at(self.col + 8) as u64); let mut r = p - o; if c != 0 { r -= u32_at(p - c) as u64; } r }
    unsafe fn name(&self) -> u64 { self.base + u32_at(self.col + 12) as u64 }
    /// Each class it's made of: its name, how many of the next ones are inside it, where it is (PMD), what's special about it.
    unsafe fn parts(&self) -> Vec<(u64, usize, u64, u32)> { let h = self.base + u32_at(self.col + 16) as u64; let list = self.base + u32_at(h + 12) as u64; (0..u32_at(h + 8) as u64).map(|i| { let b = self.base + u32_at(list + i * 4) as u64; (self.base + u32_at(b) as u64, u32_at(b + 4) as usize, b + 8, u32_at(b + 20)) }).collect() }
}
/// Where the part is: PMD counts from the whole object here, through the table that says where shared ones are.
unsafe fn cast(p: u64, from: u64, to: u64) -> Option<u64> {
    let k = Kind::of(p);
    let whole = k.whole(p);
    let all = k.parts();
    let at = |i: usize| part(whole, all[i].2);
    const HIDDEN: u32 = 1 | 4;
    // down to one that it's inside of, or across when both are there for everybody to see
    for i in 0..all.len() { if same(all[i].0, to) { for j in i..=(i + all[i].1).min(all.len() - 1) { if same(all[j].0, from) && at(j) == p && all[j].3 & 4 == 0 { return Some(at(i)) } } } }
    let seen = all.iter().enumerate().any(|(j, x)| same(x.0, from) && at(j) == p && x.3 & HIDDEN == 0);
    let found: Vec<usize> = (0..all.len()).filter(|i| same(all[*i].0, to) && all[*i].3 & (HIDDEN | 2) == 0).collect();
    (seen && !found.is_empty() && found.iter().all(|i| at(*i) == at(found[0]))).then(|| at(found[0]))
}

/// std::bad_cast and the like, thrown by us: a whole description of it in one piece of memory, everything counted from its beginning.
static OUR_BASE: AtomicUsize = AtomicUsize::new(0);
unsafe extern "win64" fn our_end(p: usize, _: u32) -> usize { p }
unsafe extern "win64" fn our_what(p: *const usize) -> usize { *p.add(1) }
unsafe fn make(name: &str, what: &'static std::ffi::CStr) -> [usize; 2] {
    let b = libc::calloc(1, 512) as usize;
    let text = |at: usize, t: &str| std::ptr::copy_nonoverlapping(t.as_ptr(), (b + at) as *mut u8, t.len());
    let n = |at: usize, v: &[u32]| std::ptr::copy_nonoverlapping(v.as_ptr(), (b + at) as *mut u32, v.len());
    // (one piece for each kind: the numbers in it count from OUR_BASE, which is the first one's)
    let first = match OUR_BASE.compare_exchange(0, b, SeqCst, SeqCst) { Ok(_) => b, Err(o) => o };
    let r = |at: usize| (b + at).wrapping_sub(first) as u32;
    text(16, name);
    text(112, ".?AVexception@std@@");
    for (i, t) in [0, 96].into_iter().enumerate() { n(160 + i * 28, &[0, r(t), 0, u32::MAX, 0, 24, 0]); }
    n(224, &[2, r(160), r(188)]);
    n(240, &[0, 0, 0, r(224)]);
    *((b + 264) as *mut usize) = our_end as *const () as usize;
    *((b + 272) as *mut usize) = our_what as *const () as usize;
    *((b + 288) as *mut usize) = b + 264;
    *((b + 296) as *mut usize) = what.as_ptr() as usize;
    [b + 288, b + 240]
}
/// dynamic_cast. `thrown`: what's thrown in place of an answer.
unsafe extern "win64" fn dynamic(p: u64, _by: i32, from: u64, to: u64, reference: i32, thrown: *mut [usize; 2]) -> u64 {
    *thrown = [0; 2];
    if p == 0 { return 0 }
    match cast(p, from, to) { Some(r) => r, None => { if reference != 0 { *thrown = make(".?AVbad_cast@std@@", c"Bad dynamic_cast!"); } 0 } }
}
unsafe extern "win64" fn typeid(p: u64, _1: u64, _2: u64, _3: u64, _4: u64, thrown: *mut [usize; 2]) -> u64 { *thrown = [0; 2]; if p == 0 { *thrown = make(".?AVbad_typeid@std@@", c"Attempted a typeid of nullptr pointer!"); return 0 } Kind::of(p).name() }
// (an error goes out as if the program itself had thrown it: our own code is left before)
global_asm!(
    "brackhorn_ask_kind:", "sub rsp, 72", "mov r10, [rsp+112]", "mov [rsp+32], r10", "lea r10, [rsp+48]", "mov [rsp+40], r10", "call rax", "mov rcx, [rsp+48]", "mov rdx, [rsp+56]", "add rsp, 72", "test rdx, rdx", "jne brackhorn_throw", "ret",
    ".globl brackhorn_dynamic", "brackhorn_dynamic:", "lea rax, [rip+{dynamic}]", "jmp brackhorn_ask_kind",
    ".globl brackhorn_typeid", "brackhorn_typeid:", "lea rax, [rip+{typeid}]", "jmp brackhorn_ask_kind",
    dynamic = sym dynamic, typeid = sym typeid,
);
extern "C" { fn brackhorn_dynamic(); fn brackhorn_typeid(); }

/// A name as its compiler writes it, as a person does: ".?AVerror@my@@" is "class my::error". What's harder stays as it is.
fn plain(n: &str) -> String {
    let n = n.trim_start_matches('.');
    for (k, v) in [("H", "int"), ("I", "unsigned int"), ("D", "char"), ("N", "double"), ("M", "float"), ("_N", "bool"), ("J", "long"), ("K", "unsigned long"), ("_J", "__int64"), ("_K", "unsigned __int64"), ("PEBD", "char const * __ptr64"), ("PEAD", "char * __ptr64"), ("PEB_W", "wchar_t const * __ptr64"), ("PEAX", "void * __ptr64"), ("X", "void"), ("_W", "wchar_t")] { if n == k { return v.into() } }
    let (what, rest) = if let Some(r) = n.strip_prefix("?AV") { ("class ", r) } else if let Some(r) = n.strip_prefix("?AU") { ("struct ", r) } else if let Some(r) = n.strip_prefix("?AW4") { ("enum ", r) } else { return n.into() };
    let Some(r) = rest.strip_suffix("@@") else { return n.into() };
    if r.contains(['?', '$']) { return n.into() }
    what.to_string() + &r.split('@').rev().collect::<Vec<_>>().join("::")
}

pub fn find(n: &str) -> Option<usize> {
    Some(match n {
        "__CxxFrameHandler" | "__CxxFrameHandler2" | "__CxxFrameHandler3" => old_way as *const () as usize,
        "__CxxFrameHandler4" => new_way as *const () as usize,
        "__RTDynamicCast" => brackhorn_dynamic as *const () as usize,
        "__RTtypeid" => brackhorn_typeid as *const () as usize,
        "??1type_info@@UEAA@XZ" => rest::nothing as *const () as usize,
        "?terminate@@YAXXZ" | "__std_terminate" => rest::terminate as *const () as usize,
        "?set_terminate@@YAP6AXXZP6AXXZ@Z" => rest::set_terminate as *const () as usize,
        "?_set_se_translator@@YAP6AXIPEAU_EXCEPTION_POINTERS@@@ZP6AXI0@Z@Z" => rest::_set_se_translator as *const () as usize,
        _ => return rest::find(n),
    })
}
mod rest {
    use super::*;
    win! {
        fn nothing(p: usize) {}
        fn terminate() { end() }
        fn set_terminate(f: usize) -> usize { AT_THE_END.swap(f, SeqCst) }
        fn _get_terminate() -> usize { AT_THE_END.load(SeqCst) }
        fn _set_se_translator(f: usize) -> usize { TRANSLATE.swap(f, SeqCst) }
        fn set_unexpected(f: usize) -> usize { 0 }
        fn __current_exception() -> usize { NOW.with(|n| n.as_ptr() as usize) }
        fn __current_exception_context() -> usize { NOW.with(|n| n.as_ptr() as usize + 8) }
        fn __processing_throw() -> *mut i32 { THROWING.with(Cell::as_ptr) }
        fn __uncaught_exception() -> u8 { (THROWING.with(Cell::get) > 0) as u8 }
        fn __uncaught_exceptions() -> i32 { THROWING.with(Cell::get) }
        fn __AdjustPointer(p: u64, pmd: u64) -> u64 { if p == 0 { 0 } else { part(p, pmd) } }
        fn __std_exception_copy(from: *const usize, to: *mut usize) {
            let (what, own) = (*from, *(from.add(1) as *const u8) != 0);
            *to = if own && what != 0 { libc::strdup(what as _) as usize } else { what };
            *(to.add(1) as *mut u8) = (own && what != 0) as u8;
        }
        fn __std_exception_destroy(p: *mut usize) { if *(p.add(1) as *const u8) != 0 { libc::free(*p as _); } *p = 0; *(p.add(1) as *mut u8) = 0 }
        fn __std_type_info_compare(a: u64, b: u64) -> i32 { if a == b { 0 } else { libc::strcmp((a + 8) as _, (b + 8) as _).signum() } }
        fn __std_type_info_hash(a: u64) -> u64 { let mut h = 0xcbf2_9ce4_8422_2325u64; let mut p = (a + 9) as *const u8; while *p != 0 { h = (h ^ *p as u64).wrapping_mul(0x100_0000_01b3); p = p.add(1); } h ^ h >> 32 }
        fn __std_type_info_name(a: *mut usize, list: usize) -> usize { if *a == 0 { *a = keep_a(&plain(&narrow(a.add(1) as _))) as usize; } *a }
        fn __std_type_info_destroy_list(l: usize) {}
        fn __vcrt_InitializeCriticalSectionEx(s: *mut crate::sync::Section, n: u32, f: u32) -> i32 { crate::sync::InitializeCriticalSectionEx(s, n, f) }
        fn __vcrt_GetModuleFileNameW(h: usize, to: *mut u16, n: u32) -> u32 { crate::k32::GetModuleFileNameW(h, to, n) }
        fn __vcrt_GetModuleHandleW(n: *const u16) -> usize { crate::k32::GetModuleHandleW(n) }
        fn __vcrt_LoadLibraryExW(n: *const u16, h: usize, f: u32) -> usize { crate::k32::LoadLibraryExW(n, h, f) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_numbers() {
        // (each of the five lengths, and the next one begins right behind it)
        for (b, v) in [(vec![0x10u8], 8), (vec![0x01, 0x10], 0x400), (vec![0x03, 0x00, 0x10], 0x2_0000), (vec![0x07, 0, 0, 0x10], 0x100_0000), (vec![0x0f, 0x78, 0x56, 0x34, 0x12], 0x1234_5678)] { let mut p = b.as_ptr() as u64; assert_eq!(unsafe { small(&mut p) }, v); assert_eq!(p, b.as_ptr() as u64 + b.len() as u64); }
    }

    #[test]
    fn names_as_a_person_writes_them() { for (a, b) in [(".?AVerror@my@@", "class my::error"), (".H", "int"), (".?AUx@@", "struct x"), (".?AV?$vector@H@std@@", "?AV?$vector@H@std@@")] { assert_eq!(plain(a), b); } }
}
