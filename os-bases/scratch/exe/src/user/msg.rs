//! Messages: each thread's queue, and what a window does with what it isn't interested in.

use std::{cell::RefCell, collections::{HashMap, VecDeque}, sync::{atomic::{AtomicBool, AtomicIsize, AtomicU32, AtomicU64, Ordering::SeqCst}, Arc, Mutex}};

use super::{convert, desk, drop::Way, exists, input, look, me, menu, n::*, pack, paint, rect_of, res, scroll, seen, top_of, us, w, Cs, Lock};
use crate::{gdi, gdi::region::{Point, Rect}, sync, win::*};

/// MSG, as it is in memory.
#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct Msg { pub h: usize, pub m: u32, pub pad: u32, pub a: usize, pub b: isize, pub time: u32, pub x: i32, pub y: i32, pub pad2: u32 }

/// What the desktop says happened, not yet a message.
pub enum Raw { Key { code: u32, down: bool, again: bool, base: u32, text: String, caps: bool, num: bool }, Move(i32, i32), /// how far it went, while it stands still for the desktop
    By(i32, i32), Left, Button(u32, bool), Wheel(i32, bool), Active(bool), Sized { w: i32, h: i32, serial: u32, states: u32 }, Placed(i32, i32), Gone, Scale(u32), Close, Drag(super::drop::Way), Copied, Colors }

pub struct Sent { h: usize, m: u32, a: usize, b: isize, wide: bool, done: AtomicBool, result: AtomicIsize, then: usize, with: usize }
#[derive(Clone)]
struct Timer { h: usize, id: usize, every: u32, next: u64, call: usize }
#[derive(Default)]
struct In { posted: VecDeque<Msg>, sent: VecDeque<Arc<Sent>>, raw: VecDeque<(usize, Raw)>, made: VecDeque<Msg>, quit: Option<i32>, timers: Vec<Timer>, rest: VecDeque<u8> }
/// `came`: how often anything came. `waits`: whether something sent is waiting.
pub struct Queue { id: u32, came: AtomicU64, waits: AtomicU32, inner: Mutex<In> }
static QUEUES: Mutex<Option<HashMap<u32, Arc<Queue>>>> = Mutex::new(None);
fn queue(t: u32) -> Arc<Queue> { QUEUES.lock().unwrap().get_or_insert_with(HashMap::new).entry(t).or_insert_with(|| Arc::new(Queue { id: t, came: AtomicU64::new(1), waits: AtomicU32::new(0), inner: Mutex::new(In::default()) })).clone() }
thread_local! { static MINE: RefCell<Option<Arc<Queue>>> = const { RefCell::new(None) }; static LAST: RefCell<Msg> = const { RefCell::new(Msg { h: 0, m: 0, pad: 0, a: 0, b: 0, time: 0, x: 0, y: 0, pad2: 0 }) }; static SENDING: RefCell<Vec<Arc<Sent>>> = const { RefCell::new(Vec::new()) }; static HALF: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) }; static SEEN: std::cell::Cell<u64> = const { std::cell::Cell::new(0) }; }
fn mine() -> Arc<Queue> { MINE.with(|m| m.borrow_mut().get_or_insert_with(|| queue(me())).clone()) }
impl Queue {
    fn add(&self, f: impl FnOnce(&mut In)) { f(&mut self.inner.lock().unwrap()); self.came.fetch_add(1, SeqCst); sync::ring(); }
}
pub fn now() -> u32 { unsafe { crate::k32::GetTickCount() } }
fn now64() -> u64 { unsafe { crate::k32::GetTickCount64() } }

pub fn raw(h: usize, r: Raw) {
    crate::pad::heard::hear(h, &r);
    super::raw::hear(&r);
    let Some(t) = w(h, |w| w.thread) else { return };
    queue(t).add(|q| {
        // (only where the mouse is now counts, not every step on the way)
        if let (Raw::Move(..), Some((h2, Raw::Move(..)))) = (&r, q.raw.back()) { if *h2 == h { q.raw.pop_back(); } }
        if let (Raw::Drag(Way::At(..)), Some((h2, Raw::Drag(Way::At(..))))) = (&r, q.raw.back()) { if *h2 == h { q.raw.pop_back(); } }
        if let (Raw::By(x, y), Some((h2, Raw::By(x2, y2)))) = (&r, q.raw.back_mut()) { if *h2 == h { *x2 += x; *y2 += y; return } }
        q.raw.push_back((h, r));
    });
}
/// How far the mouse itself went, wherever its pointer is.
pub fn went(x: i32, y: i32) { crate::pad::heard::went(x, y); super::raw::went(x, y); }
pub fn to_all(r: Raw) {
    // (once for each thread that has windows)
    let all: Vec<usize> = us(|u| { let mut seen = Vec::new(); u.tops.iter().filter(|h| { let t = u.wins[h].thread; let new = !seen.contains(&t); seen.push(t); new }).copied().collect() });
    for h in all { raw(h, match r { Raw::Copied => Raw::Copied, _ => Raw::Colors }); }
}
/// For a thread of our own that has an answer for one that waits in `until`: that one looks again only when a message comes, so it gets one that says nothing.
pub fn nudge(t: u32) { queue(t).add(|q| q.posted.push_back(Msg { time: now(), ..Msg::default() })); }
/// A window of this thread has something to paint.
pub fn poke(t: u32) { if t == me() { mine().came.fetch_add(1, SeqCst); } else { queue(t).add(|_| ()); } }
pub fn window_gone(h: usize) { let q = mine(); let mut q = q.inner.lock().unwrap(); q.timers.retain(|t| t.h != h); q.posted.retain(|m| m.h != h); q.made.retain(|m| m.h != h); }

pub fn post(h: usize, m: u32, a: usize, b: isize) -> bool {
    if h == 0xffff { let all = us(|u| u.tops.clone()); for h in all { post(h, m, a, b); } return true }
    let t = if h == 0 { me() } else { match w(h, |w| w.thread) { Some(t) => t, None => { if super::peers::post(h, m, a, b) { return true } set_error(1400); return false } } };
    let p = input::cursor();
    queue(t).add(|q| q.posted.push_back(Msg { h, m, a, b, time: now(), x: p.x, y: p.y, ..Msg::default() }));
    true
}
/// A timer of our own, that no window has: it comes as a message to none, with this number.
pub fn own_timer(id: usize, ms: u32) { mine().add(|i| { i.timers.retain(|t| t.h != 0 || t.id != id); i.timers.push(Timer { h: 0, id, every: ms, next: now64() + ms as u64, call: 0 }); }); }
/// A message made out of what the desktop said.
pub fn made(h: usize, m: u32, a: usize, b: isize) { let p = input::cursor(); mine().inner.lock().unwrap().made.push_back(Msg { h, m, a, b, time: now(), x: p.x, y: p.y, ..Msg::default() }); }

pub unsafe fn send(h: usize, m: u32, a: usize, b: isize) -> isize { send_as(true, h, m, a, b) }
pub unsafe fn send_as(wide: bool, h: usize, m: u32, a: usize, b: isize) -> isize {
    if h == 0xffff || h == usize::MAX { let all = us(|u| u.tops.clone()); for h in all { send_as(wide, h, m, a, b); } return 1 }
    let Some((t, p, pw)) = w(h, |w| (w.thread, w.proc, w.wide)) else { set_error(1400); return 0 };
    if t == me() { hook_sent(h, m, a, b); return convert::call(p, pw, wide, h, m, a, b) }
    let s = Arc::new(Sent { h, m, a, b, wide, done: AtomicBool::new(false), result: AtomicIsize::new(0), then: 0, with: 0 });
    give(t, s.clone());
    wait_done(&s, u32::MAX);
    s.result.load(SeqCst)
}
/// For a window of ours, from another program: it's sent, and nobody waits for the answer.
pub fn leave(h: usize, m: u32, a: usize, b: isize) -> bool { let Some(t) = w(h, |w| w.thread) else { return false }; give(t, Arc::new(Sent { h, m, a, b, wide: true, done: AtomicBool::new(false), result: AtomicIsize::new(0), then: 0, with: 0 })); true }
fn give(t: u32, s: Arc<Sent>) { let q = queue(t); q.waits.fetch_add(1, SeqCst); q.add(|q| q.sent.push_back(s)); }
/// Until the other thread answered. What's sent to this one meanwhile is done first, or two would wait for each other.
unsafe fn wait_done(s: &Arc<Sent>, ms: u32) -> bool {
    let q = mine();
    let until = now64() + ms as u64;
    loop {
        if s.done.load(SeqCst) { return true }
        do_sent();
        if s.done.load(SeqCst) { return true }
        if !exists(s.h) { return false }
        let left = if ms == u32::MAX { 200 } else { until.saturating_sub(now64()).min(200) as u32 };
        if left == 0 { return false }
        sync::wait_or(&[], false, left, &|| s.done.load(SeqCst) || q.waits.load(SeqCst) > 0);
    }
}
unsafe fn do_sent() {
    let q = mine();
    while q.waits.load(SeqCst) > 0 {
        let Some(s) = q.inner.lock().unwrap().sent.pop_front() else { break };
        q.waits.fetch_sub(1, SeqCst);
        let Some((p, pw)) = w(s.h, |w| (w.proc, w.wide)) else { s.done.store(true, SeqCst); sync::ring(); continue };
        SENDING.with(|x| x.borrow_mut().push(s.clone()));
        let r = convert::call(p, pw, s.wide, s.h, s.m, s.a, s.b);
        SENDING.with(|x| x.borrow_mut().pop());
        if !s.done.load(SeqCst) { s.result.store(r, SeqCst); s.done.store(true, SeqCst); }
        sync::ring();
        if s.then != 0 { let f: extern "win64" fn(usize, u32, usize, isize) = std::mem::transmute(s.then); f(s.h, s.m, s.with, r); }
    }
}

fn to_paint(only: usize) -> Option<usize> {
    let me = me();
    us(|u| {
        for t in u.tops.iter().rev() {
            if u.wins[t].thread != me || u.wins[t].style & WS_VISIBLE == 0 { continue }
            let mut all = Vec::new();
            u.tree(*t, &mut all);
            if let Some(h) = all.into_iter().find(|h| { let w = &u.wins[h]; !w.stale.is_empty() && !u.muted(*h) && (only == 0 || *h == only) && u.seen(*h) }) { return Some(h) }
        }
        None
    })
}

/// The next message, in the order Windows gives them. `h`: only those of a window (and what's in it); `least` to `most`: only these.
pub unsafe fn next(h: usize, least: u32, most: u32, take: bool, wait: bool) -> Option<Msg> {
    let q = mine();
    let fits = |m: &Msg| (h == 0 || m.h == h || (h == usize::MAX && m.h == 0) || (h != 0 && us(|u| { let mut x = m.h; while let Some(w) = u.wins.get(&x) { if x == h { return true } if !w.child() { return false } x = w.parent; } false }))) && ((least == 0 && most == 0) || (m.m >= least && m.m <= most));
    loop {
        let came = q.came.load(SeqCst);
        do_sent();
        let from = |v: &mut VecDeque<Msg>| { let i = v.iter().position(&fits)?; if take { v.remove(i) } else { v.get(i).copied() } };
        { let mut i = q.inner.lock().unwrap(); let p = i.posted.clone(); drop(i); if let Some(k) = p.iter().position(&fits) { let m = p[k]; if take { i = q.inner.lock().unwrap(); if let Some(k) = i.posted.iter().position(|x| x.h == m.h && x.m == m.m && x.a == m.a && x.b == m.b && x.time == m.time) { i.posted.remove(k); } } return Some(m) } }
        loop {
            let mut v = std::mem::take(&mut q.inner.lock().unwrap().made);
            let got = from(&mut v);
            { let mut i = q.inner.lock().unwrap(); while let Some(m) = v.pop_back() { i.made.push_front(m); } }
            if got.is_some() { return got }
            let Some((h, r)) = q.inner.lock().unwrap().raw.pop_front() else { break };
            input::turn(h, r);
        }
        if (least == 0 && most == 0) || (least..=most).contains(&WM_QUIT) { let mut i = q.inner.lock().unwrap(); if let Some(c) = i.quit { if i.posted.is_empty() { if take { i.quit = None; } return Some(Msg { m: WM_QUIT, a: c as usize, time: now(), ..Msg::default() }) } } }
        if (least == 0 && most == 0) || (least..=most).contains(&WM_PAINT) { if let Some(p) = to_paint(0).filter(|p| h == 0 || fits(&Msg { h: *p, m: WM_PAINT, ..Msg::default() })) { let c = input::cursor(); return Some(Msg { h: p, m: WM_PAINT, time: now(), x: c.x, y: c.y, ..Msg::default() }) } }
        let t = now64();
        let (due, until) = { let i = q.inner.lock().unwrap(); (i.timers.iter().find(|x| x.next <= t).cloned(), i.timers.iter().map(|x| x.next).min()) };
        if let Some(d) = due {
            let m = Msg { h: d.h, m: WM_TIMER, a: d.id, b: d.call as isize, time: now(), ..Msg::default() };
            if fits(&m) { if take { if let Some(x) = q.inner.lock().unwrap().timers.iter_mut().find(|x| x.h == d.h && x.id == d.id) { x.next = t + x.every as u64; } } return Some(m) }
        }
        desk::flush();
        if input::hovering() { continue }
        if !wait { return None }
        let ms = match until { Some(u) if u > t => (u - t).min(u32::MAX as u64 - 1) as u32, Some(_) => 10, None => u32::MAX };
        sync::wait_or(&[], false, ms.min(input::hover_in()), &|| q.came.load(SeqCst) != came || q.waits.load(SeqCst) > 0);
    }
}
unsafe fn get(to: *mut Msg, h: usize, least: u32, most: u32, take: bool, wait: bool, wide: bool) -> Option<Msg> {
    // (letters of more than one byte come one byte at a time)
    let q = mine();
    if !wide && take { if let Some(b) = q.inner.lock().unwrap().rest.pop_front() { let m = LAST.with(|l| Msg { a: b as usize, ..*l.borrow() }); *to = m; return Some(m) } }
    let mut m = next(h, least, most, take, wait)?;
    hook_got(&mut m, take);
    LAST.with(|l| *l.borrow_mut() = m);
    if !wide && matches!(m.m, WM_CHAR | WM_SYSCHAR) && m.a > 127 {
        let t = HALF.with(|f| { let mut f = f.borrow_mut(); f.extend((m.a as u16).to_le_bytes()); let u: Vec<u16> = f.chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect(); match String::from_utf16(&u) { Ok(s) => { f.clear(); s } Err(_) if u.len() == 1 => String::new(), Err(_) => { f.clear(); String::new() } } });
        let b = t.as_bytes();
        if b.is_empty() { m.a = 0; } else { m.a = b[0] as usize; if take { q.inner.lock().unwrap().rest.extend(&b[1..]); } }
    }
    *to = m;
    Some(m)
}
pub unsafe fn dispatch(m: &Msg, wide: bool) -> isize {
    if m.m == WM_TIMER && m.b != 0 { let f: extern "win64" fn(usize, u32, usize, u32) = std::mem::transmute(m.b); f(m.h, m.m, m.a, now()); return 0 }
    if m.h == 0 { return 0 }
    let mut a = m.a;
    if !wide && matches!(m.m, WM_CHAR | WM_SYSCHAR) && w(m.h, |w| w.wide).unwrap_or(false) && a > 127 {
        // (and are put together again for a window that wants whole ones)
        thread_local! { static BYTES: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) }; }
        let t = BYTES.with(|b| { let mut b = b.borrow_mut(); b.push(a as u8); match std::str::from_utf8(&b) { Ok(s) => { let s = s.to_string(); b.clear(); Some(s) } Err(e) => { if e.error_len().is_some() { b.clear(); } None } } });
        let Some(t) = t else { return 0 };
        let u = crate::win::w(&t);
        for c in &u[..u.len() - 1] { send(m.h, m.m, *c as usize, m.b); }
        a = u[u.len() - 1] as usize;
    }
    let Some((p, pw)) = w(m.h, |w| (w.proc, w.wide)) else { return 0 };
    hook_sent(m.h, m.m, a, m.b);
    convert::call(p, pw, wide, m.h, m.m, a, m.b)
}
/// Runs until `done` says so, as a menu or a dialog does. Gives false when the program is to end.
pub unsafe fn until(mut each: impl FnMut(&Msg) -> bool, done: &dyn Fn() -> bool) -> bool {
    while !done() {
        let Some(m) = next(0, 0, 0, true, true) else { continue };
        if m.m == WM_QUIT { mine().inner.lock().unwrap().quit = Some(m.a as i32); mine().came.fetch_add(1, SeqCst); return false }
        LAST.with(|l| *l.borrow_mut() = m);
        if !each(&m) { translate(&m); dispatch(&m, true); }
    }
    true
}
pub unsafe fn translate(m: &Msg) -> bool {
    if !matches!(m.m, WM_KEYDOWN | WM_SYSKEYDOWN) { return false }
    let t = input::text_of(m.b);
    let q = mine();
    let mut i = q.inner.lock().unwrap();
    for c in t.encode_utf16().collect::<Vec<_>>().into_iter().rev() { i.posted.push_front(Msg { m: if m.m == WM_KEYDOWN { WM_CHAR } else { WM_SYSCHAR }, a: c as usize, ..*m }); }
    drop(i);
    if !t.is_empty() { q.came.fetch_add(1, SeqCst); }
    true
}

// ---- hooks: a program watching its own windows
struct Hook { id: usize, kind: i32, call: usize, thread: u32 }
static HOOKS: Lock<Vec<Hook>> = Lock::new(Vec::new());
thread_local! { static IN: std::cell::Cell<usize> = const { std::cell::Cell::new(0) }; }
unsafe fn hook(kind: i32, after: usize, code: i32, a: usize, b: isize) -> isize {
    let me = me();
    let Some((id, f)) = ({ let h = HOOKS.lock(); let x = h.iter().rev().filter(|h| h.kind == kind && (h.thread == me || h.thread == 0)).find(|h| after == 0 || h.id < after).map(|h| (h.id, h.call)); x }) else { return 0 };
    let was = IN.with(|i| i.replace(id));
    let f: extern "win64" fn(i32, usize, isize) -> isize = std::mem::transmute(f);
    let r = if crate::old::is_back(f as usize) { crate::old::user::hook(f as usize, kind, code, a, b) } else { f(code, a, b) };
    IN.with(|i| i.set(was));
    r
}
fn hooked(kind: i32) -> bool { HOOKS.lock().iter().any(|h| h.kind == kind) }
pub unsafe fn hook_create(h: usize, cs: &Cs) -> bool { if !hooked(5) { return true } let c = [cs as *const Cs as usize, 0]; hook(5, 0, 3, h, c.as_ptr() as isize) == 0 && exists(h) }
pub unsafe fn hook_destroy(h: usize) { if hooked(5) { hook(5, 0, 4, h, 0); } }
unsafe fn hook_sent(h: usize, m: u32, a: usize, b: isize) { if hooked(4) { let c = [b as usize, a, m as usize, h]; hook(4, 0, 0, 0, c.as_ptr() as isize); } }
unsafe fn hook_got(m: &mut Msg, take: bool) { if hooked(3) { hook(3, 0, 0, take as usize, m as *mut Msg as isize); } if matches!(m.m, WM_KEYDOWN | WM_KEYUP | WM_SYSKEYDOWN | WM_SYSKEYUP) && hooked(2) && hook(2, 0, 0, m.a, m.b) != 0 { m.m = WM_NULL; } }
pub unsafe fn hook_filter(code: i32, m: &Msg) -> bool { hooked(-1) && hook(-1, 0, code, 0, m as *const Msg as isize) != 0 }

/// The brush and the colors a control gets when its window has no wish of its own.
fn control_colors(m: u32, dc: usize) -> isize {
    let field = matches!(m, WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX);
    let i = if field { 40 } else { 15 };
    gdi::with(dc, (), |d| { d.ink = look::sys(8); d.paper = look::sys(i); });
    gdi::color_brush(i as usize) as isize
}
/// A window's menu bar and scroll bars are where its frame is.
unsafe fn hit(h: usize, p: Point) -> i32 {
    let Some((r, inner, child, cap, thick, style)) = us(|u| u.wins.get(&h).map(|w| (w.rect, w.inner, w.child(), w.cap, w.is(WS_THICKFRAME), w.style))) else { return HTNOWHERE };
    let r = if child { rect_of(h) } else { r };
    if !r.has(p.x, p.y) { return HTNOWHERE }
    if inner.moved(r.l, r.t).has(p.x, p.y) { return HTCLIENT }
    let (x, y) = (p.x - r.l, p.y - r.t);
    if let Some(v) = scroll::at(h, x, y) { return if v { HTVSCROLL } else { HTHSCROLL } }
    if !child && y < cap { return HTCAPTION }
    if !child && y < inner.t && menu::of(h) != 0 { return HTMENU }
    let _ = (thick, style);
    HTBORDER
}

win! {
    fn GetMessageW(m: *mut Msg, h: usize, a: u32, b: u32) -> i32 { match get(m, h, a, b, true, true, true) { Some(m) => (m.m != WM_QUIT) as i32, None => -1 } }
    fn GetMessageA(m: *mut Msg, h: usize, a: u32, b: u32) -> i32 { match get(m, h, a, b, true, true, false) { Some(m) => (m.m != WM_QUIT) as i32, None => -1 } }
    fn PeekMessageW(m: *mut Msg, h: usize, a: u32, b: u32, f: u32) -> i32 { get(m, h, a, b, f & 1 != 0, false, true).is_some() as i32 }
    fn PeekMessageA(m: *mut Msg, h: usize, a: u32, b: u32, f: u32) -> i32 { get(m, h, a, b, f & 1 != 0, false, false).is_some() as i32 }
    fn TranslateMessage(m: *const Msg) -> i32 { translate(&*m) as i32 }
    fn DispatchMessageW(m: *const Msg) -> isize { dispatch(&*m, true) }
    fn DispatchMessageA(m: *const Msg) -> isize { dispatch(&*m, false) }
    fn SendMessageW(h: usize, m: u32, a: usize, b: isize) -> isize { send_as(true, h, m, a, b) }
    fn SendMessageA(h: usize, m: u32, a: usize, b: isize) -> isize { send_as(false, h, m, a, b) }
    fn SendMessageTimeoutW(h: usize, m: u32, a: usize, b: isize, f: u32, ms: u32, r: *mut isize) -> isize {
        let t = w(h, |w| w.thread).unwrap_or(me());
        if t == me() || h == 0xffff { let v = send_as(true, h, m, a, b); if !r.is_null() { *r = v; } return 1 }
        let s = Arc::new(Sent { h, m, a, b, wide: true, done: AtomicBool::new(false), result: AtomicIsize::new(0), then: 0, with: 0 });
        give(t, s.clone());
        if !wait_done(&s, ms) { set_error(err::TIMEOUT); return 0 }
        if !r.is_null() { *r = s.result.load(SeqCst); }
        1
    }
    fn SendMessageTimeoutA(h: usize, m: u32, a: usize, b: isize, f: u32, ms: u32, r: *mut isize) -> isize { SendMessageTimeoutW(h, m, a, b, f, ms, r) }
    fn SendNotifyMessageW(h: usize, m: u32, a: usize, b: isize) -> i32 { let Some(t) = w(h, |w| w.thread) else { return super::peers::notify(h, m, a, b) as i32 }; if t == me() { send(h, m, a, b); } else { give(t, Arc::new(Sent { h, m, a, b, wide: true, done: AtomicBool::new(false), result: AtomicIsize::new(0), then: 0, with: 0 })); } 1 }
    fn SendNotifyMessageA(h: usize, m: u32, a: usize, b: isize) -> i32 { SendNotifyMessageW(h, m, a, b) }
    fn PostMessageW(h: usize, m: u32, a: usize, b: isize) -> i32 { post(h, m, a, b) as i32 }
    fn PostMessageA(h: usize, m: u32, a: usize, b: isize) -> i32 { post(h, m, a, b) as i32 }
    fn PostThreadMessageW(t: u32, m: u32, a: usize, b: isize) -> i32 { queue(t).add(|q| q.posted.push_back(Msg { m, a, b, time: now(), ..Msg::default() })); 1 }
    fn PostThreadMessageA(t: u32, m: u32, a: usize, b: isize) -> i32 { PostThreadMessageW(t, m, a, b) }
    fn PostQuitMessage(c: i32) { mine().add(|q| q.quit = Some(c)) }
    fn InSendMessage() -> i32 { SENDING.with(|s| !s.borrow().is_empty()) as i32 }
    fn InSendMessageEx(x: usize) -> u32 { SENDING.with(|s| !s.borrow().is_empty()) as u32 }
    fn ReplyMessage(r: isize) -> i32 { let s = SENDING.with(|s| s.borrow().last().cloned()); match s { Some(s) => { s.result.store(r, SeqCst); s.done.store(true, SeqCst); sync::ring(); 1 } None => 0 } }
    fn GetMessageTime() -> i32 { LAST.with(|l| l.borrow().time as i32) }
    fn GetMessagePos() -> u32 { LAST.with(|l| pack(l.borrow().x, l.borrow().y) as u32) }
    fn GetMessageExtraInfo() -> isize { 0 }
    fn SetMessageExtraInfo(x: isize) -> isize { 0 }
    fn GetQueueStatus(f: u32) -> u32 { let q = mine(); let i = q.inner.lock().unwrap(); let mut s = 0; if !i.posted.is_empty() { s |= 8; } if !i.raw.is_empty() || !i.made.is_empty() { s |= 7; } if !i.sent.is_empty() { s |= 0x40; } let t = now64(); if i.timers.iter().any(|x| x.next <= t) { s |= 0x10; } drop(i); if to_paint(0).is_some() { s |= 0x20; } let s = s & f; s << 16 | s }
    fn GetInputState() -> i32 { (GetQueueStatus(7) != 0) as i32 }
    fn WaitMessage() -> i32 { MsgWaitForMultipleObjectsEx(0, std::ptr::null(), u32::MAX, 0xff, 4); 1 }
    fn MsgWaitForMultipleObjects(n: u32, h: *const Handle, every: i32, ms: u32, f: u32) -> u32 { MsgWaitForMultipleObjectsEx(n, h, ms, f, 0) }
    fn MsgWaitForMultipleObjectsEx(n: u32, h: *const Handle, ms: u32, f: u32, how: u32) -> u32 {
        let q = mine();
        let all = gdi::slice(h, n as i32);
        let until = now64() + ms as u64;
        desk::flush();
        loop {
            let came = q.came.load(SeqCst);
            // (what was there when it last looked doesn't count as new, unless it's said that it does)
            if GetQueueStatus(f) != 0 && (how & 4 != 0 || came != SEEN.with(|s| s.get())) { SEEN.with(|s| s.set(came)); let r = sync::wait(all, false, 0); return if n > 0 && r < n { r } else { n } }
            let next = { let i = q.inner.lock().unwrap(); i.timers.iter().map(|x| x.next).min() };
            let t = now64();
            let mut left = if ms == u32::MAX { u32::MAX } else { until.saturating_sub(t) as u32 };
            if f & 0x10 != 0 { if let Some(x) = next { left = left.min(x.saturating_sub(t).max(1) as u32); } }
            let r = sync::wait_or(all, false, left, &|| q.came.load(SeqCst) != came || q.waits.load(SeqCst) > 0);
            if r < n || r == sync::WAIT_FAILED { return r }
            if q.waits.load(SeqCst) > 0 && f & 0x40 == 0 { do_sent(); continue }
            if r == 258 && ms != u32::MAX && now64() >= until { return 258 }
            if r == 258 && f & 0x10 != 0 && GetQueueStatus(0x10) != 0 { return n }
        }
    }
    fn WaitForInputIdle(p: usize, ms: u32) -> u32 { 0 }
    fn AttachThreadInput(a: u32, b: u32, on: i32) -> i32 { 1 }
    fn IsGUIThread(make: i32) -> i32 { 1 }

    fn SetTimer(h: usize, id: usize, ms: u32, call: Back) -> usize {
        let t = if h == 0 { me() } else { match w(h, |w| w.thread) { Some(t) => t, None => { set_error(1400); return 0 } } };
        let ms = ms.clamp(10, 0x7fff_ffff);
        let q = queue(t);
        let mut i = q.inner.lock().unwrap();
        let id = if h == 0 && !i.timers.iter().any(|t| t.h == 0 && t.id == id) { (1..).map(|n| n + 0x7f00).find(|n| !i.timers.iter().any(|t| t.h == 0 && t.id == *n)).unwrap_or(1) } else { id };
        i.timers.retain(|t| t.h != h || t.id != id);
        i.timers.push(Timer { h, id, every: ms, next: now64() + ms as u64, call });
        drop(i);
        q.add(|_| ());
        if h == 0 { id } else { id.max(1) }
    }
    fn KillTimer(h: usize, id: usize) -> i32 { let t = if h == 0 { me() } else { w(h, |w| w.thread).unwrap_or(me()) }; let q = queue(t); let mut i = q.inner.lock().unwrap(); let n = i.timers.len(); i.timers.retain(|t| t.h != h || t.id != id); (i.timers.len() != n) as i32 }
    fn SetCoalescableTimer(h: usize, id: usize, ms: u32, call: Back, late: u32) -> usize { SetTimer(h, id, ms, call) }

    fn SetWindowsHookExW(kind: i32, call: Back, m: usize, t: u32) -> usize { if !matches!(kind, -1 | 2 | 3 | 4 | 5) { set_error(err::PARAMETER); return 0 } static NEXT: AtomicU32 = AtomicU32::new(1); let id = NEXT.fetch_add(1, SeqCst) as usize * 4 + 0x2_0000; HOOKS.lock().push(Hook { id, kind, call, thread: t }); id }
    fn SetWindowsHookExA(kind: i32, call: Back, m: usize, t: u32) -> usize { SetWindowsHookExW(kind, call, m, t) }
    fn UnhookWindowsHookEx(h: usize) -> i32 { let mut a = HOOKS.lock(); let n = a.len(); a.retain(|x| x.id != h); (a.len() != n) as i32 }
    fn CallNextHookEx(h: usize, code: i32, a: usize, b: isize) -> isize { let id = IN.with(|i| i.get()); let Some(k) = ({ let x = HOOKS.lock(); let k = x.iter().find(|x| x.id == id).map(|x| x.kind); k }) else { return 0 }; hook(k, id, code, a, b) }
    fn CallMsgFilterW(m: *const Msg, code: i32) -> i32 { hook_filter(code, &*m) as i32 }

    fn DefWindowProcW(h: usize, m: u32, a: usize, b: isize) -> isize {
        match m {
            WM_NCCREATE => { let c = &*(b as *const Cs); if !c.text.is_null() && (c.text as usize) > 65535 { let t = crate::win::w(&wide(c.text)); w(h, |w| w.text = t); } 1 }
            WM_NCCALCSIZE => {
                let r = &mut *(b as *mut Rect);
                let Some((style, ex, menu)) = w(h, |w| (w.style, w.ex, !w.child() && w.id != 0)) else { return 0 };
                let f = super::frame(style, ex, menu);
                *r = Rect::new(r.l + f.l, r.t + f.t, r.r - f.r, r.b - f.b);
                let (v, u) = scroll::shown(h);
                if v { r.r = (r.r - super::bar_size()).max(r.l); }
                if u { r.b = (r.b - super::bar_size()).max(r.t); }
                0
            }
            WM_NCHITTEST => hit(h, super::unpack(b)) as isize,
            WM_NCPAINT => { paint::draw_frame(h); 0 }
            WM_NCACTIVATE => 1,
            WM_ERASEBKGND => {
                let Some(br) = w(h, |w| w.class.brush) else { return 0 };
                if br == 0 { return 0 }
                let mut r = Rect::default();
                gdi::GetClipBox(a, &mut r);
                gdi::FillRect(a, &r, br);
                1
            }
            WM_PAINT => { let mut p = paint::Ps::default(); paint::BeginPaint(h, &mut p); paint::EndPaint(h, &p); 0 }
            WM_PRINT | WM_PRINTCLIENT => 0,
            WM_SETREDRAW => { let spoiled = w(h, |w| { w.mute = a == 0; !w.stale.is_empty() || !w.kids.is_empty() }).unwrap_or(false); if a != 0 && spoiled { poke(me()); } 0 }
            WM_CLOSE => { super::destroy(h, true); 0 }
            WM_SETTEXT => { let t = if b == 0 { Vec::new() } else { crate::win::w(&wide(b as _)) }; w(h, |w| w.text = t); super::title_changed(h); 1 }
            WM_GETTEXT => { let t = w(h, |w| w.text.clone()).unwrap_or_default(); convert::put_most(&t, b as *mut u16, a, true) }
            WM_GETTEXTLENGTH => w(h, |w| w.text.len() as isize).unwrap_or(0),
            WM_SETICON => { let k = (a != 0 && a != 2) as usize; let r = w(h, |w| std::mem::replace(&mut w.icon[k], b as usize)).unwrap_or(0); res::icon_changed(h); r as isize }
            WM_GETICON => w(h, |w| w.icon[(a == 1) as usize]).unwrap_or(0) as isize,
            WM_SETCURSOR => {
                let (child, p) = w(h, |w| (w.child(), w.parent)).unwrap_or_default();
                if child && send(p, WM_SETCURSOR, a, b) != 0 { return 1 }
                if b as i16 as i32 == HTCLIENT { let c = w(a, |w| w.class.cursor).unwrap_or(0); if c != 0 { input::SetCursor(c); return 1 } return 0 }
                input::SetCursor(res::standard_cursor(32512));
                0
            }
            WM_MOUSEACTIVATE => { let (child, p) = w(h, |w| (w.child(), w.parent)).unwrap_or_default(); if child { let r = send(p, m, a, b); if r != 0 { return r } } 1 }
            WM_ACTIVATE => { if a & 0xffff != 0 && a >> 16 & 0xffff == 0 { input::focus(h); } 0 }
            WM_WINDOWPOSCHANGED => {
                let f = *((b + 32) as *const u32);
                let Some((r, i, child, style)) = w(h, |w| (w.rect, w.inner, w.child(), w.style)) else { return 0 };
                if f & SWP_NOMOVE == 0 { let (x, y) = (r.l + i.l, r.t + i.t); send(h, WM_MOVE, 0, pack(x, y)); }
                if f & SWP_NOSIZE == 0 { send(h, WM_SIZE, if child { 0 } else if style & WS_MAXIMIZE != 0 { 2 } else { 0 }, pack(i.w(), i.h())); }
                0
            }
            WM_SYSCOMMAND => {
                match a & 0xfff0 {
                    0xf060 => { send(h, WM_CLOSE, 0, 0); }
                    0xf020 => { super::show(h, 6); }
                    0xf030 => { super::show(h, 3); }
                    0xf120 => { super::show(h, 9); }
                    0xf010 => desk::tell(desk::Do::Move(h)),
                    0xf000 => desk::tell(desk::Do::Size(h, [0, 4, 8, 1, 5, 9, 2, 6, 10][(a & 15) % 9])),
                    0xf100 => menu::by_keys(top_of(h), b as u32),
                    _ => {}
                }
                0
            }
            WM_NCLBUTTONDOWN => {
                match a as i32 {
                    HTCAPTION => { send(h, WM_SYSCOMMAND, 0xf012, b); }
                    // (Wayland counts a window's edges its own way: top 1, bottom 2, left 4, right 8)
                    k @ HTLEFT..=HTBOTTOMRIGHT => desk::tell(desk::Do::Size(h, [4, 8, 1, 5, 9, 2, 6, 10][(k - HTLEFT) as usize])),
                    HTMENU => menu::by_mouse(h),
                    HTVSCROLL | HTHSCROLL => scroll::pressed(h, a as i32 == HTVSCROLL, super::unpack(b)),
                    _ => {}
                }
                0
            }
            WM_NCLBUTTONDBLCLK => { if a as i32 == HTCAPTION { send(h, WM_SYSCOMMAND, if w(h, |w| w.is(WS_MAXIMIZE)).unwrap_or(false) { 0xf120 } else { 0xf030 }, b); } else if a as i32 == HTVSCROLL || a as i32 == HTHSCROLL { scroll::pressed(h, a as i32 == HTVSCROLL, super::unpack(b)); } 0 }
            WM_RBUTTONUP => { let p = input::cursor(); send(h, WM_CONTEXTMENU, h, pack(p.x, p.y)); 0 }
            WM_CONTEXTMENU | WM_HELP => { if let Some(p) = w(h, |w| w.child().then_some(w.parent)).flatten() { send(p, m, a, b); } 0 }
            WM_MOUSEWHEEL | WM_MOUSEHWHEEL => { if let Some(p) = w(h, |w| w.child().then_some(w.parent)).flatten() { return send(p, m, a, b) } 0 }
            WM_SYSKEYDOWN => { if a as u32 == VK_F4 && b >> 29 & 1 != 0 { let t = top_of(h); if w(t, |w| w.class.style & CS_NOCLOSE == 0).unwrap_or(false) { post(t, WM_SYSCOMMAND, 0xf060, 0); } } else { input::alone(a as u32); } 0 }
            WM_KEYDOWN => { if a as u32 == VK_F10 { input::alone(VK_F10); } 0 }
            WM_SYSKEYUP | WM_KEYUP => { if matches!(a as u32, VK_MENU | VK_F10) && input::was_alone(a as u32) && seen(top_of(h)) { send(top_of(h), WM_SYSCOMMAND, 0xf100, 0); } 0 }
            WM_SYSCHAR => { if a == 13 || a == 9 || a == 27 { return 0 } let t = top_of(h); if a == 32 { return 0 } send(t, WM_SYSCOMMAND, 0xf100, a as isize); 0 }
            WM_CTLCOLORMSGBOX..=WM_CTLCOLORSTATIC => control_colors(m, a),
            WM_VKEYTOITEM | WM_CHARTOITEM => -1,
            WM_QUERYUISTATE => if input::cues() { 0 } else { 3 },
            WM_CHANGEUISTATE | WM_UPDATEUISTATE => 0,
            WM_MENUCHAR => 0,
            WM_GETFONT => 0,
            0x0210 => 0,
            _ => 0,
        }
    }
}
