//! The newer standard parts (comctl32): the bar at a window's bottom that says things, how far something is, and tips.

use super::{button::{painted, Draw}, convert, exists, input, look, msg, n::*, ours, paint, res, us, w, Kept};
use crate::{gdi::{self, draw::swap, region::Rect}, win::*};

pub fn register() {
    ours("msctls_statusbar32", CS_HREDRAW | CS_VREDRAW, status as *const () as usize, 8, 0, 32512);
    ours("msctls_progress32", CS_HREDRAW | CS_VREDRAW, progress as *const () as usize, 8, 0, 32512);
    ours("SysTreeView32", CS_HREDRAW | CS_VREDRAW, super::tree::tree as *const () as usize, 8, 0, 32512);
    ours("SysHeader32", CS_HREDRAW | CS_VREDRAW, super::header::header as *const () as usize, 8, 0, 32512);
    ours("SysListView32", CS_HREDRAW | CS_VREDRAW, super::listview::list as *const () as usize, 8, 0, 32512);
    ours("SysTabControl32", CS_HREDRAW | CS_VREDRAW, super::tabs::tabs as *const () as usize, 8, 0, 32512);
    ours("ToolbarWindow32", CS_HREDRAW | CS_VREDRAW, super::toolbar::bar as *const () as usize, 8, 0, 32512);
    ours("msctls_trackbar32", CS_HREDRAW | CS_VREDRAW, super::slider::slider as *const () as usize, 8, 0, 32512);
    ours("msctls_updown32", CS_HREDRAW | CS_VREDRAW, super::updown::arrows as *const () as usize, 8, 0, 32512);
    ours("ReBarWindow32", CS_HREDRAW | CS_VREDRAW, super::rebar::rebar as *const () as usize, 8, 0, 32512);
    ours("SysLink", CS_HREDRAW | CS_VREDRAW, super::syslink::link as *const () as usize, 8, 0, 32512);
    ours("SysMonthCal32", CS_HREDRAW | CS_VREDRAW, super::month::month as *const () as usize, 8, 0, 32512);
    ours("SysDateTimePick32", CS_HREDRAW | CS_VREDRAW, super::date::date as *const () as usize, 8, 0, 32512);
    ours("msctls_hotkey32", CS_HREDRAW | CS_VREDRAW, super::keybox::keys as *const () as usize, 8, 0, 32512);
    ours("SysIPAddress32", CS_HREDRAW | CS_VREDRAW, super::address::address as *const () as usize, 8, 0, 32513);
    ours("tooltips_class32", 0, tips as *const () as usize, 8, 0, 32512);
}

// ---- the bar at the bottom
#[derive(Clone, Default)]
struct Part { text: String, how: u32, data: usize, icon: usize }
struct Status { parts: Vec<Part>, ends: Vec<i32>, font: usize, simple: Option<Part>, least: i32, tips: Vec<String> }
static BARS: Kept<Status> = Kept::new();

fn places(h: usize, ends: &[i32]) -> Vec<Rect> { let r = super::size_of(h, false); let mut x = 0; ends.iter().map(|e| { let e = if *e < 0 { r.r } else { (*e).min(r.r) }; let q = Rect::new(x, 0, e.max(x), r.b); x = e.max(x); q }).collect() }
unsafe fn settle(h: usize) {
    let (style, p) = w(h, |w| (w.style, w.parent)).unwrap_or_default();
    // (it puts itself at the bottom, as wide as its window, unless it's asked not to)
    if style & 0xc != 0 || !exists(p) { return }
    let (least, font) = BARS.with(h, |b| (b.least, b.font)).unwrap_or_default();
    let f = if font == 0 { look::ui_font() } else { gdi::font(font) };
    let (r, z) = (super::size_of(p, false), (f.height() + look::scaled(13)).max(least));
    super::place(h, 0, 0, r.b - z, r.r, z, SWP_NOZORDER | SWP_NOACTIVATE);
}
unsafe fn draw_status(h: usize) {
    let Some((parts, ends, font)) = BARS.with(h, |b| match &b.simple { Some(s) => (vec![s.clone()], vec![-1], b.font), None => (b.parts.clone(), b.ends.clone(), b.font) }) else { return };
    let (id, parent) = w(h, |w| (w.id, w.parent)).unwrap_or_default();
    painted(h, font, WM_CTLCOLORSTATIC, false, |d, s, r, _| {
        let l = look::look();
        s.solid(r, if l.dark { 0x262628 } else { l.bar });
        gdi::SetBkMode(d, 1);
        gdi::SetTextColor(d, swap(l.dim));
        for (k, (p, q)) in parts.iter().zip(places(h, &ends)).enumerate() {
            if p.how & 0x1000 != 0 { let di = Draw { kind: 0, id: id as u32, item: k as u32, action: 1, state: 0, h, dc: d, r: q.inner(look::scaled(4), look::scaled(2)), data: p.data }; msg::send(parent, WM_DRAWITEM, id, &di as *const Draw as isize); continue }
            let mut t = Rect::new(q.l + look::scaled(if k == 0 { 16 } else { 10 }), q.t, q.r - look::scaled(if k + 1 == parts.len() { 16 } else { 6 }), q.b);
            if p.icon != 0 { let z = look::scaled(16); res::draw_icon(s, p.icon, Rect::new(t.l, (q.b - z) / 2, t.l + z, (q.b + z) / 2)); t.l += z + look::scaled(6); }
            // (one tab is the middle, two are the right)
            let (side, text) = if let Some(x) = p.text.strip_prefix("\t\t") { (2, x) } else if let Some(x) = p.text.strip_prefix('\t') { (1, x) } else { (0, p.text.as_str()) };
            paint::text_in(d, text, &mut t, side | 0x8824);
        }
    })
}
unsafe extern "win64" fn status(h: usize, m: u32, a: usize, b: isize) -> isize {
    if m == WM_NCCREATE { BARS.put(h, Status { parts: vec![Part::default()], ends: vec![-1], font: 0, simple: None, least: 0, tips: Vec::new() }); w(h, |w| w.style &= !(WS_BORDER | WS_TABSTOP)); msg::DefWindowProcW(h, m, a, b); let t = w(h, |w| String::from_utf16_lossy(&w.text)).unwrap_or_default(); BARS.with(h, |x| x.parts[0].text = t); return 1 }
    if !BARS.has(h) { return msg::DefWindowProcW(h, m, a, b) }
    let set = |t: String, k: usize| { BARS.with(h, |x| { let p = Part { text: if k & 0x1000 != 0 { String::new() } else { t }, how: k as u32 & 0xff00, data: b as usize, icon: 0 }; if k & 255 == 255 { x.simple = Some(p); } else if let Some(q) = x.parts.get_mut(k & 255) { let i = q.icon; *q = p; q.icon = i; } }); paint::again(h); 1 };
    let get = |k: usize| BARS.with(h, |x| x.parts.get(k & 255).cloned()).flatten().unwrap_or_default();
    match m {
        WM_CREATE | WM_SIZE => { settle(h); paint::again(h); 0 }
        WM_NCDESTROY => { BARS.take(h); 0 }
        WM_ERASEBKGND => 1,
        WM_PAINT => { draw_status(h); 0 }
        WM_SETFONT => { BARS.with(h, |x| x.font = a); settle(h); paint::again(h); 0 }
        WM_GETFONT => BARS.with(h, |x| x.font as isize).unwrap_or(0),
        WM_SETTEXT => set(wide(b as _), 0),
        WM_GETTEXT => convert::put_most(&crate::win::w(&get(0).text), b as *mut u16, a, true),
        WM_GETTEXTLENGTH => get(0).text.encode_utf16().count() as isize,
        WM_LBUTTONDOWN | WM_LBUTTONUP | WM_LBUTTONDBLCLK | WM_RBUTTONUP => { let p = super::unpack(b); let k = BARS.with(h, |x| x.ends.clone()).map(|e| places(h, &e)).unwrap_or_default().iter().position(|r| r.has(p.x, p.y)).map_or(-1i32, |i| i as i32); tell(h, match m { WM_LBUTTONUP => -2, WM_LBUTTONDBLCLK => -3, WM_RBUTTONUP => -5, _ => return 0 }, &[k as u32 as u64, 0, p.x as u32 as u64 | (p.y as u64) << 32, 0]); 0 }
        0x401 => set(if a & 0x1000 != 0 { String::new() } else { narrow(b as _) }, a),
        0x40b => set(if a & 0x1000 != 0 { String::new() } else { wide(b as _) }, a),
        0x402 => { let p = get(a); let v = p.text.as_bytes(); if b != 0 { put(v, b as *mut u8, usize::MAX >> 1); } (v.len() as u32 | p.how << 16) as isize }
        0x40d => { let p = get(a); let v = crate::win::w(&p.text); if b != 0 { put(&v, b as *mut u16, usize::MAX >> 2); } (v.len() as u32 | p.how << 16) as isize }
        0x403 | 0x40c => { let p = get(a); ((if m == 0x403 { p.text.len() } else { p.text.encode_utf16().count() }) as u32 | p.how << 16) as isize }
        0x404 => { let v = gdi::slice(b as *const i32, a as i32).to_vec(); BARS.with(h, |x| { x.parts.resize(v.len().max(1), Part::default()); x.ends = v; }); paint::again(h); 1 }
        0x406 => BARS.with(h, |x| { if b != 0 { for (i, e) in x.ends.iter().enumerate().take(a) { *(b as *mut i32).add(i) = *e; } } x.ends.len() as isize }).unwrap_or(0),
        0x407 => { *(b as *mut [i32; 3]) = [0, 0, 0]; 1 }
        0x408 => { BARS.with(h, |x| x.least = a as i32); settle(h); 0 }
        0x409 => { BARS.with(h, |x| if a == 0 { x.simple = None } else if x.simple.is_none() { x.simple = Some(Part::default()) }); paint::again(h); 1 }
        0x40a => { let Some(r) = BARS.with(h, |x| x.ends.clone()).and_then(|e| places(h, &e).get(a).copied()) else { return 0 }; *(b as *mut Rect) = r; 1 }
        0x40e => BARS.with(h, |x| x.simple.is_some() as isize).unwrap_or(0),
        0x40f => { BARS.with(h, |x| if let Some(p) = x.parts.get_mut(if a as i32 == -1 { 0 } else { a }) { p.icon = b as usize; }); paint::again(h); 1 }
        0x410 | 0x411 => { let t = if m == 0x411 { wide(b as _) } else { narrow(b as _) }; BARS.with(h, |x| { if x.tips.len() <= a { x.tips.resize(a + 1, String::new()); } x.tips[a] = t; }); 0 }
        _ => msg::DefWindowProcW(h, m, a, b),
    }
}
/// WM_NOTIFY: who, its number and what happened, then whatever goes with that.
pub unsafe fn tell(h: usize, code: i32, more: &[u64]) -> isize {
    let (p, id) = w(h, |w| (w.parent, w.id)).unwrap_or_default();
    let mut v = vec![h as u64, id as u64, code as u32 as u64];
    v.extend(more);
    msg::send(p, WM_NOTIFY, id, v.as_ptr() as isize)
}

// ---- how far something is
#[derive(Clone, Copy)]
struct Far { min: i32, max: i32, pos: i32, step: i32, runs: bool, at: i32, color: u32, state: u32 }
static FARS: Kept<Far> = Kept::new();
unsafe extern "win64" fn progress(h: usize, m: u32, a: usize, b: isize) -> isize {
    if m == WM_NCCREATE { FARS.put(h, Far { min: 0, max: 100, pos: 0, step: 10, runs: false, at: 0, color: u32::MAX, state: 1 }); w(h, |w| { w.style &= !WS_BORDER; w.ex &= !(WS_EX_CLIENTEDGE | WS_EX_STATICEDGE); }); return msg::DefWindowProcW(h, m, a, b) }
    let Some(f) = FARS.with(h, |f| *f) else { return msg::DefWindowProcW(h, m, a, b) };
    let to = |v: i32| { let v = v.clamp(f.min, f.max); FARS.with(h, |f| f.pos = v); if v != f.pos { paint::again(h); } f.pos as isize };
    match m {
        WM_NCDESTROY => { FARS.take(h); 0 }
        WM_ERASEBKGND => 1,
        WM_TIMER => { FARS.with(h, |f| f.at = (f.at + 3) % 130); paint::again(h); 0 }
        WM_PAINT => {
            painted(h, 0, WM_CTLCOLORSTATIC, true, |_, s, r, _| {
                let l = look::look();
                let upright = w(h, |w| w.style & 4 != 0).unwrap_or(false);
                // (thin, like the desktop's own, in the middle of the room it was given)
                let n = look::scaled(6);
                let r = if upright { let x = (r.w() - n).max(0) / 2; Rect::new(r.l + x, r.t, r.r - x, r.b) } else { let y = (r.h() - n).max(0) / 2; Rect::new(r.l, r.t + y, r.r, r.b - y) };
                s.round(r, 99.0, Some(l.button), None);
                let c = match f.state { 2 => 0xd83b2b, 3 => 0xe0a020, _ => if f.color == u32::MAX { l.accent } else { swap(f.color) } };
                let q = if f.runs { let a = r.w() * (f.at - 30) / 100; Rect::new(r.l + a, r.t, r.l + a + r.w() * 30 / 100, r.b).and(&r) } else { let k = (f.pos as i64 - f.min as i64) as f64 / (f.max as i64 - f.min as i64).max(1) as f64; if upright { Rect::new(r.l, r.b - (r.h() as f64 * k) as i32, r.r, r.b) } else { Rect::new(r.l, r.t, r.l + (r.w() as f64 * k) as i32, r.b) } };
                if !q.empty() { s.round(q, 99.0, Some(c), None); }
            });
            0
        }
        0x401 => { FARS.with(h, |f| { f.min = (b & 0xffff) as i32; f.max = (b >> 16 & 0xffff) as i32; }); paint::again(h); super::pack(f.min, f.max) }
        0x402 => to(a as i32),
        0x403 => to(f.pos + a as i32),
        0x404 => { FARS.with(h, |f| f.step = a as i32); f.step as isize }
        0x405 => to(if f.pos + f.step > f.max { f.min + f.pos + f.step - f.max } else { f.pos + f.step }),
        0x406 => { FARS.with(h, |f| { f.min = a as i32; f.max = b as i32; }); paint::again(h); super::pack(f.min, f.max) }
        0x407 => { if b != 0 { *(b as *mut [i32; 2]) = [f.min, f.max]; } if a != 0 { f.min as isize } else { f.max as isize } }
        0x408 => f.pos as isize,
        0x409 => { FARS.with(h, |f| f.color = b as u32); paint::again(h); f.color as isize }
        0x40a => { FARS.with(h, |f| f.runs = a != 0); if a != 0 { msg::SetTimer(h, 1, 30, 0); } else { msg::KillTimer(h, 1); } paint::again(h); 1 }
        0x410 => { FARS.with(h, |f| f.state = a as u32); paint::again(h); f.state as isize }
        0x411 => f.state as isize,
        _ => msg::DefWindowProcW(h, m, a, b),
    }
}

// ---- tips
/// What a tip is about: a window, or a part of one. Without a text, its window is asked.
#[derive(Clone)]
struct Tool { h: usize, id: usize, r: Rect, text: Option<String>, flags: u32 }
struct Tips { tools: Vec<Tool>, on: bool, shown: Option<usize>, text: String, wide: i32, follow: bool, at: (i32, i32) }
static TIPS: Kept<Tips> = Kept::new();
/// TOOLINFO: flags 4, window 8, number 16, part 24, text 48.
unsafe fn tool(b: isize, two: bool) -> Tool {
    let p = b as *const u8;
    let t = *(p.add(48) as *const usize);
    Tool { flags: *(p.add(4) as *const u32), h: *(p.add(8) as *const usize), id: *(p.add(16) as *const usize), r: *(p.add(24) as *const Rect), text: if t == usize::MAX || t as u32 == u32::MAX { None } else if t < 65536 { crate::user::res::string(*(p.add(40) as *const usize), t as u32).map(String::from_utf16_lossy) } else if two { Some(wide(t as _)) } else { Some(narrow(t as _)) } }
}
unsafe fn ask_text(h: usize, t: &Tool) -> String {
    if let Some(s) = &t.text { return s.clone() }
    // NMTTDISPINFO: the text can be where it points, or in the room there is
    let id = t.id;
    let mut v = vec![0u64; 32];
    (v[0], v[1], v[2]) = (h as u64, id as u64, -530i32 as u32 as u64);
    v[3] = &v[4] as *const u64 as u64;
    msg::send(t.h, WM_NOTIFY, id, v.as_mut_ptr() as isize);
    // (or it's the number of one in the program's resources: where those are comes after the room)
    let text = |v: &[u64], two: bool| if v[3] > 0 && v[3] < 65536 { res::string(v[24] as usize, v[3] as u32).map(String::from_utf16_lossy).unwrap_or_default() } else if two { wide(v[3] as _) } else { narrow(v[3] as _) };
    let two = text(&v, true);
    if !two.is_empty() { return two }
    v[2] = -520i32 as u32 as u64;
    v[3] = &v[4] as *const u64 as u64;
    msg::send(t.h, WM_NOTIFY, id, v.as_mut_ptr() as isize);
    text(&v, false)
}
unsafe fn show_tip(h: usize, k: usize) {
    let Some(t) = TIPS.with(h, |x| x.tools.get(k).cloned()).flatten() else { return };
    let text = ask_text(h, &t);
    if text.is_empty() || !exists(h) { return }
    let (wide, follow, at) = TIPS.with(h, |x| { x.text = text.clone(); x.shown = Some(k); (x.wide, x.follow, x.at) }).unwrap_or_default();
    let f = look::ui_font();
    let lines = paint::lines(&f, &text, if wide > 0 { wide } else { 1 << 20 }, wide > 0);
    let (cx, cy) = (lines.iter().map(|l| f.width(&crate::win::w(l))).max().unwrap_or(0) + look::scaled(20), lines.len() as i32 * f.height() + look::scaled(12));
    let p = input::cursor();
    let (x, y) = if follow { at } else { (p.x, p.y + look::scaled(20)) };
    let top = super::top_of(t.h);
    w(h, |w| w.owner = top);
    super::place(h, 0, x, y, cx, cy, SWP_NOZORDER | SWP_NOACTIVATE);
    if let Some(t) = w(h, |w| w.top.clone()).flatten() { t.round.store(look::scaled(6), std::sync::atomic::Ordering::Relaxed); t.shadow.store(true, std::sync::atomic::Ordering::Relaxed); }
    super::show(h, 8);
    paint::again(h);
    msg::SetTimer(h, 2, 8000, 0);
}
unsafe fn hide_tip(h: usize) { if TIPS.with(h, |x| x.shown.take()).flatten().is_some() { super::show(h, 0); msg::KillTimer(h, 2); } msg::KillTimer(h, 1); }
/// Which tool the mouse is on.
fn under(h: usize) -> Option<usize> {
    let p = input::cursor();
    let tools = TIPS.with(h, |x| x.tools.clone())?;
    tools.iter().position(|t| if t.flags & 1 != 0 { super::seen(t.id) && super::rect_of(t.id).has(p.x, p.y) } else { let o = super::origin(t.h); super::seen(t.h) && t.r.moved(o.x, o.y).has(p.x, p.y) })
}
/// The mouse moved over some window: the tips that have to do with it look again.
pub fn mouse_moved(pressed: bool) {
    let all: Vec<usize> = us(|u| u.wins.iter().filter(|w| w.1.class.ours && w.1.class.name == "tooltips_class32" && w.1.thread == super::me()).map(|w| *w.0).collect());
    for h in all { unsafe { look_again(h, pressed); } }
}
unsafe fn look_again(h: usize, pressed: bool) {
    let Some((on, shown, follow)) = TIPS.with(h, |x| (x.on, x.shown, x.follow)) else { return };
    if follow { return }
    let k = if on && !pressed { under(h) } else { None };
    if shown.is_some() && shown == k { return }
    if shown.is_some() || k.is_none() { hide_tip(h); }
    if k.is_some() { msg::SetTimer(h, 1, 450, 0); }
}
unsafe extern "win64" fn tips(h: usize, m: u32, a: usize, b: isize) -> isize {
    if m == WM_NCCREATE { TIPS.put(h, Tips { tools: Vec::new(), on: true, shown: None, text: String::new(), wide: 0, follow: false, at: (0, 0) }); w(h, |w| { w.style = w.style & !(WS_CAPTION | WS_CHILD) | WS_POPUP; w.ex |= WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE; }); return msg::DefWindowProcW(h, m, a, b) }
    if !TIPS.has(h) { return msg::DefWindowProcW(h, m, a, b) }
    let same = |t: &Tool, u: &Tool| t.h == u.h && t.id == u.id;
    match m {
        WM_NCDESTROY => { TIPS.take(h); 0 }
        WM_ERASEBKGND => 1,
        WM_NCHITTEST => HTTRANSPARENT as isize,
        WM_SETFONT => 0,
        WM_PAINT => {
            let (t, wide) = TIPS.with(h, |x| (x.text.clone(), x.wide)).unwrap_or_default();
            let mut p = paint::Ps::default();
            let d = paint::BeginPaint(h, &mut p);
            let (r, l) = (super::size_of(h, false), look::look());
            if let Some(s) = paint::aim(h, false) { s.solid(r, l.popup); s.round(r, look::fine(6.0), None, Some((l.line, look::fine(1.0).max(1.0)))); }
            gdi::select(d, gdi::GUI_FONT);
            gdi::SetBkMode(d, 1);
            gdi::SetTextColor(d, swap(l.text));
            paint::text_in(d, &t, &mut r.inner(look::scaled(10), look::scaled(6)), 0x800 | if wide > 0 { 0x10 } else { 0 });
            paint::EndPaint(h, &p);
            0
        }
        WM_TIMER => { msg::KillTimer(h, a); if a == 1 { if let Some(k) = under(h) { show_tip(h, k); } } else { super::show(h, 0); } 0 }
        0x401 => { TIPS.with(h, |x| x.on = a != 0); if a == 0 { hide_tip(h); } 0 }
        0x404 | 0x432 => { let t = tool(b, m == 0x432); TIPS.with(h, |x| x.tools.push(t)); 1 }
        0x405 | 0x433 => { let t = tool(b, m == 0x433); hide_tip(h); TIPS.with(h, |x| x.tools.retain(|u| !same(&t, u))); 0 }
        0x406 | 0x434 => { let t = tool(b, m == 0x434); TIPS.with(h, |x| for u in &mut x.tools { if same(&t, u) { u.r = t.r; } }); 0 }
        0x40c | 0x439 | 0x409 | 0x436 => { let t = tool(b, m == 0x439 || m == 0x436); let k = TIPS.with(h, |x| x.tools.iter_mut().position(|u| { let s = same(&t, u); if s { *u = Tool { r: if m == 0x40c || m == 0x439 { u.r } else { t.r }, flags: u.flags, ..t.clone() }; } s })).flatten(); if k.is_some() && TIPS.with(h, |x| x.shown).flatten() == k { show_tip(h, k.unwrap_or(0)); } 0 }
        0x40d => TIPS.with(h, |x| x.tools.len() as isize).unwrap_or(0),
        0x411 => { if a == 0 { hide_tip(h); TIPS.with(h, |x| x.follow = false); } else { let t = tool(b, true); let k = TIPS.with(h, |x| { x.follow = true; x.tools.iter().position(|u| same(&t, u)) }).flatten(); if let Some(k) = k { show_tip(h, k); } } 0 }
        0x412 => { let p = super::unpack(b); if TIPS.with(h, |x| { x.at = (p.x, p.y); x.shown.is_some() }) == Some(true) { super::place(h, 0, p.x, p.y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE); } 0 }
        0x418 => { TIPS.with(h, |x| std::mem::replace(&mut x.wide, b as i32) as isize).unwrap_or(-1) }
        0x419 => TIPS.with(h, |x| x.wide as isize).unwrap_or(-1),
        0x41c => { hide_tip(h); 0 }
        // (how long it waits, its margins and its colors are the desktop's; what's relayed it sees itself)
        0x403 | 0x407 | 0x413 | 0x414 | 0x41a | 0x41d | 0x422 | 0x420 | 0x421 => 0,
        0x415 => 450,
        _ => msg::DefWindowProcW(h, m, a, b),
    }
}
