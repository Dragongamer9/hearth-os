//! Shortcuts (.lnk files), and the lists of ids that Windows' shell names files and folders by. A shortcut is made by an installer with an object of Windows'
//! (ShellLink) and written as Microsoft's [MS-SHLLINK] says. One that goes into the Start menu is also put into the desktop's own Start: with its picture,
//! found by search, and gone again when the program takes its shortcut away.

use std::{path::{Path, PathBuf}, sync::Mutex};

use crate::{com::{self, Guid, Hr, Maker, ARGUMENT, FAIL, NO, NOT_FOUND, OK, POINTER}, facts::{IID_IPersist, IID_IPersistFile, IID_IShellLinkA, IID_IShellLinkW, ShellLink}, path, user::{convert::put_most, res}, win::*};


#[derive(Clone, Default, PartialEq, Debug)]
struct Link { to: String, said: String, folder: String, with: String, icon: String, number: i32, show: u32, keys: u16 }

// ---- the file
const HEAD: usize = 76;
const ID: [u8; 16] = [1, 0x14, 2, 0, 0, 0, 0, 0, 0xc0, 0, 0, 0, 0, 0, 0, 0x46];
impl Link {
    fn bytes(&self) -> Vec<u8> {
        let texts = [(0x04, &self.said), (0x10, &self.folder), (0x20, &self.with), (0x40, &self.icon)];
        let flags = 0x80 | if self.to.is_empty() { 0 } else { 2 } | texts.iter().filter(|t| !t.1.is_empty()).map(|t| t.0).sum::<u32>();
        let mut v = (HEAD as u32).to_le_bytes().to_vec();
        v.extend(ID);
        v.extend(flags.to_le_bytes());
        v.extend(0x20u32.to_le_bytes());
        v.extend([0; 28]);
        v.extend(self.number.to_le_bytes());
        v.extend(self.show.max(1).to_le_bytes());
        v.extend(self.keys.to_le_bytes());
        v.extend([0; 10]);
        if !self.to.is_empty() {
            // Where it leads: on a fixed disk without a name, once in bytes and once in wide letters, each with nothing added to it.
            let (a, u): (Vec<u8>, Vec<u8>) = (self.to.bytes().chain([0]).collect(), w(&self.to).into_iter().chain([0]).flat_map(u16::to_le_bytes).collect());
            let (disk, path) = (36, 36 + 17);
            let end = path + a.len();
            let wide = end + 1;
            let size = wide + u.len() + 2;
            for x in [size, 36, 1, disk, path, 0, end, wide, wide + u.len()] { v.extend((x as u32).to_le_bytes()); }
            for x in [17u32, 3, 0, 16] { v.extend(x.to_le_bytes()); }
            v.push(0);
            v.extend(a);
            v.push(0);
            v.extend(u);
            v.extend([0, 0]);
        }
        for (_, t) in texts.iter().filter(|t| !t.1.is_empty()) { let t = w(t); v.extend((t.len() as u16).to_le_bytes()); v.extend(t.iter().flat_map(|c| c.to_le_bytes())); }
        v.extend([0; 4]);
        v
    }
    fn read(v: &[u8]) -> Option<Link> {
        let two = |o: usize| Some(u16::from_le_bytes(v.get(o..o + 2)?.try_into().ok()?));
        let four = |o: usize| Some(u32::from_le_bytes(v.get(o..o + 4)?.try_into().ok()?));
        if four(0)? as usize != HEAD || v.get(4..20)? != ID { return None }
        let flags = four(20)?;
        let mut l = Link { number: four(56)? as i32, show: four(60)?, keys: two(64)?, ..Link::default() };
        let mut at = HEAD;
        if flags & 1 != 0 { at += 2 + two(at)? as usize; }
        if flags & 2 != 0 {
            let size = four(at)? as usize;
            if four(at + 8)? & 1 != 0 {
                let narrow = |o: usize| { let t = v.get(at + o..)?; Some(String::from_utf8_lossy(&t[..t.iter().position(|c| *c == 0)?]).into_owned()) };
                let wide = |o: usize| { let t: Vec<u16> = v.get(at + o..)?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect(); Some(String::from_utf16_lossy(&t)) };
                l.to = if four(at + 4)? >= 36 { wide(four(at + 28)? as usize)? + &wide(four(at + 32)? as usize)? } else { narrow(four(at + 16)? as usize)? + &narrow(four(at + 24)? as usize)? };
            }
            at += size.max(4);
        }
        for (bit, which) in [(4, 0), (8, 9), (0x10, 1), (0x20, 2), (0x40, 3)] {
            if flags & bit == 0 { continue }
            let n = two(at)? as usize;
            let t = if flags & 0x80 != 0 { let b = v.get(at + 2..at + 2 + n * 2)?; at += 2 + n * 2; String::from_utf16_lossy(&b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()) } else { let b = v.get(at + 2..at + 2 + n)?; at += 2 + n; String::from_utf8_lossy(b).into_owned() };
            match which { 0 => l.said = t, 1 => l.folder = t, 2 => l.with = t, 3 => l.icon = t, _ => {} }
        }
        Some(l)
    }
}

// ---- in the desktop's Start
fn data() -> PathBuf { std::env::var_os("XDG_DATA_HOME").filter(|h| !h.is_empty()).map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share")) }
const MARK: &str = "X-Brackhorn-Shortcut=";
/// One thing of an Exec line, as the desktop entry specification wants it.
fn quoted(t: &str) -> String { let mut o = String::from("\""); for c in t.chars() { if matches!(c, '"' | '`' | '$' | '\\') { o.push_str("\\\\"); if c == '\\' { o.push_str("\\\\"); continue } } if c == '%' { o.push('%'); } if !c.is_control() { o.push(c); } } o + "\"" }
/// The entry for a shortcut: what it's called on disk, and what's in it.
fn entry(l: &Link, file: &Path, icon: &str, id: &str, space: &Path) -> String {
    let name: String = file.file_stem().unwrap_or_default().to_string_lossy().chars().filter(|c| !c.is_control()).collect();
    let mut line = format!("env {} {}", quoted(&format!("BRACKHORN_SPACE={}", space.display())), quoted(&format!("BRACKHORN_APP_ID={id}")));
    line.push_str(&format!(" brackhorn-exe {}", quoted(&path::real(&l.to).display().to_string())));
    for a in crate::run::apart(&l.with) { line.push(' '); line.push_str(&quoted(&a)); }
    let said: String = l.said.chars().filter(|c| !c.is_control()).collect();
    format!("[Desktop Entry]\nType=Application\nName={name}\n{}Exec={line}\nIcon={icon}\nStartupWMClass={id}\n{}{MARK}{}\n", if said.is_empty() { String::new() } else { format!("Comment={said}\n") }, if name.to_lowercase().starts_with("uninstall") { "NoDisplay=true\n" } else { "" }, file.display())
}
fn entries() -> Vec<(PathBuf, String)> { std::fs::read_dir(data().join("applications")).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("windows."))).filter_map(|p| { let t = std::fs::read_to_string(&p).ok()?; Some((p, t)) }).collect() }
fn belongs(t: &str, file: &Path) -> bool { t.lines().any(|l| l.strip_prefix(MARK) == Some(&*file.to_string_lossy())) }
fn into_start(l: &Link, whole: &str, file: &Path) {
    if !whole.to_lowercase().contains("\\start menu\\") || !l.to.to_lowercase().ends_with(".exe") { return }
    let slug = |t: &str| t.to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).collect::<String>();
    let exe = l.to.rsplit('\\').next().unwrap_or("");
    let mut id = format!("windows.{}", exe[..exe.len() - 4].to_lowercase().replace(' ', "-"));
    let all = entries();
    // (several shortcuts to the same program: each is one of its own. An entry that was only there for a program's picture gives way)
    if all.iter().any(|(p, t)| p.file_stem().is_some_and(|n| *n == *id) && t.contains(MARK) && !belongs(t, file)) { id = format!("{id}-{}", slug(&file.file_stem().unwrap_or_default().to_string_lossy())); }
    let (apps, pics) = (data().join("applications"), data().join("brackhorn/windows/icons"));
    let _ = (std::fs::create_dir_all(&apps), std::fs::create_dir_all(&pics));
    let pic = pics.join(format!("{id}.png"));
    let from = if l.icon.is_empty() { &l.to } else { &l.icon };
    let icon = if res::icon_to_file(&path::real(from), l.number, &pic) { pic.display().to_string() } else { "application-x-executable".into() };
    let space = path::real("C:\\").parent().map(PathBuf::from).unwrap_or_default();
    let (to, tmp) = (apps.join(format!("{id}.desktop")), apps.join(format!(".{id}.new")));
    if std::fs::write(&tmp, entry(l, file, &icon, &id, &space)).is_ok() { let _ = std::fs::rename(tmp, to); }
}
/// A file was deleted: if it was a shortcut in Start, it's gone from there too.
pub fn gone(file: &Path) { if file.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk")) { for (p, t) in entries() { if belongs(&t, file) { let _ = std::fs::remove_file(p); } } } }

// ---- the object
struct Shortcut { is: Mutex<Link>, file: Mutex<(String, bool)> }
impl Shortcut { fn change(&self, f: impl FnOnce(&mut Link)) -> Hr { f(&mut self.is.lock().unwrap()); self.file.lock().unwrap().1 = true; OK } fn get<T>(&self, f: impl FnOnce(&Link) -> T) -> T { f(&self.is.lock().unwrap()) } }
unsafe fn out_w(t: &str, to: *mut u16, n: i32) -> Hr { if to.is_null() || n <= 0 { return ARGUMENT } put_most(&w(t), to, n as usize, true); OK }
unsafe fn out_a(t: &str, to: *mut u8, n: i32) -> Hr { if to.is_null() || n <= 0 { return ARGUMENT } put_most(t.as_bytes(), to, n as usize, true); OK }
/// (S_FALSE when it leads nowhere, as its page says)
fn or_no(t: &str, r: Hr) -> Hr { if r == OK && t.is_empty() { NO } else { r } }
unsafe fn ids_out(t: &str, out: *mut usize) -> Hr { if out.is_null() { return POINTER } *out = if t.is_empty() { 0 } else { ids(t) }; if t.is_empty() { NO } else { OK } }

macro_rules! link_face { ($name:ident, $id:ident, $c:ty, $text:ident, $give:ident) => { face! { $name for Shortcut: [$id] {
    fn GetPath(me, to: *mut $c, n: i32, found: usize, how: u32) -> Hr { let t = me.get(|l| l.to.clone()); or_no(&t, $give(&t, to, n)) }
    fn GetIDList(me, out: *mut usize) -> Hr { ids_out(&me.get(|l| l.to.clone()), out) }
    fn SetIDList(me, p: usize) -> Hr { match path_of(p) { Some(t) => me.change(|l| l.to = t), None => ARGUMENT } }
    fn GetDescription(me, to: *mut $c, n: i32) -> Hr { $give(&me.get(|l| l.said.clone()), to, n) }
    fn SetDescription(me, t: *const $c) -> Hr { let t = $text(t); me.change(|l| l.said = t) }
    fn GetWorkingDirectory(me, to: *mut $c, n: i32) -> Hr { $give(&me.get(|l| l.folder.clone()), to, n) }
    fn SetWorkingDirectory(me, t: *const $c) -> Hr { let t = $text(t); me.change(|l| l.folder = t) }
    fn GetArguments(me, to: *mut $c, n: i32) -> Hr { $give(&me.get(|l| l.with.clone()), to, n) }
    fn SetArguments(me, t: *const $c) -> Hr { let t = $text(t); me.change(|l| l.with = t) }
    fn GetHotkey(me, k: *mut u16) -> Hr { *k = me.get(|l| l.keys); OK }
    fn SetHotkey(me, k: u16) -> Hr { me.change(|l| l.keys = k) }
    fn GetShowCmd(me, k: *mut i32) -> Hr { *k = me.get(|l| l.show.max(1)) as i32; OK }
    fn SetShowCmd(me, k: i32) -> Hr { me.change(|l| l.show = k as u32) }
    fn GetIconLocation(me, to: *mut $c, n: i32, k: *mut i32) -> Hr { *k = me.get(|l| l.number); $give(&me.get(|l| l.icon.clone()), to, n) }
    fn SetIconLocation(me, t: *const $c, k: i32) -> Hr { let t = $text(t); me.change(|l| { l.icon = t; l.number = k; }) }
    fn SetRelativePath(me, t: *const $c, zero: u32) -> Hr { OK }
    fn Resolve(me, h: usize, f: u32) -> Hr { let t = me.get(|l| l.to.clone()); if !t.is_empty() && path::real(&t).exists() { OK } else { NO } }
    fn SetPath(me, t: *const $c) -> Hr { let t = $text(t); let t = path::whole(t.trim_matches('"')); me.change(|l| l.to = t) }
} } } }
link_face!(WIDE, IID_IShellLinkW, u16, wide, out_w);
link_face!(NARROW, IID_IShellLinkA, u8, narrow, out_a);
face! { FILE for Shortcut: [IID_IPersistFile, IID_IPersist] {
    fn GetClassID(me, id: *mut Guid) -> Hr { *id = ShellLink; OK }
    fn IsDirty(me) -> Hr { if me.file.lock().unwrap().1 { OK } else { NO } }
    fn Load(me, t: *const u16, how: u32) -> Hr {
        let t = path::whole(&wide(t));
        let Ok(v) = std::fs::read(path::real(&t)) else { return com::bad(0x8007_0002) };
        let Some(l) = Link::read(&v) else { return FAIL };
        *me.is.lock().unwrap() = l;
        *me.file.lock().unwrap() = (t, false);
        OK
    }
    fn Save(me, t: *const u16, keep: i32) -> Hr {
        let t = if t.is_null() { me.file.lock().unwrap().0.clone() } else { path::whole(&wide(t)) };
        if t.is_empty() { return ARGUMENT }
        let (l, file) = (me.get(Link::clone), path::real(&t));
        if let Err(e) = std::fs::write(&file, l.bytes()) { return com::bad(0x8007_0000 | from_io(&e)) }
        into_start(&l, &t, &file);
        if keep != 0 { *me.file.lock().unwrap() = (t, false); }
        OK
    }
    fn SaveCompleted(me, t: *const u16) -> Hr { OK }
    fn GetCurFile(me, out: *mut usize) -> Hr { let t = me.file.lock().unwrap().0.clone(); *out = com::keep_text(if t.is_empty() { "*.lnk" } else { &t }); if t.is_empty() { NO } else { OK } }
} }
unsafe fn make(iid: *const Guid, out: *mut usize) -> Hr { com::hand(Shortcut { is: Mutex::new(Link::default()), file: Mutex::new((String::new(), false)) }, [&WIDE, &NARROW, &FILE], iid, out) }
pub fn class(c: &Guid) -> Option<Maker> { (*c == ShellLink).then_some(make as Maker) }
#[cfg(test)]
pub fn tables() -> Vec<(&'static [&'static str], &'static com::Table)> { let mut v: Vec<(&'static [&'static str], &'static com::Table)> = vec![(&[], &WIDE), (&[], &NARROW), (&[], &FILE)]; v.extend(crate::user::drop::tables()); v }

// ---- lists of ids (ITEMIDLIST): what's in them is whoever made them's own business. Ours have one thing in them, a path, and then the empty one that ends them.
const OURS: [u8; 4] = *b"BHpa";
pub unsafe fn ids(t: &str) -> usize { let p: Vec<u8> = w(t).into_iter().chain([0]).flat_map(u16::to_le_bytes).collect(); let mut v = ((p.len() + 6) as u16).to_le_bytes().to_vec(); v.extend(OURS); v.extend(p); v.extend([0, 0]); com::keep_bytes(&v) }
pub unsafe fn path_of(p: usize) -> Option<String> { if p == 0 || *((p + 2) as *const [u8; 4]) != OURS { return None } Some(wide((p + 6) as _)) }
unsafe fn place(k: i32, out: *mut usize) -> Hr { if out.is_null() { return POINTER } *out = 0; match crate::last::folder(k as u32 & 0xff, 0) { Some(t) => { let _ = std::fs::create_dir_all(path::real(&t)); *out = ids(&t); OK } None => NOT_FOUND } }

win! {
    fn SHGetPathFromIDListW(p: usize, to: *mut u16) -> i32 { match path_of(p) { Some(t) => { put_most(&w(&t), to, 260, true); 1 } None => { if !to.is_null() { *to = 0; } 0 } } }
    fn SHGetPathFromIDListA(p: usize, to: *mut u8) -> i32 { match path_of(p) { Some(t) => { put_most(t.as_bytes(), to, 260, true); 1 } None => { if !to.is_null() { *to = 0; } 0 } } }
    fn SHGetSpecialFolderLocation(h: usize, k: i32, out: *mut usize) -> Hr { place(k, out) }
    fn SHGetFolderLocation(h: usize, k: i32, token: usize, zero: u32, out: *mut usize) -> Hr { place(k, out) }
    fn ILFree(p: usize) { com::CoTaskMemFree(p) }
    fn SHGetMalloc(out: *mut usize) -> Hr { com::CoGetMalloc(1, out) }
    // (the desktop sees by itself what changed)
    fn SHChangeNotify(what: i32, how: u32, a: usize, b: usize) {}
    // A program may ask for the PC to restart when it's done. That's for who sits at it to say: it's told that it isn't allowed to.
    fn ExitWindowsEx(how: u32, why: u32) -> i32 { set_error(1314); 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shortcut_is_read_as_it_was_written() {
        let l = Link { to: "C:\\Program Files\\Café\\it.exe".into(), said: "Opens it".into(), folder: "C:\\Program Files\\Café".into(), with: "-x \"a b\"".into(), icon: "C:\\x.ico".into(), number: -3, show: 3, keys: 0x341 };
        assert_eq!(Link::read(&l.bytes()), Some(l.clone()));
        let only = Link { to: "D:\\a.exe".into(), show: 1, ..Link::default() };
        let b = only.bytes();
        assert_eq!(Link::read(&b), Some(only));
        // (cut anywhere it's no shortcut, or less of one, but never more than is there)
        for n in 0..b.len() { let _ = Link::read(&b[..n]); }
        let b = l.bytes();
        for n in 0..b.len() { let _ = Link::read(&b[..n]); }
    }

    #[test]
    fn a_line_of_an_entry_says_exactly_what_it_should() { assert_eq!(quoted("a b"), "\"a b\""); assert_eq!(quoted("50%"), "\"50%%\""); assert_eq!(quoted("$x\\"), "\"\\\\$x\\\\\\\\\""); }
}
