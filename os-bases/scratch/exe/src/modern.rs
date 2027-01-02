//! What modern games and their engines (Unity, Godot, Unreal, .NET, Electron) ask for besides pictures and sound: how the processor is made, what's loaded,
//! how much memory is used, and much that only has to answer truly when there's nothing behind it. Found by looking at many of them
//! (tests/games/asked.sh), the most asked first. What can't be done says no the way Microsoft's pages say it can: none of these says yes and does nothing,
//! except where nothing could ever come of it (an event log nobody reads).

use std::{collections::HashMap, path::PathBuf, sync::{atomic::{AtomicU32, AtomicUsize, Ordering::*}, Mutex}};

use crate::{facts, file, k32::{self, Other, Thing}, net, path, pe, run, sync, win::*};

const NOT_SUPPORTED: u32 = facts::ERROR_NOT_SUPPORTED;
const NOT_DONE: i32 = 0x8000_4001u32 as i32;
const NT_NOT_DONE: i32 = 0xc000_0002u32 as i32;
fn no() -> i32 { set_error(NOT_SUPPORTED); 0 }
/// How long an address is in the program, and one written where it expects it.
fn long() -> usize { if crate::old::on() { 4 } else { 8 } }
unsafe fn put_long(p: *mut u8, v: usize) { if long() == 4 { (p as *mut u32).write_unaligned(v as u32) } else { (p as *mut usize).write_unaligned(v) } }
unsafe fn get_long(p: *const u8) -> usize { if long() == 4 { (p as *const u32).read_unaligned() as usize } else { (p as *const usize).read_unaligned() } }

// ---- how the processor is made
struct Cache { level: u8, kind: u32, line: u16, size: u32, ways: u8 }
struct Made { cores: Vec<u64>, caches: Vec<(Cache, u64)>, chips: Vec<u64>, nodes: Vec<(u32, u64)>, all: u64 }
/// "0-3,8" as bits.
fn bits(t: &str) -> u64 { t.trim().split(',').filter_map(|p| { let (a, b) = p.split_once('-').unwrap_or((p, p)); Some((a.parse::<u32>().ok()?, b.parse::<u32>().ok()?)) }).flat_map(|(a, b)| a..=b).filter(|n| *n < 64).fold(0, |m, n| m | 1 << n) }
fn made() -> &'static Made {
    static M: std::sync::OnceLock<Made> = std::sync::OnceLock::new();
    M.get_or_init(|| {
        let read = |p: String| std::fs::read_to_string(p).unwrap_or_default();
        let cpu = "/sys/devices/system/cpu";
        let all = match bits(&read(format!("{cpu}/online"))) { 0 => (1u64 << std::thread::available_parallelism().map_or(1, |n| n.get()).min(63)) - 1, b => b };
        let mut m = Made { cores: Vec::new(), caches: Vec::new(), chips: Vec::new(), nodes: Vec::new(), all };
        for n in (0..64).filter(|n| all >> n & 1 != 0) {
            let of = |f: &str| match bits(&read(format!("{cpu}/cpu{n}/topology/{f}"))) & all { 0 => 1u64 << n, b => b };
            for (list, b) in [(&mut m.cores, of("thread_siblings_list")), (&mut m.chips, of("package_cpus_list"))] { if !list.contains(&b) { list.push(b); } }
            for i in 0..8 {
                let at = |f: &str| read(format!("{cpu}/cpu{n}/cache/index{i}/{f}")).trim().to_string();
                let (Ok(level), mask) = (at("level").parse::<u8>(), bits(&at("shared_cpu_list")) & all) else { break };
                let kind = match at("type").as_str() { "Instruction" => 1, "Data" => 2, _ => 0 };
                let size = { let t = at("size"); t.trim_end_matches(['K', 'M']).parse::<u32>().unwrap_or(0) * if t.ends_with('M') { 1 << 20 } else { 1024 } };
                if m.caches.iter().any(|c| c.0.level == level && c.0.kind == kind && c.1 == mask) { continue }
                m.caches.push((Cache { level, kind, line: at("coherency_line_size").parse().unwrap_or(64), size, ways: at("ways_of_associativity").parse().unwrap_or(255) }, mask));
            }
        }
        for n in 0..8 { let b = bits(&read(format!("/sys/devices/system/node/node{n}/cpulist"))) & all; if b != 0 { m.nodes.push((n, b)); } }
        if m.nodes.is_empty() { m.nodes.push((0, all)); }
        m
    })
}
/// SYSTEM_LOGICAL_PROCESSOR_INFORMATION: which processors, what they share (4 bytes), and about that (16 bytes, which begin at a whole 8).
fn logical(l: usize) -> Vec<u8> {
    let (m, mut out) = (made(), Vec::new());
    let mut one = |mask: u64, kind: u32, about: [u32; 3]| {
        let mut b = vec![0u8; l * 2 + 16];
        b[..l].copy_from_slice(&mask.to_le_bytes()[..l]);
        b[l..l + 4].copy_from_slice(&kind.to_le_bytes());
        for (i, v) in about.iter().enumerate() { b[l * 2 + i * 4..][..4].copy_from_slice(&v.to_le_bytes()); }
        out.extend(b);
    };
    for c in &m.cores { one(*c, 0, [(c.count_ones() > 1) as u32, 0, 0]); }
    for (c, mask) in &m.caches { one(*mask, 2, [c.level as u32 | (c.ways as u32) << 8 | (c.line as u32) << 16, c.size, c.kind]); }
    for c in &m.chips { one(*c, 3, [0; 3]); }
    for (n, mask) in &m.nodes { one(*mask, 1, [*n, 0, 0]); }
    out
}
/// The newer kind, where each says how long it is, and processors come in groups of up to 64 (here there's one).
fn logical_ex(want: u32, l: usize) -> Vec<u8> {
    let (m, mut out) = (made(), Vec::new());
    let mut one = |kind: u32, n: usize, parts: &[(usize, u64, usize)]| {
        if want != 0xffff && want != kind { return }
        let mut b = vec![0u8; n];
        b[..4].copy_from_slice(&kind.to_le_bytes());
        b[4..8].copy_from_slice(&(n as u32).to_le_bytes());
        for (at, v, k) in parts { b[*at..*at + *k].copy_from_slice(&v.to_le_bytes()[..*k]); }
        out.extend(b);
    };
    let group = 32 + l + 8;
    for c in &m.cores { one(0, group, &[(8, (c.count_ones() > 1) as u64, 1), (30, 1, 2), (32, *c, l)]); }
    for (n, mask) in &m.nodes { one(1, group, &[(8, *n as u64, 4), (30, 1, 2), (32, *mask, l)]); }
    for (c, mask) in &m.caches { one(2, 40 + l + 8, &[(8, c.level as u64, 1), (9, c.ways as u64, 1), (10, c.line as u64, 2), (12, c.size as u64, 4), (16, c.kind as u64, 4), (38, 1, 2), (40, *mask, l)]); }
    for c in &m.chips { one(3, group, &[(30, 1, 2), (32, *c, l)]); }
    let n = m.all.count_ones() as u64;
    one(4, 72 + l, &[(8, 1, 2), (10, 1, 2), (32, n, 1), (33, n, 1), (72, m.all, l)]);
    out
}
unsafe fn give(v: &[u8], to: *mut u8, n: *mut u32) -> i32 { let had = *n as usize; *n = v.len() as u32; if to.is_null() || had < v.len() { set_error(err::ROOM); return 0 } std::ptr::copy_nonoverlapping(v.as_ptr(), to, v.len()); 1 }

// ---- what's loaded
struct Inside { at: Mutex<usize>, all: Vec<(usize, usize, String, String)> }
impl Other for Inside {}
/// CreateToolhelp32Snapshot of this program's own .dlls.
pub fn inside() -> Handle { k32::add(Thing::Other(Box::new(Inside { at: Mutex::new(0), all: loaded() }))) }
/// Where each is, how big, its name and its whole path; the program itself first.
fn loaded() -> Vec<(usize, usize, String, String)> {
    let mut v: Vec<(bool, usize, usize, PathBuf)> = pe::MODULES.lock().unwrap().iter().map(|m| (m.dll, m.base, m.size, m.path.clone())).collect();
    v.sort_by_key(|m| m.0);
    v.into_iter().map(|(_, b, s, p)| (b, s, p.file_name().unwrap_or_default().to_string_lossy().into_owned(), path::show(&p))).collect()
}
unsafe fn module(h: Handle, to: *mut u8, again: bool, is_wide: bool) -> i32 {
    k32::other(h, |s: &Inside| {
        let i = { let mut a = s.at.lock().unwrap(); if again { *a = 0; } *a += 1; *a - 1 };
        let Some((base, size, name, whole)) = s.all.get(i) else { set_error(facts::ERROR_NO_MORE_FILES); return 0 };
        // (MODULEENTRY32: numbers, where and how big, its handle, its name in 256 letters and its path in 260)
        let l = long();
        for (k, v) in [(4, 1u32), (8, std::process::id()), (12, 1), (16, 1)] { *(to.add(k) as *mut u32) = v; }
        let at = if l == 8 { 24 } else { 20 };
        put_long(to.add(at), *base);
        *(to.add(at + l) as *mut u32) = *size as u32;
        put_long(to.add(at + 2 * l), *base);
        let n = to.add(at + 3 * l);
        if is_wide { put(&w(name), n as *mut u16, 256); put(&w(whole), n.add(512) as *mut u16, 260); } else { put(name.as_bytes(), n, 256); put(whole.as_bytes(), n.add(256), 260); }
        1
    }).unwrap_or(0)
}
unsafe fn own(h: Handle) -> bool { let yes = h == BAD || k32::GetProcessId(h) == std::process::id(); if !yes { set_error(err::DENIED); } yes }
unsafe fn name_of(h: Handle, m: usize, whole: bool) -> Option<String> {
    if !own(h) { return None }
    let l = loaded();
    let r = if m == 0 { l.first() } else { l.iter().find(|x| x.0 == m) }.map(|x| if whole { x.3.clone() } else { x.2.clone() });
    if r.is_none() { set_error(err::HANDLE); }
    r
}
/// What /proc says after a word, in KB there.
fn kb(file: &str, word: &str) -> usize { std::fs::read_to_string(file).unwrap_or_default().lines().find_map(|l| l.strip_prefix(word)?.trim_start_matches(':').split_whitespace().next()?.parse::<usize>().ok()).unwrap_or(0) * 1024 }

// ---- sums of data (CryptCreateHash)
/// MD5, as RFC 1321 describes it.
fn md5(d: &[u8]) -> Vec<u8> {
    let k: Vec<u32> = (1..=64).map(|i| ((i as f64).sin().abs() * 4294967296.0) as u32).collect();
    let by = [[7u32, 12, 17, 22], [5, 9, 14, 20], [4, 11, 16, 23], [6, 10, 15, 21]];
    let mut s = [0x6745_2301u32, 0xefcd_ab89, 0x98ba_dcfe, 0x1032_5476];
    let mut m = d.to_vec();
    m.push(0x80);
    while m.len() % 64 != 56 { m.push(0); }
    m.extend((d.len() as u64 * 8).to_le_bytes());
    for c in m.chunks(64) {
        let x: Vec<u32> = c.chunks(4).map(|b| u32::from_le_bytes(b.try_into().unwrap())).collect();
        let [mut a, mut b, mut e, mut f] = s;
        for i in 0..64 {
            let (g, n) = match i / 16 { 0 => (b & e | !b & f, i), 1 => (f & b | !f & e, (5 * i + 1) % 16), 2 => (b ^ e ^ f, (3 * i + 5) % 16), _ => (e ^ (b | !f), 7 * i % 16) };
            let t = a.wrapping_add(g).wrapping_add(k[i]).wrapping_add(x[n]);
            (a, f, e, b) = (f, e, b, b.wrapping_add(t.rotate_left(by[i / 16][i % 4])));
        }
        for (s, v) in s.iter_mut().zip([a, b, e, f]) { *s = s.wrapping_add(v); }
    }
    s.iter().flat_map(|v| v.to_le_bytes()).collect()
}
type Sums = (HashMap<usize, (u32, Vec<u8>)>, usize);
static SUMS: Mutex<Option<Sums>> = Mutex::new(None);
fn summed(kind: u32, d: &[u8]) -> Vec<u8> { use ring::digest as r; if kind == 0x8003 { return md5(d) } r::digest(match kind { 0x8004 => &r::SHA1_FOR_LEGACY_USE_ONLY, 0x800c => &r::SHA256, 0x800d => &r::SHA384, _ => &r::SHA512 }, d).as_ref().to_vec() }

/// Folders a program said its .dlls may be in too. (pe.rs looks there)
pub static FOLDERS: Mutex<Vec<(usize, PathBuf)>> = Mutex::new(Vec::new());

win! {
    // kernel32
    fn GetLogicalProcessorInformation(to: *mut u8, n: *mut u32) -> i32 { give(&logical(long()), to, n) }
    fn GetLogicalProcessorInformationEx(what: u32, to: *mut u8, n: *mut u32) -> i32 { let v = logical_ex(what, long()); if v.is_empty() { set_error(err::PARAMETER); return 0 } give(&v, to, n) }
    fn Module32FirstW(h: Handle, to: *mut u8) -> i32 { module(h, to, true, true) }
    fn Module32NextW(h: Handle, to: *mut u8) -> i32 { module(h, to, false, true) }
    fn Module32First(h: Handle, to: *mut u8) -> i32 { module(h, to, true, false) }
    fn Module32Next(h: Handle, to: *mut u8) -> i32 { module(h, to, false, false) }
    fn K32EnumProcessModules(h: Handle, to: *mut u8, room: u32, need: *mut u32) -> i32 { if !own(h) { return 0 } let (m, l) = (loaded(), long()); for (i, x) in m.iter().enumerate().take(room as usize / l) { put_long(to.add(i * l), x.0); } *need = (m.len() * l) as u32; 1 }
    fn EnumProcessModules(h: Handle, to: *mut u8, room: u32, need: *mut u32) -> i32 { K32EnumProcessModules(h, to, room, need) }
    fn K32EnumProcessModulesEx(h: Handle, to: *mut u8, room: u32, need: *mut u32, which: u32) -> i32 { K32EnumProcessModules(h, to, room, need) }
    fn EnumProcessModulesEx(h: Handle, to: *mut u8, room: u32, need: *mut u32, which: u32) -> i32 { K32EnumProcessModules(h, to, room, need) }
    fn K32GetModuleFileNameExW(h: Handle, m: usize, to: *mut u16, n: u32) -> u32 { name_of(h, m, true).map_or(0, |t| put(&w(&t), to, n as usize) as u32) }
    fn GetModuleFileNameExW(h: Handle, m: usize, to: *mut u16, n: u32) -> u32 { K32GetModuleFileNameExW(h, m, to, n) }
    fn K32GetModuleFileNameExA(h: Handle, m: usize, to: *mut u8, n: u32) -> u32 { name_of(h, m, true).map_or(0, |t| put(t.as_bytes(), to, n as usize) as u32) }
    fn GetModuleFileNameExA(h: Handle, m: usize, to: *mut u8, n: u32) -> u32 { K32GetModuleFileNameExA(h, m, to, n) }
    fn K32GetModuleBaseNameW(h: Handle, m: usize, to: *mut u16, n: u32) -> u32 { name_of(h, m, false).map_or(0, |t| put(&w(&t), to, n as usize) as u32) }
    fn GetModuleBaseNameW(h: Handle, m: usize, to: *mut u16, n: u32) -> u32 { K32GetModuleBaseNameW(h, m, to, n) }
    fn K32GetModuleBaseNameA(h: Handle, m: usize, to: *mut u8, n: u32) -> u32 { name_of(h, m, false).map_or(0, |t| put(t.as_bytes(), to, n as usize) as u32) }
    fn GetModuleBaseNameA(h: Handle, m: usize, to: *mut u8, n: u32) -> u32 { K32GetModuleBaseNameA(h, m, to, n) }
    fn K32EnumProcesses(to: *mut u32, room: u32, got: *mut u32) -> i32 { let v: Vec<u32> = std::fs::read_dir("/proc").into_iter().flatten().flatten().filter_map(|e| e.file_name().to_str()?.parse().ok()).collect(); let n = v.len().min(room as usize / 4); std::ptr::copy_nonoverlapping(v.as_ptr(), to, n); *got = n as u32 * 4; 1 }
    fn EnumProcesses(to: *mut u32, room: u32, got: *mut u32) -> i32 { K32EnumProcesses(to, room, got) }
    // PROCESS_MEMORY_COUNTERS: what it has in memory now and had at most, and what's its own.
    fn K32GetProcessMemoryInfo(h: Handle, to: *mut u8, n: u32) -> i32 {
        let pid = if h == BAD { std::process::id() } else { k32::GetProcessId(h) };
        let (f, l) = (format!("/proc/{pid}/status"), long());
        if (n as usize) < 8 + 8 * l { set_error(err::ROOM); return 0 }
        let (now, most, own) = (kb(&f, "VmRSS"), kb(&f, "VmHWM"), kb(&f, "VmData"));
        std::ptr::write_bytes(to, 0, n as usize);
        *(to as *mut u32) = n;
        for (i, v) in [most, now, 0, 0, 0, 0, own, own, own].into_iter().enumerate() { if 8 + (i + 1) * l <= n as usize { put_long(to.add(8 + i * l), v); } }
        1
    }
    fn GetProcessMemoryInfo(h: Handle, to: *mut u8, n: u32) -> i32 { K32GetProcessMemoryInfo(h, to, n) }
    // PERFORMANCE_INFORMATION: counted in pages, how long a page is, then how many handles, programs and threads.
    fn K32GetPerformanceInfo(to: *mut u8, n: u32) -> i32 {
        let (m, l) = ("/proc/meminfo", long());
        if (n as usize) < 11 * l + 12 { set_error(facts::ERROR_BAD_LENGTH); return 0 }
        let p = |w: &str| kb(m, w) / 4096;
        std::ptr::write_bytes(to, 0, n as usize);
        *(to as *mut u32) = n;
        let all = p("MemTotal");
        for (i, v) in [p("Committed_AS"), all + p("SwapTotal"), p("Committed_AS"), all, p("MemAvailable"), p("Cached"), p("Slab"), p("SReclaimable"), p("SUnreclaim"), 4096].into_iter().enumerate() { put_long(to.add(l + i * l), v); }
        let programs = std::fs::read_dir("/proc").into_iter().flatten().flatten().filter(|e| e.file_name().to_string_lossy().parse::<u32>().is_ok()).count() as u32;
        let threads = std::fs::read_to_string("/proc/loadavg").unwrap_or_default().split(['/', ' ']).nth(4).and_then(|t| t.parse().ok()).unwrap_or(programs);
        let at = to.add(11 * l) as *mut u32;
        (*at, *at.add(1), *at.add(2)) = (0, programs, threads);
        1
    }
    fn GetPerformanceInfo(to: *mut u8, n: u32) -> i32 { K32GetPerformanceInfo(to, n) }
    fn GetProcessIoCounters(h: Handle, to: *mut u64) -> i32 { let t = std::fs::read_to_string(format!("/proc/{}/io", if h == BAD { std::process::id() } else { k32::GetProcessId(h) })).unwrap_or_default(); if t.is_empty() { set_error(err::DENIED); return 0 } let g = |w: &str| t.lines().find_map(|l| l.strip_prefix(w)?.trim().parse::<u64>().ok()).unwrap_or(0); *(to as *mut [u64; 6]) = [g("syscr:"), g("syscw:"), 0, g("rchar:"), g("wchar:"), 0]; 1 }


    fn HeapQueryInformation(h: Handle, what: u32, to: *mut u32, n: usize, got: *mut u8) -> i32 { if what != 0 { set_error(err::PARAMETER); return 0 } if !got.is_null() { put_long(got, 4); } if n < 4 { set_error(err::ROOM); return 0 } *to = 2; 1 }
    fn HeapWalk(h: Handle, p: usize) -> i32 { no() }
    fn ReplaceFileW(old: *const u16, new: *const u16, kept: *const u16, f: u32, a: usize, b: usize) -> i32 {
        if !path::real(&wide(old)).exists() { set_error(err::NOT_FOUND); return 0 }
        if !kept.is_null() && file::CopyFileW(old, kept, 0) == 0 { return 0 }
        file::MoveFileExW(new, old, 1)
    }
    fn AddDllDirectory(n: *const u16) -> usize { let p = path::real(&wide(n)); if !p.is_dir() { set_error(err::NOT_FOUND); return 0 } let mut m = FOLDERS.lock().unwrap(); let id = m.iter().map(|x| x.0).max().unwrap_or(0) + 16; m.push((id, p)); id }
    fn RemoveDllDirectory(id: usize) -> i32 { FOLDERS.lock().unwrap().retain(|x| x.0 != id); 1 }
    fn SetDllDirectoryW(n: *const u16) -> i32 { let mut m = FOLDERS.lock().unwrap(); m.retain(|x| x.0 != 1); let t = wide(n); if !t.is_empty() { m.insert(0, (1, path::real(&t))); } 1 }
    fn SetDllDirectoryA(n: *const u8) -> i32 { let t: Vec<u16> = w(&if n.is_null() { String::new() } else { narrow(n) }).into_iter().chain([0]).collect(); SetDllDirectoryW(t.as_ptr()) }
    fn GetUserGeoID(kind: u32) -> i32 { 244 }
    fn GetGeoInfoW(id: i32, what: u32, to: *mut u16, n: i32, l: u16) -> i32 { let t = match (id, what) { (244, 4) => "US", (244, 5) => "USA", (244, 8) => "United States", (244, 1) => "244", _ => { set_error(err::PARAMETER); return 0 } }; let v = w(t); if n > 0 { if (n as usize) <= v.len() { set_error(err::ROOM); return 0 } put(&v, to, n as usize); } v.len() as i32 + 1 }
    fn GetUserPreferredUILanguages(f: u32, many: *mut u32, to: *mut u16, n: *mut u32) -> i32 { let v: Vec<u16> = w(if f & 4 != 0 { "0409" } else { "en-US" }).into_iter().chain([0, 0]).collect(); *many = 1; let had = *n as usize; *n = v.len() as u32; if to.is_null() || had == 0 { return 1 } if had < v.len() { set_error(err::ROOM); return 0 } std::ptr::copy_nonoverlapping(v.as_ptr(), to, v.len()); 1 }
    fn VerLanguageNameW(l: u32, to: *mut u16, n: u32) -> u32 { put(&w(match l & 0xffff { 0x409 => "English (United States)", 0 => "Language Neutral", _ => "Unknown" }), to, n as usize) as u32 }
    // Keeping the PC awake isn't asked of the desktop yet.
    fn PowerCreateRequest(why: usize) -> Handle { set_error(NOT_SUPPORTED); BAD }
    fn PowerSetRequest(h: Handle, what: u32) -> i32 { set_error(err::HANDLE); 0 }
    fn PowerClearRequest(h: Handle, what: u32) -> i32 { set_error(err::HANDLE); 0 }
    // (only a wish, and Linux has no such one; it says which it was before)
    fn SetThreadIdealProcessor(h: Handle, n: u32) -> u32 { 0 }
    fn GetProcessWorkingSetSize(h: Handle, least: *mut u8, most: *mut u8) -> i32 { put_long(least, 200 * 1024); put_long(most, 1380 * 1024); 1 }
    fn SetProcessWorkingSetSize(h: Handle, least: usize, most: usize) -> i32 { 1 }
    fn QueryThreadCycleTime(h: Handle, to: *mut u64) -> i32 { let (mut a, mut b, mut k, mut u) = (0, 0, 0, 0); if k32::GetThreadTimes(h, &mut a, &mut b, &mut k, &mut u) == 0 { return 0 } *to = (k + u) * 300; 1 }
    fn RaiseFailFastException(r: *const u32, c: usize, f: u32) { run::end(if r.is_null() { 0xc000_0602 } else { *r }) }
    fn CheckRemoteDebuggerPresent(h: Handle, yes: *mut i32) -> i32 { *yes = 0; 1 }
    fn WTSGetActiveConsoleSessionId() -> u32 { 1 }
    fn CreateMemoryResourceNotification(what: u32) -> Handle { sync::CreateEventW(0, 1, what as i32, std::ptr::null()) }
    fn QueryMemoryResourceNotification(h: Handle, yes: *mut i32) -> i32 { *yes = (sync::wait(&[h], false, 0) == 0) as i32; 1 }
    fn CreateMutexExW(sec: usize, name: *const u16, f: u32, access: u32) -> Handle { sync::CreateMutexW(sec, (f & 1) as i32, name) }
    fn VirtualQueryEx(h: Handle, at: usize, to: *mut u8, n: usize) -> usize { if own(h) { k32::VirtualQuery(at, to as _, n) } else { 0 } }
    fn CancelSynchronousIo(h: Handle) -> i32 { set_error(facts::ERROR_NOT_FOUND); 0 }
    fn RtlCaptureStackBackTrace(skip: u32, n: u32, to: usize, sum: *mut u32) -> u16 { if !sum.is_null() { *sum = 0; } 0 }
    fn CaptureStackBackTrace(skip: u32, n: u32, to: usize, sum: *mut u32) -> u16 { if !sum.is_null() { *sum = 0; } 0 }
    fn WerRegisterRuntimeExceptionModule(n: usize, with: usize) -> i32 { NOT_DONE }
    fn GetProcessMitigationPolicy(h: Handle, what: u32, to: usize, n: usize) -> i32 { no() }
    fn IsApiSetImplemented(n: usize) -> i32 { 0 }

    // ntdll: asked by number. Only where its own block is.
    fn NtQueryInformationProcess(h: Handle, what: u32, to: *mut usize, n: u32, got: *mut u32) -> i32 { if what != 0 || !own(h) || long() == 4 { return NT_NOT_DONE } if n < 48 { return 0xc000_0004u32 as i32 } *(to as *mut [usize; 6]) = [0x103, *((run::teb() + 0x60) as *const usize), made().all as usize, 8, std::process::id() as usize, std::os::unix::process::parent_id() as usize]; if !got.is_null() { *got = 48; } 0 }
    fn NtQuerySystemInformation(what: u32, to: usize, n: u32, got: *mut u32) -> i32 { NT_NOT_DONE }
    fn NtQueryInformationFile(h: Handle, s: usize, to: usize, n: u32, what: u32) -> i32 { NT_NOT_DONE }

    // advapi32
    fn CryptCreateHash(p: usize, kind: u32, key: usize, f: u32, to: *mut usize) -> i32 { if !matches!(kind, 0x8003 | 0x8004 | 0x800c..=0x800e) { set_error(0x8009_0008); return 0 } let mut s = SUMS.lock().unwrap(); let s = s.get_or_insert_with(|| (HashMap::new(), 0x100)); s.1 += 4; s.0.insert(s.1, (kind, Vec::new())); put_long(to as _, s.1); 1 }
    fn CryptHashData(h: usize, d: *const u8, n: u32, f: u32) -> i32 { match SUMS.lock().unwrap().as_mut().and_then(|s| s.0.get_mut(&h)) { Some(s) => { s.1.extend(std::slice::from_raw_parts(d, n as usize)); 1 } None => { set_error(0x8009_0002); 0 } } }
    fn CryptGetHashParam(h: usize, what: u32, to: *mut u8, n: *mut u32, f: u32) -> i32 { let v = { let s = SUMS.lock().unwrap(); let Some((k, d)) = s.as_ref().and_then(|s| s.0.get(&h)) else { set_error(0x8009_0002); return 0 }; match what { 1 => k.to_le_bytes().to_vec(), 2 => summed(*k, d), 4 => (summed(*k, &[]).len() as u32).to_le_bytes().to_vec(), _ => { set_error(0x8009_000a); return 0 } } }; let had = *n as usize; *n = v.len() as u32; if to.is_null() { return 1 } if had < v.len() { set_error(facts::ERROR_MORE_DATA); return 0 } std::ptr::copy_nonoverlapping(v.as_ptr(), to, v.len()); 1 }
    fn CryptDestroyHash(h: usize) -> i32 { SUMS.lock().unwrap().as_mut().and_then(|s| s.0.remove(&h)).is_some() as i32 }
    // The system's own book of events isn't kept here; and for those who'd watch a program while it runs, nobody does.
    fn RegisterEventSourceW(a: usize, b: usize) -> Handle { no() as Handle }
    fn RegisterEventSourceA(a: usize, b: usize) -> Handle { no() as Handle }
    fn DeregisterEventSource(h: Handle) -> i32 { set_error(err::HANDLE); 0 }
    fn ReportEventW(h: Handle, k: u16, c: u16, id: u32, sid: usize, n: u16, m: u32, t: usize, d: usize) -> i32 { set_error(err::HANDLE); 0 }
    fn EventRegister(id: usize, f: usize, with: usize, h: *mut u64) -> u32 { *h = 0; 0 }
    fn EventUnregister(h: u64) -> u32 { 0 }
    fn EventWrite(h: u64, d: usize, n: u32, p: usize) -> u32 { 0 }
    fn EventWriteTransfer(h: u64, d: usize, a: usize, b: usize, n: u32, p: usize) -> u32 { 0 }
    fn EventSetInformation(h: u64, what: u32, p: usize, n: u32) -> u32 { NOT_SUPPORTED }
    fn GetCurrentHwProfileA(p: usize) -> i32 { no() }
    fn ImpersonateAnonymousToken(h: Handle) -> i32 { no() }
    fn ImpersonateLoggedOnUser(h: Handle) -> i32 { no() }
    fn SetThreadToken(h: usize, t: Handle) -> i32 { no() }
    fn CreateProcessWithLogonW(a: usize, b: usize, c: usize, d: u32, e: usize, f: usize, g: u32, h: usize, i: usize, j: usize, k: usize) -> i32 { no() }
    fn GetEffectiveRightsFromAclW(a: usize, t: usize, m: *mut u32) -> u32 { NOT_SUPPORTED }
    fn SetEntriesInAclW(n: u32, e: usize, was: usize, to: usize) -> u32 { NOT_SUPPORTED }
    fn SetNamedSecurityInfoW(n: usize, k: u32, what: u32, a: usize, b: usize, c: usize, d: usize) -> u32 { NOT_SUPPORTED }
    fn SetKernelObjectSecurity(h: Handle, what: u32, d: usize) -> i32 { no() }
    // (TRUSTEE: nobody else, no step further, a sid, of an unknown kind, and the sid)
    fn BuildTrusteeWithSidW(t: *mut u8, sid: usize) { let l = long(); put_long(t, 0); *(t.add(l) as *mut [u32; 3]) = [0, 0, 0]; put_long(t.add(if l == 8 { 24 } else { 16 }), sid); }

    // hid: devices that aren't mice or keyboards. There are none to ask (controllers come by XInput and DirectInput).
    fn HidD_GetHidGuid(to: *mut u32) { *(to as *mut [u32; 4]) = [0x4d1e_55b2, 0x11cf_f16f, 0x1100_cb88, 0x3000_0011] }
    fn HidD_GetAttributes(h: Handle, p: usize) -> u8 { set_error(err::HANDLE); 0 }
    fn HidD_GetPreparsedData(h: Handle, p: usize) -> u8 { set_error(err::HANDLE); 0 }
    fn HidD_FreePreparsedData(p: usize) -> u8 { 0 }
    fn HidD_GetProductString(h: Handle, p: usize, n: u32) -> u8 { set_error(err::HANDLE); 0 }
    fn HidD_GetManufacturerString(h: Handle, p: usize, n: u32) -> u8 { set_error(err::HANDLE); 0 }
    fn HidD_GetSerialNumberString(h: Handle, p: usize, n: u32) -> u8 { set_error(err::HANDLE); 0 }
    fn HidD_SetFeature(h: Handle, p: usize, n: u32) -> u8 { set_error(err::HANDLE); 0 }
    fn HidD_GetFeature(h: Handle, p: usize, n: u32) -> u8 { set_error(err::HANDLE); 0 }
    fn HidP_GetCaps(p: usize, c: usize) -> u32 { 0xc011_0001 }
    fn HidP_GetButtonCaps(k: u32, c: usize, n: *mut u16, p: usize) -> u32 { 0xc011_0001 }
    fn HidP_GetValueCaps(k: u32, c: usize, n: *mut u16, p: usize) -> u32 { 0xc011_0001 }
    fn HidP_GetData(k: u32, d: usize, n: *mut u32, p: usize, r: usize, m: u32) -> u32 { 0xc011_0001 }
    fn HidP_MaxDataListLength(k: u32, p: usize) -> u32 { 0 }
    fn HidP_SetUsageValue(k: u32, page: u16, c: u16, u: u16, v: u32, p: usize, r: usize, n: u32) -> u32 { 0xc011_0001 }
    fn HidP_SetUsages(k: u32, page: u16, c: u16, u: usize, n: *mut u32, p: usize, r: usize, m: u32) -> u32 { 0xc011_0001 }

    // setupapi, for who has the list that's always empty (devices.rs).
    fn SetupDiGetDeviceInterfaceDetailA(l: Handle, d: usize, to: usize, n: u32, need: *mut u32, i: usize) -> i32 { set_error(facts::ERROR_NO_MORE_ITEMS); 0 }
    fn SetupDiGetDeviceInterfaceDetailW(l: Handle, d: usize, to: usize, n: u32, need: *mut u32, i: usize) -> i32 { set_error(facts::ERROR_NO_MORE_ITEMS); 0 }
    fn SetupDiGetDeviceRegistryPropertyA(l: Handle, d: usize, what: u32, k: usize, to: usize, n: u32, need: *mut u32) -> i32 { set_error(facts::ERROR_NO_MORE_ITEMS); 0 }
    fn SetupDiGetDeviceRegistryPropertyW(l: Handle, d: usize, what: u32, k: usize, to: usize, n: u32, need: *mut u32) -> i32 { set_error(facts::ERROR_NO_MORE_ITEMS); 0 }
    fn SetupDiOpenDevRegKey(l: Handle, d: usize, a: u32, b: u32, c: u32, e: u32) -> Handle { set_error(facts::ERROR_NO_MORE_ITEMS); BAD }
    fn SetupDiOpenDeviceInterfaceRegKey(l: Handle, d: usize, a: u32, b: u32) -> Handle { set_error(facts::ERROR_NO_MORE_ITEMS); BAD }
    fn SetupDiGetDeviceInterfaceAlias(l: Handle, d: usize, g: usize, to: usize) -> i32 { set_error(facts::ERROR_NO_MORE_ITEMS); 0 }
    // (CR_NO_SUCH_DEVNODE)
    fn CM_Locate_DevNodeA(to: *mut u32, id: usize, f: u32) -> u32 { 13 }
    fn CM_Locate_DevNodeW(to: *mut u32, id: usize, f: u32) -> u32 { 13 }
    fn CM_Get_Parent(to: *mut u32, d: u32, f: u32) -> u32 { 13 }
    fn CM_Get_Device_IDA(d: u32, to: usize, n: u32, f: u32) -> u32 { 13 }
    fn CM_Get_DevNode_PropertyW(d: u32, k: usize, t: usize, to: usize, n: usize, f: u32) -> u32 { 13 }

    // imm32: writing in Chinese, Japanese or Korean isn't here yet.
    fn ImmSetCompositionStringW(c: usize, i: u32, a: usize, n: u32, b: usize, m: u32) -> i32 { 0 }
    fn ImmGetCandidateListW(c: usize, i: u32, to: usize, n: u32) -> u32 { 0 }
    fn ImmGetIMEFileNameA(l: usize, to: usize, n: u32) -> u32 { 0 }

    // netapi32, pdh, powrprof, secur32: who uses the PC, and how busy it is.
    fn NetUserEnum(s: usize, l: u32, f: u32, to: usize, n: u32, a: usize, b: usize, c: usize) -> u32 { NOT_SUPPORTED }
    fn NetUserGetInfo(s: usize, u: usize, l: u32, to: usize) -> u32 { NOT_SUPPORTED }
    fn NetUserGetLocalGroups(s: usize, u: usize, l: u32, f: u32, to: usize, n: u32, a: usize, b: usize) -> u32 { NOT_SUPPORTED }
    fn NetApiBufferFree(p: usize) -> u32 { 0 }
    fn PdhOpenQueryA(s: usize, with: usize, q: usize) -> u32 { 0xc000_0bb8 }
    fn PdhAddEnglishCounterW(q: usize, n: usize, with: usize, to: usize) -> u32 { 0xc000_0bbc }
    fn PdhCollectQueryData(q: usize) -> u32 { 0xc000_0bbc }
    fn PdhGetFormattedCounterValue(c: usize, f: u32, k: usize, to: usize) -> u32 { 0xc000_0bbc }
    fn PdhRemoveCounter(c: usize) -> u32 { 0xc000_0bbc }
    fn PdhCloseQuery(q: usize) -> u32 { 0xc000_0bbc }
    fn CallNtPowerInformation(what: u32, a: usize, n: u32, to: usize, m: u32) -> i32 { NT_NOT_DONE }
    fn LsaEnumerateLogonSessions(n: usize, to: usize) -> i32 { 0xc000_0022u32 as i32 }
    fn LsaGetLogonSessionData(a: usize, to: usize) -> i32 { 0xc000_0022u32 as i32 }
    fn LsaFreeReturnBuffer(p: usize) -> i32 { 0 }

    // ws2_32
    fn WSASendDisconnect(s: Handle, d: usize) -> i32 { net::shutdown(s, 1) }
    fn WSAAsyncGetHostByName(h: usize, m: u32, n: usize, to: usize, k: i32) -> Handle { set_error(facts::WSAEOPNOTSUPP); 0 }
    fn WSACancelAsyncRequest(h: Handle) -> i32 { set_error(facts::WSAEINVAL); -1 }

    // ole32
    fn CoCreateFreeThreadedMarshaler(a: usize, to: *mut u8) -> i32 { put_long(to, 0); NOT_DONE }
    fn CoSetProxyBlanket(p: usize, a: u32, b: u32, n: usize, l: u32, m: u32, i: usize, f: u32) -> i32 { 0x8000_4002u32 as i32 }
    fn CoInitializeSecurity(d: usize, n: i32, s: usize, r: usize, a: u32, b: u32, l: usize, f: u32, x: usize) -> i32 { 0 }
    fn CoIncrementMTAUsage(to: *mut u8) -> i32 { put_long(to, 1); 0 }
    fn CoMarshalInterThreadInterfaceInStream(id: usize, p: usize, to: *mut u8) -> i32 { put_long(to, 0); NOT_DONE }
    fn CoGetInterfaceAndReleaseStream(s: usize, id: usize, to: *mut u8) -> i32 { put_long(to, 0); NOT_DONE }
    fn RoGetActivationFactory(name: usize, id: usize, to: *mut u8) -> i32 { put_long(to, 0); 0x8004_0154u32 as i32 }
    fn UuidCreate(to: *mut u8) -> i32 { let mut b = [0u8; 16]; libc::getrandom(b.as_mut_ptr() as _, 16, 0); b[7] = b[7] & 15 | 0x40; b[8] = b[8] & 63 | 0x80; std::ptr::copy_nonoverlapping(b.as_ptr(), to, 16); 0 }

    // dwrite, uiautomationcore: letters drawn by DirectWrite, and programs read out loud.
    fn DWriteCreateFactory(kind: u32, id: usize, to: *mut u8) -> i32 { put_long(to, 0); NOT_DONE }
    fn UiaReturnRawElementProvider(h: usize, a: usize, b: isize, p: usize) -> isize { 0 }
    fn UiaHostProviderFromHwnd(h: usize, to: *mut u8) -> i32 { put_long(to, 0); NOT_DONE }
    fn UiaGetReservedNotSupportedValue(to: *mut u8) -> i32 { put_long(to, 0); NOT_DONE }
    fn UiaLookupId(k: u32, id: usize) -> i32 { 0 }
    fn UiaRaiseAutomationEvent(p: usize, id: i32) -> i32 { 0 }

    // shell32, shlwapi
    fn SHGetPropertyStoreForWindow(h: usize, id: usize, to: *mut u8) -> i32 { put_long(to, 0); NOT_DONE }
    fn SetCurrentProcessExplicitAppUserModelID(n: usize) -> i32 { 0 }
    fn Shell_NotifyIconGetRect(i: usize, r: usize) -> i32 { 0x8000_4005u32 as i32 }
    fn SHLoadIndirectString(from: *const u16, to: *mut u16, n: u32, x: usize) -> i32 { let t = wide(from); if t.starts_with('@') { return NOT_DONE } put(&w(&t), to, n as usize); 0 }
    fn AssocQueryStringW(f: u32, what: u32, a: usize, b: usize, to: usize, n: *mut u32) -> i32 { 0x8007_0483u32 as i32 }

    // user32: no touch and no pen come as such, and nothing is typed for another.
    fn CloseTouchInputHandle(h: usize) -> i32 { set_error(err::HANDLE); 0 }
    fn GetTouchInputInfo(h: usize, n: u32, to: usize, k: i32) -> i32 { set_error(err::HANDLE); 0 }
    fn GetPointerType(id: u32, to: *mut u32) -> i32 { set_error(err::PARAMETER); 0 }
    fn GetPointerPenInfo(id: u32, to: usize) -> i32 { set_error(err::PARAMETER); 0 }
    fn LogicalToPhysicalPointForPerMonitorDPI(h: usize, p: usize) -> i32 { 1 }
    fn PhysicalToLogicalPointForPerMonitorDPI(h: usize, p: usize) -> i32 { 1 }
    fn SendInput(n: u32, p: usize, size: i32) -> u32 { set_error(err::DENIED); 0 }
    fn DwmGetCompositionTimingInfo(h: usize, p: usize) -> i32 { 0x8000_4005u32 as i32 }
    fn midiInGetErrorTextA(e: u32, to: *mut u8, n: u32) -> u32 { put(b"There's no such music device.", to, n as usize); 0 }
    fn SymLoadModuleEx(h: Handle, f: Handle, a: usize, b: usize, at: u64, n: u32, d: usize, k: u32) -> u64 { set_error(err::HANDLE); 0 }
    fn SymRegisterFunctionEntryCallback64(h: Handle, f: usize, with: u64) -> i32 { set_error(err::HANDLE); 0 }
}

/// The C library's: their caller takes what it gave off the stack.
pub mod c {
    use super::*;
    use crate::{crt, crt_more};
    mod real { extern "C" { pub fn exp2f(x: f32) -> f32; pub fn cbrtf(x: f32) -> f32; pub fn coshf(x: f32) -> f32; pub fn sinhf(x: f32) -> f32; pub fn tanhf(x: f32) -> f32; pub fn acoshf(x: f32) -> f32; pub fn asinhf(x: f32) -> f32; pub fn atanhf(x: f32) -> f32; pub fn nearbyintf(x: f32) -> f32; pub fn ilogbf(x: f32) -> i32; pub fn strtof(p: *const u8, e: *mut *const u8) -> f32; } }
    /// One of ours by its name without _l: here every place writes the same way.
    macro_rules! same { ($n:literal, $t:ty) => { { static P: AtomicUsize = AtomicUsize::new(0); let mut f = P.load(Relaxed); if f == 0 { f = crt::find($n).or_else(|| crt_more::find($n)).expect($n); P.store(f, Relaxed); } std::mem::transmute::<usize, $t>(f) } } }
    type C16 = unsafe extern "win64" fn(u16) -> i32;
    type C32 = unsafe extern "win64" fn(i32) -> i32;
    win! {
        fn _iswalpha_l(c: u16, l: usize) -> i32 { same!("iswalpha", C16)(c) }
        fn _iswcntrl_l(c: u16, l: usize) -> i32 { same!("iswcntrl", C16)(c) }
        fn _iswdigit_l(c: u16, l: usize) -> i32 { same!("iswdigit", C16)(c) }
        fn _iswlower_l(c: u16, l: usize) -> i32 { same!("iswlower", C16)(c) }
        fn _iswprint_l(c: u16, l: usize) -> i32 { same!("iswprint", C16)(c) }
        fn _iswpunct_l(c: u16, l: usize) -> i32 { same!("iswpunct", C16)(c) }
        fn _iswspace_l(c: u16, l: usize) -> i32 { same!("iswspace", C16)(c) }
        fn _iswupper_l(c: u16, l: usize) -> i32 { same!("iswupper", C16)(c) }
        fn _iswxdigit_l(c: u16, l: usize) -> i32 { same!("iswxdigit", C16)(c) }
        fn _towlower_l(c: u16, l: usize) -> u16 { same!("towlower", unsafe extern "win64" fn(u16) -> u16)(c) }
        fn _towupper_l(c: u16, l: usize) -> u16 { same!("towupper", unsafe extern "win64" fn(u16) -> u16)(c) }
        fn _tolower_l(c: i32, l: usize) -> i32 { same!("tolower", C32)(c) }
        fn _toupper_l(c: i32, l: usize) -> i32 { same!("toupper", C32)(c) }
        fn _isctype_l(c: i32, kind: i32, l: usize) -> i32 { crate::games::_isctype(c, kind) }
        fn _strcoll_l(a: usize, b: usize, l: usize) -> i32 { crt::strcoll(a, b) }
        fn _wcscoll_l(a: *const u16, b: *const u16, l: usize) -> i32 { crt::wcscmp(a, b) }
        fn _strxfrm_l(to: *mut u8, from: *const u8, n: usize, l: usize) -> usize { let b = std::ffi::CStr::from_ptr(from as _).to_bytes(); if n > b.len() { put(b, to, n); } b.len() }
        fn _wcsxfrm_l(to: *mut u16, from: *const u16, n: usize, l: usize) -> usize { let b = crt::a16(from as u64); if n > b.len() { put(&b, to, n); } b.len() }
        fn _strtod_l(p: *const u8, e: *mut u8, l: usize) -> f64 { let mut q = std::ptr::null_mut(); let v = libc::strtod(p as _, &mut q); if !e.is_null() { put_long(e, q as usize); } v }
        fn _strtoi64_l(p: *const u8, e: *mut u8, b: i32, l: usize) -> i64 { let mut q = std::ptr::null_mut(); let v = libc::strtoll(p as _, &mut q, b); if !e.is_null() { put_long(e, q as usize); } v }
        fn _strtoui64_l(p: *const u8, e: *mut u8, b: i32, l: usize) -> u64 { let mut q = std::ptr::null_mut(); let v = libc::strtoull(p as _, &mut q, b); if !e.is_null() { put_long(e, q as usize); } v }
        fn wcstof(p: *const u16, e: *mut u8) -> f32 { let t: Vec<u8> = crt::a16(p as u64).iter().map(|c| if *c < 128 { *c as u8 } else { b'?' }).chain([0]).collect(); let mut q = std::ptr::null(); let v = real::strtof(t.as_ptr(), &mut q); if !e.is_null() { put_long(e, p as usize + (q as usize - t.as_ptr() as usize) * 2); } v }
        fn _strftime_l(to: usize, n: usize, f: usize, p: *const u8, l: usize) -> usize { crt::strftime(to, n, f, p) }
        fn _mbtowc_l(to: *mut u16, from: *const u8, n: usize, l: usize) -> i32 { same!("mbtowc", unsafe extern "win64" fn(*mut u16, *const u8, usize) -> i32)(to, from, n) }
        fn mbsrtowcs(to: *mut u16, from: *mut u8, n: usize, state: usize) -> usize {
            let p = get_long(from) as *const u8;
            let v = w(&String::from_utf8_lossy(std::ffi::CStr::from_ptr(p as _).to_bytes()));
            if to.is_null() { return v.len() }
            let k = v.len().min(n);
            std::ptr::copy_nonoverlapping(v.as_ptr(), to, k);
            // (all of it: then it ends with a 0, and there's nothing left to read)
            if k < n { *to.add(k) = 0; put_long(from, 0); } else { put_long(from, p as usize + String::from_utf16_lossy(&v[..k]).len()); }
            k
        }
        fn wcrtomb_s(got: *mut u8, to: *mut u8, room: usize, c: u16, state: usize) -> i32 {
            let say = |n: usize| if !got.is_null() { put_long(got, n) };
            if to.is_null() { say(1); return 0 }
            let mut b = [0u8; 4];
            let Some(t) = char::from_u32(c as u32) else { *to = 0; say(usize::MAX); return 42 };
            let t = t.encode_utf8(&mut b);
            if t.len() > room { return 34 }
            std::ptr::copy_nonoverlapping(t.as_ptr(), to, t.len());
            say(t.len());
            0
        }
        fn _aligned_realloc(p: usize, n: usize, a: usize) -> usize {
            if p == 0 { return crt::_aligned_malloc(n, a) }
            if n == 0 { crt::_aligned_free(p); return 0 }
            let q = crt::_aligned_malloc(n, a);
            if q != 0 { std::ptr::copy_nonoverlapping(p as *const u8, q as *mut u8, libc::malloc_usable_size(p as _).min(n)); crt::_aligned_free(p); }
            q
        }
        fn __sys_nerr() -> usize { static N: AtomicU32 = AtomicU32::new(43); &N as *const _ as usize }
        fn div(a: i32, b: i32) -> u64 { (a.wrapping_div(b) as u32 as u64) | (a.wrapping_rem(b) as u32 as u64) << 32 }
        fn ldiv(a: i32, b: i32) -> u64 { div(a, b) }
        fn lldiv(to: *mut u8, a: i64, b: i64) -> *mut u8 { (to as *mut [i64; 2]).write_unaligned([a.wrapping_div(b), a.wrapping_rem(b)]); to }
        // C++'s files read where a FILE keeps what it read ahead: here that's always empty, so they ask for each letter.
        fn _get_stream_buffer_pointers(f: usize, a: *mut u8, b: *mut u8, n: *mut u8) -> i32 {
            static ALL: Mutex<Vec<(usize, usize)>> = Mutex::new(Vec::new());
            let mut all = ALL.lock().unwrap();
            let p = all.iter().find(|x| x.0 == f).map(|x| x.1).unwrap_or_else(|| { let p = crate::old::malloc(32); std::ptr::write_bytes(p as *mut u8, 0, 32); all.push((f, p)); p });
            for (o, k) in [(a, 0), (b, 8), (n, 16)] { if !o.is_null() { put_long(o, p + k); } }
            0
        }
        fn exp2f(x: f32) -> f32 { real::exp2f(x) }
        fn cbrtf(x: f32) -> f32 { real::cbrtf(x) }
        fn coshf(x: f32) -> f32 { real::coshf(x) }
        fn sinhf(x: f32) -> f32 { real::sinhf(x) }
        fn tanhf(x: f32) -> f32 { real::tanhf(x) }
        fn acoshf(x: f32) -> f32 { real::acoshf(x) }
        fn asinhf(x: f32) -> f32 { real::asinhf(x) }
        fn atanhf(x: f32) -> f32 { real::atanhf(x) }
        fn nearbyintf(x: f32) -> f32 { real::nearbyintf(x) }
        fn ilogbf(x: f32) -> i32 { real::ilogbf(x) }
        fn fmaf(x: f32, y: f32, z: f32) -> f32 { x.mul_add(y, z) }
        fn modff(x: f32, whole: *mut f32) -> f32 { *whole = x.trunc(); if x.is_infinite() { 0f32.copysign(x) } else { (x - x.trunc()).copysign(x) } }
        fn _copysignf(x: f32, y: f32) -> f32 { x.copysign(y) }
        fn _isnanf(x: f32) -> i32 { x.is_nan() as i32 }
        fn iswascii(c: u16) -> i32 { (c < 128) as i32 }
        fn __strncnt(p: *const u8, n: usize) -> usize { libc::strnlen(p as _, n) }
        fn _wgetenv_s(got: *mut u8, to: *mut u16, room: usize, k: *const u16) -> i32 { let v = k32::env_get(&wide(k)).map(|v| w(&v)); let n = v.as_ref().map_or(0, |v| v.len() + 1); put_long(got, n); if room > 0 && !to.is_null() { *to = 0; } if n == 0 || room == 0 { return 0 } if n > room { return 34 } put(&v.unwrap(), to, room); 0 }
        fn _resetstkoflw() -> i32 { 0 }
        fn _getmaxstdio() -> i32 { 512 }
        fn _setmaxstdio(n: i32) -> i32 { if (20..=8192).contains(&n) { n } else { -1 } }
        fn _fstat(n: i32, to: *mut u8) -> i32 { crate::fds::_fstat64i32(n, to) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sum_is_the_one_everybody_has() {
        let hex = |v: Vec<u8>| v.iter().map(|b| format!("{b:02x}")).collect::<String>();
        assert_eq!(hex(md5(b"")), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(hex(md5(b"message digest")), "f96b697d7cb7938d525a2f31aaf161d0");
        assert_eq!(hex(summed(0x8004, b"abc")), "a9993e364706816aba3e25717850c26c9cd0d89d");
    }

    #[test]
    fn what_shares_what() {
        assert_eq!(bits("0-2,5\n"), 0b100111);
        for (l, n) in [(8, 32), (4, 24)] {
            let v = logical(l);
            assert!(!v.is_empty() && v.len() % n == 0);
            let e = logical_ex(0xffff, l);
            let (mut at, mut kinds) = (0, 0u32);
            while at < e.len() { kinds |= 1 << e[at]; at += u32::from_le_bytes(e[at + 4..at + 8].try_into().unwrap()) as usize; }
            assert!(at == e.len() && kinds & 0b11011 == 0b11011);
        }
    }
}
