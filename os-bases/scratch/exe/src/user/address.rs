//! A field for an address of the network in four parts (SysIPAddress32): 192.168.0.1.

use super::{exists, input, kit::*, look, msg, n::*, paint, us, w, Create, Kept, Named};
use crate::facts::ui::*;

struct Address { parts: [usize; 4], range: [(u8, u8); 4], font: usize, busy: bool }
static ALL: Kept<Address> = Kept::new();
fn get<T: Default>(h: usize, f: impl FnOnce(&mut Address) -> T) -> T { ALL.with(h, f).unwrap_or_default() }
unsafe fn number(e: usize) -> Option<u32> { paint::said(e).trim().parse().ok() }
unsafe fn tell(h: usize, i: usize, v: i32) -> i32 { let mut n = [i as i32, v]; note(h, IPN_FIELDCHANGED, &mut n); n[1] }
/// Puts a number into a part. None: nothing in it.
unsafe fn put(h: usize, i: usize, v: Option<u32>) { get(h, |a| a.busy = true); let e = get(h, |a| a.parts[i]); paint::say(e, &v.map_or(String::new(), |v| v.to_string())); get(h, |a| a.busy = false); }
unsafe fn changed(h: usize) { super::button::notify(h, 0x300); }
unsafe fn arrange(h: usize) {
    let (r, f, p) = (super::size_of(h, false), font_of(get(h, |a| a.font)), get(h, |a| a.parts));
    let (wide, high) = (r.w() / 4, f.height() + look::scaled(2));
    for (i, e) in p.into_iter().enumerate() { let x = i as i32 * wide; super::place(e, 0, x + look::scaled(4), (r.h() - high) / 2, wide - look::scaled(8), high, SWP_NOZORDER | SWP_NOACTIVATE); }
}
unsafe fn go(h: usize, i: usize, all: bool, end: bool) { let e = get(h, |a| a.parts[i]); input::focus(e); let (a, b) = if all { (0, -1) } else if end { (999, 999) } else { (0, 0) }; msg::send(e, 0xb1, a, b); }

/// Each part is a small box to type in that knows when it's full.
unsafe extern "win64" fn part(e: usize, m: u32, a: usize, b: isize, i: usize, h: usize) -> isize {
    let i = i - 1;
    let next = |e: usize, m, a, b| crate::shell::DefSubclassProc(e, m, a, b);
    if !exists(h) { return next(e, m, a, b) }
    // (where the caret is: its two ends are in the lower and the upper half)
    let sel = || { let v = msg::send(e, 0xb0, 0, 0) as u32; (v & 0xffff, v >> 16) };
    match m {
        WM_CHAR => {
            let c = a as u8;
            if c == b'.' || c == b' ' { if i < 3 && !paint::said(e).is_empty() && sel().0 == sel().1 { go(h, i + 1, true, false); } return 0 }
            if c == 8 || c < 32 { return next(e, m, a, b) }
            if !c.is_ascii_digit() { return 0 }
            let r = next(e, m, a, b);
            let most = get(h, |a| a.range[i].1) as u32;
            if let Some(v) = number(e) { if v > most { put(h, i, Some(most)); msg::send(e, 0xb1, 9, 9); changed(h); } if exists(h) && i < 3 && paint::said(e).len() == 3 { go(h, i + 1, true, false); } }
            r
        }
        WM_KEYDOWN => {
            let (s, n) = (sel(), paint::said(e).len() as u32);
            match a as u32 {
                VK_LEFT if i > 0 && s.0 == 0 && s.1 == 0 => { go(h, i - 1, false, true); return 0 }
                VK_RIGHT if i < 3 && s.0 == n => { go(h, i + 1, false, false); return 0 }
                VK_BACK if i > 0 && s.0 == 0 && s.1 == 0 => { go(h, i - 1, false, true); return 0 }
                VK_HOME => { go(h, 0, false, false); return 0 }
                VK_END => { go(h, 3, false, true); return 0 }
                _ => {}
            }
            next(e, m, a, b)
        }
        // (a whole address that was copied)
        WM_PASTE => {
            if let Some(v) = super::clip::text().and_then(|t| read(&t)) { for (k, v) in v.into_iter().enumerate() { put(h, k, Some(v as u32)); } changed(h); return 0 }
            next(e, m, a, b)
        }
        WM_KILLFOCUS => {
            let r = next(e, m, a, b);
            if exists(h) {
                let (lo, hi) = get(h, |a| a.range[i]);
                let v = number(e).map(|v| v.clamp(lo as u32, hi as u32));
                let to = tell(h, i, v.map_or(-1, |v| v as i32));
                let to = if (0..=255).contains(&to) { Some(to as u32) } else { v };
                if exists(h) && to != number(e) { put(h, i, to); changed(h); }
                paint::again(h);
            }
            r
        }
        WM_SETFOCUS => { let r = next(e, m, a, b); paint::again(h); r }
        _ => next(e, m, a, b),
    }
}
pub fn read(t: &str) -> Option<[u8; 4]> { let v: Vec<u8> = t.trim().split('.').map(|x| x.parse().ok()).collect::<Option<_>>()?; v.try_into().ok() }

pub unsafe extern "win64" fn address(h: usize, m: u32, a: usize, b: isize) -> isize {
    if m == WM_NCCREATE { ALL.put(h, Address { parts: [0; 4], range: [(0, 255); 4], font: 0, busy: false }); w(h, |w| { w.style &= !WS_BORDER; w.ex = w.ex & !(WS_EX_CLIENTEDGE | WS_EX_STATICEDGE) | WS_EX_CONTROLPARENT; }); return msg::DefWindowProcW(h, m, a, b) }
    if !ALL.has(h) { return msg::DefWindowProcW(h, m, a, b) }
    match m {
        WM_CREATE => {
            let (inst, tab) = w(h, |w| (w.inst, w.style & (WS_TABSTOP | WS_DISABLED))).unwrap_or_default();
            for i in 0..4 {
                let e = super::create(Create { ex: WS_EX_NOPARENTNOTIFY, class: Named::Text("Edit".into()), text: Vec::new(), style: WS_CHILD | WS_VISIBLE | 0x2001 | if i == 0 { tab } else { tab & WS_DISABLED }, x: 0, y: 0, w: 10, h: 10, parent: h, menu: i + 1, inst, with: 0 });
                msg::send(e, 0xc5, 3, 0);
                crate::shell::SetWindowSubclass(e, part as *const () as usize, i + 1, h);
                get(h, |a| a.parts[i] = e);
            }
            0
        }
        WM_NCDESTROY => { ALL.take(h); 0 }
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let (font, p) = get(h, |a| (a.font, a.parts));
            painting(h, font, |d, s, r| {
                let (l, off) = (look::look(), w(h, |w| w.style & WS_DISABLED != 0).unwrap_or(false));
                let focus = p.contains(&us(|u| u.focus));
                s.solid(r, paint::behind(h));
                s.round(r, look::fine(6.0), Some(if off { l.page } else { l.field }), Some(if focus { (l.accent, look::fine(1.5)) } else { (l.field_line, look::fine(1.0).max(1.0)) }));
                for i in 1..4 { let x = i * (r.w() / 4); line(d, ".", crate::gdi::region::Rect::new(x - look::scaled(4), r.t, x + look::scaled(4), r.b), 1, if off { l.dim } else { l.text }); }
            });
            0
        }
        WM_SIZE => { arrange(h); paint::again(h); 0 }
        WM_SETFONT => { let p = get(h, |x| { x.font = a; x.parts }); for e in p { msg::send(e, WM_SETFONT, a, b); } arrange(h); 0 }
        WM_GETFONT => get(h, |x| x.font) as isize,
        WM_ENABLE => { for e in get(h, |x| x.parts) { input::EnableWindow(e, (a != 0) as i32); } paint::again(h); 0 }
        WM_SETFOCUS => { go(h, 0, true, false); 0 }
        WM_LBUTTONDOWN => { let i = (super::unpack(b).x * 4 / super::size_of(h, false).w().max(1)).clamp(0, 3); go(h, i as usize, false, true); 0 }
        WM_COMMAND => { if a >> 16 == 0x300 && !get(h, |x| x.busy) { changed(h); } 0 }
        WM_CTLCOLOREDIT | WM_CTLCOLORSTATIC => msg::DefWindowProcW(h, m, a, b),
        WM_GETTEXT => { let t = said(h); super::convert::put_most(&crate::win::w(&t), b as *mut u16, a, true) }
        WM_GETTEXTLENGTH => said(h).len() as isize,
        WM_SETTEXT => { if let Some(v) = read(&wide_at(b)) { for (i, v) in v.into_iter().enumerate() { put(h, i, Some(v as u32)); } changed(h); return 1 } 0 }

        IPM_CLEARADDRESS => { for i in 0..4 { put(h, i, None); } changed(h); 0 }
        IPM_SETADDRESS => { for i in 0..4 { put(h, i, Some(b as u32 >> (24 - 8 * i) & 255)); } changed(h); 0 }
        // (gives how many of its parts have something in them)
        IPM_GETADDRESS => { let (mut v, mut n) = (0, 0); for (i, e) in get(h, |x| x.parts).into_iter().enumerate() { if let Some(x) = number(e) { v |= x.min(255) << (24 - 8 * i); n += 1; } } if b != 0 { *(b as *mut u32) = v; } n }
        IPM_SETRANGE => { if a > 3 || b as u8 > (b >> 8) as u8 { return 0 } get(h, |x| x.range[a] = (b as u8, (b >> 8) as u8)); 1 }
        IPM_SETFOCUS => { let i = if a > 3 { (0..4).find(|i| number(get(h, |x| x.parts[*i])).is_none()).unwrap_or(0) } else { a }; go(h, i, true, false); 0 }
        IPM_ISBLANK => get(h, |x| x.parts).into_iter().all(|e| number(e).is_none()) as isize,
        _ => msg::DefWindowProcW(h, m, a, b),
    }
}
unsafe fn wide_at(b: isize) -> String { text_at(b as usize, true) }
unsafe fn said(h: usize) -> String { let v: Vec<String> = get(h, |x| x.parts).into_iter().map(|e| number(e).unwrap_or(0).to_string()).collect(); v.join(".") }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_is_four_small_numbers() { assert_eq!((read(" 192.168.0.1 "), read("1.2.3"), read("1.2.3.256"), read("1.2.3.4.5"), read("a.b.c.d")), (Some([192, 168, 0, 1]), None, None, None, None)); }
}
