//! Printers, and paper to draw on. A page is drawn like a picture, 300 dots to an inch, and all of them become one PDF: that goes to the printer (CUPS, by
//! its own `lp`), or is kept, when the printer that's picked is "Save as PDF". Letters in it are dots, so they can't be searched or copied.

use std::{collections::HashMap, io::Write, path::{Path, PathBuf}, process::{Command, Stdio}, sync::{Arc, Mutex}};

use super::{draw::Bits, make_font, text::Asked, Dc};
use crate::{com::{long, place, word}, k32, path, user::{convert, kit::text_at}, win::*};

pub const PDF: &str = "Save as PDF";
/// Sizes of paper: Windows' number, its name, how wide and high in tenths of a millimeter.
pub const PAPERS: [(u16, &str, i32, i32); 8] = [(1, "Letter", 2159, 2794), (5, "Legal", 2159, 3556), (3, "Tabloid", 2794, 4318), (7, "Executive", 1842, 2667), (9, "A4", 2100, 2970), (8, "A3", 2970, 4200), (11, "A5", 1480, 2100), (20, "Envelope #10", 1048, 2413)];
pub const DPI: i32 = 300;

/// What's printed on, and how.
#[derive(Clone, Debug, PartialEq)]
pub struct Setup { pub printer: String, pub paper: u16, pub wide: bool, pub copies: u16, pub color: bool, pub collate: bool, pub twice: u16 }
impl Setup {
    pub fn usual(printer: Option<String>) -> Setup { Setup { printer: printer.unwrap_or_else(usual), paper: 1, wide: false, copies: 1, color: true, collate: true, twice: 1 } }
    /// The paper, in tenths of a millimeter, the way it lies.
    pub fn size(&self) -> (i32, i32) { let p = PAPERS.iter().find(|p| p.0 == self.paper).unwrap_or(&PAPERS[0]); if self.wide { (p.3, p.2) } else { (p.2, p.3) } }
    fn dots(&self) -> (i32, i32) { let (w, h) = self.size(); (w * DPI / 254, h * DPI / 254) }

    /// DEVMODE, without anything of the printer's own behind it.
    pub fn bytes(&self, two: bool) -> Vec<u8> {
        let (name, n) = if two { ("DEVMODEW", 220) } else { ("DEVMODEA", 156) };
        let mut v = vec![0u8; n];
        let mut put = |at: usize, x: u16| v[at..at + 2].copy_from_slice(&x.to_le_bytes());
        if two { for (i, c) in w(&self.printer).into_iter().take(31).enumerate() { put(i * 2, c); } } else { for (i, c) in self.printer.bytes().take(31).enumerate() { v[i] = c; } }
        let mut put = |at: usize, x: u16| v[at..at + 2].copy_from_slice(&x.to_le_bytes());
        for (p, x) in [("dmSpecVersion", 0x401), ("dmDriverVersion", 0x600), ("dmSize", n as u16), ("dmColor", 1 + self.color as u16), ("dmDuplex", self.twice), ("dmYResolution", DPI as u16), ("dmCollate", self.collate as u16)] { put(place(name, p), x); }
        let at = place(name, "Anonymous1");
        for (i, x) in [1 + self.wide as u16, self.paper, 0, 0, 100, self.copies, 15, DPI as u16].into_iter().enumerate() { put(at + i * 2, x); }
        let f = place(name, "dmFields");
        v[f..f + 4].copy_from_slice(&0xbf13u32.to_le_bytes());
        v
    }
    /// What a DEVMODE of the program's says, as far as it says it.
    pub unsafe fn read(&mut self, p: usize, two: bool) {
        if p == 0 { return }
        let name = if two { "DEVMODEW" } else { "DEVMODEA" };
        let get = |at: usize| ((p + at) as *const u16).read_unaligned();
        let (f, at) = (((p + place(name, "dmFields")) as *const u32).read_unaligned(), place(name, "Anonymous1"));
        if f & 1 != 0 { self.wide = get(at) == 2; }
        if f & 2 != 0 && PAPERS.iter().any(|x| x.0 == get(at + 2)) { self.paper = get(at + 2); }
        if f & 0x100 != 0 { self.copies = get(at + 10).clamp(1, 999); }
        if f & 0x800 != 0 { self.color = get(place(name, "dmColor")) != 1; }
        if f & 0x1000 != 0 { self.twice = get(place(name, "dmDuplex")).clamp(1, 3); }
        if f & 0x8000 != 0 { self.collate = get(place(name, "dmCollate")) != 0; }
        let t = if two { wide(p as _) } else { narrow(p as _) };
        if let Some(n) = printers().into_iter().find(|n| *n == t) { self.printer = n; }
    }
}

fn said(name: &str, a: &[&str]) -> Option<String> { let o = Command::new(name).args(a).env("LC_ALL", "C").stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?; Some(String::from_utf8_lossy(&o.stdout).into_owned()) }
/// Every printer there is. (asked again at most every few seconds)
pub fn printers() -> Vec<String> {
    static HAD: Mutex<Option<(std::time::Instant, Vec<String>)>> = Mutex::new(None);
    let mut h = HAD.lock().unwrap();
    if let Some((t, v)) = h.as_ref() { if t.elapsed().as_secs() < 5 { return v.clone() } }
    let mut v: Vec<String> = said("lpstat", &["-e"]).unwrap_or_default().lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect();
    v.push(PDF.into());
    *h = Some((std::time::Instant::now(), v.clone()));
    v
}
/// The one that's used when nobody picks.
pub fn usual() -> String {
    let all = printers();
    let own = said("lpstat", &["-d"]).and_then(|t| t.rsplit_once(": ").map(|t| t.1.trim().to_string())).filter(|n| all.contains(n));
    own.unwrap_or_else(|| all[0].clone())
}
pub fn port(name: &str) -> &'static str { if name == PDF { "PDF:" } else { "CUPS:" } }

// ---- a page to draw on
/// What's being printed on a device context. `pages`: those that are done.
struct Job { set: Setup, title: String, to: Option<PathBuf>, open: bool, pages: Vec<Page>, only_asks: bool }
struct Page { w: i32, h: i32, grey: bool, data: Vec<u8> }
static JOBS: Mutex<Option<HashMap<usize, Job>>> = Mutex::new(None);
fn job<T>(h: usize, f: impl FnOnce(&mut Job) -> T) -> Option<T> { JOBS.lock().unwrap().as_mut()?.get_mut(&h).map(f) }
fn set_page(h: usize, b: Arc<Bits>) { super::with(h, (), |d| d.bits = b); }
fn empty(w: i32, h: i32) -> Arc<Bits> { let b = Bits::screen(w, h); for y in 0..h { b.line(y, 0, w).fill(0xffffff); } Arc::new(b) }

/// A device context for a printer. `only_asks`: one that's only asked how things are there.
pub fn open(set: Setup, only_asks: bool) -> usize {
    let font = make_font(Asked { height: -DPI * 10 / 72, weight: 400, charset: 1, name: "Arial".into(), ..Asked::default() });
    let h = super::g(|g| { g.next += 16; let h = g.next; g.dcs.insert(h, Dc { mem: true, font, bits: Arc::new(Bits::screen(1, 1)), ..Dc::new() }); h });
    JOBS.lock().unwrap().get_or_insert_with(HashMap::new).insert(h, Job { set, title: String::new(), to: None, open: false, pages: Vec::new(), only_asks });
    h
}
pub fn is(h: usize) -> bool { job(h, |_| ()).is_some() }
pub fn gone(h: usize) { if let Some(j) = JOBS.lock().unwrap().as_mut() { j.remove(&h); } }
/// GetDeviceCaps of one.
pub fn caps(h: usize, i: i32) -> Option<i32> {
    let (w, hh, mw, mh, color) = job(h, |j| { let (a, b) = j.set.dots(); let m = j.set.size(); (a, b, m.0 / 10, m.1 / 10, j.set.color) })?;
    Some(match i { 0 => 0x4000, 2 => 2, 4 => mw, 6 => mh, 8 => w, 10 => hh, 12 => if color { 24 } else { 8 }, 14 => 1, 16 | 18 => -1, 20 | 22 => 0, 24 => -1, 28 => 511, 30 | 32 => 255, 34 => 0x7807, 36 => 1, 38 => 0x7e99, 40 | 42 => DPI, 44 => DPI * 1414 / 1000, 88 | 90 => DPI, 110 => w, 111 => hh, 112 | 113 => 0, 114 | 115 => 0, 45 => 3, 120 => 0, _ => 0 })
}

fn pressed(b: &Bits, color: bool) -> Page {
    let grey = !color || (0..b.h).all(|y| b.line(y, 0, b.w).iter().all(|c| c & 255 == c >> 8 & 255 && c & 255 == c >> 16 & 255));
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
    let mut row = Vec::with_capacity(b.w as usize * 3);
    for y in 0..b.h {
        row.clear();
        for c in b.line(y, 0, b.w).iter() { let [r, g, bl] = [c >> 16 & 255, c >> 8 & 255, c & 255]; if grey { row.push(((r * 299 + g * 587 + bl * 114) / 1000) as u8); } else { row.extend([r as u8, g as u8, bl as u8]); } }
        let _ = z.write_all(&row);
    }
    Page { w: b.w, h: b.h, grey, data: z.finish().unwrap_or_default() }
}
/// The pages as one PDF, each a picture as big as its paper.
fn pdf(pages: &[Page], title: &str) -> Vec<u8> {
    let (mut v, mut at) = (b"%PDF-1.5\n%\xe2\xe3\xcf\xd3\n".to_vec(), Vec::new());
    let mut object = |v: &mut Vec<u8>, head: String, data: Option<&[u8]>| { at.push(v.len()); let _ = write!(v, "{} 0 obj\n{head}\n", at.len()); if let Some(d) = data { v.extend(b"stream\n"); v.extend(d); v.extend(b"\nendstream\n"); } v.extend(b"endobj\n"); };
    let name: String = [0xfeffu16].into_iter().chain(title.encode_utf16()).map(|c| format!("{c:04X}")).collect();
    object(&mut v, "<< /Type /Catalog /Pages 2 0 R >>".into(), None);
    object(&mut v, format!("<< /Type /Pages /Count {} /Kids [{}] >>", pages.len(), (0..pages.len()).map(|i| format!("{} 0 R", 4 + i * 3)).collect::<Vec<_>>().join(" ")), None);
    object(&mut v, format!("<< /Title <{name}> /Producer (Brackhorn) >>"), None);
    for (i, p) in pages.iter().enumerate() {
        let (w, h) = (p.w as f64 * 72.0 / DPI as f64, p.h as f64 * 72.0 / DPI as f64);
        let n = 4 + i * 3;
        object(&mut v, format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w:.2} {h:.2}] /Resources << /XObject << /P {} 0 R >> >> /Contents {} 0 R >>", n + 2, n + 1), None);
        let draw = format!("q {w:.2} 0 0 {h:.2} 0 0 cm /P Do Q");
        object(&mut v, format!("<< /Length {} >>", draw.len()), Some(draw.as_bytes()));
        object(&mut v, format!("<< /Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /Device{} /BitsPerComponent 8 /Filter /FlateDecode /Length {} >>", p.w, p.h, if p.grey { "Gray" } else { "RGB" }, p.data.len()), Some(&p.data));
    }
    let x = v.len();
    let _ = write!(v, "xref\n0 {}\n0000000000 65535 f \n", at.len() + 1);
    for a in &at { let _ = write!(v, "{a:010} 00000 n \n"); }
    let _ = write!(v, "trailer\n<< /Size {} /Root 1 0 R /Info 3 0 R >>\nstartxref\n{x}\n%%EOF\n", at.len() + 1);
    v
}
/// Hands it to where it goes.
fn send(j: &Job) -> std::io::Result<()> {
    let b = pdf(&j.pages, &j.title);
    if let Some(to) = &j.to { return std::fs::write(to, b) }
    let mut c = Command::new("lp");
    c.args(["-d", &j.set.printer, "-t", if j.title.is_empty() { "Document" } else { &j.title }, "-n", &j.set.copies.to_string()]);
    c.args(["-o", ["sides=one-sided", "sides=two-sided-long-edge", "sides=two-sided-short-edge"][(j.set.twice as usize - 1).min(2)]]);
    if !j.set.color { c.args(["-o", "print-color-mode=monochrome"]); }
    let mut k = c.stdin(Stdio::piped()).stdout(Stdio::null()).spawn()?;
    k.stdin.take().ok_or(std::io::ErrorKind::BrokenPipe)?.write_all(&b)?;
    if k.wait()?.success() { Ok(()) } else { Err(std::io::Error::other("the printer didn't take it")) }
}
unsafe fn begin(h: usize, title: String, out: String) -> i32 {
    let Some((set, busy)) = job(h, |j| (j.set.clone(), j.open || j.only_asks)) else { set_error(err::HANDLE); return -1 };
    if busy { set_error(err::PARAMETER); return -1 }
    let to = if !out.is_empty() && !out.ends_with(':') { Some(path::real(&out)) } else if set.printer == PDF || out.eq_ignore_ascii_case("file:") {
        let name = Path::new(&title.replace(['/', '\\', ':'], "-")).file_stem().map_or("Document".into(), |t| t.to_string_lossy().into_owned());
        // (taken back: the program hears that the person did it)
        match crate::shell::save_as(0, "Save as PDF", &format!("{name}.pdf"), ("PDF", "*.pdf")) { Some(f) => Some(f), None => { set_error(1223); return -1 } }
    } else { None };
    job(h, |j| { (j.title, j.to, j.open) = (title, to, true); j.pages.clear(); });
    static N: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(1);
    N.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
}
fn end(h: usize, keep: bool) -> i32 {
    let Some(j) = job(h, |j| j.open.then(|| { j.open = false; Job { set: j.set.clone(), title: std::mem::take(&mut j.title), to: j.to.take(), open: false, pages: std::mem::take(&mut j.pages), only_asks: false } })).flatten() else { set_error(err::HANDLE); return -1 };
    if !keep || j.pages.is_empty() { return 1 }
    match send(&j) { Ok(()) => 1, Err(e) => { eprintln!("printing on {}: {e}", j.set.printer); set_error(from_io(&e)); -1 } }
}

// ---- what winspool tells of printers
/// A part of one of its structs: a text (or none), a number, or the printer's own settings.
enum Part { Text(String), None, Four(u32), Settings(Vec<u8>) }
/// Writes structs one after another, and behind them what they point to. Gives how much room that takes; nothing is written when there isn't that much.
unsafe fn write(all: &[Vec<Part>], to: usize, room: usize, two: bool) -> usize {
    let one = |v: &[Part]| { let (mut n, mut most) = (0usize, 4usize); for p in v { let z = if matches!(p, Part::Four(_)) { 4 } else { long() }; most = most.max(z); n = n.next_multiple_of(z) + z; } n.next_multiple_of(most) };
    let bytes = |p: &Part| match p { Part::Text(t) => if two { convert::w0(t).into_iter().flat_map(u16::to_le_bytes).collect() } else { convert::with_end(t.clone().into_bytes()) }, Part::Settings(b) => b.clone(), _ => Vec::new() };
    let heads: usize = all.iter().map(|v| one(v)).sum();
    let need = heads + all.iter().flatten().map(|p| bytes(p).len().next_multiple_of(8)).sum::<usize>();
    if to == 0 || room < need { return need }
    let (mut at, mut behind) = (to, to + heads);
    for v in all {
        let mut n = at;
        for p in v {
            let z = if matches!(p, Part::Four(_)) { 4 } else { long() };
            n = at + (n - at).next_multiple_of(z);
            match p { Part::Four(x) => *(n as *mut u32) = *x, Part::None => crate::com::set_word(n, 0), p => { let b = bytes(p); std::ptr::copy_nonoverlapping(b.as_ptr(), behind as *mut u8, b.len()); crate::com::set_word(n, behind); behind += b.len().next_multiple_of(8); } }
            n += z;
        }
        at += one(v);
    }
    need
}
fn about(name: &str, level: u32, two: bool) -> Option<Vec<Part>> {
    let t = |s: &str| Part::Text(s.into());
    // (0x40: it's on this PC, 4: it's the usual one)
    let usual = if name == usual() { 0x44 } else { 0x40 };
    Some(match level {
        1 => vec![Part::Four(0x80_0000), t(name), t(name), t("")],
        2 => vec![Part::None, t(name), t(""), t(port(name)), t("Brackhorn"), t(""), t(""), Part::Settings(Setup::usual(Some(name.into())).bytes(two)), t(""), t("winprint"), t("RAW"), t(""), Part::None, Part::Four(usual), Part::Four(1), Part::Four(0), Part::Four(0), Part::Four(0), Part::Four(0), Part::Four(0), Part::Four(0)],
        4 => vec![t(name), Part::None, Part::Four(usual)],
        5 => vec![t(name), t(port(name)), Part::Four(usual), Part::Four(0), Part::Four(0)],
        _ => return None,
    })
}
unsafe fn told(names: Vec<String>, level: u32, two: bool, to: usize, room: u32, need: *mut u32) -> Option<u32> {
    let Some(all) = names.iter().map(|n| about(n, level, two)).collect::<Option<Vec<_>>>() else { set_error(124); return None };
    let n = write(&all, to, room as usize, two);
    if !need.is_null() { *need = n as u32; }
    if n > room as usize { set_error(err::ROOM); return None }
    Some(all.len() as u32)
}
const FIRST: usize = 0x0044_0000;
static OPEN: Mutex<Vec<String>> = Mutex::new(Vec::new());
fn opened(h: usize) -> Option<String> { OPEN.lock().unwrap().get(h.checked_sub(FIRST)? / 4).cloned() }
unsafe fn open_printer(name: String, h: *mut usize) -> i32 {
    let name = if name.is_empty() { usual() } else { name };
    if !printers().contains(&name) { set_error(1801); return 0 }
    let mut o = OPEN.lock().unwrap();
    let i = o.iter().position(|n| *n == name).unwrap_or_else(|| { o.push(name); o.len() - 1 });
    *h = FIRST + i * 4;
    1
}
/// DocumentProperties: how long the settings are (0), written out (2), read in (8), and asked for (4).
unsafe fn settings(owner: usize, h: usize, name: String, to: usize, from: usize, how: u32, two: bool) -> i32 {
    let Some(name) = opened(h).or(Some(name)).filter(|n| printers().contains(n)) else { set_error(1801); return -1 };
    let n = if two { 220 } else { 156 };
    if how == 0 { return n }
    let mut s = Setup::usual(Some(name.clone()));
    if how & 8 != 0 { s.read(from, two); s.printer = name; }
    if how & 4 != 0 { match crate::user::dialog::ask::print::paper(owner, &s) { Some(x) => s = x, None => return 2 } }
    if how & 2 != 0 && to != 0 { let b = s.bytes(two); std::ptr::copy_nonoverlapping(b.as_ptr(), to as *mut u8, b.len()); }
    1
}
unsafe fn can(name: &str, what: u32, to: usize, two: bool) -> i32 {
    if !printers().iter().any(|n| n == name) { return -1 }
    let n = PAPERS.len();
    let p = to as *mut u8;
    match what {
        1 => 0xbf13,
        2 => { if to != 0 { for (i, x) in PAPERS.iter().enumerate() { *(p as *mut u16).add(i) = x.0; } } n as i32 }
        3 => { if to != 0 { for (i, x) in PAPERS.iter().enumerate() { *(p as *mut [i32; 2]).add(i) = [x.2, x.3]; } } n as i32 }
        16 => { if to != 0 { for (i, x) in PAPERS.iter().enumerate() { if two { convert::put_most(&w(x.1), (p as *mut u16).add(i * 64), 64, true); } else { convert::put_most(x.1.as_bytes(), p.add(i * 64), 64, true); } } } n as i32 }
        6 => { if to != 0 { *(p as *mut u16) = 15; } 1 }
        12 => { if to != 0 { if two { convert::put_most(&w("Automatic"), p as *mut u16, 24, true); } else { convert::put_most(b"Automatic", p, 24, true); } } 1 }
        13 => { if to != 0 { *(p as *mut [i32; 2]) = [DPI; 2]; } 1 }
        7 | 22 | 32 => (name != PDF || what == 32) as i32,
        8 => if two { 220 } else { 156 },
        9 => 0,
        10 => 0x401,
        17 => 90,
        18 => if name == PDF { 1 } else { 999 },
        _ => -1,
    }
}
/// A device context by name, for CreateDC.
pub unsafe fn by_name(driver: &str, device: &str, mode: usize, two: bool, only_asks: bool) -> usize {
    let name = if device.is_empty() { driver } else { device };
    if !printers().iter().any(|n| n == name) { set_error(1801); return 0 }
    let mut s = Setup::usual(Some(name.into()));
    s.read(mode, two);
    s.printer = name.into();
    open(s, only_asks)
}

win! {
    // (DOCINFO: its length, then its name and where to, each as long as an address)
    fn StartDocW(h: usize, i: usize) -> i32 { let n = long(); begin(h, text_at(word(i + n), true), text_at(word(i + 2 * n), true)) }
    fn StartDocA(h: usize, i: usize) -> i32 { let n = long(); begin(h, text_at(word(i + n), false), text_at(word(i + 2 * n), false)) }
    fn StartPage(h: usize) -> i32 { let Some((a, b)) = job(h, |j| j.open.then(|| j.set.dots())).flatten() else { set_error(err::HANDLE); return -1 }; set_page(h, empty(a, b)); 1 }
    fn EndPage(h: usize) -> i32 {
        let Some(color) = job(h, |j| j.open.then_some(j.set.color)).flatten() else { set_error(err::HANDLE); return -1 };
        let Some(b) = super::dc(h).map(|d| d.bits).filter(|b| b.w > 1) else { return -1 };
        let p = pressed(&b, color);
        job(h, |j| j.pages.push(p));
        set_page(h, Arc::new(Bits::screen(1, 1)));
        1
    }
    fn EndDoc(h: usize) -> i32 { end(h, true) }
    fn AbortDoc(h: usize) -> i32 { end(h, false) }
    // (it's over quicker than anybody could stop it)
    fn SetAbortProc(h: usize, f: Back) -> i32 { if is(h) { 1 } else { -1 } }
    fn ResetDCW(h: usize, mode: usize) -> usize { if job(h, |j| j.set.read(mode, true)).is_some() { h } else { 0 } }
    fn ResetDCA(h: usize, mode: usize) -> usize { if job(h, |j| j.set.read(mode, false)).is_some() { h } else { 0 } }

    fn EnumPrintersW(k: u32, n: *const u16, level: u32, to: usize, room: u32, need: *mut u32, got: *mut u32) -> i32 { if !got.is_null() { *got = 0; } match told(if k & 6 != 0 { printers() } else { Vec::new() }, level, true, to, room, need) { Some(n) => { *got = n; 1 } None => 0 } }
    fn EnumPrintersA(k: u32, n: *const u8, level: u32, to: usize, room: u32, need: *mut u32, got: *mut u32) -> i32 { if !got.is_null() { *got = 0; } match told(if k & 6 != 0 { printers() } else { Vec::new() }, level, false, to, room, need) { Some(n) => { *got = n; 1 } None => 0 } }
    fn GetPrinterW(h: usize, level: u32, to: usize, room: u32, need: *mut u32) -> i32 { let Some(n) = opened(h) else { set_error(err::HANDLE); return 0 }; told(vec![n], level, true, to, room, need).is_some() as i32 }
    fn GetPrinterA(h: usize, level: u32, to: usize, room: u32, need: *mut u32) -> i32 { let Some(n) = opened(h) else { set_error(err::HANDLE); return 0 }; told(vec![n], level, false, to, room, need).is_some() as i32 }
    fn GetDefaultPrinterW(to: *mut u16, n: *mut u32) -> i32 { let t = w(&usual()); let room = *n as usize; *n = t.len() as u32 + 1; if to.is_null() || t.len() + 1 > room { set_error(err::ROOM); return 0 } put(&t, to, room); 1 }
    fn GetDefaultPrinterA(to: *mut u8, n: *mut u32) -> i32 { let t = usual().into_bytes(); let room = *n as usize; *n = t.len() as u32 + 1; if to.is_null() || t.len() + 1 > room { set_error(err::ROOM); return 0 } put(&t, to, room); 1 }
    fn OpenPrinterW(n: *const u16, h: *mut usize, d: usize) -> i32 { open_printer(wide(n), h) }
    fn OpenPrinterA(n: *const u8, h: *mut usize, d: usize) -> i32 { open_printer(narrow(n), h) }
    fn ClosePrinter(h: usize) -> i32 { opened(h).is_some() as i32 }
    fn DocumentPropertiesW(owner: usize, h: usize, n: *const u16, to: usize, from: usize, how: u32) -> i32 { settings(owner, h, wide(n), to, from, how, true) }
    fn DocumentPropertiesA(owner: usize, h: usize, n: *const u8, to: usize, from: usize, how: u32) -> i32 { settings(owner, h, narrow(n), to, from, how, false) }
    fn DeviceCapabilitiesW(n: *const u16, port: *const u16, what: u16, to: usize, mode: usize) -> i32 { can(&wide(n), what as u32, to, true) }
    fn DeviceCapabilitiesA(n: *const u8, port: *const u8, what: u16, to: usize, mode: usize) -> i32 { can(&narrow(n), what as u32, to, false) }
}
/// A piece of the heap with this in it, as comdlg32 gives them.
pub fn kept(b: &[u8]) -> usize { unsafe { let p = k32::GlobalAlloc(0x42, b.len()); std::ptr::copy_nonoverlapping(b.as_ptr(), p as *mut u8, b.len()); p } }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_becomes_a_pdf() {
        let b = empty(300, 600);
        assert!(pressed(&b, true).grey);
        b.set(5, 5, 0xff0000);
        let p = pressed(&b, true);
        assert!(!p.grey && pressed(&b, false).grey);
        let v = pdf(&[p], "Ä");
        let t = String::from_utf8_lossy(&v);
        assert!(t.starts_with("%PDF") && t.contains("/MediaBox [0 0 72.00 144.00]") && t.contains("<FEFF00C4>") && t.ends_with("%%EOF\n"));
        // (every object is where the list says)
        let x: usize = t.rsplit("startxref\n").next().unwrap().lines().next().unwrap().parse().unwrap();
        let list = String::from_utf8_lossy(&v[x..]).into_owned();
        for (i, l) in list.lines().skip(3).take(6).enumerate() { let at: usize = l[..10].parse().unwrap(); assert!(v[at..].starts_with(format!("{} 0 obj", i + 1).as_bytes()), "{i}: {l}"); }
    }

    #[test]
    fn settings_are_written_and_read() {
        for two in [true, false] {
            let s = Setup { printer: PDF.into(), paper: 9, wide: true, copies: 3, color: false, collate: false, twice: 2 };
            let b = s.bytes(two);
            let mut r = Setup::usual(Some(PDF.into()));
            unsafe { r.read(b.as_ptr() as usize, two); }
            assert_eq!(r, s);
            assert_eq!(s.size(), (2970, 2100));
        }
    }
}
