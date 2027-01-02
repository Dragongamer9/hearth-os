//! Lists with columns, small pictures or big ones (SysListView32). Its columns are the header's; its rows are kept here, or asked for one by one when the
//! program keeps them itself (LVS_OWNERDATA).

use super::{header, images, input, kit::*, look, msg, n::*, paint, scroll, us, w, Bar, Create, Kept, Named};
use crate::{facts::ui::*, gdi::{self, draw::mix, region::{Point, Rect}}, win::*};

/// `words`: each column's text and picture; none means the program is asked. `at`: where a big picture was put, when it was.
#[derive(Clone, Default)]
struct Item { words: Vec<(Option<String>, i32)>, data: usize, indent: i32, group: i32, at: Option<(i32, i32)> }
/// What the mouse went down on: where, on which, and whether the others are let go of only when it comes up again (it may be the beginning of a drag).
#[derive(Clone, Copy)]
struct Press { at: Point, item: i32, later: bool, right: bool }
struct List {
    items: Vec<Item>, states: Vec<u32>, cols: Vec<i32>, head: usize, font: usize, big: usize, small: usize, marks: usize, back: u32, ink: u32, paper: u32, ex: u32, view: u32, top: i32, sx: i32, sy: i32, row: i32, wide: i32, space: (i32, i32), anchor: i32,
    asked: u32, press: Option<Press>, hot: i32, busy: bool, field: (usize, i32), typed: (String, u32), tips: usize,
}
static ALL: Kept<List> = Kept::new();
const DATA: u32 = LVS_OWNERDATA;
fn u(t: &str) -> Vec<u16> { crate::win::w(t) }

fn style(h: usize) -> u32 { w(h, |w| w.style).unwrap_or(0) }
fn get<T: Default>(h: usize, f: impl FnOnce(&mut List) -> T) -> T { ALL.with(h, f).unwrap_or_default() }
fn count(h: usize) -> i32 { get(h, |l| l.states.len() as i32) }
fn report(l: &List) -> bool { l.view == LV_VIEW_DETAILS }
fn icons(l: &List) -> bool { l.view == LV_VIEW_ICON }
fn head_high(h: usize, l: &List) -> i32 { if report(l) && l.head != 0 && style(h) & LVS_NOCOLUMNHEADER == 0 { header::high(l.head) } else { 0 } }

// ---- what the program is asked
/// A row's text and picture in a column, and how far it's set in; from here, or from the program.
unsafe fn said(h: usize, i: i32, sub: i32, want: u32) -> (String, i32, i32) {
    let data = style(h) & DATA != 0;
    let Some((own, lp, indent)) = ALL.with(h, |l| if data { (i < l.states.len() as i32).then_some(((None, I_IMAGECALLBACK as i32), 0, 0)) } else { l.items.get(i as usize).map(|x| (x.words.get(sub as usize).cloned().unwrap_or((Some(String::new()), if sub == 0 { I_IMAGECALLBACK as i32 } else { I_IMAGENONE as i32 })), x.data, x.indent)) }).flatten() else { return Default::default() };
    let mut need = 0;
    if want & LVIF_TEXT != 0 && own.0.is_none() { need |= LVIF_TEXT; }
    if want & LVIF_IMAGE != 0 && own.1 == I_IMAGECALLBACK as i32 && (data || sub == 0) { need |= LVIF_IMAGE; }
    if want & LVIF_INDENT != 0 && (data || indent == I_INDENTCALLBACK as i32) && sub == 0 { need |= LVIF_INDENT; }
    let (mut text, mut image, mut set_in) = (own.0.unwrap_or_default(), if own.1 == I_IMAGECALLBACK as i32 { -1 } else { own.1 }, indent.max(0));
    if need != 0 {
        let two = wide_around(h);
        let mut room = [0u16; 1024];
        let mut it = LvItem { mask: need, item: i, sub, text: room.as_mut_ptr() as usize, room: 1024, image: -1, data: lp, ..LvItem::default() };
        note(h, if two { LVN_GETDISPINFOW } else { LVN_GETDISPINFOA }, &mut it);
        if need & LVIF_TEXT != 0 { text = text_at(it.text, two); }
        if need & LVIF_IMAGE != 0 { image = it.image; }
        if need & LVIF_INDENT != 0 { set_in = it.indent.max(0); }
    }
    (text, image, set_in)
}
/// How a row is: what's kept here, and what the program said it keeps itself (LVM_SETCALLBACKMASK).
unsafe fn state_of(h: usize, i: i32) -> u32 {
    let Some((own, asked)) = ALL.with(h, |l| l.states.get(i as usize).map(|s| (*s, l.asked))).flatten() else { return 0 };
    if asked == 0 { return own }
    let data = get(h, |l| l.items.get(i as usize).map_or(0, |x| x.data));
    let mut it = LvItem { mask: LVIF_STATE, item: i, which: asked, data, ..LvItem::default() };
    note(h, if wide_around(h) { LVN_GETDISPINFOW } else { LVN_GETDISPINFOA }, &mut it);
    own & !asked | it.state & asked
}
fn data_of(h: usize, i: i32) -> usize { get(h, |l| l.items.get(i as usize).map_or(0, |x| x.data)) }

// ---- where everything is
/// How big one is in the views that aren't rows with columns.
fn cell(l: &List) -> (i32, i32) {
    let f = font_of(l.font);
    match l.view {
        LV_VIEW_ICON => { let (iw, ih) = if l.big != 0 { images::size(l.big) } else { (0, 0) }; let (a, b) = l.space; (if a > 0 { a } else { iw + look::scaled(43) }.max(look::scaled(40)), if b > 0 { b } else { ih + f.height() * 2 + look::scaled(16) }) }
        LV_VIEW_TILE => { let (iw, ih) = if l.big != 0 { images::size(l.big) } else { (0, 0) }; (iw + look::scaled(170), ih.max(f.height() * 2) + look::scaled(12)) }
        _ => (if l.wide > 0 { l.wide } else { look::scaled(150) }, l.row),
    }
}
/// Where the `i`th is, not counting how far things are scrolled, in a place `r` big.
fn spot(l: &List, i: i32, r: &Rect) -> Rect {
    let (cx, cy) = cell(l);
    if let Some((x, y)) = l.items.get(i as usize).and_then(|x| x.at).filter(|_| icons(l)) { let side = (cx - if l.big != 0 { images::size(l.big).0 } else { 0 }) / 2; return Rect::new(x - side, y - look::scaled(6), x - side + cx, y - look::scaled(6) + cy) }
    let (x, y) = if l.view == LV_VIEW_LIST { let n = (r.h() / cy.max(1)).max(1); (i / n * cx, i % n * cy) } else { let n = (r.w() / cx.max(1)).max(1); (i % n * cx, i / n * cy) };
    Rect::new(x, y, x + cx, y + cy)
}
struct Seen { all: Rect, icon: Rect, label: Rect, mark: Rect }
/// A row's (or a picture's) parts as they are on the window now. `text`: the first column's, and `set_in`: how far that is from the left.
fn parts(h: usize, i: i32, text: &str, set_in: i32) -> Seen {
    let client = super::size_of(h, false);
    get(h, |l| {
        let (gap, f) = (look::scaled(4), font_of(l.font));
        let mark = if l.marks != 0 { images::size(l.marks).0 } else if l.ex & LVS_EX_CHECKBOXES != 0 { look::scaled(16) } else { 0 };
        let n = f.width(&u(text));
        if report(l) {
            let (hh, places) = (head_high(h, l), header::places(l.head));
            let y = hh + (i - l.top) * l.row;
            let (a, b) = places.first().map_or((0, client.r), |p| (p.0, p.1));
            let all = Rect::new(-l.sx, y, header::total(l.head).max(if places.is_empty() { client.r } else { 0 }) - l.sx, y + l.row);
            let (iw, ih) = if l.small != 0 { images::size(l.small) } else { (0, 0) };
            let mut x = a - l.sx + gap + set_in * iw.max(look::scaled(16));
            let m = Rect::new(x, y + (l.row - mark) / 2, x + mark, y + (l.row + mark) / 2);
            if mark > 0 { x += mark + gap; }
            let icon = Rect::new(x, y + (l.row - ih) / 2, x + iw, y + (l.row + ih) / 2);
            if iw > 0 { x += iw + gap; }
            return Seen { all, icon, label: Rect::new(x, y, (b - l.sx).max(x), y + l.row), mark: m }
        }
        let q = spot(l, i, &client).moved(-l.sx, -l.sy);
        if icons(l) {
            let (iw, ih) = if l.big != 0 { images::size(l.big) } else { (0, 0) };
            let x = (q.l + q.r - iw) / 2;
            let icon = Rect::new(x, q.t + look::scaled(6), x + iw, q.t + look::scaled(6) + ih);
            let wide = q.w() - gap * 2;
            let lines = if style(h) & LVS_NOLABELWRAP == 0 && n > wide { 2 } else { 1 };
            let tw = (n + gap * 2).min(q.w());
            let (c, y) = ((q.l + q.r) / 2, icon.b + gap);
            return Seen { all: q, icon, label: Rect::new(c - tw / 2, y, c - tw / 2 + tw, y + f.height() * lines + gap), mark: Rect::new(icon.l - mark - gap / 2, icon.b - mark, icon.l - gap / 2, icon.b) }
        }
        let im = if l.view == LV_VIEW_TILE { l.big } else { l.small };
        let (iw, ih) = if im != 0 { images::size(im) } else { (0, 0) };
        let mut x = q.l + gap;
        let m = Rect::new(x, (q.t + q.b - mark) / 2, x + mark, (q.t + q.b + mark) / 2);
        if mark > 0 { x += mark + gap; }
        let icon = Rect::new(x, (q.t + q.b - ih) / 2, x + iw, (q.t + q.b + ih) / 2);
        if iw > 0 { x += iw + gap; }
        Seen { all: q, icon, label: Rect::new(x, q.t, (x + n + gap * 2).min(q.r), q.b), mark: m }
    })
}
impl Default for Seen { fn default() -> Seen { Seen { all: Rect::default(), icon: Rect::default(), label: Rect::default(), mark: Rect::default() } } }
unsafe fn seen(h: usize, i: i32) -> Seen { let (t, _, n) = said(h, i, 0, LVIF_TEXT | LVIF_INDENT); parts(h, i, &t, n) }

/// Rows that fit, and how far down and across everything goes; the bars follow.
unsafe fn settle(h: usize) {
    if get(h, |l| std::mem::replace(&mut l.busy, true)) { return }
    // (a bar that comes takes room, and that can bring the other)
    for _ in 0..3 {
        let r = super::size_of(h, false);
        let (v, u) = get(h, |l| {
            let n = l.states.len() as i32;
            if report(l) {
                let (hh, total) = (head_high(h, l), header::total(l.head));
                let fit = ((r.h() - hh) / l.row.max(1)).max(1);
                l.top = l.top.clamp(0, (n - fit).max(0));
                l.sx = l.sx.clamp(0, (total - r.w()).max(0));
                l.sy = 0;
                return (Bar { max: (n - 1).max(0), page: fit, pos: l.top, ..Bar::default() }, Bar { max: (total - 1).max(0), page: r.w().max(1), pos: l.sx, ..Bar::default() })
            }
            let mut all = Rect::default();
            // (without places of their own the last ones say how far it goes)
            let (cx, _) = cell(l);
            let first = if icons(l) && l.items.iter().any(|x| x.at.is_some()) { 0 } else { (n - 1 - (r.w() / cx.max(1)).max(r.h() / l.row.max(1)).max(1)).max(0) };
            for i in first..n { all = all.or(&spot(l, i, &r)); }
            l.top = 0;
            l.sx = l.sx.clamp(0, (all.r - r.w()).max(0));
            l.sy = l.sy.clamp(0, (all.b - r.h()).max(0));
            if l.view == LV_VIEW_LIST { l.sy = 0; l.sx -= l.sx % cx.max(1); } else if !l.items.iter().any(|x| x.at.is_some()) { l.sx = 0; all.r = all.r.min(r.w()); }
            (Bar { max: (all.b - 1).max(0), page: r.h().max(1), pos: l.sy, ..Bar::default() }, Bar { max: (all.r - 1).max(0), page: r.w().max(1), pos: l.sx, ..Bar::default() })
        });
        if style(h) & LVS_NOSCROLL == 0 { scroll::set(h, 1, 7, v, true); scroll::set(h, 0, 7, u, true); }
        if super::size_of(h, false) == r { break }
    }
    let r = super::size_of(h, false);
    let (hd, hh, sx, rep) = get(h, |l| (l.head, head_high(h, l), l.sx, report(l)));
    if hd != 0 { super::place(hd, 0, -sx, 0, (header::total(hd)).max(r.w() + sx), hh, SWP_NOZORDER | SWP_NOACTIVATE); let want = rep && hh > 0; if want != w(hd, |w| w.style & WS_VISIBLE != 0).unwrap_or(false) { super::show(hd, if want { 8 } else { 0 }); } }
    get(h, |l| l.busy = false);
    paint::again(h);
}
unsafe fn measure(h: usize) { get(h, |l| { let (a, b) = (if l.small != 0 { images::size(l.small).1 } else { 0 }, if l.marks != 0 { images::size(l.marks).1 } else if l.ex & LVS_EX_CHECKBOXES != 0 { look::scaled(16) } else { 0 }); l.row = row_for(l.font, a.max(b), 8); }); }
unsafe fn make_head(h: usize) -> usize {
    let had = get(h, |l| l.head);
    if had != 0 { return had }
    let (s, inst) = (style(h), w(h, |w| w.inst).unwrap_or(0));
    let hd = super::create(Create { ex: WS_EX_NOPARENTNOTIFY, class: Named::Text("SysHeader32".into()), text: Vec::new(), style: WS_CHILD | HDS_HORZ | HDS_FULLDRAG | if s & LVS_NOSORTHEADER == 0 { HDS_BUTTONS } else { 0 }, x: 0, y: 0, w: 10, h: 10, parent: h, menu: 0, inst, with: 0 });
    let font = get(h, |l| { l.head = hd; l.font });
    msg::send(hd, WM_SETFONT, font, 0);
    hd
}
/// As wide as the longest text of a column that's here (or of those on the window, when the program keeps them).
unsafe fn widest(h: usize, sub: i32, with_title: bool) -> i32 {
    let (n, top, data, font, hd) = (count(h), get(h, |l| l.top), style(h) & DATA != 0, get(h, |l| l.font), get(h, |l| l.head));
    let f = font_of(font);
    let fit = super::size_of(h, false).h() / get(h, |l| l.row).max(1) + 1;
    let (a, b) = if data { (top, (top + fit).min(n)) } else { (0, n) };
    let mut most = if with_title { f.width(&u(&header::title(hd, sub.max(0) as usize))) + look::scaled(20) } else { 0 };
    for i in a..b {
        let (t, im, set_in) = said(h, i, sub, LVIF_TEXT | LVIF_IMAGE | LVIF_INDENT);
        let before = if sub == 0 { let p = parts(h, i, &t, set_in); p.label.l - p.all.l } else { let (small, ex) = get(h, |l| (l.small, l.ex)); look::scaled(6) + if im >= 0 && small != 0 && ex & LVS_EX_SUBITEMIMAGES != 0 { images::size(small).0 + look::scaled(4) } else { 0 } };
        most = most.max(before + f.width(&u(&t)) + look::scaled(8));
    }
    most
}

// ---- what's picked
unsafe fn told(h: usize, code: u32, i: i32, new: u32, old: u32, changed: u32) -> isize { note(h, code, &mut NmList { item: i, new, old, changed, data: data_of(h, i), ..NmList::default() }) }
/// Changes how a row is, if the program lets us.
unsafe fn mark(h: usize, i: i32, new: u32, which: u32) -> bool {
    let Some(was) = ALL.with(h, |l| l.states.get(i as usize).copied()).flatten() else { return false };
    let now = was & !which | new & which;
    if now == was { return true }
    if told(h, LVN_ITEMCHANGING, i, now, was, LVIF_STATE) != 0 { return false }
    // (only one has the focus, and in a list for one only one is picked)
    if now & !was & LVIS_FOCUSED != 0 { let o = get(h, |l| l.states.iter().position(|s| s & LVIS_FOCUSED != 0)); if let Some(o) = o.filter(|o| *o as i32 != i) { mark(h, o as i32, 0, LVIS_FOCUSED); } }
    if now & !was & LVIS_SELECTED != 0 && style(h) & LVS_SINGLESEL != 0 { let o = get(h, |l| l.states.iter().position(|s| s & LVIS_SELECTED != 0)); if let Some(o) = o.filter(|o| *o as i32 != i) { mark(h, o as i32, 0, LVIS_SELECTED); } }
    get(h, |l| if let Some(s) = l.states.get_mut(i as usize) { *s = now; });
    paint::again(h);
    told(h, LVN_ITEMCHANGED, i, now, was, LVIF_STATE);
    true
}
/// Every row at once: one the program keeps itself is told only once.
unsafe fn mark_all(h: usize, new: u32, which: u32) {
    if style(h) & DATA == 0 { for i in 0..count(h) { mark(h, i, new, which); } return }
    let any = get(h, |l| { let mut any = false; for s in &mut l.states { let n = *s & !which | new & which; any |= n != *s; *s = n; } any });
    if any { paint::again(h); told(h, LVN_ITEMCHANGED, -1, new & which, !new & which, LVIF_STATE); }
}
fn focused(h: usize) -> i32 { get(h, |l| l.states.iter().position(|s| s & LVIS_FOCUSED != 0).map_or(-1, |i| i as i32)) }
fn next_picked(h: usize, from: i32) -> i32 { get(h, |l| l.states.iter().enumerate().skip((from + 1).max(0) as usize).find(|s| s.1 & LVIS_SELECTED != 0).map_or(-1, |s| s.0 as i32)) }
/// Picks a row the way a click or an arrow does, with the keys that are held.
unsafe fn pick(h: usize, i: i32, ctrl: bool, shift: bool, by_key: bool) {
    let many = style(h) & LVS_SINGLESEL == 0;
    let anchor = get(h, |l| l.anchor).max(0);
    if many && shift {
        let (a, b) = (anchor.min(i), anchor.max(i));
        if !ctrl { let others = get(h, |l| l.states.iter().enumerate().filter(|s| s.1 & LVIS_SELECTED != 0 && !(a..=b).contains(&(s.0 as i32))).map(|s| s.0 as i32).collect::<Vec<_>>()); for o in others { mark(h, o, 0, LVIS_SELECTED); } }
        for k in a..=b { mark(h, k, LVIS_SELECTED, LVIS_SELECTED); }
        mark(h, i, LVIS_FOCUSED, LVIS_FOCUSED);
    } else if many && ctrl {
        if by_key { mark(h, i, LVIS_FOCUSED, LVIS_FOCUSED); } else { let on = get(h, |l| l.states.get(i as usize).map_or(0, |s| s & LVIS_SELECTED)); mark(h, i, LVIS_FOCUSED | (LVIS_SELECTED & !on), LVIS_FOCUSED | LVIS_SELECTED); get(h, |l| l.anchor = i); }
    } else {
        only(h, i);
        mark(h, i, LVIS_FOCUSED | LVIS_SELECTED, LVIS_FOCUSED | LVIS_SELECTED);
        get(h, |l| l.anchor = i);
    }
}
/// Lets go of every other.
unsafe fn only(h: usize, i: i32) { let others = get(h, |l| l.states.iter().enumerate().filter(|s| s.1 & LVIS_SELECTED != 0 && s.0 as i32 != i).map(|s| s.0 as i32).collect::<Vec<_>>()); if style(h) & DATA != 0 && others.len() > 1 { mark_all(h, 0, LVIS_SELECTED); } else { for o in others { mark(h, o, 0, LVIS_SELECTED); } } }
/// Scrolls until it's seen.
unsafe fn show(h: usize, i: i32, partly: bool) {
    let r = super::size_of(h, false);
    get(h, |l| {
        if report(l) { let fit = ((r.h() - head_high(h, l)) / l.row.max(1)).max(1); if i < l.top { l.top = i; } else if i >= l.top + fit + partly as i32 { l.top = i - fit + 1; } return }
        let q = spot(l, i, &r);
        if q.t < l.sy { l.sy = q.t; } else if q.b > l.sy + r.h() { l.sy = q.b - r.h(); }
        if q.l < l.sx { l.sx = q.l; } else if q.r > l.sx + r.w() { let (cx, _) = cell(l); l.sx = if l.view == LV_VIEW_LIST { (q.r - r.w() + cx - 1) / cx.max(1) * cx } else { q.r - r.w() }; }
    });
    settle(h);
}

// ---- what's under a point
unsafe fn hit(h: usize, p: Point) -> (i32, u32, i32) {
    let r = super::size_of(h, false);
    let n = count(h);
    let (rep, hh, top, row, full, hd, sx) = get(h, |l| (report(l), head_high(h, l), l.top, l.row, l.ex & LVS_EX_FULLROWSELECT != 0, l.head, l.sx));
    let out = if p.x < 0 { LVHT_TOLEFT } else if p.x >= r.r { LVHT_TORIGHT } else { 0 } | if p.y < 0 { LVHT_ABOVE } else if p.y >= r.b { LVHT_BELOW } else { 0 };
    if out != 0 { return (-1, out, 0) }
    let i = if rep { if p.y < hh { return (-1, LVHT_NOWHERE, 0) } top + (p.y - hh) / row.max(1) } else {
        let q = Point { x: p.x + sx, y: p.y + get(h, |l| l.sy) };
        get(h, |l| { let (cx, cy) = cell(l); if l.items.iter().any(|x| x.at.is_some()) { return Some((0..n).rev().find(|i| spot(l, *i, &r).has(q.x, q.y)).unwrap_or(-1)) } let i = if l.view == LV_VIEW_LIST { q.x / cx.max(1) * (r.h() / cy.max(1)).max(1) + q.y / cy.max(1) } else { q.y / cy.max(1) * (r.w() / cx.max(1)).max(1) + q.x / cx.max(1) }; Some(if spot(l, i, &r).has(q.x, q.y) { i } else { -1 }) }).unwrap_or(-1)
    };
    if i < 0 || i >= n { return (-1, LVHT_NOWHERE, 0) }
    let s = seen(h, i);
    let sub = if rep { header::places(hd).iter().position(|c| p.x + sx >= c.0 && p.x + sx < c.1) } else { Some(0) };
    let on = if s.mark.has(p.x, p.y) && !s.mark.empty() { LVHT_ONITEMSTATEICON } else if s.icon.has(p.x, p.y) { LVHT_ONITEMICON } else {
        let text = font_of(get(h, |l| l.font)).width(&u(&said(h, i, 0, LVIF_TEXT).0)) + look::scaled(8);
        if Rect::new(s.label.l, s.label.t, s.label.r.min(s.label.l + text), s.label.b).has(p.x, p.y) { LVHT_ONITEMLABEL } else if rep && full && p.x < s.all.r { LVHT_ONITEMLABEL } else { LVHT_NOWHERE }
    };
    (i, on, sub.map_or(-1, |s| s as i32))
}

// ---- drawing
unsafe fn draw(h: usize) {
    let (s0, focus, l, client, n) = (style(h), us(|u| u.focus) == h, look::look(), super::size_of(h, false), count(h));
    let Some((font, big, small, marks, back, ink, paper, ex, view, top, row, hd, hot, drawer)) = ALL.with(h, |x| (x.font, x.big, x.small, x.marks, x.back, x.ink, x.paper, x.ex, x.view, x.top, x.row, x.head, x.hot, s0 & LVS_OWNERDRAWFIXED != 0)) else { return };
    let (rep, off) = (view == LV_VIEW_DETAILS, s0 & WS_DISABLED != 0);
    let hh = get(h, |x| head_high(h, x));
    let places = if rep { header::places(hd) } else { Vec::new() };
    let order = if rep { header::order(hd) } else { Vec::new() };
    if s0 & DATA != 0 && n > 0 { let fit = if rep { (client.h() - hh) / row.max(1) + 1 } else { n }; note(h, LVN_ODCACHEHINT, &mut [if rep { top } else { 0 }, (if rep { top + fit } else { n }).min(n) - 1]); }
    painting(h, font, |d, s, r| {
        let ground = color(back, l.field);
        s.solid(r, ground);
        let whole = note(h, NM_CUSTOMDRAW, &mut DrawnList { d: Drawn { stage: CDDS_PREPAINT, dc: d, r, ..Drawn::default() }, ink, paper, ..DrawnList::default() }) as u32;
        if whole & CDRF_SKIPDEFAULT != 0 { return }
        if rep && ex & LVS_EX_GRIDLINES != 0 {
            for c in &places { let x = c.1 - get(h, |x| x.sx) - 1; s.solid(Rect::new(x, hh, x + 1, r.b), mix(ground, l.line, 150)); }
            let mut y = hh + row - 1;
            while y < r.b { s.solid(Rect::new(0, y, r.r, y + 1), mix(ground, l.line, 150)); y += row; }
        }
        // (only those that are on the window)
        for i in if rep { top..n.min(top + (r.h() - hh) / row.max(1) + 1) } else { 0..n } {
            if !rep { let q = get(h, |x| spot(x, i, &client).moved(-x.sx, -x.sy)); if q.b <= 0 || q.t >= r.b || q.r <= 0 || q.l >= r.r { continue } }
            let (text, image, set_in) = said(h, i, 0, LVIF_TEXT | LVIF_IMAGE | LVIF_INDENT);
            let p = parts(h, i, &text, set_in);
            let state = state_of(h, i);
            let (mut on, has) = (state & LVIS_SELECTED != 0, state & LVIS_FOCUSED != 0);
            if drawer && rep { let (id, parent) = w(h, |w| (w.id, w.parent)).unwrap_or_default(); let x = super::button::Draw { kind: 102, id: id as u32, item: i as u32, action: 1, state: on as u32 | (has as u32) << 4, h, dc: d, r: p.all, data: data_of(h, i) }; msg::send(parent, WM_DRAWITEM, id, &x as *const super::button::Draw as isize); continue }
            let usual = (if ink == NONE { USUAL } else { ink }, if paper == NONE { NONE } else { paper });
            let mut c = DrawnList { d: Drawn { stage: CDDS_ITEMPREPAINT, dc: d, r: p.all, spec: i as usize, state: if on { CDIS_SELECTED } else { 0 } | if has && focus { CDIS_FOCUS } else { 0 } | if hot == i { CDIS_HOT } else { 0 }, data: data_of(h, i) }, ink: usual.0, paper: usual.1, ..DrawnList::default() };
            let before = gdi::dc(d).map_or(0, |d| d.font);
            let own = if whole & CDRF_NOTIFYITEMDRAW != 0 { note(h, NM_CUSTOMDRAW, &mut c) as u32 } else { 0 };
            if own & CDRF_SKIPDEFAULT == 0 {
                // (a program that says it isn't picked wants to show that its own way)
                on &= c.d.state & CDIS_SELECTED != 0;
                let (row_ink, row_paper) = (c.ink, c.paper);
                let full = rep && ex & LVS_EX_FULLROWSELECT != 0;
                let shown = on && (focus || s0 & LVS_SHOWSELALWAYS != 0);
                let pill = if full { Rect::new(p.all.l + look::scaled(2), p.all.t + 1, p.all.r.min(r.r.max(p.all.l + look::scaled(4))) - look::scaled(2), p.all.b - 1) } else if view == LV_VIEW_ICON { p.all.inner(look::scaled(2), look::scaled(1)) } else if rep { let t = font_of(font).width(&u(&text)) + look::scaled(8); Rect::new(p.label.l - look::scaled(3), p.label.t + 1, p.label.r.min(p.label.l + t), p.label.b - 1) } else { Rect::new(p.all.l + look::scaled(1), p.all.t + 1, if view == LV_VIEW_TILE { p.all.r - look::scaled(4) } else { p.label.r }, p.all.b - 1) };
                let plain = color(row_paper, ground);
                if plain != ground && !shown { s.solid(if full || !rep { p.all } else { p.label }, plain); }
                let round = look::fine(if view == LV_VIEW_ICON { 8.0 } else { 5.0 });
                let fill = if shown { Some(if focus { l.select } else { l.hot }) } else if state & LVIS_DROPHILITED != 0 { Some(l.select) } else if hot == i && !off { Some(mix(plain, l.hot, 140)) } else { None };
                if let Some(f) = fill { s.round(pill, round, Some(f), None); }
                if has && focus && input::cues() { s.round(pill, round, None, Some((l.text, look::fine(1.0).max(1.0)))); }
                let usual_ink = |k: u32| if off { l.dim } else if shown && focus { l.on_select } else { color(k, l.text) };
                // its mark: a check, or one of the program's own pictures
                let m = state >> 12 & 15;
                if m > 0 { if marks != 0 { images::paint(s, marks, m as i32 - 1, p.mark.l, p.mark.t, false); } else if ex & LVS_EX_CHECKBOXES != 0 { super::button::tick(s, p.mark, (m == 2) as u32, off); } }
                let im = if matches!(view, LV_VIEW_ICON | LV_VIEW_TILE) { big } else { small };
                if im != 0 && image >= 0 && (!rep || p.icon.l < p.label.r) { images::paint(s, im, image, p.icon.l, p.icon.t, state & LVIS_CUT != 0); if state & LVIS_OVERLAYMASK != 0 { images::paint_over(s, im, (state & LVIS_OVERLAYMASK) >> 8, p.icon.l, p.icon.t); } }
                if !rep {
                    let k = usual_ink(row_ink);
                    gdi::SetTextColor(d, gdi::draw::swap(k));
                    if view == LV_VIEW_ICON { let two = p.label.h() > font_of(font).height() * 3 / 2; paint::text_in(d, &text, &mut Rect::new(p.label.l + look::scaled(2), p.label.t, p.label.r - look::scaled(2), p.label.b), if two { 0x8811 } else { 0x8821 }); }
                    else if view == LV_VIEW_TILE { let f = font_of(font).height(); let second = said(h, i, 1, LVIF_TEXT).0; let y = (p.all.t + p.all.b - if second.is_empty() { f } else { f * 2 }) / 2; line(d, &text, Rect::new(p.label.l, y, p.all.r - look::scaled(8), y + f), 0, k); line(d, &second, Rect::new(p.label.l, y + f, p.all.r - look::scaled(8), y + f * 2), 0, if shown { k } else { l.dim }); }
                    else { line(d, &text, Rect::new(p.label.l + look::scaled(2), p.label.t, p.label.r, p.label.b), 0, k); }
                } else if places.is_empty() { line(d, &text, p.label, 0, usual_ink(row_ink)); }
                for k in &order {
                    let Some(q) = places.get(*k) else { continue };
                    let sx = get(h, |x| x.sx);
                    let q = (Rect::new(q.0 - sx, p.all.t, q.1 - sx, p.all.b), q.2);
                    if q.0.r <= 0 || q.0.l >= r.r || q.0.w() <= 0 { continue }
                    let sub = *k as i32;
                    let mut e = DrawnList { d: Drawn { stage: CDDS_ITEMPREPAINT | CDDS_SUBITEM, r: q.0, ..c.d }, sub, ink: row_ink, paper: row_paper, ..DrawnList::default() };
                    let theirs = if own & CDRF_NOTIFYSUBITEMDRAW != 0 { note(h, NM_CUSTOMDRAW, &mut e) as u32 } else { 0 };
                    if theirs & CDRF_SKIPDEFAULT != 0 { continue }
                    let sub_paper = color(e.paper, plain);
                    if sub_paper != plain && !(shown && full) { s.solid(q.0, sub_paper); }
                    let side = match q.1 & HDF_JUSTIFYMASK { HDF_RIGHT => 2, HDF_CENTER => 1, _ => 0 };
                    let k = if full || sub == 0 { usual_ink(e.ink) } else if off { l.dim } else { color(e.ink, l.text) };
                    if sub == 0 { line(d, &text, Rect::new(p.label.l, p.label.t, p.label.r - look::scaled(6), p.label.b), 0, k); }
                    else {
                        let (t, im, _) = said(h, i, sub, LVIF_TEXT | if ex & LVS_EX_SUBITEMIMAGES != 0 { LVIF_IMAGE } else { 0 });
                        let mut t_at = Rect::new(q.0.l + look::scaled(6), q.0.t, q.0.r - look::scaled(6), q.0.b);
                        if ex & LVS_EX_SUBITEMIMAGES != 0 && small != 0 && im >= 0 { let z = images::size(small); images::paint(s, small, im, t_at.l, (t_at.t + t_at.b - z.1) / 2, false); t_at.l += z.0 + look::scaled(4); }
                        line(d, &t, t_at, side, k);
                    }
                    if theirs & CDRF_NEWFONT != 0 { gdi::select(d, before); }
                    if theirs & CDRF_NOTIFYPOSTPAINT != 0 { e.d.stage = CDDS_ITEMPOSTPAINT | CDDS_SUBITEM; note(h, NM_CUSTOMDRAW, &mut e); }
                }
            }
            gdi::select(d, before);
            if own & CDRF_NOTIFYPOSTPAINT != 0 { c.d.stage = CDDS_ITEMPOSTPAINT; note(h, NM_CUSTOMDRAW, &mut c); }
        }
        if whole & CDRF_NOTIFYPOSTPAINT != 0 { note(h, NM_CUSTOMDRAW, &mut DrawnList { d: Drawn { stage: CDDS_POSTPAINT, dc: d, r, ..Drawn::default() }, ..DrawnList::default() }); }
    })
}

// ---- its rows
/// LVITEM of the program's into a row. Gives what of it changed.
unsafe fn from(x: &mut Item, p: *const LvItem, two: bool) {
    let (m, sub) = ((*p).mask, (*p).sub.max(0) as usize);
    if m & (LVIF_TEXT | LVIF_IMAGE) != 0 { while x.words.len() <= sub { let k = x.words.len(); x.words.push((Some(String::new()), if k == 0 { 0 } else { I_IMAGENONE as i32 })); } }
    if m & LVIF_TEXT != 0 { x.words[sub].0 = if asks((*p).text) { None } else { Some(text_at((*p).text, two)) }; }
    if m & LVIF_IMAGE != 0 { x.words[sub].1 = (*p).image; }
    if sub > 0 { return }
    if m & LVIF_PARAM != 0 { x.data = (*p).data; }
    if m & LVIF_INDENT != 0 { x.indent = (*p).indent; }
    if m & LVIF_GROUPID != 0 { x.group = (*p).group; }
}
unsafe fn insert(h: usize, p: *const LvItem, two: bool) -> i32 {
    if p.is_null() || style(h) & DATA != 0 || (*p).sub != 0 { return -1 }
    let mut x = Item::default();
    from(&mut x, p, two);
    if x.words.is_empty() { x.words.push((Some(String::new()), 0)); }
    let sorts = style(h) & (LVS_SORTASCENDING | LVS_SORTDESCENDING);
    let (i, font) = get(h, |l| {
        let mut i = ((*p).item.max(0) as usize).min(l.items.len());
        if let (Some(t), true) = (&x.words[0].0, sorts != 0) { let t = t.to_lowercase(); i = l.items.iter().position(|o| { let o = o.words[0].0.as_deref().unwrap_or("").to_lowercase(); if sorts & LVS_SORTASCENDING != 0 { o > t } else { o < t } }).unwrap_or(l.items.len()); }
        let st = if (*p).mask & LVIF_STATE != 0 { (*p).state & (*p).which } else { 0 } & !(LVIS_SELECTED | LVIS_FOCUSED) | if l.ex & LVS_EX_CHECKBOXES != 0 && (*p).which & LVIS_STATEIMAGEMASK == 0 { 1 << 12 } else { 0 };
        l.items.insert(i, x.clone());
        l.states.insert(i, st);
        if l.anchor >= i as i32 { l.anchor += 1; }
        (i as i32, l.font)
    });
    // (the views without columns are as wide as the longest name so far)
    if get(h, |l| l.view != LV_VIEW_DETAILS) { if let Some(t) = &x.words[0].0 { let n = font_of(font).width(&u(t)) + look::scaled(60); get(h, |l| if l.wide < n.min(look::scaled(260)) { l.wide = n.min(look::scaled(260)); }); } }
    note(h, LVN_INSERTITEM, &mut NmList { item: i, data: x.data, ..NmList::default() });
    if (*p).mask & LVIF_STATE != 0 { mark(h, i, (*p).state, (*p).which & (LVIS_SELECTED | LVIS_FOCUSED)); }
    if !w(h, |w| w.mute).unwrap_or(false) { settle(h); }
    i
}
unsafe fn remove(h: usize, i: i32) -> bool {
    if i < 0 || i >= count(h) { return false }
    if get(h, |l| l.field.1) == i { let e = get(h, |l| l.field.0); if e != 0 { stop_writing(e); } }
    note(h, LVN_DELETEITEM, &mut NmList { item: i, data: data_of(h, i), ..NmList::default() });
    let was = get(h, |l| { let i = i as usize; if i < l.items.len() { l.items.remove(i); } if l.anchor > i as i32 { l.anchor -= 1; } if i < l.states.len() { l.states.remove(i) } else { 0 } });
    // (the one after it has the keys then)
    if was & LVIS_FOCUSED != 0 { let n = count(h); if n > 0 { get(h, |l| { let k = (i.min(n - 1)) as usize; l.states[k] |= LVIS_FOCUSED; l.anchor = k as i32; }); } }
    if !w(h, |w| w.mute).unwrap_or(false) { settle(h); }
    true
}
unsafe fn clear(h: usize) {
    let quiet = note(h, LVN_DELETEALLITEMS, &mut NmList { item: -1, ..NmList::default() }) != 0;
    if !quiet && style(h) & DATA == 0 { for i in (0..count(h)).rev() { note(h, LVN_DELETEITEM, &mut NmList { item: i, data: data_of(h, i), ..NmList::default() }); } }
    get(h, |l| { l.items.clear(); l.states.clear(); (l.top, l.sx, l.sy, l.anchor, l.wide, l.hot) = (0, 0, 0, 0, 0, -1); });
    settle(h);
}
/// Puts the rows in the order the program's function says; each keeps how it is.
unsafe fn sort(h: usize, f: usize, with: usize, by_place: bool) {
    let f: extern "win64" fn(isize, isize, isize) -> i32 = std::mem::transmute(f);
    let (items, states) = get(h, |l| (l.items.clone(), l.states.clone()));
    let mut at: Vec<usize> = (0..items.len()).collect();
    let key = |i: usize| if by_place { i as isize } else { items[i].data as isize };
    // (a sort of our own: one that says things that don't fit together must not end us)
    at = merge(at, &|a, b| f(key(a), key(b), with as isize));
    get(h, |l| if l.items.len() == items.len() { l.items = at.iter().map(|i| items[*i].clone()).collect(); l.states = at.iter().map(|i| states[*i]).collect(); });
    paint::again(h);
}
fn merge(v: Vec<usize>, f: &dyn Fn(usize, usize) -> i32) -> Vec<usize> {
    if v.len() < 2 { return v }
    let b = merge(v[v.len() / 2..].to_vec(), f);
    let a = merge(v[..v.len() / 2].to_vec(), f);
    let (mut i, mut j, mut out) = (0, 0, Vec::with_capacity(v.len()));
    while i < a.len() && j < b.len() { if f(a[i], b[j]) <= 0 { out.push(a[i]); i += 1; } else { out.push(b[j]); j += 1; } }
    out.extend(&a[i..]);
    out.extend(&b[j..]);
    out
}
unsafe fn find(h: usize, from: i32, p: *const LvFind, two: bool) -> i32 {
    let n = count(h);
    if style(h) & DATA != 0 { #[repr(C)] #[derive(Clone, Copy)] struct F { start: i32, f: LvFind } return note(h, if wide_around(h) { LVN_ODFINDITEMW } else { LVN_ODFINDITEMA }, &mut F { start: from + 1, f: *p }) as i32 }
    let f = (*p).flags;
    let want = text_at((*p).text, two).to_lowercase();
    let fits = |i: i32| if f & LVFI_PARAM != 0 { data_of(h, i) == (*p).data } else { let t = said(h, i, 0, LVIF_TEXT).0.to_lowercase(); if f & (LVFI_PARTIAL | LVFI_SUBSTRING) != 0 { t.starts_with(&want) } else { t == want } };
    (from + 1..n).find(|i| fits(*i)).or_else(|| if f & LVFI_WRAP != 0 { (0..=from.min(n - 1)).find(|i| fits(*i)) } else { None }).unwrap_or(-1)
}
unsafe fn next(h: usize, from: i32, f: u32) -> i32 {
    let n = count(h);
    let fits = |i: i32| { let s = state_of(h, i); (f & LVNI_FOCUSED == 0 || s & LVIS_FOCUSED != 0) && (f & LVNI_SELECTED == 0 || s & LVIS_SELECTED != 0) && (f & LVNI_CUT == 0 || s & LVIS_CUT != 0) && (f & LVNI_DROPHILITED == 0 || s & LVIS_DROPHILITED != 0) };
    let r = super::size_of(h, false);
    let (flow, rep) = get(h, |l| (if l.view == LV_VIEW_LIST { (r.h() / cell(l).1.max(1)).max(1) } else { (r.w() / cell(l).0.max(1)).max(1) }, report(l)));
    let (one, line) = if rep { (0, 1) } else if get(h, |l| l.view) == LV_VIEW_LIST { (flow, 1) } else { (1, flow) };
    let step = if f & LVNI_ABOVE != 0 { -line } else if f & LVNI_BELOW != 0 { line } else if f & LVNI_TOLEFT != 0 { -one } else if f & LVNI_TORIGHT != 0 { one } else if f & LVNI_PREVIOUS != 0 { -1 } else { 1 };
    if step == 0 { return -1 }
    let mut i = from + step;
    while i >= 0 && i < n { if fits(i) { return i } i += step; }
    -1
}

// ---- writing a name
unsafe fn write(h: usize, i: i32) -> usize {
    if i < 0 || i >= count(h) || style(h) & LVS_EDITLABELS == 0 { return 0 }
    input::focus(h);
    show(h, i, false);
    let t = said(h, i, 0, LVIF_TEXT).0;
    let (two, data) = (wide_around(h), data_of(h, i));
    let s = seen(h, i);
    let font = get(h, |l| l.font);
    let wide = font_of(font).width(&u(&t)) + look::scaled(30);
    let r = if get(h, |l| icons(l)) { Rect::new(s.all.l, s.label.t - look::scaled(2), s.all.r, s.label.t + font_of(font).height() + look::scaled(8)) } else { Rect::new(s.label.l - look::scaled(5), s.label.t, (s.label.l + wide.max(look::scaled(80))).min(super::size_of(h, false).r), s.label.b) };
    let e = write_over(h, font, r, &t, wrote);
    get(h, |l| l.field = (e, i));
    if note(h, if two { LVN_BEGINLABELEDITW } else { LVN_BEGINLABELEDITA }, &mut LvItem { mask: LVIF_PARAM, item: i, data, ..LvItem::default() }) != 0 { stop_writing(e); return 0 }
    e
}
unsafe fn wrote(h: usize, t: Option<String>) {
    let (_, i) = get(h, |l| std::mem::take(&mut l.field));
    let two = wide_around(h);
    let (a, b) = (t.as_ref().map(|t| super::convert::w0(t)), t.as_ref().map(|t| { let mut v = t.clone().into_bytes(); v.push(0); v }));
    let p = if two { a.as_ref().map_or(0, |v| v.as_ptr() as usize) } else { b.as_ref().map_or(0, |v| v.as_ptr() as usize) };
    let ok = note(h, if two { LVN_ENDLABELEDITW } else { LVN_ENDLABELEDITA }, &mut LvItem { mask: LVIF_TEXT | LVIF_PARAM, item: i, data: data_of(h, i), text: p, room: t.as_ref().map_or(0, |t| t.len() as i32 + 1), ..LvItem::default() }) != 0;
    if let (Some(t), true) = (t, ok) { get(h, |l| if let Some(x) = l.items.get_mut(i as usize).and_then(|x| x.words.get_mut(0)) { x.0 = Some(t); }); }
    input::focus(h);
    paint::again(h);
}
const WRITE: usize = 0x7001;

unsafe fn clicked(h: usize, code: u32, p: Point, i: i32, sub: i32) -> isize { note(h, code, &mut NmList { item: i, sub, pt: p, data: data_of(h, i), keys: keys_held(), ..NmList::default() }) }
unsafe fn mouse_down(h: usize, p: Point, twice: bool, right: bool) {
    let had = us(|u| u.focus) == h;
    input::focus(h);
    msg::KillTimer(h, WRITE);
    let (i, on, sub) = hit(h, p);
    let (ctrl, shift) = (input::held(VK_CONTROL), input::held(VK_SHIFT));
    let spot = on & (LVHT_ONITEMICON | LVHT_ONITEMLABEL) != 0;
    if on == LVHT_ONITEMSTATEICON && !right { let (ex, marks) = get(h, |l| (l.ex, l.marks)); if ex & LVS_EX_CHECKBOXES != 0 && i >= 0 { let m = state_of(h, i) >> 12 & 15; mark(h, i, if m == 2 { 1 } else { 2 } << 12, LVIS_STATEIMAGEMASK); } else if marks != 0 { pick(h, i, ctrl, shift, false); } }
    let mut later = false;
    if !spot && on != LVHT_ONITEMSTATEICON { if !ctrl && !shift { mark_all_off(h); } }
    else if spot {
        let on = state_of(h, i) & LVIS_SELECTED != 0;
        later = on && !ctrl && !shift && style(h) & LVS_SINGLESEL == 0;
        // (picked already: a second click on its name writes it)
        if had && on && !right && !twice && !ctrl && !shift && focused(h) == i && style(h) & LVS_EDITLABELS != 0 && next_picked(h, -1) == i && next_picked(h, i) < 0 && hit(h, p).1 == LVHT_ONITEMLABEL { msg::SetTimer(h, WRITE, 550, 0); }
        if later { mark(h, i, LVIS_FOCUSED, LVIS_FOCUSED); } else if !(right && on) { pick(h, i, ctrl && !right, shift && !right, false); }
    }
    if twice { msg::KillTimer(h, WRITE); clicked(h, if right { NM_RDBLCLK } else { NM_DBLCLK }, p, i, sub); if spot && !right { note(h, LVN_ITEMACTIVATE, &mut NmList { item: i, sub, pt: p, data: data_of(h, i), keys: keys_held(), ..NmList::default() }); } return }
    get(h, |l| l.press = Some(Press { at: p, item: if spot { i } else { -1 }, later, right }));
    input::SetCapture(h);
}
unsafe fn mark_all_off(h: usize) { if next_picked(h, -1) >= 0 { if style(h) & DATA != 0 { mark_all(h, 0, LVIS_SELECTED); } else { only(h, -1); } } }

unsafe fn key(h: usize, k: u32) {
    note(h, LVN_KEYDOWN, &mut [k as u16, 0, 0]);
    let n = count(h);
    if n == 0 { return }
    let (at, r, ctrl, shift) = (focused(h), super::size_of(h, false), input::held(VK_CONTROL), input::held(VK_SHIFT));
    let (fit, flow, view) = get(h, |l| { let (cx, cy) = cell(l); let f = if report(l) { ((r.h() - head_high(h, l)) / l.row.max(1)).max(1) } else { (r.h() / cy.max(1)).max(1) }; (f, if l.view == LV_VIEW_LIST { (r.h() / cy.max(1)).max(1) } else { (r.w() / cx.max(1)).max(1) }, l.view) });
    let (across, down) = match view { LV_VIEW_DETAILS => (0, 1), LV_VIEW_LIST => (flow, 1), _ => (1, flow) };
    let to = match k {
        VK_UP => at - down, VK_DOWN => at + down, VK_HOME => 0, VK_END => n - 1, VK_PRIOR => at - fit * down, VK_NEXT => at + fit * down,
        VK_LEFT | VK_RIGHT if across == 0 => { get(h, |l| l.sx += if k == VK_LEFT { -look::scaled(30) } else { look::scaled(30) }); settle(h); return }
        VK_LEFT => at - across, VK_RIGHT => at + across,
        VK_SPACE => {
            if at < 0 { return }
            if get(h, |l| l.ex) & LVS_EX_CHECKBOXES != 0 && !ctrl { let m = state_of(h, at) >> 12 & 15; if m > 0 { mark(h, at, if m == 2 { 1 } else { 2 } << 12, LVIS_STATEIMAGEMASK); return } }
            pick(h, at, ctrl, shift, false);
            return
        }
        VK_RETURN => { note_only(h, NM_RETURN); if at >= 0 { note(h, LVN_ITEMACTIVATE, &mut NmList { item: at, data: data_of(h, at), keys: keys_held(), ..NmList::default() }); } return }
        0x41 if ctrl && style(h) & LVS_SINGLESEL == 0 => { mark_all(h, LVIS_SELECTED, LVIS_SELECTED); return }
        _ => return,
    };
    // (past the last row of pictures there may still be a shorter one)
    let to = if at < 0 { 0 } else if matches!(k, VK_UP | VK_DOWN | VK_LEFT | VK_RIGHT) && !(0..n).contains(&to) { at } else { to.clamp(0, n - 1) };
    pick(h, to, ctrl, shift, true);
    show(h, to, false);
}
unsafe fn typed(h: usize, c: char) {
    let now = msg::now();
    let t = get(h, |l| { if now.wrapping_sub(l.typed.1) > 1000 { l.typed.0.clear(); } l.typed.1 = now; l.typed.0.extend(c.to_lowercase()); l.typed.0.clone() });
    let same = t.chars().all(|x| Some(x) == t.chars().next());
    let (n, at) = (count(h), focused(h));
    // (one letter again and again goes from one to the next)
    let (want, first) = if same { (t.chars().take(1).collect::<String>(), at + 1) } else { (t, at.max(0)) };
    if style(h) & DATA != 0 { let v = super::convert::w0(&want); let i = find(h, first - 1, &LvFind { flags: LVFI_STRING | LVFI_PARTIAL | LVFI_WRAP, text: v.as_ptr() as usize, ..LvFind::default() }, true); if i >= 0 && i < n { pick(h, i, false, false, true); show(h, i, false); } return }
    for k in 0..n { let i = (first + k).rem_euclid(n); if said(h, i, 0, LVIF_TEXT).0.to_lowercase().starts_with(&want) { pick(h, i, false, false, true); show(h, i, false); return } }
}

/// What the header says, which goes on to the window around the list as well.
unsafe fn from_header(h: usize, a: usize, b: isize) -> isize {
    #[repr(C)] struct N { from: usize, id: usize, code: u32, gap: u32, x: NmHeader }
    let n = b as *mut N;
    if (*n).from != get(h, |l| l.head) { return msg::DefWindowProcW(h, WM_NOTIFY, a, b) }
    let (code, i) = ((*n).code, (*n).x.item);
    if (HDN_TRACKW..=HDN_ITEMCHANGINGW).contains(&code) && !wide_around(h) { (*n).code += 20; }
    let r = msg::send(w(h, |w| w.parent).unwrap_or(0), WM_NOTIFY, a, b);
    (*n).code = code;
    match code {
        HDN_ITEMCHANGEDW => { settle(h); 0 }
        HDN_ITEMCLICKW => { note(h, LVN_COLUMNCLICK, &mut NmList { item: -1, sub: i, ..NmList::default() }); 0 }
        HDN_DIVIDERDBLCLICKW => { let wide = widest(h, i, false); header::widen((*n).from, i as usize, wide); 0 }
        _ => r,
    }
}

unsafe fn bar(h: usize, v: bool, a: usize) {
    let (r, at) = (super::size_of(h, false), w(h, |w| w.bars[v as usize].track).unwrap_or(0));
    get(h, |l| {
        let rep = report(l);
        let (cx, cy) = cell(l);
        let (line, page) = match (rep, v) { (true, true) => (1, ((r.h() - head_high(h, l)) / l.row.max(1)).max(1)), (true, false) => (look::scaled(30), r.w()), (false, true) => (cy / 2, r.h()), (false, false) => (cx, r.w() / cx.max(1) * cx) };
        let p = if v { if rep { &mut l.top } else { &mut l.sy } } else { &mut l.sx };
        match a & 0xffff { 0 => *p -= line, 1 => *p += line, 2 => *p -= page, 3 => *p += page, 4 | 5 => *p = at, 6 => *p = 0, 7 => *p = i32::MAX / 2, _ => {} }
    });
    settle(h);
}

pub unsafe extern "win64" fn list(h: usize, m: u32, a: usize, b: isize) -> isize {
    if m == WM_NCCREATE {
        let s = style(h);
        ALL.put(h, List { items: Vec::new(), states: Vec::new(), cols: Vec::new(), head: 0, font: 0, big: 0, small: 0, marks: 0, back: USUAL, ink: NONE, paper: NONE, ex: 0, view: match s & LVS_TYPEMASK { LVS_REPORT => LV_VIEW_DETAILS, LVS_SMALLICON => LV_VIEW_SMALLICON, LVS_LIST => LV_VIEW_LIST, _ => LV_VIEW_ICON }, top: 0, sx: 0, sy: 0, row: 20, wide: 0, space: (0, 0), anchor: 0, asked: 0, press: None, hot: -1, busy: false, field: (0, -1), typed: (String::new(), 0), tips: 0 });
        // (its header, and a field that's written in, lie on it: they aren't painted over)
        w(h, |w| { w.style |= WS_CLIPCHILDREN; if w.style & WS_BORDER != 0 { w.style &= !WS_BORDER; w.ex |= WS_EX_CLIENTEDGE; } });
        return msg::DefWindowProcW(h, m, a, b)
    }
    if !ALL.has(h) { return msg::DefWindowProcW(h, m, a, b) }
    match m {
        WM_CREATE => { if get(h, |l| report(l)) { make_head(h); } measure(h); settle(h); 0 }
        WM_NCDESTROY => { let (s, l) = (style(h), ALL.take(h)); if let Some(l) = l { if s & LVS_SHAREIMAGELISTS == 0 { for i in [l.big, l.small, l.marks] { if i != 0 { images::ImageList_Destroy(i); } } } } 0 }
        WM_DESTROY => { clear(h); 0 }
        WM_SIZE => { settle(h); 0 }
        WM_STYLECHANGED => { let s = style(h); if a as i32 == -16 { let v = match s & LVS_TYPEMASK { LVS_REPORT => LV_VIEW_DETAILS, LVS_SMALLICON => LV_VIEW_SMALLICON, LVS_LIST => LV_VIEW_LIST, _ => LV_VIEW_ICON }; view(h, v); } 0 }
        WM_ERASEBKGND => 1,
        WM_PAINT => { draw(h); 0 }
        WM_SETFONT => { let hd = get(h, |l| { l.font = a; l.head }); if hd != 0 { msg::send(hd, WM_SETFONT, a, 0); } measure(h); settle(h); 0 }
        WM_GETFONT => get(h, |l| l.font as isize),
        WM_ENABLE => { paint::again(h); 0 }
        WM_SETREDRAW => { let r = msg::DefWindowProcW(h, m, a, b); if a != 0 { settle(h); } r }
        WM_GETDLGCODE => (DLGC_WANTARROWS | DLGC_WANTCHARS) as isize,
        WM_SETFOCUS => { if focused(h) < 0 && count(h) > 0 && style(h) & DATA == 0 { mark(h, 0, LVIS_FOCUSED, LVIS_FOCUSED); } paint::again(h); note_only(h, NM_SETFOCUS); 0 }
        WM_KILLFOCUS => { paint::again(h); note_only(h, NM_KILLFOCUS); 0 }
        WM_NOTIFY => from_header(h, a, b),
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => { mouse_down(h, super::unpack(b), m == WM_LBUTTONDBLCLK, false); 0 }
        WM_RBUTTONDOWN | 0x206 => { mouse_down(h, super::unpack(b), m == 0x206, true); 0 }
        WM_MOUSEMOVE => {
            let p = super::unpack(b);
            if let Some(q) = get(h, |l| l.press) {
                if q.item >= 0 && ((p.x - q.at.x).abs() > 4 || (p.y - q.at.y).abs() > 4) { get(h, |l| l.press = None); input::ReleaseCapture(); msg::KillTimer(h, WRITE); note(h, if q.right { LVN_BEGINRDRAG } else { LVN_BEGINDRAG }, &mut NmList { item: q.item, pt: q.at, data: data_of(h, q.item), ..NmList::default() }); }
                return 0
            }
            let (i, on, _) = hit(h, p);
            let i = if on & (LVHT_ONITEMICON | LVHT_ONITEMLABEL | LVHT_ONITEMSTATEICON) != 0 { i } else { -1 };
            if get(h, |l| std::mem::replace(&mut l.hot, i) != i) { paint::again(h); watch_leaving(h); }
            0
        }
        WM_MOUSELEAVE => { get(h, |l| l.hot = -1); paint::again(h); 0 }
        WM_LBUTTONUP | WM_RBUTTONUP => {
            let Some(q) = get(h, |l| l.press.take()) else { return 0 };
            if us(|u| u.capture) == h { input::ReleaseCapture(); }
            let p = super::unpack(b);
            if q.later && m == WM_LBUTTONUP { pick(h, q.item, false, false, false); }
            let (i, _, sub) = hit(h, p);
            if m == WM_LBUTTONUP { clicked(h, NM_CLICK, p, i, sub); } else if clicked(h, NM_RCLICK, p, i, sub) == 0 { let c = input::cursor(); msg::send(h, WM_CONTEXTMENU, h, super::pack(c.x, c.y)); }
            0
        }
        WM_CAPTURECHANGED => { get(h, |l| l.press = None); 0 }
        WM_TIMER if a == WRITE => { msg::KillTimer(h, WRITE); write(h, focused(h)); 0 }
        WM_MOUSEWHEEL => { let n = (a as u32 >> 16) as i16 as i32; get(h, |l| if report(l) { l.top -= n * 3 / 120 } else if l.view == LV_VIEW_LIST { l.sx -= n.signum() * cell(l).0 } else { l.sy -= n * look::scaled(60) / 120 }); settle(h); 0 }
        WM_MOUSEHWHEEL => { let n = (a as u32 >> 16) as i16 as i32; get(h, |l| l.sx += n * look::scaled(60) / 120); settle(h); 0 }
        WM_VSCROLL => { bar(h, true, a); 0 }
        WM_HSCROLL => { bar(h, false, a); 0 }
        WM_KEYDOWN => { key(h, a as u32); 0 }
        WM_CHAR => { if let Some(c) = char::from_u32(a as u32).filter(|c| !c.is_control() && *c != ' ') { if !input::held(VK_CONTROL) { typed(h, c); } } 0 }

        LVM_GETBKCOLOR => get(h, |l| if l.back == USUAL { look::sys(5) } else { l.back }) as isize,
        LVM_SETBKCOLOR => { get(h, |l| l.back = if b as u32 == NONE { USUAL } else { b as u32 }); paint::again(h); 1 }
        LVM_GETTEXTCOLOR => get(h, |l| if matches!(l.ink, NONE | USUAL) { look::sys(8) } else { l.ink }) as isize,
        LVM_SETTEXTCOLOR => { get(h, |l| l.ink = b as u32); paint::again(h); 1 }
        LVM_GETTEXTBKCOLOR => get(h, |l| if matches!(l.paper, USUAL) { look::sys(5) } else { l.paper }) as isize,
        LVM_SETTEXTBKCOLOR => { get(h, |l| l.paper = b as u32); paint::again(h); 1 }
        LVM_GETIMAGELIST => get(h, |l| match a as u32 { LVSIL_NORMAL => l.big, LVSIL_SMALL => l.small, LVSIL_STATE => l.marks, _ => 0 }) as isize,
        LVM_SETIMAGELIST => { let was = get(h, |l| match a as u32 { LVSIL_NORMAL => std::mem::replace(&mut l.big, b as usize), LVSIL_SMALL => std::mem::replace(&mut l.small, b as usize), LVSIL_STATE => std::mem::replace(&mut l.marks, b as usize), _ => 0 }); let hd = get(h, |l| l.head); if a as u32 == LVSIL_SMALL && hd != 0 { msg::send(hd, HDM_SETIMAGELIST, 0, b); } measure(h); settle(h); was as isize }
        LVM_GETITEMCOUNT => count(h) as isize,
        LVM_SETITEMCOUNT => { if style(h) & DATA != 0 { get(h, |l| l.states.resize(a, 0)); if b as u32 & LVSICF_NOSCROLL == 0 || get(h, |l| l.top) as usize >= a { let f = focused(h); if f >= 0 && b as u32 & LVSICF_NOSCROLL == 0 && b as u32 & LVSICF_NOINVALIDATEALL == 0 { show(h, f, false); } } settle(h); } else { get(h, |l| l.items.reserve(a.saturating_sub(l.items.len()).min(1 << 20))); } 1 }
        LVM_INSERTITEMA | LVM_INSERTITEMW => insert(h, b as _, m == LVM_INSERTITEMW) as isize,
        LVM_DELETEITEM => remove(h, a as i32) as isize,
        LVM_DELETEALLITEMS => { clear(h); 1 }
        LVM_GETITEMA | LVM_GETITEMW => {
            let p = b as *mut LvItem;
            let i = (*p).item;
            if i < 0 || i >= count(h) { return 0 }
            let k = (*p).mask;
            let (t, im, set_in) = said(h, i, (*p).sub, k & if k & LVIF_NORECOMPUTE != 0 { 0 } else { LVIF_TEXT | LVIF_IMAGE | LVIF_INDENT });
            if k & LVIF_TEXT != 0 { text_to(&t, (*p).text, (*p).room, m == LVM_GETITEMW); }
            if k & LVIF_IMAGE != 0 { (*p).image = im; }
            if k & LVIF_PARAM != 0 { (*p).data = data_of(h, i); }
            if k & LVIF_STATE != 0 { (*p).state = if (*p).sub == 0 { state_of(h, i) & (*p).which } else { 0 }; }
            if k & LVIF_INDENT != 0 { (*p).indent = set_in; }
            if k & LVIF_GROUPID != 0 { (*p).group = get(h, |l| l.items.get(i as usize).map_or(-1, |x| x.group)); }
            1
        }
        LVM_SETITEMA | LVM_SETITEMW | LVM_SETITEMTEXTA | LVM_SETITEMTEXTW => {
            let p = b as *const LvItem;
            let just = matches!(m, LVM_SETITEMTEXTA | LVM_SETITEMTEXTW);
            let it = if just { LvItem { mask: LVIF_TEXT, item: a as i32, sub: (*p).sub, text: (*p).text, ..LvItem::default() } } else { let mut x = LvItem { mask: (*p).mask, item: (*p).item, sub: (*p).sub, state: (*p).state, which: (*p).which, text: (*p).text, image: (*p).image, data: (*p).data, ..LvItem::default() }; if x.mask & LVIF_INDENT != 0 { x.indent = (*p).indent; } if x.mask & LVIF_GROUPID != 0 { x.group = (*p).group; } x };
            if it.item < 0 || it.item >= count(h) || style(h) & DATA != 0 && it.mask & !LVIF_STATE != 0 { return 0 }
            if it.mask & LVIF_STATE != 0 && it.sub == 0 { mark(h, it.item, it.state, it.which); }
            let rest = it.mask & !LVIF_STATE;
            if rest != 0 {
                if told(h, LVN_ITEMCHANGING, it.item, 0, 0, rest) != 0 { return 0 }
                get(h, |l| if let Some(x) = l.items.get_mut(it.item as usize) { from(x, &it, matches!(m, LVM_SETITEMW | LVM_SETITEMTEXTW)); });
                paint::again(h);
                told(h, LVN_ITEMCHANGED, it.item, 0, 0, rest);
            }
            1
        }
        LVM_GETITEMTEXTA | LVM_GETITEMTEXTW => { let p = b as *const LvItem; text_to(&said(h, a as i32, (*p).sub, LVIF_TEXT).0, (*p).text, (*p).room, m == LVM_GETITEMTEXTW) }
        LVM_GETITEMSTATE => (state_of(h, a as i32) & b as u32) as isize,
        LVM_SETITEMSTATE => { let p = b as *const LvItem; let (n, k) = ((*p).state, (*p).which); if a as i32 == -1 { if k & n & LVIS_SELECTED != 0 && style(h) & LVS_SINGLESEL != 0 { return 0 } mark_all(h, n, k); 1 } else { mark(h, a as i32, n, k) as isize } }
        LVM_GETCALLBACKMASK => get(h, |l| l.asked) as isize,
        LVM_SETCALLBACKMASK => { get(h, |l| l.asked = a as u32); 1 }
        LVM_GETNEXTITEM => next(h, a as i32, b as u32) as isize,
        LVM_FINDITEMA | LVM_FINDITEMW => find(h, a as i32, b as _, m == LVM_FINDITEMW) as isize,
        LVM_GETITEMRECT => {
            let (r, i) = (b as *mut Rect, a as i32);
            if i < 0 || i >= count(h) { return 0 }
            let s = seen(h, i);
            let rep = get(h, |l| report(l));
            *r = match (*r).l as u32 { LVIR_ICON => s.icon, LVIR_LABEL => s.label, LVIR_SELECTBOUNDS => if rep && get(h, |l| l.ex) & LVS_EX_FULLROWSELECT == 0 { Rect::new(s.icon.l, s.all.t, s.label.r, s.all.b) } else { s.all }, _ => s.all };
            1
        }
        LVM_GETSUBITEMRECT => {
            let r = b as *mut Rect;
            let (kind, sub, i) = ((*r).l as u32, (*r).t, a as i32);
            if !get(h, |l| report(l)) || i < -1 || i >= count(h) { return 0 }
            let s = seen(h, i.max(0));
            let (hd, sx, small) = get(h, |l| (l.head, l.sx, l.small));
            let Some(q) = header::places(hd).get(sub.max(0) as usize).copied() else { return 0 };
            *r = if sub == 0 { match kind { LVIR_ICON => s.icon, LVIR_LABEL => s.label, _ => s.all } } else { let q = Rect::new(q.0 - sx, s.all.t, q.1 - sx, s.all.b); if kind == LVIR_ICON { Rect::new(q.l, q.t, q.l + if small != 0 { images::size(small).0 } else { 0 }, q.b) } else { q } };
            1
        }
        LVM_GETITEMPOSITION => { let s = seen(h, a as i32); *(b as *mut Point) = if get(h, |l| icons(l)) { Point { x: s.icon.l, y: s.icon.t } } else { Point { x: s.all.l, y: s.all.t } }; (a < count(h) as usize) as isize }
        LVM_SETITEMPOSITION | LVM_SETITEMPOSITION32 => { let p = if m == LVM_SETITEMPOSITION { super::unpack(b) } else { *(b as *const Point) }; let fixed = style(h) & LVS_AUTOARRANGE != 0; get(h, |l| if let Some(x) = l.items.get_mut(a) { if !fixed { x.at = Some((p.x, p.y)); } }); settle(h); 1 }
        LVM_ARRANGE => { get(h, |l| for x in &mut l.items { x.at = None; }); settle(h); 1 }
        LVM_HITTEST | LVM_SUBITEMHITTEST => { let p = b as *mut LvHit; let (i, on, sub) = hit(h, (*p).pt); (*p).flags = on; (*p).item = if m == LVM_HITTEST && on == LVHT_NOWHERE { -1 } else { i }; if m == LVM_SUBITEMHITTEST { (*p).sub = sub; if i >= 0 && on == LVHT_NOWHERE && sub > 0 { (*p).flags = LVHT_ONITEMLABEL; } } (*p).item as isize }
        LVM_ENSUREVISIBLE => { if a as i32 >= 0 && (a as i32) < count(h) { show(h, a as i32, b != 0); 1 } else { 0 } }
        LVM_SCROLL => { get(h, |l| { l.sx += a as i32; if report(l) { l.top += b as i32 / l.row.max(1) } else { l.sy += b as i32 } }); settle(h); 1 }
        LVM_REDRAWITEMS | LVM_UPDATE => { if m == LVM_UPDATE { settle(h); } paint::again(h); 1 }
        LVM_EDITLABELA | LVM_EDITLABELW => { let e = get(h, |l| l.field.0); if e != 0 { stop_writing(e); } if a as i32 == -1 { 0 } else { write(h, a as i32) as isize } }
        LVM_CANCELEDITLABEL => { let e = get(h, |l| l.field.0); if e != 0 { stop_writing(e); } 0 }
        LVM_GETEDITCONTROL => get(h, |l| l.field.0) as isize,
        LVM_GETHEADER => get(h, |l| l.head) as isize,
        LVM_INSERTCOLUMNA | LVM_INSERTCOLUMNW => {
            let p = b as *const LvColumn;
            let hd = make_head(h);
            let k = (*p).mask;
            let n = header::places(hd).len();
            let i = a.min(n);
            let mut it = HdItem { mask: HDI_WIDTH | HDI_FORMAT, cx: if k & LVCF_WIDTH != 0 { (*p).cx.max(0) } else { look::scaled(10) }, fmt: HDF_STRING | if k & LVCF_FMT != 0 { (*p).fmt & (HDF_JUSTIFYMASK | HDF_IMAGE | HDF_BITMAP_ON_RIGHT) } else { 0 }, ..HdItem::default() };
            // (the first one's text is always on the left)
            if i == 0 { it.fmt &= !HDF_JUSTIFYMASK; }
            if k & LVCF_TEXT != 0 { it.mask |= HDI_TEXT; it.text = (*p).text; }
            if k & LVCF_IMAGE != 0 { it.mask |= HDI_IMAGE; it.image = (*p).image; it.fmt |= HDF_IMAGE; }
            if k & LVCF_ORDER != 0 { it.mask |= HDI_ORDER; it.order = (*p).order; }
            let r = msg::send(hd, if m == LVM_INSERTCOLUMNW { HDM_INSERTITEMW } else { HDM_INSERTITEMA }, i, &it as *const HdItem as isize);
            get(h, |l| { l.cols.insert(i.min(l.cols.len()), if k & LVCF_SUBITEM != 0 { (*p).sub } else { i as i32 }); if i < n { for x in &mut l.items { if x.words.len() > i { x.words.insert(i, (Some(String::new()), I_IMAGENONE as i32)); } } } });
            settle(h);
            r
        }
        LVM_DELETECOLUMN => { let hd = get(h, |l| l.head); let r = msg::send(hd, HDM_DELETEITEM, a, 0); if r != 0 { get(h, |l| { if a < l.cols.len() { l.cols.remove(a); } for x in &mut l.items { if x.words.len() > a && (a > 0 || x.words.len() > 1) { x.words.remove(a); } } }); settle(h); } r }
        LVM_GETCOLUMNA | LVM_GETCOLUMNW => {
            let p = b as *mut LvColumn;
            let hd = get(h, |l| l.head);
            let k = (*p).mask;
            let mut it = HdItem { mask: HDI_WIDTH | HDI_FORMAT | HDI_IMAGE | HDI_ORDER | if k & LVCF_TEXT != 0 { HDI_TEXT } else { 0 }, text: if k & LVCF_TEXT != 0 { (*p).text } else { 0 }, room: if k & LVCF_TEXT != 0 { (*p).room } else { 0 }, ..HdItem::default() };
            if hd == 0 || msg::send(hd, if m == LVM_GETCOLUMNW { HDM_GETITEMW } else { HDM_GETITEMA }, a, &raw mut it as isize) == 0 { return 0 }
            if k & LVCF_FMT != 0 { (*p).fmt = it.fmt & (LVCFMT_JUSTIFYMASK | LVCFMT_IMAGE | LVCFMT_BITMAP_ON_RIGHT); }
            if k & LVCF_WIDTH != 0 { (*p).cx = it.cx; }
            if k & LVCF_SUBITEM != 0 { (*p).sub = get(h, |l| l.cols.get(a).copied().unwrap_or(a as i32)); }
            if k & LVCF_IMAGE != 0 { (*p).image = it.image; }
            if k & LVCF_ORDER != 0 { (*p).order = it.order; }
            1
        }
        LVM_SETCOLUMNA | LVM_SETCOLUMNW => {
            let p = b as *const LvColumn;
            let hd = get(h, |l| l.head);
            let k = (*p).mask;
            let mut it = HdItem { mask: HDI_FORMAT, ..HdItem::default() };
            if hd == 0 || msg::send(hd, HDM_GETITEMW, a, &raw mut it as isize) == 0 { return 0 }
            it.mask = 0;
            if k & LVCF_FMT != 0 { it.mask |= HDI_FORMAT; let keep = HDF_JUSTIFYMASK | HDF_IMAGE | HDF_BITMAP_ON_RIGHT; it.fmt = it.fmt & !keep | (*p).fmt & keep; if a == 0 { it.fmt &= !HDF_JUSTIFYMASK; } }
            if k & LVCF_WIDTH != 0 { it.mask |= HDI_WIDTH; it.cx = (*p).cx; }
            if k & LVCF_TEXT != 0 { it.mask |= HDI_TEXT; it.text = (*p).text; }
            if k & LVCF_IMAGE != 0 { it.mask |= HDI_IMAGE | HDI_FORMAT; it.image = (*p).image; it.fmt |= HDF_IMAGE; }
            if k & LVCF_ORDER != 0 { it.mask |= HDI_ORDER; it.order = (*p).order; }
            if k & LVCF_SUBITEM != 0 { get(h, |l| if let Some(c) = l.cols.get_mut(a) { *c = (*p).sub; }); }
            let r = msg::send(hd, if m == LVM_SETCOLUMNW { HDM_SETITEMW } else { HDM_SETITEMA }, a, &it as *const HdItem as isize);
            settle(h);
            r
        }
        LVM_GETCOLUMNWIDTH => { let (hd, rep, n) = get(h, |l| (l.head, report(l), cell(l).0)); if rep { header::places(hd).get(a).map_or(0, |p| (p.1 - p.0) as isize) } else { n as isize } }
        LVM_SETCOLUMNWIDTH => {
            let (hd, rep) = get(h, |l| (l.head, report(l)));
            let n = b as i32;
            if !rep { if n > 0 { get(h, |l| l.wide = n); } settle(h); return 1 }
            let all = header::places(hd);
            if a >= all.len() { return 0 }
            let n = match n { -1 => widest(h, a as i32, false), -2 => { let n = widest(h, a as i32, true); if a + 1 == all.len() { n.max(super::size_of(h, false).r - all.iter().take(a).map(|p| p.1 - p.0).sum::<i32>()) } else { n } } n => n.max(0) };
            header::widen(hd, a, n) as isize
        }
        LVM_GETCOLUMNORDERARRAY | LVM_SETCOLUMNORDERARRAY => { let hd = get(h, |l| l.head); let r = msg::send(hd, if m == LVM_GETCOLUMNORDERARRAY { HDM_GETORDERARRAY } else { HDM_SETORDERARRAY }, a, b); paint::again(h); r }
        LVM_GETTOPINDEX => { let r = super::size_of(h, false); get(h, |l| if report(l) { l.top } else if l.view == LV_VIEW_LIST { l.sx / cell(l).0.max(1) * (r.h() / cell(l).1.max(1)).max(1) } else { 0 }) as isize }
        LVM_GETCOUNTPERPAGE => { let r = super::size_of(h, false); get(h, |l| if report(l) { ((r.h() - head_high(h, l)) / l.row.max(1)).max(0) } else if l.view == LV_VIEW_LIST { (r.h() / l.row.max(1)).max(1) * (r.w() / cell(l).0.max(1)).max(1) } else { l.states.len() as i32 }) as isize }
        LVM_GETORIGIN => { let (x, y, rep) = get(h, |l| (l.sx, l.sy, report(l) || l.view == LV_VIEW_LIST)); if rep { return 0 } *(b as *mut Point) = Point { x, y }; 1 }
        LVM_GETVIEWRECT => { let (r, n) = (super::size_of(h, false), count(h)); *(b as *mut Rect) = get(h, |l| if report(l) { Rect::new(-l.sx, 0, header::total(l.head) - l.sx, head_high(h, l) + n * l.row) } else { (0..n).fold(Rect::default(), |o, i| o.or(&spot(l, i, &r))).moved(-l.sx, -l.sy) }); 1 }
        LVM_APPROXIMATEVIEWRECT => { let n = if a as i32 == -1 { count(h) } else { a as i32 }; let (x, y) = get(h, |l| if report(l) { (header::total(l.head), head_high(h, l) + n * l.row) } else { let (cx, cy) = cell(l); let k = (super::unpack(b).x / cx.max(1)).max(1); (k.min(n.max(1)) * cx, (n + k - 1) / k * cy) }); super::pack(x + look::scaled(4), y + look::scaled(4)) }
        LVM_GETSTRINGWIDTHA | LVM_GETSTRINGWIDTHW => (font_of(get(h, |l| l.font)).width(&u(&text_at(b as usize, m == LVM_GETSTRINGWIDTHW))) + look::scaled(2)) as isize,
        LVM_GETSELECTEDCOUNT => get(h, |l| l.states.iter().filter(|s| *s & LVIS_SELECTED != 0).count()) as isize,
        LVM_GETSELECTIONMARK => get(h, |l| if l.states.is_empty() { -1 } else { l.anchor }) as isize,
        LVM_SETSELECTIONMARK => get(h, |l| std::mem::replace(&mut l.anchor, b as i32)) as isize,
        LVM_GETITEMSPACING => { let (cx, cy) = get(h, |l| if a != 0 { (l.wide.max(look::scaled(100)), l.row) } else { let was = std::mem::replace(&mut l.view, LV_VIEW_ICON); let c = cell(l); l.view = was; c }); super::pack(cx, cy) }
        LVM_SETICONSPACING => { let p = super::unpack(b); let was = get(h, |l| { let was = std::mem::replace(&mut l.view, LV_VIEW_ICON); let c = cell(l); l.view = was; l.space = if b as i32 == -1 { (0, 0) } else { (p.x, p.y) }; c }); settle(h); super::pack(was.0, was.1) }
        LVM_SORTITEMS | LVM_SORTITEMSEX => { if b == 0 || style(h) & DATA != 0 { return 0 } sort(h, b as usize, a, m == LVM_SORTITEMSEX); 1 }
        LVM_GETEXTENDEDLISTVIEWSTYLE => get(h, |l| l.ex) as isize,
        LVM_SETEXTENDEDLISTVIEWSTYLE => {
            let which = if a == 0 { u32::MAX } else { a as u32 };
            let (was, now, hd) = get(h, |l| { let was = l.ex; l.ex = was & !which | b as u32 & which; (was, l.ex, l.head) });
            if now & !was & LVS_EX_CHECKBOXES != 0 { get(h, |l| for s in &mut l.states { if *s & LVIS_STATEIMAGEMASK == 0 { *s |= 1 << 12; } }); }
            if hd != 0 { w(hd, |w| if now & LVS_EX_HEADERDRAGDROP != 0 { w.style |= HDS_DRAGDROP } else { w.style &= !HDS_DRAGDROP }); }
            measure(h);
            settle(h);
            was as isize
        }
        LVM_GETVIEW => get(h, |l| l.view) as isize,
        LVM_SETVIEW => { if a as u32 > LV_VIEW_TILE { return -1 } view(h, a as u32); 1 }
        LVM_GETHOTITEM => get(h, |l| l.hot) as isize,
        LVM_SETHOTITEM => { let was = get(h, |l| std::mem::replace(&mut l.hot, a as i32)); paint::again(h); was as isize }
        LVM_GETTOOLTIPS => get(h, |l| l.tips) as isize,
        LVM_SETTOOLTIPS => get(h, |l| std::mem::replace(&mut l.tips, a)) as isize,
        LVM_ISITEMVISIBLE => { let r = super::size_of(h, false); let s = seen(h, a as i32).all; (!s.and(&r).empty()) as isize }
        LVM_GETUNICODEFORMAT | LVM_SETUNICODEFORMAT => 1,
        LVM_GETSELECTEDCOLUMN => -1,
        LVM_GETHOVERTIME => 400,
        // (groups, pictures behind the list and marks between rows aren't here: each says so the way Windows does)
        LVM_ENABLEGROUPVIEW | LVM_INSERTGROUP | LVM_SETGROUPINFO | LVM_GETGROUPINFO | LVM_REMOVEGROUP => -1,
        LVM_ISGROUPVIEWENABLED | LVM_HASGROUP | LVM_GETGROUPCOUNT | LVM_REMOVEALLGROUPS => 0,
        _ => msg::DefWindowProcW(h, m, a, b),
    }
}
unsafe fn view(h: usize, v: u32) {
    if get(h, |l| std::mem::replace(&mut l.view, v)) == v { settle(h); return }
    w(h, |w| w.style = w.style & !LVS_TYPEMASK | match v { LV_VIEW_DETAILS => LVS_REPORT, LV_VIEW_SMALLICON => LVS_SMALLICON, LV_VIEW_LIST => LVS_LIST, _ => LVS_ICON });
    if v == LV_VIEW_DETAILS { make_head(h); } else if get(h, |l| l.wide) == 0 { let n = if style(h) & DATA != 0 { 0 } else { let f = font_of(get(h, |l| l.font)); get(h, |l| l.items.iter().filter_map(|x| x.words.first()?.0.clone()).collect::<Vec<_>>()).iter().map(|t| f.width(&crate::win::w(t))).max().unwrap_or(0) + look::scaled(60) }; get(h, |l| l.wide = n.min(look::scaled(260))); }
    get(h, |l| (l.top, l.sx, l.sy) = (0, 0, 0));
    measure(h);
    settle(h);
    let f = focused(h);
    if f >= 0 { show(h, f, false); }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sort_that_makes_no_sense_ends() {
        let v: Vec<usize> = (0..50).collect();
        assert_eq!(merge(v.clone(), &|a, b| b as i32 - a as i32), v.iter().rev().copied().collect::<Vec<_>>());
        // the same ones stay in their order, and one that always says "after" still gives every row back
        assert_eq!(merge(v.clone(), &|a, b| (a % 2) as i32 - (b % 2) as i32)[..3], [0, 2, 4]);
        let mut all = merge(v.clone(), &|_, _| 1);
        all.sort();
        assert_eq!(all, v);
    }
}
