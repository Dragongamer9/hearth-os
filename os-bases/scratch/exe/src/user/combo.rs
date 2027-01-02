//! A field with a list that drops down from it.

use super::{button::{notify, painted, Draw}, input, list::{self, Measure}, look, msg, n::*, paint, us, w, Cs, Create, Kept, Named};
use crate::{gdi::{self, draw::swap, region::Rect}, win::*};

#[derive(Default, Clone, Copy)]
struct Combo { list: usize, edit: usize, font: usize, drop: i32, width: i32, open: bool, cur: i32, high: i32, hot: bool }
static ALL: Kept<Combo> = Kept::new();
fn style(h: usize) -> u32 { w(h, |w| w.style).unwrap_or(0) }
fn get(h: usize) -> Combo { ALL.with(h, |c| *c).unwrap_or_default() }
const ARROW: i32 = 24;

/// How high the field itself is.
unsafe fn high(h: usize) -> i32 { let c = get(h); let f = if c.font == 0 { look::ui_font() } else { gdi::font(c.font) }; if c.high > 0 { c.high + look::scaled(6) } else { f.height() + look::scaled(10) } }
fn simple(s: u32) -> bool { s & 3 == 1 }
unsafe fn arrange(h: usize) {
    let (c, s, r) = (get(h), style(h), super::size_of(h, false));
    let z = high(h);
    let pad = look::scaled(2);
    if c.edit != 0 { super::place(c.edit, 0, pad, pad, r.r - pad * 2 - if simple(s) { 0 } else { look::scaled(ARROW) }, z - pad * 2, SWP_NOZORDER | SWP_NOACTIVATE); }
    if simple(s) { super::place(c.list, 0, 0, z + pad, r.r, (r.b - z - pad).max(0), SWP_NOZORDER | SWP_NOACTIVATE); }
}
unsafe fn open(h: usize) {
    let c = get(h);
    if c.open || simple(style(h)) { return }
    notify(h, 7);
    let r = super::rect_of(h);
    let rows = list::count(c.list).max(1);
    let row = list::row(c.list);
    let gap = look::scaled(4);
    // (as many rows as were asked for, and never fewer than are useful)
    let fit = (((c.drop - r.h()) / row).max(rows.min(12))).min(rows).clamp(1, 24);
    let t = us(|u| u.wins.get(&c.list).and_then(|w| w.top.clone()));
    if let Some(t) = t { t.round.store(look::scaled(8), std::sync::atomic::Ordering::Relaxed); t.shadow.store(true, std::sync::atomic::Ordering::Relaxed); }
    super::place(c.list, 0, r.l, r.b + gap, r.w().max(c.width), fit * row + gap * 2, SWP_NOZORDER | SWP_NOACTIVATE);
    msg::send(c.list, 0x186, c.cur as isize as usize, 0);
    ALL.with(h, |c| c.open = true);
    super::show(c.list, 8);
    input::SetCapture(c.list);
    paint::again(h);
}
/// The list goes away: what's marked in it is what's picked, or not.
pub unsafe fn close(h: usize, take: bool) {
    let c = get(h);
    if !c.open { return }
    ALL.with(h, |c| c.open = false);
    if us(|u| u.capture) == c.list { input::ReleaseCapture(); }
    super::show(c.list, 0);
    paint::again(h);
    notify(h, if take { 9 } else { 10 });
    notify(h, 8);
    if take { let i = msg::send(c.list, 0x188, 0, 0) as i32; chosen(h, i); }
}
pub unsafe fn lost(h: usize) { close(h, false) }
unsafe fn chosen(h: usize, i: i32) {
    if !ALL.has(h) { return }
    let same = get(h).cur == i;
    select(h, i);
    if !same || style(h) & 3 != 3 { notify(h, 1); }
}
unsafe fn text_at(h: usize, i: i32) -> String { let l = get(h).list; let n = msg::send(l, 0x18a, i as isize as usize, 0); if i < 0 || n < 0 { return String::new() } let mut v = vec![0u16; n as usize + 8]; msg::send(l, 0x189, i as usize, v.as_mut_ptr() as isize); wide(v.as_ptr()) }
fn has_texts(h: usize) -> bool { let s = style(h); s & 0x30 == 0 || s & 0x200 != 0 }
unsafe fn select(h: usize, i: i32) {
    let c = get(h);
    ALL.with(h, |c| c.cur = i);
    msg::send(c.list, 0x186, i as isize as usize, 0);
    if c.edit != 0 && has_texts(h) { paint::say(c.edit, &text_at(h, i)); msg::send(c.edit, 0xb1, 0, -1); }
    paint::again(h);
}
/// What the list says.
pub unsafe fn from_list(h: usize, code: u32) { if simple(style(h)) && (code == 1 || code == 2) { let i = msg::send(get(h).list, 0x188, 0, 0) as i32; select(h, i); notify(h, code); } }

unsafe fn draw(h: usize) {
    let (c, s, l) = (get(h), style(h), look::look());
    let (off, z, focus) = (s & WS_DISABLED != 0, high(h), us(|u| u.focus));
    let on = focus != 0 && (focus == c.edit || focus == h && (c.open || input::cues()));
    let (id, parent) = w(h, |w| (w.id, w.parent)).unwrap_or_default();
    painted(h, c.font, if c.edit != 0 { WM_CTLCOLOREDIT } else { WM_CTLCOLORLISTBOX }, false, |d, sf, r, _| {
        let b = Rect::new(r.l, r.t, r.r, r.t + z);
        sf.solid(r, paint::behind(h));
        sf.round(b, look::fine(6.0), Some(if c.hot && c.edit == 0 && !off { gdi::draw::mix(l.field, l.hot, 110) } else { l.field }), Some(if on { (l.accent, look::fine(2.0)) } else { (l.field_line, look::fine(1.0).max(1.0)) }));
        if !simple(s) { look::arrow(sf, Rect::new(b.r - look::scaled(ARROW), b.t, b.r - look::scaled(2), b.b), 0, if off { l.line } else { l.dim }); }
        if c.edit != 0 { return }
        let mut t = Rect::new(b.l + look::scaled(10), b.t, b.r - look::scaled(ARROW), b.b);
        if s & 0x30 != 0 {
            if c.cur < 0 { return }
            let data = msg::send(c.list, 0x199, c.cur as usize, 0) as usize;
            let i = Draw { kind: 3, id: id as u32, item: c.cur as u32, action: 1, state: 0x1000 | (off as u32) << 2, h, dc: d, r: Rect::new(b.l + look::scaled(4), b.t + look::scaled(3), t.r, b.b - look::scaled(3)), data };
            gdi::SetTextColor(d, look::sys(8));
            gdi::SetBkColor(d, look::sys(40));
            msg::send(parent, WM_DRAWITEM, id, &i as *const Draw as isize);
            return
        }
        gdi::SetBkMode(d, 1);
        gdi::SetTextColor(d, swap(if off { l.dim } else { l.text }));
        paint::text_in(d, &text_at(h, c.cur), &mut t, 0x8824);
    })
}

pub unsafe extern "win64" fn combo(h: usize, m: u32, a: usize, b: isize) -> isize {
    let s = style(h);
    if m == WM_NCCREATE { ALL.put(h, Combo { cur: -1, ..Combo::default() }); w(h, |w| w.style &= !(WS_VSCROLL | WS_HSCROLL | WS_BORDER)); return msg::DefWindowProcW(h, m, a, b) }
    if !ALL.has(h) { return msg::DefWindowProcW(h, m, a, b) }
    let c = get(h);
    match m {
        WM_CREATE => {
            let cs = &*(b as *const Cs);
            let simple = simple(s);
            ALL.with(h, |c| c.drop = cs.h);
            let ls = s & 0x30 | if s & 0x100 != 0 { 2 } else { 0 } | if s & 0x200 != 0 { 0x40 } else { 0 } | 0x101 | WS_VSCROLL;
            let list = super::create(Create { ex: if simple { WS_EX_CLIENTEDGE } else { WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE }, class: Named::Text("ComboLBox".into()), text: Vec::new(), style: ls | if simple { WS_CHILD | WS_VISIBLE } else { WS_POPUP }, x: 0, y: 0, w: cs.w, h: 10, parent: h, menu: if simple { 1000 } else { 0 }, inst: cs.inst, with: 0 });
            if !simple { list::set_field(list, h); }
            ALL.with(h, |c| c.list = list);
            if s & 3 != 3 {
                let e = super::create(Create { ex: 0, class: Named::Text("Edit".into()), text: crate::win::w(&wide(cs.text)), style: WS_CHILD | WS_VISIBLE | 0x80 | s & WS_DISABLED, x: 0, y: 0, w: 10, h: 10, parent: h, menu: 1001, inst: cs.inst, with: 0 });
                ALL.with(h, |c| c.edit = e);
            }
            if s & 0x30 != 0 { let (id, p) = w(h, |w| (w.id, w.parent)).unwrap_or_default(); for which in [-1i32, 0] { let mut q = Measure { kind: 3, id: id as u32, item: which as u32, w: cs.w as u32, h: look::scaled(16) as u32, data: 0 }; msg::send(p, WM_MEASUREITEM, id, &mut q as *mut Measure as isize); if which < 0 { ALL.with(h, |c| c.high = q.h as i32); } else { msg::send(list, 0x1a0, 0, q.h as isize); } } }
            if !simple { let z = high(h); super::place(h, 0, 0, 0, cs.w, z, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE); }
            arrange(h);
            0
        }
        WM_NCDESTROY => { ALL.take(h); 0 }
        WM_DESTROY => { if !simple(s) { super::destroy(c.list, true); } 0 }
        WM_WINDOWPOSCHANGING => { let p = b as *mut i32; if *(p.add(8) as *const u32) & SWP_NOSIZE == 0 && !simple(s) && c.list != 0 { let z = high(h); let cy = *p.add(7); if cy != z { ALL.with(h, |c| c.drop = cy.max(z)); *p.add(7) = z; } } 0 }
        WM_SIZE => { arrange(h); paint::again(h); 0 }
        WM_ERASEBKGND => 1,
        WM_PAINT => { draw(h); 0 }
        WM_SETFONT => {
            ALL.with(h, |c| c.font = a);
            msg::send(c.list, WM_SETFONT, a, 0);
            if c.edit != 0 { msg::send(c.edit, WM_SETFONT, a, 0); }
            let r = w(h, |w| w.rect).unwrap_or_default();
            let drop = c.drop;
            if !simple(s) { let z = high(h); super::place(h, 0, 0, 0, r.w(), z, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE); ALL.with(h, |c| c.drop = drop); }
            arrange(h);
            paint::again(h);
            0
        }
        WM_GETFONT => c.font as isize,
        WM_ENABLE => { if c.edit != 0 { input::EnableWindow(c.edit, a as i32); } paint::again(h); 0 }
        WM_GETDLGCODE => if c.open && b != 0 && matches!((*(b as *const msg::Msg)).a as u32, VK_RETURN | VK_ESCAPE) { 4 } else { 0x81 },
        WM_SETTEXT => if c.edit != 0 { msg::send(c.edit, m, a, b) } else { 0 },
        WM_GETTEXT | WM_GETTEXTLENGTH if c.edit != 0 => msg::send(c.edit, m, a, b),
        WM_GETTEXT => super::convert::put_most(&crate::win::w(&text_at(h, c.cur)), b as *mut u16, a, true),
        WM_GETTEXTLENGTH => text_at(h, c.cur).encode_utf16().count() as isize,
        WM_SETFOCUS => { if c.edit != 0 { input::focus(c.edit); } else { paint::again(h); notify(h, 3); } 0 }
        WM_KILLFOCUS => { if c.edit == 0 { close(h, false); paint::again(h); notify(h, 4); } 0 }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => { let f = us(|u| u.focus); if f != h && f != c.edit { input::focus(if c.edit != 0 { c.edit } else { h }); } if c.open { close(h, false); } else { open(h); } 0 }
        WM_MOUSEMOVE => { if ALL.with(h, |c| !std::mem::replace(&mut c.hot, true)) == Some(true) { let t = [24u32, 2, h as u32, (h >> 32) as u32, 0, 0]; input::TrackMouseEvent(t.as_ptr()); paint::again(h); } 0 }
        WM_MOUSELEAVE => { ALL.with(h, |c| c.hot = false); paint::again(h); 0 }
        WM_MOUSEWHEEL => { let n = list::count(c.list); if c.open { return msg::send(c.list, m, a, b) } let by = if (a as u32 >> 16) as i16 > 0 { -1 } else { 1 }; let f = us(|u| u.focus); if n > 0 && (f == h || f == c.edit) { chosen_by_key(h, (c.cur + by).clamp(0, n - 1)); return 0 } msg::DefWindowProcW(h, m, a, b) }
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            let n = list::count(c.list);
            let k = a as u32;
            if k == VK_F4 && m == WM_KEYDOWN || m == WM_SYSKEYDOWN && matches!(k, VK_DOWN | VK_UP) { if c.open { close(h, true); } else { open(h); } return 0 }
            if m == WM_SYSKEYDOWN { return msg::DefWindowProcW(h, m, a, b) }
            if c.open { match k { VK_RETURN => { close(h, true); return 0 } VK_ESCAPE => { close(h, false); return 0 } _ => {} } }
            let at = if c.open { msg::send(c.list, 0x188, 0, 0) as i32 } else { c.cur };
            let to = match k { VK_UP => at - 1, VK_DOWN => at + 1, VK_LEFT if c.edit == 0 => at - 1, VK_RIGHT if c.edit == 0 => at + 1, VK_PRIOR => at - 8, VK_NEXT => at + 8, VK_HOME if c.edit == 0 => 0, VK_END if c.edit == 0 => n - 1, _ => return 0 };
            if n > 0 { let to = to.clamp(0, n - 1); if c.open { msg::send(c.list, 0x186, to as usize, 0); } else { chosen_by_key(h, to); } }
            0
        }
        WM_CHAR => {
            if c.edit == 0 && a > 32 { msg::send(c.list, WM_CHAR, a, b); let i = msg::send(c.list, 0x188, 0, 0) as i32; if !c.open && i != c.cur && i >= 0 { chosen_by_key(h, i); } }
            else if c.edit == 0 && a == 32 && !c.open { open(h); }
            0
        }
        WM_COMMAND if b as usize == c.edit && b != 0 => { match a >> 16 { 0x100 => { paint::again(h); notify(h, 3); } 0x200 => { close(h, false); paint::again(h); notify(h, 4); } 0x300 => { ALL.with(h, |c| c.cur = -1); notify(h, 5); } 0x400 => notify(h, 6), _ => {} } 0 }
        WM_DRAWITEM | WM_MEASUREITEM | WM_DELETEITEM | WM_COMPAREITEM => { let (p, id) = w(h, |w| (w.parent, w.id)).unwrap_or_default(); msg::send(p, m, id, b) }
        0x140 => if c.edit != 0 { msg::send(c.edit, 0xb0, a, b) } else { -1 },
        0x141 => { if c.edit != 0 { msg::send(c.edit, 0xc5, a, 0); } 1 }
        0x142 => if c.edit != 0 { msg::send(c.edit, 0xb1, (b & 0xffff) as usize, (b >> 16) as i16 as isize); 1 } else { -1 },
        0x143 => msg::send(c.list, 0x180, a, b),
        0x144 => { let r = msg::send(c.list, 0x182, a, b); if r >= 0 { if c.cur == a as i32 { select(h, -1); } else if c.cur > a as i32 { ALL.with(h, |c| c.cur -= 1); } } r }
        0x145 => -1,
        0x146 => list::count(c.list) as isize,
        0x147 => c.cur as isize,
        0x148 => msg::send(c.list, 0x189, a, b),
        0x149 => msg::send(c.list, 0x18a, a, b),
        0x14a => msg::send(c.list, 0x181, a, b),
        0x14b => { msg::send(c.list, 0x184, 0, 0); ALL.with(h, |c| c.cur = -1); if c.edit != 0 { paint::say(c.edit, ""); } paint::again(h); 0 }
        0x14c => msg::send(c.list, 0x18f, a, b),
        0x158 => msg::send(c.list, 0x1a2, a, b),
        0x14d => { let i = msg::send(c.list, 0x18f, a, b); if i >= 0 { select(h, i as i32); } i }
        0x14e => { let i = a as i32; if i >= list::count(c.list) { select(h, -1); return -1 } select(h, i); i as isize }
        0x14f => { if a != 0 { open(h); } else { close(h, false); } 1 }
        0x150 => msg::send(c.list, 0x199, a, b),
        0x151 => msg::send(c.list, 0x19a, a, b),
        0x152 => { let r = super::rect_of(h); *(b as *mut Rect) = Rect::new(r.l, r.t, r.r.max(r.l + c.width), r.t + c.drop.max(r.h())); 1 }
        0x153 => { if a as i32 == -1 { ALL.with(h, |c| c.high = b as i32); let r = w(h, |w| w.rect.w()).unwrap_or(0); let z = high(h); super::place(h, 0, 0, 0, r, z, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE); ALL.with(h, |x| x.drop = c.drop); } else { msg::send(c.list, 0x1a0, 0, b); } 0 }
        0x154 => if a as i32 == -1 { (high(h) - look::scaled(6)) as isize } else { list::row(c.list) as isize },
        0x155 | 0x159 | 0x15e | 0x161 | 0x1701 => 0,
        0x156 | 0x15d => 0,
        0x157 => c.open as isize,
        0x15b => msg::send(c.list, 0x18e, 0, 0),
        0x15c => msg::send(c.list, 0x197, a, 0),
        0x15f => c.width.max(super::size_of(h, false).r) as isize,
        0x160 => { ALL.with(h, |c| c.width = a as i32); a as isize }
        0x164 => { let p = b as *mut u8; let r = super::size_of(h, false); *(p.add(4) as *mut Rect) = Rect::new(look::scaled(2), look::scaled(2), r.r - look::scaled(ARROW), r.b - look::scaled(2)); *(p.add(20) as *mut Rect) = Rect::new(r.r - look::scaled(ARROW), 0, r.r, r.b); *(p.add(36) as *mut u32) = 0; *(p.add(40) as *mut usize) = h; *(p.add(48) as *mut usize) = c.edit; *(p.add(56) as *mut usize) = c.list; 1 }
        0x1703 => if c.edit != 0 { msg::send(c.edit, 0x1501, 1, b) } else { 0 },
        WM_COPY | WM_CUT | WM_PASTE | WM_CLEAR | WM_UNDO if c.edit != 0 => msg::send(c.edit, m, a, b),
        _ => msg::DefWindowProcW(h, m, a, b),
    }
}
unsafe fn chosen_by_key(h: usize, i: i32) { if get(h).cur != i { notify(h, 9); select(h, i); notify(h, 1); } }

win! {
    fn GetComboBoxInfo(h: usize, p: isize) -> i32 { msg::send(h, 0x164, 0, p) as i32 }
}
