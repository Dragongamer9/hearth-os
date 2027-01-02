//! Things dragged with the mouse from one window to another (OLE drag and drop). What's dragged out of a program is a drag of the desktop's own, so it can be let
//! go over any program; files that are dragged in reach the part of the window that said it takes them.

use std::{fs::File, io::Write, sync::{mpsc, Mutex}, time::Duration};

use super::{desk, exists, input, msg, n::*, origin, Lock};
use crate::{com::{self, bad, long, set_word, word, Hr, Low, Theirs, ARGUMENT, FAIL, NO, NOT_DONE, OK}, facts::{IID_IDataObject, IID_IEnumFORMATETC}, gdi::region::Point, k32, shell, win::*};

const DROP: Hr = 0x4_0100;
const CANCEL: Hr = 0x4_0101;
const NOT_THIS: Hr = bad(0x8004_0064);
const LISTED: Hr = bad(0x8004_0101);
const UNLISTED: Hr = bad(0x8004_0100);
const FILES: u16 = 15; const TEXT: u16 = 13;

/// The parts of windows that take what's dropped on them.
static TAKES: Lock<Vec<(usize, Theirs)>> = Lock::new(Vec::new());
pub fn takes(h: usize) -> bool { TAKES.lock().iter().any(|t| t.0 == h) }

// ---- a FORMATETC: what kind 0, for which device, how it's looked at, which part, in what it comes
fn format_len() -> usize { if long() == 4 { 20 } else { 32 } }
unsafe fn set_format(at: usize, kind: u16) { std::ptr::write_bytes(at as *mut u8, 0, format_len()); *(at as *mut u16) = kind; let o = if long() == 4 { 8 } else { 16 }; *((at + o) as *mut [i32; 3]) = [1, -1, 1]; }
unsafe fn wants(at: usize, kind: u16) -> bool { let o = if long() == 4 { 8 } else { 16 }; let [look, _, how] = *((at + o) as *const [i32; 3]); *(at as *const u16) == kind && look == 1 && how & 1 != 0 }

/// Files from elsewhere, the way a program asks for them.
struct Given(Vec<String>);
face! { GIVEN for Given: [IID_IDataObject] {
    fn GetData(me, f: usize, to: usize) -> Hr {
        if f == 0 || to == 0 { return ARGUMENT }
        if !wants(f, FILES) { return NOT_THIS }
        std::ptr::write_bytes(to as *mut u8, 0, 3 * long());
        *(to as *mut u32) = 1;
        set_word(to + long(), shell::drop_list(&me.0, Point::default()));
        OK
    }
    fn GetDataHere(me, f: usize, to: usize) -> Hr { NOT_THIS }
    fn QueryGetData(me, f: usize) -> Hr { if f != 0 && wants(f, FILES) { OK } else { NOT_THIS } }
    fn GetCanonicalFormatEtc(me, f: usize, to: usize) -> Hr { if to != 0 { set_word(to + long(), 0); } NOT_DONE }
    fn SetData(me, f: usize, m: usize, its: i32) -> Hr { NOT_DONE }
    fn EnumFormatEtc(me, way: u32, out: *mut usize) -> Hr { *out = 0; if way != 1 { return NOT_DONE } *out = com::make(Kinds(Mutex::new(0)), [&KINDS]).given(0); OK }
    fn DAdvise(me, f: usize, how: u32, to: usize, n: *mut u32) -> Hr { bad(0x8004_0003) }
    fn DUnadvise(me, n: u32) -> Hr { bad(0x8004_0003) }
    fn EnumDAdvise(me, out: *mut usize) -> Hr { *out = 0; bad(0x8004_0003) }
} }
struct Kinds(Mutex<u32>);
face! { KINDS for Kinds: [IID_IEnumFORMATETC] {
    fn Next(me, n: u32, to: usize, got: *mut u32) -> Hr {
        let mut at = me.0.lock().unwrap();
        let k = if *at == 0 && n > 0 { set_format(to, FILES); *at = 1; 1 } else { 0 };
        if !got.is_null() { *got = k; }
        if k == n { OK } else { NO }
    }
    fn Skip(me, n: u32) -> Hr { let mut at = me.0.lock().unwrap(); let left = 1 - *at; *at = 1; if n <= left { OK } else { NO } }
    fn Reset(me) -> Hr { *me.0.lock().unwrap() = 0; OK }
    fn Clone(me, out: *mut usize) -> Hr { *out = com::make(Kinds(Mutex::new(*me.0.lock().unwrap())), [&KINDS]).given(0); OK }
} }

pub fn tables() -> [(&'static [&'static str], &'static com::Table); 2] { [(&[], &GIVEN), (&[], &KINDS)] }

/// Files were let go at `p` of the screen, over the first of these that takes them. Whether one did.
pub unsafe fn dropped(over: &[usize], p: Point, files: &[String]) -> bool {
    let Some((_, to)) = over.iter().find_map(|h| TAKES.lock().iter().find(|t| t.0 == *h).map(|t| (t.0, t.1.clone()))) else { return false };
    let d = com::make(Given(files.to_vec()), [&GIVEN]);
    let (data, effect) = (d.at(0), Low::room(4));
    let what = effect.at() as *mut u32;
    // (where it is: two numbers, which a 64 bit program gets as one)
    let both = p.x as u32 as u64 | (p.y as u32 as u64) << 32;
    let old = crate::old::on();
    const LEFT: u32 = 1;
    *what = 7;
    let r = if old { ask!(to.at(), 3, (usize, u32, i32, i32, usize) -> Hr, data, LEFT, p.x, p.y, effect.at()) } else { ask!(to.at(), 3, (usize, u32, u64, usize) -> Hr, data, LEFT, both, effect.at()) };
    if r < 0 { return true }
    *what = 7;
    let r = if old { ask!(to.at(), 4, (u32, i32, i32, usize) -> Hr, LEFT, p.x, p.y, effect.at()) } else { ask!(to.at(), 4, (u32, u64, usize) -> Hr, LEFT, both, effect.at()) };
    if r < 0 || *what & 7 == 0 { ask!(to.at(), 5, () -> Hr,); return true }
    *what = 7;
    if old { ask!(to.at(), 6, (usize, u32, i32, i32, usize) -> Hr, data, 0, p.x, p.y, effect.at()) } else { ask!(to.at(), 6, (usize, u32, u64, usize) -> Hr, data, 0, both, effect.at()) };
    true
}

/// What the desktop says while something is dragged out of here.
pub enum Said { /// what would happen if it was let go now: 1 copied, 2 moved
    Would(u32), /// who it's over wants it, in this form
    Wants(String, File), Dropped, Over(bool) }

unsafe fn has(data: usize, kind: u16) -> bool { let f = Low::room(format_len()); set_format(f.at(), kind); ask!(data, 5, (usize) -> Hr, f.at()) == OK }
/// What the program has, in the words of the desktop.
unsafe fn bytes(data: usize, mime: &str) -> Vec<u8> {
    let kind = if mime == "text/uri-list" { FILES } else { TEXT };
    let (f, m) = (Low::room(format_len()), Low::room(3 * long()));
    set_format(f.at(), kind);
    if ask!(data, 3, (usize, usize) -> Hr, f.at(), m.at()) < 0 { return Vec::new() }
    let at = if *(m.at() as *const u32) == 1 { word(m.at() + long()) } else { 0 };
    let v = if at == 0 { Vec::new() } else if kind == FILES { super::clip::list(&shell::dropped(at)) } else { wide(at as _).replace("\r\n", "\n").into_bytes() };
    ReleaseStgMedium(m.at());
    v
}

win! {
    fn OleInitialize(x: usize) -> Hr { com::CoInitializeEx(x, 2) }
    fn OleUninitialize() { com::CoUninitialize() }
    fn RegisterDragDrop(h: usize, to: usize) -> Hr { if !exists(h) { return bad(0x8004_0102) } if takes(h) { return LISTED } match Theirs::keep(to) { Some(t) => { TAKES.lock().push((h, t)); OK } None => ARGUMENT } }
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
        let mut names = Vec::new();
        if has(data, FILES) { names.push("text/uri-list".to_string()); }
        if has(data, TEXT) { names.extend(["text/plain;charset=utf-8", "text/plain"].map(String::from)); }
        // (something only Windows programs know: it can't go anywhere from here)
        if names.is_empty() || !input::held(VK_LBUTTON) && !input::held(VK_RBUTTON) { return CANCEL }
        let (tx, rx) = mpsc::channel();
        desk::tell(desk::Do::Drag(names, may & 3, tx));
        let (mut would, mut agreed, mut wait) = (0, false, Vec::new());
        let r = loop {
            let mut m: msg::Msg = std::mem::zeroed();
            while msg::PeekMessageW(&mut m, 0, 0, 0, 1) != 0 { if m.m == WM_QUIT { msg::PostQuitMessage(m.a as i32); break } msg::DispatchMessageW(&m); }
            match rx.recv_timeout(Duration::from_millis(10)) {
                Ok(Said::Would(w)) => { would = w & may; ask!(from, 4, (u32) -> Hr, would); }
                Ok(Said::Wants(mime, f)) => wait.push((mime, f)),
                // The button was let go: the program is asked whether that counts, and makes ready what it only promised.
                Ok(Said::Dropped) => match ask!(from, 3, (i32, u32) -> Hr, 0, 0) { DROP => agreed = true, r => { wait.clear(); if r < 0 { break r } break CANCEL } },
                Ok(Said::Over(true)) => break if agreed { *did = would; DROP } else { CANCEL },
                Ok(Said::Over(false)) | Err(mpsc::RecvTimeoutError::Disconnected) => { ask!(from, 3, (i32, u32) -> Hr, 1, 0); break CANCEL }
                Err(_) => { if !agreed { let r = ask!(from, 3, (i32, u32) -> Hr, 0, 1); if r == CANCEL || r < 0 { desk::tell(desk::Do::LetGo); break r } } }
            }
            // (who's under the mouse may ask early: it gets it when it's let go)
            if agreed { for (mime, mut f) in wait.drain(..) { let v = bytes(data, &mime); std::thread::spawn(move || { let _ = f.write_all(&v); }); } }
        };
        input::let_go();
        r
    }
    // (the desktop as one big folder of Windows' isn't here: who asks is told so, and goes on without)
    fn SHGetDesktopFolder(out: *mut usize) -> Hr { *out = 0; FAIL }
    // Which window inside another is at a place of it: 1 not one that's hidden, 2 not one that's off, 4 not one that's see-through.
    fn ChildWindowFromPointEx(h: usize, p: u64, skip: u32) -> usize {
        let (x, y) = (p as i32, (p >> 32) as i32);
        let Some((r, kids)) = super::w(h, |w| (crate::gdi::region::Rect::size(w.inner.w(), w.inner.h()), w.kids.clone())) else { return 0 };
        if !r.has(x, y) { return 0 }
        let o = origin(h);
        kids.into_iter().find(|k| super::w(*k, |w| !(skip & 1 != 0 && w.style & WS_VISIBLE == 0 || skip & 2 != 0 && w.style & WS_DISABLED != 0 || skip & 4 != 0 && w.ex & WS_EX_TRANSPARENT != 0)).unwrap_or(false) && super::rect_of(*k).has(x + o.x, y + o.y)).unwrap_or(h)
    }
    fn ChildWindowFromPoint(h: usize, p: u64) -> usize { ChildWindowFromPointEx(h, p, 0) }
}
