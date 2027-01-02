//! Text with links in it (SysLink): "Read <a href="https://…">the page</a>". The task dialog's texts are these too.

use super::{exists, input, kit::*, look, msg, n::*, paint, us, w, Kept};
use crate::{facts::ui::*, gdi::{self, region::{Point, Rect}, text::Font}, win::*};

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Link { pub id: String, pub to: String, off: bool, seen: bool }
/// A text cut where a link begins or ends, and the links.
#[derive(Clone, Default)]
pub struct Text { parts: Vec<(String, Option<usize>)>, pub links: Vec<Link> }
/// A piece of a line: where it is, what it says, and which link it's of.
struct Piece { r: Rect, text: String, link: Option<usize> }

/// Reads it. Anything in angle brackets that isn't a link is text like any other.
pub fn read(t: &str) -> Text {
    let (mut out, mut rest) = (Text::default(), t);
    let low = |s: &str| s.to_ascii_lowercase();
    loop {
        let all = low(rest);
        let found = all.match_indices("<a").map(|m| m.0).find(|i| matches!(all.as_bytes().get(i + 2), Some(b' ' | b'>' | b'\t' | b'\n' | b'\r')));
        let Some((i, head, end)) = found.and_then(|i| { let head = i + all[i..].find('>')?; Some((i, head, head + all[head..].find("</a>")?)) }) else { break };
        if i > 0 { out.parts.push((rest[..i].into(), None)); }
        let said = |name: &str| { let tag = &rest[i + 2..head]; let at = low(tag).find(&format!("{name}="))? + name.len() + 1; let v = tag[at..].trim_start(); let q = v.chars().next()?; Some(if q == '"' || q == '\'' { v[1..].split(q).next()? } else { v.split_whitespace().next()? }.to_string()) };
        out.links.push(Link { id: said("id").unwrap_or_default(), to: said("href").unwrap_or_default(), ..Link::default() });
        out.parts.push((rest[head + 1..end].into(), Some(out.links.len() - 1)));
        rest = &rest[end + 4..];
    }
    if !rest.is_empty() { out.parts.push((rest.into(), None)); }
    out
}
impl Text {
    /// What it says, without what makes its links.
    pub fn plain(&self) -> String { self.parts.iter().map(|p| p.0.as_str()).collect() }
    /// Its lines in a width, and how wide and high it all is.
    fn laid(&self, f: &Font, width: i32) -> (Vec<Piece>, (i32, i32)) {
        let (mut out, mut x, mut y, mut most) = (Vec::<Piece>::new(), 0, 0, 0);
        let wd = |s: &str| f.width(&crate::win::w(s));
        for (t, link) in &self.parts {
            for (i, l) in t.replace("\r\n", "\n").split('\n').enumerate() {
                if i > 0 { x = 0; y += f.height(); }
                for word in l.split_inclusive([' ', '\t']) {
                    let (all, bare) = (wd(word), wd(word.trim_end()));
                    if x > 0 && x + bare > width { x = 0; y += f.height(); }
                    most = most.max(x + bare);
                    match out.last_mut().filter(|p| p.link == *link && p.r.t == y && p.r.r == x) { Some(p) => { p.text.push_str(word); p.r.r += all; } None => out.push(Piece { r: Rect::new(x, y, x + all, y + f.height()), text: word.into(), link: *link }) }
                    x += all;
                }
            }
        }
        (out, (most, y + f.height()))
    }
    pub fn size(&self, f: &Font, width: i32) -> (i32, i32) { self.laid(f, width).1 }
}

/// `on`: the link that has the keys. `hot`: the one under the mouse.
struct Shown { text: Text, font: usize, on: usize, hot: Option<usize>, held: Option<usize> }
static ALL: Kept<Shown> = Kept::new();
fn hit(h: usize, p: Point) -> Option<usize> { let r = super::size_of(h, false); ALL.with(h, |x| x.text.laid(&font_of(x.font), r.w()).0.iter().find(|q| q.link.is_some() && q.r.has(p.x, p.y)).and_then(|q| q.link)).flatten() }

/// LITEM: what's meant 0, which 4, its state 8 and which of that 12, its name 16 (48 letters) and where it goes 112 (2084 letters).
const ITEM: usize = 4280;
unsafe fn item_to(l: &Link, on: bool, i: usize, p: usize) {
    let d = |o: usize| (p + o) as *mut u32;
    let m = *d(0);
    *d(4) = i as u32;
    if m & LIF_STATE != 0 { let v = if on { LIS_FOCUSED } else { 0 } | if l.off { 0 } else { LIS_ENABLED } | if l.seen { LIS_VISITED } else { 0 }; *d(8) = v & *d(12); }
    if m & LIF_ITEMID != 0 { text_to(&l.id, p + 16, 48, true); }
    if m & LIF_URL != 0 { text_to(&l.to, p + 112, 2084, true); }
}
unsafe fn tell(h: usize, code: u32, i: usize) {
    let Some(l) = ALL.with(h, |x| x.text.links.get(i).cloned()).flatten() else { return };
    if l.off { return }
    let mut v = [0u32; ITEM / 4];
    (v[0], v[3]) = (LIF_ITEMINDEX | LIF_STATE | LIF_ITEMID | LIF_URL, u32::MAX);
    item_to(&l, true, i, v.as_mut_ptr() as usize);
    note(h, code, &mut v);
}

pub unsafe extern "win64" fn link(h: usize, m: u32, a: usize, b: isize) -> isize {
    if m == WM_NCCREATE { ALL.put(h, Shown { text: Text::default(), font: 0, on: 0, hot: None, held: None }); let r = msg::DefWindowProcW(h, m, a, b); let t = w(h, |w| String::from_utf16_lossy(&w.text)).unwrap_or_default(); ALL.with(h, |x| x.text = read(&t)); return r }
    if !ALL.has(h) { return msg::DefWindowProcW(h, m, a, b) }
    let count = || ALL.with(h, |x| x.text.links.len()).unwrap_or(0);
    let item = |p: usize| { let i = *((p + 4) as *const u32) as usize; if *(p as *const u32) & LIF_ITEMINDEX != 0 && i < count() { Some(i) } else { None } };
    match m {
        WM_NCDESTROY => { ALL.take(h); 0 }
        WM_ERASEBKGND => 1,
        WM_SETFONT => { ALL.with(h, |x| x.font = a); paint::again(h); 0 }
        WM_GETFONT => ALL.with(h, |x| x.font as isize).unwrap_or(0),
        WM_SETTEXT => { let r = msg::DefWindowProcW(h, m, a, b); let t = wide(b as _); ALL.with(h, |x| { x.text = read(&t); x.on = 0; x.hot = None; }); paint::again(h); r }
        WM_SIZE | WM_ENABLE | WM_SETFOCUS | WM_KILLFOCUS => { paint::again(h); 0 }
        WM_PAINT => {
            let font = ALL.with(h, |x| x.font).unwrap_or(0);
            let off = w(h, |w| w.style & WS_DISABLED != 0).unwrap_or(false);
            super::button::painted(h, font, WM_CTLCOLORSTATIC, true, |d, s, r, ink| {
                let (l, f) = (look::look(), font_of(font));
                let keys = us(|u| u.focus) == h && input::cues();
                gdi::SetBkMode(d, 1);
                ALL.with(h, |x| for p in x.text.laid(&f, r.w()).0 {
                    let c = match p.link { _ if off => l.dim, None => ink, Some(i) if x.text.links[i].off => l.dim, Some(_) => l.accent };
                    f.draw(s, p.r.l, p.r.t + f.up, &f.laid(&crate::win::w(&p.text), 0), c, None);
                    let Some(i) = p.link else { continue };
                    if x.hot == Some(i) && !off { s.solid(Rect::new(p.r.l, p.r.t + f.up + look::scaled(2), p.r.r, p.r.t + f.up + look::scaled(3)), c); }
                    if keys && x.on == i { s.round(p.r, look::fine(3.0), None, Some((l.text, look::fine(1.5)))); }
                });
            });
            0
        }
        WM_NCHITTEST => { let (p, o) = (super::unpack(b), super::origin(h)); if hit(h, Point { x: p.x - o.x, y: p.y - o.y }).is_some() { HTCLIENT as isize } else { HTTRANSPARENT as isize } }
        WM_SETCURSOR if b & 0xffff == HTCLIENT as isize => { input::SetCursor(super::res::standard_cursor(32649)); 1 }
        WM_GETDLGCODE => {
            // (Tab goes through its links first)
            let back = input::held(VK_SHIFT);
            let on = ALL.with(h, |x| x.on).unwrap_or(0);
            let tab = b != 0 && (*(b as *const msg::Msg)).m == WM_KEYDOWN && (*(b as *const msg::Msg)).a as u32 == VK_TAB;
            (if tab && if back { on > 0 } else { on + 1 < count() } { DLGC_WANTTAB } else { 0 } | if b != 0 && (*(b as *const msg::Msg)).a as u32 == VK_RETURN { DLGC_WANTALLKEYS } else { 0 }) as isize
        }
        WM_KEYDOWN => {
            match a as u32 {
                VK_TAB => { let back = input::held(VK_SHIFT); ALL.with(h, |x| x.on = if back { x.on.saturating_sub(1) } else { (x.on + 1).min(x.text.links.len().max(1) - 1) }); paint::again(h); }
                VK_RETURN | VK_SPACE => tell(h, NM_RETURN, ALL.with(h, |x| x.on).unwrap_or(0)),
                _ => {}
            }
            0
        }
        WM_MOUSEMOVE => { let k = hit(h, super::unpack(b)); if ALL.with(h, |x| std::mem::replace(&mut x.hot, k)) != Some(k) { paint::again(h); watch_leaving(h); } 0 }
        WM_MOUSELEAVE => { ALL.with(h, |x| x.hot = None); paint::again(h); 0 }
        WM_LBUTTONDOWN => { let k = hit(h, super::unpack(b)); ALL.with(h, |x| { x.held = k; if let Some(k) = k { x.on = k; } }); if k.is_some() { input::focus(h); } 0 }
        WM_LBUTTONUP => { let k = hit(h, super::unpack(b)); let was = ALL.with(h, |x| x.held.take()).flatten(); if let Some(i) = k.filter(|_| k == was) { tell(h, NM_CLICK, i); } 0 }
        LM_HITTEST => { let k = hit(h, *(b as *const Point)); if let Some(i) = k { let l = ALL.with(h, |x| x.text.links[i].clone()).unwrap_or_default(); let p = b as usize + 8; *(p as *mut u32) = LIF_ITEMINDEX | LIF_ITEMID; item_to(&l, false, i, p); } k.is_some() as isize }
        // (the height it needs in the width that's said, and how big that is)
        LM_GETIDEALHEIGHT => { let wide = if a != 0 { a as i32 } else { super::size_of(h, false).w() }; let z = ALL.with(h, |x| x.text.size(&font_of(x.font), wide)).unwrap_or_default(); if b != 0 { *(b as *mut [i32; 2]) = [z.0, z.1]; } z.1 as isize }
        LM_GETITEM => { let Some(i) = item(b as usize) else { return 0 }; let (l, on) = ALL.with(h, |x| (x.text.links[i].clone(), x.on == i)).unwrap_or_default(); item_to(&l, on && us(|u| u.focus) == h, i, b as usize); 1 }
        LM_SETITEM => {
            let p = b as usize;
            let Some(i) = item(p) else { return 0 };
            let (m, s, k) = (*(p as *const u32), *((p + 8) as *const u32), *((p + 12) as *const u32));
            let (id, to) = (if m & LIF_ITEMID != 0 { Some(wide((p + 16) as _)) } else { None }, if m & LIF_URL != 0 { Some(wide((p + 112) as _)) } else { None });
            ALL.with(h, |x| {
                let l = &mut x.text.links[i];
                if m & LIF_STATE != 0 { if k & LIS_ENABLED != 0 { l.off = s & LIS_ENABLED == 0; } if k & LIS_VISITED != 0 { l.seen = s & LIS_VISITED != 0; } if k & s & LIS_FOCUSED != 0 { x.on = i; } }
                let l = &mut x.text.links[i];
                if let Some(t) = id { l.id = t; }
                if let Some(t) = to { l.to = t; }
            });
            if exists(h) { paint::again(h); }
            1
        }
        _ => msg::DefWindowProcW(h, m, a, b),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_are_read_and_the_rest_stays_text() {
        let t = read("See <A HREF=\"https://a.b/?x=1\" id='one'>the page</A> or <a>this</a>. 1 < 2 <about>");
        assert_eq!(t.plain(), "See the page or this. 1 < 2 <about>");
        assert_eq!(t.links.len(), 2);
        assert_eq!((t.links[0].to.as_str(), t.links[0].id.as_str(), t.links[1].to.as_str()), ("https://a.b/?x=1", "one", ""));
        assert_eq!(read("<a href=\"x\">never ends").plain(), "<a href=\"x\">never ends");
        assert_eq!(read("").plain(), "");
    }

    #[test]
    fn its_lines_fit() {
        let f = look::ui_font();
        let t = read("some words and <a href=\"x\">a link of several words</a> and more of them\nand a line");
        let (p, (wide, high)) = t.laid(&f, 120);
        assert!(wide <= 120 && high >= 4 * f.height() && p.iter().filter(|p| p.link.is_some()).count() >= 2);
        assert_eq!(p.last().unwrap().r.b, high);
    }
}
