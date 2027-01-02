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

win! {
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
    // What a device can do besides reading and writing: none of ours has any of it, which Windows says with "incorrect function".
    fn DeviceIoControl(h: Handle, code: u32, from: usize, n: u32, to: usize, room: u32, got: *mut u32, o: usize) -> i32 { if !got.is_null() { *got = 0; } set_error(1); 0 }
    // One letter (given instead of an address), or a whole text in its place.
    fn CharUpperW(t: usize) -> usize { let up = |c: u16| char::from_u32(c as u32).and_then(|c| { let mut u = c.to_uppercase(); u.next().filter(|_| u.next().is_none()) }).map_or(c, |u| u as u32 as u16); if t < 65536 { return up(t as u16) as usize } let mut p = t as *mut u16; while *p != 0 { *p = up(*p); p = p.add(1); } t }
    fn CharLowerW(t: usize) -> usize { let low = |c: u16| char::from_u32(c as u32).and_then(|c| c.to_lowercase().next()).map_or(c, |u| u as u32 as u16); if t < 65536 { return low(t as u16) as usize } let mut p = t as *mut u16; while *p != 0 { *p = low(*p); p = p.add(1); } t }
    // What a user is allowed: an ordinary one, who has none of the special rights. Asking for one is answered the way Windows answers such a user.
    fn OpenProcessToken(h: Handle, access: u32, out: *mut Handle) -> i32 { *out = k32::add(k32::Thing::Event { by_hand: true, on: std::sync::Mutex::new(true) }); 1 }
    fn LookupPrivilegeValueW(pc: *const u16, name: *const u16, id: *mut u64) -> i32 {
        const ALL: &[(&str, u64)] = &[("SeCreateTokenPrivilege", 2), ("SeAssignPrimaryTokenPrivilege", 3), ("SeLockMemoryPrivilege", 4), ("SeIncreaseQuotaPrivilege", 5), ("SeTcbPrivilege", 7), ("SeSecurityPrivilege", 8), ("SeTakeOwnershipPrivilege", 9), ("SeLoadDriverPrivilege", 10), ("SeSystemtimePrivilege", 12), ("SeIncreaseBasePriorityPrivilege", 14), ("SeCreatePagefilePrivilege", 15), ("SeBackupPrivilege", 17), ("SeRestorePrivilege", 18), ("SeShutdownPrivilege", 19), ("SeDebugPrivilege", 20), ("SeChangeNotifyPrivilege", 23), ("SeManageVolumePrivilege", 28), ("SeImpersonatePrivilege", 29), ("SeCreateSymbolicLinkPrivilege", 35)];
        let n = wide(name);
        match ALL.iter().find(|x| x.0.eq_ignore_ascii_case(&n)) { Some(x) => { id.write_unaligned(x.1); 1 } None => { set_error(1313); 0 } }
    }
    fn LookupPrivilegeValueA(pc: *const u8, name: *const u8, id: *mut u64) -> i32 { let mut n = w(&narrow(name)); n.push(0); LookupPrivilegeValueW(std::ptr::null(), n.as_ptr(), id) }
    fn AdjustTokenPrivileges(h: Handle, off: i32, new: usize, n: u32, was: *mut u32, got: *mut u32) -> i32 { if !was.is_null() { *was = 0; } if !got.is_null() { *got = 4; } set_error(if off != 0 { 0 } else { 1300 }); 1 }
}
