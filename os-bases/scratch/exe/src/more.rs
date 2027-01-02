//! The few functions of other .dlls that a program without windows asks for.

use crate::{file, k32, path, run, win::*};

/// Which processors a thread may run on; gives which it could before.
unsafe fn only_on(tid: i32, mask: usize) -> Option<usize> {
    let (mut was, mut set): (libc::cpu_set_t, libc::cpu_set_t) = (std::mem::zeroed(), std::mem::zeroed());
    for i in (0..64).filter(|i| mask >> i & 1 != 0) { libc::CPU_SET(i, &mut set); }
    let n = size_of::<libc::cpu_set_t>();
    if libc::sched_getaffinity(tid, n, &mut was) != 0 || libc::sched_setaffinity(tid, n, &set) != 0 { set_error(err::PARAMETER); return None }
    Some((0..64).filter(|i| libc::CPU_ISSET(*i, &was)).map(|i| 1usize << i).sum())
}

// A list that many threads put things on and take them off: the first one, and how many, each as long as an address. What's on it leads to the next itself.
static LISTS: std::sync::Mutex<()> = std::sync::Mutex::new(());
unsafe fn long_at(p: usize) -> usize { if crate::old::on() { *(p as *const u32) as usize } else { *(p as *const usize) } }
unsafe fn set_long(p: usize, v: usize) { if crate::old::on() { *(p as *mut u32) = v as u32 } else { *(p as *mut usize) = v } }
fn second() -> usize { if crate::old::on() { 4 } else { 8 } }

win! {
    fn InterlockedPushEntrySList(h: usize, e: usize) -> usize { let _l = LISTS.lock().unwrap(); let was = long_at(h); set_long(e, was); set_long(h, e); set_long(h + second(), long_at(h + second()) + 1); was }
    fn InterlockedPopEntrySList(h: usize) -> usize { let _l = LISTS.lock().unwrap(); let e = long_at(h); if e != 0 { set_long(h, long_at(e)); set_long(h + second(), long_at(h + second()) - 1); } e }
    fn InterlockedFlushSList(h: usize) -> usize { let _l = LISTS.lock().unwrap(); let e = long_at(h); set_long(h, 0); set_long(h + second(), 0); e }
    fn QueryDepthSList(h: usize) -> u16 { let _l = LISTS.lock().unwrap(); long_at(h + second()) as u16 }
    fn lstrcpynA(to: *mut u8, t: *const u8, n: i32) -> *mut u8 { if n > 0 { let k = libc::strnlen(t as _, n as usize - 1); std::ptr::copy(t, to, k); *to.add(k) = 0; } to }
    fn lstrcpynW(to: *mut u16, t: *const u16, n: i32) -> *mut u16 { if n > 0 { let mut k = 0; while k < n as usize - 1 && *t.add(k) != 0 { k += 1; } std::ptr::copy(t, to, k); *to.add(k) = 0; } to }
    fn InitializeSListHead(h: *mut u64) { *h = 0; *h.add(1) = 0 }
    fn SystemFunction036(p: usize, n: u32) -> u8 { (libc::getrandom(p as _, n as usize, 0) == n as isize) as u8 }
    fn BCryptGenRandom(a: usize, p: usize, n: u32, f: u32) -> i32 { let mut done = 0; while done < n as usize { let r = libc::getrandom((p + done) as _, (n as usize - done).min(256), 0); if r <= 0 { return -1 } done += r as usize; } 0 }
    fn GetUserNameW(to: *mut u16, n: *mut u32) -> i32 { let v = w(&crate::path::places().user); let r = put(&v, to, *n as usize); *n = v.len() as u32 + 1; (r as usize == v.len()) as i32 }
    fn GetUserNameA(to: *mut u8, n: *mut u32) -> i32 { let v = crate::path::places().user.clone(); let r = put(v.as_bytes(), to, *n as usize); *n = v.len() as u32 + 1; (r as usize == v.len()) as i32 }
    fn CommandLineToArgvW(line: *const u16, n: *mut i32) -> usize { let a = run::apart(&wide(line)); *n = a.len() as i32; let mut v: Vec<usize> = a.iter().map(|a| keep_w(a) as usize).collect(); v.push(0); let p = crate::k32::LocalAlloc(0, v.len() * 8); std::ptr::copy_nonoverlapping(v.as_ptr(), p as *mut usize, v.len()); p }

    fn SetThreadAffinityMask(h: Handle, mask: usize) -> usize { only_on(k32::GetThreadId(h) as i32, mask).unwrap_or(0) }
    fn SetProcessAffinityMask(h: Handle, mask: usize) -> i32 {
        let Ok(all) = std::fs::read_dir(format!("/proc/{}/task", k32::GetProcessId(h))) else { set_error(err::HANDLE); return 0 };
        for t in all.flatten().filter_map(|t| t.file_name().to_string_lossy().parse().ok()) { if only_on(t, mask).is_none() { return 0 } }
        1
    }
    fn CreateHardLinkW(new: *const u16, old: *const u16, s: usize) -> i32 { ok(std::fs::hard_link(path::real(&wide(old)), path::real(&wide(new)))) }
    fn MoveFileWithProgressW(a: *const u16, b: *const u16, told: usize, with: usize, f: u32) -> i32 { file::MoveFileExW(a, b, f) }
    fn GetDiskFreeSpaceW(n: *const u16, sectors: *mut u32, bytes: *mut u32, free: *mut u32, all: *mut u32) -> i32 {
        let Some((f, a)) = file::space(&wide(n)) else { return 0 };
        // (counted in pieces of 4096 bytes; a big disk has more of them than fit, and Windows says the most then too)
        for (p, v) in [(sectors, 8), (bytes, 512), (free, f / 4096), (all, a / 4096)] { if !p.is_null() { *p = v.min(u32::MAX as u64) as u32; } }
        1
    }
    fn GetLogicalDriveStringsW(n: u32, to: *mut u16) -> u32 { let l = path::places().letters(); let mut t = String::new(); for i in (0..26u8).filter(|i| l >> i & 1 != 0) { t.push((b'A' + i) as char); t.push_str(":\\\0"); } put(&w(&t), to, n as usize) }
    // A day and a time the way DOS wrote them: years from 1980, and every other second.
    fn FileTimeToDosDateTime(t: *const u64, day: *mut u16, time: *mut u16) -> i32 {
        let mut p: k32::Parts = [0; 8];
        k32::FileTimeToSystemTime(t, &mut p);
        if !(1980..2108).contains(&p[0]) { set_error(err::PARAMETER); return 0 }
        (*day, *time) = ((p[0] - 1980) << 9 | p[1] << 5 | p[3], p[4] << 11 | p[5] << 5 | p[6] / 2);
        1
    }
    fn DosDateTimeToFileTime(day: u16, time: u16, t: *mut u64) -> i32 { let p: k32::Parts = [(day >> 9) + 1980, day >> 5 & 15, 0, day & 31, time >> 11, time >> 5 & 63, (time & 31) * 2, 0]; if p[1] == 0 || p[1] > 12 || p[3] == 0 { set_error(err::PARAMETER); return 0 } k32::SystemTimeToFileTime(&p, t) }
    fn OpenEventW(access: u32, inherit: i32, name: *const u16) -> Handle { k32::known(&wide(name)) }
    fn OpenEventA(access: u32, inherit: i32, name: *const u8) -> Handle { k32::known(&narrow(name)) }
    fn OpenMutexW(access: u32, inherit: i32, name: *const u16) -> Handle { k32::known(&wide(name)) }
    fn OpenMutexA(access: u32, inherit: i32, name: *const u8) -> Handle { k32::known(&narrow(name)) }
    fn OpenSemaphoreW(access: u32, inherit: i32, name: *const u16) -> Handle { k32::known(&wide(name)) }
    fn OpenFileMappingW(access: u32, inherit: i32, name: *const u16) -> Handle { k32::known(&wide(name)) }
    fn OpenFileMappingA(access: u32, inherit: i32, name: *const u8) -> Handle { k32::known(&narrow(name)) }
    // (names of files are UTF-8 either way here)
    fn SetFileApisToOEM() {}
    fn SetFileApisToANSI() {}
    // One letter (given instead of an address), or a whole text in its place.
    fn CharUpperW(t: usize) -> usize { let up = |c: u16| char::from_u32(c as u32).and_then(|c| { let mut u = c.to_uppercase(); u.next().filter(|_| u.next().is_none()) }).map_or(c, |u| u as u32 as u16); if t < 65536 { return up(t as u16) as usize } let mut p = t as *mut u16; while *p != 0 { *p = up(*p); p = p.add(1); } t }
    fn CharLowerW(t: usize) -> usize { let low = |c: u16| char::from_u32(c as u32).and_then(|c| c.to_lowercase().next()).map_or(c, |u| u as u32 as u16); if t < 65536 { return low(t as u16) as usize } let mut p = t as *mut u16; while *p != 0 { *p = low(*p); p = p.add(1); } t }
}
