//! What goes on after it was asked for: reads and writes that are waited for later, where it's said that they're done, pipes with a name, and
//! folders that are watched.

use std::{cell::RefCell, collections::{HashMap, VecDeque}, fs::File, os::{fd::{AsRawFd, FromRawFd, OwnedFd, RawFd}, linux::net::SocketAddrExt, unix::net::{SocketAddr, UnixListener, UnixStream}}, path::{Path, PathBuf}, sync::{atomic::{AtomicBool, Ordering::SeqCst}, Arc, Condvar, Mutex, Weak}, time::{Duration, Instant}};

use crate::{facts, file::{self, Open}, k32::{self, Other, Thing}, run, sync, win::*};

// ---- an OVERLAPPED: how it went, how much, from where, the event that's set. Its addresses are 4 bytes in a 32 bit program, so it's only used through these.
pub type Over = usize;
fn old() -> bool { crate::old::on() }
unsafe fn how(o: *mut Over) -> usize { if old() { (o as *const u32).read_volatile() as usize } else { (o as *const usize).read_volatile() } }
unsafe fn set_how(o: *mut Over, v: usize) { if old() { (o as *mut u32).write_volatile(v as u32) } else { o.write_volatile(v) } }
pub unsafe fn much(o: *mut Over) -> usize { if old() { *(o as *const u32).add(1) as usize } else { *o.add(1) } }
unsafe fn set_much(o: *mut Over, v: usize) { if old() { *(o as *mut u32).add(1) = v as u32 } else { *o.add(1) = v } }
pub unsafe fn from(o: *mut Over) -> u64 { ((o as usize + if old() { 8 } else { 16 }) as *const u64).read_unaligned() }
unsafe fn event(o: *mut Over) -> usize { if old() { *(o as *const u32).add(4) as usize } else { *o.add(3) } }
/// One of our own, for who waits right here.
fn own(from: u64) -> [Over; 4] { if old() { [0, from as usize, 0, 0] } else { [0, 0, from as usize, 0] } }
const GOING_ON: usize = 0x103;
const WRONG: usize = 0xc007_0000;
static ON_THE_WAY: Mutex<Vec<(usize, usize, Arc<AtomicBool>)>> = Mutex::new(Vec::new());

/// It's done: written down, the event set, and said at the port.
pub unsafe fn done(o: *mut Over, r: Result<usize, u32>, port: Option<(Arc<Port>, usize)>) {
    // (a message that's longer than the room for it: that much is there)
    let (n, e) = match r { Ok(n) => (n, 0), Err(e @ facts::ERROR_MORE_DATA) => (much(o), e), Err(e) => (0, e) };
    let event = event(o);
    set_much(o, n);
    std::sync::atomic::fence(SeqCst);
    set_how(o, if e == 0 { 0 } else { WRONG | e as usize });
    if event & !1 != 0 { sync::set(event & !1); }
    sync::ring();
    if let (Some((p, key)), 0) = (port, event & 1) { p.say(n as u32, key, o as usize, e); }
}
/// Goes on in a thread of our own, which isn't one of the program's: nothing in `f` may ask for the last error.
pub unsafe fn begin(f: &Open, o: *mut Over, what: impl FnOnce(&AtomicBool) -> Result<usize, u32> + Send + 'static) -> Result<usize, u32> {
    set_how(o, GOING_ON);
    let event = event(o) & !1;
    if event != 0 { sync::ResetEvent(event); }
    let (stop, at, port) = (Arc::new(AtomicBool::new(false)), o as usize, f.port.lock().unwrap().clone());
    ON_THE_WAY.lock().unwrap().push((at, f as *const Open as usize, stop.clone()));
    std::thread::spawn(move || {
        let r = what(&stop);
        ON_THE_WAY.lock().unwrap().retain(|x| !Arc::ptr_eq(&x.2, &stop));
        unsafe { done(at as *mut Over, r, port) }
    });
    Err(facts::ERROR_IO_PENDING)
}
pub unsafe fn expect(o: *mut Over, n: usize) { set_much(o, n) }
/// Until there's something to read, or it's called off.
pub fn until(f: &File, what: i16, stop: &AtomicBool) -> Result<(), u32> {
    loop {
        if stop.load(SeqCst) { return Err(facts::ERROR_OPERATION_ABORTED) }
        let mut p = libc::pollfd { fd: f.as_raw_fd(), events: what, revents: 0 };
        if unsafe { libc::poll(&mut p, 1, 50) } > 0 { return Ok(()) }
    }
}

// ---- functions of the program's that it wants called when it waits
thread_local! { static CALLS: RefCell<VecDeque<(usize, [usize; 3])>> = const { RefCell::new(VecDeque::new()) }; }
static FOR_OTHERS: Mutex<Vec<(u32, usize, usize)>> = Mutex::new(Vec::new());
pub fn called() -> bool {
    let me = run::teb_u32(0x48, None);
    { let mut o = FOR_OTHERS.lock().unwrap(); let (mine, rest): (Vec<_>, Vec<_>) = o.drain(..).partition(|x| x.0 == me); *o = rest; CALLS.with(|c| c.borrow_mut().extend(mine.into_iter().map(|m| (m.1, [m.2, 0, 0])))); }
    let mut any = false;
    while let Some((f, a)) = CALLS.with(|c| c.borrow_mut().pop_front()) { any = true; let f: extern "win64" fn(usize, usize, usize) = unsafe { std::mem::transmute(f) }; f(a[0], a[1], a[2]); }
    any
}

// ---- ports
pub struct Port { said: Mutex<VecDeque<(u32, usize, usize, u32)>>, bell: Condvar }
impl Port {
    pub fn say(&self, n: u32, key: usize, o: usize, e: u32) { self.said.lock().unwrap().push_back((n, key, o, e)); self.bell.notify_one(); }
    fn next(&self, ms: u32) -> Option<(u32, usize, usize, u32)> {
        let end = (ms != u32::MAX).then(|| Instant::now() + Duration::from_millis(ms as u64));
        let mut s = self.said.lock().unwrap();
        loop {
            if let Some(x) = s.pop_front() { return Some(x) }
            s = match end { None => crate::halt::rests(|| self.bell.wait(s).unwrap()), Some(e) => { let left = e.saturating_duration_since(Instant::now()); if left.is_zero() { return None } self.bell.wait_timeout(s, left).unwrap().0 } };
        }
    }
}
struct IsPort(Arc<Port>);
impl Other for IsPort {}

// ---- pipes with a name: Linux's sockets without a place in the file system, which are gone by themselves with who made them
pub struct Pipe { listen: Arc<Listen>, there: Mutex<bool> }
struct Listen(UnixListener, bool);
static PIPES: Mutex<Option<HashMap<String, Weak<Listen>>>> = Mutex::new(None);

pub fn pipe_name(n: &str) -> Option<String> { let n = n.replace('/', "\\"); let l = n.to_lowercase(); l.strip_prefix("\\\\.\\pipe\\").or_else(|| l.strip_prefix("\\\\?\\pipe\\")).map(String::from) }
/// `words`: one that keeps messages apart has another name on Linux' side, so that who comes knows it from the start.
fn place(n: &str, words: bool) -> Option<SocketAddr> {
    let kind = if words { "words" } else { "pipe" };
    let me = unsafe { libc::getuid() };
    // (a name can be longer than a socket's: then it's shortened to a number that stands for it)
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for b in n.bytes() { h = (h ^ b as u64).wrapping_mul(0x100_0000_01b3); }
    SocketAddr::from_abstract_name(if n.len() < 70 { format!("brackhorn-{kind}-{me}-{n}") } else { format!("brackhorn-{kind}-{me}-{}~{h:x}", n.chars().take(12).collect::<String>()) }).ok()
}
/// Whether who's at the other end of it is you: others on this PC have nothing to do here.
fn mine(fd: RawFd) -> bool { let mut c = libc::ucred { pid: 0, uid: u32::MAX, gid: 0 }; let mut n = size_of::<libc::ucred>() as u32; unsafe { libc::getsockopt(fd, libc::SOL_SOCKET, libc::SO_PEERCRED, &mut c as *mut _ as _, &mut n) == 0 && c.uid == libc::getuid() } }

pub fn open_pipe(n: &str, flags: u32) -> Handle {
    let found = [false, true].into_iter().find_map(|words| Some((UnixStream::connect_addr(&place(n, words)?).ok()?, words))).ok_or(());
    match found {
        Ok((s, words)) if mine(s.as_raw_fd()) => k32::add(Thing::File(Open::of(File::from(OwnedFd::from(s)), PathBuf::new()).but(|o| { o.later = flags & 0x4000_0000 != 0; o.named = true; o.words = words.then(Words::default); }))),
        Ok(_) => { set_error(err::DENIED); BAD }
        Err(_) => { set_error(err::NOT_FOUND); BAD }
    }
}
fn make_pipe(name: &str, open: u32, mode: u32, sec: usize) -> Handle {
    let Some(n) = pipe_name(name) else { set_error(facts::ERROR_INVALID_NAME); return BAD };
    let words = mode & facts::PIPE_TYPE_MESSAGE != 0;
    if mode & facts::PIPE_READMODE_MESSAGE != 0 && !words { set_error(err::PARAMETER); return BAD }
    let mut all = PIPES.lock().unwrap();
    let all = all.get_or_insert_with(HashMap::new);
    let there = all.get(&n).and_then(Weak::upgrade);
    if there.is_some() && open & 0x8_0000 != 0 { set_error(err::DENIED); return BAD }
    if there.as_ref().is_some_and(|l| l.1 != words) { set_error(err::DENIED); return BAD }
    let listen = match there { Some(l) => l, None => {
        let l = match place(&n, words).ok_or(()).and_then(|a| UnixListener::bind_addr(&a).map_err(|_| ())) { Ok(l) => l, Err(()) => { set_error(err::DENIED); return BAD } };
        let _ = l.set_nonblocking(true);
        let l = Arc::new(Listen(l, words));
        all.insert(n, Arc::downgrade(&l));
        l
    } };
    let Ok(nothing) = File::open("/dev/null") else { set_error(err::MEMORY); return BAD };
    unsafe { k32::with_sec(k32::add(Thing::File(Open::of(nothing, PathBuf::new()).but(|o| { o.later = open & 0x4000_0000 != 0; o.named = true; o.words = words.then(|| Words::with(0, (mode & facts::PIPE_READMODE_MESSAGE != 0) as u32)); o.pipe = Some(Pipe { listen, there: Mutex::new(false) }); }))), sec) }
}
/// Takes who has come to the pipe, when nobody has been taken yet. `wait`: there will be somebody.
pub fn connected(f: &Open, wait: bool) -> Result<(), u32> { let now = AtomicBool::new(true); match &f.pipe { None => Ok(()), Some(p) => take(f, p, (!wait).then_some(&now)) } }
fn take(f: &Open, p: &Pipe, stop: Option<&AtomicBool>) -> Result<(), u32> {
    let mut there = p.there.lock().unwrap();
    while !*there {
        match p.listen.0.accept() {
            // (the pipe's own number stays: who has come is put in its place)
            Ok((s, _)) if mine(s.as_raw_fd()) => { let _ = s.set_nonblocking(false); unsafe { libc::dup3(s.as_raw_fd(), f.file.as_raw_fd(), libc::O_CLOEXEC); } *there = true; }
            Ok(_) => {}
            Err(_) if stop.is_some_and(|s| s.load(SeqCst)) => return Err(facts::ERROR_PIPE_LISTENING),
            Err(_) => { let mut q = libc::pollfd { fd: p.listen.0.as_raw_fd(), events: libc::POLLIN, revents: 0 }; unsafe { libc::poll(&mut q, 1, 50); } }
        }
    }
    Ok(())
}

/// A pipe that keeps each message apart: before each goes how long it is, which both ends (ours, always) take away again.
#[derive(Default)]
pub struct Words { pub by_word: AtomicBool, left: Mutex<Option<usize>>, says: Mutex<()> }
impl Words {
    /// `left`: how much of one is still to be read, and one more; 0 is none begun.
    pub fn with(left: u64, by: u32) -> Words { Words { by_word: AtomicBool::new(by != 0), left: Mutex::new((left > 0).then(|| left as usize - 1)), says: Mutex::new(()) } }
    pub fn state(&self) -> (u64, u32) { (self.left.lock().unwrap().map_or(0, |n| n as u64 + 1), self.by_word.load(SeqCst) as u32) }
    fn forget(&self) { *self.left.lock().unwrap() = None; }
    /// All of `b`. Only the very beginning may find nothing there.
    fn all(f: &File, b: &mut [u8], stop: Option<&AtomicBool>, begun: bool) -> Result<(), u32> {
        let mut at = 0;
        while at < b.len() {
            if let Some(s) = stop.filter(|_| !begun && at == 0) { until(f, libc::POLLIN, s)?; }
            let n = unsafe { libc::read(f.as_raw_fd(), b[at..].as_mut_ptr() as _, b.len() - at) };
            if n > 0 { at += n as usize; continue }
            if n == 0 { return Err(err::PIPE) }
            match std::io::Error::last_os_error().raw_os_error() {
                Some(libc::EINTR) => {}
                Some(libc::EAGAIN) if !begun && at == 0 => return Err(facts::ERROR_NO_DATA),
                Some(libc::EAGAIN) => { let mut p = libc::pollfd { fd: f.as_raw_fd(), events: libc::POLLIN, revents: 0 }; unsafe { libc::poll(&mut p, 1, 100); } }
                _ => return Err(err::PIPE),
            }
        }
        Ok(())
    }
    pub fn read(&self, f: &File, b: &mut [u8], stop: Option<&AtomicBool>) -> Result<usize, u32> {
        let mut left = self.left.lock().unwrap();
        loop {
            let n = match *left { Some(n) => n, None => { let mut h = [0u8; 4]; Self::all(f, &mut h, stop, false)?; u32::from_le_bytes(h) as usize } };
            *left = Some(n);
            let word = self.by_word.load(SeqCst);
            // (who reads it as a stream isn't told of one with nothing in it)
            if n == 0 && !word && !b.is_empty() { *left = None; continue }
            let k = n.min(b.len());
            Self::all(f, &mut b[..k], None, true)?;
            *left = (k < n).then_some(n - k);
            return if k < n && word { Err(facts::ERROR_MORE_DATA) } else { Ok(k) }
        }
    }
    pub fn write(&self, f: &File, b: &[u8]) -> Result<(), u32> {
        let _one = self.says.lock().unwrap();
        let all: Vec<u8> = (b.len() as u32).to_le_bytes().into_iter().chain(b.iter().copied()).collect();
        let mut at = 0;
        while at < all.len() {
            let n = unsafe { libc::send(f.as_raw_fd(), all[at..].as_ptr() as _, all.len() - at, libc::MSG_NOSIGNAL) };
            if n > 0 { at += n as usize; continue }
            match std::io::Error::last_os_error().raw_os_error() { Some(libc::EINTR) => {} Some(libc::EAGAIN) => { let mut p = libc::pollfd { fd: f.as_raw_fd(), events: libc::POLLOUT, revents: 0 }; unsafe { libc::poll(&mut p, 1, 100); } } Some(libc::EPIPE) => return Err(facts::ERROR_NO_DATA), _ => return Err(err::PIPE) }
        }
        Ok(())
    }
    /// What's there without taking it: how much was shown, how much there is, and how much of the first one is left after that.
    pub fn peek(&self, f: &File, to: &mut [u8]) -> Result<[usize; 3], u32> {
        // (somebody who waits for the next one holds this: then there's none)
        let Ok(left) = self.left.try_lock() else { return Ok([0; 3]) };
        let mut k = 0i32;
        unsafe { libc::ioctl(f.as_raw_fd(), libc::FIONREAD, &mut k); }
        let mut b = vec![0u8; k.max(1) as usize];
        let n = unsafe { libc::recv(f.as_raw_fd(), b.as_mut_ptr() as _, b.len(), libc::MSG_PEEK | libc::MSG_DONTWAIT) };
        if n == 0 { return Err(err::PIPE) }
        b.truncate(n.max(0) as usize);
        let (mut at, mut there, mut first, mut open) = (0, 0, None::<(usize, usize)>, *left);
        loop {
            let want = match open.take() { Some(n) => n, None => { let Some(h) = b.get(at..at + 4) else { break }; at += 4; u32::from_le_bytes(h.try_into().unwrap()) as usize } };
            let have = want.min(b.len() - at);
            there += have;
            first.get_or_insert((at, want));
            at += have;
            if have < want { break }
        }
        let (from, want) = first.unwrap_or((0, 0));
        let shown = to.len().min(want).min(b.len().saturating_sub(from));
        to[..shown].copy_from_slice(&b[from..from + shown]);
        Ok([shown, there, want - shown])
    }
}

// ---- folders that are watched
pub struct Looks { fd: File, places: Mutex<HashMap<i32, String>>, left: Mutex<Vec<u8>>, deep: bool, what: u32 }
impl Looks {
    fn new(p: &Path, deep: bool, filter: u32) -> Option<Looks> {
        let fd = unsafe { libc::inotify_init1(libc::IN_CLOEXEC) };
        if fd < 0 { return None }
        let mut what = 0;
        if filter & 3 != 0 { what |= libc::IN_CREATE | libc::IN_DELETE | libc::IN_MOVE; }
        if filter & 0x18 != 0 { what |= libc::IN_MODIFY; }
        if filter & 0x104 != 0 { what |= libc::IN_ATTRIB; }
        if filter & 0x20 != 0 { what |= libc::IN_ACCESS; }
        let l = Looks { fd: unsafe { File::from_raw_fd(fd) }, places: Mutex::new(HashMap::new()), left: Mutex::new(Vec::new()), deep, what };
        l.add(p, "");
        let any = !l.places.lock().unwrap().is_empty();
        any.then_some(l)
    }
    fn add(&self, p: &Path, name: &str) {
        let Ok(c) = std::ffi::CString::new(p.as_os_str().as_encoded_bytes()) else { return };
        // (new folders are always looked for: what happens in them later counts too)
        let n = unsafe { libc::inotify_add_watch(self.fd.as_raw_fd(), c.as_ptr(), self.what | libc::IN_ONLYDIR | if self.deep { libc::IN_CREATE | libc::IN_MOVED_TO } else { 0 }) };
        if n < 0 { return }
        self.places.lock().unwrap().insert(n, name.into());
        if self.deep { for e in std::fs::read_dir(p).into_iter().flatten().flatten() { if e.file_type().is_ok_and(|t| t.is_dir()) { self.add(&e.path(), &format!("{name}{}\\", e.file_name().to_string_lossy())); } } }
    }
    /// The next ones, as FILE_NOTIFY_INFORMATION has them. None that fit, when there were more than there's room for.
    unsafe fn read(&self, root: &Path, to: usize, room: usize, stop: &AtomicBool) -> Result<usize, u32> {
        loop {
            let mut b = std::mem::take(&mut *self.left.lock().unwrap());
            if b.is_empty() { until(&self.fd, libc::POLLIN, stop)?; b = vec![0; 65536]; let n = libc::read(self.fd.as_raw_fd(), b.as_mut_ptr() as _, b.len()); if n <= 0 { return Err(err::HANDLE) } b.truncate(n as usize); }
            let (mut at, mut out, mut last) = (0, Vec::<u8>::new(), None::<usize>);
            while at + 16 <= b.len() {
                let four = |o: usize| u32::from_le_bytes(b[at + o..at + o + 4].try_into().unwrap());
                let (wd, mask, len) = (four(0) as i32, four(4), four(12) as usize);
                let raw = &b[at + 16..at + 16 + len];
                let name = String::from_utf8_lossy(&raw[..raw.iter().position(|c| *c == 0).unwrap_or(len)]).into_owned();
                at += 16 + len;
                if mask & libc::IN_Q_OVERFLOW != 0 { return Ok(0) }
                let Some(folder) = self.places.lock().unwrap().get(&wd).cloned() else { continue };
                let whole = format!("{folder}{name}");
                if self.deep && mask & libc::IN_ISDIR != 0 && mask & (libc::IN_CREATE | libc::IN_MOVED_TO) != 0 { self.add(&root.join(whole.replace('\\', "/")), &format!("{whole}\\")); }
                if mask & self.what == 0 || name.is_empty() { continue }
                let action: u32 = if mask & libc::IN_CREATE != 0 { 1 } else if mask & libc::IN_DELETE != 0 { 2 } else if mask & libc::IN_MOVED_FROM != 0 { 4 } else if mask & libc::IN_MOVED_TO != 0 { 5 } else { 3 };
                let name: Vec<u8> = w(&whole).iter().flat_map(|c| c.to_le_bytes()).collect();
                let begins = out.len().next_multiple_of(4);
                if begins + 12 + name.len() > room { return Ok(0) }
                if let Some(l) = last { out[l..l + 4].copy_from_slice(&((begins - l) as u32).to_le_bytes()); }
                out.resize(begins, 0);
                out.extend([0; 4]);
                out.extend(action.to_le_bytes());
                out.extend((name.len() as u32).to_le_bytes());
                out.extend(name);
                last = Some(begins);
            }
            if !out.is_empty() { std::ptr::copy_nonoverlapping(out.as_ptr(), to as *mut u8, out.len()); return Ok(out.len()) }
        }
    }
}

/// The same without saying what it was: only that something changed.
struct Changed { looks: Looks, root: PathBuf }
impl Changed { fn any(&self) -> bool { let mut q = libc::pollfd { fd: self.looks.fd.as_raw_fd(), events: libc::POLLIN, revents: 0 }; unsafe { libc::poll(&mut q, 1, 0) > 0 } } }
impl k32::Other for Changed { fn ready(&self, _: bool) -> bool { self.any() } fn again(&self) -> Option<std::time::Duration> { Some(std::time::Duration::from_millis(20)) } }
fn changes(n: &str, deep: bool, filter: u32) -> Handle {
    let root = crate::path::real(n);
    match Looks::new(&root, deep, filter) { Some(looks) => k32::add(Thing::Other(Box::new(Changed { looks, root }))), None => { set_error(err::NOT_FOUND); BAD } }
}

unsafe fn ex(o: *mut Over, f: usize, r: Result<usize, u32>) -> i32 {
    match r { Ok(k) => { CALLS.with(|c| c.borrow_mut().push_back((f, [0, k, o as usize]))); 1 } Err(e @ (err::PIPE | 38)) => { CALLS.with(|c| c.borrow_mut().push_back((f, [e as usize, 0, o as usize]))); 1 } Err(e) => { set_error(e); 0 } }
}

win! {
    fn GetOverlappedResult(h: Handle, o: *mut Over, n: *mut u32, wait: i32) -> i32 { GetOverlappedResultEx(h, o, n, if wait != 0 { u32::MAX } else { 0 }, 0) }
    fn GetOverlappedResultEx(h: Handle, o: *mut Over, n: *mut u32, ms: u32, alert: i32) -> i32 {
        let t = Instant::now();
        loop {
            let s = how(o);
            if s != GOING_ON { *n = much(o) as u32; if s != 0 { set_error(if s & 0xffff_0000 == WRONG { s as u32 & 0xffff } else { RtlNtStatusToDosError(s as u32) }); return 0 } return 1 }
            if ms != u32::MAX && t.elapsed().as_millis() as u32 >= ms { set_error(if ms == 0 { 996 } else { 258 }); return 0 }
            sync::listen(20);
        }
    }
    fn CancelIoEx(h: Handle, o: usize) -> i32 {
        let t = k32::get(h);
        let Some(Thing::File(f)) = t.as_deref() else { set_error(err::HANDLE); return 0 };
        let mut any = 0;
        for x in ON_THE_WAY.lock().unwrap().iter().filter(|x| x.1 == f as *const Open as usize && (o == 0 || x.0 == o)) { x.2.store(true, SeqCst); any = 1; }
        if any == 0 { set_error(facts::ERROR_NOT_FOUND); }
        any
    }
    fn CancelIo(h: Handle) -> i32 { CancelIoEx(h, 0); 1 }
    // (read at once, and said the next time the program waits in a way that lets it be called)
    fn ReadFileEx(h: Handle, to: *mut u8, n: u32, o: *mut Over, f: Back) -> i32 { let mut own = own(from(o)); let r = file::read(h, to, n as usize, own.as_mut_ptr()); let r = if r == Err(facts::ERROR_IO_PENDING) { wait_for(own.as_mut_ptr()) } else { r }; ex(o, f, r) }
    fn WriteFileEx(h: Handle, what: *const u8, n: u32, o: *mut Over, f: Back) -> i32 { let mut own = own(from(o)); let r = file::write(h, what, n as usize, own.as_mut_ptr()); let r = if r == Err(facts::ERROR_IO_PENDING) { wait_for(own.as_mut_ptr()) } else { r }; ex(o, f, r) }
    fn QueueUserAPC(f: Back, thread: Handle, with: usize) -> u32 { let id = k32::GetThreadId(thread); if id == run::teb_u32(0x48, None) { CALLS.with(|c| c.borrow_mut().push_back((f, [with, 0, 0]))); } else { FOR_OTHERS.lock().unwrap().push((id, f, with)); sync::ring(); } 1 }

    fn CreateIoCompletionPort(h: Handle, port: Handle, key: usize, threads: u32) -> Handle {
        let p = if port != 0 { match k32::other(port, |p: &IsPort| p.0.clone()) { Some(p) => p, None => return 0 } } else { Arc::new(Port { said: Mutex::new(VecDeque::new()), bell: Condvar::new() }) };
        if h != BAD { let t = k32::get(h); let Some(Thing::File(f)) = t.as_deref() else { set_error(err::HANDLE); return 0 }; *f.port.lock().unwrap() = Some((p.clone(), key)); }
        if port != 0 { port } else { k32::add(Thing::Other(Box::new(IsPort(p)))) }
    }
    fn PostQueuedCompletionStatus(port: Handle, n: u32, key: usize, o: usize) -> i32 { k32::other(port, |p: &IsPort| p.0.say(n, key, o, 0)).is_some() as i32 }
    fn GetQueuedCompletionStatus(port: Handle, n: *mut u32, key: *mut usize, o: *mut usize, ms: u32) -> i32 {
        let Some(p) = k32::other(port, |p: &IsPort| p.0.clone()) else { *o = 0; return 0 };
        let Some((k, ke, at, e)) = p.next(ms) else { *o = 0; set_error(facts::WAIT_TIMEOUT); return 0 };
        (*n, *key, *o) = (k, ke, at);
        if e != 0 { set_error(e); return 0 }
        1
    }
    fn GetQueuedCompletionStatusEx(port: Handle, to: usize, room: u32, had: *mut u32, ms: u32, alert: i32) -> i32 {
        let Some(p) = k32::other(port, |p: &IsPort| p.0.clone()) else { return 0 };
        *had = 0;
        let mut wait = ms;
        while *had < room { let Some((k, key, at, e)) = p.next(wait) else { break }; let all = [key, at, if e == 0 { 0 } else { WRONG | e as usize }, k as usize]; let i = *had as usize; if old() { *(to as *mut [u32; 4]).add(i) = all.map(|v| v as u32) } else { *(to as *mut [usize; 4]).add(i) = all } *had += 1; wait = 0; }
        if *had == 0 { set_error(facts::WAIT_TIMEOUT); return 0 }
        1
    }

    fn CreateNamedPipeW(n: *const u16, open: u32, mode: u32, most: u32, a: u32, b: u32, ms: u32, sec: usize) -> Handle { make_pipe(&wide(n), open, mode, sec) }
    fn CreateNamedPipeA(n: *const u8, open: u32, mode: u32, most: u32, a: u32, b: u32, ms: u32, sec: usize) -> Handle { make_pipe(&narrow(n), open, mode, sec) }
    fn ConnectNamedPipe(h: Handle, o: *mut Over) -> i32 {
        let t = k32::get(h);
        let Some((f, p)) = (match t.as_deref() { Some(Thing::File(f)) => f.pipe.as_ref().map(|p| (f, p)), _ => None }) else { set_error(err::HANDLE); return 0 };
        if connected(f, false).is_ok() { set_error(facts::ERROR_PIPE_CONNECTED); return 0 }
        if !f.later || o.is_null() { return match take(f, p, None) { Ok(()) => 1, Err(e) => { set_error(e); 0 } } }
        let t = t.clone();
        if let Err(e) = begin(f, o, move |stop| { let Some(Thing::File(f)) = t.as_deref() else { return Err(err::HANDLE) }; while connected(f, false).is_err() { if stop.load(SeqCst) { return Err(facts::ERROR_OPERATION_ABORTED) } let Some(p) = &f.pipe else { break }; let mut q = libc::pollfd { fd: p.listen.0.as_raw_fd(), events: libc::POLLIN, revents: 0 }; libc::poll(&mut q, 1, 50); } Ok(0) }) { set_error(e); }
        0
    }
    fn DisconnectNamedPipe(h: Handle) -> i32 { file::with(h, 0, |f| { let Some(p) = &f.pipe else { set_error(err::HANDLE); return 0 }; let mut t = p.there.lock().unwrap(); if let Some(w) = &f.words { w.forget(); } if *t { if let Ok(n) = File::open("/dev/null") { libc::shutdown(f.file.as_raw_fd(), libc::SHUT_RDWR); libc::dup3(n.as_raw_fd(), f.file.as_raw_fd(), libc::O_CLOEXEC); } *t = false; } 1 }) }
    fn WaitNamedPipeW(n: *const u16, ms: u32) -> i32 {
        let Some(n) = pipe_name(&wide(n)) else { set_error(err::NOT_FOUND); return 0 };
        let names: Vec<String> = [false, true].into_iter().filter_map(|w| place(&n, w)).map(|a| format!("@{}", String::from_utf8_lossy(a.as_abstract_name().unwrap_or_default()))).collect();
        if std::fs::read_to_string("/proc/net/unix").is_ok_and(|t| t.lines().any(|l| names.iter().any(|n| l.ends_with(n.as_str())))) { 1 } else { set_error(err::NOT_FOUND); 0 }
    }
    fn SetNamedPipeHandleState(h: Handle, mode: *const u32, a: usize, b: usize) -> i32 { file::with(h, 0, |f| { if mode.is_null() { return 1 } match &f.words { Some(w) => w.by_word.store(*mode & facts::PIPE_READMODE_MESSAGE != 0, SeqCst), None if *mode & facts::PIPE_READMODE_MESSAGE != 0 => { set_error(err::PARAMETER); return 0 } None => {} } let fl = libc::fcntl(f.file.as_raw_fd(), libc::F_GETFL); libc::fcntl(f.file.as_raw_fd(), libc::F_SETFL, if *mode & 1 != 0 { fl | libc::O_NONBLOCK } else { fl & !libc::O_NONBLOCK }); 1 }) }

    fn WaitNamedPipeA(n: *const u8, ms: u32) -> i32 { let v: Vec<u16> = w(&narrow(n)).into_iter().chain([0]).collect(); WaitNamedPipeW(v.as_ptr(), ms) }
    fn GetNamedPipeInfo(h: Handle, how: *mut u32, out: *mut u32, inp: *mut u32, most: *mut u32) -> i32 { file::with(h, 0, |f| { if !f.named { set_error(err::HANDLE); return 0 } for (p, v) in [(how, f.pipe.is_some() as u32 | if f.words.is_some() { facts::PIPE_TYPE_MESSAGE } else { 0 }), (out, 65536), (inp, 65536), (most, 255)] { if !p.is_null() { *p = v; } } 1 }) }
    fn GetNamedPipeHandleStateW(h: Handle, how: *mut u32, now: *mut u32, a: *mut u32, b: *mut u32, who: *mut u16, n: u32) -> i32 { file::with(h, 0, |f| { if !f.named { set_error(err::HANDLE); return 0 } if !how.is_null() { *how = if f.words.as_ref().is_some_and(|w| w.by_word.load(SeqCst)) { facts::PIPE_READMODE_MESSAGE } else { 0 } | if libc::fcntl(f.file.as_raw_fd(), libc::F_GETFL) & libc::O_NONBLOCK != 0 { facts::PIPE_NOWAIT } else { 0 }; } if !now.is_null() { *now = 1; } for p in [a, b] { if !p.is_null() { *p = 0; } } if !who.is_null() && n > 0 { put(&w(&crate::path::places().user), who, n as usize); } 1 }) }
    fn TransactNamedPipe(h: Handle, what: *const u8, n: u32, to: *mut u8, room: u32, got: *mut u32, o: *mut Over) -> i32 {
        let t = k32::get(h);
        let Some(Thing::File(f)) = t.as_deref() else { set_error(err::HANDLE); return 0 };
        // (only where it's known which answer belongs to what was said)
        let Some(w) = f.words.as_ref().filter(|w| w.by_word.load(SeqCst)) else { set_error(facts::ERROR_BAD_PIPE); return 0 };
        if let Err(e) = connected(f, false).and_then(|_| w.write(&f.file, if what.is_null() { &[] } else { std::slice::from_raw_parts(what, n as usize) })) { set_error(e); return 0 }
        file::ReadFile(h, to, room, got, o)
    }
    fn CallNamedPipeW(n: *const u16, what: *const u8, k: u32, to: *mut u8, room: u32, got: *mut u32, ms: u32) -> i32 {
        let h = file::open(&wide(n), 0xC000_0000, 3, 0);
        if h == BAD { return 0 }
        let how = facts::PIPE_READMODE_MESSAGE;
        let r = if SetNamedPipeHandleState(h, &how, 0, 0) != 0 { TransactNamedPipe(h, what, k, to, room, got, std::ptr::null_mut()) } else { 0 };
        let e = last_error();
        k32::close(h);
        set_error(e);
        r
    }
    fn CallNamedPipeA(n: *const u8, what: *const u8, k: u32, to: *mut u8, room: u32, got: *mut u32, ms: u32) -> i32 { let v: Vec<u16> = w(&narrow(n)).into_iter().chain([0]).collect(); CallNamedPipeW(v.as_ptr(), what, k, to, room, got, ms) }

    fn FindFirstChangeNotificationW(n: *const u16, deep: i32, filter: u32) -> Handle { changes(&wide(n), deep != 0, filter) }
    fn FindFirstChangeNotificationA(n: *const u8, deep: i32, filter: u32) -> Handle { changes(&narrow(n), deep != 0, filter) }
    fn FindNextChangeNotification(h: Handle) -> i32 { k32::other(h, |c: &Changed| { let mut b = [0u8; 65536]; while c.any() && libc::read(c.looks.fd.as_raw_fd(), b.as_mut_ptr() as _, b.len()) > 0 {} if c.looks.deep { c.looks.add(&c.root, ""); } 1 }).unwrap_or(0) }
    fn FindCloseChangeNotification(h: Handle) -> i32 { k32::CloseHandle(h) }
    fn ReadDirectoryChangesW(h: Handle, to: usize, room: u32, deep: i32, filter: u32, n: *mut u32, o: *mut Over, f: Back) -> i32 {
        let t = k32::get(h);
        let Some(Thing::File(d)) = t.as_deref() else { set_error(err::HANDLE); return 0 };
        let mut l = d.looks.lock().unwrap();
        if l.is_none() { *l = Looks::new(&d.path, deep != 0, filter).map(Arc::new); }
        let Some(looks) = l.clone() else { set_error(err::PARAMETER); return 0 };
        drop(l);
        if f != 0 { set_error(facts::ERROR_NOT_SUPPORTED); return 0 }
        let root = d.path.clone();
        if d.later && !o.is_null() { if let Err(e) = begin(d, o, move |stop| looks.read(&root, to, room as usize, stop)) { if e != 997 { set_error(e); return 0 } } return 1 }
        match looks.read(&root, to, room as usize, &AtomicBool::new(false)) { Ok(k) => { if !n.is_null() { *n = k as u32; } 1 } Err(e) => { set_error(e); 0 } }
    }

    // ---- the same underneath, as the kernel's own functions are called
    fn NtReadFile(h: Handle, event: Handle, f: usize, with: usize, how: usize, to: *mut u8, n: u32, from: *const i64, key: usize) -> u32 { nt(h, event, how, from, |o| file::read(h, to, n as usize, o)) }
    fn NtWriteFile(h: Handle, event: Handle, f: usize, with: usize, how: usize, what: *const u8, n: u32, from: *const i64, key: usize) -> u32 { nt(h, event, how, from, |o| file::write(h, what, n as usize, o)) }
    fn RtlNtStatusToDosError(s: u32) -> u32 { match s { 0 => 0, facts::STATUS_PENDING => facts::ERROR_IO_PENDING, facts::STATUS_END_OF_FILE => facts::ERROR_HANDLE_EOF, facts::STATUS_PIPE_BROKEN => err::PIPE, facts::STATUS_PIPE_DISCONNECTED => facts::ERROR_PIPE_NOT_CONNECTED, facts::STATUS_PIPE_CLOSING => facts::ERROR_NO_DATA, 0xc000_0008 => err::HANDLE, 0xc000_0022 => err::DENIED, 0xc000_0034 | 0xc000_000f => err::NOT_FOUND, 0xc000_003a => err::PATH, 0xc000_0035 => err::ALREADY, 0xc000_000d => err::PARAMETER, 0xc000_0017 => err::MEMORY, facts::STATUS_BUFFER_TOO_SMALL => err::ROOM, facts::STATUS_DISK_FULL => err::FULL, facts::STATUS_ACCESS_VIOLATION => facts::ERROR_NOACCESS, facts::STATUS_CANCELLED => facts::ERROR_OPERATION_ABORTED, facts::STATUS_BUFFER_OVERFLOW => facts::ERROR_MORE_DATA, facts::STATUS_SHARING_VIOLATION => err::SHARING, facts::STATUS_DIRECTORY_NOT_EMPTY => err::NOT_EMPTY, 0xc000_00bb => facts::ERROR_NOT_SUPPORTED, s if s & 0xffff_0000 == WRONG as u32 => s & 0xffff, _ => facts::ERROR_MR_MID_NOT_FOUND } }
}
unsafe fn wait_for(o: *mut Over) -> Result<usize, u32> { while how(o) == GOING_ON { sync::listen(20); } match how(o) { 0 => Ok(much(o)), e => Err(e as u32 & 0xffff) } }
unsafe fn nt(h: Handle, event: Handle, place: usize, from: *const i64, f: impl FnOnce(*mut Over) -> Result<usize, u32>) -> u32 {
    let mut own = own(if from.is_null() { 0 } else { *from as u64 });
    let mut r = f(if from.is_null() && !k32::get(h).is_some_and(|t| matches!(&*t, Thing::File(f) if f.later)) { std::ptr::null_mut() } else { own.as_mut_ptr() });
    if r == Err(facts::ERROR_IO_PENDING) { r = wait_for(own.as_mut_ptr()); }
    let s = match r { Ok(_) => 0, Err(facts::ERROR_HANDLE_EOF) => 0xc000_0011, Err(err::PIPE) => 0xc000_014b, Err(err::HANDLE) => 0xc000_0008, Err(err::DENIED) => 0xc000_0022, Err(err::FULL) => 0xc000_007f, Err(e) => WRONG as u32 | e };
    // (IO_STATUS_BLOCK begins as an OVERLAPPED does)
    set_how(place as _, s as usize);
    set_much(place as _, r.unwrap_or(0));
    if event != 0 { sync::set(event); }
    s
}
