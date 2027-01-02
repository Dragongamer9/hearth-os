//! Shell, file windows and the small libraries beside them (shell32, comdlg32, comctl32): where a program and the desktop meet.

use std::{collections::HashMap, os::unix::ffi::OsStrExt, path::PathBuf};

use crate::{gdi::{self, region::{Point, Rect}}, k32, path, user::{self, common, convert, dialog, input, msg, n::*, paint, res}, win::*};

pub fn controls() { common::register(); }

// ---- files that are dropped or copied
/// DROPFILES: where the list begins, where they were dropped, and whether it's in wide letters; then each name, and an empty one.
pub fn drop_list(files: &[String], p: Point) -> usize {
    let mut v: Vec<u8> = Vec::new();
    for x in [20, p.x, p.y, 0, 1] { v.extend(x.to_le_bytes()); }
    for f in files { v.extend(convert::w0(f).into_iter().flat_map(u16::to_le_bytes)); }
    v.extend([0, 0]);
    res::heap_copy(&v)
}
pub unsafe fn dropped(h: usize) -> Vec<String> {
    let d = |i: usize| (h as *const u32).add(i).read_unaligned();
    let (mut at, two, mut out) = (h + d(0) as usize, d(4) != 0, Vec::new());
    loop {
        let t = if two { wide(at as _) } else { narrow(at as _) };
        if t.is_empty() { return out }
        at += if two { (t.encode_utf16().count() + 1) * 2 } else { t.len() + 1 };
        out.push(t);
    }
}

// ---- the desktop's own window to open and save
#[derive(Default)]
pub struct Ask { pub save: bool, pub folder: bool, pub many: bool, pub title: String, pub name: String, pub at: Option<PathBuf>, pub kinds: Vec<(String, Vec<String>)>, pub kind: usize, pub more: Vec<Choice> }
pub struct Got { pub files: Vec<PathBuf>, pub kind: Option<usize>, pub more: Vec<(u32, String)> }
/// Something a program adds to the window: a box to tick, or a list with the row that's picked. (neither: only a text, which what comes next goes by)
#[derive(Clone)]
pub struct Choice { pub id: u32, pub text: String, pub ticked: Option<bool>, pub list: bool, pub rows: Vec<(u32, String)>, pub on: u32, pub state: u32 }

fn ask(a: &Ask) -> zbus::Result<Option<Got>> {
    use zbus::zvariant::{OwnedValue, Value};
    let c = zbus::blocking::Connection::session()?;
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);
    let token = format!("brackhorn{}_{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::SeqCst));
    let who = c.unique_name().map(|n| n.as_str().trim_start_matches(':').replace('.', "_")).unwrap_or_default();
    let place = format!("/org/freedesktop/portal/desktop/request/{who}/{token}");
    // (listened for before it's asked, so an answer can't come too early)
    let request = zbus::blocking::Proxy::new(&c, "org.freedesktop.portal.Desktop", place, "org.freedesktop.portal.Request")?;
    let mut answers = request.receive_signal("Response")?;
    let mut o: HashMap<&str, Value> = HashMap::new();
    o.insert("handle_token", token.as_str().into());
    o.insert("modal", true.into());
    if a.folder { o.insert("directory", true.into()); }
    if a.many { o.insert("multiple", true.into()); }
    if a.save && !a.name.is_empty() { o.insert("current_name", a.name.as_str().into()); }
    if let Some(p) = &a.at { let mut b = p.as_os_str().as_bytes().to_vec(); b.push(0); o.insert("current_folder", b.into()); }
    let filters: Vec<(String, Vec<(u32, String)>)> = a.kinds.iter().map(|k| (k.0.clone(), k.1.iter().map(|p| (0u32, p.clone())).collect())).collect();
    if let Some(f) = filters.get(a.kind) { o.insert("current_filter", Value::from(f.clone())); }
    if !filters.is_empty() { o.insert("filters", Value::from(filters.clone())); }
    let (mut more, mut label): (Vec<(String, String, Vec<(String, String)>, String)>, String) = (Vec::new(), String::new());
    for c in &a.more {
        let plain = c.text.replace('&', "");
        match c.ticked {
            Some(t) if c.state & 2 != 0 => more.push((c.id.to_string(), plain, Vec::new(), t.to_string())),
            None if c.list && c.state & 2 != 0 && !c.rows.is_empty() => more.push((c.id.to_string(), if plain.is_empty() { std::mem::take(&mut label) } else { plain }, c.rows.iter().map(|r| (r.0.to_string(), r.1.replace('&', ""))).collect(), c.on.to_string())),
            None if !c.list => label = plain,
            _ => {}
        }
    }
    if !more.is_empty() { o.insert("choices", Value::from(more)); }
    let chooser = zbus::blocking::Proxy::new(&c, "org.freedesktop.portal.Desktop", "/org/freedesktop/portal/desktop", "org.freedesktop.portal.FileChooser")?;
    chooser.call_method(if a.save { "SaveFile" } else { "OpenFile" }, &("", a.title.as_str(), o))?;
    let Some(m) = answers.next() else { return Ok(None) };
    let (how, mut r): (u32, HashMap<String, OwnedValue>) = m.body().deserialize()?;
    if how != 0 { return Ok(None) }
    let uris: Vec<String> = r.remove("uris").and_then(|v| v.try_into().ok()).unwrap_or_default();
    let kind = r.remove("current_filter").and_then(|v| <(String, Vec<(u32, String)>)>::try_from(v).ok()).and_then(|k| filters.iter().position(|f| *f == k));
    let more = r.remove("choices").and_then(|v| <Vec<(String, String)>>::try_from(v).ok()).unwrap_or_default().into_iter().filter_map(|(n, v)| Some((n.parse().ok()?, v))).collect();
    Ok(Some(Got { files: user::desk::from_list(&uris.join("\n")), kind, more }))
}
/// Asks while the program's windows go on being painted; the one that asks waits.
pub unsafe fn ask_for(owner: usize, a: Ask) -> Option<Got> {
    let owner = if user::exists(owner) { user::top_of(owner) } else { 0 };
    let on = owner != 0 && user::w(owner, |w| w.style & WS_DISABLED == 0).unwrap_or(false);
    let had = user::us(|u| u.focus);
    if on { input::ReleaseCapture(); input::EnableWindow(owner, 0); }
    let (tx, rx) = std::sync::mpsc::channel();
    let me = user::me();
    std::thread::spawn(move || { let _ = tx.send(ask(&a).map_err(|e| e.to_string())); msg::nudge(me); });
    let got = std::cell::RefCell::new(None);
    msg::until(|_| false, &|| { if got.borrow().is_none() { *got.borrow_mut() = rx.try_recv().ok(); } got.borrow().is_some() });
    if on { input::EnableWindow(owner, 1); input::resumed(owner, had); }
    match got.into_inner() {
        Some(Ok(g)) => g,
        Some(Err(e)) => { eprintln!("the desktop's file window: {e}"); dialog::say(owner, "The desktop's window to open and save files doesn't answer. Try again in a moment.", "", 0x10); None }
        None => None,
    }
}

/// OPENFILENAME, as far as we look: who owns it 8, kinds 24 and which 44, name 48 and its room 56, its last part 64 and 72, folder 80, title 88, flags 96, where
/// in the name its last part and its ending are 100 and 102, the ending for names without 104.
unsafe fn file_name(p: *mut u8, save: bool, two: bool) -> i32 {
    let q = |o: usize| *(p.add(o) as *const usize);
    let d = |o: usize| *(p.add(o) as *const u32);
    let t = |v: usize| if v == 0 { String::new() } else if two { wide(v as _) } else { narrow(v as _) };
    let list = |v: usize| { let (mut at, mut out) = (v, Vec::new()); if v == 0 { return out } loop { let s = t(at); if s.is_empty() { return out } at += if two { (s.encode_utf16().count() + 1) * 2 } else { s.len() + 1 }; out.push(s); } };
    let f = d(96);
    let all = list(q(24));
    let kinds: Vec<(String, Vec<String>)> = all.chunks_exact(2).map(|c| (c[0].clone(), c[1].split(';').map(|s| s.trim()).filter(|s| !s.is_empty()).map(|s| if s == "*.*" { "*".into() } else { s.to_string() }).collect())).collect();
    let (name, folder, title) = (t(q(48)), t(q(80)), t(q(88)));
    let whole = if name.is_empty() { None } else { Some(path::real(&name)) };
    let at = whole.as_ref().filter(|_| name.contains(['\\', '/', ':'])).and_then(|w| w.parent().map(PathBuf::from)).filter(|p| p.is_dir()).or_else(|| (!folder.is_empty()).then(|| path::real(&folder)).filter(|p| p.is_dir())).or_else(|| std::env::current_dir().ok());
    let many = f & 0x200 != 0 && !save;
    let a = Ask { save, folder: false, many, title: if title.is_empty() { if save { "Save as" } else { "Open" }.into() } else { title }, name: whole.and_then(|w| w.file_name().map(|n| n.to_string_lossy().into_owned())).filter(|n| !n.contains('*')).unwrap_or_default(), at, kind: (d(44).max(1) - 1) as usize, kinds, ..Ask::default() };
    let patterns: Vec<Vec<String>> = a.kinds.iter().map(|k| k.1.clone()).collect();
    let Some(g) = ask_for(q(8), a) else { return 0 };
    if g.files.is_empty() { return 0 }
    if let Some(k) = g.kind { *(p.add(44) as *mut u32) = k as u32 + 1; }
    let mut names: Vec<String> = g.files.iter().map(|f| path::show(f)).collect();
    // (a name without an ending gets the one the program means, or the picked kind's)
    let (end, plain) = (t(q(104)), |n: &str| !n.rsplit('\\').next().unwrap_or("").contains('.'));
    if save && q(104) != 0 && plain(&names[0]) { let e = g.kind.and_then(|k| patterns.get(k)).and_then(|p| p.first()).and_then(|p| p.strip_prefix("*.")).filter(|e| !e.contains('*')).map(String::from).unwrap_or(end); if !e.is_empty() { names[0] = format!("{}.{e}", names[0]); } }
    let last = names[0].rfind('\\').map_or(0, |i| i + 1);
    let text = if many && names.len() > 1 { let dir = names[0][..last.max(1) - 1].to_string(); std::iter::once(dir).chain(names.iter().map(|n| n.rsplit('\\').next().unwrap_or("").to_string())).collect::<Vec<_>>().join("\0") + "\0" } else { names[0].clone() };
    let count = |s: &str| if two { s.encode_utf16().count() } else { s.len() };
    let room = d(56) as usize;
    if count(&text) + 1 > room { if room >= 2 { *(q(48) as *mut u16) = count(&text) as u16 + 1; } *FAULT.lock().unwrap() = 0x3003; return 0 }
    let put = |s: &str, to: usize, room: usize| { if to != 0 && room > 0 { if two { convert::put_most(&w(s), to as *mut u16, room, true); } else { convert::put_most(s.as_bytes(), to as *mut u8, room, true); } } };
    put(&text, q(48), room);
    put(&names[0][last..], q(64), d(72) as usize);
    let dot = names[0][last..].rfind('.').map_or(0, |i| count(&names[0][..last + i]) + 1);
    *(p.add(100) as *mut u16) = if names.len() > 1 { count(&names[0][..last.max(1) - 1]) + 1 } else { count(&names[0][..last]) } as u16;
    *(p.add(102) as *mut u16) = if names.len() > 1 { 0 } else { dot as u16 };
    if f & 8 == 0 { let _ = std::env::set_current_dir(g.files[0].parent().unwrap_or(std::path::Path::new("/"))); }
    *FAULT.lock().unwrap() = 0;
    1
}
unsafe fn folder(p: *const u8, two: bool) -> usize {
    let q = |o: usize| *(p.add(o) as *const usize);
    let title = if q(24) == 0 { String::new() } else if two { wide(q(24) as _) } else { narrow(q(24) as _) };
    let a = Ask { folder: true, title: if title.is_empty() { "Choose a folder".into() } else { title }, ..Ask::default() };
    let Some(f) = ask_for(q(0), a).and_then(|g| g.files.into_iter().next()) else { return 0 };
    let t = path::show(&f);
    let name = t.trim_end_matches('\\').rsplit('\\').next().unwrap_or("").to_string();
    if q(16) != 0 { if two { convert::put_most(&w(&name), q(16) as *mut u16, 260, true); } else { convert::put_most(name.as_bytes(), q(16) as *mut u8, 260, true); } }
    crate::links::ids(&t)
}
/// A program wants to print, and there's no printer: said in words, and as the number Windows has for that.
pub unsafe fn no_printer(owner: usize) -> i32 { *FAULT.lock().unwrap() = 0x1008; dialog::say(owner, "Printing from Windows programs isn’t here yet.", "Print", 0x40); 0 }
static FAULT: std::sync::Mutex<u32> = std::sync::Mutex::new(0);

/// Opens something the way the desktop does: a program runs, a page or a file goes to what opens it.
/// `child`: where the program that was started goes, for who wants to wait for it.
pub unsafe fn open(what: &str, with: &str, folder: &str, child: Option<&mut usize>) -> i32 {
    if what.is_empty() { return 2 }
    let page = what.split_once(':').is_some_and(|(s, _)| s.len() > 1 && s.chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c)));
    let real = path::real(what);
    if !page && !real.exists() && !path::real(&format!("{what}.exe")).exists() { return 2 }
    if !page && (real.extension().is_some_and(|e| ["exe", "com", "bat", "cmd"].iter().any(|x| e.eq_ignore_ascii_case(x))) || !real.exists()) {
        let line = convert::w0(&format!("\"{what}\"{}{with}", if with.is_empty() { "" } else { " " }));
        let (dir, si, mut pi) = (convert::w0(folder), [0u64; 13], [0usize; 3]);
        if k32::CreateProcessW(std::ptr::null(), line.as_ptr(), 0, 0, 0, 0, std::ptr::null(), if folder.is_empty() { std::ptr::null() } else { dir.as_ptr() }, si.as_ptr() as _, pi.as_mut_ptr()) == 0 { return last_error() as i32 }
        match child { Some(c) => *c = pi[0], None => { k32::CloseHandle(pi[0]); } }
        k32::CloseHandle(pi[1]);
        return 33
    }
    let mut c = std::process::Command::new("xdg-open");
    if page { c.arg(what); } else { c.arg(&real); }
    match c.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn() { Ok(mut k) => { std::thread::spawn(move || k.wait()); 33 } Err(_) => 31 }
}

/// A program's own window procedures on top of a window's (SetWindowSubclass): the newest is asked first.
struct Over { h: usize, call: usize, id: usize, data: usize }
static OVER: user::Lock<(Vec<Over>, Vec<(usize, usize, bool)>)> = user::Lock::new((Vec::new(), Vec::new()));
thread_local! { static DEEP: std::cell::RefCell<Vec<usize>> = const { std::cell::RefCell::new(Vec::new()) }; }
unsafe fn over(h: usize, m: u32, a: usize, b: isize, skip: usize) -> isize {
    let (next, base) = { let o = OVER.lock(); (o.0.iter().rev().filter(|x| x.h == h).nth(skip).map(|x| (x.call, x.id, x.data)), o.1.iter().find(|x| x.0 == h).map(|x| (x.1, x.2))) };
    match (next, base) {
        (Some((f, id, data)), _) => {
            DEEP.with(|d| d.borrow_mut().push(skip));
            let f: extern "win64" fn(usize, u32, usize, isize, usize, usize) -> isize = std::mem::transmute(f);
            let r = if crate::old::is_back(f as usize) { crate::old::user::told(f as usize, h, m, a, b, &[id, data]) } else { f(h, m, a, b, id, data) };
            DEEP.with(|d| d.borrow_mut().pop());
            r
        }
        (None, Some((p, wide))) => convert::call(p, wide, true, h, m, a, b),
        _ => msg::DefWindowProcW(h, m, a, b),
    }
}
unsafe extern "win64" fn first_over(h: usize, m: u32, a: usize, b: isize) -> isize { let r = over(h, m, a, b, 0); if m == WM_NCDESTROY { let mut o = OVER.lock(); o.0.retain(|x| x.h != h); o.1.retain(|x| x.0 != h); } r }

win! {
    fn DragAcceptFiles(h: usize, on: i32) { user::w(h, |w| if on != 0 { w.ex |= WS_EX_ACCEPTFILES } else { w.ex &= !WS_EX_ACCEPTFILES }); }
    fn DragQueryFileW(h: usize, k: u32, to: *mut u16, n: u32) -> u32 { let v = dropped(h); if k == u32::MAX { return v.len() as u32 } let Some(t) = v.get(k as usize) else { return 0 }; let t = w(t); if to.is_null() { return t.len() as u32 } convert::put_most(&t, to, n as usize, true) as u32 }
    fn DragQueryFileA(h: usize, k: u32, to: *mut u8, n: u32) -> u32 { let v = dropped(h); if k == u32::MAX { return v.len() as u32 } let Some(t) = v.get(k as usize) else { return 0 }; if to.is_null() { return t.len() as u32 } convert::put_most(t.as_bytes(), to, n as usize, true) as u32 }
    fn DragQueryPoint(h: usize, p: *mut Point) -> i32 { *p = ((h + 4) as *const Point).read_unaligned(); 1 }
    fn DragFinish(h: usize) { k32::GlobalFree(h); }

    fn GetOpenFileNameW(p: *mut u8) -> i32 { file_name(p, false, true) }
    fn GetOpenFileNameA(p: *mut u8) -> i32 { file_name(p, false, false) }
    fn GetSaveFileNameW(p: *mut u8) -> i32 { file_name(p, true, true) }
    fn GetSaveFileNameA(p: *mut u8) -> i32 { file_name(p, true, false) }
    // BROWSEINFO: who owns it 0, room for the picked one's name 16, title 24. What's given back is a list of ids (links.rs).
    fn SHBrowseForFolderW(p: *const u8) -> usize { folder(p, true) }
    fn SHBrowseForFolderA(p: *const u8) -> usize { folder(p, false) }
    fn SHBrowseForFolder(p: *const u8) -> usize { folder(p, false) }
    fn CommDlgExtendedError() -> u32 { *FAULT.lock().unwrap() }
    fn GetFileTitleW(f: *const u16, to: *mut u16, n: u16) -> i16 { let t = wide(f); let t = w(t.rsplit(['\\', '/']).next().unwrap_or("")); if t.len() + 1 > n as usize { return t.len() as i16 + 1 } convert::put_most(&t, to, n as usize, true); 0 }
    fn GetFileTitleA(f: *const u8, to: *mut u8, n: u16) -> i16 { let t = narrow(f); let t = t.rsplit(['\\', '/']).next().unwrap_or(""); if t.len() + 1 > n as usize { return t.len() as i16 + 1 } convert::put_most(t.as_bytes(), to, n as usize, true); 0 }

    fn ShellExecuteW(h: usize, verb: *const u16, what: *const u16, with: *const u16, folder: *const u16, show: i32) -> isize { let v = wide(verb).to_lowercase(); if !matches!(v.as_str(), "" | "open" | "explore" | "runas") { return 31 } crate::access::raised(v == "runas", || open(&wide(what), &wide(with), &wide(folder), None)) as isize }
    fn ShellExecuteA(h: usize, verb: *const u8, what: *const u8, with: *const u8, folder: *const u8, show: i32) -> isize { let v = narrow(verb).to_lowercase(); if !matches!(v.as_str(), "" | "open" | "explore" | "runas") { return 31 } crate::access::raised(v == "runas", || open(&narrow(what), &narrow(with), &narrow(folder), None)) as isize }
    fn ShellAboutW(h: usize, app: *const u16, more: *const u16, icon: usize) -> i32 { let t = wide(app); let (a, b) = t.split_once('#').unwrap_or((&t, &t)); dialog::say(h, &format!("{b}\n\n{}", wide(more)), a, 0x40); 1 }

    // (printing isn't here yet: a program finds no printer, as on a PC without one)
    fn EnumPrintersW(k: u32, n: *const u16, level: u32, to: usize, room: u32, need: *mut u32, got: *mut u32) -> i32 { *need = 0; *got = 0; 1 }
    fn EnumPrintersA(k: u32, n: *const u8, level: u32, to: usize, room: u32, need: *mut u32, got: *mut u32) -> i32 { *need = 0; *got = 0; 1 }
    fn GetDefaultPrinterW(to: *mut u16, n: *mut u32) -> i32 { set_error(err::NOT_FOUND); 0 }
    fn GetDefaultPrinterA(to: *mut u8, n: *mut u32) -> i32 { set_error(err::NOT_FOUND); 0 }
    fn OpenPrinterW(n: *const u16, h: *mut usize, d: usize) -> i32 { set_error(1801); 0 }
    fn OpenPrinterA(n: *const u8, h: *mut usize, d: usize) -> i32 { set_error(1801); 0 }

    fn InitCommonControls() {}
    fn InitCommonControlsEx(p: usize) -> i32 { 1 }
    fn CreateStatusWindowW(style: u32, t: *const u16, p: usize, id: u32) -> usize { user::create(user::Create { ex: 0, class: user::Named::Text("msctls_statusbar32".into()), text: w(&wide(t)), style: style | WS_CHILD, x: 0, y: 0, w: 0, h: 0, parent: p, menu: id as usize, inst: 0, with: 0 }) }
    fn CreateStatusWindowA(style: u32, t: *const u8, p: usize, id: u32) -> usize { let t = convert::w0(&narrow(t)); CreateStatusWindowW(style, t.as_ptr(), p, id) }
    fn SetWindowSubclass(h: usize, f: Back, id: usize, data: usize) -> i32 {
        let Some((p, wide)) = user::w(h, |w| (w.proc, w.wide)) else { return 0 };
        let mut o = OVER.lock();
        if let Some(x) = o.0.iter_mut().find(|x| x.h == h && x.call == f && x.id == id) { x.data = data; return 1 }
        o.0.push(Over { h, call: f, id, data });
        if !o.1.iter().any(|x| x.0 == h) { o.1.push((h, p, wide)); drop(o); user::w(h, |w| { w.proc = first_over as *const () as usize; w.wide = true; }); }
        1
    }
    fn GetWindowSubclass(h: usize, f: Back, id: usize, data: *mut usize) -> i32 { match OVER.lock().0.iter().find(|x| x.h == h && x.call == f && x.id == id) { Some(x) => { if !data.is_null() { *data = x.data; } 1 } None => 0 } }
    fn RemoveWindowSubclass(h: usize, f: Back, id: usize) -> i32 { let mut o = OVER.lock(); let n = o.0.len(); o.0.retain(|x| !(x.h == h && x.call == f && x.id == id)); (o.0.len() != n) as i32 }
    fn DefSubclassProc(h: usize, m: u32, a: usize, b: isize) -> isize { let k = DEEP.with(|d| d.borrow().last().copied()).map_or(0, |k| k + 1); over(h, m, a, b, k) }
    fn DrawStatusTextW(d: usize, r: *const Rect, t: *const u16, f: u32) { let mut q = *r; let m = gdi::SetBkMode(d, 1); paint::text_in(d, &wide(t), &mut q, 0x24); gdi::SetBkMode(d, m); }
}
