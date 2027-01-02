//! Rows of buttons (ToolbarWindow32), with pictures, names or both.

use super::{images, input, kit::*, look, marks, msg, n::*, paint, res, us, w, Create, Kept, Named};
use crate::{facts::ui::*, gdi::{self, draw::mix, region::{Point, Rect}}, win::*};

#[derive(Clone, Default)]
struct One { image: i32, id: i32, state: u8, style: u8, data: usize, text: Words, cx: i32, r: Rect }
#[derive(Clone, Default, PartialEq)]
enum Words { #[default] None, Asked, Text(String) }
/// A picture that didn't come in a list: one of everybody's, or one cut out of a program's bitmap.
#[derive(Clone, Copy)]
enum Pic { Known(u32, u32), Cut(usize, i32) }
/// `lists`: the pictures as they are, under the mouse, off, and pressed.
#[derive(Default)]
struct Row { all: Vec<One>, font: usize, lists: [usize; 4], pics: Vec<Pic>, strings: Vec<String>, size: (i32, i32), pic: (i32, i32), pad: Option<(i32, i32)>, widths: (i32, i32), lines: i32, indent: i32, hot: i32, down: i32, over: bool, ex: u32, rows: i32, high: i32, to: usize, tips: usize, tools: usize, anchor: bool, arrow: bool }
static ALL: Kept<Row> = Kept::new();
fn style(h: usize) -> u32 { w(h, |w| w.style).unwrap_or(0) }
fn get<T: Default>(h: usize, f: impl FnOnce(&mut Row) -> T) -> T { ALL.with(h, f).unwrap_or_default() }
const LIST: u32 = TBSTYLE_LIST;

impl One {
    fn is(&self, s: u32) -> bool { self.state as u32 & s != 0 }
    fn kind(&self, s: u32) -> bool { self.style as u32 & s != 0 }
    fn sep(&self) -> bool { self.kind(BTNS_SEP) }
}
/// Whether a button's name is written on it, or only said when the mouse rests there.
fn written(o: &One, s: u32, ex: u32, lines: i32) -> bool { o.text != Words::None && lines > 0 && !o.sep() && (ex & TBSTYLE_EX_MIXEDBUTTONS == 0 || s & LIST == 0 || o.kind(BTNS_SHOWTEXT)) }
fn arrow_wide(o: &One, ex: u32) -> i32 { if o.kind(BTNS_DROPDOWN) && ex & TBSTYLE_EX_DRAWDDARROWS != 0 || o.kind(BTNS_WHOLEDROPDOWN) { look::scaled(15) } else { 0 } }

/// What the program keeps itself about a button is asked for (TBN_GETDISPINFO).
unsafe fn asked(h: usize, o: &One, want: u32) -> (String, i32) {
    #[repr(C)] #[derive(Clone, Copy)] struct N { mask: u32, id: i32, data: usize, image: i32, text: usize, room: i32 }
    let to = get(h, |r| r.to);
    let two = w(to, |w| w.wide).unwrap_or(true);
    let mut room = [0u16; 260];
    let mut n = N { mask: want, id: o.id, data: o.data, image: -1, text: room.as_mut_ptr() as usize, room: 260 };
    note_to(to, h, if two { TBN_GETDISPINFOW } else { TBN_GETDISPINFOA }, &mut n);
    (text_at(n.text, two), n.image)
}
unsafe fn name(h: usize, o: &One) -> String { match &o.text { Words::Text(t) => t.clone(), Words::Asked => asked(h, o, 2).0, Words::None => String::new() } }

/// Where each button is.
unsafe fn lay(h: usize) {
    let (client, s) = (super::size_of(h, false), style(h));
    let all = get(h, |r| r.all.clone());
    let names: Vec<String> = all.iter().map(|o| name(h, o)).collect();
    get(h, |r| {
        let f = font_of(r.font);
        let any = r.lists[0] != 0 || !r.pics.is_empty() || r.pic != (0, 0);
        let (pw, ph) = if r.lists[0] != 0 { images::size(r.lists[0]) } else if r.pic != (0, 0) { r.pic } else if any { (look::scaled(16), look::scaled(16)) } else { (0, 0) };
        let (px, py) = r.pad.unwrap_or((look::scaled(8), look::scaled(8)));
        let text: Vec<bool> = r.all.iter().map(|o| written(o, s, r.ex, r.lines)).collect();
        let some = text.iter().any(|t| *t);
        r.high = (ph + py * 2).max(if some { if s & LIST != 0 { f.height() + py * 2 } else { ph + f.height() * r.lines.clamp(1, 2) + py * 2 } } else { 0 }).max(if r.size.1 > 0 { r.size.1 } else { 0 });
        let own = |i: usize, o: &One| {
            let n = if text[i] { f.width(&crate::win::w(&paint::amp(&names[i]).0)) } else { 0 };
            let pic = if o.image == I_IMAGENONE as i32 && s & LIST != 0 { 0 } else { pw };
            (if s & LIST != 0 { pic + n + if n > 0 && pic > 0 { look::scaled(6) } else { 0 } } else { pic.max(n) }) + px * 2
        };
        // (without a wish of their own they're all as wide as the widest)
        let common = r.all.iter().enumerate().filter(|(_, o)| !o.sep() && !o.kind(BTNS_AUTOSIZE) && o.cx == 0).map(|(i, o)| own(i, o)).max().unwrap_or(0).max(r.size.0).max(r.widths.0);
        let common = if r.widths.1 > 0 { common.min(r.widths.1) } else { common };
        let (mut x, mut y, mut rows) = (r.indent, 0, 1);
        let n = r.all.len();
        for i in 0..n {
            let o = r.all[i].clone();
            if o.is(TBSTATE_HIDDEN) { r.all[i].r = Rect::default(); continue }
            let arrow = arrow_wide(&o, r.ex);
            let cx = if o.cx > 0 { o.cx } else if o.sep() { if o.image > 0 { o.image } else { look::scaled(9) } } else if o.kind(BTNS_AUTOSIZE) || s & LIST != 0 && text[i] { own(i, &o) + arrow } else { common + arrow };
            if s & TBSTYLE_WRAPABLE != 0 && x > r.indent && x + cx > client.r && !o.sep() { x = r.indent; y += r.high; rows += 1; }
            r.all[i].r = Rect::new(x, y, x + cx, y + r.high);
            x += cx;
            if o.is(TBSTATE_WRAP) { x = r.indent; y += r.high; if i + 1 < n { rows += 1; } }
        }
        r.rows = rows;
    });
    tools(h);
}
/// How much room it takes up around its buttons.
fn margin(h: usize) -> i32 { if style(h) & (CCS_NORESIZE | CCS_NOPARENTALIGN) != 0 { 0 } else { look::scaled(4) } }
/// Puts it where a row of buttons goes: over the whole width of its window, at the top or the bottom.
unsafe fn settle(h: usize) {
    lay(h);
    let (s, p) = (style(h), w(h, |w| w.parent).unwrap_or(0));
    if s & CCS_NORESIZE == 0 && super::exists(p) {
        let (around, own) = (super::size_of(p, false), w(h, |w| w.rect).unwrap_or_default());
        let high = get(h, |r| r.high * r.rows) + margin(h) * 2;
        let (x, y, cx) = if s & CCS_NOPARENTALIGN != 0 { (own.l, own.t, own.w()) } else { (0, match s & 3 { CCS_BOTTOM => around.b - high, CCS_NOMOVEY => own.t, _ => 0 }, around.r) };
        if (own.l, own.t, own.w(), own.h()) != (x, y, cx, high) { super::place(h, 0, x, y, cx, high, SWP_NOZORDER | SWP_NOACTIVATE); lay(h); }
    }
    paint::again(h);
}
/// A button as it is on the window.
fn shown(h: usize, o: &One) -> Rect { let m = margin(h); if o.r.empty() { o.r } else { o.r.moved(m, m) } }
fn at(h: usize, p: Point) -> i32 { let m = margin(h); get(h, |r| r.all.iter().position(|o| !o.sep() && o.r.moved(m, m).has(p.x, p.y)).map_or(-1, |i| i as i32)) }
fn index(h: usize, id: usize) -> i32 { get(h, |r| r.all.iter().position(|o| o.id == id as i32).map_or(-1, |i| i as i32)) }

/// The tips' list of buttons follows where they are.
unsafe fn tools(h: usize) {
    let (tips, had) = get(h, |r| (r.tips, r.tools));
    if tips == 0 { return }
    let all = get(h, |r| r.all.clone());
    let info = |id: usize, r: Rect| { let mut v = [0u64; 9]; v[0] = 72; v[1] = h as u64; v[2] = id as u64; v[3] = r.l as u32 as u64 | (r.t as u32 as u64) << 32; v[4] = r.r as u32 as u64 | (r.b as u32 as u64) << 32; v[6] = u64::MAX; v };
    for k in 0..had { let v = info(k, Rect::default()); msg::send(tips, TTM_DELTOOLW, 0, v.as_ptr() as isize); }
    for (k, o) in all.iter().enumerate() { let v = info(k, if o.sep() { Rect::default() } else { shown(h, o) }); msg::send(tips, TTM_ADDTOOLW, 0, v.as_ptr() as isize); }
    get(h, |r| r.tools = all.len());
}
/// A tip wants to know what to say: the button's name if it isn't written on it, or what the program says.
unsafe fn tip(h: usize, a: usize, b: isize) -> isize {
    let (code, k) = (*((b + 16) as *const u32), *((b + 8) as *const usize));
    if !matches!(code, TTN_GETDISPINFOW | TTN_GETDISPINFOA) { return 0 }
    let (o, to, s) = (get(h, |r| r.all.get(k).cloned()), get(h, |r| r.to), style(h));
    let Some(o) = o else { return 0 };
    let two = code == TTN_GETDISPINFOW;
    let (ex, lines) = get(h, |r| (r.ex, r.lines));
    let mut t = String::new();
    // NMTBGETINFOTIP: the program's own words for it
    #[repr(C)] #[derive(Clone, Copy)] struct N { text: usize, room: i32, id: i32, data: usize }
    let wide_to = w(to, |w| w.wide).unwrap_or(true);
    let mut room = [0u16; 260];
    let mut n = N { text: room.as_mut_ptr() as usize, room: 260, id: o.id, data: o.data };
    note_to(to, h, if wide_to { TBN_GETINFOTIPW } else { TBN_GETINFOTIPA }, &mut n);
    if room[0] != 0 { t = text_at(n.text, wide_to); }
    if t.is_empty() && o.text != Words::None && !written(&o, s, ex, lines) { t = name(h, &o); }
    if t.is_empty() {
        // (the older way: it's asked as if the tip were its own, by the button's command)
        *((b + 8) as *mut usize) = o.id as usize;
        let r = msg::send(to, WM_NOTIFY, o.id as usize, b);
        *((b + 8) as *mut usize) = k;
        return r
    }
    // (80 letters fit in the notice itself)
    let p = b as usize + 32;
    text_to(&t, p, 80, two);
    *((b + 24) as *mut usize) = p;
    let _ = a;
    0
}

unsafe fn draw(h: usize) {
    let Some((all, font, lists, pics, ex, hot, down, over, lines)) = ALL.with(h, |r| (r.all.clone(), r.font, r.lists, r.pics.clone(), r.ex, r.hot, r.down, r.over, r.lines)) else { return };
    let (s0, l, to) = (style(h), look::look(), get(h, |r| r.to));
    let plain = s0 & (TBSTYLE_TRANSPARENT | CCS_NOPARENTALIGN | CCS_NORESIZE) != 0;
    let back = if plain { paint::behind(h) } else { l.panel };
    let whole_off = s0 & WS_DISABLED != 0;
    painting(h, font, |d, s, r| {
        s.solid(r, back);
        if !plain && s0 & CCS_NODIVIDER == 0 { s.solid(if s0 & 3 == CCS_BOTTOM { Rect::new(r.l, r.t, r.r, r.t + 1) } else { Rect::new(r.l, r.b - 1, r.r, r.b) }, l.line); }
        let mut c0 = DrawnBar { d: Drawn { stage: CDDS_PREPAINT, dc: d, r, ..Drawn::default() }, ..DrawnBar::default() };
        let whole = note_to(to, h, NM_CUSTOMDRAW, &mut c0) as u32;
        if whole & CDRF_SKIPDEFAULT != 0 { return }
        let (pw, ph) = if lists[0] != 0 { images::size(lists[0]) } else { let p = get(h, |r| r.pic); if p != (0, 0) { p } else if pics.is_empty() { (0, 0) } else { (look::scaled(16), look::scaled(16)) } };
        for (i, o) in all.iter().enumerate() {
            let q = shown(h, o);
            if q.empty() || q.l >= r.r { continue }
            if o.sep() { let x = (q.l + q.r) / 2; s.solid(Rect::new(x, q.t + look::scaled(5), x + 1, q.b - look::scaled(5)), mix(back, l.dim, 90)); continue }
            let off = whole_off || !o.is(TBSTATE_ENABLED);
            let pressed = o.is(TBSTATE_PRESSED) || down == i as i32 && over;
            let on = o.is(TBSTATE_CHECKED);
            let under = hot == i as i32 && !off && (down < 0 || down == hot);
            let mut c = DrawnBar { d: Drawn { stage: CDDS_ITEMPREPAINT, dc: d, r: q, spec: o.id as usize, state: if pressed { CDIS_SELECTED } else { 0 } | if on { CDIS_CHECKED } else { 0 } | if under { CDIS_HOT } else { 0 } | if off { CDIS_DISABLED } else { 0 }, data: o.data }, ink: USUAL, face: USUAL, ink_hot: USUAL, face_hot: USUAL, hot: USUAL, ..DrawnBar::default() };
            let own = if whole & CDRF_NOTIFYITEMDRAW != 0 { note_to(to, h, NM_CUSTOMDRAW, &mut c) as u32 } else { 0 };
            if own & CDRF_SKIPDEFAULT != 0 { continue }
            let face = q.inner(look::scaled(1), look::scaled(1));
            let fill = if pressed { Some(l.button) } else if on { Some(l.select) } else if under { Some(l.hot) } else { None };
            if let Some(f) = fill { s.round(face, look::fine(6.0), Some(f), None); }
            let ink = if off { mix(back, l.dim, 130) } else if on && !pressed { l.on_select } else { color(c.ink, l.text) };
            let arrow = arrow_wide(o, ex);
            let mut t = Rect::new(q.l + look::scaled(4), q.t, q.r - look::scaled(4) - arrow, q.b);
            let says = written(o, s0, ex, lines);
            let text = if says { name(h, o) } else { String::new() };
            let image = if o.image == I_IMAGECALLBACK as i32 { asked(h, o, 1).1 } else { o.image };
            let has = image >= 0 && pw > 0;
            let f = font_of(font);
            let n = if says { f.width(&crate::win::w(&paint::amp(&text).0)) } else { 0 };
            let at = if s0 & LIST != 0 && says { let all = n + if has { pw + look::scaled(6) } else { 0 }; let x = t.l + ((t.w() - all) / 2).max(0); let p = (x, (q.t + q.b - ph) / 2); if has { t.l = x + pw + look::scaled(6); } else { t.l = x; } p }
                else { let high = ph + if says { f.height() } else { 0 }; let p = ((t.l + t.r - pw) / 2, (q.t + q.b - high) / 2); if says { t.t = p.1 + if has { ph } else { 0 }; t.b = t.t + f.height(); } p };
            if has {
                let n = (image & 0xffff) as u32;
                let count = if lists[0] != 0 { images::ImageList_GetImageCount(lists[0]) as u32 } else { 0 };
                if n < count { let (im, dim) = if off { if lists[2] != 0 { (lists[2], false) } else { (lists[0], true) } } else if pressed && lists[3] != 0 { (lists[3], false) } else if (under || pressed) && lists[1] != 0 { (lists[1], false) } else { (lists[0], false) }; images::paint(s, im, n as i32, at.0, at.1, dim); }
                else { match pics.get((n - count) as usize) { Some(Pic::Known(set, k)) => marks::draw(s, Rect::new(at.0, at.1, at.0 + pw, at.1 + ph), *set, *k, ink), Some(Pic::Cut(im, k)) => images::paint(s, *im, *k, at.0, at.1, off), None => {} } }
            }
            if says { gdi::SetTextColor(d, gdi::draw::swap(ink)); paint::text_in(d, &text, &mut t, if s0 & LIST != 0 { 0x8024 } else { 0x8025 } | if s0 & TBSTYLE_NOPREFIX != 0 || o.kind(BTNS_NOPREFIX) { 0x800 } else { 0 }); }
            if arrow > 0 { look::chevron(s, Rect::new(q.r - arrow, q.t, q.r - look::scaled(3), q.b), 0, if off { ink } else { l.dim }); }
            if own & CDRF_NOTIFYPOSTPAINT != 0 { c.d.stage = CDDS_ITEMPOSTPAINT; note_to(to, h, NM_CUSTOMDRAW, &mut c); }
        }
        if whole & CDRF_NOTIFYPOSTPAINT != 0 { c0.d.stage = CDDS_POSTPAINT; note_to(to, h, NM_CUSTOMDRAW, &mut c0); }
    })
}

unsafe fn hot(h: usize, i: i32, why: u32) {
    let was = get(h, |r| r.hot);
    if was == i { return }
    let id = |k: i32| get(h, |r| r.all.get(k as usize).map_or(-1, |o| o.id));
    let mut n = [if was >= 0 { id(was) } else { 0 }, if i >= 0 { id(i) } else { 0 }, (why | if was < 0 { HICF_ENTERING } else if i < 0 { HICF_LEAVING } else { 0 }) as i32];
    if note_to(get(h, |r| r.to), h, TBN_HOTITEMCHANGE, &mut n) != 0 { return }
    get(h, |r| r.hot = i);
    paint::again(h);
}
/// The button's own list opens: the program shows it, and until it's closed the button stays down.
unsafe fn drop_down(h: usize, i: i32) -> bool {
    let Some(o) = get(h, |r| { r.down = i; r.over = true; r.all.get(i as usize).cloned() }) else { return false };
    paint::again(h);
    paint::update(h);
    let mut n = NmToolbar { id: o.id, b: TbButton { image: o.image, id: o.id, state: o.state, style: o.style, rest: [0; 6], data: o.data, text: 0 }, r: shown(h, &o), ..NmToolbar::default() };
    let r = note_to(get(h, |r| r.to), h, TBN_DROPDOWN, &mut n) as u32;
    get(h, |r| { r.down = -1; r.over = false; });
    paint::again(h);
    r == TBDDRET_NODEFAULT
}
unsafe fn press(h: usize, i: i32) {
    let Some(o) = get(h, |r| r.all.get(i as usize).cloned()) else { return };
    if !o.is(TBSTATE_ENABLED) { return }
    if o.kind(BTNS_CHECK) { check(h, i, o.kind(BTNS_GROUP) || !o.is(TBSTATE_CHECKED)); }
    msg::send(get(h, |r| r.to), WM_COMMAND, o.id as usize & 0xffff, h as isize);
}
/// Turns one on or off; of those that belong together only one is on.
unsafe fn check(h: usize, i: i32, on: bool) {
    get(h, |r| {
        let Some(o) = r.all.get(i as usize) else { return };
        if on && o.kind(BTNS_GROUP) {
            let (mut a, mut b) = (i as usize, i as usize);
            while a > 0 && r.all[a - 1].kind(BTNS_GROUP) && !r.all[a - 1].sep() { a -= 1; }
            while b + 1 < r.all.len() && r.all[b + 1].kind(BTNS_GROUP) && !r.all[b + 1].sep() { b += 1; }
            for o in &mut r.all[a..=b] { o.state &= !(TBSTATE_CHECKED as u8); }
        }
        let o = &mut r.all[i as usize];
        if on { o.state |= TBSTATE_CHECKED as u8 } else { o.state &= !(TBSTATE_CHECKED as u8) }
    });
    paint::again(h);
}

/// What a button's name is given as: a text, a number in the row's own list of texts, or a question.
unsafe fn words(h: usize, t: isize, two: bool) -> Words { if t == -1 || asks(t as usize) { Words::Asked } else if (0..65536).contains(&t) { get(h, |r| r.strings.get(t as usize).cloned()).map_or(Words::None, Words::Text) } else { Words::Text(text_at(t as usize, two)) } }
unsafe fn insert(h: usize, i: usize, b: &TbButton, two: bool) {
    let text = if b.style as u32 & BTNS_SEP != 0 { Words::None } else { words(h, b.text, two) };
    get(h, |r| { let i = i.min(r.all.len()); r.all.insert(i, One { image: b.image, id: b.id, state: b.state, style: b.style, data: b.data, text, cx: 0, r: Rect::default() }); });
}
/// A list of texts, each ending in a 0 and the last in two; or one in the program's resources, whose first letter says what parts them.
unsafe fn add_strings(h: usize, inst: usize, t: usize, two: bool) -> isize {
    let first = get(h, |r| r.strings.len());
    let mut v = Vec::new();
    if inst != 0 && t < 65536 { if let Some(s) = res::string(inst, t as u32) { let s = String::from_utf16_lossy(s); if let Some(c) = s.chars().next() { v.extend(s[c.len_utf8()..].split(c).filter(|x| !x.is_empty()).map(String::from)); } } }
    else if t != 0 { let mut p = t; loop { let s = text_at(p, two); if s.is_empty() { break } p += if two { (s.encode_utf16().count() + 1) * 2 } else { s.len() + 1 }; v.push(s); } }
    get(h, |r| r.strings.extend(v));
    first as isize
}
/// Pictures of everybody's, or cut out of a bitmap. Gives the number of the first.
unsafe fn add_pictures(h: usize, n: usize, inst: usize, id: usize) -> isize {
    let (first, pic) = get(h, |r| (r.pics.len(), r.pic));
    if inst as i32 == -1 { let set = id as u32; get(h, |r| r.pics.extend((0..marks::many(set)).map(|k| Pic::Known(set, k)))); return first as isize }
    let b = if inst != 0 { res::LoadImageW(inst, id as _, 0, 0, 0, 0x2000) } else { id };
    let Some(p) = gdi::bitmap(b) else { return -1 };
    let (w, e) = if pic != (0, 0) { pic } else { (16, 15) };
    let im = images::ImageList_Create(w, e, 0, 0, 0);
    // (the grey of Windows' old buttons, or else what's in the corner, is where nothing is)
    let corner = p.get(0, 0) & 0xffffff;
    images::ImageList_AddMasked(im, b, if corner == 0xc0c0c0 { 0xc0c0c0 } else { USUAL });
    let n = if n > 0 { n as i32 } else { images::ImageList_GetImageCount(im) };
    get(h, |r| { r.pic = (w, e); r.pics.extend((0..n).map(|k| Pic::Cut(im, k))); });
    first as isize
}

pub unsafe extern "win64" fn bar(h: usize, m: u32, a: usize, b: isize) -> isize {
    if m == WM_NCCREATE {
        let p = w(h, |w| { w.style &= !WS_BORDER; w.parent }).unwrap_or(0);
        ALL.put(h, Row { hot: -1, down: -1, lines: 1, rows: 1, to: p, ..Row::default() });
        return msg::DefWindowProcW(h, m, a, b)
    }
    if !ALL.has(h) { return msg::DefWindowProcW(h, m, a, b) }
    let s = style(h);
    let bit = |id: usize, f: u32| { let i = index(h, id); if i < 0 { -1 } else { get(h, |r| r.all[i as usize].is(f)) as isize } };
    let turn = |id: usize, f: u32, on: bool| -> isize { let i = index(h, id); if i < 0 { return 0 } get(h, |r| { let o = &mut r.all[i as usize]; if on { o.state |= f as u8 } else { o.state &= !(f as u8) } }); unsafe { if f == TBSTATE_HIDDEN { settle(h); } else { paint::again(h); } } 1 };
    match m {
        WM_CREATE => {
            if s & TBSTYLE_TOOLTIPS != 0 { let inst = w(h, |w| w.inst).unwrap_or(0); let t = super::create(Create { ex: 0, class: Named::Text("tooltips_class32".into()), text: Vec::new(), style: WS_POPUP, x: 0, y: 0, w: 0, h: 0, parent: h, menu: 0, inst, with: 0 }); get(h, |r| r.tips = t); }
            settle(h);
            0
        }
        WM_NCDESTROY => { if let Some(r) = ALL.take(h) { let mut all: Vec<usize> = r.pics.iter().filter_map(|p| match p { Pic::Cut(i, _) => Some(*i), _ => None }).collect(); all.dedup(); for i in all { images::ImageList_Destroy(i); } if r.tips != 0 && super::exists(r.tips) { super::destroy(r.tips, true); } } 0 }
        WM_SIZE => { settle(h); 0 }
        WM_ERASEBKGND => 1,
        WM_PAINT => { draw(h); 0 }
        WM_ENABLE => { paint::again(h); 0 }
        WM_SETFONT => { get(h, |r| r.font = a); settle(h); 0 }
        WM_GETFONT => get(h, |r| r.font) as isize,
        WM_GETDLGCODE => DLGC_WANTARROWS as isize,
        WM_NOTIFY => { if *(b as *const usize) == get(h, |r| r.tips) { tip(h, a, b) } else { msg::send(get(h, |r| r.to), m, a, b) } }
        WM_COMMAND | WM_DRAWITEM | WM_MEASUREITEM => msg::send(get(h, |r| r.to), m, a, b),
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            let p = super::unpack(b);
            let i = at(h, p);
            let Some(o) = get(h, |r| r.all.get(i as usize).cloned()).filter(|o| i >= 0 && o.is(TBSTATE_ENABLED)) else { return 0 };
            let q = shown(h, &o);
            let arrow = arrow_wide(&o, get(h, |r| r.ex));
            if o.kind(BTNS_WHOLEDROPDOWN) || o.kind(BTNS_DROPDOWN) && (arrow == 0 || p.x >= q.r - arrow) { drop_down(h, i); return 0 }
            get(h, |r| { r.down = i; r.over = true; });
            input::SetCapture(h);
            paint::again(h);
            0
        }
        WM_MOUSEMOVE => {
            let p = super::unpack(b);
            let (i, down) = (at(h, p), get(h, |r| r.down));
            if down >= 0 { if get(h, |r| std::mem::replace(&mut r.over, i == down) != (i == down)) { paint::again(h); } return 0 }
            hot(h, i, HICF_MOUSE);
            watch_leaving(h);
            0
        }
        WM_MOUSELEAVE => { hot(h, -1, HICF_MOUSE); 0 }
        WM_LBUTTONUP => {
            let (down, over) = get(h, |r| (std::mem::replace(&mut r.down, -1), std::mem::take(&mut r.over)));
            if us(|u| u.capture) == h { input::ReleaseCapture(); }
            paint::again(h);
            let p = super::unpack(b);
            let id = get(h, |r| r.all.get(down as usize).map_or(-1i32, |o| o.id));
            if down >= 0 && over { press(h, down); }
            if super::exists(h) { #[repr(C)] #[derive(Clone, Copy)] struct N { spec: usize, data: usize, pt: Point, hit: isize } note_to(get(h, |r| r.to), h, NM_CLICK, &mut N { spec: id as isize as usize, data: 0, pt: p, hit: 0 }); }
            0
        }
        WM_RBUTTONUP => { #[repr(C)] #[derive(Clone, Copy)] struct N { spec: usize, data: usize, pt: Point, hit: isize } let p = super::unpack(b); let i = at(h, p); let id = get(h, |r| r.all.get(i as usize).map_or(-1i32, |o| o.id)); if note_to(get(h, |r| r.to), h, NM_RCLICK, &mut N { spec: id as isize as usize, data: 0, pt: p, hit: 0 }) == 0 { let c = input::cursor(); msg::send(w(h, |w| w.parent).unwrap_or(0), WM_CONTEXTMENU, h, super::pack(c.x, c.y)); } 0 }
        WM_CAPTURECHANGED => { get(h, |r| { r.down = -1; r.over = false; }); paint::again(h); 0 }
        WM_KEYDOWN => {
            let (at, n) = get(h, |r| (r.hot, r.all.len() as i32));
            match a as u32 {
                VK_LEFT | VK_UP | VK_RIGHT | VK_DOWN => { let step = if matches!(a as u32, VK_LEFT | VK_UP) { -1 } else { 1 }; let mut i = at + step; while (0..n).contains(&i) { if get(h, |r| { let o = &r.all[i as usize]; !o.sep() && o.is(TBSTATE_ENABLED) && !o.is(TBSTATE_HIDDEN) }) { hot(h, i, HICF_ARROWKEYS); break } i += step; } }
                VK_RETURN | VK_SPACE if at >= 0 => press(h, at),
                _ => {}
            }
            0
        }

        TB_BUTTONSTRUCTSIZE => 0,
        TB_BUTTONCOUNT => get(h, |r| r.all.len()) as isize,
        TB_ADDBUTTONSA | TB_ADDBUTTONSW => { let all = gdi::slice(b as *const TbButton, a as i32); for x in all { insert(h, usize::MAX, x, m == TB_ADDBUTTONSW); } settle(h); 1 }
        TB_INSERTBUTTONA | TB_INSERTBUTTONW => { insert(h, a, &*(b as *const TbButton), m == TB_INSERTBUTTONW); settle(h); 1 }
        TB_DELETEBUTTON => { let ok = get(h, |r| { if a < r.all.len() { r.all.remove(a); r.hot = -1; true } else { false } }); settle(h); ok as isize }
        TB_MOVEBUTTON => { let ok = get(h, |r| { if a >= r.all.len() { return false } let o = r.all.remove(a); let to = (b as usize).min(r.all.len()); r.all.insert(to, o); true }); settle(h); ok as isize }
        TB_GETBUTTON => { let Some(o) = get(h, |r| r.all.get(a).cloned()) else { return 0 }; *(b as *mut TbButton) = TbButton { image: o.image, id: o.id, state: o.state, style: o.style, rest: [0; 6], data: o.data, text: if o.text == Words::Asked { -1 } else { 0 } }; 1 }
        TB_COMMANDTOINDEX => index(h, a) as isize,
        TB_SETCMDID => get(h, |r| r.all.get_mut(a).map(|o| o.id = b as i32).is_some()) as isize,
        TB_ENABLEBUTTON => turn(a, TBSTATE_ENABLED, b & 0xffff != 0),
        TB_CHECKBUTTON => { let i = index(h, a); if i < 0 { return 0 } check(h, i, b & 0xffff != 0); 1 }
        TB_PRESSBUTTON => turn(a, TBSTATE_PRESSED, b & 0xffff != 0),
        TB_HIDEBUTTON => turn(a, TBSTATE_HIDDEN, b & 0xffff != 0),
        TB_INDETERMINATE => turn(a, TBSTATE_INDETERMINATE, b & 0xffff != 0),
        TB_MARKBUTTON => turn(a, TBSTATE_MARKED, b & 0xffff != 0),
        TB_ISBUTTONENABLED => bit(a, TBSTATE_ENABLED), TB_ISBUTTONCHECKED => bit(a, TBSTATE_CHECKED), TB_ISBUTTONPRESSED => bit(a, TBSTATE_PRESSED), TB_ISBUTTONHIDDEN => bit(a, TBSTATE_HIDDEN), TB_ISBUTTONINDETERMINATE => bit(a, TBSTATE_INDETERMINATE), TB_ISBUTTONHIGHLIGHTED => bit(a, TBSTATE_MARKED),
        TB_GETSTATE => { let i = index(h, a); if i < 0 { -1 } else { get(h, |r| r.all[i as usize].state) as isize } }
        TB_SETSTATE => { let i = index(h, a); if i < 0 { return 0 } let moved = get(h, |r| { let o = &mut r.all[i as usize]; let was = std::mem::replace(&mut o.state, b as u8); (was ^ o.state) as u32 & (TBSTATE_HIDDEN | TBSTATE_WRAP) != 0 }); if moved { settle(h); } else { paint::again(h); } 1 }
        TB_GETBITMAP => { let i = index(h, a); get(h, |r| r.all.get(i as usize).map_or(0, |o| o.image)) as isize }
        TB_CHANGEBITMAP => { let i = index(h, a); let ok = get(h, |r| r.all.get_mut(i as usize).map(|o| o.image = b as i32).is_some()); paint::again(h); ok as isize }
        TB_GETBUTTONINFOA | TB_GETBUTTONINFOW => {
            let p = b as *mut TbInfo;
            let k = (*p).mask;
            let i = if k & TBIF_BYINDEX != 0 { a as i32 } else { index(h, a) };
            let Some(o) = get(h, |r| r.all.get(i as usize).cloned()) else { return -1 };
            if k & TBIF_COMMAND != 0 { (*p).id = o.id; }
            if k & TBIF_IMAGE != 0 { (*p).image = o.image; }
            if k & TBIF_STATE != 0 { (*p).state = o.state; }
            if k & TBIF_STYLE != 0 { (*p).style = o.style; }
            if k & TBIF_SIZE != 0 { (*p).cx = o.r.w() as u16; }
            if k & TBIF_LPARAM != 0 { (*p).data = o.data; }
            if k & TBIF_TEXT != 0 { text_to(&name(h, &o), (*p).text, (*p).room, m == TB_GETBUTTONINFOW); }
            i as isize
        }
        TB_SETBUTTONINFOA | TB_SETBUTTONINFOW => {
            let p = b as *const TbInfo;
            let k = (*p).mask;
            let i = if k & TBIF_BYINDEX != 0 { a as i32 } else { index(h, a) };
            let text = if k & TBIF_TEXT != 0 { Some(if asks((*p).text) { Words::Asked } else if (*p).text == 0 { Words::None } else { Words::Text(text_at((*p).text, m == TB_SETBUTTONINFOW)) }) } else { None };
            let ok = get(h, |r| r.all.get_mut(i as usize).map(|o| {
                if k & TBIF_COMMAND != 0 { o.id = (*p).id; }
                if k & TBIF_IMAGE != 0 { o.image = (*p).image; }
                if k & TBIF_STATE != 0 { o.state = (*p).state; }
                if k & TBIF_STYLE != 0 { o.style = (*p).style; }
                if k & TBIF_SIZE != 0 { o.cx = (*p).cx as i32; }
                if k & TBIF_LPARAM != 0 { o.data = (*p).data; }
                if let Some(t) = text { o.text = t; }
            }).is_some());
            settle(h);
            ok as isize
        }
        TB_GETBUTTONTEXTA | TB_GETBUTTONTEXTW => { let i = index(h, a); let Some(o) = get(h, |r| r.all.get(i as usize).cloned()) else { return -1 }; let t = name(h, &o); if b != 0 { text_to(&t, b as usize, 32767, m == TB_GETBUTTONTEXTW); } if m == TB_GETBUTTONTEXTW { t.encode_utf16().count() as isize } else { t.len() as isize } }
        TB_ADDSTRINGA | TB_ADDSTRINGW => add_strings(h, a, b as usize, m == TB_ADDSTRINGW),
        TB_ADDBITMAP => { let p = b as *const usize; let r = add_pictures(h, a, *p, *p.add(1)); settle(h); r }
        TB_LOADIMAGES => { let n = marks::many(a as u32); get(h, |r| r.pics.extend((0..n).map(|k| Pic::Known(a as u32, k)))); settle(h); n as isize }
        TB_SETBITMAPSIZE => { let p = super::unpack(b); get(h, |r| r.pic = (p.x, p.y)); settle(h); 1 }
        TB_SETBUTTONSIZE => { let p = super::unpack(b); get(h, |r| r.size = (p.x, p.y)); settle(h); 1 }
        TB_GETBUTTONSIZE => { let (cx, cy) = get(h, |r| (r.all.iter().find(|o| !o.sep()).map_or(r.size.0.max(look::scaled(32)), |o| o.r.w()), r.high)); super::pack(cx, cy) }
        TB_SETBUTTONWIDTH => { let p = super::unpack(b); get(h, |r| r.widths = (p.x, p.y)); settle(h); 1 }
        TB_SETINDENT => { get(h, |r| r.indent = a as i32); settle(h); 1 }
        TB_SETMAXTEXTROWS => { get(h, |r| r.lines = a as i32); settle(h); 1 }
        TB_GETTEXTROWS => get(h, |r| r.lines) as isize,
        TB_GETPADDING => { let (x, y) = get(h, |r| r.pad.unwrap_or((look::scaled(8), look::scaled(8)))); super::pack(x * 2, y * 2) }
        TB_SETPADDING => { let p = super::unpack(b); let was = bar(h, TB_GETPADDING, 0, 0); get(h, |r| r.pad = Some((p.x / 2, p.y / 2))); settle(h); was }
        TB_AUTOSIZE => { settle(h); 0 }
        TB_GETITEMRECT | TB_GETRECT => { let i = if m == TB_GETRECT { index(h, a) } else { a as i32 }; let Some(o) = get(h, |r| r.all.get(i as usize).cloned()).filter(|o| !o.is(TBSTATE_HIDDEN)) else { return 0 }; *(b as *mut Rect) = shown(h, &o); 1 }
        TB_GETITEMDROPDOWNRECT => { let Some(o) = get(h, |r| r.all.get(a).cloned()) else { return 0 }; let (q, n) = (shown(h, &o), arrow_wide(&o, get(h, |r| r.ex))); *(b as *mut Rect) = Rect::new(q.r - n, q.t, q.r, q.b); 1 }
        TB_HITTEST => { let p = *(b as *const Point); let i = at(h, p); if i >= 0 { return i as isize } let m = margin(h); let near = get(h, |r| r.all.iter().position(|o| o.sep() && o.r.moved(m, m).has(p.x, p.y)).map_or(r.all.len() as i32, |i| i as i32)); -(near as isize).max(1) }
        TB_GETROWS => get(h, |r| r.rows) as isize,
        TB_SETROWS => { if b != 0 { *(b as *mut Rect) = super::size_of(h, false); } 0 }
        TB_GETMAXSIZE | TB_GETIDEALSIZE => { let (x, y) = get(h, |r| (r.all.iter().map(|o| o.r.r).max().unwrap_or(0), r.high * r.rows)); let p = b as *mut i32; if m == TB_GETMAXSIZE { *p = x; *p.add(1) = y; } else if a == 0 { *p = x; } else { *p.add(1) = y; } 1 }
        TB_GETIMAGELIST => get(h, |r| r.lists[0]) as isize, TB_GETHOTIMAGELIST => get(h, |r| r.lists[1]) as isize, TB_GETDISABLEDIMAGELIST => get(h, |r| r.lists[2]) as isize, TB_GETPRESSEDIMAGELIST => get(h, |r| r.lists[3]) as isize,
        TB_SETIMAGELIST | TB_SETHOTIMAGELIST | TB_SETDISABLEDIMAGELIST | TB_SETPRESSEDIMAGELIST => { if a != 0 { return 0 } let k = match m { TB_SETIMAGELIST => 0, TB_SETHOTIMAGELIST => 1, TB_SETDISABLEDIMAGELIST => 2, _ => 3 }; let was = get(h, |r| std::mem::replace(&mut r.lists[k], b as usize)); settle(h); was as isize }
        TB_GETIMAGELISTCOUNT => 1,
        TB_GETSTYLE => s as isize,
        TB_SETSTYLE => { w(h, |w| w.style = w.style & 0xffff_0000 | b as u32 & 0xffff); settle(h); 0 }
        TB_GETEXTENDEDSTYLE => get(h, |r| r.ex) as isize,
        TB_SETEXTENDEDSTYLE => { let was = get(h, |r| { let k = if a == 0 { u32::MAX } else { a as u32 }; let was = r.ex; r.ex = was & !k | b as u32 & k; was }); settle(h); was as isize }
        TB_SETPARENT => get(h, |r| std::mem::replace(&mut r.to, a)) as isize,
        TB_GETTOOLTIPS => get(h, |r| r.tips) as isize,
        TB_SETTOOLTIPS => { get(h, |r| { r.tips = a; r.tools = 0; }); tools(h); 0 }
        TB_GETHOTITEM => get(h, |r| r.hot) as isize,
        TB_SETHOTITEM => { let was = get(h, |r| r.hot); hot(h, a as i32, HICF_OTHER); was as isize }
        TB_GETANCHORHIGHLIGHT => get(h, |r| r.anchor) as isize,
        TB_SETANCHORHIGHLIGHT => get(h, |r| std::mem::replace(&mut r.anchor, a != 0)) as isize,
        TB_GETUNICODEFORMAT | TB_SETUNICODEFORMAT => 1,
        TB_GETBITMAPFLAGS => 0,
        // (changing which buttons there are in a window of its own isn't here, and nothing is kept in the registry: each says no)
        TB_CUSTOMIZE | TB_SAVERESTOREA | TB_SAVERESTOREW | TB_MAPACCELERATORA | TB_MAPACCELERATORW => 0,
        TB_SETDRAWTEXTFLAGS | TB_SETLISTGAP | TB_SETBOUNDINGSIZE | TB_SETCOLORSCHEME | TB_SETWINDOWTHEME | TB_SETINSERTMARK | TB_SETINSERTMARKCOLOR => 0,
        _ => msg::DefWindowProcW(h, m, a, b),
    }
}

win! {
    fn CreateToolbarEx(p: usize, style: u32, id: u32, pictures: i32, inst: usize, bitmap: usize, all: *const TbButton, n: i32, cx: i32, cy: i32, px: i32, py: i32, size: u32) -> usize {
        let h = super::create(Create { ex: 0, class: Named::Text("ToolbarWindow32".into()), text: Vec::new(), style: style | WS_CHILD, x: 0, y: 0, w: 100, h: 30, parent: p, menu: id as usize, inst: 0, with: 0 });
        if h == 0 { return 0 }
        if px > 0 && py > 0 { get(h, |r| r.pic = (px, py)); }
        if cx > 0 && cy > 0 { get(h, |r| r.size = (cx, cy)); }
        if bitmap != 0 || inst as i32 == -1 { add_pictures(h, pictures.max(0) as usize, inst, bitmap); }
        for x in gdi::slice(all, n) { insert(h, usize::MAX, x, true); }
        settle(h);
        h
    }
}
