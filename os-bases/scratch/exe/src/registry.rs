//! The registry: what programs write down about themselves. Each program space has its own, in two files anybody can read, written the way Windows'
//! own .reg files are: registry/user.reg is the person's part (HKEY_CURRENT_USER), registry/machine.reg the rest. Each is written whole and put in place
//! at once, the one before it is kept (registry/before), and one that couldn't be read is put aside (registry/damaged), never written over.

use std::{collections::BTreeMap, os::{fd::AsRawFd, unix::fs::MetadataExt}, path::{Path, PathBuf}, sync::Mutex};

use crate::{facts, access, k32, path, win::*};

const MACHINE: &str = "HKEY_LOCAL_MACHINE";
const USER: &str = "HKEY_CURRENT_USER";
const CLASSES: &str = "HKEY_CLASSES_ROOT";
const USERS: &str = "HKEY_USERS";
const CONFIG: &str = "HKEY_CURRENT_CONFIG";

#[derive(Clone, PartialEq, Debug)]
struct Is { name: String, kind: u32, data: Vec<u8> }
#[derive(Clone, Default, PartialEq, Debug)]
struct Key { name: String, values: BTreeMap<String, Is>, keys: BTreeMap<String, Key> }

impl Key {
    fn at(&self, p: &str) -> Option<&Key> { p.split('\\').filter(|s| !s.is_empty()).try_fold(self, |k, n| k.keys.get(&n.to_lowercase())) }
    fn at_mut(&mut self, p: &str) -> Option<&mut Key> { p.split('\\').filter(|s| !s.is_empty()).try_fold(self, |k, n| k.keys.get_mut(&n.to_lowercase())) }
    fn make(&mut self, p: &str) -> &mut Key { p.split('\\').filter(|s| !s.is_empty()).fold(self, |k, n| k.keys.entry(n.to_lowercase()).or_insert_with(|| Key { name: n.into(), ..Key::default() })) }
    fn remove(&mut self, p: &str) -> Option<Key> { let (up, n) = p.rsplit_once('\\').unwrap_or(("", p)); self.at_mut(up)?.keys.remove(&n.to_lowercase()) }
    fn put(&mut self, n: &str, kind: u32, data: Vec<u8>) { self.values.insert(n.to_lowercase(), Is { name: n.into(), kind, data }); }
    fn text(&mut self, n: &str, t: &str) { self.put(n, 1, bytes(t)) }
}
fn bytes(t: &str) -> Vec<u8> { t.encode_utf16().chain([0]).flat_map(|c| c.to_le_bytes()).collect() }
fn letters(d: &[u8]) -> Vec<u16> { d.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect() }

// ---- the files
const HEAD: &str = "Windows Registry Editor Version 5.00";
fn quoted(t: &str) -> String { format!("\"{}\"", t.replace('\\', "\\\\").replace('"', "\\\"")) }
fn said(v: &Is) -> String {
    match v.kind {
        1 if v.data.len() % 2 == 0 => if let Ok(t) = String::from_utf16(&letters(&v.data)) { if let Some(t) = t.strip_suffix('\0').filter(|t| !t.contains(char::is_control)) { return quoted(t) } },
        4 if v.data.len() == 4 => return format!("dword:{:08x}", u32::from_le_bytes(v.data[..].try_into().unwrap())),
        _ => {}
    }
    let b = v.data.iter().map(|b| format!("{b:02x}")).collect::<Vec<_>>();
    // (long ones go on in the next line after a \, as Windows writes them)
    let b = b.chunks(25).map(|c| c.join(",")).collect::<Vec<_>>().join(",\\\n  ");
    if v.kind == 3 { format!("hex:{b}") } else { format!("hex({:x}):{b}", v.kind) }
}
fn write_out(k: &Key, name: &str, out: &mut String) {
    if !name.is_empty() && (k.keys.is_empty() || !k.values.is_empty()) {
        out.push_str(&format!("\n[{name}]\n"));
        for v in k.values.values() { out.push_str(&format!("{}={}\n", if v.name.is_empty() { "@".into() } else { quoted(&v.name) }, said(v))); }
    }
    for s in k.keys.values() { write_out(s, &if name.is_empty() { s.name.clone() } else { format!("{name}\\{}", s.name) }, out); }
}
/// A text between "s, and what comes after it.
fn unquoted(t: &str) -> Option<(String, &str)> {
    let t = t.strip_prefix('"')?;
    let (mut o, mut c) = (String::new(), t.char_indices());
    while let Some((i, x)) = c.next() { match x { '"' => return Some((o, &t[i + 1..])), '\\' => o.push(c.next()?.1), x => o.push(x) } }
    None
}
fn value(t: &str) -> Option<(u32, Vec<u8>)> {
    if t.starts_with('"') { let (t, rest) = unquoted(t)?; return rest.trim().is_empty().then(|| (1, bytes(&t))) }
    if let Some(n) = t.strip_prefix("dword:") { return Some((4, u32::from_str_radix(n.trim(), 16).ok()?.to_le_bytes().into())) }
    let (kind, b) = if let Some(b) = t.strip_prefix("hex:") { (3, b) } else { let (k, b) = t.strip_prefix("hex(")?.split_once("):")?; (u32::from_str_radix(k, 16).ok()?, b) };
    Some((kind, b.split(',').map(str::trim).filter(|b| !b.is_empty()).map(|b| u8::from_str_radix(b, 16).ok()).collect::<Option<_>>()?))
}
fn read_in(t: &str) -> Option<Key> {
    let t = t.trim_start_matches('\u{feff}').replace("\r\n", "\n").replace("\\\n", "");
    let mut lines = t.lines();
    if lines.next()? != HEAD { return None }
    let (mut all, mut at) = (Key::default(), None::<String>);
    for l in lines.map(str::trim).filter(|l| !l.is_empty() && !l.starts_with(';')) {
        if let Some(k) = l.strip_prefix('[') { let k = k.strip_suffix(']')?; all.make(k); at = Some(k.into()); continue }
        let (name, rest) = if let Some(r) = l.strip_prefix('@') { (String::new(), r) } else { unquoted(l)? };
        let (kind, data) = value(rest.trim_start().strip_prefix('=')?.trim_start())?;
        all.make(at.as_ref()?).put(&name, kind, data);
    }
    Some(all)
}

/// What programs look for when they start, where it isn't there already.
fn usual(all: &mut Key) {
    let mut t = |k: &str, n: &str, v: &str| { let k = all.make(k); if !k.values.contains_key(&n.to_lowercase()) { k.text(n, v); } };
    let me = format!("C:\\Users\\{}", path::places().user);
    let pc = k32::env_get("COMPUTERNAME").unwrap_or_default();
    for k in ["HKEY_LOCAL_MACHINE\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion"] { for (n, v) in [("ProductName", "Windows 11 Pro"), ("CurrentVersion", "6.3"), ("CurrentBuild", "22631"), ("CurrentBuildNumber", "22631"), ("DisplayVersion", "23H2"), ("ReleaseId", "2009"), ("EditionID", "Professional"), ("InstallationType", "Client"), ("SystemRoot", "C:\\Windows")] { t(k, n, v); } }
    for (n, v) in [("ProgramFilesDir", "C:\\Program Files"), ("ProgramFilesDir (x86)", "C:\\Program Files (x86)"), ("ProgramW6432Dir", "C:\\Program Files"), ("CommonFilesDir", "C:\\Program Files\\Common Files"), ("CommonFilesDir (x86)", "C:\\Program Files (x86)\\Common Files"), ("ProgramFilesPath", "C:\\Program Files")] { t("HKEY_LOCAL_MACHINE\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion", n, v); }
    for (n, v) in [("AppData", "\\AppData\\Roaming"), ("Local AppData", "\\AppData\\Local"), ("Desktop", "\\Desktop"), ("Personal", "\\Documents"), ("My Pictures", "\\Pictures"), ("My Music", "\\Music"), ("My Video", "\\Videos"), ("{374DE290-123F-4565-9164-39C4925E467B}", "\\Downloads"), ("Start Menu", "\\AppData\\Roaming\\Microsoft\\Windows\\Start Menu"), ("Programs", "\\AppData\\Roaming\\Microsoft\\Windows\\Start Menu\\Programs")] { for k in ["Shell Folders", "User Shell Folders"] { t(&format!("HKEY_CURRENT_USER\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\{k}"), n, &format!("{me}{v}")); } }
    for (n, v) in [("Common AppData", "C:\\ProgramData"), ("Common Desktop", "C:\\Users\\Public\\Desktop"), ("Common Documents", "C:\\Users\\Public\\Documents")] { t("HKEY_LOCAL_MACHINE\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Shell Folders", n, v); }
    t("HKEY_LOCAL_MACHINE\\SYSTEM\\CurrentControlSet\\Control\\ComputerName\\ComputerName", "ComputerName", &pc);
    t("HKEY_LOCAL_MACHINE\\SYSTEM\\CurrentControlSet\\Control\\Session Manager\\Environment", "PROCESSOR_ARCHITECTURE", "AMD64");
    t("HKEY_LOCAL_MACHINE\\SYSTEM\\CurrentControlSet\\Control\\Nls\\CodePage", "ACP", "65001");
    t("HKEY_LOCAL_MACHINE\\SYSTEM\\CurrentControlSet\\Control\\Nls\\CodePage", "OEMCP", "65001");
    t("HKEY_CURRENT_USER\\Control Panel\\International", "LocaleName", "en-US");
    for k in ["HKEY_LOCAL_MACHINE\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Fonts", "HKEY_LOCAL_MACHINE\\SOFTWARE\\Classes", "HKEY_CURRENT_USER\\Software\\Classes", "HKEY_CURRENT_USER\\Environment", "HKEY_LOCAL_MACHINE\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall", "HKEY_LOCAL_MACHINE\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\App Paths", "HKEY_CURRENT_USER\\Software\\Microsoft\\Windows\\CurrentVersion\\Run", "HKEY_USERS\\.DEFAULT\\Software"] { all.make(k); }
    let nt = all.make("HKEY_LOCAL_MACHINE\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion");
    for (n, v) in [("CurrentMajorVersionNumber", 10u32), ("CurrentMinorVersionNumber", 0), ("UBR", 0)] { if !nt.values.contains_key(&n.to_lowercase()) { nt.put(n, 4, v.to_le_bytes().into()); } }
}

type Stamp = Option<(u64, u64, i64, i64)>;
struct Kept { all: Key, seen: [Stamp; 2], save: bool }
static KEPT: Mutex<Option<Kept>> = Mutex::new(None);
fn folder() -> PathBuf { path::real("C:\\").parent().unwrap_or(Path::new("/")).join("registry") }
const FILES: [&str; 2] = ["user.reg", "machine.reg"];
fn stamp(f: &Path) -> Stamp { std::fs::metadata(f).ok().map(|m| (m.ino(), m.len(), m.mtime(), m.mtime_nsec())) }
fn stamps() -> [Stamp; 2] { FILES.map(|n| stamp(&folder().join(n))) }

/// (what isn't the registry itself is in folders of its own: whoever reads user*.reg finds only the one that counts)
fn before(d: &Path, n: &str) -> PathBuf { d.join("before").join(n) }
fn load(d: &Path, n: &str) -> (Key, bool) {
    let old = || std::fs::read_to_string(before(d, n).with_extension("reg.bak")).ok().and_then(|t| read_in(&t)).unwrap_or_default();
    // (bytes that aren't a text are a damaged file too)
    match std::fs::read(d.join(n)).map(|b| String::from_utf8(b).unwrap_or_default()) {
        Ok(t) => if let Some(k) = read_in(&t) { (k, true) } else {
            // (damaged: it's put aside as it is, and the one before it is used)
            let _ = std::fs::create_dir_all(d.join("damaged"));
            let aside = (1..1000).map(|i| d.join("damaged").join(format!("{i}-{n}"))).find(|p| !p.exists());
            let moved = aside.is_some_and(|a| std::fs::rename(d.join(n), a).is_ok());
            (old(), moved)
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (old(), true),
        Err(_) => (Key::default(), false),
    }
}
fn save(d: &Path, n: &str, t: &str) -> std::io::Result<()> {
    std::fs::create_dir_all(d.join("before"))?;
    let (f, new) = (d.join(n), before(d, n).with_extension(format!("reg.new{}", std::process::id())));
    let mut out = std::fs::File::create(&new)?;
    std::io::Write::write_all(&mut out, t.as_bytes())?;
    out.sync_all()?;
    if f.exists() { let b = before(d, n).with_extension("reg.bak"); let _ = std::fs::remove_file(&b); let _ = std::fs::hard_link(&f, &b).or_else(|_| std::fs::copy(&f, &b).map(|_| ())); }
    std::fs::rename(&new, f)
}
/// The person's part, or the rest, as it's written down.
fn part(all: &Key, mine: bool) -> String {
    let mut t = format!("{HEAD}\n");
    for k in all.keys.values().filter(|k| (k.name == USER) == mine) { write_out(k, &k.name, &mut t); }
    t
}
/// What's there now, also when another program of the same space has changed it.
fn with<T>(f: impl FnOnce(&mut Kept) -> T) -> T {
    let mut k = KEPT.lock().unwrap();
    if k.as_ref().is_none_or(|k| k.seen != stamps()) {
        let ((mut all, a), (rest, b)) = (load(&folder(), FILES[0]), load(&folder(), FILES[1]));
        all.keys.extend(rest.keys.into_iter().filter(|k| k.1.name != USER));
        usual(&mut all);
        *k = Some(Kept { all, seen: stamps(), save: a && b });
    }
    f(k.as_mut().unwrap())
}
/// Changes it, one program at a time. What can't be kept isn't said to be.
fn change(f: impl FnOnce(&mut Key) -> u32) -> u32 {
    let d = folder();
    let _ = std::fs::create_dir_all(d.join("before"));
    let lock = std::fs::File::create(d.join("before/lock"));
    if let Ok(l) = &lock { unsafe { libc::flock(l.as_raw_fd(), libc::LOCK_EX); } }
    with(|k| {
        if !k.save { return facts::ERROR_REGISTRY_CORRUPT }
        let was = k.all.clone();
        let r = f(&mut k.all);
        if r != 0 { k.all = was; return r }
        for (i, n) in FILES.into_iter().enumerate() {
            let t = part(&k.all, i == 0);
            if (t != part(&was, i == 0) || k.seen[i].is_none()) && save(&d, n, &t).is_err() { k.all = was; k.seen = [None; 2]; return facts::ERROR_REGISTRY_IO_FAILED }
        }
        k.seen = stamps();
        0
    })
}
/// A name that can't be written down in such a file.
fn odd(n: &str) -> bool { n.contains(|c: char| c == '\n' || c == '\r' || c == '\0') }

// ---- keys that are open
static OPEN: Mutex<Vec<Option<String>>> = Mutex::new(Vec::new());
const OURS: usize = 0x4000_0000;
fn give(p: String) -> usize { let mut o = OPEN.lock().unwrap(); let i = o.iter().position(Option::is_none).unwrap_or(o.len()); if i == o.len() { o.push(Some(p)); } else { o[i] = Some(p); } OURS + i * 4 + 4 }
/// (the five that are always open also come as a 32 bit number that's been made longer with its sign)
fn name_of(h: usize) -> Option<String> { match h as u32 { facts::HKEY_CLASSES_ROOT => return Some(CLASSES.into()), facts::HKEY_CURRENT_USER => return Some(USER.into()), facts::HKEY_LOCAL_MACHINE => return Some(MACHINE.into()), facts::HKEY_USERS => return Some(USERS.into()), facts::HKEY_CURRENT_CONFIG => return Some(CONFIG.into()), _ => {} } if h < OURS { return None } OPEN.lock().unwrap().get((h - OURS) / 4 - 1)?.clone() }
fn join(a: &str, b: &str) -> String { let b = b.trim_matches('\\'); if b.is_empty() { a.into() } else { format!("{a}\\{b}") } }
fn begins<'a>(p: &'a str, with: &str) -> Option<&'a str> { let h = p.get(..with.len())?; (h.eq_ignore_ascii_case(with) && matches!(p.as_bytes().get(with.len()), None | Some(b'\\'))).then(|| p[with.len()..].trim_start_matches('\\')) }
/// Where a key really is: HKEY_CLASSES_ROOT is what you have and what the PC has together, yours first.
fn places(p: &str) -> Vec<String> {
    if let Some(r) = begins(p, CLASSES) { return vec![join("HKEY_CURRENT_USER\\Software\\Classes", r), join("HKEY_LOCAL_MACHINE\\SOFTWARE\\Classes", r)] }
    if let Some(r) = begins(p, CONFIG) { return vec![join("HKEY_LOCAL_MACHINE\\SYSTEM\\CurrentControlSet\\Hardware Profiles\\Current", r)] }
    let mine = format!("{USERS}\\{}", access::my_sid());
    if let Some(r) = begins(p, &format!("{mine}_Classes")) { return vec![join("HKEY_CURRENT_USER\\Software\\Classes", r)] }
    if let Some(r) = begins(p, &mine) { return vec![join(USER, r)] }
    vec![p.into()]
}
/// The one that's written to: where it is already, else the PC's.
fn place(all: &Key, p: &str) -> String { let v = places(p); v.iter().find(|p| all.at(p).is_some()).or(v.last()).cloned().unwrap_or_default() }
fn look(h: usize, sub: &str) -> Result<Key, u32> {
    let p = join(&name_of(h).ok_or(err::HANDLE)?, sub);
    with(|k| {
        let mut found = places(&p).into_iter().filter_map(|p| k.all.at(&p).cloned());
        let mut first = found.next().ok_or(err::NOT_FOUND)?;
        for o in found { for (n, v) in o.values { first.values.entry(n).or_insert(v); } for (n, v) in o.keys { first.keys.entry(n).or_insert(v); } }
        Ok(first)
    })
}
fn there(h: usize, sub: &str) -> Result<String, u32> { let p = join(&name_of(h).ok_or(err::HANDLE)?, sub); if with(|k| places(&p).iter().any(|p| k.all.at(p).is_some())) { Ok(p) } else { Err(err::NOT_FOUND) } }

unsafe fn open(h: usize, sub: &str, to: *mut usize) -> u32 { match there(h, sub) { Ok(p) => { *to = give(p); 0 } Err(e) => { *to = 0; e } } }
unsafe fn create(h: usize, sub: &str, to: *mut usize, was: *mut u32) -> u32 {
    let Some(n) = name_of(h) else { return err::HANDLE };
    let p = join(&n, sub);
    let there = there(h, sub).is_ok();
    if !there { if !p.contains('\\') || odd(&p) { return err::PARAMETER } let e = change(|all| { let w = place(all, &p); all.make(&w); 0 }); if e != 0 { return e } }
    *to = give(p);
    if !was.is_null() { *was = if there { 2 } else { 1 }; }
    0
}
/// A value into the program's own room. `narrow_ones`: its texts the way programs without wide ones want them.
unsafe fn out(v: &Is, narrow_ones: bool, kind: *mut u32, to: *mut u8, room: *mut u32) -> u32 {
    let d = if narrow_ones && matches!(v.kind, 1 | 2 | 7) { String::from_utf16_lossy(&letters(&v.data)).into_bytes() } else { v.data.clone() };
    if !kind.is_null() { *kind = v.kind; }
    if room.is_null() { return if to.is_null() { 0 } else { err::PARAMETER } }
    let had = *room as usize;
    *room = d.len() as u32;
    if to.is_null() { return 0 }
    if had < d.len() { return facts::ERROR_MORE_DATA }
    std::ptr::copy_nonoverlapping(d.as_ptr(), to, d.len());
    0
}
/// A value's name as it's kept. Two say something else to a 32 bit program, as on a 64 bit Windows: where programs like it are put.
fn here(n: &str, has: impl Fn(&str) -> bool) -> String {
    let n = n.to_lowercase();
    if crate::old::on() && matches!(n.as_str(), "programfilesdir" | "commonfilesdir") { let x = format!("{n} (x86)"); if has(&x) { return x } }
    n
}
unsafe fn query(h: usize, n: &str, narrow_ones: bool, kind: *mut u32, to: *mut u8, room: *mut u32) -> u32 { match look(h, "") { Ok(k) => match k.values.get(&here(n, |n| k.values.contains_key(n))) { Some(v) => out(v, narrow_ones, kind, to, room), None => err::NOT_FOUND }, Err(e) => e } }
unsafe fn given(from: *const u8, n: u32, kind: u32, narrow_ones: bool) -> Vec<u8> { if from.is_null() { return Vec::new() } let b = std::slice::from_raw_parts(from, n as usize); if narrow_ones && matches!(kind, 1 | 2 | 7) { String::from_utf8_lossy(b).encode_utf16().flat_map(|c| c.to_le_bytes()).collect() } else { b.to_vec() } }
fn set(h: usize, sub: &str, n: &str, kind: u32, data: Vec<u8>) -> u32 { if odd(n) || odd(sub) { return err::PARAMETER } let Some(p) = name_of(h) else { return err::HANDLE }; let p = join(&p, sub); change(|all| { let w = place(all, &p); if sub.is_empty() && all.at(&w).is_none() { return facts::ERROR_KEY_DELETED } all.make(&w).put(n, kind, data); 0 }) }
fn remove_value(h: usize, sub: &str, n: &str) -> u32 { let p = match there(h, sub) { Ok(p) => p, Err(e) => return e }; change(|all| { for w in places(&p) { if all.at_mut(&w).is_some_and(|k| k.values.remove(&n.to_lowercase()).is_some()) { return 0 } } err::NOT_FOUND }) }
fn remove_key(h: usize, sub: &str, whole: bool) -> u32 {
    let p = match there(h, sub) { Ok(p) => p, Err(e) => return e };
    if !p.contains('\\') { return err::DENIED }
    change(|all| { let w = place(all, &p); if !whole && all.at(&w).is_some_and(|k| !k.keys.is_empty()) { return err::DENIED } if sub.is_empty() { if let Some(k) = all.at_mut(&w) { k.keys.clear(); k.values.clear(); } 0 } else if all.remove(&w).is_some() { 0 } else { err::NOT_FOUND } })
}
// ---- by their whole names, for reg.exe (cmd/tools.rs)
type Values = Vec<(String, u32, Vec<u8>)>;
pub fn key_at(p: &str) -> Option<(String, Values, Vec<String>)> {
    with(|k| {
        let found: Vec<&Key> = places(p).iter().filter_map(|p| k.all.at(p)).collect();
        let (mut v, mut s): (Values, Vec<String>) = (Vec::new(), Vec::new());
        for k in &found { for x in k.values.values() { if !v.iter().any(|h| h.0.eq_ignore_ascii_case(&x.name)) { v.push((x.name.clone(), x.kind, x.data.clone())); } } for x in k.keys.values() { if !s.iter().any(|h| h.eq_ignore_ascii_case(&x.name)) { s.push(x.name.clone()); } } }
        found.first().map(|k| (k.name.clone(), v, s))
    })
}
pub fn make_at(p: &str) -> u32 { if !p.contains('\\') || odd(p) { return err::PARAMETER } change(|all| { let w = place(all, p); all.make(&w); 0 }) }
pub fn put_at(p: &str, n: &str, kind: u32, data: Vec<u8>) -> u32 { if !p.contains('\\') || odd(p) || odd(n) { return err::PARAMETER } change(|all| { let w = place(all, p); all.make(&w).put(n, kind, data); 0 }) }
pub fn drop_value_at(p: &str, n: &str) -> u32 { change(|all| if places(p).iter().any(|w| all.at_mut(w).is_some_and(|k| k.values.remove(&n.to_lowercase()).is_some())) { 0 } else { err::NOT_FOUND }) }
pub fn drop_key_at(p: &str) -> u32 { if !p.contains('\\') { return err::DENIED } change(|all| { let w = place(all, p); if all.remove(&w).is_some() { 0 } else { err::NOT_FOUND } }) }
/// A key and all that's under it, as a .reg file says it.
pub fn written(p: &str) -> Option<String> { let p = p.to_string(); with(|k| { let mut t = format!("{HEAD}\n"); let mut any = false; for w in places(&p) { if let Some(k) = k.all.at(&w) { any = true; write_out(k, &p, &mut t); } } any.then_some(t) }) }
/// Changes that go in together, all of them or none.
#[derive(Clone, PartialEq, Debug)]
pub enum Do { Make(String), Put(String, String, u32, Vec<u8>), DropKey(String), Drop(String, String) }
pub fn do_all(all: Vec<Do>) -> u32 {
    if all.iter().any(|d| match d { Do::Make(k) | Do::DropKey(k) | Do::Put(k, ..) | Do::Drop(k, _) => odd(k) || !["HKEY_LOCAL_MACHINE\\", "HKEY_CURRENT_USER\\", "HKEY_CLASSES_ROOT\\", "HKEY_USERS\\", "HKEY_CURRENT_CONFIG\\"].iter().any(|t| k.get(..t.len()).is_some_and(|h| h.eq_ignore_ascii_case(t))) } || matches!(d, Do::Put(_, n, ..) if odd(n))) { return err::PARAMETER }
    change(|k| { for d in all { match d { Do::Make(p) => { let w = place(k, &p); k.make(&w); } Do::Put(p, n, kind, data) => { let w = place(k, &p); k.make(&w).put(&n, kind, data); } Do::DropKey(p) => { let w = place(k, &p); k.remove(&w); } Do::Drop(p, n) => { for w in places(&p) { if let Some(k) = k.at_mut(&w) { k.values.remove(&n.to_lowercase()); } } } } } 0 })
}
/// What a .reg file wants changed, all of it or nothing. `[-key]` and `"name"=-` take away. None: it isn't such a file.
pub fn take_in(t: &str) -> Option<u32> {
    let t = t.trim_start_matches('\u{feff}').replace("\r\n", "\n").replace("\\\n", "");
    let mut lines = t.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with(';'));
    if !matches!(lines.next()?, HEAD | "REGEDIT4") { return None }
    let (mut all, mut at) = (Vec::new(), None::<String>);
    for l in lines {
        if let Some(k) = l.strip_prefix('[') { let k = k.strip_suffix(']')?; if let Some(k) = k.strip_prefix('-') { all.push(Do::DropKey(k.into())); at = None; } else { all.push(Do::Make(k.into())); at = Some(k.into()); } continue }
        let (name, rest) = if let Some(r) = l.strip_prefix('@') { (String::new(), r) } else { unquoted(l)? };
        let (v, k) = (rest.trim_start().strip_prefix('=')?.trim_start(), at.clone()?);
        if v == "-" { all.push(Do::Drop(k, name)); continue }
        let (kind, data) = value(v)?;
        all.push(Do::Put(k, name, kind, data));
    }
    Some(do_all(all))
}
unsafe fn get(h: usize, sub: &str, n: &str, flags: u32, narrow_ones: bool, kind: *mut u32, to: *mut u8, room: *mut u32) -> u32 {
    let k = match look(h, sub) { Ok(k) => k, Err(e) => return e };
    let Some(v) = k.values.get(&here(n, |n| k.values.contains_key(n))) else { return err::NOT_FOUND };
    let mut v = v.clone();
    let asked = flags & 0xffff;
    if v.kind == 2 && flags & 0x1000_0000 == 0 { let t = String::from_utf16_lossy(&letters(&v.data)); v.data = bytes(&k32::expanded(t.trim_end_matches('\0'))); v.kind = 1; }
    let bit = match v.kind { 0 => 1, 1 => 2, 2 => 4, 3 => 8, 4 => 0x10, 7 => 0x20, 11 => 0x40, _ => 0 };
    if asked != 0xffff && asked & bit == 0 { return facts::ERROR_UNSUPPORTED_TYPE }
    if matches!(v.kind, 1 | 2) && !v.data.ends_with(&[0, 0]) { v.data.extend([0, 0]); }
    let r = out(&v, narrow_ones, kind, to, room);
    if r != 0 && flags & 0x2000_0000 != 0 && !to.is_null() && !room.is_null() { *to = 0; }
    r
}
unsafe fn say<T: Copy + Default>(t: &[T], to: *mut T, n: *mut u32) -> u32 { if to.is_null() || n.is_null() { return 0 } if t.len() >= *n as usize { return facts::ERROR_MORE_DATA } *n = put(t, to, *n as usize); 0 }
unsafe fn info(h: usize, wide_ones: bool, p: [*mut u32; 6], time: *mut u64) -> u32 {
    let k = match look(h, "") { Ok(k) => k, Err(e) => return e };
    let len = |t: &str| if wide_ones { t.encode_utf16().count() } else { t.len() };
    let v = [k.keys.len(), k.keys.values().map(|k| len(&k.name)).max().unwrap_or(0), 0, k.values.len(), k.values.values().map(|v| len(&v.name)).max().unwrap_or(0), k.values.values().map(|v| v.data.len()).max().unwrap_or(0)];
    for (p, v) in p.into_iter().zip(v) { if !p.is_null() { *p = v as u32; } }
    if !time.is_null() { time.write_unaligned(std::fs::metadata(folder().join(FILES[0])).and_then(|m| m.modified()).map_or(k32::TO_1970, k32::filetime)); }
    0
}
unsafe fn nth_key(h: usize, i: u32) -> Result<String, u32> { look(h, "").and_then(|k| k.keys.values().nth(i as usize).map(|k| k.name.clone()).ok_or(259)) }
unsafe fn nth_value(h: usize, i: u32) -> Result<Is, u32> { look(h, "").and_then(|k| k.values.values().nth(i as usize).cloned().ok_or(259)) }

win! {
    fn RegOpenKeyExW(h: usize, n: *const u16, o: u32, access: u32, to: *mut usize) -> u32 { open(h, &wide(n), to) }
    fn RegOpenKeyExA(h: usize, n: *const u8, o: u32, access: u32, to: *mut usize) -> u32 { open(h, &narrow(n), to) }
    fn RegOpenKeyW(h: usize, n: *const u16, to: *mut usize) -> u32 { open(h, &wide(n), to) }
    fn RegOpenKeyA(h: usize, n: *const u8, to: *mut usize) -> u32 { open(h, &narrow(n), to) }
    fn RegOpenCurrentUser(access: u32, to: *mut usize) -> u32 { *to = give(USER.into()); 0 }
    fn RegOpenUserClassesRoot(token: Handle, o: u32, access: u32, to: *mut usize) -> u32 { *to = give(CLASSES.into()); 0 }
    fn RegCreateKeyExW(h: usize, n: *const u16, r: u32, class: usize, o: u32, access: u32, sec: usize, to: *mut usize, was: *mut u32) -> u32 { create(h, &wide(n), to, was) }
    fn RegCreateKeyExA(h: usize, n: *const u8, r: u32, class: usize, o: u32, access: u32, sec: usize, to: *mut usize, was: *mut u32) -> u32 { create(h, &narrow(n), to, was) }
    fn RegCreateKeyW(h: usize, n: *const u16, to: *mut usize) -> u32 { create(h, &wide(n), to, std::ptr::null_mut()) }
    fn RegCreateKeyA(h: usize, n: *const u8, to: *mut usize) -> u32 { create(h, &narrow(n), to, std::ptr::null_mut()) }
    fn RegCloseKey(h: usize) -> u32 { if name_of(h).is_none() { return err::HANDLE } if (OURS..0x8000_0000).contains(&h) { OPEN.lock().unwrap()[(h - OURS) / 4 - 1] = None; } 0 }
    fn RegFlushKey(h: usize) -> u32 { if name_of(h).is_some() { 0 } else { err::HANDLE } }
    fn RegQueryValueExW(h: usize, n: *const u16, r: usize, kind: *mut u32, to: *mut u8, room: *mut u32) -> u32 { query(h, &wide(n), false, kind, to, room) }
    fn RegQueryValueExA(h: usize, n: *const u8, r: usize, kind: *mut u32, to: *mut u8, room: *mut u32) -> u32 { query(h, &narrow(n), true, kind, to, room) }
    fn RegGetValueW(h: usize, sub: *const u16, n: *const u16, f: u32, kind: *mut u32, to: *mut u8, room: *mut u32) -> u32 { get(h, &wide(sub), &wide(n), f, false, kind, to, room) }
    fn RegGetValueA(h: usize, sub: *const u8, n: *const u8, f: u32, kind: *mut u32, to: *mut u8, room: *mut u32) -> u32 { get(h, &narrow(sub), &narrow(n), f, true, kind, to, room) }
    fn RegSetValueExW(h: usize, n: *const u16, r: u32, kind: u32, from: *const u8, size: u32) -> u32 { set(h, "", &wide(n), kind, given(from, size, kind, false)) }
    fn RegSetValueExA(h: usize, n: *const u8, r: u32, kind: u32, from: *const u8, size: u32) -> u32 { set(h, "", &narrow(n), kind, given(from, size, kind, true)) }
    fn RegSetKeyValueW(h: usize, sub: *const u16, n: *const u16, kind: u32, from: *const u8, size: u32) -> u32 { set(h, &wide(sub), &wide(n), kind, given(from, size, kind, false)) }
    fn RegSetKeyValueA(h: usize, sub: *const u8, n: *const u8, kind: u32, from: *const u8, size: u32) -> u32 { set(h, &narrow(sub), &narrow(n), kind, given(from, size, kind, true)) }
    fn RegDeleteValueW(h: usize, n: *const u16) -> u32 { remove_value(h, "", &wide(n)) }
    fn RegDeleteValueA(h: usize, n: *const u8) -> u32 { remove_value(h, "", &narrow(n)) }
    fn RegDeleteKeyValueW(h: usize, sub: *const u16, n: *const u16) -> u32 { remove_value(h, &wide(sub), &wide(n)) }
    fn RegDeleteKeyValueA(h: usize, sub: *const u8, n: *const u8) -> u32 { remove_value(h, &narrow(sub), &narrow(n)) }
    fn RegDeleteKeyW(h: usize, n: *const u16) -> u32 { if wide(n).is_empty() { err::PARAMETER } else { remove_key(h, &wide(n), false) } }
    fn RegDeleteKeyA(h: usize, n: *const u8) -> u32 { if narrow(n).is_empty() { err::PARAMETER } else { remove_key(h, &narrow(n), false) } }
    fn RegDeleteKeyExW(h: usize, n: *const u16, a: u32, r: u32) -> u32 { RegDeleteKeyW(h, n) }
    fn RegDeleteKeyExA(h: usize, n: *const u8, a: u32, r: u32) -> u32 { RegDeleteKeyA(h, n) }
    fn RegDeleteTreeW(h: usize, n: *const u16) -> u32 { remove_key(h, &wide(n), true) }
    fn RegDeleteTreeA(h: usize, n: *const u8) -> u32 { remove_key(h, &narrow(n), true) }
    fn RegEnumKeyExW(h: usize, i: u32, to: *mut u16, n: *mut u32, r: usize, c: *mut u16, cn: *mut u32, t: *mut u64) -> u32 { match nth_key(h, i) { Ok(k) => { if !c.is_null() && !cn.is_null() && *cn > 0 { *c = 0; } if !cn.is_null() { *cn = 0; } say(&w(&k), to, n) } Err(e) => e } }
    fn RegEnumKeyExA(h: usize, i: u32, to: *mut u8, n: *mut u32, r: usize, c: *mut u8, cn: *mut u32, t: *mut u64) -> u32 { match nth_key(h, i) { Ok(k) => { if !c.is_null() && !cn.is_null() && *cn > 0 { *c = 0; } if !cn.is_null() { *cn = 0; } say(k.as_bytes(), to, n) } Err(e) => e } }
    fn RegEnumKeyW(h: usize, i: u32, to: *mut u16, n: u32) -> u32 { let mut n = n; match nth_key(h, i) { Ok(k) => say(&w(&k), to, &mut n), Err(e) => e } }
    fn RegEnumKeyA(h: usize, i: u32, to: *mut u8, n: u32) -> u32 { let mut n = n; match nth_key(h, i) { Ok(k) => say(k.as_bytes(), to, &mut n), Err(e) => e } }
    fn RegEnumValueW(h: usize, i: u32, to: *mut u16, n: *mut u32, r: usize, kind: *mut u32, d: *mut u8, room: *mut u32) -> u32 { match nth_value(h, i) { Ok(v) => match say(&w(&v.name), to, n) { 0 => out(&v, false, kind, d, room), e => e }, Err(e) => e } }
    fn RegEnumValueA(h: usize, i: u32, to: *mut u8, n: *mut u32, r: usize, kind: *mut u32, d: *mut u8, room: *mut u32) -> u32 { match nth_value(h, i) { Ok(v) => match say(v.name.as_bytes(), to, n) { 0 => out(&v, true, kind, d, room), e => e }, Err(e) => e } }
    fn RegQueryInfoKeyW(h: usize, c: *mut u16, cn: *mut u32, r: usize, keys: *mut u32, longest: *mut u32, class: *mut u32, values: *mut u32, longest_value: *mut u32, biggest: *mut u32, sec: *mut u32, t: *mut u64) -> u32 { if !cn.is_null() { if !c.is_null() && *cn > 0 { *c = 0; } *cn = 0; } if !sec.is_null() { *sec = 0; } info(h, true, [keys, longest, class, values, longest_value, biggest], t) }
    fn RegQueryInfoKeyA(h: usize, c: *mut u8, cn: *mut u32, r: usize, keys: *mut u32, longest: *mut u32, class: *mut u32, values: *mut u32, longest_value: *mut u32, biggest: *mut u32, sec: *mut u32, t: *mut u64) -> u32 { if !cn.is_null() { if !c.is_null() && *cn > 0 { *c = 0; } *cn = 0; } if !sec.is_null() { *sec = 0; } info(h, false, [keys, longest, class, values, longest_value, biggest], t) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn x_long(k: &mut Key) { k.make("HKEY_CURRENT_USER\\Software\\[odd] \"key\"").put("a\\b\"", 3, (0..=255).collect()); }

    #[test]
    fn what_is_written_is_read_again() {
        let mut k = Key::default();
        let x = k.make("HKEY_CURRENT_USER\\Software\\Me");
        x.text("", "the one without a name");
        x.text("Path", "C:\\a \"b\" é");
        x.put("n", 4, 7u32.to_le_bytes().into());
        x.put("big", 11, u64::MAX.to_le_bytes().into());
        x.put("list", 7, [bytes("one"), bytes("two"), vec![0, 0]].concat());
        x.put("none", 7, vec![0, 0]);
        x.put("%", 2, bytes("%TEMP%\\x"));
        x.put("raw", 3, vec![1, 2, 255]);
        x.put("odd", 1, vec![65]);
        x.put("cut", 1, vec![65, 0]);
        k.make("HKEY_CURRENT_USER\\Software\\Empty");
        x_long(&mut k);
        let t = part(&k, true);
        assert!(t.contains("[HKEY_CURRENT_USER\\Software\\Me]\n@=\"the one without a name\"\n") && t.contains("\"n\"=dword:00000007"), "{t}");
        assert_eq!(read_in(&t), Some(k.clone()));
        assert_eq!(read_in(&t.replace('\n', "\r\n")), Some(k));
        for bad in ["", "[a]", &format!("{HEAD}\n[a"), &format!("{HEAD}\n[a]\n\"b"), &format!("{HEAD}\n\"b\"=\"c\""), &format!("{HEAD}\n[a]\n\"b\"=dword:x")] { assert!(read_in(bad).is_none(), "{bad}"); }
    }

    #[test]
    fn keys_are_found_however_theyre_written() {
        let mut k = Key::default();
        k.make("A\\Bc").text("X", "1");
        assert!(k.at("a\\bC").is_some_and(|k| k.name == "Bc" && k.values.contains_key("x")));
        assert!(k.remove("a\\BC").is_some() && k.at("a\\bc").is_none() && k.at("a").is_some());
        assert_eq!(begins("HKEY_USERS\\x", USERS), Some("x"));
        assert_eq!(begins("HKEY_USERSx", USERS), None);
    }

    #[test]
    fn a_damaged_file_is_put_aside_and_the_one_before_is_used() {
        let d = std::env::temp_dir().join(format!("brackhorn-registry-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let n = "user.reg";
        let mut a = Key::default();
        a.make("HKEY_CURRENT_USER\\One");
        save(&d, n, &part(&a, true)).unwrap();
        a.make("HKEY_CURRENT_USER\\Two");
        save(&d, n, &part(&a, true)).unwrap();
        assert!(load(&d, n).0 == a);
        std::fs::write(d.join(n), "[half").unwrap();
        let (k, save_it) = load(&d, n);
        assert!(save_it && k.at("HKEY_CURRENT_USER\\One").is_some() && k.at("HKEY_CURRENT_USER\\Two").is_none());
        assert_eq!(std::fs::read_to_string(d.join("damaged/1-user.reg")).unwrap(), "[half");
        std::fs::remove_dir_all(d).unwrap();
    }
}
