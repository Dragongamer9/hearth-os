//! A field for a date or a time (SysDateTimePick32): each of its parts is typed or turned by itself, and a month drops down from it (month.rs).

use super::{exists, input, kit::*, look, month::{self, good, month_days, of_parts, weekday}, msg, n::*, paint, us, w, Create, Kept, Named};
use crate::{facts::ui::*, gdi::{draw::Surf, region::Rect}, k32::Parts, said};

/// A part of what's shown: which letter of the pattern it's from and how many, or text that stays (then the letter is ').
#[derive(Clone, PartialEq, Debug)]
struct Part { kind: char, n: usize, text: String }
/// Cuts a pattern ("M/d/yyyy", "h:mm:ss tt") into its parts. X's are the program's own.
fn cut(f: &str) -> Vec<Part> {
    let (c, mut out, mut i): (Vec<char>, Vec<Part>, usize) = (f.chars().collect(), Vec::new(), 0);
    let stays = |out: &mut Vec<Part>, t: String| match out.last_mut() { Some(p) if p.kind == '\'' => p.text.push_str(&t), _ => out.push(Part { kind: '\'', n: 0, text: t }) };
    while i < c.len() {
        if c[i] == '\'' { let mut t = String::new(); i += 1; while i < c.len() { if c[i] == '\'' { if c.get(i + 1) == Some(&'\'') { i += 1; } else { break } } t.push(c[i]); i += 1; } i += 1; stays(&mut out, t); continue }
        let n = c[i..].iter().take_while(|x| **x == c[i]).count();
        if "dMyhHmstX".contains(c[i]) { out.push(Part { kind: c[i], n, text: String::new() }); } else { stays(&mut out, c[i].to_string().repeat(n)); }
        i += n;
    }
    out
}
/// (the day of the week follows from the rest)
fn edits(p: &Part) -> bool { p.kind != '\'' && !(p.kind == 'd' && p.n > 2) }
/// One part up or down. Each goes round by itself: after December comes January of the same year.
fn turned(t: &Parts, kind: char, by: i32) -> Parts {
    let mut t = *t;
    let round = |v: u16, a: i32, b: i32| ((v as i32 - a + by).rem_euclid(b - a + 1) + a) as u16;
    match kind { 'y' => t[0] = (t[0] as i32 + by).clamp(1601, 9999) as u16, 'M' => t[1] = round(t[1], 1, 12), 'd' => t[3] = round(t[3], 1, month_days(t[0] as i32, t[1] as i32)), 'h' | 'H' => t[4] = round(t[4], 0, 23), 'm' => t[5] = round(t[5], 0, 59), 's' => t[6] = round(t[6], 0, 59), 't' => t[4] = (t[4] + 12) % 24, _ => {} }
    right(t)
}
/// A day that the month doesn't have becomes its last, and the day of the week is the right one.
fn right(mut t: Parts) -> Parts { t[3] = t[3].min(month_days(t[0] as i32, t[1] as i32) as u16); t[2] = weekday(of_parts(&t)) as u16; t }
/// A number typed into a part. None: it can't be.
fn typed(t: &Parts, kind: char, v: u32) -> Option<Parts> {
    let mut t = *t;
    match kind {
        'y' => t[0] = if v < 100 { (if v < 50 { 2000 } else { 1900 } + v) as u16 } else if (1601..=9999).contains(&v) { v as u16 } else { return None },
        'M' if (1..=12).contains(&v) => t[1] = v as u16,
        'd' if v >= 1 && v as i32 <= month_days(t[0] as i32, t[1] as i32) => t[3] = v as u16,
        'h' if v <= 23 => t[4] = if v > 12 || v == 0 { v as u16 } else { v as u16 % 12 + if t[4] >= 12 { 12 } else { 0 } },
        'H' if v <= 23 => t[4] = v as u16,
        'm' if v <= 59 => t[5] = v as u16,
        's' if v <= 59 => t[6] = v as u16,
        _ => return None,
    }
    Some(right(t))
}

/// `none`: its check is off, so it says no date. `on`: the part the keys go to (-1: the check). `digits`: what's typed into it so far. `before`: what it was
/// when its month was opened.
struct Field { t: Parts, none: bool, format: String, parts: Vec<Part>, on: i32, digits: String, font: usize, range: [Option<Parts>; 2], open: usize, before: (Parts, bool), hot: bool, turn: usize, month: (usize, u32, [Option<u32>; 6]) }
static ALL: Kept<Field> = Kept::new();
fn style(h: usize) -> u32 { w(h, |w| w.style).unwrap_or(0) }
fn get<T: Default>(h: usize, f: impl FnOnce(&mut Field) -> T) -> T { ALL.with(h, f).unwrap_or_default() }
fn usual(s: u32) -> &'static str { if s & DTS_TIMEFORMAT == DTS_TIMEFORMAT { "h:mm:ss tt" } else if s & DTS_LONGDATEFORMAT != 0 && s & DTS_SHORTDATECENTURYFORMAT != DTS_SHORTDATECENTURYFORMAT { "dddd, MMMM d, yyyy" } else { "M/d/yyyy" } }
fn drops(s: u32) -> bool { s & DTS_UPDOWN == 0 }
fn set_format(h: usize, f: &str) { let f = if f.is_empty() { usual(style(h)).to_string() } else { f.to_string() }; get(h, |x| { x.parts = cut(&f); x.format = f; x.digits.clear(); x.on = x.parts.iter().position(edits).map_or(-1, |i| i as i32); }); }

// ---- what the program is told
#[repr(C)] #[derive(Clone, Copy)]
struct Changed { flags: u32, t: Parts }
unsafe fn tell(h: usize) { let (t, none) = get(h, |x| (x.t, x.none)); note(h, DTN_DATETIMECHANGE, &mut Changed { flags: none as u32, t: if none { [0; 8] } else { t } }); }
/// NMDATETIMEFORMAT whole: where the text is may be changed, or it's written into the room behind.
#[repr(C)]
struct Format { h: usize, id: usize, code: u32, gap: u32, what: usize, t: Parts, text: usize, room: [u16; 64] }
/// What a part of the program's own says.
unsafe fn own_text(h: usize, p: &Part) -> String {
    let (parent, id) = w(h, |w| (w.parent, w.id)).unwrap_or_default();
    let two = wide_around(h);
    let pattern = "X".repeat(p.n);
    let what = if two { crate::com::Low::text(&pattern) } else { crate::com::Low::bytes(format!("{pattern}\0").as_bytes()) };
    let mut f = Box::new(Format { h, id, code: if two { DTN_FORMATW } else { DTN_FORMATA }, gap: 0, what: what.at(), t: get(h, |x| x.t), text: 0, room: [0; 64] });
    f.text = f.room.as_ptr() as usize;
    msg::send(parent, WM_NOTIFY, id, &raw mut *f as isize);
    text_at(f.text, two)
}
unsafe fn own_width(h: usize, p: &Part) -> i32 {
    let two = wide_around(h);
    let pattern = "X".repeat(p.n);
    let what = if two { crate::com::Low::text(&pattern) } else { crate::com::Low::bytes(format!("{pattern}\0").as_bytes()) };
    #[repr(C)] #[derive(Clone, Copy)]
    struct Asked { what: usize, size: [i32; 2] }
    let mut a = Asked { what: what.at(), size: [0; 2] };
    note(h, if two { DTN_FORMATQUERYW } else { DTN_FORMATQUERYA }, &mut a);
    a.size[0]
}

unsafe fn said_of(h: usize, p: &Part) -> String { match p.kind { '\'' => p.text.clone(), 'X' => own_text(h, p), k => said::after(&get(h, |x| x.t), &k.to_string().repeat(p.n)) } }
unsafe fn whole(h: usize) -> String { let mut t = String::new(); for p in get(h, |x| x.parts.clone()) { t += &said_of(h, &p); } t }
fn button(h: usize) -> Rect { let r = super::size_of(h, false); let n = look::scaled(if drops(style(h)) { 26 } else { 20 }).min(r.w() / 2); Rect::new(r.r - n, r.t, r.r, r.b) }
fn check(h: usize) -> Rect { if style(h) & DTS_SHOWNONE == 0 { return Rect::default() } let (r, z) = (super::size_of(h, false), look::scaled(16)); Rect::new(look::scaled(8), (r.h() - z) / 2, look::scaled(8) + z, (r.h() + z) / 2) }
/// Each part's place and what it says.
unsafe fn laid(h: usize) -> Vec<(Rect, String)> {
    let (r, c, f) = (super::size_of(h, false), check(h), font_of(get(h, |x| x.font)));
    let mut x = if c.empty() { look::scaled(8) } else { c.r + look::scaled(8) };
    let (on, digits) = get(h, |x| (x.on, x.digits.clone()));
    let mut out = Vec::new();
    for (i, p) in get(h, |x| x.parts.clone()).iter().enumerate() {
        let t = if i as i32 == on && !digits.is_empty() { digits.clone() } else { said_of(h, p) };
        let mut n = f.width(&crate::win::w(&t));
        if p.kind == 'X' { n = n.max(own_width(h, p)); }
        out.push((Rect::new(x, r.t, x + n, r.b), t));
        x += n;
    }
    out
}
unsafe fn draw(h: usize, d: usize, s: &Surf, r: Rect) {
    let (l, st) = (look::look(), style(h));
    let (on, none, hot, open) = get(h, |x| (x.on, x.none, x.hot, x.open != 0));
    let (off, focus) = (st & WS_DISABLED != 0, us(|u| u.focus) == h);
    s.solid(r, paint::behind(h));
    s.round(r, look::fine(6.0), Some(if off { l.page } else { l.field }), Some(if (focus || open) && !off { (l.accent, look::fine(1.5)) } else { (l.field_line, look::fine(1.0).max(1.0)) }));
    let c = check(h);
    if !c.empty() { super::button::tick(s, c, !none as u32, off); if focus && on < 0 && input::cues() { s.round(c.inner(-look::scaled(2), -look::scaled(2)), look::fine(6.0), None, Some((l.text, look::fine(1.5)))); } }
    let b = button(h);
    let f = font_of(get(h, |x| x.font));
    for (i, (q, t)) in laid(h).into_iter().enumerate() {
        if q.l >= b.l - look::scaled(2) { break }
        let q = Rect::new(q.l, q.t, q.r.min(b.l - look::scaled(2)), q.b);
        let mine = focus && !none && !off && i as i32 == on;
        if mine { let y = (q.h() - f.height()) / 2 - look::scaled(1); s.round(Rect::new(q.l - look::scaled(2), q.t + y, q.r + look::scaled(2), q.b - y), look::fine(3.0), Some(l.select), None); }
        line(d, &t, q, 0, if off || none { l.dim } else if mine { l.on_select } else { l.text });
    }
    if drops(st) {
        if (hot || open) && !off { s.round(b.inner(look::scaled(3), look::scaled(3)), look::fine(4.0), Some(if open { l.button } else { l.hot }), None); }
        // (a small month, so it's told from a list)
        let (k, ink) = (look::fine(1.0) as f64, if off { l.dim } else { l.text });
        let (x, y) = ((b.l + b.r) as f64 / 2.0, (b.t + b.b) as f64 / 2.0);
        let p = |v: &[(f64, f64)]| v.iter().map(|p| (x + p.0 * k, y + p.1 * k)).collect::<Vec<_>>();
        s.stroke(&vec![p(&[(-5.5, -4.5), (5.5, -4.5), (5.5, 5.5), (-5.5, 5.5)])], true, 1.2 * k, ink, 13);
        s.stroke(&vec![p(&[(-5.5, -1.5), (5.5, -1.5)]), p(&[(-2.5, -6.5), (-2.5, -4.0)]), p(&[(2.5, -6.5), (2.5, -4.0)])], false, 1.2 * k, ink, 13);
    }
}

// ---- changing it
fn order(t: &Parts) -> (i64, u32) { (of_parts(t), t[4] as u32 * 3600 + t[5] as u32 * 60 + t[6] as u32) }
/// The same, within what the program allows.
fn within(h: usize, t: Parts) -> Parts { let r = get(h, |x| x.range); if let Some(a) = r[0].filter(|a| order(&t) < order(a)) { return a } r[1].filter(|b| order(&t) > order(b)).unwrap_or(t) }
unsafe fn put(h: usize, t: Parts, none: bool, say: bool) {
    let t = within(h, right(t));
    let same = get(h, |x| { let same = (x.t, x.none) == (t, none); (x.t, x.none) = (t, none); same });
    paint::again(h);
    if !same && say { tell(h); }
}
/// What's typed so far counts.
unsafe fn take(h: usize) {
    let (digits, p, t, none) = get(h, |x| (std::mem::take(&mut x.digits), x.parts.get(x.on.max(0) as usize).cloned(), x.t, x.none));
    if digits.is_empty() { return }
    match (p, digits.parse()) { (Some(p), Ok(v)) => match typed(&t, p.kind, v) { Some(t) => put(h, t, none, true), None => paint::again(h) }, _ => paint::again(h) }
}
unsafe fn go(h: usize, way: i32) {
    take(h);
    if !exists(h) { return }
    let least = if style(h) & DTS_SHOWNONE != 0 { -1 } else { 0 };
    get(h, |x| { let n = x.parts.len() as i32; let mut i = x.on; for _ in 0..n + 1 { i += way; if i >= n { i = least; } else if i < least { i = n - 1; } if i == -1 || x.parts.get(i as usize).is_some_and(edits) { break } } x.on = i; });
    paint::again(h);
}
unsafe fn turn(h: usize, by: i32) {
    take(h);
    if !exists(h) { return }
    let (t, none, p) = get(h, |x| (x.t, x.none, x.parts.get(x.on.max(0) as usize).cloned()));
    let Some(p) = p.filter(|_| !none) else { return };
    if p.kind == 'X' { own_key(h, &p, if by > 0 { VK_UP } else { VK_DOWN }); } else { put(h, turned(&t, p.kind, by), false, true); }
}
/// A key in a part of the program's own: it says what the date is then.
unsafe fn own_key(h: usize, p: &Part, k: u32) {
    let two = wide_around(h);
    let pattern = "X".repeat(p.n);
    let what = if two { crate::com::Low::text(&pattern) } else { crate::com::Low::bytes(format!("{pattern}\0").as_bytes()) };
    #[repr(C)] #[derive(Clone, Copy)]
    struct Key { key: i32, gap: u32, what: usize, t: Parts }
    let mut a = Key { key: k as i32, gap: 0, what: what.at(), t: get(h, |x| x.t) };
    note(h, if two { DTN_WMKEYDOWNW } else { DTN_WMKEYDOWNA }, &mut a);
    if exists(h) && good(&a.t) { put(h, a.t, false, true); }
}
/// A text typed whole, where the program reads it itself (DTS_APPCANPARSE).
unsafe fn read_by_program(h: usize, t: Option<String>) {
    let Some(t) = t else { return };
    let two = wide_around(h);
    let text = if two { crate::com::Low::text(&t) } else { crate::com::Low::bytes(format!("{t}\0").as_bytes()) };
    #[repr(C)] #[derive(Clone, Copy)]
    struct Said { text: usize, t: Parts, flags: u32 }
    let mut a = Said { text: text.at(), t: get(h, |x| x.t), flags: 0 };
    note(h, if two { DTN_USERSTRINGW } else { DTN_USERSTRINGA }, &mut a);
    if exists(h) { if a.flags == GDT_NONE && style(h) & DTS_SHOWNONE != 0 { let t = get(h, |x| x.t); put(h, t, true, true); } else if good(&a.t) { put(h, a.t, false, true); } }
}

// ---- the month below it
unsafe fn open(h: usize) {
    if get(h, |x| x.open) != 0 || !drops(style(h)) { return }
    take(h);
    let (t, none, (font, how, colors)) = get(h, |x| { x.before = (x.t, x.none); (x.t, x.none, x.month) });
    let r = super::rect_of(h);
    let m = super::create(Create { ex: WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, class: Named::Text("SysMonthCal32".into()), text: Vec::new(), style: WS_POPUP | how & !(MCS_MULTISELECT | WS_CHILD), x: r.l, y: r.b, w: 10, h: 10, parent: super::top_of(h), menu: 0, inst: w(h, |w| w.inst).unwrap_or(0), with: 0 });
    if m == 0 { return }
    month::belongs_to(m, h);
    get(h, |x| x.open = m);
    if font != 0 { msg::send(m, WM_SETFONT, font, 0); }
    for (i, c) in colors.into_iter().enumerate() { if let Some(c) = c { msg::send(m, MCM_SETCOLOR, i, c as isize); } }
    let range = get(h, |x| x.range);
    let both = [range[0].unwrap_or_default(), range[1].unwrap_or_default()];
    msg::send(m, MCM_SETRANGE, range[0].is_some() as usize | (range[1].is_some() as usize) << 1, both.as_ptr() as isize);
    let day = if none { month::parts(month::today()) } else { t };
    msg::send(m, MCM_SETCURSEL, 0, &day as *const Parts as isize);
    note_only(h, DTN_DROPDOWN);
    if !exists(h) || !exists(m) { return }
    let mut z = Rect::default();
    msg::send(m, MCM_GETMINREQRECT, 0, &raw mut z as isize);
    let (gap, wa) = (look::scaled(4), look::work());
    let x = if style(h) & DTS_RIGHTALIGN != 0 { r.r - z.r } else { r.l };
    let y = if r.b + gap + z.b > wa.b && r.t - gap - z.b >= wa.t { r.t - gap - z.b } else { r.b + gap };
    super::place(m, 0, x.min(wa.r - z.r).max(wa.l), y, z.r, z.b, SWP_NOZORDER | SWP_NOACTIVATE);
    if let Some(t) = w(m, |w| w.top.clone()).flatten() { t.round.store(look::scaled(8), std::sync::atomic::Ordering::Relaxed); t.shadow.store(true, std::sync::atomic::Ordering::Relaxed); }
    super::show(m, 8);
    input::SetCapture(m);
    paint::again(h);
}
/// The month goes away.
pub unsafe fn shut(h: usize) {
    let m = get(h, |x| std::mem::take(&mut x.open));
    if m == 0 { return }
    if us(|u| u.capture) == m { input::ReleaseCapture(); }
    note_only(h, DTN_CLOSEUP);
    if exists(m) { super::destroy(m, true); }
    if exists(h) { paint::again(h); }
}
/// A day was picked in it. The time stays.
pub unsafe fn picked(h: usize, day: i64, done: bool) {
    let (y, m, d) = month::date_of(day);
    let mut t = get(h, |x| x.t);
    (t[0], t[1], t[3]) = (y as u16, m as u16, d as u16);
    put(h, t, false, true);
    if done && exists(h) { shut(h); }
}

pub unsafe extern "win64" fn date(h: usize, m: u32, a: usize, b: isize) -> isize {
    if m == WM_NCCREATE {
        let mut t: Parts = [0; 8];
        crate::k32::GetLocalTime(&mut t);
        ALL.put(h, Field { t, none: false, format: String::new(), parts: Vec::new(), on: 0, digits: String::new(), font: 0, range: [None; 2], open: 0, before: (t, false), hot: false, turn: 0, month: (0, 0, [None; 6]) });
        w(h, |w| { w.style &= !WS_BORDER; w.ex &= !(WS_EX_CLIENTEDGE | WS_EX_STATICEDGE); if w.style & DTS_TIMEFORMAT == DTS_TIMEFORMAT { w.style |= DTS_UPDOWN; } });
        set_format(h, "");
        return msg::DefWindowProcW(h, m, a, b)
    }
    if !ALL.has(h) { return msg::DefWindowProcW(h, m, a, b) }
    let s = style(h);
    match m {
        WM_CREATE => {
            if !drops(s) {
                let inst = w(h, |w| w.inst).unwrap_or(0);
                let u = super::create(Create { ex: 0, class: Named::Text("msctls_updown32".into()), text: Vec::new(), style: WS_CHILD | WS_VISIBLE, x: 0, y: 0, w: 1, h: 1, parent: h, menu: 1, inst, with: 0 });
                msg::send(u, UDM_SETRANGE32, 0, 100);
                get(h, |x| x.turn = u);
            }
            0
        }
        WM_NCDESTROY => { let m = get(h, |x| x.open); ALL.take(h); if m != 0 && exists(m) { super::destroy(m, true); } 0 }
        WM_ERASEBKGND => 1,
        WM_SIZE => { let u = get(h, |x| x.turn); if u != 0 { let r = button(h); super::place(u, 0, r.l, r.t, r.w(), r.h(), SWP_NOZORDER | SWP_NOACTIVATE); } paint::again(h); 0 }
        WM_PAINT => { painting(h, get(h, |x| x.font), |d, sf, r| draw(h, d, sf, r)); 0 }
        WM_SETFONT => { get(h, |x| x.font = a); paint::again(h); 0 }
        WM_GETFONT => get(h, |x| x.font) as isize,
        WM_GETTEXT => super::convert::put_most(&crate::win::w(&whole(h)), b as *mut u16, a, true),
        WM_GETTEXTLENGTH => whole(h).encode_utf16().count() as isize,
        WM_SETTEXT => 1,
        WM_ENABLE => { let u = get(h, |x| x.turn); if u != 0 { input::EnableWindow(u, (a != 0) as i32); } paint::again(h); 0 }
        WM_STYLECHANGED => { paint::again(h); 0 }
        WM_SETFOCUS => { paint::again(h); note_only(h, NM_SETFOCUS); 0 }
        WM_KILLFOCUS => { take(h); if exists(h) { shut(h); paint::again(h); note_only(h, NM_KILLFOCUS); } 0 }
        WM_GETDLGCODE => (DLGC_WANTARROWS | DLGC_WANTCHARS | if get(h, |x| x.open) != 0 { DLGC_WANTALLKEYS } else { 0 }) as isize,
        // (the two small arrows: it's this that turns, they only say which way)
        WM_NOTIFY => { let code = *((b + 16) as *const u32); if code == UDN_DELTAPOS { let by = *((b + 28) as *const i32); if us(|u| u.focus) != h { input::focus(h); } turn(h, by.signum()); return 1 } 0 }
        WM_HSCROLL | WM_VSCROLL => 0,
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            let p = super::unpack(b);
            if us(|u| u.focus) != h { input::focus(h); }
            let c = check(h);
            if !c.empty() && p.x < c.r + look::scaled(4) { let (t, none) = get(h, |x| { x.on = -1; x.digits.clear(); (x.t, x.none) }); put(h, t, !none, true); return 0 }
            if drops(s) && button(h).has(p.x, p.y) { if get(h, |x| x.open) != 0 { shut(h); } else { open(h); } return 0 }
            take(h);
            if !exists(h) { return 0 }
            let all = laid(h);
            // (the nearest part that can be changed)
            let near = get(h, |x| x.parts.iter().enumerate().filter(|(_, p)| edits(p)).map(|(i, _)| i).collect::<Vec<_>>()).into_iter().min_by_key(|i| all.get(*i).map_or(i32::MAX, |(r, _)| (r.l - p.x).max(p.x - r.r).max(0)));
            if let Some(i) = near { get(h, |x| x.on = i as i32); }
            paint::again(h);
            if s & DTS_APPCANPARSE != 0 && m == WM_LBUTTONDBLCLK { begin(h); }
            0
        }
        WM_MOUSEMOVE => { let p = super::unpack(b); let on = button(h).has(p.x, p.y); if get(h, |x| std::mem::replace(&mut x.hot, on)) != on { paint::again(h); watch_leaving(h); } 0 }
        WM_MOUSELEAVE => { get(h, |x| x.hot = false); paint::again(h); 0 }
        WM_MOUSEWHEEL => { turn(h, if (a as u32 >> 16) as i16 > 0 { 1 } else { -1 }); 0 }
        WM_SYSKEYDOWN if matches!(a as u32, VK_DOWN | VK_UP) && drops(s) => { if get(h, |x| x.open) != 0 { shut(h); } else { open(h); } 0 }
        WM_KEYDOWN => {
            let (k, o) = (a as u32, get(h, |x| x.open));
            if o != 0 {
                match k {
                    VK_ESCAPE => { let (t, none) = get(h, |x| x.before); put(h, t, none, true); if exists(h) { shut(h); } }
                    VK_RETURN if msg::send(o, MCM_GETCURRENTVIEW, 0, 0) == 0 => shut(h),
                    VK_F4 | VK_TAB => shut(h),
                    _ => if month::key(o, k) && exists(h) && exists(o) { let mut t: Parts = [0; 8]; msg::send(o, MCM_GETCURSEL, 0, &raw mut t as isize); if good(&t) { picked(h, of_parts(&t), false); } },
                }
                return 0
            }
            match k {
                VK_LEFT => go(h, -1),
                VK_RIGHT => go(h, 1),
                VK_UP | 0x6b | 0xbb => turn(h, 1),
                VK_DOWN | 0x6d | 0xbd => turn(h, -1),
                VK_HOME | VK_END => { let (t, p, none) = get(h, |x| (x.t, x.parts.get(x.on.max(0) as usize).cloned(), x.none)); if let Some(p) = p.filter(|_| !none) { let v = match (p.kind, k == VK_HOME) { ('M' | 'd', true) => 1, ('M', _) => 12, ('d', _) => month_days(t[0] as i32, t[1] as i32) as u32, ('h' | 'H' | 'm' | 's', true) => 0, ('h' | 'H', _) => 23, ('m' | 's', _) => 59, _ => return 0 }; if let Some(t) = typed(&t, if p.kind == 'h' { 'H' } else { p.kind }, v) { put(h, t, false, true); } } }
                VK_F4 if drops(s) => open(h),
                0x71 if s & DTS_APPCANPARSE != 0 => begin(h),
                _ => if let Some(p) = get(h, |x| x.parts.get(x.on.max(0) as usize).cloned()).filter(|p| p.kind == 'X') { own_key(h, &p, k); },
            }
            0
        }
        WM_CHAR => {
            let Some(c) = char::from_u32(a as u32) else { return 0 };
            let (on, none, t, p) = get(h, |x| (x.on, x.none, x.t, x.parts.get(x.on.max(0) as usize).cloned()));
            if c == ' ' && s & DTS_SHOWNONE != 0 && on < 0 { put(h, t, !none, true); return 0 }
            let Some(p) = p.filter(|_| !none && on >= 0) else { return 0 };
            if p.kind == 't' { let pm = match c.to_ascii_lowercase() { 'a' => false, 'p' => true, _ => return 0 }; if (t[4] >= 12) != pm { put(h, turned(&t, 't', 1), false, true); } return 0 }
            if "/-.:, ".contains(c) { go(h, 1); return 0 }
            if !c.is_ascii_digit() || p.kind == 'X' { return 0 }
            let most = if p.kind == 'y' { if p.n <= 2 { 2 } else { 4 } } else { 2 };
            let digits = get(h, |x| { if x.digits.len() >= most { x.digits.clear(); } x.digits.push(c); x.digits.clone() });
            paint::again(h);
            // (complete, or no other digit could follow: a 4 for the month is April)
            let v: u32 = digits.parse().unwrap_or(0);
            let end = match p.kind { 'M' => 12, 'd' => 31, 'h' | 'H' => 23, 'm' | 's' => 59, _ => 9999 };
            if digits.len() >= most || v * 10 > end { take(h); }
            0
        }

        DTM_GETSYSTEMTIME => { take(h); let (t, none) = get(h, |x| (x.t, x.none)); if none { return GDT_NONE as isize } *(b as *mut Parts) = t; GDT_VALID as isize }
        DTM_SETSYSTEMTIME => {
            if a as u32 == GDT_NONE { if s & DTS_SHOWNONE == 0 { return 0 } let t = get(h, |x| x.t); put(h, t, true, false); return 1 }
            let t = *(b as *const Parts);
            if !good(&t) || t[4] > 23 || t[5] > 59 || t[6] > 59 || order(&within(h, t)) != order(&t) { return 0 }
            get(h, |x| x.digits.clear());
            put(h, t, false, false);
            1
        }
        DTM_GETRANGE => { let r = get(h, |x| x.range); *(b as *mut [Parts; 2]) = [r[0].unwrap_or_default(), r[1].unwrap_or_default()]; (r[0].is_some() as isize) | (r[1].is_some() as isize) << 1 }
        DTM_SETRANGE => {
            let p = &*(b as *const [Parts; 2]);
            if a & 1 != 0 && !good(&p[0]) || a & 2 != 0 && !good(&p[1]) { return 0 }
            let t = get(h, |x| { x.range = [(a & 1 != 0).then(|| p[0]), (a & 2 != 0).then(|| p[1])]; (x.t, x.none) });
            put(h, t.0, t.1, false);
            1
        }
        DTM_SETFORMATW | DTM_SETFORMATA => { let t = text_at(b as usize, m == DTM_SETFORMATW); set_format(h, &t); paint::again(h); 1 }
        DTM_SETMCCOLOR => get(h, |x| x.month.2.get_mut(a).map(|c| c.replace(b as u32).unwrap_or(0))).unwrap_or(u32::MAX) as i32 as isize,
        DTM_GETMCCOLOR => get(h, |x| x.month.2.get(a).map(|c| c.unwrap_or(0))).unwrap_or(u32::MAX) as i32 as isize,
        DTM_GETMONTHCAL => get(h, |x| x.open) as isize,
        DTM_SETMCFONT => { let m = get(h, |x| { x.month.0 = a; x.open }); if m != 0 { msg::send(m, WM_SETFONT, a, 1); } 0 }
        DTM_GETMCFONT => get(h, |x| x.month.0) as isize,
        DTM_SETMCSTYLE => { let m = get(h, |x| (std::mem::replace(&mut x.month.1, b as u32), x.open)); if m.1 != 0 { w(m.1, |w| w.style = w.style & 0xffff_0000 | b as u32 & 0xffff); paint::again(m.1); } m.0 as isize }
        DTM_GETMCSTYLE => get(h, |x| x.month.1) as isize,
        DTM_CLOSEMONTHCAL => { shut(h); 0 }
        DTM_GETIDEALSIZE => { let f = font_of(get(h, |x| x.font)); let n = laid(h).last().map_or(0, |l| l.0.r); *(b as *mut [i32; 2]) = [n + look::scaled(12) + button(h).w(), f.height() + look::scaled(10)]; 1 }
        DTM_GETDATETIMEPICKERINFO => {
            // (DATETIMEPICKERINFO: its check 4 and 20, its button 24 and 40, then the three windows: one to write in, the arrows, the month)
            let p = b as usize;
            let (none, o, u) = get(h, |x| (x.none, x.open, x.turn));
            *((p + 4) as *mut Rect) = check(h);
            *((p + 20) as *mut u32) = if s & DTS_SHOWNONE == 0 { 0x8000 } else if none { 0 } else { 0x10 };
            *((p + 24) as *mut Rect) = button(h);
            *((p + 40) as *mut u32) = if o != 0 { 8 } else { 0 };
            *((p + 48) as *mut [usize; 3]) = [0, u, o];
            1
        }
        _ => msg::DefWindowProcW(h, m, a, b),
    }
}
unsafe fn begin(h: usize) { let (r, c, b) = (super::size_of(h, false), check(h), button(h)); let t = whole(h); write_over(h, get(h, |x| x.font), Rect::new(if c.empty() { 0 } else { c.r + look::scaled(4) }, r.t, b.l, r.b), &t, read_by_program); }

#[cfg(test)]
mod tests {
    use super::*;
    use month::day_of;

    #[test]
    fn a_pattern_is_cut_into_its_parts() {
        let k = |f: &str| cut(f).iter().map(|p| if p.kind == '\'' { format!("[{}]", p.text) } else { format!("{}{}", p.kind, p.n) }).collect::<Vec<_>>().join(" ");
        assert_eq!(k("M/d/yyyy"), "M1 [/] d1 [/] y4");
        assert_eq!(k("h:mm:ss tt"), "h1 [:] m2 [:] s2 [ ] t2");
        assert_eq!(k("dddd, MMMM d 'at' H' o''clock' XX"), "d4 [, ] M4 [ ] d1 [ at ] H1 [ o'clock ] X2");
    }

    #[test]
    fn each_part_turns_by_itself() {
        let t = month::parts(day_of(2027, 1, 31));
        assert_eq!(turned(&t, 'M', 1)[..4], [2027, 2, 0, 28]);
        assert_eq!((turned(&t, 'd', 1)[3], turned(&t, 'M', -1)[1], turned(&t, 'y', 1)[0], turned(&t, 'h', -1)[4], turned(&t, 't', 1)[4]), (1, 12, 2028, 23, 12));
        assert_eq!((typed(&t, 'y', 99).map(|t| t[0]), typed(&t, 'M', 13), typed(&t, 'd', 32), typed(&t, 'y', 1066)), (Some(1999), None, None, None));
        let mut e = t; e[4] = 15;
        assert_eq!((typed(&e, 'h', 4).map(|t| t[4]), typed(&e, 'h', 12).map(|t| t[4]), typed(&t, 'h', 12).map(|t| t[4])), (Some(16), Some(12), Some(0)));
    }
}
