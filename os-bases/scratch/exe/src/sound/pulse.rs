//! Sound as the system has it: PipeWire's PulseAudio side (or PulseAudio itself), through libpulse when it's there. Every way Windows has to play
//! or record (WASAPI, waveOut, DirectSound, XAudio2) comes down to a `Stream` here.
//!
//! What a program writes waits in the stream's own room, exactly as large as Windows would give it, and goes on to the system as soon as that
//! has place: it keeps about 30 ms. The system mixes, turns rates and channels into the device's, and moves a stream along when the output
//! changes. When the system's sound itself goes away and comes back, the streams are made anew, and until then the program's time goes on.

use std::{collections::VecDeque, ffi::{c_char, c_void, CStr, CString}, sync::{atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::*}, Arc, Condvar, Mutex, OnceLock, Weak}, time::{Duration, Instant}};

use crate::{k32::{self, Thing}, run, sync, win::*};

type P = *mut c_void;

/// How sound is written down.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind { U8, S16, S24, S32, F32 }
impl Kind { pub fn bytes(self) -> usize { match self { Kind::U8 => 1, Kind::S16 => 2, Kind::S24 => 3, _ => 4 } } }
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Format { pub kind: Kind, pub rate: u32, pub channels: u8, pub mask: u32 }
impl Format {
    pub fn frame(&self) -> usize { self.kind.bytes() * self.channels as usize }
    fn spec(&self) -> Spec { Spec { format: match self.kind { Kind::U8 => 0, Kind::S16 => 3, Kind::S24 => 9, Kind::S32 => 7, Kind::F32 => 5 }, rate: self.rate, channels: self.channels } }
    fn map(&self) -> Map {
        // (the bits of Windows' mask in their order, as the places PulseAudio has for them)
        const AT: [i32; 18] = [1, 2, 3, 7, 5, 6, 8, 9, 4, 10, 11, 44, 45, 47, 46, 48, 50, 49];
        let mut m = Map { channels: self.channels, at: [0; 32] };
        let mask = if self.mask != 0 { self.mask } else { usual(self.channels) };
        let mut bits = (0..18).filter(|b| mask >> b & 1 != 0);
        for i in 0..self.channels as usize { m.at[i] = if self.channels == 1 { 0 } else { bits.next().map_or(12 + i as i32, |b| AT[b as usize]) }; }
        m
    }
}
/// Which speakers so many channels usually are.
pub fn usual(channels: u8) -> u32 { match channels { 1 => 4, 2 => 3, 3 => 0xb, 4 => 0x33, 5 => 0x37, 6 => 0x3f, 7 => 0x13f, 8 => 0x63f, _ => 0 } }

#[repr(C)]
#[derive(Clone, Copy)]
struct Spec { format: i32, rate: u32, channels: u8 }
#[repr(C)]
#[derive(Clone, Copy)]
struct Map { channels: u8, at: [i32; 32] }
#[repr(C)]
#[derive(Clone, Copy)]
struct Volume { channels: u8, each: [u32; 32] }
#[repr(C)]
struct Attr { most: u32, target: u32, before: u32, ask: u32, piece: u32 }
#[repr(C)]
struct ServerInfo { user: *const c_char, host: *const c_char, version: *const c_char, name: *const c_char, spec: Spec, sink: *const c_char, source: *const c_char, cookie: u32, map: Map }
#[repr(C)]
struct DeviceInfo { name: *const c_char, index: u32, description: *const c_char, spec: Spec, map: Map, owner: u32, volume: Volume, mute: i32, monitor: u32, monitor_name: *const c_char }
#[repr(C)]
struct InputInfo { index: u32, name: *const c_char, owner: u32, client: u32, sink: u32, spec: Spec, map: Map, volume: Volume, buffer: u64, sink_time: u64, resample: *const c_char, driver: *const c_char, mute: i32 }

macro_rules! library {
    ($( $n:ident($($a:ty),*) $(-> $r:ty)?; )*) => {
        #[allow(non_snake_case)]
        struct Lib { $( $n: unsafe extern "C" fn($($a),*) $(-> $r)?, )* }
        impl Lib {
            fn open() -> Option<Lib> {
                unsafe {
                    let h = libc::dlopen(c"libpulse.so.0".as_ptr(), libc::RTLD_NOW | libc::RTLD_GLOBAL);
                    if h.is_null() { return None }
                    Some(Lib { $( $n: { let p = libc::dlsym(h, concat!("pa_", stringify!($n), "\0").as_ptr() as _); if p.is_null() { return None } std::mem::transmute::<P, unsafe extern "C" fn($($a),*) $(-> $r)?>(p) }, )* })
                }
            }
        }
    };
}
library! {
    threaded_mainloop_new() -> P; threaded_mainloop_start(P) -> i32; threaded_mainloop_lock(P); threaded_mainloop_unlock(P); threaded_mainloop_wait(P); threaded_mainloop_signal(P, i32); threaded_mainloop_get_api(P) -> P; threaded_mainloop_in_thread(P) -> i32;
    proplist_new() -> P; proplist_sets(P, *const c_char, *const c_char) -> i32; proplist_free(P);
    context_new_with_proplist(P, *const c_char, P) -> P; context_connect(P, *const c_char, u32, usize) -> i32; context_disconnect(P); context_unref(P); context_get_state(P) -> i32; context_set_state_callback(P, usize, P);
    context_get_server_info(P, usize, P) -> P; context_get_sink_info_list(P, usize, P) -> P; context_get_source_info_list(P, usize, P) -> P; context_subscribe(P, u32, usize, P) -> P; context_set_subscribe_callback(P, usize, P);
    context_set_sink_input_volume(P, u32, *const Volume, usize, P) -> P; context_set_sink_input_mute(P, u32, i32, usize, P) -> P; context_get_sink_input_info(P, u32, usize, P) -> P;
    context_set_sink_volume_by_name(P, *const c_char, *const Volume, usize, P) -> P; context_set_sink_mute_by_name(P, *const c_char, i32, usize, P) -> P;
    context_set_source_volume_by_name(P, *const c_char, *const Volume, usize, P) -> P; context_set_source_mute_by_name(P, *const c_char, i32, usize, P) -> P;
    operation_get_state(P) -> i32; operation_unref(P);
    stream_new(P, *const c_char, *const Spec, *const Map) -> P; stream_connect_playback(P, *const c_char, *const Attr, i32, *const Volume, P) -> i32; stream_connect_record(P, *const c_char, *const Attr, i32) -> i32; stream_disconnect(P) -> i32; stream_unref(P);
    stream_get_state(P) -> i32; stream_set_state_callback(P, usize, P); stream_set_write_callback(P, usize, P); stream_set_read_callback(P, usize, P); stream_set_underflow_callback(P, usize, P);
    stream_writable_size(P) -> usize; stream_write(P, *const c_void, usize, usize, i64, i32) -> i32; stream_peek(P, *mut *const c_void, *mut usize) -> i32; stream_drop(P) -> i32;
    stream_cork(P, i32, usize, P) -> P; stream_flush(P, usize, P) -> P; stream_get_latency(P, *mut u64, *mut i32) -> i32; stream_set_buffer_attr(P, *const Attr, usize, P) -> P; stream_get_index(P) -> u32;
}

#[derive(Clone, PartialEq, Debug)]
pub struct Device { pub name: String, pub says: String, pub record: bool, pub rate: u32, pub channels: u8, pub volume: f32, pub mute: bool }
#[derive(Clone, Default, PartialEq)]
pub struct Devices { pub all: Vec<Device>, pub play: String, pub record: String }
impl Devices {
    pub fn usual(&self, record: bool) -> Option<&Device> { let n = if record { &self.record } else { &self.play }; self.all.iter().find(|d| d.record == record && d.name == *n).or_else(|| self.all.iter().find(|d| d.record == record)) }
}

pub struct Server { lib: Lib, main: usize, ctx: AtomicUsize, known: Mutex<Devices>, stale: AtomicBool, changed: (Mutex<u64>, Condvar), live: Mutex<Vec<Weak<Inner>>>, busy: (Mutex<Vec<Arc<Inner>>>, Condvar), said: Mutex<Said>, joining: Mutex<()> }
/// What the program set for all its sound together (Windows' "session").
#[derive(Default)]
struct Said { volume: Option<f32>, mute: Option<bool> }

const NORM: f32 = 65536.0;
fn loud(v: f32) -> u32 { (v.clamp(0.0, 1.0).cbrt() * NORM) as u32 }

/// The name people know the program by: what it says about itself in its own file ("FileDescription"), as in Windows' volume mixer.
pub fn program() -> &'static str {
    static N: OnceLock<String> = OnceLock::new();
    N.get_or_init(|| {
        let file = &run::about().file;
        let said = std::fs::read(file).ok().and_then(|d| described(&d));
        said.unwrap_or_else(|| file.file_stem().unwrap_or_default().to_string_lossy().into_owned())
    })
}
fn described(d: &[u8]) -> Option<String> {
    let key: Vec<u8> = "FileDescription\0".encode_utf16().flat_map(u16::to_le_bytes).collect();
    let at = d.windows(key.len()).rposition(|x| x == key)?;
    // (the value begins at the next whole four bytes, counted from the entry's beginning, 6 bytes before the key)
    let from = at - at.min(6) + (6 + key.len()).next_multiple_of(4);
    let t: Vec<u16> = d.get(from..)?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).take(100).collect();
    let t = String::from_utf16(&t).ok()?.trim().to_string();
    (!t.is_empty() && !t.chars().any(char::is_control)).then_some(t)
}
/// What the desktop knows the program by: its windows, its place in Start and its sound say the same.
pub fn app_id() -> String { std::env::var("BRACKHORN_APP_ID").ok().filter(|i| !i.is_empty()).unwrap_or_else(|| run::about().file.file_stem().unwrap_or_default().to_string_lossy().to_lowercase()) }

fn c(t: &str) -> CString { CString::new(t.replace('\0', "")).unwrap_or_default() }
unsafe fn r(p: *const c_char) -> String { if p.is_null() { String::new() } else { CStr::from_ptr(p).to_string_lossy().into_owned() } }

unsafe extern "C" fn ring_it(_: P, me: P) { let s = &*(me as *const Server); (s.lib.threaded_mainloop_signal)(s.main as P, 0); }
unsafe extern "C" fn done_it(_: P, _ok: i32, me: P) { ring_it(std::ptr::null_mut(), me) }
unsafe extern "C" fn something_changed(_: P, _what: u32, _which: u32, me: P) { let s = &*(me as *const Server); s.stale.store(true, SeqCst); *s.changed.0.lock().unwrap() += 1; s.changed.1.notify_all(); }
unsafe extern "C" fn about_server(_: P, i: *const ServerInfo, out: P) { let (s, d) = &mut *(out as *mut (&Server, Devices)); if !i.is_null() { (d.play, d.record) = (r((*i).sink), r((*i).source)); } (s.lib.threaded_mainloop_signal)(s.main as P, 0); }
unsafe fn one_more(i: *const DeviceInfo, end: i32, out: P, record: bool) {
    let (s, d) = &mut *(out as *mut (&Server, Devices));
    if end != 0 || i.is_null() { (s.lib.threaded_mainloop_signal)(s.main as P, 0); return }
    let i = &*i;
    if record && i.monitor != u32::MAX { return }
    let n = (i.volume.channels as usize).clamp(1, 32);
    d.all.push(Device { name: r(i.name), says: r(i.description), record, rate: i.spec.rate, channels: i.spec.channels, volume: i.volume.each[..n].iter().map(|v| *v as f32 / NORM).sum::<f32>() / n as f32, mute: i.mute != 0 });
}
unsafe extern "C" fn about_sink(_: P, i: *const DeviceInfo, end: i32, out: P) { one_more(i, end, out, false) }
unsafe extern "C" fn about_source(_: P, i: *const DeviceInfo, end: i32, out: P) { one_more(i, end, out, true) }
unsafe extern "C" fn about_input(_: P, i: *const InputInfo, end: i32, out: P) {
    let (s, v) = &mut *(out as *mut (&Server, Option<(f32, bool)>));
    if end != 0 || i.is_null() { (s.lib.threaded_mainloop_signal)(s.main as P, 0); return }
    *v = Some(((&(*i).volume.each)[0] as f32 / NORM, (*i).mute != 0));
}

struct Locked<'a>(&'a Server, bool);
impl Drop for Locked<'_> { fn drop(&mut self) { if self.1 { unsafe { (self.0.lib.threaded_mainloop_unlock)(self.0.main as P) } } } }

/// The system's sound, when there is any. Asked for again a second later when there was none.
pub fn server() -> Option<&'static Server> {
    static S: Mutex<(Option<&'static Server>, Option<Instant>, bool)> = Mutex::new((None, None, false));
    let mut s = S.lock().unwrap();
    if s.0.is_none() && !s.2 && s.1.is_none_or(|t| t.elapsed() > Duration::from_secs(1)) {
        s.1 = Some(Instant::now());
        match Lib::open() { Some(lib) => s.0 = Server::begin(lib), None => s.2 = true }
    }
    s.0
}

impl Server {
    fn begin(lib: Lib) -> Option<&'static Server> {
        unsafe {
            let main = (lib.threaded_mainloop_new)();
            if main.is_null() { return None }
            let s: &'static Server = Box::leak(Box::new(Server { lib, main: main as usize, ctx: AtomicUsize::new(0), known: Mutex::default(), stale: AtomicBool::new(true), changed: Default::default(), live: Mutex::default(), busy: Default::default(), said: Mutex::default(), joining: Mutex::default() }));
            if (s.lib.threaded_mainloop_start)(main) < 0 || !s.connect() { return None }
            let _ = std::thread::Builder::new().name("sound".into()).spawn(|| s.keep_going());
            Some(s)
        }
    }
    fn lock(&self) -> Locked<'_> { unsafe { let inside = (self.lib.threaded_mainloop_in_thread)(self.main as P) != 0; if !inside { (self.lib.threaded_mainloop_lock)(self.main as P); } Locked(self, !inside) } }

    /// To the sound system, or to it again. Waits until it has answered.
    unsafe fn connect(&self) -> bool {
        let _one = self.joining.lock().unwrap();
        let _l = self.lock();
        if self.up().is_some() { return true }
        let was = self.ctx.swap(0, SeqCst) as P;
        if !was.is_null() { (self.lib.context_set_state_callback)(was, 0, std::ptr::null_mut()); (self.lib.context_set_subscribe_callback)(was, 0, std::ptr::null_mut()); (self.lib.context_disconnect)(was); (self.lib.context_unref)(was); }
        let p = (self.lib.proplist_new)();
        for (k, v) in [(c"application.name", program().to_string()), (c"application.icon_name", app_id()), (c"application.id", app_id()), (c"application.process.binary", run::about().file.file_name().unwrap_or_default().to_string_lossy().into_owned())] { (self.lib.proplist_sets)(p, k.as_ptr(), c(&v).as_ptr()); }
        let x = (self.lib.context_new_with_proplist)((self.lib.threaded_mainloop_get_api)(self.main as P), c(program()).as_ptr(), p);
        (self.lib.proplist_free)(p);
        if x.is_null() { return false }
        let me = self as *const Server as P;
        (self.lib.context_set_state_callback)(x, ring_it as *const () as usize, me);
        // (1: never starts a sound system of its own)
        let mut state = if (self.lib.context_connect)(x, std::ptr::null(), 1, 0) < 0 { 5 } else { 0 };
        while state != 5 { state = (self.lib.context_get_state)(x); if state >= 4 { break } (self.lib.threaded_mainloop_wait)(self.main as P); }
        if state != 4 { (self.lib.context_set_state_callback)(x, 0, std::ptr::null_mut()); (self.lib.context_disconnect)(x); (self.lib.context_unref)(x); return false }
        (self.lib.context_set_subscribe_callback)(x, something_changed as *const () as usize, me);
        // (sinks, sources, the server itself: which is the usual one)
        self.forget((self.lib.context_subscribe)(x, 1 | 2 | 0x80, 0, std::ptr::null_mut()));
        self.ctx.store(x as usize, SeqCst);
        self.stale.store(true, SeqCst);
        true
    }
    unsafe fn forget(&self, op: P) { if !op.is_null() { (self.lib.operation_unref)(op); } }
    /// Waits for an answer. The lock is held.
    unsafe fn finish(&self, op: P) { if op.is_null() { return } while (self.lib.operation_get_state)(op) == 0 { (self.lib.threaded_mainloop_wait)(self.main as P); } (self.lib.operation_unref)(op); }
    fn up(&self) -> Option<P> { let x = self.ctx.load(SeqCst) as P; (!x.is_null() && unsafe { (self.lib.context_get_state)(x) } == 4).then_some(x) }

    /// What there is to play on and to record from, as it is now.
    pub fn devices(&self) -> Devices {
        if self.stale.swap(false, SeqCst) {
            unsafe {
                self.connect();
                let _l = self.lock();
                if let Some(x) = self.up() {
                    let mut got = (self, Devices::default());
                    let out = &mut got as *mut _ as P;
                    self.finish((self.lib.context_get_server_info)(x, about_server as *const () as usize, out));
                    self.finish((self.lib.context_get_sink_info_list)(x, about_sink as *const () as usize, out));
                    self.finish((self.lib.context_get_source_info_list)(x, about_source as *const () as usize, out));
                    *self.known.lock().unwrap() = got.1;
                } else { *self.known.lock().unwrap() = Devices::default(); self.stale.store(true, SeqCst); }
            }
        }
        self.known.lock().unwrap().clone()
    }
    /// Waits until something about the devices may have changed.
    pub fn until_changed(&self, seen: &mut u64) { let mut n = self.changed.0.lock().unwrap(); while *n == *seen { n = self.changed.1.wait(n).unwrap(); } *seen = *n; }

    pub fn device_volume(&self, d: &Device, volume: Option<f32>, mute: Option<bool>) -> bool {
        unsafe {
            let _l = self.lock();
            let Some(x) = self.up() else { return false };
            let (name, me) = (c(&d.name), self as *const Server as P);
            if let Some(v) = volume {
                let v = Volume { channels: d.channels, each: [(v.clamp(0.0, 1.0) * NORM) as u32; 32] };
                self.finish((if d.record { self.lib.context_set_source_volume_by_name } else { self.lib.context_set_sink_volume_by_name })(x, name.as_ptr(), &v, done_it as *const () as usize, me));
            }
            if let Some(m) = mute { self.finish((if d.record { self.lib.context_set_source_mute_by_name } else { self.lib.context_set_sink_mute_by_name })(x, name.as_ptr(), m as i32, done_it as *const () as usize, me)); }
            self.stale.store(true, SeqCst);
            true
        }
    }

    fn playing(&self) -> Vec<Arc<Inner>> { let mut l = self.live.lock().unwrap(); l.retain(|w| w.strong_count() > 0); l.iter().filter_map(Weak::upgrade).filter(|i| !i.record).collect() }
    pub fn sounds(&self) -> bool { self.playing().iter().any(|i| i.running()) }
    /// How loud this program is in the desktop's list: the same slider people move there.
    pub fn session(&self) -> (f32, bool) {
        for i in self.playing() {
            unsafe {
                let _l = self.lock();
                let (Some(x), s) = (self.up(), i.stream.load(SeqCst) as P) else { break };
                if s.is_null() || (self.lib.stream_get_state)(s) != 2 { continue }
                let mut got: (&Server, Option<(f32, bool)>) = (self, None);
                self.finish((self.lib.context_get_sink_input_info)(x, (self.lib.stream_get_index)(s), about_input as *const () as usize, &mut got as *mut _ as P));
                if let Some((v, m)) = got.1 { return (v.powi(3).min(1.0), m) }
            }
        }
        let s = self.said.lock().unwrap();
        (s.volume.unwrap_or(1.0), s.mute.unwrap_or(false))
    }
    pub fn set_session(&self, volume: Option<f32>, mute: Option<bool>) {
        { let mut s = self.said.lock().unwrap(); if volume.is_some() { s.volume = volume; } if mute.is_some() { s.mute = mute; } }
        for i in self.playing() {
            unsafe {
                let _l = self.lock();
                let (Some(x), s) = (self.up(), i.stream.load(SeqCst) as P) else { return };
                if s.is_null() || (self.lib.stream_get_state)(s) != 2 { continue }
                let (n, me) = ((self.lib.stream_get_index)(s), self as *const Server as P);
                if let Some(v) = volume { let v = Volume { channels: i.format.channels, each: [loud(v); 32] }; self.finish((self.lib.context_set_sink_input_volume)(x, n, &v, done_it as *const () as usize, me)); }
                if let Some(m) = mute { self.finish((self.lib.context_set_sink_input_mute)(x, n, m as i32, done_it as *const () as usize, me)); }
            }
        }
    }

    /// The thread behind every stream that runs: tells programs their time has come, and looks after what broke or has ended. It sleeps when nothing runs.
    fn keep_going(&'static self) {
        let mut next = Instant::now();
        let mut tried = Instant::now();
        loop {
            let all: Vec<Arc<Inner>> = {
                let mut b = self.busy.0.lock().unwrap();
                while b.is_empty() { b = self.busy.1.wait(b).unwrap(); next = Instant::now(); }
                b.clone()
            };
            let mut up = { let _l = self.lock(); self.up().is_some() };
            if !up && tried.elapsed() > Duration::from_millis(500) { up = unsafe { self.connect() }; tried = Instant::now(); if up { *self.changed.0.lock().unwrap() += 1; self.changed.1.notify_all(); } }
            let mut ended = Vec::new();
            for i in &all { if !i.tick(up) { ended.push(Arc::as_ptr(i)); } }
            if !ended.is_empty() { self.busy.0.lock().unwrap().retain(|i| !ended.contains(&Arc::as_ptr(i)) || i.started.load(SeqCst)); }
            let step = all.iter().map(|i| i.period()).min().unwrap_or(Duration::from_millis(10)).max(Duration::from_millis(2));
            next += step;
            let now = Instant::now();
            if next > now { std::thread::sleep(next - now); } else if now - next > step * 4 { next = now; }
        }
    }
}

/// Tells whoever waits for an event of the program's. (from threads that aren't the program's own: they have no last error)
pub fn tell(h: Handle) { if let Some(Thing::Event { on, .. }) = k32::get(h).as_deref() { *on.lock().unwrap() = true; sync::ring(); } }

struct Ring { data: VecDeque<u8>, gone: u64, ended: u64, last: u64, lost: bool, grabbed: u64 }
pub struct Inner {
    server: &'static Server, pub format: Format, pub frames: usize, each: u32, record: bool, from_play: bool, device: Option<String>,
    stream: AtomicUsize, ring: Mutex<Ring>, started: AtomicBool, event: AtomicUsize, gains: Mutex<Vec<f32>>, peak: AtomicU64, target: AtomicUsize,
    until: Mutex<Option<Instant>>, closed: AtomicBool, broken: Mutex<Option<Instant>>, late: Mutex<(u32, Option<Instant>, Option<Instant>)>, end: Mutex<Option<Instant>>, moved: Condvar, stuck: Mutex<(u64, u32)>,
}
/// One stream, to play or to record. When it's dropped, what was given to the system already is still heard.
pub struct Stream(Arc<Inner>);
impl std::ops::Deref for Stream { type Target = Inner; fn deref(&self) -> &Inner { &self.0 } }

unsafe extern "C" fn can_write(_: P, _n: usize, me: P) { let i = &*(me as *const Inner); if i.started.load(SeqCst) { i.pump(); } }
unsafe extern "C" fn can_read(_: P, _n: usize, me: P) { (*(me as *const Inner)).take_in(); }
unsafe extern "C" fn ran_dry(_: P, me: P) { (*(me as *const Inner)).dry(); }

impl Stream {
    /// `frames`: how much room the program has; `each`: after how many it wants to be told; `device`: none for the one that's usual, whichever that is.
    pub fn new(format: Format, frames: usize, each: u32, record: bool, from_play: bool, device: Option<String>) -> Option<Stream> {
        let server = server()?;
        // The system's own part: three steps of the program's, and 30 ms are enough for a PC that's busy.
        let target = (each as usize * 3).clamp(format.rate as usize / 100, format.rate as usize / 10) * format.frame();
        let i = Arc::new(Inner { server, format, frames, each, record, from_play, device, stream: AtomicUsize::new(0), ring: Mutex::new(Ring { data: VecDeque::with_capacity(frames * format.frame()), gone: 0, ended: 0, last: 0, lost: false, grabbed: 0 }), started: AtomicBool::new(false), event: AtomicUsize::new(0), gains: Mutex::new(vec![1.0; format.channels as usize]), peak: AtomicU64::new(0), target: AtomicUsize::new(target), until: Mutex::new(None), closed: AtomicBool::new(false), broken: Mutex::new(None), late: Mutex::new((0, None, None)), end: Mutex::new(None), moved: Condvar::new(), stuck: Mutex::new((0, 0)) });
        if !unsafe { i.open() } { return None }
        server.live.lock().unwrap().push(Arc::downgrade(&i));
        Some(Stream(i))
    }
    pub fn start(&self) {
        let i = &self.0;
        *i.until.lock().unwrap() = None;
        if i.started.swap(true, SeqCst) { return }
        unsafe {
            let _l = i.server.lock();
            i.pump();
            i.cork(false);
            // (counted from now: until here it stood still)
            i.ring.lock().unwrap().ended = 0;
            i.until_heard();
        }
        let mut b = i.server.busy.0.lock().unwrap();
        if !b.iter().any(|x| Arc::ptr_eq(x, i)) { b.push(i.clone()); }
        drop(b);
        i.server.busy.1.notify_all();
    }
}
impl Drop for Stream {
    fn drop(&mut self) {
        let i = &self.0;
        i.event.store(0, SeqCst);
        i.closed.store(true, SeqCst);
        let ran = i.started.load(SeqCst) || i.until.lock().unwrap().is_some();
        i.ring.lock().unwrap().data.clear();
        if ran && !i.record { i.stop(); } else { i.started.store(false, SeqCst); unsafe { i.shut(); } }
    }
}

impl Inner {
    fn period(&self) -> Duration { Duration::from_nanos(self.each as u64 * 1_000_000_000 / self.format.rate as u64) }
    fn time(&self, bytes: usize) -> Duration { Duration::from_nanos((bytes / self.format.frame()) as u64 * 1_000_000_000 / self.format.rate as u64) }

    /// Makes the system's side of it, stopped. Waits until it's there.
    unsafe fn open(&self) -> bool {
        let (s, l) = (self.server, &self.server.lib);
        // (the system's sound may have been started anew while nothing of ours was playing)
        if !s.connect() { return false }
        let _l = s.lock();
        let Some(x) = s.up() else { return false };
        let n = (l.stream_new)(x, c(program()).as_ptr(), &self.format.spec(), &self.format.map());
        if n.is_null() { return false }
        (l.stream_set_state_callback)(n, ring_it as *const () as usize, s as *const Server as P);
        let me = self as *const Inner as P;
        let name = self.device.as_deref().map(c);
        let (frame, target) = (self.format.frame() as u32, self.target.load(SeqCst) as u32);
        // stopped at first, times worked out between the system's answers, the delay that's asked for the whole way to the speakers
        let flags = 1 | 2 | 8 | 0x2000;
        let r = if self.record {
            (l.stream_set_read_callback)(n, can_read as *const () as usize, me);
            let a = Attr { most: u32::MAX, target: u32::MAX, before: u32::MAX, ask: u32::MAX, piece: self.each * frame };
            let of = if self.from_play { Some(name.map_or_else(|| c("@DEFAULT_MONITOR@"), |n| c(&format!("{}.monitor", n.to_string_lossy())))) } else { name };
            (l.stream_connect_record)(n, of.as_ref().map_or(std::ptr::null(), |n| n.as_ptr()), &a, flags)
        } else {
            (l.stream_set_write_callback)(n, can_write as *const () as usize, me);
            (l.stream_set_underflow_callback)(n, ran_dry as *const () as usize, me);
            // (it goes on by itself as soon as there's something again)
            let a = Attr { most: u32::MAX, target, before: frame, ask: target / 3 / frame * frame, piece: u32::MAX };
            let v = s.said.lock().unwrap().volume.map(|v| Volume { channels: self.format.channels, each: [loud(v); 32] });
            (l.stream_connect_playback)(n, name.as_ref().map_or(std::ptr::null(), |n| n.as_ptr()), &a, flags, v.as_ref().map_or(std::ptr::null(), |v| v), std::ptr::null_mut())
        };
        let mut state = if r < 0 { 3 } else { 1 };
        while state < 2 { state = (l.stream_get_state)(n); if state >= 2 || s.up().is_none() { break } (l.threaded_mainloop_wait)(s.main as P); }
        self.stream.store(n as usize, SeqCst);
        if state != 2 { self.shut(); return false }
        true
    }
    unsafe fn shut(&self) {
        let l = &self.server.lib;
        let _l = self.server.lock();
        let n = self.stream.swap(0, SeqCst) as P;
        if n.is_null() { return }
        for f in [l.stream_set_state_callback, l.stream_set_write_callback, l.stream_set_read_callback, l.stream_set_underflow_callback] { f(n, 0, std::ptr::null_mut()); }
        (l.stream_disconnect)(n);
        (l.stream_unref)(n);
    }
    /// The system's side, when it's in order. The lock is held.
    unsafe fn ready(&self) -> Option<P> { let n = self.stream.load(SeqCst) as P; (!n.is_null() && (self.server.lib.stream_get_state)(n) == 2).then_some(n) }
    unsafe fn cork(&self, on: bool) { if let Some(n) = self.ready() { self.server.forget((self.server.lib.stream_cork)(n, on as i32, 0, std::ptr::null_mut())); } }

    /// Hands on what's waiting, as much as the system wants now. The lock is held.
    unsafe fn pump(&self) {
        let Some(n) = self.ready() else { return };
        let room = (self.server.lib.stream_writable_size)(n);
        if room == usize::MAX { return }
        let mut g = self.ring.lock().unwrap();
        let mut left = (room / self.format.frame() * self.format.frame()).min(g.data.len());
        while left > 0 {
            let part = { let (a, b) = g.data.as_mut_slices(); let a = if a.is_empty() { b } else { a }; let k = left.min(a.len()); &mut a[..k] };
            let k = part.len();
            self.louder(part);
            if (self.server.lib.stream_write)(n, part.as_ptr() as _, k, 0, 0, 0) < 0 { break }
            g.data.drain(..k);
            g.gone += k as u64;
            left -= k;
        }
        drop(g);
        if room > 0 { self.until_heard(); }
        self.moved.notify_all();
    }
    /// When all there is has been handed on: from when on all of it was heard. (what the system says of its delay never gets to nothing)
    unsafe fn until_heard(&self) { let g = self.ring.lock().unwrap(); if !g.data.is_empty() { *self.end.lock().unwrap() = None; } else if g.gone > g.ended { let n = g.gone; drop(g); let d = self.delay(); *self.end.lock().unwrap() = Some(Instant::now() + d + Duration::from_millis(10)); self.ring.lock().unwrap().ended = n; } }
    /// The program's own loudness for each channel, and how loud it was.
    fn louder(&self, b: &mut [u8]) {
        let g = self.gains.lock().unwrap();
        let same = g.iter().all(|x| *x == 1.0);
        if same && self.format.kind != Kind::F32 { return }
        let mut peak = 0f32;
        macro_rules! each { ($n:expr, $read:expr, $write:expr) => { for (i, s) in b.chunks_exact_mut($n).enumerate() { let v: f32 = $read(&*s) * g[i % g.len()]; if !same { s.copy_from_slice(&$write(v)[..$n]); } peak = peak.max(v.abs()); } } }
        match self.format.kind {
            Kind::U8 => each!(1, |s: &[u8]| (s[0] as f32 - 128.0) / 128.0, |v: f32| [(v * 128.0 + 128.0) as u8]),
            Kind::S16 => each!(2, |s: &[u8]| i16::from_le_bytes([s[0], s[1]]) as f32 / 32768.0, |v: f32| ((v * 32768.0) as i16).to_le_bytes()),
            Kind::S24 => each!(3, |s: &[u8]| i32::from_le_bytes([0, s[0], s[1], s[2]]) as f32 / 2147483648.0, |v: f32| { let x = ((v as f64 * 8388608.0) as i32).clamp(-8388608, 8388607).to_le_bytes(); [x[0], x[1], x[2]] }),
            Kind::S32 => each!(4, |s: &[u8]| i32::from_le_bytes([s[0], s[1], s[2], s[3]]) as f32 / 2147483648.0, |v: f32| ((v as f64 * 2147483648.0) as i32).to_le_bytes()),
            Kind::F32 => each!(4, |s: &[u8]| f32::from_le_bytes([s[0], s[1], s[2], s[3]]), |v: f32| v.to_le_bytes()),
        }
        self.peak.store((peak.to_bits() as u64) << 1 | 1, SeqCst);
    }

    unsafe fn take_in(&self) {
        let l = &self.server.lib;
        let Some(n) = self.ready() else { return };
        loop {
            let (mut p, mut k) = (std::ptr::null(), 0usize);
            if (l.stream_peek)(n, &mut p, &mut k) < 0 || k == 0 { break }
            if self.started.load(SeqCst) {
                let mut g = self.ring.lock().unwrap();
                // (a hole: nothing was heard there)
                if p.is_null() { g.data.extend(std::iter::repeat_n(if self.format.kind == Kind::U8 { 128 } else { 0 }, k)); } else { g.data.extend(std::slice::from_raw_parts(p as *const u8, k)); }
                g.grabbed += k as u64;
                let most = self.frames * self.format.frame();
                if g.data.len() > most { let over = g.data.len() - most; g.data.drain(..over); g.gone += over as u64; g.lost = true; }
            }
            (l.stream_drop)(n);
        }
        self.moved.notify_all();
        if self.started.load(SeqCst) && self.ring.lock().unwrap().data.len() >= self.each as usize * self.format.frame() { tell(self.event.load(SeqCst)); }
    }

    /// The system had nothing left to play. When that keeps happening while the program does its part, the system keeps more from then on.
    unsafe fn dry(&self) {
        if !self.started.load(SeqCst) { return }
        let mut l = self.late.lock().unwrap();
        if l.2.is_none_or(|t| t.elapsed() > Duration::from_millis(40)) { return }
        if l.1.is_none_or(|t| t.elapsed() > Duration::from_secs(10)) { *l = (0, Some(Instant::now()), l.2); }
        l.0 += 1;
        let (t, most) = (self.target.load(SeqCst), self.format.rate as usize / 10 * self.format.frame());
        if l.0 < 3 || t >= most { return }
        l.0 = 0;
        let t = (t * 3 / 2 / self.format.frame() * self.format.frame()).min(most);
        self.target.store(t, SeqCst);
        if let Some(n) = self.ready() { let a = Attr { most: u32::MAX, target: t as u32, before: self.format.frame() as u32, ask: (t / 3 / self.format.frame() * self.format.frame()) as u32, piece: u32::MAX }; self.server.forget((self.server.lib.stream_set_buffer_attr)(n, &a, 0, std::ptr::null_mut())); }
    }

    /// Says so in the log when the system takes nothing for long although there's something.
    unsafe fn look(&self) {
        let (gone, more) = { let g = self.ring.lock().unwrap(); (g.gone, !g.data.is_empty()) };
        let mut s = self.stuck.lock().unwrap();
        if s.0 != gone || !more { *s = (gone, 0); return }
        s.1 += 1;
        if s.1 == 20 && std::env::var_os("BRACKHORN_EXE_LOG").is_some() { if let Some(n) = self.ready() { eprintln!("the sound system takes nothing: it has room for {}, {:?} until it's heard, {} went", (self.server.lib.stream_writable_size)(n) as isize, self.delay(), gone); } }
    }

    /// Every so often while it runs. False: it needs no more of this.
    fn tick(&self, up: bool) -> bool {
        unsafe {
            let good = { let _l = self.server.lock(); self.ready().is_some() };
            let mut b = self.broken.lock().unwrap();
            if !good {
                if self.closed.load(SeqCst) { self.shut(); return false }
                // Time goes on without the sound: what would have been heard is taken away.
                let since = *b.get_or_insert_with(Instant::now);
                let now = Instant::now();
                let mut g = self.ring.lock().unwrap();
                let frame = self.format.frame();
                let n = ((now - since).as_nanos() as u64 * self.format.rate as u64 / 1_000_000_000) as usize * frame;
                if n > 0 { if !self.record { let k = n.min(g.data.len()); g.data.drain(..k); g.gone += k as u64; } *b = Some(now); }
                drop(g);
                self.moved.notify_all();
                if up { self.shut(); if self.open() && self.started.load(SeqCst) { let _l = self.server.lock(); self.pump(); self.cork(false); *b = None; } }
            } else { *b = None; if self.started.load(SeqCst) && !self.record { let _l = self.server.lock(); self.pump(); self.look(); } }
        }
        if self.started.load(SeqCst) { if !self.record { tell(self.event.load(SeqCst)); } return true }
        let done = self.until.lock().unwrap().is_none_or(|t| t <= Instant::now());
        if done {
            *self.until.lock().unwrap() = None;
            unsafe { if self.closed.load(SeqCst) { self.shut(); } else { let _l = self.server.lock(); if !self.started.load(SeqCst) { self.cork(true); } } }
        }
        !done
    }

    // ---- what the program does with it
    pub fn set_event(&self, h: Handle) { self.event.store(h, SeqCst); }
    pub fn is_record(&self) -> bool { self.record }
    pub fn running(&self) -> bool { self.started.load(SeqCst) }
    /// Frames that wait here.
    pub fn waiting(&self) -> usize { self.ring.lock().unwrap().data.len() / self.format.frame() }
    /// Takes as many whole frames as there's room for, and says how many that were.
    pub fn write(&self, b: &[u8]) -> usize {
        let frame = self.format.frame();
        let n = { let mut g = self.ring.lock().unwrap(); let n = (b.len() / frame).min(self.frames - (g.data.len() / frame).min(self.frames)); g.data.extend(&b[..n * frame]); n };
        if n > 0 { self.late.lock().unwrap().2 = Some(Instant::now()); }
        if self.started.load(SeqCst) { unsafe { let _l = self.server.lock(); self.pump(); } }
        n
    }
    /// Waits until fewer than so many frames wait here (or, recording, until so many are here), at most so long.
    pub fn wait(&self, frames: usize, most: Duration) -> bool {
        let g = self.ring.lock().unwrap();
        let (frame, until) = (self.format.frame(), Instant::now() + most);
        let mut g = g;
        loop {
            let n = g.data.len() / frame;
            if if self.record { n >= frames } else { n < frames } { return true }
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() { return false }
            g = self.moved.wait_timeout(g, left).unwrap().0;
        }
    }
    /// What was recorded, at most so many frames: where it was in all that was recorded, and whether something before it was lost.
    pub fn read(&self, frames: usize) -> (Vec<u8>, u64, bool) {
        let mut g = self.ring.lock().unwrap();
        let k = (frames * self.format.frame()).min(g.data.len());
        let v: Vec<u8> = g.data.drain(..k).collect();
        let at = g.gone / self.format.frame() as u64;
        g.gone += k as u64;
        (v, at, std::mem::take(&mut g.lost))
    }
    /// Stops. What the system has already is still heard, unless there's more waiting here: then all of it waits.
    pub fn stop(&self) {
        if !self.started.load(SeqCst) { return }
        let more = !self.ring.lock().unwrap().data.is_empty();
        // (said before it counts as stopped: the sound thread looks at it then)
        if !self.record && !more { *self.until.lock().unwrap() = Some(Instant::now() + self.delay() + Duration::from_millis(60)); }
        self.started.store(false, SeqCst);
        if self.record || more { unsafe { let _l = self.server.lock(); self.cork(true); } }
    }
    /// Forgets all that waits, also what the system has.
    pub fn reset(&self) {
        unsafe {
            let _l = self.server.lock();
            if let Some(n) = self.ready() { self.server.forget((self.server.lib.stream_flush)(n, 0, std::ptr::null_mut())); }
            let mut g = self.ring.lock().unwrap();
            g.data.clear();
            (g.gone, g.ended, g.last, g.grabbed, g.lost) = (0, 0, 0, 0, false);
            *self.end.lock().unwrap() = None;
        }
        self.moved.notify_all();
    }
    /// How long it takes from here to the ear.
    pub fn delay(&self) -> Duration {
        unsafe {
            let _l = self.server.lock();
            let (mut t, mut neg) = (0u64, 0i32);
            match self.ready() { Some(n) if (self.server.lib.stream_get_latency)(n, &mut t, &mut neg) == 0 => if neg != 0 { Duration::ZERO } else { Duration::from_micros(t.min(2_000_000)) }, Some(_) => self.time(self.target.load(SeqCst)), None => Duration::ZERO }
        }
    }
    /// The system's own part of that, as it was asked for.
    pub fn usual_delay(&self) -> Duration { self.time(self.target.load(SeqCst)) }
    /// The frame that's heard now, counted from the beginning. It never goes back.
    pub fn heard(&self) -> u64 {
        let d = self.delay();
        let mut g = self.ring.lock().unwrap();
        let late = (d.as_nanos() as u64 * self.format.rate as u64 / 1_000_000_000) as u64;
        let over = g.data.is_empty() && self.end.lock().unwrap().is_some_and(|e| e <= Instant::now());
        let at = (g.gone / self.format.frame() as u64).saturating_sub(if over { 0 } else { late });
        g.last = g.last.max(at);
        g.last
    }
    pub fn gains(&self) -> Vec<f32> { self.gains.lock().unwrap().clone() }
    pub fn set_gains(&self, g: &[f32]) { let mut m = self.gains.lock().unwrap(); for (a, b) in m.iter_mut().zip(g) { *a = b.clamp(0.0, 1.0); } }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_says_its_own_name() {
        let mut d = vec![0u8; 20];
        // an entry: its length, its value's, its kind, the key, filled up to four bytes, the value
        d.extend([0x4c, 0, 9, 0, 1, 0]);
        d.extend("FileDescription\0".encode_utf16().flat_map(u16::to_le_bytes));
        d.extend([0, 0]);
        d.extend("Ours é\0rest".encode_utf16().flat_map(u16::to_le_bytes));
        assert_eq!(described(&d).as_deref(), Some("Ours é"));
        for n in 0..d.len() { let _ = described(&d[..n]); }
        assert_eq!(described(b"MZ"), None);
    }

    #[test]
    fn each_channel_has_its_speaker() {
        let f = |channels, mask| Format { kind: Kind::S16, rate: 48000, channels, mask }.map().at[..channels as usize].to_vec();
        assert_eq!(f(1, 4), [0]);
        assert_eq!(f(2, 0), [1, 2]);
        assert_eq!(f(6, 0), [1, 2, 3, 7, 5, 6]);
        assert_eq!(f(8, 0), [1, 2, 3, 7, 5, 6, 10, 11]);
        assert_eq!(f(6, 0x60f), [1, 2, 3, 7, 10, 11]);
    }
}
