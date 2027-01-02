//! Strips that hold other parts (ReBarWindow32): rows of bands, each with a handle to take it by, a name and a part of the program's in it.

use super::{exists, images, input, kit::*, look, misc, msg, n::*, paint, us, w, Kept};
use crate::{facts::ui::*, gdi::{self, region::{Point, Rect}}};

/// `head`: how much its handle, picture and name take, when the program says so itself. `r`: where it is; `arrow`: where the double arrow is, when
/// not all of what's in it is seen.
#[derive(Clone, Default)]
struct Band { style: u32, ink: u32, paper: u32, text: String, image: i32, child: usize, least: (i32, i32), cx: i32, back: usize, id: u32, high: i32, most: i32, steps: i32, ideal: i32, data: usize, head: Option<i32>, r: Rect, row: i32, arrow: Rect }
impl Band { fn is(&self, s: u32) -> bool { self.style & s != 0 } }
/// `drag`: which one is being moved, how far from its beginning it was taken, and whether it has moved.
#[derive(Default)]
struct Bar { all: Vec<Band>, font: usize, images: usize, ink: u32, paper: u32, tips: usize, ex: u32, high: i32, rows: Vec<i32>, hot: (i32, u32), drag: Option<(i32, i32, bool)>, busy: bool, width: i32 }
static ALL: Kept<Bar> = Kept::new();
fn style(h: usize) -> u32 { w(h, |w| w.style).unwrap_or(0) }
fn get<T: Default>(h: usize, f: impl FnOnce(&mut Bar) -> T) -> T { ALL.with(h, f).unwrap_or_default() }

fn handle(b: &Band, count: usize) -> bool { !b.is(RBBS_NOGRIPPER) && (b.is(RBBS_GRIPPERALWAYS) || count > 1 && !b.is(RBBS_FIXEDSIZE)) }
/// How much comes before what's in it: the handle, the picture, the name.
fn head(t: &Bar, b: &Band, count: usize) -> i32 {
    if let Some(n) = b.head { return n }
    let mut n = look::scaled(4) + if handle(b, count) { look::scaled(10) } else { 0 };
    if b.image >= 0 && t.images != 0 { n += images::size(t.images).0 + look::scaled(4); }
    if !b.text.is_empty() && !b.is(RBBS_HIDETITLE) { n += font_of(t.font).width(&crate::win::w(&paint::amp(&b.text).0)) + look::scaled(6); }
    n
}
fn least(t: &Bar, b: &Band, count: usize) -> i32 { head(t, b, count) + b.least.0.max(0) + look::scaled(4) }
fn tall(t: &Bar, b: &Band) -> i32 {
    let own = if b.child != 0 { if b.is(RBBS_VARIABLEHEIGHT) { b.high.max(b.least.1) } else { b.least.1 } } else { 0 };
    own.max(if b.text.is_empty() { 0 } else { font_of(t.font).height() }).max(if b.image >= 0 && t.images != 0 { images::size(t.images).1 } else { 0 }) + look::scaled(4)
}

/// Shares a row out: each gets what it asked for, never less than it needs, and the last one that may be another size gets what's left.
/// `v`: what each asks for, what it needs, and whether it stays as it is.
fn share(v: &[(i32, i32, bool)], width: i32) -> Vec<i32> {
    let mut out: Vec<i32> = v.iter().map(|x| x.0.max(x.1)).collect();
    let mut over = out.iter().sum::<i32>() - width;
    for (o, x) in out.iter_mut().zip(v).rev() { if over <= 0 { break } if x.2 { continue } let n = over.min(*o - x.1); *o -= n; over -= n; }
    if over < 0 { if let Some(i) = v.iter().rposition(|x| !x.2) { out[i] -= over; } }
    out
}

/// Where each band is, for so much width.
fn lay(t: &mut Bar, s: u32, width: i32) {
    let shown: Vec<usize> = (0..t.all.len()).filter(|i| !t.all[*i].is(RBBS_HIDDEN)).collect();
    let n = shown.len();
    let mut rows: Vec<Vec<usize>> = Vec::new();
    let mut x = 0;
    for &i in &shown {
        let need = least(t, &t.all[i], n);
        if rows.is_empty() || t.all[i].is(RBBS_BREAK) || x + need > width { rows.push(Vec::new()); x = 0; }
        x += need;
        rows.last_mut().unwrap().push(i);
    }
    let line = if s & RBS_BANDBORDERS != 0 { look::scaled(1).max(1) } else { 0 };
    let same = if s & RBS_VARHEIGHT == 0 { shown.iter().map(|i| tall(t, &t.all[*i])).max().unwrap_or(0) } else { 0 };
    (t.rows, t.width) = (Vec::new(), width);
    let mut y = 0;
    for (k, row) in rows.iter().enumerate() {
        let high = if same > 0 { same } else { row.iter().map(|i| tall(t, &t.all[*i])).max().unwrap_or(0) };
        let asked: Vec<_> = row.iter().map(|i| { let b = &t.all[*i]; (b.cx, least(t, b, n), b.is(RBBS_FIXEDSIZE)) }).collect();
        let mut x = 0;
        for (i, cx) in row.iter().zip(share(&asked, width)) {
            let first = head(t, &t.all[*i], n);
            let b = &mut t.all[*i];
            b.row = k as i32;
            b.r = Rect::new(x, y, x + cx, y + high);
            let z = look::scaled(18);
            b.arrow = if b.is(RBBS_USECHEVRON) && b.child != 0 && b.ideal > cx - first - look::scaled(4) { Rect::new(x + cx - z, y, x + cx, y + high) } else { Rect::default() };
            x += cx;
        }
        t.rows.push(high + line);
        y += high + line;
    }
    t.high = y;
}
/// Where the program's part goes in its band.
fn inside(t: &Bar, b: &Band, count: usize) -> Rect {
    let (l, r) = (b.r.l + head(t, b, count), if b.arrow.empty() { b.r.r - look::scaled(4) } else { b.arrow.l });
    let high = if b.is(RBBS_VARIABLEHEIGHT) { let n = b.r.h() - look::scaled(4); let n = if b.most > 0 { n.min(b.most) } else { n }; if b.steps > 0 && n > b.least.1 { b.least.1 + (n - b.least.1) / b.steps * b.steps } else { n } } else { b.least.1 }.min(b.r.h()).max(0);
    let y = if b.is(RBBS_TOPALIGN) { b.r.t } else { b.r.t + (b.r.h() - high) / 2 };
    Rect::new(l, y, r.max(l), y + high)
}
/// Lays everything out again, puts the parts where they belong, and says when it's another height than it was.
unsafe fn settle(h: usize) {
    if get(h, |t| t.busy) || !exists(h) { return }
    let (s, p, own) = (style(h), w(h, |w| w.parent).unwrap_or(0), w(h, |w| w.rect).unwrap_or_default());
    let around = super::size_of(p, false);
    let alone = s & (CCS_NORESIZE | CCS_NOPARENTALIGN) != 0;
    let edge = own.h() - super::size_of(h, false).h();
    let width = if alone { super::size_of(h, false).r } else { around.r - (own.w() - super::size_of(h, false).w()) };
    let was = get(h, |t| { t.busy = true; let was = t.high; lay(t, s, width); was });
    let high = get(h, |t| t.high);
    if s & CCS_NORESIZE == 0 {
        let (x, y, cx) = if s & CCS_NOPARENTALIGN != 0 { (own.l, own.t, own.w()) } else { (0, match s & 3 { CCS_BOTTOM => around.b - high - edge, CCS_NOMOVEY => own.t, _ => 0 }, around.r) };
        super::place(h, 0, x, y, cx, high + edge, SWP_NOZORDER | SWP_NOACTIVATE);
    }
    let all = get(h, |t| { let n = t.all.iter().filter(|b| !b.is(RBBS_HIDDEN)).count(); t.all.iter().enumerate().map(|(i, b)| (i, b.id, b.child, b.is(RBBS_HIDDEN), inside(t, b, n), b.r)).collect::<Vec<_>>() });
    for (i, id, child, hidden, mut r, band) in all {
        if child == 0 || !exists(child) { continue }
        if hidden { super::show(child, 0); continue }
        // (the program may want it elsewhere in its band)
        #[repr(C)] #[derive(Clone, Copy)] struct Place { i: u32, id: u32, child: Rect, band: Rect }
        let mut x = Place { i: i as u32, id, child: r, band };
        note(h, RBN_CHILDSIZE, &mut x);
        r = x.child;
        // (a field with a list has its list's height in it: that stays)
        let now = w(child, |w| w.rect).unwrap_or_default();
        let cy = if super::class_is(child, "ComboBox") { 0 } else { r.h() };
        let flags = SWP_NOZORDER | SWP_NOACTIVATE;
        if cy == 0 { super::place(child, 0, r.l, r.t + (r.h() - now.h()).max(0) / 2, r.w(), now.h(), flags); } else { super::place(child, 0, r.l, r.t, r.w(), cy, flags); }
        if !w(child, |w| w.is(WS_VISIBLE)).unwrap_or(true) { super::show(child, 8); }
    }
    get(h, |t| t.busy = false);
    if !exists(h) { return }
    paint::again(h);
    if high != was { note_only(h, RBN_HEIGHTCHANGE); }
    if s & RBS_AUTOSIZE != 0 && high != was {
        #[repr(C)] #[derive(Clone, Copy)] struct Sized { changed: i32, target: Rect, now: Rect }
        let r = super::size_of(h, false);
        note(h, RBN_AUTOSIZE, &mut Sized { changed: 1, target: r, now: r });
    }
}

fn hit(h: usize, p: Point) -> (i32, u32) {
    get(h, |t| {
        let n = t.all.iter().filter(|b| !b.is(RBBS_HIDDEN)).count();
        t.all.iter().enumerate().filter(|(_, b)| !b.is(RBBS_HIDDEN)).find(|(_, b)| b.r.has(p.x, p.y)).map(|(i, b)| (i as i32, if b.arrow.has(p.x, p.y) { RBHT_CHEVRON } else if handle(b, n) && p.x < b.r.l + look::scaled(14) { RBHT_GRABBER } else if p.x < b.r.l + head(t, b, n) { RBHT_CAPTION } else { RBHT_CLIENT }))
    }.or(Some((-1, RBHT_NOWHERE)))).unwrap_or((-1, RBHT_NOWHERE))
}

unsafe fn draw(h: usize) {
    let (s0, l, back) = (style(h), look::look(), paint::behind(h));
    let Some((all, font, im, ink, paper, hot, drag)) = ALL.with(h, |t| (t.all.clone(), t.font, t.images, t.ink, t.paper, t.hot, t.drag)) else { return };
    let n = all.iter().filter(|b| !b.is(RBBS_HIDDEN)).count();
    let back = color(paper, back);
    painting(h, font, |d, s, r| {
        s.solid(r, back);
        let fine = look::scaled(1).max(1);
        for (i, b) in all.iter().enumerate().filter(|(_, b)| !b.is(RBBS_HIDDEN)) {
            if color(b.paper, back) != back { s.solid(b.r, color(b.paper, back)); }
            if b.back != 0 { if let Some(x) = gdi::bitmap(b.back) { let mut at = b.r.l; while at < b.r.r && x.w > 0 { let n = x.w.min(b.r.r - at); s.copy(Rect::new(at, b.r.t, at + n, b.r.b), &x, Rect::new(0, 0, n, b.r.h().min(x.h)), 0xcc, &gdi::draw::Ink::Solid(0), None, false); at += x.w; } } }
            let mut x = b.r.l + look::scaled(4);
            if handle(b, n) {
                // (two rows of dots, as on everything one can take and move)
                let (z, lit) = (look::scaled(2).max(2), hot == (i as i32, RBHT_GRABBER) || drag.is_some_and(|k| k.0 == i as i32));
                for k in -2..=2 { for c in 0..2 { let (px, py) = (x + c * z * 2, (b.r.t + b.r.b) / 2 + k * z * 2 - z / 2); s.solid(Rect::new(px, py, px + z, py + z), if lit { l.accent } else { l.dim }); } }
                x += look::scaled(10);
            }
            if b.image >= 0 && im != 0 { let (iw, ih) = images::size(im); images::paint(s, im, b.image, x, (b.r.t + b.r.b - ih) / 2, false); x += iw + look::scaled(4); }
            if !b.text.is_empty() && !b.is(RBBS_HIDETITLE) { line(d, &paint::amp(&b.text).0, Rect::new(x, b.r.t, b.r.l + b.head.unwrap_or(b.r.w()), b.r.b), 0, color(b.ink, color(ink, l.dim))); }
            if !b.arrow.empty() {
                if hot == (i as i32, RBHT_CHEVRON) { s.round(b.arrow.inner(fine, look::scaled(3)), look::fine(5.0), Some(l.hot), None); }
                let m = (b.arrow.t + b.arrow.b) / 2;
                for k in [-1, 1] { let c = (b.arrow.l + b.arrow.r) / 2 + k * look::scaled(2); look::chevron(s, Rect::new(c - look::scaled(4), m - look::scaled(4), c + look::scaled(4), m + look::scaled(4)), 3, l.text); }
            }
            if s0 & RBS_BANDBORDERS != 0 {
                if b.r.r < r.r { s.solid(Rect::new(b.r.r - fine, b.r.t + look::scaled(4), b.r.r, b.r.b - look::scaled(4)), l.line); }
                if b.r.b < r.b { s.solid(Rect::new(r.l, b.r.b, r.r, b.r.b + fine), l.line); }
            }
        }
    })
}

/// The double arrow was pressed: the program shows what didn't fit.
unsafe fn more(h: usize, i: usize, with: isize) {
    let Some((id, data, r)) = get(h, |t| t.all.get(i).map(|b| (b.id, b.data, b.arrow))) else { return };
    #[repr(C)] #[derive(Clone, Copy)] struct More { i: u32, id: u32, data: usize, r: Rect, with: isize }
    note(h, RBN_CHEVRONPUSHED, &mut More { i: i as u32, id, data, r, with });
}
/// What's said about a band that's moved or taken away (NMREBAR).
#[repr(C)] #[derive(Clone, Copy)] struct About { mask: u32, i: u32, style: u32, id: u32, data: usize }
unsafe fn tell(h: usize, code: u32, i: usize) -> isize { let Some((style, id, data)) = get(h, |t| t.all.get(i).map(|b| (b.style, b.id, b.data))) else { return 0 }; note(h, code, &mut About { mask: 7, i: i as u32, style, id, data }) }

/// Another order of the bands. The one that begins the bar never needs to say that it begins a row.
fn reorder(t: &mut Bar, from: usize, to: usize) { let b = t.all.remove(from); t.all.insert(to.min(t.all.len()), b); }
/// As wide as it can be, or as narrow.
fn stretch(h: usize, i: usize, wide: bool, ideal: bool) {
    get(h, |t| {
        let Some(me) = t.all.get(i).cloned() else { return };
        let n = t.all.iter().filter(|b| !b.is(RBBS_HIDDEN)).count();
        let row: Vec<usize> = (0..t.all.len()).filter(|k| !t.all[*k].is(RBBS_HIDDEN) && t.all[*k].row == me.row).collect();
        for k in &row { let need = least(t, &t.all[*k], n); let b = &mut t.all[*k]; if b.is(RBBS_FIXEDSIZE) { continue } b.cx = match (*k == i, wide) { (true, true) if ideal && b.ideal > 0 => need - b.least.0.max(0) + b.ideal, (true, true) => t.width, (false, false) => b.r.w(), _ => need }; }
        // (narrow, the others get what it gives: the one beside it first)
        if !wide && row.len() > 1 { let at = row.iter().position(|k| *k == i).unwrap_or(0); let k = row[if at > 0 { at - 1 } else { 1 }]; t.all[k].cx += me.r.w() - t.all[i].cx; }
    });
}
/// The mouse moves a band: along its row, past another, or into another row.
unsafe fn drag_to(h: usize, p: Point) {
    let Some((i, off, _)) = ALL.with(h, |t| t.drag).flatten() else { return };
    let stays = style(h) & RBS_FIXEDORDER != 0;
    let moved = get(h, |t| {
        let i = i as usize;
        let n = t.all.iter().filter(|b| !b.is(RBBS_HIDDEN)).count();
        let me = t.all[i].clone();
        let row: Vec<usize> = (0..t.all.len()).filter(|k| !t.all[*k].is(RBBS_HIDDEN) && t.all[*k].row == me.row).collect();
        let at = row.iter().position(|k| *k == i).unwrap_or(0);
        let x = p.x - off;
        if p.y < me.r.t && me.row > 0 || p.y >= me.r.b && !(row.len() == 1 && me.row + 1 == t.rows.len() as i32) {
            if stays { return false }
            // Into the row above or below, or one of its own after the last.
            let down = p.y >= me.r.b;
            let next: Vec<usize> = (0..t.all.len()).filter(|k| !t.all[*k].is(RBBS_HIDDEN) && t.all[*k].row == me.row + if down { 1 } else { -1 }).collect();
            // (whoever comes after it in its old row begins that row now)
            if at == 0 { if let Some(k) = row.get(1) { t.all[*k].style |= RBBS_BREAK; } }
            let mut to = next.iter().copied().find(|k| t.all[*k].r.l >= x).or(next.last().map(|k| k + 1)).unwrap_or(t.all.len());
            let first = next.first().is_some_and(|k| *k == to) || next.is_empty();
            if first { if let Some(k) = next.first() { t.all[*k].style &= !RBBS_BREAK; } t.all[i].style |= RBBS_BREAK; } else { t.all[i].style &= !RBBS_BREAK; }
            if to > i { to -= 1; }
            reorder(t, i, to);
            t.drag = Some((to as i32, off, true));
            return true
        }
        // Past the one before it, or the one after it.
        if at > 0 && !stays && x < t.all[row[at - 1]].r.l { let k = row[at - 1]; let b = t.all[k].style & RBBS_BREAK; t.all[k].style &= !RBBS_BREAK; t.all[i].style = t.all[i].style & !RBBS_BREAK | b; reorder(t, i, k); t.drag = Some((k as i32, off, true)); return true }
        if let Some(&k) = row.get(at + 1).filter(|k| !stays && x > t.all[**k].r.l + look::scaled(20)) { let b = t.all[i].style & RBBS_BREAK; t.all[i].style &= !RBBS_BREAK; t.all[k].style = t.all[k].style & !RBBS_BREAK | b; reorder(t, i, k); t.drag = Some((k as i32, off, true)); return true }
        // Otherwise the ones before it get wider or narrower.
        if at == 0 { return false }
        for k in &row { t.all[*k].cx = t.all[*k].r.w(); }
        let mut by = x - me.r.l;
        if by < 0 {
            for k in row[..at].iter().rev() { if t.all[*k].is(RBBS_FIXEDSIZE) { continue } let n = (t.all[*k].r.w() - least(t, &t.all[*k], n)).min(-by); t.all[*k].cx -= n; t.all[i].cx += n; by += n; if by == 0 { break } }
        } else {
            let Some(before) = row[..at].iter().rev().copied().find(|k| !t.all[*k].is(RBBS_FIXEDSIZE)) else { return false };
            for k in &row[at..] { if t.all[*k].is(RBBS_FIXEDSIZE) { continue } let n = (t.all[*k].r.w() - least(t, &t.all[*k], n)).min(by); t.all[*k].cx -= n; t.all[before].cx += n; by -= n; if by == 0 { break } }
        }
        true
    });
    if moved { get(h, |t| if let Some(d) = &mut t.drag { d.2 = true; }); settle(h); }
}
unsafe fn dropped(h: usize) {
    let Some((i, _, moved)) = get(h, |t| t.drag.take()) else { return };
    tell(h, RBN_ENDDRAG, i as usize);
    if !exists(h) { return }
    if moved { note_only(h, RBN_LAYOUTCHANGED); } else if style(h) & RBS_DBLCLKTOGGLE == 0 { toggle(h, i as usize); }
    paint::again(h);
}
/// A click on the handle: as wide as it can be, and back.
unsafe fn toggle(h: usize, i: usize) {
    let wide = get(h, |t| { let n = t.all.iter().filter(|b| !b.is(RBBS_HIDDEN)).count(); t.all.get(i).is_some_and(|b| b.r.w() > least(t, b, n) + look::scaled(8)) });
    stretch(h, i, !wide, true);
    settle(h);
    note_only(h, RBN_LAYOUTCHANGED);
}

/// REBARBANDINFO: size 0, which 4, style 8, colors 12 and 16, text 24 and its room 32, picture 36, what's in it 40, least 48 and 52, how wide 56, picture behind
/// 64, number 72, heights 76, 80 and 84, ideal 88, the program's own 96, what comes before 104, the arrow's place 108 and how it is 124.
unsafe fn from(h: usize, b: &mut Band, p: *const u8, two: bool) {
    let d = |o: usize| (p.add(o) as *const i32).read_unaligned();
    let q = |o: usize| (p.add(o) as *const usize).read_unaligned();
    // (the oldest programs' is shorter: what isn't there isn't read)
    let m = d(4) as u32 & if d(0) as usize <= if crate::old::on() { 60 } else { 88 } { !(RBBIM_IDEALSIZE | RBBIM_LPARAM | RBBIM_HEADERSIZE) } else { u32::MAX };
    if m & RBBIM_STYLE != 0 { b.style = d(8) as u32; }
    if m & RBBIM_COLORS != 0 { (b.ink, b.paper) = (d(12) as u32, d(16) as u32); }
    if m & RBBIM_TEXT != 0 { b.text = text_at(q(24), two); }
    if m & RBBIM_IMAGE != 0 { b.image = d(36); }
    if m & RBBIM_CHILD != 0 {
        let (was, new) = (b.child, q(40));
        if was != new { if was != 0 && exists(was) { super::show(was, 0); } b.child = new; if new != 0 && exists(new) { super::show(new, 0); if w(new, |w| w.parent) != Some(h) { misc::SetParent(new, h); } } }
    }
    if m & RBBIM_CHILDSIZE != 0 { b.least = (d(48), d(52)); if b.is(RBBS_VARIABLEHEIGHT) { (b.high, b.most, b.steps) = (d(76), d(80), d(84)); } }
    if m & RBBIM_SIZE != 0 { b.cx = d(56); }
    if m & RBBIM_BACKGROUND != 0 { b.back = q(64); }
    if m & RBBIM_ID != 0 { b.id = d(72) as u32; }
    if m & RBBIM_IDEALSIZE != 0 { b.ideal = d(88); }
    if m & RBBIM_LPARAM != 0 { b.data = q(96); }
    if m & RBBIM_HEADERSIZE != 0 { b.head = (d(104) >= 0).then(|| d(104)); }
}
unsafe fn into(b: &Band, before: i32, p: *mut u8, two: bool) {
    let put = |o: usize, v: i32| (p.add(o) as *mut i32).write_unaligned(v);
    let long = |o: usize, v: usize| (p.add(o) as *mut usize).write_unaligned(v);
    let m = *(p.add(4) as *const u32);
    if m & RBBIM_STYLE != 0 { put(8, b.style as i32); }
    if m & RBBIM_COLORS != 0 { put(12, b.ink as i32); put(16, b.paper as i32); }
    if m & RBBIM_TEXT != 0 { text_to(&b.text, *(p.add(24) as *const usize), *(p.add(32) as *const i32), two); }
    if m & RBBIM_IMAGE != 0 { put(36, b.image); }
    if m & RBBIM_CHILD != 0 { long(40, b.child); }
    if m & RBBIM_CHILDSIZE != 0 { put(48, b.least.0); put(52, b.least.1); if b.is(RBBS_VARIABLEHEIGHT) { put(76, b.high); put(80, b.most); put(84, b.steps); } }
    if m & RBBIM_SIZE != 0 { put(56, if b.r.empty() { b.cx } else { b.r.w() }); }
    if m & RBBIM_BACKGROUND != 0 { long(64, b.back); }
    if m & RBBIM_ID != 0 { put(72, b.id as i32); }
    if m & RBBIM_IDEALSIZE != 0 { put(88, b.ideal); }
    if m & RBBIM_LPARAM != 0 { long(96, b.data); }
    if m & RBBIM_HEADERSIZE != 0 { put(104, before); }
    if m & RBBIM_CHEVRONLOCATION != 0 { (p.add(108) as *mut Rect).write_unaligned(b.arrow); }
    if m & RBBIM_CHEVRONSTATE != 0 { put(124, if b.arrow.empty() { 0x8000 } else { 0 }); }
}

pub unsafe extern "win64" fn rebar(h: usize, m: u32, a: usize, b: isize) -> isize {
    if m == WM_NCCREATE { ALL.put(h, Bar { ink: USUAL, paper: USUAL, hot: (-1, 0), ..Bar::default() }); w(h, |w| { w.style &= !WS_BORDER; w.style |= WS_CLIPCHILDREN | WS_CLIPSIBLINGS; }); return msg::DefWindowProcW(h, m, a, b) }
    if !ALL.has(h) { return msg::DefWindowProcW(h, m, a, b) }
    let parent = w(h, |w| w.parent).unwrap_or(0);
    let count = || get(h, |t| t.all.len());
    match m {
        WM_NCDESTROY => { ALL.take(h); 0 }
        // What the parts in it say is meant for the program's window.
        WM_COMMAND | WM_NOTIFY | WM_DRAWITEM | WM_MEASUREITEM | WM_COMPAREITEM | WM_DELETEITEM | WM_VKEYTOITEM | WM_CHARTOITEM | WM_CTLCOLORMSGBOX..=WM_CTLCOLORSTATIC | WM_HSCROLL | WM_VSCROLL => msg::send(parent, m, a, b),
        WM_SIZE => { settle(h); 0 }
        WM_ERASEBKGND => 1,
        WM_PAINT => { draw(h); 0 }
        WM_STYLECHANGED | WM_ENABLE => { settle(h); 0 }
        WM_SETFONT => { get(h, |t| t.font = a); settle(h); 0 }
        WM_GETFONT => get(h, |t| t.font) as isize,
        WM_SETCURSOR if b & 0xffff == HTCLIENT as isize && a == h => {
            let (p, o) = (input::cursor(), super::origin(h));
            let on = hit(h, Point { x: p.x - o.x, y: p.y - o.y }).1;
            if on != RBHT_GRABBER && get(h, |t| t.drag).is_none() { return msg::DefWindowProcW(h, m, a, b) }
            input::SetCursor(super::res::standard_cursor(32646));
            1
        }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            let p = super::unpack(b);
            let (i, on) = hit(h, p);
            if on == RBHT_CHEVRON { more(h, i as usize, 0); return 0 }
            if !matches!(on, RBHT_GRABBER | RBHT_CAPTION) { return 0 }
            if m == WM_LBUTTONDBLCLK { if style(h) & RBS_DBLCLKTOGGLE != 0 { toggle(h, i as usize); } return 0 }
            if get(h, |t| t.all[i as usize].is(RBBS_FIXEDSIZE)) || tell(h, RBN_BEGINDRAG, i as usize) != 0 || !exists(h) { return 0 }
            input::SetCapture(h);
            get(h, |t| t.drag = Some((i, p.x - t.all[i as usize].r.l, false)));
            paint::again(h);
            0
        }
        WM_MOUSEMOVE => {
            let p = super::unpack(b);
            if let Some((i, off, moved)) = get(h, |t| t.drag) { let from = get(h, |t| t.all[i as usize].r); if moved || (p.x - off - from.l).abs() > look::scaled(3) || p.y < from.t || p.y >= from.b { drag_to(h, p); } return 0 }
            let now = hit(h, p);
            if get(h, |t| std::mem::replace(&mut t.hot, now)) != now { paint::again(h); watch_leaving(h); }
            0
        }
        WM_MOUSELEAVE => { get(h, |t| t.hot = (-1, 0)); paint::again(h); 0 }
        WM_LBUTTONUP => { if us(|u| u.capture) == h { input::ReleaseCapture(); } 0 }
        WM_CAPTURECHANGED => { dropped(h); 0 }

        RB_INSERTBANDA | RB_INSERTBANDW => {
            let mut x = Band { image: -1, ink: USUAL, paper: USUAL, ..Band::default() };
            from(h, &mut x, b as _, m == RB_INSERTBANDW);
            get(h, |t| { let i = if a as i32 == -1 { t.all.len() } else { a.min(t.all.len()) }; t.all.insert(i, x); });
            settle(h);
            1
        }
        RB_SETBANDINFOA | RB_SETBANDINFOW => {
            let Some(mut x) = get(h, |t| t.all.get(a).cloned()) else { return 0 };
            from(h, &mut x, b as _, m == RB_SETBANDINFOW);
            get(h, |t| if let Some(o) = t.all.get_mut(a) { *o = x; });
            settle(h);
            1
        }
        RB_GETBANDINFOA | RB_GETBANDINFOW => { let Some((x, n)) = get(h, |t| { let n = t.all.iter().filter(|b| !b.is(RBBS_HIDDEN)).count(); t.all.get(a).map(|b| (b.clone(), head(t, b, n))) }) else { return 0 }; into(&x, n, b as _, m == RB_GETBANDINFOW); 1 }
        RB_DELETEBAND => {
            if a >= count() { return 0 }
            tell(h, RBN_DELETINGBAND, a);
            let x = get(h, |t| (a < t.all.len()).then(|| t.all.remove(a)));
            let Some(x) = x else { return 0 };
            if x.child != 0 && exists(x.child) { super::show(x.child, 0); }
            note(h, RBN_DELETEDBAND, &mut About { mask: 7, i: a as u32, style: x.style, id: x.id, data: x.data });
            settle(h);
            1
        }
        RB_GETBANDCOUNT => count() as isize,
        RB_GETROWCOUNT => get(h, |t| t.rows.len()) as isize,
        RB_GETROWHEIGHT => get(h, |t| t.all.get(a).and_then(|b| t.rows.get(b.row as usize)).copied().unwrap_or(0)) as isize,
        RB_GETBARHEIGHT => get(h, |t| t.high) as isize,
        RB_IDTOINDEX => get(h, |t| t.all.iter().position(|b| b.id == a as u32).map_or(-1, |i| i as i32)) as isize,
        RB_GETRECT => { let Some(r) = get(h, |t| t.all.get(a).map(|b| b.r)) else { return 0 }; *(b as *mut Rect) = r; 1 }
        RB_HITTEST => { let p = b as *mut i32; let (i, on) = hit(h, *(p as *const Point)); *p.add(2) = on as i32; *p.add(3) = i; i as isize }
        RB_SHOWBAND => { let ok = get(h, |t| t.all.get_mut(a).map(|x| if b != 0 { x.style &= !RBBS_HIDDEN } else { x.style |= RBBS_HIDDEN })).is_some(); settle(h); ok as isize }
        RB_MOVEBAND => { let ok = get(h, |t| { let ok = a < t.all.len() && (b as usize) < t.all.len(); if ok { reorder(t, a, b as usize); } ok }); settle(h); ok as isize }
        RB_MAXIMIZEBAND => { stretch(h, a, true, b != 0); settle(h); 0 }
        RB_MINIMIZEBAND => { stretch(h, a, false, false); settle(h); 0 }
        RB_SETBANDWIDTH => { let ok = get(h, |t| t.all.get_mut(a).map(|x| x.cx = b as i32)).is_some(); settle(h); ok as isize }
        RB_PUSHCHEVRON => { more(h, a, b); 0 }
        RB_SIZETORECT => { let r = *(b as *const Rect); super::place(h, 0, r.l, r.t, r.w(), r.h(), SWP_NOZORDER | SWP_NOACTIVATE); settle(h); 1 }
        RB_BEGINDRAG => { let p = if b as u32 == u32::MAX { let (p, o) = (input::cursor(), super::origin(h)); Point { x: p.x - o.x, y: p.y - o.y } } else { super::unpack(b) }; if a < count() { get(h, |t| t.drag = Some((a as i32, p.x - t.all[a].r.l, false))); } 0 }
        RB_DRAGMOVE => { let p = if b as u32 == u32::MAX { let (p, o) = (input::cursor(), super::origin(h)); Point { x: p.x - o.x, y: p.y - o.y } } else { super::unpack(b) }; drag_to(h, p); 0 }
        RB_ENDDRAG => { get(h, |t| t.drag = None); paint::again(h); 0 }
        RB_GETBANDBORDERS => { let n = get(h, |t| { let n = t.all.iter().filter(|b| !b.is(RBBS_HIDDEN)).count(); t.all.get(a).map_or(0, |b| head(t, b, n)) }); let e = look::scaled(2); *(b as *mut Rect) = Rect::new(n, e, look::scaled(4), e); 0 }
        RB_GETBANDMARGINS => { let e = look::scaled(2); *(b as *mut Rect) = Rect::new(look::scaled(4), look::scaled(4), e, e); 0 }

        // (REBARINFO: size, which, its pictures)
        RB_GETBARINFO => { let p = b as *mut u8; if *(p.add(4) as *const u32) & RBIM_IMAGELIST != 0 { *(p.add(8) as *mut usize) = get(h, |t| t.images); } 1 }
        RB_SETBARINFO => { let p = b as *const u8; if *(p.add(4) as *const u32) & RBIM_IMAGELIST != 0 { let v = *(p.add(8) as *const usize); get(h, |t| t.images = v); settle(h); } 1 }
        RB_SETBKCOLOR => { let was = get(h, |t| std::mem::replace(&mut t.paper, b as u32)); paint::again(h); was as isize }
        RB_GETBKCOLOR => get(h, |t| t.paper) as isize,
        RB_SETTEXTCOLOR => { let was = get(h, |t| std::mem::replace(&mut t.ink, b as u32)); paint::again(h); was as isize }
        RB_GETTEXTCOLOR => get(h, |t| t.ink) as isize,
        RB_SETTOOLTIPS => { get(h, |t| t.tips = a); 0 }
        RB_GETTOOLTIPS => get(h, |t| t.tips) as isize,
        RB_SETEXTENDEDSTYLE => get(h, |t| { let k = if a == 0 { u32::MAX } else { a as u32 }; let was = t.ex; t.ex = was & !k | b as u32 & k; was }) as isize,
        RB_GETEXTENDEDSTYLE => get(h, |t| t.ex) as isize,
        RB_SETPARENT => { if exists(a) { misc::SetParent(h, a); settle(h); } parent as isize }
        RB_SETUNICODEFORMAT | RB_GETUNICODEFORMAT => 1,
        _ => msg::DefWindowProcW(h, m, a, b),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_is_shared_out() {
        // all fit: the last one gets what's left
        assert_eq!(share(&[(100, 40, false), (50, 20, false)], 300), [100, 200]);
        // too little: the last gives first, and nobody less than it needs
        assert_eq!(share(&[(100, 40, false), (150, 20, false)], 150), [100, 50]);
        assert_eq!(share(&[(100, 40, false), (150, 20, false)], 90), [70, 20]);
        assert_eq!(share(&[(100, 40, false), (150, 20, false)], 10), [40, 20]);
        // one that stays as it is
        assert_eq!(share(&[(100, 40, false), (50, 50, true)], 300), [250, 50]);
        assert_eq!(share(&[(10, 40, false)], 300), [300]);
    }

    #[test]
    fn bands_go_to_the_next_row_when_they_must() {
        let b = |style, cx| Band { style: style | RBBS_NOGRIPPER, least: (look::scaled(80), look::scaled(20)), cx, image: -1, head: Some(0), ..Band::default() };
        let mut t = Bar { all: vec![b(0, 100), b(0, 100), b(RBBS_BREAK, 50), b(RBBS_HIDDEN, 50), b(0, 50)], ..Bar::default() };
        lay(&mut t, 0, look::scaled(400));
        assert_eq!(t.all.iter().map(|b| b.row).collect::<Vec<_>>(), [0, 0, 1, 0, 1]);
        assert_eq!((t.rows.len(), t.all[1].r.r, t.all[2].r.l, t.all[4].r.r), (2, look::scaled(400), 0, look::scaled(400)));
        lay(&mut t, 0, look::scaled(100));
        assert_eq!(t.rows.len(), 4);
    }
}
