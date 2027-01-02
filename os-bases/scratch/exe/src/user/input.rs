//! Mouse and keys, which window gets them, and which one is in front.

use std::collections::HashMap;

use super::{desk, exists, look, me, menu, misc, msg::{self, Raw}, n::*, pack, paint, res, top_of, us, w, Lock};
use crate::{gdi::region::Point, path, win::*};

struct Mouse { at: Point, keys: [u8; 256], last: (usize, u32, u32, Point), over: usize, watch: Option<(usize, u32, u32, u32)>, cursor: usize, hidden: i32, /// the program said which one at least once
    chosen: bool, alone: u32, cues: bool, text: Option<HashMap<u32, String>> }
static M: Lock<Mouse> = Lock::new(Mouse { at: Point { x: 0, y: 0 }, keys: [0; 256], last: (0, 0, 0, Point { x: 0, y: 0 }), over: 0, watch: None, cursor: 0, hidden: 0, chosen: false, alone: 0, cues: false, text: None });

pub fn cursor() -> Point { M.lock().at }
/// Puts it somewhere, as far as the program knows. Gives where it was.
pub fn place(p: Point) -> Point { std::mem::replace(&mut M.lock().at, p) }
/// The program doesn't show it: counted away, or chosen to be none.
pub fn hidden() -> bool { let m = M.lock(); m.hidden < 0 || (m.chosen && m.cursor == 0) }
/// The one there should be now, or none because somebody else has it.
pub fn show_cursor(off: bool) { let (n, c) = { let m = M.lock(); (m.hidden, m.cursor) }; desk::tell(desk::Do::Cursor(if off || n < 0 { desk::Cursor::None } else { res::cursor_for(c) })); }
pub fn cues() -> bool { M.lock().cues }
pub fn show_cues(on: bool) { let was = std::mem::replace(&mut M.lock().cues, on); if was != on { let t = us(|u| u.active); if t != 0 { paint::spoil(t, None, false); w(t, |w| w.frame = true); } } }
/// The mouse's buttons are let go of without a word: the desktop had them while something was dragged.
pub fn let_go() { let mut m = M.lock(); for k in [1, 2] { m.keys[k] &= 1; } }
pub fn held(k: u32) -> bool { M.lock().keys[k as usize & 255] & 0x80 != 0 }
/// What was typed with the key a message is about.
pub fn text_of(b: isize) -> String { M.lock().text.get_or_insert_with(HashMap::new).get(&((b as u32) >> 16 & 0x1ff)).cloned().unwrap_or_default() }
/// Alt (or F10) pressed and let go with nothing in between opens the menu.
pub fn alone(k: u32) { if matches!(k, VK_MENU | VK_F10) { let mut m = M.lock(); m.alone = k; } }
pub fn was_alone(k: u32) -> bool { std::mem::take(&mut M.lock().alone) == k }

fn buttons() -> usize { let m = M.lock(); [(1, 1), (2, 2), (4, 16), (5, 32), (6, 64), (16, 4), (17, 8)].iter().filter(|x| m.keys[x.0] & 0x80 != 0).map(|x| x.1).sum() }

/// Every window under a point, the front one first and the ones around it after.
fn under(h: usize, p: Point, out: &mut Vec<usize>) {
    us(|u| {
        fn go(u: &super::User, h: usize, p: Point, out: &mut Vec<usize>) {
            let Some(w) = u.wins.get(&h) else { return };
            let r = u.rect_of(h);
            if w.style & WS_VISIBLE == 0 || !r.has(p.x, p.y) || (w.child() && w.style & WS_DISABLED != 0) { return }
            if w.inner.moved(r.l, r.t).has(p.x, p.y) { for k in &w.kids { go(u, *k, p, out); } }
            out.push(h);
        }
        go(u, h, p, out)
    })
}
pub unsafe fn window_at(top: usize, p: Point) -> (usize, i32) {
    let mut all = Vec::new();
    under(top, p, &mut all);
    for h in all { if w(h, |w| w.thread).unwrap_or(0) != me() { return (h, HTCLIENT) } let c = msg::send(h, WM_NCHITTEST, 0, pack(p.x, p.y)) as i32; if c != HTTRANSPARENT { return (h, c) } }
    (top, HTNOWHERE)
}
fn top_at(p: Point) -> usize { us(|u| u.tops.iter().copied().filter(|t| { let w = &u.wins[t]; w.style & WS_VISIBLE != 0 && w.rect.has(p.x, p.y) }).min_by_key(|t| !u.wins[t].popup as u32)).unwrap_or(0) }

unsafe fn mouse(top: usize, m: u32, more: usize) {
    let (p, t) = (cursor(), msg::now());
    if menu::on() { msg::made(menu::MENU, m, buttons() | more << 16, pack(p.x, p.y)); return }
    let grab = us(|u| u.capture);
    let (h, hit) = if grab != 0 { (grab, HTCLIENT) } else { window_at(top, p) };
    if hit == HTNOWHERE && grab == 0 { return }
    let moving = m == WM_MOUSEMOVE;
    let press = matches!(m, WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_XBUTTONDOWN);
    let off = w(top_of(h), |w| w.style & WS_DISABLED != 0).unwrap_or(false);
    if off {
        // (its dialog has to be answered first)
        if press { let d = us(|u| u.tops.iter().copied().find(|d| u.wins[d].owner == top_of(h) && u.wins[d].open && u.wins[d].style & WS_DISABLED == 0)); if let Some(d) = d { activate(d, true); } }
        return
    }
    if press && grab == 0 {
        let top = top_of(h);
        let way = msg::send(h, WM_MOUSEACTIVATE, top, (hit & 0xffff) as isize | (m as isize) << 16);
        if way != 3 && way != 4 && !w(top, |w| w.popup).unwrap_or(true) { activate(top, true); }
        if way == 2 || way == 4 || !exists(h) { return }
    }
    if grab == 0 {
        msg::send(h, WM_SETCURSOR, h, (hit & 0xffff) as isize | (m as isize) << 16);
        let was = std::mem::replace(&mut M.lock().over, h);
        if was != h { leave(was, h); }
    }
    let mut m = m;
    if press {
        let (was, near) = { let x = M.lock(); (x.last, (x.last.3.x - p.x).abs() <= 4 && (x.last.3.y - p.y).abs() <= 4) };
        let twice = was.0 == h && was.1 == m && t.wrapping_sub(was.2) <= 500 && near && (hit != HTCLIENT || w(h, |w| w.class.style & CS_DBLCLKS != 0).unwrap_or(false));
        M.lock().last = if twice { (0, 0, 0, p) } else { (h, m, t, p) };
        if twice { m += 2; }
    }
    if let Some(x) = &mut M.lock().watch { if moving { x.3 = t; } }
    if hit == HTCLIENT { let o = super::origin(h); msg::made(h, m, buttons() | more << 16, pack(p.x - o.x, p.y - o.y)); }
    else { msg::made(h, m - WM_MOUSEMOVE + WM_NCMOUSEMOVE, hit as usize, pack(p.x, p.y)); }
}
fn leave(was: usize, now: usize) {
    let _ = now;
    let w = { let mut m = M.lock(); match m.watch { Some(w) if w.0 == was => { m.watch = None; Some(w) } _ => None } };
    if let Some(w) = w { if w.1 & 2 != 0 { msg::made(was, WM_MOUSELEAVE, 0, 0); } }
}
/// TrackMouseEvent's "still there after a while".
pub fn hovering() -> bool {
    let t = msg::now();
    let h = { let mut m = M.lock(); match m.watch { Some((h, f, ms, since)) if f & 1 != 0 && t.wrapping_sub(since) >= ms => { m.watch = (f & 2 != 0).then_some((h, 2, 0, t)); h } _ => return false } };
    let (o, p) = (super::origin(h), cursor());
    msg::made(h, WM_MOUSEHOVER, buttons(), pack(p.x - o.x, p.y - o.y));
    true
}
pub fn hover_in() -> u32 { match M.lock().watch { Some((_, f, ms, since)) if f & 1 != 0 => ms.saturating_sub(msg::now().wrapping_sub(since)).max(1), _ => u32::MAX } }

/// A key's number the old way (and whether it's one that was added later), and Windows' name for it where the letter on it doesn't say.
pub fn key(code: u32, base: u32, num: bool) -> (u32, bool, u32) {
    const EXTRA: &[(u32, u32, u32)] = &[(96, 0x1c, 13), (97, 0x1d, 17), (98, 0x35, 0x6f), (99, 0x37, 0x2c), (100, 0x38, 18), (102, 0x47, 36), (103, 0x48, 38), (104, 0x49, 33), (105, 0x4b, 37), (106, 0x4d, 39), (107, 0x4f, 35), (108, 0x50, 40), (109, 0x51, 34), (110, 0x52, 45), (111, 0x53, 46), (113, 0x20, 0xad), (114, 0x2e, 0xae), (115, 0x30, 0xaf), (125, 0x5b, 0x5b), (126, 0x5c, 0x5c), (127, 0x5d, 0x5d), (163, 0x19, 0xb0), (164, 0x22, 0xb3), (165, 0x10, 0xb1)];
    if let Some(x) = EXTRA.iter().find(|x| x.0 == code) { return (x.1, true, x.2) }
    if code == 119 { return (0x45, false, 19) }
    let vk = match code {
        1 => 27, 2..=10 => 0x31 + code - 2, 11 => 0x30, 12 => 0xbd, 13 => 0xbb, 14 => 8, 15 => 9, 26 => 0xdb, 27 => 0xdd, 28 => 13, 29 => 17, 39 => 0xba, 40 => 0xde, 41 => 0xc0, 42 | 54 => 16, 43 => 0xdc, 51 => 0xbc, 52 => 0xbe, 53 => 0xbf, 55 => 0x6a, 56 => 18, 57 => 32, 58 => 20, 59..=68 => 0x70 + code - 59, 69 => 0x90, 70 => 0x91, 74 => 0x6d, 78 => 0x6b, 86 => 0xe2, 87 => 0x7a, 88 => 0x7b, 183..=194 => 0x7c + code - 183,
        71..=83 => { let i = (code - 71) as usize; let digits = [0x67, 0x68, 0x69, 0, 0x64, 0x65, 0x66, 0, 0x61, 0x62, 0x63, 0x60, 0x6e]; let others = [36, 38, 33, 0, 37, 12, 39, 0, 35, 40, 34, 45, 46]; if num { digits[i] } else { others[i] } }
        16..=25 | 30..=38 | 44..=50 => if (0x61..=0x7a).contains(&base) { base - 32 } else { b"QWERTYUIOP\0\0\0\0ASDFGHJKL\0\0\0\0\0ZXCVBNM"[code as usize - 16] as u32 },
        _ => 0,
    };
    // (on another layout a letter is where it's drawn)
    let vk = if (0x61..=0x7a).contains(&base) { base - 32 } else { vk };
    (if code <= 88 { code } else { 0 }, false, vk)
}

/// Makes messages out of what the desktop said. `h`: the desktop's window it said it about.
pub unsafe fn turn(h: usize, r: Raw) {
    if !exists(h) { return }
    match r {
        Raw::Move(x, y) => {
            let Some((l, t)) = w(h, |w| (w.rect.l, w.rect.t + w.cap)) else { return };
            let p = Point { x: l + x, y: t + y };
            let new = { let mut m = M.lock(); let over = m.over; std::mem::replace(&mut m.at, p) != p || over == 0 };
            if new { if !super::raw::only(super::raw::MOUSE) { mouse(h, WM_MOUSEMOVE, 0); } super::common::mouse_moved(false); }
        }
        Raw::By(x, y) => {
            let c = cursor();
            place(super::hold::within(h, Point { x: c.x.saturating_add(x), y: c.y.saturating_add(y) }));
            if !super::raw::only(super::raw::MOUSE) { mouse(h, WM_MOUSEMOVE, 0); }
            super::common::mouse_moved(false);
        }
        Raw::Left => { let was = std::mem::take(&mut M.lock().over); leave(was, 0); if menu::on() { msg::made(menu::MENU, WM_MOUSELEAVE, 0, 0); } }
        Raw::Button(b, down) => {
            let (vk, m, more) = match b { 0x110 => (1, WM_LBUTTONDOWN, 0), 0x111 => (2, WM_RBUTTONDOWN, 0), 0x112 => (4, WM_MBUTTONDOWN, 0), 0x113 => (5, WM_XBUTTONDOWN, 1), 0x114 => (6, WM_XBUTTONDOWN, 2), _ => return };
            { let mut k = M.lock(); k.keys[vk] = if down { 0x80 | (k.keys[vk] & 1 ^ 1) } else { k.keys[vk] & 1 }; k.alone = 0; }
            if down { super::common::mouse_moved(true); }
            if !super::raw::only(super::raw::MOUSE) { mouse(h, if down { m } else { m + 1 }, more); }
        }
        Raw::Wheel(by, across) => {
            if super::raw::only(super::raw::MOUSE) { return }
            let p = cursor();
            if menu::on() { msg::made(menu::MENU, WM_MOUSEWHEEL, (by as u32 as usize & 0xffff) << 16, pack(p.x, p.y)); return }
            // (to what's under the mouse, as Windows does it now)
            let (t, _) = window_at(h, p);
            if !w(top_of(t), |w| w.style & WS_DISABLED != 0).unwrap_or(true) { msg::made(t, if across { WM_MOUSEHWHEEL } else { WM_MOUSEWHEEL }, buttons() | (by as u32 as usize & 0xffff) << 16, pack(p.x, p.y)); }
        }
        Raw::Key { code, down, again, base, text, caps, num } => {
            let (scan, more, vk) = key(code, base, num);
            let was;
            {
                let mut m = M.lock();
                was = m.keys[vk as usize] & 0x80 != 0;
                let set = |m: &mut Mouse, k: u32| { let k = k as usize; m.keys[k] = if down { 0x80 | if was { m.keys[k] & 1 } else { m.keys[k] & 1 ^ 1 } } else { m.keys[k] & 1 }; };
                set(&mut m, vk);
                match code { 42 => set(&mut m, 0xa0), 54 => set(&mut m, 0xa1), 29 => set(&mut m, 0xa2), 97 => set(&mut m, 0xa3), 56 => set(&mut m, 0xa4), 100 => set(&mut m, 0xa5), _ => {} }
                m.keys[20] = m.keys[20] & 0x80 | caps as u8;
                m.keys[144] = m.keys[144] & 0x80 | num as u8;
                let ctrl = m.keys[17] & 0x80 != 0;
                // (Windows says nothing for Delete, and for Ctrl with most signs)
                let text = match vk { VK_DELETE => String::new(), VK_BACK => if ctrl { "\x7f".into() } else { "\x08".into() }, VK_RETURN => if ctrl { "\n".into() } else { "\r".into() }, VK_TAB if !ctrl => "\t".into(), VK_ESCAPE => "\x1b".into(), _ if ctrl && text.chars().all(|c| !c.is_control() || c == '\0') && m.keys[18] & 0x80 == 0 && code != 57 => String::new(), _ => text };
                m.text.get_or_insert_with(HashMap::new).insert(scan | (more as u32) << 8, text);
                if vk != m.alone { m.alone = 0; }
            }
            let (alt, ctrl) = (held(VK_MENU) || (vk == VK_MENU && !down), held(VK_CONTROL));
            let (focus, active) = us(|u| (u.focus, u.active));
            let sys = (alt && !ctrl) || vk == VK_F10 || focus == 0;
            let b = 1 | (scan as isize) << 16 | (more as isize) << 24 | ((alt && (sys || ctrl)) as isize) << 29 | (if down { again || was } else { true } as isize) << 30 | (!down as isize) << 31;
            let to = if menu::on() { menu::MENU } else if focus != 0 { focus } else { active };
            if to == 0 || (super::raw::only(super::raw::KEYS) && !menu::on()) { return }
            let m = match (sys, down) { (false, true) => WM_KEYDOWN, (false, false) => WM_KEYUP, (true, true) => WM_SYSKEYDOWN, (true, false) => WM_SYSKEYUP };
            if vk == VK_MENU && down && !again { show_cues(true); }
            msg::made(to, m, vk as usize, b);
        }
        Raw::Active(on) => {
            KEYS.store(if on { h } else { 0 }, std::sync::atomic::Ordering::SeqCst);
            if on {
                // (a dialog that waits for an answer keeps the keys)
                let to = if w(h, |w| w.style & WS_DISABLED != 0).unwrap_or(false) { us(|u| u.tops.iter().copied().find(|d| u.wins[d].owner == h && u.wins[d].open && u.wins[d].style & WS_DISABLED == 0)).unwrap_or(h) } else { h };
                activate(to, false);
                let back = std::mem::take(&mut *BACK.lock());
                if back.0 == h && to == h { give_back(h, back.1); }
                super::hold::settle();
            } else {
                for k in M.lock().keys.iter_mut().enumerate().filter(|k| k.0 > 6) { *k.1 &= 1; }
                show_cues(false);
                if us(|u| u.active) == h { if menu::on() { msg::made(menu::MENU, WM_CANCELMODE, 0, 0); } inactive(h, 0); msg::send(h, WM_ACTIVATEAPP, 0, 0); }
                super::hold::lost();
            }
        }
        Raw::Sized { w, h: t, serial, states } => { super::sized(h, w, t, serial, states); super::hold::settle(); }
        Raw::Placed(x, y) => { let Some((l, t)) = us(|u| { let p = &u.wins[&h]; let on = if p.owner != 0 { p.owner } else { u.active }; u.wins.get(&on).map(|q| (q.rect.l + x, q.rect.t + q.cap + y)) }) else { return }; w(h, |w| w.rect = w.rect.moved(l - w.rect.l, t - w.rect.t)); }
        Raw::Gone => { if menu::on() { msg::made(menu::MENU, WM_CANCELMODE, 0, 0); } else { super::show(h, 0); } }
        Raw::Scale(s) => {
            let was = look::scale120();
            if look::aware() != 2 || s == was { return }
            look::set_scale(s);
            if let Some(t) = w(h, |w| w.top.clone()).flatten() { t.scale.store(s, std::sync::atomic::Ordering::Relaxed); }
            let r = w(h, |w| w.rect).unwrap_or_default();
            let k = |v: i32| (v as i64 * s as i64 / was as i64) as i32;
            let n = crate::gdi::region::Rect::new(r.l, r.t, r.l + k(r.w()), r.t + k(r.h()));
            let d = look::dpi() as usize;
            msg::send(h, WM_DPICHANGED, d | d << 16, &n as *const _ as isize);
            paint::spoil(h, None, true);
        }
        Raw::Close => { if w(h, |w| w.style & WS_DISABLED == 0 && w.class.style & CS_NOCLOSE == 0).unwrap_or(false) { msg::post(h, WM_SYSCOMMAND, 0xf060, 0); } }
        Raw::Files(p, files) => {
            let Some((l, t)) = w(h, |w| (w.rect.l, w.rect.t + w.cap)) else { return };
            let p = Point { x: l + p.0, y: t + p.1 };
            let mut all = Vec::new();
            under(h, p, &mut all);
            if super::drop::dropped(&all, p, &files.iter().map(|f| path::show(f)).collect::<Vec<_>>()) { return }
            let Some(to) = all.into_iter().find(|h| w(*h, |w| w.ex & WS_EX_ACCEPTFILES != 0).unwrap_or(false)) else { return };
            let o = super::origin(to);
            let id = crate::shell::drop_list(&files.iter().map(|f| path::show(f)).collect::<Vec<_>>(), Point { x: p.x - o.x, y: p.y - o.y });
            msg::post(to, WM_DROPFILES, id, 0);
        }
        Raw::Copied => super::clip::changed(),
        Raw::Colors => {
            let me = me();
            for t in us(|u| u.tops.clone()) {
                if w(t, |w| w.thread) != Some(me) { continue }
                let n = super::convert::w0("ImmersiveColorSet");
                for (m, b) in [(WM_SYSCOLORCHANGE, 0), (WM_SETTINGCHANGE, n.as_ptr() as isize), (WM_THEMECHANGED, 0)] { msg::send(t, m, 0, b); }
                paint::spoil(t, None, true);
            }
        }
    }
}

unsafe fn inactive(h: usize, next: usize) {
    let focus = us(|u| u.focus);
    w(h, |w| w.last_focus = focus);
    msg::send(h, WM_NCACTIVATE, 0, next as isize);
    msg::send(h, WM_ACTIVATE, 0, next as isize);
    if next == 0 { let f = us(|u| { u.active = 0; std::mem::take(&mut u.focus) }); if f != 0 && exists(f) { msg::send(f, WM_KILLFOCUS, 0, 0); } }
}
/// Makes a window the one that's worked with.
pub unsafe fn activate(h: usize, by_click: bool) -> bool {
    if !exists(h) || w(h, |w| w.child() || w.style & (WS_DISABLED | WS_VISIBLE) != WS_VISIBLE || w.class.name == "#32768").unwrap_or(true) { return false }
    let was = us(|u| u.active);
    if was == h { return true }
    if was != 0 && exists(was) { inactive(was, h); }
    if !exists(h) { return false }
    us(|u| { u.active = h; u.tops.retain(|t| *t != h); u.tops.insert(0, h); });
    if was == 0 { msg::send(h, WM_ACTIVATEAPP, 1, 0); }
    msg::send(h, WM_NCACTIVATE, 1, was as isize);
    msg::send(h, WM_ACTIVATE, 1 + by_click as usize, was as isize);
    let f = us(|u| u.focus);
    if f != 0 && top_of(f) != h { focus(h); }
    true
}
/// The window the desktop gives the keys to now, and one that had to let them go for a window of the desktop's own, with what in it had them.
static KEYS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static BACK: super::Lock<(usize, usize)> = super::Lock::new((0, 0));
/// After a window of the desktop's own that `h` waited for: the keys go where they were, now or as soon as the desktop gives them back. (they may have come
/// while `h` was still turned off, and then nobody took them)
pub unsafe fn resumed(h: usize, had: usize) { if KEYS.load(std::sync::atomic::Ordering::SeqCst) == h { activate(h, false); give_back(h, had); } else { *BACK.lock() = (h, had); } }
unsafe fn give_back(h: usize, had: usize) { if had != 0 && exists(had) && top_of(had) == h && us(|u| u.active) == h { focus(had); } }
pub unsafe fn next_active(h: usize) {
    let next = us(|u| { let o = u.wins.get(&h).map_or(0, |w| w.owner); let good = |t: usize| t != h && u.wins.get(&t).is_some_and(|w| w.style & (WS_VISIBLE | WS_DISABLED) == WS_VISIBLE && !w.popup); if good(o) { o } else { u.tops.iter().copied().find(|t| good(*t)).unwrap_or(0) } });
    if next != 0 { activate(next, false); } else { inactive(h, 0); }
}
pub unsafe fn focus(h: usize) -> usize {
    let was = us(|u| u.focus);
    if was == h { return was }
    if h != 0 {
        if !exists(h) || w(h, |w| w.style & WS_DISABLED != 0).unwrap_or(true) { return 0 }
        let t = top_of(h);
        if us(|u| u.active) != t { activate(t, false); if us(|u| u.focus) == h { return was } }
    }
    let was = us(|u| std::mem::replace(&mut u.focus, h));
    if was != 0 && exists(was) { msg::send(was, WM_KILLFOCUS, h, 0); }
    if h != 0 && us(|u| u.focus) == h { msg::send(h, WM_SETFOCUS, was, 0); }
    was
}

win! {
    fn SetFocus(h: usize) -> usize { focus(h) }
    fn GetFocus() -> usize { let f = us(|u| u.focus); if w(f, |w| w.thread) == Some(me()) { f } else { 0 } }
    fn SetActiveWindow(h: usize) -> usize { let was = us(|u| u.active); activate(top_of(h), false); was }
    fn GetActiveWindow() -> usize { let a = us(|u| u.active); if w(a, |w| w.thread) == Some(me()) { a } else { 0 } }
    fn SetForegroundWindow(h: usize) -> i32 { activate(top_of(h), false) as i32 }
    fn GetForegroundWindow() -> usize { us(|u| u.active) }
    fn AllowSetForegroundWindow(p: u32) -> i32 { 1 }
    fn LockSetForegroundWindow(c: u32) -> i32 { 1 }
    fn SwitchToThisWindow(h: usize, x: i32) { activate(top_of(h), false); }
    fn SetCapture(h: usize) -> usize { let was = us(|u| std::mem::replace(&mut u.capture, h)); if was != 0 && was != h && exists(was) { msg::send(was, WM_CAPTURECHANGED, 0, h as isize); } was }
    fn GetCapture() -> usize { us(|u| u.capture) }
    fn ReleaseCapture() -> i32 { let was = us(|u| std::mem::take(&mut u.capture)); if was != 0 && exists(was) { msg::send(was, WM_CAPTURECHANGED, 0, 0); } M.lock().over = 0; 1 }
    fn EnableWindow(h: usize, on: i32) -> i32 {
        let Some(was) = w(h, |w| { let was = w.style & WS_DISABLED != 0; if on != 0 { w.style &= !WS_DISABLED } else { w.style |= WS_DISABLED } was }) else { return 0 };
        if was == (on != 0) {
            if on == 0 { let f = us(|u| u.focus); if f == h { us(|u| u.focus = 0); msg::send(h, WM_KILLFOCUS, 0, 0); } if us(|u| u.capture) == h { ReleaseCapture(); } }
            msg::send(h, WM_ENABLE, (on != 0) as usize, 0);
        }
        was as i32
    }
    fn IsWindowEnabled(h: usize) -> i32 { w(h, |w| w.style & WS_DISABLED == 0).unwrap_or(false) as i32 }

    fn GetCursorPos(p: *mut Point) -> i32 { *p = cursor(); 1 }
    fn GetPhysicalCursorPos(p: *mut Point) -> i32 { *p = cursor(); 1 }
    fn SetCursor(c: usize) -> usize { let (was, first, hidden) = { let mut m = M.lock(); (std::mem::replace(&mut m.cursor, c), !std::mem::replace(&mut m.chosen, true), m.hidden) }; if was != c || first { desk::tell(desk::Do::Cursor(if hidden < 0 { desk::Cursor::None } else { res::cursor_for(c) })); super::hold::settle(); } was }
    fn GetCursor() -> usize { M.lock().cursor }
    fn ShowCursor(on: i32) -> i32 { let (n, c, turned) = { let mut m = M.lock(); let was = m.hidden; m.hidden += if on != 0 { 1 } else { -1 }; (m.hidden, m.cursor, (was < 0) != (m.hidden < 0)) }; if turned { desk::tell(desk::Do::Cursor(if n < 0 { desk::Cursor::None } else { res::cursor_for(c) })); super::hold::settle(); } n }
    fn GetCursorInfo(p: *mut u32) -> i32 { let m = M.lock(); *p.add(1) = (m.hidden >= 0) as u32; *(p.add(2) as *mut usize) = m.cursor; *(p.add(4) as *mut Point) = m.at; 1 }
    fn GetKeyState(k: i32) -> i16 { let s = M.lock().keys[k as usize & 255]; (s & 1) as i16 | if s & 0x80 != 0 { -128 } else { 0 } }
    fn GetAsyncKeyState(k: i32) -> i16 { if M.lock().keys[k as usize & 255] & 0x80 != 0 { i16::MIN } else { 0 } }
    fn GetKeyboardState(to: *mut u8) -> i32 { let k = M.lock().keys; std::ptr::copy_nonoverlapping(k.as_ptr(), to, 256); 1 }
    fn SetKeyboardState(from: *const u8) -> i32 { let mut k = [0u8; 256]; std::ptr::copy_nonoverlapping(from, k.as_mut_ptr(), 256); M.lock().keys = k; 1 }
    fn GetDoubleClickTime() -> u32 { 500 }
    fn SetDoubleClickTime(n: u32) -> i32 { 1 }
    fn SwapMouseButton(on: i32) -> i32 { 0 }
    fn TrackMouseEvent(p: *const u32) -> i32 {
        let (f, h, ms) = (*p.add(1), *(p.add(2) as *const usize), *p.add(4));
        let mut m = M.lock();
        if f & 0x4000_0000 != 0 { return 1 }
        if f & 0x8000_0000 != 0 { if m.watch.is_some_and(|w| w.0 == h) { m.watch = None; } return 1 }
        m.watch = Some((h, f & 3 | m.watch.filter(|w| w.0 == h).map_or(0, |w| w.1 & 3), if ms == u32::MAX || ms == 0 { 400 } else { ms }, msg::now()));
        1
    }
    fn WindowFromPoint(p: u64) -> usize { let p = Point { x: p as i32, y: (p >> 32) as i32 }; let t = top_at(p); if t == 0 { return 0 } window_at(t, p).0 }
    fn DragDetect(h: usize, p: u64) -> i32 { let from = cursor(); SetCapture(h); let mut dragged = false; let over = std::cell::Cell::new(false); msg::until(|m| match m.m { WM_MOUSEMOVE => { let c = cursor(); if (c.x - from.x).abs() > 4 || (c.y - from.y).abs() > 4 { dragged = true; over.set(true); } true } WM_LBUTTONUP => { over.set(true); true } _ => false }, &|| over.get()); ReleaseCapture(); dragged as i32 }

    fn MapVirtualKeyW(c: u32, how: u32) -> u32 {
        match how {
            0 | 4 => (1..128).find(|k| key(*k, 0, false).2 == c || matches!((c, k), (0xa0, 42) | (0xa1, 54) | (0xa2, 29) | (0xa4, 56))).map_or(0, |k| key(k, 0, false).0),
            1 | 3 => (1..128).map(|k| key(k, 0, false)).find(|k| k.0 == c & 0xff && k.1 == (c & 0xe000 != 0)).map_or(0, |k| k.2),
            2 => match c {
                8 | 9 | 13 | 27 | 32 | 0x30..=0x39 | 0x41..=0x5a => c,
                // (the keys beside the others: digits, then * + - . /)
                0x60..=0x69 => c - 0x30,
                0x6a | 0x6b | 0x6d..=0x6f => c - 0x40,
                _ => desk::LETTERS.lock().unwrap().iter().find(|l| !l.2 && key(l.1, 0, false).2 == c).map_or(0, |l| l.0.to_ascii_uppercase() as u32) },
            _ => 0,
        }
    }
    fn MapVirtualKeyA(c: u32, how: u32) -> u32 { MapVirtualKeyW(c, how) }
    fn MapVirtualKeyExW(c: u32, how: u32, l: usize) -> u32 { MapVirtualKeyW(c, how) }
    fn MapVirtualKeyExA(c: u32, how: u32, l: usize) -> u32 { MapVirtualKeyW(c, how) }
    fn VkKeyScanW(c: u16) -> i16 { let Some(ch) = char::from_u32(c as u32) else { return -1 }; match ch { '\r' => return 13, '\t' => return 9, '\x08' => return 8, '\x1b' => return 27, _ => {} } let l = desk::LETTERS.lock().unwrap(); let low = ch.to_lowercase().next().unwrap_or(ch); match l.iter().find(|l| l.0 == ch) { Some(l) => (key(l.1, if low.is_ascii_lowercase() { low as u32 } else { 0 }, false).2 | (l.2 as u32) << 8) as i16, None if ch.is_ascii_alphanumeric() => (ch.to_ascii_uppercase() as u32 | (ch.is_ascii_uppercase() as u32) << 8) as i16, None => -1 } }
    fn VkKeyScanA(c: u8) -> i16 { VkKeyScanW(c as u16) }
    fn VkKeyScanExW(c: u16, l: usize) -> i16 { VkKeyScanW(c) }
    fn ToUnicode(vk: u32, scan: u32, state: *const u8, to: *mut u16, n: i32, f: u32) -> i32 {
        if scan & 0x8000 != 0 { return 0 }
        let t = { let m = M.lock(); m.text.as_ref().and_then(|t| t.get(&(scan & 0xff)).or_else(|| t.get(&(scan & 0xff | 0x100))).cloned()).unwrap_or_default() };
        let u = crate::win::w(&t);
        let k = u.len().min(n.max(0) as usize);
        std::ptr::copy_nonoverlapping(u.as_ptr(), to, k);
        k as i32
    }
    fn ToUnicodeEx(vk: u32, scan: u32, state: *const u8, to: *mut u16, n: i32, f: u32, l: usize) -> i32 { ToUnicode(vk, scan, state, to, n, f) }
    fn ToAscii(vk: u32, scan: u32, state: *const u8, to: *mut u16, f: u32) -> i32 { let mut b = [0u16; 2]; let n = ToUnicode(vk, scan, state, b.as_mut_ptr(), 2, f); if n > 0 && b[0] < 128 { *to = b[0]; 1 } else { 0 } }
    fn ToAsciiEx(vk: u32, scan: u32, state: *const u8, to: *mut u16, f: u32, l: usize) -> i32 { ToAscii(vk, scan, state, to, f) }
    fn GetKeyNameTextW(b: i32, to: *mut u16, n: i32) -> i32 { let (scan, more) = ((b >> 16 & 0xff) as u32, b >> 24 & 1 != 0); let vk = (1..128).map(|k| key(k, 0, false)).find(|k| k.0 == scan && k.1 == more).map_or(0, |k| k.2); put(&crate::win::w(&misc::key_name(vk)), to, n.max(0) as usize) as i32 }
    fn GetKeyNameTextA(b: i32, to: *mut u8, n: i32) -> i32 { let mut v = [0u16; 64]; GetKeyNameTextW(b, v.as_mut_ptr(), 64); put(wide(v.as_ptr()).as_bytes(), to, n.max(0) as usize) as i32 }
    fn GetKeyboardLayout(t: u32) -> usize { 0x0409_0409 }
    fn GetKeyboardLayoutList(n: i32, to: *mut usize) -> i32 { if n > 0 && !to.is_null() { *to = 0x0409_0409; } 1 }
    fn GetKeyboardLayoutNameW(to: *mut u16) -> i32 { put(&crate::win::w("00000409"), to, 9); 1 }
    fn GetKeyboardType(k: i32) -> i32 { match k { 0 => 4, 2 => 12, _ => 0 } }
    fn ActivateKeyboardLayout(l: usize, f: u32) -> usize { 0x0409_0409 }
    fn GetLastInputInfo(p: *mut u32) -> i32 { *p.add(1) = msg::now(); 1 }
}
