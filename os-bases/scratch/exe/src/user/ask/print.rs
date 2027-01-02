//! Picking a printer and what's printed (PrintDlg), and the paper and its edges (PageSetupDlg). What's printed on is in gdi/paper.rs.

use super::*;
use crate::{facts::ui::*, gdi::paper::{self, Setup, PAPERS}};

/// What's asked: everything about printing, only the printer and its paper, or the paper and its edges.
#[derive(Clone, Copy, PartialEq)]
enum What { Print, Printer, Edges }
/// `pages`: 0 all, 1 what's marked, 2 from and to, 3 this page. `edges`: left, top, right, bottom in hundredths of a millimeter, and the least they can be.
#[derive(Clone)]
struct Wish { set: Setup, pages: u32, from: u32, to: u32, least: u32, most: u32, no: u32, edges: [i32; 4], narrow: [i32; 4], inches: bool }
struct Open { what: What, wish: Wish, hook: Hook, owner: usize, p: usize, busy: bool }
static OPEN: Kept<Open> = Kept::new();

const PRINTER: usize = 0x470; const PAPER: usize = 0x471; const UP: usize = 0x420; const SIDEWAYS: usize = 0x421; const ALL_PAGES: usize = 0x430; const MARKED: usize = 0x431; const SOME: usize = 0x432; const THIS: usize = 0x433;
const FROM: usize = 0x480; const TO: usize = 0x481; const COPIES: usize = 0x482; const MORE: usize = 0x483; const COLLATE: usize = 0x410; const COLOR: usize = 0x411; const BOTH: usize = 0x472; const EDGE: usize = 0x490; const SHEET: usize = 0x438; const HELP: usize = 9;

unsafe fn list(h: usize, id: usize, all: &[String], on: usize, r: Rect) -> usize {
    // (as high as it drops)
    let c = kid(h, "ComboBox", "", WS_TABSTOP | WS_GROUP | WS_VSCROLL | 3, Rect::new(r.l, r.t, r.r, r.b + look::scaled(200)), id);
    for t in all { let t = convert::w0(t); msg::send(c, 0x143, 0, t.as_ptr() as isize); }
    msg::send(c, 0x14e, on, 0);
    c
}
unsafe fn row(h: usize, id: usize) -> usize { msg::send(GetDlgItem(h, id as i32), 0x147, 0, 0).max(0) as usize }
/// Hundredths of a millimeter as people here write them: in inches, or in millimeters.
pub fn edge_said(v: i32, inches: bool) -> String { let t = format!("{:.2}", if inches { v as f64 / 2540.0 } else { v as f64 / 100.0 }); t.trim_end_matches('0').trim_end_matches('.').to_string() }
pub fn edge_read(t: &str, inches: bool) -> Option<i32> { let v: f64 = t.trim().trim_end_matches(['"', 'm', ' ']).replace(',', ".").parse().ok()?; (0.0..1000.0).contains(&v).then(|| (v * if inches { 2540.0 } else { 100.0 }).round() as i32) }

/// The paper as it lies, with lines where its text goes.
unsafe fn sheet(k: usize, m: u32, _a: usize, _b: isize) -> Option<isize> {
    if m != WM_PAINT { return None }
    let h = parent_of(k);
    let (set, edges, what) = OPEN.with(h, |o| (o.wish.set.clone(), o.wish.edges, o.what))?;
    drawn(k, |_, s, r| {
        let l = look::look();
        let (pw, ph) = set.size();
        let scale = ((r.w() - look::scaled(8)) as f64 / pw as f64).min((r.h() - look::scaled(8)) as f64 / ph as f64);
        let (w, e) = ((pw as f64 * scale) as i32, (ph as f64 * scale) as i32);
        let q = Rect::new((r.w() - w) / 2, (r.h() - e) / 2, (r.w() + w) / 2, (r.h() + e) / 2);
        s.round(q, look::fine(3.0), Some(0xffffff), Some((l.line, look::fine(1.0))));
        let z = |v: i32| ((v as f64 / 10.0) * scale) as i32;
        let e = if what == What::Edges { edges } else { [1900; 4] };
        let t = Rect::new(q.l + z(e[0]), q.t + z(e[1]), q.r - z(e[2]), q.b - z(e[3]));
        let step = look::scaled(5);
        let mut y = t.t;
        let mut i = 0;
        while y + look::scaled(2) <= t.b { s.solid(Rect::new(t.l, y, t.l + (t.w() * if i % 6 == 5 { 6 } else { 10 } / 10).max(0), y + look::scaled(2)), if set.color && i % 6 == 0 { l.accent } else { 0xb8b8bc }); y += step; i += 1; }
    });
    Some(0)
}
unsafe fn look_again(h: usize) { let k = GetDlgItem(h, SHEET as i32); if k != 0 { paint::again(k); } }
/// What's there now. None, and it's said why, when something in it can't be.
unsafe fn now(h: usize) -> Option<Wish> {
    let (mut x, what) = OPEN.with(h, |o| (o.wish.clone(), o.what))?;
    let wrong = |id: usize, t: &str| unsafe { say(h, t, "Print", 0x30); pick_up(h, GetDlgItem(h, id as i32)); };
    let said = |id: usize| unsafe { paint::said(GetDlgItem(h, id as i32)) };
    if what != What::Edges { x.set.printer = paper::printers().get(row(h, PRINTER)).cloned().unwrap_or(x.set.printer); }
    x.set.paper = PAPERS[row(h, PAPER).min(PAPERS.len() - 1)].0;
    x.set.wide = pressed(h, SIDEWAYS);
    match what {
        What::Print => {
            x.set.color = pressed(h, COLOR);
            x.set.collate = pressed(h, COLLATE);
            x.set.twice = 1 + pressed(h, BOTH) as u16;
            let Some(n) = said(COPIES).trim().parse::<u16>().ok().filter(|n| (1..=999).contains(n)) else { wrong(COPIES, "Type how many copies: a number from 1 to 999."); return None };
            x.set.copies = n;
            x.pages = if pressed(h, MARKED) { 1 } else if pressed(h, SOME) { 2 } else if pressed(h, THIS) { 3 } else { 0 };
            if x.pages == 2 {
                let n = |id| said(id).trim().parse::<u32>().ok().filter(|n| *n >= x.least.max(1) && (x.most == 0 || *n <= x.most.max(x.least)));
                let (Some(a), Some(b)) = (n(FROM), n(TO)) else { let t = if x.most > 0 && x.most < 0xffff { format!("Type pages between {} and {}.", x.least.max(1), x.most) } else { "Type which pages: the first and the last one.".into() }; wrong(if n(FROM).is_none() { FROM } else { TO }, &t); return None };
                (x.from, x.to) = (a.min(b), a.max(b));
            }
        }
        What::Edges => {
            for i in 0..4 {
                let Some(v) = edge_read(&said(EDGE + i), x.inches) else { wrong(EDGE + i, "Type how wide the edge is, as a number."); return None };
                if v < x.narrow[i] { wrong(EDGE + i, &format!("The printer can't print closer to the edge than {}{}.", edge_said(x.narrow[i], x.inches), if x.inches { " inches" } else { " mm" })); return None }
                x.edges[i] = v;
            }
            let (pw, ph) = x.set.size();
            if x.edges[0] + x.edges[2] >= pw * 10 || x.edges[1] + x.edges[3] >= ph * 10 { wrong(EDGE, "These edges leave no room on the paper."); return None }
        }
        What::Printer => {}
    }
    Some(x)
}

unsafe extern "win64" fn window_proc(h: usize, m: u32, a: usize, b: isize) -> isize {
    let Some((hook, busy, owner, p)) = OPEN.with(h, |o| (o.hook, o.busy, o.owner, o.p)) else { return 0 };
    if hook.says(h, m, a, b) { return 1 }
    if m != WM_COMMAND || busy { return 0 }
    let set = |h: usize, f: &dyn Fn(&mut Wish)| { OPEN.with(h, |o| f(&mut o.wish)); };
    match (a & 0xffff, a >> 16) {
        (1, 0) => if let Some(x) = now(h) { OPEN.with(h, |o| o.wish = x); EndDialog(h, 1); },
        (2, 0) => { EndDialog(h, 0); }
        (HELP, 0) => help(h, owner, p),
        (PAPER, 1) => { let n = PAPERS[row(h, PAPER).min(PAPERS.len() - 1)].0; set(h, &|x| x.set.paper = n); look_again(h); }
        // (the PDF has every page once)
        (PRINTER, 1) => { let pdf = paper::printers().get(row(h, PRINTER)).is_some_and(|n| n == paper::PDF); for id in [COPIES, MORE, COLLATE, BOTH] { let k = GetDlgItem(h, id as i32); if k != 0 { input::EnableWindow(k, !pdf as i32); } } if pdf && GetDlgItem(h, COPIES as i32) != 0 { paint::say(GetDlgItem(h, COPIES as i32), "1"); press(h, BOTH, false); } }
        (UP | SIDEWAYS, 0) => { let on = pressed(h, SIDEWAYS); set(h, &|x| x.set.wide = on); look_again(h); }
        (COLOR, 0) => { let on = pressed(h, COLOR); set(h, &|x| x.set.color = on); look_again(h); }
        // (numbers typed there mean that only those pages are wanted)
        (FROM | TO, 0x300) => if us(|u| u.focus) == b as usize { for id in [ALL_PAGES, MARKED, SOME, THIS] { press(h, id, id == SOME); } },
        (id, 0x300) if (EDGE..EDGE + 4).contains(&id) => { if let Some(v) = edge_read(&paint::said(b as usize), OPEN.with(h, |o| o.wish.inches).unwrap_or(true)) { set(h, &|x| x.edges[id - EDGE] = v); look_again(h); } }
        _ => return 0,
    }
    1
}

/// Asks. None: it was cancelled.
unsafe fn ask(owner: usize, what: What, wish: Wish, hook: Hook, p: usize, with_help: bool) -> Option<Wish> {
    let s = look::scaled;
    let r = |x: i32, y: i32, w: i32, h: i32| Rect::new(s(x), s(y), s(x) + s(w), s(y) + s(h));
    let size = (s(560), s(match what { What::Print => 400, What::Printer => 260, What::Edges => 340 }));
    let q = window(owner, match what { What::Print => "Print", What::Printer => "Printer", What::Edges => "Page setup" }, size, window_proc, 1, 0)?;
    let h = q.h;
    OPEN.put(h, Open { what, wish: wish.clone(), hook, owner, p, busy: true });
    let names = paper::printers();
    let mut first = 0;
    let mut y = 20;
    if what != What::Edges {
        label(h, "P&rinter", r(20, y + 4, 90, 20));
        first = list(h, PRINTER, &names, names.iter().position(|n| *n == wish.set.printer).unwrap_or(0), r(112, y, 268, 28));
        y += 40;
    }
    label(h, "Paper si&ze", r(20, y + 4, 90, 20));
    let papers: Vec<String> = PAPERS.iter().map(|p| format!("{}  ({} × {})", p.1, edge_said(p.2 * 10, wish.inches), edge_said(p.3 * 10, wish.inches))).collect();
    let k = list(h, PAPER, &papers, PAPERS.iter().position(|p| p.0 == wish.set.paper).unwrap_or(0), r(112, y, 268, 28));
    if first == 0 { first = k; }
    y += 40;
    kid(h, "Button", "&Upright", 9 | WS_GROUP | WS_TABSTOP, r(112, y, 120, 24), UP);
    kid(h, "Button", "Side&ways", 9, r(240, y, 140, 24), SIDEWAYS);
    press(h, if wish.set.wide { SIDEWAYS } else { UP }, true);
    y += 38;
    piece(h, sheet, 0, r(400, 20, 140, 160), SHEET);
    match what {
        What::Print => {
            label(h, "Pages", r(20, y + 2, 90, 20));
            kid(h, "Button", "&All", 9 | WS_GROUP | WS_TABSTOP, r(112, y, 100, 24), ALL_PAGES);
            let marked = kid(h, "Button", "What's &marked", 9, r(112, y + 28, 150, 24), MARKED);
            let this = kid(h, "Button", "&This page", 9, r(270, y + 28, 110, 24), THIS);
            let some = kid(h, "Button", "Pa&ges", 9, r(112, y + 56, 76, 24), SOME);
            let from = kid(h, "Edit", &if wish.from > 0 { wish.from.to_string() } else { String::new() }, WS_TABSTOP | WS_GROUP | WS_BORDER | 0x2080, r(190, y + 55, 64, 26), FROM);
            label(h, "to", r(264, y + 60, 20, 20));
            let to = kid(h, "Edit", &if wish.to > 0 { wish.to.to_string() } else { String::new() }, WS_TABSTOP | WS_BORDER | 0x2080, r(290, y + 55, 64, 26), TO);
            for (off, all) in [(wish.no & PD_NOSELECTION != 0, vec![marked]), (wish.no & PD_NOCURRENTPAGE != 0, vec![this]), (wish.no & PD_NOPAGENUMS != 0, vec![some, from, to])] { if off { for k in all { input::EnableWindow(k, 0); } } }
            press(h, [ALL_PAGES, MARKED, SOME, THIS][wish.pages as usize & 3], true);
            y += 94;
            label(h, "&Copies", r(20, y + 4, 90, 20));
            let c = kid(h, "Edit", "", WS_TABSTOP | WS_GROUP | WS_BORDER | 0x2080, r(112, y, 100, 26), COPIES);
            // (4: at its end, 2: its number is there, 0x20: the arrow keys)
            let u = kid(h, "msctls_updown32", "", 0x26, Rect::default(), MORE);
            msg::send(u, UDM_SETBUDDY, c, 0);
            msg::send(u, UDM_SETRANGE32, 1, 999);
            msg::send(u, UDM_SETPOS32, 0, wish.set.copies.max(1) as isize);
            kid(h, "Button", "C&ollate", 3 | WS_TABSTOP, r(226, y + 1, 100, 24), COLLATE);
            y += 36;
            kid(h, "Button", "In co&lor", 3 | WS_TABSTOP, r(112, y, 100, 24), COLOR);
            kid(h, "Button", "On &both sides", 3 | WS_TABSTOP, r(226, y, 150, 24), BOTH);
            for (id, on) in [(COLLATE, wish.set.collate), (COLOR, wish.set.color), (BOTH, wish.set.twice > 1)] { press(h, id, on); }
        }
        What::Edges => {
            label(h, if wish.inches { "Edges, in inches" } else { "Edges, in millimeters" }, r(20, y + 2, 240, 20));
            for (i, t) in ["&Left", "To&p", "&Right", "&Bottom"].iter().enumerate() {
                let (x, y) = (20 + (i as i32 % 2) * 190, y + 28 + i as i32 / 2 * 36);
                label(h, t, r(x, y + 4, 60, 20));
                let e = kid(h, "Edit", &edge_said(wish.edges[i], wish.inches), WS_TABSTOP | WS_GROUP | WS_BORDER | 0x80, r(x + 92, y, 78, 26), EDGE + i);
                if wish.no & PSD_DISABLEMARGINS != 0 { input::EnableWindow(e, 0); }
            }
            if wish.no & PSD_DISABLEPAPER != 0 { input::EnableWindow(GetDlgItem(h, PAPER as i32), 0); }
            if wish.no & PSD_DISABLEORIENTATION != 0 { for id in [UP, SIDEWAYS] { input::EnableWindow(GetDlgItem(h, id as i32), 0); } }
        }
        What::Printer => {}
    }
    let mut all = vec![(if what == What::Print { "&Print" } else { "OK" }, 1), ("Cancel", 2)];
    if with_help { all.push(("&Help", HELP)); }
    buttons(h, size, &all, 1);
    OPEN.with(h, |o| o.busy = false);
    window_proc(h, WM_COMMAND, PRINTER | 1 << 16, 0);
    hook.says(h, WM_INITDIALOG, first, p as isize);
    let ok = q.answer(first) == 1;
    OPEN.take(h).filter(|_| ok).map(|o| o.wish)
}
fn plain(set: Setup) -> Wish { Wish { set, pages: 0, from: 0, to: 0, least: 0, most: 0, no: 0, edges: [2540; 4], narrow: [0; 4], inches: true } }
/// Only the paper and the printer, for DocumentProperties.
pub unsafe fn paper(owner: usize, set: &Setup) -> Option<Setup> { ask(owner, What::Printer, plain(set.clone()), Hook::default(), 0, false).map(|w| w.set) }

/// DEVMODE and DEVNAMES, kept as pieces of the heap: read, and written anew (the ones the program had are let go).
unsafe fn given(mode: usize, names: usize, two: bool) -> Setup {
    let mut s = Setup::usual(None);
    if names != 0 {
        let at = *((names + 2) as *const u16) as usize;
        let t = if two { wide((names + at * 2) as _) } else { narrow((names + at) as _) };
        if paper::printers().contains(&t) { s.printer = t; }
    }
    s.read(mode, two);
    s
}
unsafe fn kept(s: &Setup, two: bool) -> (usize, usize) {
    let text = ["winspool", &s.printer, paper::port(&s.printer)];
    let z = if two { 2 } else { 1 };
    let (mut at, mut heads, mut v) = (8 / z, Vec::new(), Vec::new());
    for t in text { heads.push(at as u16); if two { let t = convert::w0(t); at += t.len(); v.extend(t.into_iter().flat_map(u16::to_le_bytes)); } else { at += t.len() + 1; v.extend(convert::with_end(t.as_bytes().to_vec())); } }
    heads.push((s.printer == paper::usual()) as u16);
    let all: Vec<u8> = heads.into_iter().flat_map(u16::to_le_bytes).chain(v).collect();
    (paper::kept(&s.bytes(two)), paper::kept(&all))
}
unsafe fn answer_with(p: &Theirs, s: &Setup, two: bool) {
    for part in ["hDevMode", "hDevNames"] { let h = p.long(part); if h != 0 { crate::k32::GlobalFree(h); } }
    let (a, b) = kept(s, two);
    p.set_long("hDevMode", a);
    p.set_long("hDevNames", b);
}
/// Who counts the copies: the printer when the program says so, or else the program, that prints each of them.
fn copies(s: &mut Setup, f: u32) -> u16 { if f & PD_USEDEVMODECOPIESANDCOLLATE != 0 { 1 } else { std::mem::replace(&mut s.copies, 1) } }

unsafe fn print(at: usize, two: bool) -> i32 {
    if at == 0 { return crate::shell::failed(CDERR_INITIALIZATION) }
    let p = Theirs::new(at, "PRINTDLGW");
    if p.four("lStructSize") as usize != p.size() { return crate::shell::failed(CDERR_STRUCTSIZE) }
    let f = p.four("Flags");
    if f & PD_RETURNDEFAULT != 0 {
        if p.long("hDevMode") != 0 || p.long("hDevNames") != 0 { return crate::shell::failed(PDERR_RETDEFFAILURE) }
        crate::shell::failed(0);
        let s = Setup::usual(None);
        answer_with(&p, &s, two);
        if f & (PD_RETURNDC | PD_RETURNIC) != 0 { p.set_long("hDC", paper::open(s, f & PD_RETURNDC == 0)); }
        return 1
    }
    crate::shell::failed(0);
    let setup = f & PD_PRINTSETUP != 0;
    let mut s = given(p.long("hDevMode"), p.long("hDevNames"), two);
    if f & PD_USEDEVMODECOPIESANDCOLLATE == 0 || p.long("hDevMode") == 0 { (s.copies, s.collate) = (p.two("nCopies").max(1), f & PD_COLLATE != 0 || p.long("hDevMode") == 0); }
    let wish = Wish { pages: if f & PD_PAGENUMS != 0 { 2 } else { f & PD_SELECTION }, from: p.two("nFromPage") as u32, to: p.two("nToPage") as u32, least: p.two("nMinPage") as u32, most: p.two("nMaxPage") as u32, no: f & (PD_NOSELECTION | PD_NOPAGENUMS) | PD_NOCURRENTPAGE, ..plain(s) };
    let hook = Hook::new(f & if setup { PD_ENABLESETUPHOOK } else { PD_ENABLEPRINTHOOK } != 0, p.long(if setup { "lpfnSetupHook" } else { "lpfnPrintHook" }), two);
    let wish = Wish { from: if wish.from == 0xffff { 0 } else { wish.from }, to: if wish.to == 0xffff { 0 } else { wish.to }, ..wish };
    let Some(mut x) = ask(p.long("hwndOwner"), if setup { What::Printer } else { What::Print }, wish, hook, at, f & PD_SHOWHELP != 0) else { return 0 };
    let collate = x.set.collate;
    let n = copies(&mut x.set, f);
    answer_with(&p, &x.set, two);
    p.set_two("nCopies", n);
    if x.pages == 2 { p.set_two("nFromPage", x.from as u16); p.set_two("nToPage", x.to as u16); }
    p.set_four("Flags", f & !(PD_PAGENUMS | PD_SELECTION | PD_COLLATE | PD_PRINTTOFILE) | [0, PD_SELECTION, PD_PAGENUMS, 0][x.pages as usize & 3] | if collate && f & PD_USEDEVMODECOPIESANDCOLLATE == 0 { PD_COLLATE } else { 0 });
    if f & (PD_RETURNDC | PD_RETURNIC) != 0 { p.set_long("hDC", paper::open(x.set, f & PD_RETURNDC == 0)); }
    1
}
unsafe fn print_ex(at: usize, two: bool) -> i32 {
    let p = Theirs::new(at, "PRINTDLGEXW");
    if at == 0 || p.four("lStructSize") as usize != p.size() || !exists(p.long("hwndOwner")) { return 0x8007_0057u32 as i32 }
    let f = p.four("Flags");
    if f & PD_RETURNDEFAULT != 0 {
        if p.long("hDevMode") != 0 || p.long("hDevNames") != 0 { return 0x8007_0057u32 as i32 }
        let s = Setup::usual(None);
        answer_with(&p, &s, two);
        if f & (PD_RETURNDC | PD_RETURNIC) != 0 { p.set_long("hDC", paper::open(s, f & PD_RETURNDC == 0)); }
        return 0
    }
    let mut s = given(p.long("hDevMode"), p.long("hDevNames"), two);
    if f & PD_USEDEVMODECOPIESANDCOLLATE == 0 || p.long("hDevMode") == 0 { (s.copies, s.collate) = (p.four("nCopies").clamp(1, 999) as u16, f & PD_COLLATE != 0 || p.long("hDevMode") == 0); }
    // (PRINTPAGERANGE: from and to)
    let ranges = p.long("lpPageRanges") as *mut [u32; 2];
    let first = if p.four("nPageRanges") > 0 && !ranges.is_null() { ranges.read_unaligned() } else { [0; 2] };
    let wish = Wish { pages: if f & PD_PAGENUMS != 0 { 2 } else if f & PD_CURRENTPAGE != 0 { 3 } else { f & PD_SELECTION }, from: first[0], to: first[1], least: p.four("nMinPage"), most: p.four("nMaxPage"), no: f & (PD_NOSELECTION | PD_NOPAGENUMS | PD_NOCURRENTPAGE), ..plain(s) };
    let Some(mut x) = ask(p.long("hwndOwner"), What::Print, wish, Hook::default(), at, false) else { p.set_four("dwResultAction", PD_RESULT_CANCEL); return 0 };
    let collate = x.set.collate;
    let n = copies(&mut x.set, f);
    answer_with(&p, &x.set, two);
    p.set_four("nCopies", n as u32);
    if x.pages == 2 && !ranges.is_null() && p.four("nMaxPageRanges") > 0 { ranges.write_unaligned([x.from, x.to]); p.set_four("nPageRanges", 1); }
    p.set_four("Flags", f & !(PD_PAGENUMS | PD_SELECTION | PD_CURRENTPAGE | PD_COLLATE | PD_PRINTTOFILE) | [0, PD_SELECTION, PD_PAGENUMS, PD_CURRENTPAGE][x.pages as usize & 3] | if collate && f & PD_USEDEVMODECOPIESANDCOLLATE == 0 { PD_COLLATE } else { 0 });
    if f & (PD_RETURNDC | PD_RETURNIC) != 0 { p.set_long("hDC", paper::open(x.set, f & PD_RETURNDC == 0)); }
    p.set_four("dwResultAction", PD_RESULT_PRINT);
    0
}
unsafe fn page_setup(at: usize, two: bool) -> i32 {
    if at == 0 { return crate::shell::failed(CDERR_INITIALIZATION) }
    let p = Theirs::new(at, "PAGESETUPDLGW");
    if p.four("lStructSize") as usize != p.size() { return crate::shell::failed(CDERR_STRUCTSIZE) }
    crate::shell::failed(0);
    let f = p.four("Flags");
    let inches = f & PSD_INHUNDREDTHSOFMILLIMETERS == 0;
    // (its numbers are thousandths of an inch, or hundredths of a millimeter like ours)
    let (ours, its) = (|v: i32| if inches { (v as f64 * 2.54).round() as i32 } else { v }, |v: i32| if inches { (v as f64 / 2.54).round() as i32 } else { v });
    let four = |part: &str| { let a = (at + place("PAGESETUPDLGW", part)) as *const i32; [0, 1, 2, 3].map(|i| ours(a.add(i).read_unaligned())) };
    let s = given(p.long("hDevMode"), p.long("hDevNames"), two);
    let narrow = if f & PSD_MINMARGINS != 0 { four("rtMinMargin") } else { [0; 4] };
    let edges = if f & PSD_MARGINS != 0 { four("rtMargin") } else { [2540; 4] };
    let give = |s: &Setup, e: [i32; 4]| {
        answer_with(&p, s, two);
        let z = s.size();
        let a = (at + place("PAGESETUPDLGW", "ptPaperSize")) as *mut i32;
        for (i, v) in [z.0, z.1].into_iter().enumerate() { a.add(i).write_unaligned(its(v * 10)); }
        let a = (at + place("PAGESETUPDLGW", "rtMargin")) as *mut i32;
        for (i, v) in e.into_iter().enumerate() { a.add(i).write_unaligned(its(v)); }
        p.set_four("Flags", f | if inches { PSD_INTHOUSANDTHSOFINCHES } else { 0 });
        1
    };
    if f & PSD_RETURNDEFAULT != 0 { return if p.long("hDevMode") != 0 || p.long("hDevNames") != 0 { crate::shell::failed(PDERR_RETDEFFAILURE) } else { give(&s, edges) } }
    let wish = Wish { edges, narrow, inches, no: f, ..plain(s) };
    match ask(p.long("hwndOwner"), What::Edges, wish, Hook::new(f & PSD_ENABLEPAGESETUPHOOK != 0, p.long("lpfnPageSetupHook"), two), at, f & PSD_SHOWHELP != 0) { Some(x) => give(&x.set, x.edges), None => 0 }
}

win! {
    fn PrintDlgW(p: usize) -> i32 { print(p, true) }
    fn PrintDlgA(p: usize) -> i32 { print(p, false) }
    fn PrintDlgExW(p: usize) -> i32 { print_ex(p, true) }
    fn PrintDlgExA(p: usize) -> i32 { print_ex(p, false) }
    fn PageSetupDlgW(p: usize) -> i32 { page_setup(p, true) }
    fn PageSetupDlgA(p: usize) -> i32 { page_setup(p, false) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edges_are_written_and_read() {
        assert_eq!((edge_said(2540, true), edge_said(1270, true), edge_said(635, false), edge_said(0, true)), ("1".into(), "0.5".into(), "6.35".into(), "0".into()));
        assert_eq!((edge_read("1", true), edge_read("0,5\"", true), edge_read("25 mm", false), edge_read("x", true), edge_read("-1", true)), (Some(2540), Some(1270), Some(2500), None, None));
    }

    #[test]
    fn names_of_a_printer_go_into_the_heap_and_back() {
        for two in [true, false] {
            let s = Setup { paper: 9, ..Setup::usual(Some(paper::PDF.into())) };
            unsafe { let (a, b) = kept(&s, two); assert_eq!(given(a, b, two), s); }
        }
    }
}
