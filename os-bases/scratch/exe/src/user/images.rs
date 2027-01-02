//! Lists of small pictures of one size (image lists), for the parts that show one beside each row.

use std::{collections::HashMap, sync::Arc};

use super::{res, Lock, Named};
use crate::{gdi::{self, draw::{swap, Bits, Ink, Surf}, region::{self, Rect}, Obj}, win::*};

#[derive(Clone)]
struct Images { w: i32, h: i32, all: Vec<Arc<Bits>>, back: u32, over: [i32; 16] }
static ALL: Lock<Option<(usize, HashMap<usize, Images>)>> = Lock::new(None);
#[track_caller]
fn with<T: Default>(h: usize, f: impl FnOnce(&mut Images) -> T) -> T { ALL.lock().as_mut().and_then(|a| a.1.get_mut(&h)).map(f).unwrap_or_default() }
fn give(i: Images) -> usize { let mut a = ALL.lock(); let (n, m) = a.get_or_insert_with(|| (0x0330_0000, HashMap::new())); *n += 4; m.insert(*n, i); *n }
/// A list of see-through pictures, and one more for it: for the shell's own (filing.rs).
pub fn new(n: i32) -> usize { give(Images { w: n, h: n, all: Vec::new(), back: u32::MAX, over: [-1; 16] }) }
pub fn put(h: usize, b: Arc<Bits>) -> i32 { with(h, |i| { i.all.push(b); i.all.len() as i32 }) - 1 }
pub fn size(h: usize) -> (i32, i32) { with(h, |i| (i.w, i.h)) }
pub fn paint(s: &Surf, h: usize, k: i32, x: i32, y: i32, off: bool) { if let Some(b) = with(h, |i| i.all.get(k as usize).cloned()) { s.blend(b.rect().moved(x, y), &b, b.rect(), if off { 100 } else { 255 }, true); } }
/// The small sign that lies over a picture (a shortcut's arrow), by its number from 1.
pub fn paint_over(s: &Surf, h: usize, n: u32, x: i32, y: i32) { let k = with(h, |i| i.over[(n & 15) as usize]); if n > 0 { paint(s, h, k, x, y, false); } }

/// Cuts a wide picture into its parts, made see-through where the mask or a color says so.
fn cut(w: i32, h: i32, b: &Bits, see: impl Fn(i32, i32, u32) -> bool) -> Vec<Arc<Bits>> {
    let own = b.bpp == 32 && (0..b.h).any(|y| (0..b.w).any(|x| b.get(x, y) >> 24 != 0));
    (0..(b.w / w.max(1)).max(1)).map(|k| {
        let n = Bits::screen(w, h);
        for y in 0..h.min(b.h) { for x in 0..w { let px = k * w + x; if px >= b.w { continue } let v = b.get(px, y); let a = if own { v >> 24 } else if see(px, y, v & 0xffffff) { 0 } else { 255 }; let f = |s: u32| (v >> s & 255) * a / 255; n.set(x, y, a << 24 | f(16) << 16 | f(8) << 8 | f(0)); } }
        Arc::new(n)
    }).collect()
}
fn add(h: usize, v: Vec<Arc<Bits>>) -> i32 { with(h, |i| { let k = i.all.len() as i32; i.all.extend(v); k + 1 }) - 1 }
fn draw(h: usize, k: i32, d: usize, x: i32, y: i32, style: u32) -> i32 {
    let over = with(h, |i| i.over[(style >> 8 & 15) as usize]);
    gdi::on(d, |c, s| { let o = c.shift(); paint(s, h, k, x + o.x, y + o.y, false); if style >> 8 & 15 != 0 { paint(s, h, over, x + o.x, y + o.y, false); } })
}
fn load(m: usize, n: &Named, w: i32, mask: u32, kind: u32, flags: u32) -> usize {
    if kind != 0 { return 0 }
    let b = match n { Named::Id(i) => unsafe { res::LoadImageW(m, *i as usize as _, 0, 0, 0, flags) }, Named::Text(t) => unsafe { res::LoadImageW(m, super::convert::w0(t).as_ptr(), 0, 0, 0, flags) }, _ => 0 };
    let Some(p) = gdi::bitmap(b) else { return 0 };
    let h = give(Images { w, h: p.h, all: Vec::new(), back: u32::MAX, over: [-1; 16] });
    let c = if mask == 0xff00_0000 { p.get(0, 0) & 0xffffff } else { swap(mask & 0xffffff) };
    add(h, cut(w, p.h, &p, |_, _, v| mask != u32::MAX && v == c));
    unsafe { gdi::DeleteObject(b); }
    h
}

struct Drag { pointer: usize, shown: bool }
static DRAG: Lock<Option<Drag>> = Lock::new(None);
/// A pointer with a picture under it, half seen through, held where it was taken.
fn dragged(b: &Arc<Bits>, x: i32, y: i32) -> usize {
    let n = Arc::new(Bits::screen(b.w.max(x + 16), b.h.max(y + 24)));
    let s = Surf { clip: region::of(n.rect()), bits: n.clone(), x: 0, y: 0, seen: None };
    s.blend(b.rect(), b, b.rect(), 170, true);
    let arrow: Vec<(f64, f64)> = [(0.0, 0.0), (0.0, 16.0), (4.0, 12.5), (6.5, 18.5), (9.0, 17.5), (6.5, 11.5), (11.5, 11.5)].iter().map(|p| (p.0 + x as f64 + 0.5, p.1 + y as f64 + 0.5)).collect();
    // (what's drawn into it has to be there to be seen)
    let mark = |c: u32, path: &gdi::draw::Path, round: bool| { let m = Arc::new(Bits::screen(n.w, n.h)); let t = Surf { clip: region::of(m.rect()), bits: m.clone(), x: 0, y: 0, seen: None }; if round { t.stroke(path, true, 2.0, 0xffffff, 13); } else { t.shape(path, true, true, &Ink::Solid(0xffffff), 13); } for y in 0..n.h { for x in 0..n.w { let a = m.get(x, y) & 255; if a > 0 { let u = n.get(x, y); let f = |s: u32| ((c >> s & 255) * a + (u >> s & 255) * (255 - a)) / 255; n.set(x, y, (a + (u >> 24) * (255 - a) / 255) << 24 | f(16) << 16 | f(8) << 8 | f(0)); } } } };
    mark(0x000000, &vec![arrow.clone()], true);
    mark(0xffffff, &vec![arrow], false);
    res::pointer_from(n, x, y)
}

win! {
    fn ImageList_Create(w: i32, h: i32, f: u32, n: i32, more: i32) -> usize { if w <= 0 || h <= 0 { return 0 } give(Images { w, h, all: Vec::new(), back: u32::MAX, over: [-1; 16] }) }
    fn ImageList_Destroy(h: usize) -> i32 { ALL.lock().as_mut().and_then(|a| a.1.remove(&h)).is_some() as i32 }
    fn ImageList_Duplicate(h: usize) -> usize { let i = ALL.lock().as_ref().and_then(|a| a.1.get(&h).cloned()); i.map_or(0, give) }
    fn ImageList_Add(h: usize, b: usize, mask: usize) -> i32 { let Some(p) = gdi::bitmap(b) else { return -1 }; let m = gdi::bitmap(mask); let (w, e) = size(h); add(h, cut(w, e, &p, |x, y, _| m.as_ref().is_some_and(|m| x < m.w && y < m.h && m.get(x, y) & 0xffffff != 0))) }
    fn ImageList_AddMasked(h: usize, b: usize, c: u32) -> i32 { let Some(p) = gdi::bitmap(b) else { return -1 }; let c = if c == 0xff00_0000 { p.get(0, 0) & 0xffffff } else { swap(c & 0xffffff) }; let (w, e) = size(h); add(h, cut(w, e, &p, |_, _, v| v == c)) }
    fn ImageList_ReplaceIcon(h: usize, k: i32, icon: usize) -> i32 {
        let (w, e) = size(h);
        let Some(p) = res::at_size(icon, w) else { return -1 };
        let n = Arc::new(Bits::screen(w, e));
        Surf { clip: region::of(n.rect()), bits: n.clone(), x: 0, y: 0, seen: None }.copy(p.bits.rect(), &p.bits, p.bits.rect(), 0xcc, &Ink::None, None, false);
        if k < 0 { return add(h, vec![n]) }
        with(h, |i| match i.all.get_mut(k as usize) { Some(x) => { *x = n; k + 1 } None => 0 }) - 1
    }
    fn ImageList_Replace(h: usize, k: i32, b: usize, mask: usize) -> i32 { let Some(p) = gdi::bitmap(b) else { return 0 }; let m = gdi::bitmap(mask); let (w, e) = size(h); let v = cut(w, e, &p, |x, y, _| m.as_ref().is_some_and(|m| x < m.w && y < m.h && m.get(x, y) & 0xffffff != 0)); with(h, |i| match i.all.get_mut(k as usize) { Some(x) => { *x = v[0].clone(); 1 } None => 0 }) }
    fn ImageList_Remove(h: usize, k: i32) -> i32 { with(h, |i| { if k < 0 { i.all.clear(); } else if (k as usize) < i.all.len() { i.all.remove(k as usize); } else { return 0 } 1 }) }
    fn ImageList_GetImageCount(h: usize) -> i32 { with(h, |i| i.all.len() as i32) }
    fn ImageList_SetImageCount(h: usize, n: u32) -> i32 { with(h, |i| { let (w, e) = (i.w, i.h); i.all.resize_with(n as usize, || Arc::new(Bits::screen(w, e))); 1 }) }
    fn ImageList_GetIconSize(h: usize, w: *mut i32, e: *mut i32) -> i32 { let s = size(h); if s.0 == 0 { return 0 } *w = s.0; *e = s.1; 1 }
    fn ImageList_SetIconSize(h: usize, w: i32, e: i32) -> i32 { with(h, |i| { i.all.clear(); (i.w, i.h) = (w, e); 1 }) }
    fn ImageList_SetBkColor(h: usize, c: u32) -> u32 { with(h, |i| std::mem::replace(&mut i.back, c)) }
    fn ImageList_GetBkColor(h: usize) -> u32 { with(h, |i| i.back) }
    fn ImageList_SetOverlayImage(h: usize, k: i32, n: i32) -> i32 { with(h, |i| { i.over[(n & 15) as usize] = k; 1 }) }
    fn ImageList_Draw(h: usize, k: i32, d: usize, x: i32, y: i32, f: u32) -> i32 { draw(h, k, d, x, y, f) }
    fn ImageList_DrawEx(h: usize, k: i32, d: usize, x: i32, y: i32, w: i32, e: i32, back: u32, front: u32, f: u32) -> i32 { draw(h, k, d, x, y, f) }
    fn ImageList_GetIcon(h: usize, k: i32, f: u32) -> usize { let Some(b) = with(h, |i| i.all.get(k as usize).cloned()) else { return 0 }; res::from_bits(b) }
    fn ImageList_LoadImageW(m: usize, n: *const u16, w: i32, grow: i32, mask: u32, kind: u32, f: u32) -> usize { load(m, &Named::w(n), w, mask, kind, f) }
    fn ImageList_LoadImageA(m: usize, n: *const u8, w: i32, grow: i32, mask: u32, kind: u32, f: u32) -> usize { load(m, &Named::a(n), w, mask, kind, f) }
    fn ImageList_Copy(to: usize, a: i32, from: usize, b: i32, f: u32) -> i32 { if to != from || a < 0 || b < 0 { return 0 } with(to, |i| { let (a, b) = (a as usize, b as usize); if a.max(b) >= i.all.len() { return 0 } if f & 1 != 0 { i.all.swap(a, b); } else { i.all[a] = i.all[b].clone(); } 1 }) }
    // IMAGELISTDRAWPARAMS, of which that's all there is to it: the list, which one, where to, and how
    fn ImageList_DrawIndirect(p: usize) -> i32 { let (l, q) = (crate::com::long(), |o: usize| crate::com::word(p + o)); let at = l.max(4); draw(q(at), *((p + at + l) as *const i32), q(at + 2 * l), *((p + at + 3 * l) as *const i32), *((p + at + 3 * l + 4) as *const i32), *((p + at + 3 * l + 32) as *const u32)) }
    // What's shown beside the mouse while something is dragged: the mouse's own pointer with the picture under it.
    fn ImageList_BeginDrag(h: usize, k: i32, x: i32, y: i32) -> i32 {
        let Some(b) = with(h, |i| i.all.get(k as usize).cloned()) else { return 0 };
        *DRAG.lock() = Some(Drag { pointer: dragged(&b, x.clamp(0, b.w), y.clamp(0, b.h)), shown: false });
        1
    }
    fn ImageList_DragEnter(h: usize, x: i32, y: i32) -> i32 { ImageList_DragShowNolock(1) }
    fn ImageList_DragLeave(h: usize) -> i32 { ImageList_DragShowNolock(0) }
    fn ImageList_DragMove(x: i32, y: i32) -> i32 { let p = DRAG.lock().as_ref().filter(|d| d.shown).map(|d| d.pointer); if let Some(p) = p { super::input::SetCursor(p); } p.is_some() as i32 }
    fn ImageList_DragShowNolock(on: i32) -> i32 { let Some(p) = DRAG.lock().as_mut().map(|d| { d.shown = on != 0; d.pointer }) else { return 0 }; super::input::SetCursor(if on != 0 { p } else { res::standard_cursor(32512) }); 1 }
    fn ImageList_EndDrag() { let was = DRAG.lock().take(); if was.is_some() { super::input::SetCursor(res::standard_cursor(32512)); } }
    fn ImageList_SetDragCursorImage(h: usize, k: i32, x: i32, y: i32) -> i32 { 1 }
    fn ImageList_GetImageInfo(h: usize, k: i32, p: *mut u8) -> i32 { let Some(b) = with(h, |i| i.all.get(k as usize).cloned()) else { return 0 }; *(p as *mut usize) = gdi::give(Obj::Bitmap(b.clone())); *(p.add(8) as *mut usize) = 0; *(p.add(24) as *mut Rect) = b.rect(); 1 }
}
