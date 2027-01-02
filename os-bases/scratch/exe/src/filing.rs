//! What a program asks the shell to do with files: move, copy and delete them (into the desktop's Trash), open them, and say what they are: their picture,
//! what kind they are, what they're called.

use std::{collections::HashMap, fs, os::unix::fs::OpenOptionsExt, path::{Path, PathBuf}, sync::{Arc, Mutex}};

use crate::{file, gdi::{draw::{outline, Bits, Ink, Surf}, region}, k32, links, path, shell, user::{convert::put_most, dialog, images, look, res}, win::*};

// ---- moving, copying, deleting (SHFileOperation)
const MOVE: u32 = 1; const COPY: u32 = 2; const DELETE: u32 = 3; const RENAME: u32 = 4;
const EACH: u32 = 1; const QUIET: u32 = 4; const NEW_NAME: u32 = 8; const YES: u32 = 0x10; const UNDO: u32 = 0x40; const ONLY_FILES: u32 = 0x80; const NO_ERRORS: u32 = 0x400;
/// What went wrong, as the number that's given back; called off is one of them.
const OFF: u32 = 1223;

/// A list of names, each ended with 0 and all of them with another.
unsafe fn names(p: usize, two: bool) -> Vec<String> { let (mut at, mut out) = (p, Vec::new()); if p == 0 { return out } loop { let (t, n) = if two { let t = wide(at as _); let n = (k32::lstrlenW(at as _) as usize + 1) * 2; (t, n) } else { (narrow(at as _), libc::strlen(at as _) + 1) }; if t.is_empty() { return out } at += n; out.push(t); } }
/// Every file a name means: with * and ? in it that can be many.
fn meant(n: &str, only_files: bool) -> Vec<PathBuf> {
    let n = path::whole(n);
    let Some((folder, last)) = n.rsplit_once('\\').filter(|x| x.1.contains(['*', '?'])) else { return vec![path::real(&n)] };
    let mut v: Vec<PathBuf> = fs::read_dir(path::real(&format!("{folder}\\"))).into_iter().flatten().flatten().filter(|e| file::fits(&e.file_name().to_string_lossy(), last) && !(only_files && e.path().is_dir())).map(|e| e.path()).collect();
    v.sort();
    v
}
fn there(p: &Path) -> bool { p.symlink_metadata().is_ok() }
/// "name - Copy.txt", and with a number when that's there too.
fn free(p: &Path) -> PathBuf {
    let (stem, end) = (p.file_stem().unwrap_or_default().to_string_lossy().into_owned(), p.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default());
    (1..).map(|n| p.with_file_name(if n == 1 { format!("{stem} - Copy{end}") } else { format!("{stem} - Copy ({n}){end}") })).find(|p| !there(p)).unwrap_or_else(|| p.into())
}
fn copy_all(a: &Path, b: &Path) -> std::io::Result<()> {
    let m = a.symlink_metadata()?;
    if m.is_symlink() { let _ = fs::remove_file(b); return std::os::unix::fs::symlink(fs::read_link(a)?, b) }
    if !m.is_dir() { fs::copy(a, b)?; if let Ok(t) = m.modified() { let _ = fs::File::options().write(true).open(b).and_then(|f| f.set_modified(t)); } return Ok(()) }
    fs::create_dir_all(b)?;
    // (what's there is read first: a folder copied into itself would never end)
    let all: Vec<_> = fs::read_dir(a)?.collect::<Result<_, _>>()?;
    for e in all { if !b.starts_with(e.path()) { copy_all(&e.path(), &b.join(e.file_name()))?; } }
    Ok(())
}
fn gone(p: &Path) -> std::io::Result<()> { if p.symlink_metadata()?.is_dir() { fs::remove_dir_all(p) } else { fs::remove_file(p) } }

/// Into the desktop's Trash: asked of the desktop, which also works for a program in a box of its own. Where nobody answers, as the Trash specification says.
fn trash(p: &Path) -> bool {
    let asked = || -> zbus::Result<u32> {
        let c = zbus::blocking::Connection::session()?;
        let f = fs::OpenOptions::new().read(true).custom_flags(libc::O_PATH | libc::O_NOFOLLOW).open(p).map_err(|e| zbus::Error::Failure(e.to_string()))?;
        let t = zbus::blocking::Proxy::new(&c, "org.freedesktop.portal.Desktop", "/org/freedesktop/portal/desktop", "org.freedesktop.portal.Trash")?;
        t.call_method("TrashFile", &(zbus::zvariant::Fd::from(&f),))?.body().deserialize()
    };
    if matches!(asked(), Ok(1)) && !there(p) { return true }
    let data = std::env::var_os("XDG_DATA_HOME").filter(|h| !h.is_empty()).map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share"));
    let (files, info) = (data.join("Trash/files"), data.join("Trash/info"));
    if fs::create_dir_all(&files).and_then(|_| fs::create_dir_all(&info)).is_err() { return false }
    let Ok(whole) = p.parent().unwrap_or(Path::new("/")).canonicalize().map(|d| d.join(p.file_name().unwrap_or_default())) else { return false };
    let mut when = k32::Parts::default();
    unsafe { k32::GetLocalTime(&mut when); }
    let name = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let text = format!("[Trash Info]\nPath={}\nDeletionDate={:04}-{:02}-{:02}T{:02}:{:02}:{:02}\n", convert_path(&whole), when[0], when[1], when[3], when[4], when[5], when[6]);
    for n in 1..10000 {
        let name = if n == 1 { name.clone() } else { format!("{name}.{n}") };
        let note = info.join(format!("{name}.trashinfo"));
        // (making the note is what takes the name)
        match fs::OpenOptions::new().write(true).create_new(true).open(&note) { Ok(mut f) => { if std::io::Write::write_all(&mut f, text.as_bytes()).is_err() || there(&files.join(&name)) || fs::rename(p, files.join(&name)).is_err() { let _ = fs::remove_file(note); return false } return true } Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {} Err(_) => return false }
    }
    false
}
fn convert_path(p: &Path) -> String { use std::os::unix::ffi::OsStrExt; p.as_os_str().as_bytes().iter().map(|b| if b.is_ascii_alphanumeric() || b"/-._~".contains(b) { (*b as char).to_string() } else { format!("%{b:02X}") }).collect() }

fn named(p: &Path) -> String { p.file_name().unwrap_or_default().to_string_lossy().into_owned() }
unsafe fn work(owner: usize, what: u32, from: &[String], to: &[String], flags: u32) -> Result<(), u32> {
    let ask = |t: &str, k: u32| flags & (YES | QUIET) != 0 || dialog::say(owner, t, "", k) == 6;
    let all: Vec<(usize, PathBuf)> = from.iter().enumerate().flat_map(|(i, n)| meant(n, flags & ONLY_FILES != 0).into_iter().map(move |p| (i, p))).collect();
    if all.is_empty() { return if from.iter().any(|n| n.contains(['*', '?'])) { Ok(()) } else { Err(err::PARAMETER) } }
    if all.iter().any(|p| !there(&p.1)) { return Err(err::NOT_FOUND) }
    if what == DELETE {
        let many = if all.len() == 1 { format!("“{}”", named(&all[0].1)) } else { format!("these {} things", all.len()) };
        if flags & UNDO == 0 && !ask(&format!("Delete {many} for good? It won’t be in the Trash."), 0x34) { return Err(OFF) }
        let mut sure = false;
        for (_, p) in &all {
            if flags & UNDO != 0 {
                if trash(p) { continue }
                // (the Trash can't have it: only for good, and that's asked)
                if !sure && !ask(&format!("“{}” can’t go into the Trash. Delete it for good?", named(p)), 0x34) { return Err(OFF) }
                sure = true;
            }
            gone(p).map_err(|e| from_io(&e))?;
        }
        return Ok(())
    }
    if to.is_empty() { return Err(err::PARAMETER) }
    let first = path::real(&path::whole(&to[0]));
    // Into a folder, or under a name of its own: each, or the only one when nothing's there under that name.
    let each = flags & EACH != 0 && to.len() == all.len();
    let inside = !each && what != RENAME && (first.is_dir() || all.len() > 1 || to[0].ends_with(['\\', '/']));
    if inside { fs::create_dir_all(&first).map_err(|e| from_io(&e))?; }
    for (i, a) in &all {
        let mut b = if each { path::real(&path::whole(&to[*i])) } else if inside { first.join(a.file_name().unwrap_or_default()) } else { first.clone() };
        if let Some(d) = b.parent() { if what != RENAME { let _ = fs::create_dir_all(d); } }
        let same = a == &b;
        if what == COPY && b.starts_with(a) && !same { return Err(err::PARAMETER) }
        if same && what != COPY { continue }
        if there(&b) {
            if flags & NEW_NAME != 0 || same { b = free(&b); }
            else if what == RENAME { return Err(err::ALREADY) }
            else if !(a.is_dir() && b.is_dir()) { if !ask(&format!("“{}” is there already. Take the new one instead?", named(&b)), 0x24) { return Err(OFF) } if a.is_dir() != b.is_dir() { gone(&b).map_err(|e| from_io(&e))?; } }
        }
        let done = if what == COPY { copy_all(a, &b) } else { match fs::rename(a, &b) { Ok(()) => Ok(()), Err(e) if matches!(e.raw_os_error(), Some(libc::EXDEV | libc::ENOTEMPTY | libc::EEXIST)) && what == MOVE => copy_all(a, &b).and_then(|_| gone(a)), Err(e) => Err(e) } };
        done.map_err(|e| from_io(&e))?;
    }
    Ok(())
}
/// SHFILEOPSTRUCT: who asks 0, what 8, from 16, to 24, how 32, whether it was called off 36, what was renamed 40.
unsafe fn operation(p: *mut u8, two: bool) -> i32 {
    let q = |o: usize| *(p.add(o) as *const usize);
    let (owner, what, flags) = (q(0), *(p.add(8) as *const u32), *(p.add(32) as *const u16) as u32);
    *(p.add(36) as *mut i32) = 0;
    *(p.add(40) as *mut usize) = 0;
    match work(owner, what, &names(q(16), two), &names(q(24), two), flags) {
        Ok(()) => 0,
        Err(OFF) => { *(p.add(36) as *mut i32) = 1; OFF as i32 }
        Err(e) => { if flags & (NO_ERRORS | QUIET) == 0 { dialog::say(owner, &format!("That didn’t work: {}", k32::words(e)), "", 0x10); } e as i32 }
    }
}

// ---- what a file is (SHGetFileInfo)
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
enum Looks { Folder, Drive, Program, Kind(String), Own(PathBuf) }
fn looks(p: &Path, whole: &str, folder: bool, real: bool) -> Looks {
    if whole.len() <= 3 && whole[1..].starts_with(':') { return Looks::Drive }
    if folder { return Looks::Folder }
    let end = whole.rsplit('\\').next().and_then(|n| n.rsplit_once('.')).map_or(String::new(), |e| e.1.to_lowercase());
    match end.as_str() { "exe" | "ico" | "scr" if real => Looks::Own(p.into()), "exe" | "com" | "scr" | "bat" | "cmd" | "msi" => Looks::Program, _ => Looks::Kind(end) }
}
/// A picture for it at a size: a file's own, or one drawn the desktop's way.
fn picture(l: &Looks, n: i32) -> Arc<Bits> {
    if let Looks::Own(p) = l { if let Some(b) = res::picture_of(p, 0, n) { return b } }
    let b = Arc::new(Bits::screen(n, n));
    let s = Surf { clip: region::of(b.rect()), bits: b.clone(), x: 0, y: 0, seen: None };
    let k = n as f64 / 32.0;
    let p = |v: &[(f64, f64)]| vec![v.iter().map(|p| (p.0 * k, p.1 * k)).collect::<Vec<_>>()];
    let fill = |v: &[(f64, f64)], c: u32| { s.shape(&outline(&p(v), true, 1.6 * k, true), true, true, &Ink::Solid(c), 13); s.shape(&p(v), true, true, &Ink::Solid(c), 13); };
    match l {
        Looks::Folder => { fill(&[(4.0, 8.0), (13.0, 8.0), (16.0, 11.0), (28.0, 11.0), (28.0, 25.0), (4.0, 25.0)], 0xd79a2b); fill(&[(4.0, 13.5), (28.0, 13.5), (28.0, 25.5), (4.0, 25.5)], 0xf2c04d); }
        Looks::Drive => { fill(&[(5.0, 11.0), (27.0, 11.0), (28.0, 22.0), (4.0, 22.0)], 0x8a8f98); fill(&[(23.0, 18.0), (25.0, 18.0), (25.0, 19.0), (23.0, 19.0)], 0x5ad27a); }
        Looks::Program | Looks::Own(_) => { fill(&[(5.0, 6.0), (27.0, 6.0), (27.0, 26.0), (5.0, 26.0)], 0x5a6270); fill(&[(6.0, 12.0), (26.0, 12.0), (26.0, 25.0), (6.0, 25.0)], 0xe9ebef); }
        Looks::Kind(_) => { fill(&[(8.0, 4.0), (19.0, 4.0), (25.0, 10.0), (25.0, 28.0), (8.0, 28.0)], 0xe9ebef); for y in [14.0, 18.0, 22.0] { s.stroke(&p(&[(12.0, y), (21.0, y)]), false, 1.6 * k, 0x8a8f98, 13); } }
    }
    opaque(&b);
    b
}
/// What was drawn on nothing: a dot that has any color is there.
fn opaque(b: &Bits) { for y in 0..b.h { for x in 0..b.w { let v = b.get(x, y); if v & 0xffffff != 0 { b.set(x, y, v | 0xff00_0000); } } } }
/// The list of pictures every program shares: big and small, in the same order.
static SHARED: Mutex<Option<(usize, usize, HashMap<Looks, i32>)>> = Mutex::new(None);
fn shared(l: &Looks) -> (usize, usize, i32) {
    let mut s = SHARED.lock().unwrap();
    let (big, small, known) = s.get_or_insert_with(|| (images::new(look::scaled(32)), images::new(look::scaled(16)), HashMap::new()));
    if let Some(i) = known.get(l) { return (*big, *small, *i) }
    // (kinds all have the same picture: one is enough)
    let same = if let Looks::Kind(_) = l { Looks::Kind(String::new()) } else { l.clone() };
    let i = if let Some(i) = known.get(&same) { *i } else { images::put(*big, picture(&same, look::scaled(32))); images::put(*small, picture(&same, look::scaled(16))) };
    known.insert(same, i);
    known.insert(l.clone(), i);
    (*big, *small, i)
}
fn kind_name(l: &Looks, whole: &str) -> String {
    let end = whole.rsplit('\\').next().and_then(|n| n.rsplit_once('.')).map_or(String::new(), |e| e.1.to_uppercase());
    match l { Looks::Folder => "File folder".into(), Looks::Drive => "Local Disk".into(), _ if matches!(end.as_str(), "EXE" | "COM" | "SCR") => "Application".into(), Looks::Kind(_) if end == "TXT" => "Text Document".into(), _ if end == "LNK" => "Shortcut".into(), _ if end.is_empty() => "File".into(), _ => format!("{end} File") }
}
/// SHFILEINFO: an icon, its number in the shared list, what may be done with it, its name, and its kind.
unsafe fn info(said: usize, attributes: u32, to: *mut u8, flags: u32, two: bool) -> usize {
    let whole = if flags & 8 != 0 { match links::path_of(said) { Some(t) => t, None => return 0 } } else { let t = if two { wide(said as _) } else { narrow(said as _) }; if t.is_empty() { path::here() } else { path::whole(&t) } };
    let p = path::real(&whole);
    let guess = flags & 0x10 != 0;
    if !guess && !there(&p) { return 0 }
    // (what kind of program: "PE" and the version of Windows it's for, and whether it has windows)
    if flags & 0x2000 != 0 { return match crate::pe::Pe::read(fs::read(&p).unwrap_or_default()) { Ok(e) => if e.windows() { 0x0400_0000 | 0x4550 } else { 0x4550 }, Err(_) => 0 } }
    let l = looks(&p, &whole, if guess { attributes & 0x10 != 0 } else { p.is_dir() }, !guess);
    if to.is_null() && flags & 0x4000 == 0 { return 0 }
    let small = flags & 1 != 0;
    let (big_list, small_list, at) = if flags & 0x4100 != 0 { shared(&l) } else { (0, 0, 0) };
    if !to.is_null() {
        if flags & 0x100 != 0 { *(to as *mut usize) = res::from_bits(picture(&l, look::scaled(if small { 16 } else { 32 }))); }
        if flags & 0x4100 != 0 { *(to.add(8) as *mut i32) = at; }
        if flags & 0x800 != 0 { *(to.add(12) as *mut u32) = 0x4000_0177 | if matches!(l, Looks::Folder | Looks::Drive) { 0x3000_0000 } else { 0 }; }
        let name = if matches!(l, Looks::Drive) { format!("Local Disk ({})", &whole[..2]) } else { whole.rsplit('\\').next().unwrap_or("").to_string() };
        let name = if flags & 0x1000 != 0 { whole.clone() } else { name };
        if flags & 0x1200 != 0 { if two { put_most(&w(&name), to.add(16) as *mut u16, 260, true); } else { put_most(name.as_bytes(), to.add(16), 260, true); } }
        if flags & 0x400 != 0 { let k = kind_name(&l, &whole); if two { put_most(&w(&k), to.add(16 + 520) as *mut u16, 80, true); } else { put_most(k.as_bytes(), to.add(16 + 260), 80, true); } }
    }
    if flags & 0x4000 != 0 { if small { small_list } else { big_list } } else { 1 }
}

/// Icons of a program file, from the n-th on: into two lists, as many as are wanted. With -1 only how many there are.
unsafe fn icons(f: &str, n: i32, big: *mut u8, small: *mut u8, many: u32, each: usize) -> u32 {
    let p = path::real(&path::whole(f.trim_matches('"')));
    let all = res::pictures_in(&p);
    if n == -1 && big.is_null() && small.is_null() { return all as u32 }
    let mut got = 0;
    for i in 0..many as i32 {
        let k = if n < 0 { n } else { n + i };
        if n < 0 && i > 0 || n >= 0 && k >= all as i32 { break }
        let mut any = false;
        for (to, z) in [(big, 32), (small, 16)] { if to.is_null() { continue } let h = res::picture_of(&p, k, look::scaled(z)).map_or(0, res::from_bits); any |= h != 0; if each == 4 { *(to as *mut u32).add(i as usize) = h as u32; } else { *(to as *mut usize).add(i as usize) = h; } }
        got += any as u32;
    }
    got
}

// ---- opening (ShellExecuteEx)
/// SHELLEXECUTEINFO: how 4, who asks 8, what to do 16, with what 24, its arguments 32, where 40, what came of it 56, and the program that runs 104.
unsafe fn execute(p: *mut u8, two: bool) -> i32 {
    let q = |o: usize| *(p.add(o) as *const usize);
    let t = |v: usize| if v == 0 { String::new() } else if two { wide(v as _) } else { narrow(v as _) };
    let (how, verb) = (*(p.add(4) as *const u32), t(q(16)).to_lowercase());
    let what = if how & 12 == 4 { links::path_of(q(64)).unwrap_or_default() } else { t(q(24)) };
    let (with, folder) = (t(q(32)), t(q(40)));
    *(p.add(104) as *mut usize) = 0;
    let quiet = how & 0x400 != 0;
    let mut child = 0;
    let r = if matches!(verb.as_str(), "" | "open" | "runas" | "explore") { crate::access::raised(verb == "runas", || shell::open(&what, &with, &folder, Some(&mut child))) } else { 31 };
    *(p.add(56) as *mut usize) = r as usize;
    if r > 32 { if how & 0x40 != 0 { *(p.add(104) as *mut usize) = child; } else if child != 0 { k32::CloseHandle(child); } return 1 }
    let e = match r { 2 => err::NOT_FOUND, 3 => err::PATH, 5 => err::DENIED, 31 => 1155, e => e as u32 };
    if !quiet { dialog::say(q(8), &format!("“{what}” didn’t open: {}", if e == 1155 { "nothing here knows how to do that with it.".into() } else { k32::words(e) }), "", 0x10); }
    set_error(e);
    0
}

fn copied(a: &str, b: &str, flags: u32) -> i32 {
    let (a, b) = (path::real(a), path::real(b));
    if flags & 1 != 0 && there(&b) { set_error(err::EXISTS); return 0 }
    ok(copy_all(&a, &b))
}

win! {
    fn SHFileOperationW(p: *mut u8) -> i32 { operation(p, true) }
    fn SHFileOperationA(p: *mut u8) -> i32 { operation(p, false) }
    fn SHFreeNameMappings(h: usize) {}
    fn SHGetFileInfoW(f: usize, a: u32, to: *mut u8, n: u32, flags: u32) -> usize { info(f, a, to, flags, true) }
    fn SHGetFileInfoA(f: usize, a: u32, to: *mut u8, n: u32, flags: u32) -> usize { info(f, a, to, flags, false) }
    fn ExtractIconExW(f: *const u16, n: i32, big: *mut u8, small: *mut u8, many: u32) -> u32 { icons(&wide(f), n, big, small, many, crate::com::long()) }
    fn ExtractIconExA(f: *const u8, n: i32, big: *mut u8, small: *mut u8, many: u32) -> u32 { icons(&narrow(f), n, big, small, many, crate::com::long()) }
    fn ExtractIconW(m: usize, f: *const u16, n: u32) -> usize { let p = path::real(&path::whole(&wide(f))); if n == u32::MAX { return res::pictures_in(&p) } res::picture_of(&p, n as i32, look::scaled(32)).map_or(0, res::from_bits) }
    fn ExtractIconA(m: usize, f: *const u8, n: u32) -> usize { let p = path::real(&path::whole(&narrow(f))); if n == u32::MAX { return res::pictures_in(&p) } res::picture_of(&p, n as i32, look::scaled(32)).map_or(0, res::from_bits) }
    fn ShellExecuteExW(p: *mut u8) -> i32 { execute(p, true) }
    fn ShellExecuteExA(p: *mut u8) -> i32 { execute(p, false) }
    fn SHGetSpecialFolderPathW(h: usize, to: *mut u16, k: i32, make: i32) -> i32 { match crate::last::folder(k as u32 & 0xff, 0) { Some(t) => { if make != 0 { let _ = fs::create_dir_all(path::real(&t)); } put_most(&w(&t), to, 260, true); 1 } None => 0 } }
    fn SHGetSpecialFolderPathA(h: usize, to: *mut u8, k: i32, make: i32) -> i32 { match crate::last::folder(k as u32 & 0xff, 0) { Some(t) => { if make != 0 { let _ = fs::create_dir_all(path::real(&t)); } put_most(t.as_bytes(), to, 260, true); 1 } None => 0 } }
    fn SHCreateDirectoryExW(h: usize, n: *const u16, sec: usize) -> i32 { let p = path::real(&path::whole(&wide(n))); if p.is_dir() { return err::ALREADY as i32 } match fs::create_dir_all(p) { Ok(()) => 0, Err(e) => from_io(&e) as i32 } }
    fn CopyFileExW(a: *const u16, b: *const u16, told: Back, with: usize, off: usize, f: u32) -> i32 { copied(&wide(a), &wide(b), f) }
    fn CopyFileExA(a: *const u8, b: *const u8, told: Back, with: usize, off: usize, f: u32) -> i32 { copied(&narrow(a), &narrow(b), f) }
    // (rights and accounts of the whole PC are for who looks after it: an ordinary person's program is told no)
    fn LsaOpenPolicy(pc: usize, a: usize, access: u32, out: *mut usize) -> i32 { *out = 0; 0xc000_0022u32 as i32 }
    fn LsaClose(h: usize) -> i32 { 0xc000_0008u32 as i32 }
    fn LsaAddAccountRights(h: usize, who: usize, rights: usize, n: u32) -> i32 { 0xc000_0008u32 as i32 }
    fn LookupAccountNameW(pc: usize, n: *const u16, sid: usize, sn: *mut u32, d: *mut u16, dn: *mut u32, k: *mut u32) -> i32 { set_error(1332); 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_file_is_by_its_name() {
        let p = Path::new("/x");
        for (n, folder, k) in [("C:\\", true, "Local Disk"), ("C:\\a", true, "File folder"), ("C:\\a.TXT", false, "Text Document"), ("C:\\a.b\\c", false, "File"), ("C:\\x.exe", false, "Application"), ("C:\\x.zip", false, "ZIP File")] { assert_eq!(kind_name(&looks(p, n, folder, false), n), k, "{n}"); }
    }

    #[test]
    fn a_copy_gets_a_name_nobody_has() {
        let d = std::env::temp_dir().join(format!("bh-names-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("a.txt"), "x").unwrap();
        assert_eq!(free(&d.join("a.txt")), d.join("a - Copy.txt"));
        fs::write(d.join("a - Copy.txt"), "x").unwrap();
        assert_eq!(free(&d.join("a.txt")), d.join("a - Copy (2).txt"));
        // a folder into itself comes to an end
        copy_all(&d, &d.join("in")).unwrap();
        assert!(d.join("in/a.txt").is_file() && !d.join("in/in").exists());
        fs::remove_dir_all(d).unwrap();
    }
}
