//! Windows for 32 bit programs. The windows are the same ones (user/); what's different is what goes to them and comes from them: structs with addresses in
//! them are shorter, and the program's window procedures are 32 bit. `shapes.rs` has each struct's two forms and which message carries which.
//!
//! On its way from the program to us a struct is written out in our form, and the other way in the program's. When the call is over, what was changed in one
//! is changed in the other. While a struct is under way both forms know each other: a program that passes on what it got (to DefWindowProc, to the procedure
//! that was there before) passes on the very same one, with whatever came behind it that only who made it knows.

use std::sync::{atomic::{AtomicUsize, Ordering::SeqCst}, Mutex};

use super::{address_of, back, front, is_back, shapes::{self as s, *}, Kind, Raw, Regs, Way};
use crate::{gdi, user::{self, convert, dialog, misc, msg, n::*, res}, win::*};

/// A struct in both forms. Each part: where it is in ours, where in a 32 bit program's, and how many bytes (or what: see below).
pub struct Shape { pub name: &'static str, pub long: usize, pub short: usize, pub parts: &'static [(u16, u16, u16)] }
const LONG: u16 = 0xfffe;
const CALL: u16 = 0xffff;

/// Four bytes as eight: small numbers below 0 stay that (-1 for "none", -3 for no parent), everything else is an address or a handle.
pub fn longer(v: u32) -> usize { if v >= 0xffff_0000 { v as i32 as isize as usize } else { v as usize } }

/// A window procedure the program gives us: its own, or one it got from us.
fn proc_in(v: u32) -> usize { match STUBS.lock().unwrap().iter().find(|x| x.1 == v) { Some(x) => x.0, None => back(v as usize) } }
/// And one that it's given: its own as it was, and one of ours as a piece of code it can call.
fn proc_out(p: usize) -> u32 {
    if is_back(p) { return front(p as u64) as u32 }
    if p < 65536 && p < convert::STAND { return p as u32 }
    let p = if p < 65536 { p } else { convert::stand_in(p, true) };
    let mut all = STUBS.lock().unwrap();
    if let Some(x) = all.iter().find(|x| x.0 == p) { return x.1 }
    let a = super::new_stub("a window procedure of ours".into(), Way::Proc(p)) as u32;
    all.push((p, a));
    a
}
static STUBS: Mutex<Vec<(usize, u32)>> = Mutex::new(Vec::new());
pub unsafe fn called(r: &mut Regs, p: usize) { r.eax = to_proc(p, r.arg(0) as usize, r.arg(1), longer(r.arg(2)), r.arg(3), convert::real(p, true).1) as u32; }

impl Shape {
    /// A timer's message has the function to call in it: where that is in both forms.
    unsafe fn timer(&self, short: usize, long: usize) -> Option<(*mut u32, *mut usize)> { (std::ptr::eq(self, &MSG) && *((short + 4) as *const u32) == WM_TIMER).then_some(((short + 12) as _, (long + 24) as _)) }
    /// From the program's form into ours: only what's different, so that what doesn't fit in four bytes stays as it was.
    unsafe fn widen(&self, short: usize, long: usize) {
        let timer = self.timer(short, long);
        let was = timer.map_or(0, |t| *t.1);
        for (to, from, n) in self.parts {
            let (to, from) = (long + *to as usize, short + *from as usize);
            match *n {
                LONG => { let (v, was) = ((from as *const u32).read_unaligned(), (to as *const usize).read_unaligned()); if was as u32 != v { (to as *mut usize).write_unaligned(longer(v)); } }
                CALL => { let (v, was) = ((from as *const u32).read_unaligned(), (to as *const usize).read_unaligned()); if proc_out(was) != v { (to as *mut usize).write_unaligned(proc_in(v)); } }
                n => std::ptr::copy(from as *const u8, to as *mut u8, n as usize),
            }
        }
        if let Some((s, l)) = timer { *l = if proc_out(was) == *s { was } else { convert::real(proc_in(*s), true).0 }; }
    }
    /// From ours into the program's: only what's different too, because what nobody changed may be where nothing can be written.
    unsafe fn shorten(&self, long: usize, short: usize) {
        let timer = std::ptr::eq(self, &MSG) && *((long + 8) as *const u32) == WM_TIMER;
        for (at, to, n) in self.parts {
            let (from, to) = (long + *at as usize, short + *to as usize);
            match *n {
                LONG | CALL => {
                    let v = (from as *const usize).read_unaligned();
                    let v = if *n == CALL || timer && *at == 24 { proc_out(v) } else { address_of(self.name, v as u64) };
                    if (to as *const u32).read_unaligned() != v { (to as *mut u32).write_unaligned(v); }
                }
                n => if libc::memcmp(from as _, to as _, n as usize) != 0 { std::ptr::copy(from as *const u8, to as *mut u8, n as usize); },
            }
        }
    }
}

// ---- structs under way
struct Pair { id: usize, short: usize, long: usize, shape: &'static Shape, n: usize }
static PAIRS: Mutex<Vec<Pair>> = Mutex::new(Vec::new());
/// The other form of a struct, for as long as the call it goes with.
pub struct Held { pub at: usize, short: usize, long: usize, shape: &'static Shape, n: usize, to_short: bool, own: Option<(usize, Vec<u64>)> }
impl Held {
    unsafe fn each(&self, short: bool) { for i in 0..self.n { let (a, b) = (self.short + i * self.shape.short, self.long + i * self.shape.long); if short { self.shape.shorten(b, a) } else { self.shape.widen(a, b) } } }
    unsafe fn known(to_short: bool, p: usize) -> Option<Held> {
        let all = PAIRS.lock().unwrap();
        let x = all.iter().rev().find(|x| p == if to_short { x.long } else { x.short })?;
        let h = Held { at: if to_short { x.short } else { x.long }, short: x.short, long: x.long, shape: x.shape, n: x.n, to_short, own: None };
        drop(all);
        h.each(to_short);
        Some(h)
    }
    unsafe fn new(to_short: bool, p: usize, shape: &'static Shape, n: usize) -> Held {
        static NEXT: AtomicUsize = AtomicUsize::new(1);
        let id = NEXT.fetch_add(1, SeqCst);
        let mut room = vec![0u64; (if to_short { shape.short } else { shape.long } * n).div_ceil(8) + 1];
        let at = room.as_mut_ptr() as usize;
        let (short, long) = if to_short { (at, p) } else { (p, at) };
        let h = Held { at, short, long, shape, n, to_short, own: Some((id, room)) };
        h.each(to_short);
        PAIRS.lock().unwrap().push(Pair { id, short, long, shape, n });
        h
    }
    /// Our form of a struct of the program's.
    pub unsafe fn long(p: usize, shape: &'static Shape, n: usize) -> Held { match Self::known(false, p) { Some(h) if std::ptr::eq(h.shape, shape) => h, _ => Self::new(false, p, shape, n) } }
    /// And the program's form of one of ours.
    unsafe fn short(p: usize, shape: &'static Shape, n: usize) -> Held { match Self::known(true, p) { Some(h) if std::ptr::eq(h.shape, shape) => h, _ => Self::new(true, p, shape, n) } }
}
impl Drop for Held {
    fn drop(&mut self) {
        unsafe { self.each(!self.to_short); }
        if let Some((id, _)) = &self.own { PAIRS.lock().unwrap().retain(|x| x.id != *id); }
    }
}

// ---- messages
/// What lParam of a message is.
enum Carried { Nothing, Struct(&'static Shape, usize), Call, /// a row's number where a rectangle comes back
    Row, /// a place for a number as long as an address
    Number }
/// `long`: whether `b` points to our form of it. `who`: what kind of window gets it.
unsafe fn carried(who: &str, h: usize, m: u32, a: usize, b: usize, long: bool) -> Carried {
    if b < 65536 || b >= usize::MAX - 65536 { return Carried::Nothing }
    match m {
        WM_NOTIFY => {
            let (from, code) = if long { (*(b as *const usize), *((b + 16) as *const u32)) } else { (*(b as *const u32) as usize, *((b + 8) as *const u32)) };
            let from = class_of(from);
            return Carried::Struct(s::noticed(code, &from), 1)
        }
        // EM_SETWORDBREAKPROC, LVM_SORTITEMS, LVM_SORTITEMSEX
        0xd0 | 0x1030 | 0x1051 => return Carried::Call,
        0x1104 => return Carried::Row,
        0x189 | 0x148 if !convert::texts(h, m == 0x148) => return Carried::Number,
        _ => {}
    }
    match s::carried(m, who) { Some((x, many)) => Carried::Struct(x, if many { a } else { 1 }), None => Carried::Nothing }
}
/// The kind of window of ours, or nothing for one of the program's own.
fn class_of(h: usize) -> String {
    let Some((name, own, now)) = user::w(h, |w| (if w.class.ours { w.class.name.clone() } else { String::new() }, w.class.proc, w.proc)) else { return String::new() };
    // (a class the program made out of one of ours is still that kind, as long as nobody's in between)
    if name.is_empty() && own == now { user::class_with(own).unwrap_or_default() } else if user::rich::is(&name) { user::rich::NAMES[0].into() } else { name }
}

/// From ours to a window procedure of the program's. `more`: what a procedure on top of another gets besides.
pub unsafe fn told(p: usize, h: usize, m: u32, a: usize, b: isize, more: &[usize]) -> isize {
    let go = |b: usize| -> isize {
        match more { [id, data] => { let f: extern "win64" fn(usize, u32, usize, usize, usize, usize) -> isize = std::mem::transmute(p); f(h, m, a, b, *id, *data) } _ => { let f: extern "win64" fn(usize, u32, usize, usize) -> isize = std::mem::transmute(p); f(h, m, a, b) } }
    };
    let b = b as usize;
    match carried(&class_of(h), h, m, a, b, true) {
        Carried::Nothing => go(address_of("message", b as u64) as usize),
        Carried::Struct(x, n) => { let k = Held::short(b, x, n); go(k.at) }
        Carried::Call => go(proc_out(b) as usize),
        Carried::Row => { let mut r = *(b as *const [u32; 4]); let was = (b as *const usize).read_unaligned(); let v = go(r.as_mut_ptr() as usize); if was as u32 != r[0] || v != 0 { *(b as *mut [u32; 4]) = r; } v }
        Carried::Number => { let mut n = 0u32; let v = go(&raw mut n as usize); *(b as *mut usize) = longer(n); v }
    }
}
/// From the program to a window, or to a procedure of ours: `go` gets lParam as we have it.
unsafe fn tell(who: &str, h: usize, m: u32, a: usize, b: u32, go: impl FnOnce(isize) -> isize) -> i32 {
    let b = longer(b);
    (match carried(who, h, m, a, b, false) {
        Carried::Nothing => go(b as isize),
        Carried::Struct(x, n) => { let k = Held::long(b, x, n); go(k.at as isize) }
        Carried::Call => go(proc_in(b as u32) as isize),
        Carried::Row => { let p = b as *mut [u32; 4]; let mut r = [0u64; 2]; r[0] = longer((*p)[0]) as u64; let v = go(r.as_mut_ptr() as isize); if v != 0 { *p = *(r.as_ptr() as *const [u32; 4]); } v }
        Carried::Number => { let mut n = 0usize; let v = go(&raw mut n as isize); *(b as *mut u32) = n as u32; v }
    }) as i32
}
unsafe fn to_window(wide: bool, h: u32, m: u32, a: u32, b: u32) -> i32 { let (h, a) = (longer(h), longer(a)); tell(&class_of(h), h, m, a, b, |b| unsafe { msg::send_as(wide, h, m, a, b) }) }
/// CallWindowProc: `p` is the program's, made callable, or the number of one of ours.
unsafe fn to_proc(p: usize, h: usize, m: u32, a: usize, b: u32, wide: bool) -> i32 {
    let (q, k) = convert::real(p, wide);
    // (one of ours says what it is itself: the window may be of a class the program made out of it)
    let who = user::class_with(q).unwrap_or_else(|| class_of(h));
    tell(&who, h, m, a, b, |b| unsafe { convert::call(q, k, wide, h, m, a, b) })
}

/// A hook of the program's (SetWindowsHookEx): what it gets is a struct too, and in two of them that has another inside.
pub unsafe fn hook(f: usize, kind: i32, code: i32, a: usize, b: isize) -> isize {
    let f: extern "win64" fn(i32, usize, usize) -> isize = std::mem::transmute(f);
    let b = b as usize;
    match (kind, code) {
        (-1 | 3, _) => { let k = Held::short(b, &MSG, 1); f(code, a, k.at) }
        (4, _) => {
            let c = b as *mut usize;
            let (h, m, wp, lp) = (*c.add(3), *c.add(2) as u32, *c.add(1), *c);
            let inner = match carried(&class_of(h), h, m, wp, lp, true) { Carried::Struct(x, n) => Some(Held::short(lp, x, n)), _ => None };
            let mut c = [inner.as_ref().map_or(lp, |k| k.at), wp, m as usize, h];
            let k = Held::short(c.as_mut_ptr() as usize, &CWPSTRUCT, 1);
            f(code, a, k.at)
        }
        (5, 3) => {
            let c = b as *mut usize;
            let inner = Held::short(*c, &CREATESTRUCTW, 1);
            let mut c = [inner.at, *c.add(1)];
            let k = Held::short(c.as_mut_ptr() as usize, &CBT_CREATEWNDW, 1);
            f(code, a, k.at)
        }
        (5, 5) if b > 65535 => { let k = Held::short(b, &CBTACTIVATESTRUCT, 1); f(code, a, k.at) }
        _ => f(code, a, b),
    }
}

// ---- functions
/// Functions that take a struct with another shape here: which argument, and which.
static TAKE: &[(&[&str], usize, &Shape)] = &[
    (&["RegisterClassA", "RegisterClassW"], 0, &WNDCLASSW), (&["RegisterClassExA", "RegisterClassExW"], 0, &WNDCLASSEXW), (&["GetClassInfoA", "GetClassInfoW"], 2, &WNDCLASSW), (&["GetClassInfoExA", "GetClassInfoExW"], 2, &WNDCLASSEXW),
    (&["GetMessageA", "GetMessageW", "PeekMessageA", "PeekMessageW", "TranslateMessage", "DispatchMessageA", "DispatchMessageW", "CallMsgFilterW"], 0, &MSG), (&["IsDialogMessageA", "IsDialogMessageW"], 1, &MSG), (&["TranslateAcceleratorA", "TranslateAcceleratorW"], 2, &MSG),
    (&["BeginPaint", "EndPaint"], 1, &PAINTSTRUCT), (&["InsertMenuItemA", "InsertMenuItemW", "SetMenuItemInfoA", "SetMenuItemInfoW", "GetMenuItemInfoA", "GetMenuItemInfoW"], 3, &MENUITEMINFOW), (&["SetMenuInfo", "GetMenuInfo"], 1, &MENUINFO),
    (&["TrackMouseEvent"], 0, &TRACKMOUSEEVENT), (&["GetCursorInfo"], 0, &CURSORINFO), (&["FlashWindowEx"], 0, &FLASHWINFO), (&["GetGUIThreadInfo"], 1, &GUITHREADINFO), (&["GetComboBoxInfo"], 1, &COMBOBOXINFO),
    (&["CreateIconIndirect"], 0, &ICONINFO), (&["GetIconInfo"], 1, &ICONINFO), (&["MessageBoxIndirectA", "MessageBoxIndirectW"], 0, &MSGBOXPARAMSW), (&["ImageList_GetImageInfo"], 2, &IMAGEINFO),
    (&["CreateBrushIndirect"], 0, &LOGBRUSH), (&["ExtCreatePen"], 2, &LOGBRUSH), (&["CreateBitmapIndirect"], 0, &BITMAP), (&["GetCharacterPlacementW"], 4, &GCP_RESULTSW),
    (&["GetOpenFileNameA", "GetOpenFileNameW", "GetSaveFileNameA", "GetSaveFileNameW"], 0, &OPENFILENAMEW), (&["SHBrowseForFolder", "SHBrowseForFolderA", "SHBrowseForFolderW"], 0, &BROWSEINFOW), (&["ShellExecuteExA", "ShellExecuteExW"], 0, &SHELLEXECUTEINFOW), (&["SHFileOperationA", "SHFileOperationW"], 0, &SHFILEOPSTRUCTW), (&["SHGetFileInfoW"], 2, &SHFILEINFOW), (&["SHGetFileInfoA"], 2, &SHFILEINFOA),
    (&["Shell_NotifyIconA"], 1, &NOTIFYICONDATAA), (&["Shell_NotifyIconW"], 1, &NOTIFYICONDATAW), (&["UpdateLayeredWindowIndirect"], 1, &UPDATELAYEREDWINDOWINFO),
];
pub fn takes(name: &str) -> Option<(usize, &'static Shape)> { TAKE.iter().find(|t| t.0.contains(&name)).map(|t| (t.1, t.2)) }
/// Arguments that are a handle but may be a small number below 0: a window that goes before or after all others, or no parent at all.
const SIGNED: &[(&str, usize)] = &[("CreateWindowExA", 8), ("CreateWindowExW", 8), ("SetWindowPos", 1), ("DeferWindowPos", 2), ("GetMessageA", 1), ("GetMessageW", 1), ("PeekMessageA", 1), ("PeekMessageW", 1), ("SetParent", 1), ("FindWindowExA", 0), ("FindWindowExW", 0), ("PostMessageA", 2), ("PostMessageW", 2), ("PostThreadMessageA", 2), ("PostThreadMessageW", 2)];
/// Ones with a struct nobody has written over yet.
pub const NOT_YET: &[&str] = &["PolyTextOutW", "GetWindowLongPtrA", "GetWindowLongPtrW", "SetWindowLongPtrA", "SetWindowLongPtrW", "GetClassLongPtrA", "GetClassLongPtrW", "SetClassLongPtrA", "SetClassLongPtrW"];

/// What a function of the parts with windows is here: as it's written down, apart from what's above.
pub fn way(name: &str) -> Option<Way> {
    if NOT_YET.contains(&name) { return None }
    let sig = own::sig(name).or_else(|| user::sig(name)).or_else(|| gdi::sig(name)).or_else(|| crate::shell::sig(name)).or_else(|| crate::links::sig(name)).or_else(|| crate::filing::sig(name)).or_else(|| crate::lwapi::sig(name)).or_else(|| crate::pick::sig(name)).or_else(|| crate::stream::sig(name)).or_else(|| crate::wanted::sig(name)).or_else(|| crate::said::sig(name)).or_else(|| crate::screens::sig(name))?;
    let shaped = takes(name);
    let kinds: Vec<Kind> = sig.takes.iter().enumerate().map(|(i, t)| if shaped.is_some_and(|s| s.0 == i) { Kind::Long } else if SIGNED.contains(&(name, i)) { Kind::Signed } else { super::kind(t.0, t.1) }).collect();
    if kinds.contains(&Kind::Unknown) { return None }
    Some(match shaped { Some((at, shape)) => Way::Shaped { sig, takes: kinds, at, shape }, None => Way::Same { sig, takes: kinds, own_stack: !CALLER_CLEANS.contains(&name) } })
}
/// The few that leave their arguments on the stack.
const CALLER_CLEANS: &[&str] = &["_ismbblead"];

/// wsprintf has any number of arguments, 4 bytes each.
pub fn raw(n: &str) -> Option<(Raw, u32)> {
    Some(match n {
        "wsprintfA" => ((|r| unsafe { r.eax = misc::wvsprintfA(r.arg(0) as usize as _, r.arg(1) as usize as _, r.args().add(2) as _) as u32 }) as Raw, 0),
        "wsprintfW" => ((|r| unsafe { r.eax = misc::wvsprintfW(r.arg(0) as usize as _, r.arg(1) as usize as _, r.args().add(2) as _) as u32 }) as Raw, 0),
        _ => return None,
    })
}

/// A dialog keeps three things in its window's own room, 4 bytes each here and 8 with us: what a message gives, its procedure, and something of the program's.
fn in_dialog(h: usize, i: i32) -> Option<i32> { if (0..12).contains(&i) && dialog::is(h) { Some(i / 4 * 8 + i % 4) } else { None } }
unsafe fn long(h: u32, i: i32, wide: bool) -> u32 {
    let h = h as usize;
    let get = |i| unsafe { if wide { misc::GetWindowLongPtrW(h, i) } else { misc::GetWindowLongPtrA(h, i) } };
    match in_dialog(h, i) { Some(8) => proc_out(get(8)), Some(i) => get(i) as u32, None if i == -4 => proc_out(get(-4)), None => get(i) as u32 }
}
unsafe fn set_long(h: u32, i: i32, v: u32, wide: bool) -> u32 {
    let h = h as usize;
    let set = |i, v| unsafe { if wide { misc::SetWindowLongPtrW(h, i, v) } else { misc::SetWindowLongPtrA(h, i, v) } };
    match in_dialog(h, i) {
        Some(8) => proc_out(set(8, proc_in(v))),
        Some(i) if i % 8 == 0 => set(i, longer(v)) as u32,
        None if i == -4 => proc_out(set(-4, proc_in(v))),
        // (its own room is counted in bytes: only these four)
        _ if i >= 0 => misc::SetWindowLongW(h, i, v as i32) as u32,
        _ => set(i, longer(v)) as u32,
    }
}
unsafe fn class_long(h: u32, i: i32, wide: bool) -> u32 { let v = if wide { misc::GetClassLongPtrW(h as usize, i) } else { misc::GetClassLongPtrA(h as usize, i) }; if i == -24 { proc_out(v) } else { v as u32 } }
unsafe fn set_class_long(h: u32, i: i32, v: u32, wide: bool) -> u32 {
    let n = if i == -24 { proc_in(v) } else { longer(v) };
    let was = if wide { misc::SetClassLongPtrW(h as usize, i, n) } else { misc::SetClassLongPtrA(h as usize, i, n) };
    if i == -24 { proc_out(was) } else { was as u32 }
}

/// What something of the program's or ours is (GetObject). Its size is said, so it's known which form is wanted.
unsafe fn object(h: usize, n: i32, to: *mut u8, wide: bool) -> i32 {
    let get = |n, to: *mut u8| unsafe { if wide { gdi::GetObjectW(h, n, to) } else { gdi::GetObjectA(h, n, to) } };
    // (a picture is 7, a brush 2: the others have no address in them)
    let shape: &Shape = match gdi::GetObjectType(h) { 7 => if n as usize >= DIBSECTION.short { &DIBSECTION } else { &BITMAP }, 2 => &LOGBRUSH, _ => return get(n, to) };
    let mut b = [0u64; 16];
    let got = get(shape.long as i32, b.as_mut_ptr() as *mut u8);
    if got <= 0 { return got }
    let shape = if got as usize >= shape.long { shape } else { &BITMAP };
    if to.is_null() { return shape.short as i32 }
    if (n as usize) < shape.short { return 0 }
    shape.shorten(b.as_ptr() as usize, to as usize);
    shape.short as i32
}
unsafe fn settings(k: u32, n: u32, p: *mut u8, f: u32, wide: bool) -> i32 {
    let go = |p: *mut u8| unsafe { if wide { misc::SystemParametersInfoW(k, n, p, f) } else { misc::SystemParametersInfoA(k, n, p, f) } };
    if k == 0x42 && !p.is_null() { let h = Held::long(p as usize, &HIGHCONTRASTW, 1); return go(h.at as _) }
    go(p)
}
unsafe fn wait(n: u32, h: *const u32, every: bool, ms: u32, f: u32, how: u32) -> u32 {
    let all: Vec<Handle> = (0..n as usize).map(|i| *h.add(i) as i32 as isize as usize).collect();
    if every { msg::MsgWaitForMultipleObjects(n, all.as_ptr(), 1, ms, f) } else { msg::MsgWaitForMultipleObjectsEx(n, all.as_ptr(), ms, f, how) }
}
unsafe fn timeout(wide: bool, h: u32, m: u32, a: u32, b: u32, f: u32, ms: u32, r: *mut u32) -> i32 {
    let (h, a) = (longer(h), longer(a));
    tell(&class_of(h), h, m, a, b, |b| unsafe { let mut v = 0; let ok = if wide { msg::SendMessageTimeoutW(h, m, a, b, f, ms, &mut v) } else { msg::SendMessageTimeoutA(h, m, a, b, f, ms, &mut v) }; if !r.is_null() { *r = v as u32; } ok })
}

mod own {
use super::*;
win! {
    fn CreateToolbarEx(p: u32, style: u32, id: u32, pictures: i32, inst: u32, bitmap: u32, all: u32, n: i32, cx: i32, cy: i32, px: i32, py: i32, size: u32) -> u32 {
        let k = (all != 0 && n > 0).then(|| unsafe { Held::long(all as usize, &TBBUTTON, n as usize) });
        user::toolbar::CreateToolbarEx(p as usize, style, id, pictures, longer(inst), longer(bitmap), k.as_ref().map_or(0, |k| k.at) as _, n, cx, cy, px, py, size) as u32
    }
    fn SendMessageW(h: u32, m: u32, a: u32, b: u32) -> i32 { to_window(true, h, m, a, b) }
    fn SendMessageA(h: u32, m: u32, a: u32, b: u32) -> i32 { to_window(false, h, m, a, b) }
    fn SendDlgItemMessageW(d: u32, id: i32, m: u32, a: u32, b: u32) -> i32 { to_window(true, dialog::GetDlgItem(d as usize, id) as u32, m, a, b) }
    fn SendDlgItemMessageA(d: u32, id: i32, m: u32, a: u32, b: u32) -> i32 { to_window(false, dialog::GetDlgItem(d as usize, id) as u32, m, a, b) }
    fn SendMessageTimeoutW(h: u32, m: u32, a: u32, b: u32, f: u32, ms: u32, r: *mut u32) -> i32 { timeout(true, h, m, a, b, f, ms, r) }
    fn SendMessageTimeoutA(h: u32, m: u32, a: u32, b: u32, f: u32, ms: u32, r: *mut u32) -> i32 { timeout(false, h, m, a, b, f, ms, r) }
    fn SendNotifyMessageW(h: u32, m: u32, a: u32, b: u32) -> i32 { let (h, a) = (longer(h), longer(a)); tell(&class_of(h), h, m, a, b, |b| unsafe { msg::SendNotifyMessageW(h, m, a, b) as isize }) }
    fn SendNotifyMessageA(h: u32, m: u32, a: u32, b: u32) -> i32 { SendNotifyMessageW(h, m, a, b) }
    fn CallWindowProcW(p: u32, h: u32, m: u32, a: u32, b: u32) -> i32 { to_proc(proc_in(p), h as usize, m, longer(a), b, true) }
    fn CallWindowProcA(p: u32, h: u32, m: u32, a: u32, b: u32) -> i32 { to_proc(proc_in(p), h as usize, m, longer(a), b, false) }
    fn DefWindowProcW(h: u32, m: u32, a: u32, b: u32) -> i32 { let (h, a) = (h as usize, longer(a)); tell("", h, m, a, b, |b| unsafe { msg::DefWindowProcW(h, m, a, b) }) }
    fn DefWindowProcA(h: u32, m: u32, a: u32, b: u32) -> i32 { let (h, a) = (h as usize, longer(a)); tell("", h, m, a, b, |b| unsafe { convert::DefWindowProcA(h, m, a, b) }) }
    fn DefDlgProcW(h: u32, m: u32, a: u32, b: u32) -> i32 { let (h, a) = (h as usize, longer(a)); tell("", h, m, a, b, |b| unsafe { dialog::DefDlgProcW(h, m, a, b) }) }
    fn DefDlgProcA(h: u32, m: u32, a: u32, b: u32) -> i32 { let (h, a) = (h as usize, longer(a)); tell("", h, m, a, b, |b| unsafe { convert::DefDlgProcA(h, m, a, b) }) }
    fn DefSubclassProc(h: u32, m: u32, a: u32, b: u32) -> i32 { let (h, a) = (h as usize, longer(a)); tell(&class_of(h), h, m, a, b, |b| unsafe { crate::shell::DefSubclassProc(h, m, a, b) }) }
    fn CallNextHookEx(h: u32, code: i32, a: u32, b: u32) -> i32 { let b = longer(b); let k = if b > 65535 { Held::known(false, b) } else { None }; msg::CallNextHookEx(h as usize, code, longer(a), k.as_ref().map_or(b, |k| k.at) as isize) as i32 }

    fn GetWindowLongW(h: u32, i: i32) -> u32 { long(h, i, true) }
    fn GetWindowLongA(h: u32, i: i32) -> u32 { long(h, i, false) }
    fn SetWindowLongW(h: u32, i: i32, v: u32) -> u32 { set_long(h, i, v, true) }
    fn SetWindowLongA(h: u32, i: i32, v: u32) -> u32 { set_long(h, i, v, false) }
    fn GetClassLongW(h: u32, i: i32) -> u32 { class_long(h, i, true) }
    fn GetClassLongA(h: u32, i: i32) -> u32 { class_long(h, i, false) }
    fn SetClassLongW(h: u32, i: i32, v: u32) -> u32 { set_class_long(h, i, v, true) }
    fn SetClassLongA(h: u32, i: i32, v: u32) -> u32 { set_class_long(h, i, v, false) }

    fn MsgWaitForMultipleObjects(n: u32, h: *const u32, every: i32, ms: u32, f: u32) -> u32 { wait(n, h, every != 0, ms, f, 0) }
    fn MsgWaitForMultipleObjectsEx(n: u32, h: *const u32, ms: u32, f: u32, how: u32) -> u32 { wait(n, h, how & 1 != 0, ms, f, how) }
    fn LoadStringW(m: usize, id: u32, to: *mut u16, n: i32) -> i32 { if n != 0 { return res::LoadStringW(m, id, to, n) } let mut p = 0usize; let k = res::LoadStringW(m, id, &raw mut p as _, 0); if k > 0 { *(to as *mut u32) = p as u32; } k }
    fn GetObjectW(h: usize, n: i32, to: *mut u8) -> i32 { object(h, n, to, true) }
    fn GetObjectA(h: usize, n: i32, to: *mut u8) -> i32 { object(h, n, to, false) }
    fn SystemParametersInfoW(k: u32, n: u32, p: *mut u8, f: u32) -> i32 { settings(k, n, p, f, true) }
    fn SystemParametersInfoA(k: u32, n: u32, p: *mut u8, f: u32) -> i32 { settings(k, n, p, f, false) }
}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_struct_goes_over_and_back() {
        let mut m = [0x10u32, 0x111, 7, u32::MAX, 5, 1, 2];
        let p = m.as_mut_ptr() as usize;
        unsafe {
            {
                let k = Held::long(p, &MSG, 1);
                let w = k.at as *mut usize;
                assert_eq!((*w, *w.add(1) as u32, *w.add(2), *w.add(3)), (0x10, 0x111, 7, usize::MAX));
                // (who asks for the same one gets the same, also the other way round)
                { let j = Held::long(p, &MSG, 1); assert_eq!(j.at, k.at); *(j.at as *mut usize).add(2) = 9; }
                assert_eq!(m[2], 9);
                assert_eq!(Held::short(k.at, &MSG, 1).at, p);
                *w.add(3) = 3;
            }
            assert_eq!(m, [0x10, 0x111, 9, 3, 5, 1, 2]);
            assert!(PAIRS.lock().unwrap().iter().all(|x| x.short != p));
        }
    }

    #[test]
    fn our_own_structs_are_as_microsoft_says() {
        for (shape, long) in [(&MSG, size_of::<msg::Msg>()), (&CREATESTRUCTW, size_of::<user::Cs>()), (&PAINTSTRUCT, size_of::<user::paint::Ps>()), (&DRAWITEMSTRUCT, size_of::<user::button::Draw>()), (&MEASUREITEMSTRUCT, size_of::<user::list::Measure>())] { assert_eq!(shape.long, long, "{}", shape.name); }
    }

    #[test]
    fn every_function_with_windows_has_a_way_or_is_said_to_have_none() {
        for t in TAKE { for n in t.0 { if user::sig(n).is_some() || gdi::sig(n).is_some() || crate::shell::sig(n).is_some() { assert!(matches!(way(n), Some(Way::Shaped { .. })), "{n}"); } } }
        for n in ["CreateWindowExW", "DialogBoxParamA", "SetWindowSubclass", "EnumFontFamiliesExW", "CreateDIBSection", "GetKeyboardLayoutList", "LoadImageA", "TrackPopupMenu", "GetWindowLongA", "MsgWaitForMultipleObjects", "WindowFromPoint", "AlphaBlend", "SetWindowPos"] { assert!(way(n).is_some(), "{n}"); }
        assert!(way("PolyTextOutW").is_none());
    }
}
