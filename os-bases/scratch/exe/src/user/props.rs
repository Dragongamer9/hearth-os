//! Property pages (PropertySheet): several dialogs of a program's in one window, behind tabs, with OK, Cancel and Apply; or one after another, as a wizard
//! with Back and Next. ("Property Sheets" on learn.microsoft.com. The structs are read by the length of an address, so a 32 bit program's are read as they are.)

use super::*;
use crate::{com::{long, word, Low}, old::back};

/// Where the n-th thing as long as an address is, behind the two numbers both structs begin with.
fn at(n: usize) -> usize { 8 + n * long() }

/// One page: the program's own struct, copied (the page gets that one when it begins), and its window when it has been seen.
struct Page { own: Low, flags: u32, title: String, h: usize, changed: bool }
impl Page {
    unsafe fn new(p: usize, two: bool) -> Option<Page> {
        let n = *(p as *const u32) as usize;
        if !(at(5)..=at(12)).contains(&n) { return None }
        let own = Low::room(at(12));
        std::ptr::copy_nonoverlapping(p as *const u8, own.at() as *mut u8, n);
        let flags = *((p + 4) as *const u32);
        let inst = word(p + at(0));
        let title = if flags & 8 != 0 { text(inst, word(p + at(3)), two) } else { String::new() };
        let g = Page { own, flags, title, h: 0, changed: false };
        g.tell(0, 0);
        Some(g)
    }
    fn part(&self, n: usize) -> usize { unsafe { word(self.own.at() + at(n)) } }
    unsafe fn dialog(&self, two: bool) -> Option<Template> { let t = self.part(1); if self.flags & 1 != 0 { Some(template(t)) } else { found(self.part(0), &if two { Named::w(t as _) } else { Named::a(t as _) }) } }
    /// Its own function hears that it's made (2) and let go (1). What it says about being made counts.
    unsafe fn tell(&self, what: u32, h: usize) -> u32 { let f = self.part(6); if self.flags & 0x80 == 0 || f == 0 { return 1 } let f: extern "win64" fn(usize, u32, usize) -> u32 = std::mem::transmute(back(f)); f(h, what, self.own.at()) }
}
unsafe fn text(inst: usize, v: usize, two: bool) -> String { if v != 0 && v < 65536 { res::string(inst, v as u32).map(String::from_utf16_lossy).unwrap_or_default() } else if two { wide(v as _) } else { narrow(v as _) } }

struct Sheet { pages: Vec<Page>, cur: usize, two: bool, wizard: bool, tabs: usize, place: Rect, result: isize, over: bool, modal: bool }
static SHEETS: Kept<Sheet> = Kept::new();
/// Pages a program made one by one (CreatePropertySheetPage), until a window takes them.
static LOOSE: super::super::Lock<Vec<(usize, Page)>> = super::super::Lock::new(Vec::new());
const TABS: u32 = 0x3020; const APPLY: u32 = 0x3021; const LINE: u32 = 0x3022; const BACK: u32 = 0x3023; const NEXT: u32 = 0x3024; const FINISH: u32 = 0x3025; const HELP: u32 = 9;
const ACTIVE: i32 = -200; const LEAVES: i32 = -201; const APPLIED: i32 = -202; const GONE: i32 = -203; const HELPED: i32 = -205; const BACKED: i32 = -206; const NEXTED: i32 = -207; const FINISHED: i32 = -208; const MAY_GO: i32 = -209;

fn get<T: Default>(h: usize, f: impl FnOnce(&mut Sheet) -> T) -> T { SHEETS.with(h, f).unwrap_or_default() }
/// Tells a page something (WM_NOTIFY). Gives its answer.
unsafe fn note(h: usize, page: usize, code: i32, more: isize) -> i32 { let v: [u64; 4] = [h as u64, 0, code as u32 as u64, more as u64]; if exists(page) { msg::send(page, WM_NOTIFY, 0, v.as_ptr() as isize) as i32 } else { 0 } }
fn here(h: usize) -> usize { get(h, |s| s.pages.get(s.cur).map_or(0, |p| p.h)) }
fn button(h: usize, id: u32) -> usize { unsafe { GetDlgItem(h, id as i32) } }

/// Brings a page to the front. `way`: where to go on when it doesn't want to be seen.
unsafe fn turn(h: usize, mut to: usize, way: isize) -> bool {
    let n = get(h, |s| s.pages.len());
    for _ in 0..=n {
        if to >= n { return false }
        if get(h, |s| s.pages[to].h) == 0 && !open(h, to) { return false }
        let was = here(h);
        let p = get(h, |s| { s.cur = to; s.pages[to].h });
        let r = note(h, p, ACTIVE, 0);
        if !exists(h) { return false }
        if r != 0 { // (-1: not now, the next one; or the page to show instead)
            let next = if r == -1 { to as isize + way } else { numbered(h, r as u32).map_or(-1, |i| i as isize) };
            if next < 0 { get(h, |s| s.cur = s.pages.iter().position(|p| p.h == was).unwrap_or(0)); return false }
            to = next as usize;
            continue
        }
        for o in get(h, |s| s.pages.iter().map(|p| p.h).filter(|x| *x != 0 && *x != p).collect::<Vec<_>>()) { super::super::show(o, 0); }
        super::super::show(p, 5);
        let (tabs, wizard, title) = get(h, |s| (s.tabs, s.wizard, s.pages[to].title.clone()));
        if tabs != 0 { msg::send(tabs, 0x130c, to, 0); }
        if wizard && !title.is_empty() { paint::say(h, &title); }
        let f = next_tab(p, 0, false);
        if w(h, |w| w.is(WS_VISIBLE)) == Some(true) && (tabs == 0 || us(|u| u.focus) != tabs) { pick_up(h, if f != 0 { f } else { h }); }
        return true
    }
    false
}
fn numbered(h: usize, id: u32) -> Option<usize> { get(h, |s| s.pages.iter().position(|p| p.flags & 1 == 0 && p.part(1) as u32 == id)) }
unsafe fn open(h: usize, i: usize) -> bool {
    let Some((t, inst, proc, with, two, r)) = SHEETS.with(h, |s| { let p = &s.pages[i]; Some((p.dialog(s.two)?, p.part(0), p.part(4), p.own.at(), s.two, s.place)) }).flatten() else { return false };
    if SHEETS.with(h, |s| s.pages[i].tell(2, 0)) == Some(0) { return false }
    let mut t = t;
    t.all.style = t.all.style & !(WS_POPUP | WS_CAPTION | WS_THICKFRAME | WS_SYSMENU | WS_DISABLED | WS_VISIBLE) | WS_CHILD | 0x400;
    (t.all.x, t.all.y, t.all.ex) = (0, 0, t.all.ex | WS_EX_CONTROLPARENT);
    let p = make(inst, t, h, back(proc), with as isize, two);
    if p == 0 { return false }
    super::super::place(p, 0, r.l, r.t, r.w(), r.h(), SWP_NOZORDER | SWP_NOACTIVATE);
    get(h, |s| s.pages[i].h = p);
    true
}
/// Every page that was seen does what was set on it. `ends`: because of OK, not Apply.
unsafe fn apply(h: usize, ends: bool) -> bool {
    if note(h, here(h), LEAVES, 0) != 0 { return false }
    for (i, p) in get(h, |s| s.pages.iter().map(|p| p.h).enumerate().filter(|p| p.1 != 0).collect::<Vec<_>>()) { match note(h, p, APPLIED, ends as isize) { 1 => { turn(h, i, 1); return false } 2 => return false, _ => {} } if !exists(h) { return false } }
    get(h, |s| for p in &mut s.pages { p.changed = false; });
    if !ends { let b = button(h, APPLY); if b != 0 { if us(|u| u.focus) == b { pick_up(h, button(h, 1)); } input::EnableWindow(b, 0); } note(h, here(h), ACTIVE, 0); }
    true
}
unsafe fn end(h: usize, r: isize) {
    get(h, |s| (s.result, s.over) = (r.max(s.result), true));
    if get(h, |s| s.modal) { EndDialog(h, r); } else { super::super::show(h, 0); }
}
unsafe fn cancel(h: usize) { if note(h, here(h), MAY_GO, 0) != 0 { return } for p in get(h, |s| s.pages.iter().map(|p| p.h).filter(|p| *p != 0).collect::<Vec<_>>()) { note(h, p, GONE, 0); } end(h, 0); }
unsafe fn press(h: usize, id: u32) {
    let (cur, all) = get(h, |s| (s.cur, s.pages.len()));
    match id {
        1 => if apply(h, true) { end(h, 1); },
        2 => cancel(h),
        APPLY => { apply(h, false); }
        HELP => { note(h, here(h), HELPED, 0); }
        BACK | NEXT => {
            let (code, way) = if id == BACK { (BACKED, -1) } else { (NEXTED, 1) };
            let r = note(h, here(h), code, 0);
            if r == -1 || !exists(h) { return }
            let to = if r == 0 { cur as isize + way } else { numbered(h, r as u32).map_or(cur as isize, |i| i as isize) };
            if to >= 0 && (to as usize) < all && to as usize != cur && note(h, here(h), LEAVES, 0) == 0 { turn(h, to as usize, way); }
        }
        FINISH => if note(h, here(h), FINISHED, 0) == 0 && exists(h) { end(h, 1); },
        _ => {}
    }
}
/// Which of a wizard's buttons there are: 1 Back, 2 Next, 4 Finish, 8 Finish that can't be pressed yet.
unsafe fn buttons(h: usize, f: u32) {
    let (b, n, e) = (button(h, BACK), button(h, NEXT), button(h, FINISH));
    if n == 0 { return }
    input::EnableWindow(b, (f & 1 != 0) as i32);
    input::EnableWindow(n, (f & 2 != 0) as i32);
    input::EnableWindow(e, (f & 4 != 0) as i32);
    let last = f & 12 != 0;
    super::super::show(n, if last { 0 } else { 5 });
    super::super::show(e, if last { 5 } else { 0 });
    msg::send(h, 0x401, if last { FINISH } else { NEXT } as usize, 0);
}

unsafe extern "win64" fn sheet(h: usize, m: u32, a: usize, b: isize) -> isize {
    // (an answer of more than yes goes through the window's own word)
    let give = |v: isize| { set_room(h, RESULT, v as usize); 1 };
    if !SHEETS.has(h) { return 0 }
    match m {
        WM_COMMAND if a >> 16 == 0 => { press(h, a as u32 & 0xffff); 1 }
        WM_CLOSE => { cancel(h); 1 }
        WM_NOTIFY => {
            let n = b as *const usize;
            let tabs = get(h, |s| s.tabs);
            if tabs == 0 || *n != tabs { return 0 }
            match *(n.add(2) as *const i32) {
                -552 => give((note(h, here(h), LEAVES, 0) != 0) as isize),
                -551 => { let to = msg::send(tabs, 0x130b, 0, 0); let was = get(h, |s| s.cur); if to >= 0 && !turn(h, to as usize, 1) { msg::send(tabs, 0x130c, was, 0); } give(0) }
                _ => 0,
            }
        }
        WM_NCDESTROY => 0,
        // PSM_: what pages tell the window around them
        0x465 => { let i = if b != 0 { page_at(h, b as usize).unwrap_or(a) } else { a }; give((note(h, here(h), LEAVES, 0) == 0 && turn(h, i, 1)) as isize) }
        0x472 => give(numbered(h, b as u32).is_some_and(|i| note(h, here(h), LEAVES, 0) == 0 && turn(h, i, 1)) as isize),
        0x468 | 0x46d => { let any = get(h, |s| { for p in &mut s.pages { if p.h == a { p.changed = m == 0x468; } } s.pages.iter().any(|p| p.changed) }); let k = button(h, APPLY); if k != 0 { input::EnableWindow(k, any as i32); } give(0) }
        0x46c => { for p in get(h, |s| s.pages.iter().map(|p| p.h).filter(|p| *p != 0).collect::<Vec<_>>()) { let r = msg::send(p, 0x46c, a, b); if r != 0 { return give(r) } } give(0) }
        0x46b => { paint::say(button(h, 1), "Close"); input::EnableWindow(button(h, 2), 0); give(0) }
        0x46e => give(apply(h, false) as isize),
        0x46f | 0x478 => { let t = if m == 0x478 { wide(b as _) } else { narrow(b as _) }; paint::say(h, &if a & 1 != 0 { format!("Properties for {t}") } else { t }); give(0) }
        0x470 => { buttons(h, b as u32); give(0) }
        0x471 => { let id = match a { 0 => BACK, 1 => NEXT, 2 => FINISH, 3 => 1, 4 => APPLY, 5 => 2, 6 => HELP, _ => 0 }; press(h, id); give(0) }
        0x473 | 0x479 => { let t = if m == 0x479 { wide(b as _) } else { narrow(b as _) }; buttons(h, 4); paint::say(button(h, FINISH), &t); super::super::show(button(h, BACK), 0); give(0) }
        0x474 => give(get(h, |s| s.tabs) as isize),
        0x476 => give(if get(h, |s| s.over) { 0 } else { here(h) as isize }),
        0x481 => give(get(h, |s| s.pages.iter().position(|p| p.h == a).map_or(-1, |i| i as isize))),
        0x482 => give(get(h, |s| s.pages.get(a).map_or(0, |p| p.h as isize))),
        0x485 => give(numbered(h, b as u32).map_or(-1, |i| i as isize)),
        0x486 => give(get(h, |s| s.pages.get(a).map_or(0, |p| if p.flags & 1 == 0 { p.part(1) as isize } else { 0 }))),
        0x487 => give(get(h, |s| s.result)),
        0x467 => { let Some(p) = loose(b as usize) else { return give(0) }; let (i, tabs, t) = get(h, |s| { let t = p.title.clone(); s.pages.push(p); (s.pages.len() - 1, s.tabs, t) }); if tabs != 0 { tab(tabs, i, &t); } give(1) }
        0x466 => {
            let i = if b != 0 { page_at(h, b as usize).unwrap_or(a) } else { a };
            if i >= get(h, |s| s.pages.len()) { return give(0) }
            if get(h, |s| s.cur) == i { let n = get(h, |s| s.pages.len()); turn(h, if i + 1 < n { i + 1 } else { i.saturating_sub(1) }, 1); }
            let p = get(h, |s| { if s.cur > i { s.cur -= 1; } Some(s.pages.remove(i)) });
            let tabs = get(h, |s| s.tabs);
            if tabs != 0 { msg::send(tabs, 0x1308, i, 0); }
            if let Some(p) = p { if p.h != 0 { super::super::destroy(p.h, true); } p.tell(1, 0); }
            give(0)
        }
        _ => 0,
    }
}
fn page_at(h: usize, p: usize) -> Option<usize> { get(h, |s| s.pages.iter().position(|x| x.own.at() == p)) }
fn loose(p: usize) -> Option<Page> { let mut l = LOOSE.lock(); l.iter().position(|x| x.0 == p).map(|i| l.remove(i).1) }
unsafe fn tab(tabs: usize, i: usize, t: &str) { let t = convert::w0(t); let v: [u64; 5] = [1, 0, t.as_ptr() as u64, 0, 0]; msg::send(tabs, 0x133e, i, v.as_ptr() as isize); }

/// PROPSHEETHEADER: owner 0, module 1, icon 2, title 3, how many 4, which first 5, the pages 6, a function that hears about it 7.
unsafe fn whole(p: usize, two: bool) -> isize {
    let flags = *((p + 4) as *const u32);
    let q = |n: usize| word(p + at(n));
    let (parent, inst, n) = (q(0), q(1), *((p + at(4)) as *const u32) as usize);
    let mut pages = Vec::new();
    let mut list = q(6);
    for _ in 0..n.min(100) { let g = if flags & 8 != 0 { let g = Page::new(list, two); list += *(list as *const u32) as usize; g } else { let g = loose(word(list)); list += long(); g }; match g { Some(g) => pages.push(g), None => { set_error(err::PARAMETER); return -1 } } }
    if pages.is_empty() { set_error(err::PARAMETER); return -1 }
    let wizard = flags & (0x20 | 0x2000 | 0x4000 | 0x40_0000) != 0;
    let modal = flags & 0x400 == 0;
    // As big as the biggest page needs.
    let (mut pw, mut ph, mut unnamed) = (0, 0, Vec::new());
    for g in &pages {
        let Some(t) = g.dialog(two) else { set_error(1814); return -1 };
        let u = units(&gdi::font(match &t.font { Some((size, weight, italic, name)) => gdi::make_font(Asked { height: -((if *size == 0x7fff || *size <= 0 { 9 } else { *size }) * look::dpi() + 36).div_euclid(72), weight: *weight, italic: *italic, charset: 1, name: name.clone(), ..Asked::default() }), None => gdi::GUI_FONT }));
        (pw, ph) = (pw.max(across(t.all.w, u)), ph.max(down(t.all.h, u)));
        unnamed.push(if let Named::Text(t) = &t.all.text { t.clone() } else { String::new() });
    }
    for (g, t) in pages.iter_mut().zip(unnamed) { if g.flags & 8 == 0 { g.title = t; } }
    let caption = text(inst, q(3), two);
    let caption = if flags & 1 != 0 { format!("{caption} Properties") } else { caption };
    let first = if flags & 0x40 != 0 { let t = if two { wide(q(5) as _) } else { narrow(q(5) as _) }; pages.iter().position(|g| g.title == t).unwrap_or(0) } else { q(5) as u32 as usize }.min(pages.len() - 1);
    let help = flags & 0x200 != 0 || pages.iter().any(|g| g.flags & 0x20 != 0);
    let hear = |h: usize, what: u32, with: usize| { let f = q(7); if flags & 0x100 != 0 && f != 0 { let f: extern "win64" fn(usize, u32, isize) -> i32 = std::mem::transmute(back(f)); f(h, what, with as isize); } };

    let owner = if parent == 0 || parent == super::super::DESKTOP { 0 } else { super::super::top_of(parent) };
    let on = modal && owner != 0 && w(owner, |w| w.style & WS_DISABLED == 0).unwrap_or(false);
    if on { input::ReleaseCapture(); input::EnableWindow(owner, 0); }
    let b = |id: u32, t: &str, style: u32| Part { help: 0, ex: 0, style: WS_VISIBLE | WS_TABSTOP | style, x: 0, y: 0, w: 50, h: 14, id, class: Named::Text("Button".into()), text: Named::Text(t.into()), more: Vec::new() };
    let mut parts = Vec::new();
    if wizard {
        parts.push(Part { style: WS_VISIBLE | 0x10, class: Named::Text("Static".into()), ..b(LINE, "", 0) });
        parts.extend([b(BACK, "< &Back", WS_GROUP), b(NEXT, "&Next >", 1), b(FINISH, "Finish", 1), b(2, "Cancel", WS_GROUP)]);
    } else {
        parts.push(Part { style: WS_VISIBLE | WS_TABSTOP | WS_GROUP, class: Named::Text("SysTabControl32".into()), ..b(TABS, "", 0) });
        parts.extend([b(1, "OK", 1 | WS_GROUP), b(2, "Cancel", 0)]);
        if flags & 0x80 == 0 { parts.push(b(APPLY, "&Apply", WS_DISABLED)); }
    }
    if help { parts.push(b(HELP, "Help", 0)); }
    let t = Template { all: Part { help: 0, ex: WS_EX_CONTROLPARENT, style: WS_POPUP | WS_CAPTION | WS_SYSMENU | 0x40, x: 0, y: 0, w: 200, h: 100, id: 0, class: Named::None, text: Named::Text(caption), more: Vec::new() }, menu: Named::None, font: Some((8, 400, false, "MS Shell Dlg".into())), parts };
    let h = make(inst, t, owner, sheet as *const () as usize, 0, true);
    if h == 0 { if on { input::EnableWindow(owner, 1); } return -1 }

    // ---- where everything is
    let s = look::scaled;
    let tabs = button(h, TABS);
    let (gap, bw, bh) = (s(8), s(80), s(28));
    let mut r = Rect::new(0, 0, pw, ph);
    if tabs != 0 {
        for (i, g) in pages.iter().enumerate() { tab(tabs, i, &g.title); }
        msg::send(tabs, 0x1328, 1, &mut r as *mut Rect as isize);
        r = r.moved(gap - r.l, gap - r.t);
    }
    let ids: Vec<u32> = if wizard { vec![BACK, NEXT, 2, HELP] } else { vec![1, 2, APPLY, HELP] }.into_iter().filter(|i| button(h, *i) != 0).collect();
    let need = ids.len() as i32 * (bw + gap) + gap;
    let cw = (r.r + if tabs != 0 { gap } else { 0 }).max(need);
    if tabs != 0 { r.r = r.r.max(cw - gap); super::super::place(tabs, 0, r.l, r.t, r.w(), r.h(), SWP_NOZORDER | SWP_NOACTIVATE); msg::send(tabs, 0x1328, 0, &mut r as *mut Rect as isize); } else { r.r = cw; }
    let y = if tabs != 0 { super::super::rect_of(tabs).b - super::super::origin(h).y + gap } else { ph + s(10) };
    let line = button(h, LINE);
    if line != 0 { super::super::place(line, 0, 0, ph, cw, 2, SWP_NOZORDER | SWP_NOACTIVATE); }
    let mut x = cw - need + gap;
    for i in ids { let k = button(h, i); super::super::place(k, 0, x, y, bw, bh, SWP_NOZORDER | SWP_NOACTIVATE); if i == NEXT { super::super::place(button(h, FINISH), 0, x, y, bw, bh, SWP_NOZORDER | SWP_NOACTIVATE); } x += bw + if i == BACK { s(2) } else { gap }; }
    let f = super::super::frame(w(h, |w| w.style).unwrap_or(0), 0, false);
    let (fw, fh) = (cw + f.l + f.r, y + bh + gap + f.t + f.b);
    let o = if owner != 0 { super::super::rect_of(owner) } else { look::work() };
    super::super::place(h, 0, o.l + (o.w() - fw) / 2, (o.t + (o.h() - fh) / 2).max(0), fw, fh, SWP_NOZORDER | SWP_NOACTIVATE);
    let count = pages.len();
    SHEETS.put(h, Sheet { pages, cur: first, two, wizard, tabs, place: r, result: 0, over: false, modal });
    if flags & 6 != 0 { let i = if flags & 2 != 0 { q(2) } else { res::LoadIconW(inst, q(2) as _) }; if i != 0 { msg::send(h, 0x80, 0, i as isize); } }
    hear(h, 1, 0);
    if wizard { buttons(h, if first + 1 < count { 2 } else { 4 } | (first > 0) as u32); }
    let ok = turn(h, first, 1);
    if !ok && exists(h) { EndDialog(h, -1); }
    let r = if !modal { if ok { super::super::show(h, 5); return h as isize } else { -1 } } else { if ok { super::super::show(h, 5); } wait_for(h, owner, on) };
    if !modal && exists(h) { super::super::destroy(h, true); }
    r
}
/// The window is gone: what its pages keep goes too.
pub unsafe fn gone(h: usize) { if let Some(s) = SHEETS.take(h) { for p in s.pages { p.tell(1, 0); } } }

win! {
    fn PropertySheetW(p: usize) -> isize { whole(p, true) }
    fn PropertySheetA(p: usize) -> isize { whole(p, false) }
    fn CreatePropertySheetPageW(p: usize) -> usize { let Some(g) = Page::new(p, true) else { return 0 }; let a = g.own.at(); LOOSE.lock().push((a, g)); a }
    fn CreatePropertySheetPageA(p: usize) -> usize { let Some(g) = Page::new(p, false) else { return 0 }; let a = g.own.at(); LOOSE.lock().push((a, g)); a }
    fn DestroyPropertySheetPage(p: usize) -> i32 { match loose(p) { Some(g) => { g.tell(1, 0); 1 } None => 0 } }
}
