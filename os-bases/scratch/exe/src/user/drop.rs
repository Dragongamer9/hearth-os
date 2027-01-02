//! Things dragged with the mouse from one window to another (OLE drag and drop). What's dragged out of a program is a drag of the desktop's own, so it can be let
//! go over any program; files that are dragged in reach the part of the window that said it takes them.

use std::{fs::File, io::Write, sync::{atomic::{AtomicBool, Ordering::SeqCst}, mpsc, Arc, Mutex}, time::{Duration, Instant}};

use super::{clip, desk, exists, input, msg, n::*, origin, w, Lock};
use crate::{com::{self, bad, long, set_word, word, Hr, Low, Theirs, ARGUMENT, FAIL, NO, NOT_DONE, OK}, facts::{IID_IDataObject, IID_IEnumFORMATETC}, gdi::region::Point, k32, win::*};

const DROP: Hr = 0x4_0100;
const CANCEL: Hr = 0x4_0101;
const NOT_THIS: Hr = bad(0x8004_0064);
const LISTED: Hr = bad(0x8004_0101);
const UNLISTED: Hr = bad(0x8004_0100);
const FILES: u32 = 15; const WIDE: u32 = 13; const TEXT: u32 = 1; const DIB: u32 = 8;
/// What can happen to what's let go: copied, moved, or only pointed to. The desktop has no word for the last one, so to it that's a copy too.
const COPY: u32 = 1; const MOVE: u32 = 2; const LINK: u32 = 4;
/// Everything dragged out of here has this name too: what only this program knows can still go to its other windows.
const PRIVATE: &str = "application/x-brackhorn-drag";

/// The parts of windows that take what's dropped on them.
static TAKES: Lock<Vec<(usize, Arc<Theirs>)>> = Lock::new(Vec::new());
pub fn takes(h: usize) -> bool { TAKES.lock().iter().any(|t| t.0 == h) }

// ---- a FORMATETC: what kind 0, for which device, how it's looked at, which part, in what it comes
fn format_len() -> usize { if long() == 4 { 20 } else { 32 } }
unsafe fn set_format(at: usize, kind: u32) { std::ptr::write_bytes(at as *mut u8, 0, format_len()); *(at as *mut u16) = kind as u16; let o = if long() == 4 { 8 } else { 16 }; *((at + o) as *mut [i32; 3]) = [1, -1, 1]; }
/// The kind that's wanted, when it's wanted whole and as a piece of memory.
unsafe fn wanted(at: usize) -> Option<u32> { let o = if long() == 4 { 8 } else { 16 }; let [look, _, how] = *((at + o) as *const [i32; 3]); (look == 1 && how & 1 != 0).then(|| *(at as *const u16) as u32) }

/// What's dragged in from elsewhere, the way a program asks for it. `all`: the kinds it can have. What it got once is kept, because many ask at every step.
struct Given { names: Vec<String>, all: Arc<Vec<u32>>, got: Mutex<Vec<(String, Vec<u8>)>> }
impl Given {
    fn new(names: Vec<String>) -> Given { let mut all = clip::kinds(&names); if all.contains(&WIDE) { all.push(TEXT); } Given { names, all: Arc::new(all), got: Mutex::new(Vec::new()) } }
    fn get(&self, name: &str) -> Option<Vec<u8>> {
        if let Some(g) = self.got.lock().unwrap().iter().find(|g| g.0 == name) { return Some(g.1.clone()) }
        let (tx, rx) = mpsc::channel();
        desk::tell(desk::Do::Take(name.into(), tx));
        let v = rx.recv_timeout(Duration::from_secs(3)).ok()??;
        self.got.lock().unwrap().push((name.into(), v.clone()));
        Some(v)
    }
    fn made(&self, kind: u32) -> usize { if self.all.contains(&kind) { clip::made(kind, &self.names, &|n| self.get(n)) } else { 0 } }
}
face! { GIVEN for Given: [IID_IDataObject] {
    fn GetData(me, f: usize, to: usize) -> Hr {
        if f == 0 || to == 0 { return ARGUMENT }
        std::ptr::write_bytes(to as *mut u8, 0, 3 * long());
        let m = wanted(f).map_or(0, |k| me.made(k));
        if m == 0 { return NOT_THIS }
        *(to as *mut u32) = 1;
        set_word(to + long(), m);
        OK
    }
    fn GetDataHere(me, f: usize, to: usize) -> Hr { NOT_THIS }
    fn QueryGetData(me, f: usize) -> Hr { if f != 0 && wanted(f).is_some_and(|k| me.all.contains(&k)) { OK } else { NOT_THIS } }
    fn GetCanonicalFormatEtc(me, f: usize, to: usize) -> Hr { if to != 0 { set_word(to + long(), 0); } NOT_DONE }
    fn SetData(me, f: usize, m: usize, its: i32) -> Hr { NOT_DONE }
    fn EnumFormatEtc(me, way: u32, out: *mut usize) -> Hr { *out = 0; if way != 1 { return NOT_DONE } *out = com::make(Kinds(me.all.clone(), Mutex::new(0)), [&KINDS]).given(0); OK }
    fn DAdvise(me, f: usize, how: u32, to: usize, n: *mut u32) -> Hr { bad(0x8004_0003) }
    fn DUnadvise(me, n: u32) -> Hr { bad(0x8004_0003) }
    fn EnumDAdvise(me, out: *mut usize) -> Hr { *out = 0; bad(0x8004_0003) }
} }
struct Kinds(Arc<Vec<u32>>, Mutex<usize>);
face! { KINDS for Kinds: [IID_IEnumFORMATETC] {
    fn Next(me, n: u32, to: usize, got: *mut u32) -> Hr {
        let mut at = me.1.lock().unwrap();
        let k = (n as usize).min(me.0.len() - *at);
        for i in 0..k { set_format(to + i * format_len(), me.0[*at + i]); }
        *at += k;
        if !got.is_null() { *got = k as u32; }
        if k == n as usize { OK } else { NO }
    }
    fn Skip(me, n: u32) -> Hr { let mut at = me.1.lock().unwrap(); let left = me.0.len() - *at; *at += left.min(n as usize); if n as usize <= left { OK } else { NO } }
    fn Reset(me) -> Hr { *me.1.lock().unwrap() = 0; OK }
    fn Clone(me, out: *mut usize) -> Hr { let at = *me.1.lock().unwrap(); *out = com::make(Kinds(me.0.clone(), Mutex::new(at)), [&KINDS]).given(0); OK }
} }

#[cfg(test)]
pub fn tables() -> [(&'static [&'static str], &'static com::Table); 3] { [(&[], &GIVEN), (&[], &KINDS), (&[], &COPIED)] }

// ---- over our windows
/// What the desktop says about something that's dragged over one of our windows. In: what its forms are called, what may happen to it, and whether it's out of this program.
pub enum Way { In(Vec<String>, u32, bool), At(i32, i32), Out, Fell }
/// Something of another program's, or what this one drags itself: its windows get the very thing then, with everything only they know about it.
#[derive(Clone)]
enum What { Given(com::Own<Given>), Own(Arc<Theirs>) }
impl What { fn at(&self) -> usize { match self { What::Given(g) => g.at(0), What::Own(t) => t.at() } } }
/// What's over us now. `on`: the part of a window that takes it there, and how: by itself, or files as a message. `would`: what it said it would do.
struct Now { what: What, names: Vec<String>, may: u32, own: bool, on: Option<(usize, Option<Arc<Theirs>>)>, would: Option<u32>, at: Point }
static NOW: Lock<Option<Now>> = Lock::new(None);
/// What's dragged out of here. `agreed`: it was let go and the program said that counts. `waits`: the window it fell on before that. `did`: what became of it there.
struct Mine { data: Arc<Theirs>, may: u32, to: mpsc::Sender<Said>, agreed: bool, waits: Option<usize>, did: Option<u32> }
static MINE: Lock<Option<Mine>> = Lock::new(None);

/// Where it is, for a program: two numbers, which a 64 bit one gets as one. `first`: what goes before them, where something does.
unsafe fn tell(to: usize, n: usize, first: Option<usize>, keys: u32, p: Point, may: u32) -> u32 {
    let (what, both) = (Low::room(4), p.x as u32 as u64 | (p.y as u32 as u64) << 32);
    let e = what.at() as *mut u32;
    *e = may;
    let r = match (first, crate::old::on()) {
        (Some(d), true) => ask!(to, n, (usize, u32, i32, i32, usize) -> Hr, d, keys, p.x, p.y, what.at()),
        (Some(d), false) => ask!(to, n, (usize, u32, u64, usize) -> Hr, d, keys, both, what.at()),
        (None, true) => ask!(to, n, (u32, i32, i32, usize) -> Hr, keys, p.x, p.y, what.at()),
        (None, false) => ask!(to, n, (u32, u64, usize) -> Hr, keys, both, what.at()),
    };
    if r < 0 { 0 } else { *e & may }
}
unsafe fn enter(to: usize, d: usize, p: Point, may: u32) -> u32 { tell(to, 3, Some(d), keys(true), p, may) }
unsafe fn over(to: usize, p: Point, may: u32) -> u32 { tell(to, 4, None, keys(true), p, may) }
unsafe fn leave(to: &Option<(usize, Option<Arc<Theirs>>)>) { if let Some((h, Some(t))) = to { if exists(*h) { ask!(t.at(), 5, () -> Hr,); } } }
/// The buttons and keys that are held, as these functions have them. (the button of something that comes from elsewhere isn't ours to see)
fn keys(held: bool) -> u32 {
    let k = |v: u32, m: u32| if input::held(v) { m } else { 0 };
    let b = if !held { 0 } else if MINE.lock().is_some() && input::held(VK_RBUTTON) { 2 } else { 1 };
    b | k(VK_SHIFT, 4) | k(VK_CONTROL, 8) | k(VK_MENU, 32)
}

/// The desktop's word about `top`, in the thread that has it.
pub unsafe fn turn(top: usize, way: Way) {
    match way {
        Way::In(names, may, own) => {
            out();
            let what = if own { let Some(d) = MINE.lock().as_ref().map(|m| (m.data.clone(), m.may)) else { return }; (What::Own(d.0), d.1) } else { (What::Given(com::make(Given::new(names.clone()), [&GIVEN])), may | if may & COPY != 0 { LINK } else { 0 }) };
            *NOW.lock() = Some(Now { what: what.0, names, may: what.1, own, on: None, would: None, at: Point::default() });
        }
        Way::At(x, y) => {
            let Some((l, t)) = w(top, |w| (w.rect.l, w.rect.t + w.cap)) else { return };
            let p = Point { x: l + x, y: t + y };
            input::place(p);
            let mut all = Vec::new();
            input::under(top, p, &mut all);
            let Some((what, names, may, was)) = NOW.lock().as_mut().map(|n| { n.at = p; (n.what.clone(), n.names.clone(), n.may, n.on.clone()) }) else { return };
            let files = names.iter().any(|n| n == "text/uri-list");
            let on = all.into_iter().find_map(|h| { let t = TAKES.lock().iter().find(|t| t.0 == h).map(|t| t.1.clone()); if t.is_some() { Some((h, t)) } else { (files && w(h, |w| w.ex & WS_EX_ACCEPTFILES != 0).unwrap_or(false)).then_some((h, None)) } });
            let same = was.as_ref().map(|x| x.0) == on.as_ref().map(|x| x.0);
            if !same { leave(&was); if let Some(n) = NOW.lock().as_mut() { n.on = on.clone(); } }
            let would = match &on { None => 0, Some((_, None)) => if may & COPY != 0 { COPY } else { may & MOVE }, Some((_, Some(t))) => if same { over(t.at(), p, may) } else { enter(t.at(), what.at(), p, may) } };
            let (new, own) = { let mut n = NOW.lock(); let Some(n) = n.as_mut() else { return }; (n.would.replace(would) != Some(would), n.own) };
            if !new { return }
            desk::tell(desk::Do::Would((would != 0).then(|| names.iter().find(|n| *n == "text/uri-list").or(names.first()).cloned()).flatten(), would));
            if own { if let Some(m) = MINE.lock().as_ref() { let _ = m.to.send(Said::Here(would)); } }
        }
        Way::Out => out(),
        Way::Fell => {
            // (what this program drags itself is only handed over once it said that it's let go)
            if NOW.lock().as_ref().is_some_and(|n| n.own) { if let Some(m) = MINE.lock().as_mut() { if !m.agreed { m.waits = Some(top); return } } }
            let Some(n) = NOW.lock().take() else { desk::tell(desk::Do::Took(false)); return };
            let did = match &n.on {
                Some((h, _)) if !exists(*h) => 0,
                Some((_, Some(t))) if n.would.unwrap_or(0) != 0 => tell(t.at(), 6, Some(n.what.at()), keys(false), n.at, n.may),
                Some((h, None)) => {
                    let m = match &n.what { What::Given(g) => g.made(FILES), What::Own(d) => piece(d.at(), FILES).map_or(0, |b| super::res::heap_copy(&b)) };
                    // (where it fell is in there too, as the window counts)
                    if m != 0 { let o = origin(*h); *((m + 4) as *mut [i32; 3]) = [n.at.x - o.x, n.at.y - o.y, 0]; msg::post(*h, WM_DROPFILES, m, 0); COPY } else { 0 }
                }
                on => { leave(on); 0 }
            };
            desk::tell(desk::Do::Took(did != 0));
            if n.own { if let Some(m) = MINE.lock().as_mut() { m.did = Some(did); } }
        }
    }
}
unsafe fn out() { let n = NOW.lock().take(); if let Some(n) = n { leave(&n.on); } }

// ---- out of our windows
/// What the desktop says while something is dragged out of here.
pub enum Said { /// what would happen if it was let go now, over another program and over this one
    Would(u32), Here(u32), /// who it's over wants it, in this form
    Wants(String, File), Dropped, Over(bool) }
/// A button came up. While something's dragged the desktop keeps that to itself, so then it never began.
static LIFTED: AtomicBool = AtomicBool::new(false);
pub fn lifted() { LIFTED.store(true, SeqCst); }

unsafe fn has(data: usize, kind: u32) -> bool { let f = Low::room(format_len()); set_format(f.at(), kind); ask!(data, 5, (usize) -> Hr, f.at()) == OK }
/// What the program has of one kind.
unsafe fn piece(data: usize, kind: u32) -> Option<Vec<u8>> {
    let (f, m) = (Low::room(format_len()), Low::room(3 * long()));
    set_format(f.at(), kind);
    if ask!(data, 3, (usize, usize) -> Hr, f.at(), m.at()) < 0 { return None }
    let at = if *(m.at() as *const u32) == 1 { word(m.at() + long()) } else { 0 };
    let v = (at != 0).then(|| std::slice::from_raw_parts(k32::GlobalLock(at) as *const u8, k32::GlobalSize(at)).to_vec());
    ReleaseStgMedium(m.at());
    v
}

/// What's copied now, as a program asks for it through an object (OleGetClipboard). Each piece that's given is the program's own.
struct Copied;
face! { COPIED for Copied: [IID_IDataObject] {
    fn GetData(me, f: usize, to: usize) -> Hr {
        if f == 0 || to == 0 { return ARGUMENT }
        std::ptr::write_bytes(to as *mut u8, 0, 3 * long());
        let m = wanted(f).map_or(0, |k| clip::data(k));
        if m == 0 { return NOT_THIS }
        *(to as *mut u32) = 1;
        set_word(to + long(), super::res::heap_copy(std::slice::from_raw_parts(m as *const u8, k32::GlobalSize(m))));
        OK
    }
    fn GetDataHere(me, f: usize, to: usize) -> Hr { NOT_THIS }
    fn QueryGetData(me, f: usize) -> Hr { if f != 0 && wanted(f).is_some_and(|k| clip::formats().contains(&k)) { OK } else { NOT_THIS } }
    fn GetCanonicalFormatEtc(me, f: usize, to: usize) -> Hr { if to != 0 { set_word(to + long(), 0); } NOT_DONE }
    fn SetData(me, f: usize, m: usize, its: i32) -> Hr { NOT_DONE }
    fn EnumFormatEtc(me, way: u32, out: *mut usize) -> Hr { *out = 0; if way != 1 { return NOT_DONE } *out = com::make(Kinds(Arc::new(clip::formats().into_iter().filter(|k| *k != 2).collect()), Mutex::new(0)), [&KINDS]).given(0); OK }
    fn DAdvise(me, f: usize, how: u32, to: usize, n: *mut u32) -> Hr { bad(0x8004_0003) }
    fn DUnadvise(me, n: u32) -> Hr { bad(0x8004_0003) }
    fn EnumDAdvise(me, out: *mut usize) -> Hr { *out = 0; bad(0x8004_0003) }
} }
/// What a program copied as an object, and which copying that was.
static LENT: Lock<Option<(Theirs, u32)>> = Lock::new(None);

win! {
    fn OleGetClipboard(out: *mut usize) -> Hr { *out = com::make(Copied, [&COPIED]).given(0); OK }
    // (everything it has is taken now: then nobody has to come back for it, also when the program is gone)
    fn OleSetClipboard(p: usize) -> Hr {
        let mut kinds = Vec::new();
        if p != 0 {
            let all = Low::room(8);
            if ask!(p, 8, (u32, usize) -> Hr, 1, all.at()) == OK && word(all.at()) != 0 {
                let (e, f) = (word(all.at()), Low::room(format_len()));
                while kinds.len() < 64 && ask!(e, 3, (u32, usize, usize) -> Hr, 1, f.at(), 0) == OK { let k = *(f.at() as *const u16) as u32; if !kinds.contains(&k) { kinds.push(k); } }
                ask!(e, 2, () -> u32,);
            } else { kinds = [FILES, WIDE, TEXT, DIB].into_iter().filter(|k| has(p, *k)).collect(); }
        }
        let got = kinds.into_iter().filter_map(|k| Some((k, piece(p, k)?))).collect();
        clip::put_all(got);
        let was = { let now = Theirs::keep(p).map(|t| (t, clip::GetClipboardSequenceNumber())); std::mem::replace(&mut *LENT.lock(), now) };
        drop(was);
        OK
    }
    fn OleIsCurrentClipboard(p: usize) -> Hr { let l = LENT.lock(); if l.as_ref().is_some_and(|l| l.0.at() == p && l.1 == clip::GetClipboardSequenceNumber()) { OK } else { NO } }
    fn OleFlushClipboard() -> Hr { let was = LENT.lock().take(); drop(was); OK }
    fn OleInitialize(x: usize) -> Hr { com::CoInitializeEx(x, 2) }
    fn OleUninitialize() { com::CoUninitialize() }
    fn RegisterDragDrop(h: usize, to: usize) -> Hr { if !exists(h) { return bad(0x8004_0102) } if takes(h) { return LISTED } match Theirs::keep(to) { Some(t) => { TAKES.lock().push((h, Arc::new(t))); OK } None => ARGUMENT } }
    fn RevokeDragDrop(h: usize) -> Hr { let was = { let mut t = TAKES.lock(); t.iter().position(|t| t.0 == h).map(|i| t.remove(i)) }; if was.is_some() { OK } else { UNLISTED } }
    fn ReleaseStgMedium(m: usize) {
        if m == 0 { return }
        let (how, what, who) = (*(m as *const u32), word(m + long()), word(m + 2 * long()));
        if what != 0 { match how { 1 if who == 0 => { k32::GlobalFree(what); } 2 => com::CoTaskMemFree(what), 4 | 8 => { ask!(what, 2, () -> u32,); } 16 if who == 0 => { crate::gdi::DeleteObject(what); } _ => {} } }
        if who != 0 { ask!(who, 2, () -> u32,); }
        std::ptr::write_bytes(m as *mut u8, 0, 3 * long());
    }
    fn DoDragDrop(data: usize, from: usize, may: u32, did: *mut u32) -> Hr {
        if data == 0 || from == 0 || did.is_null() { return ARGUMENT }
        *did = 0;
        let button = if input::held(VK_LBUTTON) { 1 } else if input::held(VK_RBUTTON) { 2 } else { return CANCEL };
        let Some(held) = Theirs::keep(data) else { return ARGUMENT };
        let all: Vec<u32> = [FILES, WIDE, TEXT, DIB, clip::registered("PNG")].into_iter().filter(|k| has(data, *k)).collect();
        let mut names = clip::names(&all);
        names.push(PRIVATE.into());
        let (tx, rx) = mpsc::channel();
        LIFTED.store(false, SeqCst);
        let old = MINE.lock().replace(Mine { data: Arc::new(held), may, to: tx.clone(), agreed: false, waits: None, did: None });
        drop(old);
        desk::tell(desk::Do::Drag(names, may & 7, tx));
        // (`here`: over a window of this program, which says more exactly what it would do than the desktop can)
        let (mut would, mut here, mut agreed, mut asked, mut wait, mut up) = (0, false, false, Instant::now(), Vec::new(), None::<Instant>);
        let give = |mime: &str, mut f: File| -> Option<File> { let Some(v) = clip::form(mime, &|k| piece(data, k)) else { return Some(f) }; std::thread::spawn(move || { let _ = f.write_all(&v); }); None };
        let r = 'all: loop {
            let (mut m, mut esc): (msg::Msg, i32) = (std::mem::zeroed(), 0);
            while msg::PeekMessageW(&mut m, 0, 0, 0, 1) != 0 {
                match m.m {
                    WM_QUIT => { msg::PostQuitMessage(m.a as i32); break 'all CANCEL }
                    // (the keys are the drag's as long as it lasts)
                    WM_KEYDOWN | WM_SYSKEYDOWN => if m.a as u32 == VK_ESCAPE { esc = 1; },
                    WM_KEYUP | WM_SYSKEYUP => {}
                    _ => { msg::DispatchMessageW(&m); }
                }
            }
            if esc != 0 && !agreed { let r = ask!(from, 3, (i32, u32) -> Hr, 1, keys(true)); if r != OK { break if r == DROP { CANCEL } else { r } } }
            match rx.recv_timeout(Duration::from_millis(10)) {
                Ok(Said::Here(e)) => { (would, here) = (e, true); ask!(from, 4, (u32) -> Hr, would); }
                Ok(Said::Would(e)) => if !here || !NOW.lock().as_ref().is_some_and(|n| n.own) { (would, here) = (e & may, false); ask!(from, 4, (u32) -> Hr, would); },
                // (who's under the mouse may ask early. What the program can only give when it's let go waits until then)
                Ok(Said::Wants(mime, f)) => { asked = Instant::now(); if let Some(f) = give(&mime, f) { if !agreed { wait.push((mime, f)); } } }
                // The button was let go: the program is asked whether that counts, and makes ready what it only promised.
                Ok(Said::Dropped) => match ask!(from, 3, (i32, u32) -> Hr, 0, keys(false)) {
                    DROP => {
                        (agreed, asked) = (true, Instant::now());
                        for (mime, f) in wait.drain(..) { give(&mime, f); }
                        let on = MINE.lock().as_mut().and_then(|m| { m.agreed = true; m.waits.take() });
                        if let Some(h) = on { msg::raw(h, msg::Raw::Drag(Way::Fell)); }
                    }
                    r => { desk::tell(desk::Do::Took(false)); break if r < 0 { r } else { CANCEL } }
                },
                Ok(Said::Over(true)) => if !here { break if agreed { *did = would; DROP } else { CANCEL } },
                Ok(Said::Over(false)) | Err(mpsc::RecvTimeoutError::Disconnected) => if !(agreed && here && would != 0) { if !agreed { ask!(from, 3, (i32, u32) -> Hr, 1, 0); } break CANCEL },
                Err(_) => {}
            }
            if agreed {
                // (a window of ours says itself what it did with it. Somebody else who took it and never says so isn't waited for forever)
                let mine = MINE.lock().as_ref().and_then(|m| m.did);
                if let Some(d) = mine { *did = d; break DROP }
                if asked.elapsed() > Duration::from_secs(30) { break DROP }
                continue
            }
            if LIFTED.load(SeqCst) && up.get_or_insert_with(Instant::now).elapsed() > Duration::from_millis(400) { break CANCEL }
            let r = ask!(from, 3, (i32, u32) -> Hr, 0, keys(false) | button);
            if r == CANCEL || r < 0 { break r }
        };
        desk::tell(desk::Do::LetGo);
        if NOW.lock().as_ref().is_some_and(|n| n.own) { out(); }
        input::let_go();
        let was = MINE.lock().take();
        drop(was);
        r
    }
    // (the desktop as one big folder of Windows' isn't here: who asks is told so, and goes on without)
    fn SHGetDesktopFolder(out: *mut usize) -> Hr { *out = 0; FAIL }
    // Which window inside another is at a place of it: 1 not one that's hidden, 2 not one that's off, 4 not one that's see-through.
    fn ChildWindowFromPointEx(h: usize, p: u64, skip: u32) -> usize {
        let (x, y) = (p as i32, (p >> 32) as i32);
        let Some((r, kids)) = w(h, |w| (crate::gdi::region::Rect::size(w.inner.w(), w.inner.h()), w.kids.clone())) else { return 0 };
        if !r.has(x, y) { return 0 }
        let o = origin(h);
        kids.into_iter().find(|k| w(*k, |w| !(skip & 1 != 0 && w.style & WS_VISIBLE == 0 || skip & 2 != 0 && w.style & WS_DISABLED != 0 || skip & 4 != 0 && w.ex & WS_EX_TRANSPARENT != 0)).unwrap_or(false) && super::rect_of(*k).has(x + o.x, y + o.y)).unwrap_or(h)
    }
    fn ChildWindowFromPoint(h: usize, p: u64) -> usize { ChildWindowFromPointEx(h, p, 0) }
}
