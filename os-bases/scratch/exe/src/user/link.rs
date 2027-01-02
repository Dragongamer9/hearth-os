//! Text with links in it (SysLink): `<a href="https://…">like this</a>`. The window around it is told when one is clicked, and does what it wants with that.

use super::{input, look, msg, n::*, paint, us, w, Kept};
use crate::{gdi::{self, draw::swap, region::{Point, Rect}}, win::*};

/// One link: its name, its address, and whether it can be clicked.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Link { pub id: String, pub to: String, pub on: bool }
#[derive(Default)]
struct Is { font: usize, links: Vec<Link>, hot: Option<usize>, at: usize }
static ALL: Kept<Is> = Kept::new();

/// The text in pieces, each with the number of the link it belongs to, and the links.
pub fn read(t: &str) -> (Vec<(String, Option<usize>)>, Vec<Link>) {
    let (mut out, mut links): (Vec<(String, Option<usize>)>, Vec<Link>) = (Vec::new(), Vec::new());
    let (mut rest, mut inside) = (t, None);
    while let Some(i) = rest.find('<') {
        let (a, b) = rest.split_at(i);
        if !a.is_empty() { out.push((a.into(), inside)); }
        let Some(e) = b.find('>') else { rest = b; break };
        let tag = &b[1..e];
        let low = tag.to_ascii_lowercase();
        if low == "a" || low.starts_with("a ") {
            let part = |n: &str| low.find(&format!("{n}=")).map(|k| { let v = tag[k + n.len() + 1..].trim_start(); match v.chars().next() { Some(q @ ('"' | '\'')) => v[1..].split(q).next().unwrap_or("").to_string(), _ => v.split_whitespace().next().unwrap_or("").to_string() } }).unwrap_or_default();
            links.push(Link { id: part("id"), to: part("href"), on: true });
            inside = Some(links.len() - 1);
        } else if low == "/a" { inside = None; } else { out.push((b[..=e].into(), inside)); }
        rest = &b[e + 1..];
    }
    if !rest.is_empty() { out.push((rest.into(), inside)); }
    (out, links)
}
pub fn plain(t: &str) -> String { read(t).0.into_iter().map(|p| p.0).collect() }

/// Where each piece is when a line may be that wide, and how high all of it is.
fn laid(t: &str, font: &gdi::text::Font, wide: i32) -> (Vec<(String, Option<usize>, Rect)>, i32) {
    let high = font.height();
    let (mut x, mut y, mut out) = (0, 0, Vec::<(String, Option<usize>, Rect)>::new());
    for (t, k) in read(t).0 {
        for (i, line) in t.split('\n').enumerate() {
            if i > 0 { x = 0; y += high; }
            for word in line.trim_end_matches('\r').split_inclusive(' ') {
                let n = font.width(&crate::win::w(word));
                if x > 0 && x + font.width(&crate::win::w(word.trim_end())) > wide { x = 0; y += high; }
                match out.last_mut().filter(|o| o.1 == k && o.2.t == y && o.2.r == x) { Some(o) => { o.0.push_str(word); o.2.r += n; } None => out.push((word.into(), k, Rect::new(x, y, x + n, y + high))) }
                x += n;
            }
        }
    }
    (out, y + high)
}
pub fn height(t: &str, font: usize, wide: i32) -> i32 { laid(t, &super::kit::font_of(font), wide).1 }
fn here(h: usize) -> (Vec<(String, Option<usize>, Rect)>, i32) { laid(&paint::said(h), &super::kit::font_of(ALL.with(h, |i| i.font).unwrap_or(0)), super::size_of(h, false).w()) }
fn link_at(h: usize, p: Point) -> Option<usize> { here(h).0.into_iter().find(|x| x.2.has(p.x, p.y)).and_then(|x| x.1).filter(|k| ALL.with(h, |i| i.links.get(*k).is_some_and(|l| l.on)) == Some(true)) }
/// NMLINK, after what every notice begins with: which one 4, its name 16 and its address 112.
unsafe fn tell(h: usize, k: usize, code: i32) {
    let Some(l) = ALL.with(h, |i| i.links.get(k).cloned()).flatten() else { return };
    let mut b = [0u16; (16 + 96 + 2084 * 2) / 2];
    b[0] = 1;
    b[2] = k as u16;
    super::convert::put_most(&crate::win::w(&l.id), b[8..].as_mut_ptr(), 48, true);
    super::convert::put_most(&crate::win::w(&l.to), b[56..].as_mut_ptr(), 2083, true);
    super::kit::note(h, code as u32, &mut b);
}
/// LITEM: what's meant 0, which 4, how it is 8 and which of that 12, name 16, address 112.
unsafe fn item(h: usize, p: usize, set: bool) -> isize {
    let (what, k, state, mask) = (*(p as *const u32), *((p + 4) as *const i32), *((p + 8) as *const u32), *((p + 12) as *const u32));
    let (id, to) = if set { (wide((p + 16) as _), wide((p + 112) as _)) } else { Default::default() };
    let r = ALL.with(h, |i| {
        let l = i.links.get_mut(k.max(0) as usize)?;
        if set { if what & 2 != 0 && mask & 2 != 0 { l.on = state & 2 != 0; } if what & 4 != 0 { l.id = id; } if what & 8 != 0 { l.to = to; } }
        Some(l.clone())
    }).flatten();
    let Some(l) = r else { return 0 };
    if set { paint::again(h); return 1 }
    if what & 2 != 0 { *((p + 8) as *mut u32) = if l.on { 2 } else { 0 } & mask; }
    if what & 4 != 0 { super::convert::put_most(&crate::win::w(&l.id), (p + 16) as *mut u16, 48, true); }
    if what & 8 != 0 { super::convert::put_most(&crate::win::w(&l.to), (p + 112) as *mut u16, 2083, true); }
    1
}

pub unsafe extern "win64" fn link(h: usize, m: u32, a: usize, b: isize) -> isize {
    match m {
        WM_NCCREATE => { ALL.put(h, Is::default()); let r = msg::DefWindowProcW(h, m, a, b); let l = read(&paint::said(h)).1; ALL.with(h, |i| i.links = l); return r }
        WM_NCDESTROY => { ALL.take(h); }
        WM_SETTEXT => { let r = msg::DefWindowProcW(h, m, a, b); let l = read(&paint::said(h)).1; ALL.with(h, |i| i.links = l); paint::spoil(h, None, true); return r }
        WM_SETFONT => { ALL.with(h, |i| i.font = a); paint::spoil(h, None, true); return 0 }
        WM_GETFONT => return ALL.with(h, |i| i.font as isize).unwrap_or(0),
        WM_ERASEBKGND => return 1,
        WM_PAINT => {
            let (font, hot, at, on) = ALL.with(h, |i| (i.font, i.hot, i.at, i.links.iter().map(|l| l.on).collect::<Vec<_>>())).unwrap_or_default();
            let (all, focus) = (here(h).0, us(|u| u.focus) == h && input::cues());
            super::button::painted(h, font, WM_CTLCOLORSTATIC, true, |d, s, _, ink| {
                let (l, f) = (look::look(), super::kit::font_of(font));
                gdi::SetBkMode(d, 1);
                for (t, k, r) in all {
                    let live = k.is_some_and(|k| on.get(k) == Some(&true));
                    let c = if live { if l.dark { gdi::draw::mix(l.accent, 0xffffff, 50) & 0xff_ffff } else { gdi::draw::mix(l.accent, 0x000000, 60) & 0xff_ffff } } else { ink };
                    gdi::SetTextColor(d, swap(c));
                    paint::text_in(d, &t, &mut { r }, 0x120 | 0x800);
                    if live { let (y, n) = (r.t + f.up + look::scaled(2), look::scaled(if k == hot { 2 } else { 1 }).max(1)); s.solid(Rect::new(r.l, y, r.l + f.width(&crate::win::w(t.trim_end())), y + n), c); }
                    if focus && k == Some(at) && live { s.round(r.inner(-look::scaled(2), 0), look::fine(3.0), None, Some((l.text, look::fine(1.0).max(1.0)))); }
                }
            });
            return 0
        }
        WM_MOUSEMOVE => { let p = super::unpack(b); let k = link_at(h, p); if ALL.with(h, |i| std::mem::replace(&mut i.hot, k) != k) == Some(true) { paint::again(h); super::kit::watch_leaving(h); } return 0 }
        WM_MOUSELEAVE => { if ALL.with(h, |i| i.hot.take().is_some()) == Some(true) { paint::again(h); } return 0 }
        WM_SETCURSOR if b as i16 as i32 == HTCLIENT => { let p = input::cursor(); let o = super::origin(h); if link_at(h, Point { x: p.x - o.x, y: p.y - o.y }).is_some() { input::SetCursor(super::res::standard_cursor(32649)); return 1 } }
        WM_LBUTTONDOWN => { input::focus(h); return 0 }
        WM_LBUTTONUP => { if let Some(k) = link_at(h, super::unpack(b)) { ALL.with(h, |i| i.at = k); tell(h, k, -2); } return 0 }
        WM_KEYDOWN if matches!(a as u32, VK_RETURN | VK_SPACE) => { let k = ALL.with(h, |i| i.at).unwrap_or(0); tell(h, k, -4); return 0 }
        WM_KEYDOWN if a as u32 == VK_TAB => {
            // (from one link to the next, and after the last one on to what comes behind)
            let back = input::held(VK_SHIFT);
            let more = ALL.with(h, |i| { let n = if back { i.at.checked_sub(1) } else { Some(i.at + 1) }.filter(|k| *k < i.links.len()); if let Some(n) = n { i.at = n; } n.is_some() }) == Some(true);
            if more { paint::again(h); } else { msg::post(w(h, |w| w.parent).unwrap_or(0), WM_NEXTDLGCTL, back as usize, 0); }
            return 0
        }
        WM_SETFOCUS | WM_KILLFOCUS => { paint::again(h); return 0 }
        WM_GETDLGCODE => { let back = input::held(VK_SHIFT); let more = ALL.with(h, |i| if back { i.at > 0 } else { i.at + 1 < i.links.len() }) == Some(true); return if a as u32 == VK_RETURN || a as u32 == VK_TAB && more { DLGC_WANTALLKEYS } else { 0x100 } as isize }
        // (LM_HITTEST, LM_GETIDEALSIZE, LM_SETITEM, LM_GETITEM)
        0x700 => { let p = *(b as *const Point); let k = link_at(h, p); if let Some(k) = k { *((b + 12) as *mut i32) = k as i32; } return k.is_some() as isize }
        0x701 => { let n = laid(&paint::said(h), &super::kit::font_of(ALL.with(h, |i| i.font).unwrap_or(0)), if a == 0 { super::size_of(h, false).w() } else { a as i32 }); if b != 0 { *(b as *mut [i32; 2]) = [n.0.iter().map(|x| x.2.r).max().unwrap_or(0), n.1]; } return n.1 as isize }
        0x702 => return item(h, b as usize, true),
        0x703 => return item(h, b as usize, false),
        _ => {}
    }
    msg::DefWindowProcW(h, m, a, b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_are_found_in_a_text() {
        let (t, l) = read("See <A HREF=\"https://x.y/?a=1\">our page</A> or <a id=\"more\">more</a>. 1 < 2");
        assert_eq!(t.iter().map(|x| (x.0.as_str(), x.1)).collect::<Vec<_>>(), [("See ", None), ("our page", Some(0)), (" or ", None), ("more", Some(1)), (". 1 ", None), ("< 2", None)]);
        assert_eq!(l, [Link { id: "".into(), to: "https://x.y/?a=1".into(), on: true }, Link { id: "more".into(), to: "".into(), on: true }]);
        assert_eq!(plain("a <b>c</b> <a>d</a>"), "a <b>c</b> d");
    }
}
