//! Windows' program files (PE32+, 64 bit, and PE32, 32 bit): read, put in memory and connected, as "PE Format" in Microsoft's documentation says.

use std::{collections::HashMap, path::{Path, PathBuf}, sync::Mutex};

pub struct Pe { data: Vec<u8>, opt: usize, sections: Vec<Section>, pub base: u64, pub size: usize, pub entry: u32, pub stack: usize, pub dll: bool, /// 32 bit
    pub old: bool, /// one that can use all four GB
    pub far: bool }
struct Section { at: usize, size: usize, from: usize, len: usize, flags: u32 }

fn part<const N: usize>(d: &[u8], o: usize) -> Option<[u8; N]> { d.get(o..o.checked_add(N)?)?.try_into().ok() }
fn u16_at(d: &[u8], o: usize) -> Option<u16> { part(d, o).map(u16::from_le_bytes) }
fn u32_at(d: &[u8], o: usize) -> Option<u32> { part(d, o).map(u32::from_le_bytes) }
fn u64_at(d: &[u8], o: usize) -> Option<u64> { part(d, o).map(u64::from_le_bytes) }

#[derive(Debug, Clone, PartialEq)]
pub enum Asked { Name(String), Number(u16) }
impl Asked { fn said(&self) -> String { match self { Asked::Name(n) => n.clone(), Asked::Number(n) => format!("#{n}") } } }

/// One .dll a program asks for, and where the address of each of its functions goes.
type Import = (String, Vec<(Asked, usize)>);

impl Pe {
    pub fn read(data: Vec<u8>) -> Result<Pe, String> {
        let bad = || "this isn't a Windows program, or it's damaged".to_string();
        if data.get(..2) != Some(b"MZ") { return Err(bad()) }
        let pe = u32_at(&data, 0x3c).ok_or_else(bad)? as usize;
        if data.get(pe..).and_then(|d| d.get(..4)) != Some(b"PE\0\0") { return Err("it's a program for DOS or for very old Windows".into()) }
        let opt = pe + 24;
        let old = match (u16_at(&data, pe + 4), u16_at(&data, opt)) {
            (Some(0x8664), Some(0x20b)) => false,
            (Some(0x14c), Some(0x10b)) => true,
            (Some(0xaa64), _) => return Err("it's for PCs with an ARM processor".into()),
            _ => return Err(bad()),
        };
        let two = |o| u16_at(&data, o).ok_or_else(bad);
        let four = |o| u32_at(&data, o).ok_or_else(bad);
        let long = |o| if old { u32_at(&data, o).map(u64::from) } else { u64_at(&data, o) }.ok_or_else(bad);
        let size = (four(opt + 56)? as usize).next_multiple_of(4096);
        if size == 0 || size > 1 << 31 { return Err(bad()) }
        let table = opt + two(pe + 20)? as usize;
        let mut sections = Vec::new();
        for i in 0..two(pe + 6)? as usize {
            let t = table + i * 40;
            let (vsize, at, len, from, flags) = (four(t + 8)? as usize, four(t + 12)? as usize, four(t + 16)? as usize, four(t + 20)? as usize, four(t + 36)?);
            let all = if vsize == 0 { len } else { vsize };
            // (what's past the file's end or past the program's own room is a damaged file)
            if at.checked_add(all).is_none_or(|e| e > size) || (len > 0 && from > data.len()) { return Err(bad()) }
            sections.push(Section { at, size: all, from, len: len.min(all).min(data.len().saturating_sub(from)), flags });
        }
        Ok(Pe { old, far: two(pe + 22)? & 0x20 != 0, base: long(opt + if old { 28 } else { 24 })?, size, entry: four(opt + 16)?, stack: long(opt + 72)? as usize, dll: two(pe + 22)? & 0x2000 != 0, opt, sections, data })
    }

    /// Whether it has windows, and doesn't talk in a terminal.
    pub fn windows(&self) -> bool { u16_at(&self.data, self.opt + 68) == Some(2) }
    fn dir(&self, n: usize) -> (usize, usize) {
        let at = self.opt + if self.old { 92 } else { 108 };
        if u32_at(&self.data, at).unwrap_or(0) as usize <= n { return (0, 0) }
        let o = at + 4 + n * 8;
        (u32_at(&self.data, o).unwrap_or(0) as usize, u32_at(&self.data, o + 4).unwrap_or(0) as usize)
    }

    /// How long an address is in it, and one that's in it.
    fn long(&self) -> usize { if self.old { 4 } else { 8 } }
    fn long_at(&self, m: &[u8], o: usize) -> Option<u64> { if self.old { u32_at(m, o).map(u64::from) } else { u64_at(m, o) } }

    /// The program the way it is in memory.
    fn image(&self) -> Vec<u8> {
        let mut m = vec![0; self.size];
        let head = (u32_at(&self.data, self.opt + 60).unwrap_or(0) as usize).min(self.data.len()).min(self.size);
        m[..head].copy_from_slice(&self.data[..head]);
        for s in &self.sections { m[s.at..s.at + s.len].copy_from_slice(&self.data[s.from..s.from + s.len]); }
        m
    }

    fn imports(&self, m: &[u8]) -> Vec<Import> {
        let (mut d, _) = self.dir(1);
        let mut out = Vec::new();
        if d == 0 { return out }
        while let (Some(names), Some(name), Some(first)) = (u32_at(m, d), u32_at(m, d + 12), u32_at(m, d + 16)) {
            if name == 0 || first == 0 { break }
            let from = if names == 0 { first } else { names } as usize;
            let mut all = Vec::new();
            let long = self.long();
            for i in 0.. {
                let Some(v) = self.long_at(m, from + i * long).filter(|v| *v != 0) else { break };
                all.push((if v >> (long * 8 - 1) == 1 { Asked::Number(v as u16) } else { Asked::Name(text(m, v as usize + 2)) }, first as usize + i * long));
            }
            out.push((text(m, name as usize), all));
            d += 20;
        }
        out
    }
}

fn text(m: &[u8], at: usize) -> String {
    let t = m.get(at..).unwrap_or(&[]);
    String::from_utf8_lossy(&t[..t.iter().position(|b| *b == 0).unwrap_or(0)]).into_owned()
}

/// A .dll's name the one way it's written here: "kernel32".
fn plain(dll: &str) -> String { let d = dll.rsplit(['\\', '/']).next().unwrap_or(dll).to_lowercase(); d.strip_suffix(".dll").unwrap_or(&d).to_string() }

/// The ones that are ours.
const OURS: &[&str] = &["kernel32", "ntdll", "ucrtbase", "vcruntime140", "vcruntime140_1", "advapi32", "user32", "gdi32", "shell32", "shfolder", "shlwapi", "wsock32", "dbghelp", "setupapi", "hid", "dwrite", "uiautomationcore", "netapi32", "pdh", "powrprof", "rpcrt4", "version", "ole32", "oleaut32", "bcrypt", "ws2_32", "comctl32", "comdlg32", "riched20", "riched32", "msftedit", "winmm", "uxtheme", "userenv", "bcryptprimitives", "psapi", "dwmapi", "imm32", "msimg32", "shcore", "winspool.drv", "mmdevapi", "avrt", "dsound", "xaudio2_8", "xaudio2_9", "x3daudio1_7", "xapofx1_5", "xinput1_1", "xinput1_2", "xinput1_3", "xinput1_4", "xinput9_1_0", "dinput8", "vulkan-1", "opengl32", "d3d10", "d3d10_1", "secur32", "sspicli", "schannel", "crypt32", "winhttp", "wininet", "urlmon", "msi"];
fn is_ours(dll: &str) -> bool { dll.starts_with("api-ms-win-") || matches!(dll, "kernelbase" | "msvcrt") || OURS.contains(&dll) }

fn ours(name: &str) -> Option<usize> {
    if crate::old::on() { return crate::old::stub(name) }
    let found = crate::k32::find(name).or_else(|| crate::file::find(name)).or_else(|| crate::sync::find(name)).or_else(|| crate::more::find(name)).or_else(|| crate::ole::find(name)).or_else(|| crate::console::find(name)).or_else(|| crate::registry::find(name)).or_else(|| crate::net::find(name)).or_else(|| crate::user::find(name)).or_else(|| crate::gdi::find(name)).or_else(|| crate::shell::find(name)).or_else(|| crate::links::find(name)).or_else(|| crate::filing::find(name)).or_else(|| crate::devices::find(name)).or_else(|| crate::said::find(name)).or_else(|| crate::com::find(name)).or_else(|| crate::sound::find(name)).or_else(|| crate::pad::find(name)).or_else(|| crate::unwind::find(name)).or_else(|| crate::cpp::find(name)).or_else(|| crate::system::find(name)).or_else(|| crate::later::find(name)).or_else(|| crate::access::find(name)).or_else(|| crate::fds::find(name)).or_else(|| crate::crt_more::find(name)).or_else(|| crate::crt::find(name)).or_else(|| crate::crt::other(name)).or_else(|| crate::last::find(name)).or_else(|| crate::vulkan::find(name)).or_else(|| crate::opengl::find(name)).or_else(|| crate::screens::find(name)).or_else(|| crate::d3d10::find(name)).or_else(|| crate::games::find(name)).or_else(|| crate::secure::find(name)).or_else(|| crate::modern::find(name)).or_else(|| crate::modern::c::find(name)).or_else(|| crate::msi::api::find(name)).or_else(|| crate::halt::find(name));
    if crate::trace::on() { found.map(|a| crate::trace::with(name, a)) } else { found }
}

/// One that's asked for by its number in that .dll.
fn by_number(dll: &str, n: u16) -> Option<usize> { ours(crate::old::by_number(dll, n)?) }

/// A program file the way it is in memory, only to look at what it carries with it.
pub fn looked_at(file: &Path) -> Option<Vec<u8>> { Some(Pe::read(std::fs::read(file).ok()?).ok()?.image()) }

/// The program's own .dll beside it, or else a finished one of somebody else's that sits on top of ours (the folder BRACKHORN_DLLS names, or the system's).
pub fn beside(folder: &Path, dll: &str) -> Option<PathBuf> {
    let d = plain(dll);
    let look = |f: &Path| std::fs::read_dir(f).ok()?.flatten().find(|e| { let n = e.file_name().to_string_lossy().to_lowercase(); n.ends_with(".dll") && plain(&n) == d }).map(|e| e.path());
    // (where the system has them: 32 bit ones have the same names, so a folder of their own)
    let system = || { let p = Path::new("/usr/share/brackhorn/windows"); look(&if crate::old::on() { p.join("32") } else { p.into() }) };
    // (and where the program said they may be too: AddDllDirectory)
    let said = || crate::modern::FOLDERS.lock().unwrap().iter().find_map(|f| look(&f.1));
    look(folder).or_else(said).or_else(|| look(Path::new(&std::env::var_os("BRACKHORN_DLLS")?))).or_else(system)
}

/// Everything it and its own .dlls ask for that isn't here yet.
pub fn missing(file: &Path) -> Result<Vec<(String, String)>, String> {
    let (mut todo, mut seen, mut out) = (vec![file.to_path_buf()], Vec::new(), Vec::new());
    while let Some(f) = todo.pop() {
        if seen.contains(&f) { continue }
        let pe = Pe::read(std::fs::read(&f).map_err(|e| e.to_string())?)?;
        let m = pe.image();
        for (dll, asked) in pe.imports(&m) {
            let d = plain(&dll);
            if let Some(own) = (!is_ours(&d)).then(|| beside(f.parent().unwrap_or(Path::new(".")), &d)).flatten() { todo.push(own); continue }
            for (a, _) in asked {
                if !(if pe.old { crate::old::has(&d, &a) } else { match &a { Asked::Name(n) => ours(n), Asked::Number(n) => by_number(&d, *n) }.is_some() }) { out.push((d.clone(), a.said())); }
            }
        }
        seen.push(f);
    }
    out.sort();
    out.dedup();
    Ok(out)
}

pub struct Tls { from: usize, len: usize, zeros: usize, pub index: u32, calls: usize }

pub struct Module { pub base: usize, pub size: usize, pub name: String, pub path: PathBuf, pub entry: usize, pub stack: usize, pub dll: bool, names: HashMap<String, usize>, numbers: HashMap<u32, usize>, pub tls: Option<Tls>, notes: (usize, usize) }

/// Every function a module names, and each module's beginning and end, by address. (for trace.rs)
pub fn where_all() -> Vec<(usize, String)> {
    let Ok(m) = MODULES.try_lock() else { return Vec::new() };
    let mut all: Vec<(usize, String)> = m.iter().flat_map(|m| m.names.iter().map(|(n, a)| (*a, format!("[{}] {n}", m.name))).chain([(m.base, format!("[{}] ", m.name)), (m.base + m.size, "[nothing] ".into())])).filter(|x| x.0 != 0).collect();
    all.sort();
    all.dedup_by_key(|x| x.0);
    all
}

pub static MODULES: Mutex<Vec<Module>> = Mutex::new(Vec::new());

/// Our own ones have an address too, for GetModuleHandle: a page that begins like a program does.
fn our_page(dll: &str) -> usize {
    static PAGES: Mutex<Vec<(String, usize)>> = Mutex::new(Vec::new());
    let mut p = PAGES.lock().unwrap();
    // (they're all the same few underneath)
    let dll = if dll.starts_with("api-ms-win-crt") || dll == "msvcrt" { "ucrtbase" } else if dll.starts_with("api-ms-win-") || dll == "kernelbase" { "kernel32" } else { dll };
    if let Some(x) = p.iter().find(|x| x.0 == dll) { return x.1 }
    let at = unsafe { libc::mmap(std::ptr::null_mut(), 65536, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_PRIVATE | libc::MAP_ANONYMOUS, -1, 0) } as usize;
    unsafe { std::ptr::copy_nonoverlapping(b"MZ".as_ptr(), at as *mut u8, 2); }
    p.push((dll.into(), at));
    at
}

fn our_name(base: usize) -> bool { OURS.iter().any(|d| our_page(d) == base) }

/// The module of that name that's in memory already.
pub fn handle(name: &str) -> Option<usize> {
    let d = plain(name);
    let m = MODULES.lock().unwrap();
    if let Some(x) = m.iter().find(|m| plain(&m.name) == d || m.name == d) { return Some(x.base) }
    (is_ours(&d) && (d != "vulkan-1" || crate::vulkan::here())).then(|| our_page(&d))
}

pub fn module_at(addr: usize) -> Option<(usize, PathBuf)> { MODULES.lock().unwrap().iter().find(|m| addr >= m.base && addr < m.base + m.size).map(|m| (m.base, m.path.clone())) }

/// The notes on every function of the program an address is in: its beginning, where they are, how many.
pub fn notes(at: usize) -> Option<(usize, usize, usize)> { MODULES.lock().unwrap().iter().find(|m| at >= m.base && at < m.base + m.size && m.notes.1 > 0).map(|m| (m.base, m.notes.0, m.notes.1)) }

pub fn address(base: usize, a: &Asked) -> Option<usize> {
    if our_name(base) { return match a { Asked::Name(n) => ours(n), Asked::Number(n) => by_number(OURS.iter().find(|d| our_page(d) == base)?, *n) } }
    let found = {
        let m = MODULES.lock().unwrap();
        let m = m.iter().find(|m| m.base == base)?;
        match a { Asked::Name(n) => m.names.get(n).or_else(|| crate::old::on().then(|| m.names.iter().find(|x| crate::old::undecorated(x.0) == crate::old::undecorated(n)).map(|x| x.1)).flatten()), Asked::Number(n) => m.numbers.get(&(*n as u32)) }.copied()
    };
    found
}

const PAGE: usize = 4096;

/// Puts a program or a .dll in memory with everything it asks for. `new`: what was put there, those that others need first.
pub fn load(file: &Path, new: &mut Vec<usize>) -> Result<usize, String> {
    if let Some(m) = MODULES.lock().unwrap().iter().find(|m| m.path == file) { return Ok(m.base) }
    let pe = Pe::read(std::fs::read(file).map_err(|e| e.to_string())?)?;
    if pe.old != crate::old::on() { return Err(format!("it's for {} bit programs, and this is another kind", if pe.old { 32 } else { 64 })) }
    let mut m = pe.image();
    let rw = libc::PROT_READ | libc::PROT_WRITE;
    let how = libc::MAP_PRIVATE | libc::MAP_ANONYMOUS;
    let (relocs, relocs_len) = pe.dir(5);
    let base = unsafe {
        let mut p = libc::mmap(pe.base as *mut _, pe.size, rw, how | libc::MAP_FIXED_NOREPLACE, -1, 0);
        if p == libc::MAP_FAILED {
            if relocs == 0 { return Err("its place in memory is taken, and it can't be anywhere else".into()) }
            p = libc::mmap(std::ptr::null_mut(), pe.size, rw, how, -1, 0);
        }
        if p == libc::MAP_FAILED { return Err("there isn't enough memory".into()) }
        p as usize
    };
    let by = (base as u64).wrapping_sub(pe.base);
    if by != 0 {
        let (mut at, end) = (relocs, relocs + relocs_len);
        while let (Some(page), Some(len)) = (u32_at(&m, at), u32_at(&m, at + 4)) {
            if at >= end || len < 8 { break }
            for i in 0..(len as usize - 8) / 2 {
                let e = u16_at(&m, at + 8 + i * 2).unwrap_or(0);
                let to = page as usize + (e & 0xfff) as usize;
                match e >> 12 {
                    0 => {}
                    10 => if let Some(v) = u64_at(&m, to) { m[to..to + 8].copy_from_slice(&v.wrapping_add(by).to_le_bytes()); },
                    3 => if let Some(v) = u32_at(&m, to) { m[to..to + 4].copy_from_slice(&v.wrapping_add(by as u32).to_le_bytes()); },
                    _ => return Err("it has a kind of address we don't know".into()),
                }
            }
            at += len as usize;
        }
    }
    let inner = |va: u64| (va as usize).wrapping_sub(base);
    let (mut names, mut numbers) = (HashMap::new(), HashMap::new());
    let (mut onwards, mut called) = (Vec::new(), Vec::new());
    let (ex, ex_len) = pe.dir(0);
    if ex != 0 {
        let f = |o| u32_at(&m, ex + o).unwrap_or(0) as usize;
        let (first, count, named, funcs, name_at, number_at) = (f(16), f(20), f(24), f(28), f(32), f(36));
        for i in 0..count.min(65536) {
            let Some(at) = u32_at(&m, funcs + i * 4).filter(|a| *a != 0) else { continue };
            let at = at as usize;
            if at >= ex && at < ex + ex_len { onwards.push(((first + i) as u32, text(&m, at))); } else { numbers.insert((first + i) as u32, base + at); }
        }
        for i in 0..named.min(65536) {
            let (Some(n), Some(o)) = (u32_at(&m, name_at + i * 4), u16_at(&m, number_at + i * 2)) else { break };
            let (n, number) = (text(&m, n as usize), first as u32 + o as u32);
            if let Some(a) = numbers.get(&number) { names.insert(n, *a); } else { called.push((number, n)); }
        }
    }
    let (t, _) = pe.dir(9);
    let tls = (t != 0).then(|| {
        static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let long = pe.long();
        let v = |n| pe.long_at(&m, t + n * long).unwrap_or(0);
        let index = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let (from, to, place, calls, zeros) = (v(0), v(1), inner(v(2)), v(3) as usize, u32_at(&m, t + 4 * long).unwrap_or(0) as usize);
        (Tls { from: from as usize, len: to.saturating_sub(from) as usize, zeros, index, calls }, place)
    });
    let tls = tls.map(|(t, place)| { if let Some(s) = m.get_mut(place..place + 4) { s.copy_from_slice(&t.index.to_le_bytes()); } t });
    let name = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
    MODULES.lock().unwrap().push(Module { base, size: pe.size, name, path: file.into(), entry: if pe.entry == 0 { 0 } else { crate::old::back(base + pe.entry as usize) }, stack: pe.stack, dll: pe.dll, names, numbers, tls, notes: { let (at, n) = pe.dir(3); if at == 0 || pe.old { (0, 0) } else { (base + at, n / 12) } } });
    // What it asks for, its own .dlls first put in memory themselves.
    for (dll, asked) in pe.imports(&m) {
        let d = plain(&dll);
        let from = match beside(file.parent().unwrap_or(Path::new(".")), &d).filter(|_| !is_ours(&d)) { Some(own) => Some(load(&own, new).map_err(|e| format!("{dll}: {e}"))?), None => is_ours(&d).then(|| our_page(&d)) };
        for (a, place) in asked {
            let to = from.and_then(|b| address(b, &a)).filter(|a| *a != 0).unwrap_or_else(|| not_here(&dll, &a.said()));
            if let Some(s) = m.get_mut(place..place + pe.long()) { s.copy_from_slice(&(to as u64).to_le_bytes()[..pe.long()]); }
        }
    }
    for (number, to) in onwards {
        // (one that's really another .dll's: "NTDLL.RtlAllocateHeap")
        let Some((d, n)) = to.split_once('.') else { continue };
        let Some(a) = handle(d).and_then(|b| address(b, &Asked::Name(n.into()))) else { continue };
        let mut all = MODULES.lock().unwrap();
        if let Some(x) = all.iter_mut().find(|x| x.base == base) { x.numbers.insert(number, a); for (_, n) in called.iter().filter(|c| c.0 == number) { x.names.insert(n.clone(), a); } }
    }
    unsafe {
        std::ptr::copy_nonoverlapping(m.as_ptr(), base as *mut u8, m.len());
        libc::mprotect(base as *mut _, PAGE, libc::PROT_READ);
        for s in &pe.sections {
            let (r, w, x) = (s.flags >> 30 & 1 != 0, s.flags >> 31 != 0, s.flags >> 29 & 1 != 0);
            let p = if r { libc::PROT_READ } else { 0 } | if w { rw } else { 0 } | if x { libc::PROT_EXEC | libc::PROT_READ } else { 0 };
            libc::mprotect((base + s.at) as *mut _, s.size.next_multiple_of(PAGE), p);
        }
    }
    new.push(base);
    Ok(base)
}

/// This thread's own copy of what each module keeps per thread: where it is, by the module's number.
pub fn thread_room() -> Vec<(u32, usize)> {
    MODULES.lock().unwrap().iter().filter_map(|m| m.tls.as_ref()).map(|t| unsafe {
        let p = libc::calloc(1, t.len + t.zeros + 16) as *mut u8;
        if t.len > 0 { std::ptr::copy_nonoverlapping(t.from as *const u8, p, t.len); }
        (t.index, p as usize)
    }).collect()
}

/// Tells modules that a process or a thread begins (1, 2) or ends (0, 3).
pub unsafe fn tell(only: Option<&[usize]>, why: u32) {
    let all: Vec<(usize, usize, usize, bool)> = MODULES.lock().unwrap().iter().filter(|m| only.is_none_or(|o| o.contains(&m.base))).map(|m| (m.base, m.entry, m.tls.as_ref().map_or(0, |t| t.calls), m.dll)).collect();
    for (base, entry, calls, dll) in all {
        if calls != 0 {
            let mut c = calls as *const usize;
            if crate::old::on() { let mut c = calls as *const u32; while *c != 0 { let f: extern "win64" fn(usize, u32, usize) = std::mem::transmute(crate::old::back(*c as usize)); f(base, why, 0); c = c.add(1); } }
            else { while *c != 0 { let f: extern "win64" fn(usize, u32, usize) = std::mem::transmute(*c); f(base, why, 0); c = c.add(1); } }
        }
        if dll && entry != 0 { let f: extern "win64" fn(usize, u32, usize) -> i32 = std::mem::transmute(entry); f(base, why, 0); }
    }
}

/// An address for what isn't here: whoever calls it is told what it was, by name.
fn not_here(dll: &str, name: &str) -> usize {
    if crate::old::on() { return crate::old::not_here(dll, name) }
    static ROOM: Mutex<(usize, usize)> = Mutex::new((0, 65536));      // (where it is, how much of it is used)
    let what = Box::leak(Box::new(format!("{name} ({dll})"))) as *const String as u64;
    let mut r = ROOM.lock().unwrap();
    unsafe {
        let rw = libc::PROT_READ | libc::PROT_WRITE;
        if r.1 + 32 > 65536 { *r = (libc::mmap(std::ptr::null_mut(), 65536, rw, libc::MAP_PRIVATE | libc::MAP_ANONYMOUS, -1, 0) as usize, 0); } else { libc::mprotect(r.0 as *mut _, 65536, rw); }
        let at = r.0 + r.1;
        // mov rcx, what; mov rax, asked_for; jmp rax
        let mut code = vec![0x48, 0xb9];
        code.extend(what.to_le_bytes());
        code.extend([0x48, 0xb8]);
        code.extend((crate::run::asked_for as *const () as u64).to_le_bytes());
        code.extend([0xff, 0xe0]);
        std::ptr::copy_nonoverlapping(code.as_ptr(), at as *mut u8, code.len());
        r.1 += 32;
        libc::mprotect(r.0 as *mut _, 65536, libc::PROT_READ | libc::PROT_EXEC);
        at
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_isnt_a_windows_program_is_said_and_never_runs() {
        assert!(Pe::read(Vec::new()).is_err());
        assert!(Pe::read(b"#!/bin/sh\n".to_vec()).is_err());
        let mut d = vec![0u8; 400];
        d[..2].copy_from_slice(b"MZ");
        assert!(Pe::read(d.clone()).is_err());
        d[0x3c] = 0x80;
        d[0x80..0x84].copy_from_slice(b"PE\0\0");
        d[0x84..0x86].copy_from_slice(&0x14cu16.to_le_bytes());
        assert!(Pe::read(d.clone()).is_err());
        d[0x98..0x9a].copy_from_slice(&0x10bu16.to_le_bytes());
        for n in 0..d.len() { assert!(Pe::read(d[..n].to_vec()).is_err()); }
        // cut anywhere, it never goes past the end
        d[0x84..0x86].copy_from_slice(&0x8664u16.to_le_bytes());
        d[0x86] = 9;
        d[0x98..0x9a].copy_from_slice(&0x20bu16.to_le_bytes());
        for n in 0..d.len() { assert!(Pe::read(d[..n].to_vec()).is_err()); }
        // (the place in the file where it says to look is far outside it)
        d[0x3c..0x40].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(Pe::read(d).is_err());
    }

    #[test]
    fn a_dll_is_known_however_its_written() {
        assert_eq!(plain("KERNEL32.DLL"), "kernel32");
        assert_eq!(plain("C:\\x\\My.dll"), "my");
        assert!(is_ours("api-ms-win-crt-stdio-l1-1-0") && !is_ours("my"));
        assert!(ours("GetLastError").is_some() && ours("printf").is_some() && ours("NoSuchThing").is_none());
    }
}
