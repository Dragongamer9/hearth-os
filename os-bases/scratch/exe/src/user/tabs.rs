//! Tabs (SysTabControl32): one of several pages is in front, and its name joins the frame around the page. Also as a row of buttons.

use super::{images, input, kit::*, look, msg, n::*, paint, us, w, Kept};
use crate::{facts::ui::*, gdi::{draw::mix, region::{Point, Rect}}};

#[derive(Clone, Default)]
struct One { text: String, image: i32, data: usize, state: u32, r: Rect, row: i32 }
/// `from`: the first one that's seen, when they don't all fit beside each other. `high`, `least`, `fixed`: what the program said about their size.
#[derive(Default)]
struct Tabs { all: Vec<One>, cur: i32, font: usize, images: usize, hot: i32, from: i32, fits: bool, rows: i32, row: i32, pad: Option<(i32, i32)>, fixed: Option<(i32, i32)>, least: i32, ex: u32, tips: usize, arrow: i32 }
static ALL: Kept<Tabs> = Kept::new();

fn style(h: usize) -> u32 { w(h, |w| w.style).unwrap_or(0) }
fn get<T: Default>(h: usize, f: impl FnOnce(&mut Tabs) -> T) -> T { ALL.with(h, f).unwrap_or_default() }
fn buttons(s: u32) -> bool { s & TCS_BUTTONS != 0 }
/// Where the two arrows are, when not all fit.
fn arrows(h: usize) -> [Rect; 2] { let (r, high, low) = (super::size_of(h, false), get(h, |t| t.row), style(h) & TCS_BOTTOM != 0); let (z, y) = (look::scaled(24), if low { r.b - high } else { 0 }); [Rect::new(r.r - z * 2, y, r.r - z, y + high), Rect::new(r.r - z, y, r.r, y + high)] }

/// How wide each wants to be, and then where they are: in one row, or in as many as it takes.
fn lay(h: usize) {
    let (r, s) = (super::size_of(h, false), style(h));
    get(h, |t| {
        let f = font_of(t.font);
        let (iw, ih) = if t.images != 0 { images::size(t.images) } else { (0, 0) };
        let (px, py) = t.pad.unwrap_or((look::scaled(12), look::scaled(6)));
        t.row = match t.fixed { Some((_, y)) if y > 0 => y, _ => f.height().max(ih) + py * 2 + look::scaled(1) };
        let wide: Vec<i32> = t.all.iter().map(|o| if s & TCS_FIXEDWIDTH != 0 { t.fixed.map_or(look::scaled(96), |x| x.0) } else { let im = if o.image >= 0 && iw > 0 { iw + if o.text.is_empty() { 0 } else { look::scaled(6) } } else { 0 }; (f.width(&crate::win::w(&paint::amp(&o.text).0)) + im + px * 2).max(if t.least > 0 { t.least } else { look::scaled(42) }) }).collect();
        let gap = if buttons(s) { look::scaled(4) } else { 0 };
        let total: i32 = wide.iter().sum::<i32>() + gap * (wide.len() as i32 - 1).max(0);
        let edge = if buttons(s) { 0 } else { look::scaled(2) };
        t.rows = 1;
        if s & TCS_MULTILINE != 0 && total > r.w() {
            let (mut x, mut row) = (edge, 0);
            for (o, n) in t.all.iter_mut().zip(&wide) { if x > edge && x + n > r.w() - edge { row += 1; x = edge; } o.row = row; o.r = Rect::new(x, 0, x + n, t.row); x += n + gap; }
            t.rows = row + 1;
            // (each row is as wide as the page, and the one with the page in front is next to it)
            if s & TCS_RAGGEDRIGHT == 0 { for k in 0..t.rows { let n = t.all.iter().filter(|o| o.row == k).count() as i32; let end = t.all.iter().filter(|o| o.row == k).map(|o| o.r.r).max().unwrap_or(0); let (more, mut i) = (r.w() - edge - end, 0); for o in t.all.iter_mut().filter(|o| o.row == k) { o.r.l += more * i / n.max(1); i += 1; o.r.r += more * i / n.max(1); } } }
            let front = t.all.get(t.cur.max(0) as usize).map_or(0, |o| o.row);
            let rows = t.rows;
            for o in &mut t.all { let k = if buttons(s) { o.row } else { rows - 1 - (front - o.row).rem_euclid(rows) }; let y = k * (t.row + gap); (o.r.t, o.r.b) = (y, y + t.row); }
            t.fits = true;
            t.from = 0;
        } else {
            t.fits = total + edge <= r.w();
            if t.fits { t.from = 0; }
            t.from = t.from.clamp(0, (t.all.len() as i32 - 1).max(0));
            let mut x = edge - wide.iter().take(t.from as usize).map(|n| n + gap).sum::<i32>();
            for (o, n) in t.all.iter_mut().zip(&wide) { o.row = 0; o.r = Rect::new(x, 0, x + n, t.row); x += n + gap; }
        }
        if s & TCS_BOTTOM != 0 { let high = t.rows * t.row; for o in &mut t.all { o.r = o.r.moved(0, r.b - high); } }
    });
}
/// How high all the rows are together.
fn strip(h: usize) -> i32 { let s = style(h); get(h, |t| t.rows.max(1) * t.row + if buttons(s) { look::scaled(4) * t.rows.max(1) } else { 0 }) }
unsafe fn settle(h: usize) { lay(h); paint::again(h); }

fn hit(h: usize, p: Point) -> (i32, u32) {
    if !get(h, |t| t.fits) && arrows(h).iter().any(|r| r.has(p.x, p.y)) { return (-1, TCHT_NOWHERE) }
    get(h, |t| {
        let im = if t.images != 0 { images::size(t.images).0 } else { 0 };
        t.all.iter().position(|o| o.r.has(p.x, p.y)).map(|i| (i as i32, if im > 0 && t.all[i].image >= 0 && p.x < t.all[i].r.l + look::scaled(12) + im { TCHT_ONITEMICON } else { TCHT_ONITEMLABEL }))
    }.or(Some((-1, TCHT_NOWHERE)))).unwrap_or((-1, TCHT_NOWHERE))
}

unsafe fn draw(h: usize) {
    let (s0, focus, l) = (style(h), us(|u| u.focus) == h, look::look());
    let Some((all, cur, font, im, hot, fits, arrow)) = ALL.with(h, |t| (t.all.clone(), t.cur, t.font, t.images, t.hot, t.fits, t.arrow)) else { return };
    let (back, off, high, low) = (paint::behind(h), s0 & WS_DISABLED != 0, strip(h), s0 & TCS_BOTTOM != 0);
    painting(h, font, |d, s, r| {
        s.solid(r, back);
        let edge = look::fine(1.0).max(1.0);
        let page = if low { Rect::new(r.l, r.t, r.r, r.b - high + look::scaled(1)) } else { Rect::new(r.l, r.t + high - look::scaled(1), r.r, r.b) };
        if !buttons(s0) && page.h() > look::scaled(6) { s.round(page, look::fine(8.0), None, Some((l.line, edge))); }
        let (id, parent) = w(h, |w| (w.id, w.parent)).unwrap_or_default();
        for (i, o) in all.iter().enumerate() {
            let on = i as i32 == cur;
            let mut q = o.r;
            if q.r <= 0 || q.l >= r.r { continue }
            if s0 & TCS_OWNERDRAWFIXED != 0 { let x = super::button::Draw { kind: 101, id: id as u32, item: i as u32, action: 1, state: on as u32 | ((on && focus) as u32) << 4, h, dc: d, r: q, data: o.data }; msg::send(parent, WM_DRAWITEM, id, &x as *const super::button::Draw as isize); continue }
            let ink;
            if buttons(s0) {
                let round = look::fine(8.0);
                if on || o.state & TCIS_BUTTONPRESSED != 0 { s.round(q, round, Some(l.select), None); ink = l.on_select; } else { if hot == i as i32 && !off { s.round(q, round, Some(l.hot), None); } else if s0 & TCS_FLATBUTTONS == 0 { s.round(q, round, Some(mix(back, l.button, 150)), None); } ink = l.text; }
            } else if on {
                // (it's the page itself that comes up here: no line between them)
                let (round, k) = (look::fine(8.0), look::scaled(10));
                let paper = mix(back, l.hot, if l.dark { 130 } else { 90 });
                let whole = if low { Rect::new(q.l, q.t - k, q.r, q.b - look::scaled(1)) } else { Rect::new(q.l, q.t + look::scaled(1), q.r, q.b + k) };
                let mut part = s.clone();
                part.clip = crate::gdi::region::and_one(&s.clip, &(if low { Rect::new(q.l, page.b - look::scaled(1), q.r, q.b) } else { Rect::new(q.l, q.t, q.r, page.t + look::scaled(1)) }).moved(s.x, s.y));
                part.round(whole, round, Some(paper), Some((l.line, edge)));
                let n = look::scaled(3).max(2);
                let y = if low { q.b - n - look::scaled(3) } else { q.b - n - look::scaled(2) };
                s.round(Rect::new(q.l + look::scaled(12), y, q.r - look::scaled(12), y + n), 9.0, Some(if off { l.dim } else { l.accent }), None);
                ink = l.text;
            } else {
                if hot == i as i32 && !off { s.round(q.inner(look::scaled(2), look::scaled(3)), look::fine(6.0), Some(l.hot), None); }
                ink = if o.state & TCIS_HIGHLIGHTED != 0 { l.accent } else { l.dim };
            }
            if on && focus && input::cues() { s.round(q.inner(look::scaled(3), look::scaled(4)), look::fine(5.0), None, Some((l.text, edge))); }
            let (iw, ih) = if im != 0 && o.image >= 0 { images::size(im) } else { (0, 0) };
            let n = font_of(font).width(&crate::win::w(&paint::amp(&o.text).0));
            let whole = n + if iw > 0 { iw + if n > 0 { look::scaled(6) } else { 0 } } else { 0 };
            q.l += ((q.w() - whole) / 2).max(look::scaled(4));
            if iw > 0 { images::paint(s, im, o.image, q.l, (q.t + q.b - ih) / 2, off); q.l += iw + look::scaled(6); }
            gdi_line(d, &o.text, Rect::new(q.l, q.t, (q.l + n + look::scaled(2)).min(o.r.r - look::scaled(2)), q.b - if on && !buttons(s0) { look::scaled(1) } else { 0 }), if off { l.line } else { ink });
        }
        if !fits { for (i, a) in arrows(h).into_iter().enumerate() { s.solid(a, back); if arrow == i as i32 { s.round(a.inner(look::scaled(2), look::scaled(4)), look::fine(5.0), Some(l.hot), None); } look::chevron(s, a, if i == 0 { 2 } else { 3 }, l.text); } }
    })
}
/// (a name here may have an underlined letter)
fn gdi_line(d: usize, t: &str, r: Rect, ink: u32) { unsafe { crate::gdi::SetTextColor(d, crate::gdi::draw::swap(ink)); } paint::text_in(d, t, &mut { r }, 0x8024); }

/// Brings a page to the front. `by_hand`: a click or a key did it, and the program is told (and may say no).
unsafe fn pick(h: usize, i: i32, by_hand: bool) -> i32 {
    let (was, n) = get(h, |t| (t.cur, t.all.len() as i32));
    if i == was || i >= n { return was }
    if by_hand && note_only(h, TCN_SELCHANGING) != 0 { return was }
    get(h, |t| t.cur = i);
    lay(h);
    // (it has to be seen)
    if i >= 0 && !get(h, |t| t.fits) { loop { let end = arrows(h)[0].l; let (q, from) = get(h, |t| (t.all.get(i as usize).map_or(Rect::default(), |o| o.r), t.from)); if i < from { get(h, |t| t.from = i); } else if q.r > end && from < i { get(h, |t| t.from += 1); } else { break } lay(h); } }
    paint::again(h);
    if by_hand { note_only(h, TCN_SELCHANGE); }
    was
}
unsafe fn from(o: &mut One, p: *const TcItem, two: bool) {
    let m = (*p).mask;
    if m & TCIF_TEXT != 0 { o.text = text_at((*p).text, two); }
    if m & TCIF_IMAGE != 0 { o.image = (*p).image; }
    if m & TCIF_PARAM != 0 { o.data = (*p).data; }
    if m & TCIF_STATE != 0 { o.state = o.state & !(*p).which | (*p).state & (*p).which; }
}

pub unsafe extern "win64" fn tabs(h: usize, m: u32, a: usize, b: isize) -> isize {
    if m == WM_NCCREATE { ALL.put(h, Tabs { cur: -1, hot: -1, arrow: -1, rows: 1, fits: true, ..Tabs::default() }); w(h, |w| w.style |= WS_CLIPSIBLINGS); return msg::DefWindowProcW(h, m, a, b) }
    if !ALL.has(h) { return msg::DefWindowProcW(h, m, a, b) }
    let s = style(h);
    match m {
        WM_NCDESTROY => { ALL.take(h); 0 }
        WM_SIZE | WM_STYLECHANGED => { settle(h); 0 }
        WM_ERASEBKGND => 1,
        WM_PAINT => { draw(h); 0 }
        WM_ENABLE => { paint::again(h); 0 }
        WM_SETFONT => { get(h, |t| t.font = a); settle(h); 0 }
        WM_GETFONT => get(h, |t| t.font as isize),
        WM_GETDLGCODE => if buttons(s) { DLGC_WANTARROWS as isize } else { (DLGC_WANTARROWS | DLGC_WANTCHARS) as isize },
        // (what lies over the page is others': a click there isn't ours)
        WM_NCHITTEST => { let (o, p) = (super::origin(h), super::unpack(b)); let q = Point { x: p.x - o.x, y: p.y - o.y }; if hit(h, q).0 >= 0 || !get(h, |t| t.fits) && arrows(h).iter().any(|r| r.has(q.x, q.y)) { HTCLIENT as isize } else { HTTRANSPARENT as isize } }
        WM_SETFOCUS | WM_KILLFOCUS => { paint::again(h); note_only(h, if m == WM_SETFOCUS { NM_SETFOCUS } else { NM_KILLFOCUS }); 0 }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            let p = super::unpack(b);
            if !get(h, |t| t.fits) { if let Some(k) = arrows(h).iter().position(|r| r.has(p.x, p.y)) { get(h, |t| t.from = (t.from + if k == 0 { -1 } else { 1 }).clamp(0, (t.all.len() as i32 - 1).max(0))); settle(h); return 0 } }
            let i = hit(h, p).0;
            if i >= 0 {
                let same = get(h, |t| t.cur) == i;
                if s & TCS_FOCUSNEVER == 0 && (same || s & TCS_FOCUSONBUTTONDOWN != 0) { input::focus(h); }
                pick(h, i, true);
            }
            note_only(h, NM_CLICK);
            0
        }
        WM_RBUTTONUP => { if note_only(h, NM_RCLICK) == 0 { let p = input::cursor(); msg::send(w(h, |w| w.parent).unwrap_or(0), WM_CONTEXTMENU, h, super::pack(p.x, p.y)); } 0 }
        WM_MOUSEMOVE => { let p = super::unpack(b); let i = hit(h, p).0; let k = if get(h, |t| t.fits) { -1 } else { arrows(h).iter().position(|r| r.has(p.x, p.y)).map_or(-1, |k| k as i32) }; if get(h, |t| std::mem::replace(&mut t.hot, i) != i || std::mem::replace(&mut t.arrow, k) != k) { paint::again(h); watch_leaving(h); } 0 }
        WM_MOUSELEAVE => { get(h, |t| (t.hot, t.arrow) = (-1, -1)); paint::again(h); 0 }
        WM_MOUSEWHEEL => { if !get(h, |t| t.fits) { let n = (a as u32 >> 16) as i16; get(h, |t| t.from = (t.from - n.signum() as i32).clamp(0, (t.all.len() as i32 - 1).max(0))); settle(h); } 0 }
        WM_KEYDOWN => {
            note(h, TCN_KEYDOWN, &mut [a as u16, 0, 0]);
            let (cur, n) = get(h, |t| (t.cur, t.all.len() as i32));
            let to = match a as u32 { VK_LEFT | VK_UP => cur - 1, VK_RIGHT | VK_DOWN => cur + 1, VK_HOME => 0, VK_END => n - 1, _ => return 0 };
            if (0..n).contains(&to) { pick(h, to, true); }
            0
        }

        TCM_GETIMAGELIST => get(h, |t| t.images) as isize,
        TCM_SETIMAGELIST => { let was = get(h, |t| std::mem::replace(&mut t.images, b as usize)); settle(h); was as isize }
        TCM_GETITEMCOUNT => get(h, |t| t.all.len()) as isize,
        TCM_INSERTITEMA | TCM_INSERTITEMW => {
            let mut o = One { image: -1, ..One::default() };
            from(&mut o, b as _, m == TCM_INSERTITEMW);
            let i = get(h, |t| { let i = a.min(t.all.len()); t.all.insert(i, o); if t.cur < 0 { t.cur = 0; } else if t.cur >= i as i32 { t.cur += 1; } i });
            settle(h);
            i as isize
        }
        TCM_DELETEITEM => { let ok = get(h, |t| { if a >= t.all.len() { return false } t.all.remove(a); if t.cur == a as i32 { t.cur = -1; } else if t.cur > a as i32 { t.cur -= 1; } true }); settle(h); ok as isize }
        TCM_DELETEALLITEMS => { get(h, |t| { t.all.clear(); t.cur = -1; t.from = 0; }); settle(h); 1 }
        TCM_GETITEMA | TCM_GETITEMW => {
            let p = b as *mut TcItem;
            let Some(o) = get(h, |t| t.all.get(a).cloned()) else { return 0 };
            let k = (*p).mask;
            if k & TCIF_TEXT != 0 { text_to(&o.text, (*p).text, (*p).room, m == TCM_GETITEMW); }
            if k & TCIF_IMAGE != 0 { (*p).image = o.image; }
            if k & TCIF_PARAM != 0 { (*p).data = o.data; }
            if k & TCIF_STATE != 0 { (*p).state = o.state & (*p).which; }
            1
        }
        TCM_SETITEMA | TCM_SETITEMW => { let ok = get(h, |t| t.all.get_mut(a).map(|o| from(o, b as _, m == TCM_SETITEMW))).is_some(); settle(h); ok as isize }
        TCM_GETITEMRECT => { let Some(r) = get(h, |t| t.all.get(a).map(|o| o.r)) else { return 0 }; *(b as *mut Rect) = r; 1 }
        TCM_GETCURSEL => get(h, |t| t.cur) as isize,
        TCM_SETCURSEL => pick(h, a as i32, false) as isize,
        TCM_GETCURFOCUS => get(h, |t| t.cur) as isize,
        TCM_SETCURFOCUS => { if buttons(s) { pick(h, a as i32, false); } else { pick(h, a as i32, true); } 0 }
        TCM_HITTEST => { let p = b as *mut i32; let (i, on) = hit(h, *(p as *const Point)); *p.add(2) = on as i32; i as isize }
        TCM_ADJUSTRECT => {
            let r = b as *mut Rect;
            let (n, e) = (strip(h), look::scaled(4));
            let (top, low) = if s & TCS_BOTTOM != 0 { (e, n + e) } else { (n + e, e) };
            *r = if a != 0 { Rect::new((*r).l - e, (*r).t - top, (*r).r + e, (*r).b + low) } else { Rect::new((*r).l + e, (*r).t + top, (*r).r - e, (*r).b - low) };
            0
        }
        TCM_SETITEMSIZE => { let p = super::unpack(b); let was = get(h, |t| { let o = t.all.first().map_or((0, t.row), |o| (o.r.w(), o.r.h())); t.fixed = Some((p.x, p.y)); o }); settle(h); super::pack(was.0, was.1) }
        TCM_SETPADDING => { let p = super::unpack(b); get(h, |t| t.pad = Some((p.x, p.y))); settle(h); 0 }
        TCM_SETMINTABWIDTH => { let was = get(h, |t| std::mem::replace(&mut t.least, (b as i32).max(0))); settle(h); was as isize }
        TCM_GETROWCOUNT => get(h, |t| t.rows) as isize,
        TCM_GETTOOLTIPS => get(h, |t| t.tips) as isize,
        TCM_SETTOOLTIPS => { get(h, |t| t.tips = a); 0 }
        TCM_HIGHLIGHTITEM => { let ok = get(h, |t| t.all.get_mut(a).map(|o| if b & 0xffff != 0 { o.state |= TCIS_HIGHLIGHTED } else { o.state &= !TCIS_HIGHLIGHTED })).is_some(); paint::again(h); ok as isize }
        TCM_DESELECTALL => { get(h, |t| for o in &mut t.all { o.state &= !TCIS_BUTTONPRESSED; }); paint::again(h); 0 }
        TCM_GETEXTENDEDSTYLE => get(h, |t| t.ex) as isize,
        TCM_SETEXTENDEDSTYLE => get(h, |t| { let k = if a == 0 { u32::MAX } else { a as u32 }; let was = t.ex; t.ex = was & !k | b as u32 & k; was }) as isize,
        TCM_REMOVEIMAGE => { get(h, |t| for o in &mut t.all { if o.image == a as i32 { o.image = -1; } else if o.image > a as i32 { o.image -= 1; } }); let im = get(h, |t| t.images); images::ImageList_Remove(im, a as i32); settle(h); 0 }
        TCM_SETITEMEXTRA | TCM_SETUNICODEFORMAT | TCM_GETUNICODEFORMAT => 1,
        _ => msg::DefWindowProcW(h, m, a, b),
    }
}
