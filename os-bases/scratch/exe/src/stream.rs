//! Streams (IStream): a piece of memory or a file that's read and written from a place in it that moves on. Pictures, settings and what's copied go through these.

use std::{fs::File, os::unix::fs::FileExt, sync::{Arc, Mutex}};

use crate::{com::{self, bad, long, word, Guid, Hr, ARGUMENT, FAIL, NO, OK, POINTER}, facts::{IID_ISequentialStream, IID_IStream}, k32, path, win::*};

const WRONG_WAY: Hr = bad(0x8003_0001);
const NO_FILE: Hr = bad(0x8003_0002);
const DENIED: Hr = bad(0x8003_0005);
const FULL: Hr = bad(0x8003_0070);

/// Memory: where it is, how much of it counts, and whether it goes with the stream. A file: itself and its name.
enum Is { Memory(Mutex<(usize, usize)>, bool), File(File, String) }
impl Drop for Is { fn drop(&mut self) { if let Is::Memory(m, true) = self { unsafe { k32::GlobalFree(m.lock().unwrap().0); } } } }
impl Is {
    fn len(&self) -> u64 { match self { Is::Memory(m, _) => m.lock().unwrap().1 as u64, Is::File(f, _) => f.metadata().map_or(0, |m| m.len()) } }
    unsafe fn read(&self, at: u64, to: *mut u8, n: usize) -> Result<usize, Hr> {
        match self {
            Is::Memory(m, _) => { let m = m.lock().unwrap(); let k = n.min(m.1.saturating_sub(at as usize)); if k > 0 { std::ptr::copy_nonoverlapping((m.0 + at as usize) as *const u8, to, k); } Ok(k) }
            Is::File(f, _) => { let b = std::slice::from_raw_parts_mut(to, n); let mut k = 0; while k < n { match f.read_at(&mut b[k..], at + k as u64) { Ok(0) => break, Ok(x) => k += x, Err(_) => return Err(DENIED) } } Ok(k) }
        }
    }
    unsafe fn write(&self, at: u64, from: *const u8, n: usize) -> Result<(), Hr> {
        match self {
            Is::Memory(m, _) => { let end = at as usize + n; if end > m.lock().unwrap().1 { self.set_len(end as u64)?; } let m = m.lock().unwrap(); std::ptr::copy_nonoverlapping(from, (m.0 + at as usize) as *mut u8, n); Ok(()) }
            Is::File(f, _) => f.write_all_at(std::slice::from_raw_parts(from, n), at).map_err(|e| if matches!(e.raw_os_error(), Some(libc::ENOSPC | libc::EDQUOT)) { FULL } else { DENIED }),
        }
    }
    unsafe fn set_len(&self, n: u64) -> Result<(), Hr> {
        match self {
            // (more room than is needed, so that a stream that grows by a little each time isn't moved each time)
            Is::Memory(m, _) => { let mut m = m.lock().unwrap(); let n = n as usize; if n > k32::GlobalSize(m.0) { let p = k32::GlobalReAlloc(m.0, n.max(m.1 * 2), 0x42); if p == 0 { return Err(FULL) } m.0 = p; } if n > m.1 { std::ptr::write_bytes((m.0 + m.1) as *mut u8, 0, n - m.1); } m.1 = n; Ok(()) }
            Is::File(f, _) => f.set_len(n).map_err(|_| DENIED),
        }
    }
}
struct Stream { is: Arc<Is>, at: Mutex<u64> }
face! { STREAM for Stream: [IID_IStream, IID_ISequentialStream] {
    fn Read(me, to: *mut u8, n: u32, got: *mut u32) -> Hr { let mut at = me.at.lock().unwrap(); match me.is.read(*at, to, n as usize) { Ok(k) => { *at += k as u64; if !got.is_null() { *got = k as u32; } // (at the end of a file there's less than was asked for, and it says so; of memory it doesn't, as on Windows)
        if k == n as usize || matches!(&*me.is, Is::Memory(..)) { OK } else { NO } } Err(e) => e } }
    fn Write(me, from: *const u8, n: u32, got: *mut u32) -> Hr { let mut at = me.at.lock().unwrap(); let r = me.is.write(*at, from, n as usize); if !got.is_null() { *got = if r.is_ok() { n } else { 0 }; } match r { Ok(()) => { *at += n as u64; OK } Err(e) => e } }
    fn Seek(me, by: i64, from: u32, out: *mut u64) -> Hr { let mut at = me.at.lock().unwrap(); let base = match from { 0 => 0, 1 => *at as i64, 2 => me.is.len() as i64, _ => return WRONG_WAY }; let Some(n) = base.checked_add(by).filter(|n| *n >= 0) else { return WRONG_WAY }; *at = n as u64; if !out.is_null() { *out = n as u64; } OK }
    fn SetSize(me, n: u64) -> Hr { me.is.set_len(n).err().unwrap_or(OK) }
    fn CopyTo(me, to: usize, n: u64, read: *mut u64, wrote: *mut u64) -> Hr {
        let (b, done) = (com::Low::room(65536), com::Low::room(4));
        let (mut r, mut w, mut how) = (0u64, 0u64, OK);
        while r < n {
            let k = { let mut at = me.at.lock().unwrap(); match me.is.read(*at, b.at() as *mut u8, (n - r).min(65536) as usize) { Ok(k) => { *at += k as u64; k } Err(e) => { how = e; break } } };
            if k == 0 { break }
            r += k as u64;
            how = ask!(to, 4, (usize, u32, usize) -> Hr, b.at(), k as u32, done.at());
            if how < 0 { break }
            w += *(done.at() as *const u32) as u64;
        }
        if !read.is_null() { *read = r; }
        if !wrote.is_null() { *wrote = w; }
        how.min(OK)
    }
    fn Commit(me, how: u32) -> Hr { OK }
    fn Revert(me) -> Hr { OK }
    fn LockRegion(me, at: u64, n: u64, how: u32) -> Hr { WRONG_WAY }
    fn UnlockRegion(me, at: u64, n: u64, how: u32) -> Hr { WRONG_WAY }
    // STATSTG: its name, 2 for a stream, how long it is, three times, and how it was opened
    fn Stat(me, to: usize, how: u32) -> Hr {
        if to == 0 { return POINTER }
        let less = if long() == 4 { 8 } else { 0 };
        std::ptr::write_bytes(to as *mut u8, 0, 80 - less);
        if let (Is::File(_, n), 0) = (&*me.is, how & 1) { com::set_word(to, com::keep_text(n)); }
        *((to + long()) as *mut u32) = 2;
        *((to + 16 - less) as *mut u64) = me.is.len();
        if let Is::File(f, _) = &*me.is { if let Ok(t) = f.metadata().and_then(|m| m.modified()) { *((to + 24 - less) as *mut u64) = k32::filetime(t); } }
        *((to + 48 - less) as *mut u32) = 2;
        OK
    }
    fn Clone(me, out: *mut usize) -> Hr { let at = *me.at.lock().unwrap(); *out = com::make(Stream { is: me.is.clone(), at: Mutex::new(at) }, [&STREAM]).given(0); OK }
} }
#[cfg(test)]
pub fn tables() -> Vec<(&'static [&'static str], &'static com::Table)> { vec![(&[], &STREAM)] }

fn give(is: Is) -> usize { com::make(Stream { is: Arc::new(is), at: Mutex::new(0) }, [&STREAM]).given(0) }
unsafe fn file(n: &str, how: u32, make: bool, out: *mut usize) -> Hr {
    if out.is_null() { return POINTER }
    *out = 0;
    let (n, write) = (path::whole(n), how & 3 != 0);
    let new = how & 0x1000 != 0 || make;
    match std::fs::OpenOptions::new().read(true).write(write || new).create(new).truncate(how & 0x1000 != 0).open(path::real(&n)) {
        Ok(f) => { *out = give(Is::File(f, n.rsplit('\\').next().unwrap_or("").into())); OK }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => NO_FILE,
        Err(_) => DENIED,
    }
}

win! {
    fn CreateStreamOnHGlobal(m: usize, own: i32, out: *mut usize) -> Hr { if out.is_null() { return ARGUMENT } let (m, n) = if m == 0 { (k32::GlobalAlloc(0x42, 1), 0) } else { (m, k32::GlobalSize(m)) }; *out = give(Is::Memory(Mutex::new((m, n)), own != 0)); OK }
    fn GetHGlobalFromStream(s: usize, out: *mut usize) -> Hr { *out = 0; if !com::is_ours(s, &STREAM) { return ARGUMENT } match &*com::object::<Stream>(s as _).is { Is::Memory(m, _) => { *out = m.lock().unwrap().0; OK } _ => ARGUMENT } }
    fn SHCreateMemStream(p: *const u8, n: u32) -> usize { let m = k32::GlobalAlloc(0x42, n.max(1) as usize); if !p.is_null() { std::ptr::copy_nonoverlapping(p, m as *mut u8, n as usize); } give(Is::Memory(Mutex::new((m, if p.is_null() { 0 } else { n as usize })), true)) }
    fn SHCreateStreamOnFileW(n: *const u16, how: u32, out: *mut usize) -> Hr { file(&wide(n), how, false, out) }
    fn SHCreateStreamOnFileA(n: *const u8, how: u32, out: *mut usize) -> Hr { file(&narrow(n), how, false, out) }
    fn SHCreateStreamOnFileEx(n: *const u16, how: u32, marks: u32, make: i32, like: usize, out: *mut usize) -> Hr { file(&wide(n), how, make != 0, out) }
    fn IStream_Size(s: usize, out: *mut u64) -> Hr { let b = com::Low::room(80); let r = ask!(s, 12, (usize, u32) -> Hr, b.at(), 1); *out = *((b.at() + if long() == 4 { 8 } else { 16 }) as *const u64); r }
    fn IStream_Reset(s: usize) -> Hr { ask!(s, 5, (i64, u32, usize) -> Hr, 0, 0, 0) }
    fn IStream_Read(s: usize, to: usize, n: u32) -> Hr { let k = com::Low::room(4); let r = ask!(s, 3, (usize, u32, usize) -> Hr, to, n, k.at()); if r < 0 { r } else if *(k.at() as *const u32) == n { OK } else { FAIL } }
    fn IStream_Write(s: usize, from: usize, n: u32) -> Hr { let k = com::Low::room(4); let r = ask!(s, 4, (usize, u32, usize) -> Hr, from, n, k.at()); if r < 0 { r } else if *(k.at() as *const u32) == n { OK } else { FAIL } }
    fn OleDuplicateData(m: usize, k: u16, f: u32) -> usize { if k == 2 { return crate::user::res::CopyImage(m, 0, 0, 0, 0) } if m == 0 { return 0 } let n = k32::GlobalSize(m); let p = k32::GlobalAlloc(f, n); std::ptr::copy_nonoverlapping(m as *const u8, p as *mut u8, n); p }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stream_goes_on_where_it_was() {
        unsafe {
            let mut s = 0;
            assert_eq!(CreateStreamOnHGlobal(0, 1, &mut s), OK);
            let (mut n, mut at) = (0u32, 0u64);
            assert_eq!(ask!(s, 4, (*const u8, u32, *mut u32) -> Hr, b"hello there".as_ptr(), 11, &mut n), OK);
            assert_eq!(ask!(s, 5, (i64, u32, *mut u64) -> Hr, -5, 2, &mut at), OK);
            let mut b = [0u8; 8];
            assert_eq!((n, at, ask!(s, 3, (*mut u8, u32, *mut u32) -> Hr, b.as_mut_ptr(), 8, &mut n), n, &b[..5]), (11, 6, OK, 5, &b"there"[..]));
            let mut z = 0;
            assert_eq!((IStream_Size(s, &mut z), z), (OK, 11));
            assert_eq!(ask!(s, 5, (i64, u32, usize) -> Hr, -1, 0, 0), WRONG_WAY);
            let (mut c, mut h) = (0usize, 0);
            assert_eq!((ask!(s, 13, (*mut usize) -> Hr, &mut c), GetHGlobalFromStream(c, &mut h)), (OK, OK));
            assert!(h != 0 && word(s) != 0);
            assert_eq!((ask!(s, 2, () -> u32,), ask!(c, 2, () -> u32,)), (0, 0));
        }
    }
}
