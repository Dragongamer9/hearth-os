//! The row of names over a list's columns (SysHeader32): clicked to sort, dragged to another place, and made wider at their edges.

use super::{images, input, kit::*, look, msg, n::*, paint, res, us, w, Kept};
use crate::{facts::ui::*, gdi::{self, region::{Point, Rect}}, old};

#[derive(Clone, Default)]
struct One { text: Option<String>, cx: i32, fmt: u32, image: i32, data: usize, bitmap: usize }
/// `grip`: whose edge is held, where the mouse took it and how wide it was. `press`: which is pressed, and where. `moving`: that one is on its way elsewhere.
#[derive(Default)]
struct Row { all: Vec<One>, order: Vec<usize>, font: usize, images: usize, hot: i32, grip: Option<(usize, i32, i32)>, press: Option<(usize, Point)>, moving: bool, at: i32 }
static ALL: Kept<Row> = Kept::new();
const DIVIDER: i32 = 5;

impl Row {
    fn rect(&self, i: usize, high: i32) -> Rect { let mut x = 0; for k in &self.order { let cx = self.all[*k].cx; if *k == i { return Rect::new(x, 0, x + cx, high) } x += cx; } Rect::default() }
    fn total(&self) -> i32 { self.all.iter().map(|o| o.cx).sum() }
    /// Keeps the order a list of every one, once.
    fn tidy(&mut self) { let n = self.all.len(); let mut seen = vec![false; n]; self.order.retain(|k| *k < n && !std::mem::replace(&mut seen[*k], true)); for (k, s) in seen.iter().enumerate() { if !s { self.order.push(k); } } }
}
// ---- what a list asks its own
/// Each column's place across, in its number's order, and how it's written.
pub fn places(h: usize) -> Vec<(i32, i32, u32)> { ALL.with(h, |r| (0..r.all.len()).map(|i| { let q = r.rect(i, 1); (q.l, q.r, r.all[i].fmt) }).collect()).unwrap_or_default() }
pub fn total(h: usize) -> i32 { ALL.with(h, |r| r.total()).unwrap_or(0) }
pub fn order(h: usize) -> Vec<usize> { ALL.with(h, |r| r.order.clone()).unwrap_or_default() }
pub fn high(h: usize) -> i32 { row_for(ALL.with(h, |r| r.font).unwrap_or(0), 0, 13) }
pub fn title(h: usize, i: usize) -> String { ALL.with(h, |r| r.all.get(i).and_then(|o| o.text.clone())).flatten().unwrap_or_default() }

fn style(h: usize) -> u32 { w(h, |w| w.style).unwrap_or(0) }
/// HDITEM as the program around it has it: its address goes with a notice, so nobody else makes it shorter.
fn for_program(i: &HdItem) -> Vec<u64> {
    if !old::on() { let mut v = vec![0u64; std::mem::size_of::<HdItem>().div_ceil(8)]; unsafe { *(v.as_mut_ptr() as *mut HdItem) = *i; } return v }
    let d = [i.mask, i.cx as u32, i.text as u32, i.bitmap as u32, i.room as u32, i.fmt, i.data as u32, i.image as u32, i.order as u32, i.kind, i.filter as u32, i.state];
    d.chunks(2).map(|c| c[0] as u64 | (c[1] as u64) << 32).collect()
}
unsafe fn tell(h: usize, code: u32, i: i32, button: i32, it: Option<&HdItem>) -> isize {
    let v = it.map(for_program);
    // (the codes of those that write one byte for a letter are twenty further)
    note(h, if wide_around(h) || code >= HDN_ENDDRAG { code } else { code + 20 }, &mut NmHeader { item: i, button, p: v.as_ref().map_or(0, |v| v.as_ptr() as usize) })
}
unsafe fn from(o: &mut One, p: *const HdItem, two: bool) {
    let m = (*p).mask;
    if m & HDI_WIDTH != 0 { o.cx = (*p).cx.max(0); }
    if m & HDI_TEXT != 0 { o.text = if asks((*p).text) { None } else { Some(text_at((*p).text, two)) }; }
    if m & HDI_FORMAT != 0 { o.fmt = (*p).fmt; }
    if m & HDI_LPARAM != 0 { o.data = (*p).data; }
    if m & HDI_BITMAP != 0 { o.bitmap = (*p).bitmap; }
    if m & HDI_IMAGE != 0 { o.image = (*p).image; }
}
unsafe fn change(h: usize, i: usize, p: *const HdItem, two: bool) -> bool {
    if ALL.with(h, |r| i < r.all.len()) != Some(true) || tell(h, HDN_ITEMCHANGINGW, i as i32, 0, Some(&*p)) != 0 { return false }
    ALL.with(h, |r| { if let Some(o) = r.all.get_mut(i) { from(o, p, two); } if (*p).mask & HDI_ORDER != 0 { let to = (*p).order.max(0) as usize; r.order.retain(|k| *k != i); r.order.insert(to.min(r.order.len()), i); } });
    paint::again(h);
    tell(h, HDN_ITEMCHANGEDW, i as i32, 0, Some(&*p));
    true
}
pub unsafe fn widen(h: usize, i: usize, cx: i32) -> bool { change(h, i, &HdItem { mask: HDI_WIDTH, cx, ..HdItem::default() }, true) }

fn hit(h: usize, p: Point) -> (i32, u32) {
    let r = super::size_of(h, false);
    if p.y < 0 || p.y >= r.b { return (-1, if p.y < 0 { HHT_ABOVE } else { HHT_BELOW }) }
    if p.x < 0 || p.x >= r.r { return (-1, if p.x < 0 { HHT_TOLEFT } else { HHT_TORIGHT }) }
    let near = look::scaled(DIVIDER);
    ALL.with(h, |x| {
        // (the edge of one that was made as narrow as can be is taken from the right)
        for k in x.order.iter().rev() { let q = x.rect(*k, r.b); if (p.x - q.r).abs() <= near && (p.x >= q.r || q.w() > near * 2) { return (*k as i32, if q.w() == 0 { HHT_ONDIVOPEN } else { HHT_ONDIVIDER }) } }
        x.order.iter().find(|k| x.rect(**k, r.b).has(p.x, p.y)).map_or((-1, HHT_NOWHERE), |k| (*k as i32, HHT_ONHEADER))
    }).unwrap_or((-1, HHT_NOWHERE))
}

unsafe fn draw(h: usize) {
    let Some((all, order, font, im, hot, press, moving, at)) = ALL.with(h, |r| (r.all.clone(), r.order.clone(), r.font, r.images, r.hot, r.press, r.moving, r.at)) else { return };
    let (l, id, parent, off) = (look::look(), w(h, |w| w.id).unwrap_or(0), w(h, |w| w.parent).unwrap_or(0), style(h) & WS_DISABLED != 0);
    painting(h, font, |d, s, r| {
        s.solid(r, l.page);
        s.solid(Rect::new(r.l, r.b - 1, r.r, r.b), l.line);
        let whole = note(h, NM_CUSTOMDRAW, &mut Drawn { stage: CDDS_PREPAINT, dc: d, r, ..Drawn::default() }) as u32;
        if whole & CDRF_SKIPDEFAULT != 0 { return }
        let mut x = 0;
        for k in order {
            let o = &all[k];
            let q = Rect::new(x, 0, x + o.cx, r.b - 1);
            x = q.r;
            if o.cx <= 0 || q.l >= r.r { continue }
            let down = press.is_some_and(|p| p.0 == k) && !moving;
            let mut c = Drawn { stage: CDDS_ITEMPREPAINT, dc: d, r: q, spec: k, state: if down { CDIS_SELECTED } else if hot == k as i32 { CDIS_HOT } else { 0 }, data: o.data };
            let own = if whole & CDRF_NOTIFYITEMDRAW != 0 { note(h, NM_CUSTOMDRAW, &mut c) as u32 } else { 0 };
            if own & CDRF_SKIPDEFAULT != 0 { continue }
            if o.fmt & HDF_OWNERDRAW != 0 { let i = super::button::Draw { kind: 100, id: id as u32, item: k as u32, action: 1, state: down as u32, h, dc: d, r: q, data: o.data }; msg::send(parent, WM_DRAWITEM, id, &i as *const super::button::Draw as isize); continue }
            if style(h) & HDS_BUTTONS != 0 && (down || hot == k as i32) && !off { s.round(q.inner(look::scaled(2), look::scaled(2)), look::fine(5.0), Some(if down { l.button } else { l.hot }), None); }
            let mut t = Rect::new(q.l + look::scaled(8), q.t, q.r - look::scaled(8), q.b);
            if o.fmt & (HDF_SORTUP | HDF_SORTDOWN) != 0 && t.w() > look::scaled(14) { look::chevron(s, Rect::new(t.r - look::scaled(10), t.t, t.r, t.b), if o.fmt & HDF_SORTUP != 0 { 1 } else { 0 }, l.text); t.r -= look::scaled(14); }
            if o.fmt & HDF_IMAGE != 0 && im != 0 && o.image >= 0 { let (iw, ih) = images::size(im); let right = o.fmt & HDF_BITMAP_ON_RIGHT != 0; images::paint(s, im, o.image, if right { t.r - iw } else { t.l }, (q.b - ih) / 2, off); if right { t.r -= iw + look::scaled(5); } else { t.l += iw + look::scaled(5); } }
            if o.fmt & HDF_BITMAP != 0 { if let Some(b) = gdi::bitmap(o.bitmap) { s.copy(b.rect().moved(t.l, (q.b - b.h) / 2), &b, b.rect(), 0xcc, &gdi::draw::Ink::None, None, false); t.l += b.w + look::scaled(5); } }
            let side = match o.fmt & HDF_JUSTIFYMASK { HDF_RIGHT => 2, HDF_CENTER => 1, _ => 0 };
            if t.w() > 0 { line(d, o.text.as_deref().unwrap_or(""), t, side, if off { l.line } else if o.fmt & (HDF_SORTUP | HDF_SORTDOWN) != 0 { l.text } else { l.dim }); }
            s.solid(Rect::new(q.r - 1, q.t + look::scaled(6), q.r, q.b - look::scaled(6)), l.line);
            if own & CDRF_NOTIFYPOSTPAINT != 0 { c.stage = CDDS_ITEMPOSTPAINT; note(h, NM_CUSTOMDRAW, &mut c); }
        }
        // where the one that's being moved would go
        if moving { let at = at.clamp(look::scaled(1), (r.r - look::scaled(1)).max(look::scaled(1))); s.round(Rect::new(at - look::scaled(1), look::scaled(3), at + look::scaled(1).max(1), r.b - look::scaled(3)), 2.0, Some(l.accent), None); }
        if whole & CDRF_NOTIFYPOSTPAINT != 0 { note(h, NM_CUSTOMDRAW, &mut Drawn { stage: CDDS_POSTPAINT, dc: d, r, ..Drawn::default() }); }
    })
}
/// Where something dropped at `x` would be: its place in the order, and across.
fn gap(h: usize, x: i32) -> (usize, i32) { ALL.with(h, |r| { let mut at = 0; for (n, k) in r.order.iter().enumerate() { let cx = r.all[*k].cx; if x < at + cx / 2 { return (n, at) } at += cx; } (r.order.len(), at) }).unwrap_or_default() }

pub unsafe extern "win64" fn header(h: usize, m: u32, a: usize, b: isize) -> isize {
    if m == WM_NCCREATE { ALL.put(h, Row { hot: -1, ..Row::default() }); w(h, |w| w.style &= !WS_BORDER); return msg::DefWindowProcW(h, m, a, b) }
    if !ALL.has(h) { return msg::DefWindowProcW(h, m, a, b) }
    match m {
        WM_NCDESTROY => { ALL.take(h); 0 }
        WM_ERASEBKGND => 1,
        WM_PAINT => { draw(h); 0 }
        WM_SIZE | WM_ENABLE => { paint::again(h); 0 }
        WM_SETFONT => { ALL.with(h, |r| r.font = a); paint::again(h); 0 }
        WM_GETFONT => ALL.with(h, |r| r.font as isize).unwrap_or(0),
        WM_SETCURSOR => { let (o, p) = (super::origin(h), input::cursor()); if hit(h, Point { x: p.x - o.x, y: p.y - o.y }).1 & (HHT_ONDIVIDER | HHT_ONDIVOPEN) != 0 && style(h) & HDS_NOSIZING == 0 { input::SetCursor(res::standard_cursor(32644)); 1 } else { msg::DefWindowProcW(h, m, a, b) } }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            let p = super::unpack(b);
            let (k, on) = hit(h, p);
            if k < 0 { return 0 }
            if on & (HHT_ONDIVIDER | HHT_ONDIVOPEN) != 0 && style(h) & HDS_NOSIZING == 0 {
                if m == WM_LBUTTONDBLCLK { tell(h, HDN_DIVIDERDBLCLICKW, k, 0, None); return 0 }
                let cx = ALL.with(h, |r| r.all[k as usize].cx).unwrap_or(0);
                if tell(h, HDN_BEGINTRACKW, k, 0, Some(&HdItem { mask: HDI_WIDTH, cx, ..HdItem::default() })) == 0 { ALL.with(h, |r| r.grip = Some((k as usize, p.x, cx))); input::SetCapture(h); }
                return 0
            }
            if m == WM_LBUTTONDBLCLK { tell(h, HDN_ITEMDBLCLICKW, k, 0, None); }
            if style(h) & (HDS_BUTTONS | HDS_DRAGDROP) != 0 { ALL.with(h, |r| r.press = Some((k as usize, p))); input::SetCapture(h); paint::again(h); }
            0
        }
        WM_MOUSEMOVE => {
            let p = super::unpack(b);
            let Some((grip, press, moving)) = ALL.with(h, |r| (r.grip, r.press, r.moving)) else { return 0 };
            if let Some((k, x, cx)) = grip { widen(h, k, (cx + p.x - x).max(0)); return 0 }
            if let Some((k, from)) = press {
                let begin = !moving && style(h) & HDS_DRAGDROP != 0 && (p.x - from.x).abs() > 4 && tell(h, HDN_BEGINDRAG, k as i32, 0, None) == 0;
                if begin || moving { let at = gap(h, p.x).1; ALL.with(h, |r| { r.moving = true; r.at = at; }); paint::again(h); }
                return 0
            }
            let k = hit(h, p).0;
            if ALL.with(h, |r| std::mem::replace(&mut r.hot, k) != k) == Some(true) { paint::again(h); watch_leaving(h); }
            0
        }
        WM_MOUSELEAVE => { ALL.with(h, |r| r.hot = -1); paint::again(h); 0 }
        WM_LBUTTONUP => {
            let p = super::unpack(b);
            let Some((grip, press, moving)) = ALL.with(h, |r| (r.grip.take(), r.press.take(), std::mem::take(&mut r.moving))) else { return 0 };
            if us(|u| u.capture) == h { input::ReleaseCapture(); }
            paint::again(h);
            if let Some((k, _, _)) = grip { let cx = ALL.with(h, |r| r.all.get(k).map_or(0, |o| o.cx)).unwrap_or(0); tell(h, HDN_ENDTRACKW, k as i32, 0, Some(&HdItem { mask: HDI_WIDTH, cx, ..HdItem::default() })); }
            else if let Some((k, _)) = press {
                if moving {
                    let was = ALL.with(h, |r| r.order.iter().position(|x| *x == k)).flatten().unwrap_or(0);
                    let to = gap(h, p.x).0;
                    let to = if to > was { to - 1 } else { to };
                    let it = HdItem { mask: HDI_ORDER, order: to as i32, ..HdItem::default() };
                    if tell(h, HDN_ENDDRAG, k as i32, 0, Some(&it)) == 0 && to != was { change(h, k, &it, true); }
                } else if hit(h, p) == (k as i32, HHT_ONHEADER) && style(h) & HDS_BUTTONS != 0 { tell(h, HDN_ITEMCLICKW, k as i32, 0, None); }
            }
            0
        }
        WM_CAPTURECHANGED => { ALL.with(h, |r| { r.grip = None; r.press = None; r.moving = false; }); paint::again(h); 0 }
        WM_RBUTTONUP => { if note_only(h, NM_RCLICK) == 0 { let p = input::cursor(); msg::send(w(h, |w| w.parent).unwrap_or(0), WM_CONTEXTMENU, h, super::pack(p.x, p.y)); } 0 }

        HDM_GETITEMCOUNT => ALL.with(h, |r| r.all.len() as isize).unwrap_or(-1),
        HDM_INSERTITEMA | HDM_INSERTITEMW => {
            if b == 0 { return -1 }
            let p = b as *const HdItem;
            let mut o = One { image: -1, ..One::default() };
            from(&mut o, p, m == HDM_INSERTITEMW);
            let k = ALL.with(h, |r| {
                let k = a.min(r.all.len());
                r.all.insert(k, o);
                for x in &mut r.order { if *x >= k { *x += 1; } }
                let at = if (*p).mask & HDI_ORDER != 0 { (*p).order.max(0) as usize } else { k };
                r.order.insert(at.min(r.order.len()), k);
                r.tidy();
                k
            }).unwrap_or(0);
            paint::again(h);
            k as isize
        }
        HDM_DELETEITEM => { let ok = ALL.with(h, |r| { if a >= r.all.len() { return false } r.all.remove(a); r.order.retain(|k| *k != a); for x in &mut r.order { if *x > a { *x -= 1; } } true }) == Some(true); paint::again(h); ok as isize }
        HDM_GETITEMA | HDM_GETITEMW => {
            let p = b as *mut HdItem;
            let Some((o, at)) = ALL.with(h, |r| r.all.get(a).map(|o| (o.clone(), r.order.iter().position(|k| *k == a).unwrap_or(0)))).flatten() else { return 0 };
            let k = (*p).mask;
            if k & HDI_WIDTH != 0 { (*p).cx = o.cx; }
            if k & HDI_TEXT != 0 { text_to(o.text.as_deref().unwrap_or(""), (*p).text, (*p).room, m == HDM_GETITEMW); }
            if k & HDI_FORMAT != 0 { (*p).fmt = o.fmt; }
            if k & HDI_LPARAM != 0 { (*p).data = o.data; }
            if k & HDI_BITMAP != 0 { (*p).bitmap = o.bitmap; }
            if k & HDI_IMAGE != 0 { (*p).image = o.image; }
            if k & HDI_ORDER != 0 { (*p).order = at as i32; }
            1
        }
        HDM_SETITEMA | HDM_SETITEMW => (b != 0 && change(h, a, b as *const HdItem, m == HDM_SETITEMW)) as isize,
        HDM_LAYOUT => {
            // (two addresses: the room there is, and where the header's place goes, each as the program has them)
            let q = b as *const usize;
            let (r, p) = (*q as *mut Rect, *q.add(1));
            if r.is_null() || p == 0 { return 0 }
            let n = if style(h) & HDS_HIDDEN != 0 { 0 } else { high(h) };
            let s = *r;
            let d = if old::on() { *(p as *mut [u32; 2]) = [0, 0]; (p + 8) as *mut i32 } else { *(p as *mut [usize; 2]) = [0, 0]; (p + 16) as *mut i32 };
            *(d as *mut [i32; 5]) = [s.l, s.t, s.w(), n, (SWP_NOZORDER | SWP_NOACTIVATE) as i32];
            (*r).t += n;
            1
        }
        HDM_HITTEST => { let p = b as *mut i32; let (k, on) = hit(h, *(p as *const Point)); *p.add(2) = on as i32; *p.add(3) = k; k as isize }
        HDM_GETITEMRECT => { let high = super::size_of(h, false).b; let Some(r) = ALL.with(h, |r| (a < r.all.len()).then(|| r.rect(a, high))).flatten() else { return 0 }; *(b as *mut Rect) = r; 1 }
        HDM_SETIMAGELIST => { if a != 0 { return 0 } let was = ALL.with(h, |r| std::mem::replace(&mut r.images, b as usize)).unwrap_or(0); paint::again(h); was as isize }
        HDM_GETIMAGELIST => ALL.with(h, |r| if a == 0 { r.images as isize } else { 0 }).unwrap_or(0),
        HDM_ORDERTOINDEX => ALL.with(h, |r| r.order.get(a).copied().unwrap_or(a) as isize).unwrap_or(0),
        HDM_GETORDERARRAY => ALL.with(h, |r| { if a > r.order.len() || b == 0 { return 0 } for (i, k) in r.order.iter().enumerate().take(a) { *(b as *mut i32).add(i) = *k as i32; } 1 }).unwrap_or(0),
        HDM_SETORDERARRAY => { let v: Vec<usize> = gdi::slice(b as *const i32, a as i32).iter().map(|k| *k as usize).collect(); let ok = ALL.with(h, |r| { if v.len() != r.all.len() { return false } r.order = v; r.tidy(); true }) == Some(true); paint::again(h); ok as isize }
        HDM_GETUNICODEFORMAT => 1,
        HDM_SETUNICODEFORMAT => 1,
        _ => msg::DefWindowProcW(h, m, a, b),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns_are_where_their_order_says() {
        let mut r = Row { all: [50, 30, 20].map(|cx| One { cx, ..One::default() }).to_vec(), order: vec![2, 0, 7, 2], ..Row::default() };
        r.tidy();
        assert_eq!((r.order.clone(), r.total()), (vec![2, 0, 1], 100));
        assert_eq!((r.rect(2, 9), r.rect(0, 9), r.rect(1, 9)), (Rect::new(0, 0, 20, 9), Rect::new(20, 0, 70, 9), Rect::new(70, 0, 100, 9)));
    }
}
