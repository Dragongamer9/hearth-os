//! Two small arrows that make a number bigger or smaller (msctls_updown32), mostly at the end of the field the number is in.

use super::{exists, input, kit::*, look, msg, n::*, paint, w, Create, Kept, Named};
use crate::{facts::ui::*, gdi::region::Rect, win::*};

/// `quick`: after so many seconds of holding it goes by this many. `held`: which arrow is down, and since when.
struct Arrows { min: i32, max: i32, pos: i32, base: u32, quick: Vec<(u32, i32)>, of: usize, hot: i32, held: Option<(i32, u32)>, turned: i32 }
static ALL: Kept<Arrows> = Kept::new();
fn style(h: usize) -> u32 { w(h, |w| w.style).unwrap_or(0) }
fn get<T: Default>(h: usize, f: impl FnOnce(&mut Arrows) -> T) -> T { ALL.with(h, f).unwrap_or_default() }
/// The two arrows: the one for more, and the one for less.
fn both(h: usize) -> [Rect; 2] {
    let r = super::size_of(h, false);
    if style(h) & UDS_HORZ != 0 { let m = r.w() / 2; [Rect::new(m, 0, r.r, r.b), Rect::new(0, 0, m, r.b)] } else { let m = r.h() / 2; [Rect::new(0, 0, r.r, m), Rect::new(0, m, r.r, r.b)] }
}

/// A number the way people write it, or as programmers count.
fn written(v: i32, base: u32, plain: bool) -> String {
    if base == 16 { return format!("0x{v:04X}") }
    let t = v.unsigned_abs().to_string();
    let t = if plain { t } else { let n = t.len(); t.chars().enumerate().flat_map(|(i, c)| (i > 0 && (n - i) % 3 == 0).then_some(',').into_iter().chain([c])).collect() };
    if v < 0 { format!("-{t}") } else { t }
}
fn number(t: &str, base: u32) -> Option<i32> {
    let t: String = t.trim().chars().filter(|c| *c != ',').collect();
    if base == 16 { let t = t.trim_start_matches("0x").trim_start_matches("0X"); return u32::from_str_radix(t, 16).ok().map(|v| v as i32) }
    t.parse().ok()
}
/// The next number. Past the end it stays there, or begins again at the other end.
fn next(v: i32, by: i32, min: i32, max: i32, round: bool) -> i32 {
    let (a, b) = (min.min(max) as i64, min.max(max) as i64);
    let n = v as i64 + by as i64;
    (if n > b { if round && v as i64 == b { a } else { b } } else if n < a { if round && v as i64 == a { b } else { a } } else { n }) as i32
}

/// The number as it is: what's in the field counts, since somebody may have typed. False when that isn't one, or is too big.
unsafe fn read(h: usize) -> (i32, bool) {
    let (of, base, pos, min, max) = ALL.with(h, |t| (t.of, t.base, t.pos, t.min, t.max)).unwrap_or_default();
    if style(h) & UDS_SETBUDDYINT == 0 || of == 0 || !exists(of) { return (pos, true) }
    let v = if super::class_is(of, "ListBox") { Some(msg::send(of, 0x188, 0, 0) as i32).filter(|v| *v >= 0) } else { number(&paint::said(of), base) };
    match v.filter(|v| (min.min(max)..=min.max(max)).contains(v)) { Some(v) => { get(h, |t| t.pos = v); (v, true) } None => (pos, false) }
}
unsafe fn put(h: usize, v: i32) -> i32 {
    let (was, v, of, base) = get(h, |t| { let v = v.clamp(t.min.min(t.max), t.min.max(t.max)); (std::mem::replace(&mut t.pos, v), v, t.of, t.base) });
    let s = style(h);
    if s & UDS_SETBUDDYINT != 0 && of != 0 && exists(of) {
        if super::class_is(of, "ListBox") { msg::send(of, 0x186, v as usize, 0); } else { let t = written(v, base, s & UDS_NOTHOUSANDS != 0); if paint::said(of) != t { paint::say(of, &t); } }
    }
    was
}
/// One step. `way`: 0 towards the upper number, 1 towards the lower.
unsafe fn step(h: usize, way: i32, much: i32) {
    let (pos, _) = read(h);
    let (min, max) = get(h, |t| (t.min, t.max));
    let by = if (way == 0) == (max >= min) { much } else { -much };
    // The program may say no, or that it's another step.
    let mut n = [pos, by];
    if note(h, UDN_DELTAPOS, &mut n) != 0 || !exists(h) { return }
    put(h, next(pos, n[1], min, max, style(h) & UDS_WRAP != 0));
    let p = w(h, |w| w.parent).unwrap_or(0);
    msg::send(p, if style(h) & UDS_HORZ != 0 { WM_HSCROLL } else { WM_VSCROLL }, 4 | (get(h, |t| t.pos) as usize & 0xffff) << 16, h as isize);
}
unsafe fn done(h: usize) { let p = w(h, |w| w.parent).unwrap_or(0); msg::send(p, if style(h) & UDS_HORZ != 0 { WM_HSCROLL } else { WM_VSCROLL }, 8 | (get(h, |t| t.pos) as usize & 0xffff) << 16, h as isize); }

/// Goes with a field: stands at its end, which gets that much shorter, and hears its arrow keys and wheel.
unsafe fn belongs(h: usize, of: usize) -> usize {
    let was = get(h, |t| std::mem::replace(&mut t.of, of));
    if was != 0 && exists(was) { crate::shell::RemoveWindowSubclass(was, in_field as *const () as usize, h); }
    if of == 0 || !exists(of) { return was }
    let s = style(h);
    crate::shell::SetWindowSubclass(of, in_field as *const () as usize, h, h);
    if s & (UDS_ALIGNLEFT | UDS_ALIGNRIGHT) != 0 {
        let (r, n, gap) = (w(of, |w| w.rect).unwrap_or_default(), look::scaled(if s & UDS_HORZ != 0 { 34 } else { 20 }).min(w(of, |w| w.rect.w() / 2).unwrap_or(0)), look::scaled(2));
        let left = s & UDS_ALIGNLEFT != 0;
        super::place(of, 0, if left { r.l + n + gap } else { r.l }, r.t, r.w() - n - gap, r.h(), SWP_NOZORDER | SWP_NOACTIVATE);
        super::place(h, 0, if left { r.l } else { r.r - n }, r.t, n, r.h(), SWP_NOZORDER | SWP_NOACTIVATE);
    }
    was
}
unsafe extern "win64" fn in_field(of: usize, m: u32, a: usize, b: isize, _id: usize, h: usize) -> isize {
    if exists(h) && style(h) & WS_DISABLED == 0 {
        match m {
            WM_KEYDOWN if style(h) & UDS_ARROWKEYS != 0 && matches!(a as u32, VK_UP | VK_DOWN) => { let n = get(h, |t| t.quick.first().map_or(1, |q| q.1)); step(h, (a as u32 == VK_DOWN) as i32, n); return 0 }
            WM_KEYUP if style(h) & UDS_ARROWKEYS != 0 && matches!(a as u32, VK_UP | VK_DOWN) => { done(h); return 0 }
            WM_MOUSEWHEEL => { wheel(h, a); return 0 }
            _ => {}
        }
    }
    crate::shell::DefSubclassProc(of, m, a, b)
}
unsafe fn wheel(h: usize, a: usize) {
    let (n, much) = get(h, |t| { t.turned += (a as u32 >> 16) as i16 as i32; let n = t.turned / 120; t.turned -= n * 120; (n, t.quick.first().map_or(1, |q| q.1)) });
    for _ in 0..n.abs() { if exists(h) { step(h, (n < 0) as i32, much); } }
    if n != 0 && exists(h) { done(h); }
}

const AGAIN: usize = 1;
pub unsafe extern "win64" fn arrows(h: usize, m: u32, a: usize, b: isize) -> isize {
    if m == WM_NCCREATE {
        // (as Windows has it: until somebody says otherwise, up is towards 0)
        ALL.put(h, Arrows { min: 100, max: 0, pos: 0, base: 10, quick: vec![(0, 1), (2, 5), (5, 20)], of: 0, hot: -1, held: None, turned: 0 });
        w(h, |w| { w.style &= !WS_BORDER; w.ex &= !(WS_EX_CLIENTEDGE | WS_EX_STATICEDGE); });
        return msg::DefWindowProcW(h, m, a, b)
    }
    if !ALL.has(h) { return msg::DefWindowProcW(h, m, a, b) }
    let s = style(h);
    let hit = |b: isize| { let p = super::unpack(b); both(h).iter().position(|r| r.has(p.x, p.y)).map_or(-1, |i| i as i32) };
    match m {
        WM_CREATE => {
            if s & UDS_AUTOBUDDY != 0 { let of = super::us(|u| { let k = &u.wins.get(&u.wins.get(&h)?.parent)?.kids; let i = k.iter().position(|k| *k == h)?; i.checked_sub(1).map(|i| k[i]) }); if let Some(of) = of { belongs(h, of); } }
            0
        }
        WM_NCDESTROY => { let of = get(h, |t| t.of); if of != 0 && exists(of) { crate::shell::RemoveWindowSubclass(of, in_field as *const () as usize, h); } ALL.take(h); 0 }
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let (hot, held) = get(h, |t| (t.hot, t.held.map_or(-1, |x| x.0)));
            painting(h, 0, |_, sf, r| {
                let (l, off) = (look::look(), s & WS_DISABLED != 0);
                sf.solid(r, paint::behind(h));
                let (round, line) = (look::fine(6.0), look::fine(1.0).max(1.0));
                sf.round(r, round, Some(l.field), Some((l.field_line, line)));
                for (i, q) in both(h).into_iter().enumerate() {
                    let i = i as i32;
                    if !off && (hot == i || held == i) { sf.round(q.inner(look::scaled(2), look::scaled(2)), look::fine(4.0), Some(if held == i { l.button } else { l.hot }), None); }
                    look::chevron(sf, q, if s & UDS_HORZ != 0 { if i == 0 { 3 } else { 2 } } else if i == 0 { 1 } else { 0 }, if off { l.line } else { l.text });
                }
            });
            0
        }
        WM_ENABLE | WM_SIZE | WM_STYLECHANGED => { paint::again(h); 0 }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            let k = hit(b);
            if k < 0 { return 0 }
            let of = get(h, |t| t.of);
            if of != 0 && super::class_is(of, "Edit") && w(of, |w| w.style & WS_DISABLED == 0).unwrap_or(false) { input::focus(of); }
            input::SetCapture(h);
            let much = get(h, |t| { t.held = Some((k, msg::now())); t.hot = k; t.quick.first().map_or(1, |q| q.1) });
            paint::again(h);
            step(h, k, much);
            if exists(h) { msg::SetTimer(h, AGAIN, 400, 0); }
            0
        }
        WM_TIMER if a == AGAIN => {
            let Some((k, since)) = ALL.with(h, |t| t.held).flatten() else { msg::KillTimer(h, AGAIN); return 0 };
            msg::SetTimer(h, AGAIN, 60, 0);
            let (p, o) = (input::cursor(), super::origin(h));
            // (only while the mouse is still on it)
            if !both(h)[k as usize].has(p.x - o.x, p.y - o.y) { return 0 }
            let gone = msg::now().wrapping_sub(since) / 1000;
            step(h, k, get(h, |t| t.quick.iter().rev().find(|q| q.0 <= gone).or(t.quick.first()).map_or(1, |q| q.1)));
            0
        }
        WM_LBUTTONUP => { if super::us(|u| u.capture) == h { input::ReleaseCapture(); } 0 }
        WM_CAPTURECHANGED => { if get(h, |t| t.held.take()).is_some() { msg::KillTimer(h, AGAIN); paint::again(h); done(h); if exists(h) { note_only(h, NM_RELEASEDCAPTURE); } } 0 }
        WM_MOUSEMOVE => { let k = hit(b); if get(h, |t| std::mem::replace(&mut t.hot, k)) != k { paint::again(h); watch_leaving(h); } 0 }
        WM_MOUSELEAVE => { get(h, |t| t.hot = -1); paint::again(h); 0 }
        WM_MOUSEWHEEL => { wheel(h, a); 0 }

        UDM_SETRANGE => { get(h, |t| (t.max, t.min) = (b as i16 as i32, (b >> 16) as i16 as i32)); 0 }
        UDM_GETRANGE => get(h, |t| super::pack(t.max, t.min)) as u32 as isize,
        UDM_SETRANGE32 => { get(h, |t| (t.min, t.max) = (a as i32, b as i32)); 0 }
        UDM_GETRANGE32 => { let (x, y) = get(h, |t| (t.min, t.max)); if a != 0 { *(a as *mut i32) = x; } if b != 0 { *(b as *mut i32) = y; } 0 }
        UDM_SETPOS => put(h, b as i16 as i32) as i16 as isize,
        UDM_SETPOS32 => put(h, b as i32) as isize,
        UDM_GETPOS => { let (v, ok) = read(h); (v as u32 & 0xffff | if ok { 0 } else { 0x1_0000 }) as isize }
        UDM_GETPOS32 => { let (v, ok) = read(h); if b != 0 { *(b as *mut i32) = !ok as i32; } v as isize }
        UDM_SETBUDDY => belongs(h, a) as isize,
        UDM_GETBUDDY => get(h, |t| t.of) as isize,
        UDM_SETBASE => { if !matches!(a, 10 | 16) { return 0 } let (pos, _) = read(h); let was = get(h, |t| std::mem::replace(&mut t.base, a as u32)); put(h, pos); was as isize }
        UDM_GETBASE => get(h, |t| t.base) as isize,
        UDM_SETACCEL => { if a == 0 || b == 0 { return 0 } let v: Vec<(u32, i32)> = (0..a).map(|i| { let p = b as *const u32; (*p.add(i * 2), *p.add(i * 2 + 1) as i32) }).collect(); get(h, |t| t.quick = v); 1 }
        UDM_GETACCEL => { let v = get(h, |t| t.quick.clone()); if b != 0 { for (i, q) in v.iter().take(a).enumerate() { let p = b as *mut u32; *p.add(i * 2) = q.0; *p.add(i * 2 + 1) = q.1 as u32; } } v.len() as isize }
        UDM_SETUNICODEFORMAT | UDM_GETUNICODEFORMAT => 1,
        _ => msg::DefWindowProcW(h, m, a, b),
    }
}

win! {
    fn CreateUpDownControl(style: u32, x: i32, y: i32, cx: i32, cy: i32, p: usize, id: i32, inst: usize, of: usize, upper: i32, lower: i32, pos: i32) -> usize {
        let h = super::create(Create { ex: 0, class: Named::Text("msctls_updown32".into()), text: Vec::new(), style, x, y, w: cx, h: cy, parent: p, menu: id as usize, inst, with: 0 });
        if h == 0 { return 0 }
        if of != 0 { belongs(h, of); }
        get(h, |t| (t.min, t.max) = (lower, upper));
        put(h, pos);
        h
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_written_and_read() {
        for (v, base, plain, t) in [(1234567, 10, false, "1,234,567"), (-1234, 10, false, "-1,234"), (123, 10, false, "123"), (1234, 10, true, "1234"), (255, 16, true, "0x00FF"), (0, 10, false, "0")] {
            assert_eq!(written(v, base, plain), t);
            assert_eq!(number(t, base), Some(v));
        }
        assert_eq!((number("", 10), number("12 cm", 10), number(" 7 ", 10)), (None, None, Some(7)));
    }

    #[test]
    fn past_the_end_it_stays_or_begins_again() {
        assert_eq!((next(5, 1, 0, 10, false), next(9, 5, 0, 10, true), next(10, 1, 0, 10, true), next(10, 1, 0, 10, false)), (6, 10, 0, 10));
        assert_eq!((next(0, -1, 0, 10, true), next(0, -1, 0, 10, false), next(1, 1, 10, 0, false)), (10, 0, 2));
        assert_eq!(next(i32::MAX, 20, i32::MIN, i32::MAX, false), i32::MAX);
    }
}
