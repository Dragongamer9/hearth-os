//! The few functions of other .dlls that a program without windows asks for.

use crate::{run, win::*};

win! {
    fn InitializeSListHead(h: *mut u64) { *h = 0; *h.add(1) = 0 }
    fn SystemFunction036(p: usize, n: u32) -> u8 { (libc::getrandom(p as _, n as usize, 0) == n as isize) as u8 }
    fn BCryptGenRandom(a: usize, p: usize, n: u32, f: u32) -> i32 { let mut done = 0; while done < n as usize { let r = libc::getrandom((p + done) as _, (n as usize - done).min(256), 0); if r <= 0 { return -1 } done += r as usize; } 0 }
    fn GetUserNameW(to: *mut u16, n: *mut u32) -> i32 { let v = w(&crate::path::places().user); let r = put(&v, to, *n as usize); *n = v.len() as u32 + 1; (r as usize == v.len()) as i32 }
    fn GetUserNameA(to: *mut u8, n: *mut u32) -> i32 { let v = crate::path::places().user.clone(); let r = put(v.as_bytes(), to, *n as usize); *n = v.len() as u32 + 1; (r as usize == v.len()) as i32 }
    fn CommandLineToArgvW(line: *const u16, n: *mut i32) -> usize { let a = run::apart(&wide(line)); *n = a.len() as i32; let mut v: Vec<usize> = a.iter().map(|a| keep_w(a) as usize).collect(); v.push(0); let p = crate::k32::LocalAlloc(0, v.len() * 8); std::ptr::copy_nonoverlapping(v.as_ptr(), p as *mut usize, v.len()); p }
}
