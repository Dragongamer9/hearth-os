//! The rest of user32: classes, asking windows about themselves, sizes and settings of the desktop, rectangles and letters.

use std::arch::global_asm;

use super::{convert, exists, look, msg, n::*, register, res, us, w, Class, Create, Named, DESKTOP};
use crate::{gdi::{self, region::{Point, Rect}}, win::*};

// ---- classes
/// WNDCLASS, and WNDCLASSEX, which has its size first and a small icon last. What's between is at the same places.
unsafe fn read_class(p: *const u8, ex: bool, wide_ones: bool) -> u16 {
    let d = |o: usize| *(p.add(o) as *const u32);
    let q = |o: usize| *(p.add(o) as *const usize);
    let name = if wide_ones { Named::w(q(64) as _) } else { Named::a(q(64) as _) };
    let name = match name { Named::Text(t) => t, Named::Id(a) => format!("#{a}"), Named::None => { set_error(err::PARAMETER); return 0 } };
    let menu = if wide_ones { Named::w(q(56) as _) } else { Named::a(q(56) as _) };
    let (proc, wide) = convert::real(q(8), wide_ones);
    register(Class { name, atom: 0, style: d(if ex { 4 } else { 0 }), proc, wide, more: vec![0; d(16) as usize & 0xffff], extra: d(20) as usize & 0xffff, inst: q(24), icon: q(32), small: if ex { q(72) } else { 0 }, cursor: q(40), brush: q(48), menu, ours: false })
}
unsafe fn write_class(inst: usize, name: Named, p: *mut u8, ex: bool, wide_ones: bool) -> i32 {
    let Some(c) = super::class_named(&name, inst) else { set_error(1411); return 0 };
    let d = |o: usize, v: u32| *(p.add(o) as *mut u32) = v;
    let q = |o: usize, v: usize| *(p.add(o) as *mut usize) = v;
    d(if ex { 4 } else { 0 }, c.style);
    q(8, as_given(c.proc, c.wide, wide_ones));
    d(16, c.more.len() as u32);
    d(20, c.extra as u32);
    for (o, v) in [(24, inst), (32, c.icon), (40, c.cursor), (48, c.brush)] { q(o, v); }
    q(56, match &c.menu { Named::Id(n) => *n as usize, Named::Text(t) => if wide_ones { keep_w(t) as usize } else { keep_a(t) as usize }, Named::None => 0 });
    q(64, if wide_ones { keep_w(&c.name) as usize } else { keep_a(&c.name) as usize });
    if ex { q(72, c.small); }
    c.atom as i32
}
/// A window procedure as the program may have it: one that's written for other letters, or that it couldn't reach, as a number for CallWindowProc.
fn as_given(p: usize, wide: bool, for_wide: bool) -> usize { if p != 0 && wide != for_wide || crate::old::on() && p >> 32 != 0 { convert::stand_in(p, wide) } else { p } }

// ---- what a window keeps
fn long(h: usize, i: i32, wide_ones: bool) -> usize {
    let r = w(h, |w| match i {
        -4 => Ok(as_given(w.proc, w.wide, wide_ones)),
        -6 => Ok(w.inst), -8 => Ok(if w.child() { w.parent } else { w.owner }), -12 => Ok(if w.child() { w.id } else { 0 }), -16 => Ok(w.style as i32 as isize as usize), -20 => Ok(w.ex as i32 as isize as usize), -21 => Ok(w.user),
        i if i >= 0 && i as usize + 8 <= w.extra.len() => Ok(usize::from_le_bytes(w.extra[i as usize..i as usize + 8].try_into().unwrap_or_default())),
        _ => Err(1413),
    });
    match r { Some(Ok(v)) => v, Some(Err(e)) => { set_error(e); 0 } None => { set_error(1400); 0 } }
}
/// `four`: only four bytes of it, as the function without Ptr does.
unsafe fn set_long(h: usize, i: i32, v: usize, four: bool, wide_ones: bool) -> usize {
    let was = long(h, i, wide_ones);
    if !exists(h) { return 0 }
    set_error(0);
    if i == -16 || i == -20 {
        let (old, new) = (was as u32, v as u32);
        let mut s = [old, new];
        msg::send(h, WM_STYLECHANGING, i as isize as usize, s.as_mut_ptr() as isize);
        // (being visible is only changed by showing it)
        w(h, |w| if i == -16 { w.style = s[1] & !WS_VISIBLE | w.style & WS_VISIBLE; } else { w.ex = s[1]; });
        msg::send(h, WM_STYLECHANGED, i as isize as usize, s.as_ptr() as isize);
        if i == -16 && old & WS_VISIBLE == 0 && new & WS_VISIBLE != 0 { super::show(h, 8); } else if i == -16 && old & WS_VISIBLE != 0 && new & WS_VISIBLE == 0 { super::show(h, 0); }
        return was
    }
    w(h, |w| match i {
        -4 => { let (p, k) = convert::real(v, wide_ones); w.proc = p; w.wide = k; }
        -6 => w.inst = v,
        -8 => if w.child() { w.parent = v } else { w.owner = v },
        -12 => w.id = v,
        -21 => w.user = v,
        i if i >= 0 => { let n = if four { 4 } else { 8 }; if let Some(b) = w.extra.get_mut(i as usize..i as usize + n) { b.copy_from_slice(&v.to_le_bytes()[..n]); } }
        _ => {}
    });
    if four && i >= 0 { was as u32 as usize } else { was }
}
fn class_long(h: usize, i: i32, wide_ones: bool) -> usize { w(h, |w| { let c = &w.class; match i { -8 => match &c.menu { Named::Id(n) => *n as usize, _ => 0 }, -10 => c.brush, -12 => c.cursor, -14 => c.icon, -16 => c.inst, -18 => c.extra, -20 => c.more.len(), -24 => as_given(c.proc, c.wide, wide_ones), -26 => c.style as usize, -32 => c.atom as usize, -34 => c.small, i if i >= 0 && i as usize + 8 <= c.more.len() => usize::from_le_bytes(c.more[i as usize..i as usize + 8].try_into().unwrap_or_default()), _ => 0 } }).unwrap_or(0) }
fn set_class_long(h: usize, i: i32, v: usize, wide_ones: bool) -> usize {
    let was = class_long(h, i, wide_ones);
    let Some(mut c) = w(h, |w| (*w.class).clone()) else { set_error(1400); return 0 };
    let old = w(h, |w| w.class.clone());
    match i { -10 => c.brush = v, -12 => c.cursor = v, -14 => c.icon = v, -26 => c.style = v as u32, -34 => c.small = v, -24 => { let (p, k) = convert::real(v, wide_ones); (c.proc, c.wide) = (p, k); } i if i >= 0 => if let Some(b) = c.more.get_mut(i as usize..i as usize + 8) { b.copy_from_slice(&v.to_le_bytes()); }, _ => return 0 }
    // (every window of that class has the change)
    let new = std::sync::Arc::new(c);
    if let Some(old) = old { us(|u| { for w in u.wins.values_mut() { if std::sync::Arc::ptr_eq(&w.class, &old) { w.class = new.clone(); } } for c in &mut u.classes { if std::sync::Arc::ptr_eq(c, &old) { *c = new.clone(); } } }); }
    if matches!(i, -14 | -34) { res::icon_changed(h); }
    was
}

fn find_window(parent: usize, after: usize, class: &Named, text: Option<String>) -> usize {
    us(|u| {
        let list = if parent == 0 || parent == DESKTOP { u.tops.clone() } else { u.wins.get(&parent).map(|w| w.kids.clone()).unwrap_or_default() };
        let from = if after == 0 { 0 } else { list.iter().position(|h| *h == after).map_or(list.len(), |i| i + 1) };
        list[from..].iter().copied().find(|h| { let w = &u.wins[h]; (match class { Named::None => true, Named::Id(a) => w.class.atom == *a, Named::Text(t) => w.class.name.eq_ignore_ascii_case(t) }) && text.as_ref().is_none_or(|t| String::from_utf16_lossy(&w.text) == *t) }).unwrap_or(0)
    })
}
unsafe fn each(list: Vec<usize>, f: usize, with: isize) -> i32 { let f: extern "win64" fn(usize, isize) -> i32 = std::mem::transmute(f); for h in list { if exists(h) && f(h, with) == 0 { return 0 } } 1 }
fn relative(h: usize) -> Point { if h == 0 || h == DESKTOP { Point::default() } else { super::origin(h) } }

// ---- the desktop
fn metric(i: i32) -> i32 {
    let (s, (cx, cy), wa) = (look::scaled, look::screen(), look::work());
    match i {
        0 | 78 => cx, 1 | 79 => cy, 2 | 3 | 20 | 21 | 9 | 10 => super::bar_size(), 4 => look::title(), 15 => look::menu_bar(), 5 | 6 => 1, 7 | 8 | 32 | 33 | 92 => 0, 11 | 12 => s(32), 13 | 14 => s(32), 16 => wa.w(), 17 => wa.h() - look::title(), 19 => 1, 23 => 0,
        28 | 34 => s(120), 29 | 35 => look::title(), 30 | 31 => s(38), 36 | 37 | 68 | 69 => s(4), 38 | 39 => s(75), 42 => 0, 43 => 5, 45 | 46 => s(2), 47 => s(160), 48 => s(28), 49 | 50 => s(16), 51 => s(28), 52 | 53 => s(28), 54 | 55 => s(28), 57 => s(160), 58 => s(28), 59 => cx, 60 => cy, 61 => wa.w(), 62 => wa.h(),
        71 | 72 => s(16), 73 => 0, 75 | 91 => 1, 80 | 81 => 1, _ => 0,
    }
}
fn letters(size: i32) -> gdi::text::Asked { gdi::text::Asked { height: -look::scaled(size), weight: 400, charset: 1, family: 0x22, name: "Segoe UI".into(), ..Default::default() } }
unsafe fn settings(k: u32, n: u32, p: *mut u8, wide_ones: bool) -> i32 {
    let four = |v: u32| { if !p.is_null() { *(p as *mut u32) = v; } 1 };
    match k {
        0x29 => {
            // NONCLIENTMETRICS: sizes, and the font of each part after its sizes
            let (f, s) = (|n| gdi::font_bytes(&letters(n), wide_ones), look::scaled);
            let mut v: Vec<u8> = Vec::new();
            let mut add = |x: &[i32]| for i in x { v.extend(i.to_le_bytes()); };
            add(&[if wide_ones { 504 } else { 344 }, 1, super::bar_size(), super::bar_size(), s(38), look::title()]);
            v.extend(f(12));
            v.extend([s(28), s(28)].iter().flat_map(|i| i.to_le_bytes()));
            v.extend(f(12));
            v.extend([s(28), look::menu_bar()].iter().flat_map(|i| i.to_le_bytes()));
            for _ in 0..3 { v.extend(f(12)); }
            v.extend([0; 4]);
            let size = *(p as *const u32);
            let m = v.len().min((size.max(n.min(size))) as usize);
            std::ptr::copy_nonoverlapping(v.as_ptr().add(4), p.add(4), m.saturating_sub(4));
            1
        }
        0x1f => { let v = gdi::font_bytes(&letters(12), wide_ones); std::ptr::copy_nonoverlapping(v.as_ptr(), p, v.len()); 1 }
        0x30 => { *(p as *mut Rect) = look::work(); 1 }
        0x42 => { *(p as *mut u32).add(1) = 0; *(p.add(8) as *mut usize) = 0; 1 }
        0x68 | 0x6c => four(3), 0x26 | 0x4a | 0x1042 | 0x1002 => four(1), 0x200a => four(1), 0x200c => four(1400), 0x66 => four(400), 0x62 | 0x64 => four(4), 0x6a => four(250), 0x16 => four(1), 0x0a => four(31), 0x2006 => four(look::scaled(1) as u32),
        0x0e | 0x10 | 0x1b | 0x46 | 0x53 | 0x54 | 0x72 | 0x1004 | 0x1006 | 0x1008 | 0x100a | 0x100e | 0x1012 | 0x1014 | 0x1016 | 0x1018 | 0x101a | 0x1022 | 0x1024 | 0x103e | 0x2000 => four(0),
        3 => { for i in 0..3 { *(p as *mut i32).add(i) = [6, 10, 1][i]; } 1 }
        _ => { set_error(err::PARAMETER); 0 }
    }
}
const MONITOR: usize = 0x1_0001;
unsafe fn monitor(p: *mut u8, wide_ones: bool) -> i32 {
    let size = *(p as *const u32);
    let (cx, cy) = look::screen();
    *(p.add(4) as *mut Rect) = Rect::size(cx, cy);
    *(p.add(20) as *mut Rect) = look::work();
    *(p.add(36) as *mut u32) = 1;
    if size >= 72 { let n = "\\\\.\\DISPLAY1"; if wide_ones { convert::put_most(&crate::win::w(n), p.add(40) as *mut u16, 32, true); } else { convert::put_most(n.as_bytes(), p.add(40), 32, true); } }
    1
}
/// DEVMODE: how big the screen is and how often it's drawn.
unsafe fn mode(p: *mut u8, k: u32, wide_ones: bool) -> i32 {
    if k != 0 && k < 0xffff_fffe { return 0 }
    let (cx, cy) = look::screen();
    let o = if wide_ones { 64 } else { 32 };
    let d = |at: usize, v: u32| *(p.add(at) as *mut u32) = v;
    d(o + 8, 0x5c_0020);
    let t = if wide_ones { 168 } else { 104 };
    d(t, 32); d(t + 4, cx as u32); d(t + 8, cy as u32); d(t + 12, 0); d(t + 16, 60);
    1
}
/// A key's name, as menus say it.
pub fn key_name(vk: u32) -> String {
    match vk { VK_BACK => "Backspace", VK_TAB => "Tab", VK_RETURN => "Enter", VK_SHIFT => "Shift", VK_CONTROL => "Ctrl", VK_MENU => "Alt", 19 => "Pause", VK_CAPITAL => "Caps Lock", VK_ESCAPE => "Esc", VK_SPACE => "Space", VK_PRIOR => "Page Up", VK_NEXT => "Page Down", VK_END => "End", VK_HOME => "Home", VK_LEFT => "Left", VK_UP => "Up", VK_RIGHT => "Right", VK_DOWN => "Down", 0x2c => "Prnt Scrn", VK_INSERT => "Insert", VK_DELETE => "Delete", 0x5b => "Left Windows", 0x5c => "Right Windows", 0x5d => "Application", 0x6a => "Num *", 0x6b => "Num +", 0x6d => "Num -", 0x6e => "Num .", 0x6f => "Num /", 0x90 => "Num Lock", 0x91 => "Scroll Lock",
        0x60..=0x69 => return format!("Num {}", vk - 0x60), 0x70..=0x87 => return format!("F{}", vk - 0x6f), 0x30..=0x39 | 0x41..=0x5a => return (vk as u8 as char).to_string(), _ => return super::desk::LETTERS.lock().unwrap().iter().find(|l| !l.2 && unsafe { super::input::MapVirtualKeyW(vk, 2) } == l.0.to_ascii_uppercase() as u32).map(|l| l.0.to_string()).unwrap_or_default() }.into()
}

// ---- wsprintf: any number of arguments, so where they are is all ours need
macro_rules! many { ($($name:literal => $f:ident),*) => {
    $( global_asm!(concat!(".globl bh_", $name, "\nbh_", $name, ":"), "mov [rsp+8], rcx", "mov [rsp+16], rdx", "mov [rsp+24], r8", "mov [rsp+32], r9", "lea rcx, [rsp+8]", "sub rsp, 40", "call {f}", "add rsp, 40", "ret", f = sym $f); )*
    fn printed(n: &str) -> Option<usize> { $( if n == $name { extern "C" { #[link_name = concat!("bh_", $name)] fn it(); } return Some(it as *const () as usize) } )* None }
} }
unsafe extern "win64" fn v_w(a: *const u64) -> i32 { wvsprintfW(*a as _, *a.add(1) as _, a.add(2)) }
unsafe extern "win64" fn v_a(a: *const u64) -> i32 { wvsprintfA(*a as _, *a.add(1) as _, a.add(2)) }
many! { "wsprintfW" => v_w, "wsprintfA" => v_a }
/// Every function here by name, also the two above.
pub fn lookup(n: &str) -> Option<usize> { table::find(n).or_else(|| printed(n)) }

fn cased(t: &str, up: bool) -> String { t.chars().map(|c| { let mut x = if up { c.to_uppercase().collect::<Vec<_>>() } else { c.to_lowercase().collect() }; if x.len() == 1 { x.remove(0) } else { c } }).collect() }
unsafe fn case_w(p: *mut u16, n: Option<usize>, up: bool) -> usize {
    if (p as usize) < 65536 { return cased(&String::from_utf16_lossy(&[p as usize as u16]), up).encode_utf16().next().unwrap_or(0) as usize }
    let n = n.unwrap_or_else(|| wide(p).encode_utf16().count());
    for i in 0..n { let c = *p.add(i); if let Some(d) = char::from_u32(c as u32) { *p.add(i) = cased(&d.to_string(), up).encode_utf16().next().unwrap_or(c); } }
    n
}
unsafe fn case_a(p: *mut u8, n: Option<usize>, up: bool) -> usize {
    if (p as usize) < 65536 { let c = p as usize as u8; return if up { c.to_ascii_uppercase() } else { c.to_ascii_lowercase() } as usize }
    let n = n.unwrap_or_else(|| libc::strlen(p as _));
    for i in 0..n { let c = *p.add(i); *p.add(i) = if up { c.to_ascii_uppercase() } else { c.to_ascii_lowercase() }; }
    n
}
/// What's wanted of each window in the same move (BeginDeferWindowPos).
type Moves = Vec<(usize, usize, i32, i32, i32, i32, u32)>;
static MOVES: super::Lock<Vec<(usize, Moves)>> = super::Lock::new(Vec::new());
unsafe fn adjust(r: *mut Rect, style: u32, menu: bool, ex: u32) -> i32 { let f = super::frame(if style & (WS_CHILD | WS_POPUP) == 0 { style | WS_CAPTION } else { style }, ex, menu); let r = &mut *r; *r = Rect::new(r.l - f.l, r.t - f.t, r.r + f.r, r.b + f.b); 1 }
unsafe fn make(ex: u32, class: Named, text: Vec<u16>, style: u32, p: [i32; 4], parent: usize, menu: usize, inst: usize, with: usize) -> usize {
    let parent = if parent == usize::MAX - 2 { 0 } else { parent };
    super::create(Create { ex, class, text, style, x: p[0], y: p[1], w: p[2], h: p[3], parent, menu, inst, with })
}

mod table {
use super::*;
win! {
    fn RegisterClassW(p: *const u8) -> u16 { read_class(p, false, true) }
    fn RegisterClassA(p: *const u8) -> u16 { read_class(p, false, false) }
    fn RegisterClassExW(p: *const u8) -> u16 { read_class(p, true, true) }
    fn RegisterClassExA(p: *const u8) -> u16 { read_class(p, true, false) }
    fn UnregisterClassW(n: *const u16, m: usize) -> i32 { let n = Named::w(n); us(|u| { let k = u.classes.len(); u.classes.retain(|c| c.ours || c.inst != m && m != 0 || !match &n { Named::Id(a) => c.atom == *a, Named::Text(t) => c.name.eq_ignore_ascii_case(t), _ => false }); (u.classes.len() != k) as i32 }) }
    fn UnregisterClassA(n: *const u8, m: usize) -> i32 { let n = Named::a(n); match n { Named::Text(t) => { let t = convert::w0(&t); UnregisterClassW(t.as_ptr(), m) } Named::Id(a) => UnregisterClassW(a as usize as _, m), _ => 0 } }
    fn GetClassInfoW(m: usize, n: *const u16, p: *mut u8) -> i32 { write_class(m, Named::w(n), p, false, true) }
    fn GetClassInfoA(m: usize, n: *const u8, p: *mut u8) -> i32 { write_class(m, Named::a(n), p, false, false) }
    fn GetClassInfoExW(m: usize, n: *const u16, p: *mut u8) -> i32 { write_class(m, Named::w(n), p, true, true) }
    fn GetClassInfoExA(m: usize, n: *const u8, p: *mut u8) -> i32 { write_class(m, Named::a(n), p, true, false) }
    fn GetClassNameW(h: usize, to: *mut u16, n: i32) -> i32 { match w(h, |w| w.class.name.clone()) { Some(t) => convert::put_most(&crate::win::w(&t), to, n.max(0) as usize, true) as i32, None => { set_error(1400); 0 } } }
    fn GetClassNameA(h: usize, to: *mut u8, n: i32) -> i32 { match w(h, |w| w.class.name.clone()) { Some(t) => convert::put_most(t.as_bytes(), to, n.max(0) as usize, true) as i32, None => { set_error(1400); 0 } } }
    fn RealGetWindowClassW(h: usize, to: *mut u16, n: u32) -> u32 { GetClassNameW(h, to, n as i32) as u32 }
    fn GetClassLongPtrW(h: usize, i: i32) -> usize { class_long(h, i, true) }
    fn GetClassLongPtrA(h: usize, i: i32) -> usize { class_long(h, i, false) }
    fn GetClassLongW(h: usize, i: i32) -> u32 { class_long(h, i, true) as u32 }
    fn GetClassLongA(h: usize, i: i32) -> u32 { class_long(h, i, false) as u32 }
    fn SetClassLongPtrW(h: usize, i: i32, v: usize) -> usize { set_class_long(h, i, v, true) }
    fn SetClassLongPtrA(h: usize, i: i32, v: usize) -> usize { set_class_long(h, i, v, false) }
    fn SetClassLongW(h: usize, i: i32, v: u32) -> u32 { set_class_long(h, i, v as usize, true) as u32 }
    fn SetClassLongA(h: usize, i: i32, v: u32) -> u32 { set_class_long(h, i, v as usize, false) as u32 }

    fn CreateWindowExW(ex: u32, class: *const u16, text: *const u16, style: u32, x: i32, y: i32, cx: i32, cy: i32, p: usize, menu: usize, inst: usize, with: usize) -> usize { let t = if text as usize > 65535 { if *text == 0xffff { vec![0xffff, *text.add(1)] } else { crate::win::w(&wide(text)) } } else { Vec::new() }; make(ex, Named::w(class), t, style, [x, y, cx, cy], p, menu, inst, with) }
    fn CreateWindowExA(ex: u32, class: *const u8, text: *const u8, style: u32, x: i32, y: i32, cx: i32, cy: i32, p: usize, menu: usize, inst: usize, with: usize) -> usize { let t = if text as usize > 65535 { crate::win::w(&narrow(text)) } else { Vec::new() }; make(ex, Named::a(class), t, style, [x, y, cx, cy], p, menu, inst, with) }
    fn DestroyWindow(h: usize) -> i32 { crate::user::destroy(h, true) as i32 }
    fn ShowWindow(h: usize, how: i32) -> i32 { crate::user::show(h, how) as i32 }
    fn ShowWindowAsync(h: usize, how: i32) -> i32 { crate::user::show(h, how) as i32 }
    fn ShowOwnedPopups(h: usize, on: i32) -> i32 { let all: Vec<usize> = us(|u| u.wins.iter().filter(|x| x.1.owner == h).map(|x| *x.0).collect()); for o in all { crate::user::show(o, if on != 0 { 8 } else { 0 }); } 1 }
    fn AnimateWindow(h: usize, ms: u32, f: u32) -> i32 { crate::user::show(h, if f & 0x10000 != 0 { 0 } else { 5 }); 1 }
    fn CloseWindow(h: usize) -> i32 { crate::user::show(h, 6); 1 }
    fn OpenIcon(h: usize) -> i32 { crate::user::show(h, 9); 1 }
    fn IsWindow(h: usize) -> i32 { (h == DESKTOP || exists(h)) as i32 }
    fn IsWindowVisible(h: usize) -> i32 { crate::user::seen(h) as i32 }
    fn IsWindowUnicode(h: usize) -> i32 { w(h, |w| w.wide as i32).unwrap_or(0) }
    fn IsIconic(h: usize) -> i32 { w(h, |w| w.is(WS_MINIMIZE) as i32).unwrap_or(0) }
    fn IsZoomed(h: usize) -> i32 { w(h, |w| w.is(WS_MAXIMIZE) as i32).unwrap_or(0) }
    fn IsHungAppWindow(h: usize) -> i32 { 0 }
    fn IsChild(p: usize, h: usize) -> i32 { us(|u| { let mut x = h; while let Some(w) = u.wins.get(&x) { if !w.child() { return 0 } x = w.parent; if x == p { return 1 } } 0 }) }
    fn GetParent(h: usize) -> usize { w(h, |w| if w.child() { w.parent } else if w.style & WS_POPUP != 0 { w.owner } else { 0 }).unwrap_or(0) }
    fn GetAncestor(h: usize, k: u32) -> usize { match k { 1 => w(h, |w| if w.child() { w.parent } else { DESKTOP }).unwrap_or(0), 2 => crate::user::top_of(h), _ => { let mut t = crate::user::top_of(h); while let Some(o) = w(t, |w| w.owner).filter(|o| *o != 0) { t = o; } t } } }
    fn SetParent(h: usize, p: usize) -> usize {
        let Some((was, r)) = w(h, |w| (w.parent, w.rect)) else { set_error(1400); return 0 };
        if p != 0 && !exists(p) { set_error(1400); return 0 }
        let shown = w(h, |w| w.is(WS_VISIBLE)).unwrap_or(false);
        if shown { crate::user::show(h, 0); }
        us(|u| {
            u.tops.retain(|x| *x != h);
            if let Some(o) = u.wins.get_mut(&was) { o.kids.retain(|x| *x != h); }
            // (without a parent it's a window of the desktop's, whatever its style says)
            if p == 0 { u.tops.insert(0, h); } else if let Some(n) = u.wins.get_mut(&p) { n.kids.insert(0, h); }
            if let Some(w) = u.wins.get_mut(&h) { w.parent = p; if p != 0 { w.top = None; w.style = w.style & !WS_POPUP | WS_CHILD; w.owner = 0; } else if w.child() { w.style &= !WS_CHILD; w.style |= WS_POPUP; w.top = Some(crate::user::desk::Top::new(h, w.thread, r.w(), r.h())); } }
        });
        crate::user::measure(h);
        if shown { crate::user::show(h, 8); }
        if was == 0 { DESKTOP } else { was }
    }
    fn GetWindow(h: usize, k: u32) -> usize {
        us(|u| {
            let Some(w) = u.wins.get(&h) else { return 0 };
            if k == 4 { return w.owner }
            if k == 5 { return w.kids.first().copied().unwrap_or(0) }
            let list = if w.child() { u.wins.get(&w.parent).map(|p| &p.kids) } else { Some(&u.tops) };
            let Some(list) = list else { return 0 };
            let i = list.iter().position(|x| *x == h).unwrap_or(0);
            match k { 0 => list.first().copied(), 1 => list.last().copied(), 2 => list.get(i + 1).copied(), 3 => i.checked_sub(1).map(|i| list[i]), 6 => list.iter().copied().find(|x| u.wins[x].owner == h && u.wins[x].is(WS_VISIBLE)), _ => None }.unwrap_or(0)
        })
    }
    fn GetTopWindow(h: usize) -> usize { us(|u| if h == 0 || h == DESKTOP { u.tops.first().copied() } else { u.wins.get(&h).and_then(|w| w.kids.first().copied()) }.unwrap_or(0)) }
    fn GetLastActivePopup(h: usize) -> usize { us(|u| u.tops.iter().copied().find(|t| *t == h || u.wins[t].owner == h && u.wins[t].is(WS_VISIBLE)).unwrap_or(h)) }
    fn GetDesktopWindow() -> usize { DESKTOP }
    fn GetShellWindow() -> usize { 0 }
    fn FindWindowW(c: *const u16, t: *const u16) -> usize { find_window(0, 0, &Named::w(c), (!t.is_null()).then(|| wide(t))) }
    fn FindWindowA(c: *const u8, t: *const u8) -> usize { find_window(0, 0, &Named::a(c), (!t.is_null()).then(|| narrow(t))) }
    fn FindWindowExW(p: usize, a: usize, c: *const u16, t: *const u16) -> usize { find_window(p, a, &Named::w(c), (!t.is_null()).then(|| wide(t))) }
    fn FindWindowExA(p: usize, a: usize, c: *const u8, t: *const u8) -> usize { find_window(p, a, &Named::a(c), (!t.is_null()).then(|| narrow(t))) }
    fn EnumWindows(f: Back, with: isize) -> i32 { each(us(|u| u.tops.clone()), f, with) }
    fn EnumThreadWindows(t: u32, f: Back, with: isize) -> i32 { each(us(|u| u.tops.iter().copied().filter(|h| u.wins[h].thread == t).collect()), f, with) }
    fn EnumChildWindows(h: usize, f: Back, with: isize) -> i32 { let mut v = us(|u| { fn go(u: &crate::user::User, h: usize, out: &mut Vec<usize>) { if let Some(w) = u.wins.get(&h) { for k in &w.kids { out.push(*k); go(u, *k, out); } } } let mut v = Vec::new(); go(u, h, &mut v); v }); if h == 0 || h == DESKTOP { v = us(|u| u.tops.clone()); } each(v, f, with); 1 }
    fn GetWindowThreadProcessId(h: usize, p: *mut u32) -> u32 { let Some(t) = w(h, |w| w.thread) else { set_error(1400); return 0 }; if !p.is_null() { *p = std::process::id(); } t }
    fn GetWindowRect(h: usize, r: *mut Rect) -> i32 { if h == DESKTOP { let s = look::screen(); *r = Rect::size(s.0, s.1); return 1 } if !exists(h) { set_error(1400); return 0 } *r = crate::user::rect_of(h); 1 }
    fn GetClientRect(h: usize, r: *mut Rect) -> i32 { if h != DESKTOP && !exists(h) { set_error(1400); return 0 } *r = crate::user::size_of(h, false); 1 }
    fn ClientToScreen(h: usize, p: *mut Point) -> i32 { let o = relative(h); (*p).x += o.x; (*p).y += o.y; 1 }
    fn ScreenToClient(h: usize, p: *mut Point) -> i32 { let o = relative(h); (*p).x -= o.x; (*p).y -= o.y; 1 }
    fn LogicalToPhysicalPoint(h: usize, p: *mut Point) -> i32 { 1 }
    fn MapWindowPoints(a: usize, b: usize, p: *mut Point, n: u32) -> i32 { let (o, q) = (relative(a), relative(b)); let (x, y) = (o.x - q.x, o.y - q.y); for i in 0..n as usize { (*p.add(i)).x += x; (*p.add(i)).y += y; } crate::user::pack(x, y) as i32 }
    fn MoveWindow(h: usize, x: i32, y: i32, cx: i32, cy: i32, paint: i32) -> i32 { crate::user::place(h, 0, x, y, cx, cy, SWP_NOZORDER | SWP_NOACTIVATE) as i32 }
    fn SetWindowPos(h: usize, after: usize, x: i32, y: i32, cx: i32, cy: i32, f: u32) -> i32 { crate::user::place(h, after, x, y, cx, cy, f) as i32 }
    fn BringWindowToTop(h: usize) -> i32 { crate::user::place(h, 0, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE) as i32 }
    fn BeginDeferWindowPos(n: i32) -> usize { let mut m = MOVES.lock(); let id = m.last().map_or(0x0320_0000, |x| x.0) + 4; m.push((id, Vec::new())); id }
    fn DeferWindowPos(d: usize, h: usize, after: usize, x: i32, y: i32, cx: i32, cy: i32, f: u32) -> usize { if let Some(m) = MOVES.lock().iter_mut().find(|m| m.0 == d) { m.1.push((h, after, x, y, cx, cy, f)); return d } 0 }
    fn EndDeferWindowPos(d: usize) -> i32 { let v = { let mut m = MOVES.lock(); let Some(i) = m.iter().position(|m| m.0 == d) else { return 0 }; m.remove(i).1 }; for m in v { crate::user::place(m.0, m.1, m.2, m.3, m.4, m.5, m.6); } 1 }
    fn GetWindowPlacement(h: usize, p: *mut u32) -> i32 { let Some((n, big, small, seen)) = w(h, |w| (w.normal, w.is(WS_MAXIMIZE), w.is(WS_MINIMIZE), w.is(WS_VISIBLE))) else { set_error(1400); return 0 }; *p.add(1) = if big { 2 } else { 0 }; *p.add(2) = if small { 2 } else if big { 3 } else if seen { 1 } else { 0 }; for i in 3..7 { *p.add(i) = u32::MAX; } *(p.add(7) as *mut Rect) = n; 1 }
    fn SetWindowPlacement(h: usize, p: *const u32) -> i32 { let (show, r) = (*p.add(2), *(p.add(7) as *const Rect)); if !exists(h) { set_error(1400); return 0 } if show != 3 || !w(h, |w| w.is(WS_MAXIMIZE)).unwrap_or(false) { crate::user::place(h, 0, r.l, r.t, r.w(), r.h(), SWP_NOZORDER | SWP_NOACTIVATE); } w(h, |w| w.normal = r); crate::user::show(h, show as i32); 1 }
    fn AdjustWindowRect(r: *mut Rect, s: u32, m: i32) -> i32 { adjust(r, s, m != 0, 0) }
    fn AdjustWindowRectEx(r: *mut Rect, s: u32, m: i32, ex: u32) -> i32 { adjust(r, s, m != 0, ex) }
    fn AdjustWindowRectExForDpi(r: *mut Rect, s: u32, m: i32, ex: u32, dpi: u32) -> i32 { adjust(r, s, m != 0, ex) }
    fn GetWindowInfo(h: usize, p: *mut u32) -> i32 { let Some((r, i, s, x, c)) = w(h, |w| (w.rect, w.inner, w.style, w.ex, w.class.atom)) else { return 0 }; let r = if s & WS_CHILD != 0 { crate::user::rect_of(h) } else { r }; *(p.add(1) as *mut Rect) = r; *(p.add(5) as *mut Rect) = i.moved(r.l, r.t); *p.add(9) = s; *p.add(10) = x; *p.add(11) = (us(|u| u.active) == h) as u32; *p.add(12) = 0; *p.add(13) = 0; *p.add(14) = c as u32 | 0x0a00_0000; 1 }
    fn GetTitleBarInfo(h: usize, p: *mut u32) -> i32 { let Some((r, c)) = w(h, |w| (w.rect, w.cap)) else { return 0 }; *(p.add(1) as *mut Rect) = Rect::new(r.l, r.t, r.r, r.t + c); for i in 5..11 { *p.add(i) = 0; } 1 }

    fn GetWindowLongPtrW(h: usize, i: i32) -> usize { long(h, i, true) }
    fn GetWindowLongPtrA(h: usize, i: i32) -> usize { long(h, i, false) }
    fn GetWindowLongW(h: usize, i: i32) -> i32 { long(h, i, true) as i32 }
    fn GetWindowLongA(h: usize, i: i32) -> i32 { long(h, i, false) as i32 }
    fn SetWindowLongPtrW(h: usize, i: i32, v: usize) -> usize { set_long(h, i, v, false, true) }
    fn SetWindowLongPtrA(h: usize, i: i32, v: usize) -> usize { set_long(h, i, v, false, false) }
    fn SetWindowLongW(h: usize, i: i32, v: i32) -> i32 { set_long(h, i, v as isize as usize, true, true) as i32 }
    fn SetWindowLongA(h: usize, i: i32, v: i32) -> i32 { set_long(h, i, v as isize as usize, true, false) as i32 }
    fn GetWindowWord(h: usize, i: i32) -> u16 { long(h, i, true) as u16 }
    fn GetWindowContextHelpId(h: usize) -> u32 { w(h, |w| w.help).unwrap_or(0) }
    fn SetWindowContextHelpId(h: usize, v: u32) -> i32 { w(h, |w| w.help = v).is_some() as i32 }
    fn SetPropW(h: usize, n: *const u16, v: usize) -> i32 { prop(h, &Named::w(n), Some(v)) as i32 }
    fn SetPropA(h: usize, n: *const u8, v: usize) -> i32 { prop(h, &Named::a(n), Some(v)) as i32 }
    fn GetPropW(h: usize, n: *const u16) -> usize { prop(h, &Named::w(n), None) }
    fn GetPropA(h: usize, n: *const u8) -> usize { prop(h, &Named::a(n), None) }
    fn RemovePropW(h: usize, n: *const u16) -> usize { unprop(h, &Named::w(n)) }
    fn RemovePropA(h: usize, n: *const u8) -> usize { unprop(h, &Named::a(n)) }
    fn SetWindowRgn(h: usize, r: usize, draw: i32) -> i32 { let r = if r == 0 { None } else { gdi::region_of(r) }; w(h, |w| w.shape = r); crate::user::paint::spoil(h, None, true); 1 }
    fn GetWindowRgn(h: usize, r: usize) -> i32 { match w(h, |w| w.shape.clone()).flatten() { Some(s) => gdi::set_region(r, s), None => 0 } }
    fn GetWindowRgnBox(h: usize, r: *mut Rect) -> i32 { match w(h, |w| w.shape.clone()).flatten() { Some(s) => { *r = gdi::region::around(&s); 2 } None => 0 } }
    fn SetLayeredWindowAttributes(h: usize, c: u32, a: u8, f: u32) -> i32 { 1 }
    fn GetLayeredWindowAttributes(h: usize, c: *mut u32, a: *mut u8, f: *mut u32) -> i32 { 0 }
    fn FlashWindow(h: usize, on: i32) -> i32 { (us(|u| u.active) == h) as i32 }
    fn FlashWindowEx(p: *const usize) -> i32 { (us(|u| u.active) == *p.add(1)) as i32 }
    fn SetWindowDisplayAffinity(h: usize, a: u32) -> i32 { (a == 0) as i32 }
    fn ChangeWindowMessageFilterEx(h: usize, m: u32, a: u32, p: usize) -> i32 { 1 }
    fn ChangeWindowMessageFilter(m: u32, f: u32) -> i32 { 1 }
    fn RegisterTouchWindow(h: usize, f: u32) -> i32 { 0 }
    fn DisableProcessWindowsGhosting() {}
    fn RegisterWindowMessageW(n: *const u16) -> u32 { named_message(&wide(n)) }
    fn RegisterWindowMessageA(n: *const u8) -> u32 { named_message(&narrow(n)) }
    fn RegisterHotKey(h: usize, id: i32, m: u32, k: u32) -> i32 { set_error(1409); 0 }
    fn UnregisterHotKey(h: usize, id: i32) -> i32 { set_error(1419); 0 }
    fn MessageBeep(k: u32) -> i32 { crate::user::desk::tell(crate::user::desk::Do::Beep); 1 }
    fn GetProcessDefaultLayout(p: *mut u32) -> i32 { *p = 0; 1 }
    fn GetGUIThreadInfo(t: u32, p: *mut u8) -> i32 { let (f, a, c) = us(|u| (u.focus, u.active, u.capture)); *(p.add(4) as *mut u32) = 0; for (i, v) in [a, f, c, 0, 0, 0].into_iter().enumerate() { *(p.add(8 + i * 8) as *mut usize) = v; } *(p.add(56) as *mut Rect) = Rect::default(); 1 }
    fn GetProcessWindowStation() -> usize { 0x1_0002 }
    fn GetThreadDesktop(t: u32) -> usize { 0x1_0003 }
    fn OpenInputDesktop(f: u32, i: i32, a: u32) -> usize { 0x1_0003 }
    fn CloseDesktop(h: usize) -> i32 { 1 }
    fn GetUserObjectInformationW(h: usize, k: i32, p: *mut u8, n: u32, need: *mut u32) -> i32 { if k == 1 { if n >= 12 { *(p as *mut u32) = 0; *(p as *mut u32).add(1) = 0; *(p as *mut u32).add(2) = 1; } if !need.is_null() { *need = 12; } return (n >= 12) as i32 } let t: Vec<u16> = convert::w0(if h == 0x1_0002 { "WinSta0" } else { "Default" }); let b = t.len() as u32 * 2; if !need.is_null() { *need = b; } if n < b { set_error(err::ROOM); return 0 } std::ptr::copy_nonoverlapping(t.as_ptr(), p as *mut u16, t.len()); 1 }

    fn GetSystemMetrics(i: i32) -> i32 { metric(i) }
    fn GetSystemMetricsForDpi(i: i32, dpi: u32) -> i32 { metric(i) * dpi as i32 / look::dpi() }
    fn SystemParametersInfoW(k: u32, n: u32, p: *mut u8, f: u32) -> i32 { settings(k, n, p, true) }
    fn SystemParametersInfoA(k: u32, n: u32, p: *mut u8, f: u32) -> i32 { settings(k, n, p, false) }
    fn SystemParametersInfoForDpi(k: u32, n: u32, p: *mut u8, f: u32, dpi: u32) -> i32 { settings(k, n, p, true) }
    fn GetSysColor(i: i32) -> u32 { look::sys(i) }
    fn MonitorFromWindow(h: usize, f: u32) -> usize { MONITOR }
    fn MonitorFromPoint(p: u64, f: u32) -> usize { let (cx, cy) = look::screen(); if f == 0 && !Rect::size(cx, cy).has(p as i32, (p >> 32) as i32) { 0 } else { MONITOR } }
    fn MonitorFromRect(r: *const Rect, f: u32) -> usize { let (cx, cy) = look::screen(); if f == 0 && (*r).and(&Rect::size(cx, cy)).empty() { 0 } else { MONITOR } }
    fn GetMonitorInfoW(m: usize, p: *mut u8) -> i32 { if m != MONITOR { set_error(1461); return 0 } monitor(p, true) }
    fn GetMonitorInfoA(m: usize, p: *mut u8) -> i32 { if m != MONITOR { set_error(1461); return 0 } monitor(p, false) }
    fn EnumDisplayMonitors(d: usize, clip: *const Rect, f: Back, with: isize) -> i32 { let (cx, cy) = look::screen(); let r = Rect::size(cx, cy); let f: extern "win64" fn(usize, usize, *const Rect, isize) -> i32 = std::mem::transmute(f); f(MONITOR, d, &r, with); 1 }
    fn EnumDisplaySettingsW(n: *const u16, k: u32, p: *mut u8) -> i32 { mode(p, k, true) }
    fn EnumDisplaySettingsA(n: *const u8, k: u32, p: *mut u8) -> i32 { mode(p, k, false) }
    fn EnumDisplaySettingsExW(n: *const u16, k: u32, p: *mut u8, f: u32) -> i32 { mode(p, k, true) }
    fn EnumDisplayDevicesW(n: *const u16, k: u32, p: *mut u8, f: u32) -> i32 { if k != 0 || !n.is_null() { return 0 } convert::put_most(&crate::win::w("\\\\.\\DISPLAY1"), p.add(4) as *mut u16, 32, true); convert::put_most(&crate::win::w("Screen"), p.add(68) as *mut u16, 128, true); *(p.add(324) as *mut u32) = 5; *(p.add(328) as *mut u16) = 0; *(p.add(584) as *mut u16) = 0; 1 }

    fn SetProcessDPIAware() -> i32 { look::set_aware(1); 1 }
    fn IsProcessDPIAware() -> i32 { (look::aware() > 0) as i32 }
    fn SetProcessDpiAwarenessContext(c: isize) -> i32 { look::set_aware(match c { -4 | -3 => 2, -2 => 1, _ => 0 }); 1 }
    fn SetThreadDpiAwarenessContext(c: isize) -> isize { [-1, -2, -4][look::aware() as usize] }
    fn GetThreadDpiAwarenessContext() -> isize { [-1, -2, -4][look::aware() as usize] }
    fn GetWindowDpiAwarenessContext(h: usize) -> isize { [-1, -2, -4][look::aware() as usize] }
    fn GetAwarenessFromDpiAwarenessContext(c: isize) -> i32 { match c { -3 | -4 => 2, -2 => 1, -1 | -5 => 0, _ => -1 } }
    fn AreDpiAwarenessContextsEqual(a: isize, b: isize) -> i32 { (a == b) as i32 }
    fn IsValidDpiAwarenessContext(c: isize) -> i32 { (-5..=-1).contains(&c) as i32 }
    fn EnableNonClientDpiScaling(h: usize) -> i32 { 1 }
    fn GetDpiForWindow(h: usize) -> u32 { look::dpi() as u32 }
    fn GetDpiForSystem() -> u32 { look::dpi() as u32 }
    fn SetProcessDpiAwareness(k: i32) -> i32 { look::set_aware(k.clamp(0, 2) as u32); 0 }
    fn GetProcessDpiAwareness(p: usize, k: *mut i32) -> i32 { *k = look::aware() as i32; 0 }
    fn GetDpiForMonitor(m: usize, k: i32, x: *mut u32, y: *mut u32) -> i32 { *x = look::dpi() as u32; *y = *x; 0 }

    fn SetRect(r: *mut Rect, a: i32, b: i32, c: i32, d: i32) -> i32 { *r = Rect::new(a, b, c, d); 1 }
    fn SetRectEmpty(r: *mut Rect) -> i32 { *r = Rect::default(); 1 }
    fn CopyRect(to: *mut Rect, r: *const Rect) -> i32 { *to = *r; 1 }
    fn InflateRect(r: *mut Rect, x: i32, y: i32) -> i32 { *r = (*r).inner(-x, -y); 1 }
    fn OffsetRect(r: *mut Rect, x: i32, y: i32) -> i32 { *r = (*r).moved(x, y); 1 }
    fn IntersectRect(to: *mut Rect, a: *const Rect, b: *const Rect) -> i32 { let r = (*a).and(&*b); *to = r; !r.empty() as i32 }
    fn UnionRect(to: *mut Rect, a: *const Rect, b: *const Rect) -> i32 { let r = (*a).or(&*b); *to = if r.empty() { Rect::default() } else { r }; !r.empty() as i32 }
    fn SubtractRect(to: *mut Rect, a: *const Rect, b: *const Rect) -> i32 { let v = gdi::region::minus_one(&[*a], &*b); let r = if v.len() == 1 { v[0] } else if v.is_empty() { Rect::default() } else { *a }; *to = r; !r.empty() as i32 }
    fn PtInRect(r: *const Rect, p: u64) -> i32 { (*r).has(p as i32, (p >> 32) as i32) as i32 }
    fn IsRectEmpty(r: *const Rect) -> i32 { (*r).empty() as i32 }
    fn EqualRect(a: *const Rect, b: *const Rect) -> i32 { (*a == *b) as i32 }

    fn CharUpperW(p: *mut u16) -> *mut u16 { if (p as usize) < 65536 { case_w(p, None, true) as _ } else { case_w(p, None, true); p } }
    fn CharLowerW(p: *mut u16) -> *mut u16 { if (p as usize) < 65536 { case_w(p, None, false) as _ } else { case_w(p, None, false); p } }
    fn CharUpperA(p: *mut u8) -> *mut u8 { if (p as usize) < 65536 { case_a(p, None, true) as _ } else { case_a(p, None, true); p } }
    fn CharLowerA(p: *mut u8) -> *mut u8 { if (p as usize) < 65536 { case_a(p, None, false) as _ } else { case_a(p, None, false); p } }
    fn CharUpperBuffW(p: *mut u16, n: u32) -> u32 { case_w(p, Some(n as usize), true) as u32 }
    fn CharLowerBuffW(p: *mut u16, n: u32) -> u32 { case_w(p, Some(n as usize), false) as u32 }
    fn CharUpperBuffA(p: *mut u8, n: u32) -> u32 { case_a(p, Some(n as usize), true) as u32 }
    fn CharLowerBuffA(p: *mut u8, n: u32) -> u32 { case_a(p, Some(n as usize), false) as u32 }
    fn CharNextW(p: *const u16) -> *const u16 { if *p == 0 { p } else { p.add(1) } }
    fn CharPrevW(s: *const u16, p: *const u16) -> *const u16 { if p <= s { s } else { p.sub(1) } }
    fn CharNextA(p: *const u8) -> *const u8 { if *p == 0 { return p } let mut q = p.add(1); while *q & 0xc0 == 0x80 { q = q.add(1); } q }
    fn CharPrevA(s: *const u8, p: *const u8) -> *const u8 { if p <= s { return s } let mut q = p.sub(1); while q > s && *q & 0xc0 == 0x80 { q = q.sub(1); } q }
    fn IsCharAlphaW(c: u16) -> i32 { char::from_u32(c as u32).is_some_and(char::is_alphabetic) as i32 }
    fn IsCharAlphaA(c: u8) -> i32 { c.is_ascii_alphabetic() as i32 }
    fn IsCharAlphaNumericW(c: u16) -> i32 { char::from_u32(c as u32).is_some_and(char::is_alphanumeric) as i32 }
    fn IsCharAlphaNumericA(c: u8) -> i32 { c.is_ascii_alphanumeric() as i32 }
    fn IsCharUpperW(c: u16) -> i32 { char::from_u32(c as u32).is_some_and(char::is_uppercase) as i32 }
    fn IsCharUpperA(c: u8) -> i32 { c.is_ascii_uppercase() as i32 }
    fn IsCharLowerW(c: u16) -> i32 { char::from_u32(c as u32).is_some_and(char::is_lowercase) as i32 }
    fn IsCharLowerA(c: u8) -> i32 { c.is_ascii_lowercase() as i32 }
    fn _ismbblead(c: u32) -> i32 { 0 }
    fn CharToOemA(a: *const u8, b: *mut u8) -> i32 { std::ptr::copy(a, b, libc::strlen(a as _) + 1); 1 }
    fn OemToCharA(a: *const u8, b: *mut u8) -> i32 { std::ptr::copy(a, b, libc::strlen(a as _) + 1); 1 }
    fn CharToOemBuffA(a: *const u8, b: *mut u8, n: u32) -> i32 { std::ptr::copy(a, b, n as usize); 1 }
    fn OemToCharBuffA(a: *const u8, b: *mut u8, n: u32) -> i32 { std::ptr::copy(a, b, n as usize); 1 }
    fn OemToCharBuffW(a: *const u8, b: *mut u16, n: u32) -> i32 { for i in 0..n as usize { *b.add(i) = *a.add(i) as u16; } 1 }
    fn CharToOemW(a: *const u16, b: *mut u8) -> i32 { let t = wide(a); put(t.as_bytes(), b, usize::MAX >> 1); 1 }
    fn wvsprintfW(to: *mut u16, f: *const u16, a: *const u64) -> i32 { let v = crate::win::w(&String::from_utf8_lossy(&crate::fmt::format(&crate::win::w(&wide(f)), a, true))); convert::put_most(&v, to, 1025, true) as i32 }
    fn wvsprintfA(to: *mut u8, f: *const u8, a: *const u64) -> i32 { let v = crate::fmt::format(&crate::win::w(&narrow(f)), a, false); convert::put_most(&v, to, 1025, true) as i32 }

    // ---- the looks of Windows (uxtheme, dwmapi): programs are told there are none to take, and use the standard parts, which have the desktop's
    fn IsThemeActive() -> i32 { 0 }
    fn IsAppThemed() -> i32 { 0 }
    fn IsThemeBackgroundPartiallyTransparent(t: usize, p: i32, s: i32) -> i32 { 0 }
    fn OpenThemeData(h: usize, n: *const u16) -> usize { 0 }
    fn OpenThemeDataForDpi(h: usize, n: *const u16, dpi: u32) -> usize { 0 }
    fn CloseThemeData(t: usize) -> i32 { 0 }
    fn GetWindowTheme(h: usize) -> usize { 0 }
    fn SetWindowTheme(h: usize, a: *const u16, b: *const u16) -> i32 { 0 }
    fn SetThemeAppProperties(f: u32) {}
    fn GetThemeAppProperties() -> u32 { 0 }
    fn EnableThemeDialogTexture(h: usize, f: u32) -> i32 { 0 }
    fn DrawThemeParentBackground(h: usize, d: usize, r: *const Rect) -> i32 { let p = w(h, |w| w.parent).unwrap_or(0); let mut q = crate::user::size_of(h, false); if !r.is_null() { q = *r; } let b = msg::send(p, WM_CTLCOLORSTATIC, d, h as isize) as usize; gdi::FillRect(d, &q, b); 0 }
    fn BufferedPaintInit() -> i32 { 0 }
    fn BufferedPaintUnInit() -> i32 { 0 }
    fn DwmIsCompositionEnabled(p: *mut i32) -> i32 { *p = 1; 0 }
    fn DwmSetWindowAttribute(h: usize, k: u32, p: usize, n: u32) -> i32 { 0 }
    fn DwmGetWindowAttribute(h: usize, k: u32, p: *mut u8, n: u32) -> i32 { match k { 9 if n >= 16 => { *(p as *mut Rect) = crate::user::rect_of(h); 0 } 14 if n >= 4 => { *(p as *mut u32) = 0; 0 } _ => 0x8007_0057u32 as i32 } }
    fn DwmExtendFrameIntoClientArea(h: usize, m: usize) -> i32 { 0 }
    fn DwmEnableBlurBehindWindow(h: usize, p: usize) -> i32 { 0 }
    fn DwmDefWindowProc(h: usize, m: u32, a: usize, b: isize, r: *mut isize) -> i32 { 0 }
    fn DwmFlush() -> i32 { 0 }
    // ---- writing that needs more than a key for a letter (imm32): the desktop does it, and what comes is whole letters
    fn ImmGetContext(h: usize) -> usize { 0 }
    fn ImmReleaseContext(h: usize, c: usize) -> i32 { 1 }
    fn ImmAssociateContext(h: usize, c: usize) -> usize { 0 }
    fn ImmAssociateContextEx(h: usize, c: usize, f: u32) -> i32 { 1 }
    fn ImmGetDefaultIMEWnd(h: usize) -> usize { 0 }
    fn ImmGetOpenStatus(c: usize) -> i32 { 0 }
    fn ImmSetOpenStatus(c: usize, on: i32) -> i32 { 0 }
    fn ImmIsIME(l: usize) -> i32 { 0 }
    fn ImmGetConversionStatus(c: usize, a: *mut u32, b: *mut u32) -> i32 { 0 }
    fn ImmGetCompositionStringW(c: usize, k: u32, p: usize, n: u32) -> i32 { 0 }
    fn ImmGetCompositionStringA(c: usize, k: u32, p: usize, n: u32) -> i32 { 0 }
    fn ImmSetCompositionFontW(c: usize, f: usize) -> i32 { 0 }
    fn ImmSetCompositionFontA(c: usize, f: usize) -> i32 { 0 }
    fn ImmSetCompositionWindow(c: usize, f: usize) -> i32 { 0 }
    fn ImmSetCandidateWindow(c: usize, f: usize) -> i32 { 0 }
    fn ImmNotifyIME(c: usize, a: u32, b: u32, d: u32) -> i32 { 0 }
    fn ImmGetVirtualKey(h: usize) -> u32 { 0xe5 }
    fn ImmDisableIME(t: u32) -> i32 { 1 }
}
}
pub use table::*;
fn by_name(n: &Named) -> String { match n { Named::Text(t) => t.to_lowercase(), Named::Id(i) => format!("#{i}"), Named::None => String::new() } }
fn prop(h: usize, n: &Named, v: Option<usize>) -> usize { let n = by_name(n); w(h, |w| match v { Some(v) => { w.props.retain(|p| p.0 != n); w.props.push((n, v)); 1 } None => w.props.iter().find(|p| p.0 == n).map_or(0, |p| p.1) }).unwrap_or(0) }
fn unprop(h: usize, n: &Named) -> usize { let v = prop(h, n, None); let n = by_name(n); w(h, |w| w.props.retain(|p| p.0 != n)); v }
fn named_message(n: &str) -> u32 { us(|u| { let i = u.atoms.iter().position(|a| a.eq_ignore_ascii_case(n)).unwrap_or_else(|| { u.atoms.push(n.into()); u.atoms.len() - 1 }); 0xc000 + i as u32 }) }
