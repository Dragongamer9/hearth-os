//! Copying and pasting, between programs and with the rest of the desktop.

use std::sync::atomic::Ordering::SeqCst;

use super::{convert, desk, exists, msg, n::*, res, Lock};
use crate::{gdi, k32, path, shell, win::*};

const TEXT: u32 = 1; const PICTURE: u32 = 2; const DIB: u32 = 8; const OEM: u32 = 7; const WIDE: u32 = 13; const FILES: u32 = 15; const DIB5: u32 = 17;
/// What was copied here. `given`: what was asked for already, as the program got it. `open`: who has it open, `owner`: who filled it.
struct Clip { all: Vec<(u32, Option<Vec<u8>>)>, given: Vec<(u32, usize)>, at: u32, open: Option<usize>, owner: usize, filled: bool, told: Vec<usize>, chain: usize, names: Vec<String> }
static C: Lock<Clip> = Lock::new(Clip { all: Vec::new(), given: Vec::new(), at: 0, open: None, owner: 0, filled: false, told: Vec::new(), chain: 0, names: Vec::new() });

fn two(t: &[u16]) -> Vec<u8> { t.iter().chain(&[0]).flat_map(|c| c.to_le_bytes()).collect() }
fn from_two(b: &[u8]) -> String { let v: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect(); String::from_utf16_lossy(&v) }
fn from_one(b: &[u8]) -> String { String::from_utf8_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(b.len())]).into_owned() }
fn kept(f: u32) -> Option<Vec<u8>> { C.lock().all.iter().find(|x| x.0 == f).and_then(|x| x.1.clone()) }
fn own_text() -> Option<String> { text_in(&kept) }
fn text_in(get: &dyn Fn(u32) -> Option<Vec<u8>>) -> Option<String> { get(WIDE).map(|b| from_two(&b)).or_else(|| get(TEXT).or_else(|| get(OEM)).map(|b| from_one(&b))) }
/// What another program of the desktop gets when it pastes, by the name it asks with.
pub fn bytes(mime: &str) -> Vec<u8> { form(mime, &kept).unwrap_or_default() }
/// What a Windows program has (`get` gives it, by its kind), the way the rest of the desktop knows it by this name.
pub fn form(mime: &str, get: &dyn Fn(u32) -> Option<Vec<u8>>) -> Option<Vec<u8>> {
    match mime {
        "text/uri-list" => get(FILES).map(|b| list(&unsafe { shell::dropped(b.as_ptr() as usize) })),
        "image/png" => {
            // (some programs give one themselves, by that name: it may be see-through, which the other kind can't be)
            if let Some(b) = get(registered("PNG")) { return Some(b) }
            let b = get(DIB)?;
            unsafe { gdi::info(b.as_ptr()).filter(|i| i.len <= b.len()).and_then(|i| i.bits(b.as_ptr() as usize + i.len)).map(|p| as_png(&p)) }
        }
        "image/bmp" => {
            let b = get(DIB)?;
            let i = unsafe { gdi::info(b.as_ptr()) }?;
            let mut v = b"BM".to_vec();
            for x in [b.len() as u32 + 14, 0, i.len as u32 + 14] { v.extend(x.to_le_bytes()); }
            v.extend(b);
            Some(v)
        }
        _ => text_in(get).map(|t| t.replace("\r\n", "\n").into_bytes()),
    }
}
/// What the rest of the desktop calls these kinds.
pub fn names(all: &[u32]) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    if all.iter().any(|f| matches!(*f, WIDE | TEXT | OEM)) { names.extend(TEXTS.iter().map(|t| t.to_string())); }
    if all.contains(&FILES) { names.push("text/uri-list".into()); }
    if all.contains(&DIB) || all.contains(&registered("PNG")) { names.push("image/png".into()); }
    if all.contains(&DIB) { names.push("image/bmp".into()); }
    names
}
/// The kinds that can be made out of what's offered by these names.
pub fn kinds(names: &[String]) -> Vec<u32> {
    let has = |all: &[&str]| names.iter().any(|n| all.contains(&n.as_str()));
    // (a page's address comes as a list of files as well, and isn't one)
    [(WIDE, has(TEXTS)), (FILES, has(&["text/uri-list"]) && !has(&["text/x-moz-url"])), (registered("PNG"), has(&["image/png"])), (DIB, has(&["image/bmp", "image/png"]))].into_iter().filter(|x| x.1).map(|x| x.0).collect()
}
/// One of them, in memory of the program's own. `get` gives what's behind a name.
pub fn made(f: u32, names: &[String], get: &dyn Fn(&str) -> Option<Vec<u8>>) -> usize {
    let any = |all: &[&str]| all.iter().find(|n| names.iter().any(|x| x == *n)).and_then(|n| get(n));
    let b = match f {
        WIDE | TEXT | OEM => any(TEXTS).map(|b| { let t = String::from_utf8_lossy(&b).replace("\r\n", "\n").replace('\n', "\r\n"); if f == WIDE { two(&crate::win::w(&t)) } else { convert::with_end(t.into_bytes()) } }),
        FILES => return any(&["text/uri-list"]).map_or(0, |b| shell::drop_list(&desk::from_list(&String::from_utf8_lossy(&b)).iter().map(|p| path::show(p)).collect::<Vec<_>>(), Default::default())),
        DIB => any(&["image/bmp"]).filter(|b| b.len() > 54 && b.starts_with(b"BM")).map(|b| b[14..].to_vec()).or_else(|| from_png(&any(&["image/png"])?)),
        _ if f == registered("PNG") => any(&["image/png"]),
        _ => None,
    };
    b.map_or(0, |b| res::heap_copy(&b))
}
fn as_png(b: &gdi::draw::Bits) -> Vec<u8> {
    let mut out = Vec::new();
    let mut e = png::Encoder::new(&mut out, b.w as u32, b.h as u32);
    e.set_color(png::ColorType::Rgb);
    e.set_depth(png::BitDepth::Eight);
    let dots: Vec<u8> = (0..b.h).flat_map(|y| (0..b.w).flat_map(move |x| { let p = b.get(x, y); [(p >> 16) as u8, (p >> 8) as u8, p as u8] })).collect();
    let _ = e.write_header().and_then(|mut w| w.write_image_data(&dots));
    out
}
/// A picture of somebody else's as Windows programs take one. What's see-through in it lies on white: this kind knows nothing of that.
fn from_png(d: &[u8]) -> Option<Vec<u8>> {
    let b = res::picture(d)?;
    for y in 0..b.h { for p in b.line(y, 0, b.w) { let white = 255 - (*p >> 24); let c = |s: u32| ((*p >> s & 255) + white).min(255); *p = 0xff00_0000 | c(16) << 16 | c(8) << 8 | c(0); } }
    Some(gdi::packed(&b))
}
/// Files as Linux' programs hand them on.
pub fn list(files: &[String]) -> Vec<u8> { files.iter().map(|f| format!("file://{}\r\n", said(&path::real(f)))).collect::<String>().into_bytes() }
/// A path the way such a list has it: everything that isn't plain as %20.
fn said(p: &std::path::Path) -> String { use std::os::unix::ffi::OsStrExt; p.as_os_str().as_bytes().iter().map(|b| if b.is_ascii_alphanumeric() || b"/-._~".contains(b) { (*b as char).to_string() } else { format!("%{b:02X}") }).collect() }

fn theirs(names: &[&str]) -> Option<String> { let o = desk::OFFERED.lock().unwrap(); names.iter().find(|n| o.iter().any(|x| x == *n)).map(|n| n.to_string()) }
const TEXTS: &[&str] = &["text/plain;charset=utf-8", "UTF8_STRING", "text/plain", "STRING", "TEXT"];
fn pasted(mime: String) -> Option<Vec<u8>> { let (tx, rx) = std::sync::mpsc::channel(); desk::tell(desk::Do::Paste(mime, tx)); rx.recv_timeout(std::time::Duration::from_secs(6)).ok().flatten() }
fn ours() -> bool { desk::OURS.load(SeqCst) || !desk::there() }
pub fn has_text() -> bool { if ours() { C.lock().all.iter().any(|x| matches!(x.0, WIDE | TEXT | OEM)) } else { theirs(TEXTS).is_some() } }
pub fn text() -> Option<String> { if ours() { render(WIDE); return own_text() } pasted(theirs(TEXTS)?).map(|b| String::from_utf8_lossy(&b).into_owned()) }
pub fn put_text(h: usize, t: &[u16]) { { let mut c = C.lock(); c.all = vec![(WIDE, Some(two(t)))]; c.given.clear(); c.owner = h; } offer(); }
pub fn put_all(all: Vec<(u32, Vec<u8>)>) { { let mut c = C.lock(); c.all = all.into_iter().map(|(k, b)| (k, Some(b))).collect(); c.given.clear(); c.owner = 0; } offer(); }

/// Tells the desktop what can be pasted from here now.
fn offer() {
    let all: Vec<u32> = C.lock().all.iter().map(|x| x.0).collect();
    desk::OURS.store(true, SeqCst);
    desk::COPIED.fetch_add(1, SeqCst);
    desk::tell(desk::Do::Copy(names(&all)));
    changed();
}
/// What's copied is something else now: who wanted to know is told.
pub fn changed() {
    let (told, chain) = { let c = C.lock(); (c.told.clone(), c.chain) };
    for h in told { msg::post(h, WM_CLIPBOARDUPDATE, 0, 0); }
    if chain != 0 { msg::post(chain, WM_DRAWCLIPBOARD, 0, 0); }
}
/// What a program only promised is asked for when it's needed.
fn render(f: u32) { let (o, want) = { let c = C.lock(); (c.owner, c.all.iter().any(|x| x.0 == f && x.1.is_none())) }; if want && exists(o) { unsafe { msg::send(o, WM_RENDERFORMAT, f as usize, 0); } } }

/// Every kind there is now.
pub fn formats() -> Vec<u32> {
    let mut v: Vec<u32> = if ours() { C.lock().all.iter().map(|x| x.0).collect() } else { let o = desk::OFFERED.lock().unwrap().clone(); kinds(&o) };
    // (one text is as good as another, and so is a picture)
    for (a, b) in [(WIDE, TEXT), (WIDE, OEM), (TEXT, WIDE), (TEXT, OEM), (DIB, PICTURE), (DIB5, DIB)] { if v.contains(&a) && !v.contains(&b) { v.push(b); } }
    v
}
pub unsafe fn data(f: u32) -> usize {
    let at = desk::COPIED.load(SeqCst);
    { let mut c = C.lock(); if c.at != at { c.given.clear(); c.at = at; } if let Some(g) = c.given.iter().find(|g| g.0 == f) { return g.1 } }
    let h = if f == PICTURE {
        let d = data(DIB);
        if d == 0 { 0 } else { match gdi::info(d as _).and_then(|i| i.bits(d + i.len)) { Some(b) => gdi::give(gdi::Obj::Bitmap(std::sync::Arc::new(b.copied()))), None => 0 } }
    } else if !ours() {
        let o = desk::OFFERED.lock().unwrap().clone();
        made(f, &o, &|n| pasted(n.into()))
    } else if matches!(f, WIDE | TEXT | OEM) {
        for k in [WIDE, TEXT, OEM] { render(k); }
        match own_text() { Some(t) => if f == WIDE { res::heap_copy(&two(&crate::win::w(&t))) } else { res::heap_copy(&convert::with_end(t.into_bytes())) }, None => 0 }
    } else {
        render(f);
        kept(f).map_or(0, |b| res::heap_copy(&b))
    };
    if h != 0 { C.lock().given.push((f, h)); }
    h
}
pub fn registered(n: &str) -> u32 { let mut c = C.lock(); let i = c.names.iter().position(|x| x.eq_ignore_ascii_case(n)).unwrap_or_else(|| { c.names.push(n.into()); c.names.len() - 1 }); 0xc100 + i as u32 }

win! {
    fn OpenClipboard(h: usize) -> i32 { let mut c = C.lock(); if c.open.is_some_and(|o| o != h) { set_error(err::DENIED); return 0 } c.open = Some(h); c.filled = false; 1 }
    fn CloseClipboard() -> i32 {
        let Some(f) = ({ let mut c = C.lock(); let was = c.open.take(); was.map(|_| std::mem::take(&mut c.filled)) }) else { set_error(1418); return 0 };
        // (the desktop can ask at any time, so what was promised is made now)
        if f { let all: Vec<u32> = C.lock().all.iter().filter(|x| x.1.is_none()).map(|x| x.0).collect(); for f in all { render(f); } offer(); }
        1
    }
    fn EmptyClipboard() -> i32 { let Some(h) = C.lock().open else { set_error(1418); return 0 }; let was = C.lock().owner; if was != 0 && exists(was) { msg::send(was, WM_DESTROYCLIPBOARD, 0, 0); } let mut c = C.lock(); c.all.clear(); c.given.clear(); c.owner = h; c.filled = true; 1 }
    fn SetClipboardData(f: u32, m: usize) -> usize {
        // (a picture is kept as its pixels)
        let (f, b) = if m == 0 { (f, None) } else if f == PICTURE { match gdi::bitmap(m) { Some(b) => (DIB, Some(gdi::packed(&b))), None => return 0 } } else if f < 0x80 && matches!(f, 3 | 9 | 14) { return 0 } else { (f, Some(std::slice::from_raw_parts(m as *const u8, k32::GlobalSize(m)).to_vec())) };
        let mut c = C.lock();
        c.all.retain(|x| x.0 != f);
        c.all.push((f, b));
        c.filled |= c.open.is_some();
        if m == 0 { 0 } else { m }
    }
    fn GetClipboardData(f: u32) -> usize { if C.lock().open.is_none() { set_error(1418); return 0 } data(f) }
    fn IsClipboardFormatAvailable(f: u32) -> i32 { formats().contains(&f) as i32 }
    fn CountClipboardFormats() -> i32 { formats().len() as i32 }
    fn EnumClipboardFormats(f: u32) -> u32 { let v = formats(); set_error(0); if f == 0 { return v.first().copied().unwrap_or(0) } v.iter().position(|x| *x == f).and_then(|i| v.get(i + 1)).copied().unwrap_or(0) }
    fn GetPriorityClipboardFormat(p: *const u32, n: i32) -> i32 { let v = formats(); if v.is_empty() { return 0 } gdi::slice(p, n).iter().find(|f| v.contains(f)).map_or(-1, |f| *f as i32) }
    fn GetClipboardSequenceNumber() -> u32 { desk::COPIED.load(SeqCst) }
    fn GetClipboardOwner() -> usize { if ours() { C.lock().owner } else { 0 } }
    fn GetOpenClipboardWindow() -> usize { C.lock().open.unwrap_or(0) }
    fn AddClipboardFormatListener(h: usize) -> i32 { let mut c = C.lock(); if !c.told.contains(&h) { c.told.push(h); } 1 }
    fn RemoveClipboardFormatListener(h: usize) -> i32 { C.lock().told.retain(|x| *x != h); 1 }
    fn SetClipboardViewer(h: usize) -> usize { let was = std::mem::replace(&mut C.lock().chain, h); msg::post(h, WM_DRAWCLIPBOARD, 0, 0); was }
    fn GetClipboardViewer() -> usize { C.lock().chain }
    fn ChangeClipboardChain(h: usize, next: usize) -> i32 { let c = C.lock().chain; if c == h { C.lock().chain = next; } else if c != 0 { msg::send(c, WM_CHANGECBCHAIN, h, next as isize); } 1 }
    fn RegisterClipboardFormatW(n: *const u16) -> u32 { registered(&wide(n)) }
    fn RegisterClipboardFormatA(n: *const u8) -> u32 { registered(&narrow(n)) }
    fn GetClipboardFormatNameW(f: u32, to: *mut u16, n: i32) -> i32 { let t = C.lock().names.get(f.wrapping_sub(0xc100) as usize).cloned(); match t { Some(t) => convert::put_most(&crate::win::w(&t), to, n.max(0) as usize, true) as i32, None => 0 } }
    fn GetClipboardFormatNameA(f: u32, to: *mut u8, n: i32) -> i32 { let t = C.lock().names.get(f.wrapping_sub(0xc100) as usize).cloned(); match t { Some(t) => convert::put_most(t.as_bytes(), to, n.max(0) as usize, true) as i32, None => 0 } }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_goes_out_and_comes_back() {
        let b = gdi::draw::Bits::screen(3, 2);
        b.line(0, 0, 3).copy_from_slice(&[0xff0000, 0x00ff00, 0x0000ff]);
        b.line(1, 0, 3).copy_from_slice(&[0x102030, 0xffffff, 0]);
        let d = from_png(&as_png(&b)).unwrap();
        let back = unsafe { let i = gdi::info(d.as_ptr()).unwrap(); i.bits(d.as_ptr() as usize + i.len).unwrap() };
        assert_eq!((back.w, back.h), (3, 2));
        for y in 0..2 { for x in 0..3 { assert_eq!(back.get(x, y) & 0xffffff, b.get(x, y) & 0xffffff, "{x} {y}"); } }
    }
}
