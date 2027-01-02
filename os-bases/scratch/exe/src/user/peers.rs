//! Windows of other programs in the same space: an installer's and the one it started, an uninstaller's two halves. Each program has a number of its own, which is
//! the upper half of its windows' numbers, so a window tells whose it is; and a socket in the space, where the others leave messages for its windows. Only what's
//! in the same space (and, when it runs in a box, in the same box) can reach it.

use std::{fs, io::{Read, Write}, os::{fd::AsRawFd, unix::{fs::OpenOptionsExt, net::{UnixListener, UnixStream}}}, path::PathBuf, sync::OnceLock, time::Duration};

use super::{exists, msg, w};
use crate::path;

struct Mine { n: usize, file: Option<PathBuf>, _folder: Option<fs::File> }
static MINE: OnceLock<Mine> = OnceLock::new();
const MOST: usize = 0x3ff0;
const POST: u32 = 1; const NOTE: u32 = 2; const WHO: u32 = 3;

fn folder() -> Option<fs::File> {
    let d = path::places().space.join(".windows");
    fs::create_dir_all(&d).ok()?;
    fs::OpenOptions::new().read(true).custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW).open(d).ok()
}
/// A socket's place, however long the space's own is: Linux takes no more than 107 letters for one.
fn place(d: &fs::File, n: usize) -> PathBuf { format!("/proc/self/fd/{}/{n}", d.as_raw_fd()).into() }

/// The upper half of this program's windows' numbers. The first time it's asked, the others can reach it from then on.
pub fn number() -> usize {
    MINE.get_or_init(|| {
        let none = Mine { n: 1, file: None, _folder: None };
        let Some(d) = folder() else { return none };
        // (one at a time, or two would take the same)
        unsafe { libc::flock(d.as_raw_fd(), libc::LOCK_EX); }
        let found = (1..MOST).find_map(|n| {
            let p = place(&d, n);
            if p.symlink_metadata().is_ok() {
                // (one that ended without tidying up: nobody answers there any more)
                match UnixStream::connect(&p) { Err(e) if e.kind() == std::io::ErrorKind::ConnectionRefused => { let _ = fs::remove_file(&p); } _ => return None }
            }
            UnixListener::bind(&p).ok().map(|l| (n, l))
        });
        unsafe { libc::flock(d.as_raw_fd(), libc::LOCK_UN); }
        let Some((n, l)) = found else { return none };
        let _ = std::thread::Builder::new().name("other programs".into()).spawn(move || for c in l.incoming().flatten() { answer(c); });
        Mine { n, file: Some(place(&d, n)), _folder: Some(d) }
    }).n
}
pub fn gone() { if let Some(Mine { file: Some(f), .. }) = MINE.get() { let _ = fs::remove_file(f); } }

fn answer(mut c: UnixStream) {
    let _ = c.set_read_timeout(Some(Duration::from_millis(500)));
    let mut b = [0u8; 32];
    if c.read_exact(&mut b).is_err() { return }
    let q = |i: usize| u64::from_le_bytes(b[i * 8..i * 8 + 8].try_into().unwrap_or_default());
    let (what, m, h) = (q(0) as u32, (q(0) >> 32) as u32, q(1) as usize);
    let r = if h == 0 || !exists(h) { 0 } else { match what { POST => msg::post(h, m, q(2) as usize, q(3) as isize) as u32, NOTE => msg::leave(h, m, q(2) as usize, q(3) as isize) as u32, WHO => w(h, |w| w.thread).unwrap_or(0), _ => 0 } };
    let _ = c.write_all(&r.to_le_bytes());
}
/// Asks the program a window belongs to. Gives its answer, and which program that is.
fn ask(what: u32, h: usize, m: u32, a: usize, b: isize) -> Option<(u32, u32)> {
    let n = h >> 16;
    if n == 0 || n >= MOST || n == number() { return None }
    let d = folder()?;
    let mut c = UnixStream::connect(place(&d, n)).ok()?;
    let _ = c.set_read_timeout(Some(Duration::from_secs(1)));
    let v: Vec<u8> = [what as u64 | (m as u64) << 32, h as u64, a as u64, b as u64].iter().flat_map(|x| x.to_le_bytes()).collect();
    c.write_all(&v).ok()?;
    let mut r = [0u8; 4];
    c.read_exact(&mut r).ok()?;
    let mut who = libc::ucred { pid: 0, uid: 0, gid: 0 };
    let mut k = size_of::<libc::ucred>() as u32;
    unsafe { libc::getsockopt(c.as_raw_fd(), libc::SOL_SOCKET, libc::SO_PEERCRED, &mut who as *mut _ as _, &mut k); }
    let r = u32::from_le_bytes(r);
    (r != 0).then_some((r, who.pid as u32))
}
/// Whether a message means the same in another program: not when there's an address in it, which is most of Windows' own that say more than a number.
fn plain(m: u32) -> bool { m >= 0x400 || matches!(m, 0 | 0x10 | 0x111 | 0x112 | 0x12 | 0x1c) }
pub fn post(h: usize, m: u32, a: usize, b: isize) -> bool { plain(m) && ask(POST, h, m, a, b).is_some() }
pub fn notify(h: usize, m: u32, a: usize, b: isize) -> bool { plain(m) && ask(NOTE, h, m, a, b).is_some() }
/// Its thread and its program, when it's there.
pub fn who(h: usize) -> Option<(u32, u32)> { ask(WHO, h, 0, 0, 0) }
